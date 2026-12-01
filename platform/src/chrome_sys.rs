//! The parts of the window's chrome that speak to the system's window: where the traffic lights
//! are, the room they take, the shape a window keeps, and the translucent surfaces under the
//! regions of a scene.
//!
//! Only macOS draws a title bar under the content and has translucent materials; elsewhere
//! every call here leaves the window as the window library made it and says so in its result.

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

/// Whether the person turned on "Reduce transparency" in the system's accessibility settings.
pub(crate) fn reduce_transparency() -> bool {
    imp::reduce_transparency()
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
    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, AnyObject, Bool};
    use objc2::{msg_send, msg_send_id};
    use objc2_app_kit::NSWorkspace;
    use objc2_foundation::{NSPoint, NSRect, NSSize};
    use winit::window::Window;

    use crate::chrome::{Inset, Material, MaterialRegion};
    use crate::panel::{WindowOptions, ns_window};

    /// `NSWindowCloseButton`, `NSWindowMiniaturizeButton`, `NSWindowZoomButton`.
    const BUTTONS: [isize; 3] = [0, 1, 2];

    fn buttons(win: &AnyObject) -> Option<[Retained<AnyObject>; 3]> {
        let get = |kind: isize| -> Option<Retained<AnyObject>> {
            // SAFETY: a plain getter of the window.
            unsafe { msg_send_id![win, standardWindowButton: kind] }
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
            let Some(bar): Option<Retained<AnyObject>> = msg_send_id![&*close, superview] else {
                return;
            };
            let Some(container): Option<Retained<AnyObject>> = msg_send_id![&*bar, superview]
            else {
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
            let bar: Option<Retained<AnyObject>> = msg_send_id![&*close, superview];
            let container: Option<Retained<AnyObject>> =
                bar.and_then(|b| msg_send_id![&*b, superview]);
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
        AnyClass::get("NSVisualEffectView").is_some()
    }

    pub(super) fn reduce_transparency() -> bool {
        // SAFETY: a plain property read of the shared workspace.
        unsafe { NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceTransparency() }
    }

    fn material_code(material: Material) -> isize {
        match material {
            // NSVisualEffectMaterialSidebar, ...ContentBackground, ...Popover.
            Material::Sidebar => 7,
            Material::Content => 18,
            Material::Popover => 6,
        }
    }

    /// The effect views of a window, kept to be moved and shown again.
    #[derive(Default)]
    pub(super) struct Views {
        views: Vec<Retained<AnyObject>>,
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
            let Some(class) = AnyClass::get("NSVisualEffectView") else {
                return false;
            };
            if regions.is_empty() && self.views.is_empty() {
                return false;
            }
            // SAFETY: plain getters and setters of the window, its views and the effect views
            // this module made, on the main thread. The effect views are siblings of the
            // content view, below it: the content view is layer-hosting, and takes no subviews.
            unsafe {
                let content: Option<Retained<AnyObject>> = msg_send_id![&*win, contentView];
                let Some(content) = content else {
                    return false;
                };
                let parent: Option<Retained<AnyObject>> = msg_send_id![&*content, superview];
                let Some(parent) = parent else {
                    return false;
                };
                if !regions.is_empty() && !self.transparent {
                    self.transparent = true;
                    let _: () = msg_send![&*win, setOpaque: Bool::NO];
                    let clear: Retained<AnyObject> =
                        msg_send_id![objc2::class!(NSColor), clearColor];
                    let _: () = msg_send![&*win, setBackgroundColor: &*clear];
                }
                let bounds: NSRect = msg_send![&*content, frame];
                for (i, region) in regions.iter().enumerate() {
                    if self.views.len() <= i {
                        let view: Retained<AnyObject> = msg_send_id![
                            msg_send_id![class, alloc],
                            initWithFrame: bounds
                        ];
                        // `NSVisualEffectBlendingModeBehindWindow`, and the active state follows
                        // the window's.
                        let _: () = msg_send![&*view, setBlendingMode: 0isize];
                        let _: () = msg_send![&*view, setState: 0isize];
                        // `NSWindowBelow` the content view.
                        let _: () = msg_send![
                            &*parent,
                            addSubview: &*view,
                            positioned: -1isize,
                            relativeTo: &*content
                        ];
                        self.views.push(view);
                    }
                    let view = &self.views[i];
                    let r = region.rect;
                    let frame = NSRect::new(
                        NSPoint::new(
                            bounds.origin.x + f64::from(r.x),
                            bounds.origin.y + bounds.size.height - f64::from(r.y + r.h),
                        ),
                        NSSize::new(f64::from(r.w), f64::from(r.h)),
                    );
                    let _: () = msg_send![&**view, setMaterial: material_code(region.material)];
                    let _: () = msg_send![&**view, setFrame: frame];
                    let _: () = msg_send![&**view, setHidden: Bool::new(reduced)];
                }
                for view in self.views.iter().skip(regions.len()) {
                    let _: () = msg_send![&**view, setHidden: Bool::YES];
                }
            }
            self.transparent
        }
    }
}

#[cfg(not(target_os = "macos"))]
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

    pub(super) fn reduce_transparency() -> bool {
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
