//! Proyek siap pakai di beranda.

use super::mcp::{self, Stage};
use super::*;

/// (nama proyek, keterangan)
pub const TEMPLATES: [(&str, &str); 5] = [("Kubus", "Awal yang biasa"), ("Kosong", "Tanpa objek"), ("Pemandangan", "Bukit, sungai, pohon"), ("Animasi", "Bola memantul"), ("Fisika", "Kubus berjatuhan")];

/// (nama alat MCP, argumen JSON); dijalankan berurutan.
fn steps(k: usize) -> &'static [(&'static str, &'static str)] {
    match k {
        0 => &[("add_object", r##"{"type":"cube"}"##)],
        2 => &[
            ("add_object", r##"{"type":"terrain","river":1.2,"seed":3}"##),
            ("add_object", r##"{"type":"pine","position":[-6,1,-4],"seed":5}"##),
            ("add_object", r##"{"type":"pine","position":[-8,1.2,1],"scale":[0.8,0.8,0.8],"seed":8}"##),
            ("add_object", r##"{"type":"tree","position":[6,1,-3],"seed":2}"##),
            ("add_object", r##"{"type":"rock","position":[4,0.6,4],"seed":4}"##),
            ("add_object", r##"{"type":"sun","rotation":[-50,30,0]}"##),
            ("set_environment", r##"{"clouds":0.4,"fog":0.15}"##),
        ],
        3 => &[
            ("add_object", r##"{"type":"plane","name":"Lantai","scale":[5,1,5],"color":"#6b7280"}"##),
            ("add_object", r##"{"type":"sphere","name":"Bola","position":[-3,4,0],"color":"#3b82f6"}"##),
            ("set_keyframe", r##"{"object":"Bola","frame":1,"position":[-3,4,0]}"##),
            ("set_keyframe", r##"{"object":"Bola","frame":30,"position":[-1.5,1,0]}"##),
            ("set_keyframe", r##"{"object":"Bola","frame":60,"position":[0,3,0]}"##),
            ("set_keyframe", r##"{"object":"Bola","frame":90,"position":[1.5,1,0]}"##),
            ("set_keyframe", r##"{"object":"Bola","frame":120,"position":[3,2,0]}"##),
        ],
        4 => &[
            ("add_object", r##"{"type":"plane","name":"Lantai","scale":[5,1,5],"color":"#6b7280"}"##),
            ("add_object", r##"{"type":"cube","name":"Kubus A","position":[0,3,0],"rotation":[20,15,10],"scale":[0.7,0.7,0.7],"color":"#ef4444"}"##),
            ("add_object", r##"{"type":"cube","name":"Kubus B","position":[0.5,5.5,0.2],"rotation":[35,0,40],"scale":[0.7,0.7,0.7],"color":"#f59e0b"}"##),
            ("add_object", r##"{"type":"cube","name":"Kubus C","position":[-0.4,8,-0.3],"rotation":[10,45,25],"scale":[0.7,0.7,0.7],"color":"#10b981"}"##),
        ],
        _ => &[],
    }
}

pub fn template(k: usize) -> (Vec<Object>, Backdrop) {
    let mut objects = Vec::new();
    let mut backdrop = Backdrop::load("");
    let t = Timeline::default();
    for (name, args) in steps(k) {
        let Some(args) = Json::parse(args.as_bytes()) else { continue };
        let mut stage = Stage { objects: &mut objects, camera: Camera { yaw: 0.7, pitch: 0.5, dist: 10.0, target: V3::ZERO, ortho: false, zoom: 1.2 }, backdrop, frame: t.start as f32, range: (t.start, t.end) };
        let _ = mcp::run(&mut stage, name, &args);
        backdrop = stage.backdrop;
    }
    if k == 4 {
        for o in &mut objects {
            o.phys = Phys::new(if o.name == "Lantai" { PhysKind::Passive } else { PhysKind::Active });
        }
    }
    (objects, backdrop)
}

/// Kamera yang memuat seluruh objek, untuk gambar kecil di beranda.
pub fn framing(shown: &[Object]) -> Camera {
    let (mut low, mut high) = (v3(f32::MAX, f32::MAX, f32::MAX), v3(f32::MIN, f32::MIN, f32::MIN));
    for o in shown.iter().filter(|o| o.visible && !o.faces.is_empty()) {
        for &p in &o.verts {
            let w = o.world(p);
            low = v3(low.x.min(w.x), low.y.min(w.y), low.z.min(w.z));
            high = v3(high.x.max(w.x), high.y.max(w.y), high.z.max(w.z));
        }
    }
    let mut cam = Camera { yaw: 0.7, pitch: 0.5, dist: 10.0, target: V3::ZERO, ortho: false, zoom: 1.2 };
    if low.x <= high.x {
        cam.target = low.add(high).mul(0.5);
        let size = high.sub(low);
        let widest = size.x.max(size.y).max(size.z);
        cam.dist = (widest * 1.1 + 2.5).clamp(4.0, 200.0);
    }
    cam
}

/// Apakah versi `remote` ("0.5.0") lebih baru daripada `local`.
pub fn newer_version(remote: &str, local: &str) -> bool {
    let read = |v: &str| -> Option<Vec<u32>> { v.trim().split('.').map(|x| x.parse().ok()).collect() };
    matches!((read(remote), read(local)), (Some(a), Some(b)) if a > b)
}

#[cfg(test)]
mod tes {
    use super::*;

    #[test]
    fn templat_bisa_disimpan_dan_dibuka() {
        let counts: Vec<usize> = (0..TEMPLATES.len())
            .map(|k| {
                let (objects, backdrop) = template(k);
                let text = save(&objects) + &backdrop.save();
                assert_eq!(load(&text).map(|o| o.len()), Some(objects.len()), "templat {k}");
                objects.len()
            })
            .collect();
        assert_eq!(counts, [1, 0, 6, 2, 4]);
        assert!(template(3).0[1].pos.y > 0.0);
    }

    #[test]
    fn versi_lebih_baru() {
        assert!(newer_version("0.4.1", "0.4.0"));
        assert!(newer_version("0.10.0", "0.9.9"));
        assert!(!newer_version("0.4.0", "0.4.0"));
        assert!(!newer_version("0.3.9", "0.4.0"));
        assert!(!newer_version("rusak", "0.4.0"));
    }
}
