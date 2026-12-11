//! 009A 随录制源比例输出：纯几何计算、量化容差与 P3 恢复幕次状态机（零平台依赖）。

use std::fmt;
use std::time::{Duration, Instant};

/// 区域选区与区域输出双下限（P1 政策：每轴 ≥ 64）。
pub const REGION_MIN_AXIS: u32 = 64;
/// 窗口/显示器 NV12 最小偶尺寸。
pub const VIDEO_MIN_AXIS: u32 = 2;
/// P3 政策：同比例恢复幕次逻辑期限（3s）。
pub const RECOVERY_EPISODE_TTL: Duration = Duration::from_secs(3);

/// 共享输出分辨率长边上限档位（AC-2；仅等比缩小，绝不放大）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ResolutionCap {
    #[default]
    Original,
    Max3840,
    Max2560,
    Max1920,
    Max1280,
}

impl ResolutionCap {
    pub const fn max_long_edge(self) -> Option<u32> {
        match self {
            Self::Original => None,
            Self::Max3840 => Some(3840),
            Self::Max2560 => Some(2560),
            Self::Max1920 => Some(1920),
            Self::Max1280 => Some(1280),
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Original => "original",
            Self::Max3840 => "3840",
            Self::Max2560 => "2560",
            Self::Max1920 => "1920",
            Self::Max1280 => "1280",
        }
    }

    pub fn from_str_opt(s: &str) -> Option<Self> {
        match s {
            "original" => Some(Self::Original),
            "3840" => Some(Self::Max3840),
            "2560" => Some(Self::Max2560),
            "1920" => Some(Self::Max1920),
            "1280" => Some(Self::Max1280),
            _ => None,
        }
    }
}

/// 几何计算拒绝原因（AC-4 / P1）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AspectError {
    ZeroSource,
    SourceTooSmall {
        src_w: u32,
        src_h: u32,
        min_axis: u32,
    },
    OutputTooSmall {
        src_w: u32,
        src_h: u32,
        out_w: u32,
        out_h: u32,
        min_axis: u32,
    },
    ToleranceExceeded {
        src_w: u32,
        src_h: u32,
        out_w: u32,
        out_h: u32,
    },
}

impl fmt::Display for AspectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroSource => write!(f, "录制源尺寸为空（0×0）"),
            Self::SourceTooSmall {
                src_w,
                src_h,
                min_axis,
            } => write!(f, "录制源尺寸过小（{src_w}×{src_h}，每轴需 ≥{min_axis}）"),
            Self::OutputTooSmall {
                src_w,
                src_h,
                out_w,
                out_h,
                min_axis,
            } => write!(
                f,
                "源 {src_w}×{src_h} 在当前档位下输出 {out_w}×{out_h} 低于下限（每轴需 ≥{min_axis}）"
            ),
            Self::ToleranceExceeded {
                src_w,
                src_h,
                out_w,
                out_h,
            } => write!(
                f,
                "源 {src_w}×{src_h} 量化到 {out_w}×{out_h} 后比例偏差达到或超过 2px，已拒绝"
            ),
        }
    }
}

/// 计算随源比例的冻结输出偶数尺寸（AC-1/2/4、P1）。
///
/// 规则：
/// - 长边 `B = min(L, cap)`，实际偶数长边 `out_long = B & !1`（绝不放大）；
/// - 短边取最接近 `out_long * S / L` 且 `<= min(S, out_long)` 的偶数（不强拉到 2px）；
/// - 精确整数容差：`|out_short * L - out_long * S| < 2 * L`（严格小于 2 输出像素）；
/// - 源与输出两轴均满足 `>= min_axis`（区域 64，窗口/显示器 2）。
pub fn compute_output_size(
    src_w: u32,
    src_h: u32,
    cap: ResolutionCap,
    min_axis: u32,
) -> Result<(u32, u32), AspectError> {
    if src_w == 0 || src_h == 0 {
        return Err(AspectError::ZeroSource);
    }
    let min_req = min_axis.max(VIDEO_MIN_AXIS);
    if src_w < min_req || src_h < min_req {
        return Err(AspectError::SourceTooSmall {
            src_w,
            src_h,
            min_axis: min_req,
        });
    }

    let landscape = src_w >= src_h;
    let (long_s, short_s) = if landscape {
        (src_w, src_h)
    } else {
        (src_h, src_w)
    };
    let target_long = long_s.min(cap.max_long_edge().unwrap_or(long_s));
    let out_long = target_long & !1;
    if out_long < min_req {
        let (ow, oh) = if landscape {
            (out_long, 0)
        } else {
            (0, out_long)
        };
        return Err(AspectError::OutputTooSmall {
            src_w,
            src_h,
            out_w: ow,
            out_h: oh,
            min_axis: min_req,
        });
    }

    let num = u64::from(out_long) * u64::from(short_s);
    let den = u64::from(long_s);
    // AC-4：连续投影短边已不足 2px 时直接拒绝，不得为满足最小尺寸强行拉到 2px。
    if num < u64::from(VIDEO_MIN_AXIS) * den {
        let (ow, oh) = if landscape {
            (out_long, 0)
        } else {
            (0, out_long)
        };
        return Err(AspectError::OutputTooSmall {
            src_w,
            src_h,
            out_w: ow,
            out_h: oh,
            min_axis: min_req,
        });
    }
    let floor_even = ((num / den) as u32) & !1;
    let ceil_even = floor_even.saturating_add(2);
    let max_short = short_s.min(out_long);

    let mut best: Option<(u32, u64)> = None;
    for cand in [floor_even, ceil_even] {
        if cand < VIDEO_MIN_AXIS || cand > max_short {
            continue;
        }
        let err = (u64::from(cand) * den).abs_diff(num);
        if best.map(|(_, b_err)| err < b_err).unwrap_or(true) {
            best = Some((cand, err));
        }
    }

    let (out_short, err) = match best {
        Some(pair) => pair,
        None => {
            let (ow, oh) = if landscape {
                (out_long, 0)
            } else {
                (0, out_long)
            };
            return Err(AspectError::OutputTooSmall {
                src_w,
                src_h,
                out_w: ow,
                out_h: oh,
                min_axis: min_req,
            });
        }
    };

    let (out_w, out_h) = if landscape {
        (out_long, out_short)
    } else {
        (out_short, out_long)
    };

    // AC-4：相对连续等比投影，短轴偏差严格小于 2 个输出像素。
    if err >= 2 * den {
        return Err(AspectError::ToleranceExceeded {
            src_w,
            src_h,
            out_w,
            out_h,
        });
    }
    // P1：量化输出每轴须满足 min_axis（如区域 ≥ 64）。
    if out_short < min_req {
        return Err(AspectError::OutputTooSmall {
            src_w,
            src_h,
            out_w,
            out_h,
            min_axis: min_req,
        });
    }

    Ok((out_w, out_h))
}

/// 运行期源比例一致性判定（AC-5）：相对冻结输出尺寸，当前源投影到输出长边后短轴偏差严格 < 2px。
pub fn is_same_aspect(cur_w: u32, cur_h: u32, frozen_out_w: u32, frozen_out_h: u32) -> bool {
    if cur_w == 0 || cur_h == 0 || frozen_out_w == 0 || frozen_out_h == 0 {
        return false;
    }
    if (frozen_out_w > frozen_out_h && cur_w < cur_h)
        || (frozen_out_h > frozen_out_w && cur_h < cur_w)
    {
        return false;
    }
    let (cur_l, cur_s, out_l, out_s) = if frozen_out_w >= frozen_out_h {
        (
            u64::from(cur_w),
            u64::from(cur_h),
            u64::from(frozen_out_w),
            u64::from(frozen_out_h),
        )
    } else {
        (
            u64::from(cur_h),
            u64::from(cur_w),
            u64::from(frozen_out_h),
            u64::from(frozen_out_w),
        )
    };
    (out_s * cur_l).abs_diff(out_l * cur_s) < 2 * cur_l
}

/// P3 政策：同比例 resize 恢复动作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecoveryAction {
    /// 需对帧池执行一次 `Recreate` 到当前候选尺寸。
    Recreate,
    /// 当前尺寸已在幕次候选槽内（如 A-B-A），不再重复重建，等待可读帧或到期。
    WaitExistingSlot,
    /// 幕次超时或超出 2 次重建 / 2 候选槽上限 → 停路保留。
    Fail(&'static str),
}

/// P3 政策：同一捕获会话内的 3s 同比例恢复幕次（最多 2 次 Recreate、固定 2 候选槽）。
#[derive(Clone, Debug)]
pub struct RecoveryEpisode {
    started_at: Instant,
    recreates: u8,
    candidates: [Option<(u32, u32)>; 2],
    active_candidate: (u32, u32),
}

impl RecoveryEpisode {
    /// 开启新幕次并记录首个待恢复候选（消耗第 1 次 Recreate 与第 1 个候选槽）。
    pub fn start(now: Instant, first_candidate: (u32, u32)) -> Self {
        Self {
            started_at: now,
            recreates: 1,
            candidates: [Some(first_candidate), None],
            active_candidate: first_candidate,
        }
    }

    pub fn is_expired(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.started_at) >= RECOVERY_EPISODE_TTL
    }

    /// 活动幕次内遇到需要修复的同比例尺寸变化。
    pub fn on_resize_needed(&mut self, now: Instant, candidate: (u32, u32)) -> RecoveryAction {
        if self.is_expired(now) {
            return RecoveryAction::Fail("同比例捕获恢复超时（3s）");
        }
        if self.candidates.contains(&Some(candidate)) {
            // A-B-A 在同一幕次内不重建第二个 A。
            self.active_candidate = candidate;
            return RecoveryAction::WaitExistingSlot;
        }
        if self.recreates >= 2 {
            return RecoveryAction::Fail("同比例捕获恢复超出最多 2 次重建上限");
        }
        if let Some(slot) = self.candidates.iter_mut().find(|s| s.is_none()) {
            *slot = Some(candidate);
            self.recreates += 1;
            self.active_candidate = candidate;
            RecoveryAction::Recreate
        } else {
            RecoveryAction::Fail("同比例捕获恢复超出 2 个候选尺寸槽上限")
        }
    }

    /// 收到匹配当前候选且成功 readback 的帧：未到期返回 `true`（幕次结束）；到期返回 `false`（单调失利）。
    pub fn on_readable_success(&self, now: Instant, size: (u32, u32)) -> bool {
        !self.is_expired(now) && size == self.active_candidate
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_aspect_matrix_all_shapes_and_caps() {
        // 横屏 16:9
        assert_eq!(
            compute_output_size(1920, 1080, ResolutionCap::Original, VIDEO_MIN_AXIS).unwrap(),
            (1920, 1080)
        );
        assert_eq!(
            compute_output_size(1920, 1080, ResolutionCap::Max1280, VIDEO_MIN_AXIS).unwrap(),
            (1280, 720)
        );
        // 绝不放大
        assert_eq!(
            compute_output_size(1280, 720, ResolutionCap::Max3840, VIDEO_MIN_AXIS).unwrap(),
            (1280, 720)
        );
        // 竖屏 9:16
        assert_eq!(
            compute_output_size(1080, 1920, ResolutionCap::Max1280, VIDEO_MIN_AXIS).unwrap(),
            (720, 1280)
        );
        // 4:3 与 3:2
        assert_eq!(
            compute_output_size(1600, 1200, ResolutionCap::Max1280, VIDEO_MIN_AXIS).unwrap(),
            (1280, 960)
        );
        assert_eq!(
            compute_output_size(1500, 1000, ResolutionCap::Max1280, VIDEO_MIN_AXIS).unwrap(),
            (1280, 854)
        );
        // 超宽 2560×1080
        assert_eq!(
            compute_output_size(2560, 1080, ResolutionCap::Max1920, VIDEO_MIN_AXIS).unwrap(),
            (1920, 810)
        );
    }

    #[test]
    fn unit_aspect_region_p1_odd_and_min64() {
        // P1：65×65 选区 Original → 64×64（65×65 像素全部参与重采样）
        assert_eq!(
            compute_output_size(65, 65, ResolutionCap::Original, REGION_MIN_AXIS).unwrap(),
            (64, 64)
        );
        // P1：63×64 选区物理尺寸 < 64 拒绝
        assert!(matches!(
            compute_output_size(63, 64, ResolutionCap::Original, REGION_MIN_AXIS),
            Err(AspectError::SourceTooSmall { .. })
        ));
        // P1：3000×64 在 ≤1280 档输出短边 < 64 → 拒绝该档，不自动改档
        assert!(matches!(
            compute_output_size(3000, 64, ResolutionCap::Max1280, REGION_MIN_AXIS),
            Err(AspectError::OutputTooSmall { .. })
        ));
    }

    #[test]
    fn unit_aspect_ac4_no_min2_stretch() {
        // AC-4：极端细长不得强拉到 2px
        assert!(compute_output_size(1000, 1, ResolutionCap::Original, VIDEO_MIN_AXIS).is_err());
        assert!(compute_output_size(3840, 2, ResolutionCap::Max1280, VIDEO_MIN_AXIS).is_err());
    }

    #[test]
    fn unit_aspect_same_aspect_guard() {
        assert!(is_same_aspect(1920, 1080, 1280, 720));
        assert!(is_same_aspect(2560, 1440, 1280, 720));
        assert!(!is_same_aspect(1920, 1200, 1280, 720));
        assert!(!is_same_aspect(720, 1280, 1280, 720));
    }

    #[test]
    fn unit_p3_recovery_episode_limits_and_aba() {
        let t0 = Instant::now();
        let mut ep = RecoveryEpisode::start(t0, (1920, 1080));
        // 第 2 个新候选允许 Recreate
        assert_eq!(
            ep.on_resize_needed(t0 + Duration::from_millis(500), (2560, 1440)),
            RecoveryAction::Recreate
        );
        // A-B-A 回到第 1 候选：不重建第二个 A
        assert_eq!(
            ep.on_resize_needed(t0 + Duration::from_millis(900), (1920, 1080)),
            RecoveryAction::WaitExistingSlot
        );
        // 第 3 个新候选 → 拒绝停路
        assert!(matches!(
            ep.on_resize_needed(t0 + Duration::from_millis(1200), (3840, 2160)),
            RecoveryAction::Fail(_)
        ));
        // 匹配当前候选且在 3s 内成功可读 → 结束幕次
        assert!(ep.on_readable_success(t0 + Duration::from_millis(1500), (1920, 1080)));
        // 超过 3s → 单调失败
        assert!(!ep.on_readable_success(t0 + Duration::from_secs(3), (1920, 1080)));
    }
}
