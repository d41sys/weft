//! Hosts anything that can say what to draw and take pointer, key and text input, in a window or
//! offscreen.

#[cfg(target_family = "wasm")]
use std::cell::Cell;
use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use web_time::{Duration, Instant};

use accesskit::{ActionRequest, TreeUpdate};
use weft_base::{Point, Rect, Size};
use weft_gfx::{DisplayList, RgbaImage};
use weft_text::FontSystem;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{Key, ModifiersState, NamedKey, PhysicalKey};
use winit::window::{CursorIcon, Theme, Window, WindowId as WinitId};

use crate::a11y::{HostEvent, Tool};
use crate::arrival::Arrival;
use crate::browser;
use crate::chrome::{self, Limits, MaterialRegion, WindowInfo};
use crate::chrome_sys::{self, Materials};
use crate::dock::{self, StatusItem};
use crate::drag::{DragOut, Dragged, DropAction};
use crate::drive::{Drive, Turn};
use crate::frames::{FrameClock, FrameQueue, Pacing};
use crate::front::{self, WindowState};
#[cfg(not(mobile))]
use crate::gesture::Touches;
use crate::gesture::{self, GestureEvent};
use crate::gpu::{Gpu, Surf};
use crate::idle::IdleTrim;
use crate::input;
use crate::lifetime::{self, Life, Lifetime, QuitReason};
use crate::menu::{self, Menu, MenuBar, Tray};
use crate::panel::{self, WindowOptions};
use crate::settings::{self, SystemSettings};
use crate::system;
#[cfg(mobile)]
use crate::touch;
#[cfg(target_family = "wasm")]
use crate::web;
use crate::windows::{MenuTarget, SharedScene, WindowCommand, WindowId, Windows, route_menu};

/// The pointer shape an element asks for while the pointer is over it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Cursor {
    /// Standard system arrow cursor.
    #[default]
    Default,
    /// Pointing hand cursor for interactive controls and links.
    Pointer,
    /// I-beam cursor for selectable or editable text.
    Text,
    /// Open hand cursor indicating draggable content.
    Grab,
    /// Closed hand cursor while actively dragging.
    Grabbing,
    /// Crosshair precision selection cursor.
    Crosshair,
    /// Forbidden cursor indicating a disallowed action.
    NotAllowed,
    /// Resizes along the x axis (a vertical divider).
    ResizeX,
    /// Resizes along the y axis (a horizontal divider).
    ResizeY,
    /// Resizes from the top left or the bottom right corner.
    ResizeNwse,
    /// Resizes from the top right or the bottom left corner.
    ResizeNesw,
}

/// How far the wheel or trackpad scrolled, in the unit the device counts in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WheelDelta {
    /// Logical px: a trackpad, which reports how far the fingers went.
    Pixels(f32, f32),
    /// Notches of a wheel that clicks, to the right and down (positive `y` is content moving
    /// down, the way the wheel reports it).
    Notches(f32, f32),
}

impl WheelDelta {
    /// How many px a notch is when the scene does not say.
    pub const NOTCH_PX: f32 = 120.0;

    /// The distance in logical px, with a notch `notch` px.
    pub fn px(self, notch: f32) -> (f32, f32) {
        match self {
            WheelDelta::Pixels(x, y) => (x, y),
            WheelDelta::Notches(x, y) => (x * notch, y * notch),
        }
    }
}

/// Which modifier keys are held.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Mods {
    /// Shift modifier is held.
    pub shift: bool,
    /// Control modifier is held (on macOS; on other systems Control sets `cmd`).
    pub ctrl: bool,
    /// Alt / Option modifier is held.
    pub alt: bool,
    /// The key of shortcuts: Command on macOS, Control on the other systems (where `ctrl` is
    /// then never set).
    pub cmd: bool,
}

/// A key going down. `key` is the name of the key: the character it types (`"a"`, `"A"`,
/// `"/"`) or, for the others, `"Enter"`, `"Escape"`, `"Tab"`, `"Space"`, `"Backspace"`,
/// `"Delete"`, `"ArrowUp"`, `"ArrowDown"`, `"ArrowLeft"`, `"ArrowRight"`, `"Home"`, `"End"`,
/// `"PageUp"`, `"PageDown"`, `"F1"`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct KeyEvent {
    /// Key name or typed character.
    pub key: String,
    /// Modifier keys held when the key was pressed.
    pub mods: Mods,
    /// The key is held, and this is the system typing it again: not a new press. What sends or
    /// takes something for good leaves these alone. Always `false` from the keyboard on the
    /// screen of a phone, which does not say.
    pub repeat: bool,
}

impl KeyEvent {
    /// Creates a key event for `key` with no modifiers held.
    pub fn new(key: impl Into<String>) -> KeyEvent {
        KeyEvent {
            key: key.into(),
            mods: Mods::default(),
            repeat: false,
        }
    }

    /// Returns this event as the system types it again while the key is held.
    pub fn repeated(mut self) -> KeyEvent {
        self.repeat = true;
        self
    }

    /// Returns this event with the Shift modifier set.
    pub fn shift(mut self) -> KeyEvent {
        self.mods.shift = true;
        self
    }

    /// Returns this event with the Control modifier set.
    pub fn ctrl(mut self) -> KeyEvent {
        self.mods.ctrl = true;
        self
    }

    /// Returns this event with the Alt / Option modifier set.
    pub fn alt(mut self) -> KeyEvent {
        self.mods.alt = true;
        self
    }

    /// Returns this event with the platform shortcut modifier (`cmd`) set.
    pub fn cmd(mut self) -> KeyEvent {
        self.mods.cmd = true;
        self
    }
}

/// One segment (clause) of an active IME composition, with its UTF-8 byte range inside the
/// marked text and whether it is the currently selected/active clause.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreeditClause {
    /// UTF-8 byte range inside the marked text (`start <= end <= text.len()`), always on valid
    /// UTF-8 character boundaries.
    pub range: Range<usize>,
    /// True when this clause is the active/selected conversion clause (e.g. macOS
    /// `NSUnderlineStyleThick`), drawn with a thicker underline.
    pub selected: bool,
}

/// What the person asked of the text that has the keys, from the menu: the edits every text
/// control has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EditCommand {
    /// Undoes the last edit.
    Undo,
    /// Redoes the last undone edit.
    Redo,
    /// Cuts the selection to the clipboard.
    Cut,
    /// Copies the selection to the clipboard.
    Copy,
    /// Pastes from the clipboard.
    Paste,
    /// Selects all content in the focused field.
    SelectAll,
}

/// What drawing a frame cost and left on the GPU: told to the scene after each frame it drew.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DrawReport {
    /// Milliseconds the window took to draw and present the frame: encoding, submitting and
    /// the wait of the present, which is where a slow GPU shows. It is the time on the thread of
    /// the window, not a timestamp taken by the GPU.
    pub ms: f32,
    /// Milliseconds of it that the window waited for the system to give back a picture to draw
    /// into: the frames before it were still on their way to the display.
    pub wait_ms: f32,
    /// What the renderer holds on the GPU after it.
    pub gpu: weft_gfx::GpuUse,
    /// The GPU time of this frame, if sampled. Read the result after a later frame.
    pub gpu_timing: Option<weft_gfx::GpuTiming>,
    /// Milliseconds from the first input this frame shows until the frame was given to the
    /// display, or `None` when no input changed it. On macOS it counts from when the system made
    /// the event, elsewhere from when the window heard of it. The frame is lit at a refresh after
    /// that, which no system tells.
    pub input_ms: Option<f32>,
}

/// Wakes the window's event loop from any thread: what a scene calls when something it waits
/// for (a spelling check on a thread of its own) has come in, so that the window calls `poll`.
pub type Waker = Arc<dyn Fn() + Send + Sync>;

/// What a window shows and how it reacts. All methods run on the main thread. Positions are
/// logical px from the window's top left.
pub trait Scene {
    /// The window's logical size and display scale changed (also called once at the start).
    fn resize(&mut self, size: Size, scale: f32);

    /// The system appearance is dark (also called once at the start).
    fn set_dark(&mut self, dark: bool);

    /// The person's wish for less motion changed (also called once at the start).
    fn set_reduced_motion(&mut self, reduced: bool);

    /// The window is hidden (covered by others, minimised) or shown again, when the system
    /// says so. A scene may stop what only moves for the eye while it is hidden; the window
    /// asks no frames of it then.
    fn set_hidden(&mut self, _hidden: bool) {}

    /// A frame was drawn and presented (not one the system could not take): what it cost.
    fn drawn(&mut self, _report: DrawReport) {}

    /// Whether to sample the GPU time of the next frame, when the device can do so.
    fn wants_gpu_timing(&self) -> bool {
        false
    }

    /// The window's loop has ended and the application is about to (the windows were closed,
    /// or the system quits it): the last call the main scene gets. Not called in a page, which
    /// has no end.
    fn finished(&mut self) {}

    /// The pointer moved to `at`.
    fn pointer_move(&mut self, at: Point);

    /// The pointer left the window.
    fn pointer_leave(&mut self);

    /// The primary button went down at `at`, with `mods` held. `clicks` counts the presses in
    /// a row at about the same place and time: 1 for a single click, 2 for the second of a
    /// double click, and so on.
    fn pointer_down(&mut self, at: Point, clicks: u8, mods: Mods);

    /// The primary button went up at `at`.
    fn pointer_up(&mut self, at: Point);

    /// A secondary click at `at` with `mods` held: the right button went down, or, on macOS, the
    /// primary button with Ctrl held. A context menu is asked for when the button goes down; the
    /// release is not told.
    fn context_click(&mut self, _at: Point, _mods: Mods) {}

    /// The wheel or trackpad scrolled by `(dx, dy)` logical px at `at`, as the system reports it.
    fn wheel(&mut self, at: Point, dx: f32, dy: f32);

    /// The wheel or trackpad scrolled at `at` with `mods` held, in the unit the device counts in:
    /// logical px for a trackpad, notches for a wheel that has them. A scene that does not tell
    /// the two apart takes a notch as `WheelDelta::NOTCH_PX` px.
    fn wheel_input(&mut self, at: Point, delta: WheelDelta, mods: Mods) {
        let _ = mods;
        let (dx, dy) = delta.px(WheelDelta::NOTCH_PX);
        self.wheel(at, dx, dy);
    }

    /// The settings the person made in the system changed (also called once at the start):
    /// larger text, more contrast, less transparency, the accent colour, the display's gamut.
    fn set_system(&mut self, _settings: SystemSettings) {}

    /// The languages the person prefers, most wanted first, as BCP 47 tags (also called once at
    /// the start, and when they change: see `locale`). The window says the words of the language
    /// it has a catalog for and writes numbers and dates as the first does.
    fn set_locales(&mut self, _locales: &[String]) {}

    /// The most seconds between the presses of a double click, when the app has its own
    /// (it asks each time a press comes, so a change takes effect at once). `None` follows the
    /// system's.
    fn double_click_seconds(&self) -> Option<f32> {
        None
    }

    /// How frames are paced; asked again after each frame, so a change takes effect at once.
    fn pacing(&self) -> Pacing {
        Pacing::default()
    }

    /// A step of a pinch, a rotation or a smart zoom at `event.at` (see `GestureEvent`). True
    /// when an element took it, which a window that scrolls for a pinch (a page) takes as the
    /// word that the pinch was used.
    fn gesture(&mut self, _event: &GestureEvent) -> bool {
        false
    }

    /// The back button of a phone (Android's, or its gesture) was used, or the mouse's back
    /// button (the side button toward the wrist) on a desktop or a page. True when the scene took
    /// it (closed a menu, went back a screen); false when there is nothing to go back to and the
    /// system may do what it does with it (put the app in the background).
    fn back(&mut self) -> bool {
        false
    }

    /// The mouse's forward button (the side button toward the fingers) was pressed. True when the
    /// scene took it.
    fn forward(&mut self) -> bool {
        false
    }

    /// Whether a finger that goes down at `at` drags what is there (a slider, a text field, an
    /// element with a drag handler) and so is not to scroll it. The host sends such a press at
    /// once; any other finger is a tap when it lifts, or a pan or a long press.
    fn touch_drags(&self, _at: Point) -> bool {
        false
    }

    /// Files from another program are being dragged over the window, named by `paths`, and
    /// the pointer is at `at`. Called when they come in and again whenever the pointer has
    /// moved, until `files_left` or `files_dropped`.
    fn files_over(&mut self, _paths: &[PathBuf], _at: Point) {}

    /// The drag of files ended without a drop over the window: it left, or was cancelled.
    fn files_left(&mut self) {}

    /// Files were let go on the window at `at`. True when something took them.
    fn files_dropped(&mut self, _paths: Vec<PathBuf>, _at: Point) -> bool {
        false
    }

    /// `files_over` for whatever is dragged over the window. Files go to `files_over`.
    fn payload_over(&mut self, dragged: &Dragged, at: Point) {
        if let Dragged::Files(paths) = dragged {
            self.files_over(paths, at);
        }
    }

    /// `files_dropped` for whatever is let go on the window. Files go to `files_dropped`.
    fn payload_dropped(&mut self, dragged: Dragged, at: Point) -> bool {
        match dragged {
            Dragged::Files(paths) => self.files_dropped(paths, at),
            _ => false,
        }
    }

    /// What a drop of the drag that is over the window would be: `None` when the element under
    /// the pointer refuses it. Hosts with typed drags use it for the drag's pointer.
    fn drop_action(&self) -> Option<DropAction> {
        Some(DropAction::Copy)
    }

    /// When a source gives the same drop in two forms, whether the target asks for `preferred`
    /// instead of `fallback`. A handler that does not filter drops keeps the fallback.
    fn prefers_drop(&mut self, _preferred: &Dragged, _fallback: &Dragged, _at: Point) -> bool {
        false
    }

    /// The person took something out of the window: what and where, once. The window starts the
    /// drag of the system with it, from the event that moved the pointer.
    fn drag_out(&mut self) -> Option<DragOut> {
        None
    }

    /// Whether an element at `at` can be dragged out of the window.
    fn can_drag_out(&self, _at: Point) -> bool {
        false
    }

    /// What dragging out the element at `at` takes along, for a page, whose drag the browser
    /// starts.
    fn drag_out_at(&mut self, _at: Point) -> Option<DragOut> {
        None
    }

    /// A key went down (also for each repeat while it is held).
    fn key_down(&mut self, key: &KeyEvent);

    /// The pointer shape for where the pointer is now.
    fn cursor(&self) -> Cursor;

    /// Whether `frame` would return something new. Input that leaves this false draws nothing.
    fn is_dirty(&self) -> bool;

    /// Whether something moves with time: while it does the window asks for a frame after
    /// each frame, and tells the scene how much real time passed with `advance`.
    fn is_animating(&self) -> bool {
        false
    }

    /// Whether something moves that comes to rest (a panel that opens, a light that slides to the
    /// row under the pointer), unlike a spinner. The window draws it at the display's rate to its
    /// end: motion that drops to `Pacing::unsteered_fps` half way is seen to stutter.
    fn is_settling(&self) -> bool {
        false
    }

    /// When `is_animating` is true only for something that changes at set times (the blink of
    /// a caret): the seconds until the next change. The window then sleeps until then instead of
    /// drawing frame after frame. `None` while anything else moves, and for a scene that does
    /// not blink.
    fn frame_delay(&self) -> Option<f32> {
        None
    }

    /// `seconds` of real time passed since the last frame in which the scene was animating.
    fn advance(&mut self, _seconds: f32) {}

    /// The seconds until something the scene does after a pause with no input (a spelling
    /// check after typing stops) is due, for the window to wake at and call `advance`; `None`
    /// when nothing waits.
    fn wake_delay(&self) -> Option<f32> {
        None
    }

    /// Called once when the window opens: `waker` wakes the event loop from any thread, and the
    /// event loop then calls `poll`.
    fn attach(&mut self, _waker: Waker) {}

    /// Called once when the window opens, with the handle through which the scene asks for
    /// windows to be opened or closed (the same queue for every window of the host).
    fn attach_windows(&mut self, _windows: Windows) {}

    /// The window was closed (by the person or by a `Windows::close`); called once, after it is
    /// gone from the screen. The scene is dropped by the host after this unless something else
    /// holds it.
    fn closed(&mut self) {}

    /// Takes in what came from other threads since the last call. Whatever it changed is
    /// seen through `is_dirty`.
    fn poll(&mut self) {}

    /// How the window is to look and appear when it opens: read once, before the scene is told
    /// anything else.
    fn window_options(&self) -> WindowOptions {
        WindowOptions::default()
    }

    /// A font file the host fetched for the scene before its window opens: a page has no
    /// installed fonts to find, so the page names the files it wants (see `run_scene`). Returns
    /// the family names it adds, or why it is no font.
    fn add_font(&mut self, _data: Vec<u8>) -> Result<Vec<String>, String> {
        Err("this scene takes no fonts".to_string())
    }

    /// A shared handle to this scene's `FontSystem`, if it has one, so secondary windows opened
    /// on the same host share one font database, shape cache, and registered custom fonts.
    fn shared_fonts(&mut self) -> Option<FontSystem> {
        None
    }

    /// Adopts a shared `FontSystem` from the host or parent window.
    fn share_fonts(&mut self, _fonts: FontSystem) {}

    /// The scene's own choice of appearance for its window: `Some(true)` dark, `Some(false)`
    /// light, `None` to follow the system. Looked at after every input and before every frame;
    /// the window's frame and controls follow it.
    fn appearance(&self) -> Option<bool> {
        None
    }

    /// The window gained (`true`) or lost (`false`) the keys. A panel that goes away when the
    /// person goes elsewhere closes itself here.
    fn focus_changed(&mut self, _focused: bool) {}

    /// What ends the run. Asked of the first window's scene, after every turn of the loop.
    fn lifetime(&self) -> Lifetime {
        Lifetime::default()
    }

    /// The person asked to close this window (the close button, Close Window, the window
    /// manager's close). `false` keeps it open; the scene may ask the person first and close
    /// the window itself when they have answered. A window that the app closes (`Windows::close`)
    /// is not asked.
    fn close_requested(&mut self) -> bool {
        true
    }

    /// The application is asked to quit, for `reason`. `false` keeps it running. Asked of the
    /// first window's scene.
    fn quit_requested(&mut self, _reason: QuitReason) -> bool {
        true
    }

    /// Whether a press at `at` is on a part of the window that moves it (a title bar the scene
    /// draws): the window is then dragged by it, and zoomed by a double click, and the scene is
    /// not told of the press.
    fn drag_region_at(&mut self, _at: Point) -> bool {
        false
    }

    /// The least and most size the window may have and the shape it keeps, as of now: looked at
    /// after every input, so it may change while the window runs.
    fn limits(&self) -> Limits {
        Limits::default()
    }

    /// The parts of the window that are a system material, as of now: looked at after every
    /// frame. The window puts the material under them (where the system has any) and lets them
    /// show through the picture; see `set_materials`.
    fn materials(&mut self) -> Vec<MaterialRegion> {
        Vec::new()
    }

    /// Whether the system draws materials under the regions (`available`) and whether the person
    /// asked for less transparency (`reduced`), in which case it draws none. A scene that has
    /// no material under a region fills it itself. Told once at the start and when `reduced`
    /// changes.
    fn set_materials(&mut self, _available: bool, _reduced: bool) {}

    /// What the window is, as the system says: full screen, zoomed, minimised, the room its
    /// buttons take over a full-size content, its size and place. Told at the start and when it
    /// changes.
    fn window_info(&mut self, _info: WindowInfo) {}

    // ---- The application ----
    //
    // Asked of the first window's scene only: the menu bar, the item in the status bar and the
    // answers to the items chosen belong to the application. The scene stays alive while
    // `lifetime` is `KeepRunning` and its window is closed.

    /// The menu bar, when it is not what this returned last (the first call returns it
    /// whole). Called after every turn of the loop.
    fn app_menu(&mut self) -> Option<MenuBar> {
        None
    }

    /// The item in the status bar, when it is not what this returned last.
    fn tray(&mut self) -> Option<Tray> {
        None
    }

    /// The entries of the Dock icon's menu, when they are not what this returned last (an empty
    /// menu takes them away).
    fn dock_menu(&mut self) -> Option<Menu> {
        None
    }

    /// An item the app made was chosen in the menu bar or the status item's menu; `id` is the
    /// number it was given in `Item::id`.
    fn menu_chosen(&mut self, _id: u32) {}

    /// An item of the menu bar that shows `chord` was chosen (or its chord pressed) while this
    /// window, which is not the first, has the keys: the window runs its own shortcut for the
    /// chord and says `true`, or says `false` and the item goes to the first window's
    /// `menu_chosen`. The first window's scene is never asked this.
    fn shortcut_chosen(&mut self, _chord: &KeyEvent) -> bool {
        false
    }

    /// The text that has the keys is to do what `command` says (a menu item or its chord).
    /// True when it did something. Called on the scene of the window that has the keys.
    fn edit(&mut self, _command: EditCommand) -> bool {
        false
    }

    /// Whether `command` can be done now: what enables its item in the menu.
    fn can_edit(&mut self, _command: EditCommand) -> bool {
        false
    }

    // ---- Text input ----
    //
    // What the system's text input protocol asks of whatever takes text. All ranges are of the
    // document the input method sees, in UTF-16 units: the text with the marked text (what an
    // input method is composing) in it.

    /// Where the selection is. While text is marked, the caret or highlighted part inside it.
    /// `None` when nothing takes text from an input method now: the window does not enable it
    /// then, and keys are keys.
    fn ime_selected_range(&mut self) -> Option<Range<usize>> {
        None
    }

    /// Where the marked text is; `None` when there is none.
    fn ime_marked_range(&mut self) -> Option<Range<usize>> {
        None
    }

    /// What `range` says, and the range that was found (cut to the text).
    fn ime_text(&mut self, _range: Range<usize>) -> Option<(String, Range<usize>)> {
        None
    }

    /// Where `range` is, in logical px from the window's top left: the box of its part on its
    /// first line, or the caret for an empty range.
    fn ime_rect(&mut self, _range: Range<usize>) -> Option<Rect> {
        None
    }

    /// The index of the character the point `at` is nearest.
    fn ime_index_at(&mut self, _at: Point) -> Option<usize> {
        None
    }

    /// The input method marks `text`: it is shown in the place of `replace`, or, with none, of
    /// the marked text there is, or of the selection, but is not part of the text yet.
    /// `selected` is the input method's own caret or highlighted part, in UTF-16 units of
    /// `text`. An empty `text` ends the marking.
    fn ime_marked(&mut self, _text: &str, _selected: Range<usize>, _replace: Option<Range<usize>>) {
    }

    /// Like [`Scene::ime_marked`], carrying explicit composition clauses parsed from the
    /// platform's attributed marked string (e.g. macOS multi-clause Japanese/Chinese conversion).
    /// Each clause's `range` is a UTF-8 byte range inside `text`. When `clauses` is empty, the
    /// scene falls back to [`Scene::ime_marked`].
    fn ime_marked_with_clauses(
        &mut self,
        text: &str,
        selected: Range<usize>,
        replace: Option<Range<usize>>,
        _clauses: &[PreeditClause],
    ) {
        self.ime_marked(text, selected, replace);
    }

    /// The input method puts `text` in the text, in the place of `replace`, or, with none, of
    /// the marked text there is, or of the selection.
    fn ime_insert(&mut self, _text: &str, _replace: Option<Range<usize>>) {}

    /// The input method takes the marking away and leaves the marked text in the text.
    fn ime_unmark(&mut self) {}

    /// The input method sends a command for a key it did not take as text, named as the
    /// system does (`deleteBackward:`, `moveLeft:`, `insertNewline:`); `repeat` is that of the
    /// key ([`KeyEvent::repeat`]). False when the scene does not know it: the window then passes
    /// on the key that was pressed.
    fn ime_command(&mut self, _selector: &str, _repeat: bool) -> bool {
        false
    }

    /// Where text goes in, in logical px from the window's top left, when something takes text
    /// from an input method now: the window enables the input method then, and puts its
    /// candidate list beside this. `None` when nothing does.
    fn ime_cursor_rect(&mut self) -> Option<Rect> {
        None
    }

    /// An assistive tool attached (`true`) or went away (`false`). The scene builds the tree
    /// for it only while one is attached.
    fn a11y_set_active(&mut self, _active: bool) {}

    /// The whole tree, for a tool that attached.
    fn a11y_tree(&mut self) -> Option<TreeUpdate> {
        None
    }

    /// What changed in the tree since the last call; `None` when nothing did. Called after
    /// every frame and every input while a tool is attached.
    fn a11y_update(&mut self) -> Option<TreeUpdate> {
        None
    }

    /// A tool asked for something to be done to a node.
    fn a11y_action(&mut self, _request: ActionRequest) {}

    /// The seconds until the tree changes with no input (a live region that waits for its
    /// text to stop changing), for the window to wake at; `None` when nothing waits.
    fn a11y_delay(&self) -> Option<f32> {
        None
    }

    /// The elements as JSON (role, key, text, the value of a field, state, bounds, nested), made
    /// with no assistive tool attached. What a self-driven run (`WEFT_SELF_DRIVE_OUT`) writes
    /// when its steps are done; `None` for a scene with no such tree.
    fn tree_json(&mut self) -> Option<String> {
        None
    }

    /// What to draw now, with the fonts its text needs. Called for every redraw; a scene with
    /// nothing new returns the list it returned before.
    fn frame(&mut self) -> (&DisplayList, &mut FontSystem);
}

/// Draws `list` offscreen at `list.size × list.scale` and reads it back, with no window, in the
/// colour space `space` (a picture for a screen that shows more than sRGB is drawn in Display
/// P3). `Err` when the machine has no GPU to draw with, and on the web, where there is nothing to
/// wait on while the GPU finishes.
pub fn render_image(
    fonts: &mut FontSystem,
    list: &DisplayList,
    space: weft_gfx::OutputSpace,
) -> Result<RgbaImage, String> {
    #[cfg(target_family = "wasm")]
    {
        let _ = (fonts, list, space);
        Err("a page cannot draw a picture and wait for it".to_string())
    }
    #[cfg(not(target_family = "wasm"))]
    {
        use std::sync::{Mutex, OnceLock};
        static HEADLESS_RENDERER: OnceLock<Mutex<weft_gfx::Renderer>> = OnceLock::new();
        let gpu = Gpu::shared_headless()?;
        let mutex = HEADLESS_RENDERER.get_or_init(|| {
            Mutex::new(weft_gfx::Renderer::new(
                &gpu.device,
                &gpu.queue,
                wgpu::TextureFormat::Rgba8Unorm,
            ))
        });
        let mut renderer = mutex.lock().unwrap_or_else(|e| e.into_inner());
        renderer.set_output_space(space);
        let img = renderer.render_to_image(&gpu.device, &gpu.queue, fonts, list);
        renderer.trim_idle();
        Ok(img)
    }
}

/// Persistent offscreen `wgpu` renderer for multi-frame GPU benchmarks and headless GPU rendering
/// with live damage tracking and zero per-frame CPU pixel readback.
#[cfg(not(target_family = "wasm"))]
pub struct OffscreenRenderer {
    gpu: &'static Gpu,
    renderer: weft_gfx::Renderer,
    target: Option<(u32, u32, wgpu::Texture, wgpu::TextureView)>,
}

#[cfg(not(target_family = "wasm"))]
impl OffscreenRenderer {
    /// Creates a persistent offscreen `wgpu` renderer backed by the shared headless GPU device.
    pub fn new() -> Result<Self, String> {
        let gpu = Gpu::shared_headless()?;
        let renderer =
            weft_gfx::Renderer::new(&gpu.device, &gpu.queue, wgpu::TextureFormat::Rgba8Unorm);
        Ok(Self {
            gpu,
            renderer,
            target: None,
        })
    }

    /// Renders `list` into the persistent offscreen texture and waits for GPU completion.
    pub fn render_frame(
        &mut self,
        fonts: &mut FontSystem,
        list: &DisplayList,
    ) -> weft_gfx::FrameStats {
        let s = list.scale.max(0.1);
        let w = (list.size.w * s).round().max(1.0) as u32;
        let h = (list.size.h * s).round().max(1.0) as u32;
        let realloc = match &self.target {
            Some((tw, th, _, _)) => *tw != w || *th != h,
            None => true,
        };
        if realloc {
            let tex = self.gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("weft-offscreen"),
                size: wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
            self.target = Some((w, h, tex, view));
        }
        let (_, _, _, view) = self.target.as_ref().unwrap();
        let stats =
            self.renderer
                .render(&self.gpu.device, &self.gpu.queue, fonts, list, view, w, h);
        let _ = self.gpu.device.poll(wgpu::PollType::wait_indefinitely());
        stats
    }

    /// GPU memory currently allocated by the underlying `weft_gfx::Renderer`.
    pub fn usage(&self) -> weft_gfx::GpuUse {
        self.renderer.usage()
    }
}

/// What the host keeps of one window: everything that is its own. The host holds one for each
/// window that is open, under the name the system gives the window.
struct Win {
    /// The name the app gave the window.
    id: WindowId,
    /// Shared with the text input of the window view, which the system calls between the
    /// events of the loop.
    scene: SharedScene,
    surf: Surf,
    scale: f32,
    /// The adapter for assistive tools.
    tool: Tool,
    /// The window's view as the text input names it; `None` when the view is not the one the
    /// text input is made for.
    view: Option<input::View>,
    /// What the page gives the window: its text input and its listeners.
    #[cfg(target_family = "wasm")]
    page: Option<web::Page>,
    pointer: Point,
    mods: Mods,
    /// The window has the keys, as the system last said.
    focused: bool,
    /// The shape the window shows now.
    cursor: Cursor,
    /// The system's reduce-motion setting as the scene was last told.
    reduced: bool,
    /// When the last frame was drawn while the scene was animating; `None` while it is not,
    /// so the first frame of a movement has no time behind it.
    last_tick: Option<Instant>,
    /// When the last frame started.
    drawn_at: Option<Instant>,
    /// The input the next frame shows.
    arrival: Arrival,
    /// The scene is animating only for a blink: when it is to be drawn next.
    wake_at: Option<Instant>,
    /// Motion that goes on is held to the cap or to the display's refresh: when its next frame
    /// is due.
    frame_at: Option<Instant>,
    /// The display's refresh, the cap and the input that lifts it.
    clock: FrameClock,
    queue: FrameQueue,
    /// Calls for the frames of motion the display paces, in step with the screen's refresh.
    link: Option<crate::frames::DisplayLink>,
    /// A frame is to be drawn when the link next calls, and the link called for one now.
    owed: bool,
    called: bool,
    /// How the scene asked frames to be paced, as the window was last given it.
    pacing: Pacing,
    /// The settings the scene was last told.
    system: SystemSettings,
    /// The languages the scene was last told the person prefers.
    locales: Vec<String>,
    /// The window is hidden and has given its GPU memory back; the next frame draws whole.
    released: bool,
    /// The last press of the primary button: when, where, and how many in a row.
    last_click: Option<(Instant, Point, u8)>,
    /// The primary button was pressed with Ctrl held, which is a secondary click on macOS: the
    /// scene was told of a context click, and the release that follows is not a release of the
    /// primary button.
    secondary: bool,
    /// The pointer is over the window, at `pointer`.
    hovered: bool,
    /// Whether the system moves the window from a press in its title bar (`sync_moving`).
    system_moves: bool,
    /// The fingers on a touch screen, which two of make a pinch and a rotation.
    #[cfg(not(mobile))]
    touches: Touches,
    /// A phone's fingers as a pointer, a wheel and a context click (`touch`), on the clock that
    /// began with the window; and when the clock is next wanted (a long press to time).
    #[cfg(mobile)]
    panel: touch::Panel,
    #[cfg(mobile)]
    epoch: Instant,
    #[cfg(mobile)]
    touch_at: Option<Instant>,
    /// The app is in the background: nothing is drawn, and a window made for a screen that was
    /// taken away is made again when it comes back.
    #[cfg(mobile)]
    suspended: bool,
    /// The colour scheme the scene was last told.
    dark: bool,
    /// Where an input method was last told text goes; `None` while it is off.
    ime: Option<Rect>,
    /// When the window next gives back its spare GPU memory.
    trim: IdleTrim,
    /// Text was marked as the scene was last asked.
    marked: bool,
    /// Files being dragged over the window: what they are, and whether the scene was told.
    hovering: Hovering,
    /// Files dropped in the turn of the loop that is going on (the system sends one event
    /// for each).
    dropped: Vec<PathBuf>,
    /// The appearance the window was last given because the scene chose one; `None` while it
    /// follows the system.
    appearance: Option<bool>,
    /// What the window was made with.
    options: WindowOptions,
    /// The translucent surfaces under the regions the scene says.
    materials: Materials,
    /// The regions as the window was last given them, and whether it was told that less
    /// transparency was asked for.
    regions: Vec<MaterialRegion>,
    transparency_reduced: bool,
    /// The limits as they were last set on the window, and whether the system keeps the shape
    /// itself.
    limits: Limits,
    native_aspect: bool,
    /// What the scene was last told of the window.
    info: Option<WindowInfo>,
    /// What is saved of the window when it closes.
    kept: chrome::Kept,
    /// When the system was last asked what the window is, and which display it is on; `None`
    /// when an event of the window may have changed either since.
    info_at: Option<Instant>,
    display_at: Option<Instant>,
    /// The refresh of that display.
    millihertz: Option<u32>,
}

/// The main window: what `run_scene` was given. Kept for the whole run, so that the window can be
/// opened again after it was closed.
struct Main {
    title: String,
    size: Size,
    scene: SharedScene,
}

struct Host {
    main: Main,
    /// The device every window draws with, made with the first window.
    gpu: Option<Gpu>,
    /// The open windows, by the name the system gives them.
    wins: HashMap<WinitId, Win>,
    /// The window that has the keys, when one of the application's has them.
    key: Option<WinitId>,
    /// The system's name of each open window, by the app's.
    ids: HashMap<WindowId, WinitId>,
    /// What scenes ask of the host about windows, emptied at the end of each turn of the loop.
    windows: Windows,
    /// What ends the run.
    life: Life,
    /// The name of the application, for the titles of the standard items of its menus.
    app: String,
    /// The application's item in the status bar, while there is one.
    status: Option<StatusItem>,
    error: Option<String>,
    /// The keys and clicks the main window plays into itself, when the environment asks for
    /// them.
    drive: Option<Drive>,
    proxy: EventLoopProxy<HostEvent>,
    /// The canvas of the page and the surface made for it, until the window takes them.
    #[cfg(target_family = "wasm")]
    canvas: Option<WebCanvas>,
    #[cfg(target_family = "wasm")]
    recovery: WebRecovery,
}

/// What a page's one window is made on.
#[cfg(target_family = "wasm")]
struct WebCanvas {
    canvas: web_sys::HtmlCanvasElement,
    surface: Option<wgpu::Surface<'static>>,
}

#[cfg(target_family = "wasm")]
type WebGpu = Result<(Gpu, wgpu::Surface<'static>), String>;

/// Whether the page can ask for a new device after a loss. The result stays on the page's
/// thread: the event proxy only tells the host when to look for it.
#[cfg(target_family = "wasm")]
#[derive(Default)]
enum WebRecovery {
    #[default]
    Ready,
    Pending(Rc<Cell<Option<WebGpu>>>),
    Failed,
}

#[cfg(target_family = "wasm")]
fn web_gpu_wake(proxy: EventLoopProxy<HostEvent>) -> impl Fn() + Clone + Send {
    move || drop(proxy.send_event(HostEvent::GpuChanged))
}

/// A drag of files from another program that is over the window.
#[derive(Default)]
struct Hovering {
    paths: Vec<PathBuf>,
    /// The pointer position the scene was last told.
    at: Option<Point>,
    active: bool,
    /// The system sends one event for each file; they are told to the scene together.
    fresh: bool,
}

/// How often the pointer is looked at while files are dragged over the window: the window
/// gets no pointer events from a drag that began in another program.
const DRAG_POLL: Duration = Duration::from_millis(33);

/// Presses of the primary button in a row count as one click each when they are this close in
/// time and in place.
const MULTI_CLICK_SECONDS: f32 = 0.5;
const MULTI_CLICK_SLOP: f32 = 4.0;

/// The longest time one frame advances the scene: a stall (a dragged window, a sleeping
/// machine) must not make a movement jump.
const MAX_FRAME_SECONDS: f32 = 0.1;

/// The least sleep [`Win::catch_up`] counts before input: a mouse sends a thousand moves a second,
/// and the next frame counts what is shorter.
const CATCH_UP: Duration = Duration::from_millis(8);

fn icon(c: Cursor) -> CursorIcon {
    match c {
        Cursor::Default => CursorIcon::Default,
        Cursor::Pointer => CursorIcon::Pointer,
        Cursor::Text => CursorIcon::Text,
        Cursor::Grab => CursorIcon::Grab,
        Cursor::Grabbing => CursorIcon::Grabbing,
        Cursor::Crosshair => CursorIcon::Crosshair,
        Cursor::NotAllowed => CursorIcon::NotAllowed,
        Cursor::ResizeX => CursorIcon::ColResize,
        Cursor::ResizeY => CursorIcon::RowResize,
        Cursor::ResizeNwse => CursorIcon::NwseResize,
        Cursor::ResizeNesw => CursorIcon::NeswResize,
    }
}

/// The modifiers held. The key of shortcuts is Command on macOS and Control elsewhere, so that a
/// shortcut is written once: it is `cmd` in a `Mods`, and `ctrl` is then only ever set on macOS.
fn mods(state: ModifiersState) -> Mods {
    let apple = apple_keys();
    Mods {
        shift: state.shift_key(),
        ctrl: apple && state.control_key(),
        alt: state.alt_key(),
        cmd: if apple {
            state.super_key()
        } else {
            state.control_key()
        },
    }
}

/// Whether the shortcut key is Command: on macOS, and in a page on one of Apple's systems.
fn apple_keys() -> bool {
    #[cfg(any(target_os = "macos", target_os = "ios"))]
    {
        true
    }
    #[cfg(target_family = "wasm")]
    {
        web::is_apple()
    }
    #[cfg(not(any(target_os = "macos", target_os = "ios", target_family = "wasm")))]
    {
        false
    }
}

/// The key a press is for the scene, `None` when it has no name or is the input method's. On
/// systems whose Control is the key of shortcuts, a letter typed with AltGr (which they report
/// as Control and Alt held together) is text and not a shortcut.
fn key_event(event: &winit::event::KeyEvent, held: Mods) -> Option<KeyEvent> {
    let key = key_name(&event.logical_key, event.text.as_deref())?;
    let mut mods = held;
    if !apple_keys()
        && mods.cmd
        && mods.alt
        && event
            .text
            .as_deref()
            .is_some_and(|t| !t.is_empty() && !t.chars().any(char::is_control))
    {
        mods.cmd = false;
        mods.alt = false;
    }
    let key = match event.physical_key {
        PhysicalKey::Code(code) if mods.cmd || mods.ctrl => {
            browser::chord_key(key, &format!("{code:?}"), mods)
        }
        _ => key,
    };
    Some(KeyEvent {
        key,
        mods,
        repeat: event.repeat,
    })
}

/// The name a key goes by in a `KeyEvent`; `None` for keys with no name (dead keys, unknown).
/// `text` is what the press typed: the space bar types a joiner on some layouts.
fn key_name(key: &Key, text: Option<&str>) -> Option<String> {
    match key {
        Key::Character(s) => Some(s.to_string()),
        Key::Named(NamedKey::Space) => Some(browser::space_name(text)),
        // What an input method took: its text comes as `Ime` events.
        Key::Named(NamedKey::Process) => None,
        Key::Named(n) => Some(format!("{n:?}")),
        Key::Dead(_) | Key::Unidentified(_) => None,
    }
}

/// The room the phone's own parts take at the window's edges and the height of the soft keyboard,
/// logical px; none on a desktop.
fn window_insets(window: &Window, scale: f32) -> (crate::insets::Insets, f32) {
    #[cfg(mobile)]
    {
        crate::mobile::insets(window, scale)
    }
    #[cfg(not(mobile))]
    {
        let _ = (window, scale);
        (crate::insets::Insets::ZERO, 0.0)
    }
}

fn dark(theme: Theme) -> bool {
    theme == Theme::Dark
}

/// Whether the window is in the dark appearance: the window library's word when it has one, and
/// the system's setting where it has none (Android).
fn set_window_icon(window: &Window, icon: Option<&weft_gfx::RgbaImage>) {
    let icon =
        icon.and_then(|i| winit::window::Icon::from_rgba(i.data.clone(), i.width, i.height).ok());
    window.set_window_icon(icon);
}

fn window_dark(window: &Window) -> bool {
    match window.theme() {
        Some(theme) => dark(theme),
        None => crate::system::dark_fallback(),
    }
}

/// What a window's appearance (`window` is whether it is dark) says of the system's. Nothing
/// while the window has the one its scene chose: a scene told that one would keep it when it
/// goes back to following the system.
fn system_dark(window: bool, chosen: Option<bool>) -> Option<bool> {
    chosen.is_none().then_some(window)
}

impl Win {
    /// Reads the system's reduce-motion setting again and tells the scene if it changed. The
    /// setting is changed in the system's settings, which takes the focus from the window, so
    /// the window looks again when it gets the focus back and when the appearance changes.
    fn sync_reduced_motion(&mut self) {
        let reduced = system::reduce_motion();
        if reduced != self.reduced {
            self.reduced = reduced;
            self.scene.borrow_mut().set_reduced_motion(reduced);
            self.surf.window.request_redraw();
        }
    }

    /// Tells the scene the colour scheme and the wish for less motion the page's media queries
    /// say now.
    #[cfg(target_family = "wasm")]
    fn sync_scheme(&mut self) {
        self.scene.borrow_mut().set_dark(web::media::read().dark);
        self.surf.renderer.invalidate();
        self.sync_reduced_motion();
        self.sync_system();
        self.surf.window.request_redraw();
    }

    /// Puts the window's buttons back where the options ask for them, after a change that makes
    /// the system lay the title bar out again. In full screen they are the system's to place.
    fn keep_buttons(&self) {
        if self.surf.window.fullscreen().is_none() {
            chrome_sys::place_buttons(&self.surf.window, &self.options);
        }
    }

    /// Gives the window the appearance the scene chose for it, or the system's again, which the
    /// scene is then told: its frame and controls are drawn by the system in that appearance.
    fn sync_appearance(&mut self) {
        let want = self.scene.borrow().appearance();
        if want == self.appearance {
            return;
        }
        self.appearance = want;
        self.surf
            .window
            .set_theme(want.map(|d| if d { Theme::Dark } else { Theme::Light }));
        self.keep_buttons();
        if let Some(now) = system_dark(window_dark(&self.surf.window), want) {
            self.dark = now;
            self.scene.borrow_mut().set_dark(now);
        }
        self.surf.renderer.invalidate();
        self.surf.window.request_redraw();
    }

    /// Reads the system's colour scheme again, for a system that does not tell the window when
    /// it changes (Android), and tells the scene if it changed and the scene follows the system.
    #[cfg(mobile)]
    fn sync_dark(&mut self) {
        let now = window_dark(&self.surf.window);
        if now != self.dark && self.appearance.is_none() {
            self.dark = now;
            self.scene.borrow_mut().set_dark(now);
            self.surf.renderer.invalidate();
            self.surf.window.request_redraw();
        }
    }

    /// Takes the pacing the scene asks for (and the environment's, for measuring), and the
    /// refresh of the display the window is on.
    fn sync_pacing(&mut self) {
        let pacing = self.scene.borrow().pacing().with_env();
        if pacing != self.pacing || self.info.is_none() {
            self.pacing = pacing;
            if self.surf.set_vsync(pacing.vsync) {
                self.surf.renderer.invalidate();
            }
            self.clock.set_cap(pacing.unsteered_fps);
            self.clock.set_max(pacing.max_fps);
            self.clock.set_paced(pacing.paced);
        }
        // A display that is given another refresh sends no event: it is asked again at times.
        const DISPLAY_LASTS: Duration = Duration::from_secs(1);
        if self
            .display_at
            .is_none_or(|at| at.elapsed() >= DISPLAY_LASTS)
        {
            self.display_at = Some(Instant::now());
            self.millihertz = crate::frames::display_millihertz(&self.surf.window);
            self.clock.set_refresh(self.millihertz);
            if let Some(link) = &mut self.link {
                link.follow(&self.surf.window);
            }
        }
        if self.surf.set_frame_latency(crate::frames::frame_latency(
            self.millihertz,
            self.queue.wants_two(),
        )) {
            self.surf.renderer.invalidate();
        }
    }

    /// Tells the scene the languages the person prefers when they are not the ones it was last
    /// told.
    fn sync_locales(&mut self) {
        let now = crate::locale::preferred();
        if now != self.locales {
            self.scene.borrow_mut().set_locales(&now);
            self.locales = now;
            self.surf.renderer.invalidate();
            self.surf.window.request_redraw();
        }
    }

    /// Reads the settings the system keeps (larger text, contrast, transparency, accent colour)
    /// and tells the scene when they changed.
    fn sync_system(&mut self) {
        self.sync_locales();
        let now = settings::read();
        if now != self.system {
            self.system = now;
            let mut scene = self.scene.borrow_mut();
            scene.set_system(now);
            if now.reduce_transparency != self.transparency_reduced {
                self.transparency_reduced = now.reduce_transparency;
                scene.set_materials(chrome_sys::materials_supported(), now.reduce_transparency);
                self.regions.clear();
            }
            drop(scene);
            // A screen that shows Display P3 is drawn for in it.
            self.surf.set_wide_color(now.wide_color);
            self.surf.renderer.invalidate();
            self.surf.window.request_redraw();
        }
    }

    /// Brings the window's size limits, its translucent surfaces and its reported state up to date
    /// with the scene.
    fn sync_chrome(&mut self) {
        let limits = self.scene.borrow().limits();
        if limits != self.limits {
            self.limits = limits;
            let window = &self.surf.window;
            let logical = |s: Size| winit::dpi::LogicalSize::new(f64::from(s.w), f64::from(s.h));
            window.set_min_inner_size(limits.min.map(logical));
            window.set_max_inner_size(limits.max.map(logical));
            self.native_aspect = chrome_sys::set_aspect(window, limits.aspect);
        }
        let regions = self.scene.borrow_mut().materials();
        if regions != self.regions {
            self.regions = regions;
            if self
                .materials
                .apply(&self.surf.window, &self.regions, self.transparency_reduced)
            {
                self.surf.set_transparent(true);
                self.surf.window.request_redraw();
            }
        }
        // Asking takes longer than many a frame, and what changes comes with an event.
        const INFO_LASTS: Duration = Duration::from_millis(100);
        if self.info_at.is_none_or(|at| at.elapsed() >= INFO_LASTS) {
            self.sync_info();
        }
    }

    /// What the window is now, as the system says.
    fn info(&self) -> WindowInfo {
        let window = &self.surf.window;
        let fullscreen = window.fullscreen().is_some();
        let (pw, ph) = self.surf.size();
        let scale = self.scale;
        let monitor = window.current_monitor();
        let position = window.outer_position().ok().and_then(|p| {
            let origin = monitor.as_ref()?.position();
            Some(Point::new(
                (p.x - origin.x) as f32 / scale,
                (p.y - origin.y) as f32 / scale,
            ))
        });
        let (safe_area, keyboard) = window_insets(window, scale);
        WindowInfo {
            safe_area,
            keyboard,
            fullscreen,
            // A window that cannot be resized cannot be zoomed, and asking macOS makes it
            // resizable and fixed again, a round trip to the window server on every frame.
            // The same with one that has no frame, where each round trip also brings an event
            // that asks again, without end.
            zoomed: window.is_resizable()
                && !(cfg!(target_os = "macos") && self.options.borderless)
                && window.is_maximized(),
            minimised: window.is_minimized().unwrap_or(false),
            focused: self.focused,
            inset: if fullscreen {
                chrome::Inset::default()
            } else {
                chrome_sys::inset(window, &self.options)
            },
            size: Size::new(pw as f32 / scale, ph as f32 / scale),
            position,
            display: monitor.and_then(|m| m.name()),
        }
    }

    /// Tells the scene what the window is, when that changed.
    fn sync_info(&mut self) {
        let now = Instant::now();
        self.info_at = Some(now);
        let info = self.info();
        self.kept.see(&info, now);
        if self.info.as_ref() != Some(&info) {
            self.info = Some(info.clone());
            self.scene.borrow_mut().window_info(info);
            self.surf.window.request_redraw();
        }
    }

    /// Keeps the shape the scene asked for where the system cannot: the height follows the width.
    fn keep_aspect(&mut self) {
        if self.native_aspect || self.limits.aspect.is_none() {
            return;
        }
        let (pw, ph) = self.surf.size();
        let now = Size::new(pw as f32 / self.scale, ph as f32 / self.scale);
        let want = self.limits.fit(now);
        if (want.w - now.w).abs() >= 1.0 || (want.h - now.h).abs() >= 1.0 {
            let _ = self
                .surf
                .window
                .request_inner_size(winit::dpi::LogicalSize::new(
                    f64::from(want.w),
                    f64::from(want.h),
                ));
        }
    }

    /// Tells the scene the window's logical size.
    fn sync_size(&mut self) {
        let (pw, ph) = self.surf.size();
        let scale = self.scale;
        self.scene
            .borrow_mut()
            .resize(Size::new(pw as f32 / scale, ph as f32 / scale), scale);
    }

    /// Restarts frame timing after the old renderer was replaced.
    fn gpu_rebuilt(&mut self) {
        self.released = false;
        self.last_tick = None;
        self.clock.reset_phase();
        self.sync_pacing();
    }

    /// Whether the frame asked for has to wait for the display's next refresh, which then calls
    /// for it: input comes more often than that, and a frame nobody sees costs what any does.
    fn is_early(&mut self, now: Instant) -> bool {
        let called = std::mem::take(&mut self.called);
        let due = |at: Option<Instant>| at.is_some_and(|at| at <= now);
        if called || due(self.frame_at) || due(self.wake_at) || !self.pacing.paced {
            return false;
        }
        let near = self.clock.refresh() * 3 / 4;
        let early = self.drawn_at.is_some_and(|at| now - at < near) && self.surf.runs_ahead();
        let Some(link) = self.link.as_mut().filter(|_| early) else {
            return false;
        };
        link.run(true);
        self.owed = true;
        true
    }

    /// Draws the scene. False when that was put off.
    fn redraw(&mut self) -> bool {
        // A phone's app that is in the background draws nothing: its GPU work is refused.
        #[cfg(mobile)]
        {
            if self.suspended {
                return false;
            }
            self.tick_touch();
        }
        let now = Instant::now();
        if self.is_early(now) {
            return false;
        }
        // Text from an input method restarts a blink like any input: time before it does not
        // count towards the next.
        let typed = self.view.and_then(input::take_activity);
        self.arrival.keep(typed);
        if typed.is_some() && self.wake_at.is_some() {
            self.last_tick = None;
        }
        if let Some(last) = self.last_tick {
            let dt = now.duration_since(last).as_secs_f32();
            // A scene that slept until its next blink was not stalled: it gets the time it slept.
            let dt = if self.wake_at.is_some() {
                dt
            } else {
                dt.min(MAX_FRAME_SECONDS)
            };
            self.scene.borrow_mut().advance(dt);
        }
        // Text input and keys reach the scene without `after_input`, and may choose another
        // appearance.
        self.sync_appearance();
        self.wake_at = None;
        self.frame_at = None;
        self.released = false;
        let mut waited = Duration::ZERO;
        let mut unfinished = false;
        let before = self.drawn_at.replace(now);
        let (animating, settling, delay) = {
            let mut scene = self.scene.borrow_mut();
            let time_gpu = scene.wants_gpu_timing();
            let moving = scene.is_animating() || self.clock.steered(now);
            let new_glyphs = self.clock.new_glyphs(before, now).filter(|_| moving);
            let (list, fonts) = scene.frame();
            if let Some(mut report) = self.surf.draw(fonts, list, time_gpu, new_glyphs) {
                unfinished = self.surf.renderer.last_stats().unfinished;
                self.clock.drew(unfinished);
                report.input_ms = self
                    .arrival
                    .take()
                    .map(|at| at.elapsed().as_secs_f32() * 1e3);
                waited = Duration::from_secs_f32(report.wait_ms / 1e3);
                scene.drawn(report);
            }
            (
                scene.is_animating(),
                scene.is_settling(),
                scene.frame_delay(),
            )
        };
        self.trim.drawn(Instant::now());
        let mut by_link = false;
        let mut each_refresh = false;
        if animating {
            self.last_tick = Some(now);
            match delay {
                Some(delay) => self.wake_at = Some(now + Duration::from_secs_f32(delay)),
                None => {
                    // The display paces the frames: its link calls for the next at the next
                    // refresh, or the present waits for it; the loop paces them where the present
                    // does not wait. Motion nobody steers is held to the cap.
                    let later = Instant::now();
                    if settling {
                        self.clock.steer(later);
                    }
                    let in_step = self.surf.waits_at_present()
                        && (self.link.is_some() || !self.surf.runs_ahead());
                    let due = self.clock.next_frame(now, later, in_step);
                    each_refresh = in_step && due <= later;
                    if each_refresh {
                        let spent = (later - now).saturating_sub(waited);
                        self.queue.drawn(now, spent, self.clock.refresh());
                    }
                    if due > later {
                        self.frame_at = Some(due);
                    } else if in_step && self.link.is_some() {
                        by_link = true;
                    } else {
                        self.surf.window.request_redraw();
                    }
                }
            }
        } else {
            self.last_tick = None;
            self.clock.reset_phase();
        }
        if !each_refresh {
            self.queue.pause(!animating || delay.is_some());
        }
        // It is stopped at its next call when no frame is owed by then: input that goes on asks
        // for one before each.
        self.owed = by_link;
        if by_link && let Some(link) = &mut self.link {
            link.run(true);
        }
        if unfinished && !by_link && self.frame_at.is_none() {
            self.surf.window.request_redraw();
        }
        self.sync_pacing();
        self.sync_ime(false);
        self.sync_a11y();
        self.sync_wake();
        self.sync_chrome();
        self.sync_moving();
        true
    }

    /// A finger did something: the scene hears what a mouse would have done (see `touch`).
    #[cfg(mobile)]
    fn touch_event(&mut self, event: winit::event::Touch) {
        let at = Point::new(
            event.location.x as f32 / self.scale,
            event.location.y as f32 / self.scale,
        );
        let now = self.epoch.elapsed().as_secs_f64();
        let scene = Rc::clone(&self.scene);
        let actions = self.panel.touch(event.id, event.phase, at, now, |p| {
            scene.borrow().touch_drags(p)
        });
        self.run_touch(actions);
        self.note_arrival();
    }

    /// The clock of the fingers moved on: a long press that is due, the next step of a fling.
    #[cfg(mobile)]
    fn tick_touch(&mut self) {
        let actions = self.panel.tick(self.epoch.elapsed().as_secs_f64());
        self.run_touch(actions);
        if self.panel.flinging() {
            self.surf.window.request_redraw();
        }
    }

    /// Does what the fingers asked of the scene, in order, and arranges to be woken when the
    /// fingers next need the clock.
    #[cfg(mobile)]
    fn run_touch(&mut self, actions: Vec<touch::Action>) {
        use touch::Action;
        for action in &actions {
            let mut scene = self.scene.borrow_mut();
            match *action {
                Action::Move(at) => {
                    self.pointer = at;
                    scene.pointer_move(at);
                }
                Action::Down { at, clicks } => {
                    self.pointer = at;
                    scene.pointer_down(at, clicks, Mods::default());
                }
                Action::Up(at) => scene.pointer_up(at),
                Action::Leave => scene.pointer_leave(),
                Action::Context(at) => scene.context_click(at, Mods::default()),
                Action::Scroll { at, dx, dy } => {
                    scene.wheel_input(at, WheelDelta::Pixels(dx, dy), Mods::default());
                }
                Action::Gesture(ev) => {
                    scene.gesture(&ev);
                }
                Action::Haptic => crate::mobile::haptic_tick(),
            }
        }
        let now = self.epoch.elapsed().as_secs_f64();
        self.touch_at = self
            .panel
            .wake(now)
            .map(|seconds| Instant::now() + Duration::from_secs_f64(seconds));
        if !actions.is_empty() {
            self.after_input();
        }
    }

    /// Arranges to wake up when the scene has something due after a pause, and to pass it the
    /// real time that went by until then.
    fn sync_wake(&mut self) {
        let Some(delay) = self.scene.borrow().wake_delay() else {
            return;
        };
        let now = Instant::now();
        let at = now + Duration::from_secs_f32(delay.max(0.001));
        self.wake_at = Some(self.wake_at.map_or(at, |w| w.min(at)));
        self.last_tick.get_or_insert(now);
    }

    /// Gives an attached assistive tool what changed in the tree, and arranges to wake up for
    /// a change that comes with time. The time it waits is on the scene's clock, which moves
    /// only as frames pass it real time, so a frame is asked for when it is due.
    fn sync_a11y(&mut self) {
        let mut scene = self.scene.borrow_mut();
        self.tool.push(&mut *scene, f64::from(self.scale));
        if let Some(delay) = scene.a11y_delay() {
            let now = Instant::now();
            let at = now + Duration::from_secs_f32(delay.max(0.001));
            self.wake_at = Some(self.wake_at.map_or(at, |w| w.min(at)));
            self.last_tick.get_or_insert(now);
        }
    }

    /// How long ago the scene was last told the time.
    fn slept(&self) -> Duration {
        self.last_tick.map_or(Duration::ZERO, |last| last.elapsed())
    }

    /// Before input: a scene that sleeps until a set time (a blink, scroll bars about to fade)
    /// gets the time it slept, so that it counts however often input comes, and what the input
    /// starts begins at its start.
    fn catch_up(&mut self) {
        let slept = self.slept();
        if self.wake_at.is_none() || slept < CATCH_UP {
            return;
        }
        let mut scene = self.scene.borrow_mut();
        // The frames of a motion tell it the time.
        if !scene.is_animating() || scene.frame_delay().is_some() {
            self.last_tick = self.last_tick.map(|last| last + slept);
            scene.advance(slept.as_secs_f32());
        }
    }

    /// After input: the pointer shape follows the scene, and a frame is asked for only when
    /// the scene has something new to draw. Only such input steers motion (lifts the cap on
    /// motion nobody steers): a pointer passing over things that do not answer it is not
    /// following anything on screen.
    fn after_input(&mut self) {
        self.start_drag_out();
        self.sync_appearance();
        let cursor = self.scene.borrow().cursor();
        if cursor != self.cursor {
            self.cursor = cursor;
            self.surf.window.set_cursor(icon(cursor));
        }
        let dirty = self.scene.borrow().is_dirty();
        if dirty {
            self.clock.steer(Instant::now());
            // What came in may start a motion, which has no time behind it: a sleep that
            // `catch_up` did not count is not counted.
            if self.wake_at.is_some() && self.slept() >= CATCH_UP {
                self.last_tick = None;
            }
            // While the display link calls for frames, its next tick draws this.
            if self.link.as_ref().is_some_and(|l| l.running()) {
                self.owed = true;
            } else {
                self.surf.window.request_redraw();
            }
        }
        self.sync_ime(true);
        self.sync_a11y();
        self.sync_wake();
        // The system is asked about the window only when there is something to tell it: a mouse can
        // send a thousand moves a second.
        if dirty {
            self.sync_chrome();
        }
    }

    /// `after_input`, for what the person did: what it changed is timed to the frame that shows it.
    fn after_person(&mut self) {
        self.note_arrival();
        self.after_input();
    }

    fn note_arrival(&self) {
        if self.scene.borrow().is_dirty() {
            self.arrival.note();
        }
    }

    /// Starts the system's drag when the scene says the person took something out of the window.
    fn start_drag_out(&mut self) {
        let out = self.scene.borrow_mut().drag_out();
        #[cfg(not(target_family = "wasm"))]
        if let Some(out) = out {
            crate::dragout::start(&self.surf.window, &out, self.scale);
        }
        // A page's drag is the browser's (`web::dragout`).
        #[cfg(target_family = "wasm")]
        drop(out);
    }

    /// The input method is on while a field that takes text has the focus, and told where the
    /// caret is. Marked text that the scene dropped because of the pointer (`from_input`) is
    /// dropped by the input method too.
    fn sync_ime(&mut self, from_input: bool) {
        let (area, marked) = {
            let mut scene = self.scene.borrow_mut();
            (scene.ime_cursor_rect(), scene.ime_marked_range().is_some())
        };
        if let Some(view) = self.view {
            input::set_enabled(view, area.is_some());
            if from_input && self.marked && !marked {
                input::discard_marked(view);
            }
        }
        #[cfg(target_family = "wasm")]
        if let Some(page) = &self.page {
            page.set_text_enabled(area.is_some());
            if from_input && self.marked && !marked {
                page.discard_marked();
            }
        }
        self.marked = marked;
        if area != self.ime {
            self.ime = area;
            if let Some(view) = self.view {
                input::invalidate_coordinates(view, area);
            }
            #[cfg(target_family = "wasm")]
            if let (Some(page), Some(area)) = (&self.page, area) {
                page.place_text(area);
            }
        }
    }

    /// Tells the scene what happened to the files dragged over the window in this turn of the
    /// loop: that they came in or the pointer moved, that they were dropped, or that the drag
    /// ended. True while a drag is going on and the pointer is to be looked at again soon.
    fn sync_files(&mut self) -> bool {
        let at = crate::files::pointer_in(&self.surf.window).unwrap_or(self.pointer);
        if !self.dropped.is_empty() {
            let paths = std::mem::take(&mut self.dropped);
            self.hovering = Hovering::default();
            self.scene.borrow_mut().files_dropped(paths, at);
            self.after_input();
            return false;
        }
        if !self.hovering.active {
            return false;
        }
        if self.hovering.fresh || self.hovering.at != Some(at) {
            self.hovering.fresh = false;
            self.hovering.at = Some(at);
            self.scene.borrow_mut().files_over(&self.hovering.paths, at);
            self.after_input();
        }
        true
    }

    /// Whether the pointer is on the system's title bar over a full-size content: the one place
    /// where the system would move the window from a press on what the scene drew.
    fn in_title_band(&self) -> bool {
        cfg!(target_os = "macos")
            && self.hovered
            && self.options.title_bar.is_full_size()
            && self.pointer.y <= chrome_sys::inset(&self.surf.window, &self.options).height
    }

    /// On its title bar, lets the system move the window only while the pointer is over the
    /// scene's own (`El::titlebar`): a press on a tab or a button drawn there is that element's,
    /// and the window stays where it is. The system may act on a press before the scene hears of
    /// it, so this is kept true ahead of one: as the pointer moves, and as a frame changes what
    /// is under it. Everywhere else the window is left movable, since the system does not bring
    /// back an unmovable one when a display goes away.
    fn sync_moving(&mut self) {
        let on = !self.in_title_band() || self.scene.borrow_mut().drag_region_at(self.pointer);
        // A tab dragged along the bar is not to hand the window over on the way.
        if on && !self.system_moves && chrome_sys::button_held() {
            return;
        }
        self.let_system_move(on);
    }

    fn let_system_move(&mut self, on: bool) {
        if on != self.system_moves {
            self.system_moves = on;
            chrome_sys::set_movable(&self.surf.window, on);
        }
    }

    /// How many presses in a row this one is.
    fn count_click(&mut self) -> u8 {
        let now = Instant::now();
        let interval = self
            .scene
            .borrow()
            .double_click_seconds()
            .or(self.system.double_click_seconds)
            .unwrap_or(MULTI_CLICK_SECONDS);
        let clicks = match self.last_click {
            Some((at, p, n))
                if now.duration_since(at).as_secs_f32() <= interval
                    && (p.x - self.pointer.x).abs() <= MULTI_CLICK_SLOP
                    && (p.y - self.pointer.y).abs() <= MULTI_CLICK_SLOP =>
            {
                n.saturating_add(1)
            }
            _ => 1,
        };
        self.last_click = Some((now, self.pointer, clicks));
        clicks
    }

    /// The earliest moment the window is to be woken, for a frame it can draw or its idle trim.
    /// While motion is paced (`frame_at`), its next frame serves what else falls due shortly
    /// before it (a blink, a timer): waking for that as well would draw a frame between two of
    /// the motion's, past the cap. What falls due longer before it (under a low ceiling) is
    /// woken for, so a tooltip's delay is not stretched by a frame of a few a second.
    fn deadline(&self, can_draw: bool) -> Option<Instant> {
        #[cfg(mobile)]
        let touch = self.touch_at;
        #[cfg(not(mobile))]
        let touch = None;
        let draw = self.draws_at().filter(|_| can_draw);
        [draw, self.trim.deadline(), touch]
            .into_iter()
            .flatten()
            .min()
    }

    /// When the next frame is due that time brings.
    fn draws_at(&self) -> Option<Instant> {
        /// The longest a wake waits for the next frame of paced motion: a frame of 30 a second.
        const SERVED_WITHIN: Duration = Duration::from_millis(34);
        match (self.frame_at, self.wake_at) {
            (Some(frame), Some(wake)) if frame.saturating_duration_since(wake) > SERVED_WITHIN => {
                Some(wake)
            }
            (Some(frame), _) => Some(frame),
            (None, wake) => wake,
        }
    }
}

impl Host {
    /// Opens the window `id` of logical `size` showing `scene`, which is then told what it needs
    /// to run (`attach`, `attach_windows`, the appearance, reduced motion, its size). A window
    /// with this id that is open already is left as it is.
    fn open(
        &mut self,
        el: &ActiveEventLoop,
        id: WindowId,
        title: &str,
        size: Size,
        scene: &SharedScene,
    ) -> Result<(), String> {
        if self.ids.contains_key(&id) {
            return Ok(());
        }
        let options = scene.borrow().window_options();
        let displays: Vec<chrome::Display> = el
            .available_monitors()
            .map(|m| chrome::Display {
                name: m.name().unwrap_or_default(),
                origin: (m.position().x, m.position().y),
                size: (m.size().width, m.size().height),
                scale: m.scale_factor(),
            })
            .collect();
        let remembered = options.remember.as_deref().and_then(|name| {
            let saved = chrome::load(&chrome::store_path(&self.app_dir())?, name)?;
            chrome::place_saved(&saved, &displays)
        });
        let attrs = Window::default_attributes()
            .with_title(title)
            .with_decorations(!options.borderless)
            .with_resizable(options.resizable)
            .with_active(options.activating)
            .with_visible(false);
        // The size of a window in a page is the canvas's, which the page's style gives.
        #[cfg(not(target_family = "wasm"))]
        let attrs = {
            let (w, h) = remembered
                .as_ref()
                .map_or((f64::from(size.w), f64::from(size.h)), |p| {
                    (f64::from(p.size.0), f64::from(p.size.1))
                });
            let attrs = attrs.with_inner_size(winit::dpi::LogicalSize::new(w, h));
            match &remembered {
                Some(p) => attrs.with_position(p.corner(cfg!(target_os = "macos"))),
                None => attrs,
            }
        };
        #[cfg(target_os = "macos")]
        let attrs = {
            use winit::platform::macos::WindowAttributesExtMacOS;
            let bar = options.title_bar;
            attrs
                .with_titlebar_transparent(bar != chrome::TitleBar::Standard)
                .with_title_hidden(bar != chrome::TitleBar::Standard)
                .with_fullsize_content_view(bar.is_full_size())
        };
        #[cfg(target_family = "wasm")]
        let _ = size;
        #[cfg(target_family = "wasm")]
        let (attrs, mut canvas) = {
            use winit::platform::web::WindowAttributesExtWebSys;
            let canvas = self
                .canvas
                .take()
                .ok_or("a page has one canvas, and it is in use")?;
            (attrs.with_canvas(Some(canvas.canvas.clone())), canvas)
        };
        let window = Arc::new(
            panel::made_as(&options, || el.create_window(attrs))
                .map_err(|e| format!("cannot create the window: {e}"))?,
        );
        // macOS took the position for the content's: the title bar went above it.
        #[cfg(target_os = "macos")]
        if let Some(p) = &remembered {
            window.set_outer_position(p.corner(true));
        }
        if let Some(icon) = &options.app_icon {
            set_window_icon(&window, Some(icon));
            if id == WindowId::MAIN {
                dock::set_app_icon(Some(icon));
            }
        }
        // Every window draws with the device made for the first.
        #[cfg(not(target_family = "wasm"))]
        let surf = match &self.gpu {
            Some(gpu) => Surf::new(gpu, window.clone(), gpu.surface(&window)?)?,
            None => {
                let (gpu, surface) = Gpu::with_window(&window)?;
                let surf = Surf::new(&gpu, window.clone(), surface)?;
                self.gpu = Some(gpu);
                surf
            }
        };
        // In a page the device was made before the event loop, for the canvas.
        #[cfg(target_family = "wasm")]
        let surf = {
            let gpu = self.gpu.as_ref().ok_or("the GPU is not ready")?;
            Surf::new(
                gpu,
                window.clone(),
                canvas.surface.take().ok_or("no surface")?,
            )?
        };
        // The adapter is made while the window is not yet shown.
        let tool = Tool::new(el, &window, self.proxy.clone());
        let winit_id = window.id();
        let scale = window.scale_factor() as f32;
        let reduced = system::reduce_motion();
        // The system's, asked before the window gets the appearance the scene chose.
        let dark_now = window_dark(&window);
        let appearance = scene.borrow().appearance();
        if let Some(d) = appearance {
            window.set_theme(Some(if d { Theme::Dark } else { Theme::Light }));
        }
        let shared_fonts = (id != WindowId::MAIN)
            .then(|| {
                self.main
                    .scene
                    .try_borrow_mut()
                    .ok()
                    .and_then(|mut main| main.shared_fonts())
            })
            .flatten();
        {
            let proxy = self.proxy.clone();
            let mut scene = scene.borrow_mut();
            if let Some(fonts) = shared_fonts {
                scene.share_fonts(fonts);
            }
            scene.attach(Arc::new(move || {
                drop(proxy.send_event(HostEvent::Wake(id)));
            }));
            scene.attach_windows(self.windows.clone());
            scene.set_dark(dark_now);
            scene.set_reduced_motion(reduced);
            // What other threads sent while the window was not open is taken in now.
            scene.poll();
        }
        let view = input::install(&window, Rc::clone(scene));
        if view.is_none() {
            eprintln!("weft: the window's view is not the one expected: no input methods");
        }
        #[cfg(target_family = "wasm")]
        let page = match web::Page::attach(&window, scene, view, &self.proxy, id) {
            Ok(page) => Some(page),
            Err(e) => {
                web::warn(&format!("weft: no clipboard, files or text input: {e}"));
                None
            }
        };
        let mut win = Win {
            id,
            scene: Rc::clone(scene),
            surf,
            scale,
            tool,
            view,
            #[cfg(target_family = "wasm")]
            page,
            pointer: Point::ZERO,
            mods: Mods::default(),
            focused: false,
            cursor: Cursor::Default,
            reduced,
            last_tick: None,
            drawn_at: None,
            arrival: Arrival::default(),
            wake_at: None,
            frame_at: None,
            clock: FrameClock::default(),
            queue: FrameQueue::default(),
            link: {
                let proxy = self.proxy.clone();
                crate::frames::DisplayLink::new(move || {
                    drop(proxy.send_event(HostEvent::Frame(id)));
                })
            },
            owed: false,
            called: false,
            pacing: Pacing::default(),
            system: SystemSettings::default(),
            locales: Vec::new(),
            released: false,
            last_click: None,
            secondary: false,
            hovered: false,
            system_moves: true,
            #[cfg(not(mobile))]
            touches: Touches::default(),
            #[cfg(mobile)]
            panel: touch::Panel::default(),
            #[cfg(mobile)]
            epoch: Instant::now(),
            #[cfg(mobile)]
            touch_at: None,
            #[cfg(mobile)]
            suspended: false,
            dark: dark_now,
            ime: None,
            trim: IdleTrim::default(),
            marked: false,
            hovering: Hovering::default(),
            dropped: Vec::new(),
            appearance,
            options: options.clone(),
            materials: Materials::default(),
            regions: Vec::new(),
            transparency_reduced: settings::read().reduce_transparency,
            limits: Limits::default(),
            native_aspect: false,
            info: None,
            kept: chrome::Kept::default(),
            info_at: None,
            display_at: None,
            millihertz: None,
        };
        win.scene
            .borrow_mut()
            .set_materials(chrome_sys::materials_supported(), win.transparency_reduced);
        win.system = settings::read();
        win.surf.set_wide_color(win.system.wide_color);
        win.scene.borrow_mut().set_system(win.system);
        win.sync_locales();
        win.sync_pacing();
        win.sync_size();
        panel::prepare(&window, &options, remembered.is_some());
        chrome_sys::place_buttons(&window, &options);
        if remembered.as_ref().is_some_and(|p| p.zoomed) {
            // The frame it goes back to is seen before the zoom takes it.
            let info = win.info();
            win.kept.see(&info, Instant::now());
            window.set_maximized(true);
        }
        win.sync_info();
        window.set_visible(true);
        window.request_redraw();
        self.ids.insert(id, winit_id);
        self.wins.insert(winit_id, win);
        #[cfg(target_family = "wasm")]
        drop(
            self.proxy
                .send_event(HostEvent::Page(web::PageEvent::Focus(web::has_focus()))),
        );
        Ok(())
    }

    /// Closes the window the system calls `winit_id`: it is taken off the screen, its adapter,
    /// surface and text input are let go, and then its scene is told. Other windows go on.
    fn close(&mut self, winit_id: WinitId) {
        let Some(mut win) = self.wins.remove(&winit_id) else {
            return;
        };
        let info = win.info();
        win.kept.see(&info, Instant::now());
        if win.id == WindowId::MAIN {
            // The window comes back as large as it was left, out of full screen.
            self.main.size = win.kept.size().unwrap_or(info.size);
        }
        if let Some(name) = &win.options.remember
            && let Some(saved) = win.kept.saved(name)
            && let Some(path) = chrome::store_path(&self.app_dir())
            && let Err(e) = chrome::store(&path, saved)
        {
            eprintln!("weft: cannot save the place of the window: {e}");
        }
        self.ids.remove(&win.id);
        if self.key == Some(winit_id) {
            self.key = None;
        }
        let Win {
            scene,
            surf,
            tool,
            view,
            ..
        } = win;
        if let Some(view) = view {
            input::uninstall(view);
        }
        // Where the accessibility adapter has nothing to release (the web), this drops nothing.
        #[allow(clippy::drop_non_drop)]
        drop(tool);
        surf.window.set_visible(false);
        drop(surf);
        scene.borrow_mut().closed();
    }

    /// Does what scenes asked for about windows, in the order they asked, and ends the run when
    /// no window is left. A scene told that its window closed may ask again, so this goes on
    /// until nothing is asked.
    fn apply_windows(&mut self, el: &ActiveEventLoop) {
        loop {
            let commands = self.windows.take();
            if commands.is_empty() {
                break;
            }
            for command in commands {
                match command {
                    WindowCommand::Open {
                        id,
                        title,
                        size,
                        scene,
                    } => {
                        if self.ids.contains_key(&id) {
                            continue;
                        }
                        if let Err(e) = self.open(el, id, &title, size, &scene) {
                            eprintln!("weft: cannot open window {}: {e}", id.0);
                            scene.borrow_mut().closed();
                        }
                    }
                    WindowCommand::Close(id) => {
                        if let Some(winit_id) = self.ids.get(&id).copied() {
                            self.close(winit_id);
                        }
                    }
                    WindowCommand::Front(id) => self.bring_forward(el, id),
                    WindowCommand::Badge(label) => dock::set_badge(label.as_deref()),
                    WindowCommand::Title(id, title) => {
                        if let Some(win) = self.win_of(id) {
                            win.surf.window.set_title(&title);
                            win.keep_buttons();
                        }
                    }
                    WindowCommand::RepresentedFile(id, path, edited) => {
                        if let Some(win) = self.win_of(id) {
                            panel::represented_file(&win.surf.window, path.as_deref(), edited);
                            win.keep_buttons();
                        }
                    }
                    WindowCommand::AppIcon(icon) => {
                        dock::set_app_icon(icon.as_ref());
                        for win in self.wins.values() {
                            set_window_icon(&win.surf.window, icon.as_ref());
                        }
                    }
                    WindowCommand::Quit => self.request_quit(QuitReason::User),
                    WindowCommand::Minimise(id) => {
                        if let Some(win) = self.win_of(id) {
                            win.surf.window.set_minimized(true);
                        }
                    }
                    WindowCommand::Zoom(id) => {
                        if let Some(win) = self.win_of(id) {
                            let window = &win.surf.window;
                            window.set_maximized(!window.is_maximized());
                        }
                    }
                    WindowCommand::FullScreen(id, on) => {
                        if let Some(win) = self.win_of(id) {
                            win.surf.window.set_fullscreen(
                                on.then_some(winit::window::Fullscreen::Borderless(None)),
                            );
                        }
                    }
                    WindowCommand::Center(id) => {
                        if let Some(win) = self.win_of(id) {
                            panel::center(&win.surf.window);
                        }
                    }
                }
            }
        }
        if self.life.should_exit(self.wins.len()) {
            el.exit();
        }
    }

    /// The open window the app calls `id`.
    fn win_of(&mut self, id: WindowId) -> Option<&mut Win> {
        let winit_id = self.ids.get(&id)?;
        self.wins.get_mut(winit_id)
    }

    /// The folder name the application's own files are kept under: its identifier when it set
    /// one, else its name.
    fn app_dir(&self) -> String {
        crate::appid::app_id().unwrap_or_else(|| {
            self.app
                .chars()
                .map(|c| if c.is_alphanumeric() { c } else { '-' })
                .collect()
        })
    }

    /// Asks the first scene whether the application may quit, and ends the run when it may.
    fn request_quit(&mut self, reason: QuitReason) {
        let allowed = self
            .main
            .scene
            .try_borrow_mut()
            .map_or(true, |mut scene| scene.quit_requested(reason));
        if allowed {
            self.life.quit();
        }
    }

    /// The person asked to close the window: it closes unless its scene keeps it open.
    fn close_asked(&mut self, winit_id: WinitId) {
        let allowed = self.wins.get(&winit_id).is_none_or(|win| {
            win.scene
                .try_borrow_mut()
                .map_or(true, |mut s| s.close_requested())
        });
        if allowed {
            self.close(winit_id);
        }
    }

    /// Opens the main window again, when the application is running and it is not open.
    fn reopen_main(&mut self, el: &ActiveEventLoop) {
        if !self
            .life
            .reopen_main(self.ids.contains_key(&WindowId::MAIN))
        {
            return;
        }
        let (title, size, scene) = (
            self.main.title.clone(),
            self.main.size,
            Rc::clone(&self.main.scene),
        );
        if let Err(e) = self.open(el, WindowId::MAIN, &title, size, &scene) {
            eprintln!("weft: cannot open the main window: {e}");
            scene.borrow_mut().closed();
        }
    }

    /// Brings what belongs to the application (its lifetime, the menu bar, the status item) up
    /// to date with the first scene, which owns them whether or not its window is open.
    fn sync_app(&mut self) {
        let Ok(mut scene) = self.main.scene.try_borrow_mut() else {
            return;
        };
        self.life.set_policy(scene.lifetime());
        if let Some(bar) = scene.app_menu() {
            self.app.clone_from(&bar.app);
            menu::install(&bar);
        }
        if let Some(menu) = scene.dock_menu() {
            dock::set_menu(Some(&menu).filter(|m| !m.is_empty()), &self.app);
        }
        if let Some(tray) = scene.tray() {
            if !tray.visible {
                self.status = None;
            } else if let Some(item) = &mut self.status {
                item.update(&tray, &self.app);
            } else {
                self.status = StatusItem::new(&tray, &self.app);
            }
        }
    }

    /// An item of the menu was chosen, by its number or by its chord. The standard items that
    /// macOS answers itself are answered here elsewhere.
    fn menu_item(&mut self, id: u32) {
        #[cfg(not(target_os = "macos"))]
        if let Some(item) = menu::standard_of(id) {
            self.standard(item);
            return;
        }
        self.menu_chosen(id);
    }

    /// Does what a standard item says to the window that has the keys.
    #[cfg(not(target_os = "macos"))]
    fn standard(&mut self, item: menu::Standard) {
        use menu::Standard;
        match item {
            Standard::Quit => self.request_quit(QuitReason::User),
            Standard::CloseWindow => {
                if let Some(key) = self.key {
                    self.close_asked(key);
                }
            }
            _ => {
                let Some(win) = self.key.and_then(|k| self.wins.get_mut(&k)) else {
                    return;
                };
                let window = Arc::clone(&win.surf.window);
                match item {
                    Standard::Minimise => window.set_minimized(true),
                    Standard::Zoom => window.set_maximized(!window.is_maximized()),
                    Standard::EnterFullScreen => window.set_fullscreen(match window.fullscreen() {
                        Some(_) => None,
                        None => Some(winit::window::Fullscreen::Borderless(None)),
                    }),
                    _ => {
                        if let Some(command) = item.edit() {
                            win.scene.borrow_mut().edit(command);
                            win.after_input();
                        }
                    }
                }
            }
        }
    }

    /// An item of the menu bar or the status item's menu was chosen: the window that has the keys
    /// is offered the chord of the item, and the first scene does what it stands for when that
    /// window has no shortcut for it (see `route_menu`). A status item's menu is the
    /// application's: it goes to the first scene whatever has the keys.
    fn menu_chosen(&mut self, id: u32) {
        let key = self
            .key
            .and_then(|k| self.wins.get(&k))
            .map(|w| Rc::clone(&w.scene));
        let chord = menu::chord_of(id);
        let target = route_menu(key.as_ref(), &self.main.scene, id, chord.as_ref());
        let told = match target {
            MenuTarget::KeyWindow => self.key,
            MenuTarget::Main => self.ids.get(&WindowId::MAIN).copied(),
        };
        if let Some(win) = told.and_then(|w| self.wins.get_mut(&w)) {
            win.after_input();
        }
    }

    /// Brings the window `id` forward (`front::steps`): the main window is opened again when it
    /// is closed and the application runs on. A window the host has none for is ignored.
    fn bring_forward(&mut self, el: &ActiveEventLoop, id: WindowId) {
        let Some(winit_id) = self.ids.get(&id).copied() else {
            if id == WindowId::MAIN {
                self.reopen_main(el);
            }
            return;
        };
        let Some(win) = self.wins.get(&winit_id) else {
            return;
        };
        let state = WindowState {
            open: true,
            minimised: win.surf.window.is_minimized().unwrap_or(false),
            app_active: front::app_active(),
            key: self.key == Some(winit_id),
            activating: win
                .scene
                .try_borrow()
                .is_ok_and(|scene| scene.window_options().activating),
        };
        front::apply(&win.surf.window, &front::steps(state));
    }

    /// The window `id` gained or lost the keys.
    fn focus_changed(&mut self, el: &ActiveEventLoop, id: WinitId, focused: bool) {
        let Some(win) = self.wins.get_mut(&id) else {
            return;
        };
        // winit says of every new window that it has no focus: nothing was lost by that, and a
        // panel that closes when it loses the focus stays open.
        if !focused && !win.focused {
            return;
        }
        if focused {
            win.sync_reduced_motion();
            win.sync_system();
            #[cfg(mobile)]
            win.sync_dark();
            self.key = Some(id);
        } else if self.key == Some(id) {
            self.key = None;
        }
        win.focused = focused;
        win.info_at = None;
        win.scene.borrow_mut().focus_changed(focused);
        win.after_input();
        self.apply_windows(el);
    }

    /// What the page says, for its one window.
    #[cfg(target_family = "wasm")]
    fn page_event(&mut self, el: &ActiveEventLoop, event: web::PageEvent) {
        use web::PageEvent;
        let Some(id) = self.ids.get(&WindowId::MAIN).copied() else {
            return;
        };
        let Some(win) = self.wins.get_mut(&id) else {
            return;
        };
        match event {
            PageEvent::Focus(focused) => self.focus_changed(el, id, focused),
            PageEvent::A11y(event) => {
                let scale = f64::from(win.scale);
                win.tool.page(&mut *win.scene.borrow_mut(), event, scale);
                win.after_input();
            }
            PageEvent::Media => win.sync_scheme(),
        }
    }

    /// Makes the device again when the GPU took it away (a driver reset, a removed or switched
    /// GPU): each window gets a new surface and renderer on it and is drawn again whole. What
    /// the scenes hold is not touched, so the windows come back as they were. A device that
    /// cannot be made again ends the run with that said.
    #[cfg(not(target_family = "wasm"))]
    fn recover_gpu(&mut self, el: &ActiveEventLoop) -> bool {
        let Some(gpu) = self.gpu.as_mut().filter(|gpu| gpu.is_lost()) else {
            return true;
        };
        let probe = self
            .wins
            .values()
            .next()
            .and_then(|w| gpu.bare_surface(&w.surf.window).ok());
        if let Err(e) = gpu.recover(probe.as_ref()) {
            self.error = Some(format!("the GPU was lost and cannot be made again: {e}"));
            el.exit();
            return false;
        }
        for win in self.wins.values_mut() {
            if let Err(e) = win.surf.rebuild(gpu) {
                self.error = Some(format!(
                    "the GPU was lost and the window cannot be drawn on the new one: {e}"
                ));
                el.exit();
                return false;
            }
            win.gpu_rebuilt();
        }
        true
    }

    /// Starts one request for a lost device. No frame can be drawn while the browser answers.
    #[cfg(target_family = "wasm")]
    fn recover_gpu(&mut self, _el: &ActiveEventLoop) -> bool {
        use winit::platform::web::WindowExtWebSys;

        if !matches!(self.recovery, WebRecovery::Ready) {
            return false;
        }
        let Some(gpu) = self.gpu.as_ref().filter(|gpu| gpu.is_lost()) else {
            return true;
        };
        if let Some(win) = self.wins.values().next() {
            let canvas = win
                .surf
                .window
                .canvas()
                .expect("the page's window has a canvas");
            let proxy = self.proxy.clone();
            let request = gpu.recover_canvas(canvas, web_gpu_wake(proxy.clone()));
            let result = Rc::new(Cell::new(None));
            self.recovery = WebRecovery::Pending(result.clone());
            wasm_bindgen_futures::spawn_local(async move {
                result.set(Some(request.await));
                drop(proxy.send_event(HostEvent::GpuChanged));
            });
        }
        false
    }

    /// Keeps the scene and replaces everything the canvas drew with.
    #[cfg(target_family = "wasm")]
    fn finish_gpu_recovery(&mut self) {
        let WebRecovery::Pending(result) = &self.recovery else {
            return;
        };
        let Some(result) = result.take() else {
            return;
        };
        match result.and_then(|(gpu, surface)| {
            if gpu.is_lost() {
                return Err("the replacement device was lost".into());
            }
            if let Some(win) = self.wins.values_mut().next() {
                win.surf.rebuild_on(&gpu, surface)?;
                win.gpu_rebuilt();
                win.surf.window.request_redraw();
            }
            self.gpu = Some(gpu);
            Ok(())
        }) {
            Ok(()) => self.recovery = WebRecovery::Ready,
            Err(e) => {
                self.recovery = WebRecovery::Failed;
                web::warn(&format!(
                    "weft: the GPU device was lost and could not be made again; reload the page to draw again: {e}"
                ));
            }
        }
    }

    /// The app is back in the foreground: Android gave the window a new screen to draw on, so its
    /// surface is made again, and the frame is drawn whole.
    #[cfg(mobile)]
    fn resume_windows(&mut self, el: &ActiveEventLoop) {
        for win in self.wins.values_mut() {
            if !std::mem::take(&mut win.suspended) {
                continue;
            }
            #[cfg(target_os = "android")]
            if let Some(gpu) = &self.gpu {
                if let Err(e) = win.surf.rebuild(gpu) {
                    self.error = Some(format!("the window's new screen cannot be drawn on: {e}"));
                    el.exit();
                    return;
                }
                let size = crate::gpu::surface_size(&win.surf.window);
                win.surf.resize(size.width, size.height);
                win.sync_size();
            }
            win.scene.borrow_mut().set_hidden(false);
            win.surf.renderer.invalidate();
            win.sync_info();
            win.surf.window.request_redraw();
        }
        let _ = el;
    }

    /// Draws the window and lets the self-drive know when it is the main window.
    fn redraw(&mut self, el: &ActiveEventLoop, winit_id: WinitId) {
        if !self.recover_gpu(el) {
            return;
        }
        let Some(win) = self.wins.get_mut(&winit_id) else {
            return;
        };
        if win.redraw()
            && win.id == WindowId::MAIN
            && let Some(drive) = &mut self.drive
        {
            drive.frame_drawn();
        }
    }

    /// Lets the self-drive send its next step into the main window, or end the run.
    fn drive_turn(&mut self, el: &ActiveEventLoop) {
        if !self.life.is_started() {
            return;
        }
        let Some(drive) = &mut self.drive else {
            return;
        };
        let Some(win) = self.ids.get(&WindowId::MAIN).and_then(|w| self.wins.get(w)) else {
            // The window it plays into is gone.
            self.drive = None;
            return;
        };
        match drive.turn(&win.surf.window) {
            Turn::Wait => {}
            Turn::Sent => win.surf.window.request_redraw(),
            Turn::Failed(e) => {
                self.error = Some(e);
                el.exit();
            }
            Turn::Finished => {
                if let Some(out) = drive.out.clone() {
                    let written = match win.scene.borrow_mut().tree_json() {
                        Some(json) => std::fs::write(&out, json)
                            .map_err(|e| format!("cannot write {}: {e}", out.display())),
                        None => Err("the scene has no tree to write".to_string()),
                    };
                    if let Err(e) = written {
                        self.error = Some(e);
                    }
                }
                self.drive = None;
                el.exit();
            }
        }
    }
}

impl ApplicationHandler<HostEvent> for Host {
    fn user_event(&mut self, el: &ActiveEventLoop, event: HostEvent) {
        match event {
            HostEvent::Access(event) => {
                // A window that was closed since the event was sent has nobody to tell.
                if let Some(win) = self.wins.get_mut(&event.window_id) {
                    let scale = f64::from(win.scale);
                    win.tool.handle(&mut *win.scene.borrow_mut(), event, scale);
                    win.after_input();
                }
            }
            HostEvent::Frame(id) => {
                if let Some(win) = self.ids.get(&id).and_then(|w| self.wins.get_mut(w))
                    && let Some(link) = &mut win.link
                {
                    link.taken();
                    if win.owed {
                        win.called = true;
                        win.surf.window.request_redraw();
                    } else {
                        link.run(false);
                    }
                }
            }
            HostEvent::Wake(id) => {
                let win = self.ids.get(&id).and_then(|w| self.wins.get_mut(w));
                if let Some(win) = win {
                    win.catch_up();
                    win.scene.borrow_mut().poll();
                    win.after_input();
                } else if id == WindowId::MAIN {
                    // The first scene lives on without its window: what other threads sent
                    // (a key of the system, a status item's answer) still reaches it.
                    if let Ok(mut scene) = self.main.scene.try_borrow_mut() {
                        scene.poll();
                    }
                }
            }
            HostEvent::Menu(id) => self.menu_item(id),
            #[cfg(target_os = "ios")]
            HostEvent::Insets => {
                for win in self.wins.values_mut() {
                    win.sync_info();
                }
            }
            HostEvent::Reopen => self.reopen_main(el),
            HostEvent::Settings => {
                for win in self.wins.values_mut() {
                    win.sync_reduced_motion();
                    win.sync_system();
                }
            }
            #[cfg(target_family = "wasm")]
            HostEvent::Page(event) => self.page_event(el, event),
            #[cfg(target_family = "wasm")]
            HostEvent::GpuChanged => self.finish_gpu_recovery(),
        }
        self.apply_windows(el);
    }

    fn new_events(&mut self, _el: &ActiveEventLoop, cause: StartCause) {
        // A wait that ended for the idle trim alone is no reason for a frame.
        if let StartCause::ResumeTimeReached {
            requested_resume, ..
        } = cause
        {
            for win in self.wins.values() {
                #[cfg(mobile)]
                let touch_due = win.touch_at.is_some_and(|at| at <= requested_resume);
                #[cfg(not(mobile))]
                let touch_due = false;
                if touch_due || win.draws_at().is_some_and(|at| at <= requested_resume) {
                    win.surf.window.request_redraw();
                }
            }
        }
    }

    /// While a scene waits for its next blink the loop sleeps until it is due, or until a
    /// window has been idle long enough to give back its spare GPU memory: whichever of the
    /// windows is first.
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        self.apply_windows(el);
        let can_draw = self.recover_gpu(el);
        self.sync_app();
        self.drive_turn(el);
        // What a phone does not tell the window: the room at its edges (Android's change with
        // the keyboard and the bars) and the text its keyboard's input connection holds.
        #[cfg(mobile)]
        for win in self.wins.values_mut().filter(|w| !w.suspended) {
            win.sync_info();
            if let Some(view) = win.view
                && input::sync(view)
            {
                win.after_input();
            }
        }
        let mut polling = false;
        for win in self.wins.values_mut() {
            polling |= win.sync_files();
            if win.trim.due(Instant::now()) {
                win.surf.trim_idle();
            }
        }
        // What a scene was told in this turn (files dropped on it) may have asked for windows.
        self.apply_windows(el);
        let mut deadline = self
            .wins
            .values()
            .filter_map(|win| win.deadline(can_draw))
            .min();
        if polling {
            let at = Instant::now() + DRAG_POLL;
            deadline = Some(deadline.map_or(at, |d| d.min(at)));
        }
        // Steps being played are looked at again soon: a frame, or time, ends the wait for the
        // next. What the windows wait for still comes when it is due.
        if self.drive.is_some() {
            let at = Instant::now() + Duration::from_millis(1);
            deadline = Some(deadline.map_or(at, |d| d.min(at)));
        }
        el.set_control_flow(match deadline {
            Some(at) => ControlFlow::WaitUntil(at),
            None => ControlFlow::Wait,
        });
    }

    /// A phone's app went to the background (Android destroys the window's surface, iOS forbids
    /// GPU work): nothing is drawn until it comes back, and what the GPU holds is given back.
    fn suspended(&mut self, _el: &ActiveEventLoop) {
        #[cfg(mobile)]
        for win in self.wins.values_mut() {
            win.suspended = true;
            let stopped = win.panel.stop();
            win.run_touch(stopped);
            // What came in before is not shown until the app is back.
            win.arrival.take();
            win.view.and_then(input::take_activity);
            win.scene.borrow_mut().set_hidden(true);
            win.surf.release();
            win.released = true;
        }
    }

    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.life.is_started() {
            #[cfg(mobile)]
            self.resume_windows(el);
            return;
        }
        let (title, size, scene) = (
            self.main.title.clone(),
            self.main.size,
            Rc::clone(&self.main.scene),
        );
        match self.open(el, WindowId::MAIN, &title, size, &scene) {
            Ok(()) => self.life.mark_started(),
            Err(e) => {
                #[cfg(target_family = "wasm")]
                web::report(&e);
                self.error = Some(e);
                el.exit();
            }
        }
    }

    /// The loop is over (the last window closed, an error, the application quits): the scenes
    /// of the windows still open are told, as for a window that closed.
    fn exiting(&mut self, _el: &ActiveEventLoop) {
        let open: Vec<WinitId> = self.wins.keys().copied().collect();
        for winit_id in open {
            self.close(winit_id);
        }
        if let Ok(mut scene) = self.main.scene.try_borrow_mut() {
            scene.finished();
        }
        lifetime::forget_quit_request();
    }

    fn window_event(&mut self, el: &ActiveEventLoop, id: WinitId, event: WindowEvent) {
        // The menu does not take the chords of its items off macOS: the host does.
        #[cfg(not(target_os = "macos"))]
        if let WindowEvent::KeyboardInput { event: press, .. } = &event
            && press.state == ElementState::Pressed
            && let Some(win) = self.wins.get(&id)
            && let Some(chord) = key_event(press, win.mods)
            && let Some(item) = menu::accelerator(&chord)
        {
            if !press.repeat {
                self.menu_item(item);
                self.apply_windows(el);
            }
            return;
        }
        let Some(win) = self.wins.get_mut(&id) else {
            return;
        };
        win.tool.process_event(&win.surf.window, &event);
        if matches!(
            event,
            WindowEvent::Resized(_)
                | WindowEvent::Moved(_)
                | WindowEvent::ScaleFactorChanged { .. }
                | WindowEvent::Occluded(_)
        ) {
            (win.info_at, win.display_at) = (None, None);
        }
        if !matches!(event, WindowEvent::RedrawRequested) {
            win.catch_up();
        }
        match event {
            WindowEvent::CloseRequested => {
                self.close_asked(id);
                self.apply_windows(el);
            }
            WindowEvent::Resized(reported) => {
                // The window of a phone is the whole screen: its size is not the part the system
                // keeps free (iOS reports that as the inner size).
                #[cfg(target_os = "ios")]
                let size = {
                    let _ = reported;
                    crate::gpu::surface_size(&win.surf.window)
                };
                #[cfg(not(target_os = "ios"))]
                let size = reported;
                #[cfg(mobile)]
                win.sync_dark();
                if win.surf.resize(size.width, size.height) {
                    win.sync_size();
                    win.keep_aspect();
                    chrome_sys::place_buttons(&win.surf.window, &win.options);
                    win.sync_info();
                    self.redraw(el, id);
                }
            }
            WindowEvent::Moved(_) => {
                win.sync_info();
                win.sync_pacing();
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                win.scale = scale_factor as f32;
                win.surf.renderer.invalidate();
                win.sync_size();
                win.sync_pacing();
                win.surf.window.request_redraw();
            }
            // A page's focus is the page's (`PageEvent::Focus`): the canvas loses it to the text
            // input while the window still has the keys.
            #[cfg(not(target_family = "wasm"))]
            WindowEvent::Focused(focused) => self.focus_changed(el, id, focused),
            WindowEvent::ThemeChanged(theme) => {
                win.keep_buttons();
                win.sync_reduced_motion();
                win.sync_system();
                win.dark = dark(theme);
                win.scene.borrow_mut().set_dark(dark(theme));
                win.surf.renderer.invalidate();
                win.surf.window.request_redraw();
            }
            WindowEvent::CursorMoved { position, .. } => {
                win.pointer =
                    Point::new(position.x as f32 / win.scale, position.y as f32 / win.scale);
                // While a button is held the moves go on outside the window.
                let (w, h) = win.surf.size();
                win.hovered = (0.0..=f64::from(w)).contains(&position.x)
                    && (0.0..=f64::from(h)).contains(&position.y);
                win.scene.borrow_mut().pointer_move(win.pointer);
                win.sync_moving();
                win.after_person();
            }
            WindowEvent::CursorLeft { .. } => {
                win.hovered = false;
                win.scene.borrow_mut().pointer_leave();
                win.sync_moving();
                win.after_person();
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => {
                match state {
                    ElementState::Pressed if win.mods.ctrl && !win.mods.cmd => {
                        win.secondary = true;
                        win.scene.borrow_mut().context_click(win.pointer, win.mods);
                    }
                    ElementState::Pressed => {
                        let clicks = win.count_click();
                        let titlebar = win.scene.borrow_mut().drag_region_at(win.pointer);
                        if titlebar && clicks == 2 {
                            let window = &win.surf.window;
                            window.set_maximized(!window.is_maximized());
                            // The release that follows belongs to no one.
                            win.secondary = true;
                        } else if titlebar {
                            // The system moves the window, and the release never comes.
                            win.let_system_move(true);
                            if win.surf.window.drag_window().is_ok() {
                                return;
                            }
                        } else {
                            win.scene
                                .borrow_mut()
                                .pointer_down(win.pointer, clicks, win.mods);
                        }
                    }
                    ElementState::Released if std::mem::take(&mut win.secondary) => {}
                    ElementState::Released => win.scene.borrow_mut().pointer_up(win.pointer),
                }
                win.sync_moving();
                win.after_person();
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Right,
                ..
            } => {
                win.scene.borrow_mut().context_click(win.pointer, win.mods);
                win.after_person();
            }
            // The side buttons of a mouse: back and forward, as a browser's history has them.
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: button @ (MouseButton::Back | MouseButton::Forward),
                ..
            } => {
                {
                    let mut scene = win.scene.borrow_mut();
                    if button == MouseButton::Back {
                        scene.back();
                    } else {
                        scene.forward();
                    }
                }
                win.after_person();
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let delta = match delta {
                    MouseScrollDelta::LineDelta(x, y) => WheelDelta::Notches(x, y),
                    MouseScrollDelta::PixelDelta(p) => {
                        WheelDelta::Pixels(p.x as f32 / win.scale, p.y as f32 / win.scale)
                    }
                };
                win.scene
                    .borrow_mut()
                    .wheel_input(win.pointer, delta, win.mods);
                win.after_person();
            }
            // The Mac's trackpad. The window library moves the pointer first, so `win.pointer`
            // is where the fingers are.
            WindowEvent::PinchGesture { delta, phase, .. } => {
                if let Some(ev) = gesture::trackpad_pinch(delta, phase, win.pointer) {
                    win.scene.borrow_mut().gesture(&ev);
                    win.after_person();
                }
            }
            WindowEvent::RotationGesture { delta, phase, .. } => {
                if let Some(ev) = gesture::trackpad_rotation(delta, phase, win.pointer) {
                    win.scene.borrow_mut().gesture(&ev);
                    win.after_person();
                }
            }
            WindowEvent::DoubleTapGesture { .. } => {
                let ev = GestureEvent::smart_zoom(win.pointer);
                win.scene.borrow_mut().gesture(&ev);
                win.after_person();
            }
            // A phone's fingers are a pointer, a wheel, a context click and gestures (`touch`).
            #[cfg(mobile)]
            WindowEvent::Touch(touch) => win.touch_event(touch),
            // Fingers on a touch screen (or a page): two of them are a pinch and a rotation.
            #[cfg(not(mobile))]
            WindowEvent::Touch(touch) => {
                let at = Point::new(
                    touch.location.x as f32 / win.scale,
                    touch.location.y as f32 / win.scale,
                );
                let events = win.touches.touch(touch.id, touch.phase, at);
                if !events.is_empty() {
                    for ev in &events {
                        win.scene.borrow_mut().gesture(ev);
                    }
                    win.after_person();
                }
            }
            WindowEvent::ModifiersChanged(m) => win.mods = mods(m.state()),
            // The back button of Android: the scene may take it, and when it does not the app goes
            // to the background, as the system does with an app that has nothing to go back to.
            #[cfg(mobile)]
            WindowEvent::KeyboardInput { event, .. }
                if event.logical_key == Key::Named(NamedKey::BrowserBack) =>
            {
                if event.state == ElementState::Pressed && !event.repeat {
                    let handled = win.scene.borrow_mut().back();
                    win.after_person();
                    if !handled {
                        crate::mobile::leave_to_background();
                    }
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                // What the soft keyboard did to its document before this key came is the field's
                // first, so that the key is applied to the text the person sees.
                #[cfg(target_os = "android")]
                if let Some(view) = win.view {
                    input::sync(view);
                }
                if event.state == ElementState::Pressed
                    && let Some(key) = key_event(&event, win.mods)
                {
                    win.scene.borrow_mut().key_down(&key);
                    win.after_person();
                }
            }
            WindowEvent::Ime(ime) => {
                if let Some(view) = win.view
                    && input::event(view, &ime)
                {
                    win.after_person();
                }
            }
            WindowEvent::HoveredFile(path) => {
                if !win.hovering.active {
                    win.hovering = Hovering {
                        active: true,
                        ..Hovering::default()
                    };
                }
                win.hovering.paths.push(path);
                win.hovering.fresh = true;
            }
            WindowEvent::HoveredFileCancelled => {
                // A drop that ends the drag is told before the cancel: what was dropped stays.
                if win.hovering.active {
                    win.hovering = Hovering::default();
                    win.scene.borrow_mut().files_left();
                    win.after_person();
                }
            }
            WindowEvent::DroppedFile(path) => win.dropped.push(path),
            WindowEvent::RedrawRequested => self.redraw(el, id),
            WindowEvent::Occluded(hidden) => {
                win.scene.borrow_mut().set_hidden(hidden);
                win.arrival.take();
                if hidden {
                    // Nothing is shown for it: its glyph pages, pictures and layers go back to
                    // the GPU, and the first frame after it is drawn whole.
                    win.surf.release();
                    win.released = true;
                    win.frame_at = None;
                }
                win.surf.window.request_redraw();
            }
            _ => {}
        }
    }
}

/// Opens a window of logical `size` and runs `scene` in it until the last window closes. The
/// window is `WindowId::MAIN`; the scene may ask for others (`Scene::attach_windows`).
/// Frames are drawn on demand: after input that made the scene dirty, a resize, a change of
/// scale, of the system appearance or of reduced motion, and, while the scene says it is animating, one after
/// another with the real time between them passed to `Scene::advance`.
///
/// In a page (the web target) it draws on the page's `<canvas id="weft">`, or on one it adds that
/// fills the window, which the page's style sizes, so `size` is not used; and it returns as soon
/// as the GPU has been asked for, since a page has no loop to wait in. The app runs from the
/// page's own events from then on. Fonts the page wants besides the one that ships with weft are
/// named in the canvas's `data-fonts` (addresses of TTF or OTF files, separated by spaces) and
/// are fetched before the window opens (`Scene::add_font`).
pub fn run_scene<S: Scene + 'static>(title: &str, size: Size, scene: S) -> Result<(), String> {
    if !system::on_main_thread() {
        return Err("weft_platform::run_scene must be called on the main thread".to_string());
    }
    #[cfg(target_family = "wasm")]
    web::catch_panics();
    #[cfg(target_family = "wasm")]
    let canvas = web::canvas()?;
    #[cfg(target_family = "wasm")]
    if let Some(doc) = web::document() {
        doc.set_title(title);
    }
    crate::system::run_interactive();
    #[allow(unused_mut)]
    let mut builder = EventLoop::<HostEvent>::with_user_event();
    #[cfg(target_os = "android")]
    {
        use winit::platform::android::EventLoopBuilderExtAndroid;
        let app = crate::mobile::android::app().ok_or(
            "weft_platform::mobile::android::set_app must be called first in android_main",
        )?;
        builder.with_android_app(app.clone());
    }
    let event_loop = builder
        .build()
        .map_err(|e| format!("cannot start the event loop: {e}"))?;
    event_loop.set_control_flow(ControlFlow::Wait);
    // The loop made the application's delegate: the methods asked for before it, which answer
    // the system's open events and the Dock menu, are added to it now.
    lifetime::flush_delegate();
    // A launch that finished before the delegate was there (a second copy the running one did
    // not take) says so again, once the loop runs.
    #[cfg(target_os = "macos")]
    crate::launch::announce_launch();
    let scene: SharedScene = Rc::new(RefCell::new(scene));
    let proxy = event_loop.create_proxy();
    {
        let proxy = proxy.clone();
        menu::on_chosen(Arc::new(move |id| {
            drop(proxy.send_event(HostEvent::Menu(id)));
        }));
    }
    {
        let proxy = proxy.clone();
        lifetime::on_reopen(Arc::new(move || {
            drop(proxy.send_event(HostEvent::Reopen));
        }));
    }
    #[cfg(target_os = "ios")]
    {
        // The soft keyboard comes and goes over the bottom of the window.
        let proxy = proxy.clone();
        crate::mobile::ios::watch_keyboard(Arc::new(move || {
            drop(proxy.send_event(HostEvent::Insets));
        }));
    }
    {
        // The person changes what the system keeps (text size, contrast, accent colour).
        let proxy = proxy.clone();
        settings::watch(Arc::new(move || {
            drop(proxy.send_event(HostEvent::Settings));
        }));
    }
    {
        // The system asks the application to quit (macOS: the Quit item, a logout): the first
        // scene may say no.
        let main = Rc::clone(&scene);
        lifetime::on_quit_request(Rc::new(move |reason| {
            main.try_borrow_mut()
                .map_or(true, |mut scene| scene.quit_requested(reason))
        }));
    }
    let life = Life::new(scene.borrow().lifetime());
    let mut host = Host {
        life,
        app: title.to_string(),
        status: None,
        main: Main {
            title: title.to_string(),
            size,
            scene,
        },
        gpu: None,
        wins: HashMap::new(),
        ids: HashMap::new(),
        windows: Windows::new(),
        key: None,
        error: None,
        drive: Drive::from_env()?,
        proxy,
        #[cfg(target_family = "wasm")]
        canvas: None,
        #[cfg(target_family = "wasm")]
        recovery: WebRecovery::default(),
    };
    #[cfg(not(target_family = "wasm"))]
    {
        event_loop
            .run_app(&mut host)
            .map_err(|e| format!("event loop: {e}"))?;
        host.error.take().map_or(Ok(()), Err)
    }
    #[cfg(target_family = "wasm")]
    {
        use winit::platform::web::EventLoopExtWebSys;
        // A page's GPU is asked for with `await`, so the loop starts when it has answered.
        wasm_bindgen_futures::spawn_local(async move {
            match Gpu::for_canvas(&canvas, web_gpu_wake(host.proxy.clone())).await {
                Ok((gpu, surface)) => {
                    for data in web::fetch_fonts(&canvas).await {
                        if let Err(e) = host.main.scene.borrow_mut().add_font(data) {
                            web::warn(&format!("weft: a font was not added: {e}"));
                        }
                    }
                    host.gpu = Some(gpu);
                    host.canvas = Some(WebCanvas {
                        canvas,
                        surface: Some(surface),
                    });
                    event_loop.spawn_app(host);
                }
                Err(e) => web::report(&e),
            }
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_with_an_appearance_of_its_own_says_nothing_of_the_systems() {
        assert_eq!(system_dark(true, None), Some(true));
        assert_eq!(system_dark(false, None), Some(false));
        // A dark window on a light system, and the other way round.
        assert_eq!(system_dark(true, Some(true)), None);
        assert_eq!(system_dark(false, Some(false)), None);
    }
}
