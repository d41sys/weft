//! The parts of the window's chrome that speak to the system's window: where the traffic lights
//! are, the room they take, the shape a window keeps, and the translucent surfaces under the
//! regions of a scene.
//!
//! Only macOS draws a title bar under the content; macOS (`NSVisualEffectView` /
//! `NSGlassEffectView`) and Windows 11 (`DWMWA_SYSTEMBACKDROP_TYPE` Mica / Acrylic / Mica Alt)
//! provide translucent window materials, while other platforms paint opaque fallbacks.

use winit::window::Window;

use crate::chrome::{Inset, MaterialRegion};
use crate::panel::WindowOptions;

/// Moves the window's three buttons so that the first is at `at` (logical px from the window's
/// top left) when the options ask for it, and gives the title bar the height that leaves. Done
/// again whenever the system lays the title bar out (a resize, leaving full screen).
pub(crate) fn place_buttons(window: &Window, options: &WindowOptions) {
    imp::place_buttons(window, options);
}

/// The room the window's buttons take over a full-size content.
pub(crate) fn inset(window: &Window, options: &WindowOptions) -> Inset {
    imp::inset(window, options)
}

/// Makes the window keep `aspect` (width over height) while it is resized, or not. False when
/// the system has no way and the host keeps the shape itself.
pub(crate) fn set_aspect(window: &Window, aspect: Option<f32>) -> bool {
    imp::set_aspect(window, aspect)
}

/// Whether the system has translucent materials to put under a region.
pub(crate) fn materials_supported() -> bool {
    imp::materials_supported()
}

/// The translucent surfaces of one window.
#[derive(Default)]
pub(crate) struct Materials {
    inner: imp::Views,
}

impl Materials {
    /// Puts a material under each region, and takes away what is not under one; with `reduced`
    /// they are hidden, and the scene fills the regions itself. True when the window needs a
    /// transparent surface for them to show through.
    pub(crate) fn apply(
        &mut self,
        window: &Window,
        regions: &[MaterialRegion],
        reduced: bool,
    ) -> bool {
        self.inner.apply(window, regions, reduced)
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use objc2::msg_send;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, AnyObject, Bool};
    use objc2_foundation::{NSPoint, NSRect, NSSize};
    use winit::window::Window;

    use crate::chrome::{Inset, Material, MaterialRegion};
    use crate::panel::{WindowOptions, ns_window};

    /// `NSWindowCloseButton`, `NSWindowMiniaturizeButton`, `NSWindowZoomButton`.
    const BUTTONS: [isize; 3] = [0, 1, 2];

    fn buttons(win: &AnyObject) -> Option<[Retained<AnyObject>; 3]> {
        let get = |kind: isize| -> Option<Retained<AnyObject>> {
            // SAFETY: a plain getter of the window.
            unsafe { msg_send![win, standardWindowButton: kind] }
        };
        Some([get(BUTTONS[0])?, get(BUTTONS[1])?, get(BUTTONS[2])?])
    }

    pub(super) fn place_buttons(window: &Window, options: &WindowOptions) {
        let Some((x, y)) = options.traffic_lights else {
            return;
        };
        let Some(win) = ns_window(window) else {
            return;
        };
        let Some([close, mini, zoom]) = buttons(&win) else {
            return;
        };
        // SAFETY: plain getters and setters of the window's title bar views, on the main thread.
        unsafe {
            let frame_of = |v: &AnyObject| -> NSRect { msg_send![v, frame] };
            let (close_frame, mini_frame) = (frame_of(&close), frame_of(&mini));
            let spacing = mini_frame.origin.x - close_frame.origin.x;
            let height = close_frame.size.height;
            // The title bar's own view holds the buttons, in a container the window sizes.
            let Some(bar): Option<Retained<AnyObject>> = msg_send![&*close, superview] else {
                return;
            };
            let Some(container): Option<Retained<AnyObject>> = msg_send![&*bar, superview] else {
                return;
            };
            let window_frame: NSRect = msg_send![&*win, frame];
            let bar_height = height + f64::from(y);
            let mut container_frame = frame_of(&container);
            container_frame.size.height = bar_height;
            container_frame.origin.y = window_frame.size.height - bar_height;
            let _: () = msg_send![&*container, setFrame: container_frame];
            for (i, button) in [&close, &mini, &zoom].into_iter().enumerate() {
                let mut origin = frame_of(button).origin;
                origin.x = f64::from(x) + spacing * i as f64;
                let _: () = msg_send![&**button, setFrameOrigin: origin];
            }
        }
    }

    pub(super) fn inset(window: &Window, options: &WindowOptions) -> Inset {
        let default = crate::chrome::DEFAULT_INSET;
        if !options.title_bar.is_full_size() {
            return Inset::default();
        }
        let Some(win) = ns_window(window) else {
            return default;
        };
        let Some([close, _, zoom]) = buttons(&win) else {
            return default;
        };
        // SAFETY: plain getters of the title bar views.
        unsafe {
            let zoom_frame: NSRect = msg_send![&*zoom, frame];
            let close_frame: NSRect = msg_send![&*close, frame];
            let bar: Option<Retained<AnyObject>> = msg_send![&*close, superview];
            let container: Option<Retained<AnyObject>> =
                bar.and_then(|b| msg_send![&*b, superview]);
            let height = container.map_or(default.height, |c| {
                let frame: NSRect = msg_send![&*c, frame];
                frame.size.height as f32
            });
            Inset {
                leading: (zoom_frame.origin.x + zoom_frame.size.width) as f32
                    + close_frame.origin.x.min(8.0) as f32,
                trailing: 0.0,
                height: height.max(1.0),
            }
        }
    }

    pub(super) fn set_aspect(window: &Window, aspect: Option<f32>) -> bool {
        let Some(win) = ns_window(window) else {
            return false;
        };
        // SAFETY: plain setters of the window. A size of zero by zero takes the shape away.
        unsafe {
            match aspect.filter(|a| *a > 0.0) {
                Some(a) => {
                    let _: () =
                        msg_send![&*win, setContentAspectRatio: NSSize::new(f64::from(a), 1.0)];
                }
                None => {
                    let _: () = msg_send![&*win, setContentResizeIncrements: NSSize::new(1.0, 1.0)];
                }
            }
        }
        true
    }

    pub(super) fn materials_supported() -> bool {
        AnyClass::get(c"NSVisualEffectView").is_some()
            || AnyClass::get(c"NSGlassEffectView").is_some()
    }

    /// Whether the host macOS version exposes AppKit's `NSGlassEffectView` (macOS 26+ Liquid Glass).
    #[cfg_attr(not(test), allow(dead_code))]
    pub(super) fn glass_supported() -> bool {
        AnyClass::get(c"NSGlassEffectView").is_some()
    }

    fn material_code(material: Material) -> isize {
        match material {
            // NSVisualEffectMaterialSidebar, ...ContentBackground, ...Popover.
            Material::Sidebar => 7,
            Material::Content => 18,
            // `Material::Glass` uses `NSGlassEffectView` on macOS 26+ and falls back to Popover
            // on earlier macOS versions.
            Material::Popover | Material::Glass => 6,
        }
    }

    struct EffectView {
        view: Retained<AnyObject>,
        is_glass: bool,
    }

    /// The effect views of a window, kept to be moved and shown again.
    #[derive(Default)]
    pub(super) struct Views {
        views: Vec<EffectView>,
        transparent: bool,
    }

    impl Views {
        pub(super) fn apply(
            &mut self,
            window: &Window,
            regions: &[MaterialRegion],
            reduced: bool,
        ) -> bool {
            let Some(win) = ns_window(window) else {
                return false;
            };
            let visual_class = AnyClass::get(c"NSVisualEffectView");
            let glass_class = AnyClass::get(c"NSGlassEffectView");
            if visual_class.is_none() && glass_class.is_none() {
                return false;
            }
            if regions.is_empty() && self.views.is_empty() {
                return false;
            }
            // SAFETY: plain getters and setters of the window, its views and the effect views
            // this module made, on the main thread. The effect views are siblings of the
            // content view, below it: the content view is layer-hosting, and takes no subviews.
            unsafe {
                let content: Option<Retained<AnyObject>> = msg_send![&*win, contentView];
                let Some(content) = content else {
                    return false;
                };
                let parent: Option<Retained<AnyObject>> = msg_send![&*content, superview];
                let Some(parent) = parent else {
                    return false;
                };
                if !regions.is_empty() && !self.transparent {
                    self.transparent = true;
                    let _: () = msg_send![&*win, setOpaque: Bool::NO];
                    let clear: Retained<AnyObject> = msg_send![objc2::class!(NSColor), clearColor];
                    let _: () = msg_send![&*win, setBackgroundColor: &*clear];
                }
                let bounds: NSRect = msg_send![&*content, frame];
                let make_view = |want_glass: bool| -> Option<EffectView> {
                    let (class, is_glass) = if want_glass {
                        if let Some(gc) = glass_class {
                            (gc, true)
                        } else {
                            (visual_class?, false)
                        }
                    } else if let Some(vc) = visual_class {
                        (vc, false)
                    } else {
                        (glass_class?, true)
                    };
                    let view: Retained<AnyObject> = msg_send![
                        msg_send![class, alloc],
                        initWithFrame: bounds
                    ];
                    if !is_glass {
                        // `NSVisualEffectBlendingModeBehindWindow`, and the active state follows
                        // the window's.
                        let _: () = msg_send![&*view, setBlendingMode: 0isize];
                        let _: () = msg_send![&*view, setState: 0isize];
                    }
                    // `NSWindowBelow` the content view.
                    let _: () = msg_send![
                        &*parent,
                        addSubview: &*view,
                        positioned: -1isize,
                        relativeTo: &*content
                    ];
                    Some(EffectView { view, is_glass })
                };

                for (i, region) in regions.iter().enumerate() {
                    let want_glass = region.material == Material::Glass && glass_class.is_some();
                    if self.views.len() <= i {
                        let Some(entry) = make_view(want_glass) else {
                            continue;
                        };
                        self.views.push(entry);
                    } else if self.views[i].is_glass != want_glass {
                        let _: () = msg_send![&*self.views[i].view, removeFromSuperview];
                        if let Some(entry) = make_view(want_glass) {
                            self.views[i] = entry;
                        }
                    }
                    let entry = &self.views[i];
                    let r = region.rect;
                    let frame = NSRect::new(
                        NSPoint::new(
                            bounds.origin.x + f64::from(r.x),
                            bounds.origin.y + bounds.size.height - f64::from(r.y + r.h),
                        ),
                        NSSize::new(f64::from(r.w), f64::from(r.h)),
                    );
                    if !entry.is_glass {
                        let _: () =
                            msg_send![&*entry.view, setMaterial: material_code(region.material)];
                    }
                    let _: () = msg_send![&*entry.view, setFrame: frame];
                    let _: () = msg_send![&*entry.view, setHidden: Bool::new(reduced)];
                }
                for entry in self.views.iter().skip(regions.len()) {
                    let _: () = msg_send![&*entry.view, setHidden: Bool::YES];
                }
            }
            self.transparent
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn macos_supports_visual_effect_and_maps_glass_fallback() {
            assert!(materials_supported());
            assert_eq!(material_code(Material::Sidebar), 7);
            assert_eq!(material_code(Material::Content), 18);
            assert_eq!(material_code(Material::Popover), 6);
            assert_eq!(material_code(Material::Glass), 6);
            // Probe `NSGlassEffectView` runtime class lookup without crashing on any macOS version.
            let _ = glass_supported();
        }
    }
}

#[cfg(target_os = "windows")]
mod imp {
    use std::ffi::c_void;
    use std::sync::OnceLock;

    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryA};
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use winit::window::Window;

    use crate::chrome::{Inset, Material, MaterialRegion};
    use crate::panel::WindowOptions;

    /// `DWMWA_SYSTEMBACKDROP_TYPE` (Windows 11 22H2+).
    const DWMWA_SYSTEMBACKDROP_TYPE: u32 = 38;
    const DWMSBT_NONE: i32 = 1;
    const DWMSBT_MAINWINDOW: i32 = 2;
    const DWMSBT_TRANSIENTWINDOW: i32 = 3;
    const DWMSBT_TABBEDWINDOW: i32 = 4;

    type DwmSetWindowAttributeFn = unsafe extern "system" fn(HWND, u32, *const c_void, u32) -> i32;

    fn dwm_set_window_attribute() -> Option<DwmSetWindowAttributeFn> {
        static FN: OnceLock<Option<DwmSetWindowAttributeFn>> = OnceLock::new();
        *FN.get_or_init(|| {
            // SAFETY: Loading `dwmapi.dll` and resolving `DwmSetWindowAttribute` with its
            // documented Win32 ABI (`HRESULT (HWND, DWORD, LPCVOID, DWORD)`).
            unsafe {
                let module = LoadLibraryA(c"dwmapi.dll".as_ptr().cast());
                if module.is_null() {
                    return None;
                }
                let proc = GetProcAddress(module, c"DwmSetWindowAttribute".as_ptr().cast())?;
                Some(std::mem::transmute::<
                    unsafe extern "system" fn() -> isize,
                    DwmSetWindowAttributeFn,
                >(proc))
            }
        })
    }

    fn backdrop_code(material: Material) -> i32 {
        match material {
            Material::Content => DWMSBT_MAINWINDOW,
            Material::Popover => DWMSBT_TRANSIENTWINDOW,
            Material::Sidebar | Material::Glass => DWMSBT_TABBEDWINDOW,
        }
    }

    pub(super) fn place_buttons(_: &Window, _: &WindowOptions) {}

    pub(super) fn inset(_: &Window, _: &WindowOptions) -> Inset {
        Inset::default()
    }

    pub(super) fn set_aspect(_: &Window, _: Option<f32>) -> bool {
        false
    }

    pub(super) fn materials_supported() -> bool {
        dwm_set_window_attribute().is_some()
    }

    #[derive(Default)]
    pub(super) struct Views {
        applied: Option<i32>,
    }

    impl Views {
        pub(super) fn apply(
            &mut self,
            window: &Window,
            regions: &[MaterialRegion],
            reduced: bool,
        ) -> bool {
            let Some(set_attr) = dwm_set_window_attribute() else {
                return false;
            };
            let hwnd = match window.window_handle().ok().map(|h| h.as_raw()) {
                Some(RawWindowHandle::Win32(h)) => h.hwnd.get() as HWND,
                _ => return false,
            };
            let want = if reduced || regions.is_empty() {
                DWMSBT_NONE
            } else {
                backdrop_code(regions[0].material)
            };
            if self.applied == Some(want) {
                return want != DWMSBT_NONE;
            }
            // SAFETY: `hwnd` is a valid live Win32 window handle from `winit`, and `&want`
            // points to a 4-byte `i32` matching `DWMWA_SYSTEMBACKDROP_TYPE`.
            let hr = unsafe {
                set_attr(
                    hwnd,
                    DWMWA_SYSTEMBACKDROP_TYPE,
                    std::ptr::from_ref(&want).cast(),
                    std::mem::size_of::<i32>() as u32,
                )
            };
            if hr >= 0 {
                self.applied = Some(want);
                want != DWMSBT_NONE
            } else {
                false
            }
        }
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod imp {
    use winit::window::Window;

    use crate::chrome::{Inset, MaterialRegion};
    use crate::panel::WindowOptions;

    pub(super) fn place_buttons(_: &Window, _: &WindowOptions) {}

    pub(super) fn inset(_: &Window, _: &WindowOptions) -> Inset {
        Inset::default()
    }

    pub(super) fn set_aspect(_: &Window, _: Option<f32>) -> bool {
        false
    }

    pub(super) fn materials_supported() -> bool {
        false
    }

    #[derive(Default)]
    pub(super) struct Views;

    impl Views {
        pub(super) fn apply(&mut self, _: &Window, _: &[MaterialRegion], _: bool) -> bool {
            false
        }
    }
}
