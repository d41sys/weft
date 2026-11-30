//! weft-platform: where a weft scene meets the machine. winit for the event loop and window,
//! wgpu (Metal) for the surface.
//!
//! `run_scene` hosts anything that implements `Scene` (what to draw, how to take pointer and key
//! input) in a window; `render_image` draws a display list offscreen.
//!
//! Frames are drawn on demand only: after input, or while the scene reports motion in flight.

mod gpu;
mod scene;

pub use scene::{Cursor, KeyEvent, Mods, Scene, render_image, run_scene};
