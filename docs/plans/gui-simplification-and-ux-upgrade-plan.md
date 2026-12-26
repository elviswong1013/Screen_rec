# GUI 精简降噪与高频交互升级方案（6 项全量实施）

- 状态：已确认（2026-12-26）
- 工程约束：不要防御性编程、控制代码复杂度、零新增依赖（`Cargo.lock` 零变更）、不破坏既有 007/008-B/009A/009B 自动化测试契约。

---

## 1. 交付项

1. **清理规格书式长文案**（`ui/index.html`、`ui/app.js`）：各视图 `<p class="view-desc">` 收紧为 1 句简短人话，次要说明移入悬停 `title` 提示。
2. **「音轨模式」改紧凑分段胶囊**（`ui/app.js`、`ui/styles.css`）：以 `.seg-toggle` 替换两个多行单选框（`应用隔离 | 全音轨`），`!loopbackOk` 时禁用 `应用隔离`。
3. **顶部 `#caps-row` 正常时收拢**（`ui/app.js`）：环境全部就绪时仅渲染 1 个紧凑编码器徽标，存在降级/不可用项时保留警告与错误徽标。
4. **「录制」页输出目录去常驻输入框**（`ui/app.js`、`ui/styles.css`）：默认单行展示路径 + `打开目录` + `修改`，点击 `修改` 展开 `#cfg-outdir` 输入框。
5. **已完成任务卡片增加「打开位置」**（`src-tauri/src/commands.rs`、`src-tauri/src/lib.rs`、`ui/api.js`、`ui/app.js`）：新增 `reveal_file` 命令调用 `explorer.exe /select,<path>`，在 `done` 卡片底部 `移除` 旁增加 `打开位置`。
6. **「合并」页支持拖入 `.mkv` / `.mp4` 文件**（`ui/api.js`、`ui/app.js`、`ui/index.html`）：监听 Tauri 原生 `tauri://drag-drop` 事件，拖入有效视频文件自动去重入列并默认勾选。
7. **文档同步**（遵循 `.agents/rules/doc-sync.md`）：同步更新 `docs/prd/010-ux-quality-and-interactive-guide.md`、`specs/010-ux-quality-and-interactive-guide.md` 与 `docs/guide/index.html`。

---

## 2. 边界与验收条件

- **In-Scope**：上述 6 项 UI/交互优化、`reveal_file` 命令、文档同步、全量回归测试与便携版构建。
- **Out-of-Scope**：零新依赖（`Cargo.lock` 零变更）；不改动录制/捕获/编码核心；不自动 `git commit` / `git push`。
- **AC-1**：`node tests/ui/region_controls.test.cjs` 退出码 `0`（A/B/C/D/E 含 headless Chrome 全绿）。
- **AC-2**：`rustfmt --check` 与 `cargo test -p screen-rec --lib` 退出码 `0`（0 failed，0 warnings）。
- **AC-3**：`docs/guide/index.html` 内联 `<script>` 语法通过，`git diff Cargo.lock` 为空。
- **AC-4**：`tools/build-portable.ps1` 退出码 `0`（0 warnings），产出最新 `dist\Screen_rec-portable\screen-rec.exe`。
