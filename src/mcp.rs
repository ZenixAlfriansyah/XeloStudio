//! Server MCP di dalam aplikasi: server HTTP lokal, klien relay (URL publik),
//! pengaturan, dan panel empat tab. Permintaan AI dikerjakan di thread utama.

use crate::app::App;
use crate::system::data_dir;
use crate::scene::mcp::{self, Kind, Reply};
use crate::scene::{Backdrop, Json};
use crate::ui::{button, label, panel, rounded, Input};
use macroquad::miniquad::window::{clipboard_get, clipboard_set};
use macroquad::prelude::*;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{channel, sync_channel, Receiver, Sender, SyncSender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const PORT: u16 = 44787;
const MAX_BODY: usize = 1024 * 1024;

/// Relay bawaan, diisi saat build (variabel XELO_RELAY di GitHub).
fn default_relay() -> String {
    option_env!("XELO_RELAY").unwrap_or("").trim().trim_end_matches('/').to_string()
}

struct Request {
    body: String,
    reply: SyncSender<Option<String>>,
}

/// Yang dibutuhkan thread jaringan.
#[derive(Clone)]
struct Door {
    /// Kosong = tanpa token.
    token: String,
    tx: Sender<Request>,
    stop: Arc<AtomicBool>,
}

#[derive(Clone, Copy, PartialEq)]
enum Page {
    General,
    Permissions,
    Connect,
    Activity,
}

pub struct Mcp {
    pub open: bool,
    page: Page,
    on: bool,
    wifi: bool,
    port: u16,
    require_token: bool,
    token: String,
    show_token: bool,
    /// Ubah, hapus, render, ekspor. Membaca selalu boleh selama server hidup.
    allow: [bool; 4],
    relay: String,
    session: String,
    secret: String,
    rx: Option<Receiver<Request>>,
    stop: Arc<AtomicBool>,
    local_status: String,
    relay_status: Arc<Mutex<String>>,
    log: Vec<String>,
}

fn random_hex(bytes: usize) -> Option<String> {
    let mut data = vec![0u8; bytes];
    std::fs::File::open("/dev/urandom").ok()?.read_exact(&mut data).ok()?;
    Some(data.iter().map(|b| format!("{b:02x}")).collect())
}

fn config_path() -> String {
    format!("{}/mcp.cfg", data_dir())
}

impl Mcp {
    /// Keadaan kosong: mati, tanpa membaca pengaturan.
    pub fn off() -> Mcp {
        Mcp {
            open: false,
            page: Page::General,
            on: false,
            wifi: false,
            port: PORT,
            require_token: true,
            token: random_hex(12).unwrap_or_default(),
            show_token: false,
            allow: [true, false, true, false],
            relay: String::new(),
            session: random_hex(8).unwrap_or_default(),
            secret: random_hex(24).unwrap_or_default(),
            rx: None,
            stop: Arc::new(AtomicBool::new(true)),
            local_status: "Mati".into(),
            relay_status: Default::default(),
            log: Vec::new(),
        }
    }

    /// Membaca pengaturan; menyalakan server bila terakhir kali menyala.
    pub fn load() -> Mcp {
        let mut m = Mcp::off();
        let saved = std::fs::read_to_string(config_path()).unwrap_or_default();
        for line in saved.lines() {
            let Some((key, value)) = line.split_once('=') else { continue };
            let yes = value == "1";
            match key {
                "on" => m.on = yes,
                "wifi" => m.wifi = yes,
                "port" => m.port = value.parse().unwrap_or(PORT),
                "require" => m.require_token = yes,
                "token" => m.token = value.into(),
                "allow" => value.chars().zip(m.allow.iter_mut()).for_each(|(c, a)| *a = c == '1'),
                "relay" => m.relay = value.into(),
                "session" => m.session = value.into(),
                "secret" => m.secret = value.into(),
                _ => {}
            }
        }
        // Alamat bawaan lama yang tersimpan ikut pindah ke yang baru.
        if m.relay.is_empty() || (m.relay == "https://xelo-relay.kaizusmp.workers.dev" && !default_relay().is_empty()) {
            m.relay = default_relay();
        }
        if m.on {
            m.start();
        }
        m
    }

    fn save(&self) {
        let b = |v: bool| if v { '1' } else { '0' };
        let text = format!(
            "on={}\nwifi={}\nport={}\nrequire={}\ntoken={}\nallow={}\nrelay={}\nsession={}\nsecret={}\n",
            b(self.on), b(self.wifi), self.port, b(self.require_token), self.token,
            self.allow.map(b).iter().collect::<String>(), self.relay, self.session, self.secret
        );
        let _ = std::fs::write(config_path(), text);
    }

    fn stop_server(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        self.rx = None;
        self.local_status = "Mati".into();
        self.relay_status = Default::default();
    }

    /// Menyalakan (ulang) server dengan pengaturan sekarang.
    fn start(&mut self) {
        self.stop_server();
        // Tanpa angka acak, token bisa ditebak: jangan menyala.
        if self.token.len() < 24 || self.secret.len() < 32 || self.session.len() < 16 {
            self.local_status = "Gagal membuat token acak".into();
            return;
        }
        let (tx, rx) = channel();
        self.stop = Arc::new(AtomicBool::new(false));
        self.rx = Some(rx);
        let door = Door { token: if self.require_token { self.token.clone() } else { String::new() }, tx, stop: self.stop.clone() };
        let host = if self.wifi { "0.0.0.0" } else { "127.0.0.1" };
        // Soket lama butuh sesaat untuk tertutup.
        let mut bound = TcpListener::bind((host, self.port));
        for _ in 0..10 {
            if bound.is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(30));
            bound = TcpListener::bind((host, self.port));
        }
        match bound {
            Ok(listener) => {
                self.local_status = format!("Aktif di port {}", self.port);
                let door = door.clone();
                std::thread::spawn(move || serve(listener, door));
            }
            Err(_) => self.local_status = format!("Port {} dipakai aplikasi lain", self.port),
        }
        if !self.relay.is_empty() {
            let (base, session, secret, status) = (self.relay.clone(), self.session.clone(), self.secret.clone(), self.relay_status.clone());
            std::thread::spawn(move || relay(base, session, secret, status, door));
        }
    }

    fn apply(&mut self) {
        if self.on {
            self.start();
        } else {
            self.stop_server();
        }
        self.save();
    }

    fn public_url(&self) -> String {
        if self.relay.is_empty() {
            String::new()
        } else if self.require_token {
            format!("{}/mcp/{}/{}", self.relay, self.session, self.token)
        } else {
            format!("{}/mcp/{}", self.relay, self.session)
        }
    }

    fn local_url(&self) -> String {
        format!("http://{}:{}/mcp", self.wifi.then(lan_address).flatten().unwrap_or_else(|| "127.0.0.1".into()), self.port)
    }

    fn note(&mut self, text: String) {
        self.log.push(text);
        if self.log.len() > 100 {
            self.log.remove(0);
        }
    }
}

impl Drop for Mcp {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

/// Alamat HP di Wi-Fi (tidak ada paket yang benar-benar dikirim).
fn lan_address() -> Option<String> {
    let socket = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.168.255.255:9").or_else(|_| socket.connect("10.255.255.255:9")).ok()?;
    Some(socket.local_addr().ok()?.ip().to_string())
}

// ---------- Jaringan ----------

/// Membandingkan tanpa berhenti di huruf pertama yang beda.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

/// Status HTTP dan isi balasan untuk satu pesan.
fn answer(door: &Door, authorization: &str, body: String) -> (u16, String) {
    if !door.token.is_empty() && !same(authorization.strip_prefix("Bearer ").unwrap_or(""), &door.token) {
        return (401, r#"{"error":"token salah"}"#.into());
    }
    let (reply, wait) = sync_channel(1);
    if door.tx.send(Request { body, reply }).is_err() {
        return (503, String::new());
    }
    match wait.recv_timeout(Duration::from_secs(60)) {
        Ok(Some(text)) => (200, text),
        Ok(None) => (202, String::new()),
        Err(_) => (504, r#"{"error":"Aplikasi Xelo harus terbuka di layar"}"#.into()),
    }
}

fn serve(listener: TcpListener, door: Door) {
    let busy = Arc::new(AtomicUsize::new(0));
    let _ = listener.set_nonblocking(true);
    while !door.stop.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((stream, _)) if busy.load(Ordering::SeqCst) < 8 => {
                let (door, busy) = (door.clone(), busy.clone());
                busy.fetch_add(1, Ordering::SeqCst);
                std::thread::spawn(move || {
                    let _ = connection(stream, &door);
                    busy.fetch_sub(1, Ordering::SeqCst);
                });
            }
            Ok(_) => {}
            Err(_) => std::thread::sleep(Duration::from_millis(40)),
        }
    }
}

/// Kepala HTTP dan isi (sesuai Content-Length).
fn read_http(stream: &mut TcpStream) -> std::io::Result<(String, Vec<u8>)> {
    let bad = || std::io::Error::from(std::io::ErrorKind::InvalidData);
    let started = std::time::Instant::now();
    let mut data = Vec::new();
    let mut chunk = [0u8; 4096];
    let end = loop {
        if let Some(at) = data.windows(4).position(|w| w == b"\r\n\r\n") {
            break at + 4;
        }
        let n = stream.read(&mut chunk)?;
        if n == 0 || data.len() > 16 * 1024 || started.elapsed() > Duration::from_secs(20) {
            return Err(bad());
        }
        data.extend_from_slice(&chunk[..n]);
    };
    let head = String::from_utf8_lossy(&data[..end]).into_owned();
    let length: usize = header(&head, "content-length").parse().unwrap_or(0);
    if length > MAX_BODY {
        return Err(bad());
    }
    let mut body = data.split_off(end);
    while body.len() < length {
        let n = stream.read(&mut chunk)?;
        if n == 0 || started.elapsed() > Duration::from_secs(20) {
            return Err(bad());
        }
        body.extend_from_slice(&chunk[..n]);
    }
    body.truncate(length);
    Ok((head, body))
}

fn header<'a>(head: &'a str, name: &str) -> &'a str {
    head.lines().filter_map(|l| l.split_once(':')).find(|(k, _)| k.eq_ignore_ascii_case(name)).map_or("", |(_, v)| v.trim())
}

fn connection(mut stream: TcpStream, door: &Door) -> std::io::Result<()> {
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    stream.set_write_timeout(Some(Duration::from_secs(20)))?;
    let (head, body) = read_http(&mut stream)?;
    let mut first = head.split_whitespace();
    let (method, path) = (first.next().unwrap_or(""), first.next().unwrap_or(""));
    // Halaman web di browser selalu mengirim Origin: tolak (cegah DNS rebinding).
    let (status, text) = if !header(&head, "origin").is_empty() {
        (403, String::new())
    } else if path != "/mcp" {
        (404, String::new())
    } else if method != "POST" {
        (405, String::new())
    } else {
        answer(door, header(&head, "authorization"), String::from_utf8_lossy(&body).into_owned())
    };
    write!(
        stream,
        "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}",
        text.len()
    )
}

/// Menunggu pekerjaan dari relay, lalu mengirim balasannya.
fn relay(base: String, session: String, secret: String, status: Arc<Mutex<String>>, door: Door) {
    let set = |text: &str| {
        if let Ok(mut s) = status.lock() {
            *s = text.into();
        }
    };
    set("Menghubungkan...");
    // Salam pertama langsung dibalas, supaya status cepat tampil.
    if let Some((204, _)) = web::post(&format!("{base}/poll/{session}"), &secret, "hello") {
        set("Terhubung");
    }
    while !door.stop.load(Ordering::SeqCst) {
        let got = web::post(&format!("{base}/poll/{session}"), &secret, "");
        if door.stop.load(Ordering::SeqCst) {
            break;
        }
        match got {
            Some((200, text)) => {
                set("Terhubung");
                let Some(job) = Json::parse(text.as_bytes()) else { continue };
                let (Some(number), Some(body)) = (job.get("n").num(), job.get("body").text()) else { continue };
                let (code, reply) = answer(&door, job.get("auth").text().unwrap_or(""), body.into());
                web::post(&format!("{base}/reply/{session}/{number}/{code}"), &secret, &reply);
            }
            Some((204, _)) => set("Terhubung"),
            other => {
                set(if other.map(|o| o.0) == Some(403) { "Relay menolak perangkat ini" } else { "Relay tidak terjangkau" });
                std::thread::sleep(Duration::from_secs(3));
            }
        }
    }
    web::leave();
}

/// Mengambil halaman (dipakai pengecek pembaruan); hanya dari thread terpisah.
pub fn fetch(url: &str) -> Option<String> {
    let got = web::get(url);
    web::leave();
    got.filter(|(code, _)| *code == 200).map(|(_, text)| text)
}

/// Klien HTTP kecil. Di Android memakai HttpsURLConnection bawaan (tanpa crate TLS).
#[cfg(target_os = "android")]
mod web {
    use macroquad::miniquad::native::android::{self, ndk_sys, ndk_utils};
    use std::ffi::CString;

    type Env = *mut ndk_sys::JNIEnv;

    unsafe fn failed(env: Env) -> bool {
        let f = (**env).ExceptionCheck.unwrap()(env) != 0;
        if f {
            (**env).ExceptionClear.unwrap()(env);
        }
        f
    }

    unsafe fn string(env: Env, text: &str) -> ndk_sys::jstring {
        let text = CString::new(text.replace('\0', "")).unwrap_or_default();
        (**env).NewStringUTF.unwrap()(env, text.as_ptr())
    }

    unsafe fn request(env: Env, url: &str, secret: &str, body: Option<&str>) -> Option<(u16, String)> {
        macro_rules! check {
            ($v:expr) => {{
                let v = $v;
                if failed(env) {
                    return None;
                }
                v
            }};
        }
        let address = string(env, url);
        let url = check!(ndk_utils::new_object!(env, "java/net/URL", "(Ljava/lang/String;)V", address));
        let link = check!(ndk_utils::call_object_method!(env, url, "openConnection", "()Ljava/net/URLConnection;"));
        if body.is_some() {
            let post = string(env, "POST");
            check!(ndk_utils::call_void_method!(env, link, "setRequestMethod", "(Ljava/lang/String;)V", post));
            let (key, value) = (string(env, "X-Device-Secret"), string(env, secret));
            check!(ndk_utils::call_void_method!(env, link, "setRequestProperty", "(Ljava/lang/String;Ljava/lang/String;)V", key, value));
        }
        check!(ndk_utils::call_void_method!(env, link, "setConnectTimeout", "(I)V", 10_000i32));
        check!(ndk_utils::call_void_method!(env, link, "setReadTimeout", "(I)V", 35_000i32));
        if let Some(body) = body {
            check!(ndk_utils::call_void_method!(env, link, "setDoOutput", "(Z)V", 1i32));
            // Kirim isi (Java byte[]).
            let bytes = body.as_bytes();
            let array = (**env).NewByteArray.unwrap()(env, bytes.len() as i32);
            (**env).SetByteArrayRegion.unwrap()(env, array, 0, bytes.len() as i32, bytes.as_ptr() as _);
            let out = check!(ndk_utils::call_object_method!(env, link, "getOutputStream", "()Ljava/io/OutputStream;"));
            check!(ndk_utils::call_void_method!(env, out, "write", "([B)V", array));
            check!(ndk_utils::call_void_method!(env, out, "close", "()V"));
        }
        let code = check!(ndk_utils::call_int_method!(env, link, "getResponseCode", "()I")) as u16;
        let mut reply = Vec::new();
        if code == 200 {
            let input = check!(ndk_utils::call_object_method!(env, link, "getInputStream", "()Ljava/io/InputStream;"));
            let buffer = (**env).NewByteArray.unwrap()(env, 8192);
            loop {
                let n = check!(ndk_utils::call_int_method!(env, input, "read", "([B)I", buffer));
                if n < 0 || reply.len() > 2 * super::MAX_BODY {
                    break;
                }
                let start = reply.len();
                reply.resize(start + n as usize, 0u8);
                (**env).GetByteArrayRegion.unwrap()(env, buffer, 0, n, reply[start..].as_mut_ptr() as _);
            }
            check!(ndk_utils::call_void_method!(env, input, "close", "()V"));
        }
        Some((code, String::from_utf8_lossy(&reply).into_owned()))
    }

    fn send(url: &str, secret: &str, body: Option<&str>) -> Option<(u16, String)> {
        if !url.starts_with("https://") {
            return None;
        }
        unsafe {
            let env = android::attach_jni_env();
            (**env).PushLocalFrame.unwrap()(env, 32);
            let result = request(env, url, secret, body);
            failed(env);
            (**env).PopLocalFrame.unwrap()(env, std::ptr::null_mut());
            result
        }
    }

    pub fn post(url: &str, secret: &str, body: &str) -> Option<(u16, String)> {
        send(url, secret, Some(body))
    }

    pub fn get(url: &str) -> Option<(u16, String)> {
        send(url, "", None)
    }

    /// Thread harus dilepas dari Java sebelum selesai.
    pub fn leave() {
        unsafe {
            let env = android::attach_jni_env();
            let mut vm: *mut ndk_sys::JavaVM = std::ptr::null_mut();
            (**env).GetJavaVM.unwrap()(env, &mut vm);
            (**vm).DetachCurrentThread.unwrap()(vm);
        }
    }
}

/// Di komputer hanya http (untuk menguji relay di mesin sendiri).
#[cfg(not(target_os = "android"))]
mod web {
    use std::io::Write;

    pub fn post(url: &str, secret: &str, body: &str) -> Option<(u16, String)> {
        let (host, path) = url.strip_prefix("http://")?.split_once('/')?;
        let mut stream = std::net::TcpStream::connect(host).ok()?;
        stream.set_read_timeout(Some(std::time::Duration::from_secs(35))).ok()?;
        write!(stream, "POST /{path} HTTP/1.1\r\nHost: {host}\r\nX-Device-Secret: {secret}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).ok()?;
        let (head, reply) = super::read_http(&mut stream).ok()?;
        Some((head.split_whitespace().nth(1)?.parse().ok()?, String::from_utf8_lossy(&reply).into_owned()))
    }

    pub fn get(url: &str) -> Option<(u16, String)> {
        let (host, path) = url.strip_prefix("http://")?.split_once('/')?;
        let mut stream = std::net::TcpStream::connect(host).ok()?;
        stream.set_read_timeout(Some(std::time::Duration::from_secs(35))).ok()?;
        write!(stream, "GET /{path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n").ok()?;
        let (head, reply) = super::read_http(&mut stream).ok()?;
        Some((head.split_whitespace().nth(1)?.parse().ok()?, String::from_utf8_lossy(&reply).into_owned()))
    }

    pub fn leave() {}
}

// ---------- Di thread utama ----------

struct Host<'a> {
    app: &'a mut App,
    done: Vec<String>,
}

impl mcp::Host for Host<'_> {
    fn call(&mut self, name: &str, args: &Json) -> Result<Reply, String> {
        let result = self.run(name, args);
        self.done.push(format!("{name}: {}", if result.is_ok() { "ok" } else { "ditolak" }));
        result
    }
}

impl Host<'_> {
    fn run(&mut self, name: &str, args: &Json) -> Result<Reply, String> {
        let kind = mcp::kind(name).ok_or("Unknown tool")?;
        let slot = match kind {
            Kind::Read => None,
            Kind::Edit => Some(0),
            Kind::Delete => Some(1),
            Kind::Render => Some(2),
            Kind::Export => Some(3),
        };
        if slot.is_some_and(|s| !self.app.mcp.allow[s]) {
            return Err("Not allowed. The user can enable this in Xelo: MCP > Permissions.".into());
        }
        let app = &mut *self.app;
        if name == "undo" {
            app.history(true);
            return Ok(Reply::text("Undone"));
        }
        if name == "export_model" {
            use crate::extra::Format;
            let format = match args.get("format").text() {
                Some("glb") => Format::Gltf,
                Some("obj") => Format::Obj,
                Some("stl") => Format::Stl,
                Some("fbx") => Format::Fbx,
                _ => return Err("Unknown format".into()),
            };
            app.export(format);
            return Ok(Reply::text(app.message.clone()));
        }
        let changes = matches!(kind, Kind::Edit | Kind::Delete);
        if changes {
            // Keluar dari Mode Edit/pahat supaya indeks titik tidak basi.
            app.set_mode(crate::app::Mode::Object);
            app.snapshot();
        }
        let selected = app.selected.and_then(|i| app.objects.get(i)).map(|o| o.id);
        let camera = app.shot_camera(app.frame.round() as u32).map_or(app.cam, crate::scene::camera_view);
        let backdrop: Backdrop = app.backdrop;
        let range = (app.anim.timeline.start, app.anim.timeline.end);
        let frame = app.frame;
        let mut stage = mcp::Stage { objects: &mut app.objects, camera, backdrop, frame, range };
        let result = mcp::run(&mut stage, name, args);
        let sky = stage.backdrop;
        if changes {
            app.backdrop = sky;
            if result.is_err() {
                app.history(true);
            } else {
                let again = app.objects.iter().position(|o| Some(o.id) == selected);
                app.select_only(again);
                app.dirty = true;
            }
            app.refresh();
        }
        result
    }
}

/// Mengerjakan permintaan yang menunggu. Dipanggil sekali tiap frame.
pub fn poll(app: &mut App) {
    // Satu per frame supaya layar tetap hidup.
    let Some(request) = app.mcp.rx.as_ref().and_then(|r| r.try_recv().ok()) else { return };
    let mut host = Host { app, done: Vec::new() };
    let reply = mcp::handle(&mut host, &request.body);
    let done = host.done;
    for line in done {
        let at = get_time() as u64;
        app.message = format!("AI: {line}");
        app.mcp.note(format!("{:02}:{:02}  {line}", at / 60, at % 60));
    }
    let _ = request.reply.send(reply);
}

// ---------- Panel ----------

fn switch(input: &Input, x: f32, y: f32, u: f32, on: &mut bool) -> bool {
    let r = Rect::new(x, y, 46.0 * u, 22.0 * u);
    let changed = button(input, r, if *on { "On" } else { "Off" }, *on);
    if changed {
        *on = !*on;
    }
    changed
}

fn short(text: &str, keep: usize) -> String {
    if text.chars().count() <= keep {
        text.into()
    } else {
        format!("{}...", text.chars().take(keep).collect::<String>())
    }
}

pub fn draw(app: &mut App, input: &Input, u: f32) {
    if !app.mcp.open {
        return;
    }
    let m = &mut app.mcp;
    let (white, dim, yellow) = (Color::new(0.93, 0.93, 0.93, 1.0), Color::new(0.62, 0.62, 0.65, 1.0), Color::new(0.95, 0.8, 0.35, 1.0));
    draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.0, 0.0, 0.0, 0.65));
    let w = (screen_width() - 40.0 * u).min(560.0 * u);
    let r = Rect::new((screen_width() - w) / 2.0, 14.0 * u, w, screen_height() - 28.0 * u);
    rounded(r, 6.0 * u, Color::new(0.11, 0.11, 0.13, 1.0));
    label("MCP Server", r.x + 12.0 * u, r.y + 21.0 * u, 15.0 * u, white);
    if button(input, Rect::new(r.x + r.w - 62.0 * u, r.y + 5.0 * u, 56.0 * u, 23.0 * u), "Selesai", true) {
        m.open = false;
    }
    let tabs = [(Page::General, "Umum"), (Page::Permissions, "Izin"), (Page::Connect, "Sambungkan"), (Page::Activity, "Aktivitas")];
    for (i, (page, name)) in tabs.into_iter().enumerate() {
        let tab = Rect::new(r.x + i as f32 * r.w / 4.0, r.y + 32.0 * u, r.w / 4.0, 26.0 * u);
        if button(input, tab, name, m.page == page) {
            m.page = page;
        }
    }
    panel(Rect::new(r.x, r.y + 59.0 * u, r.w, 1.0), dim);
    let x = r.x + 14.0 * u;
    let y = r.y + 66.0 * u;
    let side = r.x + r.w - 14.0 * u;
    let text = |t: &str, row: f32, c: Color| label(t, x, y + row * u, 11.0 * u, c);
    let at = |dx: f32, row: f32, bw: f32| Rect::new(x + dx * u, y + row * u, bw * u, 23.0 * u);
    match m.page {
        Page::General => {
            text("Server MCP", 15.0, white);
            if switch(input, side - 46.0 * u, y, u, &mut m.on) {
                m.apply();
            }
            let status = m.relay_status.lock().map(|s| s.clone()).unwrap_or_default();
            text(&format!("Lokal: {}", m.local_status), 34.0, dim);
            text(&format!("Internet: {}", if m.relay.is_empty() { "alamat relay belum diisi" } else if status.is_empty() { "mati" } else { &status }), 49.0, if status == "Terhubung" { white } else { yellow });
            text("Izinkan dari Wi-Fi", 72.0, white);
            if switch(input, side - 46.0 * u, y + 58.0 * u, u, &mut m.wifi) {
                m.apply();
            }
            text(&format!("Port {}", m.port), 98.0, white);
            for (k, (name, step)) in [("-", -1i32), ("+", 1), ("Bawaan", 0)].into_iter().enumerate() {
                if button(input, Rect::new(side - (150.0 - 40.0 * k as f32) * u, y + 84.0 * u, if k == 2 { 70.0 } else { 36.0 } * u, 22.0 * u), name, false) {
                    m.port = if step == 0 { PORT } else { (m.port as i32 + step).clamp(1024, 65535) as u16 };
                    m.apply();
                }
            }
            text("Wajib token", 126.0, white);
            if switch(input, side - 46.0 * u, y + 112.0 * u, u, &mut m.require_token) {
                m.apply();
            }
            if !m.require_token {
                text("Tanpa token, siapa pun yang tahu URL bisa mengubah proyek.", 143.0, yellow);
            } else {
                let shown = if m.show_token { m.token.clone() } else { format!("{}{}", short(&m.token, 6), "******") };
                text(&format!("Token: {shown}"), 148.0, dim);
            }
            if button(input, at(0.0, 158.0, 80.0), if m.show_token { "Sembunyi" } else { "Lihat" }, false) {
                m.show_token = !m.show_token;
            }
            if button(input, at(86.0, 158.0, 90.0), "Salin token", false) {
                clipboard_set(&m.token);
                app.message = "Token disalin".into();
            }
            if button(input, at(182.0, 158.0, 90.0), "Ganti token", false) {
                if let Some(t) = random_hex(12) {
                    m.token = t;
                    m.apply();
                }
            }
        }
        Page::Permissions => {
            text("Membaca adegan selalu boleh selama server menyala.", 14.0, dim);
            let names = ["Menambah dan mengubah objek", "Menghapus objek", "Merender gambar", "Menyimpan ekspor ke folder"];
            let mut changed = false;
            for (i, name) in names.into_iter().enumerate() {
                let row = 30.0 + 32.0 * i as f32;
                text(name, row + 15.0, white);
                changed |= switch(input, side - 46.0 * u, y + row * u, u, &mut m.allow[i]);
            }
            if changed {
                m.save();
            }
            text("Setiap perubahan dari AI bisa dibatalkan dengan Undo.", 180.0, dim);
        }
        Page::Connect => {
            let public = m.public_url();
            text("Alamat lokal (komputer di Wi-Fi yang sama)", 12.0, white);
            text(&m.local_url(), 28.0, dim);
            if !m.wifi {
                text("Nyalakan 'Izinkan dari Wi-Fi' di tab Umum dulu.", 42.0, yellow);
            }
            if button(input, at(0.0, 49.0, 100.0), "Salin URL lokal", false) {
                // Hanya untuk program di komputer atau HP yang sama jaringan.
                clipboard_set(&m.local_url());
                app.message = "URL lokal disalin".into();
            }
            if button(input, at(106.0, 49.0, 140.0), "Salin konfigurasi", false) {
                let auth = if m.require_token { format!(r#","headers":{{"Authorization":"Bearer {}"}}"#, m.token) } else { String::new() };
                let url = if public.is_empty() { m.local_url() } else { public.clone() };
                clipboard_set(&format!(r#"{{"mcpServers":{{"xelo":{{"serverUrl":"{url}"{auth}}}}}}}"#));
                app.message = "Konfigurasi Antigravity disalin".into();
            }
            text("Alamat internet (lewat relay)", 92.0, white);
            // Token di ujung URL disamarkan di layar.
            let shown = if public.is_empty() { "Relay belum dipasang. Salin alamat relay, lalu ketuk Tempel.".into() } else { short(&public, 62) };
            text(&shown, 108.0, dim);
            if button(input, at(0.0, 116.0, 100.0), "Salin URL", !public.is_empty()) {
                if public.is_empty() {
                    app.message = "Belum ada URL: relay belum dipasang".into();
                } else {
                    clipboard_set(&public);
                    app.message = "URL disalin".into();
                }
            }
            if button(input, at(106.0, 116.0, 100.0), "URL baru", false) {
                if let Some(s) = random_hex(8) {
                    m.session = s;
                    m.apply();
                }
            }
            if button(input, at(212.0, 116.0, 100.0), "Tempel relay", false) {
                let pasted = clipboard_get().unwrap_or_default().trim().trim_end_matches('/').to_string();
                let secure = pasted.starts_with("https://") || (!cfg!(target_os = "android") && pasted.starts_with("http://"));
                if secure && pasted.len() < 200 && !pasted.contains(char::is_whitespace) {
                    m.relay = pasted;
                    m.apply();
                } else {
                    app.message = "Papan klip tidak berisi alamat https".into();
                }
            }
            if button(input, at(318.0, 116.0, 100.0), "Hapus relay", false) {
                m.relay.clear();
                m.apply();
            }
            text("Claude: Konektor > Tambah konektor kustom, lalu tempel URL.", 158.0, white);
            text("Biarkan Xelo tetap terbuka di layar selama AI bekerja.", 173.0, yellow);
        }
        Page::Activity => {
            if m.log.is_empty() {
                text("Belum ada aktivitas.", 14.0, dim);
            }
            let rows = ((r.h - 80.0 * u) / (14.0 * u)) as usize;
            for (i, line) in m.log.iter().rev().take(rows).enumerate() {
                text(line, 14.0 + 14.0 * i as f32, white);
            }
        }
    }
    // Pesan aplikasi tertutup panel ini, jadi ditampilkan lagi di sini.
    label(&app.message, x, r.y + r.h - 9.0 * u, 11.0 * u, yellow);
}
