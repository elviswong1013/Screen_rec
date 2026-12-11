//! 007 TDD-B3 Native Red（SD-007-B3-3 / VREQ-1..9 / SD3-AC-01..18）。
//!
//! 本文件只包含 test-only owning fixture；不新增生产接口/依赖/线程模型。
//! 语义来源：`specs/007-region-recording-controls.md` v4 §5.2.1–5.2.5、
//! `docs/reviews/007-b3-prd-sdd-tdd-recovery-proposal-2026-11-12.md` §1/§2/§5/§6
//! 与实施计划 §12。当前生产前缀仍缺批准 bridge/DTO/Admission：
//! (`NativeSnapshot`、`NativeTokenSnapshot`、`invalidate`、`snapshot`、
//! `preflight`、`commit_if_shown`)。因此预期 Red 是编译期缺少已批准接口，
//! 而不是夹具/依赖/类型歧义；不引用 `WindowsBorderNative`/win32/windows，
//! 不创建真实窗口。

use std::cell::Cell;
use std::collections::{HashMap, VecDeque};
use std::panic::{catch_unwind, panic_any, AssertUnwindSafe};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use super::{
    BorderConfig, BorderError, BorderHealth, BorderNative, BorderStatus, BorderToken,
    BorderWindowSpec, DisposeOutcome, NativeError, NativeSnapshot, NativeTokenSnapshot, NativeWake,
    NativeWindow, PhysicalRect, RegionBorderManager, SystemEvent,
};

const WDA_EXCLUDEFROMCAPTURE: u32 = 0x0000_0011;
const DEFAULT_BUILD: u32 = 19_041;

fn unpoison<T>(result: std::sync::LockResult<T>) -> T {
    match result {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

fn rect(x: i32, y: i32, width: i32, height: i32) -> PhysicalRect {
    PhysicalRect {
        x,
        y,
        width,
        height,
    }
}

fn cfg_b3(
    confirm_ms: u64,
    disposal_ms: u64,
    health_ms: u64,
    queue_capacity: usize,
) -> BorderConfig {
    BorderConfig {
        confirm_timeout: Duration::from_millis(confirm_ms),
        disposal_timeout: Duration::from_millis(disposal_ms),
        health_interval: Duration::from_millis(health_ms),
        queue_capacity,
    }
}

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

fn commit_empty<T>(
    manager: &RegionBorderManager,
    commit: impl FnOnce() -> T,
) -> Result<T, BorderError> {
    let tokens: &[BorderToken] = &[];
    manager.commit_if_shown(tokens, commit)
}

fn token_snapshot<'a>(snap: &'a NativeSnapshot, token: BorderToken) -> &'a NativeTokenSnapshot {
    snap.tokens
        .iter()
        .find(|entry| entry.token == token)
        .expect("snapshot 必须包含已登记 token")
}

fn assert_source_token(token: BorderToken, source_token: &str) {
    let expected = format!("border-{:016x}", token.0);
    assert_eq!(source_token, expected);
    assert_eq!(source_token.len(), "border-".len() + 16);
    assert!(source_token
        .chars()
        .skip("border-".len())
        .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c)));
    assert!(!source_token.contains("BorderToken") && !source_token.contains("0x"));
    assert!(!source_token.to_ascii_lowercase().contains("hwnd"));
}

// ─────────────────── 门闩与 fake 适配器 ───────────────────

#[derive(Clone, Default)]
struct Gate(Arc<(Mutex<bool>, Condvar)>);

impl Gate {
    fn closed() -> Self {
        Self::default()
    }

    fn open(&self) {
        let mut open = unpoison(self.0 .0.lock());
        *open = true;
        self.0 .1.notify_all();
    }

    fn wait(&self) {
        let mut open = unpoison(self.0 .0.lock());
        while !*open {
            open = unpoison(self.0 .1.wait(open));
        }
    }
}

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
    spec: Option<BorderWindowSpec>,
}

#[derive(Default)]
struct B3FakeState {
    ops: Vec<OpRecord>,
    windows: HashMap<u64, WindowEntry>,
    next_window: u64,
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
    dwm_gate: Option<Gate>,
    show_gate: Option<Gate>,
    destroy_gate: Option<Gate>,
    health_gate: Option<Gate>,
    wait_gate: Option<Gate>,
}

impl B3FakeState {
    fn record(&mut self, op: &'static str, token: Option<BorderToken>) {
        self.ops.push(OpRecord {
            op,
            token,
            spec: None,
        });
    }
}

#[derive(Clone)]
struct B3FakeHandle {
    state: Arc<Mutex<B3FakeState>>,
    wake: Arc<(Mutex<VecDeque<NativeWake>>, Condvar)>,
}

impl B3FakeHandle {
    fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(B3FakeState::default())),
            wake: Arc::new((Mutex::new(VecDeque::new()), Condvar::new())),
        }
    }

    fn lock(&self) -> MutexGuard<'_, B3FakeState> {
        unpoison(self.state.lock())
    }

    fn ops(&self) -> Vec<OpRecord> {
        self.lock().ops.clone()
    }

    fn count_op(&self, op: &str) -> usize {
        self.ops().iter().filter(|record| record.op == op).count()
    }

    fn count_op_for(&self, op: &str, token: BorderToken) -> usize {
        self.ops()
            .iter()
            .filter(|record| record.op == op && record.token == Some(token))
            .count()
    }

    fn visible_windows(&self) -> usize {
        self.lock()
            .windows
            .values()
            .filter(|window| window.visible)
            .count()
    }

    fn window_count(&self) -> usize {
        self.lock().windows.len()
    }

    fn is_visible(&self, token: BorderToken) -> bool {
        self.lock()
            .windows
            .values()
            .any(|window| window.token == token && window.visible)
    }

    fn push_wake(&self, wake: NativeWake) {
        let (queue, condvar) = &*self.wake;
        let mut queue = unpoison(queue.lock());
        queue.push_back(wake);
        condvar.notify_all();
    }
}

struct B3FakeNative {
    h: B3FakeHandle,
}

impl BorderNative for B3FakeNative {
    fn query_build(&mut self) -> Result<u32, NativeError> {
        let mut state = self.h.lock();
        state.record("build", None);
        if state.panic_on == Some("build") {
            panic!("scripted B3 native thread failure: query_build");
        }
        state.build_result.clone().unwrap_or(Ok(DEFAULT_BUILD))
    }

    fn is_composition_enabled(&mut self) -> Result<bool, NativeError> {
        let (gate, script, panic) = {
            let mut state = self.h.lock();
            state.record("dwm", None);
            (
                state.dwm_gate.clone(),
                state.dwm_result.clone(),
                state.panic_on == Some("dwm"),
            )
        };
        if panic {
            panic!("scripted B3 native thread failure: is_composition_enabled");
        }
        if let Some(gate) = gate {
            gate.wait();
        }
        script.unwrap_or(Ok(true))
    }

    fn create_hidden_border(
        &mut self,
        spec: &BorderWindowSpec,
    ) -> Result<NativeWindow, NativeError> {
        let (gate, script, panic) = {
            let mut state = self.h.lock();
            state.record("create", Some(spec.token));
            if let Some(record) = state.ops.last_mut() {
                record.spec = Some(spec.clone());
            }
            (
                state.create_gate.clone(),
                state.create_result.clone(),
                state.panic_on == Some("create"),
            )
        };
        if panic {
            panic!("scripted B3 native thread failure: create_hidden_border");
        }
        if let Some(gate) = gate {
            gate.wait();
        }
        script.unwrap_or(Ok(())).map(|()| {
            let mut state = self.h.lock();
            state.next_window += 1;
            let id = state.next_window;
            state.windows.insert(
                id,
                WindowEntry {
                    token: spec.token,
                    rect: spec.rect,
                    visible: false,
                },
            );
            NativeWindow(id)
        })
    }

    fn set_exclusion(&mut self, window: NativeWindow) -> Result<(), NativeError> {
        let mut state = self.h.lock();
        let token = state.windows.get(&window.0).map(|entry| entry.token);
        state.record("set_exclusion", token);
        if state.panic_on == Some("set_exclusion") {
            panic!("scripted B3 native thread failure: set_exclusion");
        }
        state.set_exclusion_result.clone().unwrap_or(Ok(()))
    }

    fn get_exclusion(&mut self, window: NativeWindow) -> Result<u32, NativeError> {
        let mut state = self.h.lock();
        let token = state.windows.get(&window.0).map(|entry| entry.token);
        state.record("get_exclusion", token);
        if state.panic_on == Some("get_exclusion") {
            panic!("scripted B3 native thread failure: get_exclusion");
        }
        state
            .get_exclusion_result
            .clone()
            .unwrap_or(Ok(WDA_EXCLUDEFROMCAPTURE))
    }

    fn show_no_activate(&mut self, window: NativeWindow) -> Result<(), NativeError> {
        let (gate, script, panic) = {
            let mut state = self.h.lock();
            let token = state.windows.get(&window.0).map(|entry| entry.token);
            state.record("show_no_activate", token);
            (
                state.show_gate.clone(),
                state.show_result.clone(),
                state.panic_on == Some("show"),
            )
        };
        if panic {
            panic!("scripted B3 native thread failure: show_no_activate");
        }
        if let Some(gate) = gate {
            gate.wait();
        }
        script.unwrap_or(Ok(())).map(|()| {
            let mut state = self.h.lock();
            if let Some(entry) = state.windows.get_mut(&window.0) {
                entry.visible = true;
            }
        })
    }

    fn destroy(&mut self, window: NativeWindow) -> Result<(), NativeError> {
        let (gate, script, panic) = {
            let mut state = self.h.lock();
            let token = state.windows.get(&window.0).map(|entry| entry.token);
            state.record("destroy", token);
            (
                state.destroy_gate.clone(),
                state.destroy_result.clone(),
                state.panic_on == Some("destroy"),
            )
        };
        if panic {
            panic!("scripted B3 native thread failure: destroy");
        }
        if let Some(gate) = gate {
            gate.wait();
        }
        script.unwrap_or(Ok(())).map(|()| {
            let mut state = self.h.lock();
            state.windows.remove(&window.0);
        })
    }

    fn health_snapshot(&mut self, window: NativeWindow) -> Result<BorderHealth, NativeError> {
        let (gate, script, panic) = {
            let mut state = self.h.lock();
            let token = state.windows.get(&window.0).map(|entry| entry.token);
            state.record("health", token);
            (
                state.health_gate.clone(),
                state.health_result.clone(),
                state.panic_on == Some("health"),
            )
        };
        if panic {
            panic!("scripted B3 native thread failure: health_snapshot");
        }
        if let Some(gate) = gate {
            gate.wait();
        }
        if let Some(script) = script {
            return script;
        }
        let state = self.h.lock();
        let entry = state.windows.get(&window.0);
        Ok(BorderHealth {
            window_alive: entry.is_some(),
            styles_match: true,
            rect: entry.map(|window| window.rect).unwrap_or_default(),
            dwm_enabled: true,
            affinity: WDA_EXCLUDEFROMCAPTURE,
        })
    }

    fn wait_wakeup(&mut self, max_wait: Duration) -> NativeWake {
        let (gate, panic) = {
            let mut state = self.h.lock();
            state.record("wait", None);
            let gate = state.wait_gate.clone();
            if gate.is_some() {
                state.record("wait_gate_enter", None);
            }
            (gate, state.panic_on == Some("wait"))
        };
        if panic {
            panic!("scripted B3 native thread failure: wait_wakeup");
        }
        if let Some(gate) = gate {
            gate.wait();
        }
        let (queue, condvar) = &*self.h.wake;
        let mut queue = unpoison(queue.lock());
        if queue.is_empty() {
            let (next, _) = unpoison(condvar.wait_timeout(queue, max_wait));
            queue = next;
        }
        queue.pop_front().unwrap_or(NativeWake::Timer)
    }
}

fn spawn_b3_result(
    fake: &B3FakeHandle,
    config: BorderConfig,
) -> Result<RegionBorderManager, BorderError> {
    RegionBorderManager::spawn(
        B3FakeNative {
            h: fake.clone(),
        },
        config,
    )
}

// ─────────────────── owning calls / report / fixture ───────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CallState {
    Pending,
    Completed,
    Taken,
    Missing,
}

enum CallOutcome {
    Unit(Result<(), BorderError>),
    Dispose(Result<DisposeOutcome, BorderError>),
    Preflight(Result<NativeSnapshot, BorderError>),
}

struct TimedOutcome {
    entered_at: Instant,
    returned_at: Instant,
    outcome: CallOutcome,
}

struct CallSlot {
    label: &'static str,
    state: CallState,
    rx: Option<Receiver<TimedOutcome>>,
    missing_reason: Option<&'static str>,
}

#[derive(Clone, Default)]
struct B3Calls {
    slots: Arc<Mutex<Vec<CallSlot>>>,
    send_failures: Arc<Mutex<Vec<&'static str>>>,
}

enum CallWait {
    Settled(&'static str, TimedOutcome),
    Timeout,
    AllDisconnected,
}

struct CallSettlement {
    settled: Vec<(&'static str, TimedOutcome)>,
    missing: Vec<(&'static str, &'static str)>,
    send_failures: Vec<&'static str>,
}

impl B3Calls {
    fn new() -> Self {
        Self::default()
    }

    fn push_receiver(&self, label: &'static str, rx: Receiver<TimedOutcome>) {
        unpoison(self.slots.lock()).push(CallSlot {
            label,
            state: CallState::Pending,
            rx: Some(rx),
            missing_reason: None,
        });
    }

    fn spawn_unit(
        &self,
        label: &'static str,
        call: impl FnOnce() -> Result<(), BorderError> + Send + 'static,
    ) {
        let (tx, rx) = mpsc::channel();
        self.push_receiver(label, rx);
        let calls = self.clone();
        thread::spawn(move || {
            let entered_at = Instant::now();
            let outcome = CallOutcome::Unit(call());
            let returned_at = Instant::now();
            if tx
                .send(TimedOutcome {
                    entered_at,
                    returned_at,
                    outcome,
                })
                .is_err()
            {
                calls.note_send_failure(label);
            }
        });
    }

    fn spawn_dispose(
        &self,
        label: &'static str,
        call: impl FnOnce() -> Result<DisposeOutcome, BorderError> + Send + 'static,
    ) {
        let (tx, rx) = mpsc::channel();
        self.push_receiver(label, rx);
        let calls = self.clone();
        thread::spawn(move || {
            let entered_at = Instant::now();
            let outcome = CallOutcome::Dispose(call());
            let returned_at = Instant::now();
            if tx
                .send(TimedOutcome {
                    entered_at,
                    returned_at,
                    outcome,
                })
                .is_err()
            {
                calls.note_send_failure(label);
            }
        });
    }

    fn spawn_preflight(
        &self,
        label: &'static str,
        call: impl FnOnce() -> Result<NativeSnapshot, BorderError> + Send + 'static,
    ) {
        let (tx, rx) = mpsc::channel();
        self.push_receiver(label, rx);
        let calls = self.clone();
        thread::spawn(move || {
            let entered_at = Instant::now();
            let outcome = CallOutcome::Preflight(call());
            let returned_at = Instant::now();
            if tx
                .send(TimedOutcome {
                    entered_at,
                    returned_at,
                    outcome,
                })
                .is_err()
            {
                calls.note_send_failure(label);
            }
        });
    }

    fn register_controlled_receiver(&self, label: &'static str, rx: Receiver<TimedOutcome>) {
        self.push_receiver(label, rx);
    }

    fn wait_one(&self, labels: &[&'static str], deadline: Instant) -> CallWait {
        loop {
            let mut settled: Option<(&'static str, TimedOutcome)> = None;
            let mut pending = false;
            {
                let mut slots = unpoison(self.slots.lock());
                for &label in labels {
                    let Some(slot) = slots.iter_mut().find(|slot| slot.label == label) else {
                        continue;
                    };
                    if slot.state != CallState::Pending {
                        continue;
                    }
                    let result = slot.rx.as_ref().map(|rx| rx.try_recv());
                    match result {
                        Some(Ok(timed)) => {
                            slot.state = CallState::Taken;
                            settled = Some((label, timed));
                            break;
                        }
                        Some(Err(TryRecvError::Empty)) => pending = true,
                        Some(Err(TryRecvError::Disconnected)) => {
                            slot.state = CallState::Missing;
                            slot.rx = None;
                            slot.missing_reason = Some("disconnected");
                        }
                        None => {
                            slot.state = CallState::Missing;
                            slot.missing_reason = Some("receiver missing");
                        }
                    }
                }
            }
            if let Some((label, timed)) = settled {
                return CallWait::Settled(label, timed);
            }
            if !pending {
                return CallWait::AllDisconnected;
            }
            if Instant::now() >= deadline {
                return CallWait::Timeout;
            }
            thread::sleep(Duration::from_millis(2));
        }
    }

    fn settle_remaining(&self, cleanup_deadline: Instant) -> CallSettlement {
        let mut settled = Vec::new();
        let mut missing = Vec::new();
        loop {
            let mut pending = false;
            {
                let mut slots = unpoison(self.slots.lock());
                for slot in slots.iter_mut() {
                    if slot.state == CallState::Missing {
                        if let Some(reason) = slot.missing_reason.take() {
                            missing.push((slot.label, reason));
                        }
                        continue;
                    }
                    if slot.state != CallState::Pending {
                        continue;
                    }
                    let result = slot.rx.as_ref().map(|rx| rx.try_recv());
                    match result {
                        Some(Ok(timed)) => {
                            slot.state = CallState::Completed;
                            settled.push((slot.label, timed));
                        }
                        Some(Err(TryRecvError::Empty)) => pending = true,
                        Some(Err(TryRecvError::Disconnected)) => {
                            slot.state = CallState::Missing;
                            slot.rx = None;
                            slot.missing_reason = None;
                            missing.push((slot.label, "disconnected"));
                        }
                        None => {
                            slot.state = CallState::Missing;
                            slot.missing_reason = None;
                            missing.push((slot.label, "receiver missing"));
                        }
                    }
                }
            }
            if !pending {
                break;
            }
            if Instant::now() >= cleanup_deadline {
                let mut slots = unpoison(self.slots.lock());
                for slot in slots.iter_mut() {
                    if slot.state == CallState::Pending {
                        slot.state = CallState::Missing;
                        slot.rx = None;
                        slot.missing_reason = None;
                        missing.push((slot.label, "cleanup deadline"));
                    }
                }
                break;
            }
            thread::sleep(Duration::from_millis(2));
        }
        CallSettlement {
            settled,
            missing,
            send_failures: unpoison(self.send_failures.lock()).clone(),
        }
    }

    fn state(&self, label: &'static str) -> Option<CallState> {
        unpoison(self.slots.lock())
            .iter()
            .find(|slot| slot.label == label)
            .map(|slot| slot.state)
    }

    fn missing_reason(&self, label: &'static str) -> Option<&'static str> {
        unpoison(self.slots.lock())
            .iter()
            .find(|slot| slot.label == label)
            .and_then(|slot| slot.missing_reason)
    }

    fn note_send_failure(&self, label: &'static str) {
        unpoison(self.send_failures.lock()).push(label);
    }
}

struct CleanupReport {
    scripts_restored: bool,
    gates_removed: usize,
    gates_opened: usize,
    owner_dead_before: bool,
    closing_before: bool,
    shutdown: Result<(), BorderError>,
    calls: CallSettlement,
    unknown: Vec<String>,
    ops_len_before: usize,
    ops_len_after: usize,
    window_count: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CleanupExpectation {
    Clean,
    OwnerDeathUnknown,
    ControlledMissing { label: &'static str, reason: &'static str },
}

#[derive(Debug)]
enum HarnessFailure {
    MissingFinish,
    MissingPlannedUnwind,
    InvalidReport(String),
}

struct DiagnosticRecord {
    text: String,
    write_result: std::io::Result<()>,
}

impl CleanupReport {
    fn summary(&self) -> String {
        format!(
            "scripts={} gates={}/{} shutdown_ok={} settled={} missing={} send_failures={} unknown={} ops={}->{} windows={}",
            self.scripts_restored,
            self.gates_removed,
            self.gates_opened,
            self.shutdown.is_ok(),
            self.calls.settled.len(),
            self.calls.missing.len(),
            self.calls.send_failures.len(),
            self.unknown.len(),
            self.ops_len_before,
            self.ops_len_after,
            self.window_count
        )
    }

    fn validate(&self, expected: CleanupExpectation) -> Result<(), String> {
        if !self.scripts_restored {
            return Err("fake scripts not restored".into());
        }
        if self.gates_removed != self.gates_opened {
            return Err("gates not all opened".into());
        }
        if self.ops_len_after < self.ops_len_before {
            return Err("operation history was cleared".into());
        }
        if self.window_count != 0 {
            return Err(format!("remaining fake windows: {}", self.window_count));
        }
        match expected {
            CleanupExpectation::Clean => {
                if let Err(err) = &self.shutdown {
                    return Err(format!("shutdown not clean: {err:?}"));
                }
                if !self.calls.missing.is_empty() {
                    return Err(format!("unexpected missing calls: {:?}", self.calls.missing));
                }
                if !self.calls.send_failures.is_empty() {
                    return Err(format!("unexpected send failures: {:?}", self.calls.send_failures));
                }
                if !self.unknown.is_empty() {
                    return Err(format!("unexpected unknown: {:?}", self.unknown));
                }
            }
            CleanupExpectation::OwnerDeathUnknown => {
                if !self.owner_dead_before || !self.closing_before {
                    return Err(format!(
                        "owner-death precheck not established: dead_before={} closing_before={}",
                        self.owner_dead_before, self.closing_before
                    ));
                }
                let error = match &self.shutdown {
                    Err(error @ BorderError::Fault(_)) => error,
                    _ => return Err("owner-death shutdown must be Fault".into()),
                };
                if !self.calls.missing.is_empty() || !self.calls.send_failures.is_empty() {
                    return Err("owner-death must not have missing/send-failure".into());
                }
                let expected_unknown = format!("shutdown: {error:?}");
                if self.unknown.len() != 1 || self.unknown[0] != expected_unknown {
                    return Err(format!(
                        "owner-death unknown mismatch: expected {:?}, got {:?}",
                        expected_unknown, self.unknown
                    ));
                }
            }
            CleanupExpectation::ControlledMissing { label, reason } => {
                if self.shutdown.is_err() {
                    return Err(format!("controlled missing shutdown not clean: {:?}", self.shutdown));
                }
                if !self.calls.send_failures.is_empty() {
                    return Err("controlled missing has send failure".into());
                }
                let expected_missing = (label, reason);
                if self.calls.missing.len() != 1 || self.calls.missing[0] != expected_missing {
                    return Err(format!(
                        "controlled missing mismatch: expected {:?}, got {:?}",
                        expected_missing, self.calls.missing
                    ));
                }
                let expected_unknown = format!("missing {label}: {reason}");
                if self.unknown.len() != 1 || self.unknown[0] != expected_unknown {
                    return Err(format!(
                        "controlled unknown mismatch: expected {:?}, got {:?}",
                        expected_unknown, self.unknown
                    ));
                }
            }
        }
        Ok(())
    }

    fn expect_clean(&self) {
        self.validate(CleanupExpectation::Clean)
            .expect("cleanup report must be clean");
    }

    fn expect_owner_death_unknown(&self) {
        self.validate(CleanupExpectation::OwnerDeathUnknown)
            .expect("owner-death cleanup report");
    }
}

#[derive(Clone, Default)]
struct FixtureObserver {
    report: Arc<Mutex<Option<Arc<CleanupReport>>>>,
    diagnostic: Arc<Mutex<Option<DiagnosticRecord>>>,
}

impl FixtureObserver {
    fn new() -> Self {
        Self::default()
    }

    fn publish(&self, report: Arc<CleanupReport>) {
        *unpoison(self.report.lock()) = Some(report);
    }

    fn get(&self) -> Option<Arc<CleanupReport>> {
        unpoison(self.report.lock()).clone()
    }

    fn take(&self) -> Option<Arc<CleanupReport>> {
        unpoison(self.report.lock()).take()
    }

    fn record_diagnostic(&self, text: String, write_result: std::io::Result<()>) {
        *unpoison(self.diagnostic.lock()) = Some(DiagnosticRecord {
            text,
            write_result,
        });
    }

    fn take_diagnostic(&self) -> Option<DiagnosticRecord> {
        unpoison(self.diagnostic.lock()).take()
    }
}

struct B3Guard {
    fake: Option<B3FakeHandle>,
    mgr: Option<Arc<RegionBorderManager>>,
    calls: B3Calls,
    observer: FixtureObserver,
    config: BorderConfig,
    armed: bool,
}

impl B3Guard {
    fn install(
        fake: B3FakeHandle,
        mgr: Arc<RegionBorderManager>,
        calls: B3Calls,
        observer: FixtureObserver,
        config: BorderConfig,
    ) -> Self {
        Self {
            fake: Some(fake),
            mgr: Some(mgr),
            calls,
            observer,
            config,
            armed: true,
        }
    }

    fn cleanup(&mut self) -> Arc<CleanupReport> {
        self.armed = false;
        let (owner_dead_before, closing_before) = match self.mgr.as_ref() {
            Some(mgr) => {
                let snapshot = mgr.snapshot();
                (snapshot.dead, snapshot.closing)
            }
            None => (false, false),
        };
        let cleanup_deadline =
            Instant::now() + self.config.disposal_timeout.max(self.config.confirm_timeout);
        let fake = self.fake.take();
        let has_fake = fake.is_some();
        let mut ops_len_before = 0usize;
        let mut gates = Vec::new();
        if let Some(fake) = &fake {
            let mut state = fake.lock();
            state.build_result = None;
            state.dwm_result = None;
            state.create_result = None;
            state.set_exclusion_result = None;
            state.get_exclusion_result = None;
            state.show_result = None;
            state.destroy_result = None;
            state.health_result = None;
            state.panic_on = None;
            ops_len_before = state.ops.len();
            for gate in [
                state.create_gate.take(),
                state.dwm_gate.take(),
                state.show_gate.take(),
                state.destroy_gate.take(),
                state.health_gate.take(),
                state.wait_gate.take(),
            ] {
                if let Some(gate) = gate {
                    gates.push(gate);
                }
            }
        }
        for gate in &gates {
            gate.open();
        }
        let shutdown = match self.mgr.take() {
            Some(mgr) => mgr.shutdown(),
            None => Err(BorderError::Fault("cleanup manager missing".into())),
        };
        let calls = self.calls.settle_remaining(cleanup_deadline);
        let ops_len_after = fake
            .as_ref()
            .map(|fake| fake.lock().ops.len())
            .unwrap_or(0);
        let window_count = fake
            .as_ref()
            .map(|fake| fake.lock().windows.len())
            .unwrap_or(0);
        let mut unknown = Vec::new();
        if let Err(err) = &shutdown {
            unknown.push(format!("shutdown: {err:?}"));
        }
        for (label, reason) in &calls.missing {
            unknown.push(format!("missing {label}: {reason}"));
        }
        for label in &calls.send_failures {
            unknown.push(format!("send failure: {label}"));
        }
        let report = Arc::new(CleanupReport {
            scripts_restored: has_fake,
            gates_removed: gates.len(),
            gates_opened: gates.len(),
            owner_dead_before,
            closing_before,
            shutdown,
            calls,
            unknown,
            ops_len_before,
            ops_len_after,
            window_count,
        });
        self.observer.publish(Arc::clone(&report));
        report
    }
}

impl Drop for B3Guard {
    fn drop(&mut self) {
        if self.armed {
            let _ = self.cleanup();
        }
    }
}

struct B3Fixture {
    fake: B3FakeHandle,
    mgr: Arc<RegionBorderManager>,
    calls: B3Calls,
    guard: Option<B3Guard>,
    report: Option<Arc<CleanupReport>>,
    expected_cleanup: Option<CleanupExpectation>,
    witness_established: bool,
    marker_authorized: bool,
}

impl B3Fixture {
    fn fake(&self) -> &B3FakeHandle {
        &self.fake
    }

    fn mgr(&self) -> &Arc<RegionBorderManager> {
        &self.mgr
    }

    fn calls(&self) -> &B3Calls {
        &self.calls
    }

    fn mark_witness_established(&mut self) {
        self.witness_established = true;
    }

    fn planned_unwind_after_witness(&mut self) -> ! {
        assert!(self.witness_established, "planned unwind requires witness");
        self.marker_authorized = true;
        panic_any(PlannedFixtureUnwind);
    }

    fn expect_cleanup(&mut self, expected: CleanupExpectation) {
        assert!(self.report.is_none(), "cleanup expectation after finish");
        assert!(
            self.expected_cleanup.is_none(),
            "duplicate cleanup expectation"
        );
        self.expected_cleanup = Some(expected);
    }

    fn cleanup_expectation(&self) -> CleanupExpectation {
        self.expected_cleanup.unwrap_or(CleanupExpectation::Clean)
    }

    fn finish(&mut self) -> Arc<CleanupReport> {
        if let Some(report) = &self.report {
            return Arc::clone(report);
        }
        let mut guard = self.guard.take().expect("fixture guard");
        let report = guard.cleanup();
        self.report = Some(Arc::clone(&report));
        report
    }
}

struct PlannedFixtureUnwind;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RunExpectation {
    Normal,
    ExpectPlannedUnwind,
}

struct FixtureOutcome {
    body_panicked: bool,
}

#[derive(Debug)]
struct FixtureStartError {
    source: BorderError,
}

fn emit_diagnostic(
    observer: &FixtureObserver,
    report: &CleanupReport,
    validation: &Result<(), String>,
) {
    let text = format!(
        "B3 fixture report: {}\nvalidation: {:?}",
        report.summary(),
        validation
    );
    let write_result = {
        use std::io::Write as _;
        let mut stderr = std::io::stderr();
        stderr
            .write_all(text.as_bytes())
            .and_then(|_| stderr.write_all(b"\n"))
    };
    observer.record_diagnostic(text, write_result);
}

fn with_fixture(
    observer: &FixtureObserver,
    config: BorderConfig,
    expectation: RunExpectation,
    body: impl FnOnce(&mut B3Fixture),
) -> Result<FixtureOutcome, FixtureStartError> {
    with_fixture_via_factory(
        observer,
        config,
        expectation,
        |fake| spawn_b3_result(fake, config),
        body,
    )
}

fn with_fixture_via_factory<F>(
    observer: &FixtureObserver,
    config: BorderConfig,
    expectation: RunExpectation,
    factory: F,
    body: impl FnOnce(&mut B3Fixture),
) -> Result<FixtureOutcome, FixtureStartError>
where
    F: FnOnce(&B3FakeHandle) -> Result<RegionBorderManager, BorderError>,
{
    let fake = B3FakeHandle::new();
    let mgr = match factory(&fake) {
        Ok(mgr) => Arc::new(mgr),
        Err(source) => return Err(FixtureStartError { source }),
    };
    let calls = B3Calls::new();
    let guard = B3Guard::install(
        fake.clone(),
        Arc::clone(&mgr),
        calls.clone(),
        observer.clone(),
        config,
    );
    let mut fixture = B3Fixture {
        fake,
        mgr,
        calls,
        guard: Some(guard),
        report: None,
        expected_cleanup: None,
        witness_established: false,
        marker_authorized: false,
    };
    let result = catch_unwind(AssertUnwindSafe(|| body(&mut fixture)));
    let explicit_finish = fixture.report.is_some();
    let report = if let Some(report) = fixture.report.clone() {
        report
    } else {
        fixture.finish()
    };
    let expected = fixture.cleanup_expectation();
    let owner_death_postcheck_result = if expected == CleanupExpectation::OwnerDeathUnknown {
        let snapshot = fixture.mgr.snapshot();
        owner_death_postcheck(snapshot.dead, snapshot.closing)
    } else {
        Ok(())
    };
    let validation = report.validate(expected).and(owner_death_postcheck_result);
    match result {
        Ok(()) => {
            if expectation == RunExpectation::ExpectPlannedUnwind {
                emit_diagnostic(observer, &report, &validation);
                panic_any(HarnessFailure::MissingPlannedUnwind);
            }
            if !explicit_finish {
                emit_diagnostic(observer, &report, &validation);
                panic_any(HarnessFailure::MissingFinish);
            }
            if validation.is_err() {
                emit_diagnostic(observer, &report, &validation);
                if let Err(message) = validation {
                    panic_any(HarnessFailure::InvalidReport(message));
                }
                unreachable!("validation was Err");
            }
            Ok(FixtureOutcome { body_panicked: false })
        }
        Err(payload) => {
            emit_diagnostic(observer, &report, &validation);
            let planned = fixture.marker_authorized
                && payload.downcast_ref::<PlannedFixtureUnwind>().is_some();
            if expectation == RunExpectation::ExpectPlannedUnwind && planned {
                if let Err(message) = validation {
                    panic_any(HarnessFailure::InvalidReport(message));
                }
                return Ok(FixtureOutcome { body_panicked: true });
            }
            std::panic::resume_unwind(payload);
        }
    }
}

// ─────────────────── 截止/事件 witness ───────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum InvalidationTarget {
    T1,
    Queued,
    Loser,
}

#[derive(Clone)]
struct InvalidationRecord {
    target: InvalidationTarget,
    at: Instant,
    elapsed: Duration,
}

#[derive(Clone)]
struct DeadlineWitness {
    entry_lower_bound: Instant,
    budget: Duration,
    full_at: Option<Instant>,
    invalidations: Vec<InvalidationRecord>,
}

impl DeadlineWitness {
    fn new(budget: Duration) -> Self {
        Self {
            entry_lower_bound: Instant::now(),
            budget,
            full_at: None,
            invalidations: Vec::new(),
        }
    }

    fn deadline(&self) -> Instant {
        self.entry_lower_bound + self.budget
    }

    fn record_full(&mut self, at: Instant) {
        self.full_at = Some(at);
    }

    fn record_invalidation(
        &mut self,
        target: InvalidationTarget,
        at: Instant,
        elapsed: Duration,
    ) {
        self.invalidations.push(InvalidationRecord {
            target,
            at,
            elapsed,
        });
    }

    fn admission_full_valid(&self) -> bool {
        self.full_at
            .map_or(false, |full| full < self.deadline())
    }

    fn fast_valid(&self) -> bool {
        let Some(full) = self.full_at else {
            return false;
        };
        if full >= self.deadline() {
            return false;
        }
        [InvalidationTarget::T1, InvalidationTarget::Queued, InvalidationTarget::Loser]
            .iter()
            .all(|target| {
                self.invalidations.iter().any(|record| {
                    record.target == *target
                        && record.at > full
                        && record.at < self.deadline()
                        && record.elapsed < Duration::from_millis(200)
                })
            })
    }
}

fn outcome_diagnostic(outcome: &CallOutcome) -> String {
    match outcome {
        CallOutcome::Unit(Ok(())) => "unit ok".into(),
        CallOutcome::Unit(Err(error)) => format!("unit err: {error:?}"),
        CallOutcome::Dispose(Ok(_)) => "dispose ok".into(),
        CallOutcome::Dispose(Err(error)) => format!("dispose err: {error:?}"),
        CallOutcome::Preflight(Ok(_)) => "preflight ok".into(),
        CallOutcome::Preflight(Err(error)) => format!("preflight err: {error:?}"),
    }
}

/// 复用既有 `wait_one` 的单 label、零截止探针：Timeout 仅表示本次 try_recv
/// 实际 Empty；Settled 表示已有结果（不得当作未完成）；AllDisconnected 必须
/// 按现有 state/missing reason 分类拒绝。返回 Err 保留实际结果诊断。
fn probe_actual_empty(calls: &B3Calls, label: &'static str) -> Result<(), String> {
    match calls.wait_one(&[label], Instant::now()) {
        CallWait::Timeout => Ok(()),
        CallWait::Settled(_, timed) => Err(format!(
            "probe {label} already completed: entered={:?} returned={:?} {}",
            timed.entered_at,
            timed.returned_at,
            outcome_diagnostic(&timed.outcome)
        )),
        CallWait::AllDisconnected => Err(format!(
            "probe {label} not pending: state={:?} missing={:?}",
            calls.state(label),
            calls.missing_reason(label)
        )),
    }
}

fn owner_death_postcheck(dead: bool, closing: bool) -> Result<(), String> {
    if dead && closing {
        Ok(())
    } else {
        Err(format!(
            "owner-death postcheck failed: dead={dead} closing={closing}"
        ))
    }
}

fn synthetic_cleanup_report(
    owner_dead_before: bool,
    closing_before: bool,
    shutdown: Result<(), BorderError>,
    unknown: Vec<String>,
) -> CleanupReport {
    CleanupReport {
        scripts_restored: true,
        gates_removed: 1,
        gates_opened: 1,
        owner_dead_before,
        closing_before,
        shutdown,
        calls: CallSettlement {
            settled: Vec::new(),
            missing: Vec::new(),
            send_failures: Vec::new(),
        },
        unknown,
        ops_len_before: 1,
        ops_len_after: 1,
        window_count: 0,
    }
}

// ─────────────────── B3-AC1 / SD3-AC-01 ───────────────────

#[test]
fn unit_b3_preflight_rejects_before_create() {
    let observer = FixtureObserver::new();
    with_fixture(
        &observer,
        cfg_b3(500, 300, 60_000, 4),
        RunExpectation::Normal,
        |fixture| {
            let h = fixture.fake();
            h.lock().build_result = Some(Ok(19_040));
            h.lock().dwm_result = Some(Ok(false));
            let before_health = h.count_op("health");
            let snapshot = fixture
                .mgr()
                .preflight()
                .expect("无边框/无故障现场不得被能力门槛拒绝");
            assert!(snapshot.tokens.is_empty());
            assert!(!snapshot.dead && !snapshot.closing && !snapshot.pending_cleanup);
            assert_eq!(h.count_op("build"), 0);
            assert_eq!(h.count_op("dwm"), 0);
            assert_eq!(h.count_op("health"), before_health);
            assert_eq!(h.count_op("create"), 0);
            assert_eq!(h.count_op("show_no_activate"), 0);
            fixture.finish().expect_clean();
        },
    )
    .expect("fixture A");

    // factory Err 只证构造/错误传播，不声称 OS spawn，也不产生 manager。
    let factory_observer = FixtureObserver::new();
    let start = with_fixture_via_factory(
        &factory_observer,
        cfg_b3(500, 300, 60_000, 4),
        RunExpectation::Normal,
        |_fake| Err(BorderError::Fault("scripted factory failure".into())),
        |_fixture| {},
    );
    let start_error = match start {
        Err(error) => error,
        Ok(_) => panic!("factory Err 必须返回 FixtureStartError"),
    };
    assert!(matches!(start_error.source, BorderError::Fault(_)));
    assert!(
        factory_observer.get().is_none(),
        "factory Err 不得发布 report"
    );

    with_fixture(
        &FixtureObserver::new(),
        cfg_b3(1000, 300, 60_000, 8),
        RunExpectation::Normal,
        |fixture| {
            let h = fixture.fake();
            let mgr = fixture.mgr();
            let existing = mgr.new_token();
            let existing_rect = rect(-1924, -1080, 640, 360);
            mgr.prepare(existing, existing_rect).expect("prepare");
            mgr.show(existing).expect("show");
            assert_eq!(mgr.status(existing), BorderStatus::Shown);
            assert_eq!(h.visible_windows(), 1);

            h.lock().build_result = Some(Ok(19_040));
            let after_show_health = h.count_op_for("health", existing);
            let build_before = h.count_op("build");
            let dwm_before = h.count_op("dwm");
            let admitted = mgr.preflight().expect("已有健康 Shown 应准入");
            assert!(admitted.tokens.iter().any(|entry| entry.token == existing));
            assert_eq!(h.count_op("build"), build_before);
            assert_eq!(h.count_op("dwm"), dwm_before);
            assert!(h.count_op_for("health", existing) > after_show_health);

            let rejected_build = mgr.new_token();
            let result = mgr.prepare(rejected_build, rect(0, 0, 320, 240));
            assert!(matches!(result, Err(BorderError::Unavailable(_))));
            assert_eq!(h.count_op_for("create", rejected_build), 0);
            assert_eq!(h.count_op_for("show_no_activate", rejected_build), 0);
            assert_eq!(mgr.status(existing), BorderStatus::Shown);
            assert_eq!(h.visible_windows(), 1);
            assert_eq!(mgr.status(rejected_build), BorderStatus::Destroyed);

            h.lock().build_result = None;
            h.lock().dwm_result = Some(Ok(false));
            let rejected_dwm = mgr.new_token();
            let result = mgr.prepare(rejected_dwm, rect(0, 0, 320, 240));
            assert!(matches!(result, Err(BorderError::Unavailable(_))));
            assert_eq!(h.count_op_for("create", rejected_dwm), 0);
            assert_eq!(h.count_op_for("show_no_activate", rejected_dwm), 0);
            assert_eq!(mgr.status(existing), BorderStatus::Shown);
            assert_eq!(h.visible_windows(), 1);
            fixture.finish().expect_clean();
        },
    )
    .expect("fixture B");
}

// ─────────────────── B3-AC2 / SD3-AC-11 ───────────────────

#[test]
fn unit_b3_admission_forces_fresh_health() {
    with_fixture(
        &FixtureObserver::new(),
        cfg_b3(1000, 300, 60_000, 4),
        RunExpectation::Normal,
        |fixture| {
            let h = fixture.fake();
            let mgr = fixture.mgr();
            let r = rect(100, 200, 640, 360);
            let faults = mgr.take_fault_receiver().expect("fault receiver");
            let t = mgr.new_token();
            mgr.prepare(t, r).expect("prepare");
            mgr.show(t).expect("show");
            let health_after_show = h.count_op_for("health", t);
            assert_eq!(health_after_show, 1, "show 只做一次显示前健康复查");

            h.lock().health_result = Some(Err(NativeError("admission-fresh-raw".into())));
            assert!(mgr.preflight().is_err(), "admission 必须鲜新检查");
            assert_eq!(
                h.count_op_for("health", t),
                health_after_show + 1,
                "admission 恰做一次鲜新探测"
            );
            let fault = faults
                .recv_timeout(Duration::from_secs(2))
                .expect("admission fault");
            assert_eq!(fault.token, t);
            assert_ne!(mgr.status(t), BorderStatus::Shown);
            assert_eq!(h.count_op_for("create", t), 1);
            assert_eq!(h.count_op_for("show_no_activate", t), 1);
            // S1：真实 Admission 分支不写 anchor/不调 forced 入口，SOURCE ONLY。
            fixture.finish().expect_clean();
        },
    )
    .expect("fresh health");
}

// ─────────────────── B3-AC3 / SD3-AC-02/04/06/08/15 ───────────────────

#[test]
fn unit_b3_admission_blocks_all_start_paths() {
    let r = rect(0, 0, 320, 240);

    with_fixture(
        &FixtureObserver::new(),
        cfg_b3(500, 150, 60_000, 4),
        RunExpectation::Normal,
        |fixture| {
            let h = fixture.fake();
            let mgr = fixture.mgr();
            let healthy = mgr.new_token();
            mgr.prepare(healthy, r).expect("prepare healthy");
            mgr.show(healthy).expect("show healthy");
            let pending = mgr.new_token();
            mgr.prepare(pending, r).expect("prepare pending");
            mgr.show(pending).expect("show pending");
            h.lock().destroy_result = Some(Err(NativeError("pending-destroy-raw".into())));
            let disposed = mgr.dispose(pending);
            assert!(matches!(disposed, Err(BorderError::CleanupPending(_))));
            assert_eq!(mgr.status(pending), BorderStatus::PendingCleanup);
            assert!(mgr.snapshot().pending_cleanup);

            let callback_runs = Cell::new(0usize);
            let empty = commit_empty(mgr, || {
                callback_runs.set(callback_runs.get() + 1);
            });
            assert!(empty.is_err());
            assert_eq!(callback_runs.get(), 0);
            let non_empty = mgr.commit_if_shown(&[healthy], || {
                callback_runs.set(callback_runs.get() + 1);
            });
            assert!(non_empty.is_err());
            assert_eq!(callback_runs.get(), 0);
            assert!(mgr.preflight().is_err());
            assert_eq!(mgr.status(healthy), BorderStatus::Shown);
            assert_eq!(mgr.status(pending), BorderStatus::PendingCleanup);
            assert_eq!(h.visible_windows(), 2);
            assert!(h.is_visible(healthy));
            assert!(h.is_visible(pending));

            h.lock().destroy_result = None;
            assert!(soon(Duration::from_secs(2), || {
                mgr.status(pending) == BorderStatus::Destroyed
            }));
            fixture.finish().expect_clean();
        },
    )
    .expect("pending cleanup");

    with_fixture(
        &FixtureObserver::new(),
        cfg_b3(500, 150, 60_000, 4),
        RunExpectation::Normal,
        |fixture| {
            let h = fixture.fake();
            let mgr = fixture.mgr();
            let t = mgr.new_token();
            mgr.prepare(t, r).expect("prepare");
            mgr.show(t).expect("show");
            h.lock().destroy_result = Some(Err(NativeError("closing-destroy-raw".into())));
            assert!(mgr.shutdown().is_err());
            let snapshot = mgr.snapshot();
            assert!(snapshot.closing);
            assert!(!snapshot.dead);
            assert_eq!(mgr.status(t), BorderStatus::PendingCleanup);
            let callback_runs = Cell::new(0usize);
            assert!(commit_empty(mgr, || {
                callback_runs.set(callback_runs.get() + 1);
            })
            .is_err());
            assert_eq!(callback_runs.get(), 0);
            assert!(mgr.preflight().is_err());
            h.lock().destroy_result = None;
            mgr.shutdown().expect("closing cleanup");
            fixture.finish().expect_clean();
        },
    )
    .expect("closing");

    with_fixture(
        &FixtureObserver::new(),
        cfg_b3(500, 150, 60_000, 4),
        RunExpectation::Normal,
        |fixture| {
            fixture.expect_cleanup(CleanupExpectation::OwnerDeathUnknown);
            fixture.fake().lock().panic_on = Some("wait");
            let mgr = fixture.mgr();
            assert!(soon(Duration::from_secs(2), || mgr.snapshot().dead));
            let snapshot = mgr.snapshot();
            assert!(snapshot.dead);
            assert!(snapshot.closing);
            assert!(snapshot.tokens.is_empty());
            let callback_runs = Cell::new(0usize);
            assert!(commit_empty(mgr, || {
                callback_runs.set(callback_runs.get() + 1);
            })
            .is_err());
            assert_eq!(callback_runs.get(), 0);
            assert!(mgr.preflight().is_err());
            fixture.finish().expect_owner_death_unknown();
        },
    )
    .expect("dead");

    // D1: planned unwind after real prepare/show + background dispose + destroy witness.
    let observer = FixtureObserver::new();
    // 展开后的清理结果要在同一现场（fake/manager/token）核对：闭包外只保留既有
    // Arc 引用与 Copy token，不改变 fixture/runner 契约。
    let kept: Cell<Option<(B3FakeHandle, Arc<RegionBorderManager>, BorderToken)>> = Cell::new(None);
    // B94F :896/:916 的 ops 日志基线：展开前记录长度，清理后不得减少。
    let ops_before: Cell<Option<usize>> = Cell::new(None);
    let outcome = with_fixture(
        &observer,
        cfg_b3(500, 150, 60_000, 4),
        RunExpectation::ExpectPlannedUnwind,
        |fixture| {
            let h = fixture.fake();
            let mgr = fixture.mgr();
            let t = mgr.new_token();
            mgr.prepare(t, r).expect("prepare unwind");
            mgr.show(t).expect("show unwind");
            h.lock().destroy_result = Some(Err(NativeError("unwind-destroy-raw".into())));
            h.lock().destroy_gate = Some(Gate::closed());
            let mgr_for_call = Arc::clone(mgr);
            fixture
                .calls()
                .spawn_dispose("dispose", move || mgr_for_call.dispose(t));
            assert!(soon(Duration::from_secs(2), || {
                h.count_op_for("destroy", t) >= 1
            }));
            ops_before.set(Some(h.ops().len()));
            kept.set(Some((h.clone(), Arc::clone(mgr), t)));
            fixture.mark_witness_established();
            fixture.planned_unwind_after_witness();
        },
    )
    .expect("planned unwind");
    assert!(outcome.body_panicked);
    // 恢复 B94F :904–923 的三项独立断言（守卫清理后、同一现场）：具体 destroy_gate
    // 已移除、该 token 的 destroy 日志仍在、token 已 Destroyed；不以通用计数替代。
    let (h, mgr, t) = kept.take().expect("D1 scene must be kept outside the fixture");
    assert!(h.lock().destroy_gate.is_none(), "guard 必须移除阻塞门闩");
    let report = observer.take().expect("planned report");
    report.expect_clean();
    let ops_before = ops_before
        .take()
        .expect("D1 ops baseline must be taken before the planned unwind");
    assert!(h.ops().len() >= ops_before, "guard 不得清除原操作日志");
    assert!(
        h.ops()
            .iter()
            .any(|op| op.op == "destroy" && op.token == Some(t)),
        "原 destroy 操作日志必须保留"
    );
    assert_eq!(mgr.status(t), BorderStatus::Destroyed);

    // D2: ordinary/unexpected panic must propagate after cleanup/report.
    let unexpected_observer = FixtureObserver::new();
    let unexpected = catch_unwind(AssertUnwindSafe(|| {
        with_fixture(
            &unexpected_observer,
            cfg_b3(500, 150, 60_000, 4),
            RunExpectation::ExpectPlannedUnwind,
            |_fixture| panic!("unexpected ordinary panic"),
        )
    }));
    let unexpected_payload = match unexpected {
        Err(payload) => payload,
        Ok(_) => panic!("普通 panic 必须传播"),
    };
    assert_eq!(
        unexpected_payload.downcast_ref::<&str>(),
        Some(&"unexpected ordinary panic")
    );
    assert!(!unexpected_payload.is::<HarnessFailure>());
    unexpected_observer
        .take()
        .expect("unexpected report")
        .expect_clean();
    let unexpected_diagnostic = unexpected_observer
        .take_diagnostic()
        .expect("unexpected diagnostic");
    assert!(unexpected_diagnostic.text.contains("B3 fixture report"));
    assert!(unexpected_diagnostic.write_result.is_ok());

    // D3: missing planned marker fails with typed HarnessFailure.
    let marker_observer = FixtureObserver::new();
    let missing_marker = catch_unwind(AssertUnwindSafe(|| {
        with_fixture(
            &marker_observer,
            cfg_b3(500, 150, 60_000, 4),
            RunExpectation::ExpectPlannedUnwind,
            |_fixture| {},
        )
    }));
    let marker_payload = match missing_marker {
        Err(payload) => payload,
        Ok(_) => panic!("缺 marker 必须 FAIL"),
    };
    assert!(matches!(
        marker_payload.downcast_ref::<HarnessFailure>(),
        Some(HarnessFailure::MissingPlannedUnwind)
    ));
    marker_observer
        .take()
        .expect("missing marker report")
        .expect_clean();
    assert!(marker_observer
        .take_diagnostic()
        .expect("missing marker diagnostic")
        .text
        .contains("B3 fixture report"));

    // D4: missing normal finish fails with typed HarnessFailure.
    let finish_observer = FixtureObserver::new();
    let missing_finish = catch_unwind(AssertUnwindSafe(|| {
        with_fixture(
            &finish_observer,
            cfg_b3(500, 150, 60_000, 4),
            RunExpectation::Normal,
            |_fixture| {},
        )
    }));
    let finish_payload = match missing_finish {
        Err(payload) => payload,
        Ok(_) => panic!("缺 finish 必须 FAIL"),
    };
    assert!(matches!(
        finish_payload.downcast_ref::<HarnessFailure>(),
        Some(HarnessFailure::MissingFinish)
    ));
    finish_observer
        .take()
        .expect("missing finish report")
        .expect_clean();
    assert!(finish_observer
        .take_diagnostic()
        .expect("missing finish diagnostic")
        .text
        .contains("B3 fixture report"));

    // D5: finish then ordinary panic still emits report/diagnostic and preserves
    // the original payload (no replacement/double panic).
    let finish_panic_observer = FixtureObserver::new();
    let finish_panic = catch_unwind(AssertUnwindSafe(|| {
        with_fixture(
            &finish_panic_observer,
            cfg_b3(500, 150, 60_000, 4),
            RunExpectation::Normal,
            |fixture| {
                let report = fixture.finish();
                report.validate(CleanupExpectation::Clean).expect("clean");
                panic!("finish-then-ordinary-panic");
            },
        )
    }));
    let finish_panic_payload = match finish_panic {
        Err(payload) => payload,
        Ok(_) => panic!("finish 后普通 panic 必须传播"),
    };
    assert_eq!(
        finish_panic_payload.downcast_ref::<&str>(),
        Some(&"finish-then-ordinary-panic")
    );
    assert!(!finish_panic_payload.is::<HarnessFailure>());
    finish_panic_observer
        .take()
        .expect("finish-panic report")
        .expect_clean();
    let finish_panic_diagnostic = finish_panic_observer
        .take_diagnostic()
        .expect("finish-panic diagnostic");
    assert!(finish_panic_diagnostic.text.contains("B3 fixture report"));
    assert!(finish_panic_diagnostic.write_result.is_ok());

    // D6: default Clean rejects an existing bad report (body finished but did not
    // assert clean); runner must report InvalidReport, not MissingFinish.
    let bad_report_observer = FixtureObserver::new();
    let bad_report = catch_unwind(AssertUnwindSafe(|| {
        with_fixture(
            &bad_report_observer,
            cfg_b3(500, 150, 60_000, 4),
            RunExpectation::Normal,
            |fixture| {
                let (_tx, rx) = mpsc::channel();
                fixture
                    .calls()
                    .register_controlled_receiver("bad-report", rx);
                let _report = fixture.finish();
            },
        )
    }));
    let bad_report_payload = match bad_report {
        Err(payload) => payload,
        Ok(_) => panic!("bad report must be rejected"),
    };
    match bad_report_payload.downcast_ref::<HarnessFailure>() {
        Some(HarnessFailure::InvalidReport(message)) => {
            assert!(message.contains("unexpected missing calls"));
        }
        _ => panic!("bad report must be InvalidReport"),
    }
    let bad_report = bad_report_observer.take().expect("bad report");
    assert!(!bad_report.calls.missing.is_empty());

    // Synthetic report classifier negatives: only the classifier is proven; the
    // real report flags come only from the manager snapshot at cleanup.
    let nondead_error = BorderError::Fault("synthetic-nondead".into());
    let nondead_unknown = format!("shutdown: {nondead_error:?}");
    let nondead = synthetic_cleanup_report(
        false,
        true,
        Err(nondead_error),
        vec![nondead_unknown],
    );
    assert!(nondead
        .validate(CleanupExpectation::OwnerDeathUnknown)
        .expect_err("non-dead Fault must reject")
        .contains("precheck"));
    assert!(owner_death_postcheck(true, true).is_ok());

    let teardown_error = BorderError::Fault("synthetic-teardown".into());
    let teardown_unknown = format!("shutdown: {teardown_error:?}");
    let teardown = synthetic_cleanup_report(
        false,
        false,
        Err(teardown_error),
        vec![teardown_unknown],
    );
    assert!(teardown
        .validate(CleanupExpectation::OwnerDeathUnknown)
        .expect_err("teardown-only death must reject")
        .contains("precheck"));
    assert!(owner_death_postcheck(true, true).is_ok());
    assert!(owner_death_postcheck(false, true).is_err());

    let wrong_prefix_error = BorderError::Fault("synthetic-prefix".into());
    let wrong_prefix_exact = format!("shutdown: {wrong_prefix_error:?}");
    let wrong_prefix = synthetic_cleanup_report(
        true,
        true,
        Err(wrong_prefix_error),
        vec![format!("wrong-prefix {wrong_prefix_exact}")],
    );
    assert!(wrong_prefix
        .validate(CleanupExpectation::OwnerDeathUnknown)
        .expect_err("wrong prefix must reject")
        .contains("unknown mismatch"));

    let different_error = BorderError::Fault("synthetic-different".into());
    let different = synthetic_cleanup_report(
        true,
        true,
        Err(different_error),
        vec!["shutdown: Fault(\"different\")".into()],
    );
    assert!(different
        .validate(CleanupExpectation::OwnerDeathUnknown)
        .expect_err("different text must reject")
        .contains("unknown mismatch"));

    let extra_error = BorderError::Fault("synthetic-extra".into());
    let extra_exact = format!("shutdown: {extra_error:?}");
    let extra = synthetic_cleanup_report(
        true,
        true,
        Err(extra_error),
        vec![extra_exact, "extra".into()],
    );
    assert!(extra
        .validate(CleanupExpectation::OwnerDeathUnknown)
        .expect_err("extra unknown must reject")
        .contains("unknown mismatch"));

    // D7: bad report + ordinary panic still emits report/validation diagnostic
    // and resumes the exact original payload.
    let invalid_report_observer = FixtureObserver::new();
    let invalid_report_panic = catch_unwind(AssertUnwindSafe(|| {
        with_fixture(
            &invalid_report_observer,
            cfg_b3(500, 150, 60_000, 4),
            RunExpectation::Normal,
            |fixture| {
                let (_tx, rx) = mpsc::channel();
                fixture
                    .calls()
                    .register_controlled_receiver("invalid-report-panic", rx);
                let _report = fixture.finish();
                panic!("invalid-report-then-panic");
            },
        )
    }));
    let invalid_report_payload = match invalid_report_panic {
        Err(payload) => payload,
        Ok(_) => panic!("invalid report + panic must propagate"),
    };
    assert_eq!(
        invalid_report_payload.downcast_ref::<&str>(),
        Some(&"invalid-report-then-panic")
    );
    assert!(!invalid_report_payload.is::<HarnessFailure>());
    let invalid_report = invalid_report_observer
        .take()
        .expect("invalid report");
    assert!(!invalid_report.calls.missing.is_empty());
    let invalid_report_diagnostic = invalid_report_observer
        .take_diagnostic()
        .expect("invalid report diagnostic");
    assert!(invalid_report_diagnostic.text.contains("validation: Err"));
    assert!(invalid_report_diagnostic.write_result.is_ok());
}

// ─────────────────── B3-AC3/AC5 / SD3-AC-04/15 ───────────────────

#[test]
fn unit_b3_empty_token_commit_owner_death_linearized() {
    with_fixture(
        &FixtureObserver::new(),
        cfg_b3(500, 150, 60_000, 4),
        RunExpectation::Normal,
        |fixture| {
            let mgr = fixture.mgr();
            let callback_runs = Cell::new(0usize);
            let accepted = commit_empty(mgr, || {
                callback_runs.set(callback_runs.get() + 1);
                7usize
            });
            assert_eq!(accepted, Ok(7));
            assert_eq!(callback_runs.get(), 1);
            let snapshot = mgr.snapshot();
            assert!(!snapshot.dead && !snapshot.closing && !snapshot.pending_cleanup);
            fixture.finish().expect_clean();
        },
    )
    .expect("empty commit");

    with_fixture(
        &FixtureObserver::new(),
        cfg_b3(500, 150, 60_000, 4),
        RunExpectation::Normal,
        |fixture| {
            fixture.expect_cleanup(CleanupExpectation::OwnerDeathUnknown);
            fixture.fake().lock().panic_on = Some("wait");
            let mgr = fixture.mgr();
            assert!(soon(Duration::from_secs(2), || mgr.snapshot().dead));
            let snapshot = mgr.snapshot();
            assert!(snapshot.dead && snapshot.closing);
            assert!(snapshot.tokens.is_empty());
            let callback_runs = Cell::new(0usize);
            let rejected = commit_empty(mgr, || {
                callback_runs.set(callback_runs.get() + 1);
                9usize
            });
            assert!(rejected.is_err());
            assert_eq!(callback_runs.get(), 0);
            fixture.finish().expect_owner_death_unknown();
        },
    )
    .expect("owner death");
}

// ─────────────────── B3-AC3 / SD3-AC-05/07/08 ───────────────────

#[test]
fn unit_b3_preflight_timeout_does_not_cancel_healthy_routes() {
    // Pure helper: before/equal/after/missing-full are asserted on the real judges
    // (`admission_full_valid` / `fast_valid`) with fixed Instants. Every value is a
    // fixed offset of the witness's own deadline, so no case depends on elapsed time.
    let empty_witness = DeadlineWitness::new(Duration::from_millis(2000));
    assert!(!empty_witness.admission_full_valid());
    assert!(!empty_witness.fast_valid());
    let mut target_witness = DeadlineWitness::new(Duration::from_millis(2000));
    target_witness.record_full(Instant::now());
    assert!(!target_witness.fast_valid(), "full 但缺 target 必须无效");

    // Admission: only the full event changes per step (missing, before, equal, after).
    let mut admission = DeadlineWitness::new(Duration::from_millis(2000));
    let admission_deadline = admission.deadline();
    assert!(!admission.admission_full_valid(), "缺 full 必须无效");
    admission.record_full(admission_deadline - Duration::from_millis(1));
    assert!(admission.admission_full_valid(), "full 严格早于 D 必须有效");
    admission.record_full(admission_deadline);
    assert!(!admission.admission_full_valid(), "full == D 必须无效");
    admission.record_full(admission_deadline + Duration::from_millis(1));
    assert!(!admission.admission_full_valid(), "full 晚于 D 必须无效");

    // Fast: the same three target records are kept in every case; only the full event
    // changes per step (missing, before, equal, after). For equal/after no record can
    // be both after full and before D, so the full event alone makes it invalid.
    let mut fast = DeadlineWitness::new(Duration::from_millis(2000));
    let fast_deadline = fast.deadline();
    let fast_full = fast_deadline - Duration::from_millis(1000);
    fast.record_invalidation(
        InvalidationTarget::T1,
        fast_full + Duration::from_millis(100),
        Duration::from_millis(5),
    );
    fast.record_invalidation(
        InvalidationTarget::Queued,
        fast_full + Duration::from_millis(200),
        Duration::from_millis(10),
    );
    fast.record_invalidation(
        InvalidationTarget::Loser,
        fast_full + Duration::from_millis(300),
        Duration::from_millis(15),
    );
    assert!(!fast.fast_valid(), "缺 full（三 target 皆有效）必须无效");
    fast.record_full(fast_full);
    assert!(fast.fast_valid(), "full 严格早于 D 且三 target 皆有效必须有效");

    // Per-record strict boundaries: clone the valid witness above (valid FULL, three
    // valid targets) and change only one target record per case; the other two stay
    // valid and fast_valid must reject at == full / at == D / elapsed == 200ms.
    let mut t1_at_full = fast.clone();
    t1_at_full.invalidations.retain(|record| record.target != InvalidationTarget::T1);
    t1_at_full.record_invalidation(InvalidationTarget::T1, fast_full, Duration::from_millis(5));
    assert!(!t1_at_full.fast_valid(), "at == full 必须无效");

    let mut queued_at_deadline = fast.clone();
    queued_at_deadline.invalidations.retain(|record| record.target != InvalidationTarget::Queued);
    queued_at_deadline.record_invalidation(
        InvalidationTarget::Queued,
        fast_deadline,
        Duration::from_millis(10),
    );
    assert!(!queued_at_deadline.fast_valid(), "at == D 必须无效");

    let mut loser_elapsed_200 = fast.clone();
    loser_elapsed_200.invalidations.retain(|record| record.target != InvalidationTarget::Loser);
    loser_elapsed_200.record_invalidation(
        InvalidationTarget::Loser,
        fast_full + Duration::from_millis(300),
        Duration::from_millis(200),
    );
    assert!(!loser_elapsed_200.fast_valid(), "elapsed == 200ms 必须无效");

    fast.record_full(fast_deadline);
    assert!(!fast.fast_valid(), "full == D 必须无效");
    fast.record_full(fast_deadline + Duration::from_millis(1));
    assert!(!fast.fast_valid(), "full 晚于 D 必须无效");

    let budget = Duration::from_millis(2000);
    with_fixture(
        &FixtureObserver::new(),
        cfg_b3(2000, 300, 60_000, 8),
        RunExpectation::Normal,
        |fixture| {
            let h = fixture.fake();
            let mgr = fixture.mgr();
            let r = rect(0, 0, 640, 360);
            let healthy = mgr.new_token();
            mgr.prepare(healthy, r).expect("prepare healthy");
            mgr.show(healthy).expect("show healthy");
            let healthy2 = mgr.new_token();
            mgr.prepare(healthy2, r).expect("prepare healthy2");
            mgr.show(healthy2).expect("show healthy2");

            h.lock().set_exclusion_result = Some(Err(NativeError("diag-root-raw".into())));
            let diagnosed = mgr.new_token();
            assert!(mgr.prepare(diagnosed, r).is_err());
            h.lock().set_exclusion_result = None;
            let diag_before = token_snapshot(&mgr.snapshot(), diagnosed)
                .original_cause
                .clone();
            assert!(diag_before.as_deref().unwrap_or("").contains("diag-root-raw"));

            let health_gate = Gate::closed();
            h.lock().health_gate = Some(health_gate.clone());
            let health_before = h.count_op("health");
            let witness = DeadlineWitness::new(budget);
            let mgr_for_call = Arc::clone(mgr);
            fixture
                .calls()
                .spawn_preflight("preflight", move || mgr_for_call.preflight());
            assert!(soon(Duration::from_secs(2), || {
                h.count_op("health") > health_before
            }));
            let wait = fixture
                .calls()
                .wait_one(&["preflight"], witness.deadline() + Duration::from_secs(2));
            let CallWait::Settled(label, timed) = wait else {
                panic!("preflight 必须有界返回");
            };
            assert_eq!(label, "preflight");
            let elapsed = timed.returned_at.duration_since(timed.entered_at);
            assert!(elapsed >= budget);
            assert!(elapsed <= budget + Duration::from_millis(1500));
            match timed.outcome {
                CallOutcome::Preflight(result) => assert!(result.is_err()),
                _ => panic!("preflight outcome"),
            }

            health_gate.open();
            assert!(mgr.preflight().is_ok(), "follow-up success barrier");
            assert_eq!(mgr.status(healthy), BorderStatus::Shown);
            assert_eq!(mgr.status(healthy2), BorderStatus::Shown);
            assert_eq!(h.visible_windows(), 2);
            assert_eq!(h.count_op_for("destroy", healthy), 0);
            assert_eq!(h.count_op_for("destroy", healthy2), 0);
            let snapshot = mgr.snapshot();
            assert!(!snapshot.dead && !snapshot.closing);
            assert_eq!(snapshot.tokens.len(), 3);
            let diag_after = token_snapshot(&snapshot, diagnosed)
                .original_cause
                .clone();
            assert_eq!(diag_after, diag_before);
            fixture.finish().expect_clean();
        },
    )
    .expect("timeout");

    // B. Admission queue full: TWO preflight, cap1, owner wait held.
    with_fixture(
        &FixtureObserver::new(),
        cfg_b3(5000, 300, 60_000, 1),
        RunExpectation::Normal,
        |fixture| {
            let h = fixture.fake();
            let mgr = fixture.mgr();
            let r = rect(0, 0, 640, 360);
            let healthy = mgr.new_token();
            mgr.prepare(healthy, r).expect("prepare healthy");
            mgr.show(healthy).expect("show healthy");
            let wait_gate = Gate::closed();
            h.lock().wait_gate = Some(wait_gate.clone());
            assert!(soon(Duration::from_secs(2), || {
                h.count_op("wait_gate_enter") >= 1
            }));
            let mut witness = DeadlineWitness::new(budget);
            let mgr_a = Arc::clone(mgr);
            let mgr_b = Arc::clone(mgr);
            fixture
                .calls()
                .spawn_preflight("preflight-a", move || mgr_a.preflight());
            fixture
                .calls()
                .spawn_preflight("preflight-b", move || mgr_b.preflight());
            let wait = fixture
                .calls()
                .wait_one(&["preflight-a", "preflight-b"], witness.deadline());
            let CallWait::Settled(loser_label, loser) = wait else {
                panic!("cap1 + owner held 应有 Fault loser");
            };
            let winner_label = if loser_label == "preflight-a" {
                "preflight-b"
            } else {
                "preflight-a"
            };
            let loser_elapsed = loser.returned_at.duration_since(loser.entered_at);
            assert!(loser_elapsed < budget);
            match loser.outcome {
                CallOutcome::Preflight(Err(BorderError::Fault(_))) => {}
                _ => panic!("满队 loser 必须 Fault"),
            }
            probe_actual_empty(fixture.calls(), winner_label)
                .expect("other Admission candidate must be actual Empty");
            let snapshot = mgr.snapshot();
            assert!(!snapshot.dead && !snapshot.closing && !snapshot.pending_cleanup);
            assert_eq!(snapshot.tokens.len(), 1);
            assert_eq!(snapshot.tokens[0].token, healthy);
            assert_eq!(mgr.status(healthy), BorderStatus::Shown);
            assert_eq!(h.visible_windows(), 1);
            assert_eq!(h.count_op_for("destroy", healthy), 0);
            witness.record_full(Instant::now());
            assert!(witness.admission_full_valid(), "full witness 必须早于 D");

            wait_gate.open();
            let winner = fixture
                .calls()
                .wait_one(&[winner_label], witness.deadline() + Duration::from_secs(2));
            let CallWait::Settled(_, winner_timed) = winner else {
                panic!("放行后 winner 必须有界返回");
            };
            match winner_timed.outcome {
                CallOutcome::Preflight(Ok(_)) => {}
                _ => panic!("winner 必须成功"),
            }
            assert!(mgr.preflight().is_ok());
            assert_eq!(mgr.status(healthy), BorderStatus::Shown);
            assert_eq!(h.visible_windows(), 1);
            assert_eq!(h.count_op_for("destroy", healthy), 0);
            fixture.finish().expect_clean();
        },
    )
    .expect("admission queue");

    // C. controlled receivers: held timeout, dropped sender, API Err.
    with_fixture(
        &FixtureObserver::new(),
        cfg_b3(500, 150, 60_000, 4),
        RunExpectation::Normal,
        |fixture| {
            fixture.expect_cleanup(CleanupExpectation::ControlledMissing {
                label: "held",
                reason: "cleanup deadline",
            });
            let (held_tx, held_rx) = mpsc::channel();
            fixture
                .calls()
                .register_controlled_receiver("held", held_rx);
            assert!(probe_actual_empty(fixture.calls(), "held").is_ok());
            let report = fixture.finish();
            report
                .validate(CleanupExpectation::ControlledMissing {
                    label: "held",
                    reason: "cleanup deadline",
                })
                .expect("held controlled missing");
            drop(held_tx);
        },
    )
    .expect("held receiver");

    with_fixture(
        &FixtureObserver::new(),
        cfg_b3(500, 150, 60_000, 4),
        RunExpectation::Normal,
        |fixture| {
            fixture.expect_cleanup(CleanupExpectation::ControlledMissing {
                label: "dropped",
                reason: "disconnected",
            });
            let (drop_tx, drop_rx) = mpsc::channel();
            drop(drop_tx);
            fixture
                .calls()
                .register_controlled_receiver("dropped", drop_rx);
            let error = probe_actual_empty(fixture.calls(), "dropped")
                .expect_err("dropped sender must be rejected");
            assert!(error.contains("not pending"));
            assert!(error.contains("disconnected"));
            let report = fixture.finish();
            report
                .validate(CleanupExpectation::ControlledMissing {
                    label: "dropped",
                    reason: "disconnected",
                })
                .expect("dropped controlled missing");
        },
    )
    .expect("dropped receiver");

    with_fixture(
        &FixtureObserver::new(),
        cfg_b3(500, 150, 60_000, 4),
        RunExpectation::Normal,
        |fixture| {
            let (api_tx, api_rx) = mpsc::channel();
            fixture
                .calls()
                .register_controlled_receiver("api-err", api_rx);
            // label 与 Fault 正文不同，entered/returned 为不同 Instant：诊断必须分别含
            // 各自的实际渲染值与原错误，不能由 label 或同一时戳顶替。
            let entered_at = Instant::now();
            let returned_at = entered_at + Duration::from_millis(1);
            let original = BorderError::Fault("api-original-fault-raw".into());
            let rendered_original = format!("unit err: {original:?}");
            api_tx
                .send(TimedOutcome {
                    entered_at,
                    returned_at,
                    outcome: CallOutcome::Unit(Err(original)),
                })
                .expect("send api err");
            let error = probe_actual_empty(fixture.calls(), "api-err")
                .expect_err("API Err must be rejected as already completed");
            assert!(error.contains("already completed"));
            assert!(error.contains("entered="));
            assert!(error.contains("returned="));
            assert!(error.contains("unit err:"));
            assert!(error.contains("api-err"));
            assert_ne!(
                format!("{entered_at:?}"),
                format!("{returned_at:?}"),
                "entered/returned 的渲染值必须可区分"
            );
            assert!(
                error.contains(&format!("entered={entered_at:?}")),
                "诊断必须含 entered_at 的实际渲染值"
            );
            assert!(
                error.contains(&format!("returned={returned_at:?}")),
                "诊断必须含 returned_at 的实际渲染值"
            );
            assert!(
                error.contains(&rendered_original),
                "诊断必须含原错误的实际渲染值"
            );
            assert_eq!(
                fixture.calls().state("api-err"),
                Some(CallState::Taken)
            );
            // 同一 label 二次 probe：必须按 Taken 明确拒绝，不得重新取得结果。
            let retaken = probe_actual_empty(fixture.calls(), "api-err")
                .expect_err("second probe of a Taken label must be rejected");
            assert!(retaken.contains("not pending"));
            assert!(retaken.contains("Taken"));
            assert!(!retaken.contains("already completed"));
            assert_eq!(
                fixture.calls().state("api-err"),
                Some(CallState::Taken)
            );
            fixture.finish().expect_clean();
        },
    )
    .expect("api err");

    // Prequeued Ok + Taken + unregistered classifications.
    with_fixture(
        &FixtureObserver::new(),
        cfg_b3(500, 150, 60_000, 4),
        RunExpectation::Normal,
        |fixture| {
            let (ok_tx, ok_rx) = mpsc::channel();
            fixture
                .calls()
                .register_controlled_receiver("ok-taken", ok_rx);
            let now = Instant::now();
            ok_tx
                .send(TimedOutcome {
                    entered_at: now,
                    returned_at: now,
                    outcome: CallOutcome::Unit(Ok(())),
                })
                .expect("send prequeued ok");
            let wait = fixture.calls().wait_one(&["ok-taken"], Instant::now());
            let CallWait::Settled(label, timed) = wait else {
                panic!("prequeued Ok must be completed");
            };
            assert_eq!(label, "ok-taken");
            match timed.outcome {
                CallOutcome::Unit(Ok(())) => {}
                _ => panic!("prequeued Ok must be Unit Ok"),
            }
            let taken = probe_actual_empty(fixture.calls(), "ok-taken")
                .expect_err("Taken must reject");
            assert!(taken.contains("not pending"));
            assert!(taken.contains("Taken"));
            let unregistered = probe_actual_empty(fixture.calls(), "unregistered")
                .expect_err("unregistered must reject");
            assert!(unregistered.contains("not pending"));
            assert!(unregistered.contains("None"));
            fixture.finish().expect_clean();
        },
    )
    .expect("prequeued/taken/unregistered");

    // Controlled Empty positive: Timeout from the short probe is actual Empty,
    // cleanup is explicitly expected ControlledMissing with the exact reason.
    with_fixture(
        &FixtureObserver::new(),
        cfg_b3(500, 150, 60_000, 4),
        RunExpectation::Normal,
        |fixture| {
            fixture.expect_cleanup(CleanupExpectation::ControlledMissing {
                label: "empty",
                reason: "cleanup deadline",
            });
            let (_empty_tx, empty_rx) = mpsc::channel();
            fixture
                .calls()
                .register_controlled_receiver("empty", empty_rx);
            assert!(probe_actual_empty(fixture.calls(), "empty").is_ok());
            let report = fixture.finish();
            report
                .validate(CleanupExpectation::ControlledMissing {
                    label: "empty",
                    reason: "cleanup deadline",
                })
                .expect("empty controlled missing");
        },
    )
    .expect("empty controlled");

    // Wrong label negative: explicit finish prevents MissingFinish from masking
    // the report mismatch; runner must emit InvalidReport with the target text.
    let wrong_label_observer = FixtureObserver::new();
    let wrong_label = catch_unwind(AssertUnwindSafe(|| {
        with_fixture(
            &wrong_label_observer,
            cfg_b3(500, 150, 60_000, 4),
            RunExpectation::Normal,
            |fixture| {
                fixture.expect_cleanup(CleanupExpectation::ControlledMissing {
                    label: "wrong-label",
                    reason: "cleanup deadline",
                });
                let (_actual_tx, actual_rx) = mpsc::channel();
                fixture
                    .calls()
                    .register_controlled_receiver("actual-label", actual_rx);
                assert!(probe_actual_empty(fixture.calls(), "actual-label").is_ok());
                let report = fixture.finish();
                let error = report
                    .validate(CleanupExpectation::ControlledMissing {
                        label: "wrong-label",
                        reason: "cleanup deadline",
                    })
                    .expect_err("wrong label must fail validation");
                assert!(error.contains("wrong-label"));
            },
        )
    }));
    let wrong_label_payload = match wrong_label {
        Err(payload) => payload,
        Ok(_) => panic!("wrong label must reach runner InvalidReport"),
    };
    match wrong_label_payload.downcast_ref::<HarnessFailure>() {
        Some(HarnessFailure::InvalidReport(message)) => {
            assert!(message.contains("wrong-label"));
        }
        _ => panic!("wrong label must be InvalidReport, not MissingFinish"),
    }
    assert!(wrong_label_observer
        .take()
        .expect("wrong label report")
        .calls
        .missing
        .iter()
        .any(|(label, _)| *label == "actual-label"));

    // Two ready results: first wait takes one, other remains Pending in ledger but
    // already has a result; the short probe must reject it, not report FULL.
    with_fixture(
        &FixtureObserver::new(),
        cfg_b3(500, 150, 60_000, 4),
        RunExpectation::Normal,
        |fixture| {
            let (two_a_tx, two_a_rx) = mpsc::channel();
            fixture
                .calls()
                .register_controlled_receiver("two-a", two_a_rx);
            let (two_b_tx, two_b_rx) = mpsc::channel();
            fixture
                .calls()
                .register_controlled_receiver("two-b", two_b_rx);
            let now = Instant::now();
            two_a_tx
                .send(TimedOutcome {
                    entered_at: now,
                    returned_at: now,
                    outcome: CallOutcome::Unit(Ok(())),
                })
                .expect("send two-a");
            two_b_tx
                .send(TimedOutcome {
                    entered_at: now,
                    returned_at: now,
                    outcome: CallOutcome::Unit(Ok(())),
                })
                .expect("send two-b");
            let first = fixture
                .calls()
                .wait_one(&["two-a", "two-b"], Instant::now());
            let CallWait::Settled(first_label, _first_timed) = first else {
                panic!("one ready result must be completed");
            };
            let other_label = if first_label == "two-a" {
                "two-b"
            } else {
                "two-a"
            };
            assert_eq!(
                fixture.calls().state(other_label),
                Some(CallState::Pending)
            );
            let error = probe_actual_empty(fixture.calls(), other_label)
                .expect_err("pre-ready second result must be rejected");
            assert!(error.contains("already completed"));
            fixture.finish().expect_clean();
        },
    )
    .expect("two ready");
}

// ─────────────────── B3-AC4 / SD3-AC-09 ───────────────────

#[test]
fn unit_b3_fast_invalidate_does_not_wait() {
    with_fixture(
        &FixtureObserver::new(),
        cfg_b3(2000, 300, 60_000, 1),
        RunExpectation::Normal,
        |fixture| {
            let h = fixture.fake();
            let mgr = fixture.mgr();
            let r = rect(0, 0, 640, 360);
            let create_gate = Gate::closed();
            h.lock().create_gate = Some(create_gate.clone());
            let mut witness = DeadlineWitness::new(Duration::from_millis(2000));

            let t1 = mgr.new_token();
            let mgr1 = Arc::clone(mgr);
            fixture
                .calls()
                .spawn_unit("t1", move || mgr1.prepare(t1, r));
            assert!(soon(Duration::from_secs(2), || {
                h.count_op_for("create", t1) == 1
            }));

            let t2 = mgr.new_token();
            let mgr2 = Arc::clone(mgr);
            fixture
                .calls()
                .spawn_unit("t2", move || mgr2.prepare(t2, r));
            assert!(soon(Duration::from_secs(2), || {
                mgr.snapshot().tokens.iter().any(|entry| entry.token == t2)
            }));
            let t3 = mgr.new_token();
            let mgr3 = Arc::clone(mgr);
            fixture
                .calls()
                .spawn_unit("t3", move || mgr3.prepare(t3, r));

            let wait = fixture
                .calls()
                .wait_one(&["t2", "t3"], witness.deadline());
            let CallWait::Settled(loser_label, loser) = wait else {
                panic!("cap1 + t1 create held 应有 prepare loser");
            };
            let (queued_label, queued, loser_token) = if loser_label == "t2" {
                ("t3", t3, t2)
            } else {
                ("t2", t2, t3)
            };
            let loser_elapsed = loser.returned_at.duration_since(loser.entered_at);
            assert!(loser_elapsed < Duration::from_millis(2000));
            match loser.outcome {
                CallOutcome::Unit(Err(BorderError::Fault(_))) => {}
                _ => panic!("满队 prepare loser 必须 Fault"),
            }
            probe_actual_empty(fixture.calls(), queued_label)
                .expect("other Fast prepare candidate must be actual Empty");
            assert_eq!(h.count_op_for("create", t1), 1);
            assert_eq!(
                mgr.status(loser_token),
                BorderStatus::PendingCleanup,
                "owner gate 放行前满队 loser 必须恰为 PendingCleanup"
            );
            witness.record_full(Instant::now());

            let mut invalidate_fast = |token: BorderToken, target: InvalidationTarget| {
                let started = Instant::now();
                mgr.invalidate(token);
                let elapsed = started.elapsed();
                assert!(elapsed < Duration::from_millis(200));
                witness.record_invalidation(target, Instant::now(), elapsed);
            };
            invalidate_fast(t1, InvalidationTarget::T1);
            invalidate_fast(queued, InvalidationTarget::Queued);
            invalidate_fast(loser_token, InvalidationTarget::Loser);
            drop(invalidate_fast);
            assert!(witness.fast_valid(), "full + 3 invalidations 必须有效");

            assert_eq!(mgr.status(t1), BorderStatus::PendingCleanup);
            assert!(matches!(
                mgr.show(t1),
                Err(BorderError::InvalidToken(_))
            ));
            assert_eq!(
                mgr.status(queued),
                BorderStatus::PendingCleanup,
                "owner gate 放行前 queued 必须恰为 PendingCleanup"
            );

            create_gate.open();
            let t1_reply = fixture
                .calls()
                .wait_one(&["t1"], witness.deadline() + Duration::from_secs(2));
            let CallWait::Settled(_, t1_reply) = t1_reply else {
                panic!("t1 回执必须有界返回");
            };
            match t1_reply.outcome {
                CallOutcome::Unit(Err(_)) => {}
                _ => panic!("t1 失效后回执必须失败"),
            }
            let queued_reply = fixture
                .calls()
                .wait_one(&[queued_label], witness.deadline() + Duration::from_secs(2));
            let CallWait::Settled(_, queued_reply) = queued_reply else {
                panic!("queued 回执必须有界返回");
            };
            match queued_reply.outcome {
                CallOutcome::Unit(Err(_)) => {}
                _ => panic!("queued 失效后回执必须失败"),
            }
            assert_eq!(h.count_op_for("create", t2), 0);
            assert_eq!(h.count_op_for("create", t3), 0);
            assert!(soon(Duration::from_secs(3), || {
                mgr.status(t1) == BorderStatus::Destroyed
                    && mgr.status(t2) == BorderStatus::Destroyed
                    && mgr.status(t3) == BorderStatus::Destroyed
                    && h.window_count() == 0
            }));
            assert_eq!(h.visible_windows(), 0);
            assert_eq!(h.count_op_for("show_no_activate", t1), 0);
            assert_eq!(h.count_op_for("show_no_activate", t2), 0);
            assert_eq!(h.count_op_for("show_no_activate", t3), 0);

            // Postcondition barrier: after the original gate/receipts/Destroyed
            // witness, a fresh hidden prepare must succeed through the real
            // Command::Prepare path. It is not a FULL witness and does not extend D.
            let probe = mgr.new_token();
            mgr.prepare(probe, r).expect("postcondition probe prepare");
            assert_eq!(h.count_op_for("create", probe), 1);
            assert_eq!(h.count_op_for("show_no_activate", probe), 0);
            assert_eq!(h.count_op_for("create", t2), 0);
            assert_eq!(h.count_op_for("create", t3), 0);
            assert_eq!(h.count_op_for("show_no_activate", t1), 0);
            assert_eq!(h.count_op_for("show_no_activate", t2), 0);
            assert_eq!(h.count_op_for("show_no_activate", t3), 0);
            assert_eq!(h.visible_windows(), 0, "probe must remain hidden");
            fixture.finish().expect_clean();
        },
    )
    .expect("fast invalidate");
}

// ─────────────────── B3-AC5 / SD3-AC-10 ───────────────────

#[test]
fn unit_b3_native_invalidation_precedes_dispatch_commit() {
    with_fixture(
        &FixtureObserver::new(),
        cfg_b3(1000, 300, 60_000, 4),
        RunExpectation::Normal,
        |fixture| {
            let mgr = fixture.mgr();
            let r = rect(0, 0, 320, 240);
            let faults = mgr.take_fault_receiver().expect("fault receiver");
            let invalidated = mgr.new_token();
            mgr.prepare(invalidated, r).expect("prepare invalidated");
            mgr.show(invalidated).expect("show invalidated");
            assert_eq!(mgr.status(invalidated), BorderStatus::Shown);
            let callback_runs = Cell::new(0usize);
            mgr.invalidate(invalidated);
            assert!(faults.try_recv().is_err());
            let rejected = mgr.commit_if_shown(&[invalidated], || {
                callback_runs.set(callback_runs.get() + 1);
                11usize
            });
            assert!(rejected.is_err());
            assert_eq!(callback_runs.get(), 0);
            assert!(matches!(
                mgr.status(invalidated),
                BorderStatus::PendingCleanup | BorderStatus::Destroyed
            ));
            assert!(soon(Duration::from_secs(2), || {
                mgr.status(invalidated) == BorderStatus::Destroyed
            }));

            let healthy = mgr.new_token();
            mgr.prepare(healthy, r).expect("prepare healthy");
            mgr.show(healthy).expect("show healthy");
            let accepted = mgr.commit_if_shown(&[healthy], || {
                callback_runs.set(callback_runs.get() + 1);
                42usize
            });
            assert_eq!(accepted, Ok(42));
            assert_eq!(callback_runs.get(), 1);
            let mixed = mgr.commit_if_shown(&[healthy, invalidated], || {
                callback_runs.set(callback_runs.get() + 1);
                43usize
            });
            assert!(mixed.is_err());
            assert_eq!(callback_runs.get(), 1);

            let borrowed = mgr.new_token();
            mgr.prepare(borrowed, r).expect("prepare borrowed");
            mgr.show(borrowed).expect("show borrowed");
            mgr.invalidate(borrowed);
            let probe = Cell::new(0usize);
            let rejected_borrowed = mgr.commit_if_shown(&[borrowed], || {
                probe.set(probe.get() + 1);
                0usize
            });
            assert!(rejected_borrowed.is_err());
            assert_eq!(probe.get(), 0);
            fixture.finish().expect_clean();
        },
    )
    .expect("native invalidation");
}

// ─────────────────── B3-AC10 / SD3-AC-04/10/12 ───────────────────

#[test]
fn unit_b3_border_diagnostics_redacted_and_sticky() {
    with_fixture(
        &FixtureObserver::new(),
        cfg_b3(1000, 300, 60_000, 4),
        RunExpectation::Normal,
        |fixture| {
            let h = fixture.fake();
            let mgr = fixture.mgr();
            let r = rect(0, 0, 640, 360);
            h.lock().health_result = Some(Err(NativeError("pre-show-native-raw".into())));
            let t = mgr.new_token();
            mgr.prepare(t, r).expect("prepare");
            let shown = mgr.show(t);
            assert!(matches!(&shown, Err(BorderError::Unavailable(message)) if message.contains("pre-show-native-raw")));
            let snapshot = mgr.snapshot();
            let entry = token_snapshot(&snapshot, t);
            assert_eq!(entry.status, BorderStatus::Destroyed);
            assert!(entry
                .original_cause
                .as_deref()
                .unwrap_or("")
                .contains("pre-show-native-raw"));
            assert!(entry.cleanup_failure.is_none());
            fixture.finish().expect_clean();
        },
    )
    .expect("pre-show");

    with_fixture(
        &FixtureObserver::new(),
        cfg_b3(1000, 300, 20, 4),
        RunExpectation::Normal,
        |fixture| {
            let h = fixture.fake();
            let mgr = fixture.mgr();
            let r = rect(0, 0, 640, 360);
            let faults = mgr.take_fault_receiver().expect("fault receiver");
            let t = mgr.new_token();
            mgr.prepare(t, r).expect("prepare");
            mgr.show(t).expect("show");
            h.lock().health_result = Some(Err(NativeError("periodic-native-raw".into())));
            let fault = faults.recv_timeout(Duration::from_secs(2)).expect("periodic fault");
            assert_eq!(fault.token, t);
            assert!(token_snapshot(&mgr.snapshot(), t)
                .original_cause
                .as_deref()
                .unwrap_or("")
                .contains("periodic-native-raw"));
            fixture.finish().expect_clean();
        },
    )
    .expect("periodic");

    with_fixture(
        &FixtureObserver::new(),
        cfg_b3(1000, 300, 60_000, 4),
        RunExpectation::Normal,
        |fixture| {
            let h = fixture.fake();
            let mgr = fixture.mgr();
            let r = rect(0, 0, 640, 360);
            let faults = mgr.take_fault_receiver().expect("fault receiver");
            let t = mgr.new_token();
            mgr.prepare(t, r).expect("prepare");
            mgr.show(t).expect("show");
            h.lock().health_result = Some(Err(NativeError("system-native-raw".into())));
            h.push_wake(NativeWake::System(SystemEvent::DwmCompositionChanged));
            let fault = faults.recv_timeout(Duration::from_secs(2)).expect("system fault");
            assert_eq!(fault.token, t);
            assert!(token_snapshot(&mgr.snapshot(), t)
                .original_cause
                .as_deref()
                .unwrap_or("")
                .contains("system-native-raw"));
            fixture.finish().expect_clean();
        },
    )
    .expect("system");

    with_fixture(
        &FixtureObserver::new(),
        cfg_b3(1000, 300, 60_000, 4),
        RunExpectation::Normal,
        |fixture| {
            let h = fixture.fake();
            let mgr = fixture.mgr();
            let r = rect(0, 0, 640, 360);
            let faults = mgr.take_fault_receiver().expect("fault receiver");
            let t = mgr.new_token();
            mgr.prepare(t, r).expect("prepare");
            mgr.show(t).expect("show");
            h.lock().health_result = Some(Err(NativeError("admission-native-raw".into())));
            assert!(mgr.preflight().is_err());
            let fault = faults.recv_timeout(Duration::from_secs(2)).expect("admission fault");
            assert_eq!(fault.token, t);
            assert!(token_snapshot(&mgr.snapshot(), t)
                .original_cause
                .as_deref()
                .unwrap_or("")
                .contains("admission-native-raw"));
            fixture.finish().expect_clean();
        },
    )
    .expect("admission");

    with_fixture(
        &FixtureObserver::new(),
        cfg_b3(1000, 200, 60_000, 4),
        RunExpectation::Normal,
        |fixture| {
            let h = fixture.fake();
            let mgr = fixture.mgr();
            let r = rect(0, 0, 640, 360);
            h.lock().health_result = Some(Err(NativeError("root-native-raw".into())));
            h.lock().destroy_result = Some(Err(NativeError("destroy-cleanup-raw".into())));
            let t = mgr.new_token();
            mgr.prepare(t, r).expect("prepare");
            assert!(mgr.show(t).is_err());
            let snapshot = mgr.snapshot();
            let entry = token_snapshot(&snapshot, t);
            assert_eq!(entry.status, BorderStatus::PendingCleanup);
            assert!(entry
                .original_cause
                .as_deref()
                .unwrap_or("")
                .contains("root-native-raw"));
            assert!(entry
                .cleanup_failure
                .as_deref()
                .unwrap_or("")
                .contains("destroy-cleanup-raw"));
            assert_eq!(h.window_count(), 1);
            h.lock().destroy_result = None;
            assert!(soon(Duration::from_secs(2), || {
                mgr.status(t) == BorderStatus::Destroyed && h.window_count() == 0
            }));
            let snapshot = mgr.snapshot();
            let entry = token_snapshot(&snapshot, t);
            assert_eq!(entry.status, BorderStatus::Destroyed);
            assert!(entry
                .original_cause
                .as_deref()
                .unwrap_or("")
                .contains("root-native-raw"));
            assert!(entry
                .cleanup_failure
                .as_deref()
                .unwrap_or("")
                .contains("destroy-cleanup-raw"));
            fixture.finish().expect_clean();
        },
    )
    .expect("cleanup diagnostics");

    with_fixture(
        &FixtureObserver::new(),
        cfg_b3(1000, 300, 60_000, 4),
        RunExpectation::Normal,
        |fixture| {
            let h = fixture.fake();
            let mgr = fixture.mgr();
            let r = rect(0, 0, 640, 360);
            let faults = mgr.take_fault_receiver().expect("fault receiver");
            let t = mgr.new_token();
            mgr.prepare(t, r).expect("prepare");
            mgr.show(t).expect("show");
            // S2 的 root+later raw 合并仍 SOURCE ONLY/PENDING；本子例只证明
            // in-flight 探测的晚到 raw 无条件保留，不伪造已有 root。
            let health_gate = Gate::closed();
            h.lock().health_gate = Some(health_gate.clone());
            h.lock().health_result = Some(Err(NativeError("late-raw-after-cancel".into())));
            let health_before = h.count_op_for("health", t);
            h.push_wake(NativeWake::System(SystemEvent::DisplayChange));
            assert!(soon(Duration::from_secs(2), || {
                h.count_op_for("health", t) > health_before
            }));
            mgr.invalidate(t);
            health_gate.open();
            let fault = faults.recv_timeout(Duration::from_secs(2)).expect("late fault");
            assert_eq!(fault.token, t);
            assert!(token_snapshot(&mgr.snapshot(), t)
                .original_cause
                .as_deref()
                .unwrap_or("")
                .contains("late-raw-after-cancel"));
            assert!(soon(Duration::from_secs(2), || {
                mgr.status(t) == BorderStatus::Destroyed
            }));
            fixture.finish().expect_clean();
        },
    )
    .expect("late raw");

    with_fixture(
        &FixtureObserver::new(),
        cfg_b3(1000, 300, 60_000, 4),
        RunExpectation::Normal,
        |fixture| {
            let mgr = fixture.mgr();
            let r = rect(0, 0, 640, 360);
            let a = mgr.new_token();
            let b = mgr.new_token();
            mgr.prepare(a, r).expect("prepare a");
            mgr.show(a).expect("show a");
            mgr.prepare(b, r).expect("prepare b");
            mgr.show(b).expect("show b");
            let snapshot = mgr.snapshot();
            assert_eq!(snapshot.tokens.len(), 2);
            assert!(snapshot
                .tokens
                .windows(2)
                .all(|pair| pair[0].token.0 < pair[1].token.0));
            for entry in &snapshot.tokens {
                assert_source_token(entry.token, &entry.source_token);
            }
            fixture.finish().expect_clean();
        },
    )
    .expect("source token");
}
