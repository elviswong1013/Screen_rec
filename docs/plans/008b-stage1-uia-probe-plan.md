# 008-B 阶段 1：精简版网页 Viewport UIA 可行性探测方案

- 状态：已确认（2026-12-12）
- 前置事实（本机实测）：Node `v24.18.0`、Chrome `159.0.8154.58`（`C:\Program Files\Google\Chrome\Application\chrome.exe`）、Windows PowerShell 5.1 内置 `UIAutomationClient` / `UIAutomationTypes` 可用。
- 工程约束：不要防御性编程、控制代码复杂度、零新增依赖、零产品源码改动、明确边界与验收条件。

---

## 1. 交付物

1. **`tools/spikes/008b-uia-probe/fixture-server.mjs`**：Node 内置 `http` + `crypto` 本地服务，绑定 `127.0.0.1:0`，随机 128-bit 令牌路径；提供 `/<t>/main`（300vh 自动滚动 + 同源 iframe + ~4Hz 上报可见 viewport 数值）、`/<t>/frame`、`/<t>/bg`、`POST /<t>/report`、`GET /<t>/state`，其余返回 `404`。
2. **`tools/spikes/008b-uia-probe/probe.ps1`**：Windows PowerShell 5.1（`-NoProfile -MTA`）直线顺序脚本：
   - 校验当前 Win32 桌面为 `Default`（否则立即输出 `BLOCKED` 并以退出码 `2` 退出）；
   - 设置进程级 `PER_MONITOR_AWARE_V2`；
   - 以干净参数（仅 `--user-data-dir=<临时空目录>`、`--no-first-run`、`--no-default-browser-check`、两个 fixture URL；严禁 `--force-renderer-accessibility` / `--remote-debugging*` / `--enable-automation`）启动 Chrome；
   - 按纯 UIA/Win32 规则在 Chrome 主窗口子树中筛选唯一可见顶层 `Document`（`ProcessId == chromePid`、`IsOffscreen == false`、非空矩形位于 DWM 扩展框内、无 `Document` 祖先）；
   - 依次执行 6 步验证：
     - **S1 基线与尺寸对照**：恰 1 候选，固定 REF 对满足 `|UIA_dim - round(CSS_dim * DPR)| <= ceil(DPR)`；
     - **S2 自动滚动不变性**：`scrollH >= 2 * clientH` 且 `scrollY` 实测变化，UIA 高度变化 `<= 1px`；
     - **S3 窗口移动（2 处工作区内位置）**：DWM 实际位移误差 `<= 1px`，相对偏移 `(UIA.L - DWM.L, UIA.T - DWM.T)` 与基线差 `<= 1px`、宽高不变；
     - **S4 窗口缩放（2 组尺寸）**：3s 内观测到 UIA 尺寸更新并满足 S1 尺寸判据；
     - **S5 最小化与恢复**：最小化 `IsIconic == true`，恢复后四边与最小化前样本差 `<= 1px`；
     - **S6 自然关闭与清理**：`WM_CLOSE` 后 10s 内自然退出，输出无 token 摘要 JSON 至 `docs/evidence/008b/stage1-uia-probe-result.json`（退出码 `0=GO`、`1=NO-GO`、`2=BLOCKED`）。

---

## 2. 边界声明

- **In-Scope**：本方案文档落盘、`tools/spikes/008b-uia-probe/` 下 2 个脚本、当前环境下的语法与本地服务/隔离桌面自检。
- **Out-of-Scope**：不修改 `crates/`、`src-tauri/`、`ui/`、`Cargo.toml`；不执行 WGC 抓图/录屏（属阶段 2）；不覆盖 Edge/手动切换 DevTools/跨 DPI；不执行 `git commit` 或 `git push`。

---

## 3. 验收条件

- **AC-1**：`node --check tools/spikes/008b-uia-probe/fixture-server.mjs` 通过，且本地回环 HTTP 自测验证 `/main`、`/frame`、`/report`、`/state` 与未知路径 `404` 后干净退出。
- **AC-2**：`probe.ps1` PowerShell AST 语法无错，在 `exebox-...` 隔离桌面下直接输出 `BLOCKED` 并以退出码 `2` 退出（不启动 Chrome）。
- **AC-3**：`git status --short` 仅含本方案与 `tools/spikes/008b-uia-probe/` 下 2 个文件，零产品代码污染。
- **AC-4（人工 Default 桌面）**：在交互式 `Default` 桌面运行 `powershell -NoProfile -MTA -ExecutionPolicy Bypass -File tools/spikes/008b-uia-probe/probe.ps1`，产出 `docs/evidence/008b/stage1-uia-probe-result.json` 并给出明确 `GO` / `NO-GO` 结论。
