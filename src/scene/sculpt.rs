//! Kuas pahat, simetri, dan masking.

use super::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Brush {
    Draw,
    Smooth,
    Grab,
    Inflate,
    Flatten,
    Crease,
    Pinch,
    Mask,
    Clay,
    Scrape,
    Fill,
    Blob,
    Twist,
    SnakeHook,
}

pub const BRUSHES: [Brush; 8] = [Brush::Draw, Brush::Smooth, Brush::Grab, Brush::Inflate, Brush::Flatten, Brush::Crease, Brush::Pinch, Brush::Mask];
/// Kuas yang dipilih lewat panel Sculpt.
pub const MORE_BRUSHES: [Brush; 6] = [Brush::Clay, Brush::Scrape, Brush::Fill, Brush::Blob, Brush::Twist, Brush::SnakeHook];

impl Brush {
    pub fn name(self) -> &'static str {
        match self {
            Brush::Draw => "Draw",
            Brush::Smooth => "Smooth",
            Brush::Grab => "Grab",
            Brush::Inflate => "Inflate",
            Brush::Flatten => "Flatten",
            Brush::Crease => "Crease",
            Brush::Pinch => "Pinch",
            Brush::Mask => "Mask",
            Brush::Clay => "Clay",
            Brush::Scrape => "Scrape",
            Brush::Fill => "Fill",
            Brush::Blob => "Blob",
            Brush::Twist => "Twist",
            Brush::SnakeHook => "Snake Hook",
        }
    }
}

#[derive(Clone, Copy)]
pub struct Dab {
    pub brush: Brush,
    /// Dalam koordinat dunia.
    pub radius: f32,
    pub strength: f32,
    /// Membalik arah (mengurangi).
    pub invert: bool,
    /// Simetri pada sumbu lokal X, Y, Z.
    pub mirror: [bool; 3],
}

/// Pusat kuas dan semua cerminannya: (pusat dunia, sumbu yang dibalik).
fn centers(o: &Object, center: V3, mirror: [bool; 3]) -> Vec<(V3, [bool; 3])> {
    let inverse = o.xf().inverse();
    let local = inverse.apply(center);
    let mut out = vec![(center, [false; 3])];
    for axis in 0..3 {
        if !mirror[axis] {
            continue;
        }
        for k in 0..out.len() {
            let mut flip = out[k].1;
            flip[axis] = true;
            out.push((o.world(flipped(local, flip)), flip));
        }
    }
    out
}

fn segment_near(p: V3, a: V3, b: V3) -> f32 {
    let d = b.sub(a);
    let t = (p.sub(a).dot(d) / d.dot(d).max(1e-12)).clamp(0.0, 1.0);
    p.sub(a.add(d.mul(t))).len()
}

fn flipped(mut p: V3, flip: [bool; 3]) -> V3 {
    for axis in 0..3 {
        if flip[axis] {
            p.set(axis, -p.get(axis));
        }
    }
    p
}

fn falloff(distance: f32, radius: f32) -> f32 {
    let d = distance / radius;
    if d >= 1.0 {
        0.0
    } else {
        (1.0 - d * d) * (1.0 - d * d)
    }
}

/// Geseran Grab yang sedang berlangsung: titik dan bobotnya diingat sejak awal.
pub struct Grab {
    base: Vec<V3>,
    /// (titik, bobot, sumbu yang dibalik)
    held: Vec<(usize, f32, [bool; 3])>,
}

impl Object {
    /// Nilai mask titik (0 = bebas, 1 = terkunci).
    pub fn masked(&self, i: usize) -> f32 {
        if self.mask.len() == self.verts.len() {
            self.mask[i]
        } else {
            0.0
        }
    }

    pub fn mask_invert(&mut self) {
        self.mask = (0..self.verts.len()).map(|i| 1.0 - self.masked(i)).collect();
    }

    /// Normal tiap titik (dunia) dan jumlah/total tetangganya.
    fn surface(&self, world: &[V3]) -> (Vec<V3>, Vec<V3>, Vec<f32>) {
        let mut normals = vec![V3::ZERO; world.len()];
        let mut sum = vec![V3::ZERO; world.len()];
        let mut count = vec![0.0f32; world.len()];
        for f in &self.faces {
            let pts: Vec<V3> = f.iter().map(|&i| world[i]).collect();
            let mut n = V3::ZERO;
            for i in 1..pts.len() - 1 {
                n = n.add(pts[i].sub(pts[0]).cross(pts[i + 1].sub(pts[0])));
            }
            for (a, &i) in f.iter().enumerate() {
                let j = f[(a + 1) % f.len()];
                normals[i] = normals[i].add(n);
                sum[i] = sum[i].add(world[j]);
                sum[j] = sum[j].add(world[i]);
                count[i] += 1.0;
                count[j] += 1.0;
            }
        }
        (normals.into_iter().map(|n| n.norm()).collect(), sum, count)
    }

    /// Bobot tiap titik: dari pusat (asli atau cermin) yang paling kuat.
    /// Bila sama kuat (di bidang simetri), semuanya dikembalikan.
    fn weights(&self, world: &[V3], centers: &[(V3, [bool; 3])], radius: f32) -> Vec<(usize, f32, usize)> {
        let mut out = Vec::new();
        for (i, &p) in world.iter().enumerate() {
            let w: Vec<f32> = centers.iter().map(|c| falloff(p.sub(c.0).len(), radius)).collect();
            let best = w.iter().copied().fold(0.0, f32::max);
            if best <= 0.0 {
                continue;
            }
            for (k, &x) in w.iter().enumerate() {
                if x >= best - 1e-4 {
                    out.push((i, best, k));
                }
            }
        }
        out
    }

    /// Satu sapuan kuas (selain Grab). `center` dalam koordinat dunia.
    pub fn sculpt(&mut self, center: V3, dab: Dab) {
        let world: Vec<V3> = self.verts.iter().map(|&p| self.world(p)).collect();
        let (normals, sum, count) = self.surface(&world);
        let centers = centers(self, center, dab.mirror);
        let held = self.weights(&world, &centers, dab.radius);
        // Bidang rata-rata permukaan di bawah tiap pusat: (titik, normal).
        let mut planes = vec![(V3::ZERO, V3::ZERO, 0.0f32); centers.len()];
        for &(i, w, k) in &held {
            planes[k] = (planes[k].0.add(world[i].mul(w)), planes[k].1.add(normals[i].mul(w)), planes[k].2 + w);
        }
        let planes: Vec<(V3, V3)> = planes.into_iter().map(|(p, n, w)| (p.mul(1.0 / w.max(1e-6)), n.norm())).collect();

        let sign = if dab.invert { -1.0 } else { 1.0 };
        if dab.brush == Brush::Mask {
            if self.mask.len() != self.verts.len() {
                self.mask = vec![0.0; self.verts.len()];
            }
            for &(i, w, _) in &held {
                self.mask[i] = (self.mask[i] + sign * w.sqrt() * (dab.strength * 12.0).min(1.0)).clamp(0.0, 1.0);
            }
            return;
        }
        let mut delta = vec![(V3::ZERO, 0.0f32); world.len()];
        // Gerakan menarik dibatasi supaya titik tidak melewati pusat.
        let pull = (dab.strength * 4.0).min(0.5);
        for &(i, w, k) in &held {
            let p = world[i];
            let (middle, normal) = planes[k];
            let to = centers[k].0.sub(p);
            // Bagian `to` yang sejajar permukaan.
            let along = to.sub(normal.mul(to.dot(normal)));
            let d = match dab.brush {
                Brush::Draw => normal.mul(sign * dab.strength * w),
                Brush::Inflate => normals[i].mul(sign * dab.strength * w),
                Brush::Smooth if count[i] > 0.0 => sum[i].mul(1.0 / count[i]).sub(p).mul((dab.strength * 5.0 * w).min(1.0)),
                Brush::Flatten => normal.mul(-p.sub(middle).dot(normal) * pull * 2.0 * w * sign),
                Brush::Crease => normal.mul(-sign * dab.strength * w).add(along.mul(pull * w)),
                Brush::Pinch => along.mul(sign * pull * w),
                // Clay: menambah bahan sambil meratakan puncaknya.
                Brush::Clay => {
                    let height = p.sub(middle).dot(normal);
                    let goal = sign * dab.radius * 0.18;
                    normal.mul((goal - height) * (dab.strength * 4.0).min(1.0) * w * if (goal - height) * sign > 0.0 { 1.0 } else { 0.0 })
                }
                // Scrape hanya memangkas yang menonjol; Fill hanya mengisi yang cekung.
                Brush::Scrape => normal.mul(-p.sub(middle).dot(normal).max(0.0) * (pull * 2.0 * w).min(1.0)),
                Brush::Fill => normal.mul(-p.sub(middle).dot(normal).min(0.0) * (pull * 2.0 * w).min(1.0)),
                Brush::Blob => normal.mul(sign * dab.strength * w).sub(along.mul(pull * w * 0.6)),
                Brush::Twist => {
                    let from = p.sub(centers[k].0);
                    // Cerminan berputar berlawanan arah.
                    let flips = centers[k].1.iter().filter(|&&f| f).count();
                    let angle = sign * dab.strength * 3.0 * w * if flips % 2 == 1 { -1.0 } else { 1.0 };
                    rot_axis(from, normal, angle).sub(from)
                }
                _ => V3::ZERO,
            };
            delta[i] = (delta[i].0.add(d), delta[i].1 + 1.0);
        }
        for (i, (d, n)) in delta.into_iter().enumerate() {
            if n > 0.0 {
                let local = self.local_delta(d.mul((1.0 - self.masked(i)) / n));
                self.verts[i] = self.verts[i].add(local);
            }
        }
    }

    /// Dyntopo: membelah rusuk yang lebih panjang dari `detail` (dunia) di dalam
    /// jangkauan kuas, supaya pahatan punya cukup titik.
    pub fn dyntopo(&mut self, center: V3, radius: f32, detail: f32) -> bool {
        const LIMIT: usize = 20_000;
        if self.faces.len() >= LIMIT || self.multires.is_some() || self.skin.is_some() || !self.shapes.is_empty() {
            return false;
        }
        let world: Vec<V3> = self.verts.iter().map(|&p| self.world(p)).collect();
        let mut long = std::collections::BTreeSet::new();
        for f in &self.faces {
            for k in 0..f.len() {
                let (a, b) = (world[f[k]], world[f[(k + 1) % f.len()]]);
                let near = segment_near(center, a, b) < radius;
                if near && a.sub(b).len() > detail {
                    long.insert(edge_key(f[k], f[(k + 1) % f.len()]));
                }
            }
        }
        if long.is_empty() {
            return false;
        }
        let mut middle = std::collections::BTreeMap::new();
        for &(a, b) in &long {
            middle.insert((a, b), self.verts.len());
            self.verts.push(self.verts[a].add(self.verts[b]).mul(0.5));
            if self.mask.len() + 1 == self.verts.len() {
                self.mask.push((self.mask[a] + self.mask[b]) * 0.5);
            }
        }
        let mut faces = Vec::with_capacity(self.faces.len() + long.len() * 2);
        for f in &self.faces {
            if !(0..f.len()).any(|k| long.contains(&edge_key(f[k], f[(k + 1) % f.len()]))) {
                faces.push(f.clone());
                continue;
            }
            let pts: Vec<V3> = f.iter().map(|&i| self.verts[i]).collect();
            for t in triangulate(&pts) {
                let v = t.map(|k| f[k]);
                let m: [Option<usize>; 3] = std::array::from_fn(|k| middle.get(&edge_key(v[k], v[(k + 1) % 3])).copied());
                match m.iter().flatten().count() {
                    0 => faces.push(v.to_vec()),
                    3 => {
                        let [x, y, z] = m.map(Option::unwrap);
                        faces.extend([vec![v[0], x, z], vec![x, v[1], y], vec![z, y, v[2]], vec![x, y, z]]);
                    }
                    n => {
                        // Putar sehingga rusuk 0 terbelah dan (bila dua) rusuk 1 juga.
                        let r = (0..3).find(|&r| m[r].is_some() && (n == 1 || m[(r + 1) % 3].is_some())).unwrap_or(0);
                        let [a, b, c] = [v[r], v[(r + 1) % 3], v[(r + 2) % 3]];
                        let x = m[r].unwrap();
                        match m[(r + 1) % 3] {
                            Some(y) => faces.extend([vec![a, x, c], vec![x, b, y], vec![x, y, c]]),
                            None => faces.extend([vec![a, x, c], vec![x, b, c]]),
                        }
                    }
                }
            }
        }
        self.faces = faces;
        self.uv.clear();
        true
    }

    /// Mulai menarik permukaan di sekitar `center`.
    pub fn grab_start(&self, center: V3, radius: f32, mirror: [bool; 3]) -> Grab {
        let world: Vec<V3> = self.verts.iter().map(|&p| self.world(p)).collect();
        let centers = centers(self, center, mirror);
        let held = self.weights(&world, &centers, radius).into_iter().map(|(i, w, k)| (i, w, centers[k].1)).collect();
        Grab { base: self.verts.clone(), held }
    }

    /// `total` = geseran (dunia) sejak `grab_start`.
    pub fn grab_move(&mut self, grab: &Grab, total: V3) {
        if grab.base.len() != self.verts.len() {
            return;
        }
        let local = self.local_delta(total);
        let mut delta = vec![(V3::ZERO, 0.0f32); self.verts.len()];
        for &(i, w, flip) in &grab.held {
            delta[i] = (delta[i].0.add(flipped(local, flip).mul(w)), delta[i].1 + 1.0);
        }
        for (i, (d, n)) in delta.into_iter().enumerate() {
            if n > 0.0 {
                self.verts[i] = grab.base[i].add(d.mul((1.0 - self.masked(i)) / n));
            }
        }
    }
}
