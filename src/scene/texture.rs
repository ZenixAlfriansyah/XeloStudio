//! Gambar tekstur, peta texel untuk mengecat, dan penulis PNG.

use super::*;
use std::sync::atomic::{AtomicU64, Ordering};

static REVISION: AtomicU64 = AtomicU64::new(1);

fn revision() -> u64 {
    REVISION.fetch_add(1, Ordering::Relaxed)
}

pub const TEXTURE_SIZE: usize = 512;

#[derive(Clone)]
pub struct Texture {
    pub size: usize,
    /// RGBA
    pub pixels: Vec<u8>,
    /// Berubah setiap kali isi berubah.
    pub rev: u64,
}

fn byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

impl Texture {
    pub fn new(size: usize, color: V3) -> Texture {
        let pixel = [byte(color.x), byte(color.y), byte(color.z), 255];
        Texture { size, pixels: pixel.repeat(size * size), rev: revision() }
    }

    /// Kotak-kotak berwarna untuk memeriksa UV.
    pub fn grid(size: usize) -> Texture {
        let mut t = Texture::new(size, V3::ZERO);
        for y in 0..size {
            for x in 0..size {
                let (cx, cy) = (x * 8 / size, y * 8 / size);
                let tint = [(cx * 32) as u8, (cy * 32) as u8, 180];
                let color = if (cx + cy) % 2 == 0 { [225, 225, 225] } else { [60 + tint[0] / 2, 60 + tint[1] / 2, tint[2]] };
                t.pixels[(y * size + x) * 4..][..3].copy_from_slice(&color);
            }
        }
        t
    }

    /// Gambar ukuran bebas diubah ke ukuran tekstur.
    pub fn from_rgba(width: usize, height: usize, rgba: &[u8]) -> Option<Texture> {
        if width == 0 || height == 0 || rgba.len() < width * height * 4 {
            return None;
        }
        let mut t = Texture::new(TEXTURE_SIZE, V3::ZERO);
        for y in 0..TEXTURE_SIZE {
            for x in 0..TEXTURE_SIZE {
                let from = (y * height / TEXTURE_SIZE * width + x * width / TEXTURE_SIZE) * 4;
                t.pixels[(y * TEXTURE_SIZE + x) * 4..][..4].copy_from_slice(&rgba[from..from + 4]);
            }
        }
        Some(t)
    }

    pub fn texel(&self, index: usize) -> V3 {
        let p = &self.pixels[index * 4..];
        v3(p[0] as f32, p[1] as f32, p[2] as f32).mul(1.0 / 255.0)
    }

    pub fn fill(&mut self, color: V3) {
        for p in self.pixels.chunks_exact_mut(4) {
            p.copy_from_slice(&[byte(color.x), byte(color.y), byte(color.z), 255]);
        }
        self.rev = revision();
    }

    pub fn sample(&self, uv: Uv) -> V3 {
        let wrap = |v: f32| (((v - v.floor()) * self.size as f32) as usize).min(self.size - 1);
        self.texel(wrap(uv[1]) * self.size + wrap(uv[0]))
    }

    pub fn set(&mut self, index: usize, color: V3, amount: f32) {
        let old = self.texel(index);
        let new = old.add(color.sub(old).mul(amount.clamp(0.0, 1.0)));
        self.pixels[index * 4..][..3].copy_from_slice(&[byte(new.x), byte(new.y), byte(new.z)]);
    }

    pub fn touch(&mut self) {
        self.rev = revision();
    }

    /// Disimpan sebagai deretan (jumlah, RGBA) dalam base64.
    pub fn encode(&self) -> String {
        let mut runs = Vec::new();
        let mut i = 0;
        while i < self.size * self.size {
            let pixel = &self.pixels[i * 4..i * 4 + 4];
            let mut n = 1;
            while n < 255 && i + n < self.size * self.size && &self.pixels[(i + n) * 4..(i + n) * 4 + 4] == pixel {
                n += 1;
            }
            runs.push(n as u8);
            runs.extend_from_slice(pixel);
            i += n;
        }
        base64(&runs)
    }

    pub fn decode(size: usize, text: &str) -> Option<Texture> {
        if size == 0 || size > 2048 {
            return None;
        }
        let runs = unbase64(text)?;
        let mut pixels = Vec::with_capacity(size * size * 4);
        for run in runs.chunks_exact(5) {
            for _ in 0..run[0] {
                pixels.extend_from_slice(&run[1..]);
            }
            if pixels.len() > size * size * 4 {
                return None;
            }
        }
        (pixels.len() == size * size * 4).then(|| Texture { size, pixels, rev: revision() })
    }
}

const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn base64(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len() * 4 / 3 + 4);
    for chunk in data.chunks(3) {
        let n = (0..3).fold(0u32, |a, k| a << 8 | *chunk.get(k).unwrap_or(&0) as u32);
        for k in 0..4 {
            out.push(if k <= chunk.len() { ALPHABET[(n >> (18 - 6 * k) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

fn unbase64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let (mut bits, mut n) = (0u32, 0);
    for c in text.bytes().take_while(|&c| c != b'=') {
        bits = bits << 6 | ALPHABET.iter().position(|&a| a == c)? as u32;
        n += 6;
        if n >= 8 {
            n -= 8;
            out.push((bits >> n) as u8);
        }
    }
    Some(out)
}

/// Titik permukaan yang diwakili satu texel (koordinat lokal objek).
#[derive(Clone, Copy)]
pub struct Texel {
    pub index: usize,
    pub pos: V3,
    pub normal: V3,
}

/// Memetakan setiap texel yang dipakai UV ke titik di permukaan.
pub fn texel_map(o: &Object, size: usize) -> Vec<Texel> {
    if !o.has_uv() {
        return Vec::new();
    }
    let mut map: Vec<Option<(V3, V3)>> = vec![None; size * size];
    for (f, uv) in o.faces.iter().zip(&o.uv) {
        let pts: Vec<V3> = f.iter().map(|&k| o.verts[k]).collect();
        let normal = newell(&pts);
        for t in triangulate(&pts) {
            let [a, b, c] = t.map(|k| [uv[k][0] * size as f32, uv[k][1] * size as f32]);
            let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
            if area.abs() < 1e-9 {
                continue;
            }
            let range = |k: usize| (a[k].min(b[k]).min(c[k]).floor() as i64)..=(a[k].max(b[k]).max(c[k]).ceil() as i64);
            for y in range(1) {
                for x in range(0) {
                    let p = [x as f32 + 0.5, y as f32 + 0.5];
                    let u = ((p[0] - a[0]) * (c[1] - a[1]) - (p[1] - a[1]) * (c[0] - a[0])) / area;
                    let v = ((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])) / area;
                    if u < -0.001 || v < -0.001 || u + v > 1.001 {
                        continue;
                    }
                    let at = |v: i64| v.rem_euclid(size as i64) as usize;
                    let pos = pts[t[0]].add(pts[t[1]].sub(pts[t[0]]).mul(u)).add(pts[t[2]].sub(pts[t[0]]).mul(v));
                    map[at(y) * size + at(x)] = Some((pos, normal));
                }
            }
        }
    }
    // Lebarkan dua texel supaya sambungan pulau tidak tampak.
    for _ in 0..2 {
        let old = map.clone();
        for i in 0..size * size {
            if old[i].is_none() {
                let (x, y) = (i % size, i / size);
                let near = [(x > 0).then(|| i - 1), (x + 1 < size).then(|| i + 1), (y > 0).then(|| i - size), (y + 1 < size).then(|| i + size)];
                map[i] = near.into_iter().flatten().find_map(|k| old[k]);
            }
        }
    }
    map.into_iter().enumerate().filter_map(|(index, m)| m.map(|(pos, normal)| Texel { index, pos, normal })).collect()
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in data {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = crc >> 1 ^ (0xEDB8_8320 & 0u32.wrapping_sub(crc & 1));
        }
    }
    !crc
}

/// PNG RGBA tanpa kompresi (bisa dibuka aplikasi galeri mana pun).
pub fn png(width: usize, height: usize, rgba: &[u8]) -> Vec<u8> {
    let mut raw = Vec::with_capacity((width * 4 + 1) * height);
    for row in rgba.chunks(width * 4).take(height) {
        raw.push(0);
        raw.extend_from_slice(row);
    }
    let mut z = vec![0x78, 0x01];
    let blocks = raw.len().div_ceil(65535);
    for (k, block) in raw.chunks(65535).enumerate() {
        z.push((k + 1 == blocks) as u8);
        z.extend_from_slice(&(block.len() as u16).to_le_bytes());
        z.extend_from_slice(&(!(block.len() as u16)).to_le_bytes());
        z.extend_from_slice(block);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &x in &raw {
        a = (a + x as u32) % 65521;
        b = (b + a) % 65521;
    }
    z.extend_from_slice(&(b << 16 | a).to_be_bytes());

    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |name: &[u8], data: &[u8]| {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let body = [name, data].concat();
        out.extend_from_slice(&body);
        out.extend_from_slice(&crc32(&body).to_be_bytes());
    };
    let mut head = Vec::new();
    head.extend_from_slice(&(width as u32).to_be_bytes());
    head.extend_from_slice(&(height as u32).to_be_bytes());
    head.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(b"IHDR", &head);
    chunk(b"IDAT", &z);
    chunk(b"IEND", &[]);
    out
}

/// H, S, V semuanya 0..1.
pub fn hsv_to_rgb(h: f32, s: f32, v: f32) -> V3 {
    let channel = |n: f32| {
        let k = (n + h * 6.0).rem_euclid(6.0);
        v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)
    };
    v3(channel(5.0), channel(3.0), channel(1.0))
}

pub fn rgb_to_hsv(c: V3) -> [f32; 3] {
    let max = c.x.max(c.y).max(c.z);
    let d = max - c.x.min(c.y).min(c.z);
    let h = if d <= 1e-6 {
        0.0
    } else if max == c.x {
        ((c.y - c.z) / d).rem_euclid(6.0)
    } else if max == c.y {
        (c.z - c.x) / d + 2.0
    } else {
        (c.x - c.y) / d + 4.0
    };
    [h / 6.0, if max <= 1e-6 { 0.0 } else { d / max }, max]
}
