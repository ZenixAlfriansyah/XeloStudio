//! Boolean (CSG) dengan pohon BSP, tanpa rekursi agar aman di HP.

use super::*;

#[derive(Clone)]
struct Poly {
    p: Vec<V3>,
    n: V3,
    w: f32,
}

impl Poly {
    fn new(p: Vec<V3>) -> Poly {
        let n = newell(&p);
        let w = n.dot(p[0]);
        Poly { p, n, w }
    }
    fn flip(&mut self) {
        self.p.reverse();
        self.n = self.n.mul(-1.0);
        self.w = -self.w;
    }
}

const EPS: f32 = 1e-4;

#[derive(Default)]
struct Split {
    co_front: Vec<Poly>,
    co_back: Vec<Poly>,
    front: Vec<Poly>,
    back: Vec<Poly>,
}

fn split(n: V3, w: f32, poly: Poly, out: &mut Split) {
    let side: Vec<i8> = poly.p.iter().map(|&v| n.dot(v) - w).map(|t| if t < -EPS { -1 } else if t > EPS { 1 } else { 0 }).collect();
    match (side.iter().any(|&s| s > 0), side.iter().any(|&s| s < 0)) {
        (false, false) => {
            if n.dot(poly.n) > 0.0 { out.co_front.push(poly) } else { out.co_back.push(poly) }
        }
        (true, false) => out.front.push(poly),
        (false, true) => out.back.push(poly),
        (true, true) => {
            let (mut f, mut b) = (Vec::new(), Vec::new());
            let len = poly.p.len();
            for i in 0..len {
                let j = (i + 1) % len;
                let (a, c) = (poly.p[i], poly.p[j]);
                if side[i] >= 0 {
                    f.push(a);
                }
                if side[i] <= 0 {
                    b.push(a);
                }
                if side[i] * side[j] < 0 {
                    let t = (w - n.dot(a)) / n.dot(c.sub(a));
                    let v = a.add(c.sub(a).mul(t));
                    f.push(v);
                    b.push(v);
                }
            }
            for (part, list) in [(f, &mut out.front), (b, &mut out.back)] {
                if part.len() >= 3 {
                    list.push(Poly { p: part, n: poly.n, w: poly.w });
                }
            }
        }
    }
}

struct Node {
    n: V3,
    w: f32,
    polys: Vec<Poly>,
    front: Option<usize>,
    back: Option<usize>,
}

struct Tree(Vec<Node>);

impl Tree {
    fn new(polys: Vec<Poly>) -> Tree {
        let mut tree = Tree(Vec::new());
        tree.add(polys);
        tree
    }

    fn add(&mut self, polys: Vec<Poly>) {
        if polys.is_empty() {
            return;
        }
        if self.0.is_empty() {
            self.0.push(Node { n: polys[0].n, w: polys[0].w, polys: Vec::new(), front: None, back: None });
        }
        let mut work = vec![(0usize, polys)];
        while let Some((id, list)) = work.pop() {
            if self.0.len() > 20000 {
                return;
            }
            let (n, w) = (self.0[id].n, self.0[id].w);
            let mut s = Split::default();
            for p in list {
                split(n, w, p, &mut s);
            }
            self.0[id].polys.append(&mut s.co_front);
            self.0[id].polys.append(&mut s.co_back);
            for (front, list) in [(true, s.front), (false, s.back)] {
                if list.is_empty() {
                    continue;
                }
                let child = if front { self.0[id].front } else { self.0[id].back };
                let child = child.unwrap_or_else(|| {
                    let new = self.0.len();
                    self.0.push(Node { n: list[0].n, w: list[0].w, polys: Vec::new(), front: None, back: None });
                    if front { self.0[id].front = Some(new) } else { self.0[id].back = Some(new) }
                    new
                });
                work.push((child, list));
            }
        }
    }

    fn invert(&mut self) {
        for node in &mut self.0 {
            node.polys.iter_mut().for_each(Poly::flip);
            node.n = node.n.mul(-1.0);
            node.w = -node.w;
            std::mem::swap(&mut node.front, &mut node.back);
        }
    }

    /// Membuang bagian `polys` yang berada di dalam benda pohon ini.
    fn clip(&self, polys: Vec<Poly>) -> Vec<Poly> {
        if self.0.is_empty() {
            return polys;
        }
        let mut out = Vec::new();
        let mut work = vec![(0usize, polys)];
        while let Some((id, list)) = work.pop() {
            let node = &self.0[id];
            let mut s = Split::default();
            for p in list {
                split(node.n, node.w, p, &mut s);
            }
            s.front.append(&mut s.co_front);
            s.back.append(&mut s.co_back);
            match node.front {
                Some(c) => work.push((c, s.front)),
                None => out.append(&mut s.front),
            }
            if let Some(c) = node.back {
                work.push((c, s.back));
            }
        }
        out
    }

    fn clip_to(&mut self, other: &Tree) {
        for node in &mut self.0 {
            node.polys = other.clip(std::mem::take(&mut node.polys));
        }
    }

    fn all(&self) -> Vec<Poly> {
        self.0.iter().flat_map(|n| n.polys.iter().cloned()).collect()
    }
}

fn polygons(o: &Object) -> Vec<Poly> {
    let mirrored = o.xf().det() < 0.0;
    let mut out = Vec::new();
    for f in &o.faces {
        let mut w: Vec<V3> = f.iter().map(|&i| o.world(o.verts[i])).collect();
        if mirrored {
            w.reverse();
        }
        // Segitiga selalu datar dan cembung, syarat pohon BSP.
        for t in triangulate(&w) {
            let tri = vec![w[t[0]], w[t[1]], w[t[2]]];
            if tri[1].sub(tri[0]).cross(tri[2].sub(tri[0])).len() > 1e-7 {
                out.push(Poly::new(tri));
            }
        }
    }
    out
}

/// op: 0 = a - b, 1 = a + b, 2 = a ∩ b. Kedua benda sebaiknya tertutup.
pub fn apply(a: &mut Object, b: &Object, op: usize) {
    let (pa, pb) = (polygons(a), polygons(b));
    if pa.is_empty() || pb.is_empty() || pa.len() + pb.len() > 3000 {
        return;
    }
    let (mut ta, mut tb) = (Tree::new(pa), Tree::new(pb));
    match op {
        2 => {
            ta.invert();
            tb.clip_to(&ta);
            tb.invert();
            ta.clip_to(&tb);
            tb.clip_to(&ta);
            ta.add(tb.all());
            ta.invert();
        }
        _ => {
            if op == 0 {
                ta.invert();
            }
            ta.clip_to(&tb);
            tb.clip_to(&ta);
            tb.invert();
            tb.clip_to(&ta);
            tb.invert();
            ta.add(tb.all());
            if op == 0 {
                ta.invert();
            }
        }
    }
    let back = a.xf().inverse();
    let mirrored = back.det() < 0.0;
    a.verts.clear();
    a.faces.clear();
    for poly in ta.all() {
        let base = a.verts.len();
        a.verts.extend(poly.p.iter().map(|&v| back.apply(v)));
        let mut face: Vec<usize> = (base..a.verts.len()).collect();
        if mirrored {
            face.reverse();
        }
        a.faces.push(face);
    }
    a.weld(5e-4);
}
