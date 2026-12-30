//! Armature (tulang), bobot (skinning), dan weight paint.

use super::*;

#[derive(Clone)]
pub struct Bone {
    /// Posisi istirahat dalam ruang armature.
    pub head: V3,
    pub tail: V3,
    pub parent: Option<usize>,
    /// Pose: putaran dan geseran terhadap induk.
    pub rot: V3,
    pub loc: V3,
    /// (frame, [putaran, geseran], easing)
    pub keys: Vec<(u32, [V3; 2], Ease)>,
    /// Rentang frame saat ujung tulang ditahan.
    pub pins: Vec<Pin>,
    /// IK ke objek target: (id objek, panjang rantai).
    pub ik: Option<(u32, usize)>,
}

impl Bone {
    pub fn new(head: V3, tail: V3, parent: Option<usize>) -> Bone {
        Bone { head, tail, parent, rot: V3::ZERO, loc: V3::ZERO, keys: Vec::new(), pins: Vec::new(), ik: None }
    }
}

#[derive(Clone)]
pub struct Armature {
    pub bones: Vec<Bone>,
}

fn translate(t: V3) -> Affine {
    Affine::trs(t, V3::ZERO, v3(1.0, 1.0, 1.0))
}

impl Armature {
    /// Dua tulang tegak, siap dipakai.
    pub fn new() -> Armature {
        let mid = v3(0.0, 0.0, 0.0);
        Armature { bones: vec![Bone::new(v3(0.0, -1.0, 0.0), mid, None), Bone::new(mid, v3(0.0, 1.0, 0.0), Some(0))] }
    }

    /// Matriks pose tiap tulang (dari posisi istirahat ke posisi pose).
    pub fn pose(&self) -> Vec<Affine> {
        let mut out: Vec<Affine> = Vec::with_capacity(self.bones.len());
        for b in &self.bones {
            // Induk selalu berada sebelum anaknya.
            let parent = b.parent.and_then(|p| out.get(p).copied()).unwrap_or(Affine::IDENTITY);
            let own = Affine::trs(b.head.add(b.loc), b.rot, v3(1.0, 1.0, 1.0)).mul(&translate(b.head.mul(-1.0)));
            out.push(parent.mul(&own));
        }
        out
    }

    /// Ujung-ujung tulang setelah diberi pose.
    pub fn posed(&self) -> Vec<(V3, V3)> {
        self.pose().iter().zip(&self.bones).map(|(m, b)| (m.apply(b.head), m.apply(b.tail))).collect()
    }

    /// Menambah anak di ujung tulang `from`, searah dengannya.
    pub fn extrude(&mut self, from: usize) -> Option<usize> {
        let b = self.bones.get(from)?;
        let tail = b.tail.add(b.tail.sub(b.head));
        let child = Bone::new(b.tail, tail, Some(from));
        self.bones.push(child);
        Some(self.bones.len() - 1)
    }

    /// Menghapus tulang; anak-anaknya pindah ke induknya. Mengembalikan false bila tulang terakhir.
    pub fn remove(&mut self, index: usize) -> bool {
        if self.bones.len() < 2 || index >= self.bones.len() {
            return false;
        }
        let parent = self.bones.remove(index).parent;
        for b in &mut self.bones {
            b.parent = match b.parent {
                Some(p) if p == index => parent,
                Some(p) if p > index => Some(p - 1),
                other => other,
            };
        }
        true
    }

    /// Menggeser sambungan: ujung tulang beserta pangkal anak yang menempel.
    pub fn move_joint(&mut self, bone: usize, tail: bool, to: V3) {
        let Some(b) = self.bones.get(bone) else { return };
        let from = if tail { b.tail } else { b.head };
        for b in &mut self.bones {
            for end in [&mut b.head, &mut b.tail] {
                if end.sub(from).len() < 1e-4 {
                    *end = to;
                }
            }
        }
    }
}

/// Ikatan mesh ke armature.
#[derive(Clone)]
pub struct Skin {
    pub armature: u32,
    /// [tulang][titik]
    pub weights: Vec<Vec<f32>>,
}

fn segment_distance(p: V3, a: V3, b: V3) -> f32 {
    let d = b.sub(a);
    let t = (p.sub(a).dot(d) / d.dot(d).max(1e-12)).clamp(0.0, 1.0);
    p.sub(a.add(d.mul(t))).len()
}

impl Object {
    /// Bobot otomatis dari jarak tiap titik ke tiap tulang.
    pub fn auto_weights(&mut self, arm: &Object) {
        let Some(a) = &arm.armature else { return };
        let into = arm.xf().inverse().mul(&self.xf());
        let mut weights = vec![vec![0.0; self.verts.len()]; a.bones.len()];
        for (i, &p) in self.verts.iter().enumerate() {
            let p = into.apply(p);
            let d: Vec<f32> = a.bones.iter().map(|b| segment_distance(p, b.head, b.tail).max(1e-4)).collect();
            let nearest = d.iter().copied().fold(f32::MAX, f32::min);
            let raw: Vec<f32> = d.iter().map(|&x| (nearest / x).powi(6)).map(|w| if w < 0.02 { 0.0 } else { w }).collect();
            let total: f32 = raw.iter().sum();
            for (k, w) in raw.into_iter().enumerate() {
                weights[k][i] = w / total;
            }
        }
        self.skin = Some(Skin { armature: arm.id, weights });
    }

    pub fn weight(&self, bone: usize, vert: usize) -> f32 {
        self.skin.as_ref().and_then(|s| s.weights.get(bone)).filter(|w| w.len() == self.verts.len()).map_or(0.0, |w| w[vert])
    }

    /// Weight paint: mengubah bobot satu tulang, tulang lain disesuaikan agar jumlahnya 1.
    pub fn paint_weight(&mut self, shown: &[V3], center: V3, radius: f32, bone: usize, amount: f32) {
        let xf = self.xf();
        let count = self.verts.len();
        let Some(skin) = &mut self.skin else { return };
        if bone >= skin.weights.len() || shown.len() != count {
            return;
        }
        for w in &mut skin.weights {
            w.resize(count, 0.0);
        }
        for i in 0..count {
            let d = xf.apply(shown[i]).sub(center).len() / radius;
            if d >= 1.0 {
                continue;
            }
            let old = skin.weights[bone][i];
            let new = (old + amount * (1.0 - d * d)).clamp(0.0, 1.0);
            let others: f32 = (0..skin.weights.len()).filter(|&k| k != bone).map(|k| skin.weights[k][i]).sum();
            for k in 0..skin.weights.len() {
                if k != bone && others > 1e-6 {
                    skin.weights[k][i] *= (1.0 - new) / others;
                }
            }
            skin.weights[bone][i] = new;
        }
    }
}

/// Titik mesh setelah shape key dan tulang diterapkan (ruang lokal objek).
pub fn deformed(objects: &[Object], index: usize) -> Vec<V3> {
    let o = &objects[index];
    // Saat mesh diedit/dipahat, tampilkan bentuk istirahat.
    if o.rest {
        return o.verts.clone();
    }
    let mut verts = o.blended();
    let Some(skin) = &o.skin else { return verts };
    let Some(arm) = objects.iter().find(|a| a.id == skin.armature) else { return verts };
    let Some(a) = &arm.armature else { return verts };
    let into = arm.xf().inverse().mul(&o.xf());
    if into.det().abs() < 1e-9 {
        return verts;
    }
    let back = into.inverse();
    let pose = a.pose();
    for (i, p) in verts.iter_mut().enumerate() {
        let q = into.apply(*p);
        let (mut sum, mut total) = (V3::ZERO, 0.0);
        for (k, m) in pose.iter().enumerate() {
            let w = o.weight(k, i);
            if w > 0.0 {
                sum = sum.add(m.apply(q).mul(w));
                total += w;
            }
        }
        if total > 1e-4 {
            *p = back.apply(sum.mul(1.0 / total));
        }
    }
    verts
}

impl Armature {
    /// Rotasi dunia yang mengenai tulang (armature dan induk-induknya).
    fn above(&self, arm: &Affine, bone: usize) -> Affine {
        let parent = self.bones[bone].parent.map_or(Affine::IDENTITY, |p| self.pose()[p]);
        arm.mul(&parent)
    }

    /// Memutar pose tulang terhadap sumbu dunia.
    pub fn turn_bone(&mut self, arm: &Affine, bone: usize, axis: V3, angle: f32) {
        if bone >= self.bones.len() {
            return;
        }
        let above = self.above(arm, bone);
        let back = above.inverse();
        let own = Affine::trs(V3::ZERO, self.bones[bone].rot, v3(1.0, 1.0, 1.0));
        let turn = |v: V3| back.linear(rot_axis(above.linear(v), axis, angle));
        self.bones[bone].rot = Affine { x: turn(own.x), y: turn(own.y), z: turn(own.z), t: V3::ZERO }.decompose().1;
    }

    /// Tulang `bone` beserta induk-induknya, paling banyak `length` buah.
    pub fn chain(&self, bone: usize, length: usize) -> Vec<usize> {
        let mut out = Vec::new();
        let mut at = self.bones.get(bone).map(|_| bone);
        while let Some(k) = at.filter(|_| out.len() < length.max(1)) {
            out.push(k);
            at = self.bones[k].parent;
        }
        out
    }

    /// IK: memutar rantai supaya ujung tulang `bone` mendekati `target` (dunia), cara CCD.
    pub fn reach(&mut self, arm: &Affine, bone: usize, target: V3, length: usize) {
        let chain = self.chain(bone, length);
        if chain.is_empty() {
            return;
        }
        let tip = |a: &Armature| arm.apply(a.pose()[bone].apply(a.bones[bone].tail));
        for pass in 0..24 {
            let mut turned = 0.0f32;
            for &j in &chain {
                let joint = arm.apply(self.pose()[j].apply(self.bones[j].head));
                let (now, want) = (tip(self).sub(joint), target.sub(joint));
                if now.len() < 1e-5 || want.len() < 1e-5 {
                    continue;
                }
                let (now, want) = (now.norm(), want.norm());
                let axis = now.cross(want);
                let angle = axis.len().atan2(now.dot(want));
                if axis.len() > 1e-5 {
                    self.turn_bone(arm, j, axis.norm(), angle);
                    turned = turned.max(angle);
                }
            }
            if tip(self).sub(target).len() < 1e-3 {
                return;
            }
            // Rantai yang lurus persis tidak tahu harus menekuk ke mana: beri tekukan kecil.
            if pass == 0 && turned < 1e-3 && chain.len() > 1 {
                let along = target.sub(tip(self)).norm();
                let side = if along.y.abs() < 0.9 { v3(0.0, 1.0, 0.0) } else { v3(0.0, 0.0, 1.0) };
                self.turn_bone(arm, bone, along.cross(side).norm(), 0.3);
            }
        }
    }

    /// Menggeser pose tulang sejauh `delta` dunia.
    pub fn slide_bone(&mut self, arm: &Affine, bone: usize, delta: V3) {
        if bone < self.bones.len() {
            let local = self.above(arm, bone).inverse().linear(delta);
            self.bones[bone].loc = self.bones[bone].loc.add(local);
        }
    }
}
