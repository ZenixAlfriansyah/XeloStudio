//! Simulasi: rigid body, cloth, fluid, dan particle. Semua dihitung di ruang dunia.

use super::*;
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum PhysKind {
    None,
    /// Rigid body yang bergerak.
    Active,
    /// Diam atau mengikuti animasi, menjadi penghalang.
    Passive,
    Cloth,
    Fluid,
    Emitter,
    /// Menampung buih dan cipratan dari semua cairan.
    Foam,
}

pub const PHYS_KINDS: [(&str, PhysKind); 7] = [
    ("Tidak ada", PhysKind::None),
    ("Rigid aktif", PhysKind::Active),
    ("Penghalang", PhysKind::Passive),
    ("Cloth", PhysKind::Cloth),
    ("Fluid", PhysKind::Fluid),
    ("Particle", PhysKind::Emitter),
    ("Buih", PhysKind::Foam),
];

impl PhysKind {
    /// (nama, bawaan, minimum, maksimum, langkah) tiap parameter.
    pub fn params(self) -> &'static [(&'static str, f32, f32, f32, f32)] {
        match self {
            PhysKind::None => &[],
            PhysKind::Active => &[("Massa", 1.0, 0.05, 100.0, 0.5), ("Pantulan", 0.2, 0.0, 0.95, 0.1), ("Gesekan", 0.5, 0.0, 2.0, 0.1), ("Redam gerak", 0.0, 0.0, 1.0, 0.1)],
            PhysKind::Passive => &[("Pantulan", 0.2, 0.0, 0.95, 0.1), ("Gesekan", 0.6, 0.0, 2.0, 0.1)],
            PhysKind::Cloth => &[("Kaku", 0.8, 0.05, 1.0, 0.1), ("Pin 0-3", 0.0, 0.0, 3.0, 1.0), ("Redam", 0.02, 0.0, 0.5, 0.02), ("Tekanan", 0.0, 0.0, 30.0, 2.0), ("Tabrakan diri", 0.0, 0.0, 1.0, 1.0), ("Kaku tekuk", 0.0, 0.0, 1.0, 0.1)],
            PhysKind::Fluid => &[("Ukuran detail", 0.22, 0.12, 0.6, 0.02), ("Lebar wadah", 1.5, 0.0, 10.0, 0.5), ("Kekentalan", 0.1, 0.0, 1.0, 0.1), ("Aliran masuk", 0.0, 0.0, 3000.0, 250.0), ("Laju awal", 2.0, 0.0, 8.0, 0.5), ("Tegangan muka", 0.0, 0.0, 1.0, 0.1)],
            PhysKind::Foam => &[("Jumlah", 1.0, 0.0, 4.0, 0.25), ("Umur (detik)", 1.5, 0.2, 8.0, 0.25), ("Ukuran", 0.025, 0.005, 0.1, 0.005)],
            PhysKind::Emitter => &[("Per detik", 60.0, 1.0, 500.0, 10.0), ("Kecepatan", 3.0, 0.0, 20.0, 0.5), ("Umur (detik)", 2.0, 0.1, 20.0, 0.5), ("Gravitasi", 1.0, -1.0, 2.0, 0.25), ("Turbulensi", 0.0, 0.0, 30.0, 1.0), ("Ukuran", 0.06, 0.01, 0.3, 0.01)],
        }
    }
}

pub const PHYS_PARAMS: usize = 6;

#[derive(Clone, Copy, PartialEq)]
pub struct Phys {
    pub kind: PhysKind,
    pub p: [f32; PHYS_PARAMS],
}

impl Default for Phys {
    fn default() -> Phys {
        Phys::new(PhysKind::None)
    }
}

impl Phys {
    pub fn new(kind: PhysKind) -> Phys {
        let mut p = [0.0; PHYS_PARAMS];
        for (k, x) in kind.params().iter().enumerate() {
            p[k] = x.1;
        }
        Phys { kind, p }
    }

    pub fn set(&mut self, k: usize, value: f32) {
        if let Some(x) = self.kind.params().get(k) {
            self.p[k] = value.clamp(x.2, x.3);
        }
    }
}

const GRAVITY: V3 = v3(0.0, -9.8, 0.0);
const MARGIN: f32 = 0.03;
const MAX_FLUID: usize = 9000;
const MAX_PARTICLES: usize = 1500;

/// Bilangan acak semu yang selalu sama untuk nomor yang sama.
pub(super) fn random(n: u32) -> f32 {
    let mut h = n.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    h = ((h >> ((h >> 28) + 4)) ^ h).wrapping_mul(277_803_737);
    ((h >> 22) ^ h) as f32 / u32::MAX as f32
}

// ---------- Bentuk cembung ----------

/// Penghalang cembung: titik, bidang muka, dan arah sisi di ruang dunia.
struct Convex {
    verts: Vec<V3>,
    /// (normal keluar, jarak)
    planes: Vec<(V3, f32)>,
    edges: Vec<V3>,
    center: V3,
    radius: f32,
}

fn add_direction(list: &mut Vec<V3>, d: V3) {
    if d.len() > 0.5 && !list.iter().any(|x| x.dot(d).abs() > 0.999) {
        list.push(d);
    }
}

impl Convex {
    fn new(verts: Vec<V3>, faces: &[Vec<usize>]) -> Convex {
        let n = verts.len().max(1) as f32;
        let center = verts.iter().fold(V3::ZERO, |a, &b| a.add(b)).mul(1.0 / n);
        let radius = verts.iter().map(|p| p.sub(center).len()).fold(0.0, f32::max);
        let mut planes: Vec<(V3, f32)> = Vec::new();
        let mut edges = Vec::new();
        for f in faces {
            let pts: Vec<V3> = f.iter().map(|&k| verts[k]).collect();
            let mut normal = newell(&pts).norm();
            if normal.len() < 0.5 {
                continue;
            }
            if normal.dot(pts[0].sub(center)) < 0.0 {
                normal = normal.mul(-1.0);
            }
            let d = verts.iter().map(|p| p.dot(normal)).fold(f32::MIN, f32::max);
            if !planes.iter().any(|x| x.0.dot(normal) > 0.999) {
                planes.push((normal, d));
            }
            // Cukup untuk benda bersudut; benda bulat tidak perlu sumbu sisi.
            if edges.len() <= 12 {
                for k in 0..pts.len() {
                    add_direction(&mut edges, pts[(k + 1) % pts.len()].sub(pts[k]).norm());
                }
            }
        }
        if edges.len() > 12 {
            edges.clear();
        }
        Convex { verts, planes, edges, center, radius }
    }

    fn span(&self, axis: V3) -> (f32, f32) {
        self.verts.iter().map(|p| p.dot(axis)).fold((f32::MAX, f32::MIN), |a, d| (a.0.min(d), a.1.max(d)))
    }

    /// Mendorong titik keluar bila berada di dalam.
    fn push_out(&self, p: V3, margin: f32) -> Option<(V3, V3)> {
        if self.planes.len() < 4 || p.sub(self.center).len() > self.radius + margin {
            return None;
        }
        let mut best = (V3::ZERO, f32::MIN);
        for &(n, d) in &self.planes {
            let s = p.dot(n) - d - margin;
            if s > 0.0 {
                return None;
            }
            if s > best.1 {
                best = (n, s);
            }
        }
        Some((p.sub(best.0.mul(best.1)), best.0))
    }
}

/// Selubung cembung 2D (monotone chain), berlawanan arah jarum jam.
fn hull2(mut p: Vec<[f32; 2]>) -> Vec<[f32; 2]> {
    p.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    p.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-4 && (a[1] - b[1]).abs() < 1e-4);
    if p.len() < 3 {
        return p;
    }
    let turn = |o: [f32; 2], a: [f32; 2], b: [f32; 2]| (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0]);
    let half = |it: &mut dyn Iterator<Item = [f32; 2]>| {
        let mut h: Vec<[f32; 2]> = Vec::new();
        for q in it {
            while h.len() >= 2 && turn(h[h.len() - 2], h[h.len() - 1], q) <= 1e-7 {
                h.pop();
            }
            h.push(q);
        }
        h.pop();
        h
    };
    let mut out = half(&mut p.iter().copied());
    out.extend(half(&mut p.iter().rev().copied()));
    out
}

/// Memotong `subject` dengan poligon cembung `clip`.
fn clip2(subject: &[[f32; 2]], clip: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let mut out = subject.to_vec();
    for k in 0..clip.len() {
        let (a, b) = (clip[k], clip[(k + 1) % clip.len()]);
        let side = |q: [f32; 2]| (b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0]);
        let input = std::mem::take(&mut out);
        for i in 0..input.len() {
            let (p, q) = (input[i], input[(i + 1) % input.len()]);
            let (sp, sq) = (side(p), side(q));
            if sp >= -1e-5 {
                out.push(p);
            }
            if (sp > 1e-5 && sq < -1e-5) || (sp < -1e-5 && sq > 1e-5) {
                let t = sp / (sp - sq);
                out.push([p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]);
            }
        }
    }
    out
}

struct Contact {
    point: V3,
    /// Dari A ke B.
    normal: V3,
    depth: f32,
}

/// Uji sumbu pemisah, lalu titik sentuh dari muka yang bertemu.
fn collide(a: &Convex, b: &Convex) -> Vec<Contact> {
    if a.center.sub(b.center).len() > a.radius + b.radius {
        return Vec::new();
    }
    let mut best = (f32::MAX, V3::ZERO);
    let faces = a.planes.iter().chain(&b.planes).map(|p| (p.0, 0.0));
    let crosses = a.edges.iter().flat_map(|&x| b.edges.iter().map(move |&y| (x.cross(y), 0.002)));
    // Sumbu sisi diberi sedikit denda supaya muka diutamakan.
    for (axis, bias) in faces.chain(crosses) {
        if axis.len() < 0.01 {
            continue;
        }
        let mut n = axis.norm();
        if n.dot(b.center.sub(a.center)) < 0.0 {
            n = n.mul(-1.0);
        }
        let overlap = a.span(n).1 - b.span(n).0;
        if overlap <= 0.0 {
            return Vec::new();
        }
        if overlap + bias < best.0 {
            best = (overlap + bias, n);
        }
    }
    let n = best.1;
    let (top, bottom) = (a.span(n).1, b.span(n).0);
    let depth = top - bottom;
    let u = n.cross(if n.x.abs() < 0.8 { v3(1.0, 0.0, 0.0) } else { v3(0.0, 1.0, 0.0) }).norm();
    let w = n.cross(u);
    let flat = |s: &Convex, at: f32| hull2(s.verts.iter().filter(|p| (p.dot(n) - at).abs() < 0.03).map(|p| [p.dot(u), p.dot(w)]).collect());
    let (pa, pb) = (flat(a, top), flat(b, bottom));
    let points = if pb.len() >= 3 {
        clip2(&pa, &pb)
    } else if pa.len() >= 3 {
        clip2(&pb, &pa)
    } else {
        let all: Vec<[f32; 2]> = pa.iter().chain(&pb).copied().collect();
        let k = all.len().max(1) as f32;
        vec![[all.iter().map(|p| p[0]).sum::<f32>() / k, all.iter().map(|p| p[1]).sum::<f32>() / k]]
    };
    let height = (top + bottom) * 0.5;
    points.into_iter().take(8).map(|p| Contact { point: u.mul(p[0]).add(w.mul(p[1])).add(n.mul(height)), normal: n, depth }).collect()
}

// ---------- Rigid body ----------

struct Body {
    object: usize,
    /// Titik relatif terhadap pusat massa, sudah diskalakan.
    local: Vec<V3>,
    faces: Vec<Vec<usize>>,
    /// Pusat massa relatif terhadap origin objek (sebelum diputar).
    offset: V3,
    scale: V3,
    pos: V3,
    /// Orientasi (kolom = sumbu lokal).
    turn: [V3; 3],
    vel: V3,
    spin: V3,
    inv_mass: f32,
    inv_inertia: V3,
    bounce: f32,
    friction: f32,
}

impl Body {
    fn rotate(&self, p: V3) -> V3 {
        self.turn[0].mul(p.x).add(self.turn[1].mul(p.y)).add(self.turn[2].mul(p.z))
    }

    fn world(&self) -> Vec<V3> {
        self.local.iter().map(|&p| self.pos.add(self.rotate(p))).collect()
    }

    /// Invers inersia di ruang dunia dikalikan vektor.
    fn inertia(&self, v: V3) -> V3 {
        let local = v3(v.dot(self.turn[0]) * self.inv_inertia.x, v.dot(self.turn[1]) * self.inv_inertia.y, v.dot(self.turn[2]) * self.inv_inertia.z);
        self.rotate(local)
    }

    fn velocity_at(&self, r: V3) -> V3 {
        self.vel.add(self.spin.cross(r))
    }

    fn impulse(&mut self, j: V3, r: V3) {
        if self.inv_mass > 0.0 {
            self.vel = self.vel.add(j.mul(self.inv_mass));
            self.spin = self.spin.add(self.inertia(r.cross(j)));
        }
    }

    fn integrate(&mut self, dt: f32) {
        self.pos = self.pos.add(self.vel.mul(dt));
        let speed = self.spin.len();
        if speed > 1e-6 {
            let axis = self.spin.mul(1.0 / speed);
            self.turn = self.turn.map(|c| rot_axis(c, axis, speed * dt));
            // Dijaga tetap tegak lurus.
            let x = self.turn[0].norm();
            let y = self.turn[1].sub(x.mul(x.dot(self.turn[1]))).norm();
            self.turn = [x, y, x.cross(y)];
        }
    }

    fn euler(&self) -> V3 {
        Affine { x: self.turn[0], y: self.turn[1], z: self.turn[2], t: V3::ZERO }.decompose().1
    }
}

struct Joint {
    a: usize,
    /// None = lantai.
    b: Option<usize>,
    ra: V3,
    rb: V3,
    normal: V3,
    depth: f32,
    bounce: f32,
    friction: f32,
    target: f32,
    pushed: f32,
    dragged: V3,
}

fn effective_mass(a: &Body, ra: V3, b: Option<&Body>, rb: V3, n: V3) -> f32 {
    let one = |x: &Body, r: V3| x.inv_mass + if x.inv_mass > 0.0 { x.inertia(r.cross(n)).cross(r).dot(n) } else { 0.0 };
    let k = one(a, ra) + b.map_or(0.0, |b| one(b, rb));
    if k > 1e-9 {
        1.0 / k
    } else {
        0.0
    }
}

fn step_bodies(bodies: &mut [Body], dt: f32) {
    for b in bodies.iter_mut().filter(|b| b.inv_mass > 0.0) {
        b.vel = b.vel.add(GRAVITY.mul(dt)).mul(0.999);
        b.spin = b.spin.mul(0.995);
    }
    let shapes: Vec<Convex> = bodies.iter().map(|b| Convex::new(b.world(), &b.faces)).collect();
    let mut joints = Vec::new();
    for i in 0..bodies.len() {
        let a = &bodies[i];
        if a.inv_mass > 0.0 {
            for &p in &shapes[i].verts {
                if p.y < 0.0 {
                    joints.push(Joint { a: i, b: None, ra: p.sub(a.pos), rb: V3::ZERO, normal: v3(0.0, -1.0, 0.0), depth: -p.y, bounce: a.bounce, friction: a.friction, target: 0.0, pushed: 0.0, dragged: V3::ZERO });
                }
            }
        }
        for j in i + 1..bodies.len() {
            let b = &bodies[j];
            if a.inv_mass == 0.0 && b.inv_mass == 0.0 {
                continue;
            }
            for c in collide(&shapes[i], &shapes[j]) {
                joints.push(Joint { a: i, b: Some(j), ra: c.point.sub(a.pos), rb: c.point.sub(b.pos), normal: c.normal, depth: c.depth, bounce: a.bounce.max(b.bounce), friction: (a.friction * b.friction).sqrt(), target: 0.0, pushed: 0.0, dragged: V3::ZERO });
            }
        }
    }
    let relative = |bodies: &[Body], c: &Joint| {
        let other = c.b.map_or(V3::ZERO, |j| bodies[j].velocity_at(c.rb));
        other.sub(bodies[c.a].velocity_at(c.ra))
    };
    for c in &mut joints {
        let closing = relative(bodies, c).dot(c.normal);
        let bounce = if closing < -1.0 { -closing * c.bounce } else { 0.0 };
        c.target = bounce.max((c.depth - 0.005).max(0.0) * 0.2 / dt);
    }
    for _ in 0..12 {
        for c in &mut joints {
            let n = c.normal;
            let mass = effective_mass(&bodies[c.a], c.ra, c.b.map(|j| &bodies[j]), c.rb, n);
            let change = (c.target - relative(bodies, c).dot(n)) * mass;
            let total = (c.pushed + change).max(0.0);
            let j = n.mul(total - c.pushed);
            c.pushed = total;
            bodies[c.a].impulse(j.mul(-1.0), c.ra);
            if let Some(b) = c.b {
                bodies[b].impulse(j, c.rb);
            }
            // Gesekan Coulomb.
            let v = relative(bodies, c);
            let slide = v.sub(n.mul(v.dot(n)));
            if slide.len() > 1e-6 {
                let t = slide.norm();
                let mass = effective_mass(&bodies[c.a], c.ra, c.b.map(|j| &bodies[j]), c.rb, t);
                let mut total = c.dragged.sub(t.mul(slide.len() * mass));
                let limit = c.friction * c.pushed;
                if total.len() > limit {
                    total = total.norm().mul(limit);
                }
                let j = total.sub(c.dragged);
                c.dragged = total;
                bodies[c.a].impulse(j.mul(-1.0), c.ra);
                if let Some(b) = c.b {
                    bodies[b].impulse(j, c.rb);
                }
            }
        }
    }
    for b in bodies.iter_mut().filter(|b| b.inv_mass > 0.0) {
        if b.vel.len() < 0.04 && b.spin.len() < 0.06 {
            b.vel = V3::ZERO;
            b.spin = V3::ZERO;
        }
        b.integrate(dt);
    }
}

// ---------- Cloth ----------

struct Cloth {
    object: usize,
    pos: Vec<V3>,
    old: Vec<V3>,
    pinned: Vec<bool>,
    /// (a, b, panjang, kekakuan)
    springs: Vec<(usize, usize, f32, f32)>,
    faces: Vec<Vec<usize>>,
}

impl Cloth {
    fn new(object: usize, verts: Vec<V3>, faces: Vec<Vec<usize>>, phys: Phys) -> Cloth {
        let mut links = std::collections::BTreeMap::new();
        let mut near: Vec<Vec<usize>> = vec![Vec::new(); verts.len()];
        for f in &faces {
            for k in 0..f.len() {
                let (a, b) = (f[k], f[(k + 1) % f.len()]);
                links.insert((a.min(b), a.max(b)), 1.0);
                near[a].push(b);
                near[b].push(a);
            }
            // Diagonal menahan geser.
            if f.len() == 4 {
                for (a, b) in [(f[0], f[2]), (f[1], f[3])] {
                    links.entry((a.min(b), a.max(b))).or_insert(0.6);
                }
            }
        }
        // Pegas lentur: tetangga dari tetangga yang segaris.
        for (mid, list) in near.iter().enumerate() {
            for &a in list {
                for &b in list {
                    let (x, y) = (verts[a].sub(verts[mid]).norm(), verts[b].sub(verts[mid]).norm());
                    if a < b && x.dot(y) < -0.9 {
                        links.entry((a, b)).or_insert(0.02 + phys.p[5] * 0.5);
                    }
                }
            }
        }
        let springs = links.into_iter().map(|((a, b), k)| (a, b, verts[a].sub(verts[b]).len(), k * phys.p[0])).collect();
        // Sisi "atas": paling tinggi, lalu paling belakang (-Z).
        let score = |p: V3| p.y * 1000.0 - p.z;
        let top = verts.iter().map(|&p| score(p)).fold(f32::MIN, f32::max);
        let edge: Vec<usize> = (0..verts.len()).filter(|&i| score(verts[i]) > top - 0.01).collect();
        let by_x = |a: &usize, b: &usize| verts[*a].x.total_cmp(&verts[*b].x);
        let mut pinned = vec![false; verts.len()];
        match phys.p[1].round() as u8 {
            1 => edge.iter().for_each(|&i| pinned[i] = true),
            2 => [edge.iter().copied().min_by(by_x), edge.iter().copied().max_by(by_x)].into_iter().flatten().for_each(|i| pinned[i] = true),
            3 => {
                for (sx, sz) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                    let corner = (0..verts.len()).max_by(|&a, &b| (verts[a].x * sx + verts[a].z * sz).total_cmp(&(verts[b].x * sx + verts[b].z * sz)));
                    if let Some(i) = corner {
                        pinned[i] = true;
                    }
                }
            }
            _ => {}
        }
        Cloth { object, old: verts.clone(), pos: verts, pinned, springs, faces }
    }

    /// Tekanan dari dalam: mendorong tiap muka ke arah normalnya (balon, bantal).
    fn inflate(&mut self, pressure: f32, dt: f32) {
        let mut push = vec![V3::ZERO; self.pos.len()];
        for f in &self.faces {
            let pts: Vec<V3> = f.iter().map(|&i| self.pos[i]).collect();
            let n = newell(&pts);
            for &i in f {
                push[i] = push[i].add(n);
            }
        }
        for i in 0..self.pos.len() {
            if !self.pinned[i] {
                self.pos[i] = self.pos[i].add(push[i].norm().mul(pressure * dt * dt));
            }
        }
    }

    /// Tabrakan diri: titik yang tidak bertetangga dijaga tidak terlalu dekat.
    fn separate(&mut self) {
        let structural = self.springs.iter().filter(|s| s.3 > 0.3);
        let shortest = structural.map(|s| s.2).fold(f32::MAX, f32::min);
        if !(shortest > 1e-4 && shortest < f32::MAX) {
            return;
        }
        let gap = shortest * 0.85;
        let linked: std::collections::HashSet<(usize, usize)> = self.springs.iter().map(|s| (s.0, s.1)).collect();
        let cell = |p: V3| ((p.x / gap).floor() as i32, (p.y / gap).floor() as i32, (p.z / gap).floor() as i32);
        let mut grid: HashMap<(i32, i32, i32), Vec<usize>> = HashMap::new();
        for (i, &p) in self.pos.iter().enumerate() {
            grid.entry(cell(p)).or_default().push(i);
        }
        for i in 0..self.pos.len() {
            let c = cell(self.pos[i]);
            for k in 0..27 {
                let Some(list) = grid.get(&(c.0 + k % 3 - 1, c.1 + k / 3 % 3 - 1, c.2 + k / 9 - 1)) else { continue };
                for &j in list {
                    if j <= i || linked.contains(&(i, j)) {
                        continue;
                    }
                    let d = self.pos[j].sub(self.pos[i]);
                    let len = d.len();
                    if len >= gap || len < 1e-6 {
                        continue;
                    }
                    let fix = d.mul((gap - len) / len * 0.5);
                    if !self.pinned[i] {
                        self.pos[i] = self.pos[i].sub(fix);
                    }
                    if !self.pinned[j] {
                        self.pos[j] = self.pos[j].add(fix);
                    }
                }
            }
        }
    }

    fn step(&mut self, dt: f32, damping: f32, fields: &atmosphere::Fields, solids: &[Convex]) {
        for i in 0..self.pos.len() {
            if self.pinned[i] {
                continue;
            }
            let p = self.pos[i];
            let v = p.sub(self.old[i]).mul(1.0 - damping);
            self.old[i] = p;
            // Angin berembus tidak rata di permukaan kain.
            let gust = 1.0 + 0.6 * (p.x * 3.0 + p.y * 2.0 + p.z * 2.5 + (p.x + v.x * 40.0) * 1.7).sin();
            self.pos[i] = p.add(v).add(GRAVITY.add(fields.at(p).mul(5.0 * gust)).mul(dt * dt));
        }
        // Normal permukaan yang disentuh tiap titik (untuk gesekan).
        let mut contact: Vec<Option<V3>> = vec![None; self.pos.len()];
        for _ in 0..10 {
            for &(a, b, rest, stiff) in &self.springs {
                let d = self.pos[b].sub(self.pos[a]);
                let len = d.len();
                let (wa, wb) = (!self.pinned[a] as u8 as f32, !self.pinned[b] as u8 as f32);
                if len < 1e-6 || wa + wb == 0.0 {
                    continue;
                }
                let fix = d.mul((len - rest) / len * stiff / (wa + wb));
                self.pos[a] = self.pos[a].add(fix.mul(wa));
                self.pos[b] = self.pos[b].sub(fix.mul(wb));
            }
            for i in 0..self.pos.len() {
                if self.pinned[i] {
                    continue;
                }
                if self.pos[i].y < MARGIN {
                    self.pos[i].y = MARGIN;
                    contact[i] = Some(v3(0.0, 1.0, 0.0));
                }
                for s in solids {
                    if let Some((out, n)) = s.push_out(self.pos[i], MARGIN) {
                        self.pos[i] = out;
                        contact[i] = Some(n);
                    }
                }
            }
        }
        // Gesekan: kain tidak menggelincir di permukaan yang disentuhnya.
        for (i, n) in contact.into_iter().enumerate() {
            let Some(n) = n else { continue };
            let d = self.pos[i].sub(self.old[i]);
            let slide = d.sub(n.mul(d.dot(n)));
            self.pos[i] = self.pos[i].sub(slide);
        }
    }
}

// ---------- Fluid (double density relaxation) ----------

struct Fluid {
    object: usize,
    pos: Vec<V3>,
    vel: Vec<V3>,
    h: f32,
    low: V3,
    high: V3,
    /// Sisa pecahan partikel dan jumlah yang sudah lahir (aliran masuk).
    owed: f32,
    born: u32,
}

impl Fluid {
    fn new(object: usize, verts: &[V3], phys: Phys) -> Fluid {
        let (mut lo, mut hi) = (v3(f32::MAX, f32::MAX, f32::MAX), v3(f32::MIN, f32::MIN, f32::MIN));
        for p in verts {
            lo = v3(lo.x.min(p.x), lo.y.min(p.y), lo.z.min(p.z));
            hi = v3(hi.x.max(p.x), hi.y.max(p.y), hi.z.max(p.z));
        }
        // Partikel berjarak setengah sel grid.
        let mut gap = phys.p[0] * 0.5;
        let size = hi.sub(lo);
        // Jarak diperbesar bila jumlah partikel terlalu banyak.
        while (size.x / gap).ceil() * (size.y / gap).ceil() * (size.z / gap).ceil() > MAX_FLUID as f32 {
            gap *= 1.08;
        }
        // Dengan aliran masuk, wadah mulai kosong dan objek menjadi mulut keran.
        if phys.p[3] > 0.0 {
            gap = phys.p[0] * 0.5;
        }
        let count = |s: f32| if phys.p[3] > 0.0 { 0 } else { (s / gap).round().max(1.0) as usize };
        // Cairan yang mulai di bawah lantai diangkat, supaya tidak terlempar.
        let lift = (MARGIN - lo.y).max(0.0);
        let mut pos = Vec::new();
        for i in 0..count(size.x) {
            for j in 0..count(size.y) {
                for k in 0..count(size.z) {
                    let jitter = |n: usize| (random((pos.len() * 3 + n) as u32) - 0.5) * gap * 0.1;
                    pos.push(lo.add(v3((i as f32 + 0.5) * gap + jitter(0), (j as f32 + 0.5) * gap + jitter(1) + lift, (k as f32 + 0.5) * gap + jitter(2))));
                }
            }
        }
        let wide = phys.p[1];
        let low = v3(lo.x - wide, 0.0, lo.z - wide);
        let high = v3(hi.x + wide, f32::MAX, hi.z + wide);
        Fluid { object, vel: vec![V3::ZERO; pos.len()], pos, h: gap * 2.0, low, high, owed: 0.0, born: 0 }
    }

    /// Aliran masuk: partikel baru dari dalam mulut, menuju sumbu -Y objek.
    fn pour(&mut self, dt: f32, phys: Phys, verts: &[V3], down: V3) {
        let [cell, _, _, rate, speed, _] = phys.p;
        let gap = cell * 0.5;
        if rate <= 0.0 || verts.is_empty() {
            return;
        }
        let center = verts.iter().fold(V3::ZERO, |a, &b| a.add(b)).mul(1.0 / verts.len() as f32);
        let radius = verts.iter().map(|p| p.sub(center).len()).fold(0.0, f32::max) * 0.5;
        let side = down.cross(if down.x.abs() < 0.9 { v3(1.0, 0.0, 0.0) } else { v3(0.0, 0.0, 1.0) }).norm();
        let other = down.cross(side);
        self.owed += rate * dt;
        while self.owed >= 1.0 {
            self.owed -= 1.0;
            if self.pos.len() >= MAX_FLUID {
                continue;
            }
            let seed = self.born.wrapping_mul(3).wrapping_add(self.object as u32 * 7919);
            self.born += 1;
            let (r, a) = (random(seed).sqrt() * radius.max(gap * 0.5), random(seed + 1) * std::f32::consts::TAU);
            let at = center.add(side.mul(r * a.cos())).add(other.mul(r * a.sin()));
            let at = at.add(down.mul(random(seed + 2) * speed * dt));
            self.pos.push(v3(at.x, at.y.max(MARGIN), at.z));
            self.vel.push(down.mul(speed));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn step(&mut self, dt: f32, viscosity: f32, tension: f32, fields: &atmosphere::Fields, moving: &[Convex], still: &[&sdf::Sdf]) {
        let dx = self.h;
        // Dinding tipis ditebalkan sedikit agar air tidak menembus.
        let margin = MARGIN.max(dx * 0.15);
        let force = |p: V3| fields.at(p).mul(2.0);
        let push_out = |p: V3| {
            let mut q = p;
            for s in moving {
                q = s.push_out(q, MARGIN).map_or(q, |x| x.0);
            }
            for s in still {
                q = s.push_out(q, margin).unwrap_or(q);
            }
            (q.sub(p).len() > 0.0).then_some(q)
        };
        let solid = |p: V3| moving.iter().any(|s| s.push_out(p, MARGIN).is_some()) || still.iter().any(|s| s.distance(p).is_some_and(|d| d < dx * 0.3));
        let solver = fluid::Flip {
            dx,
            low: self.low.add(v3(0.0, MARGIN, 0.0)),
            high: self.high,
            viscosity,
            tension,
            force: &force,
            push_out: &push_out,
            solid: &solid,
        };
        solver.step(dt, &mut self.pos, &mut self.vel);
    }
}

/// Penghalusan Taubin: susut dan kembang bergantian, volume tetap terjaga.
fn smooth_surface(verts: &mut [V3], faces: &[Vec<usize>], rounds: usize) {
    for pass in 0..rounds * 2 {
        let weight = if pass % 2 == 0 { 0.5 } else { -0.53 };
        let mut sum = vec![(V3::ZERO, 0.0f32); verts.len()];
        for f in faces {
            for k in 0..f.len() {
                let (a, b) = (f[k], f[(k + 1) % f.len()]);
                sum[a] = (sum[a].0.add(verts[b]), sum[a].1 + 1.0);
                sum[b] = (sum[b].0.add(verts[a]), sum[b].1 + 1.0);
            }
        }
        for (p, (total, n)) in verts.iter_mut().zip(sum) {
            if n > 0.0 {
                *p = p.add(total.mul(1.0 / n).sub(*p).mul(weight));
            }
        }
    }
}

/// Permukaan cairan: marching tetrahedra pada medan kepadatan.
pub fn surface(points: &[V3], radius: f32) -> (Vec<V3>, Vec<Vec<usize>>) {
    let cell = radius * 0.5;
    let mut field: HashMap<[i32; 3], f32> = HashMap::new();
    for &p in points {
        let base = [(p.x / cell).floor() as i32, (p.y / cell).floor() as i32, (p.z / cell).floor() as i32];
        for n in 0..216 {
            let g = [base[0] + n % 6 - 2, base[1] + n / 6 % 6 - 2, base[2] + n / 36 - 2];
            let q = v3(g[0] as f32, g[1] as f32, g[2] as f32).mul(cell).sub(p);
            let d = q.dot(q) / (radius * radius * 1.7);
            if d < 1.0 {
                *field.entry(g).or_insert(0.0) += (1.0 - d).powi(3);
            }
        }
    }
    let level = 0.45;
    let value = |g: [i32; 3]| field.get(&g).copied().unwrap_or(0.0);
    let mut cubes: Vec<[i32; 3]> = field.keys().flat_map(|g| (0..8).map(move |k| [g[0] - (k & 1), g[1] - (k >> 1 & 1), g[2] - (k >> 2)])).collect();
    cubes.sort_unstable();
    cubes.dedup();
    let (mut verts, mut faces) = (Vec::new(), Vec::new());
    let mut made: HashMap<([i32; 3], [i32; 3]), usize> = HashMap::new();
    // Enam tetrahedron mengelilingi diagonal 0-7 kubus.
    const TETS: [[usize; 4]; 6] = [[0, 1, 3, 7], [0, 3, 2, 7], [0, 2, 6, 7], [0, 6, 4, 7], [0, 4, 5, 7], [0, 5, 1, 7]];
    let at = |g: [i32; 3]| v3(g[0] as f32, g[1] as f32, g[2] as f32).mul(cell);
    for c in cubes {
        let corner: [[i32; 3]; 8] = std::array::from_fn(|k| [c[0] + (k & 1) as i32, c[1] + (k >> 1 & 1) as i32, c[2] + (k >> 2) as i32]);
        let inside: [bool; 8] = corner.map(|g| value(g) >= level);
        if inside.iter().all(|&x| x) || inside.iter().all(|&x| !x) {
            continue;
        }
        for tet in TETS {
            let (ins, out): (Vec<usize>, Vec<usize>) = tet.iter().partition(|&&k| inside[k]);
            if ins.is_empty() || out.is_empty() {
                continue;
            }
            let mut cut = |i: usize, o: usize| {
                let (a, b) = (corner[i], corner[o]);
                *made.entry((a.min(b), a.max(b))).or_insert_with(|| {
                    let (va, vb) = (value(a), value(b));
                    let t = ((va - level) / (va - vb)).clamp(0.02, 0.98);
                    verts.push(at(a).add(at(b).sub(at(a)).mul(t)));
                    verts.len() - 1
                })
            };
            let ring: Vec<usize> = match (ins.len(), out.len()) {
                (1, 3) => out.iter().map(|&o| cut(ins[0], o)).collect(),
                (3, 1) => ins.iter().map(|&i| cut(i, out[0])).collect(),
                _ => vec![cut(ins[0], out[0]), cut(ins[0], out[1]), cut(ins[1], out[1]), cut(ins[1], out[0])],
            };
            let mean = |list: &[usize]| list.iter().fold(V3::ZERO, |s, &k| s.add(at(corner[k]))).mul(1.0 / list.len() as f32);
            let pts: Vec<V3> = ring.iter().map(|&k| verts[k]).collect();
            let mut face = ring;
            // Normal harus mengarah ke luar cairan.
            if newell(&pts).dot(mean(&out).sub(mean(&ins))) < 0.0 {
                face.reverse();
            }
            faces.push(face);
        }
    }
    (verts, faces)
}

// ---------- Particle ----------

struct Particle {
    pos: V3,
    vel: V3,
    age: f32,
}

struct Emitter {
    object: usize,
    particles: Vec<Particle>,
    born: u32,
    owed: f32,
}

impl Emitter {
    fn step(&mut self, dt: f32, phys: Phys, fields: &atmosphere::Fields, verts: &[V3], faces: &[Vec<usize>], solids: &[Convex]) {
        let [rate, speed, life, gravity, turbulence, _] = phys.p;
        self.owed += rate * dt;
        let center = verts.iter().fold(V3::ZERO, |a, &b| a.add(b)).mul(1.0 / verts.len().max(1) as f32);
        while self.owed >= 1.0 && !faces.is_empty() {
            self.owed -= 1.0;
            let seed = (self.born * 7).wrapping_add(self.object as u32 * 100_003);
            self.born += 1;
            if self.particles.len() >= MAX_PARTICLES {
                continue;
            }
            let f = &faces[(random(seed) * faces.len() as f32) as usize % faces.len()];
            let pts: Vec<V3> = f.iter().map(|&k| verts[k]).collect();
            let k = (random(seed + 1) * pts.len() as f32) as usize % pts.len();
            let middle = pts.iter().fold(V3::ZERO, |a, &b| a.add(b)).mul(1.0 / pts.len() as f32);
            let edge = pts[k].add(pts[(k + 1) % pts.len()].sub(pts[k]).mul(random(seed + 2)));
            let from = middle.add(edge.sub(middle).mul(random(seed + 3).sqrt()));
            let mut normal = newell(&pts).norm();
            if normal.dot(middle.sub(center)) < 0.0 {
                normal = normal.mul(-1.0);
            }
            let jitter = v3(random(seed + 4) - 0.5, random(seed + 5) - 0.5, random(seed + 6) - 0.5);
            self.particles.push(Particle { pos: from, vel: normal.add(jitter.mul(0.5)).mul(speed), age: 0.0 });
        }
        for p in &mut self.particles {
            p.age += dt;
            p.vel = p.vel.add(GRAVITY.mul(gravity * dt)).add(fields.at(p.pos).mul(2.0 * dt));
            if turbulence > 0.0 {
                // Arus berputar yang berubah halus menurut tempat dan waktu.
                let (q, t) = (p.pos, p.age);
                let swirl = v3((q.y * 2.3 + q.z * 1.1 + t * 1.7).sin(), (q.z * 1.9 + q.x * 1.3 + t * 2.1).sin(), (q.x * 2.1 + q.y * 0.9 + t * 1.3).sin());
                p.vel = p.vel.add(swirl.mul(turbulence * dt)).mul(1.0 - 0.8 * dt);
            }
            p.pos = p.pos.add(p.vel.mul(dt));
            if p.pos.y < MARGIN {
                p.pos.y = MARGIN;
                p.vel = v3(p.vel.x * 0.7, -p.vel.y * 0.35, p.vel.z * 0.7);
            }
            for s in solids {
                if let Some((out, n)) = s.push_out(p.pos, MARGIN) {
                    p.pos = out;
                    let into = p.vel.dot(n).min(0.0);
                    p.vel = p.vel.sub(n.mul(into * 1.35));
                }
            }
        }
        self.particles.retain(|p| p.age < life);
    }
}

// ---------- Dunia ----------

/// Hasil simulasi satu objek pada satu frame.
#[derive(Clone)]
pub enum Pose {
    /// Rigid body: posisi, rotasi, skala dunia.
    Move(V3, V3, V3),
    /// Mesh baru dalam koordinat dunia.
    Mesh(Vec<V3>, Vec<Vec<usize>>),
}

pub type SimFrame = Vec<(u32, Pose)>;

pub struct World {
    bodies: Vec<Body>,
    cloths: Vec<Cloth>,
    fluids: Vec<Fluid>,
    emitters: Vec<Emitter>,
    /// Objek penampung buih.
    foams: Vec<(usize, whitewater::Whitewater)>,
    /// Medan jarak penghalang diam per objek, dengan sidik bentuknya.
    shapes: HashMap<usize, (u64, sdf::Sdf)>,
    ids: Vec<u32>,
}

pub fn has_physics(objects: &[Object]) -> bool {
    objects.iter().any(|o| o.visible && o.phys.kind != PhysKind::None)
}

fn world_mesh(objects: &[Object], i: usize) -> (Vec<V3>, Vec<Vec<usize>>) {
    let e = evaluate(objects, i);
    let xf = objects[i].xf();
    (e.verts.iter().map(|&p| xf.apply(p)).collect(), e.faces)
}

impl World {
    /// `objects` = adegan pada frame awal (transform induk sudah dihitung).
    pub fn new(objects: &[Object]) -> World {
        let mut w = World { bodies: Vec::new(), cloths: Vec::new(), fluids: Vec::new(), emitters: Vec::new(), foams: Vec::new(), shapes: HashMap::new(), ids: objects.iter().map(|o| o.id).collect() };
        for (i, o) in objects.iter().enumerate() {
            if !o.visible || !o.is_mesh() {
                continue;
            }
            match o.phys.kind {
                PhysKind::None => {}
                PhysKind::Active | PhysKind::Passive => {
                    let e = evaluate(objects, i);
                    if e.verts.is_empty() {
                        continue;
                    }
                    let (pos, rot, scale) = o.xf().decompose();
                    let scaled: Vec<V3> = e.verts.iter().map(|p| v3(p.x * scale.x, p.y * scale.y, p.z * scale.z)).collect();
                    let (mut lo, mut hi) = (scaled[0], scaled[0]);
                    for p in &scaled {
                        lo = v3(lo.x.min(p.x), lo.y.min(p.y), lo.z.min(p.z));
                        hi = v3(hi.x.max(p.x), hi.y.max(p.y), hi.z.max(p.z));
                    }
                    let offset = lo.add(hi).mul(0.5);
                    let size = hi.sub(lo);
                    let turn = Affine::trs(V3::ZERO, rot, v3(1.0, 1.0, 1.0));
                    let active = o.phys.kind == PhysKind::Active;
                    let mass = if active { o.phys.p[0] } else { 0.0 };
                    let inverse = |a: f32, b: f32| if active { 12.0 / (mass * (a * a + b * b).max(0.01)) } else { 0.0 };
                    let (bounce, friction) = if active { (o.phys.p[1], o.phys.p[2]) } else { (o.phys.p[0], o.phys.p[1]) };
                    w.bodies.push(Body {
                        object: i,
                        local: scaled.iter().map(|p| p.sub(offset)).collect(),
                        faces: e.faces,
                        offset,
                        scale,
                        pos: pos.add(turn.linear(offset)),
                        turn: [turn.x, turn.y, turn.z],
                        vel: V3::ZERO,
                        spin: V3::ZERO,
                        inv_mass: if active { 1.0 / mass } else { 0.0 },
                        inv_inertia: v3(inverse(size.y, size.z), inverse(size.x, size.z), inverse(size.x, size.y)),
                        bounce,
                        friction,
                    });
                }
                PhysKind::Cloth => {
                    let (verts, faces) = world_mesh(objects, i);
                    w.cloths.push(Cloth::new(i, verts, faces, o.phys));
                }
                PhysKind::Fluid => {
                    let (verts, _) = world_mesh(objects, i);
                    if !verts.is_empty() {
                        w.fluids.push(Fluid::new(i, &verts, o.phys));
                    }
                }
                PhysKind::Foam => w.foams.push((i, Default::default())),
                PhysKind::Emitter => w.emitters.push(Emitter { object: i, particles: Vec::new(), born: 0, owed: 0.0 }),
            }
        }
        w
    }

    /// (jumlah, titik tertinggi, lebar x, tinggi rata-rata) cairan pertama.
    #[cfg(test)]
    pub fn fluid_stats(&self) -> (usize, f32, f32, f32) {
        let p = &self.fluids[0].pos;
        let top = p.iter().fold(0.0f32, |a, p| a.max(p.y));
        let (lo, hi) = p.iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p.x), a.1.max(p.x)));
        (p.len(), top, hi - lo, p.iter().map(|p| p.y).sum::<f32>() / p.len() as f32)
    }

    #[cfg(test)]
    pub fn foam_count(&self) -> usize {
        self.foams.iter().map(|f| f.1.count()).sum()
    }

    /// Posisi partikel cairan pertama.
    #[cfg(test)]
    pub fn fluid_points(&self) -> &[V3] {
        &self.fluids[0].pos
    }

    /// Maju satu frame. `objects` = adegan pada frame baru (untuk penghalang yang beranimasi).
    pub fn step(&mut self, objects: &[Object], fps: u32) {
        let dt = 1.0 / fps.max(1) as f32;
        let subs = ((240.0 * dt).ceil() as usize).clamp(2, 12);
        let h = dt / subs as f32;
        // Penghalang beranimasi: pindahkan dan beri kecepatan.
        for b in self.bodies.iter_mut().filter(|b| b.inv_mass == 0.0) {
            let (pos, rot, _) = objects[b.object].xf().decompose();
            let turn = Affine::trs(V3::ZERO, rot, v3(1.0, 1.0, 1.0));
            let to = pos.add(turn.linear(b.offset));
            b.vel = to.sub(b.pos).mul(1.0 / dt);
            b.turn = [turn.x, turn.y, turn.z];
            b.pos = to;
        }
        let emitting: Vec<(Vec<V3>, Vec<Vec<usize>>)> = self.emitters.iter().map(|e| world_mesh(objects, e.object)).collect();
        let fields = atmosphere::Fields::new(objects);
        for _ in 0..subs {
            for b in self.bodies.iter_mut().filter(|b| b.inv_mass > 0.0) {
                b.vel = b.vel.add(fields.at(b.pos).mul(2.0 * b.inv_mass * h));
            }
            if !self.bodies.is_empty() {
                step_bodies(&mut self.bodies, h);
            }
        }
        for b in self.bodies.iter_mut().filter(|b| b.inv_mass > 0.0) {
            let damping = objects[b.object].phys.p[3];
            let keep = (1.0 - damping * dt * 4.0).max(0.0);
            (b.vel, b.spin) = (b.vel.mul(keep), b.spin.mul(keep));
        }
        let solids: Vec<Convex> = self.bodies.iter().map(|b| Convex::new(b.world(), &b.faces)).collect();
        for c in &mut self.cloths {
            let p = objects[c.object].phys.p;
            for _ in 0..subs {
                c.step(h, p[2] / subs as f32, &fields, &solids);
                if p[3] > 0.0 {
                    c.inflate(p[3], h);
                }
                if p[4] > 0.5 {
                    c.separate();
                }
            }
        }
        // Penghalang diam: bentuk asli (boleh cekung). Benda bergerak: selubung cembung.
        if !self.fluids.is_empty() {
            let detail = self.fluids.iter().map(|f| f.h * 0.5 * 2.0).fold(f32::MAX, f32::min);
            for b in self.bodies.iter().filter(|b| b.inv_mass == 0.0) {
                let verts = b.world();
                let mark = verts.iter().flat_map(|p| [p.x, p.y, p.z]).fold(detail.to_bits() as u64, |h, x| (h ^ x.to_bits() as u64).wrapping_mul(0x100000001b3));
                if self.shapes.get(&b.object).is_none_or(|s| s.0 != mark) {
                    if let Some(shape) = sdf::Sdf::new(&verts, &b.faces, detail) {
                        self.shapes.insert(b.object, (mark, shape));
                    }
                }
            }
        }
        let moving: Vec<Convex> = self.bodies.iter().filter(|b| b.inv_mass > 0.0).map(|b| Convex::new(b.world(), &b.faces)).collect();
        let still: Vec<&sdf::Sdf> = self.shapes.values().map(|s| &s.1).collect();
        for f in &mut self.fluids {
            let phys = objects[f.object].phys;
            let xf = objects[f.object].xf();
            let down = xf.linear(v3(0.0, -1.0, 0.0)).norm();
            let (mouth, _) = world_mesh(objects, f.object);
            for _ in 0..2 {
                f.pour(dt / 2.0, phys, &mouth, down);
                f.step(dt / 2.0, phys.p[2], phys.p[5], &fields, &moving, &still);
            }
        }
        if !self.fluids.is_empty() {
            let dx = self.fluids.iter().map(|f| f.h).fold(f32::MIN, f32::max);
            let water: Vec<(&[V3], &[V3])> = self.fluids.iter().map(|f| (f.pos.as_slice(), f.vel.as_slice())).collect();
            let push_out = |p: V3| still.iter().find_map(|s| s.push_out(p, MARGIN));
            for (object, foam) in &mut self.foams {
                let p = objects[*object].phys.p;
                foam.step(dt, p[0], p[1], &water, dx, &push_out);
            }
        }
        for (e, (verts, faces)) in self.emitters.iter_mut().zip(emitting) {
            for _ in 0..2 {
                e.step(dt / 2.0, objects[e.object].phys, &fields, &verts, &faces, &solids);
            }
        }
    }

    pub fn frame(&self, objects: &[Object]) -> SimFrame {
        let mut out = SimFrame::new();
        for b in self.bodies.iter().filter(|b| b.inv_mass > 0.0) {
            let origin = b.pos.sub(b.rotate(b.offset));
            out.push((self.ids[b.object], Pose::Move(origin, b.euler(), b.scale)));
        }
        for c in &self.cloths {
            out.push((self.ids[c.object], Pose::Mesh(c.pos.clone(), c.faces.clone())));
        }
        for f in &self.fluids {
            let (verts, faces) = {
                let (mut v, faces) = surface(&f.pos, f.h * 0.85);
                smooth_surface(&mut v, &faces, 6);
                v.iter_mut().for_each(|p| p.y = p.y.max(0.0));
                (v, faces)
            };
            out.push((self.ids[f.object], Pose::Mesh(verts, faces)));
        }
        for (object, foam) in &self.foams {
            let (verts, faces) = foam.mesh(objects[*object].phys.p[2]);
            out.push((self.ids[*object], Pose::Mesh(verts, faces)));
        }
        for e in &self.emitters {
            // Pemancar tetap terlihat, partikel sebagai oktahedron kecil.
            let (mut verts, mut faces) = world_mesh(objects, e.object);
            let (life, size) = (objects[e.object].phys.p[2], objects[e.object].phys.p[5]);
            for p in &e.particles {
                let r = size * (1.0 - 0.6 * p.age / life);
                let base = verts.len();
                for d in [v3(r, 0.0, 0.0), v3(-r, 0.0, 0.0), v3(0.0, r, 0.0), v3(0.0, -r, 0.0), v3(0.0, 0.0, r), v3(0.0, 0.0, -r)] {
                    verts.push(p.pos.add(d));
                }
                for f in [[0, 2, 4], [2, 1, 4], [1, 3, 4], [3, 0, 4], [2, 0, 5], [1, 2, 5], [3, 1, 5], [0, 3, 5]] {
                    faces.push(f.iter().map(|&k| base + k).collect());
                }
            }
            out.push((self.ids[e.object], Pose::Mesh(verts, faces)));
        }
        out
    }
}

/// Memecah muka menjadi kisi tanpa melengkungkan bentuk (untuk cloth).
pub fn split_faces(o: &mut Object) {
    let mut mids: HashMap<(usize, usize), usize> = HashMap::new();
    let mut faces = Vec::new();
    for f in std::mem::take(&mut o.faces) {
        let n = f.len();
        let sum = f.iter().fold(V3::ZERO, |a, &k| a.add(o.verts[k]));
        o.verts.push(sum.mul(1.0 / n as f32));
        let center = o.verts.len() - 1;
        let mid: Vec<usize> = (0..n)
            .map(|k| {
                let (a, b) = (f[k], f[(k + 1) % n]);
                *mids.entry((a.min(b), a.max(b))).or_insert_with(|| {
                    let p = o.verts[a].add(o.verts[b]).mul(0.5);
                    o.verts.push(p);
                    o.verts.len() - 1
                })
            })
            .collect();
        for k in 0..n {
            faces.push(vec![f[k], mid[k], center, mid[(k + n - 1) % n]]);
        }
    }
    o.faces = faces;
    o.mask.clear();
    o.uv.clear();
}
