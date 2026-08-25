// Dark/light mode detection on Android.
//
// Android exposes the current dark/light preference through the active
// `Configuration`'s `uiMode` field. The low bits selected by
// `UI_MODE_NIGHT_MASK` describe the night mode:
//
// * `UI_MODE_NIGHT_YES` -> dark theme
// * `UI_MODE_NIGHT_NO`  -> light theme
// * `UI_MODE_NIGHT_UNDEFINED` -> unspecified
//
// We reach the `Configuration` over JNI, starting from the Android `Context`
// and `JavaVM` that the host application publishes through `ndk-context`
// (both `android-activity` and `ndk-glue` populate it during startup). This
// keeps the crate free of any Android SDK/NDK build-time linking: only a JNI
// runtime call is made.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use jni::objects::JObject;
use jni::JavaVM;

use crate::{Error, Mode, Watcher};

// android.content.res.Configuration constants.
const UI_MODE_NIGHT_MASK: i32 = 0x30;
const UI_MODE_NIGHT_YES: i32 = 0x20;
const UI_MODE_NIGHT_NO: i32 = 0x10;

impl From<jni::errors::Error> for Error {
    fn from(error: jni::errors::Error) -> Self {
        Error::Android(error.to_string())
    }
}

pub fn detect() -> Result<Mode, Error> {
    let ctx = ndk_context::android_context();

    // SAFETY: `ndk-context` hands out the process-wide `JavaVM` pointer that the
    // Android runtime created; it is valid for the lifetime of the process.
    let vm = unsafe { JavaVM::from_raw(ctx.vm().cast()) }?;
    let mut env = vm.attach_current_thread()?;

    // SAFETY: `ndk-context` hands out a valid local/global reference to the
    // application `Context`; we only borrow it for the duration of the call.
    let context = unsafe { JObject::from_raw(ctx.context().cast()) };

    // context.getResources().getConfiguration().uiMode
    let resources = env
        .call_method(&context, "getResources", "()Landroid/content/res/Resources;", &[])?
        .l()?;
    let configuration = env
        .call_method(
            &resources,
            "getConfiguration",
            "()Landroid/content/res/Configuration;",
            &[],
        )?
        .l()?;
    let ui_mode = env.get_field(&configuration, "uiMode", "I")?.i()?;

    Ok(match ui_mode & UI_MODE_NIGHT_MASK {
        UI_MODE_NIGHT_YES => Mode::Dark,
        UI_MODE_NIGHT_NO => Mode::Light,
        _ => Mode::Unspecified,
    })
}

const POLL_INTERVAL: Duration = Duration::from_secs(1);

/// Background handle for an Android theme watcher.
///
/// Android delivers configuration (including night-mode) changes to the
/// component that owns an `Activity`, which this crate does not control from a
/// library context. Theme changes are therefore observed by polling [`detect`]
/// on an interval, matching the approach used on macOS.
pub struct WatchGuard {
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl Drop for WatchGuard {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

pub fn subscribe() -> Result<Watcher, Error> {
    let (sender, receiver) = mpsc::channel();
    let stop = Arc::new(AtomicBool::new(false));

    let mut last = detect()?;
    let watcher_stop = Arc::clone(&stop);
    let handle = std::thread::spawn(move || {
        while !watcher_stop.load(Ordering::Relaxed) {
            std::thread::sleep(POLL_INTERVAL);
            let Ok(mode) = detect() else { continue };
            if mode == last {
                continue;
            }
            last = mode;
            if sender.send(mode).is_err() {
                break;
            }
        }
    });

    Ok(Watcher {
        receiver,
        guard: WatchGuard {
            stop,
            handle: Some(handle),
        },
    })
}
