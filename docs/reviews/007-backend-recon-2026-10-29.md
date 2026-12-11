# 007 后端收窄核查与验证边界

Date: 2026-10-29
Type: 只读源码核查记录；不是规格批准、实现报告或功能验收。
Owner: 主编排会话（子会话传输失败后的替代证据路径）。

## 1. 当前源码观察

### 光标开关

- `ui/app.js:786-796` 区域 DTO 已把唯一 `state.cfg.cursor` 写入 `video.cursor`；窗口/显示器相同（`:768-773`）。
- `src-tauri/src/commands.rs:95-107` 的 `VideoCfgIn.cursor` 缺省为 true；`:1444-1453` 原样映射到管线路由。
- `crates/sr-pipeline/src/route.rs:2030-2062` 三类目标分别透传 `video.cursor`；区域调用 `start_region_stream`。
- `crates/sr-capture/src/wgc.rs:289-339` 区域是显示器 WGC + crop，`cursor_setting` 明确映射 WithCursor / WithoutCursor。`:314` 的 `DrawBorderSettings::Default` 是捕获框设置，不是自定义精确选区边框。
- 结论：已有端到端参数链，不应再增加第二个光标开关。此结论是源码观察，不等于真实成品的像素对照通过。

### 编码与恢复

- `crates/sr-pipeline/src/sidecar.rs:18-23` 的 `VideoPipeSpec` 没有画质字段；`:79-88` 所有路由固定 `-b:v 12M`，保留 GOP 与段首关键帧。
- `sidecar.rs:164-165` 编码器链为 h264_nvenc → h264_qsv → h264_amf → h264_mf；`:208-240` 区域实际尺寸探测尚未携带画质参数。
- `crates/sr-pipeline/src/route.rs:1956-1980` 区域编码宽高取 crop 原始尺寸，不应改变；在这里冻结每路编码质量是可行的改动落点。
- `crates/sr-pipeline/src/recovery.rs:57-76` 的 v1 manifest 不存 VideoCfg/码率；`route.rs:1887-1916` 写清单也不存。恢复面对的是已编码分段，不能为显示档位而强行升级清单。
- 待审建议（未批准）：区域 standard=6 Mbps / hd=12 Mbps / high=20 Mbps，默认 hd 以保持旧 12M；仅使用现有通用 `-b:v`，不添加特定编码器 CRF/CQ 参数，不许将档位描述为输出分辨率或无损保证。窗口/显示器仍为 12M。必须追踪全部参数构建调用者与显式编码器/实际尺寸探测，测试不支持档位时的明确失败，不能静默换画质。

### 边框生命周期与排除

- `src-tauri/src/region.rs:408-472` 确认选区时 hide → 等合成 → 交付目标 → close；并非录制中持久窗口。
- `region.rs:617-641` 框选窗口为透明置顶 WebView，主动 `set_focus`；不能直接当作无焦点/穿透边框复用。
- `src-tauri/Cargo.toml:26-30` 已有 windows 0.62 的 Win32_Foundation / Graphics_Dwm / UI_WindowsAndMessaging 功能；无需先添加包。
- 本次仓库搜索 `SetWindowDisplayAffinity|WDA_EXCLUDE|WS_EX_NOACTIVATE|WS_EX_TRANSPARENT|ignore_cursor_events` 未发现现有产品实现；没有可复用的排除能力证明。
- 推断候选：独立的原生无激活/鼠标穿透提示窗口，先在隐藏状态设置 WDA_EXCLUDEFROMCAPTURE、验证能力，再展示；路由句柄拥有其生命周期。不能只把边框画在选区外，因为重叠区域或整屏路仍会录到它；不能把 API 返回成功当作成品无污染证据。
- 尚未验证：Windows 版本/合成模式兼容性、现有 windows 功能集是否足够编译全部调用、实际 WGC 是否排除且不留下黑框/空洞、不同显示器 DPI、点击穿透与焦点、多路异常清理。需要官方 API 契约复核与真机验证后才可承诺。
- 待审失败策略：勾选边框且不能安全准备时拒绝本批启动并回滚，提示关闭边框重试；不显示未排除窗口，不静默降级。录制中窗口失效先隐藏/撤除，具体停路与通知契约必须由技术规格确定。此为技术建议，不是用户已批准的新失败行为。

## 2. 现存测试证据与缺口

- `crates/sr-pipeline/tests/ffmpeg_args_snapshot.rs:47-167` 的 `unit_ffmpeg_args_snapshot` 检查编码 argv；同文件还有 `unit_ffmpeg_args_audio_rate_parameterized`。
- **本次实际命令**：`cargo test -p sr-pipeline --test ffmpeg_args_snapshot` → **2 passed, 0 failed, 0 ignored**。仅是现状基线，不证明新画质档位已实现。
- `tests/sr-itests/tests/route.rs:944-989` 的 `it_cursor_toggle_degrades` 是 ignored 的交互式窗口录制检查：对开/关分别断言编码、时长、非黑与运动，未断言指针像素存在/缺失，不能代替区域光标对照。
- `tests/sr-itests/tests/region_video.rs:747-760,925,1050,1123` 已有区域尺寸/音频、丢屏独立性、恢复及并发窗口测试；`:583` 当前区域 helper 固定 cursor=false。这里只核查源码，没有执行这些 L2 用例。
- 建议新增命名测试（均尚未编写/运行）：`unit_region_quality_bitrate_matrix`（三档×编码器链×30/60，不改尺寸/音频/GOP）、`unit_region_controls_dto_defaults`（旧 DTO 默认 hd/边框关，cursor true/false 原样保留）、`it_region_cursor_pixels_on_off`（静态图案/受控指针位置，解码多帧比较）、`it_region_border_excluded_and_nonactivating`（独立确认桌面可见、成品无框且无空洞、前台不变/鼠标穿透）、`unit_region_border_lifecycle_rollback`（批量失败/停止/取消/目标丢失只撤对应路且无泄漏）。

## 3. 门禁与现场

- 后端源码证据路径已可运行；不声称子会话状态服务已恢复。
- 需求：`docs/prd/007-region-recording-controls.md`。技术规格尚未起草；需 watchdog 复查此证据，再按 `specs/README.md` 审核规格并请求用户批准。
- 本次仅新增本核查记录、修正文档日期，未修改生产代码。原有图标和后台无窗口进程改动保留。未跑全套、不构建安装、不关闭任何正在录制的应用。
