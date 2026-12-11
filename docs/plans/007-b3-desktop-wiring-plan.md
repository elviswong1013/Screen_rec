# 007 B3 精简版 Desktop 接线与收口方案

- 状态：已确认（2026-12-11）
- 前置基线：007 B3 Actor Green（`docs/milestones/007-b3-actor-green-checkpoint.md`，2026-11-29）、009A 阶段 2（`docs/evidence/009a/stage2-evidence-2026-11-26.md`，2026-11-27）
- 工程约束：去防御性编程、控制代码复杂度、保留产品核心行为（007 PRD AC-1..AC-6）与边界、可独立验证

---

## 1. 现状基线

| 模块 | 当前状态 | 本方案处置 |
|---|---|---|
| `crates/sr-pipeline`（007 A/B1 + 009A 阶段 2） | `RegionQuality`、`snap_region_rect`、`on_capture_stopping`、`request_stop_with_notice`、`abort_started_routes` 均已就绪 | **只读，不修改** |
| `src-tauri/src/region_border.rs`（007 B3 Actor） | `preflight` / `prepare` / `show` / `dispose` / `invalidate` / `snapshot` / `commit_if_shown` / `shutdown` 已实现并通过复审（B3 8/8、旧 22/22）；`WindowsBorderNative` 冻结 | **只读，不修改** |
| `ui/route-state.js`、`ui/app.js`（007 UI） | 已实现 `region_options` 下发，以及 `revision`、`region_recording`、`capture_warning`、`capture_warning` 事件渲染与 B19 去重 | **默认不动**（后端对齐现有字段） |
| `src-tauri/src/commands.rs`、`src-tauri/src/lib.rs` | `region_border` 仍被 `#[cfg(test)]` 屏蔽；命令层尚未接入边框生命周期、清理未知门禁（AC-3/AC-6）、wire 元数据及退出清理 | **本次唯一写域** |

---

## 2. 复杂度控制：明确裁剪项

相对历史文档 `docs/reviews/007-b3-implementation-plan-2026-11-11.md`，本方案裁剪以下过度防御与冗余抽象，仅保留满足 PRD AC-1..AC-6 所需的最小机制：

1. **裁剪双层 unwind fence / `fatal_fence` / `last_complete_snapshot` / `claim_fatal_notice` / `TestPanicPoint`**
   - 依赖 Rust `Mutex` 的 poison fail-fast 语义，不自建第二套 panic 捕获、半状态恢复与弹窗状态机。
2. **裁剪 `CommandsState -> Arc<Desktop<O>>` 代理壳与重型 DTO 包装**
   - 不引入 `RequestTicket`、`ValidatedVideoBatch`、`ValidatedAudioBatch`、`GroupId`、`StartFailure` 六变体枚举；直接在 `CommandsState` 内维护状态，错误继续走现有 `Result<_, String>` + `redact_error_text` 出口。
3. **裁剪时间区间相交引擎与 exposure 历史表**
   - 活动录制本身互斥；运行中边框故障直接对归属路标 `unavailable` + 仅停该路，并对当前其他活动视频路写入 `capture_warning`。
4. **裁剪 10 方法全量 `PipelineOps` 与双轨 `BorderObservations` 合并协议**
   - 仅在测试需要隔离 WGC/FFmpeg 的最小边界保留 5 方法的极薄 trait，生产实现直接透传 `sr_pipeline::route`。

---

## 3. 核心设计

### 3.1 状态模型与锁序（`src-tauri/src/commands.rs`）

在 `CommandsState` 新增 3 个字段：
- `border_service: OnceLock<Result<Arc<RegionBorderManager>, String>>`
  - 首个录制请求时懒初始化，并同步启动唯一一条 `border_fault_loop` 监听线程（消费 `take_fault_receiver()`，持弱/共享引用，随 manager 关闭退出）。初始化失败即锁存错误，不自动重试。
- `cleanup_unknown: Mutex<Option<String>>`
  - 一旦置位（记录脱敏后的首因），阻止所有新视频与纯音频录制直至安全退出重开；**不阻止**已有路由的停止、收尾与事件发布。
- `in_flight: Mutex<Option<Arc<AtomicBool>>>`
  - 表示正在启动中的取消标记。同一时刻最多一个启动流程（防 UI/托盘并发启动）；`has_active_routes()` 同时计入 `in_flight.is_some()`；`stop_all_impl` 置位该取消标记。

在 `RouteSlot` 新增 4 个字段：
- `revision: u64`（初始为 1；仅在状态/notice/诊断实际变化时 +1）
- `border_token: Option<BorderToken>`（仅 `show_border == true` 的区域路持有）
- `region_recording: Option<RegionRecordingOut>`（冻结的 `rect { x, y, w, h }`、`quality`、`fps`、`cursor`、`border`、`border_error`）
- `capture_warning: Option<DiagOut>`（sticky，不走 `route_error`）

**固定锁序（严禁逆序；所有原生/管线阻塞调用在锁外执行）**：
```text
snapshot_lock -> native registry (仅 commit_if_shown 闭包内) -> routes
```
- `state_events` 保持 009A 阶段 2 既有语义，仅串行化“读当前槽 + 发送事件”，事件发送仍在 `routes` 锁外。

### 3.2 极薄测试接缝

在 `commands.rs` 内部保留 5 方法的私有 trait（仅用于单元测试注入 Fake 句柄与 `on_capture_stopping` 回调，生产零成本转发 `sr_pipeline::route`）：
- `start_video`（调用 `start_routes_with_options_rate_container_and_privacy`）
- `start_audio`（调用 `start_audio_only_with_options_and_rate`）
- `abort_video`（调用 `abort_started_routes`）
- `attach_stopping`（调用 `RouteHandle::on_capture_stopping`）
- `stop_and_wait_audio`（仅用于纯音频启动后被取消/拒绝的锁外 `request_stop + wait_finalized(2s)`）

### 3.3 五条主链路

#### 1) 视频启动与回滚（`start_routes_impl`）
1. `plan_routes(routes)`（纯校验；失败直接返回，不触发 `cleanup_unknown`）。
2. 占用 `in_flight`（RAII 守卫确保退出时释放；已存在则拒绝 `E_ALREADY_RECORDING`）。
3. 检查 `cleanup_unknown`；懒获取 `border_service`；调用 `manager.preflight()`（无边框批次同样执行全局健康检查）。
4. 对每个 `show_border == true` 的区域路分配 `BorderToken`，用 `route::snap_region_rect` 冻结展示矩形，调用 `manager.prepare(token, rect)`；检查取消标记。
5. 调用管线启动视频批次；对**每条**视频句柄注册 `on_capture_stopping`：
   - 任一返回 `false`（已进入停捕获）→ 进入统一回滚。
   - 持有 `border_token` 的路，在 hook 触发时执行 `manager.invalidate(token)` + 锁外 `manager.dispose(token)`，并同步更新槽位 `border` 为 `"closed"` 或 `"unavailable"`（清理失败同时置 `cleanup_unknown`）。
6. 检查取消标记 → 逐个 `manager.show(token)` → 调用 `manager.commit_if_shown(&tokens, || commit_route_slots(...))` 原子入槽（闭包内仅内存操作，无 I/O、无发事件）。
7. 锁外发布快照与各路初始状态、启动 `spawn_monitor`、调用 `remember_routes`。
8. **统一回滚**：上述任一步失败或检测到取消标记时，先对已建 token 执行 `invalidate + dispose`，再对已启动句柄调用 `abort_started_routes`；若任一清理失败（含管线启动内部回滚返回 `RouteError::FinalizeFailed`），置 `cleanup_unknown`。

#### 2) 纯音频启动（`start_audio_only`，落实 AC-6）
1. `plan_audio_only(sources)`（纯校验；失败不触发 `cleanup_unknown`）。
2. 占用 `in_flight` → 检查 `cleanup_unknown` → 懒获取 `border_service` → `manager.preflight()`。
3. 检查取消标记 → 实际调用 `start_audio_only_with_options_and_rate`：
   - **一旦实际调用返回 `Err`**：一律保守置 `cleanup_unknown`（保留脱敏后的原始错误），不猜测删除、不自动重试、不影响已提交会话。
4. 拿到句柄后若取消标记已置位或 `manager.commit_if_shown(&[], ...)` 失败：锁外调用 `request_stop()` + `wait_finalized(2s)`，无论结果如何均不返回成功、不记忆，并置 `cleanup_unknown`（保留 WAV 与诊断至重启）。
5. 提交成功则沿用现有 N-id 共享句柄入槽、发布快照与 `spawn_monitor`。

#### 3) 运行中边框故障（`border_fault_loop`）
- 消费 `BorderFault` 后，在锁外读取 `manager.snapshot()` 获取对应 token 的 `original_cause` 与 `cleanup_failure`（均经脱敏）。
- 归属路由：将 `region_recording.border` 置为 `"unavailable"`，写入 sticky `border_error`（不因后续关闭被清除），锁外调用 `request_stop_with_notice` 仅停该路（不覆盖已有更早的 `stop_notice` 首因）。
- 同进程其他活动视频路（排除纯录音）：写入 sticky `capture_warning`（提示边框异常、请检查成品）并发布 `EventOut::CaptureWarning`。
- 若存在 `cleanup_failure` 或 `snapshot.dead`，置 `cleanup_unknown` 阻止后续新录制。

#### 4) 停止与终态（`stop_route` / `stop_all_impl` / `spawn_monitor`）
- `stop_route` / `stop_all_impl`：对目标活动路若有 `border_token`，锁外立即调用 `manager.invalidate(token)`（非阻塞），随后 `request_stop()`；`stop_all_impl` 同时置位 `in_flight` 取消标记。
- `spawn_monitor` 收到终态时：若该路仍有未确认销毁的 `border_token`（hook 尚未落盘），读取 `manager.status(token)` / 执行一次兜底 `dispose(token)` 同步 `border` 状态与诊断，再调用 `mark_finalized` / `mark_failed`（保持 009A 阶段 2 的终态幂等语义）。

#### 5) 应用退出（`src-tauri/src/lib.rs`）
- 移除 `#[cfg(test)]`，使 `mod region_border;` 进入生产编译。
- `tauri::Builder` 改为 `.build(tauri::generate_context!())?.run(|app, event| ...)`：
  - 在 `RunEvent::ExitRequested` / `RunEvent::Exit` 时，**仅当 `border_service` 已初始化**，先对活动 token 调用 `invalidate`，再在锁外调用 `manager.shutdown()`（未初始化时不创建）。
  - 保留现有 `WindowEvent::CloseRequested` 隐藏主窗口逻辑，不增加全部录制收尾等待或强杀。

### 3.4 Wire DTO 对齐（零 UI 改动）

与现有 `ui/route-state.js` 及 `ui/app.js` 保持字段完全一致，对 `RouteStateOut` 和 `EventOut` 增量补充字段（可选字段均带 `#[serde(skip_serializing_if = "Option::is_none")]`）：

```rust
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct RegionRectOut {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct DiagOut {
    pub code: String,
    pub message: String,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct RegionRecordingOut {
    pub rect: RegionRectOut,
    pub quality: RegionQualityIn,
    pub fps: u32,
    pub cursor: bool,
    pub border: &'static str, // "off" | "shown" | "closed" | "unavailable"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border_error: Option<DiagOut>,
}
```

- `RouteStateOut` 新增：`revision: u64`、`region_recording: Option<RegionRecordingOut>`、`capture_warning: Option<DiagOut>`。
- `EventOut::RouteState` / `RouteError` / `RouteFinalized` 新增同上三个字段。
- 新增 `EventOut::CaptureWarning { id, state, revision, region_recording, capture_warning, stop_notice }`（非终态独立诊断，不走 `route_error`）。

### 3.5 复杂度预算

- `src-tauri/src/lib.rs`：约 +25 行。
- `src-tauri/src/commands.rs`：核心生产接线约 350–450 行（不含单元测试）。
- 零新增依赖、零新增后台轮询定时器、零新增消息队列。

---

## 4. 边界声明

### In-Scope
- 007 PRD AC-1..AC-6 的桌面命令层完整接线与退出清理。
- 完整兼容 009A 阶段 2 已落地的 `state_events` 串行发布、`mark_finalized` 幂等、提交槽原子性。
- 基于 `FakeNative` + `FakePipeline` 的确定性桌面单元测试。

### Out-of-Scope
- 不修改 `crates/sr-pipeline` 生产代码，不修改 `src-tauri/src/region_border.rs`（含冻结的 `WindowsBorderNative` 与既有测试）。
- 不推进 009A 随源比例输出核心功能、不推进 009B、不退役 008-A `CanvasConverter`。
- 不新增依赖，不改 `settings.json` / manifest / recovery 文件格式，不改 UI 布局与 CSS。
- 不在本阶段执行真机录屏、WGC 像素/光标实测、安装包构建或 `git commit`。

### 诚实限制
- 单元测试（`FakeNative` + `FakePipeline`）只验证桌面协调逻辑、状态机、锁序与诊断路径，**不替代**真机 Windows 下的 `WDA_EXCLUDEFROMCAPTURE` 像素检查、焦点/鼠标穿透实测与真实光标开关对照（归入后续真机 L2 门禁）。
- AC-6 规定纯音频 API 实际调用返回 `Err` 一律保守置 `cleanup_unknown`，因此早期干净失败也会阻断本进程新录制直至重启；这是已批准的产品权衡，不视为缺陷。

---

## 5. 验收条件

### A. 编译、测试与格式门
1. `cargo check -p screen-rec` 退出码 0，无新增编译 warning。
2. `cargo test -p screen-rec --lib` 退出码 0：
   - `region_border::tests`（22/22）全部通过；
   - `region_border::b3_tests`（8/8）全部通过；
   - 既有 `unit_commands_*`（含 009A 阶段 2 的 12 项）全部通过；
   - 新增桌面 B3 单元测试全部通过。
3. `cargo test -p sr-pipeline` 退出码 0，无回归。
4. `rustfmt --check --edition 2021 --config skip_children=true src-tauri/src/lib.rs src-tauri/src/commands.rs` 通过。

### B. 桌面行为单元测试矩阵（FakeNative + FakePipeline）
1. **无边框视频路径**：`show_border=false` 不创建 token，但仍执行全局 `preflight`；`region_recording.border == "off"`。
2. **有边框视频完整生命周期**：按 `preflight -> prepare -> start -> on_capture_stopping -> show -> commit_if_shown` 推进，提交后 `border == "shown"` 且冻结 `rect/quality/fps/cursor`；停止触发 hook 后变为 `"closed"`。
3. **启动失败与在途取消回滚**：`show` 失败 / `on_capture_stopping` 返回 `false` / `commit_if_shown` 拒绝 / 在途 `stop_all` 取消 → 已建边框全部 `dispose`，已启动视频句柄调用 `abort_started_routes`，零残留槽位。
4. **清理未知门禁（AC-3）**：`dispose` 失败 / `abort_started_routes` 失败 / `start` 返回 `FinalizeFailed` → 置 `cleanup_unknown`，后续视频与纯音频启动均被拒绝；既有已提交路由仍可正常停止与收尾。
5. **运行中边框故障与跨路告警（AC-3）**：收到 `BorderFault` → 归属路 `border == "unavailable"` + sticky `border_error` + 仅停该路；同进程其他活动视频路收到 `capture_warning`（不走 `route_error`），纯录音路不收 `capture_warning`。
6. **纯音频保守未知（AC-6）**：`start_audio_only` 调用前校验失败不置门禁；实际调用返回 `Err` 一律置 `cleanup_unknown` 阻止新录制，不触发额外 stop/abort；句柄返回后被取消则 `stop + wait` 并置 `cleanup_unknown`。
7. **并发启动互斥与退出清理**：启动进行中 `has_active_routes() == true`，并发启动返回 `E_ALREADY_RECORDING`；未初始化边框服务时退出不创建服务，已初始化时退出调用 `shutdown()`。
8. **脱敏与 `revision` 单调性**：`border_error` / `capture_warning` / 失败返回均经过路径脱敏；`revision` 仅在可见状态或诊断变化时递增，终态不回退。

### C. UI 回归与真机门（分层记录，不混充）
- **UI 回归**：运行现有 `tests/ui/` 套件，确认与新增 wire 字段兼容且无回归。
- **真机 L2（后续单独时段执行，未运行不标通过）**：真实区域录制验证边框可见且成品无框、不抢焦点/鼠标穿透、光标开关对照、异常退出无残留。
