# 007 TDD-B2 重开 Red 报告（六类补充证据；REQ-6/7 + D-001..004 + 截止/门闩/诊断保留）

- 日期: 2026-11-11
- 依据: docs/reviews/007-b2-restart-transition-plan-2026-11-11.md（plan-reviewer APPROVED，含 §7 条件）；docs/test-fix/2026-11-11-007-b2-lifecycle.md（旧 STOP 0/16 不重置）。
- 角色: 原 native 测试作者（重开 RED ONLY）。写入范围：`region_border.rs` **测试后缀**（Fake 默认 None 扩展 + 六个 restart 测试）+ 本报告 + 批准临时目录诊断副本。**未触碰任何生产代码**。
- 关键结论先行：仓库内运行（入口遮蔽）**0/6**，如实记录为前置失败；批准的**临时诊断副本**（仅补唯一未过期 `Preparing` 放行臂）下六类全部暴露**真实行为缺陷**（11 项违规，逐条见 §3）。诊断副本结果**不是**生产 Green / Tauri 集成。

## 1. 交付物

| 内容 | 性质 |
|---|---|
| `region_border.rs` 测试后缀追加：`FakeState.dwm_gate`/`wait_gate`（默认 None）+ `is_composition_enabled`/`wait_wakeup` 门闩支持（记录在 state 锁内、等待在锁外）+ `mod restart`（六测试 + 自足助手） | 测试（旧 16 项函数体零改动） |
| 临时目录 `screenrec-007-b2-restart-red-20261111/`：仓库遮蔽运行日志、诊断副本（`region_border_unmask.rs`）、补丁记录、编译/运行日志、完整性 JSON | 批准的诊断工件 |

允许的可观测性只用：公开 API、Fake 操作日志（入口可观察）、channel/门闩、只读登记诊断（`original_cause`/`cleanup_failure`）、已批准的私有 `wait_reply` 过期语义直测（token 由**真实** prepare 建立，测试只造回执 channel）。无 raw Command、无 token map 写入、无 sender 锁、无生产钩子。

## 2. 六测试 → 契约映射（REQ/决定/不变量）

| 测试（`tests::restart::`） | 契约 | 决定性观察 |
|---|---|---|
| `unit_region_border_restart_invalidate_before_destroy` | REQ-6/7、D-001、不变量 2 | 健康失效→destroy 门闩入口可观察后：status 必须 `PendingCleanup`（不得 Shown）；未决阻止新 prepare；放行收敛+新路恢复 |
| `unit_region_border_restart_show_error_not_shown` | REQ-6/7、D-004 | show Err→清理门闩期间不得 Shown；回执保留原始失败；销毁失败未决+诊断；清错收敛。**局限**：阻塞观察不证明"从未瞬态 Shown"，Err→提交顺序由源码复核补足 |
| `unit_region_border_restart_owner_death_with_live_window` | REQ-6/7、D-002、转换表 owner-death 行 | 真实 A prepared/shown 后 owner panic：status 非 Shown、dispose 等待者 Fault、故障通道通知所属 token；**不断言** Destroyed/资源清理（owner 死亡时按契约未知）；registry 锁毒化恢复属源码审查边界（fake 锁不毒化：panic 在锁外） |
| `unit_region_border_restart_capability_cancel_deadline` | REQ-6、D-003、不变量 4/6 | 能力查询门闩入口可观察后：(a)并发取消 (b)跨过入场截止；返回后 **create×0**（不以创建后销毁替代"不再创建"） |
| `unit_region_border_restart_queued_admission_rechecked` | REQ-6/7、不变量 5、队列时间边界 | B 确实入队（公开满队列证人：容量 1，两公共竞争者，得"队列已满"Err 者为落选 C，另一者=B，动态判定不钉线程）+ 仍在期限（confirm 1.5s ≫ 观察窗）+ 无独立取消；放行同轮：C 收敛（无窗口→Destroyed）→ A 健康失效清理失败保持未决 → B 到 owner：**零 create、被拒**；顺序证据 destroy(A)<create(B)。B 超时/C 未收敛 ⇒ 前置失败不构成证明（如实记录） |
| `unit_region_border_restart_ack_and_diagnostics` | REQ-6/7、不变量 6/7、截止/诊断 | (a) 已过期+已排队 Ok 的回执不得成功且失效 token（直测生产 `wait_reply`，真实 token）；(b) 原始错误+销毁错误注入→未决期双诊断在→清错收敛后**双诊断仍须保留**（清理成功不抹历史） |

## 3. 实际运行证据（UTF-8 原始日志 + 真实退出码）

### 3.1 仓库内（入口遮蔽，一次运行如实记录）

`cargo test -p screen-rec --lib unit_region_border_restart_` → **exit 101，0 passed / 6 failed**，4.04s。全部失败于 `require_prepare` 前置（`InvalidToken(1)`——已知的 0/16 入口遮蔽），消息明示"非六类行为证据"。日志：`repo-masked-restart-run.log`。

### 3.2 诊断副本（唯一单臂 unmask；非生产 Green/非 Tauri 集成）

- 工具失误披露：第一次 unmask 脚本把 `` `n `` 字面写入补丁——放行臂落在注释行内（编译通过但无操作），副本仍遮蔽。属**作者工具错误**，按预算内的一次夹具纠错：脚本改为显式换行拼接（补丁语义不变，仍唯一单臂），重生成/重编译/重采。**诚实更正（watchdog v2）**：首试的派生副本/编译/运行日志已被纠错时**覆盖**，未单独保留；本目录现存均为纠错后的最终产物（其仅存的首试痕迹是当时诊断中引用的字面 `` `n `` 行，非独立文件）。首试结论（副本仍遮蔽、0/6 全为前置失败）以会话记录为准，不伪称有独立日志。
- 副本与仓库差异**唯一**：`handle_prepare` 插入一行未过期 `Preparing => None` 放行臂（锚点唯一性 count=1 已证；`unmask-patch.txt`/`unmask-manifest.json`）。测试后缀逐字节相同（`SuffixIdentical=true`）。+160 字节（50,944B 前缀 → 51,104B 派生前缀）；派生前缀 `82D82AE47AAD9E19D103E496246BDFC6A5A34B10CF9D5AA1817B21D7EE7A40AB`，仓库前缀不变。
- `rustc --edition 2021 --test region_border_unmask.rs --crate-name region_border_unmask` 编译通过（警告为 1× `unused_mut` 类（variable does not need to be mutable）+ 1× `field token is never read`，非"两个 dead_code"——如实更正）。运行 `unmask_tests.exe unit_region_border_restart_ --nocapture --test-threads=1` → **exit 101，0/6，5.51s**，失败全部为**真实行为断言**（无前置失败）。**本轮结果已被 §7 修正轮取代**（capability B 当时为无 owner 收敛证明的假通过；queued 角色钉定）：

| 测试 | 真实违规（摘自 `unmask-violations.txt`） | 数 |
|---|---|---|
| invalidate_before_destroy | 销毁进行中 status=Shown（D-001）；新 prepare 未被未决阻止（得到 `ConfirmTimeout(2)`＝已受理后超时，而非入口拒绝） | 2 |
| show_error_not_shown | show Err 后清理期间 status=Shown（D-004） | 1 |
| owner_death_with_live_window | 死亡后 status 仍 Shown（D-002）；故障通道无通知（`Err(Timeout)`） | 2 |
| capability_cancel_deadline | 子场景 A：取消后 create×1（D-003）。**子场景 B 两断言意外通过**（create×0）——如实记录为不确定项，交源码复核；D-003 证据由子场景 A 承载 | 1 |
| queued_admission_rechecked | A 未决时 B create×1（owner 端准入复查缺失）；B 回执 `Ok(())`。**全部前提成立**（满队列证人命中、B 在途、C 收敛、A 未决、destroy(A) 先于 create(B)） | 2 |
| ack_and_diagnostics | 过期+排队 Ok 仍成功返回 `Ok(())`；过期成功未失效（Prepared）；收敛后清理失败诊断被抹去（违反不变量 7） | 3 |

**合计 11 项真实行为违规**，覆盖 D-001/002/003/004 + 排队准入 + 回执截止/诊断保留全部六类。

## 4. 完整性（供父会话复核 + 新冻结）

- **仓库生产前缀逐字节未动**：SHA256 `058CC7E8246D770EA1E7EA5637E5A1B352FB57339C5A7FBC0A96C8DA29C3F3B9`（50,944B；锚点 `#[cfg(test)]\nmod tests {` 字节级；unmask 前后三次一致；本行首轮曾截断错写，已按 `integrity-final.json` 更正为完整 64 位）。
- **旧 16 项函数 RAW span 未动**：与父会话 `baseline.json` 16/16 全部一致（`integrity-final.json`，`SixteenRawAllMatch=true`）。
- **新整个测试后缀冻结**（§7 修正轮；旧 v3 后缀 `295A2AD6015B984371485ED85C5316426229F24036C17DB7EA020586BD4AA6D0` 与首轮未验收 `6B8B0540CC2A6B9CB1B25D65CCF1DC5DC985D2346036CA49B59EF3CD1AEED9B9` 均为历史）：SHA256 `6FB2D16C54B12D39E916015F78DA0453176D69EEA702DDB4A388BE514149102A`（仓库=诊断副本逐字节相同）。
- 整文件参考哈希：`integrity-final.json` `WholeFile`。正常构建 `cargo check -p screen-rec` → Finished（restart 全在 cfg(test)）。
- 写入范围仅 `region_border.rs`（测试后缀）+ 本报告 + 临时目录；无 lib/Cargo/deps/B3/ui/旧报告改动；无全量 suite/Windows/L2/交互/提交。

## 5. 不确定性与边界（不猜测）

- capability 子场景 B（跨截止）在诊断副本下两断言通过（create×0）：不解释为缺陷已修，记为不确定项交源码复核（子场景 A 已承载 D-003 证据）。
- show_error_not_shown 的阻塞观察证明稳定边界而非"从未瞬态 Shown"；Err→提交严格顺序依赖 §6 源码复核（plan §4/§7 既定分工）。
- owner 死亡后的真实 HWND 回收、registry 锁毒化恢复、零污染帧：不在 fake 策略测试证明范围（源码审查 + L2）。
- 诊断副本运行≠生产 Green：仅用于暴露被入口遮蔽的真实行为；16/16 在副本下的通过与否**未测、不宣称**。

## 6. 下一步（父会话编排，非本 Red 权限）

父会话读取本报告 + 全部工件 → watchdog 检查点 → executor-backup 一次集中生产重构（新冻结后缀 `6FB2D16C…` 完全不改）→ 聚焦验收（22 项：16+6）+ 源码契约复核（§7 逐条）。任一失败即 STOP。

## 7. watchdog REVISE 语义修正轮（最终一致性修正；一次完整通过，本轮结果为权威）

watchdog `ses_e4b1e98c9ffeExjc1a54xICxmh` REVISE + plan-reviewer NEEDS_REVISION 授权**一次**内聚测试语义修正；§3.2 首轮结果被本轮取代。五项修正全部落实（仅测试语义，零生产改动、旧 16 项零改动、无新增家族）：

1. **QUEUED 真动态角色**：两个公共 prepare 候选角色不预钉——<1s 绝对有界窗内恰一者早退（满队拒绝=C，5s confirm ⇒ 窗内不可能自身超时），另一者在途者=B（确已入队：容量 1+owner 被持+队列初始空）。期限下界在公共调用**前**记录；B 回执以剩余下界为 recv 预算（到达必早于下界，结构性保证）且**不得**为自身 ConfirmTimeout。owner 门闩入口改为**显式事件**（FakeNative 仅测试可见的 `wait_gate_enter`：捕获 Some(wait_gate) 时同临界区记录，等待在锁外；默认 None 不影响旧 16 项），取代首轮"wait 计数稳定"猜测。B 回执时刻快照必须 C=Destroyed、A=PendingCleanup；顺序证据 destroy(A)<create(B)。守卫 shutdown 仅在观测完成后；A 存活至观测结束，注入清除后收敛。B 超时/双候选早退/C 未收敛 ⇒ 前置失败（不构成全局准入证明）。
2. **ACK 竞态语义**：过期失败单次快照接受 `PendingCleanup` **或** `Destroyed`（owner 可能已收敛），仅排除 `Prepared`/`Shown`——移除非法顺序契约，不放宽意图（仍须 Err、不得成功）。
3. **CAPABILITY owner 权威收敛**：A/B 两子场景放行后先轮询 `status==Destroyed`（单 owner ⇒ 收敛后无迟到 create 可能）再读 create 计数；观测期间不触发守卫 shutdown（避免掩盖后续 create）；无 owner 收敛证明的纯时限计数不作为缺陷证据（记观测失败）。
4. **DEATH 观测**：保留触发 prepare 回执通道；以 fake create 入口 + **只读 `mgr.shared.is_dead()`**（plan-reviewer 明确批准）观测死亡，**删除**首轮"额外 prepare 轮询当死亡证明"（任何 Fault 都可能在死亡发布前经队列/通道返回）；故障收集用单一绝对截止循环直到 A token 出现（其他 token 故障可先到，无首事件顺序契约）；不 assert Destroyed/资源清理；registry 锁毒化归源码审查。
5. **文档/证据更正**：§4 前缀哈希补全 64 位（首轮截断错写）；50,944B/51,104B（+160）字节数更正（首轮曾误写 160,944B）；rustc 警告如实为 `unused_mut` 类 + `field token is never read`；首轮"两次运行日志均保留"更正为**首试产物已被覆盖未保留**（见 §3.2 诚实更正）；首轮 masked 失败描述更正：capability 用例在遮蔽下的失败是"未观察到 dwm 入口"（bg prepare 回执 InvalidToken 未先断言），非字面 require_prepare 前置。

### 修正轮实测（新目录 `screenrec-007-b2-restart-red-corrected-20261111/`；首目录原样保留）

- **仓库遮蔽运行**（修正后 6 项，单次）：exit 101，**0 passed / 6 failed**，4.03s——全部入口遮蔽前置失败（如实记录；capability 为 dwm 入口未观察到）。`repo-masked-restart-run.log`/`masked-summary.txt`。
- **诊断副本**（重生成：同一唯一放行臂，锚点唯一 count=1，+160B，派生前缀 `82D82AE4…`；测试后缀逐字节相同）：`rustc --test` 编译通过（2 警告同上）；运行 exit 101，**0/6、零前置失败、六项全部真实缺陷——合计 12 项真实违规**（首轮 11 + capability B +1，与既知基线一致方向）：

| 测试 | 真实违规 | 数 |
|---|---|---|
| invalidate_before_destroy | 销毁进行中 Shown（D-001）；未决未阻止新 prepare（ConfirmTimeout(2)=已受理后超时） | 2 |
| show_error_not_shown | show Err 清理期间 Shown（D-004） | 1 |
| owner_death_with_live_window | 死亡后仍 Shown（D-002）；故障通道无 A 通知（`A 故障=None`，先行 0 条） | 2 |
| capability_cancel_deadline | **A 与 B 均**：owner 收敛后 create×1（D-003——首轮 B 假通过已由收敛证明修正捕获） | 2 |
| queued_admission_rechecked | B 被受理 `Ok(())`；A 未决时 B create×1。前提证明数据（日志非静默）：`C=tok1 早退 Err(Fault("队列已满"))；B=tok2 在途=true；期限下界剩余 4.99s`；B 回执时刻快照 `C=Destroyed A=PendingCleanup`；destroy(A)<create(B) 顺序断言通过 | 2 |
| ack_and_diagnostics | 过期+排队 Ok 返回 `Ok(())`；单次快照 `Prepared`（非法成功态）；收敛后清理失败诊断被抹去 | 3 |

### 修正轮完整性

- 仓库生产前缀逐字节未动：`058CC7E8246D770EA1E7EA5637E5A1B352FB57339C5A7FBC0A96C8DA29C3F3B9`（50,944B）。
- 旧 16 项 RAW span：与 `baseline.json` **16/16** 一致（`integrity-final.json`）。
- **权威测试后缀冻结**：`6FB2D16C54B12D39E916015F78DA0453176D69EEA702DDB4A388BE514149102A`（仓库=诊断副本）。
- 派生副本**不是**生产 Green / Tauri 集成；未在副本内做任何第二处生产修改或生命周期修补；无生产自动补丁、无第二次测试重写。
- 首轮目录 `screenrec-007-b2-restart-red-20261111/` 未覆盖（mtime 核对）；父会话未验收后缀拷贝位于 `screenrec-007-b2-restart-red-unaccepted-parent-20261111/tests-suffix.rs`（首轮状态）。

