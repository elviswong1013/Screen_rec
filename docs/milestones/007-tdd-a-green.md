# 007 TDD-A 绿实现报告（区域画质/DTO 默认值/实际尺寸探测 argv；REQ-1/2/3/8 + §3.1）

- 日期: 2026-11-10
- 上游: `docs/milestones/007-tdd-a-red.md`（冻结红契约 + §3 exactAPI + §4 红命令）；规格 `specs/007-region-recording-controls.md`（Approved）；watchdog Red→Green GO。
- 角色: 代码执行员（TDD-A GREEN ONLY）。**最小生产实现**使冻结红全绿；测试/字面量/断言零改动；无依赖/Cargo/Settings/manifest/提交变更。
- 完整验证日志: `C:\Users\elvis\AppData\Local\Temp\opencode\screenrec-007-green-verification-20261110.log`（5 条命令全部 `[EXIT]=0`）。

## 1. 变更文件与函数（生产节内；唯一写范围）

| 文件 | 变更 |
|---|---|
| `crates/sr-pipeline/src/route.rs` | 新增 `VideoQuality`（`Standard/Hd/High`，`#[default] Hd`，无 serde）、`effective_video_quality(&RouteTarget, requested)`（Region 透传，Window/Monitor 钉 Hd）；`VideoCfg` 新增 `quality: VideoQuality`；`start_route_impl` 计算 `effective_quality` 并落 `VideoPipeSpec.quality`，区域实际尺寸探测调用扩为 `(encoder, w, h, effective_quality, video.fps)` |
| `crates/sr-pipeline/src/sidecar.rs` | `VideoPipeSpec` 新增 `quality: crate::route::VideoQuality`；新增私有 `video_encoder_args(encoder, quality, fps)`（恰好 `["-c:v", e, "-b:v", 6M/12M/20M, "-g", 2*fps]`）；`build_encode_args` 编码器段改经该构建点（旧 argv 形状/顺序不变）；新增私有 `region_probe_encode_args(e, w, h, quality, fps)`（lavfi 源真实 `s=`/`r={fps}`，编码器段复用同点）；`probe_encoder_size` 签名扩为 `(name, w, h, quality, fps) -> bool`，argv 由 `region_probe_encode_args` 构造；模块基准命令文档行 `-b:v 12M` → `-b:v {6M|12M|20M}`。既有 encoder 链/GOP/音轨/几何/缩放/回退、`background_command` 用法、追加的 `cfg(test) mod region_quality_tests` **逐字未动** |
| `src-tauri/src/commands.rs` | 新增 `RegionQualityIn`（snake_case，`#[default] Hd`）、`RegionOptionsIn { quality: 缺省 Hd, show_border: 缺省 false }`（均非 Option；内层 null/未知/错类型由反序列化拒绝）；`RouteConfigIn` 新增 `#[serde(default)] region_options: Option<RegionOptionsIn>`（缺失/null→None）；`to_multi_route`：窗口/显示器携带非 null 选项 → `E_INVALID_CONFIG`（启动前拒绝）；区域 quality 从 options 映射（None→Hd）、非区域恒 Hd；`cursor` 仍是唯一光标开关（不受选项影响）。`show_border` 仅解析（B 阶段接线，无误导性指示器实现） |

未触碰：所有测试/test 模块/字面量/夹具、`sr-core`/`sr-merge`/`finalize`/`recovery`/`probe`、Cargo/Settings/manifest/图标。冻结测试块逐字核验：`sidecar.rs` 追加块（marker→EOF）与红冻结副本 byte-identical（5567 字符）；`commands.rs` `mod tests` 块与红冻结副本 byte-identical。图标哈希复核 `7A7530EC6F04B1DC07E049257053352771F3F18CC9C96765328F4ED2D83D208D`（MATCH）。

## 2. REQ → 实现 → 绿测试映射

| REQ | 实现点 | 绿证据 |
|---|---|---|
| REQ-1（三档 6M/12M/20M，默认 hd） | `route::VideoQuality`/`sidecar::video_encoder_args`/`build_encode_args` 传递 | `ffmpeg_args_snapshot::unit_region_quality_bitrate_matrix` ✓ |
| REQ-2（几何/fps 独立） | 档位只进 `-b:v`；`-s`/`-framerate`/`-g`/音轨不变 | `region_quality::unit_region_quality_preserves_geometry_and_fps` ✓ |
| REQ-3（DTO 默认值/typed 拒绝） | `RegionQualityIn`/`RegionOptionsIn`/`RouteConfigIn.region_options` | `commands::tests::unit_region_controls_dto_defaults` ✓ |
| REQ-8（非区域不变/拒绝） | `to_multi_route` 拒绝 + 非区域恒 Hd；核心层 `effective_video_quality` 钉 Hd | `commands::tests::unit_non_region_controls_unchanged` ✓、`region_quality::unit_non_region_quality_pinned_hd_at_core` ✓ |
| §3.1（实际尺寸探测真实 w/h/quality/fps） | `region_probe_encode_args` + `probe_encoder_size` 扩签 + `route.rs` 接线 | `sidecar::region_quality_tests::unit_region_probe_uses_actual_config` ✓、`..._bitrate_ladder` ✓、`..._shared_between_probe_and_pipeline` ✓ |
| 契约钉子 | `VideoCfg.quality` + `Default=Hd` | `region_quality::unit_video_cfg_has_quality_field_default_hd` ✓ |

## 3. 绿证据（命令 + 实际通过数；全部 `[EXIT]=0`）

| 命令 | 结果 |
|---|---|
| `cargo test -p sr-pipeline --test ffmpeg_args_snapshot` | **3 passed; 0 failed**（含新 `unit_region_quality_bitrate_matrix`） |
| `cargo test -p sr-pipeline --test region_quality` | **3 passed; 0 failed** |
| `cargo test -p sr-pipeline --lib region_quality_tests` | **3 passed; 0 failed**（44 filtered） |
| `cargo test -p screen-rec --lib commands::tests` | **36 passed; 0 failed**（60 filtered；含 2 新用例 + 2 适配字面量既有用例） |
| `cargo check -p sr-itests --tests` | **Finished**（16 测试目标全部编译通过，37 处 `quality: Hd` 适配字面量生效） |

附加聚焦回归（改动文件所在 crate 的 lib 全量，非 workspace 套件）：`cargo test -p sr-pipeline --lib` = **47 passed; 0 failed**（44 既有 + 3 新）。scoped `rustfmt --edition 2021 --check` 三文件全 0 diff（cfg(test) 未动）。未跑 `cargo fmt --all` / workspace 套件（按编排留待汇合）。

## 4. 边界与移交（未实现，按范围归属）

- `show_border` 仅完成 typed 解析与默认值（false）；边框生命周期/事务/notice/revision 生产变更未做（TDD-B）。
- 光标像素用例（WGC cursor 映射）、`probe_encoder_size` false 路径的运行时行为、Auto 能力缓存口径：运行时/L2 与 TDD-B 范围（argv 契约已钉）。
- 到场既有 `screen-rec` lib warning（1 个，与本任务无关）未触碰。
- 未提交任何 git commit；无依赖/Cargo 变更。
