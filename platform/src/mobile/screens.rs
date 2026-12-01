//! Where the pointer is: a phone has none, and its one window is the whole screen.

use weft_base::Point;
use winit::window::Window;

use crate::panel::WindowPlace;

pub(crate) fn pointer_in(_: &Window) -> Option<Point> {
    None
}

/// A phone places no windows: the one it has fills the screen.
pub(crate) fn place(_: &Window, _: WindowPlace) {}
