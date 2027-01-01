//! Logika 3D murni (tanpa library), bisa diuji dengan `cargo test`.

use std::collections::BTreeSet;
use std::sync::Arc;

mod anim;
mod boolean;
mod comp;
mod fluid;
mod sdf;
mod whitewater;
mod formats;
mod project;
mod geo;
mod material;
mod math;
mod modifier;
mod multires;
mod nodes;
mod ops;
mod remesh;
pub mod atmosphere;
pub mod nature;
pub use nature::{Nature, NatureKind, NATURE_KINDS};
mod render;
mod rig;
mod sculpt;
mod shapes;
mod sim;
mod texture;
mod templates;
mod transform;
mod uv;
mod mp4;
mod video;
mod motion;
pub mod mcp;

pub use anim::*;
pub use comp::*;
pub use formats::*;
pub use project::*;
pub use geo::*;
pub use sim::*;
pub use material::*;
pub use math::*;
pub use modifier::*;
pub use multires::*;
pub use nodes::*;
pub use ops::*;
pub use render::*;
pub use sculpt::*;
pub use shapes::*;
pub use texture::*;
pub use templates::*;
pub use transform::*;
pub use rig::*;
pub use uv::*;
pub use mp4::*;
pub use video::*;
pub use motion::*;

#[derive(Clone, Copy, PartialEq)]
pub enum Shape {
    Torus,
    Cube,
    Plane,
    Cylinder,
    Cone,
    Sphere,
}

/// Muka disimpan berlawanan arah jarum jam bila dilihat dari luar.
#[derive(Clone)]
pub struct Object {
    pub verts: Vec<V3>,
    pub faces: Vec<Vec<usize>>,
    pub pos: V3,
    pub rot: V3,
    pub scale: V3,
    pub name: String,
    pub material: Material,
    pub shading: Shading,
    pub light: Option<Light>,
    /// Panjang fokus (mm) bila objek ini kamera.
    pub camera: Option<f32>,
    pub visible: bool,
    /// (frame, [posisi, rotasi, skala]), urut menurut frame.
    pub keys: Vec<(u32, [V3; 3], Ease)>,
    /// Key warna, emisi, lampu, dan lensa.
    pub look_keys: Vec<(u32, Look9, Ease)>,
    pub armature: Option<Armature>,
    pub skin: Option<Skin>,
    pub shapes: Vec<ShapeKey>,
    /// Shape key yang sedang diedit (lihat `edit_shape`).
    pub editing_shape: Option<usize>,
    pub constraints: Vec<Constraint>,
    /// Tidak disimpan: abaikan shape key dan tulang saat menampilkan.
    pub rest: bool,
    /// Ikut jatuh saat fisika dijalankan.
    pub phys: Phys,
    /// Graf Geometry Nodes.
    pub geo: Option<NodeGraph>,
    pub grease: Option<Grease>,
    /// Nomor unik, dipakai oleh induk dan modifier Boolean.
    pub id: u32,
    /// Frame yang sedang ditampilkan (diisi `animate`).
    pub now: f32,
    /// Kuat goyangan angin (0 = diam).
    pub sway: f32,
    /// Permukaan air beriak (0 = bukan air).
    pub water: f32,
    /// Density volume (0 = permukaan biasa), seperti Principled Volume.
    pub volume: f32,
    /// Gumpalan acak di dalam volume (0 = rata).
    pub volume_noise: f32,
    /// Anisotropy volume: positif = hamburan ke depan.
    pub volume_aniso: f32,
    /// Force Field angin: kekuatan; arahnya sumbu Z objek.
    pub wind: Option<f32>,
    /// Jenis Force Field (lihat `FIELD_KINDS`); dipakai bila `wind` ada.
    pub field: u8,
    /// Generator alam (pohon, batu, tanah, rumput).
    pub nature: Option<Nature>,
    pub drivers: Vec<Driver>,
    pub parent: Option<u32>,
    /// Kebalikan transform induk saat dipasang, supaya anak tidak melompat.
    pub parent_inv: Affine,
    /// Hasil `update_parents`: transform dari induk.
    pub parent_xf: Affine,
    pub modifiers: Vec<Modifier>,
    /// Bila ada, `verts` adalah titik kontrol kurva.
    pub curve: Option<Curve>,
    /// Bila ada, mesh dibuat dari tulisan ini.
    pub text: Option<Text>,
    /// Mask pahat per titik; diabaikan bila panjangnya tidak cocok.
    pub mask: Vec<f32>,
    /// Rusuk tempat UV dipotong (Mark Seam).
    pub seams: std::collections::BTreeSet<(usize, usize)>,
    /// Multiresolution: mesh dasar dan pahatan tiap level.
    pub multires: Option<Multires>,
    /// Koordinat tekstur per sudut muka; diabaikan bila tidak cocok dengan muka.
    pub uv: Vec<Vec<Uv>>,
    /// Dibagi antar salinan undo; disalin hanya saat diubah.
    pub texture: Option<Arc<Texture>>,
    pub nodes: Option<NodeGraph>,
}

const SEG: usize = 32;
const RINGS: usize = 16;

impl Object {
    pub fn new(shape: Shape) -> Object {
        let mut verts = Vec::new();
        let mut faces: Vec<Vec<usize>> = Vec::new();
        let tau = std::f32::consts::TAU;
        let ring = |y: f32, r: f32, i: usize| {
            let a = i as f32 / SEG as f32 * tau;
            v3(a.cos() * r, y, -a.sin() * r)
        };
        let name = match shape {
            Shape::Cube => "Kubus",
            Shape::Plane => "Bidang",
            Shape::Cylinder => "Silinder",
            Shape::Cone => "Kerucut",
            Shape::Sphere => "Bola",
            Shape::Torus => "Donat",
        }
        .to_string();
        match shape {
            Shape::Torus => {
                const SIDE: usize = 16;
                for i in 0..SEG {
                    let a = i as f32 / SEG as f32 * tau;
                    for j in 0..SIDE {
                        let b = j as f32 / SIDE as f32 * tau;
                        let r = 1.0 + 0.35 * b.cos();
                        verts.push(v3(a.cos() * r, 0.35 * b.sin(), -a.sin() * r));
                    }
                }
                for i in 0..SEG {
                    for j in 0..SIDE {
                        let (k, l) = ((i + 1) % SEG, (j + 1) % SIDE);
                        faces.push(vec![i * SIDE + j, k * SIDE + j, k * SIDE + l, i * SIDE + l]);
                    }
                }
            }
            Shape::Cube => {
                for i in 0..8 {
                    let s = |bit: usize| if i & bit != 0 { 1.0 } else { -1.0 };
                    verts.push(v3(s(1), s(2), s(4)));
                }
                for f in [[0, 4, 6, 2], [1, 3, 7, 5], [0, 1, 5, 4], [2, 6, 7, 3], [0, 2, 3, 1], [4, 5, 7, 6]] {
                    faces.push(f.to_vec());
                }
            }
            Shape::Plane => {
                verts = vec![v3(-1.0, 0.0, 1.0), v3(1.0, 0.0, 1.0), v3(1.0, 0.0, -1.0), v3(-1.0, 0.0, -1.0)];
                faces.push(vec![0, 1, 2, 3]);
            }
            Shape::Cylinder => {
                for y in [-1.0, 1.0] {
                    for i in 0..SEG {
                        verts.push(ring(y, 1.0, i));
                    }
                }
                for i in 0..SEG {
                    let j = (i + 1) % SEG;
                    faces.push(vec![i, j, SEG + j, SEG + i]);
                }
                faces.push((0..SEG).rev().collect());
                faces.push((SEG..2 * SEG).collect());
            }
            Shape::Cone => {
                for i in 0..SEG {
                    verts.push(ring(-1.0, 1.0, i));
                }
                verts.push(v3(0.0, 1.0, 0.0));
                for i in 0..SEG {
                    faces.push(vec![i, (i + 1) % SEG, SEG]);
                }
                faces.push((0..SEG).rev().collect());
            }
            Shape::Sphere => {
                for r in 1..RINGS {
                    let a = r as f32 / RINGS as f32 * std::f32::consts::PI;
                    for i in 0..SEG {
                        verts.push(ring(-a.cos(), a.sin(), i));
                    }
                }
                let bottom = verts.len();
                verts.push(v3(0.0, -1.0, 0.0));
                let top = verts.len();
                verts.push(v3(0.0, 1.0, 0.0));
                let last = (RINGS - 2) * SEG;
                for i in 0..SEG {
                    let j = (i + 1) % SEG;
                    faces.push(vec![bottom, j, i]);
                    for r in 0..RINGS - 2 {
                        let (a, b) = (r * SEG, (r + 1) * SEG);
                        faces.push(vec![a + i, a + j, b + j, b + i]);
                    }
                    faces.push(vec![last + i, last + j, top]);
                }
            }
        }
        // Bentuk bulat langsung halus; tepi tajam (tutup tabung) tetap tegas.
        let shading = if matches!(shape, Shape::Sphere | Shape::Cylinder | Shape::Cone | Shape::Torus) { Shading::Auto } else { Shading::Flat };
        Object { verts, faces, name, shading, ..Object::empty("") }
    }

    pub fn empty(name: &str) -> Object {
        Object {
            verts: Vec::new(),
            now: 0.0,
            sway: 0.0,
            water: 0.0,
            volume: 0.0,
            volume_noise: 0.0,
            volume_aniso: 0.0,
            wind: None,
            field: 0,
            nature: None,
            drivers: Vec::new(),
            faces: Vec::new(),
            pos: v3(0.0, 0.0, 0.0),
            rot: v3(0.0, 0.0, 0.0),
            scale: v3(1.0, 1.0, 1.0),
            name: name.to_string(),
            material: Material::default(),
            shading: Shading::Flat,
            light: None,
            camera: None,
            visible: true,
            keys: Vec::new(),
            look_keys: Vec::new(),
            armature: None,
            skin: None,
            shapes: Vec::new(),
            editing_shape: None,
            constraints: Vec::new(),
            rest: false,
            phys: Phys::default(),
            geo: None,
            grease: None,
            id: 0,
            parent: None,
            parent_inv: Affine::IDENTITY,
            parent_xf: Affine::IDENTITY,
            modifiers: Vec::new(),
            curve: None,
            text: None,
            mask: Vec::new(),
            seams: Default::default(),
            multires: None,
            uv: Vec::new(),
            texture: None,
            nodes: None,
        }
    }

    /// Transform objek itu sendiri (tanpa induk).
    pub fn local_xf(&self) -> Affine {
        Affine::trs(self.pos, self.rot, self.scale)
    }

    /// Transform penuh ke dunia.
    pub fn xf(&self) -> Affine {
        self.parent_xf.mul(&self.local_xf())
    }

    pub fn world(&self, p: V3) -> V3 {
        self.xf().apply(p)
    }

    pub fn normal(&self, face: usize) -> V3 {
        // Metode Newell: stabil untuk muka bersisi banyak.
        let f = &self.faces[face];
        let mut n = v3(0.0, 0.0, 0.0);
        for i in 0..f.len() {
            let (a, b) = (self.verts[f[i]], self.verts[f[(i + 1) % f.len()]]);
            n.x += (a.y - b.y) * (a.z + b.z);
            n.y += (a.z - b.z) * (a.x + b.x);
            n.z += (a.x - b.x) * (a.y + b.y);
        }
        n.norm()
    }

}

impl Object {
    /// Mengubah arah geser di dunia menjadi arah geser lokal objek.
    pub fn local_delta(&self, d: V3) -> V3 {
        self.xf().inverse().linear(d)
    }

    pub fn center(&self, face: usize) -> V3 {
        let f = &self.faces[face];
        f.iter().fold(v3(0.0, 0.0, 0.0), |a, &k| a.add(self.verts[k])).mul(1.0 / f.len() as f32)
    }

    pub fn set_key(&mut self, frame: u32) {
        let value = [self.pos, self.rot, self.scale];
        put_key(&mut self.keys, frame, value);
    }

    /// Menerapkan animasi (transform, shape key, pose tulang) pada frame tertentu.
    pub fn animate(&mut self, frame: f32) {
        self.now = frame;
        let between = |a: V3, b: V3, t: f32| a.add(b.sub(a).mul(t));
        if let Some((a, b, t)) = segment(self.keys.iter().map(|k| (k.0, k.2)), frame) {
            let (a, b) = (self.keys[a].1, self.keys[b].1);
            (self.pos, self.rot, self.scale) = (between(a[0], b[0], t), between(a[1], b[1], t), between(a[2], b[2], t));
        }
        if let Some((a, b, t)) = segment(self.look_keys.iter().map(|k| (k.0, k.2)), frame) {
            let (a, b) = (self.look_keys[a].1, self.look_keys[b].1);
            // Easing yang melewati batas tidak boleh membuat nilai negatif.
            self.set_look(std::array::from_fn(|k| (a[k] + (b[k] - a[k]) * t).max(0.0)));
        }
        if let Some(g) = &mut self.grease {
            g.now = frame.round() as u32;
        }
        for s in &mut self.shapes {
            if let Some((a, b, t)) = segment(s.keys.iter().map(|k| (k.0, k.2)), frame) {
                s.value = s.keys[a].1 + (s.keys[b].1 - s.keys[a].1) * t;
            }
        }
        for bone in self.armature.iter_mut().flat_map(|a| a.bones.iter_mut()) {
            if let Some((a, b, t)) = segment(bone.keys.iter().map(|k| (k.0, k.2)), frame) {
                let (a, b) = (bone.keys[a].1, bone.keys[b].1);
                (bone.rot, bone.loc) = (between(a[0], b[0], t), between(a[1], b[1], t));
            }
        }
    }

    /// Jarak terdekat sinar (dunia) mengenai objek ini, beserta nomor mukanya.
    pub fn ray_hit(&self, origin: V3, dir: V3) -> Option<(f32, usize)> {
        let xf = self.xf();
        let w: Vec<V3> = self.verts.iter().map(|&p| xf.apply(p)).collect();
        let mut best: Option<(f32, usize)> = None;
        for (fi, f) in self.faces.iter().enumerate() {
            let pts: Vec<V3> = f.iter().map(|&k| w[k]).collect();
            for t in triangulate(&pts) {
                let a = pts[t[0]];
                if let Some(t) = ray_triangle(origin, dir, a, pts[t[1]].sub(a), pts[t[2]].sub(a)) {
                    if best.map_or(true, |b| t < b.0) {
                        best = Some((t, fi));
                    }
                }
            }
        }
        best
    }
}

pub fn edge_key(a: usize, b: usize) -> (usize, usize) {
    (a.min(b), a.max(b))
}

fn ray_triangle(o: V3, d: V3, a: V3, e1: V3, e2: V3) -> Option<f32> {
    let p = d.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-8 {
        return None;
    }
    let s = o.sub(a);
    let u = s.dot(p) / det;
    let q = s.cross(e1);
    let v = d.dot(q) / det;
    let dist = e2.dot(q) / det;
    (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && dist > 1e-3).then_some(dist)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum SelectMode {
    Vertex,
    Edge,
    Face,
}

/// Elemen terpilih di Mode Edit.
#[derive(Default)]
pub struct Elements {
    pub verts: BTreeSet<usize>,
    pub edges: BTreeSet<(usize, usize)>,
    pub faces: BTreeSet<usize>,
}

impl Elements {
    pub fn clear(&mut self) {
        *self = Elements::default();
    }

    /// Semua titik yang ikut bergerak bila pilihan digeser (tanpa ganda).
    pub fn moved_verts(&self, o: &Object) -> BTreeSet<usize> {
        let mut out = self.verts.clone();
        for &(a, b) in &self.edges {
            out.extend([a, b]);
        }
        for &f in &self.faces {
            out.extend(o.faces.get(f).into_iter().flatten().copied());
        }
        out.retain(|&i| i < o.verts.len());
        out
    }
}

/// Ketukan pada `item`: mode multi menambah/membuang, mode biasa mengganti.
pub fn choose<T: Ord + Copy>(set: &mut BTreeSet<T>, item: Option<T>, multi: bool) {
    if !multi {
        set.clear();
        set.extend(item);
    } else if let Some(x) = item {
        if !set.remove(&x) {
            set.insert(x);
        }
    }
}

/// Format simpan berupa teks, satu data per baris.
pub fn save(objects: &[Object]) -> String {
    let nums = |v: V3| format!("{} {} {}", v.x, v.y, v.z);
    let mut s = String::from("RustBlender 1\n");
    for o in objects {
        s += &format!("o 0 {} {}\n", o.visible as u8, o.name);
        let m = &o.material;
        s += &format!("a {} {} {} {} {} {}\n", nums(m.rgb), m.metallic, m.roughness, m.alpha, o.shading as u8, m.emission);
        if let Some(l) = o.light {
            s += &format!("l {} {} {} {}\n", l.sun as u8, l.power, l.spot, l.size);
        }
        if let Some(lens) = o.camera {
            s += &format!("k2 {lens}\n");
        }
        s += &format!("t {} {} {}\n", nums(o.pos), nums(o.rot), nums(o.scale));
        for &v in &o.verts {
            s += &format!("v {}\n", nums(v));
        }
        for f in &o.faces {
            let ids: Vec<String> = f.iter().map(|i| i.to_string()).collect();
            s += &format!("f {}\n", ids.join(" "));
        }
        if o.mask.len() == o.verts.len() && o.mask.iter().any(|&m| m > 0.0) {
            let values: Vec<String> = o.mask.iter().map(|m| m.to_string()).collect();
            s += &format!("mk {}\n", values.join(" "));
        }
        for line in o.multires_lines() {
            s += &format!("{line}\n");
        }
        if !o.seams.is_empty() {
            let values: Vec<String> = o.seams.iter().map(|(a, b)| format!("{a} {b}")).collect();
            s += &format!("sm {}\n", values.join(" "));
        }
        if o.has_uv() {
            for face in &o.uv {
                let values: Vec<String> = face.iter().map(|c| format!("{} {}", c[0], c[1])).collect();
                s += &format!("uv {}\n", values.join(" "));
            }
        }
        if let Some(t) = &o.texture {
            s += &format!("tx {} {}\n", t.size, t.encode());
        }
        for node in o.nodes.iter().flat_map(|g| g.save()) {
            s += &format!("nd {node}\n");
        }
        s += &format!("i {}\n", o.id);
        if let Some(p) = o.parent {
            let m = &o.parent_inv;
            s += &format!("p {p} {} {} {} {}\n", nums(m.x), nums(m.y), nums(m.z), nums(m.t));
        }
        for m in &o.modifiers {
            s += &format!("m {}\n", m.save());
        }
        if let Some(c) = &o.curve {
            s += &format!("c {} {} {}\n", c.closed as u8, c.radius, c.res);
        }
        if let Some(t) = &o.text {
            s += &format!("x {} {}\n", t.depth, t.content);
        }
        for (frame, k, ease) in &o.keys {
            s += &format!("k {} {} {} {} {}\n", frame, nums(k[0]), nums(k[1]), nums(k[2]), ease.save());
        }
        for (frame, v, ease) in &o.look_keys {
            let values: Vec<String> = v.iter().map(|x| x.to_string()).collect();
            s += &format!("lk {frame} {} {}\n", values.join(" "), ease.save());
        }
        if let Some(a) = &o.armature {
            s += "ar 1\n";
            for (i, b) in a.bones.iter().enumerate() {
                let parent = b.parent.map_or(-1, |p| p as i32);
                s += &format!("bn {parent} {} {} {} {}\n", nums(b.head), nums(b.tail), nums(b.rot), nums(b.loc));
                if let Some((id, length)) = b.ik {
                    s += &format!("ik {i} {id} {length}\n");
                }
                for p in &b.pins {
                    s += &format!("pn {i} {} {} {} {}\n", p.from, p.to, p.length, nums(p.target));
                }
                for (frame, k, ease) in &b.keys {
                    s += &format!("bk {i} {frame} {} {} {}\n", nums(k[0]), nums(k[1]), ease.save());
                }
            }
        }
        if let Some(skin) = &o.skin {
            s += &format!("sk {}\n", skin.armature);
            for w in &skin.weights {
                let values: Vec<String> = w.iter().map(|x| x.to_string()).collect();
                s += &format!("sw {}\n", values.join(" "));
            }
        }
        for shape in &o.shapes {
            s += &format!("sh {} {}\n", shape.value, shape.name);
            let values: Vec<String> = shape.verts.iter().map(|&p| nums(p)).collect();
            s += &format!("sv {}\n", values.join(" "));
            for (frame, v, ease) in &shape.keys {
                s += &format!("sa {frame} {v} {}\n", ease.save());
            }
        }
        if let Some(k) = o.editing_shape {
            s += &format!("se {k}\n");
        }
        if o.phys.kind != PhysKind::None {
            let kind = PHYS_KINDS.iter().position(|x| x.1 == o.phys.kind).unwrap_or(0);
            let values: Vec<String> = o.phys.p.iter().map(|v| v.to_string()).collect();
            s += &format!("ph {kind} {}\n", values.join(" "));
        }
        if let Some(g) = &o.geo {
            for n in g.save() {
                s += &format!("gn {n}\n");
            }
        }
        if let Some(g) = &o.grease {
            s += &format!("gp {}\n", g.now);
            for (frame, lines) in &g.frames {
                s += &format!("gf {frame}\n");
                for l in lines {
                    let values: Vec<String> = l.points.iter().map(|&p| nums(p)).collect();
                    s += &format!("gl {} {}\n", l.radius, values.join(" "));
                }
            }
        }
        for c in &o.constraints {
            let kind = CONSTRAINTS.iter().position(|x| x.1 == c.kind).unwrap_or(0);
            s += &format!("cn {kind} {} {} {} {} {}\n", c.target, c.influence, c.distance, c.start, c.face as u8);
        }
        if o.sway > 0.0 || o.water > 0.0 {
            s += &format!("wv {} {}\n", o.sway, o.water);
        }
        if o.volume > 0.0 {
            s += &format!("vo {} {} {}\n", o.volume, o.volume_noise, o.volume_aniso);
        }
        if let Some(strength) = o.wind {
            s += &format!("wd {strength} {}\n", o.field);
        }
        if let Some(n) = o.nature {
            let kind = NATURE_KINDS.iter().position(|k| k.0 == n.kind).unwrap_or(0);
            let c = n.color2;
            s += &format!("nt {kind} {} {} {} {} {} {} {} {} {}\n", n.seed, n.size, n.density, n.river, n.split, n.total, c.x, c.y, c.z);
        }
        for d in &o.drivers {
            s += &format!("dr {} {} {} {} {}\n", d.to, d.source, d.from, d.factor, d.offset);
        }
    }
    s
}

/// None bila berkas rusak.
pub fn load(text: &str) -> Option<Vec<Object>> {
    let mut lines = text.lines();
    if lines.next()? != "RustBlender 1" {
        return None;
    }
    let mut out: Vec<Object> = Vec::new();
    for line in lines {
        let (tag, rest) = line.split_once(' ')?;
        if tag == "o" {
            let mut p = rest.splitn(3, ' ');
            let mut o = Object::empty("");
            // Berkas lama menyimpan nomor warna di sini.
            o.material.rgb = palette(p.next()?.parse().ok()?);
            o.visible = p.next()? == "1";
            o.name = p.next()?.to_string();
            out.push(o);
            continue;
        }
        if tag == "tl" || tag == "fx" || tag == "bg" || tag == "au" || tag == "ck" || tag == "ac" || tag == "aco" || tag == "acb" {
            continue;
        }
        let o = out.last_mut()?;
        if tag == "sh" {
            let (value, name) = rest.split_once(' ')?;
            o.shapes.push(ShapeKey { name: name.to_string(), verts: Vec::new(), value: value.parse().ok()?, keys: Vec::new() });
            continue;
        }
        if tag == "f" {
            let f: Vec<usize> = rest.split(' ').map(|x| x.parse().ok()).collect::<Option<_>>()?;
            if f.len() < 3 || f.iter().any(|&i| i >= o.verts.len()) {
                return None;
            }
            o.faces.push(f);
            continue;
        }
        if tag == "tx" {
            let (size, data) = rest.split_once(' ')?;
            o.texture = Some(Arc::new(Texture::decode(size.parse().ok()?, data)?));
            continue;
        }
        if tag == "m" {
            o.modifiers.push(Modifier::load(rest)?);
            continue;
        }
        if tag == "x" {
            let (depth, content) = rest.split_once(' ')?;
            o.text = Some(Text { depth: depth.parse().ok()?, content: content.to_string() });
            continue;
        }
        let n: Vec<f32> = rest.split(' ').map(|x| x.parse().ok()).collect::<Option<_>>()?;
        let at = |i: usize| Some(v3(*n.get(i)?, *n.get(i + 1)?, *n.get(i + 2)?));
        match tag {
            "v" => o.verts.push(at(0)?),
            "b" => o.phys = Phys::new(PhysKind::Active),
            "mk" => o.mask = n.clone(),
            "sm" => o.seams = n.chunks_exact(2).map(|c| edge_key(c[0] as usize, c[1] as usize)).collect(),
            "mr" => {
                let mut m = Multires::new(*n.first()? as usize);
                m.set_uv_level(n.get(1).map_or(0, |&l| l as usize));
                o.multires = Some(m);
            }
            "mrc" => o.multires.as_mut()?.channel(*n.first()? as usize, *n.get(1)? as usize, n.get(2..)?.to_vec()),
            "mrv" => o.multires.as_mut()?.base_vert(at(0)?),
            "mrf" => o.multires.as_mut()?.base_face(n.iter().map(|&x| x as usize).collect())?,
            "mrd" => o.multires.as_mut()?.layer(n.chunks_exact(3).map(|c| v3(c[0], c[1], c[2])).collect())?,
            "mru" => o.multires.as_mut()?.base_uv(n.chunks_exact(2).map(|c| [c[0], c[1]]).collect()),
            "uv" => o.uv.push(n.chunks_exact(2).map(|c| [c[0], c[1]]).collect()),
            "nd" => o.nodes.get_or_insert_with(|| NodeGraph { nodes: Vec::new() }).load_node(&n)?,
            "t" => (o.pos, o.rot, o.scale) = (at(0)?, at(3)?, at(6)?),
            // Berkas lama tidak menyimpan easing: tetap linear.
            "k" => o.keys.push((*n.first()? as u32, [at(1)?, at(4)?, at(7)?], n.get(10..).and_then(Ease::load).unwrap_or(Ease::Linear))),
            "ar" => o.armature = Some(Armature { bones: Vec::new() }),
            "bn" => {
                let a = o.armature.as_mut()?;
                let parent = (*n.first()? >= 0.0).then(|| n[0] as usize).filter(|&p| p < a.bones.len());
                let mut bone = Bone::new(at(1)?, at(4)?, parent);
                (bone.rot, bone.loc) = (at(7)?, at(10)?);
                a.bones.push(bone);
            }
            "lk" => {
                let values: Look9 = n.get(1..10)?.try_into().ok()?;
                o.look_keys.push((*n.first()? as u32, values, Ease::load(n.get(10..)?)?));
            }
            "ik" => {
                let bone = o.armature.as_mut()?.bones.get_mut(*n.first()? as usize)?;
                bone.ik = Some((*n.get(1)? as u32, (*n.get(2)? as usize).clamp(1, 8)));
            }
            "bk" => {
                let bone = o.armature.as_mut()?.bones.get_mut(*n.first()? as usize)?;
                bone.keys.push((*n.get(1)? as u32, [at(2)?, at(5)?], Ease::load(n.get(8..)?)?));
            }
            "sk" => o.skin = Some(Skin { armature: *n.first()? as u32, weights: Vec::new() }),
            "sw" => o.skin.as_mut()?.weights.push(n.clone()),
            "sv" => o.shapes.last_mut()?.verts = n.chunks_exact(3).map(|c| v3(c[0], c[1], c[2])).collect(),
            "sa" => o.shapes.last_mut()?.keys.push((*n.first()? as u32, *n.get(1)?, Ease::load(n.get(2..)?)?)),
            "se" => o.editing_shape = Some(*n.first()? as usize),
            "ph" => {
                let mut phys = Phys::new(PHYS_KINDS.get(*n.first()? as usize)?.1);
                // Berkas lama hanya menyimpan tiga angka; sisanya memakai bawaan.
                for (k, &value) in n.iter().skip(1).enumerate() {
                    phys.set(k, value);
                }
                o.phys = phys;
            }
            "gn" => o.geo.get_or_insert_with(|| NodeGraph { nodes: Vec::new() }).load_node(&n)?,
            "gp" => o.grease = Some(Grease { frames: Vec::new(), now: *n.first()? as u32 }),
            "gf" => o.grease.as_mut()?.frames.push((*n.first()? as u32, Vec::new())),
            "gl" => {
                let points = n.get(1..)?.chunks_exact(3).map(|c| v3(c[0], c[1], c[2])).collect();
                o.grease.as_mut()?.frames.last_mut()?.1.push(Line { points, radius: *n.first()? });
            }
            "cn" => {
                let kind = CONSTRAINTS.get(*n.first()? as usize)?.1;
                o.constraints.push(Constraint { kind, target: *n.get(1)? as u32, influence: *n.get(2)?, distance: *n.get(3)?, start: n.get(4).map_or(0, |&v| v as u32), face: n.get(5).is_some_and(|&v| v > 0.5) });
            }
            "dr" => o.drivers.push(Driver { to: (*n.first()? as usize).min(8), source: *n.get(1)? as u32, from: (*n.get(2)? as usize).min(8), factor: *n.get(3)?, offset: *n.get(4)? }),
            "pn" => {
                let bone = o.armature.as_mut()?.bones.get_mut(*n.first()? as usize)?;
                bone.pins.push(Pin { from: *n.get(1)? as u32, to: *n.get(2)? as u32, length: (*n.get(3)? as usize).clamp(1, 8), target: at(4)? });
            }
            "wv" => (o.sway, o.water) = (n.first()?.clamp(0.0, 2.0), n.get(1)?.clamp(0.0, 2.0)),
            "vo" => (o.volume, o.volume_noise, o.volume_aniso) = (n.first()?.clamp(0.0, 5.0), n.get(1)?.clamp(0.0, 1.0), n.get(2).map_or(0.0, |v| v.clamp(-0.9, 0.9))),
            "nt" => {
                let mut x = Nature::new(NATURE_KINDS.get(*n.first()? as usize)?.0);
                x.seed = *n.get(1)? as u32;
                x.size = n.get(2)?.clamp(0.2, 4.0);
                x.density = n.get(3)?.clamp(0.1, 2.5);
                x.river = n.get(4)?.clamp(0.0, 3.0);
                x.split = *n.get(5)? as usize;
                x.total = *n.get(6)? as usize;
                x.color2 = v3(*n.get(7)?, *n.get(8)?, *n.get(9)?);
                o.nature = Some(x);
            }
            "wd" => (o.wind, o.field) = (Some(n.first()?.clamp(-20.0, 20.0)), n.get(1).map_or(0, |&k| (k as u8).min(3))),
            "a" => {
                o.material = Material { rgb: at(0)?, metallic: *n.get(3)?, roughness: *n.get(4)?, alpha: *n.get(5)?, emission: n.get(7).copied().unwrap_or(0.0).clamp(0.0, MAX_EMISSION) };
                o.shading = match *n.get(6)? as u8 {
                    1 => Shading::Smooth,
                    2 => Shading::Auto,
                    _ => Shading::Flat,
                };
            }
            "l" => o.light = Some(Light { sun: *n.first()? > 0.5, power: *n.get(1)?, spot: n.get(2).copied().unwrap_or(0.0).clamp(0.0, 170.0), size: n.get(3).copied().unwrap_or(0.0).clamp(0.0, 20.0) }),
            "k2" => o.camera = Some(*n.first()?),
            "i" => o.id = *n.first()? as u32,
            "p" => {
                o.parent = Some(*n.first()? as u32);
                o.parent_inv = Affine { x: at(1)?, y: at(4)?, z: at(7)?, t: at(10)? };
            }
            "c" => o.curve = Some(Curve { closed: *n.first()? > 0.5, radius: *n.get(1)?, res: (*n.get(2)? as usize).clamp(1, 32) }),
            _ => return None,
        }
    }
    // Berkas lama belum punya nomor objek.
    let mut next = out.iter().map(|o| o.id).max().unwrap_or(0);
    for o in &mut out {
        if o.id == 0 {
            next += 1;
            o.id = next;
        }
    }
    for o in &mut out {
        if let Some(g) = &mut o.nodes {
            if g.nodes.first().map_or(true, |n| n.kind != NodeKind::Principled) {
                return None;
            }
            g.repair();
        }
        if let Some(g) = &mut o.geo {
            if g.nodes.first().map_or(true, |n| n.kind != NodeKind::GeoOutput) {
                return None;
            }
            g.repair();
        }
    }
    update_parents(&mut out);
    Some(out)
}

impl Object {
}

/// Ekspor OBJ dalam koordinat dunia.
pub fn export_obj(objects: &[Object]) -> String {
    let mut s = String::from("# Xelo by Kenzylynx\n");
    let mut base = 1;
    for o in objects.iter().filter(|o| o.visible) {
        s += &format!("o {}\n", o.name.replace(' ', "_"));
        for &p in &o.verts {
            let q = o.world(p);
            s += &format!("v {} {} {}\n", q.x, q.y, q.z);
        }
        for f in &o.faces {
            let ids: Vec<String> = f.iter().map(|i| (i + base).to_string()).collect();
            s += &format!("f {}\n", ids.join(" "));
        }
        base += o.verts.len();
    }
    s
}

/// Membaca OBJ (hanya titik dan muka). None bila tidak ada muka yang sah.
pub fn import_obj(text: &str) -> Option<Vec<Object>> {
    let blank = |name: &str| Object::empty(name);
    let mut all: Vec<V3> = Vec::new();
    let mut out: Vec<Object> = Vec::new();
    let mut current = blank("Impor");
    let mut map = std::collections::HashMap::new();
    for line in text.lines() {
        let mut p = line.split_whitespace();
        match p.next() {
            Some("v") => {
                let n: Vec<f32> = p.take(3).map(|x| x.parse().ok()).collect::<Option<_>>()?;
                if n.len() < 3 || n.iter().any(|x| !x.is_finite()) {
                    return None;
                }
                all.push(v3(n[0], n[1], n[2]));
            }
            Some("o") | Some("g") => {
                let name = p.collect::<Vec<_>>().join(" ");
                let done = std::mem::replace(&mut current, blank(if name.is_empty() { "Impor" } else { &name }));
                if !done.faces.is_empty() {
                    out.push(done);
                }
                map.clear();
            }
            Some("f") => {
                let mut face = Vec::new();
                for part in p {
                    let n: i64 = part.split('/').next()?.parse().ok()?;
                    let global = if n < 0 { all.len() as i64 + n } else { n - 1 };
                    let point = *all.get(usize::try_from(global).ok()?)?;
                    let verts = &mut current.verts;
                    face.push(*map.entry(global).or_insert_with(|| {
                        verts.push(point);
                        verts.len() - 1
                    }));
                }
                if face.len() >= 3 {
                    current.faces.push(face);
                }
            }
            _ => {}
        }
    }
    if !current.faces.is_empty() {
        out.push(current);
    }
    if out.is_empty() { None } else { Some(out) }
}

#[derive(Clone, Copy)]
pub struct Camera {
    pub yaw: f32,
    pub pitch: f32,
    pub dist: f32,
    pub target: V3,
    pub ortho: bool,
    /// Panjang fokus sebagai kelipatan sisi terpendek layar (bawaan 1.2).
    pub zoom: f32,
}

impl Camera {
    /// Dari koordinat dunia ke koordinat kamera.
    pub fn view(&self, p: V3) -> V3 {
        rot_x(rot_y(p, -self.yaw), self.pitch)
    }
    /// Hasil: (x layar, y layar, kedalaman). None bila di belakang kamera.
    pub fn project(&self, p: V3, w: f32, h: f32) -> Option<(f32, f32, f32)> {
        let v = self.view(p.sub(self.target));
        let depth = self.dist - v.z;
        if depth < 0.2 {
            return None;
        }
        let f = w.min(h) * self.zoom;
        let d = if self.ortho { self.dist } else { depth };
        Some((w / 2.0 + v.x * f / d, h / 2.0 - v.y * f / d, depth))
    }
    /// Arah pandang (dari mata ke sasaran).
    pub fn forward(&self) -> V3 {
        self.up().cross(self.right())
    }
    pub fn eye(&self) -> V3 {
        self.target.sub(self.forward().mul(self.dist))
    }
    /// Sinar dunia yang melewati titik layar (x, y) pada viewport w x h.
    pub fn ray(&self, x: f32, y: f32, w: f32, h: f32) -> (V3, V3) {
        let f = w.min(h) * self.zoom;
        let offset = self.right().mul((x - w / 2.0) / f).add(self.up().mul(-(y - h / 2.0) / f));
        if self.ortho {
            (self.eye().add(offset.mul(self.dist)), self.forward())
        } else {
            (self.eye(), self.forward().add(offset).norm())
        }
    }
    /// True bila ada muka yang menutupi titik `p` dari arah kamera.
    pub fn occluded(&self, objects: &[Object], p: V3) -> bool {
        let (origin, dir, dist) = if self.ortho {
            (p.sub(self.forward().mul(self.dist * 4.0)), self.forward(), self.dist * 4.0)
        } else {
            let d = p.sub(self.eye());
            (self.eye(), d.norm(), d.dot(d).sqrt())
        };
        objects.iter().filter(|o| o.visible).any(|o| o.ray_hit(origin, dir).is_some_and(|h| h.0 < dist - 0.02))
    }
    /// Matriks proyeksi (per kolom) untuk GPU; hasil x/y sama dengan `project`.
    pub fn matrix(&self, w: f32, h: f32) -> [[f32; 4]; 4] {
        let f = w.min(h) * self.zoom;
        let (sx, sy) = (2.0 * f / w, 2.0 * f / h);
        // Depth buffer hanya 16-bit di sebagian HP, jadi near dijaga sejauh mungkin.
        let near = (self.dist * 0.05).max(0.2);
        let far = self.dist + 80.0;
        let clip = |v: V3, one: f32| {
            let depth = self.dist * one - v.z;
            let range = far - near;
            if self.ortho {
                [v.x * sx / self.dist, v.y * sy / self.dist, (2.0 * depth - (far + near) * one) / range, one]
            } else {
                [v.x * sx, v.y * sy, ((far + near) * depth - 2.0 * far * near * one) / range, depth]
            }
        };
        let col = |axis: V3| clip(self.view(axis), 0.0);
        [col(v3(1.0, 0.0, 0.0)), col(v3(0.0, 1.0, 0.0)), col(v3(0.0, 0.0, 1.0)), clip(self.view(self.target.mul(-1.0)), 1.0)]
    }
    pub fn right(&self) -> V3 {
        rot_y(v3(1.0, 0.0, 0.0), self.yaw)
    }
    pub fn up(&self) -> V3 {
        rot_y(rot_x(v3(0.0, 1.0, 0.0), -self.pitch), self.yaw)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn volume(o: &Object) -> f32 {
        let mut v = 0.0;
        for f in &o.faces {
            for i in 1..f.len() - 1 {
                v += o.verts[f[0]].dot(o.verts[f[i]].cross(o.verts[f[i + 1]])) / 6.0;
            }
        }
        v
    }

    #[test]
    fn bentuk_menghadap_keluar() {
        assert!((volume(&Object::new(Shape::Cube)) - 8.0).abs() < 1e-4);
        for s in [Shape::Cylinder, Shape::Cone, Shape::Sphere] {
            let o = Object::new(s);
            assert!(volume(&o) > 1.0);
            for i in 0..o.faces.len() {
                let f = &o.faces[i];
                let mid = f.iter().fold(v3(0.0, 0.0, 0.0), |a, &k| a.add(o.verts[k])).mul(1.0 / f.len() as f32);
                assert!(o.normal(i).dot(mid) > 0.0);
            }
        }
    }

    #[test]
    fn extrude_menambah_volume() {
        for face in 0..6 {
            let mut o = Object::new(Shape::Cube);
            o.extrude(face, 1.0);
            assert!((volume(&o) - 12.0).abs() < 1e-4);
            assert_eq!(o.faces.len(), 10);
        }
    }

    #[test]
    fn alat_edit_dan_simpan() {
        let mut o = Object::new(Shape::Cube);
        o.id = 1;
        o.inset(0, 0.3);
        o.subdivide();
        assert!((volume(&o) - 8.0).abs() < 1e-3);
        assert!(volume(&Object::new(Shape::Torus)) > 1.0);
        o.set_key(1);
        o.pos = v3(4.0, 0.0, 0.0);
        o.set_key(11);
        o.animate(6.0);
        assert!((o.pos.x - 2.0).abs() < 1e-4);
        o.rot = v3(0.3, 0.5, 0.7);
        o.scale = v3(2.0, 1.0, 0.5);
        let d = o.local_delta(v3(0.2, -0.1, 0.4));
        let moved = o.world(d).sub(o.world(v3(0.0, 0.0, 0.0)));
        assert!(moved.sub(v3(0.2, -0.1, 0.4)).dot(moved.sub(v3(0.2, -0.1, 0.4))) < 1e-8);
        let back = load(&save(&[o.clone()])).unwrap();
        assert_eq!(save(&back), save(&[o]));
        assert!(load("rusak").is_none());
        assert!(load("RustBlender 1\no 0 1 a\nf 0 1 2\n").is_none());
    }

    #[test]
    fn pahat_fisika_obj_render() {
        let mut o = Object::new(Shape::Sphere);
        let before = volume(&o);
        let dab = |brush| Dab { brush, radius: 0.8, strength: 0.3, invert: false, mirror: [false; 3] };
        o.sculpt(v3(0.0, 1.0, 0.0), dab(Brush::Draw));
        assert!(volume(&o) > before);
        o.sculpt(v3(0.0, 1.0, 0.0), dab(Brush::Smooth));

        let mut a = Object::new(Shape::Cube);
        a.phys = Phys::new(PhysKind::Active);
        a.pos.y = 1.0;
        let mut b = a.clone();
        b.pos.y = 3.0;
        let mut all = vec![a, b];
        let back = import_obj(&export_obj(&all)).unwrap();
        assert_eq!(back.len(), 2);
        assert!((volume(&back[0]) - 8.0).abs() < 1e-3);
        assert_eq!(import_obj("v 0 0 0\nv 1 0 0\nv 0 1 0\nf -3/1 -2/2 -1/3\n").unwrap()[0].faces.len(), 1);
        assert!(import_obj("v 0 0 0\nf 1 2 3\n").is_none());
        assert!(load(&save(&all)).unwrap()[0].phys.kind == PhysKind::Active);

        let cam = Camera { yaw: 0.0, pitch: 0.0, dist: 8.0, target: v3(0.0, 1.0, 0.0), ortho: false, zoom: 1.2 };
        for o in &mut all {
            o.material.rgb = v3(1.0, 0.0, 0.0);
        }
        let mut t = Tracer::new(&all, cam, 32, 24);
        while t.row < t.height {
            t.render_row();
        }
        let px = |x: usize, y: usize| &t.pixels[(y * 32 + x) * 4..][..4];
        assert!(px(16, 12)[0] > px(16, 12)[2], "tengah mengenai kubus merah");
        assert!(px(0, 0)[2] > px(0, 0)[0], "pojok adalah langit");
    }

    #[test]
    fn proyeksi_dan_pilih() {
        let c = Camera { yaw: 0.7, pitch: 0.4, dist: 8.0, target: v3(0.0, 0.0, 0.0), ortho: false, zoom: 1.2 };
        let p = c.project(v3(0.0, 0.0, 0.0), 400.0, 800.0).unwrap();
        assert!((p.0 - 200.0).abs() < 0.01 && (p.1 - 400.0).abs() < 0.01);
        assert!(c.view(c.right()).x > 0.99);
        assert!(c.view(c.up()).y > 0.99);
    }

    #[test]
    fn extrude_wilayah_dan_hapus() {
        // Dua muka bersebelahan: satu wilayah, 6 dinding, tanpa sekat di dalam.
        let mut o = Object::new(Shape::Cube);
        o.extrude_faces(&BTreeSet::from([1, 3]), 0.5);
        assert_eq!(o.faces.len(), 12);
        assert!(volume(&o) > 8.0);
        for &(a, b) in &o.edges() {
            let used = o.faces.iter().filter(|f| (0..f.len()).any(|k| edge_key(f[k], f[(k + 1) % f.len()]) == (a, b))).count();
            assert_eq!(used, 2, "mesh harus tetap tertutup");
        }
        // Semua muka: tidak ada titik yatim.
        let mut all = Object::new(Shape::Cube);
        all.extrude_faces(&(0..6).collect(), 0.5);
        assert_eq!((all.faces.len(), all.verts.len()), (6, 8));

        for (sel, faces, verts) in [
            (Elements { verts: BTreeSet::from([0]), ..Default::default() }, 3, 7),
            (Elements { edges: BTreeSet::from([(0, 1)]), ..Default::default() }, 4, 8),
            (Elements { faces: BTreeSet::from([0, 1]), ..Default::default() }, 4, 8),
        ] {
            let mut o = Object::new(Shape::Cube);
            o.delete(&sel);
            assert_eq!((o.faces.len(), o.verts.len()), (faces, verts));
        }
    }

    #[test]
    fn pilih_banyak() {
        let mut set = BTreeSet::new();
        choose(&mut set, Some(1), false);
        choose(&mut set, Some(2), true);
        assert_eq!(set.len(), 2);
        choose(&mut set, Some(1), true);
        choose(&mut set, None, true);
        assert_eq!(set, BTreeSet::from([2]));
        choose(&mut set, None, false);
        assert!(set.is_empty());

        let o = Object::new(Shape::Cube);
        let sel = Elements { edges: BTreeSet::from([(0, 1), (1, 3)]), ..Default::default() };
        assert_eq!(sel.moved_verts(&o).len(), 3);
        assert_eq!(o.edges().len(), 12);
    }

    #[test]
    fn matriks_sinar_dan_halangan() {
        for ortho in [false, true] {
            let c = Camera { yaw: 0.7, pitch: 0.4, dist: 9.0, target: v3(0.5, 1.0, -0.5), ortho, zoom: 1.2 };
            let (w, h) = (800.0, 500.0);
            let p = v3(1.2, -0.3, 0.8);
            let m = c.matrix(w, h);
            let row = |r: usize| m[0][r] * p.x + m[1][r] * p.y + m[2][r] * p.z + m[3][r];
            let q = c.project(p, w, h).unwrap();
            assert!(((row(0) / row(3) + 1.0) * w / 2.0 - q.0).abs() < 0.01);
            assert!(((1.0 - row(1) / row(3)) * h / 2.0 - q.1).abs() < 0.01);
            assert!(row(2) / row(3) > -1.0 && row(2) / row(3) < 1.0);
            // Sinar lewat titik layar tadi harus mengenai titik yang sama.
            let (o, d) = c.ray(q.0, q.1, w, h);
            let v = p.sub(o);
            let miss = v.sub(d.mul(v.dot(d)));
            assert!(miss.dot(miss) < 1e-6);

            let cube = [Object::new(Shape::Cube)];
            let front = Camera { yaw: 0.0, pitch: 0.0, dist: 8.0, target: v3(0.0, 0.0, 0.0), ortho, zoom: 1.2 };
            assert!(!front.occluded(&cube, v3(0.3, 0.3, 1.0)), "titik depan terlihat");
            assert!(front.occluded(&cube, v3(0.3, 0.3, -1.0)), "titik belakang tertutup");
        }
    }

    /// Mesh tertutup dan searah: tiap sisi berarah punya tepat satu pasangan.
    fn closed(o: &Object) -> bool {
        let mut seen = std::collections::BTreeMap::new();
        for f in &o.faces {
            for a in 0..f.len() {
                *seen.entry((f[a], f[(a + 1) % f.len()])).or_insert(0) += 1;
            }
        }
        seen.iter().all(|(&(a, b), &n)| n == 1 && seen.get(&(b, a)) == Some(&1))
    }

    fn vol(o: &Object) -> f32 {
        let mut v = 0.0;
        for f in &o.faces {
            let p: Vec<V3> = f.iter().map(|&k| o.world(o.verts[k])).collect();
            for t in triangulate(&p) {
                v += p[t[0]].dot(p[t[1]].cross(p[t[2]])) / 6.0;
            }
        }
        v
    }

    #[test]
    fn loop_cut_dan_pisau() {
        let mut o = Object::new(Shape::Cube);
        let new = o.loop_cut((0, 1));
        assert_eq!((o.faces.len(), o.verts.len(), new.len()), (10, 12, 4));
        assert!(closed(&o) && (vol(&o) - 8.0).abs() < 1e-3);
        // Silinder: cincin samping terpotong penuh.
        let mut c = Object::new(Shape::Cylinder);
        assert_eq!(c.loop_cut((0, SEG)).len(), SEG);
        assert!(closed(&c));

        let mut k = Object::new(Shape::Cube);
        let f = k.faces[5].clone();
        let cuts = [(edge_key(f[0], f[1]), 0.5), (edge_key(f[2], f[3]), 0.5)].into_iter().collect();
        assert_eq!(k.knife(&cuts), 1);
        assert_eq!(k.faces.len(), 7);
        assert!(closed(&k) && (vol(&k) - 8.0).abs() < 1e-3);
    }

    #[test]
    fn bevel_tetap_tertutup() {
        let cube = Object::new(Shape::Cube);
        let all: Vec<(usize, usize)> = cube.edges().into_iter().collect();
        // Satu sisi, dua sisi bertemu, tiga sisi di satu sudut, dan semua sisi.
        let corner: Vec<(usize, usize)> = all.iter().copied().filter(|e| e.0 == 0).collect();
        for chosen in [vec![all[0]], corner[..2].to_vec(), corner, all.clone()] {
            let mut o = cube.clone();
            assert!(o.bevel(&chosen.iter().copied().collect(), 0.3));
            assert!(closed(&o), "{chosen:?}");
            let v = vol(&o);
            assert!(v < 8.0 && v > 5.0, "{chosen:?} {v}");
        }
        let mut o = cube.clone();
        o.bevel(&[all[0]].into_iter().collect(), 0.3);
        assert_eq!((o.faces.len(), o.verts.len()), (7, 10));
        assert!(!Object::new(Shape::Plane).bevel(&[(0, 1)].into_iter().collect(), 0.3));
    }

    #[test]
    fn merge_fill_bridge_pisah_gabung() {
        let mut o = Object::new(Shape::Cube);
        let top: BTreeSet<usize> = (0..8).filter(|&i| o.verts[i].y > 0.0).collect();
        assert!(o.merge(&top));
        assert_eq!((o.verts.len(), o.faces.len()), (5, 5));
        assert!(closed(&o));
        assert_eq!(o.weld(0.01), 0);

        // Hapus satu muka lalu isi lagi.
        let mut o = Object::new(Shape::Cube);
        let ids: BTreeSet<usize> = o.faces[0].iter().copied().collect();
        o.delete(&Elements { faces: BTreeSet::from([0]), ..Default::default() });
        assert!(!closed(&o));
        assert!(o.fill(&Elements { verts: ids.clone(), ..Default::default() }));
        assert!(closed(&o) && (vol(&o) - 8.0).abs() < 1e-3);
        assert!(!o.fill(&Elements { verts: ids, ..Default::default() }), "muka ganda ditolak");

        // Dua kubus digabung, muka yang berhadapan dijembatani.
        let mut a = Object::new(Shape::Cube);
        let mut b = Object::new(Shape::Cube);
        b.pos.x = 4.0;
        a.absorb(&b);
        assert!((vol(&a) - 16.0).abs() < 1e-3);
        let face_at = |o: &Object, x: f32| (0..o.faces.len()).find(|&f| (o.center(f).x - x).abs() < 1e-3).unwrap();
        let pair = BTreeSet::from([face_at(&a, 1.0), face_at(&a, 3.0)]);
        assert!(a.bridge(&Elements { faces: pair, ..Default::default() }));
        assert!(closed(&a) && (vol(&a) - 24.0).abs() < 1e-3);

        // Bridge dua lingkaran sisi.
        let mut p = Object::new(Shape::Plane);
        let mut q = Object::new(Shape::Plane);
        q.pos.y = 2.0;
        p.absorb(&q);
        assert!(p.bridge(&Elements { edges: p.edges(), ..Default::default() }));
        assert_eq!(p.faces.len(), 6);

        let mut o = Object::new(Shape::Cube);
        let part = o.separate(&BTreeSet::from([0])).unwrap();
        assert_eq!((o.faces.len(), part.faces.len(), part.verts.len()), (5, 1, 4));
    }

    #[test]
    fn modifier_lengkap() {
        let mut cube = Object::new(Shape::Cube);
        cube.id = 1;
        let run = |m: Modifier, o: &Object| {
            let mut o = o.clone();
            o.modifiers = vec![m];
            evaluate(&[o], 0)
        };
        let mut half = cube.clone();
        for p in &mut half.verts {
            p.x = p.x * 0.5 + 0.5;
        }
        half.faces.retain(|f| !f.iter().all(|&i| half.verts[i].x.abs() < 1e-4));
        let m = run(Modifier::Mirror { axis: 0 }, &half);
        assert!(closed(&m) && (vol(&m) - 8.0).abs() < 1e-3);
        let a = run(Modifier::Array { count: 3, offset: v3(3.0, 0.0, 0.0) }, &cube);
        assert!((vol(&a) - 24.0).abs() < 1e-3);
        let s = run(Modifier::Subsurf { level: 2 }, &cube);
        assert!(closed(&s) && s.faces.len() == 96 && vol(&s) < 7.0 && vol(&s) > 2.0);
        let t = run(Modifier::Solidify { thickness: 0.2 }, &Object::new(Shape::Plane));
        assert!(closed(&t) && (vol(&t) - 0.8).abs() < 1e-3);

        let mut other = Object::new(Shape::Cube);
        other.id = 2;
        other.pos = v3(1.0, 1.0, 1.0);
        for (op, want) in [(0, 7.0), (1, 15.0), (2, 1.0)] {
            let mut a = cube.clone();
            a.modifiers = vec![Modifier::Boolean { op, target: 2 }];
            let r = evaluate(&[a, other.clone()], 0);
            assert!((vol(&r) - want).abs() < 0.01, "op {op}: {}", vol(&r));
        }
    }

    #[test]
    fn induk_origin_transform() {
        let mut all = Vec::new();
        push_object(&mut all, Object::new(Shape::Cube));
        let mut child = Object::new(Shape::Cube);
        child.pos.x = 4.0;
        push_object(&mut all, child);
        let near = |a: V3, b: V3| a.sub(b).len() < 1e-3;
        assert!(set_parent(&mut all, 1, 0));
        assert!(near(all[1].xf().t, v3(4.0, 0.0, 0.0)), "tidak melompat");
        assert!(!set_parent(&mut all, 0, 1), "putaran ditolak");
        transform_objects(&mut all, &BTreeSet::from([0, 1]), None, Op::Rotate(v3(0.0, 1.0, 0.0), std::f32::consts::FRAC_PI_2));
        assert!(near(all[1].xf().t, v3(0.0, 0.0, -4.0)), "anak ikut berputar sekali: {:?}", all[1].xf().t);
        let before = all[1].world(all[1].verts[0]);
        set_origin(&mut all, 0, v3(1.0, 2.0, 3.0));
        assert!(near(all[1].world(all[1].verts[0]), before));
        assert!(near(all[0].xf().t, v3(1.0, 2.0, 3.0)));
        clear_parent(&mut all, 1);
        assert!(near(all[1].world(all[1].verts[0]), before));

        let (pos, rot, scale) = (v3(1.0, 2.0, 3.0), v3(0.3, -0.7, 1.9), v3(2.0, 1.0, 0.5));
        let (p, r, s) = Affine::trs(pos, rot, scale).decompose();
        assert!(near(p, pos) && near(r, rot) && near(s, scale));

        let o = Object::new(Shape::Cube);
        let w = weights(&o, &BTreeSet::from([0]), Some(3.0));
        assert!(w.iter().any(|x| x.0 == 0 && x.1 == 1.0) && w.iter().any(|x| x.1 > 0.0 && x.1 < 1.0) && !w.iter().any(|x| x.0 == 7));
        let mut o = o;
        transform_verts(&mut o, &[(0, 1.0)], V3::ZERO, Op::Scale(v3(2.0, 2.0, 2.0)));
        assert!(near(o.verts[0], v3(-2.0, -2.0, -2.0)));
        assert_eq!(snap(0.62, 0.25), 0.5);
    }

    #[test]
    fn kurva_teks_dan_simpan() {
        let mut c = Object::new_curve();
        let mesh = generated(&c);
        assert!(closed(&mesh) && vol(&mesh) > 0.1);
        c.curve = Some(Curve { closed: true, radius: 0.1, res: 4 });
        assert!(closed(&generated(&c)));
        assert_eq!(c.edges().len(), 4);
        let t = generated(&Object::new_text("I"));
        assert!(vol(&t) > 0.0);
        let cells: u32 = [14u32, 4, 4, 4, 4, 4, 14].iter().map(|r| r.count_ones()).sum();
        assert!((vol(&t) - cells as f32 * 0.04 * 0.3).abs() < 1e-3);

        let mut all = Vec::new();
        push_object(&mut all, c);
        push_object(&mut all, Object::new_text("Halo dunia"));
        push_object(&mut all, Object::new(Shape::Cube));
        set_parent(&mut all, 1, 2);
        all[2].modifiers = vec![Modifier::Array { count: 2, offset: v3(1.0, 0.0, 0.0) }, Modifier::Boolean { op: 0, target: 1 }];
        let text = save(&all);
        assert_eq!(save(&load(&text).unwrap()), text);
        remove_objects(&mut all, &BTreeSet::from([0, 2]));
        assert!(all.len() == 1 && all[0].parent.is_none());
        let empty = [Object { id: 1, ..Object::new_text("") }];
        assert_eq!(load(&save(&empty)).unwrap()[0].text.as_ref().unwrap().content, "");
        assert!(generated(&empty[0]).faces.is_empty());
        // Berkas versi lama (tanpa nomor) tetap terbuka.
        let old = load("RustBlender 1\no 0 1 a\nt 0 0 0 0 0 0 1 1 1\nv 0 0 0\n").unwrap();
        assert_eq!(old[0].id, 1);
    }

    #[test]
    fn triangulasi_cekung() {
        let l = [v3(0.0, 0.0, 0.0), v3(2.0, 0.0, 0.0), v3(2.0, 1.0, 0.0), v3(1.0, 1.0, 0.0), v3(1.0, 2.0, 0.0), v3(0.0, 2.0, 0.0)];
        let area: f32 = triangulate(&l).iter().map(|t| l[t[1]].sub(l[t[0]]).cross(l[t[2]].sub(l[t[0]])).z / 2.0).sum();
        assert!((area - 3.0).abs() < 1e-4);
    }

    #[test]
    fn material_lampu_kamera() {
        // Smooth: normal sudut kubus menyerong; auto menjaga sudut tajam.
        let c = Object::new(Shape::Cube);
        let flat = corner_normals(&c.verts, &c.faces, Shading::Flat);
        let smooth = corner_normals(&c.verts, &c.faces, Shading::Smooth);
        assert!(smooth[0][0].dot(flat[0][0]) < 0.6);
        assert_eq!(corner_normals(&c.verts, &c.faces, Shading::Auto), flat);

        // Kamera mengikuti sudut pandang bolak-balik.
        let view = Camera { yaw: 2.3, pitch: -0.4, dist: 10.0, target: v3(1.0, 2.0, 3.0), ortho: false, zoom: 1.5 };
        let mut cam = Object::new_camera();
        aim_camera(&mut cam, &view);
        let back = camera_view(&cam);
        assert!(back.target.sub(view.target).len() < 1e-3 && (back.zoom - 1.5).abs() < 1e-5);
        assert!(back.forward().sub(view.forward()).len() < 1e-4);

        // Lampu: tanpa lampu ada cahaya bawaan; lampu tersembunyi = gelap.
        assert_eq!(sources(std::slice::from_ref(&c)).len(), 1);
        let mut lamp = Object::new_light(false);
        lamp.pos = v3(0.0, 5.0, 0.0);
        let m = Material::default();
        let up = v3(0.0, 1.0, 0.0);
        let lit = |lights: &[Source]| shade(&m, up, up, V3::ZERO, lights, |_, _, _| 1.0).x;
        let near = lit(&sources(std::slice::from_ref(&lamp)));
        lamp.pos.y = 10.0;
        assert!(near > lit(&sources(std::slice::from_ref(&lamp))));
        lamp.visible = false;
        assert!(sources(std::slice::from_ref(&lamp)).is_empty());

        // Semua ikut tersimpan, dan warna berkas lama terbaca.
        lamp.id = 1;
        cam.id = 2;
        let mut glass = Object::new(Shape::Cube);
        glass.id = 3;
        glass.material = Material { rgb: v3(0.1, 0.2, 0.3), metallic: 0.5, roughness: 0.25, alpha: 0.4, emission: 3.5 };
        glass.shading = Shading::Auto;
        let text = save(&[lamp, cam, glass.clone()]);
        let got = load(&text).unwrap();
        assert_eq!(save(&got), text);
        assert!(got[0].light.is_some() && got[1].camera.is_some());
        assert_eq!((got[2].material, got[2].shading), (glass.material, Shading::Auto));
        assert_eq!(load("RustBlender 1\no 3 1 lama\n").unwrap()[0].material.rgb, palette(3));

        // Kaca meneruskan warna di belakangnya.
        let pixel = |objects: &[Object]| {
            let view = Camera { yaw: 0.0, pitch: 0.0, dist: 8.0, target: v3(0.0, 1.5, 0.0), ortho: false, zoom: 1.2 };
            let mut t = Tracer::new(objects, view, 9, 9);
            while t.row < t.height {
                t.render_row();
            }
            t.pixels[(4 * 9 + 4) * 4..][..3].to_vec()
        };
        let mut front = Object::new(Shape::Cube);
        front.pos.y = 1.5;
        front.material.rgb = v3(1.0, 1.0, 1.0);
        let mut red = front.clone();
        red.pos.z = -4.0;
        red.material.rgb = v3(1.0, 0.0, 0.0);
        let solid = pixel(&[front.clone(), red.clone()]);
        front.material.alpha = 0.2;
        let through = pixel(&[front, red]);
        assert!(through[0] as i32 - through[1] as i32 > solid[0] as i32 - solid[1] as i32 + 40, "{solid:?} {through:?}");
    }

    fn dense() -> Object {
        let mut o = Object::new(Shape::Sphere);
        o.remesh(24).unwrap();
        o
    }

    fn brush(b: Brush) -> Dab {
        Dab { brush: b, radius: 0.6, strength: 0.08, invert: false, mirror: [false; 3] }
    }

    #[test]
    fn remesh_tertutup_dan_menghadap_keluar() {
        for shape in [Shape::Cube, Shape::Sphere, Shape::Torus, Shape::Cylinder, Shape::Cone] {
            let mut o = Object::new(shape);
            o.scale = v3(1.0, 1.5, 0.8);
            let before = volume(&o);
            assert!(o.remesh(32).unwrap() > 200);
            assert!(boundary(&o.faces).is_empty());
            let after = volume(&o);
            assert!((after - before).abs() < before * 0.15, "{before} {after}");
        }
        assert!(Object::new(Shape::Plane).remesh(32).is_err());
    }

    #[test]
    fn semua_kuas_bekerja() {
        let top = dense().verts.iter().copied().fold(V3::ZERO, |a, b| if b.y > a.y { b } else { a });
        for b in BRUSHES {
            if b == Brush::Grab {
                continue;
            }
            let mut o = dense();
            let before = o.verts.clone();
            let radius = if b == Brush::Flatten { 0.9 } else { 0.6 };
            o.sculpt(top, Dab { radius, ..brush(b) });
            let changed = o.verts.iter().zip(&before).any(|(a, b)| a.sub(*b).len() > 1e-4);
            assert_eq!(changed, b != Brush::Mask, "{b:?}");
            assert!(o.verts.iter().all(|p| p.x.is_finite() && p.y.is_finite() && p.z.is_finite()));
        }
    }

    #[test]
    fn simetri_grab_dan_mask() {
        let mut o = dense();
        let base = o.verts.clone();
        let grab = o.grab_start(v3(1.0, 0.0, 0.0), 0.7, [true, false, false]);
        o.grab_move(&grab, v3(0.5, 0.0, 0.0));
        let max = o.verts.iter().map(|p| p.x).fold(f32::MIN, f32::max);
        let min = o.verts.iter().map(|p| p.x).fold(f32::MAX, f32::min);
        assert!(max > 1.3 && (max + min).abs() < 0.08, "{min} {max}");
        o.grab_move(&grab, V3::ZERO);
        assert!(o.verts.iter().zip(&base).all(|(a, b)| a.sub(*b).len() < 1e-5));

        // Mask penuh mengunci titik.
        o.mask = vec![1.0; o.verts.len()];
        o.sculpt(v3(1.0, 0.0, 0.0), brush(Brush::Draw));
        assert!(o.verts.iter().zip(&base).all(|(a, b)| a.sub(*b).len() < 1e-6));
        o.mask_invert();
        o.sculpt(v3(1.0, 0.0, 0.0), brush(Brush::Draw));
        assert!(o.verts.iter().zip(&base).any(|(a, b)| a.sub(*b).len() > 1e-3));

        o.sculpt(v3(0.0, 1.0, 0.0), brush(Brush::Mask));
        let back = load(&save(&[o.clone()])).unwrap();
        assert_eq!(back[0].mask, o.mask);
    }

    #[test]
    fn uv_tekstur_dan_cat() {
        for shape in [Shape::Cube, Shape::Sphere, Shape::Torus, Shape::Cylinder, Shape::Cone, Shape::Plane] {
            let mut o = Object::new(shape);
            o.unwrap_smart();
            assert!(o.has_uv());
            assert!(o.uv.iter().flatten().all(|c| c[0] >= 0.0 && c[0] <= 1.0 && c[1] >= 0.0 && c[1] <= 1.0));
            assert!(!texel_map(&o, 128).is_empty());
            o.unwrap_sphere();
            assert!(o.has_uv());
        }
        // Enam sisi kubus menjadi enam pulau yang tidak bertumpuk.
        let mut o = Object::new(Shape::Cube);
        o.unwrap_smart();
        let boxes: Vec<_> = o.uv.iter().map(|f| f.iter().fold([2.0f32, 2.0, -1.0, -1.0], |a, c| [a[0].min(c[0]), a[1].min(c[1]), a[2].max(c[0]), a[3].max(c[1])])).collect();
        for i in 0..6 {
            for j in i + 1..6 {
                let (a, b) = (boxes[i], boxes[j]);
                assert!(a[2] <= b[0] || b[2] <= a[0] || a[3] <= b[1] || b[3] <= a[1]);
            }
        }
        let mut t = Texture::new(64, v3(1.0, 1.0, 1.0));
        t.set(5, v3(1.0, 0.0, 0.0), 1.0);
        let back = Texture::decode(64, &t.encode()).unwrap();
        assert_eq!(back.pixels, t.pixels);
        o.texture = Some(std::sync::Arc::new(t));
        let loaded = load(&save(&[o.clone()])).unwrap();
        assert_eq!(loaded[0].uv, o.uv);
        assert_eq!(loaded[0].texture.as_ref().unwrap().pixels, o.texture.as_ref().unwrap().pixels);
    }

    #[test]
    fn node_material_dan_png() {
        let mut g = NodeGraph::new();
        g.nodes.push(Node::new(NodeKind::Checker, 0.0, 0.0));
        g.nodes.push(Node::new(NodeKind::Mix, 0.0, 0.0));
        g.nodes[1].value = 1.0;
        assert!(g.link(1, 0, 0));
        assert!(g.link(2, 1, 0));
        assert!(!g.link(1, 2, 0), "lingkaran harus ditolak");
        let base = Material::default();
        let a = g.material(base, [0.0, 0.0], v3(0.1, 0.1, 0.1), None).rgb;
        let b = g.material(base, [0.0, 0.0], v3(1.1, 0.1, 0.1), None).rgb;
        assert!(a.sub(b).len() > 0.1);
        let mut o = Object::new(Shape::Cube);
        o.nodes = Some(g.clone());
        let loaded = load(&save(&[o])).unwrap();
        assert!(loaded[0].nodes == Some(g.clone()));
        g.remove(1);
        assert_eq!(g.nodes.len(), 2);
        assert!(g.nodes[0].inputs[0].is_none() && g.nodes[1].inputs[0].is_none());

        let file = png(2, 1, &[255, 0, 0, 255, 0, 255, 0, 255]);
        assert!(file.starts_with(b"\x89PNG") && file.ends_with(&[0xAE, 0x42, 0x60, 0x82]));
        std::fs::write(std::env::temp_dir().join("uji_rustblender.png"), file).unwrap();
        for c in [v3(0.9, 0.2, 0.4), v3(0.1, 0.8, 0.3), v3(0.5, 0.5, 0.5)] {
            let [h, s, v] = rgb_to_hsv(c);
            assert!(hsv_to_rgb(h, s, v).sub(c).len() < 1e-4);
        }
    }

    #[test]
    fn easing_dan_timeline() {
        for (_, e) in EASES {
            assert!(e.at(0.0).abs() < 1e-3 && (e.at(1.0) - 1.0).abs() < 1e-3, "{e:?}");
            assert_eq!(Ease::load(&e.save().split(' ').map(|x| x.parse().unwrap()).collect::<Vec<f32>>()), Some(e));
        }
        let mut o = Object::new(Shape::Cube);
        o.set_key(1);
        o.pos.x = 10.0;
        o.set_key(11);
        o.animate(3.5);
        assert!(o.pos.x > 0.0 && o.pos.x < 2.5, "awal pelan: {}", o.pos.x);
        o.keys[0].2 = Ease::Constant;
        o.animate(10.0);
        assert_eq!(o.pos.x, 0.0);
        o.keys[0].2 = Ease::Linear;
        o.animate(6.0);
        assert!((o.pos.x - 5.0).abs() < 1e-4);
        let t = Timeline { start: 5, end: 300, fps: 30 };
        let text = save(&[o.clone()]) + &t.save();
        assert_eq!(Timeline::load(&text), t);
        assert_eq!(load(&text).unwrap()[0].keys.len(), 2);
    }

    #[test]
    fn armature_dan_bobot() {
        let mut mesh = Object::new(Shape::Cylinder);
        mesh.id = 1;
        let mut arm = Object::empty("Armature");
        arm.id = 2;
        arm.armature = Some(Armature::new());
        mesh.auto_weights(&arm);
        for i in 0..mesh.verts.len() {
            assert!((mesh.weight(0, i) + mesh.weight(1, i) - 1.0).abs() < 1e-4);
        }
        let rest = deformed(&[mesh.clone(), arm.clone()], 0);
        assert!(rest.iter().zip(&mesh.verts).all(|(a, b)| a.sub(*b).len() < 1e-4));
        arm.armature.as_mut().unwrap().bones[1].rot.z = 1.2;
        let bent = deformed(&[mesh.clone(), arm.clone()], 0);
        for (a, b) in bent.iter().zip(&mesh.verts) {
            let moved = a.sub(*b).len();
            assert!(if b.y > 0.5 { moved > 0.3 } else if b.y < -0.5 { moved < 0.2 } else { true });
        }
        // Weight paint menjaga jumlah bobot.
        let shown = mesh.verts.clone();
        mesh.paint_weight(&shown, v3(1.0, -1.0, 0.0), 1.0, 1, 0.8);
        assert!((0..mesh.verts.len()).all(|i| (mesh.weight(0, i) + mesh.weight(1, i) - 1.0).abs() < 1e-3));
        let a = arm.armature.as_mut().unwrap();
        let child = a.extrude(1).unwrap();
        assert_eq!(a.bones[child].parent, Some(1));
        assert!(a.remove(1) && a.bones[1].parent == Some(0));
        put_key(&mut a.bones[0].keys, 3, [v3(0.0, 1.0, 0.0), V3::ZERO]);
        let back = load(&save(&[mesh.clone(), arm.clone()])).unwrap();
        assert_eq!(back[0].skin.as_ref().unwrap().weights, mesh.skin.as_ref().unwrap().weights);
        assert_eq!(back[1].armature.as_ref().unwrap().bones[0].keys.len(), 1);
    }

    #[test]
    fn shape_key_dan_constraint() {
        let mut o = Object::new(Shape::Cube);
        let basis = o.verts.clone();
        o.add_shape();
        o.edit_shape(0);
        o.verts[0].x -= 2.0;
        o.finish_shape();
        assert_eq!(o.verts[0].x, basis[0].x);
        o.shapes[0].value = 0.5;
        assert!((o.blended()[0].x - (basis[0].x - 1.0)).abs() < 1e-5);
        put_key(&mut o.shapes[0].keys, 1, 0.0);
        put_key(&mut o.shapes[0].keys, 9, 1.0);
        o.animate(9.0);
        assert_eq!(o.shapes[0].value, 1.0);

        o.id = 1;
        let mut t = Object::new(Shape::Cube);
        t.id = 2;
        t.pos = v3(5.0, 0.0, 0.0);
        o.constraints.push(Constraint { kind: ConstraintKind::CopyLocation, target: 2, influence: 0.5, distance: 1.0, start: 0, face: false });
        let mut all = vec![o, t];
        update_parents(&mut all);
        assert!((all[0].xf().t.x - 2.5).abs() < 1e-4);
        all[0].constraints[0] = Constraint { kind: ConstraintKind::TrackTo, target: 2, influence: 1.0, distance: 1.0, start: 0, face: false };
        update_parents(&mut all);
        let forward = all[0].xf().linear(v3(0.0, 0.0, -1.0)).norm();
        assert!((forward.x - 1.0).abs() < 1e-4, "{}", forward.x);
        let back = load(&save(&all)).unwrap();
        assert_eq!(back[0].shapes[0].verts.len(), 8);
        assert!(back[0].constraints[0].kind == ConstraintKind::TrackTo);
    }

    #[test]
    fn graph_dan_pose() {
        let mut o = Object::new(Shape::Cube);
        o.key_all(1);
        o.pos.x = 4.0;
        o.key_all(20);
        assert_eq!(o.track(Channel::Pos)[1].1[0], 4.0);
        o.edit_key(Channel::Pos, 1, 0, 0, 2.0);
        assert_eq!(o.keys[1].0, 2, "tidak boleh melewati key sebelumnya");
        o.set_ease(Channel::Pos, 0, Ease::Bounce);
        assert!(o.keys[0].2 == Ease::Bounce);
        o.unkey(2);
        assert_eq!(o.key_frames().len(), 1);

        let mut a = Armature::new();
        a.bones[0].rot.y = 0.7;
        a.turn_bone(&Affine::IDENTITY, 1, v3(0.0, 0.0, 1.0), 0.5);
        let (head, tail) = a.posed()[1];
        let d = tail.sub(head).norm();
        assert!((d.x + 0.5f32.sin()).abs() < 1e-4 && (d.y - 0.5f32.cos()).abs() < 1e-4, "{:?}", (d.x, d.y, d.z));
        a.slide_bone(&Affine::IDENTITY, 1, v3(1.0, 0.0, 0.0));
        assert!((a.posed()[1].0.x - head.x - 1.0).abs() < 1e-4);
    }

    #[test]
    fn video_mp4() {
        let (w, h) = (66usize, 40usize);
        let mut encoder = Encoder::new(w, h);
        let still: Vec<u8> = (0..w * h).flat_map(|i| [(i % w * 3) as u8, (i / w * 6) as u8, 90, 255]).collect();
        let frames: Vec<(Vec<u8>, bool)> = (0..4).map(|_| encoder.frame(&still, w)).collect();
        // Frame pertama utuh; gambar diam berikutnya hampir tanpa data.
        assert!(frames[0].1 && !frames[1].1 && frames[1].0.len() < 12 && frames[0].0.len() > 100);
        let (sps, pps) = (encoder.sps(), encoder.pps());
        let movie = Movie { width: w, height: h, fps: 24, sps: &sps, pps: &pps, frames: &frames };
        // Dua frame MP3 buatan: MPEG-1 Layer III, 128 kbps, 44100 Hz.
        let mut frame = vec![0xFF, 0xFB, 0x90, 0x00];
        frame.resize(417, 0);
        let mut file = b"ID3\x04\x00\x00\x00\x00\x00\x05abcde".to_vec();
        file.extend([frame.clone(), frame.clone(), frame].concat());
        let song = Mp3::parse(&file).unwrap();
        assert!(song.frames.len() == 3 && song.rate == 44100 && song.channels == 2 && song.samples == 1152);
        assert!(song.cut(0.03, 9.0).len() == 2 && song.cut(9.0, 1.0).is_empty());
        assert!(Mp3::parse(b"bukan lagu sama sekali").is_none());
        let out = mp4(&movie, Some((&song, &song.frames)));
        for tag in [&b"ftyp"[..], b"moov", b"avc1", b"avcC", b"mp4a", b"esds", b"stss"] {
            assert!(out.windows(4).any(|x| x == tag));
        }
        let silent = mp4(&movie, None);
        assert!(!silent.windows(4).any(|x| x == b"mp4a"));
    }
}

#[cfg(test)]
mod tes_simulasi {
    use super::*;

    fn run(mut objects: Vec<Object>, frames: usize) -> (World, Vec<Object>) {
        for (i, o) in objects.iter_mut().enumerate() {
            o.id = i as u32 + 1;
        }
        let mut w = World::new(&objects);
        for _ in 0..frames {
            w.step(&objects, 24);
        }
        (w, objects)
    }

    fn moved(w: &World, objects: &[Object], id: u32) -> (V3, V3) {
        match w.frame(objects).into_iter().find(|x| x.0 == id) {
            Some((_, Pose::Move(p, r, _))) => (p, r),
            _ => panic!("tidak ada rigid body {id}"),
        }
    }

    #[test]
    fn rigid_body_menumpuk_dan_berguling() {
        let cube = |y: f32| {
            let mut o = Object::new(Shape::Cube);
            o.phys = Phys::new(PhysKind::Active);
            o.pos.y = y;
            o
        };
        let (w, o) = run(vec![cube(1.5), cube(4.0)], 120);
        let (a, b) = (moved(&w, &o, 1).0, moved(&w, &o, 2).0);
        assert!((a.y - 1.0).abs() < 0.05 && (b.y - 3.0).abs() < 0.1, "menumpuk: {} {}", a.y, b.y);
        // Kubus miring harus berguling sampai rata pada salah satu mukanya.
        let mut tilted = cube(3.0);
        tilted.rot.z = 0.5;
        let (w, o) = run(vec![tilted], 120);
        let (p, r) = moved(&w, &o, 1);
        let up = Affine::trs(V3::ZERO, r, v3(1.0, 1.0, 1.0));
        let flat = [up.x, up.y, up.z].iter().any(|a| a.y.abs() > 0.99);
        assert!(flat && (p.y - 1.0).abs() < 0.05, "berguling: {} {:?}", p.y, (r.x, r.y, r.z));
        // Kubus di atas penghalang tidak menembusnya.
        let mut table = cube(1.0);
        table.phys = Phys::new(PhysKind::Passive);
        table.scale = v3(3.0, 1.0, 3.0);
        let mut ball = Object::new(Shape::Sphere);
        ball.phys = Phys::new(PhysKind::Active);
        ball.pos = v3(0.3, 5.0, 0.0);
        let (w, o) = run(vec![table, ball], 120);
        let p = moved(&w, &o, 2).0;
        assert!(p.y > 2.7 && p.y < 3.2, "bola di atas meja: {}", p.y);
    }

    #[test]
    fn cloth_fluid_particle() {
        let mut cloth = Object::new(Shape::Plane);
        for _ in 0..3 {
            split_faces(&mut cloth);
        }
        cloth.scale = v3(2.0, 1.0, 2.0);
        cloth.pos.y = 3.0;
        cloth.phys = Phys::new(PhysKind::Cloth);
        let mut ball = Object::new(Shape::Sphere);
        ball.pos.y = 1.0;
        ball.phys = Phys::new(PhysKind::Passive);
        let (w, o) = run(vec![cloth.clone(), ball], 72);
        let Some((_, Pose::Mesh(v, _))) = w.frame(&o).pop() else { panic!() };
        let low = v.iter().map(|p| p.y).fold(f32::MAX, f32::min);
        let middle = v.iter().filter(|p| p.x.abs() < 0.1 && p.z.abs() < 0.1).map(|p| p.y).fold(0.0, f32::max);
        assert!(low >= 0.0 && middle > 1.8 && low < middle - 0.5, "kain menyelimuti bola: {low} {middle}");
        cloth.phys.set(1, 1.0);
        let (w, o) = run(vec![cloth], 48);
        let Some((_, Pose::Mesh(v, _))) = w.frame(&o).pop() else { panic!() };
        assert!(v.iter().any(|p| (p.y - 3.0).abs() < 1e-3) && v.iter().any(|p| p.y < 1.5), "sisi yang dipin tetap");

        let mut water = Object::new(Shape::Cube);
        water.scale = v3(0.6, 0.6, 0.6);
        water.pos.y = 2.0;
        water.phys = Phys::new(PhysKind::Fluid);
        water.phys.set(1, 0.5);
        let (w, o) = run(vec![water], 72);
        let Some((_, Pose::Mesh(v, f))) = w.frame(&o).pop() else { panic!() };
        assert!(!f.is_empty() && v.iter().all(|p| p.y > -0.3 && p.x.abs() < 1.6 && p.z.abs() < 1.6 && p.y.is_finite()));
        assert!(v.iter().map(|p| p.y).fold(f32::MIN, f32::max) < 1.3, "air jatuh dan menyebar");

        let mut fountain = Object::new(Shape::Plane);
        fountain.scale = v3(0.2, 1.0, 0.2);
        fountain.pos.y = 0.5;
        fountain.phys = Phys::new(PhysKind::Emitter);
        let (w, o) = run(vec![fountain], 36);
        let Some((_, Pose::Mesh(v, _))) = w.frame(&o).pop() else { panic!() };
        assert!(v.len() > 200 && v.iter().all(|p| p.y > -0.1));
        let back = load(&save(&o)).unwrap();
        assert!(back[0].phys.kind == PhysKind::Emitter && back[0].phys.p == o[0].phys.p);
    }

    #[test]
    fn geometry_nodes_grease_compositing() {
        let mut o = Object::new(Shape::Cube);
        let mut g = NodeGraph::geometry();
        let kind = |k: NodeKind| Node::new(k, 0.0, 0.0);
        g.nodes.push(kind(NodeKind::GeoShape));
        g.nodes.push(kind(NodeKind::GeoInstance));
        assert!(g.link(1, 3, 0) && g.link(2, 3, 1) && g.link(3, 0, 0));
        o.geo = Some(g);
        let e = evaluate(&[o.clone()], 0);
        assert_eq!(e.faces.len(), 8 * 6, "satu kubus kecil di tiap titik");
        let back = load(&save(&[o])).unwrap();
        assert_eq!(evaluate(&back, 0).faces.len(), 48);

        let mut pen = Object::empty("Grease");
        let mut grease = Grease::new();
        grease.add_line(Line { points: vec![V3::ZERO, v3(1.0, 0.0, 0.0), v3(1.0, 1.0, 0.0)], radius: 0.05 });
        grease.now = 10;
        grease.new_frame(true);
        grease.add_line(Line { points: vec![v3(0.0, 1.0, 0.0), v3(0.0, 2.0, 0.0)], radius: 0.05 });
        pen.grease = Some(grease);
        pen.animate(5.0);
        let early = evaluate(&[pen.clone()], 0).faces.len();
        pen.animate(10.0);
        assert!(evaluate(&[pen.clone()], 0).faces.len() > early);
        let back = load(&save(&[pen.clone()])).unwrap();
        assert_eq!(back[0].grease.as_ref().unwrap().frames.len(), 2);

        let (w, h) = (480, 32);
        let base: Vec<u8> = (0..w * h).flat_map(|i| if i % w < 240 { [240u8 - (i % 3) as u8 * 20, 190, 90, 255] } else { [20 + (i / w % 2) as u8 * 15, 20, 20, 255] }).collect();
        for k in 0..EFFECTS.len() {
            let mut img = base.clone();
            composite(&mut img, w, h, &[Effect::new(k)]);
            assert!(img != base, "{}", EFFECTS[k].0);
            assert!(img.iter().skip(3).step_by(4).all(|&a| a == 255));
        }
    }

    #[test]
    fn stl_gltf_fbx() {
        let mut o = Object::new(Shape::Cube);
        o.pos = v3(1.0, 2.0, 3.0);
        o.rot = v3(0.3, 0.5, -0.2);
        o.scale = v3(1.0, 2.0, 0.5);
        o.material.rgb = v3(0.2, 0.4, 0.9);
        let all = [o.clone(), Object::new(Shape::Torus)];
        let corners = |o: &Object| {
            let mut v: Vec<V3> = o.verts.iter().map(|&p| o.world(p)).collect();
            v.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)).then(a.z.total_cmp(&b.z)));
            v
        };
        let same = |a: &Object, b: &Object| {
            a.verts.len() == b.verts.len() && a.verts.iter().all(|&p| b.verts.iter().any(|&q| a.world(p).sub(b.world(q)).len() < 1e-3))
        };
        let stl = import_stl(&export_stl(&all[..1])).unwrap();
        assert!(same(&all[0], &stl[0]) && stl[0].faces.len() == 12);
        assert!(import_stl(b"solid a\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1 0 0\nvertex 0 1 0\nendloop\nendfacet\nendsolid a\n").is_some());
        for (name, back) in [("glb", import_gltf(&export_glb(&all))), ("fbx", import_fbx(&export_fbx(&all)))] {
            let back = back.unwrap_or_else(|| panic!("{name}"));
            assert_eq!(back.len(), 2, "{name}");
            assert!(same(&all[0], &back[0]), "{name}: {:?}", corners(&back[0]).first().map(|p| (p.x, p.y, p.z)));
            assert!(back[0].material.rgb.sub(o.material.rgb).len() < 1e-4, "{name}");
        }
        // Berkas rusak atau terpotong tidak boleh membuat panik.
        for data in [export_glb(&all), export_fbx(&all), export_stl(&all)] {
            for cut in (0..data.len()).step_by(data.len() / 97 + 1) {
                let _ = (import_gltf(&data[..cut]), import_fbx(&data[..cut]), import_stl(&data[..cut]));
                let mut bad = data.clone();
                bad[cut] ^= 0xFF;
                let _ = (import_gltf(&bad), import_fbx(&bad), import_stl(&bad));
            }
        }
        let dir = std::env::temp_dir();
        std::fs::write(dir.join("uji.glb"), export_glb(&all)).unwrap();
        std::fs::write(dir.join("uji.fbx"), export_fbx(&all)).unwrap();
        std::fs::write(dir.join("uji.stl"), export_stl(&all)).unwrap();
        // zlib dengan blok Huffman tetap.
        assert_eq!(inflate(&[0x78, 0x9c, 0x4b, 0x4c, 0x4a, 0x4e, 0x44, 0x42, 0, 0, 0, 0, 0], 100).map(|v| v[..3].to_vec()), Some(b"abc".to_vec()));
    }

    #[test]
    fn latar_dan_pendar() {
        let b = Backdrop { solid: true, color: v3(0.1, 0.2, 0.3), floor: false, bloom: 2.0, blur: 4, aperture: 0.1, focus: 3.0, fog: 0.5, mist: 1.5, clouds: 0.25, rain: 0.75, fog_color: v3(0.5, 0.6, 0.7), fog_aniso: 0.5 };
        let back = Backdrop::load(&b.save());
        assert!(back.solid && !back.floor && back.bloom == 2.0 && back.color.sub(b.color).len() < 1e-4);
        let (w, h) = (64, 64);
        let mut pixels = vec![0u8; w * h * 4];
        let mut excess = vec![0.0; w * h * 3];
        for y in 28..36 {
            for x in 28..36 {
                excess[(y * w + x) * 3 + 2] = 4.0;
            }
        }
        bloom(&mut pixels, &excess, w, h, 1.0);
        // Biru melebar ke luar sumber, merah tetap nol.
        assert!(pixels[(32 * w + 40) * 4 + 2] > 0 && pixels[(32 * w + 40) * 4] == 0);
        assert_eq!(pixels[2], 0);
    }

    #[test]
    fn sebar_acak_dan_turbulensi() {
        let mut o = Object::new(Shape::Cube);
        o.modifiers.push(Modifier::Scatter { count: 20, radius: 3.0, size: 0.1, vary: 0.5, seed: 4, flat: false });
        let all = vec![o];
        let a = evaluate(&all, 0);
        assert_eq!(a.faces.len(), 120);
        assert!(a.verts.iter().all(|p| p.len() < 3.3));
        assert!(a.verts.iter().zip(&evaluate(&all, 0).verts).all(|(x, y)| x.sub(*y).len() == 0.0));
        let back = load(&save(&all)).unwrap();
        assert!(back[0].modifiers == all[0].modifiers);
        // Berkas lama dengan tiga angka fisika tetap terbaca.
        let mut e = Object::new(Shape::Plane);
        e.phys = Phys::new(PhysKind::Emitter);
        e.phys.set(4, 8.0);
        let text = save(&[e.clone()]);
        assert!(load(&text).unwrap()[0].phys.p == e.phys.p);
        let old = text.lines().map(|l| if l.starts_with("ph ") { "ph 5 60 3 2" } else { l }).collect::<Vec<_>>().join("\n");
        assert!(load(&(old + "\n")).unwrap()[0].phys.p == Phys::new(PhysKind::Emitter).p);
        let mut w = World::new(&[e.clone()]);
        for _ in 0..48 {
            w.step(&[e.clone()], 24);
        }
        let frame = w.frame(&[e]);
        assert!(matches!(&frame[0].1, Pose::Mesh(v, _) if v.len() > 100 && v.iter().all(|p| p.len().is_finite() && p.len() < 40.0)));
    }

    #[test]
    fn dope_dan_auto_key() {
        let mut o = Object::new(Shape::Cube);
        for (f, x) in [(1, 0.0), (10, 1.0), (20, 2.0)] {
            o.pos.x = x;
            o.set_key(f);
        }
        // Geser dua key bersamaan ke posisi yang saling bertindih.
        o.shift_blocks(&[1, 10].into_iter().collect(), 9);
        assert_eq!(o.block_frames().into_iter().collect::<Vec<_>>(), [10, 19, 20]);
        o.animate(19.0);
        assert_eq!(o.pos.x, 1.0);
        let block = o.copy_block(19).unwrap();
        o.put_block(30, &block);
        o.remove_block(19);
        assert_eq!(o.block_frames().into_iter().collect::<Vec<_>>(), [10, 20, 30]);
        assert!(o.copy_block(5).is_none());
        let before = o.key_state();
        assert!(!o.auto_key(&before, 40));
        o.pos.y = 3.0;
        assert!(o.auto_key(&before, 40) && o.block_frames().contains(&40));
    }

    #[test]
    fn ik_mencapai_target() {
        let mut a = Armature::new();
        let third = a.extrude(1).unwrap();
        let id = Affine::IDENTITY;
        assert_eq!(a.chain(third, 2), [third, 1]);
        // Rantai lurus ditarik lurus ke dalam: harus tetap menekuk dan sampai.
        for target in [v3(0.0, 1.0, 0.0), v3(1.5, 0.5, 0.0), v3(-1.0, 0.0, 1.0)] {
            let mut b = a.clone();
            b.reach(&id, third, target, 3);
            let tip = b.posed()[third].1;
            assert!(tip.sub(target).len() < 0.02, "{} {} {}", tip.x, tip.y, tip.z);
        }
        // Tulang di luar rantai tidak ikut berputar; target terlalu jauh berakhir lurus ke arahnya.
        let mut b = a.clone();
        b.reach(&id, third, v3(9.0, 0.0, 0.0), 2);
        assert!(b.bones[0].rot.len() == 0.0);
        let p = b.posed();
        let reach = p[third].1.sub(p[1].0);
        assert!(reach.len() > 1.99 && reach.norm().dot(v3(9.0, 0.0, 0.0).sub(p[1].0).norm()) > 0.999);
    }

    #[test]
    fn key_tampilan() {
        let mut o = Object::new(Shape::Cube);
        o.material.emission = 0.0;
        o.key_look(1);
        o.material.emission = 10.0;
        o.material.rgb = v3(1.0, 0.0, 0.0);
        o.key_look(11);
        o.animate(6.0);
        assert!((o.material.emission - 5.0).abs() < 1e-3);
        let back = load(&save(&[o.clone()])).unwrap();
        assert!(back[0].look_keys.len() == 2 && back[0].look_keys[1].1 == o.look_keys[1].1);
        o.shift_blocks(&[11].into_iter().collect(), 5);
        assert_eq!(o.block_frames().into_iter().collect::<Vec<_>>(), [1, 16]);
        // Key + ikut menyimpan tampilan hanya bila sudah dianimasikan.
        o.key_all(20);
        assert_eq!(o.look_keys.len(), 3);
        let mut plain = Object::new(Shape::Cube);
        plain.key_all(1);
        assert!(plain.look_keys.is_empty());
        let before = plain.key_state();
        plain.material.alpha = 0.5;
        assert!(plain.auto_key(&before, 5) && plain.look_keys.len() == 1);
        let mut cam = Object::new_camera();
        cam.key_look(1);
        cam.camera = Some(100.0);
        cam.key_look(3);
        cam.animate(2.0);
        assert!(cam.camera.is_some_and(|l| (l - 71.5).abs() < 1e-3));
    }

    #[test]
    fn suasana_angin_dan_air() {
        let mut tree = Object::new(Shape::Cylinder);
        assert_eq!(tree.shading, Shading::Auto);
        tree.pos = v3(0.0, 1.0, 0.0);
        tree.sway = 1.0;
        tree.water = 0.5;
        let mut list = vec![tree];
        // Tanpa Force Field, objek lentur tetap diam.
        assert!(modifier::evaluate(&list, 0).verts == Object::new(Shape::Cylinder).verts);
        list.push(Object::new_wind());
        assert!((atmosphere::wind_force(&list).len() - 1.0).abs() < 1e-4);
        let got = load(&save(&list)).unwrap();
        assert_eq!(got[1].wind, Some(1.0));
        assert_eq!((got[0].sway, got[0].water), (1.0, 0.5));
        let at = |list: &mut Vec<Object>, frame: f32| {
            list[0].animate(frame);
            modifier::evaluate(list, 0).verts
        };
        let (a, b) = (at(&mut list, 1.0), at(&mut list, 25.0));
        // Pangkal di tanah diam, puncak bergoyang.
        assert!(a[0].sub(b[0]).len() < 1e-5);
        assert!(a[SEG].sub(b[SEG]).len() > 0.02);
        // Kabut memudarkan warna, hujan hanya ada bila diatur.
        let black = atmosphere::fog(V3::ZERO, v3(0.0, 1.0, 0.0), v3(1.0, 0.0, 0.0), 30.0, 0.8, 0.0, v3(1.0, 1.0, 1.0), 0.0, &[], 0.0);
        assert!(black.x > 0.5);
        let streaks = |amount: f32| (0..4000).filter(|i| atmosphere::rain_streak((i % 200) as f32, (i / 200 * 17) as f32, 360.0, amount, 0.0) > 0.0).count();
        assert!(streaks(0.0) == 0 && streaks(1.0) > 0);
        assert!(atmosphere::ripple(V3::ZERO, v3(0.0, 0.0, 1.0), 0.0, 0.0).y > 0.9);
    }

    #[test]
    fn objek_volume() {
        let mut fog = Object::new(Shape::Cube);
        fog.volume = 2.0;
        fog.material.rgb = v3(1.0, 0.0, 0.0);
        let got = load(&save(std::slice::from_ref(&fog))).unwrap();
        assert_eq!((got[0].volume, got[0].volume_noise), (2.0, 0.0));
        let picture = |objects: &[Object]| {
            let cam = Camera { target: V3::ZERO, yaw: 0.0, pitch: 0.0, dist: 8.0, ortho: false, zoom: 1.2 };
            let mut t = Tracer::new(objects, cam, 32, 32);
            t.backdrop = Backdrop { solid: true, color: V3::ZERO, floor: false, ..Backdrop::default() };
            while t.row < t.height {
                t.render_row();
            }
            let i = (16 * 32 + 16) * 4;
            [t.pixels[i], t.pixels[i + 1], t.pixels[i + 2]]
        };
        // Isi volume mewarnai latar hitam; hijau dan biru tetap nol.
        let middle = picture(&[fog]);
        assert!(middle[0] > 10 && middle[1] == 0 && middle[2] == 0);
    }

    #[test]
    fn volume_bayangan_anisotropy_node() {
        assert!((atmosphere::phase(0.3, 0.0) - 1.0).abs() < 1e-5);
        assert!(atmosphere::phase(1.0, 0.6) > 1.0 && atmosphere::phase(-1.0, 0.6) < 1.0);
        let mut fog = Object::new(Shape::Cube);
        fog.volume = 2.0;
        fog.pos = v3(0.0, 3.0, 0.0);
        let mut sun = Object::new_light(true);
        sun.rot = V3::ZERO;
        let cam = Camera { target: V3::ZERO, yaw: 0.0, pitch: 1.2, dist: 8.0, ortho: false, zoom: 1.2 };
        let picture = |objects: &[Object]| {
            let mut t = Tracer::new(objects, cam, 32, 32);
            t.backdrop = Backdrop { bloom: 0.0, ..Backdrop::default() };
            while t.row < t.height {
                t.render_row();
            }
            t.pixels.iter().map(|&p| p as u64).sum::<u64>()
        };
        // Kubus kabut di luar pandangan tetap menggelapkan lantai.
        let small = Camera { zoom: 6.0, ..cam };
        let floor = |objects: &[Object]| {
            let mut t = Tracer::new(objects, small, 8, 8);
            t.backdrop = Backdrop::default();
            while t.row < t.height {
                t.render_row();
            }
            t.pixels.iter().map(|&p| p as u64).sum::<u64>()
        };
        assert!(floor(&[sun.clone(), fog.clone()]) <= floor(&[sun.clone()]));
        // Node Value = 0 pada Density membuat volume hilang.
        let mut graph = NodeGraph::new();
        graph.nodes.push(Node::new(NodeKind::Value, 0.0, 0.0));
        graph.nodes[1].value = 0.0;
        assert!(graph.link(1, 0, 1));
        let mut empty = fog.clone();
        empty.pos = V3::ZERO;
        let full = empty.clone();
        empty.nodes = Some(graph);
        assert!(picture(&[empty]) == picture(&[]) && picture(&[full]) != picture(&[]));
    }

    #[test]
    fn angin_mendorong_kain() {
        let cloth = |wind: bool| {
            let mut o = Object::new(Shape::Plane);
            o.pos = v3(0.0, 4.0, 0.0);
            o.phys = Phys::new(PhysKind::Cloth);
            let mut list = vec![o];
            if wind {
                list.push(Object::new_wind());
            }
            let mut world = sim::World::new(&list);
            for _ in 0..12 {
                world.step(&list, 24);
            }
            match &world.frame(&list)[0].1 {
                sim::Pose::Mesh(v, _) => v.iter().map(|p| p.x).sum::<f32>() / v.len() as f32,
                _ => 0.0,
            }
        };
        // Angin bawaan bertiup ke arah +X.
        assert!(cloth(true) > cloth(false) + 0.05);
    }

    #[test]
    fn generator_alam() {
        for (kind, _) in NATURE_KINDS {
            let mut o = nature::object(kind, 5);
            assert!(!o.faces.is_empty() && o.faces.len() < 20_000, "{kind:?} {}", o.faces.len());
            assert!(o.faces.iter().all(|f| f.iter().all(|&k| k < o.verts.len())));
            // Seed sama = bentuk sama; seed lain = bentuk lain.
            assert!(o.verts == nature::object(kind, 5).verts);
            assert!(o.verts != nature::object(kind, 6).verts);
            let got = load(&save(std::slice::from_ref(&o))).unwrap();
            assert_eq!(got[0].nature, o.nature);
            let n = o.nature.unwrap();
            let leafy = matches!(kind, NatureKind::Pine | NatureKind::Tree);
            assert_eq!(n.second(o.faces.len() - 1), leafy);
            assert!(!n.second(0));
            // Ukuran diubah, mesh dibentuk ulang.
            let before = o.verts.iter().fold(0.0f32, |a, p| a.max(p.len()));
            o.nature.as_mut().unwrap().size = 2.0;
            nature::build(&mut o);
            assert!(o.verts.iter().fold(0.0f32, |a, p| a.max(p.len())) > before * 1.5);
        }
    }
}

#[cfg(test)]
mod sempurna {
    use super::*;

    fn run(m: Modifier, o: Object) -> Object {
        let mut o = o;
        o.id = 1;
        o.modifiers = vec![m];
        evaluate(&[o], 0)
    }

    fn sound(o: &Object) {
        assert!(!o.faces.is_empty());
        assert!(o.faces.iter().all(|f| f.len() >= 3 && f.iter().all(|&i| i < o.verts.len())));
        assert!(o.verts.iter().all(|p| p.x.is_finite() && p.y.is_finite() && p.z.is_finite()));
    }

    #[test]
    fn semua_modifier_baru_menghasilkan_mesh_utuh() {
        for kind in 0..MOD_EFFECTS.len() {
            for shape in [Shape::Cube, Shape::Sphere, Shape::Plane] {
                let m = Modifier::effect(kind);
                assert_eq!(Modifier::load(&m.save()), Some(m));
                sound(&run(m, Object::new(shape)));
            }
        }
    }

    #[test]
    fn modifier_mengubah_bentuk() {
        let sphere = Object::new(Shape::Sphere);
        let kind = |n: &str| MOD_EFFECTS.iter().position(|e| e.name == n).unwrap();
        let cube = run(Modifier::effect(kind("Bevel")), Object::new(Shape::Cube));
        assert!(cube.faces.len() > 6, "bevel {}", cube.faces.len());
        let less = run(Modifier::effect(kind("Decimate")), sphere.clone());
        assert!(less.faces.len() < sphere.faces.len() * 2 * 7 / 10);
        let wire = run(Modifier::effect(kind("Wireframe")), Object::new(Shape::Cube));
        assert_eq!(wire.faces.len(), 24);
    }

    #[test]
    fn lampu_spot_dan_area() {
        let mut spot = Object::new_light(false);
        spot.light = Some(Light { sun: false, power: 10.0, spot: 40.0, size: 0.0 });
        spot.pos = v3(0.0, 2.0, 0.0);
        let s = sources(&[spot.clone()])[0];
        assert!(s.at(V3::ZERO).1.x > 1.0, "di bawah sorot terang");
        assert_eq!(s.at(v3(3.0, 0.0, 0.0)).1.x, 0.0, "di luar kerucut gelap");
        spot.light = Some(Light { sun: false, power: 10.0, spot: 0.0, size: 2.0 });
        spot.id = 1;
        let back = load(&save(&[spot])).unwrap();
        assert_eq!(back[0].light.unwrap().size, 2.0);
    }
}

#[cfg(test)]
mod node_baru {
    use super::*;

    #[test]
    fn node_material_baru_tersambung_dan_tersimpan() {
        for &k in &MATERIAL_NODES {
            let mut g = NodeGraph::new();
            g.nodes.push(Node::new(NODE_KINDS[k], 0.0, 0.0));
            assert!(g.link(1, 0, 0));
            let m = g.material(Object::new(Shape::Cube).material, [0.3, 0.3], v3(0.31, 0.72, 0.13), None);
            assert!(m.rgb.x.is_finite() && m.rgb.x >= 0.0);
        }
    }

    #[test]
    fn node_geometri_baru() {
        let apply = |kind: NodeKind| {
            let mut g = NodeGraph::geometry();
            g.nodes.push(Node::new(kind, 0.0, 0.0));
            assert!(kind.inputs().is_empty() || g.link(1, 2, 0));
            assert!(g.link(2, 0, 0));
            let mut o = Object::new(Shape::Cube);
            g.apply_geometry(&mut o);
            o
        };
        assert_eq!(apply(NodeKind::GeoArray).faces.len(), 18);
        assert_eq!(apply(NodeKind::GeoScatter).verts.len(), 40);
        assert_eq!(apply(NodeKind::GeoSolidify).faces.len(), 12);
        assert!(apply(NodeKind::GeoDelete).faces.len() < 6);
        for k in GEOMETRY_NODES.into_iter().skip(10) {
            apply(NODE_KINDS[k]);
        }
    }
}

#[cfg(test)]
mod sculpt_baru {
    use super::*;

    #[test]
    fn dyntopo_menambah_titik_tanpa_lubang() {
        let mut o = Object::new(Shape::Cube);
        let before = o.verts.len();
        assert!(o.dyntopo(v3(0.0, 1.0, 0.0), 1.2, 0.6));
        assert!(o.dyntopo(v3(0.0, 1.0, 0.0), 1.2, 0.4));
        assert!(o.verts.len() > before);
        assert!(boundary(&o.faces).is_empty(), "mesh harus tetap tertutup");
    }

    #[test]
    fn semua_kuas_tambahan_aman() {
        for brush in MORE_BRUSHES {
            let mut o = Object::new(Shape::Sphere);
            o.sculpt(v3(0.0, 1.0, 0.0), Dab { brush, radius: 0.8, strength: 0.3, invert: false, mirror: [true, false, false] });
            assert!(o.verts.iter().all(|p| p.x.is_finite() && p.len() < 5.0), "{}", brush.name());
        }
    }
}

#[cfg(test)]
mod uv_baru {
    use super::*;

    fn inside(o: &Object) -> bool {
        o.has_uv() && o.uv.iter().flatten().all(|c| c.iter().all(|v| v.is_finite() && *v >= -0.01 && *v <= 1.01))
    }

    #[test]
    fn unwrap_mengikuti_seam() {
        let mut cube = Object::new(Shape::Cube);
        assert!(!cube.unwrap_seams(), "kubus tanpa seam tertutup");
        cube.seams = cube.edges().into_iter().collect();
        assert!(cube.unwrap_seams());
        assert!(inside(&cube));
        let mut plane = Object::new(Shape::Plane);
        assert!(plane.unwrap_seams());
        assert!(inside(&plane));
        // Bidang persegi harus tetap persegi (sudut terjaga).
        let u = &plane.uv[0];
        let side = |a: usize, b: usize| (u[a][0] - u[b][0]).hypot(u[a][1] - u[b][1]);
        assert!((side(0, 1) - side(1, 2)).abs() < 0.02, "{u:?}");
        cube.id = 1;
        assert_eq!(load(&save(&[cube.clone()])).unwrap()[0].seams, cube.seams);
    }

    #[test]
    fn proyeksi_kubus_dan_silinder() {
        for cylinder in [false, true] {
            let mut o = Object::new(Shape::Cylinder);
            o.unwrap_project(cylinder);
            assert!(o.has_uv() && o.uv.iter().flatten().all(|c| c[0].is_finite() && c[1].is_finite()));
        }
    }
}

#[cfg(test)]
mod ik_dan_sim {
    use super::*;

    #[test]
    fn tulang_mengikuti_objek_target() {
        let mut arm = Object::empty("Rig");
        arm.id = 1;
        arm.armature = Some(Armature::new());
        let mut goal = Object::new(Shape::Cube);
        goal.id = 2;
        goal.pos = v3(1.0, 0.5, 0.0);
        arm.armature.as_mut().unwrap().bones[1].ik = Some((2, 2));
        let mut all = vec![arm, goal];
        apply_pins(&mut all);
        let tip = all[0].armature.as_ref().unwrap().posed()[1].1;
        assert!(tip.sub(v3(1.0, 0.5, 0.0)).len() < 0.05, "{tip:?}");
        let back = load(&save(&all)).unwrap();
        assert_eq!(back[0].armature.as_ref().unwrap().bones[1].ik, Some((2, 2)));
    }

    #[test]
    fn cloth_bertekanan_dan_tabrakan_diri_stabil() {
        let mut ball = Object::new(Shape::Sphere);
        ball.id = 1;
        ball.pos = v3(0.0, 3.0, 0.0);
        ball.phys = Phys::new(PhysKind::Cloth);
        ball.phys.set(3, 10.0);
        ball.phys.set(4, 1.0);
        let all = vec![ball];
        let mut world = World::new(&all);
        for _ in 0..48 {
            world.step(&all, 24);
        }
        let frame = world.frame(&all);
        assert_eq!(frame.len(), 1);
    }
}

#[cfg(test)]
mod uji_multires {
    use super::*;

    fn cube() -> Object {
        let (v, f) = (
            (0..8).map(|k| v3((k & 1) as f32 - 0.5, (k >> 1 & 1) as f32 - 0.5, (k >> 2) as f32 - 0.5)).collect::<Vec<_>>(),
            [[0, 4, 6, 2], [1, 3, 7, 5], [0, 1, 5, 4], [2, 6, 7, 3], [0, 2, 3, 1], [4, 5, 7, 6]].iter().map(|f| f.to_vec()).collect::<Vec<Vec<usize>>>(),
        );
        let mut o = Object::empty("Kubus");
        (o.verts, o.faces) = (v, f);
        o
    }

    #[test]
    fn detail_bertahan_dan_ikut_level_bawah() {
        let mut o = cube();
        o.multires_add().unwrap();
        o.multires_add().unwrap();
        assert_eq!(o.faces.len(), 96);
        let smooth = o.verts.clone();
        o.verts[20] = o.verts[20].mul(1.3);
        let sculpted = o.verts.clone();
        o.multires_level(0).unwrap();
        assert_eq!(o.faces.len(), 6);
        o.multires_level(2).unwrap();
        for (a, b) in o.verts.iter().zip(&sculpted) {
            assert!(a.sub(*b).len() < 1e-4);
        }
        assert!(o.verts[20].sub(smooth[20]).len() > 0.05);
        // Membesarkan mesh dasar ikut membawa detail.
        o.multires_level(0).unwrap();
        o.verts.iter_mut().for_each(|p| *p = p.mul(2.0));
        o.multires_level(2).unwrap();
        assert!(o.verts[20].len() > sculpted[20].len() * 1.6);
        // Simpan lalu buka lagi.
        o.multires_level(1).unwrap();
        let mut back = load(&save(&[o.clone()])).unwrap().remove(0);
        assert_eq!(back.multires.as_ref().map(|m| (m.level(), m.top())), Some((1, 2)));
        back.multires_level(2).unwrap();
        o.multires_level(2).unwrap();
        for (a, b) in back.verts.iter().zip(&o.verts) {
            assert!(a.sub(*b).len() < 1e-3);
        }
        o.multires_level(1).unwrap();
        o.multires_delete_higher().unwrap();
        assert_eq!(o.multires.as_ref().unwrap().top(), 1);
    }

    #[test]
    fn topologi_berubah_dan_batas() {
        let mut o = cube();
        while o.multires_add().is_ok() {}
        assert!(o.faces.len() <= MULTIRES_LIMIT && o.faces.len() >= 6000);
        o.faces.pop();
        assert!(o.multires_level(0).is_err());
        assert!(o.multires.is_none());
    }
}

#[cfg(test)]
mod uji_simulasi_baru {
    use super::*;

    #[test]
    fn keran_mengisi_wadah_dan_medan_gaya() {
        let mut keran = Object::new_wind();
        (keran.wind, keran.pos) = (None, v3(0.0, 2.0, 0.0));
        keran.verts = vec![v3(-0.3, 0.0, -0.3), v3(0.3, 0.0, -0.3), v3(0.3, 0.0, 0.3), v3(-0.3, 0.0, 0.3)];
        keran.faces = vec![vec![0, 1, 2, 3]];
        keran.rot = V3::ZERO;
        keran.phys = Phys::new(PhysKind::Fluid);
        (keran.phys.p[3], keran.phys.p[5]) = (200.0, 0.3);
        let list = vec![keran];
        let mut world = World::new(&list);
        for _ in 0..48 {
            world.step(&list, 24);
        }
        let out = world.frame(&list);
        let Pose::Mesh(verts, faces) = &out[0].1 else { panic!("bukan mesh") };
        assert!(!faces.is_empty());
        assert!(verts.iter().all(|p| p.x.is_finite() && p.y >= 0.0 && p.y < 3.0));
        assert!(verts.iter().any(|p| p.y < 0.5), "air sampai ke lantai");

        let mut dorong = Object::new_wind();
        dorong.field = 1;
        let fields = atmosphere::Fields::new(&[dorong.clone()]);
        assert!(fields.at(v3(1.0, 0.0, 0.0)).x > 0.5);
        assert!(atmosphere::wind_force(&[dorong.clone()]).len() < 1e-6);
        dorong.field = 2;
        assert_eq!(load(&save(&[dorong])).unwrap()[0].field, 2);
    }
}

#[cfg(test)]
mod uji_node_tambahan {
    use super::*;

    #[test]
    fn node_material_baru() {
        let mut g = NodeGraph::new();
        for &k in MATERIAL_NODES.iter() {
            let kind = NODE_KINDS[k];
            let mut graph = NodeGraph::new();
            graph.nodes.push(Node::new(kind, 0.0, 0.0));
            assert!(graph.link(1, 0, 0), "{}", kind.name());
            let m = graph.material(Material::default(), [0.3, 0.6], v3(0.2, 0.4, 0.7), None);
            assert!(m.rgb.x.is_finite() && m.rgb.y.is_finite() && m.rgb.z.is_finite(), "{}", kind.name());
        }
        // Setiap mode Math, Mix, dan Vector Math menghasilkan angka yang sah.
        for kind in [NodeKind::Math, NodeKind::Mix, NodeKind::VectorMath] {
            for op in 0..kind.ops().len() {
                let mut graph = NodeGraph::new();
                graph.nodes.push(Node::new(kind, 0.0, 0.0));
                graph.nodes[1].op = op as u8;
                assert!(graph.link(1, 0, 0));
                let c = graph.material(Material::default(), [0.3, 0.6], v3(0.2, 0.4, 0.7), None).rgb;
                assert!(c.x.is_finite() && c.y.is_finite() && c.z.is_finite(), "{} {op}", kind.name());
            }
        }
        // Koordinat -> Mapping -> Noise, dan Emission.
        g.nodes.push(Node::new(NodeKind::Noise, 0.0, 0.0));
        g.nodes.push(Node::new(NodeKind::Mapping, 0.0, 0.0));
        g.nodes.push(Node::new(NodeKind::Coordinate, 0.0, 0.0));
        assert!(g.link(3, 2, 0) && g.link(2, 1, 0) && g.link(1, 0, 0) && g.link(1, 0, 4));
        let p = v3(0.2, 0.4, 0.7);
        let before = g.material(Material::default(), [0.0; 2], p, None);
        g.nodes[2].color = v3(3.3, 1.1, 0.0);
        let after = g.material(Material::default(), [0.0; 2], p, None);
        assert!((before.rgb.x - after.rgb.x).abs() > 1e-4);
        assert!((after.emission - after.rgb.x).abs() < 1e-4);
        // Hue/Sat pada nilai tengah tidak mengubah warna.
        let mut h = NodeGraph::new();
        h.nodes.push(Node::new(NodeKind::HueSat, 0.0, 0.0));
        h.nodes[1].color = v3(1.0, 1.0, 1.0);
        h.nodes.push(Node::new(NodeKind::Rgb, 0.0, 0.0));
        h.nodes[2].color = v3(0.8, 0.3, 0.1);
        assert!(h.link(2, 1, 0) && h.link(1, 0, 0));
        assert!(h.material(Material::default(), [0.0; 2], p, None).rgb.sub(v3(0.8, 0.3, 0.1)).len() < 1e-4);
        // Berkas lama (16 angka) tetap terbaca, yang baru menyimpan lima masukan.
        let mut o = Object::new(Shape::Cube);
        o.nodes = Some(g.clone());
        let back = load(&save(&[o])).unwrap().remove(0);
        assert!(back.nodes.unwrap() == g);
        let mut old = NodeGraph { nodes: Vec::new() };
        assert!(old.load_node(&[0.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.5, 0.5, 0.0, -1.0, -1.0, -1.0, -1.0]).is_some());
    }

    #[test]
    fn node_geometri_baru() {
        let cube = Object::new(Shape::Cube);
        let run = |kind: NodeKind, set: &dyn Fn(&mut Node)| {
            let mut g = NodeGraph::geometry();
            let mut n = Node::new(kind, 0.0, 0.0);
            set(&mut n);
            n.inputs[0] = Some(1);
            if kind == NodeKind::GeoRandomInstance {
                n.inputs[1] = Some(1);
            }
            g.nodes.push(n);
            g.nodes[0].inputs[0] = Some(2);
            let mut o = cube.clone();
            g.apply_geometry(&mut o);
            assert!(o.faces.iter().flatten().all(|&k| k < o.verts.len()), "{}", kind.name());
            o
        };
        assert_eq!(run(NodeKind::GeoElements, &|_| {}).verts.len(), cube.faces.iter().map(Vec::len).sum::<usize>());
        let dual = run(NodeKind::GeoDual, &|_| {});
        assert_eq!((dual.verts.len(), dual.faces.len()), (cube.faces.len(), cube.verts.len()));
        assert!((0..dual.faces.len()).all(|f| dual.normal(f).dot(dual.center(f)) > 0.0), "dual menghadap keluar");
        assert!(run(NodeKind::GeoMerge, &|n| n.value = 10.0).verts.len() < 3);
        assert_eq!(run(NodeKind::GeoBounds, &|_| {}).faces.len(), 6);
        assert_eq!(run(NodeKind::GeoRandomInstance, &|_| {}).faces.len(), cube.verts.len() * cube.faces.len());
        // Node gelombang kedua.
        let faces = cube.faces.len();
        assert_eq!(run(NodeKind::GeoInset, &|_| {}).faces.len(), faces * 5);
        assert_eq!(run(NodeKind::GeoSimple, &|_| {}).faces.len(), faces * 4);
        assert_eq!(run(NodeKind::GeoRadial, &|_| {}).faces.len(), faces * 6);
        assert_eq!(run(NodeKind::GeoGrid, &|_| {}).faces.len(), 64);
        let hull = run(NodeKind::GeoHull, &|_| {});
        assert_eq!((hull.verts.len(), hull.faces.len()), (8, 12));
        assert!((0..hull.faces.len()).all(|f| hull.normal(f).dot(hull.center(f)) > 0.0), "hull menghadap keluar");
        let cut = run(NodeKind::GeoSeparate, &|n| (n.op, n.value) = (2, 0.0));
        assert!(cut.faces.len() < faces && !cut.faces.is_empty());
        for kind in [NodeKind::GeoFlip, NodeKind::GeoPolygon, NodeKind::GeoFaceInstance, NodeKind::GeoFill, NodeKind::GeoBoolean] {
            run(kind, &|_| {});
        }
        // Kubus tanpa satu muka ditutup lagi.
        let mut g = NodeGraph::geometry();
        g.nodes.push(Node::new(NodeKind::GeoFill, 0.0, 0.0));
        g.nodes[2].inputs[0] = Some(1);
        g.nodes[0].inputs[0] = Some(2);
        let mut open = cube.clone();
        open.faces.pop();
        g.apply_geometry(&mut open);
        assert_eq!(open.faces.len(), faces);
        assert!(open.normal(faces - 1).dot(open.center(faces - 1)) > 0.0);
        for op in 0..NodeKind::GeoEffect.ops().len() {
            assert_eq!(NodeKind::GeoEffect.ops()[op], MOD_EFFECTS[op].name);
            let out = run(NodeKind::GeoEffect, &|n| {
                n.op = op as u8;
                n.value = MOD_EFFECTS[op].knobs.first().map_or(0.0, |k| k.1);
                n.value2 = MOD_EFFECTS[op].knobs.get(1).map_or(0.0, |k| k.1);
            });
            assert!(!out.verts.is_empty(), "{}", MOD_EFFECTS[op].name);
        }
    }
}

#[cfg(test)]
mod uji_multires_data {
    use super::*;

    #[test]
    fn mask_uv_bobot_dan_shape_ikut_pindah_level() {
        let mut o = Object::new(Shape::Cube);
        o.skin = Some(Skin { armature: 7, weights: vec![vec![1.0; o.verts.len()], vec![0.0; o.verts.len()]] });
        o.add_shape();
        o.shapes[0].verts[0] = o.shapes[0].verts[0].mul(2.0);
        o.multires_add().unwrap();
        o.multires_add().unwrap();
        let count = o.verts.len();
        let skin = o.skin.as_ref().unwrap();
        assert!(skin.weights.iter().all(|w| w.len() == count));
        assert_eq!(o.shapes[0].verts.len(), count);
        assert!(o.shapes[0].verts[0].sub(o.verts[0]).len() > 0.3);
        // Detail di level 2: mask, bobot, shape, dan UV.
        let last = count - 1;
        o.mask = vec![0.0; count];
        o.mask[last] = 1.0;
        o.skin.as_mut().unwrap().weights[0][last] = 0.25;
        o.shapes[0].verts[last] = o.shapes[0].verts[last].add(v3(0.0, 0.5, 0.0));
        o.uv = o.faces.iter().enumerate().map(|(i, f)| f.iter().map(|&k| [(k % 7) as f32 / 7.0, (i % 5) as f32 / 5.0]).collect()).collect();
        let uv = o.uv.clone();
        o.multires_level(0).unwrap();
        assert!(o.has_uv(), "UV tetap ada di level 0");
        let saved = load(&save(&[o.clone()])).unwrap().remove(0);
        for (mut x, from_file) in [(o, false), (saved, true)] {
            x.multires_level(2).unwrap();
            assert!(from_file || x.mask[last] > 0.99);
            assert!((x.skin.as_ref().unwrap().weights[0][last] - 0.25).abs() < 1e-4);
            assert!((x.shapes[0].verts[last].sub(x.verts[last]).y - 0.5).abs() < 1e-3);
            assert_eq!(x.uv.len(), uv.len());
            assert!(x.uv.iter().flatten().zip(uv.iter().flatten()).all(|(a, b)| (a[0] - b[0]).abs() < 1e-4 || from_file), "UV utuh");
            // Edit di level rendah menambah, tidak menimpa detail.
            x.multires_level(0).unwrap();
            x.skin.as_mut().unwrap().weights[1][0] = 0.5;
            x.multires_level(2).unwrap();
            assert!((x.skin.as_ref().unwrap().weights[0][last] - 0.25).abs() < 1e-4);
            assert!((x.skin.as_ref().unwrap().weights[1][0] - 0.5).abs() < 1e-4);
        }
    }
}

#[cfg(test)]
mod uji_fluid_flip {
    use super::*;

    #[test]
    fn air_mengendap_datar_dan_volumenya_terjaga() {
        let mut o = Object::new(Shape::Cube);
        o.pos = v3(0.0, 2.0, 0.0);
        o.phys = Phys::new(PhysKind::Fluid);
        o.phys.p[1] = 0.5;
        let list = vec![o];
        let mut world = World::new(&list);
        let start = std::time::Instant::now();
        for _ in 0..72 {
            world.step(&list, 24);
        }
        let t = std::time::Instant::now();
        let shown = world.frame(&list);
        let Pose::Mesh(v, f) = &shown[0].1 else { panic!("bukan mesh") };
        println!("permukaan {} titik {} muka {:?}", v.len(), f.len(), t.elapsed());
        let (count, top, spread, mean_y) = world.fluid_stats();
        println!("partikel {count}, puncak {top:.2}, lebar {spread:.2}, tinggi rata {mean_y:.2}, {:?}/frame", start.elapsed() / 72);
        // Kubus 2x2x2 (8 satuan) di wadah 3x3 = tinggi air 0.9, rata-rata 0.45.
        assert!(count > 3000);
        assert!(spread > 2.7 && spread <= 3.01, "menyebar ke dinding: {spread}");
        assert!(mean_y > 0.3 && mean_y < 0.65, "volume terjaga: {mean_y}");
    }
}

#[cfg(test)]
mod uji_cekung_dan_buih {
    use super::*;

    /// Mangkuk tebal terbuka ke atas: dinding luar 1.0, rongga 0.8.
    fn bowl() -> Object {
        let mut o = Object::new(Shape::Cube);
        o.verts.clear();
        for (r, y) in [(1.0, 0.0), (1.0, 1.2), (0.8, 1.2), (0.8, 0.25)] {
            for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                o.verts.push(v3(x * r, y, z * r));
            }
        }
        o.faces = vec![vec![0, 1, 2, 3], vec![12, 13, 14, 15]];
        for ring in 0..3 {
            for k in 0..4 {
                let (a, b) = (ring * 4 + k, ring * 4 + (k + 1) % 4);
                o.faces.push(vec![a, b, b + 4, a + 4]);
            }
        }
        o.pos = V3::ZERO;
        o.phys = Phys::new(PhysKind::Passive);
        o
    }

    fn water() -> Object {
        let mut o = Object::new(Shape::Cube);
        o.pos = v3(0.0, 1.8, 0.0);
        for p in &mut o.verts {
            *p = p.mul(0.5);
        }
        o.phys = Phys::new(PhysKind::Fluid);
        o.phys.p[0] = 0.16;
        o
    }

    #[test]
    fn air_tertampung_di_mangkuk() {
        let list = vec![bowl(), water()];
        let mut world = World::new(&list);
        let start = std::time::Instant::now();
        for _ in 0..96 {
            world.step(&list, 24);
        }
        let pts = world.fluid_points();
        let inside = pts.iter().filter(|p| p.x.abs() < 0.85 && p.z.abs() < 0.85 && p.y > 0.15 && p.y < 1.25).count();
        println!("di dalam {inside}/{}, {:?}/frame", pts.len(), start.elapsed() / 96);
        assert!(pts.len() > 500);
        assert!(inside * 100 > pts.len() * 90, "{inside}/{}", pts.len());
    }

    #[test]
    fn buih_muncul_saat_air_jatuh_lalu_hilang() {
        let mut foam = Object::new(Shape::Cube);
        foam.phys = Phys::new(PhysKind::Foam);
        let mut air = water();
        air.pos.y = 3.0;
        let list = vec![air, foam];
        let mut world = World::new(&list);
        let mut peak = 0;
        for _ in 0..48 {
            world.step(&list, 24);
            peak = peak.max(world.foam_count());
        }
        assert!(peak > 50 && peak <= 2500, "{peak}");
        for _ in 0..240 {
            world.step(&list, 24);
        }
        println!("puncak {peak}, sisa {}", world.foam_count());
        assert!(world.foam_count() < peak / 4);
        let back = load(&save(&list)).unwrap();
        assert!(back[1].phys.kind == PhysKind::Foam);
    }
}

#[cfg(test)]
mod uji_cadangan {
    use super::*;

    #[test]
    fn ekspor_dan_impor_proyek() {
        let root = std::env::temp_dir().join(format!("xelo-cadangan-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let lib = project::Library::new(root.join("data"));
        let folder = root.join("Cadangan");
        let text = save(&[Object::new(Shape::Cube)]);
        lib.write("Rumah", &text).unwrap();
        let first = lib.export("Rumah", &folder).unwrap();
        assert_eq!(lib.export("Rumah", &folder).unwrap(), first, "isi sama tidak digandakan");
        lib.write("Rumah", &save(&[])).unwrap();
        let second = lib.export("Rumah", &folder).unwrap();
        assert!(second != first && std::fs::read_to_string(&first).unwrap() == text, "cadangan lama utuh");
        assert_eq!(lib.import(&first).unwrap(), "Rumah 2");
        assert_eq!(lib.read("Rumah 2").unwrap(), text);
        std::fs::write(folder.join("salah.xelo"), "bukan proyek").unwrap();
        assert!(lib.import(&folder.join("salah.xelo")).is_err());
        assert_eq!(lib.list().len(), 2);
        std::fs::remove_dir_all(&root).unwrap();
    }
}
