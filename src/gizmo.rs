//! Gizmo di viewport: panah untuk geser, bola untuk ukuran, cincin untuk putar.

use crate::app::{App, Mode, Tool};
use crate::scene::*;
use macroquad::prelude::*;

#[derive(Clone, Copy, PartialEq)]
pub enum Part {
    Arrow,
    Ball,
    Ring,
    Center,
}

/// Pegangan yang sedang ditarik.
#[derive(Clone, Copy)]
pub struct Grip {
    pub part: Part,
    pub axis: usize,
    pub sign: f32,
    /// Arah sumbu di dunia.
    pub dir: V3,
    /// Gerak layar per satu satuan dunia (cincin: per radian).
    pub screen: Vec2,
}

struct Handle {
    grip: Grip,
    /// Ujung pegangan di layar (panah dan bola), atau titik-titik cincin.
    points: Vec<Vec2>,
    /// Titik cincin yang berada di sisi depan.
    front: Vec<bool>,
}

pub struct Gizmo {
    pub center: V3,
    at: Vec2,
    /// Piksel per satuan dunia di titik pusat.
    pub ppu: f32,
    handles: Vec<Handle>,
}

const SEGMENTS: usize = 48;
const AXES: [V3; 3] = [v3(1.0, 0.0, 0.0), v3(0.0, 1.0, 0.0), v3(0.0, 0.0, 1.0)];

fn segment_distance(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let d = b - a;
    let t = ((p - a).dot(d) / d.length_squared().max(1e-6)).clamp(0.0, 1.0);
    p.distance(a + d * t)
}

impl App {
    /// Pusat gizmo, atau None bila tidak ada yang bisa diubah.
    fn gizmo_origin(&self) -> Option<V3> {
        let bones = self.editing_bones();
        if bones || self.mode_now() == Mode::Pose {
            let o = self.active()?;
            let a = o.armature.as_ref()?;
            let (head, tail) = if bones { a.bones.get(self.anim.bone).map(|b| (b.head, b.tail))? } else { *a.posed().get(self.anim.bone)? };
            let end = if (bones && self.anim.tail) || (!bones && self.anim.ik && self.tool != Tool::Rotate) { tail } else { head };
            return Some(o.world(end));
        }
        if self.edit {
            if self.chosen_verts().is_empty() {
                return None;
            }
        } else if self.picked.is_empty() {
            return None;
        }
        self.pivot_point().or_else(|| Some(median(self.picked.iter().filter_map(|&i| self.objects.get(i)).map(|o| o.xf().t))))
    }

    /// Objek tunggal yang diskala menurut sumbunya sendiri, dengan sisi seberang tetap.
    pub fn one_sided(&self) -> Option<usize> {
        let plain = !self.edit && self.mode_now() != Mode::Pose && self.pivot != Pivot::Cursor;
        (plain && self.picked.len() == 1).then(|| self.picked.iter().next().copied()).flatten()
    }

    /// Rentang titik terpilih (atau objek) sepanjang arah `dir`, relatif ke pusat.
    fn extent(&self, center: V3, dir: V3) -> f32 {
        let reach = |o: &Object, p: V3| o.world(p).sub(center).dot(dir).abs();
        if self.edit {
            let Some(o) = self.active() else { return 0.0 };
            self.chosen_verts().into_iter().map(|i| reach(o, o.verts[i])).fold(0.0, f32::max)
        } else if self.mode_now() == Mode::Pose {
            0.0
        } else {
            self.picked.iter().filter_map(|&i| self.objects.get(i)).flat_map(|o| o.verts.iter().map(move |&p| reach(o, p))).fold(0.0, f32::max)
        }
    }

    pub fn gizmo(&self, view: Rect, u: f32) -> Option<Gizmo> {
        let (moving, turning, sizing) = match self.tool {
            Tool::Move => (true, false, false),
            Tool::Rotate => (false, true, false),
            Tool::Scale => (false, false, true),
            Tool::Xform => (true, true, true),
            _ => return None,
        };
        // Tulang hanya bisa digeser dan diputar.
        let bony = self.editing_bones() || self.mode_now() == Mode::Pose;
        let sizing = sizing && !bony;
        let turning = turning && !self.editing_bones();
        let center = self.gizmo_origin()?;
        let screen = |p: V3| self.project(p, view).map(|q| vec2(q.0, q.1));
        let at = screen(center)?;
        let ppu = screen(center.add(self.cam.right()))?.distance(at);
        if ppu < 1e-3 {
            return None;
        }
        let px = |v: f32| v * u / ppu;
        let all = moving && turning && sizing;
        let mut handles = Vec::new();

        if turning {
            let radius = px(if all { 48.0 } else { 66.0 });
            let toward = self.cam.forward();
            for (axis, &dir) in AXES.iter().enumerate() {
                let start = if axis == 0 { AXES[1] } else { AXES[0] };
                let start = start.mul(radius);
                let ring: Vec<V3> = (0..=SEGMENTS).map(|k| center.add(rot_axis(start, dir, k as f32 / SEGMENTS as f32 * std::f32::consts::TAU))).collect();
                let points: Vec<Vec2> = ring.iter().filter_map(|&p| screen(p)).collect();
                if points.len() != ring.len() {
                    continue;
                }
                let front = ring.iter().map(|p| p.sub(center).dot(toward) <= radius * 0.05).collect();
                let grip = Grip { part: Part::Ring, axis, sign: 1.0, dir, screen: Vec2::ZERO };
                handles.push(Handle { grip, points, front });
            }
        }

        let local = self.one_sided().and_then(|i| self.objects.get(i)).map(|o| {
            let xf = o.xf();
            [xf.x.norm(), xf.y.norm(), xf.z.norm()]
        });
        for (part, on) in [(Part::Ball, sizing), (Part::Arrow, moving)] {
            if !on {
                continue;
            }
            let axes = if part == Part::Ball { local.unwrap_or(AXES) } else { AXES };
            for (axis, &dir) in axes.iter().enumerate() {
                for sign in [1.0f32, -1.0] {
                    let out = dir.mul(sign);
                    // Pegangan diletakkan di luar benda, tetapi tidak terlalu jauh.
                    let edge = self.extent(center, out) * ppu / u + 22.0;
                    let ball = edge.clamp(if all { 70.0 } else { 62.0 }, 110.0);
                    let length = if all && part == Part::Arrow { ball + 28.0 } else { ball };
                    let Some(tip) = screen(center.add(out.mul(px(length)))) else { continue };
                    // Sumbu yang menunjuk ke kamera terlalu pendek untuk ditarik.
                    if tip.distance(at) < 20.0 * u {
                        continue;
                    }
                    // Gerak layar per satuan dunia ke arah positif sumbu.
                    let grip = Grip { part, axis, sign, dir, screen: (tip - at) * (sign / px(length)) };
                    handles.push(Handle { grip, points: vec![tip], front: Vec::new() });
                }
            }
        }
        Some(Gizmo { center, at, ppu, handles })
    }
}

impl Gizmo {
    /// Pegangan di bawah jari, bila ada.
    pub fn hit(&self, p: Vec2, u: f32) -> Option<Grip> {
        // Ujung panah dan bola lebih diutamakan daripada batang dan cincin.
        let tips = self.handles.iter().filter(|h| h.grip.part != Part::Ring).map(|h| (p.distance(h.points[0]), h.grip));
        if let Some((_, grip)) = tips.filter(|t| t.0 < 17.0 * u).min_by(|a, b| a.0.total_cmp(&b.0)) {
            return Some(grip);
        }
        let center = Grip { part: Part::Center, axis: 0, sign: 1.0, dir: V3::ZERO, screen: Vec2::ZERO };
        if p.distance(self.at) < 15.0 * u && self.handles.iter().any(|h| h.grip.part != Part::Ring) {
            return Some(center);
        }
        let mut best: Option<(f32, Grip)> = None;
        for h in &self.handles {
            if h.grip.part == Part::Ring {
                for k in 0..h.points.len() - 1 {
                    // Sisi depan sedikit diutamakan bila cincin bertumpuk.
                    let d = segment_distance(p, h.points[k], h.points[k + 1]) + if h.front[k] { 0.0 } else { 3.0 * u };
                    if d < 13.0 * u && best.map_or(true, |b| d < b.0) {
                        let step = std::f32::consts::TAU / SEGMENTS as f32;
                        let tangent = (h.points[k + 1] - h.points[k]) / step;
                        best = Some((d, Grip { screen: tangent, ..h.grip }));
                    }
                }
            } else {
                let from = self.at.lerp(h.points[0], 0.35);
                let d = segment_distance(p, from, h.points[0]);
                if d < 10.0 * u && best.map_or(true, |b| d < b.0) {
                    best = Some((d, h.grip));
                }
            }
        }
        best.map(|b| b.1)
    }

    pub fn draw(&self, active: Option<Grip>, u: f32) {
        let color = |g: Grip| {
            if active.is_some_and(|a| a.part == g.part && a.axis == g.axis && (g.part == Part::Ring || a.sign == g.sign)) {
                return Color::new(1.0, 0.85, 0.1, 1.0);
            }
            [Color::new(0.93, 0.22, 0.24, 1.0), Color::new(0.35, 0.85, 0.2, 1.0), Color::new(0.2, 0.45, 1.0, 1.0)][g.axis]
        };
        for h in &self.handles {
            let c = color(h.grip);
            match h.grip.part {
                Part::Ring => {
                    for k in 0..h.points.len() - 1 {
                        let (a, b) = (h.points[k], h.points[k + 1]);
                        let faded = Color::new(c.r, c.g, c.b, 0.3);
                        draw_line(a.x, a.y, b.x, b.y, if h.front[k] { 3.0 * u } else { 1.5 * u }, if h.front[k] { c } else { faded });
                    }
                }
                Part::Ball => {
                    let tip = h.points[0];
                    draw_line(self.at.x, self.at.y, tip.x, tip.y, 2.5 * u, c);
                    draw_circle(tip.x, tip.y, 7.5 * u, c);
                }
                Part::Arrow => {
                    let tip = h.points[0];
                    let d = (tip - self.at).normalize_or_zero();
                    let n = vec2(-d.y, d.x);
                    let base = tip - d * 15.0 * u;
                    draw_line(self.at.x, self.at.y, base.x, base.y, 3.0 * u, c);
                    draw_triangle(tip + d * 3.0 * u, base + n * 7.0 * u, base - n * 7.0 * u, c);
                }
                Part::Center => {}
            }
        }
        if self.handles.iter().any(|h| h.grip.part != Part::Ring) {
            let held = active.is_some_and(|a| a.part == Part::Center);
            draw_circle(self.at.x, self.at.y, 8.0 * u, if held { YELLOW } else { Color::new(0.2, 0.6, 1.0, 1.0) });
            draw_circle(self.at.x, self.at.y, 5.0 * u, WHITE);
        }
    }
}
