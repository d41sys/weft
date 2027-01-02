//! weft: a screen is a function from the app's state to a tree of elements.
//!
//! ```no_run
//! use weft_core::{Cx, El, col, text};
//!
//! struct Counter(u32);
//!
//! fn view(s: &Counter, _: &Cx) -> El<Counter> {
//!     col()
//!         .pad(16.0)
//!         .child(text(format!("{} presses", s.0)))
//!         .child(text("press me").key("press").on_press(|s: &mut Counter| s.0 += 1))
//! }
//!
//! fn main() -> Result<(), String> {
//!     weft_core::run("counter", (320.0, 200.0), Counter(0), view)
//! }
//! ```
//!
//! A `Runtime` holds the state, runs the view when the state changed, lays the
//! elements out, shapes their text and builds a display list. It keeps the tree between
//! frames, matching a new one to it by key, so what did not change is not shaped or placed
//! again. It takes pointer, focus and key input. An element with `animate` moves to a new
//! value over time instead of jumping, and one with `enter` and `exit` comes and goes the
//! same way (see the `motion` module); the clock is the caller's: `Runtime::advance`. It
//! needs no window: tests press elements, move the pointer, send keys, step time, read the
//! tree as JSON and take pictures; the `script` module runs a line-based script of such
//! steps, with expectations and snapshots.
//! A box with `scroll_y`, `scroll_x` or `scroll` clips its content and moves it by an offset kept
//! on the node; `list` builds only the rows of a long list that are in and around the view.
//! The view's second argument, a [`Cx`], carries the theme (following the system appearance), the
//! window's size, the display scale and reduced motion. A handler's second argument, with the
//! `_with` forms (`on_press_with`, `on_key_with`, ...), is an [`Act`]: it moves the focus,
//! changes the scheme or the theme, copies text, scrolls, and asks for a frame.
//! An [`icon`] is SVG drawn at the exact device size and tinted with the text colour; the
//! picture is kept per icon and size, so a change of colour makes no new one.
//! A paragraph of several runs (`rich`, `span`) wraps and is shaped as one text; its links are
//! children of it for focus, pointer and the tree.
//! A grid (`El::grid`, [`Track`]) lays children out in rows of columns that are sized from
//! their content, the way a table does.
//! A [`text_field`] (one line) or [`text_area`] (many) shows the text the app gives it with
//! `value` and reports each change a person makes to `on_change`; the caret, the selection, the
//! undo history, the scroll and a composition in progress are kept on the node.
//! A field with `spellcheck` (an area by default) has its misspelled words underlined once typing
//! has paused: a [`Speller`] (the system's in a window, a [`WordList`] in tests) is asked off the
//! main thread, and its answer is used only for the text it was asked about (see `spell`).
//! A field reports its caret and selection to `on_select` and to the view (`Cx::selection`), and
//! a [`text_area`] with `resizable` has a handle at its corner that is dragged between a least
//! and a most height.
//! An element that says `draggable` is carried by the pointer across the window and dropped on
//! one with `on_item_drop` (see [`ItemDrop`]); [`Reorder`] builds a list that is reordered that
//! way, with an insertion line and Alt and the arrows for the same by key. [`Cx::drag`] tells a
//! view what is held and what it is over. `on_double_click` runs after the second press, and
//! `Act::clicks` counts the presses. An [`image`] shows a [`Picture`] from PNG, JPEG, GIF, WebP
//! or HEIC bytes or a file, decoded on worker threads and kept, placed by [`ImageFit`]; a GIF or
//! WebP that moves plays, and holds its first frame under reduced motion. A [`disclosure`] shows or
//! hides a body under a summary, and [`disclosure_with`] does it under a summary row of the
//! app's own. An element with `sticky_top` stays at the top of the scroll
//! view that holds it, up to the end of its parent, and `sticky_rows` does the same for the
//! first rows of a grid. An overlay with `no_focus` leaves the focus where it is (suggestions
//! under a field); an element with the `Alert` or `Status` role is announced to assistive tools
//! when it appears or its text changes.
//! Text outside fields is selectable where an element says `selectable`: a press and drag
//! selects from any selectable text to any other, across paragraphs and rows of a long list,
//! and Cmd+C copies it as plain text that follows the structure, or as Markdown. A selection is
//! kept as positions in the tree (keys and rows), not as elements.
//! `run` shows the same runtime in a window; `run_with` also hands the runtime to a closure
//! before the window opens, to give it a [`Proxy`] (other threads send closures through it, run
//! on the main thread at the next turn, and the window is woken to take them), a light and a
//! dark theme (`set_themes`) and a handler for keys nothing took (`on_key_window`).
//!
//! An [`overlay`] is a box placed against another element (`anchor`, `side`), flipped to fit the
//! window and drawn above everything: a press outside it or Escape calls its `on_dismiss`, the
//! focus moves in when it opens and back when it closes, and its place is `place`. [`menu`] and
//! [`select`] are built on it, with `arrow_nav` (arrows, Home, End and typing a letter move the
//! focus inside a group), and `El::tooltip` shows a hint after the pointer has rested on an
//! element for `Motion::tooltip_delay`. `Act::open_panel` and `Act::save_panel` show the system's
//! file panels and the answer comes to `Runtime::on_file_choice`; `El::on_drop` hears files
//! dragged onto the window (a script or test sends them with `Runtime::drop_files`);
//! `Act::open_url` opens a link in the person's default handler; `Shortcuts` is a table of chords
//! and actions, set for the window with `Runtime::set_shortcuts` (whose chords a menu shows) or
//! attached to a focused subtree with `El::shortcuts`.
//!
//! A scroll view says where it is: `El::on_scroll` and `Cx::scroll` give a [`ScrollState`] (offset,
//! content, viewport, at the end), and `Act::scroll_to_row` takes an [`Align`]. `Act::set_caret`
//! and `Act::set_selection` place a field's caret without moving the focus. `El::radius_corners`
//! rounds each corner by itself, `El::letter_spacing` spaces letters and [`Family`] picks the
//! text, serif or monospace family of the theme. `El::tooltip_max_width` sets where a tooltip
//! wraps, and a disabled element shows its tooltip. A [`Window`] is another window over its own
//! state and view (`Act::open_window`, `Act::close_window`, `Act::close`), and
//! `Runtime::register_hotkey` registers a chord of the system that works in any program
//! (`register_hotkey_events` also hears the key come up).
//! The application's menu bar and its item in the system's status bar are made from the state
//! (`Runtime::set_menu_bar`, `Runtime::set_tray`, the builders of [`MenuBar`]): the
//! items show the chords of the `Shortcuts`, and enabled and checked follow the state. The Edit
//! items go to the field that has the focus. `Runtime::set_keep_running` keeps the app running
//! with no window until `Act::quit`; `Act::set_badge` puts a count on the Dock icon. A `Window`
//! can be a panel (`level`, `borderless`, `non_activating`, `place`, `close_on_focus_loss`) and
//! have a colour scheme of its own. A menu item and its chord go to the window that has the keys
//! (when it has a shortcut for the chord) before the first window, and `Act::bring_window_forward`
//! shows a window that is behind other programs or minimised.

#![forbid(unsafe_code)]

mod a11y;
mod act;
mod cli;
mod cx;
mod decoration;
mod direction;
mod disclosure;
mod dnd;
mod drawn;
mod drops;
mod el;
mod field;
mod field_list;
mod files;
mod find;
mod formats;
mod grid;
mod hot;
mod icon;
mod image;
mod ime;
mod keep;
mod list;
pub mod locale;
pub mod media;
mod menubar;
pub mod motion;
mod nav;
mod overlay;
mod paint;
mod place;
mod popup;
mod proxy;
mod rich;
mod runtime;
pub mod script;
mod scroll;
mod select;
mod shaping;
mod shell;
mod shortcuts;
mod spell;
mod sticky;
pub mod strings;
mod theme;
mod themefile;
mod trace;
mod trailing;
mod tree_text;
mod vector;
mod window;
mod zoom;

pub use a11y::{Adjust, Autocomplete, Current, Live, Popup, SortOrder, announced};
pub use act::Act;
pub use cli::Args;
pub use cx::{Cx, Phased, TextExtent};
pub use decoration::{Line, LineStyle};
pub use disclosure::{disclosure, disclosure_with};
pub use dnd::{DragOver, DragView, ItemDrop, Reorder, move_item};
pub use drawn::{mesh, shader};
pub use drops::{DropAction, DropEvent, DropKind, DropPayload, DropPhase};
pub use el::{
    Align, ContextEvent, Cursor, DragEvent, DragPhase, Edges, El, Gradient, Justify, Key, KeyEvent,
    Mods, Role, RoundWay, Shadow, WheelEvent, col, el, memo, row, text, wrap_row,
};
pub use field::{
    FIELD_TEXT_INSET, FieldComposition, FieldMouse, FieldSelection, History, text_area, text_field,
};
pub use field_list::{FieldList, ListAsk};
pub use files::{
    FileAction, FileChoice, OpenOptions, PanelKind, PanelOptions, PanelRequest, SaveOptions,
};
pub use find::FindOptions;
pub use formats::{Date, Formats, ListKind};
pub use grid::Track;
pub use icon::{Builtin, Icon, IconEl, IconError, icon, named_icon, provide_icons, provided_icon};
pub use image::{CompressFormat, ImageFit, Picture, PictureState, compress, image};
pub use list::list;
pub use media::{
    Phase as VideoPhase, RecorderState, RecordingEvent, Sound, SoundPhase, SoundState, Video,
    VideoState, format_time, video,
};
pub use menubar::{Command, EditCommand, Menu, MenuBar, MenuEntry, Standard, Tray};
pub use motion::{Repeat, Transition};
pub use nav::Nav;
pub use overlay::overlay;
pub use place::{Cross, Placed, Placement, Side, centered, place};
pub use popup::{
    MenuAt, MenuItem, PopupKind, PopupLook, PopupRow, SELECT_MAX_H, SelectOption, SelectState,
    context_menu, menu, menu_with, options_with, select, select_with,
};
pub use proxy::Proxy;
pub use rich::{Family, LinkHover, Span, inline_box, inline_image, rich, span};
pub use runtime::{
    AppRequest, FindStatus, FoundMatch, HotKeyId, Look, Memory, Runtime, RuntimeCore,
};
pub use scroll::{ScrollState, WheelSettings};
pub use select::CopySep;
pub use shaping::Stats;
pub use shell::{
    CredentialAnswer, CredentialKind, DEFAULT_INSET, Inset, Limits, Material, Notification,
    NotificationButton, NotificationEvent, NotificationPermission, NotificationReply,
    NotificationResponse, OpenTarget, Power, QuitReason, TitleBar, WindowInfo, WindowRequest,
    app_id, credentials,
};
pub use shortcuts::{Chord, Shortcuts};
pub use spell::{PAUSE as SPELL_PAUSE, Speller, SystemSpeller, WordList};
pub use strings::{Plural, Strings};
pub use theme::{
    Code, ColorExt, Colors, ControlShape, CornerStyle, Density, FillGradient, Margin, Motion,
    Prose, Radii, Scheme, SchemeChoice, Scrollbar, Shadows, Spacing, SpringSpec, TextSize, Theme,
    Type, Weights,
};
pub use themefile::ThemeFileError;
pub use trace::OverBudget;
pub use vector::path;
pub use weft_base::{BlendMode, Color, Direction, Point, Projective, Rect, Size, TextAlign};
pub use weft_edit::Cursor as EditCursor;
pub use weft_edit::Mark;
pub use weft_edit::grapheme_after;
pub use weft_gfx::{Cap, FillRule, Join, Path, Seg};
pub use weft_gfx::{DisplayList, GradientStop, ImageData, RgbaImage};
pub use weft_gfx::{GpuMesh, MeshView, Shader, ShaderError, Vertex};
#[cfg(not(target_family = "wasm"))]
pub use weft_platform::OffscreenRenderer;
pub use weft_platform::address::page_address;
pub use weft_platform::metal;
#[cfg(target_family = "wasm")]
pub use weft_platform::page_fetch;
pub use weft_platform::{
    Anchor, CLIPBOARD_LIMIT, ClipboardImage, ClipboardItem, HotKeyEvent, ImageFormat, Insets,
    Lifetime, Pacing, PreeditClause, SystemSettings, Vsync, WheelDelta, WindowId, WindowLevel,
    WindowOptions, WindowPlace, app_folder,
};
pub use weft_platform::{CountingAlloc, Dragged, HeapUse, ProcessMemory, heap_use, process_memory};
pub use weft_platform::{GestureEvent, GestureKind, GesturePhase};
pub use weft_text::{FontFeatures, FontSystem, Ligatures, SmallCaps, first_strong};
pub use window::Window;
pub use zoom::{GestureStep, ZoomView, picture_view};

use weft_platform::Scene;

impl Scene for RuntimeCore {
    fn resize(&mut self, size: Size, scale: f32) {
        RuntimeCore::resize(self, (size.w, size.h), scale);
    }

    fn set_dark(&mut self, dark: bool) {
        RuntimeCore::set_dark(self, dark);
    }

    fn set_reduced_motion(&mut self, reduced: bool) {
        RuntimeCore::set_reduced_motion(self, reduced);
    }

    fn set_locales(&mut self, locales: &[String]) {
        RuntimeCore::set_system_locales(self, locales.to_vec());
    }

    fn set_hidden(&mut self, hidden: bool) {
        RuntimeCore::set_hidden(self, hidden);
    }

    fn pointer_move(&mut self, at: Point) {
        RuntimeCore::pointer_move(self, at.x, at.y);
    }

    fn pointer_leave(&mut self) {
        RuntimeCore::pointer_leave(self);
    }

    fn pointer_down(&mut self, at: Point, clicks: u8, mods: Mods) {
        RuntimeCore::pointer_down_with(self, at.x, at.y, clicks, mods);
    }

    fn pointer_up(&mut self, at: Point) {
        RuntimeCore::pointer_up(self, at.x, at.y);
    }

    fn context_click(&mut self, at: Point, _mods: Mods) {
        RuntimeCore::context_click(self, at.x, at.y);
    }

    fn wheel(&mut self, at: Point, dx: f32, dy: f32) {
        RuntimeCore::wheel(self, at.x, at.y, dx, dy);
    }

    fn wheel_input(&mut self, at: Point, delta: weft_platform::WheelDelta, mods: Mods) {
        RuntimeCore::wheel_with(self, at, delta, mods);
    }

    fn set_system(&mut self, settings: weft_platform::SystemSettings) {
        RuntimeCore::set_system(self, settings);
    }

    fn double_click_seconds(&self) -> Option<f32> {
        RuntimeCore::app_double_click(self)
    }

    fn pacing(&self) -> weft_platform::Pacing {
        RuntimeCore::pacing(self)
    }

    fn key_down(&mut self, key: &KeyEvent) {
        RuntimeCore::key_down(self, key);
    }

    fn gesture(&mut self, event: &GestureEvent) -> bool {
        RuntimeCore::gesture(self, event)
    }

    fn cursor(&self) -> Cursor {
        RuntimeCore::cursor(self)
    }

    fn is_dirty(&self) -> bool {
        RuntimeCore::is_dirty(self)
    }

    fn is_animating(&self) -> bool {
        RuntimeCore::is_animating(self)
    }

    fn is_settling(&self) -> bool {
        self.is_arriving()
    }

    fn advance(&mut self, seconds: f32) {
        RuntimeCore::advance(self, seconds);
    }

    fn frame_delay(&self) -> Option<f32> {
        RuntimeCore::frame_delay(self)
    }

    fn ime_selected_range(&mut self) -> Option<std::ops::Range<usize>> {
        RuntimeCore::ime_selected_range(self)
    }

    fn ime_marked_range(&mut self) -> Option<std::ops::Range<usize>> {
        RuntimeCore::ime_marked_range(self)
    }

    fn ime_text(
        &mut self,
        range: std::ops::Range<usize>,
    ) -> Option<(String, std::ops::Range<usize>)> {
        RuntimeCore::ime_text(self, range)
    }

    fn ime_rect(&mut self, range: std::ops::Range<usize>) -> Option<Rect> {
        RuntimeCore::ime_rect(self, range)
    }

    fn ime_index_at(&mut self, at: Point) -> Option<usize> {
        RuntimeCore::ime_index_at(self, at)
    }

    fn ime_marked(
        &mut self,
        text: &str,
        selected: std::ops::Range<usize>,
        replace: Option<std::ops::Range<usize>>,
    ) {
        RuntimeCore::ime_marked(self, text, selected, replace);
    }

    fn ime_marked_with_clauses(
        &mut self,
        text: &str,
        selected: std::ops::Range<usize>,
        replace: Option<std::ops::Range<usize>>,
        clauses: &[weft_platform::PreeditClause],
    ) {
        RuntimeCore::ime_marked_with_clauses(self, text, selected, replace, clauses);
    }

    fn ime_insert(&mut self, text: &str, replace: Option<std::ops::Range<usize>>) {
        RuntimeCore::ime_insert(self, text, replace);
    }

    fn ime_unmark(&mut self) {
        RuntimeCore::ime_unmark(self);
    }

    fn ime_command(&mut self, selector: &str, repeat: bool) -> bool {
        self.ime_command_with(selector, repeat)
    }

    fn ime_cursor_rect(&mut self) -> Option<Rect> {
        RuntimeCore::ime_cursor_rect(self)
    }

    fn tree_json(&mut self) -> Option<String> {
        serde_json::to_string_pretty(&RuntimeCore::tree(self)).ok()
    }

    fn frame(&mut self) -> (&DisplayList, &mut FontSystem) {
        self.parts_for_window()
    }

    fn drawn(&mut self, report: weft_platform::DrawReport) {
        RuntimeCore::frame_drawn(self, report);
    }

    fn wants_gpu_timing(&self) -> bool {
        RuntimeCore::wants_gpu_timing(self)
    }

    fn finished(&mut self) {
        RuntimeCore::finish_trace(self);
    }

    fn a11y_set_active(&mut self, active: bool) {
        RuntimeCore::set_a11y_active(self, active);
    }

    fn a11y_tree(&mut self) -> Option<accesskit::TreeUpdate> {
        Some(RuntimeCore::a11y_tree_update(self))
    }

    fn a11y_update(&mut self) -> Option<accesskit::TreeUpdate> {
        RuntimeCore::a11y_update(self)
    }

    fn a11y_action(&mut self, request: accesskit::ActionRequest) {
        RuntimeCore::a11y_action(self, request);
    }

    fn a11y_delay(&self) -> Option<f32> {
        RuntimeCore::a11y_delay(self)
    }

    fn wake_delay(&self) -> Option<f32> {
        [
            RuntimeCore::spell_delay(self),
            RuntimeCore::tip_delay(self),
            RuntimeCore::submenu_delay(self),
            RuntimeCore::timer_delay(self),
            RuntimeCore::media_delay(self),
        ]
        .into_iter()
        .flatten()
        .reduce(f32::min)
    }

    fn files_over(&mut self, paths: &[std::path::PathBuf], at: Point) {
        RuntimeCore::drop_over(self, paths, at.x, at.y);
    }

    fn files_left(&mut self) {
        RuntimeCore::drop_leave(self);
    }

    fn files_dropped(&mut self, paths: Vec<std::path::PathBuf>, at: Point) -> bool {
        RuntimeCore::drop_files(self, paths, at.x, at.y)
    }

    fn payload_over(&mut self, dragged: &Dragged, at: Point) {
        RuntimeCore::drop_payload_over(self, dragged, at.x, at.y);
    }

    fn payload_dropped(&mut self, dragged: Dragged, at: Point) -> bool {
        RuntimeCore::drop_payload(self, dragged, at.x, at.y)
    }

    fn drop_action(&self) -> Option<DropAction> {
        RuntimeCore::drop_action(self)
    }

    fn prefers_drop(&mut self, preferred: &Dragged, fallback: &Dragged, at: Point) -> bool {
        RuntimeCore::prefers_drop(self, preferred, fallback, at)
    }

    fn drag_out(&mut self) -> Option<weft_platform::DragOut> {
        RuntimeCore::take_drag_out(self)
    }

    fn can_drag_out(&self, at: Point) -> bool {
        RuntimeCore::can_drag_out(self, at)
    }

    fn touch_drags(&self, at: Point) -> bool {
        RuntimeCore::touch_drags(self, at)
    }

    fn back(&mut self) -> bool {
        RuntimeCore::back_pressed(self)
    }

    fn forward(&mut self) -> bool {
        RuntimeCore::forward_pressed(self)
    }

    fn drag_out_at(&mut self, at: Point) -> Option<weft_platform::DragOut> {
        RuntimeCore::drag_out_at(self, at)
    }

    fn attach(&mut self, waker: weft_platform::Waker) {
        RuntimeCore::set_waker(self, waker);
    }

    fn attach_windows(&mut self, windows: weft_platform::Windows) {
        RuntimeCore::set_windows(self, windows);
    }

    fn closed(&mut self) {
        RuntimeCore::closed_by_host(self);
    }

    fn poll(&mut self) {
        self.run_proxied();
        RuntimeCore::finish_spelling(self);
    }

    fn window_options(&self) -> weft_platform::WindowOptions {
        RuntimeCore::window_options(self).clone()
    }

    fn appearance(&self) -> Option<bool> {
        match RuntimeCore::scheme_choice(self) {
            SchemeChoice::System => None,
            SchemeChoice::Light => Some(false),
            SchemeChoice::Dark => Some(true),
        }
    }

    fn focus_changed(&mut self, focused: bool) {
        RuntimeCore::window_focus(self, focused);
    }

    fn lifetime(&self) -> weft_platform::Lifetime {
        if RuntimeCore::keeps_running(self) {
            weft_platform::Lifetime::KeepRunning
        } else {
            weft_platform::Lifetime::QuitWithLastWindow
        }
    }

    fn app_menu(&mut self) -> Option<weft_platform::MenuBar> {
        RuntimeCore::take_menu_bar(self)
    }

    fn tray(&mut self) -> Option<weft_platform::Tray> {
        RuntimeCore::take_tray(self)
    }

    fn menu_chosen(&mut self, id: u32) {
        RuntimeCore::menu_chosen(self, id);
    }

    fn shortcut_chosen(&mut self, chord: &KeyEvent) -> bool {
        RuntimeCore::shortcut_chosen(self, chord)
    }

    fn edit(&mut self, command: EditCommand) -> bool {
        RuntimeCore::edit(self, command)
    }

    fn can_edit(&mut self, command: EditCommand) -> bool {
        RuntimeCore::can_edit(self, command)
    }

    fn add_font(&mut self, data: Vec<u8>) -> Result<Vec<String>, String> {
        RuntimeCore::register_font(self, data)
    }

    fn shared_fonts(&mut self) -> Option<FontSystem> {
        Some(RuntimeCore::fonts(self))
    }

    fn share_fonts(&mut self, fonts: FontSystem) {
        RuntimeCore::set_fonts(self, fonts);
    }

    fn close_requested(&mut self) -> bool {
        RuntimeCore::request_close(self)
    }

    fn quit_requested(&mut self, reason: weft_platform::QuitReason) -> bool {
        RuntimeCore::request_quit(self, reason)
    }

    fn drag_region_at(&mut self, at: Point) -> bool {
        RuntimeCore::titlebar_at(self, at)
    }

    fn limits(&self) -> weft_platform::Limits {
        RuntimeCore::window_options(self).limits
    }

    fn materials(&mut self) -> Vec<weft_platform::MaterialRegion> {
        RuntimeCore::material_regions(self)
    }

    fn set_materials(&mut self, available: bool, reduced: bool) {
        RuntimeCore::set_materials(self, available, reduced);
    }

    fn window_info(&mut self, info: weft_platform::WindowInfo) {
        RuntimeCore::set_window_info(self, info);
    }

    fn dock_menu(&mut self) -> Option<weft_platform::Menu> {
        RuntimeCore::take_dock_menu(self)
    }
}

impl<S: 'static> Scene for Runtime<S> {
    fn resize(&mut self, size: Size, scale: f32) {
        self.core.resize((size.w, size.h), scale);
    }
    fn set_dark(&mut self, dark: bool) {
        self.core.set_dark(dark);
    }
    fn set_reduced_motion(&mut self, reduced: bool) {
        self.core.set_reduced_motion(reduced);
    }
    fn set_locales(&mut self, locales: &[String]) {
        self.core.set_system_locales(locales.to_vec());
    }
    fn set_hidden(&mut self, hidden: bool) {
        self.core.set_hidden(hidden);
    }
    fn pointer_move(&mut self, at: Point) {
        self.core.pointer_move(at.x, at.y);
    }
    fn pointer_leave(&mut self) {
        self.core.pointer_leave();
    }
    fn pointer_down(&mut self, at: Point, clicks: u8, mods: Mods) {
        self.core.pointer_down_with(at.x, at.y, clicks, mods);
    }
    fn pointer_up(&mut self, at: Point) {
        self.core.pointer_up(at.x, at.y);
    }
    fn context_click(&mut self, at: Point, mods: Mods) {
        Scene::context_click(&mut self.core, at, mods);
    }
    fn wheel(&mut self, at: Point, dx: f32, dy: f32) {
        self.core.wheel(at.x, at.y, dx, dy);
    }
    fn wheel_input(&mut self, at: Point, delta: weft_platform::WheelDelta, mods: Mods) {
        self.core.wheel_with(at, delta, mods);
    }
    fn set_system(&mut self, settings: weft_platform::SystemSettings) {
        self.core.set_system(settings);
    }
    fn double_click_seconds(&self) -> Option<f32> {
        Scene::double_click_seconds(&self.core)
    }
    fn pacing(&self) -> weft_platform::Pacing {
        Scene::pacing(&self.core)
    }
    fn key_down(&mut self, key: &KeyEvent) {
        self.core.key_down(key);
    }
    fn gesture(&mut self, event: &GestureEvent) -> bool {
        self.core.gesture(event)
    }
    fn cursor(&self) -> Cursor {
        self.core.cursor()
    }
    fn is_dirty(&self) -> bool {
        self.core.is_dirty()
    }
    fn is_animating(&self) -> bool {
        self.core.is_animating()
    }
    fn is_settling(&self) -> bool {
        self.core.is_arriving()
    }
    fn advance(&mut self, seconds: f32) {
        self.core.advance(seconds);
    }
    fn frame_delay(&self) -> Option<f32> {
        self.core.frame_delay()
    }
    fn ime_selected_range(&mut self) -> Option<std::ops::Range<usize>> {
        self.core.ime_selected_range()
    }
    fn ime_marked_range(&mut self) -> Option<std::ops::Range<usize>> {
        self.core.ime_marked_range()
    }
    fn ime_text(
        &mut self,
        range: std::ops::Range<usize>,
    ) -> Option<(String, std::ops::Range<usize>)> {
        self.core.ime_text(range)
    }
    fn ime_rect(&mut self, range: std::ops::Range<usize>) -> Option<Rect> {
        self.core.ime_rect(range)
    }
    fn ime_index_at(&mut self, at: Point) -> Option<usize> {
        self.core.ime_index_at(at)
    }
    fn ime_marked(
        &mut self,
        text: &str,
        selected: std::ops::Range<usize>,
        replace: Option<std::ops::Range<usize>>,
    ) {
        self.core.ime_marked(text, selected, replace);
    }
    fn ime_marked_with_clauses(
        &mut self,
        text: &str,
        selected: std::ops::Range<usize>,
        replace: Option<std::ops::Range<usize>>,
        clauses: &[weft_platform::PreeditClause],
    ) {
        self.core
            .ime_marked_with_clauses(text, selected, replace, clauses);
    }
    fn ime_insert(&mut self, text: &str, replace: Option<std::ops::Range<usize>>) {
        self.core.ime_insert(text, replace);
    }
    fn ime_unmark(&mut self) {
        self.core.ime_unmark();
    }
    fn ime_command(&mut self, selector: &str, repeat: bool) -> bool {
        self.core.ime_command_with(selector, repeat)
    }
    fn ime_cursor_rect(&mut self) -> Option<Rect> {
        self.core.ime_cursor_rect()
    }
    fn tree_json(&mut self) -> Option<String> {
        Scene::tree_json(&mut self.core)
    }
    fn frame(&mut self) -> (&DisplayList, &mut FontSystem) {
        Scene::frame(&mut self.core)
    }
    fn drawn(&mut self, report: weft_platform::DrawReport) {
        Scene::drawn(&mut self.core, report);
    }
    fn wants_gpu_timing(&self) -> bool {
        Scene::wants_gpu_timing(&self.core)
    }
    fn finished(&mut self) {
        Scene::finished(&mut self.core);
    }
    fn a11y_set_active(&mut self, active: bool) {
        Scene::a11y_set_active(&mut self.core, active);
    }
    fn a11y_tree(&mut self) -> Option<accesskit::TreeUpdate> {
        Scene::a11y_tree(&mut self.core)
    }
    fn a11y_update(&mut self) -> Option<accesskit::TreeUpdate> {
        Scene::a11y_update(&mut self.core)
    }
    fn a11y_action(&mut self, request: accesskit::ActionRequest) {
        Scene::a11y_action(&mut self.core, request);
    }
    fn a11y_delay(&self) -> Option<f32> {
        Scene::a11y_delay(&self.core)
    }
    fn wake_delay(&self) -> Option<f32> {
        Scene::wake_delay(&self.core)
    }
    fn files_over(&mut self, paths: &[std::path::PathBuf], at: Point) {
        Scene::files_over(&mut self.core, paths, at);
    }
    fn files_left(&mut self) {
        Scene::files_left(&mut self.core);
    }
    fn files_dropped(&mut self, paths: Vec<std::path::PathBuf>, at: Point) -> bool {
        Scene::files_dropped(&mut self.core, paths, at)
    }
    fn payload_over(&mut self, dragged: &Dragged, at: Point) {
        Scene::payload_over(&mut self.core, dragged, at);
    }
    fn payload_dropped(&mut self, dragged: Dragged, at: Point) -> bool {
        Scene::payload_dropped(&mut self.core, dragged, at)
    }
    fn drop_action(&self) -> Option<DropAction> {
        Scene::drop_action(&self.core)
    }
    fn prefers_drop(&mut self, preferred: &Dragged, fallback: &Dragged, at: Point) -> bool {
        Scene::prefers_drop(&mut self.core, preferred, fallback, at)
    }
    fn drag_out(&mut self) -> Option<weft_platform::DragOut> {
        Scene::drag_out(&mut self.core)
    }
    fn can_drag_out(&self, at: Point) -> bool {
        Scene::can_drag_out(&self.core, at)
    }
    fn touch_drags(&self, at: Point) -> bool {
        Scene::touch_drags(&self.core, at)
    }
    fn back(&mut self) -> bool {
        Scene::back(&mut self.core)
    }
    fn forward(&mut self) -> bool {
        Scene::forward(&mut self.core)
    }
    fn drag_out_at(&mut self, at: Point) -> Option<weft_platform::DragOut> {
        Scene::drag_out_at(&mut self.core, at)
    }
    fn attach(&mut self, waker: weft_platform::Waker) {
        Scene::attach(&mut self.core, waker);
    }
    fn attach_windows(&mut self, windows: weft_platform::Windows) {
        Scene::attach_windows(&mut self.core, windows);
    }
    fn closed(&mut self) {
        Scene::closed(&mut self.core);
    }
    fn poll(&mut self) {
        Scene::poll(&mut self.core);
    }
    fn window_options(&self) -> weft_platform::WindowOptions {
        Scene::window_options(&self.core)
    }
    fn appearance(&self) -> Option<bool> {
        Scene::appearance(&self.core)
    }
    fn focus_changed(&mut self, focused: bool) {
        Scene::focus_changed(&mut self.core, focused);
    }
    fn lifetime(&self) -> weft_platform::Lifetime {
        Scene::lifetime(&self.core)
    }
    fn app_menu(&mut self) -> Option<weft_platform::MenuBar> {
        Scene::app_menu(&mut self.core)
    }
    fn tray(&mut self) -> Option<weft_platform::Tray> {
        Scene::tray(&mut self.core)
    }
    fn menu_chosen(&mut self, id: u32) {
        Scene::menu_chosen(&mut self.core, id);
    }
    fn shortcut_chosen(&mut self, chord: &KeyEvent) -> bool {
        Scene::shortcut_chosen(&mut self.core, chord)
    }
    fn edit(&mut self, command: EditCommand) -> bool {
        Scene::edit(&mut self.core, command)
    }
    fn can_edit(&mut self, command: EditCommand) -> bool {
        Scene::can_edit(&mut self.core, command)
    }
    fn add_font(&mut self, data: Vec<u8>) -> Result<Vec<String>, String> {
        Scene::add_font(&mut self.core, data)
    }
    fn shared_fonts(&mut self) -> Option<FontSystem> {
        Scene::shared_fonts(&mut self.core)
    }
    fn share_fonts(&mut self, fonts: FontSystem) {
        Scene::share_fonts(&mut self.core, fonts);
    }
    fn close_requested(&mut self) -> bool {
        Scene::close_requested(&mut self.core)
    }
    fn quit_requested(&mut self, reason: weft_platform::QuitReason) -> bool {
        Scene::quit_requested(&mut self.core, reason)
    }
    fn drag_region_at(&mut self, at: Point) -> bool {
        Scene::drag_region_at(&mut self.core, at)
    }
    fn limits(&self) -> weft_platform::Limits {
        Scene::limits(&self.core)
    }
    fn materials(&mut self) -> Vec<weft_platform::MaterialRegion> {
        Scene::materials(&mut self.core)
    }
    fn set_materials(&mut self, available: bool, reduced: bool) {
        Scene::set_materials(&mut self.core, available, reduced);
    }
    fn window_info(&mut self, info: weft_platform::WindowInfo) {
        Scene::window_info(&mut self.core, info);
    }
    fn dock_menu(&mut self) -> Option<weft_platform::Menu> {
        Scene::dock_menu(&mut self.core)
    }
}

/// Opens a window of logical `size` and runs `view` over `state` until the window closes.
/// A frame is drawn only after something changed: a press that ran a handler, a resize,
/// a change of scale, of the system appearance or of reduced motion, something sent through
/// a [`Proxy`], or, while something moves, every frame. `Act::copy` writes to the system's
/// pasteboard here.
pub fn run<S: 'static>(
    title: &str,
    size: (f32, f32),
    state: S,
    view: fn(&S, &Cx) -> El<S>,
) -> Result<(), String> {
    run_with(title, size, state, view, |_| {})
}

/// `run`, with the runtime handed to `setup` once it is made and before the window opens:
/// to take its [`Proxy`] (a thread started there can send updates for as long as the window
/// lives), to give it themes (`set_themes`), a handler for keys nothing took
/// (`on_key_window`), a speller or an initial scheme.
///
/// ```no_run
/// use weft_core::{Cx, El, Theme, col, text};
///
/// struct Clock(u32);
///
/// fn view(s: &Clock, _: &Cx) -> El<Clock> {
///     col().child(text(format!("{} s", s.0)))
/// }
///
/// fn main() -> Result<(), String> {
///     weft_core::run_with("clock", (240.0, 120.0), Clock(0), view, |rt| {
///         rt.set_themes(Theme::light(), Theme::dark());
///         let proxy = rt.proxy();
///         std::thread::spawn(move || loop {
///             std::thread::sleep(std::time::Duration::from_secs(1));
///             proxy.send(|s: &mut Clock, _| s.0 += 1);
///         });
///     })
/// }
/// ```
pub fn run_with<S: 'static>(
    title: &str,
    size: (f32, f32),
    state: S,
    view: fn(&S, &Cx) -> El<S>,
    setup: impl FnOnce(&mut Runtime<S>),
) -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    run_opening(title, size, state, view, setup, &args)
}

/// `run_with`, handing the app `targets`, the arguments of the launch that are links and files
/// (see `launch::targets_from_args`), and nothing else of the command line.
pub(crate) fn run_opening<S: 'static>(
    title: &str,
    size: (f32, f32),
    state: S,
    view: fn(&S, &Cx) -> El<S>,
    setup: impl FnOnce(&mut Runtime<S>),
    targets: &[String],
) -> Result<(), String> {
    hot::connect();
    let mut runtime = Runtime::new(state, view, size, 1.0, false);
    runtime.set_caret_browsing_key(weft_platform::F7_CARET_BROWSING);
    runtime.set_apple_keys(weft_platform::apple_keys());
    runtime.use_system_clipboard();
    runtime.use_system_speller();
    runtime.use_system_files();
    runtime.use_system_shell();
    setup(&mut runtime);
    if !runtime.start_shell(targets) {
        // A copy of the application is running: it has this launch's arguments, and comes forward.
        return Ok(());
    }
    weft_platform::run_scene(title, Size::new(size.0, size.1), runtime.core)
}
