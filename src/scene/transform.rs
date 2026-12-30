//! Geser/putar/skala, pivot, snapping, proportional editing, induk, origin.

use super::*;
use std::collections::BTreeSet;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Op {
    Move(V3),
    /// Sumbu dunia (satuan) dan sudut radian.
    Rotate(V3, f32),
    Scale(V3),
}

impl Op {
    /// Titik dunia `p` setelah operasi berkekuatan `k` (0..1) di sekitar `pivot`.
    pub fn point(self, p: V3, pivot: V3, k: f32) -> V3 {
        match self {
            Op::Move(d) => p.add(d.mul(k)),
            Op::Rotate(axis, a) => pivot.add(rot_axis(p.sub(pivot), axis, a * k)),
            Op::Scale(f) => {
                let d = p.sub(pivot);
                pivot.add(v3(d.x * (1.0 + (f.x - 1.0) * k), d.y * (1.0 + (f.y - 1.0) * k), d.z * (1.0 + (f.z - 1.0) * k)))
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pivot {
    Median,
    Individual,
    Cursor,
}

pub fn snap(value: f32, step: f32) -> f32 {
    (value / step).round() * step
}

pub fn median(points: impl Iterator<Item = V3>) -> V3 {
    let (sum, n) = points.fold((V3::ZERO, 0), |a, p| (a.0.add(p), a.1 + 1));
    sum.mul(1.0 / n.max(1) as f32)
}

/// Bobot tiap titik: 1 untuk yang dipilih, menurun halus dalam `radius` (dunia).
pub fn weights(o: &Object, chosen: &BTreeSet<usize>, radius: Option<f32>) -> Vec<(usize, f32)> {
    let world: Vec<V3> = o.verts.iter().map(|&p| o.world(p)).collect();
    (0..world.len())
        .filter_map(|i| {
            if chosen.contains(&i) {
                return Some((i, 1.0));
            }
            let r = radius?;
            let d = chosen.iter().map(|&j| world[i].sub(world[j]).len()).fold(f32::MAX, f32::min);
            (d < r).then(|| {
                let t = 1.0 - d / r;
                (i, t * t * (3.0 - 2.0 * t))
            })
        })
        .collect()
}

/// Menerapkan operasi pada titik-titik (Mode Edit).
pub fn transform_verts(o: &mut Object, weights: &[(usize, f32)], pivot: V3, op: Op) {
    let xf = o.xf();
    let back = xf.inverse();
    for &(i, k) in weights {
        if let Some(p) = o.verts.get_mut(i) {
            *p = back.apply(op.point(xf.apply(*p), pivot, k));
        }
    }
}

/// True bila salah satu leluhur objek ikut dipilih.
fn ancestor_picked(objects: &[Object], i: usize, picked: &BTreeSet<usize>) -> bool {
    let mut parent = objects[i].parent;
    for _ in 0..objects.len() {
        let Some(j) = parent.and_then(|id| objects.iter().position(|o| o.id == id)) else { return false };
        if picked.contains(&j) {
            return true;
        }
        parent = objects[j].parent;
    }
    false
}

/// Menerapkan operasi pada objek terpilih (Mode Objek). `pivot` None = pusat masing-masing.
pub fn transform_objects(objects: &mut [Object], picked: &BTreeSet<usize>, pivot: Option<V3>, op: Op) {
    let moving: Vec<usize> = picked.iter().copied().filter(|&i| i < objects.len() && !ancestor_picked(objects, i, picked)).collect();
    for i in moving {
        let o = &mut objects[i];
        let parent = o.parent_xf;
        let back = parent.inverse();
        let here = o.xf().t;
        let around = pivot.unwrap_or(here);
        let there = match op {
            Op::Move(d) => here.add(d),
            _ => op.point(here, around, 1.0),
        };
        match op {
            Op::Move(_) => {}
            Op::Rotate(axis, a) => {
                let local = o.local_xf();
                let turn = |v: V3| back.linear(rot_axis(parent.linear(v), axis, a));
                let turned = Affine { x: turn(local.x), y: turn(local.y), z: turn(local.z), t: local.t };
                o.rot = turned.decompose().1;
            }
            Op::Scale(f) => {
                let limit = |v: f32| v.signum() * v.abs().clamp(0.01, 100.0);
                o.scale = v3(limit(o.scale.x * f.x), limit(o.scale.y * f.y), limit(o.scale.z * f.z));
            }
        }
        o.pos = back.apply(there);
    }
    update_parents(objects);
}

/// Menghitung ulang transform induk semua objek.
pub fn update_parents(objects: &mut [Object]) {
    apply_drivers(objects);
    let by_id: std::collections::BTreeMap<u32, usize> = objects.iter().enumerate().map(|(i, o)| (o.id, i)).collect();
    let mut result = Vec::with_capacity(objects.len());
    for o in objects.iter() {
        // Rantai dari objek ke akar, dibatasi supaya putaran tidak macet.
        let mut chain = Vec::new();
        let mut current = o;
        while let Some(&p) = current.parent.and_then(|id| by_id.get(&id)) {
            if chain.len() >= objects.len() {
                break;
            }
            chain.push((p, current.parent_inv));
            current = &objects[p];
        }
        let mut xf = Affine::IDENTITY;
        for &(p, inverse) in chain.iter().rev() {
            xf = xf.mul(&objects[p].local_xf()).mul(&inverse);
        }
        result.push(xf);
    }
    for (o, xf) in objects.iter_mut().zip(result) {
        o.parent_xf = xf;
    }
    apply_constraints(objects);
    apply_pins(objects);
}

/// Memasang `child` di bawah `parent` tanpa memindahkannya. False bila akan berputar.
pub fn set_parent(objects: &mut [Object], child: usize, parent: usize) -> bool {
    let id = objects[child].id;
    let mut up = Some(objects[parent].id);
    for _ in 0..=objects.len() {
        match up {
            Some(x) if x == id => return false,
            Some(x) => up = objects.iter().find(|o| o.id == x).and_then(|o| o.parent),
            None => break,
        }
    }
    clear_parent(objects, child);
    objects[child].parent = Some(objects[parent].id);
    objects[child].parent_inv = objects[parent].xf().inverse();
    update_parents(objects);
    true
}

/// Melepas induk; posisi di dunia dipertahankan.
pub fn clear_parent(objects: &mut [Object], child: usize) {
    if objects[child].parent.is_none() {
        return;
    }
    let (pos, rot, scale) = objects[child].xf().decompose();
    let o = &mut objects[child];
    (o.pos, o.rot, o.scale) = (pos, rot, scale);
    o.parent = None;
    o.parent_xf = Affine::IDENTITY;
    o.keys.clear();
    update_parents(objects);
}

/// Memindahkan origin ke titik dunia `target` tanpa menggeser mesh di dunia.
pub fn set_origin(objects: &mut [Object], i: usize, target: V3) {
    if objects[i].text.is_some() {
        return;
    }
    let id = objects[i].id;
    let children: Vec<(usize, Affine)> = objects.iter().enumerate().filter(|(_, o)| o.parent == Some(id)).map(|(k, o)| (k, o.xf())).collect();
    let o = &mut objects[i];
    let local = o.xf().inverse().apply(target);
    for p in &mut o.verts {
        *p = p.sub(local);
    }
    if let Some(m) = &mut o.multires {
        m.shift(local);
    }
    let delta = o.parent_xf.inverse().apply(target).sub(o.pos);
    o.pos = o.pos.add(delta);
    for k in &mut o.keys {
        k.1[0] = k.1[0].add(delta);
    }
    // Anak tidak boleh ikut bergeser.
    for (k, world) in children {
        let parent = objects[i].xf();
        let child = &mut objects[k];
        child.parent_inv = parent.inverse().mul(&world).mul(&child.local_xf().inverse());
    }
    update_parents(objects);
}

/// Nomor unik berikutnya.
pub fn next_id(objects: &[Object]) -> u32 {
    objects.iter().map(|o| o.id).max().unwrap_or(0) + 1
}

/// Menambahkan objek dengan nomor baru; mengembalikan urutannya.
pub fn push_object(objects: &mut Vec<Object>, mut o: Object) -> usize {
    o.id = next_id(objects);
    objects.push(o);
    objects.len() - 1
}

/// Menghapus objek terpilih; anaknya dilepas lebih dulu.
pub fn remove_objects(objects: &mut Vec<Object>, picked: &BTreeSet<usize>) {
    let gone: BTreeSet<u32> = picked.iter().filter_map(|&i| objects.get(i)).map(|o| o.id).collect();
    for k in 0..objects.len() {
        if objects[k].parent.is_some_and(|p| gone.contains(&p)) {
            clear_parent(objects, k);
        }
    }
    objects.retain(|o| !gone.contains(&o.id));
    for o in objects.iter_mut() {
        o.modifiers.retain(|m| !matches!(m, Modifier::Boolean { target, .. } if gone.contains(target)));
    }
}
