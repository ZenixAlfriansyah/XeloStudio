//! Buih, cipratan, dan gelembung: partikel tambahan yang lahir dari air yang
//! bergerak cepat (seperti partikel sekunder Mantaflow).

use super::*;
use std::collections::HashMap;

const MAX_FOAM: usize = 2500;

struct Drop {
    pos: V3,
    vel: V3,
    life: f32,
    /// 0 cipratan, 1 buih, 2 gelembung.
    kind: u8,
}

#[derive(Default)]
pub struct Whitewater {
    drops: Vec<Drop>,
    born: u32,
}

impl Whitewater {
    /// `water` = posisi dan kecepatan partikel tiap cairan, `dx` = ukuran selnya.
    pub fn step(&mut self, dt: f32, amount: f32, life: f32, water: &[(&[V3], &[V3])], dx: f32, push_out: &dyn Fn(V3) -> Option<V3>) {
        let cell = |p: V3| [(p.x / dx).floor() as i32, (p.y / dx).floor() as i32, (p.z / dx).floor() as i32];
        let mut grid: HashMap<[i32; 3], (u32, V3)> = HashMap::new();
        for (pos, vel) in water {
            for (&p, &v) in pos.iter().zip(*vel) {
                let c = grid.entry(cell(p)).or_insert((0, V3::ZERO));
                c.0 += 1;
                c.1 = c.1.add(v);
            }
        }
        // Gerakkan yang sudah ada.
        for d in &mut self.drops {
            let (count, sum) = grid.get(&cell(d.pos)).copied().unwrap_or((0, V3::ZERO));
            let flow = sum.mul(1.0 / count.max(1) as f32);
            d.kind = match count {
                0 => 0,
                1..=5 => 1,
                _ => 2,
            };
            match d.kind {
                0 => d.vel = d.vel.add(v3(0.0, -9.81, 0.0).mul(dt)),
                1 => d.vel = flow,
                _ => d.vel = flow.add(v3(0.0, 1.2, 0.0)),
            }
            d.pos = d.pos.add(d.vel.mul(dt));
            if d.pos.y < 0.02 {
                d.pos.y = 0.02;
                d.vel = v3(d.vel.x * 0.5, 0.0, d.vel.z * 0.5);
                d.life -= dt * 3.0;
            }
            if let Some(out) = push_out(d.pos) {
                d.pos = out;
                d.vel = d.vel.mul(0.3);
                d.life -= dt * 3.0;
            }
            d.life -= dt;
        }
        self.drops.retain(|d| d.life > 0.0);
        // Lahirkan dari permukaan yang cepat atau bergolak.
        for (pos, vel) in water {
            for (&p, &v) in pos.iter().zip(*vel) {
                let speed = v.len();
                if speed < 1.2 || self.drops.len() >= MAX_FOAM {
                    continue;
                }
                let c = cell(p);
                let open = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, 0, 1], [0, 0, -1]].iter().any(|o| !grid.contains_key(&[c[0] + o[0], c[1] + o[1], c[2] + o[2]]));
                if !open {
                    continue;
                }
                let (count, sum) = grid[&c];
                let churn = v.sub(sum.mul(1.0 / count as f32)).len();
                let chance = amount * ((speed - 2.0).max(0.0) * 0.12 + churn * 0.6) * dt;
                self.born = self.born.wrapping_add(1);
                let seed = self.born.wrapping_mul(5);
                if sim::random(seed) >= chance {
                    continue;
                }
                let spread = v3(sim::random(seed + 1) - 0.5, sim::random(seed + 2), sim::random(seed + 3) - 0.5);
                self.drops.push(Drop {
                    pos: p.add(spread.mul(dx * 0.4)),
                    vel: v.add(spread.mul(speed * 0.45)),
                    life: life * (0.5 + sim::random(seed + 4) * 0.5),
                    kind: 0,
                });
            }
        }
    }

    #[cfg(test)]
    pub fn count(&self) -> usize {
        self.drops.len()
    }

    /// Tiap butir sebagai oktahedron kecil; buih dibuat pipih.
    pub fn mesh(&self, size: f32) -> (Vec<V3>, Vec<Vec<usize>>) {
        let (mut verts, mut faces) = (Vec::new(), Vec::new());
        for d in &self.drops {
            let r = size * (d.life * 2.0).min(1.0);
            let (wide, tall) = match d.kind {
                0 => (r * 0.7, r * 0.7),
                1 => (r * 1.6, r * 0.45),
                _ => (r * 0.8, r * 0.8),
            };
            let base = verts.len();
            for o in [v3(wide, 0.0, 0.0), v3(-wide, 0.0, 0.0), v3(0.0, tall, 0.0), v3(0.0, -tall, 0.0), v3(0.0, 0.0, wide), v3(0.0, 0.0, -wide)] {
                verts.push(d.pos.add(o));
            }
            for f in [[0, 2, 4], [2, 1, 4], [1, 3, 4], [3, 0, 4], [2, 0, 5], [1, 2, 5], [3, 1, 5], [0, 3, 5]] {
                faces.push(f.iter().map(|&k| base + k).collect());
            }
        }
        (verts, faces)
    }
}
