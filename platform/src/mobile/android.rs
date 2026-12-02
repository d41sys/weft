//! Android: the activity a program lives in, and what is asked of it through JNI.
//!
//! The window library's Android backend (winit over `android-activity`, with `GameActivity`)
//! gives the window, the touches, the keys and the soft keyboard's show and hide; this file does
//! what it does not give: the clipboard, links and the share sheet, the room the system's bars and
//! the keyboard take (`WindowInsets`), the system's settings, the short tick under a finger, and
//! the soft keyboard's text (`GameActivity`'s `TextInputState`, which carries the composition).
//!
//! A program's `android_main` hands over the `AndroidApp` it is given (`set_app`) before it runs
//! the scene, and the manifest names `GameActivity` (see `PORTING.md`).
//!
//! Every call into Java can fail (a service the device lacks, a method an older version of
//! Android has not got): the failure is a pending Java exception, which is cleared, and the
//! answer is "no".

use std::sync::OnceLock;

use jni::objects::{JObject, JString, JValue};
use jni::{JNIEnv, JavaVM};
pub use winit::platform::android::activity::AndroidApp;
use winit::platform::android::activity::input::{TextInputState, TextSpan};

use crate::insets::{AndroidInsets, Insets};
use crate::settings::SystemSettings;
use crate::softkeys::Snapshot;

use super::Share;

static APP: OnceLock<AndroidApp> = OnceLock::new();

/// Gives the host the `AndroidApp` of the activity. Call it first in `android_main`, before
/// `run_scene`: the window library's event loop is built from it.
pub fn set_app(app: AndroidApp) {
    // The activity's standard error goes nowhere: a panic is said to the system's log.
    std::panic::set_hook(Box::new(|info| log(&format!("panic: {info}"))));
    let _ = APP.set(app);
}

#[link(name = "log")]
unsafe extern "C" {
    fn __android_log_write(
        priority: std::ffi::c_int,
        tag: *const std::ffi::c_char,
        text: *const std::ffi::c_char,
    ) -> std::ffi::c_int;
}

/// Writes `message` to the system's log (`adb logcat -s weft`), as an error.
pub fn log(message: &str) {
    const ERROR: std::ffi::c_int = 6;
    let text = std::ffi::CString::new(message.replace('\0', " ")).unwrap_or_default();
    // SAFETY: both strings are NUL-terminated and live for the call.
    unsafe { __android_log_write(ERROR, c"weft".as_ptr(), text.as_ptr()) };
}

/// The activity's app, once `android_main` has handed it over.
pub(crate) fn app() -> Option<&'static AndroidApp> {
    APP.get()
}

/// Runs `f` with the Java environment of this thread (attached if it was not) and the activity.
/// `None` when the activity is not there or `f` fails; a Java exception that `f` left is cleared.
pub(crate) fn with_activity<R>(
    f: impl FnOnce(&mut JNIEnv<'_>, &JObject<'_>) -> jni::errors::Result<R>,
) -> Option<R> {
    let context = ndk_context::android_context();
    if context.vm().is_null() || context.context().is_null() {
        return None;
    }
    // SAFETY: the pointers are the process's JavaVM and the activity's global reference, which
    // `android-activity` registered with `ndk-context` and keeps for as long as the activity.
    let vm = unsafe { JavaVM::from_raw(context.vm().cast()) }.ok()?;
    let mut env = vm.attach_current_thread().ok()?;
    // SAFETY: as above; a `JObject` made from a global reference is not deleted when dropped.
    let activity = unsafe { JObject::from_raw(context.context().cast()) };
    match f(&mut env, &activity) {
        Ok(v) => Some(v),
        Err(_) => {
            // A pending exception would abort the next call.
            let _ = env.exception_clear();
            None
        }
    }
}

fn string_of(env: &mut JNIEnv<'_>, s: JObject<'_>) -> jni::errors::Result<String> {
    let s = JString::from(s);
    Ok(env.get_string(&s)?.into())
}

/// The system's clipboard service.
fn clipboard_manager<'a>(
    env: &mut JNIEnv<'a>,
    activity: &JObject<'_>,
) -> jni::errors::Result<JObject<'a>> {
    let name = env.new_string("clipboard")?;
    env.call_method(
        activity,
        "getSystemService",
        "(Ljava/lang/String;)Ljava/lang/Object;",
        &[JValue::Object(&name)],
    )?
    .l()
}

/// The text on the clipboard, as the text of its first item (a link or a piece of HTML is turned
/// into text by the system).
pub(crate) fn clipboard_text() -> Option<String> {
    with_activity(|env, activity| {
        let manager = clipboard_manager(env, activity)?;
        if manager.is_null() {
            return Ok(None);
        }
        let clip = env
            .call_method(
                &manager,
                "getPrimaryClip",
                "()Landroid/content/ClipData;",
                &[],
            )?
            .l()?;
        if clip.is_null() {
            return Ok(None);
        }
        let count = env.call_method(&clip, "getItemCount", "()I", &[])?.i()?;
        if count < 1 {
            return Ok(None);
        }
        let item = env
            .call_method(
                &clip,
                "getItemAt",
                "(I)Landroid/content/ClipData$Item;",
                &[JValue::Int(0)],
            )?
            .l()?;
        let text = env
            .call_method(
                &item,
                "coerceToText",
                "(Landroid/content/Context;)Ljava/lang/CharSequence;",
                &[JValue::Object(activity)],
            )?
            .l()?;
        if text.is_null() {
            return Ok(None);
        }
        let text = env
            .call_method(&text, "toString", "()Ljava/lang/String;", &[])?
            .l()?;
        string_of(env, text).map(Some)
    })
    .flatten()
}

/// Puts `text` (and its `html`, when it has one) on the clipboard; with neither, clears it.
pub(crate) fn set_clipboard(text: Option<&str>, html: Option<&str>) {
    with_activity(|env, activity| {
        let manager = clipboard_manager(env, activity)?;
        if manager.is_null() {
            return Ok(());
        }
        let Some(text) = text.or(html) else {
            // `clearPrimaryClip` is from API 28; an older Android keeps what it had.
            env.call_method(&manager, "clearPrimaryClip", "()V", &[])?;
            return Ok(());
        };
        let label = env.new_string("weft")?;
        let body = env.new_string(text)?;
        let clip = match html {
            Some(html) => {
                let html = env.new_string(html)?;
                env.call_static_method(
                    "android/content/ClipData",
                    "newHtmlText",
                    "(Ljava/lang/CharSequence;Ljava/lang/CharSequence;Ljava/lang/String;)Landroid/content/ClipData;",
                    &[
                        JValue::Object(&label),
                        JValue::Object(&body),
                        JValue::Object(&html),
                    ],
                )?
            }
            None => env.call_static_method(
                "android/content/ClipData",
                "newPlainText",
                "(Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Landroid/content/ClipData;",
                &[JValue::Object(&label), JValue::Object(&body)],
            )?,
        }
        .l()?;
        env.call_method(
            &manager,
            "setPrimaryClip",
            "(Landroid/content/ClipData;)V",
            &[JValue::Object(&clip)],
        )?;
        Ok(())
    });
}

/// Starts the activity that shows `url` (the person's browser or the app that claims the
/// address). False when none does.
pub(crate) fn open_url(url: &str) -> bool {
    with_activity(|env, activity| {
        let address = env.new_string(url)?;
        let uri = env
            .call_static_method(
                "android/net/Uri",
                "parse",
                "(Ljava/lang/String;)Landroid/net/Uri;",
                &[JValue::Object(&address)],
            )?
            .l()?;
        let action = env.new_string("android.intent.action.VIEW")?;
        let intent = env.new_object(
            "android/content/Intent",
            "(Ljava/lang/String;Landroid/net/Uri;)V",
            &[JValue::Object(&action), JValue::Object(&uri)],
        )?;
        env.call_method(
            activity,
            "startActivity",
            "(Landroid/content/Intent;)V",
            &[JValue::Object(&intent)],
        )?;
        Ok(())
    })
    .is_some()
}

/// The share sheet (`ACTION_SEND` of plain text, through the chooser).
pub(crate) fn share(item: &Share) -> bool {
    let Some(text) = item.text.as_deref() else {
        return false;
    };
    with_activity(|env, activity| {
        let action = env.new_string("android.intent.action.SEND")?;
        let intent = env.new_object(
            "android/content/Intent",
            "(Ljava/lang/String;)V",
            &[JValue::Object(&action)],
        )?;
        let mime = env.new_string("text/plain")?;
        env.call_method(
            &intent,
            "setType",
            "(Ljava/lang/String;)Landroid/content/Intent;",
            &[JValue::Object(&mime)],
        )?;
        let key = env.new_string("android.intent.extra.TEXT")?;
        let body = env.new_string(text)?;
        env.call_method(
            &intent,
            "putExtra",
            "(Ljava/lang/String;Ljava/lang/CharSequence;)Landroid/content/Intent;",
            &[JValue::Object(&key), JValue::Object(&body)],
        )?;
        let title = match &item.title {
            Some(t) => JObject::from(env.new_string(t)?),
            None => JObject::null(),
        };
        let chooser = env
            .call_static_method(
                "android/content/Intent",
                "createChooser",
                "(Landroid/content/Intent;Ljava/lang/CharSequence;)Landroid/content/Intent;",
                &[JValue::Object(&intent), JValue::Object(&title)],
            )?
            .l()?;
        env.call_method(
            activity,
            "startActivity",
            "(Landroid/content/Intent;)V",
            &[JValue::Object(&chooser)],
        )?;
        Ok(())
    })
    .is_some()
}

/// An `int` getter of the insets object, or 0 for a method this Android has not got.
fn inset(env: &mut JNIEnv<'_>, insets: &JObject<'_>, getter: &str) -> i32 {
    match env
        .call_method(insets, getter, "()I", &[])
        .and_then(|v| v.i())
    {
        Ok(v) => v,
        Err(_) => {
            let _ = env.exception_clear();
            0
        }
    }
}

/// What the window's `WindowInsets` say, in physical px; `None` before the window is attached to
/// the screen.
pub(crate) fn window_insets() -> Option<AndroidInsets> {
    with_activity(|env, activity| {
        let window = env
            .call_method(activity, "getWindow", "()Landroid/view/Window;", &[])?
            .l()?;
        let decor = env
            .call_method(&window, "getDecorView", "()Landroid/view/View;", &[])?
            .l()?;
        let insets = env
            .call_method(
                &decor,
                "getRootWindowInsets",
                "()Landroid/view/WindowInsets;",
                &[],
            )?
            .l()?;
        if insets.is_null() {
            return Ok(None);
        }
        let side = |env: &mut JNIEnv<'_>, o: &JObject<'_>, names: [&str; 4]| {
            [
                inset(env, o, names[0]),
                inset(env, o, names[1]),
                inset(env, o, names[2]),
                inset(env, o, names[3]),
            ]
        };
        let system = side(
            env,
            &insets,
            [
                "getSystemWindowInsetLeft",
                "getSystemWindowInsetTop",
                "getSystemWindowInsetRight",
                "getSystemWindowInsetBottom",
            ],
        );
        let stable = side(
            env,
            &insets,
            [
                "getStableInsetLeft",
                "getStableInsetTop",
                "getStableInsetRight",
                "getStableInsetBottom",
            ],
        );
        // The screen's cutout (API 28): its safe insets, when it has one.
        let mut cutout = [0; 4];
        if let Ok(c) = env
            .call_method(
                &insets,
                "getDisplayCutout",
                "()Landroid/view/DisplayCutout;",
                &[],
            )
            .and_then(|v| v.l())
        {
            if !c.is_null() {
                cutout = side(
                    env,
                    &c,
                    [
                        "getSafeInsetLeft",
                        "getSafeInsetTop",
                        "getSafeInsetRight",
                        "getSafeInsetBottom",
                    ],
                );
            }
        } else {
            let _ = env.exception_clear();
        }
        Ok(Some(AndroidInsets {
            system,
            stable,
            cutout,
        }))
    })
    .flatten()
}

/// The room the bars and the keyboard take, logical px.
pub(crate) fn insets(_: &winit::window::Window, scale: f32) -> (Insets, f32) {
    match window_insets() {
        Some(i) => crate::insets::android(i, scale),
        None => (Insets::ZERO, 0.0),
    }
}

/// The system's "animator duration scale" (Settings, Developer options or Accessibility, "Remove
/// animations") is 0: the person wants no motion.
pub(crate) fn reduce_motion() -> bool {
    with_activity(|env, activity| {
        let resolver = env
            .call_method(
                activity,
                "getContentResolver",
                "()Landroid/content/ContentResolver;",
                &[],
            )?
            .l()?;
        let name = env.new_string("animator_duration_scale")?;
        let scale = env
            .call_static_method(
                "android/provider/Settings$Global",
                "getFloat",
                "(Landroid/content/ContentResolver;Ljava/lang/String;F)F",
                &[
                    JValue::Object(&resolver),
                    JValue::Object(&name),
                    JValue::Float(1.0),
                ],
            )?
            .f()?;
        Ok(scale == 0.0)
    })
    .unwrap_or(false)
}

/// The person's text size setting (`Configuration.fontScale`).
fn font_scale() -> Option<f32> {
    with_activity(|env, activity| {
        let resources = env
            .call_method(
                activity,
                "getResources",
                "()Landroid/content/res/Resources;",
                &[],
            )?
            .l()?;
        let config = env
            .call_method(
                &resources,
                "getConfiguration",
                "()Landroid/content/res/Configuration;",
                &[],
            )?
            .l()?;
        env.get_field(&config, "fontScale", "F")?.f()
    })
}

/// Whether the screen shows more than sRGB (`Configuration.isScreenWideColorGamut`, level 26).
fn wide_gamut() -> bool {
    with_activity(|env, activity| {
        let resources = env
            .call_method(
                activity,
                "getResources",
                "()Landroid/content/res/Resources;",
                &[],
            )?
            .l()?;
        let config = env
            .call_method(
                &resources,
                "getConfiguration",
                "()Landroid/content/res/Configuration;",
                &[],
            )?
            .l()?;
        env.call_method(&config, "isScreenWideColorGamut", "()Z", &[])?
            .z()
    })
    .unwrap_or(false)
}

/// The languages the person prefers, most wanted first (`Configuration.getLocales`, level 24).
pub(crate) fn locales() -> Vec<String> {
    with_activity(|env, activity| {
        let resources = env
            .call_method(
                activity,
                "getResources",
                "()Landroid/content/res/Resources;",
                &[],
            )?
            .l()?;
        let config = env
            .call_method(
                &resources,
                "getConfiguration",
                "()Landroid/content/res/Configuration;",
                &[],
            )?
            .l()?;
        let list = env
            .call_method(&config, "getLocales", "()Landroid/os/LocaleList;", &[])?
            .l()?;
        let tags = env
            .call_method(&list, "toLanguageTags", "()Ljava/lang/String;", &[])?
            .l()?;
        let tags: String = env.get_string(&JString::from(tags))?.into();
        Ok(tags)
    })
    .map(|tags| tags.split(',').map(str::to_string).collect())
    .unwrap_or_default()
}

pub(crate) fn settings() -> SystemSettings {
    SystemSettings {
        text_scale: font_scale().unwrap_or(1.0),
        wide_color: wide_gamut(),
        ..SystemSettings::default()
    }
    .sanitised()
}

/// Whether the system is in its dark theme (`Configuration.uiMode`).
pub fn dark_mode() -> bool {
    use winit::platform::android::activity::ndk::configuration::UiModeNight;
    app().is_some_and(|app| app.config().ui_mode_night() == UiModeNight::Yes)
}

/// The short tick of a long press, on the activity's view.
pub(crate) fn haptic_tick() {
    let Some(app) = app() else {
        return;
    };
    app.run_on_java_main_thread(Box::new(|| {
        with_activity(|env, activity| {
            let window = env
                .call_method(activity, "getWindow", "()Landroid/view/Window;", &[])?
                .l()?;
            let decor = env
                .call_method(&window, "getDecorView", "()Landroid/view/View;", &[])?
                .l()?;
            // HapticFeedbackConstants.LONG_PRESS
            env.call_method(&decor, "performHapticFeedback", "(I)Z", &[JValue::Int(0)])?;
            Ok(())
        });
    }));
}

/// The back button had nothing to go back to: the task goes to the background, as the system's
/// own apps do on their last screen.
pub(crate) fn leave_to_background() {
    let Some(app) = app() else {
        return;
    };
    app.run_on_java_main_thread(Box::new(|| {
        with_activity(|env, activity| {
            env.call_method(activity, "moveTaskToBack", "(Z)Z", &[JValue::Bool(1)])?;
            Ok(())
        });
    }));
}

/// The document the soft keyboard holds: `GameActivity`'s `TextInputState`, whose places are
/// UTF-8 byte offsets of its text.
pub(crate) fn read_text_state() -> Option<Snapshot> {
    let state = app()?.text_input_state();
    let span = |s: TextSpan| s.start..s.end;
    Some(Snapshot::from_bytes(
        &state.text,
        span(state.selection),
        state.compose_region.map(span),
    ))
}

/// Gives the soft keyboard the document of the field, for it to edit.
pub(crate) fn write_text_state(doc: &Snapshot) {
    let Some(app) = app() else {
        return;
    };
    let bytes = |r: &std::ops::Range<usize>| TextSpan {
        start: doc.byte_of(r.start),
        end: doc.byte_of(r.end),
    };
    app.set_text_input_state(TextInputState {
        text: doc.text.clone(),
        selection: bytes(&doc.selection),
        compose_region: doc.compose.as_ref().map(bytes),
    });
}
