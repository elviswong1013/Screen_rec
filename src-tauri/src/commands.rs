//! §3.3 Tauri 命令接线（M9）：把既有 crate（sr-enum / sr-pipeline / sr-shot / sr-merge）
//! 的能力暴露为前端 invoke 面，并完成 REQ-31 的 Channel 订阅（快照 + 事件分离）。
//!
//! 线程规则（§3.1 / REQ-31）：
//! - 可能阻塞的命令（枚举、探测、批量启动/停止、截图、合并、恢复扫描/收尾）一律以
//!   `async` + [`tauri::async_runtime::spawn_blocking`] 执行：UI（主）线程只做参数转换，
//!   COM/MTA 与 ffmpeg sidecar 等待不落在 WebView 线程上；
//! - 录制状态经 [`sr_core::events::ChannelHub`] 统一发布：**告警/状态事件**与**电平事件**
//!   是两条独立通道（电平 ≤10Hz 由 hub 节流），电平洪泛不得饿死告警；UI 重载后
//!   [`subscribe`] 以快照恢复视图；
//! - Channel 写入失败（WebView 重载/销毁）只退出转发线程，**不得中断录制**（REQ-31）。
//!
//! 范围说明（含实现期已知缺口，详见 docs/milestones/m9-commands-report.md）：
//! - `route_level` 的载荷形状已按契约定型（`{id,track,rms}`），但 sr-pipeline 目前不暴露
//!   任何电平/RMS 读数，命令层因此**不伪造**电平事件；待管线提供读数后由同一 hub 的
//!   `publish_level` 发布（节流已由 hub 保证）。
//! - `start_routes` 的 `region` 目标：sr-pipeline 的 Region 录制尚未实现（M3 形态），
//!   命令接受该 JSON 形状并原样透传其显式错误（E_TARGET_LOST）。
//! - 批量启动沿用 sr-pipeline `start_routes` 的「全成功或回滚」语义；失败时已启动各路
//!   由管线侧回滚，命令层仅返回带错误码的 invoke 错误（不产生半批次路由 id）。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::RecvTimeoutError;
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager};

use sr_audio::wasapi::AudioSourceSpec;
use sr_core::events::{ChannelHub, Receiver, Subscription};
// M19c REQ-3：边界脱敏原语（specs/005-log-redaction.md）。
use sr_core::redact::{
    paths_verbose, redact_device_id, redact_path, redact_text_known_paths, redact_text_paths,
};
use sr_enum::windows as window_enum;
use sr_enum::{audio_sessions, monitors};
use sr_merge::merge::{MergeConfig, MergeError};
use sr_pipeline::probe::{LayerStatus, ProbeCapabilities};
use sr_pipeline::route::{
    self, AudioOnlyConfig, AudioOnlyHandle, MultiRouteConfig, RouteError, RouteHandle, StopNotice,
};
use sr_pipeline::{naming, probe, recovery};
use sr_shot::screenshot::{self, ScreenRect, ScreenshotRequest, ShotError, ShotTarget};

use crate::region_border::{
    BorderConfig, BorderError, BorderFault, BorderStatus, BorderToken, DisposeOutcome,
    HealthAspect, PhysicalRect, RegionBorderManager, WindowsBorderNative,
};
use crate::settings::{AudioMode, EncoderSetting, Settings};
use crate::SettingsState;

/// 路由运行状态（事件/快照的 `state` 字段）：recording ↔ paused → stopping → finalized | failed。
pub const STATE_RECORDING: &str = "recording";
/// 已暂停（视频跳槽不写管道、音频排空丢弃，零重启零漂移）。
pub const STATE_PAUSED: &str = "paused";
/// 已请求停止（`request_stop` 已返回；成品经 `route_finalized` 通知，REQ-31）。
pub const STATE_STOPPING: &str = "stopping";
/// 已收尾（`route_finalized` 携带成品路径）。
pub const STATE_FINALIZED: &str = "finalized";
/// 路级失败（`route_error` 携带错误码与明细）。
pub const STATE_FAILED: &str = "failed";

/// 事件严重度：本层目前发布的均为「已终止该路/批次」的错误（REQ-31 告警独立于电平流）。
const SEVERITY_ERROR: &str = "error";

// ─────────────────────────── JSON DTO（§3.3：与前端约定一致） ───────────────────────────

/// 物理像素矩形（区域目标；负坐标合法，REQ-6）。
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct RectIn {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

/// 录制/截图目标（内部标签 `kind`）。
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TargetIn {
    /// 窗口（HWND 数值化；身份由 sr-pipeline/sr-enum 侧解析）。
    Window { hwnd: u64 },
    /// 008-B：浏览器可见网页内容区（显式与整窗分离，绝不静默降级）。
    Viewport { hwnd: u64 },
    /// 显示器（与 sr-enum 枚举同一索引空间，0..n-1）。
    Monitor { index: u32 },
    /// 矩形区域（物理桌面坐标；M18 录制目标）。
    ///
    /// `display_device` 为稳定设备路径（P2 `device_path`；不可得回退 GDI `szDevice`）。
    /// 共享字段以 serde 默认值保持**旧截图 JSON**（仅 `rect`）反序列化兼容；
    /// 录制入口强制校验非空，截图入口忽略该字段。
    Region {
        #[serde(default)]
        display_device: String,
        rect: RectIn,
    },
}

/// 009A：二维整数尺寸 DTO（用于预览源尺寸/输出尺寸与 `expected_source`）。
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct SizeInOut {
    pub w: u32,
    pub h: u32,
}

/// 009A：共享输出分辨率长边上限档位（AC-2；默认 `original`）。
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ResolutionCapIn {
    #[default]
    Original,
    #[serde(rename = "3840")]
    Max3840,
    #[serde(rename = "2560")]
    Max2560,
    #[serde(rename = "1920")]
    Max1920,
    #[serde(rename = "1280")]
    Max1280,
}

impl From<ResolutionCapIn> for route::ResolutionCap {
    fn from(cap: ResolutionCapIn) -> Self {
        match cap {
            ResolutionCapIn::Original => Self::Original,
            ResolutionCapIn::Max3840 => Self::Max3840,
            ResolutionCapIn::Max2560 => Self::Max2560,
            ResolutionCapIn::Max1920 => Self::Max1920,
            ResolutionCapIn::Max1280 => Self::Max1280,
        }
    }
}

/// 009A AC-3：无状态只读尺寸计划单路结果。
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct PlannedSizeOut {
    /// `"ok"` | `"unavailable"` | `"unsupported"`
    pub status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<SizeInOut>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output: Option<SizeInOut>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// 视频配置 DTO（009A：随源比例 + 共享长边上限档位 + 可选预览首帧校验）。
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct VideoCfgIn {
    /// 历史兼容字段（可选，不再用于固定画布编码）。
    #[serde(default)]
    pub canvas_w: u32,
    /// 历史兼容字段（可选，不再用于固定画布编码）。
    #[serde(default)]
    pub canvas_h: u32,
    /// 009A：长边上限档位（缺省 `original`）。
    #[serde(default)]
    pub resolution_cap: ResolutionCapIn,
    /// 009A AC-3：UI 预览源尺寸（后端首帧权威比对；托盘/直调省略为 None）。
    #[serde(default)]
    pub expected_source: Option<SizeInOut>,
    pub fps: u32,
    /// 光标捕获开关（REQ-11：默认开）。
    #[serde(default = "default_cursor")]
    pub cursor: bool,
    /// 可选视频画质档位（窗口/网页内容区/显示器可用；缺省 None → Hd 12M）。
    #[serde(default)]
    pub quality: Option<RegionQualityIn>,
}

fn default_cursor() -> bool {
    true
}

/// 音源（§3.4 `AudioSourceSpec` 的 JSON 投影）。
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AudioSourceIn {
    /// 按应用（PID + 进程创建时间，REQ-14 身份防 PID 复用）。
    App { pid: u32, created_at_unix_ms: u64 },
    /// 系统音频（默认渲染端点环回，REQ-15）。
    System,
    /// 麦克风（`device_id` = `list_audio_devices` 返回的 id，REQ-16）。
    Mic { device_id: String },
    /// M16/REQ-11：显示器输出端点（`device_id` = `list_render_endpoints` 返回的 id）。
    RenderEndpoint { device_id: String },
}

/// 音轨计划（REQ-17：隔离/全音轨；`sources` 为实际音轨清单，每条一条独立轨）。
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct AudioPlanIn {
    /// 音轨组织模式（`isolated` | `all_tracks`）。
    pub mode: AudioMode,
    #[serde(default)]
    pub sources: Vec<AudioSourceIn>,
}

/// 区域画质档位（007/REQ-1；typed DTO，snake_case：`"hd"` | `"standard"` | `"high"`）。
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum RegionQualityIn {
    #[default]
    Hd,
    Standard,
    High,
    Ultra,
    Extreme,
    Max,
}

/// 区域控制选项（007/REQ-3/4；仅 region 目标可携带）。缺省 = 旧请求（hd/边框关）：
/// 内层字段缺失各取默认；内层 `null`/未知枚举/错类型 → 反序列化拒绝（不静默回落）。
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct RegionOptionsIn {
    /// 画质档位（缺省 hd = 12M 现状）。
    #[serde(default)]
    pub quality: RegionQualityIn,
    /// 录制边框指示（缺省关；当前仅解析，B 阶段接线）。
    #[serde(default)]
    pub show_border: bool,
}

/// 单路录制配置（§3.3 `RouteConfig`）。
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct RouteConfigIn {
    pub target: TargetIn,
    pub video: VideoCfgIn,
    pub audio: AudioPlanIn,
    pub output_dir: String,
    /// 007：区域控制选项（缺失/`null` → `None`；窗口/显示器携带非 null 由 planner 拒绝）。
    #[serde(default)]
    pub region_options: Option<RegionOptionsIn>,
}

/// 截图请求（`output_dir` 省略时取设置中的输出目录）。
#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ScreenshotRequestIn {
    pub target: TargetIn,
    #[serde(default)]
    pub output_dir: Option<String>,
}

/// `start_routes` / `start_audio_only` 回执：与请求同序的 route id。
#[derive(Clone, Debug, Serialize)]
pub struct StartRoutesOut {
    pub route_ids: Vec<String>,
}

/// `stop_route` 回执（REQ-31：「已请求停止」；成品经事件通知）。
#[derive(Clone, Debug, Serialize)]
pub struct StopRouteOut {
    pub route_id: String,
    /// false = 该路已处于终态（finalized/failed），未重复请求。
    pub requested: bool,
}

/// `stop_all` 回执：本次实际请求停止的路由 id。
#[derive(Clone, Debug, Serialize)]
pub struct StopAllOut {
    pub requested: Vec<String>,
}

/// `take_screenshot` 回执（REQ-5：输出目录内的 PNG）。
#[derive(Clone, Debug, Serialize)]
pub struct ScreenshotOut {
    pub path: String,
}

/// `merge_recordings` 回执（REQ-23）。
#[derive(Clone, Debug, Serialize)]
pub struct MergeOut {
    pub out: String,
}

/// `list_targets` 回执（REQ-1/REQ-2）。
#[derive(Clone, Debug, Serialize)]
pub struct TargetsOut {
    pub monitors: Vec<MonitorOut>,
    pub windows: Vec<WindowOut>,
}

/// 显示器条目（REQ-2：物理像素；`primary` 有且仅有一台）。
/// M16/REQ-10：新增 friendly_name/device_path/container_id（元数据失败仅字段降级）。
#[derive(Clone, Debug, Serialize)]
pub struct MonitorOut {
    pub index: u32,
    /// 显示名（友好名缺失时回退 `Monitor {index}`；保持既有字段兼容）。
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub x: i32,
    pub y: i32,
    pub primary: bool,
    /// 显示器友好名（缺失 → 回退 `Monitor {index}`）。
    pub friendly_name: String,
    /// GDI 设备名（`\\.\DISPLAY1`；M18/REQ-22 device_path 缺失时的回退键）。
    pub gdi_device_name: Option<String>,
    /// DisplayConfig monitorDevicePath（稳定键；缺失 → null）。
    pub device_path: Option<String>,
    /// PnP ContainerId（缺失/全零 → null）。
    pub container_id: Option<String>,
}

/// 渲染端点（M16/REQ-9）。
#[derive(Clone, Debug, Serialize)]
pub struct RenderEndpointOut {
    pub device_id: String,
    pub friendly_name: String,
    pub mix_rate: Option<u32>,
    pub is_active: bool,
    pub container_id: Option<String>,
}

/// 窗口条目（REQ-1：身份 = HWND + PID + 进程创建时间）。
#[derive(Clone, Debug, Serialize)]
pub struct WindowOut {
    pub hwnd: u64,
    pub title: String,
    pub app_name: String,
    pub process_name: String,
    pub pid: u32,
    pub created_at_unix_ms: u64,
}

/// 活动音频会话（REQ-4：值快照；`active` 恒为 true，保留字段供前端统一渲染）。
#[derive(Clone, Debug, Serialize)]
pub struct AudioSourceOut {
    pub pid: u32,
    /// 进程创建时间（构造 `AudioSourceIn::App` 的身份字段；缺此字段无法通过 REQ-14 校验）。
    pub created_at_unix_ms: u64,
    pub process_name: String,
    pub app_name: String,
    pub active: bool,
}

/// 采集（麦克风）设备（REQ-16）。
#[derive(Clone, Debug, Serialize)]
pub struct AudioDeviceOut {
    pub id: String,
    pub name: String,
    /// 设备类别（当前仅采集设备）。
    pub kind: String,
    pub is_default: bool,
}

/// 端点原生混音率（M15/REQ-2：UI 只读展示；`kind` = `render` | `capture`）。
#[derive(Clone, Debug, Serialize)]
pub struct EndpointMixRateOut {
    pub rate: u32,
    pub kind: String,
    pub device_name: String,
}

/// `probe_capabilities` 回执（REQ-28；`*_ok` 为各层归类的布尔投影，明细见 `layers`）。
#[derive(Clone, Debug, Serialize)]
pub struct ProbeOut {
    pub os_build: String,
    pub os_supported: bool,
    pub encoders: Vec<EncoderOut>,
    /// D4 链序首个初始化成功的编码器；全败 → null（§9 T1：明确报错，不静默降级）。
    pub selected_encoder: Option<String>,
    /// process loopback 试激活通过（status == ok）。
    pub loopback_ok: bool,
    /// 麦克风可用（隐私允许且设备可打开；status == ok）。
    pub mic_privacy: bool,
    /// WGC 授权可用（status == ok）。
    pub wgc_ok: bool,
    pub canvas_limits: CanvasLimitsOut,
    /// 三层归类明细（拒绝/超时/取消/不可用/失败可区分，REQ-28）。
    pub layers: LayersOut,
}

/// 单编码器探测结果。
#[derive(Clone, Debug, Serialize)]
pub struct EncoderOut {
    pub name: String,
    pub init_ok: bool,
    pub detail: String,
}

/// 画布上限（D6 固定画布安全上界）。
#[derive(Clone, Copy, Debug, Serialize)]
pub struct CanvasLimitsOut {
    pub max_width: u32,
    pub max_height: u32,
}

/// 三类权限/激活面的归类明细。
#[derive(Clone, Debug, Serialize)]
pub struct LayersOut {
    pub loopback: LayerOut,
    pub mic: LayerOut,
    pub wgc: LayerOut,
}

/// 单层归类（status ∈ ok/denied/timeout/canceled/unavailable/failed）。
#[derive(Clone, Debug, Serialize)]
pub struct LayerOut {
    pub status: String,
    pub detail: String,
}

/// 可恢复会话（REQ-22：崩溃残留；`manifest_ok=false` 时仅可显式丢弃）。
#[derive(Clone, Debug, Serialize)]
pub struct SessionOut {
    pub session_id: String,
    /// 会话临时目录绝对路径（诊断/展示；收尾/丢弃仍以 `session_id` 定位）。
    pub dir: String,
    /// 清单 `created_at_unix_ms`；清单不可读 → 0。
    pub created_at: u64,
    /// 会话内仍有活动文件（录制中）→ 收尾会被拒绝。
    pub active: bool,
    /// 清单可读（`false` = 清单损坏/缺失，不静默自动收尾）。
    pub manifest_ok: bool,
    pub routes: Vec<SessionRouteOut>,
    /// 可收尾封口段（已排除 0 字节/坏 EBML/活动文件）。
    pub sealed_segments: Vec<String>,
    /// 末可解析段（未封口形态；不得当封口段用）。
    pub tail_segment: Option<String>,
}

/// 会话内单路（清单视角）。
#[derive(Clone, Debug, Serialize)]
pub struct SessionRouteOut {
    pub route_id: String,
    /// 目标名（清单 `identity.name`）。
    pub name: String,
    pub streams: Vec<String>,
    pub state: String,
    /// 清单登记的段条目数。
    pub segments: usize,
    pub final_path: Option<String>,
}

/// `recover_sessions` 回执。
#[derive(Clone, Debug, Serialize)]
pub struct RecoverSessionsOut {
    pub sessions: Vec<SessionOut>,
}

/// `finalize_session` 回执（REQ-22：幂等；成功后按 `keep_segments` 清理/保留原段）。
#[derive(Clone, Debug, Serialize)]
pub struct FinalizeSessionOut {
    pub finals: Vec<RouteFinalOut>,
    /// 就地封口的 WAV 崩溃残留（REQ-19/22）。
    pub repaired_wavs: Vec<String>,
}

/// 恢复收尾成品（route_id → 输出目录根下的 MKV）。
#[derive(Clone, Debug, Serialize)]
pub struct RouteFinalOut {
    pub route_id: String,
    pub path: String,
}

/// `discard_session` 回执。
#[derive(Clone, Debug, Serialize)]
pub struct DiscardSessionOut {
    pub session_id: String,
    pub discarded: bool,
}

// ─────────────────────────── Channel（REQ-31） ───────────────────────────

/// Channel 事件（内部标签 `event`；与前端的 §3.3 事件名一一对应）。
///
/// 状态/告警事件与电平事件是 hub 的两条独立通道：本枚举两侧共用同一 JSON 形状，
/// 但**告警不会排在电平队列后面**（REQ-27：告警不被电平流量饿死）。
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum EventOut {
    /// 路由状态变化（recording/stopping/finalized/failed）。
    RouteState {
        id: String,
        state: String,
        revision: u64,
        /// M16/REQ-12：停止原因（无 → 省略）。
        #[serde(skip_serializing_if = "Option::is_none")]
        stop_notice: Option<StopNoticeOut>,
        /// 007：区域录制冻结元数据与边框状态（非区域 → 省略）。
        #[serde(skip_serializing_if = "Option::is_none")]
        region_recording: Option<RegionRecordingOut>,
        /// 007：跨路捕获诊断警告（无 → 省略）。
        #[serde(skip_serializing_if = "Option::is_none")]
        capture_warning: Option<DiagOut>,
    },
    /// 007：非终态独立捕获警告（不走 route_error）。
    CaptureWarning {
        id: String,
        state: String,
        revision: u64,
        #[serde(skip_serializing_if = "Option::is_none")]
        stop_notice: Option<StopNoticeOut>,
        #[serde(skip_serializing_if = "Option::is_none")]
        region_recording: Option<RegionRecordingOut>,
        capture_warning: DiagOut,
    },
    /// 电平（≤10Hz，hub 节流）。当前管线无读数来源，见模块注释。
    RouteLevel { id: String, track: String, rms: f32 },
    /// 路级告警/错误（`severity` 目前恒为 error：发布时该路已终止）。
    RouteError {
        id: String,
        code: String,
        message: String,
        severity: String,
        revision: u64,
        /// M16/REQ-12：停止原因（无 → 省略）。
        #[serde(skip_serializing_if = "Option::is_none")]
        stop_notice: Option<StopNoticeOut>,
        #[serde(skip_serializing_if = "Option::is_none")]
        region_recording: Option<RegionRecordingOut>,
        #[serde(skip_serializing_if = "Option::is_none")]
        capture_warning: Option<DiagOut>,
    },
    /// 成品就绪（停止后经事件通知，REQ-31）。
    RouteFinalized {
        id: String,
        path: String,
        revision: u64,
        /// M16/REQ-12：停止原因（无 → 省略）。
        #[serde(skip_serializing_if = "Option::is_none")]
        stop_notice: Option<StopNoticeOut>,
        #[serde(skip_serializing_if = "Option::is_none")]
        region_recording: Option<RegionRecordingOut>,
        #[serde(skip_serializing_if = "Option::is_none")]
        capture_warning: Option<DiagOut>,
    },
    /// 崩溃残留被发现（UI 提示收尾/丢弃，REQ-22）。
    RecoveryFound { session: SessionOut },
}

/// 007：区域录制冻结几何（与 UI `region_recording.rect` 对齐）。
#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
pub struct RegionRectOut {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

/// 007：脱敏诊断载荷（用于 `border_error` 与 `capture_warning`）。
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct DiagOut {
    pub code: String,
    pub message: String,
}

/// 007：区域录制冻结元数据与边框状态（与 `ui/app.js` / `ui/route-state.js` 对齐）。
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct RegionRecordingOut {
    pub rect: RegionRectOut,
    pub quality: RegionQualityIn,
    pub fps: u32,
    pub cursor: bool,
    pub border: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub border_error: Option<DiagOut>,
}

/// `subscribe` 返回的当前状态快照（REQ-31：UI 重载后以快照恢复视图）。
#[derive(Clone, Debug, Serialize)]
pub struct StateSnapshot {
    /// 进程内已知路由（按 id 字典序，不代表启动顺序）。
    pub routes: Vec<RouteStateOut>,
    /// 最近一次 `recover_sessions` 的扫描结果（含已收尾/已丢弃前的条目）。
    pub recovery: Vec<SessionOut>,
}

/// M16/REQ-12：路级停止原因（端点失效；成功/失败分支都进入快照与终态事件）。
#[derive(Clone, Debug, Serialize)]
pub struct StopNoticeOut {
    pub code: String,
    pub endpoint: Option<String>,
    pub detail: String,
}

/// 快照内的单路状态。
#[derive(Clone, Debug, Serialize)]
pub struct RouteStateOut {
    pub id: String,
    pub state: String,
    pub revision: u64,
    /// 终态（finalized）时的成品路径；其余为 null。
    pub final_path: Option<String>,
    /// M16/REQ-12：停止原因（非端点失效 → 省略字段，保持既有 JSON 形状）。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stop_notice: Option<StopNoticeOut>,
    /// 007：区域录制冻结元数据与边框状态（非区域 → 省略）。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub region_recording: Option<RegionRecordingOut>,
    /// 007：跨路捕获诊断警告（无 → 省略）。
    #[serde(skip_serializing_if = "Option::is_none")]
    pub capture_warning: Option<DiagOut>,
}

/// M19b1/REQ-1：活动路由计数快照（按 route id；终态不计）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RouteCounts {
    pub recording: usize,
    pub stopping: usize,
}

// ─────────────────────────── 运行时状态 ───────────────────────────

/// 命令层运行时状态（Tauri managed state；Hub + 活动路由表 + 恢复扫描缓存）。
pub struct CommandsState {
    hub: Arc<ChannelHub<StateSnapshot, EventOut, EventOut>>,
    /// route_id → 槽位（音频纯录音的 N 个来源共享同一 handle，故用 Arc）。
    routes: Mutex<BTreeMap<String, RouteSlot>>,
    next_id: AtomicU64,
    /// 最近一次 `recover_sessions` 结果（快照/事件去重用）。
    recoveries: Mutex<Vec<SessionOut>>,
    /// 最近一次成功启动的配置（托盘「开始」重放；无 → 明确提示未选择目标）。
    last_routes: Mutex<Option<Vec<RouteConfigIn>>>,
    /// M16/REQ-12：快照生成与 Hub 提交串行化（A 取旧快照 / B 提交终态不得交错回退）。
    snapshot_lock: Mutex<()>,
    /// 路状态事件的“读当前槽 + 交付”串行化：停止/收尾与启动发布不得交错成
    /// `stopping` 之后又送达旧 `recording`。事件仍在 `routes` 锁外发送。
    state_events: Mutex<()>,
    /// 007：懒初始化的范围边框管理器（首个录制请求时初始化；失败锁存）。
    border_service: OnceLock<Result<Arc<RegionBorderManager>, String>>,
    /// 007（AC-3/AC-6）：清理未知门禁；一旦置位阻止新录制至安全重启，不影响已有路收尾。
    cleanup_unknown: Mutex<Option<String>>,
    /// 007：在途启动互斥与取消标记（`stop_all` 置位；退出启动流程由 RAII 归还）。
    in_flight: Mutex<Option<Arc<AtomicBool>>>,
    /// 定时自动停止共享守望线程是否运行中（单线程服务所有路由，支持运行期修改/取消）。
    auto_stop_watcher: AtomicBool,
    /// 测试专用：卡在“已读槽、未发送”的确定性交错点；生产不编译该字段。
    #[cfg(test)]
    state_publish_hook: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
}

struct RouteSlot {
    /// 纯录音/视频路句柄；仅测试夹具可为 None（生产启动路径必为 Some）。
    handle: Option<Arc<ActiveRoute>>,
    state: String,
    revision: u64,
    final_path: Option<String>,
    /// M16/REQ-12：路级停止原因（端点失效）。
    stop_notice: Option<StopNoticeOut>,
    /// 007：本路绑定的边框令牌（仅 `show_border == true` 的区域路持有）。
    border_token: Option<BorderToken>,
    /// 007：区域录制冻结元数据与边框状态。
    region_recording: Option<RegionRecordingOut>,
    /// 007：跨路捕获诊断警告（sticky）。
    capture_warning: Option<DiagOut>,
    /// 定时自动停止剩余有效录制时长（`None` = 不启用；暂停态冻结；支持运行期修改/取消）。
    auto_stop_left: Option<Duration>,
}

struct SlotEntry {
    id: String,
    handle: Option<Arc<ActiveRoute>>,
    border_token: Option<BorderToken>,
    region_recording: Option<RegionRecordingOut>,
}

struct InFlightGuard<'a> {
    state: &'a CommandsState,
    cancel: Arc<AtomicBool>,
}

impl InFlightGuard<'_> {
    fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::Acquire)
    }
}

impl Drop for InFlightGuard<'_> {
    fn drop(&mut self) {
        *self.state.in_flight.lock().expect("启动互斥锁") = None;
    }
}

#[cfg(test)]
struct FakeActiveRoute {
    is_audio_only: bool,
    stopped: AtomicBool,
    stop_notice: Mutex<Option<StopNotice>>,
    stopping_hook: Mutex<Option<Box<dyn FnOnce() + Send + 'static>>>,
    attach_result: bool,
}

#[cfg(test)]
impl FakeActiveRoute {
    fn video(attach_result: bool) -> Self {
        Self {
            is_audio_only: false,
            stopped: AtomicBool::new(false),
            stop_notice: Mutex::new(None),
            stopping_hook: Mutex::new(None),
            attach_result,
        }
    }

    fn audio() -> Self {
        Self {
            is_audio_only: true,
            stopped: AtomicBool::new(false),
            stop_notice: Mutex::new(None),
            stopping_hook: Mutex::new(None),
            attach_result: true,
        }
    }

    fn fire_stopping_hook(&self) {
        let hook = self.stopping_hook.lock().expect("fake hook").take();
        if let Some(hook) = hook {
            hook();
        }
    }
}

/// 活动路由句柄（视频路 / 纯录音会话）。
enum ActiveRoute {
    Video(RouteHandle),
    AudioOnly(AudioOnlyHandle),
    #[cfg(test)]
    Fake(Arc<FakeActiveRoute>),
}

impl std::fmt::Debug for ActiveRoute {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Video(_) => f.write_str("ActiveRoute::Video"),
            Self::AudioOnly(_) => f.write_str("ActiveRoute::AudioOnly"),
            #[cfg(test)]
            Self::Fake(fake) => f
                .debug_struct("ActiveRoute::Fake")
                .field("is_audio_only", &fake.is_audio_only)
                .finish(),
        }
    }
}

/// 收尾结果（视频 = MKV 成品；纯录音 = 各来源 WAV）。
enum RouteOutcome {
    Video(route::Finalized),
    AudioOnly(route::AudioOnlyFinalized),
}

impl ActiveRoute {
    /// 「已请求停止」：立即返回（§9 T5；实际停止/收尾在 worker 线程后台完成）。
    fn request_stop(&self) {
        match self {
            Self::Video(h) => h.request_stop(),
            Self::AudioOnly(h) => h.request_stop(),
            #[cfg(test)]
            Self::Fake(f) => f.stopped.store(true, Ordering::Release),
        }
    }

    fn set_level_sink(&self, sink: route::LevelSink) {
        match self {
            Self::Video(h) => h.set_level_sink(sink),
            Self::AudioOnly(h) => h.set_level_sink(sink),
            #[cfg(test)]
            Self::Fake(_) => {}
        }
    }

    fn set_paused(&self, paused: bool) {
        match self {
            Self::Video(h) => h.set_paused(paused),
            Self::AudioOnly(h) => h.set_paused(paused),
            #[cfg(test)]
            Self::Fake(_) => {}
        }
    }

    fn set_idle_stop_secs(&self, secs: u64) {
        if let Self::Video(h) = self {
            h.set_idle_stop_secs(secs);
        }
    }

    /// 007：带原因请求停止（仅视频路有效，不覆盖已有更早首因）。
    fn request_stop_with_notice(&self, notice: StopNotice) {
        match self {
            Self::Video(h) => h.request_stop_with_notice(notice),
            Self::AudioOnly(h) => h.request_stop(),
            #[cfg(test)]
            Self::Fake(f) => {
                let mut slot = f.stop_notice.lock().expect("fake notice");
                if slot.is_none() {
                    *slot = Some(notice);
                }
                f.stopped.store(true, Ordering::Release);
            }
        }
    }

    fn is_audio_only(&self) -> bool {
        match self {
            Self::Video(_) => false,
            Self::AudioOnly(_) => true,
            #[cfg(test)]
            Self::Fake(f) => f.is_audio_only,
        }
    }

    /// 等待后台收尾（超时返回 `RouteError::WaitTimeout`，调用方可继续等待）。
    fn wait(&self, timeout: Duration) -> Result<RouteOutcome, RouteError> {
        match self {
            Self::Video(h) => h.wait_finalized(timeout).map(RouteOutcome::Video),
            Self::AudioOnly(h) => h.wait_finalized(timeout).map(RouteOutcome::AudioOnly),
            #[cfg(test)]
            Self::Fake(_) => Err(RouteError::WaitTimeout),
        }
    }

    /// M16/REQ-12：失败分支的 stop_notice（成功分支由 Finalized 携带）。
    fn stop_notice(&self) -> Option<StopNoticeOut> {
        match self {
            Self::Video(h) => h.stop_notice().as_ref().map(notice_out),
            Self::AudioOnly(_) => None,
            #[cfg(test)]
            Self::Fake(f) => f
                .stop_notice
                .lock()
                .expect("fake notice")
                .as_ref()
                .map(notice_out),
        }
    }
}

/// 007 极薄管线接缝（生产零成本转发 `sr_pipeline::route`，单元测试可注入 Fake）。
trait PipelineBackend {
    fn start_video(
        &self,
        cfgs: Vec<MultiRouteConfig>,
        settings: &Settings,
    ) -> Result<Vec<ActiveRoute>, RouteError>;
    fn start_audio(
        &self,
        config: AudioOnlyConfig,
        settings: &Settings,
    ) -> Result<ActiveRoute, RouteError>;
    fn abort_video(&self, handles: Vec<ActiveRoute>) -> Result<(), RouteError>;
    fn attach_stopping(
        &self,
        handle: &ActiveRoute,
        hook: Box<dyn FnOnce() + Send + 'static>,
    ) -> bool;
    fn stop_and_wait_audio(
        &self,
        handle: &ActiveRoute,
        timeout: Duration,
    ) -> Result<(), RouteError>;
}

struct RealPipeline;

impl PipelineBackend for RealPipeline {
    fn start_video(
        &self,
        cfgs: Vec<MultiRouteConfig>,
        settings: &Settings,
    ) -> Result<Vec<ActiveRoute>, RouteError> {
        let encoder = encoder_override(settings);
        let handles = route::start_routes_with_options_rate_container_and_privacy(
            cfgs,
            encoder,
            settings.keep_segments,
            settings.audio_sample_rate,
            settings.output_container,
            settings.include_window_title_in_filename,
        )?;
        Ok(handles.into_iter().map(ActiveRoute::Video).collect())
    }

    fn start_audio(
        &self,
        config: AudioOnlyConfig,
        settings: &Settings,
    ) -> Result<ActiveRoute, RouteError> {
        let handle = route::start_audio_only_with_options_and_rate(
            config,
            settings.keep_segments,
            settings.audio_sample_rate,
        )?;
        Ok(ActiveRoute::AudioOnly(handle))
    }

    fn abort_video(&self, handles: Vec<ActiveRoute>) -> Result<(), RouteError> {
        let raw: Vec<RouteHandle> = handles
            .into_iter()
            .filter_map(|h| match h {
                ActiveRoute::Video(v) => Some(v),
                _ => None,
            })
            .collect();
        route::abort_started_routes(raw)
    }

    fn attach_stopping(
        &self,
        handle: &ActiveRoute,
        hook: Box<dyn FnOnce() + Send + 'static>,
    ) -> bool {
        match handle {
            ActiveRoute::Video(h) => h.on_capture_stopping(hook),
            _ => false,
        }
    }

    fn stop_and_wait_audio(
        &self,
        handle: &ActiveRoute,
        timeout: Duration,
    ) -> Result<(), RouteError> {
        match handle {
            ActiveRoute::AudioOnly(h) => {
                h.request_stop();
                h.wait_finalized(timeout).map(|_| ())
            }
            _ => Ok(()),
        }
    }
}

impl Default for CommandsState {
    fn default() -> Self {
        Self::new()
    }
}

impl CommandsState {
    pub fn new() -> Self {
        Self {
            hub: Arc::new(ChannelHub::new(StateSnapshot {
                routes: Vec::new(),
                recovery: Vec::new(),
            })),
            routes: Mutex::new(BTreeMap::new()),
            next_id: AtomicU64::new(1),
            recoveries: Mutex::new(Vec::new()),
            last_routes: Mutex::new(None),
            snapshot_lock: Mutex::new(()),
            state_events: Mutex::new(()),
            border_service: OnceLock::new(),
            cleanup_unknown: Mutex::new(None),
            in_flight: Mutex::new(None),
            auto_stop_watcher: AtomicBool::new(false),
            #[cfg(test)]
            state_publish_hook: Mutex::new(None),
        }
    }

    /// 007：记录首个清理未知原因（幂等首因，阻止后续新录制至安全重启）。
    fn set_cleanup_unknown(&self, reason: String) {
        let mut slot = self.cleanup_unknown.lock().expect("清理未知锁");
        if slot.is_none() {
            *slot = Some(redact_error_text(&reason));
        }
    }

    fn check_cleanup_unknown(&self) -> Result<(), String> {
        if let Some(reason) = self.cleanup_unknown.lock().expect("清理未知锁").clone() {
            return Err(invalid(
                "E_CLEANUP_UNKNOWN",
                format!("存在未确认的清理状态，已阻止新录制，请退出并重开应用：{reason}"),
            ));
        }
        Ok(())
    }

    fn acquire_in_flight(&self) -> Result<InFlightGuard<'_>, String> {
        let mut slot = self.in_flight.lock().expect("启动互斥锁");
        if slot.is_some() {
            return Err(invalid("E_ALREADY_RECORDING", "已有录制正在启动中，请稍候"));
        }
        let cancel = Arc::new(AtomicBool::new(false));
        *slot = Some(Arc::clone(&cancel));
        Ok(InFlightGuard {
            state: self,
            cancel,
        })
    }

    /// 007：懒初始化单一范围边框管理器，并绑定唯一故障监听线程。
    fn border_manager(self: &Arc<Self>) -> Result<Arc<RegionBorderManager>, String> {
        self.border_service
            .get_or_init(|| {
                let mgr = Arc::new(
                    RegionBorderManager::spawn(WindowsBorderNative::new(), BorderConfig::default())
                        .map_err(|e| border_error_message(&e))?,
                );
                if let Some(rx) = mgr.take_fault_receiver() {
                    spawn_border_fault_loop(Arc::downgrade(self), Arc::clone(&mgr), rx);
                }
                Ok(mgr)
            })
            .clone()
    }

    /// 007：测试注入 FakeNative 边框管理器（复用同一故障监听与退出路径）。
    #[cfg(test)]
    fn install_border_manager(self: &Arc<Self>, mgr: Arc<RegionBorderManager>) {
        let _ = self.border_service.set(Ok(Arc::clone(&mgr)));
        if let Some(rx) = mgr.take_fault_receiver() {
            spawn_border_fault_loop(Arc::downgrade(self), mgr, rx);
        }
    }

    /// 007：应用退出清理。未初始化边框服务时不创建；已初始化则先失效活动令牌再关闭。
    pub(crate) fn shutdown_border_service(&self) {
        if let Some(flag) = self.in_flight.lock().expect("启动互斥锁").as_ref() {
            flag.store(true, Ordering::Release);
        }
        let Some(Ok(mgr)) = self.border_service.get() else {
            return;
        };
        let tokens: Vec<BorderToken> = self
            .routes
            .lock()
            .expect("路由表锁")
            .values()
            .filter_map(|slot| slot.border_token)
            .collect();
        for token in tokens {
            mgr.invalidate(token);
        }
        let _ = mgr.shutdown();
    }

    /// 记录最近一次成功启动的配置（托盘「开始」语义 = 重放该配置）。
    fn remember_routes(&self, routes: Vec<RouteConfigIn>) {
        *self.last_routes.lock().expect("最近配置锁") = Some(routes);
    }

    /// 托盘「开始」取最近配置；None = 尚未选择/启动过任何目标。
    pub(crate) fn last_routes(&self) -> Option<Vec<RouteConfigIn>> {
        self.last_routes.lock().expect("最近配置锁").clone()
    }

    /// 是否仍有活动（非终态）路由或在途启动（托盘「开始」防重复）。
    pub(crate) fn has_active_routes(&self) -> bool {
        if self.in_flight.lock().expect("启动互斥锁").is_some() {
            return true;
        }
        self.routes
            .lock()
            .expect("路由表锁")
            .values()
            .any(|slot| !is_terminal(&slot.state))
    }

    /// M19b1/REQ-1：按 route id 统计活动路由；终态 finalized/failed 不计。
    ///
    /// 未知非终态（如未来新增的收尾阶段）按 `recording` 保守计入——活动会话不得
    /// 漏计（关闭提示/托盘禁用「开始」依赖该口径）。锁内只拷贝计数，返回前释放
    /// 路由锁；调用方可在锁外安全调用 Tauri UI。
    pub fn route_counts(&self) -> RouteCounts {
        let routes = self.routes.lock().expect("路由表锁");
        let mut counts = RouteCounts::default();
        for slot in routes.values() {
            match slot.state.as_str() {
                STATE_RECORDING => counts.recording += 1,
                STATE_STOPPING => counts.stopping += 1,
                STATE_FINALIZED | STATE_FAILED => {}
                _ => counts.recording += 1,
            }
        }
        counts
    }

    /// 分配 n 个进程内唯一 route id（`route-{n}`；与管线内部 route_id 无关）。
    fn alloc_ids(&self, n: usize) -> Vec<String> {
        (0..n)
            .map(|_| {
                let n = self.next_id.fetch_add(1, Ordering::Relaxed);
                format!("route-{n}")
            })
            .collect()
    }

    /// 一次提交整批路由槽：任一 id 已存在即零插入。调用方必须已完成启动准备。
    #[cfg(test)]
    fn commit_route_slots(
        &self,
        entries: &[(String, Option<Arc<ActiveRoute>>)],
    ) -> Result<(), String> {
        let wrapped: Vec<SlotEntry> = entries
            .iter()
            .map(|(id, handle)| SlotEntry {
                id: id.clone(),
                handle: handle.clone(),
                border_token: None,
                region_recording: None,
            })
            .collect();
        self.commit_route_slots_with_meta(&wrapped)
    }

    fn commit_route_slots_with_meta(&self, entries: &[SlotEntry]) -> Result<(), String> {
        let mut routes = self.routes.lock().expect("路由表锁");
        if entries.iter().any(|entry| routes.contains_key(&entry.id)) {
            return Err(invalid("E_INTERNAL", "启动提交槽位冲突"));
        }
        for entry in entries {
            routes.insert(
                entry.id.clone(),
                RouteSlot {
                    handle: entry.handle.clone(),
                    state: STATE_RECORDING.to_string(),
                    revision: 1,
                    final_path: None,
                    stop_notice: None,
                    border_token: entry.border_token,
                    region_recording: entry.region_recording.clone(),
                    capture_warning: None,
                    auto_stop_left: None,
                },
            );
        }
        Ok(())
    }

    /// 按发布当刻的槽位状态发送事件，避免停止后补发旧 recording。
    ///
    /// `state_events` 覆盖“读槽 + 发送”：停止/收尾事件也必须走同一把锁，
    /// 否则 A 读到 recording 后、发送前被 B 的 stopping 插队，仍会晚发旧状态。
    fn publish_current_route_state(&self, id: &str) {
        let _serial = self.state_events.lock().expect("状态事件锁");
        let slot = self.routes.lock().expect("路由表锁").get(id).map(|slot| {
            (
                slot.state.clone(),
                slot.revision,
                slot.stop_notice.clone(),
                slot.region_recording.clone(),
                slot.capture_warning.clone(),
            )
        });
        if let Some((state, revision, stop_notice, region_recording, capture_warning)) = slot {
            #[cfg(test)]
            let hook = self
                .state_publish_hook
                .lock()
                .expect("状态发布钩子")
                .clone();
            #[cfg(test)]
            if let Some(hook) = hook {
                hook();
            }
            self.hub.publish_alert(EventOut::RouteState {
                id: id.to_string(),
                state,
                revision,
                stop_notice,
                region_recording,
                capture_warning,
            });
        }
    }

    /// 只请求当前仍为 recording 的槽；重复调用不会重复计入同一槽。
    fn stop_recording_slots(&self) -> Vec<String> {
        let mut requested = Vec::new();
        let mut handles = Vec::new();
        let mut tokens = Vec::new();
        {
            let mut routes = self.routes.lock().expect("路由表锁");
            for (id, slot) in routes.iter_mut() {
                if slot.state != STATE_RECORDING && slot.state != STATE_PAUSED {
                    continue;
                }
                slot.state = STATE_STOPPING.to_string();
                slot.revision += 1;
                if let Some(token) = slot.border_token {
                    tokens.push(token);
                }
                if let Some(handle) = &slot.handle {
                    handles.push(Arc::clone(handle));
                }
                requested.push(id.clone());
            }
        }
        if let Some(Ok(mgr)) = self.border_service.get() {
            for token in tokens {
                mgr.invalidate(token);
            }
        }
        for handle in handles {
            handle.request_stop();
        }
        requested
    }

    /// 当前快照（路由表按 id 字典序 + 最近恢复扫描）。
    fn build_snapshot(&self) -> StateSnapshot {
        let routes = self
            .routes
            .lock()
            .expect("路由表锁")
            .iter()
            .map(|(id, slot)| RouteStateOut {
                id: id.clone(),
                state: slot.state.clone(),
                revision: slot.revision,
                final_path: slot.final_path.clone(),
                stop_notice: slot.stop_notice.clone(),
                region_recording: slot.region_recording.clone(),
                capture_warning: slot.capture_warning.clone(),
            })
            .collect();
        let recovery = self.recoveries.lock().expect("恢复缓存锁").clone();
        StateSnapshot { routes, recovery }
    }

    /// M16/REQ-12：快照生成与 Hub 提交在**同一锁内**完成；任何终态提交不会与
    /// 旧快照的生成/提交交错（A 取旧快照 → B 提交终态 → A 回退缓存 不可能发生）。
    fn publish_snapshot(&self) {
        let _serial = self.snapshot_lock.lock().expect("快照串行锁");
        self.hub.update_state(self.build_snapshot());
    }

    /// 007：同步单路边框销毁结果（由 `on_capture_stopping` 或终态兜底调用）。
    fn apply_border_disposal(
        &self,
        id: &str,
        token: BorderToken,
        mgr: &RegionBorderManager,
        outcome: Result<DisposeOutcome, BorderError>,
    ) {
        let mut publish_state = false;
        match outcome {
            Ok(DisposeOutcome::Destroyed | DisposeOutcome::AlreadyDestroyed) => {
                let mut routes = self.routes.lock().expect("路由表锁");
                if let Some(slot) = routes.get_mut(id) {
                    if let Some(rr) = slot.region_recording.as_mut() {
                        if rr.border != "unavailable" && rr.border != "closed" {
                            rr.border = "closed";
                            slot.revision += 1;
                            publish_state = !is_terminal(&slot.state);
                        }
                    }
                }
            }
            Err(err) => {
                let snap = mgr.snapshot();
                let detail = snap
                    .tokens
                    .iter()
                    .find(|t| t.token == token)
                    .and_then(|t| t.cleanup_failure.as_ref().or(t.original_cause.as_ref()))
                    .map(|s| redact_error_text(s))
                    .unwrap_or_else(|| border_error_message(&err));
                self.set_cleanup_unknown(detail.clone());
                let mut routes = self.routes.lock().expect("路由表锁");
                if let Some(slot) = routes.get_mut(id) {
                    if let Some(rr) = slot.region_recording.as_mut() {
                        let changed = rr.border != "unavailable" || rr.border_error.is_none();
                        rr.border = "unavailable";
                        if rr.border_error.is_none() {
                            rr.border_error = Some(DiagOut {
                                code: "E_REGION_BORDER_CLEANUP_UNKNOWN".to_string(),
                                message: format!("范围边框清理未确认，请检查成品：{detail}"),
                            });
                        }
                        if changed {
                            slot.revision += 1;
                            publish_state = !is_terminal(&slot.state);
                        }
                    }
                }
            }
        }
        if publish_state {
            self.publish_snapshot();
            self.publish_current_route_state(id);
        }
    }

    /// 007：终态前兜底同步尚未落盘的边框状态，避免立即终态丢诊断。
    fn sync_border_before_terminal(&self, ids: &[String]) {
        let Some(Ok(mgr)) = self.border_service.get() else {
            return;
        };
        let pending: Vec<(String, BorderToken)> = {
            let routes = self.routes.lock().expect("路由表锁");
            ids.iter()
                .filter_map(|id| {
                    let slot = routes.get(id)?;
                    let token = slot.border_token?;
                    let rr = slot.region_recording.as_ref()?;
                    (rr.border == "shown").then(|| (id.clone(), token))
                })
                .collect()
        };
        for (id, token) in pending {
            let outcome = if mgr.status(token) == BorderStatus::Destroyed {
                Ok(DisposeOutcome::Destroyed)
            } else {
                mgr.dispose(token)
            };
            self.apply_border_disposal(&id, token, mgr, outcome);
        }
    }

    /// 007：运行中边框故障分发（仅停归属路；同进程其他活动视频路写 `capture_warning`）。
    fn handle_border_fault(&self, mgr: &RegionBorderManager, fault: BorderFault) {
        let snap = mgr.snapshot();
        let token_snap = snap.tokens.iter().find(|t| t.token == fault.token);
        let cause = token_snap
            .and_then(|t| t.original_cause.as_ref())
            .map(|s| redact_error_text(s))
            .unwrap_or_else(|| health_aspect_text(fault.aspect).to_string());
        let cleanup_fail = token_snap
            .and_then(|t| t.cleanup_failure.as_ref())
            .map(|s| redact_error_text(s));
        if snap.dead || cleanup_fail.is_some() {
            self.set_cleanup_unknown(
                cleanup_fail.unwrap_or_else(|| format!("边框服务异常：{cause}")),
            );
        }
        let border_diag = DiagOut {
            code: "E_REGION_BORDER_LOST".to_string(),
            message: format!("录制范围边框异常关闭，请检查成品：{cause}"),
        };
        let warn_diag = DiagOut {
            code: "E_REGION_BORDER_LOST".to_string(),
            message: "同期区域录制边框异常，本路成品可能受影响，请检查成品".to_string(),
        };

        let mut owner_id: Option<String> = None;
        let mut owner_handle: Option<Arc<ActiveRoute>> = None;
        let mut owner_publish = false;
        let mut warnings: Vec<EventOut> = Vec::new();
        {
            let mut routes = self.routes.lock().expect("路由表锁");
            for (id, slot) in routes.iter_mut() {
                if slot.border_token == Some(fault.token) {
                    owner_id = Some(id.clone());
                    owner_handle = slot.handle.clone();
                    if let Some(rr) = slot.region_recording.as_mut() {
                        let changed = rr.border != "unavailable" || rr.border_error.is_none();
                        rr.border = "unavailable";
                        if rr.border_error.is_none() {
                            rr.border_error = Some(border_diag.clone());
                        }
                        if changed {
                            slot.revision += 1;
                            owner_publish = !is_terminal(&slot.state);
                        }
                    }
                    continue;
                }
                let is_active_video = !is_terminal(&slot.state)
                    && slot
                        .handle
                        .as_ref()
                        .map(|h| !h.is_audio_only())
                        .unwrap_or(true);
                if is_active_video && slot.capture_warning.is_none() {
                    slot.capture_warning = Some(warn_diag.clone());
                    slot.revision += 1;
                    warnings.push(EventOut::CaptureWarning {
                        id: id.clone(),
                        state: slot.state.clone(),
                        revision: slot.revision,
                        stop_notice: slot.stop_notice.clone(),
                        region_recording: slot.region_recording.clone(),
                        capture_warning: warn_diag.clone(),
                    });
                }
            }
        }

        if let Some(handle) = owner_handle {
            handle.request_stop_with_notice(StopNotice {
                code: "E_REGION_BORDER_LOST".to_string(),
                endpoint: None,
                detail: border_diag.message,
            });
        }
        if owner_publish || !warnings.is_empty() {
            self.publish_snapshot();
        }
        if let (true, Some(id)) = (owner_publish, owner_id.as_deref()) {
            self.publish_current_route_state(id);
        }
        if !warnings.is_empty() {
            let _serial = self.state_events.lock().expect("状态事件锁");
            for event in warnings {
                self.hub.publish_alert(event);
            }
        }
    }

    /// 007：视频启动统一回滚（先撤边框，再中止已启动视频句柄；任一失败置 `cleanup_unknown`）。
    fn rollback_video_start(
        &self,
        mgr: &RegionBorderManager,
        tokens: &[BorderToken],
        handles: Vec<ActiveRoute>,
        backend: &dyn PipelineBackend,
    ) {
        for &token in tokens {
            mgr.invalidate(token);
        }
        for &token in tokens {
            if let Err(e) = mgr.dispose(token) {
                self.set_cleanup_unknown(border_error_message(&e));
            }
        }
        if !handles.is_empty() {
            if let Err(e) = backend.abort_video(handles) {
                self.set_cleanup_unknown(redact_error_text(&e.to_string()));
            }
        }
    }

    /// 007：视频批量启动核心流程（命令层与单元测试共用）。
    fn start_video_with(
        self: &Arc<Self>,
        routes: Vec<RouteConfigIn>,
        settings: &Settings,
        backend: &dyn PipelineBackend,
    ) -> Result<(Vec<String>, Vec<Arc<ActiveRoute>>), String> {
        let cfgs = plan_routes(routes.clone())?;
        let guard = self.acquire_in_flight()?;
        self.check_cleanup_unknown()?;
        let mgr = self.border_manager()?;
        mgr.preflight().map_err(|e| border_error_message(&e))?;

        let mut prepared_tokens: Vec<BorderToken> = Vec::new();
        let mut route_tokens: Vec<Option<BorderToken>> = Vec::with_capacity(routes.len());
        let mut region_metas: Vec<Option<RegionRecordingOut>> = Vec::with_capacity(routes.len());
        for route_cfg in &routes {
            if let TargetIn::Region { rect, .. } = &route_cfg.target {
                let opts = route_cfg.region_options.unwrap_or(RegionOptionsIn {
                    quality: RegionQualityIn::Hd,
                    show_border: false,
                });
                let meta = RegionRecordingOut {
                    rect: RegionRectOut {
                        x: rect.x,
                        y: rect.y,
                        w: rect.w,
                        h: rect.h,
                    },
                    quality: opts.quality,
                    fps: route_cfg.video.fps,
                    cursor: route_cfg.video.cursor,
                    border: if opts.show_border { "shown" } else { "off" },
                    border_error: None,
                };
                if opts.show_border {
                    let token = mgr.new_token();
                    let phys = PhysicalRect {
                        x: rect.x,
                        y: rect.y,
                        width: rect.w as i32,
                        height: rect.h as i32,
                    };
                    if let Err(e) = mgr.prepare(token, phys) {
                        self.rollback_video_start(&mgr, &prepared_tokens, Vec::new(), backend);
                        return Err(border_error_message(&e));
                    }
                    prepared_tokens.push(token);
                    route_tokens.push(Some(token));
                } else {
                    route_tokens.push(None);
                }
                region_metas.push(Some(meta));
            } else {
                route_tokens.push(None);
                region_metas.push(None);
            }
        }

        if guard.is_cancelled() {
            self.rollback_video_start(&mgr, &prepared_tokens, Vec::new(), backend);
            return Err(invalid("E_START_CANCELLED", "启动已取消"));
        }

        let handles = match backend.start_video(cfgs, settings) {
            Ok(handles) => handles,
            Err(e) => {
                if matches!(e, RouteError::FinalizeFailed { .. }) {
                    self.set_cleanup_unknown(redact_error_text(&e.to_string()));
                }
                self.rollback_video_start(&mgr, &prepared_tokens, Vec::new(), backend);
                return Err(redact_error_text(&e.to_string()));
            }
        };

        let ids = self.alloc_ids(handles.len());
        for (i, handle) in handles.iter().enumerate() {
            let route_id = ids[i].clone();
            let hook: Box<dyn FnOnce() + Send + 'static> = if let Some(token) = route_tokens[i] {
                let weak = Arc::downgrade(self);
                let mgr_ref = Arc::clone(&mgr);
                Box::new(move || {
                    mgr_ref.invalidate(token);
                    let res = mgr_ref.dispose(token);
                    if let Some(st) = weak.upgrade() {
                        st.apply_border_disposal(&route_id, token, &mgr_ref, res);
                    }
                })
            } else {
                Box::new(|| {})
            };
            if !backend.attach_stopping(handle, hook) {
                self.rollback_video_start(&mgr, &prepared_tokens, handles, backend);
                return Err(invalid("E_START_FAILED", "录制在启动提交前已进入停止"));
            }
        }

        for &token in &prepared_tokens {
            if guard.is_cancelled() {
                self.rollback_video_start(&mgr, &prepared_tokens, handles, backend);
                return Err(invalid("E_START_CANCELLED", "启动已取消"));
            }
            if let Err(e) = mgr.show(token) {
                self.rollback_video_start(&mgr, &prepared_tokens, handles, backend);
                return Err(border_error_message(&e));
            }
        }

        if guard.is_cancelled() {
            self.rollback_video_start(&mgr, &prepared_tokens, handles, backend);
            return Err(invalid("E_START_CANCELLED", "启动已取消"));
        }

        let entries: Vec<SlotEntry> = ids
            .iter()
            .zip(handles)
            .enumerate()
            .map(|(i, (id, handle))| SlotEntry {
                id: id.clone(),
                handle: Some(Arc::new(handle)),
                border_token: route_tokens[i],
                region_recording: region_metas[i].clone(),
            })
            .collect();

        let commit_res = mgr.commit_if_shown(&prepared_tokens, || {
            self.commit_route_slots_with_meta(&entries)
        });
        match commit_res {
            Ok(Ok(())) => {}
            Ok(Err(err)) => {
                let handles = unwrap_slot_handles(entries);
                self.rollback_video_start(&mgr, &prepared_tokens, handles, backend);
                return Err(err);
            }
            Err(err) => {
                let handles = unwrap_slot_handles(entries);
                self.rollback_video_start(&mgr, &prepared_tokens, handles, backend);
                return Err(border_error_message(&err));
            }
        }

        let committed_handles: Vec<Arc<ActiveRoute>> =
            entries.into_iter().filter_map(|e| e.handle).collect();
        self.publish_snapshot();
        for id in &ids {
            self.publish_current_route_state(id);
        }
        self.remember_routes(routes);
        Ok((ids, committed_handles))
    }

    /// 007（AC-6）：纯音频启动核心流程（命令层与单元测试共用）。
    fn start_audio_with(
        self: &Arc<Self>,
        sources: Vec<AudioSourceIn>,
        output_dir: String,
        settings: &Settings,
        backend: &dyn PipelineBackend,
    ) -> Result<(Vec<String>, Arc<ActiveRoute>), String> {
        let specs = plan_audio_only(sources)?;
        let count = specs.len();
        let guard = self.acquire_in_flight()?;
        self.check_cleanup_unknown()?;
        let mgr = self.border_manager()?;
        mgr.preflight().map_err(|e| border_error_message(&e))?;

        if guard.is_cancelled() {
            return Err(invalid("E_START_CANCELLED", "启动已取消"));
        }

        let handle = match backend.start_audio(
            AudioOnlyConfig {
                sources: specs,
                output_dir: PathBuf::from(output_dir),
            },
            settings,
        ) {
            Ok(handle) => handle,
            Err(e) => {
                // AC-6：实际调用纯音频启动 API 后任意 Err 一律保守登记清理未知。
                let msg = redact_error_text(&e.to_string());
                self.set_cleanup_unknown(msg.clone());
                return Err(msg);
            }
        };

        if guard.is_cancelled() {
            let _ = backend.stop_and_wait_audio(&handle, Duration::from_secs(2));
            let msg =
                "纯音频启动在提交前已取消，清理状态未知，请退出重开并检查保留文件".to_string();
            self.set_cleanup_unknown(msg.clone());
            return Err(invalid("E_CLEANUP_UNKNOWN", msg));
        }

        let ids = self.alloc_ids(count);
        let shared = Arc::new(handle);
        let entries: Vec<SlotEntry> = ids
            .iter()
            .map(|id| SlotEntry {
                id: id.clone(),
                handle: Some(Arc::clone(&shared)),
                border_token: None,
                region_recording: None,
            })
            .collect();

        match mgr.commit_if_shown(&[], || self.commit_route_slots_with_meta(&entries)) {
            Ok(Ok(())) => {}
            Ok(Err(err)) => {
                let _ = backend.stop_and_wait_audio(&shared, Duration::from_secs(2));
                self.set_cleanup_unknown(err.clone());
                return Err(err);
            }
            Err(err) => {
                let _ = backend.stop_and_wait_audio(&shared, Duration::from_secs(2));
                let msg = border_error_message(&err);
                self.set_cleanup_unknown(msg.clone());
                return Err(msg);
            }
        }

        self.publish_snapshot();
        for id in &ids {
            self.publish_current_route_state(id);
        }
        Ok((ids, shared))
    }

    /// 收尾成功：更新终态 → 快照 → `route_finalized`（每 id 一条，顺序同 ids）。
    /// M16/REQ-12：stop_notice（端点失效）进入快照与终态事件载荷。
    fn mark_finalized(&self, ids: &[String], outcome: &RouteOutcome) {
        let notice = match outcome {
            RouteOutcome::Video(fin) => fin.stop_notice.as_ref().map(notice_out),
            RouteOutcome::AudioOnly(_) => None,
        };
        let mut events = Vec::with_capacity(ids.len());
        {
            let mut routes = self.routes.lock().expect("路由表锁");
            for (i, id) in ids.iter().enumerate() {
                let path = match outcome {
                    RouteOutcome::Video(fin) => fin.final_path.to_string_lossy().into_owned(),
                    // 纯录音：ids 与 sources 同序；wav_paths 同序（REQ-19）。
                    RouteOutcome::AudioOnly(fin) => fin
                        .wav_paths
                        .get(i)
                        .map(|p| p.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                };
                if let Some(slot) = routes.get_mut(id) {
                    if is_terminal(&slot.state) {
                        continue;
                    }
                    slot.state = STATE_FINALIZED.to_string();
                    slot.revision += 1;
                    slot.final_path = Some(path.clone());
                    if slot.stop_notice.is_none() {
                        slot.stop_notice = notice.clone();
                    }
                    events.push(EventOut::RouteFinalized {
                        id: id.clone(),
                        path,
                        revision: slot.revision,
                        stop_notice: slot.stop_notice.clone(),
                        region_recording: slot.region_recording.clone(),
                        capture_warning: slot.capture_warning.clone(),
                    });
                }
            }
        }
        self.publish_snapshot();
        let _serial = self.state_events.lock().expect("状态事件锁");
        for event in events {
            self.hub.publish_alert(event);
        }
    }

    /// 路级失败：更新终态 → 快照 → `route_error`（每 id 一条）。
    fn mark_failed(&self, ids: &[String], error: &RouteError, notice: Option<StopNoticeOut>) {
        let code = route_error_code(error).to_string();
        let message = route_error_message(error);
        let mut events = Vec::with_capacity(ids.len());
        {
            let mut routes = self.routes.lock().expect("路由表锁");
            for id in ids {
                if let Some(slot) = routes.get_mut(id) {
                    if is_terminal(&slot.state) {
                        continue;
                    }
                    slot.state = STATE_FAILED.to_string();
                    slot.revision += 1;
                    if slot.stop_notice.is_none() {
                        slot.stop_notice = notice.clone();
                    }
                    events.push(EventOut::RouteError {
                        id: id.clone(),
                        code: code.clone(),
                        message: message.clone(),
                        severity: SEVERITY_ERROR.to_string(),
                        revision: slot.revision,
                        stop_notice: slot.stop_notice.clone(),
                        region_recording: slot.region_recording.clone(),
                        capture_warning: slot.capture_warning.clone(),
                    });
                }
            }
        }
        self.publish_snapshot();
        let _serial = self.state_events.lock().expect("状态事件锁");
        for event in events {
            self.hub.publish_alert(event);
        }
    }

    /// 覆盖恢复扫描缓存（`recover_sessions` 成功路径）。
    fn set_recoveries(&self, sessions: Vec<SessionOut>) {
        *self.recoveries.lock().expect("恢复缓存锁") = sessions;
        self.publish_snapshot();
    }

    /// 从恢复缓存中移除已处理会话（收尾/丢弃成功后）。
    fn remove_recovery(&self, session_id: &str) {
        self.recoveries
            .lock()
            .expect("恢复缓存锁")
            .retain(|s| s.session_id != session_id);
        self.publish_snapshot();
    }
}

/// M16/REQ-12：管线 StopNotice → JSON 投影。
///
/// M19c REQ-3：`endpoint` 缺友好名时管线回退为 raw WASAPI 设备 ID（形如
/// `{0.0.x.00000000}.{GUID}`），默认以 `<device>` 暴露；友好名/显示器稳定标签
/// 原样保留。设备枚举 DTO（`list_render_endpoints` 等）不经过本函数，不受影响。
fn notice_out(notice: &StopNotice) -> StopNoticeOut {
    StopNoticeOut {
        code: notice.code.clone(),
        endpoint: notice.endpoint.as_deref().map(redact_notice_endpoint),
        detail: notice.detail.clone(),
    }
}

/// M19c REQ-3：raw WASAPI 设备 ID → `<device>`（REQ-1 `redact_device_id`）；
/// 其余端点标签（友好名/GDI 设备名/Monitor N）非用户数据，原样保留。
fn redact_notice_endpoint(endpoint: &str) -> String {
    if is_raw_wasapi_device_id(endpoint) {
        redact_device_id(endpoint).to_string()
    } else {
        endpoint.to_string()
    }
}

/// WASAPI IMMDevice ID 判定：`{0.0.<flow>.<实例>}.{GUID}` 形态（渲染/采集均为
/// `{0.0.` 前缀）；友好名与 GDI/DisplayConfig 设备路径不会命中该形态。
fn is_raw_wasapi_device_id(id: &str) -> bool {
    let id = id.trim();
    id.starts_with("{0.0.") && id.contains("}.{") && id.ends_with('}')
}

/// 007：唯一范围边框故障监听线程；随 manager 关闭或 CommandsState 释放自动退出。
fn spawn_border_fault_loop(
    weak_state: Weak<CommandsState>,
    mgr: Arc<RegionBorderManager>,
    rx: std::sync::mpsc::Receiver<BorderFault>,
) {
    let _ = std::thread::Builder::new()
        .name("sr-border-faults".to_string())
        .spawn(move || {
            while let Ok(fault) = rx.recv() {
                let Some(state) = weak_state.upgrade() else {
                    return;
                };
                state.handle_border_fault(&mgr, fault);
            }
        });
}

fn unwrap_slot_handles(entries: Vec<SlotEntry>) -> Vec<ActiveRoute> {
    let mut handles = Vec::with_capacity(entries.len());
    for entry in entries {
        let Some(handle) = entry.handle else {
            continue;
        };
        match Arc::try_unwrap(handle) {
            Ok(active) => handles.push(active),
            Err(_) => unreachable!("提交失败时槽句柄不得被其他线程共享"),
        }
    }
    handles
}

fn border_error_message(err: &BorderError) -> String {
    let (code, detail) = match err {
        BorderError::Unavailable(msg) => ("E_REGION_BORDER_UNAVAILABLE", msg.as_str()),
        BorderError::ConfirmTimeout(_) => ("E_REGION_BORDER_UNAVAILABLE", "边框确认超时"),
        BorderError::CleanupPending(_) => ("E_CLEANUP_UNKNOWN", "边框存在未确认清理"),
        BorderError::Fault(msg) => ("E_REGION_BORDER_UNAVAILABLE", msg.as_str()),
        BorderError::InvalidToken(_) => ("E_REGION_BORDER_UNAVAILABLE", "边框令牌已失效"),
    };
    invalid(code, redact_error_text(detail))
}

fn health_aspect_text(aspect: HealthAspect) -> &'static str {
    match aspect {
        HealthAspect::DwmDisabled => "桌面窗口管理器(DWM)不可用",
        HealthAspect::StylesMismatch => "边框窗口样式异常",
        HealthAspect::GeometryMismatch => "边框几何位置偏移",
        HealthAspect::AffinityMismatch => "捕获排除属性失效",
        HealthAspect::WindowGone => "边框窗口意外关闭",
        HealthAspect::ProbeError => "边框健康探测失败",
    }
}

/// 收尾监视线程：等待该 handle 的最终结果 → 事件；发送端失败不影响录制（REQ-31）。
fn spawn_monitor(app: AppHandle, ids: Vec<String>, handle: Arc<ActiveRoute>) {
    let label = ids.first().cloned().unwrap_or_default();
    let thread_ids = ids.clone();
    let spawned = std::thread::Builder::new()
        .name(format!("sr-route-monitor-{label}"))
        .spawn(move || loop {
            // 长超时 + 重试：等待期间无其它可观测性（wait_finalized 可重复调用）。
            match handle.wait(Duration::from_secs(3600)) {
                Err(RouteError::WaitTimeout) => continue,
                Ok(outcome) => {
                    let Some(state) = app.try_state::<Arc<CommandsState>>() else {
                        return;
                    };
                    state.sync_border_before_terminal(&thread_ids);
                    state.mark_finalized(&thread_ids, &outcome);
                    let auto_notice = {
                        let routes = state.routes.lock().expect("路由表锁");
                        thread_ids.iter().find_map(|id| {
                            let slot = routes.get(id)?;
                            let notice = slot.stop_notice.as_ref()?;
                            if matches!(notice.code.as_str(), "E_AUTO_STOP" | "E_IDLE_STOP") {
                                let name = slot
                                    .final_path
                                    .as_deref()
                                    .and_then(|p| Path::new(p).file_name())
                                    .and_then(|n| n.to_str())
                                    .unwrap_or("成品文件");
                                Some((notice.detail.clone(), name.to_string()))
                            } else {
                                None
                            }
                        })
                    };
                    if let Some((reason, file_name)) = auto_notice {
                        crate::notify_background_auto_stop(
                            &app,
                            "Screen_rec 录制已自动完成",
                            &format!("{reason}：{file_name}"),
                        );
                    }
                    return;
                }
                Err(error) => {
                    let Some(state) = app.try_state::<Arc<CommandsState>>() else {
                        return;
                    };
                    state.sync_border_before_terminal(&thread_ids);
                    // M16/REQ-12：失败分支仍携带 stop_notice（端点失效 → E_TARGET_LOST）。
                    state.mark_failed(&thread_ids, &error, handle.stop_notice());
                    return;
                }
            }
        });
    if let Err(e) = spawned {
        // 仅有事件通知缺失（录制/收尾本身不受影响）：如实记录，不伪造成路由失败。
        eprintln!("[commands] 路由监视线程启动失败（{}）：{e}", ids.join(","));
    }
}

// ─────────────────────────── 命令 ───────────────────────────

/// 快捷打开输出目录（Windows 资源管理器；零新依赖）。
#[tauri::command]
pub async fn open_directory(path: String) -> Result<(), String> {
    let trimmed = path.trim().to_string();
    if trimmed.is_empty() {
        return Err(invalid("E_INVALID_REQUEST", "目录路径为空"));
    }
    let dir = PathBuf::from(&trimmed);
    if !dir.exists() {
        std::fs::create_dir_all(&dir)
            .map_err(|e| invalid("E_INTERNAL", format!("创建目录失败：{e}")))?;
    }
    std::process::Command::new("explorer.exe")
        .arg(&dir)
        .spawn()
        .map_err(|e| invalid("E_INTERNAL", format!("打开资源管理器失败：{e}")))?;
    Ok(())
}

/// 在资源管理器中高亮定位单个成品文件（`explorer.exe /select,<path>`；零新依赖）。
#[tauri::command]
pub async fn reveal_file(path: String) -> Result<(), String> {
    let trimmed = path.trim().to_string();
    if trimmed.is_empty() {
        return Err(invalid("E_INVALID_REQUEST", "文件路径为空"));
    }
    let file = PathBuf::from(&trimmed);
    if !file.exists() {
        return Err(invalid("E_TARGET_LOST", "文件不存在或已被移动"));
    }
    std::process::Command::new("explorer.exe")
        .arg(format!("/select,{}", file.display()))
        .spawn()
        .map_err(|e| invalid("E_INTERNAL", format!("打开资源管理器失败：{e}")))?;
    Ok(())
}

/// 原生 Windows 文件夹选择框（Win32 `IFileOpenDialog` + `FOS_PICKFOLDERS`；零新依赖）。
/// 用户取消返回 `Ok(None)`。
#[tauri::command]
pub async fn pick_directory(initial: Option<String>) -> Result<Option<String>, String> {
    blocking(move || {
        use windows::core::{Interface, HSTRING};
        use windows::Win32::Foundation::ERROR_CANCELLED;
        use windows::Win32::System::Com::{
            CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER,
            COINIT_APARTMENTTHREADED,
        };
        use windows::Win32::UI::Shell::{
            FileOpenDialog, IFileOpenDialog, IShellItem, SHCreateItemFromParsingName,
            FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, SIGDN_FILESYSPATH,
        };
        unsafe {
            let com_ok = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
            let result = (|| -> Result<Option<String>, String> {
                let dialog: IFileOpenDialog =
                    CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)
                        .map_err(|e| invalid("E_INTERNAL", format!("创建文件夹选择器失败：{e}")))?;
                let opts = dialog
                    .GetOptions()
                    .map_err(|e| invalid("E_INTERNAL", format!("读取选择器选项失败：{e}")))?;
                dialog
                    .SetOptions(opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)
                    .map_err(|e| invalid("E_INTERNAL", format!("设置选择器选项失败：{e}")))?;
                if let Some(dir) = initial.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                    if PathBuf::from(dir).is_dir() {
                        let wide = HSTRING::from(dir);
                        if let Ok(folder) =
                            SHCreateItemFromParsingName::<_, _, IShellItem>(&wide, None)
                        {
                            let _ = dialog.SetFolder(&folder);
                        }
                    }
                }
                match dialog.Show(None) {
                    Ok(()) => {}
                    Err(e) if e.code() == ERROR_CANCELLED.to_hresult() => return Ok(None),
                    Err(e) => return Err(invalid("E_INTERNAL", format!("文件夹选择器失败：{e}"))),
                }
                let item = dialog
                    .GetResult()
                    .map_err(|e| invalid("E_INTERNAL", format!("读取所选目录失败：{e}")))?;
                let pwstr = item
                    .GetDisplayName(SIGDN_FILESYSPATH)
                    .map_err(|e| invalid("E_INTERNAL", format!("解析目录路径失败：{e}")))?;
                let path = pwstr.to_string().ok();
                CoTaskMemFree(Some(pwstr.0 as *const _));
                let _ = item.cast::<IShellItem>();
                Ok(path)
            })();
            if com_ok {
                CoUninitialize();
            }
            result
        }
    })
    .await
}

/// 009A AC-3：无状态只读尺寸计划（不启动捕获、不生成文件、不保存服务端票据）。
#[tauri::command]
pub async fn plan_video_sizes(
    targets: Vec<TargetIn>,
    resolution_cap: ResolutionCapIn,
) -> Result<Vec<PlannedSizeOut>, String> {
    blocking(move || {
        let monitors = monitors::list_monitors().unwrap_or_default();
        Ok(plan_video_sizes_with(
            &targets,
            resolution_cap.into(),
            &monitors,
            query_window_tentative_size,
            |hwnd| sr_enum::viewport::resolve_browser_viewport(hwnd).map(|g| (g.width, g.height)),
        ))
    })
    .await
}

fn query_window_tentative_size(hwnd: u64) -> Option<(u32, u32)> {
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
    use windows::Win32::UI::WindowsAndMessaging::{GetClientRect, IsWindow};

    if hwnd == 0 {
        return None;
    }
    let h = HWND(hwnd as usize as *mut core::ffi::c_void);
    unsafe {
        if !IsWindow(Some(h)).as_bool() {
            return None;
        }
        let mut rect = RECT::default();
        let ok = DwmGetWindowAttribute(
            h,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut rect as *mut RECT as *mut core::ffi::c_void,
            std::mem::size_of::<RECT>() as u32,
        )
        .is_ok()
            || GetClientRect(h, &mut rect).is_ok();
        if !ok {
            return None;
        }
        let w = (rect.right - rect.left).max(0) as u32;
        let h = (rect.bottom - rect.top).max(0) as u32;
        (w > 0 && h > 0).then_some((w, h))
    }
}

fn plan_video_sizes_with(
    targets: &[TargetIn],
    cap: route::ResolutionCap,
    monitors: &[monitors::MonitorEntry],
    window_size: impl Fn(u64) -> Option<(u32, u32)>,
    viewport_size: impl Fn(u64) -> Result<(u32, u32), String>,
) -> Vec<PlannedSizeOut> {
    targets
        .iter()
        .map(|target| {
            let (src, min_axis) = match target {
                TargetIn::Window { hwnd } => (
                    window_size(*hwnd)
                        .ok_or_else(|| "无法读取窗口尺寸（窗口可能已最小化或关闭）".to_string()),
                    route::VIDEO_MIN_AXIS,
                ),
                TargetIn::Viewport { hwnd } => (viewport_size(*hwnd), route::REGION_MIN_AXIS),
                TargetIn::Monitor { index } => (
                    monitors
                        .iter()
                        .find(|m| m.index == *index)
                        .map(|m| (m.width_px, m.height_px))
                        .ok_or_else(|| "未找到对应显示器".to_string()),
                    route::VIDEO_MIN_AXIS,
                ),
                TargetIn::Region { rect, .. } => (
                    (rect.w > 0 && rect.h > 0)
                        .then_some((rect.w, rect.h))
                        .ok_or_else(|| "区域尺寸无效".to_string()),
                    route::REGION_MIN_AXIS,
                ),
            };
            let (sw, sh) = match src {
                Ok(v) => v,
                Err(reason) => {
                    return PlannedSizeOut {
                        status: "unavailable",
                        source: None,
                        output: None,
                        reason: Some(reason),
                    };
                }
            };
            match route::compute_output_size(sw, sh, cap, min_axis) {
                Ok((ow, oh)) => PlannedSizeOut {
                    status: "ok",
                    source: Some(SizeInOut { w: sw, h: sh }),
                    output: Some(SizeInOut { w: ow, h: oh }),
                    reason: None,
                },
                Err(e) => PlannedSizeOut {
                    status: "unsupported",
                    source: Some(SizeInOut { w: sw, h: sh }),
                    output: None,
                    reason: Some(e.to_string()),
                },
            }
        })
        .collect()
}

/// §3.3：`probe_capabilities()`——分层探测（REQ-28）。
#[tauri::command]
pub async fn probe_capabilities() -> Result<ProbeOut, String> {
    blocking(|| Ok(probe_view(probe::probe_capabilities()))).await
}

/// §3.3：`list_targets()`——显示器 + 可见顶层窗口（REQ-1/2/3）。
#[tauri::command]
pub async fn list_targets() -> Result<TargetsOut, String> {
    blocking(|| {
        let monitors = monitors::list_monitors()
            .map_err(|e| invalid(e.code(), format!("显示器枚举失败：{e}")))?;
        let windows = window_enum::list_windows()
            .map_err(|e| invalid(e.code(), format!("窗口枚举失败：{e}")))?;
        Ok(TargetsOut {
            monitors: monitors
                .into_iter()
                .map(|m| {
                    let name = m
                        .friendly_name
                        .clone()
                        .unwrap_or_else(|| format!("Monitor {}", m.index));
                    MonitorOut {
                        index: m.index,
                        name: name.clone(),
                        width: m.width_px,
                        height: m.height_px,
                        x: m.x,
                        y: m.y,
                        primary: m.is_primary,
                        friendly_name: name,
                        gdi_device_name: m.gdi_device_name,
                        device_path: m.device_path,
                        container_id: m.container_id,
                    }
                })
                .collect(),
            windows: windows
                .into_iter()
                .map(|w| WindowOut {
                    hwnd: w.hwnd,
                    title: w.title,
                    app_name: w.app_name,
                    process_name: w.process_name,
                    pid: w.pid,
                    created_at_unix_ms: w.process_created_at,
                })
                .collect(),
        })
    })
    .await
}

/// §3.3：`list_audio_sources()`——活动音频会话快照（REQ-4）。
#[tauri::command]
pub async fn list_audio_sources() -> Result<Vec<AudioSourceOut>, String> {
    blocking(|| {
        let list = audio_sessions::list_audio_sessions()
            .map_err(|e| invalid(e.code(), format!("音频会话枚举失败：{e}")))?;
        Ok(list
            .into_iter()
            .map(|s| AudioSourceOut {
                pid: s.pid,
                created_at_unix_ms: s.process_created_at,
                process_name: s.process_name,
                app_name: s.app_name,
                active: true,
            })
            .collect())
    })
    .await
}

/// §3.3：`list_audio_devices()`——采集（麦克风）设备（REQ-16）。
#[tauri::command]
pub async fn list_audio_devices() -> Result<Vec<AudioDeviceOut>, String> {
    blocking(|| {
        let devices = sr_audio::wasapi::list_capture_devices()
            .map_err(|e| invalid("E_MIC_UNAVAILABLE", format!("采集设备枚举失败：{e:?}")))?;
        Ok(devices
            .into_iter()
            .map(|d| AudioDeviceOut {
                id: d.id,
                name: d.name,
                kind: "mic".to_string(),
                is_default: d.is_default,
            })
            .collect())
    })
    .await
}

/// M16/REQ-9：`list_render_endpoints() -> Vec<{device_id,friendly_name,mix_rate,is_active,container_id}>`。
///
/// 枚举失败返回空列表 + 日志（不阻断 UI/录制）；MTA 线程在 `sr-enum` 内执行。
#[tauri::command]
pub async fn list_render_endpoints() -> Vec<RenderEndpointOut> {
    tauri::async_runtime::spawn_blocking(
        || match sr_enum::render_endpoints::list_render_endpoints() {
            Ok(list) => list
                .into_iter()
                .map(|e| RenderEndpointOut {
                    device_id: e.device_id,
                    friendly_name: e.friendly_name,
                    mix_rate: e.mix_rate,
                    is_active: e.is_active,
                    container_id: e.container_id,
                })
                .collect(),
            Err(e) => {
                eprintln!("[commands] 渲染端点枚举失败（返回空列表）：{e}");
                Vec::new()
            }
        },
    )
    .await
    .unwrap_or_default()
}

/// M15/REQ-2：`get_endpoint_mix_rate(device_id?) -> Option<{rate,kind,device_name}>`。
///
/// `device_id=None` → 默认渲染端点（`kind="render"`）；`Some(id)` → 麦克风采集
/// 设备（`kind="capture"`）。MTA 线程在 `sr-audio` 内执行；任何失败返回 `null`
/// （UI 显示「未知」）。与 `probe_capabilities` 完全隔离：查询失败不影响能力
/// 探测/录制（捕获初始化自身还有 REQ-7 的回退）。**查询值不用于推导重采样比率。**
#[tauri::command]
pub async fn get_endpoint_mix_rate(device_id: Option<String>) -> Option<EndpointMixRateOut> {
    tauri::async_runtime::spawn_blocking(move || {
        sr_audio::wasapi::query_endpoint_mix_rate(device_id).map(|m| EndpointMixRateOut {
            rate: m.rate,
            kind: m.kind.to_string(),
            device_name: m.device_name,
        })
    })
    .await
    .ok()
    .flatten()
}

/// §3.3：`start_routes(Vec<RouteConfigIn>) -> {route_ids}`——批量启动（**全成功或回滚**，
/// 复用 sr-pipeline `start_routes`）。Ok = 各路均已「输出开始」（§3.1）。
#[tauri::command]
pub async fn start_routes(
    app: AppHandle,
    routes: Vec<RouteConfigIn>,
) -> Result<StartRoutesOut, String> {
    blocking(move || start_routes_impl(app, routes)).await
}

/// `start_routes` 的同步实现（命令层与托盘「开始」共用同一语义；P2）。
pub(crate) fn start_routes_impl(
    app: AppHandle,
    routes: Vec<RouteConfigIn>,
) -> Result<StartRoutesOut, String> {
    let settings = current_settings(&app);
    let state = Arc::clone(&app.state::<Arc<CommandsState>>());
    let (ids, handles) = state.start_video_with(routes, &settings, &RealPipeline)?;
    for (id, handle) in ids.iter().zip(handles) {
        let hub = Arc::clone(&state.hub);
        let route_id = id.clone();
        handle.set_level_sink(Arc::new(move |track_idx, rms| {
            hub.publish_level(EventOut::RouteLevel {
                id: route_id.clone(),
                track: format!("a{track_idx}"),
                rms,
            });
        }));
        spawn_monitor(app.clone(), vec![id.clone()], handle);
    }
    Ok(StartRoutesOut { route_ids: ids })
}

/// §3.3：`start_audio_only(Vec<AudioSourceSpec>) -> {route_ids}`——纯录音（REQ-19）。
///
/// `sources` 与返回的 `route_ids` 同序（每来源一条独立 WAV）；省略 `output_dir` 时取
/// 设置中的输出目录。纯录音为**一次会话**：停止任一 id 即停止全部来源（停止即成品）。
/// M14b：成功后按设置 `keep_segments` 清理/保留 `.screenrec_tmp/<session_id>`（默认清理）。
#[tauri::command]
pub async fn start_audio_only(
    app: AppHandle,
    sources: Vec<AudioSourceIn>,
    output_dir: Option<String>,
) -> Result<StartRoutesOut, String> {
    blocking(move || {
        let settings = current_settings(&app);
        let dir = resolve_output_dir(&app, output_dir);
        let state = Arc::clone(&app.state::<Arc<CommandsState>>());
        let (ids, handle) = state.start_audio_with(sources, dir, &settings, &RealPipeline)?;
        let hub = Arc::clone(&state.hub);
        let ids_for_levels = ids.clone();
        handle.set_level_sink(Arc::new(move |track_idx, rms| {
            if let Some(id) = ids_for_levels.get(track_idx) {
                hub.publish_level(EventOut::RouteLevel {
                    id: id.clone(),
                    track: "a0".to_string(),
                    rms,
                });
            }
        }));
        spawn_monitor(app.clone(), ids.clone(), handle);
        Ok(StartRoutesOut { route_ids: ids })
    })
    .await
}

/// 暂停单路（纯录音同会话共享句柄，整组同步暂停）。
#[tauri::command]
pub fn pause_route(app: AppHandle, route_id: String) -> Result<(), String> {
    set_route_paused(&app, &route_id, true)
}

/// 恢复单路继续录制。
#[tauri::command]
pub fn resume_route(app: AppHandle, route_id: String) -> Result<(), String> {
    set_route_paused(&app, &route_id, false)
}

/// 定时自动停止：设置/修改/取消路由剩余有效录制时长（secs = 0 取消定时；暂停期间冻结计数，窗口隐藏到托盘仍准时停止）。
#[tauri::command]
pub fn schedule_auto_stop(app: AppHandle, route_ids: Vec<String>, secs: u64) -> Result<(), String> {
    if route_ids.is_empty() {
        return Ok(());
    }
    let state = Arc::clone(&app.state::<Arc<CommandsState>>());
    let next_left = (secs > 0).then(|| Duration::from_secs(secs));
    let mut any_armed = false;
    {
        let mut routes = state.routes.lock().expect("路由表锁");
        for id in &route_ids {
            if let Some(slot) = routes.get_mut(id) {
                if slot.state == STATE_RECORDING || slot.state == STATE_PAUSED {
                    slot.auto_stop_left = next_left;
                    if next_left.is_some() {
                        any_armed = true;
                    }
                }
            }
        }
    }
    if any_armed
        && state
            .auto_stop_watcher
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    {
        let watcher_state = Arc::clone(&state);
        if let Err(e) = std::thread::Builder::new()
            .name("sr-auto-stop".into())
            .spawn(move || {
                let mut last = std::time::Instant::now();
                loop {
                    std::thread::sleep(Duration::from_millis(500));
                    let now = std::time::Instant::now();
                    let dt = now.saturating_duration_since(last);
                    last = now;
                    let mut due = Vec::new();
                    let mut active_timers = 0usize;
                    {
                        let mut routes = watcher_state.routes.lock().expect("路由表锁");
                        for (id, slot) in routes.iter_mut() {
                            let Some(left) = slot.auto_stop_left else {
                                continue;
                            };
                            match slot.state.as_str() {
                                STATE_RECORDING => {
                                    let rem = left.saturating_sub(dt);
                                    if rem.is_zero() {
                                        slot.auto_stop_left = None;
                                        if slot.stop_notice.is_none() {
                                            slot.stop_notice = Some(StopNoticeOut {
                                                code: "E_AUTO_STOP".to_string(),
                                                endpoint: None,
                                                detail: "已到达定时时长，已自动停止并收尾"
                                                    .to_string(),
                                            });
                                        }
                                        due.push(id.clone());
                                    } else {
                                        slot.auto_stop_left = Some(rem);
                                        active_timers += 1;
                                    }
                                }
                                STATE_PAUSED => {
                                    active_timers += 1;
                                }
                                _ => {
                                    slot.auto_stop_left = None;
                                }
                            }
                        }
                        if active_timers == 0 && due.is_empty() {
                            watcher_state
                                .auto_stop_watcher
                                .store(false, Ordering::Release);
                            break;
                        }
                    }
                    for id in due {
                        let _ = stop_route(app.clone(), id);
                    }
                }
            })
        {
            state.auto_stop_watcher.store(false, Ordering::Release);
            return Err(invalid("E_INTERNAL", format!("启动自动停止计时失败：{e}")));
        }
    }
    Ok(())
}

/// 设置画面静止自动停止阈值（秒；仅视频路生效，0 = 关闭；由捕获线程检测并优雅收尾）。
#[tauri::command]
pub fn set_idle_stop(app: AppHandle, route_ids: Vec<String>, secs: u64) -> Result<(), String> {
    if secs == 0 || route_ids.is_empty() {
        return Ok(());
    }
    let state = app.state::<Arc<CommandsState>>();
    let routes = state.routes.lock().expect("路由表锁");
    for id in route_ids {
        if let Some(handle) = routes.get(&id).and_then(|s| s.handle.as_ref()) {
            handle.set_idle_stop_secs(secs);
        }
    }
    Ok(())
}

fn set_route_paused(app: &AppHandle, route_id: &str, paused: bool) -> Result<(), String> {
    let state = app.state::<Arc<CommandsState>>();
    let want_from = if paused {
        STATE_RECORDING
    } else {
        STATE_PAUSED
    };
    let next_state = if paused {
        STATE_PAUSED
    } else {
        STATE_RECORDING
    };
    let mut affected = Vec::new();
    let handle = {
        let mut routes = state.routes.lock().expect("路由表锁");
        let slot = routes
            .get(route_id)
            .ok_or_else(|| invalid("E_ROUTE_NOT_FOUND", format!("未知路由：{route_id}")))?;
        if slot.state != want_from {
            return Ok(());
        }
        let handle = slot
            .handle
            .clone()
            .ok_or_else(|| invalid("E_ROUTE_NOT_FOUND", format!("未知路由句柄：{route_id}")))?;
        for (id, slot) in routes.iter_mut() {
            if slot
                .handle
                .as_ref()
                .map(|h| Arc::ptr_eq(h, &handle))
                .unwrap_or(false)
                && slot.state == want_from
            {
                slot.state = next_state.to_string();
                slot.revision += 1;
                affected.push(id.clone());
            }
        }
        handle
    };
    handle.set_paused(paused);
    state.publish_snapshot();
    for id in &affected {
        state.publish_current_route_state(id);
    }
    Ok(())
}

/// §3.3：`stop_route(route_id)`——返回「已请求停止」；成品就绪经 `route_finalized`（REQ-31）。
///
/// 纯录音的 N 个来源共享一次会话（同一 handle）：停止任一 id 即停止整组，簇内其余
/// id 同样进入 `stopping`（避免 UI 出现「已停止 / 仍在录制」的矛盾状态）。
#[tauri::command]
pub fn stop_route(app: AppHandle, route_id: String) -> Result<StopRouteOut, String> {
    let state = app.state::<Arc<CommandsState>>();
    let mut affected = Vec::new();
    let mut tokens = Vec::new();
    let handle = {
        let mut routes = state.routes.lock().expect("路由表锁");
        let slot = routes
            .get(&route_id)
            .ok_or_else(|| invalid("E_ROUTE_NOT_FOUND", format!("未知路由：{route_id}")))?;
        if is_terminal(&slot.state) {
            return Ok(StopRouteOut {
                route_id,
                requested: false,
            });
        }
        let handle = slot
            .handle
            .clone()
            .ok_or_else(|| invalid("E_ROUTE_NOT_FOUND", format!("未知路由句柄：{route_id}")))?;
        for (id, slot) in routes.iter_mut() {
            // 已在停止中的路由不重复发状态事件（request_stop 幂等，重复调用无副作用）。
            if slot
                .handle
                .as_ref()
                .map(|h| Arc::ptr_eq(h, &handle))
                .unwrap_or(false)
                && !is_terminal(&slot.state)
                && slot.state != STATE_STOPPING
            {
                slot.state = STATE_STOPPING.to_string();
                slot.revision += 1;
                if let Some(token) = slot.border_token {
                    tokens.push(token);
                }
                affected.push(id.clone());
            }
        }
        handle
    };
    if let Some(Ok(mgr)) = state.border_service.get() {
        for token in tokens {
            mgr.invalidate(token);
        }
    }
    handle.request_stop();
    state.publish_snapshot();
    for id in &affected {
        state.publish_current_route_state(id);
    }
    Ok(StopRouteOut {
        route_id,
        requested: true,
    })
}

/// §3.3：`stop_all()`——请求停止全部活动路由（终态路由跳过）。
#[tauri::command]
pub fn stop_all(app: AppHandle) -> Result<StopAllOut, String> {
    stop_all_impl(&app)
}

/// `stop_all` 的同步实现（命令层与托盘「停止」共用；P2）。
pub(crate) fn stop_all_impl(app: &AppHandle) -> Result<StopAllOut, String> {
    let state = app.state::<Arc<CommandsState>>();
    if let Some(flag) = state.in_flight.lock().expect("启动互斥锁").as_ref() {
        flag.store(true, Ordering::Release);
    }
    let requested = state.stop_recording_slots();
    state.publish_snapshot();
    for id in &requested {
        state.publish_current_route_state(id);
    }
    Ok(StopAllOut { requested })
}

/// 托盘「开始」（P2）：重放最近一次成功配置；无配置 → 明确错误文本（由托盘提示）。
pub(crate) fn start_from_tray(app: &AppHandle) -> Result<StartRoutesOut, String> {
    let state = app.state::<Arc<CommandsState>>();
    if state.has_active_routes() {
        return Err(invalid("E_ALREADY_RECORDING", "已有录制进行中；请先停止"));
    }
    let routes = state.last_routes().ok_or_else(|| {
        invalid(
            "E_NO_TARGET",
            "未选择录制目标：请先在主窗口选择窗口/显示器/区域并开始一次录制（托盘「开始」将复用该配置）",
        )
    })?;
    start_routes_impl(app.clone(), routes)
}

/// §3.3：`take_screenshot(request) -> {path}`——显示器/窗口/区域（REQ-5..7）。
#[tauri::command]
pub async fn take_screenshot(
    app: AppHandle,
    request: ScreenshotRequestIn,
) -> Result<ScreenshotOut, String> {
    blocking(move || {
        let dir = resolve_output_dir(&app, request.output_dir);
        std::fs::create_dir_all(&dir).map_err(|e| {
            // M19c REQ-3：目录路径默认脱敏（io 错误原因本身不含路径，原样保留）。
            invalid(
                "E_OUTPUT_UNAVAILABLE",
                format!(
                    "创建截图输出目录失败（{}）：{e}",
                    redact_path_display(Path::new(&dir))
                ),
            )
        })?;
        let saved = screenshot::take_screenshot(ScreenshotRequest {
            target: shot_target(&request.target)?,
            output_dir: PathBuf::from(dir),
        })
        .map_err(shot_error_string)?;
        Ok(ScreenshotOut {
            path: saved.path.to_string_lossy().into_owned(),
        })
    })
    .await
}

/// §3.3：`merge_recordings(paths, out) -> {out}`——异构多轨合并（REQ-23）。
///
/// 同步一次调用（无取消点）：合并进度不在本命令承载（sr-merge API 无进度钩子）。
#[tauri::command]
pub async fn merge_recordings(paths: Vec<String>, out: String) -> Result<MergeOut, String> {
    blocking(move || {
        if paths.len() < 2 {
            return Err(invalid(
                "E_MERGE_INCOMPATIBLE",
                format!("合并需要 ≥2 个输入（得到 {}）", paths.len()),
            ));
        }
        let cfg = MergeConfig {
            inputs: paths.into_iter().map(PathBuf::from).collect(),
            out: PathBuf::from(out),
        };
        let outcome = sr_merge::merge::merge_recordings(cfg).map_err(merge_error_string)?;
        Ok(MergeOut {
            out: outcome.out.to_string_lossy().into_owned(),
        })
    })
    .await
}

/// §3.3：`recover_sessions() -> {sessions}`——扫描输出目录下的崩溃残留（REQ-22）。
///
/// 新发现且**非活动**的会话额外经 Channel 发布 `recovery_found`（告警通道）。
#[tauri::command]
pub async fn recover_sessions(app: AppHandle) -> Result<RecoverSessionsOut, String> {
    blocking(move || {
        let output_dir = current_settings(&app).output_dir;
        let sessions: Vec<SessionOut> = recovery::scan_sessions(Path::new(&output_dir))
            .into_iter()
            .map(session_view)
            .collect();
        let state = app.state::<Arc<CommandsState>>();
        let previous: Vec<String> = state
            .recoveries
            .lock()
            .expect("恢复缓存锁")
            .iter()
            .map(|s| s.session_id.clone())
            .collect();
        for session in &sessions {
            if !session.active && !previous.contains(&session.session_id) {
                state.hub.publish_alert(EventOut::RecoveryFound {
                    session: session.clone(),
                });
            }
        }
        state.set_recoveries(sessions.clone());
        Ok(RecoverSessionsOut { sessions })
    })
    .await
}

/// §3.3：`finalize_session(session_id)`——崩溃残留收尾（幂等；成功后按 `keep_segments`
/// 清理/保留原段，REQ-22 + M14c）。
#[tauri::command]
pub async fn finalize_session(
    app: AppHandle,
    session_id: String,
) -> Result<FinalizeSessionOut, String> {
    blocking(move || {
        // M17/REQ-18：执行时一次读取 output_dir/keep_segments/output_container 同一快照
        // （扫描时不读取；容器设置仅作用于未完成路由）。
        // M19a：窗口标题隐私开关同快照读取（默认 false = 恢复名不含旧标题）。
        let snap = finalize_session_settings_snapshot(|| current_settings(&app));
        let dir = session_dir_for_output(&snap.output_dir, &session_id)?;
        let outcome = recovery::finalize_session_with_options_container_and_privacy(
            &dir,
            snap.keep_segments,
            snap.output_container,
            snap.include_window_title_in_filename,
        )
        .map_err(|e| recovery_error_string(&e))?;
        app.state::<Arc<CommandsState>>()
            .remove_recovery(&session_id);
        Ok(FinalizeSessionOut {
            finals: outcome
                .route_finals
                .into_iter()
                .map(|(route_id, path)| RouteFinalOut {
                    route_id,
                    path: path.to_string_lossy().into_owned(),
                })
                .collect(),
            repaired_wavs: outcome
                .repaired_wavs
                .iter()
                .map(|p| p.to_string_lossy().into_owned())
                .collect(),
        })
    })
    .await
}

/// §3.3：`discard_session(session_id)`——显式丢弃（删除会话临时目录，REQ-22）。
#[tauri::command]
pub async fn discard_session(
    app: AppHandle,
    session_id: String,
) -> Result<DiscardSessionOut, String> {
    blocking(move || {
        let dir = session_dir_for(&app, &session_id)?;
        recovery::discard_session(&dir).map_err(|e| recovery_error_string(&e))?;
        app.state::<Arc<CommandsState>>()
            .remove_recovery(&session_id);
        Ok(DiscardSessionOut {
            session_id,
            discarded: true,
        })
    })
    .await
}

/// §3.3：`subscribe(channel)`——返回当前状态快照，并把后续事件转发到该 Channel。
///
/// 转发线程：告警优先（先取告警通道），随后批量排空电平通道（REQ-31：告警不被电平
/// 饿死）；Channel 写入失败即退出（录制侧永不感知，REQ-31）。
#[tauri::command]
pub fn subscribe(app: AppHandle, channel: Channel<EventOut>) -> StateSnapshot {
    let Subscription {
        snapshot,
        alerts,
        levels,
    } = app.state::<Arc<CommandsState>>().hub.subscribe();
    if let Err(e) = spawn_forwarder(channel, alerts, levels) {
        eprintln!("[commands] Channel 转发线程启动失败：{e}");
    }
    snapshot
}

/// Channel 转发线程：告警优先 + 电平有界批量排空（≤10Hz 节流由 hub 保证）。
///
/// 发送失败（WebView 重载/销毁）只退出转发；旧接收端随之 drop，hub 在下次发布时
/// 回收失效订阅（REQ-31：发送失败不得中断录制）。
fn spawn_forwarder(
    channel: Channel<EventOut>,
    alerts: Receiver<EventOut>,
    levels: Receiver<EventOut>,
) -> std::io::Result<()> {
    std::thread::Builder::new()
        .name("sr-tauri-channel".to_string())
        .spawn(move || loop {
            // 1) 告警/状态：独立通道，优先取（50ms 轮询；电平节流上限即 100ms）。
            match alerts.recv_timeout(Duration::from_millis(50)) {
                Ok(event) => {
                    if channel.send(event).is_err() {
                        return;
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            // 2) 电平：单次最多排空 32 条（有界，避免告警被批量电平延迟）。
            for _ in 0..32 {
                match levels.try_recv() {
                    Ok(event) => {
                        if channel.send(event).is_err() {
                            return;
                        }
                    }
                    Err(_) => break,
                }
            }
        })
        .map(|_| ())
}

// ─────────────────────────── 校验 / 映射 ───────────────────────────

/// 构造带错误码的 invoke 错误文本（`CODE: 明细`；前端按前缀判别）。
pub(crate) fn invalid(code: &str, detail: impl Into<String>) -> String {
    format!("{code}: {}", detail.into())
}

/// 阻塞任务下放到阻塞线程池（长任务不得占用 UI 线程）。
pub(crate) async fn blocking<F, T>(job: F) -> Result<T, String>
where
    F: FnOnce() -> Result<T, String> + Send + 'static,
    T: Send + 'static,
{
    match tauri::async_runtime::spawn_blocking(job).await {
        Ok(result) => result,
        Err(e) => Err(invalid("E_INTERNAL", format!("后台任务执行失败：{e}"))),
    }
}

fn current_settings(app: &AppHandle) -> Settings {
    app.state::<SettingsState>().snapshot()
}

/// M17/REQ-18：恢复收尾执行时一次读取的设置快照（output_dir/keep_segments/
/// output_container 必须来自**同一** Settings 快照；不得扫描时读取、执行时再读）。
/// M19a：窗口标题隐私开关同样进入快照（恢复命名与启动命名口径一致）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FinalizeSessionSettings {
    pub output_dir: String,
    pub keep_segments: bool,
    pub output_container: sr_pipeline::naming::OutputContainer,
    pub include_window_title_in_filename: bool,
}

/// 生产读取边界（命令层与 L1 注入测试共用）：`provider` 只允许调用一次。
pub(crate) fn finalize_session_settings_snapshot(
    mut provider: impl FnMut() -> Settings,
) -> FinalizeSessionSettings {
    let s = provider();
    FinalizeSessionSettings {
        output_dir: s.output_dir,
        keep_segments: s.keep_segments,
        output_container: s.output_container,
        include_window_title_in_filename: s.include_window_title_in_filename,
    }
}

/// P2：设置 → 管线编码器覆盖（Auto → None 走 D4 链；Named → 显式名）。
pub(crate) fn encoder_override(settings: &Settings) -> Option<String> {
    match &settings.encoder {
        EncoderSetting::Auto => None,
        EncoderSetting::Named(name) => Some(name.clone()),
    }
}

/// 显式输出目录；缺省/空白 → 设置中的输出目录（REQ-24）。
pub(crate) fn resolve_output_dir(app: &AppHandle, value: Option<String>) -> String {
    value
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| current_settings(app).output_dir)
}

/// `RouteConfigIn` 列表 → 管线配置（校验：非空/画布/fps/输出目录/音轨模式，REQ-17）。
fn plan_routes(routes: Vec<RouteConfigIn>) -> Result<Vec<MultiRouteConfig>, String> {
    if routes.is_empty() {
        return Err(invalid(
            "E_INVALID_CONFIG",
            "start_routes 至少需要 1 路配置",
        ));
    }
    routes
        .into_iter()
        .enumerate()
        .map(|(i, cfg)| to_multi_route(cfg).map_err(|e| format!("{e}（routes[{i}]）")))
        .collect()
}

/// 单路配置映射（`isolated` 不得含系统音源：REQ-17 隔离=目标应用轨[+麦克风]）。
fn to_multi_route(cfg: RouteConfigIn) -> Result<MultiRouteConfig, String> {
    if cfg.video.fps == 0 {
        return Err(invalid("E_INVALID_CONFIG", "video.fps 必须 > 0"));
    }
    if cfg.output_dir.trim().is_empty() {
        return Err(invalid("E_INVALID_CONFIG", "output_dir 不得为空"));
    }
    if cfg.audio.mode == AudioMode::Isolated
        && cfg
            .audio
            .sources
            .iter()
            .any(|s| matches!(s, AudioSourceIn::System))
    {
        return Err(invalid(
            "E_INVALID_AUDIO_PLAN",
            "isolated 模式不得包含 system 音源（REQ-17：隔离=目标应用轨[+麦克风]；需要系统轨请用 all_tracks）",
        ));
    }
    // M16/REQ-13 + M18/REQ-23：端点音源适用于显示器目标；区域目标仅全音轨可选
    // （隔离模式 = 仅所选应用，不隐式加入设备混音）；窗口/纯录音拒绝不变。
    let is_region = matches!(cfg.target, TargetIn::Region { .. });
    let is_monitor = matches!(cfg.target, TargetIn::Monitor { .. });
    // 007/REQ-8：region_options 仅适用于区域目标——窗口/显示器携带非 null 选项在
    // planner 拒绝（启动前 E_INVALID_CONFIG），不静默忽略。
    if !is_region && cfg.region_options.is_some() {
        return Err(invalid(
            "E_INVALID_CONFIG",
            "region_options 仅适用于 region 目标（窗口/显示器画质恒为 hd，不接受区域选项）",
        ));
    }
    let endpoint_allowed = is_monitor || (is_region && cfg.audio.mode == AudioMode::AllTracks);
    if !endpoint_allowed
        && cfg
            .audio
            .sources
            .iter()
            .any(|s| matches!(s, AudioSourceIn::RenderEndpoint { .. }))
    {
        return Err(invalid(
            "E_INVALID_AUDIO_PLAN",
            if is_region {
                "区域隔离模式不得包含 render_endpoint 音源（REQ-23：端点仅全音轨可选；隔离=仅所选应用）"
            } else {
                "render_endpoint 音源仅适用于显示器目标（REQ-13：窗口目标隔离限制不变）"
            },
        ));
    }
    // M18/REQ-23：区域隔离模式 = 仅所选应用（不隐式系统/麦克风/端点）。
    if is_region && cfg.audio.mode == AudioMode::Isolated {
        if let Some(kind) = cfg.audio.sources.iter().find_map(|s| match s {
            AudioSourceIn::System => Some("system"),
            AudioSourceIn::Mic { .. } => Some("mic"),
            AudioSourceIn::RenderEndpoint { .. } => Some("render_endpoint"),
            AudioSourceIn::App { .. } => None,
        }) {
            return Err(invalid(
                "E_INVALID_AUDIO_PLAN",
                format!(
                    "区域隔离模式只接受 app 音源（得到 {kind}；REQ-23：隔离=仅所选应用各自独立成轨）"
                ),
            ));
        }
    }
    // M16/REQ-14 + M18/REQ-23：显示器/区域目标零音源 → 启动被拒 + 明确引导。
    if (is_monitor || is_region) && cfg.audio.sources.is_empty() {
        return Err(invalid(
            "E_INVALID_AUDIO_PLAN",
            if is_region {
                "区域目标没有任何音源：请选择至少一个应用（隔离）或系统/麦克风/端点（全音轨）（不静默录制；REQ-23）"
            } else {
                "显示器目标没有任何音源：请勾选该屏输出端点、系统音频或麦克风（不静默录制；REQ-14）"
            },
        ));
    }
    // 007/REQ-1/8：每路请求档位——区域用 region_options（缺省/None → hd）；
    // 窗口/显示器恒 hd（12M 现状；核心层 effective_video_quality 二次钉住）。cursor
    // 是唯一光标开关，不受区域选项影响（REQ-3）。
    let quality_in = match (&cfg.target, cfg.region_options) {
        (TargetIn::Region { .. }, Some(opts)) => opts.quality,
        _ => cfg.video.quality.unwrap_or_default(),
    };
    let region_quality = match quality_in {
        RegionQualityIn::Hd => route::VideoQuality::Hd,
        RegionQualityIn::Standard => route::VideoQuality::Standard,
        RegionQualityIn::High => route::VideoQuality::High,
        RegionQualityIn::Ultra => route::VideoQuality::Ultra,
        RegionQualityIn::Extreme => route::VideoQuality::Extreme,
        RegionQualityIn::Max => route::VideoQuality::Max,
    };
    Ok(MultiRouteConfig {
        target: route_target(&cfg.target)?,
        video: route::VideoCfg {
            resolution_cap: cfg.video.resolution_cap.into(),
            expected_source: cfg.video.expected_source.map(|s| (s.w, s.h)),
            fps: cfg.video.fps,
            cursor: cfg.video.cursor,
            quality: region_quality,
        },
        audio: cfg.audio.sources.iter().map(audio_source).collect(),
        output_dir: PathBuf::from(cfg.output_dir),
    })
}

/// 纯录音来源映射（REQ-19：解码器/编码器不参与）。
fn plan_audio_only(sources: Vec<AudioSourceIn>) -> Result<Vec<AudioSourceSpec>, String> {
    if sources.is_empty() {
        return Err(invalid(
            "E_INVALID_CONFIG",
            "start_audio_only 至少需要 1 个音源",
        ));
    }
    if sources
        .iter()
        .any(|s| matches!(s, AudioSourceIn::RenderEndpoint { .. }))
    {
        return Err(invalid(
            "E_INVALID_AUDIO_PLAN",
            "纯录音不接受 render_endpoint 音源（REQ-13：端点音源仅适用于显示器目标）",
        ));
    }
    Ok(sources.iter().map(audio_source).collect())
}

fn audio_source(src: &AudioSourceIn) -> AudioSourceSpec {
    match src {
        AudioSourceIn::App {
            pid,
            created_at_unix_ms,
        } => AudioSourceSpec::App {
            pid: *pid,
            created_at_unix_ms: *created_at_unix_ms,
        },
        AudioSourceIn::System => AudioSourceSpec::System,
        AudioSourceIn::Mic { device_id } => AudioSourceSpec::Mic {
            device: device_id.clone(),
        },
        AudioSourceIn::RenderEndpoint { device_id } => AudioSourceSpec::RenderEndpoint {
            device_id: device_id.clone(),
        },
    }
}

fn route_target(target: &TargetIn) -> Result<route::RouteTarget, String> {
    match target {
        TargetIn::Window { hwnd } => {
            if *hwnd == 0 {
                Err(invalid("E_TARGET_LOST", "target.hwnd 不得为 0"))
            } else {
                Ok(route::RouteTarget::Window { hwnd: *hwnd })
            }
        }
        TargetIn::Viewport { hwnd } => {
            if *hwnd == 0 {
                Err(invalid("E_TARGET_LOST", "target.hwnd 不得为 0"))
            } else {
                Ok(route::RouteTarget::Viewport { hwnd: *hwnd })
            }
        }
        TargetIn::Monitor { index } => Ok(route::RouteTarget::Monitor { index: *index }),
        TargetIn::Region {
            display_device,
            rect,
        } => {
            if rect.w == 0 || rect.h == 0 {
                return Err(invalid(
                    "E_INVALID_REGION",
                    format!("区域尺寸不得为 0（{}x{}）", rect.w, rect.h),
                ));
            }
            let device = display_device.trim();
            if device.is_empty() {
                return Err(invalid(
                    "E_TARGET_LOST",
                    "区域录制缺少 display_device（设备路径与 GDI szDevice 均不可得；拒绝用友好名代替）",
                ));
            }
            Ok(route::RouteTarget::Region {
                display_device: device.to_string(),
                rect: route::RegionRect {
                    x: rect.x,
                    y: rect.y,
                    w: rect.w,
                    h: rect.h,
                },
            })
        }
    }
}

fn shot_target(target: &TargetIn) -> Result<ShotTarget, String> {
    match target {
        TargetIn::Window { hwnd } => {
            if *hwnd == 0 {
                Err(invalid("E_TARGET_LOST", "target.hwnd 不得为 0"))
            } else {
                Ok(ShotTarget::Window { hwnd: *hwnd })
            }
        }
        TargetIn::Viewport { .. } => Err(invalid(
            "E_INVALID_REQUEST",
            "截图不支持 viewport 目标，请使用窗口或区域截图",
        )),
        TargetIn::Monitor { index } => Ok(ShotTarget::Monitor { index: *index }),
        TargetIn::Region { rect, .. } => {
            if rect.w == 0 || rect.h == 0 {
                return Err(invalid(
                    "E_INVALID_REGION",
                    format!("区域尺寸不得为 0（{}x{}）", rect.w, rect.h),
                ));
            }
            Ok(ShotTarget::Region {
                rect: ScreenRect {
                    x: rect.x,
                    y: rect.y,
                    width_px: rect.w,
                    height_px: rect.h,
                },
            })
        }
    }
}

/// 路由错误 → 规格错误码（§3.4/§3.5）。
fn route_error_code(error: &RouteError) -> &'static str {
    match error {
        RouteError::EncoderUnavailable => "E_ENCODER_UNAVAILABLE",
        RouteError::RegionSizeUnsupported { .. } => "E_ENCODER_UNAVAILABLE",
        RouteError::SourceSizeMismatch { .. } => "E_SOURCE_SIZE_MISMATCH",
        RouteError::AspectUnsupported { .. } => "E_ASPECT_UNSUPPORTED",
        RouteError::ConsentDenied => "E_CONSENT_DENIED",
        RouteError::SidecarExit { .. } => "E_SIDECAR_EXIT",
        RouteError::WaitTimeout => "E_WAIT_TIMEOUT",
        RouteError::LoopbackUnavailable { .. } => "E_LOOPBACK_UNAVAILABLE",
        RouteError::TargetInvalid { .. } => "E_TARGET_LOST",
        RouteError::CaptureFailed { .. } => "E_CAPTURE_FAILED",
        RouteError::StartFailed { .. } => "E_START_FAILED",
        RouteError::StartTimeout => "E_START_TIMEOUT",
        RouteError::FinalizeFailed { .. } => "E_FINALIZE_FAILED",
        RouteError::DiskFull { .. } => "E_DISK_FULL",
        RouteError::Internal { .. } => "E_INTERNAL",
    }
}

/// 去掉 Display 文本里的 `CODE: ` 前缀（错误码在事件/错误串里已单列）。
fn strip_code_prefix(text: &str) -> String {
    match text.split_once(": ") {
        Some((prefix, rest)) if prefix.starts_with("E_") => rest.to_string(),
        _ => text.to_string(),
    }
}

// ─────────────────── M19c/REQ-3：错误串边界脱敏（specs/005-log-redaction.md） ───────────────────
//
// 边界原则：内部 `RouteError`/`ShotError`/`MergeError`/`RecoveryError` 保留原始路径
// （恢复/校验语义与既有测试依赖）；仅在 src-tauri → UI/stderr 字符串边界脱敏——
// 结构化路径字段用 [`redact_path_display`]，上游 raw detail 兜底扫描绝对路径子串
// （[`scrub_absolute_paths`]），已知路径优先精确替换（REQ-1 `redact_text_known_paths`）。
// `E_*` 错误码与退出码等其余文本不动；`SR_DIAG_PATHS=1` 恢复完整路径（REQ-4）。

/// 边界脱敏核心（纯函数；`verbose` 显式传入便于测试，不读进程环境）。
/// `known` 为调用方可提供的已知路径（输入/输出/会话目录等），先精确替换再兜底扫描。
fn redact_error_text_with(text: &str, known: &[&Path], verbose: bool) -> String {
    if verbose {
        return text.to_string();
    }
    let replaced = if known.is_empty() {
        text.to_string()
    } else {
        redact_text_known_paths(text, known)
    };
    redact_text_paths(&replaced)
}

/// 运行期边界脱敏（读 `SR_DIAG_PATHS`，REQ-4）：无已知路径上下文时使用。
fn redact_error_text(text: &str) -> String {
    redact_error_text_with(text, &[], paths_verbose())
}

/// 运行期边界脱敏：已知路径（display + 正斜杠形式）优先精确替换。
fn redact_error_text_known<'a>(text: &str, known: &[&'a Path]) -> String {
    redact_error_text_with(text, known, paths_verbose())
}

/// 路径渲染（运行期）：默认 [`redact_path`]（保留 basename/`.screenrec_tmp` 会话
/// 后缀）；`SR_DIAG_PATHS=1` 恢复完整路径（REQ-4）。
fn redact_path_display(path: &Path) -> String {
    if paths_verbose() {
        path.display().to_string()
    } else {
        redact_path(path)
    }
}

/// 兜底扫描（纯函数）：把文本中残余的绝对路径子串逐段替换为 [`redact_path`] 结果。
///
/// 触发形态：盘符 `X:\`、`X:/`（前一字符为字母/数字时不视作起点），UNC/设备
/// `\\`（含 `\\?\` verbatim、`\\.\` 设备名、`\\server\share`）。路径子串延续到
/// 空白/引号/括号（含全角）/非法文件名字符为止——Windows 文件名不得包含
/// `" | < > *`（`?` 随 `\\?\` verbatim 前缀一并消费），故这些字符必然是错误
/// 文本的分隔而非路径的一部分。
/// `format!("{path:?}")` 的转义反斜杠（`\\`）与中英文路径组件均被完整消费；
/// 不匹配任何形态的文本原样保留，对任何输入不 panic。
pub(crate) fn scrub_absolute_paths(text: &str) -> String {
    redact_text_paths(text)
}

/// 路由错误消息（去前缀；事件里 code 已单列）。
/// M19c REQ-3：内部 `RouteError` 的 detail 保留原始路径，转 UI 字符串时在此
/// 边界脱敏（错误码分类 `route_error_code` 基于类型化错误，先于本渲染执行）。
fn route_error_message(error: &RouteError) -> String {
    strip_code_prefix(&redact_error_text(&error.to_string()))
}

pub(crate) fn shot_error_string(error: ShotError) -> String {
    let code = match &error {
        ShotError::TargetMinimized => "E_TARGET_MINIMIZED",
        ShotError::TargetInvalid { .. } | ShotError::MonitorIndexOutOfRange { .. } => {
            "E_TARGET_LOST"
        }
        ShotError::EmptyRegion { .. } => "E_INVALID_REGION",
        ShotError::CaptureUnavailable { .. } => "E_CAPTURE_UNAVAILABLE",
        ShotError::CaptureTimeout { .. } => "E_CAPTURE_TIMEOUT",
        ShotError::OutputWriteFailed { .. } => "E_OUTPUT_UNAVAILABLE",
        ShotError::Internal { .. } => "E_INTERNAL",
    };
    // M19c REQ-3：结构化输出路径作已知路径优先替换（detail 可能复述该路径）。
    let known: Vec<&Path> = match &error {
        ShotError::OutputWriteFailed { path, .. } => vec![path.as_path()],
        _ => Vec::new(),
    };
    invalid(
        code,
        redact_error_text_known(&strip_code_prefix(&error.to_string()), &known),
    )
}

/// M19c REQ-3：MergeError → UI 错误串（边界脱敏；`E_*` 码与可诊断原因保留，
/// 输入/输出路径及 stderr 尾部中的原始路径不外泄。即使上游已内部脱敏，此处
/// 仍兜底重扫——边界不假设上游行为）。
fn merge_error_string(error: MergeError) -> String {
    match error {
        MergeError::InvalidInput { input, detail } => invalid(
            "E_MERGE_INCOMPATIBLE",
            format!(
                "输入不可用（{}）：{}",
                redact_path_display(&input),
                redact_error_text_known(&detail, &[&input]),
            ),
        ),
        MergeError::OutputUnavailable { out, detail } => invalid(
            "E_OUTPUT_UNAVAILABLE",
            format!(
                "输出不可用（{}）：{}",
                redact_path_display(&out),
                redact_error_text_known(&detail, &[&out]),
            ),
        ),
        MergeError::SidecarFailed { detail } => invalid(
            "E_SIDECAR_EXIT",
            format!("合并失败：{}", redact_error_text(&detail)),
        ),
        MergeError::Cancelled { detail } => invalid("E_CANCELLED", redact_error_text(&detail)),
    }
}

/// M19c REQ-3：RecoveryError → UI 错误串（边界脱敏；会话目录保留
/// `.screenrec_tmp\<session_id>` 后缀维持可诊断性，父目录/用户名不外泄）。
fn recovery_error_string(error: &recovery::RecoveryError) -> String {
    match error {
        recovery::RecoveryError::NotFound { dir } => invalid(
            "E_SESSION_NOT_FOUND",
            format!("会话不存在：{}", redact_path_display(dir)),
        ),
        recovery::RecoveryError::Active { session_id } => invalid(
            "E_SESSION_ACTIVE",
            format!("会话仍在写入（拒绝收尾）：{session_id}"),
        ),
        recovery::RecoveryError::NoUsableSegments { detail } => {
            invalid("E_RECOVERY_FAILED", redact_error_text(detail))
        }
        recovery::RecoveryError::RecoveryFailed { detail } => {
            invalid("E_RECOVERY_FAILED", redact_error_text(detail))
        }
    }
}

/// 会话 id 合法性（只允许单一路径分量；收尾/丢弃会删改磁盘，禁止穿越）。
fn validate_session_id(session_id: &str) -> Result<(), String> {
    let bad = session_id.is_empty()
        || session_id == "."
        || session_id.contains("..")
        || session_id.chars().any(|c| {
            c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
        });
    if bad {
        // M19c REQ-3：回显用户输入前兜底扫描，防止前端误传本地绝对路径进入错误串。
        return Err(invalid(
            "E_INVALID_SESSION_ID",
            redact_error_text(&format!("非法会话 id：{session_id:?}")),
        ));
    }
    Ok(())
}

/// 会话目录（`<输出目录>/.screenrec_tmp/<session_id>`，REQ-24/D12）。
fn session_dir_for(app: &AppHandle, session_id: &str) -> Result<PathBuf, String> {
    let output_dir = current_settings(app).output_dir;
    session_dir_for_output(&output_dir, session_id)
}

/// 会话目录（显式输出目录快照；M17/REQ-18：恢复收尾与 output_dir 同一次读取）。
fn session_dir_for_output(output_dir: &str, session_id: &str) -> Result<PathBuf, String> {
    validate_session_id(session_id)?;
    Ok(naming::session_tmp_dir(Path::new(output_dir), session_id))
}

fn is_terminal(state: &str) -> bool {
    state == STATE_FINALIZED || state == STATE_FAILED
}

fn session_view(session: recovery::RecoverableSession) -> SessionOut {
    let recovery::RecoverableSession {
        session_id,
        dir,
        manifest,
        sealed_segments,
        tail_segment,
        active,
    } = session;
    let routes = manifest
        .as_ref()
        .map(|m| {
            m.routes
                .iter()
                .map(|r| SessionRouteOut {
                    route_id: r.route_id.clone(),
                    name: r.identity.name.clone(),
                    streams: r.streams.clone(),
                    state: r.state.clone(),
                    segments: r.segments.len(),
                    final_path: r
                        .final_path
                        .as_ref()
                        .map(|p| p.to_string_lossy().into_owned()),
                })
                .collect()
        })
        .unwrap_or_default();
    SessionOut {
        session_id,
        dir: dir.to_string_lossy().into_owned(),
        created_at: manifest.as_ref().map(|m| m.created_at_unix_ms).unwrap_or(0),
        active,
        manifest_ok: manifest.is_some(),
        routes,
        sealed_segments: sealed_segments
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect(),
        tail_segment: tail_segment
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned()),
    }
}

fn probe_view(caps: ProbeCapabilities) -> ProbeOut {
    let ProbeCapabilities {
        os_build,
        os_supported,
        encoders,
        selected_encoder,
        loopback,
        mic,
        wgc,
        canvas_limits,
    } = caps;
    ProbeOut {
        os_build,
        os_supported,
        encoders: encoders
            .into_iter()
            .map(|e| EncoderOut {
                name: e.name,
                init_ok: e.init_ok,
                // M19c REQ-3：探测明细可能携带工具解析完整路径（ToolResolveError
                // Display 保持原样，REQ-5——仅在转 UI DTO 的边界脱敏）。
                detail: redact_error_text(&e.detail),
            })
            .collect(),
        selected_encoder,
        loopback_ok: loopback.status == LayerStatus::Ok,
        mic_privacy: mic.status == LayerStatus::Ok,
        wgc_ok: wgc.status == LayerStatus::Ok,
        canvas_limits: CanvasLimitsOut {
            max_width: canvas_limits.max_width,
            max_height: canvas_limits.max_height,
        },
        layers: LayersOut {
            loopback: LayerOut {
                status: layer_status(loopback.status).to_string(),
                detail: redact_error_text(&loopback.detail),
            },
            mic: LayerOut {
                status: layer_status(mic.status).to_string(),
                detail: redact_error_text(&mic.detail),
            },
            wgc: LayerOut {
                status: layer_status(wgc.status).to_string(),
                detail: redact_error_text(&wgc.detail),
            },
        },
    }
}

fn layer_status(status: LayerStatus) -> &'static str {
    match status {
        LayerStatus::Ok => "ok",
        LayerStatus::Denied => "denied",
        LayerStatus::Timeout => "timeout",
        LayerStatus::Canceled => "canceled",
        LayerStatus::Unavailable => "unavailable",
        LayerStatus::Failed => "failed",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// P2：设置编码器 → 管线覆盖值的映射（Auto → None；Named 原样透传）。
    #[test]
    fn encoder_setting_maps_to_pipeline_override() {
        let mut s = Settings::default();
        assert_eq!(encoder_override(&s), None, "Auto 应走 D4 探测链");
        s.encoder = EncoderSetting::Named("h264_mf".to_string());
        assert_eq!(
            encoder_override(&s).as_deref(),
            Some("h264_mf"),
            "显式编码器应透传"
        );
    }

    /// P2：托盘「开始」在无最近配置时保持显式空态（命令层据此给出明确提示）。
    #[test]
    fn tray_start_without_selection_is_explicitly_empty() {
        let state = CommandsState::new();
        assert!(state.last_routes().is_none(), "无历史启动 → 无选中目标");
        assert!(!state.has_active_routes(), "初始无活动路由");
    }

    // ─────────────────── M19b1/REQ-1：route_counts 快照统计 ───────────────────

    fn insert_route_state(state: &CommandsState, id: &str, route_state: &str) {
        state.routes.lock().expect("路由表锁").insert(
            id.to_string(),
            RouteSlot {
                handle: None,
                state: route_state.to_string(),
                revision: 1,
                final_path: None,
                stop_notice: None,
                border_token: None,
                region_recording: None,
                capture_warning: None,
                auto_stop_left: None,
            },
        );
    }

    #[test]
    fn unit_route_counts_empty() {
        let state = CommandsState::new();
        assert_eq!(
            state.route_counts(),
            RouteCounts {
                recording: 0,
                stopping: 0
            }
        );
    }

    #[test]
    fn unit_route_counts_recording_and_stopping_by_route_id() {
        let state = CommandsState::new();
        insert_route_state(&state, "route-1", STATE_RECORDING);
        insert_route_state(&state, "route-2", STATE_RECORDING);
        insert_route_state(&state, "route-3", STATE_STOPPING);
        assert_eq!(
            state.route_counts(),
            RouteCounts {
                recording: 2,
                stopping: 1
            },
            "REQ-1：按 route id 分别统计 recording/stopping"
        );
        assert!(
            state.routes.try_lock().is_ok(),
            "REQ-1：route_counts 返回前必须释放路由锁"
        );
    }

    #[test]
    fn unit_route_counts_excludes_terminal_states() {
        let state = CommandsState::new();
        insert_route_state(&state, "route-1", STATE_RECORDING);
        insert_route_state(&state, "route-2", STATE_STOPPING);
        insert_route_state(&state, "route-3", STATE_FINALIZED);
        insert_route_state(&state, "route-4", STATE_FAILED);
        assert_eq!(
            state.route_counts(),
            RouteCounts {
                recording: 1,
                stopping: 1
            },
            "REQ-1：终态 finalized/failed 不计入"
        );
    }

    #[test]
    fn unit_route_counts_unknown_non_terminal_is_conservatively_recording() {
        let state = CommandsState::new();
        insert_route_state(&state, "route-1", "finalizing");
        assert_eq!(
            state.route_counts(),
            RouteCounts {
                recording: 1,
                stopping: 0
            },
            "REQ-1：未知非终态不得漏计（保守归入 recording）"
        );
    }

    /// M17/REQ-18：恢复收尾执行时只读取一次设置快照；三字段必须来自同一快照。
    #[test]
    fn unit_commands_recovery_settings_snapshot_once() {
        use sr_pipeline::naming::OutputContainer;
        use std::cell::Cell;

        let calls = Cell::new(0usize);
        let mut first = Settings::default();
        first.output_dir = r"D:\first".to_string();
        first.keep_segments = true;
        first.output_container = OutputContainer::Mp4;
        first.include_window_title_in_filename = true;
        let mut second = Settings::default();
        second.output_dir = r"E:\second".to_string();
        second.keep_segments = false;
        second.output_container = OutputContainer::Mkv;
        second.include_window_title_in_filename = false;

        let snap = finalize_session_settings_snapshot(|| {
            calls.set(calls.get() + 1);
            if calls.get() == 1 {
                first.clone()
            } else {
                second.clone()
            }
        });
        assert_eq!(
            calls.get(),
            1,
            "REQ-18：Settings 快照提供者总共只能调用一次（扫描/执行不得各读一次）"
        );
        assert_eq!(
            snap,
            FinalizeSessionSettings {
                output_dir: r"D:\first".to_string(),
                keep_segments: true,
                output_container: OutputContainer::Mp4,
                include_window_title_in_filename: true,
            },
            "REQ-18：output_dir/keep_segments/output_container（及 M19a 隐私开关）必须来自同一快照"
        );
    }

    #[test]
    fn route_config_in_parses_window_isolated_json() {
        let json = r#"{
            "target": { "kind": "window", "hwnd": 66052 },
            "video": { "canvas_w": 1920, "canvas_h": 1080, "fps": 30, "cursor": true },
            "audio": {
                "mode": "isolated",
                "sources": [
                    { "kind": "app", "pid": 1234, "created_at_unix_ms": 1700000000000 }
                ]
            },
            "output_dir": "C:\\Rec"
        }"#;
        let cfg: RouteConfigIn = serde_json::from_str(json).expect("window/isolated JSON 应可解析");
        assert_eq!(cfg.target, TargetIn::Window { hwnd: 66052 });
        assert_eq!(cfg.audio.mode, AudioMode::Isolated);
        let planned = plan_routes(vec![cfg]).expect("计划应合法");
        assert_eq!(planned.len(), 1);
        assert_eq!(
            planned[0].target,
            route::RouteTarget::Window { hwnd: 66052 }
        );
        assert_eq!(planned[0].audio.len(), 1, "isolated 应恰 1 条应用轨");
        match &planned[0].audio[0] {
            AudioSourceSpec::App {
                pid,
                created_at_unix_ms,
            } => {
                assert_eq!(*pid, 1234);
                assert_eq!(*created_at_unix_ms, 1_700_000_000_000);
            }
            other => panic!("应映射为 App 音源（得到 {other:?}）"),
        }
        assert_eq!(
            planned[0].video.resolution_cap,
            route::ResolutionCap::Original
        );
        assert_eq!(planned[0].video.fps, 30);
    }

    #[test]
    fn route_config_in_parses_monitor_all_tracks_json() {
        let json = r#"{
            "target": { "kind": "monitor", "index": 0 },
            "video": { "canvas_w": 1280, "canvas_h": 720, "fps": 60 },
            "audio": {
                "mode": "all_tracks",
                "sources": [
                    { "kind": "system" },
                    { "kind": "mic", "device_id": "mic-1" }
                ]
            },
            "output_dir": "D:\\out"
        }"#;
        let cfg: RouteConfigIn =
            serde_json::from_str(json).expect("monitor/all_tracks JSON 应可解析");
        assert!(cfg.video.cursor, "cursor 缺省应为 true（REQ-11 默认开）");
        let planned = plan_routes(vec![cfg]).expect("计划应合法");
        assert_eq!(planned[0].target, route::RouteTarget::Monitor { index: 0 });
        assert_eq!(planned[0].audio.len(), 2, "all_tracks 应保留 2 条独立轨");
        assert!(
            matches!(&planned[0].audio[0], AudioSourceSpec::System),
            "第 1 轨应为系统音源"
        );
        match &planned[0].audio[1] {
            AudioSourceSpec::Mic { device } => assert_eq!(device, "mic-1"),
            other => panic!("第 2 轨应为麦克风（得到 {other:?}）"),
        }
    }

    #[test]
    fn route_config_in_parses_render_endpoint_json() {
        let json = r#"{
            "target": { "kind": "monitor", "index": 0 },
            "video": { "canvas_w": 1280, "canvas_h": 720, "fps": 30 },
            "audio": {
                "mode": "all_tracks",
                "sources": [
                    { "kind": "render_endpoint", "device_id": "ep-display" },
                    { "kind": "system" }
                ]
            },
            "output_dir": "C:\\out"
        }"#;
        let cfg: RouteConfigIn = serde_json::from_str(json).expect("render_endpoint JSON 可解析");
        let planned = plan_routes(vec![cfg]).expect("显示器 + 端点计划应合法");
        assert_eq!(
            planned[0].audio[0],
            AudioSourceSpec::RenderEndpoint {
                device_id: "ep-display".into()
            },
            "REQ-11：JSON kind=render_endpoint → AudioSourceSpec::RenderEndpoint"
        );
        assert_eq!(planned[0].audio.len(), 2);
    }

    #[test]
    fn invalid_plans_are_rejected_with_codes() {
        let base = RouteConfigIn {
            target: TargetIn::Monitor { index: 0 },
            video: VideoCfgIn {
                canvas_w: 640,
                canvas_h: 360,
                resolution_cap: ResolutionCapIn::Original,
                expected_source: None,
                fps: 30,
                cursor: false,
                quality: None,
            },
            audio: AudioPlanIn {
                mode: AudioMode::Isolated,
                sources: vec![AudioSourceIn::System],
            },
            output_dir: "C:\\out".to_string(),
            region_options: None,
        };
        let err = plan_routes(vec![base.clone()]).expect_err("isolated + system 应被拒绝");
        assert!(err.contains("E_INVALID_AUDIO_PLAN"), "得到 {err}");

        let err = plan_routes(Vec::new()).expect_err("空批次应被拒绝");
        assert!(err.contains("E_INVALID_CONFIG"), "得到 {err}");

        let mut zero_fps = base.clone();
        zero_fps.audio.sources.clear();
        zero_fps.video.fps = 0;
        let err = plan_routes(vec![zero_fps]).expect_err("fps=0 应被拒绝");
        assert!(err.contains("E_INVALID_CONFIG"), "得到 {err}");

        let mut zero_hwnd = base;
        zero_hwnd.audio.sources.clear();
        zero_hwnd.target = TargetIn::Window { hwnd: 0 };
        let err = plan_routes(vec![zero_hwnd]).expect_err("hwnd=0 应被拒绝");
        assert!(err.contains("E_TARGET_LOST"), "得到 {err}");

        let err = plan_audio_only(Vec::new()).expect_err("纯录音空来源应被拒绝");
        assert!(err.contains("E_INVALID_CONFIG"), "得到 {err}");
    }

    #[test]
    fn event_payload_shapes_match_frontend_contract() {
        let state = EventOut::RouteState {
            id: "route-1".to_string(),
            state: "recording".to_string(),
            revision: 1,
            stop_notice: None,
            region_recording: None,
            capture_warning: None,
        };
        assert_eq!(
            serde_json::to_value(&state).expect("serialize"),
            serde_json::json!({ "event": "route_state", "id": "route-1", "state": "recording", "revision": 1 })
        );

        let level = EventOut::RouteLevel {
            id: "route-1".to_string(),
            track: "a0".to_string(),
            rms: 0.25,
        };
        assert_eq!(
            serde_json::to_value(&level).expect("serialize"),
            serde_json::json!({ "event": "route_level", "id": "route-1", "track": "a0", "rms": 0.25 })
        );

        let error = EventOut::RouteError {
            id: "route-2".to_string(),
            code: "E_TARGET_LOST".to_string(),
            message: "窗口已关闭".to_string(),
            severity: "error".to_string(),
            revision: 2,
            stop_notice: None,
            region_recording: None,
            capture_warning: None,
        };
        assert_eq!(
            serde_json::to_value(&error).expect("serialize"),
            serde_json::json!({
                "event": "route_error",
                "id": "route-2",
                "code": "E_TARGET_LOST",
                "message": "窗口已关闭",
                "severity": "error",
                "revision": 2
            })
        );

        let finalized = EventOut::RouteFinalized {
            id: "route-3".to_string(),
            path: "C:\\out\\a.mkv".to_string(),
            revision: 3,
            stop_notice: None,
            region_recording: None,
            capture_warning: None,
        };
        assert_eq!(
            serde_json::to_value(&finalized).expect("serialize"),
            serde_json::json!({ "event": "route_finalized", "id": "route-3", "path": "C:\\out\\a.mkv", "revision": 3 })
        );

        let session = SessionOut {
            session_id: "sess-1".to_string(),
            dir: "C:\\out\\.screenrec_tmp\\sess-1".to_string(),
            created_at: 1,
            active: false,
            manifest_ok: true,
            routes: Vec::new(),
            sealed_segments: Vec::new(),
            tail_segment: None,
        };
        let found = EventOut::RecoveryFound { session };
        let value = serde_json::to_value(&found).expect("serialize");
        assert_eq!(value["event"], "recovery_found");
        assert_eq!(value["session"]["session_id"], "sess-1");
    }

    #[test]
    fn route_error_code_and_message_are_separated() {
        let e = RouteError::TargetInvalid {
            detail: "窗口已关闭".to_string(),
        };
        assert_eq!(route_error_code(&e), "E_TARGET_LOST");
        assert_eq!(route_error_message(&e), "窗口已关闭");

        let e = RouteError::EncoderUnavailable;
        assert_eq!(route_error_code(&e), "E_ENCODER_UNAVAILABLE");
        assert_eq!(route_error_message(&e), "无可用编码器");

        let e = RouteError::StartTimeout;
        assert_eq!(route_error_code(&e), "E_START_TIMEOUT");
        assert!(route_error_message(&e).contains("启动期限"));
    }

    #[test]
    fn session_id_validation_rejects_traversal_and_separators() {
        assert!(validate_session_id("20261017_101500_0").is_ok());
        for bad in [
            "", ".", "..", "../evil", "a/b", "a\\b", "C:evil", "a*b", "a\nb",
        ] {
            assert!(validate_session_id(bad).is_err(), "{bad:?} 应被拒绝");
        }
    }

    #[test]
    fn snapshot_round_trips_route_state() {
        let snapshot = StateSnapshot {
            routes: vec![RouteStateOut {
                id: "route-1".to_string(),
                state: "finalized".to_string(),
                revision: 2,
                final_path: Some("C:\\out\\x.mkv".to_string()),
                stop_notice: None,
                region_recording: None,
                capture_warning: None,
            }],
            recovery: Vec::new(),
        };
        let value = serde_json::to_value(&snapshot).expect("serialize");
        assert_eq!(value["routes"][0]["id"], "route-1");
        assert_eq!(value["routes"][0]["state"], "finalized");
        assert_eq!(value["routes"][0]["final_path"], "C:\\out\\x.mkv");
        assert_eq!(value["recovery"], serde_json::json!([]));
    }

    /// REQ-31：订阅入口返回快照；告警与电平经同一 Channel 送达且互不阻塞。
    #[test]
    fn channel_forwarder_delivers_alerts_and_levels() {
        let hub: ChannelHub<StateSnapshot, EventOut, EventOut> = ChannelHub::new(StateSnapshot {
            routes: vec![RouteStateOut {
                id: "route-0".to_string(),
                state: STATE_RECORDING.to_string(),
                revision: 1,
                final_path: None,
                stop_notice: None,
                region_recording: None,
                capture_warning: None,
            }],
            recovery: Vec::new(),
        });
        let subscription = hub.subscribe();
        assert_eq!(subscription.snapshot.routes.len(), 1, "订阅应携带当前快照");

        let received: Arc<Mutex<Vec<serde_json::Value>>> = Arc::new(Mutex::new(Vec::new()));
        let sink = received.clone();
        let channel = Channel::<EventOut>::new(move |body| {
            let json = match body {
                tauri::ipc::InvokeResponseBody::Json(json) => json,
                _ => return Ok(()),
            };
            if let Ok(value) = serde_json::from_str::<serde_json::Value>(&json) {
                sink.lock().expect("接收端锁").push(value);
            }
            Ok(())
        });
        spawn_forwarder(channel, subscription.alerts, subscription.levels).expect("转发线程应启动");

        hub.publish_level(EventOut::RouteLevel {
            id: "route-1".to_string(),
            track: "a0".to_string(),
            rms: 0.5,
        });
        hub.publish_alert(EventOut::RouteState {
            id: "route-1".to_string(),
            state: STATE_RECORDING.to_string(),
            revision: 1,
            stop_notice: None,
            region_recording: None,
            capture_warning: None,
        });

        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        loop {
            let events = received.lock().expect("接收端锁").clone();
            let has_level = events.iter().any(|e| e["event"] == "route_level");
            let has_state = events.iter().any(|e| e["event"] == "route_state");
            if has_level && has_state {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "告警与电平都应经 Channel 送达（得到 {events:?}）"
            );
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    // ── M16/REQ-11/13：音源校验与端点拒绝矩阵 ──

    fn base_route(target: TargetIn, mode: AudioMode, sources: Vec<AudioSourceIn>) -> RouteConfigIn {
        RouteConfigIn {
            target,
            video: VideoCfgIn {
                canvas_w: 640,
                canvas_h: 360,
                resolution_cap: ResolutionCapIn::Original,
                expected_source: None,
                fps: 30,
                cursor: false,
                quality: None,
            },
            audio: AudioPlanIn { mode, sources },
            output_dir: "C:\\out".to_string(),
            region_options: None,
        }
    }

    #[test]
    fn unit_commands_audio_source_validation_render_endpoint() {
        let endpoint = AudioSourceIn::RenderEndpoint {
            device_id: "ep-display".to_string(),
        };
        // 显示器 + endpoint：接受并映射为 RenderEndpoint 音源（实际勾选）。
        let planned = plan_routes(vec![base_route(
            TargetIn::Monitor { index: 0 },
            AudioMode::AllTracks,
            vec![endpoint.clone()],
        )])
        .expect("显示器 + 端点应被接受");
        assert_eq!(
            planned[0].audio,
            vec![AudioSourceSpec::RenderEndpoint {
                device_id: "ep-display".into()
            }]
        );

        // 窗口目标 + endpoint：拒绝（REQ-13：窗口目标的隔离限制不变）。
        let err = plan_routes(vec![base_route(
            TargetIn::Window { hwnd: 42 },
            AudioMode::AllTracks,
            vec![endpoint.clone()],
        )])
        .expect_err("窗口 + 端点必须拒绝");
        assert!(err.contains("E_INVALID_AUDIO_PLAN"), "得到 {err}");

        // 纯录音 + endpoint：拒绝（REQ-13）。
        let err = plan_audio_only(vec![endpoint]).expect_err("纯录音不接受端点音源");
        assert!(err.contains("E_INVALID_AUDIO_PLAN"), "得到 {err}");

        // 显示器零音源：拒绝 + 端点选项引导（REQ-14）。
        let err = plan_routes(vec![base_route(
            TargetIn::Monitor { index: 0 },
            AudioMode::AllTracks,
            Vec::new(),
        )])
        .expect_err("显示器零音源必须拒绝");
        assert!(err.contains("E_INVALID_AUDIO_PLAN"), "得到 {err}");
        assert!(
            err.contains("端点") && err.contains("系统"),
            "提示应包含端点/系统音源选项引导（得到 {err}）"
        );

        // 命令层保留 endpoint + system 两条（去重发生在管线启动、按实际 ID）。
        let planned = plan_routes(vec![base_route(
            TargetIn::Monitor { index: 0 },
            AudioMode::AllTracks,
            vec![
                AudioSourceIn::RenderEndpoint {
                    device_id: "ep-display".into(),
                },
                AudioSourceIn::System,
            ],
        )])
        .expect("端点 + 系统应被接受");
        assert_eq!(
            planned[0].audio.len(),
            2,
            "REQ-13：去重时机在管线启动（按实际 device_id），命令层不得提前丢弃"
        );
    }

    #[test]
    fn unit_commands_isolated_system_still_rejected() {
        let err = plan_routes(vec![base_route(
            TargetIn::Window { hwnd: 42 },
            AudioMode::Isolated,
            vec![AudioSourceIn::System],
        )])
        .expect_err("isolated + system 拒绝行为不变");
        assert!(err.contains("E_INVALID_AUDIO_PLAN"), "得到 {err}");
    }

    // ── M16/REQ-12：快照/终态串行化与 stop_notice 载荷 ──

    fn video_finalized(path: &str, notice: Option<StopNotice>) -> RouteOutcome {
        RouteOutcome::Video(route::Finalized {
            final_path: PathBuf::from(path),
            segment_list: PathBuf::from("C:\\out\\segments.ffconcat"),
            segments: Vec::new(),
            stop_notice: notice,
        })
    }

    fn insert_recording(state: &CommandsState, id: &str) {
        insert_route_state(state, id, STATE_RECORDING);
    }

    #[test]
    fn unit_commands_commit_route_slots_is_atomic_and_recording() {
        let state = CommandsState::new();
        state
            .commit_route_slots(&[("route-1".to_string(), None), ("route-2".to_string(), None)])
            .expect("首批应一次入槽");
        let routes = state.routes.lock().expect("路由表锁");
        assert_eq!(routes.len(), 2);
        assert!(routes.values().all(|slot| slot.state == STATE_RECORDING));
        drop(routes);

        insert_recording(&state, "route-3");
        let err = state
            .commit_route_slots(&[("route-3".to_string(), None), ("route-4".to_string(), None)])
            .expect_err("任一槽冲突即整批拒绝");
        assert!(err.contains("E_INTERNAL"), "得到 {err}");
        let routes = state.routes.lock().expect("路由表锁");
        assert_eq!(routes.len(), 3, "冲突批次不得部分插入 route-4");
        assert!(!routes.contains_key("route-4"));
    }

    #[test]
    fn unit_commands_stop_recording_slots_only_recording_and_empty_on_repeat() {
        let state = CommandsState::new();
        insert_route_state(&state, "route-1", STATE_RECORDING);
        insert_route_state(&state, "route-2", STATE_STOPPING);
        insert_route_state(&state, "route-3", "finalizing");
        insert_route_state(&state, "route-4", STATE_FINALIZED);

        let first = state.stop_recording_slots();
        assert_eq!(first, vec!["route-1".to_string()]);
        assert!(state.stop_recording_slots().is_empty(), "重复扫描应为空");
        let routes = state.routes.lock().expect("路由表锁");
        assert_eq!(routes["route-1"].state, STATE_STOPPING);
        assert_eq!(routes["route-2"].state, STATE_STOPPING);
        assert_eq!(routes["route-3"].state, "finalizing");
    }

    #[test]
    fn unit_commands_publish_current_route_state_reads_latest_state() {
        let state = CommandsState::new();
        insert_recording(&state, "route-1");
        let sub = state.hub.subscribe();
        insert_route_state(&state, "route-1", STATE_STOPPING);
        state.publish_current_route_state("route-1");
        match sub
            .alerts
            .recv_timeout(Duration::from_secs(1))
            .expect("应收到当前槽位状态")
        {
            EventOut::RouteState { id, state, .. } => {
                assert_eq!(id, "route-1");
                assert_eq!(state, STATE_STOPPING);
            }
            other => panic!("应 route_state（得到 {other:?}）"),
        }
    }

    #[test]
    fn unit_commands_state_publication_serializes_read_and_send() {
        let state = Arc::new(CommandsState::new());
        insert_recording(&state, "route-1");
        let sub = state.hub.subscribe();

        let guard = state.state_events.lock().expect("状态事件锁");
        // 发布被挡住期间状态已停止；解锁后只能读到 stopping，不得补发旧 recording。
        insert_route_state(&state, "route-1", STATE_STOPPING);
        let publishing = {
            let state = state.clone();
            std::thread::spawn(move || state.publish_current_route_state("route-1"))
        };
        assert!(
            sub.alerts.recv_timeout(Duration::from_millis(100)).is_err(),
            "发布必须等待状态事件锁"
        );
        drop(guard);

        match sub
            .alerts
            .recv_timeout(Duration::from_secs(1))
            .expect("应收到 stopping")
        {
            EventOut::RouteState { state, .. } => assert_eq!(state, STATE_STOPPING),
            other => panic!("应 route_state（得到 {other:?}）"),
        }
        publishing.join().expect("发布线程");
        assert!(
            sub.alerts.recv_timeout(Duration::from_millis(100)).is_err(),
            "不得补发旧 recording"
        );
    }

    #[test]
    fn unit_commands_start_publish_cannot_be_overtaken_by_stop() {
        let state = Arc::new(CommandsState::new());
        insert_recording(&state, "route-1");
        let sub = state.hub.subscribe();
        let (read_tx, read_rx) = std::sync::mpsc::channel();
        let gate = Arc::new(std::sync::Barrier::new(2));
        let hook_gate = gate.clone();
        *state.state_publish_hook.lock().expect("状态发布钩子") = Some(Arc::new(move || {
            read_tx.send(()).expect("通知已读");
            hook_gate.wait();
        }));

        let publishing = {
            let state = state.clone();
            std::thread::spawn(move || state.publish_current_route_state("route-1"))
        };
        read_rx
            .recv_timeout(Duration::from_secs(1))
            .expect("启动发布已读到 recording");
        // 只拦 A；B 必须直接走真实发布路径。
        *state.state_publish_hook.lock().expect("状态发布钩子") = None;

        // 真实停止入口的扫描 + 发布：A 仍卡在“已读未发”。
        let (stop_tx, stop_rx) = std::sync::mpsc::channel();
        let stopping = {
            let state = state.clone();
            std::thread::spawn(move || {
                let requested = state.stop_recording_slots();
                stop_tx.send(()).expect("通知停止扫描完成");
                for id in &requested {
                    state.publish_current_route_state(id);
                }
            })
        };
        stop_rx
            .recv_timeout(Duration::from_secs(1))
            .expect("停止扫描已完成");
        assert!(
            sub.alerts.recv_timeout(Duration::from_millis(100)).is_err(),
            "A 仍阻塞时不得出现 stopping"
        );

        // A 必须先完成 recording，再轮到 stopping；反序即回归。
        gate.wait();
        match sub
            .alerts
            .recv_timeout(Duration::from_secs(1))
            .expect("首事件")
        {
            EventOut::RouteState { state, .. } => assert_eq!(state, STATE_RECORDING),
            other => panic!("首事件应为 recording（得到 {other:?}）"),
        }
        match sub
            .alerts
            .recv_timeout(Duration::from_secs(1))
            .expect("次事件")
        {
            EventOut::RouteState { state, .. } => assert_eq!(state, STATE_STOPPING),
            other => panic!("次事件应为 stopping（得到 {other:?}）"),
        }
        publishing.join().expect("启动发布线程");
        stopping.join().expect("停止发布线程");
        assert!(
            sub.alerts.recv_timeout(Duration::from_millis(100)).is_err(),
            "不得再补发第三个旧状态"
        );
    }

    #[test]
    fn unit_commands_mark_finalized_publishes_only_once() {
        let state = CommandsState::new();
        insert_recording(&state, "route-1");
        let sub = state.hub.subscribe();
        let outcome = video_finalized("C:\\out\\once.mkv", None);
        state.mark_finalized(&["route-1".to_string()], &outcome);
        state.mark_finalized(&["route-1".to_string()], &outcome);

        sub.alerts
            .recv_timeout(Duration::from_secs(1))
            .expect("首次收尾应发布一次");
        assert!(
            sub.alerts.recv_timeout(Duration::from_millis(100)).is_err(),
            "重复 finalize 不得再次发布成品"
        );
        let routes = state.routes.lock().expect("路由表锁");
        assert_eq!(routes["route-1"].state, STATE_FINALIZED);
        assert_eq!(
            routes["route-1"].final_path.as_deref(),
            Some("C:\\out\\once.mkv")
        );
    }

    #[test]
    fn unit_commands_terminal_snapshot_and_event_carry_stop_notice() {
        let state = CommandsState::new();
        insert_recording(&state, "route-1");
        state.publish_snapshot();
        let sub = state.hub.subscribe();

        let notice = StopNotice {
            code: "E_TARGET_LOST".to_string(),
            endpoint: Some("DELL U2720Q".to_string()),
            detail: "设备已移除".to_string(),
        };
        state.mark_finalized(
            &["route-1".to_string()],
            &video_finalized("C:\\out\\a.mkv", Some(notice.clone())),
        );

        let snapshot = state.hub.subscribe().snapshot;
        let route = snapshot
            .routes
            .iter()
            .find(|r| r.id == "route-1")
            .expect("快照应含 route-1");
        assert_eq!(route.state, STATE_FINALIZED);
        assert_eq!(
            route.stop_notice.as_ref().map(|n| n.code.as_str()),
            Some("E_TARGET_LOST"),
            "REQ-12：stop_notice 必须进入快照（成功收尾分支）"
        );
        assert_eq!(
            route
                .stop_notice
                .as_ref()
                .and_then(|n| n.endpoint.as_deref()),
            Some("DELL U2720Q")
        );
        match sub
            .alerts
            .recv_timeout(Duration::from_secs(1))
            .expect("应收到终态事件")
        {
            EventOut::RouteFinalized {
                id, stop_notice, ..
            } => {
                assert_eq!(id, "route-1");
                assert_eq!(
                    stop_notice.as_ref().map(|n| n.code.as_str()),
                    Some("E_TARGET_LOST"),
                    "REQ-12：终态事件载荷应携带 stop_notice"
                );
            }
            other => panic!("应 route_finalized（得到 {other:?}）"),
        }
    }

    #[test]
    fn unit_commands_snapshot_commit_is_serialized_with_terminal_transition() {
        let state = Arc::new(CommandsState::new());
        insert_recording(&state, "route-1");
        state.publish_snapshot();

        // A：取得快照生成权（旧快照），尚未提交。
        let guard = state.snapshot_lock.lock().expect("快照串行锁");
        let stale = state.build_snapshot();
        assert_eq!(stale.routes[0].state, STATE_RECORDING);

        // B：终态提交必须等待 A 完成（同一锁内完成快照生成 + Hub 提交）。
        let (tx, rx) = std::sync::mpsc::channel();
        let state_b = state.clone();
        let worker = std::thread::spawn(move || {
            state_b.mark_finalized(
                &["route-1".to_string()],
                &video_finalized("C:\\out\\b.mkv", None),
            );
            let _ = tx.send(());
        });
        assert!(
            rx.recv_timeout(Duration::from_millis(150)).is_err(),
            "REQ-12：A 持有快照生成权时，B 的终态提交不得交错完成"
        );

        drop(guard); // A 放弃旧快照（不得再提交）
        rx.recv_timeout(Duration::from_secs(2))
            .expect("B 应在 A 释放后完成终态提交");
        worker.join().expect("B 线程");
        assert_eq!(
            state.hub.subscribe().snapshot.routes[0].state,
            STATE_FINALIZED,
            "REQ-12：旧快照不得回退缓存；新订阅必须取得终态"
        );
    }

    // ── M18/REQ-22：区域 IPC DTO / 坐标 / 拒绝矩阵 ──

    #[test]
    fn unit_region_ipc_dto_old_screenshot_json_compatible() {
        // 旧截图 JSON（只有 rect）必须继续可反序列化并走截图映射。
        let old: TargetIn =
            serde_json::from_str(r#"{"kind":"region","rect":{"x":-100,"y":20,"w":300,"h":200}}"#)
                .expect("旧截图 JSON 应兼容");
        assert_eq!(
            old,
            TargetIn::Region {
                display_device: String::new(),
                rect: RectIn {
                    x: -100,
                    y: 20,
                    w: 300,
                    h: 200
                }
            }
        );
        assert!(
            shot_target(&old).is_ok(),
            "旧截图 JSON 的截图入口不得要求 display_device"
        );
        let err = route_target(&old).expect_err("录制入口必须强制校验 display_device");
        assert!(err.contains("E_TARGET_LOST"), "得到 {err}");

        // 新录制 JSON：display_device 进入管线目标，rect 不再丢弃。
        let new: TargetIn = serde_json::from_str(
            r#"{"kind":"region","display_device":"\\\\?\\DISPLAY#A#1","rect":{"x":10,"y":20,"w":450,"h":300}}"#,
        )
        .expect("区域录制 JSON 应解析");
        let mapped = route_target(&new).expect("有效 display_device 应映射");
        assert_eq!(
            mapped,
            route::RouteTarget::Region {
                display_device: r"\\?\DISPLAY#A#1".to_string(),
                rect: route::RegionRect {
                    x: 10,
                    y: 20,
                    w: 450,
                    h: 300
                }
            }
        );
    }

    #[test]
    fn unit_region_desktop_to_frame_crop_formula_and_bounds() {
        // 桌面 rect − 显示器原点（左上）；非零偏移/负原点。
        let crop = route::region_crop_rect(
            route::RegionRect {
                x: -1200,
                y: 300,
                w: 401,
                h: 301,
            },
            -1280,
            100,
            1280,
            1024,
        )
        .expect("单屏内矩形应映射");
        // 009A P1：保留精确奇数裁剪（401x301 → end=(481,501)），不再向下取偶吸附。
        assert_eq!(
            (crop.start_x, crop.start_y, crop.end_x, crop.end_y),
            (80, 200, 481, 501)
        );
        let err = route::region_crop_rect(
            route::RegionRect {
                x: -1200,
                y: 300,
                w: 200,
                h: 900,
            },
            -1280,
            100,
            1280,
            1024,
        )
        .expect_err("终点越界必须拒绝");
        assert!(err.contains("越界"), "得到 {err}");
        let err = route::region_crop_rect(
            route::RegionRect {
                x: 10,
                y: 10,
                w: 63,
                h: 100,
            },
            0,
            0,
            1920,
            1080,
        )
        .expect_err("<64×64 必须拒绝");
        assert!(err.contains("过小"), "得到 {err}");
    }

    #[test]
    fn unit_commands_source_rejection_region_matrix() {
        let app = AudioSourceIn::App {
            pid: 1234,
            created_at_unix_ms: 1_700_000_000_000,
        };
        let endpoint = AudioSourceIn::RenderEndpoint {
            device_id: "ep-display".to_string(),
        };
        let region = || TargetIn::Region {
            display_device: r"\\.\DISPLAY1".to_string(),
            rect: RectIn {
                x: 0,
                y: 0,
                w: 400,
                h: 300,
            },
        };

        // 隔离：仅 app 接受。
        let planned = plan_routes(vec![base_route(
            region(),
            AudioMode::Isolated,
            vec![app.clone()],
        )])
        .expect("区域隔离 + app 应接受");
        assert_eq!(planned[0].audio.len(), 1);

        // 隔离：system/mic/endpoint 一律拒绝（防设备混音泄漏）。
        for (src, needle) in [
            (AudioSourceIn::System, "system"),
            (
                AudioSourceIn::Mic {
                    device_id: "mic-1".to_string(),
                },
                "mic",
            ),
            (endpoint.clone(), "render_endpoint"),
        ] {
            let err = plan_routes(vec![base_route(region(), AudioMode::Isolated, vec![src])])
                .expect_err("区域隔离只接受 app");
            assert!(err.contains("E_INVALID_AUDIO_PLAN"), "得到 {err}");
            assert!(err.contains(needle), "提示应指出 {needle}（得到 {err}）");
        }

        // 全音轨：endpoint 可选（与系统/应用并列）。
        let planned = plan_routes(vec![base_route(
            region(),
            AudioMode::AllTracks,
            vec![endpoint.clone(), AudioSourceIn::System, app],
        )])
        .expect("区域全音轨 + 端点应接受");
        assert_eq!(planned[0].audio.len(), 3);

        // 区域零音源拒绝。
        let err = plan_routes(vec![base_route(region(), AudioMode::Isolated, Vec::new())])
            .expect_err("区域零音源必须拒绝");
        assert!(err.contains("E_INVALID_AUDIO_PLAN"), "得到 {err}");

        // 窗口/纯录音端点拒绝矩阵保持（REQ-13）。
        let err = plan_routes(vec![base_route(
            TargetIn::Window { hwnd: 42 },
            AudioMode::AllTracks,
            vec![endpoint.clone()],
        )])
        .expect_err("窗口 + 端点必须拒绝");
        assert!(err.contains("E_INVALID_AUDIO_PLAN"), "得到 {err}");
        let err = plan_audio_only(vec![endpoint]).expect_err("纯录音不接受端点");
        assert!(err.contains("E_INVALID_AUDIO_PLAN"), "得到 {err}");
    }

    // ─────────────────── M19c/REQ-3/5：边界脱敏与契约保留 ───────────────────

    #[test]
    fn unit_scrub_absolute_paths_drive_unc_and_tmp_suffix() {
        // 盘符路径：仅保留 basename。
        assert_eq!(
            scrub_absolute_paths(&format!(
                "写入失败（{}）",
                r"C:\Users\elvis\Videos\out\seg.mkv"
            )),
            "写入失败（<redacted>\\seg.mkv）"
        );
        // `.screenrec_tmp` 会话后缀保留（可诊断性）。
        assert_eq!(
            scrub_absolute_paths(&format!(
                "manifest 损坏：{}",
                r"C:\Users\elvis\.screenrec_tmp\s-1\seg-0.mkv"
            )),
            "manifest 损坏：.screenrec_tmp\\s-1\\seg-0.mkv"
        );
        // verbatim（\\?\）与 UNC、正斜杠形态。
        assert_eq!(
            scrub_absolute_paths(&format!("路径 {}", r"\\?\C:\Users\elvis\seg.mkv")),
            "路径 <redacted>\\seg.mkv"
        );
        assert_eq!(
            scrub_absolute_paths(&format!("UNC {}", r"\\server\share\a.mkv")),
            "UNC <redacted>\\a.mkv"
        );
        assert_eq!(
            scrub_absolute_paths(&format!("正斜杠 {}", "C:/Users/elvis/a.mkv")),
            "正斜杠 <redacted>\\a.mkv"
        );
        // `format!("{path:?}")` 的转义反斜杠形态被完整消费，不留盘符/父目录。
        assert_eq!(
            scrub_absolute_paths(&format!("失败（{:?}）", r"C:\Users\elvis\out")),
            "失败（\"<redacted>\\out\"）"
        );
        // 裸盘符无 basename → <redacted>；不 panic。
        assert_eq!(
            scrub_absolute_paths("盘符 C:\\ 不存在"),
            "盘符 <redacted> 不存在"
        );
        // 前一字符为 ASCII 字母/数字时不命中（错误码/代码片段不被误伤）。
        assert_eq!(scrub_absolute_paths("ABCC:\\x"), "ABCC:\\x");
    }

    #[test]
    fn unit_scrub_absolute_paths_handles_spaces_apostrophes_parentheses() {
        assert_eq!(
            scrub_absolute_paths(r"失败 C:\Users\Alice Smith\Private\file.mkv: Permission denied"),
            r"失败 <redacted>\file.mkv: Permission denied"
        );
        assert_eq!(
            scrub_absolute_paths(r"C:\Users\Alice's Files\a (1).mkv: denied"),
            r"<redacted>\a (1).mkv: denied"
        );
    }

    #[test]
    fn unit_scrub_absolute_paths_keeps_non_path_text() {
        let text = "E_DISK_FULL: 磁盘已满（exit code 1）";
        assert_eq!(scrub_absolute_paths(text), text, "错误码/退出码原样保留");
        assert_eq!(scrub_absolute_paths(""), "", "空输入不 panic");
        assert_eq!(
            scrub_absolute_paths("相对路径 out\\seg.mkv 原样"),
            "相对路径 out\\seg.mkv 原样",
            "相对片段非绝对路径，不改写"
        );
    }

    #[test]
    fn unit_redact_error_text_with_verbose_passthrough() {
        let text = format!(
            "创建输出目录失败（{}）: 拒绝访问",
            r"C:\Users\elvis\Videos\out"
        );
        assert_eq!(
            redact_error_text_with(&text, &[], true),
            text,
            "REQ-4：SR_DIAG_PATHS=1 原样保留完整路径"
        );
        let redacted = redact_error_text_with(&text, &[], false);
        assert!(!redacted.contains("elvis"), "{redacted}");
        assert!(redacted.contains(r"<redacted>\out"), "{redacted}");
        assert!(redacted.contains("拒绝访问"), "{redacted}");
    }

    #[test]
    fn unit_route_error_message_redacts_embedded_paths_keeps_code_and_reason() {
        // detail 内嵌 .screenrec_tmp 会话段路径：保留会话后缀，去除父目录/用户名。
        let e = RouteError::FinalizeFailed {
            detail: format!(
                "成品校验失败（{}）: ffprobe rc=1",
                r"C:\Users\elvis\Videos\out\.screenrec_tmp\s-2026\seg-0.mkv"
            ),
        };
        assert_eq!(route_error_code(&e), "E_FINALIZE_FAILED", "E_* 码分类不变");
        let msg = route_error_message(&e);
        assert!(
            msg.contains(r".screenrec_tmp\s-2026\seg-0.mkv"),
            "会话后缀保留（得到 {msg}）"
        );
        assert!(
            !msg.contains("elvis") && !msg.contains(r"C:\Users"),
            "父目录/用户名不得外泄（得到 {msg}）"
        );
        assert!(
            msg.contains("成品校验失败") && msg.contains("ffprobe rc=1"),
            "可诊断原因保留（得到 {msg}）"
        );

        // 非会话路径 → <redacted>\basename；E_START_FAILED 明细同样脱敏。
        let e = RouteError::StartFailed {
            detail: format!(
                "创建输出目录失败（{}）: 拒绝访问",
                r"C:\Users\elvis\Priv\out"
            ),
        };
        let msg = route_error_message(&e);
        assert!(msg.contains(r"<redacted>\out"), "得到 {msg}");
        assert!(!msg.contains("elvis"), "得到 {msg}");
        assert!(msg.contains("拒绝访问"), "得到 {msg}");
    }

    #[test]
    fn unit_shot_error_string_redacts_output_path_keeps_code() {
        let e = ShotError::OutputWriteFailed {
            path: PathBuf::from(r"C:\Users\elvis\Pictures\shot-1.png"),
            detail: "占用".to_string(),
        };
        let s = shot_error_string(e);
        assert!(
            s.starts_with("E_OUTPUT_UNAVAILABLE: "),
            "E_* 码保留（得到 {s}）"
        );
        assert!(s.contains(r"<redacted>\shot-1.png"), "得到 {s}");
        assert!(!s.contains("elvis") && !s.contains(r"C:\Users"), "得到 {s}");
        assert!(s.contains("占用"), "原因保留（得到 {s}）");
    }

    #[test]
    fn unit_merge_error_string_redacts_paths_keeps_codes() {
        let e = MergeError::InvalidInput {
            input: PathBuf::from(r"C:\Users\elvis\Videos\in-a.mkv"),
            detail: "输入不可读/不可解码".to_string(),
        };
        let s = merge_error_string(e);
        assert!(
            s.starts_with("E_MERGE_INCOMPATIBLE: "),
            "E_* 码保留（得到 {s}）"
        );
        assert!(s.contains(r"<redacted>\in-a.mkv"), "得到 {s}");
        assert!(!s.contains("elvis"), "得到 {s}");
        assert!(s.contains("输入不可读/不可解码"), "得到 {s}");

        let e = MergeError::OutputUnavailable {
            out: PathBuf::from(r"D:\Priv\final.mkv"),
            detail: "输出已存在（不覆盖策略）".to_string(),
        };
        let s = merge_error_string(e);
        assert!(
            s.starts_with("E_OUTPUT_UNAVAILABLE: "),
            "E_* 码保留（得到 {s}）"
        );
        assert!(s.contains(r"<redacted>\final.mkv"), "得到 {s}");
        assert!(!s.contains(r"D:\Priv"), "得到 {s}");

        // 上游 raw（未脱敏）的 sidecar stderr 尾部也被兜底替换，原因保留。
        let e = MergeError::SidecarFailed {
            detail: format!(
                "ffmpeg 退出码 1：stderr 尾部：{}: Permission denied",
                r"C:\Users\elvis\Videos\in-b.mkv"
            ),
        };
        let s = merge_error_string(e);
        assert!(s.starts_with("E_SIDECAR_EXIT: "), "得到 {s}");
        assert!(s.contains(r"<redacted>\in-b.mkv"), "得到 {s}");
        assert!(!s.contains("elvis"), "得到 {s}");
        assert!(s.contains("Permission denied"), "原因保留（得到 {s}）");

        let s = merge_error_string(MergeError::Cancelled {
            detail: "外部取消".to_string(),
        });
        assert!(s.starts_with("E_CANCELLED: "), "得到 {s}");
    }

    #[test]
    fn unit_recovery_error_string_redacts_session_dir_keeps_codes() {
        let e = recovery::RecoveryError::NotFound {
            dir: PathBuf::from(r"C:\Users\elvis\Videos\out\.screenrec_tmp\s-9"),
        };
        let s = recovery_error_string(&e);
        assert!(
            s.starts_with("E_SESSION_NOT_FOUND: "),
            "NotFound 错误码保留（得到 {s}）"
        );
        assert!(
            s.contains(r".screenrec_tmp\s-9"),
            "会话后缀保留（得到 {s}）"
        );
        assert!(!s.contains("elvis"), "父目录/用户名不得外泄（得到 {s}）");

        let e = recovery::RecoveryError::RecoveryFailed {
            detail: format!(
                "manifest 损坏：{}",
                r"C:\Users\elvis\Videos\out\.screenrec_tmp\s-2\manifest.json"
            ),
        };
        let s = recovery_error_string(&e);
        assert!(s.starts_with("E_RECOVERY_FAILED: "), "得到 {s}");
        assert!(s.contains(r".screenrec_tmp\s-2\manifest.json"), "得到 {s}");
        assert!(!s.contains("elvis"), "得到 {s}");

        let s = recovery_error_string(&recovery::RecoveryError::Active {
            session_id: "s-live".to_string(),
        });
        assert!(s.starts_with("E_SESSION_ACTIVE: "), "得到 {s}");
    }

    #[test]
    fn unit_notice_out_redacts_raw_device_id_preserves_label() {
        let raw_id = "{0.0.0.00000000}.{5f6c1e8d-2a41-4b7c-9d3e-001122334455}";
        let n = notice_out(&StopNotice {
            code: "E_TARGET_LOST".to_string(),
            endpoint: Some(raw_id.to_string()),
            detail: "端点已失效".to_string(),
        });
        assert_eq!(
            n.endpoint.as_deref(),
            Some("<device>"),
            "raw WASAPI 设备 ID 默认以 <device> 暴露"
        );
        assert_eq!(n.code, "E_TARGET_LOST", "stop_notice 错误码保留");

        let n = notice_out(&StopNotice {
            code: "E_TARGET_LOST".to_string(),
            endpoint: Some("DELL U2720Q".to_string()),
            detail: "设备已移除".to_string(),
        });
        assert_eq!(
            n.endpoint.as_deref(),
            Some("DELL U2720Q"),
            "友好名标签原样保留"
        );

        // GDI 稳定设备名非 raw WASAPI ID（无用户数据），保留。
        let n = notice_out(&StopNotice {
            code: "E_TARGET_LOST".to_string(),
            endpoint: Some(r"\\.\DISPLAY1".to_string()),
            detail: "显示器已移除".to_string(),
        });
        assert_eq!(n.endpoint.as_deref(), Some(r"\\.\DISPLAY1"));

        let n = notice_out(&StopNotice {
            code: "E_TARGET_LOST".to_string(),
            endpoint: None,
            detail: "无端点信息".to_string(),
        });
        assert_eq!(n.endpoint, None, "None 端点不受影响");
    }

    /// M19c/REQ-5：UI 结果路径 DTO 不脱敏——RouteFinalized/ScreenshotOut/MergeOut/
    /// SessionOut（dir/sealed_segments/final_path）序列化保留原始绝对路径。
    #[test]
    fn unit_m19c_result_paths_stay_unredacted() {
        let finalized = EventOut::RouteFinalized {
            id: "route-1".to_string(),
            path: r"C:\Users\elvis\Videos\out\final.mkv".to_string(),
            revision: 2,
            stop_notice: None,
            region_recording: None,
            capture_warning: None,
        };
        let v = serde_json::to_value(&finalized).expect("serialize");
        assert_eq!(v["path"], r"C:\Users\elvis\Videos\out\final.mkv");

        let shot = ScreenshotOut {
            path: r"C:\Users\elvis\Pictures\shot.png".to_string(),
        };
        let v = serde_json::to_value(&shot).expect("serialize");
        assert_eq!(v["path"], r"C:\Users\elvis\Pictures\shot.png");

        let merge = MergeOut {
            out: r"C:\Users\elvis\Videos\out\merged.mkv".to_string(),
        };
        let v = serde_json::to_value(&merge).expect("serialize");
        assert_eq!(v["out"], r"C:\Users\elvis\Videos\out\merged.mkv");

        let session = SessionOut {
            session_id: "s-1".to_string(),
            dir: r"C:\Users\elvis\Videos\out\.screenrec_tmp\s-1".to_string(),
            created_at: 1,
            active: false,
            manifest_ok: true,
            routes: Vec::new(),
            sealed_segments: vec![
                r"C:\Users\elvis\Videos\out\.screenrec_tmp\s-1\seg-0.mkv".to_string()
            ],
            tail_segment: None,
        };
        let v = serde_json::to_value(&session).expect("serialize");
        assert_eq!(
            v["dir"], r"C:\Users\elvis\Videos\out\.screenrec_tmp\s-1",
            "SessionOut.dir 保持原始路径"
        );
        assert_eq!(
            v["sealed_segments"][0], r"C:\Users\elvis\Videos\out\.screenrec_tmp\s-1\seg-0.mkv",
            "SessionOut.sealed_segments 保持原始路径"
        );
    }

    /// M19c/REQ-3：会话 id 非法回显兜底——误传本地绝对路径不出现在错误串，
    /// `E_INVALID_SESSION_ID` 码与既有拒绝矩阵不变。
    #[test]
    fn unit_invalid_session_id_echo_is_scrubbed_but_rejected() {
        let err = validate_session_id(r"C:\Users\elvis\x").expect_err("绝对路径 id 应被拒绝");
        assert!(err.contains("E_INVALID_SESSION_ID"), "得到 {err}");
        assert!(!err.contains("elvis"), "得到 {err}");
        assert!(err.contains("<redacted>"), "得到 {err}");
        // 相对穿越 id 照旧拒绝，文本不受脱敏影响。
        let err = validate_session_id("../evil").expect_err("穿越 id 应被拒绝");
        assert!(err.contains("../evil"), "得到 {err}");
    }

    // ─────────────────── 007/REQ-3/8：区域画质与边框 DTO 默认值/兼容矩阵 ───────────────────

    /// 区域目标 + 指定 region_options 的 JSON（007 §3.1 typed 边界；options 段原样拼接）。
    fn region_route_json(region_options: &str) -> String {
        // options 形如 ""（字段缺失）、 r#","region_options": null"#、
        // r#","region_options": {"quality": "standard"}"# 等，由调用方拼出。
        format!(
            r#"{{
                "target": {{"kind": "region", "display_device": "\\\\?\\DISPLAY#A#1",
                    "rect": {{"x": 10, "y": 20, "w": 450, "h": 300}}}},
                "video": {{"canvas_w": 1920, "canvas_h": 1080, "fps": 30, "cursor": false}},
                "audio": {{"mode": "isolated", "sources": [
                    {{"kind": "app", "pid": 1234, "created_at_unix_ms": 1700000000000}}
                ]}},
                "output_dir": "C:\\out"{region_options}
            }}"#
        )
    }

    /// REQ-3/REQ-8：region_options 外层缺失/null/空对象与内层缺省的默认值；
    /// 内层 null/未知枚举/错误类型由 Tauri 参数反序列化拒绝（不改 typed 边界）；
    /// 显式 cursor=false 不被默认覆盖；quality 映射进 `VideoCfg.quality`。
    #[test]
    fn unit_region_controls_dto_defaults() {
        assert_eq!(
            RegionQualityIn::default(),
            RegionQualityIn::Hd,
            "REQ-1：内层 quality 缺省 = hd"
        );

        // 外层缺失 → None（缺省旧请求等效 hd/边框关，REQ-8）。
        let cfg: RouteConfigIn =
            serde_json::from_str(&region_route_json("")).expect("外层缺失应可解析");
        assert_eq!(cfg.region_options, None);
        let planned = plan_routes(vec![cfg]).expect("区域无选项应合法");
        assert_eq!(
            planned[0].video.quality,
            route::VideoQuality::Hd,
            "REQ-8：缺省旧请求等效 hd（12M 现状）"
        );
        assert!(
            !planned[0].video.cursor,
            "REQ-3：显式 cursor=false 不得被默认覆盖"
        );

        // 外层 null → 等效无选项。
        let cfg: RouteConfigIn =
            serde_json::from_str(&region_route_json(r#","region_options": null"#))
                .expect("外层 null 应可解析并等效无选项");
        assert_eq!(cfg.region_options, None, "外层 null 等效无选项");

        // 空对象 → hd/false。
        let cfg: RouteConfigIn =
            serde_json::from_str(&region_route_json(r#","region_options": {}"#))
                .expect("空对象应可解析");
        assert_eq!(
            cfg.region_options,
            Some(RegionOptionsIn {
                quality: RegionQualityIn::Hd,
                show_border: false,
            }),
            "REQ-4：空对象等效 hd/false（边框默认关闭）"
        );

        // 内层字段缺省各取默认。
        let cfg: RouteConfigIn = serde_json::from_str(&region_route_json(
            r#","region_options": {"show_border": true}"#,
        ))
        .expect("内层 quality 缺省应取 Hd");
        assert_eq!(
            cfg.region_options,
            Some(RegionOptionsIn {
                quality: RegionQualityIn::Hd,
                show_border: true,
            })
        );
        let cfg: RouteConfigIn = serde_json::from_str(&region_route_json(
            r#","region_options": {"quality": "standard"}"#,
        ))
        .expect("内层 show_border 缺省应取 false");
        assert_eq!(
            cfg.region_options,
            Some(RegionOptionsIn {
                quality: RegionQualityIn::Standard,
                show_border: false,
            })
        );

        // 画质/边框显式取值保留；quality 映射进管线 VideoCfg。
        let cfg: RouteConfigIn = serde_json::from_str(&region_route_json(
            r#","region_options": {"quality": "high", "show_border": true}"#,
        ))
        .expect("显式档位应可解析");
        assert_eq!(
            cfg.region_options,
            Some(RegionOptionsIn {
                quality: RegionQualityIn::High,
                show_border: true,
            })
        );
        let planned = plan_routes(vec![cfg]).expect("区域 + 区域选项应合法（geometry/fps 不变）");
        assert_eq!(
            planned[0].video.quality,
            route::VideoQuality::High,
            "§3.1：命令层区域从 region_options 映射画质"
        );
        assert!(
            !planned[0].video.cursor,
            "REQ-3：quality/high 不影响唯一 cursor 开关（显式 false 保留）"
        );

        // 内层 null / 未知枚举 / 错误类型 → Tauri 参数反序列化拒绝（不静默回落）。
        for bad_options in [
            r#","region_options": {"quality": null}"#,
            r#","region_options": {"show_border": null}"#,
            r#","region_options": {"quality": "unknown_tier"}"#,
            r#","region_options": {"quality": 1}"#,
            r#","region_options": {"show_border": "false"}"#,
        ] {
            let json = region_route_json(bad_options);
            // from_str 失败 = 拒绝发生在 typed DTO 反序列化层（§3.1/§4 错误路径表），
            // 不伪称 planner 错误码，也不静默回落到其他画质。
            let result = serde_json::from_str::<RouteConfigIn>(&json);
            assert!(
                result.is_err(),
                "内层非法值 {bad_options} 必须被反序列化拒绝（得到 {result:?}）"
            );
        }
    }

    /// REQ-8：非区域请求不得被新选项改变——窗口/显示器携带非 null region_options
    /// 在 planner 返回 E_INVALID_CONFIG；无选项时画质钉 Hd、其余字段不变；
    /// 区域几何不随区域选项变化（rect 原样透传）。
    #[test]
    fn unit_non_region_controls_unchanged() {
        // 窗口/显示器 + 非 null region_options → planner E_INVALID_CONFIG（启动前拒绝）。
        for target in [
            r#"{"kind": "window", "hwnd": 66052}"#.to_string(),
            r#"{"kind": "monitor", "index": 0}"#.to_string(),
        ] {
            let json = format!(
                r#"{{
                    "target": {target},
                    "video": {{"canvas_w": 1280, "canvas_h": 720, "fps": 30}},
                    "audio": {{"mode": "all_tracks", "sources": [{{"kind": "system"}}]}},
                    "output_dir": "C:\\out",
                    "region_options": {{"quality": "standard"}}
                }}"#
            );
            let cfg: RouteConfigIn =
                serde_json::from_str(&json).expect("typed DTO 可解析（拒绝发生在 planner）");
            let err = plan_routes(vec![cfg]).expect_err("非区域携带 region_options 必须拒绝");
            assert!(
                err.contains("E_INVALID_CONFIG"),
                "REQ-8：非区域 + region_options 应 E_INVALID_CONFIG（得到 {err}）"
            );
        }

        // 非区域（无选项）：画质钉 Hd，画布/fps/cursor 原样（既有行为不变）。
        let planned = plan_routes(vec![base_route(
            TargetIn::Monitor { index: 0 },
            AudioMode::AllTracks,
            vec![AudioSourceIn::System],
        )])
        .expect("显示器目标应合法");
        assert_eq!(
            planned[0].video.quality,
            route::VideoQuality::Hd,
            "REQ-8：非区域画质钉 Hd（窗口/显示器维持既有 12M）"
        );
        let v = &planned[0].video;
        assert_eq!(
            (v.resolution_cap, v.fps, v.cursor),
            (route::ResolutionCap::Original, 30, false),
            "REQ-8：非区域档位/fps/cursor 字段不变"
        );

        // 区域几何不变：携带区域选项时 rect/display_device 原样进入管线目标。
        let cfg: RouteConfigIn = serde_json::from_str(&region_route_json(
            r#","region_options": {"quality": "high"}"#,
        ))
        .expect("区域 + 选项应可解析");
        let planned = plan_routes(vec![cfg]).expect("区域 + 选项应合法");
        match &planned[0].target {
            route::RouteTarget::Region {
                display_device,
                rect,
            } => {
                assert_eq!(display_device, r"\\?\DISPLAY#A#1");
                assert_eq!(
                    *rect,
                    route::RegionRect {
                        x: 10,
                        y: 20,
                        w: 450,
                        h: 300
                    },
                    "REQ-2：区域选项不得改变几何（rect 原样透传）"
                );
            }
            other => panic!("应映射为区域目标（得到 {other:?}）"),
        }
        assert_eq!(planned[0].video.fps, 30, "REQ-2：画质与帧率独立");
    }

    // ─────────────────── 007 B3 精简版 Desktop 接线单元测试 ───────────────────

    mod b3_desktop_tests {
        use super::*;
        use crate::region_border::{
            BorderHealth, BorderNative, BorderWindowSpec, NativeError, NativeWake, NativeWindow,
        };
        use std::sync::atomic::AtomicUsize;

        struct MockNativeState {
            next_win: AtomicU64,
            created: AtomicUsize,
            destroyed: AtomicUsize,
            rects: Mutex<std::collections::HashMap<NativeWindow, PhysicalRect>>,
            fail_show: AtomicBool,
            fail_destroy: AtomicBool,
            fail_health_affinity: AtomicBool,
            health_error: Mutex<Option<String>>,
            shutdown_seen: AtomicBool,
        }

        impl MockNativeState {
            fn new() -> Arc<Self> {
                Arc::new(Self {
                    next_win: AtomicU64::new(1),
                    created: AtomicUsize::new(0),
                    destroyed: AtomicUsize::new(0),
                    rects: Mutex::new(std::collections::HashMap::new()),
                    fail_show: AtomicBool::new(false),
                    fail_destroy: AtomicBool::new(false),
                    fail_health_affinity: AtomicBool::new(false),
                    health_error: Mutex::new(None),
                    shutdown_seen: AtomicBool::new(false),
                })
            }
        }

        struct MockBorderNative {
            shared: Arc<MockNativeState>,
        }

        impl Drop for MockBorderNative {
            fn drop(&mut self) {
                self.shared.shutdown_seen.store(true, Ordering::Release);
            }
        }

        impl BorderNative for MockBorderNative {
            fn query_build(&mut self) -> Result<u32, NativeError> {
                Ok(22621)
            }
            fn is_composition_enabled(&mut self) -> Result<bool, NativeError> {
                Ok(true)
            }
            fn create_hidden_border(
                &mut self,
                spec: &BorderWindowSpec,
            ) -> Result<NativeWindow, NativeError> {
                self.shared.created.fetch_add(1, Ordering::AcqRel);
                let win =
                    NativeWindow::for_test(self.shared.next_win.fetch_add(1, Ordering::AcqRel));
                self.shared
                    .rects
                    .lock()
                    .expect("rects")
                    .insert(win, spec.rect);
                Ok(win)
            }
            fn set_exclusion(&mut self, _window: NativeWindow) -> Result<(), NativeError> {
                Ok(())
            }
            fn get_exclusion(&mut self, _window: NativeWindow) -> Result<u32, NativeError> {
                Ok(0x11)
            }
            fn show_no_activate(&mut self, _window: NativeWindow) -> Result<(), NativeError> {
                if self.shared.fail_show.load(Ordering::Acquire) {
                    return Err(NativeError("C:\\Users\\alice\\secret show failed".into()));
                }
                Ok(())
            }
            fn destroy(&mut self, _window: NativeWindow) -> Result<(), NativeError> {
                if self.shared.fail_destroy.load(Ordering::Acquire) {
                    return Err(NativeError(
                        "C:\\Users\\alice\\secret destroy failed".into(),
                    ));
                }
                self.shared.destroyed.fetch_add(1, Ordering::AcqRel);
                Ok(())
            }
            fn health_snapshot(
                &mut self,
                window: NativeWindow,
            ) -> Result<BorderHealth, NativeError> {
                if let Some(msg) = self.shared.health_error.lock().expect("health err").clone() {
                    return Err(NativeError(msg));
                }
                let rect = self
                    .shared
                    .rects
                    .lock()
                    .expect("rects")
                    .get(&window)
                    .copied()
                    .unwrap_or_default();
                Ok(BorderHealth {
                    window_alive: true,
                    styles_match: true,
                    rect,
                    dwm_enabled: true,
                    affinity: if self.shared.fail_health_affinity.load(Ordering::Acquire) {
                        0
                    } else {
                        0x11
                    },
                })
            }
            fn wait_wakeup(&mut self, max_wait: Duration) -> NativeWake {
                std::thread::sleep(max_wait.min(Duration::from_millis(15)));
                NativeWake::Timer
            }
        }

        struct MockPipeline {
            attach_result: bool,
            start_video_err: Mutex<Option<RouteError>>,
            start_audio_err: Mutex<Option<RouteError>>,
            abort_err: Mutex<Option<RouteError>>,
            aborted_count: AtomicUsize,
            audio_stop_waits: AtomicUsize,
            on_start_video: Mutex<Option<Box<dyn Fn() + Send + Sync>>>,
            on_start_audio: Mutex<Option<Box<dyn Fn() + Send + Sync>>>,
            last_video_handles: Mutex<Vec<Arc<FakeActiveRoute>>>,
        }

        impl MockPipeline {
            fn ok() -> Self {
                Self {
                    attach_result: true,
                    start_video_err: Mutex::new(None),
                    start_audio_err: Mutex::new(None),
                    abort_err: Mutex::new(None),
                    aborted_count: AtomicUsize::new(0),
                    audio_stop_waits: AtomicUsize::new(0),
                    on_start_video: Mutex::new(None),
                    on_start_audio: Mutex::new(None),
                    last_video_handles: Mutex::new(Vec::new()),
                }
            }
        }

        impl PipelineBackend for MockPipeline {
            fn start_video(
                &self,
                cfgs: Vec<MultiRouteConfig>,
                _settings: &Settings,
            ) -> Result<Vec<ActiveRoute>, RouteError> {
                if let Some(cb) = self.on_start_video.lock().expect("cb").as_ref() {
                    cb();
                }
                if let Some(err) = self.start_video_err.lock().expect("err").clone() {
                    return Err(err);
                }
                let mut out = Vec::with_capacity(cfgs.len());
                let mut saved = Vec::with_capacity(cfgs.len());
                for _ in cfgs {
                    let fake = Arc::new(FakeActiveRoute::video(self.attach_result));
                    saved.push(Arc::clone(&fake));
                    out.push(ActiveRoute::Fake(fake));
                }
                *self.last_video_handles.lock().expect("saved") = saved;
                Ok(out)
            }

            fn start_audio(
                &self,
                _config: AudioOnlyConfig,
                _settings: &Settings,
            ) -> Result<ActiveRoute, RouteError> {
                if let Some(cb) = self.on_start_audio.lock().expect("cb").as_ref() {
                    cb();
                }
                if let Some(err) = self.start_audio_err.lock().expect("err").clone() {
                    return Err(err);
                }
                Ok(ActiveRoute::Fake(Arc::new(FakeActiveRoute::audio())))
            }

            fn abort_video(&self, handles: Vec<ActiveRoute>) -> Result<(), RouteError> {
                self.aborted_count
                    .fetch_add(handles.len(), Ordering::AcqRel);
                if let Some(err) = self.abort_err.lock().expect("abort err").clone() {
                    return Err(err);
                }
                Ok(())
            }

            fn attach_stopping(
                &self,
                handle: &ActiveRoute,
                hook: Box<dyn FnOnce() + Send + 'static>,
            ) -> bool {
                match handle {
                    ActiveRoute::Fake(f) => {
                        if !f.attach_result {
                            return false;
                        }
                        *f.stopping_hook.lock().expect("hook") = Some(hook);
                        true
                    }
                    _ => false,
                }
            }

            fn stop_and_wait_audio(
                &self,
                handle: &ActiveRoute,
                _timeout: Duration,
            ) -> Result<(), RouteError> {
                handle.request_stop();
                self.audio_stop_waits.fetch_add(1, Ordering::AcqRel);
                Ok(())
            }
        }

        fn fast_config() -> BorderConfig {
            BorderConfig {
                confirm_timeout: Duration::from_millis(500),
                disposal_timeout: Duration::from_millis(500),
                health_interval: Duration::from_millis(20),
                queue_capacity: 16,
            }
        }

        fn setup_state() -> (Arc<CommandsState>, Arc<MockNativeState>) {
            let state = Arc::new(CommandsState::new());
            let native_state = MockNativeState::new();
            let mgr = Arc::new(
                RegionBorderManager::spawn(
                    MockBorderNative {
                        shared: Arc::clone(&native_state),
                    },
                    fast_config(),
                )
                .expect("spawn mock border manager"),
            );
            state.install_border_manager(mgr);
            (state, native_state)
        }

        fn region_route(show_border: bool) -> RouteConfigIn {
            RouteConfigIn {
                target: TargetIn::Region {
                    display_device: r"\\?\DISPLAY#A#1".to_string(),
                    rect: RectIn {
                        x: 10,
                        y: 20,
                        w: 451,
                        h: 301,
                    },
                },
                video: VideoCfgIn {
                    canvas_w: 1280,
                    canvas_h: 720,
                    resolution_cap: ResolutionCapIn::Original,
                    expected_source: None,
                    fps: 60,
                    cursor: false,
                    quality: None,
                },
                audio: AudioPlanIn {
                    mode: AudioMode::AllTracks,
                    sources: vec![AudioSourceIn::System],
                },
                output_dir: r"C:\out".to_string(),
                region_options: Some(RegionOptionsIn {
                    quality: RegionQualityIn::High,
                    show_border,
                }),
            }
        }

        fn window_route() -> RouteConfigIn {
            base_route(
                TargetIn::Window { hwnd: 66052 },
                AudioMode::AllTracks,
                vec![AudioSourceIn::System],
            )
        }

        /// 矩阵 1：无边框视频路径不创建 token，仍执行全局 preflight，border == "off"。
        #[test]
        fn unit_b3_desktop_border_off_skips_token_and_runs_preflight() {
            let (state, native) = setup_state();
            let backend = MockPipeline::ok();
            let (ids, _) = state
                .start_video_with(vec![region_route(false)], &Settings::default(), &backend)
                .expect("无边框区域启动应成功");
            assert_eq!(ids.len(), 1);
            assert_eq!(
                native.created.load(Ordering::Acquire),
                0,
                "show_border=false 不应建边框"
            );

            let snap = state.hub.subscribe().snapshot;
            let rr = snap.routes[0]
                .region_recording
                .as_ref()
                .expect("应冻结区域元数据");
            assert_eq!(rr.border, "off");
            assert_eq!(
                rr.rect,
                RegionRectOut {
                    x: 10,
                    y: 20,
                    w: 451,
                    h: 301
                }
            );
            assert_eq!(rr.quality, RegionQualityIn::High);
            assert_eq!(rr.fps, 60);
            assert!(!rr.cursor);
            assert_eq!(snap.routes[0].revision, 1);

            state.shutdown_border_service();
            // shutdown 后全局 preflight 应拒绝新录制（即便无边框）。
            let err = state
                .start_video_with(vec![region_route(false)], &Settings::default(), &backend)
                .expect_err("关闭后无边框批次也必须经 preflight 拒绝");
            assert!(err.contains("E_REGION_BORDER_UNAVAILABLE"), "得到 {err}");
        }

        /// 矩阵 2：有边框视频完整生命周期 + stopping hook 确认销毁后变为 "closed"。
        #[test]
        fn unit_b3_desktop_border_on_lifecycle_and_hook_disposal() {
            let (state, native) = setup_state();
            let backend = MockPipeline::ok();
            let (ids, _) = state
                .start_video_with(vec![region_route(true)], &Settings::default(), &backend)
                .expect("有边框启动应成功");
            assert_eq!(native.created.load(Ordering::Acquire), 1);

            let snap = state.hub.subscribe().snapshot;
            let r = &snap.routes[0];
            assert_eq!(r.id, ids[0]);
            assert_eq!(r.revision, 1);
            assert_eq!(r.region_recording.as_ref().unwrap().border, "shown");

            // 触发管线 on_capture_stopping hook → 边框销毁 → border 变为 "closed"，revision 递增。
            let fake = backend.last_video_handles.lock().unwrap()[0].clone();
            fake.fire_stopping_hook();
            assert_eq!(native.destroyed.load(Ordering::Acquire), 1);
            let snap2 = state.hub.subscribe().snapshot;
            assert_eq!(
                snap2.routes[0].region_recording.as_ref().unwrap().border,
                "closed"
            );
            assert!(snap2.routes[0].revision > 1);
            state.shutdown_border_service();
        }

        /// 矩阵 3：show 失败 / attach_stopping=false / 在途取消 → 统一回滚边框与视频句柄，零残留槽位。
        #[test]
        fn unit_b3_desktop_start_failure_and_cancel_rollback() {
            // 3a: show 失败
            let (state, native) = setup_state();
            native.fail_show.store(true, Ordering::Release);
            let backend = MockPipeline::ok();
            let err = state
                .start_video_with(vec![region_route(true)], &Settings::default(), &backend)
                .expect_err("show 失败应拒绝启动");
            assert!(err.contains("E_REGION_BORDER_UNAVAILABLE"));
            assert!(!err.contains(r"C:\Users\alice"), "路径必须脱敏：{err}");
            assert_eq!(
                native.destroyed.load(Ordering::Acquire),
                1,
                "已建边框应回收"
            );
            assert_eq!(
                backend.aborted_count.load(Ordering::Acquire),
                1,
                "已启动句柄应回滚"
            );
            assert!(state.routes.lock().unwrap().is_empty(), "不得残留槽位");
            state.shutdown_border_service();

            // 3b: attach_stopping 返回 false
            let (state, native) = setup_state();
            let mut backend = MockPipeline::ok();
            backend.attach_result = false;
            let err = state
                .start_video_with(vec![region_route(true)], &Settings::default(), &backend)
                .expect_err("attach=false 必须整批回滚");
            assert!(err.contains("E_START_FAILED"));
            assert_eq!(native.destroyed.load(Ordering::Acquire), 1);
            assert_eq!(backend.aborted_count.load(Ordering::Acquire), 1);
            assert!(state.routes.lock().unwrap().is_empty());
            state.shutdown_border_service();

            // 3c: 在途取消
            let (state, native) = setup_state();
            let backend = MockPipeline::ok();
            let st_cancel = Arc::clone(&state);
            *backend.on_start_video.lock().unwrap() = Some(Box::new(move || {
                if let Some(flag) = st_cancel.in_flight.lock().unwrap().as_ref() {
                    flag.store(true, Ordering::Release);
                }
            }));
            let err = state
                .start_video_with(vec![region_route(true)], &Settings::default(), &backend)
                .expect_err("在途取消不得提交");
            assert!(err.contains("E_START_CANCELLED"));
            assert_eq!(native.destroyed.load(Ordering::Acquire), 1);
            assert_eq!(backend.aborted_count.load(Ordering::Acquire), 1);
            assert!(state.routes.lock().unwrap().is_empty());
            state.shutdown_border_service();
        }

        /// 矩阵 4（AC-3）：dispose 失败 / abort 失败 / FinalizeFailed → 置 cleanup_unknown 阻止新录制，不阻已有路收尾。
        #[test]
        fn unit_b3_desktop_cleanup_unknown_blocks_new_starts_but_allows_existing_finalize() {
            let (state, native) = setup_state();
            let backend = MockPipeline::ok();
            // 先正常启动一路窗口录制，随后触发另一路 FinalizeFailed。
            let (existing_ids, _) = state
                .start_video_with(vec![window_route()], &Settings::default(), &backend)
                .expect("已有路应启动成功");

            *backend.start_video_err.lock().unwrap() = Some(RouteError::FinalizeFailed {
                detail: r"C:\Users\bob\tmp rollback failed".to_string(),
            });
            let err = state
                .start_video_with(vec![window_route()], &Settings::default(), &backend)
                .expect_err("FinalizeFailed 应失败并置 cleanup_unknown");
            assert!(!err.contains(r"C:\Users\bob"), "路径必须脱敏：{err}");
            *backend.start_video_err.lock().unwrap() = None;

            // 新视频与纯音频启动均被 cleanup_unknown 阻止。
            let err_v = state
                .start_video_with(vec![window_route()], &Settings::default(), &backend)
                .expect_err("cleanup_unknown 必须阻止新视频录制");
            assert!(err_v.contains("E_CLEANUP_UNKNOWN"), "得到 {err_v}");
            let err_a = state
                .start_audio_with(
                    vec![AudioSourceIn::System],
                    r"C:\out".to_string(),
                    &Settings::default(),
                    &backend,
                )
                .expect_err("cleanup_unknown 必须阻止新纯音频录制");
            assert!(err_a.contains("E_CLEANUP_UNKNOWN"), "得到 {err_a}");

            // 已有路仍可正常停止与收尾。
            let stopped = state.stop_recording_slots();
            assert_eq!(stopped, existing_ids);
            state.mark_finalized(&existing_ids, &video_finalized(r"C:\out\ok.mkv", None));
            assert_eq!(
                state.routes.lock().unwrap()[&existing_ids[0]].state,
                STATE_FINALIZED
            );
            let _ = native;
            state.shutdown_border_service();
        }

        /// 矩阵 5（AC-3）：运行中 BorderFault → 归属路 unavailable + sticky border_error + 仅停该路；
        /// 其他活动视频路收 capture_warning（不走 route_error），纯录音路不收。
        #[test]
        fn unit_b3_desktop_runtime_border_fault_and_cross_route_warning() {
            let (state, native) = setup_state();
            let backend = MockPipeline::ok();
            // 同时存在：1 路有边框区域 + 1 路窗口视频 + 1 路纯录音。
            let (v_ids, _) = state
                .start_video_with(
                    vec![region_route(true), window_route()],
                    &Settings::default(),
                    &backend,
                )
                .expect("双路视频启动");
            let v_handles = backend.last_video_handles.lock().unwrap().clone();
            let (a_ids, _) = state
                .start_audio_with(
                    vec![AudioSourceIn::System],
                    r"C:\out".to_string(),
                    &Settings::default(),
                    &backend,
                )
                .expect("纯音频启动");

            let sub = state.hub.subscribe();
            // 注入捕获排除失效，等待周期健康检测触发 BorderFault。
            native.fail_health_affinity.store(true, Ordering::Release);

            let deadline = std::time::Instant::now() + Duration::from_secs(2);
            let mut saw_capture_warning = false;
            while std::time::Instant::now() < deadline {
                if let Ok(evt) = sub.alerts.recv_timeout(Duration::from_millis(50)) {
                    match evt {
                        EventOut::CaptureWarning { id, .. } => {
                            assert_eq!(id, v_ids[1], "仅同进程其他活动视频路收 capture_warning");
                            saw_capture_warning = true;
                        }
                        EventOut::RouteError { id, .. } if id == v_ids[1] => {
                            panic!("跨路警告不得走 route_error");
                        }
                        _ => {}
                    }
                }
                if saw_capture_warning && v_handles[0].stopped.load(Ordering::Acquire) {
                    break;
                }
            }

            assert!(
                v_handles[0].stopped.load(Ordering::Acquire),
                "归属路必须被请求停止"
            );
            assert!(
                !v_handles[1].stopped.load(Ordering::Acquire),
                "其他视频路不得被连带停止"
            );
            assert!(
                saw_capture_warning,
                "其他活动视频路必须收到 capture_warning 事件"
            );

            let snap = state.hub.subscribe().snapshot;
            let owner = snap.routes.iter().find(|r| r.id == v_ids[0]).unwrap();
            let other_v = snap.routes.iter().find(|r| r.id == v_ids[1]).unwrap();
            let audio = snap.routes.iter().find(|r| r.id == a_ids[0]).unwrap();

            assert_eq!(
                owner.region_recording.as_ref().unwrap().border,
                "unavailable"
            );
            assert!(owner
                .region_recording
                .as_ref()
                .unwrap()
                .border_error
                .is_some());
            assert!(other_v.capture_warning.is_some());
            assert_eq!(other_v.state, STATE_RECORDING);
            assert!(
                audio.capture_warning.is_none(),
                "纯录音路不得收到 capture_warning"
            );
            state.shutdown_border_service();
        }

        /// 矩阵 6（AC-6）：纯音频校验失败不置门禁；调用返回 Err 一律保守置 cleanup_unknown；
        /// 返回句柄后取消则 stop+wait 并置 cleanup_unknown。
        #[test]
        fn unit_b3_desktop_audio_nohandle_conservative_unknown() {
            // 6a: 调用前校验失败不置 cleanup_unknown
            let (state, _) = setup_state();
            let backend = MockPipeline::ok();
            let err = state
                .start_audio_with(
                    vec![],
                    r"C:\out".to_string(),
                    &Settings::default(),
                    &backend,
                )
                .expect_err("空音源应在 planner 阶段拒绝");
            assert!(err.contains("E_INVALID_CONFIG"), "得到 {err}");
            assert!(
                state.cleanup_unknown.lock().unwrap().is_none(),
                "调用前拒绝不得置门禁"
            );

            // 6b: 实际调用返回 Err → 保守置 cleanup_unknown，不触发额外 stop/abort
            *backend.start_audio_err.lock().unwrap() = Some(RouteError::StartFailed {
                detail: r"C:\Users\carol\audio failed".to_string(),
            });
            let err = state
                .start_audio_with(
                    vec![AudioSourceIn::System],
                    r"C:\out".to_string(),
                    &Settings::default(),
                    &backend,
                )
                .expect_err("纯音频启动失败应返回错误");
            assert!(!err.contains(r"C:\Users\carol"), "路径必须脱敏：{err}");
            assert!(
                state.cleanup_unknown.lock().unwrap().is_some(),
                "AC-6 必须保守置门禁"
            );
            assert_eq!(backend.audio_stop_waits.load(Ordering::Acquire), 0);
            assert_eq!(backend.aborted_count.load(Ordering::Acquire), 0);

            *backend.start_audio_err.lock().unwrap() = None;
            let blocked = state
                .start_audio_with(
                    vec![AudioSourceIn::System],
                    r"C:\out".to_string(),
                    &Settings::default(),
                    &backend,
                )
                .expect_err("后续新录制必须被阻止");
            assert!(blocked.contains("E_CLEANUP_UNKNOWN"));
            state.shutdown_border_service();

            // 6c: 句柄返回后取消 → stop+wait 且置 cleanup_unknown
            let (state, _) = setup_state();
            let backend = MockPipeline::ok();
            let st_cancel = Arc::clone(&state);
            *backend.on_start_audio.lock().unwrap() = Some(Box::new(move || {
                if let Some(flag) = st_cancel.in_flight.lock().unwrap().as_ref() {
                    flag.store(true, Ordering::Release);
                }
            }));
            let err = state
                .start_audio_with(
                    vec![AudioSourceIn::System],
                    r"C:\out".to_string(),
                    &Settings::default(),
                    &backend,
                )
                .expect_err("句柄返回后取消应失败并置门禁");
            assert!(err.contains("E_CLEANUP_UNKNOWN"));
            assert_eq!(backend.audio_stop_waits.load(Ordering::Acquire), 1);
            assert!(state.cleanup_unknown.lock().unwrap().is_some());
            state.shutdown_border_service();
        }

        /// 矩阵 7：并发启动互斥 + 未初始化退出不创建服务 + 已初始化退出调用 shutdown。
        #[test]
        fn unit_b3_desktop_concurrent_start_and_exit_shutdown() {
            // 未初始化时退出不创建 border_service
            let fresh = CommandsState::new();
            fresh.shutdown_border_service();
            assert!(
                fresh.border_service.get().is_none(),
                "未初始化退出不得懒创建服务"
            );

            // 启动进行中 has_active_routes()==true 且二次启动拒绝
            let (state, native) = setup_state();
            let barrier = Arc::new(std::sync::Barrier::new(2));
            let b_cb = Arc::clone(&barrier);
            let backend = Arc::new(MockPipeline::ok());
            *backend.on_start_video.lock().unwrap() = Some(Box::new(move || {
                b_cb.wait();
                b_cb.wait();
            }));
            let st1 = Arc::clone(&state);
            let bk1 = Arc::clone(&backend);
            let t = std::thread::spawn(move || {
                st1.start_video_with(vec![window_route()], &Settings::default(), bk1.as_ref())
            });
            barrier.wait();
            assert!(state.has_active_routes(), "在途启动期间应视为活动");
            let dup = state
                .start_video_with(vec![window_route()], &Settings::default(), backend.as_ref())
                .expect_err("并发启动必须拒绝");
            assert!(dup.contains("E_ALREADY_RECORDING"));
            barrier.wait();
            t.join().expect("线程 join").expect("首个启动应成功");

            // 已初始化退出调用 shutdown
            state.shutdown_border_service();
            let deadline = std::time::Instant::now() + Duration::from_secs(1);
            while !native.shutdown_seen.load(Ordering::Acquire)
                && std::time::Instant::now() < deadline
            {
                std::thread::sleep(Duration::from_millis(10));
            }
            assert!(
                native.shutdown_seen.load(Ordering::Acquire),
                "退出必须关闭已初始化边框服务"
            );
        }

        /// 矩阵 8：终态不回退、revision 单调递增、诊断粘滞与脱敏。
        #[test]
        fn unit_b3_desktop_revision_monotonic_and_terminal_sticky() {
            let (state, native) = setup_state();
            let backend = MockPipeline::ok();
            let (ids, _) = state
                .start_video_with(vec![region_route(true)], &Settings::default(), &backend)
                .expect("启动成功");
            let id = &ids[0];
            assert_eq!(state.routes.lock().unwrap()[id].revision, 1);

            // 停止：revision 1 -> 2
            let stopped = state.stop_recording_slots();
            assert_eq!(stopped, ids);
            assert_eq!(state.routes.lock().unwrap()[id].revision, 2);

            // dispose 失败：border=unavailable + border_error 脱敏 + revision 2 -> 3
            native.fail_destroy.store(true, Ordering::Release);
            let fake = backend.last_video_handles.lock().unwrap()[0].clone();
            fake.fire_stopping_hook();
            let rev_after_err = state.routes.lock().unwrap()[id].revision;
            assert!(rev_after_err >= 3);
            let rr = state.routes.lock().unwrap()[id]
                .region_recording
                .clone()
                .unwrap();
            assert_eq!(rr.border, "unavailable");
            let b_err = rr.border_error.expect("应保留 border_error");
            assert!(!b_err.message.contains(r"C:\Users\alice"), "诊断必须脱敏");

            // 终态：revision 再递增，重复 mark_failed / mark_finalized 不回退也不再递增
            state.mark_finalized(&ids, &video_finalized(r"C:\out\done.mkv", None));
            let rev_final = state.routes.lock().unwrap()[id].revision;
            assert!(rev_final > rev_after_err);
            state.mark_failed(&ids, &RouteError::EncoderUnavailable, None);
            assert_eq!(state.routes.lock().unwrap()[id].state, STATE_FINALIZED);
            assert_eq!(state.routes.lock().unwrap()[id].revision, rev_final);
            state.shutdown_border_service();
        }

        /// 009A AC-2/3/4/P1：无状态尺寸计划逐路计算（窗口/显示器/区域、不可用与不支持拒绝）。
        #[test]
        fn unit_009a_plan_video_sizes_matrix() {
            let mons = vec![monitors::MonitorEntry {
                index: 0,
                x: 0,
                y: 0,
                width_px: 2560,
                height_px: 1440,
                is_primary: true,
                gdi_device_name: Some(r"\\.\DISPLAY1".into()),
                device_path: Some(r"\\?\DISPLAY#A#1".into()),
                friendly_name: Some("Display 1".into()),
                container_id: None,
                hmonitor: 0x1001,
                devmode_ok: true,
            }];
            let targets = vec![
                TargetIn::Window { hwnd: 100 },
                TargetIn::Window { hwnd: 200 },
                TargetIn::Monitor { index: 0 },
                TargetIn::Region {
                    display_device: r"\\?\DISPLAY#A#1".into(),
                    rect: RectIn {
                        x: 0,
                        y: 0,
                        w: 65,
                        h: 65,
                    },
                },
                TargetIn::Region {
                    display_device: r"\\?\DISPLAY#A#1".into(),
                    rect: RectIn {
                        x: 0,
                        y: 0,
                        w: 3000,
                        h: 64,
                    },
                },
            ];
            let res = plan_video_sizes_with(
                &targets,
                route::ResolutionCap::Max1280,
                &mons,
                |h| if h == 100 { Some((1080, 1920)) } else { None },
                |_| Err("未使用".into()),
            );
            assert_eq!(res[0].status, "ok");
            assert_eq!(res[0].output, Some(SizeInOut { w: 720, h: 1280 }));
            assert_eq!(res[1].status, "unavailable");
            assert_eq!(res[2].status, "ok");
            assert_eq!(res[2].output, Some(SizeInOut { w: 1280, h: 720 }));
            // 65×65 在 ≤1280 档不放大，输出 64×64（P1）
            assert_eq!(res[3].status, "ok");
            assert_eq!(res[3].output, Some(SizeInOut { w: 64, h: 64 }));
            // 3000×64 在 ≤1280 档输出短轴 < 64，拒绝该档（P1）
            assert_eq!(res[4].status, "unsupported");
            assert!(res[4].output.is_none());
        }

        #[test]
        fn unit_008b_viewport_dto_and_plan_matrix() {
            let parsed: TargetIn =
                serde_json::from_str(r#"{"kind":"viewport","hwnd":66052}"#).unwrap();
            assert_eq!(parsed, TargetIn::Viewport { hwnd: 66052 });
            assert_eq!(
                route_target(&parsed).unwrap(),
                route::RouteTarget::Viewport { hwnd: 66052 }
            );
            assert!(route_target(&TargetIn::Viewport { hwnd: 0 }).is_err());

            let targets = vec![
                TargetIn::Viewport { hwnd: 10 },
                TargetIn::Viewport { hwnd: 20 },
            ];
            let res = plan_video_sizes_with(
                &targets,
                route::ResolutionCap::Original,
                &[],
                |_| None,
                |h| {
                    if h == 10 {
                        Ok((1877, 1917))
                    } else {
                        Err("未检测到可见网页内容区".into())
                    }
                },
            );
            assert_eq!(res[0].status, "ok");
            assert_eq!(res[0].source, Some(SizeInOut { w: 1877, h: 1917 }));
            assert_eq!(res[0].output, Some(SizeInOut { w: 1876, h: 1916 }));
            assert_eq!(res[1].status, "unavailable");
            assert!(res[1]
                .reason
                .as_deref()
                .unwrap_or("")
                .contains("网页内容区"));

            // 非区域目标支持 video.quality 6 档透传（缺省仍为 Hd）
            let vp_max: RouteConfigIn = serde_json::from_str(
                r#"{"target":{"kind":"viewport","hwnd":10},"video":{"fps":60,"cursor":true,"quality":"max"},"audio":{"mode":"all_tracks","sources":[]},"output_dir":"C:\\out"}"#,
            )
            .unwrap();
            let planned = plan_routes(vec![vp_max]).unwrap();
            assert_eq!(planned[0].video.quality, route::VideoQuality::Max);
        }
    }
}
