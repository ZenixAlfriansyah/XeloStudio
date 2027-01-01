//! Keadaan aplikasi dan semua aksi (tanpa menggambar).

use crate::anim::{Anim, AnimAct};
use crate::extra::{Format, Sim};
use crate::files::Pick;
use crate::gizmo::{Grip, Part};
use crate::scene::*;
use crate::studio::{Editor, PaintTool, Shown, Stroke};
use macroquad::prelude::{screen_height, vec2, Rect, Texture2D, Vec2};
use std::collections::hash_map::DefaultHasher;
use std::collections::BTreeSet;
use std::hash::{Hash, Hasher};

#[derive(Clone, Copy, PartialEq)]
pub enum Tool {
    Select,
    Move,
    Rotate,
    Scale,
    /// Geser, putar, dan ukuran sekaligus.
    Xform,
    Sculpt,
    Paint,
    Knife,
    Cursor,
    Weight,
    Pencil,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Tab {
    Object,
    Material,
    Mesh,
    Modifier,
    Tools,
    Sculpt,
    Paint,
    Extra,
    World,
    Anim,
    Physics,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Snap {
    Off,
    Grid,
    Vertex,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Shape2 {
    Mesh(Shape),
    Curve,
    Text,
    Lamp,
    Sun,
    Spot,
    Area,
    Camera,
    Armature,
    Grease,
    Wind,
    Nature(crate::scene::NatureKind),
}

/// Menu tarik-turun di bar atas.
#[derive(Clone, Copy, PartialEq)]
pub enum Menu {
    File,
    Edit,
    Add,
    Mode,
    Object,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Object,
    Edit,
    Sculpt,
    Paint,
    Pose,
    Weight,
    Draw,
}

/// Angka yang bisa diketik lewat keypad.
#[derive(Clone, Copy, PartialEq)]
pub enum Field {
    /// (0 posisi, 1 rotasi, 2 skala), sumbu.
    Transform(usize, usize),
    /// Geser/putar/skala sesuai alat dan sumbu aktif.
    Apply,
    ArrayOffset(usize, usize),
    Thickness(usize),
    BevelWidth,
    PropRadius,
    Text,
    TextDepth,
    CurveRadius,
    /// 0..2 warna RGB, 3 metallic, 4 roughness, 5 alpha.
    Mat(usize),
    Power,
    Lens,
    BrushRadius,
    BrushStrength,
    Voxel,
    /// 0 = H, 1 = S, 2 = V.
    Hsv(usize),
    /// 0 = nilai node, 1 = nilai kedua.
    NodeValue(usize),
    PaintRadius,
    PaintStrength,
    /// 0 = mulai, 1 = akhir, 2 = FPS, 3 = frame.
    Time(usize),
    ShapeValue(usize),
    Influence(usize),
    Distance(usize),
    /// Parameter fisika.
    Phys(usize),
    /// (modifier, parameter)
    Scatter(usize, usize),
    /// Kekuatan efek compositing.
    Fx(usize),
    LineRadius,
    /// 0..2 warna latar, 3 kekuatan pendar.
    World(usize),
    SaveAs,
    /// Kotak cari di beranda.
    Find,
    /// Nama baru untuk proyek yang dipilih di beranda.
    CardName,
    Rename,
}

pub struct Pad {
    pub field: Field,
    pub title: String,
    pub buffer: String,
    pub letters: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Act {
    AddFoam,
    Pad(Field),
    Nudge(usize, usize, f32),
    Color(usize),
    StepMaterial(usize, f32),
    Shade,
    LightType,
    StepPower(f32),
    StepLight(u8, f32),
    MoveModifier(usize),
    LookThrough,
    CameraFromView,
    Duplicate,
    Remove,
    Mode(SelectMode),
    Extrude,
    Inset,
    LoopCut,
    Bevel,
    Merge,
    Weld,
    Fill,
    Bridge,
    Separate,
    Join,
    DeleteElements,
    Subdivide,
    AddPoint,
    CurveClosed,
    CurveSmooth,
    ToMesh,
    AddModifier(usize),
    RemoveModifier(usize),
    ApplyModifier(usize),
    CycleModifier(usize),
    StepModifier(usize, i32),
    CycleSnap,
    Proportional,
    CyclePivot,
    CursorOrigin,
    CursorToSelection,
    SelectionToCursor,
    OriginToGeometry,
    OriginToCursor,
    Parent,
    Unparent,
    Brush(Brush),
    StepRadius(f32),
    StepStrength(f32),
    Invert,
    Symmetry(usize),
    MaskClear,
    MaskInvert,
    Remesh,
    StepVoxel(i32),
    StepHsv(usize, f32),
    Unwrap(u8),
    MarkSeam(bool),
    FillTexture,
    NewTexture(bool),
    ImportTexture,
    ExportTexture,
    RemoveTexture,
    OpenNodes,
    DeleteNode,
    NodeOp(bool),
    NodeSecond(bool),
    StepNode(usize, f32),
    Dyntopo,
    FieldKind,
    MultiresAdd,
    MultiresStep(i32),
    MultiresDelete,
    MultiresApply,
    StepDetail(f32),
    RemoveNodes,
    StepPaintRadius(f32),
    StepPaintStrength(f32),
    SavePng,
    RenderSize,
    Lift,
    PhysKind(usize),
    StepPhys(usize, i32),
    /// (modifier, parameter, arah)
    StepScatter(usize, usize, i32),
    PlaySim,
    StopSim,
    OpenGeometry,
    RemoveGeometry,
    GreaseFrame(bool),
    StepLine(f32),
    ToggleFx(usize),
    StepFx(usize, i32),
    SolidSky(bool),
    SkyColor(V3),
    Floor,
    StepWorld(usize, f32),
    /// Material objek terpilih: permukaan biasa atau isi (volume).
    Volume(bool),
    Render,
    Export(Format),
    Import(Format),
    Anim(AnimAct),
}

/// Geser jari yang sedang mengubah objek. `base` = keadaan sebelum digeser.
pub struct Drag {
    base: Vec<Object>,
    total: Vec2,
    start: Vec2,
    weights: Vec<(usize, f32)>,
    pivot: Option<V3>,
    pub grip: Option<Grip>,
    /// Titik pusat gizmo saat mulai ditarik.
    center: V3,
    ppu: f32,
}

/// Angka node: 0 nilai, 1 nilai kedua, 2..4 sumbu geser.
fn node_value(n: &mut Node, which: usize) -> &mut f32 {
    match which {
        0 => &mut n.value,
        1 => &mut n.value2,
        2 => &mut n.color.x,
        3 => &mut n.color.y,
        4 => &mut n.color.z,
        5 => &mut n.color2.x,
        6 => &mut n.color2.y,
        _ => &mut n.color2.z,
    }
}

pub struct App {
    pub objects: Vec<Object>,
    /// Hasil akhir (kurva, teks, modifier) untuk ditampilkan.
    pub shown: Vec<Object>,
    cache: Vec<u64>,
    undo: Vec<Vec<Object>>,
    redo: Vec<Vec<Object>>,
    /// Objek aktif (panel properti); selalu anggota `picked`.
    pub selected: Option<usize>,
    pub picked: BTreeSet<usize>,
    pub elements: Elements,
    pub edit: bool,
    pub mode: SelectMode,
    pub multi: bool,
    pub tool: Tool,
    pub tab: Tab,
    /// 0 = bebas, 1 = X, 2 = Y, 3 = Z
    pub axis: usize,
    pub cam: Camera,
    pub wire: bool,
    /// Viewport Shading "Rendered": viewport digambar dengan ray tracer.
    pub rendered: bool,
    pub preview: Option<crate::preview::Preview>,
    pub menu: Option<Menu>,
    pub outline_scroll: f32,
    pub scroll: f32,
    pub frame: f32,
    pub playing: bool,
    pub message: String,
    pub dirty: bool,
    pub brush: Brush,
    pub dyntopo: bool,
    /// Panjang rusuk Dyntopo sebagai bagian dari radius kuas.
    pub detail: f32,
    pub brush_radius: f32,
    pub brush_power: f32,
    pub invert: bool,
    pub mirror: [bool; 3],
    pub voxel: usize,
    /// Tarikan Grab: data awal, titik layar awal, dan pusatnya.
    grab: Option<(Grab, Vec2, V3)>,
    pub sim: Sim,
    /// Node editor menampilkan graf geometri.
    pub geo_view: bool,
    /// Kelompok menu tambah node yang terbuka.
    pub node_group: usize,
    /// Goresan Grease Pencil yang sedang digambar (dunia).
    pub line: Vec<V3>,
    pub line_radius: f32,
    pub erasing: bool,
    pub comp: Vec<Effect>,
    pub backdrop: Backdrop,
    /// (baris, efek) yang sudah tampil di layar render.
    pub comp_shown: (usize, u64),
    pub editor: Editor,
    pub paint_tool: PaintTool,
    pub paint_color: V3,
    pub paint_radius: f32,
    pub paint_strength: f32,
    pub stroke: Option<Stroke>,
    pub hsv_memory: (V3, [f32; 3]),
    /// Kotak warna dan batang hue yang sedang tampil.
    pub picker: Option<(Rect, Rect)>,
    pub node_selected: Option<usize>,
    /// Keluaran node yang menunggu disambungkan.
    pub node_link: Option<usize>,
    pub node_pan: Vec2,
    pub node_second: bool,
    pub gpu: std::collections::HashMap<u32, Shown>,
    pub render_width: usize,
    pub anim: Anim,
    pub render: Option<(Tracer, Option<Texture2D>)>,
    /// Nomor kamera yang sedang dipakai untuk melihat.
    pub view_camera: Option<u32>,
    pub cursor: V3,
    pub snap: Snap,
    pub proportional: bool,
    pub prop_radius: f32,
    pub pivot: Pivot,
    pub bevel_width: f32,
    pub pad: Option<Pad>,
    /// Nama proyek yang dibuka.
    pub project: String,
    pub browser: Option<crate::projects::Browser>,
    /// Terbuka = beranda menutupi editor.
    pub home: Option<crate::home::Home>,
    pub file_picker: Option<crate::files::Picker>,
    /// Folder terakhir tempat berkas dipilih.
    pub last_dir: Option<std::path::PathBuf>,
    pub drag: Option<Drag>,
    pub knife: Option<(Vec2, Vec2)>,
    pub mcp: crate::mcp::Mcp,
}

/// Sidik jari data yang menentukan mesh hasil; berubah = hitung ulang.
fn fingerprint(objects: &[Object], i: usize) -> u64 {
    fn mesh(h: &mut DefaultHasher, o: &Object) {
        for p in &o.verts {
            (p.x.to_bits(), p.y.to_bits(), p.z.to_bits()).hash(h);
        }
        o.faces.hash(h);
        if let Some(c) = &o.curve {
            (c.closed, c.radius.to_bits(), c.res).hash(h);
        }
        if let Some(t) = &o.text {
            (&t.content, t.depth.to_bits()).hash(h);
        }
    }
    let mut h = DefaultHasher::new();
    let o = &objects[i];
    mesh(&mut h, o);
    // Angin membuat bentuk berubah mengikuti waktu dan posisi.
    if o.sway > 0.0 {
        (o.sway.to_bits(), o.now.to_bits()).hash(&mut h);
        let wind = crate::scene::atmosphere::wind_force(objects);
        (wind.x.to_bits(), wind.y.to_bits(), wind.z.to_bits()).hash(&mut h);
        for p in [o.world(V3::ZERO), o.world(v3(1.0, 1.0, 1.0))] {
            (p.x.to_bits(), p.y.to_bits(), p.z.to_bits()).hash(&mut h);
        }
    }
    if !o.shapes.is_empty() || o.skin.is_some() {
        for p in deformed(objects, i) {
            (p.x.to_bits(), p.y.to_bits(), p.z.to_bits()).hash(&mut h);
        }
    }
    if let Some(g) = &o.geo {
        g.save().hash(&mut h);
    }
    if let Some(g) = &o.grease {
        for line in g.current().map_or(&[][..], |k| g.frames[k].1.as_slice()) {
            line.radius.to_bits().hash(&mut h);
            for p in &line.points {
                (p.x.to_bits(), p.y.to_bits(), p.z.to_bits()).hash(&mut h);
            }
        }
    }
    o.rest.hash(&mut h);
    for m in &o.modifiers {
        m.save().hash(&mut h);
        if let Modifier::Boolean { target, .. } = m {
            if let Some(t) = objects.iter().find(|t| t.id == *target) {
                mesh(&mut h, t);
                for x in [o.xf(), t.xf()] {
                    for v in [x.x, x.y, x.z, x.t] {
                        (v.x.to_bits(), v.y.to_bits(), v.z.to_bits()).hash(&mut h);
                    }
                }
            }
        }
    }
    h.finish()
}

fn segments_cross(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> bool {
    let side = |p: Vec2, q: Vec2, r: Vec2| (q - p).perp_dot(r - p);
    side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0
}

impl App {
    pub fn new() -> App {
        let mut app = App::blank();
        app.open_last();
        app.mcp = crate::mcp::Mcp::load();
        app.refresh();
        app
    }

    /// Kembali ke editor kosong; server MCP tetap jalan.
    pub fn clear_scene(&mut self) {
        let mcp = std::mem::replace(&mut self.mcp, crate::mcp::Mcp::off());
        let home = self.home.take();
        *self = App::blank();
        self.mcp = mcp;
        self.home = home;
    }

    /// Editor kosong berisi satu kubus, belum terikat berkas.
    pub fn blank() -> App {
        let mut cube = Object::new(Shape::Cube);
        cube.id = 1;
        let mut app = App {
            objects: vec![cube],
            shown: Vec::new(),
            cache: Vec::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            selected: Some(0),
            picked: BTreeSet::from([0]),
            elements: Elements::default(),
            edit: false,
            mode: SelectMode::Face,
            multi: false,
            tool: Tool::Select,
            tab: Tab::Object,
            axis: 0,
            cam: Camera { yaw: 0.7, pitch: 0.5, dist: 10.0, target: V3::ZERO, ortho: false, zoom: 1.2 },
            wire: false,
            rendered: false,
            preview: None,
            menu: None,
            outline_scroll: 0.0,
            scroll: 0.0,
            frame: 1.0,
            playing: false,
            message: "Xelo by Kenzylynx".into(),
            dirty: false,
            brush: Brush::Draw,
            dyntopo: false,
            detail: 0.3,
            brush_radius: 0.5,
            brush_power: 0.5,
            invert: false,
            mirror: [true, false, false],
            voxel: 32,
            grab: None,
            sim: Sim::default(),
            geo_view: false,
            node_group: 0,
            line: Vec::new(),
            line_radius: 0.04,
            erasing: false,
            comp: Vec::new(),
            backdrop: Backdrop::default(),
            comp_shown: (0, 0),
            editor: Editor::View,
            paint_tool: PaintTool::Brush,
            paint_color: v3(0.9, 0.2, 0.2),
            paint_radius: 0.3,
            paint_strength: 1.0,
            stroke: None,
            hsv_memory: (v3(-1.0, -1.0, -1.0), [0.0; 3]),
            picker: None,
            node_selected: None,
            node_link: None,
            node_pan: Vec2::ZERO,
            node_second: false,
            gpu: Default::default(),
            render_width: 480,
            anim: Anim::default(),
            render: None,
            view_camera: None,
            cursor: V3::ZERO,
            snap: Snap::Off,
            proportional: false,
            prop_radius: 1.5,
            pivot: Pivot::Median,
            bevel_width: 0.2,
            pad: None,
            project: "Proyek 1".into(),
            browser: None,
            home: None,
            file_picker: None,
            last_dir: None,
            drag: None,
            knife: None,
            mcp: crate::mcp::Mcp::off(),
        };
        app.refresh();
        app
    }

    /// Menyegarkan transform induk dan mesh tampilan. Dipanggil tiap frame.
    pub fn refresh(&mut self) {
        // Objek yang sedang diedit/dipahat/dicat ditampilkan dalam bentuk istirahat.
        let shaping = (self.edit && !self.armature_active()) || matches!(self.tool, Tool::Sculpt | Tool::Paint);
        for (i, o) in self.objects.iter_mut().enumerate() {
            let mine = self.selected == Some(i);
            o.rest = shaping && mine;
            if o.editing_shape.is_some() && !(mine && (self.edit || self.tool == Tool::Sculpt)) {
                o.finish_shape();
                self.dirty = true;
            }
        }
        update_parents(&mut self.objects);
        if let Some(id) = self.view_camera {
            match self.objects.iter().find(|o| o.id == id && o.camera.is_some()) {
                Some(o) => self.cam = camera_view(o),
                None => self.leave_camera(),
            }
        }
        self.cache.resize(self.objects.len(), 0);
        self.shown.resize(self.objects.len(), Object::empty(""));
        for i in 0..self.objects.len() {
            let key = fingerprint(&self.objects, i);
            let mesh = if self.cache[i] == key {
                let s = &mut self.shown[i];
                (std::mem::take(&mut s.verts), std::mem::take(&mut s.faces))
            } else {
                self.cache[i] = key;
                let e = evaluate(&self.objects, i);
                (e.verts, e.faces)
            };
            let o = &self.objects[i];
            let mut s = Object::empty("");
            (s.verts, s.faces) = mesh;
            (s.pos, s.rot, s.scale, s.parent_xf) = (o.pos, o.rot, o.scale, o.parent_xf);
            (s.visible, s.id, s.parent) = (o.visible, o.id, o.parent);
            (s.material, s.shading, s.light, s.camera) = (o.material, o.shading, o.light, o.camera);
            s.texture.clone_from(&o.texture);
            (s.now, s.sway, s.water, s.volume, s.volume_noise) = (o.now, o.sway, o.water, o.volume, o.volume_noise);
            (s.volume_aniso, s.wind, s.nature) = (o.volume_aniso, o.wind, o.nature);
            s.field = o.field;
            s.armature.clone_from(&o.armature);
            s.nodes.clone_from(&o.nodes);
            // Mask hanya bisa ditampilkan bila susunan titik tidak diubah modifier.
            if o.modifiers.is_empty() && o.geo.is_none() && o.grease.is_none() {
                s.mask.clone_from(&o.mask);
                s.uv.clone_from(&o.uv);
            }
            s.name.clone_from(&o.name);
            self.shown[i] = s;
        }
        // Hasil simulasi menimpa tampilan (kecuali objek yang sedang dibentuk).
        let mut replaced = Vec::new();
        if let Some(frame) = self.sim_frame() {
            for (id, pose) in frame {
                let Some(i) = self.objects.iter().position(|o| o.id == *id && !o.rest) else { continue };
                replaced.push((i, pose.clone()));
            }
        }
        for (i, pose) in replaced {
            let s = &mut self.shown[i];
            s.parent_xf = Object::empty("").parent_xf;
            match pose {
                Pose::Move(pos, rot, scale) => (s.pos, s.rot, s.scale) = (pos, rot, scale),
                Pose::Mesh(verts, faces) => {
                    (s.pos, s.rot, s.scale) = (V3::ZERO, V3::ZERO, v3(1.0, 1.0, 1.0));
                    (s.verts, s.faces) = (verts, faces);
                    s.uv.clear();
                    s.mask.clear();
                    // Mesh asli dihitung ulang setelah simulasi tidak dipakai.
                    self.cache[i] = 0;
                }
            }
        }
    }

    /// Keluar dari pandangan kamera (misalnya saat layar diputar).
    pub fn leave_camera(&mut self) {
        if self.view_camera.take().is_some() {
            self.cam.zoom = 1.2;
        }
    }

    pub fn active(&self) -> Option<&Object> {
        self.objects.get(self.selected?)
    }

    pub fn snapshot(&mut self) {
        self.undo.push(self.objects.clone());
        if self.undo.len() > 60 {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.dirty = true;
    }

    pub fn deselect(&mut self) {
        self.elements.clear();
    }

    pub fn select_only(&mut self, object: Option<usize>) {
        self.selected = object;
        self.picked = object.into_iter().collect();
        if object.is_none() {
            self.edit = false;
        }
        self.deselect();
    }

    /// Ketukan pada objek, dari viewport atau outliner.
    pub fn tap_object(&mut self, object: Option<usize>) {
        choose(&mut self.picked, object, self.multi);
        self.selected = object.filter(|i| self.picked.contains(i)).or_else(|| self.selected.filter(|i| self.picked.contains(i))).or_else(|| self.picked.iter().next_back().copied());
        self.edit &= self.selected.is_some() && self.active().is_some_and(|o| o.text.is_none() && o.grease.is_none());
        self.deselect();
    }

    pub fn select_all(&mut self) {
        if !self.edit {
            let all: BTreeSet<usize> = (0..self.objects.len()).filter(|&i| self.objects[i].visible).collect();
            self.picked = if self.picked == all { BTreeSet::new() } else { all };
            self.selected = self.selected.filter(|i| self.picked.contains(i)).or_else(|| self.picked.iter().next().copied());
            return;
        }
        let Some(o) = self.selected.and_then(|i| self.objects.get(i)) else { return };
        let e = &mut self.elements;
        match self.mode {
            SelectMode::Vertex => e.verts = if e.verts.len() == o.verts.len() { BTreeSet::new() } else { (0..o.verts.len()).collect() },
            SelectMode::Edge => {
                let all = o.edges();
                e.edges = if e.edges == all { BTreeSet::new() } else { all };
            }
            SelectMode::Face => e.faces = if e.faces.len() == o.faces.len() { BTreeSet::new() } else { (0..o.faces.len()).collect() },
        }
    }

    pub fn toggle_edit(&mut self) {
        if self.edit {
            self.edit = false;
        } else {
            self.anim.pose = false;
            match self.active() {
                Some(o) if o.armature.is_some() => {
                    self.edit = true;
                    self.tab = Tab::Anim;
                    self.scroll = 0.0;
                }
                Some(o) if !o.is_mesh() => self.message = "Lampu/kamera tidak punya mesh".into(),
                Some(o) if o.grease.is_some() => self.message = "Grease Pencil: pakai Draw Mode".into(),
                Some(o) if o.text.is_some() => self.message = "Teks: pakai 'Jadikan mesh' dulu".into(),
                Some(o) => {
                    if o.curve.is_some() {
                        self.mode = SelectMode::Vertex;
                    }
                    self.edit = true;
                    self.tab = Tab::Mesh;
                    self.scroll = 0.0;
                }
                None => {}
            }
        }
        self.deselect();
    }

    pub fn history(&mut self, back: bool) {
        self.anim.base = None;
        self.anim.chosen.clear();
        let (from, to) = if back { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) };
        if let Some(state) = from.pop() {
            // Objek aktif dan Mode Edit dipertahankan lewat nomor objeknya.
            let id = self.selected.and_then(|i| self.objects.get(i)).map(|o| o.id);
            let edit = self.edit;
            to.push(std::mem::replace(&mut self.objects, state));
            let same = self.objects.iter().position(|o| Some(o.id) == id);
            self.select_only(same);
            self.edit = edit && self.active().is_some_and(|o| o.text.is_none());
            self.dirty = true;
        }
    }

    pub fn add(&mut self, what: Shape2) {
        self.snapshot();
        let mut o = match what {
            Shape2::Mesh(shape) => Object::new(shape),
            Shape2::Curve => Object::new_curve(),
            Shape2::Text => Object::new_text("TEKS"),
            Shape2::Lamp => Object::new_light(false),
            Shape2::Sun => Object::new_light(true),
            Shape2::Spot | Shape2::Area => {
                let mut o = Object::new_light(false);
                if let Some(l) = &mut o.light {
                    if what == Shape2::Spot {
                        (l.spot, l.power) = (45.0, 20.0);
                    } else {
                        (l.size, l.power) = (2.0, 8.0);
                    }
                }
                o.name = if what == Shape2::Spot { "Spot" } else { "Area" }.into();
                o
            }
            Shape2::Camera => Object::new_camera(),
            Shape2::Wind => Object::new_wind(),
            // Seed berbeda tiap kali, jadi dua pohon tidak kembar.
            Shape2::Nature(kind) => crate::scene::nature::object(kind, self.objects.len() as u32 * 7 + 1),
            Shape2::Armature => {
                let mut a = Object::empty("Armature");
                a.armature = Some(Armature::new());
                a
            }
            Shape2::Grease => {
                let mut g = Object::empty("Grease");
                g.grease = Some(Grease::new());
                g.material.rgb = v3(0.05, 0.05, 0.05);
                g
            }
        };
        o.name = format!("{} {}", o.name, self.objects.len() + 1);
        o.pos = self.cursor;
        o.animate(self.frame);
        match what {
            // Lampu diletakkan di atas supaya tidak tertanam di dalam benda.
            Shape2::Lamp | Shape2::Sun | Shape2::Spot | Shape2::Area => o.pos.y += 3.0,
            // Kamera baru persis di sudut pandang sekarang.
            Shape2::Camera => aim_camera(&mut o, &self.cam),
            Shape2::Wind => o.pos.y += 2.0,
            _ => {}
        }
        let i = push_object(&mut self.objects, o);
        self.edit = false;
        self.select_only(Some(i));
        self.tab = Tab::Object;
        self.scroll = 0.0;
        if what == Shape2::Grease {
            self.set_mode(Mode::Draw);
        }
    }

    pub fn set_frame(&mut self, frame: f32) {
        self.anim.base = None;
        self.frame = frame.clamp(self.anim.timeline.start as f32, self.anim.timeline.end as f32);
        for o in &mut self.objects {
            o.animate(self.frame);
        }
    }

    pub fn key(&mut self, add: bool) {
        if self.picked.is_empty() {
            return;
        }
        self.snapshot();
        let frame = self.frame.round() as u32;
        let posing = self.mode_now() == Mode::Pose;
        for &i in &self.picked {
            let o = &mut self.objects[i];
            match add {
                true if posing => o.key_pose(frame),
                true => o.key_all(frame),
                false => o.unkey(frame),
            }
        }
        if add {
            self.message = format!("Key di frame {frame}");
        }
    }

    pub fn project(&self, p: V3, view: Rect) -> Option<(f32, f32, f32)> {
        self.cam.project(p, view.w, view.h).map(|q| (q.0 + view.x, q.1 + view.y, q.2))
    }

    fn screen(&self, p: V3, view: Rect) -> Option<Vec2> {
        self.project(p, view).map(|q| vec2(q.0, q.1))
    }

    /// Apakah titik dunia tertutup muka (mesh asli objek aktif + objek lain).
    fn hidden(&self, p: V3) -> bool {
        if self.wire || self.active().is_some_and(|o| o.curve.is_some()) {
            return false;
        }
        let blocks = |o: &Object| self.cam.occluded(std::slice::from_ref(o), p);
        self.shown.iter().enumerate().any(|(i, o)| Some(i) != self.selected && blocks(o)) || self.active().is_some_and(blocks)
    }

    pub fn pick(&mut self, at: Vec2, view: Rect) {
        let cam = self.cam;
        let (origin, dir) = cam.ray(at.x - view.x, at.y - view.y, view.w, view.h);
        // Pose/Edit tulang: ketukan memilih tulang.
        if self.mode_now() == Mode::Pose || self.editing_bones() {
            if let Some((bone, tail, _)) = self.selected.and_then(|i| self.bone_near(i, at, view)) {
                (self.anim.bone, self.anim.tail) = (bone, tail);
                self.anim.key = None;
            }
            return;
        }
        if !self.edit {
            let armature = (0..self.objects.len()).find(|&i| self.objects[i].visible && self.objects[i].armature.is_some() && self.bone_near(i, at, view).is_some());
            if armature.is_some() {
                self.tap_object(armature);
                return;
            }
            let icon = self.objects.iter().position(|o| {
                o.visible && !o.is_mesh() && Some(o.id) != self.view_camera && self.screen(o.xf().t, view).is_some_and(|q| q.distance(at) < screen_height() * 0.05)
            });
            if icon.is_some() {
                self.tap_object(icon);
                return;
            }
            let mut best: Option<(f32, usize)> = None;
            for (oi, o) in self.shown.iter().enumerate().filter(|(_, o)| o.visible) {
                if let Some((t, _)) = o.ray_hit(origin, dir) {
                    if best.map_or(true, |b| t < b.0) {
                        best = Some((t, oi));
                    }
                }
            }
            // Kurva tanpa tebal hanya bisa dikenai lewat titik kontrolnya.
            let near_curve = || {
                self.objects.iter().position(|o| o.visible && o.curve.is_some() && o.verts.iter().any(|&p| self.screen(o.world(p), view).is_some_and(|q| q.distance(at) < screen_height() * 0.05)))
            };
            let hit = best.map(|b| b.1).or_else(near_curve);
            self.tap_object(hit);
            return;
        }
        let Some(o) = self.active() else { return };
        let limit = screen_height() * 0.05;
        let screen = |k: usize| self.screen(o.world(o.verts[k]), view);
        match self.mode {
            SelectMode::Vertex => {
                let mut near: Vec<(f32, usize)> = (0..o.verts.len()).filter_map(|k| screen(k).map(|q| (at.distance(q), k))).filter(|c| c.0 < limit).collect();
                near.sort_by(|a, b| a.0.total_cmp(&b.0));
                let hit = near.into_iter().map(|c| c.1).find(|&k| !self.hidden(o.world(o.verts[k])));
                choose(&mut self.elements.verts, hit, self.multi);
            }
            SelectMode::Edge => {
                let mut near = Vec::new();
                for (a, b) in o.edges() {
                    let (Some(p), Some(q)) = (screen(a), screen(b)) else { continue };
                    let t = ((at - p).dot(q - p) / (q - p).length_squared().max(1e-6)).clamp(0.0, 1.0);
                    let d = at.distance(p.lerp(q, t));
                    if d < limit {
                        near.push((d, (a, b)));
                    }
                }
                near.sort_by(|a, b| a.0.total_cmp(&b.0));
                let hit = near.into_iter().map(|c| c.1).find(|&(a, b)| !self.hidden(o.world(o.verts[a].add(o.verts[b]).mul(0.5))));
                choose(&mut self.elements.edges, hit, self.multi);
            }
            SelectMode::Face => {
                let hit = o.ray_hit(origin, dir).map(|h| h.1);
                choose(&mut self.elements.faces, hit, self.multi);
            }
        }
    }

    pub fn place_cursor(&mut self, at: Vec2, view: Rect) {
        let (origin, dir) = self.cam.ray(at.x - view.x, at.y - view.y, view.w, view.h);
        let hit = self.shown.iter().filter(|o| o.visible).filter_map(|o| o.ray_hit(origin, dir)).map(|h| h.0).fold(f32::MAX, f32::min);
        let t = if hit < f32::MAX {
            hit
        } else if dir.y.abs() > 0.05 && -origin.y / dir.y > 0.0 {
            -origin.y / dir.y
        } else {
            self.cam.target.sub(origin).dot(dir)
        };
        let mut p = origin.add(dir.mul(t));
        if self.snap == Snap::Grid {
            p = v3(snap(p.x, 0.5), snap(p.y, 0.5), snap(p.z, 0.5));
        }
        self.cursor = p;
        self.message = format!("Kursor 3D: {:.2} {:.2} {:.2}", p.x, p.y, p.z);
    }

    // ---------- Geser / putar / skala ----------

    pub fn chosen_verts(&self) -> BTreeSet<usize> {
        self.active().map_or(BTreeSet::new(), |o| self.elements.moved_verts(o))
    }

    pub fn pivot_point(&self) -> Option<V3> {
        if self.pivot == Pivot::Cursor {
            return Some(self.cursor);
        }
        if self.edit {
            let o = self.active()?;
            return Some(median(self.chosen_verts().into_iter().map(|i| o.world(o.verts[i]))));
        }
        (self.pivot == Pivot::Median).then(|| median(self.picked.iter().filter_map(|&i| self.objects.get(i)).map(|o| o.xf().t)))
    }

    fn new_drag(&self, start: Vec2) -> Option<Drag> {
        let weights = if self.mode_now() == Mode::Pose || self.editing_bones() {
            Vec::new()
        } else if self.edit {
            let o = self.active()?;
            let chosen = self.chosen_verts();
            if chosen.is_empty() {
                return None;
            }
            weights(o, &chosen, self.proportional.then_some(self.prop_radius))
        } else if self.picked.is_empty() {
            return None;
        } else {
            Vec::new()
        };
        Some(Drag { base: self.objects.clone(), total: Vec2::ZERO, start, weights, pivot: self.pivot_point(), grip: None, center: V3::ZERO, ppu: 1.0 })
    }

    /// Mulai menarik gizmo bila `start` mengenai salah satu pegangannya.
    pub fn begin_drag(&mut self, start: Vec2, view: Rect, u: f32) -> bool {
        let Some(gizmo) = self.gizmo(view, u) else { return false };
        let Some(grip) = gizmo.hit(start, u) else { return false };
        self.drag = self.new_drag(start).map(|d| Drag { grip: Some(grip), center: gizmo.center, ppu: gizmo.ppu, ..d });
        if self.drag.is_some() {
            self.snapshot();
        }
        self.drag.is_some()
    }

    /// Skala sepanjang satu sumbu. Objek tunggal dan titik terpilih tumbuh ke arah
    /// pegangan yang ditarik; sisi seberangnya tetap di tempat.
    fn stretch(&mut self, drag: &Drag, grip: Grip, pulled: f32) {
        let axis = grip.axis;
        let out = grip.dir.mul(grip.sign);
        let factor = |width: f32, sides: f32| {
            let k = if width > 1e-3 { 1.0 + pulled * sides / width } else { 1.0 + pulled };
            if self.snap == Snap::Grid { snap(k, 0.1).max(0.1) } else { k.max(0.02) }
        };
        let only = |k: f32| Op::Scale(v3(if axis == 0 { k } else { 1.0 }, if axis == 1 { k } else { 1.0 }, if axis == 2 { k } else { 1.0 }));
        if let Some(i) = self.one_sided() {
            // Sumbu lokal objek: faktor dan pergeseran pusat dihitung dari ukurannya.
            let o = &drag.base[i];
            let xf = o.xf();
            let column = [xf.x, xf.y, xf.z][axis];
            let side: Vec<f32> = o.verts.iter().map(|p| p.get(axis)).collect();
            let lo = side.iter().copied().fold(f32::MAX, f32::min);
            let hi = side.iter().copied().fold(f32::MIN, f32::max);
            let (width, anchor) = if side.is_empty() { (0.0, 0.0) } else { ((hi - lo) * column.len(), if grip.sign > 0.0 { lo } else { hi }) };
            let now = o.scale.get(axis).abs().max(1e-4);
            let k = factor(width, 1.0).clamp(0.01 / now, 100.0 / now);
            self.objects.clone_from(&drag.base);
            transform_objects(&mut self.objects, &self.picked, None, only(k));
            let shift = column.mul((1.0 - k) * anchor);
            let back = self.objects[i].parent_xf.inverse();
            let local = back.linear(shift);
            self.objects[i].pos = self.objects[i].pos.add(local);
            update_parents(&mut self.objects);
        } else if self.edit {
            let Some(o) = self.selected.and_then(|i| drag.base.get(i)) else { return };
            let along: Vec<f32> = drag.weights.iter().filter(|w| w.1 >= 1.0).map(|w| o.world(o.verts[w.0]).sub(drag.center).dot(out)).collect();
            let lo = along.iter().copied().fold(f32::MAX, f32::min);
            let width = along.iter().copied().fold(f32::MIN, f32::max) - lo;
            let anchored = Drag { pivot: Some(drag.center.add(out.mul(lo))), base: drag.base.clone(), weights: drag.weights.clone(), ..*drag };
            self.apply_op(&anchored, only(factor(width, 1.0)));
        } else {
            let half = 1.0_f32.max(60.0 / drag.ppu);
            self.apply_op(drag, only(factor(half, 1.0)));
        }
    }

    fn apply_op(&mut self, drag: &Drag, op: Op) {
        self.objects.clone_from(&drag.base);
        if self.bone_op(op) {
        } else if self.edit {
            if let Some(o) = self.selected.and_then(|i| self.objects.get_mut(i)) {
                transform_verts(o, &drag.weights, drag.pivot.unwrap_or(V3::ZERO), op);
            }
        } else {
            transform_objects(&mut self.objects, &self.picked, drag.pivot, op);
        }
    }

    /// Titik tujuan snap: titik terdekat di layar yang tidak ikut digeser.
    fn snap_target(&self, drag: &Drag, at: Vec2, view: Rect) -> Option<V3> {
        let moving: BTreeSet<usize> = drag.weights.iter().map(|w| w.0).collect();
        let mut best: Option<(f32, V3)> = None;
        for (i, shown) in self.shown.iter().enumerate() {
            let mine = if self.edit { Some(i) == self.selected } else { self.picked.contains(&i) };
            if !shown.visible || (mine && !self.edit) {
                continue;
            }
            let o = if mine { &drag.base[i] } else { shown };
            for (k, &p) in o.verts.iter().enumerate() {
                if mine && moving.contains(&k) {
                    continue;
                }
                let w = o.world(p);
                if let Some(q) = self.screen(w, view) {
                    let d = q.distance(at);
                    if d < screen_height() * 0.05 && best.map_or(true, |b| d < b.0) {
                        best = Some((d, w));
                    }
                }
            }
        }
        best.map(|b| b.1)
    }

    /// Titik yang menempel saat snap: titik terpilih terdekat dengan awal sentuhan.
    fn snap_source(&self, drag: &Drag, view: Rect) -> Option<V3> {
        let points: Vec<V3> = if self.edit {
            let o = &drag.base[self.selected?];
            drag.weights.iter().filter(|w| w.1 >= 1.0).map(|w| o.world(o.verts[w.0])).collect()
        } else {
            self.picked.iter().map(|&i| drag.base[i].xf().t).collect()
        };
        points.into_iter().min_by(|&a, &b| {
            let d = |p: V3| self.screen(p, view).map_or(f32::MAX, |q| q.distance(drag.start));
            d(a).total_cmp(&d(b))
        })
    }

    pub fn update_drag(&mut self, delta: Vec2, at: Vec2, view: Rect) {
        let Some(mut drag) = self.drag.take() else { return };
        let Some(grip) = drag.grip else { return };
        drag.total += delta;
        let cam = self.cam;
        let t = drag.total;
        let grid = self.snap == Snap::Grid;
        // Jarak dunia sepanjang sumbu, sesuai arah sumbu itu di layar.
        let along = t.dot(grip.screen) / grip.screen.length_squared().max(1.0);
        match (grip.part, self.tool) {
            (Part::Ball, _) => self.stretch(&drag, grip, along * grip.sign),
            (Part::Ring, _) => {
                let length = grip.screen.length().max(1e-3);
                // Cincin yang terlihat hampir dari samping tidak boleh berputar terlalu cepat.
                let radius = if self.tool == Tool::Xform { 48.0 } else { 66.0 };
                let floor = radius * 0.6 * screen_height() / 400.0;
                let a = t.dot(grip.screen / length) / length.max(floor);
                let a = if grid { snap(a, 15f32.to_radians()) } else { a };
                self.apply_op(&drag, Op::Rotate(grip.dir, a));
            }
            (Part::Center, Tool::Scale) => {
                let mut k = (1.0 + (t.x - t.y) * 0.006).max(0.05);
                if grid {
                    k = snap(k, 0.1).max(0.1);
                }
                self.apply_op(&drag, Op::Scale(v3(k, k, k)));
            }
            (part, _) => {
                let axis = grip.dir;
                let mut d = if part == Part::Center {
                    cam.right().mul(t.x / drag.ppu).add(cam.up().mul(-t.y / drag.ppu))
                } else {
                    axis.mul(along)
                };
                if grid {
                    d = v3(snap(d.x, 0.25), snap(d.y, 0.25), snap(d.z, 0.25));
                }
                if self.snap == Snap::Vertex {
                    if let (Some(to), Some(from)) = (self.snap_target(&drag, at, view), self.snap_source(&drag, view)) {
                        d = to.sub(from);
                        if part == Part::Arrow {
                            d = axis.mul(d.dot(axis));
                        }
                    }
                }
                self.apply_op(&drag, Op::Move(d));
            }
        }
        self.drag = Some(drag);
    }

    /// Menerapkan angka dari keypad untuk alat yang aktif.
    fn apply_number(&mut self, value: f32) {
        let axes = [v3(1.0, 0.0, 0.0), v3(0.0, 1.0, 0.0), v3(0.0, 0.0, 1.0)];
        let axis = self.axis;
        let op = match self.tool {
            Tool::Rotate => Op::Rotate(if axis == 0 { self.cam.forward().mul(-1.0) } else { axes[axis - 1] }, value.to_radians()),
            Tool::Scale => {
                let pick = |n: usize| if axis == 0 || axis == n { value } else { 1.0 };
                Op::Scale(v3(pick(1), pick(2), pick(3)))
            }
            _ if axis == 0 => {
                self.message = "Geser dengan angka: pilih sumbu X/Y/Z dulu".into();
                return;
            }
            _ => Op::Move(axes[axis - 1].mul(value)),
        };
        let Some(drag) = self.new_drag(Vec2::ZERO) else {
            self.message = "Pilih dulu yang mau diubah".into();
            return;
        };
        self.snapshot();
        self.apply_op(&drag, op);
    }

    // ---------- Keypad ----------

    pub fn open_pad(&mut self, field: Field) {
        let o = self.active();
        let (title, value): (String, String) = match field {
            Field::Time(k) => {
                let t = self.anim.timeline;
                (["Frame mulai", "Frame akhir", "FPS (1 - 120)", "Frame sekarang"][k].into(), [t.start, t.end, t.fps, self.anim_frame()][k].to_string())
            }
            Field::ShapeValue(k) => match o.and_then(|o| o.shapes.get(k)) {
                Some(s) => (s.name.clone(), format!("{:.2}", s.value)),
                None => return,
            },
            Field::Influence(k) => match o.and_then(|o| o.constraints.get(k)) {
                Some(c) => ("Pengaruh (0 - 1)".into(), format!("{:.2}", c.influence)),
                None => return,
            },
            Field::Distance(k) => match o.and_then(|o| o.constraints.get(k)) {
                Some(c) => (if c.kind == ConstraintKind::FollowPath { "Lama perjalanan (frame)" } else { "Jarak maksimum" }.into(), format!("{:.2}", c.distance)),
                None => return,
            },
            Field::Transform(group, axis) => {
                let Some(o) = o else { return };
                let v = [o.pos, o.rot, o.scale][group].get(axis);
                let v = if group == 1 { v.to_degrees() } else { v };
                (format!("{} {}", ["Posisi", "Rotasi", "Skala"][group], ["X", "Y", "Z"][axis]), format!("{v:.3}"))
            }
            Field::Apply => {
                let what = match self.tool {
                    Tool::Rotate => "Putar (derajat)",
                    Tool::Scale => "Skala (kali)",
                    _ => "Geser (jarak)",
                };
                (format!("{what}, sumbu {}", ["bebas", "X", "Y", "Z"][self.axis]), String::new())
            }
            Field::ArrayOffset(m, axis) => match o.and_then(|o| o.modifiers.get(m)) {
                Some(Modifier::Array { offset, .. }) => (format!("Jarak array {}", ["X", "Y", "Z"][axis]), format!("{}", offset.get(axis))),
                _ => return,
            },
            Field::Thickness(m) => match o.and_then(|o| o.modifiers.get(m)) {
                Some(Modifier::Solidify { thickness }) => ("Ketebalan".into(), format!("{thickness}")),
                _ => return,
            },
            Field::Scatter(m, k) => match o.and_then(|o| o.modifiers.get(m)) {
                Some(&Modifier::Scatter { count, radius, size, vary, .. }) => {
                    (["Jumlah", "Radius", "Ukuran", "Variasi 0-1"][k].into(), format!("{}", [count as f32, radius, size, vary][k]))
                }
                _ => return,
            },
            Field::BevelWidth => ("Lebar bevel".into(), format!("{}", self.bevel_width)),
            Field::PropRadius => ("Radius proportional".into(), format!("{}", self.prop_radius)),
            Field::Text => match o.and_then(|o| o.text.as_ref()) {
                Some(t) => ("Tulisan".into(), t.content.clone()),
                None => return,
            },
            Field::TextDepth => match o.and_then(|o| o.text.as_ref()) {
                Some(t) => ("Tebal huruf".into(), format!("{}", t.depth)),
                None => return,
            },
            Field::Mat(k) => {
                let Some(o) = o else { return };
                let m = o.material;
                let v = [m.rgb.x, m.rgb.y, m.rgb.z, m.metallic, m.roughness, m.alpha, m.emission][k];
                let max = if k == 6 { MAX_EMISSION } else { 1.0 };
                (format!("{} (0 - {max})", ["Merah", "Hijau", "Biru", "Metallic", "Roughness", "Alpha", "Emisi"][k]), format!("{v:.2}"))
            }
            Field::Power => match o.and_then(|o| o.light) {
                Some(l) => ("Kekuatan lampu".into(), format!("{}", l.power)),
                None => return,
            },
            Field::BrushRadius => ("Radius kuas".into(), format!("{:.2}", self.brush_radius)),
            Field::BrushStrength => ("Kekuatan kuas (0 - 1)".into(), format!("{:.2}", self.brush_power)),
            Field::Voxel => ("Detail remesh (12 - 64)".into(), format!("{}", self.voxel)),
            Field::Hsv(k) => (format!("{} (0 - 1)", ["Hue", "Saturation", "Value"][k]), format!("{:.2}", self.hsv()[k])),
            Field::NodeValue(k) => {
                let node = self.graph().and_then(|g| g.nodes.get(self.node_selected?));
                let Some(n) = node else { return };
                let mut copy = *n;
                ("Nilai node".into(), format!("{}", *node_value(&mut copy, k)))
            }
            Field::Phys(k) => match o.and_then(|o| o.phys.kind.params().get(k).map(|p| (p, o.phys.p[k]))) {
                Some((p, v)) => (format!("{} ({} - {})", p.0, p.2, p.3), format!("{v}")),
                None => return,
            },
            Field::Fx(k) => match self.comp.get(k) {
                Some(e) => (format!("{} ({} - {})", EFFECTS[e.kind].0, EFFECTS[e.kind].3, EFFECTS[e.kind].4), format!("{}", e.amount)),
                None => return,
            },
            Field::World(k) => (["Latar merah (0 - 1)", "Latar hijau (0 - 1)", "Latar biru (0 - 1)", "Pendar (0 - 4)", "Kabut (0 - 1)", "Tinggi kabut (0 = merata)", "Awan (0 - 1)", "Hujan (0 - 1)", "Angin (0 - 2)", "Air (0 - 1 riak, 1 - 2 deras)", "Kabut merah (0 - 1)", "Kabut hijau (0 - 1)", "Kabut biru (0 - 1)", "Density volume (0 - 5)", "Noise volume (0 - 1)", "Anisotropy (-0.9 - 0.9)", "Anisotropy kabut (-0.9 - 0.9)", "Kekuatan angin (-20 - 20)", "Seed", "Ukuran (0.2 - 4)", "Kerapatan (0.1 - 2.5)", "Kedalaman sungai (0 - 3)"][k].into(), format!("{:.2}", self.world_value(k))),
            Field::SaveAs => ("Simpan sebagai".into(), String::new()),
            Field::Find => ("Cari proyek".into(), self.home.as_ref().map_or_else(String::new, |h| h.query.clone())),
            Field::CardName => ("Nama baru proyek".into(), self.home.as_ref().map_or_else(String::new, |h| h.target.to_uppercase())),
            Field::Rename => ("Nama baru proyek".into(), self.project.to_uppercase()),
            Field::LineRadius => ("Tebal garis".into(), format!("{}", self.line_radius)),
            Field::PaintRadius => ("Radius kuas".into(), format!("{:.2}", self.paint_radius)),
            Field::PaintStrength => ("Kekuatan kuas (0 - 1)".into(), format!("{:.2}", self.paint_strength)),
            Field::Lens => match o.and_then(|o| o.camera) {
                Some(lens) => ("Lensa (mm)".into(), format!("{lens:.0}")),
                None => return,
            },
            Field::CurveRadius => match o.and_then(|o| o.curve) {
                Some(c) => ("Tebal pipa (0 = garis)".into(), format!("{}", c.radius)),
                None => return,
            },
        };
        self.pad = Some(Pad { field, title, buffer: value, letters: matches!(field, Field::Text | Field::SaveAs | Field::Rename | Field::Find | Field::CardName) });
    }

    pub fn confirm_pad(&mut self) {
        let Some(pad) = self.pad.take() else { return };
        match pad.field {
            Field::SaveAs => return self.save_as(&pad.buffer),
            Field::Rename => return self.rename_project(&pad.buffer),
            Field::Find => return self.find_project(pad.buffer),
            Field::CardName => return self.rename_card(&pad.buffer),
            _ => {}
        }
        if pad.field == Field::Text {
            if let Some(i) = self.selected {
                self.snapshot();
                if let Some(t) = &mut self.objects[i].text {
                    t.content = pad.buffer;
                }
            }
            return;
        }
        let Some(value) = pad.buffer.parse::<f32>().ok().filter(|v| v.is_finite() && v.abs() < 1e4) else {
            self.message = "Angka tidak sah".into();
            return;
        };
        match pad.field {
            Field::Time(k) => self.set_time(k, value.max(0.0) as u32),
            Field::Fx(k) => self.set_effect(k, value),
            Field::World(k) => self.set_world(k, value),
            Field::LineRadius => self.line_radius = value.abs().clamp(0.005, 0.5),
            Field::Phys(k) => {
                self.snapshot();
                self.set_param(k, value);
            }
            Field::Apply => self.apply_number(value),
            Field::BevelWidth => self.bevel_width = value.abs().max(0.01),
            Field::PropRadius => self.prop_radius = value.abs().max(0.1),
            Field::BrushRadius => self.brush_radius = value.abs().clamp(0.05, 3.0),
            Field::BrushStrength => self.brush_power = value.abs().clamp(0.05, 1.0),
            Field::Voxel => self.voxel = value.abs().clamp(12.0, 64.0) as usize,
            Field::Hsv(k) => {
                self.snapshot();
                let mut hsv = self.hsv();
                hsv[k] = value;
                self.set_hsv(hsv);
            }
            Field::NodeValue(k) => {
                self.snapshot();
                let selected = self.node_selected;
                if let Some(n) = self.graph_mut().and_then(|g| g.nodes.get_mut(selected?)) {
                    *node_value(n, k) = value;
                }
            }
            Field::PaintRadius => self.paint_radius = value.abs().clamp(0.02, 2.0),
            Field::PaintStrength => self.paint_strength = value.abs().clamp(0.05, 1.0),
            Field::Mat(k) => {
                self.snapshot();
                self.set_material(k, |_| value);
            }
            field => {
                let Some(i) = self.selected else { return };
                self.snapshot();
                let o = &mut self.objects[i];
                match field {
                    Field::ShapeValue(k) => {
                        if let Some(s) = o.shapes.get_mut(k) {
                            s.value = value.clamp(-1.0, 2.0);
                        }
                    }
                    Field::Influence(k) => {
                        if let Some(c) = o.constraints.get_mut(k) {
                            c.influence = value.clamp(0.0, 1.0);
                        }
                    }
                    Field::Distance(k) => {
                        if let Some(c) = o.constraints.get_mut(k) {
                            c.distance = value.abs();
                        }
                    }
                    Field::Transform(group, axis) => {
                        let target = match group {
                            0 => &mut o.pos,
                            1 => &mut o.rot,
                            _ => &mut o.scale,
                        };
                        let value = match group {
                            1 => value.to_radians(),
                            2 if value.abs() < 0.01 => 0.01,
                            _ => value,
                        };
                        target.set(axis, value);
                    }
                    Field::ArrayOffset(m, axis) => {
                        if let Some(Modifier::Array { offset, .. }) = o.modifiers.get_mut(m) {
                            offset.set(axis, value);
                        }
                    }
                    Field::Scatter(m, k) => {
                        if let Some(x) = o.modifiers.get_mut(m) {
                            set_scatter(x, k, value);
                        }
                    }
                    Field::Thickness(m) => {
                        if let Some(Modifier::Solidify { thickness }) = o.modifiers.get_mut(m) {
                            *thickness = value;
                        }
                    }
                    Field::TextDepth => {
                        if let Some(t) = &mut o.text {
                            t.depth = value.abs().max(0.02);
                        }
                    }
                    Field::Power => {
                        if let Some(l) = &mut o.light {
                            l.power = value.abs();
                        }
                    }
                    Field::Lens => {
                        if o.camera.is_some() {
                            o.camera = Some(value.clamp(10.0, 200.0));
                        }
                    }
                    Field::CurveRadius => {
                        if let Some(c) = &mut o.curve {
                            c.radius = value.abs();
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    fn set_material(&mut self, k: usize, f: impl Fn(f32) -> f32) {
        for &j in &self.picked {
            let Some(o) = self.objects.get_mut(j) else { continue };
            let m = &mut o.material;
            let v = match k {
                0 => &mut m.rgb.x,
                1 => &mut m.rgb.y,
                2 => &mut m.rgb.z,
                3 => &mut m.metallic,
                4 => &mut m.roughness,
                5 => &mut m.alpha,
                _ => &mut m.emission,
            };
            let max = if k == 6 { MAX_EMISSION } else { 1.0 };
            *v = f(*v).clamp(0.0, max);
        }
    }

    // ---------- Pisau ----------

    pub fn cut_knife(&mut self, from: Vec2, to: Vec2, view: Rect) {
        let Some(o) = self.active().filter(|o| self.edit && o.curve.is_none()) else {
            self.message = "Pisau hanya di Mode Edit".into();
            return;
        };
        let ray = |p: Vec2| self.cam.ray(p.x - view.x, p.y - view.y, view.w, view.h);
        let ((o1, d1), (o2, d2)) = (ray(from), ray(to));
        // Bidang yang dibentuk goresan dan mata kamera.
        let normal = d1.cross(o2.add(d2).sub(o1)).norm();
        let mut cuts = std::collections::BTreeMap::new();
        for (a, b) in o.edges() {
            let (wa, wb) = (o.world(o.verts[a]), o.world(o.verts[b]));
            let (Some(p), Some(q)) = (self.screen(wa, view), self.screen(wb, view)) else { continue };
            if !segments_cross(from, to, p, q) {
                continue;
            }
            let (da, db) = (normal.dot(wa.sub(o1)), normal.dot(wb.sub(o1)));
            if (da - db).abs() < 1e-6 {
                continue;
            }
            let t = (da / (da - db)).clamp(0.02, 0.98);
            if !self.hidden(wa.add(wb.sub(wa).mul(t))) {
                cuts.insert((a, b), t);
            }
        }
        if cuts.len() < 2 {
            self.message = "Goresan harus memotong dua sisi".into();
            return;
        }
        let Some(i) = self.selected else { return };
        self.snapshot();
        let n = self.objects[i].knife(&cuts);
        self.deselect();
        self.message = format!("{n} muka terpotong");
    }

    // ---------- Pahat ----------

    pub fn mode_now(&self) -> Mode {
        match self.tool {
            Tool::Weight => Mode::Weight,
            Tool::Pencil => Mode::Draw,
            _ if self.anim.pose && self.armature_active() => Mode::Pose,
            Tool::Sculpt => Mode::Sculpt,
            Tool::Paint => Mode::Paint,
            _ if self.edit => Mode::Edit,
            _ => Mode::Object,
        }
    }

    fn sculptable(&self) -> bool {
        self.active().is_some_and(|o| o.is_mesh() && o.curve.is_none() && o.text.is_none() && o.grease.is_none() && o.visible)
    }

    pub fn set_mode(&mut self, mode: Mode) {
        self.editor = Editor::View;
        self.anim.pose = false;
        if mode == Mode::Pose {
            let Some(rig) = self.rig() else {
                self.message = "Pilih armature dulu".into();
                return;
            };
            if self.selected != Some(rig) {
                self.select_only(Some(rig));
            }
            self.edit = false;
            self.anim.pose = true;
            self.tool = Tool::Rotate;
            self.tab = Tab::Anim;
            self.scroll = 0.0;
            self.deselect();
            return;
        }
        if mode == Mode::Draw {
            if !self.active().is_some_and(|o| o.grease.is_some() && o.visible) {
                self.message = "Tambah Grease Pencil dulu (menu Add)".into();
                return;
            }
            self.edit = false;
            self.tool = Tool::Pencil;
            self.tab = Tab::Object;
            self.erasing = false;
            self.scroll = 0.0;
            self.deselect();
            return;
        }
        if mode == Mode::Weight {
            if !self.active().is_some_and(|o| o.skin.is_some() && o.modifiers.is_empty() && o.visible) || self.rig().is_none() {
                self.message = "Weight paint: ikat mesh (tanpa modifier) ke armature dulu".into();
                return;
            }
            self.edit = false;
            self.tool = Tool::Weight;
            self.tab = Tab::Anim;
            self.wire = false;
            self.scroll = 0.0;
            self.deselect();
            return;
        }
        if mode == Mode::Sculpt {
            if !self.sculptable() {
                self.message = "Sculpt butuh objek mesh yang terlihat".into();
                return;
            }
            self.edit = false;
            self.tool = Tool::Sculpt;
            self.tab = Tab::Sculpt;
            self.scroll = 0.0;
            self.deselect();
            return;
        }
        if mode == Mode::Paint {
            if !self.prepare_texture() {
                return;
            }
            self.edit = false;
            self.tool = Tool::Paint;
            self.tab = Tab::Paint;
            self.wire = false;
            self.scroll = 0.0;
            self.deselect();
            return;
        }
        if matches!(self.tool, Tool::Sculpt | Tool::Paint | Tool::Weight | Tool::Pencil) {
            self.tool = Tool::Select;
            self.tab = Tab::Object;
            self.scroll = 0.0;
        }
        if self.tool == Tool::Knife && mode == Mode::Object {
            self.tool = Tool::Select;
        }
        if self.edit != (mode == Mode::Edit) {
            self.toggle_edit();
        }
    }

    /// Keluar dari Sculpt/Paint bila objek aktif tidak bisa dipakai lagi.
    pub fn check_mode(&mut self) {
        let lost_uv = self.tool == Tool::Paint && !self.active().is_some_and(|o| o.has_uv() && o.texture.is_some() && o.modifiers.is_empty());
        let lost_skin = self.tool == Tool::Weight && !(self.active().is_some_and(|o| o.skin.is_some() && o.modifiers.is_empty()) && self.rig().is_some());
        let lost_pencil = self.tool == Tool::Pencil && !self.active().is_some_and(|o| o.grease.is_some());
        self.anim.pose &= self.armature_active();
        self.anim.bone = self.anim.bone.min(self.bone_count().saturating_sub(1));
        if (self.tool == Tool::Sculpt && !self.sculptable()) || lost_uv || lost_skin || lost_pencil {
            self.tool = Tool::Select;
            self.tab = Tab::Object;
        }
        if self.editor == Editor::Nodes && self.graph().is_none() {
            self.editor = Editor::View;
        }
    }

    /// Titik permukaan objek aktif yang disentuh.
    pub fn brush_point(&self, at: Vec2, view: Rect) -> Option<V3> {
        let (origin, dir) = self.cam.ray(at.x - view.x, at.y - view.y, view.w, view.h);
        // Weight paint mengenai bentuk yang tampil (sudah dibengkokkan tulang).
        let target = if self.tool == Tool::Weight { self.shown.get(self.selected?) } else { self.active() };
        let hit = target?.ray_hit(origin, dir)?;
        Some(origin.add(dir.mul(hit.0)))
    }

    fn dab(&self) -> Dab {
        Dab { brush: self.brush, radius: self.brush_radius, strength: self.brush_power * 0.05, invert: self.invert, mirror: self.mirror }
    }

    pub fn stroke_begin(&mut self, at: Vec2, view: Rect) -> bool {
        let Some(center) = self.brush_point(at, view) else { return false };
        self.snapshot();
        if self.tool == Tool::Weight {
            self.weight_dab(center);
        } else if matches!(self.brush, Brush::Grab | Brush::SnakeHook) {
            let (radius, mirror) = (self.brush_radius, self.mirror);
            self.grab = self.active().map(|o| (o.grab_start(center, radius, mirror), at, center));
        } else {
            self.stroke_move(at, view);
        }
        true
    }

    pub fn stroke_move(&mut self, at: Vec2, view: Rect) {
        let Some(i) = self.selected.filter(|&i| i < self.objects.len()) else { return };
        if let Some((grab, start, center)) = &self.grab {
            // Geseran layar diubah ke bidang menghadap kamera setinggi titik yang dipegang.
            let cam = self.cam;
            let depth = if cam.ortho { cam.dist } else { center.sub(cam.eye()).dot(cam.forward()) };
            let unit = depth / (view.w.min(view.h) * cam.zoom);
            let d = (at - *start) * unit;
            let moved = cam.right().mul(d.x).sub(cam.up().mul(d.y));
            self.objects[i].grab_move(grab, moved);
            // Snake Hook terus memegang permukaan di posisi barunya.
            if self.brush == Brush::SnakeHook && self.tool != Tool::Weight {
                let next = center.add(moved);
                let (radius, mirror) = (self.brush_radius, self.mirror);
                if self.dyntopo {
                    self.objects[i].dyntopo(next, radius, radius * self.detail);
                }
                self.grab = Some((self.objects[i].grab_start(next, radius, mirror), at, next));
            }
        } else {
            let Some(center) = self.brush_point(at, view) else { return };
            if self.tool == Tool::Weight {
                return self.weight_dab(center);
            }
            let dab = self.dab();
            if self.dyntopo && !matches!(dab.brush, Brush::Mask | Brush::Smooth) {
                self.objects[i].dyntopo(center, dab.radius, dab.radius * self.detail);
                if dab.mirror != [false; 3] {
                    let local = self.objects[i].xf().inverse().apply(center);
                    for axis in 0..3 {
                        if dab.mirror[axis] {
                            let mut p = local;
                            p.set(axis, -p.get(axis));
                            let other = self.objects[i].world(p);
                            self.objects[i].dyntopo(other, dab.radius, dab.radius * self.detail);
                        }
                    }
                }
            }
            self.objects[i].sculpt(center, dab);
        }
        self.dirty = true;
    }

    pub fn stroke_end(&mut self) {
        self.grab = None;
        self.stroke = None;
    }

    pub fn step(&mut self, dt: f32) {
        let mut stalled = false;
        if self.playing {
            let t = self.anim.timeline;
            let next = self.frame + dt * t.fps as f32;
            // Menunggu bila simulasi belum selesai dihitung.
            let waiting = self.sim_ready().is_some_and(|ready| next.round() as u32 > ready && next <= t.end as f32);
            stalled = waiting;
            if !waiting {
                self.set_frame(if next > t.end as f32 { t.start as f32 } else { next });
            }
        }
        self.sim_sync(0.03);
        self.audio_sync(stalled, dt);
        self.follow_cameras();
        self.onion_sync();
    }

    // ---------- Tombol panel ----------

    /// Menjalankan operasi mesh; `f` mengembalikan false bila tidak bisa dipakai.
    fn mesh_op(&mut self, fail: &str, f: impl FnOnce(&mut Object, &mut Elements) -> bool) {
        let Some(i) = self.selected.filter(|_| self.edit) else {
            self.message = "Masuk Mode Edit dulu".into();
            return;
        };
        let mut copy = self.objects[i].clone();
        if f(&mut copy, &mut self.elements) {
            self.snapshot();
            self.objects[i] = copy;
        } else {
            self.message = fail.into();
        }
    }

    fn multires(&mut self, act: Act) {
        let Some(i) = self.selected.filter(|&i| self.objects[i].is_mesh()) else { return };
        if act == Act::MultiresStep(0) {
            return;
        }
        self.snapshot();
        let level = self.objects[i].multires.as_ref().map_or(0, |m| m.level() as i32);
        let result = match act {
            Act::MultiresAdd => self.objects[i].multires_add(),
            Act::MultiresStep(k) => self.objects[i].multires_level((level + k).max(0) as usize),
            Act::MultiresDelete => self.objects[i].multires_delete_higher(),
            _ => {
                self.objects[i].multires = None;
                Ok(())
            }
        };
        self.deselect();
        self.message = match (result, &self.objects[i].multires) {
            (Err(e), _) => e.into(),
            (Ok(()), Some(m)) => format!("Multires level {} dari {}: {} muka", m.level(), m.top(), self.objects[i].faces.len()),
            (Ok(()), None) => "Multires diterapkan ke mesh".into(),
        };
    }

    pub fn act(&mut self, act: Act, view: Rect) {
        if let Act::Anim(a) = act {
            return self.anim_act(a, view);
        }
        let Some(i) = self.selected.filter(|&i| i < self.objects.len()) else {
            match act {
                Act::Import(f) => self.pick_file(Pick::Model(f)),
                Act::ToggleFx(k) => self.toggle_effect(k),
                Act::StepFx(k, step) => self.step_effect(k, step),
                Act::SolidSky(solid) => (self.backdrop.solid, self.dirty) = (solid, true),
                Act::SkyColor(c) => (self.backdrop.solid, self.backdrop.color, self.dirty) = (true, c, true),
                Act::Floor => (self.backdrop.floor, self.dirty) = (!self.backdrop.floor, true),
            Act::Volume(on) => self.set_volume(on),
                Act::StepWorld(k, step) => self.set_world(k, self.world_value(k) + step),
                Act::PlaySim => self.play_simulation(),
                Act::StopSim => self.stop_simulation(),
                Act::Render => self.start_render(view),
                Act::SavePng => self.save_render(),
                Act::RenderSize => self.cycle_render_size(),
                Act::CursorOrigin => self.cursor = V3::ZERO,
                Act::Brush(brush) => self.brush = brush,
                Act::CycleSnap | Act::Proportional | Act::CyclePivot => self.settings(act),
                Act::Pad(f) => self.open_pad(f),
                _ => self.message = "Pilih objek dulu".into(),
            }
            return;
        };
        match act {
            Act::Pad(field) => self.open_pad(field),
            Act::Nudge(group, axis, step) => {
                self.snapshot();
                for &j in &self.picked {
                    let o = &mut self.objects[j];
                    let v = match group {
                        0 => &mut o.pos,
                        1 => &mut o.rot,
                        _ => &mut o.scale,
                    };
                    let mut c = v.get(axis) + step;
                    if group == 2 {
                        c = c.max(0.1);
                    }
                    v.set(axis, c);
                }
            }
            Act::Color(n) => {
                self.snapshot();
                for &j in &self.picked {
                    self.objects[j].material.rgb = palette(n);
                }
            }
            Act::StepMaterial(k, step) => {
                self.snapshot();
                self.set_material(k, |v| ((v + step) * 100.0).round() / 100.0);
            }
            Act::Shade => {
                self.snapshot();
                let next = match self.objects[i].shading {
                    Shading::Flat => Shading::Smooth,
                    Shading::Smooth => Shading::Auto,
                    Shading::Auto => Shading::Flat,
                };
                for &j in &self.picked {
                    self.objects[j].shading = next;
                }
            }
            Act::LightType => {
                self.snapshot();
                if let Some(l) = &mut self.objects[i].light {
                    // Urutan: titik, spot, area, matahari.
                    let next = match (l.sun, l.spot > 0.0, l.size > 0.0) {
                        (true, ..) => Light { sun: false, power: 5.0, spot: 0.0, size: 0.0 },
                        (_, true, _) => Light { sun: false, power: l.power, spot: 0.0, size: 2.0 },
                        (_, _, true) => Light { sun: true, power: 1.0, spot: 0.0, size: 0.0 },
                        _ => Light { sun: false, power: l.power.max(5.0), spot: 45.0, size: 0.0 },
                    };
                    *l = next;
                }
            }
            Act::MoveModifier(m) => {
                if m > 0 && m < self.objects[i].modifiers.len() {
                    self.snapshot();
                    self.objects[i].modifiers.swap(m, m - 1);
                }
            }
            Act::StepLight(k, d) => {
                self.snapshot();
                if let Some(l) = &mut self.objects[i].light {
                    if k == 0 {
                        l.spot = (l.spot + d).clamp(5.0, 170.0);
                    } else {
                        l.size = (l.size + d).clamp(0.25, 20.0);
                    }
                }
            }
            Act::StepPower(k) => {
                self.snapshot();
                if let Some(l) = &mut self.objects[i].light {
                    l.power *= k;
                }
            }
            Act::LookThrough => {
                let o = &self.objects[i];
                if self.view_camera == Some(o.id) {
                    self.leave_camera();
                } else if o.camera.is_some() {
                    self.view_camera = Some(o.id);
                    self.edit = false;
                }
            }
            Act::CameraFromView => {
                if self.objects[i].camera.is_some() {
                    self.snapshot();
                    let view = self.cam;
                    aim_camera(&mut self.objects[i], &view);
                    self.message = "Kamera dipindah ke pandangan ini".into();
                }
            }
            Act::Duplicate => {
                self.snapshot();
                let first = self.objects.len();
                let mut active = first;
                for j in self.picked.clone() {
                    let mut copy = self.objects[j].clone();
                    copy.name = format!("{} salin", copy.name);
                    copy.pos = copy.pos.add(v3(0.6, 0.0, 0.6));
                    let k = push_object(&mut self.objects, copy);
                    if j == i {
                        active = k;
                    }
                }
                self.picked = (first..self.objects.len()).collect();
                self.selected = Some(active);
                self.deselect();
            }
            Act::Remove => {
                self.snapshot();
                remove_objects(&mut self.objects, &self.picked);
                self.select_only(None);
            }
            Act::Mode(mode) => {
                self.mode = mode;
                self.deselect();
            }
            Act::Extrude if self.armature_active() => self.anim_act(AnimAct::ExtrudeBone, view),
            Act::Extrude => self.mesh_op("Pilih muka dulu (mode Muka)", |o, e| {
                o.extrude_faces(&e.faces, 0.5);
                !e.faces.is_empty()
            }),
            Act::Inset => self.mesh_op("Pilih muka dulu (mode Muka)", |o, e| {
                for &f in &e.faces {
                    o.inset(f, 0.3);
                }
                !e.faces.is_empty()
            }),
            Act::LoopCut => self.mesh_op("Pilih satu sisi pada muka segiempat", |o, e| {
                let Some(&edge) = e.edges.iter().next() else { return false };
                let new = o.loop_cut(edge);
                let done = !new.is_empty();
                if done {
                    e.clear();
                    e.edges = new;
                }
                done
            }),
            Act::Bevel => {
                let width = self.bevel_width;
                self.mesh_op("Pilih sisi yang diapit dua muka (mode Sisi)", |o, e| {
                    let done = o.bevel(&e.edges, width);
                    if done {
                        e.clear();
                    }
                    done
                });
            }
            Act::Merge => self.mesh_op("Pilih minimal dua titik", |o, e| {
                let done = o.merge(&e.moved_verts(o));
                if done {
                    e.clear();
                }
                done
            }),
            Act::Weld => self.mesh_op("Tidak ada titik yang berdempetan", |o, e| {
                e.clear();
                o.weld(0.05) > 0
            }),
            Act::Fill => self.mesh_op("Pilih minimal tiga titik yang belum jadi muka", |o, e| o.fill(e)),
            Act::Bridge => self.mesh_op("Pilih dua muka, atau dua lingkaran sisi sama banyak", |o, e| {
                let done = o.bridge(e);
                if done {
                    e.clear();
                }
                done
            }),
            Act::Separate => {
                let mut part = None;
                self.mesh_op("Pilih sebagian muka dulu", |o, e| {
                    part = o.separate(&e.faces);
                    if part.is_some() {
                        e.clear();
                    }
                    part.is_some()
                });
                if let Some(part) = part {
                    push_object(&mut self.objects, part);
                    self.message = "Dipisah menjadi objek baru".into();
                }
            }
            Act::Join => self.join(i),
            Act::DeleteElements => self.mesh_op("Belum ada yang dipilih", |o, e| {
                let any = !e.moved_verts(o).is_empty();
                o.delete(e);
                e.clear();
                any
            }),
            Act::Subdivide => {
                if self.objects[i].curve.is_none() && self.objects[i].text.is_none() {
                    self.snapshot();
                    self.objects[i].subdivide();
                    self.deselect();
                }
            }
            Act::AddPoint => {
                self.snapshot();
                let from = self.elements.verts.iter().next_back().copied();
                let o = &mut self.objects[i];
                let n = o.verts.len();
                // Sisipkan setelah titik terpilih, atau sambung di ujung.
                let at = from.map_or(n, |k| k + 1).min(n);
                let p = match (at.checked_sub(1).and_then(|k| o.verts.get(k)), o.verts.get(at)) {
                    (Some(&a), Some(&b)) => a.add(b).mul(0.5),
                    (Some(&a), None) => a.add(v3(1.0, 0.0, 0.0)),
                    (None, _) => V3::ZERO,
                };
                o.verts.insert(at, p);
                self.deselect();
                self.elements.verts.insert(at);
            }
            Act::CurveClosed | Act::CurveSmooth => {
                self.snapshot();
                if let Some(c) = &mut self.objects[i].curve {
                    if act == Act::CurveClosed {
                        c.closed = !c.closed;
                    } else {
                        c.res = if c.res >= 16 { 2 } else { c.res * 2 };
                    }
                }
            }
            Act::ToMesh => {
                self.snapshot();
                let mesh = generated(&self.objects[i]);
                let o = &mut self.objects[i];
                (o.verts, o.faces, o.curve, o.text) = (mesh.verts, mesh.faces, None, None);
                self.deselect();
            }
            Act::AddModifier(kind) => self.add_modifier(i, kind),
            Act::RemoveModifier(m) => {
                if m < self.objects[i].modifiers.len() {
                    self.snapshot();
                    self.objects[i].modifiers.remove(m);
                }
            }
            Act::ApplyModifier(m) => {
                if m < self.objects[i].modifiers.len() {
                    self.snapshot();
                    let mut temp = self.objects.clone();
                    temp[i].modifiers.truncate(m + 1);
                    let mesh = evaluate(&temp, i);
                    let o = &mut self.objects[i];
                    (o.verts, o.faces, o.curve, o.text) = (mesh.verts, mesh.faces, None, None);
                    o.modifiers.drain(..=m);
                    self.deselect();
                }
            }
            Act::CycleModifier(m) => self.change_modifier(i, m, 0),
            Act::StepModifier(m, step) => self.change_modifier(i, m, step),
            Act::StepScatter(m, k, dir) => {
                if let Some(&Modifier::Scatter { count, radius, size, vary, .. }) = self.objects[i].modifiers.get(m) {
                    self.snapshot();
                    let value = [count as f32, radius, size, vary][k] + dir as f32 * [5.0, 0.5, 0.05, 0.1][k];
                    set_scatter(&mut self.objects[i].modifiers[m], k, (value * 100.0).round() / 100.0);
                }
            }
            Act::CycleSnap | Act::Proportional | Act::CyclePivot => self.settings(act),
            Act::CursorOrigin => self.cursor = V3::ZERO,
            Act::CursorToSelection => {
                let o = &self.objects[i];
                let chosen = self.chosen_verts();
                self.cursor = if self.edit && !chosen.is_empty() {
                    median(chosen.into_iter().map(|k| o.world(o.verts[k])))
                } else {
                    median(self.picked.iter().map(|&j| self.objects[j].xf().t))
                };
            }
            Act::SelectionToCursor => {
                let target = self.cursor;
                if let Some(drag) = self.new_drag(Vec2::ZERO) {
                    let from = if self.edit {
                        let o = &self.objects[i];
                        median(self.chosen_verts().into_iter().map(|k| o.world(o.verts[k])))
                    } else {
                        median(self.picked.iter().map(|&j| self.objects[j].xf().t))
                    };
                    self.snapshot();
                    self.apply_op(&drag, Op::Move(target.sub(from)));
                }
            }
            Act::OriginToGeometry | Act::OriginToCursor => {
                self.snapshot();
                for j in self.picked.clone() {
                    if !self.objects[j].is_mesh() {
                        continue;
                    }
                    let o = &self.shown[j];
                    let target = if act == Act::OriginToCursor { self.cursor } else { median(o.verts.iter().map(|&p| o.world(p))) };
                    set_origin(&mut self.objects, j, target);
                }
            }
            Act::Parent => {
                if self.picked.len() < 2 {
                    self.message = "Multi: pilih anak, lalu ketuk induk terakhir".into();
                    return;
                }
                self.snapshot();
                let mut n = 0;
                for j in self.picked.clone() {
                    if j != i && set_parent(&mut self.objects, j, i) {
                        n += 1;
                    }
                }
                self.message = format!("{n} objek jadi anak {}", self.objects[i].name);
            }
            Act::Unparent => {
                self.snapshot();
                for &j in &self.picked {
                    clear_parent(&mut self.objects, j);
                }
            }
            Act::StepHsv(k, step) => {
                self.snapshot();
                let mut hsv = self.hsv();
                hsv[k] += step;
                self.set_hsv(hsv);
            }
            Act::Unwrap(kind) => self.unwrap(kind),
            Act::MarkSeam(mark) => {
                if !self.edit || self.elements.edges.is_empty() {
                    self.message = "Mode Edit: pilih sisi (edge) dulu".into();
                    return;
                }
                self.snapshot();
                for &e in &self.elements.edges {
                    if mark {
                        self.objects[i].seams.insert(e);
                    } else {
                        self.objects[i].seams.remove(&e);
                    }
                }
                self.message = if mark { "Seam ditandai" } else { "Seam dihapus" }.into();
            }
            Act::FillTexture => self.fill_texture(),
            Act::NewTexture(grid) => self.new_texture(grid),
            Act::ImportTexture => self.pick_file(Pick::Texture),
            Act::ExportTexture => self.export_texture(),
            Act::RemoveTexture => {
                self.snapshot();
                self.objects[i].texture = None;
            }
            Act::OpenNodes => self.open_nodes(),
            Act::DeleteNode => self.delete_node(),
            Act::NodeOp(back) => {
                self.snapshot();
                let k = self.node_selected;
                if let Some(n) = self.graph_mut().and_then(|g| g.nodes.get_mut(k?)) {
                    let count = n.kind.ops().len().max(1) as u8;
                    n.op = (n.op + if back { count - 1 } else { 1 }) % count;
                    // Efek berbeda punya angka bawaan berbeda.
                    if n.kind == NodeKind::GeoEffect {
                        let knob = |i: usize| MOD_EFFECTS[n.op as usize].knobs.get(i).map_or(0.0, |k| k.1);
                        (n.value, n.value2) = (knob(0), knob(1));
                    }
                }
            }
            Act::NodeSecond(second) => self.node_second = second,
            Act::StepNode(which, step) => {
                self.snapshot();
                let k = self.node_selected;
                if let Some(n) = self.graph_mut().and_then(|g| g.nodes.get_mut(k?)) {
                    let v = node_value(n, which);
                    *v = ((*v + step) * 100.0).round() / 100.0;
                }
            }
            Act::RemoveNodes => {
                self.snapshot();
                self.objects[i].nodes = None;
                self.editor = Editor::View;
            }
            Act::StepPaintRadius(k) => self.paint_radius = (self.paint_radius * k).clamp(0.02, 2.0),
            Act::StepPaintStrength(k) => self.paint_strength = ((self.paint_strength + k) * 100.0).round().clamp(5.0, 100.0) / 100.0,
            Act::SavePng => self.save_render(),
            Act::RenderSize => self.cycle_render_size(),
            Act::Brush(brush) => self.brush = brush,
            Act::Invert => self.invert = !self.invert,
            Act::Dyntopo => self.dyntopo = !self.dyntopo,
            Act::FieldKind => {
                self.snapshot();
                self.objects[i].field = (self.objects[i].field + 1) % 4;
            }
            Act::MultiresAdd | Act::MultiresStep(_) | Act::MultiresDelete | Act::MultiresApply => self.multires(act),
            Act::StepDetail(k) => self.detail = (self.detail * k).clamp(0.1, 0.8),
            Act::Symmetry(axis) => self.mirror[axis] = !self.mirror[axis],
            Act::StepRadius(k) => self.brush_radius = (self.brush_radius * k).clamp(0.05, 3.0),
            Act::StepStrength(k) => self.brush_power = ((self.brush_power + k) * 100.0).round().clamp(5.0, 100.0) / 100.0,
            Act::StepVoxel(k) => self.voxel = (self.voxel as i32 + k).clamp(12, 64) as usize,
            Act::MaskClear => {
                self.snapshot();
                self.objects[i].mask.clear();
            }
            Act::MaskInvert => {
                self.snapshot();
                self.objects[i].mask_invert();
            }
            Act::Remesh => {
                if !self.sculptable() {
                    self.message = "Remesh hanya untuk mesh".into();
                    return;
                }
                let mut copy = self.objects[i].clone();
                match copy.remesh(self.voxel) {
                    Ok(faces) => {
                        self.snapshot();
                        self.objects[i] = copy;
                        self.deselect();
                        self.message = format!("Remesh: {faces} muka");
                    }
                    Err(why) => self.message = why.into(),
                }
            }
            Act::Lift => {
                self.snapshot();
                for &j in &self.picked {
                    self.objects[j].pos.y += 2.0;
                }
            }
            Act::PhysKind(kind) => self.set_physics(kind),
            Act::AddFoam => self.add_foam(),
            Act::StepPhys(k, dir) => {
                let phys = self.objects[i].phys;
                if let Some(param) = phys.kind.params().get(k) {
                    self.snapshot();
                    self.set_param(k, ((phys.p[k] + dir as f32 * param.4) * 100.0).round() / 100.0);
                }
            }
            Act::PlaySim => self.play_simulation(),
            Act::StopSim => self.stop_simulation(),
            Act::OpenGeometry => self.open_geometry(),
            Act::RemoveGeometry => self.remove_geometry(),
            Act::GreaseFrame(copy) => self.grease_frame(copy),
            Act::StepLine(k) => self.line_radius = (self.line_radius * k).clamp(0.005, 0.5),
            Act::ToggleFx(k) => self.toggle_effect(k),
            Act::StepFx(k, step) => self.step_effect(k, step),
            Act::SolidSky(solid) => (self.backdrop.solid, self.dirty) = (solid, true),
            Act::SkyColor(c) => (self.backdrop.solid, self.backdrop.color, self.dirty) = (true, c, true),
            Act::Floor => (self.backdrop.floor, self.dirty) = (!self.backdrop.floor, true),
            Act::Volume(on) => self.set_volume(on),
            Act::StepWorld(k, step) => self.set_world(k, self.world_value(k) + step),
            Act::Render => self.start_render(view),
            Act::Export(f) => self.export(f),
            Act::Import(f) => self.pick_file(Pick::Model(f)),
            Act::Anim(_) => {}
        }
    }

    fn settings(&mut self, act: Act) {
        match act {
            Act::CycleSnap => {
                self.snap = match self.snap {
                    Snap::Off => Snap::Grid,
                    Snap::Grid => Snap::Vertex,
                    Snap::Vertex => Snap::Off,
                }
            }
            Act::Proportional => self.proportional = !self.proportional,
            _ => {
                self.pivot = match self.pivot {
                    Pivot::Median => Pivot::Individual,
                    Pivot::Individual => Pivot::Cursor,
                    Pivot::Cursor => Pivot::Median,
                }
            }
        }
    }

    fn join(&mut self, i: usize) {
        let others: BTreeSet<usize> = self.picked.iter().copied().filter(|&j| j != i && self.objects[j].is_mesh()).collect();
        if others.is_empty() || !self.objects[i].is_mesh() || self.objects[i].curve.is_some() || self.objects[i].text.is_some() {
            self.message = "Multi: pilih mesh lain, lalu mesh tujuan terakhir".into();
            return;
        }
        self.snapshot();
        self.edit = false;
        let id = self.objects[i].id;
        for &j in &others {
            let part = generated(&self.objects[j]);
            self.objects[i].absorb(&part);
        }
        remove_objects(&mut self.objects, &others);
        let now = self.objects.iter().position(|o| o.id == id);
        self.select_only(now);
        self.message = "Objek digabung".into();
    }

    fn add_modifier(&mut self, i: usize, kind: usize) {
        if !self.objects[i].is_mesh() {
            return;
        }
        let m = match kind {
            0 => Modifier::Mirror { axis: 0 },
            1 => Modifier::Array { count: 3, offset: v3(2.5, 0.0, 0.0) },
            2 => Modifier::Subsurf { level: 1 },
            3 => Modifier::Solidify { thickness: 0.2 },
            k if k >= 6 => Modifier::effect(k - 6),
            5 => Modifier::Scatter { count: 40, radius: 4.0, size: 0.25, vary: 0.6, seed: 1, flat: false },
            _ => {
                let usable = |j: &usize| *j != i && self.objects[*j].is_mesh();
                let other = self.picked.iter().copied().find(usable).or_else(|| (0..self.objects.len()).find(usable));
                let Some(j) = other else {
                    self.message = "Boolean butuh objek kedua".into();
                    return;
                };
                self.snapshot();
                self.objects[j].visible = false;
                let target = self.objects[j].id;
                self.objects[i].modifiers.push(Modifier::Boolean { op: 0, target });
                self.message = format!("{} disembunyikan (pemotong)", self.objects[j].name);
                self.picked = BTreeSet::from([i]);
                return;
            }
        };
        self.snapshot();
        self.objects[i].modifiers.push(m);
    }

    /// `step` 0 = putar pilihan (sumbu/operasi/target), selain itu ubah jumlah.
    fn change_modifier(&mut self, i: usize, m: usize, step: i32) {
        let ids: Vec<u32> = self.objects.iter().enumerate().filter(|&(j, o)| j != i && o.is_mesh()).map(|(_, o)| o.id).collect();
        if m >= self.objects[i].modifiers.len() {
            return;
        }
        self.snapshot();
        let add = |v: usize, max: usize| (v as i32 + step).clamp(1, max as i32) as usize;
        if let Modifier::Fx { kind, a, b } = self.objects[i].modifiers[m] {
            // step: +-1 angka pertama, +-2 angka kedua.
            let k = (step.unsigned_abs() as usize).saturating_sub(1).min(1);
            if let Some(knob) = MOD_EFFECTS[kind].knobs.get(k) {
                let value = [a, b][k] + knob.2 * step.signum() as f32;
                self.objects[i].modifiers[m].set_knob(k, value);
            }
            return;
        }
        match &mut self.objects[i].modifiers[m] {
            Modifier::Mirror { axis } => *axis = (*axis + 1) % 3,
            Modifier::Array { count, .. } => *count = add(*count, 50),
            Modifier::Subsurf { level } => *level = add(*level, 3),
            Modifier::Solidify { thickness } => *thickness += 0.05 * step as f32,
            // step 0 = ganti bentuk, selain itu acak ulang.
            Modifier::Scatter { flat, seed, .. } => {
                if step == 0 {
                    *flat = !*flat;
                } else {
                    *seed = (*seed + 1) % 10000;
                }
            }
            Modifier::Fx { .. } => {}
            Modifier::Boolean { op, target } => {
                if step == 0 {
                    *op = (*op + 1) % 3;
                } else if !ids.is_empty() {
                    let k = ids.iter().position(|x| x == target).map_or(0, |k| (k + 1) % ids.len());
                    *target = ids[k];
                }
            }
        }
    }

    fn cycle_render_size(&mut self) {
        self.render_width = match self.render_width {
            480 => 960,
            960 => 1440,
            _ => 480,
        };
    }

    fn start_render(&mut self, view: Rect) {
        let width = self.render_width;
        let height = (width as f32 * view.h / view.w) as usize;
        // Kamera aktif (atau kamera pertama) dipakai bila ada; kalau tidak, pandangan ini.
        let camera = self.shot_camera(self.frame.round() as u32);
        let from = camera.map_or(self.cam, camera_view);
        if let Some(c) = camera {
            self.message = format!("Render dari {}", c.name);
        }
        let mut tracer = Tracer::new(&self.shown, from, width, height.max(1));
        tracer.backdrop = self.backdrop;
        self.render = Some((tracer, None));
    }

    fn step_effect(&mut self, k: usize, dir: i32) {
        if let Some(e) = self.comp.get(k) {
            let step = EFFECTS[e.kind].5;
            self.set_effect(k, e.amount + dir as f32 * step);
        }
    }
}

fn set_scatter(m: &mut Modifier, k: usize, value: f32) {
    if let Modifier::Scatter { count, radius, size, vary, .. } = m {
        match k {
            0 => *count = (value.round() as usize).clamp(1, 500),
            1 => *radius = value.clamp(0.1, 50.0),
            2 => *size = value.clamp(0.02, 3.0),
            _ => *vary = value.clamp(0.0, 1.0),
        }
    }
}
