//! weft: a screen is a function from the app's state to a tree of elements.
//!
//! ```no_run
//! use weft::{El, col, text};
//!
//! struct Counter(u32);
//!
//! fn view(s: &Counter) -> El<Counter> {
//!     col()
//!         .pad(16.0)
//!         .child(text(format!("{} presses", s.0)))
//!         .child(text("press me").key("press").on_press(|s: &mut Counter| s.0 += 1))
//! }
//!
//! fn main() -> Result<(), String> {
//!     weft::run("counter", (320.0, 200.0), Counter(0), view)
//! }
//! ```
//!
//! A `Runtime` holds the state, runs the view when the state changed, lays the
//! elements out, shapes their text and builds a display list. It needs no window:
//! tests press elements by key, read the tree as JSON and take pictures.
//! `run` shows the same runtime in a window.

mod cli;
mod el;
mod paint;
mod runtime;
mod theme;

pub use cli::Args;
pub use el::{Align, El, Justify, Key, Role, Shadow, col, el, row, text};
pub use runtime::Runtime;
pub use theme::{
    ColorExt, Colors, Motion, Radii, Scheme, Shadows, Spacing, SpringSpec, TextSize, Theme, Type,
    Weights,
};
pub use weft_base::{Color, Point, Rect, Size};
pub use weft_gfx::{DisplayList, RgbaImage};

use weft_platform::Scene;
use weft_text::FontSystem;

impl<S> Scene for Runtime<S> {
    fn resize(&mut self, size: Size, scale: f32) {
        Runtime::resize(self, (size.w, size.h), scale);
    }

    fn set_dark(&mut self, dark: bool) {
        Runtime::set_dark(self, dark);
    }

    fn press(&mut self, at: Point) -> bool {
        self.press_at(at.x, at.y)
    }

    fn frame(&mut self) -> (&DisplayList, &mut FontSystem) {
        self.parts()
    }
}

/// Opens a window of logical `size` and runs `view` over `state` until the window closes.
/// A frame is drawn only after something changed: a press that ran a handler, a resize,
/// a change of scale or of the system appearance.
pub fn run<S: 'static>(
    title: &str,
    size: (f32, f32),
    state: S,
    view: fn(&S) -> El<S>,
) -> Result<(), String> {
    let runtime = Runtime::new(state, view, size, 1.0, false);
    weft_platform::run_scene(title, Size::new(size.0, size.1), runtime)
}
