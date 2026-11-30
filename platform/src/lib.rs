//! weft-platform: where a weft scene meets the machine. winit for the event loop and window,
//! wgpu (Metal) for the surface.
//!
//! `run_scene` hosts anything that implements `Scene` (what to draw, how to take pointer and key
//! input) in a window, telling it the system's appearance and reduced-motion setting;
//! `render_image` draws a display list offscreen; `clipboard_read` and `clipboard_write` are the
//! general pasteboard, with the forms a copy can have at once (`ClipboardItem`).
//!
//! `spell_check` and `spell_suggest` are the system's spelling checker, for a thread of its own.
//!
//! A window can be read by assistive tools: the scene answers `Scene::a11y_*` (the tree is built
//! only while a tool is attached), and the window hands a tool the updates and the scene its
//! requests.
//!
//! A window can play its own keys and clicks as real events (`WEFT_SELF_DRIVE`, see `drive`),
//! which checks the path of a key through the window's view without a person at the keyboard.
//!
//! Frames are drawn on demand only: after input, or while the scene reports motion in flight.

mod a11y;
mod clipboard;
mod drive;
mod gpu;
mod idle;
mod input;
mod scene;
mod spell;
mod system;

pub use clipboard::{
    CLIPBOARD_FILES, CLIPBOARD_LIMIT, ClipboardImage, ClipboardItem, ImageFormat, html_to_text,
    rtf_to_text,
};
pub use scene::{Cursor, KeyEvent, Mods, Scene, Waker, render_image, run_scene};
pub use spell::{spell_check, spell_suggest};
pub use system::{
    clipboard_read, clipboard_read_text, clipboard_read_without_picture, clipboard_write,
    reduce_motion,
};
