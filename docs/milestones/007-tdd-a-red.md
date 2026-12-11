# 007 TDD-A 红测试报告（区域画质/DTO 默认值/实际尺寸探测 argv；REQ-1/2/3/8 + §3.1）

- 日期: 2026-11-10
- 规格: specs/007-region-recording-controls.md（Status: Approved；@plan-reviewer 同会话复审 APPROVED + 用户 question「批准完整方案」）。本红覆盖 §7 任务 2 的 Red 侧：REQ-1/2/3/8 与 §3.1「区域实际尺寸/指定编码器启动探测接收真实 width/height、quality、30/60 fps」。
- 角色: Test Writer（TDD-A RED ONLY）。**只写测试**：生产实现零改动；无依赖/Cargo feature 变更；无 git 提交。
- 过程门: watchdog 判定 **GO**（Red 批准），要求本报告持久化红命令与完整失败输出、基线核对限定原始 13 个生产文件+图标哈希。
- 基线: `C:\Users\elvis\AppData\Local\Temp\opencode\screenrec-007-baseline-20261110-000951`（17 文件+hashes.csv）。到场基线编译干净：`cargo check -p sr-pipeline --tests` / `cargo check -p screen-rec --lib`（既有 1 个无关 warning）/ `cargo check -p sr-itests --tests` 全部 Finished。
- 完整原始日志（本报告引用的证据源）: `C:\Users\elvis\AppData\Local\Temp\opencode\screenrec-007-red\red{1..5}-*.log`、`baseline-verification.log`。

## 1. 交付物（全部为测试/测试性适配；生产函数体零改动）

| 文件 | 性质 | 内容 |
|---|---|---|
| `crates/sr-pipeline/tests/region_quality.rs` | **新增**（L1 ×3） | `unit_region_quality_preserves_geometry_and_fps`（REQ-2，§5 点名）、`unit_non_region_quality_pinned_hd_at_core`（REQ-1/8 核心层钉 Hd）、`unit_video_cfg_has_quality_field_default_hd`（契约钉子） |
| `crates/sr-pipeline/tests/ffmpeg_args_snapshot.rs` | 修改（L1 新增 ×1 + 适配） | 新增 `unit_region_quality_bitrate_matrix`（REQ-1，§5 点名）；既有 3 个 `VideoPipeSpec` 字面量补 `quality: VideoQuality::Hd`（**断言/用例名零改动**，旧 12M 行为由其继续钉住）；模块契约注释同步 |
| `crates/sr-pipeline/src/sidecar.rs` | **追加** `#[cfg(test)] mod region_quality_tests`（×3） | `unit_region_probe_uses_actual_config`（§3.1，§5 点名）、`unit_video_encoder_args_bitrate_ladder`、`unit_sidecar_encoder_options_shared_between_probe_and_pipeline`。追加唯一：基线 22014 B 是当前文件的字节前缀（+6467 B）；用户未提交的 `background_command` 改动逐字保留 |
| `src-tauri/src/commands.rs` | 修改（cfg(test) 内新增 ×2 + 适配） | 新增 `unit_region_controls_dto_defaults`（REQ-3/8，§5 点名）、`unit_non_region_controls_unchanged`（REQ-8，§5 点名）+ JSON 夹具 `region_route_json`；既有 2 个 `RouteConfigIn` 测试字面量各补 1 行 `region_options: None`（纯插入，git diff 0 删除行；全部 hunk 位于 `mod tests` 内） |
| `tests/sr-itests/tests/*.rs`（16 文件） | 适配 | 37 个既有 `VideoCfg` 测试字面量各补 1 行 `quality: VideoQuality::Hd`（Hd=当前 12M 行为，含 region_video 的区域用例）；`use sr_pipeline::route::{...}` 导入补 `VideoQuality`。**无断言改动、无 `#[ignore]`、无测试名/注释改动**；删除行仅为 6 种导入行换行（rustfmt 收敛） |
| `docs/milestones/007-tdd-a-red.md` | 新增 | 本报告 |

未改动：生产 src 函数体（sr-core/sr-merge/sr-pipeline 生产代码、src-tauri 生产代码）、`Cargo.toml`/`Cargo.lock`、Settings、manifest、图标/后台无窗口修复（见 §6 基线核对）。

## 2. REQ → 测试 → 文件映射

| REQ | 测试名 | 层 | 断言要点 |
|---|---|---|---|
| REQ-1（§5 点名） | `ffmpeg_args_snapshot::unit_region_quality_bitrate_matrix` | L1 | `VideoQuality::default()==Hd`；3 档×4 编码器（nvenc/qsv/amf/mf）×30/60fps：`-b:v` **恰好一次**（6M/12M/20M）；`-s`/`-framerate`/`-g=2×fps`/音轨段（f32le/-ar/ac 2/aac 192k）不随档位变化；编码器段相邻序列 `-c:v e -b:v X -g N`（旧 Hd argv 形状不变）；档位间 argv 逐项比较**仅 -b:v 值一处不同**；禁 `-crf/-cq/-global_quality/-qp/-vf/-filter:v/-scale` |
| REQ-2（§5 点名） | `region_quality::unit_region_quality_preserves_geometry_and_fps` | L1 | 冻结物理尺寸 1002×502：三档下 `-s`/`-pix_fmt nv12` 恒定、无缩放/滤镜；30↔60fps 仅 `-framerate`/`-g` 两处值不同；音频输入段不变 |
| REQ-1/8（核心层钉 Hd） | `region_quality::unit_non_region_quality_pinned_hd_at_core` | L1 | `effective_video_quality`：Region 透传 Standard/High/Hd；Window/Monitor 即使请求 Standard/High 也返回 Hd（绕过 Tauri 的调用不得改变 12M 现状） |
| 契约钉子 | `region_quality::unit_video_cfg_has_quality_field_default_hd` | L1 | `VideoCfg.quality` 字段存在且 `default()`=Hd |
| §3.1 实际尺寸探测（§5 点名） | `sidecar::region_quality_tests::unit_region_probe_uses_actual_config` | L1（模块内，生产 helper 保持私有） | `region_probe_encode_args`：lavfi 源含真实 `s=1002x502` 与 `r={fps}`（30/60，**不再固定 30fps**）；档位 → 唯一 `-b:v`；`video_encoder_args` 序列逐字出现在探测 argv；无 CRF/CQ/缩放 |
| §3.1 共用构建 | `...::unit_video_encoder_args_bitrate_ladder`；`...::unit_sidecar_encoder_options_shared_between_probe_and_pipeline` | L1 | `video_encoder_args(e,q,fps)` 恰为 `["-c:v",e,"-b:v",<6M/12M/20M>,"-g",2*fps]`；同一序列在 `build_encode_args` 产物中逐字出现（探测与生产同源的直接证据） |
| REQ-3/8（§5 点名） | `commands::tests::unit_region_controls_dto_defaults` | L1（DTO 层） | 外层缺失/`null` → `None`；`{}` → Hd/false；内层 `quality`/`show_border` 缺省 Hd/false；显式 `high`+`show_border:true` 保留；内层 `null`/未知枚举 `ultra`/`"false"` 字符串/`1` 整型 → **反序列化拒绝**（不静默回落）；`quality → VideoCfg.quality` 映射；显式 `cursor:false` 不被覆盖（唯一 cursor 开关语义不变） |
| REQ-8（§5 点名） | `commands::tests::unit_non_region_controls_unchanged` | L1（planner 层） | Window/Monitor 携带非 null `region_options` → `E_INVALID_CONFIG`（启动前拒绝）；无选项显示器 → quality=Hd、canvas/fps/cursor 不变；区域 rect/display_device 原样透传（几何不变）；fps 不受选项影响 |

既有测试适配（非断言改动）：`ffmpeg_args_snapshot` 既有 2 用例（quality=Hd 保持旧 argv 断言全绿路径）、itests 37 处字面量（Hd=现状 12M，L2 既有断言不受影响）。

## 3. API 契约清单（测试即契约；供绿阶段实现）

### 3.1 `crates/sr-pipeline/src/route.rs`（核心层，无 serde）

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]            // 无 serde 派生（§3.1）
pub enum VideoQuality { Standard, Hd, High }            // impl Default → Hd

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VideoCfg {
    pub canvas_w: u32, pub canvas_h: u32, pub fps: u32, pub cursor: bool,
    pub quality: VideoQuality,                          // 新增字段（非 Option）
}

/// 每路生效画质：区域路用请求档位；窗口/显示器钉 Hd（12M 现状；绕过 Tauri 的调用
/// 不得改变本次范围）。start_route_impl 落 VideoPipeSpec.quality 时必须经此函数。
pub fn effective_video_quality(target: &RouteTarget, requested: VideoQuality) -> VideoQuality;
```

### 3.2 `crates/sr-pipeline/src/sidecar.rs`（编码 argv 唯一构建点）

```rust
#[derive(Debug, Clone)]
pub struct VideoPipeSpec {
    pub width: u32, pub height: u32, pub fps: u32,
    pub quality: crate::route::VideoQuality,            // 新增字段（非 Option）
    pub pipe_path: String,
}

/// 私有（同模块 cfg(test) 覆盖）：唯一编码器选项构建点；build_encode_args 与
/// 区域实际尺寸探测共用。返回恰好 ["-c:v", encoder, "-b:v", <6M|12M|20M>, "-g",
/// (2*fps).to_string()]——由枚举生成唯一 -b:v 值。
fn video_encoder_args(encoder: &str, quality: crate::route::VideoQuality, fps: u32)
    -> Vec<String>;

/// 私有：区域实际尺寸探测 argv（lavfi 合成源 → 实际尺寸/帧率/档率编码 → null）。
/// 源串含 s={width}x{height} 与 r={fps}（不再固定 r=30/忽略质量）；编码器段复用
/// video_encoder_args。
fn region_probe_encode_args(encoder: &str, width: u32, height: u32,
                            quality: crate::route::VideoQuality, fps: u32) -> Vec<String>;

/// 签名扩展（测试不直接运行探测；由 Green 接线）：真实启动拒绝所选组合时
/// 明确失败（false），不静默降码率/换编码器/改尺寸。
pub fn probe_encoder_size(name: &str, width: u32, height: u32,
                          quality: crate::route::VideoQuality, fps: u32) -> bool;
```

### 3.3 `src-tauri/src/commands.rs`（typed DTO 边界不变，不转 raw JSON）

```rust
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct RouteConfigIn {
    /* 既有字段不变 */
    #[serde(default)]
    pub region_options: Option<RegionOptionsIn>,        // 缺失/null → None
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct RegionOptionsIn {
    #[serde(default)] pub quality: RegionQualityIn,     // 缺省 Hd；null/未知/错类型 → 拒绝
    #[serde(default)] pub show_border: bool,            // 缺省 false；显式 false 保留
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum RegionQualityIn { #[default] Hd, Standard, High }   // "hd"|"standard"|"high"
```

planner（`to_multi_route`）：Region → `video.quality` 从 options 映射（None→Hd）；Window/Monitor → 恒 Hd 且携带非 null `region_options` → `invalid("E_INVALID_CONFIG", ...)`。

**绿阶段需同步的生产调用点**（测试已全部适配，无需再动测试）：`route.rs` `start_route_impl` 内 `VideoPipeSpec` 字面量（~L1960）与 `probe_encoder_size` 调用（~L1829）、`commands.rs` `to_multi_route` 内 `VideoCfg` 字面量（~L1446）。

## 4. Red 证据（命令 + 完整失败输出）

红 = **编译失败，且失败全部归因于尚不存在的 quality/region_options/probe 功能**（E0432/E0433/E0425/E0422/E0560/E0609 六类，逐一核对无 typo/夹具/环境错误；见 §5 归因审计）。完整原始日志见 `%TEMP%\opencode\screenrec-007-red\red{1..5}-*.log`。

### 4.1 `cargo test -p sr-pipeline --test ffmpeg_args_snapshot`（red1，5 errors）

```text
    Compiling sr-pipeline v0.1.0 (C:\Users\elvis\Documents\From MSI\git_repository\Screen_rec\crates\sr-pipeline)
error[E0432]: unresolved import `sr_pipeline::route::VideoQuality`
  --> crates\sr-pipeline\tests\ffmpeg_args_snapshot.rs:31:5
   |
31 | use sr_pipeline::route::VideoQuality;
   |     ^^^^^^^^^^^^^^^^^^^^------------
   |                         |
   |                         no `VideoQuality` in `route`

error[E0560]: struct `VideoPipeSpec` has no field named `quality`
  --> crates\sr-pipeline\tests\ffmpeg_args_snapshot.rs:61:13
   |
61 |             quality: VideoQuality::Hd,
   |             ^^^^^^^ `VideoPipeSpec` does not have this field
   |
   = note: all struct fields are already assigned

error[E0560]: struct `VideoPipeSpec` has no field named `quality`
  --> crates\sr-pipeline\tests\ffmpeg_args_snapshot.rs:161:13
    |
161 |             quality: VideoQuality::Hd,
    |             ^^^^^^^ `VideoPipeSpec` does not have this field
    |
    = note: all struct fields are already assigned

error[E0560]: struct `VideoPipeSpec` has no field named `quality`
  --> crates\sr-pipeline\tests\ffmpeg_args_snapshot.rs:225:17
    |
225 |                 quality: VideoQuality::Hd,
    |             ^^^^^^^ `VideoPipeSpec` does not have this field
    |
    = note: all struct fields are already assigned

error[E0560]: struct `VideoPipeSpec` has no field named `quality`
  --> crates\sr-pipeline\tests\ffmpeg_args_snapshot.rs:286:17
    |
286 |                 quality,
    |             ^^^^^^^ `VideoPipeSpec` does not have this field
    |
    = note: all struct fields are already assigned

Some errors have detailed explanations: E0432, E0560.
For more information about an error, run with `rustc --explain E0432`.
error: could not compile `sr-pipeline` (test "ffmpeg_args_snapshot") due to 5 previous errors
```

（注：61/161/225 为既有用例字面量适配行，286 为新矩阵用例；全部指向缺失的 `quality` 功能。）

### 4.2 `cargo test -p sr-pipeline --test region_quality`（red2，4 errors）

```text
    Compiling sr-pipeline v0.1.0 (C:\Users\elvis\Documents\From MSI\git_repository\Screen_rec\crates\sr-pipeline)
error[E0432]: unresolved imports `sr_pipeline::route::effective_video_quality`, `sr_pipeline::route::VideoQuality`
  --> crates\sr-pipeline\tests\region_quality.rs:22:5
   |
22 |     effective_video_quality, RegionRect, RouteTarget, VideoCfg, VideoQuality,
   |     ^^^^^^^^^^^^^^^^^^^^^^^                                     ^^^^^^^^^^^^ no `VideoQuality` in `route`
   |     |
   |     no `effective_video_quality` in `route`

error[E0560]: struct `VideoPipeSpec` has no field named `quality`
  --> crates\sr-pipeline\tests\region_quality.rs:49:17
   |
49 |                 quality,
   |                 ^^^^^^^ `VideoPipeSpec` does not have this field
   |
   = note: all struct fields are already assigned

error[E0560]: struct `VideoCfg` has no field named `quality`
  --> crates\sr-pipeline\tests\region_quality.rs:176:9
    |
176 |         quality: VideoQuality::default(),
    |         ^^^^^^^ `VideoCfg` does not have this field
    |
   = note: all struct fields are already assigned

error[E0609]: no field `quality` on type `VideoCfg`
  --> crates\sr-pipeline\tests\region_quality.rs:178:20
    |
178 |         assert_eq!(cfg.quality, VideoQuality::Hd);
    |                    ^^^^^^^ unknown field
    |
    = note: available fields are: `canvas_w`, `canvas_h`, `fps`, `cursor`

Some errors have detailed explanations: E0432, E0560, E0609.
For more information about an error, run with `rustc --explain E0432`.
error: could not compile `sr-pipeline` (test "region_quality") due to 4 previous errors
```

### 4.3 `cargo test -p sr-pipeline --lib region_quality_tests`（red3，8 errors）

```text
    Compiling sr-pipeline v0.1.0 (C:\Users\elvis\Documents\From MSI\git_repository\Screen_rec\crates\sr-pipeline)
error[E0432]: unresolved import `crate::route::VideoQuality`
    --> crates\sr-pipeline\src\sidecar.rs:584:9
     |
584 |     use crate::route::VideoQuality;
     |         ^^^^^^^^^^^^^^------------
     |                       |
     |                       no `VideoQuality` in `route`

error[E0425]: cannot find function `video_encoder_args` in this scope
    --> crates\sr-pipeline\src\sidecar.rs:598:13
     |
...
598 |               video_encoder_args("h264_qsv", VideoQuality::Standard, 30),
     |               ^^^^^^^^^^^^^^^^^^
     |
help: a function with a similar name exists: `build_encode_args`

error[E0425]: cannot find function `video_encoder_args` in this scope   (603, 608 同上形态)
error[E0425]: cannot find function `region_probe_encode_args` in this scope
    --> crates\sr-pipeline\src\sidecar.rs:625:28
     |
625 |                 let args = region_probe_encode_args("h264_qsv", 1002, 502, quality, fps);
     |                            ^^^^^^^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `video_encoder_args` in this scope   (655, 689 同上形态)
error[E0560]: struct `sidecar::VideoPipeSpec` has no field named `quality`
    --> crates\sr-pipeline\src\sidecar.rs:696:21
     |
696 |                     quality,
     |                     ^^^^^^^ `sidecar::VideoPipeSpec` does not have this field
     |
     = note: all struct fields are already assigned

Some errors have detailed explanations: E0425, E0432, E0560.
error: could not compile `sr-pipeline` (lib test) due to 8 previous errors
```

（省略号为日志中重复 help 块的裁剪；完整逐字输出见 `red3-sidecar-lib.log`。）

### 4.4 `cargo test -p screen-rec --lib commands::tests`（red4，24 errors，六类全部受控）

```text
    Compiling screen-rec v0.1.0 (C:\Users\elvis\Documents\From MSI\git_repository\Screen_rec\src-tauri)
error[E0433]: cannot find `VideoQuality` in `route`            (3039 / 3105 / 3169：planned 断言)
error[E0422]: cannot find struct ... type `RegionOptionsIn` in this scope (3059/3073/3084/3097)
error[E0560]: struct `commands::RouteConfigIn` has no field named `region_options` (2118/2318)
error[E0433]: cannot find type `RegionQualityIn` in this scope (3027/3028/3060/3074/3085/3098)
error[E0609]: no field `region_options` on type `commands::RouteConfigIn`
        = note: available fields are: `target`, `video`, `audio`, `output_dir`
error[E0609]: no field `quality` on type `VideoCfg`
        = note: available fields are: `canvas_w`, `canvas_h`, `fps`, `cursor`

Some errors have detailed explanations: E0422, E0433, E0560, E0609.
error: could not compile `screen-rec` (lib test) due to 24 previous errors
```

完整逐字输出（含每条错误代码帧）见 `red4-screenrec-commands.log`。

### 4.5 `cargo check -p sr-itests --tests`（red5，53 errors = 16×E0432 + 37×E0560）

```text
    Checking sr-itests v0.1.0 (C:\Users\elvis\Documents\From MSI\git_repository\Screen_rec\tests\sr-itests)
error[E0432]: unresolved import `sr_pipeline::route::VideoQuality`
  --> tests\sr-itests\tests\multi_route_audio_dual.rs:18:85
18 |     start_routes_with_encoder, MultiRouteConfig, RouteError, RouteTarget, VideoCfg, VideoQuality,
   |                                                                                     ^^^^^^^^^^^^ no `VideoQuality` in `route`
...（同型 ×16：16 个测试文件的 route 导入）
error[E0560]: struct `VideoCfg` has no field named `quality`
  --> tests\sr-itests\tests\<16 文件中的 37 处适配字面量>
   |
   = note: all struct fields are already assigned
...（同型 ×37）
error: could not compile `sr-itests` (test "...") due to N previous errors   （16 个测试目标逐一失败）
```

错误类别聚合计数（与 16 文件/37 字面量逐一对应，无多余错误）：

| 错误类 | 次数 | 归因 |
|---|---|---|
| E0432 `unresolved import sr_pipeline::route::VideoQuality` | 16 | 缺失 `VideoQuality`（每文件导入 1 次） |
| E0560 `VideoCfg has no field named quality` | 37 | 缺失 `VideoCfg.quality`（每适配字面量 1 次） |

完整逐字输出见 `red5-sr-itests-check.log`。

## 5. 归因审计（watchdog 条款：失败必须可归因于缺失功能）

五个红目标的所有编译错误**仅**属以下六类，全部指向缺失的 quality/region_options/probe 功能：

| 错误类 | 出现于 | 缺失功能 |
|---|---|---|
| E0432/E0433 `route::VideoQuality` 不存在 | red1/2/3/4/5 | `sr_pipeline::route::VideoQuality` 枚举 |
| E0432 `route::effective_video_quality` 不存在 | red2 | 核心层生效画质函数 |
| E0425 `video_encoder_args`/`region_probe_encode_args` 不存在（仅 sidecar cfg(test) 模块） | red3 | §3.1 共用构建/探测 argv helper |
| E0422/E0433 `RegionOptionsIn`/`RegionQualityIn` 不存在（仅 commands cfg(test)） | red4 | 命令层区域 DTO |
| E0560 `VideoPipeSpec`/`VideoCfg`/`RouteConfigIn` 无 `quality`/`region_options` 字段 | red1/2/3/4/5 | 新增结构体字段 |
| E0609 读侧无同名字段 | red2/4 | 同上 |

核对证据：red1–red4 逐条错误行均为新测试/适配行（行号全部位于新增测试或适配字面量内）；到场基线三包 `cargo check --tests` 均 Finished（§0 基线），故不存在环境性失败；无任何 fixture 运行时错误（纯编译期 Red，无需运行探测/录制）。测试中新用语法（slice==array 比较、raw-string JSON 夹具等）已用独立 rustc 最小程序验证编译与语义，未混入红输出。

## 6. 基线核对（原始 13 个生产文件 + 图标哈希；演化型 spec/review 文档不要求不可变）

方法：对基线 `hashes.csv` 中 13 个生产文件行（含未跟踪 `sr-core/src/process.rs` 与 `icon.ico`）逐一计算当前 SHA256 比对；`sidecar.rs` 为本任务唯一触碰的生产文件，按「基线字节 = 当前文件字节前缀」验证追加唯一性。`specs/007-*.md`、`docs/prd/007-*.md`、`docs/reviews/007-*.md` 为演化文档，不纳入不可变断言。完整日志：`baseline-verification.log`。

```text
MATCH    crates/sr-core/src/lib.rs
MATCH    crates/sr-core/src/process.rs
MATCH    crates/sr-core/src/tools.rs
MATCH    crates/sr-merge/src/merge.rs
MATCH    crates/sr-pipeline/src/finalize.rs
MATCH    crates/sr-pipeline/src/probe.rs
MATCH    crates/sr-pipeline/src/recovery.rs
APPEND-ONLY  crates/sr-pipeline/src/sidecar.rs  (baseline 22014 B is byte-prefix of current 28481 B; +6467 B appended cfg(test) module)
MATCH    src-tauri/build.rs
MATCH    src-tauri/Cargo.toml
MATCH    src-tauri/icons/icon.ico
MATCH    src-tauri/src/lib.rs
MATCH    src-tauri/tauri.conf.json
--- icon hash: 7A7530EC6F04B1DC07E049257053352771F3F18CC9C96765328F4ED2D83D208D
--- mismatches: 0
BASELINE VERIFICATION PASSED
```

结论：用户已有图标/后台无窗口（`background_command`）等未提交改动完整保留。

## 7. 最小改动审计（watchdog 条款：TEST 字面量仅补最小新字段）

- itests 16 文件：53 插入 = 37 × `quality: VideoQuality::Hd,`（字面量首字段，各 1 行）+ 16 处导入行；**删除行仅 6 种导入行原行**（rustfmt 换行收敛），无测试体删除。
- `commands.rs`：git diff **0 删除行**（既有 2 个字面量各 +1 行 `region_options: None`；新增 2 用例 + 夹具为纯插入，hunk 位于 `@@ -2115/+1`、`@@ -2314/+1`、`@@ -2996/+209`，全部 `mod tests` 内）。
- `sidecar.rs`：仅文件尾追加 cfg(test) 模块（字节前缀验证，见 §6）。
- 全部差异 grep 无 `#[ignore]` 新增、无断言文本改动、无测试名/注释改动；未跑 `cargo fmt --all`（仅对触碰文件 scoped rustfmt，`--check` 证明生产代码原本 fmt-clean）。

## 8. 未测/移交项（非缺陷，按范围归属）

- REQ-8 `review_existing_changes_preserved`：§5 定义为实施前完整差异+图标哈希的人工复核，非自动化测试；§6 已给出本次证据，汇合阶段终核（spec §7.5）。
- §3.1「探测拒绝明确失败」（`probe_encoder_size` false 路径）与「基础 Auto 能力缓存不得谎称各档位已验证」：运行时进程/缓存行为，argv 契约已钉，执行归桌面执行者/TDD-B。
- REQ-3 光标像素用例（`it_region_cursor_pixels_on_off`、WGC cursor 映射）与边框生命周期/事务/revision 用例：TDD-B 范围（编排指令明确暂不编写）。
- Settings/manifest：规格要求不迁移——无测试可编码的变更面；manifest v1 形状由既有 `route.rs` tests（`{"version":1}` 夹具）与 `recovery.rs` v1 恢复矩阵继续钉住。
- 到场既有 1 个 `screen-rec` lib warning（与本任务无关，未触碰）。

## 9. 验证预算（spec §5）

本报告 = 测试作者 Red + REQ 映射（完成）。后续：编码执行者负责质量/契约 focused tests（Green）；`cargo fmt --all --check` / `cargo test --workspace` 仅在汇合后统一执行一次；L2 显式执行与 @acceptor 验收按 spec §5/§7。
