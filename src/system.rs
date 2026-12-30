//! Versi aplikasi, folder data, dan catatan crash untuk masa uji beta.

use crate::files::{export_path, EXPORT};
use std::io::Write;
use std::sync::OnceLock;

/// Misalnya "0.4.0 beta (build 105)"; nomor build diisi oleh GitHub Actions.
pub fn version() -> String {
    let base = concat!(env!("CARGO_PKG_VERSION"), " beta");
    match option_env!("XELO_BUILD") {
        Some(n) if !n.is_empty() => format!("{base} (build {n})"),
        _ => base.into(),
    }
}

/// Folder data pribadi aplikasi. Ditanyakan ke Android, karena jalurnya beda
/// di Ruang Kedua, aplikasi kloning, atau profil kerja.
pub fn data_dir() -> &'static str {
    static DIR: OnceLock<String> = OnceLock::new();
    DIR.get_or_init(|| {
        if cfg!(target_os = "android") {
            crate::izin::files_dir().unwrap_or_else(|| "/data/data/com.kenzylynx.xelo/files".into())
        } else {
            ".".into()
        }
    })
}

fn marker() -> String {
    format!("{}/crash.baru", data_dir())
}

fn append(path: &str, text: &str) {
    // Dibatasi supaya catatan tidak membengkak.
    let fresh = std::fs::metadata(path).is_ok_and(|m| m.len() > 200_000);
    let file = std::fs::OpenOptions::new().create(true).append(!fresh).write(true).truncate(fresh).open(path);
    if let Ok(mut f) = file {
        let _ = f.write_all(text.as_bytes());
    }
}

/// Setiap panic ditulis ke Xelo/Xelo-crash.txt supaya penguji bisa mengirimnya.
/// Crash karena memori habis tidak lewat sini.
pub fn install_crash_log() {
    let _ = data_dir();
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let time = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let text = format!("--- Xelo {} | waktu unix {time} | {} {}\n{info}\n{}\n", version(), std::env::consts::OS, std::env::consts::ARCH, std::backtrace::Backtrace::force_capture());
        let _ = std::fs::create_dir_all(data_dir());
        append(&format!("{}/crash.log", data_dir()), &text);
        append(&export_path("Xelo-crash.txt"), &text);
        let _ = std::fs::write(marker(), "1");
        before(info);
    }));
}

/// Pesan sekali tampil bila sesi sebelumnya berakhir karena crash.
pub fn crash_notice() -> Option<String> {
    std::fs::remove_file(marker()).ok()?;
    Some(format!("Tadi crash. Kirim {}/Xelo-crash.txt", EXPORT.trim_start_matches("/storage/emulated/0/")))
}
