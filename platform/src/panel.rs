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

use std::path::PathBuf;
use weft_gfx::RgbaImage;
use winit::window::Window;

use crate::chrome::{Limits, Material, TitleBar};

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
    PointerScreen {
        /// Horizontal fraction across the usable screen area, from 0 (left) to 1 (right).
        x: f32,
        /// Vertical fraction down the usable screen area, from 0 (top) to 1 (bottom).
        y: f32,
    },
    /// On the screen the pointer is on, with the `anchor` point of the window (its top edge
    /// and middle, say) at `x` and `y` of the screen's usable area, each from 0 to 1 from the
    /// left and from the top. A launcher whose top edge is a sixth of the way down, in the
    /// middle of the width, is `anchor: Anchor::TOP, x: 0.5, y: 1.0 / 6.0`. The window is kept
    /// inside the area.
    PointerScreenAnchored {
        /// Point on the window aligned to `(x, y)`.
        anchor: Anchor,
        /// Horizontal fraction across the usable screen area, from 0 (left) to 1 (right).
        x: f32,
        /// Vertical fraction down the usable screen area, from 0 (top) to 1 (bottom).
        y: f32,
    },
}

/// A point of a window, as fractions of its size from the left and from the top: `(0, 0)` is its
/// top left corner, `(0.5, 0)` the middle of its top edge, `(0.5, 0.5)` its middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anchor {
    /// Horizontal fraction of window width from left (0) to right (1).
    pub x: f32,
    /// Vertical fraction of window height from top (0) to bottom (1).
    pub y: f32,
}

impl Anchor {
    /// Center of the window `(0.5, 0.5)`.
    pub const CENTER: Anchor = Anchor { x: 0.5, y: 0.5 };
    /// Middle of the top edge `(0.5, 0.0)`.
    pub const TOP: Anchor = Anchor { x: 0.5, y: 0.0 };
    /// Middle of the bottom edge `(0.5, 1.0)`.
    pub const BOTTOM: Anchor = Anchor { x: 0.5, y: 1.0 };
    /// Middle of the left edge `(0.0, 0.5)`.
    pub const LEFT: Anchor = Anchor { x: 0.0, y: 0.5 };
    /// Middle of the right edge `(1.0, 0.5)`.
    pub const RIGHT: Anchor = Anchor { x: 1.0, y: 0.5 };
    /// Top-left corner `(0.0, 0.0)`.
    pub const TOP_LEFT: Anchor = Anchor { x: 0.0, y: 0.0 };
    /// Top-right corner `(1.0, 0.0)`.
    pub const TOP_RIGHT: Anchor = Anchor { x: 1.0, y: 0.0 };
    /// Bottom-left corner `(0.0, 1.0)`.
    pub const BOTTOM_LEFT: Anchor = Anchor { x: 0.0, y: 1.0 };
    /// Bottom-right corner `(1.0, 1.0)`.
    pub const BOTTOM_RIGHT: Anchor = Anchor { x: 1.0, y: 1.0 };

    /// Creates an anchor from fractional coordinates `(x, y)`.
    pub const fn new(x: f32, y: f32) -> Anchor {
        Anchor { x, y }
    }
}

/// The options of one window.
#[derive(Clone, Debug, PartialEq)]
pub struct WindowOptions {
    /// File represented by this window, for the system's title bar and file proxy.
    pub represented_file: Option<PathBuf>,
    /// Whether that file has changes waiting to be saved.
    pub edited: bool,
    /// Image shown for the running application.
    pub app_icon: Option<RgbaImage>,
    /// Stacking level relative to other windows.
    pub level: WindowLevel,
    /// No title bar, no buttons, no border.
    pub borderless: bool,
    /// Showing and clicking the window makes the application the active one. A window that does
    /// not (a panel) still takes the keys when it is clicked or shown, and leaves the windows
    /// of other programs where they are.
    pub activating: bool,
    /// The window takes the keys when it is shown or clicked. Only a window that does not
    /// activate can do without: a sign over the program the person types in.
    pub takes_keys: bool,
    /// Initial placement strategy when the window opens.
    pub place: WindowPlace,
    /// Whether the user can resize the window.
    pub resizable: bool,
    /// How the title bar is drawn (`TitleBar`).
    pub title_bar: TitleBar,
    /// Where the window's three buttons are, as the first one's top left from the window's top
    /// left in logical px, when they are not where the system puts them.
    pub traffic_lights: Option<(f32, f32)>,
    /// The size the window may have, and the shape it keeps.
    pub limits: Limits,
    /// A material under the whole window.
    pub material: Option<Material>,
    /// The name the window's place is saved under, so that it opens where it was left.
    pub remember: Option<String>,
}

impl Default for WindowOptions {
    fn default() -> WindowOptions {
        WindowOptions {
            represented_file: None,
            edited: false,
            app_icon: None,
            level: WindowLevel::Normal,
            borderless: false,
            activating: true,
            takes_keys: true,
            place: WindowPlace::System,
            resizable: true,
            title_bar: TitleBar::Standard,
            traffic_lights: None,
            limits: Limits::default(),
            material: None,
            remember: None,
        }
    }
}

impl WindowOptions {
    /// A material under the whole window (`Sidebar`, `Content`, `Popover`): the window is
    /// translucent and shows it where the scene leaves nothing of its own. A part of a window is
    /// a material by the scene's own element (`El::material` in `weft`).
    pub fn material(mut self, material: Material) -> WindowOptions {
        self.material = Some(material);
        self
    }

    /// A title bar of the colour of the content, with no title.
    pub fn transparent_title_bar(mut self) -> WindowOptions {
        self.title_bar = TitleBar::Transparent;
        self
    }

    /// The content runs under the title bar, and the window's buttons float over it: the scene
    /// leaves them room (`Inset`), and says which part of itself moves the window
    /// (`Scene::drag_region_at`). A press on the rest is the scene's, also in the title bar's
    /// height.
    pub fn full_size_content(mut self) -> WindowOptions {
        self.title_bar = TitleBar::FullSize;
        self
    }

    /// The window's three buttons, the first with its top left `x` and `y` logical px from the
    /// window's top left.
    pub fn traffic_lights(mut self, x: f32, y: f32) -> WindowOptions {
        self.traffic_lights = Some((x, y));
        self
    }

    /// The window opens in the middle of the main screen.
    pub fn centered(mut self) -> WindowOptions {
        self.place = WindowPlace::Center;
        self
    }

    /// The least size of the window's content, in logical px.
    pub fn min_size(mut self, w: f32, h: f32) -> WindowOptions {
        self.limits.min = Some(weft_base::Size::new(w, h));
        self
    }

    /// The most size of the window's content, in logical px.
    pub fn max_size(mut self, w: f32, h: f32) -> WindowOptions {
        self.limits.max = Some(weft_base::Size::new(w, h));
        self
    }

    /// The window keeps this shape (width over height) while it is resized.
    pub fn aspect(mut self, aspect: f32) -> WindowOptions {
        self.limits.aspect = Some(aspect);
        self
    }

    /// The window's place is saved under `name` when it closes, and it opens there again
    /// (on the display it was left on, if that display is still there).
    pub fn remember(mut self, name: impl Into<String>) -> WindowOptions {
        self.remember = Some(name.into());
        self
    }
}

/// A rectangle of the screens' common space, whose origin is at the bottom left of the main
/// screen and whose y goes up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    /// Left edge coordinate.
    pub x: f64,
    /// Bottom edge coordinate.
    pub y: f64,
    /// Width of the area.
    pub w: f64,
    /// Height of the area.
    pub h: f64,
}

impl Area {
    /// Creates an area from origin `(x, y)` and dimensions `(w, h)`.
    pub fn new(x: f64, y: f64, w: f64, h: f64) -> Area {
        Area { x, y, w, h }
    }

    fn is_valid(&self) -> bool {
        self.x.is_finite()
            && self.y.is_finite()
            && self.w.is_finite()
            && self.h.is_finite()
            && self.w >= 0.0
            && self.h >= 0.0
            && (self.x + self.w).is_finite()
            && (self.y + self.h).is_finite()
    }

    fn contains(&self, (x, y): (f64, f64)) -> bool {
        self.is_valid()
            && x.is_finite()
            && y.is_finite()
            && x >= self.x
            && x < self.x + self.w
            && y >= self.y
            && y < self.y + self.h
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
    /// Full bounds of the screen.
    pub frame: Area,
    /// Usable screen bounds excluding menu bar and dock/taskbar.
    pub visible: Area,
}

/// The screen the pointer is on; when it is on none (between two that do not touch), the nearest.
/// `None` when there are no valid screens or the pointer is non-finite.
pub fn screen_under(screens: &[Screen], pointer: (f64, f64)) -> Option<&Screen> {
    if !pointer.0.is_finite() || !pointer.1.is_finite() {
        return None;
    }
    let valid = |s: &&Screen| s.frame.is_valid() && s.visible.is_valid();
    screens
        .iter()
        .filter(valid)
        .find(|s| s.frame.contains(pointer))
        .or_else(|| {
            screens.iter().filter(valid).min_by(|a, b| {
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
    place_anchored(area, size, Anchor::CENTER, fx, fy)
}

/// The bottom left corner of a window of `size` whose `anchor` point is at `(fx, fy)` of `area`,
/// each from 0 to 1 from the left and from the top (a fraction beyond is held to the edge), moved
/// the least that keeps the window inside `area`. A window too big for the area is put at its
/// left and its top. Non-finite fractions/anchors default to `0.5`, negative or non-finite sizes
/// clamp to `0.0`, and malformed areas return a finite fallback origin.
pub fn place_anchored(
    area: Area,
    size: (f64, f64),
    anchor: Anchor,
    fx: f64,
    fy: f64,
) -> (f64, f64) {
    if !area.is_valid() {
        return (
            if area.x.is_finite() { area.x } else { 0.0 },
            if area.y.is_finite() { area.y } else { 0.0 },
        );
    }
    let unit = |v: f64| {
        if v.is_finite() {
            v.clamp(0.0, 1.0)
        } else {
            0.5
        }
    };
    let non_neg = |v: f64| if v.is_finite() { v.max(0.0) } else { 0.0 };
    let (fx, fy) = (unit(fx), unit(fy));
    let (ax, ay) = (unit(f64::from(anchor.x)), unit(f64::from(anchor.y)));
    let (w, h) = (non_neg(size.0), non_neg(size.1));
    // The y of the system goes up: the window's bottom is its height under the anchor's row.
    let x = area.x + fx * area.w - ax * w;
    let y = area.y + (1.0 - fy) * area.h - (1.0 - ay) * h;
    let x = x.min(area.x + area.w - w).max(area.x);
    let y = y.max(area.y).min(area.y + area.h - h);
    (
        if x.is_finite() { x } else { area.x },
        if y.is_finite() { y } else { area.y },
    )
}

/// The system's window of `window`.
#[cfg(target_os = "macos")]
pub(crate) fn ns_window(window: &Window) -> Option<objc2::rc::Retained<objc2::runtime::AnyObject>> {
    imp::ns_window(window)
}

/// Whether some of `window` is on a screen with nothing over it.
#[cfg(target_os = "macos")]
pub(crate) fn is_seen(window: &Window) -> bool {
    /// `NSWindowOcclusionStateVisible`.
    const VISIBLE: usize = 1 << 1;
    ns_window(window).is_some_and(|w| {
        // SAFETY: `occlusionState` is a plain getter of a window, answering an `NSUInteger`; on
        // the main thread, where the window is drawn.
        let state: usize = unsafe { objc2::msg_send![&*w, occlusionState] };
        state & VISIBLE != 0
    })
}

/// Puts `window` in the middle of the main screen.
pub(crate) fn center(window: &Window) {
    imp::center(window);
}

/// Makes a window with `make`, as the kind of window its options ask for.
pub(crate) fn made_as<R>(options: &WindowOptions, make: impl FnOnce() -> R) -> R {
    #[cfg(target_os = "macos")]
    return imp::made_as(options, make);
    #[cfg(not(target_os = "macos"))]
    {
        let _ = options;
        make()
    }
}

/// Where a window is put as it opens: one that is already where it was left (`remembered`) stays
/// there, whatever place its options ask for the first time.
fn opening_place(asked: WindowPlace, remembered: bool) -> WindowPlace {
    if remembered {
        WindowPlace::System
    } else {
        asked
    }
}

/// Sets what the options say about `window`, which is not shown yet, and puts it in its place
/// unless it is where it was left (`remembered`).
pub(crate) fn prepare(window: &Window, options: &WindowOptions, remembered: bool) {
    imp::prepare(window, options, opening_place(options.place, remembered));
    represented_file(window, options.represented_file.as_deref(), options.edited);
}

/// Filters out empty paths so system file-URL builders never resolve `""` to the current working
/// directory.
fn non_empty_path(path: Option<&std::path::Path>) -> Option<&std::path::Path> {
    path.filter(|p| !p.as_os_str().is_empty())
}

/// Updates the title bar's file proxy and edited mark where the system has them.
pub(crate) fn represented_file(window: &Window, path: Option<&std::path::Path>, edited: bool) {
    let path = non_empty_path(path);
    #[cfg(target_os = "macos")]
    if let Some(win) = ns_window(window) {
        use objc2::msg_send;
        use objc2_foundation::{NSString, NSURL};
        let url = path.map(|p| NSURL::fileURLWithPath(&NSString::from_str(&p.to_string_lossy())));
        // SAFETY: the window is on the main thread; both are NSWindow setters.
        unsafe {
            let _: () = msg_send![&*win, setRepresentedURL: url.as_deref()];
            let _: () = msg_send![&*win, setDocumentEdited: edited];
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (window, path, edited);
}

#[cfg(target_os = "macos")]
mod imp {
    use std::cell::Cell;
    use std::ffi::CStr;
    use std::sync::{LazyLock, OnceLock};

    use objc2::declare::ClassBuilder;
    use objc2::rc::{Allocated, Retained};
    use objc2::runtime::{AnyClass, AnyObject, Bool, Imp, Sel};
    use objc2::{msg_send, sel};
    use objc2_foundation::{NSPoint, NSRect};
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use winit::window::Window;

    use super::{Area, Screen, WindowOptions, WindowPlace, place_anchored, screen_under};

    pub(super) fn center(window: &Window) {
        if let Some(win) = super::ns_window(window) {
            // SAFETY: a plain call on the window, on the main thread.
            let _: () = unsafe { msg_send![&*win, center] };
        }
    }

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

    /// A panel that is never the main window, and can take the keys or cannot. `None` when the
    /// system has no such class.
    fn panel_class(
        name: &CStr,
        key: extern "C" fn(*mut AnyObject, Sel) -> Bool,
    ) -> Option<&'static AnyClass> {
        let mut b = ClassBuilder::new(name, AnyClass::get(c"NSPanel")?)?;
        // SAFETY: the functions have the arguments and results their selectors have.
        unsafe {
            b.add_method(sel!(canBecomeKeyWindow), key);
            b.add_method(
                sel!(canBecomeMainWindow),
                no as extern "C" fn(*mut AnyObject, Sel) -> Bool,
            );
        }
        Some(b.register())
    }

    static PANEL: LazyLock<Option<&'static AnyClass>> =
        LazyLock::new(|| panel_class(c"WeftPanel", yes));
    static SIGN: LazyLock<Option<&'static AnyClass>> =
        LazyLock::new(|| panel_class(c"WeftSign", no));

    pub(super) fn ns_window(window: &Window) -> Option<Retained<AnyObject>> {
        let handle = window.window_handle().ok()?;
        let RawWindowHandle::AppKit(h) = handle.as_raw() else {
            return None;
        };
        // SAFETY: the handle's view is the window's content view, which lives as long as the
        // window; `window` is a plain getter.
        unsafe {
            let view: &AnyObject = h.ns_view.cast::<AnyObject>().as_ref();
            msg_send![view, window]
        }
    }

    thread_local! {
        /// The class the next window of winit is made with, in place of winit's own.
        static NEXT: Cell<Option<&'static AnyClass>> = const { Cell::new(None) };
    }

    type Init = unsafe extern "C-unwind" fn(
        *mut AnyObject,
        Sel,
        NSRect,
        usize,
        usize,
        Bool,
    ) -> *mut AnyObject;

    /// What the initializer of `NSWindow` did before `init`.
    static BEFORE: OnceLock<Init> = OnceLock::new();

    /// The initializer of `NSWindow`: what it was, but for the one window of winit that `made_as`
    /// makes a panel. An initializer may give another object than the one it was called on, and
    /// gives a panel here, whose own initializer then comes by with nothing in `NEXT`.
    unsafe extern "C-unwind" fn init(
        this: *mut AnyObject,
        sel: Sel,
        frame: NSRect,
        mask: usize,
        backing: usize,
        defer: Bool,
    ) -> *mut AnyObject {
        // SAFETY: an object that was allocated and not yet set up, which is this function's to
        // use up: it goes to the initializer as it came, or is let go of, as macOS 27 was
        // measured to allow for a window that was never set up. winit's class has no variable of its own, so winit
        // misses none in the panel.
        unsafe {
            let class = (*this).class();
            let bare =
                || class.superclass().map(AnyClass::instance_size) == Some(class.instance_size());
            let panel = (class.name() == c"WinitWindow" && bare())
                .then(|| NEXT.take())
                .flatten();
            if let Some(panel) = panel {
                drop(Retained::from_raw(this));
                let panel: Allocated<AnyObject> = msg_send![panel, alloc];
                let panel: Option<Retained<AnyObject>> = msg_send![
                    panel,
                    initWithContentRect: frame,
                    styleMask: mask | NONACTIVATING_PANEL,
                    backing: backing,
                    defer: defer,
                ];
                return panel.map_or(std::ptr::null_mut(), Retained::into_raw);
            }
            match BEFORE.get() {
                Some(before) => before(this, sel, frame, mask, backing, defer),
                None => unreachable!("set before `init` is in its place"),
            }
        }
    }

    /// Puts `init` in its place, for the first panel. On the main thread, as all of windows is.
    fn watch_init() {
        let sel = sel!(initWithContentRect:styleMask:backing:defer:);
        let Some(method) = AnyClass::get(c"NSWindow").and_then(|c| c.instance_method(sel)) else {
            return;
        };
        if BEFORE.get().is_some() {
            return;
        }
        // SAFETY: both functions have the arguments and the result of the initializer.
        unsafe {
            let before = std::mem::transmute::<Imp, Init>(method.implementation());
            if BEFORE.set(before).is_ok() {
                method.set_implementation(std::mem::transmute::<Init, Imp>(init));
            }
        }
    }

    /// A window that does not activate the application has to be a panel, and winit makes none.
    /// It is one from the start. winit and AppKit observe a window from when it is made, and an
    /// observer that leaves a window whose class was changed since raises an exception, which
    /// ends the program when the window closes. And the window server is told only as a panel is
    /// made that a click leaves the application as it is, not when the style is added later.
    pub(super) fn made_as<R>(options: &WindowOptions, make: impl FnOnce() -> R) -> R {
        if options.activating {
            return make();
        }
        watch_init();
        NEXT.set(if options.takes_keys { *PANEL } else { *SIGN });
        let made = make();
        NEXT.set(None);
        made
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
        let p = objc2_app_kit::NSEvent::mouseLocation();
        (p.x, p.y)
    }

    /// Moves `win` so that its `anchor` is at `(x, y)` of the usable area of the screen the
    /// pointer is on.
    ///
    /// # Safety
    /// `win` is a window, and this runs on the main thread.
    unsafe fn place_on_pointer_screen(win: &AnyObject, anchor: super::Anchor, x: f32, y: f32) {
        let screens = screens();
        let Some(screen) = screen_under(&screens, pointer()) else {
            return;
        };
        // SAFETY: plain getter and setter of the window (see the caller).
        unsafe {
            let frame: NSRect = msg_send![win, frame];
            let (ox, oy) = place_anchored(
                screen.visible,
                (frame.size.width, frame.size.height),
                anchor,
                f64::from(x),
                f64::from(y),
            );
            let _: () = msg_send![win, setFrameOrigin: NSPoint::new(ox, oy)];
        }
    }

    pub(super) fn prepare(window: &Window, options: &WindowOptions, place: WindowPlace) {
        let Some(win) = ns_window(window) else {
            return;
        };
        // SAFETY: plain getters and setters of the window, on the main thread.
        unsafe {
            let panel: bool = msg_send![&*win, isKindOfClass: objc2::class!(NSPanel)];
            if panel {
                let _: () = msg_send![&*win, setBecomesKeyOnlyIfNeeded: Bool::NO];
                // A panel goes away with its application unless told to stay, as a window does.
                let _: () = msg_send![&*win, setHidesOnDeactivate: Bool::NO];
            }
            if options.level != super::WindowLevel::Normal {
                let _: () = msg_send![&*win, setLevel: options.level.raw()];
                // A raised window shows on every space and above a full screen window.
                let behaviour: usize = msg_send![&*win, collectionBehavior];
                let _: () = msg_send![
                    &*win,
                    setCollectionBehavior: behaviour | CAN_JOIN_ALL_SPACES | FULL_SCREEN_AUXILIARY
                ];
            }
            if options.borderless {
                let _: () = msg_send![&*win, setHasShadow: Bool::YES];
            }
            match place {
                WindowPlace::System => {}
                WindowPlace::Center => {
                    let _: () = msg_send![&*win, center];
                }
                WindowPlace::PointerScreen { x, y } => {
                    place_on_pointer_screen(&win, super::Anchor::CENTER, x, y);
                }
                WindowPlace::PointerScreenAnchored { anchor, x, y } => {
                    place_on_pointer_screen(&win, anchor, x, y);
                }
            }
        }
    }
}

/// A page's window is its canvas: it has no level, border or place of its own.
#[cfg(target_family = "wasm")]
mod imp {
    use winit::window::Window;

    use super::{WindowOptions, WindowPlace};

    pub(super) fn center(_: &Window) {}

    pub(super) fn prepare(_: &Window, _: &WindowOptions, _: WindowPlace) {}
}

#[cfg(not(any(target_os = "macos", target_family = "wasm")))]
mod imp {
    use winit::window::{Window, WindowLevel as Level};

    use super::{WindowLevel, WindowOptions, WindowPlace};
    use crate::host::screens;

    pub(super) fn center(window: &Window) {
        screens::place(window, WindowPlace::Center);
    }

    /// A raised window is one the window manager keeps above the others. The levels above
    /// Normal are not told apart: windows have two, the usual and the raised.
    pub(super) fn prepare(window: &Window, options: &WindowOptions, place: WindowPlace) {
        if options.level != WindowLevel::Normal {
            window.set_window_level(Level::AlwaysOnTop);
        }
        screens::place(window, place);
    }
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
        assert!(!o.borderless && o.activating && o.takes_keys && o.resizable);
        assert_eq!(o.place, WindowPlace::System);
        assert_eq!(o.title_bar, TitleBar::Standard);
        assert!(o.material.is_none() && o.remember.is_none() && o.traffic_lights.is_none());
        assert_eq!(o.limits, Limits::default());
    }

    #[test]
    fn the_chrome_is_set_by_chaining() {
        let o = WindowOptions::default()
            .material(Material::Sidebar)
            .full_size_content()
            .traffic_lights(14.0, 18.0)
            .centered()
            .min_size(400.0, 300.0)
            .max_size(1200.0, 900.0)
            .aspect(1.5)
            .remember("main");
        assert_eq!(o.material, Some(Material::Sidebar));
        assert!(o.title_bar.is_full_size());
        assert_eq!(o.traffic_lights, Some((14.0, 18.0)));
        assert_eq!(o.place, WindowPlace::Center);
        assert_eq!(o.limits.min, Some(weft_base::Size::new(400.0, 300.0)));
        assert_eq!(o.limits.max, Some(weft_base::Size::new(1200.0, 900.0)));
        assert_eq!(o.limits.aspect, Some(1.5));
        assert_eq!(o.remember.as_deref(), Some("main"));
    }

    #[test]
    fn a_remembered_place_wins_over_the_one_asked_for() {
        let o = WindowOptions::default().centered().remember("main");
        // The first time there is nothing to remember.
        assert_eq!(opening_place(o.place, false), WindowPlace::Center);
        assert_eq!(opening_place(o.place, true), WindowPlace::System);
        let by_pointer = WindowPlace::PointerScreen { x: 0.5, y: 0.3 };
        assert_eq!(opening_place(by_pointer, false), by_pointer);
        assert_eq!(opening_place(by_pointer, true), WindowPlace::System);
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

    #[test]
    fn a_window_is_put_by_an_anchor_point_and_a_fraction_of_the_visible_frame() {
        // The visible frame of a screen with a menu bar: 25 px less at the top.
        let sc = screen(0.0, 0.0, 1440.0, 900.0, 25.0);
        let size = (600.0, 80.0);
        // The top edge a sixth of the way down the visible frame, in the middle of its width.
        let (x, y) = place_anchored(sc.visible, size, Anchor::TOP, 0.5, 1.0 / 6.0);
        assert_eq!(x, 420.0);
        // 875 high; the top edge is 875 / 6 below its top, the bottom a window's height under.
        let top = sc.visible.y + sc.visible.h - 875.0 / 6.0;
        assert!((y + size.1 - top).abs() < 1e-9, "{y}");
        // The anchor is what stays at the fraction, whatever the size.
        for size in [(300.0, 40.0), (900.0, 200.0)] {
            let (x, y) = place_anchored(sc.visible, size, Anchor::TOP, 0.5, 0.25);
            assert!((x + size.0 / 2.0 - 720.0).abs() < 1e-9);
            assert!((y + size.1 - (sc.visible.h - 875.0 / 4.0)).abs() < 1e-9);
        }
        // The centre anchor is `place_in`.
        for (fx, fy) in [(0.5, 0.5), (0.3, 0.7), (0.0, 1.0)] {
            assert_eq!(
                place_anchored(sc.visible, size, Anchor::CENTER, fx, fy),
                place_in(sc.visible, size, fx, fy)
            );
        }
        // A corner anchor puts that corner on the point.
        let area = Area::new(0.0, 0.0, 1000.0, 800.0);
        let (x, y) = place_anchored(area, (200.0, 100.0), Anchor::TOP_RIGHT, 0.75, 0.5);
        assert_eq!((x + 200.0, y + 100.0), (750.0, 400.0));
        let (x, y) = place_anchored(area, (200.0, 100.0), Anchor::BOTTOM_LEFT, 0.25, 0.5);
        assert_eq!((x, y), (250.0, 400.0));
        let (x, y) = place_anchored(area, (200.0, 100.0), Anchor::new(0.25, 0.75), 0.5, 0.5);
        assert_eq!((x + 50.0, y + 25.0), (500.0, 400.0));
    }

    #[test]
    fn an_anchored_window_is_on_the_screen_the_pointer_is_on_and_kept_inside() {
        // Two screens: the second is to the right and lower, and has a Dock at its bottom.
        let screens = [
            screen(0.0, 0.0, 1440.0, 900.0, 25.0),
            Screen {
                frame: Area::new(1440.0, -180.0, 1920.0, 1080.0),
                visible: Area::new(1440.0, -100.0, 1920.0, 955.0),
            },
        ];
        let size = (800.0, 100.0);
        let on = |pointer| {
            let s = screen_under(&screens, pointer).expect("a screen");
            place_anchored(s.visible, size, Anchor::TOP, 0.5, 1.0 / 6.0)
        };
        let (x0, y0) = on((200.0, 400.0));
        assert_eq!(x0, 320.0);
        assert!((y0 + 100.0 - (875.0 - 875.0 / 6.0)).abs() < 1e-9, "{y0}");
        let (x1, y1) = on((2000.0, 0.0));
        assert_eq!(x1, 1440.0 + 560.0);
        assert!((y1 + 100.0 - (855.0 - 955.0 / 6.0)).abs() < 1e-9, "{y1}");
        // A fraction beyond the edges is held to them, and a window that does not fit is put at
        // the left and the top.
        let area = screens[0].visible;
        let (x, y) = place_anchored(area, size, Anchor::TOP_LEFT, -2.0, -2.0);
        assert_eq!((x, y), (0.0, 875.0 - 100.0));
        let (x, y) = place_anchored(area, (2000.0, 1000.0), Anchor::TOP, 0.5, 0.2);
        assert_eq!((x, y), (0.0, 875.0 - 1000.0));
    }

    #[test]
    fn place_anchored_sanitizes_non_finite_and_negative_inputs() {
        let area = Area::new(0.0, 0.0, 1000.0, 800.0);
        // Non-finite fx/fy/anchor fall back to 0.5 (centered).
        assert_eq!(
            place_anchored(
                area,
                (400.0, 200.0),
                Anchor::new(f32::NAN, f32::INFINITY),
                f64::NAN,
                f64::NEG_INFINITY,
            ),
            (300.0, 300.0)
        );
        // Negative or non-finite window sizes clamp to 0.0.
        assert_eq!(
            place_anchored(area, (-50.0, f64::NAN), Anchor::CENTER, 0.5, 0.5),
            (500.0, 400.0)
        );
        assert_eq!(
            place_anchored(area, (f64::INFINITY, -1.0), Anchor::TOP_LEFT, 0.0, 0.0),
            (0.0, 800.0)
        );
        // Non-finite or negative area dimensions return a finite fallback.
        for bad_area in [
            Area::new(f64::NAN, 0.0, 1000.0, 800.0),
            Area::new(10.0, 20.0, f64::INFINITY, 800.0),
            Area::new(10.0, 20.0, -100.0, 800.0),
            Area::new(1e308, 0.0, 1e308, 800.0),
        ] {
            let (x, y) = place_anchored(bad_area, (400.0, 200.0), Anchor::CENTER, 0.5, 0.5);
            assert!(x.is_finite() && y.is_finite(), "got ({x}, {y})");
        }
    }

    #[test]
    fn screen_under_rejects_non_finite_pointer_and_skips_malformed_screens() {
        let valid = screen(100.0, 0.0, 1440.0, 900.0, 25.0);
        let malformed = [
            Screen {
                frame: Area::new(f64::NAN, 0.0, 100.0, 100.0),
                visible: Area::new(0.0, 0.0, 100.0, 100.0),
            },
            Screen {
                frame: Area::new(0.0, 0.0, -100.0, 100.0),
                visible: Area::new(0.0, 0.0, 100.0, 100.0),
            },
            Screen {
                frame: Area::new(0.0, 0.0, 100.0, 100.0),
                visible: Area::new(0.0, 0.0, 100.0, f64::INFINITY),
            },
        ];
        // Non-finite pointer always yields None.
        assert_eq!(screen_under(&[valid], (f64::NAN, 10.0)), None);
        assert_eq!(screen_under(&[valid], (10.0, f64::INFINITY)), None);
        assert_eq!(screen_under(&[valid], (f64::NEG_INFINITY, 10.0)), None);
        // Only malformed screens yields None.
        assert_eq!(screen_under(&malformed, (10.0, 10.0)), None);
        // Mixed list skips malformed screens and picks the valid one.
        let mixed = [malformed[0], malformed[1], malformed[2], valid];
        assert_eq!(screen_under(&mixed, (10.0, 10.0)), Some(&valid));
    }

    #[test]
    fn empty_represented_file_path_is_ignored() {
        assert_eq!(non_empty_path(None), None);
        assert_eq!(non_empty_path(Some(std::path::Path::new(""))), None);
        let p = std::path::Path::new("/tmp/doc.txt");
        assert_eq!(non_empty_path(Some(p)), Some(p));
    }
}
