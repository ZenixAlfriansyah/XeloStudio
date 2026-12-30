//! Compositing: efek berurutan pada gambar hasil render (RGBA).

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum FxKind {
    Exposure,
    Contrast,
    Saturation,
    Warmth,
    Blur,
    Glow,
    Vignette,
    Sharpen,
    Invert,
    Pixelate,
}

/// (nama, jenis, bawaan, minimum, maksimum, langkah)
pub const EFFECTS: [(&str, FxKind, f32, f32, f32, f32); 10] = [
    ("Exposure", FxKind::Exposure, 0.3, -3.0, 3.0, 0.1),
    ("Contrast", FxKind::Contrast, 1.2, 0.0, 3.0, 0.1),
    ("Saturasi", FxKind::Saturation, 1.3, 0.0, 3.0, 0.1),
    ("Hangat", FxKind::Warmth, 0.3, -1.0, 1.0, 0.1),
    ("Blur", FxKind::Blur, 2.0, 1.0, 20.0, 1.0),
    ("Glow", FxKind::Glow, 0.6, 0.0, 2.0, 0.1),
    ("Vignette", FxKind::Vignette, 0.5, 0.0, 1.0, 0.1),
    ("Tajamkan", FxKind::Sharpen, 0.8, 0.0, 3.0, 0.2),
    ("Negatif", FxKind::Invert, 1.0, 0.0, 1.0, 0.1),
    ("Piksel", FxKind::Pixelate, 4.0, 2.0, 32.0, 1.0),
];

#[derive(Clone, Copy, PartialEq)]
pub struct Effect {
    pub kind: usize,
    pub amount: f32,
}

impl Effect {
    pub fn new(kind: usize) -> Effect {
        Effect { kind, amount: EFFECTS[kind].2 }
    }

    pub fn set(&mut self, value: f32) {
        let e = EFFECTS[self.kind];
        self.amount = value.clamp(e.3, e.4);
    }
}

/// Rata-rata kotak, dua arah.
fn blur(image: &[[f32; 3]], w: usize, h: usize, radius: usize) -> Vec<[f32; 3]> {
    let pass = |src: &[[f32; 3]], step: usize, len: usize, lines: usize, line_step: usize| {
        let mut out = src.to_vec();
        for line in 0..lines {
            let at = |i: isize| src[line * line_step + i.clamp(0, len as isize - 1) as usize * step];
            let r = radius as isize;
            let mut sum = [0.0f32; 3];
            for i in -r..=r {
                (0..3).for_each(|c| sum[c] += at(i)[c]);
            }
            for i in 0..len {
                out[line * line_step + i * step] = sum.map(|s| s / (2 * r + 1) as f32);
                let (add, remove) = (at(i as isize + r + 1), at(i as isize - r));
                (0..3).for_each(|c| sum[c] += add[c] - remove[c]);
            }
        }
        out
    };
    let across = pass(image, 1, w, h, w);
    pass(&across, w, h, w, 1)
}

pub fn composite(pixels: &mut [u8], w: usize, h: usize, effects: &[Effect]) {
    if effects.is_empty() || w == 0 || pixels.len() < w * h * 4 {
        return;
    }
    let mut img: Vec<[f32; 3]> = pixels.chunks_exact(4).take(w * h).map(|p| [p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0]).collect();
    // Ukuran efek mengikuti resolusi (acuan lebar 480).
    let scale = w as f32 / 480.0;
    let size = |v: f32| (v * scale).round().max(1.0) as usize;
    let luma = |p: [f32; 3]| 0.299 * p[0] + 0.587 * p[1] + 0.114 * p[2];
    for e in effects {
        let a = e.amount;
        match EFFECTS[e.kind].1 {
            FxKind::Exposure => img.iter_mut().for_each(|p| *p = p.map(|c| c * 2f32.powf(a))),
            FxKind::Contrast => img.iter_mut().for_each(|p| *p = p.map(|c| (c - 0.5) * a + 0.5)),
            FxKind::Saturation => img.iter_mut().for_each(|p| {
                let g = luma(*p);
                *p = p.map(|c| g + (c - g) * a);
            }),
            FxKind::Warmth => img.iter_mut().for_each(|p| {
                p[0] *= 1.0 + a * 0.2;
                p[2] *= 1.0 - a * 0.2;
            }),
            FxKind::Blur => img = blur(&img, w, h, size(a)),
            FxKind::Glow => {
                let bright: Vec<[f32; 3]> = img.iter().map(|&p| if luma(p) > 0.6 { p } else { [0.0; 3] }).collect();
                let soft = blur(&blur(&bright, w, h, size(6.0)), w, h, size(6.0));
                img.iter_mut().zip(soft).for_each(|(p, s)| (0..3).for_each(|c| p[c] += s[c] * a));
            }
            FxKind::Vignette => img.iter_mut().enumerate().for_each(|(i, p)| {
                let x = (i % w) as f32 / w as f32 * 2.0 - 1.0;
                let y = (i / w) as f32 / h as f32 * 2.0 - 1.0;
                let k = 1.0 - a * ((x * x + y * y) * 0.5);
                *p = p.map(|c| c * k);
            }),
            FxKind::Sharpen => {
                let soft = blur(&img, w, h, 1);
                img.iter_mut().zip(soft).for_each(|(p, s)| (0..3).for_each(|c| p[c] += (p[c] - s[c]) * a));
            }
            FxKind::Invert => img.iter_mut().for_each(|p| *p = p.map(|c| c + (1.0 - 2.0 * c) * a)),
            FxKind::Pixelate => {
                let k = size(a);
                let source = img.clone();
                img.iter_mut().enumerate().for_each(|(i, p)| {
                    let (x, y) = ((i % w) / k * k + k / 2, (i / w) / k * k + k / 2);
                    *p = source[y.min(h - 1) * w + x.min(w - 1)];
                });
            }
        }
        img.iter_mut().for_each(|p| *p = p.map(|c| c.clamp(0.0, 1.0)));
    }
    for (out, p) in pixels.chunks_exact_mut(4).zip(img) {
        for c in 0..3 {
            out[c] = (p[c] * 255.0).round() as u8;
        }
    }
}

/// Pendar: cahaya berlebih disebar (dua lebar) lalu ditambahkan ke gambar.
pub fn bloom(pixels: &mut [u8], excess: &[f32], w: usize, h: usize, strength: f32) {
    if strength <= 0.0 || w < 4 || h < 4 || pixels.len() < w * h * 4 || excess.len() < w * h * 3 || excess.iter().all(|&v| v <= 0.0) {
        return;
    }
    // Dihitung pada seperempat ukuran supaya ringan di HP.
    let (sw, sh) = (w / 4, h / 4);
    let mut small = vec![[0.0f32; 3]; sw * sh];
    for y in 0..sh * 4 {
        for x in 0..sw * 4 {
            for k in 0..3 {
                small[(y / 4) * sw + x / 4][k] += excess[(y * w + x) * 3 + k] / 16.0;
            }
        }
    }
    let spread = |radius: usize| {
        let r = radius.max(1);
        blur(&blur(&blur(&small, sw, sh, r), sw, sh, r), sw, sh, r)
    };
    let (near, far) = (spread(sw / 80), spread(sw / 20));
    let glow = |x: usize, y: usize, k: usize| near[y * sw + x][k] * 0.6 + far[y * sw + x][k] * 0.9;
    for y in 0..h {
        let fy = ((y as f32 + 0.5) / 4.0 - 0.5).clamp(0.0, (sh - 1) as f32);
        let (y0, ty) = (fy as usize, fy.fract());
        let y1 = (y0 + 1).min(sh - 1);
        for x in 0..w {
            let fx = ((x as f32 + 0.5) / 4.0 - 0.5).clamp(0.0, (sw - 1) as f32);
            let (x0, tx) = (fx as usize, fx.fract());
            let x1 = (x0 + 1).min(sw - 1);
            for k in 0..3 {
                let top = glow(x0, y0, k) * (1.0 - tx) + glow(x1, y0, k) * tx;
                let bottom = glow(x0, y1, k) * (1.0 - tx) + glow(x1, y1, k) * tx;
                let add = (top * (1.0 - ty) + bottom * ty) * strength;
                let p = &mut pixels[(y * w + x) * 4 + k];
                *p = (*p as f32 + add * 255.0).min(255.0) as u8;
            }
        }
    }
}
