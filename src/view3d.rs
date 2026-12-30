//! Viewport 3D yang digambar GPU dengan depth buffer.

use crate::app::{App, Tool};
use crate::scene::{corner_normals, shade, sources, triangulate, v3, Camera, Object, SelectMode, Source, V3};
use macroquad::camera::Camera as MqCamera;
use macroquad::texture::RenderPass;
use macroquad::models::{draw_mesh, Mesh, Vertex};
use macroquad::prelude::*;

/// Batas macroquad per draw call: 10000 titik / 5000 indeks.
const MAX_INDICES: usize = 4800;

struct Projection {
    matrix: Mat4,
    viewport: (i32, i32, i32, i32),
}

impl MqCamera for Projection {
    fn matrix(&self) -> Mat4 {
        self.matrix
    }
    fn depth_enabled(&self) -> bool {
        true
    }
    fn render_pass(&self) -> Option<RenderPass> {
        None
    }
    fn viewport(&self) -> Option<(i32, i32, i32, i32)> {
        Some(self.viewport)
    }
}

/// Mengumpulkan segitiga dan mengirimnya bertahap agar tidak terpotong.
struct Batch(Mesh);

impl Batch {
    fn new() -> Batch {
        Batch(Mesh { vertices: Vec::new(), indices: Vec::new(), texture: None })
    }

    fn polygon(&mut self, points: &[V3], color: Color) {
        self.shaded(points, &vec![color; points.len()]);
    }

    /// Muka dengan warna berbeda di tiap sudut.
    fn shaded(&mut self, points: &[V3], colors: &[Color]) {
        for t in triangulate(points) {
            if self.0.indices.len() + 3 > MAX_INDICES {
                self.flush();
            }
            for k in t {
                let p = points[k];
                self.0.indices.push(self.0.vertices.len() as u16);
                self.0.vertices.push(Vertex::new2(vec3(p.x, p.y, p.z), Vec2::ZERO, colors[k]));
            }
        }
    }

    /// Muka bertekstur: warna sudut mengalikan warna gambar.
    fn textured(&mut self, points: &[V3], colors: &[Color], uv: &[[f32; 2]]) {
        for t in triangulate(points) {
            if self.0.indices.len() + 3 > MAX_INDICES {
                self.flush();
            }
            for k in t {
                let p = points[k];
                self.0.indices.push(self.0.vertices.len() as u16);
                self.0.vertices.push(Vertex::new2(vec3(p.x, p.y, p.z), vec2(uv[k][0], uv[k][1]), colors[k]));
            }
        }
    }

    fn flush(&mut self) {
        if !self.0.indices.is_empty() {
            draw_mesh(&self.0);
            self.0.vertices.clear();
            self.0.indices.clear();
        }
    }
}

/// Menarik titik sebagian jarak ke arah kamera (posisi di layar tetap).
fn toward(cam: &Camera, p: V3, k: f32) -> V3 {
    if cam.ortho {
        p.sub(cam.forward().mul(cam.dist * k))
    } else {
        p.add(cam.eye().sub(p).mul(k))
    }
}

/// Garis 3D. Ditarik sedikit ke arah kamera supaya tidak berkedip dengan muka.
fn line(cam: &Camera, a: V3, b: V3, color: Color) {
    let near = |p: V3| {
        let p = toward(cam, p, 0.004);
        vec3(p.x, p.y, p.z)
    };
    draw_line_3d(near(a), near(b), color);
}

/// Bentuk bantu: kerangka kamera dan arah matahari.
fn helpers(app: &App, cam: &Camera) {
    for (i, o) in app.objects.iter().enumerate() {
        if !o.visible || Some(o.id) == app.view_camera {
            continue;
        }
        let color = if app.picked.contains(&i) { ORANGE } else { BLACK };
        let xf = o.xf();
        if let Some(lens) = o.camera {
            let half = 18.0 / lens;
            let corner = |x: f32, y: f32| xf.apply(v3(x * half * 1.6, y * half * 0.9, -1.0));
            let c = [corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)];
            for k in 0..4 {
                line(cam, c[k], c[(k + 1) % 4], color);
                line(cam, xf.t, c[k], color);
            }
        }
        if o.wind.is_some() {
            let color = if app.picked.contains(&i) { ORANGE } else { SKYBLUE };
            let p = |x: f32, z: f32| xf.apply(v3(x, 0.0, z));
            for x in [-0.4, 0.0, 0.4] {
                line(cam, p(x, -0.8), p(x, 0.8), color);
                line(cam, p(x, 0.8), p(x - 0.15, 0.5), color);
                line(cam, p(x, 0.8), p(x + 0.15, 0.5), color);
            }
        }
        if let Some(l) = o.light.filter(|l| !l.sun && (l.spot > 0.0 || l.size > 0.0)) {
            let color = if app.picked.contains(&i) { ORANGE } else { YELLOW };
            if l.spot > 0.0 {
                let r = 2.0 * (l.spot.to_radians() * 0.5).tan().min(3.0);
                let ring = |k: usize| {
                    let (s, c) = (k as f32 * std::f32::consts::TAU / 16.0).sin_cos();
                    xf.apply(v3(c * r, -2.0, s * r))
                };
                for k in 0..16 {
                    line(cam, ring(k), ring(k + 1), color);
                    if k % 4 == 0 {
                        line(cam, xf.t, ring(k), color);
                    }
                }
            } else {
                let h = l.size * 0.5;
                let q = [v3(-h, 0.0, -h), v3(h, 0.0, -h), v3(h, 0.0, h), v3(-h, 0.0, h)];
                for k in 0..4 {
                    line(cam, xf.apply(q[k]), xf.apply(q[(k + 1) % 4]), color);
                }
            }
        }
        if o.light.is_some_and(|l| l.sun) {
            line(cam, xf.t, xf.apply(v3(0.0, -2.0, 0.0)), if app.picked.contains(&i) { ORANGE } else { YELLOW });
        }
    }
}

/// Tanda lampu, kamera, angin, dan kursor 3D (digambar 2D di atas viewport).
fn icons(app: &App, view: Rect) {
    for (i, o) in app.objects.iter().enumerate() {
        if !o.visible || o.is_mesh() || o.armature.is_some() || Some(o.id) == app.view_camera {
            continue;
        }
        let Some(q) = app.project(o.xf().t, view).filter(|q| view.contains(vec2(q.0, q.1))) else { continue };
        let color = if app.picked.contains(&i) { ORANGE } else { WHITE };
        let r = screen_height() * 0.012;
        if o.light.is_some() {
            draw_circle(q.0, q.1, r * 0.6, Color::new(o.material.rgb.x, o.material.rgb.y, o.material.rgb.z, 1.0));
            for k in 0..8 {
                let (s, c) = (k as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                draw_line(q.0 + c * r, q.1 + s * r, q.0 + c * r * 1.7, q.1 + s * r * 1.7, 1.0, color);
            }
        } else if o.wind.is_some() {
            draw_circle_lines(q.0, q.1, r, 2.0, color);
        } else {
            draw_rectangle_lines(q.0 - r, q.1 - r * 0.7, r * 2.0, r * 1.4, 2.0, color);
        }
    }

    // Kursor 3D: lingkaran dan silang, selalu di atas.
    if let Some(q) = app.project(app.cursor, view).filter(|q| view.contains(vec2(q.0, q.1))) {
        let r = screen_height() * 0.016;
        draw_circle_lines(q.0, q.1, r, 2.0, RED);
        draw_line(q.0 - r * 1.6, q.1, q.0 + r * 1.6, q.1, 1.0, WHITE);
        draw_line(q.0, q.1 - r * 1.6, q.0, q.1 + r * 1.6, 1.0, WHITE);
    }
}

/// Garis pendek di delapan sudut kotak pembatas.
fn corners(world: &[V3]) -> Vec<(V3, V3)> {
    let lo = world.iter().fold(v3(f32::MAX, f32::MAX, f32::MAX), |a, b| v3(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z)));
    let hi = world.iter().fold(v3(f32::MIN, f32::MIN, f32::MIN), |a, b| v3(a.x.max(b.x), a.y.max(b.y), a.z.max(b.z)));
    let size = hi.sub(lo).mul(0.2);
    let mut out = Vec::new();
    if world.is_empty() {
        return out;
    }
    for k in 0..8 {
        let at = |bit: usize, lo: f32, hi: f32, s: f32| if k >> bit & 1 == 0 { (lo, s) } else { (hi, -s) };
        let ((x, dx), (y, dy), (z, dz)) = (at(0, lo.x, hi.x, size.x), at(1, lo.y, hi.y, size.y), at(2, lo.z, hi.z, size.z));
        let p = v3(x, y, z);
        out.extend([(p, v3(x + dx, y, z)), (p, v3(x, y + dy, z)), (p, v3(x, y, z + dz))]);
    }
    out
}

/// Garis objek terpilih di atas gambar Rendered.
pub fn outline(app: &App, view: Rect) {
    icons(app, view);
    // Panah arah angin (garis 3D tertutup gambar, jadi digambar ulang).
    for o in app.objects.iter().filter(|o| o.visible && o.wind.is_some()) {
        let xf = o.xf();
        if let (Some(a), Some(b)) = (app.project(xf.apply(v3(0.0, 0.0, -0.8)), view), app.project(xf.apply(v3(0.0, 0.0, 0.8)), view)) {
            draw_line(a.0, a.1, b.0, b.1, 2.0, SKYBLUE);
            draw_circle(b.0, b.1, screen_height() * 0.006, SKYBLUE);
        }
    }
    let Some(o) = app.selected.and_then(|i| app.shown.get(i)).filter(|o| o.visible) else { return };
    let world: Vec<V3> = o.verts.iter().map(|&p| o.world(p)).collect();
    if o.nature.is_some() {
        for (a, b) in corners(&world) {
            if let (Some(a), Some(b)) = (app.project(a, view), app.project(b, view)) {
                draw_line(a.0, a.1, b.0, b.1, 1.0, ORANGE);
            }
        }
        return;
    }
    if o.faces.len() > 3000 {
        return;
    }
    let mut sides = std::collections::BTreeMap::new();
    for f in &o.faces {
        let pts: Vec<V3> = f.iter().map(|&k| world[k]).collect();
        let n = crate::scene::newell(&pts);
        for a in 0..f.len() {
            let (i, j) = (f[a], f[(a + 1) % f.len()]);
            let e = sides.entry((i.min(j), i.max(j))).or_insert((n, 0, true));
            e.1 += 1;
            e.2 &= e.0.dot(n) > 0.9999;
        }
    }
    for ((i, j), (_, count, flat)) in sides {
        if count == 2 && flat {
            continue;
        }
        if let (Some(a), Some(b)) = (app.project(world[i], view), app.project(world[j], view)) {
            draw_line(a.0, a.1, b.0, b.1, 1.0, ORANGE);
        }
    }
}

pub fn draw(app: &App, view: Rect) {
    draw_rectangle(view.x, view.y, view.w, view.h, Color::new(0.24, 0.24, 0.24, 1.0));
    let cam = app.cam;
    let dpi = macroquad::miniquad::window::dpi_scale();
    let bottom = screen_height() - view.y - view.h;
    let m = cam.matrix(view.w, view.h);
    set_camera(&Projection {
        matrix: Mat4::from_cols_array_2d(&m),
        viewport: ((view.x * dpi) as i32, (bottom * dpi) as i32, (view.w * dpi) as i32, (view.h * dpi) as i32),
    });
    // clear_background hanya membersihkan warna; depth buffer dibersihkan di sini.
    unsafe { get_internal_gl() }.quad_context.clear(None, Some(1.0), None);

    for i in -6..=6 {
        let k = i as f32;
        let gray = Color::new(0.31, 0.31, 0.31, 1.0);
        draw_line_3d(vec3(k, 0.0, -6.0), vec3(k, 0.0, 6.0), if i == 0 { BLUE } else { gray });
        draw_line_3d(vec3(-6.0, 0.0, k), vec3(6.0, 0.0, k), if i == 0 { RED } else { gray });
    }

    // Tanpa lampu (dan saat memahat) cahaya mengikuti kamera, seperti mode Solid Blender.
    let mut lights = sources(&app.shown);
    if matches!(app.tool, Tool::Sculpt | Tool::Paint) || app.shown.iter().all(|o| o.light.is_none()) {
        let dir = cam.up().mul(0.5).add(cam.right().mul(0.35)).sub(cam.forward().mul(0.8)).norm();
        lights = vec![Source { sun: true, pos: V3::ZERO, dir, color: v3(0.72, 0.72, 0.72), cone: -2.0, size: 0.0 }];
    }
    let highlight = Color::new(1.0, 0.6, 0.1, 1.0);
    let dark = Color::new(0.08, 0.08, 0.1, 1.0);
    let mut faces = Batch::new();
    // Muka berwarna menurut material dan lampu (per sudut, tanpa bayangan).
    let lit = |o: &Object| {
        let world: Vec<V3> = o.verts.iter().map(|&p| o.world(p)).collect();
        let normals = corner_normals(&world, &o.faces, o.shading);
        // Dengan tekstur, pencahayaan dihitung pada putih lalu dikalikan gambar.
        let mut m = o.material;
        if let Some(g) = &o.nodes {
            m = g.material(m, [0.0; 2], V3::ZERO, o.texture.as_deref());
        }
        if app.gpu.contains_key(&o.id) {
            m.rgb = v3(1.0, 1.0, 1.0);
        }
        let faces: Vec<(Vec<V3>, Vec<Color>)> = o
            .faces
            .iter()
            .zip(normals)
            .enumerate()
            .map(|(fi, (f, n))| {
                let mask = |k: usize| if o.mask.len() == o.verts.len() { o.mask[k] } else { 0.0 };
                let pts: Vec<V3> = f.iter().map(|&k| world[k]).collect();
                let colors = pts
                    .iter()
                    .zip(n)
                    .zip(f)
                    .map(|((&p, n), &k)| {
                        let view = if cam.ortho { cam.forward().mul(-1.0) } else { cam.eye().sub(p).norm() };
                        let (m, n) = match &o.nature {
                            Some(x) => {
                                let flat = crate::scene::newell(&pts).norm();
                                let rgb = crate::scene::nature::color(x, m.rgb, fi, o.verts[k], flat.y.abs());
                                // Daun dan rumput terlihat dari dua sisi.
                                (crate::scene::Material { rgb, ..m }, if n.dot(view) < 0.0 { n.mul(-1.0) } else { n })
                            }
                            None => (m, n),
                        };
                        let c = shade(&m, n, view, p, &lights, |_, _, _| 1.0);
                        // Bagian yang di-mask digambar lebih gelap.
                        let dim = 1.0 - 0.65 * mask(k);
                        Color::new(c.x.min(1.0) * dim, c.y.min(1.0) * dim, c.z.min(1.0) * dim, m.alpha)
                    })
                    .collect();
                (pts, colors)
            })
            .collect();
        faces
    };
    let mut glass: Vec<(f32, Vec<V3>, Vec<Color>)> = Vec::new();
    for (oi, o) in app.shown.iter().enumerate() {
        if !o.visible {
            continue;
        }
        let world: Vec<V3> = o.verts.iter().map(|&p| o.world(p)).collect();
        let active = app.selected == Some(oi);
        // Volume hanya digambar garisnya, isinya terlihat di Render.
        if !app.wire && o.volume <= 0.0 {
            let picture = app.gpu.get(&o.id).filter(|s| s.uv.len() == o.faces.len());
            let alpha = o.nodes.as_ref().map_or(o.material.alpha, |g| g.material(o.material, [0.0; 2], V3::ZERO, None).alpha);
            let weights = (app.tool == Tool::Weight && active).then(|| &app.objects[oi]);
            faces.0.texture = picture.filter(|_| weights.is_none()).map(|s| s.texture.clone());
            for (fi, (pts, mut colors)) in lit(o).into_iter().enumerate() {
                // Weight paint: biru (0) sampai merah (1).
                if let Some(source) = weights {
                    for (color, &k) in colors.iter_mut().zip(&o.faces[fi]) {
                        let c = crate::scene::hsv_to_rgb((1.0 - source.weight(app.anim.bone, k)) * 0.66, 0.9, 0.9);
                        *color = Color::new(c.x, c.y, c.z, 1.0);
                    }
                    faces.shaded(&pts, &colors);
                    continue;
                }
                if let Some(s) = picture {
                    faces.textured(&pts, &colors, &s.uv[fi]);
                } else if alpha < 1.0 {
                    let depth = pts.iter().map(|&p| p.sub(cam.eye()).dot(cam.forward())).sum::<f32>() / pts.len() as f32;
                    glass.push((depth, pts, colors));
                } else {
                    faces.shaded(&pts, &colors);
                }
            }
            faces.flush();
            faces.0.texture = None;
        }
        // Objek yang sedang diedit digambar garisnya dari mesh asli di bawah.
        // Saat memahat, garis objek aktif disembunyikan seperti di Blender.
        if active && (app.edit || (matches!(app.tool, Tool::Sculpt | Tool::Paint) && !app.wire)) {
            continue;
        }
        let outline = if active {
            ORANGE
        } else if app.picked.contains(&oi) {
            Color::new(0.8, 0.35, 0.05, 1.0)
        } else if app.wire {
            WHITE
        } else {
            dark
        };
        // Objek alam terlalu rimbun untuk digaris; tandai dengan sudut kotak.
        if o.nature.is_some() && !app.wire {
            if outline != dark {
                for (a, b) in corners(&world) {
                    line(&cam, a, b, outline);
                }
            }
            continue;
        }
        // Mesh sangat padat (mis. cairan) hanya digaris pada mode Wire.
        if o.faces.len() > 3000 && !app.wire {
            continue;
        }
        // Garis antara dua muka sebidang disembunyikan (kecuali mode Wire).
        let mut sides = std::collections::BTreeMap::new();
        for f in &o.faces {
            let pts: Vec<V3> = f.iter().map(|&k| world[k]).collect();
            let n = crate::scene::newell(&pts);
            for a in 0..f.len() {
                let (i, j) = (f[a], f[(a + 1) % f.len()]);
                let e = sides.entry((i.min(j), i.max(j))).or_insert((n, 0, true));
                e.1 += 1;
                e.2 &= e.0.dot(n) > 0.9999;
            }
        }
        for ((i, j), (_, count, flat)) in sides {
            if app.wire || count != 2 || !flat {
                line(&cam, world[i], world[j], outline);
            }
        }
    }

    // Muka tembus pandang paling akhir, dari yang terjauh.
    glass.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, pts, colors) in &glass {
        faces.shaded(pts, colors);
    }
    faces.flush();

    // Onion skin: merah = frame sebelumnya, hijau = sesudahnya.
    for &(before, a, b) in &app.anim.ghosts {
        let color = if before { Color::new(0.95, 0.35, 0.35, 0.6) } else { Color::new(0.35, 0.9, 0.45, 0.6) };
        line(&cam, a, b, color);
    }

    helpers(app, &cam);

    // Kurva tanpa tebal tetap terlihat sebagai garis.
    for (oi, o) in app.objects.iter().enumerate() {
        let Some(c) = o.curve.filter(|c| o.visible && c.radius <= 0.0) else { continue };
        let path: Vec<V3> = crate::scene::curve_path(&o.verts, &c).into_iter().map(|p| o.world(p)).collect();
        let color = if app.picked.contains(&oi) { ORANGE } else { WHITE };
        for k in 1..path.len() {
            line(&cam, path[k - 1], path[k], color);
        }
        if c.closed && path.len() > 2 {
            line(&cam, path[path.len() - 1], path[0], color);
        }
    }

    // Kerangka mesh asli objek yang sedang diedit.
    if let Some(o) = app.active().filter(|o| app.edit && o.visible) {
        let world: Vec<V3> = o.verts.iter().map(|&p| o.world(p)).collect();
        // Muka terpilih digambar sedikit di depan supaya tidak berkedip.
        for &fi in &app.elements.faces {
            if let Some(f) = o.faces.get(fi) {
                let pts: Vec<V3> = f.iter().map(|&k| toward(&cam, world[k], 0.002)).collect();
                faces.polygon(&pts, highlight);
            }
        }
        faces.flush();
        for (a, b) in o.edges() {
            let chosen = app.elements.edges.contains(&(a, b)) || (app.wire && app.elements.faces.iter().any(|&f| o.faces.get(f).is_some_and(|f| f.contains(&a) && f.contains(&b))));
            line(&cam, world[a], world[b], if chosen { YELLOW } else if o.seams.contains(&(a, b)) { Color::new(1.0, 0.2, 0.15, 1.0) } else if app.wire || o.curve.is_some() { WHITE } else { dark });
        }
    }

    // Titik digambar sebagai kotak kecil menghadap kamera, ikut diuji kedalaman.
    if app.edit && app.mode == SelectMode::Vertex {
        if let Some(o) = app.selected.and_then(|i| app.objects.get(i)) {
            let mut dots = Batch::new();
            // Titik kontrol kurva selalu di atas pipanya.
            let lift = if o.curve.is_some() { 0.3 } else { 0.0 };
            for (k, &p) in o.verts.iter().enumerate() {
                let w = toward(&cam, o.world(p), lift);
                let depth = if cam.ortho { cam.dist } else { w.sub(cam.eye()).dot(cam.forward()) };
                if depth < 0.2 {
                    continue;
                }
                let size = depth * screen_height() * 0.006 / (view.w.min(view.h) * 1.2);
                let (r, up) = (cam.right().mul(size), cam.up().mul(size));
                let c = w.sub(cam.forward().mul(size * 1.5));
                let color = if app.elements.verts.contains(&k) { ORANGE } else { WHITE };
                dots.polygon(&[c.sub(r).sub(up), c.add(r).sub(up), c.add(r).add(up), c.sub(r).add(up)], color);
            }
            dots.flush();
        }
    }
    set_default_camera();

    // Ikon lampu selalu di atas supaya mudah diketuk.
    icons(app, view);
}
