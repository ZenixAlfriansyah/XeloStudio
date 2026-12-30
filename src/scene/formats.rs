//! Impor/ekspor STL, glTF 2.0 (GLB/GLTF), dan FBX biner, tanpa pustaka tambahan.

use super::*;

const MAX_ITEMS: usize = 400_000;

fn world_verts(o: &Object) -> Vec<V3> {
    o.verts.iter().map(|&p| o.world(p)).collect()
}

fn exportable(o: &&Object) -> bool {
    o.visible && o.is_mesh() && !o.faces.is_empty()
}

fn finite(p: V3) -> bool {
    [p.x, p.y, p.z].iter().all(|v| v.abs() < 1e6)
}

/// Objek dari daftar titik dan muka; muka yang tidak sah dibuang.
fn mesh_object(name: &str, verts: Vec<V3>, faces: Vec<Vec<usize>>) -> Option<Object> {
    if verts.len() > MAX_ITEMS || !verts.iter().all(|&p| finite(p)) {
        return None;
    }
    let mut o = Object::empty(&name.chars().filter(|c| !c.is_control()).take(40).collect::<String>());
    o.faces = faces.into_iter().filter(|f| f.len() >= 3 && f.iter().all(|&k| k < verts.len())).collect();
    o.verts = verts;
    (!o.faces.is_empty()).then_some(o)
}

// ---------- STL ----------

pub fn export_stl(objects: &[Object]) -> Vec<u8> {
    let mut body = Vec::new();
    let mut count = 0u32;
    for o in objects.iter().filter(exportable) {
        let world = world_verts(o);
        for f in &o.faces {
            let pts: Vec<V3> = f.iter().map(|&k| world[k]).collect();
            for t in triangulate(&pts) {
                let [a, b, c] = t.map(|k| pts[k]);
                for p in [b.sub(a).cross(c.sub(a)).norm(), a, b, c] {
                    for v in [p.x, p.y, p.z] {
                        body.extend_from_slice(&v.to_le_bytes());
                    }
                }
                body.extend_from_slice(&[0, 0]);
                count += 1;
            }
        }
    }
    let mut out = vec![0u8; 80];
    out[..4].copy_from_slice(b"Xelo");
    out.extend_from_slice(&count.to_le_bytes());
    out.extend(body);
    out
}

/// Membaca STL biner maupun teks; titik yang sama disatukan.
pub fn import_stl(data: &[u8]) -> Option<Vec<Object>> {
    let count = data.get(80..84).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let mut corners = Vec::new();
    if let Some(n) = count.filter(|&n| n <= MAX_ITEMS && data.len() == 84 + n * 50) {
        for t in 0..n {
            for k in 1..4 {
                let at = 84 + t * 50 + k * 12;
                let f = |i: usize| f32::from_le_bytes([data[at + i * 4], data[at + i * 4 + 1], data[at + i * 4 + 2], data[at + i * 4 + 3]]);
                corners.push(v3(f(0), f(1), f(2)));
            }
        }
    } else {
        let text = std::str::from_utf8(data).ok()?;
        for line in text.lines() {
            if let Some(rest) = line.trim().strip_prefix("vertex") {
                let n: Vec<f32> = rest.split_whitespace().filter_map(|x| x.parse().ok()).collect();
                corners.push(v3(*n.first()?, *n.get(1)?, *n.get(2)?));
                if corners.len() > MAX_ITEMS * 3 {
                    return None;
                }
            }
        }
    }
    let mut seen = std::collections::HashMap::new();
    let mut verts = Vec::new();
    let ids: Vec<usize> = corners
        .iter()
        .map(|&p| {
            *seen.entry((p.x.to_bits(), p.y.to_bits(), p.z.to_bits())).or_insert_with(|| {
                verts.push(p);
                verts.len() - 1
            })
        })
        .collect();
    let faces = ids.chunks_exact(3).filter(|t| t[0] != t[1] && t[1] != t[2] && t[0] != t[2]).map(|t| t.to_vec()).collect();
    Some(vec![mesh_object("STL", verts, faces)?])
}

// ---------- Rotasi ----------

/// Quaternion (x, y, z, w) dari rotasi Euler XYZ.
fn quaternion(rot: V3) -> [f32; 4] {
    let (sx, cx) = (rot.x * 0.5).sin_cos();
    let (sy, cy) = (rot.y * 0.5).sin_cos();
    let (sz, cz) = (rot.z * 0.5).sin_cos();
    [sx * cy * cz - cx * sy * sz, cx * sy * cz + sx * cy * sz, cx * cy * sz - sx * sy * cz, cx * cy * cz + sx * sy * sz]
}

fn from_quaternion(q: [f32; 4], scale: V3, t: V3) -> Affine {
    let len = q.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-9);
    let [x, y, z, w] = q.map(|v| v / len);
    Affine {
        x: v3(1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y + z * w), 2.0 * (x * z - y * w)).mul(scale.x),
        y: v3(2.0 * (x * y - z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z + x * w)).mul(scale.y),
        z: v3(2.0 * (x * z + y * w), 2.0 * (y * z - x * w), 1.0 - 2.0 * (x * x + y * y)).mul(scale.z),
        t,
    }
}

fn placed(mut o: Object, world: Affine) -> Object {
    (o.pos, o.rot, o.scale) = world.decompose();
    o
}

// ---------- JSON ----------

#[derive(Debug)]
pub enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    List(Vec<Json>),
    Map(Vec<(String, Json)>),
}

impl Json {
    pub fn get(&self, key: &str) -> &Json {
        match self {
            Json::Map(m) => m.iter().find(|x| x.0 == key).map_or(&Json::Null, |x| &x.1),
            _ => &Json::Null,
        }
    }
    pub fn list(&self) -> &[Json] {
        match self {
            Json::List(l) => l,
            _ => &[],
        }
    }
    pub fn num(&self) -> Option<f64> {
        match self {
            Json::Num(n) => Some(*n),
            _ => None,
        }
    }
    fn index(&self) -> Option<usize> {
        self.num().filter(|&n| n >= 0.0).map(|n| n as usize)
    }
    pub fn text(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }
    pub fn floats(&self) -> Vec<f32> {
        self.list().iter().filter_map(|x| x.num()).map(|x| x as f32).collect()
    }

    pub fn parse(text: &[u8]) -> Option<Json> {
        let mut at = 0;
        Json::value(text, &mut at, 0)
    }

    fn skip(s: &[u8], at: &mut usize) {
        while s.get(*at).is_some_and(|c| c.is_ascii_whitespace() || *c == b',' || *c == b':') {
            *at += 1;
        }
    }

    fn value(s: &[u8], at: &mut usize, depth: u32) -> Option<Json> {
        Json::skip(s, at);
        if depth > 64 {
            return None;
        }
        match *s.get(*at)? {
            b'{' | b'[' => {
                let map = s[*at] == b'{';
                *at += 1;
                let (mut pairs, mut items) = (Vec::new(), Vec::new());
                loop {
                    Json::skip(s, at);
                    match *s.get(*at)? {
                        b'}' | b']' => break,
                        _ if map => {
                            let Json::Str(key) = Json::value(s, at, depth + 1)? else { return None };
                            pairs.push((key, Json::value(s, at, depth + 1)?));
                        }
                        _ => items.push(Json::value(s, at, depth + 1)?),
                    }
                }
                *at += 1;
                Some(if map { Json::Map(pairs) } else { Json::List(items) })
            }
            b'"' => {
                *at += 1;
                let mut out = Vec::new();
                loop {
                    let c = *s.get(*at)?;
                    *at += 1;
                    match c {
                        b'"' => break,
                        b'\\' => {
                            let e = *s.get(*at)?;
                            *at += 1;
                            match e {
                                b'n' => out.push(b'\n'),
                                b't' => out.push(b'\t'),
                                b'r' => out.push(b'\r'),
                                b'u' => {
                                    let hex = std::str::from_utf8(s.get(*at..*at + 4)?).ok()?;
                                    *at += 4;
                                    let ch = char::from_u32(u32::from_str_radix(hex, 16).ok()?).unwrap_or('?');
                                    out.extend_from_slice(ch.encode_utf8(&mut [0; 4]).as_bytes());
                                }
                                other => out.push(other),
                            }
                        }
                        other => out.push(other),
                    }
                }
                Some(Json::Str(String::from_utf8_lossy(&out).into_owned()))
            }
            b't' => {
                *at += 4;
                Some(Json::Bool(true))
            }
            b'f' => {
                *at += 5;
                Some(Json::Bool(false))
            }
            b'n' => {
                *at += 4;
                Some(Json::Null)
            }
            _ => {
                let start = *at;
                while s.get(*at).is_some_and(|c| c.is_ascii_digit() || b"+-.eE".contains(c)) {
                    *at += 1;
                }
                std::str::from_utf8(&s[start..*at]).ok()?.parse().ok().map(Json::Num)
            }
        }
    }
}

// ---------- glTF ----------

pub fn quoted(s: &str) -> String {
    let inner: String = s.chars().filter(|c| !c.is_control()).map(|c| if c == '"' || c == '\\' { format!("\\{c}") } else { c.to_string() }).collect();
    format!("\"{inner}\"")
}

/// GLB: satu berkas berisi JSON dan data biner.
pub fn export_glb(objects: &[Object]) -> Vec<u8> {
    let mut bin: Vec<u8> = Vec::new();
    let (mut views, mut accessors, mut meshes, mut nodes, mut materials) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (n, o) in objects.iter().filter(exportable).enumerate() {
        // Titik dipecah per muka supaya muka datar tetap tajam.
        let smooth = o.shading != Shading::Flat;
        let (mut pos, mut normals, mut indices) = (Vec::new(), Vec::new(), Vec::new());
        let corner = corner_normals(&o.verts, &o.faces, o.shading);
        let mut shared = std::collections::HashMap::new();
        for (f, cn) in o.faces.iter().zip(corner) {
            let pts: Vec<V3> = f.iter().map(|&k| o.verts[k]).collect();
            let ids: Vec<u32> = (0..f.len())
                .map(|i| {
                    let normal = cn[i];
                    let key = (f[i], if smooth { (normal.x.to_bits(), normal.y.to_bits(), normal.z.to_bits()) } else { (indices.len() as u32, 0, 0) });
                    *shared.entry(key).or_insert_with(|| {
                        pos.push(pts[i]);
                        normals.push(normal.norm());
                        pos.len() as u32 - 1
                    })
                })
                .collect();
            for t in triangulate(&pts) {
                indices.extend(t.map(|k| ids[k]));
            }
        }
        let mut view = |data: Vec<u8>, target: u32| {
            views.push(format!("{{\"buffer\":0,\"byteOffset\":{},\"byteLength\":{},\"target\":{target}}}", bin.len(), data.len()));
            bin.extend(data);
            views.len() - 1
        };
        let bytes = |list: &[V3]| list.iter().flat_map(|p| [p.x, p.y, p.z]).flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>();
        let (pv, nv, iv) = (view(bytes(&pos), 34962), view(bytes(&normals), 34962), view(indices.iter().flat_map(|v| v.to_le_bytes()).collect(), 34963));
        let lo = pos.iter().fold(v3(f32::MAX, f32::MAX, f32::MAX), |a, p| v3(a.x.min(p.x), a.y.min(p.y), a.z.min(p.z)));
        let hi = pos.iter().fold(v3(f32::MIN, f32::MIN, f32::MIN), |a, p| v3(a.x.max(p.x), a.y.max(p.y), a.z.max(p.z)));
        let first = accessors.len();
        accessors.push(format!("{{\"bufferView\":{pv},\"componentType\":5126,\"count\":{},\"type\":\"VEC3\",\"min\":[{},{},{}],\"max\":[{},{},{}]}}", pos.len(), lo.x, lo.y, lo.z, hi.x, hi.y, hi.z));
        accessors.push(format!("{{\"bufferView\":{nv},\"componentType\":5126,\"count\":{},\"type\":\"VEC3\"}}", normals.len()));
        accessors.push(format!("{{\"bufferView\":{iv},\"componentType\":5125,\"count\":{},\"type\":\"SCALAR\"}}", indices.len()));
        let m = o.material;
        let alpha = if m.alpha < 1.0 { ",\"alphaMode\":\"BLEND\"" } else { "" };
        materials.push(format!("{{\"pbrMetallicRoughness\":{{\"baseColorFactor\":[{},{},{},{}],\"metallicFactor\":{},\"roughnessFactor\":{}}}{alpha}}}", m.rgb.x, m.rgb.y, m.rgb.z, m.alpha, m.metallic, m.roughness));
        meshes.push(format!("{{\"primitives\":[{{\"attributes\":{{\"POSITION\":{first},\"NORMAL\":{}}},\"indices\":{},\"material\":{n}}}]}}", first + 1, first + 2));
        let (t, r, s) = o.xf().decompose();
        let q = quaternion(r);
        nodes.push(format!("{{\"name\":{},\"mesh\":{n},\"translation\":[{},{},{}],\"rotation\":[{},{},{},{}],\"scale\":[{},{},{}]}}", quoted(&o.name), t.x, t.y, t.z, q[0], q[1], q[2], q[3], s.x, s.y, s.z));
    }
    let roots: Vec<String> = (0..nodes.len()).map(|i| i.to_string()).collect();
    // Daftar kosong tidak boleh ditulis pada glTF.
    let mut json = format!("{{\"asset\":{{\"version\":\"2.0\",\"generator\":\"Xelo\"}},\"scene\":0,\"scenes\":[{{{}}}]", if roots.is_empty() { String::new() } else { format!("\"nodes\":[{}]", roots.join(",")) });
    for (name, list) in [("nodes", &nodes), ("meshes", &meshes), ("materials", &materials), ("accessors", &accessors), ("bufferViews", &views)] {
        if !list.is_empty() {
            json += &format!(",\"{name}\":[{}]", list.join(","));
        }
    }
    if !bin.is_empty() {
        json += &format!(",\"buffers\":[{{\"byteLength\":{}}}]", bin.len());
    }
    json += "}";
    let mut json = json.into_bytes();
    json.resize(json.len().div_ceil(4) * 4, b' ');
    bin.resize(bin.len().div_ceil(4) * 4, 0);
    let mut out = b"glTF".to_vec();
    let total = 12 + 8 + json.len() + if bin.is_empty() { 0 } else { 8 + bin.len() };
    for v in [2u32, total as u32, json.len() as u32, 0x4E4F_534A] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend(json);
    if !bin.is_empty() {
        out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        out.extend_from_slice(&0x004E_4942u32.to_le_bytes());
        out.extend(bin);
    }
    out
}

fn base64_decode(s: &str) -> Vec<u8> {
    let (mut out, mut hold, mut bits) = (Vec::new(), 0u32, 0);
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => continue,
        };
        hold = (hold << 6 | v as u32) & 0xFFFFFF;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((hold >> bits) as u8);
        }
    }
    out
}

/// Isi accessor sebagai angka, `width` angka per elemen.
fn accessor(root: &Json, buffers: &[Vec<u8>], index: usize, width: usize) -> Option<Vec<f64>> {
    let a = root.get("accessors").list().get(index)?;
    let view = root.get("bufferViews").list().get(a.get("bufferView").index()?)?;
    let kind = a.get("componentType").index()?;
    let size = match kind {
        5120 | 5121 => 1,
        5122 | 5123 => 2,
        5125 | 5126 => 4,
        _ => return None,
    };
    let count = a.get("count").index().filter(|&c| c <= MAX_ITEMS * 3)?;
    let data = buffers.get(view.get("buffer").index()?)?;
    let start = view.get("byteOffset").index().unwrap_or(0).checked_add(a.get("byteOffset").index().unwrap_or(0))?;
    let stride = view.get("byteStride").index().unwrap_or(size * width);
    let mut out = Vec::with_capacity(count * width);
    for i in 0..count {
        for k in 0..width {
            let at = start.checked_add(i.checked_mul(stride)?)?.checked_add(k * size)?;
            let b = data.get(at..at.checked_add(size)?)?;
            out.push(match kind {
                5121 => b[0] as f64,
                5120 => b[0] as i8 as f64,
                5123 => u16::from_le_bytes([b[0], b[1]]) as f64,
                5122 => i16::from_le_bytes([b[0], b[1]]) as f64,
                5125 => u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64,
                _ => f32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64,
            });
        }
    }
    Some(out)
}

fn gltf_node(root: &Json, buffers: &[Vec<u8>], index: usize, parent: Affine, depth: u32, out: &mut Vec<Object>) -> Option<()> {
    let node = root.get("nodes").list().get(index)?;
    if depth > 32 || out.len() > 500 {
        return None;
    }
    let m = node.get("matrix").floats();
    let local = if m.len() == 16 {
        Affine { x: v3(m[0], m[1], m[2]), y: v3(m[4], m[5], m[6]), z: v3(m[8], m[9], m[10]), t: v3(m[12], m[13], m[14]) }
    } else {
        let vector = |key: &str, d: f32| {
            let v = node.get(key).floats();
            if v.len() == 3 {
                v3(v[0], v[1], v[2])
            } else {
                v3(d, d, d)
            }
        };
        let q = node.get("rotation").floats();
        let q = if q.len() == 4 { [q[0], q[1], q[2], q[3]] } else { [0.0, 0.0, 0.0, 1.0] };
        from_quaternion(q, vector("scale", 1.0), vector("translation", 0.0))
    };
    let world = parent.mul(&local);
    if let Some(mesh) = node.get("mesh").index().and_then(|k| root.get("meshes").list().get(k)) {
        for prim in mesh.get("primitives").list() {
            // Hanya segitiga.
            if prim.get("mode").index().is_some_and(|m| m != 4) {
                continue;
            }
            let p = accessor(root, buffers, prim.get("attributes").get("POSITION").index()?, 3)?;
            let points: Vec<V3> = p.chunks_exact(3).map(|c| v3(c[0] as f32, c[1] as f32, c[2] as f32)).collect();
            let indices: Vec<usize> = match prim.get("indices").index() {
                Some(k) => accessor(root, buffers, k, 1)?.into_iter().map(|v| v as usize).collect(),
                None => (0..points.len()).collect(),
            };
            let faces = indices.chunks_exact(3).map(|t| t.to_vec()).collect();
            let name = node.get("name").text().or_else(|| mesh.get("name").text()).unwrap_or("glTF");
            let Some(mut o) = mesh_object(name, points, faces) else { continue };
            // Titik yang dipecah per muka disatukan lagi.
            o.weld(1e-5);
            if let Some(mat) = prim.get("material").index().and_then(|k| root.get("materials").list().get(k)) {
                let pbr = mat.get("pbrMetallicRoughness");
                let color = pbr.get("baseColorFactor").floats();
                if color.len() == 4 {
                    (o.material.rgb, o.material.alpha) = (v3(color[0], color[1], color[2]), color[3]);
                } else {
                    o.material.rgb = v3(0.8, 0.8, 0.8);
                }
                o.material.metallic = pbr.get("metallicFactor").num().unwrap_or(1.0) as f32;
                o.material.roughness = pbr.get("roughnessFactor").num().unwrap_or(1.0) as f32;
            }
            out.push(placed(o, world));
        }
    }
    for child in node.get("children").list() {
        gltf_node(root, buffers, child.index()?, world, depth + 1, out)?;
    }
    Some(())
}

/// Membaca .glb atau .gltf (data biner harus menyatu di dalam berkas).
pub fn import_gltf(data: &[u8]) -> Option<Vec<Object>> {
    let word = |at: usize| data.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let (json, binary) = if data.starts_with(b"glTF") {
        let n = word(12)?;
        let json = data.get(20..20usize.checked_add(n)?)?;
        let binary = word(20 + n).and_then(|len| data.get(28 + n..(28 + n).checked_add(len)?));
        (json, binary)
    } else {
        (data, None)
    };
    let root = Json::parse(json)?;
    let buffers: Vec<Vec<u8>> = root
        .get("buffers")
        .list()
        .iter()
        .map(|b| match b.get("uri").text() {
            Some(uri) => uri.split_once("base64,").map_or(Vec::new(), |x| base64_decode(x.1)),
            None => binary.unwrap_or(&[]).to_vec(),
        })
        .collect();
    let scene = root.get("scene").index().unwrap_or(0);
    let mut out = Vec::new();
    for node in root.get("scenes").list().get(scene)?.get("nodes").list() {
        gltf_node(&root, &buffers, node.index()?, Affine::IDENTITY, 0, &mut out)?;
    }
    (!out.is_empty()).then_some(out)
}

// ---------- Inflate (untuk larik terkompresi pada FBX) ----------

struct Bits<'a> {
    data: &'a [u8],
    at: usize,
}

impl Bits<'_> {
    fn take(&mut self, n: u32) -> Option<u32> {
        let mut out = 0;
        for k in 0..n {
            let byte = *self.data.get(self.at / 8)?;
            out |= ((byte >> (self.at % 8)) as u32 & 1) << k;
            self.at += 1;
        }
        Some(out)
    }

    /// Huffman kanonik: (jumlah kode per panjang, simbol berurutan).
    fn symbol(&mut self, table: &(Vec<u16>, Vec<u16>)) -> Option<u16> {
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for len in 1..16 {
            code |= self.take(1)? as i32;
            let count = table.0[len] as i32;
            if code - first < count {
                return table.1.get((index + code - first) as usize).copied();
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        None
    }
}

fn huffman(lengths: &[u8]) -> (Vec<u16>, Vec<u16>) {
    let mut count = vec![0u16; 16];
    lengths.iter().for_each(|&l| count[l as usize] += 1);
    count[0] = 0;
    let symbols = (1..16).flat_map(|len| lengths.iter().enumerate().filter(move |x| *x.1 == len).map(|x| x.0 as u16)).collect();
    (count, symbols)
}

/// Membuka data zlib; `limit` mencegah hasil yang terlalu besar.
pub fn inflate(data: &[u8], limit: usize) -> Option<Vec<u8>> {
    const LBASE: [u16; 29] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
    const LEXTRA: [u8; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
    const DBASE: [u16; 30] = [1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577];
    const DEXTRA: [u8; 30] = [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];
    let mut bits = Bits { data: data.get(2..)?, at: 0 };
    let mut out: Vec<u8> = Vec::new();
    loop {
        let last = bits.take(1)? == 1;
        let kind = bits.take(2)?;
        if kind == 0 {
            bits.at = bits.at.div_ceil(8) * 8;
            let n = bits.take(16)? as usize;
            bits.take(16)?;
            let start = bits.at / 8;
            out.extend_from_slice(bits.data.get(start..start + n)?);
            bits.at += n * 8;
        } else {
            let (literals, distances) = if kind == 1 {
                let l: Vec<u8> = (0..288).map(|i| if i < 144 { 8 } else if i < 256 { 9 } else if i < 280 { 7 } else { 8 }).collect();
                (huffman(&l), huffman(&[5; 30]))
            } else if kind == 2 {
                let (nl, nd, nc) = (bits.take(5)? as usize + 257, bits.take(5)? as usize + 1, bits.take(4)? as usize + 4);
                let mut lengths = [0u8; 19];
                for &i in [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15].iter().take(nc) {
                    lengths[i] = bits.take(3)? as u8;
                }
                let codes = huffman(&lengths);
                let mut all = Vec::new();
                while all.len() < nl + nd {
                    let s = bits.symbol(&codes)?;
                    let (value, times) = match s {
                        0..=15 => (s as u8, 1),
                        16 => (*all.last()?, 3 + bits.take(2)?),
                        17 => (0, 3 + bits.take(3)?),
                        _ => (0, 11 + bits.take(7)?),
                    };
                    all.extend((0..times).map(|_| value));
                }
                (huffman(all.get(..nl)?), huffman(all.get(nl..nl + nd)?))
            } else {
                return None;
            };
            loop {
                let s = bits.symbol(&literals)? as usize;
                if s < 256 {
                    out.push(s as u8);
                } else if s == 256 {
                    break;
                } else {
                    let s = s - 257;
                    let len = *LBASE.get(s)? as usize + bits.take(LEXTRA[s] as u32)? as usize;
                    let d = bits.symbol(&distances)? as usize;
                    let back = *DBASE.get(d)? as usize + bits.take(DEXTRA[d] as u32)? as usize;
                    let start = out.len().checked_sub(back)?;
                    for i in 0..len {
                        out.push(out[start + i]);
                    }
                }
                if out.len() > limit {
                    return None;
                }
            }
        }
        if last || out.len() > limit {
            return (out.len() <= limit).then_some(out);
        }
    }
}

// ---------- FBX biner ----------

enum Prop {
    Int(i64),
    Int32(i32),
    Num(f64),
    Text(Vec<u8>),
    Ints(Vec<i32>),
    Nums(Vec<f64>),
}

struct Node {
    name: String,
    props: Vec<Prop>,
    children: Vec<Node>,
}

fn node(name: &str, props: Vec<Prop>, children: Vec<Node>) -> Node {
    Node { name: name.to_string(), props, children }
}

fn text(s: &str) -> Prop {
    Prop::Text(s.as_bytes().to_vec())
}

fn value(name: &str, v: i32) -> Node {
    node(name, vec![Prop::Int32(v)], Vec::new())
}

fn word(name: &str, v: &str) -> Node {
    node(name, vec![text(v)], Vec::new())
}

impl Node {
    fn child(&self, name: &str) -> Option<&Node> {
        self.children.iter().find(|c| c.name == name)
    }

    fn write(&self, out: &mut Vec<u8>) {
        let start = out.len();
        out.extend_from_slice(&[0; 8]);
        let length_at = out.len();
        out.extend_from_slice(&[0; 4]);
        out.push(self.name.len() as u8);
        out.extend_from_slice(self.name.as_bytes());
        let props_start = out.len();
        for p in &self.props {
            match p {
                Prop::Int(v) => {
                    out.push(b'L');
                    out.extend_from_slice(&v.to_le_bytes());
                }
                Prop::Int32(v) => {
                    out.push(b'I');
                    out.extend_from_slice(&v.to_le_bytes());
                }
                Prop::Num(v) => {
                    out.push(b'D');
                    out.extend_from_slice(&v.to_le_bytes());
                }
                Prop::Text(s) => {
                    out.push(b'S');
                    out.extend_from_slice(&(s.len() as u32).to_le_bytes());
                    out.extend_from_slice(s);
                }
                Prop::Ints(list) => {
                    out.push(b'i');
                    for v in [list.len() as u32, 0, list.len() as u32 * 4] {
                        out.extend_from_slice(&v.to_le_bytes());
                    }
                    list.iter().for_each(|v| out.extend_from_slice(&v.to_le_bytes()));
                }
                Prop::Nums(list) => {
                    out.push(b'd');
                    for v in [list.len() as u32, 0, list.len() as u32 * 8] {
                        out.extend_from_slice(&v.to_le_bytes());
                    }
                    list.iter().for_each(|v| out.extend_from_slice(&v.to_le_bytes()));
                }
            }
        }
        let props_len = (out.len() - props_start) as u32;
        if !self.children.is_empty() {
            self.children.iter().for_each(|c| c.write(out));
            out.extend_from_slice(&[0; 13]);
        }
        let end = out.len() as u32;
        out[start..start + 4].copy_from_slice(&end.to_le_bytes());
        out[start + 4..start + 8].copy_from_slice(&(self.props.len() as u32).to_le_bytes());
        out[length_at..length_at + 4].copy_from_slice(&props_len.to_le_bytes());
    }
}

fn property(name: &str, kind: &str, values: &[f64]) -> Node {
    let mut props = vec![text(name), text(kind), text(""), text("A")];
    props.extend(values.iter().map(|&v| Prop::Num(v)));
    node("P", props, Vec::new())
}

fn int_property(name: &str, v: i32) -> Node {
    node("P", vec![text(name), text("int"), text("Integer"), text(""), Prop::Int32(v)], Vec::new())
}

fn vector(p: V3) -> [f64; 3] {
    [p.x as f64, p.y as f64, p.z as f64]
}

fn named(id: i64, name: &str, class: &str, kind: &str, children: Vec<Node>) -> Node {
    let mut full: Vec<u8> = name.bytes().filter(|&b| b >= 32).collect();
    full.extend_from_slice(&[0, 1]);
    full.extend_from_slice(class.as_bytes());
    node(class, vec![Prop::Int(id), Prop::Text(full), text(kind)], children)
}

/// FBX 7.4 biner: mesh, transform, dan warna material.
pub fn export_fbx(objects: &[Object]) -> Vec<u8> {
    let (mut items, mut links) = (Vec::new(), Vec::new());
    let link = |a: i64, b: i64| node("C", vec![text("OO"), Prop::Int(a), Prop::Int(b)], Vec::new());
    let mut count = 0;
    for (n, o) in objects.iter().filter(exportable).enumerate() {
        count += 1;
        let id = 1000 + n as i64 * 10;
        let mut indices = Vec::new();
        for f in &o.faces {
            for (k, &v) in f.iter().enumerate() {
                // Sudut terakhir tiap muka ditandai dengan bit terbalik.
                indices.push(if k + 1 == f.len() { !(v as i32) } else { v as i32 });
            }
        }
        let verts = o.verts.iter().flat_map(|&p| vector(p)).collect();
        let layer = node(
            "LayerElementMaterial",
            vec![Prop::Int32(0)],
            vec![value("Version", 101), word("Name", ""), word("MappingInformationType", "AllSame"), word("ReferenceInformationType", "IndexToDirect"), node("Materials", vec![Prop::Ints(vec![0])], Vec::new())],
        );
        let layers = node("Layer", vec![Prop::Int32(0)], vec![value("Version", 100), node("LayerElement", Vec::new(), vec![word("Type", "LayerElementMaterial"), value("TypedIndex", 0)])]);
        items.push(named(
            id,
            &o.name,
            "Geometry",
            "Mesh",
            vec![node("Vertices", vec![Prop::Nums(verts)], Vec::new()), node("PolygonVertexIndex", vec![Prop::Ints(indices)], Vec::new()), value("GeometryVersion", 124), layer, layers],
        ));
        let (t, r, s) = o.xf().decompose();
        let degrees = r.mul(180.0 / std::f32::consts::PI);
        let settings = node("Properties70", Vec::new(), vec![property("Lcl Translation", "Lcl Translation", &vector(t)), property("Lcl Rotation", "Lcl Rotation", &vector(degrees)), property("Lcl Scaling", "Lcl Scaling", &vector(s))]);
        items.push(named(id + 1, &o.name, "Model", "Mesh", vec![value("Version", 232), settings]));
        let m = o.material;
        let color = node("Properties70", Vec::new(), vec![property("DiffuseColor", "Color", &vector(m.rgb)), property("Opacity", "double", &[m.alpha as f64])]);
        items.push(named(id + 2, &o.name, "Material", "", vec![value("Version", 102), word("ShadingModel", "Phong"), color]));
        links.extend([link(id + 1, 0), link(id, id + 1), link(id + 2, id + 1)]);
    }
    let global = node(
        "GlobalSettings",
        Vec::new(),
        vec![
            value("Version", 1000),
            node(
                "Properties70",
                Vec::new(),
                vec![
                    int_property("UpAxis", 1),
                    int_property("UpAxisSign", 1),
                    int_property("FrontAxis", 2),
                    int_property("FrontAxisSign", 1),
                    int_property("CoordAxis", 0),
                    int_property("CoordAxisSign", 1),
                    // Satu satuan = 1 meter (100 cm).
                    node("P", vec![text("UnitScaleFactor"), text("double"), text("Number"), text(""), Prop::Num(100.0)], Vec::new()),
                ],
            ),
        ],
    );
    let types = ["Geometry", "Model", "Material"].map(|t| node("ObjectType", vec![text(t)], vec![value("Count", count)]));
    let mut definitions = vec![value("Version", 100), value("Count", count * 3)];
    definitions.extend(types);
    let top = [
        node("FBXHeaderExtension", Vec::new(), vec![value("FBXHeaderVersion", 1003), value("FBXVersion", 7400)]),
        global,
        node("Definitions", Vec::new(), definitions),
        node("Objects", Vec::new(), items),
        node("Connections", Vec::new(), links),
    ];
    let mut out = b"Kaydara FBX Binary  \x00\x1a\x00".to_vec();
    out.extend_from_slice(&7400u32.to_le_bytes());
    top.iter().for_each(|n| n.write(&mut out));
    out.extend_from_slice(&[0; 13]);
    out
}

struct Reader<'a> {
    data: &'a [u8],
    wide: bool,
    budget: usize,
}

impl Reader<'_> {
    fn bytes<const N: usize>(&self, at: &mut usize) -> Option<[u8; N]> {
        let out = self.data.get(*at..at.checked_add(N)?)?.try_into().ok()?;
        *at += N;
        Some(out)
    }

    fn size(&self, at: &mut usize) -> Option<usize> {
        if self.wide {
            Some(u64::from_le_bytes(self.bytes(at)?) as usize)
        } else {
            Some(u32::from_le_bytes(self.bytes(at)?) as usize)
        }
    }

    fn array(&mut self, at: &mut usize, width: usize) -> Option<Vec<u8>> {
        let count = u32::from_le_bytes(self.bytes(at)?) as usize;
        let encoding = u32::from_le_bytes(self.bytes(at)?);
        let length = u32::from_le_bytes(self.bytes(at)?) as usize;
        let raw = self.data.get(*at..at.checked_add(length)?)?;
        *at += length;
        let total = count.checked_mul(width)?;
        self.budget = self.budget.checked_sub(total)?;
        let out = if encoding == 1 { inflate(raw, total)? } else { raw.to_vec() };
        (out.len() == total).then_some(out)
    }

    /// Satu record; Some(None) = penanda akhir.
    fn node(&mut self, at: &mut usize, depth: u32) -> Option<Option<Node>> {
        let end = self.size(at)?;
        let count = self.size(at)?;
        let _length = self.size(at)?;
        let [name_len] = self.bytes::<1>(at)?;
        if end == 0 {
            return Some(None);
        }
        if depth > 16 || end > self.data.len() || end <= *at || count > MAX_ITEMS {
            return None;
        }
        let name = String::from_utf8_lossy(self.data.get(*at..*at + name_len as usize)?).into_owned();
        *at += name_len as usize;
        let mut props = Vec::new();
        for _ in 0..count {
            let [kind] = self.bytes::<1>(at)?;
            props.push(match kind {
                b'Y' => Prop::Int(i16::from_le_bytes(self.bytes(at)?) as i64),
                b'C' => Prop::Int(self.bytes::<1>(at)?[0] as i64),
                b'I' => Prop::Int(i32::from_le_bytes(self.bytes(at)?) as i64),
                b'L' => Prop::Int(i64::from_le_bytes(self.bytes(at)?)),
                b'F' => Prop::Num(f32::from_le_bytes(self.bytes(at)?) as f64),
                b'D' => Prop::Num(f64::from_le_bytes(self.bytes(at)?)),
                b'S' | b'R' => {
                    let n = u32::from_le_bytes(self.bytes(at)?) as usize;
                    let s = self.data.get(*at..at.checked_add(n)?)?.to_vec();
                    *at += n;
                    Prop::Text(s)
                }
                b'i' => Prop::Ints(self.array(at, 4)?.chunks_exact(4).map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect()),
                b'd' => Prop::Nums(self.array(at, 8)?.chunks_exact(8).map(|b| f64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])).collect()),
                b'f' => Prop::Nums(self.array(at, 4)?.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64).collect()),
                b'l' => {
                    self.array(at, 8)?;
                    Prop::Int(0)
                }
                b'b' => {
                    self.array(at, 1)?;
                    Prop::Int(0)
                }
                _ => return None,
            });
        }
        let mut children = Vec::new();
        while *at < end {
            match self.node(at, depth + 1)? {
                Some(c) => children.push(c),
                None => break,
            }
        }
        *at = end;
        Some(Some(Node { name, props, children }))
    }
}

fn int(p: Option<&Prop>) -> Option<i64> {
    match p? {
        Prop::Int(v) => Some(*v),
        Prop::Int32(v) => Some(*v as i64),
        _ => None,
    }
}

fn number(p: &Prop) -> Option<f64> {
    match p {
        Prop::Num(v) => Some(*v),
        Prop::Int(v) => Some(*v as f64),
        _ => None,
    }
}

/// Nilai pada Properties70 (angka setelah empat teks).
fn setting(n: &Node, name: &str) -> Option<Vec<f32>> {
    let list = n.child("Properties70")?;
    let p = list.children.iter().find(|p| matches!(p.props.first(), Some(Prop::Text(t)) if t == name.as_bytes()))?;
    Some(p.props.iter().skip(4).filter_map(number).map(|v| v as f32).collect())
}

fn setting3(n: &Node, name: &str, default: V3) -> V3 {
    setting(n, name).filter(|v| v.len() >= 3).map_or(default, |v| v3(v[0], v[1], v[2]))
}

pub fn import_fbx(data: &[u8]) -> Option<Vec<Object>> {
    if !data.starts_with(b"Kaydara FBX Binary") {
        return None;
    }
    let version = u32::from_le_bytes(data.get(23..27)?.try_into().ok()?);
    let mut reader = Reader { data, wide: version >= 7500, budget: 64 << 20 };
    let mut at = 27;
    let mut top = Vec::new();
    while at < data.len() {
        match reader.node(&mut at, 0)? {
            Some(n) => top.push(n),
            None => break,
        }
    }
    let find = |name: &str| top.iter().find(|n| n.name == name);
    let global = find("GlobalSettings");
    let number_of = |name: &str| global.and_then(|g| setting(g, name)).and_then(|v| v.first().copied());
    let unit = number_of("UnitScaleFactor").unwrap_or(1.0) / 100.0;
    let z_up = number_of("UpAxis") == Some(2.0);
    let items = find("Objects")?;
    let by_id: std::collections::HashMap<i64, &Node> = items.children.iter().filter_map(|n| Some((int(n.props.first())?, n))).collect();
    let links: Vec<(i64, i64)> = find("Connections")?.children.iter().filter_map(|c| Some((int(c.props.get(1))?, int(c.props.get(2))?))).collect();
    let local = |m: &Node| {
        let radians = |v: V3| v.mul(std::f32::consts::PI / 180.0);
        let pre = Affine::trs(V3::ZERO, radians(setting3(m, "PreRotation", V3::ZERO)), v3(1.0, 1.0, 1.0));
        let turn = Affine::trs(V3::ZERO, radians(setting3(m, "Lcl Rotation", V3::ZERO)), setting3(m, "Lcl Scaling", v3(1.0, 1.0, 1.0)));
        let mut out = pre.mul(&turn);
        out.t = setting3(m, "Lcl Translation", V3::ZERO);
        out
    };
    // Sumbu dan satuan berkas disesuaikan ke meter, Y ke atas.
    let mut base = Affine::trs(V3::ZERO, V3::ZERO, v3(unit, unit, unit));
    if z_up {
        base = Affine::trs(V3::ZERO, v3(-std::f32::consts::FRAC_PI_2, 0.0, 0.0), v3(unit, unit, unit));
    }
    let mut out = Vec::new();
    for &(child, parent) in &links {
        let (Some(geo), Some(model)) = (by_id.get(&child), by_id.get(&parent)) else { continue };
        if geo.name != "Geometry" || model.name != "Model" || out.len() > 500 {
            continue;
        }
        let Some(Prop::Nums(v)) = geo.child("Vertices").and_then(|n| n.props.first()) else { continue };
        let Some(Prop::Ints(idx)) = geo.child("PolygonVertexIndex").and_then(|n| n.props.first()) else { continue };
        let verts = v.chunks_exact(3).map(|c| v3(c[0] as f32, c[1] as f32, c[2] as f32)).collect();
        let (mut faces, mut face) = (Vec::new(), Vec::new());
        for &i in idx {
            face.push(if i < 0 { !i } else { i } as usize);
            if i < 0 {
                faces.push(std::mem::take(&mut face));
            }
        }
        let name = match model.props.get(1) {
            Some(Prop::Text(t)) => String::from_utf8_lossy(t.split(|&b| b == 0).next().unwrap_or(t)).into_owned(),
            _ => "FBX".into(),
        };
        let Some(mut o) = mesh_object(&name, verts, faces) else { continue };
        // Transform model beserta induk-induknya.
        let mut world = local(model);
        let mut id = parent;
        for _ in 0..32 {
            let Some(up) = links.iter().find(|l| l.0 == id && by_id.get(&l.1).is_some_and(|n| n.name == "Model")) else { break };
            world = local(by_id[&up.1]).mul(&world);
            id = up.1;
        }
        let material = links.iter().filter(|l| l.1 == parent).find_map(|l| by_id.get(&l.0).filter(|n| n.name == "Material"));
        if let Some(m) = material {
            o.material.rgb = setting3(m, "DiffuseColor", v3(0.8, 0.8, 0.8));
            o.material.alpha = setting(m, "Opacity").and_then(|v| v.first().copied()).unwrap_or(1.0).clamp(0.0, 1.0);
        }
        out.push(placed(o, base.mul(&world)));
    }
    (!out.is_empty()).then_some(out)
}
