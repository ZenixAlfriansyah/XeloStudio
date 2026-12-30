//! Operasi mesh di Mode Edit, serta gabung/pisah objek.

use super::*;
use std::collections::{BTreeMap, BTreeSet};

/// Sisi berarah semua muka: (dari, ke) -> nomor muka.
fn directed(faces: &[Vec<usize>]) -> BTreeMap<(usize, usize), usize> {
    let mut out = BTreeMap::new();
    for (fi, f) in faces.iter().enumerate() {
        for a in 0..f.len() {
            out.insert((f[a], f[(a + 1) % f.len()]), fi);
        }
    }
    out
}

/// Sisi tepi (hanya dipakai satu arah).
pub fn boundary(faces: &[Vec<usize>]) -> BTreeSet<(usize, usize)> {
    let all = directed(faces);
    all.keys().copied().filter(|&(a, b)| !all.contains_key(&(b, a))).collect()
}

/// Merangkai sisi menjadi lingkaran tertutup; None bila ada yang terputus atau bercabang.
pub fn loops(edges: &BTreeSet<(usize, usize)>) -> Option<Vec<Vec<usize>>> {
    let mut near: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for &(a, b) in edges {
        near.entry(a).or_default().push(b);
        near.entry(b).or_default().push(a);
    }
    if near.values().any(|n| n.len() != 2) {
        return None;
    }
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for &start in near.keys() {
        if seen.contains(&start) {
            continue;
        }
        let mut ring = vec![start];
        seen.insert(start);
        let mut current = start;
        while let Some(&next) = near[&current].iter().find(|n| !seen.contains(n)) {
            ring.push(next);
            seen.insert(next);
            current = next;
        }
        if ring.len() < 3 {
            return None;
        }
        out.push(ring);
    }
    Some(out)
}

impl Object {
    /// Menarik satu muka keluar sejauh `dist`.
    #[cfg(test)]
    pub fn extrude(&mut self, face: usize, dist: f32) {
        self.extrude_faces(&BTreeSet::from([face]), dist);
    }

    /// Menarik sekumpulan muka sebagai satu wilayah: dinding hanya dibuat di
    /// tepi luar wilayah. Nomor muka terpilih tidak berubah.
    pub fn extrude_faces(&mut self, faces: &BTreeSet<usize>, dist: f32) {
        let chosen: Vec<usize> = faces.iter().copied().filter(|&f| f < self.faces.len()).collect();
        let mut sides = BTreeSet::new();
        let mut normals: BTreeMap<usize, V3> = BTreeMap::new();
        for &f in &chosen {
            let n = self.normal(f);
            let face = &self.faces[f];
            for a in 0..face.len() {
                sides.insert((face[a], face[(a + 1) % face.len()]));
                let sum = normals.entry(face[a]).or_insert(V3::ZERO);
                *sum = sum.add(n);
            }
        }
        let mut new_id = BTreeMap::new();
        for (&i, &n) in &normals {
            new_id.insert(i, self.verts.len());
            let p = self.verts[i].add(n.norm().mul(dist));
            self.verts.push(p);
        }
        for &(a, b) in &sides {
            if !sides.contains(&(b, a)) {
                self.faces.push(vec![a, b, new_id[&b], new_id[&a]]);
            }
        }
        for &f in &chosen {
            for i in &mut self.faces[f] {
                *i = new_id[i];
            }
        }
        self.remove_loose(normals.keys().copied().collect());
    }

    /// Membuang titik di `candidates` yang tidak dipakai muka mana pun.
    pub fn remove_loose(&mut self, candidates: BTreeSet<usize>) {
        let used: BTreeSet<usize> = self.faces.iter().flatten().copied().collect();
        let mut map = vec![0usize; self.verts.len()];
        let mut kept = Vec::with_capacity(self.verts.len());
        for (i, &p) in self.verts.iter().enumerate() {
            if used.contains(&i) || !candidates.contains(&i) {
                map[i] = kept.len();
                kept.push(p);
            }
        }
        for f in &mut self.faces {
            for i in f.iter_mut() {
                *i = map[*i];
            }
        }
        self.verts = kept;
    }

    /// Semua sisi unik sebagai pasangan (kecil, besar).
    pub fn edges(&self) -> BTreeSet<(usize, usize)> {
        if let Some(c) = &self.curve {
            // Kurva: garis antar titik kontrol.
            let n = self.verts.len();
            let count = if c.closed && n > 2 { n } else { n.saturating_sub(1) };
            return (0..count).map(|i| edge_key(i, (i + 1) % n)).collect();
        }
        directed(&self.faces).keys().map(|&(a, b)| edge_key(a, b)).collect()
    }

    /// Menghapus elemen terpilih beserta muka yang memakainya.
    pub fn delete(&mut self, sel: &Elements) {
        if self.curve.is_some() {
            let gone = sel.moved_verts(self);
            let mut i = 0;
            self.verts.retain(|_| {
                i += 1;
                !gone.contains(&(i - 1))
            });
            return;
        }
        let old = std::mem::take(&mut self.faces);
        let mut touched = BTreeSet::new();
        for (fi, f) in old.into_iter().enumerate() {
            let gone = sel.faces.contains(&fi)
                || f.iter().any(|i| sel.verts.contains(i))
                || (0..f.len()).any(|a| sel.edges.contains(&edge_key(f[a], f[(a + 1) % f.len()])));
            if gone {
                touched.extend(f);
            } else {
                self.faces.push(f);
            }
        }
        touched.extend(sel.verts.iter().copied().filter(|&i| i < self.verts.len()));
        self.remove_loose(touched);
    }

    /// Membuat muka kecil di dalam muka terpilih.
    pub fn inset(&mut self, face: usize, k: f32) {
        if face >= self.faces.len() {
            return;
        }
        let c = self.center(face);
        let old = self.faces[face].clone();
        let start = self.verts.len();
        for &i in &old {
            let p = self.verts[i];
            self.verts.push(p.add(c.sub(p).mul(k)));
        }
        for a in 0..old.len() {
            let b = (a + 1) % old.len();
            self.faces.push(vec![old[a], old[b], start + b, start + a]);
        }
        self.faces[face] = (start..start + old.len()).collect();
    }

    /// Membagi semua muka menjadi segiempat; titik tengah sisi dipakai bersama.
    pub fn subdivide(&mut self) {
        if self.faces.len() > 2000 {
            return;
        }
        let mut mids: BTreeMap<(usize, usize), usize> = BTreeMap::new();
        let mut out = Vec::new();
        for face in 0..self.faces.len() {
            let f = self.faces[face].clone();
            let center = self.center(face);
            let ci = self.verts.len();
            self.verts.push(center);
            let mut m = Vec::new();
            for a in 0..f.len() {
                let (i, j) = (f[a], f[(a + 1) % f.len()]);
                let p = self.verts[i].add(self.verts[j]).mul(0.5);
                let verts = &mut self.verts;
                m.push(*mids.entry(edge_key(i, j)).or_insert_with(|| {
                    verts.push(p);
                    verts.len() - 1
                }));
            }
            for a in 0..f.len() {
                out.push(vec![f[a], m[a], ci, m[(a + f.len() - 1) % f.len()]]);
            }
        }
        self.faces = out;
    }

    /// Menyisipkan titik baru pada sisi-sisi di `cuts` (posisi 0..1 dari titik
    /// bernomor kecil ke besar), ke semua muka yang memakainya.
    fn split_edges(&mut self, cuts: &BTreeMap<(usize, usize), f32>) -> BTreeMap<(usize, usize), usize> {
        let mut ids = BTreeMap::new();
        for (&(a, b), &t) in cuts {
            ids.insert((a, b), self.verts.len());
            let p = self.verts[a].add(self.verts[b].sub(self.verts[a]).mul(t));
            self.verts.push(p);
        }
        for f in &mut self.faces {
            let mut out = Vec::with_capacity(f.len());
            for a in 0..f.len() {
                out.push(f[a]);
                if let Some(&id) = ids.get(&edge_key(f[a], f[(a + 1) % f.len()])) {
                    out.push(id);
                }
            }
            *f = out;
        }
        ids
    }

    /// Membelah muka di antara dua titik pada tepinya. False bila bersebelahan.
    fn split_face(&mut self, face: usize, a: usize, b: usize) -> bool {
        let f = self.faces[face].clone();
        let (Some(i), Some(j)) = (f.iter().position(|&v| v == a), f.iter().position(|&v| v == b)) else { return false };
        let (i, j) = (i.min(j), i.max(j));
        if j - i < 2 || f.len() - (j - i) < 2 {
            return false;
        }
        self.faces[face] = f[i..=j].to_vec();
        self.faces.push(f[j..].iter().chain(&f[..=i]).copied().collect());
        true
    }

    /// Loop cut: membelah cincin segiempat yang melewati sisi `start`.
    /// Mengembalikan sisi-sisi baru.
    pub fn loop_cut(&mut self, start: (usize, usize)) -> BTreeSet<(usize, usize)> {
        let sides = directed(&self.faces);
        let mut ring = BTreeSet::from([edge_key(start.0, start.1)]);
        let mut cut_faces = BTreeSet::new();
        for first in [(start.0, start.1), (start.1, start.0)] {
            let mut edge = first;
            while let Some(&fi) = sides.get(&edge) {
                let f = &self.faces[fi];
                if f.len() != 4 || !cut_faces.insert(fi) {
                    break;
                }
                let i = f.iter().position(|&v| v == edge.0).unwrap_or(0);
                // Sisi seberang, lalu lanjut ke muka tetangganya.
                let (c, d) = (f[(i + 2) % 4], f[(i + 3) % 4]);
                ring.insert(edge_key(c, d));
                edge = (d, c);
            }
        }
        if cut_faces.is_empty() {
            return BTreeSet::new();
        }
        let ids = self.split_edges(&ring.iter().map(|&e| (e, 0.5)).collect());
        let new: BTreeSet<usize> = ids.values().copied().collect();
        let mut made = BTreeSet::new();
        for fi in cut_faces {
            let mids: Vec<usize> = self.faces[fi].iter().copied().filter(|v| new.contains(v)).collect();
            if mids.len() == 2 && self.split_face(fi, mids[0], mids[1]) {
                made.insert(edge_key(mids[0], mids[1]));
            }
        }
        made
    }

    /// Pisau: memotong sisi pada posisi `cuts` lalu menghubungkan titik potong
    /// dalam tiap muka. Mengembalikan jumlah muka yang terbelah.
    pub fn knife(&mut self, cuts: &BTreeMap<(usize, usize), f32>) -> usize {
        let new: BTreeSet<usize> = self.split_edges(cuts).values().copied().collect();
        let mut split = 0;
        for fi in 0..self.faces.len() {
            let points: Vec<usize> = self.faces[fi].iter().copied().filter(|v| new.contains(v)).collect();
            if points.len() >= 2 && self.split_face(fi, points[0], points[1]) {
                split += 1;
            }
        }
        split
    }

    /// Bevel: mengganti tiap sisi terpilih dengan bidang miring selebar `width`.
    /// Hanya untuk sisi yang diapit dua muka. False bila tidak ada yang bisa.
    pub fn bevel(&mut self, edges: &BTreeSet<(usize, usize)>, width: f32) -> bool {
        let sides = directed(&self.faces);
        let chosen: BTreeSet<(usize, usize)> =
            edges.iter().map(|&(a, b)| edge_key(a, b)).filter(|&(a, b)| sides.contains_key(&(a, b)) && sides.contains_key(&(b, a))).collect();
        if chosen.is_empty() {
            return false;
        }
        let open_before = boundary(&self.faces);
        let touched: BTreeSet<usize> = chosen.iter().flat_map(|&(a, b)| [a, b]).collect();
        let old = self.faces.clone();
        let original = self.verts.clone();
        let is_chosen = |a: usize, b: usize| chosen.contains(&edge_key(a, b));
        // Jarak geser dibatasi supaya titik baru tidak saling melewati.
        let reach = |v: usize, u: usize| width.min(original[u].sub(original[v]).len() * 0.45);

        // Titik geser pada sisi yang tidak dipilih: (titik, ujung lain).
        let mut slide: BTreeMap<(usize, usize), usize> = BTreeMap::new();
        for f in &old {
            let n = f.len();
            for i in 0..n {
                let (p, v, q) = (f[(i + n - 1) % n], f[i], f[(i + 1) % n]);
                for (sel, other) in [(is_chosen(p, v), q), (is_chosen(v, q), p)] {
                    let free = if other == q { !is_chosen(v, q) } else { !is_chosen(p, v) };
                    if sel && free && !slide.contains_key(&(v, other)) {
                        slide.insert((v, other), self.verts.len());
                        self.verts.push(original[v].add(original[other].sub(original[v]).norm().mul(reach(v, other))));
                    }
                }
            }
        }
        // (muka, titik lama) -> (titik menghadap sisi sebelumnya, sisi sesudahnya).
        let mut corner: BTreeMap<(usize, usize), (usize, usize)> = BTreeMap::new();
        for (fi, f) in old.iter().enumerate() {
            let n = f.len();
            let mut out = Vec::with_capacity(n + 2);
            for i in 0..n {
                let (p, v, q) = (f[(i + n - 1) % n], f[i], f[(i + 1) % n]);
                if !touched.contains(&v) {
                    out.push(v);
                    continue;
                }
                let (a, b) = match (is_chosen(p, v), is_chosen(v, q)) {
                    (true, true) => {
                        // Titik di dalam muka, berjarak `width` dari kedua sisi.
                        let (u1, u2) = (original[p].sub(original[v]).norm(), original[q].sub(original[v]).norm());
                        let sin = u1.cross(u2).len().max(0.2);
                        let w = reach(v, p).min(reach(v, q));
                        let id = self.verts.len();
                        self.verts.push(original[v].add(u1.add(u2).mul(w / sin)));
                        (id, id)
                    }
                    (true, false) => (slide[&(v, q)], slide[&(v, q)]),
                    (false, true) => (slide[&(v, p)], slide[&(v, p)]),
                    (false, false) => (slide.get(&(v, p)).copied().unwrap_or(v), slide.get(&(v, q)).copied().unwrap_or(v)),
                };
                corner.insert((fi, v), (a, b));
                out.push(a);
                if b != a {
                    out.push(b);
                }
            }
            self.faces[fi] = out;
        }
        for &(a, b) in &chosen {
            let (f1, f2) = (sides[&(a, b)], sides[&(b, a)]);
            // Di muka f1 sisi a->b keluar dari a; di f2 masuk ke a.
            let quad = vec![corner[&(f1, b)].0, corner[&(f1, a)].1, corner[&(f2, a)].0, corner[&(f2, b)].1];
            self.faces.push(quad);
        }
        // Lubang yang tersisa di sudut ditutup.
        let open: BTreeSet<(usize, usize)> = boundary(&self.faces).into_iter().filter(|e| !open_before.contains(e)).collect();
        let next: BTreeMap<usize, usize> = open.iter().map(|&(a, b)| (b, a)).collect();
        let mut done = BTreeSet::new();
        for &start in next.keys() {
            let mut ring = Vec::new();
            let mut v = start;
            while done.insert(v) {
                ring.push(v);
                match next.get(&v) {
                    Some(&n) => v = n,
                    None => break,
                }
            }
            if ring.len() >= 3 && next.get(ring.last().unwrap_or(&start)) == Some(&start) {
                self.faces.push(ring);
            }
        }
        self.remove_loose(touched);
        true
    }

    /// Membuang titik berurutan yang sama dan muka yang jadi terlalu kecil.
    fn clean_faces(&mut self) {
        for f in &mut self.faces {
            f.dedup();
            while f.len() > 1 && f.first() == f.last() {
                f.pop();
            }
        }
        self.faces.retain(|f| f.len() >= 3 && f.iter().collect::<BTreeSet<_>>().len() == f.len());
    }

    /// Menyatukan titik-titik menjadi satu di tengah-tengahnya.
    pub fn merge(&mut self, ids: &BTreeSet<usize>) -> bool {
        let ids: Vec<usize> = ids.iter().copied().filter(|&i| i < self.verts.len()).collect();
        if ids.len() < 2 {
            return false;
        }
        let mid = ids.iter().fold(V3::ZERO, |a, &i| a.add(self.verts[i])).mul(1.0 / ids.len() as f32);
        let keep = ids[0];
        self.verts[keep] = mid;
        for f in &mut self.faces {
            for v in f.iter_mut() {
                if ids.contains(v) {
                    *v = keep;
                }
            }
        }
        self.clean_faces();
        let gone: BTreeSet<usize> = ids[1..].iter().copied().collect();
        if self.curve.is_some() {
            let mut i = 0;
            self.verts.retain(|_| {
                i += 1;
                !gone.contains(&(i - 1))
            });
        } else {
            self.remove_loose(gone);
        }
        true
    }

    /// Menyatukan titik yang jaraknya kurang dari `dist`. Mengembalikan jumlahnya.
    pub fn weld(&mut self, dist: f32) -> usize {
        let cell = |p: V3| [(p.x / dist).floor() as i64, (p.y / dist).floor() as i64, (p.z / dist).floor() as i64];
        let mut grid: BTreeMap<[i64; 3], Vec<usize>> = BTreeMap::new();
        let mut map: Vec<usize> = (0..self.verts.len()).collect();
        for (i, &p) in self.verts.iter().enumerate() {
            let c = cell(p);
            let mut found = None;
            for d in 0..27i64 {
                let k = [c[0].saturating_add(d % 3 - 1), c[1].saturating_add(d / 3 % 3 - 1), c[2].saturating_add(d / 9 - 1)];
                if let Some(j) = grid.get(&k).into_iter().flatten().find(|&&j| self.verts[j].sub(p).len() < dist) {
                    found = Some(*j);
                    break;
                }
            }
            match found {
                Some(j) => map[i] = j,
                None => grid.entry(c).or_default().push(i),
            }
        }
        let gone: BTreeSet<usize> = (0..map.len()).filter(|&i| map[i] != i).collect();
        if gone.is_empty() {
            return 0;
        }
        for f in &mut self.faces {
            for v in f.iter_mut() {
                *v = map[*v];
            }
        }
        self.clean_faces();
        let count = gone.len();
        self.remove_loose(gone);
        count
    }

    /// Arah urutan `ring` supaya cocok dengan muka tetangganya.
    fn oriented(&self, mut ring: Vec<usize>) -> Vec<usize> {
        let sides = directed(&self.faces);
        let (mut same, mut opposite) = (0, 0);
        for a in 0..ring.len() {
            let (i, j) = (ring[a], ring[(a + 1) % ring.len()]);
            same += sides.contains_key(&(i, j)) as i32;
            opposite += sides.contains_key(&(j, i)) as i32;
        }
        if same > opposite {
            ring.reverse();
        }
        ring
    }

    /// Fill: membuat muka dari titik/sisi terpilih.
    pub fn fill(&mut self, sel: &Elements) -> bool {
        let ids: Vec<usize> = sel.moved_verts(self).into_iter().collect();
        if ids.len() < 3 {
            return false;
        }
        // Bila sisi terpilih membentuk satu lingkaran, pakai urutannya.
        let ring = match loops(&sel.edges) {
            Some(mut l) if l.len() == 1 && l[0].len() == ids.len() => l.remove(0),
            _ => {
                let mid = ids.iter().fold(V3::ZERO, |a, &i| a.add(self.verts[i])).mul(1.0 / ids.len() as f32);
                let arm = |i: usize| self.verts[i].sub(mid);
                let u = arm(ids[0]).norm();
                let n = ids.iter().map(|&i| u.cross(arm(i))).fold(u.cross(arm(ids[1])), |best, c| if c.len() > best.len() { c } else { best }).norm();
                let side = n.cross(u);
                let mut ring = ids.clone();
                ring.sort_by(|&a, &b| arm(a).dot(side).atan2(arm(a).dot(u)).total_cmp(&arm(b).dot(side).atan2(arm(b).dot(u))));
                ring
            }
        };
        let set: BTreeSet<usize> = ring.iter().copied().collect();
        if self.faces.iter().any(|f| f.len() == set.len() && f.iter().all(|v| set.contains(v))) {
            return false;
        }
        let face = self.oriented(ring);
        self.faces.push(face);
        true
    }

    /// Bridge: menghubungkan dua lingkaran sisi (atau dua muka) dengan segiempat.
    pub fn bridge(&mut self, sel: &Elements) -> bool {
        let faces: Vec<usize> = sel.faces.iter().copied().filter(|&f| f < self.faces.len()).collect();
        let rings = if faces.len() == 2 {
            vec![self.faces[faces[0]].clone(), self.faces[faces[1]].clone()]
        } else {
            let mut edges = sel.edges.clone();
            if edges.is_empty() {
                edges = self.edges().into_iter().filter(|(a, b)| sel.verts.contains(a) && sel.verts.contains(b)).collect();
            }
            loops(&edges).unwrap_or_default()
        };
        if rings.len() != 2 || rings[0].len() != rings[1].len() || rings[0].iter().any(|v| rings[1].contains(v)) {
            return false;
        }
        if faces.len() == 2 {
            self.faces.remove(faces[1].max(faces[0]));
            self.faces.remove(faces[1].min(faces[0]));
        }
        let a = self.oriented(rings[0].clone());
        let n = a.len();
        // Cari arah dan titik awal lingkaran kedua dengan jarak total terpendek.
        let mut best: Option<(f32, Vec<usize>)> = None;
        for reverse in [false, true] {
            let mut b = rings[1].clone();
            if reverse {
                b.reverse();
            }
            for shift in 0..n {
                let turned: Vec<usize> = (0..n).map(|i| b[(i + shift) % n]).collect();
                let cost: f32 = (0..n).map(|i| self.verts[a[i]].sub(self.verts[turned[i]]).len()).sum();
                if best.as_ref().map_or(true, |x| cost < x.0 - 1e-5) {
                    best = Some((cost, turned));
                }
            }
        }
        let Some((_, b)) = best else { return false };
        for i in 0..n {
            let j = (i + 1) % n;
            self.faces.push(vec![a[i], a[j], b[j], b[i]]);
        }
        true
    }

    /// Memisahkan muka terpilih menjadi objek baru.
    pub fn separate(&mut self, faces: &BTreeSet<usize>) -> Option<Object> {
        if faces.is_empty() || faces.len() >= self.faces.len() {
            return None;
        }
        let mut part = self.clone();
        part.faces = faces.iter().filter_map(|&f| self.faces.get(f).cloned()).collect();
        part.remove_loose((0..part.verts.len()).collect());
        part.name = format!("{} pisah", self.name);
        part.keys.clear();
        self.delete(&Elements { faces: faces.clone(), ..Default::default() });
        Some(part)
    }

    /// Menambahkan mesh `other` ke objek ini tanpa memindahkannya di dunia.
    pub fn absorb(&mut self, other: &Object) {
        let into = self.xf().inverse().mul(&other.xf());
        let base = self.verts.len();
        self.verts.extend(other.verts.iter().map(|&p| into.apply(p)));
        let mirrored = into.det() < 0.0;
        for f in &other.faces {
            let mut g: Vec<usize> = f.iter().map(|&i| i + base).collect();
            if mirrored {
                g.reverse();
            }
            self.faces.push(g);
        }
    }
}
