//! Material, lampu, smooth shading, dan objek kamera.

use super::*;

pub const PALETTE: [(f32, f32, f32); 8] = [
    (0.75, 0.75, 0.78),
    (0.90, 0.30, 0.30),
    (0.95, 0.60, 0.20),
    (0.90, 0.85, 0.30),
    (0.35, 0.75, 0.40),
    (0.30, 0.70, 0.85),
    (0.40, 0.45, 0.90),
    (0.75, 0.40, 0.85),
];

pub fn palette(n: usize) -> V3 {
    let c = PALETTE[n % PALETTE.len()];
    v3(c.0, c.1, c.2)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Material {
    /// Warna dasar; pada lampu = warna cahaya.
    pub rgb: V3,
    pub metallic: f32,
    pub roughness: f32,
    pub alpha: f32,
    /// Kekuatan menyala sendiri (warna = `rgb`); di atas 1 memberi pendar.
    pub emission: f32,
}

impl Default for Material {
    fn default() -> Material {
        Material { rgb: palette(0), metallic: 0.0, roughness: 0.6, alpha: 1.0, emission: 0.0 }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Shading {
    Flat,
    Smooth,
    /// Halus, tetapi sudut tajam (di atas 35 derajat) tetap tegas.
    Auto,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Light {
    pub sun: bool,
    pub power: f32,
    /// Sudut kerucut Spot dalam derajat (0 = bukan Spot).
    pub spot: f32,
    /// Lebar lampu Area (0 = titik, bayangan tajam).
    pub size: f32,
}

impl Object {
    pub fn new_light(sun: bool) -> Object {
        let mut o = Object::empty(if sun { "Matahari" } else { "Lampu" });
        o.light = Some(Light { sun, power: if sun { 1.0 } else { 5.0 }, spot: 0.0, size: 0.0 });
        o.material.rgb = v3(1.0, 1.0, 1.0);
        if sun {
            o.rot = v3(0.6, 0.0, -0.45);
        }
        o
    }

    pub fn new_camera() -> Object {
        let mut o = Object::empty("Kamera");
        o.camera = Some(43.0);
        o
    }

    /// False untuk lampu dan kamera.
    pub fn is_mesh(&self) -> bool {
        self.light.is_none() && self.camera.is_none() && self.armature.is_none() && self.wind.is_none()
    }

    /// Force Field angin; sumbu Z objek adalah arah tiupan.
    pub fn new_wind() -> Object {
        let mut o = Object::empty("Angin");
        o.wind = Some(1.0);
        o.rot = v3(0.0, std::f32::consts::FRAC_PI_2, 0.0);
        o
    }
}

/// Lampu dalam koordinat dunia.
#[derive(Clone, Copy)]
pub struct Source {
    pub sun: bool,
    pub pos: V3,
    /// Arah menuju matahari; untuk Spot, kebalikan arah sorot.
    pub dir: V3,
    pub color: V3,
    /// Cosinus setengah sudut kerucut (-2 = menyebar ke segala arah).
    pub cone: f32,
    pub size: f32,
}

impl Source {
    /// (arah ke lampu, kuat cahaya, jarak) dilihat dari titik `p`.
    pub fn at(&self, p: V3) -> (V3, V3, f32) {
        if self.sun {
            return (self.dir, self.color, f32::MAX);
        }
        let to = self.pos.sub(p);
        let d = to.len();
        let mut color = self.color.mul(1.0 / (d * d).max(1.0));
        if self.cone > -1.5 {
            // Tepi kerucut dilunakkan seperti Blend pada Blender.
            let inner = self.cone + (1.0 - self.cone) * 0.15;
            let t = ((to.norm().dot(self.dir) - self.cone) / (inner - self.cone).max(1e-4)).clamp(0.0, 1.0);
            color = color.mul(t * t * (3.0 - 2.0 * t));
        }
        (to.norm(), color, d)
    }
}

/// Semua lampu yang terlihat. Bila adegan tidak punya lampu, dipakai cahaya bawaan.
pub fn sources(objects: &[Object]) -> Vec<Source> {
    if objects.iter().all(|o| o.light.is_none()) {
        return vec![Source { sun: true, pos: V3::ZERO, dir: v3(0.4, 0.8, 0.45).norm(), color: v3(0.75, 0.75, 0.75), cone: -2.0, size: 0.0 }];
    }
    objects
        .iter()
        .filter(|o| o.visible)
        .filter_map(|o| {
            let l = o.light?;
            let xf = o.xf();
            Some(Source { sun: l.sun, pos: xf.t, dir: xf.linear(v3(0.0, 1.0, 0.0)).norm(), color: o.material.rgb.mul(l.power), cone: if !l.sun && l.spot > 0.0 { (l.spot.to_radians() * 0.5).cos() } else { -2.0 }, size: if l.sun { 0.0 } else { l.size } })
        })
        .collect()
}

pub fn times(a: V3, b: V3) -> V3 {
    v3(a.x * b.x, a.y * b.y, a.z * b.z)
}

/// Warna titik permukaan. `n` normal, `view` arah ke mata, `shadow` = porsi
/// cahaya yang sampai (0..1) untuk (arah, jarak).
pub fn shade(m: &Material, n: V3, view: V3, p: V3, lights: &[Source], shadow: impl Fn(V3, f32, f32) -> f32) -> V3 {
    let n = if n.dot(view) < 0.0 { n.mul(-1.0) } else { n };
    let mut out = m.rgb.mul(0.25 - 0.1 * m.metallic);
    let f0 = v3(0.04, 0.04, 0.04).mul(1.0 - m.metallic).add(m.rgb.mul(m.metallic));
    let power = (2.0 / (m.roughness * m.roughness).max(0.004)).min(500.0);
    for light in lights {
        let (dir, color, dist) = light.at(p);
        let facing = n.dot(dir);
        // Lampu yang terlalu lemah di titik ini dilewati, agar render cepat.
        if facing <= 0.0 || color.x.max(color.y).max(color.z) * facing < 0.02 {
            continue;
        }
        let seen = shadow(dir, dist, light.size);
        if seen <= 0.0 {
            continue;
        }
        let shine = n.dot(dir.add(view).norm()).max(0.0).powf(power) * ((power + 2.0) / 8.0).min(12.0);
        let surface = m.rgb.mul(1.0 - m.metallic).add(f0.mul(shine));
        out = out.add(times(surface, color).mul(facing * seen));
    }
    out.add(m.rgb.mul(m.emission))
}

/// Normal tiap sudut muka, sesuai jenis shading.
pub fn corner_normals(verts: &[V3], faces: &[Vec<usize>], shading: Shading) -> Vec<Vec<V3>> {
    let flat: Vec<V3> = faces
        .iter()
        .map(|f| {
            let pts: Vec<V3> = f.iter().map(|&k| verts[k]).collect();
            newell(&pts)
        })
        .collect();
    let mut around: Vec<Vec<usize>> = vec![Vec::new(); verts.len()];
    if shading != Shading::Flat {
        for (fi, f) in faces.iter().enumerate() {
            for &v in f {
                around[v].push(fi);
            }
        }
    }
    let limit = if shading == Shading::Auto { 35f32.to_radians().cos() } else { -2.0 };
    faces
        .iter()
        .enumerate()
        .map(|(fi, f)| {
            f.iter()
                .map(|&v| {
                    if shading == Shading::Flat {
                        return flat[fi];
                    }
                    let sum = around[v].iter().filter(|&&g| flat[g].dot(flat[fi]) > limit).fold(V3::ZERO, |a, &g| a.add(flat[g]));
                    sum.norm()
                })
                .collect()
        })
        .collect()
}

/// Sudut pandang viewport/render dari sebuah objek kamera (melihat ke -Z lokal).
pub fn camera_view(o: &Object) -> Camera {
    let xf = o.xf();
    let f = xf.linear(v3(0.0, 0.0, -1.0)).norm();
    let dist = 10.0;
    Camera {
        yaw: (-f.x).atan2(-f.z),
        pitch: (-f.y).clamp(-1.0, 1.0).asin(),
        dist,
        target: xf.t.add(f.mul(dist)),
        ortho: false,
        zoom: o.camera.unwrap_or(43.0) / 36.0,
    }
}

/// Menaruh objek kamera tepat di sudut pandang `view`.
pub fn aim_camera(o: &mut Object, view: &Camera) {
    let world = Affine::trs(view.eye(), v3(-view.pitch, view.yaw, 0.0), v3(1.0, 1.0, 1.0));
    let (pos, rot, scale) = o.parent_xf.inverse().mul(&world).decompose();
    (o.pos, o.rot, o.scale) = (pos, rot, scale);
    o.camera = Some(view.zoom * 36.0);
}
