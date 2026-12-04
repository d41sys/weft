//! iOS: what UIKit gives a program beyond the window the window library opens: the pasteboard,
//! links and the share sheet, the system's settings, the soft keyboard's frame, the short tick
//! under a finger, and the room the status bar, the notch and the home indicator take.
//!
//! UIKit is for the main thread; a call from another thread is done there (or, for the
//! pasteboard, which UIKit allows from any thread, where it is).

// UIKit marks the single-scene entry points deprecated for scenes; the host has one window.
#![allow(deprecated)]

use std::ptr::NonNull;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use objc2_foundation::{
    MainThreadMarker, NSArray, NSDictionary, NSNotification, NSNotificationCenter,
    NSOperationQueue, NSRect, NSString, NSURL,
};
use objc2_ui_kit::{
    UIAccessibilityDarkerSystemColorsEnabled, UIAccessibilityIsReduceMotionEnabled,
    UIAccessibilityIsReduceTransparencyEnabled, UIActivityViewController, UIApplication,
    UIImpactFeedbackGenerator, UIImpactFeedbackStyle, UIPasteboard, UIScreen,
};
use weft_base::{Point, Size};
use winit::window::Window;

use crate::insets::{self, Insets};
use crate::settings::SystemSettings;

use super::Share;

/// The height of the keyboard over the bottom of the screen, as `f32` bits, in logical px.
static KEYBOARD: AtomicU32 = AtomicU32::new(0);

const PLAIN_TEXT: &str = "public.utf8-plain-text";
const HTML: &str = "public.html";

/// The text on the pasteboard.
pub(crate) fn clipboard_text() -> Option<String> {
    // SAFETY: the pasteboard is thread-safe, and `string` is a plain getter.
    let board = unsafe { UIPasteboard::generalPasteboard() };
    let text = unsafe { board.string() }?;
    Some(text.to_string())
}

/// Puts `text` and its `html` on the pasteboard as one item; with neither, clears it.
pub(crate) fn set_clipboard(text: Option<&str>, html: Option<&str>) {
    // SAFETY: as above; `setItems:` takes an array of dictionaries from type to value.
    unsafe {
        let board = UIPasteboard::generalPasteboard();
        let mut keys = Vec::new();
        let mut values: Vec<Retained<NSString>> = Vec::new();
        if let Some(t) = text.or(html) {
            keys.push(NSString::from_str(PLAIN_TEXT));
            values.push(NSString::from_str(t));
        }
        if let Some(h) = html {
            keys.push(NSString::from_str(HTML));
            values.push(NSString::from_str(h));
        }
        if keys.is_empty() {
            let empty: Retained<NSArray<AnyObject>> = NSArray::new();
            let _: () = msg_send![&*board, setItems: &*empty];
            return;
        }
        let key_refs: Vec<&NSString> = keys.iter().map(|k| &**k).collect();
        let dict = NSDictionary::from_retained_objects(&key_refs, &values);
        let items = NSArray::from_retained_slice(&[dict]);
        let _: () = msg_send![&*board, setItems: &*items];
    }
}

/// Runs `f` on the main thread: now when this is it, else queued for it.
fn on_main(f: impl FnOnce(MainThreadMarker) + Send + 'static) {
    if let Some(mtm) = MainThreadMarker::new() {
        f(mtm);
        return;
    }
    let f = std::sync::Mutex::new(Some(f));
    let block = RcBlock::new(move || {
        if let (Some(f), Some(mtm)) = (
            f.lock().ok().and_then(|mut f| f.take()),
            MainThreadMarker::new(),
        ) {
            f(mtm);
        }
    });
    // SAFETY: the block is copied by the queue and runs once on the main thread.
    unsafe { NSOperationQueue::mainQueue().addOperationWithBlock(&block) };
}

/// Asks the system to open `url` (its default app, a browser). True when it was asked; the
/// answer of the system comes later and is not waited for.
pub(crate) fn open_url(url: &str) -> bool {
    // SAFETY: a plain constructor.
    let Some(address) = (unsafe { NSURL::URLWithString(&NSString::from_str(url)) }) else {
        return false;
    };
    let shared = SendRetained(address);
    on_main(move |mtm| {
        let SendRetained(address) = shared;
        // SAFETY: on the main thread; `openURL:options:completionHandler:` takes empty options.
        unsafe {
            let app = UIApplication::sharedApplication(mtm);
            let options: Retained<NSDictionary<NSString, AnyObject>> = NSDictionary::new();
            app.openURL_options_completionHandler(&address, &options, None);
        }
    });
    true
}

/// A retained object that is only touched again on the thread that is to use it.
struct SendRetained<T>(Retained<T>);
// SAFETY: the object is handed to the main thread whole and used there only.
unsafe impl<T> Send for SendRetained<T> {}

/// The activity sheet for `item`, over the root view controller.
pub(crate) fn share(item: &Share) -> bool {
    let Some(text) = item.text.clone() else {
        return false;
    };
    on_main(move |mtm| {
        // SAFETY: on the main thread, with views and controllers made and used there.
        unsafe {
            let app = UIApplication::sharedApplication(mtm);
            let Some(window) = app.keyWindow() else {
                return;
            };
            let Some(root) = window.rootViewController() else {
                return;
            };
            let string = NSString::from_str(&text);
            let items: Retained<NSArray<AnyObject>> =
                NSArray::from_retained_slice(&[Retained::cast_unchecked::<AnyObject>(string)]);
            let sheet = UIActivityViewController::initWithActivityItems_applicationActivities(
                mtm.alloc(),
                &items,
                None,
            );
            // An iPad shows it as a popover, which has to come from a place in a view.
            let popover: Option<Retained<AnyObject>> =
                msg_send![&*sheet, popoverPresentationController];
            if let Some(popover) = popover
                && let Some(view) = root.view()
            {
                let bounds = view.bounds();
                let source = NSRect::new(
                    objc2_foundation::NSPoint::new(
                        bounds.size.width / 2.0,
                        bounds.size.height / 2.0,
                    ),
                    objc2_foundation::NSSize::new(0.0, 0.0),
                );
                let _: () = msg_send![&*popover, setSourceView: &*view];
                let _: () = msg_send![&*popover, setSourceRect: source];
            }
            root.presentViewController_animated_completion(&sheet, true, None);
        }
    });
    true
}

pub(crate) fn reduce_motion() -> bool {
    // SAFETY: a plain query of the accessibility settings.
    unsafe { UIAccessibilityIsReduceMotionEnabled() }.as_bool()
}

pub(crate) fn settings() -> SystemSettings {
    // SAFETY: plain queries of the accessibility settings.
    let (contrast, transparency) = unsafe {
        (
            UIAccessibilityDarkerSystemColorsEnabled().as_bool(),
            UIAccessibilityIsReduceTransparencyEnabled().as_bool(),
        )
    };
    SystemSettings {
        more_contrast: contrast,
        reduce_transparency: transparency,
        wide_color: wide_gamut(),
        ..SystemSettings::default()
    }
}

/// Whether the main screen shows Display P3 (`UITraitCollection.displayGamut`); false when asked
/// off the main thread, where UIKit may not be.
fn wide_gamut() -> bool {
    let Some(mtm) = MainThreadMarker::new() else {
        return false;
    };
    // SAFETY: on the main thread; plain getters of the screen and its trait collection.
    // `UIDisplayGamutP3` is 1 (`UIDisplayGamutSRGB` is 0).
    unsafe {
        let screen = UIScreen::mainScreen(mtm);
        let traits: Retained<AnyObject> = msg_send![&screen, traitCollection];
        let gamut: isize = msg_send![&traits, displayGamut];
        gamut == 1
    }
}

/// The tick of a medium tap under the finger.
pub(crate) fn haptic_tick() {
    on_main(|mtm| {
        // SAFETY: on the main thread.
        unsafe {
            let generator = UIImpactFeedbackGenerator::initWithStyle(
                mtm.alloc(),
                UIImpactFeedbackStyle::Medium,
            );
            generator.impactOccurred();
        }
    });
}

/// iOS has no back button to have nothing to go back to.
pub(crate) fn leave_to_background() {}

/// The room the system keeps free of the window's content, and the keyboard's height. The window
/// library says the free rectangle as its inner position and size; the screen is its outer size.
pub(crate) fn insets(window: &Window, scale: f32) -> (Insets, f32) {
    let s = f64::from(scale.max(f32::EPSILON));
    let screen = window.outer_size();
    let inner = window.inner_size();
    let at = window
        .inner_position()
        .map(|p| Point::new((f64::from(p.x) / s) as f32, (f64::from(p.y) / s) as f32))
        .unwrap_or(Point::ZERO);
    let safe = insets::from_inner_rect(
        Size::new(
            (f64::from(screen.width) / s) as f32,
            (f64::from(screen.height) / s) as f32,
        ),
        at,
        Size::new(
            (f64::from(inner.width) / s) as f32,
            (f64::from(inner.height) / s) as f32,
        ),
    );
    (safe, f32::from_bits(KEYBOARD.load(Ordering::Relaxed)))
}

/// Calls `changed` on the main thread whenever the soft keyboard's frame changes (it comes up, goes
/// away, changes size), after the height is kept for `insets`.
pub(crate) fn watch_keyboard(changed: Arc<dyn Fn() + Send + Sync>) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let height = UIScreen::mainScreen(mtm).bounds().size.height as f32;
    let name = NSString::from_str("UIKeyboardWillChangeFrameNotification");
    let hide = NSString::from_str("UIKeyboardWillHideNotification");
    let observe = |name: &NSString, hiding: bool| {
        let changed = Arc::clone(&changed);
        let key = NSString::from_str("UIKeyboardFrameEndUserInfoKey");
        let block = RcBlock::new(move |note: NonNull<NSNotification>| {
            // SAFETY: the notification is live for the call; `userInfo` is a dictionary of
            // objects, and the frame is an `NSValue` holding a `CGRect`.
            let kept = unsafe {
                if hiding {
                    0.0
                } else {
                    let note = note.as_ref();
                    let info: Option<Retained<AnyObject>> = msg_send![note, userInfo];
                    let value: Option<Retained<AnyObject>> =
                        info.and_then(|i| msg_send![&*i, objectForKey: &*key]);
                    match value {
                        Some(v) => {
                            let frame: NSRect = msg_send![&*v, CGRectValue];
                            insets::keyboard_over(
                                height,
                                frame.origin.y as f32,
                                frame.size.height as f32,
                            )
                        }
                        None => 0.0,
                    }
                }
            };
            KEYBOARD.store(kept.to_bits(), Ordering::Relaxed);
            changed();
        });
        // SAFETY: the centre keeps the observer for the life of the process.
        unsafe {
            let centre = NSNotificationCenter::defaultCenter();
            let token = centre.addObserverForName_object_queue_usingBlock(
                Some(name),
                None,
                Some(&NSOperationQueue::mainQueue()),
                &block,
            );
            std::mem::forget(token);
        }
    };
    observe(&name, false);
    observe(&hide, true);
    let _ = class!(NSObject);
}
