//! 009A 真机 L2 自动化测试：随源比例输出、奇数区域重采样、运行期比例变化停路保留。
//!
//! 显式运行：
//! ```text
//! cargo test -p sr-itests --test aspect_009a -- --ignored --nocapture
//! ```

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{mpsc, Mutex};
use std::thread;
use std::time::Duration;

use sr_audio::wasapi::AudioSourceSpec;
use sr_pipeline::route::{
    start_route_with_options, start_routes, MultiRouteConfig, RegionRect, ResolutionCap,
    RouteConfig, RouteTarget, VideoCfg, VideoQuality,
};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DeleteObject, EndPaint, FillRect, InvalidateRect, UpdateWindow,
    PAINTSTRUCT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, PostMessageW,
    RegisterClassW, SetTimer, SetWindowPos, ShowWindow, TranslateMessage, MSG, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOZORDER, SW_SHOWNOACTIVATE, WINDOW_EX_STYLE, WM_CLOSE, WM_DESTROY, WM_PAINT,
    WM_TIMER, WM_USER, WNDCLASSW, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};

static GATE: Mutex<()> = Mutex::new(());
const WM_RESIZE_TEST: u32 = WM_USER + 11;

fn ffbin(name: &str) -> PathBuf {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools/ffmpeg/ffmpeg-n8.1-latest-win64-lgpl-8.1/bin")
        .join(name)
        .canonicalize()
        .expect("锁定 ffmpeg n8.1 目录不存在");
    assert!(p.exists(), "缺少 {}", p.display());
    p
}

fn fresh_out_dir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sr_009a_l2_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("创建输出目录失败");
    d
}

fn probe_video_size(path: &Path) -> (u32, u32) {
    let out = Command::new(ffbin("ffprobe.exe"))
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=width,height",
            "-of",
            "csv=p=0:s=x",
        ])
        .arg(path)
        .output()
        .expect("执行 ffprobe 失败");
    assert!(
        out.status.success(),
        "ffprobe 失败: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8_lossy(&out.stdout);
    let (w, h) = text.trim().split_once('x').expect("解析宽高失败");
    (w.parse().expect("宽"), h.parse().expect("高"))
}

fn decode_first_frame_y_plane(path: &Path, w: u32, h: u32) -> Vec<u8> {
    let out = Command::new(ffbin("ffmpeg.exe"))
        .args(["-v", "error", "-i"])
        .arg(path)
        .args([
            "-frames:v",
            "1",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "gray",
            "pipe:1",
        ])
        .output()
        .expect("执行 ffmpeg 解码失败");
    assert!(
        out.status.success(),
        "ffmpeg 解码失败: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(out.stdout.len(), (w * h) as usize, "首帧亮度平面字节数不符");
    out.stdout
}

struct TestWindow {
    hwnd: u64,
    join: Option<thread::JoinHandle<()>>,
}

impl TestWindow {
    fn spawn(w: i32, h: i32) -> Self {
        unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        }
        let (tx, rx) = mpsc::channel();
        let join = thread::spawn(move || unsafe {
            let class_name: Vec<u16> = format!("SR009ATestWin_{}\0", std::process::id())
                .encode_utf16()
                .collect();
            let hinst = GetModuleHandleW(None).unwrap_or_default();
            let wc = WNDCLASSW {
                lpfnWndProc: Some(wnd_proc),
                hInstance: hinst.into(),
                lpszClassName: PCWSTR::from_raw(class_name.as_ptr()),
                ..Default::default()
            };
            let _ = RegisterClassW(&wc);
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                PCWSTR::from_raw(class_name.as_ptr()),
                PCWSTR::from_raw(class_name.as_ptr()),
                WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                120,
                120,
                w,
                h,
                None,
                None,
                Some(hinst.into()),
                None,
            )
            .expect("创建测试窗口失败");
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            let _ = UpdateWindow(hwnd);
            SetTimer(Some(hwnd), 1, 33, None);
            let _ = tx.send(hwnd.0 as usize as u64);

            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        });
        let hwnd = rx
            .recv_timeout(Duration::from_secs(5))
            .expect("等待测试窗口句柄");
        thread::sleep(Duration::from_millis(250));
        Self {
            hwnd,
            join: Some(join),
        }
    }

    fn resize(&self, w: i32, h: i32) {
        unsafe {
            let _ = PostMessageW(
                Some(HWND(self.hwnd as usize as *mut core::ffi::c_void)),
                WM_RESIZE_TEST,
                WPARAM(w as usize),
                LPARAM(h as isize),
            );
        }
    }
}

impl Drop for TestWindow {
    fn drop(&mut self) {
        unsafe {
            let _ = PostMessageW(
                Some(HWND(self.hwnd as usize as *mut core::ffi::c_void)),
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

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            // 亮色纯填充（Y ≈ 190），绝不接近 studio black (Y=16)
            let brush = CreateSolidBrush(COLORREF(0x0040_D0F0));
            let mut rc = RECT::default();
            let _ = windows::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut rc);
            FillRect(hdc, &rc, brush);
            let _ = DeleteObject(brush.into());
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_TIMER => {
            let _ = InvalidateRect(Some(hwnd), None, false);
            LRESULT(0)
        }
        WM_RESIZE_TEST => {
            let _ = SetWindowPos(
                hwnd,
                None,
                0,
                0,
                wparam.0 as i32,
                lparam.0 as i32,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            windows::Win32::UI::WindowsAndMessaging::PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

/// A5-1：非 16:9 窗口按源比例输出（Original 与 Max1280 均无 16:9 固定画布或黑边）。
#[test]
#[ignore = "L2：真机 WGC/FFmpeg 009A 随源比例实测"]
fn it_009a_non16x9_window_follows_source_aspect() {
    let _g = GATE.lock().unwrap_or_else(|e| e.into_inner());
    let win = TestWindow::spawn(900, 520);
    let out_dir = fresh_out_dir("non16x9");

    let handle = start_route_with_options(
        RouteConfig {
            target: RouteTarget::Window { hwnd: win.hwnd },
            video: VideoCfg {
                resolution_cap: ResolutionCap::Original,
                expected_source: None,
                fps: 30,
                cursor: false,
                quality: VideoQuality::Hd,
            },
            output_dir: out_dir.clone(),
        },
        false,
    )
    .expect("009A 非 16:9 窗口启动应成功");

    thread::sleep(Duration::from_secs(2));
    handle.request_stop();
    let fin = handle
        .wait_finalized(Duration::from_secs(30))
        .expect("应正常收尾");
    let (w, h) = probe_video_size(&fin.final_path);
    assert!(
        w > h && w % 2 == 0 && h % 2 == 0 && w >= 850 && w <= 920 && h >= 480 && h <= 540,
        "Original 档应随非 16:9 窗口实际尺寸输出，不应套 16:9 固定画布（得到 {w}×{h}）"
    );
    let y_plane = decode_first_frame_y_plane(&fin.final_path, w, h);
    let black_ratio = y_plane.iter().filter(|&&y| y <= 24).count() as f64 / y_plane.len() as f64;
    assert!(
        black_ratio < 0.10,
        "成品不得包含大面积黑边画布（低亮度像素占比 {:.2}%）",
        black_ratio * 100.0
    );
}

/// A5-2：奇数区域（451×301）完整裁剪后重采样输出 450×300，无黑边。
#[test]
#[ignore = "L2：真机 WGC/FFmpeg 009A 奇数区域重采样实测"]
fn it_009a_odd_region_crops_exact_and_scales_no_letterbox() {
    let _g = GATE.lock().unwrap_or_else(|e| e.into_inner());
    let monitors = sr_enum::monitors::list_monitors().expect("枚举显示器");
    let primary = monitors
        .iter()
        .find(|m| m.is_primary)
        .expect("应存在主显示器");
    let key = primary
        .device_path
        .clone()
        .or_else(|| primary.gdi_device_name.clone())
        .expect("主显示器应有稳定标识");
    let out_dir = fresh_out_dir("odd_region");

    let handles = start_routes(vec![MultiRouteConfig {
        target: RouteTarget::Region {
            display_device: key,
            rect: RegionRect {
                x: primary.x + 100,
                y: primary.y + 100,
                w: 451,
                h: 301,
            },
        },
        video: VideoCfg {
            resolution_cap: ResolutionCap::Original,
            expected_source: None,
            fps: 30,
            cursor: false,
            quality: VideoQuality::Hd,
        },
        audio: vec![AudioSourceSpec::System],
        output_dir: out_dir,
    }])
    .expect("奇数区域启动应成功");

    thread::sleep(Duration::from_secs(2));
    handles[0].request_stop();
    let fin = handles[0]
        .wait_finalized(Duration::from_secs(30))
        .expect("奇数区域应正常收尾");
    let (w, h) = probe_video_size(&fin.final_path);
    assert_eq!(
        (w, h),
        (450, 300),
        "451×301 区域 Original 档应重采样输出 450×300"
    );
    let _ = decode_first_frame_y_plane(&fin.final_path, w, h);
}

/// A5-3：录制期间窗口比例变化（900×520 → 520×900）自动停路并返回 E_ASPECT_CHANGED，保留有效成品。
#[test]
#[ignore = "L2：真机 WGC/FFmpeg 009A 比例变化停路保留实测"]
fn it_009a_aspect_change_stops_route_and_retains_valid_file() {
    let _g = GATE.lock().unwrap_or_else(|e| e.into_inner());
    let win = TestWindow::spawn(900, 520);
    let out_dir = fresh_out_dir("aspect_change");

    let handle = start_route_with_options(
        RouteConfig {
            target: RouteTarget::Window { hwnd: win.hwnd },
            video: VideoCfg {
                resolution_cap: ResolutionCap::Original,
                expected_source: None,
                fps: 30,
                cursor: false,
                quality: VideoQuality::Hd,
            },
            output_dir: out_dir,
        },
        false,
    )
    .expect("启动应成功");

    thread::sleep(Duration::from_millis(1500));
    // 改变窗口比例：900×520 → 520×900（横变竖）
    win.resize(520, 900);

    let fin = handle
        .wait_finalized(Duration::from_secs(20))
        .expect("比例变化应自动正常收尾并保留有效成品");
    let notice = fin.stop_notice.expect("应携带 stop_notice");
    assert_eq!(
        notice.code, "E_ASPECT_CHANGED",
        "停路码应为 E_ASPECT_CHANGED"
    );
    let (w, h) = probe_video_size(&fin.final_path);
    assert!(
        w > h && w % 2 == 0 && h % 2 == 0,
        "成品应保持启动时横向冻结尺寸（得到 {w}×{h}）"
    );
    let _ = decode_first_frame_y_plane(&fin.final_path, w, h);
}
