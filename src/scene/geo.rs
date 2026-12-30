//! Geometry Nodes dan Grease Pencil: keduanya menghasilkan mesh.

use super::*;

const LIMIT: usize = 20_000;

/// (titik, muka)
type Geometry = (Vec<V3>, Vec<Vec<usize>>);

fn append(into: &mut Geometry, part: &Geometry, place: impl Fn(V3) -> V3) {
    let base = into.0.len();
    into.0.extend(part.0.iter().map(|&p| place(p)));
    into.1.extend(part.1.iter().map(|f| f.iter().map(|&k| k + base).collect()));
}

fn as_object(g: Geometry) -> Object {
    let mut o = Object::empty("");
    (o.verts, o.faces) = g;
    o
}

/// Titik acak merata di permukaan (seperti Distribute Points on Faces).
fn scatter_points(g: &Geometry, count: usize, seed: u32) -> Vec<V3> {
    let mut triangles = Vec::new();
    let mut total = 0.0f32;
    for f in &g.1 {
        for i in 1..f.len().saturating_sub(1) {
            let t = [g.0[f[0]], g.0[f[i]], g.0[f[i + 1]]];
            total += t[1].sub(t[0]).cross(t[2].sub(t[0])).len();
            triangles.push((total, t));
        }
    }
    if total <= 0.0 {
        return Vec::new();
    }
    (0..count)
        .map(|k| {
            let r = |i: u32| sim::random(seed.wrapping_mul(7919).wrapping_add(k as u32 * 3 + i));
            let at = triangles.partition_point(|t| t.0 < r(0) * total).min(triangles.len() - 1);
            let [a, b, c] = triangles[at].1;
            let (s, v) = (r(1).sqrt(), r(2));
            a.mul(1.0 - s).add(b.mul(s * (1.0 - v))).add(c.mul(s * v))
        })
        .collect()
}

fn output(graph: &NodeGraph, index: usize, input: &Geometry) -> Geometry {
    let n = &graph.nodes[index];
    let source = |slot: usize| n.inputs[slot].map_or((Vec::new(), Vec::new()), |k| output(graph, k, input));
    match n.kind {
        NodeKind::GeoInput => input.clone(),
        NodeKind::GeoShape => {
            let shapes = [Shape::Cube, Shape::Sphere, Shape::Cylinder, Shape::Cone, Shape::Torus, Shape::Plane];
            let o = Object::new(shapes[n.op as usize % shapes.len()]);
            (o.verts, o.faces)
        }
        NodeKind::GeoMove => {
            let mut g = source(0);
            g.0.iter_mut().for_each(|p| *p = p.add(n.color));
            g
        }
        NodeKind::GeoScale => {
            let mut g = source(0);
            g.0.iter_mut().for_each(|p| *p = p.mul(n.value));
            g
        }
        NodeKind::GeoTwist => {
            let mut g = source(0);
            g.0.iter_mut().for_each(|p| *p = rot_y(*p, p.y * n.value));
            g
        }
        NodeKind::GeoNoise => {
            let mut g = source(0);
            g.0.iter_mut().for_each(|p| {
                let q = p.mul(n.value2);
                let offset = |s: f32| noise(q.add(v3(s, s * 1.7, s * 2.3))) - 0.5;
                *p = p.add(v3(offset(0.0), offset(11.0), offset(23.0)).mul(n.value * 2.0));
            });
            g
        }
        NodeKind::GeoSubdivide => {
            let mut o = as_object(source(0));
            for _ in 0..(n.value.round() as usize).min(3) {
                if o.faces.len() * 4 <= LIMIT {
                    split_faces(&mut o);
                }
            }
            (o.verts, o.faces)
        }
        NodeKind::GeoExtrude => {
            let mut o = as_object(source(0));
            if o.faces.len() * 5 <= LIMIT {
                let all = (0..o.faces.len()).collect();
                o.extrude_faces(&all, n.value);
            }
            (o.verts, o.faces)
        }
        NodeKind::GeoInstance => {
            let (points, shape) = (source(0), source(1));
            let mut out = (Vec::new(), Vec::new());
            for &p in &points.0 {
                if out.1.len() + shape.1.len() > LIMIT {
                    break;
                }
                append(&mut out, &shape, |q| q.mul(n.value).add(p));
            }
            out
        }
        NodeKind::GeoJoin => {
            let mut a = source(0);
            let b = source(1);
            if a.1.len() + b.1.len() <= LIMIT {
                append(&mut a, &b, |p| p);
            }
            a
        }
        NodeKind::GeoRotate => {
            let mut g = source(0);
            let turn = Affine::trs(V3::ZERO, n.color.mul(std::f32::consts::PI / 180.0), v3(1.0, 1.0, 1.0));
            g.0.iter_mut().for_each(|p| *p = turn.apply(*p));
            g
        }
        NodeKind::GeoMirror | NodeKind::GeoArray | NodeKind::GeoSolidify | NodeKind::GeoSmooth => {
            let mut o = as_object(source(0));
            match n.kind {
                NodeKind::GeoMirror => mirror(&mut o, n.op.min(2) as usize),
                NodeKind::GeoArray => array(&mut o, (n.value.round() as usize).clamp(1, 50), n.color),
                NodeKind::GeoSolidify => solidify(&mut o, n.value),
                _ => {
                    let kind = MOD_EFFECTS.iter().position(|e| e.name == "Smooth").unwrap_or(0);
                    effect(&mut o, kind, 0.5, n.value.round().clamp(0.0, 30.0), 0.0);
                }
            }
            (o.verts, o.faces)
        }
        NodeKind::GeoScatter => (scatter_points(&source(0), (n.value.round() as usize).clamp(0, 2000), n.value2 as u32), Vec::new()),
        NodeKind::GeoDelete => {
            let mut g = source(0);
            let mut k = 0u32;
            g.1.retain(|_| {
                k += 1;
                sim::random(k * 31 + 7) >= n.value
            });
            g
        }
        NodeKind::GeoEffect => {
            let mut o = as_object(source(0));
            effect(&mut o, (n.op as usize).min(MOD_EFFECTS.len() - 1), n.value, n.value2, 0.0);
            (o.verts, o.faces)
        }
        NodeKind::GeoElements => scale_elements(&source(0), n.value),
        NodeKind::GeoDual => dual(&source(0)),
        NodeKind::GeoMerge => merge_by_distance(&source(0), n.value),
        NodeKind::GeoBounds => {
            let g = source(0);
            if g.0.is_empty() {
                return g;
            }
            let (mut lo, mut hi) = (g.0[0], g.0[0]);
            for p in &g.0 {
                lo = v3(lo.x.min(p.x), lo.y.min(p.y), lo.z.min(p.z));
                hi = v3(hi.x.max(p.x), hi.y.max(p.y), hi.z.max(p.z));
            }
            let cube = Object::new(Shape::Cube);
            let span = cube.verts.iter().fold(0.0f32, |a, p| a.max(p.x.abs()));
            let (mid, half) = (lo.add(hi).mul(0.5), hi.sub(lo).mul(0.5 / span));
            (cube.verts.iter().map(|p| mid.add(v3(p.x * half.x, p.y * half.y, p.z * half.z))).collect(), cube.faces)
        }
        NodeKind::GeoRandomInstance => {
            let (points, shape) = (source(0), source(1));
            let mut out = (Vec::new(), Vec::new());
            for (k, &p) in points.0.iter().enumerate() {
                if out.1.len() + shape.1.len() > LIMIT {
                    break;
                }
                let r = |i: u32| sim::random(k as u32 * 3 + i + 17);
                let size = n.value * (1.0 - n.value2.clamp(0.0, 1.0) * r(0));
                let turn = r(1) * std::f32::consts::TAU;
                append(&mut out, &shape, |q| rot_y(q.mul(size), turn).add(p));
            }
            out
        }
        NodeKind::GeoBoolean => {
            let (mut a, b) = (as_object(source(0)), as_object(source(1)));
            // Urutan boolean::apply: 0 = a - b, 1 = gabung, 2 = irisan.
            boolean::apply(&mut a, &b, [1, 0, 2][n.op.min(2) as usize]);
            (a.verts, a.faces)
        }
        NodeKind::GeoHull => convex_hull(&source(0).0),
        NodeKind::GeoFlip => {
            let mut g = source(0);
            g.1.iter_mut().for_each(|f| f.reverse());
            g
        }
        NodeKind::GeoInset => inset(&source(0), n.value, n.value2),
        NodeKind::GeoSeparate => {
            let g = source(0);
            let (axis, sign) = (n.op as usize / 2 % 3, if n.op % 2 == 0 { 1.0 } else { -1.0 });
            let faces = g
                .1
                .iter()
                .filter(|f| {
                    let c = f.iter().fold(V3::ZERO, |a, &k| a.add(g.0[k])).mul(1.0 / f.len() as f32);
                    ([c.x, c.y, c.z][axis] - n.value) * sign <= 1e-4
                })
                .cloned()
                .collect();
            compact((g.0, faces))
        }
        NodeKind::GeoRadial => {
            let g = source(0);
            let count = (n.value.round() as usize).clamp(1, 64);
            let mut out = (Vec::new(), Vec::new());
            for k in 0..count {
                if out.1.len() + g.1.len() > LIMIT {
                    break;
                }
                let turn = k as f32 / count as f32 * std::f32::consts::TAU;
                append(&mut out, &g, |q| rot_y(q.add(v3(n.value2, 0.0, 0.0)), turn));
            }
            out
        }
        NodeKind::GeoGrid => {
            let cells = (n.value.round() as usize).clamp(1, 100);
            let size = n.value2;
            let at = |i: usize| (i as f32 / cells as f32 - 0.5) * size;
            let verts = (0..=cells).flat_map(|z| (0..=cells).map(move |x| v3(at(x), 0.0, at(z)))).collect();
            let row = cells + 1;
            let faces = (0..cells).flat_map(|z| (0..cells).map(move |x| vec![z * row + x, (z + 1) * row + x, (z + 1) * row + x + 1, z * row + x + 1])).collect();
            (verts, faces)
        }
        NodeKind::GeoPolygon => {
            let sides = (n.value.round() as usize).clamp(3, 128);
            // Urutan titik menghadap ke atas.
            let verts = (0..sides)
                .map(|k| {
                    let a = -(k as f32) / sides as f32 * std::f32::consts::TAU;
                    v3(a.cos() * n.value2, 0.0, a.sin() * n.value2)
                })
                .collect();
            (verts, vec![(0..sides).collect()])
        }
        NodeKind::GeoFaceInstance => {
            let (base, shape) = (source(0), source(1));
            let mut out = (Vec::new(), Vec::new());
            for f in &base.1 {
                if out.1.len() + shape.1.len() > LIMIT {
                    break;
                }
                let center = f.iter().fold(V3::ZERO, |a, &k| a.add(base.0[k])).mul(1.0 / f.len() as f32);
                // Sumbu Y bentuk mengikuti arah muka.
                let up = face_normal(&base.0, f);
                let side = up.cross(if up.y.abs() < 0.9 { v3(0.0, 1.0, 0.0) } else { v3(1.0, 0.0, 0.0) }).norm();
                let front = side.cross(up);
                append(&mut out, &shape, |q| center.add(side.mul(q.x * n.value)).add(up.mul(q.y * n.value)).add(front.mul(q.z * n.value)));
            }
            out
        }
        NodeKind::GeoSimple => {
            let mut g = source(0);
            for _ in 0..(n.value.round() as usize).min(5) {
                if g.1.iter().map(Vec::len).sum::<usize>() > LIMIT {
                    break;
                }
                g = split_simple(&g);
            }
            g
        }
        NodeKind::GeoFill => fill_holes(source(0)),
        _ => source(0),
    }
}

fn face_normal(verts: &[V3], f: &[usize]) -> V3 {
    let mut n = V3::ZERO;
    for a in 0..f.len() {
        let (p, q) = (verts[f[a]], verts[f[(a + 1) % f.len()]]);
        n = n.add(v3((p.y - q.y) * (p.z + q.z), (p.z - q.z) * (p.x + q.x), (p.x - q.x) * (p.y + q.y)));
    }
    n.norm()
}

/// Buang titik yang tidak dipakai muka mana pun.
fn compact(g: Geometry) -> Geometry {
    let mut map = vec![usize::MAX; g.0.len()];
    let mut verts = Vec::new();
    let faces = g
        .1
        .iter()
        .map(|f| {
            f.iter()
                .map(|&k| {
                    if map[k] == usize::MAX {
                        map[k] = verts.len();
                        verts.push(g.0[k]);
                    }
                    map[k]
                })
                .collect()
        })
        .collect();
    (verts, faces)
}

fn inset(g: &Geometry, factor: f32, depth: f32) -> Geometry {
    let mut out: Geometry = (g.0.clone(), Vec::new());
    for f in &g.1 {
        if out.1.len() > LIMIT {
            out.1.push(f.clone());
            continue;
        }
        let center = f.iter().fold(V3::ZERO, |a, &k| a.add(g.0[k])).mul(1.0 / f.len() as f32);
        let lift = face_normal(&g.0, f).mul(depth);
        let base = out.0.len();
        out.0.extend(f.iter().map(|&k| center.add(g.0[k].sub(center).mul(factor)).add(lift)));
        let count = f.len();
        for a in 0..count {
            let b = (a + 1) % count;
            out.1.push(vec![f[a], f[b], base + b, base + a]);
        }
        out.1.push((base..base + count).collect());
    }
    out
}

/// Tiap muka jadi segi empat per sudut, tanpa menghaluskan bentuk.
fn split_simple(g: &Geometry) -> Geometry {
    let mut verts = g.0.clone();
    let mut mids = std::collections::BTreeMap::new();
    let mut faces = Vec::new();
    for f in &g.1 {
        let count = f.len();
        let edge: Vec<usize> = (0..count)
            .map(|a| {
                let (p, q) = (f[a], f[(a + 1) % count]);
                *mids.entry((p.min(q), p.max(q))).or_insert_with(|| {
                    verts.push(g.0[p].add(g.0[q]).mul(0.5));
                    verts.len() - 1
                })
            })
            .collect();
        let center = verts.len();
        verts.push(f.iter().fold(V3::ZERO, |a, &k| a.add(g.0[k])).mul(1.0 / count as f32));
        for a in 0..count {
            faces.push(vec![f[a], edge[a], center, edge[(a + count - 1) % count]]);
        }
    }
    (verts, faces)
}

/// Tutup setiap lingkar tepi terbuka dengan satu muka.
fn fill_holes(mut g: Geometry) -> Geometry {
    let mut used = std::collections::BTreeSet::new();
    for f in &g.1 {
        for a in 0..f.len() {
            used.insert((f[a], f[(a + 1) % f.len()]));
        }
    }
    // Sisi tanpa pasangan, dibalik supaya muka penutup menghadap sama.
    let mut open: std::collections::BTreeMap<usize, usize> = used.iter().filter(|&&(a, b)| !used.contains(&(b, a))).map(|&(a, b)| (b, a)).collect();
    while let Some((&start, _)) = open.iter().next() {
        let (mut at, mut ring) = (start, Vec::new());
        while let Some(next) = open.remove(&at) {
            ring.push(at);
            at = next;
        }
        if at == start && ring.len() >= 3 {
            g.1.push(ring);
        }
    }
    g
}

/// Selubung cembung bertahap; dibatasi 600 titik supaya cepat.
fn convex_hull(points: &[V3]) -> Geometry {
    let step = points.len().div_ceil(600).max(1);
    let p: Vec<V3> = points.iter().step_by(step).copied().collect();
    let far = |score: &dyn Fn(V3) -> f32| (0..p.len()).max_by(|&a, &b| score(p[a]).total_cmp(&score(p[b]))).unwrap_or(0);
    if p.len() < 4 {
        return (Vec::new(), Vec::new());
    }
    // Empat titik awal yang tidak sebidang.
    let a = far(&|q| -q.x);
    let b = far(&|q| q.sub(p[a]).len());
    let c = far(&|q| q.sub(p[a]).cross(p[b].sub(p[a])).len());
    let normal = p[b].sub(p[a]).cross(p[c].sub(p[a])).norm();
    let d = far(&|q| q.sub(p[a]).dot(normal).abs());
    let height = p[d].sub(p[a]).dot(normal);
    if height.abs() < 1e-5 {
        return (Vec::new(), Vec::new());
    }
    let (b, c) = if height > 0.0 { (c, b) } else { (b, c) };
    let mut faces = vec![[a, b, c], [a, d, b], [b, d, c], [c, d, a]];
    for i in 0..p.len() {
        let above = |f: &[usize; 3]| {
            let n = p[f[1]].sub(p[f[0]]).cross(p[f[2]].sub(p[f[0]])).norm();
            p[i].sub(p[f[0]]).dot(n) > 1e-5
        };
        let (seen, mut kept): (Vec<[usize; 3]>, Vec<[usize; 3]>) = faces.iter().partition(|f| above(f));
        if seen.is_empty() {
            continue;
        }
        let edges: std::collections::BTreeSet<(usize, usize)> = seen.iter().flat_map(|f| [(f[0], f[1]), (f[1], f[2]), (f[2], f[0])]).collect();
        kept.extend(edges.iter().filter(|&&(u, v)| !edges.contains(&(v, u))).map(|&(u, v)| [u, v, i]));
        faces = kept;
    }
    compact((p, faces.iter().map(|f| f.to_vec()).collect()))
}

/// Tiap muka mengecil/membesar terhadap pusatnya sendiri (Scale Elements).
fn scale_elements(g: &Geometry, factor: f32) -> Geometry {
    let mut out: Geometry = (Vec::new(), Vec::new());
    for f in &g.1 {
        let center = f.iter().fold(V3::ZERO, |a, &k| a.add(g.0[k])).mul(1.0 / f.len() as f32);
        let base = out.0.len();
        out.0.extend(f.iter().map(|&k| center.add(g.0[k].sub(center).mul(factor))));
        out.1.push((base..base + f.len()).collect());
    }
    out
}

/// Dual mesh: pusat muka menjadi titik, titik dalam menjadi muka.
fn dual(g: &Geometry) -> Geometry {
    let centers: Vec<V3> = g.1.iter().map(|f| f.iter().fold(V3::ZERO, |a, &k| a.add(g.0[k])).mul(1.0 / f.len() as f32)).collect();
    // Untuk tiap titik: muka yang dimulai dari tetangga sebelumnya -> (muka, tetangga sesudahnya).
    let mut fans = vec![std::collections::BTreeMap::new(); g.0.len()];
    for (fi, f) in g.1.iter().enumerate() {
        for k in 0..f.len() {
            let (prev, next) = (f[(k + f.len() - 1) % f.len()], f[(k + 1) % f.len()]);
            fans[f[k]].insert(next, (fi, prev));
        }
    }
    let mut faces = Vec::new();
    for fan in &fans {
        let Some(&start) = fan.keys().next() else { continue };
        let (mut at, mut ring) = (start, Vec::new());
        while let Some(&(face, prev)) = fan.get(&at) {
            ring.push(face);
            at = prev;
            if at == start || ring.len() > fan.len() {
                break;
            }
        }
        // Hanya kipas tertutup (titik di tepi terbuka dilewati).
        if at == start && ring.len() >= 3 && ring.len() == fan.len() {
            faces.push(ring);
        }
    }
    (centers, faces)
}

/// Titik yang berdekatan disatukan (Merge by Distance).
fn merge_by_distance(g: &Geometry, distance: f32) -> Geometry {
    let d = distance.max(1e-4);
    let cell = |p: V3| [(p.x / d).floor() as i32, (p.y / d).floor() as i32, (p.z / d).floor() as i32];
    let mut grid: std::collections::HashMap<[i32; 3], Vec<usize>> = Default::default();
    let mut verts: Vec<V3> = Vec::new();
    let map: Vec<usize> = g
        .0
        .iter()
        .map(|&p| {
            let c = cell(p);
            for n in 0..27 {
                let key = [c[0] + n % 3 - 1, c[1] + n / 3 % 3 - 1, c[2] + n / 9 - 1];
                if let Some(&k) = grid.get(&key).and_then(|list| list.iter().find(|&&k| verts[k].sub(p).len() <= d)) {
                    return k;
                }
            }
            grid.entry(c).or_default().push(verts.len());
            verts.push(p);
            verts.len() - 1
        })
        .collect();
    let faces = g
        .1
        .iter()
        .filter_map(|f| {
            let mut new: Vec<usize> = Vec::new();
            for &k in f {
                if !new.contains(&map[k]) {
                    new.push(map[k]);
                }
            }
            (new.len() >= 3).then_some(new)
        })
        .collect();
    (verts, faces)
}

impl NodeGraph {
    /// Graf geometri baru: masukan langsung ke keluaran.
    pub fn geometry() -> NodeGraph {
        let mut out = Node::new(NodeKind::GeoOutput, 330.0, 40.0);
        out.inputs[0] = Some(1);
        NodeGraph { nodes: vec![out, Node::new(NodeKind::GeoInput, 40.0, 40.0)] }
    }

    pub fn apply_geometry(&self, o: &mut Object) {
        let input = (std::mem::take(&mut o.verts), std::mem::take(&mut o.faces));
        (o.verts, o.faces) = output(self, 0, &input);
        o.mask.clear();
        o.uv.clear();
    }
}

// ---------- Grease Pencil ----------

#[derive(Clone)]
pub struct Line {
    pub points: Vec<V3>,
    pub radius: f32,
}

#[derive(Clone)]
pub struct Grease {
    /// (frame, goresan), urut menurut frame.
    pub frames: Vec<(u32, Vec<Line>)>,
    /// Frame yang sedang tampil.
    pub now: u32,
}

impl Grease {
    pub fn new() -> Grease {
        Grease { frames: Vec::new(), now: 1 }
    }

    /// Gambar yang berlaku: frame terakhir yang tidak melewati `now`.
    pub fn current(&self) -> Option<usize> {
        self.frames.iter().rposition(|f| f.0 <= self.now).or_else(|| (!self.frames.is_empty()).then_some(0))
    }

    /// Frame gambar baru di `now`; `copy` menyalin gambar sebelumnya.
    pub fn new_frame(&mut self, copy: bool) {
        let lines = self.current().filter(|_| copy).map_or(Vec::new(), |k| self.frames[k].1.clone());
        match self.frames.binary_search_by_key(&self.now, |f| f.0) {
            Ok(k) => self.frames[k].1 = lines,
            Err(k) => self.frames.insert(k, (self.now, lines)),
        }
    }

    pub fn add_line(&mut self, line: Line) {
        if self.current().is_none() {
            self.new_frame(false);
        }
        if let Some(k) = self.current() {
            self.frames[k].1.push(line);
        }
    }

    /// Goresan menjadi pipa segi lima.
    pub fn mesh(&self) -> (Vec<V3>, Vec<Vec<usize>>) {
        let (mut verts, mut faces) = (Vec::new(), Vec::new());
        const SIDES: usize = 5;
        for line in self.current().map_or(&[][..], |k| self.frames[k].1.as_slice()) {
            let n = line.points.len();
            if n < 2 {
                continue;
            }
            let base = verts.len();
            let mut side = V3::ZERO;
            for i in 0..n {
                let along = line.points[(i + 1).min(n - 1)].sub(line.points[i.saturating_sub(1)]).norm();
                // Bingkai diteruskan supaya pipa tidak terpilin.
                let mut u = side.sub(along.mul(side.dot(along)));
                if u.len() < 0.1 {
                    u = along.cross(if along.y.abs() < 0.9 { v3(0.0, 1.0, 0.0) } else { v3(1.0, 0.0, 0.0) });
                }
                side = u.norm();
                let w = along.cross(side);
                for k in 0..SIDES {
                    let a = k as f32 / SIDES as f32 * std::f32::consts::TAU;
                    verts.push(line.points[i].add(side.mul(a.cos() * line.radius)).add(w.mul(a.sin() * line.radius)));
                }
            }
            for i in 0..n - 1 {
                for k in 0..SIDES {
                    let (a, b) = (base + i * SIDES + k, base + i * SIDES + (k + 1) % SIDES);
                    faces.push(vec![a, b, b + SIDES, a + SIDES]);
                }
            }
            faces.push((0..SIDES).rev().map(|k| base + k).collect());
            faces.push((0..SIDES).map(|k| base + (n - 1) * SIDES + k).collect());
        }
        (verts, faces)
    }
}
