//! Pemilih berkas untuk impor, dan folder khusus hasil ekspor.

use crate::app::*;
use crate::extra::Format;
use crate::ui::{button, label, panel, rounded, Input};
use macroquad::prelude::*;
use std::path::{Path, PathBuf};

/// Akar penyimpanan yang bisa dijelajahi.
pub const STORAGE: &str = if cfg!(target_os = "android") { "/storage/emulated/0" } else { "." };
/// Semua hasil ekspor aplikasi masuk ke sini.
pub const EXPORT: &str = if cfg!(target_os = "android") { "/storage/emulated/0/Xelo" } else { "./Xelo" };
const PER_PAGE: usize = 6;

/// Membuat folder ekspor bila belum ada, lalu mengembalikan jalur `name` di dalamnya.
pub fn export_path(name: &str) -> String {
    let _ = std::fs::create_dir_all(EXPORT);
    format!("{EXPORT}/{name}")
}

/// Nama pertama `prefix_N.ext` yang belum dipakai: (jalur, nama).
pub fn free_file(prefix: &str, extension: &str) -> (String, String) {
    let mut n = 1;
    loop {
        let name = format!("{prefix}_{n}.{extension}");
        let path = export_path(&name);
        if !Path::new(&path).exists() || n >= 999 {
            return (path, name);
        }
        n += 1;
    }
}

/// Berkas apa yang sedang dicari.
#[derive(Clone, Copy, PartialEq)]
pub enum Pick {
    Model(Format),
    Texture,
    Audio,
    /// Berkas cadangan proyek.
    Project,
}

impl Pick {
    fn extensions(self) -> &'static [&'static str] {
        match self {
            Pick::Model(Format::Obj) => &["obj"],
            Pick::Model(Format::Stl) => &["stl"],
            Pick::Model(Format::Gltf) => &["glb", "gltf"],
            Pick::Model(Format::Fbx) => &["fbx"],
            Pick::Texture => &["png"],
            Pick::Audio => &["mp3"],
            Pick::Project => &["xelo", "rblend"],
        }
    }
}

pub struct Picker {
    pick: Pick,
    dir: PathBuf,
    /// (nama, apakah folder); folder lebih dulu.
    entries: Vec<(String, bool)>,
    page: usize,
    readable: bool,
}

impl Picker {
    fn new(pick: Pick, dir: PathBuf) -> Picker {
        let listing = std::fs::read_dir(&dir);
        let readable = listing.is_ok();
        let mut entries: Vec<(String, bool)> = listing
            .into_iter()
            .flatten()
            .filter_map(|e| {
                let e = e.ok()?;
                let name = e.file_name().into_string().ok()?;
                let folder = e.path().is_dir();
                let wanted = folder || name.rsplit_once('.').is_some_and(|(_, x)| pick.extensions().contains(&x.to_lowercase().as_str()));
                (wanted && !name.starts_with('.')).then_some((name, folder))
            })
            .collect();
        entries.sort_by_key(|e| (!e.1, e.0.to_lowercase()));
        Picker { pick, dir, entries, page: 0, readable }
    }
}

impl App {
    /// Membuka penyimpanan di folder terakhir yang dipakai.
    pub fn pick_file(&mut self, pick: Pick) {
        let backups = PathBuf::from(crate::projects::BACKUPS);
        let last = Some(backups).filter(|d| pick == Pick::Project && d.is_dir()).or_else(|| self.last_dir.clone().filter(|d| d.is_dir())).unwrap_or_else(|| PathBuf::from(STORAGE));
        self.file_picker = Some(Picker::new(pick, last));
    }

    fn picked(&mut self, pick: Pick, path: PathBuf) {
        let path = path.to_string_lossy().into_owned();
        match pick {
            Pick::Model(format) => self.import(format, &path),
            Pick::Texture => self.import_texture(&path),
            Pick::Audio => self.set_audio(path),
            Pick::Project => self.import_project(&path),
        }
    }
}

/// Memendekkan nama panjang dari tengah, ekstensinya tetap terlihat.
fn short(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    if chars.len() <= 40 {
        return name.into();
    }
    let (head, tail) = (&chars[..24], &chars[chars.len() - 13..]);
    format!("{}...{}", head.iter().collect::<String>(), tail.iter().collect::<String>())
}

enum Choice {
    Close,
    Up,
    Home,
    Page(usize),
    Entry(usize),
}

/// Layar penjelajah penyimpanan, menutupi editor.
pub fn picker(app: &mut App, input: &Input, u: f32) {
    let Some(p) = &app.file_picker else { return };
    panel(Rect::new(0.0, 0.0, screen_width(), screen_height()), Color::new(0.0, 0.0, 0.0, 0.75));
    let w = 420.0 * u;
    let left = (screen_width() - w) / 2.0;
    let top = 12.0 * u;
    rounded(Rect::new(left - 10.0 * u, top, w + 20.0 * u, 376.0 * u), 6.0 * u, crate::ui::PANEL);
    let kinds = p.pick.extensions().join(" / ").to_uppercase();
    label(&format!("Pilih berkas {kinds}"), left, top + 24.0 * u, 16.0 * u, WHITE);
    let shown = p.dir.strip_prefix(STORAGE).ok().map_or_else(|| p.dir.display().to_string(), |d| format!("Penyimpanan/{}", d.display()).trim_end_matches('/').into());
    label(&short(&shown), left, top + 46.0 * u, 11.0 * u, crate::ui::ACTIVE_TEXT);
    let mut choice = None;
    if button(input, Rect::new(left + w - 70.0 * u, top + 8.0 * u, 70.0 * u, 28.0 * u), "Batal", false) {
        choice = Some(Choice::Close);
    }
    let pages = p.entries.len().div_ceil(PER_PAGE).max(1);
    for (row, (i, (name, folder))) in p.entries.iter().enumerate().skip(p.page * PER_PAGE).take(PER_PAGE).enumerate() {
        let r = Rect::new(left, top + (56.0 + row as f32 * 42.0) * u, w, 38.0 * u);
        let text = if *folder { format!("[Folder]  {}", short(name)) } else { short(name) };
        if button(input, r, &text, !*folder) {
            choice = Some(Choice::Entry(i));
        }
    }
    if p.entries.is_empty() {
        let why = if p.readable { "Tidak ada folder atau berkas yang cocok di sini" } else { "Folder ini tidak bisa dibuka" };
        label(why, left + 6.0 * u, top + 90.0 * u, 12.0 * u, WHITE);
    }
    let y = top + 326.0 * u;
    let at_root = p.dir == Path::new(STORAGE);
    if !at_root && button(input, Rect::new(left, y, 80.0 * u, 34.0 * u), "Naik", false) {
        choice = Some(Choice::Up);
    }
    if button(input, Rect::new(left + 88.0 * u, y, 90.0 * u, 34.0 * u), "Awal", false) {
        choice = Some(Choice::Home);
    }
    label(&format!("{}/{pages}", p.page + 1), left + 215.0 * u, y + 22.0 * u, 12.0 * u, WHITE);
    if button(input, Rect::new(left + w - 140.0 * u, y, 68.0 * u, 34.0 * u), "<", false) {
        choice = Some(Choice::Page((p.page + pages - 1) % pages));
    }
    if button(input, Rect::new(left + w - 68.0 * u, y, 68.0 * u, 34.0 * u), ">", false) {
        choice = Some(Choice::Page((p.page + 1) % pages));
    }
    let (pick, dir) = (p.pick, p.dir.clone());
    match choice {
        Some(Choice::Close) => app.file_picker = None,
        Some(Choice::Up) => app.file_picker = dir.parent().map(|d| Picker::new(pick, d.to_path_buf())),
        Some(Choice::Home) => app.file_picker = Some(Picker::new(pick, PathBuf::from(STORAGE))),
        Some(Choice::Page(page)) => {
            if let Some(p) = &mut app.file_picker {
                p.page = page;
            }
        }
        Some(Choice::Entry(i)) => {
            let Some((name, folder)) = app.file_picker.as_ref().and_then(|p| p.entries.get(i)).cloned() else { return };
            if folder {
                app.file_picker = Some(Picker::new(pick, dir.join(name)));
            } else {
                app.file_picker = None;
                app.picked(pick, dir.join(name));
                app.last_dir = Some(dir);
            }
        }
        None => {}
    }
}
