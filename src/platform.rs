//! What differs between desktop and Android: where saves go and whether
//! motion starts reduced.
//!
//! This is the only file that checks for Android. Everything else asks
//! here, so the rest of the game builds the same way for both.

use std::path::{Path, PathBuf};

const APP_DIR: &str = "stackfall";

/// The folder for the game's files, or `None` when none can be found.
#[cfg(not(target_os = "android"))]
pub fn data_dir() -> Option<PathBuf> {
    data_dir_from(|key| std::env::var(key).ok())
}

/// The app's internal storage (`Context.getFilesDir()`). It is private to
/// the app, needs no permission and is removed with it.
#[cfg(target_os = "android")]
pub fn data_dir() -> Option<PathBuf> {
    android::files_dir()
}

/// The desktop folder, with the environment lookup passed in so it can be
/// tested.
///
/// - `$XDG_DATA_HOME/stackfall` when that is an absolute path
/// - otherwise `~/Library/Application Support/stackfall` on macOS,
///   `%APPDATA%\stackfall` on Windows, `~/.local/share/stackfall` elsewhere
pub fn data_dir_from(env: impl Fn(&str) -> Option<String>) -> Option<PathBuf> {
    let non_empty = |key: &str| env(key).filter(|v| !v.is_empty());
    let base = if let Some(xdg) = non_empty("XDG_DATA_HOME").filter(|v| Path::new(v).is_absolute())
    {
        PathBuf::from(xdg)
    } else if cfg!(target_os = "windows") {
        PathBuf::from(non_empty("APPDATA")?)
    } else if cfg!(target_os = "macos") {
        PathBuf::from(non_empty("HOME")?).join("Library/Application Support")
    } else {
        PathBuf::from(non_empty("HOME")?).join(".local/share")
    };
    Some(base.join(APP_DIR))
}

/// Reduced motion before the player has chosen. On Android it follows
/// the system's "Remove animations" setting; desktop starts with motion.
#[cfg(not(target_os = "android"))]
pub fn reduced_motion_default() -> bool {
    false
}

#[cfg(target_os = "android")]
pub fn reduced_motion_default() -> bool {
    android::animations_off()
}

/// Calls into the Java activity that miniquad starts. Each runs once at
/// startup, on the game thread, which `attach_jni_env` attaches to the VM.
#[cfg(target_os = "android")]
mod android {
    use std::path::PathBuf;

    use macroquad::miniquad::native::android::{attach_jni_env, ndk_sys, ACTIVITY};
    use macroquad::miniquad::{call_object_method, get_utf_str};

    /// Clear a pending Java exception, so a failed call is just `None`.
    unsafe fn threw(env: *mut ndk_sys::JNIEnv) -> bool {
        if (**env).ExceptionCheck.unwrap()(env) != 0 {
            (**env).ExceptionClear.unwrap()(env);
            true
        } else {
            false
        }
    }

    pub fn files_dir() -> Option<PathBuf> {
        // SAFETY: ACTIVITY is the global ref miniquad made at startup, and
        // every object is checked for null before it is used.
        unsafe {
            let env = attach_jni_env();
            let dir = call_object_method!(env, ACTIVITY, "getFilesDir", "()Ljava/io/File;");
            if threw(env) || dir.is_null() {
                return None;
            }
            let path = call_object_method!(env, dir, "getAbsolutePath", "()Ljava/lang/String;");
            if threw(env) || path.is_null() {
                return None;
            }
            Some(PathBuf::from(get_utf_str!(env, path)))
        }
    }

    /// Whether "Remove animations" is on, which sets the animator
    /// duration scale to 0.
    pub fn animations_off() -> bool {
        // SAFETY: as in `files_dir`.
        unsafe {
            let env = attach_jni_env();
            let resolver = call_object_method!(
                env,
                ACTIVITY,
                "getContentResolver",
                "()Landroid/content/ContentResolver;"
            );
            if threw(env) || resolver.is_null() {
                return false;
            }
            let class =
                (**env).FindClass.unwrap()(env, c"android/provider/Settings$Global".as_ptr());
            if threw(env) || class.is_null() {
                return false;
            }
            let method = (**env).GetStaticMethodID.unwrap()(
                env,
                class,
                c"getFloat".as_ptr(),
                c"(Landroid/content/ContentResolver;Ljava/lang/String;F)F".as_ptr(),
            );
            if threw(env) || method.is_null() {
                return false;
            }
            let name = (**env).NewStringUTF.unwrap()(env, c"animator_duration_scale".as_ptr());
            // A float passes through JNI's C varargs as a double.
            let scale =
                (**env).CallStaticFloatMethod.unwrap()(env, class, method, resolver, name, 1.0f64);
            !threw(env) && scale == 0.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env<'a>(vars: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |key| {
            vars.iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| v.to_string())
        }
    }

    #[test]
    fn xdg_data_home_wins_when_absolute() {
        let dir = data_dir_from(env(&[("XDG_DATA_HOME", "/data"), ("HOME", "/home/a")]));
        assert_eq!(dir, Some(PathBuf::from("/data/stackfall")));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_relative_or_empty_xdg_falls_back_to_home() {
        for xdg in ["data", ""] {
            let dir = data_dir_from(env(&[("XDG_DATA_HOME", xdg), ("HOME", "/home/a")]));
            assert_eq!(dir, Some(PathBuf::from("/home/a/.local/share/stackfall")));
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn no_home_means_no_folder() {
        assert_eq!(data_dir_from(env(&[])), None);
    }
}
