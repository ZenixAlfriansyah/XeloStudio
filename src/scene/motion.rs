//! Pergantian kamera, jalur, kunci kaki, cermin rig, gerakan tersimpan, dan driver.

use super::*;

// ---------- Pergantian kamera ----------

/// Nomor kamera yang berlaku di `frame`: pergantian terakhir yang sudah lewat.
pub fn camera_at(marks: &[(u32, u32)], frame: u32) -> Option<u32> {
    marks.iter().filter(|m| m.0 <= frame).max_by_key(|m| m.0).map(|m| m.1)
}

pub fn save_marks(marks: &[(u32, u32)]) -> String {
    marks.iter().map(|(f, id)| format!("ck {f} {id}\n")).collect()
}

pub fn load_marks(text: &str) -> Vec<(u32, u32)> {
    let mut out: Vec<(u32, u32)> = text.lines().filter_map(|l| l.strip_prefix("ck ")?.split_once(' ')).filter_map(|(f, id)| Some((f.parse().ok()?, id.parse().ok()?))).collect();
    out.sort_unstable();
    out
}

// ---------- Jalur ----------

/// Titik dan arah pada porsi `t` (0..1) dari panjang garis patah.
pub fn along_path(points: &[V3], t: f32) -> Option<(V3, V3)> {
    let total: f32 = points.windows(2).map(|w| w[1].sub(w[0]).len()).sum();
    if total < 1e-6 {
        return None;
    }
    let mut left = t.clamp(0.0, 1.0) * total;
    let mut last = None;
    for w in points.windows(2) {
        let step = w[1].sub(w[0]);
        let len = step.len();
        if len < 1e-6 {
            continue;
        }
        last = Some((w[1], step.norm()));
        if left <= len {
            return Some((w[0].add(step.mul(left / len)), step.norm()));
        }
        left -= len;
    }
    last
}

// ---------- Kunci kaki (IK pinning) ----------

/// Ujung tulang ditahan di `target` (dunia) selama frame `from..=to`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pin {
    pub from: u32,
    pub to: u32,
    pub target: V3,
    pub length: usize,
}

pub fn apply_pins(objects: &mut [Object]) {
    let places: Vec<(u32, V3)> = objects.iter().map(|o| (o.id, o.xf().t)).collect();
    for o in objects.iter_mut() {
        let xf = o.xf();
        let frame = o.now.round().max(0.0) as u32;
        let Some(a) = &mut o.armature else { continue };
        for bone in 0..a.bones.len() {
            let pin = a.bones[bone].pins.iter().find(|p| (p.from..=p.to).contains(&frame)).copied();
            if let Some(p) = pin {
                // Sudah menempel: jangan diputar lagi supaya pose tidak bergeser.
                if xf.apply(a.posed()[bone].1).sub(p.target).len() > 2e-3 {
                    a.reach(&xf, bone, p.target, p.length);
                }
            } else if let Some((id, length)) = a.bones[bone].ik {
                if let Some(&(_, goal)) = places.iter().find(|p| p.0 == id) {
                    if xf.apply(a.posed()[bone].1).sub(goal).len() > 2e-3 {
                        a.reach(&xf, bone, goal, length);
                    }
                }
            }
        }
    }
}

// ---------- Cermin rig (sumbu X armature) ----------

fn flip(p: V3) -> V3 {
    v3(-p.x, p.y, p.z)
}

impl Armature {
    /// Tulang yang posisi istirahatnya cerminan tulang `bone`.
    pub fn twin(&self, bone: usize) -> Option<usize> {
        let b = self.bones.get(bone)?;
        let (head, tail) = (flip(b.head), flip(b.tail));
        self.bones.iter().position(|x| x.head.sub(head).len() < 0.02 && x.tail.sub(tail).len() < 0.02)
    }

    /// `bone` beserta semua turunannya.
    pub fn branch(&self, bone: usize) -> Vec<usize> {
        let mut out = vec![bone];
        for i in bone + 1..self.bones.len() {
            if self.bones[i].parent.is_some_and(|p| out.contains(&p)) {
                out.push(i);
            }
        }
        out
    }

    /// Membuat tulang cerminan untuk cabang `bone`; hasilnya jumlah tulang baru.
    pub fn mirror_bones(&mut self, bone: usize) -> usize {
        if bone >= self.bones.len() {
            return 0;
        }
        let mut made = 0;
        for i in self.branch(bone) {
            // Tulang di tengah adalah cerminannya sendiri.
            if self.twin(i).is_some() {
                continue;
            }
            let b = &self.bones[i];
            let parent = b.parent.map(|p| self.twin(p).unwrap_or(p));
            let new = Bone::new(flip(b.head), flip(b.tail), parent);
            self.bones.push(new);
            made += 1;
        }
        made
    }

    /// Menyalin pose cabang `bone` ke sisi seberang; hasilnya jumlah tulang yang disalin.
    pub fn mirror_pose(&mut self, bone: usize) -> usize {
        if bone >= self.bones.len() {
            return 0;
        }
        let copies: Vec<(usize, V3, V3)> = self
            .branch(bone)
            .into_iter()
            .filter_map(|i| {
                let j = self.twin(i)?;
                let b = &self.bones[i];
                Some((j, v3(b.rot.x, -b.rot.y, -b.rot.z), flip(b.loc)))
            })
            .collect();
        for &(j, rot, loc) in &copies {
            (self.bones[j].rot, self.bones[j].loc) = (rot, loc);
        }
        copies.len()
    }
}

// ---------- Gerakan tersimpan (Action) ----------

/// Kumpulan key yang bisa ditempel berulang; frame dihitung dari key pertama.
#[derive(Clone)]
pub struct Action {
    pub name: String,
    pub length: u32,
    pub object: Vec<(u32, [V3; 3], Ease)>,
    pub bones: Vec<(usize, u32, [V3; 2], Ease)>,
}

impl Action {
    pub fn capture(o: &Object, name: String) -> Option<Action> {
        let bones = o.armature.as_ref().map_or(&[][..], |a| a.bones.as_slice());
        let frames = || o.keys.iter().map(|k| k.0).chain(bones.iter().flat_map(|b| b.keys.iter().map(|k| k.0)));
        let (first, last) = (frames().min()?, frames().max()?);
        Some(Action {
            name,
            length: last - first,
            object: o.keys.iter().map(|k| (k.0 - first, k.1, k.2)).collect(),
            bones: bones.iter().enumerate().flat_map(|(i, b)| b.keys.iter().map(move |k| (i, k.0 - first, k.1, k.2))).collect(),
        })
    }

    /// Menulis key mulai frame `at`, diulang `repeat` kali dengan kecepatan `speed`.
    /// Posisi objek diteruskan dari tempatnya sekarang (untuk berjalan). Hasil: frame terakhir.
    pub fn paste(&self, o: &mut Object, at: u32, repeat: u32, speed: f32) -> u32 {
        let frame = |rep: u32, off: u32| (at + ((rep * self.length + off) as f32 / speed.max(0.1)).round() as u32).min(10000);
        let end = frame(repeat.max(1) - 1, self.length);
        let inside = |f: u32| f >= at && f <= end;
        let here = o.pos;
        let bones = o.armature.as_ref().map_or(0, |a| a.bones.len());
        if !self.object.is_empty() {
            o.keys.retain(|k| !inside(k.0));
        }
        if let Some(a) = &mut o.armature {
            for &(i, ..) in &self.bones {
                if let Some(b) = a.bones.get_mut(i) {
                    b.keys.retain(|k| !inside(k.0));
                }
            }
        }
        for rep in 0..repeat.max(1) {
            if let (Some(first), Some(last)) = (self.object.first(), self.object.last()) {
                let travel = last.1[0].sub(first.1[0]).mul(rep as f32);
                for &(off, mut value, ease) in &self.object {
                    value[0] = here.add(value[0].sub(first.1[0])).add(travel);
                    set_key(&mut o.keys, frame(rep, off), value, ease);
                }
            }
            if let Some(a) = &mut o.armature {
                for &(i, off, value, ease) in &self.bones {
                    if i < bones {
                        set_key(&mut a.bones[i].keys, frame(rep, off), value, ease);
                    }
                }
            }
        }
        end
    }
}

fn set_key<T>(keys: &mut Vec<(u32, T, Ease)>, frame: u32, value: T, ease: Ease) {
    put_key(keys, frame, value);
    if let Ok(i) = keys.binary_search_by_key(&frame, |k| k.0) {
        keys[i].2 = ease;
    }
}

pub fn save_actions(actions: &[Action]) -> String {
    let n = |v: V3| format!("{} {} {}", v.x, v.y, v.z);
    let mut s = String::new();
    for a in actions {
        s += &format!("ac {} {}\n", a.length, a.name);
        for (f, v, e) in &a.object {
            s += &format!("aco {f} {} {} {} {}\n", n(v[0]), n(v[1]), n(v[2]), e.save());
        }
        for (b, f, v, e) in &a.bones {
            s += &format!("acb {b} {f} {} {} {}\n", n(v[0]), n(v[1]), e.save());
        }
    }
    s
}

pub fn load_actions(text: &str) -> Vec<Action> {
    let mut out: Vec<Action> = Vec::new();
    for line in text.lines() {
        let Some((tag, rest)) = line.split_once(' ') else { continue };
        if tag == "ac" {
            if let Some((length, name)) = rest.split_once(' ') {
                out.push(Action { name: name.into(), length: length.parse().unwrap_or(0).min(10000), object: Vec::new(), bones: Vec::new() });
            }
            continue;
        }
        if tag != "aco" && tag != "acb" {
            continue;
        }
        let n: Vec<f32> = rest.split(' ').filter_map(|x| x.parse().ok()).collect();
        let at = |i: usize| Some(v3(*n.get(i)?, *n.get(i + 1)?, *n.get(i + 2)?));
        let Some(a) = out.last_mut() else { continue };
        let mut read = || -> Option<()> {
            if tag == "aco" {
                a.object.push((*n.first()? as u32, [at(1)?, at(4)?, at(7)?], Ease::load(n.get(10..)?)?));
            } else {
                a.bones.push((*n.first()? as usize, *n.get(1)? as u32, [at(2)?, at(5)?], Ease::load(n.get(8..)?)?));
            }
            Some(())
        };
        let _ = read();
    }
    out
}

// ---------- Driver ----------

pub const CHANNELS: [&str; 9] = ["Posisi X", "Posisi Y", "Posisi Z", "Rotasi X", "Rotasi Y", "Rotasi Z", "Skala X", "Skala Y", "Skala Z"];

/// Nilai `to` objek ini = nilai `from` objek `source` x `factor` + `offset`.
/// Rotasi dihitung dalam derajat.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Driver {
    pub to: usize,
    pub source: u32,
    pub from: usize,
    pub factor: f32,
    pub offset: f32,
}

fn channel(o: &Object, k: usize) -> f32 {
    let v = [o.pos, o.rot, o.scale][(k / 3).min(2)].get(k % 3);
    if k / 3 == 1 {
        v.to_degrees()
    } else {
        v
    }
}

fn set_channel(o: &mut Object, k: usize, value: f32) {
    match k / 3 {
        0 => o.pos.set(k % 3, value),
        1 => o.rot.set(k % 3, value.to_radians()),
        _ => o.scale.set(k % 3, if value.abs() < 0.01 { 0.01 } else { value }),
    }
}

pub fn apply_drivers(objects: &mut [Object]) {
    // Dua putaran supaya driver berantai ikut terhitung.
    for _ in 0..2 {
        for i in 0..objects.len() {
            for k in 0..objects[i].drivers.len() {
                let d = objects[i].drivers[k];
                let Some(value) = objects.iter().find(|s| s.id == d.source).map(|s| channel(s, d.from)) else { continue };
                set_channel(&mut objects[i], d.to, value * d.factor + d.offset);
            }
        }
    }
}

#[cfg(test)]
mod uji_gerak {
    use super::*;

    #[test]
    fn kamera_dan_jalur() {
        let marks = load_marks("ck 20 7\nck 1 3\n");
        assert_eq!(camera_at(&marks, 1), Some(3));
        assert_eq!(camera_at(&marks, 19), Some(3));
        assert_eq!(camera_at(&marks, 20), Some(7));
        assert_eq!(camera_at(&marks, 0), None);
        let path = [V3::ZERO, v3(1.0, 0.0, 0.0), v3(1.0, 3.0, 0.0)];
        let (p, d) = along_path(&path, 0.5).unwrap();
        assert!(p.sub(v3(1.0, 1.0, 0.0)).len() < 1e-4 && d.y > 0.99);
        assert!(along_path(&path, 1.0).unwrap().0.sub(path[2]).len() < 1e-4);
    }

    #[test]
    fn cermin_dan_kunci() {
        let mut a = Armature { bones: vec![Bone::new(V3::ZERO, v3(0.0, 1.0, 0.0), None), Bone::new(V3::ZERO, v3(1.0, -1.0, 0.0), Some(0))] };
        a.bones.push(Bone::new(v3(1.0, -1.0, 0.0), v3(1.0, -2.0, 0.0), Some(1)));
        assert_eq!(a.mirror_bones(1), 2);
        assert_eq!(a.bones[4].parent, Some(3));
        assert_eq!(a.mirror_bones(1), 0);
        a.bones[1].rot = v3(0.2, 0.3, 0.4);
        assert_eq!(a.mirror_pose(1), 2);
        let posed = a.posed();
        assert!(posed[3].1.sub(v3(-posed[1].1.x, posed[1].1.y, posed[1].1.z)).len() < 1e-4);

        // Kaki tetap di tempat walau pinggul turun.
        let mut o = Object::empty("Rig");
        o.scale = v3(1.0, 1.0, 1.0);
        a.bones[1].rot = V3::ZERO;
        a.bones[2].rot = v3(0.0, 0.0, 0.3);
        o.armature = Some(a);
        let foot = o.armature.as_ref().unwrap().posed()[2].1;
        o.armature.as_mut().unwrap().bones[2].pins.push(Pin { from: 0, to: 10, target: foot, length: 2 });
        o.armature.as_mut().unwrap().bones[0].loc = v3(0.0, -0.3, 0.0);
        let mut all = vec![o];
        apply_pins(&mut all);
        let now = all[0].armature.as_ref().unwrap().posed()[2].1;
        assert!(now.sub(foot).len() < 0.02, "{}", now.sub(foot).len());
    }

    #[test]
    fn gerakan_dan_driver() {
        let mut o = Object::empty("A");
        o.scale = v3(1.0, 1.0, 1.0);
        let one = v3(1.0, 1.0, 1.0);
        put_key(&mut o.keys, 5, [V3::ZERO, V3::ZERO, one]);
        put_key(&mut o.keys, 15, [v3(2.0, 0.0, 0.0), V3::ZERO, one]);
        let action = Action::capture(&o, "Jalan maju".into()).unwrap();
        let back = load_actions(&save_actions(&[action.clone()]));
        assert_eq!((back[0].name.as_str(), back[0].length, back[0].object.len()), ("Jalan maju", 10, 2));
        o.pos = v3(4.0, 0.0, 0.0);
        assert_eq!(back[0].paste(&mut o, 30, 3, 1.0), 60);
        assert_eq!(o.keys.last().unwrap().0, 60);
        assert!((o.keys.last().unwrap().1[0].x - 10.0).abs() < 1e-4);
        assert_eq!(action.paste(&mut o, 100, 1, 2.0), 105);

        let mut b = Object::empty("B");
        (b.id, o.id) = (2, 1);
        b.scale = one;
        b.drivers.push(Driver { to: 4, source: 1, from: 0, factor: 45.0, offset: 0.0 });
        let mut all = vec![o, b];
        all[0].pos.x = 2.0;
        apply_drivers(&mut all);
        assert!((all[1].rot.y - 90f32.to_radians()).abs() < 1e-4);
    }

    #[test]
    fn simpan_muat_data_gerak() {
        let mut o = Object::empty("Rig");
        (o.id, o.scale) = (1, v3(1.0, 1.0, 1.0));
        let mut a = Armature::new();
        a.bones[1].pins.push(Pin { from: 3, to: 9, target: v3(1.0, 2.0, 3.0), length: 2 });
        o.armature = Some(a);
        o.constraints.push(Constraint { kind: ConstraintKind::FollowPath, target: 2, influence: 1.0, distance: 48.0, start: 5, face: true });
        o.drivers.push(Driver { to: 4, source: 2, from: 1, factor: 2.0, offset: -1.0 });
        let text = save(&[o]) + &save_marks(&[(1, 2)]);
        let back = load(&text).unwrap();
        assert_eq!(back[0].armature.as_ref().unwrap().bones[1].pins, vec![Pin { from: 3, to: 9, target: v3(1.0, 2.0, 3.0), length: 2 }]);
        let c = back[0].constraints[0];
        assert!(c.kind == ConstraintKind::FollowPath && c.start == 5 && c.face && c.distance == 48.0);
        assert_eq!(back[0].drivers, vec![Driver { to: 4, source: 2, from: 1, factor: 2.0, offset: -1.0 }]);
        assert_eq!(load_marks(&text), vec![(1, 2)]);
    }
}
