//! UV unwrap: koordinat tekstur per sudut muka (v ke bawah, seperti gambar).

use super::*;

pub type Uv = [f32; 2];

impl Object {
    /// True bila UV cocok dengan susunan muka sekarang.
    pub fn has_uv(&self) -> bool {
        !self.faces.is_empty() && self.uv.len() == self.faces.len() && self.uv.iter().zip(&self.faces).all(|(u, f)| u.len() == f.len())
    }

    fn scaled(&self) -> Vec<V3> {
        self.verts.iter().map(|&p| v3(p.x * self.scale.x, p.y * self.scale.y, p.z * self.scale.z)).collect()
    }

    /// Muka yang arahnya berdekatan dijadikan satu pulau, diproyeksikan datar,
    /// lalu pulau-pulau disusun tanpa tumpang tindih.
    pub fn unwrap_smart(&mut self) {
        let pts = self.scaled();
        let normals: Vec<V3> = self.faces.iter().map(|f| newell(&f.iter().map(|&k| pts[k]).collect::<Vec<_>>())).collect();
        let mut beside: std::collections::BTreeMap<(usize, usize), Vec<usize>> = Default::default();
        for (fi, f) in self.faces.iter().enumerate() {
            for a in 0..f.len() {
                beside.entry(edge_key(f[a], f[(a + 1) % f.len()])).or_default().push(fi);
            }
        }
        let mut done = vec![false; self.faces.len()];
        // (muka-muka, koordinat per sudut, lebar, tinggi)
        let mut islands: Vec<(Vec<usize>, Vec<Vec<Uv>>, f32, f32)> = Vec::new();
        let limit = 50f32.to_radians().cos();
        for seed in 0..self.faces.len() {
            if done[seed] {
                continue;
            }
            done[seed] = true;
            let n = normals[seed];
            let mut members = vec![seed];
            let mut next = 0;
            while next < members.len() {
                let f = &self.faces[members[next]];
                next += 1;
                for a in 0..f.len() {
                    for &g in &beside[&edge_key(f[a], f[(a + 1) % f.len()])] {
                        if !done[g] && normals[g].dot(n) > limit {
                            done[g] = true;
                            members.push(g);
                        }
                    }
                }
            }
            let helper = if n.y.abs() < 0.9 { v3(0.0, 1.0, 0.0) } else { v3(0.0, 0.0, -n.y.signum()) };
            let right = helper.cross(n).norm();
            let up = n.cross(right);
            let mut coords: Vec<Vec<Uv>> = members.iter().map(|&fi| self.faces[fi].iter().map(|&k| [pts[k].dot(right), -pts[k].dot(up)]).collect()).collect();
            let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
            for c in coords.iter().flatten() {
                for a in 0..2 {
                    lo[a] = lo[a].min(c[a]);
                    hi[a] = hi[a].max(c[a]);
                }
            }
            for c in coords.iter_mut().flatten() {
                *c = [c[0] - lo[0], c[1] - lo[1]];
            }
            islands.push((members, coords, hi[0] - lo[0], hi[1] - lo[1]));
        }
        self.pack(islands);
    }

    /// Proyeksi bola: satu peta memanjang seperti peta dunia.
    pub fn unwrap_sphere(&mut self) {
        let pts = self.scaled();
        let center = pts.iter().fold(V3::ZERO, |a, &p| a.add(p)).mul(1.0 / pts.len().max(1) as f32);
        self.uv = self
            .faces
            .iter()
            .map(|f| {
                let mut out: Vec<Uv> = f
                    .iter()
                    .map(|&k| {
                        let d = pts[k].sub(center).norm();
                        [0.5 + d.x.atan2(d.z) / std::f32::consts::TAU, 0.5 - d.y.clamp(-1.0, 1.0).asin() / std::f32::consts::PI]
                    })
                    .collect();
                // Muka yang melintasi sambungan jangan membentang selebar peta.
                if out.iter().any(|c| c[0] > 0.75) {
                    for c in &mut out {
                        if c[0] < 0.25 {
                            c[0] += 1.0;
                        }
                    }
                }
                out
            })
            .collect();
    }

    /// Menyusun pulau-pulau UV tanpa tumpang tindih di kotak 0..1.
    fn pack(&mut self, mut islands: Vec<Island>) {
        if islands.is_empty() {
            return;
        }
        islands.sort_by(|a, b| b.3.total_cmp(&a.3));
        let area: f32 = islands.iter().map(|i| i.2 * i.3).sum();
        let widest = islands.iter().map(|i| i.2).fold(0.0, f32::max);
        let mut side = area.sqrt().max(widest).max(1e-4);
        // Susun per baris; perbesar kotak sampai semuanya muat.
        let (places, gap) = loop {
            let gap = side * 0.012;
            let (mut x, mut y, mut tall) = (gap, gap, 0.0f32);
            let mut places = Vec::with_capacity(islands.len());
            for island in &islands {
                if x + island.2 + gap > side && x > gap {
                    (x, y, tall) = (gap, y + tall + gap, 0.0);
                }
                places.push([x, y]);
                x += island.2 + gap;
                tall = tall.max(island.3);
            }
            if y + tall + gap <= side && widest + 2.0 * gap <= side {
                break (places, gap);
            }
            side = side * 1.08 + gap;
        };
        let _ = gap;
        self.uv = vec![Vec::new(); self.faces.len()];
        for ((members, coords, ..), at) in islands.into_iter().zip(places) {
            for (fi, c) in members.into_iter().zip(coords) {
                self.uv[fi] = c.into_iter().map(|c| [(c[0] + at[0]) / side, (c[1] + at[1]) / side]).collect();
            }
        }
    }

    /// Unwrap mengikuti seam (metode LSCM, seperti "Angle Based/Conformal").
    /// Mengembalikan false bila ada bagian tertutup yang belum diberi seam.
    pub fn unwrap_seams(&mut self) -> bool {
        let pts = self.scaled();
        let mut beside: std::collections::BTreeMap<(usize, usize), Vec<usize>> = Default::default();
        for (fi, f) in self.faces.iter().enumerate() {
            for a in 0..f.len() {
                beside.entry(edge_key(f[a], f[(a + 1) % f.len()])).or_default().push(fi);
            }
        }
        // Sudut muka yang menyatu (tidak dipisah seam) menjadi satu titik UV.
        let mut first = vec![0; self.faces.len()];
        let mut count = 0;
        for (fi, f) in self.faces.iter().enumerate() {
            first[fi] = count;
            count += f.len();
        }
        let mut corner: Vec<usize> = (0..count).collect();
        let mut island: Vec<usize> = (0..self.faces.len()).collect();
        fn root(p: &mut [usize], mut i: usize) -> usize {
            while p[i] != i {
                p[i] = p[p[i]];
                i = p[i];
            }
            i
        }
        let at = |faces: &[Vec<usize>], fi: usize, v: usize| first[fi] + faces[fi].iter().position(|&x| x == v).unwrap_or(0);
        for (&(a, b), faces) in &beside {
            if faces.len() != 2 || self.seams.contains(&(a, b)) {
                continue;
            }
            for v in [a, b] {
                let (x, y) = (root(&mut corner, at(&self.faces, faces[0], v)), root(&mut corner, at(&self.faces, faces[1], v)));
                corner[x] = y;
            }
            let (x, y) = (root(&mut island, faces[0]), root(&mut island, faces[1]));
            island[x] = y;
        }
        let mut groups: std::collections::BTreeMap<usize, Vec<usize>> = Default::default();
        for fi in 0..self.faces.len() {
            groups.entry(root(&mut island, fi)).or_default().push(fi);
        }
        let mut islands = Vec::new();
        for members in groups.into_values() {
            let mut ids = std::collections::BTreeMap::new();
            let mut points = Vec::new();
            let mut faces = Vec::new();
            for &fi in &members {
                let face: Vec<usize> = (0..self.faces[fi].len())
                    .map(|k| {
                        let r = root(&mut corner, first[fi] + k);
                        *ids.entry(r).or_insert_with(|| {
                            points.push(pts[self.faces[fi][k]]);
                            points.len() - 1
                        })
                    })
                    .collect();
                faces.push(face);
            }
            if boundary(&faces).is_empty() {
                return false;
            }
            let flat = lscm(&points, &faces);
            let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
            for c in &flat {
                for a in 0..2 {
                    lo[a] = lo[a].min(c[a]);
                    hi[a] = hi[a].max(c[a]);
                }
            }
            let coords: Vec<Vec<Uv>> = faces.iter().map(|f| f.iter().map(|&i| [flat[i][0] - lo[0], flat[i][1] - lo[1]]).collect()).collect();
            islands.push((members, coords, hi[0] - lo[0], hi[1] - lo[1]));
        }
        self.pack(islands);
        true
    }

    /// Proyeksi kubus (`cylinder` = false) atau silinder.
    pub fn unwrap_project(&mut self, cylinder: bool) {
        let pts = self.scaled();
        if pts.is_empty() {
            return;
        }
        let lo = pts.iter().fold(v3(f32::MAX, f32::MAX, f32::MAX), |m, p| v3(m.x.min(p.x), m.y.min(p.y), m.z.min(p.z)));
        let hi = pts.iter().fold(v3(f32::MIN, f32::MIN, f32::MIN), |m, p| v3(m.x.max(p.x), m.y.max(p.y), m.z.max(p.z)));
        let mid = lo.add(hi).mul(0.5);
        let size = hi.sub(lo);
        let span = size.x.max(size.y).max(size.z).max(1e-5);
        self.uv = self
            .faces
            .iter()
            .map(|f| {
                let corners: Vec<V3> = f.iter().map(|&k| pts[k].sub(mid)).collect();
                let n = newell(&corners);
                let mut out: Vec<Uv> = corners
                    .iter()
                    .map(|p| {
                        if cylinder {
                            [0.5 + p.x.atan2(p.z) / std::f32::consts::TAU, 0.5 - p.y / size.y.max(1e-5)]
                        } else if n.x.abs() >= n.y.abs() && n.x.abs() >= n.z.abs() {
                            [0.5 - p.z / span * n.x.signum(), 0.5 - p.y / span]
                        } else if n.y.abs() >= n.z.abs() {
                            [0.5 + p.x / span, 0.5 + p.z / span * n.y.signum()]
                        } else {
                            [0.5 + p.x / span * n.z.signum(), 0.5 - p.y / span]
                        }
                    })
                    .collect();
                if cylinder && out.iter().any(|c| c[0] > 0.75) {
                    for c in &mut out {
                        if c[0] < 0.25 {
                            c[0] += 1.0;
                        }
                    }
                }
                out
            })
            .collect();
    }
}

/// (muka-muka, koordinat per sudut, lebar, tinggi)
type Island = (Vec<usize>, Vec<Vec<Uv>>, f32, f32);

/// Least Squares Conformal Maps: membentangkan satu pulau dengan sudut terjaga.
fn lscm(points: &[V3], faces: &[Vec<usize>]) -> Vec<Uv> {
    let n = points.len();
    // Tiap segitiga menghasilkan dua persamaan: [(titik, re, im); 3].
    let mut rows: Vec<[(usize, f32, f32); 3]> = Vec::new();
    let mut area3 = 0.0;
    for f in faces {
        for k in 1..f.len() - 1 {
            let v = [f[0], f[k], f[k + 1]];
            let (e1, e2) = (points[v[1]].sub(points[v[0]]), points[v[2]].sub(points[v[0]]));
            let len = e1.len();
            let normal = e1.cross(e2);
            let double = normal.len();
            if len < 1e-7 || double < 1e-12 {
                continue;
            }
            let ax = e1.mul(1.0 / len);
            let ay = normal.cross(e1).norm();
            let q = [[0.0, 0.0], [len, 0.0], [e2.dot(ax), e2.dot(ay)]];
            let w = 1.0 / double.sqrt();
            rows.push(std::array::from_fn(|j| {
                let (a, b) = (q[(j + 1) % 3], q[(j + 2) % 3]);
                (v[j], (b[0] - a[0]) * w, (b[1] - a[1]) * w)
            }));
            area3 += double * 0.5;
        }
    }
    // Dua titik yang saling berjauhan dikunci agar hasil tidak mengecil jadi nol.
    let far = |from: usize| (0..n).max_by(|&a, &b| points[a].sub(points[from]).len().total_cmp(&points[b].sub(points[from]).len())).unwrap_or(0);
    let p = far(0);
    let q = far(p);
    let mut x = vec![0.0f32; 2 * n];
    x[2 * q] = points[q].sub(points[p]).len();
    let free: Vec<bool> = (0..2 * n).map(|i| i / 2 != p && i / 2 != q).collect();
    let apply = |x: &[f32]| -> Vec<f32> {
        rows.iter()
            .flat_map(|r| {
                let (mut re, mut im) = (0.0, 0.0);
                for &(v, wr, wi) in r {
                    re += wr * x[2 * v] - wi * x[2 * v + 1];
                    im += wi * x[2 * v] + wr * x[2 * v + 1];
                }
                [re, im]
            })
            .collect()
    };
    let back = |y: &[f32]| -> Vec<f32> {
        let mut out = vec![0.0; 2 * n];
        for (k, r) in rows.iter().enumerate() {
            for &(v, wr, wi) in r {
                out[2 * v] += wr * y[2 * k] + wi * y[2 * k + 1];
                out[2 * v + 1] += -wi * y[2 * k] + wr * y[2 * k + 1];
            }
        }
        for (o, &f) in out.iter_mut().zip(&free) {
            if !f {
                *o = 0.0;
            }
        }
        out
    };
    // Conjugate gradient pada persamaan normal (CGLS).
    let mut r: Vec<f32> = apply(&x).into_iter().map(|v| -v).collect();
    let mut s = back(&r);
    let mut d = s.clone();
    let mut gamma: f32 = s.iter().map(|v| v * v).sum();
    for _ in 0..(4 * n).clamp(50, 1500) {
        if gamma < 1e-12 {
            break;
        }
        let q = apply(&d);
        let alpha = gamma / q.iter().map(|v| v * v).sum::<f32>().max(1e-20);
        x.iter_mut().zip(&d).for_each(|(x, d)| *x += alpha * d);
        r.iter_mut().zip(&q).for_each(|(r, q)| *r -= alpha * q);
        s = back(&r);
        let next: f32 = s.iter().map(|v| v * v).sum();
        let beta = next / gamma;
        d = s.iter().zip(&d).map(|(s, d)| s + beta * d).collect();
        gamma = next;
    }
    let mut out: Vec<Uv> = (0..n).map(|i| [x[2 * i], x[2 * i + 1]]).collect();
    // Samakan luasnya dengan luas asli supaya ukuran antar pulau seimbang.
    let area2: f32 = faces.iter().map(|f| (0..f.len()).map(|k| {
        let (a, b) = (out[f[k]], out[f[(k + 1) % f.len()]]);
        a[0] * b[1] - b[0] * a[1]
    }).sum::<f32>().abs() * 0.5).sum();
    let scale = (area3 / area2.max(1e-12)).sqrt();
    out.iter_mut().for_each(|c| *c = [c[0] * scale, c[1] * scale]);
    out
}
