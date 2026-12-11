# 工作树本地提交收口、Release 构建验证与 Default 桌面 L2 闭环方案

- 状态：已确认（2026-12-12）
- 前置基线：007 B3 桌面接线、009A、009B、`wgc.rs` 线程级 `DispatcherQueue` 补齐与 `sr-itests` 对齐均已完成且全仓 L1 全绿；Batch A 中 `A3` 与 `A5 (2/3)` 已真机 PASS，其余受执行器 `exebox-...` 隔离桌面阻塞。
- 工程约束：不要防御性编程、控制代码复杂度、明确边界与验收条件、仅本地提交不推送。

---

## 1. Release 构建验证（无代码改动）

- 执行 `cargo build --release -p screen-rec`，验证桌面端 release 二进制可干净编译链接并产出 `target/release/screen-rec.exe`。
- 不做额外代码重构或无关告警清理，保持已验收 L1 基线零扰动。

---

## 2. 极简 Default 桌面真机 L2 验收脚本

新增 `tools/run-l2-default-desktop.ps1`（≤ 50 行，直线执行、无冗余封装、不吞退出码）：
1. 启动时通过 `GetThreadDesktop` 校验当前桌面名，若非 `Default`（如 `exebox-...`），直接输出原因并以非零退出码终止。
2. 支持参数 `-Batch`：
   - `A`（默认）：依次执行被隔离阻塞的 Batch A 剩余 5 组用例（`A1`、`A2` 两项、`A4`、`A5` 全量）。
   - `B1`：设置 `SR_REGION_BORDER_REAL_L2=1` 执行 `region_border_windows`（结束后清理环境变量）。
   - `B2`：执行 `it_region_cursor_pixels_on_off`。
   - `B3`：执行 `cargo run -p screen-rec`。
3. 汇总每项结果（PASS / FAIL），任一项失败时脚本返回非零退出码。

---

## 3. 工作树两笔本地提交收口（仅本地，不推送）

提交前核对 `git status --short` 确认无临时文件，拆为 2 笔清晰本地提交：
1. **Commit 1（生产代码与测试）**：`crates/`、`src-tauri/`、`ui/`、`tests/`
   - `feat: 007 B3 border wiring, 009A source-aspect output, and 009B region cancel/P4 HMONITOR`
2. **Commit 2（规格、方案、证据与验收工具）**：`docs/`、`specs/`、`tools/`
   - `docs: 007/008/009 specs, plans, evidence, and Default-desktop L2 runner`

---

## 4. 边界声明

- **In-Scope**：定稿方案落盘、release 构建验证、`tools/run-l2-default-desktop.ps1`、2 笔本地 `git commit`、更新 `walkthrough.md`。
- **Out-of-Scope**：绝不 `git push`；不绕过 `exebox-...` 桌面隔离；不伪造 Default 桌面 L2 结果；不改动已绿灯的生产代码；不推进 008-B 或构建安装包。

---

## 5. 验收条件

- **AC-1**：`cargo build --release -p screen-rec` 退出码 `0`，产出 `target/release/screen-rec.exe`。
- **AC-2**：`cargo test --workspace` 与 `node tests/ui/region_controls.test.cjs` 退出码 `0`（0 failed）。
- **AC-3**：`tools/run-l2-default-desktop.ps1` 语法无误，且在 `exebox-...` 隔离桌面下立即拒绝执行并返回非零退出码。
- **AC-4**：恰好新增 2 笔本地提交，`git status --short` 为空，未执行任何 `git push`。
- **AC-5（人工 Default 桌面）**：用户在本机交互式 `Default` 桌面运行 `.\tools\run-l2-default-desktop.ps1 -Batch A` 及 `B1`/`B2`/`B3` 全部通过。
