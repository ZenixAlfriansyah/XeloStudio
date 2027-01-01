//! Beranda: daftar proyek, templat, dan cadangan sebelum masuk editor.

use crate::app::{App, Field};
use crate::files::Pick;
use crate::icons::{self, Icon};
use crate::projects::{library, BACKUPS};
use crate::scene::*;
use crate::ui::{centered, keypad, label, rounded, Input};
use macroquad::prelude::*;
use std::collections::HashMap;
use std::time::SystemTime;

const BACK: Color = Color::new(0.094, 0.098, 0.110, 1.0);
const SIDE: Color = Color::new(0.118, 0.122, 0.137, 1.0);
const CARD: Color = Color::new(0.153, 0.161, 0.180, 1.0);
const SOFT: Color = Color::new(0.204, 0.216, 0.243, 1.0);
const LINE: Color = Color::new(0.235, 0.247, 0.275, 1.0);
const ACCENT: Color = Color::new(0.231, 0.510, 0.965, 1.0);
const DANGER: Color = Color::new(0.760, 0.230, 0.240, 1.0);
const TEXT: Color = Color::new(0.930, 0.937, 0.950, 1.0);
const DIM: Color = Color::new(0.600, 0.620, 0.670, 1.0);

const THUMB_W: usize = 240;
const THUMB_H: usize = 135;

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Recent,
    All,
    Templates,
    Backups,
}

const TABS: [(Tab, &str, Icon); 4] = [(Tab::Recent, "Terbaru", Icon::Focus), (Tab::All, "Semua Proyek", Icon::Collection), (Tab::Templates, "Template", Icon::Mesh), (Tab::Backups, "Cadangan", Icon::Object)];

struct Item {
    name: String,
    modified: SystemTime,
    objects: usize,
}

pub struct Home {
    tab: Tab,
    /// Kata yang dicari (kosong = semua).
    pub query: String,
    /// Proyek yang sedang diatur lewat tombol tiga titik.
    pub target: String,
    menu: bool,
    confirm: bool,
    items: Vec<Item>,
    backups: Vec<String>,
    scroll: f32,
    /// (awal sentuhan, posisi terakhir, sudah digeser)
    press: Option<(Vec2, Vec2, bool)>,
    thumbs: HashMap<String, Texture2D>,
    /// Gambar kecil yang sedang dihitung sedikit demi sedikit.
    job: Option<(String, Tracer)>,
    notice: (String, f64),
}

enum Act {
    New,
    Template(usize),
    Open(String),
    Import,
    ImportFile(String),
    Backup,
    BackupOne(String),
    Duplicate(String),
    Delete(String),
    Pad(Field),
    Mcp,
    Update,
}

impl Home {
    fn new() -> Home {
        let mut home = Home { tab: Tab::Recent, query: String::new(), target: String::new(), menu: false, confirm: false, items: Vec::new(), backups: Vec::new(), scroll: 0.0, press: None, thumbs: HashMap::new(), job: None, notice: (String::new(), 0.0) };
        home.reload();
        home
    }

    /// Membaca ulang daftar dari penyimpanan.
    fn reload(&mut self) {
        let lib = library();
        self.items = lib
            .list()
            .into_iter()
            .map(|name| {
                let objects = lib.read(&name).ok().and_then(|t| load(&t)).map_or(0, |o| o.len());
                let modified = lib.modified(&name).unwrap_or(SystemTime::UNIX_EPOCH);
                Item { name, modified, objects }
            })
            .collect();
        self.backups = std::fs::read_dir(BACKUPS)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "xelo"))
            .filter_map(|e| e.file_name().into_string().ok())
            .collect();
        self.backups.sort_by_key(|n| n.to_lowercase());
        // Gambar dimuat lagi supaya mengikuti isi terbaru.
        self.thumbs.retain(|k, _| k.starts_with('#'));
        self.job = None;
    }

    fn matches(&self, name: &str) -> bool {
        name.to_lowercase().contains(&self.query.to_lowercase())
    }

    /// Menyiapkan satu gambar kecil; dibatasi waktunya supaya layar tetap halus.
    fn thumbnails(&mut self) {
        if let Some((key, mut tracer)) = self.job.take() {
            let began = get_time();
            while tracer.row < tracer.height && get_time() - began < 0.012 {
                tracer.render_row();
            }
            if tracer.row < tracer.height {
                self.job = Some((key, tracer));
                return;
            }
            let texture = Texture2D::from_rgba8(tracer.width as u16, tracer.height as u16, &tracer.pixels);
            if !key.starts_with('#') {
                let _ = std::fs::write(library().thumb(&key), png(tracer.width, tracer.height, &tracer.pixels));
            }
            self.thumbs.insert(key, texture);
            return;
        }
        if self.tab == Tab::Templates {
            if let Some(k) = (0..TEMPLATES.len()).find(|k| !self.thumbs.contains_key(&format!("#{k}"))) {
                let (objects, backdrop) = template(k);
                self.job = Some((format!("#{k}"), tracer(objects, backdrop, 1)));
            }
            return;
        }
        let lib = library();
        let Some(item) = self.items.iter().find(|i| !self.thumbs.contains_key(&i.name)) else { return };
        let name = item.name.clone();
        let fresh = std::fs::metadata(lib.thumb(&name)).and_then(|m| m.modified()).is_ok_and(|t| t >= item.modified);
        if fresh {
            if let Ok(bytes) = std::fs::read(lib.thumb(&name)) {
                if let Ok(image) = Image::from_file_with_format(&bytes, Some(ImageFormat::Png)) {
                    self.thumbs.insert(name, Texture2D::from_image(&image));
                    return;
                }
            }
        }
        let text = lib.read(&name).unwrap_or_default();
        let objects = load(&text).unwrap_or_default();
        self.job = Some((name, tracer(objects, Backdrop::load(&text), Timeline::load(&text).start)));
    }
}

fn tracer(mut objects: Vec<Object>, backdrop: Backdrop, frame: u32) -> Tracer {
    for o in &mut objects {
        o.animate(frame as f32);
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
    let mut tracer = Tracer::new(&shown, framing(&shown), THUMB_W, THUMB_H);
    tracer.backdrop = backdrop;
    tracer
}

fn ago(time: SystemTime) -> String {
    let s = time.elapsed().map_or(0, |d| d.as_secs());
    match s {
        0..=59 => "Baru saja".into(),
        60..=3599 => format!("{} menit lalu", s / 60),
        3600..=86_399 => format!("{} jam lalu", s / 3600),
        _ => format!("{} hari lalu", s / 86_400),
    }
}

impl App {
    /// Menyimpan proyek lalu membuka beranda.
    pub fn go_home(&mut self) {
        if !self.keep_current() {
            return;
        }
        self.playing = false;
        self.audio_sync(false, 0.0);
        self.menu = None;
        self.pad = None;
        self.render = None;
        self.home = Some(Home::new());
    }

    pub fn find_project(&mut self, query: String) {
        if let Some(h) = &mut self.home {
            h.query = query.trim().to_string();
            h.scroll = 0.0;
        }
    }

    pub fn rename_card(&mut self, raw: &str) {
        let Some(old) = self.home.as_ref().map(|h| h.target.clone()) else { return };
        if old == self.project {
            self.rename_project(raw);
        } else if let Some(name) = clean_name(raw) {
            self.message = if name != old && library().rename(&old, &name).is_ok() { format!("Nama diganti: {name}") } else { format!("{name} sudah ada atau tidak bisa dipakai") };
        } else {
            self.message = "Nama butuh huruf atau angka".into();
        }
        if let Some(h) = &mut self.home {
            h.reload();
        }
    }

    /// Adegan besar (misalnya tanah) dipaskan ke layar supaya kamera tidak di dalamnya.
    pub(crate) fn fit_view(&mut self) {
        let mut cam = framing(&self.objects);
        if cam.dist > 14.0 {
            cam.dist = cam.dist.min(60.0);
            self.cam = cam;
        }
    }

    fn from_template(&mut self, k: usize) {
        if !self.keep_current() {
            return;
        }
        let lib = library();
        let (objects, backdrop) = template(k);
        let base = TEMPLATES[k].0;
        let name = std::iter::once(base.to_string()).chain((2..).map(|n| format!("{base} {n}"))).find(|n| !lib.exists(n)).unwrap_or_default();
        self.clear_scene();
        self.project = name;
        self.objects = objects;
        self.backdrop = backdrop;
        self.select_only(None);
        self.refresh();
        self.fit_view();
        self.home = None;
        self.remember();
        self.message = format!("Proyek baru: {}", self.project);
    }

    fn run_home(&mut self, act: Act) {
        match act {
            Act::New => self.new_project(),
            Act::Template(k) => self.from_template(k),
            // Proyek yang masih terbuka cukup ditampilkan lagi (undo tetap ada).
            Act::Open(name) if name == self.project && library().exists(&name) => self.home = None,
            Act::Open(name) => {
                if self.keep_current() {
                    self.open_project(&name);
                }
            }
            Act::Import => self.pick_file(Pick::Project),
            Act::ImportFile(file) => self.import_project(&format!("{BACKUPS}/{file}")),
            Act::Backup => self.backup_projects(),
            Act::BackupOne(name) => {
                let ok = self.keep_current() && library().export(&name, std::path::Path::new(BACKUPS)).is_ok();
                self.message = if ok { format!("{name} disalin ke Xelo/Cadangan") } else { "Gagal mencadangkan".into() };
            }
            Act::Duplicate(name) => {
                if self.keep_current() {
                    self.message = match library().duplicate(&name) {
                        Ok(copy) => format!("Disalin jadi {copy}"),
                        Err(_) => "Gagal menyalin".into(),
                    };
                }
            }
            Act::Delete(name) => {
                if library().delete(&name).is_err() {
                    self.message = "Gagal menghapus".into();
                } else {
                    if name == self.project {
                        self.clear_scene();
                        self.project = library().free_name();
                    }
                    self.message = format!("{name} dihapus");
                }
            }
            Act::Pad(field) => self.open_pad(field),
            Act::Mcp => self.mcp.open = true,
            Act::Update => {
                if let Some(release) = crate::update::found() {
                    crate::izin::open_url(&release.url);
                }
            }
        }
    }
}

fn button(input: &Input, r: Rect, text: &str, color: Color, size: f32) -> bool {
    rounded(r, r.h * 0.22, color);
    centered(text, r, size, TEXT);
    input.hit(r)
}

/// Satu frame beranda: sentuhan, gambar, lalu jalankan pilihan.
pub fn frame(app: &mut App, u: f32) {
    let Some(mut home) = app.home.take() else { return };
    let (sw, sh) = (screen_width(), screen_height());
    let top = 44.0 * u;
    let side = 156.0 * u;
    let mouse: Vec2 = mouse_position().into();
    let pad_open = app.pad.is_some();
    let picker_open = app.file_picker.is_some();
    let mcp_open = app.mcp.open;
    let modal = home.menu;
    let overlay = pad_open || picker_open || mcp_open;

    // Ketuk dan geser.
    let mut tap = None;
    if is_mouse_button_pressed(MouseButton::Left) {
        home.press = Some((mouse, mouse, false));
    }
    if let Some((start, last, moved)) = &mut home.press {
        if is_mouse_button_down(MouseButton::Left) {
            *moved |= mouse.distance(*start) > 7.0 * u;
            if *moved && !overlay && !modal && start.x > side && start.y > top {
                home.scroll -= mouse.y - last.y;
            }
            *last = mouse;
        }
    }
    if is_mouse_button_released(MouseButton::Left) {
        tap = home.press.take().filter(|(_, _, moved)| !moved).map(|_| mouse);
    }
    if !overlay && !modal {
        home.scroll -= mouse_wheel().1.signum() * if mouse_wheel().1 == 0.0 { 0.0 } else { 40.0 * u };
    }
    home.thumbnails();

    let base = Input { tap: tap.filter(|_| !overlay && !modal) };
    let mut act = None;
    clear_background(BACK);

    // ---------- Isi ----------
    let left = side + 14.0 * u;
    let width = sw - left - 14.0 * u;
    let update = crate::update::found();
    let head = top + 34.0 * u + if update.is_some() { 44.0 * u } else { 0.0 };
    let under = Input { tap: base.tap.filter(|p| p.x > side && p.y > head) };
    let gap = 10.0 * u;
    let columns = (((width + gap) / (180.0 * u)).floor() as usize).max(1);
    let card_w = (width - gap * (columns - 1) as f32) / columns as f32;
    let card_h = card_w * THUMB_H as f32 / THUMB_W as f32 + 38.0 * u;
    let mut total = 0.0;
    let cell = |n: usize, scroll: f32| Rect::new(left + (n % columns) as f32 * (card_w + gap), head + 4.0 * u + (n / columns) as f32 * (card_h + gap) - scroll, card_w, card_h);
    let seen = |r: Rect| r.y < sh && r.y + r.h > head;
    match home.tab {
        Tab::Recent | Tab::All => {
            let mut shown: Vec<&Item> = home.items.iter().filter(|i| home.matches(&i.name)).collect();
            if home.tab == Tab::Recent {
                shown.sort_by_key(|i| std::cmp::Reverse(i.modified));
            }
            for (n, item) in shown.iter().enumerate() {
                let r = cell(n, home.scroll);
                total = (n / columns + 1) as f32 * (card_h + gap);
                if !seen(r) {
                    continue;
                }
                let more = Rect::new(r.x + r.w - 30.0 * u, r.y + r.h - 34.0 * u, 28.0 * u, 30.0 * u);
                card(r, home.thumbs.get(&item.name), u);
                label(&item.name, r.x + 8.0 * u, r.y + r.h - 21.0 * u, 13.0 * u, TEXT);
                label(&format!("{} · {} objek", ago(item.modified), item.objects), r.x + 8.0 * u, r.y + r.h - 7.0 * u, 9.0 * u, DIM);
                for k in -1..=1 {
                    draw_circle(more.x + more.w / 2.0, more.y + more.h / 2.0 + k as f32 * 6.0 * u, 1.8 * u, DIM);
                }
                if under.hit(more) {
                    home.target = item.name.clone();
                    home.menu = true;
                    home.confirm = false;
                } else if under.hit(r) {
                    act = Some(Act::Open(item.name.clone()));
                }
            }
            if shown.is_empty() {
                let r = Rect::new(left, head + 6.0 * u, width, (sh - head - 20.0 * u).min(250.0 * u));
                rounded(r, 8.0 * u, SIDE);
                let mid = r.x + r.w / 2.0;
                draw_circle(mid, r.y + r.h * 0.28, 22.0 * u, SOFT);
                icons::draw(Icon::Logo, vec2(mid, r.y + r.h * 0.28), 12.0 * u, DIM);
                let (title, hint) = if home.items.is_empty() { ("Belum ada proyek", "Buat proyek baru atau pilih template untuk mulai.") } else { ("Tidak ditemukan", "Coba kata lain di kotak cari.") };
                centered(title, Rect::new(r.x, r.y + r.h * 0.46, r.w, 20.0 * u), 17.0 * u, TEXT);
                centered(hint, Rect::new(r.x, r.y + r.h * 0.57, r.w, 16.0 * u), 11.0 * u, DIM);
                if home.items.is_empty() && button(&under, Rect::new(mid - 65.0 * u, r.y + r.h * 0.70, 130.0 * u, 32.0 * u), "Lihat Template", ACCENT, 12.0 * u) {
                    home.tab = Tab::Templates;
                    home.scroll = 0.0;
                }
            }
        }
        Tab::Templates => {
            for (n, (k, (name, about))) in TEMPLATES.iter().enumerate().filter(|(_, t)| home.matches(t.0)).enumerate() {
                let r = cell(n, home.scroll);
                total = (n / columns + 1) as f32 * (card_h + gap);
                if !seen(r) {
                    continue;
                }
                card(r, home.thumbs.get(&format!("#{k}")), u);
                label(name, r.x + 8.0 * u, r.y + r.h - 21.0 * u, 13.0 * u, TEXT);
                label(about, r.x + 8.0 * u, r.y + r.h - 7.0 * u, 9.0 * u, DIM);
                if under.hit(r) {
                    act = Some(Act::Template(k));
                }
            }
        }
        Tab::Backups => {
            let shown: Vec<&String> = home.backups.iter().filter(|b| home.matches(b)).collect();
            for (n, file) in shown.iter().enumerate() {
                let r = Rect::new(left, head + 4.0 * u + n as f32 * 38.0 * u - home.scroll, width, 32.0 * u);
                total = (n + 1) as f32 * 38.0 * u;
                if !seen(r) {
                    continue;
                }
                rounded(r, 6.0 * u, CARD);
                label(file, r.x + 12.0 * u, r.y + 20.0 * u, 12.0 * u, TEXT);
                label("Ketuk untuk impor", r.x + r.w - 100.0 * u, r.y + 20.0 * u, 10.0 * u, ACCENT);
                if under.hit(r) {
                    act = Some(Act::ImportFile((*file).clone()));
                }
            }
            if shown.is_empty() {
                label("Belum ada berkas di Xelo/Cadangan.", left, head + 24.0 * u, 12.0 * u, DIM);
            }
        }
    }
    home.scroll = home.scroll.clamp(0.0, (total - (sh - head) + 10.0 * u).max(0.0));

    // Judul dan pemberitahuan menutupi kartu yang tergulir.
    draw_rectangle(side, top, sw - side, head - top, BACK);
    let title = TABS.iter().find(|t| t.0 == home.tab).map_or("", |t| t.1);
    label(title, left, top + 24.0 * u, 16.0 * u, TEXT);
    if let Some(release) = update {
        let r = Rect::new(left, top + 34.0 * u, width, 38.0 * u);
        rounded(r, 7.0 * u, Color::new(0.13, 0.24, 0.43, 1.0));
        label(&format!("Versi {} sudah tersedia", release.version), r.x + 12.0 * u, r.y + 16.0 * u, 12.0 * u, TEXT);
        let notes = if release.notes.is_empty() { "Unduh lalu pasang di atas yang lama; proyek tetap aman.".to_string() } else { release.notes.join(" · ") };
        let fit: String = notes.chars().take(((r.w - 110.0 * u) / (4.8 * u)) as usize).collect();
        label(&fit, r.x + 12.0 * u, r.y + 30.0 * u, 9.0 * u, DIM);
        if button(&base, Rect::new(r.x + r.w - 84.0 * u, r.y + 6.0 * u, 76.0 * u, 26.0 * u), "Unduh", ACCENT, 12.0 * u) {
            act = Some(Act::Update);
        }
    }

    // ---------- Baris atas ----------
    draw_rectangle(0.0, 0.0, sw, top, SIDE);
    draw_line(0.0, top, sw, top, 1.0, LINE);
    rounded(Rect::new(10.0 * u, 10.0 * u, 24.0 * u, 24.0 * u), 6.0 * u, ACCENT);
    icons::draw(Icon::Logo, vec2(22.0 * u, 22.0 * u), 8.0 * u, WHITE);
    label("Xelo Studio", 42.0 * u, 27.0 * u, 15.0 * u, TEXT);
    let search = Rect::new(left, 8.0 * u, (width - 150.0 * u).max(160.0 * u), 28.0 * u);
    rounded(search, 14.0 * u, BACK);
    let hint = if home.query.is_empty() { "Cari proyek, template..." } else { &home.query };
    label(hint, search.x + 14.0 * u, search.y + 18.0 * u, 12.0 * u, if home.query.is_empty() { DIM } else { TEXT });
    let clear = Rect::new(search.x + search.w - 30.0 * u, search.y, 30.0 * u, search.h);
    if !home.query.is_empty() {
        centered("x", clear, 13.0 * u, DIM);
    }
    if !home.query.is_empty() && base.hit(clear) {
        home.query.clear();
    } else if base.hit(search) {
        act = Some(Act::Pad(Field::Find));
    }
    let version = concat!("v", env!("CARGO_PKG_VERSION"), " beta");
    let pill = Rect::new(sw - 94.0 * u, 10.0 * u, 82.0 * u, 24.0 * u);
    rounded(pill, 12.0 * u, SOFT);
    centered(version, pill, 10.0 * u, TEXT);

    // ---------- Bilah samping ----------
    draw_rectangle(0.0, top + 1.0, side, sh - top, SIDE);
    draw_line(side, top, side, sh, 1.0, LINE);
    let (x, w) = (10.0 * u, side - 20.0 * u);
    if button(&base, Rect::new(x, top + 10.0 * u, w, 36.0 * u), "+ Proyek Baru", ACCENT, 13.0 * u) {
        act = Some(Act::New);
    }
    let half = (w - 6.0 * u) / 2.0;
    if button(&base, Rect::new(x, top + 52.0 * u, half, 28.0 * u), "Impor", SOFT, 11.0 * u) {
        act = Some(Act::Import);
    }
    if button(&base, Rect::new(x + half + 6.0 * u, top + 52.0 * u, half, 28.0 * u), "Cadangkan", SOFT, 10.0 * u) {
        act = Some(Act::Backup);
    }
    for (k, (tab, name, icon)) in TABS.into_iter().enumerate() {
        let r = Rect::new(x, top + 92.0 * u + k as f32 * 34.0 * u, w, 30.0 * u);
        let on = tab == home.tab;
        if on {
            rounded(r, 6.0 * u, SOFT);
            rounded(Rect::new(r.x, r.y + 6.0 * u, 3.0 * u, r.h - 12.0 * u), 1.5 * u, ACCENT);
        }
        icons::draw(icon, vec2(r.x + 18.0 * u, r.y + r.h / 2.0), 7.0 * u, if on { ACCENT } else { DIM });
        label(name, r.x + 34.0 * u, r.y + 19.0 * u, 12.0 * u, if on { TEXT } else { DIM });
        if base.hit(r) {
            home.tab = tab;
            home.scroll = 0.0;
        }
    }
    draw_line(x, sh - 52.0 * u, x + w, sh - 52.0 * u, 1.0, LINE);
    if button(&base, Rect::new(x, sh - 42.0 * u, w, 30.0 * u), "Server MCP (AI)", SOFT, 11.0 * u) {
        act = Some(Act::Mcp);
    }

    // ---------- Menu kartu ----------
    if home.menu {
        let inner = Input { tap: tap.filter(|_| !overlay && modal) };
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.65));
        let r = Rect::new(sw / 2.0 - 110.0 * u, sh / 2.0 - 125.0 * u, 220.0 * u, 250.0 * u);
        rounded(r, 10.0 * u, CARD);
        centered(&home.target, Rect::new(r.x, r.y + 10.0 * u, r.w, 20.0 * u), 15.0 * u, TEXT);
        let row = |k: usize| Rect::new(r.x + 14.0 * u, r.y + 40.0 * u + k as f32 * 34.0 * u, r.w - 28.0 * u, 30.0 * u);
        let name = home.target.clone();
        if home.confirm {
            centered("Hapus proyek ini?", row(1), 13.0 * u, TEXT);
            centered("Tidak bisa dikembalikan.", row(2), 10.0 * u, DIM);
            if button(&inner, row(3), "Ya, hapus", DANGER, 12.0 * u) {
                act = Some(Act::Delete(name));
                home.menu = false;
            } else if button(&inner, row(4), "Batal", SOFT, 12.0 * u) {
                home.confirm = false;
            }
        } else {
            let mut chosen = None;
            for (k, text) in ["Buka", "Ganti nama", "Duplikat", "Cadangkan", "Hapus", "Tutup"].into_iter().enumerate() {
                let color = if k == 0 { ACCENT } else if k == 4 { DANGER } else { SOFT };
                if button(&inner, row(k), text, color, 12.0 * u) {
                    chosen = Some(k);
                }
            }
            match chosen {
                Some(0) => act = Some(Act::Open(name)),
                Some(1) => act = Some(Act::Pad(Field::CardName)),
                Some(2) => act = Some(Act::Duplicate(name)),
                Some(3) => act = Some(Act::BackupOne(name)),
                Some(4) => home.confirm = true,
                _ => {}
            }
            if matches!(chosen, Some(k) if k != 4) {
                home.menu = false;
            }
        }
    }

    // Pesan singkat di bawah layar.
    if app.message != home.notice.0 {
        home.notice = (app.message.clone(), get_time());
    }
    if !home.notice.0.is_empty() && get_time() - home.notice.1 < 3.5 {
        let w = measure_text(&home.notice.0, None, (12.0 * u) as u16, 1.0).width + 28.0 * u;
        let r = Rect::new(side + (sw - side - w) / 2.0, sh - 38.0 * u, w, 28.0 * u);
        rounded(r, 14.0 * u, SOFT);
        centered(&home.notice.0, r, 12.0 * u, TEXT);
    }

    // Proyek yang dihapus/disalin harus langsung terlihat.
    let changed = matches!(act, Some(Act::Delete(_) | Act::Duplicate(_) | Act::Backup | Act::BackupOne(_)));
    app.home = Some(home);
    if let Some(act) = act {
        app.run_home(act);
    }
    if changed {
        if let Some(h) = &mut app.home {
            h.reload();
        }
    }
    keypad(app, &Input { tap: tap.filter(|_| pad_open) }, u);
    crate::files::picker(app, &Input { tap: tap.filter(|_| picker_open) }, u);
    crate::mcp::draw(app, &Input { tap: tap.filter(|_| mcp_open) }, u);
}

fn card(r: Rect, thumb: Option<&Texture2D>, u: f32) {
    rounded(r, 8.0 * u, CARD);
    let area = Rect::new(r.x + 4.0 * u, r.y + 4.0 * u, r.w - 8.0 * u, r.h - 42.0 * u);
    match thumb {
        Some(t) => draw_texture_ex(t, area.x, area.y, WHITE, DrawTextureParams { dest_size: Some(vec2(area.w, area.h)), ..Default::default() }),
        None => {
            draw_rectangle(area.x, area.y, area.w, area.h, SOFT);
            icons::draw(Icon::Logo, vec2(area.x + area.w / 2.0, area.y + area.h / 2.0), 10.0 * u, DIM);
        }
    }
}
