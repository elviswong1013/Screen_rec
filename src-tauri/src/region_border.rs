//! 007 范围边框原生策略/协议层（REQ-4/5/6/7，specs/007 §3.2/§3.3）—— TDD-B2
//! 重开检查点的一次内聚生命周期实现（转换驱动；非功能验收）。
//!
//! 本模块实现 `#[cfg(test)]` 测试模块钉住的策略/协议面：值类型、`BorderNative`
//! 可控适配器契约（9 方法）、`RegionBorderManager`（单一拥有原生线程 + 有界命令
//! 队列 + 统一 token 登记仲裁 + 健康复查/故障通道）。生命周期一致性由下列不变量
//! 共同保证（详见 `docs/reviews/007-b2-restart-transition-plan-2026-11-11.md`）：
//! - **registry 是唯一生命周期权威**：私有记录保存在途阶段/入场绝对截止/原始失败
//!   原因/最近清理失败；owner-local live 表只保存原生窗口资源，不构成第二套阶段
//!   协议。成功创建后立即登记，销毁失败不移除登记；
//! - **失效先于阻塞清理**：任意失败/取消/健康失效/拥有线程死亡先在短临界区原子
//!   失效 token 并保留原始原因，之后才调用可能阻塞的原生清理；此时对外状态必须是
//!   `PendingCleanup`，不得仍为 `Shown`/`Prepared`；
//! - **单一原子提交仲裁** [`commit_if_current`]：期望相位一致 + 未取消 + 未关闭 +
//!   未死亡 + 期限内 → 原子提交；取消/陈旧期望/过期成功一律拒绝（迟到完成不复活）。
//!   真实 prepare/show 成功路径共用；原生 Err 绝不在成功提交之前被吞掉；
//! - **每个原生阶段前复查**（`query_build`/DWM/健康等可能阻塞的调用返回后，下一次
//!   create/show/config 之前）：只检查本 token 的取消/相位/死亡/关闭/截止，不因
//!   无关 token 的未决清理而中止已在飞行的操作（全局未决门槛只在公共入场与 owner
//!   执行排队命令的起点生效）；
//! - **唯一拥有线程清理路径**：失败、确认超时回滚、dispose、健康撤框、关闭收敛
//!   全部经同一函数——销毁成功（或拥有线程确认无窗口且不可能迟到创建）才
//!   `Destroyed`；销毁失败保留窗口登记 + `PendingCleanup` + 独立清理失败诊断，
//!   按有界节奏重试；清理成功**不抹去**历史诊断；
//! - **入场绝对截止**覆盖投递与回执两段：非阻塞 `try_send`（队列满/断开 → 失效
//!   已受理操作并明确失败）；`wait_reply` 在收取前后都判断剩余预算，过期成功一律
//!   失效 token 并报错；
//! - **关闭/Drop 经同一登记**（不经命令队列、无第二队列/回收线程）：失效全部
//!   未完成 token；shutdown 只在全部确认清理后 `Ok`，未确认保留未决并如实报错；
//!   Drop 只请求关闭，不 join/不等待原生确认，拥有线程观察 closing 后清理全部
//!   资源并退出；
//! - **公平工作轮**：每轮先取消/关闭收敛 + 系统唤醒 + 到期健康复查，再至多处理
//!   1 条普通命令（排队负载不得饿死维护；新 show 不重置既有窗口的周期健康截止）；
//!   健康失效 → 统一清理尝试 → 恰一次故障通知（销毁失败也送达、不自动修复）；
//! - **拥有线程死亡**：先失效全部未决登记（status 不再 `Shown`），再发布 dead 并
//!   唤醒全部等待者，最后经既有故障通道按 token 报告；清理未知不伪称 `Destroyed`；
//!   锁毒化以容错读取处理，不在死亡回调中递归 panic；不得在非拥有线程调用原生；
//! - 能力门槛全部在可见前（build ≥19041 / DWM / affinity 精确 0x11 回读）；固定
//!   WS_POPUP + 五扩展样式精确组合 + 空心 1–2 物理像素 + 矩形逐字段透传；
//! - `Send + Sync` 由 channel/atomic/Mutex 组合达成（无 `unsafe impl`）。
//!
//! **实现边界**：本轮在同一模块追加了 `#[cfg(windows)]` 私有真实 Windows 适配器
//! （HWND/GDI/UpdateLayeredWindow/消息泵/affinity）。本轮只有编译/链接证据；窗口、
//! WGC 像素/焦点/穿透/真实排除仍未运行验收，B3 接线未做，策略测试仍用 fake 驱动。

use std::collections::HashMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender, TrySendError};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

// ─────────────────── §3.2 固定策略值（与测试夹具各自独立钉值） ───────────────────

/// WS_POPUP（固定顶层弹出窗口；无边框样式/无任务栏按钮）。
const BORDER_WINDOW_STYLE: u32 = 0x8000_0000;
/// LAYERED|TRANSPARENT|NOACTIVATE|TOOLWINDOW|TOPMOST 的精确组合（不多不少）。
const BORDER_WINDOW_EX_STYLES: u32 = 0x0808_00A8;
/// GetWindowDisplayAffinity 必须成功且精确等于该值（WDA_EXCLUDEFROMCAPTURE）。
const WDA_EXCLUDEFROMCAPTURE: u32 = 0x0000_0011;
/// 最低支持的 Windows build（10 2004 之前无 WDA_EXCLUDEFROMCAPTURE）。
const MIN_SUPPORTED_BUILD: u32 = 19041;
/// 空心边框厚度（1–2 物理像素；固定细边框，设计师方向取 2）。
const BORDER_PX: u8 = 2;
/// 拥有线程空闲等待切片（短有界轮询：系统消息经适配器即时打断，Timer 不计健康节奏）。
const POLL_SLICE: Duration = Duration::from_millis(10);
/// 统一清理路径的失败重试节奏（有界、非忙等；首个尝试在失败路径内即时执行）。
const CLEANUP_RETRY: Duration = Duration::from_millis(25);

// ─────────────────── 值类型（测试即契约） ───────────────────

/// 物理像素矩形（逐字段透传核心最终取偶矩形；负原点合法）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct PhysicalRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// 边框归属令牌（私有字段；只能由 [`RegionBorderManager::new_token`] 单调分配）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BorderToken(u64);

/// 不透明原生窗口凭证（跨线程不透明；资源归拥有线程所有，子模块可构造）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NativeWindow(u64);

#[cfg(test)]
impl NativeWindow {
    #[allow(dead_code)]
    pub(crate) fn for_test(id: u64) -> Self {
        Self(id)
    }
}

/// 适配器操作失败（原始文本；错误码映射在命令层接线时完成）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NativeError(pub String);

/// `create_hidden_border` 的完整策略载荷（固定策略由管理器生成，调用方不可定制）。
#[derive(Clone, Debug)]
pub struct BorderWindowSpec {
    #[allow(dead_code)]
    pub token: BorderToken,
    pub rect: PhysicalRect,
    /// 必须 == 0x8000_0000（WS_POPUP）。
    pub style: u32,
    /// 必须 == 0x0808_00A8（五扩展样式精确组合）。
    pub ex_styles: u32,
    /// 1..=2（物理像素）。
    pub border_px: u8,
    /// true（透明内部，无填充/文字/动画）。
    pub hollow: bool,
}

/// 健康快照（§3.2 五方面载体；由适配器在拥有线程内采样）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BorderHealth {
    pub window_alive: bool,
    pub styles_match: bool,
    pub rect: PhysicalRect,
    pub dwm_enabled: bool,
    pub affinity: u32,
}

/// 即时复查触发系统消息（WM_DWMCOMPOSITIONCHANGED / WM_DISPLAYCHANGE / WM_DPICHANGED）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemEvent {
    DwmCompositionChanged,
    DisplayChange,
    DpiChanged,
}

/// 拥有线程唤醒源（适配器消息循环的等待结果）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NativeWake {
    Timer,
    System(SystemEvent),
}

// ─────────────────── 可控适配器契约（§3.2；fake 与未来生产实现共用） ───────────────────

/// 可控原生适配器契约：测试 fake 与真实 Windows 实现（另行独立 Red/Green，本模块
/// 显式未实现）共用同一契约；全部方法只在拥有线程内被调用。
pub trait BorderNative: Send + 'static {
    /// RtlGetVersion；≥19041 才可用（能力门槛）。
    fn query_build(&mut self) -> Result<u32, NativeError>;
    /// DwmIsCompositionEnabled（能力门槛 + 健康方面）。
    fn is_composition_enabled(&mut self) -> Result<bool, NativeError>;
    /// 创建隐藏边框窗口（WS_POPUP + 精确扩展样式 + 空心 1–2px + 指定物理矩形）。
    fn create_hidden_border(
        &mut self,
        spec: &BorderWindowSpec,
    ) -> Result<NativeWindow, NativeError>;
    /// SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)。
    fn set_exclusion(&mut self, window: NativeWindow) -> Result<(), NativeError>;
    /// GetWindowDisplayAffinity 回读（必须精确 0x11）。
    fn get_exclusion(&mut self, window: NativeWindow) -> Result<u32, NativeError>;
    /// SW_SHOWNOACTIVATE/SWP_NOACTIVATE（契约内不存在任何激活/前台 API）。
    fn show_no_activate(&mut self, window: NativeWindow) -> Result<(), NativeError>;
    /// 销毁窗口。
    fn destroy(&mut self, window: NativeWindow) -> Result<(), NativeError>;
    /// 健康快照（五方面采样）。
    fn health_snapshot(&mut self, window: NativeWindow) -> Result<BorderHealth, NativeError>;
    /// 等待唤醒（WM_TIMER / 系统消息）；系统消息可即时打断。
    fn wait_wakeup(&mut self, max_wait: Duration) -> NativeWake;
}

// ─────────────────── 错误/状态/故障/配置 ───────────────────

/// 边框命令/协议错误（`Unavailable`/`Fault` 与命令层错误码的映射在 B3 接线完成）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BorderError {
    /// ↔ E_REGION_BORDER_UNAVAILABLE（能力/创建/配置/显示失败）。
    Unavailable(String),
    /// prepare/show 确认超时（默认 2s；取消+回滚，不伪报成功）。
    ConfirmTimeout(BorderToken),
    /// 销毁/清理未确认（不得伪报成功；未确认前阻止新录制）。
    CleanupPending(BorderToken),
    /// 拥有线程/通道失效；shutdown 后的新命令。
    Fault(String),
    /// 未知/迟到/已销毁 token。
    InvalidToken(BorderToken),
}

/// dispose 结果（幂等语义）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DisposeOutcome {
    Destroyed,
    AlreadyDestroyed,
}

/// REQ-7 权威边框状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BorderStatus {
    Unknown,
    Prepared,
    Shown,
    PendingCleanup,
    Destroyed,
}

/// 健康失效方面（↔ E_REGION_BORDER_LOST 诊断分类）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HealthAspect {
    DwmDisabled,
    StylesMismatch,
    GeometryMismatch,
    AffinityMismatch,
    WindowGone,
    ProbeError,
}

/// 健康故障事件（归属所属 token；经 [`RegionBorderManager::take_fault_receiver`] 分发）。
#[derive(Clone, Debug)]
pub struct BorderFault {
    pub token: BorderToken,
    pub aspect: HealthAspect,
}

/// 管理器配置（`Default`：确认 2s / 清理等待 2s / 健康 250ms / 队列 16）。
#[derive(Clone, Copy, Debug)]
pub struct BorderConfig {
    pub confirm_timeout: Duration,
    pub disposal_timeout: Duration,
    pub health_interval: Duration,
    pub queue_capacity: usize,
}

impl Default for BorderConfig {
    fn default() -> Self {
        Self {
            confirm_timeout: Duration::from_secs(2),
            disposal_timeout: Duration::from_secs(2),
            health_interval: Duration::from_millis(250),
            queue_capacity: 16,
        }
    }
}

// ─────────────────── B3 policy bridge 只读 DTO（不持有资源；不是提交许可） ───────────────────

/// 管理器只读快照：同一 registry 锁内取得全局门与全部 token 诊断，按 token 排序。
#[derive(Clone, Debug)]
pub(crate) struct NativeSnapshot {
    pub dead: bool,
    #[allow(dead_code)]
    pub closing: bool,
    #[allow(dead_code)]
    pub pending_cleanup: bool,
    pub tokens: Vec<NativeTokenSnapshot>,
}

/// 单个 token 的只读快照；`source_token` 为稳定不透明串（不由 Debug/HWND 派生）。
#[derive(Clone, Debug)]
pub(crate) struct NativeTokenSnapshot {
    pub token: BorderToken,
    #[allow(dead_code)]
    pub source_token: String,
    #[allow(dead_code)]
    pub status: BorderStatus,
    pub original_cause: Option<String>,
    pub cleanup_failure: Option<String>,
}

// ─────────────────── 管理器内部状态（channel/atomic/Mutex；无 unsafe impl） ───────────────────

/// token 生命周期（管理器内部视图；`CancelRequested` 对外呈现为 `PendingCleanup`，
/// `Showing` 对外呈现为 `Prepared`——仍隐藏、未权威可见）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TokenState {
    /// 已受理、在途准备（入口原子预留；提交经 [`commit_if_current`]）。
    Preparing,
    /// 已受理、在途显示（入口原子预留；仍隐藏）。
    Showing,
    Prepared,
    Shown,
    /// 已原子失效：排队命令跳过、迟到完成回滚；清理确认后 → `Destroyed`。
    CancelRequested,
    Destroyed,
}

/// 统一 token 登记记录（私有）：在途阶段 + 入场截止 + 原始失败原因 + 最近清理失败。
/// 未决语义由记录派生——不存在可漂移的分离计数器。
#[derive(Clone, Debug)]
struct TokenEntry {
    state: TokenState,
    /// 入场绝对截止（覆盖投递 + 回执；提交仲裁用它拒绝过期成功）。
    deadline: Option<Instant>,
    /// 原始失败诊断（prepare/show 原生失败；独立于清理结果保留）。
    original_cause: Option<String>,
    /// 最近一次清理失败诊断（销毁未确认时保留；收敛后仍保留为历史诊断）。
    cleanup_failure: Option<String>,
}

/// 经有界队列送拥有线程的命令（携带入场绝对截止；回执经独立通道返回调用方）。
enum Command {
    Prepare {
        token: BorderToken,
        rect: PhysicalRect,
        reply: Sender<Result<(), BorderError>>,
        deadline: Instant,
    },
    Show {
        token: BorderToken,
        reply: Sender<Result<(), BorderError>>,
        deadline: Instant,
    },
    Admission {
        deadline: Instant,
        reply: Sender<Result<NativeSnapshot, BorderError>>,
    },
}

/// 锁内可变状态（临界区短：适配器调用/等待一律不在持锁时进行）。
struct Inner {
    tokens: HashMap<u64, TokenEntry>,
    fault_tx: Option<Sender<BorderFault>>,
    fault_rx: Option<Receiver<BorderFault>>,
    /// 关闭已请求（shutdown/Drop 经同一登记）：失效全部未完成 token；拥有线程确认
    /// 全部清理后置 `shutdown_done` 并退出。此后新命令一律 Fault。
    closing: bool,
    shutdown_done: bool,
}

impl Inner {
    /// 未决清理由登记记录派生（`CancelRequested` 阶段存在即未决现场）。
    fn has_pending_cleanup(&self) -> bool {
        self.tokens
            .values()
            .any(|e| e.state == TokenState::CancelRequested)
    }

    fn all_destroyed(&self) -> bool {
        self.tokens
            .values()
            .all(|e| e.state == TokenState::Destroyed)
    }

    /// 原子失效登记（未知 token 视为仅预留；已销毁不动）。
    fn invalidate(&mut self, token_u64: u64) {
        match self.tokens.get_mut(&token_u64) {
            Some(entry) => {
                if entry.state != TokenState::Destroyed {
                    entry.state = TokenState::CancelRequested;
                }
            }
            None => {
                self.tokens.insert(
                    token_u64,
                    TokenEntry {
                        state: TokenState::CancelRequested,
                        deadline: None,
                        original_cause: None,
                        cleanup_failure: None,
                    },
                );
            }
        }
    }
}

/// 对外状态投影（在途 `Preparing` 呈现 `Unknown`；在途 `Showing` 呈现 `Prepared`）。
fn token_status(state: TokenState) -> BorderStatus {
    match state {
        TokenState::Preparing => BorderStatus::Unknown,
        TokenState::Showing | TokenState::Prepared => BorderStatus::Prepared,
        TokenState::Shown => BorderStatus::Shown,
        TokenState::CancelRequested => BorderStatus::PendingCleanup,
        TokenState::Destroyed => BorderStatus::Destroyed,
    }
}

/// 锁内一致快照：按 token 数值排序；source_token 为固定格式不透明串。
fn native_snapshot_locked(st: &Inner, dead: bool) -> NativeSnapshot {
    let mut tokens: Vec<NativeTokenSnapshot> = st
        .tokens
        .iter()
        .map(|(token_u64, entry)| NativeTokenSnapshot {
            token: BorderToken(*token_u64),
            source_token: format!("border-{token_u64:016x}"),
            status: token_status(entry.state),
            original_cause: entry.original_cause.clone(),
            cleanup_failure: entry.cleanup_failure.clone(),
        })
        .collect();
    tokens.sort_by_key(|entry| entry.token.0);
    NativeSnapshot {
        dead,
        closing: st.closing,
        pending_cleanup: st.has_pending_cleanup(),
        tokens,
    }
}

/// 跨线程共享管理器核心（`Mutex`/`Condvar`/原子/通道组合达成 Send+Sync；本机
/// Rust 1.99 起 `SyncSender: Sync`，直接共享——无发送锁、无反向锁序）。
struct Shared {
    inner: Mutex<Inner>,
    state_changed: Condvar,
    cmd_tx: SyncSender<Command>,
    next_token: AtomicU64,
    dead: AtomicBool,
    config: BorderConfig,
}

impl Shared {
    /// 状态锁获取：拥有线程死亡回调可能面对毒化锁——容错取回内部值，
    /// 不在死亡路径上递归 panic。
    fn lock(&self) -> MutexGuard<'_, Inner> {
        match self.inner.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    fn is_dead(&self) -> bool {
        self.dead.load(Ordering::Acquire)
    }

    /// 拥有线程失效（panic）：置位并唤醒全部等待者（无人挂死、无伪成功）。
    fn mark_dead(&self) {
        self.dead.store(true, Ordering::Release);
        self.state_changed.notify_all();
    }

    fn notify(&self) {
        self.state_changed.notify_all();
    }
}

/// Condvar 等待的毒化容忍包装（等待本身不持 registry 锁之外的任何锁）。
fn wait_on_state<'a>(
    shared: &Shared,
    guard: MutexGuard<'a, Inner>,
    timeout: Duration,
) -> MutexGuard<'a, Inner> {
    match shared.state_changed.wait_timeout(guard, timeout) {
        Ok((guard, _)) => guard,
        Err(poisoned) => poisoned.into_inner().0,
    }
}

/// 拥有线程本地窗口登记（token → 窗口凭证 + 创建矩形；不进共享状态）。
#[derive(Clone, Copy)]
struct LiveWindow {
    window: NativeWindow,
    rect: PhysicalRect,
}

// ─────────────────── 拥有线程（单一原生消息/工作线程） ───────────────────

/// 健康快照分类（`Ok` 五方面；查询失败由调用方归 `ProbeError`）。
fn classify_health(health: &BorderHealth, expected: &PhysicalRect) -> Option<HealthAspect> {
    if !health.window_alive {
        Some(HealthAspect::WindowGone)
    } else if !health.styles_match {
        Some(HealthAspect::StylesMismatch)
    } else if health.rect != *expected {
        Some(HealthAspect::GeometryMismatch)
    } else if !health.dwm_enabled {
        Some(HealthAspect::DwmDisabled)
    } else if health.affinity != WDA_EXCLUDEFROMCAPTURE {
        Some(HealthAspect::AffinityMismatch)
    } else {
        None
    }
}

/// 原子失效 + 原始原因登记 + 唤醒等待者。**所有**失败/取消/健康失效/死亡
/// 路径在调用任何可能阻塞的原生清理之前先执行本函数（D-001 的顺序边界）。
/// 已有首因保留在首部，后来探测原文合并追加（S2：均不静默丢失）。
fn invalidate_with_cause(shared: &Shared, token_u64: u64, cause: Option<&str>) {
    let mut st = shared.lock();
    match st.tokens.get_mut(&token_u64) {
        Some(entry) => {
            if entry.state != TokenState::Destroyed {
                entry.state = TokenState::CancelRequested;
            }
            if let Some(text) = cause {
                match &mut entry.original_cause {
                    Some(existing) => {
                        // S2：已有根因保留在首部，后来探测原文合并登记（均不静默丢失）。
                        existing.push_str("；后续探测: ");
                        existing.push_str(text);
                    }
                    None => entry.original_cause = Some(text.to_string()),
                }
            }
        }
        None => {
            st.tokens.insert(
                token_u64,
                TokenEntry {
                    state: TokenState::CancelRequested,
                    deadline: None,
                    original_cause: cause.map(str::to_string),
                    cleanup_failure: None,
                },
            );
        }
    }
    drop(st);
    shared.notify();
}

/// token 收敛为 `Destroyed`（先迁移状态再通知——等待方只见已确认状态）。
/// **不**清理历史诊断（原始原因/最近清理失败在收敛后仍保留）。
fn resolve_destroyed(shared: &Shared, token_u64: u64) {
    let mut st = shared.lock();
    let changed = match st.tokens.get_mut(&token_u64) {
        Some(entry) if entry.state != TokenState::Destroyed => {
            entry.state = TokenState::Destroyed;
            true
        }
        _ => false,
    };
    drop(st);
    if changed {
        shared.notify();
    }
}

/// 记录最近一次清理失败诊断（独立于原始原因；清理成功也不抹去）。
fn note_cleanup_failure(shared: &Shared, token_u64: u64, msg: String) {
    let mut st = shared.lock();
    if let Some(entry) = st.tokens.get_mut(&token_u64) {
        entry.cleanup_failure = Some(msg);
    }
    drop(st);
    shared.notify();
}

/// **单一原子提交仲裁**（私有内核；真实 prepare/show 两路径共用）：期望态一致 +
/// 未取消 + 未关闭 + 拥有线程存活 + 期限内 → 原子提交（先迁移再通知/回执）。
/// 取消/已销毁 → Err（迟到完成不得复活/覆盖取消）；期望态不符 → Err（不盲目写入）；
/// 期限已过 → Err（不接受过期成功——调用方路径随后取消并清理）。
fn commit_if_current(
    shared: &Shared,
    token: BorderToken,
    expect: TokenState,
    next: TokenState,
    deadline: Instant,
) -> Result<(), BorderError> {
    if shared.is_dead() {
        return Err(BorderError::Fault("边框拥有线程已失效".into()));
    }
    let mut st = shared.lock();
    if st.closing {
        return Err(BorderError::Fault("边框管理器已关闭".into()));
    }
    match st.tokens.get(&token.0).map(|e| e.state) {
        Some(TokenState::CancelRequested) | Some(TokenState::Destroyed) => {
            return Err(BorderError::InvalidToken(token));
        }
        Some(actual) if actual == expect => {}
        Some(_) | None => {
            return Err(BorderError::InvalidToken(token));
        }
    }
    if Instant::now() >= deadline {
        return Err(BorderError::InvalidToken(token));
    }
    if let Some(entry) = st.tokens.get_mut(&token.0) {
        entry.state = next;
    }
    drop(st);
    shared.notify();
    Ok(())
}

/// **唯一拥有线程清理路径**（失败、确认超时回滚、dispose、健康撤框、关闭收敛共用）：
/// 销毁成功（或拥有线程确认无窗口且不可能有在途创建）→ `Destroyed`；销毁失败 →
/// **保留**窗口登记 + `CancelRequested`（对外 `PendingCleanup`）+ 独立清理失败
/// 诊断，由周期清理以有界节奏重试——绝不伪报已清理，绝不提前移除资源登记。
fn attempt_token_cleanup(
    native: &mut dyn BorderNative,
    shared: &Shared,
    live: &mut HashMap<u64, LiveWindow>,
    token_u64: u64,
) -> Result<(), String> {
    let Some(entry) = live.get(&token_u64).copied() else {
        // 拥有线程确认：无窗口且不可能有在途创建（单工作线程内判定）→ 收敛。
        resolve_destroyed(shared, token_u64);
        return Ok(());
    };
    match native.destroy(entry.window) {
        Ok(()) => {
            live.remove(&token_u64);
            resolve_destroyed(shared, token_u64);
            Ok(())
        }
        Err(e) => {
            note_cleanup_failure(shared, token_u64, format!("销毁失败: {}", e.0));
            Err(e.0)
        }
    }
}

/// 失败路径统一组合：**先**原子失效并保留原始原因，**后**调用唯一清理路径尝试一次。
fn fail_and_cleanup(
    native: &mut dyn BorderNative,
    shared: &Shared,
    live: &mut HashMap<u64, LiveWindow>,
    token: BorderToken,
    cause: Option<&str>,
) {
    invalidate_with_cause(shared, token.0, cause);
    let _ = attempt_token_cleanup(native, shared, live, token.0);
}

/// 周期清理收敛（每轮检查；重试有界节奏，非忙等）。只针对已失效登记；
/// 已在飞行的未取消操作不会被无关 token 的未决清理中止。
fn process_cleanups(
    native: &mut dyn BorderNative,
    shared: &Shared,
    live: &mut HashMap<u64, LiveWindow>,
    last_retry: &mut Option<Instant>,
) {
    let targets: Vec<u64> = {
        let st = shared.lock();
        st.tokens
            .iter()
            .filter(|(_, e)| e.state == TokenState::CancelRequested)
            .map(|(k, _)| *k)
            .collect()
    };
    if targets.is_empty() {
        *last_retry = None;
        return;
    }
    if let Some(t) = last_retry {
        if t.elapsed() < CLEANUP_RETRY {
            return;
        }
    }
    *last_retry = Some(Instant::now());
    for token_u64 in targets {
        let _ = attempt_token_cleanup(native, shared, live, token_u64);
    }
}

/// owner 执行排队命令的**起点**仲裁：死亡/关闭 → Fault；本 token 已取消/已销毁/
/// 相位不符/过期 → InvalidToken（区分自己的取消）；本 token 仍有效但存在**其他**
/// 未决清理 → `CleanupPending`（已入队不代表执行时仍可创建）。
fn prepare_entry_error(
    shared: &Shared,
    token: BorderToken,
    deadline: Instant,
) -> Option<BorderError> {
    if shared.is_dead() {
        return Some(BorderError::Fault("边框拥有线程已失效".into()));
    }
    let st = shared.lock();
    if st.closing {
        return Some(BorderError::Fault("边框管理器已关闭".into()));
    }
    match st.tokens.get(&token.0).map(|e| e.state) {
        Some(TokenState::Preparing) => {}
        _ => return Some(BorderError::InvalidToken(token)),
    }
    if Instant::now() >= deadline {
        return Some(BorderError::InvalidToken(token));
    }
    if st.has_pending_cleanup() {
        return Some(BorderError::CleanupPending(token));
    }
    None
}

/// show 的命令起点仲裁（语义同 [`prepare_entry_error`]；相位要求 `Showing`）。
fn show_entry_error(shared: &Shared, token: BorderToken, deadline: Instant) -> Option<BorderError> {
    if shared.is_dead() {
        return Some(BorderError::Fault("边框拥有线程已失效".into()));
    }
    let st = shared.lock();
    if st.closing {
        return Some(BorderError::Fault("边框管理器已关闭".into()));
    }
    match st.tokens.get(&token.0).map(|e| e.state) {
        Some(TokenState::Showing) => {}
        _ => return Some(BorderError::InvalidToken(token)),
    }
    if Instant::now() >= deadline {
        return Some(BorderError::InvalidToken(token));
    }
    if st.has_pending_cleanup() {
        return Some(BorderError::CleanupPending(token));
    }
    None
}

/// 每个原生阶段前的本 token 复查（取消/相位/死亡/关闭/期限）。只优化失败速度与
/// 阻止迟到原生阶段；原子正确性仍由 [`commit_if_current`] 承担。
fn current_phase_error(
    shared: &Shared,
    token: BorderToken,
    expect: TokenState,
    deadline: Instant,
) -> Option<BorderError> {
    if shared.is_dead() {
        return Some(BorderError::Fault("边框拥有线程已失效".into()));
    }
    let st = shared.lock();
    if st.closing {
        return Some(BorderError::Fault("边框管理器已关闭".into()));
    }
    let now = Instant::now();
    match st.tokens.get(&token.0).map(|e| e.state) {
        Some(actual) if actual == expect => {
            if now >= deadline {
                Some(BorderError::InvalidToken(token))
            } else {
                None
            }
        }
        _ => Some(BorderError::InvalidToken(token)),
    }
}

/// 排队命令拒绝：失效本 token（若仍有效）→ 统一清理 → 原错误回执；死亡时禁止
/// 任何原生调用（错误仍如实回执）。
fn reject_queued_command(
    native: &mut dyn BorderNative,
    shared: &Shared,
    live: &mut HashMap<u64, LiveWindow>,
    token: BorderToken,
    reply: &Sender<Result<(), BorderError>>,
    err: BorderError,
) {
    if !shared.is_dead() {
        fail_and_cleanup(native, shared, live, token, None);
    }
    let _ = reply.send(Err(err));
}

/// prepare 命令（拥有线程）：执行起点仲裁 → build/DWM/创建/affinity 各阶段前复查 →
/// 单一原子提交仲裁（`Preparing`→`Prepared`）。失败一律先失效再统一清理。
fn handle_prepare(
    native: &mut dyn BorderNative,
    shared: &Shared,
    live: &mut HashMap<u64, LiveWindow>,
    token: BorderToken,
    rect: PhysicalRect,
    reply: &Sender<Result<(), BorderError>>,
    deadline: Instant,
) {
    if let Some(err) = prepare_entry_error(shared, token, deadline) {
        reject_queued_command(native, shared, live, token, reply, err);
        return;
    }
    // 原生阶段 1：build 查询（可能阻塞）。
    let build = match native.query_build() {
        Ok(value) => value,
        Err(e) => {
            let cause = format!("build 查询失败: {}", e.0);
            fail_and_cleanup(native, shared, live, token, Some(&cause));
            let _ = reply.send(Err(BorderError::Unavailable(cause)));
            return;
        }
    };
    if build < MIN_SUPPORTED_BUILD {
        let cause = format!("build {build} 低于最低要求 {MIN_SUPPORTED_BUILD}");
        fail_and_cleanup(native, shared, live, token, Some(&cause));
        let _ = reply.send(Err(BorderError::Unavailable(cause)));
        return;
    }
    if let Some(err) = current_phase_error(shared, token, TokenState::Preparing, deadline) {
        reject_queued_command(native, shared, live, token, reply, err);
        return;
    }
    // 原生阶段 2：DWM 能力查询（可能阻塞）。
    let dwm = match native.is_composition_enabled() {
        Ok(value) => value,
        Err(e) => {
            let cause = format!("DWM 查询失败: {}", e.0);
            fail_and_cleanup(native, shared, live, token, Some(&cause));
            let _ = reply.send(Err(BorderError::Unavailable(cause)));
            return;
        }
    };
    if !dwm {
        let cause = "DWM 合成已关闭".to_string();
        fail_and_cleanup(native, shared, live, token, Some(&cause));
        let _ = reply.send(Err(BorderError::Unavailable(cause)));
        return;
    }
    // 能力查询返回后、创建之前必须再次复查（D-003：取消/截止不得迟到创建）。
    if let Some(err) = current_phase_error(shared, token, TokenState::Preparing, deadline) {
        reject_queued_command(native, shared, live, token, reply, err);
        return;
    }
    // 原生阶段 3：隐藏创建（慢调用，不可抢占）。
    let spec = BorderWindowSpec {
        token,
        rect,
        style: BORDER_WINDOW_STYLE,
        ex_styles: BORDER_WINDOW_EX_STYLES,
        border_px: BORDER_PX,
        hollow: true,
    };
    let window = match native.create_hidden_border(&spec) {
        Ok(window) => window,
        Err(e) => {
            let cause = format!("创建边框窗口失败: {}", e.0);
            fail_and_cleanup(native, shared, live, token, Some(&cause));
            let _ = reply.send(Err(BorderError::Unavailable(cause)));
            return;
        }
    };
    // 成功创建的窗口**立即**登记 owner-local Live（配置失败不丢失所有权）。
    live.insert(token.0, LiveWindow { window, rect });
    if let Some(err) = current_phase_error(shared, token, TokenState::Preparing, deadline) {
        reject_queued_command(native, shared, live, token, reply, err);
        return;
    }
    // 原生阶段 4：affinity 设置；失败 → 统一清理（销毁失败保留未决/登记/诊断）。
    if let Err(e) = native.set_exclusion(window) {
        let cause = format!("设置捕获排除失败: {}", e.0);
        fail_and_cleanup(native, shared, live, token, Some(&cause));
        let _ = reply.send(Err(BorderError::Unavailable(cause)));
        return;
    }
    if let Some(err) = current_phase_error(shared, token, TokenState::Preparing, deadline) {
        reject_queued_command(native, shared, live, token, reply, err);
        return;
    }
    // 原生阶段 5：精确 0x11 回读；失败/不符 → 统一清理，零遗留。
    let verified = match native.get_exclusion(window) {
        Ok(value) if value == WDA_EXCLUDEFROMCAPTURE => None,
        Ok(value) => Some(format!("affinity 回读非精确 0x11（得到 0x{value:04X}）")),
        Err(e) => Some(format!("affinity 回读失败: {}", e.0)),
    };
    if let Some(detail) = verified {
        fail_and_cleanup(native, shared, live, token, Some(&detail));
        let _ = reply.send(Err(BorderError::Unavailable(detail)));
        return;
    }
    // 单一原子提交仲裁：取消/关闭/死亡/过期/陈旧期望在**同一临界区**被拒——
    // 迟到完成不复活（先清理确认，再回执真实失败）。
    match commit_if_current(
        shared,
        token,
        TokenState::Preparing,
        TokenState::Prepared,
        deadline,
    ) {
        Ok(()) => {
            let _ = reply.send(Ok(()));
        }
        Err(err) => {
            reject_queued_command(native, shared, live, token, reply, err);
        }
    }
}

/// show 命令（拥有线程）：执行起点仲裁 → 显示前健康复查（阻塞返回后再次复查） →
/// **先处理原生 Err**（D-004：绝不能先提交 Shown）→ 无激活显示成功后才进原子提交
/// （`Showing`→`Shown`）；迟到可见一律撤下。
fn handle_show(
    native: &mut dyn BorderNative,
    shared: &Shared,
    live: &mut HashMap<u64, LiveWindow>,
    token: BorderToken,
    reply: &Sender<Result<(), BorderError>>,
    deadline: Instant,
) {
    if let Some(err) = show_entry_error(shared, token, deadline) {
        reject_queued_command(native, shared, live, token, reply, err);
        return;
    }
    let Some(entry) = live.get(&token.0).copied() else {
        // 协议异常：显示阶段无窗口登记。owner 确认不存在（prepare 已完成、无迟到
        // 创建可能）→ 收敛，不再尝试显示。
        invalidate_with_cause(shared, token.0, Some("内部窗口登记缺失"));
        let _ = attempt_token_cleanup(native, shared, live, token.0);
        let _ = reply.send(Err(BorderError::Unavailable("内部窗口登记缺失".into())));
        return;
    };
    if let Some(err) = current_phase_error(shared, token, TokenState::Showing, deadline) {
        reject_queued_command(native, shared, live, token, reply, err);
        return;
    }
    // 显示前复查（§3.2）：健康快照全绿才允许可见；失败 → 统一清理。
    let failure_detail = match native.health_snapshot(entry.window) {
        Err(e) => Some(format!("健康复查失败: {}", e.0)),
        Ok(health) => classify_health(&health, &entry.rect)
            .map(|aspect| format!("显示前复查未通过: {aspect:?}")),
    };
    if let Some(detail) = failure_detail {
        fail_and_cleanup(native, shared, live, token, Some(&detail));
        let _ = reply.send(Err(BorderError::Unavailable(detail)));
        return;
    }
    // 健康查询可能阻塞：显示调用之前必须再次复查取消/期限。
    if let Some(err) = current_phase_error(shared, token, TokenState::Showing, deadline) {
        reject_queued_command(native, shared, live, token, reply, err);
        return;
    }
    // 显示（无激活；慢调用，不可抢占）。**原生 Err 必须先于任何成功提交处理。**
    match native.show_no_activate(entry.window) {
        Err(e) => {
            let cause = format!("显示边框失败: {}", e.0);
            fail_and_cleanup(native, shared, live, token, Some(&cause));
            let _ = reply.send(Err(BorderError::Unavailable(cause)));
        }
        Ok(()) => {
            match commit_if_current(
                shared,
                token,
                TokenState::Showing,
                TokenState::Shown,
                deadline,
            ) {
                Ok(()) => {
                    let _ = reply.send(Ok(()));
                }
                Err(err) => {
                    // 取消/过期/关闭：迟到可见一律撤下（清理失败保留未决）。
                    reject_queued_command(native, shared, live, token, reply, err);
                }
            }
        }
    }
}

/// Admission 全局门（死亡/关闭/未确认清理）：入口、每 probe 前后与回执边界共用；
/// 拒绝只产生明确错误，不取消/失效任何健康路。
fn admission_gate_error(shared: &Shared) -> Option<BorderError> {
    if shared.is_dead() {
        return Some(BorderError::Fault("边框拥有线程已失效".into()));
    }
    let st = shared.lock();
    if st.closing {
        return Some(BorderError::Fault("边框管理器已关闭".into()));
    }
    if st.has_pending_cleanup() {
        return Some(BorderError::Fault("边框存在未确认清理".into()));
    }
    None
}

/// Admission 命令（拥有线程）：入口/逐 probe/回执边界核对同一全局门；对全部
/// `Shown` 鲜新健康探测（不写周期 anchor、不调 forced 周期入口）；任一点发现故障
/// → 先失效/清理/故障通道，清理成功也拒绝；探测健康则交付锁内一致快照。
fn handle_admission(
    native: &mut dyn BorderNative,
    shared: &Shared,
    live: &mut HashMap<u64, LiveWindow>,
    deadline: Instant,
    reply: &Sender<Result<NativeSnapshot, BorderError>>,
) {
    if let Some(err) = admission_gate_error(shared) {
        let _ = reply.send(Err(err));
        return;
    }
    let shown_tokens: Vec<u64> = {
        let st = shared.lock();
        let mut tokens: Vec<u64> = st
            .tokens
            .iter()
            .filter(|(_, e)| e.state == TokenState::Shown)
            .map(|(k, _)| *k)
            .collect();
        tokens.sort_unstable();
        tokens
    };
    for token_u64 in shown_tokens {
        // probe 之前：全局门 + 绝对预算（超时只拒绝本次准入，不取消健康路）。
        if let Some(err) = admission_gate_error(shared) {
            let _ = reply.send(Err(err));
            return;
        }
        if Instant::now() >= deadline {
            let _ = reply.send(Err(BorderError::Fault(
                "边框准入确认超时（健康路不取消）".into(),
            )));
            return;
        }
        let Some(entry) = live.get(&token_u64).copied() else {
            continue;
        };
        let failure = match native.health_snapshot(entry.window) {
            Err(e) => Some((HealthAspect::ProbeError, format!("健康复查失败: {}", e.0))),
            Ok(health) => classify_health(&health, &entry.rect)
                .map(|aspect| (aspect, format!("健康复查未通过: {aspect:?}"))),
        };
        if let Some((aspect, cause)) = failure {
            // 本次探测已发现故障：即使统一清理成功也拒绝准入。
            invalidate_with_cause(shared, token_u64, Some(&cause));
            let _ = attempt_token_cleanup(native, shared, live, token_u64);
            let fault_tx = shared.lock().fault_tx.clone();
            if let Some(tx) = fault_tx {
                let _ = tx.send(BorderFault {
                    token: BorderToken(token_u64),
                    aspect,
                });
            }
            let _ = reply.send(Err(BorderError::Fault(format!(
                "边框准入发现健康故障: {cause}"
            ))));
            return;
        }
        // probe 返回后（即下一 probe 之前）：全局门 + 绝对预算。
        if let Some(err) = admission_gate_error(shared) {
            let _ = reply.send(Err(err));
            return;
        }
        if Instant::now() >= deadline {
            let _ = reply.send(Err(BorderError::Fault(
                "边框准入确认超时（健康路不取消）".into(),
            )));
            return;
        }
    }
    // 确认边界：同一 registry 锁内最终核对全局门并构造一致快照。
    let reply_result = {
        let st = shared.lock();
        if shared.is_dead() {
            Err(BorderError::Fault("边框拥有线程已失效".into()))
        } else if st.closing {
            Err(BorderError::Fault("边框管理器已关闭".into()))
        } else if st.has_pending_cleanup() {
            Err(BorderError::Fault("边框存在未确认清理".into()))
        } else if Instant::now() >= deadline {
            Err(BorderError::Fault(
                "边框准入确认超时（健康路不取消）".into(),
            ))
        } else {
            Ok(native_snapshot_locked(&st, false))
        }
    };
    // 完整快照复制/排序完成后、锁外发送成功回执之前复查同一边界；过期改报超时。
    let reply_result = match reply_result {
        Ok(_) if Instant::now() >= deadline => Err(BorderError::Fault(
            "边框准入确认超时（健康路不取消）".into(),
        )),
        other => other,
    };
    let _ = reply.send(reply_result);
}

/// 健康复查（仅拥有线程）：只对 `Shown` 窗口；只在**实际间隔到期**或系统消息触发
/// 时执行（短轮询 Timer 不计入节奏；新 show 不重置全局周期截止）。任一方面失效 →
/// 先失效并保留诊断 → 统一清理尝试（销毁失败保留未决/登记，有界重试）→ 恰一次
/// 故障通知；不自动修复/不重建。
fn run_health_if_due(
    native: &mut dyn BorderNative,
    shared: &Shared,
    live: &mut HashMap<u64, LiveWindow>,
    last_health: &mut Option<Instant>,
    forced: &mut bool,
) {
    let shown_tokens: Vec<u64> = {
        let st = shared.lock();
        st.tokens
            .iter()
            .filter(|(_, e)| e.state == TokenState::Shown)
            .map(|(k, _)| *k)
            .collect()
    };
    if shown_tokens.is_empty() {
        *forced = false;
        return;
    }
    let due = *forced
        || last_health
            .map(|t| t.elapsed() >= shared.config.health_interval)
            .unwrap_or(true);
    if !due {
        return;
    }
    for token_u64 in shown_tokens {
        let Some(entry) = live.get(&token_u64).copied() else {
            continue;
        };
        let failure = match native.health_snapshot(entry.window) {
            Err(e) => Some((HealthAspect::ProbeError, format!("健康复查失败: {}", e.0))),
            Ok(health) => classify_health(&health, &entry.rect)
                .map(|aspect| (aspect, format!("健康复查未通过: {aspect:?}"))),
        };
        let Some((aspect, cause)) = failure else { continue };
        // 失效 → 统一清理尝试（销毁失败保留未决/登记，不伪报 Destroyed/Shown，
        // 不自动修复）→ 恰一次故障通知（独立于清理结果，销毁失败也送达）。
        // 原始 NativeError 在任何分类/清理前保留（含晚到原文；合并见 invalidate_with_cause）。
        invalidate_with_cause(shared, token_u64, Some(&cause));
        let _ = attempt_token_cleanup(native, shared, live, token_u64);
        let fault_tx = shared.lock().fault_tx.clone();
        if let Some(tx) = fault_tx {
            let _ = tx.send(BorderFault {
                token: BorderToken(token_u64),
                aspect,
            });
        }
    }
    *last_health = Some(Instant::now());
    *forced = false;
}

/// 拥有线程死亡：**先**失效全部未决登记并首次写入原因（status 不再 Shown），
/// **再**发布 dead 唤醒全部等待者，**最后**经既有故障通道按 token 报告。
/// 不调用任何原生接口、不伪造 Destroyed/干净成功；锁毒化由容错读取处理。
fn handle_owner_death(shared: &Shared) {
    let (token_ids, fault_tx) = {
        let mut st = shared.lock();
        // 死亡门与登记同锁线性化：先 closing，再释放锁发布 dead/故障。
        st.closing = true;
        let mut ids = Vec::new();
        for (token_u64, entry) in st.tokens.iter_mut() {
            if entry.state != TokenState::Destroyed {
                entry.state = TokenState::CancelRequested;
                if entry.original_cause.is_none() {
                    entry.original_cause = Some("边框拥有线程已失效".to_string());
                }
                ids.push(*token_u64);
            }
        }
        (ids, st.fault_tx.clone())
    };
    shared.mark_dead();
    if let Some(tx) = fault_tx {
        for token_u64 in token_ids {
            let _ = tx.send(BorderFault {
                token: BorderToken(token_u64),
                aspect: HealthAspect::ProbeError,
            });
        }
    }
}

/// 拥有线程主循环（公平轮）：每轮 = 取消/关闭收敛清理 → 原生/系统消息 + 到期健康
/// 复查 → **至多 1 条**普通命令 → 关闭收敛检查 → 短有界轮询等待。适配器调用一律
/// 不持状态锁；排队负载不得饿死维护（无 `continue` 跳过）；关闭不经命令队列——
/// 全部清理确认后才置完成并退出。
fn worker_loop(mut native: Box<dyn BorderNative>, cmd_rx: Receiver<Command>, shared: Arc<Shared>) {
    let mut live: HashMap<u64, LiveWindow> = HashMap::new();
    // 全局周期健康起点：新 show **不重置**既有窗口的周期截止。
    let mut last_health = Some(Instant::now());
    let mut forced_health = false;
    let mut last_cleanup_retry: Option<Instant> = None;
    loop {
        // 1) 取消/关闭收敛清理（重试有界节奏）。
        process_cleanups(&mut *native, &shared, &mut live, &mut last_cleanup_retry);
        // 2) 到期健康复查 / 系统消息触发的即时复查。
        run_health_if_due(
            &mut *native,
            &shared,
            &mut live,
            &mut last_health,
            &mut forced_health,
        );
        // 3) 至多一条普通命令（处理完回到步骤 1——维护不被命令流饿死）。
        match cmd_rx.try_recv() {
            Ok(Command::Prepare {
                token,
                rect,
                reply,
                deadline,
            }) => {
                handle_prepare(
                    &mut *native,
                    &shared,
                    &mut live,
                    token,
                    rect,
                    &reply,
                    deadline,
                );
            }
            Ok(Command::Show {
                token,
                reply,
                deadline,
            }) => {
                handle_show(&mut *native, &shared, &mut live, token, &reply, deadline);
            }
            Ok(Command::Admission { deadline, reply }) => {
                handle_admission(&mut *native, &shared, &mut live, deadline, &reply);
            }
            Err(_) => {}
        }
        // 4) 关闭收敛：全部登记确认销毁且窗口登记清空 → 完成标记 + 退出。
        let (closing, all_confirmed) = {
            let st = shared.lock();
            (st.closing, st.all_destroyed())
        };
        if closing && all_confirmed && live.is_empty() {
            let mut st = shared.lock();
            st.shutdown_done = true;
            drop(st);
            shared.notify();
            return;
        }
        // 5) 短有界轮询（系统消息即时打断；Timer 仅驱动循环，不计健康节奏）。
        match native.wait_wakeup(POLL_SLICE) {
            NativeWake::System(_) => forced_health = true,
            NativeWake::Timer => {}
        }
    }
}

// ─────────────────── 管理器（Send + Sync；经安全组合达成） ───────────────────

/// 范围边框管理器（REQ-6/7 §3.3）：内部拥有单一原生消息线程，线程持有全部
/// HWND/GDI 资源；调用线程经有界命令队列/回执通道/原子取消集交互。
pub struct RegionBorderManager {
    shared: Arc<Shared>,
}

impl RegionBorderManager {
    /// 启动拥有线程（适配器与配置随之移交；线程 panic 由 catch_unwind 转为全局
    /// Fault 态：失效全部未决登记、唤醒全部等待者并按 token 报告故障）。
    pub fn spawn(
        native: impl BorderNative + 'static,
        config: BorderConfig,
    ) -> Result<Self, BorderError> {
        let (cmd_tx, cmd_rx) = mpsc::sync_channel::<Command>(config.queue_capacity.max(1));
        let (fault_tx, fault_rx) = mpsc::channel::<BorderFault>();
        let shared = Arc::new(Shared {
            inner: Mutex::new(Inner {
                tokens: HashMap::new(),
                fault_tx: Some(fault_tx),
                fault_rx: Some(fault_rx),
                closing: false,
                shutdown_done: false,
            }),
            state_changed: Condvar::new(),
            cmd_tx,
            next_token: AtomicU64::new(1),
            dead: AtomicBool::new(false),
            config,
        });
        let worker_shared = Arc::clone(&shared);
        let dead_shared = Arc::clone(&shared);
        thread::Builder::new()
            .name("region-border-native".into())
            .spawn(move || {
                let boxed: Box<dyn BorderNative> = Box::new(native);
                let result = catch_unwind(AssertUnwindSafe(|| {
                    worker_loop(boxed, cmd_rx, worker_shared)
                }));
                if result.is_err() {
                    handle_owner_death(&dead_shared);
                }
            })
            .map_err(|e| BorderError::Fault(format!("边框拥有线程启动失败: {e}")))?;
        Ok(Self { shared })
    }

    /// 单调分配一次性令牌（永不复用；原子操作，不经队列）。
    pub fn new_token(&self) -> BorderToken {
        BorderToken(self.shared.next_token.fetch_add(1, Ordering::Relaxed))
    }

    /// 创建隐藏边框窗口（能力门槛 + affinity 精确 0x11 回读全部在可见前完成）。
    /// 入场绝对截止（默认 2s）覆盖**投递 + 回执**两段：非阻塞投递，队列满/断开 →
    /// 失效已受理操作并明确失败；确认超时 → 原子取消 + `ConfirmTimeout`。
    pub fn prepare(&self, token: BorderToken, rect: PhysicalRect) -> Result<(), BorderError> {
        let deadline = Instant::now() + self.shared.config.confirm_timeout;
        if self.shared.is_dead() {
            return Err(BorderError::Fault("边框拥有线程已失效".into()));
        }
        {
            let mut st = self.shared.lock();
            if st.closing {
                return Err(BorderError::Fault("边框管理器已关闭".into()));
            }
            // 现场未确认清理前拒绝新边框（由登记记录派生；调用侧即时拒绝——拥有
            // 线程可能正卡在原生操作内无法处理队列命令）。
            if st.has_pending_cleanup() {
                return Err(BorderError::CleanupPending(token));
            }
            if st.tokens.contains_key(&token.0) {
                // 未知/已取消/已销毁/重复 prepare 一律拒绝（token 一次性）。
                return Err(BorderError::InvalidToken(token));
            }
            // 原子预留 `Preparing` 阶段（短临界区；随后才投递）。
            st.tokens.insert(
                token.0,
                TokenEntry {
                    state: TokenState::Preparing,
                    deadline: Some(deadline),
                    original_cause: None,
                    cleanup_failure: None,
                },
            );
        }
        let (tx, rx) = mpsc::channel();
        if let Err(e) = self.submit(Command::Prepare {
            token,
            rect,
            reply: tx,
            deadline,
        }) {
            // 未受理：失效已预留的操作（原子，不经队列），明确失败——不无界阻塞。
            self.cancel_token_at_entry(token);
            return Err(e);
        }
        self.wait_reply(&rx, token, deadline)
    }

    /// 无激活显示（显示前再次健康复查；失败销毁并拒绝）。投递/回执期限语义同
    /// [`Self::prepare`]；原子失效即时生效（非 `Prepared` 即刻拒绝）。
    pub fn show(&self, token: BorderToken) -> Result<(), BorderError> {
        let deadline = Instant::now() + self.shared.config.confirm_timeout;
        if self.shared.is_dead() {
            return Err(BorderError::Fault("边框拥有线程已失效".into()));
        }
        {
            let mut st = self.shared.lock();
            if st.closing {
                return Err(BorderError::Fault("边框管理器已关闭".into()));
            }
            // 原子失效即时生效：仅 `Prepared` 可进入显示（与命令队列状态无关）；
            // 入口原子预留 `Showing`（仍隐藏、未权威可见）。
            if st.tokens.get(&token.0).map(|e| e.state) != Some(TokenState::Prepared) {
                return Err(BorderError::InvalidToken(token));
            }
            // 其他 token 的未决清理同样阻止新的显示受理（已在飞行的操作不受影响）。
            if st.has_pending_cleanup() {
                return Err(BorderError::CleanupPending(token));
            }
            if let Some(entry) = st.tokens.get_mut(&token.0) {
                entry.state = TokenState::Showing;
                entry.deadline = Some(deadline);
            }
        }
        let (tx, rx) = mpsc::channel();
        if let Err(e) = self.submit(Command::Show {
            token,
            reply: tx,
            deadline,
        }) {
            self.cancel_token_at_entry(token);
            return Err(e);
        }
        self.wait_reply(&rx, token, deadline)
    }

    /// 非阻塞投递（入场预算内受理）；队列满/断开 → 明确失败（不无界阻塞）。
    fn submit(&self, cmd: Command) -> Result<(), BorderError> {
        match self.shared.cmd_tx.try_send(cmd) {
            Ok(()) => Ok(()),
            Err(TrySendError::Full(_)) => Err(BorderError::Fault(
                "边框命令队列已满（投递预算内未受理）".into(),
            )),
            Err(TrySendError::Disconnected(_)) => {
                Err(BorderError::Fault("边框命令通道已关闭".into()))
            }
        }
    }

    /// 原子失效 + 唤醒（不依赖命令队列；队列满/线程暂卡时未决返回，不死锁/不死等）。
    /// 确认清理完成 → `Ok(Destroyed)`；已销毁 → `Ok(AlreadyDestroyed)`（幂等）；
    /// 清理等待超时 → `Err(CleanupPending)`（状态保留未决，阻止新 prepare）。
    pub fn dispose(&self, token: BorderToken) -> Result<DisposeOutcome, BorderError> {
        if self.shared.is_dead() {
            return Err(BorderError::Fault("边框拥有线程已失效".into()));
        }
        {
            let mut st = self.shared.lock();
            match st.tokens.get(&token.0).map(|e| e.state) {
                Some(TokenState::Destroyed) => return Ok(DisposeOutcome::AlreadyDestroyed),
                Some(TokenState::CancelRequested) => {}
                _ => {
                    // 原子失效立即生效（迟到 Show/Prepare 即刻拒绝；排队命令跳过；
                    // 不经命令队列——拥有线程统一清理路径收敛）。
                    st.invalidate(token.0);
                    drop(st);
                    self.shared.notify();
                }
            }
        }
        // 等待清理确认（统一清理路径收敛；通知或切片唤醒双重保障；不死等）。
        let deadline = Instant::now() + self.shared.config.disposal_timeout;
        loop {
            let st = self.shared.lock();
            if self.shared.is_dead() {
                return Err(BorderError::Fault("边框拥有线程已失效".into()));
            }
            if st.tokens.get(&token.0).map(|e| e.state) == Some(TokenState::Destroyed) {
                return Ok(DisposeOutcome::Destroyed);
            }
            let now = Instant::now();
            if now >= deadline {
                return Err(BorderError::CleanupPending(token));
            }
            let _guard = wait_on_state(&self.shared, st, (deadline - now).min(POLL_SLICE));
        }
    }

    /// 撤下全部边框并终止拥有线程；幂等 `Ok(())`；此后新命令一律 Fault。
    /// 经**同一登记**请求关闭（不经命令队列——队列满/线程停滞不阻塞关闭请求）；
    /// 仅当拥有线程确认全部清理才置完成并 `Ok`；预算内未确认 → Err（不伪报干净
    /// 成功，资源保留 + 状态未决；清理失败原因保留后重试收敛）。
    pub fn shutdown(&self) -> Result<(), BorderError> {
        if self.shared.is_dead() {
            return Err(BorderError::Fault("边框拥有线程已失效".into()));
        }
        {
            let mut st = self.shared.lock();
            if st.shutdown_done {
                return Ok(());
            }
            if !st.closing {
                st.closing = true;
                let ids: Vec<u64> = st.tokens.keys().copied().collect();
                for token_u64 in ids {
                    st.invalidate(token_u64);
                }
            }
        }
        self.shared.notify();
        let deadline = Instant::now()
            + self
                .shared
                .config
                .disposal_timeout
                .max(self.shared.config.confirm_timeout);
        let mut st = self.shared.lock();
        loop {
            if self.shared.is_dead() {
                return Err(BorderError::Fault("边框拥有线程已失效".into()));
            }
            if st.shutdown_done {
                return Ok(());
            }
            let now = Instant::now();
            if now >= deadline {
                // 未确认清理：不伪报干净成功；携带未决诊断（原始/清理失败原因）。
                let mut detail = String::from("边框关闭确认超时（清理未确认）");
                for entry in st.tokens.values() {
                    if let Some(f) = &entry.cleanup_failure {
                        detail.push_str(&format!("；清理失败: {f}"));
                        break;
                    }
                }
                for entry in st.tokens.values() {
                    if let Some(c) = &entry.original_cause {
                        detail.push_str(&format!("；原始原因: {c}"));
                        break;
                    }
                }
                return Err(BorderError::Fault(detail));
            }
            st = wait_on_state(&self.shared, st, (deadline - now).min(POLL_SLICE));
        }
    }

    /// REQ-7 权威边框状态（在途 `Preparing` 呈现 `Unknown`；在途 `Showing` 呈现
    /// `Prepared`——仍隐藏；未决清理呈现 `PendingCleanup`）。
    pub fn status(&self, token: BorderToken) -> BorderStatus {
        let st = self.shared.lock();
        match st.tokens.get(&token.0).map(|e| e.state) {
            Some(state) => token_status(state),
            None => BorderStatus::Unknown,
        }
    }

    /// 健康故障通道（仅允许取走一次）。
    pub fn take_fault_receiver(&self) -> Option<Receiver<BorderFault>> {
        self.shared.lock().fault_rx.take()
    }

    /// B3 快路：原子失效 + 唤醒（不排队、不调用原生、不等待确认）。未知 token
    /// 沿用既有登记预留语义；已销毁 token 保留历史诊断。
    pub(crate) fn invalidate(&self, token: BorderToken) {
        invalidate_with_cause(&self.shared, token.0, None);
    }

    /// B3 只读快照：同一 registry 锁内取得全局门与全部 token 诊断，按 token 排序；
    /// 不持有资源、不是提交许可。
    pub(crate) fn snapshot(&self) -> NativeSnapshot {
        let st = self.shared.lock();
        native_snapshot_locked(&st, self.shared.is_dead())
    }

    /// B3 准入：入口绝对 `confirm_timeout` 覆盖投递与回执；owner 对全 `Shown`
    /// 鲜新健康探测（不重置周期 anchor），满队/超时只拒绝本次准入，不取消健康路。
    pub(crate) fn preflight(&self) -> Result<NativeSnapshot, BorderError> {
        let deadline = Instant::now() + self.shared.config.confirm_timeout;
        if let Some(err) = admission_gate_error(&self.shared) {
            return Err(err);
        }
        let (tx, rx) = mpsc::channel();
        // 全局锁/通道准备后、投递前复查同一边界：已过期不入队。
        if Instant::now() >= deadline {
            return Err(BorderError::Fault(
                "边框准入确认超时（健康路不取消）".into(),
            ));
        }
        if let Err(e) = self.submit(Command::Admission {
            deadline,
            reply: tx,
        }) {
            return Err(e);
        }
        self.wait_admission_reply(&rx, deadline)
    }

    /// B3 提交门：同一 registry 锁内核对全局门与全部 token `Shown` 后执行短私有
    /// 回调；空 tokens 也拒绝已线性化的关闭/死亡门。回调仅限局部内存，不得调用
    /// native/core/发布/等待。
    pub(crate) fn commit_if_shown<T>(
        &self,
        tokens: &[BorderToken],
        commit: impl FnOnce() -> T,
    ) -> Result<T, BorderError> {
        let st = self.shared.lock();
        if self.shared.is_dead() {
            return Err(BorderError::Fault("边框拥有线程已失效".into()));
        }
        if st.closing {
            return Err(BorderError::Fault("边框管理器已关闭".into()));
        }
        if st.has_pending_cleanup() {
            return Err(BorderError::Fault(
                "边框存在未确认清理（提交被拒绝）".into(),
            ));
        }
        for token in tokens {
            match st.tokens.get(&token.0).map(|entry| entry.state) {
                Some(TokenState::Shown) => {}
                _ => return Err(BorderError::InvalidToken(*token)),
            }
        }
        Ok(commit())
    }

    /// Admission 回执等待：收取前后都判断绝对预算；过期/失效只报明确 Fault，
    /// 不取消健康路（区别于需失效 token 的 `wait_reply`）。
    fn wait_admission_reply(
        &self,
        rx: &Receiver<Result<NativeSnapshot, BorderError>>,
        deadline: Instant,
    ) -> Result<NativeSnapshot, BorderError> {
        loop {
            let now = Instant::now();
            if now >= deadline {
                return Err(BorderError::Fault(
                    "边框准入确认超时（健康路不取消）".into(),
                ));
            }
            match rx.recv_timeout((deadline - now).min(POLL_SLICE)) {
                Ok(Ok(snapshot)) => {
                    if Instant::now() >= deadline {
                        return Err(BorderError::Fault(
                            "边框准入回执超出预算（未接受）".into(),
                        ));
                    }
                    return Ok(snapshot);
                }
                Ok(Err(err)) => return Err(err),
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(BorderError::Fault("边框拥有线程已终止".into()));
                }
                Err(RecvTimeoutError::Timeout) => {
                    if self.shared.is_dead() {
                        return Err(BorderError::Fault("边框拥有线程已失效".into()));
                    }
                }
            }
        }
    }

    /// 回执等待：入场截止在**收取前**与**收取后**都判断（已排队的过期 Ok 不得
    /// 成功）；等待只使用剩余预算与 `POLL_SLICE` 的较小值（不额外放宽 10ms）。
    /// 过期成功 → 原子失效已受理 token + `ConfirmTimeout`；通道断开/线程失效 →
    /// Fault（不伪成功）。迟到原生完成由拥有线程统一清理路径回滚，不复活。
    fn wait_reply(
        &self,
        rx: &Receiver<Result<(), BorderError>>,
        token: BorderToken,
        deadline: Instant,
    ) -> Result<(), BorderError> {
        loop {
            let now = Instant::now();
            if now >= deadline {
                self.cancel_token_at_entry(token);
                return Err(BorderError::ConfirmTimeout(token));
            }
            match rx.recv_timeout((deadline - now).min(POLL_SLICE)) {
                Ok(Ok(())) => {
                    if Instant::now() >= deadline {
                        // 过期成功：不接受；失效本 token，拥有线程统一清理。
                        self.cancel_token_at_entry(token);
                        return Err(BorderError::ConfirmTimeout(token));
                    }
                    return Ok(());
                }
                Ok(err) => return err,
                Err(RecvTimeoutError::Disconnected) => {
                    return Err(BorderError::Fault("边框拥有线程已终止".into()));
                }
                Err(RecvTimeoutError::Timeout) => {
                    if self.shared.is_dead() {
                        return Err(BorderError::Fault("边框拥有线程已失效".into()));
                    }
                }
            }
        }
    }

    /// 确认超时/投递未受理的调用侧登记（原子，不经队列）：失效已受理的操作
    ///（→ `CancelRequested`，对外 `PendingCleanup`）；拥有线程统一清理路径在
    /// 轮询点回滚迟到完成。
    fn cancel_token_at_entry(&self, token: BorderToken) {
        invalidate_with_cause(&self.shared, token.0, None);
    }
}

impl Drop for RegionBorderManager {
    fn drop(&mut self) {
        // 计划式关闭：仅经同一登记请求关闭并失效全部未完成 token（不经命令队列、
        // 不 join、不等待原生确认、无反向锁序）；拥有线程确认全部清理后自行退出
        // 并唤醒等待者——满队列 Drop 不悬挂、不静默遗留。
        {
            let mut st = self.shared.lock();
            if !st.closing {
                st.closing = true;
                let ids: Vec<u64> = st.tokens.keys().copied().collect();
                for token_u64 in ids {
                    st.invalidate(token_u64);
                }
            }
        }
        self.shared.notify();
    }
}
// ─────────────────── 真实 Windows 原生适配器（§3.2/§3.3；私有、仅 Windows） ───────────────────
//
// 本追加实现只提供 `BorderNative` 契约的真实 Win32 后端，不改变上方已闭合的策略代码。
// 本轮证据仅为编译/链接；窗口像素/焦点/穿透/真实 WGC 排除仍未运行验收。
//
// 所有权/线程模型（docs/reviews/007-windows-adapter-plan-2026-11-11.md §2/§3）：
// - `WindowsBorderNative::new` 只分配普通适配器 ID；首次 trait 调用绑定 owner 线程，
//   之后所有 fallible 调用拒绝跨线程。错线程 Drop 不触碰任何 Win32；
// - 资源只存于 owner 线程 `thread_local! RefCell<HashMap<AdapterId, NativeState>>`；
//   `NativeWindow` 是生成的查找 key，不是 HWND 强转；
// - 窗口回调只访问独立 `Rc<WindowSignals>` 的 `Cell` 状态；不借 TLS、不进 manager、
//   不等待、不跨 extern 边界 unwind；窗口通过本类私有 canonical 扩展槽持有该 Rc 的 raw；
// - 任何可能回调的 Win32 调用之前先释放 TLS 借用；回调后再重新借用记账。

#[cfg(windows)]
mod windows_backend {
    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;
    use std::ffi::c_void;
    use std::mem::{size_of, transmute, zeroed};
    use std::ptr;
    use std::rc::Rc;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::thread::{self, ThreadId};
    use std::time::{Duration, Instant};

    use super::{
        BorderHealth, BorderNative, BorderWindowSpec, NativeError, NativeWake, NativeWindow,
        PhysicalRect, SystemEvent,
    };

    use windows::core::{PCSTR, PCWSTR};
    use windows::Win32::Foundation::{
        GetLastError, SetLastError, COLORREF, ERROR_SUCCESS, HINSTANCE, HWND, LPARAM, LRESULT,
        NTSTATUS, POINT, RECT, SIZE, WAIT_FAILED, WAIT_OBJECT_0, WAIT_TIMEOUT, WPARAM,
    };
    use windows::Win32::Graphics::Dwm::DwmIsCompositionEnabled;
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC,
        SelectObject, AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
        BLENDFUNCTION, DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ,
    };
    use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    use windows::Win32::UI::HiDpi::{
        GetThreadDpiAwarenessContext, SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT,
        DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClassLongPtrW,
        GetClassNameW, GetWindowDisplayAffinity, GetWindowLongPtrW, GetWindowRect, IsWindow,
        IsWindowVisible, MsgWaitForMultipleObjectsEx, PeekMessageW, RegisterClassW,
        SetWindowDisplayAffinity, SetWindowLongPtrW, SetWindowPos, ShowWindow, TranslateMessage,
        UnregisterClassW, UpdateLayeredWindow, CREATESTRUCTW, GCLP_HMODULE, GWL_EXSTYLE, GWL_STYLE,
        HWND_TOPMOST, MSG, MWMO_INPUTAVAILABLE, PM_REMOVE, QS_ALLINPUT, SWP_NOACTIVATE,
        SWP_NOOWNERZORDER, SW_SHOWNOACTIVATE, ULW_ALPHA, WDA_EXCLUDEFROMCAPTURE, WINDOW_EX_STYLE,
        WINDOW_LONG_PTR_INDEX, WINDOW_STYLE, WM_DISPLAYCHANGE, WM_DPICHANGED,
        WM_DWMCOMPOSITIONCHANGED, WM_NCCREATE, WM_NCDESTROY, WM_QUIT, WM_STYLECHANGED,
        WM_WINDOWPOSCHANGED, WNDCLASSW, WS_POPUP, WS_VISIBLE,
    };

    /// 普通适配器 ID 分配（无 Win32 调用；只用于隔离同线程 TLS 状态与类名）。
    static NEXT_ADAPTER_ID: AtomicU64 = AtomicU64::new(1);

    // 每个 owner 线程、每个适配器独立；句柄/Rc 只在创建线程内使用。
    thread_local! {
        static ADAPTER_STATES: RefCell<HashMap<u64, NativeState>> = RefCell::new(HashMap::new());
    }

    const SIGNAL_NONE: u8 = 0;
    const SIGNAL_DWM: u8 = 1;
    const SIGNAL_DISPLAY: u8 = 2;
    const SIGNAL_DPI: u8 = 3;
    /// 单次 pump 的消息上限（有界，避免消息风暴饿死策略轮）。
    const MAX_PUMP_MESSAGES: usize = 64;
    /// #4f7cff 的 BGRA 预乘分量（A=255，故与直通值相同）。
    const RING_B: u8 = 255;
    const RING_G: u8 = 124;
    const RING_R: u8 = 79;
    const RING_A: u8 = 255;
    /// 本类私有窗口扩展里的唯一 canonical signals raw 槽（pointer-sized，offset 0）。
    const CANONICAL_SLOT: WINDOW_LONG_PTR_INDEX = WINDOW_LONG_PTR_INDEX(0);

    /// 仅由 owner 线程 WndProc 与 owner 线程清理路径访问的独立状态。
    /// `R_res` 由资源登记持有；窗口侧只保存同一唯一 `R_win` 的 canonical raw。
    #[derive(Default)]
    struct WindowSignals {
        /// 已收到 WM_NCDESTROY（或外部确认消失）。
        destroyed: Cell<bool>,
        /// 样式/位置/意外销毁后的合并复查标记（复用 System wake 表达，variant 无语义）。
        needs_recheck: Cell<bool>,
        /// 三个具名系统消息之一（DWM/DISPLAY/DPI）；策略只当作“要求重查”。
        system_event: Cell<u8>,
        /// 唯一 window-owned `R_win` 是否尚未被 claim/释放（unclaimed；不等于“已附着”）。
        window_ref_outstanding: Cell<bool>,
    }

    /// 创建调用期间的临时上下文（仅 CreateWindowExW 栈存活；不放进窗口槽）。
    #[repr(C)]
    struct CreateContext {
        signals: Rc<WindowSignals>,
        /// WM_NCCREATE 观察到的 HWND（失败后确认是否存在用）。
        hwnd: Cell<isize>,
        /// canonical slot 安装**确认**后才置 true（不是“任一半成功”）。
        attached: Cell<bool>,
        /// 唯一 `R_win` raw（历史字段名复用；不新增字段）。
        raw_window_ref: Cell<*const WindowSignals>,
    }

    /// 隐藏绘图的 GDI 资源；每次成功获取后立即登记，释放时逐项确认并清除字段。
    #[derive(Clone, Copy, Default)]
    struct GdiResources {
        screen_dc: Option<HDC>,
        mem_dc: Option<HDC>,
        bitmap: Option<HBITMAP>,
        /// SelectObject 返回的旧对象；释放前必须先恢复。
        old_obj: Option<HGDIOBJ>,
    }

    impl GdiResources {
        fn is_empty(&self) -> bool {
            self.screen_dc.is_none()
                && self.mem_dc.is_none()
                && self.bitmap.is_none()
                && self.old_obj.is_none()
        }
    }

    /// 单个 opaque key 的 typed 原生资源。
    struct WindowResources {
        hwnd: Option<HWND>,
        rect: PhysicalRect,
        border_px: u8,
        /// show 成功后才置 true；健康复查据此区分“合法 WS_VISIBLE”与意外隐藏/显示。
        expected_visible: bool,
        /// 资源侧 creator 强引用（`R_res`）。
        signals: Option<Rc<WindowSignals>>,
        signals_ptr: *const WindowSignals,
        /// 唯一 `R_win` raw；canonical slot 是它的镜像（仅在正面 OldGone 后回收）。
        window_ref_raw: *const WindowSignals,
        gdi: Option<GdiResources>,
        /// 最后窗口 unregister 失败后的无 HWND/GDI 残留记录（类注册仍保留）。
        tombstone: bool,
    }

    /// 每个适配器独有的类注册与 opaque key 分配。
    struct NativeState {
        class_name: Vec<u16>,
        class_registered: bool,
        hinstance: HINSTANCE,
        windows: HashMap<u64, WindowResources>,
        next_key: u64,
    }

    impl Default for NativeState {
        fn default() -> Self {
            Self {
                class_name: Vec::new(),
                class_registered: false,
                hinstance: HINSTANCE(ptr::null_mut::<c_void>()),
                windows: HashMap::new(),
                next_key: 1,
            }
        }
    }

    /// 私有真实 Windows 后端；只由 `RegionBorderManager` 的单一 owner 线程驱动。
    pub(crate) struct WindowsBorderNative {
        adapter_id: u64,
        owner: Option<ThreadId>,
    }

    impl WindowsBorderNative {
        /// 空构造：只分配普通 ID；无 Win32 调用、无句柄、无消息队列。
        pub(crate) fn new() -> Self {
            Self {
                adapter_id: NEXT_ADAPTER_ID.fetch_add(1, Ordering::Relaxed),
                owner: None,
            }
        }

        /// 首次 fallible 调用绑定 owner 线程；之后拒绝静默重绑。
        fn check_owner(&mut self) -> Result<(), NativeError> {
            let current = thread::current().id();
            match self.owner {
                Some(owner) if owner == current => Ok(()),
                Some(_) => Err(NativeError(
                    "WindowsBorderNative 跨线程调用（拒绝静默重绑）".into(),
                )),
                None => {
                    self.owner = Some(current);
                    Ok(())
                }
            }
        }

        /// `wait_wakeup` 不能返回 Err：所有权/等待失效在 callback 之外 panic，
        /// 进入既有 owner-death 路径。
        fn bind_owner_or_panic(&mut self) {
            let current = thread::current().id();
            match self.owner {
                Some(owner) if owner == current => {}
                Some(_) => panic!("WindowsBorderNative::wait_wakeup 跨线程调用（owner-failure）"),
                None => self.owner = Some(current),
            }
        }

        /// 注册/复用本适配器唯一窗口类，返回（类名, hInstance）。GetModuleHandleW/
        /// RegisterClassW 不产生窗口回调；仍不持 TLS 借用执行。
        fn ensure_class(&self) -> Result<(Vec<u16>, HINSTANCE), NativeError> {
            let existing = ADAPTER_STATES.with(|cell| {
                let map = cell.borrow();
                map.get(&self.adapter_id).and_then(|state| {
                    if state.class_registered {
                        Some((state.class_name.clone(), state.hinstance))
                    } else {
                        None
                    }
                })
            });
            if let Some(found) = existing {
                return Ok(found);
            }
            let module = unsafe { GetModuleHandleW(PCWSTR::null()) }
                .map_err(|e| NativeError(format!("GetModuleHandleW 失败: {e}")))?;
            let hinstance: HINSTANCE = module.into();
            let class_name = wide_null(&format!("SR007_BORDER_ADAPTER_{}", self.adapter_id));
            let window_class = WNDCLASSW {
                lpfnWndProc: Some(border_wndproc),
                hInstance: hinstance,
                lpszClassName: PCWSTR::from_raw(class_name.as_ptr()),
                cbWndExtra: size_of::<*const WindowSignals>() as i32,
                ..Default::default()
            };
            let atom = unsafe { RegisterClassW(&window_class) };
            if atom == 0 {
                return Err(NativeError(format!(
                    "RegisterClassW 失败（GetLastError={}）",
                    unsafe { GetLastError() }.0
                )));
            }
            let result = ADAPTER_STATES.with(|cell| {
                let mut map = cell.borrow_mut();
                let state = map.entry(self.adapter_id).or_default();
                if state.class_registered {
                    (state.class_name.clone(), state.hinstance)
                } else {
                    state.class_name = class_name.clone();
                    state.hinstance = hinstance;
                    state.class_registered = true;
                    (class_name, hinstance)
                }
            });
            Ok(result)
        }

        /// 创建成功后立即登记 typed 资源并返回 opaque key（不显示、不提前 affinity）。
        fn insert_window(
            &self,
            hwnd: HWND,
            rect: PhysicalRect,
            border_px: u8,
            signals: Rc<WindowSignals>,
            raw: *const WindowSignals,
        ) -> Result<u64, NativeError> {
            let signals_ptr = Rc::as_ptr(&signals);
            ADAPTER_STATES.with(|cell| {
                let mut map = cell.borrow_mut();
                let state = map.entry(self.adapter_id).or_default();
                let key = state.next_key;
                state.next_key = key
                    .checked_add(1)
                    .ok_or_else(|| NativeError("边框原生 key 溢出".into()))?;
                state.windows.insert(
                    key,
                    WindowResources {
                        hwnd: Some(hwnd),
                        rect,
                        border_px,
                        expected_visible: false,
                        signals: Some(signals),
                        signals_ptr,
                        window_ref_raw: raw,
                        gdi: None,
                        tombstone: false,
                    },
                );
                Ok(key)
            })
        }

        /// 短借用 TLS 复制类名/HINSTANCE 为 locals；随后 Win32 调用不持 TLS 借用。
        fn own_class_locals(&self) -> Option<(Vec<u16>, HINSTANCE)> {
            ADAPTER_STATES.with(|cell| {
                let map = cell.borrow();
                map.get(&self.adapter_id).and_then(|state| {
                    if state.class_registered {
                        Some((state.class_name.clone(), state.hinstance))
                    } else {
                        None
                    }
                })
            })
        }

        /// 自有窗口判定：正确类/模块 + checked canonical + !destroyed + IsWindow。
        fn own_window_is_live(
            &self,
            hwnd: HWND,
            signals_ptr: *const WindowSignals,
            signals: &WindowSignals,
        ) -> bool {
            let Some((class_name, hinstance)) = self.own_class_locals() else {
                return false;
            };
            window_is_live(hwnd, signals_ptr, signals, &class_name, hinstance)
        }

        /// 短借用 TLS 取本地 typed handles/强引用；调用方随后释放借用再执行 Win32。
        fn snapshot_live(
            &self,
            key: u64,
        ) -> Result<
            (
                HWND,
                PhysicalRect,
                u8,
                bool,
                *const WindowSignals,
                Rc<WindowSignals>,
            ),
            NativeError,
        > {
            ADAPTER_STATES.with(|cell| {
                let map = cell.borrow();
                let state = map
                    .get(&self.adapter_id)
                    .ok_or_else(|| NativeError("Windows 适配器状态缺失".into()))?;
                let res = state
                    .windows
                    .get(&key)
                    .ok_or_else(|| NativeError("未知原生边框 key".into()))?;
                if res.tombstone {
                    return Err(NativeError("原生记录处于类清理 tombstone".into()));
                }
                let hwnd = res
                    .hwnd
                    .ok_or_else(|| NativeError("原生窗口已确认不存在".into()))?;
                let signals = res
                    .signals
                    .clone()
                    .ok_or_else(|| NativeError("原生窗口信号登记缺失".into()))?;
                Ok((
                    hwnd,
                    res.rect,
                    res.border_px,
                    res.expected_visible,
                    res.signals_ptr,
                    signals,
                ))
            })
        }

        /// 短借用 TLS 更新单个登记；闭包内禁止任何 Win32 调用。
        fn with_window_mut<T>(
            &self,
            key: u64,
            update: impl FnOnce(&mut WindowResources) -> T,
        ) -> Result<T, NativeError> {
            ADAPTER_STATES.with(|cell| {
                let mut map = cell.borrow_mut();
                let state = map
                    .get_mut(&self.adapter_id)
                    .ok_or_else(|| NativeError("Windows 适配器状态缺失".into()))?;
                let res = state
                    .windows
                    .get_mut(&key)
                    .ok_or_else(|| NativeError("未知原生边框 key".into()))?;
                Ok(update(res))
            })
        }

        /// 记录一次新获取的 GDI 资源（先记账，再做下一项可失败操作）。
        fn with_gdi_mut(
            &self,
            key: u64,
            update: impl FnOnce(&mut GdiResources),
        ) -> Result<(), NativeError> {
            self.with_window_mut(key, |res| {
                let gdi = res.gdi.get_or_insert_with(GdiResources::default);
                update(gdi);
            })
        }

        /// 快照 GDI -> 释放借用 -> 逐项释放（恢复旧选中 -> 删 bitmap -> 删 DC ->
        /// ReleaseDC）-> 重新借用写回剩余所有权。
        fn cleanup_gdi_tls(&self, key: u64) -> Result<(), NativeError> {
            let current = ADAPTER_STATES.with(|cell| {
                let map = cell.borrow();
                map.get(&self.adapter_id)
                    .and_then(|state| state.windows.get(&key))
                    .and_then(|res| res.gdi)
            });
            let Some(gdi) = current else {
                return Ok(());
            };
            let (remaining, outcome) = cleanup_gdi(gdi);
            self.with_window_mut(key, |res| {
                res.gdi = if remaining.is_empty() {
                    None
                } else {
                    Some(remaining)
                };
            })?;
            outcome.map_err(NativeError)
        }

        /// 已确认窗口消失后回收 window-owned Rc（一次性 claim）；若确认可回收却
        /// 缺少指针则 fail closed（不能在 callback 内发生，destroy 在 callback 外）。
        fn reclaim_window_ref(&self, key: u64) -> Result<(), NativeError> {
            let (raw, claimed) = self.with_window_mut(key, |res| {
                let claimed = res
                    .signals
                    .as_ref()
                    .map(|signals| signals.window_ref_outstanding.replace(false))
                    .unwrap_or(false);
                (res.window_ref_raw, claimed)
            })?;
            if !claimed {
                return Ok(());
            }
            if raw.is_null() {
                panic!("WindowsBorderNative: 窗口引用确认可回收但缺少登记指针（fail closed）");
            }
            self.with_window_mut(key, |res| {
                res.window_ref_raw = ptr::null();
            })?;
            unsafe {
                drop(Rc::from_raw(raw));
            }
            Ok(())
        }

        /// 最后一个窗口的类收尾：成功才移除记录；失败保留无 HWND/GDI 的 tombstone
        /// 与类注册，返回 Err 供既有 policy 继续重试剩余清理。
        fn finish_class_if_last(&self, key: u64) -> Result<(), NativeError> {
            let info = ADAPTER_STATES.with(
                |cell| -> Result<Option<(usize, bool, Vec<u16>, HINSTANCE)>, NativeError> {
                    let map = cell.borrow();
                    let Some(state) = map.get(&self.adapter_id) else {
                        return Ok(None);
                    };
                    let Some(_) = state.windows.get(&key) else {
                        return Ok(None);
                    };
                    Ok(Some((
                        state.windows.len(),
                        state.class_registered,
                        state.class_name.clone(),
                        state.hinstance,
                    )))
                },
            )?;
            let Some((window_count, class_registered, class_name, hinstance)) = info else {
                return Ok(());
            };
            if window_count > 1 || !class_registered {
                ADAPTER_STATES.with(|cell| {
                    if let Some(state) = cell.borrow_mut().get_mut(&self.adapter_id) {
                        state.windows.remove(&key);
                    }
                });
                return Ok(());
            }
            let unregister =
                unsafe { UnregisterClassW(PCWSTR::from_raw(class_name.as_ptr()), Some(hinstance)) };
            match unregister {
                Ok(()) => {
                    ADAPTER_STATES.with(|cell| {
                        if let Some(state) = cell.borrow_mut().get_mut(&self.adapter_id) {
                            state.class_registered = false;
                            state.windows.remove(&key);
                        }
                    });
                    Ok(())
                }
                Err(e) => {
                    ADAPTER_STATES.with(|cell| {
                        if let Some(state) = cell.borrow_mut().get_mut(&self.adapter_id) {
                            if let Some(res) = state.windows.get_mut(&key) {
                                res.hwnd = None;
                                res.gdi = None;
                                res.signals = None;
                                res.signals_ptr = ptr::null();
                                res.window_ref_raw = ptr::null();
                                res.tombstone = true;
                            }
                        }
                    });
                    Err(NativeError(format!(
                        "UnregisterClassW 失败（保留类 tombstone 供 policy 重试）: {e}"
                    )))
                }
            }
        }

        fn query_build_impl(&mut self) -> Result<u32, NativeError> {
            self.check_owner()?;
            let ntdll = wide_null("ntdll.dll");
            let module = unsafe { GetModuleHandleW(PCWSTR::from_raw(ntdll.as_ptr())) }
                .map_err(|e| NativeError(format!("GetModuleHandleW(ntdll.dll) 失败: {e}")))?;
            let proc =
                unsafe { GetProcAddress(module, PCSTR::from_raw(b"RtlGetVersion\0".as_ptr())) }
                    .ok_or_else(|| NativeError("GetProcAddress(RtlGetVersion) 返回空".into()))?;
            let rtl_get_version: RtlGetVersionFn = unsafe { transmute(proc) };
            let mut info: OsVersionInfoW = unsafe { zeroed() };
            info.dw_os_version_info_size = size_of::<OsVersionInfoW>() as u32;
            let status = unsafe { rtl_get_version(&mut info) };
            if status.0 < 0 {
                return Err(NativeError(format!(
                    "RtlGetVersion 失败（NTSTATUS 0x{:08X}）",
                    status.0 as u32
                )));
            }
            Ok(info.dw_build_number)
        }

        fn is_composition_enabled_impl(&mut self) -> Result<bool, NativeError> {
            self.check_owner()?;
            let enabled = unsafe { DwmIsCompositionEnabled() }
                .map_err(|e| NativeError(format!("DwmIsCompositionEnabled 失败: {e}")))?;
            Ok(enabled.as_bool())
        }

        fn create_hidden_border_impl(
            &mut self,
            spec: &BorderWindowSpec,
        ) -> Result<NativeWindow, NativeError> {
            self.check_owner()?;
            let _dpi = DpiGuard::enter()?;
            validate_spec(spec)?;
            let (class_name, hinstance) = self.ensure_class()?;
            let signals = Rc::new(WindowSignals::default());
            let context = Box::new(CreateContext {
                signals: Rc::clone(&signals),
                hwnd: Cell::new(0),
                attached: Cell::new(false),
                raw_window_ref: Cell::new(ptr::null()),
            });
            let title = [0u16];
            let result = unsafe {
                CreateWindowExW(
                    WINDOW_EX_STYLE(spec.ex_styles),
                    PCWSTR::from_raw(class_name.as_ptr()),
                    PCWSTR::from_raw(title.as_ptr()),
                    WINDOW_STYLE(spec.style),
                    spec.rect.x,
                    spec.rect.y,
                    spec.rect.width,
                    spec.rect.height,
                    None,
                    None,
                    Some(hinstance),
                    Some(&*context as *const CreateContext as *const c_void),
                )
            };
            match result {
                Ok(hwnd) => {
                    let attached = context.attached.get();
                    let raw = context.raw_window_ref.get();
                    let outstanding = signals.window_ref_outstanding.get();
                    if attached
                        && !raw.is_null()
                        && outstanding
                        && !signals.destroyed.get()
                        && unsafe { IsWindow(Some(hwnd)) }.as_bool()
                    {
                        let key =
                            match self.insert_window(hwnd, spec.rect, spec.border_px, signals, raw) {
                                Ok(key) => key,
                                Err(_) => panic!(
                                    "WindowsBorderNative: 窗口已创建但 opaque key 登记失败（fail closed）"
                                ),
                            };
                        return Ok(NativeWindow(key));
                    }
                    // Ok anomaly：绝不返回 hidden Ok / 交给 policy Show；先登记 hidden
                    // 既有 key 跟踪 hwnd/raw/signals，再在 callback 外 owner-Fault。
                    if self
                        .insert_window(
                            hwnd,
                            spec.rect,
                            spec.border_px,
                            Rc::clone(&signals),
                            raw,
                        )
                        .is_err()
                    {
                        panic!(
                            "WindowsBorderNative: 创建异常但 hidden key 登记失败（fail closed）"
                        );
                    }
                    panic!(
                        "WindowsBorderNative: CreateWindowExW 成功但 canonical 未确认（hidden 记录后 owner-Fault）"
                    );
                }
                Err(error) => {
                    let observed = context.hwnd.get();
                    let outstanding = signals.window_ref_outstanding.get();
                    let raw = context.raw_window_ref.get();
                    let window_exists = observed != 0
                        && unsafe { IsWindow(Some(HWND(observed as *mut c_void))) }.as_bool();
                    if !window_exists {
                        // 正面无窗口：outstanding/raw 有效则回收；不一致则 fail closed。
                        if outstanding {
                            if raw.is_null() {
                                panic!(
                                    "WindowsBorderNative: 窗口已不存在但缺少窗口引用指针（fail closed）"
                                );
                            }
                            signals.window_ref_outstanding.set(false);
                            unsafe { drop(Rc::from_raw(raw)) };
                        }
                        return Err(NativeError(format!(
                            "CreateWindowExW 失败（窗口已确认不存在）: {error}"
                        )));
                    }
                    let hwnd = HWND(observed as *mut c_void);
                    if signals.destroyed.get() {
                        // 已知 OldGone（NC 已处理）：回收 saved raw 后普通 Err。
                        if outstanding {
                            if raw.is_null() {
                                panic!(
                                    "WindowsBorderNative: NC OldGone 但缺少窗口引用指针（fail closed）"
                                );
                            }
                            signals.window_ref_outstanding.set(false);
                            unsafe { drop(Rc::from_raw(raw)) };
                        }
                        return Err(NativeError(format!(
                            "CreateWindowExW 失败（NC 已确认 OldGone）: {error}"
                        )));
                    }
                    // 仍可能存活/未确认：先登记 hidden 既有 key，再在 callback 外 owner-Fault；
                    // policy 永远拿不到 public key，不会 Show。
                    if self
                        .insert_window(
                            hwnd,
                            spec.rect,
                            spec.border_px,
                            Rc::clone(&signals),
                            raw,
                        )
                        .is_err()
                    {
                        panic!(
                            "WindowsBorderNative: 创建失败但 hidden key 登记失败（fail closed）"
                        );
                    }
                    panic!(
                        "WindowsBorderNative: CreateWindowExW 失败但窗口仍存在（hidden 记录后 owner-Fault）"
                    );
                }
            }
        }

        fn set_exclusion_impl(&mut self, window: NativeWindow) -> Result<(), NativeError> {
            self.check_owner()?;
            let _dpi = DpiGuard::enter()?;
            let key = window.0;
            let (hwnd, rect, border_px, _expected, signals_ptr, signals) =
                self.snapshot_live(key)?;
            if !self.own_window_is_live(hwnd, signals_ptr, &signals) {
                return Err(NativeError("设置排除前窗口身份已失效".into()));
            }
            if unsafe { IsWindowVisible(hwnd) }.as_bool() {
                return Err(NativeError("设置排除前窗口已可见（协议违规）".into()));
            }
            // 本后端只初始化一次；重复调用不能让旧部分资源被覆盖。
            if self.with_window_mut(key, |res| res.gdi.is_some())? {
                return Err(NativeError("隐藏绘图资源已存在（拒绝重复初始化）".into()));
            }
            let _ = pixel_bytes(rect)?;

            let screen_dc = unsafe { GetDC(None) };
            if screen_dc.is_invalid() {
                return Err(NativeError("GetDC 失败".into()));
            }
            self.with_gdi_mut(key, |gdi| gdi.screen_dc = Some(screen_dc))?;

            let mem_dc = unsafe { CreateCompatibleDC(Some(screen_dc)) };
            if mem_dc.is_invalid() {
                return Err(NativeError("CreateCompatibleDC 失败".into()));
            }
            self.with_gdi_mut(key, |gdi| gdi.mem_dc = Some(mem_dc))?;

            let mut bmi = BITMAPINFO::default();
            bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            bmi.bmiHeader.biWidth = rect.width;
            bmi.bmiHeader.biHeight = -rect.height;
            bmi.bmiHeader.biPlanes = 1;
            bmi.bmiHeader.biBitCount = 32;
            bmi.bmiHeader.biCompression = BI_RGB.0;
            let mut bits: *mut c_void = ptr::null_mut();
            let bitmap =
                unsafe { CreateDIBSection(Some(mem_dc), &bmi, DIB_RGB_COLORS, &mut bits, None, 0) }
                    .map_err(|e| NativeError(format!("CreateDIBSection 失败: {e}")))?;
            // 成功返回 bitmap 后**先登记所有权**，再判 bits；失败交给统一 cleanup。
            self.with_gdi_mut(key, |gdi| gdi.bitmap = Some(bitmap))?;
            if bits.is_null() {
                return Err(NativeError("CreateDIBSection 未返回像素指针".into()));
            }

            let old_obj = unsafe { SelectObject(mem_dc, HGDIOBJ(bitmap.0)) };
            if old_obj.is_invalid() {
                return Err(NativeError("SelectObject(DIB) 失败".into()));
            }
            self.with_gdi_mut(key, |gdi| gdi.old_obj = Some(old_obj))?;

            // 顶向下 32bpp 预乘 BGRA：内部全透明，环带 #4f7cff 不透明。
            unsafe { fill_bgra(bits, rect, border_px) };
            let size = SIZE {
                cx: rect.width,
                cy: rect.height,
            };
            let src = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            unsafe {
                UpdateLayeredWindow(
                    hwnd,
                    Some(screen_dc),
                    None,
                    Some(&size as *const SIZE),
                    Some(mem_dc),
                    Some(&src as *const POINT),
                    COLORREF(0),
                    Some(&blend as *const BLENDFUNCTION),
                    ULW_ALPHA,
                )
            }
            .map_err(|e| NativeError(format!("UpdateLayeredWindow 失败: {e}")))?;

            // 上传成功后才设置排除；失败由 policy 统一销毁/重试。
            unsafe { SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE) }
                .map_err(|e| NativeError(format!("SetWindowDisplayAffinity(0x11) 失败: {e}")))?;

            // 上传后释放绘图临时资源；失败保留剩余字段供 destroy 重试。
            self.cleanup_gdi_tls(key)
        }

        fn get_exclusion_impl(&mut self, window: NativeWindow) -> Result<u32, NativeError> {
            self.check_owner()?;
            let key = window.0;
            let (hwnd, _rect, _border, _expected, signals_ptr, signals) =
                self.snapshot_live(key)?;
            if !self.own_window_is_live(hwnd, signals_ptr, &signals) {
                return Err(NativeError("读取排除前窗口身份已失效".into()));
            }
            let mut affinity = 0u32;
            unsafe { GetWindowDisplayAffinity(hwnd, &mut affinity) }
                .map_err(|e| NativeError(format!("GetWindowDisplayAffinity 失败: {e}")))?;
            Ok(affinity)
        }

        fn show_no_activate_impl(&mut self, window: NativeWindow) -> Result<(), NativeError> {
            self.check_owner()?;
            let _dpi = DpiGuard::enter()?;
            let key = window.0;
            let (hwnd, rect, _border, _expected, signals_ptr, signals) = self.snapshot_live(key)?;
            if !self.own_window_is_live(hwnd, signals_ptr, &signals) {
                return Err(NativeError("显示前窗口身份已失效".into()));
            }
            // ShowWindow 返回“此前可见性”而非成功/失败；不得把 FALSE 当错误。
            let _prior_visibility = unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            unsafe {
                SetWindowPos(
                    hwnd,
                    Some(HWND_TOPMOST),
                    rect.x,
                    rect.y,
                    rect.width,
                    rect.height,
                    SWP_NOACTIVATE | SWP_NOOWNERZORDER,
                )
            }
            .map_err(|e| NativeError(format!("SetWindowPos(TOPMOST) 失败: {e}")))?;
            if !unsafe { IsWindowVisible(hwnd) }.as_bool() {
                return Err(NativeError("显示后窗口仍不可见".into()));
            }
            let mut actual = RECT::default();
            unsafe { GetWindowRect(hwnd, &mut actual) }
                .map_err(|e| NativeError(format!("显示后 GetWindowRect 失败: {e}")))?;
            let actual_rect = rect_from(actual)?;
            if actual_rect != rect {
                return Err(NativeError(format!(
                    "显示后物理矩形不符（期望 {rect:?}，实际 {actual_rect:?}）"
                )));
            }
            self.with_window_mut(key, |res| res.expected_visible = true)?;
            Ok(())
        }

        fn health_snapshot_impl(
            &mut self,
            window: NativeWindow,
        ) -> Result<BorderHealth, NativeError> {
            self.check_owner()?;
            let _dpi = DpiGuard::enter()?;
            let key = window.0;
            let (hwnd, rect, _border, expected_visible, signals_ptr, signals) =
                self.snapshot_live(key)?;
            if !self.own_window_is_live(hwnd, signals_ptr, &signals) {
                return Ok(BorderHealth {
                    window_alive: false,
                    styles_match: false,
                    rect,
                    dwm_enabled: false,
                    affinity: 0,
                });
            }
            let actual_visible = unsafe { IsWindowVisible(hwnd) }.as_bool();
            if actual_visible != expected_visible {
                // 意外隐藏/显示必须不健康；由 policy 映射为 ProbeError 故障。
                return Err(NativeError(format!(
                    "窗口可见性与期望不符（期望 {expected_visible}，实际 {actual_visible}）"
                )));
            }
            let style = unsafe { GetWindowLongPtrW(hwnd, GWL_STYLE) } as u32;
            let ex_style = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
            // 正常显示后允许合法 WS_VISIBLE；其余普通样式必须精确 WS_POPUP。
            let styles_match =
                (style & !WS_VISIBLE.0) == WS_POPUP.0 && ex_style == super::BORDER_WINDOW_EX_STYLES;
            let mut actual = RECT::default();
            unsafe { GetWindowRect(hwnd, &mut actual) }
                .map_err(|e| NativeError(format!("健康 GetWindowRect 失败: {e}")))?;
            let actual_rect = rect_from(actual)?;
            let dwm_enabled = unsafe { DwmIsCompositionEnabled() }
                .map_err(|e| NativeError(format!("健康 DWM 查询失败: {e}")))?
                .as_bool();
            let mut affinity = 0u32;
            unsafe { GetWindowDisplayAffinity(hwnd, &mut affinity) }
                .map_err(|e| NativeError(format!("健康 affinity 查询失败: {e}")))?;
            Ok(BorderHealth {
                window_alive: true,
                styles_match,
                rect: actual_rect,
                dwm_enabled,
                affinity,
            })
        }

        fn destroy_impl(&mut self, window: NativeWindow) -> Result<(), NativeError> {
            self.check_owner()?;
            let key = window.0;
            let snapshot: Option<DestroySnapshot> =
                ADAPTER_STATES.with(|cell| -> Result<Option<DestroySnapshot>, NativeError> {
                    let map = cell.borrow();
                    let Some(state) = map.get(&self.adapter_id) else {
                        return Ok(None);
                    };
                    let Some(res) = state.windows.get(&key) else {
                        return Ok(None);
                    };
                    Ok(Some(DestroySnapshot {
                        hwnd: res.hwnd,
                        signals: res.signals.clone(),
                        signals_ptr: res.signals_ptr,
                        tombstone: res.tombstone,
                    }))
                })?;
            let Some(snapshot) = snapshot else {
                // key 不存在 = 已确认清理；幂等成功。
                return Ok(());
            };
            if snapshot.tombstone {
                return self.finish_class_if_last(key);
            }
            if let Some(hwnd) = snapshot.hwnd {
                let Some(signals) = snapshot.signals.as_ref() else {
                    return Err(NativeError("原生窗口登记缺少 signals（不确认清理）".into()));
                };
                // 正面 OldGone 优先；仅此可清 HWND/回收。identity 不匹配不等于 OldGone。
                let positive_old_gone = signals.destroyed.get()
                    || !unsafe { IsWindow(Some(hwnd)) }.as_bool();
                if positive_old_gone {
                    self.with_window_mut(key, |res| res.hwnd = None)?;
                } else {
                    // 活跃销毁前置：正确类/模块 + checked canonical + !destroyed + IsWindow。
                    if !self.own_window_is_live(hwnd, snapshot.signals_ptr, signals) {
                        return Err(NativeError(
                            "原生窗口身份不明（不活跃销毁；保留所有权，等待正面 OldGone）"
                                .into(),
                        ));
                    }
                    let _ = unsafe { DestroyWindow(hwnd) };
                    // DestroyWindow 之后使用同一 positive OldGone 谓词；不再触碰可能复用的 HWND。
                    let positive_after = signals.destroyed.get()
                        || !unsafe { IsWindow(Some(hwnd)) }.as_bool();
                    if !positive_after {
                        return Err(NativeError(
                            "DestroyWindow 未确认窗口消失（保留所有权）".into(),
                        ));
                    }
                    self.with_window_mut(key, |res| res.hwnd = None)?;
                }
            }
            self.reclaim_window_ref(key)?;
            self.cleanup_gdi_tls(key)?;
            self.finish_class_if_last(key)
        }

        fn pump_messages(&self) {
            for _ in 0..MAX_PUMP_MESSAGES {
                let mut msg = MSG::default();
                let has_message =
                    unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE) }.as_bool();
                if !has_message {
                    return;
                }
                if msg.message == WM_QUIT {
                    // 正常销毁绝不 PostQuitMessage；意外 WM_QUIT 在 callback 之外
                    // 进入 owner-failure（不是静默吞掉）。
                    panic!("WindowsBorderNative: 意外 WM_QUIT（owner-failure）");
                }
                unsafe {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }

        /// 扫描本适配器窗口的 Cell 信号；具名系统消息优先，样式/位置/意外销毁
        /// 合并为一个复查 wake（复用 System variant，documented revalidation kind）。
        fn take_pending_wake(&self) -> Option<NativeWake> {
            let signals: Vec<Rc<WindowSignals>> = ADAPTER_STATES.with(|cell| {
                let map = cell.borrow();
                map.get(&self.adapter_id)
                    .map(|state| {
                        state
                            .windows
                            .values()
                            .filter_map(|res| res.signals.clone())
                            .collect()
                    })
                    .unwrap_or_default()
            });
            let mut event = SIGNAL_NONE;
            let mut needs_recheck = false;
            for signals in signals {
                let current = signals.system_event.replace(SIGNAL_NONE);
                if current != SIGNAL_NONE && event == SIGNAL_NONE {
                    event = current;
                }
                if signals.needs_recheck.replace(false) {
                    needs_recheck = true;
                }
            }
            if event != SIGNAL_NONE {
                return Some(NativeWake::System(map_signal(event)));
            }
            if needs_recheck {
                // variant 对策略无意义；这是“要求重查”的合并表示，不是声称发生
                // 了真实的显示器切换。
                return Some(NativeWake::System(SystemEvent::DisplayChange));
            }
            None
        }

        fn wait_wakeup_impl(&mut self, max_wait: Duration) -> NativeWake {
            self.bind_owner_or_panic();
            let deadline = Instant::now() + max_wait;
            loop {
                // 零预算也至少非阻塞泵一次；所有 Dispatch 前均已释放 TLS 借用。
                self.pump_messages();
                if let Some(wake) = self.take_pending_wake() {
                    return wake;
                }
                let now = Instant::now();
                if now >= deadline {
                    return NativeWake::Timer;
                }
                let remaining = deadline - now;
                let millis = remaining.as_millis();
                if millis == 0 {
                    return NativeWake::Timer;
                }
                let wait_ms = millis.min(u32::MAX as u128) as u32;
                let result = unsafe {
                    MsgWaitForMultipleObjectsEx(None, wait_ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE)
                };
                if result == WAIT_OBJECT_0 {
                    continue;
                }
                if result == WAIT_TIMEOUT {
                    return NativeWake::Timer;
                }
                if result == WAIT_FAILED {
                    panic!(
                        "WindowsBorderNative: MsgWaitForMultipleObjectsEx 失败（owner-failure）"
                    );
                }
                panic!(
                    "WindowsBorderNative: MsgWaitForMultipleObjectsEx 意外返回 {result:?}（owner-failure）"
                );
            }
        }
    }

    impl BorderNative for WindowsBorderNative {
        fn query_build(&mut self) -> Result<u32, NativeError> {
            self.query_build_impl()
        }

        fn is_composition_enabled(&mut self) -> Result<bool, NativeError> {
            self.is_composition_enabled_impl()
        }

        fn create_hidden_border(
            &mut self,
            spec: &BorderWindowSpec,
        ) -> Result<NativeWindow, NativeError> {
            self.create_hidden_border_impl(spec)
        }

        fn set_exclusion(&mut self, window: NativeWindow) -> Result<(), NativeError> {
            self.set_exclusion_impl(window)
        }

        fn get_exclusion(&mut self, window: NativeWindow) -> Result<u32, NativeError> {
            self.get_exclusion_impl(window)
        }

        fn show_no_activate(&mut self, window: NativeWindow) -> Result<(), NativeError> {
            self.show_no_activate_impl(window)
        }

        fn destroy(&mut self, window: NativeWindow) -> Result<(), NativeError> {
            self.destroy_impl(window)
        }

        fn health_snapshot(&mut self, window: NativeWindow) -> Result<BorderHealth, NativeError> {
            self.health_snapshot_impl(window)
        }

        fn wait_wakeup(&mut self, max_wait: Duration) -> NativeWake {
            self.wait_wakeup_impl(max_wait)
        }
    }

    impl Drop for WindowsBorderNative {
        fn drop(&mut self) {
            // §6.1：unwinding Drop 必须立即返回；owner-Fault 尚未发布，禁止任何清理。
            if std::thread::panicking() {
                return;
            }
            // 错线程 Drop 不调用任何 Win32；owner-thread teardown 仅 best-effort，
            // 不制造显式清理确认。
            if self.owner != Some(thread::current().id()) {
                return;
            }
            let state = ADAPTER_STATES
                .try_with(|cell| cell.borrow_mut().remove(&self.adapter_id))
                .ok()
                .flatten();
            let Some(state) = state else {
                return;
            };
            // 复制 bootstrap 类 locals 到栈上（不持 TLS）；随后逐记录 best-effort。
            let class_registered = state.class_registered;
            let class_name = state.class_name;
            let hinstance = state.hinstance;
            for (_key, res) in state.windows {
                if res.tombstone {
                    continue;
                }
                let hwnd = res.hwnd;
                let mut positive = match hwnd {
                    None => true,
                    Some(h) => res
                        .signals
                        .as_ref()
                        .map(|signals| signals.destroyed.get())
                        .unwrap_or(false)
                        || !unsafe { IsWindow(Some(h)) }.as_bool(),
                };
                if !positive {
                    if let (Some(h), Some(signals)) = (hwnd, res.signals.as_ref()) {
                        if class_registered
                            && window_is_live(
                                h,
                                res.signals_ptr,
                                signals,
                                &class_name,
                                hinstance,
                            )
                        {
                            let _ = unsafe { DestroyWindow(h) };
                            positive = signals.destroyed.get()
                                || !unsafe { IsWindow(Some(h)) }.as_bool();
                        }
                    }
                }
                if positive {
                    if let Some(signals) = res.signals.as_ref() {
                        if signals.window_ref_outstanding.replace(false)
                            && !res.window_ref_raw.is_null()
                        {
                            unsafe {
                                drop(Rc::from_raw(res.window_ref_raw));
                            }
                        }
                    }
                }
                if let Some(gdi) = res.gdi {
                    let _ = cleanup_gdi(gdi);
                }
            }
            if class_registered {
                let _ = unsafe {
                    UnregisterClassW(PCWSTR::from_raw(class_name.as_ptr()), Some(hinstance))
                };
            }
        }
    }

    struct DestroySnapshot {
        hwnd: Option<HWND>,
        signals: Option<Rc<WindowSignals>>,
        signals_ptr: *const WindowSignals,
        tombstone: bool,
    }

    struct DpiGuard {
        previous: DPI_AWARENESS_CONTEXT,
    }

    impl DpiGuard {
        /// 每次相关原生调用使用短生命周期 PMv2 线程上下文，结束恢复旧值。
        fn enter() -> Result<Self, NativeError> {
            let previous = unsafe { GetThreadDpiAwarenessContext() };
            if previous.is_invalid() {
                return Err(NativeError("GetThreadDpiAwarenessContext 失败".into()));
            }
            let replaced =
                unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
            if replaced.is_invalid() {
                return Err(NativeError(
                    "SetThreadDpiAwarenessContext(PMv2) 失败".into(),
                ));
            }
            Ok(Self { previous })
        }
    }

    impl Drop for DpiGuard {
        fn drop(&mut self) {
            let _ = unsafe { SetThreadDpiAwarenessContext(self.previous) };
        }
    }

    /// checked canonical read：Get 前清 last-error；Some(null) 与 API error 区分。
    fn checked_read_canonical(hwnd: HWND) -> Option<*const WindowSignals> {
        unsafe { SetLastError(ERROR_SUCCESS) };
        let value = unsafe { GetWindowLongPtrW(hwnd, CANONICAL_SLOT) };
        let error = unsafe { GetLastError() };
        if error.0 == 0 {
            Some(value as *const WindowSignals)
        } else {
            None
        }
    }

    /// checked canonical install：初始槽 0；确认 old/err/readback 后才报告成功。
    fn checked_install_canonical(hwnd: HWND, raw: *const WindowSignals) -> bool {
        unsafe { SetLastError(ERROR_SUCCESS) };
        let previous = unsafe { SetWindowLongPtrW(hwnd, CANONICAL_SLOT, raw as isize) };
        let error = unsafe { GetLastError() };
        previous == 0
            && error.0 == 0
            && matches!(checked_read_canonical(hwnd), Some(value) if value == raw)
    }

    /// checked canonical clear：old identity/err/readback 0 全部确认才成功。
    fn checked_clear_canonical(hwnd: HWND, expected: *const WindowSignals) -> bool {
        unsafe { SetLastError(ERROR_SUCCESS) };
        let previous = unsafe { SetWindowLongPtrW(hwnd, CANONICAL_SLOT, 0) };
        let error = unsafe { GetLastError() };
        previous == (expected as isize)
            && previous != 0
            && error.0 == 0
            && matches!(checked_read_canonical(hwnd), Some(value) if value.is_null())
    }

    /// 正确类/模块身份：调用方已复制 class locals；本函数不持 TLS 借用。
    fn class_matches(hwnd: HWND, class_name: &[u16], hinstance: HINSTANCE) -> bool {
        let mut buffer = [0u16; 256];
        let length = unsafe { GetClassNameW(hwnd, &mut buffer) };
        if length <= 0 {
            return false;
        }
        let length = length as usize;
        let expected_len = class_name
            .last()
            .copied()
            .filter(|last| *last == 0)
            .map(|_| class_name.len() - 1)
            .unwrap_or(class_name.len());
        let expected = &class_name[..expected_len];
        if length != expected_len || &buffer[..length] != expected {
            return false;
        }
        unsafe { SetLastError(ERROR_SUCCESS) };
        let module = unsafe { GetClassLongPtrW(hwnd, GCLP_HMODULE) };
        let error = unsafe { GetLastError() };
        error.0 == 0 && module == hinstance.0 as usize
    }

    fn canonical_matches(hwnd: HWND, signals_ptr: *const WindowSignals) -> bool {
        matches!(checked_read_canonical(hwnd), Some(value) if value == signals_ptr)
    }

    /// 自有窗口：正确类/模块 → canonical 身份 → 未 destroyed → IsWindow。
    fn window_is_live(
        hwnd: HWND,
        signals_ptr: *const WindowSignals,
        signals: &WindowSignals,
        class_name: &[u16],
        hinstance: HINSTANCE,
    ) -> bool {
        !signals.destroyed.get()
            && unsafe { IsWindow(Some(hwnd)) }.as_bool()
            && class_matches(hwnd, class_name, hinstance)
            && canonical_matches(hwnd, signals_ptr)
    }

    /// 唯一窗口消息回调：只触碰 standalone `Rc<WindowSignals>` 的 Cell；
    /// 不借 TLS、不进 manager、不等待、不跨 extern 边界 unwind。
    unsafe extern "system" fn border_wndproc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_NCCREATE => {
                if lparam.0 != 0 {
                    let create = unsafe { &*(lparam.0 as *const CREATESTRUCTW) };
                    let context_ptr = create.lpCreateParams as *const CreateContext;
                    if !context_ptr.is_null() {
                        let context = unsafe { &*context_ptr };
                        context.hwnd.set(hwnd.0 as isize);
                        // 唯一 window-owned Rc raw 只创建一次；先记责任，再 checked install。
                        let raw = Rc::into_raw(Rc::clone(&context.signals));
                        context.raw_window_ref.set(raw);
                        context.signals.window_ref_outstanding.set(true);
                        if checked_install_canonical(hwnd, raw) {
                            context.attached.set(true);
                            return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
                        }
                        // 未确认：不 drop raw；返回 0 中止，责任交给 Create 错误路径。
                        context.attached.set(false);
                        return LRESULT(0);
                    }
                }
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
            }
            WM_NCDESTROY => {
                let Some(canon) = checked_read_canonical(hwnd) else {
                    return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
                };
                if canon.is_null() {
                    // 不 fallback 到任何 userdata；owner 在正面 OldGone 后回收 saved raw。
                    return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
                }
                // 独立保护性强引用（+1，不是 R_win）。
                unsafe { Rc::increment_strong_count(canon) };
                let rtmp = unsafe { Rc::from_raw(canon) };
                rtmp.destroyed.set(true);
                rtmp.needs_recheck.set(true);
                let cleared = checked_clear_canonical(hwnd, canon);
                let claimed = cleared && rtmp.window_ref_outstanding.replace(false);
                // R_tmp 保护默认处理与嵌套回调；R_win 只在该确认后才在 Default 后释放。
                let result = unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
                if claimed {
                    unsafe { drop(Rc::from_raw(canon)) };
                }
                drop(rtmp);
                result
            }
            WM_DPICHANGED => {
                // 不采用系统建议矩形（物理坐标逐字段保持）；只标记要求重查。
                // 不调用 DefWindowProcW，避免默认处理改变窗口几何。
                with_canonical_signals(hwnd, |signals| {
                    signals.needs_recheck.set(true);
                    signals.system_event.set(SIGNAL_DPI);
                });
                LRESULT(0)
            }
            WM_DWMCOMPOSITIONCHANGED => {
                with_canonical_signals(hwnd, |signals| {
                    signals.system_event.set(SIGNAL_DWM);
                });
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
            }
            WM_DISPLAYCHANGE => {
                with_canonical_signals(hwnd, |signals| {
                    signals.system_event.set(SIGNAL_DISPLAY);
                });
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
            }
            WM_STYLECHANGED | WM_WINDOWPOSCHANGED => {
                // 样式/位置被外部改动：合并为一次“要求重查”，由既有 System wake
                // 承载（variant 无语义）；不新建事件协议。
                with_canonical_signals(hwnd, |signals| {
                    signals.needs_recheck.set(true);
                });
                unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
            }
            _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
        }
    }

    /// 回调只读本类私有 canonical 扩展槽；绝不读取/回退 userdata。
    /// 引用仅在本次闭包调用内有效，不借 TLS、不逃逸、不跨越 WM_NCDESTROY。
    fn with_canonical_signals(hwnd: HWND, action: impl FnOnce(&WindowSignals)) {
        if let Some(raw) = checked_read_canonical(hwnd) {
            if !raw.is_null() {
                let signals = unsafe { &*raw };
                action(signals);
            }
        }
    }

    /// 验证 policy 传入的固定策略载荷与几何算术（不自行改写策略值）。
    fn validate_spec(spec: &BorderWindowSpec) -> Result<(), NativeError> {
        if spec.style != super::BORDER_WINDOW_STYLE {
            return Err(NativeError("边框 style 非固定 WS_POPUP".into()));
        }
        if spec.ex_styles != super::BORDER_WINDOW_EX_STYLES {
            return Err(NativeError("边框扩展样式非固定组合".into()));
        }
        if spec.border_px == 0 || spec.border_px > 2 {
            return Err(NativeError("边框厚度必须为 1–2 物理像素".into()));
        }
        if !spec.hollow {
            return Err(NativeError("边框必须为空心".into()));
        }
        let _ = pixel_bytes(spec.rect)?;
        spec.rect
            .x
            .checked_add(spec.rect.width)
            .ok_or_else(|| NativeError("边框 x/宽度溢出".into()))?;
        spec.rect
            .y
            .checked_add(spec.rect.height)
            .ok_or_else(|| NativeError("边框 y/高度溢出".into()))?;
        Ok(())
    }

    fn pixel_bytes(rect: PhysicalRect) -> Result<usize, NativeError> {
        if rect.width <= 0 || rect.height <= 0 {
            return Err(NativeError("边框尺寸必须为正".into()));
        }
        let pixels = (rect.width as usize)
            .checked_mul(rect.height as usize)
            .ok_or_else(|| NativeError("边框像素数量溢出".into()))?;
        pixels
            .checked_mul(4)
            .ok_or_else(|| NativeError("边框像素字节数溢出".into()))
    }

    fn rect_from(rect: RECT) -> Result<PhysicalRect, NativeError> {
        let width = rect
            .right
            .checked_sub(rect.left)
            .ok_or_else(|| NativeError("窗口矩形宽度溢出".into()))?;
        let height = rect
            .bottom
            .checked_sub(rect.top)
            .ok_or_else(|| NativeError("窗口矩形高度溢出".into()))?;
        Ok(PhysicalRect {
            x: rect.left,
            y: rect.top,
            width,
            height,
        })
    }

    /// 顶向下 32bpp 预乘 BGRA；调用方已用 `pixel_bytes` 验证指针缓冲区大小。
    unsafe fn fill_bgra(bits: *mut c_void, rect: PhysicalRect, border_px: u8) {
        let width = rect.width as usize;
        let height = rect.height as usize;
        let ring = i32::from(border_px.max(1));
        let buffer = unsafe { std::slice::from_raw_parts_mut(bits as *mut u8, width * height * 4) };
        for y in 0..height {
            for x in 0..width {
                let xi = x as i32;
                let yi = y as i32;
                let on_ring =
                    xi < ring || yi < ring || xi >= rect.width - ring || yi >= rect.height - ring;
                let index = (y * width + x) * 4;
                let (b, g, r, a) = if on_ring {
                    (RING_B, RING_G, RING_R, RING_A)
                } else {
                    (0, 0, 0, 0)
                };
                buffer[index] = b;
                buffer[index + 1] = g;
                buffer[index + 2] = r;
                buffer[index + 3] = a;
            }
        }
    }

    /// 逐项释放 GDI：恢复旧选中 -> 删 bitmap -> 删内存 DC -> ReleaseDC。
    /// 任一步失败立即返回剩余所有权（字段不清除），由 policy 重试。
    fn cleanup_gdi(mut gdi: GdiResources) -> (GdiResources, Result<(), String>) {
        if let Some(old_obj) = gdi.old_obj {
            let Some(mem_dc) = gdi.mem_dc else {
                return (
                    gdi,
                    Err("GDI 状态不一致：缺少内存 DC 但仍有选中对象".into()),
                );
            };
            let previous = unsafe { SelectObject(mem_dc, old_obj) };
            if previous.is_invalid() {
                return (gdi, Err("恢复旧 GDI 选中对象失败".into()));
            }
            gdi.old_obj = None;
        }
        if let Some(bitmap) = gdi.bitmap {
            if !unsafe { DeleteObject(HGDIOBJ(bitmap.0)) }.as_bool() {
                return (gdi, Err("删除 DIB 位图失败".into()));
            }
            gdi.bitmap = None;
        }
        if let Some(mem_dc) = gdi.mem_dc {
            if !unsafe { DeleteDC(mem_dc) }.as_bool() {
                return (gdi, Err("删除内存 DC 失败".into()));
            }
            gdi.mem_dc = None;
        }
        if let Some(screen_dc) = gdi.screen_dc {
            if unsafe { ReleaseDC(None, screen_dc) } == 0 {
                return (gdi, Err("释放屏幕 DC 失败".into()));
            }
            gdi.screen_dc = None;
        }
        (gdi, Ok(()))
    }

    fn map_signal(signal: u8) -> SystemEvent {
        match signal {
            SIGNAL_DWM => SystemEvent::DwmCompositionChanged,
            SIGNAL_DPI => SystemEvent::DpiChanged,
            _ => SystemEvent::DisplayChange,
        }
    }

    fn wide_null(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// RtlGetVersion 的局部 ABI（Wdk feature 未启用；不加依赖/feature）。
    #[repr(C)]
    #[allow(dead_code)] // 布局必须完整匹配 OSVERSIONINFOW；仅 size/build 被读取。
    struct OsVersionInfoW {
        dw_os_version_info_size: u32,
        dw_major_version: u32,
        dw_minor_version: u32,
        dw_build_number: u32,
        dw_platform_id: u32,
        sz_csd_version: [u16; 128],
    }

    type RtlGetVersionFn = unsafe extern "system" fn(*mut OsVersionInfoW) -> NTSTATUS;
}

#[cfg(windows)]
pub(crate) use windows_backend::WindowsBorderNative;
#[cfg(test)]
#[path = "region_border/b3_tests.rs"]
mod b3_tests;
#[cfg(test)]
mod tests {
    use std::collections::{HashMap, HashSet, VecDeque};
    use std::sync::mpsc;
    use std::sync::{Arc, Condvar, Mutex, MutexGuard};
    use std::thread::{self, ThreadId};
    use std::time::{Duration, Instant};

    // ─────────────────── 被钉住的生产 API（Green 阶段在本文件补齐实现） ───────────────────
    use super::{
        BorderConfig, BorderError, BorderFault, BorderHealth, BorderNative, BorderStatus,
        BorderToken, BorderWindowSpec, DisposeOutcome, HealthAspect, NativeError, NativeWake,
        NativeWindow, PhysicalRect, RegionBorderManager, SystemEvent,
    };

    // §3.2 固定样式/亲和值——测试硬编码字面值（不引用生产常量，防止 Green 侧自证）：
    const WS_POPUP: u32 = 0x8000_0000;
    const WS_EX_LAYERED: u32 = 0x0008_0000;
    const WS_EX_TRANSPARENT: u32 = 0x0000_0020;
    const WS_EX_NOACTIVATE: u32 = 0x0800_0000;
    const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
    const WS_EX_TOPMOST: u32 = 0x0000_0008;
    /// 五个扩展样式的精确组合（夹具内自检 == 0x0808_00A8）。
    const REQUIRED_EX_STYLES: u32 = WS_EX_LAYERED
        | WS_EX_TRANSPARENT
        | WS_EX_NOACTIVATE
        | WS_EX_TOOLWINDOW
        | WS_EX_TOPMOST;
    /// §3.2：GetWindowDisplayAffinity 必须成功且**精确**等于 0x11。
    const WDA_EXCLUDEFROMCAPTURE: u32 = 0x0000_0011;

    // ─────────────────── 通用小工具 ───────────────────

    fn rect(x: i32, y: i32, width: i32, height: i32) -> PhysicalRect {
        PhysicalRect { x, y, width, height }
    }

    /// 健康快照基线（与实际创建的窗口 rect 一致）。
    fn healthy_for(r: PhysicalRect) -> BorderHealth {
        BorderHealth {
            window_alive: true,
            styles_match: true,
            rect: r,
            dwm_enabled: true,
            affinity: WDA_EXCLUDEFROMCAPTURE,
        }
    }

    fn cfg(confirm_ms: u64, disposal_ms: u64, health_ms: u64, queue_capacity: usize) -> BorderConfig {
        BorderConfig {
            confirm_timeout: Duration::from_millis(confirm_ms),
            disposal_timeout: Duration::from_millis(disposal_ms),
            health_interval: Duration::from_millis(health_ms),
            queue_capacity,
        }
    }

    fn spawn_with(h: &FakeHandle, config: BorderConfig) -> RegionBorderManager {
        RegionBorderManager::spawn(FakeNative { h: h.clone() }, config)
            .expect("RegionBorderManager::spawn")
    }

    /// B3 桌面接线需要跨线程共享管理器：钉住 Send + Sync。
    fn manager_must_be_send_sync<T: Send + Sync>(_: &T) {}

    /// 有界轮询（10ms 步进；超时返回 false），用于等待拥有线程的异步收敛。
    fn soon(budget: Duration, mut probe: impl FnMut() -> bool) -> bool {
        let start = Instant::now();
        loop {
            if probe() {
                return true;
            }
            if start.elapsed() >= budget {
                return false;
            }
            thread::sleep(Duration::from_millis(10));
        }
    }

    /// 后台线程调用阻塞 API，结果经通道回传（避免测试线程卡死时无法归因）。
    fn bg_prepare(
        m: Arc<RegionBorderManager>,
        t: BorderToken,
        r: PhysicalRect,
    ) -> mpsc::Receiver<Result<(), BorderError>> {
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let _ = tx.send(m.prepare(t, r));
        });
        rx
    }

    fn bg_show(
        m: Arc<RegionBorderManager>,
        t: BorderToken,
    ) -> mpsc::Receiver<Result<(), BorderError>> {
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let _ = tx.send(m.show(t));
        });
        rx
    }

    /// 锁中毒容忍（脚本化 panic 会毒化共享锁；测试读取仍需一致视图）。
    fn unpoison<T>(r: std::sync::LockResult<T>) -> T {
        match r {
            Ok(g) => g,
            Err(e) => e.into_inner(),
        }
    }

    /// 手动门闩：让"原生线程卡在某个操作中"可确定性控制（§3.3 超时/队列满场景）。
    #[derive(Clone, Default)]
    struct Gate(Arc<(Mutex<bool>, Condvar)>);

    impl Gate {
        fn closed() -> Self {
            Self::default()
        }
        fn open(&self) {
            let mut g = unpoison(self.0 .0.lock());
            *g = true;
            self.0 .1.notify_all();
        }
        fn wait(&self) {
            let mut g = unpoison(self.0 .0.lock());
            while !*g {
                g = unpoison(self.0 .1.wait(g));
            }
        }
    }

    // ─────────────────── 可控 fake 适配器（spec§3.2 已批准的测试方案） ───────────────────

    #[derive(Clone, Debug)]
    struct WindowEntry {
        token: BorderToken,
        rect: PhysicalRect,
        visible: bool,
    }

    #[derive(Clone, Debug)]
    struct OpRecord {
        op: &'static str,
        token: Option<BorderToken>,
        thread: ThreadId,
        spec: Option<BorderWindowSpec>,
    }

    #[derive(Default)]
    struct FakeState {
        ops: Vec<OpRecord>,
        windows: HashMap<u64, WindowEntry>,
        next_window: u64,
        // 脚本化结果：None = 成功默认（build 19041 / DWM on / affinity 精确 0x11）。
        build_result: Option<Result<u32, NativeError>>,
        dwm_result: Option<Result<bool, NativeError>>,
        create_result: Option<Result<(), NativeError>>,
        set_exclusion_result: Option<Result<(), NativeError>>,
        get_exclusion_result: Option<Result<u32, NativeError>>,
        show_result: Option<Result<(), NativeError>>,
        destroy_result: Option<Result<(), NativeError>>,
        health_result: Option<Result<BorderHealth, NativeError>>,
        panic_on: Option<&'static str>,
        create_gate: Option<Gate>,
        show_gate: Option<Gate>,
        destroy_gate: Option<Gate>,
        /// 重开 Red（D-003）：能力查询确定性门闩（is_composition_enabled 入口可观察）。
        dwm_gate: Option<Gate>,
        /// 重开 Red（排队准入）：拥有线程 wait_wakeup 确定性门闩（维护轮前持有；
        /// 默认 None——不影响既有 16 项）。
        wait_gate: Option<Gate>,
        /// 家族 Red（007 复核风险 3）：get_exclusion 确定性门闩（取消×提交竞态）。
        get_exclusion_gate: Option<Gate>,
    }

    impl FakeState {
        fn record(&mut self, op: &'static str, token: Option<BorderToken>) {
            self.ops.push(OpRecord {
                op,
                token,
                thread: thread::current().id(),
                spec: None,
            });
        }
    }

    /// 测试与 fake（运行在拥有线程内）共享的把手。
    #[derive(Clone)]
    struct FakeHandle {
        state: Arc<Mutex<FakeState>>,
        wake: Arc<(Mutex<VecDeque<NativeWake>>, Condvar)>,
    }

    impl FakeHandle {
        fn new() -> Self {
            Self {
                state: Arc::new(Mutex::new(FakeState::default())),
                wake: Arc::new((Mutex::new(VecDeque::new()), Condvar::new())),
            }
        }

        fn lock(&self) -> MutexGuard<'_, FakeState> {
            unpoison(self.state.lock())
        }

        fn ops(&self) -> Vec<OpRecord> {
            self.lock().ops.clone()
        }

        fn count_op(&self, op: &str) -> usize {
            self.ops().iter().filter(|o| o.op == op).count()
        }

        fn count_op_for(&self, op: &str, token: BorderToken) -> usize {
            self.ops()
                .iter()
                .filter(|o| o.op == op && o.token == Some(token))
                .count()
        }

        fn visible_windows(&self) -> usize {
            self.lock().windows.values().filter(|w| w.visible).count()
        }

        fn window_count(&self) -> usize {
            self.lock().windows.len()
        }

        /// 注入一次系统消息唤醒（interruptible：立即唤醒正在等待的拥有线程）。
        fn push_wake(&self, w: NativeWake) {
            let (q, cv) = &*self.wake;
            let mut g = unpoison(q.lock());
            g.push_back(w);
            cv.notify_all();
        }
    }

    struct FakeNative {
        h: FakeHandle,
    }

    impl BorderNative for FakeNative {
        fn query_build(&mut self) -> Result<u32, NativeError> {
            let mut s = self.h.lock();
            s.record("build", None);
            if s.panic_on == Some("build") {
                panic!("scripted native thread failure: query_build");
            }
            s.build_result.clone().unwrap_or(Ok(19041))
        }

        fn is_composition_enabled(&mut self) -> Result<bool, NativeError> {
            // 重开 Red（D-003）：能力查询确定性门闩；记录在 state 锁内、门闩等待在锁外。
            let (gate, script, panic) = {
                let mut s = self.h.lock();
                s.record("dwm", None);
                (
                    s.dwm_gate.clone(),
                    s.dwm_result.clone(),
                    s.panic_on == Some("dwm"),
                )
            };
            if panic {
                panic!("scripted native thread failure: is_composition_enabled");
            }
            if let Some(g) = gate {
                g.wait();
            }
            script.unwrap_or(Ok(true))
        }

        fn create_hidden_border(&mut self, spec: &BorderWindowSpec) -> Result<NativeWindow, NativeError> {
            let (gate, script, panic) = {
                let mut s = self.h.lock();
                s.record("create", Some(spec.token));
                if let Some(r) = s.ops.last_mut() {
                    r.spec = Some(spec.clone());
                }
                (
                    s.create_gate.clone(),
                    s.create_result.clone(),
                    s.panic_on == Some("create"),
                )
            };
            if panic {
                panic!("scripted native thread failure: create_hidden_border");
            }
            if let Some(g) = gate {
                g.wait();
            }
            script.unwrap_or(Ok(())).map(|()| {
                let mut s = self.h.lock();
                s.next_window += 1;
                let id = s.next_window;
                s.windows.insert(
                    id,
                    WindowEntry { token: spec.token, rect: spec.rect, visible: false },
                );
                NativeWindow(id)
            })
        }

        fn set_exclusion(&mut self, window: NativeWindow) -> Result<(), NativeError> {
            let mut s = self.h.lock();
            let tok = s.windows.get(&window.0).map(|e| e.token);
            s.record("set_exclusion", tok);
            if s.panic_on == Some("set_exclusion") {
                panic!("scripted native thread failure: set_exclusion");
            }
            s.set_exclusion_result.clone().unwrap_or(Ok(()))
        }

        fn get_exclusion(&mut self, window: NativeWindow) -> Result<u32, NativeError> {
            let (gate, script) = {
                let mut s = self.h.lock();
                let tok = s.windows.get(&window.0).map(|e| e.token);
                s.record("get_exclusion", tok);
                (s.get_exclusion_gate.clone(), s.get_exclusion_result.clone())
            };
            // 门闩等待在 fake/state 锁之外（拥有线程可被确定性停滞/放行）
            if let Some(g) = gate {
                g.wait();
            }
            script.unwrap_or(Ok(WDA_EXCLUDEFROMCAPTURE))
        }

        fn show_no_activate(&mut self, window: NativeWindow) -> Result<(), NativeError> {
            let (gate, script) = {
                let mut s = self.h.lock();
                let tok = s.windows.get(&window.0).map(|e| e.token);
                s.record("show_no_activate", tok);
                (s.show_gate.clone(), s.show_result.clone())
            };
            if let Some(g) = gate {
                g.wait();
            }
            script.unwrap_or(Ok(())).map(|()| {
                let mut s = self.h.lock();
                if let Some(e) = s.windows.get_mut(&window.0) {
                    e.visible = true;
                }
            })
        }

        fn destroy(&mut self, window: NativeWindow) -> Result<(), NativeError> {
            let (gate, script) = {
                let mut s = self.h.lock();
                let tok = s.windows.get(&window.0).map(|e| e.token);
                s.record("destroy", tok);
                (s.destroy_gate.clone(), s.destroy_result.clone())
            };
            if let Some(g) = gate {
                g.wait();
            }
            script.unwrap_or(Ok(())).map(|()| {
                let mut s = self.h.lock();
                s.windows.remove(&window.0);
            })
        }

        fn health_snapshot(&mut self, window: NativeWindow) -> Result<BorderHealth, NativeError> {
            let mut s = self.h.lock();
            let tok = s.windows.get(&window.0).map(|e| e.token);
            s.record("health", tok);
            if s.panic_on == Some("health") {
                panic!("scripted native thread failure: health_snapshot");
            }
            if let Some(r) = s.health_result.clone() {
                return r;
            }
            let entry = s.windows.get(&window.0);
            Ok(BorderHealth {
                window_alive: entry.is_some(),
                styles_match: true,
                rect: entry.map(|e| e.rect).unwrap_or_default(),
                dwm_enabled: true,
                affinity: WDA_EXCLUDEFROMCAPTURE,
            })
        }

        fn wait_wakeup(&mut self, max_wait: Duration) -> NativeWake {
            // 重开 Red（排队准入，v2 语义修正）：入口显式证明——捕获到 Some(wait_gate)
            // 时记录独立 "wait_gate_enter" 事件（同一临界区内），门闩等待在锁外；
            // 默认 None 不记录，既有 16 项不受影响。
            let gate = {
                let mut s = self.h.lock();
                s.record("wait", None);
                let g = s.wait_gate.clone();
                if g.is_some() {
                    s.record("wait_gate_enter", None);
                }
                g
            };
            if let Some(g) = gate {
                g.wait();
            }
            let (q, cv) = &*self.h.wake;
            let mut guard = unpoison(q.lock());
            if guard.is_empty() {
                let (g2, _) = unpoison(cv.wait_timeout(guard, max_wait));
                guard = g2;
            }
            guard.pop_front().unwrap_or(NativeWake::Timer)
        }
    }

    // ─────────────────── REQ-4/5（§3.2）：能力拒绝（显示前） ───────────────────

    /// REQ-4/5、§3.2：build 未知（查询失败）/ <19041、DWM 关闭/查询失败、
    /// affinity 设置失败/回读失败/非精确 0x11 —— 一律在**任何可见之前**拒绝
    /// （E_REGION_BORDER_UNAVAILABLE 语义），失败即回滚销毁（含隐藏窗口），
    /// 不留任何窗口；失败 token 不可再显示。对照：同一夹具在环境满足时必须通过，
    /// 证明拒绝是能力策略而非环境错误。
    #[test]
    fn unit_region_border_capability_rejection_before_visible() {
        let r = rect(0, 0, 640, 360);
        let rejections: [(&str, fn(&FakeHandle)); 7] = [
            ("build 未知（RtlGetVersion 查询失败）", |h: &FakeHandle| {
                h.lock().build_result = Some(Err(NativeError("版本未知".into())));
            }),
            ("build 19040 < 19041（10 2004 之前）", |h: &FakeHandle| {
                h.lock().build_result = Some(Ok(19040));
            }),
            ("DWM 合成已关闭", |h: &FakeHandle| {
                h.lock().dwm_result = Some(Ok(false));
            }),
            ("DWM 查询失败", |h: &FakeHandle| {
                h.lock().dwm_result = Some(Err(NativeError("DwmIsCompositionEnabled 失败".into())));
            }),
            ("SetWindowDisplayAffinity 失败", |h: &FakeHandle| {
                h.lock().set_exclusion_result = Some(Err(NativeError("set affinity 失败".into())));
            }),
            ("GetWindowDisplayAffinity 查询失败", |h: &FakeHandle| {
                h.lock().get_exclusion_result = Some(Err(NativeError("get affinity 失败".into())));
            }),
            ("affinity 回读非精确 0x11", |h: &FakeHandle| {
                h.lock().get_exclusion_result = Some(Ok(0x0000_0001));
            }),
        ];
        for (name, setup) in rejections {
            let h = FakeHandle::new();
            setup(&h);
            let mgr = spawn_with(&h, cfg(1000, 1000, 60_000, 8));
            let t = mgr.new_token();
            let res = mgr.prepare(t, r);
            assert!(
                matches!(res, Err(BorderError::Unavailable(_))),
                "{name}：必须在显示前以 E_REGION_BORDER_UNAVAILABLE 语义拒绝（得到 {res:?}）"
            );
            assert_eq!(h.count_op("show_no_activate"), 0, "{name}：拒绝路径绝不能显示");
            assert_eq!(h.visible_windows(), 0, "{name}：任何时刻不得出现可见边框");
            assert_eq!(
                h.window_count(),
                0,
                "{name}：拒绝后不得遗留未销毁窗口（含隐藏创建的窗口）"
            );
            assert_eq!(
                mgr.status(t),
                BorderStatus::Destroyed,
                "{name}：失败即回滚销毁，token 失效"
            );
            assert!(
                matches!(mgr.show(t), Err(BorderError::InvalidToken(_))),
                "{name}：失败 token 不得显示"
            );
        }

        // 对照：环境满足时同一夹具必须通过（拒绝是能力门槛，不是环境问题）
        let h = FakeHandle::new();
        let mgr = spawn_with(&h, cfg(1000, 1000, 60_000, 8));
        let t = mgr.new_token();
        mgr.prepare(t, r).expect("健康环境对照：prepare 应成功");
        assert_eq!(mgr.status(t), BorderStatus::Prepared);
        assert_eq!(h.window_count(), 1, "对照：隐藏窗口已创建");
        assert_eq!(h.visible_windows(), 0, "对照：Prepared 保持隐藏");

        // 显示前复查失败同样拒绝（§3.2「显示前再次检查」）
        h.lock().health_result = Some(Ok(BorderHealth {
            affinity: 0x0000_0001,
            ..healthy_for(r)
        }));
        let s = mgr.show(t);
        assert!(
            matches!(s, Err(BorderError::Unavailable(_))),
            "显示前复查失败必须拒绝显示（得到 {s:?}）"
        );
        assert_eq!(h.visible_windows(), 0, "显示前复查失败：不得可见");
        assert_eq!(
            h.window_count(),
            0,
            "显示前复查失败：隐藏窗口也必须销毁，不留现场"
        );
        mgr.shutdown().expect("对照路径 shutdown");
    }

    // ─────────────────── REQ-4（§3.2）：固定样式/精确几何/空心边框/无激活 ───────────────────

    /// REQ-4、§3.2：固定 WS_POPUP 顶层窗口 + 精确五个扩展样式；几何 = 核心最终
    /// 取偶物理矩形逐字段原样使用（负原点保留、不做第二次逻辑缩放）；空心 1–2
    /// 物理像素；无激活显示（契约结构上不存在任何激活/前台 API）；全部原生操作
    /// 由单一拥有线程执行且不在调用者线程（HWND/GDI 资源归原生线程所有）。
    #[test]
    fn unit_region_border_window_policy_styles_geometry_show() {
        // 夹具自检：常量组合本身正确
        assert_eq!(REQUIRED_EX_STYLES, 0x0808_00A8, "LAYERED|TRANSPARENT|NOACTIVATE|TOOLWINDOW|TOPMOST");
        assert_eq!(WS_POPUP, 0x8000_0000, "WS_POPUP");

        let h = FakeHandle::new();
        let mgr = spawn_with(&h, cfg(1000, 1000, 60_000, 8));
        // 负原点（副屏在主屏左侧）+ 核心已取偶的物理 crop 矩形
        let r = rect(-1924, -1080, 640, 360);
        let t = mgr.new_token();
        mgr.prepare(t, r).expect("prepare");

        let creates: Vec<OpRecord> = h.ops().into_iter().filter(|o| o.op == "create").collect();
        assert_eq!(creates.len(), 1, "prepare 恰好创建一个边框窗口");
        let spec = creates[0].spec.clone().expect("create 操作必须记录窗口规格（供策略断言）");
        assert_eq!(spec.style, WS_POPUP, "§3.2：固定 WS_POPUP 顶层窗口");
        assert_eq!(
            spec.ex_styles,
            REQUIRED_EX_STYLES,
            "§3.2：扩展样式必须精确为 LAYERED|TRANSPARENT|NOACTIVATE|TOOLWINDOW|TOPMOST（不多不少）"
        );
        assert!(
            spec.border_px == 1 || spec.border_px == 2,
            "REQ-4：细边框 1–2 物理像素（得到 {}）",
            spec.border_px
        );
        assert!(spec.hollow, "REQ-4：空心边框（透明内部，无填充/文字/动画）");
        assert_eq!(
            spec.rect, r,
            "物理矩形必须与核心最终取偶矩形逐字段一致（含负原点，per-monitor DPI 下不做第二次逻辑缩放）"
        );
        assert_eq!(spec.token, t, "窗口规格必须绑定所属 token");

        mgr.show(t).expect("show");
        assert_eq!(
            h.count_op("show_no_activate"),
            1,
            "显示恰一次；契约内不存在任何激活/前台/焦点 API（结构性无激活、无任务栏按钮）"
        );
        assert_eq!(h.visible_windows(), 1);

        // §3.2：全部 HWND/GDI 操作必须由同一原生消息线程执行，且不是调用者线程
        let ids: HashSet<ThreadId> = h.ops().iter().map(|o| o.thread).collect();
        assert_eq!(ids.len(), 1, "全部原生操作必须发生在单一拥有线程");
        assert!(
            !ids.contains(&thread::current().id()),
            "原生操作不得在调用者线程执行（窗口/token 资源归原生线程所有）"
        );

        assert_eq!(mgr.dispose(t), Ok(DisposeOutcome::Destroyed));
        assert_eq!(h.visible_windows(), 0);
        mgr.shutdown().expect("shutdown");
    }

    // ─────────────────── REQ-6（§3.3）：协议/令牌一次性/幂等 dispose ───────────────────

    /// REQ-6、§3.3：协议限 Prepare→Prepared、Show→Shown、Dispose→Destroyed、
    /// Shutdown→AllDestroyed；Prepared 保持隐藏；token 一次性分配、销毁后永不
    /// 复用（迟到 Show / 重复 Prepare 一律 InvalidToken）；dispose 幂等（第二次
    /// Ok(AlreadyDestroyed) 且不重复销毁）；shutdown 幂等，之后不再有干净成功；
    /// 故障通道只允许取走一次。
    #[test]
    fn unit_region_border_protocol_tokens_and_idempotent_dispose() {
        let h = FakeHandle::new();
        let mgr = spawn_with(&h, cfg(1000, 1000, 250, 8));
        manager_must_be_send_sync(&mgr);

        let faults = mgr.take_fault_receiver().expect("spawn 后应可取得故障通道");
        assert!(mgr.take_fault_receiver().is_none(), "故障通道只允许被取走一次");

        let t1 = mgr.new_token();
        let t2 = mgr.new_token();
        assert_ne!(t1, t2, "token 必须唯一");
        assert_eq!(mgr.status(t1), BorderStatus::Unknown, "未 Prepare 的 token 状态未知");

        // 未知 token：Show 直接拒绝
        assert!(
            matches!(mgr.show(t1), Err(BorderError::InvalidToken(_))),
            "未 Prepare 的 token 不得 Show"
        );

        // Prepare → Prepared（隐藏创建 + affinity 精确 0x11 回读通过）
        let r = rect(64, 96, 1280, 720);
        mgr.prepare(t1, r).expect("prepare 应成功");
        assert_eq!(mgr.status(t1), BorderStatus::Prepared);
        assert_eq!(
            h.visible_windows(),
            0,
            "REQ-4/§3.2：Prepared 必须保持隐藏，显示前完成全部检查"
        );

        // Show → Shown（无激活显示）
        mgr.show(t1).expect("show 应成功");
        assert_eq!(mgr.status(t1), BorderStatus::Shown);
        assert_eq!(h.visible_windows(), 1);

        // Dispose → Destroyed；重复 dispose 幂等（不重复销毁）
        assert_eq!(mgr.dispose(t1), Ok(DisposeOutcome::Destroyed));
        assert_eq!(mgr.status(t1), BorderStatus::Destroyed);
        assert_eq!(h.visible_windows(), 0);
        assert_eq!(h.count_op_for("destroy", t1), 1, "dispose 只允许一次真实销毁");
        assert_eq!(
            mgr.dispose(t1),
            Ok(DisposeOutcome::AlreadyDestroyed),
            "重复 dispose 必须幂等成功"
        );
        assert_eq!(h.count_op_for("destroy", t1), 1, "重复 dispose 不得再次销毁");

        // 迟到 Show / token 复用：一律拒绝
        assert!(
            matches!(mgr.show(t1), Err(BorderError::InvalidToken(_))),
            "销毁 token 的迟到 Show 必须拒绝"
        );
        assert!(
            matches!(mgr.prepare(t1, r), Err(BorderError::InvalidToken(_))),
            "销毁 token 不得复用于新 Prepare"
        );

        // 新 token 与全部历史 token 不重复（一次性分配，永不回卷）
        let t3 = mgr.new_token();
        assert_ne!(t3, t1);
        assert_ne!(t3, t2);

        // Shutdown → AllDestroyed：剩余边框全部撤下；幂等；之后拒绝新命令（Fault）
        mgr.prepare(t2, r).expect("prepare t2");
        mgr.show(t2).expect("show t2");
        assert_eq!(h.visible_windows(), 1);
        mgr.shutdown().expect("shutdown 应成功");
        assert_eq!(h.visible_windows(), 0, "shutdown 撤下全部边框");
        assert_eq!(h.window_count(), 0);
        assert_eq!(mgr.status(t2), BorderStatus::Destroyed);
        mgr.shutdown().expect("重复 shutdown 幂等成功");
        let t_after = mgr.new_token();
        assert!(
            matches!(mgr.prepare(t_after, r), Err(BorderError::Fault(_))),
            "shutdown 后不得再有干净成功（线程已按设计终止 → Fault）"
        );
        assert!(faults.try_recv().is_err(), "无健康故障时不得误报故障");
    }

    // ─────────────────── REQ-6（§3.3，spec §5 点名）：生命周期与回滚 ───────────────────

    /// REQ-6、§3.3（spec §5 指定名称）：边框按 token 独立归属；批内任一显示失败 →
    /// 本批回滚（失败路先确认清理再返回错误；已显示路一并撤下）；旧 token 永不
    /// 复活；旧路清理不影响新路；单路停止不影响他路；退出 Shutdown 撤下全部且
    /// 幂等；重复 dispose 幂等；同步失败走命令错误通道，不产生健康故障事件。
    #[test]
    fn unit_region_border_lifecycle_rollback() {
        let h = FakeHandle::new();
        let mgr = spawn_with(&h, cfg(1000, 1000, 250, 8));
        let faults = mgr.take_fault_receiver().expect("fault receiver");
        let r = rect(0, 0, 1002, 502); // 核心最终取偶后的物理 crop 矩形

        // ── 批内第二个边框显示失败 → 整批回滚 ──
        let t1 = mgr.new_token();
        let t2 = mgr.new_token();
        mgr.prepare(t1, r).expect("prepare t1");
        mgr.prepare(t2, r).expect("prepare t2");
        mgr.show(t1).expect("t1 显示成功");
        assert_eq!(h.visible_windows(), 1);

        h.lock().show_result = Some(Err(NativeError("scripted show failure".into())));
        let failed = mgr.show(t2);
        assert!(
            matches!(failed, Err(BorderError::Unavailable(_))),
            "显示失败必须原样暴露为 E_REGION_BORDER_UNAVAILABLE 语义（得到 {failed:?}）"
        );
        h.lock().show_result = None;

        assert_eq!(
            mgr.status(t2),
            BorderStatus::Destroyed,
            "失败显示的窗口必须先确认清理完成，再返回失败（不遗留现场）"
        );
        assert_eq!(h.window_count(), 1, "仅剩 t1 的窗口待批量回滚");

        // 批量回滚：已成功显示的 t1 也撤下；重复 dispose 幂等
        assert_eq!(mgr.dispose(t1), Ok(DisposeOutcome::Destroyed));
        assert_eq!(
            mgr.dispose(t2),
            Ok(DisposeOutcome::AlreadyDestroyed),
            "失败路清理已确认：重复 dispose 幂等成功"
        );
        assert_eq!(h.visible_windows(), 0);
        assert_eq!(h.window_count(), 0);
        assert_eq!(mgr.status(t1), BorderStatus::Destroyed);
        assert_eq!(mgr.status(t2), BorderStatus::Destroyed);

        // 旧 token 不得复活/复用；迟到 Show 拒绝
        assert!(matches!(mgr.show(t1), Err(BorderError::InvalidToken(_))));
        assert!(matches!(mgr.prepare(t2, r), Err(BorderError::InvalidToken(_))));

        // ── 旧路清理不影响新路：新批成功 ──
        let t3 = mgr.new_token();
        mgr.prepare(t3, r).expect("新路 prepare 不受旧回滚影响");
        mgr.show(t3).expect("新路 show");
        assert_eq!(h.visible_windows(), 1);

        // ── 单路停止：仅该路撤框，他路保持 Shown ──
        let t4 = mgr.new_token();
        mgr.prepare(t4, r).expect("prepare t4");
        mgr.show(t4).expect("show t4");
        assert_eq!(h.visible_windows(), 2);
        assert_eq!(mgr.dispose(t3), Ok(DisposeOutcome::Destroyed));
        assert_eq!(mgr.status(t3), BorderStatus::Destroyed);
        assert_eq!(mgr.status(t4), BorderStatus::Shown, "单路停止不得影响其他路");
        assert_eq!(h.visible_windows(), 1);

        // ── 全部停止/退出：Shutdown 撤下全部且幂等 ──
        mgr.shutdown().expect("shutdown");
        assert_eq!(h.visible_windows(), 0);
        assert_eq!(h.window_count(), 0);
        assert_eq!(mgr.status(t4), BorderStatus::Destroyed);
        mgr.shutdown().expect("重复 shutdown 幂等");
        assert!(
            faults.try_recv().is_err(),
            "同步失败走命令错误返回值，不产生健康故障事件"
        );
    }

    // ─────────────────── REQ-6（§3.3）：确认超时取消，不伪报成功 ───────────────────

    /// REQ-6、§3.3：prepare/show 确认限 2s（默认值钉死）；确认超时 → 取消并
    /// 回滚，显式报 ConfirmTimeout（不伪报完成/Destroyed）；迟到的原生完成不得
    /// 复活窗口（无显示、窗口销毁、token 失效）；超时后清理未确认时状态为
    /// PendingCleanup；dispose 不死等。
    #[test]
    fn unit_region_border_confirm_timeouts_cancel_not_fake_destroyed() {
        assert_eq!(
            BorderConfig::default().confirm_timeout,
            Duration::from_secs(2),
            "§3.3：prepare/show 确认限时固定 2s（默认值）"
        );

        let h = FakeHandle::new();
        let create_gate = Gate::closed();
        let show_gate = Gate::closed();
        h.lock().create_gate = Some(create_gate.clone());
        h.lock().show_gate = Some(show_gate.clone());
        let mgr = Arc::new(spawn_with(&h, cfg(150, 250, 60_000, 8)));

        // ── A：prepare 卡在原生创建 → 确认超时取消；迟到完成不复活 ──
        let t1 = mgr.new_token();
        let r = rect(0, 0, 640, 360);
        let prep1 = bg_prepare(Arc::clone(&mgr), t1, r);
        let res1 = prep1
            .recv_timeout(Duration::from_secs(1))
            .expect("prepare 应在确认超时后返回");
        assert!(
            matches!(res1, Err(BorderError::ConfirmTimeout(t)) if t == t1),
            "prepare 确认超时必须显式报 ConfirmTimeout（得到 {res1:?}），不得伪报成功"
        );
        assert_eq!(
            mgr.status(t1),
            BorderStatus::PendingCleanup,
            "超时后清理未确认：状态必须是未决，不得当作 Destroyed"
        );

        let started = Instant::now();
        let d1 = mgr.dispose(t1);
        assert!(
            matches!(d1, Err(BorderError::CleanupPending(_))),
            "线程仍卡在创建操作时 dispose 只能未决（得到 {d1:?}）"
        );
        assert!(started.elapsed() < Duration::from_secs(2), "dispose 不得死等");

        create_gate.open(); // 迟到的原生完成
        let d1b = mgr.dispose(t1);
        assert!(
            matches!(d1b, Ok(_)),
            "迟到完成后必须确认清理（Destroyed/AlreadyDestroyed 均可；得到 {d1b:?}）"
        );
        assert!(
            soon(Duration::from_secs(2), || h.window_count() == 0),
            "迟到创建出的窗口必须被销毁"
        );
        assert_eq!(
            h.count_op_for("show_no_activate", t1),
            0,
            "确认已超时的边框绝不能显示"
        );
        assert!(
            matches!(mgr.show(t1), Err(BorderError::InvalidToken(_))),
            "迟到确认不得复活 token"
        );
        assert_eq!(mgr.status(t1), BorderStatus::Destroyed);

        // ── B：show 卡在原生显示 → 同样取消/回滚，迟到完成不复活 ──
        let t2 = mgr.new_token();
        mgr.prepare(t2, r).expect("prepare（create gate 已打开）");
        assert_eq!(mgr.status(t2), BorderStatus::Prepared);
        assert_eq!(h.visible_windows(), 0, "Prepared 状态必须保持隐藏");
        let show2 = bg_show(Arc::clone(&mgr), t2);
        let res2 = show2
            .recv_timeout(Duration::from_secs(1))
            .expect("show 应在确认超时后返回");
        assert!(
            matches!(res2, Err(BorderError::ConfirmTimeout(t)) if t == t2),
            "show 确认超时必须显式报错（得到 {res2:?}），不得伪报 Shown"
        );
        show_gate.open();
        let d2 = mgr.dispose(t2);
        assert!(
            matches!(d2, Ok(_)),
            "迟到 show 完成后必须销毁并确认（得到 {d2:?}）"
        );
        assert!(
            soon(Duration::from_secs(2), || h.visible_windows() == 0 && h.window_count() == 0),
            "迟到显示的窗口必须撤下且不留现场"
        );
        assert!(
            matches!(mgr.show(t2), Err(BorderError::InvalidToken(_))),
            "销毁 token 不得再显示"
        );
        assert_eq!(mgr.status(t2), BorderStatus::Destroyed);
        mgr.shutdown().expect("shutdown");
    }

    // ─────────────────── REQ-6（§3.3）：Dispose 原子失效（队列满/线程暂卡） ───────────────────

    /// REQ-6、§3.3：Dispose 先原子失效 token 再唤醒原生线程扫描取消集——不依赖
    /// 向已满命令队列再塞 Dispose；队列满 + 线程卡住时 dispose 不死锁（未决返回）
    /// 且失效立即生效（迟到 Show 即刻拒绝）；排队中的命令对已失效 token 直接
    /// 跳过（不创建窗口）；线程恢复后现场清理确认完成。
    #[test]
    fn unit_region_border_dispose_atomic_under_full_queue() {
        let h = FakeHandle::new();
        let create_gate = Gate::closed();
        h.lock().create_gate = Some(create_gate.clone());
        // 队列容量 1：t1 的 prepare 被消息线程取走（卡在原生创建），t2 的 prepare 填满队列
        let mgr = Arc::new(spawn_with(&h, cfg(3000, 300, 60_000, 1)));

        let r = rect(10, 20, 640, 360);
        let t1 = mgr.new_token();
        let t2 = mgr.new_token();

        let prep1 = bg_prepare(Arc::clone(&mgr), t1, r);
        thread::sleep(Duration::from_millis(150)); // 让 t1 进入线程并卡在 create
        let prep2 = bg_prepare(Arc::clone(&mgr), t2, r);
        thread::sleep(Duration::from_millis(150)); // 让 t2 塞满队列

        // 队列满 + 线程卡住时 dispose：不得依赖队列空间（否则死锁）
        let m2 = Arc::clone(&mgr);
        let (dtx, drx) = mpsc::channel();
        thread::spawn(move || {
            let _ = dtx.send(m2.dispose(t2));
        });
        let d = drx
            .recv_timeout(Duration::from_secs(2))
            .expect("dispose 不得依赖命令队列空间（不得死锁）");
        assert!(
            matches!(d, Err(BorderError::CleanupPending(_))),
            "线程仍卡住时 dispose 只能未决（得到 {d:?}），但 token 必须已原子失效"
        );
        assert_eq!(mgr.status(t2), BorderStatus::PendingCleanup);

        // 原子失效立即生效：迟到 Show 即刻拒绝（不等线程恢复/队列排空）
        assert!(
            matches!(mgr.show(t2), Err(BorderError::InvalidToken(_))),
            "Dispose 失效必须原子生效，与命令队列状态无关"
        );

        create_gate.open(); // 线程恢复
        let res1 = prep1.recv_timeout(Duration::from_secs(2)).expect("t1 prepare 应完成");
        assert!(res1.is_ok(), "未失效的 t1 应正常 Prepared（得到 {res1:?}）");
        let res2 = prep2.recv_timeout(Duration::from_secs(2)).expect("t2 prepare 应被取消并返回");
        assert!(
            matches!(res2, Err(BorderError::InvalidToken(_))),
            "排队中的命令必须检查取消集：t2 不得 Prepared（得到 {res2:?}）"
        );
        assert_eq!(
            h.count_op_for("create", t2),
            0,
            "已失效 token 的排队命令不得创建窗口"
        );
        assert_eq!(h.count_op_for("show_no_activate", t2), 0);

        // dispose 收敛：现场清理确认完成
        let mut resolved = false;
        for _ in 0..100 {
            if matches!(mgr.dispose(t2), Ok(_)) {
                resolved = true;
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        assert!(resolved, "线程恢复后 dispose 应确认清理");
        assert_eq!(mgr.dispose(t1), Ok(DisposeOutcome::Destroyed));
        assert_eq!(h.window_count(), 0);
        assert!(
            matches!(mgr.show(t2), Err(BorderError::InvalidToken(_))),
            "迟到 Show 永久拒绝"
        );
        mgr.shutdown().expect("shutdown");
    }

    // ─────────────────── REQ-6（§3.3/错误表）：销毁超时未决 + 拒绝新录制 ───────────────────

    /// REQ-6、§3.3/错误表：销毁确认超时只代表清理待定——不得伪报 Destroyed、
    /// 保留未清理状态（PendingCleanup）；现场未确认清理前**拒绝新的边框准备**；
    /// 确认完成后恢复接受新录制。
    #[test]
    fn unit_region_border_disposal_timeout_unresolved_blocks_new() {
        let h = FakeHandle::new();
        let destroy_gate = Gate::closed();
        h.lock().destroy_gate = Some(destroy_gate.clone());
        let mgr = spawn_with(&h, cfg(1000, 200, 60_000, 8));

        let r = rect(0, 0, 640, 360);
        let t1 = mgr.new_token();
        mgr.prepare(t1, r).expect("prepare");
        mgr.show(t1).expect("show");
        assert_eq!(h.visible_windows(), 1);

        let started = Instant::now();
        let d = mgr.dispose(t1);
        assert!(
            matches!(d, Err(BorderError::CleanupPending(t)) if t == t1),
            "销毁确认超时只能报未决（得到 {d:?}），不得伪报 Destroyed"
        );
        assert!(started.elapsed() < Duration::from_secs(2), "超时必须按时返回");
        assert_eq!(
            mgr.status(t1),
            BorderStatus::PendingCleanup,
            "未确认前保留未清理状态（线程活着但无确认）"
        );

        // 未清理现场：拒绝新录制（模块级；命令层的边框关闭选项不绕过由 B3 接线保证）
        let t2 = mgr.new_token();
        let p = mgr.prepare(t2, r);
        assert!(
            matches!(p, Err(BorderError::CleanupPending(_))),
            "清理未确认时必须拒绝新边框（得到 {p:?}）"
        );

        destroy_gate.open();
        let mut resolved = false;
        for _ in 0..100 {
            if matches!(mgr.dispose(t1), Ok(_)) {
                resolved = true;
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        assert!(resolved, "线程恢复销毁后应确认清理");
        assert_eq!(mgr.status(t1), BorderStatus::Destroyed);
        assert_eq!(h.window_count(), 0);

        mgr.prepare(t2, r).expect("现场确认清理完成后应允许新录制");
        assert_eq!(mgr.status(t2), BorderStatus::Prepared);
        mgr.shutdown().expect("shutdown");
    }

    // ─────────────────── REQ-6（§3.3/错误表）：线程/通道失效 → Fault ───────────────────

    /// REQ-6、§3.3/错误表：原生线程终止（连带通道断开）→ 后续所有操作一律
    /// Fault，不得出现任何干净成功；不得出现可见边框。
    #[test]
    fn unit_region_border_thread_death_is_fault_no_clean_success() {
        let h = FakeHandle::new();
        h.lock().panic_on = Some("build"); // 拥有线程在能力查询时崩溃
        let mgr = spawn_with(&h, cfg(1000, 1000, 250, 8));

        let t1 = mgr.new_token();
        let started = Instant::now();
        let p = mgr.prepare(t1, rect(0, 0, 640, 360));
        assert!(
            matches!(p, Err(BorderError::Fault(_))),
            "线程失效必须 Fault（得到 {p:?}），不得挂到确认超时更不得成功"
        );
        assert!(started.elapsed() < Duration::from_secs(2));
        assert!(
            matches!(mgr.dispose(t1), Err(BorderError::Fault(_))),
            "失效后 dispose 不得干净成功"
        );
        let t2 = mgr.new_token();
        assert!(
            matches!(mgr.prepare(t2, rect(0, 0, 640, 360)), Err(BorderError::Fault(_))),
            "失效后不得接受新命令"
        );
        assert!(
            matches!(mgr.shutdown(), Err(BorderError::Fault(_))),
            "失效后 shutdown 也不得伪报成功"
        );
        assert_eq!(h.visible_windows(), 0, "任何时刻不得出现可见边框");
    }

    // ─────────────────── REQ-7（§3.2，spec §5 点名）：健康检查失败策略 ───────────────────

    /// REQ-7、§3.2（spec §5 指定名称）：显示中由拥有线程定时（默认 250ms）+
    /// 必需系统消息（WM_DWMCOMPOSITIONCHANGED / WM_DISPLAYCHANGE / WM_DPICHANGED）
    /// 复查 DWM/样式/物理几何/精确 affinity；任一方面失效 → 撤框 + token 失效 +
    /// 按所属 token 报故障（E_REGION_BORDER_LOST 语义）；**不自动修复/不重建/
    /// 不带病继续**；确认清理完成后允许新录制；检查是采样的配置健康——仅通过
    /// 复查点检测（无连续像素证明；该局限由故障语义承载，无法用正测试断言）。
    #[test]
    fn unit_region_border_health_failure_policy() {
        // ── A：默认节奏钉子（§3.2 定值） ──
        assert_eq!(
            BorderConfig::default().health_interval,
            Duration::from_millis(250),
            "§3.2：健康复查固定 250ms"
        );
        assert_eq!(
            BorderConfig::default().confirm_timeout,
            Duration::from_secs(2),
            "§3.3：确认限时 2s"
        );

        let r = rect(100, 200, 640, 360);
        let healthy = || healthy_for(r);
        let variants: [(&str, BorderHealth, HealthAspect); 5] = [
            ("DWM 合成关闭", BorderHealth { dwm_enabled: false, ..healthy() }, HealthAspect::DwmDisabled),
            ("样式被改动", BorderHealth { styles_match: false, ..healthy() }, HealthAspect::StylesMismatch),
            (
                "物理几何不符",
                BorderHealth { rect: rect(r.x + 1, r.y, r.width, r.height), ..healthy() },
                HealthAspect::GeometryMismatch,
            ),
            ("affinity 非精确 0x11", BorderHealth { affinity: 0x0000_0001, ..healthy() }, HealthAspect::AffinityMismatch),
            ("窗口被外部销毁", BorderHealth { window_alive: false, ..healthy() }, HealthAspect::WindowGone),
        ];

        // ── B：定时复查发现失效 → 撤框/失效/故障；不自动修复；确认后接受新录制 ──
        for (name, bad, want_aspect) in variants {
            let h = FakeHandle::new();
            let mgr = spawn_with(&h, cfg(1000, 1000, 20, 8)); // 20ms 定时：采样驱动
            let faults: mpsc::Receiver<BorderFault> =
                mgr.take_fault_receiver().expect("fault receiver");
            let t = mgr.new_token();
            mgr.prepare(t, r).unwrap_or_else(|e| panic!("{name}: prepare 失败: {e:?}"));
            mgr.show(t).unwrap_or_else(|e| panic!("{name}: show 失败: {e:?}"));

            h.lock().health_result = Some(Ok(bad)); // 下一次采样发现失效
            let fault = faults
                .recv_timeout(Duration::from_secs(2))
                .unwrap_or_else(|e| panic!("{name}: 应收到健康故障（{e:?}）"));
            assert_eq!(fault.token, t, "{name}：故障必须归属所属路的 token（仅该路停止）");
            assert_eq!(fault.aspect, want_aspect, "{name}：故障分类（E_REGION_BORDER_LOST 语义）");

            // 拥有线程撤框；不自动修复/不重建/不带病继续
            assert!(
                soon(Duration::from_secs(1), || h.count_op_for("destroy", t) == 1),
                "{name}：拥有线程应撤下边框"
            );
            thread::sleep(Duration::from_millis(150)); // 给可能存在的错误"自动重建"暴露机会
            assert_eq!(
                h.count_op_for("create", t),
                1,
                "{name}：健康失败不得自动修复/重建窗口"
            );
            assert!(h.visible_windows() == 0, "{name}：失效边框不得保持可见");
            assert!(
                soon(Duration::from_secs(1), || mgr.status(t) == BorderStatus::Destroyed),
                "{name}：token 应失效为 Destroyed"
            );
            assert!(
                matches!(mgr.show(t), Err(BorderError::InvalidToken(_))),
                "{name}：失效 token 不得再显示"
            );
            let d = mgr.dispose(t);
            assert!(matches!(d, Ok(_)), "{name}：故障后清理已确认，重复 dispose 幂等（得到 {d:?}）");

            // 环境恢复（夹具侧）：仅在此清除脚本化失效快照——上方故障归属/无自动修复/
            // 销毁/token 失效断言已全部完成，生产状态（t=Destroyed、故障已消费）不重置、
            // 失败检查不放宽。新 token 的 prepare/show 必须在恢复后的健康环境下重新通过
            // 全部能力门槛与显示前复查（与能力测试的显示前复查要求一致）。
            h.lock().health_result = None;

            // 确认清理完成后允许新录制；新边框可见
            let t2 = mgr.new_token();
            mgr.prepare(t2, r).unwrap_or_else(|e| panic!("{name}: 确认销毁后应允许新边框: {e:?}"));
            mgr.show(t2).unwrap_or_else(|e| panic!("{name}: 新边框应可显示: {e:?}"));
            assert_eq!(h.visible_windows(), 1, "{name}：仅新边框可见");
            mgr.shutdown().expect("shutdown");
        }

        // ── C：必需系统消息即时复查（不等定时器） ──
        let h = FakeHandle::new();
        // 健康间隔 60s：若实现只靠定时器，测试窗口内不会有第二次复查
        let mgr = spawn_with(&h, cfg(1000, 1000, 60_000, 8));
        let faults = mgr.take_fault_receiver().expect("fault receiver");
        let t = mgr.new_token();
        mgr.prepare(t, r).expect("prepare");
        mgr.show(t).expect("show");
        thread::sleep(Duration::from_millis(150)); // 稳定基线（无定时 tick、无消息）
        let mut baseline = h.count_op("health");

        let messages = [
            SystemEvent::DwmCompositionChanged,
            SystemEvent::DisplayChange,
            SystemEvent::DpiChanged,
        ];
        for m in messages {
            h.push_wake(NativeWake::System(m));
            let target = baseline + 1;
            assert!(
                soon(Duration::from_millis(700), || h.count_op("health") >= target),
                "系统消息 {m:?} 应触发即时复查（不得等待 60s 定时器）"
            );
            baseline = h.count_op("health");
        }

        // 复查全部健康：不产生故障
        assert!(faults.try_recv().is_err(), "健康正常时不得误报故障");
        mgr.dispose(t).expect("dispose");
        mgr.shutdown().expect("shutdown");
    }

    // ─────────────────────────────────────────────────────────────────────────
    // 007 TDD-B2 家族 Red（REQ-6/7 §3.2/§3.3；
    // docs/reviews/007-b2-policy-lifecycle-review-2026-11-10.md 内聚修正计划）。
    //
    // 一次内聚失败家族（watchdog EXTEND）：①销毁失败矩阵 ②满队列投递期限
    // ③取消×提交仲裁竞态 ④维护公平 ⑤满队列 Drop 收敛 ⑥健康/Shutdown 未决证据
    //（+ 提交内核结构性 Red，见模块尾）。仅用 raw Native fake（脚本化结果 +
    // 确定性门闩）驱动真实管理器，不建模型策略；断言**聚合报告全部违规**
    //（首个失败不遮蔽其余变体）；FamilyGuard 在任意路径（含 panic 展开）先开
    // 全部门闩再短预算 shutdown——focused runner 永不悬挂。
    // ─────────────────────────────────────────────────────────────────────────
    mod family {
        use super::*;

        /// 聚合违规（Red 期望非空；Green 后必须为空——不放宽任何断言）。
        fn expect_true(violations: &mut Vec<String>, label: &str, cond: bool, detail: String) {
            if !cond {
                violations.push(format!("{label}: {detail}"));
            }
        }

        /// 家族守卫：任意离开路径（含 panic 展开）先开全部门闩，再对持有 manager
        /// 做短预算 shutdown——拥有线程必被释放，测试进程不悬挂。
        struct FamilyGuard {
            gates: Vec<Gate>,
            mgr: Option<Arc<RegionBorderManager>>,
        }

        impl Drop for FamilyGuard {
            fn drop(&mut self) {
                for g in &self.gates {
                    g.open();
                }
                if let Some(m) = self.mgr.take() {
                    let _ = m.shutdown();
                }
            }
        }

        fn guard(gates: Vec<Gate>, mgr: Arc<RegionBorderManager>) -> FamilyGuard {
            FamilyGuard {
                gates,
                mgr: Some(mgr),
            }
        }

        /// 后台线程运行可能有界阻塞的调用（满队列 send/dispose 等绝不占主线程）。
        fn bg_call<T: Send + 'static>(
            f: impl FnOnce() -> T + Send + 'static,
        ) -> mpsc::Receiver<T> {
            let (tx, rx) = mpsc::channel();
            thread::spawn(move || {
                let _ = tx.send(f());
            });
            rx
        }

        /// 公共调用方（watchdog REVISE）：进入调用前发**就绪信号**，结果经通道回传；
        /// 不窥探队列/内部状态。就绪=线程已发起公共 API 调用。
        fn bg_caller_ready<T: Send + 'static>(
            f: impl FnOnce() -> T + Send + 'static,
        ) -> (mpsc::Receiver<()>, mpsc::Receiver<T>) {
            let (tx_ready, rx_ready) = mpsc::channel();
            let (tx, rx) = mpsc::channel();
            thread::spawn(move || {
                let _ = tx_ready.send(());
                let _ = tx.send(f());
            });
            (rx_ready, rx)
        }

        /// 确定性入场断言：拥有线程确已进入指定原生操作（操作日志可观测），
        /// 替代固定 sleep；失败记为前置违规。
        fn owner_entered(v: &mut Vec<String>, h: &FakeHandle, op: &str, tok: BorderToken) {
            let label = "前置";
            let ok = soon(Duration::from_secs(2), || h.count_op_for(op, tok) == 1);
            expect_true(
                v,
                label,
                ok,
                format!("拥有线程未进入 {op} 操作（确定性入场失败，场景不成立）"),
            );
        }

        // ───────── 家族 1（REQ-6 §3.3/错误表）：销毁失败矩阵 ─────────

        /// prepare 期失败（set/get/affinity 配置）× destroy 也失败：
        /// 原始诊断保留、未决不伪报、窗口登记保留、阻止新 prepare、清错后收敛。
        fn cleanup_reject_variant(
            v: &mut Vec<String>,
            name: &str,
            setup: impl FnOnce(&FakeHandle),
            orig_frag: &str,
        ) {
            let h = FakeHandle::new();
            setup(&h);
            h.lock().destroy_result = Some(Err(NativeError("destroy fail".into())));
            let mgr = Arc::new(spawn_with(&h, cfg(400, 300, 60_000, 8)));
            let g = guard(vec![], Arc::clone(&mgr));
            let r = rect(0, 0, 320, 240);
            let t = mgr.new_token();
            let prep = mgr.prepare(t, r);
            expect_true(
                v,
                name,
                matches!(&prep, Err(BorderError::Unavailable(msg)) if msg.contains(orig_frag)),
                format!("原始失败诊断须保留（{orig_frag:?} 子串；得到 {prep:?}）"),
            );
            expect_true(
                v,
                name,
                mgr.status(t) == BorderStatus::PendingCleanup,
                format!("销毁未确认必须保留未决（得到 {:?}，不得伪报 Destroyed）", mgr.status(t)),
            );
            expect_true(
                v,
                name,
                h.window_count() == 1,
                format!("销毁未确认须保留窗口登记（fake 窗口 {} 个）", h.window_count()),
            );
            let t2 = mgr.new_token();
            let admit = mgr.prepare(t2, r);
            expect_true(
                v,
                name,
                matches!(admit, Err(BorderError::CleanupPending(_))),
                format!("未决现场必须阻止新 prepare（得到 {admit:?}）"),
            );
            if admit.is_ok() {
                let _ = mgr.dispose(t2); // 异常通过时归一化，守卫可清理
            }
            // 夹具修正（watchdog v2）：收敛/重试前必须清除**全部**注入脚本——变体自身
            // 的能力失败脚本（set/get/affinity）此前残留，使"收敛后接受新 prepare"
            // 成为虚假失败；不得因夹具缺陷指控生产行为，也不得借机放宽任何断言。
            {
                let mut s = h.lock();
                s.destroy_result = None;
                s.set_exclusion_result = None;
                s.get_exclusion_result = None;
            }
            let converged = soon(Duration::from_secs(2), || {
                mgr.status(t) == BorderStatus::Destroyed && h.window_count() == 0
            });
            expect_true(
                v,
                name,
                converged,
                format!(
                    "错误清除后须收敛（status={:?}，fake 窗口 {} 个——窗口句柄不得泄漏）",
                    mgr.status(t),
                    h.window_count()
                ),
            );
            let retry = mgr.prepare(mgr.new_token(), r);
            expect_true(
                v,
                name,
                retry.is_ok(),
                format!("收敛后必须接受新 prepare（得到 {retry:?}）"),
            );
            drop(g);
        }

        /// show 失败 × destroy 也失败：同一未决/阻止/收敛契约。
        fn cleanup_show_variant(v: &mut Vec<String>) {
            let name = "show 失败";
            let h = FakeHandle::new();
            h.lock().show_result = Some(Err(NativeError("show fail".into())));
            h.lock().destroy_result = Some(Err(NativeError("destroy fail".into())));
            let mgr = Arc::new(spawn_with(&h, cfg(400, 300, 60_000, 8)));
            let g = guard(vec![], Arc::clone(&mgr));
            let r = rect(0, 0, 320, 240);
            let t = mgr.new_token();
            mgr.prepare(t, r).expect("前置 prepare（无 show/destroy 干预）");
            let shown = mgr.show(t);
            expect_true(
                v,
                name,
                matches!(&shown, Err(BorderError::Unavailable(msg)) if msg.contains("显示边框失败")),
                format!("原始失败诊断须保留（得到 {shown:?}）"),
            );
            expect_true(
                v,
                name,
                mgr.status(t) == BorderStatus::PendingCleanup,
                format!("销毁未确认必须保留未决（得到 {:?}）", mgr.status(t)),
            );
            expect_true(
                v,
                name,
                h.window_count() == 1,
                format!("销毁未确认须保留窗口登记（fake 窗口 {} 个）", h.window_count()),
            );
            let t2 = mgr.new_token();
            let admit = mgr.prepare(t2, r);
            expect_true(
                v,
                name,
                matches!(admit, Err(BorderError::CleanupPending(_))),
                format!("未决现场必须阻止新 prepare（得到 {admit:?}）"),
            );
            if admit.is_ok() {
                let _ = mgr.dispose(t2);
            }
            h.lock().show_result = None;
            h.lock().destroy_result = None;
            let converged = soon(Duration::from_secs(2), || {
                mgr.status(t) == BorderStatus::Destroyed && h.window_count() == 0
            });
            expect_true(
                v,
                name,
                converged,
                format!(
                    "错误清除后须收敛（status={:?}，fake 窗口 {} 个）",
                    mgr.status(t),
                    h.window_count()
                ),
            );
            drop(g);
        }

        /// 确认超时回滚 × 迟到创建 × destroy 失败：迟到完成不得伪报 Destroyed。
        fn cleanup_timeout_variant(v: &mut Vec<String>) {
            let name = "确认超时回滚";
            let h = FakeHandle::new();
            let create_gate = Gate::closed();
            h.lock().create_gate = Some(create_gate.clone());
            h.lock().destroy_result = Some(Err(NativeError("destroy fail".into())));
            let mgr = Arc::new(spawn_with(&h, cfg(250, 300, 60_000, 8)));
            let g = guard(vec![create_gate.clone()], Arc::clone(&mgr));
            let r = rect(0, 0, 320, 240);
            let t = mgr.new_token();
            let prep = bg_prepare(Arc::clone(&mgr), t, r);
            let res = prep
                .recv_timeout(Duration::from_secs(1))
                .expect("prepare 应有界超时返回");
            expect_true(
                v,
                name,
                matches!(res, Err(BorderError::ConfirmTimeout(_))),
                format!("确认超时须显式（得到 {res:?}）"),
            );
            create_gate.open(); // 迟到的原生创建完成 → 销毁失败
            thread::sleep(Duration::from_millis(300));
            expect_true(
                v,
                name,
                mgr.status(t) == BorderStatus::PendingCleanup,
                format!("迟到完成+销毁失败必须保持未决（得到 {:?}）", mgr.status(t)),
            );
            expect_true(
                v,
                name,
                h.window_count() == 1,
                format!("迟到创建的窗口须保留登记等待重试（fake 窗口 {} 个）", h.window_count()),
            );
            let admit = mgr.prepare(mgr.new_token(), r);
            expect_true(
                v,
                name,
                matches!(admit, Err(BorderError::CleanupPending(_))),
                format!("未决现场必须阻止新 prepare（得到 {admit:?}）"),
            );
            h.lock().destroy_result = None;
            let converged = soon(Duration::from_secs(2), || {
                mgr.status(t) == BorderStatus::Destroyed && h.window_count() == 0
            });
            expect_true(
                v,
                name,
                converged,
                format!(
                    "错误清除后须收敛（status={:?}，fake 窗口 {} 个）",
                    mgr.status(t),
                    h.window_count()
                ),
            );
            drop(g);
        }

        #[test]
        fn unit_region_border_family_cleanup_failure_matrix() {
            let mut v = Vec::new();
            cleanup_reject_variant(&mut v, "set_exclusion 失败", |h| {
                h.lock().set_exclusion_result = Some(Err(NativeError("set fail".into())));
            }, "设置捕获排除失败");
            cleanup_reject_variant(&mut v, "get_exclusion 失败", |h| {
                h.lock().get_exclusion_result = Some(Err(NativeError("get fail".into())));
            }, "affinity 回读失败");
            cleanup_reject_variant(&mut v, "affinity 非精确 0x11", |h| {
                h.lock().get_exclusion_result = Some(Ok(0x0000_0001));
            }, "回读非精确");
            cleanup_show_variant(&mut v);
            cleanup_timeout_variant(&mut v);
            assert!(
                v.is_empty(),
                "家族 Red：销毁失败矩阵 {} 项违规（Green 后逐项消除，不得放宽）：\n  - {}",
                v.len(),
                v.join("\n  - ")
            );
        }

        // ───────── 家族 2（REQ-6 §3.3）：满队列公共投递期限 ─────────

        /// 纯公共行为版（watchdog REVISE，v3）：先**公开** prepare 全部 Show 目标；
        /// 拥有线程被观察到的 Fake show 门闩持有；启动**多于容量**的混合公共调用方
        ///（4 Prepare + 4 Show > 容量 2，各自就绪信号，不窥探队列/内部状态）。
        /// 公共观察截止（confirm 2s + 500ms 余量）约束全部回执：排队超时**或**立即
        /// 满错均可（不钉谁赢得入队）；未返回 = 投递无界。拥有线程保持阻塞直至
        /// 全部调用方预算到期才放行；结算后全部候选必须**零**迟到 create/show、
        /// 零 Prepared/Shown。六类违规按候选聚合（all()/坏 ID 清单）。等待仅持
        /// 原始 Fake 门闩，不持 fake/state 锁；全部 recv 有界，断言失败也放行。
        #[test]
        fn unit_region_border_family_submission_deadline() {
            let mut v = Vec::new();
            let h = FakeHandle::new();
            let show_gate = Gate::closed();
            h.lock().show_gate = Some(show_gate.clone());
            // 确认 2s：观察窗口 2.5s（confirm+500ms）严格覆盖，前置毫秒级完成
            let mgr = Arc::new(spawn_with(&h, cfg(2000, 300, 60_000, 2)));
            let g = guard(vec![show_gate.clone()], Arc::clone(&mgr));
            let r = rect(0, 0, 320, 240);

            // 公开先备好持有者与全部 Show 目标（4 个 Prepare 候选为全新 token）
            let t_hold = mgr.new_token();
            let show_targets: Vec<BorderToken> = (0..4).map(|_| mgr.new_token()).collect();
            let prep_targets: Vec<BorderToken> = (0..4).map(|_| mgr.new_token()).collect();
            let mut setup_ok = true;
            for t in std::iter::once(t_hold).chain(show_targets.iter().copied()) {
                if mgr.prepare(t, r).is_err() {
                    setup_ok = false;
                }
            }
            expect_true(
                &mut v,
                "满队列投递",
                setup_ok,
                "前置失败：Show 目标未能公开 prepare".into(),
            );

            // 拥有线程被持有在观察到的 Fake show 门闩内
            let s_hold = bg_show(Arc::clone(&mgr), t_hold);
            owner_entered(&mut v, &h, "show_no_activate", t_hold);

            // 混合公共调用方（4+4 > 2）：就绪信号后各自发起公共调用
            struct Caller {
                kind: &'static str,
                id: usize,
                result: mpsc::Receiver<Result<(), BorderError>>,
            }
            let mut callers: Vec<Caller> = Vec::new();
            let mut readies: Vec<mpsc::Receiver<()>> = Vec::new();
            for (i, t) in prep_targets.iter().enumerate() {
                let m = Arc::clone(&mgr);
                let tk = *t; // 拥有值（闭包须 'static，不借用局部迭代目标）
                let (rd, rx) = bg_caller_ready(move || m.prepare(tk, r));
                readies.push(rd);
                callers.push(Caller { kind: "prepare", id: i + 1, result: rx });
            }
            for (i, t) in show_targets.iter().enumerate() {
                let m = Arc::clone(&mgr);
                let tk = *t;
                let (rd, rx) = bg_caller_ready(move || m.show(tk));
                readies.push(rd);
                callers.push(Caller { kind: "show", id: i + 1, result: rx });
            }
            // 收齐 8 个就绪信号（公共入场信号，不窥探队列；逐信号只消费一次）
            let mut got_ready: Vec<bool> = vec![false; callers.len()];
            let all_ready = soon(Duration::from_secs(2), || {
                for (rd, seen) in readies.iter().zip(got_ready.iter_mut()) {
                    if !*seen && rd.try_recv().is_ok() {
                        *seen = true;
                    }
                }
                got_ready.iter().all(|b| *b)
            });
            expect_true(
                &mut v,
                "满队列投递",
                all_ready,
                "前置失败：8 个公共调用方未全部发出就绪信号".into(),
            );

            // 公共观察窗口（confirm+500ms）：期内允许排队超时或立即满错（不钉赢家）；
            // None = 预算内未返回（投递无界）。拥有线程保持阻塞直至窗口结束。
            let deadline = Instant::now() + Duration::from_millis(2500);
            let mut results: Vec<Option<Result<(), BorderError>>> =
                callers.iter().map(|_| None).collect();
            let mut window_open = true;
            while window_open {
                window_open = false;
                for (c, slot) in callers.iter().zip(results.iter_mut()) {
                    if slot.is_none() {
                        let now = Instant::now();
                        if now < deadline {
                            window_open = true;
                            if let Ok(x) = c.result.recv_timeout(deadline - now) {
                                *slot = Some(x);
                            }
                        } else if let Ok(x) = c.result.try_recv() {
                            *slot = Some(x);
                        }
                    }
                }
            }

            // 类别 1/2：投递有界（预算内未返回的坏 ID 清单；≥1 即缺陷）
            let bad_prep: Vec<String> = callers
                .iter()
                .zip(results.iter())
                .filter(|(c, s)| c.kind == "prepare" && s.is_none())
                .map(|(c, _)| format!("P{}", c.id))
                .collect();
            let bad_show: Vec<String> = callers
                .iter()
                .zip(results.iter())
                .filter(|(c, s)| c.kind == "show" && s.is_none())
                .map(|(c, _)| format!("S{}", c.id))
                .collect();
            expect_true(
                &mut v,
                "满队列投递",
                bad_prep.is_empty(),
                format!("Prepare 调用方在观察窗口内未返回（投递无界）：{bad_prep:?}"),
            );
            expect_true(
                &mut v,
                "满队列投递",
                bad_show.is_empty(),
                format!("Show 调用方在观察窗口内未返回（投递无界）：{bad_show:?}"),
            );

            // 全部预算已到期 → 放行排空 → 回调节算（有界）
            show_gate.open();
            let settled = soon(Duration::from_secs(4), || {
                for (c, slot) in callers.iter().zip(results.iter_mut()) {
                    if slot.is_none() {
                        if let Ok(x) = c.result.try_recv() {
                            *slot = Some(x);
                        }
                    }
                }
                results.iter().all(|s| s.is_some())
            });
            expect_true(
                &mut v,
                "满队列投递",
                settled,
                "放行后 4s 内回调未全部结算（排空异常）".into(),
            );
            let _ = s_hold.recv_timeout(Duration::from_millis(2500));

            // 类别 3..6：零迟到执行（逐候选 all()，坏 ID 清单）
            let late_create: Vec<String> = prep_targets
                .iter()
                .enumerate()
                .filter(|(_, t)| h.count_op_for("create", **t) > 0)
                .map(|(i, _)| format!("P{}", i + 1))
                .collect();
            let late_prepared: Vec<String> = prep_targets
                .iter()
                .enumerate()
                .filter(|(_, t)| mgr.status(**t) == BorderStatus::Prepared)
                .map(|(i, _)| format!("P{}", i + 1))
                .collect();
            let late_shown_op: Vec<String> = show_targets
                .iter()
                .enumerate()
                .filter(|(_, t)| h.count_op_for("show_no_activate", **t) > 0)
                .map(|(i, _)| format!("S{}", i + 1))
                .collect();
            let late_shown: Vec<String> = show_targets
                .iter()
                .enumerate()
                .filter(|(_, t)| mgr.status(**t) == BorderStatus::Shown)
                .map(|(i, _)| format!("S{}", i + 1))
                .collect();
            expect_true(
                &mut v,
                "迟到执行",
                late_create.is_empty(),
                format!("超预算 Prepare 不得迟到创建：{late_create:?}"),
            );
            expect_true(
                &mut v,
                "迟到执行",
                late_prepared.is_empty(),
                format!("超预算 Prepare 不得迟到提交 Prepared：{late_prepared:?}"),
            );
            expect_true(
                &mut v,
                "迟到执行",
                late_shown_op.is_empty(),
                format!("超预算 Show 不得迟到显示：{late_shown_op:?}"),
            );
            expect_true(
                &mut v,
                "迟到执行",
                late_shown.is_empty(),
                format!("超预算 Show 不得迟到提交 Shown：{late_shown:?}"),
            );
            drop(g);
            assert!(
                v.is_empty(),
                "家族 Red：满队列公共投递期限 {} 项类别违规：\n  - {}",
                v.len(),
                v.join("\n  - ")
            );
        }

        // ───────── 家族 3（REQ-6 §3.3）：取消×提交仲裁竞态（确定性门闩） ─────────

        /// dispose 落在 get_exclusion 门闩内（越过 prepare 已有的取消复查点）：
        /// 迟到的 affinity 回读完成不得提交 Prepared（复活取消）；取消必须胜出并
        /// 收敛（窗口销毁、未决计数回落、新 prepare 可入）。
        fn cancel_race_get_exclusion(v: &mut Vec<String>) {
            let name = "取消×提交（get_exclusion 门闩）";
            let h = FakeHandle::new();
            let ge_gate = Gate::closed();
            h.lock().get_exclusion_gate = Some(ge_gate.clone());
            let mgr = Arc::new(spawn_with(&h, cfg(1000, 400, 60_000, 4)));
            let g = guard(vec![ge_gate.clone()], Arc::clone(&mgr));
            let r = rect(0, 0, 320, 240);
            let t = mgr.new_token();
            let prep = bg_prepare(Arc::clone(&mgr), t, r);
            owner_entered(v, &h, "get_exclusion", t); // 确定性入场（替代固定 sleep）
            let m_dis = Arc::clone(&mgr);
            let _ = bg_call(move || m_dis.dispose(t))
                .recv_timeout(Duration::from_secs(1))
                .expect("dispose 应在清理等待超时内有界返回");
            ge_gate.open(); // 迟到的回读完成
            let res = prep
                .recv_timeout(Duration::from_secs(1))
                .expect("prepare 回执有界返回");
            expect_true(
                v,
                name,
                res.is_err(),
                format!("已取消的 prepare 不得回执成功（得到 {res:?}）——迟到完成复活了取消"),
            );
            let settled = soon(Duration::from_millis(1200), || {
                mgr.status(t) == BorderStatus::Destroyed && h.window_count() == 0
            });
            expect_true(
                v,
                name,
                settled,
                format!(
                    "取消必须胜出并收敛（status={:?}，fake 窗口 {} 个）",
                    mgr.status(t),
                    h.window_count()
                ),
            );
            let retry = mgr.prepare(mgr.new_token(), r);
            expect_true(
                v,
                name,
                retry.is_ok(),
                format!("仲裁收敛后新 prepare 应被接受（得到 {retry:?}）——未决计数卡死即缺陷"),
            );
            drop(g);
        }

        /// dispose 落在 show_no_activate 门闩内：迟到的显示完成不得提交 Shown；
        /// 回滚销毁恰一次、回执真实、取消胜出收敛。
        fn cancel_race_show(v: &mut Vec<String>) {
            let name = "取消×提交（show_no_activate 门闩）";
            let h = FakeHandle::new();
            let show_gate = Gate::closed();
            h.lock().show_gate = Some(show_gate.clone());
            let mgr = Arc::new(spawn_with(&h, cfg(1000, 400, 60_000, 4)));
            let g = guard(vec![show_gate.clone()], Arc::clone(&mgr));
            let r = rect(0, 0, 320, 240);
            let t = mgr.new_token();
            mgr.prepare(t, r).expect("前置 prepare");
            let shown = bg_show(Arc::clone(&mgr), t);
            owner_entered(v, &h, "show_no_activate", t); // 确定性入场（替代固定 sleep）
            let m_dis = Arc::clone(&mgr);
            let _ = bg_call(move || m_dis.dispose(t))
                .recv_timeout(Duration::from_secs(1))
                .expect("dispose 有界返回");
            show_gate.open(); // 迟到的显示完成
            let res = shown
                .recv_timeout(Duration::from_secs(1))
                .expect("show 回执有界返回");
            expect_true(
                v,
                name,
                res.is_err(),
                format!("已取消的 show 不得回执成功（得到 {res:?}）"),
            );
            let settled = soon(Duration::from_millis(1200), || {
                mgr.status(t) == BorderStatus::Destroyed && h.window_count() == 0
            });
            expect_true(
                v,
                name,
                settled,
                format!(
                    "迟到可见必须撤下并收敛（status={:?}，fake 窗口 {} 个）",
                    mgr.status(t),
                    h.window_count()
                ),
            );
            expect_true(
                v,
                name,
                h.count_op_for("destroy", t) == 1,
                format!("迟到清理须真实且恰一次（destroy×{}）", h.count_op_for("destroy", t)),
            );
            drop(g);
        }

        #[test]
        fn unit_region_border_family_cancel_commit_races() {
            let mut v = Vec::new();
            cancel_race_get_exclusion(&mut v);
            cancel_race_show(&mut v);
            assert!(
                v.is_empty(),
                "家族 Red：取消×提交仲裁 {} 项违规：\n  - {}",
                v.len(),
                v.join("\n  - ")
            );
        }

        // ───────── 家族 4（REQ-7 §3.2）：持续负载下的维护公平 ─────────

        /// 排队负载不得无限延后取消扫描与到期健康复查：t1 显示卡门闩、t2/t3 show
        /// 排队、t2 被取消后放行——撤下 t2 与 t1 的到期健康复查必须**先于** t3 的
        /// show_no_activate 执行（确定性门闩，不靠概率重跑）。
        #[test]
        fn unit_region_border_family_maintenance_fairness() {
            let mut v = Vec::new();
            let h = FakeHandle::new();
            let show_gate = Gate::closed();
            h.lock().show_gate = Some(show_gate.clone());
            // 容量 2：唯一负载 t3 的 show 入队后仍有空位（公共前提见下）
            let mgr = Arc::new(spawn_with(&h, cfg(4000, 400, 20, 2)));
            let g = guard(vec![show_gate.clone()], Arc::clone(&mgr));
            let r = rect(0, 0, 320, 240);
            let t1 = mgr.new_token();
            let t2 = mgr.new_token();
            let t3 = mgr.new_token();
            for t in [t1, t2, t3] {
                let p = mgr.prepare(t, r);
                expect_true(&mut v, "维护公平", p.is_ok(), format!("前置 prepare：{p:?}"));
            }
            let s1 = bg_show(Arc::clone(&mgr), t1); // 拥有线程卡在 t1 的 show
            owner_entered(&mut v, &h, "show_no_activate", t1); // 确定性入场
            // 公共负载前提（v3，无队列探测）：t3 的 show 是**唯一**提交、队列容量 2
            // 且空 ⇒ send 不可能阻塞，线程一旦运行即必然入队。以公共就绪信号确认
            // 调用已发起，再给一次性 300ms 调度宽限（等待单次线程启动，非概率重跑）。
            let m3 = Arc::clone(&mgr);
            let (ready3, s3) = bg_caller_ready(move || m3.show(t3));
            expect_true(
                &mut v,
                "维护公平",
                ready3.recv_timeout(Duration::from_secs(1)).is_ok(),
                "前置失败：t3 公共 show 调用方未就绪".into(),
            );
            thread::sleep(Duration::from_millis(300)); // 一次性调度宽限（唯一提交者必已入队）
            // t2 原子取消（拥有线程停滞 → dispose 有界未决返回）
            let m_dis = Arc::clone(&mgr);
            let _ = bg_call(move || m_dis.dispose(t2))
                .recv_timeout(Duration::from_secs(1))
                .expect("dispose 有界返回");
            show_gate.open(); // t1 显示完成 → 维护（撤 t2、t1 到期健康）与负载（t3 show）竞争
            let done = soon(Duration::from_secs(3), || {
                h.count_op_for("show_no_activate", t3) == 1
                    && h.count_op_for("destroy", t2) == 1
                    && h.count_op_for("health", t1) >= 2 // 显示前 1 次 + 显示后到期复查 ≥1 次
            });
            expect_true(
                &mut v,
                "维护公平",
                done,
                format!(
                    "3s 内事件未齐备（t3 show×{}、t2 destroy×{}、t1 health×{}）",
                    h.count_op_for("show_no_activate", t3),
                    h.count_op_for("destroy", t2),
                    h.count_op_for("health", t1)
                ),
            );
            if done {
                let ops = h.ops();
                let idx = |op: &str, tok: BorderToken, after: usize| -> Option<usize> {
                    ops.iter()
                        .enumerate()
                        .filter(|(i, o)| *i >= after && o.op == op && o.token == Some(tok))
                        .map(|(i, _)| i)
                        .next()
                };
                let shown1 = idx("show_no_activate", t1, 0).expect("t1 show op");
                let show3 = idx("show_no_activate", t3, 0).expect("t3 show op");
                match idx("health", t1, shown1 + 1) {
                    Some(health1) => expect_true(
                        &mut v,
                        "维护公平",
                        health1 < show3,
                        format!("t1 到期健康复查被排队 show 饿死（health#{health1} ≥ t3 show#{show3}）"),
                    ),
                    None => v.push("维护公平: t1 显示后无到期健康复查（被负载饿死）".into()),
                }
                match idx("destroy", t2, 0) {
                    Some(destroy2) => expect_true(
                        &mut v,
                        "维护公平",
                        destroy2 < show3,
                        format!("已取消 t2 的撤下被排队 show 饿死（destroy#{destroy2} ≥ t3 show#{show3}）"),
                    ),
                    None => v.push("维护公平: t2 从未被撤下".into()),
                }
            }
            let _ = s1.recv_timeout(Duration::from_millis(300));
            let _ = s3.recv_timeout(Duration::from_millis(300));
            drop(g);
            assert!(
                v.is_empty(),
                "家族 Red：维护公平 {} 项违规：\n  - {}",
                v.len(),
                v.join("\n  - ")
            );
        }

        // ───────── 家族 5（REQ-6 §3.3）：满队列 Drop 收敛 ─────────

        /// 纯公共行为版（watchdog REVISE，v3；plan-reviewer 核准 Drop/可观测性澄清）：
        /// 容量 2 下公开 prepare 阻塞 Show 目标 t1 + t2 + t3 **和一个未提交命令的
        /// Prepared 空闲 token**；拥有线程被观察到的 show 门闩持有后，再发起**恰好**
        /// 两个其他公共 show 调用（调用方在回执送达前显式释放所持 manager Arc）。
        /// 要求三份 **token 匹配**的 ConfirmTimeout 回执（预算内、拥有线程仍被持有；
        /// 两个提交恰好填满容量、无竞争——排队超时与 Green 的有界投递兼容）。
        /// 断言外部 manager 引用确为最后一个后，有界 Drop 最后 manager（无新
        /// shutdown）；放行后**全部**窗口（含未触碰的 Prepared）必须消失且拥有
        /// 线程退出（只读 Shared Arc 强计数探针；不使用任何私有队列探测）。
        #[test]
        fn unit_region_border_family_drop_full_queue() {
            let mut v = Vec::new();
            let h = FakeHandle::new();
            let show_gate = Gate::closed();
            h.lock().show_gate = Some(show_gate.clone());
            let mgr = Arc::new(spawn_with(&h, cfg(250, 300, 60_000, 2)));
            // 守卫只持门闩不持 manager（否则"最后一个 manager"不成立）
            let g = FamilyGuard {
                gates: vec![show_gate.clone()],
                mgr: None,
            };
            let r = rect(0, 0, 320, 240);
            let t1 = mgr.new_token();
            let t2 = mgr.new_token();
            let t3 = mgr.new_token();
            let t_idle = mgr.new_token(); // 未提交任何命令的 Prepared（全资源清理验证）
            for t in [t1, t2, t3, t_idle] {
                let p = mgr.prepare(t, r);
                expect_true(&mut v, "满队列 Drop", p.is_ok(), format!("前置 prepare：{p:?}"));
            }
            // 公共 show 调用方：回执送达前显式释放所持 manager Arc
            let show_caller = |t: BorderToken| -> mpsc::Receiver<Result<(), BorderError>> {
                let m = Arc::clone(&mgr);
                bg_call(move || {
                    let out = m.show(t);
                    drop(m);
                    out
                })
            };
            // 拥有线程被持有在观察到的 show 门闩内（t1 的公共 show）
            let s1 = show_caller(t1);
            owner_entered(&mut v, &h, "show_no_activate", t1);
            // 恰好两个其他公共 show 调用
            let s2 = show_caller(t2);
            let s3 = show_caller(t3);
            // 拥有线程仍被持有期间：三份 token 匹配的 ConfirmTimeout（各有界 1s）
            let r1 = s1.recv_timeout(Duration::from_secs(1)).expect("s1 有界返回");
            let r2 = s2.recv_timeout(Duration::from_secs(1)).expect("s2 有界返回");
            let r3 = s3.recv_timeout(Duration::from_secs(1)).expect("s3 有界返回");
            expect_true(
                &mut v,
                "满队列 Drop",
                matches!(r1, Err(BorderError::ConfirmTimeout(t)) if t == t1)
                    && matches!(r2, Err(BorderError::ConfirmTimeout(t)) if t == t2)
                    && matches!(r3, Err(BorderError::ConfirmTimeout(t)) if t == t3),
                format!("三份回执须为 token 匹配的 ConfirmTimeout（{r1:?}/{r2:?}/{r3:?}）"),
            );
            // 调用方 Arc 已在回执前释放：外部仅剩主引用（"最后一个"成立）
            expect_true(
                &mut v,
                "满队列 Drop",
                Arc::strong_count(&mgr) == 1,
                format!("Drop 前外部 manager 引用应为 1（实际 {}）", Arc::strong_count(&mgr)),
            );
            // 只读 Shared Arc 探针（允许的可观测性）：强计数 1 = 拥有线程已退出
            let shared_probe = Arc::clone(&mgr.shared);
            // Drop 最后一个 manager（后台线程 + 有界回执；无任何新 shutdown）
            let dropped = bg_call(move || drop(mgr))
                .recv_timeout(Duration::from_secs(2));
            expect_true(
                &mut v,
                "满队列 Drop",
                dropped.is_ok(),
                "Drop 最后 manager 须在 2s 内返回（不得悬挂）".into(),
            );
            // 释放门闩：拥有线程必须**不经任何新 shutdown** 自行清理并退出
            show_gate.open();
            let cleaned = soon(Duration::from_secs(4), || h.window_count() == 0);
            expect_true(
                &mut v,
                "满队列 Drop",
                cleaned,
                format!(
                    "放行后须自行清理全部窗口（含未触碰的 Prepared；fake 窗口 {} 个）",
                    h.window_count()
                ),
            );
            let exited = soon(Duration::from_secs(4), || Arc::strong_count(&shared_probe) == 1);
            expect_true(
                &mut v,
                "满队列 Drop",
                exited,
                format!(
                    "放行后拥有线程须自行退出（Shared 强计数 {}，应降至 1=仅探针）",
                    Arc::strong_count(&shared_probe)
                ),
            );
            drop(g);
            assert!(
                v.is_empty(),
                "家族 Red：满队列 Drop 收敛 {} 项违规：\n  - {}",
                v.len(),
                v.join("\n  - ")
            );
        }

        // ───────── 家族 6（REQ-6/7 §3.2/§3.3/错误表）：健康/Shutdown 未决证据 ─────────

        /// 健康撤框遇销毁失败：故障事件仍送达（独立诊断），但资源保留、状态未决
        ///（不得伪报 Destroyed、不得权威宣称 Shown）、阻止接纳；清错后收敛。
        fn health_pending_variant(v: &mut Vec<String>) {
            let name = "健康撤框×销毁失败";
            let h = FakeHandle::new();
            h.lock().destroy_result = Some(Err(NativeError("destroy fail".into())));
            let mgr = Arc::new(spawn_with(&h, cfg(500, 400, 20, 8)));
            let g = guard(vec![], Arc::clone(&mgr));
            let faults = mgr.take_fault_receiver().expect("fault receiver");
            let r = rect(0, 0, 320, 240);
            let t = mgr.new_token();
            mgr.prepare(t, r).expect("prepare");
            mgr.show(t).expect("show");
            h.lock().health_result = Some(Ok(BorderHealth {
                affinity: 0x0000_0001,
                ..healthy_for(r)
            }));
            let fault = faults.recv_timeout(Duration::from_secs(2));
            expect_true(
                v,
                name,
                fault.is_ok(),
                "健康故障事件必须送达（销毁失败不得吞掉独立诊断）".into(),
            );
            if let Ok(f) = &fault {
                expect_true(
                    v,
                    name,
                    f.token == t && f.aspect == HealthAspect::AffinityMismatch,
                    format!("故障归属/分类（token={:?}, aspect={:?}）", f.token, f.aspect),
                );
            }
            expect_true(
                v,
                name,
                mgr.status(t) == BorderStatus::PendingCleanup,
                format!(
                    "销毁失败不得伪报 Destroyed、更不得权威宣称 Shown（得到 {:?}）",
                    mgr.status(t)
                ),
            );
            expect_true(
                v,
                name,
                h.window_count() == 1,
                format!("销毁未确认资源须保留（fake 窗口 {} 个）", h.window_count()),
            );
            let t3 = mgr.new_token();
            let admit = mgr.prepare(t3, r);
            expect_true(
                v,
                name,
                matches!(admit, Err(BorderError::CleanupPending(_))),
                format!("未决现场必须阻止接纳（得到 {admit:?}）"),
            );
            if admit.is_ok() {
                let _ = mgr.dispose(t3);
            }
            h.lock().destroy_result = None;
            h.lock().health_result = None;
            let converged = soon(Duration::from_secs(2), || {
                mgr.status(t) == BorderStatus::Destroyed && h.window_count() == 0
            });
            expect_true(
                v,
                name,
                converged,
                format!(
                    "错误清除后须收敛（status={:?}，fake 窗口 {} 个）",
                    mgr.status(t),
                    h.window_count()
                ),
            );
            drop(g);
        }

        /// Shutdown 遇销毁失败：不得报告干净成功、资源保留、状态未决；清错后重试
        /// 收敛（干净 Ok + 全部销毁清零）。
        fn shutdown_pending_variant(v: &mut Vec<String>) {
            let name = "Shutdown×销毁失败";
            let h = FakeHandle::new();
            h.lock().destroy_result = Some(Err(NativeError("destroy fail".into())));
            let mgr = Arc::new(spawn_with(&h, cfg(500, 400, 60_000, 8)));
            let g = guard(vec![], Arc::clone(&mgr));
            let r = rect(0, 0, 320, 240);
            let t1 = mgr.new_token();
            let t2 = mgr.new_token();
            for t in [t1, t2] {
                mgr.prepare(t, r).expect("prepare");
                mgr.show(t).expect("show");
            }
            let first = mgr.shutdown();
            expect_true(
                v,
                name,
                first.is_err(),
                format!("存在未确认销毁时 Shutdown 不得报告干净成功（得到 {first:?}）"),
            );
            expect_true(
                v,
                name,
                h.window_count() == 2,
                format!("销毁未确认资源须保留（fake 窗口 {} 个）", h.window_count()),
            );
            expect_true(
                v,
                name,
                mgr.status(t1) == BorderStatus::PendingCleanup,
                format!("Shutdown 未决不得伪报 Destroyed（得到 {:?}）", mgr.status(t1)),
            );
            h.lock().destroy_result = None;
            let second = mgr.shutdown();
            expect_true(
                v,
                name,
                second.is_ok(),
                format!("错误清除后重试 Shutdown 应收敛成功（得到 {second:?}）"),
            );
            let converged = soon(Duration::from_secs(2), || h.window_count() == 0);
            expect_true(
                v,
                name,
                converged,
                format!("收敛后窗口必须清零（fake 窗口 {} 个）", h.window_count()),
            );
            drop(g);
        }

        #[test]
        fn unit_region_border_family_health_shutdown_pending_evidence() {
            let mut v = Vec::new();
            health_pending_variant(&mut v);
            shutdown_pending_variant(&mut v);
            assert!(
                v.is_empty(),
                "家族 Red：健康/Shutdown 未决证据 {} 项违规：\n  - {}",
                v.len(),
                v.join("\n  - ")
            );
        }

        // ───────── 家族 3 内核（结构性 Red）：取消/期限/期望态的同一原子仲裁 ─────────

        /// 钉住私有提交内核（Green 必须提供；状态一律经**真实** prepare/show 置入，
        /// 不造状态、不加生产测试钩子）。签名契约：
        /// `fn commit_if_current(shared: &Shared, token: BorderToken,
        ///                       expect: TokenState, next: TokenState,
        ///                       deadline: Instant) -> Result<(), BorderError>`
        /// - 期望态一致 + 期限内 + 未取消 → Ok（原子提交）；
        /// - 实际态已被取消（CancelRequested）→ Err：迟到完成不得复活/覆盖取消；
        /// - 期限已过 → Err：不接受过期成功；
        /// - 期望态不符（陈旧观察）→ Err：不盲目写入。
        /// 该函数当前不存在 → 本测试的编译失败即**结构性** Red（不冒充行为通过；
        /// 六项家族行为 Red 见 `family-red-behavioral-v3.log`）。
        #[test]
        fn unit_region_border_family_commit_kernel_arbitration() {
            use super::super::{Shared, TokenState};
            let h = FakeHandle::new();
            let show_gate = Gate::closed();
            h.lock().show_gate = Some(show_gate.clone());
            let mgr = Arc::new(spawn_with(&h, cfg(1000, 1000, 60_000, 8)));
            let g = guard(vec![show_gate.clone()], Arc::clone(&mgr));
            let r = rect(0, 0, 320, 240);

            // 真实路径置态
            let t_happy = mgr.new_token();
            mgr.prepare(t_happy, r).expect("真实 prepare（内核测试不造状态）");
            let shared: &Shared = &mgr.shared;

            // 1) 合法迁移：期望态一致 + 期限内 → Ok（原子提交）
            let ok = super::super::commit_if_current(
                shared,
                t_happy,
                TokenState::Prepared,
                TokenState::Shown,
                Instant::now() + Duration::from_secs(1),
            );
            assert!(matches!(ok, Ok(())), "期望态一致的期限内提交应成功（得到 {ok:?}）");

            // 2) 陈旧期望：实际已 Shown，仍按 Prepared 提交 → Err（不盲目写入）
            let stale = super::super::commit_if_current(
                shared,
                t_happy,
                TokenState::Prepared,
                TokenState::Shown,
                Instant::now() + Duration::from_secs(1),
            );
            assert!(
                matches!(stale, Err(_)),
                "陈旧期望态提交必须被拒（得到 {stale:?}）"
            );

            // 3) 过期成功：期限已过 → Err（不接受过期成功）
            let t_late = mgr.new_token();
            mgr.prepare(t_late, r).expect("真实 prepare");
            let expired = super::super::commit_if_current(
                shared,
                t_late,
                TokenState::Prepared,
                TokenState::Shown,
                Instant::now() - Duration::from_millis(1),
            );
            assert!(
                matches!(expired, Err(_)),
                "过期成功必须被拒（得到 {expired:?}）"
            );

            // 4) 取消复活：拥有线程卡在 show 门闩内（真实提交点之前），dispose 原子
            //    取消后，持陈旧 Prepared 观察的迟到提交 → Err（取消必须在同一仲裁中胜出）
            let t_race = mgr.new_token();
            mgr.prepare(t_race, r).expect("真实 prepare");
            let _shown = bg_show(Arc::clone(&mgr), t_race);
            // 确定性入场（替代固定 sleep）：拥有线程确已进入 show 门闩
            assert!(
                soon(Duration::from_secs(2), || {
                    h.count_op_for("show_no_activate", t_race) == 1
                }),
                "前置：拥有线程未进入 show 门闩（内核测试场景不成立）"
            );
            let m_dis = Arc::clone(&mgr);
            let _ = bg_call(move || m_dis.dispose(t_race))
                .recv_timeout(Duration::from_secs(2))
                .expect("dispose 有界返回（拥有线程停滞 → 未决）");
            let resurrection = super::super::commit_if_current(
                shared,
                t_race,
                TokenState::Prepared,
                TokenState::Shown,
                Instant::now() + Duration::from_secs(1),
            );
            assert!(
                matches!(resurrection, Err(_)),
                "已取消 token 的迟到提交必须被拒（得到 {resurrection:?}）——复活即缺陷"
            );

            show_gate.open();
            drop(g);
        }
    }

    // ─────────────────────────────────────────────────────────────────────────
    // 007 TDD-B2 重开 Red（用户批准重开；docs/reviews/007-b2-restart-transition-plan-
    // 2026-11-11.md §4 六类补充证据；旧 16 项函数体逐字保留）。六个
    // `unit_region_border_restart_*` 全部走**公共 API + 真实 prepare/show** 建立现场；
    // 确定性 = 可观察操作入口（操作日志）/channel/门闩，等待一律在 fake/state 锁外；
    // 无 raw Command、无 token map 写入、无 sender 锁、无生产钩子；只读既有登记诊断
    // 与已批准的私有 `wait_reply` 过期语义直测。当前生产前缀缺未过期 `Preparing`
    // 放行臂（0/16 遮蔽）→ 仓库内运行预期**入口前置失败**（如实记录，不冒充六类
    // 行为证据）；真实行为经批准的**临时诊断副本**（仅补该一臂）暴露。
    // ─────────────────────────────────────────────────────────────────────────
    mod restart {
        use super::*;

        fn expect_true(violations: &mut Vec<String>, label: &str, cond: bool, detail: String) {
            if !cond {
                violations.push(format!("{label}: {detail}"));
            }
        }

        fn soon_r(budget: Duration, mut probe: impl FnMut() -> bool) -> bool {
            let start = Instant::now();
            loop {
                if probe() {
                    return true;
                }
                if start.elapsed() >= budget {
                    return false;
                }
                thread::sleep(Duration::from_millis(10));
            }
        }

        /// 任意路径（含断言失败/提前返回）先开全部门闩再短预算 shutdown——不悬挂。
        struct RestartGuard {
            gates: Vec<Gate>,
            mgr: Option<Arc<RegionBorderManager>>,
        }

        impl Drop for RestartGuard {
            fn drop(&mut self) {
                for g in &self.gates {
                    g.open();
                }
                if let Some(m) = self.mgr.take() {
                    let _ = m.shutdown();
                }
            }
        }

        fn rguard(gates: Vec<Gate>, mgr: Arc<RegionBorderManager>) -> RestartGuard {
            RestartGuard {
                gates,
                mgr: Some(mgr),
            }
        }

        fn bg_call_r<T: Send + 'static>(
            f: impl FnOnce() -> T + Send + 'static,
        ) -> mpsc::Receiver<T> {
            let (tx, rx) = mpsc::channel();
            thread::spawn(move || {
                let _ = tx.send(f());
            });
            rx
        }

        /// 真实 prepare 前置（重开全部场景入口）：失败=入口遮蔽（0/16 已知状态），
        /// 如实记录并跳过场景——不冒充行为证据。
        fn require_prepare(
            v: &mut Vec<String>,
            label: &str,
            mgr: &RegionBorderManager,
            t: BorderToken,
            r: PhysicalRect,
        ) -> bool {
            match mgr.prepare(t, r) {
                Ok(()) => true,
                Err(e) => {
                    v.push(format!(
                        "{label}: 前置 prepare 被拒（{e:?}）——入口遮蔽（已知 0/16 状态），\
                         非六类行为证据；真实行为见诊断副本日志"
                    ));
                    false
                }
            }
        }

        fn finish_restart(v: Vec<String>, label: &str) {
            assert!(
                v.is_empty(),
                "重开 Red [{label}] {} 项违规（Green 后须为空；不得放宽）：\n  - {}",
                v.len(),
                v.join("\n  - ")
            );
        }

        /// 只读登记诊断（已批准）：原始原因 / 最近清理失败。
        fn diagnostics_of(mgr: &RegionBorderManager, t: BorderToken) -> (Option<String>, Option<String>) {
            let st = mgr.shared.lock();
            st.tokens
                .get(&t.0)
                .map(|e| (e.original_cause.clone(), e.cleanup_failure.clone()))
                .unwrap_or((None, None))
        }

        // ───────── 1（REQ-6/7、D-001）：失效必须先于原生销毁 ─────────

        /// 稳定创建/显示后注入健康失效，门闩卡住 destroy：确认已进入该调用后
        /// 权威状态必须已是 `PendingCleanup`（不得仍 Shown）；未决现场阻止新
        /// prepare；放行后收敛（Destroyed + 窗口清零 + 新路恢复）。
        #[test]
        fn unit_region_border_restart_invalidate_before_destroy() {
            let label = "失效先于销毁（D-001）";
            let mut v = Vec::new();
            let h = FakeHandle::new();
            let destroy_gate = Gate::closed();
            h.lock().destroy_gate = Some(destroy_gate.clone());
            let mgr = Arc::new(spawn_with(&h, cfg(1000, 400, 20, 8)));
            let g = rguard(vec![destroy_gate.clone()], Arc::clone(&mgr));
            let r = rect(0, 0, 320, 240);
            let t = mgr.new_token();
            if !require_prepare(&mut v, label, &mgr, t, r) {
                return finish_restart(v, label);
            }
            if let Err(e) = mgr.show(t) {
                v.push(format!("{label}: 前置 show 失败（{e:?}）"));
                return finish_restart(v, label);
            }
            // 注入健康失效：下一次维护触发统一清理路径（destroy 被门闩卡住）。
            h.lock().health_result = Some(Ok(BorderHealth {
                affinity: 0x0000_0001,
                ..healthy_for(r)
            }));
            // 确定性入口：操作日志证明拥有线程已进入销毁调用（门闩等待在锁外）。
            let entered = soon_r(Duration::from_secs(2), || h.count_op_for("destroy", t) == 1);
            expect_true(
                &mut v,
                label,
                entered,
                "未观察到销毁入口（前置失败，不构成行为证据）".into(),
            );
            if entered {
                expect_true(
                    &mut v,
                    label,
                    mgr.status(t) == BorderStatus::PendingCleanup,
                    format!(
                        "销毁进行中权威状态不得仍为 Shown（D-001：失效必须先于原生销毁；得到 {:?}）",
                        mgr.status(t)
                    ),
                );
                let t2 = mgr.new_token();
                let admit = mgr.prepare(t2, r);
                expect_true(
                    &mut v,
                    label,
                    matches!(admit, Err(BorderError::CleanupPending(_))),
                    format!("未决现场必须阻止新 prepare（得到 {admit:?}）"),
                );
                if admit.is_ok() {
                    let _ = mgr.dispose(t2);
                }
            }
            // 放行收敛：销毁成功 → Destroyed、窗口清零、新 prepare 恢复。
            destroy_gate.open();
            let converged = soon_r(Duration::from_secs(2), || {
                mgr.status(t) == BorderStatus::Destroyed && h.window_count() == 0
            });
            expect_true(
                &mut v,
                label,
                converged,
                format!(
                    "放行后须收敛（status={:?}，fake 窗口 {} 个）",
                    mgr.status(t),
                    h.window_count()
                ),
            );
            let retry = mgr.prepare(mgr.new_token(), r);
            expect_true(
                &mut v,
                label,
                retry.is_ok(),
                format!("收敛后新 prepare 应被接受（得到 {retry:?}）"),
            );
            drop(g);
            finish_restart(v, label);
        }

        // ───────── 2（REQ-6/7、D-004）：show Err 不得先提交 Shown ─────────

        /// show 返回 Err 且清理被门闩卡住：清理期间权威状态必须已是
        /// `PendingCleanup`（D-004：Err 分支须在任何成功提交前处理）。阻塞观察
        /// 证明稳定边界，**不单独证明"从未瞬态 Shown"**——Err→提交的严格顺序由
        /// 源码复核补足（已声明局限）。放行后（销毁失败）保留未决 + 原始诊断回执，
        /// 清错后收敛。
        #[test]
        fn unit_region_border_restart_show_error_not_shown() {
            let label = "show Err 不先提交（D-004）";
            let mut v = Vec::new();
            let h = FakeHandle::new();
            h.lock().show_result = Some(Err(NativeError("show fail".into())));
            h.lock().destroy_result = Some(Err(NativeError("destroy fail".into())));
            let destroy_gate = Gate::closed();
            h.lock().destroy_gate = Some(destroy_gate.clone());
            let mgr = Arc::new(spawn_with(&h, cfg(1000, 400, 20, 8)));
            let g = rguard(vec![destroy_gate.clone()], Arc::clone(&mgr));
            let r = rect(0, 0, 320, 240);
            let t = mgr.new_token();
            if !require_prepare(&mut v, label, &mgr, t, r) {
                return finish_restart(v, label);
            }
            let m_show = Arc::clone(&mgr);
            let shown = bg_call_r(move || m_show.show(t));
            // 确定性入口：show Err → 清理路径进入销毁调用（被门闩卡住）。
            let entered = soon_r(Duration::from_secs(2), || h.count_op_for("destroy", t) == 1);
            expect_true(
                &mut v,
                label,
                entered,
                "未观察到清理销毁入口（前置失败，不构成行为证据）".into(),
            );
            if entered {
                expect_true(
                    &mut v,
                    label,
                    mgr.status(t) == BorderStatus::PendingCleanup,
                    format!(
                        "show Err 后清理期间不得呈 Shown（D-004：Err 分支须先于成功提交；得到 {:?}）",
                        mgr.status(t)
                    ),
                );
            }
            destroy_gate.open();
            let reply = shown.recv_timeout(Duration::from_secs(1));
            expect_true(
                &mut v,
                label,
                matches!(&reply, Ok(Err(BorderError::Unavailable(msg))) if msg.contains("显示边框失败")),
                format!("回执须保留原始失败（得到 {reply:?}）"),
            );
            expect_true(
                &mut v,
                label,
                mgr.status(t) == BorderStatus::PendingCleanup,
                format!("销毁失败须保留未决（得到 {:?}）", mgr.status(t)),
            );
            let (_, cleanup_fail) = diagnostics_of(&mgr, t);
            expect_true(
                &mut v,
                label,
                cleanup_fail.is_some(),
                "销毁失败诊断必须独立保留（未决期）".into(),
            );
            h.lock().destroy_result = None;
            let converged = soon_r(Duration::from_secs(2), || {
                mgr.status(t) == BorderStatus::Destroyed && h.window_count() == 0
            });
            expect_true(
                &mut v,
                label,
                converged,
                format!("清错后须收敛（status={:?}，窗口 {}）", mgr.status(t), h.window_count()),
            );
            drop(g);
            finish_restart(v, label);
        }

        // ───────── 3（REQ-6/7、D-002）：带资源 owner 死亡 ─────────

        /// 真实 prepare/show 建立 A 后，另一次原生操作触发拥有线程 panic：
        /// A 权威状态不得仍 Shown；等待者（dispose）必须 Fault；死亡必须经现有
        /// 故障通道通知所属 token（清理未知仍须报告）。**不**断言 Destroyed/资源
        /// 清理完成（owner 已死，清理按契约未知）。fake 自身锁不毒化（panic 在
        /// 锁外）；registry 锁毒化恢复属源码审查边界，不由 fake 证明。
        #[test]
        fn unit_region_border_restart_owner_death_with_live_window() {
            let label = "带资源 owner 死亡（D-002）";
            let mut v = Vec::new();
            let h = FakeHandle::new();
            let mgr = Arc::new(spawn_with(&h, cfg(1000, 400, 20, 8)));
            let g = rguard(vec![], Arc::clone(&mgr));
            let faults = mgr.take_fault_receiver().expect("fault receiver");
            let r = rect(0, 0, 320, 240);
            let t = mgr.new_token();
            if !require_prepare(&mut v, label, &mgr, t, r) {
                return finish_restart(v, label);
            }
            if let Err(e) = mgr.show(t) {
                v.push(format!("{label}: 前置 show 失败（{e:?}）"));
                return finish_restart(v, label);
            }
            // 死亡触发：另一次原生操作 panic（拥有线程带着 A 的资源死亡）。
            // **保留**触发调用方回执通道；以 fake create 入口 + 只读 is_dead 观测，
            // 不用额外 prepare 轮询充当死亡证明（任何 Fault 都可能在死亡发布前
            // 经由队列/通道返回，不构成死亡观测）。
            h.lock().panic_on = Some("create");
            let trigger = mgr.new_token();
            let m_trig = Arc::clone(&mgr);
            let trig_rx = bg_call_r(move || m_trig.prepare(trigger, r));
            let ingress =
                soon_r(Duration::from_secs(2), || h.count_op_for("create", trigger) == 1);
            expect_true(
                &mut v,
                label,
                ingress,
                "未观察到触发 create 入口（前置失败，不构成行为证据）".into(),
            );
            let dead = soon_r(Duration::from_secs(2), || mgr.shared.is_dead());
            expect_true(
                &mut v,
                label,
                ingress && dead,
                "未观察到拥有线程死亡（只读 is_dead；前置失败）".into(),
            );
            if ingress && dead {
                // 触发调用方必须 Fault（等待者不伪成功）。
                let trig_reply = trig_rx.recv_timeout(Duration::from_secs(1));
                expect_true(
                    &mut v,
                    label,
                    matches!(&trig_reply, Ok(Err(BorderError::Fault(_)))),
                    format!("死亡后触发调用方必须 Fault（得到 {trig_reply:?}）"),
                );
                let st = mgr.status(t);
                expect_true(
                    &mut v,
                    label,
                    st != BorderStatus::Shown,
                    format!(
                        "死亡后权威状态不得仍 Shown（D-002：死亡须失效未决登记；得到 {st:?}）"
                    ),
                );
                expect_true(
                    &mut v,
                    label,
                    matches!(mgr.dispose(t), Err(BorderError::Fault(_))),
                    format!("死亡后等待者必须 Fault（得到 {:?}）", mgr.dispose(t)),
                );
                // 故障收集：单一绝对截止内持续收取，直到出现 A 的 token（其他
                // token 的故障可以先到——不约定首事件顺序）。
                let fault_deadline = Instant::now() + Duration::from_secs(2);
                let mut a_fault: Option<BorderFault> = None;
                let mut other_faults = 0usize;
                loop {
                    let now = Instant::now();
                    if now >= fault_deadline {
                        break;
                    }
                    match faults.recv_timeout(fault_deadline - now) {
                        Ok(f) => {
                            if f.token == t {
                                a_fault = Some(f);
                                break;
                            }
                            other_faults += 1;
                        }
                        Err(_) => break,
                    }
                }
                println!(
                    "[restart-death] A 故障={:?}；先行其他 token 故障 {other_faults} 条（无首事件顺序契约）",
                    a_fault.as_ref().map(|f| &f.aspect)
                );
                expect_true(
                    &mut v,
                    label,
                    a_fault.is_some(),
                    "死亡必须经现有故障通道通知所属 token（清理未知仍须报告）".into(),
                );
                // 契约边界：不 assert Destroyed / 资源清理完成（owner 已死，清理未知）；
                // registry 锁毒化恢复由源码审查覆盖，fake 锁不毒化（panic 在锁外）。
            }
            drop(g);
            finish_restart(v, label);
        }

        // ───────── 4（REQ-6、D-003）：能力查询期间的取消/截止 ─────────

        /// 能力查询进入可观察门闩后：(a) 并发取消；(b) 跨过入场截止。两子场景
        /// 都在放行后**先等 owner 权威收敛**（单 owner 下 `Destroyed` 后不可能再有
        /// 迟到 create），再读 create 计数——调用方回执可能先于 owner 恢复到达，
        /// 那时计数既非证据、也不得用守卫 shutdown 掩盖后续 create。"不再创建"
        /// 由 create×0 直接证明，不以"创建后的销毁"替代。
        #[test]
        fn unit_region_border_restart_capability_cancel_deadline() {
            let label = "能力查询取消/截止（D-003）";
            let mut v = Vec::new();
            let r = rect(0, 0, 320, 240);

            // ── 子场景 A：能力查询期间并发取消 ──
            {
                let h = FakeHandle::new();
                let dwm_gate = Gate::closed();
                h.lock().dwm_gate = Some(dwm_gate.clone());
                let mgr = Arc::new(spawn_with(&h, cfg(800, 300, 60_000, 4)));
                let g = rguard(vec![dwm_gate.clone()], Arc::clone(&mgr));
                let base_dwm = h.count_op("dwm");
                let t = mgr.new_token();
                let m_p = Arc::clone(&mgr);
                let prep = bg_call_r(move || m_p.prepare(t, r));
                let entered =
                    soon_r(Duration::from_secs(2), || h.count_op("dwm") == base_dwm + 1);
                expect_true(
                    &mut v,
                    label,
                    entered,
                    "A：未观察到能力查询入口（前置失败）".into(),
                );
                if entered {
                    let m_dis = Arc::clone(&mgr);
                    let _ = bg_call_r(move || m_dis.dispose(t))
                        .recv_timeout(Duration::from_secs(1))
                        .expect("dispose 有界返回（拥有线程停滞 → 未决）");
                    dwm_gate.open();
                    // owner 权威收敛（观测期间不 shutdown——守卫清理会掩盖后续 create）
                    let settled = soon_r(Duration::from_secs(2), || {
                        mgr.status(t) == BorderStatus::Destroyed
                    });
                    let reply = prep
                        .recv_timeout(Duration::from_secs(1))
                        .expect("prepare 回执有界返回");
                    if settled {
                        expect_true(
                            &mut v,
                            label,
                            reply.is_err(),
                            format!("A：已取消的 prepare 不得回执成功（得到 {reply:?}）"),
                        );
                        expect_true(
                            &mut v,
                            label,
                            h.count_op_for("create", t) == 0,
                            format!(
                                "A：能力查询期间已取消，owner 收敛后不得有 create（D-003；create×{}）",
                                h.count_op_for("create", t)
                            ),
                        );
                    } else {
                        v.push(format!(
                            "{label}: A：owner 未在预算内权威收敛（观测失败，不构成行为证据）"
                        ));
                    }
                }
                drop(g);
            }

            // ── 子场景 B：能力查询期间跨过入场截止（时间条件，非竞速） ──
            {
                let h = FakeHandle::new();
                let dwm_gate = Gate::closed();
                h.lock().dwm_gate = Some(dwm_gate.clone());
                let mgr = Arc::new(spawn_with(&h, cfg(300, 300, 60_000, 4)));
                let g = rguard(vec![dwm_gate.clone()], Arc::clone(&mgr));
                let base_dwm = h.count_op("dwm");
                let t = mgr.new_token();
                let m_p = Arc::clone(&mgr);
                let prep = bg_call_r(move || m_p.prepare(t, r));
                let entered =
                    soon_r(Duration::from_secs(2), || h.count_op("dwm") == base_dwm + 1);
                expect_true(
                    &mut v,
                    label,
                    entered,
                    "B：未观察到能力查询入口（前置失败）".into(),
                );
                if entered {
                    // 让入场截止（entry+300ms）确定过期：持有 450ms 后放行。
                    thread::sleep(Duration::from_millis(450));
                    dwm_gate.open();
                    // owner 权威收敛后再读计数（同 A；不得凭纯时限计数下结论）
                    let settled = soon_r(Duration::from_secs(2), || {
                        mgr.status(t) == BorderStatus::Destroyed
                    });
                    let reply = prep
                        .recv_timeout(Duration::from_secs(1))
                        .expect("prepare 回执有界返回");
                    if settled {
                        expect_true(
                            &mut v,
                            label,
                            reply.is_err(),
                            format!("B：过期受理不得回执成功（得到 {reply:?}）"),
                        );
                        expect_true(
                            &mut v,
                            label,
                            h.count_op_for("create", t) == 0,
                            format!(
                                "B：跨过截止后 owner 收敛后不得有 create（过期 Ok 不接受；create×{}）",
                                h.count_op_for("create", t)
                            ),
                        );
                    } else {
                        v.push(format!(
                            "{label}: B：owner 未在预算内权威收敛（观测失败，不构成行为证据）"
                        ));
                    }
                }
                drop(g);
            }
            finish_restart(v, label);
        }

        // ───────── 5（REQ-6/7、队列时间边界）：排队命令的准入复查 ─────────

        /// A 健康失效清理未决（销毁失败）时，**确实已入队、仍在期限内、无独立
        /// 取消**的 B 到 owner 后不得创建。B/C 角色**动态判定**：容量 1 + owner
        /// 被 wait 门闩持有（入口显式证明 wait_gate_enter）+ 队列初始空 ⇒ 两个
        /// 公共 prepare 候选中恰一者入队（B=另一者，仍在途），另一者收到满队
        /// 拒绝（C）。期限下界在公共调用**前**记录（confirm 5s ≫ <1s 证明窗）；
        /// B 回执必须在该下界前到达且**不是**自身 ConfirmTimeout。放行后 owner
        /// 同轮先收敛 C（无窗口→Destroyed）→ A 健康失效清理失败保持未决 → 再
        /// 处理 B；B 回执时刻必须已有 C=Destroyed、A=PendingCleanup。B 超时、
        /// 双候选早退或 C 未收敛 ⇒ **前置失败**，不构成全局准入证明（如实记录）。
        #[test]
        fn unit_region_border_restart_queued_admission_rechecked() {
            let label = "排队准入复查";
            let mut v = Vec::new();
            let h = FakeHandle::new();
            let wait_gate = Gate::closed();
            // confirm 5s：证明窗 <1s 内不可能自身超时；期限下界据此记录。
            let mgr = Arc::new(spawn_with(&h, cfg(5000, 400, 20, 1))); // 容量 1
            let g = rguard(vec![wait_gate.clone()], Arc::clone(&mgr));
            let r = rect(0, 0, 320, 240);
            let a = mgr.new_token();
            if !require_prepare(&mut v, label, &mgr, a, r) {
                return finish_restart(v, label);
            }
            if let Err(e) = mgr.show(a) {
                v.push(format!("{label}: 前置 show 失败（{e:?}）"));
                return finish_restart(v, label);
            }
            // 门闩入口显式证明（wait_gate_enter 独立事件，非计数稳定猜测）。
            let base_enter = h.count_op("wait_gate_enter");
            h.lock().wait_gate = Some(wait_gate.clone());
            let held = soon_r(
                Duration::from_secs(2),
                || h.count_op("wait_gate_enter") == base_enter + 1,
            );
            expect_true(
                &mut v,
                label,
                held,
                "未观察到 owner 进入 wait 门闩（前置失败）".into(),
            );
            if held {
                // 持有后注入：A 健康失效 + 销毁失败（放行后维护轮内进入未决并保持）。
                h.lock().health_result = Some(Ok(BorderHealth {
                    affinity: 0x0000_0001,
                    ..healthy_for(r)
                }));
                h.lock().destroy_result = Some(Err(NativeError("destroy fail".into())));
                // 两个公共 prepare 候选（角色不预钉）；期限下界在公共调用前记录。
                let tok1 = mgr.new_token();
                let tok2 = mgr.new_token();
                let deadline_lb = Instant::now() + Duration::from_secs(5);
                let m1 = Arc::clone(&mgr);
                let rx1 = bg_call_r(move || m1.prepare(tok1, r));
                let m2 = Arc::clone(&mgr);
                let rx2 = bg_call_r(move || m2.prepare(tok2, r));
                // 动态角色判定（<1s 绝对有界窗）：恰一者早退（满队拒绝=C），
                // 另一者仍在途（B=确已入队：容量 1+owner 被持+队列初始空）。
                let proof_end = Instant::now() + Duration::from_millis(900);
                let mut rx1o = Some(rx1);
                let mut rx2o = Some(rx2);
                let mut c_tok = BorderToken(0);
                let mut c_err = String::new();
                let mut b_tok = BorderToken(0);
                let mut b_rx: Option<mpsc::Receiver<Result<(), BorderError>>> = None;
                let mut premise_note = String::new();
                loop {
                    let got1 = rx1o.as_mut().and_then(|rx| rx.try_recv().ok());
                    let got2 = rx2o.as_mut().and_then(|rx| rx.try_recv().ok());
                    match (got1, got2) {
                        (Some(res), None) => {
                            c_tok = tok1;
                            c_err = format!("{res:?}");
                            b_tok = tok2;
                            b_rx = rx2o.take();
                        }
                        (None, Some(res)) => {
                            c_tok = tok2;
                            c_err = format!("{res:?}");
                            b_tok = tok1;
                            b_rx = rx1o.take();
                        }
                        (Some(r1), Some(r2)) => {
                            premise_note =
                                format!("双候选都在证明窗内返回（{r1:?}/{r2:?}）——无真正入队者");
                        }
                        (None, None) => {}
                    }
                    if !premise_note.is_empty() || b_rx.is_some() || Instant::now() >= proof_end {
                        break;
                    }
                    thread::sleep(Duration::from_millis(10));
                }
                if b_rx.is_none() && premise_note.is_empty() {
                    premise_note = "证明窗内未见满队拒绝（候选都未早退）".into();
                }
                expect_true(
                    &mut v,
                    label,
                    premise_note.is_empty() && b_rx.is_some(),
                    format!("前置失败：{premise_note}——不构成全局准入证明"),
                );
                if let Some(b_rx) = b_rx {
                    // B 仍在途（owner 被持 ⇒ 不可能有回执）
                    let b_pending_now = b_rx.try_recv().is_err();
                    println!(
                        "[restart-queue] 动态角色：C=tok{:?} 早退 Err({c_err})；B=tok{:?} 在途={b_pending_now}；期限下界剩余 {:?}",
                        if c_tok == tok1 { 1 } else { 2 },
                        if b_tok == tok1 { 1 } else { 2 },
                        deadline_lb.saturating_duration_since(Instant::now())
                    );
                    expect_true(
                        &mut v,
                        label,
                        b_pending_now,
                        "前置失败：被判定为 B 的候选不应已有回执".into(),
                    );
                    // 放行：同轮先收敛 C → A 健康失效进入未决 → 再处理 B。
                    wait_gate.open();
                    // B 回执必须早于期限下界（recv 预算=剩余下界）；超时=前置失败。
                    let now = Instant::now();
                    let b_reply = if deadline_lb > now {
                        b_rx.recv_timeout(deadline_lb - now)
                    } else {
                        Err(mpsc::RecvTimeoutError::Timeout)
                    };
                    if matches!(b_reply, Err(mpsc::RecvTimeoutError::Timeout)) {
                        v.push(format!(
                            "{label}: 前置失败：B 回执未在期限下界前到达（B 超时）——不构成全局准入证明"
                        ));
                    } else {
                        // recv 预算=剩余期限下界 ⇒ B 回执到达必早于下界（结构性保证）
                        // B 回执时刻的权威快照：C 必须 Destroyed、A 必须 Pending
                        let c_state = mgr.status(c_tok);
                        let a_state = mgr.status(a);
                        println!(
                            "[restart-queue] B 回执={b_reply:?}；时刻快照 C={c_state:?} A={a_state:?}"
                        );
                        expect_true(
                            &mut v,
                            label,
                            !matches!(&b_reply, Ok(Ok(()))),
                            format!("B 必须被拒（得到 {b_reply:?}）"),
                        );
                        expect_true(
                            &mut v,
                            label,
                            !matches!(&b_reply, Ok(Err(BorderError::ConfirmTimeout(_)))),
                            "B 不得以自身确认超时结案（非独立取消语义）".into(),
                        );
                        expect_true(
                            &mut v,
                            label,
                            h.count_op_for("create", b_tok) == 0,
                            format!(
                                "A 未决时已入队的 B 不得创建（owner 端准入复查缺失；create×{}）",
                                h.count_op_for("create", b_tok)
                            ),
                        );
                        expect_true(
                            &mut v,
                            label,
                            c_state == BorderStatus::Destroyed,
                            format!(
                                "满队落选者 C 必须在 B 处理前已 owner 收敛（得到 {c_state:?}）"
                            ),
                        );
                        expect_true(
                            &mut v,
                            label,
                            a_state == BorderStatus::PendingCleanup,
                            format!(
                                "A 清理失败必须在 B 处理前已处于未决（得到 {a_state:?}）"
                            ),
                        );
                        // 顺序证据：destroy(A) 先于 create(B)（若 B 被错误创建）。
                        let ops = h.ops();
                        let idx = |op: &str, tok: BorderToken| {
                            ops.iter().position(|o| o.op == op && o.token == Some(tok))
                        };
                        if let (Some(d_a), Some(c_b)) = (idx("destroy", a), idx("create", b_tok)) {
                            expect_true(
                                &mut v,
                                label,
                                d_a < c_b,
                                format!("A 清理须先于 B 创建（destroy#{d_a} ≥ create#{c_b}）"),
                            );
                        }
                    }
                }
                // 收敛清理（观测完成后才允许守卫 shutdown）：释放销毁脚本 → A 收敛。
                h.lock().destroy_result = None;
                let _ = soon_r(Duration::from_secs(2), || {
                    mgr.status(a) == BorderStatus::Destroyed && h.window_count() == 0
                });
            }
            drop(g);
            finish_restart(v, label);
        }

        // ───────── 6（REQ-6/7、截止与诊断）：过期回执 + 诊断保留 ─────────

        /// (a) 已过期且队列已排 Ok 的回执不得成功（已批准：直接测生产私有
        /// `wait_reply`；token 由**真实** prepare 建立，测试只造回执 channel）；
        /// 成功必须 Err 并失效该 token。(b) 原始错误 + 销毁错误注入后释放清理：
        /// 收敛后原始原因与已发生的清理失败诊断都**不得被抹去**（不变量 7）。
        #[test]
        fn unit_region_border_restart_ack_and_diagnostics() {
            let label = "过期回执与诊断保留";
            let mut v = Vec::new();
            let r = rect(0, 0, 320, 240);

            // ── 子场景 A：过期 + 已排队 Ok 的回执语义（真实 token + 直测 wait_reply） ──
            {
                let h = FakeHandle::new();
                let mgr = Arc::new(spawn_with(&h, cfg(1000, 400, 60_000, 8)));
                let g = rguard(vec![], Arc::clone(&mgr));
                let t = mgr.new_token();
                if !require_prepare(&mut v, label, &mgr, t, r) {
                    drop(g);
                    return finish_restart(v, label);
                }
                let (tx, rx) = mpsc::channel();
                tx.send(Ok(())).expect("排队 Ok 回执");
                let res = mgr.wait_reply(&rx, t, Instant::now() - Duration::from_millis(1));
                expect_true(
                    &mut v,
                    label,
                    res.is_err(),
                    format!("已过期 + 已排队 Ok 的回执不得成功（得到 {res:?}）"),
                );
                // 语义修正（watchdog v2）：过期失败的最终形态可能是未决**或**已被
                // owner 收敛销毁——单次快照接受 PendingCleanup/Destroyed，只排除
                // Prepared/Shown（非法的是"仍可作为成功状态"）。这是移除非法的
                // 顺序契约，不是放宽意图。
                let st = mgr.status(t);
                expect_true(
                    &mut v,
                    label,
                    matches!(
                        st,
                        BorderStatus::PendingCleanup | BorderStatus::Destroyed
                    ),
                    format!("过期成功必须失效已受理 token（单次快照得到 {st:?}）"),
                );
                drop(g);
            }

            // ── 子场景 B：诊断保留（原始原因 + 清理失败；收敛后不抹去） ──
            {
                let h = FakeHandle::new();
                h.lock().set_exclusion_result = Some(Err(NativeError("set fail".into())));
                h.lock().destroy_result = Some(Err(NativeError("destroy fail".into())));
                let mgr = Arc::new(spawn_with(&h, cfg(1000, 400, 20, 8)));
                let g = rguard(vec![], Arc::clone(&mgr));
                let t = mgr.new_token();
                match mgr.prepare(t, r) {
                    Ok(()) => {
                        v.push(format!("{label}: B：配置失败脚本下 prepare 不应成功（夹具异常）"));
                    }
                    Err(e) => {
                        expect_true(
                            &mut v,
                            label,
                            matches!(&e, BorderError::Unavailable(msg) if msg.contains("设置捕获排除失败")),
                            format!("B：原始失败须为配置失败（得到 {e:?}）"),
                        );
                    }
                }
                let (orig_pending, clean_pending) = diagnostics_of(&mgr, t);
                expect_true(
                    &mut v,
                    label,
                    matches!(&orig_pending, Some(c) if c.contains("设置捕获排除失败")),
                    format!("B：未决期原始原因必须在（得到 {orig_pending:?}）"),
                );
                expect_true(
                    &mut v,
                    label,
                    clean_pending.is_some(),
                    "B：未决期清理失败诊断必须在".into(),
                );
                h.lock().destroy_result = None;
                let converged = soon_r(Duration::from_secs(2), || {
                    mgr.status(t) == BorderStatus::Destroyed && h.window_count() == 0
                });
                expect_true(
                    &mut v,
                    label,
                    converged,
                    format!(
                        "B：清错后须收敛（status={:?}，窗口 {}）",
                        mgr.status(t),
                        h.window_count()
                    ),
                );
                let (orig_kept, clean_kept) = diagnostics_of(&mgr, t);
                expect_true(
                    &mut v,
                    label,
                    matches!(&orig_kept, Some(c) if c.contains("设置捕获排除失败")),
                    format!("B：收敛后原始原因必须保留（得到 {orig_kept:?}）"),
                );
                expect_true(
                    &mut v,
                    label,
                    clean_kept.is_some(),
                    "B：已发生的清理失败诊断在收敛后不得抹去（不变量 7：清理成功不抹历史诊断）".into(),
                );
                drop(g);
            }
            finish_restart(v, label);
        }
    }
}
