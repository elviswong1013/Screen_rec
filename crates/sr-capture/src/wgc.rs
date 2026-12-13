//! 单路原生 WGC 捕获（009A：原生 `ContentSize` 首帧权威 + 运行期比例/P2/P3 守卫）。
//!
//! 关键特性：
//! - 每路独立 MTA 线程 + 线程级 `DispatcherQueue` + 独立 `Direct3D11CaptureFramePool::Create`；
//! - 每次取帧先读原生 `frame.ContentSize()`（不依赖纹理 desc）；
//! - 首帧到达即完成 `expected_source` 精确比对、`compute_output_size` 冻结输出尺寸及首帧 NV12 写入；
//! - 运行期守卫：区域父帧校验 → AC-5 比例变化（`E_ASPECT_CHANGED`）→ P2 同比例低于冻结输出
//!   （`E_SOURCE_TOO_SMALL_FOR_FROZEN_OUTPUT`）→ P3 3s/2次/2槽恢复幕次（`E_CAPTURE_RECOVERY_FAILED`）。

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use windows::core::{Interface, HSTRING};
use windows::Foundation::TypedEventHandler;
use windows::Graphics::Capture::{
    Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession,
};
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Graphics::SizeInt32;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Direct3D11::{
    ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D, D3D11_TEXTURE2D_DESC,
};
use windows::Win32::Graphics::Gdi::HMONITOR;
use windows::Win32::System::WinRT::Direct3D11::IDirect3DDxgiInterfaceAccess;
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::Win32::System::WinRT::{
    CreateDispatcherQueueController, DispatcherQueueOptions, RoInitialize, DQTAT_COM_NONE,
    DQTYPE_THREAD_CURRENT, RO_INIT_MULTITHREADED,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, PostThreadMessageW, TranslateMessage, MSG, WM_QUIT,
};
use windows_capture::d3d11::{create_d3d_device, create_direct3d_device, SendDirectX};
use windows_capture::frame::Frame;
use windows_capture::monitor::Monitor;
use windows_capture::window::Window;

use crate::aspect::{
    compute_output_size, is_same_aspect, RecoveryAction, RecoveryEpisode, ResolutionCap,
    REGION_MIN_AXIS, VIDEO_MIN_AXIS,
};
use crate::converter::SourceAspectConverter;
use crate::pacer::{FrameAction, FramePacer};
use crate::region::{validate_region_frame, CaptureLossLatch, RegionCrop};

/// WGC SystemRelativeTime 为 TimeSpan（100ns 单位，QPC 域）。
pub const WGC_TICKS_PER_SEC: i64 = 10_000_000;

/// Windows 11 系统 WGC 黄色边框偏好（默认 true；false 时调用 `SetIsBorderRequired(false)`，旧系统安全忽略）。
static WGC_BORDER_REQUIRED: AtomicBool = AtomicBool::new(true);

pub fn set_border_required(required: bool) {
    WGC_BORDER_REQUIRED.store(required, Ordering::Release);
}

pub fn border_required() -> bool {
    WGC_BORDER_REQUIRED.load(Ordering::Acquire)
}

/// 会话启动错误（产品层映射：ConsentDenied→E_CONSENT_DENIED；TargetInvalid→E_TARGET_LOST 等）。
#[derive(Clone, Debug)]
pub enum StreamStartError {
    /// 目标不存在/无效（HWND 失效、显示器索引越界）。
    TargetInvalid { detail: String },
    /// WGC 授权被拒（E_ACCESSDENIED）。
    ConsentDenied,
    /// AC-3：启动首帧实测源尺寸与预览期不一致（返回实际观测值，零文件拒绝）。
    SourceSizeMismatch {
        expected: (u32, u32),
        actual: (u32, u32),
    },
    /// AC-4 / P1：源尺寸或量化输出尺寸不满足要求。
    AspectUnsupported { detail: String },
    /// 首帧等待超时。
    FirstFrameTimeout,
    /// 其它启动失败。
    Failed { detail: String },
}

/// 冻结后的首帧权威几何（源尺寸与最终偶数输出尺寸）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrozenGeometry {
    pub source_w: u32,
    pub source_h: u32,
    pub output_w: u32,
    pub output_h: u32,
}

/// 运行期捕获停路首因（供管线 worker 映射为 StopNotice；首因生效）。
#[derive(Clone, Debug, Default)]
pub struct CaptureStopCause {
    inner: Arc<Mutex<Option<(&'static str, String)>>>,
}

impl CaptureStopCause {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn latch(&self, code: &'static str, detail: impl Into<String>) {
        let mut guard = self.inner.lock().expect("capture stop cause 锁");
        if guard.is_none() {
            *guard = Some((code, detail.into()));
        }
    }

    pub fn get(&self) -> Option<(&'static str, String)> {
        self.inner.lock().expect("capture stop cause 锁").clone()
    }
}

/// 最近 NV12 帧槽（回调线程写、CFR 发送线程读；单槽最新值语义）。
#[derive(Debug)]
pub struct LatestFrame {
    inner: Mutex<Option<Arc<Vec<u8>>>>,
}

impl LatestFrame {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            inner: Mutex::new(None),
        })
    }

    pub fn set(&self, nv12: &[u8]) {
        *self.inner.lock().expect("最近帧锁") = Some(Arc::new(nv12.to_vec()));
    }

    pub fn get(&self) -> Option<Arc<Vec<u8>>> {
        self.inner.lock().expect("最近帧锁").clone()
    }
}

/// 区域/网页内容区捕获配置（帧内精确奇数裁剪 + 失效闩锁）。
#[derive(Clone, Debug)]
pub struct RegionCapture {
    pub crop: RegionCrop,
    pub full_width: u32,
    pub full_height: u32,
    pub loss: CaptureLossLatch,
    /// true = 008-B 网页内容区（失效码 `E_VIEWPORT_CHANGED`）；false = 桌面区域（`E_TARGET_LOST`）。
    pub viewport_mode: bool,
}

/// 单路流启动选项（窗口/显示器/区域/网页内容区共用）。
#[derive(Clone)]
pub struct StreamOptions {
    pub cap: ResolutionCap,
    pub fps: u32,
    pub cursor: bool,
    pub expected_source: Option<(u32, u32)>,
    pub latest: Arc<LatestFrame>,
    pub stop_cause: CaptureStopCause,
    pub region: Option<RegionCapture>,
    /// 008-B 可选运行期布局守卫（约每 500ms 执行一次；返回 Err 即停路保留）。
    pub runtime_guard: Option<Arc<dyn Fn() -> Result<(), String> + Send + Sync>>,
}

/// 原生 WGC 会话控制句柄（支持等待首帧权威、查询结束、协作停止与 join）。
pub struct StreamControl {
    thread_id: u32,
    finished: Arc<AtomicBool>,
    ready_rx: Mutex<Option<mpsc::Receiver<Result<FrozenGeometry, StreamStartError>>>>,
    frozen: Mutex<Option<FrozenGeometry>>,
    join: Option<JoinHandle<()>>,
}

impl StreamControl {
    pub fn is_finished(&self) -> bool {
        self.finished.load(Ordering::Acquire)
    }

    /// 等待首个可用原生帧并获取冻结几何（AC-3 首帧权威屏障）。
    pub fn wait_first_frame(&self, timeout: Duration) -> Result<FrozenGeometry, StreamStartError> {
        if let Some(geom) = *self.frozen.lock().expect("frozen geom 锁") {
            return Ok(geom);
        }
        let rx = self
            .ready_rx
            .lock()
            .expect("ready rx 锁")
            .take()
            .ok_or(StreamStartError::FirstFrameTimeout)?;
        match rx.recv_timeout(timeout) {
            Ok(Ok(geom)) => {
                *self.frozen.lock().expect("frozen geom 锁") = Some(geom);
                Ok(geom)
            }
            Ok(Err(e)) => Err(e),
            Err(mpsc::RecvTimeoutError::Timeout) => Err(StreamStartError::FirstFrameTimeout),
            Err(mpsc::RecvTimeoutError::Disconnected) => Err(StreamStartError::Failed {
                detail: "WGC 捕获线程在首帧前意外退出".into(),
            }),
        }
    }

    /// 请求停止消息泵并 join 捕获线程。
    pub fn stop(mut self) -> Result<(), String> {
        self.post_quit();
        if let Some(handle) = self.join.take() {
            handle
                .join()
                .map_err(|_| "WGC 捕获线程 panic".to_string())?;
        }
        Ok(())
    }

    fn post_quit(&self) {
        if self.thread_id != 0 {
            unsafe {
                let _ = PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0));
            }
        }
    }
}

impl Drop for StreamControl {
    fn drop(&mut self) {
        self.post_quit();
        if let Some(handle) = self.join.take() {
            let _ = handle.join();
        }
    }
}

/// 启动窗口捕获流（调用方随后通过 `wait_first_frame` 获取权威冻结尺寸）。
pub fn start_window_stream(
    hwnd: u64,
    opts: StreamOptions,
) -> Result<StreamControl, StreamStartError> {
    if hwnd == 0 {
        return Err(StreamStartError::TargetInvalid {
            detail: "hwnd=0".into(),
        });
    }
    let window = Window::from_raw_hwnd(hwnd as usize as *mut core::ffi::c_void);
    if !window.is_valid() {
        return Err(StreamStartError::TargetInvalid {
            detail: format!("hwnd={hwnd:#x} 无效（IsWindow=false）"),
        });
    }
    spawn_native_stream(
        move || {
            let interop =
                windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()
                    .map_err(|e| map_winrt_err("factory(window)", e))?;
            unsafe { interop.CreateForWindow(HWND(hwnd as usize as *mut core::ffi::c_void)) }
                .map_err(|_| StreamStartError::TargetInvalid {
                    detail: format!("hwnd={hwnd:#x} 创建 WGC 捕获项失败"),
                })
        },
        opts,
    )
}

/// 009B P4：经物理绑定证明的 `HMONITOR` 直接启动显示器捕获流（不靠序数猜测）。
pub fn start_monitor_stream_hmonitor(
    hmonitor: isize,
    opts: StreamOptions,
) -> Result<StreamControl, StreamStartError> {
    if hmonitor == 0 {
        return Err(StreamStartError::TargetInvalid {
            detail: "hmonitor=0（缺少物理显示器绑定证明）".into(),
        });
    }
    spawn_native_stream(
        move || {
            let interop =
                windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()
                    .map_err(|e| map_winrt_err("factory(monitor)", e))?;
            unsafe { interop.CreateForMonitor(HMONITOR(hmonitor as *mut core::ffi::c_void)) }
                .map_err(|_| StreamStartError::TargetInvalid {
                    detail: format!("hmonitor={hmonitor:#x} 创建 WGC 捕获项失败"),
                })
        },
        opts,
    )
}

/// 启动显示器捕获流（能力探测用；录制启动应使用 [`start_monitor_stream_hmonitor`]）。
pub fn start_monitor_stream(
    index: u32,
    opts: StreamOptions,
) -> Result<StreamControl, StreamStartError> {
    let monitor =
        Monitor::from_index(index as usize + 1).map_err(|e| StreamStartError::TargetInvalid {
            detail: format!("显示器 index={index} 不存在: {e}"),
        })?;
    start_monitor_stream_hmonitor(monitor.as_raw_hmonitor() as isize, opts)
}

/// 009B P4：经物理绑定证明的 `HMONITOR` 直接启动区域捕获流（精确奇数裁剪 → 按档位重采样）。
pub fn start_region_stream_hmonitor(
    hmonitor: isize,
    full_width: u32,
    full_height: u32,
    crop: RegionCrop,
    mut opts: StreamOptions,
    loss: CaptureLossLatch,
) -> Result<StreamControl, StreamStartError> {
    if hmonitor == 0 {
        return Err(StreamStartError::TargetInvalid {
            detail: "hmonitor=0（缺少区域父显示器绑定证明）".into(),
        });
    }
    if full_width < 2 || full_height < 2 {
        return Err(StreamStartError::TargetInvalid {
            detail: format!("显示器尺寸无效：{full_width}×{full_height}"),
        });
    }
    if let Err(e) = crop.validate_for_frame(full_width, full_height) {
        return Err(StreamStartError::TargetInvalid { detail: e });
    }
    // 区域物理选区本身满足 P1 ≥ 64 且在当前档位下输出 ≥ 64。
    if let Err(e) = compute_output_size(crop.width(), crop.height(), opts.cap, REGION_MIN_AXIS) {
        return Err(StreamStartError::AspectUnsupported {
            detail: e.to_string(),
        });
    }
    opts.region = Some(RegionCapture {
        crop,
        full_width,
        full_height,
        loss,
        viewport_mode: false,
    });
    start_monitor_stream_hmonitor(hmonitor, opts)
}

/// 008-B：基于窗口 WGC 流按窗口相对物理裁剪启动网页内容区捕获（窗口移动自动跟随，缩放/布局变化停路保留）。
pub fn start_viewport_stream(
    hwnd: u64,
    full_width: u32,
    full_height: u32,
    crop: RegionCrop,
    mut opts: StreamOptions,
    loss: CaptureLossLatch,
) -> Result<StreamControl, StreamStartError> {
    if full_width < 2 || full_height < 2 {
        return Err(StreamStartError::TargetInvalid {
            detail: format!("窗口尺寸无效：{full_width}×{full_height}"),
        });
    }
    if let Err(e) = crop.validate_for_frame(full_width, full_height) {
        return Err(StreamStartError::TargetInvalid { detail: e });
    }
    if let Err(e) = compute_output_size(crop.width(), crop.height(), opts.cap, REGION_MIN_AXIS) {
        return Err(StreamStartError::AspectUnsupported {
            detail: e.to_string(),
        });
    }
    opts.region = Some(RegionCapture {
        crop,
        full_width,
        full_height,
        loss,
        viewport_mode: true,
    });
    start_window_stream(hwnd, opts)
}

/// 进程级 MTA 保活（一次性 `CoIncrementMTAUsage`，永不递减；防 windows-rs FactoryCache AV）。
fn keep_alive_process_mta() {
    static ONCE: std::sync::OnceLock<()> = std::sync::OnceLock::new();
    ONCE.get_or_init(|| {
        let mut cookie: *mut core::ffi::c_void = core::ptr::null_mut();
        unsafe {
            let _ = co_increment_mta_usage(&mut cookie);
        }
    });
}

#[link(name = "combase", kind = "raw-dylib")]
extern "system" {
    #[link_name = "CoIncrementMTAUsage"]
    fn co_increment_mta_usage(cookie: *mut *mut core::ffi::c_void) -> i32;
}

/// 帧回调共享状态（单线程回调持有 Mutex，结构极简）。
struct PumpState {
    d3d_device: ID3D11Device,
    d3d_context: ID3D11DeviceContext,
    direct3d_device: SendDirectX<windows::Graphics::DirectX::Direct3D11::IDirect3DDevice>,
    pool_size: SizeInt32,
    pacer: FramePacer,
    opts: StreamOptions,
    frozen: Option<FrozenGeometry>,
    converter: Option<SourceAspectConverter>,
    scratch: Vec<u8>,
    recovery: Option<RecoveryEpisode>,
    ready_tx: Option<mpsc::Sender<Result<FrozenGeometry, StreamStartError>>>,
    last_guard_check: Instant,
    thread_id: u32,
    stopped: bool,
}

impl PumpState {
    fn signal_quit(&mut self) {
        if !self.stopped {
            self.stopped = true;
            unsafe {
                let _ = PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0));
            }
        }
    }

    fn fail_first_frame(&mut self, err: StreamStartError) {
        if let Some(tx) = self.ready_tx.take() {
            let _ = tx.send(Err(err));
        }
        self.signal_quit();
    }

    fn latch_and_stop(&mut self, code: &'static str, detail: String) {
        self.opts.stop_cause.latch(code, detail.clone());
        if let Some(region) = &self.opts.region {
            region.loss.latch(detail);
        }
        self.signal_quit();
    }

    fn handle_frame(&mut self, pool: &Direct3D11CaptureFramePool) {
        if self.stopped {
            return;
        }
        let frame = match pool.TryGetNextFrame() {
            Ok(f) => f,
            Err(_) => return,
        };
        let content_size = match frame.ContentSize() {
            Ok(sz) => sz,
            Err(_) => return,
        };
        if content_size.Width <= 0 || content_size.Height <= 0 {
            return; // 最小化/占位帧跳过
        }
        let cw = content_size.Width as u32;
        let ch = content_size.Height as u32;

        // 若帧池尺寸与原生 ContentSize 不一致：先判首帧/区域/比例/P2，再按 P3 决定是否 Recreate。
        let needs_recreate = content_size.Width != self.pool_size.Width
            || content_size.Height != self.pool_size.Height;

        if self.frozen.is_none() {
            if needs_recreate {
                if pool
                    .Recreate(
                        &self.direct3d_device.0,
                        DirectXPixelFormat::B8G8R8A8UIntNormalized,
                        2,
                        content_size,
                    )
                    .is_ok()
                {
                    self.pool_size = content_size;
                }
                return; // 等下一帧与新池尺寸一致后读取首帧
            }
            // ── 首帧权威校验与几何冻结（AC-3 / AC-4 / P1）──
            let (src_w, src_h, min_axis) = if let Some(region) = &self.opts.region {
                if let Err(reason) = validate_region_frame(
                    &region.crop,
                    region.full_width,
                    region.full_height,
                    cw,
                    ch,
                ) {
                    self.fail_first_frame(StreamStartError::TargetInvalid { detail: reason });
                    return;
                }
                (region.crop.width(), region.crop.height(), REGION_MIN_AXIS)
            } else {
                (cw, ch, VIDEO_MIN_AXIS)
            };

            if let Some(expected) = self.opts.expected_source {
                if (src_w, src_h) != expected {
                    self.fail_first_frame(StreamStartError::SourceSizeMismatch {
                        expected,
                        actual: (src_w, src_h),
                    });
                    return;
                }
            }

            let (out_w, out_h) = match compute_output_size(src_w, src_h, self.opts.cap, min_axis) {
                Ok(sz) => sz,
                Err(e) => {
                    self.fail_first_frame(StreamStartError::AspectUnsupported {
                        detail: e.to_string(),
                    });
                    return;
                }
            };

            let mut conv = SourceAspectConverter::new(out_w, out_h);
            let mut scratch = std::mem::take(&mut self.scratch);
            let ok = self.readback_and_publish(frame, &mut conv, &mut scratch);
            self.scratch = scratch;
            if !ok {
                return; // 首帧读图偶发失败，等下一帧
            }
            let geom = FrozenGeometry {
                source_w: src_w,
                source_h: src_h,
                output_w: out_w,
                output_h: out_h,
            };
            self.frozen = Some(geom);
            self.converter = Some(conv);
            if let Some(tx) = self.ready_tx.take() {
                let _ = tx.send(Ok(geom));
            }
            return;
        }

        // ── 运行期帧处理（已冻结输出尺寸）──
        let geom = self.frozen.expect("frozen 必然存在");
        if let Some(region) = &self.opts.region {
            if let Err(reason) =
                validate_region_frame(&region.crop, region.full_width, region.full_height, cw, ch)
            {
                let code = if region.viewport_mode {
                    "E_VIEWPORT_CHANGED"
                } else {
                    "E_TARGET_LOST"
                };
                self.latch_and_stop(code, reason);
                return;
            }
            if let Some(guard) = &self.opts.runtime_guard {
                let now = Instant::now();
                if now.duration_since(self.last_guard_check) >= Duration::from_millis(500) {
                    self.last_guard_check = now;
                    if let Err(reason) = guard() {
                        self.latch_and_stop("E_VIEWPORT_CHANGED", reason);
                        return;
                    }
                }
            }
        } else {
            // AC-5：源比例变化 → 停该路保留有效内容
            if !is_same_aspect(cw, ch, geom.output_w, geom.output_h) {
                self.latch_and_stop(
                    "E_ASPECT_CHANGED",
                    format!(
                        "录制源比例已变化（当前 {cw}×{ch}，冻结输出 {}×{}），已停止该路并保留已录内容",
                        geom.output_w, geom.output_h
                    ),
                );
                return;
            }
            // P2：同比例但任一轴低于冻结输出 → 停该路保留
            if cw < geom.output_w || ch < geom.output_h {
                self.latch_and_stop(
                    "E_SOURCE_TOO_SMALL_FOR_FROZEN_OUTPUT",
                    format!(
                        "录制源缩小至 {cw}×{ch}，低于冻结输出 {}×{}，已停止该路并保留已录内容",
                        geom.output_w, geom.output_h
                    ),
                );
                return;
            }
            // P3：合法同比例尺寸变化 → 3s / 2 次 Recreate / 2 候选槽恢复幕次
            let now = Instant::now();
            if needs_recreate {
                let action = match self.recovery.as_mut() {
                    Some(ep) => ep.on_resize_needed(now, (cw, ch)),
                    None => {
                        self.recovery = Some(RecoveryEpisode::start(now, (cw, ch)));
                        RecoveryAction::Recreate
                    }
                };
                match action {
                    RecoveryAction::Recreate => {
                        if let Err(e) = pool.Recreate(
                            &self.direct3d_device.0,
                            DirectXPixelFormat::B8G8R8A8UIntNormalized,
                            2,
                            content_size,
                        ) {
                            self.latch_and_stop(
                                "E_CAPTURE_RECOVERY_FAILED",
                                format!("同比例捕获池重建失败：{e}"),
                            );
                            return;
                        }
                        self.pool_size = content_size;
                        return;
                    }
                    RecoveryAction::WaitExistingSlot => return,
                    RecoveryAction::Fail(reason) => {
                        self.latch_and_stop("E_CAPTURE_RECOVERY_FAILED", reason.to_string());
                        return;
                    }
                }
            }
            if let Some(ep) = &self.recovery {
                if ep.is_expired(now) {
                    self.latch_and_stop(
                        "E_CAPTURE_RECOVERY_FAILED",
                        "同比例捕获恢复超时（3s）".to_string(),
                    );
                    return;
                }
            }
        }

        // 源时间戳槽节奏（REQ-10）
        let ts = frame.SystemRelativeTime().map(|t| t.Duration).unwrap_or(0);
        if !matches!(self.pacer.on_frame(ts), FrameAction::Write { .. }) {
            return;
        }

        let mut conv = self.converter.take().expect("converter 必然存在");
        let mut scratch = std::mem::take(&mut self.scratch);
        let ok = self.readback_and_publish(frame, &mut conv, &mut scratch);
        self.scratch = scratch;
        self.converter = Some(conv);

        if ok {
            let now = Instant::now();
            if let Some(ep) = &self.recovery {
                if ep.on_readable_success(now, (cw, ch)) {
                    self.recovery = None;
                } else if ep.is_expired(now) {
                    self.latch_and_stop(
                        "E_CAPTURE_RECOVERY_FAILED",
                        "同比例捕获恢复超时（3s）".to_string(),
                    );
                }
            }
        }
    }

    fn readback_and_publish(
        &self,
        wgc_frame: windows::Graphics::Capture::Direct3D11CaptureFrame,
        conv: &mut SourceAspectConverter,
        scratch: &mut Vec<u8>,
    ) -> bool {
        let surface = match wgc_frame.Surface() {
            Ok(s) => s,
            Err(_) => return false,
        };
        let access: IDirect3DDxgiInterfaceAccess = match surface.cast() {
            Ok(a) => a,
            Err(_) => return false,
        };
        let texture: ID3D11Texture2D = match unsafe { access.GetInterface() } {
            Ok(t) => t,
            Err(_) => return false,
        };
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        unsafe {
            texture.GetDesc(&mut desc);
        }
        let mut wrapped = Frame::new(
            wgc_frame,
            &self.d3d_device,
            surface,
            texture,
            &self.d3d_context,
            desc,
            windows_capture::settings::ColorFormat::Bgra8,
            None,
        );
        if let Some(region) = &self.opts.region {
            let buf = match wrapped.buffer_crop(
                region.crop.start_x,
                region.crop.start_y,
                region.crop.end_x,
                region.crop.end_y,
            ) {
                Ok(b) => b,
                Err(_) => return false,
            };
            let (w, h) = (buf.width(), buf.height());
            let compact = buf.as_nopadding_buffer(scratch);
            let nv12 = conv.convert(compact, w, h);
            self.opts.latest.set(nv12);
        } else {
            let buf = match wrapped.buffer() {
                Ok(b) => b,
                Err(_) => return false,
            };
            let (w, h) = (buf.width(), buf.height());
            let compact = buf.as_nopadding_buffer(scratch);
            let nv12 = conv.convert(compact, w, h);
            self.opts.latest.set(nv12);
        }
        true
    }
}

fn spawn_native_stream(
    make_item: impl FnOnce() -> Result<GraphicsCaptureItem, StreamStartError> + Send + 'static,
    opts: StreamOptions,
) -> Result<StreamControl, StreamStartError> {
    keep_alive_process_mta();
    let (init_tx, init_rx) = mpsc::channel::<Result<u32, StreamStartError>>();
    let (ready_tx, ready_rx) = mpsc::channel::<Result<FrozenGeometry, StreamStartError>>();
    let finished = Arc::new(AtomicBool::new(false));
    let finished_clone = Arc::clone(&finished);

    let join = thread::Builder::new()
        .name("sr-wgc-native".into())
        .spawn(move || {
            let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
            let _dq_controller = unsafe {
                CreateDispatcherQueueController(DispatcherQueueOptions {
                    dwSize: std::mem::size_of::<DispatcherQueueOptions>() as u32,
                    threadType: DQTYPE_THREAD_CURRENT,
                    apartmentType: DQTAT_COM_NONE,
                })
            };
            let thread_id = unsafe { windows::Win32::System::Threading::GetCurrentThreadId() };

            let setup = (|| -> Result<(GraphicsCaptureItem, Direct3D11CaptureFramePool, GraphicsCaptureSession, Arc<Mutex<PumpState>>), StreamStartError> {
                let item = make_item()?;
                let init_size = item.Size().map_err(|e| map_winrt_err("item.Size", e))?;
                let pool_size = SizeInt32 {
                    Width: init_size.Width.max(2),
                    Height: init_size.Height.max(2),
                };
                let (d3d_device, d3d_context) = create_d3d_device().map_err(|e| StreamStartError::Failed {
                    detail: format!("创建 D3D11 设备失败：{e}"),
                })?;
                let direct3d_device = create_direct3d_device(&d3d_device).map_err(|e| StreamStartError::Failed {
                    detail: format!("创建 WinRT Direct3D 设备失败：{e}"),
                })?;
                let pool = Direct3D11CaptureFramePool::Create(
                    &direct3d_device,
                    DirectXPixelFormat::B8G8R8A8UIntNormalized,
                    2,
                    pool_size,
                )
                .map_err(|e| map_winrt_err("FramePool::Create", e))?;
                let session = pool
                    .CreateCaptureSession(&item)
                    .map_err(|e| map_winrt_err("CreateCaptureSession", e))?;
                let _ = session.SetIsCursorCaptureEnabled(opts.cursor);
                let _ = session.SetIsBorderRequired(border_required());

                let pump = Arc::new(Mutex::new(PumpState {
                    d3d_device,
                    d3d_context,
                    direct3d_device: SendDirectX::new(direct3d_device),
                    pool_size,
                    pacer: FramePacer::new(opts.fps, WGC_TICKS_PER_SEC),
                    opts,
                    frozen: None,
                    converter: None,
                    scratch: Vec::new(),
                    recovery: None,
                    ready_tx: Some(ready_tx),
                    last_guard_check: Instant::now(),
                    thread_id,
                    stopped: false,
                }));

                let pump_frame = Arc::clone(&pump);
                pool.FrameArrived(&TypedEventHandler::<Direct3D11CaptureFramePool, _>::new(
                    move |sender, _| {
                        if let Some(pool) = sender.as_ref() {
                            if let Ok(mut st) = pump_frame.lock() {
                                st.handle_frame(pool);
                            }
                        }
                        Ok(())
                    },
                ))
                .map_err(|e| map_winrt_err("pool.FrameArrived", e))?;

                let pump_closed = Arc::clone(&pump);
                item.Closed(&TypedEventHandler::<GraphicsCaptureItem, _>::new(
                    move |_, _| {
                        if let Ok(mut st) = pump_closed.lock() {
                            st.latch_and_stop(
                                "E_TARGET_LOST",
                                "WGC 捕获项已关闭（窗口/显示器已失效）".to_string(),
                            );
                        }
                        Ok(())
                    },
                ))
                .map_err(|e| map_winrt_err("item.Closed", e))?;

                session
                    .StartCapture()
                    .map_err(|e| map_winrt_err("session.StartCapture", e))?;
                Ok((item, pool, session, pump))
            })();

            let (_item, pool, session, _pump) = match setup {
                Ok(v) => {
                    let _ = init_tx.send(Ok(thread_id));
                    v
                }
                Err(e) => {
                    let _ = init_tx.send(Err(e));
                    finished_clone.store(true, Ordering::Release);
                    return;
                }
            };

            let mut msg = MSG::default();
            unsafe {
                while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            let _ = session.Close();
            let _ = pool.Close();
            finished_clone.store(true, Ordering::Release);
        })
        .map_err(|e| StreamStartError::Failed {
            detail: format!("WGC 线程启动失败：{e}"),
        })?;

    let thread_id = init_rx.recv().map_err(|_| StreamStartError::Failed {
        detail: "WGC 初始化通道异常断开".into(),
    })??;

    Ok(StreamControl {
        thread_id,
        finished,
        ready_rx: Mutex::new(Some(ready_rx)),
        frozen: Mutex::new(None),
        join: Some(join),
    })
}

fn map_winrt_err(step: &str, e: windows::core::Error) -> StreamStartError {
    let text = e.to_string();
    let code = e.code().0 as u32;
    if code == 0x8007_0005 || text.contains("0x80070005") || text.contains("ACCESSDENIED") {
        StreamStartError::ConsentDenied
    } else {
        StreamStartError::Failed {
            detail: format!(
                "WGC {step} 调用失败 ({}): {text}",
                HSTRING::from(format!("{code:#x}"))
            ),
        }
    }
}
