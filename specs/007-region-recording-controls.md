# 007 - 区域录制：画质、范围边框与独立光标控制

Status: Implemented
Version: 5 (B3 桌面接线 + 010 六档全目标画质扩展)
Created: 2026-10-29
Updated: 2026-12-16
PRD: docs/prd/007-region-recording-controls.md
Tutorial: docs/guide/index.html#t-region
Plan: docs/plans/007-b3-desktop-wiring-plan.md
Sync: B3 桌面接线已落地（`bfefa01`）；画质档位已在 `specs/010-ux-quality-and-interactive-guide.md` 扩展为 6 档（6/12/20/35/50/80 Mbps）并开放至全部视频目标，区域路 `region_options.quality` 契约保持兼容。
Evidence: docs/reviews/007-backend-recon-2026-10-29.md
Approved: 用户在 question 中选择“批准完整方案”；覆盖画质参数/默认值、共用光标开关、边框环境前提/失败策略与系统异常时采样限制。@plan-reviewer 同一会话复审 APPROVED，见 docs/reviews/007-sdd-review-2026-11-09.md。
Change approval: 2026-11-11 用户在 question 中选择“批准方案 A（推荐）”，批准 SD-007-B3-1 Rev2 完整差异、15 条 AC 与边界；见 `docs/reviews/007-b3-spec-change-proposal-2026-11-11.md`。正式复审及后续门结果见下段与审查记录；提案技术批准本身不替代此门。
Supplement approval: 2026-11-11 用户在 question 中选择“批准保守策略（推荐）”，批准 SD-007-B3-2 / B3-2A 完整差异、P2-AC1..5 / B3-AC16 及边界，包括实际调用纯音频 API 后任意 Err/无 handle 的保守未知与早期干净失败误阻断。见 `docs/reviews/007-b3-audio-nohandle-proposal-2026-11-11.md`；此人类答复本身不直接开放测试或实现。
Recovery approval: 2026-11-12 用户明确选择“批准完整恢复提案（推荐）”，批准 SD-007-B3-3 DOC revision 3 的 §5.2 VREQ-1..9、权威表、SD3-AC-01..18、TDD 顺序与边界；完整提案见 `docs/reviews/007-b3-prd-sdd-tdd-recovery-proposal-2026-11-12.md`。本批准不直接开放测试、Green、生产实现或真实运行。
Review status: v4 正式复审/计划复核与 watchdog 下一检查点待完成；旧 Native 1/1 STOP 不重置，当前无测试授权，旧 v3 GO/Red 不适用于新循环。

## 1. 背景与目标

补充 `002-recording-modes.md` REQ-21..24 的区域体验，不重定义其物理裁剪、音轨、单屏约束和恢复语义。已有 `video.cursor` 直通 WGC，但缺少区域指针像素对照；编码固定 12M；框选层确认后销毁，不是录制期边框。

历史记录（v3）：原始稿已获方案审核及用户批准，本稿的 v2/v3 实质变更已获用户明确批准；更新后的正式规格/实施计划复审 APPROVED、Council 限定多数 APPROVED、watchdog GO 仅开放 B3 Red，Green 仍须 Red 落盘/审阅/冻结检查点。记录见 `docs/reviews/007-b3-formal-review-2026-11-11.md`。该 GO 仅为历史，不授权 SD-007-B3-3 新循环。v4 状态：用户已批准完整恢复提案；PRD/SDD v4 同步后仍须同一正式复审/计划复核与 watchdog 检查；旧 Native 1/1 STOP 保持，当前无测试授权。Approved 不代表生产实现或运行验收已完成；后续变更须重跑受影响 gate。

## 2. 需求（REQ）

- **REQ-1 区域画质**：提供 standard（标准，6 Mbps）、hd（高清，12 Mbps）、high（高质量，20 Mbps）。默认 hd，维持现有区域 12M；本次只调整 `-b:v`，不引入特定编码器 CRF/CQ。不把档位描述为分辨率或无损保证。窗口/显示器保持既有 12M。
- **REQ-2 尺寸与冻结**：区域仍按最终向下取偶、至少 64×64、同一显示器内的物理 crop 尺寸编码，不缩放/补边。30/60 fps 与画质独立；每路启动冻结画质、fps、cursor 和边框选项，之后的 UI 配置只影响新路由。
- **REQ-3 光标独立**：复用唯一 `cfg-cursor` 与 `video.cursor`，不添加第二个区域开关。旧 DTO 缺省 cursor=true，显式 false 不被默认覆盖。开/关只影响录制帧中指针，不隐藏桌面指针，不改变鼠标操作；选区外内容仍由正常 crop 排除。
- **REQ-4 范围提示**：区域可选录制期细边框，默认关闭。采用 designer 方案：现有强调色、1–2 物理像素、无填充/文字/动画；几何锚定实际取偶 crop 的桌面物理矩形。无激活、无任务栏按钮、不接受键盘焦点、全窗口鼠标穿透，不复用可交互框选 WebView。
- **REQ-5 捕获排除**：提示窗口必须被本应用所有同时录制的 WGC 路排除，包含重叠区域及整屏路；不得在成品出现色框、黑框、透明占位空洞或底层内容缺失。仅把框画在本选区外不算排除。能力不满足时不展示提示窗口。
- **REQ-6 事务与生命周期**：边框按应用 route id 与唯一 token 独立归属。启动失败/批量回滚、单路/全部停止、停捕获/目标丢失、运行失败、正常终态、应用退出均触发对应边框失效与清理；正常清理成功时，撤框确认必须先于停捕获/remux。停捕获 hook 的清理确认失败或超时后，允许既有停捕获/收尾继续；保留清理未知、独立诊断和可能污染警告，阻止新录制，不假称已撤框或干净回滚。不增加无限等待、hook panic 或新的管线接口作为失败处理。旧路清理不能影响新路。UI 重载不创建重复边框。勾选边框但准备/显示失败则本批启动失败并进入回滚；未确认线程/窗口/事务产物清理完成时不得报告回滚成功。桌面事务 abort 未确认、纯音频启动 API Err/无 handle 以及纯音频启动后未提交的处置按 §3.3，不能由 native 已清理代替事务清理证明。
- **REQ-7 权威状态与错误**：快照/事件携带实际启动配置与边框状态，不以当前开关冒充在录状态。启用边框失败提示“无法安全显示范围边框，本次录制未开始；请关闭该选项后重试”。发现边框配置健康失效时使 token 失效并尝试撤框，仅请求所属路停止并保留分段/正常收尾机会；撤下未确认时明确保留清理未知，其他可能受影响视频路只发非终态警告。停止首因和独立边框诊断跨本进程终态/UI 重载保留，不承诺跨重启恢复保存；不宣称故障前成品一定无污染。
- **REQ-8 兼容与范围**：新选项只作用于区域；缺省旧请求等效 hd/边框关闭。非区域请求不得改变原画质或启动边框。光标继续是本次各视频目标共用配置。保持 v1 manifest 不变，恢复不重新编码/重建边框。不新增包或 Cargo 功能项，若确认现有能力不足则先请求用户批准变更。
- **REQ-9 UI 与文档**：只有存在区域目标时显示区域画质与边框控件；沿用现有 field/check-row/hint 视觉样式及唯一光标开关。短/详细启动摘要、确认签名、实发 DTO 一致；混合目标明确区域物理尺寸与窗口/显示器画布的不同作用域。会话内保存画质/边框，不改 Settings 持久化格式；cursor 沿用设置默认值。同步 UI 规格、API 契约与使用说明。

AC 追溯：AC-1 → REQ-1/2/9；AC-2 → REQ-4/6/7/9；AC-3 → REQ-5/6/7；AC-4 → REQ-3/9；AC-5 → REQ-2/6/8；AC-6 → REQ-6/7/8。

## 3. 架构 / 接口 / 数据模型

### 3.1 编码与输入契约

提案：保留 typed `Vec<RouteConfigIn>`，增加 `region_options: Option<RegionOptionsIn>`；内层 `quality` 为默认 Hd 的非 Option 枚举，`show_border` 为默认 false 的非 Option bool。外层缺失或 null 均等效无选项，空对象等效 hd/false；内层字段缺失取默认，显式 false 不覆盖；内层 null、未知枚举、错误类型由 Tauri 参数反序列化拒绝，不承诺 `E_INVALID_CONFIG`。窗口/显示器携带非 null 对象在 planner 返回 `E_INVALID_CONFIG`。不为统一错误码改用 raw JSON，不静默回落到其他画质。

核心层引入无 serde 依赖的 `VideoQuality` 枚举（Standard/Hd/High，Default=Hd），`VideoCfg` 增加 `quality`。命令层区域从 region_options 映射，非区域钉 Hd；核心层非区域同样维持 12M，不能让绕过 Tauri 的调用改变本次范围。边框配置只由桌面层持有，不进入捕获像素处理或编码/恢复清单。

`VideoPipeSpec` 增加质量字段，`build_encode_args` 由枚举生成唯一的 `-b:v` 值。统一全部结构体字面量与函数调用方，保持旧默认 snapshot 的其他参数不变。区域实际尺寸/指定编码器启动探测接收真实 width/height、quality、30/60 fps，复用同一视频编码选项构建函数，不继续固定合成源 30fps/忽略质量；基础 Auto 能力缓存不得谎称各档位已验证。真实启动拒绝所选组合时明确报错，不静默降低码率、改编码器选择策略或尺寸。

### 3.2 提示窗口与可观察健康检查

仅新增生产模块 `src-tauri/src/region_border.rs`，不加载网页、不搬入 capture/pipeline。每个选区一个当前进程顶层 `WS_POPUP` HWND，扩展样式固定 `WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST`。用 `UpdateLayeredWindow` 绘制预乘 alpha 空心图：透明内部、位于实际物理矩形内部的 1–2 px 细框。分层窗口与 TRANSPARENT 一起承担全窗口鼠标穿透，不以 HTTRANSPARENT 单独代替。独立消息线程拥有全部 HWND/GDI 资源；不得给 HWND 包装添加 unsafe Send/Sync。

可靠查询 Windows build（动态 RtlGetVersion，要求 ≥19041）→ 确认 `DwmIsCompositionEnabled` → 隐藏创建并配置样式/物理几何 → `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)` → `GetWindowDisplayAffinity` 成功且精确为 `0x11` → 准备完成。显示前再次检查，使用 `ShowWindow(SW_SHOWNOACTIVATE)` / `SetWindowPos(SWP_NOACTIVATE)`；禁止焦点/前台 API。系统版本未知、DWM 查询失败/关闭、affinity 设置或回读不符均拒绝边框，不允许旧版本黑块回退。原生线程显式使用 per-monitor-aware DPI 上下文；几何来自核心最终取偶矩形，不作第二次逻辑缩放，覆盖负原点/屏幕边缘。提示模块不设置/隐藏/移动真实指针。

官方契约已由方案审核者与架构咨询核对：SetWindowDisplayAffinity 限当前进程顶层 HWND、DWM，EXCLUDEFROMCAPTURE 从 Windows 10 2004 起有效；GetWindowDisplayAffinity 的分层窗口/DWM 条件；layered + TRANSPARENT 的穿透语义。资料链接与归属见 `docs/reviews/007-sdd-review-2026-11-09.md`。这只关闭文档契约疑问，**不证明本模块已编译或真实 WGC 无框/无空洞**。现有 windows 0.62 feature unification 已包含所需候选能力，不据此申请新依赖；实际编译若发现缺口先咨询用户。

不假设存在“排除失效回调”。显示中由同一拥有线程以单调时钟安排名义 250ms 健康周期，结合有界消息感知等待，检查 HWND、所需样式、物理矩形、DWM 和精确 affinity，不要求第二个 Win32 timer/线程；`WM_DWMCOMPOSITIONCHANGED`、`WM_DISPLAYCHANGE`、`WM_DPICHANGED`、非预期样式/位置变化即时复查，非预期销毁判故障。显示前、已有边框时接受新录制前也复查；新录制准入触发鲜新检查，不等待周期到期。检查失败不自动修复继续：拥有线程先使 token 失效并尝试撤框，再通过故障通道交桌面命令层处理；撤下未确认时保留清理未知。调度/原生调用可延迟采样，不保证硬实时上限，也不能证明两个检查点之间零污染帧。

故障仅停止边框所属路。为避免新的几何重叠框架，对边框可见期与“开始请求至观察终态”区间相交的其他视频路保守记录 sticky `capture_warning`，包含早已开始、之后开始、尚在启动/之后注册、已经终态但区间相交的路；不停止其他路。诊断要求检查这些成品，不宣称原像素已经恢复。未确认故障边框已销毁时拒绝新的录制启动，边框关闭选项不绕过这个未清理现场。

### 3.3 启动、归属与回滚

保留桌面归属，仅增加三个生产管线接口，不增加通用事件框架：

```rust
pub fn abort_started_routes(handles: Vec<RouteHandle>) -> Result<(), RouteError>;
pub fn on_capture_stopping(&self, hook: Box<dyn FnOnce() + Send + 'static>) -> bool;
pub fn request_stop_with_notice(&self, notice: StopNotice);
```

后两者为 `RouteHandle` 方法。`abort_started_routes` 位于 sr-pipeline 内部，保留 private 的取消/worker join 细节；既有批量启动失败和桌面显示失败都复用它。先取消**全部** handle 收尾，再请求**全部**停止，最后逐一等待/join、清理本事务产物。只有成功 Finalized 证明已提交本事务成品时才可删除 final_path，不能删除仅预留路径；段/清单仅清理事务归属内容。清理错误用现有 RouteError 报告，不吞掉；保留原始失败并附清理失败信息。超时不能当清理成功，未终止线程/窗口仍需跟踪，不得遗留后返回干净的回滚结论；不调用测试专用取消接口。

启动顺序（含托盘重放）：验证整批 → 分配命令层 ids/不可复用 tokens → 准备隐藏边框 → 启动管线 → 挂停捕获 hook → 确认每个边框显示 → 一次提交整批到 CommandsState → 发布成功快照/事件 → 记住配置并返回 ids。替代当前逐个 launch_group 的部分注册。一个局部 `StartBatch` 门仅有 Pending/Committed/Aborting，保存尚无 RouteSlot 时的显示确认及失效标记；提交与失效使用同一门仲裁。提交前任一路故障/停捕获使整批回滚；提交后按运行故障处理。所有请求/handle/元数据同序绑定，禁止未通过全部显示确认就记住配置或发成功事件。等待原生确认和 worker 结束时不持 batch/routes/snapshot 锁。

`on_capture_stopping` 是单一 one-shot hook：在小生命周期锁内注册；若停捕获已开始，在锁外立即调用并返回 false，启动不得显示该边框。重复注册保留既有 hook、拒绝且不执行新 hook，返回 false；任意 false 均中止本批并显式清理，不能假定新 hook 已执行。正常停止、sidecar 退出在停捕获/收尾前调用，worker 结束有幂等兜底。hook 在管线/命令状态锁外执行，仅取消/清理 lease 并进行有界清理确认，不重入 CommandsState。确认成功时先撤框再停捕获/remux，不靠只等待最终结果的现有 spawn_monitor；确认失败/超时则保留 cleanup-unknown、边框诊断和可能污染警告，允许既有停捕获及收尾继续，不伪称已销毁/干净回滚，并阻止新启动。边框异常派发在原生拥有线程之外调用 `request_stop_with_notice`，避免自身等待自身。

`RouteSlot` 和 hook 共享线程安全 lease（token/取消状态/发送端），不是跨线程 HWND。协议限 Prepare→Prepared、Show→Shown、Dispose→Destroyed、Shutdown→AllDestroyed。Dispose 先原子失效 token，再唤醒原生线程扫描取消集，不依赖向已满队列再塞 Dispose；消息线程在 show 前检查取消/截止时间，不复用销毁 token。Drop 仅兜底安排清理，显式路径需要拥有线程确认。prepare/show 确认限 2s；过期取消并启动回滚，迟到确认不复活窗口。disposal/join 超时只表示清理待定；队列满、线程终止、通道断开同样失效并报错，不能伪报 Destroyed。线程活着但无确认时保留未清理状态与潜在污染警告。

同步 stop/tray 入口仅快速失效/通知 lease 并 request_stop，保持“已请求停止”立即返回；worker hook 在进入收尾前进行默认 2s 的显式清理确认，不持状态锁等待，失败按上述 cleanup-unknown 分支继续既有停捕获/收尾。正常退出将 Builder `.run(...)` 改为 build/run 回调，`RunEvent::ExitRequested` 执行幂等 Shutdown，`Exit` 作兜底；先清理边框再按原有进程退出策略结束，不顺带新增“全部录制必收尾”语义。退出清理超时只以进程终止作最终兜底，不宣称优雅清理成功。

停止原因只以现有 Shared.stop_notice 的 first-write-wins 为权威：带原因 stop、端点失效、目标丢失统一走同一个仲裁。在空 notice 接纳新原因前，于 notice 仲裁锁内检查 region_loss；已 latch 的目标丢失优先提升为 E_TARGET_LOST（Shared 保存显示器标签），否则接纳本次原因。普通 stop/notice 读取/终态前也做提升，避免先见 shared.stop 就漏掉已 latch 首因；并发原因按串行仲裁而非事后猜墙钟排序。loss latch 的写入路径不得反向取得 notice 锁，避免锁序反转。边框错误独立保留，即使不是停止首因也不丢。

#### 3.3.1 B3 policy bridge 与原子准入

本次仅允许向既有 manager 增加以下 crate-private 能力及必要只读 DTO/一个准入命令，复用同一 token registry/owner/队列；这是独立 B3 delta，不延长旧 Native 修正预算，也不声称旧 policy prefix 继续逐字节不变：

```rust
pub(crate) fn invalidate(&self, token: BorderToken);
pub(crate) fn snapshot(&self) -> NativeSnapshot;
pub(crate) fn preflight(&self) -> Result<NativeSnapshot, BorderError>;
pub(crate) fn commit_if_shown<T>(
    &self, tokens: &[BorderToken], commit: impl FnOnce() -> T,
) -> Result<T, BorderError>;
```

- invalidate 只在同一登记中失效并通知状态变化，不依赖队列、不做 native/worker 等待；拥有线程通过现有短预算消息等待轮次扫描取消集。
- snapshot 仅复制全局 dead/closing/pending、token 状态/原始原因/最近清理失败，不返回 HWND/GDI 或可变权威。source_token 是稳定不透明标识，不建立 Debug 字符串线形契约。健康探测 NativeError 的原始原因不能仅折叠为 ProbeError 而丢失；原始与清理错误独立保留，桌面出口复用既有脱敏。
- preflight 在现有 owner 队列处理鲜新全 Shown 健康检查，然后核对全局未决/关闭/死亡；默认确认 2s，队列满/断开/截止均不授权启动，也不为拒绝新请求取消其他健康路。边框关闭、窗口/显示器、纯音频和托盘同样经过全局门。无边框/无故障现场不额外施加 19041 边框能力门槛。
- commit_if_shown 在同一短 registry 锁内检查全局条件及 token 仍 Shown；空 tokens 也不能绕过全局门。owner-death 路径必须在释放同一 registry 锁前设置失败门（优先复用 closing），不只依赖锁外 dead.store，拒绝死亡已线性化后的空 token 提交。
- guard 回调仅做私有、预先校验、非 fallible 的局部内存提交；不接受用户闭包，不得调用 native/core/发布/等待或反向取锁。所有权留在 guard 外的 owned Option 等容器，回调借用且仅获准调用后才转移原 Vec handles/AudioOnlyHandle；拒绝前不得因闭包被丢弃失去显式 abort 所需所有权。
- 保留 `snapshot_lock → routes` 顺序，完整复合锁序在实施计划中固定；原生确认/core stop/worker join/发布在 guard 外。意外 Rust panic 不承诺事务恢复：不返回成功/自动重试；存活进程必须故障阻断并报告未知，需安全重启，不 catch 后伪称干净回滚。OOM abort/进程终止不保证进程内恢复。
- 已接受的 windows_backend 私有实现、BorderNative 九方法、三个新增 pipeline API、HWND/GDI 所有权/线程模型与依赖/feature 均不变。仅新增本规格原有 `region_border.rs` 生产模块；启动协调/test seam 在既有桌面模块内，不新增通用框架。

#### 3.3.2 桌面 abort 未决门与纯音频

CommandsState 的同一桌面事务登记保存批次 id/种类/原始失败和已知产物信息，不把它混作 HWND 清理权威。视频 abort 进行中阻止新启动；`abort_started_routes` Ok 才清除该事务的桌面门，再检查 native 门。Err（线程/文件清理失败或超时）即锁存到本进程结束；native 全 Destroyed 不能解除它。现有接口消耗 handles 后不能补足清理证明，不提供进程内自动重试/人工清除/猜测归属删除。用户应先安全停止其他录制，退出并重开，进入既有恢复/检查流程；重启不是上次回滚成功，不删除产物或抹历史。仅 native pending、没有桌面 abort 未决时，可以在原生权威确认收敛后重新准入。

纯音频同样登记 Pending 批次及空 token guard，stop-all 包含在途启动。若 audio handle 已返回但 guard 拒绝或取消先胜，guard 外仍拥有唯一 AudioOnlyHandle，锁外 request_stop 并只调用一次 wait_finalized，默认最多等待 2s。不得送入视频 abort 或使用测试取消/新增第四个 pipeline API。其 Ok 只证明 WAV 写线程已 join/成品已提交，不证明完整事务回滚/产物删除或 coordinator join；因此无论 Ok/timeout/error，均不发启动成功/记住配置，保留 WAV/未知信息并锁存桌面未决到安全重启。已知路径脱敏；保留句柄/登记跟踪，不靠 Drop 冒充清理。尚未调用音频管线前已取消，不制造产物未决。commit 先胜则保持既有 N-id 共享句柄、成簇停止和同序 WAV 映射；纯音频不收像素污染警告。

桌面校验通过且实际调用纯音频启动 API 后，若返回 Err 而没有 handle，任一错误 variant 均保守标记 cleanup_unknown；保留原始错误和未知诊断，独立桌面门锁存至安全退出重启。错误类型不能可靠区分副作用前后，因此部分实际无残留的早期 core 拒绝也锁存。该分支不返回成功、不记住配置、不调用视频 abort、不重试、不猜测删除或声称已停止/清理；没有 handle 时不伪造 stop/wait。实际调用前的校验拒绝或取消不制造该音频产物未知。已提交的其他录制仍可按既有方式停止，不被自动停止。未知事务不因 native 全 Destroyed 解除；退出重启后只进入既有恢复/检查，不抹除历史或承诺上次回滚成功。

#### 3.3.3 验证接口边界

允许一个私有、窄范围的生产启动驱动 seam，使同一 prepare/start/hook/show/guard-commit/abort 逻辑接 real handles 或受控 test handles。不得另写一套假启动算法冒充接线证据；不得仅 DTO/纯状态枚举通过便验收。实际 AppHandle/core 三 API/真实 manager 的绑定仍需源码及后续运行证据。具体类型、所有权与存活进程 panic 故障栏须正式实施计划审核，不能据此增加依赖、第四个 pipeline API、第二 native owner 或通用事件框架。

### 3.4 状态契约与 UI

区域 `RouteStateOut` 及对应状态/终态事件可选扩展 `region_recording: { rect: {x,y,w,h}, quality, fps, cursor, border: "off" | "shown" | "closed" | "unavailable", border_error?: {code,message} }`。非区域省略；缺字段的旧快照不宣称边框显示中。`closed` 只用于正常撤框确认，`unavailable` 包含异常或撤下未确认，不表示物理窗口一定已消失；终态保留启动配置。所有可能受影响的视频路可选 `capture_warning`（code 使用已有 E_REGION_BORDER_LOST，含提示及稳定来源 token），另有非终态 `capture_warning` 事件；不能复用会使卡片失败的 route_error。border_error 与 warning 经现有出口脱敏，跨本进程终态/UI 重载保留，不写 manifest。

每路新增单调 `revision`，快照和所有路状态/诊断/终态事件携带该路提交后的完整可展示元数据与 revision。命令层 mark_finalized/mark_failed 保留权威 notice、独立诊断与 warning，事件从更新后的 slot 生成，不再用较旧参数覆盖。UI 同状态也合并较新元数据，拒绝较旧 revision；相同 revision 幂等，不因缺字段清除诊断；旧无 revision 数据不能覆盖已版本化元数据。保留原有终态护栏，旧 shown 不复活；未知路 pending 缓存、启动回包重绑和快照都用同一合并规则。其他路警告不得改变其录制/完成状态。

具体视觉依 designer 的只读方案：区域尺寸提示下放区域画质；保留现有光标开关；新增“显示录制范围边框”。画质提示“只调整编码质量，不改变区域尺寸；帧率单独设置”。光标提示“关闭时不录入指针，不影响桌面鼠标”。配置修改进入 `buildStartPlan` 签名，让已展开的启动确认失效。`api.js` stripUiMeta 必须保留正式字段，mock 与真实状态形状同步。没有权威元数据时不从当前 cfg 反推活动路配置。

SD-007-B3-1 唯一 UI 文案更正：unavailable 标签由“范围边框：异常关闭”改为“范围边框：不可用”，详情如实说明清理未确认/检查成品，不重复诊断。控件、CSS、布局及已验证 revision/pending 合并逻辑不重设计。

## 4. 错误路径

| 场景 | 行为 |
|---|---|
| 非区域携带非 null region_options 对象 | planner E_INVALID_CONFIG；启动前拒绝，保留已有请求校验/脱敏 |
| 未知 quality、内层 null、非法类型 | Tauri 参数反序列化失败；不伪称 planner 错误码，不改变 typed 边界 |
| 编码器不支持实际区域尺寸/质量组合 | 明确启动失败；保留既有编码器/尺寸错误契约，不静默换档 |
| 系统/合成不支持排除、创建/配置/显示边框失败 | E_REGION_BORDER_UNAVAILABLE；不得显示未排除框；整批中止/回滚，清理已确认后关闭边框可重试 |
| 原生确认/销毁/worker 结束超时或通道故障 | 失效 token，阻止迟到显示；清理未知不能报成功或已撤下，保留可能仍可见/污染警告并阻止新启动；hook 有界确认失败允许既有停捕获/收尾继续，native pending 仅由权威确认收敛解除 |
| 录制中边框健康故障 | 拥有线程失效 token 并尝试撤框；unavailable/E_REGION_BORDER_LOST 诊断不表示已销毁，仅该路带原因停止；其他可能受影响视频路 sticky 非终态警告，成功收尾也保留原因及检查成品提示 |
| 视频事务 abort Err 或纯音频启动后未提交 | 保留原始失败及已知产物/未知诊断，不发启动成功、不记住配置；独立桌面事务门锁存至安全退出重启，不因 native 已清理而自动解除，不猜测删除 WAV/用户产物 |
| 实际调用纯音频 API 后 Err/无 handle | 任一 variant 均保守 cleanup_unknown 并阻止全部新录制至安全退出重开，包括可能实际干净的早期错误；无 handle 不伪造 stop/wait/视频 abort，不自动停止其他会话，不猜测删除；调用前 planner/取消不制造此产物门 |
| 目标丢失/sidecar 失败/停止/回滚 | 幂等撤框，原始错误优先，其他路不受影响 |
| UI 重载、事件重复/延迟 | 使用快照与归属 token，不创建重复窗口，不回退到旧状态 |

## 5. 测试计划（REQ → 测试映射）

下表为需求映射，不是通过清单。A/B1、B2 policy、UI mock 及 Native 编译/源码已有有限阶段证据，分别见对应 `docs/milestones/007-*` 与 Native source review；B3 接线、真实 Windows/Tauri、最终适用检查仍未完成。旧阶段证据仅在相关代码/输入/环境未变化时复用，不能代替本次 bridge 回归或运行验收。

| REQ | 名称 / 证据路径 |
|---|---|
| 1 | `crates/sr-pipeline/tests/ffmpeg_args_snapshot.rs::unit_region_quality_bitrate_matrix`：3档×4编码器×30/60；唯一码率、无缩放/CRF，旧 Hd argv 不变；`unit_region_probe_uses_actual_config`：尺寸/质量/fps 与生产一致，探测拒绝明确失败 |
| 2 | `unit_region_quality_preserves_geometry_and_fps` + 既有 `region_video::it_region_video_rect_48k/96k`：不同档位/帧率的物理尺寸与音轨不变 |
| 3 | `commands::tests::unit_region_controls_dto_defaults`；`tests/sr-itests/tests/region_video.rs::it_region_cursor_pixels_on_off`；WGC cursor 映射单元测试 |
| 4,5 | `src-tauri` 交互式 `it_region_border_excluded_and_nonactivating`：桌面独立观察框可见，同时解码成品多帧对照底层图案，无色框/黑框/空洞；焦点不变且底层点击/拖拽有回执；`it_region_border_existing_and_later_routes`：边框之前/之后启动的重叠区域/显示器路均验证真实像素 |
| 6 | `region_border::tests::unit_region_border_lifecycle_rollback`：准备失败、第二框显示失败、迟到确认、队列满、线程/通道失效、销毁超时、单路/全部停止/退出与旧 token；`unit_region_start_batch_commit_races`：commit/cancel 先后、挂 hook 前已停/显示后停/提交边界停；`unit_abort_routes_cancels_all_before_wait`：全部先取消再等待、事务归属与外部预留路径保护，复用 container.rs 的提交/回滚回归 |
| 7 | `commands::tests::unit_region_border_snapshot_and_notice`：先 latch 目标丢失对边框故障、原首因、正常终态仍保留独立诊断；`unit_region_border_fault_warning_keeps_other_routes`：仅所属路停、其他活动/终态/pending 路按可见期保留 warning；`unit_route_metadata_revision_merge`：同状态更新、较旧事件/快照/pending 不复活 shown；`unit_region_border_health_failure_policy`：定时/系统消息复查、采样不等于像素证明 |
| 8 | `unit_region_controls_dto_defaults` + `unit_non_region_controls_unchanged`：外层缺失/null/空对象/内层 null/未知枚举/显式 false 与边界错误分类；既有 `region_video::it_region_video_recovery/it_region_concurrent_window/it_region_display_lost_keeps_others` 与 recovery v1 测试；`review_existing_changes_preserved`：以实施前完整差异及图标哈希为基线，核对图标/后台无窗口修复仍完整保留（不是仅对 HEAD 比较） |
| 9 | 新建 `tests/ui/region_controls.test.cjs`，复用 `tools/ui/*.mjs` 既有 Node 标准库与 headless Chrome 无依赖 runner 模式；3×2×2×2 画质/边框/光标/fps、DTO/摘要/签名一致、条件可见及混合目标；浏览器场景 `region_controls_reload_and_keyboard` 覆盖窄屏/键盘/重载 |

光标像素测试：受控静态纯色/图案窗口，指针停在选区内部，开/关分别录制并解码多帧；对比真实指针形状附近像素，不能以“两个视频非黑”替代；校验桌面实际指针未隐藏。测试保存并恢复自己的光标位置，不改变系统全局指针方案。

边框交互测试由桌面测试模块拥有，测试只能操作自己创建的图案窗口，不抢用户正在录制的应用。至少涵盖普通/150% DPI、负坐标（有对应屏幕时）、屏幕边缘、重叠区域与显示器同时录制、故障清理。无硬件/交互环境即记录受阻，不 skip 后宣称通过。必须有人可复核的桌面可见证据与解码像素断言，不能用同一路被排除的捕获来证明框可见。

验证预算：测试作者负责 Red 及 REQ 映射；编码执行者负责质量/契约 focused tests；桌面执行者负责 border 生命周期及 L2；前端执行者负责 UI focused tests 并遵守 designer 方案。编排汇合后只跑一次完整 `cargo fmt --all -- --check`、`cargo test --workspace` 及必要无依赖前端检查；显式执行所需 ignored L2，记录不支持的平台组合。最后 @acceptor 独立验收。若功能不可运行或关键像素/焦点证据缺失，规格不能标 Implemented。

### 5.1 SD-007-B3-1 / B3-2 编号验收与新增测试

| AC | Given / When / Then | REQ / 命名测试 |
|---|---|---|
| B3-AC1 | 不支持 build/DWM；请求含边框；隐藏创建/显示前拒绝、不停已有路；无边框且无现场不额外施加边框门槛 | 4/5/6/7/8；`unit_b3_preflight_rejects_before_create` |
| B3-AC2 | 已有 Shown 且周期未到；新启动；owner 鲜新检查，不读缓存、不加第二调度器 | 5/7；`unit_b3_admission_forces_fresh_health`、既有 `unit_region_border_health_failure_policy` |
| B3-AC3 | dead/closing/native pending/桌面 abort 未决；任意新录制入口；无 pipeline/成功出口，空 token 不能绕过已线性化死亡门，准入超时不取消健康路 | 6/7/8；`unit_b3_admission_blocks_all_start_paths`、`unit_b3_empty_token_commit_owner_death_linearized`、`unit_b3_preflight_timeout_does_not_cancel_healthy_routes` |
| B3-AC4 | native 卡住/队列满；同步 stop/stop-all；只失效/请求停止，不等 native/worker | 6；`unit_b3_fast_invalidate_does_not_wait` |
| B3-AC5 | Pending 批次；stop/hook/native 失效或空 token death 与 commit 竞争；整批提交或进入整批 abort，无部分成功、不将 abort 发起当清理成功 | 6；`unit_region_start_batch_commit_races`、`unit_b3_native_invalidation_precedes_dispatch_commit`、`unit_b3_empty_token_commit_owner_death_linearized` |
| B3-AC6 | 清理成功；停捕获 hook；销毁确认先于 capture-stop/remux continuation，迟到/重复 hook 不显示 | 6；`unit_b3_hook_dispose_before_capture_stop` |
| B3-AC7 | cleanup timeout/death；hook；允许既有收尾但保持 unavailable/unknown/诊断及新启动阻断，不假 Destroyed/回滚成功 | 6/7；`unit_b3_hook_cleanup_unknown_preserved` |
| B3-AC8 | 显示/启动失败或 guard 回调未被调用就拒绝；原 Vec 仍可显式 abort；Err 后 native 已清也不能清桌面门，进程内重试拒绝 | 6/8；`unit_b3_start_driver_owns_handles_until_commit`、`unit_b3_abort_cleanup_failure_stays_blocked` |
| B3-AC9 | 源边框故障；其他 pending/活动/终态视频区间与可能可见期相交；仅 owner 停、旁路 sticky 非终态警告、纯音频无像素警告 | 7；`unit_region_border_fault_warning_keeps_other_routes` |
| B3-AC10 | 原首因及边框原始/清理错误并存；终态/快照/事件；首因、独立诊断和脱敏保留 | 7；`unit_region_border_snapshot_and_notice`、`unit_b3_border_diagnostics_redacted_and_sticky` |
| B3-AC11 | 合法 odd/负坐标、之后改 UI；提交/重载/事件；实际取偶 w/h 与质量/fps/cursor 冻结，revision 不回退、旧 shown 不复活 | 2/7/9；`unit_b3_frozen_region_metadata_matches_crop`、`unit_route_metadata_revision_merge` |
| B3-AC12 | 纯音频 N-id 共享 handle；单路/全部停止及退出；成簇/WAV 同序，不新增退出全收尾 | 6/8；`unit_b3_audio_grouping_and_exit_policy_preserved` |
| B3-AC13 | cleanup-unknown；活动/终态卡片；只说不可用、不虚称已撤框，诊断去重、旁路不变状态 | 7/9；`B20_unavailable_does_not_claim_destroyed`、既有 `B19` |
| B3-AC14 | B3 delta；基线/回归；Native 后端/旧 22 断言及屏障/三个 pipeline API/依赖/图标/后台命令保留，不放宽断言 Green | 1–9；`review_existing_changes_preserved`、旧 22 策略及 commands/UI 回归 |
| B3-AC15 | audio handle 已返回未提交；空 token guard 拒绝/stop-all 先胜；显式停/一次 2s 等待，无成功出口，保留 WAV/未知并锁存；commit 先胜保持 N-id 顺序 | 6/7/8；`unit_b3_audio_post_start_rejection_stays_unresolved`（finalized/timeout/error、重试阻断、无视频 abort）、`unit_b3_audio_grouping_and_exit_policy_preserved` |
| B3-AC16 / P2-AC1..5 | 实际调用 audio API 后 Err/无 handle；所有 variant 保守 unknown，原错误脱敏保留；所有新启动被锁存门拒绝且不再次调用 core，无 phantom ids/成功/remember/视频 abort/stop/wait/删除，其他已提交会话不自动停止；调用前拒绝无本项产品 latch，既有 AC15/AC12 保持 | 6/7/8；`unit_b3_audio_nohandle_error_classifier_is_conservative`（5 类及保守默认）、`unit_b3_audio_start_error_without_handle_stays_unresolved`、`unit_b3_audio_pre_call_rejection_has_no_product_latch`，及原 AC15/AC12 两具名测试 |

测试变更权限：新 B3 与旧 22 分模块，旧断言/屏障/预期不改。`event_payload_shapes_match_frontend_contract` 为状态/错误/终态补 revision 示例并保留原字段断言，level/recovery 不强加路级 revision；旧 snapshot/Channel/RouteSlot 仅补构造及 revision 断言，不删串行化/首因/终态断言。质量/DTO 断言不改。UI 原 46 行为保留，仅更新 unavailable 文案预期并新增 B20，B19 去重/独立诊断/数据不变断言不减。不删/skip/降低边界，其他测试缺陷另行分诊确认。

边界必须覆盖：空/非法/null/显式 false/零边框；odd/负原点及合法极值沿用既有尺寸/单屏检查；队列满/断开、迟到回执、owner 死亡/阻塞；hook 前停/重复 hook、显示后停、提交边界停、在途 stop-all（含 audio）、故障迟于终态/注册。可能可见期从 show 调用前开始，到销毁确认才结束，未知则开放；不得新建几何重叠框架。所有原生/worker 等待在状态锁外。预算与平台限制按 §3；不改变 Settings/manifest v1/恢复、不做迁移/依赖变更。失败只回滚隔离的 B3 delta，不 reset/撤用户改动/自动删除录制产物；原始归档保留。

### 5.2 SD-007-B3-3 验证契约（VREQ）

本小节只定义验证证据与 test-only 夹具契约，不改变 §2 REQ-1..9、§5.1 B3-AC1..16、§3 生产接口/失败语义或 §4 错误路径。VREQ 失败只阻止对应验证门，不自动改写产品需求。

| ID | 映射 | 验证契约 |
|---|---|---|
| VREQ-1 | REQ-6/7/8；B3-AC3/7/14 | fixture 前建立外部 observer，runner 构造 fake/manager/guard；body 不得晚建 guard/持裸 manager；正常/展开都保留 report；8 个具名测试不增家族。 |
| VREQ-2 | REQ-6/7；B3-AC3/7 | 正常必须显式 finish；runner 检查 report 内容而非存在；缺 finish 判 MissingFinish FAIL；clean 需脚本恢复、gate 打开、shutdown Ok、无 missing/send-failure/unknown、历史/窗口符合。 |
| VREQ-3 | REQ-6/7/8；B3-AC3/7/8 | 普通 panic 只 cleanup/report 后 resume；仅 PlannedFixtureUnwind + witness 已建立才消费；缺 marker/缺 witness/普通 assert 不得消费；owner-death 仅已知子例显式 unknown；无生产 panic 恢复。 |
| VREQ-4 | REQ-6/7；B3-AC3/4 | fixture 从注册起拥有 Receiver；wait_one 返回 TimedOutcome（保留 entered/returned）；Completed/Taken/Missing 见 §5.2.2；register_controlled_receiver 仅 test-only；单绝对 cleanup deadline；API Err 为 Completed，timeout/disconnect/send-fail 为 Missing；不 clone DTO、不加生产 seam、不声称 OS 退出/强杀。 |
| VREQ-5 | REQ-6/7；B3-AC3/4 | 按 §5.2.3：L 在首次相关 spawn 前，D=L+B；gate 关闭记录 full facts/full_at；Admission 只验 full_at<D 且不 invalidate；Fast 验 full_at<D + t1/queued/loser 全部 invalidation 在 full 后、D 前、each<200ms；先时钟后 open/drain；缺 full/相等/晚于无效；2000ms 仅测试对齐，不决定生产配置。 |
| VREQ-6 | REQ-7；B3-AC10 | S1/S2 SOURCE ONLY：S1 不写 periodic anchor/不调 forced 周期入口；S2 保留已有 root、晚到 raw、独立 cleanup_failure、Destroyed 后历史；独立完整路径审阅，SOURCE PASS/FAIL/PENDING，当前 PENDING，不计 executable PASS。 |
| VREQ-7 | REQ-2/6/8；B3-AC2/3/5/10/11/14/15/16 | 冻结旧22/后端/三 pipeline API/依赖/图标/UI47；本轮只改 b3_tests.rs；8 名称不变；不升级证据。 |
| VREQ-8 | REQ-1..9；B3-AC1..16 | 不改产品语义/默认值/生产 API/时钟注入/依赖/Settings/manifest/恢复；VREQ 只约束测试；失败不得改写成产品变更。 |
| VREQ-9 | REQ-6/7；B3-AC3/5/8/15 | empty token 不绕过 closing/dead/pending；回调仅接受后执行；Missing 不假装完成；owner-death 记录 unknown；无 dummy token。 |

测试夹具的紧凑 test-only 接口与冻结语义见 `docs/reviews/007-b3-prd-sdd-tdd-recovery-proposal-2026-11-12.md` §2；本规格不复制其实现，也不授权生产 seam/API。

### 5.2.1 Runner 生命周期与 report 所有权

| 状态 | 触发 | 清理/报告 | 测试结果 |
|---|---|---|---|
| ObserverReady | 测试函数在 fixture 之前创建 `FixtureObserver` | report=None；observer 在测试栈 | 尚未开始 |
| Running | runner 创建 fake/manager/guard/fixture | guard 已 armed；report=None | body 运行 |
| Finished | body 显式 `finish()` | cleanup 一次；`Arc<CleanupReport>` 发布 observer；必须 `expect_clean`/expected 检查，**不是只看 report 存在** | 按 report 判 |
| MissingFinish | Normal body 返回但未 finish | runner 仍 cleanup/publish/打印；判 `MissingFinish` | **FAIL** |
| OrdinaryPanic | 非 `PlannedFixtureUnwind` 的任一 panic | cleanup/publish/打印后 `resume_unwind` | FAIL（外层可验证） |
| PlannedUnwind | `ExpectPlannedUnwind` + marker + witness 已建立 | cleanup/publish，消费 marker | 按 report 判 |
| PlannedMissing | Expect 模式但未见 marker | cleanup/publish/打印；判 `MissingPlannedUnwind` | **FAIL** |
| OwnerDeath | Normal body 遇到 owner 死亡 | cleanup 返回 Fault/unknown；仅已知子例可 `expect_owner_death_unknown` | 按子例判；不得伪装 clean |
| StartError | factory 在 fixture/guard 前返回 Err | observer 不发布；局部 fake 丢弃；无 manager | 返回 `FixtureStartError`；不得称 OS spawn |

报告所有权：`FixtureObserver` 在 fixture 前建立，fixture/guard 仅持其 clone；report 为 `Arc<CleanupReport>`，不要求 `NativeSnapshot`/report Clone；失败路径打印 captured stderr，observer 仍保留。

### 5.2.2 后台调用状态

| 状态 | 进入条件 | 语义 |
|---|---|---|
| Pending | `spawn_*` 注册；fixture 从此刻拥有 Receiver | 不得由调用者栈持有 |
| Completed | 真实 `recv_timeout` 返回 `Ok(TimedOutcome)` | 即使 outcome 是 API `Err` 也算 Completed；保存 entered/returned |
| Taken | `wait_one` 返回 `Settled(label, TimedOutcome)` | 调用者获得结果所有权；不得再次 drain/伪造 |
| Missing | timeout / disconnect / send fail | 记录原因；不是 Completed，不是产品完成 |

- `wait_one` 返回 `CallWait::Settled(label, TimedOutcome)`、`Timeout` 或 `AllDisconnected`；**保留 entered_at/returned_at**，原测试可断言调用线程时戳。
- `register_controlled_receiver(label, Receiver<TimedOutcome>)` 是窄 test-only 注入口，只用于 held/dropped sender 分类；不新增生产 seam，fixture 仍拥有 observer。
- `settle_remaining(cleanup_deadline)` 使用**一个绝对** cleanup deadline（不是 N×budget）；release gate → bounded `mgr.shutdown` → 剩余预算 drain；Completed/Taken 不改 Missing。
- 不声称能证明 OS 线程退出/已 join；不强制 kill；不承诺线程已 detach 或全部结束；只承诺有界结果与诊断。

### 5.2.3 截止/事件顺序：Admission 与 Fast/Prepare 分开

共同定义：`L = Instant::now()` 在**首次相关 spawn 之前**捕获；`B = scenario budget`（测试用 2000ms，仅测试对齐，不决定生产配置策略）；`D = L + B`。`L` 之后 deadline 固定，不重算/不延长。

| 步骤 | Admission 子例 | Fast/Prepare 子例 |
|---|---|---|
| 1 | 首次相关 spawn 前取 L；owner wait 被持；capacity 1；gate CLOSED | 首次相关 t1 spawn 前取 L（覆盖 t1/t2/t3）；owner 卡在 `t1.create` gate；capacity 1；gate CLOSED |
| 2 | TWO **preflight** 候选（不是 prepare） | TWO **prepare** t2/t3；prepare 在入队前登记 token（`region_border.rs:1080–1100`） |
| 3 | 一个 Fault loser 早于其自身预算到期；另一个未完成；`dead=false/closing=false/pending=false`；token 集不变 | 一个动态 Fault loser 早于其自身预算到期；另一个候选仍 pending；owner 仍 held；prepare 满队 loser 预期 `CancelRequested/PendingCleanup`（`1080–1100`、`1313–1314`） |
| 4 | gate 保持 CLOSED，记录全部 full-witness facts 与 `full_at` | gate 保持 CLOSED，记录全部 full-witness facts 与 `full_at`；允许 pending/新登记 token，**不要求 global pending=false 或 token 集不变** |
| 5 | 只验证 `full_at < D`；**不 invalidate 健康/dummy token** | 验证 `full_at < D`；invalidate t1/queued/loser 各记录 `inv_at`/elapsed，全部在 `full_at` 之后、`D` 之前，且每项 `<200ms` |
| 6 | 时钟检查通过后才 open gate → drain → success serial barrier | 时钟检查通过后才 open gate → drain/collect → success serial barrier；queued token 从未 create/show；late create 回滚；全部 cleanup 收敛 |

**有效性**：Admission full 只要求 full witness 严格 `<D`；Fast 必须同时有有效 FULL 与全部三个 target（t1/queued/loser）的 invalidation 记录，缺一、缺失 full、`==`/晚于均无效。**释放 gate 必须在时钟检查之后；之后的 barrier 不能补当 full proof。** 不改变生产 cancel 语义。

### 5.2.4 Panic 分类

| 触发 | 模式 | 行为 |
|---|---|---|
| `PlannedFixtureUnwind` marker，显式在 prepare/show、已注册后台 dispose、destroyEntered witness 之后抛出 | `ExpectPlannedUnwind` | 仅当 marker 类型匹配且 witness 已建立才消费；cleanup/report；测试按 report 判 |
| 普通 assert/precondition panic 或任何非 marker panic | 任意 | cleanup/report/打印后 `resume_unwind`；不得消费、不得 swallow |
| marker 在 witness 前/模式外抛出 | 任意 | 不消费；cleanup/report 后 resume/FAIL |
| Expect 模式无 marker | `ExpectPlannedUnwind` | cleanup/report 后 `MissingPlannedUnwind` FAIL |
| Normal 无 finish | `Normal` | cleanup/report 后 `MissingFinish` FAIL |
| owner-death | Normal | report Fault/unknown；仅已知子例 `expect_owner_death_unknown` |

无生产 panic recovery；无通用 catch 吞 panic；marker 只由 `fixture.planned_unwind_after_witness()` 在 witness 后调用。

**S1/S2 限制（accepted before）**：两者均 **PENDING / SOURCE ONLY**；S1 只审阅 Admission 分支不写 anchor、不调 forced 周期入口；S2 只审阅已有 root + later raw 合并、独立 cleanup_failure 与 Destroyed 后历史。当前取消/invalidate/dispose 不写 root，公共路径不能制造 S2 前置（`region_border.rs:304–324、403–430、1159–1192、1313–1315`）；不得伪造 root、不得计 executable PASS、不得替代像素/运行证据；未满足不得关闭 Actor Green。

### 5.2.5 SD3-AC-01..18 验收矩阵

以下矩阵与提案 §6 同意义；`SD3-AC` 前缀避免与产品 AC-1..6 冲突。每条映射 REQ/VREQ 与现有具名测试/子例或 S1/S2 源码门。

| ID | Given / When / Then | REQ/VREQ | 具名测试/子例 | 证据 | 失败 |
|---|---|---|---|---|---|
| SD3-AC-01a | observer 先建；factory 返回 Err；则 FixtureStartError，无 report，无 manager | 6/7/8；VREQ1/2 | `unit_b3_preflight_rejects_before_create` constructor | 运行 | 称 OS spawn/manager 泄漏 FAIL |
| SD3-AC-01b | 正常构造后前置 assert panic；则 runner cleanup/report/打印，测试 FAIL 非 PASS | 6/7；VREQ2/3 | 八个失败前置子例 | 运行 | 静默 PASS FAIL |
| SD3-AC-02a | observer/fixture 先建；prepare/show、实际后台 dispose、destroyEntered witness 后抛 `PlannedFixtureUnwind`；则仅该 marker 被消费，report clean | 6/7；VREQ3 | `unit_b3_admission_blocks_all_start_paths` D planned | 运行 | 晚 guard/前置未保护/二次 panic FAIL |
| SD3-AC-02b | 任意普通 panic（assert/precondition/unexpected）在 Expect 模式；则 cleanup/report/打印后 resume；外层 catch 验证传播，report 可读 | 6/7；VREQ3 | D unexpected-panic 子例 | 运行 | 被当 planned 吞掉 FAIL |
| SD3-AC-02c | Expect 模式未抛 marker；则 cleanup/report 后 MissingPlannedUnwind FAIL | 6/7；VREQ3 | D missing-marker 子例 | 运行 | 当成功 FAIL |
| SD3-AC-03 | 正常 finish 显式检查 report；缺 finish 则 MissingFinish FAIL | 6/7；VREQ2 | 八项正常路径 | 运行 | 只看 report 存在/静默 PASS FAIL |
| SD3-AC-04a | diagnostic E destroy Err 先观察 PendingCleanup/cleanup_failure；恢复脚本后 final report clean | 6/7；VREQ2/3 | `unit_b3_border_diagnostics...` E | 运行 | 清诊断/误报 unknown FAIL |
| SD3-AC-04b | 实际 owner-death；shutdown Fault/unknown；仅已知子例 expect_owner_death_unknown | 6/7；VREQ3 | `unit_b3_empty_token_commit...` B | 运行 | 其他路径伪装 clean FAIL |
| SD3-AC-05a | controlled held sender + 绝对 cleanup deadline 到期；则 Missing、report unknown；显式断言分类，不称产品 clean | 6/7；VREQ4 | preflight timeout/fast 可控子例 | 运行 | 调用者持 receiver/假完成 FAIL |
| SD3-AC-05b | controlled sender drop；Disconnected；则 Missing 非 Completed | 6/7；VREQ4 | 同上 | 运行 | Disconnected 当完成 FAIL |
| SD3-AC-05c | actual recv 返回 API Err；则 Completed（TimedOutcome 保留 entered/returned），不是 Missing | 6/7；VREQ4 | 同上 | 运行 | API Err 当 Missing FAIL |
| SD3-AC-06 | 全 gate；cleanup 短锁取 gate、锁外 open、bounded shutdown；不清 ops/windows/诊断 | 6/7；VREQ3 | D + 八项 teardown | 运行 | 持锁/清历史/强杀 FAIL |
| SD3-AC-07a | 纯 helper：before valid；equal/after invalid；missing full invalid | 7；VREQ5 | preflight/fast helper 子例 | 运行 | `>=`/缺 full pass FAIL |
| SD3-AC-07b | Admission full：gate 关闭记录 full_at，`full_at<D`，不 invalidate 健康/dummy token | 5/7；VREQ5 | fresh-health A/admission 子例 | 运行 | 混入 invalidation/造 dummy FAIL |
| SD3-AC-07c | Fast：有效 FULL + t1/queued/loser 全部 invalidation 在 full 后、D 前、each<200ms | 6；VREQ5 | fast invalidate | 运行 | 缺 target/缺 full/仅 <200ms FAIL |
| SD3-AC-08 | Admission queue：owner wait held/cap1/TWO preflight/Fault loser 早于自身预算/另一未完成/global false/token 不变；时钟在 gate 关闭时记录；之后 open+drain+success barrier | 6/7；VREQ4/5/9 | preflight timeout B | 运行 | 用 prepare/global true/Empty 单独证明 FAIL |
| SD3-AC-09 | Fast queue：owner t1.create held/cap1/TWO prepare t2/t3；允许 pending/新 token；Fault loser 动态且另一 pending/owner held；full_at 后 invalidate t1/queued/loser 各自 <200ms 且 <D；open 后 queued 零 create/show、late create 回滚、cleanup | 6；VREQ4/5 | fast invalidate | 运行 | 要求 global false/token 不变/仅一个 target FAIL |
| SD3-AC-10 | in-flight probe + invalidate + late raw；raw 原文无条件保留；root+later S2 source-only | 7；VREQ6 | diagnostics F + S2 | 运行+SOURCE | 可选分支冒充 root/S2 未满足 FAIL |
| SD3-AC-11 | periodic 未到期 + Admission 鲜新检查；真实分支不写 anchor/不调 forced；S1 source-only | 5/7；VREQ6 | fresh-health A + S1 | 运行+SOURCE | S1 未满足 Green 不关闭 |
| SD3-AC-12 | Destroyed 后 original_cause/cleanup_failure 独立保留；历史不清 | 7；VREQ6 | diagnostics B/C/D/E | 运行 | 覆盖/清空 FAIL |
| SD3-AC-13 | 后端/旧22/三 API/依赖/UI/8 名称冻结 | 8；VREQ7 | 提案 §7.3 冻结表 | 文件/哈希 | 无批准变化 STOP |
| SD3-AC-14 | compile-Red 只称当前 42 缺失 API/0 tests（计数不固定），不称行为；factory Err 只证构造 | VREQ1/8 | `007-tdd-b3-native-red-correction.md` §4 + constructor | 文档/编译 | 行为/OS spawn 宣称 FAIL |
| SD3-AC-15 | 空 token 不绕过 closing/dead/pending；回调不执行；无 dummy token | 6/7；VREQ9 | empty-token A、admission | 运行 | 绕过 FAIL |
| SD3-AC-16 | S1/S2 SOURCE PASS/FAIL/PENDING，不计 executable；S2 无公共 root 制造 | 7；VREQ6 | S1/S2 | SOURCE | 升级行为通过 FAIL |
| SD3-AC-17 | UI 47 未变复用；UI 变更或必要重跑则跑既有 Node；必要重跑不罚 | 9；VREQ7 | UI green 记录 | 证据 | 把必要重跑当违规 FAIL |
| SD3-AC-18 | 全 writer+Desktop Green 汇合；初始一次 fmt/workspace/UI；修复后必要复测允许；L2 另行授权；acceptor 后才 Implemented | 1–9；VREQ7/8 | 提案 §7.3 命令表 | 运行 | 未跑标通过/禁止复测 FAIL |

## 6. Out of scope

- 每路独立光标 UI、光标特效、点击高亮、动态改选区/画质、设置页新增持久化字段。
- 窗口/显示器自定义画质或提示边框、系统 WGC 捕获提示的消除、第三方应用弹窗治理。
- Manifest 升级、恢复重编码、依赖更新、现有图标/后台无窗口修复变更、提交/推送或自动关闭当前录制应用。

## 7. 未验证项与实施任务

**已核对的有限依据**：官方窗口契约与源码审查；A/B1/B2 policy/UI mock 的阶段证据；真实 Native adapter 已通过 `--no-run` 编译/完整源码门（不是执行测试）。旧 Native 1/1 预算已消耗，不能据本稿再修其私有后端。**仍未验证**：B3 接线与 policy bridge；真实 WGC 无框且无空洞；指针开/关像素；混合 DPI/负坐标、焦点与穿透、真实故障清理及多路回归、完整适用检查、最终 acceptor。采样不能保证任意系统故障零污染。规格仍 Approved，不得仅凭编译/源码置 Implemented。

1. 方案审核：本次一次性修订覆盖首轮六项意见，同一 @plan-reviewer 复审；APPROVED 后请求用户批准数值、默认值及失败策略（含故障采样限制、其他路警告但不自动停）。必要依赖/功能变更单独授权。同六项再次未通过即交 watchdog 决定拆分或有界修正，不自行进入第三轮。
2. TDD-A：质量/DTO/默认与兼容测试 Red → 最小实现，保留现有 cursor 通路。
3. TDD-B：提示模块/事务/状态测试 Red → 桌面实现 → 交互式排除与生命周期验证；不能以绕到 crop 外绘制作为替代通过。
4. TDD-C：按 designer 方案 UI 测试 Red → 前端接线，文档由对应实施者同步。
5. 汇合：完整差异审阅（含未跟踪文件与用户已有改动保护）、完整适用检查、watchdog 检查点、@acceptor ACCEPTED；之后才可置 Implemented。

6. SD-007-B3-1：用户已批准本文 v2 及 15 条 AC/边界；完整实施计划正式审核与 watchdog 检查点后才进入 B3 Red/Green。先完成 bridge 及确定性失败路径，再合并桌面事务/元数据/出口。生产启动 seam、复合锁序和 panic 故障栏须给出真实绑定证据，不能仅 fake/DTO 绿。真实桌面运行另安排安全时段。
7. SD-007-B3-2：用户已批准 v3 的 audio Err/无 handle 保守策略、P2-AC1..5 / B3-AC16 及误阻断代价。同一正式 reviewer 复审集中修订的规格/计划，cross-review 汇合及 watchdog 下一 GO 前仍不写 B3 Red/代码；原有失败/STOP 次数不重置。
8. SD-007-B3-3：用户已批准 v4 的 VREQ/S1/S2 与 test-only fixture 边界；本 v4 同步后仍须同一正式复审/计划复核与 watchdog 检查，通过后才进入一次新的 Native 测试循环（一次 fixture pass → 独立 source review → 单次 compile-Red）；Actor/Desktop Green/接线仍须 fresh gate 与单独授权；旧 1/1 不重置。

## 8. 变更记录

- v4 / 2026-11-12 / SD-007-B3-3：用户明确选择“批准完整恢复提案（推荐）”；新增 §5.2 VREQ-1..9、§5.2.1..5.2.5 权威表/SD3-AC、§7 第 8 项；REQ/AC/§3/依赖不变；正式复审待完成，不提升 Implemented。
- v3 / 2026-11-11 / SD-007-B3-2：批准答复“批准保守策略（推荐）”；同步 PRD AC-5/6、REQ-6、§3.3.2、错误表与 B3-AC16/P2-AC1..5。保守策略可能使身份/端点/目录类早期干净错误也要求重启；不改 pipeline/backend/依赖，不自动删产物或停止其他录制。正式门仍待通过。
- v2 / 2026-11-11 / SD-007-B3-1：原始批准稿未标版本号；本次同步 PRD AC-3、REQ-6、§3 的失败语义/能力顺序/单调采样与 B3 policy bridge、独立桌面 abort/audio 后拒绝门、UI 准确性标签、错误表及 §5.1 的 15 条 AC/测试。批准记录为用户选择“批准方案 A（推荐）”；提案技术复审和 watchdog 只证明可提交用户，不替代本轮正式规格/计划审核或最终验收。
