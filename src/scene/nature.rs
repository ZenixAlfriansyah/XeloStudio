//! Generator alam: pohon, batu, tanah, dan rumput (seperti add-on Sapling,
//! Rock Generator, dan A.N.T. Landscape). Bentuknya acak tetapi tetap sama
//! untuk seed yang sama.

use super::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum NatureKind {
    Pine,
    Tree,
    Rock,
    Terrain,
    Grass,
}

pub const NATURE_KINDS: [(NatureKind, &str); 5] = [(NatureKind::Pine, "Pinus"), (NatureKind::Tree, "Pohon"), (NatureKind::Rock, "Batu"), (NatureKind::Terrain, "Tanah"), (NatureKind::Grass, "Rumput")];

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Nature {
    pub kind: NatureKind,
    pub seed: u32,
    /// Skala bentuk (1 = bawaan).
    pub size: f32,
    /// Kerapatan daun/rumput, atau kekasaran batu/tanah.
    pub density: f32,
    /// Kedalaman sungai di tengah Tanah (0 = tanpa sungai).
    pub river: f32,
    /// Muka mulai nomor ini memakai `color2` (daun).
    pub split: usize,
    /// Jumlah muka asli, agar salinan dari modifier tetap berwarna benar.
    pub total: usize,
    pub color2: V3,
}

impl Nature {
    pub fn new(kind: NatureKind) -> Nature {
        let color2 = match kind {
            NatureKind::Pine => v3(0.07, 0.19, 0.11),
            NatureKind::Tree => v3(0.17, 0.33, 0.08),
            _ => v3(0.2, 0.32, 0.09),
        };
        Nature { kind, seed: 1, size: 1.0, density: 1.0, river: 0.0, split: 0, total: 0, color2 }
    }

    /// Muka ini bagian kedua (daun)?
    pub fn second(&self, face: usize) -> bool {
        self.total > 0 && self.split < self.total && face % self.total >= self.split
    }
}

struct Rand(u32);

impl Rand {
    /// 0..1
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / 16_777_216.0
    }

    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.next()
    }
}

#[derive(Default)]
struct Mesh {
    verts: Vec<V3>,
    faces: Vec<Vec<usize>>,
}

impl Mesh {
    fn point(&mut self, p: V3) -> usize {
        self.verts.push(p);
        self.verts.len() - 1
    }

    /// Batang/dahan: tabung mengecil dari `a` ke `b`.
    fn limb(&mut self, a: V3, b: V3, r0: f32, r1: f32, sides: usize) {
        let along = b.sub(a).norm();
        let side = if along.y.abs() > 0.9 { v3(1.0, 0.0, 0.0) } else { v3(0.0, 1.0, 0.0) };
        let x = along.cross(side).norm();
        let z = x.cross(along);
        let base = self.verts.len();
        for (p, r) in [(a, r0), (b, r1)] {
            for k in 0..sides {
                let (s, c) = (k as f32 / sides as f32 * std::f32::consts::TAU).sin_cos();
                self.point(p.add(x.mul(c * r)).add(z.mul(s * r)));
            }
        }
        for k in 0..sides {
            let j = (k + 1) % sides;
            self.faces.push(vec![base + k, base + j, base + sides + j, base + sides + k]);
        }
    }
}

fn pine(m: &mut Mesh, r: &mut Rand, size: f32, density: f32) -> usize {
    let height = 4.2 * size;
    let lean = v3(r.range(-0.08, 0.08), 0.0, r.range(-0.08, 0.08)).mul(size);
    let trunk = |t: f32| v3(lean.x * t * t * 2.0, height * t, lean.z * t * t * 2.0);
    for k in 0..6 {
        let (a, b) = (k as f32 / 6.0, (k + 1) as f32 / 6.0);
        m.limb(trunk(a), trunk(b), 0.16 * size * (1.0 - a * 0.9), 0.16 * size * (1.0 - b * 0.9), 8);
    }
    let split = m.faces.len();
    let levels = (24.0 * density.sqrt()).round().clamp(8.0, 40.0) as usize;
    let mut turn = 0.0;
    for level in 0..levels {
        let t = 0.14 + 0.86 * level as f32 / levels as f32;
        let reach = size * (1.65 * (1.0 - t).powf(0.85) + 0.2);
        let count = (7.0 * density.sqrt()).round().clamp(4.0, 10.0) as usize;
        turn += 2.4;
        for k in 0..count {
            let angle = turn + k as f32 / count as f32 * std::f32::consts::TAU + r.range(-0.25, 0.25);
            let out = v3(angle.cos(), 0.0, angle.sin());
            let side = v3(-out.z, 0.0, out.x);
            let length = reach * r.range(0.75, 1.15);
            let start = trunk(t + r.range(-0.02, 0.02));
            // Pelepah jarum: melengkung turun, tepinya bergerigi.
            const PARTS: usize = 4;
            let mut spine = Vec::new();
            for i in 0..=PARTS {
                let s = i as f32 / PARTS as f32;
                let droop = -0.45 * s * s * length + 0.22 * s * length * s * s;
                spine.push(m.point(start.add(out.mul(length * s)).add(v3(0.0, droop + 0.12 * length * s, 0.0))));
            }
            for i in 0..PARTS {
                let s = i as f32 / PARTS as f32;
                let wide = length * 0.36 * (1.0 - s * 0.7) * r.range(0.8, 1.2);
                let from = m.verts[spine[i]];
                for sign in [-1.0f32, 1.0] {
                    let tip = from.add(side.mul(wide * sign)).add(out.mul(length / PARTS as f32 * r.range(0.7, 1.3))).add(v3(0.0, -wide * r.range(0.25, 0.55), 0.0));
                    let tip = m.point(tip);
                    m.faces.push(vec![spine[i], tip, spine[i + 1]]);
                }
            }
        }
    }
    // Pucuk: beberapa jarum tipis mengarah ke atas.
    let top = trunk(1.0);
    for k in 0..6 {
        let (sin, cos) = (k as f32 * 1.047).sin_cos();
        let out = v3(cos, 0.0, sin).mul(size);
        let y = -r.range(0.0, 0.25) * size;
        let root = top.add(v3(0.0, y - 0.05 * size, 0.0));
        let tip = m.point(root.add(out.mul(r.range(0.05, 0.16))).add(v3(0.0, r.range(0.14, 0.3) * size, 0.0)));
        let a = m.point(root.add(v3(-sin, 0.0, cos).mul(0.028 * size)));
        let b = m.point(root.sub(v3(-sin, 0.0, cos).mul(0.028 * size)));
        m.faces.push(vec![a, b, tip]);
    }
    split
}

fn branch(m: &mut Mesh, r: &mut Rand, from: V3, dir: V3, length: f32, radius: f32, depth: u8, tips: &mut Vec<V3>) {
    let bend = v3(r.range(-0.2, 0.2), r.range(0.0, 0.25), r.range(-0.2, 0.2));
    let middle = from.add(dir.mul(length * 0.5));
    let dir2 = dir.add(bend).norm();
    let end = middle.add(dir2.mul(length * 0.5));
    let sides = if depth > 2 { 8 } else { 5 };
    m.limb(from, middle, radius, radius * 0.82, sides);
    m.limb(middle, end, radius * 0.82, radius * 0.62, sides);
    if depth == 0 {
        tips.push(end);
        return;
    }
    let turn = r.range(0.0, std::f32::consts::TAU);
    for k in 0..3 {
        let angle = turn + k as f32 * 2.1 + r.range(-0.4, 0.4);
        let spread = r.range(0.55, 1.0);
        let next = dir2.add(v3(angle.cos() * spread, r.range(-0.1, 0.4), angle.sin() * spread)).norm();
        let shorter = length * r.range(0.62, 0.8);
        branch(m, r, if k == 2 { middle } else { end }, next, shorter, radius * 0.55, depth - 1, tips);
    }
}

fn tree(m: &mut Mesh, r: &mut Rand, size: f32, density: f32) -> usize {
    let mut tips = Vec::new();
    branch(m, r, V3::ZERO, v3(0.0, 1.0, 0.0), 1.5 * size, 0.2 * size, 3, &mut tips);
    let split = m.faces.len();
    let leaves = (55.0 * density).round().clamp(5.0, 140.0) as usize;
    for tip in tips {
        for _ in 0..leaves {
            // Titik acak di dalam gumpalan daun.
            let mut p = v3(2.0, 2.0, 2.0);
            while p.dot(p) > 1.0 {
                p = v3(r.range(-1.0, 1.0), r.range(-1.0, 1.0), r.range(-1.0, 1.0));
            }
            let at = tip.add(v3(p.x * 0.55, p.y * 0.4, p.z * 0.55).mul(size));
            let a = v3(r.range(-1.0, 1.0), r.range(-0.5, 0.5), r.range(-1.0, 1.0)).norm().mul(0.11 * size);
            let b = a.cross(v3(r.range(-0.4, 0.4), 1.0, r.range(-0.4, 0.4))).norm().mul(0.055 * size);
            let base = [m.point(at.sub(a)), m.point(at.add(b)), m.point(at.add(a)), m.point(at.sub(b))];
            m.faces.push(base.to_vec());
        }
    }
    split
}

fn rock(m: &mut Mesh, r: &mut Rand, size: f32, rough: f32) {
    // Bola ikosahedron yang dipecah tiga kali.
    let g = 1.618_034f32;
    let mut verts: Vec<V3> = [(-1.0, g, 0.0), (1.0, g, 0.0), (-1.0, -g, 0.0), (1.0, -g, 0.0), (0.0, -1.0, g), (0.0, 1.0, g), (0.0, -1.0, -g), (0.0, 1.0, -g), (g, 0.0, -1.0), (g, 0.0, 1.0), (-g, 0.0, -1.0), (-g, 0.0, 1.0)]
        .iter()
        .map(|&(x, y, z)| v3(x, y, z).norm())
        .collect();
    let mut faces: Vec<[usize; 3]> = vec![[0, 11, 5], [0, 5, 1], [0, 1, 7], [0, 7, 10], [0, 10, 11], [1, 5, 9], [5, 11, 4], [11, 10, 2], [10, 7, 6], [7, 1, 8], [3, 9, 4], [3, 4, 2], [3, 2, 6], [3, 6, 8], [3, 8, 9], [4, 9, 5], [2, 4, 11], [6, 2, 10], [8, 6, 7], [9, 8, 1]];
    let mut mids = std::collections::HashMap::new();
    // Batu yang halus cukup dipecah dua kali (lebih ringan).
    for _ in 0..if rough < 0.7 { 2 } else { 3 } {
        let mut next = Vec::with_capacity(faces.len() * 4);
        for [a, b, c] in faces {
            let mut mid = |i: usize, j: usize| {
                *mids.entry((i.min(j), i.max(j))).or_insert_with(|| {
                    verts.push(verts[i].add(verts[j]).norm());
                    verts.len() - 1
                })
            };
            let (ab, bc, ca) = (mid(a, b), mid(b, c), mid(c, a));
            next.extend([[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]);
        }
        faces = next;
    }
    let shift = v3(r.range(0.0, 50.0), r.range(0.0, 50.0), r.range(0.0, 50.0));
    let squash = v3(r.range(0.85, 1.3), r.range(0.55, 0.8), r.range(0.85, 1.3));
    // Beberapa bidang potong membuat sisi datar seperti batu pecah.
    let cuts: Vec<(V3, f32)> = (0..7).map(|_| (v3(r.range(-1.0, 1.0), r.range(-0.4, 1.0), r.range(-1.0, 1.0)).norm(), r.range(0.72, 0.95))).collect();
    for p in &mut verts {
        let n = noise(p.mul(1.6).add(shift)) - 0.5;
        let fine = noise(p.mul(4.5).add(shift)) - 0.5 + (noise(p.mul(11.0).add(shift)) - 0.5) * 0.45;
        let mut q = p.mul(1.0 + rough * (n * 0.85 + fine * 0.3));
        for &(normal, limit) in &cuts {
            let over = q.dot(normal) - limit;
            if over > 0.0 {
                q = q.sub(normal.mul(over * 0.92));
            }
        }
        *p = v3(q.x * squash.x, q.y * squash.y, q.z * squash.z).mul(0.8 * size);
    }
    // Sedikit terbenam di tanah.
    let low = verts.iter().fold(0.0f32, |a, p| a.min(p.y));
    m.verts = verts.iter().map(|p| v3(p.x, p.y - low * 0.75, p.z)).collect();
    m.faces = faces.iter().map(|f| f.to_vec()).collect();
}

fn fbm3(mut p: V3) -> f32 {
    let (mut sum, mut amp) = (0.0, 0.5);
    for _ in 0..5 {
        sum += noise(p) * amp;
        p = p.mul(2.03).add(v3(11.3, 7.7, 3.1));
        amp *= 0.5;
    }
    sum / 0.96875
}

fn terrain(m: &mut Mesh, r: &mut Rand, size: f32, rough: f32, river: f32) {
    const N: usize = 80;
    let width = 24.0 * size;
    let shift = v3(r.range(0.0, 60.0), r.range(0.0, 60.0), r.range(0.0, 60.0));
    let phase = r.range(0.0, 6.0);
    for j in 0..=N {
        for i in 0..=N {
            let (u, w) = (i as f32 / N as f32 - 0.5, j as f32 / N as f32 - 0.5);
            let (x, z) = (u * width, w * width);
            let n = fbm3(v3(x * 0.16 / size, 0.0, z * 0.16 / size).add(shift));
            // Datar di tengah, berbukit ke pinggir.
            let rim = ((u.abs().max(w.abs() * 0.8) - 0.12) * 3.0).clamp(0.0, 1.0);
            let hills = rim * rim * (1.0 + 5.0 * n * n) * rough;
            // Alur dan punggung bukit yang tajam.
            let ridge = 1.0 - (fbm3(v3(x * 0.45, 2.0, z * 0.45).add(shift)) * 2.0 - 1.0).abs();
            let bumps = ((fbm3(v3(x * 0.7, 1.0, z * 0.7).add(shift)) - 0.5) * 0.45 + (ridge - 0.8) * 1.6 * rim + (noise(v3(x * 2.3, 3.0, z * 2.3)) - 0.5) * 0.12) * rough;
            let mut y = (hills + bumps + 0.12) * size;
            if river > 0.0 {
                let bed = x - (z * 0.28 / size + phase).sin() * 1.3 * size;
                let dip = (1.0 - (bed.abs() / (2.2 * size)).powi(2)).max(0.0);
                y = y * (1.0 - dip) - river * dip * size;
            }
            // Tidak menembus lantai: dasar sungai tetap di atas tinggi 0.
            y = y.max(if river > 0.0 { -river * size } else { 0.03 }) + river * size;
            if river > 0.0 {
                y = y.max(0.02);
            }
            m.point(v3(x, y, z));
        }
    }
    for j in 0..N {
        for i in 0..N {
            let a = j * (N + 1) + i;
            m.faces.push(vec![a, a + N + 1, a + N + 2, a + 1]);
        }
    }
}

fn grass(m: &mut Mesh, r: &mut Rand, size: f32, density: f32) {
    let blades = (420.0 * density).round().clamp(20.0, 1200.0) as usize;
    for _ in 0..blades {
        let (angle, dist) = (r.range(0.0, std::f32::consts::TAU), r.next().sqrt() * 1.2);
        let root = v3(angle.cos() * dist, 0.0, angle.sin() * dist).mul(size);
        let tall = r.range(0.22, 0.6) * size * (1.0 - dist * 0.25);
        let face = r.range(0.0, std::f32::consts::TAU);
        let wide = v3(face.cos(), 0.0, face.sin()).mul(0.022 * size);
        let lean = v3(r.range(-0.5, 0.5), 0.0, r.range(-0.5, 0.5)).mul(tall);
        let middle = root.add(v3(lean.x * 0.3, tall * 0.62, lean.z * 0.3));
        let tip = root.add(v3(lean.x, tall * r.range(0.8, 1.0), lean.z));
        let p = [m.point(root.sub(wide)), m.point(root.add(wide)), m.point(middle.add(wide.mul(0.6))), m.point(middle.sub(wide.mul(0.6))), m.point(tip)];
        m.faces.push(vec![p[0], p[1], p[2], p[3]]);
        m.faces.push(vec![p[3], p[2], p[4]]);
    }
}

/// Membangun ulang mesh objek dari pengaturan generatornya.
pub fn build(o: &mut Object) {
    let Some(mut n) = o.nature else { return };
    let mut r = Rand(n.seed.wrapping_mul(2_654_435_761) | 1);
    for _ in 0..4 {
        r.next();
    }
    let mut m = Mesh::default();
    let split = match n.kind {
        NatureKind::Pine => Some(pine(&mut m, &mut r, n.size, n.density)),
        NatureKind::Tree => Some(tree(&mut m, &mut r, n.size, n.density)),
        NatureKind::Rock => {
            rock(&mut m, &mut r, n.size, n.density);
            None
        }
        NatureKind::Terrain => {
            terrain(&mut m, &mut r, n.size, n.density, n.river);
            None
        }
        NatureKind::Grass => {
            grass(&mut m, &mut r, n.size, n.density);
            None
        }
    };
    n.total = m.faces.len();
    n.split = split.unwrap_or(n.total);
    o.nature = Some(n);
    o.verts = m.verts;
    o.faces = m.faces;
    o.mask.clear();
    o.uv.clear();
}

/// Warna alami di satu titik: tidak rata, seperti aslinya. `base` = warna
/// Material, `p` = posisi lokal, `up` = arah normal ke atas (0..1).
pub fn color(n: &Nature, base: V3, face: usize, p: V3, up: f32) -> V3 {
    let vary = |scale: f32| noise(p.mul(scale).add(v3(n.seed as f32 * 3.7, 0.0, 0.0)));
    let mix = |a: V3, b: V3, t: f32| a.add(b.sub(a).mul(t.clamp(0.0, 1.0)));
    match n.kind {
        NatureKind::Pine | NatureKind::Tree if n.second(face) => {
            // Tiap daun sedikit beda; sebagian kekuningan.
            let one = noise(v3((face % 997) as f32 * 7.31, n.seed as f32, 0.5));
            let c = n.color2.mul(0.65 + 0.7 * vary(1.7) + 0.25 * (one - 0.5));
            mix(c, v3(c.x * 1.7, c.y * 1.2, c.z * 0.7), (vary(0.9) - 0.6) * 2.0)
        }
        // Kulit kayu bergaris tegak.
        NatureKind::Pine | NatureKind::Tree => base.mul(0.55 + 0.9 * noise(v3(p.x * 22.0, p.y * 3.0, p.z * 22.0))),
        NatureKind::Rock => {
            let c = base.mul(0.6 + 0.55 * vary(2.2) + 0.3 * vary(9.0));
            // Lumut di sisi atas.
            mix(c, v3(0.13, 0.2, 0.07).mul(0.7 + 0.6 * vary(5.0)), (up - 0.55) * 2.5 * (vary(1.4) - 0.35) * 2.0)
        }
        NatureKind::Terrain => {
            let green = n.color2.mul(0.65 + 0.5 * vary(0.45) + 0.35 * vary(3.5));
            let dirt = base.mul(0.7 + 0.5 * vary(1.1) + 0.2 * vary(6.0));
            let stone = v3(0.3, 0.3, 0.31).mul(0.6 + 0.8 * vary(0.8));
            let steep = mix(dirt, stone, (0.72 - up) * 5.0);
            // Dasar sungai: lumpur dan kerikil.
            let land = mix(steep, green, (up - 0.78 + (vary(0.7) - 0.5) * 0.3) * 7.0);
            mix(land, dirt.mul(0.7), (n.river * n.size - p.y) * 3.0)
        }
        NatureKind::Grass => {
            let c = base.mul(0.55 + 0.6 * vary(3.0));
            // Pangkal gelap, ujung terang.
            mix(c.mul(0.55), v3(c.x * 1.5, c.y * 1.35, c.z), p.y / (0.5 * n.size.max(0.1)))
        }
    }
}

/// Objek alam baru, lengkap dengan warna dan kelenturan terhadap angin.
pub fn object(kind: NatureKind, seed: u32) -> Object {
    let name = NATURE_KINDS.iter().find(|k| k.0 == kind).map_or("Alam", |k| k.1);
    let mut o = Object::empty(name);
    let mut n = Nature::new(kind);
    n.seed = seed.max(1);
    o.material.rgb = match kind {
        NatureKind::Pine | NatureKind::Tree => v3(0.22, 0.14, 0.09),
        NatureKind::Rock => v3(0.36, 0.35, 0.34),
        NatureKind::Terrain => v3(0.25, 0.18, 0.11),
        NatureKind::Grass => v3(0.2, 0.36, 0.08),
    };
    o.material.roughness = 0.95;
    o.material.metallic = 0.0;
    o.shading = match kind {
        NatureKind::Terrain => Shading::Smooth,
        NatureKind::Rock => Shading::Flat,
        _ => Shading::Auto,
    };
    o.sway = match kind {
        NatureKind::Pine | NatureKind::Tree => 0.6,
        NatureKind::Grass => 2.0,
        _ => 0.0,
    };
    o.nature = Some(n);
    build(&mut o);
    o
}
