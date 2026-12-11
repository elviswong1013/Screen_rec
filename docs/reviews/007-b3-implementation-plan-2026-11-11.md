# 007 B3 实施计划：单一桌面事务与 policy bridge

- 状态：**Rev1 生产契约 body APPROVED / Council 限定多数 APPROVED；历史 watchdog GO 仅 Red**。当前 SD-007-B3-3 v4 文档同步后仍须同一正式复审/计划复核与 watchdog 下一检查点；旧 GO/Red 不适用于新循环，旧 Native 1/1 STOP 保持，当前无测试授权。
- 依据：用户选择“批准方案 A（推荐）”批准 SD-007-B3-1 Rev2；随后选择“批准保守策略（推荐）”批准 SD-007-B3-2 / B3-2A 完整差异、P2-AC1..5 / B3-AC16、边界及早期干净错误误阻断代价。2026-11-12 用户明确选择“批准完整恢复提案（推荐）”，批准 SD-007-B3-3 DOC revision 3；PRD/SDD v4 见 `docs/prd/007-region-recording-controls.md`、`specs/007-region-recording-controls.md`，提案见 `docs/reviews/007-b3-prd-sdd-tdd-recovery-proposal-2026-11-12.md`。提案批准、咨询和 watchdog 不能替代正式复审。
- 范围：REQ-2/4–9、B3-AC1..16；不重开旧 B2/Native 修正循环。原生后端、三个 pipeline 新增 API、依赖、UI 布局不变。**原 Rev1 304 行生产契约 body (§1–§9、§10 生产行、§11) 不变；§12 仅取代 Native Red fixture/readiness metadata。**
- 架构咨询：同一 oracle 对当前完整批准提案给出只读 blueprint；父会话持有内容并记录本计划，不把咨询当作批准。

## 1. 基线与禁止扩围

- 首次人类批准后、规格同步/实施前快照：`screenrec-007-b3-approved-baseline-20261111-202121`（批准的 opencode Temp），14 文件及 manifest 包含精确批准答复、HEAD 与哈希；不是人类批准前归档。补充批准后、v3 同步前另存 `screenrec-007-b3-v3-approved-20261111-220023`，五份旧文档及八项源码/依赖哈希。
- 原 Native 全文件 `0B2F8679…DC65410`；允许 policy prefix 的**本计划明确 delta**，不要求改后整文件同哈希。冻结的 windows_backend 完整模块：`native-backend-frozen.rs` / SHA256 `BA506CF2C820FC13D10EDDBC6058BA2C6669468F44762AE70299934DBC0319D4`，必须字节不变。
- 原 22 测试尾段 139,506 B / `6FB2D16C…149102A`，断言、屏障、结果预期不改；B3 另设测试模块。icon `7A7530EC…83D208D`、L2 fixture `135C891F…2E791CB` 及 A/B1/旧 UI 记录保留。
- 不改 `crates/sr-pipeline` 生产源码/三个新增 API；不改 Cargo/feature、manifest/recovery/Settings 格式；不创建真实窗口/运行录屏/关用户应用/安装/提交/推送。真实 Tauri/L2 是后续安全时段门。

## 2. Manager bridge：固定 Red 接口

保留批准的四个 crate-private 签名，不增加第二 owner/队列、Native 资源字段或通用事件框架：

```rust
pub(crate) struct NativeSnapshot {
    pub dead: bool,
    pub closing: bool,
    pub pending_cleanup: bool,
    pub tokens: Vec<NativeTokenSnapshot>,
}
pub(crate) struct NativeTokenSnapshot {
    pub token: BorderToken,
    pub source_token: String,
    pub status: BorderStatus,
    pub original_cause: Option<String>,
    pub cleanup_failure: Option<String>,
}
// DTO 可 Clone；不持有资源，不是提交许可。
pub(crate) fn invalidate(&self, token: BorderToken);
pub(crate) fn snapshot(&self) -> NativeSnapshot;
pub(crate) fn preflight(&self) -> Result<NativeSnapshot, BorderError>;
pub(crate) fn commit_if_shown<T>(
    &self, tokens: &[BorderToken], commit: impl FnOnce() -> T,
) -> Result<T, BorderError>;
```

1. `source_token` 在 region_border 内由 token 数值生成固定格式的不透明串 `border-` + 16 位小写十六进制，绝不 Debug/HWND 派生；快照按 token 排序，pending 从既有登记派生。
2. invalidate 复用登记失效/notify，包含 prepare 前和 owner-dead 情况；不排队、不 native、不等确认。未知 token 的既有取消登记语义不另建镜像。
3. 增加唯一 `Command::Admission { deadline, reply: Sender<Result<NativeSnapshot, BorderError>> }`，沿用有界 try_send。入口绝对 2s 默认预算覆盖投递/回执；caller 收前/收后检查；owner 各 probe 前、probe 返回后、probe 之间及确认前检查。不能抢占已调用的阻塞 Win32。拒绝可用明确 admission Fault，不借用需取消 token 的 wait_reply、不能造 dummy token。
4. owner 鲜新检查全 Shown，复用健康失效→既有清理尝试→故障通道。**显示前、periodic、system-message 和 Admission 全部健康探测点**在分类/清理前保留原始 NativeError，不仅修新 Admission；original_cause 与 cleanup_failure 独立且销毁后保留，不覆盖 pipeline stop_notice 首因。已有原始诊断与后来探测原文均不得静默丢失，允许必要的非资源诊断登记，但不改变冻结后端。Admission 不重置 periodic anchor/deadline，不直接复用会重置 anchor 的 forced 周期入口。请求过期不取消健康路，但已实际发现不健康仍按正常故障处理。维护/公平轮不被 Admission 饿死。
5. snapshot/guard 的全局判定与 registry 锁一致；handle_owner_death 在同锁内先 `closing=true`，再释放并发布既有 dead/fault。空 tokens 也拒绝已线性化的死亡门。
6. guard 只校验全局及 tokens Shown 后调用私有内存回调；正常业务拒绝在回调前完成。原 prepare/show/dispose/shutdown 的取消/迟到/清理协议不另写一套。

## 3. 唯一生产 test seam：PipelineOps

在 **commands.rs 内的私有 inline 子模块 `b3_runtime`** 中放置；不新增顶层生产模块文件/框架。面向父模块和其测试的必要项用 pub(super)，不成为外部 API。

```rust
pub(super) trait PipelineOps: Send + Sync + 'static {
    type Video: Send + Sync + 'static;
    type Audio: Send + Sync + 'static;
    fn start_video(&self, input: VideoStartInput)
        -> Result<Vec<Self::Video>, PipelineStartError>;
    fn start_audio(&self, input: AudioStartInput)
        -> Result<Self::Audio, PipelineStartError>;
    fn attach_stopping(&self, handle: &Self::Video,
        hook: Box<dyn FnOnce() + Send + 'static>) -> bool;
    fn stop_video(&self, handle: &Self::Video, notice: Option<StopNotice>);
    fn abort_video(&self, handles: Vec<Self::Video>) -> Result<(), RouteError>;
    fn wait_video(&self, handle: &Self::Video, timeout: Duration)
        -> Result<route::Finalized, RouteError>;
    fn video_notice(&self, handle: &Self::Video) -> Option<StopNotice>;
    fn stop_audio(&self, handle: &Self::Audio);
    fn wait_audio(&self, handle: &Self::Audio, timeout: Duration)
        -> Result<route::AudioOnlyFinalized, RouteError>;
}
```

- 固定 `VideoStartInput { configs: Vec<route::MultiRouteConfig>, settings: Settings }`；`AudioStartInput { config: AudioOnlyConfig, settings: Settings }`。前者必须沿用 planner 返回的 MultiRouteConfig（commands.rs:1381 / route.rs:652，包含 audio），不能误用无音频的 M3 RouteConfig。没有 AppHandle；生产绑定仍使用现有 encoder_override/keep_segments/audio_sample_rate/output_container/include_window_title_in_filename 参数，不变更策略。
- `PipelineStartError { error: RouteError, cleanup_unknown: bool }` 为私有边界。RealPipeline 绑定 Video=RouteHandle、Audio=AudioOnlyHandle，直接调用现有 start/attach/stop/abort/wait/notice API。
- 视频既有 start helper 在内部 rollback Err 时返回 FinalizeFailed（route.rs:818–824）；RealPipeline 对启动期该 variant 保守标 cleanup_unknown，不解析格式化文本、不调用 abort(empty) 假清除。普通已确认启动拒绝保持区别；该保守分类必须有 B3-AC8 子例证据。
- **已补充批准的 audio 分类**：RealPipeline 在实际调用 `start_audio_only_with_options_and_rate` 的 Err 转换处绑定 `pub(super) fn classify_audio_start_error(error: RouteError) -> PipelineStartError`，任意 Err 一律 cleanup_unknown=true；不是 variant 白名单或 detail 解析。现有五类 TargetInvalid/LoopbackUnavailable/StartFailed/CaptureFailed/Internal 均覆盖，保守默认同样适用。driver 的无 handle 错误分支保留独立桌面门；调用前 planner/取消不经过此分类器。不能把它解释为清理/停止证明。
- FakePipeline 的句柄刻意不可 Clone，提供操作日志、start/abort/wait 屏障与可执行的真实已安装 hook；不复制生产启动算法。B3 FakeNative 独立于被冻结的旧 FakeNative。

## 4. 桌面状态与稳定入口

`CommandsState` 保留对外行为，内部委托 `Arc<Desktop<RealPipeline>>`；Desktop<O> 承接原 hub、id、路表、快照串行化、recoveries/last_routes，并加入同一事务表及 fatal_fence。既有 counts/subscribe/recovery/记住配置方法仍在 CommandsState facade 中复用同一状态，不保留旧视频逐个注册旁路。

测试和生产共用的私有入口固定为：

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RequestKind { Video, Audio }
pub(super) struct RequestTicket { /* 私有、不可 Clone */ }
impl RequestTicket { pub(super) fn id(&self) -> u64; }
pub(super) struct ValidatedVideoBatch { /* 私有 */ }
pub(super) struct ValidatedAudioBatch { /* 私有 */ }
pub(super) fn validate_video_batch(
    requests: Vec<RouteConfigIn>, settings: Settings,
) -> Result<ValidatedVideoBatch, String>;
pub(super) fn validate_audio_batch(
    sources: Vec<AudioSourceIn>, resolved_output_dir: String, settings: Settings,
) -> Result<ValidatedAudioBatch, String>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum StartFailureKind {
    Rejected, Cancelled, Native, Pipeline, CleanupUnknown, Fatal,
}
pub(super) struct StartFailure { /* 私有 */ }
impl StartFailure {
    pub(super) fn kind(&self) -> StartFailureKind;
    pub(super) fn cleanup_unknown(&self) -> bool;
    pub(super) fn detail(&self) -> &str;
    pub(super) fn retained_paths(&self) -> &[PathBuf];
}

impl<O: PipelineOps> Desktop<O> {
    pub(super) fn new(ops: O) -> Arc<Self>;
    pub(super) fn begin_request(
        &self, kind: RequestKind, requested_at: Instant,
    ) -> Result<RequestTicket, StartFailure>;
    pub(super) fn reject_request(
        &self, ticket: RequestTicket, validation_error: String,
    ) -> StartFailure;
    pub(super) fn start_video(
        self: &Arc<Self>, ticket: RequestTicket,
        manager: &Arc<RegionBorderManager>, batch: ValidatedVideoBatch,
    ) -> Result<StartRoutesOut, StartFailure>;
    pub(super) fn start_audio(
        self: &Arc<Self>, ticket: RequestTicket,
        manager: &Arc<RegionBorderManager>, batch: ValidatedAudioBatch,
    ) -> Result<StartRoutesOut, StartFailure>;
    pub(super) fn stop_one(&self, route_id: &str) -> Result<StopRouteOut, String>;
    pub(super) fn stop_all(&self) -> StopAllOut;
}
```

- builder 无 AppHandle/core/native/文件 I/O：video 调既有 plan_routes，保留同序 MultiRouteConfig/audio，通过 `route::snap_region_rect` 冻结展示 crop；audio 调 plan_audio_only。生产 facade 用现有 resolve_output_dir 得到字符串再传 builder；测试直接传字符串。“Validated”仅指既有桌面 planner，动态设备/显示器验证仍由 core 完成，不另写一套。
- 现有 StartRoutesOut/StopRouteOut/StopAllOut 类型和字段不改。PipelineStartError 的 error/cleanup_unknown 对 FakePipeline 可构造；StartFailure 内部分类不是 wire schema。Rejected 是调用前校验拒绝，Cancelled 是取消，Native/Pipeline 保留原始失败，CleanupUnknown 表示处置未确认，Fatal 表示存活进程故障栏。凡有清理未知都使 accessor 为 true；Fatal 优先，其余清理未知用 CleanupUnknown 并保留根因 detail。retained_paths 只列正面已知的实际产物；未知无 handle 时可为空，不把配置目录冒充文件。出口对 detail/路径复用现有脱敏。
- reject_request 消耗 ticket、收口 pending，不制造音频产物 latch；ticket 只来自同一 Desktop::begin_request，不能 Clone/跨 Desktop 伪造。new 不增加 native/service/notification 线程；现有 ChannelHub::new 的 level-flush 线程仍存在（events.rs:99–112），不宣称绝对零线程。
- wrapper 在进入 blocking/原生等待前记 requested_at 并登记 pending ticket；验证整批后才分配 route ids/tokens。ticket 不是成功 route。validate 失败/调用 core 前取消，完成 pending 收口，不制造产物未决门。
- ValidatedVideoBatch 包含同序原请求、核心配置及冻结展示元数据；调用既有 plan_routes 与 pub snap_region_rect，不能使用当前 UI cfg 或 Native width/height 作为线形。ValidatedAudioBatch 复用现有 planner/输出目录解析，保存来源数量和顺序。
- 单一 desktop table 含 committed slots、pending/unresolved batches、exposure/fault history。batch 保存 id/kind/request time/同序 route ids、冻结元数据/leases 与 Pending|Committed|Aborting gate，**不持 core handle**。
- 原 Vec/音频 handle 在 driver owned Option；提交后 slots 共享 Arc<ActiveRoute<O>>。音频 N id 指向同一个 group，WAV 同序；停止动作按 group 去重。hook 持 lease+batch gate，gate 不持 handles/lease 强环。
- `has_active_routes`/托盘重放必须同时防止 pending 期间重复开始；现有已提交 route_counts 不发布 phantom recording。停止全部包含 pending（包括尚未返回 audio handle）；停止回包不伪报清理完成。

## 5. 启动与回滚算法

### 视频

1. pending 记录与原始请求时刻 → 整批校验/冻结 → 分配同序 ids/tokens/lease。
2. 检查 desktop unresolved/fatal 门，获取唯一 lazy service（等待在状态锁外），fresh preflight（零边框也做）。
3. 所有 hidden prepare → 重查 Pending → pipeline start；返回存 outer Option，检查 count/order。
4. **每个视频 handle** 恰好挂一次既有 stopping hook，包括混合无框同伴及全无框批次。所有 hook 仲裁同一 batch gate，仅有 lease 才附加 invalidate/有界 dispose；无 lease 不造 token、不调用 native。任意 attach=false 一律整批 abort，不假定重复注册 false 执行新 hook。Pending→Aborting 先胜阻止提交；Committed 先胜则正常运行期停止，不追溯整批回滚。
5. 每次 show 前重查 gate、记录可能可见起点 → show ack → 保存 ack；取消后不继续 show。
6. 依固定锁序、在同一 gate 中 guard commit：正常业务拒绝及可返回错误的准备工作已完成，完整 metadata/发布描述的可准备部分在 guard 外准备；闭包只借用 owned，native 拒绝前不 take。接受后仅局部内存转移/整批 slots/Committed 及必要描述移动，不做 core/native/用户回调/发布/等待或业务性 Result 失败。不是分配禁令，OOM 边界不变。
7. 释放 native/batch/table 后发布；记住成功视频请求、安排监视，返回 ids。故障若在 commit 后获胜按已提交故障处理，不倒猜墙钟顺序。

abort 先标 Aborting 并登记阻断 → **全部** leases invalidate → 锁外有界 dispose → 消耗原 Vec 调现有 abort_video。Ok 仅清该事务 desktop 阻断，再看 native；Err 保留未知到安全重启。startup 内部已返回 cleanup_unknown 时无 Vec 可回收，保留事务门，不能用空 abort 证明成功。准备期失败、尚无 core 产品不制造 desktop 产品未决，native 未知仍阻断。

### 纯音频

同一 request/全局 admission/空 token commit。handle 已返回后取消/拒绝：outer Option 仍完整，锁外一次 stop + wait(2s)，Ok/timeout/error 全部无成功出口/记忆，保留 WAV/诊断/可跟踪 handle 与未决门到安全重启；不视频 abort/删除文件。调用 start_audio 前已经取消则无产品 latch。commit 先胜维持现有 N-id/shared-handle/WAV 顺序。

实际调用 audio API 后 Err/无 handle（B3-AC16）：全部错误保守 unknown，保留原始错误与独立桌面门至安全退出重开，不发成功 ids/快照/remember。无 handle 不伪造 stop/wait/视频 abort，不猜测删除、不重试 core、不自动停止其他已提交会话；native 全 Destroyed 也不能清此门。实际干净的早期 core 拒绝也可能误阻断，这是用户已接受的代价；不是修复或证明管线线程已结束。只有调用前的 planner/取消不制造本项产品 latch。

## 6. 精确锁序与意外 panic 栏

```text
snapshot_lock
  → batch gates（若多个，按 batch id）
    → native registry guard
      → desktop table
```

- snapshot 序列化内先短持 table 复制所需 batch 引用，再释放 table、依序查 gate；绝不 table→batch/native。普通 unresolved 建立/移除用同一 snapshot 序列化；hook 只取其 batch gate，commit 持同一 gate 仲裁。
- preflight/prepare/show/dispose/core stop/core abort/wait 不持以上状态锁。snapshot() 的 native 拷贝在桌面锁外；guard 是唯一 native→table 的局部内存嵌套。
- 不在持 snapshot_lock 时调用会再次拿它的 publish_snapshot。提供私有已构建 payload 发布路径，释放 native/batch/table 后、仍在既有快照串行顺序内提交 Hub，避免旧快照覆盖新缓存。发送给客户端不在 native guard。
- 同一种私有、无分配 unwind fence，Drop 仅在 panicking 时 `fatal_fence.store(true, Release)`，不通知/分配/native/rollback。**双作用域**：取得 snapshot_lock 后立即建 outer fence；accepted callback 已取得 table guard 后、任何 take/修改前立即建 inner fence。局部析构必须 inner→table/native/batch，publisher/cache 范围仍由 outer 覆盖；outer 必须在 snapshot_lock guard 之前析构。因此 fatal 在 table/native/batch 和准入 snapshot serialization 解锁前生效，而不是仅凭声明位置猜测。其他桌面修改/dispatcher/publish 同样覆盖；取得 table 前已有 outer，poison/提前 panic 也不放行新的桌面准入。
- poisoned/partial 状态不得恢复后授权新启动或伪称回滚成功；fatal 本进程不可清，成功返回/发布前 Acquire 重查。生产不 catch→abort→假成功。保存独立不可变 Arc<StateSnapshot> last-complete cache，只在完整串行 Hub 更新/发布调用结束后替换；完整指本进程调用完成，不是 WebView 收到确认。fatal subscribe **不从 table 或 Hub 重建/订阅部分状态**，只返回该历史缓存并按 §6.1 请求既有通知。已连接客户端可能看过部分事件，不能声称缓存恢复了其界面/物理状态。
- tests 可 catch 意外 panic 检查 fatal 栏；这不是生产事务恢复。OOM/进程结束依批准边界，需安全重启。

确定性注入只用于 cfg(test)，`commands::b3_tests` 提供线程局部一次性 arm/clear：

```rust
#[cfg(test)]
pub(super) enum TestPanicPoint {
    CommitBeforeTake, CommitAfterInsert, PublishAfterHubBeforeCache,
}
// 实际生产驱动对应点只有 cfg(test) 的 panic_at(point) 调用；命中只能 panic。
```

非测试构建无符号/分支；不加 PipelineOps 方法、不在 guard 执行任意测试回调、不写第二算法。测试在 driver 外 catch，观察等待该串行锁/registry 锁的线程在获锁时已见 fatal，验证无成功返回、后续阻断与 last-complete cache 未被 partial 替换。命名 `unit_b3_fatal_fence_precedes_unlock`、`unit_b3_fatal_subscription_uses_last_complete_cache`。

### 6.1 fatal 的既有用户出口与测试接口

采用 designer 的 **RECOMMENDED WITHIN SCOPE REUSE**：只在异常全局状态未知使用现有 lib.rs:275 的 tray_notice / MessageBox；当前 Result RPC 返回现有 E_INTERNAL 静态安全文本、由既有 toast 展示。不新增 wire/global 字段，不把卡片冒充 failed/done，不新增控件/CSS。

```rust
pub(super) enum FatalNoticeReason { Detected, Subscribe }
impl<O: PipelineOps> Desktop<O> {
    pub(super) fn is_fatal(&self) -> bool;
    pub(super) fn fatal_message(&self) -> Option<&'static str>;
    pub(super) fn claim_fatal_notice(
        &self, reason: FatalNoticeReason,
    ) -> Option<&'static str>;
    pub(super) fn finish_fatal_notice(&self, acknowledged: bool);
    pub(super) fn last_complete_snapshot(&self) -> Arc<StateSnapshot>;
}
```

- 静态文案：“发生内部状态故障，当前录制、边框及清理状态无法确认；界面内容可能已过时。新的录制已阻止。请尝试停止其他已知任务，再从托盘退出并重开，检查保留文件。”不包含 panic、路径、token、路由名或设备信息，不声称已全停/安全清理/自动重启。
- claim/finish 仅短原子通知登记，与 fatal 不可清除标记分离；同一时刻最多一个框。Detected 对同一故障只首次尝试，不因 dispatcher 50ms 循环重复排队；新一次 Subscribe 可在前框已结束后再提示，在显示中则合并。新的 start 只走 RPC toast，不每点一次又弹框。ack=false/调度失败不是已告知，下次实际新订阅可重试，但不自动循环弹框；关闭框不解除 fatal。
- facade/现有 dispatcher 的锁外报告路径 claim 后，用与现有 close-prompt 相同的一次性 thread::Builder 通知模式调用 pub(crate) tray_notice；无新 relay queue/长期 timer/Native owner。成功/失败调用 finish，spawn 失败也 finish(false)。native owner、dispatcher、hook、状态锁或 core 等待不得阻塞在 MessageBox。同步托盘入口只安排通知，不等待确认。
- fatal subscribe 不初始化 native service，只读独立历史 cache 并请求 Subscribe notice；不触碰 poisoned/partial table/Hub。start/stop 的既有 Result 出口报告未知，stop-one/all 仍先尽力请求已知 handles（锁外），随后由 facade 报告无法确认，不把请求成功称为完成。托盘包装不忽略 fatal：沿同一通知登记处理。
- 现有 MB_SETFOREGROUND 可能激活/抢前台并进入其他屏幕录像；这是 fatal 异常通知，**不享有边框 NoActivate/捕获排除保证**。其间其他录制可能继续。用户关闭提示后可尝试停止已知任务，再自主退出；不自动重启/强杀/全停。
- `unit_b3_fatal_notice_uses_existing_outlet` 用 claim/finish 记录器验证一次并发、later-subscribe、false/调度失败、静态文案及非阻塞安排，不实际弹框。真实 facade 的旧通知绑定仍须源码/编译证据，不能以 fake 通知当真机验证。

## 7. lease、单一 dispatcher 与终态前诊断

- BorderLease = token + Arc<manager> + 短锁本地结果 `{sequence, disposal_outcome, original_cause, cleanup_failure}`；无 HWND/GDI。只有成功 manager ack/权威 Destroyed 可以正面确认关闭，local copy 不成为第二清理权威。
- 每个 video hook：Pending→Aborting（Committed 不改）→释放 gate；有 lease 才 invalidate→锁外 dispose→锁外复制诊断→写 local sequence/result→返回（含 timeout/Fault），无 lease 则返回。不入 CommandsState，不 core stop，不持 gate 等待。
- 使用预期的**唯一 native fault dispatcher**，不增加第二 relay/通用事件队列。现有 fault receiver recv_timeout 名义 50ms；每轮在桌面锁外收 lease sequence 与一次 native snapshot，再序列化 reconcile，锁外发 owner stop 与完整 metadata 事件。不是第二健康采样/逐帧扫描，不保证 OS 硬时限。
- tests 直接调用同一 reconcile；终态 observer 必先 reconcile 未消费 lease 结果，再写终态，因此长 remux 能中间显示 closed/unavailable，立即终态也不丢诊断。
- 只用正面销毁证据关闭 exposure；序号/状态护栏拒绝旧 snapshot 覆盖较新 lease 结果。错误 sticky，不因随后销毁成功改成正常 closed。
- pending owner fault 标 Aborting；committed owner 拷 group handle、释放锁后 stop_video(Some(notice))；只停 owner。Core 首因仍从现有 arbiter 读取，不把 raw NativeError 填入未经脱敏的 notice detail；边框细节经既有出口脱敏独立展示。

冻结可构造 observation/terminal 接口如下；必要项均 pub(super)，GroupId 私有字段只从已提交路取得：

```rust
pub(super) struct LeaseObservation {
    pub(super) token: BorderToken,
    pub(super) sequence: u64,
    pub(super) observed_at: Instant,
    pub(super) disposal: Result<DisposeOutcome, BorderError>,
    pub(super) original_cause: Option<String>,
    pub(super) cleanup_failure: Option<String>,
}
pub(super) struct BorderObservations {
    pub(super) native: NativeSnapshot,
    pub(super) observed_at: Instant,
    pub(super) leases: Vec<LeaseObservation>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct GroupId(String);
pub(super) enum TerminalOutcome {
    Video(Result<route::Finalized, RouteError>),
    Audio(Result<route::AudioOnlyFinalized, RouteError>),
}
impl<O: PipelineOps> Desktop<O> {
    pub(super) fn collect_border_observations(
        &self, manager: &RegionBorderManager,
    ) -> BorderObservations;
    pub(super) fn reconcile_border_observations(
        &self, observations: BorderObservations, faults: &[BorderFault],
    ) -> Result<(), StartFailure>;
    pub(super) fn group_for_route(&self, route_id: &str) -> Option<GroupId>;
    pub(super) fn observe_terminal(
        &self, group: &GroupId, outcome: TerminalOutcome,
        notice: Option<StopNotice>, terminal_observed_at: Instant,
        observations: BorderObservations,
    ) -> Result<(), StartFailure>;
}
```

- collect 先短复制 lease 引用后释放 table，在桌面锁外读取 lease/manager；native observed_at 在取得 snapshot 后记录。reconcile 释放保护锁后执行提取的 owner-stop/发布动作（Hub cache 仍保留 §6 串行顺序）。
- observe_terminal 先消费观察再写终态；WaitTimeout 只使 monitor 继续，不当终态；种类/组不匹配是内部故障，不伪造成功。DTO 可用于区间/旧结果测试，但 hook/driver 必须真实执行已安装 FakePipeline hook + fake-backed manager，不只手工拼 DTO。

## 8. 区间、revision 与 wire projection

- route interval=request start→观察终态；exposure=show 调用前→观察到销毁确认，未知开放。插 pending、fault、late commit、terminal 时 reconcile，端点按保守相交；包括既终态/尚 pending，排除 audio，不加几何框架。
- 每个真实 slot 从 revision 1 起；展示状态/notice/diag/warning 实际变化才递增，重复事件幂等，终态不回 recording。错误/警告 sticky，不以较旧结果清除。
- RouteStateOut/EventOut 状态/错误/终态/新增 capture_warning 统一从更新后 slot 的完整投影构造；禁止用较旧函数参数拼终态覆盖独立错误/首因。Region rect 用 x/y/w/h，实际取偶/质量/fps/cursor 冻结；非区域省略。
- 新 capture_warning 是非终态诊断，不走 route_error；携带实际当前 state/完整 meta，允许已终态路更新警告但不改其终态。level/recovery 不强加路级 revision。
- UI 只改不可用标签/B20；保留原 46 行为、pending/revision/终态护栏和 B19 去重。Native/保留产物诊断在出口复用 redact_error_text(_known)/notice_out/path helper，不能泄漏 raw device/path。

## 9. service、现有调用方与退出

- CommandsState::new 只做现有 Rust 状态/Hub 构造，不增加 native/service/notification 线程（保留既有 Hub level-flush 线程）。首个录制请求才初始化单一 service，空 Send bootstrap 在 caller 创建、Native 第一次使用由既有 owner 绑定；无边框/audio 也用同一 global admission，但不额外查询边框 capability。初始化 Ready/Failed 以 OnceLock-style 保留，不在死线程/未知现场重建。
- dispatcher 持 Weak<Desktop>，避免 lifetime cycle；初始化失败/dispatcher spawn 失败不得启动 pipeline，并锁存失败。测试安装 FakeNative-backed manager，不改 WindowsBorderNative 增 test hook。
- start_routes/tray 同一路径；audio facade 调同一桌面 driver；stop_one/stop_all 提取动作后锁外失效/core stop；原视频 launch_group 旁路删除，音频正常共享注册纳入统一提交，不能遗留死入口。
- lib 解除 region_border 的 cfg(test) 排除，Builder 改 build/run；ExitRequested 先标 pending Aborting、失效 leases、锁外 Shutdown；Exit 幂等兜底。未初始化 service 不因退出创建。保留 CloseRequested 隐藏与原进程退出策略，不增加全部 core finalize 等待/强杀。
- monitor 绑定真实 generic PipelineOps wait/notice 与同一 observe_terminal；保留超时观察语义和基础设施故障的如实记录，不把观察失败假装成录制失败/已收尾。

## 10. 实施 DAG、写域和验证所有者

| 阶段 | 写域/依赖 | 验证所有者 |
|---|---|---|
| B3-1 Red | test-writer：新 `region_border/b3_tests.rs` + cfg(test) wiring（原 22 尾段不动）；固定 bridge/DTO/Admission 断言 | Native 测试作者：确认 Red 只因批准特性缺失，纯 std FakeNative/barrier，无 Win32 |
| B3-2 Red | test-writer：`commands` 新 B3 测试/批准的旧 DTO/fixture 补齐；必要 test-only wiring；不可写生产实现 | 桌面测试作者：同一 Desktop<FakePipeline>、非 Clone handles/真实 Hub、全部 16 AC（含 P2-AC1..5）所属子例；与 Native Red 不共享文件 |
| B3-1 Green | executor：仅 region_border policy bridge/owner-death/健康诊断 delta + 自有报告；native 后端/旧 tests 不动 | `--lib b3_` 所属模块；原 `--lib region_border::tests` 单次回归；报告 raw UTF8 日志与冻结完整性 |
| B3-2 Green | desktop owner：commands DTO/私有 seam/状态投影，然后在 B3-1 契约稳定后实现同一视频/audio driver、hook/fault/history | 所属新 B3 + affected commands tests；同文件禁止并行写 |
| B3-3 接线 | 同一 desktop owner：commands facade/monitor/lib lazy service/tray/退出；其他生产文件只读 | focused production check + 所属 commands/B3 tests；不实际启动 Tauri |
| B3 UI | 测试作者 Red 后 mechanical fixer：唯一标签/注释及批准的 B20；不改 CSS/视觉 | UI runner，保留 46 行为；设计判断仍归 designer |
| 汇合 | 父会话完整差异/未跟踪文件/基线核对与 API/使用文档同步 | 一次 fmt/workspace/必要前端总检查；随后另行安全时段 Tauri/L2，最终 acceptor |

- Red 前冻结本文接口与命名：SDD §5.1 的全部具名测试（包括 `unit_region_*`）放 b3_tests 路径，使 `cargo test -p screen-rec --lib b3_` 可选择；原 22 不混入新模块。
- Native Red 至少覆盖 fresh health、global gates/empty-token-death、fast invalidate、expired/full no healthy cancel、guard callback未执行；既有具名 `unit_b3_border_diagnostics_redacted_and_sticky` 的 native 所属子例必须驱动 periodic/system ProbeError，证明 raw 原因与 cleanup_failure 独立、销毁后保留，Desktop 所属子例再证脱敏/sticky。fresh-health 测试同时验证不重置 periodic anchor，允许生产 helper 的确定性调用/源码绑定核对，不为精确时钟加框架。
- Desktop Red 覆盖 driver 顺序/所有权/typed startup cleanupUnknown、全部视频 hook（混合无框/全无框/late/重复 false/commit 先胜）、pending stop-all/audio、hook continuation、窗口故障晚派发/区间、投影/脱敏/revision；fatal 的三个命名测试按 §6/6.1 执行真实生产路径，仅注入 panic 不另写算法。
- B3-AC16 / P2-AC1..5：`unit_b3_audio_nohandle_error_classifier_is_conservative` 五类及保守默认，`unit_b3_audio_start_error_without_handle_stays_unresolved` 同一 driver/重试阻断/无额外动作与脱敏，`unit_b3_audio_pre_call_rejection_has_no_product_latch`，并保留原 AC15/AC12 两测试。不能只测 bool 而不证明 RealPipeline 实际 Err 绑定。
- 缺 helper/fixture 自身不编译不算正确 Red；测试作者写完整测试支持，只允许特性接口缺失的错误。确认后的 Red 冻结；其他测试缺陷先分诊确认，Green 不改断言/屏障/跳过测试。
- 每条 lane 只跑自己 focused 检查并捕获实际命令/exit/stdout/stderr；不自跑全套/真实 Windows。第二次同假设失败或无进展交 watchdog，不自动追加；STOP/新权限再回用户。
- 新 actor delta 变化后不能复用旧 22 Green 当本次回归；Native 私有实现未动仍可复用其有限编译/源码证据，不能复用成运行证明。现有原型/矩阵/测试名不是执行结果。

## 11. 本门验收与后续限制

本计划 Rev1 和完整 PRD/SDD v3 必须交同一正式 reviewer 复审；cross-review 汇合、watchdog 下一 GO 后才派 Red。这是首轮四项阻断/F1 的一次集中文档修订，加上用户新批准的 B3-AC16，不重置旧预算。若第二次仍 NEEDS REVISION/出现新 blocker，按 watchdog STOP/REVISE 再咨询，不自动第三次补文或开 Red。

全部 16 AC / P2-AC1..5 的 REQ/命名测试映射以 SDD §5.1 及已批准补充提案为准，实施者须返回对应 raw evidence。CI 单元/fake/mock 绿不代表真实排除、指针像素、focus/穿透或 OS teardown 已通过。不得标 Implemented/生成替换安装包/关闭当前录屏应用；最终仍需安全期 L2、完整适用清单及 acceptor ACCEPTED。

## 12. SD-007-B3-3 scoped override（仅 Native Red fixture/readiness metadata）

- **授权范围**：用户 2026-11-12 明确选择“批准完整恢复提案（推荐）”。本节的唯一用途是把当前 Native B3 Red 夹具/readiness 元数据（尤其 §10 表 B3-1 Red 行）切换到 PRD v4 / SDD v4 的验证契约；不重开本计划 §2 四个 bridge 签名、§3 `PipelineOps`、§4 `Desktop` 接口、§5–§9 生产算法、native backend、旧 22、三个 pipeline 新增 API、依赖或旧 1/1 预算。原 Rev1 304 行生产契约 body 与 §10 生产 DAG 行不因本节改写；如生产 workflow 需要变更，另提计划，不在本节静默扩围。
- **权威**：PRD v4 §5 QG-1..8、SDD v4 §5.2 VREQ/§5.2.1–5.2.5、提案 `docs/reviews/007-b3-prd-sdd-tdd-recovery-proposal-2026-11-12.md` §1 表/§5 任务板。旧 v3 “GO 仅 Red”只作历史，不是本循环授权；PRD/SDD v4 正式复审+计划复核+watchdog 下一检查点通过前，不派 fixture writer、不运行 compile。
- **S1/S2**：SOURCE ONLY / PENDING；未满足不得关闭 Actor Green；不得伪造 root 或升级为 executable PASS。
- **跨链**：`docs/prd/007-region-recording-controls.md`、`specs/007-region-recording-controls.md`、本计划 §12 三者一致；冲突以 PRD/SDD v4 的规范/证据门为准并回退咨询，不自行发明生产修复。

| # | 当前 Native Red 循环阶段 | 所有者 | 写域/出口 |
|---|---|---|---|
| 0 | 用户批准本恢复提案 | 用户 | 已记录“批准完整恢复提案（推荐）”；仍须正式复审 |
| 1 | 同步 PRD/SDD v4 + 正式复审 | 父/同一 reviewer | 仅版本/QG/VREQ/§5.2/§7/§8；未 APPROVED 不进下一步 |
| 2 | 一次 fixture pass | 原 Red 作者（非 Green） | 仅 `b3_tests.rs`；8 名称不变；不跑 cargo |
| 3 | 独立 source/diff review（编译前） | 父+独立审查者 | 表/接口/observer/receipt/coverage 全读；不通过 STOP |
| 4 | 单次 compile-Red | Red 作者 | 仅批准缺失 API、0 tests；其他错误 STOP；不补丁/不重跑 |
| 5 | watchdog freeze | watchdog | GO 仅冻结 Red；compile Red 不当行为证据 |
| 6 | Actor Green | 不同执行者 | **future fresh gate/单独授权**；批准 bridge delta；S1/S2 源码门 |
| 7 | Desktop Red | Desktop writer | Actor Green 后；16 AC/P2 子例；不与 Green 同文件并行 |
| 8 | Desktop Green + facade/monitor/lib 接线 | Desktop owner | **future fresh gate/单独授权**；按 §10/287–288；完成后再全量 |
| 9 | UI 47 复用/必要重跑 | 父/UI runner | 未变复用；必要重跑不罚，记录命令/exit/哈希 |
| 10 | 全量套件（初始一次） | 父 | `fmt --check`、`test --workspace`、Node；初始一次，修复后必要复测允许 |
| 11 | 安全 L2 | 另行授权者 | 用户安全时段授权；不自动 app kill/安装/提交 |
| 12 | acceptor | @acceptor | ACCEPTED 后才 Implemented |

预算：旧 Native 1/1 **不重置**；本 fixture 授权只覆盖一次 pass + compile 前 source review + 单次 compile；Actor/Desktop Green 与真实运行不在本次授权；测试/生产/依赖/后端/旧22/UI 不动。
