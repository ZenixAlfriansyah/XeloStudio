//! Banyak proyek: baru, buka, simpan sebagai, ganti nama, hapus, dan layar daftarnya.

use crate::anim::Audio;
use crate::app::*;
use crate::scene::*;
use crate::ui::{button, label, panel, rounded, Input};
use macroquad::prelude::*;

/// Layar daftar proyek.
pub struct Browser {
    names: Vec<String>,
    page: usize,
    /// Proyek yang menunggu konfirmasi hapus.
    deleting: Option<usize>,
}

/// Folder cadangan; tetap ada walaupun aplikasi dihapus.
pub const BACKUPS: &str = if cfg!(target_os = "android") { "/storage/emulated/0/Xelo/Cadangan" } else { "./Xelo/Cadangan" };

pub fn library() -> Library {
    Library::new(crate::system::data_dir())
}

impl App {
    pub(crate) fn project_text(&self) -> String {
        save(&self.objects) + &self.anim.timeline.save() + &self.save_effects() + &self.backdrop.save() + &self.anim.audio.save() + &save_marks(&self.anim.cameras) + &save_actions(&self.anim.actions)
    }

    pub fn save(&mut self) -> bool {
        self.dirty = false;
        library().write(&self.project, &self.project_text()).is_ok()
    }

    /// Dipanggil sekali saat aplikasi dibuka.
    pub fn open_last(&mut self) {
        let lib = library();
        lib.migrate();
        match lib.current().or_else(|| lib.list().into_iter().next()) {
            Some(name) => self.open_project(&name),
            // Pemasangan baru: belum ada yang disimpan sampai pengguna membuat proyek.
            None => self.project = lib.free_name(),
        }
    }

    pub(crate) fn remember(&mut self) {
        if !self.save() || library().set_current(&self.project).is_err() {
            self.message = "Gagal menyimpan proyek".into();
        }
    }

    /// Mengganti isi editor dengan proyek `name`; semua keadaan lama dibuang.
    pub(crate) fn open_project(&mut self, name: &str) {
        let lib = library();
        let text = lib.read(name).ok();
        let Some((text, objects)) = text.and_then(|t| load(&t).map(|o| (t, o))) else {
            // Berkas rusak disisihkan, tidak ditimpa simpan otomatis.
            let kept = lib.quarantine(name).is_ok();
            self.clear_scene();
            self.project = lib.free_name();
            self.remember();
            self.message = if kept { format!("{name} rusak, disisihkan") } else { format!("{name} tidak terbaca") };
            return;
        };
        self.clear_scene();
        self.project = name.to_string();
        self.objects = objects;
        self.load_effects(&text);
        self.backdrop = Backdrop::load(&text);
        self.anim.timeline = Timeline::load(&text);
        self.anim.audio = Audio::load(&text);
        self.anim.cameras = load_marks(&text);
        self.anim.actions = load_actions(&text);
        self.home = None;
        self.set_frame(self.anim.timeline.start as f32);
        self.select_only(None);
        self.dirty = false;
        if lib.set_current(name).is_err() {
            self.message = "Gagal menyimpan proyek".into();
        } else {
            self.message = format!("Dibuka: {name}");
        }
        self.refresh();
        self.fit_view();
    }

    /// Menyimpan proyek sekarang sebelum pindah; false membatalkan perpindahan.
    pub(crate) fn keep_current(&mut self) -> bool {
        // Tanpa perubahan tidak perlu ditulis ulang (tanggal proyek tetap benar).
        if !self.dirty {
            match library().read(&self.project) {
                Ok(old) if old == self.project_text() => return true,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return true,
                _ => {}
            }
        }
        let ok = self.save();
        if !ok {
            self.message = "Gagal menyimpan, proyek tidak diganti".into();
        }
        ok
    }

    pub fn new_project(&mut self) {
        if !self.keep_current() {
            return;
        }
        self.clear_scene();
        self.project = library().free_name();
        self.home = None;
        self.remember();
        self.message = format!("Proyek baru: {}", self.project);
    }

    pub fn show_projects(&mut self) {
        if !self.keep_current() {
            return;
        }
        let names = library().list();
        let page = names.iter().position(|n| *n == self.project).unwrap_or(0) / PER_PAGE;
        self.browser = Some(Browser { names, page, deleting: None });
    }

    pub fn save_as(&mut self, raw: &str) {
        let lib = library();
        let Some(name) = clean_name(raw) else {
            self.message = "Nama butuh huruf atau angka".into();
            return;
        };
        if lib.exists(&name) {
            self.message = format!("{name} sudah ada, pakai nama lain");
            return;
        }
        // Proyek asal tetap seperti terakhir disimpan otomatis.
        let old = std::mem::replace(&mut self.project, name.clone());
        if self.save() && lib.set_current(&name).is_ok() {
            self.message = format!("Disimpan sebagai {name}");
        } else {
            self.project = old;
            self.message = "Gagal menyimpan".into();
        }
    }

    /// Menyalin semua proyek ke folder Xelo/Cadangan.
    pub fn backup_projects(&mut self) {
        if !self.keep_current() {
            return;
        }
        let lib = library();
        let names = lib.list();
        let done = names.iter().filter(|n| lib.export(n, std::path::Path::new(BACKUPS)).is_ok()).count();
        self.message = if done == names.len() { format!("{done} proyek disalin ke Xelo/Cadangan") } else { format!("Hanya {done}/{} proyek tersalin", names.len()) };
    }

    pub fn import_project(&mut self, path: &str) {
        if !self.keep_current() {
            return;
        }
        match library().import(std::path::Path::new(path)) {
            Ok(name) => self.open_project(&name),
            Err(_) => self.message = "Berkas itu bukan proyek Xelo".into(),
        }
    }

    pub fn rename_project(&mut self, raw: &str) {
        let lib = library();
        let Some(name) = clean_name(raw) else {
            self.message = "Nama butuh huruf atau angka".into();
            return;
        };
        if name == self.project || !self.keep_current() {
            return;
        }
        if lib.rename(&self.project, &name).is_ok() && lib.set_current(&name).is_ok() {
            self.message = format!("Nama diganti: {name}");
            self.project = name;
        } else {
            self.message = format!("{name} sudah ada atau tidak bisa dipakai");
        }
    }

    fn delete_project(&mut self, name: &str) {
        let lib = library();
        if lib.delete(name).is_err() {
            self.message = "Gagal menghapus".into();
            return;
        }
        if name == self.project {
            // Proyek yang sedang dibuka dihapus: pindah ke yang lain.
            match lib.list().first() {
                Some(next) => self.open_project(&next.clone()),
                None => {
                    self.clear_scene();
                    self.project = lib.free_name();
                    self.remember();
                }
            }
        }
        self.message = format!("{name} dihapus");
        let names = lib.list();
        let page = self.browser.as_ref().map_or(0, |b| b.page);
        self.browser = Some(Browser { page: page.min(names.len().saturating_sub(1) / PER_PAGE), names, deleting: None });
    }
}

const PER_PAGE: usize = 5;

enum Choice {
    Open(String),
    Ask(usize),
    Delete(String),
    Keep,
    Page(usize),
    New,
    Close,
    Backup,
    Import,
}

/// Layar daftar proyek, menutupi editor.
pub fn browser(app: &mut App, input: &Input, u: f32) {
    let Some(b) = &app.browser else { return };
    panel(Rect::new(0.0, 0.0, screen_width(), screen_height()), Color::new(0.0, 0.0, 0.0, 0.75));
    let w = 420.0 * u;
    let left = (screen_width() - w) / 2.0;
    let top = 16.0 * u;
    rounded(Rect::new(left - 10.0 * u, top, w + 20.0 * u, 360.0 * u), 6.0 * u, crate::ui::PANEL);
    label(&format!("Proyek ({})", b.names.len()), left, top + 26.0 * u, 16.0 * u, WHITE);
    let mut choice = None;
    if button(input, Rect::new(left + w - 70.0 * u, top + 8.0 * u, 70.0 * u, 28.0 * u), "Tutup", false) {
        choice = Some(Choice::Close);
    }
    let pages = b.names.len().div_ceil(PER_PAGE).max(1);
    for (row, (i, name)) in b.names.iter().enumerate().skip(b.page * PER_PAGE).take(PER_PAGE).enumerate() {
        let y = top + (44.0 + row as f32 * 42.0) * u;
        let r = |x: f32, width: f32| Rect::new(left + x * u, y, width * u, 38.0 * u);
        if b.deleting == Some(i) {
            label(&format!("Hapus \"{name}\" selamanya?"), left + 6.0 * u, y + 24.0 * u, 13.0 * u, crate::ui::ACTIVE_TEXT);
            if button(input, r(270.0, 70.0), "Hapus", false) {
                choice = Some(Choice::Delete(name.clone()));
            }
            if button(input, r(346.0, 74.0), "Batal", true) {
                choice = Some(Choice::Keep);
            }
        } else {
            let open = *name == app.project;
            if button(input, r(0.0, 340.0), name, open) {
                choice = Some(Choice::Open(name.clone()));
            }
            if button(input, r(346.0, 74.0), "Hapus", false) {
                choice = Some(Choice::Ask(i));
            }
        }
    }
    let y = top + 260.0 * u;
    if button(input, Rect::new(left, y, 150.0 * u, 34.0 * u), "Proyek baru", true) {
        choice = Some(Choice::New);
    }
    label(&format!("Halaman {}/{pages}", b.page + 1), left + 200.0 * u, y + 22.0 * u, 12.0 * u, WHITE);
    if button(input, Rect::new(left + w - 140.0 * u, y, 68.0 * u, 34.0 * u), "<", false) {
        choice = Some(Choice::Page((b.page + pages - 1) % pages));
    }
    if button(input, Rect::new(left + w - 68.0 * u, y, 68.0 * u, 34.0 * u), ">", false) {
        choice = Some(Choice::Page((b.page + 1) % pages));
    }
    let y = y + 40.0 * u;
    if button(input, Rect::new(left, y, 206.0 * u, 34.0 * u), "Cadangkan semua", false) {
        choice = Some(Choice::Backup);
    }
    if button(input, Rect::new(left + 214.0 * u, y, 206.0 * u, 34.0 * u), "Impor proyek", false) {
        choice = Some(Choice::Import);
    }
    label(&app.message, left, y + 49.0 * u, 11.0 * u, crate::ui::ACTIVE_TEXT);
    label(&format!("Xelo {}", crate::system::version()), left + 100.0 * u, top + 26.0 * u, 11.0 * u, GRAY);
    match choice {
        Some(Choice::Backup) => app.backup_projects(),
        Some(Choice::Import) => {
            app.browser = None;
            app.pick_file(crate::files::Pick::Project);
        }
        Some(Choice::Close) => app.browser = None,
        Some(Choice::New) => app.new_project(),
        Some(Choice::Open(name)) if name == app.project => app.browser = None,
        Some(Choice::Open(name)) => app.open_project(&name),
        Some(Choice::Delete(name)) => app.delete_project(&name),
        Some(other) => {
            if let Some(b) = &mut app.browser {
                match other {
                    Choice::Ask(i) => b.deleting = Some(i),
                    Choice::Page(p) => (b.page, b.deleting) = (p, None),
                    _ => b.deleting = None,
                }
            }
        }
        None => {}
    }
}
