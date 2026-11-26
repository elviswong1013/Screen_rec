# 009A 契约迁移提案（里程碑 A；SDD 配套）

Status: Proposal / Draft（无任何 APPROVED 声明）
Version: 4 + R13
Created: 2026-11-24
Updated: 2026-11-26
配套 SDD: `specs/009a-source-aspect-output.md`（Draft v4 + R13，2026-11-26，未批准）
PRD: `docs/prd/009-source-aspect-and-region-cancel.md`（Approved v2，2026-11-24；第 8 节批准拆分交付，A 先行）
范围: **仅里程碑 A**（AC-1..6、AC-10、AC-9 回归半）。里程碑 B（AC-7/8、AC-9 代次半、P4）的迁移以 R9 草案为设计来源，不在本文。
正式评审状态: Version 2 正式评审结论 NEEDS REVISION。Version 3 的独立预检判定不可送审。原 Version 4 已经启动契约收敛正式评审，结论 NEEDS REVISION。R12 完成阶段 1 四点收口并通过独立语义复核；随后正式整体评审再次给出 NEEDS REVISION，当前随 SDD R13 修订，尚未通过正式复审。本文只索引评审状态，不复述历史评审会话的具体意见。

> **本提案的性质与边界**：本文只描述"如果 009A SDD 获批，哪些既有契约条款需要怎样迁移"。**本文本身不修改任何文档、代码或测试**；所有引用均为只读摘录。任何条款的实际变更只能在 009A SDD 正式评审 APPROVED 且用户批准后、由后续授权的 TDD 同步执行。历史证据（008 红绿记录、里程碑报告、验收结论）**永不改写**。

## 1. 迁移原则

1. **细节化、不笼统弱化**：每条迁移给出 before（原文精确引用）/after（009A 条款指针）/保留面；fixture 迁移逐文件具体化（§8.3，25 行不丢弃）；runner 处置显式分区（§8.6/§8.7）；不留"以后再定"。
2. **历史证据不可变**：001/002/008 的已批准文本、红绿里程碑记录、评审记录、验收结论只读。Approved 规格的版本/日期更新只发生在未来获授权的 TDD 同步中（§10）。
3. **Prospective Superseded**：对 `specs/008` 的 Superseded 标注只提供草案文本（§4.3），仅在 009A 获批后生效；生效前 008 保持全部现行效力（含其文件冻结）。
4. **008-A 退役是独立批准门**：即使 009A 获批，`crates/sr-capture/src/canvas.rs` 的退役/归档仍需用户**单独明确批准**（§7），先归档后退役，冻结直至批准；**现在不写任何归档**。
5. **不伪造绿**：007 阻断面编译影响如实报告（§9）；默认保持 blocked，不自动申请解冻。当前 87FA 为未编译 cfg(test) 门（保持关闭）；历史 42 errors 属旧 B94F 记录。
6. **007 范围与配额不变**：007 root/spec/UI/integration fixture 不适配；specs/007 仅只读重叠说明（§6），不改写、不实现。
7. **负载不隐式扩权**：五个 1080p 负载行按精确"原生源+档位"食谱保留或 BLOCKED（P5）；更大的受控窗口原生输入预算需单独未来授权。
8. **音频形态不混写**：`soak`（soak.rs:504-553，双路窗口 `audio: vec![]` 纯视频）与 `soak_dual`（soak_dual.rs:240-271，双路 Monitor 0 + `AudioSourceSpec::App`）各自原形态保留；不产生虚假声明。
9. **A 保持现状清单（不是回退）**：覆盖层取消仍只有 Esc；重新框选前与取消回调仍清空旧区域；显示器/区域沿用现有序数/display_device 定位。已知局限（选区后显示器排布/原点变化可能裁到偏移内容）如实声明，由 B 的 P4 修复。

### 1.1 R9 条款复用映射（非规范性索引；规则以 009A SDD 为唯一权威）

| R9 条款 | A 承接落点（009A SDD） |
|---|---|
| §3.1 GEO-01..05 + §3.1.1 矩阵 | SDD §3.1/§3.1.1（GEO-01 去除"输出>源"生产拒绝，改不变式断言） |
| §3.2 转换器 + OWN-06 | SDD §3.2 |
| §3.3 NAT-01..08 | SDD §3.5（NAT-03 只保留原生侧条件，首帧顺序移入 SDD §3.4.3） |
| §3.4 PH-01..08 | SDD §3.10 PH-02..08（删 PH-01 票据 TTL；PH-05 唯一权威） |
| §3.5 阶段流 A–D | SDD §3.4（去票据；收敛为单一定义区，无独立阶段流图） |
| §3.6 提交事务 + OWN-01..07 | SDD §3.4.2–3.4.8（START-01..07 + OWN，去 draft_version CAS） |
| §3.9 运行期监视 | SDD §3.5 NAT-04..08（§3.6 为索引） |
| REQ-1/2/4/5/6 内容 | SDD §2.1/2.2/2.4/2.5/2.6 |
| F1..F36 观察 | SDD §1.3（A 所需子集；✥/§ 证据层级） |
| T-G01..G04/G06/G07、T-S01、T-S03..S10、T-L2-01..06 | SDD §5.2（设计名 12 个归 A；其余 009a 新名） |
| §4.3 像素/媒体证据标准 | SDD §5.3 |
| §4.4 反例走查、§6.3 处置矩阵 | **不搬入**（bare 引用为限） |
| R9 提案 §2..§4、§7.3/§7.6/§7.7/§9 | 本文 §3..§5、§8.3/§8.6/§8.7/§9（A 范围改写） |
| R9 提案 §5/§6 | 本文 §7.1 / §7.2（内容不变） |
| P1/P2/P3/P5 政策 | SDD §0（P4 不随 A） |

## 2. specs/001 契约迁移（REQ-13 / D6 / T3 / §3.3 接口与启动面）

### 2.1 REQ-13（before 原文，`specs/001-screen-recorder.md:42`）

> REQ-13 窗口几何变化（resize/最小化/显示器热插拔）：v1 采用**固定输出画布**——启动时固定宽高/fps/像素格式；窗口变化时等比缩放+黑边达到画布；WGC/D3D 资源重建；最小化/零尺寸 → 按规则补帧+状态提示（不结束录制）；重建失败 → 仅停止该路。同一路各段参数恒定兼容；**不同路/不同轨分辨率不同是合法情况**（不得影响 AC-5 合并）。

after（009A 生效后）：

| before 子句 | after（映射 009A SDD） |
|---|---|
| "v1 采用固定输出画布——启动时固定宽高" | 输出几何仍启动时冻结，但由**源比例 + 档位**计算（SDD §3.1 GEO-02 `FrozenVideoGeometry`），不再是预设 16:9 画布 |
| "等比缩放+黑边达到画布" | **退役**：等比缩放保留（Bilinear），黑边 compose/居中 offset 退役（SDD §3.2 全图单路径） |
| "WGC/D3D 资源重建" | 保留语义，移入恢复幕次契约（规则唯一权威 = SDD §0 P3；线性化点 NAT-06；幕次失败 → `CAPTURE_RECOVERY_FAILED` 仅停该路正常收尾） |
| "最小化/零尺寸 → 按规则补帧+状态提示（不结束录制）" | 零尺寸/最小化跳过不出帧契约保持（SDD NAT-02）；**比例变化**新增停路保留（SDD REQ-5/NAT-04）；**同比例低于冻结输出**按 P2 停路保留（NAT-05/ERR-11） |
| "重建失败 → 仅停止该路" | 保持（单路失效隔离不变；幕次失败/持续不支持 → typed `CAPTURE_RECOVERY_FAILED`，正常收尾） |
| "同一路各段参数恒定兼容" | 保持（冻结几何保证段参数恒定） |
| "不同路/不同轨分辨率不同是合法情况" | 保持并强化（多路本就逐路独立计算，SDD §2.2） |

### 2.2 D6（before 原文，`specs/001-screen-recorder.md:308`）

> | D6 | resize：固定输出画布（缩放+黑边），段间参数恒定 | 圆桌裁决（§9 T3） |

after：009A 生效后 D6 的"固定输出画布（缩放+黑边）"部分由 009A REQ-1/REQ-5 取代（固定**输出几何**保留，黑边退役；同比例低于冻结输出按 P2 停路）；"段间参数恒定"保留。D6 行在未来授权同步中加注迁移说明。

### 2.3 T3（before 原文，`specs/001-screen-recorder.md:345`）

> | T3 | resize 契约 | 固定输出画布（缩放+黑边） |

after：同 D6——resize 契约变更为"冻结源比例输出；比例变化停路保留；同比例低于冻结输出停路保留（P2）；同比例 ≥ 冻结输出的修复走恢复幕次（规则 = §0 P3）"。T3 行加注（仅未来授权同步时改）。

### 2.4 001 §3.3 接口/DTO/启动协议（before 原文节选，`specs/001-screen-recorder.md:173-209`）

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

> 摘录说明：以上为节选，部分条目有压缩或省略，未逐字；以 `specs/001-screen-recorder.md:173-209` 原文为准。

after（009A 生效后）：

| before 子句 | after（映射 009A SDD） |
|---|---|
| `probe_capabilities` 的 `canvas_limits` | 字段保留但**不再用于档位过滤/封顶**（SDD §2.2 无隐藏上限）；UI 过滤废除（F11 ✥ app.js:363-369） |
| `start_routes(Vec<RouteConfig>) -> Result<Vec<RouteId>>`（全成功或回滚） | **保持单段签名与"全成功或回滚"承诺**；A 不引入两段式 prepare。变更：(a) 顶层批次参数 `tier`；(b) 每路可选 `expected_source: {w, h}`（UI 变体携带界面显示源尺寸；托盘/直接 Rust 不携带）；(c) `VideoCfg.canvas_w/canvas_h` 字段删除（007 阻断面的编译影响只报告，§9）；(d) 失败载荷由 String `"CODE: detail"` 改为结构化 `StartFailure { code, message, rows?, route_indexes?, cleanup_pending }`（SDD API-04）；(e) 新只读命令 `plan_video_sizes { tier, targets } → { rows }`（SDD API-02）。失配 → 整批 `E_START_SIZE_MISMATCH`（零成品发布）+ 同形 `rows`（SDD ERR-05） |
| `stop_route(route_id)` / `stop_all()` | `stop_route` 不变；`stop_all` **增加**对未提交批次的取消登记（终局仲裁 = SDD START-05）。定序、回执与 `requested` 的范围 = SDD START-05、OWN-04（本格不复述） |
| `VideoCfg{canvas_w, canvas_h, fps, cursor}`（客户端权威尺寸） | `canvas_w/canvas_h` 客户端输出尺寸字段**在视频路径退役**：尺寸由后端首帧冻结（`FrozenVideoGeometry`）；`fps/cursor/quality` 保留为逐路选项 |
| `Monitor(idx)` 序数目标 | **A 保持现状**（序数目标身份不动；物理绑定证明 = B 的 P4）。显示器与区域定位语义不变 |
| 视频"连续 NV12 定长帧（固定画布尺寸）" | 仍为连续 NV12 定长帧，但定长 = **冻结源比例输出尺寸**（每路各自的 `FrozenVideoGeometry`）；CFR 帧槽节奏器不变 |
| ffmpeg 基准命令 `-s {W}x{H}` | `{W}x{H}` = 冻结输出（无二次取整；SDD T-S12 消除 `canvas_w & !1` 再取整，✥ route.rs:2143-2153）；**继续无 `-vf/-filter:v/-scale`**（F20 argv 禁用断言保持；SDD §5.3 SAR 证据要求，不引入滤镜/setsar） |
| `take_screenshot(ScreenshotRequest)` | **A 不改动**：截图语义、区域截图交互、失败恢复（`src-tauri/src/region.rs:729-773` 现状）全部保持；OverlayRef 化属 B |
| 启动协议（管道服务端先建→spawn→预热→探测→T0→并发供数） | 保留死锁禁令；启动事务各阶段、连接等待规则及其对 `specs/001:190,334` 连接等待下限的取代、终局仲裁与提交，全部以 SDD §3.4（START-01..07）与 PH-05 的单一定义为准（本行只作索引，不复述）。仅 009A 新视频 Start 的启动顺序与 T0 落点由 START-07 取代 001 旧启动口径（`specs/001-screen-recorder.md:70,93–95,150`）；源时间戳、裁补、漂移及 ≤150ms 同步验收保持 |

**启动事务补充（索引，不复述）**：提交门、资源移交、唯一成功回执、提交后的发布状态与重复收尾口径 = SDD START-03；停止扫描与 `requested` = SDD START-05；断言索引 = T-S06、T-S10；可执行观测例 = `docs/spikes/009a-startup-model/check-ledger-v8.md`、`docs/spikes/009a-startup-model/check-ledger-v9.md`、`expected-v8/commit.json`、`expected-v9/stop-publish.json`。

**公共包装与调用方迁移清单（观察出处；A 变更面收敛）**：

| 面 | 位置（观察） | A 迁移 |
|---|---|---|
| 管线公共包装链 | `crates/sr-pipeline/src/route.rs:660-811`（`start_route`…`..._and_privacy` → `start_route_impl`/`start_routes_impl`，R9 F25 观察） | 同一核心协调器承接 B/C/D/死线/单次 commit；旧签名去留由授权 TDD 决定；**不得保留绕过首帧权威的客户端权威尺寸入口**（canvas_w/h 消费面删除） |
| 真实无头调用方 | `tests/sr-itests/tests/sync.rs:96-110,1145+`（R9 F26 观察） | 同一核心协议；无 `expected_source`（无预览变体）。保留的旧无 tier 包装才可缺省 `Original`；核心调用显式传 tier（SDD API-04）。L2 授权形态不变 |
| 桌面命令 | ✥ `src-tauri/src/commands.rs:941-978`（`start_routes` 命令 + `start_routes_impl`；`remember_routes` ✥ :976） | 单段接线 + `tier` 与 `expected_source` 透传 + **配方改为 routes（剥离 expected_source）+ tier，仅成功提交序写入**（SDD §3.9/START-03）；失败改为 `StartFailure` 结构化载荷（SDD API-04）；新增只读命令 `plan_video_sizes` 的注册（✥ `src-tauri/src/lib.rs:417-449`）；A 新增后端启动准入（现状无在途互斥，SDD F37/START-01） |
| 托盘 | ✥ `src-tauri/src/commands.rs:1104-1116`（`start_from_tray`：`last_routes()` 重放、在录 → `E_ALREADY_RECORDING`、无配方 → 明确错误） | 配方含 tier；重放无比较、直接首帧冻结；托盘守卫与优先级 = SDD START-01 托盘入口事务（现状三步分离 ✥ `commands.rs:1105-1116`，A 收敛为一事务）；托盘提示按 `code: message` 格式化（✥ `lib.rs:362` 现以 String 提示） |
| UI | ✥ `ui/app.js:853-897`（onStartClick/doStart；零音源预检 :881-886）、`ui/api.js:109-120`（`startRoutes`） | 实际启动点击的重查比较、计划键绑定与回执处置 = SDD §3.8（本行不复述）；`startRoutes` 携带 `tier` 与每路 `expected_source`；启动失败提示由字符串模板（✥ `app.js:911-912`）改为按 `StartFailure.code/message`；零音源前端预检保留语义 |

**编码器错误与直接 Rust 夹具迁移**：ERR-06 的新 IPC 码 = `E_ENCODER_SELECTION_UNAVAILABLE`，旧 `E_ENCODER_UNAVAILABLE` 仅作该码的 wire 兼容别名；Rust 变体 `EncoderUnavailable` 保留，007 冻结面不按新名改写。ERR-07 只用 `E_ENCODER_PARAMETERS_REFUSED`，`RegionSizeUnsupported` 不再输出旧别名；`ui/api.js:461` 的旧文案只保留给 ERR-06 别名，`crates/sr-core/src/error.rs` 的另一份码表不在 A 迁移面。`VideoCfg.canvas_w/canvas_h` 删除后，非 007 直接 Rust 夹具以 tier/源身份参数替代，至少覆盖 `m11_encoder_setting`、`m11_route_commit`、`route`、`multi_route`、`soak`、`sync` 族；`m11_encoder_setting` 的非法显式名仍属 ERR-06，按 Rust 变体匹配的断言保留，按 wire 字符串匹配的断言迁移到新码或明确的兼容别名。007 冻结夹具只报告编译影响，不修改。

### 2.5 001 保留不动清单（本次迁移不触碰）

音频（REQ-14..19）、稳定性（REQ-27）、分段/恢复/合并（REQ-20..24 媒体侧）、命名/目录（REQ-24）、许可/构建（REQ-29）、Tauri 集成（REQ-30/31）全部保留；时间轴/漂移（REQ-25/26）除 §2.4 启动协议行明列的 009A 视频启动 T0 落点外，其余保留。009A 不新增清单 schema 尺寸字段（`SessionManifest v1` 不动）。

## 3. specs/002 契约迁移（REQ-21 / REQ-22 / 裁剪链）

### 3.1 REQ-21 尺寸口径（before 原文摘录，`specs/002-recording-modes.md:100`）

> **尺寸口径**：输出尺寸 = 选区物理像素**向下取偶吸附**（NV12/编码约束）；覆盖层实时显示吸附后**最终尺寸**并要求确认，禁止确认后静默少像素。**最小有效尺寸与编码器支持**：<64×64 或编码器不支持的尺寸 → 启动失败并明确提示（不静默缩放/补边）；编码器探测仍用 256×256，实际尺寸在区域路启动时以真实参数初始化验证。

after（009A 生效后）：

| before 子句 | after（映射 009A SDD） |
|---|---|
| "输出尺寸 = 选区物理像素向下取偶吸附；覆盖层显示吸附后最终尺寸并确认" | **退役**：确认的是**精确物理矩形（含奇数边界）**；UI（`ui/region.js` `finalRect`/`snapPhysicalRect` ✥ :126-129,190）、后端确认载荷（"已向下取偶的最终区域" ✥ region.rs:65-66、snap ✥ :326-331）、路由均不做编码偶数吸附（SDD §2.6）；输出按档位对裁剪结果**独立量化**（SDD §3.1）。实现锚点：`src-tauri/src/region.rs` `REGION_MIN_SIZE`（✥ :43）校验语义从"吸附后 ≥64"变为"精确选区每轴 ≥64（P1 前半）"，确认入口错误码沿用既有 `E_INVALID_REGION`（✥ region.rs:321-339） |
| "<64×64 或编码器不支持 → 启动失败明确提示" | **由 P1 双下限承接**：选区每轴 ≥64（SDD ERR-02）**且**量化输出每轴 ≥64（SDD ERR-03；例：65×65 Original → 64×64；3000×64 cap1280 → 1280×26 拒绝；拒绝后的处置 = SDD §0 P1 行）；`MIN_CLIENT_PX=10` 仅手势阈值（✥ region.js:134） |
| "编码器探测仍用 256×256，实际尺寸以真实参数初始化验证" | **升级**：预检期限与四类互斥结果 = SDD START-06、PH-04、ERR-06..09（本格不复述；局部到期与全局同刻以 SDD 为准）。256×256 通用探测退役为不充分证据 |

### 3.2 REQ-21 overlay record 协议（before 原文摘录，`specs/002-recording-modes.md:102`）

> **overlay record 协议（含初始化上下文与 ACL）**：`open_region_overlay(mode, request_id)` async（WebView2 重入约束；默认 screenshot 兼容；request_id 主窗生成随调用传入）；**overlay 初始化上下文经 `get_region_context()` 拉取 `{mode, request_id}`**（首次创建与复用窗口一致；复用异模式以最新代次为准，旧代次结果丢弃）；就绪顺序：主窗建立监听并确认就绪 → open → overlay 拉取上下文 → 用户操作；record 确认 = `confirm_region_record(request_id, rect)` 返回载荷 `{request_id, rect, display{device_name, device_path}}` 并经 `region_target_added` 事件交付主窗（交付前代次复核、一次性交付）；`cancel_region_record(request_id)` 使迟到确认失效；event.listen 所需最小 ACL 授权…写入 capabilities 并以**真实 Tauri 验证**…；record 路径绝不进截图命令；确认成功 → 隐藏（DwmFlush+≥150ms）→ 交付 → 结束生命周期；失败提示可见。

after（009A 生效后）——**A 不迁移 overlay 命令协议本身**（request_id/代次/事件/生命周期全部保持现状；OverlayRef/宿主解析/无范围 close 退役 = B）：

| before 子句 | after（映射 009A SDD） |
|---|---|
| `open_region_overlay` / `get_region_context` / `confirm_region_record` / `cancel_region_record` / 事件交付（request_id 形态） | **A 保持现状命令面与事件面不变**（代次仲裁、一次性交付、监听先于 Open 均为既有实现 ✥/R9 F12；载荷结构 = SDD API-05） |
| 确认载荷 rect 语义 | **A 唯一变更**：载荷 rect = **精确物理矩形（含奇数边界）**——`region.rs:326-331` 的 `& !1` snap 退役（SDD T-A05）；UI 尺寸标签/确认提示显示同一精确矩形（B 接线取消按钮时同步展示口径；A 仅退役吸附换算与吸附展示 ✥ region.js:190） |
| record 隐藏→合成等待→交付 | **保持**（hide → `wait_for_composition()` ≥150ms DWM 等待 → 单次提交/交付；R9 观察锚 `src-tauri/src/region.rs:712-719`；A 不改） |
| record 路径绝不进截图命令 | **保持**（runner 排序断言保留，§8.6） |

### 3.3 REQ-22 裁剪链（before 原文摘录，`specs/002-recording-modes.md:107`）

> **裁剪**：`Frame::buffer_crop` BGRA 帧内裁剪 → 同尺寸 NV12；pacer/最近帧/CFR 不变；禁止整屏缩放冒充裁剪；区域路 `video.canvas_*` 不生效（区域尺寸=唯一编码尺寸，无 letterbox）；窗口/显示器路径不变。

after：

| before 子句 | after（映射 009A SDD） |
|---|---|
| "`buffer_crop` → 同尺寸 NV12" | 保留裁剪，其后接**档位重采样**到冻结输出（SDD §3.2）；同几何时退化为直接转换（与"同尺寸 NV12"行为一致） |
| "pacer/最近帧/CFR 不变" | 保持（SDD NAT-04：比例检查在 pacing 之前；每路时钟原点见 SDD §3.4.6） |
| "禁止整屏缩放冒充裁剪" | 保持并强化（先裁全部确认像素——含奇数边界——再重采样，SDD REQ-6） |
| "区域路 `video.canvas_*` 不生效（区域尺寸=唯一编码尺寸）" | 语义更新：区域输出=裁剪结果的档位量化尺寸；`canvas_*` 客户端字段在视频路径整体退役（SDD §2.4/§2.2） |
| "窗口/显示器路径不变" | 被 009A REQ-1 取代（窗口/显示器同样走源比例输出）；此差异即本次迁移主体 |

DTO：`TargetIn::Region { display_device, rect }` 保留；**A 的绑定路径 = 既有 display_device 解析（F33 ✥ route.rs:1646-1661）；物理绑定证明重建属 B 的 P4**。区域启动校验：单屏包含/跨屏拒绝与负原点换算保持（✥ region.rs:341-356；runner 断言保留 §8.6）；判据与报码 = SDD START-01、START-02 第 1 步、ERR-02/03/13（本段不复述）。录制确认的单屏/跨屏拒绝保持（✥ region.rs:341-356）。截图跨屏拼合语义不变。

### 3.4 002 保留不动清单

P1 采样率（REQ-1..8）、P2 端点（REQ-9..15）、P3 MP4（REQ-16..20，除下述 REQ-17 未提交视频批次回滚等待口径外）、REQ-23 音轨矩阵、REQ-24 失效传播/恢复/合并的媒体与音轨面全部保留。REQ-24"分辨率变化/crop 越界 → 停路"保持（SDD NAT-04 区域条款；运行期码 = `E_TARGET_LOST`）。**REQ-23 音轨矩阵不因 009A 弱化**：**区域零音源在桌面、托盘与直接 Rust 全入口拒绝**——核心 ✥ `crates/sr-pipeline/src/route.rs:1976-1981`（`is_region && audio.is_empty()` → `RouteError::TargetInvalid`，现状码 `E_TARGET_LOST` ✥ :218，A 不改该映射）、桌面 ✥ `src-tauri/src/commands.rs:1466-1475`（`E_INVALID_AUDIO_PLAN`）、前端预检 ✥ `ui/app.js:881-886` 均保持；**纯视频仅由既有 window/headless 路线覆盖，不新增区域纯视频成功路径**（SDD T-S13）。

**002 REQ-17 的限定迁移**：保留“仅批量回滚侧显式取消/丢弃后台收尾”“取消与提交串行化”以及通用 `wait_finalized` 契约（002:91 后半）；仅未提交视频批次的“返回失败前确认 sidecar 已回收”无界等待由 SDD PH-06 的单一 2s 窗与 OWN-04 `cleanup_pending` 取代，原终局错误保留，返回后新视频 Start 是否拒绝仍只按 START-01。正常收尾与 `wait_finalized` 不变。002:138 的 `it_batch_rollback_no_late_commit` 迁移为两分支：2s 内证实释放 → `cleanup_pending=false`；未证实 → `true`。两分支均断言无迟到成品且原终局码不变；pending 分支另验证迟到释放前后新视频 Start 的准入结果。夹具注入点改为 D 已取得自有录制 sidecar 后注入确定性终局：分别在 2s 内证实 sidecar 已退出、返回后证实 sidecar 退出；pending 支在迟到释放后复核最终清理，不再依赖第二路无效 HWND 在 B 阶段失败来证明 D 资源回收。普通 `wait_finalized` 与独立 remux 取消回归保持不变；`it_wait_finalized_timeout_not_cancel` 原样保留。

## 4. 008 PRD 迁移（AC-1 / AC-8）

### 4.1 008 PRD AC-1（before 原文，`docs/prd/008-browser-viewport-recording.md:31`）

> AC-1 正确 fit | 给定有效源帧及固定画布，当等比 fit 时，内容保持比例并尽量占满画布；不得把比例粗量化为 0.5 的倍数。应有一维贴合画布，不能无故在四周留下额外黑边；普通投影只允许不到 2px 的取偶误差。若非限制轴投影 <2px，保留既有 2px 最小值并允许该轴比例偏差，包括极端比例和极小画布，不宣称该例外完美保持比例。

影响：009A 获批后，"固定画布"前提被"随源比例输出"取代；AC-1 的 fit 语义仅作为**历史证据**保留（008-A converter Green 是历史事实，不改写）。009A 的量化是"短轴偏差严格 <2 输出像素、无 min-2 例外"——迁移后不得引用 008 AC-1 作为 009A 几何的依据。

### 4.2 008 PRD AC-8（before 原文，`docs/prd/008-browser-viewport-recording.md:38`）

> AC-8 不回归 | A/B 不改变既有音轨选择、应用隔离口径、光标设置、FPS、分段/收尾/恢复语义及其他录制路；保留整窗与显示器的固定画布模式、区域实际尺寸模式。不得借本需求修改未完成的 007 B3 测试/后端或覆盖用户已有改动。

影响："保留整窗与显示器的固定画布模式"与 009 冲突——**不会被 009A 静默取消**：PRD 009 v2（2026-11-24 批准，AC-1..10 文字含"不拉伸、不裁切铺满，不套固定 16:9 画布"）即是用户对该保留条款的显式变更决定，迁移文本须如实引用本 AC-8 原句说明依据。其余"音轨/隔离/FPS/分段/收尾/恢复不回归"继续有效（SDD REQ-7）；007 B3 不修改的禁令保持（§9）。**AC-8 "区域实际尺寸模式"逐项迁移**：确认 **149×149** 完整物理选区（含奇数边）后，Original 档独立期望输出 **148×148**（SDD GEO-01 量化），并以解码像素验证四边/四角；**绝不以"输出尺寸 == 选区"作为通过条件**；选区确认 oracle 与输出 oracle 分开（与 §8.7 d4/d14 同口径）。

### 4.3 specs/008 prospective Superseded（草案文本，仅在 009A 获批后生效）

```text
# specs/008-canvas-fit-correction.md 头部拟增（未来授权同步时）：
Superseded: 2026-XX-XX 由 specs/009a-source-aspect-output.md 取代
  （仅"固定画布作为全模式输出语义"部分被取代；009 里程碑 B（取消/清除/重选/P4）
   以 specs/009-source-aspect-and-region-cancel.md（R9 草案）为设计来源另行送审；
   本规格的历史评审/冻结/验收记录保持原样，008-A 最终验收 BLOCKED 的历史结论不因
   取代而改写；四个冻结测试的历史证据地位见本文 §7/§8.3。）
```

- 生效条件：009A SDD 正式评审 APPROVED + 用户批准 + 用户对 008-A 退役门的单独批准（§7）。
- 生效前：`specs/008` 全部现行效力保持。
- **永不改写**：`docs/milestones/008-tdd-a-*.md`、`docs/reviews/008-canvas-fit-review-2026-11-13.md` 及其中记录的哈希、日志、BLOCKED 结论。

## 5. 现行 `docs/design/ui-spec.md` 迁移（before 节选 → after；A 范围八行）

before（观察，R9 提案 §4.4 摘录）：§2 配置区（:44）「右=录制配置（画布、帧率、区域画质[仅区域]、光标、范围边框[仅区域]、音轨模式、音源、输出目录）」；§3.5（:125-126）「1. 保留"输出画布 / 帧率"行。存在区域目标时，在其下显示：『区域尺寸由选区决定：{w} × {h} 物理像素（向下取偶）；"输出画布"不影响区域录制，不缩放、不补边。』」；§3.5 开始摘要（:140-141）「混合目标须分别写"窗口/显示器画布 1920 × 1080"与"区域 1280 × 720 / 高清"，不将画布或画质跨作用域描述。」「详细摘要补充「区域输出为最终物理尺寸；画质只调整编码质量；帧率与光标为本批视频路共用配置」。」；§4 命令映射（:170）「开始录制（录屏）| `start_routes({routes})` | 每选中目标一路；全成功或回滚。区域路携带 `region_options:{quality,show_border}`」。

after（009A 获批 + 授权 TDD 同步后；**仅以下八行属 A**。:170 的节选省略了 `video.cursor` 与 `stripUiMeta`，保留面见下表）：

| before 子句 | after（映射 009A SDD/设计稿） |
|---|---|
| 配置区「画布」控件与开始栏"窗口/显示器画布" | 替换为共享**输出分辨率**档位（设计稿 §2.1 精确文案）；开始栏短摘要只报共享档位，展开摘要与配置区复用同一批计划行，或相同计划键且属于当前查询实例的按行回执（SDD §3.8）。UI 不自行计算 |
| §3.5-1 区域"向下取偶"提示 | **退役**：改为「区域尺寸由确认选区决定：{w} × {h} 物理像素（含奇数边界）；输出按所选档位计算」——不吸附 |
| §3.5 开始摘要 :140「混合目标须分别写"窗口/显示器画布 1920 × 1080"与…」 | **退役"窗口/显示器画布"**：短摘要只报共享档位；混合目标的画质/音轨描述保留；展开摘要逐路复用计划行（设计稿 §2.2、SDD §3.8） |
| §3.5 开始摘要 :141「区域输出为最终物理尺寸；…」 | **更正**：区域输出 = 精确裁剪结果按档位量化（SDD §3.1、§3.8），不再是"最终物理尺寸"；"画质只调整编码质量；帧率与光标共用"保留 |
| §4 命令映射「开始录制（录屏）\| `start_routes({routes})` \| 每选中目标一路；全成功或回滚。区域路携带 `region_options:{quality,show_border}`」 | 更新为 `start_routes({ routes, tier })`：每选中目标一路；全成功或回滚；每路携带 `expected_source`（界面显示源尺寸）；失败为结构化 `StartFailure`；区域路的 `region_options:{quality,show_border}`、`video.cursor` 与 `stripUiMeta` 只剥离 `_ui_*` 均保留。另增一行只读命令 `plan_video_sizes({ tier, targets }) → { rows }`（开录前逐路尺寸计划；SDD API-02/API-04） |
| §3.5 :139 区域短摘要示例「区域 1280 × 720 · 高清 · …」 | 尺寸数字不再表示最终物理尺寸。短摘要只报共享档位；画质、fps、光标、边框、隔离标签保留。展开摘要用计划行（SDD §3.8） |
| §3.5 :142「画质、边框、cursor、fps 均进入签名；配置变化使已展开的确认失效」 | **保留**这些签名字段。A 的实际启动点击另冻结计划键与选择实例（SDD §3.8），不删除本句 |
| 原生范围边框 :158「几何锚定实际取偶 crop」 | 获授权同步 ui-spec 时改为锚定实际裁剪矩形。A 不改 007 源码、不改边框协议 |

A 范围外的 ui-spec 行（OverlayRef 接线、Esc 取消按钮补充）随 B 迁移；`region_recording.rect` 现状口径（`ui-spec.md:144-147`）**在 A 保持为物理选区口径**——卡片展示选区物理尺寸，非成品输出尺寸；成品输出另由冻结输出独立验证：**149×149 选区与 148×148 输出分别验收，四边由解码像素验证**（§4.2/§8.7 同口径：选区 oracle ≠ 输出 oracle）；manifest schema 不变。`§3.4 "≥10×10"` 客户端阈值保留为**拖拽误触阈值**（=`MIN_CLIENT_PX`），非权威最小值（权威最小 = P1 双下限）。

## 6. specs/007 只读重叠说明（不改写、不实现）

specs/007 的以下条款与 009A 存在**范围重叠**，仅在此声明重叠与保留意图，**不改写 007、不实现其内容、不解冻其门**（原文摘录，R9 提案 §4.5 只读转述）：

> `specs/007-region-recording-controls.md:24-31`（REQ-2..9 摘录）：**REQ-2**「区域仍按最终向下取偶、至少 64×64、同一显示器内的物理 crop 尺寸编码，不缩放/补边。…每路启动冻结画质、fps、cursor 和边框选项」；REQ-3 光标唯一开关；REQ-4 录制期细边框默认关闭、1–2 物理像素、无填充、鼠标穿透；REQ-5 提示窗口必须被所有同时录制的 WGC 路排除；REQ-6 边框事务与生命周期；REQ-7 权威状态与错误；REQ-8 兼容与范围（不新增包或 Cargo 功能项）；REQ-9 UI 与文档同步。

> `specs/007-region-recording-controls.md:69-77`（摘录）：启动顺序（含托盘重放）：「验证整批 → 分配 ids/tokens → 准备隐藏边框 → 启动管线 → 挂停捕获 hook → 确认每个边框显示 → 一次提交整批到 CommandsState → 发布成功快照/事件 → 记住配置并返回 ids」；`on_capture_stopping` 单一 one-shot hook；`RouteSlot` 协议；prepare/show 确认限 2s；停止原因以 `Shared.stop_notice` first-write-wins 为权威。

重叠处置（获批后的授权同步中处理，本文只声明）：
- 007 REQ-2"向下取偶/至少 64×64"与 009A REQ-6"奇数保留 + P1 双下限"冲突——迁移文本获批时须引用本节说明变更依据。
- 007 启动顺序/边框确认门与 009A 单一提交事务（SDD START-03）共存：提交事务不替代边框 prepare/show/commit_if_shown 门，锁序在授权 TDD 同步的实现计划中固定（007 §3.3.1「保留 `snapshot_lock → routes` 顺序」条款不被 009A 改写）。
- 007 REQ-5 边框排除与 009A 泵的会话/帧池面无契约冲突；009A 不修改边框排除行为。

## 7. 投影锚定批准点与 008-A 退役独立批准门

### 7.1 投影锚定批准点（需随 009A SDD 一并批准）

009A SDD §3.1 的量化以"**实际偶数 outL**"为投影锚（`outS = floor(u64(outL)*S/L) & !1`；不变式 `0 <= outL*S - outS*L < 2*L`）。示意：7×6 → Original → 6×4（偏差 8/7 ≈ 1.14px < 2px，判合法）。该锚定选择影响逐档位输出尺寸（例如 3000×2000 → ≤1280 档得 1280×852），须在正式评审与用户批准中显式确认；未确认前按未批准草案对待。

### 7.2 008-A 退役独立批准门（`canvas.rs`；内容与 R9 提案 §6 一致，仅换引用）

**身份证据（2026-11-20 父会话全文源审实测；本文如实转述，不重算、不归档——文档记载）**：

| 对象 | 字节 | SHA-256（64 位十六进制） | 对照 |
|---|---|---|---|
| `crates/sr-capture/src/canvas.rs` 整文件（FULL，当前工作树） | 19,864 | `2442177445E5E48DDEE8C541B1C9FC3DB26F4FE9F098E650383718D790D4C5F8` | == `docs/milestones/008-tdd-a-green.md:30` |
| 生产前缀（前 7,789 B；Green 最终前缀） | 7,789 | `0433FB38C2AA65FA28A8A2375FF2D45A71DF539622888EA759A819B39DF55CDF` | Red 基线前缀 7,258 B（`F02BC60D…06A2B`，`008-canvas-fit-review-2026-11-13.md:49`）；Green 生产改动使前缀 7,258 B → 7,789 B |
| 冻结测试后缀（文件末尾 12,075 B） | 12,075 | `4BD7702574D4C3A365C7B09A7D122A2D0E147245FE21B0E74687FFFAD6D34FFA` | == `008-tdd-a-green.md:32`、评审 :49 |

边界只有一套一致的事实：生产前缀为字节 0..7,788；字节 7,789 为换行符；`#[cfg(test)]` 标记自 UTF-8 字节偏移 7,790（零基）起，位于源文件第 169 行；文件末尾 12,075 B 即冻结测试后缀。

**退役流程（仅在用户显式批准后执行；本文不执行任何一步）**：
1. **先归档（正文逐字节原文，元数据分离）**：创建 `docs/evidence/008/canvas-008A-retired.rs.txt`（正文必须与当前 19,864 B 原文件逐字节完全一致，不得前置任何头/注释）与 `docs/evidence/008/canvas-008A-retired.metadata.md`（独立 sidecar 元数据：三项哈希与字节数、行数、前缀边界、`#[cfg(test)]` 偏移/行号、末尾后缀、来源行号引用）。归档为不参与编译的历史非编译证据；仅在未来授权变更中创建并随授权提交进入版本控制；**本文无任何提交授权、现在不创建**。
2. **后退役**：删除/替换活文件中的 `CanvasConverter` 生产路径与四个同文件测试；不得"只为让旧测试可编译"留下死的画布路径或测试专用 capture 路径（009A REQ-1 无遗留路径条款）。
3. **四测试处置**：`unit_canvas_scale_pixel_geometry`、`unit_canvas_fit_margins_cleared_after_change`、`unit_canvas_zero_size_then_restore_no_stale`、`unit_canvas_same_geometry_updates_pixels` **仅历史退役、逐字节完整保存于归档，不重写、不弱化、不在新位置复活**；009A 新契约由独立 `unit_009a_*`/`unit_009_*` 测试编码（SDD §5）。
4. 归档完成后在迁移同步提交中记录归档文件路径 + 哈希，与上表对照。
5. **回滚**：若后续批准撤销退役，回退 = 用归档正文（逐字节原文）还原 `canvas.rs`，并按同一授权决定保留或移除归档/清单记录；**禁止** `git reset` / `checkout -- .` 等破坏工作树其他未提交改动的操作。

**冻结条款**：在退役批准落地之前，`canvas.rs` 保持 008 现行字节冻结（任何 009A 相关工作不得触碰该文件）；**现在不写任何归档文件**；不允许未批准状态下提前删除或半退役。

## 8. 测试迁移清单（细节化；逐 fixture 具体化；25 行不丢弃）

### 8.1 四个 canvas 测试（历史退役）

见 §7.2 第 3 条。其固定画布 bbox/offset/黑边期望**不迁移**到任何新测试（新测试期望按 SDD §3.1 矩阵测试侧独立硬编码）。

### 8.2 `sync::it_window_resize_canvas_stable`（`tests/sr-itests/tests/sync.rs:1384-1487`；R9 观察：现状断言 `(w,h)==RESIZE_CANVAS` 1280×720@30、段参数恒定、整文件可解码、时长覆盖最小化段）

| 旧意图 | 新测试 | 说明 |
|---|---|---|
| resize 后画布恒 1280×720（固定画布续录） | 同比例/最小化续录面由 `it_009a_same_aspect_resize_retains_frozen_output`（T-L2-04）显式保留承接；同比例低于冻结输出停路面由 `it_009a_same_aspect_below_frozen_output_stops_route_only`（T-L2-05）承担；恢复幕次运行期观测由 `it_009a_runtime_recovery_episode_route_only_latency`（T-L2-06，默认 `#[ignore]`）承担 | **旧"resize 一律继续录制且输出恒定"意图显式废止**（用户已在 PRD AC-5 选择"停止并保留"，且 P2/P3 已设定）；此意图丢失是本次迁移的明示代价，不是遗漏 |
| 8:3 比例变化仍续录（sync.rs:1421-1426） | 比例变化触发停路 + stop_notice + 有效内容保留：`it_009_aspect_change_finalizes_valid_content_without_frame_padding`（T-L2-02） | 同上 |
| 最小化/恢复不结束录制 | 保留（零尺寸跳过不出帧契约不变） | 覆盖面保留 |
| 段参数恒定/可解码/时长 | 保留（冻结几何保证） | 覆盖面保留 |

### 8.3 逐 fixture 具体迁移表（R9 提案 §7.3 的 25 行，A 范围内继续有效；本文只盘点+提议，不授权改写；**25 行全部保留**）

通用规则（获批后适用）：
- **窗口功能夹具**：拟议 **Original 档 + 受控原生窗口几何使实测捕获源≈旧画布像素**（如 640×360 / 320×180 客户区窗口）→ 旧像素预算**不膨胀**；受控几何无法在安全授权时段建立 → 如实 **BLOCKED**，不得以客户端猜测值代替。
- **显示器夹具**（物理显示器不可缩放）：实测显示器源 + **最低可用 ≤1280 档**；新像素预算**显式变更**并如实标注；硬件不可用 → **BLOCKED**，不静默增大负载。
- 断言原则：成品输出尺寸断言 = **源推导期望**（SDD §3.1 公式/矩阵，测试侧独立硬编码），不断言旧 16:9 画布值；音轨数/隔离/FFT/采样率/容器/同步/码率/时长/合并/恢复断言**全部保留不变**。
- **LOAD-1080P 行**（行 9/17/19/20/21，P5）：每行命名精确"原生源+档位"食谱 + 共享 helper 前置条件；helper 逐运行验证精确原生几何/档位，未验证即 UNMEASURED/BLOCKED；"足够大"不是证明（如 2560×1920 在 1920 档得 1920×1440，不是 1920×1080）；更大的受控窗口原生输入成本需单独未来授权。

| # | fixture 文件:行（观察） | 目标 | 现画布 | 拟议源/档位/输出断言 | 负载与保留检查 |
|---|---|---|---|---|---|
| 1 | `audio_isolation.rs:818/949`（640×360） | Window | 640×360 | 受控窗口实测源≈640×360（Original，几何恒等）→ 断言输出=实测源偶数量化 | 隔离 FFT/轨数/时长全保留 |
| 2 | `audio_m6.rs:1120`（640×360） | Window | 640×360 | 同上 | 纯音频+视频组合断言保留 |
| 3 | `container.rs:387`（640×360） | **Monitor 0** | 640×360 | 实测显示器源 + ≤1280 档（预算显式变更；不可用→BLOCKED） | MP4 容器/轨数/时长断言保留 |
| 4 | `container.rs:829/1034`（320×180） | Window | 320×180 | 受控窗口实测源≈320×180（Original）→ 几何恒等断言 | 容器断言保留；`:1034` 外部占位必须位于第一路同一预留成品路径，并在 D 阶段该预留与占位均确实存在后注入确定终局；保留占位内容不变、无自有迟到成品，清理完成后复核哨兵字节及无自有临时物 |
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
| 18 | `sync.rs:1384-1487`（RESIZE_CANVAS 1280×720；AnimWindow 640×480→resize） | Window | 1280×720 | §8.2 专项：同比例/最小化续录 + 低于冻结输出停路 + 比例变化停路（源推导期望） | 段参数/可解码/时长断言保留 |
| 19 | `sync_dual.rs:763`（双路窗口同步）**LOAD** | Window×2 | 既有双路负载 | **LOAD-1080P 食谱**：两受控窗口**实际原生 WGC 几何各恰为 1920×1080** + `Original`；共享 helper 前置逐运行验证，未验证 → UNMEASURED/BLOCKED | 双路 A-V 同步/漂移断言保留；无"足够大"替代 |
| 20 | `soak.rs:504-505/523/537`（SoakWindow **900×520 ×2**）**LOAD** | Window×2（**纯视频**，`audio: vec![]`） | 1920×1080 | **LOAD-1080P 食谱**：两受控 SoakWindow **实际原生 WGC 几何各恰为 1920×1080** + `Original`；共享 helper 前置逐运行验证，未验证 → UNMEASURED/BLOCKED；这是**更大的捕获输入**（相对旧 900×520 窗口），需单独未来用户预算/运行授权；**音频形态保持纯视频不混写** | 双路 FPS/码率/时长/整文件解码/分段/内容断言保留；**不声称 A-V 同步或音频隔离**（该行 `audio: vec![]`，隔离断言不适用） |
| 21 | `soak_dual.rs:242` **LOAD** | **Monitor 0 ×2**（**App 音源**） | 既有负载 | **LOAD-1080P 食谱**：同真实 Monitor 0 两路 **实际原生 1920×1080 + `Original`**（**不是 Window、不是 1280 替代**）；仅当个别物理模式被单独证明时可选显式有限 `2560×1440 + Cap1920` 或 `3840×2160 + Cap1920`；不改显示模式；共享 helper 前置逐运行验证，未验证 → UNMEASURED/BLOCKED；**音频形态保持 App 音源不混写** | 双路负载/资源观测保留 |
| 22 | `region_quality.rs:64-82`（argv 断言） | — | — | **保留失败语义**：`-s {W}x{H}`=冻结输出、`-pix_fmt nv12`、`-vf/-filter:v/-scale` 禁止——非"仅 DTO 文本"；含实测 quality×fps 矩阵 | argv 断言逐字保留 |
| 23 | `ffmpeg_args_snapshot.rs:363-375`（argv 禁用） | — | — | 同上：禁用清单 `-crf/-cq/-global_quality/-qp/-vf/-filter:v/-scale` 保留；`-s`/`-b:v`/GOP 断言按冻结输出/生效码率更新期望 | 快照断言保留 |
| 24 | `tools/ui/settings-sample-rate.mjs:230/482/504`（mock start DTO 320×180） | mock | 320×180 | mock 按新契约返回计划行（`plan_video_sizes`；不猜真实 WGC 尺寸） | runner 五态断言保留 |
| 25 | `tests/ui/region_controls.test.cjs` | — | — | **007 BLOCKED，不触碰、不适配** | — |

**fixture 附加规则**：其他功能夹具可用源推导精确形状但必须保留独立维度断言、音频/同步/隔离、编码器拒绝与零记录产物检查；受控窗口夹具仅在验证精确偶数几何后才假定实测源 640×360/320×180 + Original；不发明 320/640 上限；不静默增大捕获像素预算。超出既有授权预算的输出资源成本（含更大受控窗口输入）必须显式报告并 BLOCKED。无 SAR/setsar/滤镜；有效 SAR 1:1 / DAR=冻结 W:H 以真实 MKV/MP4 证明，否则 BLOCKED + 最小元数据提案。L2 真实媒体、整文件解码、硬件/源证明另行授权。

### 8.4 UI / mock 层

- `ui/api.js`：real/mock 双接线同步 `plan_video_sizes` 与 `startRoutes`（携带 `tier` 与 `expected_source`）；mock 的启动失败按 `StartFailure` 结构化抛出（✥ `ui/api.js:448,461` 现为字符串）；mock 不得猜测真实 WGC 尺寸；`tools/ui/settings-sample-rate.mjs` start DTO 随迁（行 24）。
- `ui/region.js` + `ui/region-geometry.js`（**A 仅限两项**）：record 路径偶数吸附与吸附尺寸展示**退役**（精确奇数物理矩形保留并确认；源尺寸与拟输出尺寸分开展示——设计稿 §2.2/§8）；`MIN_CLIENT_PX = 10` 保留为拖拽误触阈值。OverlayRef/取消按钮接线属 B。
- `ui/app.js`：输出分辨率档位控件、逐路计划行、六状态开始门禁、Start 点击重查比较、ERR-05 失配重建、ERR-07 行处置、`E_START_CANCELLED` 静默退出、启动忙碌禁用（仅实际启动点击）、计划键绑定、比例变化卡片呈现、`StartFailure` 提示（SDD §3.8/API-04）；零音源预检保留；`ui/api.js:109-120` real 接线同步。
- 比例变化卡片呈现逐字引用冻结设计 §3（不弹全局阻塞窗、保留既有成品路径、仅有实际恢复信息时显示恢复入口）；SDD §3.8 只作引用，不复述文案。

### 8.5 生产包装/注册/协议面盘点（A 变更面）

| 面 | 位置（观察） | 009A 变更 |
|---|---|---|
| 单路/批量启动包装链 | `route.rs:660-811`（R9 F25 观察） | 收敛同一核心协调器（B/C/D/死线/单次 commit）；旧签名去留由授权 TDD 决定；canvas_w/h 消费面删除 |
| 编码器实际尺寸探测 | ✥ `route.rs:2006-2023`（区域真实裁剪尺寸探测）、`:2143-2153`（`VideoPipeSpec`；窗口/显示器 `canvas_w & !1` 二次取整） | 二次取整废除：`video_pipe_spec_from_frozen` 唯一生产构建器消费冻结值（SDD T-S12） |
| 桌面命令/托盘 | ✥ `commands.rs:941-978`、`:1104-1116` | 单段 start_routes + `tier`/`expected_source`；配方 = routes（剥离 expected_source）+ tier，仅成功提交序写入；托盘重放无比较；A 新增后端启动准入（START-01）；`stop_all` 对未提交批次登记取消（✥ commands.rs:1070-1102 现仅扫描已发布槽位；SDD START-05） |
| UI 入口/接线 | ✥ `ui/app.js:853-897`、`ui/api.js:109-120` | Start 点击重查比较 + 计划行展示 + `expected_source` 透传 |
| 命令注册 | `src-tauri/src/lib.rs:417-449`（R9 观察，含 region 命令组） | 新增 `plan_video_sizes`；region 命令组 A 不改（OverlayRef 化属 B） |
| 区域运行期 watch | ✥ `route.rs:1646-1661,2695-2713`（F33：display_device/GDI+原点+尺寸期望；查询失败=噪声；真实失效→`E_TARGET_LOST`） | **语义保持**；守卫顺序显式化：区域严格守卫先于通用比例分类、先于 below-output 分类（SDD NAT-04/T-S11） |
| 捕获选择器 | `crates/sr-capture/src/wgc.rs:256-268,289-311`（R9 F31：两处 `Monitor::from_index`） | **A 不替换**（序数保持现状；HMONITOR 绑定替换属 B/P4）；A 新增的仅是 §3.7 无会话测量路径 |
| 逐输入失败站点 | `route.rs:2322-2331`/`2521-2523`/`2554-2556`（R9 观察） | 失败归属按 SDD OWN（先信号全部再观察全部）；站点语义保持 |
| 区域确认载荷 | ✥ `src-tauri/src/region.rs:43,65-66,314-373`（REGION_MIN_SIZE=64、"已向下取偶"rect、snap+单屏校验） | snap 退役 → 精确奇数矩形；最小值校验改"精确选区每轴 ≥64"（P1 前半）；量化输出下限在计划/启动面判定（ERR-03） |

### 8.6 `tools/ui/region-record.mjs` 显式处置（**本文只描述处置，不执行 runner、不启动浏览器**；观察 ✥ :195-344 + R9 F36 :345-460）

- **入口/模式（迁移项）**：runner 提供真实 Node-only 模式：**默认无参数调用即为 Node-only**，在静态断言/Node VM/纯几何后**必然 `process.exit`，绝不进入 `findChrome`、静态服务或 Chrome spawn**；Chrome/CDP 段只由显式 `--browser`（或等价 opt-in）启用，缺少 opt-in 时任何 `findChrome`/CDP/端口探测调用都是失败；两段授权互不暗示，默认测试命令不得启动浏览器。

| 断言面（观察行号） | 现状 | A 处置 |
|---|---|---|
| request-ID-only IPC/注册静态断言 `:201-235`（含 `:236-239` `REGION_MIN_SIZE=64`） | request_id 关联；注册断言含旧命令组 | **A 保持 request-ID 面不变**（B 才迁移 OverlayRef）；**64 下限断言保留并扩展为 P1 双下限 oracle（选区 ≥64 且量化输出 ≥64）** |
| 生产 app.js stale 事件过滤（Node VM）`:246-311` | request_id 相等过滤（旧 id 忽略、当前 id 接受并清理、stale cancel 不清当前目标） | **保留**（现状即 A 行为；B 迁移过滤键为 generation/ref 时另行处置） |
| 偶数吸附断言 `:321-328`（`snapPhysicalRect` 149→148、`evenFloor`） | even snap 语义 | **退役**：由"**精确奇数物理选区确认（149 不被改写）+ 独立输出量化**"双 oracle 替代（选区确认与档位输出分别断言，SDD GEO-03/GEO-04）；`:321-323` **DPI/负原点 client→物理换算断言保留**；`:327-328` **单屏包含/跨屏拒绝断言保留** |
| record 不走截图命令排序断言 `:216-224` | record 分支先于截图调用返回的排序守卫 | **保留**（record 绝不进截图命令） |
| Chrome/CDP 启动 + 假 Tauri 网关 `:330-379`（R9 F36） | findChrome + 静态服务 + headless Chrome + 假 `__TAURI__` 网关 | **录制及 B 的 CDP 场景不处置**：仅显式 `--browser` opt-in 且**本轮不执行**；A 的截图 CDP 场景是例外，但也本轮不执行；`:391-449` 中 OverlayRef/remap 映射与跨屏 CDP 独立用例推迟到 B（`:414-423` 除外，见本行末）；其中 `:391-412` 的"拖拽显示吸附后 148×148"与"确认载荷 149×149 由后端取偶"两条断言在 A 后**不成立、不适用**（A 确认并显示精确 149×149，SDD §3.8/API-05），不作为 A 的回归依据；该段随 B 的浏览器段授权按 A 口径改写；`:414-425` 的 screenshot 正向路径（截图确认走 `take_region_screenshot`、不经录制确认）不需要 OverlayRef，**属 A 的截图回归面**。`:408-412` 的 149×149 是录制确认，A 后不再由后端取偶。截图证据分三面：(i) Node VM（SDD T-J06，默认无浏览器）只证 IPC 排序、client→物理换算与未吸附矩形；(ii) CDP `:414-425` 只证浏览器内 IPC/坐标，不作 PNG/像素证据；(iii) 真实 PNG/像素由 §8.7 的 region-e2e a2–a4/b1 在独立 GUI 授权下证明，与 d 系列及本 runner 的 `--browser` 授权互不暗示 |
| 几何纯函数 `:313-328`（生产 region-geometry.js，Node VM） | `clientRectToPhysical`/`snapPhysicalRect`/`evenFloor`/`rectInsideMonitor` | `clientRectToPhysical` 与 `rectInsideMonitor` 断言保留；`snapPhysicalRect`/`evenFloor` 的录制路径断言退役。截图路径本来就不调用 snap，仍提交未吸附矩形（SDD T-J06） |

- 迁移后 runner 的执行授权分区：默认/Node-only 恒在 Chrome 启动前退出；Chrome/CDP 段必须单独显式 `--browser` 授权，两者不互相暗示。A 的 CDP 截图场景必须能独立初始化与选择，不执行录制或 B 用例，并断言截图 IPC 与未吸附物理矩形；不得以旧录制 148×148 断言作为前置。
- `tools/probe-region-geometry.js` 保持独立坐标回归，不并入本 runner 处置（PRD §6 第 4 条）。本 runner 处置为新增迁移行，不替代 §8.3 全部 25 个 fixture 行。

### 8.7 `tools/e2e/region-e2e.ps1` 真实 GUI 回归处置（R9 提案 §7.7 承接；本轮不执行；观察锚 `:395-556`）

现状观察（✥ :395-454 复核 + R9 观察）：真实 UI 入口打开覆盖层（`:403-415` d0/d1/d1b）、开始/停止与成品产出（`:417-449` d2/d3）、`d4` 以"成品尺寸 == 覆盖层确认尺寸"为 oracle（`:451-463`）、`d5` 容器/时长、`d6` 音轨数、`d7` 解码帧像素、`d8` 系统音轨 660Hz、隔离场景 `d9-d15`（`:491-556`）独立音轨 FFT 断言。

| 现 oracle | 处置 |
|---|---|
| `a0–a4`/`b1` 截图正向与 Esc（`:254-322`） | **保留为 A 的独立截图 GUI 门**：a2 生成 PNG、a3 PNG 物理尺寸 = 拖拽矩形、a4 无遮罩污染、b1 Esc 无新文件无残留；执行需独立未来安全时段授权，与 d 系列及 region-record `--browser` 授权互不暗示；不得以 d4/d14 或 record 148/149 断言替代 |
| `d4`/`d14` 成品尺寸 == 确认尺寸 | **替换**：选择 oracle（精确奇数物理矩形，`d1b`）与输出 oracle（由确认矩形 + 所选档位按 SDD §3.1 独立计算的期望尺寸，测试侧硬编码）分开；不再要求输出等于选区；**例：确认完整 149×149 物理选区，Original 档独立期望 148×148，四边/四角以解码像素验证** |
| `d2`/`d3`/`d5`/`d6` 真实入口/成品/容器/音轨 | **保留**（真实 UI 开始/停止、MKV/时长、音轨数） |
| `d7` 解码帧像素 | **保留并扩展**为独立像素 oracle（选区内外/四边/角/非零偏移；不依赖尺寸相等） |
| `d8` 660Hz 正例；`d9-d15` 隔离 FFT/单轨 | **保留** |
| hide/composition 与 listener-before-Open 序列 | **保留**（hide → `wait_for_composition()` ≥150ms → 交付；监听先于 Open；R9 观察锚 `region.rs:408-445,712-719` 不动） |
| 未执行 | 本轮**不运行** PowerShell/Chrome/FFmpeg/应用；真实 GUI 回归仍需未来显式安全时段授权 |

迁移后不得以"输出尺寸等于选区"作为区域正确性的唯一证据；真实入口/音轨断言不得因 oracle 拆分而删除。

## 9. 007 阻断面与编译影响报告要求（不伪造绿）

**007 阻断面（不变）**：`src-tauri/tests/region_border_windows.rs` 与 `tests/ui/region_controls.test.cjs`：**BLOCKED、禁止 009A 触碰**。009A 的 DTO 变更可能造成其编译/运行影响，只报告，不修改、不"顺手适配"。007 root C57 / b3 测试 + `specs/007` 不动（§6 只读重叠）。**007 编译真相**：当前 87FA 为未编译的 cfg(test) 门（保持关闭，未运行）；历史 42 errors 属旧 B94F 记录，**不是**当前已知编译失败。默认处置：保持 blocked。

**编译影响报告要求（009A TDD 各切片完成后必须报告；未跑即如实标注，不得以聚焦绿冒充全绿）**：
1. 受 DTO/几何变更影响的生产 crate 清单（预期：`sr-capture`、`sr-pipeline`、`src-tauri`；`sr-enum`/`sr-core` 不在 A 变更面，若实际波及则如实报告）与逐 crate `cargo check --locked --offline` 结果。
2. **区分两个编译面**：007 阻断的 `#[cfg(test)]` 单测面（保持 BLOCKED，如实记录错误面，不运行、不声称"编译通过（带过滤）"）；**生产库** `cargo check -p screen-rec --lib` 是独立问题，由独立构建脚本在后续授权时执行。
3. 新拟议测试目标（`--test video_geometry_009a` / `video_start_009a` / `video_admission_009a`）按目标隔离编译，不得连带编译其他 007 测试目标。
4. 受影响测试文件的编译影响，区分"已迁移"、"待授权迁移"、"BLOCKED（007）"三类。
5. 全工作区/全 fmt/真实回归是 Implemented 的前置（当前 BLOCKED 不豁免、不局部验收）；所需真实 window/monitor/region 媒体验证为 Implemented 必要条件，缺失即 BLOCKED。
6. 证据按"观察（命令+输出）/文档记载（引用）/推断（代码推理）"分类标注；引用 008 既有证据仅作历史对照。
7. **锁定依赖观察边界**：无会话测量（interop + `Size()`）与原生泵均为源码面观察，**compile/OS/runtime UNPROVEN**；实现切片先编译验证；本仓库清单未声明 `Graphics_Capture`/`Win32_System_WinRT_Graphics_Capture`，但锁定依赖 windows-capture 2.0.1 已向共享的 `windows` 0.62.2 包请求（✥ registry `Cargo.toml:86,108`、`Cargo.lock:4611-4634`），按 feature 统一推断可直接命名该路径（推断，未编译验证）；仅当编译验证证明确需修改清单（新增 feature/依赖）才停下请求用户批准（SDD §3.7 条件性 OPEN-6），不猜 API、不自动加、不以测量替代权威首帧。

## 10. 版本/日期同步规则

`specs/001`、`specs/002`、`specs/008`、`docs/prd/008`、`docs/design/ui-spec.md` 的 Status/Version/Updated 仅在**未来获授权的 TDD 同步**中按 §2-§5 落地更新；本文与 009A SDD 不触发任何此类更新。历史里程碑/评审文档永不改写。PRD 009 与 design 009 保持字节冻结；R9 草案两文件原样保留（B 的设计来源）。

## 11. 风险与有界工作

| 风险 | 处置 |
|---|---|
| 无会话测量编译/OS UNPROVEN（本仓库清单未声明该 feature，锁定依赖已请求） | 条件性 OPEN-6：先编译验证；确需修改清单（新增 feature/依赖）才停下请求用户批准；不可行且未获批 → 设计阻断 STOP（§9 第 7 条）；测量失败 → 行 `unavailable`，不以 client rect/DEVMODE 替代 |
| 原生泵编译/OS/回收 UNPROVEN | 先编译验证；不可行 → 设计阻断 STOP（§9 第 7 条） |
| 暂定尺寸与首帧不一致常态化（窗口频繁 resize） | PRD §8.3.3-4 双闸（Start 点击重查 + 首帧权威）；失配零成品发布 + 同形 `rows` 重建摘要；无轮询 |
| DTO 变更波及大量测试构造点（§8.3） | 逐文件按表迁移；负载不膨胀不降级；soak/sync_dual/soak_dual 保持精确食谱实际像素率；不可得 → BLOCKED |
| 桌面零音源拒绝被测试倒逼弱化 | REQ-23 保持：区域零音源全入口拒绝（三锚点 ✥）；T-A04/T-S13；纯视频仅既有 window/headless 路线 |
| 期限被迟到可读帧撤销 | §0 P3 单调截止 + OWN-07 唯一权威；T-S05 |
| runner 浏览器段被隐式执行 | §8.6 分区授权：默认/Node-only 恒在 Chrome 启动前退出；Chrome/CDP 仅显式 `--browser`，A 轮不执行 |
| GUI e2e 以尺寸==选区掩盖范围错误 | §8.7 oracle 拆分（选择/输出/像素/音轨）；真实入口/音轨断言保留 |
| 区域错误码混用（运行期误用"重新框选"语义） | 启动拒绝 vs 运行期 `E_TARGET_LOST` 全链一致（SDD ERR-13/REQ-6） |
| 007 阻断面掩盖真实编译错误 | §9 强制逐 crate 报告 + 全工作区门；不局部验收 |
| 归档/退役半途状态 | §7.2 顺序门 + 冻结条款 |
| 旧"resize 续录"意图丢失被误当回归 | §8.2 显式废止声明 + T-L2-04/T-L2-05 显式承接 |
| 序数显示器保持现状与 P4 期望落差 | A 如实声明现状与已知局限（排布/原点变化裁移）；P4 随 B，不提前实现 |
| 3000×64 类 P1 拒档被 UI 自动重试 | SDD §0 P1 + T-J04 oracle：保留选区与档位、显示拒绝、不自动改档/重试（含同档） |
| 在途启动批次与 `stop_all` / 二次 Start 的竞态 | 准入 = SDD START-01；终局算法 = START-05；清理标记 = OWN-04。T-S06/T-S10/T-A06 |

## 12. 迁移自身的验收条件（获批 TDD 同步后逐条核对；仅 A）

| # | 验收条件 | 映射 |
|---|---|---|
| MV-A1 | 001 REQ-13/D6/T3/§3.3、002 REQ-17/21/22（回滚等待与确认载荷语义）、008 AC-1/8、ui-spec 八行的迁移文本与本提案 before/after 一致，保留面条款逐条仍在 Approved 文本中；`it_batch_rollback_no_late_commit` 两分支均无迟到成品且原码不变，`it_wait_finalized_timeout_not_cancel` 不变 | §2/§3/§4/§5 |
| MV-A2 | specs/008 的 Superseded 标注（若落地）与 §4.3 草案一致；历史文档零改动 | §4.3/§10 |
| MV-A3 | 008-A 退役：归档在先、正文逐字节一致 + 独立元数据 sidecar（三项哈希/字节数 + 边界 provenance）、四个测试逐字节保存、活文件无死画布路径 | §7 |
| MV-A4 | §8.3 每行按表落地：窗口夹具预算不膨胀、显示器夹具预算变更显式或 BLOCKED、五 LOAD 行精确食谱 + helper 前置验证、soak/soak_dual 音频形态不混写且纯视频行不声称 A-V/音频隔离、区域期望按源推导、argv 禁用断言逐字保留 | §8.3 |
| MV-A5 | 007 阻断面零改动（含 root/spec/UI/integration fixture）；87FA/B94F 表述如实；编译影响报告按 §9 分类 | §9 |
| MV-A6 | 新契约由独立 `unit_009a_*`/`unit_009_*`（设计名）/`it_009*_*` 覆盖（SDD §5 映射齐全），无旧断言弱化取绿；区域零音源全入口拒绝、直接 Rust 边界、纯视频仅既有路线 | §8.4/SDD §5 |
| MV-A7 | `tools/ui/region-record.mjs` 按 §8.6 落地：默认/Node-only 在 Chrome 启动前退出、奇数+独立量化双 oracle、stale 过滤/排序/单屏/换算/64 下限断言保留、授权分区、录制及 B 的 CDP/OverlayRef 推迟 B、A 的 CDP 截图场景可独立初始化与选择、不执行录制或 B 用例并断言截图 IPC 与未吸附物理矩形；25 fixture 行零丢弃 | §8.6 |
| MV-A8 | `tools/e2e/region-e2e.ps1` 按 §8.7 落地：`d4`/`d14` 尺寸==选区 oracle 拆分为选择/输出/像素/音轨独立 oracle（149×149 选区 / 148×148@Original、四边解码像素）；真实入口/音轨与 hide/composition、listener-before-Open 序列保留；截图正向 a0–a4/b1 与录制 d 系列分授权、分 oracle；本轮不执行 | §8.7 |
| MV-A9 | A 保持现状清单成立：overlay 取消仅 Esc、重选清空旧区域、序数/display_device 定位未变；已知局限声明可见；无 P4 提前实现 | §1 第 9 项 |
