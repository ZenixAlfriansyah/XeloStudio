//! Memutar lagu saat mengedit. Di Android memakai MediaPlayer bawaan (lewat JNI);
//! di komputer diam.

#[cfg(not(target_os = "android"))]
mod sistem {
    pub fn play(_path: &str, _seconds: f32) {}
    pub fn pause() {}
    pub fn position() -> Option<f32> {
        None
    }
    pub fn beat() {}
}

#[cfg(target_os = "android")]
mod sistem {
    use macroquad::miniquad::native::android::{self, ndk_sys, ndk_utils};
    use std::ffi::CString;
    use std::sync::{Mutex, Once};
    use std::time::{Duration, Instant};

    type Env = *mut ndk_sys::JNIEnv;

    struct Player {
        /// Referensi global ke objek MediaPlayer (0 = tidak ada).
        object: usize,
        path: String,
        playing: bool,
        /// Kapan layar terakhir digambar.
        beat: Option<Instant>,
    }

    static PLAYER: Mutex<Player> = Mutex::new(Player { object: 0, path: String::new(), playing: false, beat: None });
    static GUARD: Once = Once::new();

    unsafe fn failed(env: Env) -> bool {
        let failed = (**env).ExceptionCheck.unwrap()(env) != 0;
        if failed {
            (**env).ExceptionClear.unwrap()(env);
        }
        failed
    }

    unsafe fn release(env: Env, p: &mut Player) {
        if p.object != 0 {
            let object = p.object as ndk_sys::jobject;
            ndk_utils::call_void_method!(env, object, "release", "()V");
            failed(env);
            (**env).DeleteGlobalRef.unwrap()(env, object);
        }
        (p.object, p.playing) = (0, false);
    }

    /// Menyiapkan MediaPlayer untuk berkas `path`; gagal = objek kosong.
    unsafe fn open(env: Env, p: &mut Player, path: &str) {
        release(env, p);
        p.path = path.into();
        let Ok(text) = CString::new(path) else { return };
        (**env).PushLocalFrame.unwrap()(env, 8);
        let object = ndk_utils::new_object!(env, "android/media/MediaPlayer", "()V");
        if !failed(env) && !object.is_null() {
            let name = (**env).NewStringUTF.unwrap()(env, text.as_ptr());
            ndk_utils::call_void_method!(env, object, "setDataSource", "(Ljava/lang/String;)V", name);
            if !failed(env) {
                ndk_utils::call_void_method!(env, object, "prepare", "()V");
                if !failed(env) {
                    p.object = (**env).NewGlobalRef.unwrap()(env, object) as usize;
                }
            }
        }
        (**env).PopLocalFrame.unwrap()(env, std::ptr::null_mut());
    }

    unsafe fn stop(env: Env, p: &mut Player) {
        if p.object != 0 && p.playing {
            ndk_utils::call_void_method!(env, p.object as ndk_sys::jobject, "pause", "()V");
            failed(env);
        }
        p.playing = false;
    }

    /// Menghentikan lagu bila layar berhenti digambar (aplikasi ditinggalkan).
    fn guard() {
        std::thread::spawn(|| loop {
            std::thread::sleep(Duration::from_millis(250));
            let Ok(mut p) = PLAYER.lock() else { continue };
            if p.playing && p.beat.is_some_and(|b| b.elapsed() > Duration::from_millis(400)) {
                unsafe {
                    let env = android::attach_jni_env();
                    stop(env, &mut p);
                }
            }
        });
    }

    pub fn play(path: &str, seconds: f32) {
        GUARD.call_once(guard);
        let Ok(mut p) = PLAYER.lock() else { return };
        unsafe {
            let env = android::attach_jni_env();
            if p.path != path {
                open(env, &mut p, path);
            }
            if p.object == 0 {
                return;
            }
            let object = p.object as ndk_sys::jobject;
            let length = ndk_utils::call_int_method!(env, object, "getDuration", "()I");
            let at = (seconds.max(0.0) * 1000.0) as i32;
            if failed(env) || at >= length {
                stop(env, &mut p);
                return;
            }
            ndk_utils::call_void_method!(env, object, "seekTo", "(I)V", at);
            failed(env);
            ndk_utils::call_void_method!(env, object, "start", "()V");
            p.playing = !failed(env);
            p.beat = Some(Instant::now());
        }
    }

    pub fn pause() {
        let Ok(mut p) = PLAYER.lock() else { return };
        if p.playing {
            unsafe {
                let env = android::attach_jni_env();
                stop(env, &mut p);
            }
        }
    }

    /// Posisi lagu yang sedang berbunyi, dalam detik.
    pub fn position() -> Option<f32> {
        let p = PLAYER.lock().ok()?;
        if !p.playing {
            return None;
        }
        unsafe {
            let env = android::attach_jni_env();
            let ms = ndk_utils::call_int_method!(env, p.object as ndk_sys::jobject, "getCurrentPosition", "()I");
            (!failed(env)).then_some(ms as f32 / 1000.0)
        }
    }

    /// Dipanggil tiap frame layar.
    pub fn beat() {
        if let Ok(mut p) = PLAYER.lock() {
            p.beat = Some(Instant::now());
        }
    }
}

pub use sistem::{beat, pause, play, position};

/// Keadaan pemutaran di editor.
#[derive(Default)]
pub struct Monitor {
    /// Lagu sedang mengikuti animasi.
    running: bool,
    last_frame: f32,
    /// Sisa waktu cuplikan saat timeline digeser.
    snippet: f32,
    path: Option<String>,
}

impl Monitor {
    /// `at` = detik lagu pada frame sekarang.
    pub fn follow(&mut self, path: Option<&str>, at: f32, frame: f32, playing: bool, dt: f32) {
        beat();
        let Some(path) = path else {
            pause();
            (self.running, self.snippet, self.path) = (false, 0.0, None);
            return;
        };
        // Lagu baru dipasang: jangan langsung berbunyi.
        let fresh = self.path.as_deref() != Some(path);
        if fresh {
            pause();
            (self.path, self.running, self.snippet, self.last_frame) = (Some(path.into()), false, 0.0, frame);
        }
        if playing {
            // Mulai, atau menyamakan lagi setelah mengulang dari awal / tersendat.
            if !self.running || frame < self.last_frame || position().is_some_and(|p| (p - at).abs() > 0.25) {
                play(path, at);
            }
            (self.running, self.snippet) = (true, 0.0);
        } else {
            if self.running {
                pause();
                self.running = false;
            } else if frame != self.last_frame {
                if self.snippet <= 0.0 {
                    play(path, at);
                    self.snippet = 0.12;
                }
            } else if self.snippet > 0.0 {
                self.snippet -= dt;
                if self.snippet <= 0.0 {
                    pause();
                }
            }
        }
        self.last_frame = frame;
    }
}
