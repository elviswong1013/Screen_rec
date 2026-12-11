# 007 + 009A + 009B 真机 L2 实测验收执行方案

- 状态：已确认（2026-12-12）
- 前置基线：全仓代码与 L1/UI 自动化门禁（`cargo test --workspace`、`node tests/ui/region_controls.test.cjs`、`check.mjs`、`rustfmt --check`）全部绿灯。
- 工程约束：去防御性编程、控制代码复杂度、区分无人值守自动化用例与操作员交互用例、诚实记录实测结果。

---

## 1. 新增 009A 真机 L2 自动化用例

- **新增 `tests/sr-itests/tests/aspect_009a.rs`**（标 `#[ignore = "L2：真机 WGC/FFmpeg 009A 随源比例实测"]`，零生产代码改动）：
  1. `it_009a_non16x9_window_follows_source_aspect`：非 16:9 彩色窗口（`900×520`）分别以 `ResolutionCap::Original` 与 `ResolutionCap::Max1280` 录制，`ffprobe` 校验输出宽高精确匹配 `compute_output_size` 且无 studio-black 黑边。
  2. `it_009a_odd_region_crops_exact_and_scales_no_letterbox`：奇数选区（`451×301`）以 `ResolutionCap::Original` 录制，`ffprobe` 校验输出尺寸 `450×300` 且解码非全黑/无额外黑画布。
  3. `it_009a_aspect_change_stops_route_and_retains_valid_file`：录制测试窗口期间改变窗口比例（`900×520` → `520×900`），验证自动停路、`stop_notice.code == "E_ASPECT_CHANGED"` 且成品 MKV 可正常解码。

---

## 2. 批次 A：无人值守真机自动化

| 序号 | 验收项 | 命令 | 验收条件 |
|---|---|---|---|
| A1 | 009A 窗口基本非黑帧与收尾 | `cargo test -p sr-itests --test route it_single_route_frames_nonblank -- --ignored --nocapture` | exit 0，成品非黑帧且解码有效 |
| A2 | 009A AC-6 区域裁剪范围/48k/MP4 | `cargo test -p sr-itests --test region_video it_region_video_rect_48k -- --ignored --nocapture` 与 `it_region_container_mp4` | exit 0，尺寸精确、内外图案匹配、无黑边 |
| A3 | 009A 编码器不支持尺寸拒绝 | `cargo test -p sr-itests --test region_video it_region_size_unsupported_rejects -- --ignored --nocapture` | exit 0，明确拒绝且零降档/零残留文件 |
| A4 | 009A 并发窗口+区域独立收尾 | `cargo test -p sr-itests --test region_video it_region_concurrent_window -- --ignored --nocapture` | exit 0，两路各自按自身比例独立收尾 |
| A5 | 009A 随源比例/奇数区域/比例变化停路 | `cargo test -p sr-itests --test aspect_009a -- --ignored --nocapture` | exit 0，3 项全 PASS，`E_ASPECT_CHANGED` 保留成品 |

---

## 3. 批次 B：操作员目视与桌面交互验证

| 序号 | 验收项 | 执行方式 | 验收条件 |
|---|---|---|---|
| B1 | 007 范围边框排除与不抢前台 | `cargo test -p screen-rec --test region_border_windows it_region_border_excluded_and_nonactivating -- --ignored --nocapture`（需控制台输入 `VISIBLE`/`GONE`） | 边框可见且不抢前台/鼠标穿透；成品环带无边框；退出无残留 |
| B2 | 007 光标开关像素对照 | `cargo test -p sr-itests --test region_video it_region_cursor_pixels_on_off -- --ignored --nocapture`（运行期间不移动鼠标） | 开启可见指针像素，关闭无指针像素 |
| B3 | 009B 桌面 GUI 交互（AC-7/8/9 & P4） | `cargo run -p screen-rec` 手工走查：① 覆盖层空闲/拖拽中点击“取消”与按 `Esc`；② 重选取消保留旧选区与音源；③ “清除选区”仅清区域保留其他目标；④ 多屏（如有）核对无串屏 | 全部 4 步符合预期，无误触拖拽、无崩溃 |

---

## 4. 边界声明

- **In-Scope**：新增 `aspect_009a.rs`、执行批次 A 无人值守真机 L2 用例、如实记录原始退出码与结果、提供批次 B 命令。
- **Out-of-Scope**：不修改生产代码（除非 L2 暴露真实 bug 时先汇报再修）、不执行 `git commit`/`git push`、不替操作员伪造目视确认。
- **诚实边界**：受环境限制未通过或未运行的条目如实标 `BLOCKED` / `NOT RUN`，绝不冒充通过。
