//! A picture's mipmaps, made on the CPU by successive halving (journal/D-007, R7): what the GPU samples when a
//! picture shows smaller than its pixels, an underlay at small zoom, without the shimmer of skipped pixels. No
//! compute shader: WebGL2 has none.
//!
//! For underlays ([`chain`]), the levels are premultiplied by alpha, as egui's renderer blends them, and averaged in
//! the picture's own sRGB-encoded values, as egui's filtering mixes them in its plain `Rgba8Unorm` texture. For the
//! 3D view's textures ([`chain_linear`], journal/D-008, R9), sampled as sRGB (`Rgba8UnormSrgb`) and blended with
//! straight alpha, the levels keep straight alpha and are averaged in linear light, as the GPU filters them.

use image::RgbaImage;

/// The picture, its colours premultiplied by its alpha, and its mip levels, from itself down to one pixel: each level
/// half the one before, rounded down, at least one pixel, as the GPU sizes them.
pub(crate) fn chain(mut picture: RgbaImage) -> Vec<RgbaImage> {
    for pixel in picture.pixels_mut() {
        let [r, g, b, a] = pixel.0;
        let times = |c: u8| {
            u8::try_from((u32::from(c) * u32::from(a) + 127) / 255)
                .expect("a byte times a fraction")
        };
        pixel.0 = [times(r), times(g), times(b), a];
    }
    let mut levels = vec![picture];
    while let Some(last) = levels.last()
        && (last.width() > 1 || last.height() > 1)
    {
        levels.push(halved(last));
    }
    levels
}

/// The picture and its mip levels, as [`chain`] sizes them, averaged in linear light with straight alpha: each
/// pixel's colour the alpha-weighted mean of the linear colours under it, encoded back to sRGB.
pub(crate) fn chain_linear(picture: RgbaImage) -> Vec<RgbaImage> {
    let decode: Vec<f32> = (0..=255_u8)
        .map(|c| {
            let c = f32::from(c) / 255.0;
            if c <= 0.040_45 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        })
        .collect();
    let encode = |linear: f32| {
        let c = linear.clamp(0.0, 1.0);
        let c = if c <= 0.003_130_8 {
            c * 12.92
        } else {
            1.055 * c.powf(1.0 / 2.4) - 0.055
        };
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a channel within [0, 255] once clamped and scaled"
        )]
        let byte = (c * 255.0).round() as u8;
        byte
    };
    let mut levels = vec![picture];
    while let Some(last) = levels.last()
        && (last.width() > 1 || last.height() > 1)
    {
        let (width, height) = last.dimensions();
        let (half_width, half_height) = ((width / 2).max(1), (height / 2).max(1));
        let next = RgbaImage::from_fn(half_width, half_height, |x, y| {
            let (x0, x1) = (x * width / half_width, (x + 1) * width / half_width);
            let (y0, y1) = (y * height / half_height, (y + 1) * height / half_height);
            let (mut colour, mut alpha, mut count) = ([0.0_f32; 3], 0.0_f32, 0.0_f32);
            for sy in y0..y1 {
                for sx in x0..x1 {
                    let [r, g, b, a] = last.get_pixel(sx, sy).0;
                    let weight = f32::from(a) / 255.0;
                    for (sum, c) in colour.iter_mut().zip([r, g, b]) {
                        *sum += decode[usize::from(c)] * weight;
                    }
                    alpha += weight;
                    count += 1.0;
                }
            }
            let [r, g, b] = colour.map(|sum| if alpha > 0.0 { encode(sum / alpha) } else { 0 });
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a mean opacity within [0, 255]"
            )]
            let a = (alpha / count * 255.0).round() as u8;
            image::Rgba([r, g, b, a])
        });
        levels.push(next);
    }
    levels
}

/// The next level of `picture`, premultiplied: each pixel the mean of the two by two under it (three at an odd
/// side's end).
fn halved(picture: &RgbaImage) -> RgbaImage {
    let (width, height) = picture.dimensions();
    let (half_width, half_height) = ((width / 2).max(1), (height / 2).max(1));
    let row = 4 * width as usize;
    let source = picture.as_raw();
    let mut bytes = Vec::with_capacity(4 * half_width as usize * half_height as usize);
    // The source columns under each column of the level, computed once.
    let columns: Vec<(usize, usize)> = (0..half_width)
        .map(|x| (x * width / half_width, (x + 1) * width / half_width))
        .map(|(x0, x1)| (x0 as usize, x1 as usize))
        .collect();
    for y in 0..half_height {
        let (y0, y1) = (y * height / half_height, (y + 1) * height / half_height);
        let rows = &source[y0 as usize * row..y1 as usize * row];
        for &(x0, x1) in &columns {
            let mut sum = [0_u32; 4];
            for line in rows.chunks_exact(row) {
                for pixel in line[4 * x0..4 * x1].as_chunks::<4>().0 {
                    for (s, &c) in sum.iter_mut().zip(pixel) {
                        *s += u32::from(c);
                    }
                }
            }
            let count = u32::try_from((x1 - x0) * (y1 - y0) as usize).expect("at most nine pixels");
            bytes.extend(sum.map(|s| {
                u8::try_from((s + count / 2) / count).expect("a mean of bytes is a byte")
            }));
        }
    }
    RgbaImage::from_raw(half_width, half_height, bytes).expect("four bytes per pixel of the level")
}

#[cfg(test)]
mod tests {
    use image::{Rgba, RgbaImage};
    use proptest::prelude::*;

    use super::chain;

    #[test]
    fn a_picture_gets_its_whole_mip_chain() {
        let sizes: Vec<_> = chain(RgbaImage::new(13, 6))
            .iter()
            .map(|level| (level.width(), level.height()))
            .collect();
        assert_eq!(sizes, [(13, 6), (6, 3), (3, 1), (1, 1)]);
        assert_eq!(chain(RgbaImage::new(1, 1)).len(), 1);
    }

    proptest! {
        #[test]
        fn every_level_is_sized_as_the_gpu_sizes_it(width in 1_u32..300, height in 1_u32..300) {
            let levels = chain(RgbaImage::new(width, height));
            prop_assert_eq!(levels.len(), width.max(height).ilog2() as usize + 1);
            for (i, level) in levels.iter().enumerate() {
                prop_assert_eq!(level.dimensions(), ((width >> i).max(1), (height >> i).max(1)));
            }
        }
    }

    #[test]
    fn a_level_averages_the_pixels_under_it() {
        // Black and white squares: grey once halved; a black line one pixel wide stays, greyer, rather than going.
        let checker = RgbaImage::from_fn(2, 2, |x, y| {
            if (x + y) % 2 == 0 {
                Rgba([0, 0, 0, 255])
            } else {
                Rgba([255, 255, 255, 255])
            }
        });
        let levels = chain(checker);
        assert_eq!(levels[1].get_pixel(0, 0), &Rgba([128, 128, 128, 255]));
        let line = RgbaImage::from_fn(4, 4, |x, _| {
            if x == 1 {
                Rgba([0, 0, 0, 255])
            } else {
                Rgba([255, 255, 255, 255])
            }
        });
        let levels = chain(line);
        assert_eq!(levels[1].get_pixel(0, 0), &Rgba([128, 128, 128, 255]));
        assert_eq!(levels[1].get_pixel(1, 0), &Rgba([255, 255, 255, 255]));
        // An odd side's end: its last pixel the mean of three.
        let three = RgbaImage::from_fn(3, 1, |x, _| Rgba([[0, 30, 90][x as usize], 0, 0, 255]));
        assert_eq!(chain(three)[1].get_pixel(0, 0), &Rgba([40, 0, 0, 255]));
    }

    #[test]
    fn a_texture_s_levels_average_light() {
        // Black and white: half the light, sRGB-encoded 188, where averaging the encoded values gives 128.
        let checker = RgbaImage::from_fn(2, 2, |x, y| {
            if (x + y) % 2 == 0 {
                Rgba([0, 0, 0, 255])
            } else {
                Rgba([255, 255, 255, 255])
            }
        });
        assert_eq!(
            super::chain_linear(checker)[1].get_pixel(0, 0),
            &Rgba([188, 188, 188, 255])
        );
        // Straight alpha: a clear pixel lends no colour, the opaque one keeps its own.
        let edge = RgbaImage::from_fn(2, 1, |x, _| {
            if x == 0 {
                Rgba([255, 0, 0, 255])
            } else {
                Rgba([0, 0, 255, 0])
            }
        });
        assert_eq!(
            super::chain_linear(edge)[1].get_pixel(0, 0),
            &Rgba([255, 0, 0, 128])
        );
    }

    #[test]
    fn levels_are_premultiplied_as_egui_blends_them() {
        // A clear white pixel is nothing; a half-clear red one, half red.
        let picture = RgbaImage::from_fn(2, 1, |x, _| {
            if x == 0 {
                Rgba([255, 255, 255, 0])
            } else {
                Rgba([255, 0, 0, 128])
            }
        });
        let levels = chain(picture);
        assert_eq!(levels[0].get_pixel(0, 0), &Rgba([0, 0, 0, 0]));
        assert_eq!(levels[0].get_pixel(1, 0), &Rgba([128, 0, 0, 128]));
        // Beside a clear pixel, an opaque one lends the level its colour alone.
        let edge = RgbaImage::from_fn(2, 1, |x, _| {
            if x == 0 {
                Rgba([255, 0, 0, 255])
            } else {
                Rgba([0, 0, 255, 0])
            }
        });
        assert_eq!(chain(edge)[1].get_pixel(0, 0), &Rgba([128, 0, 0, 128]));
    }
}
