//! Server MCP (Model Context Protocol): pesan JSON-RPC dan alat untuk adegan.
//! Hanya std, supaya bisa diuji tanpa jendela.

use super::formats::{quoted, Json};
use super::*;

/// Golongan alat, dipakai untuk izin dan undo.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Read,
    Edit,
    Delete,
    Render,
    Export,
}

pub struct Reply {
    pub text: String,
    /// Gambar PNG (hasil render).
    pub image: Option<Vec<u8>>,
}

impl Reply {
    pub fn text(text: impl Into<String>) -> Reply {
        Reply { text: text.into(), image: None }
    }
}

pub trait Host {
    fn call(&mut self, name: &str, args: &Json) -> Result<Reply, String>;
}

/// (nama, golongan, keterangan, properti skema, wajib)
pub const TOOLS: &[(&str, Kind, &str, &str, &str)] = &[
    ("get_scene", Kind::Read, "List every object (id, name, type, position, rotation in degrees, scale, color) and the timeline. Call this first.", "", ""),
    ("add_object", Kind::Edit, "pine/tree/rock/terrain/grass are natural-looking procedural meshes (seed changes the shape; terrain is 24 units wide). Add a primitive, light, camera or wind force field (blows along its local Z; objects with flexibility > 0 bend). Y is up. Primitives are about 2 units wide.", r##""type":{"type":"string","enum":["cube","plane","sphere","cylinder","cone","torus","light","sun","camera","wind","pine","tree","rock","terrain","grass"]},"name":{"type":"string"},"position":{"$ref":"v"},"rotation":{"$ref":"v"},"scale":{"$ref":"v"},"color":{"type":"string","description":"#rrggbb"},"seed":{"type":"integer"},"river":{"type":"number","description":"terrain only: river bed depth 0-3"}"##, r#""type""#),
    ("add_mesh", Kind::Edit, "Create a custom mesh. Faces list vertex indices, counter-clockwise seen from outside.", r##""name":{"type":"string"},"vertices":{"type":"array","items":{"type":"array","items":{"type":"number"}}},"faces":{"type":"array","items":{"type":"array","items":{"type":"integer"}}},"position":{"$ref":"v"},"color":{"type":"string"}"##, r#""vertices","faces""#),
    ("transform_object", Kind::Edit, "Set position, rotation (degrees) or scale of an object.", r##""object":{"type":"string","description":"name or id"},"position":{"$ref":"v"},"rotation":{"$ref":"v"},"scale":{"$ref":"v"}"##, r#""object""#),
    ("set_material", Kind::Edit, "Set color and surface of an object. For lights, color is the light color and power is brightness.", r##""object":{"type":"string"},"color":{"type":"string"},"metallic":{"type":"number"},"roughness":{"type":"number"},"alpha":{"type":"number"},"emission":{"type":"number"},"power":{"type":"number"},"wind":{"type":"number","description":"0-2, soft-body flexibility: how much the object bends in the wind (needs a wind object)"},"water":{"type":"number","description":"0-1 rippling water, 1-2 rapids with foam; flows along the object Z axis"},"volume":{"type":"number","description":"0 = solid surface, 0.05-5 = the object becomes a fog volume with this density (like Blender Principled Volume)"},"volume_noise":{"type":"number","description":"0-1"},"anisotropy":{"type":"number","description":"-0.9 to 0.9, volume scattering direction"},"strength":{"type":"number","description":"wind object strength"}"##, r#""object""#),
    ("set_environment", Kind::Edit, "Weather and atmosphere, visible in render and video. night: dark solid sky.", r##""fog":{"type":"number","description":"0-1"},"mist_height":{"type":"number","description":"0 = fog everywhere, else low valley fog up to this height"},"clouds":{"type":"number","description":"0-1"},"rain":{"type":"number","description":"0-1"},"fog_color":{"type":"string","description":"#rrggbb"},"night":{"type":"boolean"},"floor":{"type":"boolean"}"##, ""),
    ("set_keyframe", Kind::Edit, "Animate: store a keyframe for an object at a frame, optionally setting its transform first.", r##""object":{"type":"string"},"frame":{"type":"integer"},"position":{"$ref":"v"},"rotation":{"$ref":"v"},"scale":{"$ref":"v"}"##, r#""object","frame""#),
    ("delete_object", Kind::Delete, "Delete one object.", r#""object":{"type":"string"}"#, r#""object""#),
    ("undo", Kind::Edit, "Undo the last change.", "", ""),
    ("render_image", Kind::Render, "Render the scene and return a picture, to check your work. Optional orbit view: yaw and pitch in degrees, distance, target.", r##""width":{"type":"integer","description":"64 to 480"},"frame":{"type":"integer"},"yaw":{"type":"number"},"pitch":{"type":"number"},"distance":{"type":"number"},"target":{"$ref":"v"}"##, ""),
    ("export_model", Kind::Export, "Save the scene into the app's export folder.", r#""format":{"type":"string","enum":["glb","obj","stl","fbx"]}"#, r#""format""#),
];

pub fn kind(name: &str) -> Option<Kind> {
    TOOLS.iter().find(|t| t.0 == name).map(|t| t.1)
}

fn tool_list() -> String {
    let list: Vec<String> = TOOLS
        .iter()
        .map(|t| {
            let props = t.3.replace(r#"{"$ref":"v"}"#, r#"{"type":"array","items":{"type":"number"},"minItems":3,"maxItems":3}"#);
            format!(r#"{{"name":"{}","description":{},"inputSchema":{{"type":"object","properties":{{{props}}},"required":[{}]}}}}"#, t.0, quoted(t.2), t.4)
        })
        .collect();
    format!(r#"{{"tools":[{}]}}"#, list.join(","))
}

/// Teks JSON, termasuk baris baru.
pub fn json_text(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' | '\\' => {
                out.push('\\');
                out.push(c);
            }
            '\n' => out.push_str("\\n"),
            c if (c as u32) < 32 => out.push(' '),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub fn base64(data: &[u8]) -> String {
    const T: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, &b)| n | (b as u32) << (16 - 8 * i));
        for i in 0..4 {
            out.push(if i <= chunk.len() { T[(n >> (18 - 6 * i)) as usize & 63] as char } else { '=' });
        }
    }
    out
}

/// Menjawab satu pesan JSON-RPC. None = pemberitahuan (tanpa balasan).
pub fn handle(host: &mut dyn Host, body: &str) -> Option<String> {
    let error = |id: &str, code: i32, text: &str| Some(format!(r#"{{"jsonrpc":"2.0","id":{id},"error":{{"code":{code},"message":{}}}}}"#, json_text(text)));
    let Some(message) = Json::parse(body.as_bytes()) else { return error("null", -32700, "Parse error") };
    let id = match message.get("id") {
        Json::Num(n) => format!("{n}"),
        Json::Str(s) => json_text(s),
        _ => return None,
    };
    let params = message.get("params");
    let result = match message.get("method").text() {
        Some("initialize") => {
            let version = params.get("protocolVersion").text().unwrap_or("2025-06-18");
            format!(r#"{{"protocolVersion":{},"capabilities":{{"tools":{{}}}},"serverInfo":{{"name":"Xelo","version":"{}"}},"instructions":"Xelo is a 3D editor on the user's phone. Y is up. Call get_scene first and use render_image to check results."}}"#, json_text(version), option_env!("CARGO_PKG_VERSION").unwrap_or("0.4.0"))
        }
        Some("ping") => "{}".into(),
        Some("tools/list") => tool_list(),
        Some("tools/call") => {
            let name = params.get("name").text().unwrap_or("");
            if kind(name).is_none() {
                return error(&id, -32602, "Unknown tool");
            }
            match host.call(name, params.get("arguments")) {
                Ok(reply) => {
                    let mut content = format!(r#"{{"type":"text","text":{}}}"#, json_text(&reply.text));
                    if let Some(png) = reply.image {
                        content += &format!(r#",{{"type":"image","mimeType":"image/png","data":"{}"}}"#, base64(&png));
                    }
                    format!(r#"{{"content":[{content}]}}"#)
                }
                Err(e) => format!(r#"{{"content":[{{"type":"text","text":{}}}],"isError":true}}"#, json_text(&e)),
            }
        }
        _ => return error(&id, -32601, "Method not found"),
    };
    Some(format!(r#"{{"jsonrpc":"2.0","id":{id},"result":{result}}}"#))
}

// ---------- Alat adegan ----------

pub struct Stage<'a> {
    pub objects: &'a mut Vec<Object>,
    /// Pandangan bawaan untuk render.
    pub camera: Camera,
    pub backdrop: Backdrop,
    pub frame: f32,
    pub range: (u32, u32),
}

const LIMIT: f32 = 10_000.0;

fn number(v: &Json) -> Option<f32> {
    v.num().map(|n| n as f32).filter(|n| n.is_finite()).map(|n| n.clamp(-LIMIT, LIMIT))
}

fn vector(args: &Json, key: &str) -> Result<Option<V3>, String> {
    let value = args.get(key);
    if matches!(value, Json::Null) {
        return Ok(None);
    }
    let n: Vec<f32> = value.list().iter().filter_map(number).collect();
    if n.len() != 3 || value.list().len() != 3 {
        return Err(format!("'{key}' must be [x, y, z]"));
    }
    Ok(Some(v3(n[0], n[1], n[2])))
}

fn color(args: &Json) -> Result<Option<V3>, String> {
    hex_color(args, "color")
}

fn hex_color(args: &Json, key: &str) -> Result<Option<V3>, String> {
    let Some(text) = args.get(key).text() else { return Ok(None) };
    let hex = text.trim_start_matches('#');
    let value = u32::from_str_radix(hex, 16).ok().filter(|_| hex.len() == 6).ok_or("Colors must be #rrggbb")?;
    let part = |shift: u32| ((value >> shift) & 255) as f32 / 255.0;
    Ok(Some(v3(part(16), part(8), part(0))))
}

fn find(objects: &[Object], args: &Json) -> Result<usize, String> {
    let value = args.get("object");
    let found = match value {
        Json::Num(n) => objects.iter().position(|o| o.id as f64 == *n),
        Json::Str(s) => objects.iter().position(|o| o.name == *s).or_else(|| objects.iter().position(|o| Some(o.id) == s.parse().ok())),
        _ => None,
    };
    found.ok_or_else(|| "Object not found. Call get_scene for names and ids.".into())
}

fn place(o: &mut Object, args: &Json) -> Result<(), String> {
    let (p, r, s) = (vector(args, "position")?, vector(args, "rotation")?, vector(args, "scale")?);
    if let Some(p) = p {
        o.pos = p;
    }
    if let Some(r) = r {
        o.rot = v3(r.x.to_radians(), r.y.to_radians(), r.z.to_radians());
    }
    if let Some(s) = s {
        o.scale = s;
    }
    Ok(())
}

fn named(objects: &[Object], wanted: Option<&str>, base: &str) -> String {
    let base: String = wanted.unwrap_or(base).chars().filter(|c| !c.is_control()).take(40).collect();
    let mut name = base.clone();
    let mut n = 2;
    while objects.iter().any(|o| o.name == name) {
        name = format!("{base} {n}");
        n += 1;
    }
    name
}

fn insert(stage: &mut Stage, mut o: Object, args: &Json) -> Result<Reply, String> {
    if stage.objects.len() >= 500 {
        return Err("Too many objects (500)".into());
    }
    o.name = named(stage.objects, args.get("name").text(), &o.name);
    place(&mut o, args)?;
    if let Some(c) = color(args)? {
        o.material.rgb = c;
    }
    let i = push_object(stage.objects, o);
    let o = &stage.objects[i];
    Ok(Reply::text(format!("Added '{}' (id {})", o.name, o.id)))
}

fn describe(stage: &Stage) -> String {
    let t = |v: V3| format!("[{:.3}, {:.3}, {:.3}]", v.x, v.y, v.z);
    let mut out = format!("Frame {} (timeline {}-{}). Y is up.\n", stage.frame.round(), stage.range.0, stage.range.1);
    for o in stage.objects.iter() {
        let kind = match () {
            _ if o.light.is_some() => "light",
            _ if o.camera.is_some() => "camera",
            _ if o.armature.is_some() => "armature",
            _ if o.grease.is_some() => "grease",
            _ => "mesh",
        };
        let c = o.material.rgb;
        let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u8;
        let deg = v3(o.rot.x.to_degrees(), o.rot.y.to_degrees(), o.rot.z.to_degrees());
        out += &format!(
            "id {} '{}' {kind}: position {} rotation {} scale {} color #{:02x}{:02x}{:02x}",
            o.id, o.name, t(o.pos), t(deg), t(o.scale), byte(c.x), byte(c.y), byte(c.z)
        );
        if kind == "mesh" {
            out += &format!(" ({} verts)", o.verts.len());
        }
        if !o.keys.is_empty() {
            out += &format!(" keys {:?}", o.keys.iter().map(|k| k.0).collect::<Vec<_>>());
        }
        out.push('\n');
    }
    out
}

fn picture(stage: &Stage, args: &Json) -> Reply {
    let width = number(args.get("width")).unwrap_or(320.0).clamp(64.0, 480.0) as usize;
    let height = width * 9 / 16;
    let frame = number(args.get("frame")).unwrap_or(stage.frame).clamp(stage.range.0 as f32, stage.range.1 as f32);
    let mut objects = stage.objects.clone();
    for o in &mut objects {
        o.animate(frame);
    }
    update_parents(&mut objects);
    let shown: Vec<Object> = (0..objects.len())
        .map(|i| {
            let mut s = objects[i].clone();
            let mesh = evaluate(&objects, i);
            (s.verts, s.faces) = (mesh.verts, mesh.faces);
            s
        })
        .collect();
    let mut cam = stage.camera;
    let free = ["yaw", "pitch", "distance", "target"].iter().any(|k| !matches!(args.get(k), Json::Null));
    if free {
        cam.ortho = false;
        cam.zoom = 1.2;
        cam.yaw = number(args.get("yaw")).map_or(cam.yaw, f32::to_radians);
        cam.pitch = number(args.get("pitch")).map_or(cam.pitch, f32::to_radians);
        cam.dist = number(args.get("distance")).unwrap_or(cam.dist).clamp(0.5, 500.0);
        cam.target = vector(args, "target").ok().flatten().unwrap_or(cam.target);
    }
    let mut tracer = Tracer::new(&shown, cam, width, height);
    tracer.backdrop = stage.backdrop;
    for _ in 0..height {
        tracer.render_row();
    }
    Reply { text: format!("Frame {}, {width}x{height}", frame.round()), image: Some(png(width, height, &tracer.pixels)) }
}

/// Alat yang hanya memakai adegan. `undo` dan `export_model` ditangani aplikasi.
pub fn run(stage: &mut Stage, name: &str, args: &Json) -> Result<Reply, String> {
    match name {
        "get_scene" => Ok(Reply::text(describe(stage))),
        "add_object" => {
            let kind = args.get("type").text().unwrap_or("");
            let o = match kind {
                "cube" => Object::new(Shape::Cube),
                "plane" => Object::new(Shape::Plane),
                "sphere" => Object::new(Shape::Sphere),
                "cylinder" => Object::new(Shape::Cylinder),
                "cone" => Object::new(Shape::Cone),
                "torus" => Object::new(Shape::Torus),
                "light" => Object::new_light(false),
                "sun" => Object::new_light(true),
                "camera" => Object::new_camera(),
                "wind" => Object::new_wind(),
                "pine" | "tree" | "rock" | "terrain" | "grass" => {
                    let which = match kind {
                        "pine" => NatureKind::Pine,
                        "tree" => NatureKind::Tree,
                        "rock" => NatureKind::Rock,
                        "terrain" => NatureKind::Terrain,
                        _ => NatureKind::Grass,
                    };
                    let seed = number(args.get("seed")).map_or(stage.objects.len() as u32 * 7 + 1, |v| v as u32);
                    let mut o = nature::object(which, seed);
                    if let Some(depth) = number(args.get("river")) {
                        if let Some(n) = &mut o.nature {
                            n.river = depth.clamp(0.0, 3.0);
                        }
                        nature::build(&mut o);
                    }
                    o
                }
                _ => return Err("Unknown 'type'".into()),
            };
            insert(stage, o, args)
        }
        "add_mesh" => {
            let (verts, faces) = (args.get("vertices").list(), args.get("faces").list());
            if verts.is_empty() || faces.is_empty() || verts.len() > 20_000 || faces.len() > 20_000 {
                return Err("Need 1 to 20000 vertices and faces".into());
            }
            let mut o = Object::empty("Mesh");
            for v in verts {
                let n: Vec<f32> = v.list().iter().filter_map(number).collect();
                if n.len() != 3 {
                    return Err("Each vertex must be [x, y, z]".into());
                }
                o.verts.push(v3(n[0], n[1], n[2]));
            }
            for f in faces {
                let n: Vec<usize> = f.list().iter().filter_map(|x| x.num()).filter(|x| *x >= 0.0 && x.fract() == 0.0 && (*x as usize) < verts.len()).map(|x| x as usize).collect();
                if n.len() < 3 || n.len() > 64 || n.len() != f.list().len() {
                    return Err("Each face needs 3 to 64 valid vertex indices".into());
                }
                o.faces.push(n);
            }
            insert(stage, o, args)
        }
        "transform_object" => {
            let i = find(stage.objects, args)?;
            place(&mut stage.objects[i], args)?;
            Ok(Reply::text("Transformed"))
        }
        "set_environment" => {
            let fog = hex_color(args, "fog_color")?;
            let b = &mut stage.backdrop;
            b.fog_color = fog.unwrap_or(b.fog_color);
            let set = |slot: &mut f32, key: &str, max: f32| *slot = number(args.get(key)).map_or(*slot, |v| v.clamp(0.0, max));
            set(&mut b.fog, "fog", 1.0);
            set(&mut b.mist, "mist_height", 10.0);
            set(&mut b.clouds, "clouds", 1.0);
            set(&mut b.rain, "rain", 1.0);
            if let Json::Bool(night) = args.get("night") {
                b.solid = *night;
                if *night {
                    b.color = v3(0.05, 0.065, 0.11);
                }
            }
            if let Json::Bool(floor) = args.get("floor") {
                b.floor = *floor;
            }
            Ok(Reply::text("Environment updated"))
        }
        "set_material" => {
            let i = find(stage.objects, args)?;
            let c = color(args)?;
            let o = &mut stage.objects[i];
            let m = &mut o.material;
            m.rgb = c.unwrap_or(m.rgb);
            let set = |slot: &mut f32, key: &str, max: f32| *slot = number(args.get(key)).map_or(*slot, |v| v.clamp(0.0, max));
            set(&mut m.metallic, "metallic", 1.0);
            set(&mut m.roughness, "roughness", 1.0);
            set(&mut m.alpha, "alpha", 1.0);
            set(&mut m.emission, "emission", 20.0);
            if let Some(light) = &mut o.light {
                set(&mut light.power, "power", 1000.0);
            }
            set(&mut o.sway, "wind", 2.0);
            set(&mut o.water, "water", 2.0);
            set(&mut o.volume, "volume", 5.0);
            set(&mut o.volume_noise, "volume_noise", 1.0);
            if let Some(a) = number(args.get("anisotropy")) {
                o.volume_aniso = a.clamp(-0.9, 0.9);
            }
            if let (Some(_), Some(v)) = (o.wind, number(args.get("strength"))) {
                o.wind = Some(v.clamp(-20.0, 20.0));
            }
            Ok(Reply::text("Material updated"))
        }
        "set_keyframe" => {
            let i = find(stage.objects, args)?;
            let frame = number(args.get("frame")).ok_or("'frame' is required")?;
            if frame < stage.range.0 as f32 || frame > stage.range.1 as f32 {
                return Err(format!("'frame' must be {}-{}", stage.range.0, stage.range.1));
            }
            let o = &mut stage.objects[i];
            o.animate(frame);
            place(o, args)?;
            o.set_key(frame.round() as u32);
            o.animate(stage.frame);
            Ok(Reply::text(format!("Key stored at frame {}", frame.round())))
        }
        "delete_object" => {
            let i = find(stage.objects, args)?;
            let gone = stage.objects.remove(i);
            for o in stage.objects.iter_mut().filter(|o| o.parent == Some(gone.id)) {
                o.parent = None;
                o.parent_inv = Affine::IDENTITY;
            }
            Ok(Reply::text(format!("Deleted '{}'", gone.name)))
        }
        "render_image" => Ok(picture(stage, args)),
        _ => Err("Unknown tool".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Test(Vec<Object>);
    impl Host for Test {
        fn call(&mut self, name: &str, args: &Json) -> Result<Reply, String> {
            let camera = Camera { yaw: 0.7, pitch: 0.5, dist: 10.0, target: V3::ZERO, ortho: false, zoom: 1.2 };
            run(&mut Stage { objects: &mut self.0, camera, backdrop: Backdrop::default(), frame: 1.0, range: (1, 120) }, name, args)
        }
    }

    fn call(t: &mut Test, name: &str, args: &str) -> String {
        handle(t, &format!(r#"{{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{{"name":"{name}","arguments":{args}}}}}"#)).unwrap()
    }

    #[test]
    fn protokol_mcp() {
        let mut t = Test(Vec::new());
        let hello = handle(&mut t, r#"{"jsonrpc":"2.0","id":"a","method":"initialize","params":{"protocolVersion":"2025-03-26"}}"#).unwrap();
        assert!(hello.contains(r#""id":"a""#) && hello.contains("2025-03-26"));
        assert!(handle(&mut t, r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#).is_none());
        let list = handle(&mut t, r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#).unwrap();
        let list = Json::parse(list.as_bytes()).unwrap();
        assert_eq!(list.get("result").get("tools").list().len(), TOOLS.len());
        assert!(handle(&mut t, "bukan json").unwrap().contains("-32700"));
        assert!(call(&mut t, "tidak_ada", "{}").contains("-32602"));
        assert_eq!(base64(b"Ma"), "TWE=");
    }

    #[test]
    fn alat_adegan() {
        let mut t = Test(Vec::new());
        assert!(call(&mut t, "add_object", r##"{"type":"cube","name":"Meja","position":[0,1,0],"rotation":[0,90,0],"color":"#ff0000"}"##).contains("Meja"));
        assert!((t.0[0].rot.y - std::f32::consts::FRAC_PI_2).abs() < 1e-5);
        call(&mut t, "set_keyframe", r#"{"object":"Meja","frame":30,"position":[3,1,0]}"#);
        assert_eq!(t.0[0].keys.len(), 1);
        assert!(call(&mut t, "add_mesh", r#"{"vertices":[[0,0,0],[1,0,0],[0,1,0]],"faces":[[0,1,9]]}"#).contains("isError"));
        assert!(call(&mut t, "add_mesh", r#"{"vertices":[[0,0,0],[1,0,0],[0,1,0]],"faces":[[0,1,2]]}"#).contains("Added"));
        assert!(call(&mut t, "get_scene", "{}").contains("Meja"));
        let picture = call(&mut t, "render_image", r#"{"width":64}"#);
        assert!(picture.contains("image/png") && picture.contains("iVBOR"));
        call(&mut t, "set_material", r#"{"object":"Meja","wind":1,"water":0.5}"#);
        assert_eq!((t.0[0].sway, t.0[0].water), (1.0, 0.5));
        assert!(call(&mut t, "set_environment", r##"{"rain":0.5,"night":true,"fog_color":"#88aaff"}"##).contains("updated"));
        call(&mut t, "delete_object", r#"{"object":"Meja"}"#);
        assert_eq!(t.0.len(), 1);
    }
}
