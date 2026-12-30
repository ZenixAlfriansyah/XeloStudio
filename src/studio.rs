//! Tekstur, texture paint, node editor, pemilih warna, dan simpan PNG.

use crate::files::free_file;
use crate::app::*;
use crate::scene::*;
use macroquad::prelude::{screen_height, FilterMode, Image, ImageFormat, Rect, Texture2D, Vec2};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

/// Isi viewport.
#[derive(Clone, Copy, PartialEq)]
pub enum Editor {
    View,
    Uv,
    Nodes,
    Graph,
}

#[derive(Clone, Copy, PartialEq)]
pub enum PaintTool {
    Brush,
    Erase,
    Fill,
    Pick,
}

/// Cat yang sedang berlangsung.
pub struct Stroke {
    /// (texel, posisi dunia, normal dunia)
    texels: Vec<(usize, V3, V3)>,
    last: Vec2,
}

/// Tekstur di GPU untuk satu objek.
pub struct Shown {
    key: u64,
    pub texture: Texture2D,
    pub uv: Vec<Vec<Uv>>,
}

const BAKE: usize = 256;

fn image(size: usize, pixels: Vec<u8>) -> Image {
    Image { bytes: pixels, width: size as u16, height: size as u16 }
}

impl App {
    // ---------- Warna ----------

    fn node_color(&self) -> Option<V3> {
        let n = self.active()?.nodes.as_ref()?.nodes.get(self.node_selected?)?;
        matches!(n.kind, NodeKind::Rgb | NodeKind::Checker | NodeKind::Mix | NodeKind::ColorRamp | NodeKind::Brick).then(|| if self.node_second { n.color2 } else { n.color })
    }

    /// Warna yang sedang diatur pemilih warna: kuas, node, atau material.
    pub fn picked_color(&self) -> Option<V3> {
        if self.tool == Tool::Paint {
            Some(self.paint_color)
        } else if self.editor == Editor::Nodes && !self.geo_view {
            self.node_color()
        } else {
            self.active().filter(|o| o.camera.is_none()).map(|o| o.material.rgb)
        }
    }

    /// HSV warna tersebut; hue diingat walau warnanya abu-abu atau hitam.
    pub fn hsv(&self) -> [f32; 3] {
        let color = self.picked_color().unwrap_or(V3::ZERO);
        if color.sub(self.hsv_memory.0).len() < 1e-4 {
            self.hsv_memory.1
        } else {
            rgb_to_hsv(color)
        }
    }

    pub fn set_hsv(&mut self, hsv: [f32; 3]) {
        let hsv = [hsv[0].clamp(0.0, 1.0), hsv[1].clamp(0.0, 1.0), hsv[2].clamp(0.0, 1.0)];
        let color = hsv_to_rgb(hsv[0].min(0.9999), hsv[1], hsv[2]);
        self.hsv_memory = (color, hsv);
        self.set_picked(color);
    }

    pub fn set_picked(&mut self, color: V3) {
        if self.tool == Tool::Paint {
            self.paint_color = color;
        } else if self.editor == Editor::Nodes {
            let (Some(i), Some(k), second) = (self.selected, self.node_selected, self.node_second) else { return };
            if let Some(n) = self.objects[i].nodes.as_mut().and_then(|g| g.nodes.get_mut(k)) {
                if second {
                    n.color2 = color;
                } else {
                    n.color = color;
                }
                self.dirty = true;
            }
        } else {
            for &j in &self.picked {
                self.objects[j].material.rgb = color;
            }
            self.dirty = true;
        }
    }

    // ---------- UV dan tekstur ----------

    fn paintable(&self) -> Result<usize, &'static str> {
        let Some(i) = self.selected.filter(|&i| i < self.objects.len()) else { return Err("Pilih objek dulu") };
        let o = &self.objects[i];
        if !o.is_mesh() || o.curve.is_some() || o.text.is_some() || !o.visible {
            Err("Butuh objek mesh yang terlihat")
        } else if !o.modifiers.is_empty() || o.geo.is_some() || o.grease.is_some() {
            Err("Terapkan atau buang modifier dulu")
        } else {
            Ok(i)
        }
    }

    /// Mengisi seluruh tekstur dengan warna kuas.
    pub fn fill_texture(&mut self) {
        if !self.prepare_texture() {
            return;
        }
        self.snapshot();
        let color = self.paint_color;
        if let Some(t) = self.selected.and_then(|i| self.objects[i].texture.as_mut()) {
            std::sync::Arc::make_mut(t).fill(color);
            self.dirty = true;
        }
    }

    /// 0 smart, 1 bola, 2 ikuti seam, 3 kubus, 4 silinder.
    pub fn unwrap(&mut self, kind: u8) {
        match self.paintable() {
            Ok(i) => {
                self.snapshot();
                let o = &mut self.objects[i];
                let done = match kind {
                    1 => {
                        o.unwrap_sphere();
                        true
                    }
                    2 => o.unwrap_seams(),
                    3 | 4 => {
                        o.unwrap_project(kind == 4);
                        true
                    }
                    _ => {
                        o.unwrap_smart();
                        true
                    }
                };
                self.message = if done { "UV dibuat" } else { "Bagian tertutup: tandai seam dulu (Mode Edit)" }.into();
            }
            Err(why) => self.message = why.into(),
        }
    }

    /// Memastikan objek aktif punya UV dan tekstur. False bila tidak bisa.
    pub fn prepare_texture(&mut self) -> bool {
        let i = match self.paintable() {
            Ok(i) => i,
            Err(why) => {
                self.message = why.into();
                return false;
            }
        };
        if !self.objects[i].has_uv() || self.objects[i].texture.is_none() {
            self.snapshot();
            let o = &mut self.objects[i];
            if !o.has_uv() {
                o.unwrap_smart();
            }
            if o.texture.is_none() {
                o.texture = Some(Arc::new(Texture::new(TEXTURE_SIZE, o.material.rgb)));
            }
        }
        true
    }

    fn put_texture(&mut self, texture: Texture) {
        match self.paintable() {
            Ok(i) => {
                self.snapshot();
                let o = &mut self.objects[i];
                if !o.has_uv() {
                    o.unwrap_smart();
                }
                o.texture = Some(Arc::new(texture));
            }
            Err(why) => self.message = why.into(),
        }
    }

    pub fn new_texture(&mut self, grid: bool) {
        let color = self.active().map_or(V3::ZERO, |o| o.material.rgb);
        self.put_texture(if grid { Texture::grid(TEXTURE_SIZE) } else { Texture::new(TEXTURE_SIZE, color) });
    }

    pub fn import_texture(&mut self, path: &str) {
        let texture = std::fs::read(path)
            .ok()
            .and_then(|bytes| Image::from_file_with_format(&bytes, Some(ImageFormat::Png)).ok())
            .and_then(|i| Texture::from_rgba(i.width as usize, i.height as usize, &i.bytes));
        match texture {
            Some(t) => {
                self.message = "Tekstur diimpor".into();
                self.put_texture(t);
            }
            None => self.message = "Tidak bisa membaca PNG itu".into(),
        }
    }

    pub fn export_texture(&mut self) {
        let Some(t) = self.active().and_then(|o| o.texture.clone()) else {
            self.message = "Objek belum punya tekstur".into();
            return;
        };
        let (path, name) = free_file("tekstur", "png");
        self.message = match std::fs::write(path, png(t.size, t.size, &t.pixels)) {
            Ok(()) => format!("Disimpan: Xelo/{name}"),
            Err(_) => "Gagal menyimpan PNG".into(),
        };
    }

    pub fn save_render(&mut self) {
        let Some((tracer, _)) = &self.render else {
            self.message = "Render dulu".into();
            return;
        };
        if tracer.row < tracer.height {
            self.message = "Tunggu render selesai".into();
            return;
        }
        let data = png(tracer.width, tracer.height, &self.composed(tracer));
        let (path, name) = free_file("render", "png");
        self.message = match std::fs::write(path, data) {
            Ok(()) => format!("Disimpan: Xelo/{name}"),
            Err(_) => "Gagal menyimpan PNG".into(),
        };
    }

    // ---------- Texture paint ----------

    pub fn paint_begin(&mut self, at: Vec2, view: Rect) -> bool {
        let Ok(i) = self.paintable() else { return false };
        let (origin, dir) = self.cam.ray(at.x - view.x, at.y - view.y, view.w, view.h);
        let o = &self.objects[i];
        let Some((distance, _)) = o.ray_hit(origin, dir) else { return false };
        if self.paint_tool == PaintTool::Pick {
            // Ambil warna dari texel yang posisinya paling dekat.
            let hit = origin.add(dir.mul(distance));
            let near = texel_map(o, BAKE).into_iter().min_by(|a, b| o.world(a.pos).sub(hit).len().total_cmp(&o.world(b.pos).sub(hit).len()));
            if let (Some(t), Some(texture)) = (near, &o.texture) {
                let uv = [((t.index % BAKE) as f32 + 0.5) / BAKE as f32, ((t.index / BAKE) as f32 + 0.5) / BAKE as f32];
                self.paint_color = texture.sample(uv);
                self.message = "Warna diambil".into();
                self.paint_tool = PaintTool::Brush;
            }
            return false;
        }
        if !self.prepare_texture() {
            return false;
        }
        self.snapshot();
        let o = &self.objects[i];
        let size = o.texture.as_ref().map_or(TEXTURE_SIZE, |t| t.size);
        let xf = o.xf();
        let texels = texel_map(o, size).into_iter().map(|t| (t.index, xf.apply(t.pos), xf.linear(t.normal).norm())).collect();
        self.stroke = Some(Stroke { texels, last: at });
        self.paint_move(at, view);
        true
    }

    pub fn paint_move(&mut self, at: Vec2, view: Rect) {
        let Some(i) = self.selected.filter(|&i| i < self.objects.len()) else { return };
        let Some(mut stroke) = self.stroke.take() else { return };
        let (color, radius, strength) = match self.paint_tool {
            PaintTool::Erase => (self.objects[i].material.rgb, self.paint_radius, self.paint_strength),
            _ => (self.paint_color, self.paint_radius, self.paint_strength),
        };
        // Titik-titik di antara posisi lama dan baru supaya goresan tidak putus.
        let steps = (at.distance(stroke.last) / (screen_height() * 0.012)).ceil().max(1.0) as usize;
        let fill = self.paint_tool == PaintTool::Fill;
        for k in 1..=steps {
            let p = stroke.last.lerp(at, k as f32 / steps as f32);
            let (origin, dir) = self.cam.ray(p.x - view.x, p.y - view.y, view.w, view.h);
            let o = &self.objects[i];
            let Some((distance, _)) = o.ray_hit(origin, dir) else { continue };
            let center = origin.add(dir.mul(distance));
            let Some(texture) = self.objects[i].texture.as_mut() else { break };
            let texture = Arc::make_mut(texture);
            for &(index, pos, normal) in &stroke.texels {
                if fill {
                    texture.set(index, color, 1.0);
                    continue;
                }
                let d = pos.sub(center).len() / radius;
                // Sisi yang membelakangi kamera tidak ikut tercat.
                if d < 1.0 && normal.dot(dir) < 0.2 {
                    texture.set(index, color, ((1.0 - d) * 3.0).min(1.0) * strength);
                }
            }
            texture.touch();
            if fill {
                break;
            }
        }
        stroke.last = at;
        self.stroke = Some(stroke);
        self.dirty = true;
    }

    // ---------- Node ----------

    pub fn open_nodes(&mut self) {
        let Some(i) = self.selected.filter(|&i| self.objects[i].is_mesh()) else {
            self.message = "Pilih objek mesh dulu".into();
            return;
        };
        self.set_mode(Mode::Object);
        self.geo_view = false;
        if self.objects[i].nodes.is_none() {
            self.snapshot();
            self.objects[i].nodes = Some(NodeGraph::new());
        }
        self.editor = Editor::Nodes;
        self.tab = Tab::Material;
        self.node_selected = None;
        self.node_link = None;
        self.scroll = 0.0;
    }

    pub fn graph_mut(&mut self) -> Option<&mut NodeGraph> {
        let i = self.selected?;
        let geo = self.geo_view;
        let o = self.objects.get_mut(i)?;
        if geo {
            o.geo.as_mut()
        } else {
            o.nodes.as_mut()
        }
    }

    pub fn add_node(&mut self, kind: NodeKind) {
        if self.graph().is_none_or(|g| g.nodes.len() >= 24) {
            return;
        }
        self.snapshot();
        let pan = self.node_pan;
        let geo = self.geo_view;
        let Some(g) = self.graph_mut() else { return };
        let n = g.nodes.len() as f32;
        // Editor geometri hanya setengah tinggi layar.
        let y = if geo { 55.0 + (n * 23.0) % 46.0 } else { 50.0 + (n * 53.0) % 150.0 };
        g.nodes.push(Node::new(kind, 130.0 + (n * 37.0) % 150.0 - pan.x, y - pan.y));
        let last = g.nodes.len() - 1;
        self.node_selected = Some(last);
        self.node_second = false;
    }

    pub fn delete_node(&mut self) {
        let Some(k) = self.node_selected.filter(|&k| k > 0) else {
            self.message = "Pilih node selain keluaran".into();
            return;
        };
        self.snapshot();
        if let Some(g) = self.graph_mut() {
            g.remove(k);
        }
        self.node_selected = None;
        self.node_link = None;
    }

    // ---------- Tekstur di GPU ----------

    /// Menyiapkan tekstur tiap objek; hanya yang berubah yang dihitung ulang.
    pub fn sync_textures(&mut self) {
        let mut alive = Vec::new();
        for o in &self.shown {
            let has_graph = o.nodes.as_ref().is_some_and(|g| g.nodes[0].inputs[0].is_some());
            let plain = o.nodes.is_none() && o.texture.is_some() && o.has_uv();
            if !o.visible || !(has_graph || plain) {
                continue;
            }
            let mut h = DefaultHasher::new();
            o.texture.as_ref().map(|t| t.rev).hash(&mut h);
            for c in o.uv.iter().flatten() {
                (c[0].to_bits(), c[1].to_bits()).hash(&mut h);
            }
            if has_graph {
                // Posisi kotak node tidak memengaruhi hasil.
                for line in o.nodes.iter().flat_map(|g| g.nodes.iter()) {
                    let mut n = *line;
                    (n.x, n.y) = (0.0, 0.0);
                    NodeGraph { nodes: vec![n] }.save().hash(&mut h);
                }
                for p in &o.verts {
                    (p.x.to_bits(), p.y.to_bits(), p.z.to_bits()).hash(&mut h);
                }
                o.faces.hash(&mut h);
                (o.material.rgb.x.to_bits(), o.material.rgb.y.to_bits(), o.material.rgb.z.to_bits()).hash(&mut h);
            }
            let key = h.finish();
            alive.push(o.id);
            if self.gpu.get(&o.id).is_some_and(|s| s.key == key) {
                continue;
            }
            let (pixels, size, uv) = if let (true, Some(g)) = (has_graph, &o.nodes) {
                // Node dipanggang menjadi gambar; tanpa UV dibuat sementara.
                let mut copy = o.clone();
                if !copy.has_uv() {
                    copy.unwrap_smart();
                }
                let mut pixels = vec![255u8; BAKE * BAKE * 4];
                for t in texel_map(&copy, BAKE) {
                    let uv = [((t.index % BAKE) as f32 + 0.5) / BAKE as f32, ((t.index / BAKE) as f32 + 0.5) / BAKE as f32];
                    let c = g.material(o.material, uv, t.pos, o.texture.as_deref()).rgb;
                    for (k, v) in [c.x, c.y, c.z].into_iter().enumerate() {
                        pixels[t.index * 4 + k] = (v.clamp(0.0, 1.0) * 255.0) as u8;
                    }
                }
                (pixels, BAKE, copy.uv)
            } else if let Some(t) = &o.texture {
                (t.pixels.clone(), t.size, o.uv.clone())
            } else {
                continue;
            };
            let data = image(size, pixels);
            match self.gpu.get_mut(&o.id) {
                Some(s) if s.texture.width() as usize == size => {
                    s.texture.update(&data);
                    (s.key, s.uv) = (key, uv);
                }
                _ => {
                    let texture = Texture2D::from_image(&data);
                    texture.set_filter(FilterMode::Linear);
                    self.gpu.insert(o.id, Shown { key, texture, uv });
                }
            }
        }
        self.gpu.retain(|id, _| alive.contains(id));
    }
}
