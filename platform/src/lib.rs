//! weft-platform: where a weft scene meets the machine. winit for the event loop and window,
//! wgpu (Metal) for the surface.
//!
//! `run_scene` hosts anything that implements `Scene` (what to draw, how to take pointer and key
//! input) in a window, telling it the system's appearance and reduced-motion setting;
//! `render_image` draws a display list offscreen; `clipboard_read` and `clipboard_write` are the
//! general pasteboard, with the forms a copy can have at once (`ClipboardItem`).
//!
//! `open_panel` and `save_panel` show the system's file panels and answer later; `open_url` hands
//! a link to the person's default handler; files dragged onto the window reach the scene as
//! `Scene::files_over`, `files_left` and `files_dropped`.
//!
//! On the web (`wasm32-unknown-unknown`) `run_scene` draws on the page's `<canvas id="weft">` with
//! WebGPU or WebGL2 and returns at once, the scene running from the page's events; the clipboard is
//! the page's, input methods go through a hidden text input, a dropped or chosen file is held in
//! memory (`read_file`), and what a page has no answer for gives the answer of the other systems.
//! PORTING.md has the list.
//!
//! `spell_check` and `spell_suggest` are the system's spelling checker, for a thread of its own.
//!
//! A host has any number of windows: `run_scene` opens the first (`WindowId::MAIN`), and a scene
//! asks for others, or for a window to be closed, through the `Windows` it is given in
//! `Scene::attach_windows`; it hears of a closed window in `Scene::closed`. The host runs until the
//! last window is closed.
//!
//! The first scene may give the host the application's menu bar (`Scene::app_menu`, a `MenuBar`
//! of `Item`s the scene numbers and `Standard` items the system knows, among them the system's
//! `Services` submenu; the host calls `Scene::menu_chosen`, after offering an item that shows a
//! chord to the scene of the window that has the keys, `Scene::shortcut_chosen`: `route_menu`),
//! an item in the status bar (`Scene::tray`) and the Edit commands, which
//! reach the window's view as `Scene::edit` and `Scene::can_edit`. `Scene::lifetime` lets the
//! application run with no window (`Lifetime::KeepRunning`); a click on the Dock icon then opens
//! the first window again, and `Windows::set_badge` and `Windows::quit` are the rest of what the
//! application asks of the system. `Scene::window_options` makes a window a panel: a `WindowLevel`,
//! no border, no activation, a `WindowPlace` such as the screen under the pointer
//! (`screen_under`, `place_in`, `place_anchored`, by the middle or by an `Anchor` of the window);
//! `Scene::focus_changed` tells it when it loses the keys and `Scene::appearance` gives it a
//! colour scheme of its own. `Windows::bring_forward` brings a window forward: out of the Dock,
//! above the others, and the application made the active one (`steps` says what a window in a
//! given `WindowState` needs).
//!
//! `register_hotkey` registers a key chord with the system that works in any program, until the
//! `HotKey` it returns is dropped; `register_hotkey_events` also tells when its key comes up.
//!
//! A window can be read by assistive tools: the scene answers `Scene::a11y_*` (the tree is built
//! only while a tool is attached), and the window hands a tool the updates and the scene its
//! requests.
//!
//! A window can play its own keys and clicks as real events (`WEFT_SELF_DRIVE`, see `drive`),
//! which checks the path of a key through the window's view without a person at the keyboard.
//!
//! Frames are drawn on demand only: after input, or while the scene reports motion in flight.

#![deny(clippy::undocumented_unsafe_blocks)]

mod a11y;
mod appid;
// Read by the web target; built, and tested, everywhere.
#[cfg_attr(not(target_family = "wasm"), allow(dead_code))]
mod browser;
mod chrome;
mod chrome_sys;
mod clipboard;
mod count;
pub mod credentials;
#[cfg(target_os = "macos")]
mod delegate;
#[cfg(not(any(target_os = "macos", target_family = "wasm", mobile)))]
mod desktop;
// What the window library does not give, for the systems that are neither macOS nor a page: the
// desktop's (`desktop`) or the phone's (`mobile`). `system`, `files` and `panel` ask it.
#[cfg(not(any(target_os = "macos", target_family = "wasm", mobile)))]
use desktop as host;
#[cfg(mobile)]
use mobile as host;
mod dock;
mod drag;
mod dragout;
mod drive;
mod files;
mod frames;
mod front;
mod gesture;
mod gpu;
pub mod heic;
mod hotkey;
mod idle;
mod input;
// Plain Rust that only a phone's host uses (Android maps its insets, iOS its rectangle); built,
// and tested, everywhere.
#[allow(dead_code)]
mod insets;
pub mod instance;
pub mod launch;
mod lifetime;
pub mod login;
pub mod media;
mod menu;
/// The entry point of an app on a phone, for a crate that builds as a library (`crate-type =
/// ["cdylib", "rlib"]`): on Android the activity starts `android_main`, which this defines, hands
/// the activity over to the host and runs `$run` (a `fn() -> Result<(), String>` that ends in
/// `run_scene` or `Args::launch`). Elsewhere it defines nothing, and the program's `main` calls
/// `$run`, as on a desktop (iOS starts `main` too).
///
/// ```ignore
/// weft_platform::mobile_main!(run);
/// ```
#[macro_export]
macro_rules! mobile_main {
    ($run:path) => {
        #[cfg(target_os = "android")]
        /// Android activity entry point invoked by `android-activity`.
        #[unsafe(no_mangle)]
        pub fn android_main(app: $crate::mobile::android::AndroidApp) {
            $crate::mobile::android::set_app(app);
            if let Err(e) = $run() {
                $crate::mobile::android::log(&e);
            }
        }
    };
}

#[cfg(mobile)]
pub mod mobile;
// Read by the web target; built, and tested, everywhere.
pub mod locale;
#[cfg_attr(not(target_family = "wasm"), allow(dead_code))]
mod mirror;
pub mod notify;
mod panel;
pub mod power;
#[cfg(target_os = "windows")]
mod registry;
mod scene;
pub mod settings;
// Plain Rust that only a phone's host uses (the link between a keyboard's document and the
// field's is Android's, the document is iOS's too); built, and tested, everywhere.
pub mod metal;
#[allow(dead_code)]
mod softkeys;
mod spell;
mod system;
// Plain Rust that only a phone's host uses; built, and tested, everywhere.
#[cfg_attr(not(mobile), allow(dead_code))]
mod touch;
#[cfg(target_family = "wasm")]
mod web;
mod windows;

pub use appid::{app_id, set_app_id};
pub use count::{CountingAlloc, HeapUse, ProcessMemory, heap_use, process_memory};

/// The device and queue offscreen pictures are drawn with, shared by the whole process (see
/// `render_image`): for code that keeps a `weft_gfx::Renderer` across frames. `Err` when there is
/// no GPU.
#[cfg(not(target_family = "wasm"))]
pub fn shared_headless_device() -> Result<(&'static wgpu::Device, &'static wgpu::Queue), String> {
    let gpu = gpu::Gpu::shared_headless()?;
    Ok((&gpu.device, &gpu.queue))
}

/// Process-wide lock serializing calls and resource teardown on [`shared_headless_device`].
///
/// Parallel threads that share the headless device hold this lock around GPU work and teardown so
/// software Vulkan drivers (Mesa lavapipe on Linux) do not race across queue submission, pipeline
/// creation, and resource destruction on the same `VkDevice`.
#[cfg(not(target_family = "wasm"))]
pub fn shared_headless_lock() -> std::sync::MutexGuard<'static, ()> {
    gpu::shared_headless_lock()
}

/// Whether F7 turns caret browsing on and off here: it does where programs that browse with a
/// caret use that key (Windows, Linux, the web), and not on macOS, where F7 is a media key.
pub const F7_CARET_BROWSING: bool = !cfg!(target_os = "macos");

/// Whether the keys of lists, tables and trees follow Apple's habits here: macOS and iOS, and a
/// page on an Apple system (Enter renames a row where the others press F2, Option and the
/// arrows open everything under an item where the others press `*`).
pub fn apple_keys() -> bool {
    #[cfg(target_family = "wasm")]
    {
        web::is_apple()
    }
    #[cfg(not(target_family = "wasm"))]
    {
        cfg!(any(target_os = "macos", target_os = "ios"))
    }
}
pub use chrome::{
    DEFAULT_INSET, Display, Inset, Limits, Material, MaterialRegion, Placement, Saved, TitleBar,
    WindowInfo, place_saved,
};
pub use clipboard::{
    CLIPBOARD_FILES, CLIPBOARD_LIMIT, ClipboardImage, ClipboardItem, ImageFormat, html_to_text,
    rtf_to_text,
};
#[cfg(not(target_family = "wasm"))]
pub use drag::materialize;
pub use drag::{DragItem, DragOut, Dragged, DropAction};
pub use files::{
    OpenOptions, SaveOptions, can_look_up, can_share, file_icon, look_up, open_folder, open_panel,
    open_url, preview_file, read_file, reveal_in_file_manager, save_panel, share_text,
    url_is_openable,
};
pub use frames::{Pacing, Vsync};
pub use front::{Step, WindowState, steps};
pub use gesture::{GestureEvent, GestureKind, GesturePhase};
pub use hotkey::{HotKey, HotKeyEvent, register_hotkey, register_hotkey_events};
pub use insets::{AndroidInsets, Insets};
pub use lifetime::{Lifetime, QuitReason};
pub use menu::{Entry, Found, Item, Menu, MenuBar, Standard, Tray};
pub use panel::{
    Anchor, Area, Screen, WindowLevel, WindowOptions, WindowPlace, place_anchored, place_in,
    screen_under,
};
pub use scene::{
    Cursor, DrawReport, EditCommand, KeyEvent, Mods, OffscreenRenderer, Scene, Waker, WheelDelta,
    render_image, run_scene,
};
pub use settings::{SystemSettings, TEXT_SCALE_RANGE};
pub use spell::{spell_check, spell_suggest};
pub use system::{
    clipboard_change_count, clipboard_read, clipboard_read_text, clipboard_read_without_picture,
    clipboard_write, reduce_motion,
};
pub use windows::{MenuTarget, SharedScene, WindowId, Windows, route_menu};
