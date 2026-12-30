//! Medan jarak bertanda dari mesh segitiga, supaya penghalang cekung (mangkuk,
//! gelas, saluran) menahan cairan mengikuti bentuk aslinya.

use super::*;

/// Titik grid terbanyak pada sumbu terpanjang.
const RESOLUTION: f32 = 64.0;

pub struct Sdf {
    origin: V3,
    cell: f32,
    n: [usize; 3],
    dist: Vec<f32>,
}

/// Titik pada segitiga yang terdekat dengan `p`.
fn closest(p: V3, [a, b, c]: [V3; 3]) -> V3 {
    let (ab, ac, ap) = (b.sub(a), c.sub(a), p.sub(a));
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = p.sub(b);
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return a.add(ab.mul(d1 / (d1 - d3)));
    }
    let cp = p.sub(c);
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return a.add(ac.mul(d2 / (d2 - d6)));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 >= d3 && d5 >= d6 {
        return b.add(c.sub(b).mul((d4 - d3) / ((d4 - d3) + (d5 - d6))));
    }
    let denom = 1.0 / (va + vb + vc);
    a.add(ab.mul(vb * denom)).add(ac.mul(vc * denom))
}

/// Setiap rusuk dipakai genap kali = mesh tertutup.
fn closed(faces: &[Vec<usize>]) -> bool {
    let mut edges: std::collections::HashMap<(usize, usize), u32> = Default::default();
    for f in faces {
        for k in 0..f.len() {
            let (a, b) = (f[k], f[(k + 1) % f.len()]);
            *edges.entry((a.min(b), a.max(b))).or_insert(0) += 1;
        }
    }
    edges.values().all(|&n| n % 2 == 0)
}

impl Sdf {
    /// `detail` = ukuran sel cairan; mesh terbuka diberi tebal sebesar itu.
    pub fn new(verts: &[V3], faces: &[Vec<usize>], detail: f32) -> Option<Sdf> {
        let tris: Vec<[V3; 3]> = faces
            .iter()
            .flat_map(|f| {
                let pts: Vec<V3> = f.iter().map(|&k| verts[k]).collect();
                triangulate(&pts).into_iter().map(move |t| [pts[t[0]], pts[t[1]], pts[t[2]]])
            })
            .filter(|t| t[1].sub(t[0]).cross(t[2].sub(t[0])).len() > 1e-9)
            .collect();
        let first = tris.first()?[0];
        let (mut lo, mut hi) = (first, first);
        for p in tris.iter().flatten() {
            lo = v3(lo.x.min(p.x), lo.y.min(p.y), lo.z.min(p.z));
            hi = v3(hi.x.max(p.x), hi.y.max(p.y), hi.z.max(p.z));
        }
        let size = hi.sub(lo);
        let cell = (size.x.max(size.y).max(size.z) / RESOLUTION).max(detail * 0.4);
        let origin = lo.sub(v3(cell, cell, cell).mul(3.0));
        let count = |s: f32| (s / cell).ceil() as usize + 7;
        let n = [count(size.x), count(size.y), count(size.z)];
        let total = n[0] * n[1] * n[2];
        let node = |i: usize| origin.add(v3((i % n[0]) as f32, (i / n[0] % n[1]) as f32, (i / (n[0] * n[1])) as f32).mul(cell));
        let mut dist = vec![f32::MAX; total];
        let mut near = vec![V3::ZERO; total];
        // Pita sempit di sekitar permukaan dihitung tepat.
        for &t in &tris {
            let range: [(usize, usize); 3] = std::array::from_fn(|a| {
                let get = |p: V3| [p.x, p.y, p.z][a];
                let (lo, hi) = (get(t[0]).min(get(t[1])).min(get(t[2])), get(t[0]).max(get(t[1])).max(get(t[2])));
                let o = get(origin);
                ((((lo - o) / cell) as usize).saturating_sub(2), (((hi - o) / cell) as usize + 3).min(n[a] - 1))
            });
            for z in range[2].0..=range[2].1 {
                for y in range[1].0..=range[1].1 {
                    for x in range[0].0..=range[0].1 {
                        let i = x + n[0] * (y + n[1] * z);
                        let p = node(i);
                        let q = closest(p, t);
                        let d = p.sub(q).len();
                        if d < dist[i] {
                            (dist[i], near[i]) = (d, q);
                        }
                    }
                }
            }
        }
        // Sisanya meminjam titik terdekat dari tetangga (sapuan delapan arah).
        let stride = [1isize, n[0] as isize, (n[0] * n[1]) as isize];
        for sweep in 0..8 {
            let dir: [isize; 3] = std::array::from_fn(|a| if sweep >> a & 1 == 0 { 1 } else { -1 });
            let order = |a: usize, k: usize| if dir[a] > 0 { k } else { n[a] - 1 - k };
            for kz in 0..n[2] {
                for ky in 0..n[1] {
                    for kx in 0..n[0] {
                        let at = [order(0, kx), order(1, ky), order(2, kz)];
                        let i = at[0] + n[0] * (at[1] + n[1] * at[2]);
                        let p = node(i);
                        for a in 0..3 {
                            let back = at[a] as isize - dir[a];
                            if back < 0 || back >= n[a] as isize {
                                continue;
                            }
                            let j = (i as isize - dir[a] * stride[a]) as usize;
                            if dist[j] < f32::MAX {
                                let d = p.sub(near[j]).len();
                                if d < dist[i] {
                                    (dist[i], near[i]) = (d, near[j]);
                                }
                            }
                        }
                    }
                }
            }
        }
        if closed(faces) {
            // Dalam/luar: hitung tembusan sinar sepanjang X tiap baris grid.
            let mut hits: Vec<Vec<f32>> = vec![Vec::new(); n[1] * n[2]];
            // Geseran kecil supaya sinar tidak tepat mengenai rusuk.
            let shift = (cell * 1.3e-3, cell * 0.7e-3);
            for &[a, b, c] in &tris {
                let area = (b.y - a.y) * (c.z - a.z) - (c.y - a.y) * (b.z - a.z);
                if area.abs() < 1e-12 {
                    continue;
                }
                let span = |lo: f32, hi: f32, o: f32, s: f32, count: usize| (((lo - o - s) / cell).ceil().max(0.0) as usize, (((hi - o - s) / cell).floor().max(-1.0) as isize).min(count as isize - 1));
                let (y0, y1) = span(a.y.min(b.y).min(c.y), a.y.max(b.y).max(c.y), origin.y, shift.0, n[1]);
                let (z0, z1) = span(a.z.min(b.z).min(c.z), a.z.max(b.z).max(c.z), origin.z, shift.1, n[2]);
                for z in z0 as isize..=z1 {
                    for y in y0 as isize..=y1 {
                        let (py, pz) = (origin.y + y as f32 * cell + shift.0, origin.z + z as f32 * cell + shift.1);
                        let u = ((py - a.y) * (c.z - a.z) - (c.y - a.y) * (pz - a.z)) / area;
                        let v = ((b.y - a.y) * (pz - a.z) - (py - a.y) * (b.z - a.z)) / area;
                        if u >= 0.0 && v >= 0.0 && u + v <= 1.0 {
                            hits[y as usize + n[1] * z as usize].push(a.x + (b.x - a.x) * u + (c.x - a.x) * v);
                        }
                    }
                }
            }
            for (row, list) in hits.iter_mut().enumerate() {
                list.sort_by(f32::total_cmp);
                let mut passed = 0;
                for x in 0..n[0] {
                    let px = origin.x + x as f32 * cell;
                    while passed < list.len() && list[passed] < px {
                        passed += 1;
                    }
                    if passed % 2 == 1 {
                        let i = x + n[0] * row;
                        dist[i] = -dist[i];
                    }
                }
            }
        } else {
            let thick = detail * 0.5;
            dist.iter_mut().for_each(|d| *d -= thick);
        }
        Some(Sdf { origin, cell, n, dist })
    }

    /// Jarak bertanda (negatif = di dalam benda); None di luar jangkauan.
    pub fn distance(&self, p: V3) -> Option<f32> {
        let q = p.sub(self.origin).mul(1.0 / self.cell);
        let g = [q.x, q.y, q.z];
        if (0..3).any(|a| !(0.0..(self.n[a] - 1) as f32).contains(&g[a])) {
            return None;
        }
        let base: [usize; 3] = std::array::from_fn(|a| g[a] as usize);
        let t: [f32; 3] = std::array::from_fn(|a| g[a] - base[a] as f32);
        Some((0..8).map(|c| {
            let w: f32 = (0..3).map(|a| if c >> a & 1 == 1 { t[a] } else { 1.0 - t[a] }).product();
            self.dist[base[0] + (c & 1) + self.n[0] * (base[1] + (c >> 1 & 1) + self.n[1] * (base[2] + (c >> 2)))] * w
        })
        .sum())
    }

    /// Titik terdekat di luar benda bila `p` lebih dekat dari `margin`.
    pub fn push_out(&self, p: V3, margin: f32) -> Option<V3> {
        let mut q = p;
        for _ in 0..3 {
            let Some(d) = self.distance(q) else { break };
            if d >= margin {
                break;
            }
            let h = self.cell * 0.5;
            let slope = |axis: V3| Some(self.distance(q.add(axis.mul(h)))? - self.distance(q.sub(axis.mul(h)))?);
            let (Some(x), Some(y), Some(z)) = (slope(v3(1.0, 0.0, 0.0)), slope(v3(0.0, 1.0, 0.0)), slope(v3(0.0, 0.0, 1.0))) else { break };
            let normal = v3(x, y, z).norm();
            if normal.len() < 0.5 {
                break;
            }
            q = q.add(normal.mul(margin - d + 1e-4));
        }
        (q.sub(p).len() > 0.0).then_some(q)
    }
}
