//! Viewport Shading "Rendered" seperti di Blender: viewport digambar dengan ray
//! tracer beresolusi rendah, sedikit demi sedikit agar tetap ringan di HP.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use macroquad::prelude::*;

use crate::app::App;
use crate::scene::{Object, Tracer};

/// Lebar gambar pratinjau (piksel).
const WIDTH: usize = 320;

pub struct Preview {
    key: u64,
    tracer: Tracer,
    /// Gambar terakhir; baris baru menimpa yang lama.
    image: Image,
    texture: Texture2D,
    copied: usize,
}

/// Ringkasan semua yang memengaruhi gambar.
fn fingerprint(app: &App, view: Rect) -> u64 {
    let mut h = DefaultHasher::new();
    let c = app.cam;
    for v in [c.target.x, c.target.y, c.target.z, c.yaw, c.pitch, c.dist, c.zoom, view.w, view.h] {
        v.to_bits().hash(&mut h);
    }
    c.ortho.hash(&mut h);
    app.backdrop.save().hash(&mut h);
    for o in &app.shown {
        describe(o, &mut h);
    }
    h.finish()
}

fn describe(o: &Object, h: &mut DefaultHasher) {
    let m = o.material;
    (o.visible, o.id, o.faces.len()).hash(h);
    for p in o.verts.iter().map(|&p| o.world(p)) {
        (p.x.to_bits(), p.y.to_bits(), p.z.to_bits()).hash(h);
    }
    let origin = o.world(crate::scene::V3::ZERO);
    for v in [origin.x, origin.y, origin.z, o.rot.x, o.rot.z, m.rgb.x, m.rgb.y, m.rgb.z, m.metallic, m.roughness, m.alpha, m.emission, o.water, o.volume, o.volume_noise, o.volume_aniso, o.now] {
        v.to_bits().hash(h);
    }
    o.light.map(|l| (l.sun, l.power.to_bits(), l.spot.to_bits(), l.size.to_bits())).hash(h);
    if let Some(g) = &o.nodes {
        g.save().hash(h);
    }
}

pub fn draw(app: &mut App, view: Rect, touching: bool) {
    if !app.rendered || view.w < 8.0 || view.h < 8.0 {
        app.preview = None;
        return;
    }
    let key = fingerprint(app, view);
    let width = WIDTH;
    let height = ((width as f32 * view.h / view.w) as usize).max(8);
    let stale = app.preview.as_ref().map_or(true, |p| {
        // Saat diputar/diputar animasi, gambar diselesaikan dulu baru diulang.
        p.key != key && (p.tracer.row >= p.tracer.height || !app.playing)
    });
    if stale {
        let mut tracer = Tracer::new(&app.shown, app.cam, width, height);
        tracer.backdrop = app.backdrop;
        let old = app.preview.take().filter(|p| p.image.width as usize == width && p.image.height as usize == height);
        let (image, texture) = match old {
            Some(p) => (p.image, p.texture),
            None => {
                let image = Image::gen_image_color(width as u16, height as u16, Color::new(0.24, 0.24, 0.24, 1.0));
                let texture = Texture2D::from_image(&image);
                (image, texture)
            }
        };
        app.preview = Some(Preview { key, tracer, image, texture, copied: 0 });
    }
    let Some(p) = app.preview.as_mut() else { return };
    // Selagi jari menyentuh layar, waktu render dikurangi agar tetap lancar.
    let budget = if touching { 0.012 } else { 0.03 };
    let began = get_time();
    while p.tracer.row < p.tracer.height && get_time() - began < budget {
        p.tracer.render_row();
    }
    if p.tracer.row > p.copied {
        let span = p.copied * width * 4..p.tracer.row * width * 4;
        p.image.bytes[span.clone()].copy_from_slice(&p.tracer.pixels[span]);
        p.copied = p.tracer.row;
        p.texture.update(&p.image);
    }
    draw_texture_ex(&p.texture, view.x, view.y, WHITE, DrawTextureParams { dest_size: Some(vec2(view.w, view.h)), ..Default::default() });
    crate::view3d::outline(app, view);
}
