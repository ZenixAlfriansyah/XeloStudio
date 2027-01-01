//! Izin akses penyimpanan Android (dipanggil lewat JNI). Di komputer selalu diizinkan.

#[cfg(not(target_os = "android"))]
mod sistem {
    pub fn granted() -> bool {
        true
    }
    pub fn request() {}
    pub fn open_settings() {}
    pub fn open_url(url: &str) {
        println!("buka: {url}");
    }
    pub fn files_dir() -> Option<String> {
        None
    }
}

#[cfg(target_os = "android")]
mod sistem {
    use macroquad::miniquad::native::android::{self, ndk_sys, ndk_utils};
    use std::ffi::CString;

    const PACKAGE_URI: &str = "package:com.kenzylynx.xelo";
    const WRITE: &str = "android.permission.WRITE_EXTERNAL_STORAGE";
    const READ: &str = "android.permission.READ_EXTERNAL_STORAGE";
    type Env = *mut ndk_sys::JNIEnv;

    /// Menjalankan `f` dalam bingkai referensi lokal supaya tidak menumpuk.
    unsafe fn with_env<T>(f: impl FnOnce(Env) -> T) -> T {
        let env = android::attach_jni_env();
        (**env).PushLocalFrame.unwrap()(env, 16);
        let out = f(env);
        clear_exception(env);
        (**env).PopLocalFrame.unwrap()(env, std::ptr::null_mut());
        out
    }

    unsafe fn clear_exception(env: Env) -> bool {
        let failed = (**env).ExceptionCheck.unwrap()(env) != 0;
        if failed {
            (**env).ExceptionClear.unwrap()(env);
        }
        failed
    }

    unsafe fn string(env: Env, text: &str) -> ndk_sys::jstring {
        let text = CString::new(text).unwrap();
        (**env).NewStringUTF.unwrap()(env, text.as_ptr())
    }

    unsafe fn class(env: Env, name: &[u8]) -> ndk_sys::jclass {
        (**env).FindClass.unwrap()(env, name.as_ptr() as _)
    }

    unsafe fn sdk(env: Env) -> i32 {
        let version = class(env, b"android/os/Build$VERSION\0");
        let field = (**env).GetStaticFieldID.unwrap()(env, version, b"SDK_INT\0".as_ptr() as _, b"I\0".as_ptr() as _);
        (**env).GetStaticIntField.unwrap()(env, version, field)
    }

    /// Context.getFilesDir().getAbsolutePath()
    pub fn files_dir() -> Option<String> {
        unsafe {
            with_env(|env| {
                let file = ndk_utils::call_object_method!(env, android::ACTIVITY, "getFilesDir", "()Ljava/io/File;");
                if clear_exception(env) || file.is_null() {
                    return None;
                }
                let path = ndk_utils::call_object_method!(env, file, "getAbsolutePath", "()Ljava/lang/String;") as ndk_sys::jstring;
                if clear_exception(env) || path.is_null() {
                    return None;
                }
                let chars = (**env).GetStringUTFChars.unwrap()(env, path, std::ptr::null_mut());
                if chars.is_null() {
                    return None;
                }
                let text = std::ffi::CStr::from_ptr(chars).to_string_lossy().into_owned();
                (**env).ReleaseStringUTFChars.unwrap()(env, path, chars);
                Some(text)
            })
        }
    }

    pub fn granted() -> bool {
        unsafe {
            with_env(|env| {
                if sdk(env) >= 30 {
                    // Android 11+: "Akses semua file".
                    let environment = class(env, b"android/os/Environment\0");
                    let method = (**env).GetStaticMethodID.unwrap()(env, environment, b"isExternalStorageManager\0".as_ptr() as _, b"()Z\0".as_ptr() as _);
                    (**env).CallStaticBooleanMethod.unwrap()(env, environment, method) != 0
                } else {
                    let name = string(env, WRITE);
                    ndk_utils::call_int_method!(env, android::ACTIVITY, "checkSelfPermission", "(Ljava/lang/String;)I", name) == 0
                }
            })
        }
    }

    /// Membuka halaman pengaturan. False bila HP tidak punya halaman itu.
    unsafe fn start(env: Env, action: &str, with_package: bool) -> bool {
        let action = string(env, action);
        let intent = ndk_utils::new_object!(env, "android/content/Intent", "(Ljava/lang/String;)V", action);
        if with_package {
            let uri_class = class(env, b"android/net/Uri\0");
            let parse = (**env).GetStaticMethodID.unwrap()(env, uri_class, b"parse\0".as_ptr() as _, b"(Ljava/lang/String;)Landroid/net/Uri;\0".as_ptr() as _);
            let text = string(env, PACKAGE_URI);
            let uri = (**env).CallStaticObjectMethod.unwrap()(env, uri_class, parse, text);
            ndk_utils::call_object_method!(env, intent, "setData", "(Landroid/net/Uri;)Landroid/content/Intent;", uri);
        }
        ndk_utils::call_void_method!(env, android::ACTIVITY, "startActivity", "(Landroid/content/Intent;)V", intent);
        !clear_exception(env)
    }

    pub fn request() {
        unsafe {
            with_env(|env| {
                if sdk(env) >= 30 {
                    if !start(env, "android.settings.MANAGE_APP_ALL_FILES_ACCESS_PERMISSION", true) {
                        start(env, "android.settings.MANAGE_ALL_FILES_ACCESS_PERMISSION", false);
                    }
                } else {
                    let strings = class(env, b"java/lang/String\0");
                    let list = (**env).NewObjectArray.unwrap()(env, 2, strings, std::ptr::null_mut());
                    for (i, name) in [WRITE, READ].into_iter().enumerate() {
                        let name = string(env, name);
                        (**env).SetObjectArrayElement.unwrap()(env, list, i as i32, name);
                    }
                    ndk_utils::call_void_method!(env, android::ACTIVITY, "requestPermissions", "([Ljava/lang/String;I)V", list, 1i32);
                }
            })
        }
    }

    /// Membuka alamat web di peramban HP.
    pub fn open_url(url: &str) {
        if !url.starts_with("https://") || url.contains('\0') {
            return;
        }
        unsafe {
            with_env(|env| {
                let uri_class = class(env, b"android/net/Uri\0");
                let parse = (**env).GetStaticMethodID.unwrap()(env, uri_class, b"parse\0".as_ptr() as _, b"(Ljava/lang/String;)Landroid/net/Uri;\0".as_ptr() as _);
                let text = string(env, url);
                let uri = (**env).CallStaticObjectMethod.unwrap()(env, uri_class, parse, text);
                let action = string(env, "android.intent.action.VIEW");
                let intent = ndk_utils::new_object!(env, "android/content/Intent", "(Ljava/lang/String;Landroid/net/Uri;)V", action, uri);
                ndk_utils::call_void_method!(env, android::ACTIVITY, "startActivity", "(Landroid/content/Intent;)V", intent);
            })
        }
    }

    /// Cadangan bila dialog izin tidak muncul lagi ("Jangan tanya lagi").
    pub fn open_settings() {
        unsafe {
            with_env(|env| {
                start(env, "android.settings.APPLICATION_DETAILS_SETTINGS", true);
            })
        }
    }
}

pub use sistem::{files_dir, granted, open_settings, open_url, request};
