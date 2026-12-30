//! Objek Curve (pipa mengikuti titik kontrol) dan Text (huruf 5x7 bertebal).

use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Curve {
    pub closed: bool,
    /// Tebal pipa; 0 = hanya garis.
    pub radius: f32,
    /// Jumlah potongan tiap ruas.
    pub res: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Text {
    pub content: String,
    pub depth: f32,
}

impl Object {
    pub fn new_curve() -> Object {
        let mut o = Object::empty("Kurva");
        o.verts = vec![v3(-2.0, 0.0, 0.0), v3(-0.7, 1.2, 0.0), v3(0.7, -0.2, 0.0), v3(2.0, 1.0, 0.0)];
        o.curve = Some(Curve { closed: false, radius: 0.15, res: 8 });
        o
    }

    pub fn new_text(content: &str) -> Object {
        let mut o = Object::empty("Teks");
        o.text = Some(Text { content: content.to_string(), depth: 0.3 });
        o
    }
}

/// Titik halus Catmull-Rom yang melewati semua titik kontrol.
pub fn curve_path(points: &[V3], c: &Curve) -> Vec<V3> {
    let n = points.len();
    if n < 2 {
        return points.to_vec();
    }
    let closed = c.closed && n > 2;
    let at = |i: isize| {
        if closed {
            points[i.rem_euclid(n as isize) as usize]
        } else if i < 0 {
            points[0].mul(2.0).sub(points[1])
        } else if i >= n as isize {
            points[n - 1].mul(2.0).sub(points[n - 2])
        } else {
            points[i as usize]
        }
    };
    let spans = if closed { n } else { n - 1 };
    let mut out = Vec::new();
    for s in 0..spans as isize {
        let (p0, p1, p2, p3) = (at(s - 1), at(s), at(s + 1), at(s + 2));
        for k in 0..c.res {
            let t = k as f32 / c.res as f32;
            let a = p1.mul(2.0);
            let b = p2.sub(p0).mul(t);
            let d = p0.mul(2.0).sub(p1.mul(5.0)).add(p2.mul(4.0)).sub(p3).mul(t * t);
            let e = p1.mul(3.0).sub(p0).sub(p2.mul(3.0)).add(p3).mul(t * t * t);
            out.push(a.add(b).add(d).add(e).mul(0.5));
        }
    }
    if !closed {
        out.push(points[n - 1]);
    }
    out
}

fn tube(o: &mut Object, c: &Curve) {
    const SIDES: usize = 8;
    let path = curve_path(&o.verts, c);
    o.verts.clear();
    o.faces.clear();
    if path.len() < 2 || c.radius <= 0.0 {
        return;
    }
    let closed = c.closed && path.len() > 2;
    let n = path.len();
    let mut up = v3(0.0, 1.0, 0.0);
    for i in 0..n {
        let prev = if i > 0 { path[i - 1] } else if closed { path[n - 1] } else { path[0] };
        let next = if i + 1 < n { path[i + 1] } else if closed { path[0] } else { path[n - 1] };
        let dir = next.sub(prev).norm();
        // Bingkai dibawa dari titik sebelumnya supaya pipa tidak memuntir.
        let mut side = up.sub(dir.mul(up.dot(dir)));
        if side.len() < 1e-3 {
            side = v3(1.0, 0.0, 0.0).sub(dir.mul(dir.x));
        }
        up = side.norm();
        let other = dir.cross(up);
        for k in 0..SIDES {
            let a = k as f32 / SIDES as f32 * std::f32::consts::TAU;
            o.verts.push(path[i].add(up.mul(a.cos() * c.radius)).add(other.mul(a.sin() * c.radius)));
        }
    }
    let rings = if closed { n } else { n - 1 };
    for i in 0..rings {
        let j = (i + 1) % n;
        for k in 0..SIDES {
            let l = (k + 1) % SIDES;
            o.faces.push(vec![i * SIDES + k, i * SIDES + l, j * SIDES + l, j * SIDES + k]);
        }
    }
    if !closed {
        o.faces.push((0..SIDES).rev().collect());
        o.faces.push(((n - 1) * SIDES..n * SIDES).collect());
    }
}

/// Huruf 5x7: tujuh baris dari atas, tiap baris 5 bit.
fn glyph(c: char) -> [u8; 7] {
    match c {
        'A' => [14, 17, 17, 31, 17, 17, 17],
        'B' => [30, 17, 17, 30, 17, 17, 30],
        'C' => [14, 17, 16, 16, 16, 17, 14],
        'D' => [30, 17, 17, 17, 17, 17, 30],
        'E' => [31, 16, 16, 30, 16, 16, 31],
        'F' => [31, 16, 16, 30, 16, 16, 16],
        'G' => [14, 17, 16, 23, 17, 17, 15],
        'H' => [17, 17, 17, 31, 17, 17, 17],
        'I' => [14, 4, 4, 4, 4, 4, 14],
        'J' => [7, 2, 2, 2, 2, 18, 12],
        'K' => [17, 18, 20, 24, 20, 18, 17],
        'L' => [16, 16, 16, 16, 16, 16, 31],
        'M' => [17, 27, 21, 21, 17, 17, 17],
        'N' => [17, 25, 21, 19, 17, 17, 17],
        'O' => [14, 17, 17, 17, 17, 17, 14],
        'P' => [30, 17, 17, 30, 16, 16, 16],
        'Q' => [14, 17, 17, 17, 21, 18, 13],
        'R' => [30, 17, 17, 30, 20, 18, 17],
        'S' => [15, 16, 16, 14, 1, 1, 30],
        'T' => [31, 4, 4, 4, 4, 4, 4],
        'U' => [17, 17, 17, 17, 17, 17, 14],
        'V' => [17, 17, 17, 17, 17, 10, 4],
        'W' => [17, 17, 17, 21, 21, 21, 10],
        'X' => [17, 17, 10, 4, 10, 17, 17],
        'Y' => [17, 17, 10, 4, 4, 4, 4],
        'Z' => [31, 1, 2, 4, 8, 16, 31],
        '0' => [14, 17, 19, 21, 25, 17, 14],
        '1' => [4, 12, 4, 4, 4, 4, 14],
        '2' => [14, 17, 1, 2, 4, 8, 31],
        '3' => [31, 2, 4, 2, 1, 17, 14],
        '4' => [2, 6, 10, 18, 31, 2, 2],
        '5' => [31, 16, 30, 1, 1, 17, 14],
        '6' => [6, 8, 16, 30, 17, 17, 14],
        '7' => [31, 1, 2, 4, 8, 8, 8],
        '8' => [14, 17, 17, 14, 17, 17, 14],
        '9' => [14, 17, 17, 15, 1, 2, 12],
        '.' => [0, 0, 0, 0, 0, 12, 12],
        ',' => [0, 0, 0, 0, 12, 4, 8],
        '-' => [0, 0, 0, 31, 0, 0, 0],
        '!' => [4, 4, 4, 4, 4, 0, 4],
        '?' => [14, 17, 1, 2, 4, 0, 4],
        ':' => [0, 12, 12, 0, 12, 12, 0],
        _ => [0; 7],
    }
}

fn letters(o: &mut Object, t: &Text) {
    const CELL: f32 = 0.2;
    o.verts.clear();
    o.faces.clear();
    let chars: Vec<char> = t.content.chars().take(24).collect();
    let width = (chars.len() * 6).saturating_sub(1) as i32;
    let filled = |x: i32, y: i32| {
        x >= 0 && x < width && (0..7).contains(&y) && x % 6 != 5 && glyph(chars[(x / 6) as usize].to_ascii_uppercase())[(6 - y) as usize] & (16 >> (x % 6)) != 0
    };
    let mut ids = std::collections::BTreeMap::new();
    let mut point = |o: &mut Object, x: i32, y: i32, front: bool| {
        *ids.entry((x, y, front)).or_insert_with(|| {
            let z = if front { t.depth / 2.0 } else { -t.depth / 2.0 };
            o.verts.push(v3((x as f32 - width as f32 / 2.0) * CELL, y as f32 * CELL, z));
            o.verts.len() - 1
        })
    };
    for x in 0..width {
        for y in 0..7 {
            if !filled(x, y) {
                continue;
            }
            let corners = [(x, y), (x + 1, y), (x + 1, y + 1), (x, y + 1)];
            let front: Vec<usize> = corners.iter().map(|&(a, b)| point(o, a, b, true)).collect();
            o.faces.push(front);
            let back: Vec<usize> = corners.iter().rev().map(|&(a, b)| point(o, a, b, false)).collect();
            o.faces.push(back);
            // Dinding hanya di sisi yang tidak bertetangga.
            for (k, (dx, dy)) in [(0, -1), (1, 0), (0, 1), (-1, 0)].into_iter().enumerate() {
                if !filled(x + dx, y + dy) {
                    let (a, b) = (corners[k], corners[(k + 1) % 4]);
                    let wall = vec![point(o, a.0, a.1, false), point(o, b.0, b.1, false), point(o, b.0, b.1, true), point(o, a.0, a.1, true)];
                    o.faces.push(wall);
                }
            }
        }
    }
}

/// Objek dengan mesh nyata: kurva dan tulisan diubah menjadi muka.
pub fn generated(o: &Object) -> Object {
    let mut out = o.clone();
    if let Some(c) = out.curve.take() {
        tube(&mut out, &c);
    }
    if let Some(t) = out.text.take() {
        letters(&mut out, &t);
    }
    out
}
