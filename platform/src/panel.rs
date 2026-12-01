//! What a window is besides a titled rectangle: how high it floats, whether it has a frame, whether
//! showing it makes the application the active one, and where on the screens it appears.
//!
//! A scene gives these as `Scene::window_options` and the host reads them when it opens the
//! window. A launcher or a palette is a borderless window that floats above the others, does not
//! bring the application forward and appears on the screen the pointer is on; it goes away when
//! it loses the keys (`Scene::focus_changed`).
//!
//! The placement is arithmetic on the screens' rectangles, kept apart from the system so that it
//! can be checked without a display.

use winit::window::Window;

/// How far above the other windows a window floats.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum WindowLevel {
    /// With the other windows of the application.
    #[default]
    Normal,
    /// Above the windows of other programs, as a tool palette is.
    Floating,
    /// Above the floating windows and the menu bar's own, as a status display is.
    Status,
    /// Above everything but the screen saver, as a pop-up menu is.
    PopUp,
}

impl WindowLevel {
    /// The system's number of the level.
    pub fn raw(self) -> isize {
        match self {
            WindowLevel::Normal => 0,
            WindowLevel::Floating => 3,
            WindowLevel::Status => 25,
            WindowLevel::PopUp => 101,
        }
    }
}

/// Where a window appears when it opens.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum WindowPlace {
    /// Where the system puts it.
    #[default]
    System,
    /// In the middle of the main screen.
    Center,
    /// On the screen the pointer is on, with the middle of the window at `x` and `y` of the
    /// screen's usable area, each from 0 to 1 from the left and from the top: `(0.5, 0.5)` is the
    /// middle, `(0.5, 0.3)` is above it, where a launcher sits. The window is kept inside the
    /// area.
    PointerScreen { x: f32, y: f32 },
}

/// The options of one window.
#[derive(Clone, Debug, PartialEq)]
pub struct WindowOptions {
    pub level: WindowLevel,
    /// No title bar, no buttons, no border.
    pub borderless: bool,
    /// Showing and clicking the window makes the application the active one. A window that does
    /// not (a panel) still takes the keys when it is clicked or shown, and leaves the windows
    /// of other programs where they are.
    pub activating: bool,
    pub place: WindowPlace,
    pub resizable: bool,
}

impl Default for WindowOptions {
    fn default() -> WindowOptions {
        WindowOptions {
            level: WindowLevel::Normal,
            borderless: false,
            activating: true,
            place: WindowPlace::System,
            resizable: true,
        }
    }
}

/// A rectangle of the screens' common space, whose origin is at the bottom left of the main
/// screen and whose y goes up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Area {
    pub fn new(x: f64, y: f64, w: f64, h: f64) -> Area {
        Area { x, y, w, h }
    }

    fn contains(&self, (x, y): (f64, f64)) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }

    /// The square of the distance from the point to the nearest point of the area.
    fn distance2(&self, (x, y): (f64, f64)) -> f64 {
        let dx = (self.x - x).max(0.0).max(x - (self.x + self.w));
        let dy = (self.y - y).max(0.0).max(y - (self.y + self.h));
        dx * dx + dy * dy
    }
}

/// A screen: all of it, and what is left of it below the menu bar and above the Dock.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub frame: Area,
    pub visible: Area,
}

/// The screen the pointer is on; when it is on none (between two that do not touch), the nearest.
/// `None` when there are no screens.
pub fn screen_under(screens: &[Screen], pointer: (f64, f64)) -> Option<&Screen> {
    screens
        .iter()
        .find(|s| s.frame.contains(pointer))
        .or_else(|| {
            screens.iter().min_by(|a, b| {
                a.frame
                    .distance2(pointer)
                    .total_cmp(&b.frame.distance2(pointer))
            })
        })
}

/// The bottom left corner of a window of `size` whose middle is at `(fx, fy)` of `area`, each
/// from 0 to 1 from the left and from the top, moved the least that keeps it inside `area`. A
/// window too big for the area is put at its left and its top.
pub fn place_in(area: Area, size: (f64, f64), fx: f64, fy: f64) -> (f64, f64) {
    let (fx, fy) = (fx.clamp(0.0, 1.0), fy.clamp(0.0, 1.0));
    let x = area.x + fx * area.w - size.0 / 2.0;
    let y = area.y + (1.0 - fy) * area.h - size.1 / 2.0;
    let x = x.min(area.x + area.w - size.0).max(area.x);
    let y = y.max(area.y).min(area.y + area.h - size.1);
    (x, y)
}

/// Sets what the options say about `window`, which is not shown yet.
pub(crate) fn prepare(window: &Window, options: &WindowOptions) {
    imp::prepare(window, options);
}

#[cfg(target_os = "macos")]
mod imp {
    use std::sync::LazyLock;

    use objc2::declare::ClassBuilder;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, AnyObject, Bool, Sel};
    use objc2::{msg_send, msg_send_id, sel};
    use objc2_foundation::{NSPoint, NSRect};
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use winit::window::Window;

    use super::{Area, Screen, WindowOptions, WindowPlace, place_in, screen_under};

    /// The style bit that makes a panel not activate the application.
    const NONACTIVATING_PANEL: usize = 1 << 7;
    /// The collection behaviours that let a floating window show over every space and over a
    /// full screen window of another program.
    const CAN_JOIN_ALL_SPACES: usize = 1 << 0;
    const FULL_SCREEN_AUXILIARY: usize = 1 << 8;

    extern "C" fn yes(_: *mut AnyObject, _: Sel) -> Bool {
        Bool::YES
    }

    extern "C" fn no(_: *mut AnyObject, _: Sel) -> Bool {
        Bool::NO
    }

    /// A panel that can take the keys and is never the main window. `None` when the system has
    /// no such class.
    static PANEL: LazyLock<Option<&'static AnyClass>> = LazyLock::new(|| {
        let mut b = ClassBuilder::new("WeftPanel", AnyClass::get("NSPanel")?)?;
        // SAFETY: the functions have the arguments and results their selectors have.
        unsafe {
            b.add_method(
                sel!(canBecomeKeyWindow),
                yes as extern "C" fn(*mut AnyObject, Sel) -> Bool,
            );
            b.add_method(
                sel!(canBecomeMainWindow),
                no as extern "C" fn(*mut AnyObject, Sel) -> Bool,
            );
        }
        Some(b.register())
    });

    fn ns_window(window: &Window) -> Option<Retained<AnyObject>> {
        let handle = window.window_handle().ok()?;
        let RawWindowHandle::AppKit(h) = handle.as_raw() else {
            return None;
        };
        // SAFETY: the handle's view is the window's content view, which lives as long as the
        // window; `window` is a plain getter.
        unsafe {
            let view: &AnyObject = h.ns_view.cast::<AnyObject>().as_ref();
            msg_send_id![view, window]
        }
    }

    /// The window becomes an instance of the panel class that does not activate the application.
    /// Done only when the panel class adds nothing to the size of the window's own, so that the
    /// object has room for all it has.
    fn into_panel(win: &AnyObject) -> bool {
        let Some(panel) = *PANEL else {
            return false;
        };
        if panel.instance_size() > win.class().instance_size() {
            return false;
        }
        // SAFETY: the class is a subclass of `NSPanel`, which is of `NSWindow`, as the window's
        // class is, and has no variable of its own (checked above by size).
        unsafe { AnyObject::set_class(win, panel) };
        true
    }

    pub(super) fn screens() -> Vec<Screen> {
        let Some(mtm) = objc2_foundation::MainThreadMarker::new() else {
            return Vec::new();
        };
        let area = |r: NSRect| Area::new(r.origin.x, r.origin.y, r.size.width, r.size.height);
        objc2_app_kit::NSScreen::screens(mtm)
            .iter()
            .map(|s| Screen {
                frame: area(s.frame()),
                visible: area(s.visibleFrame()),
            })
            .collect()
    }

    fn pointer() -> (f64, f64) {
        // SAFETY: a plain class method.
        let p = unsafe { objc2_app_kit::NSEvent::mouseLocation() };
        (p.x, p.y)
    }

    pub(super) fn prepare(window: &Window, options: &WindowOptions) {
        let Some(win) = ns_window(window) else {
            return;
        };
        // SAFETY: plain getters and setters of the window, on the main thread.
        unsafe {
            if !options.activating && into_panel(&win) {
                let mask: usize = msg_send![&*win, styleMask];
                let _: () = msg_send![&*win, setStyleMask: mask | NONACTIVATING_PANEL];
                let _: () = msg_send![&*win, setBecomesKeyOnlyIfNeeded: Bool::NO];
            }
            if options.level != super::WindowLevel::Normal {
                let _: () = msg_send![&*win, setLevel: options.level.raw()];
                // A raised window stays when the application is not the active one, and shows on
                // every space and above a full screen window.
                let _: () = msg_send![&*win, setHidesOnDeactivate: Bool::NO];
                let behaviour: usize = msg_send![&*win, collectionBehavior];
                let _: () = msg_send![
                    &*win,
                    setCollectionBehavior: behaviour | CAN_JOIN_ALL_SPACES | FULL_SCREEN_AUXILIARY
                ];
            }
            if options.borderless {
                let _: () = msg_send![&*win, setHasShadow: Bool::YES];
            }
            match options.place {
                WindowPlace::System => {}
                WindowPlace::Center => {
                    let _: () = msg_send![&*win, center];
                }
                WindowPlace::PointerScreen { x, y } => {
                    let screens = screens();
                    if let Some(screen) = screen_under(&screens, pointer()) {
                        let frame: NSRect = msg_send![&*win, frame];
                        let (ox, oy) = place_in(
                            screen.visible,
                            (frame.size.width, frame.size.height),
                            f64::from(x),
                            f64::from(y),
                        );
                        let _: () = msg_send![&*win, setFrameOrigin: NSPoint::new(ox, oy)];
                    }
                }
            }
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    use winit::window::Window;

    use super::WindowOptions;

    pub(super) fn prepare(_: &Window, _: &WindowOptions) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(x: f64, y: f64, w: f64, h: f64, top_bar: f64) -> Screen {
        Screen {
            frame: Area::new(x, y, w, h),
            visible: Area::new(x, y, w, h - top_bar),
        }
    }

    #[test]
    fn levels_rise() {
        let levels = [
            WindowLevel::Normal,
            WindowLevel::Floating,
            WindowLevel::Status,
            WindowLevel::PopUp,
        ];
        assert!(levels.windows(2).all(|p| p[0].raw() < p[1].raw()));
        assert_eq!(WindowLevel::default(), WindowLevel::Normal);
    }

    #[test]
    fn the_defaults_are_an_ordinary_window() {
        let o = WindowOptions::default();
        assert_eq!(o.level, WindowLevel::Normal);
        assert!(!o.borderless && o.activating && o.resizable);
        assert_eq!(o.place, WindowPlace::System);
    }

    #[test]
    fn the_screen_under_the_pointer_is_the_one_that_has_it() {
        // Two screens side by side; the second is smaller and lower.
        let screens = [
            screen(0.0, 0.0, 1440.0, 900.0, 25.0),
            screen(1440.0, -100.0, 1920.0, 1080.0, 25.0),
        ];
        assert_eq!(screen_under(&screens, (100.0, 100.0)), Some(&screens[0]));
        assert_eq!(screen_under(&screens, (1500.0, 500.0)), Some(&screens[1]));
        // The edge between them belongs to the right one.
        assert_eq!(screen_under(&screens, (1440.0, 500.0)), Some(&screens[1]));
        // In the menu bar: still on the screen.
        assert_eq!(screen_under(&screens, (100.0, 899.0)), Some(&screens[0]));
    }

    #[test]
    fn a_pointer_on_no_screen_gets_the_nearest() {
        let screens = [
            screen(0.0, 0.0, 100.0, 100.0, 0.0),
            screen(500.0, 0.0, 100.0, 100.0, 0.0),
        ];
        assert_eq!(screen_under(&screens, (150.0, 50.0)), Some(&screens[0]));
        assert_eq!(screen_under(&screens, (400.0, 50.0)), Some(&screens[1]));
        assert_eq!(screen_under(&screens, (550.0, 900.0)), Some(&screens[1]));
        assert_eq!(screen_under(&[], (0.0, 0.0)), None);
    }

    #[test]
    fn a_window_is_put_where_its_middle_is_asked_to_be() {
        let area = Area::new(0.0, 0.0, 1000.0, 800.0);
        // The middle of the area: the corner is half the size away from it.
        assert_eq!(place_in(area, (400.0, 200.0), 0.5, 0.5), (300.0, 300.0));
        // A launcher's third from the top: y goes up, so it is a third from the top edge.
        let (x, y) = place_in(area, (400.0, 200.0), 0.5, 0.25);
        assert_eq!(x, 300.0);
        assert_eq!(y, 800.0 * 0.75 - 100.0);
        // The offset of the screen is kept.
        let area = Area::new(1440.0, -100.0, 1000.0, 800.0);
        assert_eq!(
            place_in(area, (400.0, 200.0), 0.5, 0.5),
            (1440.0 + 300.0, -100.0 + 300.0)
        );
    }

    #[test]
    fn a_window_is_kept_inside_the_area() {
        let area = Area::new(0.0, 0.0, 1000.0, 800.0);
        // The top left, and the bottom right.
        assert_eq!(place_in(area, (400.0, 200.0), 0.0, 0.0), (0.0, 600.0));
        assert_eq!(place_in(area, (400.0, 200.0), 1.0, 1.0), (600.0, 0.0));
        // Asked from beyond the edges, the same.
        assert_eq!(place_in(area, (400.0, 200.0), -3.0, 7.0), (0.0, 0.0));
        // Too big: its left and its top are the area's.
        assert_eq!(place_in(area, (1200.0, 900.0), 0.5, 0.5), (0.0, -100.0));
    }
}
