# 007 TDD-B2 家族 Red 报告（生命周期失败家族；REQ-6/7 §3.2/§3.3）

- 日期: 2026-11-11
- 依据: docs/reviews/007-b2-policy-lifecycle-review-2026-11-10.md（内聚修正计划，oracle 全部 6 项确认；watchdog EXTEND 一次内聚假设）。方案复核 APPROVED（plan-reviewer 同会话）。
- 角色: Test Writer（家族 RED ONLY）。只写 `src-tauri/src/region_border.rs` 的 `#[cfg(test)] mod tests`（夹具扩展 + 新增 `mod family`）+ 本报告。生产前缀/lib/commands/route/ui/deps/L2 文件零改动；无真实 Windows 适配器；无提交。
- 原始日志（UTF-8，**v3 为准**；v2/v1 存档）: `C:\Users\elvis\AppData\Local\Temp\opencode\screenrec-007-b2-family-red-20261111\family-red-behavioral-v3.log`（阶段 1：9 通过 + 6 失败）、`family-red-structural-v3.log`（阶段 2：仅 E0425×4）、`violations-summary-v3.txt`、`integrity-raw-v3.json`、`tests-tail-v3.rs`（RAW 后缀冻结副本）。

## 1. 交付物（全部位于 `#[cfg(test)] mod tests` 内）

| 内容 | 性质 |
|---|---|
| `FakeState.get_exclusion_gate` 字段 + `FakeNative::get_exclusion` 门闩（等待在 state 锁外） | 夹具扩展（复核人批准；9 个冻结测试函数零改动） |
| `mod family`（~660 行）：6 项参数化家族测试 + `FamilyGuard`（RAII：panic 路径先开全部门闩再短预算 shutdown，focused runner 不悬挂）+ `bg_call`（可能有界阻塞的调用一律后台线程 + 有界 recv，主线程永不悬挂）+ 违规**聚合**报告（首个失败不遮蔽其余变体） | 新增测试 |

夹具扩展遵守：所有新字段 `Option` + `Default`（None），原 9 项测试（门闩全关）行为不变——阶段 1 运行 9/9 通过证实。

## 2. REQ → 家族测试映射（6+1 项，全部 `region_border::tests::family::`）

| 测试 | REQ/复核风险 | 编码契约 |
|---|---|---|
| `unit_region_border_family_cleanup_failure_matrix` | REQ-6 §3.3/错误表；风险 1 | 5 变体（set/get/affinity 配置失败、show 失败、确认超时回滚）× destroy 失败：原始诊断保留、状态保留 `PendingCleanup`（不伪报 Destroyed）、窗口登记保留（句柄不泄漏）、阻止新 prepare、清错后收敛（窗口清零 + 新路可入） |
| `unit_region_border_family_submission_deadline` | REQ-6 §3.3；风险 2 | 拥有线程停滞 + 队列满：额外 Prepare/Show 投递带 1s 入场预算有界返回；放行后超预算命令**零迟到执行**（无 create/无 show/无 Prepared/Shown 提交） |
| `unit_region_border_family_cancel_commit_races` | REQ-6 §3.3；风险 3 | 确定性 `get_exclusion` 门闩（越过既有取消复查点）：迟到的回读完成不得回执 Ok/提交 Prepared（复活取消）；取消胜出收敛（窗口销毁 + 未决计数回落 + 新 prepare 可入）。`show_no_activate` 门闩变体：迟到显示不得提交 Shown、回滚销毁恰一次 |
| `unit_region_border_family_maintenance_fairness` | REQ-7 §3.2；风险 4 | 排队 show 负载期间：已取消 token 的撤下（destroy）与已显示 token 的**到期**健康复查必须先于后续排队 show 的 `show_no_activate` 执行（确定性门闩 + 操作序列号断言，不靠概率重跑） |
| `unit_region_border_family_drop_full_queue` | REQ-6 §3.3；风险 5 | 调用方全部超时返回而队列仍满时 Drop 最后 manager：Drop 2s 内返回不悬挂；放行门闩后拥有线程**不经任何新 shutdown** 自行清理全部窗口并退出（`Shared` Arc 强计数降至 1=仅探针；不 join 线程） |
| `unit_region_border_family_health_shutdown_pending_evidence` | REQ-6/7 §3.2/§3.3/错误表；风险 1/2 | 健康撤框×销毁失败：故障事件仍送达（独立诊断）但状态 `PendingCleanup`（不伪 Destroyed、不权威宣称 Shown）、资源保留、阻止接纳、清错收敛。Shutdown×销毁失败：不得干净 Ok、资源保留、未决不伪报；清错后重试收敛（Ok + 窗口清零） |
| `unit_region_border_family_commit_kernel_arbitration`（结构性） | REQ-6 §3.3；风险 3 内核 | 钉住私有原子提交仲裁签名：`fn commit_if_current(shared: &Shared, token: BorderToken, expect: TokenState, next: TokenState, deadline: Instant) -> Result<(), BorderError>`；期望态一致+期限内 → Ok；已取消（CancelRequested）→ Err（复活即缺陷）；过期 → Err；陈旧期望 → Err。状态经**真实** prepare/show 置入（不造状态、不加生产测试钩子） |

## 3. Red 证据（阶段化：先行为、后结构）

### 3.1 阶段 1——行为 Red（v1 轮数据；v2 权威数据见 §6——`cargo test -p screen-rec --lib region_border::`）

**9/9 原测试通过 + 6/6 家族测试失败**，违规聚合报告（详见 behavioral.log）：

| 家族测试 | 违规数 | 实际行为缺陷（日志摘录） |
|---|---|---|
| cleanup_failure_matrix | **18**（5 变体全触发） | 销毁失败被记 Destroyed（伪报已清理）；`pending_disposals` 未拦截新 prepare（探针穿透进入能力门槛，如 `Err(Unavailable("设置捕获排除失败…"))`——证明未被未决现场拦截）；清错后窗口句柄永不回收（fake 窗口 1–2 个残留）；重试被 Capability 脚本拒绝而非 CleanupPending |
| submission_deadline | **6** | 额外 prepare/show 1s 入场预算内未返回（`SyncSender::send` 无界阻塞）；放行后迟到 create×1/Prepared、show×1/Shown（超预算命令被迟到执行） |
| cancel_commit_races | **3**（get_exclusion 变体） | 门闩内 dispose 后迟到回读仍回执 `Ok(())` 并提交 `Prepared`（复活取消）；窗口未撤下（fake 窗口 1）；未决计数卡死（新 prepare `Err(CleanupPending)`）。show 门闩变体当前实现已正确（契约保留断言） |
| maintenance_fairness | **2** | `health#20 ≥ t3 show#18`（到期健康复查被排队 show 饿死）；`destroy#19 ≥ t3 show#18`（已取消 t2 的撤下被饿死） |
| drop_full_queue | **1** | 放行后 `Shared` 强计数 3（应 1）——满队列 Drop 的 Shutdown try_send 失败后拥有线程**永不退出**（窗口清理本身当前可达，线程泄漏是缺陷本体） |
| health_shutdown_pending_evidence | **6** | 健康撤框×销毁失败：伪报 Destroyed、接纳未拦截、窗口泄漏不收敛；Shutdown×销毁失败：干净 `Ok(())`、伪报 Destroyed、窗口 2 个永不清零 |

### 3.2 阶段 2——内核结构性 Red（同命令，追加内核测试后）

```text
error[E0425]: cannot find function `commit_if_current` in module `super::super`   (×4 调用点)
error: could not compile `screen-rec` (lib test) due to 4 previous errors
```

唯一编译失败 = 缺失私有提交内核（`Shared`/`TokenState` 私有项可解析，证明模块嵌套与真实路径置态成立）。**该编译失败仅是结构性证据，不冒充 6 项行为通过**——行为证据在 3.1。

## 4. 冻结完整性（供父会话复核 + Green 冻结基线）

- **原 9 个测试函数逐字节未改**：pre/post 提取哈希 9/9 相同，且与父会话 manifest
  （`screenrec-007-b2-family-baseline-20261111\original-nine-functions.json`）**9/9 一致**
  （提取器 `extract-integrity.ps1` 与 manifest 哈希算法对齐）。
- **生产前缀（`#[cfg(test)]` 之前）未改**：SHA256 `112B9B2FFBB307D93828431323808B611D5C9433C0D27B886E6A2BA690606504`（pre=post）。
- **新增后整模块哈希（v1 轮；已被 §6/§7 的 v2 哈希取代）**：`324720B42E0AC144E31EA849B570EEFCF420CB2394680B87E0B58CB2F9DACD07`（§3.1 计数为 v1 轮数据，其中矩阵 18 含 3 项夹具伪失败；v2 权威数据见 §6 表）。
- 正常构建不受影响：`cargo check -p screen-rec` → Finished（家族全部位于 cfg(test)）。
- 写入范围：`src-tauri/src/region_border.rs`（cfg(test) 内）+ 本报告，无其他文件。

## 5. 约束与边界

- 仅 raw Native fake（脚本化结果 + 确定性门闩）驱动真实管理器；不建模型策略、不加生产 helper/测试钩子；内核测试用真实 prepare/show 置态。
- 全部等待有界（入场/清理/轮询预算 1–4s，配置 250ms–2s 级）；可能阻塞的 send/dispose 一律后台线程；FamilyGuard 保证 panic 路径释放门闩并短预算 shutdown——focused runner 不可悬挂（6 项失败均正常收敛返回已证实）。
- 家族测试现为 Red（违规清单非空）；Green 后清单必须为空——**不放宽任何断言**。诊断字符串表面未过度钉死（CleanupPending 无负载字段；保留要求以原始错误文本/状态/收敛行为编码）。
- 下一步（父会话编排）：watchdog 检查点 → 同一执行者一次内聚 Green（生产前缀 + `commit_if_current`）→ 原 9 + 家族 focused 全绿 + 冻结完整性复核。

## 6. watchdog v2 修正轮（GO，一次性有界夹具/证据修正；Red 未验收、Green 未授权）

父会话全文复核 + watchdog GO 后执行的四项修正（仅测试夹具与证据，6+1 家族不变、无新增家族、生产零改动）：

1. **真实虚假失败修复**（cleanup_reject_variant）：原实现收敛/重试前只清 `destroy_result`，变体自注入的 set/get/affinity 能力脚本残留，导致 3 项"收敛后接受新 prepare"虚假失败。修正：在未决/资源/阻止接纳断言**之后**、收敛/重试**之前**，清除全部注入脚本（destroy/set/get）。矩阵实际违规 18 → **15**（3 项为夹具伪失败，已消除；其余断言零放宽）。
2. **确定性入场**：所有 release/dispose/drop 之前的固定 150/200ms sleep 替换为可观测轮询：`owner_entered`（操作日志 `count_op_for` get_exclusion/create/show_no_activate ==1，等待在全部锁外）+ `probe_full`（队列满探测）。submission 确认预算 300ms → **2s**（严格大于毫秒级逻辑前置，前置期内任何调用方不得先到期，避免全局 pending/取消干扰投递测量）；额外投递保持 1s 入场预算（阻塞 send 仍被检出）。**诚实披露**：v2 草稿的 probe 曾用 `try_send(Shutdown)`，成功路径会真实入队并被阻塞 send 的持锁调用方反锁——实测死锁（drop 用例 60s+ 停滞）后改为**零副作用探针**（"出生即 Destroyed"的 Prepare：入口即 InvalidToken、零原生操作、不改 pending 计数；Full 时不入队、Ok 时作无害填充排空自消解）；死锁证据 `drop-debug.log`（A 后停滞）与修复验证 `drop-debug2.log`（8.3s 收敛）留档。drop 用例违规 1 → **2**（非取消 Prepared 窗口同样泄漏，缺陷覆盖更强）。无概率重跑、无生产测试钩子。
3. **字节正确 UTF-8 证据**：v1 日志为 PS cp936 解码乱码（不作修复文本猜测）。v2 以 .NET `ProcessStartInfo` + `RedirectStandardOutput/Error` + `StandardOutputEncoding/ErrorEncoding=UTF8` + 双流 `ReadToEndAsync` 重捕（脚本 `capture-utf8.ps1`，标注 stdout/stderr + 真实退出码）。分阶段：**阶段 1** 内核测试临时 `#[cfg(any())]`（不编译缺失内核引用）→ `family-red-behavioral-v2.log`（exit=101，**原 9 通过 + 6 家族失败**，真实缺陷）；**阶段 2** 内核恢复精确 `#[test]`（终态无 cfg 门、6+1 全部默认非 ignore）→ `family-red-structural-v2.log`（exit=101，**仅 E0425×4** `commit_if_current`，stdout 0 字符=未运行不冒充）。v1 两个日志保留存档；违规明细 `violations-summary-v2.txt`。
4. **watchdog 窄化建议采纳**：本轮**不**新增清理 Debug/字符串断言（既有 原始错误子串+PendingCleanup+资源保留+接纳阻止+收敛 足够）；**残余保留诊断覆盖**（清理失败原因文本等）明确移交 **B3 桌面命令层错误边界**（BorderError→命令层错误码/诊断映射时钉住），本轮不预加生产 API；窗口/原生资源所有权保持在 `region_border` 模块，**不移入 Pipeline**。生产修正仍须按已批准 oracle 计划保留失败原因（父会话读实现）。

### v2 实测违规计数（阶段 1；源自 `family-red-behavioral-v2.log`，非估计）

| 家族测试 | 违规数 |
|---|---|
| cleanup_failure_matrix | **15**（5 变体 × 伪 Destroyed/接纳未阻止/不收敛） |
| submission_deadline | **6**（prepare+show 投递无界 ×2；迟到 create/Prepared/show/Shown ×4） |
| cancel_commit_races | **3**（get_exclusion 门闩：Ok 回执/Prepared 复活/未决卡死） |
| maintenance_fairness | **2**（health#≥show#、destroy#≥show# 饿死） |
| drop_full_queue | **2**（窗口不自行清理 ×2 个 + 拥有线程不退出，强计数 3≠1） |
| health_shutdown_pending_evidence | **6**（健康×3 + Shutdown×3） |
| **合计** | **34** |

## 7. 冻结完整性（v2 终态，供父会话复核 + Green 冻结基线）

- 原 9 测试函数逐字节未改：v2 终态提取哈希与 pre 一致，且与父会话 manifest **9/9 一致**。
- 生产前缀（`#[cfg(test)]` 之前）未改：SHA256 `112B9B2FFBB307D93828431323808B611D5C9433C0D27B886E6A2BA690606504`（三次提取一致）。
- **v2 整模块哈希（Green 冻结基线，取代 v1 的 324720B4…）**：`9D5A0C8B153E42143F92C9A9101C9C7D1D24B193A91DC028EEE61A00CEC99853`（2983 行）。
- 终态 6+1 家族测试全部默认 `#[test]`（无 cfg 门/ignore/测试钩子/新 API 残留）；`cargo check -p screen-rec` 不受影响（家族全在 cfg(test)）。
- v2 文件清单（v1 保留）：`family-red-behavioral-v2.log`、`family-red-structural-v2.log`、`violations-summary-v2.txt`、`integrity-pre.json`、`integrity-post.json`（v1）、`integrity-post-v2.json`、`capture-utf8.ps1`、`extract-integrity.ps1`、`drop-debug.log`、`drop-debug2.log`。

修正后由父会话 + watchdog 复核 v2 Red（报告/日志）后方可进入一次内聚 Green；本轮不实现生产。

## 8. watchdog REVISE 轮（v3，最终公共行为 harness 重写；最后一次夹具许可）

watchdog `ses_e4b1e98c9ffeExjc1a54xICxmh` REVISE + plan-reviewer 冻结/Drop/可观测性澄清（均非 v2 验收、无豁免）。一次内聚重写，仍是同一 6+1 家族、无新家族；仅 `region_border.rs` cfg(test) + 本报告/日志。

1. **`probe_full` 全量移除**（含全部调用、TokenState 写入、raw `Command` 构造、sender 锁）——它对 Green 的 TokenEntry 演化/cmdMutex 移除/Command 截止时间不兼容。允许的可观测性仅剩：只读 `Arc::strong_count(&mgr.shared)`（及 Drop 用例的 manager Arc 强计数）+ 已批准的私有提交内核；无生产 shim/新 API/测试钩子/私有字段构造。
2. **家族 2 重写为纯公共场景**：先公开 prepare 持有者+全部 Show 目标；拥有线程被**观察到的** Fake show 门闩持有；启动 4+4（> 容量 2）混合公共 Prep/Show 调用方，各自**公共就绪信号**（不窥队列）；公共观察窗（confirm 2s+500ms）内排队超时**或**立即满错均可（不钉赢家）；窗口内未返回=投递无界（按坏 ID 清单聚合）；持有至全部预算到期才放行；结算后全部候选**零**迟到 create/show/Prepared/Shown（四类坏 ID 清单）。6 个原始类别全部保留。诚实披露：首版就绪轮询在探测内消费信号（前提伪失败）→ 改为逐信号一次性消费标记后消除（fixture 自修复，证据 `v3-preview.txt` vs `v3-sub-preview.txt`）。
3. **家族 5（Drop）重写为纯公共场景**：容量 2；公开 prepare t1/t2/t3 + **未提交命令的 Prepared t_idle**；观察到的 Show 入场后恰好两个其他公共 show 调用（调用方**回执送达前显式释放 manager Arc**）；要求三份 **token 匹配** ConfirmTimeout（预算内、持有中；两提交恰满容量无竞争，与 Green 有界投递兼容）；断言外部 manager 引用=1 后有界 Drop 最后 manager（无新 shutdown）；放行后**全部窗口（含 t_idle）**消失 + 只读 Shared 强计数=1（线程退出）。无任何私有队列探测。
4. **家族 4 前置公共化**：t3 的 show 为唯一提交、容量 2 空闲 ⇒ send 不可能阻塞，就绪信号 + 一次性 300ms 调度宽限（单次等待，非概率重跑）。
5. 其余 4 家族契约、v2 脚本重置、捕获流程、内核（阶段 2 精确恢复 `#[test]`）全部保留。FamilyGuard/有界预算保留；终态无 cfg 门/ignore/钩子。

### v3 实测（两阶段 UTF-8 捕获；`family-red-behavioral-v3.log` / `family-red-structural-v3.log`）

- **阶段 1**（内核临时 `#[cfg(any())]` 不编译；staging）：exit=101，**原 9 通过 + 6 家族失败**，11.06s，全部前提成立（无"前置失败"违规）。
- **阶段 2**（内核精确恢复）：exit=101，**仅 E0425×4** `commit_if_current`（stdout 0 字符，不冒充行为）。
- v3 违规计数（坏 ID 清单随赢家组合浮动为允许；类别恒成立——4+4>2 保证 Prepare/Show 两类各有未返回者）：矩阵 **15**、公共投递 **6 类别**（Prepare 坏清单+Show 坏清单+迟到 create/Prepared/show/Shown）、仲裁 **3**、公平 **2**、Drop **2**（含未触碰 Prepared 窗口泄漏+线程不退出）、健康/Shutdown **6**。六缺陷家族全部复现，无虚假前提/夹具错误。

## 9. 冻结完整性（v3 RAW 字节级；`integrity-raw-v3.json` + `tests-tail-v3.rs`）

- **生产前缀 RAW 字节 = 父会话历史文件**：SHA256 `EC73830C229425369ACD7A53F0162A2DCF037F07C9365CB37ACD8D186D5DA3B5`（逐字节一致；anchor=`#[cfg(test)]\nmod tests {` 字节级搜索）。诚实披露：首版脚本用**字符**索引切**字节**（中文注释 3 字节/字致偏移错位）——修正为纯字节锚定后命中父哈希（v1/v2 的 112B9B2F 为 LF 规范化算法标签，正如父会话所判）。
- **RAW 测试后缀冻结**（anchor 行 `#[cfg(test)]\nmod tests {` → EOF；非 doc 注释、非整文件）：SHA256 `295A2AD6015B984371485ED85C5316426229F24036C17DB7EA020586BD4AA6D0`；副本 `tests-tail-v3.rs`。行尾：**LF-only**（CRLF=0，后缀 LF=2158；整文件 LF=3122），无 BOM；锚点字节偏移 38761。
- 整文件 RAW（另行参考）：`77F626BFAE24E8962D1B12CB11F611C5460DA8CF28BFDD306815BD5FDF81E32C`（136577 字节）。
- 原 9 测试函数 RAW span（fn 行起→闭括号行止，LF-only 下 raw==normalized）：9/9 与父 manifest 一致（`325D1463…`/`011EE7DA…`/`EC2F4BEF…`/`64D48DC8…`/`67C35428…`/`5C4C4395…`/`D25A8D7C…`/`21C56BC6…`/`2656534D…` 全列表见 `integrity-raw-v3.json`）。
- `cargo check -p screen-rec` Finished；无 cfg(any())/dbg/probe 残留；写入范围仅 `region_border.rs` cfg(test)+报告。
- v3 文件（v1/v2 全保留）：`family-red-behavioral-v3.log`、`family-red-structural-v3.log`、`violations-summary-v3.txt`、`integrity-raw-v3.json`、`tests-tail-v3.rs`、`integrity-raw-v3.ps1`、`v3-serial-probe.log`、`v3-preview.txt`、`v3-sub-probe.log`、`v3-sub-preview.txt`。

v3 公共行为 Red 待父会话 + watchdog 复核；Green 未尝试/未授权。

父会话已独立复制整文件、38,761 字节原始生产前缀和 97,816 字节测试后缀至 `C:\Users\elvis\AppData\Local\Temp\opencode\screenrec-007-b2-family-v3-parent-freeze-20261111\`，三者哈希均与上列一致；另与历史 Red 逐字比较九个原测试函数原始跨度，9/9 相同。上述后缀行尾计数及前缀哈希抄录已据实际命令校正，不修改测试。阶段 1 日志还记录新增测试夹具 `Caller.token` 未使用警告；与既有测试格式差异分别留作阶段后、测试作者负责的机械清理，不计为已解决，也不允许 Green 改写冻结测试或加入 blanket allow。
