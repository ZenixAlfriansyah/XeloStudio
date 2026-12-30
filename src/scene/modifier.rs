//! Modifier: mengubah hasil tampilan tanpa mengubah mesh asli.

use super::*;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Modifier {
    /// Cermin pada sumbu lokal (0 = X, 1 = Y, 2 = Z).
    Mirror { axis: usize },
    Array { count: usize, offset: V3 },
    Subsurf { level: usize },
    Solidify { thickness: f32 },
    /// op: 0 = selisih, 1 = gabung, 2 = irisan. `target` adalah nomor objek.
    Boolean { op: usize, target: u32 },
    /// Salinan acak di dalam bola (atau cakram datar) berjari-jari `radius`.
    Scatter { count: usize, radius: f32, size: f32, vary: f32, seed: u32, flat: bool },
    /// Modifier dengan paling banyak dua angka; lihat `MOD_EFFECTS`.
    Fx { kind: usize, a: f32, b: f32 },
}

/// Satu angka milik modifier: (nama, bawaan, langkah, minimum, maksimum).
pub type Knob = (&'static str, f32, f32, f32, f32);

pub struct ModEffect {
    pub name: &'static str,
    key: &'static str,
    pub knobs: &'static [Knob],
}

pub const MOD_EFFECTS: [ModEffect; 12] = [
    ModEffect { name: "Bevel", key: "bevel", knobs: &[("Lebar", 0.1, 0.02, 0.005, 1.0)] },
    ModEffect { name: "Smooth", key: "smooth", knobs: &[("Faktor", 0.5, 0.1, 0.0, 1.0), ("Ulang", 2.0, 1.0, 1.0, 30.0)] },
    ModEffect { name: "Displace", key: "displace", knobs: &[("Kekuatan", 0.3, 0.05, -5.0, 5.0), ("Skala", 2.0, 0.5, 0.1, 20.0)] },
    ModEffect { name: "Cast", key: "cast", knobs: &[("Faktor", 0.5, 0.1, -1.0, 2.0)] },
    ModEffect { name: "Twist", key: "twist", knobs: &[("Sudut", 45.0, 15.0, -720.0, 720.0)] },
    ModEffect { name: "Bend", key: "bend", knobs: &[("Sudut", 45.0, 15.0, -360.0, 360.0)] },
    ModEffect { name: "Taper", key: "taper", knobs: &[("Faktor", 0.5, 0.1, -2.0, 4.0)] },
    ModEffect { name: "Stretch", key: "stretch", knobs: &[("Faktor", 0.5, 0.1, -0.9, 4.0)] },
    ModEffect { name: "Wave", key: "wave", knobs: &[("Tinggi", 0.2, 0.05, -3.0, 3.0), ("Panjang", 1.0, 0.25, 0.1, 20.0)] },
    ModEffect { name: "Decimate", key: "decimate", knobs: &[("Rasio", 0.5, 0.1, 0.05, 1.0)] },
    ModEffect { name: "Triangulate", key: "triangulate", knobs: &[] },
    ModEffect { name: "Wireframe", key: "wireframe", knobs: &[("Tebal", 0.05, 0.01, 0.005, 1.0)] },
];

impl Modifier {
    pub fn effect(kind: usize) -> Modifier {
        let knob = |i: usize| MOD_EFFECTS[kind].knobs.get(i).map_or(0.0, |k| k.1);
        Modifier::Fx { kind, a: knob(0), b: knob(1) }
    }

    /// Mengubah angka ke-`k` sebuah Fx, dibatasi rentangnya.
    pub fn set_knob(&mut self, k: usize, value: f32) {
        if let Modifier::Fx { kind, a, b } = self {
            if let Some(&(_, _, _, lo, hi)) = MOD_EFFECTS[*kind].knobs.get(k) {
                *(if k == 0 { a } else { b }) = value.clamp(lo, hi);
            }
        }
    }
}

const LIMIT: usize = 6000;

impl Modifier {
    pub fn save(&self) -> String {
        match *self {
            Modifier::Mirror { axis } => format!("mirror {axis}"),
            Modifier::Array { count, offset } => format!("array {count} {} {} {}", offset.x, offset.y, offset.z),
            Modifier::Subsurf { level } => format!("subsurf {level}"),
            Modifier::Solidify { thickness } => format!("solidify {thickness}"),
            Modifier::Boolean { op, target } => format!("boolean {op} {target}"),
            Modifier::Fx { kind, a, b } => format!("{} {a} {b}", MOD_EFFECTS[kind].key),
            Modifier::Scatter { count, radius, size, vary, seed, flat } => format!("scatter {count} {radius} {size} {vary} {seed} {}", flat as u8),
        }
    }

    pub fn load(text: &str) -> Option<Modifier> {
        let mut p = text.split(' ');
        let kind = p.next()?;
        let n: Vec<f32> = p.map(|x| x.parse().ok()).collect::<Option<_>>()?;
        let get = |i: usize| n.get(i).copied();
        Some(match kind {
            "mirror" => Modifier::Mirror { axis: (get(0)? as usize).min(2) },
            "array" => Modifier::Array { count: (get(0)? as usize).clamp(1, 50), offset: v3(get(1)?, get(2)?, get(3)?) },
            "subsurf" => Modifier::Subsurf { level: (get(0)? as usize).clamp(1, 3) },
            "solidify" => Modifier::Solidify { thickness: get(0)? },
            "boolean" => Modifier::Boolean { op: (get(0)? as usize).min(2), target: get(1)? as u32 },
            "scatter" => Modifier::Scatter {
                count: (get(0)? as usize).clamp(1, 500),
                radius: get(1)?.clamp(0.1, 50.0),
                size: get(2)?.clamp(0.02, 3.0),
                vary: get(3)?.clamp(0.0, 1.0),
                seed: get(4)? as u32,
                flat: get(5)? != 0.0,
            },
            _ => {
                let kind = MOD_EFFECTS.iter().position(|e| e.key == kind)?;
                let mut m = Modifier::effect(kind);
                m.set_knob(0, get(0)?);
                m.set_knob(1, get(1)?);
                m
            }
        })
    }
}

/// Mesh hasil akhir objek: kurva/tulisan dibuat jadi mesh, lalu modifier berurutan.
pub fn evaluate(objects: &[Object], index: usize) -> Object {
    let mut o = generated(&objects[index]);
    if let Some(g) = &objects[index].grease {
        (o.verts, o.faces) = g.mesh();
    }
    // Shape key dan tulang diterapkan sebelum modifier.
    if objects[index].curve.is_none() && objects[index].text.is_none() && objects[index].grease.is_none() {
        o.verts = deformed(objects, index);
    }
    for m in objects[index].modifiers.clone() {
        match m {
            Modifier::Mirror { axis } => mirror(&mut o, axis),
            Modifier::Array { count, offset } => array(&mut o, count, offset),
            Modifier::Subsurf { level } => {
                for _ in 0..level {
                    if o.faces.len() * 4 <= LIMIT {
                        catmull_clark(&mut o);
                    }
                }
            }
            Modifier::Solidify { thickness } => solidify(&mut o, thickness),
            Modifier::Boolean { op, target } => {
                if let Some(other) = objects.iter().find(|t| t.id == target && t.id != o.id) {
                    boolean::apply(&mut o, &generated(other), op);
                }
            }
            Modifier::Scatter { count, radius, size, vary, seed, flat } => scatter(&mut o, count, radius, size, vary, seed, flat),
            Modifier::Fx { kind, a, b } => effect(&mut o, kind, a, b, objects[index].now / 24.0),
        }
    }
    o.modifiers.clear();
    if let Some(g) = objects[index].geo.as_ref().filter(|_| !objects[index].rest) {
        g.apply_geometry(&mut o);
    }
    if !objects[index].rest {
        if o.sway > 0.0 {
            let (flex, time) = (o.sway, o.now / 24.0);
            atmosphere::sway(&mut o, flex, atmosphere::wind_force(objects), time);
        }
    }
    o
}

pub fn effect(o: &mut Object, kind: usize, a: f32, b: f32, time: f32) {
    if o.verts.is_empty() || o.faces.is_empty() {
        return;
    }
    let lo = o.verts.iter().fold(v3(f32::MAX, f32::MAX, f32::MAX), |m, p| v3(m.x.min(p.x), m.y.min(p.y), m.z.min(p.z)));
    let hi = o.verts.iter().fold(v3(f32::MIN, f32::MIN, f32::MIN), |m, p| v3(m.x.max(p.x), m.y.max(p.y), m.z.max(p.z)));
    let mid = lo.add(hi).mul(0.5);
    // Tinggi titik di kotak pembatas, -0.5 (bawah) sampai 0.5 (atas).
    let span = (hi.y - lo.y).max(1e-5);
    let height = move |p: V3| (p.y - mid.y) / span;
    match MOD_EFFECTS[kind].key {
        "bevel" => {
            // Hanya sudut tajam yang dibevel, seperti Limit Method: Angle.
            let normals: Vec<V3> = (0..o.faces.len()).map(|f| o.normal(f)).collect();
            let mut beside: BTreeMap<(usize, usize), Vec<usize>> = BTreeMap::new();
            for (fi, f) in o.faces.iter().enumerate() {
                for k in 0..f.len() {
                    beside.entry(edge_key(f[k], f[(k + 1) % f.len()])).or_default().push(fi);
                }
            }
            let limit = 30f32.to_radians().cos();
            let sharp = beside.into_iter().filter(|(_, f)| f.len() == 2 && normals[f[0]].dot(normals[f[1]]) < limit).map(|(e, _)| e).collect();
            if o.faces.len() * 4 <= LIMIT {
                o.bevel(&sharp, a);
            }
        }
        "smooth" => {
            for _ in 0..b as usize {
                let mut sum = vec![(V3::ZERO, 0.0f32); o.verts.len()];
                for f in &o.faces {
                    for k in 0..f.len() {
                        let (i, j) = (f[k], f[(k + 1) % f.len()]);
                        sum[i] = (sum[i].0.add(o.verts[j]), sum[i].1 + 1.0);
                        sum[j] = (sum[j].0.add(o.verts[i]), sum[j].1 + 1.0);
                    }
                }
                for (p, (s, n)) in o.verts.iter_mut().zip(sum) {
                    if n > 0.0 {
                        *p = p.add(s.mul(1.0 / n).sub(*p).mul(a));
                    }
                }
            }
        }
        "displace" => {
            let mut normals = vec![V3::ZERO; o.verts.len()];
            for f in 0..o.faces.len() {
                let n = o.normal(f);
                for &v in &o.faces[f] {
                    normals[v] = normals[v].add(n);
                }
            }
            for (p, n) in o.verts.iter_mut().zip(normals) {
                *p = p.add(n.norm().mul((nodes::noise(p.mul(b)) - 0.5) * 2.0 * a));
            }
        }
        "cast" => {
            let radius = o.verts.iter().map(|p| p.sub(mid).len()).sum::<f32>() / o.verts.len() as f32;
            for p in &mut o.verts {
                let goal = mid.add(p.sub(mid).norm().mul(radius));
                *p = p.add(goal.sub(*p).mul(a));
            }
        }
        "twist" => {
            for p in &mut o.verts {
                *p = mid.add(rot_axis(p.sub(mid), v3(0.0, 1.0, 0.0), a.to_radians() * height(*p)));
            }
        }
        "bend" => {
            // Sumbu X dilengkungkan menjadi busur di bidang X-Y.
            let angle = a.to_radians();
            let width = (hi.x - lo.x).max(1e-5);
            if angle.abs() > 1e-4 {
                let radius = width / angle;
                for p in &mut o.verts {
                    let t = (p.x - mid.x) / width * angle;
                    let r = radius - (p.y - mid.y);
                    *p = v3(mid.x + r * t.sin(), mid.y + radius - r * t.cos(), p.z);
                }
            }
        }
        "taper" | "stretch" => {
            let taper = MOD_EFFECTS[kind].key == "taper";
            for p in &mut o.verts {
                let h = height(*p);
                if taper {
                    let s = (1.0 + a * h).max(0.0);
                    *p = v3(mid.x + (p.x - mid.x) * s, p.y, mid.z + (p.z - mid.z) * s);
                } else {
                    let s = 1.0 / (1.0 + a).sqrt();
                    let w = 1.0 + (s - 1.0) * (1.0 - 4.0 * h * h).max(0.0);
                    *p = v3(mid.x + (p.x - mid.x) * w, mid.y + (p.y - mid.y) * (1.0 + a), mid.z + (p.z - mid.z) * w);
                }
            }
        }
        "wave" => {
            // Gelombang melingkar dari tengah, bergerak bersama animasi.
            for p in &mut o.verts {
                let d = (p.x - mid.x).hypot(p.z - mid.z);
                p.y += a * ((d / b - time) * std::f32::consts::TAU).sin();
            }
        }
        "decimate" => decimate(o, a),
        "triangulate" => {
            o.faces = o.faces.iter().flat_map(|f| {
                let pts: Vec<V3> = f.iter().map(|&i| o.verts[i]).collect();
                triangulate(&pts).into_iter().map(|t| t.map(|k| f[k]).to_vec()).collect::<Vec<_>>()
            }).collect();
            o.uv.clear();
        }
        "wireframe" => wireframe(o, a),
        _ => {}
    }
}

/// Mengurangi muka dengan menyatukan rusuk terpendek sampai tersisa `ratio`.
fn decimate(o: &mut Object, ratio: f32) {
    if ratio >= 0.999 {
        return;
    }
    effect(o, 10, 0.0, 0.0, 0.0);
    let target = ((o.faces.len() as f32 * ratio) as usize).max(4);
    while o.faces.len() > target {
        let mut edges: Vec<(f32, usize, usize)> = Vec::new();
        for f in &o.faces {
            for k in 0..f.len() {
                let (i, j) = (f[k], f[(k + 1) % f.len()]);
                if i < j {
                    edges.push((o.verts[i].sub(o.verts[j]).len(), i, j));
                }
            }
        }
        edges.sort_by(|x, y| x.0.total_cmp(&y.0));
        // Satu putaran: rusuk-rusuk pendek yang tidak saling bersentuhan.
        let mut to: Vec<usize> = (0..o.verts.len()).collect();
        let mut used = vec![false; o.verts.len()];
        let mut left = (o.faces.len() - target).div_ceil(2);
        for (_, i, j) in edges {
            if left == 0 {
                break;
            }
            if !used[i] && !used[j] {
                used[i] = true;
                used[j] = true;
                o.verts[i] = o.verts[i].add(o.verts[j]).mul(0.5);
                to[j] = i;
                left -= 1;
            }
        }
        let before = o.faces.len();
        for f in &mut o.faces {
            for v in f.iter_mut() {
                *v = to[*v];
            }
            f.dedup();
            if f.len() > 1 && f.first() == f.last() {
                f.pop();
            }
        }
        o.faces.retain(|f| f.len() >= 3);
        if o.faces.len() == before {
            break;
        }
    }
    // Buang titik yang tidak dipakai lagi.
    let mut map = vec![usize::MAX; o.verts.len()];
    let mut verts = Vec::new();
    for f in &mut o.faces {
        for v in f.iter_mut() {
            if map[*v] == usize::MAX {
                map[*v] = verts.len();
                verts.push(o.verts[*v]);
            }
            *v = map[*v];
        }
    }
    o.verts = verts;
    o.mask.clear();
}

/// Mengganti muka dengan bingkai setebal `width` di sepanjang rusuknya.
fn wireframe(o: &mut Object, width: f32) {
    if o.faces.len() * 8 > LIMIT {
        return;
    }
    let faces = std::mem::take(&mut o.faces);
    let source = o.verts.clone();
    o.verts.clear();
    o.uv.clear();
    for f in faces {
        let n = f.len();
        let pts: Vec<V3> = f.iter().map(|&i| source[i]).collect();
        let centre = pts.iter().fold(V3::ZERO, |a, &b| a.add(b)).mul(1.0 / n as f32);
        let base = o.verts.len();
        o.verts.extend(pts.iter().copied());
        o.verts.extend(pts.iter().map(|&p| {
            let to = centre.sub(p);
            p.add(to.norm().mul(width.min(to.len() * 0.9)))
        }));
        for k in 0..n {
            let next = (k + 1) % n;
            o.faces.push(vec![base + k, base + next, base + n + next, base + n + k]);
        }
    }
}

pub(super) fn mirror(o: &mut Object, axis: usize) {
    if o.faces.len() * 2 > LIMIT {
        return;
    }
    let base = o.verts.len();
    // Titik tepat di bidang cermin dipakai bersama.
    let map: Vec<usize> = (0..base)
        .map(|i| {
            let mut p = o.verts[i];
            if p.get(axis).abs() < 1e-4 {
                return i;
            }
            p.set(axis, -p.get(axis));
            o.verts.push(p);
            o.verts.len() - 1
        })
        .collect();
    let copies: Vec<Vec<usize>> = o.faces.iter().filter(|f| f.iter().any(|&i| map[i] != i)).map(|f| f.iter().rev().map(|&i| map[i]).collect()).collect();
    o.faces.extend(copies);
}

pub(super) fn array(o: &mut Object, count: usize, offset: V3) {
    let (verts, faces) = (o.verts.clone(), o.faces.clone());
    for k in 1..count {
        if o.faces.len() + faces.len() > LIMIT {
            break;
        }
        let base = o.verts.len();
        o.verts.extend(verts.iter().map(|&p| p.add(offset.mul(k as f32))));
        o.faces.extend(faces.iter().map(|f| f.iter().map(|&i| i + base).collect()));
    }
}

/// Mengganti mesh dengan banyak salinan yang posisi, putaran, dan ukurannya acak.
fn scatter(o: &mut Object, count: usize, radius: f32, size: f32, vary: f32, seed: u32, flat: bool) {
    let (verts, faces) = (std::mem::take(&mut o.verts), std::mem::take(&mut o.faces));
    o.uv.clear();
    o.mask.clear();
    if verts.is_empty() {
        return;
    }
    let center = verts.iter().fold(V3::ZERO, |a, &b| a.add(b)).mul(1.0 / verts.len() as f32);
    let tau = std::f32::consts::TAU;
    for k in 0..count {
        if o.faces.len() + faces.len() > LIMIT {
            break;
        }
        let r = |i: u32| random(seed.wrapping_mul(9973).wrapping_add(k as u32 * 8 + i));
        let a = r(0) * tau;
        let (pos, rot) = if flat {
            let d = radius * (0.02 + 0.98 * r(1)).sqrt();
            (v3(a.cos() * d, (r(2) - 0.5) * size * 0.5, a.sin() * d), v3((r(3) - 0.5) * 0.3, r(4) * tau, (r(5) - 0.5) * 0.3))
        } else {
            // Bagian tengah dibiarkan kosong untuk benda utama.
            let d = radius * (0.05 + 0.95 * r(1)).cbrt();
            let y = r(2) * 2.0 - 1.0;
            let flat_part = (1.0 - y * y).sqrt();
            (v3(a.cos() * flat_part, y, a.sin() * flat_part).mul(d), v3(r(3) * tau, r(4) * tau, r(5) * tau))
        };
        let s = size * (1.0 - vary * r(6));
        let place = Affine::trs(pos, rot, v3(s, s, s));
        let base = o.verts.len();
        o.verts.extend(verts.iter().map(|&p| place.apply(p.sub(center))));
        o.faces.extend(faces.iter().map(|f| f.iter().map(|&i| i + base).collect()));
    }
}

/// Subdivision surface Catmull-Clark; tepi terbuka mengikuti aturan garis tepi.
fn catmull_clark(o: &mut Object) {
    (o.verts, o.faces) = subdivide_mesh(&o.verts, &o.faces);
}

/// Inti Catmull-Clark; titik lama tetap di urutan awal.
pub(super) fn subdivide_mesh(old: &[V3], polys: &[Vec<usize>]) -> (Vec<V3>, Vec<Vec<usize>>) {
    let face_points: Vec<V3> = polys.iter().map(|f| f.iter().fold(V3::ZERO, |a, &k| a.add(old[k])).mul(1.0 / f.len() as f32)).collect();
    let mut edges: BTreeMap<(usize, usize), Vec<usize>> = BTreeMap::new();
    for (fi, f) in polys.iter().enumerate() {
        for a in 0..f.len() {
            edges.entry(edge_key(f[a], f[(a + 1) % f.len()])).or_default().push(fi);
        }
    }
    let n = old.len();
    let (mut face_sum, mut face_count) = (vec![V3::ZERO; n], vec![0.0f32; n]);
    for (fi, f) in polys.iter().enumerate() {
        for &v in f {
            face_sum[v] = face_sum[v].add(face_points[fi]);
            face_count[v] += 1.0;
        }
    }
    let (mut mid_sum, mut mid_count) = (vec![V3::ZERO; n], vec![0.0f32; n]);
    let (mut open_sum, mut open_count) = (vec![V3::ZERO; n], vec![0u32; n]);
    let mut verts = old.to_vec();
    let mut edge_id = BTreeMap::new();
    for (&(a, b), faces) in &edges {
        let mid = old[a].add(old[b]).mul(0.5);
        for v in [a, b] {
            mid_sum[v] = mid_sum[v].add(mid);
            mid_count[v] += 1.0;
        }
        let point = if faces.len() == 2 {
            mid.mul(0.5).add(face_points[faces[0]].add(face_points[faces[1]]).mul(0.25))
        } else {
            open_sum[a] = open_sum[a].add(old[b]);
            open_sum[b] = open_sum[b].add(old[a]);
            open_count[a] += 1;
            open_count[b] += 1;
            mid
        };
        edge_id.insert((a, b), verts.len());
        verts.push(point);
    }
    for v in 0..n {
        let p = old[v];
        if open_count[v] == 2 {
            verts[v] = p.mul(0.75).add(open_sum[v].mul(0.125));
        } else if open_count[v] == 0 && face_count[v] > 0.0 {
            let k = mid_count[v];
            let f = face_sum[v].mul(1.0 / face_count[v]);
            let r = mid_sum[v].mul(1.0 / k);
            verts[v] = f.add(r.mul(2.0)).add(p.mul(k - 3.0)).mul(1.0 / k);
        }
    }
    let mut faces = Vec::new();
    for (fi, f) in polys.iter().enumerate() {
        let center = verts.len();
        verts.push(face_points[fi]);
        for a in 0..f.len() {
            let (prev, v, next) = (f[(a + f.len() - 1) % f.len()], f[a], f[(a + 1) % f.len()]);
            faces.push(vec![v, edge_id[&edge_key(v, next)], center, edge_id[&edge_key(prev, v)]]);
        }
    }
    (verts, faces)
}

/// Memberi ketebalan: salinan ke arah dalam, dibalik, dan tepi ditutup.
pub fn solidify(o: &mut Object, thickness: f32) {
    if o.faces.len() * 2 > LIMIT {
        return;
    }
    let base = o.verts.len();
    let mut normals = vec![V3::ZERO; base];
    for f in 0..o.faces.len() {
        let n = o.normal(f);
        for &v in &o.faces[f] {
            normals[v] = normals[v].add(n);
        }
    }
    for v in 0..base {
        let p = o.verts[v].sub(normals[v].norm().mul(thickness));
        o.verts.push(p);
    }
    let rim = boundary(&o.faces);
    let inner: Vec<Vec<usize>> = o.faces.iter().map(|f| f.iter().rev().map(|&i| i + base).collect()).collect();
    o.faces.extend(inner);
    for (a, b) in rim {
        o.faces.push(vec![b, a, a + base, b + base]);
    }
}
