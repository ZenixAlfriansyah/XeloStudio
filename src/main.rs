//! Xelo by Kenzylynx: editor 3D ringan, khusus layar landscape.
mod anim;
mod anim_ui;
mod animx;
mod app;
mod audio;
mod extra;
mod files;
mod gizmo;
mod home;
mod icons;
mod izin;
mod mcp;
mod preview;
mod projects;
mod scene;
mod studio;
mod system;
mod ui;
mod update;
mod view3d;

use app::{App, Tool};
use macroquad::prelude::*;
use studio::Editor;
use ui::{button, label, Input};

fn window_conf() -> Conf {
    Conf {
        window_title: "Xelo by Kenzylynx".to_owned(),
        window_width: 1280,
        window_height: 640,
        fullscreen: cfg!(target_os = "android"),
        ..Default::default()
    }
}

/// Layar penghalang selama izin penyimpanan belum diberikan.
fn permission_screen(tap: Option<Vec2>) {
    let u = screen_height() / 400.0;
    clear_background(Color::new(0.14, 0.14, 0.15, 1.0));
    let centered = |text: &str, y: f32, size: f32, color: Color| {
        let m = measure_text(text, None, size as u16, 1.0);
        label(text, (screen_width() - m.width) / 2.0, y, size, color);
    };
    centered("Izin penyimpanan diperlukan", 120.0 * u, 24.0 * u, WHITE);
    centered("Xelo perlu membuka berkas Anda dan menyimpan hasil ke folder Xelo.", 155.0 * u, 15.0 * u, LIGHTGRAY);
    centered("Aktifkan izinnya, lalu kembali ke aplikasi.", 177.0 * u, 15.0 * u, LIGHTGRAY);
    let input = Input { tap };
    let x = screen_width() / 2.0 - 110.0 * u;
    if button(&input, Rect::new(x, 205.0 * u, 220.0 * u, 42.0 * u), "Beri Izin", true) {
        izin::request();
    }
    if button(&input, Rect::new(x, 257.0 * u, 220.0 * u, 36.0 * u), "Buka Pengaturan Aplikasi", false) {
        izin::open_settings();
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    // Huruf DejaVu Sans, seperti yang dipakai Blender.
    if let Ok(font) = load_ttf_font_from_bytes(include_bytes!("../assets/font.ttf")) {
        set_default_font(font);
    }
    system::install_crash_log();
    let mut app = App::new();
    app.go_home();
    update::start();
    if let Some(notice) = system::crash_notice() {
        app.message = notice;
    }

    let mut start = Vec2::ZERO;
    let mut last = Vec2::ZERO;
    let mut down = false;
    let mut moved = false;
    let mut pinch: Option<(f32, Vec2)> = None;
    let mut multi_finger = false;
    let mut sculpting = false;
    let mut on_controls = false;
    // Sentuhan yang dimulai di pemilih warna: 1 kotak, 2 hue.
    let mut picking = 0;
    let mut painting = false;
    let mut pencil = false;
    let mut node_drag: Option<usize> = None;
    let mut track = Rect::new(0.0, 0.0, 0.0, 0.0);

    let mut allowed = izin::granted();
    let mut checked = get_time();
    if !allowed {
        izin::request();
    }

    let mut folder_ready = false;
    loop {
        // Folder hasil ekspor dibuat begitu izin ada, supaya langsung terlihat.
        if allowed && !folder_ready {
            folder_ready = std::fs::create_dir_all(files::EXPORT).is_ok();
        }
        // Selama belum diizinkan, editor tidak bisa dipakai. Dicek tiap setengah detik.
        if !allowed {
            if get_time() - checked > 0.5 {
                allowed = izin::granted();
                checked = get_time();
            }
            if !allowed {
                permission_screen(is_mouse_button_released(MouseButton::Left).then(|| mouse_position().into()));
                next_frame().await;
                continue;
            }
        }
        // Permintaan AI ditunda selagi jari menggambar/menyeret.
        if !down {
            mcp::poll(&mut app);
        }
        // Selama ekspor video, layar hanya menampilkan kemajuan.
        if app.anim.video.is_some() {
            video_screen(&mut app);
            next_frame().await;
            continue;
        }
        let u = screen_height() / 400.0;
        // Beranda menggantikan seluruh editor selama terbuka.
        if app.home.is_some() {
            home::frame(&mut app, u);
            if app.dirty {
                app.sim_reset();
                if !app.save() {
                    app.message = "Gagal menyimpan otomatis".into();
                }
            }
            next_frame().await;
            continue;
        }
        let layout = ui::layout(u);
        let full = layout.view;
        // Geometry Nodes: hasil di atas, node di bawah.
        let split = app.editor == Editor::Nodes && app.geo_view;
        let view = if split { Rect::new(full.x, full.y, full.w, full.h * 0.45) } else { full };
        let node_view = if split { Rect::new(full.x, full.y + view.h, full.w, full.h - view.h) } else { full };
        let fingers: Vec<Vec2> = touches().iter().map(|t| t.position).collect();
        let mouse: Vec2 = mouse_position().into();
        let mut input = Input { tap: None };
        app.edit &= app.selected.is_some();
        app.check_mode();
        let menu_was_open = app.menu.is_some();
        // Keypad dan daftar proyek menutupi seluruh layar.
        let mcp_was_open = app.mcp.open;
        let pad_was_open = mcp_was_open || app.pad.is_some() || app.browser.is_some() || app.file_picker.is_some();
        let browser_was_open = app.browser.is_some();
        let picker_was_open = app.file_picker.is_some();
        // Jari di viewport tidak boleh bekerja saat menu atau keypad terbuka.
        let free = !menu_was_open && !pad_was_open && app.render.is_none();

        if fingers.len() >= 2 {
            // Dua jari: cubit untuk zoom, geser untuk memindah pandangan.
            app.leave_camera();
            let spread = fingers[0].distance(fingers[1]).max(1.0);
            let mid = (fingers[0] + fingers[1]) * 0.5;
            if let Some((old_spread, old_mid)) = pinch {
                app.cam.dist = (app.cam.dist * old_spread / spread).clamp(3.0, 60.0);
                let unit = app.cam.dist / (view.w.min(view.h) * 1.2);
                let d = mid - old_mid;
                app.cam.target = app.cam.target.sub(app.cam.right().mul(d.x * unit)).add(app.cam.up().mul(d.y * unit));
            }
            pinch = Some((spread, mid));
            multi_finger = true;
            app.drag = None;
            app.knife = None;
            app.line.clear();
            pencil = false;
            app.stroke_end();
        } else {
            pinch = None;
        }

        if is_mouse_button_pressed(MouseButton::Left) && !multi_finger {
            down = true;
            moved = false;
            start = mouse;
            last = mouse;
            // Menyentuh objek dengan kuas = memahat; menyentuh ruang kosong = memutar.
            on_controls = app.editor == Editor::View && ui::floating(&app, &layout, mouse, u);
            let in_view = free && !on_controls && view.contains(mouse) && app.editor == Editor::View;
            painting = in_view && app.tool == Tool::Paint && app.paint_begin(mouse, view);
            pencil = in_view && app.tool == Tool::Pencil && app.pencil_begin(mouse, view);
            if free && app.editor == Editor::Graph && view.contains(mouse) {
                app.graph_press(mouse, view, u);
            }
            node_drag = if free && app.editor == Editor::Nodes && node_view.contains(mouse) && mouse.y > node_view.y + 28.0 * u { ui::node_at(&app, node_view, mouse, u) } else { None };
            picking = match app.picker.filter(|_| free) {
                Some((square, _)) if square.contains(mouse) => 1,
                Some((_, bar)) if bar.contains(mouse) => 2,
                _ => 0,
            };
            if picking > 0 && app.tool != Tool::Paint {
                app.snapshot();
            }
            sculpting = matches!(app.tool, Tool::Sculpt | Tool::Weight) && in_view && app.stroke_begin(mouse, view);
        }
        if down && !multi_finger && is_mouse_button_down(MouseButton::Left) && !pad_was_open {
            let d = mouse - last;
            if track.contains(start) {
                let t = app.anim.timeline;
                app.set_frame((t.start as f32 + (mouse.x - track.x) / track.w * (t.end - t.start) as f32).round());
                moved = true;
            } else if picking > 0 {
                if let Some((square, bar)) = app.picker {
                    let mut hsv = app.hsv();
                    if picking == 1 {
                        hsv[1] = (mouse.x - square.x) / square.w;
                        hsv[2] = 1.0 - (mouse.y - square.y) / square.h;
                    } else {
                        hsv[0] = (mouse.y - bar.y) / bar.h;
                    }
                    app.set_hsv(hsv);
                }
                moved = true;
            } else if painting {
                if mouse.distance(last) > 2.0 * u {
                    app.paint_move(mouse, view);
                    moved = true;
                    last = mouse;
                }
            } else if pencil {
                if mouse.distance(last) > 3.0 * u {
                    app.pencil_move(mouse, view);
                    moved = true;
                    last = mouse;
                }
            } else if app.editor != Editor::View && full.contains(start) && free {
                let first = !moved;
                moved |= mouse.distance(start) > 6.0 * u;
                if moved && app.editor == Editor::Graph {
                    app.graph_drag(mouse, view, u, first);
                } else if moved && app.editor == Editor::Nodes {
                    let by = d / u;
                    match node_drag {
                        Some(k) => {
                            if let Some(n) = app.graph_mut().and_then(|g| g.nodes.get_mut(k)) {
                                (n.x, n.y) = (n.x + by.x, n.y + by.y);
                                app.dirty = true;
                            }
                        }
                        None => app.node_pan += by,
                    }
                }
            } else if sculpting {
                if mouse.distance(last) > if app.brush == scene::Brush::Grab { u } else { 3.0 * u } {
                    app.stroke_move(mouse, view);
                    moved = true;
                    last = mouse;
                }
            } else if (layout.properties.contains(start) || layout.outliner.contains(start)) && !menu_was_open {
                // Gulir panel properti atau outliner.
                moved |= mouse.distance(start) > 6.0 * u;
                if moved && layout.outliner.contains(start) {
                    app.outline_scroll -= d.y;
                } else if moved {
                    app.scroll -= d.y;
                }
            } else if view.contains(start) && free && !on_controls {
                if !moved && mouse.distance(start) > 6.0 * u {
                    moved = true;
                    app.begin_drag(start, view, u);
                }
                if moved {
                    match app.tool {
                        // Pegangan gizmo mengubah objek; di luar itu jari memutar pandangan.
                        _ if app.drag.is_some() => app.update_drag(d, mouse, view),
                        Tool::Knife => app.knife = Some((start, mouse)),
                        Tool::Select | Tool::Move | Tool::Rotate | Tool::Scale | Tool::Xform | Tool::Sculpt | Tool::Paint | Tool::Weight | Tool::Cursor | Tool::Pencil => {
                            app.leave_camera();
                            app.cam.yaw -= d.x * 0.008;
                            app.cam.pitch = (app.cam.pitch + d.y * 0.008).clamp(-1.5708, 1.5708);
                        }
                    }
                }
            }
            if !sculpting && !painting && !pencil {
                last = mouse;
            }
        }
        if is_mouse_button_released(MouseButton::Left) {
            if down && !moved && !multi_finger {
                input.tap = Some(mouse);
            }
            down = false;
            sculpting = false;
            painting = false;
            if pencil {
                app.pencil_end();
                pencil = false;
            }
            picking = 0;
            app.anim.grabbed = None;
            app.drag = None;
            app.stroke_end();
            if let Some((a, b)) = app.knife.take() {
                app.cut_knife(a, b, view);
            }
        }
        if multi_finger && fingers.is_empty() && !is_mouse_button_down(MouseButton::Left) {
            multi_finger = false;
            down = false;
        }
        let wheel = mouse_wheel().1;
        if wheel != 0.0 {
            app.leave_camera();
            app.cam.dist = (app.cam.dist * if wheel > 0.0 { 0.9 } else { 1.1 }).clamp(3.0, 60.0);
        }
        app.step(get_frame_time());
        app.refresh();
        if !menu_was_open && !pad_was_open {
            if let Some(p) = input.tap.filter(|p| view.contains(*p) && !ui::floating(&app, &layout, *p, u)) {
                if app.render.is_some() {
                    // Ketukan pada tombol Simpan PNG tidak menutup gambar.
                    if !render_button(view, u).contains(p) {
                        app.render = None;
                    }
                } else if app.editor != Editor::View {
                } else if app.tool == Tool::Cursor {
                    app.place_cursor(p, view);
                } else if !matches!(app.tool, Tool::Sculpt | Tool::Paint | Tool::Weight | Tool::Pencil) {
                    app.pick(p, view);
                }
            }
        }

        // Viewport digambar dulu; panel menutupi garis yang keluar batas.
        clear_background(BLACK);
        app.sync_textures();
        if app.editor == Editor::View || app.render.is_some() || split {
            view3d::draw(&app, if app.render.is_some() { full } else { view });
        } else if app.editor == Editor::Uv {
            ui::uv_editor(&app, view, u);
        }
        if app.editor == Editor::View && app.render.is_none() {
            preview::draw(&mut app, view, down);
        }
        if let Some((tracer, _)) = &mut app.render {
            let began = get_time();
            while tracer.row < tracer.height && get_time() - began < 0.03 {
                tracer.render_row();
            }
        }
        show_render(&mut app, view, u);
        // Goresan Grease Pencil yang sedang digambar.
        for pair in app.line.windows(2) {
            if let (Some(a), Some(b)) = (app.project(pair[0], view), app.project(pair[1], view)) {
                let c = app.active().map_or(scene::V3::ZERO, |o| o.material.rgb);
                draw_line(a.0, a.1, b.0, b.1, 3.0 * u, Color::new(c.x, c.y, c.z, 1.0));
            }
        }
        if app.editor == Editor::View && app.render.is_none() {
            if let Some(g) = app.gizmo(view, u) {
                g.draw(app.drag.as_ref().and_then(|d| d.grip), u);
            }
        }
        if let Some((a, b)) = app.knife {
            draw_line(a.x, a.y, b.x, b.y, 2.0 * u, YELLOW);
        }
        // Lingkaran kuas mengikuti jari saat memahat.
        if sculpting && down {
            let at: Vec2 = mouse_position().into();
            if let Some(center) = app.brush_point(at, view) {
                let edge = center.add(app.cam.right().mul(app.brush_radius));
                if let (Some(a), Some(b)) = (app.project(center, view), app.project(edge, view)) {
                    draw_circle_lines(at.x, at.y, vec2(b.0 - a.0, b.1 - a.1).length(), 1.5 * u, ui::ACTIVE_TEXT);
                }
            }
        }

        // Saat keypad atau menu terbuka, tombol di belakangnya tidak menerima ketukan.
        let under = Input { tap: input.tap.filter(|_| !pad_was_open && !menu_was_open) };
        if app.render.is_some() {
            if button(&under, render_button(view, u), "Simpan PNG", true) {
                app.save_render();
            }
            label(&app.message, view.x + 8.0 * u, view.y + 16.0 * u, 12.0 * u, ui::ACTIVE_TEXT);
        } else if app.editor == Editor::Nodes {
            ui::node_editor(&mut app, &under, node_view, u);
            label(&app.message, node_view.x + 8.0 * u, node_view.y + node_view.h - 8.0 * u, 11.0 * u, ui::ACTIVE_TEXT);
        } else if app.editor == Editor::Graph {
            anim_ui::graph_editor(&mut app, &under, view, u);
            label(&app.message, view.x + 48.0 * u, view.y + 40.0 * u, 9.0 * u, ui::ACTIVE_TEXT);
        } else if app.editor == Editor::View {
            anim_ui::bones(&app, view, u);
            ui::overlay(&app, &layout, u);
            ui::tool_bar(&mut app, &under, &layout, u);
            ui::navigation(&mut app, &under, &layout, u);
        }
        track = ui::timeline(&mut app, &under, layout.timeline, u);
        app.refresh();
        ui::properties(&mut app, &under, layout.properties, view, u);
        app.refresh();
        ui::outliner(&mut app, &under, layout.outliner, u);
        // Tombol menu tetap bisa diketuk selagi menu terbuka.
        let bars = Input { tap: input.tap.filter(|&p| !pad_was_open && (!menu_was_open || ui::passes_menu(&app, &layout, p, u))) };
        ui::header(&mut app, &bars, &layout, u);
        ui::top_bar(&mut app, &bars, &layout, u);
        ui::status_bar(&app, layout.status, u);
        if menu_was_open {
            ui::menu(&mut app, &Input { tap: input.tap }, &layout, u);
        }
        ui::keypad(&mut app, &Input { tap: input.tap.filter(|_| pad_was_open && !mcp_was_open && !browser_was_open && !picker_was_open) }, u);
        projects::browser(&mut app, &Input { tap: input.tap.filter(|_| browser_was_open) }, u);
        files::picker(&mut app, &Input { tap: input.tap.filter(|_| picker_was_open) }, u);
        mcp::draw(&mut app, &Input { tap: input.tap.filter(|_| mcp_was_open) }, u);

        if !down {
            app.auto_key();
        }

        // Simpan otomatis setelah perubahan selesai; simulasi dihitung ulang.
        if app.dirty && !down {
            app.sim_reset();
            if !app.save() {
                app.message = "Gagal menyimpan otomatis".into();
            }
        }
        next_frame().await
    }
}

/// Layar kemajuan ekspor video.
fn video_screen(app: &mut App) {
    app.video_tick();
    let u = screen_height() / 400.0;
    clear_background(Color::new(0.14, 0.14, 0.15, 1.0));
    let Some(video) = &app.anim.video else { return };
    let (w, h) = video.size;
    let t = app.anim.timeline;
    let total = t.end - t.start + 1;
    let done = video.frames.len() as u32;
    let preview = video.tracer.as_ref().map(|t| Texture2D::from_rgba8(t.width as u16, t.height as u16, &t.pixels));
    if let Some(texture) = preview {
        let k = (screen_width() * 0.8 / w as f32).min(screen_height() * 0.65 / h as f32);
        let size = vec2(w as f32 * k, h as f32 * k);
        draw_texture_ex(&texture, (screen_width() - size.x) / 2.0, 50.0 * u, WHITE, DrawTextureParams { dest_size: Some(size), ..Default::default() });
    }
    label(&format!("Membuat video: frame {}/{total} ({w}x{h}, {} fps)", done + 1, t.fps), 20.0 * u, 30.0 * u, 15.0 * u, WHITE);
    draw_rectangle(20.0 * u, 36.0 * u, (screen_width() - 40.0 * u) * done as f32 / total as f32, 6.0 * u, ui::BLUE_ON);
    let input = Input { tap: is_mouse_button_released(MouseButton::Left).then(|| mouse_position().into()) };
    if button(&input, Rect::new(screen_width() / 2.0 - 60.0 * u, screen_height() - 44.0 * u, 120.0 * u, 32.0 * u), "Batal", false) {
        if let Some(video) = app.anim.video.take() {
            app.finish_video(video, false);
        }
    }
}

/// Menampilkan gambar render; diperbarui hanya bila baris atau efek berubah.
fn show_render(app: &mut App, view: Rect, u: f32) {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    app.backdrop.bloom.to_bits().hash(&mut h);
    for e in &app.comp {
        (e.kind, e.amount.to_bits()).hash(&mut h);
    }
    let Some((tracer, texture)) = &app.render else { return };
    let key = (tracer.row, h.finish());
    if texture.is_none() || key != app.comp_shown {
        let bytes = app.composed(tracer);
        let image = Image { bytes, width: tracer.width as u16, height: tracer.height as u16 };
        app.comp_shown = key;
        if let Some((_, texture)) = &mut app.render {
            match texture {
                Some(t) => t.update(&image),
                None => *texture = Some(Texture2D::from_image(&image)),
            }
        }
    }
    if let Some((_, Some(t))) = &app.render {
        let params = DrawTextureParams { dest_size: Some(vec2(view.w, view.h)), ..Default::default() };
        draw_texture_ex(t, view.x, view.y, WHITE, params);
    }
    label("Ketuk gambar untuk menutup", view.x + 48.0 * u, view.y + view.h - 8.0 * u, 12.0 * u, WHITE);
}

fn render_button(view: Rect, u: f32) -> Rect {
    Rect::new(view.x + view.w - 96.0 * u, view.y + view.h - 28.0 * u, 90.0 * u, 22.0 * u)
}
