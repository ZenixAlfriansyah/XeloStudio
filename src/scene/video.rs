//! Encoder video H.264 (Constrained Baseline) sederhana, tanpa pustaka luar.
//!
//! Makroblok yang tidak berubah dari frame sebelumnya dilewati (P_Skip); sisanya
//! dikodekan intra 16x16 dengan prediksi DC dan CAVLC.

/// Kuantisasi tetap: makin kecil makin tajam dan makin besar berkasnya.
const QP: i32 = 23;
/// Jarak antar frame utuh, supaya video bisa digeser.
const GOP: usize = 48;

const ZIGZAG: [usize; 16] = [0, 1, 4, 8, 5, 2, 3, 6, 9, 12, 13, 10, 7, 11, 14, 15];
const QUANT: [[i32; 3]; 6] = [[13107, 5243, 8066], [11916, 4660, 7490], [10082, 4194, 6554], [9362, 3647, 5825], [8192, 3355, 5243], [7282, 2893, 4559]];
const SCALE: [[i32; 3]; 6] = [[10, 16, 13], [11, 18, 14], [13, 20, 16], [14, 23, 18], [16, 25, 20], [18, 29, 23]];
const CHROMA_QP: [i32; 22] = [29, 30, 31, 32, 32, 33, 34, 34, 35, 35, 36, 36, 37, 37, 37, 38, 38, 38, 39, 39, 39, 39];

// Tabel CAVLC (standar H.264, tabel 9-5 sampai 9-10).
const TOKEN_LEN: [[u8; 68]; 4] = [
    [1,0,0,0, 6,2,0,0, 8,6,3,0, 9,8,7,5, 10,9,8,6, 11,10,9,7, 13,11,10,8, 13,13,11,9, 13,13,13,10, 14,14,13,11, 14,14,14,13, 15,15,14,14, 15,15,15,14, 16,15,15,15, 16,16,16,15, 16,16,16,16, 16,16,16,16],
    [2,0,0,0, 6,2,0,0, 6,5,3,0, 7,6,6,4, 8,6,6,4, 8,7,7,5, 9,8,8,6, 11,9,9,6, 11,11,11,7, 12,11,11,9, 12,12,12,11, 12,12,12,11, 13,13,13,12, 13,13,13,13, 13,14,13,13, 14,14,14,13, 14,14,14,14],
    [4,0,0,0, 6,4,0,0, 6,5,4,0, 6,5,5,4, 7,5,5,4, 7,5,5,4, 7,6,6,4, 7,6,6,4, 8,7,7,5, 8,8,7,6, 9,8,8,7, 9,9,8,8, 9,9,9,8, 10,9,9,9, 10,10,10,10, 10,10,10,10, 10,10,10,10],
    [6,0,0,0, 6,6,0,0, 6,6,6,0, 6,6,6,6, 6,6,6,6, 6,6,6,6, 6,6,6,6, 6,6,6,6, 6,6,6,6, 6,6,6,6, 6,6,6,6, 6,6,6,6, 6,6,6,6, 6,6,6,6, 6,6,6,6, 6,6,6,6, 6,6,6,6],
];
const TOKEN_BITS: [[u8; 68]; 4] = [
    [1,0,0,0, 5,1,0,0, 7,4,1,0, 7,6,5,3, 7,6,5,3, 7,6,5,4, 15,6,5,4, 11,14,5,4, 8,10,13,4, 15,14,9,4, 11,10,13,12, 15,14,9,12, 11,10,13,8, 15,1,9,12, 11,14,13,8, 7,10,9,12, 4,6,5,8],
    [3,0,0,0, 11,2,0,0, 7,7,3,0, 7,10,9,5, 7,6,5,4, 4,6,5,6, 7,6,5,8, 15,6,5,4, 11,14,13,4, 15,10,9,4, 11,14,13,12, 8,10,9,8, 15,14,13,12, 11,10,9,12, 7,11,6,8, 9,8,10,1, 7,6,5,4],
    [15,0,0,0, 15,14,0,0, 11,15,13,0, 8,12,14,12, 15,10,11,11, 11,8,9,10, 9,14,13,9, 8,10,9,8, 15,14,13,13, 11,14,10,12, 15,10,13,12, 11,14,9,12, 8,10,13,8, 13,7,9,12, 9,12,11,10, 5,8,7,6, 1,4,3,2],
    [3,0,0,0, 0,1,0,0, 4,5,6,0, 8,9,10,11, 12,13,14,15, 16,17,18,19, 20,21,22,23, 24,25,26,27, 28,29,30,31, 32,33,34,35, 36,37,38,39, 40,41,42,43, 44,45,46,47, 48,49,50,51, 52,53,54,55, 56,57,58,59, 60,61,62,63],
];
const DC_TOKEN_LEN: [u8; 20] = [2,0,0,0, 6,1,0,0, 6,6,3,0, 6,7,7,6, 6,8,8,7];
const DC_TOKEN_BITS: [u8; 20] = [1,0,0,0, 7,1,0,0, 4,6,1,0, 3,3,2,5, 2,3,2,0];
const ZEROS_LEN: [&[u8]; 15] = [
    &[1,3,3,4,4,5,5,6,6,7,7,8,8,9,9,9], &[3,3,3,3,3,4,4,4,4,5,5,6,6,6,6], &[4,3,3,3,4,4,3,3,4,5,5,6,5,6], &[5,3,4,4,3,3,3,4,3,4,5,5,5],
    &[4,4,4,3,3,3,3,3,4,5,4,5], &[6,5,3,3,3,3,3,3,4,3,6], &[6,5,3,3,3,2,3,4,3,6], &[6,4,5,3,2,2,3,3,6], &[6,6,4,2,2,3,2,5],
    &[5,5,3,2,2,2,4], &[4,4,3,3,1,3], &[4,4,2,1,3], &[3,3,1,2], &[2,2,1], &[1,1],
];
const ZEROS_BITS: [&[u8]; 15] = [
    &[1,3,2,3,2,3,2,3,2,3,2,3,2,3,2,1], &[7,6,5,4,3,5,4,3,2,3,2,3,2,1,0], &[5,7,6,5,4,3,4,3,2,3,2,1,1,0], &[3,7,5,4,6,5,4,3,3,2,2,1,0],
    &[5,4,3,7,6,5,4,3,2,1,1,0], &[1,1,7,6,5,4,3,2,1,1,0], &[1,1,5,4,3,3,2,1,1,0], &[1,1,1,3,3,2,2,1,0], &[1,0,1,3,2,1,1,1],
    &[1,0,1,3,2,1,1], &[0,1,1,2,1,3], &[0,1,1,1,1], &[0,1,1,1], &[0,1,1], &[0,1],
];
const DC_ZEROS_LEN: [&[u8]; 3] = [&[1,2,3,3], &[1,2,2], &[1,1]];
const DC_ZEROS_BITS: [&[u8]; 3] = [&[1,1,1,0], &[1,1,0], &[1,0]];
const RUN_LEN: [&[u8]; 7] = [&[1,1], &[1,2,2], &[2,2,2,2], &[2,2,2,3,3], &[2,2,3,3,3,3], &[2,3,3,3,3,3,3], &[3,3,3,3,3,3,3,4,5,6,7,8,9,10,11]];
const RUN_BITS: [&[u8]; 7] = [&[1,0], &[1,1,0], &[3,2,1,0], &[3,2,1,1,0], &[3,2,3,2,1,0], &[3,0,1,3,2,5,4], &[7,6,5,4,3,2,1,1,1,1,1,1,1,1,1]];

#[derive(Default)]
struct Bits {
    out: Vec<u8>,
    hold: u64,
    count: u32,
}

impl Bits {
    fn put(&mut self, value: u32, length: u32) {
        self.hold = (self.hold << length) | (value as u64 & ((1u64 << length) - 1));
        self.count += length;
        while self.count >= 8 {
            self.out.push((self.hold >> (self.count - 8)) as u8);
            self.count -= 8;
        }
    }

    /// Exp-Golomb tak bertanda.
    fn ue(&mut self, v: u32) {
        let size = 32 - (v + 1).leading_zeros();
        self.put(0, size - 1);
        self.put(v + 1, size);
    }

    fn se(&mut self, v: i32) {
        self.ue(if v > 0 { 2 * v as u32 - 1 } else { (-2 * v) as u32 });
    }

    /// Menutup RBSP lalu membungkusnya menjadi NAL (dengan byte pencegah start code).
    fn nal(mut self, header: u8) -> Vec<u8> {
        self.put(1, 1);
        self.put(0, (8 - self.count % 8) % 8);
        let mut out = vec![header];
        let mut zeros = 0;
        for byte in self.out {
            if zeros >= 2 && byte <= 3 {
                out.push(3);
                zeros = 0;
            }
            zeros = if byte == 0 { zeros + 1 } else { 0 };
            out.push(byte);
        }
        out
    }
}

/// Menulis satu blok residu (urutan zigzag). `nc` < 0 untuk DC chroma.
/// Mengembalikan jumlah koefisien bukan nol.
fn cavlc(bits: &mut Bits, c: &[i32], nc: i32) -> u8 {
    let found: Vec<(usize, i32)> = c.iter().enumerate().rev().filter(|x| *x.1 != 0).map(|(i, &v)| (i, v)).collect();
    let total = found.len();
    let ones = found.iter().take(3).take_while(|x| x.1.abs() == 1).count();
    let index = total * 4 + ones;
    if nc < 0 {
        bits.put(DC_TOKEN_BITS[index] as u32, DC_TOKEN_LEN[index] as u32);
    } else {
        let t = match nc {
            0..=1 => 0,
            2..=3 => 1,
            4..=7 => 2,
            _ => 3,
        };
        bits.put(TOKEN_BITS[t][index] as u32, TOKEN_LEN[t][index] as u32);
    }
    if total == 0 {
        return 0;
    }
    for x in found.iter().take(ones) {
        bits.put((x.1 < 0) as u32, 1);
    }
    let mut suffix = (total > 10 && ones < 3) as u32;
    for (k, &(_, level)) in found.iter().enumerate().skip(ones) {
        let mut code = if level > 0 { 2 * level - 2 } else { -2 * level - 1 } as u32;
        if k == ones && ones < 3 {
            code -= 2;
        }
        let (prefix, value, size) = if suffix == 0 {
            match code {
                0..=13 => (code, 0, 0),
                14..=29 => (14, code - 14, 4),
                _ => (15, code - 30, 12),
            }
        } else if code < 15 << suffix {
            (code >> suffix, code & ((1 << suffix) - 1), suffix)
        } else {
            (15, code - (15 << suffix), 12)
        };
        bits.put(1, prefix + 1);
        bits.put(value, size);
        suffix = suffix.max(1);
        if level.unsigned_abs() > 3 << (suffix - 1) && suffix < 6 {
            suffix += 1;
        }
    }
    let mut left = found[0].0 + 1 - total;
    if total < c.len() {
        let (len, code) = if nc < 0 { (DC_ZEROS_LEN[total - 1], DC_ZEROS_BITS[total - 1]) } else { (ZEROS_LEN[total - 1], ZEROS_BITS[total - 1]) };
        bits.put(code[left] as u32, len[left] as u32);
    }
    for pair in found.windows(2) {
        if left == 0 {
            break;
        }
        let run = pair[0].0 - pair[1].0 - 1;
        let t = left.min(7) - 1;
        bits.put(RUN_BITS[t][run] as u32, RUN_LEN[t][run] as u32);
        left -= run;
    }
    total as u8
}

/// Kelas posisi koefisien untuk tabel kuantisasi.
fn class(i: usize) -> usize {
    match (i % 4 % 2, i / 4 % 2) {
        (0, 0) => 0,
        (1, 1) => 1,
        _ => 2,
    }
}

/// Transformasi inti maju 4x4.
fn dct(b: &mut [i32; 16]) {
    for (step, stride) in [(1, 4), (4, 1)] {
        for line in 0..4 {
            let at = |k: usize| line * stride + k * step;
            let [a, b1, c, d] = [b[at(0)], b[at(1)], b[at(2)], b[at(3)]];
            let (s0, s1, d0, d1) = (a + d, b1 + c, a - d, b1 - c);
            (b[at(0)], b[at(1)], b[at(2)], b[at(3)]) = (s0 + s1, 2 * d0 + d1, s0 - s1, d0 - 2 * d1);
        }
    }
}

/// Kebalikan persis seperti di decoder: baris dulu, lalu kolom.
fn idct(b: &mut [i32; 16]) {
    for (step, stride) in [(1, 4), (4, 1)] {
        for line in 0..4 {
            let at = |k: usize| line * stride + k * step;
            let [a, b1, c, d] = [b[at(0)], b[at(1)], b[at(2)], b[at(3)]];
            let (e0, e1, e2, e3) = (a + c, a - c, (b1 >> 1) - d, b1 + (d >> 1));
            (b[at(0)], b[at(1)], b[at(2)], b[at(3)]) = (e0 + e3, e1 + e2, e1 - e2, e0 - e3);
        }
    }
    b.iter_mut().for_each(|v| *v = (*v + 32) >> 6);
}

fn hadamard4(b: &mut [i32; 16]) {
    for (step, stride) in [(1, 4), (4, 1)] {
        for line in 0..4 {
            let at = |k: usize| line * stride + k * step;
            let [a, b1, c, d] = [b[at(0)], b[at(1)], b[at(2)], b[at(3)]];
            let (s0, s1, d0, d1) = (a + d, b1 + c, a - d, b1 - c);
            (b[at(0)], b[at(1)], b[at(2)], b[at(3)]) = (s0 + s1, d0 + d1, s0 - s1, d0 - d1);
        }
    }
}

fn hadamard2([a, b, c, d]: [i32; 4]) -> [i32; 4] {
    [a + b + c + d, a - b + c - d, a + b - c - d, a - b - c + d]
}

fn quantize(value: i32, scale: i32, shift: i32) -> i32 {
    let level = ((value.unsigned_abs() as i64 * scale as i64 + (1i64 << shift) / 3) >> shift).min(2000) as i32;
    level * value.signum()
}

/// Satu bidang warna: sumber, hasil dekode, dan jumlah koefisien tiap blok 4x4.
struct Plane {
    w: usize,
    source: Vec<u8>,
    decoded: Vec<u8>,
    counts: Vec<u8>,
}

impl Plane {
    fn new(w: usize, h: usize) -> Plane {
        Plane { w, source: vec![0; w * h], decoded: vec![0; w * h], counts: vec![0; w / 4 * (h / 4)] }
    }

    /// Perkiraan jumlah koefisien dari blok kiri dan atas.
    fn nc(&self, bx: usize, by: usize) -> i32 {
        let row = self.w / 4;
        let left = (bx > 0).then(|| self.counts[by * row + bx - 1] as i32);
        let top = (by > 0).then(|| self.counts[(by - 1) * row + bx] as i32);
        match (left, top) {
            (Some(a), Some(b)) => (a + b + 1) >> 1,
            (Some(a), None) => a,
            (None, Some(b)) => b,
            _ => 0,
        }
    }

    fn top(&self, x: usize, y: usize, n: usize) -> Option<i32> {
        (y > 0).then(|| (0..n).map(|i| self.decoded[(y - 1) * self.w + x + i] as i32).sum())
    }

    fn left(&self, x: usize, y: usize, n: usize) -> Option<i32> {
        (x > 0).then(|| (0..n).map(|i| self.decoded[(y + i) * self.w + x - 1] as i32).sum())
    }

    /// Koefisien selisih terhadap prediksi untuk blok 4x4 di (x, y).
    fn transform(&self, x: usize, y: usize, predicted: i32) -> [i32; 16] {
        let mut b = std::array::from_fn(|i| self.source[(y + i / 4) * self.w + x + i % 4] as i32 - predicted);
        dct(&mut b);
        b
    }

    fn rebuild(&mut self, x: usize, y: usize, predicted: i32, mut b: [i32; 16]) {
        idct(&mut b);
        for i in 0..16 {
            self.decoded[(y + i / 4) * self.w + x + i % 4] = (predicted + b[i]).clamp(0, 255) as u8;
        }
    }
}

/// Encoder H.264: beri gambar RGBA satu per satu, dapatkan data tiap frame.
pub struct Encoder {
    pub width: usize,
    pub height: usize,
    mbs: (usize, usize),
    planes: [Plane; 3],
    count: usize,
}

impl Encoder {
    /// Lebar dan tinggi dibulatkan ke angka genap.
    pub fn new(width: usize, height: usize) -> Encoder {
        let (width, height) = (width & !1, height & !1);
        let mbs = (width.div_ceil(16), height.div_ceil(16));
        let (w, h) = (mbs.0 * 16, mbs.1 * 16);
        Encoder { width, height, mbs, planes: [Plane::new(w, h), Plane::new(w / 2, h / 2), Plane::new(w / 2, h / 2)], count: 0 }
    }

    /// Sequence parameter set.
    pub fn sps(&self) -> Vec<u8> {
        let mut b = Bits::default();
        b.put(66, 8);
        b.put(0xC0, 8);
        // Level 4.0 cukup sampai 1080p.
        b.put(40, 8);
        b.ue(0);
        b.ue(4); // log2_max_frame_num = 8
        b.ue(2); // urutan tampil = urutan kode
        b.ue(1);
        b.put(0, 1);
        b.ue(self.mbs.0 as u32 - 1);
        b.ue(self.mbs.1 as u32 - 1);
        b.put(1, 1);
        b.put(1, 1);
        let crop = (self.mbs.0 * 16 - self.width, self.mbs.1 * 16 - self.height);
        b.put((crop != (0, 0)) as u32, 1);
        if crop != (0, 0) {
            b.ue(0);
            b.ue(crop.0 as u32 / 2);
            b.ue(0);
            b.ue(crop.1 as u32 / 2);
        }
        b.put(0, 1);
        b.nal(0x67)
    }

    /// Picture parameter set.
    pub fn pps(&self) -> Vec<u8> {
        let mut b = Bits::default();
        b.ue(0);
        b.ue(0);
        b.put(0, 2);
        b.ue(0);
        b.ue(0);
        b.ue(0);
        b.put(0, 3);
        b.se(QP - 26);
        b.se(0);
        b.se(0);
        b.put(0b100, 3);
        b.nal(0x68)
    }

    /// RGBA ke YUV 4:2:0 (BT.601, rentang terbatas); tepi diulang sampai kelipatan 16.
    fn load(&mut self, rgba: &[u8], stride: usize) {
        let (width, height) = (self.width, self.height);
        let pixel = |x: usize, y: usize| {
            let i = (y.min(height - 1) * stride + x.min(width - 1)) * 4;
            [rgba[i] as i32, rgba[i + 1] as i32, rgba[i + 2] as i32]
        };
        let [luma, u, v] = &mut self.planes;
        for y in 0..luma.source.len() / luma.w {
            for x in 0..luma.w {
                let [r, g, b] = pixel(x, y);
                luma.source[y * luma.w + x] = (((66 * r + 129 * g + 25 * b + 128) >> 8) + 16) as u8;
            }
        }
        for y in 0..u.source.len() / u.w {
            for x in 0..u.w {
                let mut sum = [0; 3];
                for k in 0..4 {
                    let p = pixel(x * 2 + k % 2, y * 2 + k / 2);
                    (0..3).for_each(|c| sum[c] += p[c]);
                }
                let [r, g, b] = sum.map(|s| (s + 2) / 4);
                u.source[y * u.w + x] = (((-38 * r - 74 * g + 112 * b + 128) >> 8) + 128) as u8;
                v.source[y * v.w + x] = (((112 * r - 94 * g - 18 * b + 128) >> 8) + 128) as u8;
            }
        }
    }

    /// Apakah makroblok masih sama dengan hasil dekode frame sebelumnya.
    fn unchanged(&self, mx: usize, my: usize) -> bool {
        self.planes.iter().enumerate().all(|(p, plane)| {
            let n = if p == 0 { 16 } else { 8 };
            let (mut sum, mut worst) = (0, 0);
            for y in my * n..(my + 1) * n {
                for x in mx * n..(mx + 1) * n {
                    let d = plane.source[y * plane.w + x].abs_diff(plane.decoded[y * plane.w + x]) as u32;
                    sum += d;
                    worst = worst.max(d);
                }
            }
            sum <= (n * n) as u32 * 2 && worst <= 14
        })
    }

    /// Mengembalikan NAL frame ini dan apakah ia frame utuh.
    pub fn frame(&mut self, rgba: &[u8], stride: usize) -> (Vec<u8>, bool) {
        self.load(rgba, stride);
        let key = self.count % GOP == 0;
        let mut b = Bits::default();
        b.ue(0);
        b.ue(if key { 7 } else { 5 });
        b.ue(0);
        b.put((self.count % GOP) as u32, 8);
        if key {
            b.ue((self.count / GOP % 2) as u32);
            b.put(0, 2);
        } else {
            b.put(0, 3);
        }
        b.se(0);
        b.ue(1); // tanpa deblocking
        let mut skipped = 0;
        for my in 0..self.mbs.1 {
            for mx in 0..self.mbs.0 {
                if !key && self.unchanged(mx, my) {
                    skipped += 1;
                    self.clear_counts(mx, my);
                    continue;
                }
                if !key {
                    b.ue(skipped);
                    skipped = 0;
                }
                self.macroblock(&mut b, mx, my, if key { 0 } else { 5 });
            }
        }
        if skipped > 0 {
            b.ue(skipped);
        }
        self.count += 1;
        (b.nal(if key { 0x65 } else { 0x41 }), key)
    }

    fn clear_counts(&mut self, mx: usize, my: usize) {
        for (p, plane) in self.planes.iter_mut().enumerate() {
            let n = if p == 0 { 4 } else { 2 };
            for by in my * n..(my + 1) * n {
                for bx in mx * n..(mx + 1) * n {
                    plane.counts[by * (plane.w / 4) + bx] = 0;
                }
            }
        }
    }

    /// Satu makroblok intra 16x16 dengan prediksi DC.
    fn macroblock(&mut self, b: &mut Bits, mx: usize, my: usize, type_offset: u32) {
        self.clear_counts(mx, my);
        let (qp_div, qp_mod) = ((QP / 6), (QP % 6) as usize);
        let qpc = if QP < 30 { QP } else { CHROMA_QP[(QP - 30) as usize] };

        // ----- Luma -----
        let (x0, y0) = (mx * 16, my * 16);
        let predicted = match (self.planes[0].left(x0, y0, 16), self.planes[0].top(x0, y0, 16)) {
            (Some(a), Some(c)) => (a + c + 16) >> 5,
            (Some(a), None) | (None, Some(a)) => (a + 8) >> 4,
            _ => 128,
        };
        // Blok 4x4 ke-i (urutan z) berada di kolom/baris ini.
        let place = |i: usize| ((i >> 2 & 1) * 2 + (i & 1), (i >> 3) * 2 + (i >> 1 & 1));
        let mut blocks = [[0i32; 16]; 16];
        let mut dc = [0i32; 16];
        for i in 0..16 {
            let (bx, by) = place(i);
            blocks[i] = self.planes[0].transform(x0 + bx * 4, y0 + by * 4, predicted);
            dc[by * 4 + bx] = blocks[i][0];
        }
        hadamard4(&mut dc);
        let dc_levels = dc.map(|v| quantize(v / 2, QUANT[qp_mod][0], 16 + qp_div));
        let levels: [[i32; 16]; 16] = std::array::from_fn(|i| std::array::from_fn(|k| if k == 0 { 0 } else { quantize(blocks[i][k], QUANT[qp_mod][class(k)], 15 + qp_div) }));
        let luma_ac = levels.iter().flatten().any(|&v| v != 0);

        // ----- Chroma -----
        let (cx, cy) = (mx * 8, my * 8);
        let (c_div, c_mod) = (qpc / 6, (qpc % 6) as usize);
        let mut chroma = [([0i32; 4], [[0i32; 16]; 4], [0i32; 4]); 2];
        for (p, (dc_c, ac_c, pred)) in chroma.iter_mut().enumerate() {
            let plane = &self.planes[p + 1];
            let mut raw = [0i32; 4];
            for i in 0..4 {
                let (x, y) = (cx + i % 2 * 4, cy + i / 2 * 4);
                // Sisi tepi makroblok yang dipakai blok ini.
                let top = plane.top(x, cy, 4);
                let left = plane.left(cx, y, 4);
                pred[i] = match (i, left, top) {
                    (0 | 3, Some(a), Some(c)) => (a + c + 4) >> 3,
                    (1, _, Some(a)) | (2, Some(a), _) => (a + 2) >> 2,
                    (_, Some(a), _) | (_, _, Some(a)) => (a + 2) >> 2,
                    _ => 128,
                };
                let block = plane.transform(x, y, pred[i]);
                raw[i] = block[0];
                ac_c[i] = std::array::from_fn(|k| if k == 0 { 0 } else { quantize(block[k], QUANT[c_mod][class(k)], 15 + c_div) });
            }
            *dc_c = hadamard2(raw).map(|v| quantize(v, QUANT[c_mod][0], 16 + c_div));
        }
        let cbp_chroma = if chroma.iter().any(|c| c.1.iter().flatten().any(|&v| v != 0)) { 2 } else { chroma.iter().any(|c| c.0 != [0; 4]) as u32 };

        // ----- Tulis -----
        b.ue(type_offset + 1 + 2 + 4 * cbp_chroma + if luma_ac { 12 } else { 0 });
        b.ue(0); // chroma: DC
        b.se(0); // qp tetap
        let row = self.planes[0].w / 4;
        let (gx, gy) = (mx * 4, my * 4);
        let scan: [i32; 16] = std::array::from_fn(|k| dc_levels[ZIGZAG[k]]);
        cavlc(b, &scan, self.planes[0].nc(gx, gy));
        if luma_ac {
            for i in 0..16 {
                let (bx, by) = place(i);
                let scan: [i32; 15] = std::array::from_fn(|k| levels[i][ZIGZAG[k + 1]]);
                let n = cavlc(b, &scan, self.planes[0].nc(gx + bx, gy + by));
                self.planes[0].counts[(gy + by) * row + gx + bx] = n;
            }
        }
        if cbp_chroma > 0 {
            for c in &chroma {
                cavlc(b, &c.0, -1);
            }
        }
        if cbp_chroma == 2 {
            for (p, c) in chroma.iter().enumerate() {
                for i in 0..4 {
                    let (bx, by) = (mx * 2 + i % 2, my * 2 + i / 2);
                    let scan: [i32; 15] = std::array::from_fn(|k| c.1[i][ZIGZAG[k + 1]]);
                    let n = cavlc(b, &scan, self.planes[p + 1].nc(bx, by));
                    let row = self.planes[p + 1].w / 4;
                    self.planes[p + 1].counts[by * row + bx] = n;
                }
            }
        }

        // ----- Rekonstruksi, sama seperti decoder -----
        let mut back = dc_levels;
        hadamard4(&mut back);
        for i in 0..16 {
            let (bx, by) = place(i);
            let v = back[by * 4 + bx] * SCALE[qp_mod][0] * 16;
            let mut block: [i32; 16] = std::array::from_fn(|k| levels[i][k] * SCALE[qp_mod][class(k)] * (1 << qp_div));
            block[0] = if QP >= 36 { v << (qp_div - 6) } else { (v + (1 << (5 - qp_div))) >> (6 - qp_div) };
            self.planes[0].rebuild(x0 + bx * 4, y0 + by * 4, predicted, block);
        }
        for (p, (dc_c, ac_c, pred)) in chroma.iter().enumerate() {
            let back = hadamard2(*dc_c);
            for i in 0..4 {
                let mut block: [i32; 16] = std::array::from_fn(|k| ac_c[i][k] * SCALE[c_mod][class(k)] * (1 << c_div));
                block[0] = ((back[i] * SCALE[c_mod][0] * 16) << c_div) >> 5;
                self.planes[p + 1].rebuild(cx + i % 2 * 4, cy + i / 2 * 4, pred[i], block);
            }
        }
    }

    /// Hasil dekode (YUV), untuk dicocokkan dengan decoder lain saat pengembangan.
    #[allow(dead_code)]
    pub fn decoded(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for (p, plane) in self.planes.iter().enumerate() {
            let (w, h) = if p == 0 { (self.width, self.height) } else { (self.width / 2, self.height / 2) };
            for y in 0..h {
                out.extend_from_slice(&plane.decoded[y * plane.w..y * plane.w + w]);
            }
        }
        out
    }
}
