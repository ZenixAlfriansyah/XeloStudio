//! Memberi tahu bila ada versi baru. Diam saja bila tanpa internet.

use crate::scene::{newer_version, Json};
use std::sync::OnceLock;

/// Berkas yang juga dipakai website untuk tombol unduh.
const ADDRESS: &str = "https://xelostudio.my.id/links.json";

pub struct Release {
    pub version: String,
    pub url: String,
    pub notes: Vec<String>,
}

static FOUND: OnceLock<Release> = OnceLock::new();

pub fn found() -> Option<&'static Release> {
    FOUND.get()
}

fn read(text: &str) -> Option<Release> {
    let data = Json::parse(text.as_bytes())?;
    let version = data.get("versi").text()?.to_string();
    let url = data.get("unduh_apk").text()?.to_string();
    let notes = data.get("catatan").list().iter().filter_map(|n| n.text().map(String::from)).take(3).collect();
    (newer_version(&version, env!("CARGO_PKG_VERSION")) && url.starts_with("https://")).then_some(Release { version, url, notes })
}

/// Dicek sekali di thread terpisah supaya aplikasi tidak menunggu.
pub fn start() {
    // Di komputer alamatnya bisa diganti untuk menguji.
    let address = std::env::var("XELO_UPDATE_URL").ok().filter(|_| !cfg!(target_os = "android")).unwrap_or_else(|| ADDRESS.into());
    std::thread::spawn(move || {
        if let Some(release) = crate::mcp::fetch(&address).and_then(|t| read(&t)) {
            let _ = FOUND.set(release);
        }
    });
}
