# 009 契约迁移提案（SDD 草案配套）

Status: Proposal / Draft（**R9 候选**；无任何 APPROVED 声明）
Version: 6（R9 候选；在 R8 候选上只做定向纠错，闭合 R8 发现 P0-1..P1-7 迁移侧落点；历史修订见仓库外备份根 MANIFEST）
Created: 2026-11-20
Updated: 2026-11-24
配套 SDD: `specs/009-source-aspect-and-region-cancel.md`（Draft v6 / R9 候选，未批准）
PRD: `docs/prd/009-source-aspect-and-region-cancel.md`（Approved v1，2026-11-20；其批准仅开放 SDD/契约变更提案）
正式评审状态: **本 R9 候选尚未接受任何正式评审**；等待且仅等待一次独立 plan-reviewer 正式评审。本文不含、也不复述任何历史评审/council/watchdog 会话结论。

> **本提案的性质与边界**：本文只描述"如果 009 SDD 获批，哪些既有契约条款需要怎样迁移"。**本文本身不修改任何文档、代码或测试**；所有引用均为只读摘录。任何条款的实际变更只能在 009 SDD 经正式评审 APPROVED 且用户批准后、由后续授权的 TDD 同步执行。历史证据（008 红绿记录、里程碑报告、验收结论）**永不改写**。

## 1. 迁移原则

1. **细节化、不笼统弱化**：每条迁移给出 before（原文精确引用）/after（009 新条款指针）/保留面（明确不变的子条款）；fixture 迁移逐文件具体化（§7.3，25 行不丢弃）；runner 处置显式分区（§7.6）；不留"以后再定"。
2. **历史证据不可变**：001/002/008 的已批准文本、红绿里程碑记录、评审记录、验收结论只读。Approved 规格的版本/日期更新只发生在未来获授权的 TDD 同步中（§11）。
3. **Prospective Superseded**：对 `specs/008` 的 Superseded 标注只提供草案文本（§4.3），仅在 009 获批后生效；生效前 008 保持全部现行效力（含其文件冻结）。
4. **008-A 退役是独立批准门**：即使 009 SDD 获批，`crates/sr-capture/src/canvas.rs` 的退役/归档仍需用户**单独明确批准**（§6），先归档后退役，冻结直至批准；**现在不写任何归档**（不创建 `docs/evidence/`）。
5. **不伪造绿**：007 阻断面的编译影响必须如实报告（§9）；用户可选择保持 blocked（默认），本文不自动申请解冻 007。当前 87FA 为**未编译的 cfg(test) 门**（保持关闭）；历史 42 errors 属旧 B94F 记录，**不是**当前已知编译失败。
6. **007 范围与配额不变**：007 root/spec/UI/integration fixture 不适配（§9）；specs/007 的 24..31、69..77 仅作只读重叠说明（§4.5），不改写、不实现其边框内容。
7. **负载不隐式扩权**：五个 1080p 负载行按精确"原生源+档位"食谱保留或 BLOCKED（P5）；更大的受控窗口原生输入预算需单独未来授权，不因保留编码负载而隐式获批。
8. **音频形态不混写**：`soak`（soak.rs:504-553，双路窗口 `audio: vec![]` 纯视频）与 `soak_dual`（soak_dual.rs:240-271，双路 Monitor 0 + `AudioSourceSpec::App`）迁移保持各自原形态；不产生"soak 也有音频"或"soak_dual 纯视频"的虚假声明。

## 2. specs/001 契约迁移（REQ-13 / D6 / T3 / §3.3 接口与启动面）

### 2.1 REQ-13（before 原文，`specs/001-screen-recorder.md:42`）

> REQ-13 窗口几何变化（resize/最小化/显示器热插拔）：v1 采用**固定输出画布**——启动时固定宽高/fps/像素格式；窗口变化时等比缩放+黑边达到画布；WGC/D3D 资源重建；最小化/零尺寸 → 按规则补帧+状态提示（不结束录制）；重建失败 → 仅停止该路。同一路各段参数恒定兼容；**不同路/不同轨分辨率不同是合法情况**（不得影响 AC-5 合并）。

after（009 生效后）：

| before 子句 | after（映射 009 SDD v6） |
|---|---|
| "v1 采用固定输出画布——启动时固定宽高" | 输出几何仍启动时冻结，但由**源比例 + 档位**计算（SDD §3.1 GEO-02 `FrozenVideoGeometry`），不再是预设 16:9 画布 |
| "等比缩放+黑边达到画布" | **退役**：等比缩放保留（Bilinear），黑边 compose/居中 offset 退役（SDD §3.2 全图单路径） |
| "WGC/D3D 资源重建" | 保留语义，移入原生泵恢复幕次契约（SDD NAT-06：仅同比例 resize 仍 ≥ 冻结输出、同一会话、每幕次至多 2 次 Recreate、每候选每幕次 1 次、A-B-A 不重复、3s 独立幕次；到期/第三新候选 → `CAPTURE_RECOVERY_FAILED` 仅停该路正常收尾） |
| "最小化/零尺寸 → 按规则补帧+状态提示（不结束录制）" | 零尺寸/最小化跳过不出帧契约保持（SDD §3.9）；**比例变化**新增停路保留（SDD REQ-5）；**同比例低于冻结输出**按 P2 停路保留（NAT-05/ERR-11） |
| "重建失败 → 仅停止该路" | 保持（单路失效隔离不变；幕次失败/持续不支持 → typed 错误 `CAPTURE_RECOVERY_FAILED`，正常收尾） |
| "同一路各段参数恒定兼容" | 保持（冻结几何保证段参数恒定；009 不改分段/收尾） |
| "不同路/不同轨分辨率不同是合法情况" | 保持并强化（多路本就逐路独立计算，SDD §2.2） |

### 2.2 D6（before 原文，`specs/001-screen-recorder.md:308`）

> | D6 | resize：固定输出画布（缩放+黑边），段间参数恒定 | 圆桌裁决（§9 T3） |

after：009 生效后 D6 的"固定输出画布（缩放+黑边）"部分由 009 REQ-1/REQ-5 取代（固定**输出几何**保留，黑边退役；同比例低于冻结输出按 P2 停路）；"段间参数恒定"保留。D6 行在 `specs/001` 中加注迁移说明（仅未来授权同步时改）。

### 2.3 T3（before 原文，`specs/001-screen-recorder.md:345`）

> | T3 | resize 契约 | 固定输出画布（缩放+黑边） |

after：同 D6——resize 契约变更为"冻结源比例输出；比例变化停路保留；同比例低于冻结输出停路保留（P2）；同比例 ≥ 冻结输出的修复走 NAT-06 恢复幕次"。T3 行加注（仅未来授权同步时改）。

### 2.4 001 §3.3 接口/DTO/启动协议（before 原文摘录，`specs/001-screen-recorder.md:173-209`）

> - `probe_capabilities() -> {os_build, encoders[], loopback_ok, mic_privacy, wgc_ok, canvas_limits}`
> - `list_targets()` / `list_audio_sources()` / `list_audio_devices()`
> - `start_routes(Vec<RouteConfig>) -> Result<Vec<RouteId>>`（**全成功或回滚**）
> - `stop_route(route_id)` / `stop_all()`
> - `start_audio_only(Vec<AudioSourceSpec>) -> Result<Vec<RouteId>>`
> - `take_screenshot(ScreenshotRequest) -> PathBuf`
> - `merge_recordings(Vec<PathBuf>, out)`（进度经 Channel）
> - `recover_sessions() -> Vec<RecoverableSession>` / `finalize_session(id)` / `discard_session(id)`
> - `get_settings()` / `set_settings(Settings)`
>
> **命名管道协议** —— 视频：连续 NV12 定长帧（固定画布尺寸；CFR 由帧槽节奏器保证）；音频：连续 f32le 48k 立体声（静音期写零样本；迟到包在写入前裁切）。
>
> ### 3.4 数据模型
> - `RouteConfig { target: Window(hwnd)|Monitor(idx)|Region(rect), video: Option<VideoCfg{canvas_w, canvas_h, fps, cursor}>, audio: AudioPlan{...} }`

after（009 生效后）：

| before 子句 | after（映射 009 SDD v6） |
|---|---|
| `probe_capabilities` 的 `canvas_limits` | 字段保留但**不再用于档位过滤/封顶**（SDD §2.2 无隐藏上限）；UI 过滤废除 |
| `start_routes(Vec<RouteConfig>) -> Result<Vec<RouteId>>`（全成功或回滚） | 保留"全成功或回滚"承诺；调用面变为两段式：`prepare_video_batch{...}` → `start_routes{plan_id, revisions, expected_epoch}`（SDD §3.7 ST-03/API-05/06）；旧单段签名的去留由授权 TDD 同步决定，**不得保留绕过计划的客户端权威尺寸入口** |
| `VideoCfg{canvas_w, canvas_h, fps, cursor}`（客户端权威尺寸） | 客户端尺寸字段退役：尺寸由后端冻结几何拥有（`FrozenVideoGeometry`）；`fps/cursor/quality` 进入后端逐路 `RouteIntent` |
| `Monitor(idx)` 序数目标 | **序数退役**：显示器目标以物理证明绑定（SDD §3.10 API-02/BIND-03；HMONITOR + 唯一 GDI + DEVMODE 物理 + 可选路径）；捕获侧 `CaptureMonitorBinding`（含 HMONITOR 裸 token）替换两处 `Monitor::from_index` 序数入口（SDD §3.10 第 8 条，对应 `crates/sr-capture/src/wgc.rs:256-268,289-311` 观察） |
| 视频"连续 NV12 定长帧（固定画布尺寸）" | 仍为连续 NV12 定长帧，但定长 = **冻结源比例输出尺寸**（每路各自的 `FrozenVideoGeometry`）；CFR 帧槽节奏器不变 |
| ffmpeg 基准命令 `-s {W}x{H}` | `{W}x{H}` = 冻结输出（无二次取整）；**继续无 `-vf/-filter:v/-scale`**（F20 断言保持；SDD §4.3 SAR 证据要求，不引入滤镜/setsar） |
| `take_screenshot(ScreenshotRequest)` | 截图语义保持；取消/决策/失败恢复/释放语义以 SDD ST-12b 唯一定义为准（许可后该保存单一决策、销毁只记录、恢复成功才重武装、outcome∧销毁两事实齐才释放）——现状观察 `src-tauri/src/region.rs:729-773`，不声称每条截图路径关闭 |
| 启动协议（管道服务端先建→spawn→预热→探测→T0→并发供数） | 保留死锁禁令并细化：B 首帧屏障（逐路冻结几何 → 同值可读 NV12 种子；屏障前种子转换失败零产物）→ C 精确预检 → D 逐路逐输入握手（a0 连接+激活先于 a1 连接等待；连接等待与到期/同时到期的唯一报告原因以 SDD PH-05 唯一定义为准：`effective_wait = min(5s, 全局剩余)`，两者同时到期仅报全局启动到期）→ 单一提交事务（单调绝对 75s 锁内复查；过期 `D_READY` 即使 abort=false/协调器未调度也拒绝）——SDD §3.5/§3.6 |
| 桌面 `session_id/request_seq` 类会话前提 | **核心意图无会话前提**：`ValidatedBatchIntent` 不含 `session_id/request_seq`、不含 MAIN 渲染会话前提（SDD API-12）；桌面关联字段仅存在于桌面 IPC 请求/响应层（UI 适配器捕获/比较回显，SDD API-05）；**两类请求形态分离：可序列化 JS 线请求 `PrepareRequestWire` 携带 `desktop_session_id/request_seq/draft_version/tier/ordered_intents/revisions` 且不含 `NoticeBinding`；命令层 enrich 后的 `PrepareCommandRequest` 注入 `notice_binding:NoticeBinding`（SDD API-05/14；API-04 SettingsSnapshot 不提供 tier/notice）；成功与 typed 失败信封都回显 `desktop_session_id + request_seq + draft_version`，UI 在应用行/错误/Start 可用性前先比较**；托盘/直接 Rust 无伪造 UI 票据/会话/桌面槽（SDD §3.11） |

**公共包装与调用方迁移清单（观察出处；无遗留绕过）**：

| 面 | 位置（观察） | 迁移 |
|---|---|---|
| 管线公共包装链 | `crates/sr-pipeline/src/route.rs:660-811`：`start_route`/`start_route_with_options`/`start_audio_route`/`start_routes`/`start_routes_with_encoder`/`start_routes_with_options`/`..._and_rate`/`..._rate_and_container`/`..._rate_container_and_privacy` → `start_route_impl`/`start_routes_impl` | 全部收敛到同一核心协调器（同一许可/B-C-D/死线/单次 commit）；旧签名去留由授权 TDD 决定；不得保留客户端权威尺寸入口 |
| 真实无头调用方 | `tests/sr-itests/tests/sync.rs:96-110,1145+`（`start_audio_route_ok`/`start_route_with_keep_ok` 包装、`start_audio_route` 调用） | 迁移后仍经同一核心协议；L2 授权形态不变（`-- --ignored --nocapture --test-threads=1` 按各自目标） |
| 桌面命令 | `src-tauri/src/commands.rs:941-977`（`start_routes` 命令 + `start_routes_impl`：设置快照/编码器/保留策略/输出率/容器/标题隐私 → 管线包装；`remember_routes`） | 两段式接线；**线请求携带 `tier + draft_version`，命令层注入 `notice_binding`（不序列化）；成功与 typed 失败回显 SDD API-05 唯一定义的回显三元组（`desktop_session_id + request_seq + draft_version`）；成功提交的单一提交序（槽位→托盘配方→按 `draft_version` CAS 消费草稿→释放准入）与"版本不符仅跳过消费、迟到回调零覆盖"以 SDD ST-08 唯一定义为准**；现状 `remember_routes` 在 `start_routes_impl` 成功返回后（`commands.rs:976`）迁移进提交序 |
| 托盘 | `src-tauri/src/commands.rs:1104-1116`（`start_from_tray`：`last_routes()` 重放） | 整批配方 + 当前权威快照重校验（SDD ST-14）；守卫 = 无活动已发布路由 + 核心准入可用（ADMISSION=IDLE）；无伪造 UI 态 |
| UI | `ui/app.js:853-887`（`onStartClick`/`doStart`）、`ui/api.js:109-120`（`startRoutes → invoke('start_routes')`） | 两段式 + 回显比较接线（成功/失败都先比较）；零音源前端预检（app.js:881-886）保留语义 |

### 2.5 001 保留不动清单（本次迁移不触碰）

音频（REQ-14..19）、时间轴/漂移（REQ-25/26）、稳定性（REQ-27）、分段/恢复/合并（REQ-20..24 的媒体侧）、命名/目录（REQ-24）、许可/构建（REQ-29）、Tauri 集成（REQ-30/31）全部保留。009 不新增清单 schema 尺寸字段（`SessionManifest v1` 不动）。

## 3. specs/002 契约迁移（REQ-21 / REQ-22 / overlay 协议）

### 3.1 REQ-21 尺寸口径（before 原文摘录，`specs/002-recording-modes.md:100`）

> **尺寸口径**：输出尺寸 = 选区物理像素**向下取偶吸附**（NV12/编码约束）；覆盖层实时显示吸附后**最终尺寸**并要求确认，禁止确认后静默少像素。**最小有效尺寸与编码器支持**：<64×64 或编码器不支持的尺寸 → 启动失败并明确提示（不静默缩放/补边）；编码器探测仍用 256×256，实际尺寸在区域路启动时以真实参数初始化验证。

after（009 生效后）：

| before 子句 | after（映射 009 SDD v6） |
|---|---|
| "输出尺寸 = 选区物理像素向下取偶吸附；覆盖层显示吸附后最终尺寸并确认" | **退役**：确认的是**精确物理矩形（含奇数边界）**；UI（`ui/region.js` `finalRect`/`snapPhysicalRect`）/后端/路由均不做编码偶数吸附（SDD §2.6/GEO-03）；输出按档位对裁剪结果**独立量化**（SDD §3.1）。实现锚点：`src-tauri/src/region.rs` `REGION_MIN_SIZE` 与确认载荷"已向下取偶的最终区域"语义随之变更 |
| "<64×64 或编码器不支持 → 启动失败明确提示" | **由用户已设定的 P1 双下限承接**（不再是待决项）：选区每轴 ≥64（ERR-07）**且**量化输出每轴 ≥64（ERR-08，拒绝该档、保留选区、不自动改档；65×65 Original → 64×64；3000×64 cap1280 → 1280×26 拒绝）；`MIN_CLIENT_PX=10` 仅手势阈值 |
| "编码器探测仍用 256×256，实际尺寸以真实参数初始化验证" | **升级**：批次内编码器预检按 EXACT（输出/FPS/生效码率/GOP/编码器/容器）元组、每子进程 8s/总 48s（SDD §3.4 PH-04）执行；区分选择不可用/选中参数拒绝/探测超时/启动 IO 四类 typed 结果；256×256 通用探测退役为不充分证据 |

### 3.2 REQ-21 overlay record 协议（before 原文摘录，`specs/002-recording-modes.md:102`）

> **overlay record 协议（含初始化上下文与 ACL）**：`open_region_overlay(mode, request_id)` async（WebView2 重入约束；默认 screenshot 兼容；request_id 主窗生成随调用传入）；**overlay 初始化上下文经 `get_region_context()` 拉取 `{mode, request_id}`**（首次创建与复用窗口一致；复用异模式以最新代次为准，旧代次结果丢弃）；就绪顺序：主窗建立监听并确认就绪 → open → overlay 拉取上下文 → 用户操作；record 确认 = `confirm_region_record(request_id, rect)` 返回载荷 `{request_id, rect, display{device_name, device_path}}` 并经 `region_target_added` 事件交付主窗（交付前代次复核、一次性交付）；`cancel_region_record(request_id)` 使迟到确认失效；event.listen 所需最小 ACL 授权…写入 capabilities 并以**真实 Tauri 验证**…；record 路径绝不进截图命令；确认成功 → 隐藏（DwmFlush+≥150ms）→ 交付 → 结束生命周期；失败提示可见。

after（009 生效后，单一结果路径规范 SDD §3.8）：

| before 子句 | after（映射 009 SDD v6） |
|---|---|
| `open_region_overlay(mode, request_id)` | `open_region_overlay { mode, request_id, expected_epoch } -> { ref, attempt_id, phase }` 或 typed failure（副作用不明时附可查询 same-state ref）；**OverlayRef = {request_id, generation, instance_id}**，录制与截图共用；创建尝试记录先于窗口 I/O 注册（已知无实例失败不回退 epoch；未知部分实例由尝试记录拥有直至销毁证明） |
| `get_region_context() -> {mode, request_id}` | `get_region_context()` 由**宿主解析实际调用窗实例** → `{ref, mode, phase, geometry, creation_attempt}`；unknown → **无可执行模式**（不回退可执行截图；仅 GET 重试） |
| `confirm_region_record(request_id, rect)` | `confirm_region_record { ref, rect }` → 同代次状态 \| typed stale/error；**校验失败不提交 outcome、覆盖层保持打开、typed 可见错误、同 ref 可重试** |
| `cancel_region_record(request_id)` | `cancel_region_overlay { ref }`；新增 `retry_close_region_overlay { ref }`（同代次幂等，不产生新 outcome）；**无范围通用 `close_region_overlay` 退役**（现状命令注册 `src-tauri/src/lib.rs:417-449` 含该命令；迁移后仅带 ref 别名关闭） |
| 经 `region_target_added` 事件交付主窗（一次性） | 事件保留为 **HINT 读回，非权威**；主窗权威 = `get_region_state()`（仅主窗；返回形状以 SDD §3.8 为准，含当前会话 id 与草稿字段）；**监听先于 Open；确认等待在 lifecycle 锁外，交付前按 generation/ref 复核（`src-tauri/src/region.rs:408-445`）；事件丢失以权威读回恢复；若迁移把旧 d1 用例标为 gone，该交付前复核不得删除** |
| 结束生命周期（隐藏→交付） | 后端在同一准入态提交不可变 outcome + 应用权威 draft region + 更新 target_revision；**许可释放 ⇔ outcome 已应用 ∧ 同一 instance Destroyed（两事实任意顺序等价；销毁先于决定 → 一个 typed 失败 outcome；截图保存许可存续期间销毁只记录，由 ST-12b 提交结果）**；UI 本地入口解锁按 SDD ST-15 三分支唯一定义（无 ACK API） |
| record 隐藏→合成等待→交付 | before：「确认成功 → 隐藏（DwmFlush+≥150ms）→ 交付 → 结束生命周期」；after：**保留 hide → `wait_for_composition()`（≥150ms DWM 等待）→ 单次提交/交付**；等待不在 lifecycle 锁内，不得以事件 HINT 或提前返回替代该序列（`src-tauri/src/region.rs:712-719`） |
| ACL 授权与真实 Tauri 验证 | 保留要求；新命令面随 TDD 同步扩展 capabilities 并以真实 Tauri 验证 |
| record 路径绝不进截图命令 | 保持；截图走 `take_region_screenshot { ref, rect }`，决策/恢复/释放语义以 SDD ST-12b 唯一定义为准——现状观察 `src-tauri/src/region.rs:729-773`；不声称每条截图路径关闭 |

### 3.3 REQ-22 裁剪链（before 原文摘录，`specs/002-recording-modes.md:107`）

> **裁剪**：`Frame::buffer_crop` BGRA 帧内裁剪 → 同尺寸 NV12；pacer/最近帧/CFR 不变；禁止整屏缩放冒充裁剪；区域路 `video.canvas_*` 不生效（区域尺寸=唯一编码尺寸，无 letterbox）；窗口/显示器路径不变。

after：

| before 子句 | after（映射 009 SDD v6） |
|---|---|
| "`buffer_crop` → 同尺寸 NV12" | 保留裁剪，其后接**档位重采样**到冻结输出（SDD §3.2）；同几何时退化为直接转换（与"同尺寸 NV12"行为一致） |
| "pacer/最近帧/CFR 不变" | 保持（SDD §3.9；比例检查插在 pacing **之前**；CFR 时钟自阶段 D 起） |
| "禁止整屏缩放冒充裁剪" | 保持并强化（先裁全部确认像素——含奇数边界——再重采样，SDD REQ-6） |
| "区域路 `video.canvas_*` 不生效（区域尺寸=唯一编码尺寸）" | 语义更新：区域输出=裁剪结果的档位量化尺寸；`canvas_*` 客户端字段整体退役（SDD API-03/12） |
| "窗口/显示器路径不变" | 被 009 REQ-1 取代（窗口/显示器同样走源比例输出）；此差异即本次迁移主体 |

DTO：`TargetIn::Region { display_device, rect }` 保留，并随带快照绑定选择器 `MonitorSelection {snapshot_id, hmonitor}`（SDD API-03：宿主把当前选择解析为具体条目）；**`display_device` 仅旧字段/展示用途，绑定永不从 `display_device` 重建；区域确认提交时后端捕获并保留 `MonitorBinding` + 精确物理矩形 + snapshot_id 到确认配方（SDD §3.10 点 6），prepare/start 只消费该保留绑定**；区域启动校验扩展为负原点/绑定/全帧尺寸的加宽有符号校验（先原点差与终点界有符号、后无符号 crop）+ **父显示器绑定/原点/全帧 vs 输出 crop 维分离**（SDD BIND-04）。**错误语义分离（全链一致）**：prepare/start 区域绑定/几何/crop 不匹配 → `E_REGION_RESELECT_REQUIRED`（无 commit；不自动重裁/不静默放宽/不复用旧票据）；**已提交运行期**区域失效 → 路由本地 `E_TARGET_LOST` + 正常收尾（既有生产码名，`crates/sr-pipeline/src/route.rs:2695-2713` 观察）；`E_REGION_RESELECT_REQUIRED` **永不**作为运行期停路原因。截图（`sr-shot`）跨屏拼合语义不变。

### 3.4 002 保留不动清单

P1 采样率（REQ-1..8）、P2 端点（REQ-9..15）、P3 MP4（REQ-16..20）、REQ-23 音轨矩阵、REQ-24 失效传播/恢复/合并的媒体与音轨面全部保留。REQ-24 中"分辨率变化/crop 越界 → 停路"保持（SDD §3.9 区域更严格条款；运行期码 = `E_TARGET_LOST`）。**REQ-23 音轨矩阵不因 009 弱化**：**区域零音源在桌面、托盘与直接 Rust 全入口拒绝**——核心 `crates/sr-pipeline/src/route.rs:1976-1981`（`is_region && audio.is_empty()` → `RouteError::TargetInvalid`）与桌面 `src-tauri/src/commands.rs:1466-1475`（`E_INVALID_AUDIO_PLAN`）+ `ui/app.js:881-886` 前端预检均保持，不弱化；**纯视频仅由既有 window/headless 路线覆盖，不新增区域纯视频成功路径**（SDD T-S11 只验证直接 Rust 合法非空音源成功 + 空音源拒绝）。

## 4. 008 PRD、specs/008、现行 UI 契约与 007 只读重叠

### 4.1 008 PRD AC-1（before 原文，`docs/prd/008-browser-viewport-recording.md:31`）

> AC-1 正确 fit | 给定有效源帧及固定画布，当等比 fit 时，内容保持比例并尽量占满画布；不得把比例粗量化为 0.5 的倍数。应有一维贴合画布，不能无故在四周留下额外黑边；普通投影只允许不到 2px 的取偶误差。若非限制轴投影 <2px，保留既有 2px 最小值并允许该轴比例偏差，包括极端比例和极小画布，不宣称该例外完美保持比例。

影响：009 获批后，"固定画布"前提被"随源比例输出"取代；AC-1 的 fit 语义仅作为**历史证据**保留（008-A converter Green 是历史事实，不改写）。009 的量化是"任一输出轴偏差以锚定不变式约束且无 min-2 例外"——迁移后不得引用 008 AC-1 作为 009 几何的依据。

### 4.2 008 PRD AC-8（before 原文，`docs/prd/008-browser-viewport-recording.md:38`）

> AC-8 不回归 | A/B 不改变既有音轨选择、应用隔离口径、光标设置、FPS、分段/收尾/恢复语义及其他录制路；保留整窗与显示器的固定画布模式、区域实际尺寸模式。不得借本需求修改未完成的 007 B3 测试/后端或覆盖用户已有改动。

影响："保留整窗与显示器的固定画布模式"与 009 冲突——**不会被 009 静默取消**（PRD 009 §5 要求说明差异）；009 获批即用户对该保留条款的显式变更决定，迁移文本须如实引用本 AC-8 原句说明依据。其余"音轨/隔离/FPS/分段/收尾/恢复不回归"继续有效。007 B3 不修改的禁令保持（§9）。**AC-8 "区域实际尺寸模式"逐项迁移**：确认 **149×149** 完整物理选区（含奇数边）后，Original 档独立期望输出 **148×148**（SDD GEO-01 量化），并以解码像素验证四边/四角；**绝不以"输出尺寸 == 选区"作为通过条件**；选区确认 oracle 与输出 oracle 分开（与 §7.7 d4/d14 同口径）。

### 4.3 specs/008 prospective Superseded（草案文本，仅在 009 获批后生效）

```text
# specs/008-canvas-fit-correction.md 头部拟增（未来授权同步时）：
Superseded: 2026-XX-XX 由 specs/009-source-aspect-and-region-cancel.md 取代
  （仅"固定画布作为全模式输出语义"部分被取代；本规格的历史评审/冻结/验收记录保持原样，
   008-A 最终验收 BLOCKED 的历史结论不因取代而改写；四个冻结测试的历史证据地位见
   docs/reviews/009-contract-migration-proposal-2026-11-20.md §6/§7。）
```

- 生效条件：009 SDD 正式评审 APPROVED + 用户批准 + 用户对 008-A 退役门的单独批准（§6）。
- 生效前：`specs/008` 全部现行效力保持。
- **永不改写**：`docs/milestones/008-tdd-a-*.md`、`docs/reviews/008-canvas-fit-review-2026-11-13.md` 及其中记录的哈希、日志、BLOCKED 结论。

### 4.4 现行 `docs/design/ui-spec.md` 迁移（before 精确摘录 → after）

before（观察，`docs/design/ui-spec.md`）：

> §2 配置区（:44）：「右=录制配置（画布、帧率、区域画质[仅区域]、光标、范围边框[仅区域]、音轨模式、音源、输出目录）」；开始栏摘要（:45-46）：「目标数 · 区域尺寸/画质或窗口/显示器画布 · fps · 光标/边框 · 音轨模式」。

> §3.5（:125-126）：「1. 保留"输出画布 / 帧率"行。存在区域目标时，在其下显示：『区域尺寸由选区决定：{w} × {h} 物理像素（向下取偶）；"输出画布"不影响区域录制，不缩放、不补边。』」

> §4 命令映射（:170）：「开始录制（录屏）| `start_routes({routes})` | 每选中目标一路；全成功或回滚。区域路携带 `region_options:{quality,show_border}`」；（:174）：「显示器/窗口/区域截图 | `take_screenshot({request:{target}})` | target 三选一 `{kind, hwnd|index|rect}`」。

> §3.4（:114-115）：「点击『框选区域截图』→ 覆盖层(crosshair) ──拖拽──► 松手且 ≥10×10 ──► take_screenshot(region)；Esc / 选区过小 ──► 取消」；（§6 :226）：「Esc | 取消区域框选覆盖层」。

after（009 获批 + 授权 TDD 同步后）：

| before 子句 | after（映射 009 SDD v6/设计稿） |
|---|---|
| 配置区「画布」控件与开始栏"窗口/显示器画布" | 替换为共享**输出分辨率**档位（原始尺寸默认 + 3840/2560/1920/1280；设计稿 §2.1）；摘要显示逐路 `源 … → 输出 …`，配置区/摘要复用同一计划行 |
| §3.5-1 区域"向下取偶"提示 | **退役**：改为「区域尺寸由确认选区决定：{w} × {h} 物理像素（含奇数边界）；输出按所选档位计算」——不吸附 |
| `start_routes({routes})` 单段调用 | `prepare_video_batch` → `start_routes{plan_id,…}` 两段式（SDD §3.7）；摘要/确认签名消费同一计划行；`region_options:{quality,show_border}` 保留 |
| `take_screenshot` 区域目标 | 保留命令；区域截图交互挂接 OverlayRef（SDD §3.8：取消许可前可胜出；**许可后单一决策；失败+存活恢复同实例可见+聚焦；失败+已销毁/无存活实例 typed 失败 outcome**） |
| §3.4 "≥10×10" 客户端阈值 | 保留为**拖拽误触阈值**（=`MIN_CLIENT_PX`），**非权威最小值**；权威最小 = P1 双下限（已设定） |
| Esc 取消 | 保持；补充可点击取消按钮语义（设计稿 §4） |
| 命令映射表其余行（恢复/合并/设置/事件流） | 不变；**`region_recording.rect` 保持物理选区**（`ui-spec.md:144-147` 现状口径不变——卡片展示的是选区物理尺寸，非成品输出尺寸）；成品输出另由冻结输出独立验证：**149×149 选区与 148×148 输出分别验收，四边由解码像素验证**（§4.2/§7.7 同口径：选区 oracle ≠ 输出 oracle）；manifest schema 不变 |

### 4.5 specs/007 只读重叠说明（不改写、不实现）

specs/007 的以下条款与 009 存在**范围重叠**，仅在此声明重叠与保留意图，**不改写 007、不实现其内容、不解冻其门**（原文摘录，只读）：

> `specs/007-region-recording-controls.md:24-31`（REQ-2..9 摘录）：**REQ-2**「区域仍按最终向下取偶、至少 64×64、同一显示器内的物理 crop 尺寸编码，不缩放/补边。…每路启动冻结画质、fps、cursor 和边框选项」；**REQ-3** 光标唯一开关；**REQ-4** 录制期细边框默认关闭、1–2 物理像素、无填充、鼠标穿透；**REQ-5** 提示窗口必须被所有同时录制的 WGC 路排除；**REQ-6** 边框事务与生命周期；**REQ-7** 权威状态与错误；**REQ-8** 兼容与范围（不新增包或 Cargo 功能项）；**REQ-9** UI 与文档同步。

> `specs/007-region-recording-controls.md:69-77`（摘录）：启动顺序（含托盘重放）：「验证整批 → 分配 ids/tokens → 准备隐藏边框 → 启动管线 → 挂停捕获 hook → 确认每个边框显示 → 一次提交整批到 CommandsState → 发布成功快照/事件 → 记住配置并返回 ids」；`on_capture_stopping` 单一 one-shot hook；`RouteSlot` 协议限 Prepare→Prepared、Show→Shown、Dispose→Destroyed、Shutdown→AllDestroyed；prepare/show 确认限 2s；停止原因以 `Shared.stop_notice` first-write-wins 为权威，notice 仲裁锁内检查 region_loss。

重叠处置（获批后的授权同步中处理，本文只声明）：
- 007 REQ-2"向下取偶/至少 64×64"与 009 REQ-6"奇数保留 + P1 双下限（已设定）"冲突——迁移文本获批时须引用本节说明变更依据。
- 007 启动顺序/边框确认门与 009 单一提交事务（SDD §3.6）共存：009 的提交事务不替代边框 prepare/show/commit_if_shown 门，两者锁序在授权 TDD 同步的实现计划中固定（007 §3.3.1「保留 `snapshot_lock → routes` 顺序」条款不被 009 改写）。
- 007 REQ-5 边框排除与 009 泵的会话/帧池面无契约冲突；009 不修改边框排除行为。

## 5. 投影锚定批准点（需随 009 SDD 一并批准；OPEN-5）

009 SDD §3.1 的量化以"**实际偶数 outL**"为投影锚（`outS = floor(u64(outL)*S/L) & !1`；不变式 `0 <= outL*S - outS*L < 2*L`）。示意：7×6 → Original → 6×4（偏差 8/7 ≈ 1.14px < 2px，判合法）。该锚定选择影响逐档位输出尺寸（例如 3000×2000 → ≤1280 档得 1280×852），须在正式评审与用户批准中显式确认（OPEN-5 终门）；未确认前按未批准草案对待。

## 6. 008-A 退役独立批准门（canvas.rs）

### 6.1 身份证据（2026-11-20 父会话全文源审实测；本文如实转述，不重算、不归档）

| 对象 | 字节 | SHA-256（64 位十六进制） | 对照 |
|---|---|---|---|
| `crates/sr-capture/src/canvas.rs` 整文件（FULL，当前工作树） | 19,864 | `2442177445E5E48DDEE8C541B1C9FC3DB26F4FE9F098E650383718D790D4C5F8` | == `docs/milestones/008-tdd-a-green.md:30` |
| 生产前缀（前 7,789 B；**Green 最终**前缀） | 7,789 | `0433FB38C2AA65FA28A8A2375FF2D45A71DF539622888EA759A819B39DF55CDF` | Red 基线前缀为 7,258 B（`F02BC60D…06A2B`，见 `docs/reviews/008-canvas-fit-review-2026-11-13.md:49`）；Green 生产改动使前缀 7,258 B → 7,789 B |
| 冻结测试后缀（**文件末尾 12075 B**） | 12,075 | `4BD7702574D4C3A365C7B09A7D122A2D0E147245FE21B0E74687FFFAD6D34FFA` | == `008-tdd-a-green.md:32`、`docs/reviews/008-canvas-fit-review-2026-11-13.md:49` |

边界只有一套一致的事实：生产前缀为字节 0..7,788；字节 7,789 为换行符；`#[cfg(test)]` 标记自 UTF-8 字节偏移 **7,790（零基）**起，位于源文件第 169 行；文件末尾 12,075 B 即冻结测试后缀。

### 6.2 退役流程（仅在用户显式批准后执行；本文不执行任何一步）

1. **先归档（正文逐字节原文，元数据分离）**：创建 `docs/evidence/008/canvas-008A-retired.rs.txt`（**正文必须与当前 19,864 B 原文件逐字节完全一致**，不得前置任何头/注释）与 `docs/evidence/008/canvas-008A-retired.metadata.md`（**独立 sidecar 元数据**：§6.1 三项哈希与字节数、行数、前缀边界、`#[cfg(test)]` 偏移/行号、末尾 12,075 B 后缀、来源行号引用）。归档为**不参与编译**的历史非编译证据；仅在未来授权变更中创建并随授权提交进入版本控制；**本文无任何提交授权、现在不创建**。
2. **后退役**：删除/替换活文件中的 `CanvasConverter` 生产路径与四个同文件测试；不得"只为让旧测试可编译"留下死的画布路径或测试专用 capture 路径（009 REQ-1 无遗留路径条款）。
3. **四测试处置**：`unit_canvas_scale_pixel_geometry`、`unit_canvas_fit_margins_cleared_after_change`、`unit_canvas_zero_size_then_restore_no_stale`、`unit_canvas_same_geometry_updates_pixels` **仅历史退役、逐字节完整保存于归档，不重写、不弱化、不在新位置复活**。009 的新契约由**独立的** `unit_009_*` 测试编码（SDD §4）。
4. 归档完成后在迁移同步提交中记录归档文件路径 + 哈希，与 §6.1 对照。
5. **回滚（未来获批时的源级回退与归档还原）**：若后续批准撤销退役，回退方式 = 用归档正文（逐字节原文）还原 `canvas.rs`，并按同一授权决定保留或移除归档/清单记录；**禁止** `git reset` / `checkout -- .` 等破坏工作树其他未提交改动的操作；本文当下不做任何回滚动作。

### 6.3 冻结条款

- 在 §6.2 第 1 步的用户批准落地之前：`canvas.rs` 保持 008 现行字节冻结（任何 009 相关工作不得触碰该文件）。
- **现在不写任何归档文件**；不允许未批准状态下提前删除或半退役。临时旧 009 文档预写备份（Temp 备份根 + MANIFEST）**不是** 008-A 归档。

## 7. 测试迁移清单（细节化；逐 fixture 具体化；25 行不丢弃）

### 7.1 四个 canvas 测试（历史退役）

见 §6.2 第 3 条。其固定画布 bbox/offset/黑边期望**不迁移**到任何新测试（新测试期望按 SDD §3.1 矩阵测试侧独立硬编码）。

### 7.2 `sync::it_window_resize_canvas_stable`（`tests/sr-itests/tests/sync.rs:1384-1487`；现状断言 `(w,h)==RESIZE_CANVAS` 1280×720@30、段参数恒定、整文件可解码、时长覆盖最小化段）

迁移映射（009 生效后，L2 另行授权执行）：

| 旧意图 | 新测试 | 说明 |
|---|---|---|
| resize 后画布恒 1280×720（固定画布续录） | 同比例/最小化续录面由 `it_009_same_aspect_resize_retains_frozen_output`（T-L2-02）**显式保留承接**；同比例低于冻结输出停路面由 `it_009_same_aspect_below_frozen_output_stops_route_only`（T-L2-05）承担；恢复幕次运行期观测由 `it_009_runtime_recovery_episode_route_only_latency`（T-L2-06，默认 `#[ignore]`）承担 | **旧"resize 一律继续录制且输出恒定"意图显式废止**（用户已在 PRD AC-5 选择"停止并保留"，且 P2/P3 已设定）；此意图丢失是本次迁移的明示代价，不是遗漏 |
| 8:3 比例变化仍续录（sync.rs:1421-1426） | 比例变化触发停路 + stop_notice + 有效内容保留：`it_009_aspect_change_finalizes_valid_content_without_frame_padding`（T-L2-03） | 同上 |
| 最小化/恢复不结束录制 | 保留（零尺寸跳过不出帧契约不变） | 覆盖面保留 |
| 段参数恒定/可解码/时长 | 保留（冻结几何保证） | 覆盖面保留 |

### 7.3 逐 fixture 具体迁移表（只读逐文件源审盘点；**本文只盘点+提议，不授权改写**；25 行全部保留）

通用规则（获批后适用）：
- **窗口功能夹具**（受控测试窗）：拟议 **Original 档 + 受控原生窗口几何使实测捕获源≈旧画布像素**（如 640×360 / 320×180 客户区窗口）→ 旧像素预算**不膨胀**；若受控几何无法在安全授权时段建立 → 如实 **BLOCKED**，不得以客户端猜测值代替。
- **显示器夹具**（物理显示器不可缩放）：实测显示器源 + **最低可用 ≤1280 档**；新像素预算**显式变更**并如实标注；硬件不可用 → **BLOCKED**，不静默增大负载。
- 断言原则：成品输出尺寸断言 = **源推导期望**（SDD §3.1 公式/矩阵，测试侧独立硬编码），不再断言旧 16:9 画布值；音轨数/隔离/FFT/采样率/容器/同步/码率/时长/合并/恢复断言**全部保留不变**。
- **LOAD-1080P 行**（行 9/17/19/20/21，P5）：每行命名精确"原生源+档位"食谱 + 共享 helper 前置条件；helper 逐运行验证精确原生几何/档位，未验证即 UNMEASURED/BLOCKED；"足够大"不是证明（如 2560×1920 在 1920 档得 1920×1440，不是 1920×1080）；更大的受控窗口原生输入成本需单独未来授权。

| # | fixture 文件:行（观察） | 目标 | 现画布 | 拟议源/档位/输出断言 | 负载与保留检查 |
|---|---|---|---|---|---|
| 1 | `audio_isolation.rs:818/949`（640×360） | Window | 640×360 | 受控窗口实测源≈640×360（Original，几何恒等）→ 断言输出=实测源偶数量化 | 隔离 FFT/轨数/时长全保留 |
| 2 | `audio_m6.rs:1120`（640×360） | Window | 640×360 | 同上 | 纯音频+视频组合断言保留 |
| 3 | `container.rs:387`（640×360） | **Monitor 0** | 640×360 | 实测显示器源 + ≤1280 档（预算显式变更；不可用→BLOCKED） | MP4 容器/轨数/时长断言保留 |
| 4 | `container.rs:829/1034`（320×180） | Window | 320×180 | 受控窗口实测源≈320×180（Original）→ 几何恒等断言 | 容器断言保留 |
| 5 | `endpoint_audio.rs:325/443/480`（640×360） | **Monitor 0** | 640×360 | 实测显示器源 + ≤1280 档（预算显式变更/BLOCKED） | 端点 FFT/去重/轨数保留 |
| 6 | `endpoint_audio.rs:525`（320×180） | Window | 320×180 | 受控窗口实测源≈320×180（Original） | 端点断言保留 |
| 7 | `m11_encoder_setting.rs:29`（640×360） | **Monitor 0** | 640×360 | 实测显示器源 + ≤1280 档（预算显式变更/BLOCKED） | 显式编码器拒绝语义保留（不静默回退） |
| 8 | `m11_route_commit.rs:78`（640×360） | **Monitor 0** | 640×360 | 实测显示器源 + ≤1280 档（预算显式变更/BLOCKED） | 提交冲突/预留语义保留 |
| 9 | `multi_route.rs:956/973/1102`（1920×1080）**LOAD** | Window | 1920×1080 | **LOAD-1080P 食谱**：受控窗口**实际原生 WGC 几何恰为 1920×1080** + `Original`（非 client/外框近似）；共享 helper 前置逐运行验证，未验证 → UNMEASURED/BLOCKED | 多路隔离/回滚/三路停/整文件解码保留；更大窗口原生输入成本需单独授权 |
| 10 | `multi_route.rs:1222/1236/1370/1382`（640×360） | Window | 640×360 | 受控窗口实测源≈640×360（Original） | 同上 |
| 11 | `multi_route_audio_dual.rs:155`（640×360） | **Monitor 0** | 640×360 | 实测显示器源 + ≤1280 档（预算显式变更/BLOCKED） | 双路音轨/同步断言保留 |
| 12 | `recovery.rs:514/1178`（640×360） | **Monitor 0** | 640×360 | 实测显示器源 + ≤1280 档（预算显式变更/BLOCKED） | 强杀恢复/尺寸正确性断言按源推导期望保留 |
| 13 | `region_video.rs:574/1515`（Region） | Region | 选区吸附值 | 确认矩形**奇数精确保留** + 档位独立量化期望（SDD §3.1）；**新增奇数精确 crop 用例**（非整/负原点变体） | 裁剪内容/轨数/失效闩锁断言保留；运行期失效码 = `E_TARGET_LOST` |
| 14 | `region_video.rs:956/1153`（Window，640×360） | Window | 640×360 | 受控窗口实测源≈640×360（Original） | 区域+窗口并发/失效传播保留 |
| 15 | `route.rs:590/671/782/874/966`（640×360） | Window | 640×360 | 受控窗口实测源≈640×360（Original） | 生命周期/停止语义保留 |
| 16 | `sample_rate.rs:329`（640×360） | Window | 640×360 | 同上 | 采样率断言保留 |
| 17 | `sync.rs:1147`（SYNC_CANVAS 1920×1080；ClockWindow）**LOAD** | Window | 1920×1080 | **LOAD-1080P 食谱**：受控 ClockWindow **实际原生 WGC 几何恰为 1920×1080** + `Original`；共享 helper 前置逐运行验证，未验证 → UNMEASURED/BLOCKED；**不低于既有同步负载** | 内容同步 ≤150ms/concat 边界断言保留；无 client/外框替代 |
| 18 | `sync.rs:1384-1487`（RESIZE_CANVAS 1280×720；AnimWindow 640×480→resize） | Window | 1280×720 | §7.2 专项：同比例/最小化续录 + 低于冻结输出停路 + 比例变化停路（源推导期望） | 段参数/可解码/时长断言保留 |
| 19 | `sync_dual.rs:763`（双路窗口同步）**LOAD** | Window×2 | 既有双路负载 | **LOAD-1080P 食谱**：两受控窗口**实际原生 WGC 几何各恰为 1920×1080** + `Original`；共享 helper 前置逐运行验证，未验证 → UNMEASURED/BLOCKED | 双路 A-V 同步/漂移断言保留；无"足够大"替代 |
| 20 | `soak.rs:504-505/523/537`（SoakWindow **900×520 ×2**）**LOAD** | Window×2（**纯视频**，`audio: vec![]`） | 1920×1080 | **LOAD-1080P 食谱**：两受控 SoakWindow **实际原生 WGC 几何各恰为 1920×1080** + `Original`；共享 helper 前置逐运行验证，未验证 → UNMEASURED/BLOCKED；这是**更大的捕获输入**（相对旧 900×520 窗口），需单独未来用户预算/运行授权；**音频形态保持纯视频不混写** | 双路 FPS/码率/时长/整文件解码/分段/内容断言保留；**不声称 A-V 同步或音频隔离**（该行 `audio: vec![]`，隔离断言不适用） |
| 21 | `soak_dual.rs:242` **LOAD** | **Monitor 0 ×2**（**App 音源**） | 既有负载 | **LOAD-1080P 食谱**：同真实 Monitor 0 两路 **实际原生 1920×1080 + `Original`**（**不是 Window、不是 1280 替代**）；仅当个别物理模式被单独证明时可选显式有限 `2560×1440 + Cap1920` 或 `3840×2160 + Cap1920`；不改显示模式；共享 helper 前置逐运行验证，未验证 → UNMEASURED/BLOCKED；**音频形态保持 App 音源不混写** | 双路负载/资源观测保留 |
| 22 | `region_quality.rs:64-82`（argv 断言） | — | — | **保留失败语义**：`-s {W}x{H}`=冻结输出、`-pix_fmt nv12`、`-vf/-filter:v/-scale` 禁止——非"仅 DTO 文本"；含实测 quality×fps 矩阵 | argv 断言逐字保留 |
| 23 | `ffmpeg_args_snapshot.rs:363-375`（argv 禁用） | — | — | 同上：禁用清单 `-crf/-cq/-global_quality/-qp/-vf/-filter:v/-scale` 保留；`-s`/`-b:v`/GOP 断言按冻结输出/生效码率更新期望 | 快照断言保留 |
| 24 | `tools/ui/settings-sample-rate.mjs:230/482/504`（mock start DTO 320×180） | mock | 320×180 | mock 按新契约返回 prepare 行（不猜真实 WGC 尺寸）；无真实负载 | runner 五态断言保留 |
| 25 | `tests/ui/region_controls.test.cjs` | — | — | **007 BLOCKED，不触碰、不适配** | — |

**fixture 附加规则**：其他功能夹具可用源推导精确形状但必须保留独立维度断言、音频/同步/隔离、编码器拒绝与零记录产物检查；受控窗口夹具仅在验证精确偶数几何后才假定实测源 640×360/320×180 + Original；不发明 320/640 上限；不静默增大捕获像素预算。任何超出既有授权预算的输出资源成本（含更大受控窗口输入）必须显式报告并 BLOCKED。无 SAR/setsar/滤镜；有效 SAR 1:1 / DAR=冻结 W:H 以真实 MKV/MP4 证明，否则 BLOCKED + 最小元数据提案。L2 真实媒体、整文件解码、硬件/源证明另行授权。

### 7.4 UI / mock 层

- `ui/api.js`：real/mock 双接线同步 prepare/start/OverlayRef 新契约；mock 不得猜测真实 WGC 尺寸；`tools/ui/settings-sample-rate.mjs` start DTO 随迁。
- `ui/region.js` + `ui/region-geometry.js`：`finalRect`/`snapPhysicalRect` 偶数吸附与吸附显示**退役**（奇数物理矩形精确保留并确认，源尺寸与拟输出尺寸分开展示——设计稿 §4.1/§8）；`MIN_CLIENT_PX = 10` 保留为拖拽误触阈值；取消/关闭/上下文协议接入 OverlayRef（`open_region_overlay`/`cancel_region_overlay`/`retry_close_region_overlay`/`get_region_context` 宿主解析）。
- `ui/app.js`：两段式启动 + prepare **成功与 typed 失败**响应回显（SDD API-05 唯一定义三元组）比较接线；**先比较再应用行/错误/Start 可用性**（SDD API-05/T-J06）；零音源预检保留；`ui/api.js:109-120` real 接线同步。
- `tests/ui/region_controls.test.cjs`：**007 BLOCKED，不在任何 009 授权范围内**。

### 7.5 生产包装/注册/协议面盘点（每个新协议的接线面；观察出处）

| 面 | 位置（观察） | 009 变更 |
|---|---|---|
| 单路/批量启动包装链 | `route.rs:660-811`（F25 全链） | 全部收敛到同一核心协调器；无假桌面槽；旧签名去留由授权 TDD 同步决定 |
| 真实无头调用方 | `tests/sr-itests/tests/sync.rs:96-110,1145+`（F26） | 同一核心协议消费者；L2 授权形态不变 |
| 桌面命令/托盘 | `commands.rs:941-977`、`commands.rs:1104-1116`（F27） | 两段式 + 回显；提交序/草稿 CAS 以 SDD ST-08 唯一定义为准；托盘整批配方 + 当前权威快照重校验以 SDD ST-14 为准（配方 revision/无活动路由/ADMISSION 同锁复查） |
| UI 入口/接线 | `ui/app.js:853-887`、`ui/api.js:109-120`（F28/F29） | prepare/start 两段式 + 响应回显比较；OverlayRef/get_region_state 接线 |
| 能力探测 | `probe.rs:196-219`（`probe_wgc` 即时起停） | 保持**独立诊断**；**不以 Monitor 0 序数作证明**：先 `bind_initial_monitor` 选择独立验证的绑定（如唯一 primary 且证明有效），再以捕获选择器试激活；不可用/拒绝/失败报 typed diagnostic，不冒充用户预览/不作 Start 预览证据/不形成第二选择算法 |
| 命令注册 | `lib.rs:417-449`（含 region 命令组） | 新增/替换为 SDD §3.8 命令面（OverlayRef 参数化；`get_region_state` 仅主窗；旧名仅带 ref 别名；**无范围通用 close 退役**）；`prepare_video_batch/start_routes` 两段式 |
| 区域截图恢复 | `src-tauri/src/region.rs:729-773`（F24：失败 show+set_focus、成功 close） | 契约如实承接 SDD ST-12b 唯一定义（恢复成功才重武装；outcome∧销毁两事实齐才释放）；不声称每条截图路径关闭 |
| 显示器枚举 | `crates/sr-enum/src/monitors.rs:207-247`（F32：DisplayConfig 错误折叠为空 Vec） | 迁移为 typed：`query_physical_monitors() -> Result<PhysicalMonitorSnapshot, QueryError>`（合法空 entries 允许；错误绝不折叠为空快照）；查询 DTO/`ProofField` 三结果/初始入口/比较器（`Result<BindingCheck, Indeterminate>`）以 SDD §3.10/API-02 唯一定义为准（LookupFailed ≠ VerifiedAbsent；重排→Changed；rcMonitor 回退非证明）；旧 `list_monitors`/`MonitorEntry` 为旧截图/UI 面保留 |
| 区域运行期 watch | `crates/sr-pipeline/src/route.rs:1647-1681,2695-2713`（F33：保留期望绑定；查询失败=噪声；真实移除/几何变化→`E_TARGET_LOST`） | 迁移为校验器派生（SDD API-02 唯一定义：Changed/Ambiguous/ConfirmedMissing 运行期 `E_TARGET_LOST`；查询失败/Indeterminate 噪声继续）+ 本地投影；**保留绑定与 `CaptureMonitorBinding` 成对，运行期只用保留证明重派生；sr-capture 无 sr-enum 依赖**；**桌面确认时后端保留绑定/配方，prepare 不从 `display_device` 重建；直接 Rust 协调器自持绑定/rect/proof**；运行期失效码保持 `E_TARGET_LOST`；`E_REGION_RESELECT_REQUIRED` 不进入运行期 |
| 捕获选择器 | `crates/sr-capture/src/wgc.rs:256-268,289-311`（F31：两处 `Monitor::from_index`） | 替换为 `CaptureMonitorBinding` 绑定选择（`Monitor::from_raw_hmonitor` + TryInto/CreateForMonitor，锁定源 monitor.rs:415-450 源观察；编译/运行 UNPROVEN） |
| 逐输入失败站点 | `route.rs:2322-2331`（音频激活失败）、`2521-2523`（音频写线程 spawn 失败）、`2554-2556`（worker spawn 失败） | 失败归属按 SDD §3.6 OWN（先信号全部再观察全部）；站点语义保持，归入新协调器所有权 |
| 编码器实际尺寸探测 | `route.rs:2143-2153`（区域真实裁剪尺寸带 L2 注入；窗口/显示器 `canvas_w & !1` 二次取整） | 二次取整废除：`video_pipe_spec_from_frozen` 唯一生产构建器消费冻结值（SDD API-07/T-G07） |

### 7.6 `tools/ui/region-record.mjs` 显式处置（R8 承接 R7 迁移项；**本文只描述处置，不执行 runner、不启动浏览器**）

现状分区（只读观察 F36）与逐区处置：

- **入口/模式（迁移项）**：runner 必须提供**真实 Node-only 模式**（`node tools/ui/region-record.mjs --node-only` 或等价显式 mode），在静态断言/Node VM/纯几何后**必然 `process.exit`，绝不进入 `findChrome`、静态服务或 Chrome spawn**；**默认无参数调用亦为 Node-only**。Chrome/CDP 段只由显式 `--browser`（或等价 opt-in）启用；缺少 opt-in 时任何 `findChrome`/CDP/端口探测调用都是失败。两段授权互不暗示，默认测试命令不得启动浏览器。

| 断言面（观察行号） | 现状 | 处置 |
|---|---|---|
| request-ID-only IPC/注册静态断言 `:201-235`（`open_region_overlay(mode, requestId)`、`confirm_region_record(requestId, rect)`、`cancel_region_record` request-id-only、`lib.rs` 注册断言、capabilities ACL 断言；`:236-239` `REGION_MIN_SIZE=64`） | 以 request_id 为唯一关联标识；注册断言含旧命令组 | **迁移**到 bound `OverlayRef {request_id, generation, instance_id}` 等价断言 + 宿主解析 `get_region_context`（含 `creation_attempt`）；注册断言更新为 SDD §3.8 新命令面（含 `clear_region`/`retry_close_region_overlay`/`get_region_state`）；ACL 断言随新命令面扩展。**64 下限断言保留并扩展为 P1 双下限 oracle（选区 ≥64 且量化输出 ≥64）** |
| 无范围 close（假网关与注册中的 `close_region_overlay`） | 通用关闭命令存在（`:374` 假网关含该假命令） | **退役**：无范围通用 close 迁移为同实例 bound close（`cancel_region_overlay {ref}` / `retry_close_region_overlay {ref}`）；runner 断言"不存在无范围 close 绕过" |
| 生产 app.js stale 事件过滤（Node VM）`:246-311` | request_id 相等过滤（旧 id 忽略、当前 id 接受并清理、stale cancel 不清当前目标） | **保留意图，迁移载体**：过滤键迁移为 generation/ref 等价（当前代次接受、旧代次忽略、不清当前目标）；**稳定身份（同一 ref/instance）不得被旧代次冒充**；仍是 Node-only 生产 JS 状态断言（无浏览器） |
| 偶数吸附断言 `:321-328`（`snapPhysicalRect` 149→148、`evenFloor`） | even snap 语义 | **退役**：由"**精确奇数物理选区确认（149 不被改写）+ 独立输出量化**"双 oracle 替代（选区确认与档位输出分别断言，SDD GEO-03/GEO-04）；`:321-323` 的 DPI/负原点 client→物理换算断言与 `:327-328` 单屏包含/跨屏拒绝断言**保留** |
| record 不走截图命令排序断言 `:216-224` | record 分支先于截图调用返回的排序守卫 | **保留**（record 绝不进截图命令；经 OverlayRef 语义复核） |
| Chrome/CDP 启动 + 假 Tauri 网关 `:330-379`（假网关断言行 `:357-375`） | `findChrome` + 静态服务 + spawn headless Chrome（`--remote-debugging-port`）+ 假 `__TAURI__` 网关（request-ID-only confirm/cancel、无范围 close 假命令、`get_overlay_geometry`/`get_region_context` 假实现） | **Node-only 段与浏览器段显式分区**：`:195-329`（静态断言 + Node VM + 纯几何）为 Node-only；`:330-379` 及其后为 Chrome/CDP 段——**仅 `--browser`/等价 opt-in，本候选/本轮不执行**。**实际 CDP 断言映射（:391-449 观察）**：`:401` 的 `148×148` 偶数吸附标签 → **精确奇数标签（149×149）**；`:409-410` 的 request-ID-only confirm → **bound `OverlayRef{request_id,generation,instance_id}` + raw 149×149**；`:414-426` 复用异模式 → 宿主解析上下文 + 新生命周期；`:427-438` Esc cancel requestId-only → `cancel_region_overlay{ref}`，**current-cancel 保留旧已确认目标（reselect 语义）**；`:440-451` 迟到/ref 错误 → typed stale/ref 错误可见（**跨屏/越界矩形不并入此映射，保留独立可见错误用例**）；**stale 与 current 事件测试均查询权威 `get_region_state`（事件仅 HINT）**；假网关改宿主解析上下文 + bound close；几何注入（负原点/150% DPI）保留 |
| 取消/代次 oracle | 既有取消用例（含确认等待中取消） | **保留并迁移**到 ref/代次仲裁（取消先接受→迟到确认不交付；确认先提交→迟到取消不撤销）；**current-cancel 保留旧已确认目标（reselect 语义）**；stale/current 事件均以权威状态查询验证 |

- **跨屏/越界矩形可见错误保留为独立 CDP 用例**：单屏包含/跨屏拒绝与无效矩形（零/负尺寸）的可见错误**不得折叠进 stale/ref 映射**；断言错误可见且不产生 outcome、不改变当前目标。Node-only 段 :327-328 的单屏包含/跨屏拒绝断言与浏览器段各保留一次职责，不合并、不删除。
- **listener-before-Open + 交付前 generation 复核保留**：事件监听先于 Open；确认等待在 lifecycle 锁外完成，交付前按 generation/ref 复核（`src-tauri/src/region.rs:408-445`）；若迁移把旧 d1 用例标为 gone，该复核与"事件丢失→权威 `get_region_state` 读回"恢复路径必须显式保留，不得随用例重命名删除。
- **record 隐藏/合成序列保留**：确认成功后 hide → `wait_for_composition()`（≥150ms DWM 等待）→ 单次提交/交付；该序列不在 lifecycle 锁内，也不被事件 HINT 或提前返回替代（`src-tauri/src/region.rs:712-719`；§3.2 同口径）。
- **`tools/probe-region-geometry.js` 保持独立坐标回归**，不并入本 runner 处置（PRD §6 第 4 条：两工具各有职责）。
- 迁移后 runner 的执行授权分区：**默认/`--node-only` 可随未来 TDD 授权执行且恒在 Chrome 启动前退出**；Chrome/CDP 段必须单独显式 `--browser` 授权；两者不互相暗示授权。
- 该 runner 处置为**新增迁移行**，不替代、不删除 §7.3 全部 25 个既有 fixture 行。

### 7.7 `tools/e2e/region-e2e.ps1` 真实 GUI 回归处置（R8 承接 R7 补全；本轮不执行）

现状观察（只读）：真实 UI 入口打开覆盖层（`:403-415` `d0/d1/d1b`）、开始/停止与成品产出（`:417-449` `d2/d3`）、`d4` 以"成品尺寸 == 覆盖层确认尺寸"为 oracle（`:451-463`），`d5` 容器/时长、`d6` 音轨数、`d7` 解码帧像素、`d8` 系统音轨 660Hz；隔离场景 `d9-d15`（`:491-556`）另有独立音轨 FFT 断言。

获批后的迁移处置（本提案只描述）：

| 现 oracle | 处置 |
|---|---|
| `d4`/`d14` 成品尺寸 == 确认尺寸 | **替换**：选择 oracle（精确奇数物理矩形，`d1b`）与输出 oracle（由确认矩形 + 所选档位按 SDD §3.1 独立计算的期望尺寸，测试侧硬编码）分开；不再要求输出等于选区；**例：确认完整 149×149 物理选区，Original 档独立期望 148×148，四边/四角以解码像素验证** |
| `d2`/`d3`/`d5`/`d6` 真实入口/成品/容器/音轨 | **保留**（真实 UI 开始/停止、MKV/时长、音轨数） |
| `d7` 解码帧像素（纯绿目标/覆盖层遮罩） | **保留并扩展**为独立像素 oracle（选区内外/四边/角/非零偏移；不依赖尺寸相等） |
| `d8` 系统音轨 660Hz 正例 | **保留** |
| `d9-d15` 隔离 FFT/单轨 | **保留** |
| 未执行 | 本轮**不运行** PowerShell/Chrome/FFmpeg/应用；真实 GUI 回归仍需未来显式安全时段授权 |

迁移后不得以"输出尺寸等于选区"作为区域正确性的唯一证据；真实入口/音轨断言不得因 oracle 拆分而删除。

## 8. 007 阻断面（不变）

- `src-tauri/tests/region_border_windows.rs`（603..632 为 `VideoCfg`/区域 fixture 观察）与 `tests/ui/region_controls.test.cjs`：**BLOCKED、禁止 009 触碰**。009 的 DTO 变更可能造成其**编译/运行影响**，只报告（§9），不修改、不"顺手适配"。
- 007 root C57 / b3 测试 + `specs/007-region-recording-controls.md`：不动（§4.5 只读重叠说明）。
- **007 编译真相**：当前 87FA 为**未编译的 cfg(test) 门**（保持关闭，未运行）；历史 42 errors 属旧 B94F 记录，**不是**当前已知编译失败。
- **默认处置：保持 blocked**。不自动询问解冻；用户主动解冻属独立授权流程。

## 9. 编译影响报告要求（不伪造绿）

009 TDD 各切片完成后必须报告（未跑即如实标注，不得以聚焦绿冒充全绿）：

1. 受 DTO/几何/绑定变更影响的生产 crate 清单（预期：`sr-capture`、`sr-enum`、`sr-pipeline`、`sr-core`、`src-tauri`）与逐 crate `cargo check --locked --offline` 结果。
2. **区分两个编译面**：007 阻断的是 `#[cfg(test)]` 单测面（保持 BLOCKED，如实记录错误面，不运行、不声称"编译通过（带过滤）"）；**生产库代码** `cargo check -p screen-rec --lib`（不含 cfg(test)）是独立问题。该 check 由**独立构建脚本**在**后续授权**时执行；本文不运行、不预断。
3. 新拟议测试目标（`--test video_geometry_009` / `video_start_009` / `video_admission_009`）按目标隔离编译，不得连带编译其他 007 测试目标；`unit_009_*` 以 integration `#[test]` 形态存在于上述目标属正常目标隔离。
4. 受影响测试文件的编译影响，区分"已迁移"、"待授权迁移"、"BLOCKED（007）"三类。
5. 全工作区/全 fmt/真实回归是 Implemented 的前置（当前 BLOCKED 不豁免、不局部验收）；所需真实 window/monitor/region 媒体验证为 Implemented 必要条件，缺失即 BLOCKED。
6. 证据按"观察（命令+输出）/文档记载（引用）/推断（代码推理）"分类标注；引用 008 既有证据仅作历史对照。
7. **锁定依赖观察边界**：`windows-capture` 2.0.1 绑定选择器（SDD F34）与 tauri 2.12.4 页加载钩子（SDD F37，ST-00 会话发行入口）均为源码面观察；实现切片先编译验证 F34/F37，F37 在未来 GUI/L2 运行授权下以真实 MAIN 重载验证；不可行即停下请求用户批准（OPEN-6）；不猜 API、不自动加依赖、不以请求促升的会话替代页加载发行。

## 10. 版本/日期同步规则

`specs/001`、`specs/002`、`specs/008`、`docs/prd/008`、`docs/design/ui-spec.md` 的 Status/Version/Updated 仅在**未来获授权的 TDD 同步**中按 §2-§4 落地更新；本文与 SDD v6（R9 候选）不触发任何此类更新。历史里程碑/评审文档永不改写。PRD 009 与 design 009 保持字节冻结。

## 11. 风险与有界工作（不含时间估计）

| 风险 | 处置 |
|---|---|
| 原生泵编译/OS/回收 UNPROVEN（现有 feature 并集假设） | M3 切片先编译验证；需新增 feature/依赖即停下请求用户批准（OPEN-6），不自动加 |
| 绑定选择器不可行（锁定库 API 变化） | F34 源观察先行核对；不可行 → 设计阻断 STOP，不猜 API、不加依赖 |
| 泵 Item/帧持续失配 | 超出契约 → 新提案+批准，bounded SAME pump；不自动回退 client rect/UIA/浏览器 |
| DTO 变更波及大量测试构造点（§7.3） | 逐文件按表迁移；负载类不膨胀不降级；soak/sync_dual/soak_dual 保持**精确食谱的实际像素率**；不可得 → BLOCKED；无隐式预算提升；音频形态不混写 |
| 桌面零音源拒绝被测试倒逼弱化 | REQ-23 保持：区域零音源全入口拒绝（`route.rs:1976-1981` + `commands.rs:1466-1475`）；T-A12 桌面拒绝边、T-S11 直接 Rust；纯视频仅既有 window/headless 路线 |
| 初始绑定仍以 `expected=None` 猜测 | SDD §3.10 点 2/API-02 唯一定义（条目身份，非序数/非 None；lookup 失败 fail-closed） |
| 期限被迟到可读帧撤销 | SDD NAT-06/PH-07/ST-10/OWN-07 唯一定义；T-S05 |
| 区域确认绑定被 `display_device` 字符串重建 | SDD §3.10 点 6/API-12 唯一定义（确认保留绑定、只消费保留绑定） |
| runner 浏览器段被隐式执行 | §7.6 分区授权：默认/`--node-only` 恒在 Chrome 启动前退出；Chrome/CDP 仅显式 `--browser` 授权 |
| GUI e2e 以尺寸==选区掩盖范围错误 | §7.7：选择/输出/像素/音轨 oracle 拆分；真实入口/音轨断言保留 |
| 区域错误码混用（RESELECT 误入运行期） | ERR-13/ERR-22 分离 + NAT/ST/API/测试/迁移全链一致（§3.3/SDD §3.12） |
| 007 阻断面掩盖真实编译错误 | §9 强制逐 crate 报告 + 全工作区门；不局部验收 |
| 归档/退役半途状态 | §6.2 先归档后退役顺序门 + §6.3 冻结条款 |
| 旧"resize 续录"意图丢失被误当回归 | §7.2 显式废止声明 + T-L2-02/T-L2-05 显式承接 |
| 新旧覆盖层 API 并存期误用 | §7.5：旧命令名仅可作别名；禁止无范围通用 close 绕过 |
| 截图保存许可被第二保存/取消抢占 | SDD ST-12b 唯一定义；T-A10 |
| 迟到配方覆盖新配方 / 重载恢复已消费草稿 | SDD ST-08/ST-14 唯一定义；T-A07/A09/A12 |
| JS 线请求混入原生 NoticeBinding | SDD API-05/14 唯一定义；T-A01/A12/T-S03 |

## 12. 迁移自身的验收条件（获批 TDD 同步后逐条核对）

| # | 验收条件 | 映射 |
|---|---|---|
| MV-1 | 001 REQ-13/D6/T3/§3.3、002 REQ-21/22/overlay、008 AC-1/8、ui-spec 的迁移文本与本提案 before/after 一致，保留面条款逐条仍在 Approved 文本中 | §2/§3/§4 |
| MV-2 | specs/008 的 Superseded 标注（若落地）与 §4.3 草案一致；历史文档零改动 | §4.3/§10 |
| MV-3 | 008-A 退役：归档在先、**正文逐字节一致 + 独立元数据 sidecar**（§6.1 三项哈希/字节数 + 边界 provenance）、四个测试逐字节保存、活文件无死画布路径 | §6 |
| MV-4 | §7.3 每行按表落地：窗口夹具预算不膨胀、显示器夹具预算变更显式或 BLOCKED、五 LOAD 行精确食谱 + helper 前置验证（不写预算上探）、soak/soak_dual 音频形态不混写且纯视频行不声称 A-V/音频隔离、区域期望按源推导、argv 禁用断言逐字保留 | §7.3 |
| MV-5 | 007 阻断面零改动（含 root/spec/UI/integration fixture）；87FA/B94F 表述如实；编译影响报告按 §9 分类 | §8/§9 |
| MV-6 | 新契约由独立 `unit_009_*`/`it_009_*` 覆盖（SDD §4 映射齐全 + 处置矩阵测试落点），无旧断言弱化取绿；区域零音源全入口拒绝、T-S11 直接 Rust 边界、纯视频仅既有路线（SDD §4 唯一定义） | §7.1/SDD §4 |
| MV-7 | `tools/ui/region-record.mjs` 按 §7.6 落地：默认/`--node-only` 在 Chrome 启动前退出 + `--browser` opt-in、OverlayRef/宿主解析/无范围 close 退役、奇数+独立量化 oracle、授权分区、`tools/probe-region-geometry.js` 独立；25 fixture 行零丢弃 | §7.6 |
| MV-8 | `tools/e2e/region-e2e.ps1` 按 §7.7 落地：`d4`/`d14` 尺寸==选区 oracle 拆分为选择/输出/像素/音轨独立 oracle；真实入口/音轨断言保留；本轮不执行 | §7.7 |
| MV-9 | R8 发现（P0-1..P1-7）逐条落在 SDD 条款与本文对应节（SDD §6.3）；T-S02/T-S06 不持桌面断言；held readback 截止链无回退 | §2-§7/SDD §3/§4/§6.3 |
