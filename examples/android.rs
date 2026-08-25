//! Android proof-of-concept for `dark-light`.
//!
//! Build and run on a connected device/emulator with:
//!
//! ```sh
//! cargo apk run --example android
//! ```
//!
//! It logs the detected theme mode once at startup, then logs every change as
//! you toggle the system theme (Settings -> Display -> Dark theme, or the
//! quick-settings tile). Watch the output with:
//!
//! ```sh
//! adb logcat -s dark_light_poc:V
//! ```

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(_app: android_activity::AndroidApp) {
    use log::{error, info};

    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("dark_light_poc"),
    );

    match dark_light::detect() {
        Ok(mode) => info!("detect() -> {:?}", mode),
        Err(err) => error!("detect() failed: {}", err),
    }

    match dark_light::subscribe() {
        Ok(watcher) => {
            info!("watching for theme changes; toggle the system theme to see updates");
            for mode in watcher.iter() {
                info!("theme changed -> {:?}", mode);
            }
        }
        Err(err) => error!("subscribe() failed: {}", err),
    }
}

#[cfg(not(target_os = "android"))]
#[allow(dead_code)] // built as a `cdylib`; `main` is only a hint for non-Android hosts.
fn main() {
    eprintln!("This example only runs on Android. Try: cargo apk run --example android");
}
