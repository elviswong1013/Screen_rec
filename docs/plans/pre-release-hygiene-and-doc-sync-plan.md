# 发版前零警告收口、打包资源核验与文档基线同步方案

- 状态：已确认（2026-12-12）
- 前置基线：007 B3、009A、009B 与全仓 L1 回归已提交至本地（`bfefa01`、`ed4059f`）；008-B 阶段 1 UIA 探测脚本已落盘，尚未在 `Default` 桌面运行；本机未安装 `cargo-tauri` CLI。
- 工程约束：不要防御性编程、控制代码复杂度、仅本地提交不推送。

---

## 1. `src-tauri` 零编译警告收口

- `src-tauri/src/region.rs`：删除未使用的私有方法 `RegionOverlayState::is_closing`。
- `src-tauri/src/region_border.rs`：
  - 为 `BorderWindowSpec::token`、`NativeSnapshot::{closing, pending_cleanup}`、`NativeTokenSnapshot::{source_token, status}` 与 `NativeWindow::for_test` 添加精准 `#[allow(dead_code)]`（仅测试读取的字段/辅助，不放全局 allow）；
  - 清理测试内部 `Caller::token` 未使用字段警告。

---

## 2. `tauri.conf.json` 打包资源静态核验

- 只读核验 `src-tauri/tauri.conf.json` 内声明的 `build.frontendDist`（`../ui`）、`bundle.icon`（`icons/icon.ico`）与全部 7 项 `bundle.resources`（`ffmpeg.exe`、`ffprobe.exe` 及 5 个许可证/构建说明文件）均真实存在且非空。

---

## 3. `README.md` 能力基线诚实同步

- 更新 `README.md` 顶部能力快照段落，如实反映 007 B3、009A（随源比例输出与分辨率档位，替代旧 16:9 固定画布）与 009B（选区取消/清除/重选保留与 P4 HMONITOR 绑定）的源码与 L1 验收状态，同时诚实标注 `Default` 桌面真机 L2 与 008-B 阶段 1 UIA 探测待人工实测。

---

## 4. 本地提交收口（仅本地，不推送）

- 将 008-B 阶段 1 探测脚本与本次零警告/文档同步合并为 1 笔干净本地提交：
  - `chore: zero-warning src-tauri cleanup, README baseline sync, and 008-B stage-1 UIA probe`

---

## 5. 边界与验收条件

- **In-Scope**：本方案落盘、`src-tauri` 零警告清理、`tauri.conf.json` 打包资源只读核验、`README.md` 顶部快照更新、全仓回归与 1 笔本地提交。
- **Out-of-Scope**：不安装 `cargo-tauri` 或构建安装包；不推进 008-B 阶段 2 或改动录制行为；绝不 `git push`。
- **AC-1**：`cargo build --release -p screen-rec` 退出码 `0` 且 `warning:` 为 **0**。
- **AC-2**：`cargo test --workspace` 与 `rustfmt --check` 退出码 `0`，0 failed，编译 `warning:` 为 **0**。
- **AC-3**：`tauri.conf.json` 声明的全部前端目录、图标与 7 项打包资源全部存在且非空。
- **AC-4**：新增 1 笔本地提交，`git status --short` 为空，未执行 `git push`。
