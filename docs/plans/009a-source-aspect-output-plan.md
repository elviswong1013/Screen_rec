# 009A 精简版实施方案：随录制源比例输出、分辨率档位与 008-A 退役

- 状态：已确认（2026-12-11）
- 前置基线：007 B3 Desktop 接线已完成（140/140 单元 + 77/77 管线 + UI 回归全绿）；009A 阶段 2 启动契约 4 点已落地（2026-11-27）
- 工程约束：去防御性编程、控制代码复杂度、保留 PRD 里程碑 A 核心产品行为（AC-1..AC-6、AC-9 回归半、AC-10 及政策 P1/P2/P3/P5）与边界、可独立验证

---

## 1. 目标

1. 窗口、显示器、区域三类视频路统一按**各自录制源比例**输出，彻底移除固定 16:9 画布与黑边 compose（退役 008-A `CanvasConverter`）。
2. 提供共享长边上限档位（`原始尺寸` 默认、3840 / 2560 / 1920 / 1280，仅等比缩小、绝不放大），与编码画质/码率解耦。
3. 开录前经**无状态只读查询**逐路展示源尺寸与拟输出尺寸；启动时以**全路实际首帧 `ContentSize`** 为唯一权威并冻结输出尺寸，失配时零文件拒绝。
4. 区域录制按已确认的**精确奇数物理矩形**裁剪后重采样（双下限 ≥ 64），不再取偶吸附。
5. 运行期源比例变化或同比例缩小至低于冻结输出（P2）时，仅停该路并正常收尾保留已录内容；合法同比例放大/重建走 3 秒恢复幕次（P3）。

---

## 2. 复杂度裁剪（相对历史 R13 规格）

- **不做**：服务端预览票据、prepare/plan 会话表、epoch、OverlayRef、后台轮询刷新、复杂多阶段 PH-01..07 协调状态机框架。
- **保留**：全部 PRD AC-1..6 / AC-9 回归半 / AC-10、无状态尺寸计划（PRD §8.3）、首帧权威屏障、整数精确量化容差（< 2px）以及 P1/P2/P3 政策。
- **留给 009B**：覆盖层取消按钮、清除选区按钮、重选取消保留旧选区、显示器/区域 HMONITOR 物理绑定证明（P4）。

---

## 3. 分层设计

### 3.1 `crates/sr-capture`
- **新增 `aspect.rs`**（纯函数，零平台依赖）：
  - `ResolutionCap`：`Original`（默认）| `Max3840` | `Max2560` | `Max1920` | `Max1280`。
  - `compute_output_size(src_w, src_h, cap, min_axis)`：精确整数计算偶数长边 `B & !1` 与最接近偶数短边，校验 `|out_short * L - out_long * S| < 2 * L`（严格 < 2px）及双轴 `>= min_axis`（区域 64，窗口/显示器 2）；不放大、不强拉到 2px、不静默降档。
  - `is_same_aspect(cur_w, cur_h, frozen_out_w, frozen_out_h)`：同口径整数比例守卫。
  - `RecoveryEpisode`（P3 逻辑状态机）：3s 幕次、最多 2 次 `Recreate`、最多 2 个候选尺寸槽、同尺寸不重复重建、匹配当前候选且可读成功后结束幕次。
- **新增 `converter.rs`**：迁入 `bgra_to_nv12`，提供单一全图 `SourceAspectConverter`（同尺寸跳过缩放直转 NV12；异尺寸 `fast_image_resize` Bilinear U8x4 全图缩放后转 NV12；无黑边 compose）。
- **删除 `canvas.rs`**（退役 008-A `CanvasConverter` 与旧 4 个画布测试），并移除 `region.rs` 中重复的 `RegionConverter` 及偶数裁剪限制（允许精确奇数 ≥ 64 裁剪）。
- **修改 `Cargo.toml` & `wgc.rs`**：在锁定 `windows 0.62.2` 中启用 `Graphics_Capture` / `Graphics_DirectX_Direct3D11` / `Win32_System_WinRT_Graphics_Capture`（零新增 crate、不改 `Cargo.lock`）；实现精简原生 WGC 泵，读取原生 `ContentSize`，在首帧完成权威校验与冻结输出尺寸计算，运行期执行比例守卫与 P2/P3 政策。

### 3.2 `crates/sr-pipeline`
- `VideoCfg`：以 `resolution_cap: ResolutionCap`（默认 `Original`）+ `expected_source: Option<(u32, u32)>` 替代固定画布语义。
- `start_routes_impl` / `start_route_impl`：全路首帧屏障先拉起 WGC 并取得各路权威首帧与冻结 `(out_w, out_h)`，统一按冻结尺寸做 `probe_encoder_size`（消除二次 `& !1` 取偶），全部通过后再建会话目录、预留路径、写 manifest、启动 sidecar 与音轨；任一路失败零目录零文件。
- 新增 `RouteError::SourceSizeMismatch` / `RouteError::AspectUnsupported` 与运行时停路首因码 `E_ASPECT_CHANGED`、`E_SOURCE_TOO_SMALL_FOR_FROZEN_OUTPUT`、`E_CAPTURE_RECOVERY_FAILED`。
- 保留 007 钩子与 009A 阶段 2 契约。

### 3.3 `src-tauri`
- `region.rs`：`confirm_region_record` 取消向下取偶吸附，保留精确整数物理选区（每轴 ≥ 64 且单屏包含）；截图模式不变。
- `commands.rs` & `lib.rs`：新增只读命令 `plan_video_sizes(targets, resolution_cap) -> Vec<PlannedSizeOut>`（窗口用 DWM/Win32 暂定尺寸、显示器用 `sr_enum::monitors`、区域用已确认精确选区，统一走 `compute_output_size`）；`VideoCfgIn` 接收 `resolution_cap` 与可选 `expected_source`。

### 3.4 `ui/`
- `api.js`：新增 `planVideoSizes(targets, resolutionCap)`。
- `app.js`：共享分辨率档位下拉框（原始尺寸默认 / ≤3840 / ≤2560 / ≤1920 / ≤1280），移除 `canvas_limits` 静默过滤；逐路展示 `源 W×H → 输出 W×H` 或不可用/不支持原因；点击开始前重查比对，变化则提示重新确认不启动；携带 `expected_source` 发 `startRoutes`。
- `region.js`：录制模式 `finalRect()` 取消偶数吸附，保留精确整数物理像素。

---

## 4. 边界声明

- **In-Scope**：009 PRD 里程碑 A（AC-1..AC-6、AC-9 回归半、AC-10）、政策 P1/P2/P3、008-A `CanvasConverter` 退役、007 B3 与 009A 阶段 2 零回归。
- **Out-of-Scope**：009B（覆盖层取消按钮、清除选区、重选保留旧选区、P4 HMONITOR 物理绑定证明）、008-B（浏览器 chrome 剔除）、新增外部依赖、改 `Cargo.lock`/`settings.json`/manifest 格式、`git commit`/打包。
- **诚实限制**：无捕获预览的窗口尺寸为 Win32/DWM 暂定值，启动首帧 `ContentSize` 才是唯一权威；P3 的 3s 幕次为逻辑期限而非驱动抢占保证；单元测试与 mock UI 测试不替代真机 WGC 像素/解码验收（L2 单独门禁）。

---

## 5. 验收条件

1. `cargo test -p sr-capture` 全过：覆盖 `compute_output_size` 全矩阵、`SourceAspectConverter` 同尺寸直通与等比缩放无黑边、P2/P3 恢复幕次状态机。
2. `cargo test -p sr-pipeline` 全过：FFmpeg argv 仍禁止 `-vf`/`-filter:v`/`-scale`、全路首帧屏障、既有 77 项无回归。
3. `cargo check -p screen-rec` 与 `cargo test -p screen-rec --lib` 全过：覆盖 `plan_video_sizes`、精确奇数区域确认、既有 140 项（含 007 B3 与 009A 阶段 2）全绿。
4. `rustfmt --check`（改动文件）、`node tests/ui/region_controls.test.cjs`、`node tools/spikes/009a-startup-model/check.mjs` 全过。
5. 真机 L2 门禁（后续单独时段执行，未运行不标通过）：AC-1..6 真实录制解码尺寸/SAR/DAR/无黑边、比例变化停路保留、区域内外图案像素证据、P5 负载回归。
