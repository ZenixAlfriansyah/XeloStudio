//! Aksi animasi: timeline, easing, shape key, constraint, tulang, weight paint, ekspor video.

use crate::files::{free_file, Pick};
use crate::app::*;
use crate::scene::*;
use crate::studio::Editor;
use std::collections::BTreeSet;
use macroquad::prelude::{get_time, screen_height, vec2, Rect, Vec2};

/// Yang sedang diseret di Graph Editor.
#[derive(Clone, Copy)]
pub enum Grabbed {
    /// Titik key; rentang nilai dibekukan selama diseret.
    Key { low: f32, high: f32 },
    Handle(usize),
    /// Key terpilih di Dope Sheet diseret mendatar; frame tempat jari terakhir.
    Dope { id: u32, at: u32, moved: bool },
}

pub struct Video {
    pub frame: u32,
    pub tracer: Option<Tracer>,
    /// Frame yang sudah dikodekan dan penanda frame utuh.
    pub frames: Vec<(Vec<u8>, bool)>,
    encoder: Encoder,
    pub size: (usize, usize),
    /// Frame sebelum ekspor, dipulihkan setelahnya.
    back: f32,
    /// Pandangan tetap bila adegan tidak punya kamera.
    view: Camera,
    /// Cuplikan motion blur yang sedang dikumpulkan.
    sample: u32,
    sum: Vec<f32>,
}

pub struct Anim {
    pub timeline: Timeline,
    /// Tulang terpilih dan ujung mana (untuk mengedit).
    pub bone: usize,
    pub tail: bool,
    pub pose: bool,
    pub channel: Channel,
    /// (nomor key, sumbu) terpilih di Graph Editor.
    pub key: Option<(usize, usize)>,
    pub grabbed: Option<Grabbed>,
    pub video: Option<Video>,
    pub video_width: usize,
    pub audio: Audio,
    pub monitor: crate::audio::Monitor,
    /// (frame, nomor kamera) pergantian kamera.
    pub cameras: Vec<(u32, u32)>,
    pub seen_frame: f32,
    /// Jumlah bayangan tiap sisi (0 = mati) dan jarak framenya.
    pub onion: u8,
    pub onion_step: u32,
    pub ghosts: crate::animx::Ghosts,
    pub ghost_key: u64,
    pub actions: Vec<Action>,
    pub repeat: u32,
    pub speed: usize,
    /// Dope Sheet tampil menggantikan kurva.
    pub dope: bool,
    /// Key terpilih di Dope Sheet: (nomor objek, frame).
    pub chosen: BTreeSet<(u32, u32)>,
    /// (nomor objek, jarak dari frame pertama, isi)
    pub clipboard: Vec<(u32, u32, KeyBlock)>,
    pub page: usize,
    pub auto: bool,
    /// Di Pose Mode, Move menarik ujung tulang dan induknya mengikuti.
    pub ik: bool,
    pub ik_length: usize,
    /// Keadaan sebelum perubahan, pembanding Auto Keyframe.
    pub base: Option<(f32, Vec<(u32, KeyState)>)>,
}

impl Default for Anim {
    fn default() -> Anim {
        Anim { timeline: Timeline::default(), bone: 0, tail: true, pose: false, channel: Channel::Pos, key: None, grabbed: None, video: None, video_width: 320, audio: Audio::default(), monitor: Default::default(), cameras: Vec::new(), seen_frame: 0.0, onion: 0, onion_step: 5, ghosts: Vec::new(), ghost_key: 0, actions: Vec::new(), repeat: 1, speed: 1, dope: false, chosen: BTreeSet::new(), clipboard: Vec::new(), page: 0, auto: false, ik: false, ik_length: 2, base: None }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum AnimAct {
    Ease(usize),
    Graph,
    Dope,
    AutoKey,
    KeyLook,
    Ik,
    /// Membuat objek target IK untuk tulang terpilih.
    IkTarget,
    IkClear,
    IkLength(i32),
    DopeCopy,
    DopePaste,
    DopeDelete,
    DopeAll,
    DopeShift(i32),
    StepTime(usize, i32),
    AddShape,
    EditShape(usize),
    DoneShape,
    RemoveShape(usize),
    KeyShape(usize),
    StepShape(usize, f32),
    AddConstraint(usize),
    RemoveConstraint(usize),
    CycleTarget(usize),
    StepInfluence(usize, f32),
    StepDistance(usize, f32),
    AddArmature,
    Bind,
    Unbind,
    PoseMode,
    WeightMode,
    StepBone(i32),
    ExtrudeBone,
    RemoveBone,
    ResetPose,
    VideoSize,
    AudioPick,
    AudioClear,
    AudioStart(i32),
    ExportVideo,
    More(crate::animx::More),
}

fn segment_distance(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let t = ((p - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0.0, 1.0);
    p.distance(a.lerp(b, t))
}

/// Tata letak Dope Sheet: tombol di atas, lalu satu baris per objek.
pub struct DopeLayout {
    pub bar: Rect,
    /// Bidang key (nama objek ada di kirinya).
    pub rows: Rect,
    pub row: f32,
    pub count: usize,
}

pub fn dope_layout(view: Rect, u: f32) -> DopeLayout {
    let bar = Rect::new(view.x + 4.0 * u, view.y + 4.0 * u, view.w - 8.0 * u, 22.0 * u);
    let rows = Rect::new(view.x + 92.0 * u, view.y + 54.0 * u, view.w - 104.0 * u, view.h - 70.0 * u);
    let row = 20.0 * u;
    DopeLayout { bar, rows, row, count: ((rows.h / row) as usize).max(1) }
}

/// Tata letak Graph Editor: (tombol kanal, bidang kurva, kotak easing).
pub fn graph_layout(view: Rect, u: f32) -> (Rect, Rect, Rect) {
    let bar = Rect::new(view.x + 44.0 * u, view.y + 4.0 * u, view.w - 48.0 * u, 20.0 * u);
    let side = (view.h - 70.0 * u).min(110.0 * u);
    let plot = Rect::new(view.x + 44.0 * u, view.y + 30.0 * u, view.w - side - 58.0 * u, view.h - 46.0 * u);
    let ease = Rect::new(view.x + view.w - side - 6.0 * u, view.y + 44.0 * u, side, side);
    (bar, plot, ease)
}

impl App {
    pub fn armature_active(&self) -> bool {
        self.active().is_some_and(|o| o.armature.is_some())
    }

    /// Objek armature yang sedang diurus: yang aktif, atau milik mesh aktif.
    pub fn rig(&self) -> Option<usize> {
        let o = self.active()?;
        if o.armature.is_some() {
            return self.selected;
        }
        let id = o.skin.as_ref()?.armature;
        self.objects.iter().position(|a| a.id == id && a.armature.is_some())
    }

    pub fn bone_count(&self) -> usize {
        self.rig().and_then(|i| self.objects[i].armature.as_ref()).map_or(0, |a| a.bones.len())
    }

    /// Sedang mengedit tulang (Edit Mode pada armature).
    pub fn editing_bones(&self) -> bool {
        self.edit && self.armature_active()
    }

    /// Ujung-ujung tulang di dunia, seperti yang tampil.
    pub fn bones_of(&self, i: usize) -> Vec<(V3, V3)> {
        let o = &self.objects[i];
        let Some(a) = &o.armature else { return Vec::new() };
        let local = if self.edit && self.selected == Some(i) { a.bones.iter().map(|b| (b.head, b.tail)).collect() } else { a.posed() };
        let xf = o.xf();
        local.into_iter().map(|(h, t)| (xf.apply(h), xf.apply(t))).collect()
    }

    /// Tulang terdekat dengan sentuhan: (nomor, ujung?, jarak).
    pub fn bone_near(&self, i: usize, at: Vec2, view: Rect) -> Option<(usize, bool, f32)> {
        let screen = |p: V3| self.project(p, view).map(|q| vec2(q.0, q.1));
        let mut best: Option<(usize, bool, f32)> = None;
        for (k, (head, tail)) in self.bones_of(i).into_iter().enumerate() {
            let (Some(a), Some(b)) = (screen(head), screen(tail)) else { continue };
            // Saat mengedit, ujung yang paling dekat jari yang dipilih.
            let (d, end) = if self.edit {
                let (da, db) = (at.distance(a), at.distance(b));
                (da.min(db), db <= da)
            } else {
                (segment_distance(at, a, b), true)
            };
            if d < screen_height() * 0.05 && best.map_or(true, |x| d < x.2) {
                best = Some((k, end, d));
            }
        }
        best
    }

    /// Menerapkan geser/putar pada tulang. `false` bila bukan sedang mengurus tulang.
    pub fn bone_op(&mut self, op: Op) -> bool {
        let posing = self.mode_now() == Mode::Pose;
        if !posing && !self.editing_bones() {
            return false;
        }
        let (Some(i), bone, tail) = (self.selected, self.anim.bone, self.anim.tail) else { return true };
        let xf = self.objects[i].xf();
        let (ik, length) = (self.anim.ik, self.anim.ik_length);
        let Some(a) = &mut self.objects[i].armature else { return true };
        match op {
            Op::Move(d) if posing && ik => {
                if let Some(&(_, end)) = a.posed().get(bone) {
                    a.reach(&xf, bone, xf.apply(end).add(d), length);
                }
            }
            Op::Rotate(axis, angle) if posing => a.turn_bone(&xf, bone, axis, angle),
            Op::Move(d) if posing => a.slide_bone(&xf, bone, d),
            Op::Move(d) => {
                if let Some(b) = a.bones.get(bone) {
                    let to = if tail { b.tail } else { b.head }.add(xf.inverse().linear(d));
                    a.move_joint(bone, tail, to);
                }
            }
            _ => self.message = "Tulang: pakai Move atau Rotate".into(),
        }
        true
    }

    // ---------- Weight paint ----------

    pub fn weight_dab(&mut self, center: V3) {
        let Some(i) = self.selected.filter(|&i| i < self.objects.len() && i < self.shown.len()) else { return };
        let amount = self.brush_power * if self.invert { -0.3 } else { 0.3 };
        let verts = std::mem::take(&mut self.shown[i].verts);
        self.objects[i].paint_weight(&verts, center, self.brush_radius, self.anim.bone, amount);
        self.shown[i].verts = verts;
        self.dirty = true;
    }

    // ---------- Aksi panel ----------

    pub fn anim_act(&mut self, act: AnimAct, view: Rect) {
        match act {
            AnimAct::Graph => {
                if self.editor == Editor::Graph && !self.anim.dope {
                    self.editor = Editor::View;
                } else {
                    self.editor = Editor::Graph;
                    self.anim.dope = false;
                    self.anim.key = None;
                }
                return;
            }
            AnimAct::Dope => {
                if self.editor == Editor::Graph && self.anim.dope {
                    self.editor = Editor::View;
                } else {
                    (self.editor, self.anim.dope, self.anim.page) = (Editor::Graph, true, 0);
                }
                return;
            }
            AnimAct::AutoKey => {
                self.anim.auto = !self.anim.auto;
                self.anim.base = None;
                self.message = if self.anim.auto { "Auto Keyframe aktif: perubahan langsung jadi key" } else { "Auto Keyframe mati" }.into();
                return;
            }
            AnimAct::Ik => {
                self.anim.ik = !self.anim.ik;
                self.message = if self.anim.ik { "IK aktif: pilih tulang ujung, lalu Move" } else { "IK mati" }.into();
                return;
            }
            AnimAct::IkTarget | AnimAct::IkClear => {
                let bone = self.anim.bone;
                let Some(i) = self.rig().filter(|&i| self.objects[i].armature.as_ref().is_some_and(|a| bone < a.bones.len())) else {
                    self.message = "Pilih armature dan tulangnya dulu".into();
                    return;
                };
                self.snapshot();
                if act == AnimAct::IkClear {
                    if let Some(a) = &mut self.objects[i].armature {
                        a.bones[bone].ik = None;
                    }
                    self.message = "Target IK dilepas".into();
                } else {
                    let xf = self.objects[i].xf();
                    let tip = self.objects[i].armature.as_ref().map_or(V3::ZERO, |a| xf.apply(a.posed()[bone].1));
                    let length = self.anim.ik_length;
                    let mut target = Object::new(Shape::Cube);
                    target.id = self.objects.iter().map(|o| o.id).max().unwrap_or(0) + 1;
                    target.name = format!("Target IK {}", target.id);
                    target.pos = tip;
                    target.scale = v3(0.12, 0.12, 0.12);
                    if let Some(a) = &mut self.objects[i].armature {
                        a.bones[bone].ik = Some((target.id, length));
                    }
                    self.objects.push(target);
                    self.message = "Geser kotak Target IK, rantai tulang mengikutinya".into();
                }
                self.dirty = true;
                return;
            }
            AnimAct::IkLength(step) => {
                self.anim.ik_length = (self.anim.ik_length as i32 + step).clamp(1, 8) as usize;
                return;
            }
            AnimAct::KeyLook => {
                let Some(i) = self.selected.filter(|&i| i < self.objects.len()) else {
                    self.message = "Pilih objek dulu".into();
                    return;
                };
                self.snapshot();
                let frame = self.anim_frame();
                self.objects[i].key_look(frame);
                self.message = format!("Key tampilan di frame {frame}");
                return;
            }
            AnimAct::DopeCopy => return self.dope_copy(),
            AnimAct::DopePaste => return self.dope_paste(),
            AnimAct::DopeDelete => return self.dope_delete(),
            AnimAct::DopeShift(by) => {
                self.snapshot();
                return self.dope_shift(by);
            }
            AnimAct::DopeAll => {
                if self.anim.chosen.is_empty() {
                    self.anim.chosen = self.objects.iter().flat_map(|o| o.block_frames().into_iter().map(move |f| (o.id, f))).collect();
                } else {
                    self.anim.chosen.clear();
                }
                return;
            }
            AnimAct::StepTime(which, step) => {
                let t = self.anim.timeline;
                let value = [t.start, t.end, t.fps].get(which).map_or(0, |&v| v as i32 + step);
                self.set_time(which, value.max(0) as u32);
                return;
            }
            AnimAct::VideoSize => {
                self.anim.video_width = match self.anim.video_width {
                    320 => 480,
                    480 => 640,
                    640 => 1280,
                    _ => 320,
                };
                return;
            }
            AnimAct::AudioPick => return self.pick_file(Pick::Audio),
            AnimAct::AudioClear => {
                self.anim.audio = Audio::default();
                self.dirty = true;
                return;
            }
            AnimAct::AudioStart(step) => {
                self.anim.audio.start = (self.anim.audio.start + step as f32).clamp(0.0, 3600.0);
                self.dirty = true;
                return;
            }
            AnimAct::ExportVideo => return self.start_video(view),
            AnimAct::More(m) => return self.more_act(m),
            AnimAct::AddArmature => {
                self.set_mode(Mode::Object);
                self.add(Shape2::Armature);
                self.tab = Tab::Anim;
                return;
            }
            _ => {}
        }
        let Some(i) = self.selected.filter(|&i| i < self.objects.len()) else {
            self.message = "Pilih objek dulu".into();
            return;
        };
        match act {
            AnimAct::Ease(n) => self.set_easing(EASES[n].1),
            AnimAct::AddShape | AnimAct::EditShape(_) => {
                let o = &self.objects[i];
                if !o.is_mesh() || o.curve.is_some() || o.text.is_some() {
                    self.message = "Shape key hanya untuk mesh".into();
                    return;
                }
                self.snapshot();
                self.set_mode(Mode::Object);
                if let AnimAct::EditShape(k) = act {
                    self.toggle_edit();
                    self.tab = Tab::Anim;
                    self.objects[i].edit_shape(k);
                    self.message = "Ubah bentuknya, lalu ketuk Selesai".into();
                } else {
                    self.objects[i].add_shape();
                }
            }
            AnimAct::DoneShape => {
                self.set_mode(Mode::Object);
                self.objects[i].finish_shape();
                self.tab = Tab::Anim;
                self.dirty = true;
            }
            AnimAct::RemoveShape(k) => {
                self.snapshot();
                self.objects[i].remove_shape(k);
                self.anim.channel = Channel::Pos;
                self.anim.key = None;
            }
            AnimAct::KeyShape(k) => {
                self.snapshot();
                let frame = self.anim_frame();
                if let Some(s) = self.objects[i].shapes.get_mut(k) {
                    put_key(&mut s.keys, frame, s.value);
                    self.message = format!("Key shape di frame {frame}");
                }
            }
            AnimAct::StepShape(k, step) => {
                self.snapshot();
                if let Some(s) = self.objects[i].shapes.get_mut(k) {
                    s.value = (((s.value + step) * 100.0).round() / 100.0).clamp(-1.0, 2.0);
                }
            }
            AnimAct::AddConstraint(n) => {
                let id = self.objects[i].id;
                let kind = CONSTRAINTS[n].1;
                let path = kind == ConstraintKind::FollowPath;
                // Target awal: objek terpilih lain, atau objek lain mana pun.
                let fits = |j: &usize| *j != i && (!path || self.objects[*j].curve.is_some());
                let other = self.picked.iter().copied().chain(0..self.objects.len()).find(fits);
                let Some(j) = other else {
                    self.message = if path { "Tambahkan kurva dulu (Add > Curve) sebagai jalur" } else { "Constraint butuh objek kedua sebagai target" }.into();
                    return;
                };
                self.snapshot();
                let target = self.objects[j].id;
                if target != id {
                    let t = self.anim.timeline;
                    let distance = if path { (t.end - t.start) as f32 } else { 3.0 };
                    self.objects[i].constraints.push(Constraint { kind, target, influence: 1.0, distance, start: t.start, face: path });
                }
            }
            AnimAct::RemoveConstraint(k) => {
                if k < self.objects[i].constraints.len() {
                    self.snapshot();
                    self.objects[i].constraints.remove(k);
                }
            }
            AnimAct::CycleTarget(k) => {
                let path = self.objects[i].constraints.get(k).is_some_and(|c| c.kind == ConstraintKind::FollowPath);
                let ids: Vec<u32> = self.objects.iter().enumerate().filter(|&(j, o)| j != i && (!path || o.curve.is_some())).map(|(_, o)| o.id).collect();
                self.snapshot();
                if let Some(c) = self.objects[i].constraints.get_mut(k) {
                    let next = ids.iter().position(|&x| x == c.target).map_or(0, |p| (p + 1) % ids.len().max(1));
                    c.target = ids.get(next).copied().unwrap_or(c.target);
                }
            }
            AnimAct::StepInfluence(k, step) => {
                self.snapshot();
                if let Some(c) = self.objects[i].constraints.get_mut(k) {
                    c.influence = (((c.influence + step) * 100.0).round() / 100.0).clamp(0.0, 1.0);
                }
            }
            AnimAct::StepDistance(k, step) => {
                self.snapshot();
                if let Some(c) = self.objects[i].constraints.get_mut(k) {
                    c.distance = (c.distance + step).max(0.0);
                }
            }
            AnimAct::Bind => self.bind(i),
            AnimAct::Unbind => {
                self.snapshot();
                self.set_mode(Mode::Object);
                self.objects[i].skin = None;
            }
            AnimAct::PoseMode => self.set_mode(Mode::Pose),
            AnimAct::WeightMode => self.set_mode(Mode::Weight),
            AnimAct::StepBone(step) => {
                let n = self.bone_count().max(1) as i32;
                self.anim.bone = (self.anim.bone as i32 + step).rem_euclid(n) as usize;
                self.anim.key = None;
            }
            AnimAct::ExtrudeBone => {
                if !self.editing_bones() {
                    self.message = "Masuk Edit Mode armature dulu".into();
                    return;
                }
                self.snapshot();
                let from = self.anim.bone;
                if let Some(k) = self.objects[i].armature.as_mut().and_then(|a| a.extrude(from)) {
                    self.anim.bone = k;
                    self.anim.tail = true;
                    self.message = "Tulang baru: geser ujungnya dengan Move".into();
                }
            }
            AnimAct::RemoveBone => {
                if !self.editing_bones() {
                    self.message = "Masuk Edit Mode armature dulu".into();
                    return;
                }
                self.snapshot();
                let bone = self.anim.bone;
                let id = self.objects[i].id;
                if self.objects[i].armature.as_mut().is_some_and(|a| a.remove(bone)) {
                    // Bobot mesh yang terikat ikut disesuaikan.
                    for o in &mut self.objects {
                        if let Some(s) = o.skin.as_mut().filter(|s| s.armature == id && bone < s.weights.len()) {
                            s.weights.remove(bone);
                        }
                    }
                    self.anim.bone = 0;
                } else {
                    self.message = "Tulang terakhir tidak bisa dihapus".into();
                }
            }
            AnimAct::ResetPose => {
                if let Some(r) = self.rig() {
                    self.snapshot();
                    for b in self.objects[r].armature.iter_mut().flat_map(|a| a.bones.iter_mut()) {
                        (b.rot, b.loc) = (V3::ZERO, V3::ZERO);
                    }
                }
            }
            _ => {}
        }
    }

    fn bind(&mut self, i: usize) {
        let o = &self.objects[i];
        if !o.is_mesh() || o.curve.is_some() || o.text.is_some() {
            self.message = "Hanya mesh yang bisa diikat".into();
            return;
        }
        let usable = |j: &usize| self.objects[*j].armature.is_some();
        let Some(j) = self.picked.iter().copied().find(usable).or_else(|| (0..self.objects.len()).find(usable)) else {
            self.message = "Tambahkan Armature dulu (Add)".into();
            return;
        };
        self.snapshot();
        let arm = self.objects[j].clone();
        self.objects[i].auto_weights(&arm);
        self.message = format!("Terikat ke {} (bobot otomatis)", arm.name);
    }

    pub fn anim_frame(&self) -> u32 {
        self.frame.round().max(0.0) as u32
    }

    /// 0 = mulai, 1 = akhir, 2 = FPS, 3 = frame sekarang.
    pub fn set_time(&mut self, which: usize, value: u32) {
        let mut t = self.anim.timeline;
        match which {
            0 => t.start = value,
            1 => t.end = value,
            2 => t.fps = value,
            _ => return self.set_frame(value as f32),
        }
        self.anim.timeline = t.fixed();
        self.frame = self.frame.clamp(self.anim.timeline.start as f32, self.anim.timeline.end as f32);
        self.dirty = true;
    }

    /// Easing untuk key terpilih di grafik, atau key pada/sebelum frame sekarang.
    fn set_easing(&mut self, ease: Ease) {
        if let (Editor::Graph, Some((k, _)), Some(i)) = (self.editor, self.anim.key, self.selected) {
            self.snapshot();
            self.objects[i].set_ease(self.anim.channel, k, ease);
        } else {
            let frame = self.anim_frame();
            let mut found = false;
            self.snapshot();
            for &i in &self.picked {
                let o = &mut self.objects[i];
                if let Some(k) = o.look_keys.iter_mut().rev().find(|k| k.0 <= frame) {
                    k.2 = ease;
                    found = true;
                }
                let mut channels = vec![Channel::Pos];
                channels.extend((0..o.shapes.len()).map(Channel::Shape));
                channels.extend((0..o.armature.as_ref().map_or(0, |a| a.bones.len())).map(Channel::BoneRot));
                for c in channels {
                    if let Some(k) = o.track(c).iter().rposition(|k| k.0 <= frame) {
                        o.set_ease(c, k, ease);
                        found = true;
                    }
                }
            }
            if !found {
                self.message = "Belum ada key sebelum frame ini".into();
                return;
            }
        }
        let name = EASES.iter().find(|e| e.1 == ease).map_or("Bezier", |e| e.0);
        self.message = format!("Easing: {name}");
        self.set_frame(self.frame);
    }

    // ---------- Graph Editor ----------

    /// Rentang nilai yang ditampilkan.
    pub fn graph_range(&self) -> (f32, f32) {
        if let Some(Grabbed::Key { low, high }) = self.anim.grabbed {
            return (low, high);
        }
        let track = self.active().map_or(Vec::new(), |o| o.track(self.anim.channel));
        let k = self.graph_unit();
        let values = track.iter().flat_map(|key| key.1.iter().map(move |v| v * k));
        let (mut low, mut high) = values.fold((0.0f32, 0.0f32), |a, v| (a.0.min(v), a.1.max(v)));
        let pad = ((high - low) * 0.15).max(if k > 1.0 { 15.0 } else { 0.5 });
        low -= pad;
        high += pad;
        (low, high)
    }

    /// Rotasi ditampilkan dalam derajat.
    pub fn graph_unit(&self) -> f32 {
        if matches!(self.anim.channel, Channel::Rot | Channel::BoneRot(_)) {
            180.0 / std::f32::consts::PI
        } else {
            1.0
        }
    }

    pub fn graph_point(&self, plot: Rect, range: (f32, f32), frame: f32, value: f32) -> Vec2 {
        let t = self.anim.timeline;
        vec2(plot.x + (frame - t.start as f32) / (t.end - t.start) as f32 * plot.w, plot.y + (range.1 - value) / (range.1 - range.0) * plot.h)
    }

    /// Sentuhan awal di Graph Editor: pegang pegangan easing atau titik key.
    pub fn graph_press(&mut self, at: Vec2, view: Rect, u: f32) {
        self.anim.grabbed = None;
        if self.anim.dope {
            if let Some((i, Some(frame))) = self.dope_hit(at, view, u) {
                self.anim.grabbed = Some(Grabbed::Dope { id: self.objects[i].id, at: frame, moved: false });
            }
            return;
        }
        let (_, plot, ease_box) = graph_layout(view, u);
        let Some(o) = self.active() else { return };
        let track = o.track(self.anim.channel);
        if let Some((k, _)) = self.anim.key.filter(|k| k.0 + 1 < track.len()) {
            let handles = handle_points(track[k].2);
            let near = (0..2).map(|h| (h, ease_point(ease_box, handles[h]).distance(at))).min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((h, _)) = near.filter(|n| n.1 < 16.0 * u) {
                self.snapshot();
                self.anim.grabbed = Some(Grabbed::Handle(h));
                return;
            }
        }
        let range = self.graph_range();
        let unit = self.graph_unit();
        let mut best: Option<(f32, usize, usize)> = None;
        for (k, key) in track.iter().enumerate() {
            for (axis, v) in key.1.iter().enumerate() {
                let d = self.graph_point(plot, range, key.0 as f32, v * unit).distance(at);
                if d < 14.0 * u && best.map_or(true, |b| d < b.0) {
                    best = Some((d, k, axis));
                }
            }
        }
        if let Some((_, k, axis)) = best {
            self.anim.key = Some((k, axis));
            self.anim.grabbed = Some(Grabbed::Key { low: range.0, high: range.1 });
            self.set_frame(track[k].0 as f32);
        }
    }

    pub fn graph_drag(&mut self, at: Vec2, view: Rect, u: f32, first: bool) {
        if let Some(Grabbed::Dope { id, at: from, moved }) = self.anim.grabbed {
            self.dope_drag(at, view, u, (id, from), moved);
            return;
        }
        let (_, plot, ease_box) = graph_layout(view, u);
        let (Some(i), Some((k, axis)), Some(grabbed)) = (self.selected, self.anim.key, self.anim.grabbed) else { return };
        let channel = self.anim.channel;
        match grabbed {
            Grabbed::Dope { .. } => {}
            Grabbed::Handle(h) => {
                let Some(key) = self.objects[i].track(channel).get(k).cloned() else { return };
                let mut p = handle_points(key.2);
                p[h] = [((at.x - ease_box.x) / ease_box.w).clamp(0.0, 1.0), (1.5 - (at.y - ease_box.y) / ease_box.h * 2.0).clamp(-0.5, 1.5)];
                self.objects[i].set_ease(channel, k, Ease::Bezier([p[0][0], p[0][1], p[1][0], p[1][1]]));
                self.set_frame(self.frame);
            }
            Grabbed::Key { low, high } => {
                if first {
                    self.snapshot();
                }
                let t = self.anim.timeline;
                let frame = (t.start as f32 + (at.x - plot.x) / plot.w * (t.end - t.start) as f32).round().clamp(t.start as f32, t.end as f32);
                let value = (high - (at.y - plot.y).clamp(0.0, plot.h) / plot.h * (high - low)) / self.graph_unit();
                self.objects[i].edit_key(channel, k, frame as u32, axis, value);
                if let Some(key) = self.objects[i].track(channel).get(k) {
                    self.set_frame(key.0 as f32);
                }
            }
        }
        self.dirty = true;
    }

    // ---------- Dope Sheet ----------

    /// Objek yang punya key, sebagai nomor urut.
    pub fn dope_objects(&self) -> Vec<usize> {
        (0..self.objects.len()).filter(|&i| !self.objects[i].block_frames().is_empty()).collect()
    }

    /// (objek, frame key yang disentuh). Frame `None` berarti kolom nama.
    pub fn dope_hit(&self, at: Vec2, view: Rect, u: f32) -> Option<(usize, Option<u32>)> {
        let layout = dope_layout(view, u);
        let rows = self.dope_objects();
        let row = ((at.y - layout.rows.y) / layout.row).floor();
        if row < 0.0 || row as usize >= layout.count || at.y > layout.rows.y + layout.rows.h {
            return None;
        }
        let i = *rows.get(self.anim.page * layout.count + row as usize)?;
        if at.x < layout.rows.x - 6.0 * u {
            return Some((i, None));
        }
        let t = self.anim.timeline;
        let x = |f: u32| layout.rows.x + (f as f32 - t.start as f32) / (t.end - t.start) as f32 * layout.rows.w;
        let near = self.objects[i].block_frames().into_iter().filter(|f| (t.start..=t.end).contains(f));
        let best = near.map(|f| (f, (x(f) - at.x).abs())).min_by(|a, b| a.1.total_cmp(&b.1))?;
        (best.1 < 10.0 * u).then_some((i, Some(best.0)))
    }

    /// Ketukan: pilih atau lepas satu key; ketukan pada nama memilih semua key objek itu.
    pub fn dope_tap(&mut self, at: Vec2, view: Rect, u: f32) {
        let Some((i, hit)) = self.dope_hit(at, view, u) else { return };
        let id = self.objects[i].id;
        match hit {
            Some(f) => {
                if !self.anim.chosen.remove(&(id, f)) {
                    self.anim.chosen.insert((id, f));
                    self.set_frame(f as f32);
                }
            }
            None => {
                self.select_only(Some(i));
                let all: Vec<(u32, u32)> = self.objects[i].block_frames().into_iter().map(|f| (id, f)).collect();
                if all.iter().all(|k| self.anim.chosen.contains(k)) {
                    all.iter().for_each(|k| {
                        self.anim.chosen.remove(k);
                    });
                } else {
                    self.anim.chosen.extend(all);
                }
            }
        }
    }

    fn dope_drag(&mut self, at: Vec2, view: Rect, u: f32, (id, from): (u32, u32), moved: bool) {
        let layout = dope_layout(view, u);
        let t = self.anim.timeline;
        let to = (t.start as f32 + (at.x - layout.rows.x) / layout.rows.w * (t.end - t.start) as f32).round().clamp(t.start as f32, t.end as f32) as u32;
        // Menyeret key yang belum terpilih: hanya key itu yang ikut.
        if !moved && !self.anim.chosen.contains(&(id, from)) {
            self.anim.chosen = BTreeSet::from([(id, from)]);
        }
        if to == from {
            return;
        }
        if !moved {
            self.snapshot();
        }
        let before = self.anim.chosen.iter().map(|k| k.1).min();
        self.dope_shift(to as i32 - from as i32);
        let by = self.anim.chosen.iter().map(|k| k.1).min().zip(before).map_or(0, |(a, b)| a as i32 - b as i32);
        self.anim.grabbed = Some(Grabbed::Dope { id, at: (from as i32 + by).max(0) as u32, moved: true });
    }

    /// Frame terpilih per objek; key yang sudah tidak ada dibuang dari pilihan.
    fn dope_groups(&mut self) -> Vec<(usize, BTreeSet<u32>)> {
        let mut out = Vec::new();
        for (i, o) in self.objects.iter().enumerate() {
            let have = o.block_frames();
            let frames: BTreeSet<u32> = self.anim.chosen.iter().filter(|k| k.0 == o.id && have.contains(&k.1)).map(|k| k.1).collect();
            if !frames.is_empty() {
                out.push((i, frames));
            }
        }
        out
    }

    /// Geser semua key terpilih, dibatasi rentang timeline.
    pub fn dope_shift(&mut self, by: i32) {
        let groups = self.dope_groups();
        let t = self.anim.timeline;
        let frames = groups.iter().flat_map(|g| g.1.iter().map(|&f| f as i32));
        let (Some(low), Some(high)) = (frames.clone().min(), frames.max()) else {
            self.message = "Pilih key dulu".into();
            return;
        };
        let by = by.clamp((t.start as i32 - low).min(0), (t.end as i32 - high).max(0));
        self.anim.chosen.clear();
        for (i, frames) in groups {
            self.objects[i].shift_blocks(&frames, by);
            let id = self.objects[i].id;
            self.anim.chosen.extend(frames.iter().map(|&f| (id, (f as i32 + by) as u32)));
        }
        self.set_frame(self.frame);
        self.dirty = true;
    }

    fn dope_copy(&mut self) {
        let groups = self.dope_groups();
        let Some(first) = groups.iter().filter_map(|g| g.1.first().copied()).min() else {
            self.message = "Pilih key dulu".into();
            return;
        };
        self.anim.clipboard = groups.iter().flat_map(|(i, frames)| frames.iter().filter_map(|&f| self.objects[*i].copy_block(f).map(|b| (self.objects[*i].id, f - first, b)))).collect();
        self.message = format!("{} key disalin", self.anim.clipboard.len());
    }

    /// Menempel mulai frame sekarang. Salinan dari satu objek masuk ke objek aktif.
    fn dope_paste(&mut self) {
        if self.anim.clipboard.is_empty() {
            self.message = "Belum ada key yang disalin".into();
            return;
        }
        let clipboard = self.anim.clipboard.clone();
        let single = clipboard.iter().all(|c| c.0 == clipboard[0].0);
        let active = self.selected.filter(|_| single);
        let start = self.anim_frame();
        self.snapshot();
        self.anim.chosen.clear();
        for (id, offset, block) in &clipboard {
            let Some(i) = active.or_else(|| self.objects.iter().position(|o| o.id == *id)) else { continue };
            let Some(o) = self.objects.get_mut(i) else { continue };
            o.put_block(start + offset, block);
            if o.block_frames().contains(&(start + offset)) {
                self.anim.chosen.insert((o.id, start + offset));
            }
        }
        let outside = self.anim.chosen.iter().any(|k| k.1 > self.anim.timeline.end);
        let note = if outside { " (sebagian melewati End)" } else { "" };
        self.message = format!("{} key ditempel di frame {start}{note}", self.anim.chosen.len());
        self.set_frame(self.frame);
    }

    fn dope_delete(&mut self) {
        let groups = self.dope_groups();
        if groups.is_empty() {
            self.message = "Pilih key dulu".into();
            return;
        }
        self.snapshot();
        for (i, frames) in groups {
            frames.iter().for_each(|&f| self.objects[i].remove_block(f));
        }
        self.anim.chosen.clear();
        self.set_frame(self.frame);
    }

    // ---------- Auto Keyframe ----------

    /// Dipanggil tiap frame layar saat tidak ada jari yang menempel.
    pub fn auto_key(&mut self) {
        if !self.anim.auto || self.playing || self.anim.video.is_some() {
            self.anim.base = None;
            return;
        }
        if let Some((frame, base)) = self.anim.base.take().filter(|b| b.0 == self.frame) {
            let at = frame.round().max(0.0) as u32;
            let mut keyed = false;
            for o in &mut self.objects {
                if let Some((_, state)) = base.iter().find(|b| b.0 == o.id) {
                    keyed |= o.auto_key(state, at);
                }
            }
            if keyed {
                self.dirty = true;
                self.message = format!("Auto key di frame {at}");
            }
        }
        self.anim.base = Some((self.frame, self.objects.iter().map(|o| (o.id, o.key_state())).collect()));
    }

    // ---------- Audio ----------

    pub fn set_audio(&mut self, path: String) {
        let name = file_name(&path);
        self.message = match load_song(&path) {
            Some(song) => {
                self.anim.audio = Audio { name: Some(path), start: 0.0 };
                self.dirty = true;
                format!("Audio: {name} ({:.0} detik)", song.seconds())
            }
            None => format!("{name} bukan MP3 yang bisa dibaca"),
        };
    }

    /// Menyamakan lagu dengan timeline.
    pub fn audio_sync(&mut self, waiting: bool, dt: f32) {
        let t = self.anim.timeline;
        let at = self.anim.audio.start + (self.frame - t.start as f32).max(0.0) / t.fps as f32;
        let path = self.anim.audio.name.as_deref().filter(|_| self.anim.video.is_none());
        self.anim.monitor.follow(path, at, self.frame, self.playing && !waiting, dt);
    }

    // ---------- Ekspor video ----------

    fn start_video(&mut self, view: Rect) {
        self.set_mode(Mode::Object);
        self.render = None;
        self.playing = false;
        let w = self.anim.video_width;
        let h = ((w as f32 * view.h / view.w) as usize / 2 * 2).max(2);
        self.anim.video = Some(Video { frame: self.anim.timeline.start, tracer: None, frames: Vec::new(), encoder: Encoder::new(w, h), size: (w, h), back: self.frame, view: self.cam, sample: 0, sum: Vec::new() });
    }

    /// Merender sebagian video; dipanggil tiap frame layar selama ekspor.
    pub fn video_tick(&mut self) {
        let Some(mut video) = self.anim.video.take() else { return };
        let samples = (self.backdrop.blur as u32).max(1);
        if video.tracer.is_none() {
            // Motion blur: beberapa saat di sekitar frame (rana terbuka setengah frame).
            let shift = if samples > 1 { ((video.sample as f32 + 0.5) / samples as f32 - 0.5) * 0.5 } else { 0.0 };
            self.set_frame(video.frame as f32 + shift);
            // Simulasi dihitung penuh sampai frame ini.
            self.sim_sync(f64::MAX);
            self.refresh();
            let from = self.shot_camera(video.frame).map_or(video.view, camera_view);
            let mut tracer = Tracer::new(&self.shown, from, video.size.0, video.size.1);
            tracer.backdrop = self.backdrop;
            video.tracer = Some(tracer);
        }
        let Some(tracer) = &mut video.tracer else { return };
        let began = get_time();
        while tracer.row < tracer.height && get_time() - began < 0.08 {
            tracer.render_row();
        }
        if tracer.row >= tracer.height {
            let mut pixels = self.composed(tracer);
            video.tracer = None;
            if samples > 1 {
                video.sum.resize(pixels.len(), 0.0);
                for (s, &p) in video.sum.iter_mut().zip(&pixels) {
                    *s += p as f32;
                }
                video.sample += 1;
                if video.sample < samples {
                    self.anim.video = Some(video);
                    return;
                }
                for (p, s) in pixels.iter_mut().zip(&video.sum) {
                    *p = (s / samples as f32).round() as u8;
                }
                video.sum.clear();
                video.sample = 0;
            }
            video.frames.push(video.encoder.frame(&pixels, video.size.0));
            if video.frame >= self.anim.timeline.end {
                self.finish_video(video, true);
                return;
            }
            video.frame += 1;
        }
        self.anim.video = Some(video);
    }

    /// Menulis berkas MP4 (atau membatalkan) lalu memulihkan frame.
    pub fn finish_video(&mut self, video: Video, keep: bool) {
        if keep && !video.frames.is_empty() {
            let (path, name) = free_file("video", "mp4");
            let fps = self.anim.timeline.fps;
            let audio = &self.anim.audio;
            let song = audio.name.as_deref().and_then(load_song);
            let lost = audio.name.is_some() && song.is_none();
            let sound = song.as_ref().map(|s| (s, s.cut(audio.start, video.frames.len() as f32 / fps as f32)));
            let (sps, pps) = (video.encoder.sps(), video.encoder.pps());
            let movie = Movie { width: video.encoder.width, height: video.encoder.height, fps, sps: &sps, pps: &pps, frames: &video.frames };
            self.message = match std::fs::write(path, mp4(&movie, sound)) {
                Ok(()) if lost => format!("Video: Xelo/{name} (tanpa audio: MP3 tidak terbaca)"),
                Ok(()) => format!("Video: Xelo/{name}"),
                Err(_) => "Gagal menyimpan video".into(),
            };
        } else {
            self.message = "Ekspor video dibatalkan".into();
        }
        self.set_frame(video.back);
    }
}

fn load_song(name: &str) -> Option<Mp3> {
    std::fs::read(name).ok().and_then(|d| Mp3::parse(&d))
}

pub fn file_name(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).into()
}

/// Lagu untuk video: jalur berkas dan detik mulainya.
#[derive(Default)]
pub struct Audio {
    pub name: Option<String>,
    pub start: f32,
}

impl Audio {
    pub fn save(&self) -> String {
        self.name.as_ref().map_or(String::new(), |n| format!("au {} {n}\n", self.start))
    }

    pub fn load(text: &str) -> Audio {
        text.lines()
            .find_map(|l| l.strip_prefix("au ")?.split_once(' '))
            .map_or_else(Audio::default, |(start, name)| Audio { name: Some(name.into()), start: start.parse().unwrap_or(0.0) })
    }
}

/// Titik pegangan bezier; easing lain ditampilkan sebagai garis lurus.
pub fn handle_points(ease: Ease) -> [[f32; 2]; 2] {
    match ease {
        Ease::Bezier([a, b, c, d]) => [[a, b], [c, d]],
        _ => [[1.0 / 3.0, 1.0 / 3.0], [2.0 / 3.0, 2.0 / 3.0]],
    }
}

/// Posisi di kotak easing; sumbu tegak mencakup -0.5 sampai 1.5.
pub fn ease_point(r: Rect, p: [f32; 2]) -> Vec2 {
    vec2(r.x + p[0] * r.w, r.y + (1.5 - p[1]) / 2.0 * r.h)
}
