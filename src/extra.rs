//! Simulasi, Geometry Nodes, Grease Pencil, compositing, dan impor/ekspor.

use crate::files::export_path;
use crate::app::*;
use crate::scene::*;
use crate::studio::Editor;
use macroquad::prelude::{screen_height, vec2, Rect, Vec2};
use macroquad::time::get_time;

/// Format berkas 3D.
#[derive(Clone, Copy, PartialEq)]
pub enum Format {
    Obj,
    Stl,
    Gltf,
    Fbx,
}

/// Hasil simulasi yang sudah dihitung, satu untuk tiap frame sejak frame awal.
#[derive(Default)]
pub struct Sim {
    world: Option<World>,
    base: Vec<Object>,
    frames: Vec<SimFrame>,
}

impl App {
    // ---------- Simulasi ----------

    pub fn sim_reset(&mut self) {
        self.sim = Sim::default();
    }

    /// Menghitung simulasi sampai frame sekarang; dibatasi `budget` detik per panggilan.
    pub fn sim_sync(&mut self, budget: f64) {
        let t = self.anim.timeline;
        let wanted = (self.frame.round() as u32).saturating_sub(t.start) as usize;
        if wanted == 0 || !has_physics(&self.objects) {
            return;
        }
        let at = |base: &[Object], frame: u32| {
            let mut objects = base.to_vec();
            for o in &mut objects {
                o.animate(frame as f32);
            }
            update_parents(&mut objects);
            objects
        };
        if self.sim.world.is_none() {
            self.sim.base = self.objects.clone();
            for o in &mut self.sim.base {
                o.rest = false;
            }
            let first = at(&self.sim.base, t.start);
            let world = World::new(&first);
            self.sim.frames = vec![world.frame(&first)];
            self.sim.world = Some(world);
        }
        let began = get_time();
        let sim = &mut self.sim;
        let Some(world) = &mut sim.world else { return };
        while sim.frames.len() <= wanted {
            let objects = at(&sim.base, t.start + sim.frames.len() as u32);
            world.step(&objects, t.fps);
            sim.frames.push(world.frame(&objects));
            if get_time() - began > budget {
                break;
            }
        }
    }

    /// Frame simulasi yang berlaku sekarang (None pada frame awal).
    pub fn sim_frame(&self) -> Option<&SimFrame> {
        let wanted = (self.frame.round() as u32).saturating_sub(self.anim.timeline.start) as usize;
        if wanted == 0 || self.drag.is_some() {
            return None;
        }
        self.sim.frames.get(wanted.min(self.sim.frames.len().saturating_sub(1)))
    }

    /// Frame yang sudah siap, untuk menahan pemutaran bila hitungan tertinggal.
    pub fn sim_ready(&self) -> Option<u32> {
        (self.sim.world.is_some()).then(|| self.anim.timeline.start + self.sim.frames.len() as u32)
    }

    pub fn play_simulation(&mut self) {
        if !has_physics(&self.objects) {
            self.message = "Beri objek jenis fisika dulu".into();
            return;
        }
        self.set_mode(Mode::Object);
        self.sim_reset();
        self.set_frame(self.anim.timeline.start as f32);
        self.playing = true;
        self.message = "Simulasi diputar".into();
    }

    pub fn stop_simulation(&mut self) {
        self.playing = false;
        self.set_frame(self.anim.timeline.start as f32);
    }

    pub fn set_physics(&mut self, kind: usize) {
        let Some(i) = self.selected else { return };
        let (name, kind) = PHYS_KINDS[kind];
        let fits = |o: &Object| o.is_mesh() && o.grease.is_none();
        if !fits(&self.objects[i]) {
            self.message = "Fisika hanya untuk mesh".into();
            return;
        }
        self.snapshot();
        self.edit = false;
        for &j in &self.picked {
            let o = &mut self.objects[j];
            if !fits(o) {
                continue;
            }
            o.phys = Phys::new(kind);
            // Kain butuh cukup banyak titik supaya bisa melipat.
            if kind == PhysKind::Cloth && o.curve.is_none() && o.text.is_none() && o.modifiers.is_empty() {
                while o.faces.len() < 150 && !o.faces.is_empty() {
                    split_faces(o);
                }
                o.uv.clear();
                o.mask.clear();
            }
        }
        self.sim_reset();
        self.message = format!("Fisika: {name}");
    }

    /// Objek putih penampung buih dan cipratan semua cairan (cukup satu).
    pub fn add_foam(&mut self) {
        if let Some(i) = self.objects.iter().position(|o| o.phys.kind == PhysKind::Foam) {
            self.edit = false;
            self.select_only(Some(i));
            return;
        }
        self.snapshot();
        let mut o = Object::new(Shape::Cube);
        o.name = "Buih".into();
        o.pos = self.cursor;
        for p in &mut o.verts {
            *p = p.mul(0.1);
        }
        o.material.rgb = v3(0.93, 0.96, 0.98);
        o.material.roughness = 0.9;
        o.phys = Phys::new(PhysKind::Foam);
        o.animate(self.frame);
        let i = push_object(&mut self.objects, o);
        self.edit = false;
        self.select_only(Some(i));
        self.sim_reset();
        self.message = "Objek Buih dibuat, tekan Putar".into();
    }

    pub fn set_param(&mut self, k: usize, value: f32) {
        for &j in &self.picked {
            let kind = self.objects[j].phys.kind;
            if self.selected.is_some_and(|i| self.objects[i].phys.kind == kind) {
                self.objects[j].phys.set(k, value);
            }
        }
        self.dirty = true;
    }

    // ---------- Geometry Nodes ----------

    /// Graf yang sedang dibuka di node editor.
    pub fn graph(&self) -> Option<&NodeGraph> {
        let o = self.active()?;
        if self.geo_view {
            o.geo.as_ref()
        } else {
            o.nodes.as_ref()
        }
    }

    pub fn open_geometry(&mut self) {
        let Some(i) = self.selected.filter(|&i| self.objects[i].is_mesh() && self.objects[i].grease.is_none()) else {
            self.message = "Pilih objek mesh dulu".into();
            return;
        };
        self.set_mode(Mode::Object);
        if self.objects[i].geo.is_none() {
            self.snapshot();
            self.objects[i].geo = Some(NodeGraph::geometry());
        }
        self.geo_view = true;
        self.editor = Editor::Nodes;
        self.tab = Tab::Modifier;
        self.node_selected = None;
        self.node_link = None;
        self.node_pan = Vec2::ZERO;
        self.scroll = 0.0;
    }

    pub fn remove_geometry(&mut self) {
        let Some(i) = self.selected else { return };
        self.snapshot();
        self.objects[i].geo = None;
        if self.geo_view {
            self.editor = Editor::View;
        }
    }

    // ---------- Grease Pencil ----------

    /// Titik di bidang gambar: menghadap kamera, melalui kursor 3D.
    fn draw_point(&self, at: Vec2, view: Rect) -> Option<V3> {
        let (origin, dir) = self.cam.ray(at.x - view.x, at.y - view.y, view.w, view.h);
        let forward = self.cam.forward();
        let facing = dir.dot(forward);
        (facing.abs() > 1e-4).then(|| origin.add(dir.mul(self.cursor.sub(origin).dot(forward) / facing)))
    }

    pub fn pencil_begin(&mut self, at: Vec2, view: Rect) -> bool {
        if self.erasing {
            self.snapshot();
            self.erase(at, view);
            return true;
        }
        let Some(p) = self.draw_point(at, view) else { return false };
        self.line = vec![p];
        true
    }

    pub fn pencil_move(&mut self, at: Vec2, view: Rect) {
        if self.erasing {
            self.erase(at, view);
        } else if let Some(p) = self.draw_point(at, view) {
            if self.line.len() < 500 {
                self.line.push(p);
            }
        }
    }

    /// Goresan selesai: disimpan ke objek dalam koordinat lokalnya.
    pub fn pencil_end(&mut self) {
        let points = std::mem::take(&mut self.line);
        let Some(i) = self.selected.filter(|_| points.len() > 1) else { return };
        if self.objects[i].grease.is_none() {
            return;
        }
        self.snapshot();
        let back = self.objects[i].xf().inverse();
        let radius = self.line_radius;
        if let Some(g) = &mut self.objects[i].grease {
            g.add_line(Line { points: points.iter().map(|&p| back.apply(p)).collect(), radius });
        }
    }

    fn erase(&mut self, at: Vec2, view: Rect) {
        let Some(i) = self.selected else { return };
        let limit = screen_height() * 0.025;
        let xf = self.objects[i].xf();
        let cam = self.cam;
        let near = |p: V3| cam.project(xf.apply(p), view.w, view.h).is_some_and(|q| vec2(q.0 + view.x, q.1 + view.y).distance(at) < limit);
        if let Some(g) = &mut self.objects[i].grease {
            if let Some(k) = g.current() {
                let before = g.frames[k].1.len();
                g.frames[k].1.retain(|line| !line.points.iter().any(|&p| near(p)));
                self.dirty |= before != g.frames[k].1.len();
            }
        }
    }

    pub fn grease_frame(&mut self, copy: bool) {
        let Some(i) = self.selected.filter(|&i| self.objects[i].grease.is_some()) else { return };
        self.snapshot();
        let frame = self.frame.round() as u32;
        if let Some(g) = &mut self.objects[i].grease {
            g.now = frame;
            g.new_frame(copy);
        }
        self.message = format!("Gambar baru di frame {frame}");
    }

    // ---------- Compositing ----------

    pub fn toggle_effect(&mut self, kind: usize) {
        match self.comp.iter().position(|e| e.kind == kind) {
            Some(k) => {
                self.comp.remove(k);
            }
            None => self.comp.push(Effect::new(kind)),
        }
        self.dirty = true;
    }

    pub fn set_effect(&mut self, k: usize, value: f32) {
        if let Some(e) = self.comp.get_mut(k) {
            e.set((value * 100.0).round() / 100.0);
            self.dirty = true;
        }
    }

    /// Gambar render setelah pendar dan compositing.
    pub fn composed(&self, tracer: &Tracer) -> Vec<u8> {
        let (width, height) = (tracer.width, tracer.height);
        let mut out = tracer.pixels.to_vec();
        bloom(&mut out, &tracer.excess, width, height, self.backdrop.bloom);
        composite(&mut out, width, height, &self.comp);
        out
    }

    /// 0-2 warna latar, 3 pendar, 4 kabut, 5 tinggi kabut, 6 awan, 7 hujan,
    /// 8 angin objek, 9 air objek, 10-12 warna kabut, 13 density volume, 14 noise,
    /// 15 anisotropy volume, 16 anisotropy kabut, 17 kekuatan angin,
    /// 18-21 generator alam: seed, ukuran, kerapatan, sungai.
    pub fn world_value(&self, k: usize) -> f32 {
        let selected = self.selected.and_then(|i| self.objects.get(i));
        match k {
            0..=2 => self.backdrop.color.get(k),
            3 => self.backdrop.bloom,
            4 => self.backdrop.fog,
            5 => self.backdrop.mist,
            6 => self.backdrop.clouds,
            7 => self.backdrop.rain,
            8 => selected.map_or(0.0, |o| o.sway),
            9 => selected.map_or(0.0, |o| o.water),
            10..=12 => self.backdrop.fog_color.get(k - 10),
            13 => selected.map_or(0.0, |o| o.volume),
            14 => selected.map_or(0.0, |o| o.volume_noise),
            15 => selected.map_or(0.0, |o| o.volume_aniso),
            16 => self.backdrop.fog_aniso,
            17 => selected.and_then(|o| o.wind).unwrap_or(0.0),
            _ => selected.and_then(|o| o.nature).map_or(0.0, |n| match k {
                18 => n.seed as f32,
                19 => n.size,
                20 => n.density,
                _ => n.river,
            }),
        }
    }

    pub fn set_world(&mut self, k: usize, value: f32) {
        let value = (value * 100.0).round() / 100.0;
        match k {
            0..=2 => self.backdrop.color.set(k, value.clamp(0.0, 1.0)),
            3 => self.backdrop.bloom = value.clamp(0.0, 4.0),
            4 => self.backdrop.fog = value.clamp(0.0, 1.0),
            5 => self.backdrop.mist = value.clamp(0.0, 10.0),
            6 => self.backdrop.clouds = value.clamp(0.0, 1.0),
            7 => self.backdrop.rain = value.clamp(0.0, 1.0),
            10..=12 => self.backdrop.fog_color.set(k - 10, value.clamp(0.0, 1.0)),
            16 => self.backdrop.fog_aniso = value.clamp(-0.9, 0.9),
            _ => {
                let Some(i) = self.selected else { return };
                self.history(false);
                let o = &mut self.objects[i];
                match k {
                    8 => o.sway = value.clamp(0.0, 2.0),
                    9 => o.water = value.clamp(0.0, 2.0),
                    // Density 0 berarti kembali jadi permukaan, jadi dijaga di atas 0.
                    13 => o.volume = value.clamp(0.05, 5.0),
                    14 => o.volume_noise = value.clamp(0.0, 1.0),
                    15 => o.volume_aniso = value.clamp(-0.9, 0.9),
                    17 => {
                        if o.wind.is_some() {
                            o.wind = Some(value.clamp(-20.0, 20.0));
                        }
                    }
                    _ => {
                        if let Some(n) = &mut o.nature {
                            match k {
                                18 => n.seed = value.clamp(1.0, 9999.0) as u32,
                                19 => n.size = value.clamp(0.2, 4.0),
                                20 => n.density = value.clamp(0.1, 2.5),
                                _ => n.river = value.clamp(0.0, 3.0),
                            }
                            crate::scene::nature::build(o);
                        }
                    }
                }
                self.refresh();
            }
        }
        self.dirty = true;
    }

    pub fn set_volume(&mut self, on: bool) {
        let Some(i) = self.selected else { return };
        if on == (self.objects[i].volume > 0.0) {
            return;
        }
        self.history(false);
        let o = &mut self.objects[i];
        (o.volume, o.volume_noise) = if on { (0.6, 0.0) } else { (0.0, 0.0) };
        // Masukan BSDF dan Volume berbeda arti, jadi sambungan lama dilepas.
        if let Some(g) = &mut o.nodes {
            g.nodes[0].inputs = [None; 5];
        }
        self.dirty = true;
        self.refresh();
    }

    pub fn save_effects(&self) -> String {
        self.comp.iter().map(|e| format!("fx {} {}\n", e.kind, e.amount)).collect()
    }

    pub fn load_effects(&mut self, text: &str) {
        self.comp = text
            .lines()
            .filter_map(|line| {
                let mut p = line.strip_prefix("fx ")?.split(' ');
                let kind: usize = p.next()?.parse().ok()?;
                let amount: f32 = p.next()?.parse().ok()?;
                (kind < EFFECTS.len() && amount.is_finite()).then(|| {
                    let mut e = Effect::new(kind);
                    e.set(amount);
                    e
                })
            })
            .take(EFFECTS.len())
            .collect();
    }

    // ---------- Impor / ekspor ----------

    pub fn export(&mut self, format: Format) {
        let (name, data) = match format {
            Format::Obj => ("obj", export_obj(&self.shown).into_bytes()),
            Format::Stl => ("stl", export_stl(&self.shown)),
            Format::Gltf => ("glb", export_glb(&self.shown)),
            Format::Fbx => ("fbx", export_fbx(&self.shown)),
        };
        // Nama mengikuti proyek supaya ekspor proyek lain tidak tertimpa.
        let name = format!("{}.{name}", self.project);
        self.message = match std::fs::write(export_path(&name), data) {
            Ok(()) => format!("Diekspor: Xelo/{name}"),
            Err(_) => "Gagal ekspor: izinkan akses file di Pengaturan".into(),
        };
    }

    pub fn import(&mut self, format: Format, path: &str) {
        let name = path.rsplit('/').next().unwrap_or(path);
        let Ok(data) = std::fs::read(path) else {
            self.message = format!("Tidak bisa membuka {name}");
            return;
        };
        let new = match format {
            Format::Obj => std::str::from_utf8(&data).ok().and_then(import_obj),
            Format::Stl => import_stl(&data),
            Format::Gltf => import_gltf(&data),
            Format::Fbx => import_fbx(&data),
        };
        match new.filter(|n| !n.is_empty()) {
            Some(new) => {
                self.snapshot();
                let count = new.len();
                for o in new {
                    push_object(&mut self.objects, o);
                }
                self.set_mode(Mode::Object);
                self.select_only(Some(self.objects.len() - 1));
                self.message = format!("{name}: {count} objek diimpor");
            }
            None => self.message = format!("Tidak bisa membaca {name}"),
        }
    }
}
