# GUI 二轮精简、全局快捷键开关与前端视图解耦方案（6 项全量）

## 1. 目标与范围
1. **「整窗 / 网页内容区」胶囊仅对 Chrome / Edge 显示**（`ui/app.js` `targetRow` 校验 `isViewportBrowser(t)`）。
2. **截图历史与合并完成态复用 `reveal_file`（「打开位置」）+ 截图页就地「刷新」按钮**。
3. **设置页用原生 `<details>` 折叠低频「高级选项」**（采样率、编码器、分段时长、保留原始分段、文件名含窗口标题）。
4. **纯录音输出目录统一单行折叠 + 目标栏补「清空已选（N）」**（仅清空 `state.selected`，不触碰 `state.regionTarget`）。
5. **全局快捷键 `Ctrl+Shift+R` 运行期开关**（`settings.rs` `global_hotkey_enabled: bool`，默认 `true`；`lib.rs` 经 `PostThreadMessageW` 实时 `RegisterHotKey` / `UnregisterHotKey` 释放 OS 热键）。
6. **渐进拆分 `ui/app.js`**：将截图、合并、设置、关于 4 个独立副视图抽离为 `ui/views.js`（`window.SRViews`），零构建依赖，保持 `tests/ui/region_controls.test.cjs` 零修改兼容。

## 2. 边界
- 零新增第三方 crate（`Cargo.lock` 0 diff）。
- 零 007 / 008-B / 009A / 009B 回归；`清空已选` 不触碰区域选区或正在录制的路由。
- 按 `.agents/rules/doc-sync.md` 同步更新 `docs/prd/010-ux-quality-and-interactive-guide.md`、`specs/010-ux-quality-and-interactive-guide.md` 与 `docs/guide/index.html`。
- 不自动执行 `git commit` / `git push`。

## 3. 验收条件
- **AC-1**：`node tests/ui/region_controls.test.cjs`（A/B/C/D/E 含 headless Chrome）100% PASS。
- **AC-2**：`cargo test -p screen-rec --lib` 0 failed、0 warnings（含 `global_hotkey_enabled` 持久化单测）。
- **AC-3**：`rustfmt --check`、`git diff --stat Cargo.lock`（0 diff）、`ui/views.js` 与 `docs/guide/index.html` 语法校验全部通过。
- **AC-4**：`cargo build --release -p screen-rec`（若未被占用则同步跑 `tools/build-portable.ps1`）0 warnings 通过。
