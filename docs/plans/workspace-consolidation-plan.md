# 全仓收口与发布前准备方案

- 状态：已确认（2026-12-11）
- 前置基线：007 B3 Desktop 接线、009A（随录制源比例输出 + 分辨率档位 + 008-A 退役）、009B（选区取消/清除/重选保留 + P4 物理显示器 HMONITOR 绑定）及 `sr-itests` 16 文件编译对齐均已落地。
- 工程约束：去防御性编程、控制代码复杂度、最小化改动、不擅自提交/推送或运行真机录屏。

---

## 1. 遗留测试编译与告警收口

1. **`src-tauri/src/region_border.rs`**：在 `#[cfg(test)] mod b3_tests;` 上方增加 `#[path = "region_border/b3_tests.rs"]`，使 `src-tauri/tests/region_border_windows.rs` 经 `#[path = "../src/region_border.rs"]` 编译时能定位子模块。
2. **`src-tauri/tests/region_border_windows.rs`**：将第 607–608 行与第 634–635 行的旧 `VideoCfg { canvas_w, canvas_h }` 迁移为 009A `VideoCfg { resolution_cap: sr_pipeline::route::ResolutionCap::Original, expected_source: None }`。
3. **`tests/sr-itests/tests/soak_dual.rs`、`tests/sr-itests/tests/sync_dual.rs`**：移除迁移后不再使用的 `CANVAS` / `SYNC_CANVAS` 常量，消除 `dead_code` 警告。

---

## 2. 全仓自动化总验收门

1. `cargo test --workspace`：全仓默认可执行 L1 单元与集成测试 0 failed。
2. `cargo test --workspace --no-run`：退出码 0，全仓所有测试目标（含 `region_border_windows` 与 24 个 `sr-itests` 目标）编译链接通过。
3. `node tests/ui/region_controls.test.cjs`：A/B/C/D 全部通过。
4. `node tools/spikes/009a-startup-model/check.mjs`：RECEIVER-COPY + 10 条轨迹全 PASS。
5. `rustfmt --check`：本次改动 Rust 文件通过。

---

## 3. 真机 L2 验收清单（后续单独安全时段执行，未运行不标通过）

| 项 | 验收目标 | 执行方式 / 判定标准 |
|---|---|---|
| L2-1（007 边框与排除） | 边框可见、不抢前台、鼠标穿透、成品无框、异常退出无残留 | `cargo test -p screen-rec --test region_border_windows -- --ignored --nocapture`，全 PASS |
| L2-2（007 光标与画质） | 开启/关闭光标对照；6/12/20 Mbps 档位码率生效且不改选区尺寸 | 真机录制短片抽帧确认光标显隐与 `ffprobe` 码率/尺寸一致 |
| L2-3（009A 随源比例与档位） | 非 16:9 窗口/竖屏/奇数区域各档位按源比例输出，无黑边 | 真机录制 + `ffprobe` 宽高/SAR/DAR + 抽帧确认无 studio-black 黑边 |
| L2-4（009A 比例变化与 P2/P3） | 录制中改变窗口比例或缩小于冻结输出 → 仅停该路保留，其他路继续 | 多路录制中拖动窗口，确认目标路正常收尾保留有效文件且其他路继续 |
| L2-5（009A AC-6 区域像素） | 可区分内外图案、非零偏移、非屏幕比例选区 → 成品仅含选区 | `cargo test -p sr-itests --test region_video -- --ignored --nocapture` + 抽帧核对 |
| L2-6（009B 取消/清除/HMONITOR） | 覆盖层点击“取消”与 `Esc` 均可用；清除选区与重选取消保留旧区；多屏不串屏 | 真机界面按步验证，确认无误触拖拽、旧选区与音源完整保留 |

---

## 4. 本地提交策略（未另行明确授权前不执行）

待用户明确授权后，按 2 个清晰本地提交收口（均不 `git push`）：
1. **Commit 1（生产代码与测试）**：007 B3 + 009A + 009B + 全仓测试收口（`crates/`、`src-tauri/`、`ui/`、`tests/`）。
2. **Commit 2（规格、方案与过程证据）**：`docs/`、`specs/`、`tools/spikes/`。

---

## 5. 边界声明

- **In-Scope**：遗留测试编译与警告修复、全仓自动化总验收、真机 L2 清单沉淀、定稿方案落盘。
- **Out-of-Scope**：不执行 `git add`/`git commit`/`git push`、不构建安装包、不运行真机录屏、不推进 008-B、不修改既有产品行为。
