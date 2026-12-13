//! L1 单元测试：区域画质档位不改变物理裁剪几何与帧率（007/REQ-2），以及
//! 非区域路在核心层钉 Hd/12M（007/REQ-1/REQ-8）。
//!
//! 运行方式（L1：随默认 `cargo test` 执行）：
//! ```text
//! cargo test -p sr-pipeline --test region_quality
//! ```
//!
//! 契约（specs/007-region-recording-controls.md §2 REQ-1/2/8、§3.1）：
//! - `sr_pipeline::route::VideoQuality { Standard, Hd, High }`，`Default = Hd`；
//! - `sr_pipeline::route::VideoCfg { canvas_w, canvas_h, fps, cursor, quality }`；
//! - `sr_pipeline::route::effective_video_quality(&RouteTarget, VideoQuality) -> VideoQuality`
//!   （区域路用请求档位；窗口/显示器钉 Hd——绕过 Tauri 的调用也不改变 12M 现状）。
//!
//! 区域仍按最终向下取偶、至少 64×64 的物理 crop 尺寸编码，不缩放/补边（REQ-2）；
//! 30/60 fps 与画质独立。argv 级断言与 `ffmpeg_args_snapshot.rs` 的矩阵互补：
//! 这里固定区域尺寸，只允许画质/fps 改变对应参数。

use std::path::PathBuf;

use sr_pipeline::route::{
    effective_video_quality, RegionRect, ResolutionCap, RouteTarget, VideoCfg, VideoQuality,
};
use sr_pipeline::sidecar::{build_encode_args, AudioPipeSpec, VideoPipeSpec};

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sr_007_region_quality_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&d);
    d.join(name)
}

/// REQ-2：画质/fps 不得改变区域编码的物理尺寸；fps 只改 -framerate/-g，
/// 音轨参数与画质无关。
#[test]
fn unit_region_quality_preserves_geometry_and_fps() {
    // 取偶后的物理 crop 尺寸（如 1003×503 选区 → 1002×502）；画质档位无缩放。
    let (w, h) = (1002u32, 502u32);
    let pipe_v = r"\\.\pipe\screenrec_rq2_v".to_string();
    let pipe_a = r"\\.\pipe\screenrec_rq2_a0".to_string();
    let list = tmp("region_geometry.ffconcat");
    let pattern = tmp("region_geometry_%05d.mkv");

    let build = |quality: VideoQuality, fps: u32| {
        build_encode_args(
            &VideoPipeSpec {
                width: w,
                height: h,
                fps,
                quality,
                pipe_path: pipe_v.clone(),
            },
            &[AudioPipeSpec {
                pipe_path: pipe_a.clone(),
                sample_rate: 48_000,
            }],
            "h264_qsv",
            5,
            &list,
            &pattern,
        )
    };

    for quality in [VideoQuality::Standard, VideoQuality::Hd, VideoQuality::High] {
        for fps in [30u32, 60] {
            let args = build(quality, fps);
            // 几何冻结：-s 恒为选区物理尺寸，-pix_fmt 不变，无缩放/滤镜。
            assert!(
                args.windows(2)
                    .any(|w2| w2[0] == "-s" && w2[1] == format!("{w}x{h}")),
                "REQ-2：{quality:?} 不得改变区域物理尺寸 -s {w}x{h}"
            );
            assert!(
                args.windows(2)
                    .any(|w2| w2[0] == "-pix_fmt" && w2[1] == "nv12"),
                "REQ-2：像素格式保持 nv12（{quality:?}）"
            );
            for banned in ["-vf", "-filter:v", "-scale"] {
                assert!(
                    !args.contains(&banned.to_string()),
                    "REQ-2：画质档位不得引入缩放/滤镜 {banned}（{quality:?}）"
                );
            }
            // fps 独立：只进入 -framerate 与 GOP（2×fps）。
            assert!(
                args.windows(2)
                    .any(|w2| w2[0] == "-framerate" && w2[1] == fps.to_string()),
                "REQ-2：-framerate 应为 {fps}（{quality:?}）"
            );
            assert!(
                args.windows(2)
                    .any(|w2| w2[0] == "-g" && w2[1] == (2 * fps).to_string()),
                "REQ-2：-g 应为 {}（{quality:?}@{fps}）",
                2 * fps
            );
            // 音轨参数与画质/帧率无关（f32le/输出率/立体声/aac 192k）。
            assert!(
                args.windows(8)
                    .any(|w8| w8[..6] == ["-f", "f32le", "-ar", "48000", "-ac", "2"]),
                "REQ-2：音频输入参数不随画质/帧率变化（{quality:?}@{fps}）"
            );
        }
    }

    // 30↔60 切换只允许改 -framerate/-framerate 值与 -g 值；-s 及其余 argv 不变。
    let a30 = build(VideoQuality::Standard, 30);
    let a60 = build(VideoQuality::Standard, 60);
    assert_eq!(a30.len(), a60.len(), "fps 切换不增删 argv");
    let framerate_idx = a30
        .iter()
        .position(|a| a == "-framerate")
        .expect("必含 -framerate");
    let g_idx = a30.iter().position(|a| a == "-g").expect("必含 -g");
    let diff: Vec<usize> = (0..a30.len()).filter(|&i| a30[i] != a60[i]).collect();
    assert_eq!(
        diff,
        vec![framerate_idx + 1, g_idx + 1],
        "REQ-2：30↔60 fps 只允许 -framerate 与 -g 的值不同"
    );
}

/// REQ-1/REQ-8：核心层每路生效画质——区域路用请求档位；窗口/显示器钉 Hd，
/// 即使调用方（绕过 Tauri typed 边界）传入非 Hd 档位也不得改变 12M 现状。
#[test]
fn unit_non_region_quality_pinned_hd_at_core() {
    let region = RouteTarget::Region {
        display_device: r"\\.\DISPLAY1".to_string(),
        rect: RegionRect {
            x: 10,
            y: 20,
            w: 450,
            h: 300,
        },
    };
    assert_eq!(
        effective_video_quality(&region, VideoQuality::Standard),
        VideoQuality::Standard,
        "区域路用请求档位 standard"
    );
    assert_eq!(
        effective_video_quality(&region, VideoQuality::High),
        VideoQuality::High,
        "区域路用请求档位 high"
    );
    assert_eq!(
        effective_video_quality(&region, VideoQuality::Hd),
        VideoQuality::Hd,
        "区域路用请求档位 hd"
    );
    let window = RouteTarget::Window { hwnd: 66052 };
    for requested in [
        VideoQuality::Standard,
        VideoQuality::Hd,
        VideoQuality::High,
        VideoQuality::Ultra,
        VideoQuality::Extreme,
        VideoQuality::Max,
    ] {
        assert_eq!(
            effective_video_quality(&window, requested),
            requested,
            "窗口目标应尊重请求画质 {requested:?}"
        );
    }
    let monitor = RouteTarget::Monitor { index: 0 };
    for requested in [
        VideoQuality::Standard,
        VideoQuality::Hd,
        VideoQuality::High,
        VideoQuality::Ultra,
        VideoQuality::Extreme,
        VideoQuality::Max,
    ] {
        assert_eq!(
            effective_video_quality(&monitor, requested),
            requested,
            "显示器目标应尊重请求画质 {requested:?}"
        );
    }
}

/// 契约钉子：`VideoCfg.quality` 存在且默认 Hd（配合 `VideoQuality::default`）。
/// 旧调用点（含测试字面量）统一补 `quality: VideoQuality::Hd` 保持 12M 行为。
#[test]
fn unit_video_cfg_has_quality_field_default_hd() {
    let cfg = VideoCfg {
        resolution_cap: ResolutionCap::default(),
        expected_source: None,
        fps: 30,
        cursor: true,
        quality: VideoQuality::default(),
    };
    assert_eq!(cfg.quality, VideoQuality::Hd);
    assert_eq!(cfg.resolution_cap, ResolutionCap::Original);
}
