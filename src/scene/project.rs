//! Berkas proyek: daftar, nama, dan penyimpanan yang aman.

use std::fs;
use std::io::{Error, ErrorKind, Result, Write};
use std::path::PathBuf;

const EXT: &str = "rblend";
/// Ekstensi berkas cadangan yang dilihat pengguna.
const BACKUP: &str = "xelo";
const MAX_NAME: usize = 24;

/// Folder proyek di dalam `root`.
pub struct Library {
    root: PathBuf,
}

/// Nama aman untuk berkas; None bila tidak ada huruf atau angka.
pub fn clean_name(raw: &str) -> Option<String> {
    let kept: String = raw.chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).collect();
    let name: String = kept.trim().chars().take(MAX_NAME).collect::<String>().trim_end().to_string();
    name.chars().any(char::is_alphanumeric).then_some(name)
}

impl Library {
    pub fn new(root: impl Into<PathBuf>) -> Library {
        Library { root: root.into() }
    }

    fn folder(&self) -> PathBuf {
        self.root.join("proyek")
    }

    fn path(&self, name: &str) -> PathBuf {
        self.folder().join(format!("{name}.{EXT}"))
    }

    /// Nama semua proyek, urut abjad.
    pub fn list(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(self.folder())
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == EXT))
            .filter_map(|p| p.file_stem()?.to_str().map(String::from))
            .collect();
        names.sort_by_key(|n| (n.trim_end_matches(|c: char| c.is_ascii_digit()).to_lowercase(), n.len(), n.clone()));
        names
    }

    /// Dibandingkan tanpa membedakan huruf besar/kecil (penyimpanan Android bisa begitu).
    pub fn exists(&self, name: &str) -> bool {
        self.list().iter().any(|n| n.to_lowercase() == name.to_lowercase())
    }

    /// "Proyek 1", "Proyek 2", ... yang belum dipakai.
    pub fn free_name(&self) -> String {
        (1..).map(|n| format!("Proyek {n}")).find(|n| !self.exists(n)).unwrap_or_default()
    }

    /// Gambar kecil proyek untuk beranda.
    pub fn thumb(&self, name: &str) -> PathBuf {
        self.folder().join(format!("{name}.png"))
    }

    pub fn modified(&self, name: &str) -> Option<std::time::SystemTime> {
        fs::metadata(self.path(name)).ok()?.modified().ok()
    }

    /// Salinan baru bernama "Nama 2", "Nama 3", ...
    pub fn duplicate(&self, name: &str) -> Result<String> {
        let text = self.read(name)?;
        let short: String = name.chars().take(MAX_NAME - 4).collect();
        let copy = (2..).map(|n| format!("{} {n}", short.trim_end())).find(|n| !self.exists(n)).unwrap_or_default();
        self.write(&copy, &text)?;
        Ok(copy)
    }

    pub fn read(&self, name: &str) -> Result<String> {
        fs::read_to_string(self.path(name))
    }

    /// Ditulis ke berkas sementara dulu, supaya proyek lama tidak rusak bila terputus.
    pub fn write(&self, name: &str, text: &str) -> Result<()> {
        fs::create_dir_all(self.folder())?;
        let temp = self.folder().join("sementara.tmp");
        let mut file = fs::File::create(&temp)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        fs::rename(temp, self.path(name))
    }

    /// Gagal bila nama baru sudah dipakai proyek lain.
    pub fn rename(&self, from: &str, to: &str) -> Result<()> {
        if from.to_lowercase() != to.to_lowercase() && self.exists(to) {
            return Err(Error::new(ErrorKind::AlreadyExists, "nama sudah dipakai"));
        }
        fs::rename(self.path(from), self.path(to))?;
        let _ = fs::rename(self.thumb(from), self.thumb(to));
        Ok(())
    }

    pub fn delete(&self, name: &str) -> Result<()> {
        fs::remove_file(self.path(name))?;
        let _ = fs::remove_file(self.thumb(name));
        Ok(())
    }

    /// Menyisihkan berkas yang tidak terbaca supaya tidak tertimpa.
    pub fn quarantine(&self, name: &str) -> Result<()> {
        let mut to = self.folder().join(format!("{name}.rusak"));
        for n in 2.. {
            if !to.exists() {
                break;
            }
            to = self.folder().join(format!("{name}.rusak{n}"));
        }
        fs::rename(self.path(name), to)
    }

    /// Menyalin proyek ke `folder` sebagai `.xelo`. Cadangan lama tidak pernah ditimpa.
    pub fn export(&self, name: &str, folder: &std::path::Path) -> Result<PathBuf> {
        let text = self.read(name)?;
        fs::create_dir_all(folder)?;
        let mut to = folder.join(format!("{name}.{BACKUP}"));
        for n in 2.. {
            // Isi yang sama persis tidak perlu disalin lagi.
            match fs::read_to_string(&to) {
                Err(e) if e.kind() == ErrorKind::NotFound => break,
                Ok(old) if old == text => return Ok(to),
                _ => to = folder.join(format!("{name}_{n}.{BACKUP}")),
            }
        }
        fs::write(&to, text)?;
        Ok(to)
    }

    /// Menambahkan berkas cadangan sebagai proyek baru; proyek lain tidak disentuh.
    pub fn import(&self, from: &std::path::Path) -> Result<String> {
        let text = fs::read_to_string(from)?;
        if super::load(&text).is_none() {
            return Err(Error::new(ErrorKind::InvalidData, "bukan proyek Xelo"));
        }
        let base = from.file_stem().and_then(|s| s.to_str()).and_then(clean_name).unwrap_or_else(|| "Impor".into());
        let short: String = base.chars().take(MAX_NAME - 4).collect();
        let name = if self.exists(&base) {
            (2..).map(|n| format!("{} {n}", short.trim_end())).find(|n| !self.exists(n)).unwrap_or_default()
        } else {
            base
        };
        self.write(&name, &text)?;
        Ok(name)
    }

    /// Proyek yang terakhir dibuka.
    pub fn current(&self) -> Option<String> {
        let name = fs::read_to_string(self.root.join("aktif")).ok()?;
        self.list().into_iter().find(|n| *n == name)
    }

    pub fn set_current(&self, name: &str) -> Result<()> {
        fs::create_dir_all(&self.root)?;
        fs::write(self.root.join("aktif"), name)
    }

    /// Memindahkan proyek tunggal versi lama ke folder proyek.
    pub fn migrate(&self) {
        let old = self.root.join(format!("proyek.{EXT}"));
        if old.is_file() && fs::create_dir_all(self.folder()).is_ok() {
            let name = self.free_name();
            if fs::rename(old, self.path(&name)).is_ok() {
                let _ = self.set_current(&name);
            }
        }
    }
}

#[cfg(test)]
mod tes {
    use super::*;

    #[test]
    fn pustaka_proyek() {
        let root = std::env::temp_dir().join(format!("rb_proyek_{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("proyek.rblend"), "lama").unwrap();
        let lib = Library::new(&root);
        lib.migrate();
        assert_eq!(lib.list(), ["Proyek 1"]);
        assert_eq!(lib.current().as_deref(), Some("Proyek 1"));
        assert_eq!(lib.read("Proyek 1").unwrap(), "lama");
        assert_eq!(lib.free_name(), "Proyek 2");
        lib.write("Rumah", "a").unwrap();
        lib.write("Rumah", "b").unwrap();
        assert_eq!(lib.read("Rumah").unwrap(), "b");
        assert!(lib.exists("rumah"));
        assert!(lib.rename("Proyek 1", "RUMAH").is_err());
        lib.rename("Rumah", "rumah").unwrap();
        lib.rename("rumah", "Mobil").unwrap();
        assert_eq!(lib.list(), ["Mobil", "Proyek 1"]);
        fs::write(lib.thumb("Mobil"), "gambar").unwrap();
        assert_eq!(lib.duplicate("Mobil").unwrap(), "Mobil 2");
        assert!(lib.modified("Mobil 2").is_some());
        lib.rename("Mobil", "Truk").unwrap();
        assert!(lib.thumb("Truk").is_file() && !lib.thumb("Mobil").is_file());
        lib.delete("Truk").unwrap();
        assert!(!lib.thumb("Truk").is_file());
        lib.rename("Mobil 2", "Mobil").unwrap();
        lib.quarantine("Mobil").unwrap();
        lib.delete("Proyek 1").unwrap();
        assert!(lib.list().is_empty());
        assert_eq!(lib.current(), None);
        assert_eq!(clean_name("  a/b\\..c?  ").as_deref(), Some("abc"));
        assert_eq!(clean_name(" - _ "), None);
        assert_eq!(clean_name(&"x".repeat(60)).unwrap().len(), MAX_NAME);
        fs::remove_dir_all(&root).unwrap();
    }
}
