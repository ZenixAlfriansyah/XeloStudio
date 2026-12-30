//! Ikon bergaya Blender, digambar langsung (tanpa berkas gambar).

use macroquad::prelude::*;

pub const ORANGE_ICON: Color = Color::new(0.91, 0.55, 0.22, 1.0);
pub const GREEN_ICON: Color = Color::new(0.25, 0.80, 0.60, 1.0);

#[derive(Clone, Copy, PartialEq)]
pub enum Icon {
    Select,
    Xform,
    Physics,
    World,
    Cursor,
    Move,
    Rotate,
    Scale,
    Extrude,
    Inset,
    Bevel,
    LoopCut,
    Knife,
    Draw,
    Smooth,
    Grab,
    Inflate,
    Flatten,
    Crease,
    Pinch,
    Mask,
    Vertex,
    Edge,
    Face,
    Mesh,
    Curve,
    Text,
    Light,
    Camera,
    Object,
    Wrench,
    Tool,
    Material,
    Render,
    Collection,
    Eye,
    EyeClosed,
    Undo,
    Redo,
    Play,
    Stop,
    First,
    Last,
    Ortho,
    Focus,
    Snap,
    Proportional,
    Wire,
    Logo,
    Fill,
    Picker,
    Erase,
    Texture,
    Bone,
}

/// Menggambar `icon` berpusat di `c` dengan jari-jari `s`.
pub fn draw(icon: Icon, c: Vec2, s: f32, color: Color) {
    let t = (s * 0.16).max(1.0);
    let p = |x: f32, y: f32| c + vec2(x, y) * s;
    let line = |a: (f32, f32), b: (f32, f32)| {
        let (a, b) = (p(a.0, a.1), p(b.0, b.1));
        draw_line(a.x, a.y, b.x, b.y, t, color);
    };
    let tri = |a: (f32, f32), b: (f32, f32), d: (f32, f32)| draw_triangle(p(a.0, a.1), p(b.0, b.1), p(d.0, d.1), color);
    let path = |points: &[(f32, f32)]| {
        for k in 1..points.len() {
            line(points[k - 1], points[k]);
        }
    };
    let ring = |x: f32, y: f32, r: f32| draw_circle_lines(c.x + x * s, c.y + y * s, r * s, t, color);
    let dot = |x: f32, y: f32, r: f32| draw_circle(c.x + x * s, c.y + y * s, r * s, color);
    let square = |x: f32, y: f32, w: f32, h: f32| draw_rectangle_lines(c.x + x * s, c.y + y * s, w * s, h * s, t * 2.0, color);
    let arrow = |from: (f32, f32), to: (f32, f32)| {
        line(from, to);
        let d = vec2(to.0 - from.0, to.1 - from.1).normalize_or_zero();
        let n = vec2(-d.y, d.x);
        let tip = vec2(to.0, to.1) + d * 0.2;
        let base = tip - d * 0.45;
        let (l, r) = (base + n * 0.3, base - n * 0.3);
        tri((tip.x, tip.y), (l.x, l.y), (r.x, r.y));
    };
    // Permukaan dilihat dari samping, untuk ikon kuas.
    let surface = |points: &[(f32, f32)]| path(points);
    let arc = |r: f32, from: f32, to: f32| {
        let at = |k: i32| {
            let a = from + (to - from) * k as f32 / 16.0;
            (a.cos() * r, a.sin() * r)
        };
        for k in 0..16 {
            line(at(k), at(k + 1));
        }
    };
    match icon {
        Icon::Select => {
            for k in [-0.8, -0.2, 0.4] {
                line((k, -0.8), (k + 0.35, -0.8));
                line((-0.8, k), (-0.8, k + 0.35));
            }
            tri((-0.2, -0.2), (0.9, 0.25), (0.25, 0.9));
            line((0.3, 0.3), (0.85, 0.85));
        }
        Icon::Cursor => {
            ring(0.0, 0.0, 0.55);
            for (a, b) in [((0.0, -1.0), (0.0, -0.3)), ((0.0, 0.3), (0.0, 1.0)), ((-1.0, 0.0), (-0.3, 0.0)), ((0.3, 0.0), (1.0, 0.0))] {
                line(a, b);
            }
        }
        Icon::Move => {
            for d in [(0.0, -0.75), (0.0, 0.75), (-0.75, 0.0), (0.75, 0.0)] {
                arrow((0.0, 0.0), d);
            }
        }
        Icon::Xform => {
            for d in [(0.0, -0.75), (0.0, 0.75), (-0.75, 0.0), (0.75, 0.0)] {
                arrow((0.0, 0.0), d);
            }
            ring(0.0, 0.0, 0.45);
            dot(0.0, 0.0, 0.18);
        }
        Icon::Rotate => {
            arc(0.75, 0.6, 5.4);
            tri((0.2, -0.85), (0.85, -0.55), (0.3, -0.2));
        }
        Icon::Scale => {
            square(-0.85, 0.15, 0.7, 0.7);
            arrow((-0.35, 0.35), (0.65, -0.65));
            line((-0.85, -0.85), (-0.85, -0.3));
            line((-0.85, -0.85), (-0.3, -0.85));
        }
        Icon::Extrude => {
            square(-0.6, 0.2, 1.2, 0.7);
            arrow((0.0, 0.2), (0.0, -0.7));
        }
        Icon::Inset => {
            square(-0.85, -0.85, 1.7, 1.7);
            square(-0.4, -0.4, 0.8, 0.8);
        }
        Icon::Bevel => path(&[(-0.8, 0.8), (-0.8, -0.2), (-0.2, -0.8), (0.8, -0.8), (0.8, 0.8), (-0.8, 0.8)]),
        Icon::LoopCut => {
            square(-0.85, -0.7, 1.7, 1.4);
            line((0.0, -0.9), (0.0, 0.9));
        }
        Icon::Knife => {
            tri((-0.85, 0.85), (0.2, -0.55), (0.55, -0.2));
            line((0.25, -0.5), (0.8, -0.85));
        }
        Icon::Draw => {
            surface(&[(-0.9, 0.6), (-0.4, 0.5), (0.0, 0.0), (0.4, 0.5), (0.9, 0.6)]);
            arrow((0.0, -0.1), (0.0, -0.7));
        }
        Icon::Smooth => surface(&[(-0.9, 0.2), (-0.6, -0.15), (-0.3, -0.2), (0.0, 0.0), (0.3, 0.2), (0.6, 0.15), (0.9, -0.2)]),
        Icon::Grab => {
            surface(&[(-0.9, 0.7), (-0.3, 0.5), (0.45, -0.45), (0.6, 0.4), (0.9, 0.65)]);
            arrow((-0.6, 0.0), (0.1, -0.75));
        }
        Icon::Inflate => {
            ring(0.0, 0.0, 0.35);
            for d in [(-0.6, -0.6), (0.6, -0.6), (-0.6, 0.6), (0.6, 0.6)] {
                arrow((d.0 * 0.55, d.1 * 0.55), d);
            }
        }
        Icon::Flatten => {
            surface(&[(-0.9, 0.7), (-0.5, 0.1), (0.5, 0.1), (0.9, 0.7)]);
            line((-0.8, -0.2), (0.8, -0.2));
            arrow((0.0, -0.9), (0.0, -0.55));
        }
        Icon::Crease => {
            surface(&[(-0.9, -0.3), (-0.3, -0.2), (0.0, 0.8), (0.3, -0.2), (0.9, -0.3)]);
            arrow((0.0, -0.85), (0.0, -0.05));
        }
        Icon::Pinch => {
            surface(&[(-0.9, 0.7), (-0.15, 0.4), (0.0, -0.3), (0.15, 0.4), (0.9, 0.7)]);
            arrow((-0.95, -0.4), (-0.4, -0.4));
            arrow((0.95, -0.4), (0.4, -0.4));
        }
        Icon::Mask => {
            dot(0.0, 0.0, 0.8);
            draw_circle(c.x + s * 0.25, c.y - s * 0.2, s * 0.3, Color::new(0.15, 0.15, 0.15, 1.0));
        }
        Icon::Vertex => {
            square(-0.55, -0.55, 1.1, 1.1);
            dot(0.55, -0.55, 0.35);
        }
        Icon::Edge => {
            square(-0.6, -0.6, 1.2, 1.2);
            draw_line(c.x + s * 0.6, c.y - s * 0.6, c.x + s * 0.6, c.y + s * 0.6, t * 3.0, color);
        }
        Icon::Face => draw_rectangle(c.x - s * 0.6, c.y - s * 0.6, s * 1.2, s * 1.2, color),
        Icon::Mesh => path(&[(-0.75, -0.65), (0.75, -0.65), (0.0, 0.75), (-0.75, -0.65)]),
        Icon::Curve => {
            path(&[(-0.85, 0.6), (-0.6, -0.2), (-0.2, -0.45), (0.2, 0.0), (0.55, 0.3), (0.85, -0.55)]);
            dot(-0.85, 0.6, 0.22);
            dot(0.85, -0.55, 0.22);
        }
        Icon::Bone => {
            line((-0.6, 0.6), (0.6, -0.6));
            ring(-0.65, 0.65, 0.25);
            ring(0.65, -0.65, 0.25);
        }
        Icon::World => {
            ring(0.0, 0.0, 0.8);
            line((-0.8, 0.0), (0.8, 0.0));
            path(&[(0.0, -0.8), (-0.35, -0.4), (-0.42, 0.0), (-0.35, 0.4), (0.0, 0.8), (0.35, 0.4), (0.42, 0.0), (0.35, -0.4), (0.0, -0.8)]);
        }
        Icon::Physics => {
            ring(0.0, -0.35, 0.4);
            line((-0.8, 0.7), (0.8, 0.7));
            line((0.0, 0.2), (0.0, 0.55));
        }
        Icon::Text => {
            path(&[(-0.65, 0.75), (0.0, -0.75), (0.65, 0.75)]);
            line((-0.35, 0.2), (0.35, 0.2));
        }
        Icon::Light => {
            ring(0.0, -0.2, 0.55);
            line((-0.25, 0.55), (0.25, 0.55));
            line((-0.2, 0.85), (0.2, 0.85));
        }
        Icon::Camera => {
            draw_rectangle(c.x - s * 0.85, c.y - s * 0.3, s * 1.2, s * 0.95, color);
            tri((0.3, 0.15), (0.9, -0.3), (0.9, 0.65));
            dot(-0.55, -0.6, 0.25);
            dot(0.05, -0.6, 0.25);
        }
        Icon::Object => {
            square(-0.6, -0.6, 1.2, 1.2);
            for (x, y) in [(-0.6, -0.6), (0.6, -0.6), (-0.6, 0.6), (0.6, 0.6)] {
                dot(x, y, 0.2);
            }
        }
        Icon::Wrench => {
            draw_line(c.x - s * 0.65, c.y + s * 0.65, c.x + s * 0.15, c.y - s * 0.15, t * 2.5, color);
            ring(0.4, -0.4, 0.4);
            draw_circle(c.x + s * 0.65, c.y - s * 0.65, s * 0.22, Color::new(0.2, 0.2, 0.2, 1.0));
        }
        Icon::Tool => {
            for (y, x) in [(-0.6, 0.3), (0.0, -0.35), (0.6, 0.1)] {
                line((-0.85, y), (0.85, y));
                dot(x, y, 0.24);
            }
        }
        Icon::Material => {
            ring(0.0, 0.0, 0.8);
            tri((0.0, 0.0), (0.75, 0.0), (0.0, 0.75));
            tri((0.0, 0.0), (-0.75, 0.0), (0.0, -0.75));
        }
        Icon::Render => {
            square(-0.85, -0.55, 1.7, 1.25);
            ring(0.0, 0.08, 0.35);
            draw_rectangle(c.x - s * 0.3, c.y - s * 0.85, s * 0.6, s * 0.3, color);
        }
        Icon::Collection => {
            square(-0.8, -0.8, 1.6, 1.6);
            line((-0.35, -0.3), (0.35, -0.3));
        }
        Icon::Eye => {
            path(&[(-0.9, 0.0), (-0.45, -0.45), (0.0, -0.55), (0.45, -0.45), (0.9, 0.0), (0.45, 0.45), (0.0, 0.55), (-0.45, 0.45), (-0.9, 0.0)]);
            dot(0.0, 0.0, 0.3);
        }
        Icon::EyeClosed => path(&[(-0.9, -0.1), (-0.45, 0.3), (0.0, 0.45), (0.45, 0.3), (0.9, -0.1)]),
        Icon::Undo => {
            arc(0.6, 3.5, 6.9);
            tri((-0.95, -0.35), (-0.2, -0.3), (-0.65, 0.3));
        }
        Icon::Redo => {
            arc(0.6, 2.5, 5.9);
            tri((0.95, -0.35), (0.2, -0.3), (0.65, 0.3));
        }
        Icon::Play => tri((-0.45, -0.7), (0.7, 0.0), (-0.45, 0.7)),
        Icon::Stop => draw_rectangle(c.x - s * 0.5, c.y - s * 0.5, s, s, color),
        Icon::First => {
            line((-0.6, -0.6), (-0.6, 0.6));
            tri((0.6, -0.6), (-0.35, 0.0), (0.6, 0.6));
        }
        Icon::Last => {
            line((0.6, -0.6), (0.6, 0.6));
            tri((-0.6, -0.6), (0.35, 0.0), (-0.6, 0.6));
        }
        Icon::Ortho => {
            square(-0.8, -0.8, 1.6, 1.6);
            line((0.0, -0.8), (0.0, 0.8));
            line((-0.8, 0.0), (0.8, 0.0));
        }
        Icon::Focus => {
            ring(0.0, 0.0, 0.45);
            dot(0.0, 0.0, 0.18);
            for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                path(&[(x * 0.85, y * 0.45), (x * 0.85, y * 0.85), (x * 0.45, y * 0.85)]);
            }
        }
        Icon::Snap => {
            path(&[(-0.65, -0.7), (-0.65, 0.1), (-0.45, 0.55), (0.0, 0.75), (0.45, 0.55), (0.65, 0.1), (0.65, -0.7)]);
            line((-0.85, -0.45), (-0.4, -0.45));
            line((0.4, -0.45), (0.85, -0.45));
        }
        Icon::Proportional => {
            ring(0.0, 0.0, 0.85);
            dot(0.0, 0.0, 0.3);
        }
        Icon::Wire => {
            ring(0.0, 0.0, 0.8);
            path(&[(-0.8, 0.0), (0.8, 0.0)]);
            path(&[(0.0, -0.8), (-0.35, 0.0), (0.0, 0.8), (0.35, 0.0), (0.0, -0.8)]);
        }
        Icon::Fill => {
            path(&[(-0.75, -0.1), (0.0, -0.8), (0.65, -0.1), (0.0, 0.6), (-0.75, -0.1)]);
            tri((-0.7, -0.05), (0.6, -0.05), (0.0, 0.55));
            dot(0.75, 0.65, 0.22);
        }
        Icon::Picker => {
            draw_line(c.x - s * 0.8, c.y + s * 0.8, c.x + s * 0.2, c.y - s * 0.2, t * 2.0, color);
            line((-0.05, -0.45), (0.45, 0.05));
            dot(0.5, -0.5, 0.33);
        }
        Icon::Erase => {
            path(&[(-0.9, 0.25), (0.05, -0.7), (0.75, 0.0), (-0.2, 0.95), (-0.9, 0.25)]);
            tri((-0.9, 0.25), (-0.45, -0.2), (-0.2, 0.95));
            line((0.1, 0.9), (0.9, 0.9));
        }
        Icon::Texture => {
            square(-0.8, -0.8, 1.6, 1.6);
            for (x, y) in [(-0.8, -0.8), (0.0, 0.0)] {
                draw_rectangle(c.x + x * s, c.y + y * s, s * 0.8, s * 0.8, color);
            }
        }
        // Ikon aplikasi: kubus isometrik.
        Icon::Logo => {
            let o = (0.0, 0.0);
            let top = [(0.0, -0.9), (0.8, -0.45), o, (-0.8, -0.45)];
            tri(top[0], top[1], top[2]);
            tri(top[0], top[2], top[3]);
            path(&[(-0.8, -0.45), (-0.8, 0.45), (0.0, 0.9), (0.8, 0.45), (0.8, -0.45)]);
            line(o, (0.0, 0.9));
        }
    }
}
