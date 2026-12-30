//! Vektor, transform affine, dan triangulasi.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct V3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

pub const fn v3(x: f32, y: f32, z: f32) -> V3 {
    V3 { x, y, z }
}

impl V3 {
    pub const ZERO: V3 = V3 { x: 0.0, y: 0.0, z: 0.0 };
    pub fn add(self, o: V3) -> V3 {
        v3(self.x + o.x, self.y + o.y, self.z + o.z)
    }
    pub fn sub(self, o: V3) -> V3 {
        v3(self.x - o.x, self.y - o.y, self.z - o.z)
    }
    pub fn mul(self, s: f32) -> V3 {
        v3(self.x * s, self.y * s, self.z * s)
    }
    pub fn dot(self, o: V3) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    pub fn cross(self, o: V3) -> V3 {
        v3(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x)
    }
    pub fn len(self) -> f32 {
        self.dot(self).sqrt()
    }
    pub fn norm(self) -> V3 {
        let l = self.len();
        if l < 1e-6 { self } else { self.mul(1.0 / l) }
    }
    pub fn get(self, k: usize) -> f32 {
        [self.x, self.y, self.z][k]
    }
    pub fn set(&mut self, k: usize, value: f32) {
        match k {
            0 => self.x = value,
            1 => self.y = value,
            _ => self.z = value,
        }
    }
}

pub fn rot_x(p: V3, a: f32) -> V3 {
    let (s, c) = a.sin_cos();
    v3(p.x, p.y * c - p.z * s, p.y * s + p.z * c)
}
pub fn rot_y(p: V3, a: f32) -> V3 {
    let (s, c) = a.sin_cos();
    v3(p.x * c + p.z * s, p.y, -p.x * s + p.z * c)
}
pub fn rot_z(p: V3, a: f32) -> V3 {
    let (s, c) = a.sin_cos();
    v3(p.x * c - p.y * s, p.x * s + p.y * c, p.z)
}

/// Memutar `p` mengelilingi sumbu satuan `axis` (rumus Rodrigues).
pub fn rot_axis(p: V3, axis: V3, a: f32) -> V3 {
    let (s, c) = a.sin_cos();
    p.mul(c).add(axis.cross(p).mul(s)).add(axis.mul(axis.dot(p) * (1.0 - c)))
}

/// Transform affine: tiga kolom basis + geseran.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine {
    pub x: V3,
    pub y: V3,
    pub z: V3,
    pub t: V3,
}

impl Affine {
    pub const IDENTITY: Affine = Affine { x: v3(1.0, 0.0, 0.0), y: v3(0.0, 1.0, 0.0), z: v3(0.0, 0.0, 1.0), t: V3::ZERO };

    /// Skala, lalu putar X, Y, Z, lalu geser.
    pub fn trs(pos: V3, rot: V3, scale: V3) -> Affine {
        let turn = |p: V3| rot_z(rot_y(rot_x(p, rot.x), rot.y), rot.z);
        Affine { x: turn(v3(scale.x, 0.0, 0.0)), y: turn(v3(0.0, scale.y, 0.0)), z: turn(v3(0.0, 0.0, scale.z)), t: pos }
    }
    pub fn linear(&self, p: V3) -> V3 {
        self.x.mul(p.x).add(self.y.mul(p.y)).add(self.z.mul(p.z))
    }
    pub fn apply(&self, p: V3) -> V3 {
        self.linear(p).add(self.t)
    }
    /// `self` setelah `inner`.
    pub fn mul(&self, inner: &Affine) -> Affine {
        Affine { x: self.linear(inner.x), y: self.linear(inner.y), z: self.linear(inner.z), t: self.apply(inner.t) }
    }
    pub fn det(&self) -> f32 {
        self.x.dot(self.y.cross(self.z))
    }
    pub fn inverse(&self) -> Affine {
        let d = self.det();
        if d.abs() < 1e-12 {
            return Affine::IDENTITY;
        }
        // Baris matriks kebalikan.
        let r0 = self.y.cross(self.z).mul(1.0 / d);
        let r1 = self.z.cross(self.x).mul(1.0 / d);
        let r2 = self.x.cross(self.y).mul(1.0 / d);
        let mut out = Affine { x: v3(r0.x, r1.x, r2.x), y: v3(r0.y, r1.y, r2.y), z: v3(r0.z, r1.z, r2.z), t: V3::ZERO };
        out.t = out.linear(self.t).mul(-1.0);
        out
    }
    /// Kebalikan dari `trs` (geseran miring diabaikan): (posisi, rotasi, skala).
    pub fn decompose(&self) -> (V3, V3, V3) {
        let mut scale = v3(self.x.len(), self.y.len(), self.z.len());
        if self.det() < 0.0 {
            scale.x = -scale.x;
        }
        let unit = |v: V3, s: f32| if s.abs() < 1e-9 { v } else { v.mul(1.0 / s) };
        let (x, y, z) = (unit(self.x, scale.x), unit(self.y, scale.y), unit(self.z, scale.z));
        let ry = (-x.z).clamp(-1.0, 1.0).asin();
        let rot = if x.z.abs() < 0.9999 { v3(y.z.atan2(z.z), ry, x.y.atan2(x.x)) } else { v3((-z.y).atan2(y.y), ry, 0.0) };
        (self.t, rot, scale)
    }
}

/// Memecah muka (boleh cekung) menjadi segitiga dengan cara "memotong telinga".
/// Hasil berupa nomor urut titik di dalam `points`.
pub fn triangulate(points: &[V3]) -> Vec<[usize; 3]> {
    let n = points.len();
    if n < 3 {
        return Vec::new();
    }
    if n == 3 {
        return vec![[0, 1, 2]];
    }
    let normal = newell(points);
    let inside = |p: V3, a: V3, b: V3, c: V3| {
        let side = |u: V3, v: V3| v.sub(u).cross(p.sub(u)).dot(normal);
        side(a, b) > 1e-9 && side(b, c) > 1e-9 && side(c, a) > 1e-9
    };
    let mut left: Vec<usize> = (0..n).collect();
    let mut out = Vec::new();
    while left.len() > 3 {
        let m = left.len();
        let ear = (0..m).find(|&i| {
            let (a, b, c) = (left[(i + m - 1) % m], left[i], left[(i + 1) % m]);
            points[b].sub(points[a]).cross(points[c].sub(points[b])).dot(normal) > 1e-9
                && !left.iter().any(|&k| k != a && k != b && k != c && inside(points[k], points[a], points[b], points[c]))
        });
        // Muka rusak (melilit): ambil saja titik pertama supaya tetap selesai.
        let i = ear.unwrap_or(0);
        out.push([left[(i + m - 1) % m], left[i], left[(i + 1) % m]]);
        left.remove(i);
    }
    out.push([left[0], left[1], left[2]]);
    out
}

/// Normal muka bersisi banyak (metode Newell).
pub fn newell(points: &[V3]) -> V3 {
    let mut n = V3::ZERO;
    for i in 0..points.len() {
        let (a, b) = (points[i], points[(i + 1) % points.len()]);
        n.x += (a.y - b.y) * (a.z + b.z);
        n.y += (a.z - b.z) * (a.x + b.x);
        n.z += (a.x - b.x) * (a.y + b.y);
    }
    n.norm()
}
