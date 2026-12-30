//! Ray tracer untuk tombol Render: lampu, bayangan, pantulan, tembus pandang.

use super::*;

pub const MAX_EMISSION: f32 = 20.0;

/// Pengaturan render satu proyek: latar, lantai, dan pendar.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Backdrop {
    /// false = langit bawaan, true = satu warna `color`.
    pub solid: bool,
    pub color: V3,
    pub floor: bool,
    /// Kekuatan pendar benda bercahaya (0 = mati).
    pub bloom: f32,
    /// Jumlah cuplikan motion blur pada video (0 = mati).
    pub blur: u8,
    /// Jari-jari lensa untuk depth of field (0 = mati).
    pub aperture: f32,
    /// Jarak fokus; 0 = otomatis ke benda di tengah gambar.
    pub focus: f32,
    /// Ketebalan kabut (0 = mati).
    pub fog: f32,
    /// Tinggi kabut lembah; 0 = kabut merata.
    pub mist: f32,
    /// Banyaknya awan (0 = langit bersih).
    pub clouds: f32,
    /// Lebatnya hujan (0 = tidak hujan).
    pub rain: f32,
    /// Warna kabut (World > Volume).
    pub fog_color: V3,
    /// Anisotropy kabut.
    pub fog_aniso: f32,
}

impl Default for Backdrop {
    fn default() -> Backdrop {
        Backdrop { solid: false, color: v3(0.02, 0.02, 0.06), floor: true, bloom: 1.0, blur: 0, aperture: 0.0, focus: 0.0, fog: 0.0, mist: 0.0, clouds: 0.0, rain: 0.0, fog_color: v3(1.0, 1.0, 1.0), fog_aniso: 0.0 }
    }
}

impl Backdrop {
    pub fn save(&self) -> String {
        let c = self.color;
        format!("bg {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {}\n", self.solid as u8, c.x, c.y, c.z, self.floor as u8, self.bloom, self.blur, self.aperture, self.focus, self.fog, self.mist, self.clouds, self.rain, self.fog_color.x, self.fog_color.y, self.fog_color.z, self.fog_aniso)
    }

    pub fn load(text: &str) -> Backdrop {
        let read = || {
            let line = text.lines().find_map(|l| l.strip_prefix("bg "))?;
            let n: Vec<f32> = line.split(' ').map(|v| v.parse().ok().filter(|v: &f32| v.is_finite())).collect::<Option<_>>()?;
            let unit = |k: usize| n.get(k).map(|v| v.clamp(0.0, 1.0));
            Some(Backdrop { solid: *n.first()? > 0.5, color: v3(unit(1)?, unit(2)?, unit(3)?), floor: *n.get(4)? > 0.5, bloom: n.get(5)?.clamp(0.0, 4.0), blur: n.get(6).map_or(0, |v| v.clamp(0.0, 16.0) as u8), aperture: n.get(7).map_or(0.0, |v| v.clamp(0.0, 1.0)), focus: n.get(8).map_or(0.0, |v| v.clamp(0.0, 1000.0)), fog: unit(9).unwrap_or(0.0), mist: n.get(10).map_or(0.0, |v| v.clamp(0.0, 10.0)), clouds: unit(11).unwrap_or(0.0), rain: unit(12).unwrap_or(0.0), fog_color: v3(unit(13).unwrap_or(1.0), unit(14).unwrap_or(1.0), unit(15).unwrap_or(1.0)), fog_aniso: n.get(16).map_or(0.0, |v| v.clamp(-0.9, 0.9)) })
        };
        read().unwrap_or_default()
    }
}

struct Tri {
    a: V3,
    e1: V3,
    e2: V3,
    n: [V3; 3],
    /// Posisi lokal (untuk pola node) dan UV tiap sudut.
    local: [V3; 3],
    uv: [Uv; 3],
    look: usize,
}

/// Tampilan permukaan satu objek.
struct Look {
    material: Material,
    texture: Option<std::sync::Arc<Texture>>,
    nodes: Option<NodeGraph>,
    water: f32,
    /// Warna alami: (generator, muka daun).
    nature: Option<(Nature, bool)>,
    /// Arah aliran air: sumbu Z objek.
    flow: V3,
}

/// Objek berisi kabut: bentuknya hanya batas, isinya yang terlihat.
struct Volume {
    faces: Vec<(V3, V3, V3)>,
    color: V3,
    density: f32,
    noise: f32,
    emission: f32,
    /// Kotak pembatas, untuk melunakkan tepi.
    lo: V3,
    hi: V3,
    aniso: f32,
    nodes: Option<NodeGraph>,
}

impl Volume {
    /// Posisi relatif terhadap kotak pembatas, -1..1 (untuk Gradient).
    fn local(&self, p: V3) -> V3 {
        let c = |v: f32, lo: f32, hi: f32| (v - (lo + hi) * 0.5) / ((hi - lo) * 0.5).max(1e-4);
        v3(c(p.x, self.lo.x, self.hi.x), c(p.y, self.lo.y, self.hi.y), c(p.z, self.lo.z, self.hi.z))
    }

    /// Potongan sinar (dari, sampai) yang berada di dalam volume.
    fn spans(&self, o: V3, d: V3, dist: f32) -> Vec<(f32, f32)> {
        // Uji kotak dulu: kebanyakan sinar tidak menyentuhnya.
        let (mut near, mut far) = (0.0f32, dist);
        for (o, d, lo, hi) in [(o.x, d.x, self.lo.x, self.hi.x), (o.y, d.y, self.lo.y, self.hi.y), (o.z, d.z, self.lo.z, self.hi.z)] {
            let inv = 1.0 / if d.abs() < 1e-9 { 1e-9 } else { d };
            let (a, b) = ((lo - o) * inv, (hi - o) * inv);
            (near, far) = (near.max(a.min(b)), far.min(a.max(b)));
        }
        if near > far {
            return Vec::new();
        }
        let mut cuts: Vec<f32> = self.faces.iter().filter_map(|f| ray_triangle(o, d, f.0, f.1, f.2)).collect();
        cuts.sort_by(f32::total_cmp);
        // Sinar yang mengenai tepi bersama terhitung dua kali.
        cuts.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
        // Jumlah ganjil: sinar mulai dari dalam.
        if cuts.len() % 2 == 1 {
            cuts.insert(0, 0.0);
        }
        cuts.chunks(2).filter_map(|p| (p[1].min(dist) > p[0]).then(|| (p[0], p[1].min(dist)))).collect()
    }
}

struct Node {
    lo: V3,
    hi: V3,
    start: usize,
    end: usize,
    kids: Option<(usize, usize)>,
}

fn build(tris: &mut [Tri], start: usize, nodes: &mut Vec<Node>) -> usize {
    let (mut lo, mut hi) = (v3(f32::MAX, f32::MAX, f32::MAX), v3(f32::MIN, f32::MIN, f32::MIN));
    for t in tris.iter() {
        for p in [t.a, t.a.add(t.e1), t.a.add(t.e2)] {
            for k in 0..3 {
                lo.set(k, lo.get(k).min(p.get(k)));
                hi.set(k, hi.get(k).max(p.get(k)));
            }
        }
    }
    let id = nodes.len();
    nodes.push(Node { lo, hi, start, end: start + tris.len(), kids: None });
    if tris.len() > 4 {
        // Belah di tempat yang membuat luas kotak x isi paling kecil (SAH),
        // agar adegan berisi benda besar dan kecil tetap cepat.
        const BINS: usize = 12;
        let mid = |t: &Tri, k: usize| t.a.get(k) + (t.e1.get(k) + t.e2.get(k)) / 3.0;
        let area = |lo: V3, hi: V3| {
            let d = hi.sub(lo);
            (d.x * d.y + d.y * d.z + d.z * d.x).max(0.0)
        };
        let empty = (v3(f32::MAX, f32::MAX, f32::MAX), v3(f32::MIN, f32::MIN, f32::MIN), 0usize);
        let join = |a: (V3, V3, usize), b: (V3, V3, usize)| (v3(a.0.x.min(b.0.x), a.0.y.min(b.0.y), a.0.z.min(b.0.z)), v3(a.1.x.max(b.1.x), a.1.y.max(b.1.y), a.1.z.max(b.1.z)), a.2 + b.2);
        let mut best: Option<(f32, usize, f32)> = None;
        for k in 0..3 {
            let (from, to) = tris.iter().fold((f32::MAX, f32::MIN), |a, t| (a.0.min(mid(t, k)), a.1.max(mid(t, k))));
            if to - from < 1e-6 {
                continue;
            }
            let mut bins = [empty; BINS];
            for t in tris.iter() {
                let i = (((mid(t, k) - from) / (to - from) * BINS as f32) as usize).min(BINS - 1);
                for p in [t.a, t.a.add(t.e1), t.a.add(t.e2)] {
                    bins[i] = join(bins[i], (p, p, 0));
                }
                bins[i].2 += 1;
            }
            for cut in 1..BINS {
                let left = bins[..cut].iter().fold(empty, |a, &b| join(a, b));
                let right = bins[cut..].iter().fold(empty, |a, &b| join(a, b));
                if left.2 == 0 || right.2 == 0 {
                    continue;
                }
                let cost = area(left.0, left.1) * left.2 as f32 + area(right.0, right.1) * right.2 as f32;
                if best.map_or(true, |b| cost < b.0) {
                    best = Some((cost, k, from + (to - from) * cut as f32 / BINS as f32));
                }
            }
        }
        let k = best.map_or(0, |b| b.1);
        tris.sort_by(|a, b| mid(a, k).total_cmp(&mid(b, k)));
        let mut half = best.map_or(0, |b| tris.partition_point(|t| mid(t, k) < b.2));
        if half == 0 || half >= tris.len() {
            half = tris.len() / 2;
        }
        let (left, right) = tris.split_at_mut(half);
        let l = build(left, start, nodes);
        let r = build(right, start + half, nodes);
        nodes[id].kids = Some((l, r));
    }
    id
}

pub struct Tracer {
    tris: Vec<Tri>,
    nodes: Vec<Node>,
    looks: Vec<Look>,
    volumes: Vec<Volume>,
    cam: Camera,
    lights: Vec<Source>,
    pub width: usize,
    pub height: usize,
    pub row: usize,
    /// RGBA
    pub pixels: Vec<u8>,
    /// Cahaya berlebih (di atas putih) tiap piksel, bahan untuk pendar.
    pub excess: Vec<f32>,
    pub backdrop: Backdrop,
    /// Waktu (detik) untuk awan, kabut, air, dan hujan.
    pub time: f32,
}

impl Tracer {
    pub fn new(objects: &[Object], cam: Camera, width: usize, height: usize) -> Tracer {
        let mut tris = Vec::new();
        let mut looks = Vec::new();
        let mut volumes = Vec::new();
        for o in objects.iter().filter(|o| o.visible) {
            let world: Vec<V3> = o.verts.iter().map(|&p| o.world(p)).collect();
            if o.volume > 0.0 {
                let mut faces = Vec::new();
                for f in &o.faces {
                    let w: Vec<V3> = f.iter().map(|&k| world[k]).collect();
                    for t in triangulate(&w) {
                        faces.push((w[t[0]], w[t[1]].sub(w[t[0]]), w[t[2]].sub(w[t[0]])));
                    }
                }
                let m = o.material;
                volumes.push(Volume { faces, color: m.rgb, density: o.volume, noise: o.volume_noise, emission: m.emission, aniso: o.volume_aniso, nodes: o.nodes.clone(), lo: world.iter().fold(v3(f32::MAX, f32::MAX, f32::MAX), |a, b| v3(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z))), hi: world.iter().fold(v3(f32::MIN, f32::MIN, f32::MIN), |a, b| v3(a.x.max(b.x), a.y.max(b.y), a.z.max(b.z))) });
                continue;
            }
            let normals = corner_normals(&world, &o.faces, o.shading);
            let mapped = o.has_uv();
            for (fi, (f, n)) in o.faces.iter().zip(normals).enumerate() {
                let w: Vec<V3> = f.iter().map(|&k| world[k]).collect();
                for t in triangulate(&w) {
                    let (e1, e2) = (w[t[1]].sub(w[t[0]]), w[t[2]].sub(w[t[0]]));
                    let uv = t.map(|k| if mapped { o.uv[fi][k] } else { [0.0; 2] });
                    tris.push(Tri { a: w[t[0]], e1, e2, n: t.map(|k| n[k]), local: t.map(|k| o.verts[f[k]]), uv, look: looks.len() + o.nature.is_some_and(|n| n.second(fi)) as usize });
                }
            }
            // Tanpa UV, tekstur gambar tidak bisa dipakai.
            let flow = o.world(v3(0.0, 0.0, 1.0)).sub(o.world(V3::ZERO));
            // Objek alam punya tampilan kedua untuk daunnya.
            for second in 0..if o.nature.is_some() { 2 } else { 1 } {
                looks.push(Look { material: o.material, texture: o.texture.clone().filter(|_| mapped), nodes: o.nodes.clone(), water: o.water, nature: o.nature.map(|n| (n, second == 1)), flow });
            }
        }
        let mut nodes = Vec::new();
        if !tris.is_empty() {
            build(&mut tris, 0, &mut nodes);
        }
        Tracer { tris, nodes, looks, volumes, cam, lights: sources(objects), width, height, row: 0, pixels: vec![0; width * height * 4], excess: vec![0.0; width * height * 3], backdrop: Backdrop::default(), time: objects.first().map_or(0.0, |o| o.now / 24.0) }
    }

    fn hit(&self, o: V3, d: V3) -> Option<(f32, usize)> {
        self.hit_within(o, d, f32::MAX)
    }

    fn hit_within(&self, o: V3, d: V3, limit: f32) -> Option<(f32, usize)> {
        let mut best: Option<(f32, usize)> = None;
        let mut stack = vec![0usize];
        let inv = v3(1.0 / d.x, 1.0 / d.y, 1.0 / d.z);
        while let Some(id) = stack.pop() {
            let Some(node) = self.nodes.get(id) else { continue };
            let (mut near, mut far) = (0.0f32, best.map_or(limit, |b| b.0));
            for k in 0..3 {
                let a = (node.lo.get(k) - o.get(k)) * inv.get(k);
                let b = (node.hi.get(k) - o.get(k)) * inv.get(k);
                near = near.max(a.min(b));
                far = far.min(a.max(b));
            }
            if near > far {
                continue;
            }
            if let Some((l, r)) = node.kids {
                // Anak yang lebih dekat diperiksa lebih dulu (keluar tumpukan dulu).
                let along = |i: usize| self.nodes.get(i).map_or(0.0, |n| n.lo.add(n.hi).dot(d));
                let (near_kid, far_kid) = if along(l) < along(r) { (l, r) } else { (r, l) };
                stack.push(far_kid);
                stack.push(near_kid);
                continue;
            }
            for i in node.start..node.end {
                let t = &self.tris[i];
                if let Some(dist) = ray_triangle(o, d, t.a, t.e1, t.e2) {
                    if dist < best.map_or(limit, |b| b.0) {
                        best = Some((dist, i));
                    }
                }
            }
        }
        best
    }

    /// Bayangan lampu Area: rata-rata beberapa sinar ke permukaan lampu.
    fn soft_light(&self, o: V3, dir: V3, far: f32, size: f32) -> f32 {
        if size <= 0.0 {
            return self.light_left(o, dir, far);
        }
        let side = dir.cross(if dir.y.abs() < 0.9 { v3(0.0, 1.0, 0.0) } else { v3(1.0, 0.0, 0.0) }).norm();
        let up = side.cross(dir);
        const SAMPLES: usize = 8;
        let mut sum = 0.0;
        for k in 0..SAMPLES {
            // Titik tersebar spiral pada cakram selebar lampu.
            let r = ((k as f32 + 0.5) / SAMPLES as f32).sqrt() * size * 0.5;
            let a = k as f32 * 2.399_963;
            let to = dir.mul(far).add(side.mul(a.cos() * r)).add(up.mul(a.sin() * r));
            let d = to.len();
            sum += self.light_left(o, to.mul(1.0 / d.max(1e-6)), d);
        }
        sum / SAMPLES as f32
    }

    /// Porsi cahaya yang sampai dari `o` ke arah `d`; benda tembus pandang meneruskan sebagian.
    fn light_left(&self, mut o: V3, d: V3, mut dist: f32) -> f32 {
        // Volume ikut membuat bayangan.
        let mut left = 1.0;
        for vol in &self.volumes {
            for (from, to) in vol.spans(o, d, dist) {
                left *= (-self.depth(vol, o, d, from, to, 4)).exp();
            }
        }
        for _ in 0..6 {
            let Some((t, i)) = self.hit_within(o, d, dist) else { return left };
            let t_hit = &self.tris[i];
            left *= 1.0 - self.surface(t_hit, o.add(d.mul(t))).alpha;
            if left < 0.02 {
                break;
            }
            o = o.add(d.mul(t + 2e-3));
            dist -= t;
        }
        0.0
    }

    /// Koordinat barisentrik titik `p` pada segitiga.
    fn weights(t: &Tri, p: V3) -> [f32; 3] {
        let v = p.sub(t.a);
        let (d11, d12, d22) = (t.e1.dot(t.e1), t.e1.dot(t.e2), t.e2.dot(t.e2));
        let (p1, p2) = (v.dot(t.e1), v.dot(t.e2));
        let det = (d11 * d22 - d12 * d12).max(1e-12);
        let (b, c) = ((d22 * p1 - d12 * p2) / det, (d11 * p2 - d12 * p1) / det);
        [1.0 - b - c, b, c]
    }

    fn normal_at(t: &Tri, p: V3) -> V3 {
        let [a, b, c] = Tracer::weights(t, p);
        t.n[0].mul(a).add(t.n[1].mul(b)).add(t.n[2].mul(c)).norm()
    }

    /// Material di titik `p`, termasuk tekstur dan node.
    fn surface(&self, t: &Tri, p: V3) -> Material {
        let look = &self.looks[t.look];
        if let Some((n, second)) = &look.nature {
            let w = Tracer::weights(t, p);
            let local = (0..3).fold(V3::ZERO, |a, i| a.add(t.local[i].mul(w[i])));
            let up = t.e1.cross(t.e2).norm().y.abs();
            // Nomor muka asli tidak disimpan per segitiga; posisinya cukup sebagai pembeda.
            let face = if *second { n.split + ((t.a.x * 53.0 + t.a.z * 91.0 + t.a.y * 37.0).abs() as usize) % (n.total - n.split).max(1) } else { 0 };
            return Material { rgb: nature::color(n, look.material.rgb, face, local, up), ..look.material };
        }
        if look.nodes.is_none() && look.texture.is_none() {
            return look.material;
        }
        let w = Tracer::weights(t, p);
        let uv = [0, 1].map(|k| (0..3).map(|i| t.uv[i][k] * w[i]).sum());
        let local = (0..3).fold(V3::ZERO, |a, i| a.add(t.local[i].mul(w[i])));
        let image = look.texture.as_deref();
        match &look.nodes {
            Some(g) => g.material(look.material, uv, local, image),
            None => Material { rgb: image.map_or(look.material.rgb, |t| t.sample(uv)), ..look.material },
        }
    }

    fn trace(&self, o: V3, d: V3, bounces: u8, layers: u8) -> V3 {
        let tri = self.hit(o, d);
        // Lantai di y = 0.
        let floor = if self.backdrop.floor && d.y < -1e-4 && o.y > 0.0 { Some(-o.y / d.y) } else { None };
        let floor = floor.filter(|&f| f < 60.0 && tri.map_or(true, |t| f < t.0 - 1e-3));
        let mut water = None;
        let (dist, n, face, material) = if let Some(f) = floor {
            let p = o.add(d.mul(f));
            let dark = (p.x.floor() as i32 + p.z.floor() as i32).rem_euclid(2) == 0;
            let g = if dark { 0.35 } else { 0.45 };
            let up = v3(0.0, 1.0, 0.0);
            (f, up, up, Material { rgb: v3(g, g, g), metallic: 0.0, roughness: 0.7, alpha: 1.0, emission: 0.0 })
        } else if let Some((t, i)) = tri {
            let tri = &self.tris[i];
            let p = o.add(d.mul(t));
            let look = &self.looks[tri.look];
            if look.water > 0.0 {
                water = Some((look.water, look.flow));
            }
            (t, Tracer::normal_at(tri, p), tri.e1.cross(tri.e2).norm(), self.surface(tri, p))
        } else {
            return self.air(self.sky(d), o, d, f32::MAX);
        };
        // Arahkan normal ke sisi datangnya sinar.
        let side = if face.dot(d) > 0.0 { -1.0 } else { 1.0 };
        let (mut n, face) = (n.mul(side), face.mul(side));
        let p = o.add(d.mul(dist));
        // Riak hanya pada sisi air yang menghadap atas.
        let water = water.filter(|_| face.y > 0.7);
        if let Some((_, flow)) = water {
            // Di atas 1 = arus deras: riak lebih cepat.
            let fast = water.map_or(0.0, |w| (w.0 - 1.0).max(0.0));
            n = atmosphere::ripple(p, flow, self.time * (1.0 + 2.5 * fast), (self.backdrop.rain + fast * 0.35).min(1.0));
        }
        let out = p.add(face.mul(2e-3));
        let mut c = shade(&material, n, d.mul(-1.0), p, &self.lights, |dir, far, size| self.soft_light(out, dir, far, size));
        // Latar gelap: cahaya sekitar ikut meredup.
        if self.backdrop.solid {
            let b = self.backdrop.color;
            let ambient = (b.x.max(b.y).max(b.z) * 1.5).clamp(0.15, 1.0);
            c = c.sub(material.rgb.mul((0.25 - 0.1 * material.metallic) * (1.0 - ambient)));
        }
        if bounces > 0 {
            let m = &material;
            let mut strength = (m.metallic * 0.9 + 0.1 * (1.0 - m.metallic)) * (1.0 - m.roughness * 0.8);
            if let Some((amount, _)) = water {
                // Air memantul makin kuat bila dilihat mendatar.
                let graze = (1.0 - (-d.dot(n)).clamp(0.0, 1.0)).powi(4);
                strength = strength.max(amount * (0.25 + 0.7 * graze));
            }
            if strength > 0.02 {
                let tint = v3(1.0, 1.0, 1.0).mul(1.0 - m.metallic).add(m.rgb.mul(m.metallic));
                let mut r = d.sub(n.mul(2.0 * d.dot(n))).norm();
                if water.is_some() {
                    r = v3(r.x, r.y.abs(), r.z);
                }
                c = c.mul(1.0 - strength).add(times(self.trace(out, r, bounces - 1, 0), tint).mul(strength));
            }
        }
        if let Some((amount, flow)) = water.filter(|w| w.0 > 1.0) {
            let foam = self.foam(out, flow, amount - 1.0);
            let light = if self.backdrop.solid { (self.backdrop.color.x.max(self.backdrop.color.z) * 2.2).clamp(0.25, 0.9) } else { 0.92 };
            c = c.mul(1.0 - foam).add(v3(0.86, 0.92, 0.97).mul(light * foam));
        }
        if material.alpha < 1.0 {
            let behind = if layers > 0 { self.trace(p.sub(face.mul(2e-3)), d, bounces, layers - 1) } else { c };
            c = c.mul(material.alpha).add(behind.mul(1.0 - material.alpha));
        }
        self.air(c, o, d, dist)
    }

    /// Buih air deras: garis-garis yang hanyut, dan putih di sekitar batu.
    fn foam(&self, p: V3, flow: V3, fast: f32) -> f32 {
        let flow = v3(flow.x, 0.0, flow.z).norm();
        let across = v3(-flow.z, 0.0, flow.x);
        let (u, v) = (p.dot(flow), p.dot(across));
        let t = self.time * (1.0 + 2.5 * fast);
        let n = atmosphere::noise(u * 1.3 - t * 2.6, v * 4.5) * 0.65 + atmosphere::noise(u * 5.0 - t * 7.0, v * 11.0) * 0.35;
        let streak = ((n - 0.58) * 4.0).clamp(0.0, 1.0);
        // Benda di dekat permukaan (paling kuat di sisi hulu dan hilir).
        let mut near = 0.0f32;
        for (dir, reach) in [(flow, 0.7), (flow.mul(-1.0), 0.45), (across, 0.3), (across.mul(-1.0), 0.3)] {
            if let Some((t, _)) = self.hit_within(p, dir, reach) {
                near = near.max(1.0 - t / reach);
            }
        }
        let rush = (near.max(0.0) * (0.45 + 1.1 * n)).clamp(0.0, 1.0);
        (fast * (streak * 0.75).max(rush)).clamp(0.0, 0.95)
    }

    fn sky(&self, d: V3) -> V3 {
        let b = &self.backdrop;
        let sky = if b.solid {
            b.color
        } else {
            let k = d.y.clamp(0.0, 1.0);
            v3(0.75, 0.82, 0.92).mul(1.0 - k).add(v3(0.25, 0.4, 0.7).mul(k))
        };
        atmosphere::clouds(sky, d, b.clouds, b.solid, self.time)
    }

    /// Kabut antara mata sinar dan benda sejauh `dist`.
    fn air(&self, c: V3, o: V3, d: V3, dist: f32) -> V3 {
        let b = &self.backdrop;
        let tint = if b.solid { b.color.mul(1.6).add(v3(0.07, 0.085, 0.11)) } else { v3(0.74, 0.78, 0.84) };
        let tint = times(tint, b.fog_color);
        let c = atmosphere::fog(c, o, d, dist, b.fog, b.mist, tint, b.fog_aniso, &self.lights, self.time);
        self.filled(c, o, d, dist)
    }

    /// Ketebalan optik volume sepanjang potongan sinar.
    fn depth(&self, vol: &Volume, o: V3, d: V3, from: f32, to: f32, steps: usize) -> f32 {
        let step = (to - from) / steps as f32;
        (0..steps).map(|k| step * self.density(vol, o.add(d.mul(from + step * (k as f32 + 0.5))))).sum()
    }

    /// Density di satu titik; sambungan node menggantikan nilai slider.
    fn density(&self, vol: &Volume, p: V3) -> f32 {
        let linked = vol.nodes.as_ref().and_then(|g| g.volume_input(1, p, vol.local(p)));
        let base = linked.map_or(vol.density, |v| ((v.x + v.y + v.z) / 3.0).max(0.0));
        if vol.noise > 0.0 {
            base * (1.0 - vol.noise + vol.noise * atmosphere::wisp(p, self.time))
        } else {
            base
        }
    }

    /// Objek volume di antara mata sinar dan benda sejauh `dist`.
    fn filled(&self, mut c: V3, o: V3, d: V3, dist: f32) -> V3 {
        // (awal, porsi yang tembus, warna kabut)
        let mut parts: Vec<(f32, f32, V3)> = Vec::new();
        for vol in &self.volumes {
            for (from, to) in vol.spans(o, d, dist) {
                let through = (-self.depth(vol, o, d, from, to, 12)).exp();
                if through > 0.995 {
                    continue;
                }
                let mid = o.add(d.mul((from + to) * 0.5));
                let value = |slot: usize| vol.nodes.as_ref().and_then(|g| g.volume_input(slot, mid, vol.local(mid)));
                let number = |slot: usize, v: f32| value(slot).map_or(v, |c| (c.x + c.y + c.z) / 3.0);
                let color = value(0).unwrap_or(vol.color);
                let aniso = number(2, vol.aniso);
                let mut light = if self.backdrop.solid { self.backdrop.color.mul(1.5).add(v3(0.06, 0.07, 0.09)) } else { v3(0.45, 0.48, 0.54) };
                for l in &self.lights {
                    let (to_light, shine, far) = l.at(mid);
                    let reach = self.light_left(mid, to_light, far);
                    let toward = atmosphere::phase(to_light.dot(d), aniso);
                    light = light.add(shine.mul(reach * toward * if l.sun { 0.45 } else { 0.7 }));
                }
                let glow = number(3, vol.emission);
                parts.push((from, through, times(color, light).add(color.mul(glow))));
            }
        }
        // Dari yang terjauh.
        parts.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, through, color) in parts {
            c = c.mul(through).add(color.mul(1.0 - through));
        }
        c
    }

    fn sample(&self, x: f32, y: f32) -> V3 {
        let (origin, dir) = self.cam.ray(x, y, self.width as f32, self.height as f32);
        self.trace(origin, dir, 2, 6)
    }

    /// Menghitung satu baris gambar.
    /// Jarak fokus: yang diatur, atau benda di tengah gambar.
    fn focus_distance(&self) -> f32 {
        if self.backdrop.focus > 0.0 {
            return self.backdrop.focus;
        }
        let (o, d) = self.cam.ray(self.width as f32 / 2.0, self.height as f32 / 2.0, self.width as f32, self.height as f32);
        self.hit(o, d).map_or(self.cam.dist, |h| h.0 * d.dot(self.cam.forward()))
    }

    /// Satu piksel dengan lensa berlubang lebar: yang di luar jarak fokus menjadi kabur.
    fn lens(&self, x: f32, y: f32, focus: f32) -> (V3, V3) {
        const SAMPLES: usize = 16;
        let (right, up, forward) = (self.cam.right(), self.cam.up(), self.cam.forward());
        let (mut sum, mut over) = (V3::ZERO, V3::ZERO);
        for k in 0..SAMPLES {
            // Titik tersebar merata di lingkaran lensa (spiral sudut emas).
            let r = ((k as f32 + 0.5) / SAMPLES as f32).sqrt() * self.backdrop.aperture;
            let (s, c) = (k as f32 * 2.399_963).sin_cos();
            let (jx, jy) = (0.25 + 0.5 * (k % 2) as f32, 0.25 + 0.5 * (k / 2 % 2) as f32);
            let (origin, dir) = self.cam.ray(x + jx, y + jy, self.width as f32, self.height as f32);
            let point = origin.add(dir.mul(focus / dir.dot(forward).max(0.1)));
            let from = origin.add(right.mul(c * r)).add(up.mul(s * r));
            let got = self.trace(from, point.sub(from).norm(), 2, 6);
            let extra = |v: f32| (v - 1.0).clamp(0.0, 8.0);
            sum = sum.add(got);
            over = over.add(v3(extra(got.x), extra(got.y), extra(got.z)));
        }
        let share = 1.0 / SAMPLES as f32;
        (sum.mul(share), over.mul(share))
    }

    /// Menghitung satu baris gambar.
    pub fn render_row(&mut self) {
        if self.row >= self.height {
            return;
        }
        let y = self.row;
        let focus = (self.backdrop.aperture > 0.0 && !self.cam.ortho).then(|| self.focus_distance());
        for x in 0..self.width {
            let (fx, fy) = (x as f32, y as f32);
            let (c, glow) = match focus {
                Some(f) => self.lens(fx, fy, f),
                None => {
                    let mut got = vec![self.sample(fx + 0.25, fy + 0.25), self.sample(fx + 0.75, fy + 0.75)];
                    let apart = |a: V3, b: V3| {
                        let c = |x: f32| x.min(1.0);
                        (c(a.x) - c(b.x)).abs().max((c(a.y) - c(b.y)).abs()).max((c(a.z) - c(b.z)).abs())
                    };
                    // Di tepi benda: tambah dua cuplikan agar tidak bergerigi.
                    let left = (x > 0).then(|| {
                        let i = (y * self.width + x - 1) * 4;
                        v3(self.pixels[i] as f32, self.pixels[i + 1] as f32, self.pixels[i + 2] as f32).mul(1.0 / 255.0)
                    });
                    let mean = got[0].add(got[1]).mul(0.5);
                    if apart(got[0], got[1]) > 0.06 || left.is_some_and(|l| apart(mean, l) > 0.1) {
                        got.push(self.sample(fx + 0.75, fy + 0.25));
                        got.push(self.sample(fx + 0.25, fy + 0.75));
                    }
                    let e = |x: f32| (x - 1.0).clamp(0.0, 8.0);
                    let share = 1.0 / got.len() as f32;
                    let sum = got.iter().fold(V3::ZERO, |s, &v| s.add(v));
                    let over = got.iter().fold(V3::ZERO, |s, &v| s.add(v3(e(v.x), e(v.y), e(v.z))));
                    (sum.mul(share), over.mul(share))
                }
            };
            let drop = atmosphere::rain_streak(fx, fy, self.height as f32, self.backdrop.rain, self.time);
            let shine = if self.backdrop.solid { v3(0.55, 0.62, 0.75) } else { v3(0.95, 0.97, 1.0) };
            let c = c.mul(1.0 - drop).add(shine.mul(drop));
            for k in 0..3 {
                self.excess[(y * self.width + x) * 3 + k] = glow.get(k);
            }
            let i = (y * self.width + x) * 4;
            let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u8;
            self.pixels[i..i + 4].copy_from_slice(&[byte(c.x), byte(c.y), byte(c.z), 255]);
        }
        self.row += 1;
    }
}
