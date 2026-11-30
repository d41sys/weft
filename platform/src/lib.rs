//! weft-platform: where a weft scene meets the machine. winit for the event loop and window,
//! wgpu (Metal) for the surface.
//!
//! `run_scene` hosts anything that implements `Scene` (what to draw, how to take pointer and key
//! input) in a window, telling it the system's appearance and reduced-motion setting;
//! `render_image` draws a display list offscreen; `clipboard_read` and `clipboard_write` are the
//! general pasteboard as plain text.
//!
//! A window can be read by assistive tools: the scene answers `Scene::a11y_*` (the tree is built
//! only while a tool is attached), and the window hands a tool the updates and the scene its
//! requests.
//!
//! Frames are drawn on demand only: after input, or while the scene reports motion in flight.

mod a11y;
mod gpu;
mod input;
mod scene;
mod system;

pub use scene::{Cursor, KeyEvent, Mods, Scene, render_image, run_scene};
pub use system::{clipboard_read, clipboard_write, reduce_motion};
