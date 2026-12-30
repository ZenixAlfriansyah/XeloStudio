//! Suasana: kabut, awan, hujan, riak air, dan goyangan karena angin.

use super::*;

/// Angka acak tetap 0..1 untuk titik kisi.
fn hash(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
}

/// Derau halus 0..1.
pub fn noise(x: f32, y: f32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (fx, fy) = (ease(x - ix), ease(y - iy));
    let (i, j) = (ix as i32, iy as i32);
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let low = mix(hash(i, j), hash(i.wrapping_add(1), j), fx);
    let high = mix(hash(i, j.wrapping_add(1)), hash(i.wrapping_add(1), j.wrapping_add(1)), fx);
    mix(low, high, fy)
}

fn fbm(mut x: f32, mut y: f32) -> f32 {
    let (mut sum, mut amp) = (0.0, 0.5);
    for _ in 0..5 {
        sum += noise(x, y) * amp;
        (x, y) = (x * 2.03 + 17.1, y * 2.03 + 5.3);
        amp *= 0.5;
    }
    sum / 0.96875
}

/// Gumpalan 0..2 di dalam volume, hanyut pelan.
pub fn wisp(p: V3, time: f32) -> f32 {
    let n = fbm(p.x * 0.9 + time * 0.2 + p.y * 0.55, p.z * 0.9 - p.y * 0.7);
    ((n - 0.3) * 4.0).clamp(0.0, 2.0)
}

/// Langit ditambah awan yang bergerak pelan.
pub fn clouds(sky: V3, d: V3, cover: f32, night: bool, time: f32) -> V3 {
    if cover <= 0.0 || d.y <= 0.0 {
        return sky;
    }
    let k = 1.4 / (d.y + 0.12);
    let (x, y) = (d.x * k + time * 0.03, d.z * k + time * 0.012);
    let n = fbm(x, y);
    let low = 0.68 - 0.55 * cover;
    let thick = ((n - low) / 0.22).clamp(0.0, 1.0);
    let shadow = fbm(x * 1.7 + 40.0, y * 1.7);
    let cloud = if night { sky.mul(1.5).add(v3(0.05, 0.055, 0.07).mul(0.5 + shadow)) } else { v3(0.97, 0.97, 0.98).mul(1.0 - shadow * 0.55 * (0.4 + cover * 0.6)) };
    // Menipis di dekat cakrawala.
    let fade = thick * (d.y * 8.0).min(1.0);
    sky.mul(1.0 - fade).add(cloud.mul(fade))
}

/// Kabut di sepanjang sinar `o + d * len`. `mist` > 0 membuat kabut menggenang
/// rendah setinggi itu; 0 = merata. Lampu diberi lingkar cahaya.
pub fn fog(color: V3, o: V3, d: V3, len: f32, density: f32, mist: f32, tint: V3, aniso: f32, lights: &[Source], time: f32) -> V3 {
    if density <= 0.0 {
        return color;
    }
    let sigma = density * if mist > 0.0 { 0.45 } else { 0.12 };
    let len = len.min(50.0);
    let mut depth = if mist > 0.0 {
        let base = (-o.y.max(0.0) / mist).exp();
        if d.y.abs() < 1e-3 {
            base * len
        } else {
            (base * mist / d.y * (1.0 - (-d.y * len / mist).exp())).clamp(0.0, len)
        }
    } else {
        len
    };
    // Gumpalan tipis yang hanyut.
    let mid = o.add(d.mul(len.min(16.0) * 0.6));
    depth *= 0.45 + 1.1 * noise(mid.x * 0.45 + time * 0.25, mid.z * 0.45 + mid.y * 0.8);
    let through = (-depth * sigma).exp();
    // Matahari menghambur di kabut bila anisotropy dipakai.
    let mut tint = tint;
    if aniso != 0.0 {
        for l in lights.iter().filter(|l| l.sun) {
            let (dir, color, _) = l.at(o);
            tint = tint.add(color.mul(0.2 * (phase(dir.dot(d), aniso) - 1.0).max(-0.5)));
        }
    }
    let mut out = color.mul(through).add(tint.mul(1.0 - through));
    for l in lights.iter().filter(|l| !l.sun) {
        let to = l.pos.sub(o);
        let near = to.dot(d);
        let h = (to.dot(to) - near * near).max(0.04).sqrt();
        let along = (((len - near) / h).atan() + (near / h).atan()) / h;
        out = out.add(l.color.mul(along * sigma * 0.07 * phase(to.norm().dot(d), aniso)));
    }
    out
}

/// Normal permukaan air di titik `p`; `flow` = arah aliran (mendatar).
pub fn ripple(p: V3, flow: V3, time: f32, rain: f32) -> V3 {
    let flow = v3(flow.x, 0.0, flow.z).norm();
    let across = v3(-flow.z, 0.0, flow.x);
    let (u, v) = (p.dot(flow), p.dot(across));
    // (arah sepanjang, arah melintang, tinggi, laju)
    let waves = [(3.1, 0.6, 0.030, 3.0), (5.7, -3.3, 0.014, 4.6), (2.2, 5.1, 0.012, 2.4), (11.0, 7.9, 0.004, 7.0)];
    let (mut du, mut dv) = (0.0, 0.0);
    let bend = noise(u * 0.8 - time * 0.9, v * 1.3) * 4.0;
    for (a, b, height, speed) in waves {
        let c = (u * a + v * b - time * speed + bend).cos() * height;
        du += c * a;
        dv += c * b;
    }
    if rain > 0.0 {
        du += (noise(u * 14.0, v * 14.0 + time * 9.0) - 0.5) * rain * 0.35;
        dv += (noise(u * 14.0 + 31.0, v * 14.0 - time * 9.0) - 0.5) * rain * 0.35;
    }
    v3(0.0, 1.0, 0.0).sub(flow.mul(du)).sub(across.mul(dv)).norm()
}

/// Kuat garis hujan (0..1) di piksel ini.
pub fn rain_streak(x: f32, y: f32, height: f32, amount: f32, time: f32) -> f32 {
    if amount <= 0.0 {
        return 0.0;
    }
    let unit = 360.0 / height;
    let (x, y) = (x * unit, y * unit);
    let mut out = 0.0f32;
    // Dua lapis: dekat (panjang, cepat) dan jauh (pendek, halus).
    for (cell, period, len, speed, strength) in [(5.0, 130.0, 22.0, 620.0, 0.55), (3.0, 90.0, 11.0, 430.0, 0.3)] {
        let slant = x + y * 0.16;
        let column = (slant / cell).floor() as i32;
        let fall = y - time * speed + hash(column, cell as i32) * period;
        let drop = (fall / period).floor() as i32;
        let along = fall.rem_euclid(period);
        let inside = slant.rem_euclid(cell);
        if along < len && inside < 1.3 && hash(column, drop) < amount {
            out = out.max(strength * along / len);
        }
    }
    out
}

/// Jenis Force Field, urut nomor `Object::field`.
pub const FIELD_KINDS: [&str; 4] = ["Wind", "Force", "Vortex", "Turbulensi"];

/// Gabungan semua Force Field angin yang tampil (arah x kekuatan).
pub fn wind_force(objects: &[Object]) -> V3 {
    objects.iter().filter(|o| o.visible && o.field == 0).fold(V3::ZERO, |sum, o| match o.wind {
        Some(strength) => sum.add(o.world(v3(0.0, 0.0, 1.0)).sub(o.world(V3::ZERO)).norm().mul(strength)),
        None => sum,
    })
}

/// Semua medan gaya untuk simulasi: angin seragam dan medan yang bergantung tempat.
pub struct Fields {
    wind: V3,
    /// (jenis, pusat, sumbu Z objek, kekuatan)
    local: Vec<(u8, V3, V3, f32)>,
}

impl Fields {
    pub fn new(objects: &[Object]) -> Fields {
        let local = objects
            .iter()
            .filter(|o| o.visible && o.field != 0)
            .filter_map(|o| {
                let center = o.world(V3::ZERO);
                Some((o.field, center, o.world(v3(0.0, 0.0, 1.0)).sub(center).norm(), o.wind?))
            })
            .collect();
        Fields { wind: wind_force(objects), local }
    }

    /// Gaya di satu titik.
    pub fn at(&self, p: V3) -> V3 {
        self.local.iter().fold(self.wind, |sum, &(kind, center, axis, strength)| {
            let d = p.sub(center);
            // Melemah setelah 2 satuan.
            let fade = strength / (d.len() * 0.5).max(1.0);
            let push = match kind {
                1 => d.norm().mul(fade),
                2 => axis.cross(d.sub(axis.mul(d.dot(axis)))).norm().mul(fade).sub(d.sub(axis.mul(d.dot(axis))).norm().mul(fade.abs() * 0.2)),
                _ => v3((p.y * 2.3 + p.z * 1.1).sin(), (p.z * 1.9 + p.x * 1.3).sin(), (p.x * 2.1 + p.y * 0.9).sin()).mul(strength),
            };
            sum.add(push)
        })
    }
}

/// Soft body tertiup angin: titik makin tinggi makin jauh bergoyang. Bagian
/// yang berdekatan bergerak bersama, jadi batang dan daun tidak terpisah.
pub fn sway(o: &mut Object, flex: f32, wind: V3, time: f32) {
    let strength = wind.len();
    if flex <= 0.0 || strength < 1e-4 {
        return;
    }
    let along = wind.mul(1.0 / strength);
    let amount = flex * strength;
    let xf = o.xf().inverse();
    let moved: Vec<V3> = o
        .verts
        .iter()
        .map(|&local| {
            let p = o.world(local);
            let h = p.y.clamp(0.0, 6.0);
            let phase = p.x * 0.35 + p.z * 0.25;
            let gust = 0.55 + (time * 1.9 - phase * 2.0).sin() + 0.4 * (time * 4.1 - phase * 5.0).sin();
            let bend = amount * 0.06 * h.powf(1.3) * gust;
            let flutter = amount * 0.012 * h.min(1.0) * (time * 8.0 + p.x * 9.0 + p.y * 7.0 + p.z * 8.0).sin();
            local.add(xf.linear(along.mul(bend).add(v3(flutter, flutter * 0.5, flutter))))
        })
        .collect();
    o.verts = moved;
}

/// Fase Henyey-Greenstein, bernilai 1 bila `g` = 0. `cos` = searah cahaya.
pub fn phase(cos: f32, g: f32) -> f32 {
    let g = g.clamp(-0.9, 0.9);
    (1.0 - g * g) / (1.0 + g * g - 2.0 * g * cos).max(1e-3).powf(1.5)
}
