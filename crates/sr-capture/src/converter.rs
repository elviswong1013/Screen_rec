//! 009A 统一全图 BGRA → NV12 转换器（无固定画布、无黑边 compose）。
//!
//! - 同尺寸 `(src_w, src_h) == (out_w, out_h)`：跳过缩放直接 `bgra_to_nv12`；
//! - 异尺寸：`fast_image_resize`（Bilinear U8x4）全图等比缩放至冻结偶数尺寸后再转 NV12。

use fast_image_resize::images::Image;
use fast_image_resize::{PixelType, ResizeAlg, ResizeOptions, Resizer};

/// 单一全图转换器（窗口、显示器、区域三类视频路共用；回调线程私有）。
pub struct SourceAspectConverter {
    out_w: u32,
    out_h: u32,
    nv12: Vec<u8>,
    resizer: Resizer,
    scaled: Option<Image<'static>>,
}

impl SourceAspectConverter {
    pub fn new(out_w: u32, out_h: u32) -> Self {
        assert!(
            out_w >= 2 && out_h >= 2 && out_w % 2 == 0 && out_h % 2 == 0,
            "输出 NV12 尺寸必须为 ≥2 的偶数（得到 {out_w}×{out_h}）"
        );
        Self {
            out_w,
            out_h,
            nv12: vec![0u8; out_w as usize * out_h as usize * 3 / 2],
            resizer: Resizer::new(),
            scaled: None,
        }
    }

    pub fn output_size(&self) -> (u32, u32) {
        (self.out_w, self.out_h)
    }

    /// 将紧凑 BGRA（`src_w×src_h`）转换为冻结输出尺寸的 NV12（无黑边、无裁切）。
    pub fn convert(&mut self, bgra: &[u8], src_w: u32, src_h: u32) -> &[u8] {
        debug_assert_eq!(bgra.len(), src_w as usize * src_h as usize * 4);
        if src_w == self.out_w && src_h == self.out_h {
            bgra_to_nv12(bgra, self.out_w, self.out_h, &mut self.nv12);
            return &self.nv12;
        }
        let src_img = Image::from_vec_u8(src_w, src_h, bgra.to_vec(), PixelType::U8x4)
            .expect("源帧尺寸与字节长度不符");
        let dst = self
            .scaled
            .get_or_insert_with(|| Image::new(self.out_w, self.out_h, PixelType::U8x4));
        let opts = ResizeOptions::new().resize_alg(ResizeAlg::Convolution(
            fast_image_resize::FilterType::Bilinear,
        ));
        self.resizer
            .resize(&src_img, dst, &opts)
            .expect("fast_image_resize 缩放失败");
        bgra_to_nv12(dst.buffer(), self.out_w, self.out_h, &mut self.nv12);
        &self.nv12
    }
}

/// BGRA → NV12（BT.601 limited；2×2 均值色度；与 S1/S1b 实测同款实现）。
pub(crate) fn bgra_to_nv12(bgra: &[u8], w: u32, h: u32, nv12: &mut [u8]) {
    let (w, h) = (w as usize, h as usize);
    debug_assert_eq!(nv12.len(), w * h * 3 / 2);
    let (y_plane, uv_plane) = nv12.split_at_mut(w * h);
    for y in (0..h).step_by(2) {
        let r0 = y * w;
        let r1 = r0 + w;
        for x in (0..w).step_by(2) {
            let i00 = (r0 + x) * 4;
            let i01 = i00 + 4;
            let i10 = (r1 + x) * 4;
            let i11 = i10 + 4;
            let (b0, g0, r0c) = (bgra[i00] as i32, bgra[i00 + 1] as i32, bgra[i00 + 2] as i32);
            let (b1, g1, r1c) = (bgra[i01] as i32, bgra[i01 + 1] as i32, bgra[i01 + 2] as i32);
            let (b2, g2, r2c) = (bgra[i10] as i32, bgra[i10 + 1] as i32, bgra[i10 + 2] as i32);
            let (b3, g3, r3c) = (bgra[i11] as i32, bgra[i11 + 1] as i32, bgra[i11 + 2] as i32);
            y_plane[r0 + x] = clamp_y((77 * r0c + 150 * g0 + 29 * b0) >> 8);
            y_plane[r0 + x + 1] = clamp_y((77 * r1c + 150 * g1 + 29 * b1) >> 8);
            y_plane[r1 + x] = clamp_y((77 * r2c + 150 * g2 + 29 * b2) >> 8);
            y_plane[r1 + x + 1] = clamp_y((77 * r3c + 150 * g3 + 29 * b3) >> 8);
            let bavg = (b0 + b1 + b2 + b3) >> 2;
            let gavg = (g0 + g1 + g2 + g3) >> 2;
            let ravg = (r0c + r1c + r2c + r3c) >> 2;
            let uv_i = (y / 2) * w + (x / 2) * 2;
            uv_plane[uv_i] = clamp_uv(((-43 * ravg - 85 * gavg + 128 * bavg) >> 8) + 128);
            uv_plane[uv_i + 1] = clamp_uv(((128 * ravg - 107 * gavg - 21 * bavg) >> 8) + 128);
        }
    }
}

#[inline]
fn clamp_y(v: i32) -> u8 {
    v.clamp(16, 235) as u8
}

#[inline]
fn clamp_uv(v: i32) -> u8 {
    v.clamp(16, 240) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid_bgra(w: u32, h: u32, b: u8, g: u8, r: u8) -> Vec<u8> {
        let mut buf = vec![0u8; w as usize * h as usize * 4];
        for px in buf.chunks_exact_mut(4) {
            px.copy_from_slice(&[b, g, r, 255]);
        }
        buf
    }

    #[test]
    fn unit_converter_same_size_direct_no_black_bars() {
        let mut conv = SourceAspectConverter::new(64, 64);
        let bgra = solid_bgra(64, 64, 200, 200, 200);
        let nv12 = conv.convert(&bgra, 64, 64);
        assert_eq!(nv12.len(), 64 * 64 * 3 / 2);
        // 整帧均为亮灰，无任何 studio-black(Y=16) 黑边
        assert!(nv12[..64 * 64].iter().all(|&y| y > 150));
    }

    #[test]
    fn unit_converter_odd_region_resamples_full_frame_no_letterbox() {
        // P1：65×65 奇数选区全部像素参与重采样到 64×64
        let mut conv = SourceAspectConverter::new(64, 64);
        let bgra = solid_bgra(65, 65, 180, 180, 180);
        let nv12 = conv.convert(&bgra, 65, 65);
        assert_eq!(nv12.len(), 64 * 64 * 3 / 2);
        assert!(nv12[..64 * 64].iter().all(|&y| y > 140));
    }
}
