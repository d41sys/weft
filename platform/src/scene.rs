//! Hosts anything that can say what to draw and take pointer, key and text input, in a window or
//! offscreen.

use std::cell::RefCell;
use std::ops::Range;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use accesskit::{ActionRequest, TreeUpdate};
use weft_base::{Point, Rect, Size};
use weft_gfx::{DisplayList, Renderer, RgbaImage};
use weft_text::FontSystem;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{Key, ModifiersState, NamedKey};
use winit::window::{CursorIcon, Theme, Window, WindowId};

use crate::a11y::{HostEvent, Tool};
use crate::drive::{Drive, Turn};
use crate::gpu::{Gpu, Surf};
use crate::idle::IdleTrim;
use crate::input;
use crate::system;

/// The pointer shape an element asks for while the pointer is over it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Cursor {
    #[default]
    Default,
    Pointer,
    Text,
    Grab,
    Grabbing,
    Crosshair,
    NotAllowed,
    /// Resizes along the x axis (a vertical divider).
    ResizeX,
    /// Resizes along the y axis (a horizontal divider).
    ResizeY,
}

/// Which modifier keys are held.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Mods {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    /// Command on macOS.
    pub cmd: bool,
}

/// A key going down. `key` is the name of the key: the character it types (`"a"`, `"A"`,
/// `"/"`) or, for the others, `"Enter"`, `"Escape"`, `"Tab"`, `"Space"`, `"Backspace"`,
/// `"Delete"`, `"ArrowUp"`, `"ArrowDown"`, `"ArrowLeft"`, `"ArrowRight"`, `"Home"`, `"End"`,
/// `"PageUp"`, `"PageDown"`, `"F1"`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct KeyEvent {
    pub key: String,
    pub mods: Mods,
}

impl KeyEvent {
    pub fn new(key: impl Into<String>) -> KeyEvent {
        KeyEvent {
            key: key.into(),
            mods: Mods::default(),
        }
    }

    pub fn shift(mut self) -> KeyEvent {
        self.mods.shift = true;
        self
    }

    pub fn ctrl(mut self) -> KeyEvent {
        self.mods.ctrl = true;
        self
    }

    pub fn alt(mut self) -> KeyEvent {
        self.mods.alt = true;
        self
    }

    pub fn cmd(mut self) -> KeyEvent {
        self.mods.cmd = true;
        self
    }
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

    /// The wheel or trackpad scrolled by `(dx, dy)` logical px at `at`, as the system reports it.
    fn wheel(&mut self, at: Point, dx: f32, dy: f32);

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

    /// Takes in what came from other threads since the last call. Whatever it changed is
    /// seen through `is_dirty`.
    fn poll(&mut self) {}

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

    /// The input method puts `text` in the text, in the place of `replace`, or, with none, of
    /// the marked text there is, or of the selection.
    fn ime_insert(&mut self, _text: &str, _replace: Option<Range<usize>>) {}

    /// The input method takes the marking away and leaves the marked text in the text.
    fn ime_unmark(&mut self) {}

    /// The input method sends a command for a key it did not take as text, named as the
    /// system does (`deleteBackward:`, `moveLeft:`, `insertNewline:`). False when the scene does
    /// not know it: the window then passes on the key that was pressed.
    fn ime_command(&mut self, _selector: &str) -> bool {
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

/// Draws `list` offscreen at `list.size × list.scale` and reads it back, with no window.
/// `Err` when the machine has no GPU to draw with.
pub fn render_image(fonts: &mut FontSystem, list: &DisplayList) -> Result<RgbaImage, String> {
    let gpu = Gpu::headless()?;
    let mut renderer = Renderer::new(&gpu.device, &gpu.queue, wgpu::TextureFormat::Rgba8Unorm);
    Ok(renderer.render_to_image(&gpu.device, &gpu.queue, fonts, list))
}

struct Live {
    surf: Surf,
    scale: f32,
}

struct Host {
    title: String,
    size: Size,
    /// Shared with the text input of the window view, which the system calls between the
    /// events of the loop.
    scene: Rc<RefCell<dyn Scene>>,
    live: Option<Live>,
    pointer: Point,
    mods: Mods,
    /// The shape the window shows now.
    cursor: Cursor,
    error: Option<String>,
    /// The keys and clicks the window plays into itself, when the environment asks for them.
    drive: Option<Drive>,
    /// The system's reduce-motion setting as the scene was last told.
    reduced: bool,
    /// When the last frame was drawn while the scene was animating; `None` while it is not,
    /// so the first frame of a movement has no time behind it.
    last_tick: Option<Instant>,
    /// The scene is animating only for a blink: when it is to be drawn next.
    wake_at: Option<Instant>,
    /// The last press of the primary button: when, where, and how many in a row.
    last_click: Option<(Instant, Point, u8)>,
    /// Where an input method was last told text goes; `None` while it is off.
    ime: Option<Rect>,
    /// When the window next gives back its spare GPU memory.
    trim: IdleTrim,
    /// Text was marked as the scene was last asked.
    marked: bool,
    proxy: EventLoopProxy<HostEvent>,
    /// The adapter for assistive tools, once the window exists.
    tool: Option<Tool>,
    /// Files being dragged over the window: what they are, and whether the scene was told.
    hovering: Hovering,
    /// Files dropped in the turn of the loop that is going on (the system sends one event
    /// for each).
    dropped: Vec<PathBuf>,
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

/// How many logical px one line of a wheel that counts in lines is, and how many lines a notch
/// of it moves.
const LINE_PX: f32 = 40.0;
const LINES_PER_NOTCH: f32 = 3.0;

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
    }
}

fn mods(state: ModifiersState) -> Mods {
    Mods {
        shift: state.shift_key(),
        ctrl: state.control_key(),
        alt: state.alt_key(),
        cmd: state.super_key(),
    }
}

/// The name a key goes by in a `KeyEvent`; `None` for keys with no name (dead keys, unknown).
fn key_name(key: &Key) -> Option<String> {
    match key {
        Key::Character(s) => Some(s.to_string()),
        Key::Named(NamedKey::Space) => Some("Space".to_string()),
        Key::Named(n) => Some(format!("{n:?}")),
        Key::Dead(_) | Key::Unidentified(_) => None,
    }
}

fn dark(theme: Theme) -> bool {
    theme == Theme::Dark
}

impl Host {
    fn open(&mut self, el: &ActiveEventLoop) -> Result<(), String> {
        let attrs = Window::default_attributes()
            .with_title(self.title.clone())
            .with_inner_size(LogicalSize::new(
                f64::from(self.size.w),
                f64::from(self.size.h),
            ))
            .with_visible(false);
        let window = Arc::new(
            el.create_window(attrs)
                .map_err(|e| format!("cannot create the window: {e}"))?,
        );
        let (gpu, surface) = Gpu::with_window(&window)?;
        let surf = Surf::new(&gpu, window.clone(), surface)?;
        // The adapter is made while the window is not yet shown.
        self.tool = Some(Tool::new(el, &window, self.proxy.clone()));
        let scale = window.scale_factor() as f32;
        {
            let proxy = self.proxy.clone();
            self.scene
                .borrow_mut()
                .attach(Arc::new(move || drop(proxy.send_event(HostEvent::Wake))));
        }
        self.scene
            .borrow_mut()
            .set_dark(window.theme().is_some_and(dark));
        self.reduced = system::reduce_motion();
        self.scene.borrow_mut().set_reduced_motion(self.reduced);
        self.live = Some(Live { surf, scale });
        if !input::install(&window, Rc::clone(&self.scene)) {
            eprintln!("weft: the window's view is not the one expected: no input methods");
        }
        self.sync_size();
        window.set_visible(true);
        window.request_redraw();
        Ok(())
    }

    /// Reads the system's reduce-motion setting again and tells the scene if it changed. The
    /// setting is changed in the system's settings, which takes the focus from the window, so
    /// the window looks again when it gets the focus back and when the appearance changes.
    fn sync_reduced_motion(&mut self) {
        let reduced = system::reduce_motion();
        if reduced != self.reduced {
            self.reduced = reduced;
            self.scene.borrow_mut().set_reduced_motion(reduced);
            if let Some(live) = &self.live {
                live.surf.window.request_redraw();
            }
        }
    }

    /// Tells the scene the window's logical size.
    fn sync_size(&mut self) {
        let Some(live) = &self.live else { return };
        let (pw, ph) = live.surf.size();
        let scale = live.scale;
        self.scene
            .borrow_mut()
            .resize(Size::new(pw as f32 / scale, ph as f32 / scale), scale);
    }

    fn redraw(&mut self) {
        let Some(live) = &mut self.live else { return };
        let now = Instant::now();
        // Text from an input method restarts a blink like any input: time before it does not
        // count towards the next.
        if input::take_activity() && self.wake_at.is_some() {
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
        self.wake_at = None;
        let (animating, delay) = {
            let mut scene = self.scene.borrow_mut();
            let (list, fonts) = scene.frame();
            live.surf.draw(fonts, list);
            (scene.is_animating(), scene.frame_delay())
        };
        self.trim.drawn(Instant::now());
        if animating {
            self.last_tick = Some(now);
            match delay {
                Some(delay) => self.wake_at = Some(now + Duration::from_secs_f32(delay)),
                None => live.surf.window.request_redraw(),
            }
        } else {
            self.last_tick = None;
        }
        self.sync_ime(false);
        self.sync_a11y();
        self.sync_wake();
        if let Some(drive) = &mut self.drive {
            drive.frame_drawn();
        }
    }

    /// Lets the self-drive send its next step into the window, or end the run.
    fn drive_turn(&mut self, el: &ActiveEventLoop) {
        let (Some(drive), Some(live)) = (&mut self.drive, &self.live) else {
            return;
        };
        match drive.turn(&live.surf.window) {
            Turn::Wait => {}
            Turn::Sent => live.surf.window.request_redraw(),
            Turn::Failed(e) => {
                self.error = Some(e);
                el.exit();
            }
            Turn::Finished => {
                if let Some(out) = drive.out.clone() {
                    let written = match self.scene.borrow_mut().tree_json() {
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
        let Some(tool) = &mut self.tool else { return };
        let mut scene = self.scene.borrow_mut();
        tool.push(&mut *scene);
        if let Some(delay) = scene.a11y_delay() {
            let now = Instant::now();
            let at = now + Duration::from_secs_f32(delay.max(0.001));
            self.wake_at = Some(self.wake_at.map_or(at, |w| w.min(at)));
            self.last_tick.get_or_insert(now);
        }
    }

    /// After input: the pointer shape follows the scene, and a frame is asked for only when
    /// the scene has something new to draw.
    fn after_input(&mut self) {
        let Some(live) = &self.live else { return };
        let cursor = self.scene.borrow().cursor();
        if cursor != self.cursor {
            self.cursor = cursor;
            live.surf.window.set_cursor(icon(cursor));
        }
        if self.scene.borrow().is_dirty() {
            // What came in restarts a blink: time before it does not count towards the next.
            if self.wake_at.is_some() {
                self.last_tick = None;
            }
            live.surf.window.request_redraw();
        }
        self.sync_ime(true);
        self.sync_a11y();
        self.sync_wake();
    }

    /// The input method is on while a field that takes text has the focus, and told where the
    /// caret is. Marked text that the scene dropped because of the pointer (`from_input`) is
    /// dropped by the input method too.
    fn sync_ime(&mut self, from_input: bool) {
        let (area, marked) = {
            let mut scene = self.scene.borrow_mut();
            (scene.ime_cursor_rect(), scene.ime_marked_range().is_some())
        };
        input::set_enabled(area.is_some());
        if from_input && self.marked && !marked {
            input::discard_marked();
        }
        self.marked = marked;
        if area != self.ime {
            self.ime = area;
            input::invalidate_coordinates();
        }
    }

    /// Tells the scene what happened to the files dragged over the window in this turn of the
    /// loop: that they came in or the pointer moved, that they were dropped, or that the drag
    /// ended. True while a drag is going on and the pointer is to be looked at again soon.
    fn sync_files(&mut self) -> bool {
        let Some(live) = &self.live else { return false };
        let at = crate::files::pointer_in(&live.surf.window).unwrap_or(self.pointer);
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

    /// How many presses in a row this one is.
    fn count_click(&mut self) -> u8 {
        let now = Instant::now();
        let clicks = match self.last_click {
            Some((at, p, n))
                if now.duration_since(at).as_secs_f32() <= MULTI_CLICK_SECONDS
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
}

impl ApplicationHandler<HostEvent> for Host {
    fn user_event(&mut self, _el: &ActiveEventLoop, event: HostEvent) {
        match event {
            HostEvent::Access(event) => {
                if let Some(tool) = &mut self.tool {
                    tool.handle(&mut *self.scene.borrow_mut(), event);
                }
            }
            HostEvent::Wake => self.scene.borrow_mut().poll(),
        }
        self.after_input();
    }

    fn new_events(&mut self, _el: &ActiveEventLoop, cause: StartCause) {
        // A wait that ended for the idle trim alone is no reason for a frame.
        if let StartCause::ResumeTimeReached {
            requested_resume, ..
        } = cause
            && self.wake_at.is_some_and(|at| at <= requested_resume)
            && let Some(live) = &self.live
        {
            live.surf.window.request_redraw();
        }
    }

    /// While a scene waits for its next blink the loop sleeps until it is due, or until the
    /// window has been idle long enough to give back its spare GPU memory.
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        self.drive_turn(el);
        let polling = self.sync_files();
        if self.trim.due(Instant::now())
            && let Some(live) = &mut self.live
        {
            live.surf.trim_idle();
        }
        // Steps being played are looked at on every turn: a frame ends the wait for the next.
        if self.drive.is_some() {
            el.set_control_flow(ControlFlow::Poll);
            return;
        }
        let mut deadline = match (self.wake_at, self.trim.deadline()) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        if polling {
            let at = Instant::now() + DRAG_POLL;
            deadline = Some(deadline.map_or(at, |d| d.min(at)));
        }
        el.set_control_flow(match deadline {
            Some(at) => ControlFlow::WaitUntil(at),
            None => ControlFlow::Wait,
        });
    }

    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.live.is_none()
            && let Err(e) = self.open(el)
        {
            self.error = Some(e);
            el.exit();
        }
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        if let (Some(tool), Some(live)) = (&mut self.tool, &self.live) {
            tool.process_event(&live.surf.window, &event);
        }
        match event {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Resized(size) => {
                if let Some(live) = &mut self.live
                    && live.surf.resize(size.width, size.height)
                {
                    self.sync_size();
                    self.redraw();
                }
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                if let Some(live) = &mut self.live {
                    live.scale = scale_factor as f32;
                    live.surf.renderer.invalidate();
                    self.sync_size();
                    if let Some(live) = &self.live {
                        live.surf.window.request_redraw();
                    }
                }
            }
            WindowEvent::Focused(true) => self.sync_reduced_motion(),
            WindowEvent::ThemeChanged(theme) => {
                self.sync_reduced_motion();
                self.scene.borrow_mut().set_dark(dark(theme));
                if let Some(live) = &mut self.live {
                    live.surf.renderer.invalidate();
                    live.surf.window.request_redraw();
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                if let Some(live) = &self.live {
                    self.pointer = Point::new(
                        position.x as f32 / live.scale,
                        position.y as f32 / live.scale,
                    );
                    self.scene.borrow_mut().pointer_move(self.pointer);
                    self.after_input();
                }
            }
            WindowEvent::CursorLeft { .. } => {
                self.scene.borrow_mut().pointer_leave();
                self.after_input();
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => {
                match state {
                    ElementState::Pressed => {
                        let clicks = self.count_click();
                        self.scene
                            .borrow_mut()
                            .pointer_down(self.pointer, clicks, self.mods);
                    }
                    ElementState::Released => self.scene.borrow_mut().pointer_up(self.pointer),
                }
                self.after_input();
            }
            WindowEvent::MouseWheel { delta, .. } => {
                if let Some(live) = &self.live {
                    let (dx, dy) = match delta {
                        MouseScrollDelta::LineDelta(x, y) => {
                            (x * LINE_PX * LINES_PER_NOTCH, y * LINE_PX * LINES_PER_NOTCH)
                        }
                        MouseScrollDelta::PixelDelta(p) => {
                            (p.x as f32 / live.scale, p.y as f32 / live.scale)
                        }
                    };
                    self.scene.borrow_mut().wheel(self.pointer, dx, dy);
                    self.after_input();
                }
            }
            WindowEvent::ModifiersChanged(m) => self.mods = mods(m.state()),
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state == ElementState::Pressed
                    && let Some(key) = key_name(&event.logical_key)
                {
                    self.scene.borrow_mut().key_down(&KeyEvent {
                        key,
                        mods: self.mods,
                    });
                    self.after_input();
                }
            }
            WindowEvent::HoveredFile(path) => {
                if !self.hovering.active {
                    self.hovering = Hovering {
                        active: true,
                        ..Hovering::default()
                    };
                }
                self.hovering.paths.push(path);
                self.hovering.fresh = true;
            }
            WindowEvent::HoveredFileCancelled => {
                // A drop that ends the drag is told before the cancel: what was dropped stays.
                if self.hovering.active {
                    self.hovering = Hovering::default();
                    self.scene.borrow_mut().files_left();
                    self.after_input();
                }
            }
            WindowEvent::DroppedFile(path) => self.dropped.push(path),
            WindowEvent::RedrawRequested => self.redraw(),
            WindowEvent::Occluded(hidden) => {
                self.scene.borrow_mut().set_hidden(hidden);
                if let Some(live) = &self.live {
                    live.surf.window.request_redraw();
                }
            }
            _ => {}
        }
    }
}

/// Opens a window of logical `size` and runs `scene` in it until the window closes.
/// Frames are drawn on demand: after input that made the scene dirty, a resize, a change of
/// scale, of the system appearance or of reduced motion, and, while the scene says it is animating, one after
/// another with the real time between them passed to `Scene::advance`.
pub fn run_scene<S: Scene + 'static>(title: &str, size: Size, scene: S) -> Result<(), String> {
    if objc2_foundation::MainThreadMarker::new().is_none() {
        return Err("weft_platform::run_scene must be called on the main thread".to_string());
    }
    let event_loop = EventLoop::<HostEvent>::with_user_event()
        .build()
        .map_err(|e| format!("cannot start the event loop: {e}"))?;
    event_loop.set_control_flow(ControlFlow::Wait);
    let mut host = Host {
        title: title.to_string(),
        size,
        scene: Rc::new(RefCell::new(scene)),
        live: None,
        pointer: Point::ZERO,
        mods: Mods::default(),
        cursor: Cursor::Default,
        error: None,
        drive: Drive::from_env()?,
        reduced: false,
        last_tick: None,
        wake_at: None,
        trim: IdleTrim::default(),
        last_click: None,
        ime: None,
        marked: false,
        proxy: event_loop.create_proxy(),
        tool: None,
        hovering: Hovering::default(),
        dropped: Vec::new(),
    };
    event_loop
        .run_app(&mut host)
        .map_err(|e| format!("event loop: {e}"))?;
    host.error.take().map_or(Ok(()), Err)
}
