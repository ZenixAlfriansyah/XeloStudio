//! Remesh voxel: membangun ulang permukaan tertutup dengan muka yang merata.

use super::*;
use std::collections::BTreeMap;

fn point_triangle(p: V3, a: V3, b: V3, c: V3) -> f32 {
    let (ab, ac, ap) = (b.sub(a), c.sub(a), p.sub(a));
    let n = ab.cross(ac);
    let area = n.dot(n);
    if area > 1e-12 {
        let v = ap.cross(ac).dot(n) / area;
        let w = ab.cross(ap).dot(n) / area;
        if v >= 0.0 && w >= 0.0 && v + w <= 1.0 {
            return ap.dot(n).abs() / area.sqrt();
        }
    }
    let segment = |a: V3, b: V3| {
        let d = b.sub(a);
        let t = (p.sub(a).dot(d) / d.dot(d).max(1e-12)).clamp(0.0, 1.0);
        p.sub(a.add(d.mul(t))).len()
    };
    segment(a, b).min(segment(b, c)).min(segment(c, a))
}

impl Object {
    /// `detail` = jumlah voxel pada sisi terpanjang. Mesh harus tertutup.
    pub fn remesh(&mut self, detail: usize) -> Result<usize, &'static str> {
        if self.faces.is_empty() || !boundary(&self.faces).is_empty() {
            return Err("Remesh butuh mesh tertutup");
        }
        // Skala ikut dihitung supaya voxel tetap berbentuk kubus.
        let s = self.scale;
        if s.x.abs().min(s.y.abs()).min(s.z.abs()) < 1e-4 {
            return Err("Skala objek terlalu kecil");
        }
        let pts: Vec<V3> = self.verts.iter().map(|&p| v3(p.x * s.x, p.y * s.y, p.z * s.z)).collect();
        let mirrored = s.x * s.y * s.z < 0.0;
        let mut lo = pts[0];
        let mut hi = pts[0];
        for &p in &pts {
            lo = v3(lo.x.min(p.x), lo.y.min(p.y), lo.z.min(p.z));
            hi = v3(hi.x.max(p.x), hi.y.max(p.y), hi.z.max(p.z));
        }
        let size = hi.sub(lo);
        let step = size.x.max(size.y).max(size.z) / detail.clamp(8, 80) as f32;
        // Geseran ganjil supaya titik grid tidak tepat di permukaan.
        let origin = lo.sub(v3(1.4137, 1.3183, 1.5271).mul(step));
        let dim = [0, 1, 2].map(|a| (size.get(a) / step) as usize + 4);
        let total = dim[0] * dim[1] * dim[2];
        if total > 700_000 {
            return Err("Detail terlalu tinggi");
        }
        let id = |x: usize, y: usize, z: usize| x + dim[0] * (y + dim[1] * z);
        let at = |x: usize, y: usize, z: usize| origin.add(v3(x as f32, y as f32, z as f32).mul(step));

        let mut dist = vec![step * 2.0; total];
        // Perpotongan sinar sumbu Z tiap kolom (x, y): (z, arah).
        let mut hits: Vec<Vec<(f32, i32)>> = vec![Vec::new(); dim[0] * dim[1]];
        for f in &self.faces {
            let corners: Vec<V3> = f.iter().map(|&i| pts[i]).collect();
            for t in triangulate(&corners) {
                let [a, b, c] = [corners[t[0]], corners[t[1]], corners[t[2]]];
                let range = |axis: usize, pad: usize| {
                    let low = a.get(axis).min(b.get(axis)).min(c.get(axis));
                    let high = a.get(axis).max(b.get(axis)).max(c.get(axis));
                    let from = (((low - origin.get(axis)) / step).floor().max(0.0) as usize).saturating_sub(pad);
                    let to = ((((high - origin.get(axis)) / step).ceil().max(0.0) as usize) + pad).min(dim[axis] - 1);
                    from..=to
                };
                for z in range(2, 1) {
                    for y in range(1, 1) {
                        for x in range(0, 1) {
                            let d = point_triangle(at(x, y, z), a, b, c);
                            let k = id(x, y, z);
                            dist[k] = dist[k].min(d);
                        }
                    }
                }
                let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
                if area.abs() < 1e-12 {
                    continue;
                }
                for y in range(1, 0) {
                    for x in range(0, 0) {
                        let p = at(x, y, 0);
                        let u = ((p.x - a.x) * (c.y - a.y) - (p.y - a.y) * (c.x - a.x)) / area;
                        let v = ((b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)) / area;
                        if u >= 0.0 && v >= 0.0 && u + v <= 1.0 {
                            let z = a.z + u * (b.z - a.z) + v * (c.z - a.z);
                            hits[x + dim[0] * y].push((z, if area > 0.0 { 1 } else { -1 }));
                        }
                    }
                }
            }
        }
        // Negatif = di dalam (bilangan lilitan tidak nol).
        for y in 0..dim[1] {
            for x in 0..dim[0] {
                let column = &mut hits[x + dim[0] * y];
                column.sort_by(|a, b| a.0.total_cmp(&b.0));
                let mut next = 0;
                let mut winding = 0;
                for z in 0..dim[2] {
                    while next < column.len() && column[next].0 < at(x, y, z).z {
                        winding += column[next].1;
                        next += 1;
                    }
                    if winding != 0 {
                        let k = id(x, y, z);
                        dist[k] = -dist[k];
                    }
                }
            }
        }

        // Surface nets: satu titik per sel yang dilewati permukaan.
        let mut verts: Vec<V3> = Vec::new();
        let mut cells: BTreeMap<usize, usize> = BTreeMap::new();
        for z in 0..dim[2] - 1 {
            for y in 0..dim[1] - 1 {
                for x in 0..dim[0] - 1 {
                    let mut sum = V3::ZERO;
                    let mut n = 0.0;
                    for corner in 0..8usize {
                        for bit in [1, 2, 4] {
                            if corner & bit != 0 {
                                continue;
                            }
                            let of = |c: usize| (x + (c & 1), y + (c >> 1 & 1), z + (c >> 2));
                            let (a, b) = (of(corner), of(corner | bit));
                            let (da, db) = (dist[id(a.0, a.1, a.2)], dist[id(b.0, b.1, b.2)]);
                            if (da < 0.0) != (db < 0.0) {
                                let pa = at(a.0, a.1, a.2);
                                sum = sum.add(pa.add(at(b.0, b.1, b.2).sub(pa).mul(da / (da - db))));
                                n += 1.0;
                            }
                        }
                    }
                    if n > 0.0 {
                        cells.insert(id(x, y, z), verts.len());
                        verts.push(sum.mul(1.0 / n));
                    }
                }
            }
        }
        // Tiap sisi grid yang berganti tanda menjadi satu segiempat.
        let mut faces = Vec::new();
        for z in 1..dim[2] - 1 {
            for y in 1..dim[1] - 1 {
                for x in 1..dim[0] - 1 {
                    for axis in 0..3 {
                        let p = [x, y, z];
                        let mut q = p;
                        q[axis] += 1;
                        if q[axis] >= dim[axis] {
                            continue;
                        }
                        let inside = dist[id(p[0], p[1], p[2])] < 0.0;
                        if inside == (dist[id(q[0], q[1], q[2])] < 0.0) {
                            continue;
                        }
                        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
                        let quad: Option<Vec<usize>> = [(1, 1), (0, 1), (0, 0), (1, 0)]
                            .iter()
                            .map(|&(du, dv)| {
                                let mut c = p;
                                c[u] -= du;
                                c[v] -= dv;
                                cells.get(&id(c[0], c[1], c[2])).copied()
                            })
                            .collect();
                        if let Some(mut quad) = quad {
                            // Muka menghadap dari dalam ke luar.
                            if inside == mirrored {
                                quad.reverse();
                            }
                            faces.push(quad);
                        }
                    }
                }
            }
        }
        if faces.is_empty() {
            return Err("Mesh terlalu tipis untuk detail ini");
        }
        self.verts = verts.into_iter().map(|p| v3(p.x / s.x, p.y / s.y, p.z / s.z)).collect();
        self.faces = faces;
        self.mask.clear();
        self.uv.clear();
        Ok(self.faces.len())
    }
}
