//! What AppKit offers that winit does not: the behind-window blur, traffic
//! light placement, the pasteboard, opening URLs, and system preferences.
//! Everything here runs on the main thread, where winit calls the handlers.

use std::time::Duration;

use objc2::rc::Retained;
use objc2_app_kit::{
    NSAutoresizingMaskOptions, NSEvent, NSPasteboard, NSPasteboardTypeString, NSView,
    NSVisualEffectBlendingMode, NSVisualEffectMaterial, NSVisualEffectState, NSVisualEffectView,
    NSWindow, NSWindowButton, NSWindowOrderingMode, NSWindowStyleMask, NSWorkspace,
};
use objc2_foundation::{
    MainThreadMarker, NSPoint, NSRect, NSSize, NSString, NSURL, NSUserDefaults,
};
use weft_base::{Point, ThemeMode};
use weft_ui::Clipboard;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

use crate::Material;

/// The window's content view, which winit made the window's content view.
fn content_view(window: &Window) -> Option<Retained<NSView>> {
    let RawWindowHandle::AppKit(handle) = window.window_handle().ok()?.as_raw() else {
        return None;
    };
    // SAFETY: the handle's pointer is the window's live `NSView`, and the window outlives this call.
    unsafe { Retained::retain(handle.ns_view.as_ptr().cast::<NSView>()) }
}

fn ns_window(window: &Window) -> Option<Retained<NSWindow>> {
    content_view(window)?.window()
}

fn effect_material(material: Material) -> NSVisualEffectMaterial {
    match material {
        Material::Titlebar => NSVisualEffectMaterial::Titlebar,
        Material::Menu => NSVisualEffectMaterial::Menu,
        Material::Popover => NSVisualEffectMaterial::Popover,
        Material::Sidebar => NSVisualEffectMaterial::Sidebar,
        Material::HeaderView => NSVisualEffectMaterial::HeaderView,
        Material::Sheet => NSVisualEffectMaterial::Sheet,
        Material::WindowBackground => NSVisualEffectMaterial::WindowBackground,
        Material::HudWindow => NSVisualEffectMaterial::HUDWindow,
        Material::FullScreenUi => NSVisualEffectMaterial::FullScreenUI,
        Material::Tooltip => NSVisualEffectMaterial::ToolTip,
        Material::ContentBackground => NSVisualEffectMaterial::ContentBackground,
        Material::UnderWindowBackground => NSVisualEffectMaterial::UnderWindowBackground,
        Material::UnderPageBackground => NSVisualEffectMaterial::UnderPageBackground,
    }
}

/// The behind-window blur: an `NSVisualEffectView` below the Metal view.
#[derive(Default)]
pub struct Backdrop {
    /// Made on first use, in the window's frame view beneath the content view
    /// (winit insists its own view stays the content view).
    effect: Option<Retained<NSVisualEffectView>>,
}

impl Backdrop {
    /// Shows the blur with `material`, or hides it for `None`. False when the window cannot be reached.
    pub fn apply(&mut self, window: &Window, material: Option<Material>) -> bool {
        let Some(view) = content_view(window) else {
            return false;
        };
        if let Some(material) = material {
            if self.effect.is_none() {
                let Some(mtm) = MainThreadMarker::new() else {
                    return false;
                };
                // SAFETY: main thread; reads the live view's parent.
                let Some(frame) = (unsafe { view.superview() }) else {
                    return false;
                };
                // SAFETY: main thread; the new view joins the window's frame view beneath the live
                // content view and follows the frame's size.
                unsafe {
                    let effect = NSVisualEffectView::initWithFrame(mtm.alloc(), frame.bounds());
                    effect.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
                    effect.setState(NSVisualEffectState::Active);
                    effect.setAutoresizingMask(
                        NSAutoresizingMaskOptions::NSViewWidthSizable
                            | NSAutoresizingMaskOptions::NSViewHeightSizable,
                    );
                    frame.addSubview_positioned_relativeTo(
                        &effect,
                        NSWindowOrderingMode::NSWindowBelow,
                        Some(&view),
                    );
                    self.effect = Some(effect);
                }
            }
            if let Some(effect) = &self.effect {
                // SAFETY: plain property writes on a live view, on the main thread.
                unsafe {
                    effect.setMaterial(effect_material(material));
                }
                effect.setHidden(false);
            }
        } else if let Some(effect) = &self.effect {
            effect.setHidden(true);
        }
        true
    }
}

/// Moves the close/minimize/zoom buttons so the row's vertical centre is `at.y`
/// and the close button's left edge is `at.x` (logical px from the window's top-left).
/// AppKit resets the layout on resize and fullscreen changes, so call this again then.
pub fn place_traffic_lights(window: &Window, at: Point) {
    let Some(ns) = ns_window(window) else { return };
    if ns.styleMask().contains(NSWindowStyleMask::FullScreen) {
        return;
    }
    let (Some(close), Some(mini)) = (
        ns.standardWindowButton(NSWindowButton::NSWindowCloseButton),
        ns.standardWindowButton(NSWindowButton::NSWindowMiniaturizeButton),
    ) else {
        return;
    };
    let zoom = ns.standardWindowButton(NSWindowButton::NSWindowZoomButton);
    // SAFETY: main thread; only geometry of live views of this window is read and written.
    unsafe {
        let Some(bar) = close.superview() else { return };
        let Some(container) = bar.superview() else {
            return;
        };
        let button_h = close.frame().size.height;
        let h = (f64::from(at.y) * 2.0).max(button_h);
        let window_h = ns.frame().size.height;
        let cf = container.frame();
        container.setFrame(NSRect::new(
            NSPoint::new(cf.origin.x, window_h - h),
            NSSize::new(cf.size.width, h),
        ));
        bar.setFrame(NSRect::new(
            NSPoint::new(0.0, 0.0),
            NSSize::new(cf.size.width, h),
        ));
        let step = {
            let s = mini.frame().origin.x - close.frame().origin.x;
            if s > 0.0 { s } else { 20.0 }
        };
        let y = (h - button_h) / 2.0;
        let buttons = [Some(close), Some(mini), zoom];
        for (i, button) in buttons.iter().flatten().enumerate() {
            button.setFrameOrigin(NSPoint::new(f64::from(at.x) + step * i as f64, y));
        }
    }
}

/// The general pasteboard as the `Ui` clipboard.
pub struct Pasteboard;

impl Clipboard for Pasteboard {
    fn get(&mut self) -> Option<String> {
        // SAFETY: plain pasteboard read on the main thread.
        unsafe {
            let board = NSPasteboard::generalPasteboard();
            board
                .stringForType(NSPasteboardTypeString)
                .map(|s| s.to_string())
        }
    }

    fn set(&mut self, text: String) {
        set_clipboard(&text);
    }
}

pub fn set_clipboard(text: &str) {
    // SAFETY: plain pasteboard write on the main thread; the string and type are live objects.
    unsafe {
        let board = NSPasteboard::generalPasteboard();
        board.clearContents();
        board.setString_forType(&NSString::from_str(text), NSPasteboardTypeString);
    }
}

/// Opens `url` with its default handler.
pub fn open_url(url: &str) {
    // SAFETY: plain workspace call with a live URL object.
    unsafe {
        if let Some(url) = NSURL::URLWithString(&NSString::from_str(url)) {
            NSWorkspace::sharedWorkspace().openURL(&url);
        }
    }
}

/// What a double click on the titlebar does (System Settings > Desktop & Dock).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TitlebarAction {
    Zoom,
    Minimize,
    Nothing,
}

pub fn titlebar_double_click_action() -> TitlebarAction {
    // SAFETY: plain defaults read.
    let value = unsafe {
        NSUserDefaults::standardUserDefaults()
            .stringForKey(&NSString::from_str("AppleActionOnDoubleClick"))
    };
    match value.map(|s| s.to_string()).as_deref() {
        Some("Minimize") => TitlebarAction::Minimize,
        Some("None") => TitlebarAction::Nothing,
        _ => TitlebarAction::Zoom,
    }
}

/// `prefers-reduced-motion`: the Reduce Motion accessibility setting.
pub fn reduce_motion() -> bool {
    // SAFETY: plain workspace property read.
    unsafe { NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion() }
}

/// The system appearance, from the global defaults (works without a window).
pub fn system_theme() -> ThemeMode {
    // SAFETY: plain defaults read.
    let value = unsafe {
        NSUserDefaults::standardUserDefaults()
            .stringForKey(&NSString::from_str("AppleInterfaceStyle"))
    };
    if value.is_some_and(|s| s.to_string().eq_ignore_ascii_case("dark")) {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    }
}

/// The system's double-click interval.
pub fn double_click_interval() -> Duration {
    // SAFETY: plain class method.
    let seconds = unsafe { NSEvent::doubleClickInterval() };
    Duration::from_secs_f64(seconds.clamp(0.1, 5.0))
}
