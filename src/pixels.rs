//! Preprocessing for decoded RGB8 frames. The PIL and OpenCV paths use
//! different resampling and rounding conventions, even on grayscale inputs.
use crate::Rgb;
use std::{cell::RefCell, rc::Rc};

pub fn hex(bytes: &[u8]) -> String {
    const ALPHABET: &[u8] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        s.push(ALPHABET[(b >> 4) as usize] as char);
        s.push(ALPHABET[(b & 15) as usize] as char);
    }
    s
}

fn pack(bits: impl IntoIterator<Item = bool>, high: bool) -> String {
    let mut bytes = Vec::new();
    for (i, bit) in bits.into_iter().enumerate() {
        let j = i % 8;
        if j == 0 {
            bytes.push(0);
        }
        bytes[i / 8] |= u8::from(bit) << if high { 7 - j } else { j };
    }
    hex(&bytes)
}

pub fn pack_hex(bits: impl IntoIterator<Item = bool>) -> String {
    pack(bits, true)
}
pub fn pack_le(bits: impl IntoIterator<Item = bool>) -> String {
    pack(bits, false)
}

pub fn gray(image: &Rgb<'_>) -> Vec<u8> {
    image
        .pixels
        .chunks_exact(3)
        .map(|p| {
            ((19595 * p[0] as u32 + 38470 * p[1] as u32 + 7471 * p[2] as u32 + 32768) >> 16) as u8
        })
        .collect()
}

#[derive(Clone, Copy)]
enum Filter {
    Lanczos,
    Bicubic,
}

type Weights = Vec<(usize, Vec<i32>)>;

impl Filter {
    fn kernel(self, x: f64) -> f64 {
        let x = x.abs();
        match self {
            Self::Lanczos if x == 0. => 1.,
            Self::Lanczos if x < 3. => {
                let sinc = |x: f64| {
                    let t = x * std::f64::consts::PI;
                    t.sin() / t
                };
                sinc(x) * sinc(x / 3.)
            }
            Self::Bicubic if x < 1. => ((1.5 * x - 2.5) * x) * x + 1.,
            Self::Bicubic if x < 2. => (((x - 5.) * x + 8.) * x - 4.) * -0.5,
            _ => 0.,
        }
    }

    // Reuse the small Lanczos tables across hash variants and video frames.
    // Keep at most four axes per worker and never retain image data.
    fn weights(self, src: usize, dst: usize) -> Rc<Weights> {
        type Table = ((usize, usize), Rc<Weights>);
        thread_local! {
            static TABLES: RefCell<Vec<Table>> = const { RefCell::new(Vec::new()) };
        }
        if !matches!(self, Self::Lanczos) || src > 1024 || dst > 32 {
            return Rc::new(self.compute_weights(src, dst));
        }
        TABLES.with_borrow_mut(|tables| {
            let key = (src, dst);
            if let Some((_, weights)) = tables.iter().find(|(size, _)| *size == key) {
                return Rc::clone(weights);
            }
            let weights = Rc::new(self.compute_weights(src, dst));
            if tables.len() == 4 {
                tables.remove(0);
            }
            tables.push((key, Rc::clone(&weights)));
            weights
        })
    }

    // Pillow normalizes each clipped kernel and rounds each individual
    // weight to 22 fractional bits before applying it to the byte samples.
    fn compute_weights(self, src: usize, dst: usize) -> Weights {
        let scale = src as f64 / dst as f64;
        let spread = scale.max(1.);
        let support = spread
            * match self {
                Self::Lanczos => 3.,
                Self::Bicubic => 2.,
            };
        let mut values = Vec::new();
        (0..dst)
            .map(|i| {
                let center = (i as f64 + 0.5) * scale;
                let start = (center - support + 0.5) as usize;
                let end = ((center + support + 0.5) as usize).min(src);
                values.clear();
                values
                    .extend((start..end).map(|x| self.kernel((x as f64 + 0.5 - center) / spread)));
                let total = values.iter().sum::<f64>();
                (
                    start,
                    values
                        .iter()
                        .map(|&w| (w / total * 4194304.).round() as i32)
                        .collect(),
                )
            })
            .collect()
    }
}

fn rounded(sum: i32) -> u8 {
    (sum >> 22).clamp(0, 255) as u8
}

fn resize<const C: usize>(
    buf: &[u8],
    (sw, sh): (usize, usize),
    (dw, dh): (usize, usize),
    filter: Filter,
) -> Vec<u8> {
    // Pillow 13 reverses the passes if downsampling height saves more work.
    // The intermediate bytes are rounded, so pass order can change a hash.
    if sw != dw && sh > dh && sh - dh > 2 * sw.saturating_sub(dw) {
        let scaled = resize::<C>(buf, (sw, sh), (sw, dh), filter);
        return resize::<C>(&scaled, (sw, dh), (dw, dh), filter);
    }
    let mut tmp = vec![];
    let pitch = dw * C;
    let rows = if sw == dw {
        buf
    } else {
        let weights = filter.weights(sw, dw);
        tmp.reserve(sh * pitch);
        for row in buf.as_chunks::<C>().0.chunks_exact(sw) {
            for (x, kernel) in weights.iter() {
                let mut sums = [1 << 21; C];
                for (p, &weight) in row[*x..].iter().zip(kernel) {
                    for c in 0..C {
                        sums[c] += weight * i32::from(p[c]);
                    }
                }
                tmp.extend_from_slice(&sums.map(rounded));
            }
        }
        &tmp
    };
    if sh == dh {
        return if sw == dw { buf.to_vec() } else { tmp };
    }
    let mut out = Vec::with_capacity(pitch * dh);
    // Accumulate a row at a time so every inner loop reads contiguous bytes.
    let mut sums = vec![0; pitch];
    for (y, kernel) in filter.weights(sh, dh).iter() {
        sums.fill(1 << 21);
        for (row, &weight) in rows[y * pitch..].chunks_exact(pitch).zip(kernel) {
            for (sum, &pixel) in sums.iter_mut().zip(row) {
                *sum += weight * i32::from(pixel);
            }
        }
        out.extend(sums.iter().copied().map(rounded));
    }
    out
}

pub fn gray_lanczos(image: &Rgb<'_>, w: usize, h: usize) -> Vec<u8> {
    let pixels = gray(image);
    if (image.width, image.height) == (w, h) {
        return pixels;
    }
    resize::<1>(
        &pixels,
        (image.width, image.height),
        (w, h),
        Filter::Lanczos,
    )
}
pub fn rgb_lanczos(image: &Rgb<'_>, w: usize, h: usize) -> Vec<u8> {
    resize::<3>(
        image.pixels,
        (image.width, image.height),
        (w, h),
        Filter::Lanczos,
    )
}
pub fn rgb_bicubic(image: &Rgb<'_>, w: usize, h: usize) -> Vec<u8> {
    resize::<3>(
        image.pixels,
        (image.width, image.height),
        (w, h),
        Filter::Bicubic,
    )
}

fn cv_coeffs(src: usize, dst: usize) -> impl Iterator<Item = (usize, usize, u32)> {
    // OpenCV computes the reciprocal from the destination scale. Keep its rounding at exact half-steps.
    let scale = 1.0 / (dst as f64 / src as f64);
    (0..dst).map(move |i| {
        let x = ((i as f64 + 0.5) * scale - 0.5).clamp(0., src as f64 - 1.);
        (
            x as usize,
            (x as usize + 1).min(src - 1),
            (x.fract() * 256.).round_ties_even() as u32,
        )
    })
}

fn cv_luma([r, g, b]: [u8; 3]) -> u8 {
    ((9798 * u32::from(r) + 19235 * u32::from(g) + 3735 * u32::from(b) + 16384) >> 15) as u8
}

pub fn cv_gray(image: &Rgb<'_>, w: usize, h: usize) -> Vec<u8> {
    let (pixels, _) = image.pixels.as_chunks::<3>();
    if (image.width, image.height) == (w, h) {
        return pixels.iter().copied().map(cv_luma).collect();
    }
    let mut out = Vec::with_capacity(w * h);
    // With even integer reduction on both axes, each destination center
    // falls exactly between four pixels. All four weights are 1/4.
    if image.width.is_multiple_of(2 * w) && image.height.is_multiple_of(2 * h) {
        let dx = image.width / w;
        let dy = image.height / h;
        for y in 0..h {
            let start = (y * dy + dy / 2 - 1) * image.width;
            for x in 0..w {
                let i = start + x * dx + dx / 2 - 1;
                let j = i + image.width;
                let rgb = std::array::from_fn(|c| {
                    let sum = u16::from(pixels[i][c])
                        + u16::from(pixels[i + 1][c])
                        + u16::from(pixels[j][c])
                        + u16::from(pixels[j + 1][c]);
                    ((sum + 2) / 4) as u8
                });
                out.push(cv_luma(rgb));
            }
        }
        return out;
    }
    let xs: Vec<_> = cv_coeffs(image.width, w).collect();
    for (y0, y1, fy) in cv_coeffs(image.height, h) {
        let top = &pixels[y0 * image.width..];
        let bottom = &pixels[y1 * image.width..];
        for &(x0, x1, fx) in &xs {
            // OpenCV rounds each interpolated channel before converting to luma.
            let rgb = std::array::from_fn(|c| {
                let a = u32::from(top[x0][c]) * (256 - fx) + u32::from(top[x1][c]) * fx;
                let b = u32::from(bottom[x0][c]) * (256 - fx) + u32::from(bottom[x1][c]) * fx;
                ((a * (256 - fy) + b * fy + 32768) >> 16) as u8
            });
            out.push(cv_luma(rgb));
        }
    }
    out
}

/// Mode 1 uses the same windows with an 8-pixel stride on both axes.
pub fn block_means(image: &crate::Rgb<'_>, overlap: bool) -> String {
    const SIDE: usize = 256;
    const BLOCK: usize = 16;
    const SCALE: u32 = (SIDE * SIDE / (BLOCK * BLOCK)) as u32;

    let gray = cv_gray(image, SIDE, SIDE);
    // A 16×16 window always covers four whole 8×8 tiles. Accumulate
    // each tile once, even when adjacent windows overlap in mode 1.
    let mut tiles = [[0u32; 32]; 32];
    for (y, row) in gray.chunks_exact(SIDE).enumerate() {
        for (sum, tile) in tiles[y / 8].iter_mut().zip(row.chunks_exact(8)) {
            *sum += tile.iter().copied().map(u32::from).sum::<u32>();
        }
    }
    let total: u32 = tiles.iter().flatten().sum();
    let starts = (0..31).step_by(if overlap { 1 } else { 2 });
    pack_le(starts.clone().flat_map(|y| {
        let a = &tiles[y];
        let b = &tiles[y + 1];
        starts.clone().map(move |x| {
            let sum = a[x] + a[x + 1] + b[x] + b[x + 1];
            sum * SCALE >= total
        })
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lanczos_rounds_between_passes_in_both_orientations() {
        let pixels: Vec<_> = (0..19 * 7 * 3)
            .map(|i| ((i * 37) ^ ((i * 73) >> 3)) as u8)
            .collect();
        let wide = Rgb {
            width: 19,
            height: 7,
            pixels: &pixels,
        };
        let tall = Rgb {
            width: 7,
            height: 19,
            ..wide
        };
        assert_eq!(gray_lanczos(&wide, 3, 2), [122, 127, 117, 119, 123, 132]);
        assert_eq!(gray_lanczos(&tall, 3, 2), [123, 119, 122, 132, 121, 123]);
        assert_eq!(
            rgb_lanczos(&tall, 3, 2),
            [
                118, 127, 121, 119, 118, 127, 122, 122, 124, 132, 133, 131, 128, 120, 118, 124,
                124, 120
            ]
        );
        assert_eq!(
            rgb_bicubic(&wide, 3, 2),
            [
                127, 119, 122, 120, 132, 117, 114, 115, 136, 114, 118, 122, 128, 123, 123, 135,
                134, 117
            ]
        );
    }

    #[test]
    fn cv_even_scale_rounds_each_midpoint_before_luma() {
        let pixels = [0, 1, 5, 8, 6, 6, 7, 9, 0, 4, 4, 7, 6, 8, 9, 9].map(|v| [v; 3]);
        let image = Rgb {
            width: 8,
            height: 2,
            pixels: pixels.as_flattened(),
        };
        // The two center windows contain [1, 5, 4, 4] and [6, 7, 8, 9].
        assert_eq!(cv_gray(&image, 2, 1), [4, 8]);
    }

    #[test]
    fn cv_interpolates_channels_before_converting_to_gray() {
        let image = Rgb {
            width: 2,
            height: 1,
            pixels: &[0, 44, 88, 116, 176, 148],
        };
        assert_eq!(cv_gray(&image, 2, 1), [36, 155]);
        assert_eq!(cv_gray(&image, 3, 2), [36, 95, 155, 36, 95, 155]);
    }
}
