//! Multiresolution seperti modifier Multires Blender: mesh dibagi bertingkat
//! (Catmull-Clark), pahatan tiap level disimpan relatif terhadap permukaan di
//! bawahnya, sehingga level rendah bisa diubah tanpa menghilangkan detail.

use super::*;

/// Batas muka level tertinggi supaya sculpt tetap lancar di ponsel.
pub const MULTIRES_LIMIT: usize = 25_000;

type Mesh = (Vec<V3>, Vec<Vec<usize>>);
type Uv = Vec<Vec<[f32; 2]>>;

/// Data per titik (mask, bobot tulang, shape key) yang ikut pindah level.
/// Disimpan di level tempat ia terakhir diubah, supaya detailnya tidak hilang.
#[derive(Clone, Default)]
struct Carried {
    level: usize,
    channels: Vec<Vec<f32>>,
}

#[derive(Clone)]
pub struct Multires {
    verts: Vec<V3>,
    faces: Vec<Vec<usize>>,
    uv: Uv,
    /// Level tempat UV dibuat.
    uv_level: usize,
    mask: Carried,
    weights: Carried,
    /// Tiga kanal (x, y, z) per shape key: selisih dari bentuk dasar.
    shapes: Carried,
    /// Perpindahan level 1.. dalam kerangka lokal (tangen, bitangen, normal).
    disp: Vec<Vec<V3>>,
    /// Level yang sedang tampil di objek.
    level: usize,
}

/// Kerangka lokal tiap titik.
fn frames((verts, faces): &Mesh) -> Vec<[V3; 3]> {
    let mut normal = vec![V3::ZERO; verts.len()];
    let mut next: Vec<usize> = (0..verts.len()).collect();
    for f in faces {
        let mut n = V3::ZERO;
        for a in 0..f.len() {
            let (p, q) = (verts[f[a]], verts[f[(a + 1) % f.len()]]);
            n = n.add(v3((p.y - q.y) * (p.z + q.z), (p.z - q.z) * (p.x + q.x), (p.x - q.x) * (p.y + q.y)));
        }
        for a in 0..f.len() {
            let v = f[a];
            normal[v] = normal[v].add(n);
            if next[v] == v {
                next[v] = f[(a + 1) % f.len()];
            }
        }
    }
    (0..verts.len())
        .map(|i| {
            let n = if normal[i].len() > 1e-12 { normal[i].mul(1.0 / normal[i].len()) } else { v3(0.0, 1.0, 0.0) };
            let edge = verts[next[i]].sub(verts[i]);
            let mut t = edge.sub(n.mul(edge.dot(n)));
            if t.len() < 1e-9 {
                let side = if n.x.abs() < 0.9 { v3(1.0, 0.0, 0.0) } else { v3(0.0, 1.0, 0.0) };
                t = side.sub(n.mul(side.dot(n)));
            }
            let t = t.mul(1.0 / t.len());
            [t, n.cross(t), n]
        })
        .collect()
}

/// Pembagian lurus nilai per titik; urutan titik barunya sama dengan `subdivide_mesh`.
fn subdivide_values(values: &[f32], faces: &[Vec<usize>]) -> Vec<f32> {
    let mut edges = std::collections::BTreeSet::new();
    for f in faces {
        for a in 0..f.len() {
            let (p, q) = (f[a], f[(a + 1) % f.len()]);
            edges.insert((p.min(q), p.max(q)));
        }
    }
    let mut out = values.to_vec();
    out.extend(edges.iter().map(|&(a, b)| (values[a] + values[b]) * 0.5));
    out.extend(faces.iter().map(|f| f.iter().map(|&k| values[k]).sum::<f32>() / f.len() as f32));
    out
}

/// UV ikut dibagi lurus, urutannya sama dengan muka hasil pembagian.
fn subdivide_uv(uv: &Uv) -> Uv {
    let mid = |a: [f32; 2], b: [f32; 2]| [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
    let mut out = Vec::new();
    for f in uv {
        let n = f.len();
        let c = f.iter().fold([0.0, 0.0], |s, p| [s[0] + p[0] / n as f32, s[1] + p[1] / n as f32]);
        for a in 0..n {
            out.push(vec![f[a], mid(f[a], f[(a + 1) % n]), c, mid(f[(a + n - 1) % n], f[a])]);
        }
    }
    out
}

impl Multires {
    pub(super) fn new(level: usize) -> Self {
        Multires {
            verts: Vec::new(),
            faces: Vec::new(),
            uv: Vec::new(),
            uv_level: 0,
            mask: Carried::default(),
            weights: Carried::default(),
            shapes: Carried::default(),
            disp: Vec::new(),
            level,
        }
    }

    pub(super) fn base_vert(&mut self, v: V3) {
        self.verts.push(v);
    }

    pub(super) fn base_face(&mut self, f: Vec<usize>) -> Option<()> {
        (f.len() >= 3 && f.iter().all(|&k| k < self.verts.len())).then(|| self.faces.push(f))
    }

    pub(super) fn base_uv(&mut self, f: Vec<[f32; 2]>) {
        self.uv.push(f);
    }

    pub(super) fn set_uv_level(&mut self, level: usize) {
        self.uv_level = level;
    }

    /// Satu kanal dari berkas (0 = bobot, 1 = shape key).
    pub(super) fn channel(&mut self, kind: usize, level: usize, values: Vec<f32>) {
        let c = if kind == 0 { &mut self.weights } else { &mut self.shapes };
        c.level = level;
        c.channels.push(values);
    }

    pub(super) fn layer(&mut self, d: Vec<V3>) -> Option<()> {
        let top = self.build(self.disp.len());
        let count = subdivide_mesh(&top.0, &top.1).0.len();
        (d.len() == count).then(|| self.disp.push(d))
    }

    pub fn level(&self) -> usize {
        self.level
    }

    pub fn top(&self) -> usize {
        self.disp.len()
    }

    /// Pindahkan nilai per titik antar level. Turun: titik lama ada di urutan awal.
    fn carry(&self, channels: &[Vec<f32>], from: usize, to: usize) -> Vec<Vec<f32>> {
        let mut out = channels.to_vec();
        if to < from {
            let count = self.build(to).0.len();
            out.iter_mut().for_each(|c| c.truncate(count));
        } else {
            for level in from..to {
                let faces = self.build(level).1;
                out.iter_mut().for_each(|c| *c = subdivide_values(c, &faces));
            }
        }
        out
    }

    fn carried(&self, c: &Carried, level: usize) -> Vec<Vec<f32>> {
        self.carry(&c.channels, c.level, level)
    }

    /// Catat perubahan data di level aktif. Perubahan di level rendah ditambahkan
    /// sebagai selisih, jadi detail level tinggi tetap ada.
    fn update(&self, stored: &mut Carried, current: Vec<Vec<f32>>) {
        let level = self.level;
        if current.len() != stored.channels.len() {
            *stored = Carried { level, channels: current };
            return;
        }
        let shown = self.carried(stored, level);
        let same = shown.iter().zip(&current).all(|(a, b)| a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-5));
        if same {
            return;
        }
        if level >= stored.level || current.iter().any(|c| c.len() != shown[0].len()) {
            *stored = Carried { level, channels: current };
            return;
        }
        let diff: Vec<Vec<f32>> = current.iter().zip(&shown).map(|(a, b)| a.iter().zip(b).map(|(x, y)| x - y).collect()).collect();
        for (c, d) in stored.channels.iter_mut().zip(self.carry(&diff, level, stored.level)) {
            c.iter_mut().zip(d).for_each(|(x, y)| *x += y);
        }
    }

    fn uv_at(&self, level: usize) -> Uv {
        if self.uv.is_empty() {
            return Vec::new();
        }
        if level >= self.uv_level {
            return (self.uv_level..level).fold(self.uv.clone(), |uv, _| subdivide_uv(&uv));
        }
        // Turun: sudut pertama tiap muka anak adalah sudut muka induknya.
        (level..self.uv_level).rev().fold(self.uv.clone(), |fine, l| {
            let mut next = 0;
            self.build(l)
                .1
                .iter()
                .map(|f| {
                    let uv = (0..f.len()).map(|a| fine[next + a][0]).collect();
                    next += f.len();
                    uv
                })
                .collect()
        })
    }

    fn build(&self, level: usize) -> Mesh {
        let mut mesh = (self.verts.clone(), self.faces.clone());
        for d in &self.disp[..level] {
            let mut fine = subdivide_mesh(&mesh.0, &mesh.1);
            let frame = frames(&fine);
            for (i, p) in fine.0.iter_mut().enumerate() {
                let [t, b, n] = frame[i];
                *p = p.add(t.mul(d[i].x)).add(b.mul(d[i].y)).add(n.mul(d[i].z));
            }
            mesh = fine;
        }
        mesh
    }

    /// Simpan bentuk yang sedang tampil ke level aktif.
    /// Gagal bila topologinya sudah bukan milik level itu.
    fn commit(&mut self, verts: &[V3], faces: &[Vec<usize>]) -> bool {
        if self.level > self.disp.len() {
            return false;
        }
        if self.level == 0 {
            if verts.len() != self.verts.len() || faces != self.faces.as_slice() {
                return false;
            }
            self.verts = verts.to_vec();
            return true;
        }
        let below = self.build(self.level - 1);
        let fine = subdivide_mesh(&below.0, &below.1);
        if verts.len() != fine.0.len() || faces != fine.1.as_slice() {
            return false;
        }
        let frame = frames(&fine);
        self.disp[self.level - 1] = verts
            .iter()
            .zip(&fine.0)
            .zip(&frame)
            .map(|((&now, &smooth), &[t, b, n])| {
                let d = now.sub(smooth);
                v3(d.dot(t), d.dot(b), d.dot(n))
            })
            .collect();
        true
    }

    /// Origin dipindah: mesh dasar ikut bergeser.
    pub(super) fn shift(&mut self, by: V3) {
        self.verts.iter_mut().for_each(|p| *p = p.sub(by));
    }
}

impl Object {
    /// Pasang mesh level `m.level` beserta semua data yang ikut.
    fn show_level(&mut self, m: Multires) {
        (self.verts, self.faces) = m.build(m.level);
        self.uv = m.uv_at(m.level);
        let count = self.verts.len();
        let mask = m.carried(&m.mask, m.level).pop().unwrap_or_default();
        self.mask = if mask.iter().any(|&x| x > 1e-4) { mask.iter().map(|x| x.clamp(0.0, 1.0)).collect() } else { Vec::new() };
        if let Some(skin) = &mut self.skin {
            skin.weights = m.carried(&m.weights, m.level);
            skin.weights.iter_mut().flatten().for_each(|w| *w = w.clamp(0.0, 1.0));
        }
        let deltas = m.carried(&m.shapes, m.level);
        for (shape, d) in self.shapes.iter_mut().zip(deltas.chunks_exact(3)) {
            shape.verts = (0..count).map(|i| self.verts[i].add(v3(d[0][i], d[1][i], d[2][i]))).collect();
        }
        self.multires = Some(m);
    }

    /// Catat UV, mask, bobot, dan shape key yang ada di level aktif.
    fn collect_data(&self, m: &mut Multires) {
        let count = self.verts.len();
        if self.has_uv() {
            let shown = m.uv_at(m.level);
            let same = shown.len() == self.uv.len()
                && shown.iter().flatten().zip(self.uv.iter().flatten()).all(|(a, b)| (a[0] - b[0]).abs() < 1e-5 && (a[1] - b[1]).abs() < 1e-5);
            if !same {
                (m.uv, m.uv_level) = (self.uv.clone(), m.level);
            }
        }
        let mask = if self.mask.len() == count { self.mask.clone() } else { vec![0.0; count] };
        let mut stored = std::mem::take(&mut m.mask);
        if mask.iter().all(|&x| x <= 1e-4) && m.carried(&stored, m.level).iter().flatten().any(|&x| x > 1e-4) {
            // Mask dihapus seluruhnya.
            stored = Carried::default();
        }
        m.update(&mut stored, vec![mask]);
        m.mask = stored;
        let weights = self.skin.as_ref().map_or(Vec::new(), |s| {
            s.weights
                .iter()
                .map(|w| {
                    let mut w = w.clone();
                    w.resize(count, 0.0);
                    w
                })
                .collect()
        });
        let mut stored = std::mem::take(&mut m.weights);
        m.update(&mut stored, weights);
        m.weights = stored;
        let mut deltas = Vec::new();
        for shape in &self.shapes {
            let fits = shape.verts.len() == count;
            let d: Vec<V3> = (0..count).map(|i| if fits { shape.verts[i].sub(self.verts[i]) } else { V3::ZERO }).collect();
            deltas.push(d.iter().map(|p| p.x).collect());
            deltas.push(d.iter().map(|p| p.y).collect());
            deltas.push(d.iter().map(|p| p.z).collect());
        }
        let mut stored = std::mem::take(&mut m.shapes);
        m.update(&mut stored, deltas);
        m.shapes = stored;
    }

    /// Multires yang masih cocok dengan mesh sekarang, sudah berisi pahatan terakhir.
    fn committed(&self) -> Option<Multires> {
        if self.editing_shape.is_some() {
            let mut o = self.clone();
            o.finish_shape();
            return o.committed();
        }
        let mut m = self.multires.clone()?;
        m.commit(&self.verts, &self.faces).then(|| {
            self.collect_data(&mut m);
            m
        })
    }

    /// Tambah satu level di atas level tertinggi dan pindah ke sana.
    pub fn multires_add(&mut self) -> Result<(), &'static str> {
        if self.editing_shape.is_some() {
            return Err("Selesaikan dulu edit shape key");
        }
        let mut m = self.committed().unwrap_or_else(|| {
            let mut m = Multires::new(0);
            (m.verts, m.faces) = (self.verts.clone(), self.faces.clone());
            self.collect_data(&mut m);
            m
        });
        let top = m.build(m.top());
        let corners: usize = top.1.iter().map(Vec::len).sum();
        if top.1.is_empty() || corners > MULTIRES_LIMIT {
            return Err("Sudah level tertinggi (batas muka)");
        }
        let count = subdivide_mesh(&top.0, &top.1).0.len();
        m.disp.push(vec![V3::ZERO; count]);
        m.level = m.top();
        self.show_level(m);
        Ok(())
    }

    pub fn multires_level(&mut self, level: usize) -> Result<(), &'static str> {
        if self.multires.is_none() {
            return Err("Belum ada Multires");
        }
        if self.editing_shape.is_some() {
            return Err("Selesaikan dulu edit shape key");
        }
        let Some(mut m) = self.committed() else {
            self.multires = None;
            return Err("Topologi berubah: Multires dilepas");
        };
        m.level = level.min(m.top());
        self.show_level(m);
        Ok(())
    }

    /// Buang level di atas level aktif.
    pub fn multires_delete_higher(&mut self) -> Result<(), &'static str> {
        let Some(mut m) = self.committed() else {
            self.multires = None;
            return Err("Topologi berubah: Multires dilepas");
        };
        for c in [&mut m.mask, &mut m.weights, &mut m.shapes] {
            if c.level > m.level {
                let mut channels = std::mem::take(&mut c.channels);
                let count = self.verts.len();
                channels.iter_mut().for_each(|x| x.truncate(count));
                *c = Carried { level: m.level, channels };
            }
        }
        if m.uv_level > m.level {
            (m.uv, m.uv_level) = (m.uv_at(m.level), m.level);
        }
        m.disp.truncate(m.level);
        self.multires = (m.top() > 0).then_some(m);
        Ok(())
    }

    /// Baris berkas proyek.
    pub(super) fn multires_lines(&self) -> Vec<String> {
        let Some(m) = self.committed() else { return Vec::new() };
        let text = |v: V3| format!("{} {} {}", v.x, v.y, v.z);
        let mut out = vec![format!("mr {} {}", m.level, m.uv_level)];
        out.extend(m.verts.iter().map(|&v| format!("mrv {}", text(v))));
        out.extend(m.faces.iter().map(|f| format!("mrf {}", f.iter().map(|k| k.to_string()).collect::<Vec<_>>().join(" "))));
        for f in &m.uv {
            out.push(format!("mru {}", f.iter().map(|c| format!("{} {}", c[0], c[1])).collect::<Vec<_>>().join(" ")));
        }
        out.extend(m.disp.iter().map(|d| format!("mrd {}", d.iter().map(|&v| text(v)).collect::<Vec<_>>().join(" "))));
        // Bobot dan shape key dari level yang lebih tinggi (mask tidak disimpan).
        for (kind, c) in [(0, &m.weights), (1, &m.shapes)] {
            if c.level > m.level {
                for channel in &c.channels {
                    out.push(format!("mrc {kind} {} {}", c.level, channel.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" ")));
                }
            }
        }
        out
    }
}
