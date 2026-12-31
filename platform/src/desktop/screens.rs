//! The screens, in physical px with y down (as winit says them).

use winit::dpi::PhysicalPosition;
use winit::window::Window;

use crate::panel::{Anchor, Area, Screen, WindowPlace, place_anchored};

/// Where the pointer is in the window: Wayland and X11 tell a window only about the pointer over
/// it, so there is no place to ask for.
pub(crate) fn pointer_in(_: &Window) -> Option<weft_base::Point> {
    None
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

/// Moves `window` where `place` says, on the main screen: the one the pointer is on is not known.
/// Systems that do not let a program place its windows (Wayland) leave it where the compositor
/// put it.
pub(crate) fn place(window: &Window, place: WindowPlace) {
    let (anchor, x, y) = match place {
        WindowPlace::System => return,
        WindowPlace::Center => (Anchor::CENTER, 0.5, 0.5),
        WindowPlace::PointerScreen { x, y } => (Anchor::CENTER, x, y),
        WindowPlace::PointerScreenAnchored { anchor, x, y } => (anchor, x, y),
    };
    let screens = screens_of(window);
    let main = window
        .primary_monitor()
        .or_else(|| window.current_monitor())
        .and_then(|main| {
            let (p, s) = (main.position(), main.size());
            screens.iter().find(|sc| {
                sc.frame.x == f64::from(p.x)
                    && sc.frame.w == f64::from(s.width)
                    && sc.frame.h == f64::from(s.height)
            })
        });
    let Some(area) = main.or_else(|| screens.first()) else {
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
