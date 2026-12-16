# 008-B - 网页内容区（Viewport）录制（SDD）

Status: Implemented
Version: 1
Created: 2026-12-12
Updated: 2026-12-16
PRD: `docs/prd/008-browser-viewport-recording.md`（AC-3..8）
Plan: `docs/plans/008b-viewport-recording-plan.md`
Evidence: `docs/evidence/008b/stage1-uia-probe-result.json`（Chrome 159.0.8154.58 @ 150% DPI，S1–S6 6/6 PASS）
Tutorial: `docs/guide/index.html#viewport-flow`、`docs/guide/index.html#t-viewport`

## 1. 目标与边界
- **目标**：在不开启浏览器调试端口或强制无障碍开关的前提下，通过 Windows 原生 UIA 唯一确定可见顶层网页 `Document` 物理边界，基于 WGC 窗口流按相对 DWM 扩展框坐标裁剪输出，满足移动跟随、遮挡不穿帮、缩放/布局变化优雅停路保留。
- **边界**：零新增第三方 crate（仅启用已锁定 `windows 0.62` 的 `Win32_UI_Accessibility` + `Win32_System_Ole`）；不猜测固定顶部高度、不退回整窗或桌面区域；音频沿用进程树级捕获（不拆分单标签页）。

## 2. 架构与关键接口
1. **`crates/sr-enum/src/viewport.rs`**：
   - `ViewportGeometry { rel_x, rel_y, width, height, frame_width, frame_height }`；
   - `compute_viewport_geometry(dwm, uia)`（±2px 容差钳制，要求宽高 ≥ 64）；
   - `resolve_browser_viewport(hwnd)`：`CUIAutomation8` / `IUIAutomation::ElementFromHandle` 筛选 `ControlType == Document`、`ProcessId == window_pid`、`IsOffscreen == false`、位于 DWM 框内且无 `Document` 祖先的唯一候选（0 或 >1 明确报错）。
2. **`crates/sr-capture/src/wgc.rs`**：
   - `start_viewport_stream` 复用 `start_window_stream` + `RegionCapture`；
   - `StreamOptions::runtime_guard` 每 ~500ms 复查布局，漂移 > 1px 或外框变化即触发 `E_VIEWPORT_CHANGED` 优雅停路并保留已录内容。
3. **`crates/sr-pipeline/src/route.rs` & `src-tauri/src/commands.rs`**：
   - 新增独立目标 `RouteTarget::Viewport { hwnd }` / `TargetIn::Viewport { hwnd }`；
   - `plan_video_sizes` 实时预览网页内容区源/输出尺寸或不可用原因。
4. **`ui/app.js`**：
   - 已勾选窗口行内提供暗色分段胶囊切换 `整窗` / `网页内容区`（默认 `整窗`）；窗口列表对 `chrome.exe` / `msedge.exe` 自动标注 `· 支持网页内容区`。

## 3. 验收与测试映射
- **L1 单元**：`sr_enum::viewport::tests::unit_008b_viewport_geometry_*`、`screen_rec_lib::commands::tests::b3_desktop_tests::unit_008b_viewport_dto_and_plan_matrix`、`tests/ui/region_controls.test.cjs` E 组。
- **L2 真机 Chrome**：`tests/sr-itests/tests/viewport_008b.rs`（`.\tools\run-l2-default-desktop.ps1 -Batch V`）——纯红页面中心+四角零浏览器 UI 泄漏、移动两次不断流、缩放触发 `E_VIEWPORT_CHANGED` 并保留可解码 MKV（已实测 PASS）。
