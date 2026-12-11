//! 007 范围边框 L2 交互测试（REQ-4/5/6，specs/007 §5；TDD-B2-Windows 线）。
//!
//! 用例（均为 `#[ignore]`，环境缺失记 BLOCKED、绝不静默 skip）：
//! - `it_region_border_excluded_and_nonactivating`（REQ-4/5）：真实边框 + 整屏 WGC 路；
//! - `it_region_border_existing_and_later_routes`（REQ-5/6）：边框显示前已开始/显示后
//!   才开始的 WGC 路（整屏 + 重叠区域）都必须排除边框。
//!
//! 证据链（specs/007 §5「桌面独立观察」要求，不以同一路被排除的捕获自证）：
//! 1. **桌面物理可见性（操作员辅助确认，非自动证明）**：oracle 裁决——GDI
//!    `BitBlt(CAPTUREBLT)` 虽包含 layered 窗口，但**不保证绕过 WDA 排除**，
//!    不能作为物理可见性的权威证据。改为：显示后由操作员目视**物理显示器**，
//!    在控制台限时（120s）输入 `VISIBLE <run-id>`；dispose 后输入 `GONE <run-id>`。
//!    无观察员/stdin EOF/超时 → BLOCKED；显式 `NOT <run-id>` → FAIL。检查点/耗时/
//!    回答全部打印为 ack 日志。建议运行时辅以手机拍照/录像（含夹具与 run-id），
//!    不给生产边框加任何文字。GDI 观测降级为**可选诊断输出**（排除期不作判定）；
//!    边框前的 GDI 图案可见性前置检查仍有效（与排除无关）。
//! 2. **WGC 排除（自动、必需）**：同一物理矩形上，核心管线真实 WGC 路（整屏/区域，
//!    canvas 与物理尺寸 1:1）成品解码多帧，环带像素仍为棋盘图案（无色框/黑框/空洞）；
//! 3. **无激活（自动）**：显示前后 `GetForegroundWindow()` 立即比对（不是只查样式位）；
//!    操作员确认在焦点测量区间**之外**，自有输入前重新锚定前台、输入后再比对；
//! 4. **穿透输入（自动）**：`WindowFromPoint` 命中图案窗口 + 真实 `mouse_event`
//!    点击/拖拽由图案窗口消息回执计数（不是只查 WS_EX_TRANSPARENT）。
//!
//! 运行（需父会话安排安全时段 + **可交互控制台**——测试会短暂在显示器 0 显示图案
//! 窗口与边框、移动/点击真实指针，并要求操作员目视确认；stdin 非交互（EOF）即
//! BLOCKED，绝不把无输入当通过；**当前仅编译验证，禁止擅自执行**）：
//! ```text
//! cargo test -p screen-rec --test region_border_windows -- --ignored --nocapture --test-threads=1
//! ```
//!
//! 说明：
//! - 测试只操作自己创建的 GDI 图案窗口；不抢/不改用户其它窗口，不改全局指针方案；
//! - 显示器物理坐标取 `sr_enum` DEVMODE 地面真值（不写死环境变量）；进程内启用
//!   per-monitor-v2 DPI 感知，几何全程物理像素；
//! - 边框经真实适配器 `WindowsBorderNative`（`region_border` 生产模块内，pub(crate)
//!   即可）+ `RegionBorderManager` 驱动；无任何 fake Win32 后端；
//! - `#[path]` 把生产模块并入本测试 crate 编译：其内 `#[cfg(test)]` 策略测试也会
//!   随本 target 一并编译/运行（纯 std、确定性，互不干扰）；
//! - 依赖仅为既有统一 windows 0.62 features（经 sr-enum/sr-shot/windows-capture 特性
//!   合并可用：Gdi/HiDpi/WindowsAndMessaging/Input_KeyboardAndMouse/LibraryLoader）与
//!   锁定 ffmpeg n8.1；零新增依赖。

#[path = "../src/region_border.rs"]
mod region_border;

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::mpsc;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateSolidBrush, DeleteDC,
    DeleteObject, EndPaint, FillRect, GetDC, GetPixel, ReleaseDC, SelectObject, UpdateWindow,
    CAPTUREBLT, HBITMAP, HDC, HGDIOBJ, PAINTSTRUCT, ROP_CODE, SRCCOPY,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    mouse_event, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetCursorPos,
    GetForegroundWindow, GetMessageW, PostMessageW, PostQuitMessage, RegisterClassW, SetCursorPos,
    ShowWindow, TranslateMessage, WindowFromPoint, MSG, SW_SHOWNOACTIVATE, WINDOW_EX_STYLE,
    WM_CLOSE, WM_ERASEBKGND, WM_LBUTTONDOWN, WM_MOUSEMOVE, WM_PAINT, WNDCLASSW, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_POPUP, WS_VISIBLE,
};

use sr_audio::wasapi::AudioSourceSpec;
use sr_pipeline::naming::OutputContainer;
use sr_pipeline::route::{
    start_routes_with_options_rate_and_container, MultiRouteConfig, RegionRect, RouteError,
    RouteHandle, RouteTarget, VideoCfg, VideoQuality,
};

use region_border::{BorderConfig, PhysicalRect, RegionBorderManager, WindowsBorderNative};

static GATE: Mutex<()> = Mutex::new(());

// ─────────────────────── L2 前置 / BLOCKED（对齐 sr-itests common 语义） ───────────────────────

fn blocked(msg: &str) -> ! {
    panic!("BLOCKED: {msg}（specs/001 §4 / specs/007 §5：L2 环境缺失记 BLOCKED，SKIP 不算通过）")
}

fn require_interactive_session() {
    match std::env::var("SESSIONNAME") {
        Ok(v) if v == "Console" || v.starts_with("RDP-") => {}
        other => blocked(&format!(
            "需要交互式用户会话，当前 SESSIONNAME={other:?}（Session 0/服务会话不合格）"
        )),
    }
}

fn record_os_build() -> String {
    match std::process::Command::new("cmd")
        .args(["/c", "ver"])
        .output()
    {
        Ok(o) => {
            let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
            println!("[env] OS: {s}");
            s
        }
        Err(e) => blocked(&format!("无法读取 OS build（cmd /c ver 失败：{e}）")),
    }
}

fn enable_per_monitor_dpi() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

// ─────────────────────── 锁定工具 / 产物解码（对齐 region_video 既有模式） ───────────────────────

fn ffbin(name: &str) -> PathBuf {
    // 本测试 crate 清单目录 = repo/src-tauri → 锁定工具在 repo/tools（../tools）。
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../tools/ffmpeg/ffmpeg-n8.1-latest-win64-lgpl-8.1/bin")
        .join(name)
        .canonicalize()
        .unwrap_or_else(|e| blocked(&format!("无法定位锁定 n8.1 的 {name}.exe：{e}")));
    if !p.exists() {
        blocked(&format!("锁定 ffmpeg n8.1 构建缺失：{}", p.display()));
    }
    p
}

fn fresh_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sr_007_border_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("创建临时目录");
    d
}

fn ffprobe_csv(path: &Path, args: &[&str]) -> String {
    let out = Command::new(ffbin("ffprobe.exe"))
        .args(["-v", "error"])
        .args(args)
        .arg(path)
        .output()
        .unwrap_or_else(|e| blocked(&format!("无法 spawn ffprobe：{e}")));
    assert!(
        out.status.success(),
        "ffprobe 失败（exit={}，stderr={}）",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn probe_duration(path: &Path) -> f64 {
    ffprobe_csv(
        path,
        &["-show_entries", "format=duration", "-of", "csv=p=0"],
    )
    .parse()
    .ok()
    .filter(|d| *d > 0.0)
    .unwrap_or_else(|| panic!("应能读出成品时长（{}）", path.display()))
}

fn probe_video_stream(path: &Path) -> (u32, u32) {
    let s = ffprobe_csv(
        path,
        &[
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=width,height",
            "-of",
            "csv=p=0",
        ],
    );
    let p: Vec<&str> = s.split(',').collect();
    assert_eq!(p.len(), 2, "视频流 csv 形状（得到 {s:?}）");
    (p[0].parse().expect("width"), p[1].parse().expect("height"))
}

/// 解码指定时间点的一帧 RGB24（锁定 ffmpeg）。
fn decode_video_rgb24(path: &Path, at_secs: f64) -> (u32, u32, Vec<u8>) {
    let (w, h) = probe_video_stream(path);
    let out = Command::new(ffbin("ffmpeg.exe"))
        .args(["-v", "error", "-nostdin", "-ss", &at_secs.to_string(), "-i"])
        .arg(path)
        .args([
            "-frames:v",
            "1",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgb24",
            "pipe:1",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .unwrap_or_else(|e| blocked(&format!("无法解码边框帧：{e}")));
    assert!(out.status.success(), "帧解码失败（exit={}）", out.status);
    assert_eq!(
        out.stdout.len(),
        w as usize * h as usize * 3,
        "RGB24 帧字节数应为 {w}x{h}x3（得到 {}）",
        out.stdout.len()
    );
    (w, h, out.stdout)
}

// ─────────────────────── 显示器地面真值（物理像素，DEVMODE） ───────────────────────

fn monitor0() -> sr_enum::monitors::MonitorEntry {
    let monitors = sr_enum::monitors::list_monitors()
        .unwrap_or_else(|e| blocked(&format!("显示器枚举失败：{e}")));
    let m = monitors
        .into_iter()
        .find(|m| m.index == 0)
        .unwrap_or_else(|| blocked("无显示器（index 0 缺失）"));
    if m.width_px < 1024 || m.height_px < 768 {
        blocked(&format!(
            "显示器 0 物理尺寸不足（{}x{}；边框用例需 ≥1024x768）",
            m.width_px, m.height_px
        ));
    }
    m
}

fn display_key(m: &sr_enum::monitors::MonitorEntry) -> String {
    m.device_path
        .clone()
        .or_else(|| m.gdi_device_name.clone())
        .unwrap_or_else(|| blocked("显示器缺少稳定 device_path/GDI szDevice"))
}

// ─────────────────────── 测试图案窗口（棋盘格 + 输入回执计数；仅操作本测试窗口） ───────────────────────

/// 棋盘格 32px；两色通道距离 ≥190，容忍度 ±55 内不可互混。
const CELL: i32 = 32;
const COL_A: (u8, u8, u8) = (235, 30, 30); // 棋盘 A（红）
const COL_B: (u8, u8, u8) = (30, 40, 235); // 棋盘 B（蓝）
const TOL: i32 = 55;

static CLICKS: AtomicI64 = AtomicI64::new(0);
static DRAG_MOVES: AtomicI64 = AtomicI64::new(0);
static PATTERN_ORIGIN: OnceLock<(i32, i32)> = OnceLock::new();
static PATTERN_CLASS: std::sync::Once = std::sync::Once::new();

fn expected_checker(x: i32, y: i32) -> (u8, u8, u8) {
    let (ox, oy) = PATTERN_ORIGIN.get().copied().unwrap_or((0, 0));
    let parity = ((x - ox) / CELL + (y - oy) / CELL) & 1;
    if parity == 0 {
        COL_A
    } else {
        COL_B
    }
}

fn near(px: (u8, u8, u8), exp: (u8, u8, u8)) -> bool {
    (px.0 as i32 - exp.0 as i32).abs() <= TOL
        && (px.1 as i32 - exp.1 as i32).abs() <= TOL
        && (px.2 as i32 - exp.2 as i32).abs() <= TOL
}

fn is_black(px: (u8, u8, u8)) -> bool {
    px.0 < 20 && px.1 < 20 && px.2 < 20
}

unsafe extern "system" fn pattern_wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc: HDC = BeginPaint(hwnd, &mut ps);
            let mut client = RECT::default();
            let _ = windows::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut client);
            let brush_a = CreateSolidBrush(COLORREF(0x001E_1EEB)); // BGR: COL_A(235,30,30)
            let brush_b = CreateSolidBrush(COLORREF(0x00EB_281E)); // BGR: COL_B(30,40,235)
                                                                   // 客户区坐标是窗口本地（0 起）：棋盘相位按本地格点计算；
                                                                   // expected_checker 用世界坐标减窗口原点，二者一致（不得在此再减原点）。
            let mut cy = client.top;
            while cy < client.bottom {
                let mut cx = client.left;
                while cx < client.right {
                    let parity = (cx / CELL + cy / CELL) & 1;
                    let cell = RECT {
                        left: cx,
                        top: cy,
                        right: (cx + CELL).min(client.right),
                        bottom: (cy + CELL).min(client.bottom),
                    };
                    let _ = FillRect(hdc, &cell, if parity == 0 { brush_a } else { brush_b });
                    cx += CELL;
                }
                cy += CELL;
            }
            let _ = DeleteObject(HGDIOBJ(brush_a.0));
            let _ = DeleteObject(HGDIOBJ(brush_b.0));
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            CLICKS.fetch_add(1, Ordering::SeqCst);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            // MK_LBUTTON == 0x0001：按住左键的移动 = 拖拽回执
            if wp.0 & 0x0001 != 0 {
                DRAG_MOVES.fetch_add(1, Ordering::SeqCst);
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

fn register_pattern_class() {
    PATTERN_CLASS.call_once(|| unsafe {
        let hinst = GetModuleHandleW(None).ok().expect("GetModuleHandleW");
        let class_name = HSTRING::from("SR_007_BORDER_PATTERN_WND");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(pattern_wndproc),
            hInstance: hinst.into(),
            lpszClassName: PCWSTR::from_raw(class_name.as_ptr()),
            ..Default::default()
        };
        let atom = RegisterClassW(&wc);
        assert_ne!(atom, 0, "RegisterClassW 失败");
    });
}

struct PatternWindow {
    hwnd: u64,
    join: Option<std::thread::JoinHandle<()>>,
}

impl Drop for PatternWindow {
    fn drop(&mut self) {
        unsafe {
            let _ = PostMessageW(
                Some(HWND(self.hwnd as usize as *mut _)),
                WM_CLOSE,
                WPARAM(0),
                LPARAM(0),
            );
        }
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

/// 创建棋盘图案窗口（物理像素；NOACTIVATE+TOOLWINDOW：点击不抢前台、无任务栏按钮）。
/// 窗口原点 = `region` 外扩 80px（80 % 32 == 16 → 区域边缘落在棋盘格**中央**，
/// 环带 ±2px 邻域同色，避免 4:2:0 色度渗色误判）。
fn spawn_pattern_window(region: PhysicalRect) -> PatternWindow {
    register_pattern_class();
    let win_x = region.x - 80;
    let win_y = region.y - 80;
    let win_w = region.width + 160;
    let win_h = region.height + 160;
    let _ = PATTERN_ORIGIN.set((win_x, win_y));
    CLICKS.store(0, Ordering::SeqCst);
    DRAG_MOVES.store(0, Ordering::SeqCst);

    let (tx, rx) = mpsc::channel::<u64>();
    let join = std::thread::Builder::new()
        .name("sr-007-border-pattern".into())
        .spawn(move || unsafe {
            let hinst = GetModuleHandleW(None).ok().expect("GetModuleHandleW");
            let class = HSTRING::from("SR_007_BORDER_PATTERN_WND");
            let title = HSTRING::from("SR_007_BORDER_PATTERN");
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0),
                PCWSTR::from_raw(class.as_ptr()),
                PCWSTR::from_raw(title.as_ptr()),
                WS_POPUP | WS_VISIBLE,
                win_x,
                win_y,
                win_w,
                win_h,
                None,
                None,
                Some(hinst.into()),
                None,
            )
            .expect("CreateWindowExW 失败");
            // SW_SHOWNOACTIVATE：显示不激活（前台锚点必须在边框/图案显示前后保持不变）
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            let _ = UpdateWindow(hwnd);
            let _ = tx.send(hwnd.0 as usize as u64);
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        })
        .expect("spawn pattern window 线程");
    let hwnd = rx
        .recv_timeout(Duration::from_secs(5))
        .expect("图案窗口创建超时");
    unsafe {
        let _ = DwmFlush();
    }
    std::thread::sleep(Duration::from_millis(300));
    PatternWindow {
        hwnd,
        join: Some(join),
    }
}

// ─────────────────────── GDI 独立桌面捕获（CAPTUREBLT 含 layered 边框） ───────────────────────

struct GdiSnap {
    screen: HDC,
    mem: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    region: PhysicalRect,
}

impl GdiSnap {
    /// 桌面物理像素（含 layered 窗口）。失败返回 None（BLOCKED 由调用方决定）。
    unsafe fn capture(region: PhysicalRect) -> Option<GdiSnap> {
        let screen = GetDC(None);
        if screen.is_invalid() {
            return None;
        }
        let mem = CreateCompatibleDC(Some(screen));
        if mem.is_invalid() {
            let _ = ReleaseDC(None, screen);
            return None;
        }
        let bmp = CreateCompatibleBitmap(screen, region.width, region.height);
        if bmp.is_invalid() {
            let _ = DeleteDC(mem);
            let _ = ReleaseDC(None, screen);
            return None;
        }
        let old = SelectObject(mem, HGDIOBJ(bmp.0));
        let blit = BitBlt(
            mem,
            0,
            0,
            region.width,
            region.height,
            Some(screen),
            region.x,
            region.y,
            ROP_CODE(SRCCOPY.0 | CAPTUREBLT.0),
        );
        if blit.is_err() {
            let _ = SelectObject(mem, old);
            let _ = DeleteObject(HGDIOBJ(bmp.0));
            let _ = DeleteDC(mem);
            let _ = ReleaseDC(None, screen);
            return None;
        }
        Some(GdiSnap {
            screen,
            mem,
            bmp,
            old,
            region,
        })
    }

    /// 桌面绝对坐标 → RGB。
    fn px(&self, x: i32, y: i32) -> (u8, u8, u8) {
        let c = unsafe { GetPixel(self.mem, x - self.region.x, y - self.region.y) };
        (
            (c.0 & 0xFF) as u8,
            ((c.0 >> 8) & 0xFF) as u8,
            ((c.0 >> 16) & 0xFF) as u8,
        )
    }
}

impl Drop for GdiSnap {
    fn drop(&mut self) {
        unsafe {
            let _ = SelectObject(self.mem, self.old);
            let _ = DeleteObject(HGDIOBJ(self.bmp.0));
            let _ = DeleteDC(self.mem);
            let _ = ReleaseDC(None, self.screen);
        }
    }
}

// ─────────────────────── 采样点与统计 ───────────────────────

/// 边框环带采样点（区域边缘内缩 0..=2px，四边；步进 8）。
fn ring_points(region: PhysicalRect) -> Vec<(i32, i32)> {
    let mut pts = Vec::new();
    let x0 = region.x;
    let y0 = region.y;
    let x1 = region.x + region.width - 1;
    let y1 = region.y + region.height - 1;
    let mut y = y0 + 4;
    while y <= y1 - 4 {
        for d in [0i32, 1, 2] {
            pts.push((x0 + d, y));
            pts.push((x1 - d, y));
        }
        y += 8;
    }
    let mut x = x0 + 4;
    while x <= x1 - 4 {
        for d in [0i32, 1, 2] {
            pts.push((x, y0 + d));
            pts.push((x, y1 - d));
        }
        x += 8;
    }
    pts
}

/// 内部采样网格（内缩 ≥24px；空洞/缺内容检测）。
fn interior_points(region: PhysicalRect) -> Vec<(i32, i32)> {
    let mut pts = Vec::new();
    for gy in 0..7i32 {
        for gx in 0..10i32 {
            let x = region.x + 24 + gx * (region.width - 48) / 10;
            let y = region.y + 24 + gy * (region.height - 48) / 7;
            pts.push((x, y));
        }
    }
    pts
}

#[derive(Default, Debug)]
struct SampleStats {
    checker: usize,
    stripe: usize, // 非棋盘亦非黑（强调色条等）
    black: usize,  // 黑框/空洞
    total: usize,
}

impl SampleStats {
    fn checker_ratio(&self) -> f64 {
        self.checker as f64 / self.total.max(1) as f64
    }
    fn stripe_ratio(&self) -> f64 {
        self.stripe as f64 / self.total.max(1) as f64
    }
    fn black_ratio(&self) -> f64 {
        self.black as f64 / self.total.max(1) as f64
    }
}

fn classify(px: (u8, u8, u8), x: i32, y: i32, stats: &mut SampleStats) {
    stats.total += 1;
    if near(px, expected_checker(x, y)) {
        stats.checker += 1;
    } else if is_black(px) {
        stats.black += 1;
    } else {
        stats.stripe += 1;
    }
}

// ─────────────────────── 核心管线真实路（整屏 / 区域） ───────────────────────

fn start_or_blocked(cfg: MultiRouteConfig) -> RouteHandle {
    match start_routes_with_options_rate_and_container(
        vec![cfg],
        None,
        true,
        48_000,
        OutputContainer::Mkv,
    ) {
        Ok(mut v) => v.remove(0),
        Err(e @ RouteError::EncoderUnavailable)
        | Err(e @ RouteError::ConsentDenied)
        | Err(e @ RouteError::LoopbackUnavailable { .. }) => {
            blocked(&format!("启动环境缺失：{e:?}"))
        }
        Err(e) => panic!("路由启动应成功（得到 {e:?}）"),
    }
}

fn stop_ok(handle: RouteHandle, label: &str) -> sr_pipeline::route::Finalized {
    handle.request_stop();
    handle
        .wait_finalized(Duration::from_secs(240))
        .unwrap_or_else(|e| panic!("{label} 收尾应成功（得到 {e:?}）"))
}

fn monitor_cfg(out: &Path, m: &sr_enum::monitors::MonitorEntry) -> MultiRouteConfig {
    MultiRouteConfig {
        target: RouteTarget::Monitor { index: m.index },
        // canvas 与显示器物理尺寸 1:1（帧内像素 = 桌面物理像素，无缩放）。
        // 管线拒绝零音源区域路（既有 TargetInvalid 语义）：所有路带 System 音轨，
        // 不借测试放松生产行为。
        video: VideoCfg {
            quality: VideoQuality::Hd,
            resolution_cap: sr_pipeline::route::ResolutionCap::Original,
            expected_source: None,
            fps: 30,
            cursor: false,
        },
        audio: vec![AudioSourceSpec::System],
        output_dir: out.to_path_buf(),
    }
}

fn region_route_cfg(
    out: &Path,
    m: &sr_enum::monitors::MonitorEntry,
    region: PhysicalRect,
) -> MultiRouteConfig {
    MultiRouteConfig {
        target: RouteTarget::Region {
            display_device: display_key(m),
            rect: RegionRect {
                x: region.x,
                y: region.y,
                w: region.width as u32,
                h: region.height as u32,
            },
        },
        video: VideoCfg {
            quality: VideoQuality::Hd,
            resolution_cap: sr_pipeline::route::ResolutionCap::Original,
            expected_source: None,
            fps: 30,
            cursor: false,
        },
        audio: vec![AudioSourceSpec::System],
        output_dir: out.to_path_buf(),
    }
}

// ─────────────────────── 成品帧环带断言（WGC 排除证据） ───────────────────────

/// 解码 `at` 帧并断言：环带仍为棋盘（排除成功）；显式拒绝黑框/色条。
/// `origin`：成品帧 (0,0) 对应的桌面物理坐标（整屏路 = 显示器原点；区域路 = 选区原点）。
fn assert_frame_excludes_border(
    path: &Path,
    at: f64,
    origin: (i32, i32),
    expect_size: (u32, u32),
    region: PhysicalRect,
    label: &str,
) {
    let (w, h, rgb) = decode_video_rgb24(path, at);
    assert_eq!(
        (w, h),
        expect_size,
        "{label}：成品尺寸应与物理几何 1:1（{w}x{h}）"
    );
    let px = |x: i32, y: i32| -> (u8, u8, u8) {
        let fx = (x - origin.0) as usize;
        let fy = (y - origin.1) as usize;
        assert!(fx < w as usize && fy < h as usize, "{label}：采样点越界");
        let i = (fy * w as usize + fx) * 3;
        (rgb[i], rgb[i + 1], rgb[i + 2])
    };

    let mut ring = SampleStats::default();
    for (x, y) in ring_points(region) {
        classify(px(x, y), x, y, &mut ring);
    }
    assert!(
        ring.checker_ratio() >= 0.90,
        "{label} @{at:.1}s：REQ-5 环带应为底层棋盘（无色框/黑框/空洞；棋盘 {:.0}%、色条 {:.0}%、黑 {:.0}%）",
        ring.checker_ratio() * 100.0,
        ring.stripe_ratio() * 100.0,
        ring.black_ratio() * 100.0
    );
    assert!(
        ring.black_ratio() <= 0.02,
        "{label} @{at:.1}s：环带不得出现黑框/空洞（黑 {:.0}%）",
        ring.black_ratio() * 100.0
    );

    let mut inner = SampleStats::default();
    for (x, y) in interior_points(region) {
        classify(px(x, y), x, y, &mut inner);
    }
    assert!(
        inner.checker_ratio() >= 0.95,
        "{label} @{at:.1}s：内部图案应完整（棋盘 {:.0}%）",
        inner.checker_ratio() * 100.0
    );
    println!(
        "[border-l2] {label} @{at:.1}s 排除 OK（环带棋盘 {:.0}%）",
        ring.checker_ratio() * 100.0
    );
}

// ─────────────────────── GDI 桌面可见性断言（独立于 WGC） ───────────────────────

fn gdi_stats(region: PhysicalRect, points: &[(i32, i32)]) -> SampleStats {
    let snap = unsafe { GdiSnap::capture(region_inflated(region)) }
        .unwrap_or_else(|| blocked("GDI CAPTUREBLT 桌面捕获失败（无法独立观察边框）"));
    let mut stats = SampleStats::default();
    for (x, y) in points {
        classify(snap.px(*x, *y), *x, *y, &mut stats);
    }
    stats
}

/// GDI 捕获窗口取环带外扩 8px（覆盖环带即可，减少捕获面积）。
fn region_inflated(region: PhysicalRect) -> PhysicalRect {
    PhysicalRect {
        x: region.x - 8,
        y: region.y - 8,
        width: region.width + 16,
        height: region.height + 16,
    }
}

/// 排除期 GDI 观测（oracle 裁决后**仅诊断输出**，不作通过/失败判据）：
/// CAPTUREBLT 可能同样遵守 WDA_EXCLUDEFROMCAPTURE——条纹缺失不代表物理不可见。
fn gdi_border_diagnostic(region: PhysicalRect, checkpoint: &str) {
    match unsafe { GdiSnap::capture(region_inflated(region)) } {
        Some(snap) => {
            let mut ring = SampleStats::default();
            for (x, y) in ring_points(region) {
                classify(snap.px(x, y), x, y, &mut ring);
            }
            println!(
                "[gdi-diag] {checkpoint}：环带 棋盘 {:.0}% / 条纹 {:.0}% / 黑 {:.0}%（仅诊断，不判定）",
                ring.checker_ratio() * 100.0,
                ring.stripe_ratio() * 100.0,
                ring.black_ratio() * 100.0
            );
        }
        None => println!("[gdi-diag] {checkpoint}：GDI 捕获失败（忽略；仅诊断）"),
    }
}

// ─────────────────────── 操作员确认（oracle 裁决：物理可见性需人辅助，非自动证明） ───────────────────────

/// 本次运行的操作员确认标识（进程 pid 保证每次运行新鲜；同一测试内 VISIBLE/GONE 复用）。
fn fresh_run_id(tag: &str) -> String {
    format!("SR007-{}-{tag}", std::process::id())
}

/// 操作员目视物理显示器后在控制台限时确认。判定：
/// - 输入 `<keyword> <run_id>`（逐字匹配，防盲回车/串号）→ 通过；
/// - 输入 `NOT <run_id>`（明确不可见/未消失）→ **FAIL**；
/// - stdin EOF（无交互控制台）/ 超时 → **BLOCKED**（绝不把"没有输入"当通过）；
/// - 其他输入 → BLOCKED（无法解析；重跑本用例）。
/// 检查点名/耗时/回答以 `[operator-ack]` 前缀打印，构成 ack 日志（--nocapture）。
fn operator_ack(checkpoint: &str, run_id: &str, keyword: &str, timeout: Duration) {
    let expected = format!("{keyword} {run_id}");
    let not_expected = format!("NOT {run_id}");
    println!();
    println!("════════════ 操作员目视确认 [{checkpoint}] ════════════");
    println!("请目视物理显示器后，在本控制台逐字输入：");
    println!("    {expected}");
    println!(
        "（不可见/未消失则输入：{not_expected}；{}s 未输入记 BLOCKED）",
        timeout.as_secs()
    );
    let (tx, rx) = mpsc::channel::<Option<String>>();
    std::thread::Builder::new()
        .name("sr-007-operator-ack".into())
        .spawn(move || {
            let mut line = String::new();
            let answer = match std::io::stdin().read_line(&mut line) {
                Ok(0) => None, // EOF：非交互运行
                Ok(_) => Some(line.trim().to_string()),
                Err(_) => None,
            };
            let _ = tx.send(answer);
        })
        .expect("spawn operator-ack reader");
    let started = Instant::now();
    match rx.recv_timeout(timeout) {
        Ok(Some(answer)) => {
            let elapsed = started.elapsed().as_secs_f64();
            println!(
                "[operator-ack] checkpoint={checkpoint:?} run={run_id} elapsed={elapsed:.1}s answer={answer:?}"
            );
            if answer == expected {
                println!("[operator-ack] {checkpoint}：已确认");
            } else if answer == not_expected {
                panic!(
                    "操作员明确回答不可见/未消失（{checkpoint}）：物理可见性 FAIL（run={run_id}）"
                );
            } else {
                blocked(&format!(
                    "操作员回答无法解析（期望 {expected:?} 或 {not_expected:?}，得到 {answer:?}）"
                ));
            }
        }
        Ok(None) => blocked(
            "stdin EOF：无可交互控制台读取操作员确认（运行需父会话安排外部交互控制台；EOF 不算通过）",
        ),
        Err(_) => blocked(&format!(
            "操作员确认超时（{}s 内未收到输入，checkpoint={checkpoint}）",
            timeout.as_secs()
        )),
    }
}

// ─────────────────────── 真实边框（生产适配器，无 fake Win32） ───────────────────────

/// 输入守卫：离开/panic 路径也释放**本测试自持**的左键并恢复指针原位置。
/// 只作用于本测试合成的输入（不注入、不清理其他来源的输入状态）。
struct InputGuard {
    saved: POINT,
    pressed: AtomicBool,
}

impl InputGuard {
    fn new() -> Self {
        let mut saved = POINT::default();
        unsafe {
            assert!(
                GetCursorPos(&mut saved).is_ok(),
                "GetCursorPos 失败（无法保存指针位置）"
            );
        }
        Self {
            saved,
            pressed: AtomicBool::new(false),
        }
    }

    fn press(&self) {
        self.pressed.store(true, Ordering::SeqCst);
    }

    fn release(&self) {
        self.pressed.store(false, Ordering::SeqCst);
    }
}

impl Drop for InputGuard {
    fn drop(&mut self) {
        unsafe {
            if self.pressed.load(Ordering::SeqCst) {
                mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0);
            }
            let _ = SetCursorPos(self.saved.x, self.saved.y);
        }
    }
}

fn spawn_border_manager() -> RegionBorderManager {
    let native = WindowsBorderNative::new(); // 空构造；能力在 prepare 检查
    RegionBorderManager::spawn(native, BorderConfig::default())
        .unwrap_or_else(|e| panic!("RegionBorderManager::spawn 失败：{e:?}"))
}

/// prepare+show（不做 GDI 可见性判定——oracle 裁决后物理可见性由操作员确认）；
/// `Unavailable` 视为「环境能力或生产回归」，交父会话裁决。
fn show_border(mgr: &RegionBorderManager, tok: region_border::BorderToken, region: PhysicalRect) {
    if let Err(e) = mgr.prepare(tok, region) {
        panic!(
            "边框 prepare 被拒（{e:?}）：本机应为支持环境（build≥19041/DWM on/affinity）；\
             若环境确实不支持记 BLOCKED，否则为生产回归"
        );
    }
    mgr.show(tok)
        .unwrap_or_else(|e| panic!("边框 show 失败：{e:?}"));
    unsafe {
        let _ = DwmFlush();
    }
}

fn dispose_border(mgr: &RegionBorderManager, tok: region_border::BorderToken) {
    let d = mgr
        .dispose(tok)
        .unwrap_or_else(|e| panic!("边框 dispose 失败：{e:?}"));
    println!("[border-l2] dispose -> {d:?}");
}

// ─────────────────────── 公共夹具 ───────────────────────

struct Fixture {
    _win: PatternWindow,
    region: PhysicalRect,
    m: sr_enum::monitors::MonitorEntry,
    root: PathBuf,
}

fn setup(tag: &str) -> Fixture {
    enable_per_monitor_dpi();
    let m = monitor0();
    let root = fresh_dir(tag);
    let out = root.join("out");
    std::fs::create_dir_all(&out).expect("out 目录");
    let region = PhysicalRect {
        x: m.x + 160,
        y: m.y + 120,
        width: 640,
        height: 360,
    };
    let win = spawn_pattern_window(region);
    // 前置：图案窗口必须真实可见（否则后续一切证据无效）
    let ring = gdi_stats(region, &ring_points(region));
    if ring.checker_ratio() < 0.95 {
        blocked(&format!(
            "图案窗口在桌面上不可见（环带棋盘 {:.0}%；可能被遮挡或合成未完成）",
            ring.checker_ratio() * 100.0
        ));
    }
    Fixture {
        _win: win,
        region,
        m,
        root,
    }
}

// ─────────────────────── 用例 1：排除 + 无激活（REQ-4/5） ───────────────────────

/// REQ-4/5、§5 指定名称：物理桌面可见性由**操作员目视确认**（oracle 裁决，非自动
/// 证明）；整屏 WGC 路成品多帧自动对照底层棋盘，无色框/黑框/空洞；焦点不变
/// （显示后立即比对；确认在焦点区间外，自有输入前重锚定）；底层真实点击/拖拽
/// 经穿透命中图案窗口（消息回执）。
#[test]
#[ignore = "L2：交互式会话 + 真实 WGC/边框/合成输入 + 操作员目视确认（VISIBLE/GONE <run-id>，需可交互控制台）；需父会话安排安全时段"]
fn it_region_border_excluded_and_nonactivating() {
    let _g = GATE.lock().unwrap_or_else(|e| e.into_inner());
    require_interactive_session();
    let _os = record_os_build();
    let run_id = fresh_run_id("excluded");
    let fx = setup("excluded");
    let input = InputGuard::new(); // panic/离开路径：释放自持左键 + 恢复指针位置

    // 整屏路（先开始录制）
    let handle = start_or_blocked(monitor_cfg(&fx.root.join("out"), &fx.m));
    std::thread::sleep(Duration::from_millis(1500)); // 含边框前帧

    // 前台锚点（无激活判据用真实前台窗口，而非样式位）
    let fg_before = unsafe { GetForegroundWindow() };
    assert!(
        fg_before.0 as usize != 0,
        "需存在前台窗口锚点（当前无前台窗口）"
    );

    // 显示真实边框（真实适配器；affinity 全程保持开启）
    let mgr = spawn_border_manager();
    let tok = mgr.new_token();
    show_border(&mgr, tok, fx.region);

    // 无激活/无前台窃取：显示后**立即**比对（焦点测量区间不含操作员确认）
    let fg_after = unsafe { GetForegroundWindow() };
    assert!(
        fg_after.0 as usize == fg_before.0 as usize,
        "REQ-4：边框显示不得改变前台窗口（显示前后前台 HWND 不同）"
    );

    // 物理可见性：操作员目视确认（在焦点测量区间之外；≤120s；EOF/超时 BLOCKED）
    operator_ack("边框显示", &run_id, "VISIBLE", Duration::from_secs(120));
    gdi_border_diagnostic(fx.region, "显示后（诊断）");

    // 重锚定前台（操作员在控制台输入会改变前台），再进入自有输入测量区间
    let fg_anchor_input = unsafe { GetForegroundWindow() };
    assert!(
        fg_anchor_input.0 as usize != 0,
        "输入前需存在前台窗口锚点（操作员确认后前台为空？）"
    );

    // 穿透：WindowFromPoint 跳过 layered 边框命中图案窗口
    let hit = (fx.region.x + 1, fx.region.y + fx.region.height / 2);
    let hit_hwnd = unsafe { WindowFromPoint(POINT { x: hit.0, y: hit.1 }) };
    assert!(
        hit_hwnd.0 as usize != 0,
        "WindowFromPoint 未命中任何窗口（环境异常）"
    );
    assert_eq!(
        hit_hwnd.0 as usize as u64, fx._win.hwnd,
        "REQ-4：环带上的命中测试应穿透边框落到图案窗口"
    );

    // 真实输入：点击（环带上）→ 图案窗口回执
    unsafe {
        SetCursorPos(hit.0, hit.1).expect("SetCursorPos 失败");
    }
    std::thread::sleep(Duration::from_millis(120));
    let clicks0 = CLICKS.load(Ordering::SeqCst);
    unsafe {
        mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0);
    }
    input.press();
    std::thread::sleep(Duration::from_millis(60));
    unsafe {
        mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0);
    }
    input.release();
    std::thread::sleep(Duration::from_millis(250));
    let clicks1 = CLICKS.load(Ordering::SeqCst);
    assert!(
        clicks1 > clicks0,
        "REQ-4：真实点击必须穿透边框命中图案窗口（回执 {clicks0}→{clicks1}）"
    );

    // 真实输入：拖拽（按住左键移动）→ 图案窗口 WM_MOUSEMOVE 回执
    let drags0 = DRAG_MOVES.load(Ordering::SeqCst);
    unsafe {
        mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0);
        input.press();
        let _ = SetCursorPos(hit.0 + 16, hit.1);
        std::thread::sleep(Duration::from_millis(60));
        let _ = SetCursorPos(hit.0 + 32, hit.1);
        std::thread::sleep(Duration::from_millis(60));
        let _ = SetCursorPos(hit.0 + 48, hit.1);
        std::thread::sleep(Duration::from_millis(60));
        mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0);
        input.release();
    }
    std::thread::sleep(Duration::from_millis(250));
    let drags1 = DRAG_MOVES.load(Ordering::SeqCst);
    assert!(
        drags1 > drags0,
        "REQ-4：真实拖拽必须穿透边框命中图案窗口（回执 {drags0}→{drags1}）"
    );

    // 自有输入后前台仍不变（对比重锚定锚点；图案窗口 NOACTIVATE；边框不承接输入）
    let fg_final = unsafe { GetForegroundWindow() };
    assert!(
        fg_final.0 as usize == fg_anchor_input.0 as usize,
        "REQ-4：穿透点击/拖拽不得改变前台窗口"
    );

    // 边框期间继续录制（多帧证据）
    std::thread::sleep(Duration::from_millis(1500));

    let fin = stop_ok(handle, "整屏路");
    assert!(
        fin.stop_notice.is_none(),
        "整屏路应正常收尾（得到 {:?}）",
        fin.stop_notice
    );
    assert!(fin.final_path.exists(), "成品应存在");
    let dur = probe_duration(&fin.final_path);
    // 受控时序：1.5s 边框前 + show(≤2s) + 输入 ~1.2s + 1.5s 边框期 + 收尾 → 下限 4.5s
    assert!(dur >= 4.5, "录制时长应 ≥4.5s（得到 {dur:.2}）");

    // 边框前对照帧（映射正确性）+ 边框期间多帧（排除证据）。
    // 边框可见时刻上界 = 1.5s 预热 + show 2s 截止 = 3.5s：边框期帧一律取 >3.8s，
    // 不依赖启动快慢；像素断言不变。
    let t_border1 = (dur - 1.5).max(3.8);
    let t_border2 = (dur - 0.6).max(3.9);
    assert_frame_excludes_border(
        &fin.final_path,
        0.8,
        (fx.m.x, fx.m.y),
        (fx.m.width_px, fx.m.height_px),
        fx.region,
        "整屏路·边框前对照",
    );
    assert_frame_excludes_border(
        &fin.final_path,
        t_border1,
        (fx.m.x, fx.m.y),
        (fx.m.width_px, fx.m.height_px),
        fx.region,
        "整屏路·边框期间",
    );
    assert_frame_excludes_border(
        &fin.final_path,
        t_border2,
        (fx.m.x, fx.m.y),
        (fx.m.width_px, fx.m.height_px),
        fx.region,
        "整屏路·边框期间末段",
    );

    // 撤框（REQ-6）：dispose 确认 + 操作员确认物理上已消失（同 run-id）
    dispose_border(&mgr, tok);
    operator_ack("撤框后", &run_id, "GONE", Duration::from_secs(120));
    gdi_border_diagnostic(fx.region, "撤框后（诊断）");
    mgr.shutdown().expect("shutdown");
}

// ─────────────────────── 用例 2：边框前后启动的路（REQ-5/6） ───────────────────────

/// REQ-5/6、§5 指定名称：边框显示**之前**已开始的整屏路与显示**之后**才开始的
/// 重叠区域路，成品真实像素都不得出现边框（色框/黑框/空洞）。物理可见性由操作员
/// 在路 B 启动前、双路期收尾时两次确认（同 run-id），dispose 后确认消失。
#[test]
#[ignore = "L2：交互式会话 + 真实 WGC 双路 + 边框 + 操作员目视确认（VISIBLE/GONE <run-id>，需可交互控制台）；需父会话安排安全时段"]
fn it_region_border_existing_and_later_routes() {
    let _g = GATE.lock().unwrap_or_else(|e| e.into_inner());
    require_interactive_session();
    let _os = record_os_build();
    let run_id = fresh_run_id("routes");
    let fx = setup("routes");
    let out = fx.root.join("out");

    // 路 A：整屏路（边框显示前已开始）
    let monitor_handle = start_or_blocked(monitor_cfg(&out, &fx.m));
    std::thread::sleep(Duration::from_millis(1000));

    // 显示边框（真实适配器；affinity 全程保持开启）+ 操作员确认（路 B 启动前）
    let mgr = spawn_border_manager();
    let tok = mgr.new_token();
    show_border(&mgr, tok, fx.region);
    operator_ack(
        "边框显示（路 B 启动前）",
        &run_id,
        "VISIBLE",
        Duration::from_secs(120),
    );
    gdi_border_diagnostic(fx.region, "显示后（诊断）");

    // 路 B：重叠区域路（边框显示后才开始；选区即边框矩形）
    let region_handle = start_or_blocked(region_route_cfg(&out, &fx.m, fx.region));
    std::thread::sleep(Duration::from_millis(3600));
    operator_ack(
        "双路期收尾（边框须仍可见）",
        &run_id,
        "VISIBLE",
        Duration::from_secs(120),
    );
    gdi_border_diagnostic(fx.region, "双路期收尾（诊断）");

    let fin_a = stop_ok(monitor_handle, "整屏路 A");
    let fin_b = stop_ok(region_handle, "区域路 B");
    assert!(
        fin_a.stop_notice.is_none(),
        "路 A 应正常收尾（{:?}）",
        fin_a.stop_notice
    );
    assert!(
        fin_b.stop_notice.is_none(),
        "路 B 应正常收尾（{:?}）",
        fin_b.stop_notice
    );

    // 受控时序：A = 1.0s 预热 + show(≤2s) + 3.6s 双路期 + 收尾 → 下限 4.6s；
    // 边框可见上界 = 1.0 + 2.0 = 3.0s，A 的边框期帧一律取 >3.6s（不依赖启动快慢）。
    let dur_a = probe_duration(&fin_a.final_path);
    assert!(dur_a >= 4.6, "路 A 时长应 ≥4.6s（得到 {dur_a:.2}）");
    assert_frame_excludes_border(
        &fin_a.final_path,
        (dur_a - 1.6).max(3.6),
        (fx.m.x, fx.m.y),
        (fx.m.width_px, fx.m.height_px),
        fx.region,
        "边框前已开始的整屏路",
    );
    assert_frame_excludes_border(
        &fin_a.final_path,
        (dur_a - 0.5).max(3.7),
        (fx.m.x, fx.m.y),
        (fx.m.width_px, fx.m.height_px),
        fx.region,
        "边框前已开始的整屏路·末段",
    );

    // 路 B（之后开始的重叠区域路）：B 在边框可见之后才启动，其全部帧都是边框期
    let dur_b = probe_duration(&fin_b.final_path);
    assert!(dur_b >= 3.0, "路 B 时长应 ≥3.0s（得到 {dur_b:.2}）");
    assert_frame_excludes_border(
        &fin_b.final_path,
        0.8,
        (fx.region.x, fx.region.y),
        (fx.region.width as u32, fx.region.height as u32),
        fx.region,
        "边框后开始的重叠区域路",
    );
    assert_frame_excludes_border(
        &fin_b.final_path,
        (dur_b - 0.5).max(1.4),
        (fx.region.x, fx.region.y),
        (fx.region.width as u32, fx.region.height as u32),
        fx.region,
        "边框后开始的重叠区域路·末段",
    );

    dispose_border(&mgr, tok);
    operator_ack("撤框后", &run_id, "GONE", Duration::from_secs(120));
    gdi_border_diagnostic(fx.region, "撤框后（诊断）");
    mgr.shutdown().expect("shutdown");
}
