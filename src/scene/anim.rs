//! Easing keyframe, shape key, constraint, dan pengaturan timeline.

use super::*;

/// Cara bergerak dari satu key ke key berikutnya.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ease {
    Constant,
    Linear,
    /// Kurva bezier (x1, y1, x2, y2) pada kotak 0..1, seperti cubic-bezier.
    Bezier([f32; 4]),
    Bounce,
    Elastic,
}

pub const EASES: [(&str, Ease); 8] = [
    ("Constant", Ease::Constant),
    ("Linear", Ease::Linear),
    ("Ease In-Out", Ease::Bezier([0.42, 0.0, 0.58, 1.0])),
    ("Ease In", Ease::Bezier([0.42, 0.0, 1.0, 1.0])),
    ("Ease Out", Ease::Bezier([0.0, 0.0, 0.58, 1.0])),
    ("Back", Ease::Bezier([0.34, -0.4, 0.66, 1.4])),
    ("Bounce", Ease::Bounce),
    ("Elastic", Ease::Elastic),
];

/// Easing bawaan untuk key baru.
pub const SMOOTH: Ease = Ease::Bezier([0.42, 0.0, 0.58, 1.0]);

impl Ease {
    /// Porsi perubahan nilai pada porsi waktu `t` (0..1).
    pub fn at(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Ease::Constant => {
                if t >= 1.0 {
                    1.0
                } else {
                    0.0
                }
            }
            Ease::Linear => t,
            Ease::Bezier([x1, y1, x2, y2]) => {
                let curve = |a: f32, b: f32, s: f32| 3.0 * (1.0 - s) * (1.0 - s) * s * a + 3.0 * (1.0 - s) * s * s * b + s * s * s;
                // x(s) selalu naik, jadi cukup dibelah dua.
                let (mut lo, mut hi) = (0.0, 1.0);
                for _ in 0..24 {
                    let mid = (lo + hi) * 0.5;
                    if curve(x1.clamp(0.0, 1.0), x2.clamp(0.0, 1.0), mid) < t {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                curve(y1, y2, (lo + hi) * 0.5)
            }
            Ease::Bounce => {
                let (n, d) = (7.5625, 2.75);
                let (t, base) = if t < 1.0 / d {
                    (t, 0.0)
                } else if t < 2.0 / d {
                    (t - 1.5 / d, 0.75)
                } else if t < 2.5 / d {
                    (t - 2.25 / d, 0.9375)
                } else {
                    (t - 2.625 / d, 0.984375)
                };
                n * t * t + base
            }
            Ease::Elastic => {
                if t <= 0.0 || t >= 1.0 {
                    t
                } else {
                    2f32.powf(-10.0 * t) * ((t * 10.0 - 0.75) * std::f32::consts::TAU / 3.0).sin() + 1.0
                }
            }
        }
    }

    pub fn save(self) -> String {
        match self {
            Ease::Constant => "0 0 0 0 0".into(),
            Ease::Linear => "1 0 0 0 0".into(),
            Ease::Bezier([a, b, c, d]) => format!("2 {a} {b} {c} {d}"),
            Ease::Bounce => "3 0 0 0 0".into(),
            Ease::Elastic => "4 0 0 0 0".into(),
        }
    }

    pub fn load(v: &[f32]) -> Option<Ease> {
        Some(match (*v.first()? as u8, v.get(1..5)?) {
            (0, _) => Ease::Constant,
            (1, _) => Ease::Linear,
            (2, p) => Ease::Bezier([p[0], p[1], p[2], p[3]]),
            (3, _) => Ease::Bounce,
            _ => Ease::Elastic,
        })
    }
}

/// Key sebelum dan sesudah `frame`, serta porsi perpindahannya (sudah diberi easing).
pub fn segment(frames: impl Iterator<Item = (u32, Ease)> + Clone, frame: f32) -> Option<(usize, usize, f32)> {
    let mut before: Option<(usize, u32, Ease)> = None;
    for (i, (f, ease)) in frames.enumerate() {
        if f as f32 >= frame {
            return Some(match before {
                Some((a, fa, e)) if f > fa => (a, i, e.at((frame - fa as f32) / (f - fa) as f32)),
                _ => (i, i, 0.0),
            });
        }
        before = Some((i, f, ease));
    }
    before.map(|(i, ..)| (i, i, 0.0))
}

/// Menambah atau mengganti key; easing lama dipertahankan.
pub fn put_key<T>(keys: &mut Vec<(u32, T, Ease)>, frame: u32, value: T) {
    match keys.binary_search_by_key(&frame, |k| k.0) {
        Ok(i) => keys[i].1 = value,
        Err(i) => keys.insert(i, (frame, value, SMOOTH)),
    }
}

#[derive(Clone)]
pub struct ShapeKey {
    pub name: String,
    /// Posisi seluruh titik pada bentuk ini.
    pub verts: Vec<V3>,
    pub value: f32,
    pub keys: Vec<(u32, f32, Ease)>,
}

impl Object {
    /// Titik dasar ditambah semua shape key menurut nilainya.
    pub fn blended(&self) -> Vec<V3> {
        let mut out = self.verts.clone();
        if self.editing_shape.is_some() {
            return out;
        }
        for s in self.shapes.iter().filter(|s| s.value != 0.0 && s.verts.len() == self.verts.len()) {
            for (i, p) in out.iter_mut().enumerate() {
                *p = p.add(s.verts[i].sub(self.verts[i]).mul(s.value));
            }
        }
        out
    }

    pub fn add_shape(&mut self) {
        self.finish_shape();
        let verts = self.blended();
        let name = format!("Key {}", self.shapes.len() + 1);
        self.shapes.push(ShapeKey { name, verts, value: 1.0, keys: Vec::new() });
    }

    /// Selama diedit, `verts` berisi bentuk itu dan bentuk dasarnya disimpan di shape.
    pub fn edit_shape(&mut self, k: usize) {
        self.finish_shape();
        if self.shapes.get(k).is_some_and(|s| s.verts.len() == self.verts.len()) {
            std::mem::swap(&mut self.verts, &mut self.shapes[k].verts);
            self.editing_shape = Some(k);
        }
    }

    pub fn finish_shape(&mut self) {
        let Some(k) = self.editing_shape.take() else { return };
        match self.shapes.get_mut(k) {
            Some(s) if s.verts.len() == self.verts.len() => std::mem::swap(&mut self.verts, &mut s.verts),
            // Susunan titik berubah saat diedit: shape lama tidak berlaku lagi.
            _ => self.shapes.clear(),
        }
    }

    pub fn remove_shape(&mut self, k: usize) {
        self.finish_shape();
        if k < self.shapes.len() {
            self.shapes.remove(k);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum ConstraintKind {
    CopyLocation,
    CopyRotation,
    CopyScale,
    /// Sumbu -Z objek menghadap target (cocok untuk kamera dan lampu).
    TrackTo,
    /// Jarak ke target tidak boleh lebih dari nilai ini.
    LimitDistance,
    /// Tidak boleh turun di bawah tinggi target.
    Floor,
    /// Berjalan sepanjang kurva target.
    FollowPath,
}

pub const CONSTRAINTS: [(&str, ConstraintKind); 7] = [
    ("Copy Location", ConstraintKind::CopyLocation),
    ("Copy Rotation", ConstraintKind::CopyRotation),
    ("Copy Scale", ConstraintKind::CopyScale),
    ("Track To", ConstraintKind::TrackTo),
    ("Limit Distance", ConstraintKind::LimitDistance),
    ("Floor", ConstraintKind::Floor),
    ("Follow Path", ConstraintKind::FollowPath),
];

#[derive(Clone, Copy, PartialEq)]
pub struct Constraint {
    pub kind: ConstraintKind,
    pub target: u32,
    pub influence: f32,
    pub distance: f32,
    /// Follow Path: frame mulai dan apakah menghadap arah jalan.
    pub start: u32,
    pub face: bool,
}

fn mix_angle(a: f32, b: f32, t: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    a + ((b - a + PI).rem_euclid(TAU) - PI) * t
}

fn mix(a: V3, b: V3, t: f32) -> V3 {
    a.add(b.sub(a).mul(t))
}

/// Mengubah `parent_xf` supaya `xf()` memenuhi semua constraint.
pub fn apply_constraints(objects: &mut [Object]) {
    for i in 0..objects.len() {
        for k in 0..objects[i].constraints.len() {
            let c = objects[i].constraints[k];
            let Some(target) = objects.iter().find(|t| t.id == c.target && t.id != objects[i].id).map(|t| t.xf()) else { continue };
            let (mut pos, mut rot, mut scale) = objects[i].xf().decompose();
            let (tp, tr, ts) = target.decompose();
            let w = c.influence.clamp(0.0, 1.0);
            let turn = |a: V3, b: V3| v3(mix_angle(a.x, b.x, w), mix_angle(a.y, b.y, w), mix_angle(a.z, b.z, w));
            match c.kind {
                ConstraintKind::CopyLocation => pos = mix(pos, tp, w),
                ConstraintKind::CopyRotation => rot = turn(rot, tr),
                ConstraintKind::CopyScale => scale = mix(scale, ts, w),
                ConstraintKind::TrackTo => {
                    let f = tp.sub(pos).norm();
                    if f.len() > 0.5 {
                        rot = turn(rot, v3(f.y.clamp(-1.0, 1.0).asin(), (-f.x).atan2(-f.z), 0.0));
                    }
                }
                ConstraintKind::LimitDistance => {
                    let away = pos.sub(tp);
                    if away.len() > c.distance {
                        pos = mix(pos, tp.add(away.norm().mul(c.distance)), w);
                    }
                }
                ConstraintKind::FollowPath => {
                    let o = &objects[i];
                    // `distance` = lama perjalanan dalam frame.
                    let t = (o.now - c.start as f32) / c.distance.max(1.0);
                    let found = objects.iter().find(|x| x.id == c.target).and_then(|x| {
                        let curve = x.curve?;
                        let mut path: Vec<V3> = curve_path(&x.verts, &curve).into_iter().map(|p| x.world(p)).collect();
                        if curve.closed && path.len() > 2 {
                            path.push(path[0]);
                        }
                        along_path(&path, t)
                    });
                    if let Some((p, f)) = found {
                        pos = mix(pos, p, w);
                        if c.face {
                            rot = turn(rot, v3(f.y.clamp(-1.0, 1.0).asin(), (-f.x).atan2(-f.z), 0.0));
                        }
                    }
                }
                ConstraintKind::Floor => {
                    if pos.y < tp.y {
                        pos.y += (tp.y - pos.y) * w;
                    }
                }
            }
            let local = objects[i].local_xf();
            if local.det().abs() > 1e-6 {
                objects[i].parent_xf = Affine::trs(pos, rot, scale).mul(&local.inverse());
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Timeline {
    pub start: u32,
    pub end: u32,
    pub fps: u32,
}

impl Default for Timeline {
    fn default() -> Timeline {
        Timeline { start: 1, end: 120, fps: 24 }
    }
}

impl Timeline {
    pub fn fixed(self) -> Timeline {
        let start = self.start.min(9999);
        Timeline { start, end: self.end.clamp(start + 1, 10000), fps: self.fps.clamp(1, 120) }
    }

    pub fn save(self) -> String {
        format!("tl {} {} {}\n", self.start, self.end, self.fps)
    }

    pub fn load(text: &str) -> Timeline {
        let line = text.lines().find_map(|l| l.strip_prefix("tl "));
        let n: Vec<u32> = line.map_or(Vec::new(), |l| l.split(' ').filter_map(|x| x.parse().ok()).collect());
        match n[..] {
            [start, end, fps] => Timeline { start, end, fps }.fixed(),
            _ => Timeline::default(),
        }
    }
}

/// Kelompok nilai beranimasi yang tampil di Graph Editor.
#[derive(Clone, Copy, PartialEq)]
pub enum Channel {
    Pos,
    Rot,
    Scale,
    Shape(usize),
    BoneRot(usize),
    BoneLoc(usize),
}

/// (frame, nilai tiap sumbu, easing)
pub type Track = Vec<(u32, Vec<f32>, Ease)>;

fn xyz(v: V3) -> Vec<f32> {
    vec![v.x, v.y, v.z]
}

/// Frame baru dibatasi di antara key tetangga supaya urutan tetap.
fn between_neighbours<T>(keys: &[(u32, T, Ease)], k: usize, frame: u32) -> u32 {
    let low = if k > 0 { keys[k - 1].0 + 1 } else { 0 };
    let high = keys.get(k + 1).map_or(10000, |n| n.0 - 1);
    frame.clamp(low, high)
}

impl Object {
    pub fn track(&self, c: Channel) -> Track {
        let object = |g: usize| self.keys.iter().map(|k| (k.0, xyz(k.1[g]), k.2)).collect();
        let bone = |b: usize, g: usize| self.armature.as_ref().and_then(|a| a.bones.get(b)).map_or(Vec::new(), |b| b.keys.iter().map(|k| (k.0, xyz(k.1[g]), k.2)).collect());
        match c {
            Channel::Pos => object(0),
            Channel::Rot => object(1),
            Channel::Scale => object(2),
            Channel::Shape(s) => self.shapes.get(s).map_or(Vec::new(), |s| s.keys.iter().map(|k| (k.0, vec![k.1], k.2)).collect()),
            Channel::BoneRot(b) => bone(b, 0),
            Channel::BoneLoc(b) => bone(b, 1),
        }
    }

    /// Mengubah frame dan satu nilai pada key ke-`k`.
    pub fn edit_key(&mut self, c: Channel, k: usize, frame: u32, axis: usize, value: f32) {
        match c {
            Channel::Pos | Channel::Rot | Channel::Scale => {
                if k < self.keys.len() {
                    let group = match c {
                        Channel::Pos => 0,
                        Channel::Rot => 1,
                        _ => 2,
                    };
                    self.keys[k].0 = between_neighbours(&self.keys, k, frame);
                    self.keys[k].1[group].set(axis, value);
                }
            }
            Channel::Shape(s) => {
                if let Some(keys) = self.shapes.get_mut(s).map(|s| &mut s.keys).filter(|keys| k < keys.len()) {
                    keys[k].0 = between_neighbours(keys, k, frame);
                    keys[k].1 = value;
                }
            }
            Channel::BoneRot(b) | Channel::BoneLoc(b) => {
                if let Some(keys) = self.armature.as_mut().and_then(|a| a.bones.get_mut(b)).map(|b| &mut b.keys).filter(|keys| k < keys.len()) {
                    keys[k].0 = between_neighbours(keys, k, frame);
                    keys[k].1[matches!(c, Channel::BoneLoc(_)) as usize].set(axis, value);
                }
            }
        }
    }

    pub fn set_ease(&mut self, c: Channel, k: usize, ease: Ease) {
        let slot = match c {
            Channel::Pos | Channel::Rot | Channel::Scale => self.keys.get_mut(k).map(|x| &mut x.2),
            Channel::Shape(s) => self.shapes.get_mut(s).and_then(|s| s.keys.get_mut(k)).map(|x| &mut x.2),
            Channel::BoneRot(b) | Channel::BoneLoc(b) => self.armature.as_mut().and_then(|a| a.bones.get_mut(b)).and_then(|b| b.keys.get_mut(k)).map(|x| &mut x.2),
        };
        if let Some(slot) = slot {
            *slot = ease;
        }
    }

    /// Menyimpan key untuk transform, shape key, dan pose semua tulang.
    pub fn key_all(&mut self, frame: u32) {
        self.set_key(frame);
        // Tampilan hanya ikut bila objek ini memang menganimasikannya.
        if !self.look_keys.is_empty() {
            self.key_look(frame);
        }
        for s in &mut self.shapes {
            put_key(&mut s.keys, frame, s.value);
        }
        for b in self.armature.iter_mut().flat_map(|a| a.bones.iter_mut()) {
            put_key(&mut b.keys, frame, [b.rot, b.loc]);
        }
    }

    /// Menyimpan key pose tulang saja.
    pub fn key_pose(&mut self, frame: u32) {
        for b in self.armature.iter_mut().flat_map(|a| a.bones.iter_mut()) {
            put_key(&mut b.keys, frame, [b.rot, b.loc]);
        }
    }

    pub fn unkey(&mut self, frame: u32) {
        self.keys.retain(|k| k.0 != frame);
        self.look_keys.retain(|k| k.0 != frame);
        self.shapes.iter_mut().for_each(|s| s.keys.retain(|k| k.0 != frame));
        self.armature.iter_mut().flat_map(|a| a.bones.iter_mut()).for_each(|b| b.keys.retain(|k| k.0 != frame));
    }

    pub fn key_frames(&self) -> std::collections::BTreeSet<u32> {
        let bones = self.armature.iter().flat_map(|a| a.bones.iter()).flat_map(|b| b.keys.iter().map(|k| k.0));
        let drawn = self.grease.iter().flat_map(|g| g.frames.iter().map(|f| f.0));
        drawn.chain(self.look_keys.iter().map(|k| k.0)).chain(self.keys.iter().map(|k| k.0)).chain(self.shapes.iter().flat_map(|s| s.keys.iter().map(|k| k.0))).chain(bones).collect()
    }
}

// ---------- Blok key (untuk Dope Sheet, salin/tempel) ----------

/// Tampilan yang bisa dianimasikan: merah, hijau, biru, emisi, metallic,
/// roughness, alpha, kekuatan lampu, lensa kamera.
pub type Look9 = [f32; 9];

/// Semua key satu objek pada satu frame.
#[derive(Clone)]
pub struct KeyBlock {
    look: Option<(Look9, Ease)>,
    transform: Option<([V3; 3], Ease)>,
    shapes: Vec<(usize, f32, Ease)>,
    bones: Vec<(usize, [V3; 2], Ease)>,
}

fn key_at<T: Copy>(keys: &[(u32, T, Ease)], frame: u32) -> Option<(T, Ease)> {
    keys.iter().find(|k| k.0 == frame).map(|k| (k.1, k.2))
}

fn put_with<T>(keys: &mut Vec<(u32, T, Ease)>, frame: u32, value: T, ease: Ease) {
    match keys.binary_search_by_key(&frame, |k| k.0) {
        Ok(i) => keys[i] = (frame, value, ease),
        Err(i) => keys.insert(i, (frame, value, ease)),
    }
}

/// Nilai yang bisa dianimasikan, untuk mendeteksi perubahan (Auto Keyframe).
#[derive(Clone)]
pub struct KeyState {
    look: Look9,
    transform: [V3; 3],
    shapes: Vec<f32>,
    bones: Vec<[V3; 2]>,
}

impl Object {
    /// Frame yang punya key transform, shape, atau tulang.
    pub fn look(&self) -> Look9 {
        let m = &self.material;
        [m.rgb.x, m.rgb.y, m.rgb.z, m.emission, m.metallic, m.roughness, m.alpha, self.light.map_or(0.0, |l| l.power), self.camera.unwrap_or(0.0)]
    }

    pub fn set_look(&mut self, v: Look9) {
        let m = &mut self.material;
        (m.rgb, m.emission, m.metallic, m.roughness, m.alpha) = (v3(v[0], v[1], v[2]), v[3], v[4], v[5], v[6]);
        if let Some(l) = &mut self.light {
            l.power = v[7];
        }
        if let Some(lens) = &mut self.camera {
            *lens = v[8];
        }
    }

    pub fn key_look(&mut self, frame: u32) {
        let value = self.look();
        put_key(&mut self.look_keys, frame, value);
    }

    pub fn block_frames(&self) -> std::collections::BTreeSet<u32> {
        let bones = self.armature.iter().flat_map(|a| a.bones.iter()).flat_map(|b| b.keys.iter().map(|k| k.0));
        self.keys.iter().map(|k| k.0).chain(self.look_keys.iter().map(|k| k.0)).chain(self.shapes.iter().flat_map(|s| s.keys.iter().map(|k| k.0))).chain(bones).collect()
    }

    pub fn copy_block(&self, frame: u32) -> Option<KeyBlock> {
        let block = KeyBlock {
            look: key_at(&self.look_keys, frame),
            transform: key_at(&self.keys, frame),
            shapes: self.shapes.iter().enumerate().filter_map(|(i, s)| key_at(&s.keys, frame).map(|(v, e)| (i, v, e))).collect(),
            bones: self.armature.iter().flat_map(|a| a.bones.iter()).enumerate().filter_map(|(i, b)| key_at(&b.keys, frame).map(|(v, e)| (i, v, e))).collect(),
        };
        (block.look.is_some() || block.transform.is_some() || !block.shapes.is_empty() || !block.bones.is_empty()).then_some(block)
    }

    /// Menghapus key transform, shape, dan tulang pada frame itu (gambar Grease Pencil dibiarkan).
    pub fn remove_block(&mut self, frame: u32) {
        self.look_keys.retain(|k| k.0 != frame);
        self.keys.retain(|k| k.0 != frame);
        self.shapes.iter_mut().for_each(|s| s.keys.retain(|k| k.0 != frame));
        self.armature.iter_mut().flat_map(|a| a.bones.iter_mut()).for_each(|b| b.keys.retain(|k| k.0 != frame));
    }

    /// Shape atau tulang yang tidak ada di objek ini dilewati.
    pub fn put_block(&mut self, frame: u32, block: &KeyBlock) {
        if let Some((v, e)) = block.look {
            put_with(&mut self.look_keys, frame, v, e);
        }
        if let Some((v, e)) = block.transform {
            put_with(&mut self.keys, frame, v, e);
        }
        for &(i, v, e) in &block.shapes {
            if let Some(s) = self.shapes.get_mut(i) {
                put_with(&mut s.keys, frame, v, e);
            }
        }
        for &(i, v, e) in &block.bones {
            if let Some(b) = self.armature.as_mut().and_then(|a| a.bones.get_mut(i)) {
                put_with(&mut b.keys, frame, v, e);
            }
        }
    }

    /// Menggeser key pada `frames` sejauh `by`; key yang bergerak bersama tidak saling menimpa.
    pub fn shift_blocks(&mut self, frames: &std::collections::BTreeSet<u32>, by: i32) {
        let moving: Vec<(u32, KeyBlock)> = frames.iter().filter_map(|&f| self.copy_block(f).map(|b| (f, b))).collect();
        for (f, _) in &moving {
            self.remove_block(*f);
        }
        for (f, block) in &moving {
            self.put_block((*f as i32 + by).max(0) as u32, block);
        }
    }

    pub fn key_state(&self) -> KeyState {
        KeyState {
            look: self.look(),
            transform: [self.pos, self.rot, self.scale],
            shapes: self.shapes.iter().map(|s| s.value).collect(),
            bones: self.armature.iter().flat_map(|a| a.bones.iter()).map(|b| [b.rot, b.loc]).collect(),
        }
    }

    /// Memberi key pada bagian yang berubah sejak `before`. True bila ada.
    pub fn auto_key(&mut self, before: &KeyState, frame: u32) -> bool {
        let differs = |a: V3, b: V3| a.sub(b).len() > 1e-5;
        let mut any = false;
        if self.look().iter().zip(before.look).any(|(a, b)| (a - b).abs() > 1e-5) {
            self.key_look(frame);
            any = true;
        }
        if (0..3).any(|g| differs([self.pos, self.rot, self.scale][g], before.transform[g])) {
            self.set_key(frame);
            any = true;
        }
        for (i, s) in self.shapes.iter_mut().enumerate() {
            if before.shapes.get(i).is_some_and(|&v| (v - s.value).abs() > 1e-5) {
                put_key(&mut s.keys, frame, s.value);
                any = true;
            }
        }
        for (i, b) in self.armature.iter_mut().flat_map(|a| a.bones.iter_mut()).enumerate() {
            if before.bones.get(i).is_some_and(|v| differs(v[0], b.rot) || differs(v[1], b.loc)) {
                put_key(&mut b.keys, frame, [b.rot, b.loc]);
                any = true;
            }
        }
        any
    }
}
