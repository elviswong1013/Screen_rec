# 010 - 全目标 6 档画质、高频体验增强与交互式技术文档（SDD）

Status: Implemented
Version: 1
Created: 2026-12-16
Updated: 2026-12-27
PRD: `docs/prd/010-ux-quality-and-interactive-guide.md`
Plan: `docs/plans/quality-all-targets-and-wgc-scratch-plan.md`, `docs/plans/gui-simplification-and-ux-upgrade-plan.md`, `docs/plans/ux-polish-hotkey-and-views-split-plan.md`, `docs/plans/levels-picker-pause-ci-plan.md`
Tutorial: `docs/guide/index.html`

## 1. 需求与实现映射
| REQ | 对应实现 | 边界说明 |
|---|---|---|
| REQ-1 六档全目标画质 | `crates/sr-pipeline/src/{route,sidecar}.rs`（`VideoQuality::{Standard,Hd,High,Ultra,Extreme,Max}` → `6M/12M/20M/35M/50M/80M`，`effective_video_quality` 全目标透传）；`src-tauri/src/commands.rs`（`VideoCfgIn::quality: Option<RegionQualityIn>`）；`ui/app.js`（`#cfg-video-quality` + `#cfg-region-quality` 共用 `QUALITY_OPTIONS`） | 默认仍为 `hd(12M)`；旧 JSON 缺 `video.quality` 向后兼容；区域路 `region_options.quality` 契约不变。 |
| REQ-2 WGC 帧缓冲复用 | `crates/sr-capture/src/wgc.rs`（`PumpState::scratch: Vec<u8>` 复用读回缓冲） | 消除每帧 `Vec::new()` 堆分配，零新依赖。 |
| REQ-3 偏好持久化与 Win11 黄框 | `src-tauri/src/settings.rs`（`video_quality`、`region_quality`、`resolution_cap`、`wgc_border` + 归一化）；`crates/sr-capture/src/wgc.rs`（`WGC_BORDER_REQUIRED` + `SetIsBorderRequired`）；`src-tauri/src/lib.rs` 与 `ui/app.js` | `wgc_border=false` 仅在支持 `IsBorderRequired` 的 Win11 生效，旧系统自动忽略。 |
| REQ-4 全局快捷键 | `src-tauri/Cargo.toml`（启用已锁定 `windows 0.62` `Win32_UI_Input_KeyboardAndMouse`）；`src-tauri/src/lib.rs`（`spawn_global_hotkey` 注册 `Ctrl+Shift+R` 发出 `global_toggle_recording`）；`ui/api.js` & `ui/app.js` | 复用既有开始/全部停止入口，不另建状态机。 |
| REQ-5 GUI 精修与快捷操作 | `ui/styles.css`（`.win-mode-toggle`/`.btn-xs` 暗色胶囊与 900px 断点）；`src-tauri/src/commands.rs`（`open_directory`）；`ui/app.js`（紧凑右栏、顶部 `重选区域（W×H）`、`打开目录`、`一键移除（N）`、`· 支持网页内容区` 标注） | `一键移除（N）` 仅移除 `done`/`failed`/`error` 卡片，绝不触碰在录路或删除文件。 |
| REQ-6 便携打包与文档同步机制 | `tools/build-portable.ps1`（组装 `dist/Screen_rec-portable/`）；`docs/guide/index.html`（离线动态架构图/流程图/教学）；`specs/README.md` 与 `.agents/rules/doc-sync.md`（自动文档同步门） | `dist/` 保持 `.gitignore` 忽略；每次代码/UI 更新须同步更新受影响的 PRD/SDD、`README.md` 与 `docs/guide/index.html`。 |
| REQ-7 GUI 精简降噪与高频直达 | `src-tauri/src/{commands,lib}.rs`（`reveal_file` 调用 `explorer.exe /select,<path>`）；`ui/{index.html,styles.css,api.js,app.js,views.js}`（精简副标题、`.seg-toggle` 音轨模式、正常态单枚编码器徽章、`.outdir-compact` 折叠输出目录、已完成卡片/截图历史/合并完成态「打开位置」、截图页「刷新」、目标栏「清空已选（N）」、合并视图 `tauri://drag-drop` 拖入 `.mkv`/`.mp4`） | 仅 `done` 卡片显示「打开位置」；拖拽仅在合并视图生效并自动去重；「清空已选」不触碰区域选区；不触碰 007 区域录制文案与 DTO 契约。 |
| REQ-8 浏览器专属胶囊、全局热键开关与副视图解耦 | `src-tauri/src/{settings,lib}.rs`（`global_hotkey_enabled: bool` 默认 `true`，经 `PostThreadMessageW` 运行期实时 `RegisterHotKey`/`UnregisterHotKey` 管控 `Ctrl+Shift+R` 与 `Ctrl+Shift+S`）；`ui/app.js`（`isViewportBrowser(t)` 过滤胶囊）；`ui/views.js`（抽离截图/合并/设置/关于 4 视图，设置页 `<details class="settings-advanced">` 折叠低频项） | `Cargo.lock` 0 diff；关闭全局快捷键立即向系统释放热键不吞键；`ui/views.js` 零构建依赖且保持 Node VM 单测零修改通过。 |
| REQ-9 实时电平、原生目录选择、暂停/继续、定时/静止自动停止与 CI | `crates/sr-pipeline/src/route.rs`（`pcm_rms`、`frames_static`、`LevelSink`、`RouteHandle`/`AudioOnlyHandle` `set_level_sink`/`set_paused`/`set_idle_stop_secs`）；`src-tauri/src/commands.rs`（绑定 `publish_level`、`pick_directory`、`pause_route`/`resume_route`、支持运行期修改/延长/取消的 `schedule_auto_stop`、`set_idle_stop`）；`ui/{api,app,views}.js`（「浏览…」、暂停/继续、`#cfg-autostop`、`#cfg-idlestop`、录制中卡片内联「改定时/设定时」与 `+1/+5/+10分`/自定义/取消定时、`Ctrl+Shift+S`）；`.github/workflows/ci.yml` | 不改动 `RouteConfig`/`AudioOnlyConfig` 既有字段；暂停态自动冻结定时与静止计时；静止判定稀疏抽样 NV12 Y 平面（1Hz，容忍 ±2 抖动）触发 `E_IDLE_STOP` 优雅收尾；`Cargo.lock` 0 diff。 |

## 2. 验证结果
- `cargo test -p sr-capture`（12/12）、`cargo test -p sr-pipeline`（77/77）、`cargo test -p screen-rec --lib`（142/142）：全部 PASS，0 warnings。
- `node tests/ui/region_controls.test.cjs`（A/B/C/D/E 含 headless Chrome）：全部 PASS。
- `tools/build-portable.ps1`：exit 0，0 warnings，产出 `dist/Screen_rec-portable/screen-rec.exe`。
- `docs/guide/index.html`：离线内联 JS 语法校验通过（36,489 字节，零外链）。
