# 实时音频电平、原生目录选择、暂停/继续录制、截图热键与 CI 流水线方案（4 项全量）

## 1. 目标与范围
1. **实时音频电平条（`route_level`）**：`sr-pipeline` 音频泵计算每轨 `pcm_rms` 回调 `level_sink`，`src-tauri` 转发至既有 `ChannelHub::publish_level`（≤10Hz 节流），前端卡片电平条实时响应。
2. **原生文件夹选择弹窗（`pick_directory`）**：复用 `windows 0.62`（`Win32_System_Com` + `Win32_UI_Shell`）调用 `IFileOpenDialog`（`FOS_PICKFOLDERS`），录制页与设置页新增「浏览…」按钮。
3. **无缝暂停 / 继续录制 + 全局区域截图热键（`Ctrl+Shift+S`）**：
   - 暂停/继续通过 `Shared.paused` 原子标志冻结视频 CFR 写帧与音频排空丢弃，零 FFmpeg 重启、零同步漂移；
   - `Ctrl+Shift+S` 与 `Ctrl+Shift+R` 共用单热键线程与 `global_hotkey_enabled` 开关，关闭即 OS 级释放。
4. **GitHub Actions CI & Release（`.github/workflows/ci.yml`）**：Windows Runner 自动执行 `rustfmt`、`cargo test --workspace`、`node tests/ui/region_controls.test.cjs` 与 Tag Release 构建上传。

## 2. 边界
- 零新增外部 crate（`Cargo.lock` 0 diff）。
- 不修改 `RouteConfig` / `AudioOnlyConfig` 既有字段；暂停态下停止自动解除暂停走正常 EOF 收尾。
- 按 `.agents/rules/doc-sync.md` 同步更新 `docs/prd/010-ux-quality-and-interactive-guide.md`、`specs/010-ux-quality-and-interactive-guide.md` 与 `docs/guide/index.html`。

## 3. 验收条件
- **AC-1**：`cargo test -p sr-pipeline` 0 failed、0 warnings（含 `pcm_rms` 与暂停单测）。
- **AC-2**：`cargo test -p screen-rec --lib` 0 failed、0 warnings。
- **AC-3**：`node tests/ui/region_controls.test.cjs` A/B/C/D/E 含 headless Chrome 100% PASS。
- **AC-4**：`rustfmt --check`、`Cargo.lock` 0 diff、`ui/*.js` 与 `docs/guide/index.html` 语法校验通过。
- **AC-5**：`tools/build-portable.ps1` 0 warnings 通过并刷新 `dist\Screen_rec-portable\screen-rec.exe`。
