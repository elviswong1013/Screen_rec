# SD-007-B3-3：PRD / SDD / TDD 恢复提案（DOC revision 3，Draft）

- 状态：**用户已批准完整提案；待 PRD/SDD v4 同步及正式复审，不直接授权测试执行或 Green。** 正式提案审查 APPROVED FOR USER PROPOSAL、watchdog DOC GO 的历史保留。
- 提案 ID：**SD-007-B3-3**；DOC revision 3，2026-11-12。
- 基线：`b3_tests.rs` `B94F3A7A374A8E49FA0A8656CB93A012C3E54A338C6AA0F8313FFEFC77CB634E`（1,743 行）；`region_border.rs` `C57D892E3F6D0602665514466B9B274123114F09BCC4BA969D6A2A81D8033909`。两者未在本提案中修改。
- 预算：旧 Native 测试修正 **1/1 已消耗，不重置**；watchdog 旧 **STOP** 仍有效。本 Draft **不授权任何测试**；新循环需另一次明确用户同意。
- 范围：仅本文件；获准后仅文档同步、一次 test-only fixture pass、compile 前 source review、单次 compile-Red。不改生产代码、旧 22、native 后端、三个 pipeline API、依赖、UI、L2、安装或用户产物。

## 0. 证据与授权边界

| 类别 | 事实 | 不冒称 |
|---|---|---|
| 已观察（记录） | 唯一 Cargo 命令 exit 101；42 errors = 1×E0432 + 41×E0599；0 tests ran；测试/根/旧22哈希 | 行为通过/失败；测试已运行 |
| 已观察（读取） | 1,743 行夹具顺序、`Drop` 静默 shutdown、`dispose_rx` 忽略、`proof_start` 晚于 spawn、`Empty` 用法、生产 cancel 不写 root | 运行时泄漏/hang |
| 源码推理 | 晚 guard 可能留下未确认 owner；晚 deadline 可能已耗预算 | 生产失败；已观察到超时 |
| 未运行 | build/test/真实 Windows/Tauri/WGC/L2/安装/提交 | 本提案不产生运行证据 |

**历史**：第一次正式审查对 919 行版判 **NEEDS REVISION（5 blockers）**；第二次对 revision 2 判 **NEEDS REVISION（3 blockers：A 时间顺序、B panic 分类、C 两队列场景）**。本版只修这三项，**pending re-review，不称 APPROVED**；F1 外部 observer/缺 finish、F2 自有 receiver/有界 settle、F5 Desktop Green DAG 已解决，本版保持不回退。

## 1. 权威状态 / 生命周期 / 事件顺序表

以下四表是规范性验证契约；VREQ、接口与 AC 均从这些表派生，不再在 prose 重复公式。

### 1.1 Runner 生命周期与 report 所有权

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

### 1.2 后台调用状态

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

### 1.3 截止/事件顺序：Admission 与 Fast/Prepare 分开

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

### 1.4 Panic 分类

| 触发 | 模式 | 行为 |
|---|---|---|
| `PlannedFixtureUnwind` marker，显式在 prepare/show、已注册后台 dispose、destroyEntered witness 之后抛出 | `ExpectPlannedUnwind` | 仅当 marker 类型匹配且 witness 已建立才消费；cleanup/report；测试按 report 判 |
| 普通 assert/precondition panic 或任何非 marker panic | 任意 | cleanup/report/打印后 `resume_unwind`；不得消费、不得 swallow |
| marker 在 witness 前/模式外抛出 | 任意 | 不消费；cleanup/report 后 resume/FAIL |
| Expect 模式无 marker | `ExpectPlannedUnwind` | cleanup/report 后 `MissingPlannedUnwind` FAIL |
| Normal 无 finish | `Normal` | cleanup/report 后 `MissingFinish` FAIL |
| owner-death | Normal | report Fault/unknown；仅已知子例 `expect_owner_death_unknown` |

无生产 panic recovery；无通用 catch 吞 panic；marker 只由 `fixture.planned_unwind_after_witness()` 在 witness 后调用。

## 2. 紧凑 test-only 接口（从表派生，不写伪实现）

仅 `#[cfg(test)] b3_tests.rs`；不进入生产构建，不新增生产 trait/依赖/时钟注入/第二 owner。若下列类型在真实 Rust 下不可构造（Send/生命周期/类型问题），返回 blocker 询问，不得改生产 seam。

```rust
struct FixtureObserver { report: Arc<Mutex<Option<Arc<CleanupReport>>>> }
enum RunExpectation { Normal, ExpectPlannedUnwind }
struct PlannedFixtureUnwind; // 私有标记，仅测试 module
enum HarnessFailure { MissingFinish, MissingPlannedUnwind }
struct FixtureOutcome { body_panicked: bool }
struct FixtureStartError { source: BorderError }

fn with_fixture(observer: &FixtureObserver, config: BorderConfig,
    expectation: RunExpectation,
    body: impl FnOnce(&mut B3Fixture) + std::panic::UnwindSafe)
    -> Result<FixtureOutcome, FixtureStartError>;
fn with_fixture_via_factory<F>(observer: &FixtureObserver, config: BorderConfig,
    expectation: RunExpectation, factory: F,
    body: impl FnOnce(&mut B3Fixture) + std::panic::UnwindSafe)
    -> Result<FixtureOutcome, FixtureStartError>
where F: FnOnce(&B3FakeHandle) -> Result<RegionBorderManager, BorderError>;

struct B3Fixture {
    fake: B3FakeHandle, mgr: Arc<RegionBorderManager>, calls: B3Calls,
    guard: Option<B3Guard>, report: Option<Arc<CleanupReport>>,
    witness_established: bool,
}
impl B3Fixture {
    fn fake(&self) -> &B3FakeHandle;
    fn mgr(&self) -> &Arc<RegionBorderManager>;
    fn calls(&self) -> &B3Calls;
    fn mark_witness_established(&mut self);
    fn planned_unwind_after_witness(&self) -> !; // assert witness; panic_any(PlannedFixtureUnwind)
    fn finish(&mut self) -> Arc<CleanupReport>;   // 显式、幂等、publish observer
}

struct B3Guard {
    fake: Option<B3FakeHandle>, mgr: Option<Arc<RegionBorderManager>>,
    calls: B3Calls, observer: FixtureObserver, config: BorderConfig, armed: bool,
}
impl B3Guard {
    fn install(fake: B3FakeHandle, mgr: Arc<RegionBorderManager>, calls: B3Calls,
        observer: FixtureObserver, config: BorderConfig) -> Self;
    fn cleanup(&mut self) -> Arc<CleanupReport>;
    // 顺序：fake 短锁恢复脚本/取六 gate → 解锁 → open → mgr.shutdown →
    // calls.settle_remaining(单个绝对 deadline)；mgr 缺失 => Fault/unknown，绝不 Ok。
}

struct CleanupReport {
    scripts_restored: bool, gates_removed: usize, gates_opened: usize,
    shutdown: Result<(), BorderError>, calls: CallSettlement, unknown: Vec<String>,
    ops_len_before: usize, ops_len_after: usize, window_count: usize,
}
impl CleanupReport { fn expect_clean(&self); fn expect_unknown(&self); fn expect_owner_death_unknown(&self); }

enum CallOutcome { Unit(Result<(), BorderError>),
    Dispose(Result<DisposeOutcome, BorderError>),
    Preflight(Result<NativeSnapshot, BorderError>) }
enum CallState { Pending, Completed, Taken, Missing }
struct TimedOutcome { entered_at: Instant, returned_at: Instant, outcome: CallOutcome }
struct CallSlot { label: &'static str, state: CallState, rx: Option<Receiver<TimedOutcome>>,
    entered_at: Option<Instant>, returned_at: Option<Instant>, missing_reason: Option<&'static str> }
struct CallSettlement { settled: Vec<(&'static str, TimedOutcome)>,
    missing: Vec<(&'static str, &'static str)>, send_failures: Vec<&'static str> }
enum CallWait { Settled(&'static str, TimedOutcome), Timeout, AllDisconnected }
#[derive(Clone, Default)]
struct B3Calls { slots: Arc<Mutex<Vec<CallSlot>>>, send_failures: Arc<Mutex<Vec<&'static str>>> }
impl B3Calls {
    fn new() -> Self;
    fn spawn_unit(&self, label: &'static str,
        call: impl FnOnce() -> Result<(), BorderError> + Send + 'static);
    fn spawn_dispose(&self, label: &'static str,
        call: impl FnOnce() -> Result<DisposeOutcome, BorderError> + Send + 'static);
    fn spawn_preflight(&self, label: &'static str,
        call: impl FnOnce() -> Result<NativeSnapshot, BorderError> + Send + 'static);
    fn register_controlled_receiver(&self, label: &'static str, rx: Receiver<TimedOutcome>);
    fn wait_one(&self, labels: &[&'static str], deadline: Instant) -> CallWait;
    fn settle_remaining(&self, cleanup_deadline: Instant) -> CallSettlement;
    fn pending(&self) -> usize;
    fn note_send_failure(&self, label: &'static str);
}

enum InvalidationTarget { T1, Queued, Loser }
struct InvalidationRecord { target: InvalidationTarget, at: Instant, elapsed: Duration }
struct DeadlineWitness { entry_lower_bound: Instant, budget: Duration,
    full_at: Option<Instant>, invalidations: Vec<InvalidationRecord> }
impl DeadlineWitness {
    fn new(budget: Duration) -> Self;
    fn deadline(&self) -> Instant;
    fn record_full(&mut self, at: Instant);
    fn record_invalidation(&mut self, target: InvalidationTarget, at: Instant, elapsed: Duration);
    fn admission_full_valid(&self) -> bool;
    fn fast_valid(&self) -> bool;
}
fn before_deadline(observed: Instant, deadline: Instant) -> bool { observed < deadline }
```

`admission_full_valid` 仅 `full_at < deadline`；`fast_valid` 还要求 `full_at` 存在且 `full_at < deadline`、三个 target 记录齐全、每条 `at > full_at && at < deadline && elapsed < 200ms`。`missing full`/`==`/晚于均 false。

## 3. PRD 拟议 v4（仅质量门，无产品变更）

### 3.1 版本头 before / after

**v3 原文（`docs/prd/...:3–9`；`...` 仅省略原 Approved/Change/Supplement 长句，同步时逐字保留）：**

```text
Status: Approved
Version: 3 (SD-007-B3-2)
Created: 2026-10-29
Updated: 2026-11-11
...
```

**拟议 v4（仅批准后同步）：**

```text
Status: Approved
Version: 4 (SD-007-B3-3)
Created: 2026-10-29
Updated: 2026-11-12
...
Change approval: 用户明确批准 SD-007-B3-3：PRD §5 QG-1..QG-8、SDD §5.2 VREQ-1..VREQ-9、TDD test-only owning-fixture 边界及一次新的 Native 测试循环。批准不开放产品实现、Green、真实桌面运行、安装或提交。
```

### 3.2 AC-1..AC-6 逐字保留

AC-1（6/12/20 Mbps、默认 hd、不改物理像素/帧率独立）、AC-2（边框开关、不激活/不抢前台/不拦截鼠标）、AC-3（清理确认/未知/阻止新录制/不假称已撤框）、AC-4（共享 cursor、不改桌面指针/鼠标）、AC-5（坐标/DPI/取偶/音频成簇/恢复/多路/后台无窗口修复/不新增依赖）、AC-6（实际调用 audio API 后 Err/无 handle 保守 unknown、调用前拒绝不制造 latch）全部不变；原文位置 `docs/prd/...:19–24`，diff 为空。

**冻结的产品不变项**：6/12/20 Mbps 与默认 hd；共享 `cfg-cursor`/`video.cursor`；边框默认关闭、不激活/不抢前台/不拦截鼠标；audio 实际调用后 Err/无 handle 保守 unknown；既有后台无窗口修复、不新增前台入口；无新依赖/Settings/manifest 迁移/产品 API。

### 3.3 §5 验证门 before / after（精确新增文本）

v3 原文（`:38–40`）：`技术规格经独立方案审核和用户批准后再实施；测试包含参数与契约、UI 交互、真实录制光标开关对照、边框可见且成品无框、焦点/鼠标穿透及生命周期。未运行的真机检查不得标记通过。`

拟议 v4 替换为：

```text
## 5. 验证门（v4 / SD-007-B3-3）

技术规格经独立方案审核和用户批准后再实施；测试包含参数与契约、UI 交互、真实录制光标开关对照、边框可见且成品无框、焦点/鼠标穿透及生命周期。未运行的真机检查不得标记通过。

产品验收仍以 §2 AC-1..AC-6 为准；以下质量门只约束证据，不新增/削弱产品行为：
- QG-1 行为证据：只有实际执行的具名测试/子例及 raw stdout/stderr/exit 记 PASS/FAIL；compile-red（0 tests）只记 compilation-red。
- QG-2 源码门：仅记 SOURCE PASS/FAIL/PENDING，必须读完整分支/调用链；不计 executable PASS。
- QG-3 修正权限：测试/夹具/证据缺陷须另提编号提案+用户批准；旧预算不因新提案自动重置；不得 skip/ignore/删除/弱化必需断言。
- QG-4 清理可观察：fixture 前建立外部 observer/runner；正常缺 finish 判 harness failure；展开只 cleanup/report，不二次 panic；无 manager 不得假 Ok；结果不得静默丢弃。
- QG-5 时序：entry lower bound 在首次相关 spawn 前；gate 关闭时记录全部 full-witness facts/full_at；严格 `<` deadline；Admission full 不 invalidate；Fast 需有效 full + 全部 t1/queued/loser invalidation 在 full 后、deadline 前且每项 <200ms；ready/Empty/固定 sleep 不单独作证。
- QG-6 证据隔离：Native fake、UI mock、真实 Windows/WGC/像素/焦点/安装分开；UI 47 不替代 Native；后端/旧22/三 API/依赖/图标冻结。
- QG-7 版本/回退：Draft→批准后同步；不删产物、不 reset、不自动重试、不把未运行项标通过；只回退 B3 delta。
- QG-8 产品不变项：6/12/20 Mbps/默认 hd；共享 cursor；边框默认关闭/不抢前台/不拦截鼠标；audio NoHandle 保守 unknown；后台无窗口修复；无新依赖/Settings/manifest 迁移/产品 API。
```

§6 追加 changelog：`v4 / 2026-11-12 / SD-007-B3-3：仅新增 QG-1..QG-8；AC-1..6 与上述产品不变项均不变；Draft 不提升 Implemented。`

## 4. SDD 拟议 v4（REQ/AC 不变，新增 VREQ）

### 4.1 版本头与不变范围

**v3 原文（`specs/...:3–11`；`...` 仅省略长句，同步时逐字保留）：**

```text
Status: Approved
Version: 3 (SD-007-B3-2)
Created: 2026-10-29
Updated: 2026-11-11
...
```

**拟议 v4（仅批准后同步）：**

```text
Status: Approved
Version: 4 (SD-007-B3-3)
Created: 2026-10-29
Updated: 2026-11-12
...
Change approval: 用户明确批准 SD-007-B3-3：新增 §5.2 VREQ-1..VREQ-9 与 S1/S2 源码证据边界；REQ-1..9、B3-AC1..16、§3 生产接口/失败语义/默认值不变。批准不开放产品实现/Green/真实运行。
```

REQ-1..9、B3-AC1..16、§3 生产接口/失败语义/默认值逐字不变（原文 `:21–29`、`:158–175`，diff 为空）。

### 4.2 新增 §5.2 VREQ-1..VREQ-9（精确拟议文本）

插入于 §5.1 之后、`## 6` 之前；§1.1–1.4 表随同插入为 §5.2.1–5.2.4：

```text
| ID | 映射 | 验证契约 |
|---|---|---|
| VREQ-1 | REQ-6/7/8；B3-AC3/7/14 | fixture 前建立外部 observer，runner 构造 fake/manager/guard；body 不得晚建 guard/持裸 manager；正常/展开都保留 report；8 个具名测试不增家族。 |
| VREQ-2 | REQ-6/7；B3-AC3/7 | 正常必须显式 finish；runner 检查 report 内容而非存在；缺 finish 判 MissingFinish FAIL；clean 需脚本恢复、gate 打开、shutdown Ok、无 missing/send-failure/unknown、历史/窗口符合。 |
| VREQ-3 | REQ-6/7/8；B3-AC3/7/8 | 普通 panic 只 cleanup/report 后 resume；仅 PlannedFixtureUnwind + witness 已建立才消费；缺 marker/缺 witness/普通 assert 不得消费；owner-death 仅已知子例显式 unknown；无生产 panic 恢复。 |
| VREQ-4 | REQ-6/7；B3-AC3/4 | fixture 从注册起拥有 Receiver；wait_one 返回 TimedOutcome（保留 entered/returned）；Completed/Taken/Missing 见 §1.2；register_controlled_receiver 仅 test-only；单绝对 cleanup deadline；API Err 为 Completed，timeout/disconnect/send-fail 为 Missing；不 clone DTO、不加生产 seam、不声称 OS 退出/强杀。 |
| VREQ-5 | REQ-6/7；B3-AC3/4 | 按 §1.3：L 在首次相关 spawn 前，D=L+B；gate 关闭记录 full facts/full_at；Admission 只验 full_at<D 且不 invalidate；Fast 验 full_at<D + t1/queued/loser 全部 invalidation 在 full 后、D 前、each<200ms；先时钟后 open/drain；缺 full/相等/晚于无效；2000ms 仅测试对齐，不决定生产配置。 |
| VREQ-6 | REQ-7；B3-AC10 | S1/S2 SOURCE ONLY：S1 不写 periodic anchor/不调 forced 周期入口；S2 保留已有 root、晚到 raw、独立 cleanup_failure、Destroyed 后历史；独立完整路径审阅，SOURCE PASS/FAIL/PENDING，当前 PENDING，不计 executable PASS。 |
| VREQ-7 | REQ-2/6/8；B3-AC2/3/5/10/11/14/15/16 | 冻结旧22/后端/三 pipeline API/依赖/图标/UI47；本轮只改 b3_tests.rs；8 名称不变；不升级证据。 |
| VREQ-8 | REQ-1..9；B3-AC1..16 | 不改产品语义/默认值/生产 API/时钟注入/依赖/Settings/manifest/恢复；VREQ 只约束测试；失败不得改写成产品变更。 |
| VREQ-9 | REQ-6/7；B3-AC3/5/8/15 | empty token 不绕过 closing/dead/pending；回调仅接受后执行；Missing 不假装完成；owner-death 记录 unknown；无 dummy token。 |
```

§7 追加第 8 项：

```text
8. SD-007-B3-3：用户批准 v4 的 VREQ/S1/S2 与 test-only fixture 边界后，才同步并进入一次新 Native 测试循环；Actor/Desktop Green/接线仍须 fresh gate 与单独授权；旧 1/1 不重置。
```

§8 追加 changelog：

```text
- v4 / 2026-11-12 / SD-007-B3-3：新增 §5.2 VREQ-1..9 与 §7 第 8 项；REQ/AC/§3/依赖不变；Draft 不提升 Implemented。
```

**S1/S2 限制（accepted before）**：两者均 **PENDING / SOURCE ONLY**；S1 只审阅 Admission 分支不写 anchor、不调 forced 周期入口；S2 只审阅已有 root + later raw 合并、独立 cleanup_failure 与 Destroyed 后历史。当前取消/invalidate/dispose 不写 root，公共路径不能制造 S2 前置（`region_border.rs:304–324、403–430、1159–1192、1313–1315`）；不得伪造 root、不得计 executable PASS、不得替代像素/运行证据；未满足不得关闭 Actor Green。

## 5. TDD 任务板、预算与写域

| # | 阶段 | 所有者 | 写域/出口 |
|---|---|---|---|
| 0 | 用户批准本 Draft | 用户 | 文档差异 + SD3-AC + 一次新测试循环；未批准暂停 |
| 1 | 同步 PRD/SDD v4 + 正式复审 | 父/同一 reviewer | 仅版本/QG/VREQ/§7/§8；未 APPROVED 不进下一步 |
| 2 | 一次 fixture pass | 原 Red 作者（非 Green） | 仅 `b3_tests.rs`；8 名称不变；不跑 cargo |
| 3 | 独立 source/diff review（编译前） | 父+独立审查者 | 表/接口/observer/receipt/coverage 全读；不通过 STOP |
| 4 | 单次 compile-Red | Red 作者 | 仅批准缺失 API、0 tests；其他错误 STOP；不补丁/不重跑 |
| 5 | watchdog freeze | watchdog | GO 仅冻结 Red；compile Red 不当行为证据 |
| 6 | Actor Green | 不同执行者 | 批准 bridge delta；S1/S2 源码门；future fresh gate |
| 7 | Desktop Red | Desktop writer | Actor Green 后；16 AC/P2 子例；不与 Green 同文件并行 |
| 8 | Desktop Green + facade/monitor/lib 接线 | Desktop owner | **未来 fresh gate 单独授权**；按计划 287–288；完成后再全量 |
| 9 | UI 47 复用/必要重跑 | 父/UI runner | 未变复用；必要重跑不罚，记录命令/exit/哈希 |
| 10 | 全量套件（初始一次） | 父 | `fmt --check`、`test --workspace`、Node；初始一次，修复后必要复测允许 |
| 11 | 安全 L2 | 另行授权者 | 用户安全时段授权；不自动 app kill/安装/提交 |
| 12 | acceptor | @acceptor | ACCEPTED 后才 Implemented |

| 预算/STOP | 规则 |
|---|---|
| 旧 Native 修正 | **1/1 已消耗，不重置**；本 Draft 不授权测试 |
| 新循环 | 一次明确用户同意；文档 + 一次 fixture + source review + 单次 compile；无自动第二 writer |
| STOP | 同类 harness 缺陷、S1/S2 前提缺口、批准外编译错误/非 0 tests、skip/删除、证据升级、生产 API/依赖/后端/旧22/运行/安装/提交 |

写域：本循环只 `b3_tests.rs`；旧22/后端/三 API/依赖/UI/L2/用户产物只读。UI 47 未变可复用；必要重跑允许。

**8 个名称不变**：`unit_b3_preflight_rejects_before_create`、`unit_b3_admission_forces_fresh_health`、`unit_b3_admission_blocks_all_start_paths`、`unit_b3_empty_token_commit_owner_death_linearized`、`unit_b3_preflight_timeout_does_not_cancel_healthy_routes`、`unit_b3_fast_invalidate_does_not_wait`、`unit_b3_native_invalidation_precedes_dispatch_commit`、`unit_b3_border_diagnostics_redacted_and_sticky`。

测试变更：保留 R1–R6/TC-1..7、A–G 子例、DTO/排序/source_token、空 token/owner-death、native invalidate 先于 commit、诊断历史；改变仅 fixture/runner/observer/receipt/deadline/panic 分类；**不删除必需覆盖**；不新增 `#[test]` 家族，新增子例均在现有 8 个测试内。

## 6. 编号 GWT 验收矩阵（SD3-AC-01..18）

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
| SD3-AC-13 | 后端/旧22/三 API/依赖/UI/8 名称冻结 | 8；VREQ7 | 冻结表 §7.3 | 文件/哈希 | 无批准变化 STOP |
| SD3-AC-14 | compile-Red 只称当前 42 缺失 API/0 tests（计数不固定），不称行为；factory Err 只证构造 | VREQ1/8 | correction §4 + constructor | 文档/编译 | 行为/OS spawn 宣称 FAIL |
| SD3-AC-15 | 空 token 不绕过 closing/dead/pending；回调不执行；无 dummy token | 6/7；VREQ9 | empty-token A、admission | 运行 | 绕过 FAIL |
| SD3-AC-16 | S1/S2 SOURCE PASS/FAIL/PENDING，不计 executable；S2 无公共 root 制造 | 7；VREQ6 | S1/S2 | SOURCE | 升级行为通过 FAIL |
| SD3-AC-17 | UI 47 未变复用；UI 变更或必要重跑则跑既有 Node；必要重跑不罚 | 9；VREQ7 | UI green 记录 | 证据 | 把必要重跑当违规 FAIL |
| SD3-AC-18 | 全 writer+Desktop Green 汇合；初始一次 fmt/workspace/UI；修复后必要复测允许；L2 另行授权；acceptor 后才 Implemented | 1–9；VREQ7/8 | §7 命令 | 运行 | 未跑标通过/禁止复测 FAIL |

## 7. 边界、风险、替代、验证与冻结

### 7.1 边界

| 类别 | 处理 |
|---|---|
| 错误 | factory Err/脚本 Err/shutdown Err/断连/缺失/send-fail：report/unknown/Missing；不假完成/不假 Ok |
| 空/极值 | 空 token 不绕 global；Empty 不是证明；负原点/odd/容量 1 保留既有断言；不新增平台合同 |
| 顺序 | observer→fixture；guard 先于故障；gate 关闭时 full facts/full_at；时钟通过后 open/drain；commit/invalidate 先后 |
| 并发/调度 | owner 阻塞、两候选、held/dropped sender、in-flight probe；动态 loser；不钉 winner；2000ms 测试预算非硬实时 |
| 性能 | 单绝对 drain deadline；bounded shutdown；不忙等；不强制 kill；不声称 OS 线程已退出 |
| 兼容/回滚 | 不改 Settings/manifest/恢复；不 reset/删录制；只回退 B3 delta；归档保留 |
| 范围外 | 生产 API/依赖/后端/真实桌面/安装/提交/L2 未授权/测试家族增长 |

### 7.2 风险与替代

| 风险 | 缓解 |
|---|---|
| runner/observer 改变覆盖 | 8 名称/子例逐项对照；编译前独立 source/diff review |
| receipt 泄漏/假完成 | fixture 自有 receiver；TimedOutcome；Completed/Taken/Missing 表；send-fail 诊断 |
| 时序仍受调度 | L 在首次 spawn 前；D=L+B；gate 关闭记录 full；严格 `<`；错过 FAIL/BLOCKED |
| owner-death 误报 clean | 仅已知子例 unknown；report Fault/unknown |
| S1/S2 无行为证据 | SOURCE ONLY/PENDING；独立完整路径审阅；Green 不关闭 |

| 方案 | 成本/风险 | 结论 |
|---|---|---|
| A 推荐 | 中/中；表驱动 runner+observer+receipt+deadline | 推荐，直接消根因 |
| B 局部补 guard | 低/高；同类缺陷复发 | 拒绝 |
| C 暂停 | 无/低；Native/Desktop 阻塞 | 有效备选 |
| D 生产 seam/时钟注入 | 高/高；越权 | 拒绝 |

### 7.3 验证命令、Red 判定、冻结

| 阶段 | 命令/预期 |
|---|---|
| compile-Red | `cargo test -p screen-rec --lib region_border::b3_tests`：exit 101；仅批准缺失 `NativeSnapshot`/`NativeTokenSnapshot`/4 bridge；0 tests；计数不固定；其他错误 STOP |
| Actor Green | 同命令：8 项通过（未来） |
| 旧 22 | `cargo test -p screen-rec --lib region_border::tests`：22 passed；后缀 `6FB2D16C…149102A` 不变 |
| UI | `node tests/ui/region_controls.test.cjs`：未变复用 47 PASS；必要重跑同预期 |
| 全量 | `cargo fmt --all -- --check`；`cargo test --workspace`：初始一次，修复后必要复测允许；L2 按既有 ignored 门 |
| 安全 L2 | 既有 ignored/L2 入口，用户安全时段另行授权；不自动 app kill/安装/提交 |

冻结：`b3_tests` B94F…CB634E；root C57D…D8033909；旧22 6FB2…149102A；backend BA506…19D4；根 Cargo 6A8B…E745D；src-tauri Cargo B72E…78E7F；Cargo.lock 734D…83C0C；图标 7A75…D208D；lib 1932…44F9A；commands 0BD1…F2DEA；UI app FA33…C398；UI 测试 8FB8…1706A；L2 135C…2E791CB。未复算，批准后父会话复核。

证据：raw UTF-8 stdout/stderr/exit；归档测试/diff/command/run-metadata/integrity；observer report + failure stderr；不覆盖旧候选/日志；本文件写入后完整读回。

### 7.4 本文件自身的验证

仅写本文件；未运行 build/test/runtime/依赖/提交；已完整读回行数、章节、引用、命令、哈希。父会话负责全量复核、正式复审、watchdog 检查点与用户批准。

## 8. 审批范围与当前状态

| 请求批准 | 不包含 |
|---|---|
| PRD v4 仅 QG-1..8；SDD v4 仅 §5.2 VREQ/S1/S2、§7 第8项、§8 changelog；一次 test-only fixture pass + source review + 单次 compile | 旧 1/1 重置；Actor/Desktop Green；生产实现；真实运行；依赖/安装/提交；自动第二 writer |

**精确待用户问题**：

```text
是否批准 SD-007-B3-3 DOC revision 3：
（1）PRD v4 仅新增 §5 QG-1..8，AC-1..6 不变；
（2）SDD v4 仅新增 §5.2 VREQ-1..9/S1/S2，REQ/AC/§3 不变；
（3）按 §5 任务板进行一次 test-only fixture 修正（SD3-AC-01..18）与单次 compile-Red，旧 Native 1/1 不重置；
（4）接受 compile Red、S1/S2 源码门、UI 47 分别记账；
（5）review 仍发现同类缺陷/前提缺口/批准外编译错误即 STOP，不自动补丁/不追加预算；
（6）Actor Green、Desktop Green/接线仍须 fresh watchdog gate、独立审阅和单独授权。
```

当前：**Human approval PENDING；DOC revision 3 已获 APPROVED FOR USER PROPOSAL + watchdog DOC GO；不是人类批准或功能验收；Actor/Desktop Green 未开放；S1/S2 PENDING SOURCE ONLY；本提案不授权测试。**

下一步（仅文档就绪后）：父会话全量读取/复核 → 同一正式 reviewer 复审 → 同一 watchdog 下一检查点 → 再向用户提出精确批准问题；未通过不得派 fixture writer 或运行 compile。

## 附录 A. 两次正式审查历史（摘要）

| 审查 | 结论 | 处置 |
|---|---|---|
| 第 1 次（919 行版 + 1,743 行测试） | NEEDS REVISION：5 blockers（F1 report lifetime、F2 receiver ownership、F3 deadline、F4 真实 GWT、F5 DAG） | revision 2 解决 F1/F2/F5，F4 部分；未 APPROVED |
| 第 2 次（revision 2） | NEEDS REVISION：3 blockers（A 时间顺序、B panic 分类、C 两队列场景） | 本 revision 3 按 §1.1–1.4 表修正；F1/F2/F5 保持不回退 |
| 本次 | **pending re-review + watchdog** | 不称 APPROVED；不授权新测试循环；旧 1/1 STOP 不变 |

| 第二次 blocker | 本 revision 3 处置 |
|---|---|
| A 时间顺序 | §1.3 表：L 在首次相关 spawn 前；D=L+B；gate 关闭时记录所有 full facts/full_at；Admission 只验 full_at<D 不 invalidate；Fast 在 full 后对 t1/queued/loser 全部记录，strict<D 且 each<200ms，之后才 open/drain；helper 含 before/equal/after + missing full。 |
| B panic 分类 | §1.4：仅 `PlannedFixtureUnwind` + witness 已建立才消费；普通 assert/unexpected 一律 cleanup/report 后 resume；缺 marker/missing finish fail；owner-death 仅已知子例 unknown；新增 D unexpected-panic / missing-marker 子例。 |
| C 两队列场景 | §1.3：Admission 用 TWO preflight、global false、token 不变；Fast 用 TWO prepare、允许 pending/new token、不要求 global false/不变，loser 预期 CancelRequested/PendingCleanup（生产 1080–1100/1313–1314），shared L 覆盖 t1/t2/t3；不改生产 cancel。 |

F1/F2/F5 已由 revision 2 解决并在本版保持：外部 observer/缺 finish、fixture 自有 receiver/有界 settle、Desktop Green DAG。历史原稿由父会话按需归档；本文件不新建/删除其他路径。本附录不替代正式复审。

## 附录 B. Rev3 审查闭合（仅状态记录，不改正文契约）

- 同一正式 reviewer 完读 442 行，返回 **APPROVED FOR USER PROPOSAL**，A/B/C 全闭合，F1/F2/F5 无回退，无剩余必改项；未运行编译/测试。
- 同一 watchdog 返回 **DOC GO**，关闭文档 WARN，仅允许展示提案/请求用户批准；Native TEST STOP 1/1 保持，不授权测试或实现。
- 审阅原稿 SHA256 `DC9C1F79321855D551BE6C05A8D9BE11706596FA8D1B058B53F91B003CCA3435`，父会话归档 `screenrec-007-b3-recovery-reviewed-20261112/proposal-rev3-reviewed.md`。本次仅更新状态及本记录；正文差异、验收、边界与预算不变。
- Council 的限定多数批准属于此前 v3/Rev1，GLM 当时额度缺席；本恢复提案没有新的 Council 裁决，不移用旧意见冒称三席通过。
- 用户批准的是完整提案及后续门禁流程；须先同步 PRD/SDD v4 并正式复审通过，才可启动一次新 fixture pass。不得把批准答复直接当测试/代码/运行时执行许可。

## 附录 C. 人类批准记录

- 精确问题：是否批准 SD-007-B3-3 DOC revision 3 的完整 PRD v4 QG-1～8、SDD VREQ-1～9及权威状态/事件顺序表、SD3-AC-01～18、TDD顺序与边界？批准后先同步PRD/SDD并正式复审，通过后才可进入一次新的test-only夹具修订及单次compile-Red；保留旧1/1 STOP及S1/S2源码证据限制，出现剩余缺陷即停止，不直接授权Green、生产代码或真实运行。
- 用户明确选择：**“批准完整恢复提案（推荐）”**。
- 批准后、同步前归档：`screenrec-007-b3-v4-approved-20261112-185133`，保存当前提案、v3 文档、测试/源码及 manifest；旧 STOP 不抹除，新周期不复用旧额度。
- 本附录使上文 Draft/待批准说明成为批准前历史；权威正文、验收与边界不改。当前仅进入文档同步/正式复审，测试和 Green 仍待后续门。
