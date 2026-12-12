# 008-B 网页内容区（Viewport）录制精简设计与实现方案

- 状态：已确认（2026-12-12）
- 前置依据：`docs/prd/008-browser-viewport-recording.md`（AC-3..8）与 `docs/evidence/008b/stage1-uia-probe-result.json`（Chrome 159.0.8154.58 @ 150% DPI，S1–S6 6/6 PASS）。
- 工程约束：不要防御性编程、控制代码复杂度、零新增第三方 crate（仅启用已锁定 `windows 0.62` 的 `Win32_UI_Accessibility` 特性）。

---

## 1. 分层设计

1. **`crates/sr-enum/src/viewport.rs`**：
   - `ViewportGeometry { rel_x, rel_y, width, height, frame_width, frame_height }`；
   - 纯函数 `compute_viewport_geometry(dwm, uia)`（允许 ±2px 边框容差后钳制至 DWM 帧范围，要求宽高 ≥ 64）；
   - `resolve_browser_viewport(hwnd)`：校验 `IsWindow`/`IsWindowVisible`/`!IsIconic`，取 `GetWindowThreadProcessId` 与 `DWMWA_EXTENDED_FRAME_BOUNDS`，经 `CUIAutomation8` / `IUIAutomation::ElementFromHandle` 查找 `ControlType == Document`、`ProcessId == pid`、`IsOffscreen == false`、非空矩形位于 DWM 框内（±2px）且无 `Document` 祖先的唯一节点（0 个或 >1 个明确报错，绝不猜顶部高度或退回整窗）。
2. **`crates/sr-capture/src/wgc.rs`**：
   - `StreamOptions` 增加 `runtime_guard: Option<Arc<dyn Fn() -> Result<(), String> + Send + Sync>>`；
   - 新增 `start_viewport_stream(hwnd, frame_w, frame_h, crop, opts, loss)` 复用 `start_window_stream` + `RegionCapture`；
   - 运行期：窗口外框尺寸变化/裁剪越界或每 ~500ms `runtime_guard` 返回 `Err` → `latch_and_stop("E_VIEWPORT_CHANGED", reason)` 优雅停路并保留已录内容；窗口移动且尺寸布局不变时 WGC 窗口流自动跟随。
3. **`crates/sr-pipeline/src/route.rs`**：
   - `RouteTarget` 新增 `Viewport { hwnd: u64 }`；`effective_video_quality` 与窗口一致钉 `VideoQuality::Hd`；
   - `prepare_and_capture_first_frame` 解析冻结 `ViewportGeometry`、构造 `RegionCrop` 与 `runtime_guard`（重查偏差 > 1px 即报错），经 `start_viewport_stream` 接入现有首帧屏障与编码收尾链。
4. **`src-tauri/src/commands.rs`**：
   - `TargetIn` 新增 `Viewport { hwnd: u64 }`；拒绝携带 `region_options`；应用音频沿用该窗口 `pid`；
   - `plan_video_sizes` 对 `Viewport` 实时调用 `resolve_browser_viewport` + `compute_output_size` 返回精确源/输出尺寸或 `unavailable` 原因。
5. **`ui/app.js` + `tests/ui/region_controls.test.cjs`**：
   - 勾选窗口目标时提供显式 `整窗` / `网页内容区` 切换（默认 `整窗`，绝不自动切换）；切换 `网页内容区` 后发送 `{ kind: 'viewport', hwnd }` 并展示实时尺寸或不可用原因。
6. **`tests/sr-itests/tests/viewport_008b.rs` + `tools/run-l2-default-desktop.ps1`**：
   - 新增 `#[ignore]` 真实 Chrome 端到端 L2 用例（纯红页面像素验证 0px 浏览器 UI 泄漏 + 窗口移动跟随 + 窗口缩放 `E_VIEWPORT_CHANGED` 停路保留），纳入 `-Batch V`。

---

## 2. 边界与验收条件

- **In-Scope**：`Win32_UI_Accessibility` 特性启用、全栈 008-B 实现、L1 单元/UI 回归、L2 像素/移动/缩放测试脚本与编译通过。
- **Out-of-Scope**：零新 crate、`Cargo.lock` 零变更、不提供手动窗口裁剪或退回整窗、不新增标签页音频隔离、不执行 `git commit`/`git push`。
- **AC-1**：`cargo test --workspace` 与 `cargo build --release -p screen-rec` 退出码 `0`、0 failed、0 warnings。
- **AC-2**：`node tests/ui/region_controls.test.cjs` 退出码 `0`（含 008-B DTO 断言）。
- **AC-3**：`rustfmt --check` 通过且 `git diff Cargo.lock` 为空。
- **AC-4 / AC-5（人工 Default 桌面）**：`.\tools\run-l2-default-desktop.ps1 -Batch V` 与 `-Batch B3` 验证通过。
