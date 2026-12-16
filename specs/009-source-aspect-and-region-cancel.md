# 009 - 随录制源比例输出与选区取消（SDD）

Status: Implemented（009A + 009B 均已落地并通过全仓 L1 与真机 Batch A 验收）
Version: 7（Implemented）
Created: 2026-11-20
Updated: 2026-12-16
Plan: `docs/plans/009a-source-aspect-output-plan.md`、`docs/plans/009b-region-cancel-and-p4-plan.md`
Tutorial: `docs/guide/index.html#t-region`
PRD: `docs/prd/009-source-aspect-and-region-cancel.md`（Approved v1，2026-11-20，AC-1..10；**字节冻结，本文不改**）
设计稿: `docs/design/009-source-aspect-and-region-cancel.md`（Version 2，2026-11-20；**字节冻结，本文不改**；可见 design 文档同步为独立用户门，**未授权**）
配套迁移提案: `docs/reviews/009-contract-migration-proposal-2026-11-20.md`（Draft / R9 候选，随本文同步修订）
修订说明: v1→v5 历史修订以仓库外备份根 MANIFEST 为准，本文不复述。v6（R9 候选）只做定向纠错（R8 正式发现 P0-1..P1-7）并收紧方法：每条规则恰一个规范性定义（一处 ST/API/ERR 行或契约条款），其余位置仅引用编号或不带新条件的测试期望。R7/R8/R9 修改前字节按授权固化于仓库外备份根（r7/r8/r9-prewrite + MANIFEST），非仓库内文件。

> **现状门（不可豁免）**：007 PAUSED（当前 87FA 为**未编译的 cfg(test) 门**，保持关闭；历史"42 errors"属旧 B94F 记录，不是当前已知编译失败）；008-A converter Green、最终验收 **BLOCKED**（`crates/sr-capture/src/canvas.rs` 及四个测试字节冻结；退役/归档为**独立未授权**用户门）；008-B 暂停（浏览器 chrome/工具栏剔除为可选项，本轮不前置）；区域黑色空白历史根因**未知**（独立调查继续，本文不作结论）。所有既有用户改动保留于 HEAD `5eb6338d385ab2c310f9b9d395e817351a1b1785` 之上的工作树。本轮仅修订本文与配套迁移提案两份既有文档；无任何实现、测试执行、录制、浏览器、依赖变更或提交动作。

## 0. 五项产品政策（已由用户设定；本文不再重开，仅落实）

| 政策 | 精确条款 | 本文落点 |
|---|---|---|
| P1 区域双下限 | 已确认物理选区**每轴** ≥64 **且** 量化输出**每轴** ≥64；重采样前**精确奇数裁剪**、无取偶吸附；65×65 选区 Original → 输出 64×64（65×65 像素全部参与重采样）；3000×64 在 ≤1280 档 → 输出 1280×26 → **拒绝该档**、保留选区、不自动改档；客户端 `MIN_CLIENT_PX=10` 仅为拖拽误触阈值，非权威最小值 | §3.1（GEO-04）、§2.6（REQ-6）、ERR-07/ERR-08、T-G04/T-J06 |
| P2 同比例低于冻结输出 | 已提交路源保持同比例但任一轴低于冻结输出 → `E_SOURCE_TOO_SMALL_FOR_FROZEN_OUTPUT` 仅停该路、正常收尾保留有效内容、其他路继续；不放大、不补黑边、不改文件尺寸；区域更严格守卫（绑定/拓扑/原点/crop）先于本通用守卫 | §2.5（REQ-5）、NAT-05、ST-10、ERR-11、T-S04 |
| P3 运行期同比例恢复幕次 | 合法同比例 resize（仍 ≥ 冻结输出）需修复时：**同一捕获会话**内独立 3s 幕次；每幕次最多 2 次 Recreate；同一正尺寸候选每幕次至多 1 次；固定 2 候选槽；A-B-A 在同一幕次内不重建第二个 A；第三次新候选需修复或幕次到期 → 仅撤销该路发布，`CAPTURE_RECOVERY_FAILED`，正常收尾保留有效内容；**仅当出现匹配当前候选且可读的成功**才结束幕次，其后的新修复需求开启新幕次（新 3s、新配额）；活动幕次内抖动/零尺寸/readback 失败不重置、不延期；本政策是**逻辑期限**，不构成原生 `Close`/驱动/任何底层调用的抢占保证 | §2.5（REQ-5）、NAT-06、PH-07、API-11、ERR-12、T-S05/T-L2-06 |
| P4 物理显示器证明 | 初始/启动的显示器与区域父显示器绑定证明 = 同一枚举条目 + HMONITOR 相等 + 唯一非空 GDI 名 + DEVMODE 物理原点/尺寸成功 + 可选稳定设备路径；初始缺路径仅在其余证明有效时允许；既有路径缺失/歧义/仅 rcMonitor → **fail closed**；禁止仅序数（`from_index`）定位、禁止 `GDI.find_first` 猜测；运行期查询错误/噪声本身**不是**失效；桌面矩形 − 显示器原点差与终点界用加宽有符号运算，其后才做无符号 crop 校验 | §2.3（REQ-3）、§3.10、BIND-03/BIND-04、ERR-05、T-G05/T-S02 |
| P5 五个 1080p 负载行 | 五个旧 REAL-1080p LOAD 行的画面形状/码率/音频/FPS/同步/时长/整文件解码要么按精确"原生源+档位"食谱保留、要么如实 **BLOCKED**；`soak_dual` 是真实 Monitor 0 ×2（App 音源），不得用 Window/1280 替代；更大的受控窗口原生输入预算**不因保留编码负载而隐式获批** | §2.10（REQ-10）、配套提案 §7.3 行 9/17/19/20/21、T-L2 系列 |

政策选择不构成 SDD 终批准、不构成 OPEN-5 终门、不构成 TDD/008-A 退役/依赖授权/运行授权。

## 1. 背景与勘察基础

### 1.1 目标与 PRD 引用

- 输出比例跟随录制源（窗口/显示器/已确认区域），不再强制 16:9 固定画布（PRD AC-1/2）；输出尺寸启动时冻结，源比例变化 → 停该路保留（AC-5）。
- 框选与确认后都可退出：取消按钮 + Esc；确认后开录前可清除；重选取消保留旧区域（AC-7/8）。
- 区域成品只含已确认范围；黑边按证据处理（AC-6）；量化容差为"短轴偏差严格 < 2 输出像素"，以**实际偶数长边**为投影锚（该锚定属 OPEN-5 用户终门，§6）。
- 用户已设定五项产品政策（§0）；AC-1..10 全部继续权威。

### 1.2 本文与既有批准边界

- PRD 批准仅开放 SDD/契约变更提案（PRD §7）。未获后续用户批准前，不修改 `specs/001`、`specs/002`、`specs/008`、任何冻结测试、任何生产代码。
- 契约迁移（001 REQ-13/D6/T3/§3.3、002 REQ-21/22/overlay 协议、008 PRD AC-1/8、现行 `docs/design/ui-spec.md`、specs/007 只读重叠、008-A 退役门、逐 fixture 具体化、`tools/ui/region-record.mjs` 与 `tools/e2e/region-e2e.ps1` 处置）详见配套提案（Draft / R9 候选）。
- 前端布局、文案与交互语义由设计稿（字节冻结）定义；本文只接管其 §7 列出的后端未知项；二者不冲突。

### 1.3 源码勘察事实（观察所得，2026-11-20/21 只读读取；均为源码面观察，未观察到编译）

证据性质分层：下表为**观察**（实际读取的文件与行）；由观察推出的判定为**推断**；§3 架构为**提案**。三者不混用。

| # | 观察 | 出处 |
|---|---|---|
| F1 | 窗口/显示器固定画布 fit（含 `max(2)` min2 例外、studio black compose）在 `CanvasConverter`；四个测试同文件冻结 | `crates/sr-capture/src/canvas.rs:57-123`（生产）、`:169-483`（测试后缀） |
| F2 | 区域路径 `Frame::buffer_crop` → 同尺寸 NV12；锁定库 `buffer_crop` 不检查终点越界，调用前 `validate_for_frame` | `crates/sr-capture/src/wgc.rs:151-181`、`crates/sr-capture/src/region.rs:47-67` |
| F3 | 区域失效首因闩锁（生产者先闩锁、worker 结束后重读） | `crates/sr-capture/src/region.rs:90-116`、`wgc.rs:151-163,200-209` |
| F4 | 锁定 windows-capture 2.0.1 在池尺寸与 `frame.ContentSize` 不一致时丢弃该帧并 `Recreate` 池后 `return Ok(())`；公共 `Frame::width/height` 取自纹理 desc，非原生 ContentSize | 锁定源 `graphics_capture_api.rs:179,226,241-261`、`frame.rs:102-120` |
| F6 | 进程级 MTA 保活（`CoIncrementMTAUsage` 永不递减）已有先例 | `crates/sr-capture/src/wgc.rs:342-382` |
| F7 | `Monitor::from_raw_hmonitor` 为锁定库公开构造器；`Monitor::from_index` 为现用序数路径 | 锁定源 `monitor.rs:415-427`（裸句柄构造器）与 `:140-146`（`from_index` 序数路径）；`crates/sr-capture/src/wgc.rs`（见 F31） |
| F8 | `Frame::new`、`Frame::buffer/buffer_crop/as_nopadding_buffer`、`d3d11::{create_d3d_device,create_direct3d_device,StagingTexture,SendDirectX}` 均为锁定库公开 API | 锁定源 `frame.rs:86,173,188,375`、`d3d11.rs:36-227` |
| F9 | 编码器实际尺寸探测：区域用真实裁剪尺寸（带 L2 注入）；窗口/显示器用 `video.canvas_w & !1` 再入 `VideoPipeSpec`（009 须消除二次取整） | `crates/sr-pipeline/src/route.rs:2143-2153` |
| F10 | 画质契约：窗口/显示器钉 Hd（12M），区域按请求档位 | `crates/sr-pipeline/src/route.rs:145-150` |
| F11 | 前端固定 16:9 画布档位与 `canvas_limits` 过滤；启动 DTO 直接携带客户端 `canvas_w/canvas_h` | `ui/app.js:363-369,781-818`；`src-tauri/src/commands.rs:1397-1405,1490-1493` |
| F12 | 区域覆盖层代次仲裁既有实现：`generation` 递增、`lifecycle` 串行锁、迟到确认失效、一次性交付；`REGION_MIN_SIZE = 64` | `src-tauri/src/region.rs:42-124` |
| F13 | 显示器枚举含 `x/y/width_px/height_px/gdi_device_name/device_path/container_id`（负原点支持） | `crates/sr-enum/src/monitors.rs:36-57` |
| F14 | 依赖锁定：windows-capture 2.0.1、windows 0.62.2、fast_image_resize 5.5.0 | `Cargo.lock` |
| F15/F17 | 管线启动包装链与命令注册面收敛于 `start_route_impl`/`start_routes_impl`；命令注册含 region 命令组 | `crates/sr-pipeline/src/route.rs`（全貌见 F25）；`src-tauri/src/lib.rs:417-449` |
| F19 | `ui/region.js`：`MIN_CLIENT_PX = 10`（手势阈值）；`finalRect()` record 模式走 `snapPhysicalRect` 偶数吸附 | `ui/region.js:29,126-128,190` |
| F20 | argv 滤镜禁用断言既有事实：`-vf`/`-filter:v`/`-scale`（另含 `-crf/-cq/-global_quality/-qp`）禁止出现 | `crates/sr-pipeline/tests/region_quality.rs:64-82`、`ffmpeg_args_snapshot.rs:363-375` |
| F21 | 锁定库 teardown 先例（捕获停止→消息循环→`stop_capture()`→结果回收）：**源码先例**，非"已编译"声明 | 锁定源 `capture.rs:343-395` |
| F22 | 现行 UI 契约含固定画布/区域取偶文案/命令映射（迁移须逐条处理） | `docs/design/ui-spec.md:44,123-135,137-142,166-178,224-226` |
| F23 | L2 fixture 目标面（观察）：显示器目标与窗口目标分布、soak 双路源 `SoakWindow 900×520 ×2`、resize 测试源 `AnimWindow 640×480` | 各 fixture 文件（配套提案 §7.3 逐行） |
| F24 | **截图失败恢复**：`take_region_screenshot` 失败时对同一实例 `show()` + `set_focus()` 恢复可见/焦点供重试；成功时 `window.close()`；许可存续期间的决策所有权见 ST-12b | `src-tauri/src/region.rs:729-773` |
| F25 | **公共启动包装链全貌**：`start_route` → `start_route_with_options`；`start_audio_route`；`start_routes` → `start_routes_with_encoder` → `start_routes_with_options` → `..._and_rate` → `..._rate_and_container` → `..._rate_container_and_privacy` → `start_route_impl`/`start_routes_impl`（批量回滚统一中止） | `crates/sr-pipeline/src/route.rs:660-811` |
| F26 | **真实无头调用方**（公共包装协议消费者）：`start_audio_route_ok`/`start_route_with_keep_ok` 包装（编码器/授权/环回缺失 → BLOCKED）；`sync.rs:1145+` 以 `AudioRouteConfig` 调 `start_audio_route` | `tests/sr-itests/tests/sync.rs:96-110,1145+` |
| F27 | **桌面命令与托盘入口共用同一实现**：UI 命令 `start_routes`（:941-947）→ `start_routes_impl`（:950-978：current_settings/encoder/keep_segments/rate/container/privacy → F25 包装；`remember_routes` 供托盘重放）；托盘 `start_from_tray`（:1104-1116：`last_routes()` 重放、无配置明确报错） | `src-tauri/src/commands.rs:941-977,1104-1116` |
| F28 | **UI 开始入口**：`onStartClick`/`doStart`（通知门禁、区域显示器标识预检、启动 API 调用） | `ui/app.js:853-887` |
| F29 | **UI API 接线**：`startRoutes: (routes) => invoke('start_routes', { routes: stripUiMeta(routes) })` | `ui/api.js:109-120` |
| F30 | **桌面区域/显示器零音源硬拒绝**：`(is_monitor || is_region) && cfg.audio.sources.is_empty()` → `E_INVALID_AUDIO_PLAN`（区域文案要求至少一个应用（隔离）或系统/麦克风/端点） | `src-tauri/src/commands.rs:1466-1475` |
| F31 | **两处序数显示器选择**：`start_monitor_stream`（:256-268）与 `start_region_stream`（:289-311）均 `Monitor::from_index(index + 1)` | `crates/sr-capture/src/wgc.rs:256-268,289-311` |
| F32 | **枚举错误折叠为空 Vec**：`query_display_targets()` 对 `GetDisplayConfigBufferSizes`/`QueryDisplayConfig` 失败 `return Vec::new()`——查询失败与合法空快照不可区分（typed error 缺失） | `crates/sr-enum/src/monitors.rs:207-247` |
| F33 | **区域运行期 watch 现状**：`RegionWatch` 保留期望绑定（device path/GDI + 原点 + 尺寸）逐秒 poll；查询失败视为噪声继续录制；真实移除/几何变化 → `E_TARGET_LOST` 停路 | `crates/sr-pipeline/src/route.rs:1647-1681,2695-2713` |
| F34 | **锁定依赖源观察（与 F37 同为本候选仅有的两次锁定依赖源面核对；仅源码面，无编译/运行声明）**：windows-capture 2.0.1 锁定；锁定源 `monitor.rs:415-427` `pub const fn from_raw_hmonitor(*mut c_void)`/`as_raw_hmonitor()`；`:440-450` `TryInto<GraphicsCaptureItemType> for Monitor` 经 `interop.CreateForMonitor(HMONITOR(raw))` 创建捕获项——即 HMONITOR 裸 token 可经公开面构造 Monitor 并被消费 | `Cargo.lock:4624-4633`；`~/.cargo/registry/src/.../windows-capture-2.0.1/src/monitor.rs:415-450` |
| F35 | **soak 与 soak_dual 音频形态不同**：`soak` 双路窗口 `audio: vec![]`（纯视频，:504-553）；`soak_dual` 双路 Monitor 0 + `AudioSourceSpec::App`（App 音源，:240-271） | `tests/sr-itests/tests/soak.rs:504-553`；`tests/sr-itests/tests/soak_dual.rs:240-271` |
| F36 | **region-record.mjs 断言面分区**：request-ID-only IPC/注册静态断言（:201-235，含 :236-239 `REGION_MIN_SIZE=64`）；生产 app.js stale 事件过滤 Node VM（:246-311）；偶数吸附断言（:321-328，`snapPhysicalRect` 149→148、`evenFloor`、DPI/负原点换算、单屏包含/跨屏拒绝）；Chrome/CDP 启动 + 假 Tauri 网关（:330-379，含无范围 `close_region_overlay` 假命令与 request-ID-only confirm/cancel 假实现） | `tools/ui/region-record.mjs:201-379` |
| F37 | **桌面会话身份入口的可用钩子（源码面观察；未编译未运行）**：锁定 tauri 2.12.4 暴露 `Builder::on_page_load`（`src/app.rs:1846-1854`）与 `WebviewWindowBuilder::on_page_load`（`src/webview/webview_window.rs:421`）；`PageLoadPayload`（`src/webview/mod.rs:109-125`）、`PageLoadEvent::Started/Finished`（`:659-660,681-684`）。现仓库 `src-tauri/src` **无任何 page-load 钩子**；后端主窗仅按固定 label `"main"` 查找（`lib.rs:86,219,243`、`tauri.conf.json:13`）；`ui/` 无桌面会话/请求序号（仅 `app.js:1471` `newRegionRequestId`） | `Cargo.lock:3628-3629`；tauri-2.12.4 源（上述行）；本仓库 `src-tauri/src`、`ui/` 只读读取 |

**结论 F4（v2 观察）仍是本文关键架构动机**：仅靠包装锁定库回调，无法在每次观察到的比例变化时取得原生权威尺寸。完整契约（REQ-3 首帧权威、REQ-5 比例变化判定）需要一个窄化的生产原生 WGC 泵（§3.3）。

### 1.4 勘察的诚实边界

- 上述锁定库源 API 均为锁定版本公开面，**编译可用性、OS 行为、资源回收与驱动侧清理在真实 WGC 上的表现未经编译或运行验证，标 UNPROVEN**；"源码先例"（F21、F34）仅证明写法出处，不证明已编译/已运行。
- F34 与 F37 是本候选仅有的两次锁定依赖源面核对（父级授权完成）；本文不再做额外架构研究、不猜 API、不新增依赖。
- 帧等待/各阶段超时是应用层有界期限（§3.4），**不是**驱动/D3D/spawn/消息泵/`Close` 调用的抢占保证。
- F12 的现有覆盖层实现是 007 之前已合入的 M18/M12 代码（工作树保留改动），其行为语义按现源码观察，不引用任何 007 审核结论。
- 区域黑色空白历史根因未知；本文不将其归因任何路径。

## 2. 需求（REQ）

> 每条 REQ 映射 PRD AC（AC 追溯见 §2.11）；具名测试见 §4。本文只写契约，不写实现。

### 2.1 REQ-1 全模式随源比例输出、无额外画布（AC-1）

- 窗口、显示器、区域三类视频路的输出帧几何由**各自源比例**唯一决定：输出帧只包含原样或等比缩小后的完整源画面；不拉伸、不裁切铺满、不居中补边、不合成任何背景画布（studio black letterbox 语义整体退役）。
- 转换只有一条全图路径（§3.2/GEO-03）：紧凑 BGRA（窗口/显示器来自 `Frame::buffer` 去行 padding；区域来自 `Frame::buffer_crop` 先裁剪**全部已确认像素**再重采样）→ 恰当输出尺寸 → NV12；同几何时直接转换、跳过缩放。
- 禁止：黑边 compose、居中 offset、预设拉伸、crop-fill、任何 FFmpeg 端缩放/`scale` 滤镜介入输出几何（F20 argv 禁用断言保留）。
- 纯录音不适用；截图（`sr-shot`）语义不变。
- **无遗留路径**：`CanvasConverter` 固定画布路径与其配套测试按配套提案退役门处理（未经退役批准前保持冻结现状；批准后不允许"只为让旧测试编译而保留死画布路径"）。

### 2.2 REQ-2 输出分辨率档位（AC-2）

- 提供"原始尺寸"（默认）与长边上限档位 3840 / 2560 / 1920 / 1280（长边 = 源宽、源高中的较大值）。仅等比缩小；`B = min(L, cap)`，`cap = Original` 时 `B = L`（源小于上限不放大）。
- 档位是**共享设置**，跨窗口/显示器/区域统一一个当前选择；每路独立按自身源尺寸计算（多路不同源 → 不同输出矩形，禁止把任一路几何套给其他路）。
- 档位与编码画质/码率彻底解耦：窗口/显示器钉 Hd（12M）与区域画质阶梯维持 F10 现状。
- 无"隐藏 Original 上限"：旧 `canvas_limits` 不再静默过滤/封顶档位（F11 的 UI 过滤废除）；Original 档可能因宿主内存/编码器/驱动限制被**显式逐路拒绝**，不静默降档。
- 不放大声明：档位选择只表达上限偏好；逐路结果可能小于档位上限且可能因取偶不等于"逐像素不变"。

### 2.3 REQ-3 权威几何、新鲜度与全路首帧屏障（AC-3）

- **权威性分层**：
  1. 预览层：`Item::Size()`（WGC 枚举面）为**暂定值**，仅用于展示与合法性预检；**Start 之前不存在任何真实捕获帧预览**；
  2. 启动层：捕获会话**实际首帧的原生 `ContentSize`** 是唯一权威（§3.3 规范序在元数据读取后、任何丢弃/重建/pacing/readback 之前判定）；
  3. 预览与启动不一致时：拒绝批次、返回观察值仅作诊断，**绝不静默开录**（含"输出相同但源尺寸不同"——必须精确比较**源**尺寸）。
- **全路首帧屏障（all-route barrier）**：批次内所有路都取得可用首帧（可用 = 原生几何有效且通过守卫 + readback 成功 + **由该路冻结几何产生的可读 NV12 种子完成**）之前，不建输出目录、不预留最终文件名、不写 manifest、不 spawn sidecar、不激活任何音频写侧。屏障仅**封缄**各路已构造的候选几何，不重建、不再取整（GEO-02/NAT-03）。屏障后沿用**同一批捕获会话**进入录制（禁止 probe 后重开会话）。
- **目标身份与显示器证明**（P4；§3.10/BIND-03/BIND-04 唯一定义）：窗口 = HWND + PID + 进程创建时间（同进程同 HWND 复用为诚实残余限制，如实标注）；显示器/区域证明链、禁止仅序数、序数交换不串屏以 §3.10 为准。
- 启动测量不一致后的重新预览：失配值**只是观察/诊断**；下一次 `prepare` 按三种互斥 typed 结果之一（ERR-04a 首测 pending、可显式重试 / ERR-04 失配后非收敛 / ERR-01·ERR-22 身份失效或过期）；仅当身份仍有效且收敛才发放新票据；不循环重发旧票据、不发起任何 Start 前捕获。
- **所有调用方（Tauri UI、托盘、直接 Rust）走同一核心入口与同一首帧权威**（§3.11）；编程入口无 UI 确认，几何校验不豁免。

### 2.4 REQ-4 量化、不变式与限制（AC-4）

- 唯一允许的像素量化由 §3.1（GEO-01）定义：量化不变式 `0 <= outL*S - outS*L < 2*L`（以实际偶数 outL 为投影锚）；等价地，短轴相对锚定连续投影偏差严格 < 2 输出像素。**该锚定属 OPEN-5 用户终门**（§6）。
- 任一输出轴量化后 `< 2` → 拒绝该档位/目标；**无 min-2 clamp**（废除 008 REQ-3 例外在新契约中的适用——迁移提案说明）。不得为满足最小尺寸拉伸短轴。
- 输出尺寸必须 `<=` 源尺寸（先复原方向再按轴检查；防御性拒绝）。
- BGRA/NV12 缓冲由应用自有 CPU 侧按 checked stride/bytes 显式执行**可失败的**分配；分配失败 → 显式错误。分配诚实边界见 §3.2（第三方/驱动/进程级分配不在应用可控范围）。
- 编码器/宿主/显存限制显式呈现为逐路拒绝（含具体尺寸），不静默改档/补边/缩放。
- 区域另受 **P1 双下限**（选区每轴 ≥64 且量化输出每轴 ≥64）约束（§2.6/§3.1 GEO-04）。

### 2.5 REQ-5 冻结输出与比例变化停止保留（AC-5）

- 输出几何在首帧屏障时冻结为 `FrozenVideoGeometry`（GEO-02），此后**整个会话生命周期不变**：转换器与 `VideoPipeSpec` 消费同一份冻结值，**不得二次取整**（`unit_009_video_pipe_spec_consumes_frozen_geometry_verbatim` 钉住）。
- 提交后每个正尺寸原生帧在 pacing 之前做交叉乘法检查 `current_w*initial_h == initial_w*current_h`；不满足 → 类型化 `E_SOURCE_ASPECT_CHANGED`：
  - 可信的正值变化几何在读取元数据时即已同步闩锁——即使旧纹理/readback 随后失败也**保留失效**；
  - 闩锁先于 `stop`/`on_closed`，撤销该路发布资格；
  - 仅停该路；已排队且合法的写允许排空；**非法帧（比例不符帧）永不转换/编码**；
  - 停止通知经既有 stop_notice/CFR/audio EOF/finalizer/route-monitor 链路交付；end+join 后**重读**通知避免竞态（F3 首因闩锁模式）；
  - 原因贯穿 finalized/failed 全程；**不得**把比例停止伪报为正常完成文件。
- **P2（已设定，不再 OPEN）**：按 §0 P2 落实（NAT-05/ERR-11 唯一定义：仅停该路、正常收尾保留有效内容、其他路继续；区域更严格守卫先行）。
- **P3（已设定，不再 OPEN）**：按 §0 P3 落实（NAT-06/PH-07 唯一定义；幕次期限是**逻辑政策**，不是原生 `Close` 抢占保证）。
- 同比例尺寸变化（几何仍满足冻结输出、无需修复）：保持冻结输出固定重采样，不改变输出尺寸，不停路。
- 零尺寸/最小化占位帧既有契约保持（跳过不出帧）；**畸形帧、不可读或非正的 ContentSize 都不是比例证明**。
- 区域更严格（维持 M18/REQ-24）：全帧**任意正尺寸变化**、拓扑变化、原点变化、crop 越界 → 停路保留原因；**已提交路运行期区域失效码 = `E_TARGET_LOST`**（既有生产码名，F33），路由本地、正常收尾；`E_REGION_RESELECT_REQUIRED` **永不**作为运行期停路原因（§3.12 错误分离）。
- 既有音频/FPS/光标/音轨隔离/分段/收尾/恢复/合并语义全部不变；**清单 schema 不新增尺寸权威字段**。

### 2.6 REQ-6 区域范围与黑边证据（AC-6）

- 区域输出 = 已确认物理矩形先**完整裁剪**（所有确认像素，含奇数边界）再按档位重采样；UI（`ui/region.js` `finalRect`/`snapPhysicalRect`，F19）/后端/路由**均不做编码偶数吸附**（002 REQ-21 吸附语义退役——迁移提案说明）。
- **P1（已设定，不再 OPEN）**：按 §0 P1 落实（GEO-04/ERR-07/ERR-08 唯一定义；65×65 与 3000×64 矩阵例见 §3.1.1；`MIN_CLIENT_PX=10` 仅为拖拽误触阈值）。
- 负原点/单显示器/边界：区域允许负坐标显示器上的选区；启动与首帧前对**实际全帧**做加宽的有符号边界校验（desktop rect − 显示器原点，含 `0 ≤ start < end ≤ frame`，锁定库 `buffer_crop` 不检查终点越界，F2）；单屏限制（002 REQ-21）保持；截图跨屏拼合语义不变。
- 证据标准：成品验证必须解码**全部范围**（非零偏移、选区内外可区分图案、四角/边缘守卫、选区外断言、覆盖层哨兵不残留），不得以 ffprobe 尺寸或"非全黑"判通过（§4.3）。
- 历史上该次黑边成品的根因**未证实**，本文不做结论、不将其归因任何路径（独立调查继续）。

### 2.7 REQ-7 框选中取消（AC-7）

- 覆盖层取消交互按设计稿 §4 执行（按钮 + Esc、各阶段行为、可见失败与重试）。后端契约（§3.8 单一结果路径）：
- 取消与确认由后端当前代次仲裁（ST-12a 唯一定义：取消先接受 → 迟到确认不交付；确认已提交 → 迟到取消不撤销）；前端不得按调用时间猜测胜负。
- 截图取消在保存许可发放前可胜出；许可发放后**该次保存唯一拥有待决决策**（ST-12b 唯一定义：第二保存/取消不可抢占、同实例销毁只记录、许可后不承诺撤销已写入图像）。
- **截图失败恢复（F24 观察；分支以 ST-12b 为准）**：恢复成功且同实例销毁未证 → 重武装可重试/可取消；否则恰一个 typed 失败 outcome 后按 ST-12b 进入 CLOSING/CLOSED；成功 → 恰一个 accepted outcome（截图已保存）；租约释放边与复活禁令以 ST-12b 为准。本文**不声称"每条截图路径都关闭覆盖层"**——失败路径保留覆盖层是现状观察也是本契约要求。
- `get_region_context()` 由宿主解析**实际调用窗实例**（§3.8）；未知上下文 → **无可执行模式**；未确认前仅可重试 GET，不得拖拽/确认/执行截图/发送旧请求或无范围取消。
- 首次框选取消 → 无新目标、无录制、无文件；取消失败在覆盖层可见，不仅写控制台；取消按钮不得误触拖拽/确认。

### 2.8 REQ-8 清除与重选（AC-8）

- "清除选区"只移除区域目标，保留窗口/显示器选择与会话配置（画质/音源/光标/FPS）；不停在录路、不动历史卡片与成品；旧确认/旧取消事件不得恢复已清除目标。
- 重选期间旧区域**仅作展示与恢复依据**，不得进入任何启动计划；取消/打开失败保留旧区域；仅新区域确认成功才替换。
- 清除与重选立即失效既有启动计划与迟到 Open；精确前置/后置以 ST-12 为唯一权威（允许条件、后置与被拒条件均见 ST-12）；绑定实例取消与截图保存许可另见 ST-12a/ST-12b，不共享 Clear 后置。

### 2.9 REQ-9 代次与启动仲裁（AC-9）

- **同步 UI 打开门**：从"框选/重新框选"的**同步处理入口、第一次 `await` 之前**起，重置确认态并阻断**所有**视频开始入口（设计稿 §5.3 全枚举）；后端独立仲裁（ST-15 唯一定义）。入口受阻时开始栏显示 `请先完成或取消框选`。UI 本地解锁三分支（被拒/无实例即时结束、自身租约两事实、被更一代取代）以 ST-15 为唯一定义，本文不复述；不新增右键取消、点击遮罩空白取消、失焦取消或全局 Esc 快捷键。
- **单一结果路径、无 UI ACK**：后端在同一准入状态内提交不可变 outcome + 应用权威 draft region + 推进修订（§3.8 生命周期）；后端许可释放与 UI 本地解锁分别以 ST-11 / ST-15 为唯一定义。**不存在任何对 UI 确认（ACK）的 API 依赖**——UI 崩溃/重载不阻塞后端；托盘/后端可在无 UI 下继续，但不得使用过期计划。
- **后端互斥许可（路由容量规则保持）**：短临界锁下 `OverlayOpen` 与 `StartingVideo` 互斥，覆盖 IPC/托盘/截图覆盖层全部入口（ST-15 唯一定义：不排队、无部分副作用、纯录音豁免、持锁不做 I/O、不 join）。
- 打开失败无窗口副作用 → 清理待定请求；副作用不明 → 先完成清理再定结果，期间开始保持受阻；关闭失败 → 结果不变、同代次幂等重试；事件丢失 → 权威状态恢复（ST-04/ST-13）。
- 成功消耗**精确计划**；失败保留草稿但不留"过去的票据"。
- 托盘录制入口：整批重放**最后一次成功批次**，守卫/同锁重校验/配方仅成功提交序写入/清除替换失效/草稿与配方独立，均以 ST-14 为唯一权威；纯音频入口不变。（现状锚点：`commands.rs:557-573,941-977,1095-1116`；`ui/app.js:885-897`；设计稿 §5.4 :165,187-189。）
- 截图、跨屏拒绝、DPI/负坐标换算、既有录制入口与音源配置不回归（AC-9 后半）。

### 2.10 REQ-10 原子批次与回归（AC-10）

- **提交仲裁**：共享状态 `Pending → Committed | Aborted` 一次 CAS/锁完成；提交前无任何失败握手在途。
- **单一提交事务（§3.6，F3 完整承接）**：桌面锁序 = ADMISSION → snapshot_lock → routes → 共享批次 loss gate；提交前备齐全部可失败数据/预留（含槽位）；临界区内**复查单调绝对 75s 启动死线、观察到的失效、共享 loss gate、准入状态与槽冲突**后，不可败地一次插入全部槽位并置 Committed；**过期 `D_READY` 即使中止标志为假、协调器未被调度也拒绝提交**（死线是提交拒绝的独立事实，不伪报为未观察的 OS 源丢失）；启动回执期限不等待被阻塞的原生调用；临界区内无 I/O、无事件、无 hook、无 join。
- **失效线性化**：生产者成功把事实写入共享 gate 即失效成立；提交赢家之后观察到的失效为路由本地。
- Pending worker 永不做最终文件提交/槽位发布；已发布槽位经正常收尾保留（含 typed 失败原因）。
- **回滚清理**：当前失败路由自第一笔预留起即为资源所有者；先信号全部再观察全部；清理仅及自有临时段/清单/列表；**既有启动后台作业保留 CURRENT/PREVIOUS 批次、当前失败路、在途获取所有者与 child/管道句柄，仅做迟到清理**；无新守护进程、无"全部干净"承诺、无原生抢占承诺；所有权未决 → 保留原错误 + 可回收物，绝不删除外来/保留路径。
- 视频先连管供数 → FFmpeg 打开音频输入 → 激活音频写侧（§3.5 阶段 D 逐路逐输入握手；不得等全部音频就绪才供视频）。
- 回归（AC-10）：音频隔离、FPS、光标、区域画质、分段/收尾/恢复、多路事务语义不变；比例与区域范围验证同时覆盖输出尺寸与实际解码像素；未跑或受阻检查如实标记。
- **P5（已设定）**：五个旧 REAL-1080p 负载行按精确"原生源+档位"食谱保留或如实 BLOCKED（配套提案 §7.3 行 9/17/19/20/21）；`soak` 纯视频与 `soak_dual` App 音源形态各自保留、不得混写（F35）。

### 2.11 AC 追溯

| PRD AC | REQ |
|---|---|
| AC-1 全模式随源比例 | REQ-1 |
| AC-2 分辨率选择 | REQ-2 |
| AC-3 尺寸可见且权威 | REQ-3 |
| AC-4 取偶与不支持尺寸 | REQ-4 |
| AC-5 比例变化停止保留 | REQ-5 |
| AC-6 区域范围与黑边证据 | REQ-6 |
| AC-7 框选中取消 | REQ-7 |
| AC-8 清除与重选 | REQ-8 |
| AC-9 异步与兼容 | REQ-7, REQ-8, REQ-9 |
| AC-10 录制回归与证据 | REQ-10 |

## 3. 架构 / 接口 / 数据模型

### 3.0 规范模型与 ID 词汇

本文使用一族规范 ID；ST 是**唯一**状态迁移权威，其余 ID 家族不得引入第二套状态算法：

- `GEO`（几何/量化/转换）— §3.1/§3.2；`BIND`（会话/目标/显示器/区域/覆盖层身份与绑定）— 本小节 BIND 词表/§3.10/§3.11；`NAT`（原生泵元数据守卫与运行期失效谓词）— §3.3/§3.9；`ST`（唯一生命周期迁移表）— §3.7；`PH`（有界期限包络，仅提供期限）— §3.4；`OWN`（资源所有权与清理）— §3.6；`API`（规范 DTO 字段清单，仅列字段）— §3.12；`ERR`（typed 失败映射）— §3.12；`T-*`（规范测试，别名映射到唯一 canonical 测试）— §4.2。
- **四层事实词汇（一次定义；ST 仍是唯一迁移权威）**：
  1. **ADMISSION OCCUPANCY**：`IDLE / PREPARING / PLAN_READY / STARTING_VIDEO / CLEANUP_PENDING` —— 只记录哪个准入租约被持有；
  2. **PREVIEW TICKET**：`NONE / PENDING / READY / STALE` —— 正交准入事实；
  3. **OVERLAY HOST OCCUPANCY**（per-instance）：`CLOSED / OPENING / OPEN_IDLE / CONFIRM_PENDING / SAVE_PERMIT_LIVE / CANCELLING / CLOSING / OUTCOME_APPLIED` —— 不属于准入占用；`SAVE_PERMIT_LIVE` = 截图保存许可已发放且该次保存唯一拥有待决决策（ST-12b）；
  4. **PUBLISHED PER-ROUTE LIFECYCLE**：既有路由状态 `COMMITTED / LIVE / STOPPING / FINALIZED / FAILED` —— 本政策不变。
- **票据消费终态 = NONE**：不存在 `CONSUMED` 态。UI 消费是 `READY → NONE` 的原子副作用；托盘/直接 Rust 入口没有 UI 票据，票据保持 `NONE`/不变。`PENDING` 只由 ST-01 在 `PREPARING` 中创建（同 seq 严格更新可替换既有 PENDING）。
- **BIND 词表（身份与绑定的定义索引；不引入第二套状态算法，行为仍由 ST/NAT/API 条款裁决）**：

| ID | 规范含义 | 落点 |
|---|---|---|
| BIND-01 | 桌面关联分层：`session_id/request_seq` 仅桌面 IPC 关联；核心 `ValidatedBatchIntent` 无会话/MAIN 前提；UI 回显比较；托盘/直接 Rust 无伪造票据；三入口同一核心许可 | §3.11、API-05/06/12、ST-03/14 |
| BIND-02 | 有序逐路身份与意图：每路保留 target/音频 mode+端点/输出目录/FPS/光标/画质/区域选项；批次只共享 tier/notice_binding/settings 快照；服务端重校验 | API-03/12/14、ST-14 |
| BIND-03 | 显示器物理证明：同一枚举条目 + HMONITOR 相等 + 唯一非空 GDI + DEVMODE 物理原点/尺寸 + 可选稳定路径；**初始由 `bind_initial_monitor(selection,snapshot)` 选定条目身份，证明不足 fail-closed；比较器只接受保留的 `&MonitorBinding`（无 None）**；expected 所有者/代次；既有路径后失/歧义 fail-closed | §2.3、§3.10、API-02、ERR-05 |
| BIND-04 | 区域父绑定与精确 crop：父显示器同一证明链 + 有符号 desktop rect + checked `RegionCrop`；全帧 vs crop 分离；运行期失效路由本地 `E_TARGET_LOST`，`E_REGION_RESELECT_REQUIRED` 仅 prepare/start | §2.6、§3.10、NAT-04、ERR-13/22 |
| BIND-05 | 覆盖层实例身份与结果：`OverlayRef`/`CreationAttempt`/不可变 outcome/close phase；事件仅 HINT；后端释放 ⇔ outcome 已应用 ∧ 同实例 Destroyed；截图保存许可的单一决策所有权见 ST-12b；无 ACK API | §3.7、§3.8、API-08/09 |
| BIND-06 | 观察 vs 权威/新鲜度：预览 `Item::Size` 暂定；失配/观察值仅诊断；不静默开录；身份/绑定有效且收敛才发新票据；运行期查询错误不是丢失 | §2.3、§3.10、NAT-03、ERR-04/04a |

- `B_READY / C_READY(C_PROBED) / D_READY` 是 `STARTING_VIDEO` 下的就绪/子阶段**事实**，不是额外准入状态；其期限由 PH 行提供，迁移由 ST 行裁决。

### 3.1 几何与量化算法（GEO）

**GEO-01 纯投影**（唯一权威；测试期望测试侧独立硬编码，不调生产 helper）：

```text
前提（signed-check，拒绝并报告）:
  sw > 0 && sh > 0                      // 0 / 负派生 → 显式拒绝（0xN、Wx0、1xN 见矩阵）
计算:
  L = max(sw, sh);  S = min(sw, sh)     // 方向记录，输出按源方向复原
  B = (cap == Original) ? L : min(L, cap)
  outL = B & !1                          // 偶数化（唯一一次取整点）
  outS = ((u64(outL) * S) / L) & !1      // 投影锚定在实际偶数 outL 上
拒绝（无 clamp、无静默替代）:
  outL < 2 或 outS < 2                    // 任一输出轴量化后不足 2px → 拒绝（ERR-06）
  应用自有分配溢出 usize / 分配失败        // 显式错误（诚实边界见 §3.2/OWN-06）
输出（先复原方向，再做防御性上界检查）:
  横屏 → (outL 宽, outS 高)；竖屏 → (outS 宽, outL 高)
  防御检查：out_w <= sw 且 out_h <= sh
不变式（量化唯一容差，测试断言）:
  0 <= outL*S - outS*L < 2*L
```

**GEO-04 区域双下限（P1 落地）**：已确认物理选区每轴 ≥64（否则 ERR-07）；量化输出每轴 ≥64（否则 **拒绝该档** ERR-08，保留选区、不自动改档、不缩放/补边/改写选区）。

**GEO-02 冻结几何**：每路在 B 阶段首个可信精确原生几何上**构造一次**私有"构造即校验"的不可变 `FrozenVideoGeometry`；**同一值**交给转换器产生可读 NV12 种子；转换器与 `VideoPipeSpec`（唯一生产构建器 `video_pipe_spec_from_frozen`）消费同一值，无二次取整。全路屏障只封缄各路已构造候选。

**GEO-05 矩阵锚**：旧矩阵期望不变（3000×2000 cap2560 → 2560×1706；cap1280 → 1280×852；7×6 → 6×4）；实际偶数长边锚属 OPEN-5 终门。

**GEO-03 转换**（§3.2）：全图单路径；区域精确奇数裁剪在前、独立输出量化在后。

#### 3.1.1 几何矩阵（规格断言基准；期望值测试侧独立硬编码）

| 源 | Original | ≤3840 | ≤2560 | ≤1920 | ≤1280 |
|---|---|---|---|---|---|
| 5120×2880 | 5120×2880 | 3840×2160 | 2560×1440 | 1920×1080 | 1280×720 |
| 2880×3840（竖） | 2880×3840 | 2880×3840（相同） | 1920×2560 | 1440×1920 | 960×1280 |
| 3000×2250（4:3） | 3000×2250 | 3000×2250（相同） | 2560×1920 | 1920×1440 | 1280×960 |
| 3000×2000（3:2） | 3000×2000 | 3000×2000（相同） | 2560×1706 | 1920×1280 | 1280×852 |
| 5120×1440（32:9） | 5120×1440 | 3840×1080 | 2560×720 | 1920×540 | 1280×360 |
| 1001×751（奇数） | 1000×750 | 1000×750 | 1000×750 | 1000×750 | 1000×750 |
| 65×65（区域选区，P1） | 64×64 | 64×64 | 64×64 | 64×64 | 64×64 |
| 3000×64（区域选区，P1） | 3000×64（合法：两轴 ≥64） | 3000×64（相同） | **拒绝该档**（2560×54，54<64；保留选区不自动改档） | **拒绝该档**（1920×40） | **拒绝该档**（1280×26） |
| 2×2 | 2×2 | 2×2 | 2×2 | 2×2 | 2×2（仅几何成立；窗口/显示器适用；**作为区域选区非法：2<64 → ERR-07**；编码器支持未证实） |
| 4000×2（极端） | 4000×2 | 拒绝（outS=0） | 拒绝 | 拒绝 | 拒绝 |
| 3×2 | 拒绝（outS=0） | 拒绝 | 拒绝 | 拒绝 | 拒绝 |
| 1×N | 拒绝（outS 量化为 0） | 拒绝 | 拒绝 | 拒绝 | 拒绝 |
| 0×N / W×0 | 拒绝（正数前提） | 拒绝 | 拒绝 | 拒绝 | 拒绝 |

投影锚定示意：7×6 → Original：`outL=6`，`outS=floor(6*6/7)=5 → &!1=4`，输出 6×4；不变式 `0 <= 36-28=8 < 14` ✓（偏差 ≈1.14px < 2px）。设计稿 §2.2 示例（共享 ≤1280 档）均可复现：1710×1120 → 1280×838；2560×1440 → 1280×720；900×1200 → 900×1200（不放大）。

### 3.2 全图转换器（GEO-03）与分配诚实边界（OWN-06）

- 输入：紧凑 BGRA（窗口/显示器 `Frame::buffer` + checked 去行 padding；区域 `Frame::buffer_crop` 后 checked 紧凑化）+ 实际源尺寸。不做无检查的 u32 乘法、不加 `unsafe`、不隐式 resize。
- 输出：冻结输出尺寸 NV12（`W*H*3/2`，恰一份）。组成：现有 `fast_image_resize`（Bilinear/U8x4）精确缩放 + 现有 `bgra_to_nv12` 数学；同几何跳过缩放。无黑 compose / 无 offset / 无预设拉伸 / 无 crop-fill / 无 FFmpeg scale。
- 一个转换器类型服务三种目标；区域迭代器不单列。
- **分配诚实边界**：不宣称"无任何每帧分配"或"所有 OOM 都被捕获上报"。windows-capture D3D staging/readback 临时物、`fast_image_resize` 内部分配、既有帧槽 `Arc<Vec>` 拷贝、进程级 OOM 可能在应用 catch 范围之外；009 不静默替换整套 D3D readback。测试按受控分配失败注入验证应用侧行为。
- 颜色事实：BGRA→NV12（BT.601 limited，2×2 均值色度）是有损色度转换；"Original + 偶数源 = 恒等"**仅指几何**。

### 3.3 生产原生 WGC 泵（NAT 提案；关键架构，未经独立批准）

**动机（F4 观察）**：锁定 windows-capture 2.0.1 在 ContentSize 变化时丢弃 resize 帧；公共 `Frame::width/height` 是纹理 desc；仅包装回调无法证明每次观察到的比例变化，也无法在首帧取得原生权威尺寸。

**提案（在 `crates/sr-capture` 现有模块内实现；不新增 crate/依赖/Cargo feature）**：

| ID | 前置/适用 | 守卫 | 线性化点 | 后置 | Owner | 允许副作用 | 期限/失败证明 | 测试边 |
|---|---|---|---|---|---|---|---|---|
| NAT-01 | 原生 WGC 会话 | 单 MTA owner worker（复用 F6 保活先例）；CreateFreeThreaded 池 → 捕获会话；循环 `TryGetNextFrame` 排空实际出队；**空队列与真实错误是不同状态**；**对每个实际出队帧：原生有符号正值 `ContentSize` 分类及其失效守卫必须发生在任何 Surface/QI/纹理 desc/丢弃/Recreate/pacer/readback 之前**；池/纹理检查仅在可信守卫之后；Surface 失败绝不是比例证据；已知正失效不因后续 Surface 失败丢失。仅订阅 Item `Closed`；回调只写 loss gate 并唤醒，无 D3D teardown。显式 With/WithoutCursor 保留 | 元数据守卫（每实际帧） | 有效元数据观察或 typed 迁移；无隐藏回退 | `sr-capture::wgc` | 帧资源；无输出文件 | B/8ms 唤醒预算（PH-03）；编译/OS UNPROVEN | T-G06、T-S01 |
| NAT-02 | ContentSize 为零/不可读/非正 | 不是比例证据、不是源尺寸证明。启动 = 未就绪（B 预算内继续等）；运行 = 不发布该帧。最小化/零帧保持既有跳过不出帧；真实读错误 ≠ 空队列；不开启/不延长恢复幕次 | 元数据分类 | 不发布；无新幕次；无失效（除非独立证据） | `sr-capture::wgc` | 无 | PH-03；不延期 | T-G06、T-S05 |
| NAT-03 | B 屏障与 C/D 提交前 | PENDING 窗口/显示器比较精确已确认原生全帧尺寸；区域**分离**比较父显示器绑定/物理原点/全帧 vs 用于输出的精确 crop；首次正失配立即拒绝（旧 Surface 也不采信）。元数据匹配 + 旧 Surface 可在 B 剩余时间内做**至多一次**同会话修复（不重置 B 计时）。守卫贯穿 C/D，C/D 不续 B 计时。**B 种子只有是由该路 `FrozenVideoGeometry` 产生的可读 NV12 帧才算数；BGRA 种子不是 NV12 证明；种子转换不得先于冻结几何**；有效 B 种子仅在无事实撤销时可用 | 该路首次正元数据比较 | 路由失效/中止；绝不静默采用新几何 | `sr-capture::wgc` + StartCoordinator | 屏障前无输出副作用 | PH-03；失败零输出 | T-S01、T-S02 |
| NAT-04 | 已提交活动路 | 每个正尺寸帧在 Surface/Recreate/pacing 之前交叉乘法检查。比例变化 → 立即 `E_SOURCE_ASPECT_CHANGED` 闩锁 + 撤销发布（先于 Surface）；非法帧永不转换/编码。**区域严格守卫（绑定/拓扑/原点/全帧/crop）先于通用比例分类，也先于 below-output 分类**；**区域运行期任何正的全帧几何/拓扑/原点/crop 失效 = 路由本地 `E_TARGET_LOST` + 正常收尾**（既有生产码名，F33）；RESELECT 不是运行期原因。源丢失一旦已知即存活于后续 Surface/readback 失败；首因经 stopNotice 传播并在 end/join 后重读；**终止事实（比例变化/源丢失）成立后，迟到的可读帧不得解除闩锁或恢复发布；发送器不得再 ADMIT 新 CFR 写，已准入合法写可排空（OWN-07）**；普通停止/sidecar 退出/自然结束/收尾错误不影响兄弟路 | 正元数据检查 | 路由本地停止；合法已排队写可排空；兄弟路继续 | `sr-capture::wgc`、路由 worker | 丢失前发布有效帧；丢失后停止发布 | 运行期；无墙钟失效 | T-S03 |
| NAT-05 | 已提交路同比例源低于冻结输出（P2） | **区域更严格守卫（NAT-04 区域条款）先行**；其后任一轴低于冻结输出 → 立即（Surface/Recreate 之前）`E_SOURCE_TOO_SMALL_FOR_FROZEN_OUTPUT` 仅停该路；不放大、不补黑边、不改文件尺寸、不尝试修复无效源；其他路继续；正常收尾保留有效内容 | 正元数据检查（区域守卫后） | 路由本地 typed 停止；文件尺寸不变 | `sr-capture::wgc`/路由 | 停止发布；正常收尾 | 运行期；无修复尝试 | T-S04、T-L2-05 |
| NAT-06 | 已提交路合法同比例 resize 仍 ≥ 冻结输出且需修复（P3） | **同一捕获会话**内开启独立 3s 恢复幕次：每幕次最多 2 次 Recreate；同一正尺寸候选每幕次至多 1 次；固定 2 候选槽（无逐帧无界分配）；A-B-A 在同一幕次内不重建第二个 A（等待剩余幕次或失败）；幕次内第三个**新**候选需修复即超限；抖动/零/readback 失败不重置不延期活动幕次；**仅当出现匹配当前候选且可读的成功**才结束幕次，其后的新修复需求开启新幕次（新 3s/新配额，同会话）；到期或第三次新候选 → 仅撤销该路发布，`CAPTURE_RECOVERY_FAILED`，正常收尾保留有效内容；幕次失败是该路由终结性停止，不是新尝试；无回退/放大/兄弟路影响；未退出资源仍被拥有；零尺寸幕次不延长 3s。**逻辑期限，非原生 `Close`/驱动抢占保证**。**期限/终止事实单调优先**：幕次到期或 terminal loss 一经确立即胜出——即使 readback 在期限前开始、期限后完成且帧可读，也不解除期限、不重置幕次、不放行新候选；迟到成功不得回写期限事实。终止后发送器不得再 ADMIT 新 CFR 写；已准入合法写可排空；普通 CFR 重复仅限非终止零帧间隙（OWN-07）。**发送器准入与"可读成功"接受共用同一单调截止：逻辑期限一到即按截止拒绝新 ADMIT，即使泵尚未返回写入 terminal fact（逻辑到期与 terminal-fact 写入之间的窗口同样适用），不得以"事实尚未写入"放行。** | 该幕次首次修复需求 | 幕次内恢复或路由本地失败 | `sr-capture::wgc` | 同会话 Recreate；输出尺寸不变；终止后不新增发送器准入 | 每幕次独立 3s（PH-07）；活动幕次内无重置；deadline 单调优先、无晚到重置 | T-S05（L1 逻辑时钟）、T-L2-06（L2 观测） |
| NAT-07 | 运行期首因与 CFR 传播 | 源丢失一旦已知即存活于 Surface/readback 失败；stop_notice 首因提升并在 end/join 后重读；既有 CFR/音频 EOF/worker/finalizer/route-monitor 链路保持；携带 `E_SOURCE_ASPECT_CHANGED`/`E_SOURCE_TOO_SMALL_FOR_FROZEN_OUTPUT`/`CAPTURE_RECOVERY_FAILED`/`E_TARGET_LOST`（区域运行期）对应原因；不伪报正常完成、不补帧；**首因一经提升即门控发送器新准入（OWN-07），与原生 teardown 是否阻塞无关** | 首个成功写入的丢失事实 | 路由本地 stop_notice 贯穿收尾/失败 | 路由 worker/finalizer | 收尾有效媒体；非法帧不转换 | 运行期；如实收尾 | T-S03、T-S04 |
| NAT-08 | 停止/teardown | 停止发布并唤醒；revoke/Closed 恰一次；释放帧/映射/纹理；**先池 close、后会话 close**（F21 源码先例）；释放上下文/设备；`RoUninitialize` 仅初始化成功过才调用；join 仅真实已退出线程；部分初始化只清自有物；**capture-before-sender 停止顺序可保持；即使原生 teardown 阻塞，OWN-07 的终止事实门控仍生效** | 停止发布/唤醒 | 资源已释放或所有权待定；不假称"全部干净" | `sr-capture::wgc` | 仅自有对象 teardown | 运行期；无 OS 抢占承诺 | T-S07、T-G06 |

**失配回给与收敛**：把实际失配值回给调用方只是观察/诊断（BIND-06）；区域绑定/全帧/crop 失配 → `E_REGION_RESELECT_REQUIRED`（prepare/start，无 commit）。
**泵边界**：Item/帧尺寸**持续**失配超出本契约 → 新提案+批准；bounded SAME pump 内只做显式失败；不引入 client rect、UIA、浏览器 viewport。
**依赖纪律**：不新增依赖/Cargo feature；现有 feature 并集是否足够**编译/运行 UNPROVEN**；F34 仅源码观察。

### 3.4 预算表（PH）

| ID | 适用 | 期限 | 起点/规则 | 测试 |
|---|---|---|---|---|
| PH-01 | 票据 | TTL 30s，仅用于 ADMISSION | **自后端接受该请求起算**；now == 截止即视为过期；转 READY **不重置**；同请求重发**不续期**；过期退役仅按 ST-01e 由改变准入所有权的命令执行；单调票据身份 | T-A01/T-A07 |
| PH-02 | Start 全局 | **单调绝对 75s** 截断一切阶段；不因任何阶段重置；commit 锁内复查并独立拒绝过期 `D_READY`（即使中止标志假/协调器未调度） | 取得 StartingVideo 许可起 | T-S01/T-S06/T-S07 |
| PH-03 | B 首帧 | 每路 3s（自该路 dispatch）；批次 6s（自首个 dispatch）；有效 = min(3s, 6s, 75s 剩余)；各路并发推进，不串行等待 | dispatch | T-S01 |
| PH-04 | C 预检 | 每子进程 8s；总计 48s（含冷 D4 链/探测/清理）；串行；EXACT 元组去重 | 预检开始 | T-S08 |
| PH-05 | D 管道连接 | **`effective_wait = min(5s, 全局剩余时间)`**（全局剩余为 0 时为 0）：全局预算先到期 → 结果记为**全局启动到期**（死线事实，不伪报为管道/IO 错误）；两者同时到期 → 报告**唯一**的该原因（全局到期）；连接取消/EOF 语义保持 `specs/001:190,334`（外置超时、`CancelIoEx`、优雅停止只走 EOF、232/109/995/535 映射） | 对应 connect 调用 | T-S09 |
| PH-06 | 失败/中止回收 | 单一全局 2s 窗口，poll ≤25ms；可在 75s 用尽后执行；不计入启动时间；不按路重置 | 首个失败信号 | T-S07 |
| PH-07 | 运行期恢复幕次 | 每幕次独立 3s；幕次内最多 2 次 Recreate；活动幕次内无重置/延期；幕次失败为路由终结性停止；**期限事实单调：到期/终止成立后，晚到的可读完成（即使 readback 先于到期开始）不撤销到期、不重启幕次；发送器准入检查同一单调截止值（逻辑期限），不等待 terminal fact 写入** | 该幕次首次修复需求 | T-S05 |
| PH-08 | 时钟起点 | media/CFR/drift 时钟自 D 起；B/C 不计入媒体时长、不产生虚假等待时长 | D 开始 | T-S09 |

所有期限是**协调器决策/反馈期限**，不是 D3D/spawn/消息泵/`Close`/驱动的抢占保证。B 表数值为技术提案（OPEN-3 技术关闭记录），正式评审可整表调整。

### 3.5 启动批次阶段流（A–D）

```text
阶段 A 准入（一次准入锁内；ST-03）:
  校验旧 epoch/票据（UI）或完整 intent 与当前权威快照（托盘/直接 Rust）
  → CONSUME plan/intent → StartingVideo → epoch++ 恰一次
  已消耗的尝试不可变：无"旧票据自行失效"复查
  消费终态：UI READY→NONE；托盘/直接 Rust 无票据，TICKET 保持 NONE/不变（无 CONSUMED）
  此阶段不建输出目录/不预留文件/不写 manifest/不 spawn/不激活音频
阶段 B 首帧屏障（ST-05）:
  全部路启动捕获（保留同一会话）→ 各路在首个可信精确原生几何上构造一次 FrozenVideoGeometry
  → 同一值转换出可读 NV12 种子 → 该路 B-ready
  全路屏障仅封缄候选（不重建/不再取整）
  PENDING 守卫（NAT-03）→ 失效/超时/种子转换失败 → 全局中止窗口回收，零记录/零探针产物
阶段 C 编码器精确预检（ST-06）:
  串行、EXACT（输出/FPS/生效码率/GOP/编码器/容器）元组去重；合成 raw NV12 → null 封装
  区分 选择不可用/选中参数拒绝/探测超时/启动 IO 四类 typed 结果；不静默换编码器
  D4 超时候选仅在确认清理完成且 C/全局剩余允许时推进；已选编码器的 EXACT 元组失败不切换
阶段 D 逐路逐输入握手（ST-07）:
  每路：视频管连接 → CFR 种子 = 同一会话 LATEST 有效帧，否则仍有效的 B 种子
  → a0 连接 + 激活采集/写侧（能立即供数）→ 才等待 a1 连接 → 逐输入重复
  禁止"全部音频先连接"式互等；media/CFR/drift 时钟自 D 起
  失败：owner 第一信号 = 全部资源停止，再观察全部（既有清理站点 route.rs:2322-2331/2521-2523/2554-2556 语义保持）
提交: §3.6 单一提交事务（ST-08）
```

### 3.6 单一提交事务与失败归属（OWN/ST-08/ST-09，F3 完整承接）

- **桌面锁序（一次事务）**：`ADMISSION → snapshot_lock → routes → 共享批次 loss gate`。
- **先备齐、后提交**：全部槽位/可失败发布数据 + 预留在提交前完成；临界区内复查**单调绝对 75s 死线、观察到的失效、共享 loss gate、准入状态、槽冲突**后，不可败地一次插入全部槽位并置 `Committed`；**过期 `D_READY` 拒绝提交是死线的独立事实——即使中止标志为假、协调器未被调度，也不伪报为未观察的 OS 源丢失**；禁止"先提交再做可失败插入"；临界区内无 I/O/事件/hook/join。
- **回执期限**：启动回执/返回期限**不等待被阻塞的原生调用**；未证实清理完成时以原错误 + `CleanupPending` 返回。
- **loss gate 线性化**：生产者成功把可信事实写入 gate 即失效成立；提交赢家之后观察到的失效为路由本地（不中止兄弟路、不移除槽位）。
- **所有权（OWN）**：
  - OWN-01 当前失败路由自第一笔预留起为所有者；先信号全部再观察全部；仅清自有；绝不删除外来/保留/收尾器待定路径；未知归属保留原错误 + 可回收物。
  - OWN-02 阶段资源界：B 无记录产物；C 可拥有探针 Child/临时物；D 起拥有记录目录/临时清单/Child/管道/音频；ST-08 提交前无最终媒体发布；C 拥有探针子进程 ⇒ "零新记录产物"不等于"零全部进程"。
  - OWN-03 Pending worker 永不做最终文件提交/槽位发布。
  - OWN-04 清理未证实释放前，冲突视频 Start 与 overlay Open 阻塞；纯音频保持旧规则；join 仅真实退出线程。
  - OWN-05 原生 teardown 顺序 = NAT-08。
  - OWN-06 应用自有分配 checked；诚实第三方边界（§3.2）。
  - OWN-07 终止事实门控发送器：episode 期限到期或 terminal loss（比例变化/目标丢失/低于冻结输出/恢复失败等）一经成立，CFR 发送器**不得再 ADMIT 新写**；已准入的合法写允许排空；普通 CFR 重复（零帧间隙）仅在非终止状态允许；该门控独立于原生 teardown 是否阻塞（capture-before-sender 停止顺序可保持）。**"成立"按单调截止判定：逻辑期限到期即成立，不依赖泵是否已返回写 terminal fact；发送器准入与可读成功接受共用该截止。**
- **后台作业保留（ST-09）**：既有启动后台作业保留 `PendingBatch`、CURRENT/PREVIOUS 批次、当前失败路、在途获取所有者、child/管道句柄，仅做**迟到清理**；无新守护进程/回收进程、无"全部干净"承诺、无驱动抢占承诺；`stop_all` = 信号 Pending abort → 既有活跃停止通知异步执行，无同步回收等待；子进程退出以自有 FFmpeg child 退出码/等待为证明，Job 对象是尽力而为，不发明树级保证。
- **入口同核**：Tauri 命令、托盘、直接 Rust 提交都走同一核心 gate → 有序 handles；直接 Rust 无假 UI/假桌面槽。

### 3.7 规范状态表（ST；唯一迁移权威；F1 核心）

> 每个 ST 行给出完整前置/守卫/线性化点/后置/所有者/副作用/期限/测试边。ADMISSION OCCUPANCY、PREVIEW TICKET、OVERLAY HOST OCCUPANCY（per-instance）、PUBLISHED PER-ROUTE LIFECYCLE 是四层独立事实；行内"后置"逐一写明涉及层的精确后置。**epoch 恰一次递增点：被承认的 Open（窗口 I/O 前）、被承认的 Start（ST-03）、生效的 Clear（ST-12）；被拒绝的 Open 零突变不递增；已知无实例创建失败不回退也不第二次递增。**

| ID | 前置（各层精确态） | 守卫 | 线性化点 | 后置（各层精确态） | Owner | 允许副作用 | 期限/失败 | 测试 |
|---|---|---|---|---|---|---|---|---|
| ST-00 | 宿主观察到 MAIN 页开始加载（`PageLoadEvent::Started`，F37；**宿主事件，非任何请求**；源码面观察，编译/运行 UNPROVEN） | 发生加载的 webview 即主窗 | 准入锁内发行新 `desktop_session_id` 并置为当前会话 | 旧会话 PENDING/READY → STALE；仅由该预览占用的准入（PREPARING/PLAN_READY）→ IDLE；已承认 Start 所有者、overlay 租约、cleanup 所有者、epoch、target_revision/draft、托盘配方与已发布路由**全部不变**；旧会话在途完成按 ST-01e 零突变；**任何请求绝不促进/安装/取代会话** | AppCommandsState（桌面准入） | 发行 desktop_session_id；旧预览票据退役 | 无（宿主事件） | T-A01 |
| ST-01 | ADMISSION=IDLE/PLAN_READY/PREPARING（无实际 Start/overlay/cleanup 所有者）；TICKET=NONE/PENDING/READY/STALE（**PENDING 仅由本行在 PREPARING 中创建；同 seq 严格更新可替换既有 PENDING**）；桌面请求 seq 严格更新 | **请求仅与当前桌面会话比较：`session_id` = 当前会话 → 正常处理；`session_id` ≠ 当前会话 → typed stale 零突变——后端不维护任何历史会话名单、无任何请求可促进/安装/取代会话（发行迁移 = ST-00 唯一定义），"当前 desktop_session_id"是唯一比较基准**；seq 严格更新；epoch/target/settings 匹配；**tier 变化属完整本地编辑：UI 先 seq++ 再发 prepare**；不替换任何实际所有者；**新票据绑定当前 desktop_session_id/request_seq/target_revision/settings_revision/expected_epoch；任一后续变化使该票据 STALE** | 准入锁内注册最新不可变 FULL intent、票据置 PENDING、同会话内被其替换的 PENDING 失效（跨会话票据退役归 ST-00） | ADMISSION=PREPARING；TICKET=PENDING（绑定当前会话/seq/修订与 tier）；OVERLAY 不变；无捕获/输出 | AppCommandsState（桌面准入） | 仅预览测量；被替换 PENDING 失效 | PH-01 | T-A01 |
| ST-01a | PREPARING/PLAN_READY，或该请求已完成（IDLE）；同 seq 同字节等价 FULL intent 重试 | 同会话同 seq 同 intent；在途 → 幂等返回；**已完成（现 IDLE/NONE）或已过期 → typed 过期/stale（ERR-01；已过期用 ERR-02）、零突变、不重测、不续期、无新票据（新结果需新 seq）** | 准入锁幂等查找 | 全层不变；幂等返回已登记 pending/结果；不重测、不新修订 | AppCommandsState | 无 | PH-01 | T-A01 |
| ST-01b | 任意准入态；同 seq 异 intent 或更低 seq | 同 seq 异 intent → typed 冲突；低 seq → typed 过期 | 准入锁比较 | 全层不变；无票据突变 | AppCommandsState | 无 | PH-01 | T-A01 |
| ST-01c | PREPARING；当前会话+seq+版本的完成到达 | 完成仍匹配**当前**会话/seq/全部版本，且该 PENDING **属于当前会话并仍为当前**（未被更高 seq/Open/Clear 取代）；**请求已过 PH-01 期限 → 按 ST-01e 废弃完成裁决：typed expired 给调用方、零突变、不安装、不退役、不续期；票据保持至授权命令（ST-03/ST-12/ST-14 或更高 seq ST-01）归一化** | 准入锁内安装 plan | ADMISSION=PLAN_READY；TICKET=READY；OVERLAY 不变；plan 绑定 `draft_version` | AppCommandsState | 仅安装可选 plan | PH-01 | T-A01 |
| ST-01d | PREPARING；当前会话请求完成但任一行结果非 ready（pending/unavailable/unsupported/too_small/error；有序行结果如实返回） | 当前请求完成为 typed 行级结果；**请求已过 PH-01 期限 → 同按 ST-01e 废弃完成（typed expired、零突变）**；**只有全部行 ready 才产生 plan 与票据（ST-01c）**；**pending 行（E_MEASUREMENT_PENDING）的重试 = 显式重测 → 新 seq 的新 ST-01 请求（不续旧票据、不自动重发）** | 准入锁完成 | ADMISSION=IDLE；TICKET=NONE；行状态保留展示（同批多行各自原因可见） | AppCommandsState | 行状态更新 | PH-01 | T-A01 |
| ST-01e | PREPARING（PENDING）或 PLAN_READY（READY）；当前票据 TTL 到期（PH-01）/当前请求过期，或非当前会话/旧 seq/旧版本/被 Open/Clear 失效后的迟到完成（**成功或 typed 失败；含被 Open/Clear 失效后的迟到 prepare 完成**） | **查询零突变：`get_region_state` 等读取不改任何层**；**过期票据的退役仅由改变准入所有权的事件或命令执行**（ST-00 发行轮换（宿主事件）、ST-03 消费其要消费的、ST-12 清除其要替换的、ST-14 托盘退役当前会话占用准入的过期票据）——该退役是命令的声明效果，该命令不再同时声称零突变；命令被拒时在归一化之后零突变（PENDING 与 READY 均适用，**READY 过期不得滞留 PLAN_READY 阻塞托盘**）；非当前会话/旧 seq/旧版本完成对任何当前状态零影响 | 准入锁当前身份比较 | **过期当前票据 → ADMISSION=IDLE、TICKET=STALE**（PREPARING 与 PLAN_READY 同一退役语义，仅经上述命令）；**迟到/废弃完成 → 全层零突变（ADMISSION/TICKET/OVERLAY/epoch/target_revision/draft 全不变），无论当前处于 IDLE、PREPARING、PLAN_READY、STARTING_VIDEO、CLEANUP_PENDING，还是 Open/overlay 活动或 Clear 之后**；不触碰任何实际 Start/overlay/cleanup 所有者；**绝不把被 Open/Clear 失效的预览恢复为 PENDING/READY，绝不覆盖更新的 PREPARING/PLAN_READY** | AppCommandsState | 无（对迟到完成）；过期票据仅状态退役 | PH-01 | T-A01 |
| ST-02 | 设置更新与 Start 竞争 | 磁盘写成功先行，再原子内存发布 + settings_revision++ + plan 失效；**成功发布时若有 PLAN_READY 的旧 READY 计划 → 该计划失效并退役；在途 PENDING 绑定旧 settings_revision → 其完成不可安装**（设置发布后旧在途请求不能安装；重试须用**新 seq**（ST-01）或到达 PH-01 有界 TTL 边）；磁盘失败内存不变；磁盘 I/O 期间不持状态锁 | 磁盘成功后的原子内存发布 | 新设置修订；**旧 READY 计划失效 → ADMISSION=IDLE、TICKET=STALE（不滞留 PLAN_READY）**；在途 PENDING 完成按 ST-01c 版本比较不可安装（不改变当前占用；**PREPARING 保持至 TTL 经 ST-01e 退役或被新 seq 请求替换**）；STARTING_VIDEO/CLEANUP_PENDING/活动覆盖层等实际所有者不受设置更新影响；**磁盘失败 → 全层不变** | SettingsState/准入 | 设置文件写 + 内存交换 | 无固定期限 | T-A02 |
| ST-03 | **UI**：PLAN_READY + 当前会话+seq+版本的 READY 票据；**托盘/直接 Rust**：完整不可变 `ValidatedBatchIntent`（核心无 session/seq 字段）+ 当前权威 target/settings/区域证明；无实际冲突所有者 | 同一准入锁校验；**消费精确 plan/intent：UI READY→NONE；托盘/直接 Rust 无票据，TICKET 保持 NONE/不变**；UI plan 同时固定 `draft_version` 与 `DesktopCommitContext`（由命令层注入；供 ST-08 提交序消费），**且 plan.draft_version 必须等于当前权威草稿版本（草稿编辑已 seq++ 使 plan 失效；否则 typed stale）**，托盘/直接 Rust 无草稿上下文；**公开路由 ID 于本行授予准入时分配（API-06 唯一定义）**；取 StartingVideo 核心许可；两变体汇入同一许可/锁 | 准入锁内 consume/admit；**托盘变体与 ST-14 最终活动路由检查同一短临界区线性化（ADMISSION→routes 锁序下持路由发布锁，先于任何捕获/管道 I/O 释放；见 ST-14）** | ADMISSION=STARTING_VIDEO；**UI TICKET=NONE（消费终态；不存在 CONSUMED）**；**非 UI TICKET=NONE/不变（若此前 STALE 则保持 STALE）**；不可变尝试 + 同一核心许可 + 固定 `draft_version`；**epoch++ 恰一次**；无输出目录/预留/manifest/Child/音频/探针 | StartCoordinator（桌面经 AppCommandsState 准入面；直接 Rust 经协调器自有准入） | 仅 epoch 与票据态；固定提交上下文 | PH-01/PH-02；typed 过期 | T-A07、T-A09、T-S06 |
| ST-04 | **Open**：无实际 Start/overlay/cleanup 所有者（ADMISSION=IDLE，或仅预览 PREPARING/PLAN_READY） | `expected_epoch` 匹配且无实际所有者；busy/有所有者 → 拒绝 | 准入锁内注册 `OverlayRef` + 创建尝试记录（**窗口 I/O 之前**）；若仅预览态：原子置 TICKET=STALE、失效在途预览请求；随后 **epoch++ 恰一次** | 被承认 → OVERLAY=OPENING→OPEN_IDLE；ADMISSION=**IDLE**（预览事实清除：TICKET=STALE、无 PENDING/READY 票据，迟到 prepare 完成不可恢复，ST-01e）；拒绝/busy → **全层零突变**（无 epoch、无可用 idle_epoch 发布）；已知无实例创建失败 → typed failure、尝试记录关闭、无 epoch 回退/无第二次递增、ADMISSION=IDLE、OVERLAY=CLOSED；**Open 被拒或已证实未创建实例 → 未形成租约（UI 本地等待门按 ST-15(i) 立即结束并保留旧选区，T-J02）**；未知部分实例 → 尝试记录保留为所有者直至同实例销毁证明，冲突 Open/Start 阻塞（ST-15）；**OPENING/OPEN_IDLE 的非请求销毁由 ST-11 提交恰一个 typed 失败 outcome 并解除实例租约**；**迟到的 Open 完成仅在其 ref 仍为当前且同实例未销毁时应用；取消/销毁/替换后到达 → 全层零突变，绝不复活实例** | AppCommandsState + 宿主窗口 | 注册后才做窗口创建；尝试记录域清理 | typed failure/same-state ref | T-A04、T-A06、T-A07 |
| ST-05 | STARTING_VIDEO；B | 各路同会话启动捕获；首可信精确原生几何 → 构造一次 `FrozenVideoGeometry` → 同一值产生可读 NV12 种子 → 该路 B-ready；屏障仅封缄；屏障前无输出目录/名称预留/manifest/记录 Child/音频激活/探针；任一路失效/超时/**种子转换失败** → 整批中止，**零记录/零探针产物** | 各路可信几何 + 可读 NV12 种子；屏障封缄 | STARTING_VIDEO + B_READY；每路一份冻结几何 + 有效种子；C 未探 | StartCoordinator | 捕获会话/候选几何/readback | PH-03/PH-02；转换失败零产物 | T-S01、T-S06、T-S07 |
| ST-06 | STARTING_VIDEO + B_READY；C | 串行 EXACT 生产 NV12 元组去重探测；合成 NV12→null 封装；无用户媒体/输出目录；非阻塞 feeder；选择不可用/选中参数拒绝/探测超时/启动 IO 四类分离；不换编码器；D4 超时候选仅在确认清理后且剩余预算允许时推进 | 探测结果接受（C_READY/C_PROBED） | STARTING_VIDEO + C_READY；逐元组探测证据；D 未就绪 | StartCoordinator | 探针 Child/管道/临时物 | PH-04/PH-02 | T-S08 |
| ST-07 | STARTING_VIDEO + C_READY；D | 每路同一会话+冻结几何：视频管连接 + CFR 供数能力（同会话 LATEST 有效帧，否则仍有效 B 种子）；a0 连接+激活先于等 a1；逐输入重复；全路握手先于 commit；media/CFR/drift 时钟自 D 起 | 全路/全输入握手就绪（D_READY） | STARTING_VIDEO + D_READY；资源由 pending batch 拥有 | StartCoordinator | 输出目录/临时 manifest/Child/管道/音频（自首笔获取起） | PH-05/PH-06/PH-02 | T-S09 |
| ST-08 | STARTING_VIDEO + D_READY；commit 尝试 | 单一共享批次 gate 做 Pending→Committed/Aborted；锁序 ADMISSION→snapshot_lock→routes→loss gate；临界区内复查**单调绝对 75s 死线、观察失效、loss gate、准入态、槽冲突**后不可败插入全部槽位；**过期 D_READY 即使 abort=false/协调器未调度也拒绝**；无 I/O/事件/hook/join；直接 Rust 走同一 gate/intent，不插假桌面槽；桌面序列化快照不得在停止后发布过期录制；**成功提交的单一提交序（同一事务/既有锁序内，全部不可败）**：(1) 原子插入全部路由槽位——**所有路由插入（含纯音频）在同一路由发布锁上排序；该锁不跨捕获/管道 I/O 持有**；(2) 记录最后成功托盘配方 = 本批精确有序 intent/区域配方/配方 revision；(3) **按 plan 绑定的 `draft_version` 比较并消费 EXACTLY 该版本桌面草稿**（上下文取自**已接受的服务端 plan**，§3.8 生命周期定义；仅当权威草稿版本仍等于该版本才清除/标记 consumed；**版本不符仅跳过消费，绝不回滚已提交路由**；存在更新版本则保留、**绝不删除更新选择**；托盘/直接 Rust 无草稿步骤）；(4) **才释放/减少启动准入租约**。**配方只在此提交序内写入；任何迟到/异步配方回调不得写配方；提交被拒/失败/回滚 → 配方与草稿均零突变** | 不可败槽位插入 + Committed | 全部路由槽位原子提交；**托盘配方=本批（仅成功提交序写入）**；**桌面草稿按 `draft_version` CAS 消费（更新版本保留）**；**ADMISSION=IDLE（启动准入租约最后释放）**；**TICKET=NONE（UI/无票据）；若非 UI 此前为 STALE 则保持 STALE（ST-03 不变语义）**；已发布路由进入各自 PUBLISHED PER-ROUTE LIFECYCLE（LIVE 等），不占用准入；被拒 → Aborted 走 ST-09，配方/草稿不变 | StartCoordinator + App state | 槽位插入；同一提交序写配方/消费草稿；锁外发布 | PH-02；过期即拒绝 | T-S06、T-A09 |
| ST-09 | Pending batch 失败或 `stop_all` | 首失败信号：全部资源停止→单一全局 2s 窗口观察全部（poll ≤25ms；可在 75s 后；不计启动时间）；死线到期即永久撤销 commit 资格，迟到完成仅清理；回执不等待阻塞原生调用；启动后台作业保留 CURRENT/PREVIOUS/当前失败路/在途获取所有者/句柄，仅迟到清理；无守护进程/全干净/抢占承诺；join 仅真实退出；**清理证据二分：2s 窗口内全部观察完成 = 释放已证明；否则 = 清理未证** | 失败事实/abort 信号 | **立即清理已证 → ADMISSION=IDLE（仅当释放已证明）**；**清理未证 → ADMISSION=CLEANUP_PENDING（原错误保留），直至迟到清理完成证明确认后再 → IDLE**；**TICKET=NONE；若非 UI 此前为 STALE 则保持 STALE（与 ST-03 终态一致，无回退）**；**托盘配方/桌面草稿零突变（本批未成功提交）**；任何路径均无最终媒体发布；原错误保留且只报告一次 | 启动作业/协调器 | 停止/观察/自有清理 | PH-06；不按路重置 | T-S07、T-S10 |
| ST-10 | COMMITTED/LIVE 路由失效 | NAT-04/05/06/07 裁决：`E_SOURCE_ASPECT_CHANGED` / `E_SOURCE_TOO_SMALL_FOR_FROZEN_OUTPUT` / `CAPTURE_RECOVERY_FAILED` / **`E_TARGET_LOST`（区域运行期）** / 既有更严格捕获失效；仅停该路；**终止事实（episode 期限到期或 terminal loss）优先于迟到的可读完成：即使 readback 在期限前开始、期限后完成且帧可读，也不解除期限/不重置幕次/不恢复发布；终止后发送器不得再 ADMIT 新 CFR 写；已准入合法写可排空；普通 CFR 重复仅限非终止零帧间隙** | 首个成功写入的丢失事实（terminal fact） | 该路 STOPPING/FINALIZED（typed 原因）；兄弟路 LIVE；已发布槽位保留；发送器不再接受新准入 | 路由 worker/finalizer | 路由本地停止/收尾；不新增发送器准入 | 运行期；如实收尾；held teardown 下同样成立 | T-S03、T-S04、T-S05 |
| ST-11 | OVERLAY=OPENING/OPEN_IDLE/CONFIRM_PENDING/CANCELLING；规范结果待决（无 outcome）；**`SAVE_PERMIT_LIVE` 不在本行**（其决策归 ST-12b，销毁只记录） | **入口迁移**：OPEN_IDLE + 有效 confirm → CONFIRM_PENDING（矩形/代次/ref 校验通过后才可提交）；CONFIRM_PENDING + 同 ref 重试保持 CONFIRM_PENDING、校验通过后提交（仍恰一 outcome）；OPEN_IDLE/OPENING + 有效 cancel → CANCELLING；两路径同代次恰一胜者。**校验失败/无效或过期 ref → 零突变 + typed 可见错误（不提交 outcome，实例保持原态，同 ref 可重试）**。**非请求销毁**：同实例在 OPENING/OPEN_IDLE（无 outcome）被 Destroyed → **恰一个 typed 失败 outcome（ERR-21）**、无 draft/target 变更、该实例租约即告解除；CONFIRM_PENDING/CANCELLING 中同实例销毁先于决定同样提交 typed 失败 outcome；**`SAVE_PERMIT_LIVE` 中同实例销毁只记录 Destroyed 事实，不提交 outcome、不提前覆盖保存许可结果、不解除租约**。确认/取消竞争在当前代次恰一胜者；**仅 accepted outcome** 应用权威 draft region + target_revision++（并由后端保留区域确认绑定/配方，§3.10 点 6）；cancelled/failed 不变；**许可释放 ⇔ outcome 已应用（后端）∧ 同一 instance 确认 Destroyed（两事实任意顺序等价）**；UI 本地解锁仅按 ST-15 三分支（唯一定义，本行不另设条件）；无 ACK API；UI 崩溃/重载不阻塞后端；托盘/后端不得用过期计划 | 后端 outcome 提交 | 恰一个规范 outcome，或校验失败保持覆盖层打开/零突变；两事实齐才释放；**ADMISSION/TICKET 不变**（准入租约只在 Start/Open/Clear 转移）；**OPEN_IDLE→CONFIRM_PENDING→OUTCOME_APPLIED→CLOSING→CLOSED；OPEN_IDLE→CANCELLING→OUTCOME_APPLIED→CLOSING→CLOSED；非请求销毁→OUTCOME_APPLIED→CLOSED** | AppCommandsState | draft region/target revision；实例租约跟踪 | 无期限；关闭失败 typed | T-A03、T-A04、T-J03 |
| ST-12 | **Clear（仅清除）**：区域目标存在、**无实际覆盖层所有者**（无 OPENING/OPEN_IDLE/CONFIRM_PENDING/SAVE_PERMIT_LIVE/CANCELLING/CLOSING/OUTCOME_APPLIED 实例——未释放的 CLOSING 租约同样阻止）、无实际 Start/cleanup 所有者（ADMISSION=IDLE 或仅预览 PREPARING/PLAN_READY） | `expected_epoch/target_revision/region_id` 全部匹配；**覆盖层是被承认的实际所有者期间 Clear 拒绝：零突变，直至 outcome ∧ 同实例销毁** | 准入锁内清除裁决 | 生效 Clear → 仅移除区域目标（保留其他目标/设置）、**若有被失效的 PENDING/READY 预览票据或已为 STALE 则 TICKET=STALE；仅当无任何票据/预览事实则 TICKET=NONE**（不得同时声称 STALE 与 NONE）、失效在途预览请求、**epoch++ 恰一次** + target_revision 推进（此后 Open 以旧 expected_epoch 拒绝）、ADMISSION=IDLE；被拒绝 → 全层零突变；旧事件不恢复已清除目标、不替换新请求 | AppCommandsState | draft/region/target revision；无文件删除 | typed stale/error | T-A08、T-J04 |
| ST-12a | **绑定覆盖层取消**：OVERLAY=OPENING/OPEN_IDLE/CONFIRM_PENDING/CANCELLING 且收到 `cancel_region_overlay {ref}` | ref 匹配当前代次/实例；取消 vs 确认恰一胜者；**无效/过期 ref → 零突变 + typed 错误**；**对仅存已注册部分创建尝试（Open 副作用不明、无 OPENING/OPEN_IDLE 实例，ST-04）的 cancel → typed 错误、零突变、无 cancelled outcome（清理路径归 ST-13）**；**OVERLAY=SAVE_PERMIT_LIVE 的取消不抢占保存许可（typed 拒绝 + 零突变；决策归 ST-12b）**；取消先被接受 → 迟到确认不交付；确认已提交 → 迟到取消不撤销；**同 ref 重试幂等，不产生第二个 outcome** | 当前代次仲裁 | OVERLAY=CANCELLING → 恰一个 cancelled outcome（无 draft/target 变更）→ OUTCOME_APPLIED→CLOSING→CLOSED；许可释放按 outcome ∧ 同实例销毁；ADMISSION/TICKET 不变 | AppCommandsState/宿主 | 关闭自有实例；无通用 close | typed stale/error | T-A03、T-A04、T-J01 |
| ST-12b | **截图保存许可**：绑定覆盖层实例处于 OPEN_IDLE（截图模式，无待决决策）；同 ref/实例有效 | **许可发放是唯一线性化点**：发放前取消可胜出；发放瞬间 → `SAVE_PERMIT_LIVE`，**THAT save 唯一拥有待决决策**；第二个保存或取消 → typed 拒绝 + 零突变（不抢占、不产生第二 decision）；同实例 Destroyed 在许可存续期间**只记录事实**，不提交 outcome、不提前覆盖许可结果；许可只在同 ref/实例有效 | 保存许可发放/结果提交 | **成功 → 恰一个 accepted outcome（截图已保存）**：**outcome 已提交 ∧ 销毁已证实 → CLOSED（释放实例租约）；outcome 已提交但销毁未证实 → CLOSING——同一注册尝试可走 ST-13 关闭/证明重试直至销毁；若许可期间同实例已销毁，则 outcome 后直接 CLOSED（不再产生 CLOSING）**。**失败：同实例可识别 且 show+set_focus 恢复成功 → 恢复判定在结算锁内与许可期间已记录的同实例销毁事实一并评估：销毁已证 → 恰一个 typed 失败 outcome → CLOSED、不重新武装；未证 → 许可结束、无 outcome、回 OPEN_IDLE 重新武装 retry/cancel；恢复失败或实例身份丢失 → 不重新武装：恰一个 typed 失败 outcome，销毁已证实 → 直接 CLOSED，未证实 → CLOSING（ST-13 重试）**。**销毁证明是同一实例上的事实（尝试记录），不是第二套可独立修改的状态**；迟到 Open 完成不得复活本实例；两路径 ADMISSION/TICKET 不变 | AppCommandsState/宿主 | 截图写文件（成功）；恢复同实例（失败且存活）；记录 Destroyed 事实 | typed 可见失败；无期限承诺 | T-A10、T-A03、T-A04、T-J05 |
| ST-13 | OVERLAY=CLOSING，**或已注册创建尝试的部分实例（Open 副作用不明、尚无可交互实例；尝试记录仍为所有者）**，或未知调用方无可执行模式 | 关闭失败结果不变；同 ref `retry_close_region_overlay` 是该部分实例的清理路径（幂等、不产生新 outcome；**失败的 Open 不创建任何 RegionOutcome**——失败已按 ST-04 返回；重试失败不改状态：仍为所有者、仍阻塞；同实例销毁证明处尝试记录关闭、所有者释放）；事件丢失以权威 `get_region_state` 恢复；**销毁证明始终拿不到 → 保持受阻并显示可见关闭失败；不按超时或尝试次数自动释放；唯一出口是主窗 `retry_close_region_overlay` 重试关闭**；**提示文案以冻结设计稿为准，设计稿未覆盖该情形处记为设计同步缺口（本文不发明文案）**；**迟到 Open 完成不得复活已取消/已销毁实例（零突变）**；未知上下文仅可 GET 重试；可信主窗查当前 ref 后精确 cancel/retry-close；部分创建的未知实例由**已注册创建尝试记录**清理，不做 label 猜测、无范围通用 close | 同 ref 关闭/重试或权威读 | 结果不变 + 关闭阶段；或恢复的规范状态 | AppCommandsState/宿主 | 关闭/重试自有实例；无通用 close 绕过 | 无期限；可见关闭失败 | T-A04、T-A05 |
| ST-14 | **无活动已发布路由**（既有 `has_active_routes()` 行为，`commands.rs:1107-1109`）**且核心准入可用 = ADMISSION=IDLE**（准入租约空闲；无实际 Start/overlay/cleanup 所有者；不含 PREPARING/PLAN_READY 预览占用）；**TICKET=NONE/STALE（无 PENDING/READY）**；托盘重放请求 | **若观察到 TICKET=READY/PENDING 已过 PH-01 TTL，先按 ST-01e 在同一准入锁内原子退役（ADMISSION=IDLE、TICKET=STALE；迟到旧完成零突变），再按本行守卫判定；过期票据不得阻塞托盘或泄漏准入**；校验**最后一次成功整批配方**：有序逐路 config/identity、逐路 output_dir/FPS/cursor、音频 mode/endpoints、区域匹配最后有效确认配方，并以**当前权威 target/settings 快照**重校验；**不以 ADMISSION=IDLE 单独作为守卫（必须同时无活动已发布路由）**；有活动已发布路由 → typed 拒绝（既有 `E_ALREADY_RECORDING` 语义）；无 UI 票据/伪造 UI 会话（核心 intent 无 session/seq）；区域/当前设置不符 → **整批拒绝**，不剔除区域路启动其余；清除/替换使旧配方失效；**配方 revision 是重放身份：同一 revision 重试幂等，旧 revision 不复用；无活动路由守卫 + 配方 revision 快照 + ADMISSION=IDLE 必须在 ST-03 同一准入锁内复查，期间配方被清除/替换/新成功提交 → typed 整批拒绝零突变**；**托盘最终活动路由检查与 STARTING_VIDEO 准入在同一短临界区线性化：既有 ADMISSION→routes 锁序下持路由发布锁，任何路由插入（含纯音频）不可能落在检查与准入之间；该锁先于任何捕获/管道 I/O 释放，此后发布的音频按既有规则、不追溯使准入失效**；UI 草稿消耗 ≠ 用户清除 | 整批配方校验（与 ST-03 同锁复查；在同一准入锁内先退役当前会话占用准入的过期票据——ST-01e 许可的命令路径） | 重放批次（进 ST-03 同核路径）或 typed 整批拒绝（**拒绝在按 ST-01e 完成授权退役之后零突变——归一化规则 ST-01e**）；**成功提交后仅在 ST-08 同一提交序更新最后成功配方；重载不恢复已消费草稿、不删除更新选择；UI 草稿消耗不改变托盘配方** | AppCommandsState/托盘 | 读配方直到同核启动；成功提交序写配方 | 同 PH 门 | T-A09、T-A12 |
| ST-15 | 任意准入/覆盖层态；任何视频 start/open/clear 入口 | 全部视频入口互斥：UI IPC start（票据消费）、托盘/直接 Rust（无 UI 票据，同一核心许可）、含视频的 `start_audio_route`、截图覆盖层启动；纯音频保持旧规则。仅预览态的有效 Open/Clear 原子失效预览票据与在途完成（后置见 ST-04/ST-12）；busy/实际 Start/overlay/cleanup 态 → 零突变拒绝；**UI 本地等待门（唯一定义，三分支）**：自同步入口（第一次 await 前）起——**(i)** 自身 Open 被拒或证实未创建实例（ST-04）→ 该次尝试本地等待立即结束、保留旧选区、不等销毁事件（其余受阻按另一所有者规则，如 Start 在途）；**(ii)** 自身 Open 被承认 → 等待权威 outcome 已应用且同一实例证实销毁（事件仅 HINT；`get_region_state` 权威；若该 Open 以副作用不明失败则无 outcome——改等待同一尝试的同实例销毁证实，清理路径 ST-13）；**(iii)** 被取代 → 严格更新一代已获承认（ST-04 前置即证明旧租约已随其 outcome 应用释放）→ UI 按权威状态应用规范草稿并跟随新租约，不等旧历史 outcome；`STARTING_VIDEO` 与未证实清理阻塞 overlay Open 与一切 Start（**Start 在途时第二次 Start → `STARTING_VIDEO` typed 拒绝且零副作用；第一次 Start 的成功经权威路由快照显示、不恢复票据，其迟到成功或失败都不改写较新编辑**）；活动覆盖层（含 `SAVE_PERMIT_LIVE` 与未释放的 CLOSING 租约）作为实际所有者期间阻塞冲突 Open/Start/Clear；同实例销毁后 Clear 仅在无实际 Start/cleanup 所有者且全匹配守卫成立时允许；**绑定实例取消走 ST-12a、截图保存许可走 ST-12b，不共享 Clear 后置**；无右键/空白点击/失焦/全局 Esc 取消 | 同步入口/准入锁 | 允许（进 ST-03/ST-04/ST-12/ST-12a/ST-12b）或零突变拒绝 | UI + AppCommandsState | 准入前无副作用 | PH-01/PH-02/PH-06 | T-J06、T-A06、T-A07、T-A08、T-J01 |

**后端释放与 UI 解锁（引用）**：后端释放 ⇔ outcome ∧ 同一 instance Destroyed（ST-11 唯一定义；`SAVE_PERMIT_LIVE` 期间销毁只记录，结果归 ST-12b）；UI 本地解锁三分支 = ST-15 唯一定义；无 ACK API。

### 3.8 覆盖层单一结果路径与 API 面（API-08/09）

- **OverlayRef** = `{ request_id, generation, instance_id }`——录制与截图共用；创建尝试记录先于窗口 I/O 注册。
- 命令面（旧命令名仅可作带 ref 别名；**禁止无范围通用 close 绕过**）：

```text
open_region_overlay { mode, request_id, expected_epoch }
  → { ref, attempt_id, phase } | typed failure（副作用不明时附可查询 same-state ref）
get_region_context()                      // 宿主解析实际调用窗实例
  → { ref, mode, phase, geometry, creation_attempt }   // unknown → 无可执行模式
get_region_state()                        // 仅主窗权威
  → { desktop_session_id, target_revision, draft_version, draft_region, draft_consumed,
      current_or_last: { ref, outcome, close_phase },
      creation_attempt: Option<CreationAttempt>, idle_epoch? }
  // desktop_session_id = 当前会话（MAIN 页经本权威读回获知自身身份；发行迁移 = ST-00；该返回形状仅此处定义）
  // 只返回未消费的当前草稿；按精确 draft_version 成功消费后返回 None（不恢复已消费草稿）；
  // 若已有更新选择则返回更新版本，绝不删除更新选择；历史 current_or_last.outcome
  // 既不恢复也不清除较新草稿；事件为 HINT 读回，非权威
  // 草稿/修订生命周期唯一定义：见本节"草稿与修订生命周期"
confirm_region_record    { ref, rect }    // 行为以 ST-11 为准：有效 → OPEN_IDLE→CONFIRM_PENDING；校验失败 → 零突变、无 outcome、覆盖层保持、typed 可见错误、可重试
take_region_screenshot   { ref, rect }    // 行为以 ST-12b 为准：许可发放=唯一线性化点；许可后该保存单一决策；销毁只记录；恢复成功才重武装；outcome∧销毁两事实齐才释放
cancel_region_overlay    { ref }           // 有效 → OPENING/OPEN_IDLE/CONFIRM_PENDING→CANCELLING；无效/过期 ref → 零突变 typed 错误
retry_close_region_overlay { ref }        // 同代次幂等，不产生新 outcome
clear_region { expected_epoch, target_revision, region_id }   // 仅无实际覆盖层所有者；ST-12 精确前置/后置
```

- 打开失败无窗口副作用 → 清理待定请求；副作用不明 → typed failure 附 same-state ref，先清理再定结果；关闭失败 → 结果不变 + 同代次重试；事件丢失 → 主窗以 `get_region_state()` 权威恢复（读回最后结果，非持久历史）。
- **未知覆盖层上下文**：只能重试 GET；可信主窗查询当前 ref 后做**精确** cancel/retry-close；部分创建的未知实例由已注册创建尝试记录清理——不做仅凭 label 的猜测。
- **三路分离**：`clear_region` 只清除无实际覆盖层所有者的区域目标；`cancel_region_overlay` 只取消绑定实例；截图保存许可只在 `take_region_screenshot` 的同一实例内转移，**发放后该次保存唯一拥有待决决策**。三者不共享后置状态（ST-12/ST-12a/ST-12b）。
- **草稿与修订生命周期（唯一定义；ST-11/ST-12/ST-03/ST-08/API-05/06 与 get_region_state 注释均引用本条）**：`target_revision` ≡ `draft_version`（**同一计数的两个名字，恒同步推进，不保留等价双计数**）：仅两个事件推进——**接受的确认/替换（ST-11）与生效 Clear（ST-12）**各 +1 并置 `draft_consumed=false`（新未消费草稿；Clear 为空草稿）；cancel/failed/被拒 Open 零推进。`draft_consumed` 仅在 ST-08 提交序按精确版本 CAS 消费成功时置 true。`DesktopCommitContext { draft_version }` 由命令层取自**已接受的服务端 plan**（ST-01c 安装、ST-03 校验版本相等），**绝不取客户端回显值**（API-06）。**诚实边界（Start 在途）**：ST-03 相等检查后、`STARTING_VIDEO` 期间不存在任何版本推进事件（推进仅 ST-11/ST-12，均被 ST-15 排除）——ST-08 的版本比较因此是消费定义本身，不构成第二失效路径；Start 在途期间的编辑是本地 seq++，不存在服务端版本失配的可达生产序列。
- 区域矩形数据流（负原点，保留）：desktop 签名矩形 → 显示器绑定校验 → 帧内 `start = desktop − origin`（加宽有符号校验）→ 终点界同宽有符号校验 → 无符号 `buffer_crop` 前再验。

### 3.9 运行期监视与停止（NAT 集成）

```text
泵: 元数据先读 → 正值变化几何即闩锁（即使 readback 随后失败仍保留失效）
   ├─ 同比例、仍 ≥ 冻结输出、需修复 → NAT-06 恢复幕次（同一会话）
   ├─ 同比例、任一轴 < 冻结输出 → NAT-05 停路（区域严格守卫先行）
   └─ 比例变化 → 同步闩锁 E_SOURCE_ASPECT_CHANGED（先于原生 end）→ 撤销发布 → 停采集
worker: end + join 后重读通知（F3 首因闩锁）
route: 既有 stopping hook / CFR / audio EOF / finalizer / route-monitor 链路交付 stop_notice
      → 仅停该路；合法已排队写可排空；非法帧永不转换/编码；原因贯穿 finalized/failed
区域额外（更严格，M18 保持）: 全帧任意正尺寸变化/拓扑/原点/crop 越界 → 停路保留原因；
      严格绑定/full-geometry 守卫先于通用比例分类，也先于 below-output 分类；
      运行期失效码 = E_TARGET_LOST（F33 现状码名）；RESELECT 不是运行期原因
畸形帧/不可读/非正 ContentSize: 不是比例证据（启动=未就绪；运行=不发布；不开启/不延长幕次）
零尺寸/最小化: 既有跳过不出帧契约保持
发送器准入: terminal loss/deadline 成立后不再 ADMIT 新 CFR 写；已准入合法写排空；
      普通 CFR 重复仅限非终止零帧间隙；与原生 teardown 是否阻塞无关（OWN-07）；
      **deadline 与可读成功接受共用同一单调截止；held readback 跨越到期时，释放 readback 前先按截止拒绝新准入**
提交前失效: 经 §3.6 loss gate → 启动失败；提交后失效: 路由本地
```

### 3.10 物理显示器证明与捕获选择器（BIND-03/BIND-04；F4 修正）

**查询、初始绑定与比较是三个契约（修正 F32 的错误折叠与 F4 的初始主语）**：

1. **枚举（sr-enum，原始事实）**：`sr_enum::monitors::query_physical_monitors() -> Result<PhysicalMonitorSnapshot, QueryError>`。`QueryError` = **整体枚举失败**（每-entry DEVMODE 失败是该 entry 的 `LookupFailed`，不是 `QueryError`；**绝不**表示目标丢失）；`PhysicalMonitorSnapshot { snapshot_id, entries: Vec<PhysicalMonitorEntry> }`，**合法快照的 entries 可以为空**。**每个 entry 的每个证明字段（GDI 名/稳定路径/DEVMODE）必须携带三态事实：`ProofField<T> = Present(T) | VerifiedAbsent | LookupFailed(LookupError)`——"查询成功且确认不存在" ≠ "查询失败"；sr-enum 只产事实，不派生 missing/validity。**（现状 `monitors.rs:232-282`：`source_device_name` 失败即 `continue`、`target_device_name` 失败返回 `(None,None)`——本行消除该三结果混淆。）** **不存在**返回"相对某目标的 ConfirmedMissing"的零参查询——ConfirmedMissing 只能由校验器在"保留的期望绑定 + 有效快照"上派生。现有 `list_monitors`/`MonitorEntry` 为旧截图/UI 面保留（不破坏）；现 `query_display_targets()` 把 DisplayConfig 错误折叠为 `Vec::new()`（F32），本契约迁移为 typed error。**每 entry 的设备名/路径查找失败（`LookupFailed`）属于 proof 失败（fail closed），不得折叠为"path missing 却成功"。**
2. **初始绑定入口（不是校验器）**：`bind_initial_monitor(selection: MonitorSelection, snapshot: &PhysicalMonitorSnapshot) -> Result<MonitorBinding, BindingError>`；`selection` = 用户/宿主**当前选择的枚举条目身份**（`MonitorSelection { snapshot_id, hmonitor }`，由宿主把 UI 选择解析为当前快照中的具体条目；**不是序数 `from_index`，也不是 `expected=None`**）；要求同一条目 + 唯一非空 GDI + DEVMODE 物理原点/尺寸成功 + 可选稳定路径；**可选路径为 `Present` 或 `VerifiedAbsent` 时均可用（缺路径仅在其余证明有效时允许）；任一证明字段为 `LookupFailed` → fail closed**；证明不足/歧义/仅 rcMonitor/查询失败 → **fail closed**（ERR-05）；**禁止 `check_monitor_binding(None)` 作为初始选择。**
3. **比较校验器（只比较已保留绑定）**：`check_monitor_binding(expected: &MonitorBinding, snapshot: &PhysicalMonitorSnapshot) -> Result<BindingCheck, Indeterminate>`（**无 `Option` 参数；签名与派生以 API-02 为唯一定义**），派生并执行以下动作：
   - `Matched`：prepare/start 放行；运行期继续；
   - `Changed`：prepare/start 拒绝（区域 → `E_REGION_RESELECT_REQUIRED`，非区域 → `E_TARGET_BINDING_AMBIGUOUS`）；运行期路由本地 `E_TARGET_LOST` + 正常收尾；**含显示器重排：同一保留身份在新快照中映射到不同条目/GDI/路径 → Changed，绝不按序数匹配**；
   - `Ambiguous`：证明不再唯一 → fail closed：prepare/start 拒绝（ERR-05/ERR-22）；运行期路由本地 `E_TARGET_LOST`；
   - `ConfirmedMissing`：**仅按 API-02 两条件成立**（完整枚举成功 ∧ 保留条目不在快照中——含合法空快照；或先前存在的稳定路径被确认消失）；prepare/start 拒绝（区域 ERR-22，非区域 ERR-05）；运行期 `E_TARGET_LOST`；
   - **`Indeterminate`/每 entry 的 `LookupFailed`/查询 `QueryError` 永不派生上述四态**：运行期是噪声（继续录制，不凭此停路）；prepare/start 以查询失败 fail-closed 拒绝（沿用 ERR-05）。
4. **每 entry 的 proof 三结果**：设备名/路径/DEVMODE 的 `LookupFailed`、DEVMODE 失败、GDI 名不唯一或仅 rcMonitor 均为 **invalid proof / fail closed**；**`LookupFailed` 绝不折叠为 `VerifiedAbsent`**；**绝不**产生"path missing 但成功"的结论。只有 API-02 定义的两种缺失才派生 `ConfirmedMissing`（完整枚举成功且保留条目不在快照——含合法空快照；或先前存在的稳定路径被确认消失）；**阻止识别/区分条目的查找失败（`LookupFailed`/`Indeterminate`）保持诊断，永不等于缺失**。
5. **expected 所有权与代次**：期望绑定由**准入/尝试所有者**在初始入口 `bind_initial_monitor` 创建并保留——prepare/start 校验时由管线校验器消费；区域父显示器绑定与确认区域/配方一起保存在尝试/运行期 watch 中；绑定代次随目标/区域替换或清除推进；**先前存在的可选路径后来缺失或歧义 → fail closed**（运行期派生 ConfirmedMissing/Ambiguous → 失效；prepare/start → RESELECT/拒绝）。**保留的 `MonitorBinding` 与捕获侧投影 `CaptureMonitorBinding` 成对保留：运行期校验器用保留绑定对有效快照重新派生，捕获侧只用该投影做本地比较。**
6. **区域确认绑定保留**：**桌面在区域确认提交时由后端捕获并保留** `{confirmed physical rect, MonitorBinding, snapshot_id}` 到确认配方；prepare/start 只消费该保留绑定，**不得从旧 `display_device` 字符串重建绑定**；**直接 Rust 协调器无桌面确认存储：start 时自行 `bind_initial_monitor(selection, snapshot)` 并把 `{MonitorBinding, signed desktop rect, checked RegionCrop, snapshot_id}` 保留在自己的尝试/`RegionWatch` 中，证明所有权不依赖桌面层**；区域严格守卫（绑定/拓扑/原点/全帧/crop）**先于通用比例分类，也先于 below-output 分类**。
7. **运行期噪声豁免（保持 F33 现状语义并类型化）**：查询 `Err` 或噪声本身不是失效，录制继续；仅"有效快照 + 期望身份确认缺失（ConfirmedMissing）"、`Ambiguous`/`Changed`，或严格正的全帧几何/拓扑/原点/crop 失效才是失效。
8. **捕获选择器（sr-capture 本地投影）**：`CaptureMonitorBinding { hmonitor_raw, physical_origin_x/y, physical_width/height, opaque_identity }` 是 monitor 与 region **同一规范类型**；必须携带 HMONITOR 裸 token + 物理原点/尺寸 + 不透明身份。**两处现有序数入口替换**：`start_monitor_stream`（wgc.rs:256-268）与 `start_region_stream`（wgc.rs:289-311）的 `Monitor::from_index(index+1)` 全部替换为绑定选择：`Monitor::from_raw_hmonitor(binding.hmonitor_raw)`（锁定源 monitor.rs:415-427 公开 const 构造器）→ 经 `TryInto` 消费为 `interop.CreateForMonitor(HMONITOR(raw))`（monitor.rs:440-450）。**F34 为源码面观察，仅证明绑定选择在锁定公开面上有写法出处；编译/运行 UNPROVEN，不构成"今天能编译"声明，不新增依赖。** **sr-capture 只消费本地 `CaptureMonitorBinding` 投影并与保留绑定配对；不 import sr-enum、不派生 `ConfirmedMissing`/`Ambiguous`。**
9. **`probe.rs` 诊断处置**：`probe_wgc` **不以 `Monitor 0` 序数作为证明**；先经 `bind_initial_monitor` 选择一个独立验证的绑定（例如唯一 primary 且其余证明有效），再以捕获选择器试激活；不可用/拒绝/失败分别报 typed diagnostic，**不冒充用户预览、不作为 Start 预览证据、不形成第二套选择算法**；诊断失败不等于源丢失。
10. **消费者清单（迁移审计面）**：`src-tauri/src/commands.rs::list_targets`、`src-tauri/src/region.rs`（覆盖层/选区/确认配方）、`crates/sr-pipeline/src/route.rs::resolve_region`/`RegionWatch`（F33）、`crates/sr-pipeline/src/probe.rs`（点 9）、`tests/sr-itests/tests/enum_targets.rs`、`region_video.rs`、`render_endpoints.rs`、`shot.rs`；暂停的 `src-tauri/tests/region_border_windows.rs` 仅记编译影响。

### 3.11 三入口同核与许可/校验输入所有权（BIND-01；F1 核心）

- **桌面关联信息只属于桌面层**：`session_id`/`request_seq` 是**桌面 IPC 关联信息**（UI 请求相关性/幂等/回显比较用）。**核心 `ValidatedBatchIntent` 不含这两个字段，也不含任何 MAIN 渲染会话前提**——旧 SDD 该要求被本版明确废除。
- **UI 入口**：桌面适配层持有 desktop session + seq + 预览票据 + expected_epoch + 桌面 revision；每次完整本地编辑在**第一次 await 之前**同步递增 seq 并清除本地票据/确认态；经适配层取得核心许可；在应用行状态/错误/Start 可用性**之前**，把 prepare 响应与发起时捕获且当前仍有效的会话+seq 比较（API-05 回显；F2）；**成功与 typed 失败信封都回显 API-05 唯一定义的三元组（`desktop_session_id + request_seq + draft_version`），先比较再应用**。UI 本地门禁不是对恶意 IPC 的安全边界（如实标注）。
- **桌面会话身份入口**：**主窗页面开始加载 → 后端发行新 desktop session 身份（发行迁移 = ST-00 唯一定义）**。入口机制引用 F37：锁定 tauri 2.12.4 `Builder::on_page_load`（`app.rs:1846-1854`）/`WebviewWindowBuilder::on_page_load`（`webview_window.rs:421`）的 `PageLoadEvent::Started`。**标注为源码面观察（F37），编译/运行 UNPROVEN**；重载时该钩子是否如期触发、以及与在途命令的真实先后，属**运行期门，本文档评审不为其作保**。
- **托盘入口**：以**最后一次成功整批配方** + **当前权威快照**重校验（ST-14）；守卫 = **无活动已发布路由**（既有 `has_active_routes()`）**且核心准入可用（ADMISSION=IDLE）**，不以 `ADMISSION=IDLE` 单独判定；无伪造 UI 票据、无伪造会话。
- **直接 Rust 入口**：调用方构造完整逐路 intent + 当前 target/settings 证明后，直接调用**同一核心校验/许可/B-C-D/死线/单次 commit**；无 renderer/Tauri 渲染层、无 `AppCommandsState`、无虚拟桌面 slot、无 MAIN session（真实无头调用方先例 = F26 `sync.rs:96-110,1145+` 公共包装协议消费）；**区域路无桌面确认存储：协调器自行 `bind_initial_monitor`、保留 rect/proof（§3.10 第 6 条）并由同一核心校验器消费**。
- **所有权命名**：
  - **核心许可（StartingVideo 准入租约）**：由 `StartCoordinator` 在唯一准入锁内签发/持有；桌面入口经 `AppCommandsState` 准入面取得**同一**许可；直接 Rust 由其协调器实例直接取得同一许可。
  - **校验输入**：target/settings 权威快照与 revision 由后端拥有（桌面 = `AppCommandsState`；托盘/直接 Rust = 协调器自有状态存储）；预览票据、`draft_version` 与桌面草稿仅桌面适配层拥有；**`NoticeBinding` 由命令层（桌面）或协调器（托盘/直接 Rust）构造并保留所有权，不是 JS 线字段（API-05/14）**；期望显示器绑定由准入/尝试所有者经 `bind_initial_monitor` 创建保留（§3.10 第 2/5 条）；区域确认配方（含精确物理证明/绑定）由后端确认存储拥有，prepare 不从 `display_device` 重建；**直接 Rust 协调器自持绑定/rect/proof**。
- **路由容量规则（保持现状语义）**：一次准入锁内至多一个 StartingVideo；同一桌面选择同一时刻最多一张票据、单调发放；覆盖层单实例互斥（同代次恰一活动请求）；批次全成功或回滚；多路并发、逐路独立计算；纯音频入口保持既有含义与豁免。
- **公共包装与调用方清单（无遗留绕过）**：
  - F25：`route.rs:660-811` 全部公共包装（`start_route`/`start_route_with_options`/`start_audio_route`/`start_routes`/`start_routes_with_encoder`/`start_routes_with_options`/`..._and_rate`/`..._rate_and_container`/`..._rate_container_and_privacy`）→ 全部收敛到同一核心协调器；旧签名去留由授权 TDD 同步决定，**不得保留绕过计划的客户端权威尺寸入口**。
  - F26：真实无头调用方 `tests/sr-itests/tests/sync.rs:96-110,1145+`（`start_audio_route_ok` 等包装）——迁移后仍经同一核心。
  - F27：桌面命令 `commands.rs:941-977`（`start_routes` 命令 + `start_routes_impl`）与托盘 `commands.rs:1104-1116`（`start_from_tray`）——同一实现、同一核心。
  - F28/F29：UI `app.js:853-887` + `api.js:109-120`——两段式 + 回显比较接线。
  - 探测 `probe.rs` 能力调用保持独立诊断：先经 `bind_initial_monitor` 选择独立验证的绑定再试激活，typed 诊断失败；不冒充用户预览、不作为 Start 预览证据、不接管旧画布路径。

### 3.12 数据模型（API）与错误（ERR）

**API 字段清单（每个 DTO 恰一份字段清单；行为在 ST/NAT/GEO/BIND/OWN）**：

| ID | DTO/命令 | 规范字段 | 权威/派生 | 错误 | 测试 |
|---|---|---|---|---|---|
| API-01 | `ResolutionTier` | `Original`, `Cap3840`, `Cap2560`, `Cap1920`, `Cap1280`；默认 `Original` | GEO-01；跨路共享、逐路计算；无 `canvas_limits` 过滤/隐藏上限 | E_RESOLUTION_UNSUPPORTED | T-G01 |
| API-02 | `PhysicalMonitorSnapshot` / `QueryError` / `MonitorSelection` / `MonitorBinding` / `BindingError` / `CaptureMonitorBinding` / `BindingCheck` | 查询：`Result<PhysicalMonitorSnapshot, QueryError>`；`Snapshot { snapshot_id, entries: Vec<PhysicalMonitorEntry> }`（合法空 entries 允许）；`Entry { hmonitor:u64(仅相等比较), gdi_device_name:ProofField<String>, device_path:ProofField<String>, physical_geometry:ProofField<DevModePhysical> }`，**权威物理原点/尺寸仅存在于 `Present`；现状 `monitors.rs:172-195` 的 rcMonitor 回退为非证明观察，不进入证明比较**，**`ProofField<T> = Present(T) / VerifiedAbsent / LookupFailed(LookupError)`——三结果：取得 / 查询成功且确认不存在 / 查询失败；`LookupFailed` 绝不等于 `VerifiedAbsent`**。**初始入口**：`bind_initial_monitor(selection: MonitorSelection, &Snapshot) -> Result<MonitorBinding, BindingError>`；`MonitorSelection = { snapshot_id, hmonitor }`（宿主把当前用户选择解析为快照条目；非序数）；`BindingError` = fail-closed 诊断（proof 不足/歧义/lookup 失败 → ERR-05）。**比较器**：`check_monitor_binding(&MonitorBinding, &Snapshot) -> Result<BindingCheck, Indeterminate>`（已保留绑定，无 `Option`）；`BindingCheck = Matched/Changed/Ambiguous/ConfirmedMissing`；`Indeterminate` 定义见本格"优先级规则"（诊断，永不等于缺失）：prepare/start fail-closed 拒绝，运行期不凭此停路。捕获投影：`CaptureMonitorBinding { hmonitor_raw, physical_origin_x/y, physical_width/height, opaque_identity }`（monitor+region 同一类型，与保留绑定成对） | BIND-03/04/§3.10；查询错误/LookupFailed 永不派生 missing；**禁止 `check_monitor_binding(None)` 作初始选择**；初始证明不足 fail-closed；每-entry 名/路径 lookup 失败=proof 失败（不折叠为 path missing）；显示器重排→Changed（不按序数）；**优先级规则：任何可能影响期望绑定裁决的 `LookupFailed`（含候选条目无法识别/区分）→ `Indeterminate`；Matched/Changed/Ambiguous/ConfirmedMissing 仅在无影响裁决的 lookup 失败时派生；`Indeterminate` 精确定义 = 有效快照中期望条目无法识别或区分（快照级失败是 `QueryError`，永不进入比较器）；ConfirmedMissing 仅当：完整枚举成功（= 枚举成功 ∧ 无影响裁决的 lookup 失败）∧ 保留条目不在快照中（合法空快照 qualifies；不在不存在的条目上虚构字段）或先前存在的稳定路径被确认消失**；管线为生产校验器所有者；capture 无 sr-enum 依赖 | E_TARGET_BINDING_AMBIGUOUS、E_REGION_RESELECT_REQUIRED | T-G05（S）、T-S02 |
| API-03 | `RouteIntent` | `{ route_id, target:TargetIntent, video:{ fps, cursor, quality, region_options:Option }, audio:{ mode, sources:Vec }, output_dir }` —— **`route_id` = Prepare 行的客户端行关联键（非公开路由 ID；公开 ID 于 ST-03 分配，API-06 唯一定义）**；**每路**保留 target/音频 mode+endpoints/输出目录/FPS/光标/画质/区域选项；**区域 target 携带快照绑定选择器 `MonitorSelection {snapshot_id, hmonitor}`（宿主把当前选择解析为具体条目；`display_device` 仅旧字段），不携带序数** | BIND-06、API-12；UI 共享控件在提交前展开进各路；区域/裁剪/显示器证明由服务端重校验，不信任客户端 | E_STALE_PLAN、E_DUPLICATE_INTENT_CONFLICT、E_REGION_RESELECT_REQUIRED | T-A01、T-A12 |
| API-04 | `SettingsSnapshot` | `settings_revision, encoder, container, sample_rate, keep_segments, include_window_title_in_filename`；**仅设置字段，不提供共享 `tier`，也不提供 `NoticeBinding`** | ST-02；prepare 时捕获一次，仅当前者安装；`tier`/`draft_version` 由 API-05 线请求携带；`NoticeBinding` 由命令层注入（API-14） | E_STALE_PLAN | T-A02 |
| API-05 | `PrepareRequestWire` / `PrepareCommandRequest`（桌面）/ `PreparedVideoBatch` | **桌面 IPC 线请求 `PrepareRequestWire`（可序列化到 JS）**：`desktop_session_id, request_seq, draft_version, tier:ResolutionTier, ordered_intents:Vec<RouteIntent>, target_revision, settings_revision, expected_epoch`——**不含 `NoticeBinding`/任何原生回调**（`tier` 来自共享档位选择 API-01）。**命令层 enrich 后的 `PrepareCommandRequest` = 线请求 + `notice_binding:NoticeBinding`（命令层注入并保留所有权，API-14）；核心只接收由命令层校验导出的 `ValidatedBatchIntent`（API-12：无 session/seq/draft_version，其 `notice_binding` 即命令层注入的同一绑定）——enrich 后的整形态止于桌面适配层（原生交接唯一定义 API-14）**。**回显规则（唯一定义）：Prepare 与 Start 信封都回显同一三元组 `desktop_session_id + request_seq + draft_version`（**对每个已解码请求非空**），先比较再应用成功或 typed 失败**；成功另回显 `plan_id, intent_revision, target_revision, settings_revision, expected_epoch, ticket_state, rows:Vec<PreparePlanRow>, settings_snapshot`；失败回显同一三元组与可得的其余服务端元数据 `plan_id/intent_revision/target_revision/settings_revision/expected_epoch`（**服务端尚未生成时可为 `null`**）并携带 typed error。Row：`{ route_id, route, preview_source:Option, preview_output:Option, status, error:Option }`，`status` 枚举 = ST-01d 行结果集（pending/ready/unavailable/unsupported/too_small/error；唯一定义 ST-01d，此处仅引用）。**行结果信封（唯一定义）：对当前已解码请求，`rows` 恒有序且在场；plan 字段与 `ticket_state` 仅当全部行 ready 时在场，否则为 `null` 且 `ticket_state=NONE`**。预览是暂定 `Item.Size`，Start 前无真实捕获；**任一行非 ready → 无可用 plan、ADMISSION=IDLE、TICKET=NONE（ST-01d）** | BIND-01、ST-01、§3.11 UI 入口（回显先比较后应用 = UI 交付边界）；票据/plan 绑定见 ST-01；线请求无原生 notice（双形态见 API-14） | E_MEASUREMENT_UNAVAILABLE、E_MEASUREMENT_PENDING、E_RESOLUTION_UNSUPPORTED、E_REGION_OUTPUT_TOO_SMALL | T-A01、T-J06、T-S02、T-G01 |
| API-06 | `StartRoutesRequest` / `StartOutcome` | 桌面变体：桌面关联字段 + `plan_id/intent_revision/target_revision/settings_revision/expected_epoch/draft_version`，命令层从**已接受的服务端 plan** 派生 **`DesktopCommitContext { draft_version }`**（§3.8 生命周期；绝不取客户端回显值；无原生 notice；成功与 typed 失败回执都回显 API-05 唯一定义的三元组）；托盘/直接 Rust 变体：完整不可变 `ValidatedBatchIntent`（无 UI 票据/无 session/seq/无桌面草稿）。Outcome：有序 `route_ids`、逐路 typed 失败、逐路观察尺寸、`cleanup:CleanupPhase`。**公开路由 ID 于 ST-03 授予准入时分配（现有单调分配，`commands.rs:598`），按 intent 顺序与核心路由一一绑定，先于任何捕获启动；`Outcome.route_ids` 与 `LossFact.route_id`（API-13）读同一映射；失败批次已用 ID 不复用；直接 Rust 使用核心路由 ID；这是 `Outcome.route_ids` 与 `LossFact.route_id` 中唯一 ID 形态（API-03 `route_id` 为行关联键，不出现在其中）**。**Start 比较规则**：plan.draft_version 必须等于当前权威草稿版本（ST-03，否则 typed stale）；启动回执（成功或 typed 失败）按 API-05 回显规则先比较三元组再应用，迟到回执不覆盖较新编辑（在途编辑为本地 seq++；STARTING_VIDEO 无权威版本推进事件——§3.8 诚实边界；UI 边界 T-J06） | ST-03/08/09；无客户端权威输出尺寸；UI/托盘/直接 Rust 一个核心许可；**桌面提交上下文只用于 ST-08 单一提交序的草稿 CAS，不进入核心 `ValidatedBatchIntent`** | E_STALE_PLAN、E_TICKET_EXPIRED、E_CLEANUP_PENDING | T-A07、T-A09、T-S06 |
| API-07 | `FrozenVideoGeometry` | `source_width/height`（区域为裁后源）、`output_width/height`、`tier`、`orientation`；私有构造器 + 只读投影 | GEO-02；转换器与 `VideoPipeSpec` 消费同一值；无二次取整 | E_RESOLUTION_UNSUPPORTED | T-G07（S 目标） |
| API-08 | `OverlayRef` / `RegionOutcome` / `RegionState` / `CreationAttempt` | Ref：`{ request_id, generation, instance_id }`。Attempt：`{ attempt_id, host_registered_before_io, known_no_instance, partial_instance_owned_until_destroyed }`。Outcome：不可变 `accepted/rejected/cancelled/failed` + `draft_region:Option` + `target_revision`。State：见 §3.8（phase 含 `SAVE_PERMIT_LIVE`） | BIND-05/ST-04/11/12/12a/12b/13；事件 HINT；outcome 与同实例销毁任意顺序；**截图保存许可发放后该次保存单一决策（ST-12b）** | E_OVERLAY_CONTEXT_UNKNOWN、E_OVERLAY_CLOSE_FAILED、E_OVERLAY_CLOSED_BEFORE_OUTCOME | T-A03、T-A04、T-J03 |
| API-09 | 覆盖层命令 | 见 §3.8 命令面 | ST-04/11/12/12a/12b/13；旧名仅带 ref 别名；无通用 close；无 ACK；Clear 允许于仅预览态并原子失效票据 | E_STALE_PLAN、E_OVERLAY_CONTEXT_UNKNOWN、E_OVERLAY_CLOSE_FAILED、E_OVERLAY_CLOSED_BEFORE_OUTCOME、E_REGION_RESELECT_REQUIRED | T-A04、T-A08、T-J03、T-J04、T-J05 |
| API-10 | `PreparingStream` / `PendingBatch` / `ReadyBatch` | `PreparingStream { readiness, control }`；readiness = 精确原生几何 + 该几何候选 `FrozenVideoGeometry` + **该几何产生的可读 NV12 种子**；control = 同一保留会话。`PendingBatch { routes, batch_loss_gate, owned_resources }`；`ReadyBatch { ready_routes, per_route_frozen_geometry, seeds, owned_resources }` | ST-05/06/07/08；OWN-02；屏障前转换失败零记录/探针产物 | E_START_FAILED、E_ENCODER_SELECTION_UNAVAILABLE、E_CLEANUP_PENDING | T-S01、T-S06、T-S09 |
| API-11 | `RecoveryEpisode` | `{ deadline:Instant, recreates_in_episode:u8, candidates:[Option<PositiveDimension>;2], current_candidate, phase, failure:Option }` | NAT-06/PH-07；每幕次计数、固定尺寸；不导出为 UI 状态机 | CAPTURE_RECOVERY_FAILED | T-S05 |
| API-12 | `ValidatedSource` / `ValidatedRouteIntent` / `ValidatedBatchIntent` | `ValidatedSource` = `Window` 身份；`Monitor` = `CaptureMonitorBinding`（本地投影，自上游物理证明校验）；`Region` = 父显示器 `MonitorBinding` + 有符号 desktop rect + checked `RegionCrop`（**桌面确认时后端保留绑定，不从 `display_device` 重建；直接 Rust 协调器自持绑定/rect/proof，不依赖桌面确认存储**）。`ValidatedRouteIntent` 保留每路全部字段。`ValidatedBatchIntent { ordered_routes, tier, notice_binding:NoticeBinding, settings_snapshot }`——**无 `session_id`/`request_seq`/`draft_version`、无客户端输出尺寸、无 MAIN 会话前提**；`notice_binding` 为命令层/协调器注入后形态（原生交接唯一定义见 API-14）；`DesktopCommitContext` 在桌面提交事务外层；B 阶段才逐路构造 `FrozenVideoGeometry` | BIND-01/02/03/04/06；ST-03/05；核心校验器只消费保留绑定/投影 | E_TARGET_BINDING_AMBIGUOUS、E_STALE_PLAN、E_REGION_RESELECT_REQUIRED | T-A01、T-G05（S）、T-S11 |
| API-13 | `VideoOptions` / `LossSink` | `VideoOptions { tier, fps, cursor, quality, region_options }`；`LossSink: Arc<dyn Fn(LossFact) + Send + Sync>`，**`LossFact { route_id, endpoint:Option<String>, code, detail }`（逐路关联；route_id = API-06 同一映射的公开 ID；批次级 `{code,detail}` 不足以识别受影响路）** | **签名为本行定义**；NAT-01/02/07、API-14；丢失写入是事实非 UI 事件；**sink 位于共享 loss gate 下游（gate 线性化后才通知；sink 失败不回写 gate/不改变停止判定）**；现状 `StopNotice { code, endpoint, detail }`（`route.rs:311-340,628-637`）已有 endpoint，`route_id` 为逐路关联补充 | E_SOURCE_ASPECT_CHANGED、E_TARGET_LOST | T-S03、T-G06 |
| API-14 | `NoticeBinding` | `{ sink: LossSink }`——**稳定绑定所有权**：命令层（桌面）或协调器（托盘/直接 Rust）在 prepare 请求时构造并保留；同一 plan/attempt 的重试复用同一绑定；提交后绑定随路由生命周期存续并携逐路关联（`route_id`/endpoint）；**不序列化到 JS**（桌面命令层 enrich 后随 prepare 传入核心）；**桌面 `session_id/request_seq/draft_version` 止于桌面适配层、不进入核心（API-05/12 引用本行）**；**原生交接唯一定义：命令层 enrich 后的 `PrepareCommandRequest` 与核心接收的 `ValidatedBatchIntent.notice_binding` 为同一绑定** | NAT-07、ST-03/08、API-13；核心只经该绑定交付**逐路可识别**的停止通知；**sink 在 loss gate 下游**；**与既有 UI 录制通知确认（`recording_notice_ack`）是不同机制**：后者仅是 UI 告知确认，不承载停止通知 | E_STALE_PLAN（绑定/所有者不符） | T-A01、T-A12、T-S03 |

**错误表（ERR；区域错误语义分离在 ERR-13/ERR-22）**：

| ID | typed 错误 | 条件 | 核心引用 | 测试 |
|---|---|---|---|---|
| ERR-01 | `E_STALE_PLAN` | 会话/seq/revision/epoch 不符或旧票据 | ST-01/03、BIND-01 | T-A01、T-A07 |
| ERR-02 | `E_TICKET_EXPIRED` | 30s ADMISSION TTL 过期 | PH-01 | T-A07 |
| ERR-03 | `E_DUPLICATE_INTENT_CONFLICT` | 同 seq 异完整 intent | BIND-01 | T-A01 |
| ERR-04 | `E_MEASUREMENT_UNAVAILABLE` | **失配后非收敛**：已有失配观察，当前身份仍有效但预览 `Item.Size` 尚未收敛到观察值；不循环旧票据、不发 Start 前捕获 | NAT-03、BIND-06 | T-S02、T-G05 |
| ERR-04a | `E_MEASUREMENT_PENDING` | **普通首次测量尚不可用**：身份有效、无既有失配观察，初始 `Item.Size` 尚未收敛/暂不可读 → 行状态 `pending` + typed pending，可重试，不拒绝；与 ERR-04（失配后非收敛）、`E_STALE_PLAN`/`E_REGION_RESELECT_REQUIRED`（ERR-01/ERR-22，身份失效/过期）构成三个互斥 typed 结果 | NAT-03、BIND-06 | T-S02、T-G05 |
| ERR-05 | `E_TARGET_BINDING_AMBIGUOUS` | **初始绑定** entry 证明不足/歧义/仅 rcMonitor/查询失败（fail closed）；**每-entry 名/路径 `LookupFailed` = proof 失败，绝不折叠为 `VerifiedAbsent`**；保留期望的路径/条目 `VerifiedAbsent` 或歧义；不含运行期查询噪声 | BIND-03、§3.10 | T-G05（S） |
| ERR-06 | `E_RESOLUTION_UNSUPPORTED` | 几何：输出轴 <2、输出 > 源、档位无效 | GEO-01/02 | T-G01 |
| ERR-07 | `E_REGION_SELECTION_TOO_SMALL` | 已确认选区物理轴 <64（P1 前半；保留选区） | GEO-04 | T-G04、T-J06 |
| ERR-08 | `E_REGION_OUTPUT_TOO_SMALL` | 量化输出轴 <64（P1 后半；**拒绝该档、保留选区、不自动改档**） | GEO-04 | T-G04、T-J06 |
| ERR-09 | `E_ENCODER_SELECTION_UNAVAILABLE` | 无编码器选择可满足请求（`E_ENCODER_UNAVAILABLE` 仅作其兼容别名） | ST-06 | T-S08 |
| ERR-10 | `E_SOURCE_ASPECT_CHANGED` | 已提交正比例变化；Surface 前闩锁；路由本地停止 | NAT-04/07 | T-S03、T-L2-03 |
| ERR-11 | `E_SOURCE_TOO_SMALL_FOR_FROZEN_OUTPUT` | 已提交同比例源低于冻结输出（P2；不放大/不补边/不改文件尺寸；区域严格守卫先行） | NAT-05 | T-S04、T-L2-05 |
| ERR-12 | `CAPTURE_RECOVERY_FAILED` | 运行期幕次到期或第三个新候选需修复；仅撤销该路发布，正常收尾（P3） | NAT-06、PH-07 | T-S05、T-L2-06 |
| ERR-13 | `E_TARGET_LOST` | **运行期**确认目标丢失；含**已提交区域**全帧几何/拓扑/原点/crop 失效（既有生产码名，F33）；路由本地 + 正常收尾；兄弟路不受影响 | NAT-04/07、BIND-04、ST-10 | T-S03、T-A08 |
| ERR-14 | `E_CLEANUP_PENDING` | 资源未证实释放；原错误保留；Start/Open 阻塞 | ST-09、OWN-04 | T-S10、T-A06 |
| ERR-15 | `E_OVERLAY_CONTEXT_UNKNOWN` | 未知调用方宿主/实例；无可执行模式，仅 GET 重试 | ST-13、BIND-05 | T-A05、T-J05 |
| ERR-16 | `E_OVERLAY_CLOSE_FAILED` | 同结果关闭重试失败；结果不变 | ST-13 | T-A04 |
| ERR-17 | 既有路由错误 | `E_START_FAILED`、`E_CAPTURE_FAILED`、`E_FINALIZE_FAILED`、`E_CONSENT_DENIED`、`E_SIDECAR_EXIT`、`E_DISK_FULL`、`E_WAIT_TIMEOUT` 保持既有含义与脱敏 | 既有路由/命令 | 迁移检查 |
| ERR-18 | `E_ENCODER_PARAMETERS_REFUSED` | **已选中**编码器拒绝精确元组；不静默切换 | ST-06 | T-S08 |
| ERR-19 | `E_ENCODER_PROBE_TIMEOUT` | 探测子进程/元组探测超 8s/48s/全局预算 | ST-06、PH-04 | T-S08 |
| ERR-20 | `E_ENCODER_LAUNCH_IO` | 探测子进程 spawn/管道/IO 失败，与拒绝/超时分离 | ST-06、PH-04 | T-S08 |
| ERR-21 | `E_OVERLAY_CLOSED_BEFORE_OUTCOME` | 同实例在决定存在前销毁（分支与线性化归 ST-11 非请求销毁条款；**不适用 `SAVE_PERMIT_LIVE`——该情形销毁只记录、结果由 ST-12b 决定**）；提交一个 typed 失败 outcome、无 draft/target 变更；两事实齐后才释放 | ST-11、BIND-05 | T-A03 |
| ERR-22 | `E_REGION_RESELECT_REQUIRED` | **仅 prepare/start** 的区域绑定/几何/crop 不匹配 → 无 commit、要求重新框选；不自动重裁、不静默放宽、不复用旧票据；**永不作为已提交录制的运行期停路原因**（运行期用 ERR-13） | BIND-04、NAT-03、ST-03 | T-S02、T-A08、T-L2-04 |

## 4. 测试计划（REQ → 具名测试映射）

### 4.1 分层、授权与编译面

- **目标定义（唯一规范目标）**：
  - **G** = `crates/sr-capture/tests/video_geometry_009.rs`（几何/转换/泵协议 L1；窄化**真实状态注入**，非伪造捕获模型；无 sr-enum/生产校验器依赖）；
  - **S** = `crates/sr-pipeline/tests/video_start_009.rs`（核心 B/C/D、时钟、loss gate、**生产物理绑定校验器**（管线已链接 sr-enum）、生产构建器；L1 无 WGC/FFmpeg 子进程）；
  - **A** = `src-tauri/tests/video_admission_009.rs`（**链接正常 `screen_rec_lib`**，非 007 cfg(test) 面；无 `#[path]` 拷贝；经窄化真实协议接口注入 I/O）；
  - **J** = `tests/ui/source_aspect_region_009.test.cjs`（生产 JS 状态；无浏览器）；
  - **L2** = `tests/sr-itests/tests/source_aspect_region_009.rs`（**全部 `#[ignore]` 默认**，真实运行另行授权）。
- 历史上 G 前缀但 S 拥有的测试（`T-G05`、`T-G07`）为显式安排（生产链接原因），允许并如实标注。
- 测试调用**真实生产协议入口或窄化的真实状态注入点**；无复制模型/开发依赖；无仅测试可用的生产 helper。
- **未来命令合同**（本文未执行任何命令；目标选择即隔离，不连带编译 007 目标）：

| 范围 | 命令 | 授权/预期 |
|---|---|---|
| G | `cargo test --locked --offline -p sr-capture --test video_geometry_009` | 获批 TDD 内允许 |
| S | `cargo test --locked --offline -p sr-pipeline --test video_start_009` | 同上 |
| A | `cargo test --locked --offline -p screen-rec --test video_admission_009` | 目标隔离 |
| J | `node tests/ui/source_aspect_region_009.test.cjs` | 纯状态断言，无浏览器 |
| L2 编译面 | `cargo test --locked --offline -p sr-itests --test source_aspect_region_009` | `#[ignore]` 默认——普通执行不触发 L2 体 |
| L2 真实执行（显式授权） | `cargo test --locked --offline -p sr-itests --test source_aspect_region_009 -- --ignored --nocapture --test-threads=1` | 另行运行授权；既有 L2 旧目标按各自 `--test BASENAME -- --ignored --nocapture --test-threads=1` |
| 生产库 check | `cargo check --locked --offline -p screen-rec --lib` | 独立构建脚本、后续授权；与 cfg(test) 007 阻断面区分；本文不运行、不预断 |
| 007 阻断面 | `#[cfg(test)]` 单测相关编译/运行 | **保持 BLOCKED 不跑**；不修改；如实报告（87FA 未编译门；历史 42 errors = 旧 B94F） |
| 全工作区（汇合） | `cargo test --locked --offline --workspace`、`cargo fmt --all -- --check` | Implemented 前必需；被 007 阻断即 BLOCKED，不豁免、不局部验收 |

- 真实 WGC/编码器子进程/浏览器 E2E/实际录制：另行安全时段授权；未跑如实标 BLOCKED/unverified。**本候选不声称任何本地绿。**

### 4.2 规范测试映射（canonical 表；42 行）

目标唯一；canonical 测试恰一个目标；设计稿 §9.2 全部 37 个具名各恰一次别名归属（canonical 精确名代表自身，不计重复）；必要时保留配对覆盖（成对层不重复别名）。**实际计数（本候选计算值）：42 行 canonical = G 5 行、S 13 行、A 12 行、J 6 行、L2 6 行。**

| Canonical ID | 精确测试名 | 目标 | 别名（设计 §9.2 / 旧 SDD 名） | 核心 IDs | 断言边 |
|---|---|---|---|---|---|
| T-G01 | `unit_009_geometry_tier_projection_matrix` | G | `unit_009_long_edge_caps_are_downscale_only_all_modes`；`unit_009_mixed_targets_compute_independent_source_and_output`；`unit_009_small_source_reports_not_upscaled`；`unit_009_short_axis_quantization_is_strictly_under_two_px`；`unit_009_extreme_or_unsupported_size_rejects_without_min2` | GEO-01/02/05；API-01/07 | 全档位/方向/奇数/2×2/4000×2/3×2/1×N/0×N/65×65/3000×64 矩阵锚 |
| T-G02 | `unit_009_converter_full_extent_padding_geometry` | G | `unit_009_converter_preserves_full_extent_without_padding` | GEO-03、GEO-02 | 全范围、checked stride、padding、不同几何、YUV 容差、无黑 compose |
| T-G03 | `unit_009_controlled_allocation_failure_checked_copy` | G | `unit_009_controlled_allocation_failure_clean_error`；`unit_009_negative_one_px_or_overflow_rejected` | GEO-03、OWN-06 | 分配失败、负数/溢出、无部分输出、诚实第三方边界 |
| T-G04 | `unit_009_region_odd_crop_bounds_and_dual_minimum` | G | `unit_009_odd_crop_and_negative_origin_are_preserved`；`unit_009_region_binding_vs_crop_dimensions_separate` | GEO-04、BIND-04、API-02 | 65×65→64×64；3000×64 cap1280→1280×26 拒绝该档保留选区；精确奇数全裁剪；负原点；全帧 vs crop 分离 |
| T-G05 | `unit_009_monitor_binding_ambiguity_fails_closed` | **S** | （S 拥有：生产管线校验器；G 不持复制校验器） | BIND-03、API-02、§3.10 | 同枚举 entry（snapshot_id+hmonitor）/唯一 GDI/DEVMODE 物理/可选路径；三结果 Present/VerifiedAbsent/LookupFailed 齐备（LookupFailed ≠ VerifiedAbsent，不折叠为 path missing）；初始入口不接受 `expected=None`；每-entry lookup 失败：prepare/start fail-closed（ERR-05）、运行期不停路（Indeterminate）；重排→Changed（不按序数匹配）；**合法空快照+保留期望 ⇒ 条目级 ConfirmedMissing（不虚构字段）；权威路径消失→失效；仅枚举换序→Matched；查询失败→prepare/start 拒绝、运行继续**；比较器 `Result<BindingCheck, Indeterminate>` 四动作齐备（Indeterminate 拒绝启动、运行期不停路）；权威物理几何仅 `ProofField<DevModePhysical>`（rcMonitor 回退非证明）；本地投影；capture 无 sr-enum 依赖 |
| T-G06 | `unit_009_metadata_surface_failure_is_not_aspect_evidence` | G | `unit_009_zero_metadata_is_not_aspect_evidence` | NAT-01/02/08 | 元数据先于 Surface；空 vs 错误；零≠比例证据；坏 readback ≠ 丢失 |
| T-G07 | `unit_009_video_pipe_spec_consumes_frozen_geometry_verbatim` | **S** | （canonical 精确名；历史 G 前缀、S 拥有的生产构建器测试） | GEO-02、API-07 | `video_pipe_spec_from_frozen` 经正常管线入口消费精确冻结维度；无复制构建器/私绕过/测试构造器/新开发依赖；无二次取整 |
| T-S01 | `unit_009_start_first_content_size_identity_and_pending_guard` | S | `unit_009_first_content_size_beats_pool_size_before_sidecar`；`unit_009_missing_or_stale_source_geometry_blocks_start`；`unit_009_stale_identity_or_equal_output_wrong_source_rejects_batch`；`unit_009_preview_lag_converges_before_new_ticket` | NAT-01/03、ST-05、PH-03 | 精确全帧；输出相同源不同也拒；逐路冻结几何先于可读 NV12 种子；BGRA 种子非证明；种子转换失败零产物；屏障前无输出 |
| T-S02 | `unit_009_start_measurement_mismatch_requires_reconfirmation` | S | （canonical 精确名） | NAT-03、BIND-03/06、ERR-04/04a/22 | 失配记录当前身份/generation、保留观察值（桌面 seq 关联归 T-A01）；**ERR-04 三结果互斥（首测 pending / 失配后非收敛 / 身份失效或过期）**；仅当前身份有效且 Item.Size 收敛才判定具备发新票据资格（票据安装归 T-A01）；无 Start 前捕获/无限重规划（**本行只持核心身份/观察/资格；桌面 seq、票据安装与交付断言归 T-A01/T-J06**）；核心只消费保留绑定与投影、不从 `display_device` 重建（交接断言归 T-A12）；**Changed/Ambiguous/ConfirmedMissing 动作（ConfirmedMissing 仅 API-02 两条件）；LookupFailed/QueryError 运行期噪声、prepare/start 拒绝（ERR-05 fail-closed）**；区域绑定/full-geometry 守卫先于通用比例与 below-output 分类；绑定/全帧/crop 失配 → RESELECT |
| T-S03 | `unit_009_aspect_change_and_source_loss_route_only` | S | `unit_009_aspect_change_stops_only_affected_route_with_reason`；`unit_009_source_loss_precedes_pacer_and_survives_finalize_error`；`unit_009_positive_change_kept_despite_readback_fail` | NAT-04/07、ST-10、API-13/14 | 比例先于 Surface；丢失存活 readback；兄弟路继续；区域更严格；**终止事实后迟到可读帧不解除闩锁/不恢复发布；发送器不再 ADMIT 新 CFR 写、已准入写排空；held native teardown 下同样成立；区域严格守卫先于比例与 below-output 分类**；**LossFact 携带 `route_id`/endpoint：双路批次一路失效只识别该路、兄弟路继续；sink 在 loss gate 下游，sink 失败不回写 gate；核心边界断言在本行（`ValidatedBatchIntent` 无桌面字段；桌面实际发布 ID 断言归 T-A12）** |
| T-S04 | `unit_009_same_aspect_below_frozen_output_stops_route_only` | S | （P2 政策测试） | NAT-05、ST-10、ERR-11 | 不放大/不补边/不改文件尺寸；区域严格守卫先行；其他路继续 |
| T-S05 | `unit_009_runtime_resize_recovery_episode` | S | `unit_009_two_runtime_resize_episodes`；`unit_009_resize_candidate_a_b_a_not_recreated`；`unit_009_third_distinct_candidate_recovery_fails` | NAT-06、PH-07、API-11 | **L1 注入逻辑时钟于真实状态**：同会话两幕次独立重置；每幕次 max 2、每候选每幕次 1 次；A-B-A 不重复；第三新候选该幕次失败；3s 逻辑期限仅由匹配可读成功解除；无效帧不延期/不重置；**注入时钟 + held native teardown：期限到期后即使 readback 在到期前开始、到期后成功可读也不解除期限/不重置幕次**；**精确顺序：hold readback 跨越到期 → 在释放 readback 前尝试发送器准入 → 必须按同一单调截止拒绝（不等待 terminal fact 写入）→ 释放后迟到匹配可读结果不得恢复发布**；到期后发送器不再 ADMIT 新 CFR 写，已准入写排空；held teardown 期间判定仍成立；无墙钟/原生 Close 抢占声明 |
| T-S06 | `unit_009_batch_commit_loss_and_retained_slot` | S | `unit_009_batch_precommit_loss_rolls_back_postcommit_loss_is_isolated`；`unit_009_pending_worker_never_commits_final_file` | ST-08、OWN-02/03 | 提交前失效回滚、提交后路由本地；已发布槽保留；锁内复查单调绝对 75s/准入/loss gate/槽位；**过期 D_READY 即使 abort=false 且协调器未调度也拒绝**；不伪报 OS 丢失；**成功提交后启动租约→IDLE，已发布路由独立于准入层；核心提交序 = 槽位发布先于准入释放（桌面配方/草稿 CAS 断言归 T-A07/A09/A12；S 不持桌面模型）**；直接 Rust 同 gate |
| T-S07 | `unit_009_current_route_fails_at_each_acquisition_step_and_cleanup` | S | `unit_009_current_route_fails_at_each_acquisition_step` | ST-09、OWN-01/02/04/05、PH-06 | 每获取步失败；**屏障前 NV12 种子转换失败零记录/探针产物**；全停/全观察；迟到清理；join 实际退出 |
| T-S08 | `unit_009_encoder_probe_exact_tuple_and_no_switch` | S | `unit_009_encoder_probe_uses_exact_output_tuple` | ST-06、PH-04、ERR-09/18/19/20 | 精确生产元组、去重、8s/48s；四类结果分离；不切换；D4 超时仅在确认清理+剩余预算后推进 |
| T-S09 | `unit_009_start_output_a0_before_a1_and_clock_origin` | S | `per_input_a0_supply_before_a1`；`no_cfr_clocks_in_b_c` | ST-07、PH-05/08 | a0 供数先于等 a1；B/C 无媒体时钟；连接超时 |
| T-S10 | `unit_009_unresolved_cleanup_keeps_original_error` | S | （canonical 精确名） | ST-09、OWN-01/04、ERR-14 | **立即清理已证 → ADMISSION=IDLE；未证 → CLEANUP_PENDING 直至释放证明再 → IDLE**；原错误保留、不假称干净；启动作业保留 CURRENT/PREVIOUS/在途/迟到清理；无守护/抢占/全干净承诺 |
| T-S11 | `unit_009_direct_rust_region_audio_guard_same_core` | S | （无设计别名；按用户决定改为直接 Rust 区域音源守卫测试） | API-03/12、ST-03、`route.rs:1976-1981` | **直接 Rust（零桌面状态、核心 intent 无 session/seq/draft）**：区域 + **合法非空音源**经同一核心校验/许可；**区域 + 空音源被同一核心守卫拒绝（`RouteError::TargetInvalid`，`route.rs:1976-1981` 保持）**；**协调器自行 `bind_initial_monitor` 并把 `{MonitorBinding, signed rect, RegionCrop, snapshot_id}` 保留在尝试/`RegionWatch`，不依赖桌面确认存储**；**枚举三结果/Changed/ConfirmedMissing 由同一核心校验器消费（`route.rs:1647-1681` 保留证明消费）**；**不新增纯视频区域成功路径**；纯视频证明仍由既有 window/headless 路线（F26）覆盖；桌面零源拒绝保留（T-A12） |
| T-A01 | `unit_009_admission_seq_versions_and_duplicate_intent` | A | seq/version/重复策略；`unit_009_tray_replay_rechecks_confirmed_geometry` | BIND-01、ST-00/01/01a-e、API-03/05 | 同会话严格更新/三版本；响应倒序；**A 侧准入断言：PENDING 由 ST-01 创建并绑定会话/seq/修订，成功与失败信封回显关联字段（UI 交付丢弃归 T-J06）**；同 seq 同 intent 幂等；无计划完成后同 seq 重发 → typed 过期/stale 零突变、不重测不续期；全部 ready 的完成恰在 PH-01 截止时刻到达 → typed expired、不安装、零突变；无计划信封 = 有序行、plan 字段 null、ticket_state=NONE（ST-01a/01c/01d、API-05）；冲突/低序拒绝；更高 seq 被承认；ready/unavailable/stale 完成边；旧会话/旧 seq 完成不触碰新 B；**重载（ST-00 发行）：旧会话的首次初始化/首次 Prepare/在途完成迟到到达均 typed stale 零突变，B 票据/草稿/TTL 不变；发行在 Start/overlay 租约存活期间不触碰该所有者；B 经 `get_region_state` 读回取得自身会话 id；过期票据存在时任意查询零突变（ST-01e）；A prepare 后 reload/Open/Clear → 迟到成功与失败全层零突变；READY 过期→IDLE/STALE 不滞留 PLAN_READY；线请求无 notice、命令层注入同一 binding** |
| T-A02 | `unit_009_settings_publication_and_start_snapshot_order` | A | （设置顺序策略） | ST-02、API-04 | 磁盘成功后内存/修订；磁盘失败不变；I/O 不持锁；Start 新旧顺序；**成功发布使旧 READY 计划退役（ADMISSION=IDLE、TICKET=STALE，不滞留 PLAN_READY）；在途 PENDING 绑定旧 settings_revision 的完成不可安装（零突变）；STARTING_VIDEO/CLEANUP_PENDING/活动覆盖层实际所有者不受设置更新影响** |
| T-A03 | `unit_009_overlay_outcome_no_ui_ack_and_generation` | A | `unit_009_backend_release_does_not_wait_for_ui_ack_or_render`；`unit_009_backend_outcome_destroy_unlocks_without_ui_ack`；`unit_009_direct_ipc_and_reload_follow_same_no_ack_outcome_path`；`unit_009_old_destroy_cannot_unlock_new_instance`；`unit_009_ui_unlock_requires_canonical_outcome_and_same_instance_destroyed`；`unit_009_stale_instance_destroyed_does_not_unlock_current_request` | ST-11、BIND-05、API-08 | ST-11 全分支齐备：**两种顺序（outcome→destroy / destroy→outcome）各恰一个 outcome、两事实齐才释放**；非请求销毁（OPENING/OPEN_IDLE/CONFIRM_PENDING/CANCELLING）→ 恰一 typed 失败 outcome 并解除租约；OPEN_IDLE→CONFIRM_PENDING/CANCELLING 入口；无效/过期 ref 零突变 typed 错误；校验失败不提交 outcome、覆盖层保持、可重试；无 ACK；直接 IPC/重载同路径；旧实例销毁不解锁新请求；迟到 Open 零突变不复活；SAVE_PERMIT_LIVE 销毁只记录（许可结果断言归 T-A10） |
| T-A04 | `unit_009_overlay_close_retry_and_authoritative_recovery` | A | `unit_009_region_close_retry_reuses_exact_instance_without_redelivery`；`unit_009_region_close_retry_reuses_generation_without_new_outcome`；`unit_009_hidden_overlay_close_retries_from_main_without_redelivery`；`unit_009_missing_region_outcome_recovers_from_authoritative_state` | ST-13、ST-12a、ST-12b、API-08/09 | 同 ref 幂等、无重复交付/新 outcome；事件丢失权威读回；已知无实例 vs 未知部分实例所有权；绑定 cancel 与 Clear 分离（cancel 不要求 IDLE，CANCELLING 仅 cancelled outcome、无 draft/target 变更）；record/screenshot 同实例 bound close；CLOSING→CLOSED（销毁确认）是 outcome 后释放边；关闭失败保持 CLOSING/结果不变；迟到 Open 零突变；截图失败存活才重武装、已销毁/无存活恰一 typed 失败 outcome；被拒/无实例 Open 立即解锁保留旧选区（ST-04）；副作用不明的 Open：同 ref retry-close 为清理路径（重试失败不改状态仍阻塞；销毁证明处尝试记录关闭、所有者释放、无 RegionOutcome，ST-13），对其 cancel → typed 错误零突变（ST-12a） |
| T-A05 | `unit_009_unknown_context_and_trusted_main_ref` | A | `unit_009_unknown_context_uses_trusted_main_ref_without_unscoped_cancel`；`unit_009_unknown_context_recovers_via_trusted_main` | ST-13、BIND-05、ERR-15 | 未知无可执行模式；仅 GET 重试；可信主窗精确 ref；注册记录清理；无范围取消禁止 |
| T-A06 | `unit_009_start_open_mutual_exclusion_and_cleanup_pending` | A | `unit_009_start_and_overlay_open_are_mutually_exclusive`；`unit_009_cleanup_pending_blocks_conflicting_video_start_and_open` | ST-15、ST-04、ST-09、ST-12、OWN-04 | 准入互斥；pending 未释放双阻塞；纯音频不变；**busy Open 零突变**；Open 覆盖仅预览态使票据失效；**Clear 仅对无实际覆盖层所有者生效，绑定 cancel 不共享该前置**；已知创建失败 vs 未知部分所有者；无第二次 epoch；无伪造所有者 |
| T-A07 | `unit_009_start_consumes_plan_before_single_epoch_and_rejected_open` | A | `unit_009_start_consumes_plan_before_single_epoch_increment`；`unit_009_start_consumes_old_epoch_before_increment_without_self_invalidation`；`unit_009_late_open_is_rejected_during_and_after_successful_start`；`unit_009_late_open_after_successful_start_is_stale`；`unit_009_rejected_open_does_not_mutate_epoch` | ST-03/04、PH-01 | UI 票据消费 READY→NONE（无 CONSUMED）vs 托盘/直接 Rust 无票据，同一许可/B-C-D/死线/单次提交；epoch 恰一次；消费后不可变；被拒 Open 零突变；创建失败不回退/不加第二次；迟到 Open stale；**提交序 routes→配方→草稿 CAS→准入释放；plan 的 `draft_version` 精确消费；版本不符仅跳过消费不回滚已提交路由；过期 READY 退役不泄漏准入；迟到配方/草稿回调零覆盖；Start 在途 + 本地编辑（仅 seq++）+ 第二次 Start → `STARTING_VIDEO` typed 拒绝零副作用；迟到成功/失败 UI 不应用、不清除较新本地选择、不恢复票据、失败保留既有配方与当前草稿（无服务端版本失配的可达生产序列——§3.8 诚实边界/ST-08 消费定义；与 ST-15 配对）** |
| T-A08 | `unit_009_clear_reselect_and_stale_events` | A | `unit_009_clear_region_invalidates_existing_start_plans`；`unit_009_clear_region_requires_idle_and_full_match`（旧名"idle" = 无实际 Start/overlay/cleanup 所有者，含仅预览态） | ST-12、ST-12a、ST-01e、BIND-04/05 | 全匹配且无实际覆盖层/Start/cleanup 所有者才生效；**有预览票据被失效或已为 STALE → STALE；无任何票据/预览事实 → NONE（不同时声称两者）**；原子失效在途完成；**Clear 后 epoch/revision 推进使后续 Open 拒绝**；overlay 实际所有者期间 Clear 拒绝；**绑定 cancel 不共享 Clear 前置**；重选旧保留；stale 事件忽略（后端侧断言；成对 T-J02/T-J04 不重复别名） |
| T-A09 | `unit_009_tray_whole_batch_and_region_mismatch` | A | `unit_009_tray_region_mismatch_rejects_entire_batch`；`unit_009_tray_replays_whole_last_successful_batch` | ST-14、ST-08、API-03/06 | 整批或整批拒绝；无 UI 票据/伪造会话；整批配方含有序逐路 config/identity/当前设置校验；**守卫 = 无活动已发布路由 + 当前配方/revision + ADMISSION=IDLE（不以 IDLE 单独判定），在 ST-03 同锁重校验；期间清除/替换/新成功提交 → typed 整批拒绝零突变**；**音频交错两面：纯音频先插入 → 托盘按活动路由 typed 拒绝；托盘先准入 → 其后发布的音频按既有规则继续、不追溯撤销准入（ST-14 临界区）**；最后成功配方仅由成功提交序更新、失败/迟到回调不覆盖；**预览过期/迟到后托盘仍可整批有效启动**（ST-01e 隔离；同锁退役一次过期票据后按活动路由判定）；**UI 草稿消费不改变托盘配方；重载不恢复已消费草稿也不删除更新选择**；清除/替换失效旧配方 |
| T-A10 | `unit_009_screenshot_save_permit_and_generation` | A | `unit_009_screenshot_overlay_uses_generation_and_save_permit_order`；`unit_009_screenshot_cancel_wins_before_save_permit`；`unit_009_screenshot_generation_instance_scoped`；`unit_009_screenshot_overlay_cancel_semantics_regression` | ST-12b、API-09、F24 | ST-12b 全分支（ST-12b 唯一定义）：许可发放=唯一线性化点，许可前取消恰一胜者；许可后单一决策、第二保存/取消不可抢占（typed 拒绝零突变）；销毁只记录；**outcome∧证明两种先后各恰一个 outcome：已证 → CLOSED 释放、未证 → CLOSING（ST-13：连续关闭失败保持受阻、错误可见、无第二 outcome、无超时/次数自动释放）**；成功恰一 accepted outcome；失败：存活、恢复成功且销毁未证 → 重武装；恢复成功但许可期间已记录同实例销毁 → 不重武装、恰一 typed 失败 outcome → CLOSED；恢复失败不报告为可重试、身份丢失不重武装；已销毁/无存活 → 恰一 typed 失败 outcome（不声称每条截图路径关闭）；record/screenshot 同实例 bound close |
| T-A11 | `unit_009_record_overlay_exact_odd_rect` | A | `unit_009_record_overlay_preserves_exact_odd_physical_rect` | GEO-04、API-09 | 精确奇数物理矩形；无吸附；输出另算 |
| T-A12 | `unit_009_heterogeneous_ordered_route_intent_and_tray_recipe` | A | （canonical 精确名；F2 修正后的异构三路真实入口测试） | API-03/05/06/12/14、ST-03/14、BIND-06、F30 | **桌面/托盘 3 路成功**：窗口+App、显示器+渲染端点、区域+合法非空互异音源；逐路不同 dir/FPS/cursor，顺序保持不交叉；线请求携带 tier/draft_version、命令层注入 notice_binding（不序列化，API-04 不提供）；**断言实际发布 ID：route-41/route-42 仅第二路失效 → 通知命名快照中的 route-42、第一路继续；同计划重试不建第二绑定（API-06 同一映射）**；桌面确认交接保留绑定、不从 `display_device` 重建；桌面零音源拒绝保留（`commands.rs:1466-1475` + `app.js:881-886` 不弱化）；区域纯视频成功不在此路径（T-S11 验证直接 Rust 合法音源成功 + 空音源拒绝；纯视频由既有 window/headless 路线覆盖） |
| T-J01 | `unit_009_ui_cancel_pointer_click_esc_stages` | J | `unit_009_region_cancel_works_idle_dragging_and_confirm_pending`；`unit_009_region_cancel_button_does_not_drag_or_confirm`；`unit_009_region_cancel_failure_is_visible_and_retryable` | ST-12a/15、API-09 | 指针取消/点击/Esc；idle/拖拽/确认等待；**OPEN_IDLE→CANCELLING 入口；无效/过期 ref 零突变 typed 错误**；可见重试；按钮不误触 |
| T-J02 | `unit_009_ui_reselect_preserve_and_start_block` | J | `unit_009_reselect_cancel_or_open_failure_preserves_region_and_settings`；`unit_009_reselect_blocks_video_start_until_result_and_close`；`unit_009_region_completion_never_restores_a_stale_target` | ST-12/15、ST-11、API-08/09 | 旧区域仅展示；阻塞全部视频入口；UI 门三分支按 ST-15（唯一定义）；**被拒/证实无实例的 Open：UI 立即结束本地等待门并保留旧选区（ST-15(i)，不等待销毁事件）** |
| T-J03 | `unit_009_ui_no_ack_local_unlock_and_recovery` | J | （与 T-A03 配对断言；该设计名唯一归属 A，见配对表） | ST-11/13、BIND-05 | UI 本地解锁按 ST-15 三分支（唯一定义）；**非请求销毁也产生一个 typed 失败 outcome（UI 不等待 ACK）**；**无效/过期 ref 零突变 typed 错误**；旧实例销毁不解锁；事件恢复；无 UI ACK（UI 侧断言） |
| T-J04 | `unit_009_ui_clear_and_stale_event_isolation` | J | `unit_009_clear_region_before_start_preserves_other_targets_and_settings`；`unit_009_stale_region_events_do_not_restore_or_replace_target` | ST-12、ST-14 | 清除保留其他目标/设置；stale 事件忽略（UI 侧断言） |
| T-J05 | `unit_009_ui_unknown_context_and_screenshot_permit` | J | `unit_009_unknown_region_context_never_falls_back_to_screenshot` | ST-13、ST-12b、API-09 | 无截图回退；无范围取消禁止；保存许可顺序（UI 侧断言） |
| T-J06 | `unit_009_ui_first_await_gate_and_record_odd_rect` | J | （canonical 精确名） | ST-12/15、GEO-04、API-05/06 | 同步 first-await 前阻塞全部视频入口；精确奇数物理矩形；仅清除区域；**生产 app.js：同一页面内同步 unsent edit（seq++）后，迟到的成功与错误响应都不应用行/错误/Start 可用性**；**3000×64 选区在 Cap1280 档显示 1280×26 不满足双轴下限，保留已确认选区与所选档位，不自动改档或在其他档重试（GEO-04/ERR-08 的 UI oracle）**；**Start 迟到成功/失败不覆盖较新编辑：不恢复票据、不清除编辑后的本地选择（编辑仅 seq++；API-06 UI 边界；无服务端版本失配生产序列）**；（重载场景不在本测试内：tauri 2.12.4 IPC 回调表按页销毁，旧响应不能被新页应用——`core.js:22,39-48`；存活面 = 后端会话检查（ST-01e/T-A01）与非权威事件 HINT） |
| T-L2-01 | `it_009_source_aspect_output_pixels_window_monitor_region` | L2 | （canonical 精确名） | GEO-01/03、NAT-03/04 | 三真实入口；独立 YUV/硬字节 oracle（非生产期望 helper）；四边/角全范围、覆盖层哨兵、内部黑、非零偏移、奇数、负 DPI；首/中/末 + 整文件解码；真实 MKV/MP4 SAR 1:1/DAR=冻结 W:H 或 BLOCKED；无 setsar/滤镜；默认 `#[ignore]` |
| T-L2-02 | `it_009_same_aspect_resize_retains_frozen_output` | L2 | （canonical 精确名；旧 `sync::it_window_resize_canvas_stable` 固定画布断言的显式保留替代） | NAT-05/06、GEO-02 | 同比例 resize/最小化续录、冻结输出；旧固定画布意图显式废止 |
| T-L2-03 | `it_009_aspect_change_finalizes_valid_content_without_frame_padding` | L2 | （canonical 精确名） | NAT-04/07、ST-10 | 比例变化、有效内容保留、无补帧、其他路继续 |
| T-L2-04 | `it_009_region_selected_bounds_and_no_extra_canvas_regression` | L2 | （canonical 精确名） | GEO-03/04、BIND-04 | 精确选区范围、奇数/负原点、无额外画布、整文件解码 |
| T-L2-05 | `it_009_same_aspect_below_frozen_output_stops_route_only` | L2 | （P2 运行期政策） | NAT-05 | 仅停该路、有效收尾、文件尺寸不变；默认 `#[ignore]` |
| T-L2-06 | `it_009_runtime_recovery_episode_route_only_latency` | L2 | （P3 运行期观测） | NAT-06、PH-07 | **仅观测延迟/结果/次数**；仅该路、无兄弟影响；**迟到可读完成仅作观测，不改变期限/次数判定**；无 3s 原生 `Close`/硬释放承诺；默认 `#[ignore]`，未来显式 `--ignored --nocapture --test-threads=1` |

**REQ → canonical 测试索引**（补全追溯链：§2.11 AC→REQ → 本索引 → §4.2 canonical 名/目标/核心 IDs → §3 契约与 §3.12 typed 错误；不新增测试，列出主要承接者而非排他全集）：

| REQ | 主要 canonical 测试（非排他；完整断言见 §4.2） |
|---|---|
| REQ-1 | T-G02、T-L2-01、T-L2-04 |
| REQ-2 | T-G01、T-G07 |
| REQ-3 | T-S01、T-S02、T-G05、T-G06、T-L2-01 |
| REQ-4 | T-G01、T-G03、T-G04、T-G07 |
| REQ-5 | T-S03、T-S04、T-S05、T-G06、T-G07、T-L2-02、T-L2-03、T-L2-05、T-L2-06 |
| REQ-6 | T-G04、T-A11、T-A12、T-L2-01、T-L2-04 |
| REQ-7 | T-A05、T-A10、T-J01、T-J05 |
| REQ-8 | T-A08、T-J02、T-J04、T-J06 |
| REQ-9 | T-A01、T-A03、T-A04、T-A05、T-A06、T-A07、T-A09、T-J02、T-J03、T-J04、T-J05、T-J06、T-S11 |
| REQ-10 | T-A02、T-A12、T-S06、T-S07、T-S08、T-S09、T-S10、T-L2-01、T-L2-02、T-L2-03、T-L2-04、T-L2-05、T-L2-06 |

**别名唯一归属 / 成对覆盖表**（三个旧设计名曾在 A/J 双列；现各恰一个别名归属；本表兼作配对交叉引用，另一层 canonical 行不重复列名，交叉引用不构成第二归属）：

| 旧设计别名 | 唯一别名归属 | 成对覆盖 | 配对规则 |
|---|---|---|---|
| `unit_009_reselect_cancel_or_open_failure_preserves_region_and_settings` | T-J02（J） | T-A08（A） | J 持名与 UI oracle；A 保留重选/保留后端断言，不列该名 |
| `unit_009_stale_region_events_do_not_restore_or_replace_target` | T-J04（J） | T-A08（A） | J 持名与 UI oracle；A 保留 stale 事件/清除后端断言，不列该名 |
| `unit_009_unknown_region_context_never_falls_back_to_screenshot` | T-J05（J） | T-A05（A） | J 持名与 UI oracle；A 保留未知上下文/可信主窗后端断言，不列该名 |
| `unit_009_backend_release_does_not_wait_for_ui_ack_or_render` | T-A03（A） | T-J03（J） | A 持名与后端释放 oracle；J 保留本地解锁断言，不列该名 |

**计数诊断（本候选只读文本核算；写入后复核）**：42 canonical 行（G 5、S 13、A 12、J 6、L2 6）；设计稿 §9.2 全部 37 名各恰一次别名归属；0 第二别名归属组（配对交叉引用不计）。L1 恢复测试用注入逻辑时钟断言 3s 逻辑期限 + 每幕次 2 次上限 + held teardown 下的期限优先；L2 仅观测结果/次数/延迟，默认 `#[ignore]`。旧 SDD §4.2 的其余具名（`unit_009_tray_replay_rechecks_confirmed_geometry` 等）已全部并入别名列。

### 4.3 像素与媒体证据标准（L2，另行授权后执行）

- 全部源范围像素证据（不只内 1/8 抽样）；区域 E2E：真实入口 + 非零偏移 + 奇数矩形 + 四边/角守卫 + 选区内黑色补丁保留 + 选区外断言 + 覆盖层哨兵不残留 + 负原点 + 混合 DPI。
- YUV 独立断言：实际 Y/UV 数值 + 独立容差 + 图案/角落/内部黑色/stride 夹具 + 连续几何序列。
- **SAR/DAR 证据**：**不设 setsar、不引入任何滤镜**（F20 argv 禁用断言保留）；以**实际 MKV/MP4 成品**证据要求有效 SAR 1:1 / DAR = 冻结 W:H；缺 SAR 不是自动通过；无法证明 → 如实 BLOCKED + 最小新增元数据提案（不自动加滤镜/setsar）。
- 比例变化收尾：有效内容保留、无补帧拉伸、其他路不受影响、stop_notice 保留（含收尾失败分支）。
- **soak（纯视频）与 soak_dual（App 音源）音频形态各自保留，不混写**（F35）；不产生"soak 也有音频"的虚假声明。

### 4.4 反例走查记录（本文内内存走查；未执行任何测试）

以下走查对照 §3 规范行与 §4.2 测试边；"PASS" = 规则齐备且内部一致；运行事实一律 UNPROVEN/BLOCKED。

1. prepare→clear/Open/reload→迟到 prepare：恰一胜者链（ST-12 → ST-04 零突变 → ST-01e 不可安装）；reload 发行 ST-00、旧会话完成 typed stale 零突变（ST-01 仅比较当前会话）；READY 过期不滞留（ST-01e/PH-01）。**PASS**（T-A01）。
2. clear 与未承认 Open 竞争：同准入锁串行（ST-12/ST-04/ST-15）恰一胜者、无交错。**PASS**。
3. busy Open：零突变、无 epoch、无 idle_epoch 发布（ST-04/ST-15）。**PASS**。
4. 预览过期后托盘/无头启动：ST-01e 退役 → ST-14 双守卫 → ST-03 同核；直接 Rust 同核（API-12）。**PASS**（T-A09/T-S11）。
5. 已知/未知创建失败：ST-04 先注册后窗口 I/O；已知无实例无回退；未知部分实例尝试记录所有、冲突阻塞（ST-13 清理/ST-15）。**PASS**（T-A04/T-A06）。
6. 无效确认重试：不提交 outcome、保持 CONFIRM_PENDING、typed 可见、可重试（ST-11）。**PASS**（T-A03）。
7. outcome/destroy 两种顺序：两事实齐才释放；destroy 先到 → 恰一 typed 失败 outcome（ERR-21）；SAVE_PERMIT_LIVE 只记录（ST-12b）；迟到 Open 不复活。**PASS**（T-A03）。
8. 截图保存许可：许可前取消可胜出、许可后单一决策、销毁只记录；销毁已证 → CLOSED、未证 → CLOSING（ST-12b/ST-13，无自动释放）；恢复成功在结算锁内评估销毁事实、未证才重武装。**PASS**（T-A10/T-A04）。
9. 响应倒序/请求后编辑/重载：倒序按 seq 丢弃；编辑 seq++ 后迟到成功与错误都不应用；重载后旧响应不能被新页应用（IPC 回调表按页销毁——T-J06：tauri `core.js`；F37 仅为页加载钩子）；存活 = 后端在途执行（ST-01e）+ 事件 HINT；权威 get_region_state 恢复。**PASS**（T-A01/T-J06）。
10. 异构三路 + 直接 Rust 区域音源守卫：三路成功、桌面零源拒绝（T-A12/F30）；直接 Rust 空源同核拒绝、不新增区域纯视频路径（T-S11）。**PASS**。
11. NV12 种子失败：屏障前种子转换失败 → 整批中止、零记录/零探针产物（ST-05/NAT-03/OWN-02）。**PASS**（T-S01/T-S07）。
12. 过期 D_READY、abort=false：commit 锁内按单调绝对 75s 拒绝（PH-02）；转 ST-09 清理。**PASS**（T-S06）。
13. QueryError≠丢失/空快照/绑定主语/运行期分离：fail-closed 诊断与 ConfirmedMissing/Indeterminate 条件唯一定义 API-02；运行期失效 = E_TARGET_LOST、RESELECT 永不运行期。**PASS**（T-G05/T-S02/T-S03）。
14. HMONITOR 选择器双模式：两处序数入口替换为 from_raw_hmonitor → TryInto → CreateForMonitor（§3.10/F31/F34；编译/运行 UNPROVEN）。**PASS（契约级）**。
15. runner/GUI 映射：§4.2 + 提案 §7.6/§7.7 唯一权威（request-ID → bound OverlayRef/宿主解析；吸附退役 → 奇数+量化双 oracle；Node-only 默认/`--browser` 分区；d4/d14 oracle 拆分）；均不执行。**PASS（契约级）**。
16. 5 LOAD / L1 vs L2：P5 + 提案 §7.3 行 9/17/19/20/21 精确食谱 + helper 前置，未验证 UNMEASURED/BLOCKED；soak_dual 真实 Monitor 0 ×2 不替代；行 20 纯视频不声称 A/V/隔离；T-S05 L1 逻辑时钟、T-L2-06 `#[ignore]` 仅观测。**PASS**。
17. 期限优先于迟到读回：期限/terminal fact 单调胜出；发送器准入与可读成功共用同一单调截止；已准入排空；held teardown 成立（NAT-06/PH-07/ST-10/OWN-07）。**PASS**（T-S05/T-S03）。
18. 提交序/托盘守卫/草稿消费：唯一定义 ST-08（消费定义边详见该行）；托盘守卫 ST-14；配方仅成功提交序写入；不恢复已消费草稿。**PASS**（T-S06/T-A07/T-A09/T-A12）。
19. 区域确认绑定保留/直接 Rust 自持：确认保留绑定、不从 `display_device` 重建；直接 Rust 自持证明；代次随替换/清除推进（§3.10 点 6/API-12）。**PASS**（T-A12/T-S11/T-S02）。

## 5. Out of scope

- 浏览器 viewport 识别/工具栏剔除（008-B 保持暂停）；client rect/UIA 替代测量；自动回退任何测量路径。
- 动态修改同一录制文件的编码分辨率；自动另开新文件/重开录。
- 移除源内容自身黑色；绕过受保护媒体；播放器外部留边。
- 音频/FPS/光标/隔离/分段/收尾/恢复/合并语义变更；清单 schema 扩展。
- 007 解冻；008-B 探针活动；修改旧冻结测试断言来取绿；007 root/spec/UI/integration fixture 适配。
- 60fps/吞吐性能承诺；无依据的"驱动硬上限"声明。
- 区域黑边历史成品根因结论（独立调查）。
- 本轮不创建：任何测试文件/归档/`docs/evidence/`/新评审文件/新 crate/作者计划；PRD/design/源码/Cargo/007/008 零改动。

## 6. 决策记录与 OPEN 问题

### 6.1 本文建议（随 SDD 一次正式评审确认）

| # | 建议 | 依据 |
|---|---|---|
| R1 | 原生 WGC 泵（§3.3）为选定建议方案：锁定库包装回调被判定不足以满足"原生权威帧"契约（由 F4 推出的推断）；不断言不存在其他可能方案 | F4 观察；泵方案为提案 |
| R2 | 几何唯一权威 `FrozenVideoGeometry`；转换器与 `VideoPipeSpec` 无二次取整 | F9；REQ-5 |
| R3 | 全图单路径转换器；letterbox compose 退役 | REQ-1；迁移提案 |
| R4 | prepare/start 两段式票据 + 世代存储；后端拥有全部启动意图；桌面关联字段仅 UI 层（核心无 session/seq） | REQ-3/9、F2；F11 废除 |
| R5 | 首帧屏障前置 + 编码器精确预检后置 | REQ-3/10 |
| R6 | 显示器 HMONITOR + 唯一 GDI + DEVMODE 物理证明联合绑定；初始绑定入口 + 查询/比较分离（§3.10/API-02 唯一定义）；捕获绑定选择器（F31 两处序数入口替换） | F7/F13/F31/F32/F33/F34；P4 |

### 6.2 OPEN 问题

| ID | 问题 | 状态 |
|---|---|---|
| OPEN-1 | 区域最小选择 64×64 且最小输出 64×64 双条件 | **已由用户设定（P1）**；本文 §2.6/§3.1/ERR-07/08 落实；不再重开 |
| OPEN-2 | 同比例缩小低于冻结输出策略 | **已由用户设定（P2）**：`E_SOURCE_TOO_SMALL_FOR_FROZEN_OUTPUT` 停路保留；不再重开 |
| OPEN-3 | 首帧/批次/预检/连接/回收期限精确数值 | 技术关闭记录（§3.4 PH 表为提案值）；正式评审可整表调整；非用户批准事项 |
| OPEN-4 | SAR/滤镜策略 | 技术关闭（不设 setsar、不引入任何滤镜；证据面 §4.3）；非用户批准事项 |
| OPEN-5 | 本文整体架构（R1–R6）、以**实际偶数长边**为投影锚的量化语义、对 001/002/008 与现行 UI 契约的**逐项**迁移条款、以及 region-record runner 处置 | **USER-OPEN（最终用户门）**：待本候选一次正式评审 + 用户批准；008-A 归档/退役、可见 design 同步为**独立**用户门，不包含在一般 SDD 批准中 |
| OPEN-6 | 若实现发现现有 feature 并集不足，需新增 windows feature/依赖 | 条件性权限（先请求用户批准，不自动加；不声称"现有 feature 今天能编译"） |

除上述条件性 feature 权限外，不存在其他实现级 TBD。运行/负载预算提升、L2 真实媒体执行均属独立授权。

### 6.3 正式发现处置矩阵（本 R9 候选整改落点；已闭合项以现行条款为准）

| 发现 | 精确契约落点 | 具名测试/目标 |
|---|---|---|
| F1 状态/入口 | §3.0 四层事实词汇（票据消费终态 NONE）；§3.7 ST-00..15 唯一迁移表；§3.8 三路分离；§3.11 三入口同核 | T-A01/A03/A04/A06-A10、T-J01/J03、T-S06/S10/S11 |
| F2 桌面线协议 | API-05 双形态（线请求无 NoticeBinding；enrich 注入见 API-14）；API-04 不提供 tier/notice；回显三元组唯一定义 API-05（API-06 引用）；ST-01 票据绑定；T-J06 同页迟到成功/错误双丢弃；T-A12/T-S11 | T-A01、T-A12、T-J06、T-S11 |
| F4 初始绑定 | §3.10 三契约（禁 `None`、`Result<BindingCheck, Indeterminate>`、每-entry 三结果 fail-closed、ConfirmedMissing 条件、确认绑定保留、probe 诊断）唯一定义 §3.10/API-02；区域守卫先于比例/below-output | T-G05（S）、T-S02、T-S03 |
| R9-P0-1 桌面会话/票据 | 发行 ST-00、仅比较当前会话（ST-01）；过期退役仅由授权命令执行（ST-01e/03/12/14）；PH-01 起算/不续期；ST-02 重试新 seq | T-A01/A02/A07/A09、T-J06 |
| R9-P0-2 覆盖层释放 | ST-12b outcome∧销毁两事实（ST-13 重试、无自动释放）；恢复成功才重武装；ST-04 无实例 Open 即解锁；ST-12/15 未释放 CLOSING 阻塞 | T-A03/A04/A10、T-J02 |
| R9-P0-3 草稿权威/托盘排序 | §3.8 生命周期（修订合并、服务端 plan 上下文）；ST-08 提交序/版本不符仅跳过消费；ST-14 同锁退役+活动路由；ST-15 Start 在途 | T-A07/A09/A12、T-J06、T-S06 |
| R9-P0-4 原生通知交接 | API-05/12/14 唯一定义（校验后意图+同一绑定）；API-06 路由 ID 映射；API-13 下游 sink | T-A12、T-S03 |
| R9-P1-5 显示器证明 | API-02 `ProofField`（rcMonitor 非证明）、`Indeterminate`、ConfirmedMissing 两条件+裁决相关失败优先；§3.10 点 4 | T-G05、T-S02、T-S11 |
| R9-P1-6 行结果/回显 | ST-01d 非 ready 行→IDLE/NONE+新 seq 重试；API-05 行信封/回显唯一定义；API-06 引用；T-J06 3000×64 oracle | T-A01、T-J06、T-S02 |
| R9-P1-7 旧契约迁移 | `region_recording.rect` 保持物理选区（提案 §4.4）；PH-05 `effective_wait`+唯一报告原因（`specs/001:190,334` 语义保持） | T-A11、T-S09、T-L2-04 |
| 迁移（runner/GUI） | 提案 §7.6 Node-only/`--browser` 分区 + CDP :391-449 映射 + 跨屏独立用例；§7.7 d4/d14 oracle 拆分；25 fixture 行与 5 LOAD 行不丢弃；soak/soak_dual 音频形态不混写 | 提案 §7.6/§7.7/§7.3；T-J 系列 |
| F5 期限/发送器 | NAT-04/06/07/08、PH-07、ST-10、OWN-07：终止事实优先、发送器停止新准入/已准入排空、held teardown 成立；提案 §7.3 行 20 与 §11 负载措辞收紧（不写预算上探） | T-S03、T-S05、T-L2-06 |
| 文档缺陷 | API-12 行分隔符修复；API-13 去除不存在的 §3.3 引用；ERR-04 拆三结果（04a 首测 pending、04 失配后非收敛、01/22 身份失效） | T-S02、T-G05 |
| F3/F5 承接（无回退） | §3.1 GEO-02、§3.3 NAT-03/06、§3.5 ST-05、§3.6 ST-08/09/OWN（75s、过期 D_READY 拒绝、回执不等待阻塞原生、迟到清理）；§4.2 T-S05/T-L2-01/05/06 与提案 §7.3 五 LOAD 食谱 | T-S01、T-S05、T-S06、T-S07、T-S10、T-L2 系列 |

### 6.4 门与里程碑（未来 TDD；Red/Green 必须不同作者）

| 阶段 | 内容（依赖） | 通过条件 |
|---|---|---|
| G0 | 本 R9 候选 → **一次正式评审**（独立 plan-reviewer）→ 用户批准（OPEN-5 逐项）→ Status: Approved | APPROVED + 用户批准；USER-OPEN 未决项不得带默认值进入 TDD |
| M1 几何/量化 | §3.1 + 矩阵（纯函数） | T-G01/T-G04 红→绿 |
| M2 全图转换器 | §3.2；旧测试处置按迁移提案批准范围 | T-G02/T-G03 红→绿 |
| M3 原生泵 | §3.3（UNPROVEN 按实报） | T-G06、T-S01 红→绿 |
| M4 预览/票据/世代存储/三入口 | §3.7/§3.10/§3.11 | T-A01/A02/A07/A09、T-G05、T-S02、T-S11 红→绿 |
| M5 批次屏障+预检+提交事务 | §3.5/§3.6 | T-S06..S10 红→绿 |
| M6 运行期监视 | §3.9 | T-S03/S04/S05 红→绿 |
| M7 覆盖层/准入 API/托盘/runner | §3.8 | T-A03..A06/A08/A10..A12、T-J01..J06 红→绿 |
| M8 汇合 | 全工作区 + fmt + 既有回归（007 阻断面如实 BLOCKED）+ 迁移批准项落地 + L2 另行授权 | 独立 acceptor；缺真机/全套证据不标 Implemented |

## 7. 完成判据（本候选自查基准）

- 本文与配套提案内部一致：P1–P5 落实、F1/F2/F4 闭合、F3/F5 无回退、R9 P0-1..P1-7 逐条闭合；只做定向纠错，不新增架构/政策。
- 状态表可执行：每 ST 行精确前置/守卫/线性化/后置；Open/Clear/cancel/save permit 分离且许可后单一决策；期限/发送器同一截止。
- 三入口无伪造 UI 态；线请求与 NoticeBinding 双形态无矛盾；异步响应、会话轮换与物理绑定无未指定所有者。
- 全部 AC、25 fixture、五 LOAD 行及两 runner 工具均有唯一迁移去向；未执行检查如实标未运行/BLOCKED。
- 除两份授权文档外无任何写入；PRD/design/源码/Cargo/007/008 保持冻结；本候选不含 APPROVED/复审结论、运行时或本地绿声明。
