//! 区域视频捕获基础（M18/REQ-21/22/24）：帧内裁剪坐标、失效闩锁与同尺寸 NV12。
//!
//! 关键约束（specs/002-recording-modes.md §3.4）：
//! - 裁剪走 `windows-capture` 的 `Frame::buffer_crop`（锁定的 2.0.1 **不检查终点越界**，
//!   调用前必须由 [`RegionCrop::validate_for_frame`] 校验 `0 ≤ start < end ≤ frame`）；
//! - 裁剪后直接按**实际区域尺寸**转 NV12（禁止画布缩放/letterbox）；
//! - 生产者（WGC 回调线程）在 capture_ended **之前**同步闩锁首因；worker 结束后重读，
//!   杜绝「检查为空 → 事件入队 → 结束」竞态。

use std::sync::{Arc, Mutex};

/// 单显示器帧内裁剪矩形（半开区间；相对显示器帧左上角）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegionCrop {
    pub start_x: u32,
    pub start_y: u32,
    pub end_x: u32,
    pub end_y: u32,
}

impl RegionCrop {
    /// 构造并校验非空区间（`start < end`；不检查帧终点——见 [`Self::validate_for_frame`]）。
    pub fn new(start_x: u32, start_y: u32, end_x: u32, end_y: u32) -> Result<Self, String> {
        if start_x >= end_x || start_y >= end_y {
            return Err(format!(
                "区域裁剪矩形无效（start=({start_x},{start_y}) end=({end_x},{end_y})）"
            ));
        }
        Ok(Self {
            start_x,
            start_y,
            end_x,
            end_y,
        })
    }

    pub fn width(&self) -> u32 {
        self.end_x - self.start_x
    }

    pub fn height(&self) -> u32 {
        self.end_y - self.start_y
    }

    /// 调用 `Frame::buffer_crop` **之前**的边界校验（锁定库只检查 start<end）。
    pub fn validate_for_frame(&self, frame_width: u32, frame_height: u32) -> Result<(), String> {
        if self.start_x >= self.end_x
            || self.start_y >= self.end_y
            || self.end_x > frame_width
            || self.end_y > frame_height
        {
            return Err(format!(
                "区域裁剪越界（crop=({},{})..({},{}) frame={frame_width}x{frame_height}）",
                self.start_x, self.start_y, self.end_x, self.end_y
            ));
        }
        if self.width() < 2 || self.height() < 2 {
            return Err(format!(
                "区域裁剪尺寸过小（{}x{}；NV12 要求 ≥2x2）",
                self.width(),
                self.height()
            ));
        }
        Ok(())
    }
}

/// 区域帧校验（生产者回调；M18/REQ-24 分辨率变化/裁剪越界 → 停路保留原因）。
///
/// `frame_*` = WGC 实际帧尺寸；启动时 `full_*` = 显示器物理尺寸。任何不一致都返回
/// 首因字符串（调用方同步闩锁后停采集），不得缩放/重复旧帧。
pub fn validate_region_frame(
    crop: &RegionCrop,
    full_width: u32,
    full_height: u32,
    frame_width: u32,
    frame_height: u32,
) -> Result<(), String> {
    if frame_width != full_width || frame_height != full_height {
        return Err(format!(
            "显示器分辨率变化（启动 {full_width}x{full_height}，当前 {frame_width}x{frame_height}）"
        ));
    }
    crop.validate_for_frame(frame_width, frame_height)
        .map_err(|e| format!("区域裁剪越界：{e}"))
}

/// 区域捕获失效首因闩锁（生产者写、worker 读；首因生效）。
#[derive(Clone, Debug, Default)]
pub struct CaptureLossLatch {
    inner: Arc<Mutex<Option<String>>>,
}

impl CaptureLossLatch {
    pub fn new() -> Self {
        Self::default()
    }

    /// 同步闩锁首因（生产者：WGC `on_closed` / 尺寸变化 / crop 越界）。
    pub fn latch(&self, reason: impl Into<String>) {
        let mut guard = self.inner.lock().expect("region loss 锁");
        if guard.is_none() {
            *guard = Some(reason.into());
        }
    }

    pub fn get(&self) -> Option<String> {
        self.inner.lock().expect("region loss 锁").clone()
    }

    pub fn is_set(&self) -> bool {
        self.inner.lock().expect("region loss 锁").is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_region_crop_bounds_rejects_end_past_frame() {
        let crop = RegionCrop::new(10, 20, 110, 80).expect("有效矩形");
        assert_eq!((crop.width(), crop.height()), (100, 60));
        crop.validate_for_frame(200, 100).expect("边界内");
        let err = crop
            .validate_for_frame(100, 100)
            .expect_err("end_x 越界必须拒绝（锁定库不检查终点）");
        assert!(err.contains("越界"), "得到 {err}");
        let err = RegionCrop::new(5, 5, 5, 9).expect_err("零宽必须拒绝");
        assert!(err.contains("无效"), "得到 {err}");
    }

    #[test]
    fn unit_region_crop_requires_even_nv12_minimum() {
        let crop = RegionCrop::new(0, 0, 1, 10).expect("构造允许");
        assert!(crop.validate_for_frame(100, 100).is_err(), "1px 宽不可编码");
    }

    #[test]
    fn unit_region_frame_resolution_change_and_crop_bounds_latch_reason() {
        let crop = RegionCrop::new(100, 100, 502, 400).expect("crop");
        // 分辨率变化（帧尺寸 != 启动显示器尺寸）→ 明确原因。
        let err =
            validate_region_frame(&crop, 1920, 1080, 1280, 720).expect_err("分辨率变化必须停路");
        assert!(err.contains("分辨率变化"), "得到 {err}");
        // crop 终点越界（锁定库不检查）→ 明确原因（尺寸与启动一致时仍越界）。
        let err = validate_region_frame(&crop, 300, 300, 300, 300).expect_err("crop 越界必须停路");
        assert!(err.contains("越界"), "得到 {err}");
        validate_region_frame(&crop, 1920, 1080, 1920, 1080).expect("有效帧");
    }

    #[test]
    fn unit_region_loss_latch_first_cause_wins() {
        let latch = CaptureLossLatch::new();
        assert!(!latch.is_set());
        latch.latch("显示器移除");
        latch.latch("几何变化");
        assert_eq!(latch.get().as_deref(), Some("显示器移除"));
    }
}
