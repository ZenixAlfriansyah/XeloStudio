//! Node material: graf kecil yang menghasilkan warna, metallic, roughness, alpha.

use super::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum NodeKind {
    /// Selalu node nomor 0: tujuan akhir.
    Principled,
    Rgb,
    Value,
    Image,
    Checker,
    Noise,
    Mix,
    Math,
    /// Selalu node nomor 0 pada graf geometri.
    GeoOutput,
    GeoInput,
    GeoShape,
    GeoMove,
    GeoScale,
    GeoSubdivide,
    GeoExtrude,
    GeoNoise,
    GeoTwist,
    GeoInstance,
    GeoJoin,
    /// Gradient Texture bola: 1 di tengah objek, 0 di tepi.
    Gradient,
    ColorRamp,
    Voronoi,
    Wave,
    Brick,
    Invert,
    BrightContrast,
    GeoRotate,
    GeoMirror,
    GeoArray,
    GeoSolidify,
    GeoSmooth,
    GeoScatter,
    GeoDelete,
    Coordinate,
    Mapping,
    MapRange,
    Clamp,
    HueSat,
    Gamma,
    ToGray,
    Separate,
    Combine,
    WhiteNoise,
    Fractal,
    GeoEffect,
    GeoElements,
    GeoDual,
    GeoMerge,
    GeoBounds,
    GeoRandomInstance,
    VectorMath,
    Magic,
    Hexagon,
    Distort,
    Posterize,
    Blackbody,
    GeoBoolean,
    GeoHull,
    GeoFlip,
    GeoInset,
    GeoSeparate,
    GeoRadial,
    GeoGrid,
    GeoPolygon,
    GeoFaceInstance,
    GeoSimple,
    GeoFill,
}

pub const NODE_KINDS: [NodeKind; 67] = [
    NodeKind::Principled, NodeKind::Rgb, NodeKind::Value, NodeKind::Image, NodeKind::Checker, NodeKind::Noise, NodeKind::Mix, NodeKind::Math,
    NodeKind::GeoOutput, NodeKind::GeoInput, NodeKind::GeoShape, NodeKind::GeoMove, NodeKind::GeoScale, NodeKind::GeoSubdivide,
    NodeKind::GeoExtrude, NodeKind::GeoNoise, NodeKind::GeoTwist, NodeKind::GeoInstance, NodeKind::GeoJoin, NodeKind::Gradient,
    NodeKind::ColorRamp, NodeKind::Voronoi, NodeKind::Wave, NodeKind::Brick, NodeKind::Invert, NodeKind::BrightContrast,
    NodeKind::GeoRotate, NodeKind::GeoMirror, NodeKind::GeoArray, NodeKind::GeoSolidify, NodeKind::GeoSmooth, NodeKind::GeoScatter, NodeKind::GeoDelete,
    NodeKind::Coordinate, NodeKind::Mapping, NodeKind::MapRange, NodeKind::Clamp, NodeKind::HueSat, NodeKind::Gamma, NodeKind::ToGray, NodeKind::Separate,
    NodeKind::Combine, NodeKind::WhiteNoise, NodeKind::Fractal,
    NodeKind::GeoEffect, NodeKind::GeoElements, NodeKind::GeoDual, NodeKind::GeoMerge, NodeKind::GeoBounds, NodeKind::GeoRandomInstance,
    NodeKind::VectorMath, NodeKind::Magic, NodeKind::Hexagon, NodeKind::Distort, NodeKind::Posterize, NodeKind::Blackbody, NodeKind::GeoBoolean, NodeKind::GeoHull, NodeKind::GeoFlip, NodeKind::GeoInset, NodeKind::GeoSeparate, NodeKind::GeoRadial, NodeKind::GeoGrid, NodeKind::GeoPolygon, NodeKind::GeoFaceInstance, NodeKind::GeoSimple, NodeKind::GeoFill,
];
/// Node yang bisa ditambahkan pada masing-masing editor.
pub const MATERIAL_NODES: [usize; 31] = [1, 2, 3, 4, 5, 6, 7, 19, 20, 21, 22, 23, 24, 25, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 50, 51, 52, 53, 54, 55];
pub const GEOMETRY_NODES: [usize; 34] = [9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 26, 27, 28, 29, 30, 31, 32, 44, 45, 46, 47, 48, 49, 56, 57, 58, 59, 60, 61, 62, 63, 64, 65, 66];

/// Kelompok menu tambah node, seperti menu Add di Blender.
pub const MATERIAL_GROUPS: [&str; 5] = ["Input", "Tekstur", "Warna", "Vektor", "Hitung"];
pub const GEOMETRY_GROUPS: [&str; 4] = ["Primitif", "Ubah", "Mesh", "Instance"];

impl NodeKind {
    /// Nomor kelompok di `MATERIAL_GROUPS` / `GEOMETRY_GROUPS`.
    pub fn group(self) -> usize {
        use NodeKind::*;
        match self {
            Principled | Rgb | Value | Coordinate => 0,
            Image | Checker | Noise | Gradient | Voronoi | Wave | Brick | WhiteNoise | Fractal | Magic | Hexagon => 1,
            Mix | ColorRamp | Invert | BrightContrast | HueSat | Gamma | ToGray | Posterize | Blackbody => 2,
            Mapping | Separate | Combine | VectorMath | Distort => 3,
            Math | MapRange | Clamp => 4,
            GeoOutput | GeoInput | GeoShape | GeoGrid | GeoPolygon => 0,
            GeoMove | GeoScale | GeoRotate | GeoTwist | GeoNoise | GeoSmooth | GeoMirror => 1,
            GeoInstance | GeoScatter | GeoArray | GeoRadial | GeoRandomInstance | GeoFaceInstance => 3,
            GeoSubdivide | GeoExtrude | GeoJoin | GeoSolidify | GeoDelete | GeoEffect | GeoElements | GeoDual | GeoMerge | GeoBounds | GeoBoolean | GeoHull | GeoFlip | GeoInset | GeoSeparate
            | GeoSimple | GeoFill => 2,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            NodeKind::Principled => "Principled BSDF",
            NodeKind::Rgb => "RGB",
            NodeKind::Value => "Value",
            NodeKind::Image => "Image Texture",
            NodeKind::Checker => "Checker",
            NodeKind::Noise => "Noise",
            NodeKind::Mix => "Mix",
            NodeKind::Math => "Math",
            NodeKind::GeoOutput => "Group Output",
            NodeKind::GeoInput => "Mesh Asli",
            NodeKind::GeoShape => "Bentuk",
            NodeKind::GeoMove => "Geser",
            NodeKind::GeoScale => "Skala",
            NodeKind::GeoSubdivide => "Subdivide",
            NodeKind::GeoExtrude => "Extrude",
            NodeKind::GeoNoise => "Acak",
            NodeKind::GeoTwist => "Pelintir",
            NodeKind::GeoInstance => "Instance",
            NodeKind::GeoJoin => "Gabung",
            NodeKind::Gradient => "Gradient",
            NodeKind::ColorRamp => "ColorRamp",
            NodeKind::Voronoi => "Voronoi",
            NodeKind::Wave => "Wave",
            NodeKind::Brick => "Brick",
            NodeKind::Invert => "Invert",
            NodeKind::BrightContrast => "Bright/Contrast",
            NodeKind::GeoRotate => "Putar",
            NodeKind::GeoMirror => "Mirror",
            NodeKind::GeoArray => "Array",
            NodeKind::GeoSolidify => "Solidify",
            NodeKind::GeoSmooth => "Haluskan",
            NodeKind::GeoScatter => "Sebar Titik",
            NodeKind::GeoDelete => "Hapus Acak",
            NodeKind::Coordinate => "Koordinat",
            NodeKind::Mapping => "Mapping",
            NodeKind::MapRange => "Map Range",
            NodeKind::Clamp => "Clamp",
            NodeKind::HueSat => "Hue/Sat",
            NodeKind::Gamma => "Gamma",
            NodeKind::ToGray => "RGB to BW",
            NodeKind::Separate => "Pisah XYZ",
            NodeKind::Combine => "Gabung XYZ",
            NodeKind::WhiteNoise => "White Noise",
            NodeKind::Fractal => "Fraktal",
            NodeKind::GeoEffect => "Efek Mesh",
            NodeKind::GeoElements => "Skala Muka",
            NodeKind::GeoDual => "Dual Mesh",
            NodeKind::GeoMerge => "Gabung Titik",
            NodeKind::GeoBounds => "Kotak Batas",
            NodeKind::GeoRandomInstance => "Instance Acak",
            NodeKind::VectorMath => "Vector Math",
            NodeKind::Magic => "Magic",
            NodeKind::Hexagon => "Sarang Lebah",
            NodeKind::Distort => "Distorsi",
            NodeKind::Posterize => "Posterize",
            NodeKind::Blackbody => "Blackbody",
            NodeKind::GeoBoolean => "Mesh Boolean",
            NodeKind::GeoHull => "Convex Hull",
            NodeKind::GeoFlip => "Balik Muka",
            NodeKind::GeoInset => "Inset Muka",
            NodeKind::GeoSeparate => "Potong Bidang",
            NodeKind::GeoRadial => "Array Lingkar",
            NodeKind::GeoGrid => "Grid",
            NodeKind::GeoPolygon => "Lingkaran",
            NodeKind::GeoFaceInstance => "Instance di Muka",
            NodeKind::GeoSimple => "Bagi Datar",
            NodeKind::GeoFill => "Tutup Lubang",
        }
    }

    /// Pilihan yang diputar lewat tombol mode (Node::op).
    pub fn ops(self) -> &'static [&'static str] {
        match self {
            NodeKind::Math => &["Tambah", "Kali", "Kurang", "Bagi", "Pangkat", "Min", "Maks", "Sinus", "Cosinus", "Tangen", "Mutlak", "Akar", "Floor", "Ceil", "Pecahan", "Modulo", "Bulatkan", "Lebih kecil", "Lebih besar", "Tanda", "Eksponen", "Logaritma", "Arctan2", "Ping-Pong", "Snap"],
            // Nomor 1 = Mix, agar berkas lama tetap sama.
            NodeKind::Mix => &["Add", "Mix", "Subtract", "Multiply", "Screen", "Overlay", "Darken", "Lighten", "Difference", "Dodge", "Burn", "Soft Light", "Linear Light", "Divide", "Exclusion"],
            NodeKind::VectorMath => &["Tambah", "Kurang", "Kali", "Bagi", "Cross", "Dot", "Panjang", "Jarak", "Normalize", "Skala", "Reflect", "Mutlak", "Min", "Maks", "Floor", "Pecahan", "Sinus", "Cosinus", "Snap", "Modulo"],
            NodeKind::GeoBoolean => &["Union", "Difference", "Intersect"],
            NodeKind::GeoSeparate => &["Buang X+", "Buang X-", "Buang Y+", "Buang Y-", "Buang Z+", "Buang Z-"],
            NodeKind::ColorRamp => &["Linear", "Constant"],
            NodeKind::Voronoi => &["Jarak", "Warna sel"],
            NodeKind::Wave => &["Bands", "Rings"],
            NodeKind::GeoShape => &["Kubus", "Bola", "Silinder", "Kerucut", "Donat", "Bidang"],
            NodeKind::GeoMirror => &["Sumbu X", "Sumbu Y", "Sumbu Z"],
            NodeKind::Coordinate => &["Posisi", "UV"],
            NodeKind::Mapping => &["Putar Y", "Putar X", "Putar Z"],
            NodeKind::Separate => &["X / Merah", "Y / Hijau", "Z / Biru"],
            // Urutannya sama dengan MOD_EFFECTS.
            NodeKind::GeoEffect => &["Bevel", "Smooth", "Displace", "Cast", "Twist", "Bend", "Taper", "Stretch", "Wave", "Decimate", "Triangulate", "Wireframe"],
            _ => &[],
        }
    }

    /// Masukan node 0 saat objek berupa volume (Principled Volume).
    pub const VOLUME_INPUTS: [&'static str; 4] = ["Color", "Density", "Anisotropy", "Emission"];

    pub fn inputs(self) -> &'static [&'static str] {
        match self {
            NodeKind::Principled => &["Base Color", "Metallic", "Roughness", "Alpha", "Emission"],
            NodeKind::Checker => &["Color 1", "Color 2", "Vector"],
            NodeKind::Image | NodeKind::Noise | NodeKind::Voronoi | NodeKind::Wave | NodeKind::Gradient | NodeKind::Mapping | NodeKind::WhiteNoise | NodeKind::Fractal | NodeKind::Separate => &["Vector"],
            NodeKind::MapRange | NodeKind::Clamp => &["Value"],
            NodeKind::HueSat | NodeKind::Gamma | NodeKind::ToGray | NodeKind::Posterize => &["Color"],
            NodeKind::VectorMath => &["A", "B"],
            NodeKind::Magic | NodeKind::Hexagon | NodeKind::Distort => &["Vector"],
            NodeKind::GeoBoolean => &["A", "B"],
            NodeKind::GeoFaceInstance => &["Muka", "Bentuk"],
            NodeKind::GeoHull | NodeKind::GeoFlip | NodeKind::GeoInset | NodeKind::GeoSeparate | NodeKind::GeoRadial | NodeKind::GeoSimple | NodeKind::GeoFill => &["Geometry"],
            NodeKind::Combine => &["X", "Y", "Z"],
            NodeKind::GeoEffect | NodeKind::GeoElements | NodeKind::GeoDual | NodeKind::GeoMerge | NodeKind::GeoBounds => &["Geometry"],
            NodeKind::GeoRandomInstance => &["Titik", "Bentuk"],
            NodeKind::Mix => &["A", "B", "Factor"],
            NodeKind::Math => &["A", "B"],
            NodeKind::GeoInstance => &["Titik", "Bentuk"],
            NodeKind::GeoJoin => &["A", "B"],
            NodeKind::ColorRamp => &["Fac"],
            NodeKind::Brick => &["Color", "Mortar", "Vector"],
            NodeKind::Invert | NodeKind::BrightContrast => &["Color"],
            NodeKind::GeoRotate | NodeKind::GeoMirror | NodeKind::GeoArray | NodeKind::GeoSolidify | NodeKind::GeoSmooth | NodeKind::GeoScatter | NodeKind::GeoDelete |
            NodeKind::GeoOutput | NodeKind::GeoMove | NodeKind::GeoScale | NodeKind::GeoSubdivide | NodeKind::GeoExtrude | NodeKind::GeoNoise | NodeKind::GeoTwist => &["Geometry"],
            _ => &[],
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct Node {
    pub kind: NodeKind,
    pub x: f32,
    pub y: f32,
    pub color: V3,
    pub color2: V3,
    /// Value/Factor/skala pola, atau A pada Math.
    pub value: f32,
    /// B pada Math.
    pub value2: f32,
    /// Math: 0 tambah, 1 kali, 2 kurang.
    pub op: u8,
    pub inputs: [Option<usize>; 5],
}

impl Node {
    pub fn new(kind: NodeKind, x: f32, y: f32) -> Node {
        let value = match kind {
            NodeKind::Checker => 2.0,
            NodeKind::Noise => 3.0,
            NodeKind::GeoScale => 1.5,
            NodeKind::GeoSubdivide => 1.0,
            NodeKind::GeoExtrude => 0.3,
            NodeKind::GeoNoise => 0.2,
            NodeKind::GeoTwist => 1.0,
            NodeKind::GeoInstance => 0.15,
            NodeKind::ColorRamp => 0.3,
            NodeKind::Voronoi | NodeKind::Wave | NodeKind::Brick => 3.0,
            NodeKind::BrightContrast => 0.0,
            NodeKind::GeoArray => 3.0,
            NodeKind::GeoSolidify => 0.1,
            NodeKind::GeoSmooth => 2.0,
            NodeKind::GeoScatter => 40.0,
            NodeKind::Mapping | NodeKind::MapRange | NodeKind::Clamp => 0.0,
            NodeKind::HueSat => 0.5,
            NodeKind::Gamma => 2.0,
            NodeKind::Fractal => 3.0,
            NodeKind::GeoEffect => MOD_EFFECTS[0].knobs[0].1,
            NodeKind::GeoElements => 0.8,
            NodeKind::GeoMerge => 0.1,
            NodeKind::GeoRandomInstance => 0.2,
            NodeKind::VectorMath => 1.0,
            NodeKind::Magic => 3.0,
            NodeKind::Hexagon => 4.0,
            NodeKind::Distort => 0.3,
            NodeKind::Posterize => 4.0,
            NodeKind::Blackbody => 4000.0,
            NodeKind::GeoInset => 0.7,
            NodeKind::GeoRadial => 6.0,
            NodeKind::GeoGrid => 8.0,
            NodeKind::GeoPolygon => 16.0,
            NodeKind::GeoFaceInstance => 0.2,
            NodeKind::GeoSimple => 1.0,
            _ => 0.5,
        };
        // Pada Geser, `color` adalah jarak geser.
        let color = match kind {
            NodeKind::GeoMove => v3(0.0, 1.0, 0.0),
            NodeKind::GeoRotate => v3(0.0, 45.0, 0.0),
            NodeKind::GeoArray => v3(1.5, 0.0, 0.0),
            NodeKind::ColorRamp => v3(0.05, 0.05, 0.05),
            NodeKind::Brick => v3(0.55, 0.2, 0.12),
            NodeKind::Mapping | NodeKind::VectorMath => V3::ZERO,
            // Map Range: asal dari..sampai.
            NodeKind::MapRange => v3(0.0, 1.0, 0.0),
            // Hue/Sat: x = terang (value).
            NodeKind::HueSat => v3(1.0, 1.0, 1.0),
            _ => v3(0.8, 0.8, 0.8),
        };
        let color2 = match kind {
            NodeKind::ColorRamp => v3(0.95, 0.95, 0.95),
            NodeKind::Brick => v3(0.75, 0.72, 0.66),
            NodeKind::Mapping | NodeKind::VectorMath => v3(1.0, 1.0, 1.0),
            _ => v3(0.15, 0.15, 0.18),
        };
        let value2 = match kind {
            NodeKind::ColorRamp => 0.7,
            NodeKind::BrightContrast => 0.0,
            NodeKind::GeoScatter | NodeKind::MapRange | NodeKind::Clamp | NodeKind::HueSat => 1.0,
            NodeKind::Fractal => 4.0,
            NodeKind::GeoRandomInstance => 0.6,
            NodeKind::Magic => 1.0,
            NodeKind::Distort => 3.0,
            NodeKind::GeoRadial => 1.5,
            NodeKind::GeoGrid => 2.0,
            NodeKind::GeoPolygon => 1.0,
            _ => 0.5,
        };
        let op = u8::from(matches!(kind, NodeKind::Math | NodeKind::Mix));
        Node { kind, x, y, color, color2, value, value2, op, inputs: [None; 5] }
    }
}

#[derive(Clone, PartialEq)]
pub struct NodeGraph {
    pub nodes: Vec<Node>,
}

fn hash(x: i32, y: i32, z: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263) ^ (z as u32).wrapping_mul(2_147_483_647);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
}

/// Value noise halus 0..1.
pub fn noise(p: V3) -> f32 {
    let base = [p.x.floor(), p.y.floor(), p.z.floor()];
    let f = [p.x - base[0], p.y - base[1], p.z - base[2]].map(|t| t * t * (3.0 - 2.0 * t));
    let mut out = 0.0;
    for corner in 0..8 {
        let bit = [corner & 1, corner >> 1 & 1, corner >> 2];
        let w: f32 = (0..3).map(|a| if bit[a] == 1 { f[a] } else { 1.0 - f[a] }).product();
        out += w * hash(base[0] as i32 + bit[0], base[1] as i32 + bit[1], base[2] as i32 + bit[2]);
    }
    out
}

impl NodeGraph {
    pub fn new() -> NodeGraph {
        NodeGraph { nodes: vec![Node::new(NodeKind::Principled, 330.0, 40.0)] }
    }

    fn depends(&self, from: usize, on: usize) -> bool {
        from == on || self.nodes[from].inputs.iter().flatten().any(|&k| self.depends(k, on))
    }

    /// Menyambung keluaran `from` ke masukan `slot` milik `to`; lingkaran ditolak.
    pub fn link(&mut self, from: usize, to: usize, slot: usize) -> bool {
        let valid = from < self.nodes.len() && to < self.nodes.len() && from != 0 && slot < self.nodes[to].kind.inputs().len();
        if !valid || self.depends(from, to) {
            return false;
        }
        self.nodes[to].inputs[slot] = Some(from);
        true
    }

    pub fn remove(&mut self, index: usize) {
        if index == 0 || index >= self.nodes.len() {
            return;
        }
        self.nodes.remove(index);
        for n in &mut self.nodes {
            for input in &mut n.inputs {
                *input = match *input {
                    Some(k) if k == index => None,
                    Some(k) if k > index => Some(k - 1),
                    other => other,
                };
            }
        }
    }

    fn output(&self, index: usize, uv: Uv, pos: V3, local: V3, image: Option<&Texture>) -> V3 {
        let n = &self.nodes[index];
        let gray = |v: f32| v3(v, v, v);
        let input = |slot: usize, default: V3| n.inputs[slot].map_or(default, |k| self.output(k, uv, pos, local, image));
        let number = |c: V3| (c.x + c.y + c.z) / 3.0;
        // Titik yang dibaca tekstur: masukan Vector, atau posisi permukaan.
        let at = |slot: usize| input(slot, pos);
        match n.kind {
            NodeKind::VectorMath => {
                let (a, b) = (input(0, n.color), input(1, n.color2));
                let each = |f: fn(f32, f32) -> f32| v3(f(a.x, b.x), f(a.y, b.y), f(a.z, b.z));
                let safe = |f: fn(f32, f32) -> f32| {
                    let g = |x: f32, y: f32| if y.abs() < 1e-6 { 0.0 } else { f(x, y) };
                    v3(g(a.x, b.x), g(a.y, b.y), g(a.z, b.z))
                };
                match n.op {
                    0 => a.add(b),
                    1 => a.sub(b),
                    2 => each(|a, b| a * b),
                    3 => safe(|a, b| a / b),
                    4 => a.cross(b),
                    5 => gray(a.dot(b)),
                    6 => gray(a.len()),
                    7 => gray(a.sub(b).len()),
                    8 => a.norm(),
                    9 => a.mul(n.value),
                    10 => {
                        let normal = b.norm();
                        a.sub(normal.mul(2.0 * a.dot(normal)))
                    }
                    11 => each(|a, _| a.abs()),
                    12 => each(f32::min),
                    13 => each(f32::max),
                    14 => each(|a, _| a.floor()),
                    15 => each(|a, _| a - a.floor()),
                    16 => each(|a, _| a.sin()),
                    17 => each(|a, _| a.cos()),
                    18 => safe(|a, b| (a / b).floor() * b),
                    _ => safe(|a, b| a % b),
                }
            }
            NodeKind::Magic => {
                let q = at(0).mul(n.value);
                let (mut x, mut y, mut z) = ((q.x + q.y + q.z).sin(), (-q.x + q.y - q.z).cos(), -(-q.x - q.y + q.z).cos());
                for _ in 0..(n.value2.round() as usize).min(5) {
                    let k = 1.0;
                    (x, y, z) = ((x - y + z).cos() * k, -(x - y - z).sin() * k, -(x + y + z).cos() * k);
                }
                v3(0.5 - x * 0.5, 0.5 - y * 0.5, 0.5 - z * 0.5)
            }
            NodeKind::Hexagon => {
                // Jarak ke pusat segi enam terdekat (bidang XZ + sedikit Y).
                let q = at(0).mul(n.value);
                let (x, y) = (q.x + q.y * 0.5, q.z + q.y * 0.5);
                let (w, h) = (1.0f32, 1.732_050_8f32);
                let cell = |ox: f32, oy: f32| {
                    let (a, b) = ((x - ox).rem_euclid(w) - w * 0.5, (y - oy).rem_euclid(h) - h * 0.5);
                    (a.abs() * 0.5 + b.abs() * 0.866_025_4).max(a.abs()) * 2.0
                };
                gray(cell(0.0, 0.0).min(cell(w * 0.5, h * 0.5)).min(1.0))
            }
            NodeKind::Distort => {
                let p = at(0);
                let q = p.mul(n.value2);
                let shift = v3(noise(q), noise(q.add(v3(5.2, 1.3, 2.8))), noise(q.add(v3(1.7, 9.2, 4.1)))).sub(v3(0.5, 0.5, 0.5));
                p.add(shift.mul(n.value * 2.0))
            }
            NodeKind::Posterize => {
                let c = input(0, n.color);
                let steps = n.value.round().max(2.0);
                let f = |x: f32| (x * steps).floor().min(steps - 1.0).max(0.0) / (steps - 1.0);
                v3(f(c.x), f(c.y), f(c.z))
            }
            NodeKind::Blackbody => {
                // Pendekatan warna benda pijar menurut suhu (Kelvin).
                let t = n.value.clamp(1000.0, 40000.0) / 100.0;
                let (r, g) = if t <= 66.0 { (1.0, 0.3901 * t.ln() - 0.6318) } else { (1.2929 * (t - 60.0).powf(-0.1332), 1.1299 * (t - 60.0).powf(-0.0755)) };
                let b = if t >= 66.0 { 1.0 } else if t <= 19.0 { 0.0 } else { 0.5432 * (t - 10.0).ln() - 1.1963 };
                v3(r.clamp(0.0, 1.0), g.clamp(0.0, 1.0), b.clamp(0.0, 1.0))
            }
            NodeKind::Coordinate => if n.op == 1 { v3(uv[0], uv[1], 0.0) } else { pos },
            NodeKind::Mapping => {
                let p = at(0);
                let p = v3(p.x * n.color2.x, p.y * n.color2.y, p.z * n.color2.z);
                let (s, c) = n.value.to_radians().sin_cos();
                let p = match n.op {
                    1 => v3(p.x, p.y * c - p.z * s, p.y * s + p.z * c),
                    2 => v3(p.x * c - p.y * s, p.x * s + p.y * c, p.z),
                    _ => v3(p.x * c + p.z * s, p.y, p.z * c - p.x * s),
                };
                p.add(n.color)
            }
            NodeKind::MapRange => {
                let v = number(input(0, gray(pos.y)));
                let span = n.color.y - n.color.x;
                let t = if span.abs() < 1e-6 { 0.0 } else { ((v - n.color.x) / span).clamp(0.0, 1.0) };
                gray(n.value + (n.value2 - n.value) * t)
            }
            NodeKind::Clamp => {
                let c = input(0, n.color);
                let (lo, hi) = (n.value.min(n.value2), n.value.max(n.value2));
                v3(c.x.clamp(lo, hi), c.y.clamp(lo, hi), c.z.clamp(lo, hi))
            }
            NodeKind::HueSat => {
                let c = input(0, n.color);
                let (hi, lo) = (c.x.max(c.y).max(c.z), c.x.min(c.y).min(c.z));
                let span = hi - lo;
                let hue = if span < 1e-6 {
                    0.0
                } else if hi == c.x {
                    ((c.y - c.z) / span).rem_euclid(6.0)
                } else if hi == c.y {
                    (c.z - c.x) / span + 2.0
                } else {
                    (c.x - c.y) / span + 4.0
                };
                // 0.5 = tanpa perubahan, seperti Blender.
                let hue = (hue / 6.0 + n.value - 0.5).rem_euclid(1.0) * 6.0;
                let saturation = (if hi > 1e-6 { span / hi } else { 0.0 } * n.value2).clamp(0.0, 1.0);
                let bright = (hi * n.color.x).max(0.0);
                let part = |k: f32| {
                    let a = (k + hue).rem_euclid(6.0);
                    bright * (1.0 - saturation * a.min(4.0 - a).clamp(0.0, 1.0))
                };
                v3(part(5.0), part(3.0), part(1.0))
            }
            NodeKind::Gamma => {
                let c = input(0, n.color);
                let f = |x: f32| x.max(0.0).powf(n.value.max(0.01));
                v3(f(c.x), f(c.y), f(c.z))
            }
            NodeKind::ToGray => {
                let c = input(0, n.color);
                gray(c.x * 0.2126 + c.y * 0.7152 + c.z * 0.0722)
            }
            NodeKind::Separate => {
                let c = at(0);
                gray([c.x, c.y, c.z][n.op.min(2) as usize])
            }
            NodeKind::Combine => v3(number(input(0, gray(n.color.x))), number(input(1, gray(n.color.y))), number(input(2, gray(n.color.z)))),
            NodeKind::WhiteNoise => {
                let q = at(0).mul(1000.0);
                gray(hash(q.x.floor() as i32, q.y.floor() as i32, q.z.floor() as i32))
            }
            NodeKind::Fractal => {
                let (mut sum, mut weight, mut total) = (0.0, 1.0, 0.0);
                let mut q = at(0).mul(n.value);
                for _ in 0..(n.value2.round() as usize).clamp(1, 8) {
                    sum += noise(q) * weight;
                    total += weight;
                    weight *= 0.5;
                    q = q.mul(2.03);
                }
                gray(sum / total)
            }
            NodeKind::Principled | NodeKind::Rgb => n.color,
            NodeKind::Value => gray(n.value),
            NodeKind::Image => {
                let uv = n.inputs[0].map_or(uv, |_| {
                    let p = at(0);
                    [p.x.rem_euclid(1.0), p.y.rem_euclid(1.0)]
                });
                image.map_or(v3(1.0, 0.0, 1.0), |t| t.sample(uv))
            }
            NodeKind::Checker => {
                let q = at(2).mul(n.value);
                // Geseran kecil: permukaan tepat di batas kotak tidak berbintik.
                let cell = |v: f32| (v + 0.0001).floor() as i32;
                if (cell(q.x) + cell(q.y) + cell(q.z)).rem_euclid(2) == 0 {
                    input(0, n.color)
                } else {
                    input(1, n.color2)
                }
            }
            NodeKind::Noise => gray(noise(at(0).mul(n.value))),
            NodeKind::Gradient => gray((1.0 - input(0, local).len()).clamp(0.0, 1.0) * n.value * 2.0),
            NodeKind::Mix => {
                let (a, b) = (input(0, n.color), input(1, n.color2));
                let t = number(input(2, gray(n.value))).clamp(0.0, 1.0);
                let each = |f: fn(f32, f32) -> f32| v3(f(a.x, b.x), f(a.y, b.y), f(a.z, b.z));
                let mixed = match n.op {
                    0 => a.add(b),
                    2 => a.sub(b),
                    3 => each(|a, b| a * b),
                    4 => each(|a, b| 1.0 - (1.0 - a) * (1.0 - b)),
                    5 => each(|a, b| if a < 0.5 { 2.0 * a * b } else { 1.0 - 2.0 * (1.0 - a) * (1.0 - b) }),
                    6 => each(f32::min),
                    7 => each(f32::max),
                    8 => each(|a, b| (a - b).abs()),
                    9 => each(|a, b| if b >= 1.0 { 1.0 } else { (a / (1.0 - b)).min(1.0) }),
                    10 => each(|a, b| if b <= 0.0 { 0.0 } else { (1.0 - (1.0 - a) / b).max(0.0) }),
                    11 => each(|a, b| (1.0 - 2.0 * b) * a * a + 2.0 * b * a),
                    12 => each(|a, b| a + 2.0 * b - 1.0),
                    13 => each(|a, b| if b.abs() < 1e-6 { a } else { a / b }),
                    14 => each(|a, b| a + b - 2.0 * a * b),
                    _ => b,
                };
                a.add(mixed.sub(a).mul(t))
            }
            NodeKind::Math => {
                let (a, b) = (number(input(0, gray(n.value))), number(input(1, gray(n.value2))));
                gray(match n.op {
                    0 => a + b,
                    1 => a * b,
                    2 => a - b,
                    3 => if b.abs() < 1e-6 { 0.0 } else { a / b },
                    4 => a.max(0.0).powf(b).min(1e6),
                    5 => a.min(b),
                    6 => a.max(b),
                    7 => a.sin(),
                    8 => a.cos(),
                    9 => a.tan().clamp(-1e6, 1e6),
                    10 => a.abs(),
                    11 => a.max(0.0).sqrt(),
                    12 => a.floor(),
                    13 => a.ceil(),
                    14 => a - a.floor(),
                    15 => if b.abs() < 1e-6 { 0.0 } else { a % b },
                    16 => a.round(),
                    17 => f32::from(u8::from(a < b)),
                    18 => f32::from(u8::from(a > b)),
                    19 => if a == 0.0 { 0.0 } else { a.signum() },
                    20 => a.exp().min(1e6),
                    21 => if a > 0.0 && b > 0.0 && (b - 1.0).abs() > 1e-6 { a.ln() / b.ln() } else { 0.0 },
                    22 => a.atan2(b),
                    23 => if b.abs() < 1e-6 { 0.0 } else { b - ((a.rem_euclid(2.0 * b)) - b).abs() },
                    _ => if b.abs() < 1e-6 { 0.0 } else { (a / b).floor() * b },
                })
            }
            NodeKind::ColorRamp => {
                let t = number(input(0, gray(pos.y * 0.5 + 0.5)));
                let (from, to) = (n.value.min(n.value2), n.value.max(n.value2));
                let k = if n.op == 1 { f32::from(u8::from(t >= to)) } else { ((t - from) / (to - from).max(1e-4)).clamp(0.0, 1.0) };
                n.color.add(n.color2.sub(n.color).mul(k))
            }
            NodeKind::Voronoi => {
                let q = at(0).mul(n.value);
                let base = [q.x.floor() as i32, q.y.floor() as i32, q.z.floor() as i32];
                let mut best = (f32::MAX, 0.0);
                for k in 0..27 {
                    let c = [base[0] + k % 3 - 1, base[1] + k / 3 % 3 - 1, base[2] + k / 9 - 1];
                    let point = v3(c[0] as f32 + hash(c[0], c[1], c[2]), c[1] as f32 + hash(c[1], c[2], c[0]), c[2] as f32 + hash(c[2], c[0], c[1]));
                    let d = q.sub(point).len();
                    if d < best.0 {
                        best = (d, hash(c[0] + 7, c[1] + 3, c[2] + 5));
                    }
                }
                gray(if n.op == 1 { best.1 } else { best.0.min(1.0) })
            }
            NodeKind::Wave => {
                let q = at(0).mul(n.value);
                let along = if n.op == 1 { q.len() } else { q.x + q.y + q.z };
                let bend = (noise(q) - 0.5) * n.value2 * 4.0;
                gray(0.5 + 0.5 * ((along + bend) * std::f32::consts::TAU).sin())
            }
            NodeKind::Brick => {
                let q = at(2).mul(n.value);
                let row = (q.y * 2.0 + 0.001).floor();
                let shift = if (row as i32).rem_euclid(2) == 0 { 0.0 } else { 0.5 };
                let (x, z) = (q.x + shift, q.z + shift);
                let edge = |v: f32, w: f32| v.rem_euclid(1.0) < w;
                if edge(q.y * 2.0 + 0.001, 0.12) || edge(x, 0.06) && edge(z, 0.06) || edge(x + z, 0.06) {
                    input(1, n.color2)
                } else {
                    let tone = 0.8 + 0.4 * hash(x.floor() as i32, row as i32, z.floor() as i32);
                    input(0, n.color).mul(tone)
                }
            }
            NodeKind::Invert => gray(1.0).sub(input(0, n.color)),
            NodeKind::BrightContrast => {
                let c = input(0, n.color);
                let f = |x: f32| ((x - 0.5) * (1.0 + n.value2) + 0.5 + n.value).clamp(0.0, 1.0);
                v3(f(c.x), f(c.y), f(c.z))
            }
            _ => n.color,
        }
    }

    /// Material di satu titik permukaan; masukan kosong memakai `base`.
    pub fn material(&self, base: Material, uv: Uv, pos: V3, image: Option<&Texture>) -> Material {
        let inputs = self.nodes[0].inputs;
        let at = |slot: usize| inputs[slot].map(|k| self.output(k, uv, pos, pos, image));
        let number = |slot: usize, v: f32| at(slot).map_or(v, |c| ((c.x + c.y + c.z) / 3.0).clamp(0.0, 1.0));
        Material {
            rgb: at(0).unwrap_or(base.rgb),
            metallic: number(1, base.metallic),
            roughness: number(2, base.roughness),
            alpha: number(3, base.alpha),
            emission: at(4).map_or(base.emission, |c| ((c.x + c.y + c.z) / 3.0).clamp(0.0, MAX_EMISSION)),
        }
    }

    /// Nilai masukan Principled Volume di satu titik; `None` = tidak disambung.
    pub fn volume_input(&self, slot: usize, pos: V3, local: V3) -> Option<V3> {
        self.nodes[0].inputs[slot].map(|k| self.output(k, [0.0; 2], pos, local, None))
    }

    pub fn save(&self) -> Vec<String> {
        self.nodes
            .iter()
            .map(|n| {
                let kind = NODE_KINDS.iter().position(|&k| k == n.kind).unwrap_or(0);
                let links: Vec<String> = n.inputs.iter().map(|i| i.map_or(-1, |k| k as i32).to_string()).collect();
                let (a, b) = (n.color, n.color2);
                format!("{kind} {} {} {} {} {} {} {} {} {} {} {} {}", n.x, n.y, a.x, a.y, a.z, b.x, b.y, b.z, n.value, n.value2, n.op, links.join(" "))
            })
            .collect()
    }

    pub fn load_node(&mut self, v: &[f32]) -> Option<()> {
        // Berkas lama hanya punya empat masukan.
        if v.len() != 16 && v.len() != 17 {
            return None;
        }
        let kind = *NODE_KINDS.get(v[0] as usize)?;
        let mut n = Node::new(kind, v[1], v[2]);
        (n.color, n.color2) = (v3(v[3], v[4], v[5]), v3(v[6], v[7], v[8]));
        (n.value, n.value2, n.op) = (v[9], v[10], v[11] as u8);
        for k in 0..v.len() - 12 {
            n.inputs[k] = (v[12 + k] >= 0.0).then(|| v[12 + k] as usize);
        }
        self.nodes.push(n);
        Some(())
    }

    /// Membuang sambungan rusak dari berkas.
    pub fn repair(&mut self) {
        let count = self.nodes.len();
        for i in 0..count {
            for slot in 0..5 {
                if let Some(k) = self.nodes[i].inputs[slot].take() {
                    if k < count {
                        self.link(k, i, slot);
                    }
                }
            }
        }
    }
}
