# 009A - 随录制源比例输出（里程碑 A SDD）

Status: Implemented
Version: 4 + R13（已实现并通过真机 Batch A 验收）
Created: 2026-11-24
Updated: 2026-12-16
Plan: `docs/plans/009a-source-aspect-output-plan.md`
Tutorial: `docs/guide/index.html#pipeline-flow`
Sync: 已完成 `crates/sr-capture/src/{aspect,converter,wgc}.rs`、全路首帧屏障与无状态 `plan_video_sizes` 落地（`bfefa01`），真机 `aspect_009a` 3/3 与 Batch A 全部通过（`9d709e2`）。
PRD: `docs/prd/009-source-aspect-and-region-cancel.md`（Approved v2，2026-11-24；**第 8 节为本文权威范围**：里程碑 A = AC-1、AC-2、AC-3、AC-4、AC-5、AC-6、AC-10，以及 AC-9 的回归半——"截图模式、跨屏拒绝、DPI／负坐标换算、既有录制入口及音源配置不因新控件回归"；AC 文字不变）
Scope: **仅里程碑 A**。里程碑 B（AC-7 框选中取消、AC-8 清除与重选、AC-9 其余请求代次部分、物理显示器/区域绑定政策 P4）**不在本规格**。R9 草案（`specs/009-source-aspect-and-region-cancel.md` 与 `docs/reviews/009-contract-migration-proposal-2026-11-20.md`）原样保留，**仅作为 B 的设计来源**，不是本文送审对象。
Review status: Version 2 正式评审结论 **NEEDS REVISION**。Version 3 的独立预检判定不可送审。原 Version 4 已经启动契约收敛正式评审，结论 **NEEDS REVISION**（见 `docs/reviews/009a-startup-contract-convergence-2026-11-24.md`）。R12 完成阶段 1 四点收口并通过独立语义复核；随后正式整体评审再次给出 **NEEDS REVISION**，当前 R13 是针对该评审九项发现的修订草案，尚未通过正式复审。正式评审通过并经用户批准后才进入实现。历史摘要见 §7 R11/R12，本次修订见 §7 R13。
配套迁移提案: `docs/reviews/009a-milestone-a-contract-migration-proposal-2026-11-24.md`（Draft，随本文送审）

> **现状门（不可豁免）**：007 PAUSED（87FA 为未编译的 cfg(test) 门，保持关闭；历史 42 errors 属旧 B94F 记录）；008-A 冻结（`crates/sr-capture/src/canvas.rs` 及四个测试字节冻结；退役/归档为独立未授权用户门）；008-B 暂停。本文不授权产品实现；除 R12 所述文档收口与 `check.mjs` 证据复跑外，不运行产品构建/录制/浏览器，不修改生产代码。
>
> **A 保持现状（不是回退，B 处理）**：覆盖层取消仍只有 Esc（`ui/region.js:119-124`，2026-11-24 复核）；重新框选前与取消回调仍清空旧区域（`ui/app.js:1476-1486`、`:1456-1462`，复核）；显示器与区域沿用现有 display_device 定位（F12/F33）。**已知局限如实声明**：选区之后显示器排布或原点变化，可能裁到偏移内容——由 B 的物理身份绑定（P4）修复，本文不解决、不掩盖。

## 0. 用户政策（已由用户设定，2026-11-24 随 PRD §8.4 批准随 A 交付；本文不再重开，仅落实）

| 政策 | 精确条款 | 本文落点 |
|---|---|---|
| P1 区域双下限 | 已确认物理选区**每轴** ≥64（选区确认时判定）**且**量化输出**每轴** ≥64；重采样前**精确奇数裁剪**、无取偶吸附；65×65 选区 Original → 输出 64×64（65×65 像素全部参与重采样）；3000×64 在 ≤1280 档 → 输出 1280×26 → **拒绝该档**、保留选区与所选档位，不自动改档，也不自动重试（含同档重试）；客户端 `MIN_CLIENT_PX=10` 仅为拖拽误触阈值，非权威最小值 | GEO-04、ERR-02/03、T-G08、T-J04 |
| P2 同比例低于冻结输出 | 已提交路源保持同比例但任一轴低于冻结输出 → `E_SOURCE_TOO_SMALL_FOR_FROZEN_OUTPUT` 仅停该路、正常收尾保留有效内容、其他路继续；不放大、不补黑边、不改文件尺寸；区域路更严格守卫（NAT-04 区域条款）先于本政策 | NAT-05、ERR-11、T-S04、T-L2-05 |
| P3 运行期同比例恢复幕次（**唯一权威定义**；NAT-06/PH-07/§3.6 仅引用不复述） | 合法同比例 resize（仍 ≥ 冻结输出）需修复时：**同一捕获会话**内独立 3s 幕次；每幕次最多 2 次 Recreate；同一正尺寸候选每幕次至多 1 次；固定 2 候选槽；A-B-A 在同一幕次内不重建第二个 A；第三次新候选需修复或幕次到期 → 仅撤销该路发布，`CAPTURE_RECOVERY_FAILED`，正常收尾保留有效内容；**仅当出现匹配当前候选且可读的成功**才结束幕次，其后的新修复需求开启新幕次（新 3s、新配额）；活动幕次内抖动/零尺寸/readback 失败不重置、不延期；**本政策是逻辑期限，不构成原生 `Close`/驱动/任何底层调用的抢占保证；幕次到期或 terminal loss 一经成立即单调胜出，迟到的可读完成（即使 readback 在期限前开始）不解除期限、不重置幕次、不恢复发布** | NAT-06、PH-07、T-S05、T-L2-06 |
| P5 五个 1080p 负载行 | 五个旧 REAL-1080p LOAD 行（fixture 表行 9/17/19/20/21）的画面形状/码率/音频/FPS/同步/时长/整文件解码要么按精确"原生源+档位"食谱保留、要么如实 **BLOCKED**；`soak` 是纯视频（`audio: vec![]`），`soak_dual` 是真实 Monitor 0 ×2（App 音源），不得互替；更大的受控窗口原生输入预算**不因保留编码负载而隐式获批** | 配套提案 §8.3 行 9/17/19/20/21、T-L2 系列 |

P4（物理显示器证明与 HMONITOR 绑定）**随 B 交付**（PRD §8.4），不在本文；A 的显示器/区域目标身份保持现状（F31/F33）。

政策选择不构成本文终批准、不构成实现/008-A 退役/依赖/运行授权。

## 1. 背景与目标

### 1.1 目标与 PRD 引用

- 输出比例跟随录制源（窗口/显示器/已确认区域），不再强制 16:9 固定画布（AC-1/2）；输出尺寸启动时冻结，源比例变化 → 停该路保留（AC-5）。
- 开录前逐路显示源尺寸与拟输出尺寸；实际首帧是唯一权威（AC-3，**无状态做法**，PRD §8.3.1–7）。
- 量化容差 = "短轴偏差严格 < 2 输出像素"，以**实际偶数长边**为投影锚；不满足 → 明确拒绝，无 min-2 拉伸（AC-4）。
- 区域成品只含已确认范围：精确奇数物理矩形先完整裁剪再按档位重采样（AC-6）。
- 既有录制入口、音源配置、音频/FPS/光标/分段/收尾/恢复语义不回归（AC-10 与 AC-9 回归半）。

### 1.2 A 的中央简化（与 R9 的结构差异）

A **没有**：预览票据、服务端 plan/prepare、桌面会话、请求序号、草稿权威、epoch、OverlayRef/租约生命周期、托盘修订耦合、NoticeBinding/LossFact sink、轮询或后台刷新。AC-3 以**无状态尺寸计划**满足（PRD §8.3）：

AC-3 的做法只在下列编号定义，本节不复述条件：只读计划 = API-02；开始门禁、重查与回执 = §3.8；首帧权威、比较与封存 = START-02/05；无预览变体 = API-04。不轮询，不跨请求保存计划或票据。

### 1.3 源码观察（观察所得；标 ✥=2026-11-24 只读复核，标 R9=引自 R9 SDD §1.3 观察（2026-11-20/21 只读读取），引用行号未在本次复核）

| # | 观察 | 出处 |
|---|---|---|
| F1 | 窗口/显示器固定画布 fit（含 `max(2)` min2 例外、studio black compose）在 `CanvasConverter`；四个测试同文件冻结 | R9 `crates/sr-capture/src/canvas.rs:57-123`（生产）、`:169-483`（测试后缀） |
| F2 | 区域路径 `Frame::buffer_crop` → 同尺寸 NV12；锁定库 `buffer_crop` 不检查终点越界，调用前 `validate_for_frame` | R9 `crates/sr-capture/src/wgc.rs:151-181`、`crates/sr-capture/src/region.rs:47-67` |
| F3 | 区域失效首因闩锁（生产者先闩锁、worker 结束后重读） | R9 `crates/sr-capture/src/region.rs:90-116`、`wgc.rs:151-163,200-209` |
| F4 | **锁定 windows-capture 2.0.1 在池尺寸与 `frame.ContentSize` 不一致时丢弃该帧并 `Recreate` 池后 `return Ok(())`（resize 帧被丢弃）；公共 `Frame::width/height` 取自纹理 desc，非原生 ContentSize** | ✥ 锁定源 `graphics_capture_api.rs:179,226,241-261`（TryGetNextFrame→ContentSize→不一致即 drop+Recreate+return）；`frame.rs:102-104,119-121`（`width()/height()` 读 `self.desc.Width/Height`） |
| F6 | 进程级 MTA 保活先例（`CoIncrementMTAUsage` 永不递减） | R9 `crates/sr-capture/src/wgc.rs:342-382` |
| F9 | 编码尺寸取用：区域 = 真实裁剪尺寸（编码器尺寸探测与管线规格同值）；窗口/显示器 = `video.canvas_w & !1` 再取偶后入 `VideoPipeSpec`（A 须消除二次取整） | ✥ `crates/sr-pipeline/src/route.rs:2006-2023`（区域尺寸探测）、`:2143-2153`（`VideoPipeSpec` 构建） |
| F10 | 画质契约：窗口/显示器钉 Hd（12M），区域按请求档位；不受分辨率档位影响 | ✥ `route.rs:1973-1974`（effective_quality 注释与钉住） |
| F11 | 前端固定 16:9 画布档位与 `canvas_limits` 过滤；启动 DTO 携带客户端 `canvas_w/canvas_h` | ✥ `ui/app.js:363-369`、`ui/app.js:781-818`；`src-tauri/src/commands.rs:1397-1405,1488-1499` |
| F12 | 区域覆盖层代次仲裁既有实现：`generation` 递增、`lifecycle` 串行锁、迟到确认失效、一次性交付；`REGION_MIN_SIZE = 64`；确认载荷当前为"已向下取偶的最终区域" | ✥ `src-tauri/src/region.rs:43`（REGION_MIN_SIZE）、`:65-66`（rect 注释）、`:314-373`（snap+单屏+≥64 校验）；`ui/region.js:126-129,190`（snapPhysicalRect 走 record 模式） |
| F19 | `ui/region.js`：`MIN_CLIENT_PX = 10`（手势阈值）；`finalRect()` record 模式走偶数吸附 | ✥ `ui/region.js:126-129`、`:134`（MIN_CLIENT_PX 过滤）、`:190` |
| F20 | argv 滤镜禁用断言既有事实：`-vf`/`-filter:v`/`-scale`（另含 `-crf/-cq/-global_quality/-qp`）禁止出现 | R9 `crates/sr-pipeline/tests/region_quality.rs:64-82`、`ffmpeg_args_snapshot.rs:363-375` |
| F22 | 现行 UI 契约含固定画布/区域取偶文案/命令映射 | R9 `docs/design/ui-spec.md:44,123-135,137-142,166-178,224-226` |
| F25/F26 | 公共启动包装链（`start_route(s)…_and_privacy` → `start_route_impl`/`start_routes_impl`，批量回滚统一中止）；真实无头调用方（如 `sync.rs` 以 `AudioRouteConfig` 调 `start_audio_route`） | R9 `crates/sr-pipeline/src/route.rs:660-811`；`tests/sr-itests/tests/sync.rs:96-110,1145+` |
| F27 | 桌面命令与托盘入口共用同一实现：`start_routes` 命令 → `start_routes_impl`（设置快照/编码器/keep_segments/率/容器/隐私 → 管线包装；成功后 `remember_routes`）；托盘 `start_from_tray` = `last_routes()` 重放、无配置明确报错、`has_active_routes` → `E_ALREADY_RECORDING` | ✥ `src-tauri/src/commands.rs:941-978`、`:1104-1116` |
| F28/F29 | UI 开始入口 `onStartClick`/`doStart`（通知门禁、区域显示器标识预检、零音源前端预检、启动 API 调用）；`startRoutes → invoke('start_routes', { routes: stripUiMeta(routes) })` | ✥ `ui/app.js:853-897`（零音源预检 `:881-886`）；`ui/api.js:109-120` |
| F30 | 桌面区域/显示器零音源硬拒绝：`(is_monitor \|\| is_region) && cfg.audio.sources.is_empty()` → `E_INVALID_AUDIO_PLAN` | ✥ `src-tauri/src/commands.rs:1466-1475` |
| F31 | 两处序数显示器选择：`start_monitor_stream` 与 `start_region_stream` 均 `Monitor::from_index(index + 1)` | R9 `crates/sr-capture/src/wgc.rs:256-268,289-311` |
| F32 | `query_display_targets()` 对 `QueryDisplayConfig` 失败折叠为空 Vec（typed error 缺失；B 的 P4 修复面） | R9 `crates/sr-enum/src/monitors.rs:207-247` |
| F33 | 区域运行期监视现状：`RegionWatch` 保存启动时的 display_device/GDI 键、原点与尺寸，路由线程每秒 `poll` 一次——键找不到即判显示器已移除/失效，原点或尺寸与启动值不同即判显示器几何变化，二者停路并写 `E_TARGET_LOST`；其余错误（如枚举失败）视为噪声继续录制。判据不含其他显示拓扑变化 | ✥ `crates/sr-pipeline/src/route.rs:1646-1681`（结构+poll）、`:2695-2713`（轮询/噪声/失效码） |
| F35 | `soak` 双路窗口 `audio: vec![]`（纯视频）；`soak_dual` 双路 Monitor 0 + `AudioSourceSpec::App` | R9 `tests/sr-itests/tests/soak.rs:504-553`；`soak_dual.rs:240-271` |
| F36 | `tools/ui/region-record.mjs` 断言面分区：静态断言（:201-239，含 REGION_MIN_SIZE=64）；生产 app.js stale 事件过滤 Node VM（:246-311）；几何纯函数与偶数吸附断言（:313-328）；Chrome/CDP 段（:330 起，其中 :414-425 为 screenshot 正向路径（:421-425 断言截图命令且不经录制确认；:408-412 的 149×149 是录制确认）） | ✥ `tools/ui/region-record.mjs:195-344`、`:414-425`；其余 :345-460 R9 观察 |
| F37 | **启动准入现状**：桌面 `start_routes` 命令直通 `start_routes_impl`，后端无在途启动互斥；托盘 `start_from_tray` 仅以 `has_active_routes`（已发布非终态路由）守卫；`stop_all_impl` 只扫描已发布槽位（终态/STOPPING 跳过）；UI 仅以本地 `state.starting` 忽略重复点击，启动失败与完成均把 `startConfirm` 复位为 Idle，成功后清空 `state.selected` 与 `regionTarget` | ✥ `src-tauri/src/commands.rs:941-978`、`:566-573`、`:1070-1102`、`:1104-1116`；`ui/app.js:856-857`、`:873`、`:894-896`、`:913-916` |
| F38 | **命令错误形态现状**：命令层校验错误为 String `CODE: detail`（`invalid`）；`start_routes`/`start_from_tray` 返回 `Result<StartRoutesOut, String>`，其中启动失败文本是经边界脱敏的 `RouteError` Display（✥ `commands.rs:969-970`），不经另列的 `route_error_code`（`:1611-1626`，其调用面未在本次复核）；UI `doStart` 以字符串模板提示启动失败 | ✥ `src-tauri/src/commands.rs:1319-1322`、`:941-978`、`:1105`、`:1611-1626`；`ui/app.js:911-912` |
| F39 | **区域/音源错误码现状**：确认入口零尺寸、吸附后 <64、跨屏 → `E_INVALID_REGION`，缺设备标识 → `E_TARGET_LOST`；命令层 Start 的 rect 零尺寸 → `E_INVALID_REGION`；核心 `resolve_region`/`region_crop_rect` 失败与区域零音源 → `RouteError::TargetInvalid`，码文本 `E_TARGET_LOST` | ✥ `src-tauri/src/region.rs:314-364`；`src-tauri/src/commands.rs:1555-1566`；`crates/sr-pipeline/src/route.rs:83-114`、`:1859-1895`、`:1976-1981`、`:218` |
| F40 | 管道连接超时现状映射：`PipeConnectError::Timeout` → `RouteError::StartFailed` → 码 `E_START_FAILED` | ✥ `crates/sr-pipeline/src/route.rs:2183-2188`、`:2295-2300`；`src-tauri/src/commands.rs:1621` |
| F41 | **feature 事实**：本仓库 `sr-capture`/`sr-pipeline` 清单未声明 `Graphics_Capture`、`Win32_System_WinRT_Graphics_Capture`；锁定依赖 windows-capture 2.0.1 对 `windows` 0.62.2 启用了这两项；`Cargo.lock` 中 `windows` 0.62.2 为单一共享包 | ✥ registry `windows-capture-2.0.1/Cargo.toml:81-113`（`:86`、`:108`）；`Cargo.lock:4611-4634`；`crates/sr-capture/Cargo.toml:19-25`；`crates/sr-pipeline/Cargo.toml:25-33` |
| F42 | 区域捕获帧校验现状：`start_region_stream` 以启动时解析的显示器物理尺寸为父全帧基线（`full_width/full_height`），启动前 `crop.validate_for_frame`，回调对每帧 `validate_region_frame(crop, full_width, full_height, frame.width(), frame.height())`，不符即闩锁首因并停采集 | ✥ `crates/sr-pipeline/src/route.rs:1946-1967`；`crates/sr-capture/src/wgc.rs:286-306`、`:151-163` |

### 1.4 诚实边界

- 上述锁定库源 API 均为锁定版本公开面，**编译可用性、OS 行为、资源回收在真实 WGC 上的表现未经编译或运行验证，标 UNPROVEN**；"源码先例"仅证明写法出处。
- 所有期限（§3.10 PH 表）是**协调器决策/反馈期限**，不是 D3D/spawn/消息泵/`Close`/驱动的抢占保证。
- 区域黑色空白历史根因未知；本文不做结论、不归因任何路径（独立调查继续）。
- 证据分层：本文明示 观察（✥ / R9）/ 文档记载 / 推断；compile/OS/runtime 事实一律 UNPROVEN。

## 2. 需求（REQ）

> 每条 REQ 映射 PRD AC（追溯见 §2.8）；具名测试见 §5。本文只写契约，不写实现。

### 2.1 REQ-1 全模式随源比例输出、无额外画布（AC-1）

- 窗口、显示器、区域三类视频路的输出帧几何由**各自源比例**唯一决定：输出帧只包含原样或等比缩小后的完整源画面；不拉伸、不裁切铺满、不居中补边、不合成任何背景画布（studio black letterbox 语义整体退役）。
- 转换只有一条全图路径（GEO-03，§3.2）：区域先裁剪**全部已确认像素**再重采样。
- 禁止：黑边 compose、居中 offset、预设拉伸、crop-fill、任何 FFmpeg 端缩放/`scale` 滤镜介入输出几何（F20 argv 禁用断言保留）。
- 纯录音不适用；截图（`sr-shot`）语义不变。
- **无遗留路径**：`CanvasConverter` 固定画布路径与其配套测试按配套提案退役门处理（未经退役批准前保持冻结现状；批准后不允许"只为让旧测试编译而保留死画布路径"）。

### 2.2 REQ-2 输出分辨率档位（AC-2）

- 提供"原始尺寸"（默认）与长边上限档位 3840 / 2560 / 1920 / 1280（API-01）；仅等比缩小、不放大（GEO-01）。
- 档位是**共享设置**，跨窗口/显示器/区域统一一个当前选择；每路独立按自身源尺寸计算（多路不同源 → 不同输出矩形，禁止把任一路几何套给其他路）。
- 档位与编码画质/码率彻底解耦：窗口/显示器钉 Hd（12M）与区域画质阶梯维持 F10 现状。
- 无"隐藏 Original 上限"；Original 档可能因宿主内存/编码器/驱动限制被**显式逐路拒绝**，不静默降档。
- 不放大声明：档位选择只表达上限偏好；逐路结果可能小于档位上限且可能因取偶不等于"逐像素不变"。

### 2.3 REQ-3 只读尺寸计划与 Start 契约（AC-3）

- **权威分层**：计划层暂定尺寸只用于展示与预检（API-02；Start 前无真实捕获帧）。启动权威、比较、提交前守卫与屏障 = START-02/04、OWN-02。
- UI 变体携带 `expected_source`；托盘与直接 Rust 不携带。比较与失配回执不在本节复述。
- 目标身份保持现状：窗口 = HWND；显示器/区域 = 现有 display_device（F31/F33；P4 随 B）。区域行来自精确已确认矩形。
- 所有调用方走同一核心入口；编程入口无 UI 确认，几何校验不豁免。

### 2.4 REQ-4 量化、不变式与限制（AC-4）

- 唯一允许的像素量化由 GEO-01（§3.1）定义（短轴偏差严格 < 2 输出像素）。
- 任一输出轴量化后 `< 2` → 拒绝该档位/目标；**无 min-2 clamp**（废除 008 REQ-3 例外在新契约中的适用——迁移提案说明）。不得为满足最小尺寸拉伸短轴。
- **"输出 ≤ 源"不是生产错误路径**：仅作不变式断言（GEO-01、T-G05），不设防御性拒绝分支。
- BGRA/NV12 缓冲由应用自有 CPU 侧按 checked stride/bytes 显式执行**可失败的**分配；分配失败 → 显式错误。分配诚实边界见 §3.2（第三方/驱动/进程级分配不在应用可控范围）。
- 编码器/宿主/显存限制显式呈现为逐路拒绝（含具体尺寸），不静默改档/补边/缩放。
- 区域另受 **P1 双下限**约束（§0/GEO-04）。

### 2.5 REQ-5 冻结输出与比例变化停止保留（AC-5）

- 输出几何在首帧屏障时冻结为 `FrozenVideoGeometry`（GEO-02），此后**整个会话生命周期不变**（`VideoPipeSpec` 无二次取整由 T-S12 钉住）。
- 提交后的比例变化处理（交叉乘法检查、首因闩锁、仅停该路、通知交付、不伪报正常完成）= NAT-04/07（本节不复述）。
- **P2 / P3**：按 §0 落实（执行 = NAT-05 / NAT-06）。
- 同比例尺寸变化（几何仍满足冻结输出、无需修复）：保持冻结输出固定重采样，不改变输出尺寸，不停路。
- 零尺寸/最小化占位帧既有契约保持（跳过不出帧）；**畸形帧、不可读或非正的 ContentSize 都不是比例证明**。
- 区域路运行期更严格（维持现状 F33/F42）：守卫判据、优先顺序与失效码 = NAT-04 区域条款（`E_TARGET_LOST`，既有生产码名 ✥ route.rs:2700-2706）；`E_REGION_RESELECT_REQUIRED` 类"需重新框选"语义**永不**作为运行期停路原因。
- 既有音频/FPS/光标/音轨隔离/分段/收尾/恢复/合并语义全部不变；**清单 schema 不新增尺寸权威字段**。

### 2.6 REQ-6 区域范围与黑边证据（AC-6）

- 区域输出 = 已确认物理矩形先**完整裁剪**（所有确认像素，含奇数边界）再按档位重采样；UI（`ui/region.js` `finalRect`/`snapPhysicalRect`）、后端确认载荷（F12 "已向下取偶"语义）、路由**均退役编码偶数吸附**（002 REQ-21 吸附语义退役——迁移提案说明）。A 对 `ui/region.js`/`ui/region-geometry.js` 的修改仅限于此退役与 `MIN_CLIENT_PX` 手势阈值保留（§3.8）。
- **P1**：规则 = §0 P1 行（几何接线 GEO-04，报码 ERR-02/ERR-03；65×65 与 3000×64 矩阵例见 §3.1.1）。
- 负原点/单显示器/边界：区域允许负坐标显示器上的选区；锁定库 `buffer_crop` 不检查终点越界（F2），启动面因此先校验父整帧基线与 crop 边界（判据与拒绝 = §3.4.3 第 1 步、§3.4.4；码 = 既有 `E_TARGET_LOST`，ERR-13 启动面）；单屏限制（002 REQ-21）保持；截图跨屏拼合语义不变。
- 父显示器由**现有 display_device 路径**解析（F12/F33 现状）；物理绑定证明（P4）随 B。
- 证据标准：成品验证必须解码**全部范围**（非零偏移、选区内外可区分图案、四角/边缘守卫、选区外断言、覆盖层哨兵不残留），不得以 ffprobe 尺寸或"非全黑"判通过（§5.3）。
- 历史上该次黑边成品的根因**未证实**，本文不做结论、不将其归因任何路径（独立调查继续）。

### 2.7 REQ-7 既有入口、音源配置与录制回归（AC-9 回归半 + AC-10）

- **Start 互斥（A 新增的后端启动准入，无票据化）**：现状后端没有在途启动互斥（F37）。A 在核心入口设唯一启动准入，同一时刻至多一个视频启动批次；准入规则、拒绝码与托盘优先级 = START-01（§3.4.2，本节不复述）；批次全成功或回滚；多路并发、逐路独立计算；纯音频入口保持既有含义与豁免。
- **既有录制入口不回归**：桌面命令、托盘重放（配方 = 最后成功 routes + tier）、直接 Rust/无头包装链（F25/F26/F27 面）全部保留现语义（托盘守卫见 START-01）。
- **音源配置不回归**：区域零音源在桌面、托盘与直接 Rust 全入口拒绝；码的分面 = ERR-15，本节不合成一个码（`crates/sr-pipeline/src/route.rs:1976-1981` ✥、`src-tauri/src/commands.rs:1466-1475` ✥、`ui/app.js:881-886` 前端预检 ✥——三处均保持、不弱化）；isolated 模式矩阵（窗口拒绝 system/render_endpoint、区域隔离仅 app、端点仅显示器/区域全音轨）保持 F27/F30 现状；纯视频仅经既有窗口/无头路线。
- **截图模式、跨屏拒绝、DPI/负坐标换算不因新控件回归**（AC-9 回归半）：`take_screenshot`/区域截图语义与 screenshot 模式坐标规则不变；具名回归 T-J06（配套提案 §8.6）。
- **回归（AC-10）**：音频隔离、FPS、光标、区域画质、分段/收尾/恢复、多路事务语义不变；比例与区域范围验证同时覆盖输出尺寸与实际解码像素；未跑或受阻检查如实标记。

### 2.8 AC 追溯

| PRD AC | REQ |
|---|---|
| AC-1 全模式随源比例 | REQ-1 |
| AC-2 分辨率选择 | REQ-2 |
| AC-3 尺寸可见且权威 | REQ-3 |
| AC-4 取偶与不支持尺寸 | REQ-4 |
| AC-5 比例变化停止保留 | REQ-5 |
| AC-6 区域范围与黑边证据 | REQ-6 |
| AC-9 异步与兼容（**仅回归半**） | REQ-7 |
| AC-10 录制回归与证据 | REQ-5、REQ-6、REQ-7 |
| AC-7 / AC-8 / AC-9 请求代次半 / P4 | **里程碑 B，不在本规格**（§6） |

## 3. 架构 / 接口 / 数据模型

### 3.0 规范 ID 词汇

- `GEO`（几何/量化/转换）— §3.1/§3.2；`API`（DTO 字段清单）— §3.3、§3.7（API-03）；`START`（启动事务：准入/首帧/提交前守卫/终局仲裁/阶段 C、D/提交）— §3.4；`NAT`（原生泵与已提交路的运行期失效谓词）— §3.5；`PH`（有界期限包络，仅提供期限）— §3.10；`OWN`（资源所有权与清理）— §3.4；`ERR`（typed 失败映射）— §4；`T-*`（规范测试）— §5.2。
- **单一定义纪律**：每条规则恰一处规范性定义（一个表行或一个条款）；其余位置仅引用编号或不带新条件的测试期望。特别地：**恢复幕次规则唯一权威 = §0 P3 行**（NAT-06/PH-07/§3.6 仅引用）；**发送器终止准入门控唯一权威 = OWN-07**；**管道连接 5s 期限唯一权威 = PH-05**；**启动事务全部规则唯一权威 = §3.4**（§2、NAT-03、§3.6、§4 与配套提案只引用其编号）。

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
  outL < 2 或 outS < 2                    // 任一输出轴量化后不足 2px → 拒绝（ERR-01）。应用分配失败不是本拒绝（OWN-06、START-02 第 4 步）
输出（先复原方向）:
  横屏 → (outL 宽, outS 高)；竖屏 → (outS 宽, outL 高)
不变式（测试断言；非生产分支）:
  0 <= outL*S - outS*L < 2*L             // 短轴偏差严格 < 2 输出像素
  out_w <= sw 且 out_h <= sh              // 由上述公式与拒绝规则保证；仅作不变式断言（T-G05），无防御性拒绝路径
```

**GEO-04 区域双下限（P1 落地）**：已确认物理选区每轴 ≥64（否则 ERR-02）；区域量化输出每轴 ≥64（否则 ERR-03，**拒绝该档**）。拒绝后的选区与档位处置 = §0 P1 行（本处不复述）。

**GEO-02 冻结几何**：每路**构造一次**私有"构造即校验"的不可变 `FrozenVideoGeometry`（时机 = §3.4.3 第 3 步）；**同一值**交给转换器产生可读 NV12 种子；转换器与 `VideoPipeSpec`（唯一生产构建器 `video_pipe_spec_from_frozen`）消费同一值，无二次取整。

**GEO-05 矩阵锚**：旧矩阵期望不变（3000×2000 cap2560 → 2560×1706；cap1280 → 1280×852；7×6 → 6×4）；实际偶数长边锚属评审确认点（§7 R5）。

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
| 2×2 | 2×2 | 2×2 | 2×2 | 2×2 | 2×2（仅几何成立；窗口/显示器适用；**作为区域选区非法：2<64 → ERR-02**；编码器支持未证实） |
| 4000×2（极端） | 4000×2 | 拒绝（outS=0） | 拒绝 | 拒绝 | 拒绝 |
| 3×2 | 拒绝（outS=0） | 拒绝 | 拒绝 | 拒绝 | 拒绝 |
| 1×N | 拒绝（outS 量化为 0） | 拒绝 | 拒绝 | 拒绝 | 拒绝 |
| 0×N / W×0 | 拒绝（正数前提） | 拒绝 | 拒绝 | 拒绝 | 拒绝 |

投影锚定示意：7×6 → Original：`outL=6`，`outS=floor(6*6/7)=5 → &!1=4`，输出 6×4；不变式 `0 <= 36-28=8 < 14` ✓（偏差 ≈1.14px < 2px）。设计稿 §2.2 示例（共享 ≤1280 档）均可复现：1710×1120 → 1280×838；2560×1440 → 1280×720；900×1200 → 900×1200（不放大）。

### 3.2 全图转换器（GEO-03）与分配诚实边界（OWN-06）

- 输入：紧凑 BGRA（窗口/显示器 `Frame::buffer` + checked 去行 padding；区域 `Frame::buffer_crop` 后 checked 紧凑化）+ 实际源尺寸。不做无检查的 u32 乘法、不加 `unsafe`、不隐式 resize。
- 输出：冻结输出尺寸 NV12（`W*H*3/2`，恰一份）。组成：现有 `fast_image_resize`（Bilinear/U8x4）精确缩放 + 现有 `bgra_to_nv12` 数学；同几何跳过缩放；禁止项见 REQ-1。
- 一个转换器类型服务三种目标；区域迭代器不单列。
- **分配诚实边界（OWN-06 唯一定义）**：不宣称"无任何每帧分配"或"所有 OOM 都被捕获上报"。windows-capture D3D staging/readback 临时物、`fast_image_resize` 内部分配、既有帧槽 `Arc<Vec>` 拷贝、进程级 OOM 可能在应用 catch 范围之外；本文不静默替换整套 D3D readback。测试按受控分配失败注入验证应用侧行为。
- 颜色事实：BGRA→NV12（BT.601 limited，2×2 均值色度）是有损色度转换；"Original + 偶数源 = 恒等"**仅指几何**。

### 3.3 只读尺寸计划（API-01/API-02；PRD §8.3.1 唯一接口）与启动接口（API-04/API-05，§3.3.1–3.3.2）

**API-01 `ResolutionTier`**：`Original`（默认）、`Cap3840`、`Cap2560`、`Cap1920`、`Cap1280`；跨路共享、逐路计算（GEO-01）；无 `canvas_limits` 过滤/隐藏上限（F11 废除）。

**API-02 尺寸计划命令 `plan_video_sizes`**（命名随现有 snake_case 命令惯例，如 `list_targets`/`start_routes`）：

```text
plan_video_sizes { tier: ResolutionTier, targets: Vec<SizePlanTargetIn> }   // 只读
  → { rows: Vec<SizePlanRow> }    // rows 与 targets 同序同长（ordered rows）

SizePlanTargetIn（有序目标键，三选一）:
  { kind: "window",  hwnd }                      // 既有窗口目标身份
  { kind: "monitor", index }                     // 既有序数显示器目标身份（现状保持；P4 绑定随 B）
  { kind: "region",  rect: { x, y, w, h }, display_device }   // 精确已确认矩形（A 退役取偶后 = 精确奇数物理矩形）+ 既有 display_device 路径

SizePlanRow（字段与空值规则由下方"状态语义"唯一行级定义给出）:
  { target_index,                 // 回显行关联键（客户端行关联；非公开路由 ID）
    source_w: Option<u32>, source_h: Option<u32>,   // 暂定源尺寸（WGC 捕获项尺寸；区域 = 请求矩形）
    output_w: Option<u32>, output_h: Option<u32>,   // 拟输出尺寸（GEO-01）；ready、unavailable_too_small 与因 GEO-01 被拒的 unsupported 行非空（后两者为被拒绝的拟输出，仅展示）
    status: ready | unavailable | unavailable_too_small | unsupported,
    reason: Option<String> }      // typed 原因（ERR 表码名）；仅 ready 行为空
```

- **行来源**：区域行 sourced from **请求中的精确矩形**（UI 变体即选区确认载荷，API-05）；窗口/显示器行 sourced from **暂定测量** = WGC 捕获项尺寸，**经 §3.7 的无会话读取路径**取得，**不启动捕获、不创建帧池、不生成文件**（§3.7 是该测量的唯一执行规则）。区域行不含显示器解析与边界校验——该既有校验在 Start 请求校验与首帧顺序执行（START-01、§3.4.3 第 1 步）。
- **状态语义（唯一行级定义；每行恰一状态 + 恰一原因码；按下列顺序判定，先命中者生效）**：
  1. 测量不可得（interop/`Size()` 调用失败，或测得任一轴 ≤ 0；§3.7）→ `unavailable`，source/output 为空，`E_MEASUREMENT_UNAVAILABLE`（ERR-04）；
  2. 区域路且请求矩形某轴 < 64（P1 前半；经 UI 确认的选区不会出现，仅原始输入可达）→ `unsupported`，source = 请求矩形、output 为空，`E_INVALID_REGION`（ERR-02）；
  3. 区域路且量化输出某轴 < 64（P1 后半）→ `unavailable_too_small`，source/output 非空（output 为被拒绝档位的拟输出，仅展示），`E_REGION_OUTPUT_TOO_SMALL`（ERR-03）；
  4. GEO-01 拒绝（输出轴 < 2）→ `unsupported`，source 非空、output = 被拒绝的候选输出（仅展示），`E_RESOLUTION_UNSUPPORTED`（ERR-01）；
  5. 其余 → `ready`，source/output 非空，`reason` 为空。
- **请求级拒绝**：`tier` 不可解析 → 命令参数反序列化失败，整条命令不执行、无 rows。`ResolutionTier` 是闭集枚举，不存在"可解析但无效"的档位，故没有档位无效分支。
- **纯函数核**：给定 (source, tier) → (output, status) 的判定是纯函数（GEO-01/GEO-04）；查询层只做测量与组装，不做第二套几何算法。
- **无副作用**：该命令不写盘、不起线程、不持锁跨 I/O、不缓存跨请求状态；重复查询是独立快照。

#### 3.3.1 启动请求与失败载荷（API-04；`start_routes` 命令，UI 变体与无预览变体共用）

```text
start_routes { routes: Vec<RouteConfigIn>, tier: ResolutionTier }   // tier：顶层批次参数、必填；不可解析 → 请求级拒绝（同 API-02）
  → { route_ids }                       // 成功回执不变（✥ commands.rs:175-179）

RouteConfigIn（既有 DTO ✥ commands.rs:156-165；A 变更仅以下两项）:
  video: { fps, cursor }                // canvas_w/canvas_h 字段删除（客户端输出尺寸退役；serde 默认忽略未知字段，旧调用方多送不报错）
  expected_source: Option<{ w: u32, h: u32 }>   // 每路可选：UI 变体每路携带界面显示的源尺寸；托盘/直接 Rust 不携带

StartFailure（结构化失败载荷；取代既有 String "CODE: detail"，F38）:
  { code: String,                       // ERR 表码名（既有码名不变）
    message: String,                    // 明细文本（M19c 边界脱敏保持）
    rows: Option<Vec<SizePlanRow>>,     // 仅 E_START_SIZE_MISMATCH：与请求 routes 同序同长的行
    route_indexes: Option<Vec<usize>>,  // 携带集合 = 启动面 E_TARGET_LOST、E_CONSENT_DENIED、E_CAPTURE_FAILED、E_LOOPBACK_UNAVAILABLE、D 站点 E_START_FAILED、D 线程创建 E_INTERNAL、E_RESOLUTION_UNSUPPORTED、E_ENCODER_PARAMETERS_REFUSED、PH-03 E_START_TIMEOUT；ERR-05/06/08/09/17、PH-02/05 全局到期与槽冲突恒 None
    cleanup_pending: bool }             // OWN-04：原错误保留 + 清理未证实释放标记
```

- **两类拒绝**：命令参数（含 `tier`）反序列化失败发生在命令执行之前，调用方得到框架的字符串拒绝，不是 `StartFailure`；`StartFailure` 只用于进入命令之后的失败。首帧比较 = START-02 第 2 步；提交前后续变化 = START-04。本行不复述。
- **`rows`**：形状与空值同 API-02 的行。导出与封存 = START-05。界面是否贴回 = §3.8，本行不复述。
- **核心入口的 tier**：显式参数；旧无 tier 包装签名的去留由授权 TDD 决定（配套提案 §2.4）。

#### 3.3.2 区域确认载荷（API-05；命令面与事件面不变）

`confirm_region_record(request_id, rect)` 回执与 `region_target_added` 事件载荷 = `RegionTargetAddedOut { request_id, rect: RectIn{x, y, w, h}, display: { device_name, device_path } }`（✥ `src-tauri/src/region.rs:54-68` 现状结构，字段不变）。A 唯一变更：`rect` = **精确已确认物理矩形**（含奇数边界；`:326-331` 的 `& !1` 吸附退役）；最小尺寸校验 `:332-340` 改为按精确矩形每轴 ≥64，码沿用既有 `E_INVALID_REGION`（ERR-02），文案给出精确尺寸；零尺寸 `:320-325`、单屏包含/多屏拒绝与设备标识校验 `:341-364` 不变。该 rect 即区域路的显示源尺寸与 Start 请求 rect。

### 3.4 启动事务（START/OWN 唯一定义区）

本节是启动事务全部规则的**唯一规范性定义**：准入、首帧顺序、提交前守卫、终局仲裁、提交、阶段 C/D、所有权与清理。§2、§3.5、§3.6、§4、§5 与配套提案只引用本节编号，不复述条件。阶段字母 A/B/C/D 仅指启动阶段，与"里程碑 A/B"（PRD §8）无关。

#### 3.4.1 术语与索引

```text
批次：一次 start_routes 调用所含的全部视频路；全成功或回滚。
批次状态：ADMITTED → B（首帧屏障）→ C（编码器预检）→ D（逐路握手）→ COMMITTED；仅 ADMITTED/B/C/D 可经终局仲裁进入 ABORTED，COMMITTED 后不再进入批次终局。
供数门（每路）：视频管道连接完成时由协调器打开并记录本路 T0；门关闭期间任何帧（含 B 种子）不得进入 CFR 槽决策或产生媒体写。
B-ready（每路）：完成 §3.4.3 四步。D_READY（每路）：满足 §3.4.6 的 D 就绪条件，且首个合格新帧已供数。
批次终局槽：协调器内登记批次终局事实的唯一位置（即 R9 所称共享批次 loss gate）。
阶段 → 定义：准入 START-01（§3.4.2）；B 首帧 START-02（§3.4.3）与提交前守卫 START-04（§3.4.4）；
  终局仲裁 START-05（§3.4.5）；C START-06、D START-07（§3.4.6）；提交 START-03（§3.4.7）；
  所有权与清理 OWN-01..07（§3.4.8）。
```

#### 3.4.2 准入（START-01）

- **桌面与直接 Rust**，按序，零副作用。清理占用不跳过本序：
  1. 既有非画布校验（`E_INVALID_CONFIG`、`E_INVALID_AUDIO_PLAN` 等，ERR-16/15）。
  2. GEO-04：选区物理轴 <64 → ERR-02；量化输出轴 <64 → ERR-03。通过双下限后，父显示器解析或枚举基线边界失败 → `E_TARGET_LOST`（ERR-13 准入面：不进批次、无 `route_indexes`）。`region_crop_rect` 的 <64 分支（✥ route.rs:90-95）不另映射。
  3. 取得启动准入：在途 → ERR-18；清理未证实释放 → ERR-14；否则登记，并使该批次可达取消登记。PH-02 自登记起算。成功解析给出的 `{设备键, 原点, 宽, 高, crop}` 即本批基线（✥ `resolve_region`，route.rs:1858-1911），此后不重解析。
- **托盘**（同一临界区，自上而下首个命中即返回）：① 已入槽的非终态路（不以状态事件送达为准）→ `E_ALREADY_RECORDING`；② 在途 → ERR-18；③ 清理未证实释放 → ERR-14；④ 无配方 → `E_NO_TARGET`；⑤ 取配方快照并登记。登记后、dispatch 前在锁外按本次快照重做区域解析；失败经 START-05，ERR-13 + 失败路下标。现状三步分离（✥ commands.rs:1105-1116）收敛为本事务。
- 纯音频不参与。被拒请求零副作用。测试：T-A03、T-A06。

#### 3.4.3 首帧顺序（START-02）

对每条路，在其首个可信原生帧上依次执行（可信 = 原生 `ContentSize` 两轴均为正，且读取在任何 Surface/QI/纹理 desc/丢弃/Recreate/pacing/readback 之前，NAT-01）。`Closed` 自订阅起按 START-04，不等本顺序完成。

1. **区域守卫与观察登记**（每路一次，先于比较、冻结、readback 与 B-ready）：区域路父整帧必须等于本批基线，且精确 crop 满足 `0 ≤ start < end ≤ frame`；不满足 → 终局 `E_TARGET_LOST`（`route_indexes` = 该路），不登记观察。通过区域守卫后，立即在同一仲裁截面登记该路权威源尺寸 = 请求 rect 的精确 w×h。窗口/显示器无区域守卫，直接在首个可信帧上登记权威源尺寸 = 该整帧原生 ContentSize。登记与 `expected_source` 无关，不等待冻结、readback 或 B-ready；每路只登记首个可信帧一次。
2. **比较**：以第 1 步登记的权威源尺寸为唯一比较基准；未登记即不存在本次观察，不得比较。携带 `expected_source` → 与该登记尺寸精确比较（窗口/显示器 = 整帧 ContentSize；区域 = 请求 rect 的 w×h，只核 DTO 与 rect 一致，不证明选区仍对准同一物理屏）。不等 → 该路第 1 步已登记的观察与 `E_START_SIZE_MISMATCH` 同一临界区写入并封存（START-05），不得因失配另造新登记。未携带 → 不做本步比较，但保留第 1 步观察。
3. **冻结构造**：在该权威尺寸上构造一次 `FrozenVideoGeometry`（GEO-02）。GEO-01 拒绝 → `E_RESOLUTION_UNSUPPORTED`（`route_indexes` = 该路）。区域 GEO-04 已在 START-01 完成，此处不再判定。失配且量化非法时第 2 步先于本步。
4. **种子**：以同一冻结值产出可读 NV12 种子。应用可控的分配/转换失败 → `E_CAPTURE_FAILED`（明细含路下标与尺寸；OWN-06）。完成即 **B-ready**。

空队列或非正/缺失 ContentSize 按 PH-03 等待，不撤销已有 B-ready；typed readback/buffer 取帧错误不是空队列，立即以 `E_CAPTURE_FAILED`（`route_indexes` = 该路）入槽，不得等待成超时。该 typed 错误观测通道是实现新增契约面，现状 `LatestFrame` 仅承载 `Option`（✥ `crates/sr-capture/src/wgc.rs:39-60`）。typed 会话打开失败（同意拒绝 / 目标无效 / 会话启动失败，✥ route.rs:2264-2267）立即入槽，码分别为 `E_CONSENT_DENIED` / `E_TARGET_LOST` / `E_CAPTURE_FAILED`，`route_indexes` 均为该路，不按空等。屏障不重建几何。产物口径 = START-05。测试：T-S01、T-S02。

#### 3.4.4 提交前守卫（START-04；该路按 START-02 第 1 步登记观察之后、提交之前）

对该路每个后续实际出队帧（读取点同 NAT-01），守卫自登记起生效，不等 B-ready；登记前到达的帧不产生尺寸/区域守卫事实，也不产生观察。Item `Closed` 自订阅起仍按本表：

| 路 | 事实 | 结果 |
|---|---|---|
| 任意 | Item `Closed`（自订阅起） | 终局 `E_TARGET_LOST`（`route_indexes` = 该路） |
| 区域 | 父整帧 ≠ START-01 基线，或 crop 越界 | 同上。不在提交时重解析 |
| 窗口/显示器 | 任一正尺寸 ≠ 该路 START-02 第 1 步登记的权威源尺寸（不论有无 `expected_source`，不论同比例） | 以该新尺寸与 `E_START_SIZE_MISMATCH` 同一临界区写入并封存 |
| 任意 | 非正/缺失 ContentSize | 不是证据：不发布、不撤销 B-ready、不产生新就绪 |
| 任意 | typed readback/buffer 取帧错误 | 终局 `E_CAPTURE_FAILED`（`route_indexes` = 该路），不得按 PH-03 空等 |

提交后 = NAT-04/05/06。只有 START-02 第 2 步的首帧比较失配保证零文件；本表失配的临时物按 START-05。无预览变体的 `rows` 是诊断，不是预览确认。测试：T-S06。

#### 3.4.5 终局仲裁（START-05；唯一仲裁点）

- **进入本槽的事实**：START-02/04 的失败；C 的普通失败输入仅 ERR-06/07/09；D 的逐站点既有码（START-07）；期限（PH-02/03/05 的全局到期 = ERR-19，仅 PH-04 局部 = ERR-08）；取消登记（ERR-17）；全槽预检冲突（`E_INTERNAL`，ERR-16）。START-01 的校验与准入拒绝不进批次。ERR-08 只能由 START-05 选中仍生效的 PH-04 产生；已撤销或旧超时通知只触发期限检查，不能作为普通失败事实入槽。
- **仲裁（唯一算法）**：竞态入口共用一截面。已有终局则保留，后到事实只参与清理。否则先按同一单调时钟处理期限：事件时 `t` 一律取进入 START-05 仲裁截面的登记时刻，不用实际完成时刻或定时器回调时刻；`deadline <= t` 即已到期（含 `t == deadline`），B-ready、D_READY、探测成功、连接成功只在 `t < deadline` 时成立。只比较仍生效的期限：B-ready 原子撤销该路期限，退出 B 即撤销 B 批期限；定时器回调是否执行不改变 `t`。对所有已到期且仍生效的期限，按范围类别优先：PH-02 全局 > PH-03 B 批 > PH-03 路/其他局部；同类取到期时刻最早者，同刻再按该类别顺序。下标集合按 PH-03 的唯一定义，不按事件处理时刻另取。未到期才接纳当次事实、取消或提交。Stop 仅当取消写入空槽时使 Start 返回 ERR-17；Committed 后该批次不再接受取消或期限终局，提交先胜出时，即使成功回执与状态事件尚未送达，Stop 也不再给该批次写终局。同一截面始终扫描当时仍可停止的已提交槽（终态/STOPPING 按既有扫描跳过，F37）。`requested` 含本次纳入停止的 `recording` 槽，以入槽而非事件送达为准；本次选中的槽在同一截面置为 `stopping`，同一槽不重复计入，仅当没有其他仍为 `recording` 的槽时重复调用才返回空扫描；已入槽且本次纳入停止的路仍收到异步停止通知；在途取消仍按本槽仲裁，纯音频保持既有行为。
- **观察封存**：`E_START_SIZE_MISMATCH` 与触发路的权威观察在同一临界区写入，然后封存。首帧比较用 START-02 第 1 步已登记的尺寸；START-04 用触发变化的新尺寸。封存前已按 START-02 第 1 步登记的路按其观察导出 `rows`；封存后才首次登记的路为缺席观察（`unavailable` + `E_MEASUREMENT_UNAVAILABLE`）。触发路自身不得缺席。
- **产物口径（唯一表述）**：除成功提交外，任何终局 = 零成品发布、零配方写入。仅 B 阶段终局另保证零文件、零探针产物。C/D 终局的临时物由 OWN 清理；返回截面未证实释放才置 `cleanup_pending: true`。
- 测试：T-S06、T-S10、T-A06。

#### 3.4.6 阶段 C 与 D（START-06 / START-07）

- **START-06（EXACT 元组）**：串行；EXACT = `{output_w, output_h, fps, effective_bitrate, gop = 2*fps, encoder, container, pixel_format = NV12}`。`container` 是批内常量，只作元组身份，不由探测证明容器封装；按完整元组去重，同尺寸不同 fps 或生效码率必须分别探测。每个不同元组以合成 raw NV12 探测一次（null 封装）。探测只证明编码器接受该元组，不声称验证容器封装或多会话并发；后者指向既有容器/同步 fixture（提案 §8.3 行 3、11、17、19），授权后验证，不是 §5.3 的像素证据。
- **选定边界与四类结果**：显式选择的通用初始化失败 → ERR-06，不回退 Auto；Auto 按固定冷链取首个通用初始化成功者，选定后不切换，链耗尽 → ERR-06（无 `route_indexes`）。缓存只影响候选顺序，不跳过通用初始化或 EXACT 探测。选择完成后，已选编码器拒绝 EXACT 元组 → ERR-07（`route_indexes` = 使用该元组的路），不切换。PH-04 局部到期 → ERR-08；探测 spawn/管道/IO → ERR-09。四类互斥，不得靠同一失败字符串落入多码；通过期限门后，工具定位或必需 I/O 失败归 ERR-09，只有单独非零退出才按通用初始化/EXACT 分流；Auto 推进须先证实前候选已清理且仍在期限内。typed 探测结果必须区分拒参、超时与宿主 I/O。
- **START-07**：按批内路序，每路依次：视频管道连接（PH-05）→ 打开供数门并记录本路 T0 → 等待首个合格新帧实际开始供数 → 发起 a0 连接并激活该路采集/写侧；每轨实际开始供数后才发起下一轨，此后才等待 a1 → 逐输入重复。禁止先连完全部音频。无合格新帧时不得启动 a0 的 PH-05 连接期限，也不得因门开后超过 5s 而返回局部 `E_START_FAILED`。供数门打开后只接纳 `source_timestamp >= T0` 且通过本路冻结几何检查的新有效帧；B 种子与 `< T0` 的帧按屏障前规则丢弃，B 种子只证明冻结几何可转换/readback，绝不进入媒体管道。首个合格新帧按源时间戳映射首个 CFR 槽；若该槽晚于槽 0，只用该同一个新帧补足此前空槽，不写旧种子。音频自 T0 起以静音样本填至激活，迟到样本按 001 裁切。清理按 OWN-01。
- **D 失败站点（唯一映射）**：不把全部 D 失败收成一个码，逐项如下。

| 站点 | code | route_indexes |
|---|---|---|
| 视频/音频建管、sidecar spawn、非超时管道连接失败 | `E_START_FAILED` | 当前路 |
| 创建记录目录或写启动清单失败 | `E_START_FAILED` | 当前路 |
| D 布局前应用音源身份校验失败 | `E_TARGET_LOST` | 当前路；在输出资源分配前失败，不产生记录资源 |
| 端点激活前校验 = EndpointInvalid | `E_TARGET_LOST` | 当前路；在输出资源分配前失败，不产生记录资源 |
| 端点激活前其他校验错误 | `E_CAPTURE_FAILED` | 当前路；在输出资源分配前失败，不产生记录资源 |
| System 默认渲染端点解析失败 | `E_LOOPBACK_UNAVAILABLE` | 当前路；在输出资源分配前失败，不产生记录资源 |
| 启动期首写失败或录制 sidecar 提前退出 | `E_START_FAILED` | 当前路 |
| CFR 线程创建失败 | `E_INTERNAL` | 当前路 |
| 管道连接超时 | 按 PH-05：全局到期 = `E_START_TIMEOUT`；否则 = `E_START_FAILED` | 全局到期 = None；否则 = 当前路 |
| 音源激活 = LoopbackUnavailable | `E_LOOPBACK_UNAVAILABLE` | 当前路 |
| 音源激活 = EndpointInvalid | `E_TARGET_LOST` | 当前路 |
| 其他采集/音源启动失败 | `E_CAPTURE_FAILED` | 当前路 |
| 音频写线程或 route worker 创建失败 | `E_INTERNAL` | 当前路 |

- **每路媒体时钟（PH-08 唯一定义）**：T0 = 该路视频管道连接完成、协调器打开供数门的时刻。只排除 T0 之前的等待；T0 之后各输入按同一时间轴对齐，不因 a0/a1 迟到、另一路连接或后续帧而重置或跳过。
- **D_READY**：该路要求的全部输入已按序连接并开始供数，且首个合格新帧已供数（纯视频路只要求视频与该新帧）。无合格新帧时，该路与批次均不 D_READY，不得进入 START-03；该等待只受 PH-02 截断，不新设 D 局部期限，到期 = `E_START_TIMEOUT`、`route_indexes = None`。批次 D_READY = 全部路 D_READY，是 START-03 的前置。
- 测试：T-S08、T-S09。

#### 3.4.7 提交（START-03）

- 前置：批次 D_READY；槽位与可失败发布数据已在临界区外备齐。
- 临界区（持 `routes` 锁并进入 START-05 的截面；区内无 I/O/事件/hook/join）：按 START-05 通过终局与期限门后，同锁先查全部槽。冲突 = 本次待插入的任一路由槽键在提交截面已存在（任意状态，含 recording/stopping/finalizing）；命中 → 不插入任何槽、`E_INTERNAL`、`route_indexes = None`，按 OWN-01/02 回滚整批 D 资源，释放条件按 OWN-04；成品路径预留冲突不算槽冲突。否则一次插入并置 Committed，新槽以 `recording` 入槽；路由资源及其在途获取责任移交给已提交路，不再计入启动侧回收，并释放准入。本规格不固定这些状态写在锁内的先后顺序，只规定可观察结果：Stop 首次能扫描到新槽时，停止责任已随路移交；唯一成功回执发出时，移交完成且准入已释放。不另判期限。
- 后置：配方写入见 §3.9；成功回执恰一次。锁外按槽的当前状态交付，不得晚发覆盖 STOPPING 或终态的旧 `recording`（现状 ✥ commands.rs:620-626 在插入后无条件发布；A 改为按当时槽状态）。
- **提交态与资源移交**：仅当批次 D_READY 且终局/期限门通过才允许提交。OWN-01 明定归协调器的 C 探针不属于该路移交。模型中的 `routeHeld=["dir"]`、`routePending=["pipe"]` 仅是单路观测例，不限定实际资源清单。v8/v9 只验证已就绪夹具成功提交时的回执、准入与资源归属，以及提交后的发布、停止扫描与收尾；未达 D_READY 时拒绝提交、提交后批次取消或期限到期仍是 SDD/TDD 断言，不列为这十条轨迹的验证结果。
- **停止与发布**：`stop_all` 的扫描与 `requested` 口径见 START-05。停止后 publish 必须反映当前槽位（stopping 或终态），不得晚发旧 `recording`。
- **收尾与观测日志**：同一路重复 finalize 不增加成品发布计数；`onPublish` 与 `onStopScan` 记录 `routeIds` 时先复制，后续修改不得改变已记录日志。此处只约束这两个观测接收器，不扩展到其他数组参数或生产日志。
- 测试：T-S06、T-S10。

#### 3.4.8 所有权与清理（OWN）

- **OWN-01**：每个获取物自取得即登记所有者。C 探针归协调器。D 每路自本路首笔预留起只拥有本路记录资源。失败时先信号全部再观察全部；只清自有物；不删外来/保留/收尾器待定路径；未知归属保留原错误与可回收物。
- **OWN-02**：B 不创建文件或探针；C 可拥有探针子进程与临时物；D 起可拥有记录目录、临时清单、子进程、管道与音频。提交前不发布最终媒体。终局口径 = START-05，本条不复述。
- **OWN-03**：未提交批次的 worker 永不做最终文件提交或槽位发布。
- **OWN-04**：失败批次的准入在全部取得物均已证实释放时释放。取得物 = (a) 已按 OWN-01 登记、尚未释放的资源；(b) 在途获取，含失败信号之后才完成的获取。释放证明 = 自有子进程实际 join/退出码、句柄与管道关闭、自有临时物删除或所有权已移交；外来、保留、收尾器待定路径不计。在此之前的新视频 Start 是否拒绝，只按 START-01，本条不另设总闸。失败的 Start 最多等待 PH-06：返回原终局错误；仅当返回截面尚未证实释放才置 `cleanup_pending: true`。不新设守护进程，不承诺全部干净或驱动抢占。纯音频保持旧规则。覆盖层 Open 半边属 B。
- **OWN-05**：原生 teardown 顺序 = NAT-08。
- **OWN-06**：分配诚实边界，定义在 §3.2。
- **OWN-07（发送器终止准入门控；NAT-04/06/07 仅引用）** 终止事实门控发送器：幕次期限到期或 terminal loss（比例变化/目标丢失/低于冻结输出/恢复失败等）一经成立，CFR 发送器**不得再 ADMIT 新写**；已准入的合法写允许排空；普通 CFR 重复（零帧间隙）仅在非终止状态允许；该门控独立于原生 teardown 是否阻塞（capture-before-sender 停止顺序可保持）。**"成立"按单调截止判定：逻辑期限到期即成立，不依赖泵是否已返回写 terminal fact；发送器准入与可读成功接受共用该截止——即使 readback 在期限前开始、期限后完成且帧可读，也在释放 readback 前按截止拒绝新 ADMIT。**
- **`stop_all` 与在途批次**：取消登记与 `requested` 的范围 = START-05。对已入槽且本次纳入停止的路由，停止通知异步执行，无同步回收等待；子进程退出以自有 FFmpeg child 退出码/等待为证明，Job 对象是尽力而为。
- **入口同核与锁序**：Tauri 命令、托盘、直接 Rust 提交都走同一核心仲裁，直接 Rust 无假桌面槽；桌面/核心锁序 `snapshot_lock → routes → 仲裁临界区`。

### 3.5 生产原生 WGC 泵（NAT）

**动机（F4）**：锁定库在 ContentSize 变化时丢弃 resize 帧，公共 `Frame::width/height` 是纹理 desc；仅包装回调无法在首帧取得原生权威 ContentSize，故需要窄化原生泵。

| ID | 前置/适用 | 守卫 | 线性化点 | 后置 | Owner | 允许副作用 | 期限/失败证明 | 测试边 |
|---|---|---|---|---|---|---|---|---|
| NAT-01 | 原生 WGC 会话 | 单 MTA owner worker（复用 F6 保活先例：`CoIncrementMTAUsage`，R9 观察 wgc.rs:342-382）；CreateFreeThreaded 池 → 捕获会话；循环 `TryGetNextFrame` 排空实际出队；**空队列与真实错误是不同状态**；**对每个实际出队帧：原生有符号 `ContentSize` 分类及其失效守卫必须发生在任何 Surface/QI/纹理 desc/丢弃/Recreate/pacer/readback 之前**；池/纹理检查仅在可信守卫之后；Surface 失败绝不是比例证据；已知正失效不因后续 Surface 失败丢失。仅订阅 Item `Closed`；回调只登记事实并唤醒，无 D3D teardown。显式 With/WithoutCursor 保留 | 元数据守卫（每实际帧） | 有效元数据观察或 typed 迁移；无隐藏回退 | `sr-capture::wgc` | 帧资源；无输出文件 | PH-03 唤醒预算；编译/OS UNPROVEN | T-G09、T-S01 |
| NAT-02 | ContentSize 为零/不可读/非正 | 不是比例证据、不是源尺寸证明。不产生新就绪证据，不撤销已有 B-ready；运行 = 不发布该帧。等待 = START-02。最小化/零帧保持既有跳过不出帧；真实读错误 ≠ 空队列；不开启/不延长恢复幕次 | 元数据分类 | 不发布；无新幕次；无失效（除非独立证据） | `sr-capture::wgc` | 无 | PH-03；不延期 | T-G09、T-S05 |
| NAT-03 | B 屏障的原生侧条件 | 首个可信原生帧的判定（NAT-01）；元数据匹配 + 旧 Surface 可在 B 剩余时间内做**至多一次**同会话修复（不重置 B 计时）；B 种子必须是由该路 `FrozenVideoGeometry` 产生的可读 NV12 帧（BGRA 种子不是 NV12 证明）。首帧顺序、区域校验、提交前守卫与观察封存 = §3.4.3/§3.4.4/§3.4.5，本行不复述 | 该路首个可信元数据 | 绝不静默采用新几何 | `sr-capture::wgc` | 帧资源；屏障前无输出副作用 | PH-03 | T-S01、T-S02 |
| NAT-04 | 已提交活动路 | 每个正尺寸帧在 Surface/Recreate/pacing 之前交叉乘法检查。比例变化 → 立即 `E_SOURCE_ASPECT_CHANGED` 闩锁 + 撤销发布（先于 Surface）；非法帧永不转换/编码。**区域严格守卫先于通用比例分类，也先于 below-output 分类**；区域守卫 = F33 现状谓词（display_device/GDI 键存在、原点与尺寸等于启动值）加逐帧父全帧基线与 crop 边界（F42）；区域运行期任一守卫不满足 = 路由本地 `E_TARGET_LOST` + 正常收尾（既有生产码名 ✥ route.rs:2700-2706）；运行期沿用 START-01 的同一基线，不重解析；枚举错误为噪声（F33），不是 P4；Item `Closed` → `E_TARGET_LOST`（所有目标）。首因持久化 = NAT-07。**发送器准入与排空 = OWN-07（引用，不复述）**；普通停止/sidecar 退出/自然结束/收尾错误不影响兄弟路 | 正元数据检查 | 路由本地停止；合法已排队写可排空；兄弟路继续 | `sr-capture::wgc`、路由 worker | 丢失前发布有效帧；丢失后停止发布 | 运行期；无墙钟失效 | T-S03、T-S11 |
| NAT-05 | 已提交路同比例源低于冻结输出（P2） | **规则 = §0 P2 行（本行不复述）**。本行仅定义：区域严格守卫（NAT-04 区域条款）先行；线性化点 = 正元数据检查（区域守卫后）；结果 = 路由本地 typed 停止，其他路继续 | 正元数据检查（区域守卫后） | 路由本地 typed 停止；文件尺寸不变 | `sr-capture::wgc`/路由 | 停止发布；正常收尾 | 运行期；无修复尝试 | T-S04、T-L2-05 |
| NAT-06 | 已提交路合法同比例 resize 仍 ≥ 冻结输出且需修复（P3） | **规则 = §0 P3 行（唯一权威；本行不复述）**。本行仅定义：修复在**同一捕获会话**内处理（不重开捕获）；线性化点 = 该幕次首次修复需求；到期/终止事实按 OWN-07 单调截止；幕次失败是该路由终结性停止，不是新尝试；零尺寸帧不开启/不延长幕次（NAT-02）；无回退/放大/兄弟路影响 | 该幕次首次修复需求 | 幕次内恢复或路由本地失败（§0 P3 后置） | `sr-capture::wgc` | 同会话 Recreate；输出尺寸不变 | PH-07 | T-S05（L1 逻辑时钟）、T-L2-06（L2 观测） |
| NAT-07 | 运行期首因与 CFR 传播 | 源丢失一旦已知即存活于 Surface/readback 失败；stop_notice 首因提升并在 end/join 后重读；既有 CFR/音频 EOF/worker/finalizer/route-monitor 链路保持；携带 §3.6 对应的原因码；不伪报正常完成；终止后不补帧（非终止的普通 CFR 重复仍按 OWN-07）；**发送器准入门控 = OWN-07（引用，不复述）** | 首个成功写入的丢失事实 | 路由本地 stop_notice 贯穿收尾/失败 | 路由 worker/finalizer | 收尾有效媒体；非法帧不转换 | 运行期；如实收尾 | T-S03、T-S04 |
| NAT-08 | 停止/teardown | 停止发布并唤醒；revoke/Closed 恰一次；释放帧/映射/纹理；**先池 close、后会话 close**（R9 观察：锁定源 capture.rs:343-395 源码先例）；释放上下文/设备；`RoUninitialize` 仅初始化成功过才调用；join 仅真实已退出线程；部分初始化只清自有物；capture-before-sender 停止顺序可保持；即使原生 teardown 阻塞，OWN-07 的终止事实门控仍生效 | 停止发布/唤醒 | 资源已释放或所有权待定；不假称"全部干净" | `sr-capture::wgc` | 仅自有对象 teardown | 运行期；无 OS 抢占承诺 | T-S07、T-G09 |

**依赖纪律**：A 不新增依赖、不修改任何 Cargo.toml。本仓库清单未声明所需 feature，但锁定依赖已向共享的 `windows` 包请求（F41）；按 Cargo feature 统一**推断**可直接命名该路径——**编译/运行 UNPROVEN**。仅当实现切片的编译验证证明确需修改清单时才触发 OPEN-6（§3.7）。

### 3.6 运行期失效索引

已提交路的事实、守卫与码只见 NAT-04..08 与 ERR-10..13。本节不是第二谓词。提交前走 START-04/05；提交后只停该路。

### 3.7 暂定测量的无会话读取（API-02 窗口/显示器行的执行规则；验证状态如实标注）

**API-03（测量）`tentative_capture_size`（内部测量函数，非 Tauri 命令）**：对窗口（HWND）与显示器（HMONITOR）目标，经锁定 windows-capture 2.0.1 **公开面**取得 WGC 捕获项尺寸：

- 观察证据（✥ 锁定源，2026-11-24）：
  1. `Monitor::from_raw_hmonitor(*mut c_void)` / `as_raw_hmonitor()` 为锁定库公开 const 构造器（`monitor.rs:415-427`）；窗口对应 `Window` 面同理；
  2. `TryInto<GraphicsCaptureItemType> for Monitor`（`monitor.rs:440-452`）与 `for Window`（`window.rs:363-375`）经 `windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()` + `interop.CreateForMonitor(HMONITOR)` / `interop.CreateForWindow(HWND)` 创建捕获项（`:447-448`、`:370-371`）——**interop 创建只构造 `GraphicsCaptureItem` 对象，不创建帧池、不创建会话、不开始捕获**；
  3. `GraphicsCaptureItemType` 是公开 enum，变体为公开元组，携带 WinRT `GraphicsCaptureItem`（锁定源 `settings.rs:15-23`）；
  4. 锁定源自身在**创建会话之前**调用 `item.Size()`：`graphics_capture_api.rs:179`（`Direct3D11CaptureFramePool::Create(..., item.Size()?)` 先于 `:183` `CreateCaptureSession`）与 `:226`（FrameArrived 闭包初始化再次读取）——即 **`Size()` 读取不要求活动会话**，是纯 WinRT 属性读取。
- **推断**：因此窗口/显示器的暂定尺寸可经"interop 构造 item → `Size()`"取得，**全程无捕获会话、无帧池、无文件**；区域目标不经此路径（区域行来自精确已确认矩形，API-02）。
- **验证状态（如实标注，UNPROVEN）**：compile/OS/runtime 均未验证。**feature 事实（F41 ✥）**：本仓库 `crates/sr-capture/Cargo.toml:19-25` 与 `crates/sr-pipeline/Cargo.toml:25-33` 未声明 `Graphics_Capture`/`Win32_System_WinRT_Graphics_Capture`；锁定依赖 windows-capture 2.0.1 对同一 `windows` 0.62.2 包启用了这两项（registry `Cargo.toml:86,108`；`Cargo.lock:4611-4634` 单一共享包）。**推断（未编译验证）**：按 Cargo feature 统一，本仓库 crate 内可直接命名 `windows::Graphics::Capture` 路径而无需修改清单；测量本身只经 `windows-capture` 公开 `TryInto` + 对返回值调用 `Size()`。**条件性需求（OPEN-6）**：实现切片先以 `cargo check --locked --offline` 验证；仅当证明确需修改清单（新增 feature/依赖）时停下请求用户批准——不猜 API、不自动加；不可行且未获批 → 该切片 STOP。
- 失败映射：interop/`Size()` 调用失败或测得任一轴 ≤ 0 → 该行 `unavailable`（ERR-04；§3.3 状态语义第 1 条），查询不 panic、不折叠为 0；不设最小化判定分支——最小化窗口的 `Size()` 结果 UNPROVEN，以测量结果为准；**不以 client rect/外框/DEVMODE 尺寸替代 WGC 捕获项尺寸**（设计稿 §1：实际捕获源物理像素权威）。

### 3.8 UI 契约（冻结设计稿 §2.1–§2.3、§3 的 A 范围）

设计稿（`docs/design/009-source-aspect-and-region-cancel.md`，Version 2，字节冻结）§2.1–§2.3 与 §3 的文案与交互语义由该稿唯一权威；本文只定义其与 A 后端的接线。

- **档位控件（设计 §2.1）**：`输出分辨率` 标签；下拉选项与顺序固定 `原始尺寸`（默认）/`长边不超过 3840`/`长边不超过 2560`/`长边不超过 1920`/`长边不超过 1280`；控件下提示 `只缩小，不放大；宽度和高度按各目标的实际画面比例计算`；替换现有固定画布下拉（F11 `ui/app.js:363-369`）；不得使用"高清/标清"名称；区域画质控件不与档位合并。
- **逐路尺寸行（设计 §2.2）**：按当前目标顺序逐路显示 `源 {w} × {h} · 比例… → 输出 {w} × {h}`；开始栏短摘要只显示共享档位（如 `输出：长边不超过 1920`），展开摘要逐路复用同一批行；配置区与摘要不产生两个结果；`未放大` 标记按设计稿语义（不等于逐像素不变）。
- **计划键与本地实例（唯一身份模型）**：计划键 = `(tier, 有序目标元组)`，逐字段逐序比较；窗口 = hwnd，显示器 = 现有序数，区域 = 实际发出的设备键 + 整数矩形。显示查询实例 = 当前显示行所属的计划查询，按本地发出顺序单调递增；普通计划响应须先匹配发出时的计划键与有序选择实例，再按序号接纳。较新结果被接纳后，旧结果不得覆盖，同键同选择的两次刷新倒序返回时也只接纳较新结果。点击前重查是独立校验实例，请求本身不替换显示查询实例；只有身份仍匹配且重查结果不同、实际替换显示行时，才以该请求的原发出序号晋升为显示查询实例，并与刷新共用单调接纳规则。刷新、tier 变化、目标增删触发的新计划被接纳后才更新显示查询实例。选择实例 = 每个目标键的一次选择，区域以 `request_id` 绑定，移除后同键重选也是新实例。`target_index` 只是查询内行号，`StartFailure.rows` 只按有序目标元组下标对齐，二者都不是计划键。这些实例号仅在本地使用，不是 IPC 票据、不进覆盖层协议。
- **行来源**：`plan_video_sizes` 的行，或计划键相等且属于当前显示查询实例的 `StartFailure` 按行回执。UI 不自行计算。
- **六种尺寸状态与开始门禁（设计 §2.3）**：

| 状态 | 逐目标文案 | 开始行为 |
|---|---|---|
| 初次测量中 | `正在确认实际画面尺寸…` | 该路不显示拟输出尺寸；开始按钮禁用 |
| 已就绪 | `源 … → 输出 …` | 所有视频路均就绪、合法时才可开始（A 不含设计 §5.3 的框选/启动互斥，属 B） |
| 无法取得 | `暂时无法确认实际画面尺寸，不能开始` | 开始按钮禁用；可经现有"刷新"重试（✥ `ui/app.js:188,1960` 既有刷新入口） |
| 已过期 | `画面尺寸已变化，请重新确认` | 旧行不可启动。接纳新行后的求值见下方流程，本格不另定义 |
| 档位不可用 | `所选输出尺寸不满足像素或编码限制：{w} × {h}` | 开始按钮禁用；不自动改档、放大或补边 |
| 启动测量不一致 | `实际画面尺寸已变化，请核对新尺寸后重新确认` | 文案见本格。触发与是否贴回 = 下方流程，本格不另定义 |

- **计划行状态 → 界面状态（唯一映射）**：`ready` → 已就绪；`unavailable` → 无法取得；`unavailable_too_small` 与 `unsupported` → 档位不可用（尺寸取该行拟输出）。无可用行且查询在途 → 初次测量中；在途查询不覆盖已有可用行。选区 <64 的 `unsupported` 行不进界面。
- **实际启动点击（唯一流程）**：只有通过既有告知门禁、即将调用启动 API 的点击进入；首次只展开告知的点击不忙碌（✥ `ui/app.js:853-869`）。进入忙碌时冻结 routes、计划键、显示查询实例、显示行、告知签名与有序选择实例；告知签名 = 既有 `{mode, dto, fmt}`（dto 已无 `canvas_*`，✥ `ui/app.js:849`）+ `tier`。键或签名变化使旧告知与旧计划行不可启动；tier 变化同时要求新显示查询实例。最终检查与 invoke 在同一同步段，中间无 await。invoke 前必须同时核对 `(计划键, 有序选择实例, 显示查询实例)` 与快照一致，并核对含 tier 的告知签名；点击自己的校验重查不使该快照失效。任一项已变，或显示查询实例已被更新计划取代 → 退出忙碌、复位确认、不改较新的行、不调用 Start。重查与快照的 `status`/`source_w`/`source_h` 全同且键未变 → 调用 Start（`expected_source` = 快照显示源尺寸）。任一不同 → 不调用：以返回行替换显示行，显示批次提示 `画面尺寸已变化，请重新确认`，复位确认，退出忙碌，按新行求值。
- **回执归属（通过上方门之后才适用）**：按行回执只有在 `(计划键, 有序选择实例, 显示查询实例)` 与快照一致时才应用；同键重选后的旧选择实例回执一律丢弃，被更新显示查询取代的响应只退出忙碌、不改较新行。成功只删除仍属于快照且已启动的选择实例，不清除后来的选择或区域请求（与现状全清 ✥ `ui/app.js:894-896` 不同，A 明确改这一点）。ERR-07 的拒绝标记只由下一次显式刷新或允许的新计划查询清除，不自动重试，也不因 P1 拒档自动重查。无轮询、无后台刷新。
- **退出分支状态（唯一映射）**：所有分支均退出忙碌并复位确认为 Idle；其余动作只按下表，不另设隐式复位。

| 结果 | 显示行 | 选择实例与显示查询实例 |
|---|---|---|
| 成功 | 不变 | 仅删除快照内且已启动的选择实例；显示查询实例不变 |
| 重查不同 | 以返回行替换并按新行求值 | 选择实例不变；记录新显示查询实例 |
| 重查被更新查询取代 | 不改较新行 | 选择实例不变；保留较新显示查询实例 |
| 校验重查失败 | 身份仍匹配才把当前显示查询实例的行标为无法取得，其他可用行保留；不调用 Start | 均不变 |
| 结构化 Start 拒绝 | 只按 `code` 分流到下列 ERR-05/07/17 或其他失败，不归入校验重查失败 | 均不变 |
| ERR-05 | 用同键同显示查询实例的 `rows` 替换，显示「启动测量不一致」，旧行不可启动 | 均不变；`rows` 仍绑定快照计划键与查询实例 |
| ERR-07 | 受影响行标为档位不可用 | 仅处理快照下标仍存在的选择实例；显示查询实例不变 |
| ERR-17 | 不变；静默，不提示 | 均不变 |
| 其他失败 | 不变；按 `code`/`message` 提示 | 均不变 |
- **已过期与新行**：旧行不可启动。接纳新行后按状态映射求值。`画面尺寸已变化，请重新确认` 是本次批次提示，不是新行的持久状态。
- **截图模式不回归**：截图继续提交未吸附的物理矩形（✥ `ui/region.js:126-129`：只有 record 调用 `snapPhysicalRect`；✥ `region.rs:695-709` 原样传矩形）。录制退役取偶不改变截图。录制确认的单屏/跨屏拒绝保持；截图跨屏拼合保持。具名回归 T-J06。

- **A 的文件范围（设计稿 §8）**：`ui/app.js`（档位控件/逐路行/状态门禁/重查比较/失配重建/忙碌禁用/比例文案）、`ui/api.js`（`plan_video_sizes` 接线；`startRoutes` 携带 `tier` 与 `expected_source`；启动失败按 `StartFailure` 结构化载荷传递）、`ui/index.html`（仅在需要时调整说明）。**`ui/region.js` 与 `ui/region-geometry.js` 的 A 修改仅限**：退役 record 模式的 `finalRect`/`snapPhysicalRect` 偶数吸附与吸附尺寸展示（确认并显示精确物理奇数矩形，✥ `region.js:126-129,190` 现状）、保留 `MIN_CLIENT_PX = 10` 为拖拽误触阈值（不承担后端最小尺寸裁决）✥ `region.js:134`；B 的 OverlayRef/取消按钮接线不在 A。

### 3.9 托盘重放

- **配方 = 最后一次成功提交批次的精确有序 routes（剥离 `expected_source`）+ 提交时的 tier**（START-03）；无 revision、draft 或票据耦合。既有 `remember_routes(routes)`（✥ `commands.rs:976`）迁移为该配方写入。
- 托盘"开始"= 重放配方：routes 不携带 `expected_source`（API-04），tier 取自配方（非当时 UI 选择），设置快照/编码器仍按既有 `start_routes_impl` 时点读取（✥ `commands.rs:959-968`）。
- 托盘 Start 的守卫 = START-01；失败零配方写入 = START-05。
- 托盘提示按 `code: message` 格式化 `StartFailure`（现状为 String 提示，✥ `lib.rs:362`）。

### 3.10 期限表（PH；期限为协调器决策/反馈期限，非底层抢占保证）

| ID | 适用 | 期限与到期结果 | 起点 | 测试 |
|---|---|---|---|---|
| PH-02 | Start 全局 | 单调绝对 75s，截断一切阶段、不因阶段重置；到期登记为终局事实 `E_START_TIMEOUT`（§3.4.5） | 取得启动准入 | T-S01/T-S06 |
| PH-03 | B 首帧 | `batch_deadline = 首个 dispatch + 6s`；`route_deadline(i) = min(dispatch(i) + 3s, batch_deadline, PH-02_deadline)`，未 dispatch 的路不发生 route_deadline；各路并发推进，不串行等待。选中 PH-02 → `route_indexes = None`；选中 B 批期限 → 在该批期限到期时刻仍未 B-ready 的全部路（含尚未 dispatch 的路），按请求路序升序；选中路期限 → 到期时刻等于被选中到期时刻、且在该时刻仍未 B-ready 的全部路，升序，不并入到期更早或更晚的路。集合只按到期时刻取，确定后不被迟到 readback、B-ready、后续帧或取消改写 | dispatch | T-S01 |
| PH-04 | C 预检 | 每子进程 8s，自该次探测开始计时，结果被接纳即撤销对应期限；C 总计 48s（含冷 D4 链/探测/清理），自预检开始计时，C 完成被接纳并转入 D 即撤销 C 总期限。期限是否胜出由 START-05 统一裁决；ERR-08 只由 START-05 选中仍生效的 PH-04 产生，选中 PH-02 时 = ERR-19 | 各次探测开始 / 预检开始 | T-S08 |
| PH-05 | **D 管道连接（唯一定义；他处仅引用）** | 每次 connect 的 `effective_wait = min(5s, PH-02 剩余时间)`（剩余为 0 时为 0），自对应 connect 调用开始；连接成功被接纳即撤销对应期限。PH-02 剩余 **<5s** → 局部期限与全局期限同刻；**=5s** → 两者同刻；**>5s** → 局部期限在 5s 时到期。期限是否胜出由 START-05 统一裁决：选中全局到期 → `E_START_TIMEOUT`（ERR-19）+ None；选中连接局部到期 → 既有 `E_START_FAILED` + 当前路（✥ route.rs:2183-2188 → commands.rs:1621，F40）。**取代范围**：`specs/001-screen-recorder.md:190` 与 `:334` 中对 009A 新视频 Start 的"连接等待外置超时 ≥5s"下限同时由本行取代；`:334` 的历史实测原文不改，其余契约按引用保留 | 对应 connect 调用 | T-S09 |
| PH-06 | 失败/中止回收 | 单一全局 2s 窗口，poll ≤25ms；= 失败的 Start 调用返回前等待清理的最长时间（OWN-04），等待对象覆盖已取得未释放资源与在途/迟到完成获取；可在 75s 用尽后执行；不计入启动时间；不按路重置 | 首个失败信号 | T-S07、T-S10 |
| PH-07 | 运行期恢复幕次期限 | 数值 = §0 P3 行；线性化点见 NAT-06 | 该幕次首次修复需求 | T-S05 |
| PH-08 | 时钟起点 | 定义 = §3.4.6 | 见 §3.4.6 | T-S09 |

表数值为技术提案；正式评审可整表调整。

## 4. 错误路径

每个码只在此表登记一次条件与定义出处；条件本身见"定义"栏所指的唯一位置。

| ID | typed 错误 | 条件 | 定义 | 测试 |
|---|---|---|---|---|
| ERR-01 | `E_RESOLUTION_UNSUPPORTED` | 计划行，或首帧冻结构造。应用分配失败不是本码 | GEO-01；START-02 第 3 步 | T-G01、T-G05 |
| ERR-02 | `E_INVALID_REGION`（既有码） | 物理轴 <64。确认、计划、Start 校验同码 | GEO-04；API-05；START-01 | T-G08、T-A05、T-J04 |
| ERR-03 | `E_REGION_OUTPUT_TOO_SMALL`（新） | 量化输出轴 <64。处置 = §0 P1 | GEO-04；START-01 | T-G08、T-J04 |
| ERR-04 | `E_MEASUREMENT_UNAVAILABLE` | 计划行 `unavailable`；亦为缺席观察行的原因码。触发失配的路不得用本码缺席 | §3.7；START-05 | T-A01、T-J02 |
| ERR-05 | **`E_START_SIZE_MISMATCH`（新）** | 载荷 `rows`。只有首帧比较失配保证零文件 | START-02 第 2 步；START-04；START-05 | T-S02、T-A02 |
| ERR-06 | `E_ENCODER_SELECTION_UNAVAILABLE` | 选择完成前链耗尽或显式选择通用初始化失败。无 `route_indexes`。`E_ENCODER_UNAVAILABLE` 仅为本码的 wire 兼容别名；Rust 变体 `EncoderUnavailable` 保留为内部别名，ERR-07 不得复用旧别名；`sr-core` 另一份码表不在 A 迁移面 | START-06 | T-S08 |
| ERR-07 | `E_ENCODER_PARAMETERS_REFUSED` | 选择完成后参数拒绝。`route_indexes` = 使用该元组的路 | START-06；§3.8 | T-S08、T-J03 |
| ERR-08 | `E_ENCODER_PROBE_TIMEOUT` | 仅 PH-04 局部到期 | PH-04 | T-S08 |
| ERR-09 | `E_ENCODER_LAUNCH_IO` | 探测 spawn/管道/IO。与 ERR-06/07 互斥 | START-06 | T-S08 |
| ERR-10 | `E_SOURCE_ASPECT_CHANGED` | 已提交路，区域守卫之后 | NAT-04/07 | T-S03、T-L2-02 |
| ERR-11 | `E_SOURCE_TOO_SMALL_FOR_FROZEN_OUTPUT` | 已提交路。规则 = §0 P2 | NAT-05 | T-S04、T-L2-05 |
| ERR-12 | `CAPTURE_RECOVERY_FAILED` | 已提交路。规则 = §0 P3 | NAT-06 | T-S05、T-L2-06 |
| ERR-13 | `E_TARGET_LOST`（既有码） | 准入面无下标；启动面有 `route_indexes`；运行期路由本地。三分面见定义，本格不复述 | START-01；START-02 第 1 步；START-04；START-07；NAT-04 | T-S01、T-S06、T-S03、T-S11、T-A03 |
| ERR-14 | `E_CLEANUP_PENDING` | 仅当 START-01 走到清理占用。不是无条件覆盖，也不取代原终局码 | START-01；OWN-04 | T-S07、T-A06 |
| ERR-15 | `E_INVALID_AUDIO_PLAN`（既有） | 桌面区域/显示器零音源用本码。核心区域零音源的现状码是 `E_TARGET_LOST`，A 不改。两码不合并 | ✥ commands.rs:1466-1475；route.rs:1976-1981 | T-A04、T-S13 |
| ERR-16 | **既有码族（经 `StartFailure.code` 原样返回）** | Start 同步可达：`E_INVALID_CONFIG`、`E_INTERNAL`（D 线程创建 = 当前路；零插入槽冲突 = None）、`E_LOOPBACK_UNAVAILABLE`（当前路）、`E_START_FAILED`（建管、sidecar spawn、创建目录/写启动清单、启动期首写、sidecar 提前退出、非超时连接失败 = 当前路；连接超时按 PH-05）、`E_CAPTURE_FAILED`（当前路）、`E_ALREADY_RECORDING`、`E_NO_TARGET`、`E_CONSENT_DENIED`（会话打开 = 当前路）。不是新 Start 同步失败：`E_FINALIZE_FAILED` 与 fixture 码（`E_WAIT_TIMEOUT`、`E_SIDECAR_EXIT`、`E_DISK_FULL` 等，行见提案 §8.3）。码文本来自 `RouteError` Display（✥ route.rs:203-224） | 各既有站点；START-02/03/07 | T-A06、T-S07 |
| ERR-17 | **`E_START_CANCELLED`（新）** | 仅当取消写入空终局槽。后到的 Stop 不掩盖已定终局 | START-05 | T-S10、T-A06 |
| ERR-18 | **`E_START_IN_PROGRESS`（新）** | 准入被在途批次占用。零副作用。托盘有活动槽时先走在录拒绝 | START-01 | T-A06 |
| ERR-19 | **`E_START_TIMEOUT`（新）** | PH-02 与 PH-05 全局：`route_indexes` = None。PH-03 的下标集合唯一定义 = START-05/PH-03。不伪报为管道/IO 错误 | PH-02/03/05；START-05 | T-S01、T-S06、T-S09 |

**显式拒绝总则**：任何尺寸/档位/编码器限制只产生上述 typed 拒绝；**永不**静默改档、静默放大、补边或改写裁剪。

## 5. 测试计划（REQ → 测试映射）

### 5.1 目标定义（唯一规范目标；目标文件名带 009a 后缀；canonical 测试名中 12 个沿用冻结设计稿 §9.2 名，新测试用 `009a` 名）

- **G** = `crates/sr-capture/tests/video_geometry_009a.rs`（几何/转换/泵协议 L1；窄化真实状态注入，非伪造捕获模型；无生产校验器依赖）；
- **S** = `crates/sr-pipeline/tests/video_start_009a.rs`（核心启动事务：首帧顺序、终局仲裁、阶段 C/D、时钟；生产构建器、区域守卫顺序；L1 无 WGC/FFmpeg 子进程）；
- **A** = `src-tauri/tests/video_admission_009a.rs`（**链接正常 `screen_rec_lib`**，非 007 cfg(test) 面；无 `#[path]` 拷贝；经窄化真实协议接口注入 I/O）；
- **J** = `tests/ui/source_aspect_output_009a.test.cjs`（生产 JS 状态；无浏览器）；
- **L2** = `tests/sr-itests/tests/source_aspect_output_009a.rs`（**全部 `#[ignore]` 默认**，真实运行另行授权）。
- 测试调用真实生产协议入口或窄化的真实状态注入点；无复制模型/仅测试可用的生产 helper。
- 未来命令合同（原 v4 未执行任何命令；R12 仅复跑 spike `check.mjs`；目标选择即隔离，不连带编译 007 目标）：G/S/A/L2 各为 `cargo test --locked --offline -p <crate> --test <目标文件名去掉 .rs>`（L2 `#[ignore]` 默认）；J 为 `node tests/ui/source_aspect_output_009a.test.cjs`；生产库 `cargo check --locked --offline -p screen-rec --lib`（独立脚本、后续授权）。007 阻断面保持 BLOCKED；全工作区/fmt 属 Implemented 前置。**除该 spike 检查外，本候选不声称任何产品本地绿。**

### 5.2 规范测试映射（canonical 表）

设计稿 §9.2 全部 37 个具名中，**A 拥有 12 个**（下表"设计名"列标 ◆）；**其余 25 个全部 B（§6 列出，不悬空）**。T-A05 只承接 PRD §8.2 的奇数确认，不实现设计 §4/§5；按 PRD §8.5，该名原属「区域交互」组（设计稿 :274/:295），此处是范围例外，不是提前实现 B。每 canonical 测试恰一个目标。

| Canonical ID | 精确测试名 | 目标 | 设计名/来源 | 核心 IDs | 断言边 |
|---|---|---|---|---|---|
| T-G01 | `unit_009_long_edge_caps_are_downscale_only_all_modes` | G | ◆ 设计 §9.2 | GEO-01/05、API-01 | 全档位/横竖/4:3/3:2/超宽/奇数矩阵锚；仅缩小不放大 |
| T-G02 | `unit_009_mixed_targets_compute_independent_source_and_output` | G | ◆ 设计 §9.2 | GEO-01、REQ-2 | 多路不同源 → 各自输出矩形；无一路几何套用他路 |
| T-G03 | `unit_009_small_source_reports_not_upscaled` | G | ◆ 设计 §9.2 | GEO-01 | B=L；源小于上限输出不变大；`未放大`≠逐像素不变 |
| T-G04 | `unit_009_short_axis_quantization_is_strictly_under_two_px` | G | ◆ 设计 §9.2 | GEO-01 | 不变式 `0<=outL*S-outS*L<2*L`；偶数长边锚；7×6→6×4 |
| T-G05 | `unit_009_extreme_or_unsupported_size_rejects_without_min2` | G | ◆ 设计 §9.2 | GEO-01、ERR-01 | 4000×2：Original 合法（4000×2）、≤3840 及以下拒绝（outS=0）；3×2/1×N/0×N 各档拒绝；**无 min-2 clamp**；**输出≤源为不变式断言（无生产拒绝分支）** |
| T-G06 | `unit_009a_converter_full_extent_padding_geometry` | G | R9 T-G02 承接 | GEO-02/03 | 全范围、checked stride、padding、无黑 compose、YUV 容差 |
| T-G07 | `unit_009a_controlled_allocation_failure_checked_copy` | G | R9 T-G03 承接 | GEO-03、OWN-06 | 分配失败显式错误、无部分输出、诚实第三方边界 |
| T-G08 | `unit_009a_region_odd_crop_bounds_and_dual_minimum` | G | R9 T-G04 承接 | GEO-04、ERR-02/03 | 65×65→64×64；3000×64 cap1280→1280×26 拒档保留选区；精确奇数全裁剪；负原点加宽符号校验 |
| T-G09 | `unit_009a_metadata_surface_failure_is_not_aspect_evidence` | G | R9 T-G06 承接 | NAT-01/02/08 | 元数据先于 Surface；空 vs 错误；零≠比例证据；坏 readback ≠ 丢失 |
| T-S01 | `unit_009_missing_or_stale_source_geometry_blocks_start` | S | ◆ 设计 §9.2 | START-02、NAT-01/03、PH-03 | 首帧顺序逐用例：区域守卫失败 → `E_TARGET_LOST` 且不登记观察；窗口/显示器在种子/readback 前登记观察；非正/缺失首帧按 PH-03 等待，typed readback/buffer 错误 → `E_CAPTURE_FAILED` + 当前路，不得空等；冻结构造被 GEO-01 拒绝 → `E_RESOLUTION_UNSUPPORTED`；种子分配/转换失败 → `E_CAPTURE_FAILED`（明细含路下标与尺寸）；typed 会话打开失败立即入槽，码与 `route_indexes` 均为当前路；B 种子从不产生媒体写，B 阶段终局零文件零探针产物。期限断言：`t == deadline` 不算成功；多路同刻到期集合升序，B 批与路期限按范围类别优先，PH-02 先到或同刻 → None；路期限更早、B 批更晚，首次仲裁时两者均到期且终局槽为空 → 选 B 批并按其到期时刻取集合，若路超时已入槽则不得改写；迟到 readback/B-ready 不改写集合，定时器未唤醒不影响到期判定 |
| T-S02 | `unit_009_start_measurement_mismatch_requires_reconfirmation` | S | ◆ 设计 §9.2 | START-02/05、ERR-05 | 窗口/显示器 vs 整帧、区域 vs rect（只核 DTO）；输出相同源不同也拒；失配且量化非法先返回 ERR-05；触发路的 `rows` 用造成失配的尺寸，不得缺席。两序固定：甲路已登记但 readback 未完成、乙路失配 → 甲有观察行；甲在封存后才首次登记 → 甲为缺席行。未携带 `expected_source` 的路跳过比较但仍登记观察并可导出行。登记后、readback 前的正尺寸变化 → START-04 返回 ERR-05；登记前到达的帧不产生失配事实。START-04 的后续正尺寸变化，两种变体都返回 ERR-05，`rows` 用新尺寸 |
| T-S03 | `unit_009_aspect_change_stops_only_affected_route_with_reason` | S | ◆ 设计 §9.2 | NAT-04/07、ERR-10/13 | 比例先于 Surface；仅停该路兄弟路继续；区域严格守卫先于比例与 below-output；终止事实后 OWN-07 门控（引用） |
| T-S04 | `unit_009a_same_aspect_below_frozen_output_stops_route_only` | S | R9 T-S04（P2） | NAT-05、ERR-11 | 不放大/不补边/不改文件尺寸；区域守卫先行；其他路继续 |
| T-S05 | `unit_009a_runtime_resize_recovery_episode` | S | R9 T-S05（P3 承接） | NAT-06、PH-07、OWN-07 | L1 注入逻辑时钟于真实状态；**幕次规则断言唯一点**（规则 = §0 P3）：同会话两幕次独立、每幕次 2 次、A-B-A、第三新候选失败；**期限单调：到期后 held readback 迟到可读不解除；发送器准入在释放 readback 前按同一单调截止拒绝** |
| T-S06 | `unit_009a_batch_commit_loss_and_retained_slot` | S | R9 T-S06 承接 | START-03/04/05、OWN-02/03 | 同一失效事实注入于提交前 → 批次终局并回滚，注入于提交后 → 仅停所属路；`stop_all` 取消、失效事实、PH-02 到期三者的先后定序各断言终局码，已选定终局不被后到的停止覆盖；过期 `D_READY` 拒绝提交；期限未到且至少一路未 D_READY（含无合格新帧）→ 不入槽、不返回成功；槽位冲突 → `E_INTERNAL` 且零插入；逻辑时钟已到而定时器未唤醒仍登记 ERR-19，不被后写的失效或取消覆盖；已发布槽保留；成功提交序写配方（routes 不含 `expected_source`，tier）；成功回执当刻断言路由资源及其在途获取责任均已移交、不再计入启动侧回收，准入已释放且只回执一次 |
| T-S07 | `unit_009a_route_fails_at_each_acquisition_step_and_cleanup` | S | R9 T-S07 承接 | OWN-01/02/04/05、PH-06 | 每获取步失败；B 阶段终局零记录/探针产物；D 站点按 START-07 逐一断言 `code` 与 `route_indexes`：应用音源身份校验、端点激活前 EndpointInvalid/其他校验错误、System 默认渲染端点解析（均在输出资源分配前失败且无记录资源，分别 = `E_TARGET_LOST`/`E_CAPTURE_FAILED`/`E_LOOPBACK_UNAVAILABLE`）、创建目录/写启动清单、启动期首写、sidecar 提前退出、非超时连接失败、音源激活三分、其他采集失败、CFR/写线程/route worker 创建失败；激活失败后后续音频管道与 capture 均停止。全停/全观察；已取得未释放、在途获取、迟到完成获取分别断言释放证明，返回截面与 `cleanup_pending` 一一对应；准入是否拒绝只按 START-01（释放前后两序）；join 实际退出。既有设计提案：失败批次各路各清自有物，不触及其他批次或外来资源，待 TDD 验证，不计入阶段 1 验收 |
| T-S08 | `unit_009a_encoder_probe_exact_tuple_and_no_switch` | S | R9 T-S08 承接 | START-06、PH-04、ERR-06..09 | EXACT 完整元组断言：输出尺寸、fps、生效码率、gop、encoder、container、NV12；同尺寸不同 fps/生效码率分别探测，container 批内常量且不由探测证明封装。显式选择失败不回退；Auto 首个通用初始化成功后不切换；缓存不跳过通用初始化或 EXACT；首个选定候选拒参 → `E_ENCODER_PARAMETERS_REFUSED` + 使用该元组的路，不换候选；四类结果互斥，不靠同一字符串落入两码；`RegionSizeUnsupported` 不再输出 ERR-06 的旧别名；必需 I/O 与非零退出并见 → ERR-09，单独非零退出才按通用初始化/EXACT 分流；Auto 前候选未证实清理或已出期限不得推进；PH-04 局部先到期、首次仲裁登记时 PH-02 也已到期 → ERR-19 + None，不得报局部探测超时；越过已被接纳的旧探针、C 总期限或已成功连接的原截止点不得误报超时；实际投递已撤销的超时通知仍不报错（当时没有其他仍生效的期限到期），只有仍生效 PH-04 被 START-05 选中才返回 ERR-08 且无下标 |
| T-S09 | `unit_009_start_output_a0_before_a1_and_clock_origin` | S | R9 同名 canonical（非设计 §9.2 名） | START-07、PH-05/08 | 视频管道连接完成即开供数门并记录 T0；B 种子与 `<T0` 帧不写媒体（`seedWrites=0`）。无合格新帧 → 不 D_READY、不提交，门开后超过 5s 仍不启动 a0 期限，PH-02 到期 → `E_START_TIMEOUT` + None；新帧到达后先写视频、再请求 a0；10.1s 新帧占槽 3 并用同一新帧补 [0,3)，音频 [0,4800) 为静音；a0 供数先于等 a1，迟到 a1 不重置 T0，两路各自 T0 独立；D_READY 条件含零音轨路。非超时连接失败 → `E_START_FAILED` + 当前路；PH-05 期限形成三案例：全局剩余 <5s、=5s → 局部与全局同刻，>5s → 局部在 5s 到期；是否胜出按 START-05，选中全局 → `E_START_TIMEOUT` + None，选中连接局部 → `E_START_FAILED` + 当前路；PH-05 局部先到期、首次仲裁登记时 PH-02 也已到期 → 全局 ERR-19 + None，不得报连接超时；已成功连接并撤销期限后越过原截止点不得误报超时 |
| T-S10 | `unit_009a_stop_all_against_pending_batch` | S | R9 ST-09 行测试承接（R9 ERR-17 仅"迁移检查"→ 具名化） | START-05、OWN-01/02/04、PH-06、ERR-17 | **`stop_all` 作用于在途 pending 批次**：取消登记成为终局 → Start 以 `E_START_CANCELLED` 失败，`requested` 不含未提交批次；取消只有写入空槽才使 Start 返回 `E_START_CANCELLED`；提交先完成 → Start 成功，已提交且仍可停止的槽进入同一次扫描，以入槽而非事件送达为准，Stop 首次能扫描到新槽时停止责任已随路移交，不回滚；重复 `stop_all` 不重复计入同一槽，无其他仍为 `recording` 的槽时返回空扫描；已提交未发布时不得晚发旧 `recording`；验收场景可控制在提交后、成功回执和状态事件均未送达时调用 Stop：批次不写终局，命中路计入 `requested` 并收到异步停止通知，Start 成功回执仍恰一次；该场景只固定测试事件顺序，不保证异步停止通知早于成功回执；另一场景：先发布 `recording` → Stop → 再发布 `stopping`；同一路成功收尾的成品发布计数为 `0 → 1 → 1`，重复 finalize 不再增加；`onPublish` 与 `onStopScan` 复制 `routeIds` 后再记录，并在回调后修改原数组断言历史日志不变；取消、失效、期限三序的终局码；回收窗口；迟到清理；ERR-16 保留码映射面不回归 |
| T-S11 | `unit_009a_region_watch_strict_guard_order_and_target_lost` | S | F33/F42 承接 | NAT-04、ERR-13 | 区域运行期守卫（显示设备键消失、原点或尺寸变化、父全帧基线不符、crop 越界）→ `E_TARGET_LOST` 仅停该路；枚举噪声不停路；守卫顺序：区域严格 > 通用比例 > below-output |
| T-S12 | `unit_009a_video_pipe_spec_consumes_frozen_geometry_verbatim` | S | R9 T-G07（S 拥有）承接 | GEO-02 | `video_pipe_spec_from_frozen` 消费精确冻结维度；消除 `canvas_w & !1` 二次取整（F9） |
| T-S13 | `unit_009a_direct_rust_region_audio_guard_same_core` | S | R9 T-S11 承接 | REQ-7、ERR-15 | 直接 Rust：区域 + 空音源被同一核心守卫拒绝（✥ route.rs:1976-1981 保持）；合法非空音源同核成功；无新增区域纯视频成功路径 |
| T-A01 | `unit_009a_size_plan_read_only_no_capture_no_file` | A | 新增 | API-02、§3.7 | `plan_video_sizes` 只读：不启动捕获、不建帧池、不生成文件；ordered rows 同序同长；四状态逐行 typed 原因；区域行来自精确已确认矩形；窗口/显示器行来自无会话测量；重复查询独立快照；状态判定顺序逐条命中（测量不可得/≤0 → 区域选区 <64 → 输出 <64 → 输出轴 <2 → ready）与 `tier` 不可解析的请求级拒绝 |
| T-A02 | `unit_009a_start_with_displayed_sources_match_and_mismatch` | A | 新增 | API-04、START-02、ERR-05 | Start 携带 `expected_source`（区域 = rect 尺寸）：全部相符 → 启动并以首帧冻结，回执 `{route_ids}` 不变；任一失配 → 零成品发布、`E_START_SIZE_MISMATCH` + 同形 `rows`，且 B 阶段终局零文件、零探针产物（START-05/OWN-02；这是 START-02 首帧失配，不是 START-04 后续失配）；未携带的路跳过比较但仍在第 1 步守卫后登记观察，再冻结；`canvas_w/canvas_h` 不再是 DTO 字段 |
| T-A03 | `unit_009a_tray_recipe_with_tier_no_comparison` | A | 新增 | §3.9、START-01、START-03 | 配方 = 最后成功 routes + tier；重放无比较直接首帧；托盘入口事务优先级逐条（在录 → `E_ALREADY_RECORDING`；在途 → `E_START_IN_PROGRESS`；清理占用 → `E_CLEANUP_PENDING`；无配方 → `E_NO_TARGET`），含无配方时与在途启动的竞争、桌面提交前后两序；登记后区域解析失败 → ERR-13 + 下标；失败零配方写入 |
| T-A04 | `unit_009a_region_zero_audio_guard_all_entrances` | A | 新增 | ERR-15、REQ-7 | 桌面/托盘/直接 Rust 区域空音源全拒（✥ commands.rs:1466-1475 + route.rs:1976-1981 + app.js:881-886 不弱化）；纯视频仅既有窗口/无头路线 |
| T-A05 | `unit_009_record_overlay_preserves_exact_odd_physical_rect` | A | ◆ 设计 §9.2 | GEO-04、API-05、REQ-6 | 确认载荷 = 精确奇数物理矩形（149 不被改写；F12 取偶语义退役）；输出另算；选区轴 <64 → 既有码 `E_INVALID_REGION`（ERR-02） |
| T-A06 | `unit_009a_second_start_while_busy_rejected` | A | 新增 | START-01、OWN-04、ERR-14/16/17/18 | 批次在途时第二次视频 Start → `E_START_IN_PROGRESS`、零副作用，第一批次不受影响；清理未证实释放期间、且已通过更高优先级校验的新视频 Start → `E_CLEANUP_PENDING`（活动路托盘仍先 `E_ALREADY_RECORDING`；覆盖层 Open 半边属 B），清理释放前后两序；批次在途时 `stop_all` → Start 以 `E_START_CANCELLED` 失败；请求校验既有码（如 `E_INVALID_CONFIG`）经 `StartFailure.code` 原样返回 |
| T-J01 | `unit_009a_ui_tier_control_and_plan_only_rows` | J | 新增 | API-01/02、§3.8 | 档位控件精确文案五选项与顺序；逐路行只来自计划或计划键匹配的 `StartFailure.rows`（UI 不自行计算）；`未放大` 标记；短摘要只报共享档位，展开摘要复用同一计划行 |
| T-J02 | `unit_009a_ui_six_size_states_and_start_gate` | J | 新增 | §3.8 | 六状态逐行：文案 + 开始行为（测量中/就绪/无法取得/已过期/档位不可用/启动测量不一致）；全部就绪合法才可开始；不可得经刷新重试；ERR-07 `route_indexes` 行显示档位不可用，刷新后按新计划行重置 |
| T-J03 | `unit_009a_ui_start_click_requery_compare_and_mismatch_rebuild` | J | 新增 | §3.8、API-04、ERR-05/07/17、PRD §8.3.3-4 | 只有实际启动点击进入忙碌（首次展开告知的点击不忙碌）；tier 变化使旧告知与旧计划行不可启动并要求新显示查询实例；目标变化发生在 invoke 前 → 丢弃重查、不启动、复位确认；发生在 invoke 后 → 失败行不贴到不同计划键，成功不清除后来选择；重查不同 → 替换显示行、`画面尺寸已变化，请重新确认`、复位确认、按新行求值；校验重查失败 → 身份仍匹配才标无法取得且不调用 Start，结构化 StartFailure 只按 code 分流；同键同选择两次刷新倒序返回只接纳较新结果，普通计划响应还须先匹配发出时的计划键与有序选择实例；同键移除重选后，旧选择的迟到刷新不得覆盖新行；固定时序：新查询仍在途时先投递旧刷新，且旧刷新的序号高于此前最后接纳序号，断言旧响应不贴行、不推进显示查询实例，再断言新查询正常接纳。刷新先发、不同结果的点击重查后发，两种返回顺序分别断言保留哪批行且零 Start 调用；重查只有身份匹配且结果不同、实际替换显示行才按原发出序号晋升；抛出的 ERR-17 仍静默、行不变；ERR-05 → 仅 `(计划键, 有序选择实例, 显示查询实例)` 与快照一致的 `rows` 替换显示行并显示"启动测量不一致"；ERR-07 → 受影响行档位不可用；`E_START_CANCELLED` → 静默、仅退出忙碌并复位；无竞争时恰好 invoke 一次，同键移除重选使旧快照失效且零 invoke；同键重选、同键新显示查询、ERR-07 换目标均不把旧回执贴到新选择；被取代的响应丢弃并退出忙碌；无轮询/后台刷新 |
| T-J04 | `unit_009a_ui_p1_oracle_3000x64_cap1280` | J | 新增（GEO-04/ERR-03 的 UI oracle） | §0 P1 | 3000×64 选区在 Cap1280 档显示 1280×26 不满足双轴下限：**保留已确认选区与所选档位、显示拒绝文案、不自动改档、不自动重试（含同档重试）**；65×65 → 64×64 正例 |
| T-J05 | `unit_009a_ui_aspect_change_card_texts` | J | 新增 | §3.8（设计 §3） | 比例变化卡片三态文案逐字取自设计 §3（收尾中/完成/失败）；不弹全局阻塞窗；保留既有成品路径；仅有实际恢复信息时显示恢复入口；仅该路卡片 |
| T-J06 | `unit_009a_ui_screenshot_mode_unchanged_regression` | J | 新增 | REQ-7（AC-9 回归半） | Node VM 驱动生产 overlay 并记录 IPC：150% DPI、负物理原点、99×99 client → 149×149 物理矩形原样送截图，不经录制确认，也不经 `snapPhysicalRect`。Esc 只发关闭、不发保存；Node 只证明无保存 IPC。录制确认的单屏/跨屏拒绝保持；截图跨屏拼合保持。既有排序断言保留。Node 只证明 IPC 与坐标，不证明真实 PNG/像素；后者由 `tools/e2e/region-e2e.ps1` 的 a2–a4/b1 在独立 GUI 授权下证明，不经过 d4/d14 或 record 148/149 录制断言（✥ `:254-322`） |
| T-L2-01 | `it_009_source_aspect_output_pixels_window_monitor_region` | L2 | ◆ 设计 §9.2 | GEO-01/03、§3.4.3、NAT-04 | 三真实入口；独立 YUV/硬字节 oracle；四边/角全范围、覆盖层哨兵、内部黑、非零偏移、奇数、负 DPI；首/中/末 + 整文件解码；SAR 1:1/DAR=冻结 W:H 或 BLOCKED；无 setsar/滤镜；默认 `#[ignore]` |
| T-L2-02 | `it_009_aspect_change_finalizes_valid_content_without_frame_padding` | L2 | ◆ 设计 §9.2 | NAT-04/07 | 比例变化、有效内容保留、无补帧、其他路继续；默认 `#[ignore]` |
| T-L2-03 | `it_009_region_selected_bounds_and_no_extra_canvas_regression` | L2 | ◆ 设计 §9.2 | GEO-03/04 | 精确选区范围、奇数/负原点、无额外画布、整文件解码；默认 `#[ignore]` |
| T-L2-04 | `it_009a_same_aspect_resize_retains_frozen_output` | L2 | R9 T-L2-02 承接 | NAT-05/06、GEO-02 | 同比例 resize/最小化续录、冻结输出不变；默认 `#[ignore]` |
| T-L2-05 | `it_009a_same_aspect_below_frozen_output_stops_route_only` | L2 | R9 T-L2-05 承接（P2 运行期） | NAT-05 | 仅停该路、有效收尾、文件尺寸不变；默认 `#[ignore]` |
| T-L2-06 | `it_009a_runtime_recovery_episode_route_only_latency` | L2 | R9 T-L2-06 承接（P3 观测） | NAT-06、PH-07 | 仅观测延迟/结果/次数；仅该路、无兄弟影响；迟到可读完成仅作观测；默认 `#[ignore]` |

**计数**：40 canonical（G 9、S 13、A 6、J 6、L2 6）；设计名 A 拥有 12（T-G01..05、T-S01、T-S02、T-S03、T-A05、T-L2-01..03），B 拥有 25（§6）。**REQ → canonical 索引**：REQ-1 → T-G06、T-L2-01、T-L2-03；REQ-2 → T-G01、T-G03、T-G02、T-S12；REQ-3 → T-S01、T-S02、T-S06、T-S07、T-A01、T-A02、T-G09、T-J01..03；REQ-4 → T-G04、T-G05、T-G07、T-G08、T-S08、T-S12；REQ-5 → T-S03、T-S04、T-S05、T-S11、T-S12、T-G09、T-J05、T-L2-02/04/05/06；REQ-6 → T-G08、T-A05、T-J04、T-S01、T-S11、T-L2-01/03；REQ-7 → T-A03、T-A04、T-A06、T-S09、T-S10、T-S13、T-J06、T-L2-01。

### 5.3 像素与媒体证据标准（L2，另行授权后执行）

- 全部源范围像素证据（不只内 1/8 抽样）；区域 E2E：真实入口 + 非零偏移 + 奇数矩形 + 四边/角守卫 + 选区内黑色补丁保留 + 选区外断言 + 覆盖层哨兵不残留 + 负原点 + 混合 DPI。
- YUV 独立断言：实际 Y/UV 数值 + 独立容差 + 图案/角落/内部黑色/stride 夹具 + 连续几何序列。
- **SAR/DAR 证据**：不设 setsar、不引入任何滤镜（F20 argv 禁用断言保留）；以实际 MKV/MP4 成品证据要求有效 SAR 1:1 / DAR = 冻结 W:H；缺 SAR 不是自动通过；无法证明 → 如实 BLOCKED + 最小新增元数据提案（不自动加滤镜/setsar）。
- 比例变化收尾：有效内容保留、无补帧拉伸、其他路不受影响、stop_notice 保留（含收尾失败分支）。
- `soak`（纯视频）与 `soak_dual`（App 音源）音频形态各自保留，不混写（F35）；不产生"soak 也有音频"的虚假声明。

## 6. Out of scope

- **里程碑 B 全部内容**：AC-7（框选中取消按钮）、AC-8（清除与重选）、AC-9 请求代次半（取消/清除/重选/确认按代次处理；迟到事件不恢复/不覆盖/不重复交付）、政策 P4（物理显示器/区域绑定、HMONITOR 证明、序数退役、F32 typed 枚举）、OverlayRef/租约/宿主解析、桌面会话/请求序号/草稿权威/epoch、托盘修订耦合、NoticeBinding/LossFact sink、轮询/后台刷新/跨请求计划缓存。
- **设计稿 §9.2 中 B 拥有的 25 个具名测试**（B 的 SDD 承接，A 不悬空丢弃）：`unit_009_region_cancel_works_idle_dragging_and_confirm_pending`、`unit_009_region_cancel_button_does_not_drag_or_confirm`、`unit_009_region_cancel_failure_is_visible_and_retryable`、`unit_009_reselect_cancel_or_open_failure_preserves_region_and_settings`、`unit_009_reselect_blocks_video_start_until_result_and_close`、`unit_009_start_and_overlay_open_are_mutually_exclusive`、`unit_009_region_completion_never_restores_a_stale_target`、`unit_009_backend_release_does_not_wait_for_ui_ack_or_render`、`unit_009_direct_ipc_and_reload_follow_same_no_ack_outcome_path`、`unit_009_ui_unlock_requires_canonical_outcome_and_same_instance_destroyed`、`unit_009_stale_instance_destroyed_does_not_unlock_current_request`、`unit_009_region_close_retry_reuses_exact_instance_without_redelivery`、`unit_009_hidden_overlay_close_retries_from_main_without_redelivery`、`unit_009_missing_region_outcome_recovers_from_authoritative_state`、`unit_009_unknown_region_context_never_falls_back_to_screenshot`、`unit_009_unknown_context_uses_trusted_main_ref_without_unscoped_cancel`、`unit_009_late_open_is_rejected_during_and_after_successful_start`、`unit_009_start_consumes_plan_before_single_epoch_increment`、`unit_009_cleanup_pending_blocks_conflicting_video_start_and_open`、`unit_009_screenshot_overlay_uses_generation_and_save_permit_order`、`unit_009_tray_region_mismatch_rejects_entire_batch`、`unit_009_clear_region_before_start_preserves_other_targets_and_settings`、`unit_009_clear_region_invalidates_existing_start_plans`、`unit_009_stale_region_events_do_not_restore_or_replace_target`、`unit_009_screenshot_overlay_cancel_semantics_regression`。
- 浏览器 viewport 识别/工具栏剔除（008-B 保持暂停）；client rect/UIA 替代测量；专门的最小化判定分支（以测量结果为准）；自动回退任何测量路径。
- 动态修改同一录制文件的编码分辨率；自动另开新文件/重开录；移除源内容自身黑色；绕过受保护媒体；播放器外部留边。
- 音频/FPS/光标/隔离/分段/收尾/恢复/合并语义变更；清单 schema 扩展。
- 007 解冻；008-B 探针活动；修改旧冻结测试断言来取绿。
- 60fps/吞吐性能承诺；无依据的"驱动硬上限"声明。
- 区域黑边历史成品根因结论（独立调查）。
- 本轮不创建任何产品实现/测试文件；PRD/design/源码/Cargo/007/008 零改动；无产品构建/录制/浏览器执行；R12 仅复跑 spike `check.mjs` 作为文档证据。

## 7. 决策记录

| # | 建议 | 依据 |
|---|---|---|
| R1 | **无状态尺寸计划**（§3.3）+ Start 携带显示源 + 首帧唯一权威（§3.4 START-02）满足 AC-3；不引入票据/会话/prepare/epoch（PRD §8.3 用户已确认的做法） | PRD §8.3；F11/F27/F28 观察 |
| R2 | 几何唯一权威 `FrozenVideoGeometry`；转换器与 `VideoPipeSpec` 无二次取整（消除 F9） | F9 ✥；REQ-5 |
| R3 | 全图单路径转换器；letterbox compose 退役 | REQ-1；迁移提案 §5 |
| R4 | 暂定测量走锁定 windows-capture 公开 interop + `Size()` 无会话路径（§3.7）；feature 缺口如实标注为 OPEN-6 条件性，不自动加 | §3.7 ✥ 观察；诚实边界 |
| R5 | 量化以**实际偶数长边**为投影锚（GEO-01）；"输出≤源"仅作不变式断言，无生产拒绝分支 | PRD AC-4 已批准容差；无防御分支纪律 |
| R6 | 原生泵 NAT-01..08 保留为 A 契约（F4 动机 ✥ 复核仍成立）；恢复幕次唯一权威 = §0 P3；发送器门控唯一权威 = OWN-07；PH-05 唯一权威（三案例具名于 T-S09） | F4；R9 多轮评审稳定条款 |
| R7 | 区域确认载荷与录制路径退役偶数吸附（精确奇数矩形），P1 双下限为权威最小值；`MIN_CLIENT_PX` 仅为手势阈值 | P1；F12/F19 ✥ |
| R8 | 托盘配方 = 最后成功 routes + tier，无修订/草稿耦合 | PRD §8.3 中央简化 |
| R9 | **Version 2 修订摘要**（预检修复轮）：定义 API-04/05；后端启动准入为 A 新增；新增 `E_START_IN_PROGRESS`/`E_START_CANCELLED`/`E_START_TIMEOUT`；计划行状态判定顺序；ERR-02 沿用既有码；PH-05 取代 001 的连接等待下限。该版本经正式评审 #1 判为 NEEDS REVISION | 一次独立只读预检与父会话通读；F37-F41 ✥ 观察 |
| R10 | **Version 3 结构重写**：启动事务全部规则收敛到 §3.4 单一定义区（首帧顺序、提交前守卫、终局仲裁、托盘准入事务、阶段 C/D、清理与准入释放）；原阶段流图与运行期流程图改为索引；UI 以计划键绑定显示行与回执；补 A 截图回归 T-J06 与既有码 `E_INVALID_CONFIG`/`E_INTERNAL`/`E_LOOPBACK_UNAVAILABLE` 入 ERR-16；PH-05 同时取代 001:190 与 :334 | 正式评审 #1 的发现；过程监测的 STOP 结论与结构收敛建议 |
| R11 | **Version 4 预检修复**：终局改为单一截面算法（期限先于后写事实；取消只有写入空槽才是 ERR-17）；首帧到提交的观察与新尺寸同锁封存；准入分层与托盘登记后解析；界面计划实例与回执归属；C 四类互斥与 T0 前后时钟；截图不取偶。未再开一轮预检 | 独立预检的发现；route.rs:90-95、region.js:126-129、commands.rs:620-626 ✥ |
| R12 | **2026-11-26 启动契约文档收口**：仅 ADMITTED/B/C/D 可进入 ABORTED；START-03 只规定可观察结果：Stop 首次能扫描到新槽时停止责任已随路移交，唯一成功回执发出时移交完成且准入已释放，不固定锁内步骤顺序；START-05 明确 Committed 后不再接受批次取消/期限终局、`requested` 以入槽为准、选中槽同截面置 `stopping`；T-S06/T-S10 补移交、停止竞态、`recording → stopping`、`0 → 1 → 1` 与接收器复制断言 | 已验证：v8 仅覆盖已就绪夹具成功提交时的回执、准入与资源归属，v9 仅覆盖提交后 publish/stopAll/finalize（check-ledger-v8/v9、expected-v8/commit.json、expected-v9/stop-publish.json）；未达 D_READY 拒绝提交、提交后批次取消或期限到期仍是 SDD/TDD 断言，不列为这十条轨迹的验证结果；START-03 不固定锁内步骤顺序；spike 仅验证回执时状态，不验证真实锁内调度；接收器复制仅为检查器静态观察，回调后修改原数组的抗篡改性由 T-S10 待验证；待 TDD 验证且不计入阶段 1 验收：T-S10 的“成功回执和状态事件均未送达时 Stop”窗口，以及 T-S07 的多路各自回收（既有设计提案，非本次授权收口项）；`check.mjs` 连续两次 10 PASS，报告 SHA-256 `D31A95B4C22EDD0A153F17C692908B2EBA705800EA85F5B5313FC94BAE748FD0`；基线口径：原基线 59/61，用户于 2026-11-26 批准两份文档例外后，更新基线 61/61（例外记录见 `docs/evidence/009a/baseline-exception-approval-2026-11-26.md`）；独立语义复核 APPROVED 记录见 `docs/evidence/009a/stage1-semantic-review-2026-11-26.md` |
| R13 | **2026-11-26 正式评审修订**：D 阶段以供数门开放为 T0，B 种子不进入媒体，无合格新帧不得 D_READY；首帧在区域守卫后、比较/冻结/readback 前登记观察；到期含等号并按 PH-02 全局 > B 批 > 路/其他局部的范围类别优先，PH-03 按被选期限的到期时刻取集合，路下标升序；START-06 落地 EXACT 与选定边界，START-07 落地逐站点错误码/下标；UI 统一计划键/查询实例/选择实例并将 tier 纳入告知签名；OWN-04 释放证明覆盖已取得与在途资源，002 REQ-17 仅未提交视频批次回滚等待由 PH-06 替代；截图 PNG/像素由独立 GUI 授权证明；复审继续明确首个合格新帧先于 a0、事件时取仲裁登记时刻、D/C 失败站点与优先级、UI 显示查询实例与 ERR-17 静默、002 两分支及 CDP 独立入口 | 正式整体评审的 3 个 P0、5 个 P1 与证据追溯项；用户已批准 T0 = 供数门开放、到期仲裁 = 范围类别优先；收敛稿 `009a-startup-contract-convergence-2026-11-24.md:85` 的旧“最早到期优先”由本行取代，收敛稿原字节保持不变。阶段 1 复核记录对应历史 SDD 98121 B / `4D804691…`，当前 R13 是后续修订工件，不把历史 APPROVED 当作当前字节的复核证明；用户已批准 R13 超过 97,690 B 的尺寸豁免，当前字节以更新后的 manifest 为准 |
