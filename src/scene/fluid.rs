//! Cairan FLIP/PIC di grid MAC, metode yang juga dipakai Mantaflow: partikel
//! membawa kecepatan, grid menjaga air tidak termampatkan.

use super::*;

/// Sel grid dibatasi supaya tetap jalan di ponsel.
const MAX_CELLS: usize = 90_000;
const GRAVITY: V3 = v3(0.0, -9.81, 0.0);
/// Partikel per sel saat cairan dibuat (2 x 2 x 2).
const PER_CELL: f32 = 8.0;

pub struct Flip<'a> {
    pub dx: f32,
    pub low: V3,
    pub high: V3,
    pub viscosity: f32,
    pub tension: f32,
    pub force: &'a dyn Fn(V3) -> V3,
    /// Titik di dalam penghalang -> titik terdekat di luarnya.
    pub push_out: &'a dyn Fn(V3) -> Option<V3>,
    /// Apakah pusat sel ini milik penghalang.
    pub solid: &'a dyn Fn(V3) -> bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Cell {
    Air,
    Water,
    Solid,
}

struct Grid {
    n: [usize; 3],
    origin: V3,
    dx: f32,
}

impl Grid {
    /// Ukuran larik untuk sisi tegak lurus `axis`.
    fn faces(&self, axis: usize) -> [usize; 3] {
        let mut n = self.n;
        n[axis] += 1;
        n
    }

    /// Delapan sisi di sekitar `p` beserta bobotnya.
    fn weights(&self, axis: usize, p: V3) -> [(usize, f32); 8] {
        let n = self.faces(axis);
        let q = p.sub(self.origin).mul(1.0 / self.dx);
        let mut g = [q.x - 0.5, q.y - 0.5, q.z - 0.5];
        g[axis] += 0.5;
        let base: [usize; 3] = std::array::from_fn(|k| (g[k].floor().max(0.0) as usize).min(n[k] - 2));
        let t: [f32; 3] = std::array::from_fn(|k| (g[k] - base[k] as f32).clamp(0.0, 1.0));
        std::array::from_fn(|c| {
            let at: [usize; 3] = std::array::from_fn(|k| base[k] + (c >> k & 1));
            let w = (0..3).map(|k| if c >> k & 1 == 1 { t[k] } else { 1.0 - t[k] }).product();
            (at[0] + n[0] * (at[1] + n[1] * at[2]), w)
        })
    }

    fn sample(&self, field: &[Vec<f32>; 3], p: V3) -> V3 {
        let one = |a: usize| self.weights(a, p).iter().map(|&(i, w)| field[a][i] * w).sum::<f32>();
        v3(one(0), one(1), one(2))
    }

    fn cell_of(&self, p: V3) -> usize {
        let q = p.sub(self.origin).mul(1.0 / self.dx);
        let at = |x: f32, n: usize| (x.floor().max(0.0) as usize).min(n - 1);
        at(q.x, self.n[0]) + self.n[0] * (at(q.y, self.n[1]) + self.n[1] * at(q.z, self.n[2]))
    }
}

/// Sisi yang belum punya kecepatan diisi rata-rata tetangganya.
fn extrapolate(field: &mut [f32], valid: &mut [bool], n: [usize; 3]) {
    let stride = [1, n[0], n[0] * n[1]];
    for _ in 0..2 {
        let known = valid.to_vec();
        for i in 0..field.len() {
            if known[i] {
                continue;
            }
            let at = [i % n[0], i / n[0] % n[1], i / stride[2]];
            let (mut sum, mut count) = (0.0, 0.0);
            for k in 0..3 {
                if at[k] > 0 && known[i - stride[k]] {
                    sum += field[i - stride[k]];
                    count += 1.0;
                }
                if at[k] + 1 < n[k] && known[i + stride[k]] {
                    sum += field[i + stride[k]];
                    count += 1.0;
                }
            }
            if count > 0.0 {
                field[i] = sum / count;
                valid[i] = true;
            }
        }
    }
}

/// Tekanan: gradien konjugat dengan pra-kondisi diagonal pada sel berair.
fn solve(n: [usize; 3], cells: &[Cell], rhs: &[f32]) -> Vec<f32> {
    let stride = [1, n[0], n[0] * n[1]];
    let water: Vec<usize> = (0..cells.len()).filter(|&i| cells[i] == Cell::Water).collect();
    // Sel berair tidak pernah berada di tepi grid (ada bantalan dua sel).
    let around = |i: usize| [i - 1, i + 1, i - stride[1], i + stride[1], i - stride[2], i + stride[2]];
    let mut diag = vec![0.0f32; cells.len()];
    for &i in &water {
        diag[i] = around(i).iter().filter(|&&j| cells[j] != Cell::Solid).count().max(1) as f32;
    }
    let apply = |x: &[f32], out: &mut [f32]| {
        for &i in &water {
            let mut sum = diag[i] * x[i];
            for j in around(i) {
                if cells[j] == Cell::Water {
                    sum -= x[j];
                }
            }
            out[i] = sum;
        }
    };
    let dot = |a: &[f32], b: &[f32]| water.iter().map(|&i| a[i] as f64 * b[i] as f64).sum::<f64>();
    let mut p = vec![0.0f32; cells.len()];
    let mut r = rhs.to_vec();
    let mut z = vec![0.0f32; cells.len()];
    for &i in &water {
        z[i] = r[i] / diag[i];
    }
    let mut s = z.clone();
    let mut as_ = vec![0.0f32; cells.len()];
    let mut rz = dot(&r, &z);
    let stop = rz * 1e-6;
    for _ in 0..100 {
        if rz <= stop || rz < 1e-12 {
            break;
        }
        apply(&s, &mut as_);
        let denom = dot(&s, &as_);
        if denom.abs() < 1e-20 {
            break;
        }
        let alpha = (rz / denom) as f32;
        for &i in &water {
            p[i] += alpha * s[i];
            r[i] -= alpha * as_[i];
            z[i] = r[i] / diag[i];
        }
        let next = dot(&r, &z);
        let beta = (next / rz) as f32;
        rz = next;
        for &i in &water {
            s[i] = z[i] + beta * s[i];
        }
    }
    p
}

impl Flip<'_> {
    /// Maju `dt` detik; dipecah agar partikel tidak melompati sel.
    pub fn step(&self, dt: f32, pos: &mut [V3], vel: &mut [V3]) {
        if pos.is_empty() {
            return;
        }
        let fastest = vel.iter().map(|v| v.len()).fold(0.0, f32::max) + 9.81 * dt;
        let parts = ((fastest * dt / self.dx).ceil() as usize).clamp(1, 4);
        for _ in 0..parts {
            self.substep(dt / parts as f32, pos, vel);
        }
    }

    fn grid(&self, pos: &[V3]) -> Grid {
        let (mut lo, mut hi) = (pos[0], pos[0]);
        for p in pos {
            lo = v3(lo.x.min(p.x), lo.y.min(p.y), lo.z.min(p.z));
            hi = v3(hi.x.max(p.x), hi.y.max(p.y), hi.z.max(p.z));
        }
        let mut dx = self.dx;
        loop {
            // Sejajar dengan dinding wadah, plus bantalan dua sel.
            let start = |lo: f32, wall: f32| wall + ((lo - wall) / dx).floor() * dx - 2.0 * dx;
            let origin = v3(start(lo.x, self.low.x), start(lo.y, self.low.y), start(lo.z, self.low.z));
            let count = |hi: f32, o: f32| ((hi - o) / dx).floor() as usize + 3;
            let n = [count(hi.x, origin.x), count(hi.y, origin.y), count(hi.z, origin.z)];
            if n[0].saturating_mul(n[1]).saturating_mul(n[2]) <= MAX_CELLS {
                return Grid { n, origin, dx };
            }
            dx *= 1.2;
        }
    }

    fn substep(&self, dt: f32, pos: &mut [V3], vel: &mut [V3]) {
        let grid = self.grid(pos);
        let (n, dx) = (grid.n, grid.dx);
        let total = n[0] * n[1] * n[2];
        let stride = [1, n[0], n[0] * n[1]];

        // Jenis sel.
        let mut cells = vec![Cell::Air; total];
        for (i, cell) in cells.iter_mut().enumerate() {
            let at = [i % n[0], i / n[0] % n[1], i / stride[2]];
            let c = grid.origin.add(v3(at[0] as f32 + 0.5, at[1] as f32 + 0.5, at[2] as f32 + 0.5).mul(dx));
            let outside = c.x < self.low.x || c.x > self.high.x || c.y < self.low.y || c.z < self.low.z || c.z > self.high.z;
            if outside || (self.solid)(c) {
                *cell = Cell::Solid;
            }
        }
        let mut count = vec![0u32; total];
        let mut middle = vec![V3::ZERO; total];
        for &p in pos.iter() {
            let c = grid.cell_of(p);
            count[c] += 1;
            middle[c] = middle[c].add(p);
            let at = [c % n[0], c / n[0] % n[1], c / stride[2]];
            if cells[c] != Cell::Solid && (0..3).all(|k| at[k] > 0 && at[k] + 1 < n[k]) {
                cells[c] = Cell::Water;
            }
        }

        // Partikel -> grid.
        let size = |a: usize| grid.faces(a).iter().product::<usize>();
        let mut field: [Vec<f32>; 3] = std::array::from_fn(|a| vec![0.0; size(a)]);
        let mut weight: [Vec<f32>; 3] = std::array::from_fn(|a| vec![0.0; size(a)]);
        for (&p, &v) in pos.iter().zip(vel.iter()) {
            for a in 0..3 {
                for (i, w) in grid.weights(a, p) {
                    field[a][i] += [v.x, v.y, v.z][a] * w;
                    weight[a][i] += w;
                }
            }
        }
        let mut valid: [Vec<bool>; 3] = std::array::from_fn(|a| weight[a].iter().map(|&w| w > 1e-6).collect());
        for a in 0..3 {
            for (x, &w) in field[a].iter_mut().zip(&weight[a]) {
                if w > 1e-6 {
                    *x /= w;
                }
            }
            extrapolate(&mut field[a], &mut valid[a], grid.faces(a));
        }
        let before = field.clone();

        // Gaya luar dan kekentalan.
        for a in 0..3 {
            let m = grid.faces(a);
            for i in 0..field[a].len() {
                if !valid[a][i] {
                    continue;
                }
                let at = [i % m[0], i / m[0] % m[1], i / (m[0] * m[1])];
                let mut q = v3(at[0] as f32 + 0.5, at[1] as f32 + 0.5, at[2] as f32 + 0.5);
                match a {
                    0 => q.x -= 0.5,
                    1 => q.y -= 0.5,
                    _ => q.z -= 0.5,
                }
                let g = GRAVITY.add((self.force)(grid.origin.add(q.mul(dx))));
                field[a][i] += [g.x, g.y, g.z][a] * dt;
            }
            for _ in 0..(self.viscosity * 8.0).round() as usize {
                let old = field[a].clone();
                let s = [1, m[0], m[0] * m[1]];
                for i in 0..old.len() {
                    let at = [i % m[0], i / m[0] % m[1], i / s[2]];
                    if !valid[a][i] || (0..3).any(|k| at[k] == 0 || at[k] + 1 >= m[k]) {
                        continue;
                    }
                    let sum: f32 = (0..3).map(|k| old[i - s[k]] + old[i + s[k]]).sum();
                    field[a][i] = old[i] * 0.4 + sum * 0.1;
                }
            }
        }

        // Tiap sisi dalam: sel di bawahnya dan di atasnya.
        let sides = |a: usize, i: usize| {
            let m = grid.faces(a);
            let at = [i % m[0], i / m[0] % m[1], i / (m[0] * m[1])];
            (at[a] > 0 && at[a] < n[a]).then(|| {
                let upper = at[0] + n[0] * (at[1] + n[1] * at[2]);
                (upper - stride[a], upper)
            })
        };
        for a in 0..3 {
            for i in 0..field[a].len() {
                if sides(a, i).is_some_and(|(l, u)| cells[l] == Cell::Solid || cells[u] == Cell::Solid) {
                    field[a][i] = 0.0;
                }
            }
        }

        // Proyeksi tekanan.
        let mut rhs = vec![0.0f32; total];
        for c in 0..total {
            if cells[c] != Cell::Water {
                continue;
            }
            let at = [c % n[0], c / n[0] % n[1], c / stride[2]];
            let mut out = 0.0;
            for a in 0..3 {
                let m = grid.faces(a);
                let lower = at[0] + m[0] * (at[1] + m[1] * at[2]);
                out += field[a][lower + [1, m[0], m[0] * m[1]][a]] - field[a][lower];
            }
            // Sel yang terlalu padat didorong mengembang, supaya volume tidak susut.
            let crowded = ((count[c] as f32 - PER_CELL) / PER_CELL).clamp(0.0, 1.0);
            rhs[c] = -out + crowded * dx / dt * 0.05;
        }
        let pressure = solve(n, &cells, &rhs);
        for a in 0..3 {
            let mut touched = vec![false; field[a].len()];
            for i in 0..field[a].len() {
                let Some((l, u)) = sides(a, i) else { continue };
                if cells[l] == Cell::Solid || cells[u] == Cell::Solid {
                    touched[i] = true;
                } else if cells[l] == Cell::Water || cells[u] == Cell::Water {
                    field[a][i] -= pressure[u] - pressure[l];
                    touched[i] = true;
                }
            }
            extrapolate(&mut field[a], &mut touched, grid.faces(a));
        }

        // Grid -> partikel (campuran FLIP dan PIC), lalu pindahkan.
        let change: [Vec<f32>; 3] = std::array::from_fn(|a| field[a].iter().zip(&before[a]).map(|(x, y)| x - y).collect());
        let flip = 0.97 * (1.0 - self.viscosity);
        for (p, v) in pos.iter_mut().zip(vel.iter_mut()) {
            let here = grid.sample(&field, *p);
            let mut new = here.mul(1.0 - flip).add(v.add(grid.sample(&change, *p)).mul(flip));
            let c = grid.cell_of(*p);
            // Tegangan muka: partikel di tepi ditarik ke arah pusat sekitarnya.
            if self.tension > 0.0 && cells[c] == Cell::Water {
                let near: [usize; 27] = std::array::from_fn(|k| c + k % 3 + stride[1] * (k / 3 % 3) + stride[2] * (k / 9) - 1 - stride[1] - stride[2]);
                if near.iter().any(|&j| cells[j] == Cell::Air) {
                    let (sum, m) = near.iter().fold((V3::ZERO, 0), |(s, m), &j| (s.add(middle[j]), m + count[j]));
                    new = new.add(sum.mul(1.0 / m.max(1) as f32).sub(*p).mul(self.tension * 60.0 * dt));
                }
            }
            new = new.mul((10.0 / new.len().max(10.0)).min(1.0));
            let half = grid.sample(&field, p.add(here.mul(dt * 0.5)));
            let mut q = p.add(half.mul(dt));
            let inside = v3(q.x.clamp(self.low.x, self.high.x), q.y.max(self.low.y), q.z.clamp(self.low.z, self.high.z));
            if inside.x != q.x {
                new.x = 0.0;
            }
            if inside.y != q.y {
                new.y = 0.0;
            }
            if inside.z != q.z {
                new.z = 0.0;
            }
            q = inside;
            if let Some(out) = (self.push_out)(q) {
                let normal = out.sub(q).norm();
                new = new.sub(normal.mul(new.dot(normal).min(0.0)));
                q = out;
            }
            *p = q;
            *v = new;
        }
    }
}
