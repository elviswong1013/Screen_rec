# 高性价比微优化三件套方案（全目标 6 档画质 + WGC 缓冲复用 + 浏览器标识）

- 状态：已确认（2026-12-13）
- 工程约束：不要防御性编程、控制代码复杂度、零新增依赖（`Cargo.lock` 零变更）。

---

## 1. 全视频目标 6 档画质（6 / 12 / 20 / 35 / 50 / 80 Mbps）

1. **`crates/sr-pipeline/src/route.rs`**：`effective_video_quality(_target, requested)` 直接返回 `requested`（窗口 / 网页内容区 / 显示器 / 区域统一尊重请求档位，默认仍为 `Hd` 12M）；同步更新 `crates/sr-pipeline/tests/region_quality.rs`。
2. **`src-tauri/src/commands.rs`**：`VideoCfgIn` 新增 `#[serde(default)] pub quality: Option<RegionQualityIn>`；区域路保持 `region_options.quality` 优先（零破坏 007 契约），窗口/网页内容区/显示器路取 `cfg.video.quality.unwrap_or_default()`；补充单测。
3. **`ui/app.js` + `tests/ui/region_controls.test.cjs`**：新增 `state.cfg.videoQuality`（默认 `'hd'`）与非区域视频目标时的「视频画质」6 档下拉 `#cfg-video-quality`（与区域画质共用同一选项生成函数）；非区域路发送 `video.quality`，区域路保持 `region_options.quality` 不变。

---

## 2. `crates/sr-capture/src/wgc.rs` 复用帧读回缓冲

- `PumpState` 新增 `scratch: Vec<u8>` 字段，`readback_and_publish` 接收 `scratch: &mut Vec<u8>` 复用已分配容量，消除每帧 `Vec::new()` 堆分配。

---

## 3. 窗口列表标注 Chrome / Edge 支持网页内容区

- `ui/app.js` 新增 `isViewportBrowser(w)`，对 `chrome.exe` / `msedge.exe` 在窗口列表 `meta` 中附加 `· 支持网页内容区` 标识。

---

## 4. 边界与验收条件

- **In-Scope**：本方案落盘、上述三项优化、全仓 L1 与 UI 回归及 Release 编译。
- **Out-of-Scope**：零新依赖、`Cargo.lock` 零变更、不引入 CQP/H.265/全局快捷键、不自动 `git commit` / `git push`。
- **AC-1**：`cargo test -p sr-capture`、`cargo test -p sr-pipeline`、`cargo test -p screen-rec --lib`、`cargo build --release -p screen-rec` 全部退出码 `0`，0 failed，0 warnings。
- **AC-2**：`node tests/ui/region_controls.test.cjs` 退出码 `0`（含新增非区域 `video.quality` 与浏览器标识断言）。
- **AC-3**：`rustfmt --check --edition 2021` 通过且 `git diff Cargo.lock` 为空。
