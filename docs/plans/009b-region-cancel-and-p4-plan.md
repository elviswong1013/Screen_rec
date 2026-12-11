# 009B 精简版实施方案：选区取消/清除/重选保留、P4 物理显示器绑定与 `sr-itests` 对齐

- 状态：已确认（2026-12-11）
- 前置基线：007 B3 Desktop 接线已完成（141/141 单测）、009A 随录制源比例输出已完成（`sr-capture` 12/12、`sr-pipeline` 77/77、`screen-rec` 141/141、UI 回归与 `check.mjs` 全绿）
- 工程约束：去防御性编程、控制代码复杂度、保留 PRD 里程碑 B（AC-7、AC-8、AC-9、P4）核心行为与边界、恢复 `sr-itests` 编译绿灯

---

## 1. 目标

1. **AC-7 框选中取消**：覆盖层提供可点击“取消”按钮与 `Esc`（空闲/拖拽/确认等待中均可取消），点击取消不误触拖拽或确认；取消失败在覆盖层顶部显式展示，不只写控制台。
2. **AC-8 清除与重选保留**：已确认、未开录区域旁提供“清除选区”按钮，仅移除该区域目标；重选框选时取消或打开失败保留旧区域及其音源配置，仅新区域确认成功才替换；不影响其他窗口/显示器目标、在录路由或文件。
3. **AC-9 请求代次**：取消、清除、重选与确认按 `request_id` 单次交付仲裁，迟到确认/取消不恢复已清除目标、不覆盖新请求、不重复交付。
4. **P4 物理显示器证明与 HMONITOR 绑定**：显示器与区域录制启动一律使用经物理绑定证明（非零 `HMONITOR` + 唯一非空 GDI 名 + `DEVMODE` 成功 + 可选稳定 `device_path`）取得的 `HMONITOR` 创建 WGC 捕获项，禁止仅靠序数（`Monitor::from_index`）猜测；缺失/歧义/仅 `rcMonitor` 回退时 fail-closed。
5. **`sr-itests` 编译对齐**：将 `tests/sr-itests/tests/*.rs`（16 个文件）中的旧 `VideoCfg { canvas_w, canvas_h }` 迁移到 009A `VideoCfg { resolution_cap, expected_source }`，恢复 `cargo test -p sr-itests --no-run` 全绿。

---

## 2. 分层设计

### 2.1 P4 物理显示器证明与 HMONITOR 绑定
- **`crates/sr-enum/src/monitors.rs`**：
  - `MonitorEntry` 新增 `pub hmonitor: isize`（来自 `EnumDisplayMonitors` 回调）与 `pub devmode_ok: bool`（`EnumDisplaySettingsW` 成功为 `true`）。
  - `query_display_targets` 返回 `Result<Vec<DisplayTargetMeta>, String>`，不再把 `QueryDisplayConfig` 失败静默折叠为空 `Vec`（`list_monitors` 保持 UI 宽容，新增 `list_monitors_strict`）。
  - 新增纯函数校验 `validate_physical_monitor`、`resolve_monitor_by_key`、`resolve_monitor_by_index`：要求 `hmonitor != 0`、`devmode_ok == true`、唯一非空 `gdi_device_name` 与无歧义匹配；不满足一律 fail-closed。
- **`crates/sr-capture/src/wgc.rs`**：
  - 新增 `start_monitor_stream_hmonitor(hmonitor: isize, opts)` 与 `start_region_stream_hmonitor(hmonitor: isize, full_width, full_height, crop, opts, loss)`，直接调用 `IGraphicsCaptureItemInterop::CreateForMonitor(HMONITOR(hmonitor))`。
- **`crates/sr-pipeline/src/route.rs`**：
  - 显示器与区域启动路径均经 `sr_enum::monitors::list_monitors()` + `resolve_monitor_by_index` / `resolve_monitor_by_key` 取经证明的 `hmonitor`，调用 `start_*_stream_hmonitor`（录制路径彻底移除 `Monitor::from_index`）。

### 2.2 AC-7 覆盖层取消按钮与可见报错
- **`ui/region.html`**：在 `.region-hint` 内增加可点击按钮 `<button type="button" id="btn-cancel" class="region-cancel-btn">取消</button>`。
- **`ui/region.js`**：为 `#btn-cancel` 阻断 `mousedown`/`mouseup`/`mousemove` 冒泡防止误触拖拽或确认；`cancel()` 在空闲/拖拽/确认等待中均可取消；取消失败通过 `showError(...)` 在覆盖层显式展示。

### 2.3 AC-8 / AC-9 清除选区、重选保留与请求代次
- **`ui/app.js`**：
  - 打开重选覆盖层时**不再预先清空 `state.regionTarget`**，仅分配新 `state.regionRequestId`。
  - `listenRegionCancelled` 与 `openRegionOverlay` 失败分支仅清 `state.regionRequestId = null`，保留旧 `state.regionTarget` 与 `state.regionAudio`。
  - `listenRegionTarget` 命中当前 `state.regionRequestId` 后立即单次消费（置 `null`）并替换 `state.regionTarget` + 刷新尺寸计划。
  - 配置面板已确认区域旁新增 `<button type="button" id="btn-clear-region" class="btn-sm btn-ghost">清除选区</button>`，仅清除 `regionTarget` 与 `regionRequestId`，不触碰其他选中目标、在录路由或文件。

### 2.4 `tests/sr-itests` 编译对齐
- 更新 `tests/sr-itests/tests/*.rs`（16 个文件）的 `VideoCfg` 字面量为 `resolution_cap: ResolutionCap::Original, expected_source: None`，保持 `#[ignore]` 与既有断言结构不变。

---

## 3. 边界声明

- **In-Scope**：009 PRD 里程碑 B（AC-7、AC-8、AC-9、P4）、`tests/sr-itests` 编译对齐、007 B3 与 009A 零回归。
- **Out-of-Scope**：008-B（浏览器 chrome 剔除）、新增外部依赖、修改 `Cargo.lock`/`settings.json`/manifest 格式、执行真机 L2 录制、`git commit`/打包。

---

## 4. 验收条件

1. `cargo test -p sr-enum` 全过（含 P4 物理绑定证明单测：拒绝 `devmode_ok=false` / `hmonitor=0` / 歧义匹配、验证序数交换按 `device_path` 不串屏）。
2. `cargo test -p sr-capture`、`cargo test -p sr-pipeline`、`cargo check -p screen-rec`、`cargo test -p screen-rec --lib` 全过。
3. `cargo test -p sr-itests --no-run` 退出码 0（16 个集成测试文件全部通过编译）。
4. `node tests/ui/region_controls.test.cjs` 全过（含新增 009B 清除选区、重选保留、迟到代次过滤、覆盖层取消按钮不误触拖拽断言）。
5. `rustfmt --check`（改动文件）通过。
6. 真机多屏交互验证归入后续单独时段，未运行不标通过。
