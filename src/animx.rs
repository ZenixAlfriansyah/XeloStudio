//! Pergantian kamera, onion skin, jalur, rig, gerakan tersimpan, lensa, dan driver.

use crate::anim::AnimAct;
use crate::app::*;
use crate::scene::*;
use crate::ui::{one, two, Row};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

pub const SPEEDS: [f32; 4] = [0.5, 1.0, 1.5, 2.0];

#[derive(Clone, Copy, PartialEq)]
pub enum More {
    CameraMark,
    CameraUnmark,
    Onion,
    OnionStep(i32),
    FacePath(usize),
    PathStart(usize, i32),
    MirrorBones,
    MirrorPose,
    Pin,
    Unpin,
    ActionSave,
    ActionPaste(usize),
    ActionRemove(usize),
    ActionRepeat(i32),
    ActionSpeed,
    Blur,
    Aperture(f32),
    Focus(f32),
    FocusHere,
    DriverAdd,
    DriverTo(usize),
    DriverSource(usize),
    DriverFrom(usize),
    DriverFactor(usize, f32),
    DriverOffset(usize, f32),
    DriverRemove(usize),
}

/// Garis bayangan: (sebelum frame sekarang?, ujung, ujung).
pub type Ghosts = Vec<(bool, V3, V3)>;

fn act(m: More) -> Act {
    Act::Anim(AnimAct::More(m))
}

impl App {
    /// Kamera untuk render di `frame`: menurut pergantian, lalu yang aktif, lalu yang pertama.
    pub fn shot_camera(&self, frame: u32) -> Option<&Object> {
        let usable = |o: &&Object| o.camera.is_some() && o.visible;
        let marked = camera_at(&self.anim.cameras, frame).and_then(|id| self.objects.iter().filter(usable).find(|o| o.id == id));
        marked.or_else(|| self.active().filter(usable)).or_else(|| self.objects.iter().find(usable))
    }

    /// Saat melihat lewat kamera, pandangan ikut berpindah kamera bersama timeline.
    pub fn follow_cameras(&mut self) {
        if self.frame != self.anim.seen_frame {
            self.anim.seen_frame = self.frame;
            if self.view_camera.is_some() {
                let marked = camera_at(&self.anim.cameras, self.frame.round() as u32);
                if let Some(id) = marked.filter(|&id| self.objects.iter().any(|o| o.id == id && o.camera.is_some())) {
                    self.view_camera = Some(id);
                }
            }
        }
    }

    /// Objek yang diberi bayangan: yang terpilih beserta mesh/tulang pasangannya.
    fn ghost_targets(&self) -> Vec<usize> {
        let ids: Vec<u32> = self.picked.iter().filter_map(|&i| self.objects.get(i)).flat_map(|o| [Some(o.id), o.skin.as_ref().map(|s| s.armature)]).flatten().collect();
        (0..self.objects.len())
            .filter(|&i| {
                let o = &self.objects[i];
                o.visible && (ids.contains(&o.id) || o.skin.as_ref().is_some_and(|s| ids.contains(&s.armature)))
            })
            .collect()
    }

    fn ghost_key(&self) -> u64 {
        let mut h = DefaultHasher::new();
        let v = |p: V3, h: &mut DefaultHasher| (p.x.to_bits(), p.y.to_bits(), p.z.to_bits()).hash(h);
        (self.frame.to_bits(), self.anim.onion, self.anim.onion_step, &self.picked).hash(&mut h);
        for o in &self.objects {
            (o.id, o.verts.len(), o.faces.len(), o.visible).hash(&mut h);
            for p in [o.pos, o.rot, o.scale] {
                v(p, &mut h);
            }
            for (f, k, e) in &o.keys {
                (f, e.save()).hash(&mut h);
                k.iter().for_each(|&p| v(p, &mut h));
            }
            for b in o.armature.iter().flat_map(|a| &a.bones) {
                v(b.rot, &mut h);
                v(b.loc, &mut h);
                for (f, k, e) in &b.keys {
                    (f, e.save()).hash(&mut h);
                    k.iter().for_each(|&p| v(p, &mut h));
                }
            }
            for s in &o.shapes {
                s.keys.iter().for_each(|k| (k.0, k.1.to_bits()).hash(&mut h));
            }
        }
        h.finish()
    }

    /// Menghitung ulang bayangan bila ada yang berubah.
    pub fn onion_sync(&mut self) {
        if self.anim.onion == 0 || self.playing || self.anim.video.is_some() {
            self.anim.ghosts.clear();
            self.anim.ghost_key = 0;
            return;
        }
        // Selama jari menarik gizmo, bayangan lama dipakai supaya tetap lancar.
        if self.drag.is_some() {
            return;
        }
        let key = self.ghost_key();
        if key == self.anim.ghost_key {
            return;
        }
        self.anim.ghost_key = key;
        let targets = self.ghost_targets();
        let t = self.anim.timeline;
        let mut out = Ghosts::new();
        for k in 1..=self.anim.onion as i32 {
            for side in [-1, 1] {
                let frame = self.frame.round() as i32 + side * k * self.anim.onion_step as i32;
                if frame < t.start as i32 || frame > t.end as i32 || targets.is_empty() {
                    continue;
                }
                let mut copy = self.objects.clone();
                for o in &mut copy {
                    o.animate(frame as f32);
                    o.rest = false;
                }
                update_parents(&mut copy);
                for &i in &targets {
                    let xf = copy[i].xf();
                    if let Some(a) = &copy[i].armature {
                        out.extend(a.posed().into_iter().map(|(h, t)| (side < 0, xf.apply(h), xf.apply(t))));
                        continue;
                    }
                    let mesh = evaluate(&copy, i);
                    let world: Vec<V3> = mesh.verts.iter().map(|&p| xf.apply(p)).collect();
                    // Mesh padat dibatasi supaya viewport tetap ringan.
                    out.extend(mesh.edges().into_iter().take(2500).map(|(a, b)| (side < 0, world[a], world[b])));
                }
            }
        }
        self.anim.ghosts = out;
    }

    /// Semua tombol tambahan di tab Animasi.
    pub fn more_act(&mut self, m: More) {
        let frame = self.frame.round().max(0.0) as u32;
        let t = self.anim.timeline;
        // Yang menyangkut seluruh proyek.
        match m {
            More::CameraMark => {
                let Some(o) = self.active().filter(|o| o.camera.is_some()) else { return };
                let (id, name) = (o.id, o.name.clone());
                self.anim.cameras.retain(|c| c.0 != frame);
                self.anim.cameras.push((frame, id));
                self.anim.cameras.sort_unstable();
                self.message = format!("Mulai frame {frame} memakai {name}");
            }
            More::CameraUnmark => self.anim.cameras.retain(|c| c.0 != frame),
            More::Onion => {
                self.anim.onion = (self.anim.onion + 1) % 4;
                self.message = if self.anim.onion == 0 { "Onion skin mati".into() } else { "Merah = sebelum, hijau = sesudah (objek terpilih)".into() };
                return;
            }
            More::OnionStep(by) => {
                self.anim.onion_step = (self.anim.onion_step as i32 + by).clamp(1, 60) as u32;
                return;
            }
            More::ActionRemove(k) => {
                if k < self.anim.actions.len() {
                    self.anim.actions.remove(k);
                }
            }
            More::ActionRepeat(by) => {
                self.anim.repeat = (self.anim.repeat as i32 + by).clamp(1, 50) as u32;
                return;
            }
            More::ActionSpeed => {
                self.anim.speed = (self.anim.speed + 1) % SPEEDS.len();
                return;
            }
            More::Blur => {
                self.backdrop.blur = match self.backdrop.blur {
                    0 => 4,
                    4 => 8,
                    _ => 0,
                };
            }
            More::Aperture(by) => self.backdrop.aperture = (((self.backdrop.aperture + by) * 100.0).round() / 100.0).clamp(0.0, 0.6),
            More::Focus(by) => self.backdrop.focus = (self.backdrop.focus + by).max(0.0),
            More::FocusHere => {
                let from = self.shot_camera(frame).map_or(self.cam, camera_view);
                let Some(o) = self.active().filter(|o| o.camera.is_none()) else {
                    self.message = "Pilih objek yang mau difokuskan".into();
                    return;
                };
                let distance = o.xf().t.sub(from.eye()).dot(from.forward());
                self.backdrop.focus = (distance.max(0.1) * 100.0).round() / 100.0;
            }
            _ => return self.object_act(m, frame, t),
        }
        self.dirty = true;
    }

    /// Tombol yang mengubah objek aktif.
    fn object_act(&mut self, m: More, frame: u32, t: Timeline) {
        let Some(i) = self.selected.filter(|&i| i < self.objects.len()) else {
            self.message = "Pilih objek dulu".into();
            return;
        };
        let others: Vec<u32> = self.objects.iter().enumerate().filter(|&(j, _)| j != i).map(|(_, o)| o.id).collect();
        let bone = self.anim.bone;
        match m {
            More::ActionSave => {
                let number = self.anim.actions.len() + 1;
                let name = format!("Gerakan {number} ({})", self.objects[i].name);
                match Action::capture(&self.objects[i], name) {
                    Some(a) if a.length > 0 => {
                        self.message = format!("{} disimpan, {} frame", a.name, a.length);
                        self.anim.actions.push(a);
                        self.dirty = true;
                    }
                    _ => self.message = "Buat minimal dua key dulu".into(),
                }
                return;
            }
            More::ActionPaste(k) => {
                let Some(a) = self.anim.actions.get(k).cloned() else { return };
                if !a.bones.is_empty() && self.objects[i].armature.is_none() {
                    self.message = "Gerakan tulang hanya untuk armature".into();
                    return;
                }
                self.snapshot();
                let end = a.paste(&mut self.objects[i], frame, self.anim.repeat, SPEEDS[self.anim.speed]);
                if end > t.end {
                    self.anim.timeline.end = end;
                }
                self.set_frame(self.frame);
                self.message = format!("Ditempel: frame {frame} sampai {end}");
                return;
            }
            _ => {}
        }
        self.snapshot();
        let o = &mut self.objects[i];
        let mut note = None;
        match m {
            More::FacePath(k) => {
                if let Some(c) = o.constraints.get_mut(k) {
                    c.face = !c.face;
                }
            }
            More::PathStart(k, by) => {
                if let Some(c) = o.constraints.get_mut(k) {
                    c.start = (c.start as i32 + by).clamp(0, 10000) as u32;
                }
            }
            More::MirrorBones => {
                let made = o.armature.as_mut().map_or(0, |a| a.mirror_bones(bone));
                note = Some(if made == 0 { "Pilih tulang di sisi kiri atau kanan".to_string() } else { format!("{made} tulang cerminan dibuat; ikat ulang mesh") });
            }
            More::MirrorPose => {
                let done = o.armature.as_mut().map_or(0, |a| a.mirror_pose(bone));
                note = Some(if done == 0 { "Tulang ini belum punya pasangan cermin".to_string() } else { format!("Pose {done} tulang disalin ke seberang") });
            }
            More::Pin | More::Unpin => {
                let xf = o.xf();
                let length = self.anim.ik_length;
                if let Some(a) = o.armature.as_mut().filter(|a| bone < a.bones.len()) {
                    let target = xf.apply(a.posed()[bone].1);
                    let pins = &mut a.bones[bone].pins;
                    let until = pins.iter().filter(|p| p.from > frame).map(|p| p.from - 1).min().unwrap_or(10000);
                    pins.retain_mut(|p| {
                        if (p.from..=p.to).contains(&frame) {
                            p.to = frame.saturating_sub(1);
                            return p.from < frame;
                        }
                        true
                    });
                    note = Some(if m == More::Pin {
                        pins.push(Pin { from: frame, to: until, target, length });
                        format!("Ujung tulang dikunci mulai frame {frame}")
                    } else {
                        format!("Kunci dilepas mulai frame {frame}")
                    });
                }
            }
            More::DriverAdd => match others.first() {
                Some(&source) => o.drivers.push(Driver { to: 1, source, from: 0, factor: 1.0, offset: 0.0 }),
                None => note = Some("Driver butuh objek kedua sebagai sumber".to_string()),
            },
            More::DriverTo(k) => {
                if let Some(d) = o.drivers.get_mut(k) {
                    d.to = (d.to + 1) % CHANNELS.len();
                }
            }
            More::DriverFrom(k) => {
                if let Some(d) = o.drivers.get_mut(k) {
                    d.from = (d.from + 1) % CHANNELS.len();
                }
            }
            More::DriverSource(k) => {
                if let Some(d) = o.drivers.get_mut(k) {
                    let next = others.iter().position(|&x| x == d.source).map_or(0, |p| (p + 1) % others.len().max(1));
                    d.source = others.get(next).copied().unwrap_or(d.source);
                }
            }
            More::DriverFactor(k, by) => {
                if let Some(d) = o.drivers.get_mut(k) {
                    d.factor += by;
                }
            }
            More::DriverOffset(k, by) => {
                if let Some(d) = o.drivers.get_mut(k) {
                    d.offset += by;
                }
            }
            More::DriverRemove(k) => {
                if k < o.drivers.len() {
                    o.drivers.remove(k);
                }
            }
            _ => {}
        }
        if let Some(n) = note {
            self.message = n;
        }
        self.dirty = true;
    }
}

/// Kamera, onion skin, dan lensa (bagian yang tidak bergantung pada objek).
pub fn scene_rows(app: &App, out: &mut Vec<Row>) {
    let frame = app.frame.round().max(0.0) as u32;
    let name = |id: u32| app.objects.iter().find(|o| o.id == id).map_or("(sudah dihapus)", |o| o.name.as_str()).to_string();
    out.push(Row::Section("Ganti kamera"));
    if app.active().is_some_and(|o| o.camera.is_some()) {
        out.push(one(format!("Pakai ini dari frame {frame}"), act(More::CameraMark)));
    } else {
        out.push(Row::Label("Pilih kamera dulu".into()));
    }
    if app.anim.cameras.iter().any(|c| c.0 == frame) {
        out.push(one(format!("Hapus pergantian frame {frame}"), act(More::CameraUnmark)));
    }
    for &(f, id) in &app.anim.cameras {
        out.push(Row::Label(format!("Frame {f}: {}", name(id))));
    }
    out.push(Row::Section("Onion skin"));
    let count = if app.anim.onion == 0 { "mati".into() } else { format!("{} tiap sisi", app.anim.onion) };
    out.push(one(format!("Bayangan: {count}"), act(More::Onion)));
    if app.anim.onion > 0 {
        out.push(Row::Value(format!("Jarak: {} frame", app.anim.onion_step), act(More::OnionStep(5)), act(More::OnionStep(-1)), act(More::OnionStep(1))));
    }
}

/// Motion blur dan depth of field untuk render.
pub fn lens_rows(app: &App, out: &mut Vec<Row>) {
    let b = &app.backdrop;
    let blur = if b.blur == 0 { "mati".into() } else { format!("{}x (render {}x lebih lama)", b.blur, b.blur) };
    out.push(one(format!("Motion blur: {blur}"), act(More::Blur)));
    out.push(Row::Value(format!("Blur lensa: {:.2}", b.aperture), act(More::Aperture(0.1)), act(More::Aperture(-0.02)), act(More::Aperture(0.02))));
    if b.aperture > 0.0 {
        let focus = if b.focus <= 0.0 { "otomatis".into() } else { format!("{:.2}", b.focus) };
        out.push(Row::Value(format!("Fokus: {focus}"), act(More::FocusHere), act(More::Focus(-0.5)), act(More::Focus(0.5))));
        out.push(one("Fokus ke objek terpilih", act(More::FocusHere)));
    }
}

/// Cermin rig dan kunci kaki (di bawah tombol tulang).
pub fn rig_rows(app: &App, o: &Object, out: &mut Vec<Row>) {
    let frame = app.frame.round().max(0.0) as u32;
    if let Some(a) = &o.armature {
        out.push(two("Cermin tulang", act(More::MirrorBones), "Cermin pose", act(More::MirrorPose)));
        let pinned = a.bones.get(app.anim.bone).is_some_and(|b| b.pins.iter().any(|p| (p.from..=p.to).contains(&frame)));
        out.push(Row::Buttons(vec![("Kunci ujung".into(), pinned, act(More::Pin)), ("Lepas".into(), false, act(More::Unpin))]));
    }
}

/// Gerakan tersimpan dan driver milik objek aktif.
pub fn object_rows(app: &App, o: &Object, out: &mut Vec<Row>) {
    out.push(Row::Section("Gerakan (Action)"));
    out.push(one("Simpan gerakan objek ini", act(More::ActionSave)));
    if !app.anim.actions.is_empty() {
        out.push(Row::Value(format!("Ulang: {} kali", app.anim.repeat), act(More::ActionRepeat(5)), act(More::ActionRepeat(-1)), act(More::ActionRepeat(1))));
        out.push(one(format!("Kecepatan: {}x", SPEEDS[app.anim.speed]), act(More::ActionSpeed)));
    }
    for (k, a) in app.anim.actions.iter().enumerate() {
        out.push(Row::Label(a.name.clone()));
        out.push(two("Tempel di sini", act(More::ActionPaste(k)), "Hapus", act(More::ActionRemove(k))));
    }
    out.push(Row::Section("Driver"));
    out.push(one("+ Driver", act(More::DriverAdd)));
    for (k, d) in o.drivers.iter().enumerate() {
        let source = app.objects.iter().find(|s| s.id == d.source).map_or("?", |s| s.name.as_str());
        out.push(one(format!("{}. Ubah: {}", k + 1, CHANNELS[d.to]), act(More::DriverTo(k))));
        out.push(one(format!("Dari: {source}"), act(More::DriverSource(k))));
        out.push(one(format!("Nilai: {}", CHANNELS[d.from]), act(More::DriverFrom(k))));
        out.push(Row::Value(format!("Kali: {:.2}", d.factor), act(More::DriverFactor(k, 1.0)), act(More::DriverFactor(k, -0.25)), act(More::DriverFactor(k, 0.25))));
        out.push(Row::Value(format!("Tambah: {:.2}", d.offset), act(More::DriverOffset(k, 10.0)), act(More::DriverOffset(k, -0.5)), act(More::DriverOffset(k, 0.5))));
        out.push(one("Hapus driver", act(More::DriverRemove(k))));
    }
}
