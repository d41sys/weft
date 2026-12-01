//! The screens and where the pointer is, in physical px with y down (as winit says them).

use winit::dpi::PhysicalPosition;
use winit::window::Window;

use crate::panel::{Anchor, Area, Screen, WindowPlace, place_anchored, screen_under};

/// Where the pointer is on the screens (physical px), when the system says: Windows does,
/// Wayland and X11 tell a window only about the pointer over it.
pub(crate) fn pointer() -> Option<(f64, f64)> {
    imp::pointer()
}

/// Where the pointer is in `window`, in logical px from its top left.
pub(crate) fn pointer_in(window: &Window) -> Option<weft_base::Point> {
    imp::pointer_in(window)
}

/// The screens as the placement arithmetic wants them: y up, so a physical y is negated.
fn screens_of(window: &Window) -> Vec<Screen> {
    window
        .available_monitors()
        .map(|m| {
            let (p, s) = (m.position(), m.size());
            let area = Area::new(
                f64::from(p.x),
                -(f64::from(p.y) + f64::from(s.height)),
                f64::from(s.width),
                f64::from(s.height),
            );
            Screen {
                frame: area,
                visible: area,
            }
        })
        .collect()
}

/// Moves `window` where `place` says. Systems that do not let a program place its windows
/// (Wayland) leave it where the compositor put it.
pub(crate) fn place(window: &Window, place: WindowPlace) {
    let (anchor, x, y, on_pointer) = match place {
        WindowPlace::System => return,
        WindowPlace::Center => (Anchor::CENTER, 0.5, 0.5, false),
        WindowPlace::PointerScreen { x, y } => (Anchor::CENTER, x, y, true),
        WindowPlace::PointerScreenAnchored { anchor, x, y } => (anchor, x, y, true),
    };
    let screens = screens_of(window);
    let area = if on_pointer {
        pointer().and_then(|(px, py)| screen_under(&screens, (px, -py)).copied())
    } else {
        None
    }
    .or_else(|| {
        let main = window
            .primary_monitor()
            .or_else(|| window.current_monitor())?;
        let p = main.position();
        let s = main.size();
        screens
            .iter()
            .find(|sc| {
                sc.frame.x == f64::from(p.x)
                    && sc.frame.w == f64::from(s.width)
                    && sc.frame.h == f64::from(s.height)
            })
            .copied()
    })
    .or_else(|| screens.first().copied());
    let Some(area) = area else {
        return;
    };
    let size = window.outer_size();
    let (ox, oy) = place_anchored(
        area.visible,
        (f64::from(size.width), f64::from(size.height)),
        anchor,
        f64::from(x),
        f64::from(y),
    );
    // Back to y down: the bottom edge's y is `-oy`, the top edge is a height above it.
    window.set_outer_position(PhysicalPosition::new(ox, -oy - f64::from(size.height)));
}

#[cfg(target_os = "windows")]
mod imp {
    use weft_base::Point;
    use windows_sys::Win32::Foundation::{HWND, POINT};
    use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use winit::window::Window;

    fn cursor() -> Option<POINT> {
        let mut p = POINT { x: 0, y: 0 };
        // SAFETY: the call writes a POINT through the pointer, which is to a live one.
        (unsafe { GetCursorPos(&mut p) } != 0).then_some(p)
    }

    pub(super) fn pointer() -> Option<(f64, f64)> {
        cursor().map(|p| (f64::from(p.x), f64::from(p.y)))
    }

    pub(super) fn pointer_in(window: &Window) -> Option<Point> {
        let RawWindowHandle::Win32(h) = window.window_handle().ok()?.as_raw() else {
            return None;
        };
        let mut p = cursor()?;
        // SAFETY: `hwnd` is the window's own, alive as long as `window` is; the call rewrites
        // the point it is given.
        if unsafe { ScreenToClient(h.hwnd.get() as HWND, &mut p) } == 0 {
            return None;
        }
        let scale = window.scale_factor() as f32;
        Some(Point::new(p.x as f32 / scale, p.y as f32 / scale))
    }
}

#[cfg(not(target_os = "windows"))]
mod imp {
    use weft_base::Point;
    use winit::window::Window;

    pub(super) fn pointer() -> Option<(f64, f64)> {
        None
    }

    pub(super) fn pointer_in(_: &Window) -> Option<Point> {
        None
    }
}
