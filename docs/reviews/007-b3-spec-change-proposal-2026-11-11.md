# SD-007-B3-1：桌面接线前的规格变更提案

- 日期：2026-11-11；状态：**Rev2 — 用户已批准方案 A；正式规格/实施计划复审待通过**。
- 用户在 question 中选择“批准方案 A（推荐）”，覆盖 §8 完整差异、15 条 AC/边界。已授权同步 PRD/SDD；本文件不替代正式规格/计划审核，不直接授权 Red/生产实现或运行。下文“拟议/批准前”保留审批时原文，不撤销本次批准。
- 原功能的画质、物理尺寸、帧率、共用光标、边框默认关闭等产品选择不变。Native compile/source 门已 CLOSED，但不是 Windows 运行验收；原 B2/Rev2 历史不重写。
- 输入：当前 SDD、`007-b3-wiring-recon-2026-11-10.md`、explorer 与同一 oracle 的只读核查；父会话复读下列关键源码。尚未编写 B3 Red，不能把本提案称为失败测试已修复。

## 1. 缺陷分诊与证据

| ID | 分类 / 规格位置、REQ | 实际证据与影响 |
|---|---|---|
| SD1 | 失败路径缺失/约束不能同时保证；PRD:18 AC-3、SDD:66/70，REQ-6/7 | hook 为 `FnOnce() -> ()`（route.rs:352–380、411–412）；`dispose` 2s 后可返回 CleanupPending/Fault（region_border.rs:1159–1192）；hook 返回后 `graceful_stop` 无条件调用 stop_capture 并继续收尾（route.rs:2727–2748）。有限等待、一定成功撤框、接口不变三者不能同时保证；PRD 的“无残留”也需要明确异常例外，不能只改下游文字。 |
| SD2 | 实施边界不足；SDD:48/50/64/68/70，REQ-5/6/7/8 | manager 当前仅八个方法；同步 dispose 含等待，没有快失效、全局鲜新准入、诊断快照和原子提交核对。Command 仅 Prepare/Show（region_border.rs:265–277）。仅快照后再 commit 会存在原生失效先发生、故障尚未派发的竞态。 |
| SD3 | 架构机制文字不一致；SDD:48，REQ-5/7 | 文字指定 WM_TIMER；实际单 owner 采用 Instant 周期 + 10ms 消息感知短等待（region_border.rs:852–906、941–1001、2308–2344），无 WM_TIMER/SetTimer。名义 250ms，不是实时上限；原生调用阻塞时不能保证按时执行。 |
| SD4 | 能力检查顺序文字不一致；SDD:44，REQ-4/5 | 文字先隐藏创建，实际先 build、DWM，再创建（region_border.rs:678、698、727）。实际更早拒绝不支持环境；不应为文字一致而重开已接受 Native 后端。 |
| SD5 | 呈现语义随 SD1 需明确；SDD:76/80，REQ-7/9 | UI app.js:1176 将 unavailable 显示为“异常关闭”；清理未确认时不能用该标签暗示已物理撤框。拟仅换成“范围边框：不可用”，详情明确未确认，布局/样式不变。 |

已有行为证据的限制：旧 `unit_region_border_health_failure_policy`、停捕获 one-shot/late-attach 与 rollback 测试支持各自已闭合阶段，不证明本次 B3 接线或上述失败语义。SD1/SD2 不是说旧测试执行失败，而是跨层源码揭示尚未实现/未明确的契约。

## 2. 推荐方案 A

正常成功路径仍保证：**拥有线程确认撤框，随后才停捕获/进入 remux**。

异常路径：hook 最多按既有 disposal 预算等待；确认失败/超时后，**允许既有停捕获及收尾继续**，避免无限录制/挂死 worker。同时必须：

1. 保留 cleanup-unknown、原始边框诊断与最近清理失败；不得标闭合/干净回滚。
2. 边框状态 unavailable；不保证窗口已撤下，不宣称此前帧无污染。
3. 对可能受影响的其他视频路保留 sticky 非终态警告，不停止其他路。
4. 未决原生清理、线程故障或本事务回滚未确认时，禁止全部新录制入口（含边框关闭、窗口/显示器、纯音频、托盘）。正常已在录的非所属路继续。
5. 正常清理后可以按权威状态重新准入；owner 已死且清理未知时，不自动重建 manager 假装恢复，需关闭进程后按既有恢复流程处理。

这改变的是**异常时的继续收尾语义**，不是承诺强制杀掉任意原生调用。250ms/2s 是调度与等待预算，不是 Win32 调用可被强制抢占的保证。

## 3. 拟议 SDD 差异（批准前不应用）

### 3.0 同步 PRD AC-3 的明确例外

原 `docs/prd/007-region-recording-controls.md:18`：

> 自定义范围提示框不得出现在录制成品中；停止、失败、取消后无残留。不能可靠排除边框时必须明确说明，不可假装已满足。

拟替换为：

> 正常运行时自定义范围提示框不得出现在录制成品中；正常停止、失败回滚或取消在清理确认成功后无残留。原生清理失败/超时时明确标为清理未知，阻止新录制，不宣称已撤框或成品无污染，允许既有停捕获/收尾继续。启动前不能可靠排除时不得展示；运行中失效须保留诊断及检查成品提示，不可假装已满足。

AC-3 仍映射 REQ-5/6/7；新增异常验收对应 B3-AC7/9/10/13。其余 PRD AC 不变。获批后同步 PRD Updated/批准记录，不在本次提案阶段编辑。

### 3.1 REQ-6 完整替换文本（只展开 Rev2 已批准提案内容，不新增合同）

```diff
- **REQ-6 事务与生命周期**：边框按应用 route id 与唯一 token 独立归属。启动失败/批量回滚、单路/全部停止、停捕获/目标丢失、运行失败、正常终态、应用退出均撤下并释放对应边框；不能等 remux 完成才撤框。旧路清理不能影响新路。UI 重载不创建重复边框。勾选边框但准备/显示失败则本批启动失败并回滚；未确认线程/窗口/事务产物清理完成时不得报告回滚成功。
+ **REQ-6 事务与生命周期**：边框按应用 route id 与唯一 token 独立归属。启动失败/批量回滚、单路/全部停止、停捕获/目标丢失、运行失败、正常终态、应用退出均触发对应边框失效与清理；正常清理成功时，撤框确认必须先于停捕获/remux。停捕获 hook 的清理确认失败或超时后，允许既有停捕获/收尾继续；保留清理未知、独立诊断和可能污染警告，阻止新录制，不假称已撤框或干净回滚。不增加无限等待、hook panic 或新的管线接口作为失败处理。旧路清理不能影响新路。UI 重载不创建重复边框。勾选边框但准备/显示失败则本批启动失败并进入回滚；未确认线程/窗口/事务产物清理完成时不得报告回滚成功。桌面事务 abort 未确认及纯音频启动后未提交的处置按 §3.3，不能由 native 已清理代替事务清理证明。
```

### 3.2 §3.2 能力顺序与健康调度

```diff
- 隐藏创建 → 可靠查询 Windows build（动态 RtlGetVersion，要求 ≥19041）→ 确认 `DwmIsCompositionEnabled` → 配置样式/物理几何 → `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)` → `GetWindowDisplayAffinity` 成功且精确为 `0x11` → 准备完成。
+ 可靠查询 Windows build（动态 RtlGetVersion，要求 ≥19041）→ 确认 `DwmIsCompositionEnabled` → 隐藏创建并配置样式/物理几何 → `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)` → `GetWindowDisplayAffinity` 成功且精确为 `0x11` → 准备完成。

- 不假设存在“排除失效回调”。显示中由同一消息线程每 250ms 的 `WM_TIMER` 检查 HWND、所需样式、物理矩形、DWM 和精确 affinity；`WM_DWMCOMPOSITIONCHANGED`、`WM_DISPLAYCHANGE`、`WM_DPICHANGED`、非预期样式/位置变化即时复查，非预期销毁判故障。显示前、已有边框时接受新录制前也复查。检查失败不自动修复继续：先在拥有线程撤框并使 token 失效，再通过故障通道交桌面命令层处理。检查是采样的配置健康，不能证明两个检查点之间零污染帧。
+ 不假设存在“排除失效回调”。显示中由同一拥有线程以单调时钟安排名义 250ms 健康周期，结合有界消息感知等待，检查 HWND、所需样式、物理矩形、DWM 和精确 affinity，不要求第二个 Win32 timer/线程；`WM_DWMCOMPOSITIONCHANGED`、`WM_DISPLAYCHANGE`、`WM_DPICHANGED`、非预期样式/位置变化即时复查，非预期销毁判故障。显示前、已有边框时接受新录制前也复查；新录制准入触发鲜新检查，不等待周期到期。检查失败不自动修复继续：拥有线程先使 token 失效并尝试撤框，再通过故障通道交桌面命令层处理；撤下未确认时保留清理未知。调度/原生调用可延迟采样，不保证硬实时上限，也不能证明两个检查点之间零污染帧。
```

保留原有健康项目、系统消息、故障不自动修复、只停所属路、采样限制等内容。

### 3.3 §3.3 增加单一 B3 policy bridge 边界

```rust
// 拟议 crate-private 桥接；具体类型由批准后的实现计划审核，不是新增管线 API。
pub(crate) fn invalidate(&self, token: BorderToken);
pub(crate) fn snapshot(&self) -> NativeSnapshot;
pub(crate) fn preflight(&self) -> Result<NativeSnapshot, BorderError>;
pub(crate) fn commit_if_shown<T>(
    &self, tokens: &[BorderToken], commit: impl FnOnce() -> T,
) -> Result<T, BorderError>;
```

- invalidate：复用同一 token 登记，不经队列、不等原生/worker；先失效，通知状态变化。拥有线程通过现有短等待轮次处理，不新增唤醒 actor/队列。
- snapshot：只读复制全局 dead/closing/pending 与 token 状态、原始原因、最近清理失败；不返回 HWND/GDI、可变登记或第二份清理权威。source_token 用稳定的不透明标识，不以 Debug 文本建立线形契约。
- preflight：在现有 owner 队列增加一个准入命令；鲜新检查所有 Shown 边框，再核对全局未决/关闭/死亡。即使没有本次边框或 tokens 为空，也不能绕过全局门。队列满/断开/截止不能授权启动，但不为拒绝本次请求而取消其他健康路。
- commit_if_shown：在短登记锁内检查全局条件及所需 token 仍 Shown，再做局部内存提交；回调不能原生调用、core stop、发布、等待或反向取锁。与 StartBatch Pending/Committed/Aborting 共同仲裁，不将旧 snapshot 当作提交许可。
- **空 token 与死亡串行化**：本次 B3 delta 明确允许在 owner-death 路径内、释放同一 registry 锁前设置失败门（优先复用既有 closing，不新增 Native 资源字段）。不能只依赖锁外 dead.store：即使没有 live token，死亡标记先线性化后，空 token 提交也必须拒绝。这是新增 bridge 义务，不回写旧阶段的失败历史。
- **句柄所有权与回调边界**：回调获准调用前，原始 `Vec<RouteHandle>` / `AudioOnlyHandle` 留在 guard 外的 owned Option 等容器中，由回调借用；禁止 move 进一个可能被拒绝并丢弃的闭包。guard 拒绝必须保留完整所有权供显式 abort/停止处理。回调仅为私有、预先校验的非 fallible 局部内存更新，不接受用户闭包；不得新增可恢复业务失败。成功/取消/原生失败的事务保证不扩展为任意 Rust panic 的事务恢复：意外 panic 不得返回成功或自动重试；若进程仍存活则按桌面故障阻断/未知状态处理并要求安全重启，不宣称部分内存提交已干净回滚。OOM abort/进程终止不承诺进程内恢复。具体外层故障标记与锁序留在实施计划中证明，不以 catch 后假成功代替。
- 保留既有 `snapshot_lock → routes` 顺序；复合提交的额外 batch/native 锁顺序在实施计划中固定。任何发布、core 调用和确认等待都在 native guard 外。
- 原始健康探测 NativeError 不再仅折叠成 ProbeError 枚举而丢失：内部保留原因及最近清理失败；桌面出口一律复用既有脱敏。
- 允许改变**已闭合 policy prefix 的有界 B3 接线部分**：上述方法/只读 DTO、一个命令及其分派、必要的健康复查复用/诊断与锁内 owner-death 失败门。保留实施前基线与原 22 测试，不声称原 prefix 继续逐字节不变。
- **不改**已接受 `windows_backend` 私有实现、BorderNative 九方法、pipeline 三个新增接口、HWND/GDI 所有权/线程模型、依赖或 Cargo feature；这不是续借旧 Native 修正预算。

### 3.4 §3.3 停捕获失败语义及 §4 错误表

```diff
- `on_capture_stopping` 是单一 one-shot hook：在小生命周期锁内注册；若停捕获已开始，在锁外立即调用并返回 false，启动不得显示该边框。正常停止、sidecar 退出在停捕获/收尾前调用，worker 结束有幂等兜底。hook 在管线锁外执行，仅取消/清理 lease，不重入 CommandsState；通过确认保证进入 remux 前撤框，不靠只等待最终结果的现有 spawn_monitor。边框异常派发在原生拥有线程之外调用 `request_stop_with_notice`，避免自身等待自身。
+ `on_capture_stopping` 是单一 one-shot hook：在小生命周期锁内注册；若停捕获已开始，在锁外立即调用并返回 false，启动不得显示该边框。正常停止、sidecar 退出在停捕获/收尾前调用，worker 结束有幂等兜底。hook 在管线/命令状态锁外执行，仅取消/清理 lease 并进行有界清理确认，不重入 CommandsState。确认成功时先撤框再停捕获/remux，不靠只等待最终结果的现有 spawn_monitor；确认失败/超时则保留 cleanup-unknown、边框诊断和可能污染警告，允许既有停捕获及收尾继续，不伪称已销毁/干净回滚，并阻止新启动。边框异常派发在原生拥有线程之外调用 `request_stop_with_notice`，避免自身等待自身。
```

同步 stop/tray 仍只快速失效并 request_stop。hook 不重入 CommandsState；通过 lease 的本地状态/既有命令层处理路径保留结果。原始停止首因仍只由 pipeline Shared.stop_notice 仲裁，清理错误不覆盖首因。退出仍只有边框 Shutdown，不新增“所有录制必须完成封装”。

错误表的超时/通道/故障行同步写明：尝试撤下不等于已撤下；保留可能仍可见及清理未知，不报告成功；只有已确认状态才能关闭故障现场。事务 abort 自身失败同样不能清除全局未决门。

#### 桌面事务未决门：独立于 NativeSnapshot

- CommandsState 的同一桌面事务登记保存未完成/未确认的 abort：批次 id、种类、失败原因及已知产物信息。不伪造 native token 或第二份 HWND 清理登记。
- 视频启动的显式 abort 进行中禁止新启动；`abort_started_routes` **Ok** 才能清除此事务的桌面阻断，随后仍须检查 native 门。返回 Err（包括超时、worker/文件清理错误）则锁存“事务回滚未确认”，即使 NativeSnapshot 已全 Destroyed 也不清除。
- 因该 API 消耗 handles、现有接口不能补足完整清理证明，本提案**不提供进程内自动重试/人工清除按钮**。该锁存保持到用户先安全停止其他录制、退出并重新打开应用；新进程进入既有恢复/检查流程。重启不是上次回滚成功的证明，不自动删除旧产物，也不把历史错误抹掉。
- 仅 native cleanup-unknown、且没有事务 abort 未决时，可在同一 native 权威登记确认收敛后重新准入；不能把它与上述桌面锁存混淆。

#### 纯音频已经启动、尚未提交时被拒绝

- 纯音频也登记 Pending 批次并经过空 token 原子 guard；stop-all 遇在途 audio startup 标 Aborting，句柄返回后不得登记成功。commit 若先获胜，保持既有 N-id 共享 handle 的正常停止语义。
- guard 拒绝/取消发生在 audio handle 已返回后：guard 外仍拥有唯一 AudioOnlyHandle；锁外调用现有 request_stop，然后**一次有界 wait_finalized，默认 2s**。这不是调用视频 abort，也不新增第四个 pipeline API/测试专用取消。
- 当前 `wait_finalized` 的 Ok 能证明 WAV 写线程已 join、成品已提交（route.rs:1438–1478），**不提供音频事务回滚/全产物删除或协调线程 join 的完整证明**。因此无论该等待成功或超时/失败，均不发布启动成功/不记住配置，不称干净回滚；保留可恢复/已生成 WAV，不在桌面层猜测归属后删除。
- 此类拒绝锁存上述桌面“事务回滚未确认”门到安全退出重启；等待成功时明确报告已知保留 WAV，失败时报告停止/产物状态未确认。已知路径经现有出口脱敏；可继续持有未提交句柄/登记以跟踪，不靠 Drop 冒充清理。
- audio startup 前已取消且尚未调用管线时，不制造产物未决锁存。纯音频不会收到像素污染 capture_warning。

### 3.5 §3.4 与 UI 文案

- unavailable 包含健康故障与撤下未确认，不表示物理窗口一定已消失；closed 仅由正常撤下确认产生。
- 不改现有控件、CSS 或布局。唯一拟改标签：`范围边框：异常关闭` → `范围边框：不可用`；诊断说明具体未确认状态及检查成品提示。
- 保留 `{rect:{x,y,w,h}, quality,fps,cursor,border,border_error?}`、顶层 revision 与 capture_warning 契约；所有真实状态/诊断/终态出口从更新后 slot 投影。无诊断不凭当前 UI 配置捏造。

## 4. 测试计划差异与验证 affordance

### 新增/加强

- 新 B3 测试与原 22 测试分模块；不修改后者的断言、屏障或结果预期。
- 使用一个**私有、窄范围的生产启动驱动 seam**，使相同启动顺序/所有权转移逻辑可以接 real handles 或受控 test handles；生产绑定现有 AppHandle、pipeline 三 API、同一个真实 manager。不是第二套假启动算法、通用事件框架、持久诊断面或新依赖。
- 该 seam 供确定性验证真实编排逻辑中的 prepare→start→hook→show→commit/abort；仅测试纯 StartBatch 枚举、DTO 或另写一套模拟算法不足以验收。具体签名/锁序须在实施前 plan review，若无法在范围内实现则停下，不用新增第四个 pipeline API 解决。
- manager 使用受控 FakeNative/barrier；测试不创建真实窗口、不动用户桌面。Core 三 API 的已有行为证据与新增真实绑定源码检查共同覆盖跨层；真实 Windows/Tauri 仍需后续 L2。

### 已有测试的允许变化（审批范围明确）

- `commands::tests::event_payload_shapes_match_frontend_contract`：为真实 route_state/route_error/route_finalized 增加 revision 的固定示例；原 event/id/state/code/message/severity/path 断言保留，region/diagnostic 缺省继续省略。route_level / recovery_found 不强加路级 revision。
- 现有 snapshot/Channel/RouteSlot 测试只补新字段构造与 revision 断言；不得删掉串行化、首因或终态断言。质量/DTO 的旧断言不改。
- UI `tests/ui/region_controls.test.cjs`：保留 46 项行为；仅将涉及 unavailable 标签的预期改为“不可用”，新增 `B20_unavailable_does_not_claim_destroyed`。B19 的去重/独立诊断/数据不变断言不减。
- 没有测试被删除、跳过或降低边界。若发现其他旧测试缺陷，仍需另给证据并确认，不能据本提案任意改红测试。

## 5. 编号验收条件（每条均映射 REQ 和命名测试）

| AC | Given / When / Then | REQ / 测试 |
|---|---|---|
| B3-AC1 | 不支持 build/DWM；请求含边框并准备；在隐藏创建/显示前拒绝，已有路不被停；不含边框且没有故障现场时不额外施加 19041 边框门槛 | 4/5/6/7/8；`unit_b3_preflight_rejects_before_create` |
| B3-AC2 | 已有健康 Shown；在 250ms 周期未到时请求新录制；owner 鲜新检查而非读缓存，无第二调度器 | 5/7；`unit_b3_admission_forces_fresh_health`；保留 `unit_region_border_health_failure_policy` |
| B3-AC3 | dead/closing/pending 或桌面事务 abort 未确认；从视频/边框关闭/纯音频/托盘请求；pipeline 不启动、无成功事件/记忆配置；即使 tokens 为空也检查已线性化的死亡门，准入超时不取消其他健康路 | 6/7/8；`unit_b3_admission_blocks_all_start_paths`、`unit_b3_empty_token_commit_owner_death_linearized`、`unit_b3_preflight_timeout_does_not_cancel_healthy_routes` |
| B3-AC4 | 原生操作被 barrier 卡住/队列满；同步 stop 或 stop-all；只失效/请求停止、不等 Native/worker | 6；`unit_b3_fast_invalidate_does_not_wait` |
| B3-AC5 | Pending 批次；stop/hook/native 失效或空 token owner-death 与 commit 竞态；正常可处理路径只可能整批提交或进入整批 abort，故障通道延迟也不能提交失效 token，不把 abort 发起等同清理成功 | 6；`unit_region_start_batch_commit_races`、`unit_b3_native_invalidation_precedes_dispatch_commit`、`unit_b3_empty_token_commit_owner_death_linearized` |
| B3-AC6 | 清理成功；停捕获 hook；确认撤框先于 capture-stop/remux continuation，重复/迟到 hook 不重复显示 | 6；`unit_b3_hook_dispose_before_capture_stop` |
| B3-AC7 | 清理超时/owner 死亡；停捕获 hook；按方案 A 允许既有收尾继续，同时 unavailable/cleanup-unknown/sticky 诊断及全局阻断，不报 Destroyed/回滚成功 | 6/7；`unit_b3_hook_cleanup_unknown_preserved` |
| B3-AC8 | 显示/批量启动失败或 guard 在调用回调前拒绝；driver 仍拥有完整原 Vec，所有 lease 失效后调用既有 abort；Err 后 native 已清理也不能清桌面阻断，进程内重试仍拒绝 | 6/8；`unit_b3_start_driver_owns_handles_until_commit`（含回调未调用/原 Vec 可 abort）、`unit_b3_abort_cleanup_failure_stays_blocked`（含 native 清理、重试及重启保留产物） |
| B3-AC9 | 源边框故障；其他 pending/活动/已终态视频区间与可能可见期相交；只停所属路，其他路保留非终态警告；纯音频不记像素警告 | 7；`unit_region_border_fault_warning_keeps_other_routes` |
| B3-AC10 | 先有目标丢失/其他首因，另有边框原始及清理错误；终态/快照/事件；首因、独立诊断和脱敏同时保留 | 7；`unit_region_border_snapshot_and_notice`、`unit_b3_border_diagnostics_redacted_and_sticky` |
| B3-AC11 | odd/负坐标合法区域及配置后改动；提交/重载/同状态更新；w/h 为实际取偶物理尺寸，质量/fps/cursor 冻结，revision 不回退、旧 shown 不复活 | 2/7/9；`unit_b3_frozen_region_metadata_matches_crop`、`unit_route_metadata_revision_merge` |
| B3-AC12 | 纯音频 N id 共享 handle；停止单 id/全部或退出；保持成簇停止及 WAV 映射，退出不强加全部录制收尾 | 6/8；`unit_b3_audio_grouping_and_exit_policy_preserved` |
| B3-AC13 | cleanup-unknown；UI 活动/终态卡片；标签只说“不可用”，诊断不重复、不宣称已撤框、旁路状态不改变 | 7/9；`B20_unavailable_does_not_claim_destroyed`、既有 `B19` |
| B3-AC14 | 应用本次 B3 delta；比较基线及回归；Native 后端/旧 22 测试/pipeline 三 API/依赖/图标/后台命令修复均保留，旧行为不得以放宽断言维持 Green | 1–9；`review_existing_changes_preserved`、旧 22 策略回归及既有 commands/UI 回归 |
| B3-AC15 | audio handle 已返回但未提交；空 token guard 拒绝或 pending stop-all 获胜；原句柄被显式停止/至多等待 2s，无成功事件、保留 WAV/未知诊断并锁存桌面阻断；commit 先胜仍保持 N-id/WAV 顺序 | 6/7/8；`unit_b3_audio_post_start_rejection_stays_unresolved`（覆盖 finalized/timeout/error、重试阻断、无视频 abort）、`unit_b3_audio_grouping_and_exit_policy_preserved` |

## 6. 边界、限制、兼容与回滚

- **空/非法输入**：维持既有整批校验，空请求/非法 quality/inner null/非区域 region_options 不静默降档；合法零边框批次仍查全局准入。旧请求默认 hd/边框关闭、显式 cursor=false 保留。
- **顺序/并发**：预分配不可复用 ids/token；原 Vec handles 到 commit/abort 才转移；挂 hook 前已停、重复 hook 返回 false、显示后停、提交边界停、stop-all 遇在途 start、native 已失效但 dispatcher 尚未到达、UI 重载/终态后故障派发均测试。不可持 batch/routes/snapshot 锁等原生或 join。
- **可能可见期**：从调用 show 前保守开始，到拥有线程确认销毁才结束；确认未知则保持开放。与视频“请求开始→观察终态”区间取交集，不新增几何重叠框架、不追溯声称无污染。
- **失败**：队列满、迟到确认、native thread 死亡/阻塞、cleanup error、文件/worker 回滚未确认均不得假成功；独立诊断不覆盖原 stop_notice。hook 不无限重试、不 panic，不新增第四个 pipeline API。桌面 abort 未决不由 native 清理成功解除；音频启动后被拒绝采用明确保留产物/重启的保守路径。
- **平台**：仅 Windows；边框仍需真实 build≥19041、DWM、精确 affinity 0x11。无新依赖/feature。150% DPI/负原点（设备允许时）/屏幕边缘/多路 WGC 实际像素、焦点/穿透仍需安全时段 L2，未执行/环境缺失不算通过。
- **预算**：prepare/show 及 preflight 沿用 2s 确认默认；dispose 2s；音频 post-start 拒绝后只等待一次 2s；健康名义 250ms。快失效只短锁/状态通知、不做 native/worker 等待；不把 OS 调用、线程调度或视频核心 abort 的既有等待伪称可抢占。snapshot/诊断不用逐帧轮询。
- **兼容**：不改变画质/尺寸/音轨/encoder fallback、Settings 持久化、manifest v1 或恢复重编码。旧字段缺省仍兼容；新 revision/诊断为出口扩展，前端保留已验证的旧数据合并护栏。
- **回滚**：保留 B3 前完整源副本/哈希。若失败只撤销本次隔离的 B3 delta，保留用户已有图标/后台命令及已闭合 A/B1/UI/Native 工作；不 reset、不清理用户产物、不自动删除残留录制。没有数据迁移；不是通过回滚文档抹掉历史失败。
- **范围外**：Native 后端重写、unsafe Send/Sync、第二 HWND owner、额外 timer/actor/通用事件框架、真实鼠标方案变更、UI 重设计、依赖变动、强制关闭当前录屏应用、安装/提交/推送。

## 7. 影响、工作量、替代与后续门

- 规格变更：PRD AC-3 的明确异常例外；SDD REQ-6、§3.2/3.3/3.4、错误表及测试映射；获批后更新日期/变更记录，再做实质性 spec 的 plan review。审批前原 Approved PRD/SDD 不改。
- 实现范围：commands.rs、lib.rs、region_border.rs 的**非 windows_backend policy bridge**，对应测试；UI 只允许上述准确性文案及相应测试，API/使用文档同步。可用一个私有测试 seam，但不能新增生产模块框架或依赖。
- 风险/工作量：调度/能力顺序是小型文档对齐；bridge 与整批所有权/并发是较大集成工作，须独立 bridge Red/Green，再做事务/状态接线，不能按“小修”跳过门；没有硬件时仍有运行受阻风险，不估算为已完成。
- **方案 B（不推荐直接实施）**：要求无论失败多久都确认撤框才允许停捕获/remux。必须另设计中断/终止契约并重新审批可能的 pipeline 变化；不可用无限等待、hook panic 或隐式强杀冒充保证。
- **方案 C**：暂停 B3，保留当前全部现场；功能不能标 Implemented。
- 计划批准后：@plan-reviewer 审核完整更新规格/实施计划，watchdog 检查点；再派 test-writer 写 Red，Green 不改测试。发现新 spec/测试缺陷仍先分诊并获批，不自动改红测试。
- 有界 focused 验证候选：`cargo test -p screen-rec --lib b3_`（新模块过滤）；actor 变化须另跑原 `region_border::tests` 回归；commands/UI 运行各自受影响文件。执行者只跑所属检查；父会话汇合后一次完整 fmt/workspace/前端检查，@acceptor 独立终验。
- 真实 Tauri/交互 L2 仍须另安排安全时段与 operator console，仅操作测试自己的窗口；本提案不授权启动/关闭用户录屏应用。所有缺失运行证据仍记录 pending，不能以编译/源码代替。

## 8. 请求批准的精确范围

批准**方案 A**意味着同意以上 PRD/SDD 差异、15 条 AC/边界、四个 crate-private bridge 能力及锁内 owner-death 门、对旧 policy prefix 的独立 B3 delta 与必要回归预算、桌面 abort 未决/音频 post-start 拒绝时的保守重启路径、明确列出的测试契约更新及唯一 UI 标签修正。允许获批后更新 PRD/SDD 并重审，再进入受审查的 B3 TDD；**不授权**改变已接受 Native 后端/九方法、第四个 pipeline API、依赖/feature、任何真实桌面执行、安装、提交或推送。

用户现已明确批准方案 A；此前提案技术批准只表示可提交审批，不是正式规格/实施计划批准或最终验收。若后续审查发现无法在这些边界内满足 AC，先分诊再请用户决定，不默许扩围。

## 9. 提案技术审查记录

- Rev1：同一 plan-reviewer 返回 NEEDS REVISION，四项源码推理阻断，不是新执行的测试失败：空 token/死亡串行化、guard 拒绝的句柄所有权及 panic 边界、独立桌面 abort 未决门、纯音频 post-start 拒绝。
- 父会话全部采纳，Rev2 一次内聚补齐以上契约与命名测试；补读 audio-only 的公开句柄及协调线程源码，不将 writer join/WAV 提交误说为事务产物回滚或 coordinator join。
- Rev2：同一审核者完整复读后 **APPROVED FOR USER PROPOSAL**；四项阻断均解决，无额外阻断。明确要求向用户突出有界清理后继续收尾、桌面未决可阻止所有新录制直到安全重启、音频等待成功也可能保留 WAV。具体类型/复合锁序/存活进程的 panic 故障栏在获批后的正式计划复核，不得弱化本合同。
- 父会话仅将已审合同的省略性旧/新引文展开为原文完整段落，未新增行为或修改 Approved PRD/SDD、代码、测试。
- Watchdog 最终 **GO — 可提交用户审批**：核对 Rev2、15 条 AC/命名测试及边界、历史门禁与现场；不授予 spec/测试/代码修改权限。批准问题必须突出继续收尾、桌面未决到安全重启、音频 WAV 保留以及 policy prefix 的明确扩展授权。
- 下一门是用户显式批准/拒绝/缩小范围；获批后才更新 PRD/SDD 日期并正式重审，之后才可能进入 Red/Green。本 GO 不是用户或最终验收。
- 后续用户答复：**“批准方案 A（推荐）”**。父会话据此同步 PRD/SDD v2；正式完整规格/实施计划审核仍待通过，代码/测试尚未修改，真实桌面仍未获本次授权。
