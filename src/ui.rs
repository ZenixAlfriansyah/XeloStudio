//! Antarmuka bergaya Blender: bar atas, header, toolbar, outliner, properti,
//! timeline, status bar, menu, dan keypad.

use crate::anim::AnimAct;
use crate::app::*;
use crate::extra::Format;
use crate::icons::{self, Icon};
use crate::scene::*;
use crate::studio::{Editor, PaintTool};
use macroquad::prelude::*;

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0)
}

pub const BAR: Color = rgb(35, 35, 35);
pub const HEADER: Color = rgb(48, 48, 48);
pub const PANEL: Color = rgb(56, 56, 56);
pub const OUTLINE: Color = rgb(40, 40, 40);
pub const WIDGET: Color = rgb(84, 84, 84);
pub const FIELD: Color = rgb(70, 70, 70);
pub const BLUE_ON: Color = rgb(71, 114, 179);
pub const ROW_ON: Color = rgb(51, 77, 128);
pub const TEXT: Color = rgb(230, 230, 230);
pub const DIM: Color = rgb(160, 160, 160);
pub const ACTIVE_TEXT: Color = rgb(255, 175, 65);

/// Masukan sentuh untuk satu frame.
pub struct Input {
    pub tap: Option<Vec2>,
}

impl Input {
    pub fn hit(&self, r: Rect) -> bool {
        self.tap.is_some_and(|p| r.contains(p))
    }
}

pub struct Layout {
    pub top: Rect,
    pub header: Rect,
    pub view: Rect,
    pub timeline: Rect,
    pub status: Rect,
    pub outliner: Rect,
    pub properties: Rect,
}

pub fn layout(u: f32) -> Layout {
    let (w, h) = (screen_width(), screen_height());
    let side = 190.0 * u;
    let left = w - side;
    let (top, header, timeline, status) = (22.0 * u, 22.0 * u, 36.0 * u, 13.0 * u);
    let view = Rect::new(0.0, top + header, left, h - top - header - timeline - status);
    let outliner = Rect::new(left, top, side, 94.0 * u);
    Layout {
        top: Rect::new(0.0, 0.0, w, top),
        header: Rect::new(0.0, top, left, header),
        view,
        timeline: Rect::new(0.0, view.y + view.h, left, timeline),
        status: Rect::new(0.0, h - status, w, status),
        outliner,
        properties: Rect::new(left, top + outliner.h, side, h - status - top - outliner.h),
    }
}

pub fn panel(r: Rect, color: Color) {
    draw_rectangle(r.x, r.y, r.w, r.h, color);
}

/// Kotak bersudut tumpul.
pub fn rounded(r: Rect, radius: f32, color: Color) {
    let k = radius.min(r.w / 2.0).min(r.h / 2.0);
    draw_rectangle(r.x + k, r.y, r.w - 2.0 * k, r.h, color);
    draw_rectangle(r.x, r.y + k, k, r.h - 2.0 * k, color);
    draw_rectangle(r.x + r.w - k, r.y + k, k, r.h - 2.0 * k, color);
    for (x, y) in [(r.x + k, r.y + k), (r.x + r.w - k, r.y + k), (r.x + k, r.y + r.h - k), (r.x + r.w - k, r.y + r.h - k)] {
        draw_circle(x, y, k, color);
    }
}

pub fn label(text: &str, x: f32, y: f32, size: f32, color: Color) {
    draw_text(text, x.round(), y.round(), size.round(), color);
}

fn width_of(text: &str, size: f32) -> f32 {
    measure_text(text, None, size.round() as u16, 1.0).width
}

/// Tulisan di tengah `r`; dikecilkan bila tidak muat.
pub fn centered(text: &str, r: Rect, mut size: f32, color: Color) {
    let room = r.w - size * 0.5;
    if width_of(text, size) > room {
        size *= room / width_of(text, size);
    }
    label(text, r.x + (r.w - width_of(text, size)) / 2.0, r.y + r.h / 2.0 + size * 0.36, size, color);
}

fn base_size(u: f32) -> f32 {
    10.5 * u
}

/// Menggambar tombol; true bila diketuk.
pub fn button(input: &Input, r: Rect, text: &str, on: bool) -> bool {
    let u = screen_height() / 400.0;
    rounded(Rect::new(r.x + 1.0, r.y + 1.0, r.w - 2.0, r.h - 2.0), 3.0 * u, if on { BLUE_ON } else { WIDGET });
    centered(text, r, base_size(u).min(r.h * 0.6), TEXT);
    input.hit(r)
}

fn icon_button(input: &Input, r: Rect, icon: Icon, on: bool) -> bool {
    let u = screen_height() / 400.0;
    rounded(Rect::new(r.x + 1.0, r.y + 1.0, r.w - 2.0, r.h - 2.0), 3.0 * u, if on { BLUE_ON } else { WIDGET });
    icons::draw(icon, r.center(), r.w.min(r.h) * 0.3, TEXT);
    input.hit(r)
}

/// Tulisan menu tanpa latar; disorot bila terbuka.
fn flat_button(input: &Input, r: Rect, text: &str, on: bool) -> bool {
    let u = screen_height() / 400.0;
    if on {
        rounded(Rect::new(r.x, r.y + 2.0 * u, r.w, r.h - 4.0 * u), 3.0 * u, WIDGET);
    }
    centered(text, r, base_size(u), TEXT);
    input.hit(r)
}

fn toggle_menu(app: &mut App, menu: Menu) {
    app.menu = if app.menu == Some(menu) { None } else { Some(menu) };
}

// ---------- Bar atas ----------

/// Posisi tombol menu, dipakai juga untuk menaruh menu tarik-turun.
fn menu_button(menu: Menu, l: &Layout, app: &App, u: f32) -> Rect {
    let top = |x: f32| Rect::new(x * u, l.top.y, 34.0 * u, l.top.h);
    match menu {
        Menu::File => top(24.0),
        Menu::Edit => top(58.0),
        Menu::Add => top(92.0),
        Menu::Mode => Rect::new(4.0 * u, l.header.y, 92.0 * u, l.header.h),
        Menu::Object => {
            let x = if app.mode_now() == Mode::Object { 100.0 } else { 0.0 };
            Rect::new(x * u, l.header.y, 46.0 * u, l.header.h)
        }
    }
}

fn workspace(app: &App) -> usize {
    match app.mode_now() {
        _ if app.render.is_some() => 7,
        _ if app.editor == Editor::Uv => 3,
        _ if app.editor == Editor::Nodes && app.geo_view => 9,
        _ if app.editor == Editor::Nodes => 6,
        _ if app.editor == Editor::Graph || app.tab == Tab::Anim => 8,
        Mode::Sculpt => 2,
        Mode::Paint => 4,
        Mode::Edit => 1,
        Mode::Pose | Mode::Weight => 8,
        Mode::Object if app.tab == Tab::Material => 5,
        Mode::Object | Mode::Draw => 0,
    }
}

pub fn top_bar(app: &mut App, input: &Input, l: &Layout, u: f32) {
    panel(l.top, BAR);
    icons::draw(Icon::Logo, vec2(13.0 * u, l.top.h / 2.0), 7.0 * u, TEXT);
    if input.hit(Rect::new(0.0, l.top.y, 24.0 * u, l.top.h)) {
        app.go_home();
    }
    for (menu, name) in [(Menu::File, "File"), (Menu::Edit, "Edit"), (Menu::Add, "Add")] {
        if flat_button(input, menu_button(menu, l, app, u), name, app.menu == Some(menu)) {
            toggle_menu(app, menu);
        }
    }
    let now = workspace(app);
    let mut x = 136.0 * u;
    let spaces = [("Layout", 48.0), ("Modeling", 58.0), ("Sculpting", 62.0), ("UV", 28.0), ("Paint", 40.0), ("Shading", 52.0), ("Nodes", 44.0), ("Rendering", 62.0), ("Animation", 58.0), ("Geo", 30.0)];
    for (i, (name, w)) in spaces.into_iter().enumerate() {
        let r = Rect::new(x, l.top.y + 3.0 * u, w * u, l.top.h - 3.0 * u);
        if i == now {
            rounded(r, 4.0 * u, HEADER);
            panel(Rect::new(r.x, r.y + r.h - 4.0 * u, r.w, 4.0 * u), HEADER);
        }
        centered(name, r, base_size(u), if i == now { TEXT } else { DIM });
        x += w * u;
        if !input.hit(r) {
            continue;
        }
        app.menu = None;
        if i != 7 {
            app.render = None;
        }
        match i {
            0 => {
                app.set_mode(Mode::Object);
                app.tab = Tab::Object;
            }
            1 => {
                app.set_mode(Mode::Edit);
                app.tab = Tab::Mesh;
            }
            2 => app.set_mode(Mode::Sculpt),
            3 => {
                app.set_mode(Mode::Object);
                app.editor = Editor::Uv;
                app.tab = Tab::Paint;
            }
            4 => app.set_mode(Mode::Paint),
            5 => {
                app.set_mode(Mode::Object);
                app.tab = Tab::Material;
                app.wire = false;
            }
            6 => app.open_nodes(),
            9 => app.open_geometry(),
            8 => {
                app.set_mode(Mode::Object);
                app.editor = Editor::Graph;
                app.tab = Tab::Anim;
            }
            _ => {
                app.set_mode(Mode::Object);
                app.act(Act::Render, l.view);
            }
        }
        app.scroll = 0.0;
    }
    let right = l.top.w;
    if icon_button(input, Rect::new(right - 52.0 * u, l.top.y + u, 24.0 * u, l.top.h - 2.0 * u), Icon::Undo, false) {
        app.history(true);
    }
    if icon_button(input, Rect::new(right - 26.0 * u, l.top.y + u, 24.0 * u, l.top.h - 2.0 * u), Icon::Redo, false) {
        app.history(false);
    }
}

// ---------- Header viewport ----------

fn mode_name(mode: Mode) -> &'static str {
    match mode {
        Mode::Object => "Object Mode",
        Mode::Edit => "Edit Mode",
        Mode::Sculpt => "Sculpt Mode",
        Mode::Paint => "Texture Paint",
        Mode::Pose => "Pose Mode",
        Mode::Weight => "Weight Paint",
        Mode::Draw => "Draw Mode",
    }
}

pub fn header(app: &mut App, input: &Input, l: &Layout, u: f32) {
    panel(l.header, HEADER);
    let (y, h) = (l.header.y + 2.0 * u, l.header.h - 4.0 * u);
    let r = menu_button(Menu::Mode, l, app, u);
    let r = Rect::new(r.x, y, r.w, h);
    rounded(r, 3.0 * u, OUTLINE);
    centered(mode_name(app.mode_now()), Rect::new(r.x, r.y, r.w - 10.0 * u, r.h), base_size(u), TEXT);
    draw_triangle(vec2(r.x + r.w - 12.0 * u, y + 7.0 * u), vec2(r.x + r.w - 5.0 * u, y + 7.0 * u), vec2(r.x + r.w - 8.5 * u, y + 11.0 * u), DIM);
    if input.hit(r) {
        toggle_menu(app, Menu::Mode);
    }

    let at = |x: f32, w: f32| Rect::new(x * u, y, w * u, h);
    match app.mode_now() {
        Mode::Object => {
            if flat_button(input, menu_button(Menu::Object, l, app, u), "Object", app.menu == Some(Menu::Object)) {
                toggle_menu(app, Menu::Object);
            }
        }
        Mode::Edit if app.armature_active() => {
            if button(input, at(100.0, 56.0), "Extrude", false) {
                app.act(Act::Anim(AnimAct::ExtrudeBone), l.view);
            }
            if button(input, at(158.0, 48.0), "Hapus", false) {
                app.act(Act::Anim(AnimAct::RemoveBone), l.view);
            }
        }
        Mode::Draw => {
            if button(input, at(100.0, 22.0), "-", false) {
                app.act(Act::StepLine(0.8), l.view);
            }
            if button(input, at(122.0, 68.0), &format!("Tebal {:.3}", app.line_radius), false) {
                app.open_pad(Field::LineRadius);
            }
            if button(input, at(190.0, 22.0), "+", false) {
                app.act(Act::StepLine(1.25), l.view);
            }
            if button(input, at(216.0, 72.0), "Frame baru", false) {
                app.act(Act::GreaseFrame(false), l.view);
            }
            if button(input, at(290.0, 72.0), "Salin frame", false) {
                app.act(Act::GreaseFrame(true), l.view);
            }
        }
        Mode::Pose => {
            if button(input, at(100.0, 62.0), "Reset pose", false) {
                app.act(Act::Anim(AnimAct::ResetPose), l.view);
            }
        }
        Mode::Weight => {
            if button(input, at(100.0, 64.0), &format!("Tulang {}", app.anim.bone + 1), false) {
                app.act(Act::Anim(AnimAct::StepBone(1)), l.view);
            }
            if button(input, at(166.0, 22.0), if app.invert { "-" } else { "+" }, app.invert) {
                app.invert = !app.invert;
            }
            if button(input, at(192.0, 68.0), &format!("Radius {:.2}", app.brush_radius), false) {
                app.open_pad(Field::BrushRadius);
            }
            if button(input, at(262.0, 68.0), &format!("Kuat {:.2}", app.brush_power), false) {
                app.open_pad(Field::BrushStrength);
            }
        }
        Mode::Edit => {
            for (k, (icon, mode)) in [(Icon::Vertex, SelectMode::Vertex), (Icon::Edge, SelectMode::Edge), (Icon::Face, SelectMode::Face)].into_iter().enumerate() {
                if icon_button(input, at(100.0 + k as f32 * 22.0, 22.0), icon, app.mode == mode) {
                    app.mode = mode;
                    app.deselect();
                }
            }
        }
        Mode::Paint => {
            let c = app.paint_color;
            rounded(at(100.0, 28.0), 3.0 * u, Color::new(c.x, c.y, c.z, 1.0));
            if button(input, at(130.0, 68.0), &format!("Radius {:.2}", app.paint_radius), false) {
                app.open_pad(Field::PaintRadius);
            }
            if button(input, at(200.0, 68.0), &format!("Kuat {:.2}", app.paint_strength), false) {
                app.open_pad(Field::PaintStrength);
            }
        }
        Mode::Sculpt => {
            for (axis, name) in ["X", "Y", "Z"].into_iter().enumerate() {
                if button(input, at(100.0 + axis as f32 * 19.0, 19.0), name, app.mirror[axis]) {
                    app.act(Act::Symmetry(axis), l.view);
                }
            }
            if button(input, at(160.0, 22.0), if app.invert { "-" } else { "+" }, app.invert) {
                app.invert = !app.invert;
            }
            if button(input, at(186.0, 68.0), &format!("Radius {:.2}", app.brush_radius), false) {
                app.open_pad(Field::BrushRadius);
            }
            if button(input, at(256.0, 68.0), &format!("Kuat {:.2}", app.brush_power), false) {
                app.open_pad(Field::BrushStrength);
            }
        }
    }

    // Tombol di sisi kanan header.
    let mut x = l.header.w - 2.0 * u;
    let mut next = |w: f32| {
        x -= w * u;
        Rect::new(x, y, w * u, h)
    };
    if icon_button(input, next(22.0), Icon::Wire, app.wire) {
        app.wire = !app.wire;
        app.rendered = false;
    }
    if icon_button(input, next(22.0), Icon::Material, app.rendered) {
        app.rendered = !app.rendered;
        app.wire = false;
        app.message = if app.rendered { "Viewport: Rendered".into() } else { "Viewport: Solid".into() };
    }
    if matches!(app.mode_now(), Mode::Sculpt | Mode::Paint | Mode::Weight | Mode::Draw) || app.editor != Editor::View {
        return;
    }
    if icon_button(input, next(22.0), Icon::Proportional, app.proportional) {
        app.proportional = !app.proportional;
    }
    let snap = match app.snap {
        Snap::Off => "Off",
        Snap::Grid => "Grid",
        Snap::Vertex => "Titik",
    };
    let r = next(46.0);
    if button(input, r, &format!("   {snap}"), app.snap != Snap::Off) {
        app.act(Act::CycleSnap, l.view);
    }
    icons::draw(Icon::Snap, vec2(r.x + 10.0 * u, r.y + r.h / 2.0), 5.0 * u, TEXT);
    if button(input, next(32.0), "123", false) {
        app.open_pad(Field::Apply);
    }
    if button(input, next(42.0), ["Global", "Sumbu X", "Sumbu Y", "Sumbu Z"][app.axis], app.axis != 0) {
        app.axis = (app.axis + 1) % 4;
    }
    if button(input, next(32.0), "Semua", false) {
        app.select_all();
    }
    if button(input, next(32.0), "Multi", app.multi) {
        app.multi = !app.multi;
    }
}

// ---------- Toolbar dan navigasi di atas viewport ----------

enum ToolKind {
    Tool(Tool),
    Run(Act),
    Brush(Brush),
    Paint(PaintTool),
    Erase(bool),
}

fn tools(app: &App) -> Vec<(Icon, &'static str, ToolKind)> {
    use ToolKind::*;
    if app.mode_now() == Mode::Sculpt {
        let icons = [Icon::Draw, Icon::Smooth, Icon::Grab, Icon::Inflate, Icon::Flatten, Icon::Crease, Icon::Pinch, Icon::Mask];
        return BRUSHES.into_iter().zip(icons).map(|(b, i)| (i, b.name(), Brush(b))).collect();
    }
    if app.mode_now() == Mode::Paint {
        return vec![
            (Icon::Draw, "Brush", Paint(PaintTool::Brush)),
            (Icon::Erase, "Erase", Paint(PaintTool::Erase)),
            (Icon::Fill, "Fill", Paint(PaintTool::Fill)),
            (Icon::Picker, "Pick", Paint(PaintTool::Pick)),
        ];
    }
    if app.mode_now() == Mode::Draw {
        return vec![(Icon::Draw, "Pensil", Erase(false)), (Icon::Erase, "Hapus", Erase(true))];
    }
    if app.mode_now() == Mode::Weight {
        return vec![(Icon::Draw, "Weight", Tool(crate::app::Tool::Weight))];
    }
    let mut out = vec![
        (Icon::Select, "Select", Tool(crate::app::Tool::Select)),
        (Icon::Cursor, "Cursor", Tool(crate::app::Tool::Cursor)),
        (Icon::Move, "Move", Tool(crate::app::Tool::Move)),
        (Icon::Rotate, "Rotate", Tool(crate::app::Tool::Rotate)),
        (Icon::Scale, "Scale", Tool(crate::app::Tool::Scale)),
        (Icon::Xform, "Xform", Tool(crate::app::Tool::Xform)),
    ];
    if app.editing_bones() {
        out.push((Icon::Extrude, "Extrude", Run(Act::Extrude)));
    } else if app.mode_now() == Mode::Edit {
        out.extend([
            (Icon::Extrude, "Extrude", Run(Act::Extrude)),
            (Icon::Inset, "Inset", Run(Act::Inset)),
            (Icon::Bevel, "Bevel", Run(Act::Bevel)),
            (Icon::LoopCut, "Loop Cut", Run(Act::LoopCut)),
            (Icon::Knife, "Knife", Tool(crate::app::Tool::Knife)),
        ]);
    }
    out
}

const TOOL_W: f32 = 34.0;
const TOOL_H: f32 = 30.0;

/// Tinggi tombol alat; mengecil bila daftarnya tidak muat di viewport.
fn tool_height(count: usize, view: Rect, u: f32) -> f32 {
    (TOOL_H * u).min((view.h - 8.0 * u) / count.max(1) as f32)
}

fn tool_area(app: &App, view: Rect, u: f32) -> Rect {
    let count = tools(app).len();
    Rect::new(view.x + 5.0 * u, view.y + 4.0 * u, TOOL_W * u, count as f32 * tool_height(count, view, u))
}

const NAV: [Icon; 3] = [Icon::Camera, Icon::Ortho, Icon::Focus];

fn gizmo_center(view: Rect, u: f32) -> Vec2 {
    vec2(view.x + view.w - 32.0 * u, view.y + 32.0 * u)
}

fn nav_button(view: Rect, k: usize, u: f32) -> Rect {
    Rect::new(view.x + view.w - 28.0 * u, view.y + (66.0 + k as f32 * 27.0) * u, 24.0 * u, 24.0 * u)
}

/// Apakah titik berada di atas kontrol yang mengambang di viewport.
pub fn floating(app: &App, l: &Layout, p: Vec2, u: f32) -> bool {
    tool_area(app, l.view, u).contains(p) || p.distance(gizmo_center(l.view, u)) < 30.0 * u || (0..NAV.len()).any(|k| nav_button(l.view, k, u).contains(p))
}

pub fn tool_bar(app: &mut App, input: &Input, l: &Layout, u: f32) {
    let area = tool_area(app, l.view, u);
    let mut chosen = None;
    let list = tools(app);
    let h = tool_height(list.len(), l.view, u);
    for (k, (icon, name, kind)) in list.into_iter().enumerate() {
        let r = Rect::new(area.x, area.y + k as f32 * h, area.w, h);
        let on = match kind {
            ToolKind::Tool(t) => app.tool == t,
            ToolKind::Brush(b) => app.brush == b,
            ToolKind::Paint(p) => app.paint_tool == p,
            ToolKind::Run(_) => false,
            ToolKind::Erase(e) => app.erasing == e,
        };
        rounded(Rect::new(r.x, r.y + 0.5 * u, r.w, r.h - u), 4.0 * u, if on { BLUE_ON } else { Color::new(0.2, 0.2, 0.2, 0.92) });
        let fit = h / (TOOL_H * u);
        icons::draw(icon, vec2(r.x + r.w / 2.0, r.y + 11.0 * u * fit), 7.5 * u * fit, TEXT);
        centered(name, Rect::new(r.x, r.y + 19.0 * u * fit, r.w, 10.0 * u * fit), 7.0 * u, TEXT);
        if input.hit(r) {
            chosen = Some(kind);
        }
    }
    match chosen {
        Some(ToolKind::Tool(t)) => app.tool = t,
        Some(ToolKind::Brush(b)) => app.brush = b,
        Some(ToolKind::Run(act)) => app.act(act, l.view),
        Some(ToolKind::Paint(p)) => app.paint_tool = p,
        Some(ToolKind::Erase(e)) => app.erasing = e,
        None => {}
    }
}

/// Gizmo sumbu dan tombol bulat di kanan atas viewport.
pub fn navigation(app: &mut App, input: &Input, l: &Layout, u: f32) {
    let c = gizmo_center(l.view, u);
    let axes = [(v3(1.0, 0.0, 0.0), rgb(246, 54, 82), "X"), (v3(0.0, 1.0, 0.0), rgb(112, 164, 28), "Y"), (v3(0.0, 0.0, 1.0), rgb(47, 132, 227), "Z")];
    let mut ends = Vec::new();
    for (axis, color, name) in axes {
        for sign in [1.0f32, -1.0] {
            let v = app.cam.view(axis.mul(sign));
            ends.push((v.z, c + vec2(v.x, -v.y) * (20.0 * u), color, name, axis.mul(sign)));
        }
    }
    ends.sort_by(|a, b| a.0.total_cmp(&b.0));
    for &(_, end, color, name, axis) in &ends {
        if axis.x + axis.y + axis.z > 0.0 {
            draw_line(c.x, c.y, end.x, end.y, 2.0 * u, color);
            draw_circle(end.x, end.y, 6.5 * u, color);
            centered(name, Rect::new(end.x - 6.0 * u, end.y - 6.0 * u, 12.0 * u, 12.0 * u), 9.0 * u, BLACK);
        } else {
            draw_circle(end.x, end.y, 4.5 * u, Color::new(color.r, color.g, color.b, 0.55));
        }
    }
    // Ketuk bola sumbu untuk melihat dari arah itu (yang terdepan menang).
    if let Some(p) = input.tap {
        if let Some(&(.., axis)) = ends.iter().rev().find(|e| e.1.distance(p) < 9.0 * u) {
            app.leave_camera();
            (app.cam.yaw, app.cam.pitch) = if axis.y != 0.0 { (0.0, axis.y * 1.5708) } else { (axis.x.atan2(axis.z), 0.0) };
        }
    }
    for (k, icon) in NAV.into_iter().enumerate() {
        let r = nav_button(l.view, k, u);
        let on = match icon {
            Icon::Camera => app.view_camera.is_some(),
            Icon::Ortho => app.cam.ortho,
            _ => false,
        };
        draw_circle(r.center().x, r.center().y, 11.5 * u, if on { BLUE_ON } else { Color::new(0.16, 0.16, 0.16, 0.8) });
        icons::draw(icon, r.center(), 6.5 * u, TEXT);
        if !input.hit(r) {
            continue;
        }
        match icon {
            Icon::Camera => {
                if app.view_camera.is_some() {
                    app.leave_camera();
                } else if let Some(id) = app.objects.iter().find(|o| o.camera.is_some() && o.visible).map(|o| o.id) {
                    app.view_camera = Some(id);
                } else {
                    app.message = "Tambahkan kamera dulu".into();
                }
            }
            Icon::Ortho => app.cam.ortho = !app.cam.ortho,
            _ => {
                app.leave_camera();
                app.cam.target = app.active().map_or(app.cursor, |o| o.xf().t);
            }
        }
    }
}

/// Keterangan di pojok kiri atas viewport.
pub fn overlay(app: &App, l: &Layout, u: f32) {
    let x = tool_area(app, l.view, u).x + TOOL_W * u + 8.0 * u;
    let line = |text: &str, k: f32, color: Color| {
        let y = l.view.y + (13.0 + k * 12.0) * u;
        label(text, x + u, y + u, base_size(u), Color::new(0.0, 0.0, 0.0, 0.7));
        label(text, x, y, base_size(u), color);
    };
    let view = if app.view_camera.is_some() { "Camera" } else { "User" };
    line(&format!("{view} {}  |  {}", if app.cam.ortho { "Orthographic" } else { "Perspective" }, app.project), 0.0, TEXT);
    let name = app.active().map_or(String::new(), |o| format!(" | {}", o.name));
    line(&format!("({:.0}) Collection{name}", app.frame), 1.0, TEXT);
    line(&app.message, 2.0, ACTIVE_TEXT);
}

// ---------- Outliner ----------

fn object_icon(o: &Object) -> Icon {
    if o.camera.is_some() {
        Icon::Camera
    } else if o.light.is_some() {
        Icon::Light
    } else if o.curve.is_some() {
        Icon::Curve
    } else if o.text.is_some() {
        Icon::Text
    } else if o.armature.is_some() {
        Icon::Bone
    } else {
        Icon::Mesh
    }
}

const OUTLINE_ROW: f32 = 18.0;

pub fn outliner(app: &mut App, input: &Input, area: Rect, u: f32) {
    panel(area, HEADER);
    let row = OUTLINE_ROW * u;
    let body = Rect::new(area.x, area.y + row, area.w, area.h - row);
    app.outline_scroll = app.outline_scroll.clamp(0.0, (app.objects.len() as f32 * row - body.h).max(0.0));
    let mut tapped = None;
    for i in 0..app.objects.len() {
        let y = body.y + i as f32 * row - app.outline_scroll;
        if y + row < body.y || y + row > body.y + body.h + u {
            continue;
        }
        let o = &app.objects[i];
        let r = Rect::new(area.x, y, area.w, row);
        if app.picked.contains(&i) {
            panel(r, ROW_ON);
        } else if i % 2 == 1 {
            panel(r, OUTLINE);
        }
        let indent = if o.parent.is_some() { 34.0 * u } else { 22.0 * u };
        icons::draw(object_icon(o), vec2(area.x + indent, y + row / 2.0), 5.5 * u, icons::ORANGE_ICON);
        let color = if app.selected == Some(i) { ACTIVE_TEXT } else { TEXT };
        label(&o.name, area.x + indent + 12.0 * u, y + 12.5 * u, base_size(u), color);
        let seen = o.visible;
        let eye = Rect::new(area.x + area.w - 24.0 * u, y, 24.0 * u, row);
        icons::draw(if seen { Icon::Eye } else { Icon::EyeClosed }, eye.center(), 6.0 * u, DIM);
        if let Some(p) = input.tap.filter(|p| body.contains(*p) && r.contains(*p)) {
            tapped = Some((i, eye.contains(p), seen));
        }
    }
    // Judul digambar terakhir supaya menutupi baris yang tergulir.
    panel(Rect::new(area.x, area.y, area.w, row), HEADER);
    icons::draw(Icon::Collection, vec2(area.x + 10.0 * u, area.y + row / 2.0), 6.0 * u, TEXT);
    label("Scene Collection", area.x + 22.0 * u, area.y + 12.5 * u, base_size(u), TEXT);
    panel(Rect::new(area.x, area.y + area.h - u, area.w, 2.0 * u), BAR);
    match tapped {
        Some((i, true, seen)) => {
            app.snapshot();
            app.objects[i].visible = !seen;
        }
        Some((i, false, _)) => app.tap_object(Some(i)),
        None => {}
    }
}

// ---------- Properti ----------

pub enum Row {
    Buttons(Vec<(String, bool, Act)>),
    /// Nilai yang bisa diketik, dengan tombol kurang/tambah.
    Value(String, Act, Act, Act),
    Label(String),
    Section(&'static str),
    Colors(usize),
    /// Contoh warna material sekarang.
    Swatch(V3),
    /// Kotak saturasi/value dan batang hue.
    Picker,
}

pub fn one(text: impl Into<String>, act: Act) -> Row {
    Row::Buttons(vec![(text.into(), false, act)])
}

pub fn two(a: &str, x: Act, b: &str, y: Act) -> Row {
    Row::Buttons(vec![(a.into(), false, x), (b.into(), false, y)])
}

const PICKER_ROWS: usize = 5;

/// Pemilih warna beserta angka HSV-nya.
fn color_rows(app: &App, out: &mut Vec<Row>) {
    out.push(Row::Picker);
    for _ in 1..PICKER_ROWS {
        out.push(Row::Label(String::new()));
    }
    let hsv = app.hsv();
    for (k, name) in ["H", "S", "V"].into_iter().enumerate() {
        out.push(Row::Value(format!("{name}: {:.2}", hsv[k]), Act::Pad(Field::Hsv(k)), Act::StepHsv(k, -0.05), Act::StepHsv(k, 0.05)));
    }
}

fn node_rows(app: &App) -> Vec<Row> {
    let Some(g) = app.graph() else { return vec![one("Buat node", Act::OpenNodes)] };
    let mut out = vec![Row::Section("Node")];
    match app.node_selected.and_then(|k| g.nodes.get(k)) {
        None => {
            out.push(Row::Label("Ketuk node untuk diatur.".into()));
            out.push(Row::Label("Sambung: ketuk keluaran,".into()));
            out.push(Row::Label("lalu titik masukan.".into()));
        }
        Some(n) => {
            let volume = n.kind == NodeKind::Principled && app.active().is_some_and(|o| o.volume > 0.0);
            out.push(Row::Label(if volume { "Principled Volume".into() } else { n.kind.name().into() }));
            let value = |name: &str, which: usize, v: f32, step: f32| Row::Value(format!("{name}: {v:.2}"), Act::Pad(Field::NodeValue(which)), Act::StepNode(which, -step), Act::StepNode(which, step));
            match n.kind {
                NodeKind::Value => out.push(value("Nilai", 0, n.value, 0.1)),
                NodeKind::Checker | NodeKind::Noise => out.push(value("Skala", 0, n.value, 0.5)),
                NodeKind::Gradient => out.push(value("Kekuatan", 0, n.value, 0.1)),
                NodeKind::Mix => out.push(value("Faktor", 0, n.value, 0.1)),
                NodeKind::ColorRamp => {
                    out.push(value("Posisi 1", 0, n.value, 0.05));
                    out.push(value("Posisi 2", 1, n.value2, 0.05));
                }
                NodeKind::Voronoi | NodeKind::Brick => out.push(value("Skala", 0, n.value, 0.5)),
                NodeKind::Wave => {
                    out.push(value("Skala", 0, n.value, 0.5));
                    out.push(value("Distorsi", 1, n.value2, 0.1));
                }
                NodeKind::Invert | NodeKind::GeoMirror => {}
                NodeKind::BrightContrast => {
                    out.push(value("Terang", 0, n.value, 0.05));
                    out.push(value("Kontras", 1, n.value2, 0.1));
                }
                NodeKind::GeoRotate | NodeKind::GeoArray => {
                    if n.kind == NodeKind::GeoArray {
                        out.push(value("Jumlah", 0, n.value, 1.0));
                    }
                    let step = if n.kind == NodeKind::GeoRotate { 15.0 } else { 0.25 };
                    for (k, name) in ["X", "Y", "Z"].into_iter().enumerate() {
                        out.push(value(name, k + 2, n.color.get(k), step));
                    }
                }
                NodeKind::GeoSolidify => out.push(value("Tebal", 0, n.value, 0.05)),
                NodeKind::GeoSmooth => out.push(value("Ulang", 0, n.value, 1.0)),
                NodeKind::GeoScatter => {
                    out.push(value("Jumlah titik", 0, n.value, 10.0));
                    out.push(value("Acak ke-", 1, n.value2, 1.0));
                }
                NodeKind::GeoDelete => out.push(value("Porsi", 0, n.value, 0.1)),
                NodeKind::Math => {
                    out.push(value("A", 0, n.value, 0.1));
                    out.push(value("B", 1, n.value2, 0.1));
                }
                NodeKind::Image => {
                    out.push(Row::Label("Memakai tekstur objek.".into()));
                    out.push(two("Kotak UV", Act::NewTexture(true), "Impor PNG", Act::ImportTexture));
                }
                NodeKind::Principled => out.push(Row::Label("Nilai kosong: dari Material.".into())),
                NodeKind::Rgb | NodeKind::GeoOutput | NodeKind::GeoInput | NodeKind::GeoJoin => {}
                NodeKind::Coordinate | NodeKind::ToGray | NodeKind::Separate | NodeKind::WhiteNoise | NodeKind::GeoDual | NodeKind::GeoBounds => {}
                NodeKind::Mapping => {
                    for (k, name) in ["Geser X", "Geser Y", "Geser Z"].into_iter().enumerate() {
                        out.push(value(name, k + 2, n.color.get(k), 0.1));
                    }
                    out.push(value("Putar", 0, n.value, 15.0));
                    for (k, name) in ["Skala X", "Skala Y", "Skala Z"].into_iter().enumerate() {
                        out.push(value(name, k + 5, n.color2.get(k), 0.25));
                    }
                }
                NodeKind::MapRange => {
                    out.push(value("Dari min", 2, n.color.x, 0.1));
                    out.push(value("Dari maks", 3, n.color.y, 0.1));
                    out.push(value("Ke min", 0, n.value, 0.1));
                    out.push(value("Ke maks", 1, n.value2, 0.1));
                }
                NodeKind::Clamp => {
                    out.push(value("Min", 0, n.value, 0.05));
                    out.push(value("Maks", 1, n.value2, 0.05));
                }
                NodeKind::HueSat => {
                    out.push(value("Hue", 0, n.value, 0.05));
                    out.push(value("Saturasi", 1, n.value2, 0.1));
                    out.push(value("Terang", 2, n.color.x, 0.1));
                }
                NodeKind::Gamma => out.push(value("Gamma", 0, n.value, 0.1)),
                NodeKind::VectorMath => {
                    for (k, name) in ["A x", "A y", "A z"].into_iter().enumerate() {
                        out.push(value(name, k + 2, n.color.get(k), 0.1));
                    }
                    for (k, name) in ["B x", "B y", "B z"].into_iter().enumerate() {
                        out.push(value(name, k + 5, n.color2.get(k), 0.1));
                    }
                    out.push(value("Skala", 0, n.value, 0.1));
                }
                NodeKind::Magic => {
                    out.push(value("Skala", 0, n.value, 0.5));
                    out.push(value("Kedalaman", 1, n.value2, 1.0));
                }
                NodeKind::Hexagon => out.push(value("Skala", 0, n.value, 0.5)),
                NodeKind::Distort => {
                    out.push(value("Kekuatan", 0, n.value, 0.05));
                    out.push(value("Skala", 1, n.value2, 0.5));
                }
                NodeKind::Posterize => out.push(value("Tingkat", 0, n.value, 1.0)),
                NodeKind::Blackbody => out.push(value("Kelvin", 0, n.value, 250.0)),
                NodeKind::GeoInset => {
                    out.push(value("Ukuran", 0, n.value, 0.05));
                    out.push(value("Tinggi", 1, n.value2, 0.05));
                }
                NodeKind::GeoSeparate => out.push(value("Batas", 0, n.value, 0.1)),
                NodeKind::GeoRadial => {
                    out.push(value("Jumlah", 0, n.value, 1.0));
                    out.push(value("Radius", 1, n.value2, 0.1));
                }
                NodeKind::GeoGrid => {
                    out.push(value("Kotak", 0, n.value, 1.0));
                    out.push(value("Ukuran", 1, n.value2, 0.25));
                }
                NodeKind::GeoPolygon => {
                    out.push(value("Sisi", 0, n.value, 1.0));
                    out.push(value("Radius", 1, n.value2, 0.1));
                }
                NodeKind::GeoFaceInstance => out.push(value("Ukuran", 0, n.value, 0.05)),
                NodeKind::GeoSimple => out.push(value("Level", 0, n.value, 1.0)),
                NodeKind::GeoBoolean | NodeKind::GeoHull | NodeKind::GeoFlip | NodeKind::GeoFill => {}
                NodeKind::Combine => {
                    for (k, name) in ["X", "Y", "Z"].into_iter().enumerate() {
                        out.push(value(name, k + 2, n.color.get(k), 0.1));
                    }
                }
                NodeKind::Fractal => {
                    out.push(value("Skala", 0, n.value, 0.5));
                    out.push(value("Detail", 1, n.value2, 1.0));
                }
                NodeKind::GeoEffect => {
                    for (k, knob) in MOD_EFFECTS[n.op as usize % MOD_EFFECTS.len()].knobs.iter().enumerate() {
                        out.push(value(knob.0, k, if k == 0 { n.value } else { n.value2 }, knob.2));
                    }
                }
                NodeKind::GeoElements => out.push(value("Skala", 0, n.value, 0.05)),
                NodeKind::GeoMerge => out.push(value("Jarak", 0, n.value, 0.02)),
                NodeKind::GeoRandomInstance => {
                    out.push(value("Ukuran", 0, n.value, 0.05));
                    out.push(value("Variasi", 1, n.value2, 0.1));
                }
                NodeKind::GeoShape => {}
                NodeKind::GeoMove => {
                    for (k, name) in ["X", "Y", "Z"].into_iter().enumerate() {
                        out.push(value(name, k + 2, n.color.get(k), 0.25));
                    }
                }
                NodeKind::GeoScale => out.push(value("Skala", 0, n.value, 0.1)),
                NodeKind::GeoSubdivide => out.push(value("Level", 0, n.value, 1.0)),
                NodeKind::GeoExtrude => out.push(value("Jarak", 0, n.value, 0.1)),
                NodeKind::GeoNoise => {
                    out.push(value("Kekuatan", 0, n.value, 0.05));
                    out.push(value("Skala pola", 1, n.value2, 0.25));
                }
                NodeKind::GeoTwist => out.push(value("Putaran", 0, n.value, 0.25)),
                NodeKind::GeoInstance => out.push(value("Ukuran", 0, n.value, 0.05)),
            }
            let ops = n.kind.ops();
            if !ops.is_empty() {
                out.push(one(format!("Mode: {}", ops[n.op as usize % ops.len()]), Act::NodeOp(false)));
                if ops.len() > 3 {
                    out.push(two("< Sebelumnya", Act::NodeOp(true), "Berikutnya >", Act::NodeOp(false)));
                }
            }
            if matches!(n.kind, NodeKind::Rgb | NodeKind::Checker | NodeKind::Mix | NodeKind::ColorRamp | NodeKind::Brick) {
                if n.kind != NodeKind::Rgb {
                    out.push(Row::Buttons(vec![("Warna 1".into(), !app.node_second, Act::NodeSecond(false)), ("Warna 2".into(), app.node_second, Act::NodeSecond(true))]));
                }
                color_rows(app, &mut out);
            }
            if !matches!(n.kind, NodeKind::Principled | NodeKind::GeoOutput) {
                out.push(one("Hapus node", Act::DeleteNode));
            }
        }
    }
    if app.geo_view {
        out.push(one("Buang Geometry Nodes", Act::RemoveGeometry));
    } else {
        out.push(one("Buang semua node", Act::RemoveNodes));
    }
    out
}

fn rows(app: &App) -> Vec<Row> {
    let mut out = Vec::new();
    let o = app.active();
    // Pengaturan alat dan Impor bisa dipakai tanpa objek.
    if o.is_none() && !matches!(app.tab, Tab::Tools | Tab::Extra | Tab::World | Tab::Anim | Tab::Physics) {
        return vec![Row::Label("Pilih objek dulu".into())];
    }
    match app.tab {
        Tab::Anim => crate::anim_ui::rows(app, &mut out),
        Tab::Object => {
            let Some(o) = o else { return out };
            if let Some(n) = o.nature {
                out.push(Row::Section("Generator alam"));
                out.push(Row::Value(format!("Seed: {}", n.seed), Act::Pad(Field::World(18)), Act::StepWorld(18, -1.0), Act::StepWorld(18, 1.0)));
                out.push(Row::Value(format!("Ukuran: {:.1}", n.size), Act::Pad(Field::World(19)), Act::StepWorld(19, -0.1), Act::StepWorld(19, 0.1)));
                let name = if matches!(n.kind, NatureKind::Rock | NatureKind::Terrain) { "Kekasaran" } else { "Kerapatan" };
                out.push(Row::Value(format!("{name}: {:.1}", n.density), Act::Pad(Field::World(20)), Act::StepWorld(20, -0.1), Act::StepWorld(20, 0.1)));
                if n.kind == NatureKind::Terrain {
                    out.push(Row::Value(format!("Sungai: {:.1}", n.river), Act::Pad(Field::World(21)), Act::StepWorld(21, -0.2), Act::StepWorld(21, 0.2)));
                }
                out.push(Row::Label("Ubah = bentuk ulang".into()));
            }
            if let Some(g) = &o.grease {
                out.push(Row::Section("Grease Pencil"));
                if app.mode_now() != Mode::Draw {
                    out.push(Row::Label("Pilih Draw Mode dulu".into()));
                }
                out.push(Row::Value(format!("Tebal garis: {:.3}", app.line_radius), Act::Pad(Field::LineRadius), Act::StepLine(0.8), Act::StepLine(1.25)));
                out.push(two("Frame baru", Act::GreaseFrame(false), "Salin frame", Act::GreaseFrame(true)));
                let lines = g.current().map_or(0, |k| g.frames[k].1.len());
                out.push(Row::Label(format!("Goresan: {lines} | Gambar: {}", g.frames.len())));
            }
            if let Some(t) = &o.text {
                out.push(one(format!("Tulisan: {}", t.content), Act::Pad(Field::Text)));
                out.push(one(format!("Tebal: {:.2}", t.depth), Act::Pad(Field::TextDepth)));
            }
            if let Some(c) = &o.curve {
                out.push(one(format!("Tebal pipa: {:.2}", c.radius), Act::Pad(Field::CurveRadius)));
                out.push(Row::Buttons(vec![("Tertutup".into(), c.closed, Act::CurveClosed), (format!("Halus {}", c.res), false, Act::CurveSmooth)]));
            }
            if o.text.is_some() || o.curve.is_some() {
                out.push(one("Jadikan mesh", Act::ToMesh));
            }
            if let Some(l) = o.light {
                let kind = if l.sun { "Sun" } else if l.spot > 0.0 { "Spot" } else if l.size > 0.0 { "Area" } else { "Point" };
                out.push(one(format!("Jenis: {kind}"), Act::LightType));
                if l.spot > 0.0 {
                    out.push(Row::Value(format!("Sudut: {:.0}", l.spot), Act::StepLight(0, 5.0), Act::StepLight(0, -5.0), Act::StepLight(0, 5.0)));
                }
                if l.size > 0.0 {
                    out.push(Row::Value(format!("Ukuran: {:.2}", l.size), Act::StepLight(1, 0.25), Act::StepLight(1, -0.25), Act::StepLight(1, 0.25)));
                }
                out.push(Row::Value(format!("Kekuatan: {:.1}", l.power), Act::Pad(Field::Power), Act::StepPower(0.8), Act::StepPower(1.25)));
                out.push(one("Key lampu di frame ini", Act::Anim(AnimAct::KeyLook)));
            }
            if let Some(lens) = o.camera {
                out.push(one(format!("Lensa: {lens:.0} mm"), Act::Pad(Field::Lens)));
                out.push(one("Key lensa di frame ini", Act::Anim(AnimAct::KeyLook)));
                let looking = app.view_camera == Some(o.id);
                out.push(Row::Buttons(vec![("Lihat dari kamera".into(), looking, Act::LookThrough)]));
                out.push(one("Kamera = pandangan", Act::CameraFromView));
            }
            let names = ["Pos X", "Pos Y", "Pos Z", "Rot X", "Rot Y", "Rot Z", "Skala X", "Skala Y", "Skala Z"];
            for (n, name) in names.into_iter().enumerate() {
                let (group, axis) = (n / 3, n % 3);
                let v = [o.pos, o.rot, o.scale][group].get(axis);
                let v = if group == 1 { v.to_degrees() } else { v };
                let step = [0.25, 15f32.to_radians(), 0.1][group];
                out.push(Row::Value(format!("{name}: {v:.2}"), Act::Pad(Field::Transform(group, axis)), Act::Nudge(group, axis, -step), Act::Nudge(group, axis, step)));
            }
            out.push(one("Salin objek", Act::Duplicate));
            out.push(one("Hapus objek", Act::Remove));
        }
        Tab::Material => {
            let Some(o) = o else { return out };
            if o.camera.is_some() {
                return vec![Row::Label("Kamera tanpa material".into())];
            }
            if app.editor == Editor::Nodes {
                if !app.geo_view {
                    return node_rows(app);
                }
            }
            let m = o.material;
            if o.light.is_none() {
                out.push(Row::Buttons(vec![("Surface".into(), o.volume <= 0.0, Act::Volume(false)), ("Volume".into(), o.volume > 0.0, Act::Volume(true))]));
                if o.volume > 0.0 {
                    out.push(Row::Value(format!("Density: {:.2}", o.volume), Act::Pad(Field::World(13)), Act::StepWorld(13, -0.1), Act::StepWorld(13, 0.1)));
                    out.push(Row::Value(format!("Noise: {:.2}", o.volume_noise), Act::Pad(Field::World(14)), Act::StepWorld(14, -0.1), Act::StepWorld(14, 0.1)));
                    out.push(Row::Value(format!("Anisotropy: {:.2}", o.volume_aniso), Act::Pad(Field::World(15)), Act::StepWorld(15, -0.1), Act::StepWorld(15, 0.1)));
                } else {
                    out.push(Row::Value(format!("Air beriak: {:.2}", o.water), Act::Pad(Field::World(9)), Act::StepWorld(9, -0.1), Act::StepWorld(9, 0.1)));
                }
            }
            out.push(Row::Swatch(m.rgb));
            out.push(Row::Colors(0));
            out.push(Row::Colors(4));
            color_rows(app, &mut out);
            let values = [("Merah", m.rgb.x), ("Hijau", m.rgb.y), ("Biru", m.rgb.z), ("Metallic", m.metallic), ("Roughness", m.roughness), ("Alpha", m.alpha), ("Emisi", m.emission)];
            let count = if o.light.is_some() { 3 } else { values.len() };
            for (k, &(name, v)) in values.iter().take(count).enumerate() {
                let step = if k == 6 { 0.5 } else { 0.1 };
                out.push(Row::Value(format!("{name}: {v:.2}"), Act::Pad(Field::Mat(k)), Act::StepMaterial(k, -step), Act::StepMaterial(k, step)));
            }
            out.push(one("Key tampilan di frame ini", Act::Anim(AnimAct::KeyLook)));
            if o.light.is_none() {
                let shading = match o.shading {
                    Shading::Flat => "Shading: datar",
                    Shading::Smooth => "Shading: halus",
                    Shading::Auto => "Shading: auto",
                };
                out.push(one(shading, Act::Shade));
                out.push(Row::Section("Node"));
                out.push(one(if o.nodes.is_some() { "Buka node editor" } else { "Pakai node" }, Act::OpenNodes));
            }
        }
        Tab::Mesh => {
            let Some(o) = o else { return out };
            if !o.is_mesh() {
                return vec![Row::Label("Bukan mesh".into())];
            }
            if o.text.is_some() {
                return vec![Row::Label("Teks bukan mesh".into()), one("Jadikan mesh", Act::ToMesh)];
            }
            if !app.edit {
                out.push(Row::Label("Aktifkan Mode Edit".into()));
            }
            if o.curve.is_some() {
                out.push(one("Tambah titik", Act::AddPoint));
                out.push(two("Merge", Act::Merge, "Hapus titik", Act::DeleteElements));
            } else {
                let modes = [("Titik", SelectMode::Vertex), ("Sisi", SelectMode::Edge), ("Muka", SelectMode::Face)];
                out.push(Row::Buttons(modes.into_iter().map(|(n, m)| (n.to_string(), app.mode == m, Act::Mode(m))).collect()));
                out.push(two("Extrude", Act::Extrude, "Inset", Act::Inset));
                out.push(two("Loop cut", Act::LoopCut, "Bevel", Act::Bevel));
                out.push(one(format!("Lebar bevel: {:.2}", app.bevel_width), Act::Pad(Field::BevelWidth)));
                out.push(two("Merge", Act::Merge, "Rapatkan", Act::Weld));
                out.push(two("Fill", Act::Fill, "Bridge", Act::Bridge));
                out.push(two("Tandai seam", Act::MarkSeam(true), "Hapus seam", Act::MarkSeam(false)));
                out.push(two("Pisahkan", Act::Separate, "Gabung", Act::Join));
                out.push(two("Hapus", Act::DeleteElements, "Subdivide", Act::Subdivide));
            }
            if app.edit {
                let count = [app.elements.verts.len(), app.elements.edges.len(), app.elements.faces.len()][app.mode as usize];
                out.push(Row::Label(format!("Terpilih: {count} {}", ["titik", "sisi", "muka"][app.mode as usize])));
            }
        }
        Tab::Modifier => {
            let Some(o) = o else { return out };
            if !o.is_mesh() {
                return vec![Row::Label("Bukan mesh".into())];
            }
            out.push(two("+ Mirror", Act::AddModifier(0), "+ Array", Act::AddModifier(1)));
            out.push(two("+ Subdiv", Act::AddModifier(2), "+ Solidify", Act::AddModifier(3)));
            out.push(two("+ Boolean", Act::AddModifier(4), "+ Sebar acak", Act::AddModifier(5)));
            for k in (0..MOD_EFFECTS.len()).step_by(2) {
                out.push(two(&format!("+ {}", MOD_EFFECTS[k].name), Act::AddModifier(6 + k), &format!("+ {}", MOD_EFFECTS[k + 1].name), Act::AddModifier(7 + k)));
            }
            out.push(one(if o.geo.is_some() { "Buka Geometry Nodes" } else { "+ Geometry Nodes" }, Act::OpenGeometry));
            if app.editor == Editor::Nodes && app.geo_view {
                out.extend(node_rows(app));
            }
            for (m, md) in o.modifiers.iter().enumerate() {
                let name = match md {
                    Modifier::Mirror { .. } => "Mirror",
                    Modifier::Array { .. } => "Array",
                    Modifier::Subsurf { .. } => "Subdivision",
                    Modifier::Solidify { .. } => "Solidify",
                    Modifier::Boolean { .. } => "Boolean",
                    Modifier::Scatter { .. } => "Sebar acak",
                    Modifier::Fx { kind, .. } => MOD_EFFECTS[*kind].name,
                };
                out.push(Row::Label(format!("{}. {name}", m + 1)));
                match *md {
                    Modifier::Mirror { axis } => out.push(one(format!("Sumbu {}", ["X", "Y", "Z"][axis]), Act::CycleModifier(m))),
                    Modifier::Array { count, offset } => {
                        out.push(Row::Value(format!("Jumlah: {count}"), Act::StepModifier(m, 1), Act::StepModifier(m, -1), Act::StepModifier(m, 1)));
                        out.push(Row::Buttons((0..3).map(|a| (format!("{} {:.1}", ["X", "Y", "Z"][a], offset.get(a)), false, Act::Pad(Field::ArrayOffset(m, a)))).collect()));
                    }
                    Modifier::Subsurf { level } => out.push(Row::Value(format!("Level: {level}"), Act::StepModifier(m, 1), Act::StepModifier(m, -1), Act::StepModifier(m, 1))),
                    Modifier::Solidify { thickness } => out.push(Row::Value(format!("Tebal: {thickness:.2}"), Act::Pad(Field::Thickness(m)), Act::StepModifier(m, -1), Act::StepModifier(m, 1))),
                    Modifier::Scatter { count, radius, size, vary, flat, .. } => {
                        for (k, text) in [format!("Jumlah: {count}"), format!("Radius: {radius:.1}"), format!("Ukuran: {size:.2}"), format!("Variasi: {vary:.1}")].into_iter().enumerate() {
                            out.push(Row::Value(text, Act::Pad(Field::Scatter(m, k)), Act::StepScatter(m, k, -1), Act::StepScatter(m, k, 1)));
                        }
                        out.push(two(if flat { "Bentuk: datar" } else { "Bentuk: bola" }, Act::CycleModifier(m), "Acak ulang", Act::StepModifier(m, 1)));
                    }
                    Modifier::Fx { kind, a, b } => {
                        for (k, knob) in MOD_EFFECTS[kind].knobs.iter().enumerate() {
                            let (v, s) = ([a, b][k], k as i32 + 1);
                            out.push(Row::Value(format!("{}: {v:.2}", knob.0), Act::StepModifier(m, s), Act::StepModifier(m, -s), Act::StepModifier(m, s)));
                        }
                    }
                    Modifier::Boolean { op, target } => {
                        out.push(one(["Selisih", "Gabung", "Irisan"][op], Act::CycleModifier(m)));
                        let other = app.objects.iter().find(|t| t.id == target).map_or("?", |t| t.name.as_str());
                        out.push(one(format!("Dengan: {other}"), Act::StepModifier(m, 1)));
                    }
                }
                out.push(two("Terapkan", Act::ApplyModifier(m), "Buang", Act::RemoveModifier(m)));
                if m > 0 {
                    out.push(one("Naikkan urutan", Act::MoveModifier(m)));
                }
            }
        }
        Tab::Tools => {
            let snap = match app.snap {
                Snap::Off => "Snap: mati",
                Snap::Grid => "Snap: grid",
                Snap::Vertex => "Snap: titik",
            };
            out.push(one(snap, Act::CycleSnap));
            out.push(Row::Buttons(vec![("Proportional".into(), app.proportional, Act::Proportional), (format!("R {:.1}", app.prop_radius), false, Act::Pad(Field::PropRadius))]));
            let pivot = match app.pivot {
                Pivot::Median => "Pivot: tengah",
                Pivot::Individual => "Pivot: masing2",
                Pivot::Cursor => "Pivot: kursor",
            };
            out.push(one(pivot, Act::CyclePivot));
            out.push(Row::Label("Kursor 3D".into()));
            out.push(two("Ke nol", Act::CursorOrigin, "Ke pilihan", Act::CursorToSelection));
            out.push(one("Pilihan ke kursor", Act::SelectionToCursor));
            out.push(Row::Label("Origin".into()));
            out.push(two("Ke tengah", Act::OriginToGeometry, "Ke kursor", Act::OriginToCursor));
            out.push(Row::Label("Induk (parent)".into()));
            out.push(two("Jadikan", Act::Parent, "Lepas", Act::Unparent));
        }
        Tab::Sculpt => {
            let Some(o) = o else { return out };
            out.push(Row::Section("Brush"));
            out.push(Row::Label(format!("Kuas: {}", app.brush.name())));
            out.push(Row::Value(format!("Radius: {:.2}", app.brush_radius), Act::Pad(Field::BrushRadius), Act::StepRadius(0.8), Act::StepRadius(1.25)));
            out.push(Row::Value(format!("Kekuatan: {:.2}", app.brush_power), Act::Pad(Field::BrushStrength), Act::StepStrength(-0.1), Act::StepStrength(0.1)));
            out.push(Row::Buttons(vec![(if app.invert { "Arah: kurangi" } else { "Arah: tambah" }.into(), app.invert, Act::Invert)]));
            for pair in MORE_BRUSHES.chunks(2) {
                out.push(Row::Buttons(pair.iter().map(|&b| (b.name().to_string(), app.brush == b, Act::Brush(b))).collect()));
            }
            out.push(Row::Section("Multires"));
            if let Some(m) = &o.multires {
                out.push(Row::Value(format!("Level: {} / {}", m.level(), m.top()), Act::MultiresStep(0), Act::MultiresStep(-1), Act::MultiresStep(1)));
                out.push(Row::Buttons(vec![("+ Subdivide".into(), false, Act::MultiresAdd)]));
                out.push(two("Hapus di atas", Act::MultiresDelete, "Terapkan", Act::MultiresApply));
            } else {
                out.push(Row::Buttons(vec![("+ Subdivide".into(), false, Act::MultiresAdd)]));
                out.push(Row::Label("Detail bertingkat".into()));
            }
            out.push(Row::Section("Dyntopo"));
            if o.multires.is_some() {
                out.push(Row::Label("Mati selama Multires".into()));
            }
            out.push(Row::Buttons(vec![(if app.dyntopo { "Dyntopo: aktif" } else { "Dyntopo: mati" }.into(), app.dyntopo, Act::Dyntopo)]));
            if app.dyntopo {
                out.push(Row::Value(format!("Detail: {:.2}", app.detail), Act::StepDetail(0.8), Act::StepDetail(1.25), Act::StepDetail(0.8)));
            }
            out.push(Row::Section("Simetri"));
            out.push(Row::Buttons(["X", "Y", "Z"].into_iter().enumerate().map(|(a, n)| (n.to_string(), app.mirror[a], Act::Symmetry(a))).collect()));
            out.push(Row::Section("Masking"));
            out.push(Row::Buttons(vec![("Kuas Mask".into(), app.brush == Brush::Mask, Act::Brush(Brush::Mask))]));
            out.push(two("Kosongkan", Act::MaskClear, "Balik", Act::MaskInvert));
            out.push(Row::Section("Remesh (voxel)"));
            out.push(Row::Value(format!("Detail: {}", app.voxel), Act::Pad(Field::Voxel), Act::StepVoxel(-4), Act::StepVoxel(4)));
            out.push(one("Remesh", Act::Remesh));
            out.push(one("Subdivide", Act::Subdivide));
            out.push(Row::Label(format!("Muka: {}", o.faces.len())));
        }
        Tab::Paint => {
            let Some(o) = o else { return out };
            if !o.is_mesh() {
                return vec![Row::Label("Bukan mesh".into())];
            }
            if app.mode_now() == Mode::Paint {
                out.push(Row::Section("Warna kuas"));
                color_rows(app, &mut out);
                out.push(Row::Value(format!("Radius: {:.2}", app.paint_radius), Act::Pad(Field::PaintRadius), Act::StepPaintRadius(0.8), Act::StepPaintRadius(1.25)));
                out.push(Row::Value(format!("Kekuatan: {:.2}", app.paint_strength), Act::Pad(Field::PaintStrength), Act::StepPaintStrength(-0.1), Act::StepPaintStrength(0.1)));
            }
            out.push(Row::Section("UV unwrap"));
            out.push(two("Smart", Act::Unwrap(0), "Ikuti seam", Act::Unwrap(2)));
            out.push(two("Kubus", Act::Unwrap(3), "Silinder", Act::Unwrap(4)));
            out.push(one("Bola", Act::Unwrap(1)));
            out.push(Row::Label(if o.has_uv() { "UV: ada" } else { "UV: belum ada" }.into()));
            out.push(Row::Section("Tekstur"));
            out.push(two("Polos", Act::NewTexture(false), "Kotak UV", Act::NewTexture(true)));
            out.push(one("Impor gambar PNG", Act::ImportTexture));
            out.push(one("Isi penuh (warna kuas)", Act::FillTexture));
            if o.texture.is_some() {
                out.push(one("Simpan ke PNG", Act::ExportTexture));
                out.push(one("Buang tekstur", Act::RemoveTexture));
            }
        }
        Tab::World => {
            let b = app.backdrop;
            let value = |out: &mut Vec<Row>, k: usize, name: &str, v: f32, step: f32| {
                out.push(Row::Value(format!("{name}: {v:.2}"), Act::Pad(Field::World(k)), Act::StepWorld(k, -step), Act::StepWorld(k, step)));
            };
            out.push(Row::Section("Surface"));
            out.push(Row::Buttons(vec![("Langit".into(), !b.solid, Act::SolidSky(false)), ("Warna".into(), b.solid, Act::SolidSky(true))]));
            out.push(two("Malam", Act::SkyColor(v3(0.02, 0.02, 0.06)), "Hitam", Act::SkyColor(V3::ZERO)));
            if b.solid {
                out.push(Row::Swatch(b.color));
                for (k, name) in ["Merah", "Hijau", "Biru"].into_iter().enumerate() {
                    value(&mut out, k, name, b.color.get(k), 0.02);
                }
            }
            value(&mut out, 6, "Awan", b.clouds, 0.1);
            out.push(Row::Section("Volume"));
            value(&mut out, 4, "Density", b.fog, 0.1);
            value(&mut out, 5, "Height", b.mist, 0.25);
            value(&mut out, 16, "Anisotropy", b.fog_aniso, 0.1);
            out.push(Row::Swatch(b.fog_color));
            for (k, name) in ["Merah", "Hijau", "Biru"].into_iter().enumerate() {
                value(&mut out, 10 + k, name, b.fog_color.get(k), 0.1);
            }
            out.push(Row::Section("Weather"));
            value(&mut out, 7, "Hujan", b.rain, 0.1);
        }
        Tab::Physics => {
            if let Some(o) = o {
                if let Some(strength) = o.wind {
                    out.push(Row::Section("Force Field"));
                    out.push(Row::Buttons(vec![(format!("Jenis: {}", atmosphere::FIELD_KINDS[o.field.min(3) as usize]), false, Act::FieldKind)]));
                    out.push(Row::Value(format!("Strength: {strength:.1}"), Act::Pad(Field::World(17)), Act::StepWorld(17, -0.5), Act::StepWorld(17, 0.5)));
                    out.push(Row::Label(["Arah: putar objek (sumbu Z)", "Mendorong keluar (minus: menarik)", "Memutar mengelilingi sumbu Z", "Gaya acak di sekitarnya"][o.field.min(3) as usize].into()));
                } else if o.is_mesh() {
                    out.push(Row::Section("Soft Body (angin)"));
                    out.push(Row::Value(format!("Lentur: {:.1}", o.sway), Act::Pad(Field::World(8)), Act::StepWorld(8, -0.2), Act::StepWorld(8, 0.2)));
                    if o.sway > 0.0 && !app.objects.iter().any(|w| w.wind.is_some()) {
                        out.push(Row::Label("Tambah: Add > Angin".into()));
                    }
                }
            }
            let Some(o) = o else { return vec![Row::Label("Pilih objek dulu".into())] };
            if o.wind.is_some() {
                return out;
            }
            if !o.is_mesh() || o.grease.is_some() {
                return vec![Row::Label("Fisika hanya untuk mesh".into())];
            }
            out.push(Row::Section("Jenis"));
            for pair in [[0, 1], [2, 3], [4, 5]] {
                out.push(Row::Buttons(pair.iter().map(|&k| (PHYS_KINDS[k].0.to_string(), o.phys.kind == PHYS_KINDS[k].1, Act::PhysKind(k))).collect()));
            }
            let params = o.phys.kind.params();
            if !params.is_empty() {
                out.push(Row::Section("Pengaturan"));
            }
            for (k, p) in params.iter().enumerate() {
                out.push(Row::Value(format!("{}: {}", p.0, o.phys.p[k]), Act::Pad(Field::Phys(k)), Act::StepPhys(k, -1), Act::StepPhys(k, 1)));
            }
            if o.phys.kind == PhysKind::Fluid {
                out.push(one("Buih & cipratan", Act::AddFoam));
                out.push(Row::Label("Mangkuk sendiri: Penghalang".into()));
            }
            if o.phys.kind == PhysKind::Foam {
                out.push(Row::Label("Buih semua cairan".into()));
            }
            out.push(Row::Section("Simulasi"));
            out.push(two("Putar", Act::PlaySim, "Ulang", Act::StopSim));
            out.push(one("Angkat ke atas", Act::Lift));
            out.push(Row::Label("Lantai ada di tinggi 0".into()));
        }
        Tab::Extra => {
            out.push(Row::Section("Compositing"));
            for pair in (0..EFFECTS.len()).collect::<Vec<_>>().chunks(2) {
                out.push(Row::Buttons(pair.iter().map(|&k| (EFFECTS[k].0.to_string(), app.comp.iter().any(|e| e.kind == k), Act::ToggleFx(k))).collect()));
            }
            for (k, e) in app.comp.iter().enumerate() {
                out.push(Row::Value(format!("{}. {}: {:.1}", k + 1, EFFECTS[e.kind].0, e.amount), Act::Pad(Field::Fx(k)), Act::StepFx(k, -1), Act::StepFx(k, 1)));
            }
            out.push(Row::Section("Film"));
            let b = app.backdrop;
            out.push(one(if b.floor { "Lantai: tampil" } else { "Lantai: mati" }, Act::Floor));
            out.push(Row::Value(format!("Pendar: {:.1}", b.bloom), Act::Pad(Field::World(3)), Act::StepWorld(3, -0.2), Act::StepWorld(3, 0.2)));
            out.push(Row::Section("Render"));
            out.push(one(format!("Lebar: {} px", app.render_width), Act::RenderSize));
            out.push(one("Render", Act::Render));
            if app.render.is_some() {
                out.push(one("Simpan PNG", Act::SavePng));
            }
            out.push(Row::Section("Impor"));
            out.push(two("OBJ", Act::Import(Format::Obj), "STL", Act::Import(Format::Stl)));
            out.push(two("glTF", Act::Import(Format::Gltf), "FBX", Act::Import(Format::Fbx)));
            out.push(Row::Section("Ekspor"));
            out.push(two("OBJ", Act::Export(Format::Obj), "STL", Act::Export(Format::Stl)));
            out.push(two("GLB", Act::Export(Format::Gltf), "FBX", Act::Export(Format::Fbx)));
        }
    }
    out
}

/// Tab ikon di sisi kiri panel: (ikon, tab, nama).
fn tabs(app: &App) -> [(Icon, Tab, &'static str); 10] {
    let tool = if app.mode_now() == Mode::Sculpt { (Icon::Draw, Tab::Sculpt, "Sculpt") } else { (Icon::Tool, Tab::Tools, "Tool") };
    [
        tool,
        (Icon::Render, Tab::Extra, "Scene"),
        (Icon::World, Tab::World, "World"),
        (Icon::Object, Tab::Object, "Object"),
        (Icon::Wrench, Tab::Modifier, "Modifier"),
        (Icon::Mesh, Tab::Mesh, "Mesh"),
        (Icon::Material, Tab::Material, "Material"),
        (Icon::Texture, Tab::Paint, "Texture"),
        (Icon::Bone, Tab::Anim, "Animasi"),
        (Icon::Physics, Tab::Physics, "Fisika"),
    ]
}

const STRIP: f32 = 24.0;
const ROW: f32 = 19.0;

/// Panel properti di kanan bawah; isinya bisa digulir.
pub fn properties(app: &mut App, input: &Input, area: Rect, view: Rect, u: f32) {
    panel(area, PANEL);
    let row = ROW * u;
    let top = area.y + row + 2.0 * u;
    let body = Rect::new(area.x + STRIP * u, top, area.w - STRIP * u, area.y + area.h - top);
    // Tab alat mengikuti mode yang sedang dipakai.
    match app.mode_now() {
        Mode::Sculpt if app.tab == Tab::Tools => app.tab = Tab::Sculpt,
        Mode::Object | Mode::Edit | Mode::Paint | Mode::Pose | Mode::Weight | Mode::Draw if app.tab == Tab::Sculpt => app.tab = Tab::Tools,
        _ => {}
    }
    let list = rows(app);
    app.scroll = app.scroll.clamp(0.0, (list.len() as f32 * row - body.h + 4.0 * u).max(0.0));
    let mut chosen = None;
    app.picker = None;
    let (x, w) = (body.x + 4.0 * u, body.w - 8.0 * u);
    for (n, line) in list.iter().enumerate() {
        let y = top + n as f32 * row - app.scroll;
        let tall = if matches!(line, Row::Picker) { PICKER_ROWS as f32 * row } else { row };
        if y + tall < top || y > area.y + area.h {
            continue;
        }
        // Ketukan di luar area isi (tertutup judul) tidak dihitung.
        let input = Input { tap: input.tap.filter(|p| body.contains(*p)) };
        match line {
            Row::Buttons(cells) => {
                let cw = w / cells.len() as f32;
                for (k, (text, on, act)) in cells.iter().enumerate() {
                    if button(&input, Rect::new(x + k as f32 * cw, y, cw, row), text, *on) {
                        chosen = Some(*act);
                    }
                }
            }
            Row::Value(text, edit, less, more) => {
                let field = Rect::new(x, y, w - 44.0 * u, row);
                rounded(Rect::new(field.x + 1.0, y + 1.0, field.w - 2.0, row - 2.0), 3.0 * u, FIELD);
                centered(text, field, base_size(u), TEXT);
                if input.hit(field) {
                    chosen = Some(*edit);
                }
                if button(&input, Rect::new(x + w - 44.0 * u, y, 22.0 * u, row), "-", false) {
                    chosen = Some(*less);
                }
                if button(&input, Rect::new(x + w - 22.0 * u, y, 22.0 * u, row), "+", false) {
                    chosen = Some(*more);
                }
            }
            Row::Label(text) => label(text, x + 3.0 * u, y + 13.0 * u, base_size(u), DIM),
            Row::Section(name) => {
                rounded(Rect::new(x, y + 2.0 * u, w, row - 3.0 * u), 3.0 * u, HEADER);
                draw_triangle(vec2(x + 5.0 * u, y + 8.0 * u), vec2(x + 12.0 * u, y + 8.0 * u), vec2(x + 8.5 * u, y + 13.0 * u), DIM);
                label(name, x + 16.0 * u, y + 14.0 * u, base_size(u), TEXT);
            }
            Row::Picker => {
                let hsv = app.hsv();
                let square = Rect::new(x + 1.0, y + 2.0 * u, w - 22.0 * u, tall - 4.0 * u);
                let bar = Rect::new(x + w - 17.0 * u, square.y, 16.0 * u, square.h);
                let (nx, ny) = (20, 14);
                for i in 0..nx {
                    for j in 0..ny {
                        let c = hsv_to_rgb(hsv[0].min(0.9999), i as f32 / (nx - 1) as f32, 1.0 - j as f32 / (ny - 1) as f32);
                        draw_rectangle(square.x + i as f32 * square.w / nx as f32, square.y + j as f32 * square.h / ny as f32, square.w / nx as f32 + 1.0, square.h / ny as f32 + 1.0, Color::new(c.x, c.y, c.z, 1.0));
                    }
                }
                for j in 0..36 {
                    let c = hsv_to_rgb(j as f32 / 36.0, 1.0, 1.0);
                    draw_rectangle(bar.x, bar.y + j as f32 * bar.h / 36.0, bar.w, bar.h / 36.0 + 1.0, Color::new(c.x, c.y, c.z, 1.0));
                }
                let mark = vec2(square.x + hsv[1] * square.w, square.y + (1.0 - hsv[2]) * square.h);
                draw_circle_lines(mark.x, mark.y, 4.0 * u, 2.0, WHITE);
                draw_circle_lines(mark.x, mark.y, 5.0 * u, 1.0, BLACK);
                draw_rectangle_lines(bar.x - 2.0, bar.y + hsv[0] * bar.h - 2.0 * u, bar.w + 4.0, 4.0 * u, 2.0, WHITE);
                // Hanya bagian yang tidak tertutup judul yang bisa disentuh.
                if square.y >= top && square.y + square.h <= area.y + area.h {
                    app.picker = Some((square, bar));
                }
            }
            Row::Swatch(c) => rounded(Rect::new(x + 1.0, y + 2.0, w - 2.0, row - 4.0), 3.0 * u, Color::new(c.x, c.y, c.z, 1.0)),
            Row::Colors(first) => {
                for k in 0..4 {
                    let c = PALETTE[first + k];
                    let r = Rect::new(x + k as f32 * w / 4.0, y, w / 4.0, row);
                    rounded(Rect::new(r.x + 2.0, r.y + 2.0, r.w - 4.0, r.h - 4.0), 3.0 * u, Color::new(c.0, c.1, c.2, 1.0));
                    if input.hit(r) {
                        chosen = Some(Act::Color(first + k));
                    }
                }
            }
        }
    }
    // Judul dan tab digambar terakhir supaya menutupi baris yang tergulir.
    panel(Rect::new(body.x, area.y, body.w, top - area.y), PANEL);
    panel(Rect::new(area.x, area.y, STRIP * u, area.h), BAR);
    let mut title = "";
    for (k, (icon, tab, name)) in tabs(app).into_iter().enumerate() {
        let r = Rect::new(area.x + 2.0 * u, area.y + (4.0 + k as f32 * 26.0) * u, 22.0 * u, 24.0 * u);
        let on = app.tab == tab;
        if on {
            rounded(r, 4.0 * u, PANEL);
            title = name;
        }
        let color = match tab {
            Tab::Object => icons::ORANGE_ICON,
            Tab::Mesh => icons::GREEN_ICON,
            _ if on => TEXT,
            _ => DIM,
        };
        icons::draw(icon, r.center(), 7.0 * u, color);
        if input.hit(r) {
            app.tab = tab;
            app.scroll = 0.0;
        }
    }
    let object = app.active().map_or("Scene".to_string(), |o| o.name.clone());
    label(&format!("{object}  >  {title}"), body.x + 6.0 * u, area.y + 14.0 * u, base_size(u), TEXT);
    if let Some(act) = chosen {
        app.act(act, view);
    }
}

// ---------- Timeline dan status ----------

/// Mengembalikan area penggaris (untuk digeser).
pub fn timeline(app: &mut App, input: &Input, area: Rect, u: f32) -> Rect {
    panel(area, HEADER);
    panel(Rect::new(area.x, area.y, area.w, u), BAR);
    let (y, h) = (area.y + 2.0 * u, 16.0 * u);
    label("Timeline", area.x + 6.0 * u, y + 12.0 * u, base_size(u), DIM);
    let t = app.anim.timeline;
    let right = area.x + area.w;
    let mid = area.x + 210.0 * u;
    let play = if app.playing { Icon::Stop } else { Icon::Play };
    for (k, icon) in [Icon::First, play, Icon::Last].into_iter().enumerate() {
        if icon_button(input, Rect::new(mid + k as f32 * 24.0 * u, y, 24.0 * u, h), icon, k == 1 && app.playing) {
            match k {
                0 => app.set_frame(t.start as f32),
                1 => app.playing = !app.playing,
                _ => app.set_frame(t.end as f32),
            }
        }
    }
    if button(input, Rect::new(area.x + 60.0 * u, y, 44.0 * u, h), "Key +", false) {
        app.key(true);
    }
    if button(input, Rect::new(area.x + 106.0 * u, y, 44.0 * u, h), "Key -", false) {
        app.key(false);
    }
    if button(input, Rect::new(area.x + 152.0 * u, y, 44.0 * u, h), "Graph", app.editor == Editor::Graph) {
        app.anim_act(AnimAct::Graph, area);
    }
    if button(input, Rect::new(area.x + 290.0 * u, y, 44.0 * u, h), "Auto", app.anim.auto) {
        app.anim_act(AnimAct::AutoKey, area);
    }
    let boxes = [(212.0, 44.0, 3, format!("{:.0}", app.frame)), (166.0, 56.0, 0, format!("Start {}", t.start)), (108.0, 56.0, 1, format!("End {}", t.end)), (50.0, 48.0, 2, format!("{} fps", t.fps))];
    for (x, w, which, text) in boxes {
        let r = Rect::new(right - x * u, y, w * u, h);
        rounded(r, 3.0 * u, FIELD);
        centered(&text, r, base_size(u), TEXT);
        if input.hit(r) {
            app.open_pad(Field::Time(which));
        }
    }
    let ruler = Rect::new(area.x + 16.0 * u, area.y + 19.0 * u, area.w - 36.0 * u, area.h - 19.0 * u);
    let at = |f: f32| ruler.x + (f - t.start as f32) / (t.end - t.start) as f32 * ruler.w;
    let step = crate::anim_ui::tick_step(t.end - t.start);
    for f in (t.start.div_ceil(step) * step..=t.end).step_by(step as usize) {
        draw_line(at(f as f32), ruler.y, at(f as f32), ruler.y + ruler.h, 1.0, OUTLINE);
        label(&format!("{f}"), at(f as f32) + 2.0 * u, ruler.y + 12.0 * u, 8.5 * u, DIM);
    }
    if let Some(o) = app.active() {
        for f in o.key_frames().into_iter().filter(|f| (t.start..=t.end).contains(f)) {
            draw_poly(at(f as f32), ruler.y + 13.0 * u, 4, 3.5 * u, 0.0, rgb(232, 196, 64));
        }
    }
    // Pergantian kamera ditandai segitiga putih.
    for &(f, _) in app.anim.cameras.iter().filter(|c| (t.start..=t.end).contains(&c.0)) {
        draw_poly(at(f as f32), ruler.y + ruler.h - 4.0 * u, 3, 4.0 * u, 90.0, TEXT);
    }
    let head = at(app.frame);
    draw_line(head, ruler.y, head, ruler.y + ruler.h, 1.5 * u, BLUE_ON);
    let badge = Rect::new(head - 11.0 * u, ruler.y, 22.0 * u, 11.0 * u);
    rounded(badge, 3.0 * u, BLUE_ON);
    centered(&format!("{:.0}", app.frame), badge, 9.0 * u, TEXT);
    ruler
}

pub fn status_bar(app: &App, area: Rect, u: f32) {
    panel(area, BAR);
    let hint = match app.mode_now() {
        Mode::Sculpt => "1 jari di objek: pahat  |  di luar objek: putar  |  2 jari: zoom/geser",
        Mode::Weight => "1 jari di objek: cat bobot  |  di luar objek: putar",
        Mode::Draw => "1 jari: gambar  |  2 jari: zoom/geser",
        Mode::Pose => "Ketuk tulang lalu Rotate/Move  |  Key + menyimpan pose",
        Mode::Paint => "1 jari di objek: cat  |  di luar objek: putar  |  2 jari: zoom/geser",
        _ if app.editor == Editor::Nodes => "Seret node: pindah  |  Ketuk titik: sambung/lepas",
        _ => "Ketuk: pilih  |  Seret: putar  |  2 jari: zoom/geser",
    };
    let size = 9.0 * u;
    label(hint, area.x + 6.0 * u, area.y + 9.5 * u, size, DIM);
    let (mut verts, mut faces, mut tris) = (0, 0, 0);
    for o in app.shown.iter().filter(|o| o.visible) {
        verts += o.verts.len();
        faces += o.faces.len();
        tris += o.faces.iter().map(|f| f.len() - 2).sum::<usize>();
    }
    let stats = format!("Verts:{verts} | Faces:{faces} | Tris:{tris} | Objects:{}/{}", app.picked.len(), app.objects.len());
    label(&stats, area.x + area.w - width_of(&stats, size) - 6.0 * u, area.y + 9.5 * u, size, DIM);
}

// ---------- Editor UV ----------

pub fn uv_editor(app: &App, view: Rect, u: f32) {
    panel(view, rgb(48, 48, 48));
    let Some(o) = app.active().filter(|o| o.is_mesh()) else {
        centered("Pilih objek mesh", view, base_size(u), DIM);
        return;
    };
    let side = view.w.min(view.h) - 16.0 * u;
    let r = Rect::new(view.x + (view.w - side) / 2.0, view.y + 8.0 * u, side, side);
    panel(r, OUTLINE);
    if let Some(s) = app.gpu.get(&o.id) {
        let params = DrawTextureParams { dest_size: Some(vec2(r.w, r.h)), ..Default::default() };
        draw_texture_ex(&s.texture, r.x, r.y, Color::new(0.8, 0.8, 0.8, 1.0), params);
    }
    if !o.has_uv() {
        centered("Belum ada UV: ketuk Smart atau Bola", r, base_size(u), TEXT);
        return;
    }
    for face in &o.uv {
        for k in 0..face.len() {
            let (a, b) = (face[k], face[(k + 1) % face.len()]);
            draw_line(r.x + a[0] * r.w, r.y + a[1] * r.h, r.x + b[0] * r.w, r.y + b[1] * r.h, 1.0, ACTIVE_TEXT);
        }
    }
    label("UV Editor", view.x + 8.0 * u, view.y + 14.0 * u, base_size(u), TEXT);
}

// ---------- Node editor ----------

const NODE_W: f32 = 104.0;

fn node_rect(n: &Node, app: &App, view: Rect, u: f32) -> Rect {
    let rows = n.kind.inputs().len().max(1) as f32;
    // Graf digeser ke bawah sejauh baris tombol "+ Node", supaya tidak tertutup.
    let count = group_nodes(app).len();
    let under = (add_bar(view, count.max(1) - 1, u).y - view.y) / u - 14.0;
    Rect::new(view.x + (n.x + app.node_pan.x) * u, view.y + (n.y + app.node_pan.y + under.max(0.0)) * u, NODE_W * u, (18.0 + rows * 15.0) * u)
}

fn input_socket(r: Rect, slot: usize, u: f32) -> Vec2 {
    vec2(r.x, r.y + (25.0 + slot as f32 * 15.0) * u)
}

fn output_socket(r: Rect, u: f32) -> Vec2 {
    vec2(r.x + r.w, r.y + 9.0 * u)
}

fn add_bar(view: Rect, k: usize, u: f32) -> Rect {
    let columns = (((view.w - 4.0 * u) / (62.0 * u)) as usize).max(1);
    // Baris pertama untuk kelompok, node di bawahnya.
    Rect::new(view.x + (4.0 + (k % columns) as f32 * 62.0) * u, view.y + (27.0 + (k / columns) as f32 * 21.0) * u, 60.0 * u, 20.0 * u)
}

fn group_bar(view: Rect, k: usize, u: f32) -> Rect {
    Rect::new(view.x + (4.0 + k as f32 * 52.0) * u, view.y + 4.0 * u, 50.0 * u, 20.0 * u)
}

fn node_groups(app: &App) -> &'static [&'static str] {
    if app.geo_view { &GEOMETRY_GROUPS } else { &MATERIAL_GROUPS }
}

/// Node dalam kelompok yang sedang dibuka.
fn group_nodes(app: &App) -> Vec<NodeKind> {
    let all: &[usize] = if app.geo_view { &GEOMETRY_NODES } else { &MATERIAL_NODES };
    let group = app.node_group.min(node_groups(app).len() - 1);
    all.iter().map(|&k| NODE_KINDS[k]).filter(|k| k.group() == group).collect()
}

/// Node di bawah titik `p` (yang paling atas).
pub fn node_at(app: &App, view: Rect, p: Vec2, u: f32) -> Option<usize> {
    let g = app.graph()?;
    g.nodes.iter().enumerate().rev().find(|(_, n)| node_rect(n, app, view, u).contains(p)).map(|x| x.0)
}

/// Menggambar graf dan menanggapi ketukan.
pub fn node_editor(app: &mut App, input: &Input, view: Rect, u: f32) {
    panel(view, rgb(35, 35, 35));
    let step = 20.0 * u;
    let offset = vec2((app.node_pan.x * u).rem_euclid(step), (app.node_pan.y * u).rem_euclid(step));
    let mut x = view.x + offset.x;
    while x < view.x + view.w {
        let mut y = view.y + offset.y;
        while y < view.y + view.h {
            draw_rectangle(x, y, 1.5, 1.5, rgb(75, 75, 75));
            y += step;
        }
        x += step;
    }
    let Some(g) = app.graph().cloned() else { return };
    let rects: Vec<Rect> = g.nodes.iter().map(|n| node_rect(n, app, view, u)).collect();
    for (to, n) in g.nodes.iter().enumerate() {
        for slot in 0..n.kind.inputs().len() {
            if let Some(from) = n.inputs[slot] {
                let (a, b) = (output_socket(rects[from], u), input_socket(rects[to], slot, u));
                // Kabel melengkung.
                let at = |t: f32| vec2(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t * t * (3.0 - 2.0 * t));
                for k in 0..16 {
                    let (p, q) = (at(k as f32 / 16.0), at((k + 1) as f32 / 16.0));
                    draw_line(p.x, p.y, q.x, q.y, 1.5 * u, rgb(199, 199, 41));
                }
            }
        }
    }
    for (k, n) in g.nodes.iter().enumerate() {
        let r = rects[k];
        if app.node_selected == Some(k) {
            rounded(Rect::new(r.x - 1.5 * u, r.y - 1.5 * u, r.w + 3.0 * u, r.h + 3.0 * u), 5.0 * u, WHITE);
        }
        rounded(r, 4.0 * u, rgb(70, 70, 70));
        let title = match n.kind {
            NodeKind::Principled | NodeKind::GeoOutput => rgb(43, 101, 43),
            NodeKind::GeoShape | NodeKind::GeoInput => rgb(121, 70, 29),
            NodeKind::Image | NodeKind::Checker | NodeKind::Noise | NodeKind::Gradient | NodeKind::Voronoi | NodeKind::Wave | NodeKind::Brick | NodeKind::WhiteNoise | NodeKind::Fractal | NodeKind::Magic | NodeKind::Hexagon => rgb(121, 70, 29),
            NodeKind::Mix | NodeKind::Math => rgb(46, 85, 122),
            _ => rgb(100, 50, 70),
        };
        rounded(Rect::new(r.x, r.y, r.w, 16.0 * u), 4.0 * u, title);
        let volume = k == 0 && !app.geo_view && app.active().is_some_and(|o| o.volume > 0.0);
        centered(if volume { "Principled Volume" } else { n.kind.name() }, Rect::new(r.x, r.y, r.w, 16.0 * u), 9.5 * u, TEXT);
        let names = if volume { &NodeKind::VOLUME_INPUTS[..] } else { n.kind.inputs() };
        for (slot, name) in names.iter().enumerate() {
            let s = input_socket(r, slot, u);
            draw_circle(s.x, s.y, 4.0 * u, rgb(199, 199, 41));
            label(name, s.x + 8.0 * u, s.y + 3.5 * u, 9.0 * u, TEXT);
        }
        if n.kind.inputs().is_empty() {
            let body = Rect::new(r.x + 6.0 * u, r.y + 19.0 * u, r.w - 12.0 * u, 12.0 * u);
            match n.kind {
                NodeKind::Rgb => rounded(body, 2.0 * u, Color::new(n.color.x, n.color.y, n.color.z, 1.0)),
                NodeKind::Value => centered(&format!("{:.2}", n.value), body, 9.0 * u, TEXT),
                NodeKind::Noise | NodeKind::Voronoi | NodeKind::Wave => centered(&format!("Skala {:.1}", n.value), body, 9.0 * u, TEXT),
                NodeKind::Gradient => centered("bola: tengah - tepi", body, 9.0 * u, DIM),
                NodeKind::GeoInput => centered("mesh objek", body, 9.0 * u, DIM),
                NodeKind::Coordinate => centered(n.kind.ops()[n.op as usize % 2], body, 9.0 * u, TEXT),
                NodeKind::GeoShape => centered(["Kubus", "Bola", "Silinder", "Kerucut", "Donat", "Bidang"][n.op as usize % 6], body, 9.0 * u, TEXT),
                _ => centered("tekstur objek", body, 9.0 * u, DIM),
            }
        }
        if k != 0 {
            let s = output_socket(r, u);
            draw_circle(s.x, s.y, if app.node_link == Some(k) { 7.0 * u } else { 4.5 * u }, if app.node_link == Some(k) { WHITE } else { rgb(199, 199, 41) });
        }
    }
    let groups = node_groups(app);
    for (k, name) in groups.iter().enumerate() {
        if button(input, group_bar(view, k, u), name, app.node_group.min(groups.len() - 1) == k) {
            app.node_group = k;
        }
    }
    let kinds = group_nodes(app);
    let mut added = false;
    for (k, &kind) in kinds.iter().enumerate() {
        let r = add_bar(view, k, u);
        let name = if kind == NodeKind::Image { "+ Image".to_string() } else { format!("+ {}", kind.name()) };
        if button(input, r, &name, false) {
            app.add_node(kind);
            added = true;
        }
    }
    let Some(p) = input.tap.filter(|p| view.contains(*p) && !added && !(0..kinds.len()).any(|k| add_bar(view, k, u).contains(*p)) && !(0..groups.len()).any(|k| group_bar(view, k, u).contains(*p))) else { return };
    let reach = 10.0 * u;
    for k in (0..g.nodes.len()).rev() {
        if k != 0 && output_socket(rects[k], u).distance(p) < reach {
            app.node_link = if app.node_link == Some(k) { None } else { Some(k) };
            return;
        }
        for slot in 0..g.nodes[k].kind.inputs().len() {
            if input_socket(rects[k], slot, u).distance(p) >= reach {
                continue;
            }
            match app.node_link.take() {
                Some(from) => {
                    app.snapshot();
                    if !app.graph_mut().is_some_and(|g| g.link(from, k, slot)) {
                        app.message = "Sambungan itu membentuk lingkaran".into();
                    }
                }
                None if g.nodes[k].inputs[slot].is_some() => {
                    app.snapshot();
                    if let Some(g) = app.graph_mut() {
                        g.nodes[k].inputs[slot] = None;
                    }
                }
                None => app.message = "Ketuk titik keluaran dulu".into(),
            }
            return;
        }
    }
    let hit = node_at(app, view, p, u);
    if hit != app.node_selected {
        app.node_second = false;
        app.scroll = 0.0;
    }
    app.node_selected = hit;
    app.node_link = None;
    app.tab = if app.geo_view { Tab::Modifier } else { Tab::Material };
}

// ---------- Menu tarik-turun ----------

#[derive(Clone, Copy)]
enum Command {
    Home,
    New,
    Save,
    Open,
    Undo,
    Redo,
    SelectAll,
    Do(Act),
    Add(Shape2),
    Mode(Mode),
    Mcp,
}

fn menu_items(menu: Menu) -> Vec<(&'static str, Command)> {
    use Command::*;
    match menu {
        Menu::File => vec![("Beranda", Home), ("Proyek baru", New), ("Buka proyek", Open), ("Simpan", Save), ("Simpan sebagai", Do(Act::Pad(Field::SaveAs))), ("Ganti nama", Do(Act::Pad(Field::Rename))), ("Impor OBJ", Do(Act::Import(Format::Obj))), ("Impor STL", Do(Act::Import(Format::Stl))), ("Impor glTF", Do(Act::Import(Format::Gltf))), ("Impor FBX", Do(Act::Import(Format::Fbx))), ("Ekspor OBJ", Do(Act::Export(Format::Obj))), ("Ekspor STL", Do(Act::Export(Format::Stl))), ("Ekspor GLB", Do(Act::Export(Format::Gltf))), ("Ekspor FBX", Do(Act::Export(Format::Fbx))), ("Render", Do(Act::Render)), ("Simpan render PNG", Do(Act::SavePng)), ("Ekspor video", Do(Act::Anim(AnimAct::ExportVideo))), ("Server MCP (AI)", Mcp)],
        Menu::Edit => vec![("Undo", Undo), ("Redo", Redo), ("Duplikat", Do(Act::Duplicate)), ("Hapus", Do(Act::Remove)), ("Pilih semua", SelectAll), ("Input angka", Do(Act::Pad(Field::Apply)))],
        Menu::Add => vec![
            ("Kubus", Add(Shape2::Mesh(Shape::Cube))),
            ("Bidang", Add(Shape2::Mesh(Shape::Plane))),
            ("Silinder", Add(Shape2::Mesh(Shape::Cylinder))),
            ("Kerucut", Add(Shape2::Mesh(Shape::Cone))),
            ("Bola", Add(Shape2::Mesh(Shape::Sphere))),
            ("Donat", Add(Shape2::Mesh(Shape::Torus))),
            ("Kurva", Add(Shape2::Curve)),
            ("Teks", Add(Shape2::Text)),
            ("Lampu titik", Add(Shape2::Lamp)),
            ("Matahari", Add(Shape2::Sun)),
            ("Spot", Add(Shape2::Spot)),
            ("Area", Add(Shape2::Area)),
            ("Kamera", Add(Shape2::Camera)),
            ("Angin (Force)", Add(Shape2::Wind)),
            ("Armature", Add(Shape2::Armature)),
            ("Grease Pencil", Add(Shape2::Grease)),
            ("Pohon pinus", Add(Shape2::Nature(crate::scene::NatureKind::Pine))),
            ("Pohon daun", Add(Shape2::Nature(crate::scene::NatureKind::Tree))),
            ("Batu", Add(Shape2::Nature(crate::scene::NatureKind::Rock))),
            ("Tanah", Add(Shape2::Nature(crate::scene::NatureKind::Terrain))),
            ("Rumput", Add(Shape2::Nature(crate::scene::NatureKind::Grass))),
        ],
        Menu::Mode => vec![("Object Mode", Mode(crate::app::Mode::Object)), ("Edit Mode", Mode(crate::app::Mode::Edit)), ("Sculpt Mode", Mode(crate::app::Mode::Sculpt)), ("Texture Paint", Mode(crate::app::Mode::Paint)), ("Pose Mode", Mode(crate::app::Mode::Pose)), ("Weight Paint", Mode(crate::app::Mode::Weight)), ("Draw (Grease)", Mode(crate::app::Mode::Draw))],
        Menu::Object => vec![
            ("Duplikat", Do(Act::Duplicate)),
            ("Hapus", Do(Act::Remove)),
            ("Gabung (join)", Do(Act::Join)),
            ("Jadikan parent", Do(Act::Parent)),
            ("Lepas parent", Do(Act::Unparent)),
            ("Origin ke tengah", Do(Act::OriginToGeometry)),
            ("Origin ke kursor", Do(Act::OriginToCursor)),
            ("Kursor ke nol", Do(Act::CursorOrigin)),
        ],
    }
}

const MENU_ROWS: usize = 8;

/// Kotak menu tarik-turun yang sedang terbuka.
fn menu_area(app: &App, l: &Layout, u: f32) -> Option<Rect> {
    let open = app.menu?;
    let count = menu_items(open).len();
    let anchor = menu_button(open, l, app, u);
    let columns = count.div_ceil(MENU_ROWS);
    Some(Rect::new(anchor.x, anchor.y + anchor.h, columns as f32 * 112.0 * u + 6.0 * u, count.min(MENU_ROWS) as f32 * 22.0 * u + 6.0 * u))
}

fn on_menu_button(app: &App, l: &Layout, p: Vec2, u: f32) -> bool {
    let header: &[Menu] = if app.mode_now() == Mode::Object { &[Menu::File, Menu::Edit, Menu::Add, Menu::Mode, Menu::Object] } else { &[Menu::File, Menu::Edit, Menu::Add, Menu::Mode] };
    header.iter().any(|&m| menu_button(m, l, app, u).contains(p))
}

/// Selagi menu terbuka, bar atas hanya menerima ketukan pada tombol menu lain.
pub fn passes_menu(app: &App, l: &Layout, p: Vec2, u: f32) -> bool {
    app.menu.is_none() || (on_menu_button(app, l, p, u) && !menu_area(app, l, u).is_some_and(|r| r.contains(p)))
}

pub fn menu(app: &mut App, input: &Input, l: &Layout, u: f32) {
    let Some(open) = app.menu else { return };
    let items = menu_items(open);
    let Some(back) = menu_area(app, l, u) else { return };
    let (row, per, w) = (22.0 * u, MENU_ROWS, 112.0 * u);
    rounded(back, 4.0 * u, Color::new(0.09, 0.09, 0.09, 0.97));
    let mut chosen = None;
    for (n, (name, command)) in items.into_iter().enumerate() {
        let r = Rect::new(back.x + 3.0 * u + (n / per) as f32 * w, back.y + 3.0 * u + (n % per) as f32 * row, w, row);
        if matches!(command, Command::Mode(m) if m == app.mode_now()) {
            rounded(r, 3.0 * u, BLUE_ON);
        }
        label(name, r.x + 8.0 * u, r.y + 14.5 * u, base_size(u), TEXT);
        if input.hit(r) {
            chosen = Some(command);
        }
    }
    // Ketukan di mana pun menutup menu (kecuali tombol menu, sudah ditangani).
    if input.tap.is_some_and(|p| back.contains(p) || !on_menu_button(app, l, p, u)) {
        app.menu = None;
    }
    match chosen {
        Some(Command::Home) => app.go_home(),
        Some(Command::New) => app.new_project(),
        Some(Command::Save) => app.message = if app.save() { "Tersimpan".into() } else { "Gagal menyimpan".into() },
        Some(Command::Open) => app.show_projects(),
        Some(Command::Undo) => app.history(true),
        Some(Command::Redo) => app.history(false),
        Some(Command::SelectAll) => app.select_all(),
        Some(Command::Do(act)) => app.act(act, l.view),
        Some(Command::Add(what)) => {
            app.set_mode(Mode::Object);
            app.add(what);
        }
        Some(Command::Mode(mode)) => app.set_mode(mode),
        Some(Command::Mcp) => app.mcp.open = true,
        None => {}
    }
}

/// Keypad angka / huruf milik aplikasi, menutupi layar selama terbuka.
pub fn keypad(app: &mut App, input: &Input, u: f32) {
    let Some(pad) = &mut app.pad else { return };
    draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.0, 0.0, 0.0, 0.6));
    let rows: &[&str] = if pad.letters { &["1234567890", "QWERTYUIOP", "ASDFGHJKL", "ZXCVBNM.,!?"] } else { &["789", "456", "123", "-0."] };
    let key = if pad.letters { 36.0 * u } else { 52.0 * u };
    let columns = if pad.letters { 11.0 } else { 3.0 };
    let width = (key * columns).max(220.0 * u);
    let left = (screen_width() - width) / 2.0;
    let top = 40.0 * u;
    rounded(Rect::new(left - 8.0 * u, top, width + 16.0 * u, 280.0 * u), 6.0 * u, PANEL);
    label(&pad.title, left, top + 20.0 * u, 15.0 * u, DIM);
    rounded(Rect::new(left, top + 28.0 * u, width, 34.0 * u), 3.0 * u, BAR);
    label(&format!("{}_", pad.buffer), left + 8.0 * u, top + 51.0 * u, 20.0 * u, WHITE);
    let mut y = top + 70.0 * u;
    for line in rows {
        let w = width / line.len() as f32;
        for (i, c) in line.chars().enumerate() {
            if button(input, Rect::new(left + i as f32 * w, y, w, 40.0 * u), &c.to_string(), false) && pad.buffer.len() < 24 {
                pad.buffer.push(c);
            }
        }
        y += 40.0 * u;
    }
    let third = width / 3.0;
    let cell = |i: usize| Rect::new(left + i as f32 * third, y, third, 40.0 * u);
    if pad.letters {
        if button(input, cell(1), "Spasi", false) && pad.buffer.len() < 24 {
            pad.buffer.push(' ');
        }
    } else if button(input, cell(1), "Kosongkan", false) {
        pad.buffer.clear();
    }
    if button(input, cell(0), "Hapus", false) {
        pad.buffer.pop();
    }
    if button(input, cell(2), "OK", true) {
        app.confirm_pad();
        return;
    }
    if button(input, Rect::new(left + width - 60.0 * u, top + 2.0 * u, 60.0 * u, 24.0 * u), "Batal", false) {
        app.pad = None;
    }
}
