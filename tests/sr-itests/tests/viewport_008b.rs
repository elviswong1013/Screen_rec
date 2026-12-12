//! 008-B 真机 L2 集成测试：Chrome 网页内容区（viewport）像素对齐、窗口移动跟随与缩放停路保留。
//!
//! 运行方式（须在交互式 Default 桌面执行）：
//! ```text
//! .\tools\run-l2-default-desktop.ps1 -Batch V
//! ```

use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use sr_pipeline::route::{
    start_route_with_options, ResolutionCap, RouteConfig, RouteTarget, VideoCfg, VideoQuality,
};
use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, LPARAM, RECT, TRUE, WPARAM};
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindow, GetWindowThreadProcessId, IsWindowVisible, PostMessageW,
    SetWindowPos, SystemParametersInfoW, GW_OWNER, SPI_GETWORKAREA, SWP_NOACTIVATE, SWP_NOSIZE,
    SWP_NOZORDER, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, WM_CLOSE,
};

fn ffbin(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools/ffmpeg/ffmpeg-n8.1-latest-win64-lgpl-8.1/bin")
        .join(name)
        .canonicalize()
        .expect("定位锁定 ffmpeg/ffprobe 失败")
}

fn find_chrome() -> PathBuf {
    for p in [
        r"C:\Program Files\Google\Chrome\Application\chrome.exe",
        r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
    ] {
        let pb = PathBuf::from(p);
        if pb.exists() {
            return pb;
        }
    }
    panic!("BLOCKED: 未找到本机 chrome.exe");
}

fn start_red_page_server() -> (u16, Arc<AtomicBool>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind 127.0.0.1:0");
    let port = listener.local_addr().unwrap().port();
    listener.set_nonblocking(true).unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let stop_bg = Arc::clone(&stop);
    std::thread::spawn(move || {
        let html = "<!doctype html><html><head><meta charset=\"utf-8\"><style>html,body{margin:0;padding:0;width:100%;height:100%;background:#ff0000;overflow:hidden}</style></head><body></body></html>";
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            html.len(),
            html
        );
        while !stop_bg.load(Ordering::Acquire) {
            match listener.accept() {
                Ok((mut s, _)) => {
                    let mut buf = [0u8; 512];
                    let _ = s.read(&mut buf);
                    let _ = s.write_all(resp.as_bytes());
                }
                Err(_) => std::thread::sleep(Duration::from_millis(20)),
            }
        }
    });
    (port, stop)
}

fn find_chrome_hwnd(target_pid: u32) -> Option<u64> {
    struct Ctx {
        pid: u32,
        found: Option<u64>,
    }
    unsafe extern "system" fn cb(hwnd: HWND, lp: LPARAM) -> BOOL {
        let ctx = &mut *(lp.0 as *mut Ctx);
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid != ctx.pid
            || !IsWindowVisible(hwnd).as_bool()
            || GetWindow(hwnd, GW_OWNER)
                .ok()
                .is_some_and(|o| !o.0.is_null())
        {
            return TRUE;
        }
        let mut cls = [0u16; 64];
        let n = GetClassNameW(hwnd, &mut cls);
        if n > 0 && String::from_utf16_lossy(&cls[..n as usize]) == "Chrome_WidgetWin_1" {
            ctx.found = Some(hwnd.0 as usize as u64);
            return BOOL(0);
        }
        TRUE
    }
    let mut ctx = Ctx {
        pid: target_pid,
        found: None,
    };
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut ctx as *mut Ctx as isize));
    }
    ctx.found
}

fn probe_dims(path: &Path) -> (u32, u32) {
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
        .expect("ffprobe");
    assert!(out.status.success(), "ffprobe 失败");
    let s = String::from_utf8_lossy(&out.stdout);
    let mut parts = s.trim().split('x');
    (
        parts.next().unwrap().parse().unwrap(),
        parts.next().unwrap().parse().unwrap(),
    )
}

fn decode_clean(path: &Path) -> bool {
    let out = Command::new(ffbin("ffmpeg.exe"))
        .args(["-v", "error", "-nostdin", "-i"])
        .arg(path)
        .args(["-f", "null", "-"])
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .expect("ffmpeg decode");
    out.status.success() && out.stderr.is_empty()
}

fn assert_frame_pure_red(path: &Path, w: u32, h: u32) {
    let out = Command::new(ffbin("ffmpeg.exe"))
        .args(["-v", "error", "-nostdin", "-ss", "1.0", "-i"])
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
        .expect("decode rgb24");
    assert!(out.status.success());
    let rgb = &out.stdout;
    assert_eq!(rgb.len(), (w * h * 3) as usize);
    let sample = |x: u32, y: u32| -> (u8, u8, u8) {
        let i = ((y * w + x) * 3) as usize;
        (rgb[i], rgb[i + 1], rgb[i + 2])
    };
    let inset = 8.min(w / 4).min(h / 4);
    for (x, y, tag) in [
        (w / 2, h / 2, "中心"),
        (inset, inset, "左上"),
        (w - inset - 1, inset, "右上"),
        (inset, h - inset - 1, "左下"),
        (w - inset - 1, h - inset - 1, "右下"),
    ] {
        let (r, g, b) = sample(x, y);
        assert!(
            r >= 200 && g <= 40 && b <= 40,
            "008-B AC-3/4/5 {tag} ({x},{y}) 应为纯红网页像素（无浏览器栏泄漏），实际 RGB({r},{g},{b})"
        );
    }
}

struct ChromeGuard {
    child: Child,
    hwnd: Option<u64>,
    profile: PathBuf,
}

impl Drop for ChromeGuard {
    fn drop(&mut self) {
        if let Some(h) = self.hwnd {
            unsafe {
                let _ = PostMessageW(
                    Some(HWND(h as usize as *mut core::ffi::c_void)),
                    WM_CLOSE,
                    WPARAM(0),
                    LPARAM(0),
                );
            }
            for _ in 0..20 {
                if self.child.try_wait().ok().flatten().is_some() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(250));
            }
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.profile);
    }
}

#[test]
#[ignore = "L2：真机 Default 桌面 008-B Chrome 网页内容区像素对齐/移动跟随/缩放停路保留"]
fn it_008b_chrome_viewport_pixel_move_and_resize_stop() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let chrome = find_chrome();
    let (port, stop_srv) = start_red_page_server();
    let tag = std::process::id();
    let profile = std::env::temp_dir().join(format!("sr_008b_l2_profile_{tag}"));
    let out_dir = std::env::temp_dir().join(format!("sr_008b_l2_out_{tag}"));
    let _ = std::fs::remove_dir_all(&profile);
    let _ = std::fs::remove_dir_all(&out_dir);
    std::fs::create_dir_all(&profile).unwrap();
    std::fs::create_dir_all(&out_dir).unwrap();

    let child = Command::new(&chrome)
        .args([
            format!("--user-data-dir={}", profile.display()),
            "--no-first-run".into(),
            "--no-default-browser-check".into(),
            format!("http://127.0.0.1:{port}/"),
        ])
        .spawn()
        .expect("启动 Chrome 失败");
    let pid = child.id();
    let mut guard = ChromeGuard {
        child,
        hwnd: None,
        profile: profile.clone(),
    };

    let deadline = Instant::now() + Duration::from_secs(20);
    let (hwnd, geom) = loop {
        assert!(
            Instant::now() < deadline,
            "等待 Chrome 窗口与 UIA Document 超时"
        );
        if let Some(h) = find_chrome_hwnd(pid) {
            guard.hwnd = Some(h);
            if let Ok(g) = sr_enum::viewport::resolve_browser_viewport(h) {
                break (h, g);
            }
        }
        std::thread::sleep(Duration::from_millis(300));
    };

    let mut wa = RECT::default();
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(&mut wa as *mut RECT as *mut core::ffi::c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
    }

    // ── Phase 1：纯红像素对齐 + 窗口移动跟随（AC-3 / AC-4 / AC-5）──
    let h1 = start_route_with_options(
        RouteConfig {
            target: RouteTarget::Viewport { hwnd },
            video: VideoCfg {
                resolution_cap: ResolutionCap::Original,
                expected_source: Some((geom.width, geom.height)),
                fps: 30,
                cursor: false,
                quality: VideoQuality::Hd,
            },
            output_dir: out_dir.clone(),
        },
        false,
    )
    .expect("008-B Phase 1 启动应成功");

    std::thread::sleep(Duration::from_millis(800));
    for (dx, dy) in [(80, 60), (160, 110)] {
        unsafe {
            let _ = SetWindowPos(
                HWND(hwnd as usize as *mut core::ffi::c_void),
                None,
                wa.left + dx,
                wa.top + dy,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOSIZE,
            );
        }
        std::thread::sleep(Duration::from_millis(900));
    }
    h1.request_stop();
    let fin1 = h1
        .wait_finalized(Duration::from_secs(60))
        .expect("Phase 1 收尾成功");
    assert!(
        fin1.stop_notice.is_none(),
        "移动期间不应误停：{:?}",
        fin1.stop_notice
    );
    let (w1, h1_px) = probe_dims(&fin1.final_path);
    assert_eq!((w1, h1_px), (geom.width & !1, geom.height & !1));
    assert!(decode_clean(&fin1.final_path), "Phase 1 MKV 应可干净解码");
    assert_frame_pure_red(&fin1.final_path, w1, h1_px);

    // ── Phase 2：录制中改变窗口尺寸 → E_VIEWPORT_CHANGED 停路并保留有效文件（AC-6）──
    let geom2 =
        sr_enum::viewport::resolve_browser_viewport(hwnd).expect("Phase 2 重新解析 viewport");
    let h2 = start_route_with_options(
        RouteConfig {
            target: RouteTarget::Viewport { hwnd },
            video: VideoCfg {
                resolution_cap: ResolutionCap::Original,
                expected_source: Some((geom2.width, geom2.height)),
                fps: 30,
                cursor: false,
                quality: VideoQuality::Hd,
            },
            output_dir: out_dir.clone(),
        },
        false,
    )
    .expect("008-B Phase 2 启动应成功");

    std::thread::sleep(Duration::from_millis(1200));
    unsafe {
        let _ = SetWindowPos(
            HWND(hwnd as usize as *mut core::ffi::c_void),
            None,
            wa.left + 100,
            wa.top + 80,
            780,
            560,
            SWP_NOACTIVATE | SWP_NOZORDER,
        );
    }
    let fin2 = h2
        .wait_finalized(Duration::from_secs(60))
        .expect("缩放后应优雅停路并保留有效成品");
    let notice = fin2
        .stop_notice
        .expect("缩放后应带 E_VIEWPORT_CHANGED stop_notice");
    assert_eq!(notice.code, "E_VIEWPORT_CHANGED", "stop_notice={notice:?}");
    assert!(
        decode_clean(&fin2.final_path),
        "Phase 2 保留文件应可干净解码"
    );

    stop_srv.store(true, Ordering::Release);
    let _ = std::fs::remove_dir_all(&out_dir);
}
