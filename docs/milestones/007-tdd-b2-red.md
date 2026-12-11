# 007 TDD-B2 红测试报告（范围边框原生策略/协议；REQ-4/5/6/7 + §3.2/§3.3）

- 日期: 2026-11-10
- 规格: specs/007-region-recording-controls.md（Approved；@plan-reviewer 复审 APPROVED + 用户批准完整方案）。本红覆盖 §7 任务 3 中归本作者的子集：`src-tauri/src/region_border.rs` 模块的**策略/协议层**测试（§3.2 能力门槛/样式/几何/健康检查 + §3.3 边框归属协议/超时/队列/失效）。
- 角色: Test Writer（TDD-B2 RED ONLY）。**只写测试**：无生产实现、无依赖/Cargo feature 变更、无 UI/命令层改动、无 git 提交、未跑 `cargo fmt --all`/全量 `cargo test --workspace`。
- 写入范围: 新增 `src-tauri/src/region_border.rs`（仅 `#[cfg(test)]` 测试模块 + 夹具）；`src-tauri/src/lib.rs` 追加 6 行 `#[cfg(test)] mod region_border;` 测试期声明（用户已有注释/图标改动逐字保留）；本报告。未触碰 commands.rs/route.rs/sidecar.rs/ui/deps/spec。
- 完整原始日志: `C:\Users\elvis\AppData\Local\Temp\opencode\007-b2-red\red1-screenrec-region-border.log`、`red2-fixture-compile-check.log`。

## 1. 交付物

| 文件 | 性质 | 内容 |
|---|---|---|
| `src-tauri/src/region_border.rs` | **新增**（纯测试，1025 行） | `#[cfg(test)] mod tests`：可控 fake 适配器（FakeNative/Gate/操作日志/窗口登记）+ 9 个测试（含 spec §5 点名的 `unit_region_border_lifecycle_rollback`、`unit_region_border_health_failure_policy`）。无任何生产实现体 |
| `src-tauri/src/lib.rs` | 追加 6 行 | `#[cfg(test)] mod region_border;` 测试期编译声明（不影响正常构建/发布；生产接线在 B3） |
| `docs/milestones/007-tdd-b2-red.md` | 新增 | 本报告 |

夹具原则（spec §3.2「可控适配器」已批准）：测试用**最小原生操作 fake**（`BorderNative` 的脚本化实现 + 手动门闩）强制各类结果——不执行任何真实 Windows 操作（无真实 HWND/affinity/捕获/焦点窃取）；仅用 stdlib（channel/Mutex/Condvar/线程），零新增依赖。

## 2. REQ → 测试映射

| 测试名（`region_border::tests::` 前缀） | REQ/§ | 断言要点 |
|---|---|---|
| `unit_region_border_capability_rejection_before_visible` | REQ-4/5 §3.2 | build 查询失败（未知）/ 19040 < 19041 / DWM 关闭 / DWM 查询失败 / SetWindowDisplayAffinity 失败 / GetWindowDisplayAffinity 失败 / 回读非精确 0x11 —— 7 变体全部 prepare 即拒（`Unavailable`，E_REGION_BORDER_UNAVAILABLE 语义）；零 show 操作、零可见窗口、零遗留窗口（含隐藏创建）；失败 token `Destroyed` 且 Show 拒绝。对照：同夹具健康环境通过（证明是策略非环境）。显示前复查失败同样拒绝并销毁隐藏窗口 |
| `unit_region_border_window_policy_styles_geometry_show` | REQ-4 §3.2 | `style == 0x8000_0000`（WS_POPUP）；`ex_styles == 0x0808_00A8`（LAYERED\|TRANSPARENT\|NOACTIVATE\|TOOLWINDOW\|TOPMOST 精确组合，不多不少）；`border_px ∈ {1,2}` 且 `hollow`（空心 1–2 物理像素）；rect 与核心最终取偶矩形逐字段一致（**负原点 -1924,-1080 保留，不做第二次逻辑缩放**）；show 恰一次且契约结构上不存在任何激活/前台 API；**全部原生操作在同一拥有线程且非调用者线程** |
| `unit_region_border_protocol_tokens_and_idempotent_dispose` | REQ-6 §3.3 | Prepare→Prepared（保持隐藏）→Show→Shown→Dispose→Destroyed→Shutdown→AllDestroyed；token 唯一/一次性（新 token ≠ 全部历史）；未知 token Show 拒绝；销毁 token 迟到 Show/重复 Prepare 均 `InvalidToken`；dispose 幂等（第二次 `Ok(AlreadyDestroyed)` 且 destroy 操作仍恰 1 次）；shutdown 幂等，之后新命令一律 `Fault`；故障通道只可取走一次；`RegionBorderManager: Send + Sync` |
| `unit_region_border_lifecycle_rollback`（§5 点名） | REQ-6 §3.3 | 批内第二个边框 show 失败 → 失败原样暴露（`Unavailable`）且失败路**先确认清理再返回错误**；整批回滚（已显示的 t1 一并撤下）；旧 token 不复活/复用；旧路清理不影响新路；单路停止他路保持 `Shown`；退出 Shutdown 撤下全部且幂等；重复 dispose 幂等；同步失败不产生健康故障事件 |
| `unit_region_border_confirm_timeouts_cancel_not_fake_destroyed` | REQ-6 §3.3 | 默认 `confirm_timeout == 2s`（钉死）；prepare 卡原生创建 → 显式 `ConfirmTimeout(t)`（不伪报成功）；超时后状态 `PendingCleanup`（非 Destroyed）；dispose 不死等；**迟到完成不复活**（无 show、窗口销毁、token 失效）；show 卡住同理（Prepared 保持隐藏 → 超时 → 迟到显示的窗口撤下） |
| `unit_region_border_dispose_atomic_under_full_queue` | REQ-6 §3.3 | 队列容量 1 塞满 + 线程卡在原生操作时 dispose **不死锁**（后台线程 + 2s 结果通道守护）→ 未决返回；**原子失效立即生效**（迟到 Show 即刻 `InvalidToken`，与队列状态无关）；排队中的命令对已失效 token 直接跳过（0 次 create/show）；线程恢复后 dispose 收敛、现场清零 |
| `unit_region_border_disposal_timeout_unresolved_blocks_new` | REQ-6 §3.3/错误表 | destroy 确认超时 → 只报 `CleanupPending`（不伪报 Destroyed）；状态保留 `PendingCleanup`；**现场未确认前拒绝新 prepare**；线程恢复销毁确认后新录制被接受 |
| `unit_region_border_thread_death_is_fault_no_clean_success` | REQ-6 §3.3/错误表 | 拥有线程崩溃（脚本化 panic）→ prepare/dispose/新 prepare/shutdown 全部 `Fault`，**零干净成功**、不挂到超时；任何时刻零可见窗口 |
| `unit_region_border_health_failure_policy`（§5 点名） | REQ-7 §3.2 | 默认 `health_interval == 250ms`；5 个失效方面（DWM 关闭/样式改动/几何偏移 1px/affinity 非精确 0x11/窗口被外部销毁）各触发：故障**归属所属 token** + 正确 `HealthAspect`（E_REGION_BORDER_LOST 语义）+ 拥有线程撤框 + token 失效 + **不自动修复**（create 仍恰 1 次，预留 150ms 暴露窗口）+ 确认清理后接受新录制；`DwmCompositionChanged`/`DisplayChange`/`DpiChanged` 三类系统消息即时触发复查（60s 间隔下不等定时器）；健康正常不误报 |

点名的 `unit_region_start_batch_commit_races`/`unit_abort_routes_cancels_all_before_wait`/`unit_region_border_snapshot_and_notice`/`unit_route_metadata_revision_merge` 等属 B1（route/container）与 B3（commands 接线）范围，本任务明确不写。

## 3. 钉住的生产 API（测试即契约；Green 在 `region_border.rs` 生产侧实现）

```rust
// —— 值类型（全部 Clone/Copy/Debug/PartialEq/Eq/Hash 按需派生）——
pub struct PhysicalRect { pub x: i32, pub y: i32, pub width: i32, pub height: i32 }  // + Default
pub struct BorderToken(u64);                       // 私有字段；只能由 new_token() 分配
pub struct NativeWindow(u64);                      // 不透明句柄凭证（子模块可构造）
pub struct NativeError(pub String);                // 适配器操作失败
pub struct BorderWindowSpec {                      // create_hidden_border 的完整策略载荷
    pub token: BorderToken, pub rect: PhysicalRect,
    pub style: u32,        // 必须 == 0x8000_0000 (WS_POPUP)
    pub ex_styles: u32,    // 必须 == 0x0808_00A8 五样式精确组合
    pub border_px: u8,     // 1..=2
    pub hollow: bool,      // true（透明内部）
}
pub struct BorderHealth { pub window_alive: bool, pub styles_match: bool,
                          pub rect: PhysicalRect, pub dwm_enabled: bool, pub affinity: u32 }  // + Default
pub enum SystemEvent { DwmCompositionChanged, DisplayChange, DpiChanged }
pub enum NativeWake { Timer, System(SystemEvent) }

// —— 可控适配器契约（§3.2；测试 fake 与生产 Windows 实现同一契约）——
pub trait BorderNative: Send + 'static {
    fn query_build(&mut self) -> Result<u32, NativeError>;                 // RtlGetVersion，≥19041
    fn is_composition_enabled(&mut self) -> Result<bool, NativeError>;     // DwmIsCompositionEnabled
    fn create_hidden_border(&mut self, spec: &BorderWindowSpec) -> Result<NativeWindow, NativeError>;
    fn set_exclusion(&mut self, window: NativeWindow) -> Result<(), NativeError>;   // WDA_EXCLUDEFROMCAPTURE
    fn get_exclusion(&mut self, window: NativeWindow) -> Result<u32, NativeError>;  // 必须精确 0x11
    fn show_no_activate(&mut self, window: NativeWindow) -> Result<(), NativeError>;// SW_SHOWNOACTIVATE/SWP_NOACTIVATE（契约内无任何激活/前台 API）
    fn destroy(&mut self, window: NativeWindow) -> Result<(), NativeError>;
    fn health_snapshot(&mut self, window: NativeWindow) -> Result<BorderHealth, NativeError>;
    fn wait_wakeup(&mut self, max_wait: Duration) -> NativeWake;           // WM_TIMER / 系统消息唤醒
}

// —— 管理器（Send + Sync；内部拥有单一原生消息线程，线程持有全部 HWND/GDI 资源）——
pub enum BorderError {   // Clone/Debug/PartialEq
    Unavailable(String),          // ↔ E_REGION_BORDER_UNAVAILABLE（能力/创建/配置/显示失败）
    ConfirmTimeout(BorderToken),  // prepare/show 2s 确认超时（取消+回滚）
    CleanupPending(BorderToken),  // 销毁/清理未确认（不得伪报成功；阻止新录制）
    Fault(String),                // 线程/通道失效；shutdown 后的新命令
    InvalidToken(BorderToken),    // 未知/迟到/销毁 token
}
pub enum DisposeOutcome { Destroyed, AlreadyDestroyed }
pub enum BorderStatus { Unknown, Prepared, Shown, PendingCleanup, Destroyed }
pub enum HealthAspect { DwmDisabled, StylesMismatch, GeometryMismatch,
                        AffinityMismatch, WindowGone, ProbeError }   // ↔ E_REGION_BORDER_LOST 诊断
pub struct BorderFault { pub token: BorderToken, pub aspect: HealthAspect }
pub struct BorderConfig { pub confirm_timeout: Duration, /* 2s */
                          pub disposal_timeout: Duration, /* 默认 2s（未在测试钉死数值） */
                          pub health_interval: Duration,  /* 250ms */
                          pub queue_capacity: usize }      /* 有界命令队列（默认 16）*/
impl Default for BorderConfig;
pub struct RegionBorderManager;
impl RegionBorderManager {
    pub fn spawn(native: impl BorderNative + 'static, config: BorderConfig) -> Result<Self, BorderError>;
    pub fn new_token(&self) -> BorderToken;                     // 单调分配，永不复用
    pub fn prepare(&self, token: BorderToken, rect: PhysicalRect) -> Result<(), BorderError>;
    pub fn show(&self, token: BorderToken) -> Result<(), BorderError>;
    pub fn dispose(&self, token: BorderToken) -> Result<DisposeOutcome, BorderError>; // 原子失效+唤醒，不依赖队列
    pub fn shutdown(&self) -> Result<(), BorderError>;          // 幂等 AllDestroyed
    pub fn status(&self, token: BorderToken) -> BorderStatus;   // REQ-7 权威边框状态
    pub fn take_fault_receiver(&self) -> Option<std::sync::mpsc::Receiver<BorderFault>>; // 仅一次
}
```

`Unavailable`/`BorderFault` 与命令层错误码（`E_REGION_BORDER_UNAVAILABLE`/`E_REGION_BORDER_LOST`）的映射在 B3 接线时完成。

## 4. Red 证据（命令 + 失败输出）

### 4.1 焦点红命令（编译失败 = 预期 Red：生产 API 尚不存在）

```
cargo test -p screen-rec --lib region_border::
```

```text
   Compiling screen-rec v0.1.0 (C:\...\src-tauri)
error[E0432]: unresolved imports `super::BorderConfig`, `super::BorderError`, `super::BorderFault`,
  `super::BorderHealth`, `super::BorderNative`, `super::BorderStatus`, `super::BorderToken`,
  `super::BorderWindowSpec`, `super::DisposeOutcome`, `super::HealthAspect`, `super::NativeError`,
  `super::NativeWake`, `super::NativeWindow`, `super::PhysicalRect`, `super::RegionBorderManager`,
  `super::SystemEvent`
  --> src-tauri\src\region_border.rs:24:9
error: could not compile `screen-rec` (lib test) due to 1 previous error
```

归因：唯一错误即 16 个被钉 API 名缺失（E0432），无 typo/夹具/环境错误；`sr-pipeline` 依赖正常编译（A-Green 完好，无无关红）。完整逐字输出：`red1-screenrec-region-border.log`。

### 4.2 夹具正确性验证（仓库外临时 stub 壳，防"夹具即错误"）

方法：把测试文件原样拼接到签名级 stub（全部 `unimplemented!()`，零逻辑）后的临时 crate `C:\Users\elvis\AppData\Local\Temp\opencode\007-b2-red\check\`（仓库外，非生产代码）运行 `cargo test`：

```text
warning: （0 条 —— 干净编译）
failures:
    tests::unit_region_border_capability_rejection_before_visible
    tests::unit_region_border_confirm_timeouts_cancel_not_fake_destroyed
    tests::unit_region_border_disposal_timeout_unresolved_blocks_new
    tests::unit_region_border_dispose_atomic_under_full_queue
    tests::unit_region_border_health_failure_policy
    tests::unit_region_border_lifecycle_rollback
    tests::unit_region_border_protocol_tokens_and_idempotent_dispose
    tests::unit_region_border_thread_death_is_fault_no_clean_success
    tests::unit_region_border_window_policy_styles_geometry_show
test result: FAILED. 0 passed; 9 failed; 0 ignored   （全部 "not implemented"——缺实现，非夹具错误）
```

结论：测试**可编译、可运行**，失败全部归因于缺失生产行为。该壳曾捕获 1 个真实夹具缺陷（`FakeState` 缺 `create_result` 字段）与 1 个未用导入，修复后 0 警告。完整日志：`red2-fixture-compile-check.log`。

## 5. 基线核对

- `cargo check -p screen-rec`（正常构建）：`Finished`，仅到场既有 1 个无关 warning（TDD-A §8 已记录）→ `#[cfg(test)]` 声明零发布影响。
- 图标哈希：`7A7530EC6F04B1DC07E049257053352771F3F18CC9C96765328F4ED2D83D208D`（与基线一致）。
- `git diff src-tauri/src/lib.rs`：仅追加 6 行测试期声明；用户已有「占位图标→应用图标」注释改动逐字保留。
- 未提交/未触碰他路产物（B1 的 `007-tdd-b1-*.md`、frontend 的 `ui/api.js` 等并行改动未动）。

## 6. 未测/移交项（非缺陷，按范围归属）

- **真实 HWND/UpdateLayeredWindow/affinity/像素/焦点/穿透**（L2 交互测试，spec §5：`it_region_border_excluded_and_nonactivating` 等）：显式未验证，另行编写。
- **「采样≠像素证明」**：检查点之间零污染帧是认识论局限，无法用正测试断言；已按结构承载（检测仅经复查点、故障带配置健康语义），注释钉在测试内。
- 批量 commit/cancel 竞态（`unit_region_start_batch_commit_races`/`unit_abort_routes_cancels_all_before_wait`）：B1 范围（route.rs/container 测试作者）。
- 边框状态进快照/事件、首因仲裁、其他路 sticky warning、`E_REGION_BORDER_LOST` 错误码接线：B3 桌面集成（命令层）。
- `on_capture_stopping` hook/`abort_started_routes` 管线接口：sr-pipeline 生产接口（B1/桌面执行者）。
- 测试对 dispose 收敛时 `Destroyed` vs `AlreadyDestroyed` 的区分仅钉在无竞态路径（协议/回滚测试）；有取消竞态的路径断言 `Ok(_)`，避免把毫秒级调度顺序写成契约。

## 7. 复核修订（父会话 review 后的唯一一轮夹具修正；测试自此冻结）

父会话指出夹具一致性缺陷并批准单次修正，已执行（仅测试夹具，生产/API/断言强度零改动）：

1. **`unit_region_border_health_failure_policy` 环境恢复**（必要修正）：脚本化 `health_result = Some(Ok(bad))` 原为持久生效，而生产在 show 前必须复查健康（能力测试同样强制）——原夹具会令正确的 Green 实现正当拒绝新 token 的 `show(t2)`，与新录制恢复预期自相矛盾。修正：在原 token 的全部故障/无自动修复/销毁/token 失效断言**完成之后**、`new_token()` 之前，插入 `h.lock().health_result = None;` 并注释"环境恢复"。生产状态不重置（t 保持 Destroyed）、失败检查不放宽。
2. **清理未用绑定**（可选修正，零语义变化）：`FakeNative::show_no_activate`/`destroy` 外层元组解构移除未用的 `tok` 绑定（原 `let _ = tok;` 一并删除）；内层记录用的 `tok` 保留。
3. 行数勘误：§1 的 ~830 行为笔误，实际 1025 行（已更正，纯计数，不阻塞）。

修正后重跑：焦点红仍为**唯一** E0432（仅 16 个缺失 API 名）；stub 壳收紧（移除 crate 级 `allow(unused_variables)`，确保不再掩盖警告）后 0 警告、0 编译错误，9/9 仍全部以 `not implemented` 失败。日志已刷新：`red1-screenrec-region-border.log`、`red2-fixture-compile-check.log`。除上述 3 处外无任何其他改动。

## 8. 验证预算（spec §5）

本报告 = 测试作者 Red + REQ 映射（完成）。Green（桌面执行者）按 §3 契约实现生产模块后，先跑 `cargo test -p screen-rec --lib region_border::` 全绿，再做 L2 交互验证；`cargo fmt --all --check`/`cargo test --workspace` 汇合后统一执行一次；@acceptor 终验。
