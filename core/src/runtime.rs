//! The runtime: holds the app's state, runs the view when the state changed, keeps the tree
//! of nodes between frames, lays the elements out with flex rules, shapes their text, takes
//! pointer, focus and key input, and hands the result to the drawing crate.

use std::marker::PhantomData;
use std::ops::{Deref, DerefMut};
use std::rc::Rc;
use std::sync::Arc;

use serde_json::{Value, json};
use taffy::geometry::Size as TSize;
use taffy::style::{self as tf, AvailableSpace};
use taffy::{LayoutInput, LayoutOutput, TaffyTree};
use weft_base::{Direction, Point, Projective, Rect, Size};
use weft_gfx::{DisplayList, RgbaImage};
use weft_platform::{ClipboardItem, EditCommand};
use weft_text::FontSystem;

use crate::act::{Act, Request};
use crate::cx::{
    Ask, CompositionAsk, Cx, FocusPath, PhaseAsk, READ_REDUCED, READ_SCALE, READ_SIZE, ScrollAsk,
    SelectionAsk,
};
use crate::dnd::DragView;
use crate::el::{
    Align, AnyState, Cursor, Dir, DragEvent, DragPhase, El, Handler, Justify, Key, KeyEvent,
    KeyHandler, Len, Mods, Props, RawEl, Role, downcast_mut, downcast_ref,
};
use crate::field::Part;
use crate::files::{FileChoice, PanelOptions, PanelRequest};
use crate::hot;
use crate::icon::IconCache;
use crate::keep::{self, Node, NodeId, Trail};
use crate::motion::{Anim, Away, MAX_STEP, Motion, Targets};
use crate::paint;
use crate::proxy::{Choices, Proxy, Shared};
use crate::rich::{self, LinkHover, Spec};
use crate::select::Selection;
use crate::shaping::{Stats, TextCache};
use crate::shortcuts::RawShortcuts;
use crate::theme::{Scheme, SchemeChoice, Theme};
use crate::trace::{Awake, OverBudget, Phase, Trace, Why};
use crate::trailing;

/// Builds, as `$cx`, the `Cx` the view is drawn with, and names the drag it saw `$drag`. The
/// rows of the lists are built with one made the same way, so what a row asks of it (the
/// clock, a selection, a picture) is answered as the view's asks are.
macro_rules! view_cx {
    ($rt:ident, $cx:ident, $drag:ident) => {
        let scrolls = $rt.scroll_snapshot();
        let selections = $rt.selection_snapshot();
        let compositions = $rt.composition_snapshot();
        let pictures = $rt.picture_snapshot();
        let media = $rt.media_snapshot();
        let $drag = $rt.drag_view();
        let drop_rejections = $rt.drop_rejections();
        let fonts = $rt.fonts_mut().clone();
        let $cx = Cx::new(&$rt.theme, $rt.size, $rt.scale, $rt.reduced)
            .with_fonts(fonts)
            .with_focus($rt.focus_path())
            .with_scrolls(&scrolls)
            .with_selections(&selections)
            .with_compositions(&compositions)
            .with_pictures(&pictures)
            .with_media(&media)
            .with_drag($drag.clone())
            .with_drop_rejections(&drop_rejections)
            .with_clock($rt.clock, $rt.next_ask)
            .with_locale(&$rt.strings, &$rt.formats, $rt.direction)
            .with_window($rt.window_info(), $rt.titlebar_inset())
            .with_system($rt.sys.settings)
            .with_share_sheet($rt.share_sheet)
            .with_tuning($rt.sys.file.as_ref().map(|f| &f.tune))
            .with_shortcuts(&$rt.shortcut_labels)
            .with_looks(crate::runtime::Looks {
                themes: $rt.themes.as_deref(),
                sys: &$rt.sys,
            });
    };
}

mod a11y;
mod app;
mod browsing;
mod context;
mod dragging;
mod easing;
mod editing;
mod filing;
mod finding;
mod gliding;
mod ime;
mod inspecting;
mod lighting;
mod looks;
mod mediating;
mod memory;
mod menus;
mod navigating;
mod overlays;
mod paste;
mod picturing;
mod placing;
mod reading;
mod rows;
mod scrolling;
mod selecting;
mod shell;
mod spelling;
mod sticking;
mod system;
mod theming;
mod timing;
mod tips;
mod windowing;
mod zooming;

use app::App;
pub use app::AppRequest;
pub use finding::{FindStatus, FoundMatch};
pub use looks::Look;
pub use memory::Memory;
use scrolling::{Grab, ReqKind, ScrollReq};
use selecting::SelPress;
pub(crate) use system::Looks;
use timing::held;
pub use windowing::HotKeyId;
use windowing::HotKeys;

/// Text that wraps at `width` may not fit by the last float bit; this much slack keeps a line
/// that was measured to fit from wrapping when it is laid out again at that width.
pub(crate) const WRAP_SLACK: f32 = 0.01;

/// A press the primary button has begun and not yet ended.
#[derive(Default)]
struct Press {
    /// The element with `on_press` the button went down on. It stays while the pointer is
    /// off it: coming back with the button still down arms the press again.
    target: Option<NodeId>,
    drag: Option<Drag>,
    /// The thumb of a scroll bar the button went down on.
    bar: Option<Grab>,
    /// The text field the button went down in, whose selection a drag grows.
    field: Option<NodeId>,
    /// The selection of text outside fields a pressed button is making.
    select: Option<SelPress>,
    /// The press is the `clicks`th in a row at about the same place.
    clicks: u8,
    /// The element with `on_double_click` that the second press of a double click is on.
    double: Option<NodeId>,
    /// The draggable element the button went down on, which a move of the pointer picks up.
    pick: Option<dragging::Pick>,
    /// The handle of a resizable area the button went down on.
    grip: Option<dragging::Grip>,
    /// The `picture_view` the button went down on, which a move of the pointer drags.
    pan: Option<dragging::Pan>,
    /// The element that goes out of the window the button went down on.
    out: Option<dragging::OutPick>,
    /// The keys held when it went down.
    mods: Mods,
}

/// Where `Act::copy` puts text.
enum Clipboard {
    /// Kept here, for a runtime with no window: every form of the last copy.
    Memory(Option<ClipboardItem>),
    /// The system's pasteboard.
    System,
}

/// How many times `ensure_layout` goes round when hover handlers keep changing the state.
const SETTLE_PASSES: usize = 4;

/// How many times a frame lays out and settles again, as rows are built and measured and what is
/// in view moves, before it is left for the next call to finish.
const LAYOUT_PASSES: usize = 12;

struct Drag {
    id: NodeId,
    start: Point,
    /// The element was laid out right to left: it may be gone before the drag is over.
    rtl: bool,
    /// The handler of the whole drag, for an element with `on_drag_from_press`.
    held: Option<crate::el::DragHandler>,
    /// The pointer has gone far enough from where it was pressed to mean it.
    moved: bool,
    /// For such an element, the views around it that scroll, and how far each was.
    scrolled: Vec<(NodeId, (f64, f64))>,
}

type ViewFn = Box<dyn Fn(&AnyState, &Cx) -> RawEl>;
type FindHandler = Rc<dyn Fn(&mut AnyState, &FindStatus)>;
type FileHandler = Rc<dyn Fn(&mut AnyState, &mut Act, &FileChoice)>;

pub(crate) struct ShapeEnv<'a> {
    pub(crate) caches: &'a mut [TextCache],
    pub(crate) fonts: &'a mut FontSystem,
    pub(crate) stats: &'a mut Stats,
    pub(crate) mono: rich::Families,
}

pub(crate) struct CollectTree<'a> {
    pub(crate) tree: &'a TaffyTree<usize>,
    pub(crate) ids: &'a [taffy::NodeId],
    pub(crate) touched: Option<&'a [bool]>,
    pub(crate) trails: &'a Trails,
}

/// What a handler asked that is done when a layout is over, and may bring about another.
enum AfterLayout {
    Zoom(Key, Option<f32>),
    CaretBrowsing(bool),
}

/// Type-erased core of [`Runtime`].
///
/// Holds the entire layout, painting, input, accessibility and animation machinery once per crate
/// rather than monomorphising it for every application state `S`.
pub struct RuntimeCore {
    state: Box<AnyState>,
    view: ViewFn,
    size: (f32, f32),
    scale: f32,
    /// Follows the system appearance unless `set_theme` put another one in.
    theme: Theme,
    /// Which of size, scale and reduced motion the last run of the view read: a change of one
    /// of these runs the view again, a change of one it did not read does not.
    view_reads: u8,
    fonts: Option<FontSystem>,
    /// Last `FontSystem::generation()` seen by this runtime; mismatch triggers re-shaping.
    font_generation: u64,
    /// Made again by `set_nodes` alone.
    pub(crate) nodes: Vec<Node>,
    /// The nodes with a scroll, list or field state, in tree order. Those are few, and are asked
    /// after several times a frame, in a tree that can have tens of thousands of nodes.
    stateful: Vec<usize>,
    /// The nodes the walks of each frame have something to ask of (`lively`), in tree order.
    /// Made again with the nodes, which decides them: what moves on a node is made for what the
    /// view says of it.
    lively: Vec<usize>,
    /// The nodes that show a picture or a video, in tree order.
    pictured: Vec<usize>,
    /// `relight` marked nodes since `unlight` last took all the marks off.
    lit_up: bool,
    /// The id of each node.
    ids: Vec<NodeId>,
    /// How often the nodes, or where they are, were changed.
    placed: u64,
    /// The nodes kept away from their place by the scrolling (`NodeState::nudge`).
    nudged: Vec<usize>,
    next_id: NodeId,
    stats: Stats,
    icons: IconCache,
    /// The state changed since the view last ran.
    view_stale: bool,
    /// The nodes need placing again (something that decides places changed, or the size did).
    layout_stale: bool,
    list: Option<DisplayList>,
    focus: Option<NodeId>,
    /// The focus got there from the keyboard, so it is drawn.
    focus_visible: bool,
    /// Scratch lists of `relight`, kept so moving the light allocates nothing: the hover group
    /// of each node, who has the light of each group, which nodes are disabled or leaving, and
    /// which sit inside a lit item.
    light_group: Vec<u32>,
    light_hot: Vec<u32>,
    light_off: Vec<bool>,
    light_under: Vec<bool>,
    /// The pointer or a key moved a light since the motions were last aimed: it slides.
    light_slides: bool,
    /// A light is sliding (`keep::Node::glow`).
    glowing: bool,
    /// Of the key and the pointer, the key was the last to act: a key went down since the
    /// pointer last went over something else. The focus holds a hover group's light only then.
    key_last: bool,
    /// The last input was a key (not the pointer).
    keyboard: bool,
    press: Option<Press>,
    /// Movement and scale are applied at once; opacity and colour still fade, briefly.
    reduced: bool,
    /// Something is moving: as of the last frame or `advance`.
    animating: bool,
    /// What the nodes ask for may differ from what the motions aim at (the view or layout
    /// ran, or the pointer changed a fill): `retarget` has to look.
    targets_stale: bool,
    /// The system's appearance as last told by `set_dark`.
    system_dark: bool,
    choice: SchemeChoice,
    /// Where the pointer last was in the window; `None` before it has moved in and after it left.
    pointer: Option<Point>,
    /// What each element under the pointer that hears it (`on_pointer_move_with`) was last
    /// told; a layout that moves its box under a pointer at rest, or a view that changes what
    /// it reads there (`El::pointer_reads`), tells it again.
    pointer_told: Vec<Told>,
    /// A focus request that could not be met yet: tried again when the view next runs.
    pending_focus: Option<Key>,
    /// Carets and selections handlers asked for, put where they say once the view has run with
    /// the text they were asked in: the field, the start and the end.
    pending_selects: Vec<(Key, usize, usize)>,
    /// Marks handlers asked to put in a field, once the view has run with their change.
    pending_marks: Vec<(Key, String, weft_edit::Mark)>,
    /// Misspelled words handlers asked to replace, as `pending_marks`.
    pending_words: Vec<(Key, std::ops::Range<usize>, String)>,
    /// What handlers asked that needs a layout to be over.
    after_layout: Vec<AfterLayout>,
    /// What handlers asked of the search, waiting for a layout.
    find_reqs: Vec<finding::FindReq>,
    /// The search that is on, if one is.
    find: Option<Box<finding::FindState>>,
    find_handler: Option<FindHandler>,
    /// The search ended and the handler has not been told.
    find_told_none: bool,

    /// The window this runtime is shown in, and the flag its `Window` reads (none for the first).
    window_id: weft_platform::WindowId,
    open: Option<Rc<std::cell::Cell<bool>>>,
    /// The windows it opened, and the host's way of opening them.
    children: crate::window::Children,
    /// The system-wide chords it registered.
    hotkeys: HotKeys,
    /// What handlers asked of the scroll views, done when there is a layout with what it names.
    scroll_reqs: Vec<ScrollReq>,
    /// The scroll views' offsets, sizes and rows are to be settled against the layout.
    settle_stale: bool,
    /// The rows of the lists are to be made again with the state as it is.
    rows_force: bool,
    /// Some list has rows built for somewhere other than where its view is.
    rows_wanted: bool,
    /// What a frame may spend building rows that came into view, and what it has.
    row_budget: crate::list::RowBudget,
    /// Some list shows placeholders for rows not built yet.
    rows_pending: bool,
    /// Some scroll bar is on its way out.
    bars_fading: bool,
    /// Seconds until the first of the bars that are held in sight starts to fade.
    bars_hold: Option<f32>,
    /// Some element's height or width is held back while it eases to the one it asks for
    /// (`ease_height`, `ease_width`).
    growing: bool,
    /// The layout changed because sizes that ease moved on, and nothing else changed the view:
    /// what that moves is carried to its new place and size, not animated to it.
    eased_only: bool,
    /// Something other than the view changed what the layout gives (the window's size, the
    /// fonts, a picture, a row, a sheet): the widths that are held are measured again at the
    /// next layout, even one in a frame of eased sizes.
    probe_stale: bool,
    clipboard: Clipboard,
    clipboard_changes: u64,
    /// Seconds `advance` has been given: what groups typing for undo.
    clock: f64,
    /// What is selected outside fields, as places in the tree.
    selection: Option<Selection>,
    /// The places of the selection are to be found again in the tree.
    sel_stale: bool,
    /// A view keeps in place what a drag was at when it was last laid out.
    drag_anchored: bool,
    /// Caret browsing is on: all text can be selected and a caret moves through it by the keys.
    browse: bool,
    /// F7 turns it on and off.
    browse_key: bool,
    /// The column, in window px, the caret keeps to going up and down.
    browse_goal: Option<f32>,
    /// What is kept for an assistive tool that is attached.
    a11y: crate::a11y::State,
    /// The spelling checker, when there is one (see `spell`).
    spell: Option<crate::spell::Service>,
    /// The speller was set, or taken away: a window that opens keeps it.
    spell_chosen: bool,
    /// What wakes the window when the checker's thread has an answer.
    spell_waker: Option<weft_platform::Waker>,
    /// The light and the dark theme the app chose, which the scheme picks from; none means the
    /// defaults.
    themes: Option<Box<(Theme, Theme)>>,
    /// What other threads sent through a `Proxy`, and how they wake the window.
    proxy: Arc<Shared>,
    /// What a key that no element and no default dealt with goes to.
    key_window: Option<KeyHandler>,
    /// The questions the last run of the view asked about the focus, and the answers it got.
    focus_asks: Vec<Ask>,
    /// The questions the last run of the view asked about scroll views, and the answers it got.
    scroll_asks: Vec<ScrollAsk>,
    /// The periods the last run of the view asked `Cx::phase` and `Cx::phased` about, the
    /// steps it was told, and whether each is held.
    phase_asks: Vec<PhaseAsk>,
    /// What waits for its time (`Act::after`), and how many were asked for so far.
    delays: Vec<timing::Delay>,
    delays_asked: u64,
    /// The id the next ask of `Cx::phase` or `Cx::phased` takes.
    next_ask: u64,
    /// What the rows of the lists asked of `Cx::phase` and `Cx::phased`: an ask lives as long
    /// as the row that asked it is built, and its step builds that list's rows again.
    row_asks: Vec<rows::RowAsk>,
    /// The rows to build again, by list and index: a step of what the row asked. The other rows
    /// of the list stay as they are.
    rows_redo: std::collections::HashSet<(NodeId, usize)>,
    /// The window is not shown (covered, minimised): a repeating motion is not played.
    hidden: bool,
    /// The overlays that hold the focus, in the order they opened.
    layers: Vec<overlays::Layer>,
    /// The overlay on top that takes the pointer and the keys.
    top_layer: Option<NodeId>,
    /// The overlays are to be placed again.
    overlays_stale: bool,
    /// The tooltip the pointer is waiting for or has.
    tip: Option<tips::Tip>,
    /// The clock when the pointer last left an element whose tooltip was up.
    tip_left: Option<f64>,
    /// The inspector of elements, while it is on.
    inspect: Option<inspecting::Inspect>,
    /// The letters typed to find an item in a group, and when the last was.
    typed: (String, f64),
    /// Files being dragged over the window.
    file_drag: Option<filing::FileDrag>,
    /// The element a pinch or a rotation that is going began on.
    gesturing: Option<NodeId>,
    /// The drag out of the window that was begun and the window has not taken yet.
    drag_out: Option<weft_platform::DragOut>,
    /// Where the answer of a file panel goes.
    file_handler: Option<FileHandler>,
    /// The answers of file panels on their way in.
    choices: Arc<Choices>,
    /// File panels asked for that no window showed, for a test or a script to answer.
    panels: Vec<PanelRequest>,
    /// File panels and links go to the system.
    system_files: bool,
    /// The view is told the system has a share sheet (`Cx::can_share`).
    share_sheet: bool,
    /// The links a runtime with no window was asked to open.
    opened: Vec<String>,
    /// The texts a runtime with no window was asked to share.
    shared: Vec<String>,
    /// What it was asked to do with paths in the file manager, when it does not use the system's.
    file_actions: Vec<(crate::files::FileAction, std::path::PathBuf)>,
    /// The app's shortcuts, and their chords as a view reads them.
    shortcuts: Option<RawShortcuts>,
    shortcut_labels: Vec<(String, String)>,
    /// The application's menus, lifetime and window options, as the first window's runtime
    /// speaks for them.
    app: App,
    /// What the application and its window are to the system: its notifications, secrets,
    /// launches, and what the window is.
    shell: shell::Shell,
    /// The element the pointer holds, being dragged across the window (`draggable`).
    carry: Option<dragging::Carry>,
    /// The drag the view was last told of (`Cx::drag`).
    drag_seen: Option<DragView>,
    /// How many presses in a row the click that is running handlers is.
    click_count: u8,
    /// The keys held when the click that is running handlers began.
    click_mods: Mods,
    /// The keys follow Apple's habits (`set_apple_keys`).
    apple_keys: bool,
    /// What the view asked about the selection of fields, and was told (`Cx::selection`).
    selection_asks: Vec<SelectionAsk>,
    /// What the view asked about compositions in fields, and was told (`Cx::composing`).
    composition_asks: Vec<CompositionAsk>,
    /// What the view asked about pictures, and was told (`Cx::picture`).
    picture_asks: Vec<crate::cx::PictureAsk>,
    /// The pictures the views show, decoded, and the ones being decoded.
    pictures: crate::image::Pictures,
    /// The places of the elements the GPU draws whose time runs and that can be seen (`see`).
    drawings: Vec<usize>,
    /// The videos, sounds and the microphone, and what the views asked about them.
    media: mediating::Media,
    /// The menu the runtime opened for a text field, a link, a picture or selected text, while it is open (see `context`).
    auto_menu: Option<context::AutoMenu>,
    /// The submenus that are open and the pointer's way to them (see `menus`).
    subs: menus::Subs,
    /// The pictures waiting for a save panel, by the tag the panel was asked with.
    saving: Vec<(String, crate::image::Picture)>,
    saving_next: u32,
    /// The words this runtime was asked to look up, when it does not use the system's.
    looked_up: Vec<String>,
    /// The flex layout, kept from frame to frame.
    placing: placing::Placing,
    /// What the menu of a field chose, to be done once the view has run.
    pending_edits: Vec<(NodeId, EditCommand)>,
    /// The frame-time trace, while it is on (`trace_frames`, or `WEFT_FRAME_TRACE`).
    pub(crate) trace: Option<Trace>,
    /// The direction the window is laid out and its text set in, when the app said one.
    direction: Option<Direction>,
    /// The words the toolkit says, and how it writes numbers and dates.
    strings: crate::strings::Strings,
    formats: crate::formats::Formats,
    /// The catalogs the words come from, when they do (`set_catalogs`).
    catalogs: Option<crate::locale::Catalogs>,
    /// The words and the formats were set by hand, so a change of language leaves them be.
    strings_own: bool,
    formats_own: bool,
    /// The languages the system prefers, and the ones the app chose over them.
    system_locales: Vec<String>,
    locale_override: Option<Vec<String>>,
    /// How the wheel scrolls (`set_wheel`).
    wheel_settings: crate::scroll::WheelSettings,
    /// Some view is gliding.
    glides: bool,
    /// A glide is being stepped, so the offset it sets is not a move that takes it over.
    gliding: bool,
    /// What is to be brought to the middle of its view.
    centres: Vec<gliding::Centre>,
    /// Where each `shared` element was drawn before the view was last built: the one that
    /// comes in its place starts there (`El::shared`).
    shared_from: std::collections::HashMap<crate::el::Key, weft_base::Rect>,
    /// What the system says, and what the theme is made of it (`set_system`).
    sys: system::System,
    /// How frames are paced (`set_pacing`).
    pacing: weft_platform::Pacing,
    /// What the renderer held on the GPU after the last frame a window drew.
    gpu_use: Option<weft_gfx::GpuUse>,
    /// What the thread that watches the theme file hands over.
    live: Arc<theming::Live>,
    /// The theme file that is watched.
    watched: Option<std::path::PathBuf>,
    /// Scratch buffer of multiline field row limits reused across `layout_once` passes.
    layout_limits: Vec<RowLimit>,
    /// Scratch buffer of per-node text caches reused across `layout_once` passes.
    layout_caches: Vec<TextCache>,
    /// Scratch buffer of in-layout trailing text indices reused across `layout_once` passes.
    layout_trailing: Vec<usize>,
}

/// Holds the app's state `S` and delegates all view, layout, painting, input and accessibility
/// work to the non-generic [`RuntimeCore`].
pub struct Runtime<S> {
    pub(crate) core: RuntimeCore,
    _state: PhantomData<S>,
}

impl<S> Deref for Runtime<S> {
    type Target = RuntimeCore;
    fn deref(&self) -> &RuntimeCore {
        &self.core
    }
}

impl<S> DerefMut for Runtime<S> {
    fn deref_mut(&mut self) -> &mut RuntimeCore {
        &mut self.core
    }
}

impl<S> Runtime<S> {
    /// Returns the display list for the current frame.
    ///
    /// Inherent forwarder so `rt.frame()` resolves here even when `weft_platform::Scene` is in scope.
    #[inline(always)]
    pub fn frame(&mut self) -> &DisplayList {
        self.core.frame()
    }

    /// Computes the current frame and returns both its display list and the font system for
    /// callers driving an external or offscreen GPU renderer directly.
    #[inline(always)]
    pub fn parts(&mut self) -> (&DisplayList, &mut FontSystem) {
        self.core.parts()
    }

    /// Last window information reported by the host.
    ///
    /// Inherent forwarder so `rt.window_info()` resolves here even when `weft_platform::Scene` is in scope.
    #[inline(always)]
    pub fn window_info(&self) -> &crate::shell::WindowInfo {
        self.core.window_info()
    }

    /// Resizes the logical viewport and display scale.
    #[inline(always)]
    pub fn resize(&mut self, size: (f32, f32), scale: f32) {
        self.core.resize(size, scale);
    }

    /// Moves the pointer to logical coordinates `(x, y)`.
    #[inline(always)]
    pub fn pointer_move(&mut self, x: f32, y: f32) {
        self.core.pointer_move(x, y);
    }

    /// Releases the primary pointer button at logical coordinates `(x, y)`.
    #[inline(always)]
    pub fn pointer_up(&mut self, x: f32, y: f32) -> bool {
        self.core.pointer_up(x, y)
    }

    /// Delivers a scroll wheel delta at `(x, y)`.
    #[inline(always)]
    pub fn wheel(&mut self, x: f32, y: f32, dx: f32, dy: f32) -> bool {
        self.core.wheel(x, y, dx, dy)
    }

    /// Delivers a right-click / context menu click at `(x, y)`.
    #[inline(always)]
    pub fn context_click(&mut self, x: f32, y: f32) -> bool {
        self.core.context_click(x, y)
    }

    /// Delivers a key-down event to the focused element or window handler.
    #[inline(always)]
    pub fn key_down(&mut self, ev: &KeyEvent) -> bool {
        self.core.key_down(ev)
    }

    /// Sets marked (in-progress IME) text in the focused field.
    #[inline(always)]
    pub fn ime_marked(
        &mut self,
        text: &str,
        selected: std::ops::Range<usize>,
        replace: Option<std::ops::Range<usize>>,
    ) -> bool {
        self.core.ime_marked(text, selected, replace)
    }

    /// Sets marked (in-progress IME) text with explicit multi-clause spans in the focused field.
    #[inline(always)]
    pub fn ime_marked_with_clauses(
        &mut self,
        text: &str,
        selected: std::ops::Range<usize>,
        replace: Option<std::ops::Range<usize>>,
        clauses: &[weft_platform::PreeditClause],
    ) -> bool {
        self.core
            .ime_marked_with_clauses(text, selected, replace, clauses)
    }

    /// Commits text from the input method into the focused field.
    #[inline(always)]
    pub fn ime_insert(&mut self, text: &str, replace: Option<std::ops::Range<usize>>) -> bool {
        self.core.ime_insert(text, replace)
    }

    /// Commits any marked IME text in the focused field as-is.
    #[inline(always)]
    pub fn ime_unmark(&mut self) -> bool {
        self.core.ime_unmark()
    }

    /// Presses the primary pointer button at logical coordinates `(x, y)`.
    #[inline(always)]
    pub fn pointer_down(&mut self, x: f32, y: f32) {
        self.core.pointer_down(x, y);
    }

    /// The status item the state gives now; `None` when there is none.
    #[inline(always)]
    pub fn tray(&mut self) -> Option<&weft_platform::Tray> {
        self.core.tray()
    }

    /// The Dock icon's menu the state gives now; `None` when there is none.
    #[inline(always)]
    pub fn dock_menu(&mut self) -> Option<&weft_platform::Menu> {
        self.core.dock_menu()
    }

    /// The window options configured on this runtime.
    #[inline(always)]
    pub fn window_options(&self) -> &weft_platform::WindowOptions {
        self.core.window_options()
    }
}

impl<S: 'static> Runtime<S> {
    /// `size` is logical px, `scale` the physical px per logical px, `dark` the appearance the
    /// theme starts in.
    pub fn new(
        state: S,
        view: fn(&S, &Cx) -> El<S>,
        size: (f32, f32),
        scale: f32,
        dark: bool,
    ) -> Runtime<S> {
        Self::new_with_fonts(state, view, size, scale, dark, FontSystem::new())
    }

    /// Like [`Runtime::new`], sharing an existing [`FontSystem`] handle (e.g. from
    /// [`RuntimeCore::fonts`]) so multiple windows share one font database, registered custom
    /// fonts, layout/shape caches, and glyph rasterizer.
    pub fn new_with_fonts(
        state: S,
        view: fn(&S, &Cx) -> El<S>,
        size: (f32, f32),
        scale: f32,
        dark: bool,
        fonts: FontSystem,
    ) -> Runtime<S> {
        let core = RuntimeCore::new_raw_with_fonts(
            Box::new(state),
            Box::new(move |s, cx| hot::view(view, downcast_ref::<S>(s), cx).into_raw()),
            size,
            scale,
            dark,
            Some(fonts),
        );
        Runtime {
            core,
            _state: PhantomData,
        }
    }

    /// Creates a runtime whose [`FontSystem`] is initialized lazily on first use, so a secondary
    /// [`Window`](crate::Window) constructed before `open_window` can adopt its parent's shared
    /// `FontSystem` without allocating a throwaway instance.
    pub(crate) fn new_lazy_fonts(
        state: S,
        view: fn(&S, &Cx) -> El<S>,
        size: (f32, f32),
        scale: f32,
        dark: bool,
    ) -> Runtime<S> {
        let core = RuntimeCore::new_raw_with_fonts(
            Box::new(state),
            Box::new(move |s, cx| hot::view(view, downcast_ref::<S>(s), cx).into_raw()),
            size,
            scale,
            dark,
            None,
        );
        Runtime {
            core,
            _state: PhantomData,
        }
    }

    /// Returns a shared reference to the application state.
    pub fn state(&self) -> &S {
        downcast_ref::<S>(&*self.core.state)
    }

    /// A handle other threads send updates through (see [`Proxy`]). The closures it is sent
    /// run on the thread that calls `frame`, `advance` or `tree` (a window does at the next
    /// turn of its event loop, which the proxy wakes), in the order they were sent.
    pub fn proxy(&self) -> Proxy<S> {
        Proxy::new(Arc::clone(&self.core.proxy))
    }

    /// Runs `f` with the state and an `Act`, as a handler would: the view runs again and what
    /// `f` asked of the window is done.
    pub fn update<R>(&mut self, f: impl FnOnce(&mut S, &mut Act) -> R) -> R {
        self.core.act(|s, a| f(downcast_mut::<S>(s), a))
    }

    /// What a key goes to that no focused element and no default (Tab, Enter, the scroll
    /// keys, copy) dealt with, whether or not something has the focus: a command palette
    /// or a shortcut of the window. Return true when it is dealt with. `on_key` on the root
    /// element, by contrast, sees every key first, when nothing is focused too.
    pub fn on_key_window(
        &mut self,
        handler: impl Fn(&mut S, &mut Act, &KeyEvent) -> bool + 'static,
    ) {
        self.core.key_window = Some(Rc::new(move |s, a, ev| {
            handler(downcast_mut::<S>(s), a, ev)
        }));
    }
}

/// Whether the walks of a frame have something to ask of node `n`: it moves or may, waits for
/// time, stays in view, holds rows, casts a light, or is drawn apart from where it is in the tree.
fn lively(n: &Node) -> bool {
    let p = &n.props;
    moves(n)
        || n.leaving
        || n.unseen
        || n.glow.is_some()
        || n.ease.is_some()
        || n.ease_w.is_some()
        || p.ease_height.is_some()
        || p.ease_width.is_some()
        || p.interval.is_some()
        || p.phased.is_some()
        || p.drawn.is_some()
        || p.effect.is_some()
        || p.sticky
        || p.sticky_rows > 0
        || p.list.is_some()
        || p.hover_group
        || p.hover_fill.is_some()
        || p.overlay.is_some()
        || p.material.is_some()
}

/// Whether something moves on node `n`, or does when what it asks for changes.
fn moves(n: &Node) -> bool {
    let p = &n.props;
    n.anim.is_some()
        || p.animate.is_some()
        || p.enter.is_some()
        || p.exit.is_some()
        || p.reveal.is_some()
        || n.shaken
}

impl RuntimeCore {
    pub(crate) fn new_raw_with_fonts(
        state: Box<AnyState>,
        view: ViewFn,
        size: (f32, f32),
        scale: f32,
        dark: bool,
        fonts: Option<FontSystem>,
    ) -> RuntimeCore {
        let font_generation = fonts.as_ref().map_or(0, FontSystem::generation);
        RuntimeCore {
            state,
            view,
            size,
            scale,
            theme: Theme::for_scheme(Scheme::from_dark(dark)),
            view_reads: 0,
            fonts,
            font_generation,
            nodes: Vec::new(),
            stateful: Vec::new(),
            lively: Vec::new(),
            pictured: Vec::new(),
            lit_up: false,
            nudged: Vec::new(),
            ids: Vec::new(),
            placed: 0,
            next_id: 1,
            stats: Stats::default(),
            icons: IconCache::default(),
            view_stale: true,
            layout_stale: true,
            list: None,
            focus: None,
            focus_visible: false,
            light_group: Vec::new(),
            light_hot: Vec::new(),
            light_off: Vec::new(),
            light_under: Vec::new(),
            light_slides: false,
            glowing: false,
            key_last: false,
            keyboard: false,
            press: None,
            reduced: false,
            animating: false,
            targets_stale: true,
            system_dark: dark,
            choice: SchemeChoice::System,
            pointer: None,
            pointer_told: Vec::new(),
            pending_focus: None,
            pending_selects: Vec::new(),
            pending_marks: Vec::new(),
            pending_words: Vec::new(),
            after_layout: Vec::new(),
            find_reqs: Vec::new(),
            find: None,
            find_handler: None,
            find_told_none: false,

            window_id: weft_platform::WindowId::MAIN,
            open: None,
            children: Default::default(),
            hotkeys: Default::default(),
            scroll_reqs: Vec::new(),
            settle_stale: false,
            rows_force: false,
            rows_wanted: false,
            row_budget: crate::list::RowBudget::new(crate::list::ROW_BUDGET),
            rows_pending: false,
            bars_fading: false,
            bars_hold: None,
            growing: false,
            eased_only: false,
            probe_stale: false,
            clipboard: Clipboard::Memory(None),
            clipboard_changes: 0,
            clock: 0.0,
            selection: None,
            sel_stale: false,
            drag_anchored: false,
            browse: false,
            browse_key: true,
            browse_goal: None,
            a11y: Default::default(),
            spell: None,
            spell_chosen: false,
            spell_waker: None,
            themes: None,
            proxy: Arc::new(Shared::new()),
            key_window: None,
            focus_asks: Vec::new(),
            scroll_asks: Vec::new(),
            phase_asks: Vec::new(),
            delays: Vec::new(),
            delays_asked: 0,
            next_ask: 0,
            row_asks: Vec::new(),
            rows_redo: std::collections::HashSet::new(),
            hidden: false,
            layers: Vec::new(),
            top_layer: None,
            overlays_stale: false,
            tip: None,
            tip_left: None,
            inspect: None,
            typed: (String::new(), 0.0),
            file_drag: None,
            gesturing: None,
            drag_out: None,
            file_handler: None,
            choices: Arc::new(Choices::new()),
            panels: Vec::new(),
            system_files: false,
            share_sheet: false,
            opened: Vec::new(),
            shared: Vec::new(),
            file_actions: Vec::new(),
            shortcuts: None,
            shortcut_labels: Vec::new(),
            app: App::default(),
            shell: shell::Shell::new(),
            carry: None,
            drag_seen: None,
            click_count: 1,
            click_mods: Mods::default(),
            apple_keys: false,
            selection_asks: Vec::new(),
            composition_asks: Vec::new(),
            picture_asks: Vec::new(),
            pictures: crate::image::Pictures::default(),
            drawings: Vec::new(),
            media: mediating::Media::new(),
            auto_menu: None,
            subs: menus::Subs::default(),
            saving: Vec::new(),
            saving_next: 0,
            looked_up: Vec::new(),
            placing: placing::Placing::new(),
            pending_edits: Vec::new(),
            trace: Trace::from_env(Stats::default()),
            direction: None,
            strings: Default::default(),
            formats: Default::default(),
            catalogs: None,
            strings_own: false,
            formats_own: false,
            system_locales: Vec::new(),
            locale_override: None,
            wheel_settings: Default::default(),
            glides: false,
            gliding: false,
            centres: Vec::new(),
            shared_from: std::collections::HashMap::new(),
            sys: system::System::new(Theme::for_scheme(Scheme::from_dark(dark))),
            pacing: weft_platform::Pacing::default(),
            gpu_use: None,
            live: Arc::default(),
            watched: None,
            layout_limits: Vec::new(),
            layout_caches: Vec::new(),
            layout_trailing: Vec::new(),
        }
    }

    /// Returns the current logical viewport size in px.
    pub fn size(&self) -> (f32, f32) {
        self.size
    }

    /// Returns the current display scale factor (physical px per logical px).
    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// Returns whether the active color scheme is dark.
    pub fn dark(&self) -> bool {
        self.theme.scheme.is_dark()
    }

    /// Returns the active light or dark color scheme.
    pub fn scheme(&self) -> Scheme {
        self.theme.scheme
    }

    /// The tokens the view sees through `Cx::theme`.
    pub fn theme(&self) -> &Theme {
        &self.theme
    }

    /// Turns the frame-time trace on with a sink, or off with `None`. For each frame (each
    /// `frame` call) a line of JSON is written: `frame` (its number), `total_ms`, the
    /// milliseconds of each phase (`advance`, `view`, `rows`, `place`, `solve`, `collect`,
    /// `settle`, `targets`, `paint`), what the runtime did in the frame (`views`, `layouts`,
    /// `texts_shaped`, `rows_built`, `lists_built`) and whether something still `moving` when it
    /// ended. The time that input and `advance` took since the last frame counts in this one.
    /// A runtime made while the environment variable `WEFT_FRAME_TRACE` is set (`1` for stderr,
    /// otherwise a file path to append to) starts with it on.
    ///
    /// Each line also has `why` (what happened since the last frame: `start`, `state`, `input`,
    /// `motion`, `resize`, `settings`, `tokens`, `pictures`, `events`), `awake` (what still asks
    /// for a frame when it ends: `motion`, `placing`, `blink`, `autoscroll`, `glide`, `pictures`,
    /// `pending`), `draw_ms` (time the window thread spent drawing and presenting), and `gpu_ms`
    /// (time on the GPU from the first render pass to the end of the final blit). `draw_ms` is
    /// `null` when no window drew the frame. `gpu_ms` is `null` when timestamps are unsupported
    /// or unavailable. `input_ms` is the
    /// time from the first input the frame shows to the frame being given to the display, `null`
    /// when no input changed it. A window's trace line can wait for a later frame to read the GPU timing.
    pub fn trace_frames(&mut self, sink: Option<Box<dyn std::io::Write>>) {
        let stats = self.stats();
        self.put_trace(sink.map(|s| Trace::new(s, stats)));
    }

    /// The trace as one JSON document in `sink`: `{"frames":[the lines of `trace_frames`],
    /// "frames_total":N,"memory":{...}}`, the memory being what `Runtime::memory` says when the
    /// record is ended with `finish_trace` (a window does it as it closes). Replaces what the
    /// trace was written to.
    pub fn trace_document(&mut self, sink: Box<dyn std::io::Write>) {
        let stats = self.stats();
        self.put_trace(Some(Trace::document(sink, stats)));
    }

    /// Ends the record: the line that waits is written, and a document gets its memory and its
    /// end. Frames after it are not written. A trace of lines only has its sink flushed.
    pub fn finish_trace(&mut self) {
        let memory = self.memory().to_json();
        if let Some(t) = self.trace.as_mut() {
            t.finish(Some(memory));
        }
    }

    /// A frame that takes longer than `ms` milliseconds, from the first thing that the frame did
    /// (input and `advance` included) to the display list, is kept (see `take_over_budget`),
    /// until `None` takes the budget away. It turns the timing on with nothing written. The time
    /// is the machine's: the same frame takes more on a slow one.
    pub fn set_frame_budget(&mut self, ms: Option<f64>) {
        match (ms, self.trace.as_mut()) {
            (Some(ms), Some(t)) => t.set_budget(Some(ms)),
            (Some(ms), None) => {
                let mut t = Trace::watching(self.stats());
                t.set_budget(Some(ms));
                self.trace = Some(t);
            }
            (None, Some(t)) => {
                t.set_budget(None);
                if !t.writes() {
                    self.trace = None;
                }
            }
            (None, None) => {}
        }
    }

    /// The first frame over the budget since it was set or this last asked, if there was one.
    pub fn take_over_budget(&mut self) -> Option<OverBudget> {
        self.trace.as_mut()?.take_over()
    }

    /// Puts `next` where the trace is, keeping the budget and what it saw.
    fn put_trace(&mut self, next: Option<Trace>) {
        let old = self.trace.take();
        self.trace = match (old, next) {
            (Some(mut old), Some(next)) => {
                old.finish(None);
                Some(old.rebase(next))
            }
            (Some(mut old), None) => {
                old.finish(None);
                let stats = self.stats();
                old.has_budget().then(|| {
                    let mut t = Trace::watching(stats);
                    t.set_budget(None);
                    old.rebase(t)
                })
            }
            (None, next) => next,
        };
    }

    /// What still asks for a frame now (the `awake` of a trace line).
    fn awake_bits(&self) -> u16 {
        let mut bits = 0;
        let mut set = |on: bool, a: Awake| {
            if on {
                bits |= a as u16;
            }
        };
        set(self.animating || self.growing, Awake::Motion);
        set(self.is_placing(), Awake::Placing);
        set(self.is_blinking(), Awake::Blink);
        set(self.is_autoscrolling(), Awake::Autoscroll);
        set(self.is_gliding(), Awake::Glide);
        set(
            self.pictures_playing() || self.drawings_playing(),
            Awake::Pictures,
        );
        set(self.media_busy(), Awake::Media);
        set(
            self.proxy.pending()
                || self.pictures.pending()
                || self.choices.pending()
                || self.shell.events.pending(),
            Awake::Pending,
        );
        bits
    }

    /// A window drew the last frame: what it took and what the renderer holds now.
    pub(crate) fn frame_drawn(&mut self, report: weft_platform::DrawReport) {
        self.gpu_use = Some(report.gpu);
        if let Some(t) = self.trace.as_mut() {
            t.drawn(report);
        }
    }

    pub(crate) fn wants_gpu_timing(&self) -> bool {
        self.trace.as_ref().is_some_and(Trace::writes)
    }

    /// What the runtime has done so far: views run, texts shaped, layouts made, rows built.
    pub fn stats(&self) -> Stats {
        Stats {
            icons_rasterised: self.icons.rasterised,
            ..self.stats
        }
    }

    /// Whether the next `frame` has anything new to draw.
    pub fn is_dirty(&self) -> bool {
        self.view_stale
            || self.layout_stale
            || self.settle_stale
            || self.list.is_none()
            || self.proxy.pending()
            || self.pictures.pending()
            || self.choices.pending()
            || self.shell.events.pending()
            || self.live.pending()
            || self.overlays_stale
            || self.fonts_stale()
    }

    /// Whether anything moves with time: `advance`, then `frame` again. Input that changed
    /// what the screen asks for counts as moving until the next `frame` or `advance` has
    /// looked whether anything starts to; so `while rt.is_animating() { rt.advance(dt) }`
    /// after a press runs the movement it caused to its end. When it is false, nothing
    /// changes with time.
    pub fn is_animating(&self) -> bool {
        self.is_moving()
            || self.bars_hold.is_some()
            || self.is_blinking()
            || self.is_autoscrolling()
            || self.is_gliding()
            || self.pictures_playing()
            || self.drawings_playing()
            || self.media_busy()
    }

    /// `is_animating` without the blink of a caret, which never ends while a field has the
    /// focus: whether anything but that moves, or is to be placed again.
    pub fn is_moving(&self) -> bool {
        self.animating || self.growing || self.is_placing()
    }

    /// `is_moving` without the motions that repeat for ever (`Repeat::Forever`), which are not
    /// going to end: whether anything is still on its way to rest. A script that waits for the
    /// screen to settle waits for this, and finds a breathing dot as it is at the moment the
    /// rest has stopped.
    pub fn is_settling(&self) -> bool {
        self.bars_hold.is_some() || self.is_arriving()
    }

    /// `is_settling` without scroll bars that are held in sight before they fade: what the
    /// window draws at the display's own rate to its end.
    pub(crate) fn is_arriving(&self) -> bool {
        self.is_placing()
            || self.growing
            || self.glowing
            || self.is_gliding()
            || self.media_settling()
            || (self.animating
                && self
                    .nodes
                    .iter()
                    .filter_map(|n| n.anim.as_ref())
                    .any(|a| a.settling()))
    }

    /// Whether anything but the motion of values is to be done: bars fading, views and
    /// layouts to be made again, rows to be built.
    fn is_placing(&self) -> bool {
        self.bars_fading
            || self.view_stale
            || self.rows_pending
            || self.layout_stale
            || self.settle_stale
            || self.targets_stale
            || self.overlays_stale
    }

    /// Moves every motion `seconds` on: values that are moving get nearer their targets, and
    /// a leaving element whose exit is over is dropped. Nothing else reads time, so a test
    /// steps a screen with a fixed `advance(1.0 / 60.0)`. When nothing moves it does no work
    /// beyond what changed input left to do: the view and layout do not run. The caret of a
    /// focused field blinks with this time, and the undo of typing is grouped by it. A time
    /// that is no number (NaN, infinite) or not after now moves nothing.
    pub fn advance(&mut self, seconds: f32) {
        let asked = self.delays_asked;
        let woken = self.run_proxied() > 0;
        if seconds > 0.0 {
            self.row_budget.begin(self.stats.texts_shaped);
        }
        self.ensure_layout();
        if !seconds.is_finite() || seconds <= 0.0 {
            return;
        }
        // The step went by before these were asked for.
        for d in &mut self.delays {
            d.put_off(asked, seconds);
        }
        if woken {
            self.start_new_timers(seconds);
        }
        self.see();
        if self.trace.is_some() && self.is_animating() {
            self.note(Why::Motion);
        }
        let lapped = self.lap_start();
        let before = self.clock;
        self.clock += f64::from(seconds);
        self.timers_tick(before);
        self.tip_tick();
        self.subs_tick();
        self.a11y_tick();
        self.spell_tick();
        self.step_blink(seconds);
        self.autoscroll(seconds);
        self.step_glides(seconds);
        self.advance_pictures(seconds);
        self.advance_drawings(seconds);
        self.advance_media();
        self.step_eases(seconds);
        let dt = seconds.min(MAX_STEP);
        let mut stepped = false;
        let mut any = false;
        let hidden = self.hidden;
        for &i in &self.lively {
            let n = &mut self.nodes[i];
            let held = held(hidden, n.unseen);
            if let Some(a) = n.anim.as_mut()
                && a.moving(held)
            {
                stepped = true;
                any |= a.step(dt, held);
            }
        }
        if stepped {
            self.list = None;
        }
        any |= self.step_lights(dt);
        self.animating = any;
        self.bars_fading = self.step_bars(dt);
        self.drop_finished();
        self.lap(Phase::Advance, lapped);
    }

    /// Reduced motion: movement and scale are applied at once; opacity and colour still fade,
    /// for no longer than a moment.
    pub fn set_reduced_motion(&mut self, reduced: bool) {
        if self.reduced == reduced {
            return;
        }
        self.note(Why::Settings);
        self.reduced = reduced;
        self.media_context();
        if reduced {
            self.rewind_pictures();
            self.rewind_drawings();
        }
        self.targets_stale = true;
        self.view_stale |= self.view_reads & READ_REDUCED != 0;
        if reduced {
            for a in self.nodes.iter_mut().filter_map(|n| n.anim.as_mut()) {
                a.reduce();
            }
            self.land_lights();
            self.animating = self.any_moving();
            self.finish_eases();
            for f in self.nodes.iter_mut().filter_map(|n| n.field.as_mut()) {
                f.caret_on = true;
            }
            for i in 0..self.nodes.len() {
                let mut changed = false;
                if let Some(sc) = self.nodes[i].scroll.as_deref_mut() {
                    if sc.overscroll != (0.0, 0.0) || sc.overscroll_vel != (0.0, 0.0) {
                        sc.overscroll = (0.0, 0.0);
                        sc.overscroll_vel = (0.0, 0.0);
                        sc.overscroll_hold = 0.0;
                        changed = true;
                    }
                    let active = sc.grab.or(sc.over);
                    sc.hover_t = if active.is_some() { 1.0 } else { 0.0 };
                    sc.hover_axis = active;
                }
                if changed {
                    self.refresh_shift(i);
                }
            }
            self.list = None;
        }
    }

    /// The direction the window is laid out and its text set in: `Rtl` mirrors the layout (see
    /// `El::dir`, which does the same for a part of it), `Ltr` sets it left to right and every
    /// paragraph of text with it, and `Auto` takes it from the first strong letter of the text
    /// in the window. A window that was never told is laid out left to right and each paragraph
    /// of its text is set by its own first strong letter.
    pub fn set_direction(&mut self, direction: Direction) {
        if self.direction != Some(direction) {
            self.direction = Some(direction);
            self.view_stale = true;
            self.layout_stale = true;
            self.probe_stale = true;
            self.list = None;
        }
    }

    /// Replaces the words the toolkit says (the names in a text field's menu, of the scroll
    /// bars, ...) and the app's own that it reads with `Cx::text`. The view runs again.
    ///
    /// Words set by hand are not changed again by the catalogs or the language: that is for
    /// `set_catalogs`.
    pub fn set_strings(&mut self, strings: crate::strings::Strings) {
        self.strings_own = true;
        self.install_strings(strings);
    }

    fn install_strings(&mut self, strings: crate::strings::Strings) {
        if self.strings != strings {
            self.strings = strings;
            self.view_stale = true;
            self.app.stale = true;
            self.list = None;
        }
    }

    /// The app's words as the catalogs say them (see `locale::Catalogs`): the window says those
    /// of the language that best answers the ones it is in (`locales`), and says another's when
    /// they change. The first language's words stand in for a key another language lacks.
    pub fn set_catalogs(&mut self, catalogs: crate::locale::Catalogs) {
        self.strings_own = false;
        self.catalogs = Some(catalogs);
        self.apply_locales();
    }

    /// The languages the system prefers, most wanted first (BCP 47 tags). The host calls this
    /// when the window opens and again when the person changes them. Until it is called, and for
    /// a runtime with no host, the list is empty: the words are the first language's and the
    /// numbers and dates are written plainly.
    pub fn set_system_locales(&mut self, locales: Vec<String>) {
        if self.system_locales != locales {
            self.system_locales = locales;
            self.apply_locales();
        }
    }

    /// The languages the app chose over the system's (a language picker), or `None` to follow the
    /// system.
    pub fn set_locale_override(&mut self, locales: Option<Vec<String>>) {
        if self.locale_override != locales {
            self.locale_override = locales;
            self.apply_locales();
        }
    }

    /// The languages the window is in: the app's choice, else the system's.
    pub fn locales(&self) -> &[String] {
        self.locale_override
            .as_deref()
            .unwrap_or(&self.system_locales)
    }

    /// Says the words of the catalogs and writes the numbers as the languages in `locales` do,
    /// for what was not set by hand.
    fn apply_locales(&mut self) {
        let locales = self.locales().to_vec();
        if !self.strings_own
            && let Some(catalogs) = &self.catalogs
        {
            let strings = catalogs.strings_for(&locales);
            self.install_strings(strings);
        }
        if !self.formats_own {
            let formats = crate::formats::Formats::for_locales(&locales);
            self.install_formats(formats);
        }
    }

    /// Returns the active localized string table.
    pub fn strings(&self) -> &crate::strings::Strings {
        &self.strings
    }

    /// Replaces the functions that write the numbers and dates the toolkit shows and the view
    /// reads with `Cx::number` and `Cx::date`. The view runs again.
    ///
    /// Formats set by hand are kept when the language changes; without them the numbers, dates
    /// and lists are written as the first language that has data (`Formats::for_locale`) does.
    pub fn set_formats(&mut self, formats: crate::formats::Formats) {
        self.formats_own = true;
        self.install_formats(formats);
    }

    fn install_formats(&mut self, formats: crate::formats::Formats) {
        if self.formats != formats {
            self.formats = formats;
            self.view_stale = true;
            self.list = None;
        }
    }

    /// Returns the active locale-aware number, date, and list formatters.
    pub fn formats(&self) -> &crate::formats::Formats {
        &self.formats
    }

    /// The direction the app set (`None` when it has not).
    pub fn direction(&self) -> Option<Direction> {
        self.direction
    }

    /// Returns whether reduced motion is currently enabled.
    pub fn reduced_motion(&self) -> bool {
        self.reduced
    }

    /// A new logical size and display scale. The view runs again only if it read the one that
    /// changed.
    pub fn resize(&mut self, size: (f32, f32), scale: f32) {
        if self.size == size && self.scale == scale {
            return;
        }
        self.note(Why::Resize);
        if self.size != size {
            self.size = size;
            self.layout_stale = true;
            self.probe_stale = true;
            self.view_stale |= self.view_reads & READ_SIZE != 0;
        }
        if self.scale != scale {
            self.scale = scale;
            self.view_stale |= self.view_reads & READ_SCALE != 0;
            // The pictures drawn are wanted at more (or fewer) pixels, with no layout to say so.
            self.fit_pictures();
        }
        self.list = None;
    }

    /// The system's appearance. While the app has not chosen a scheme of its own
    /// (`SchemeChoice::System`, the default) and the appearance differs from the theme's
    /// scheme, the theme becomes the default one of that scheme and the view runs again. An
    /// app's own choice (`set_scheme`) holds, and the appearance is remembered for when it
    /// goes back to following the system.
    pub fn set_dark(&mut self, dark: bool) {
        self.note(Why::Settings);
        self.system_dark = dark;
        if self.choice == SchemeChoice::System && self.theme.scheme.is_dark() != dark {
            self.put_theme(self.theme_for(Scheme::from_dark(dark)));
        }
    }

    /// The app's choice of scheme: light or dark, which holds when the system's appearance
    /// changes, or `SchemeChoice::System` to follow it again. When the scheme that results
    /// differs from the theme's, the theme becomes the default one of that scheme.
    pub fn set_scheme(&mut self, choice: impl Into<SchemeChoice>) {
        self.note(Why::Settings);
        self.choice = choice.into();
        let scheme = match self.choice {
            SchemeChoice::System => Scheme::from_dark(self.system_dark),
            SchemeChoice::Light => Scheme::Light,
            SchemeChoice::Dark => Scheme::Dark,
        };
        if self.theme.scheme != scheme {
            self.put_theme(self.theme_for(scheme));
        }
    }

    /// What the app chose with `set_scheme`: `System` until it chose.
    pub fn scheme_choice(&self) -> SchemeChoice {
        self.choice
    }

    /// Replaces the tokens the view reads, an accent of one's own for instance; the scheme is
    /// the theme's. The view runs again when the theme is not the one it has. While the app
    /// follows the system, the next `set_dark` that changes the appearance puts the theme of
    /// that scheme back (see `set_themes`).
    pub fn set_theme(&mut self, theme: Theme) {
        // Colours the app chose are its own: the system's accent does not replace them.
        self.note(Why::Tokens);
        self.sys.own_accent = true;
        self.put_theme(theme);
    }

    /// The themes the scheme picks from: `light` when the scheme is light and `dark` when it
    /// is dark, whether it comes from `set_dark` (the system's appearance), `set_scheme` or a
    /// script's `dark` and `scheme`, instead of the default theme of that scheme. The theme
    /// the view sees is the one of the current scheme at once. The themes' `scheme` is made
    /// to say which they are.
    pub fn set_themes(&mut self, mut light: Theme, mut dark: Theme) {
        light.scheme = Scheme::Light;
        dark.scheme = Scheme::Dark;
        self.note(Why::Tokens);
        self.themes = Some(Box::new((light, dark)));
        self.sys.own_accent = true;
        self.put_theme(self.theme_for(self.sys.base.scheme));
    }

    /// Returns a shared handle to this runtime's [`FontSystem`]. Clones share the same font
    /// database, registered custom fonts, layout/shape caches, and glyph rasterizer across windows.
    pub fn fonts(&mut self) -> FontSystem {
        self.fonts_mut().clone()
    }

    /// Adopts a shared [`FontSystem`] handle (e.g. from a parent window or another [`Runtime`]).
    ///
    /// If this runtime already shares the same underlying `FontSystem`, this is a no-op.
    /// Otherwise any cached text layouts are cleared so subsequent frames shape and rasterize
    /// against the shared `FontSystem`.
    pub fn set_fonts(&mut self, fonts: FontSystem) {
        if self.fonts.as_ref().is_some_and(|cur| cur.ptr_eq(&fonts)) {
            return;
        }
        let had_fonts = self.fonts.is_some();
        self.font_generation = fonts.generation();
        self.fonts = Some(fonts);
        if had_fonts || !self.nodes.is_empty() {
            self.invalidate_text_caches();
        }
    }

    /// Whether this runtime and `other` share the exact same underlying [`FontSystem`].
    pub fn shares_fonts_with(&self, other: &RuntimeCore) -> bool {
        matches!((&self.fonts, &other.fonts), (Some(a), Some(b)) if a.ptr_eq(b))
    }

    fn fonts_mut(&mut self) -> &mut FontSystem {
        if self.fonts.is_none() {
            let fresh = FontSystem::new();
            self.font_generation = fresh.generation();
            self.fonts = Some(fresh);
        }
        self.fonts.as_mut().expect("initialized above")
    }

    fn fonts_stale(&self) -> bool {
        self.fonts
            .as_ref()
            .is_some_and(|f| f.generation() != self.font_generation)
    }

    fn sync_font_generation(&mut self) {
        if let Some(current) = self.fonts.as_ref().map(FontSystem::generation)
            && current != self.font_generation
        {
            self.font_generation = current;
            self.invalidate_text_caches();
        }
    }

    fn invalidate_text_caches(&mut self) {
        for n in &mut self.nodes {
            n.text = None;
            n.cache.clear();
            n.redraw();
            n.relayout = true;
        }
        self.layout_stale = true;
        self.probe_stale = true;
        self.targets_stale = true;
        self.list = None;
    }

    /// Adds a font file (TTF, OTF or a collection) to the fonts this runtime's text is set in,
    /// and returns the family names it brings; the text already shaped is shaped again. Where
    /// the system has no font files to read (the web) this, with the font that ships with
    /// `weft-text`, is where the fonts come from.
    pub fn register_font(&mut self, data: Vec<u8>) -> Result<Vec<String>, String> {
        let families = self.fonts_mut().register_font(data)?;
        self.font_generation = self.fonts.as_ref().expect("initialized above").generation();
        self.invalidate_text_caches();
        self.view_stale = true;
        Ok(families)
    }

    /// The theme the app has for `scheme`: the one `set_themes` gave, or the default.
    fn theme_for(&self, scheme: Scheme) -> Theme {
        system::chosen(self.themes.as_deref(), scheme)
    }

    /// Runs what other threads sent through a `Proxy` since the last time, and returns how
    /// many closures that was. `frame`, `advance`, `tree` and `rect_of` do it first.
    pub fn run_proxied(&mut self) -> usize {
        let jobs = self.proxy.take();
        let mut count = jobs.len();
        for job in jobs {
            self.act(|s, a| job(s, a));
        }
        for choice in self.choices.take() {
            self.note(Why::Events);
            self.deliver_choice(choice);
            count += 1;
        }
        if self.take_live() {
            count += 1;
        }
        let events = self.deliver_events();
        if events > 0 {
            self.note(Why::Events);
        }
        count += events;
        if self.take_pictures() {
            self.note(Why::Pictures);
            count += 1;
        }
        count
    }

    /// Runs `f` with an `Act` without touching the app state (for scripts and internal drivers).
    pub(crate) fn update_act<R>(&mut self, f: impl FnOnce(&mut Act) -> R) -> R {
        self.act(|_, a| f(a))
    }

    /// The window is hidden (covered, minimised) or shown again, when the host knows. While it
    /// is, a repeating motion is not played and does not keep the window drawing.
    pub fn set_hidden(&mut self, hidden: bool) {
        if self.hidden == hidden {
            return;
        }
        self.hidden = hidden;
        self.media_context();
        self.animating = self.any_moving();
        self.list = None;
    }

    /// What wakes the event loop when another thread has something: the checker's thread, a
    /// `Proxy`.
    pub(crate) fn set_waker(&mut self, waker: weft_platform::Waker) {
        self.proxy.set_waker(Arc::clone(&waker));
        hot::follow(&self.proxy);
        self.choices.set_waker(Arc::clone(&waker));
        self.shell.events.set_waker(Arc::clone(&waker));
        self.pictures.set_waker(Arc::clone(&waker));
        self.live.set_waker(Arc::clone(&waker));
        self.set_spell_waker(waker);
    }

    /// The plain text `Act::copy` last put on the clipboard of a runtime with no window; in a
    /// window (`use_system_clipboard`), what the system's pasteboard holds as plain text.
    pub fn clipboard(&self) -> Option<String> {
        match &self.clipboard {
            Clipboard::Memory(slot) => slot.as_ref().and_then(|i| i.text.clone()),
            Clipboard::System => weft_platform::clipboard_read_text(),
        }
    }

    /// A number that changes when the clipboard changes. For a window this is the system's
    /// counter, when available, so copies in other applications count too. For a runtime with
    /// its own clipboard it counts writes made through this runtime.
    pub fn clipboard_change_count(&self) -> Option<u64> {
        match self.clipboard {
            Clipboard::Memory(_) => Some(self.clipboard_changes),
            Clipboard::System => weft_platform::clipboard_change_count(),
        }
    }

    /// Every form of what the clipboard holds (text, HTML, a picture, files): what the last
    /// copy put on the clipboard of a runtime with no window, or the system's pasteboard in a
    /// window. This is what a paste reads.
    pub fn clipboard_item(&self) -> ClipboardItem {
        match &self.clipboard {
            Clipboard::Memory(slot) => slot.clone().unwrap_or_default(),
            Clipboard::System => weft_platform::clipboard_read(),
        }
    }

    /// `clipboard_item` for a paste into something that cannot take a picture: the system's
    /// pasteboard is not asked for one.
    pub(crate) fn clipboard_item_without_picture(&self) -> ClipboardItem {
        match &self.clipboard {
            Clipboard::Memory(_) => self.clipboard_item(),
            Clipboard::System => weft_platform::clipboard_read_without_picture(),
        }
    }

    /// Replaces what the clipboard holds, as a copy in another program would: what a test or a
    /// script has the next paste read.
    pub fn set_clipboard_item(&mut self, item: ClipboardItem) {
        self.copy_item(item);
    }

    /// Makes `Act::copy` write to the system's pasteboard and `clipboard` read it. A runtime
    /// starts with a clipboard of its own in memory, so tests and scripts never touch the
    /// system's; `run` switches a window over.
    pub fn use_system_clipboard(&mut self) {
        self.clipboard = Clipboard::System;
    }

    /// Runs the view if the state changed, places the elements, shapes the text and
    /// returns what to draw. A frame with nothing new returns the last list.
    pub fn frame(&mut self) -> &DisplayList {
        self.parts().0
    }

    /// `frame` together with the fonts the list's text needs to be drawn.
    pub fn parts(&mut self) -> (&DisplayList, &mut FontSystem) {
        self.frame_parts(false)
    }

    /// `parts` for a window, which tells what drawing took after it (`frame_drawn`): the
    /// trace line of the frame waits for that.
    pub(crate) fn parts_for_window(&mut self) -> (&DisplayList, &mut FontSystem) {
        self.frame_parts(true)
    }

    fn frame_parts(&mut self, windowed: bool) -> (&DisplayList, &mut FontSystem) {
        self.run_proxied();
        self.ensure_layout();
        // What came into sight with this layout or scroll moves again; what left it waits.
        self.see();
        if self.view_stale {
            self.ensure_layout();
        }
        // The next frame has the whole budget again.
        self.row_budget.begin(self.stats.texts_shaped);
        if self.list.is_none() {
            let lapped = self.lap_start();
            // A field shows its ring however it got the focus: a person who clicks into one
            // wants to see where the text will go.
            let focus = self.focus.and_then(|id| self.index_of(id));
            let ring = focus.filter(|&i| self.focus_visible || self.nodes[i].field.is_some());
            // The field whose menu is open still shows its selection and caret, though the
            // menu has the focus.
            let shown = self
                .auto_menu
                .as_ref()
                .and_then(|m| m.field())
                .and_then(|id| self.index_of(id))
                .or(focus);
            let backdrop = self.backdrop();
            let carried = self.carry.as_ref().and_then(|c| self.index_of(c.id));
            let mut list = paint::display_list(
                &mut self.nodes,
                paint::PaintFrame {
                    size: Size::new(self.size.0, self.size.1),
                    scale: self.scale,
                    theme: &self.theme,
                    ring,
                    focus: shown,
                    backdrop,
                    lively: &self.lively,
                    carried,
                },
                &mut self.icons,
                &mut self.stats,
            );
            self.inspect_paint(&mut list);
            self.stats.lists_built += 1;
            self.list = Some(list);
            self.lap(Phase::Paint, lapped);
        }
        if self.trace.is_some() {
            let (stats, moving, awake) = (self.stats(), self.is_moving(), self.awake_bits());
            if let Some(t) = self.trace.as_mut() {
                t.end_frame(stats, moving, awake, windowed);
            }
        }
        let RuntimeCore { list, fonts, .. } = self;
        let fonts = fonts.get_or_insert_with(FontSystem::new);
        (list.as_ref().expect("list built above"), fonts)
    }

    /// The primary button goes down and up at the point: what a click does. True when a
    /// press handler ran.
    pub fn press_at(&mut self, x: f32, y: f32) -> bool {
        self.pointer_down(x, y);
        self.pointer_up(x, y)
    }

    /// `press_at` as the `clicks`th click in a row, with the modifier keys held.
    pub fn press_at_with(&mut self, x: f32, y: f32, clicks: u8, mods: Mods) -> bool {
        self.pointer_down_with(x, y, clicks, mods);
        self.pointer_up(x, y)
    }

    /// Runs the handler of the element with this key. False when no element has the key,
    /// it is disabled, or it has no handler.
    pub fn press_key(&mut self, key: &str) -> bool {
        self.note(Why::Input);
        self.ensure_layout();
        let ran = self
            .find_key(key)
            .filter(|&i| !self.is_disabled(i))
            .is_some_and(|i| self.press(i));
        self.settle_focus();
        ran
    }

    /// `press_key`, as a click with the modifier keys held does it: `Act::mods` tells the
    /// handler which.
    pub fn press_key_with(&mut self, key: &str, mods: Mods) -> bool {
        self.click_mods = mods;
        let ran = self.press_key(key);
        self.click_mods = Mods::default();
        ran
    }

    /// Where the element with this key is drawn, in window space: with its motion and its
    /// transforms, so while it moves this is where it is now. An element that is leaving is
    /// found too.
    pub fn rect_of(&mut self, key: &str) -> Option<Rect> {
        self.run_proxied();
        self.ensure_layout();
        let i = self.find_key(key).or_else(|| self.find_leaving(key))?;
        Some(self.on_screen(i))
    }

    /// The elements as data: role, name or text, key, state and bounds, nested. The root also
    /// has the `selection` of text outside fields, as the two places it is between.
    pub fn tree(&mut self) -> Value {
        self.run_proxied();
        self.ensure_layout();
        if self.nodes.is_empty() {
            return Value::Null;
        }
        let mut root = self.node_json(0, None, false, false, &Projective::IDENTITY);
        if let (Some(sel), Some(obj)) = (self.selection_json(), root.as_object_mut()) {
            obj.insert("selection".into(), sel);
        }
        if self.browse
            && let Some(obj) = root.as_object_mut()
        {
            obj.insert("caret_browsing".into(), true.into());
        }
        root
    }

    /// The window drawn offscreen at `size × scale`, in Display P3 when the system says the
    /// screen shows it (`SystemSettings::wide_color`), else in sRGB. `Err` when there is no GPU
    /// to draw with.
    pub fn snapshot(&mut self) -> Result<RgbaImage, String> {
        let space = if self.sys.settings.wide_color {
            weft_gfx::OutputSpace::DisplayP3
        } else {
            weft_gfx::OutputSpace::Srgb
        };
        let (list, fonts) = self.parts();
        weft_platform::render_image(fonts, list, space)
    }

    // ---- Pointer ----

    /// The pointer moved to `(x, y)`. Hover follows it, a press that began on an element shows
    /// pressed while the pointer is over that element and not while it is off it, and a drag
    /// in progress moves.
    pub fn pointer_move(&mut self, x: f32, y: f32) {
        self.note(Why::Input);
        self.ensure_layout();
        let p = Point::new(x, y);
        self.subs.prev = self.pointer;
        self.pointer = Some(p);
        self.dnd_move(p);
        self.out_move(p);
        let path = self.hover_path_at(p);
        self.light_slides = true;
        self.follow(&path);
        self.light_slides &= self.targets_stale;
        self.aim_toward();
        // Tells the elements under the pointer that asked (`on_pointer_move_with`) where it is.
        // A move to where it already was (a duplicate event) is not a move: keys the box took
        // since keep what they said.
        self.tell_pointer(&path, p, self.subs.prev != Some(p));
        self.bar_hover(&path, p);
        self.drag(p, DragPhase::Move);
        self.zoom_drag(p);
        self.grip_drag(p);
        self.field_drag(p);
        if self.subs.prev != Some(p) {
            self.drag_moved();
        }
        self.select_drag(p);
        self.bar_drag(p);
        self.inspect_at(p);
        self.settle_focus();
    }

    /// The pointer left the window.
    pub fn pointer_leave(&mut self) {
        self.note(Why::Input);
        self.ensure_layout();
        self.pointer = None;
        self.pointer_told.clear();
        self.follow(&[]);
        self.aim_toward();
        self.bar_hover(&[], Point::ZERO);
        self.settle_focus();
    }

    /// The primary button went down at `(x, y)`. A focusable element under the point takes the
    /// focus (no ring is drawn for that); an element with `on_press` is held until the button
    /// goes up; an element with `on_drag` starts a drag. Nothing happens on a disabled element.
    pub fn pointer_down(&mut self, x: f32, y: f32) {
        self.pointer_down_with(x, y, 1, Mods::default());
    }

    /// `pointer_down` for the `clicks`th press in a row at about the same place (a second is a
    /// double click, a third a triple click) with the modifier keys held. In a text field, one
    /// click puts the caret (Shift: grows the selection to it), two select a word, three a
    /// paragraph, and dragging with the button down grows the selection by the same unit.
    pub fn pointer_down_with(&mut self, x: f32, y: f32, clicks: u8, mods: Mods) {
        self.note(Why::Input);
        if self.inspect_press(Point::new(x, y)) {
            return;
        }
        self.hold(x, y, clicks, mods);
        self.settle_focus();
    }

    fn hold(&mut self, x: f32, y: f32, clicks: u8, mods: Mods) {
        self.ensure_layout();
        let p = Point::new(x, y);
        self.pointer = Some(p);
        let mut path = self.path_at(p);
        self.set_hover(&path);
        self.tip_hide();
        if let Some(o) = self.top_overlay()
            && !self.in_top(&path, o)
        {
            // A press outside an open overlay closes it, and goes on to what is under it only
            // when the overlay says so.
            self.keyboard = false;
            self.press = None;
            if !self.dismiss_outside(p) {
                return;
            }
            self.ensure_layout();
            path = self.path_at(p);
            self.set_hover(&path);
            if let Some(o) = self.top_overlay()
                && !self.in_top(&path, o)
            {
                return;
            }
        }
        self.keyboard = false;
        self.press = None;
        // A press anywhere but on them closes the overlays that keep the focus where it is.
        self.dismiss_quiet(&path);
        if path.iter().any(|&i| self.nodes[i].props.disabled) {
            return;
        }
        if self.grip_press(&path, p) {
            return;
        }
        if self.bar_press(&path, p) {
            return;
        }
        // A press on an overlay that keeps the focus where it is leaves it there.
        let quiet = path.iter().any(|&i| {
            self.nodes[i]
                .props
                .overlay
                .as_deref()
                .is_some_and(|o| o.keep_focus)
        });
        let focus = if quiet {
            self.focus
        } else {
            path.iter()
                .rev()
                .find_map(|&i| {
                    let p = &self.nodes[i].props;
                    if p.focusable {
                        Some(i)
                    } else if p.press_to_field {
                        self.field_in(i)
                    } else {
                        None
                    }
                })
                .map(|i| self.nodes[i].id)
        };
        let gained = self.focus != focus;
        if !quiet {
            self.set_focus(focus, false);
        }
        let target = path
            .iter()
            .rev()
            .copied()
            .find(|&i| Self::presses(&self.nodes[i]));
        let drag = path
            .iter()
            .rev()
            .copied()
            .find(|&i| self.nodes[i].props.on_drag.is_some());
        let pick = path
            .iter()
            .rev()
            .copied()
            .find(|&i| self.nodes[i].props.draggable.is_some());
        let double = (clicks == 2)
            .then(|| {
                path.iter()
                    .rev()
                    .copied()
                    .find(|&i| self.nodes[i].props.on_double_click.is_some())
            })
            .flatten();
        if let Some(i) = target {
            self.set_pressed(i, true);
        }
        let field = focus
            .and_then(|id| self.index_of(id))
            .filter(|&i| self.nodes[i].field.is_some() && path.contains(&i));
        self.press = Some(Press {
            target: target.map(|i| self.nodes[i].id),
            drag: drag.map(|i| Drag {
                id: self.nodes[i].id,
                start: p,
                rtl: self.nodes[i].rtl,
                moved: false,
                scrolled: if self.nodes[i].props.drag_from_press {
                    self.scrolled_around(i)
                } else {
                    Vec::new()
                },
                held: (self.nodes[i].props.on_drag.clone())
                    .filter(|_| self.nodes[i].props.drag_from_press),
            }),
            field: field.map(|i| self.nodes[i].id),
            clicks,
            mods,
            double: double.map(|i| self.nodes[i].id),
            pan: self.zoom_press(&path, p),
            out: self.out_press(&path, p),
            pick: pick.and_then(|i| {
                Some(dragging::Pick {
                    id: self.nodes[i].id,
                    start: p,
                    payload: self.nodes[i].props.draggable.clone()?,
                })
            }),
            ..Press::default()
        });
        if let Some(fi) = field {
            self.field_press(fi, p, clicks, mods, gained);
        }
        self.select_press(&path, p, clicks, mods, field.is_some());
        self.drag(p, DragPhase::Start);
    }

    /// The primary button went up at `(x, y)`. A press fires when the pointer is over the
    /// element the button went down on, even if it went off it and came back meanwhile. True
    /// when its handler ran.
    pub fn pointer_up(&mut self, x: f32, y: f32) -> bool {
        self.note(Why::Input);
        let pressed = self.release(x, y);
        self.settle_focus();
        pressed
    }

    fn release(&mut self, x: f32, y: f32) -> bool {
        self.ensure_layout();
        let p = Point::new(x, y);
        self.pointer = Some(p);
        if self.carrying() {
            // A held element is dropped; nothing is pressed.
            let dropped = self.dnd_release(p);
            let path = self.path_at(p);
            self.set_hover(&path);
            return dropped;
        }
        let path = self.path_at(p);
        self.set_hover(&path);
        self.drag(p, DragPhase::End);
        if let Some(id) = self.press.as_ref().and_then(|p| p.field) {
            let (clicks, mods) = self
                .press
                .as_ref()
                .map_or((1, Mods::default()), |p| (p.clicks, p.mods));
            self.field_release(id, p, clicks, mods);
        }
        self.bar_release();
        let Some(press) = self.press.take() else {
            return false;
        };
        let clicks = press.clicks.max(1);
        let mut ran = false;
        if let Some(i) = press.target.and_then(|id| self.index_of(id)) {
            self.set_pressed(i, false);
            if path.contains(&i) && !self.is_disabled(i) {
                self.click_count = clicks;
                self.click_mods = press.mods;
                ran = self.press(i);
                self.click_count = 1;
                self.click_mods = Mods::default();
            }
        }
        // The second press of a double click, let go where it began.
        if let Some(i) = press.double.and_then(|id| self.index_of(id))
            && path.contains(&i)
            && !self.is_disabled(i)
            && let Some(h) = self.nodes[i].props.on_double_click.clone()
        {
            self.click_count = clicks;
            self.click_mods = press.mods;
            self.act(|s, a| h(s, a));
            self.click_count = 1;
            self.click_mods = Mods::default();
            ran = true;
        }
        // A double click on a `picture_view` zooms in or out.
        if clicks == 2
            && let Some(pan) = press.pan
            && path.iter().any(|&i| self.nodes[i].id == pan.id)
        {
            self.zoom_double(pan.id, p);
            ran = true;
        }
        ran
    }

    /// The pointer shape for where the pointer is: the one the deepest hovered element that
    /// names one asks for.
    pub fn cursor(&self) -> Cursor {
        if self.carrying() {
            return Cursor::Grabbing;
        }
        self.hover_path()
            .iter()
            .rev()
            .find_map(|&i| self.nodes[i].props.cursor)
            .unwrap_or_default()
    }

    // ---- Focus and keys ----

    /// The key of the element that has the focus. `None` when nothing has it, or what has it
    /// has no key (the tree dump says `focused` either way).
    pub fn focused(&self) -> Option<Key> {
        let i = self.index_of(self.focus?)?;
        self.nodes[i].props.key.clone()
    }

    /// Gives the focus to the element with this key. False when there is none, or it cannot
    /// take focus (not focusable, or disabled). The ring shows if the last input was a key.
    pub fn focus(&mut self, key: &str) -> bool {
        self.note(Why::Input);
        self.ensure_layout();
        self.pending_focus = None;
        self.try_focus(key)
    }

    /// Takes the focus from whatever has it.
    pub fn blur(&mut self) {
        self.note(Why::Input);
        self.pending_focus = None;
        self.set_focus(None, false);
    }

    fn try_focus(&mut self, key: &str) -> bool {
        let Some(i) = self.find_key(key) else {
            return false;
        };
        if !self.can_focus(i) {
            return false;
        }
        let id = self.nodes[i].id;
        self.set_focus(Some(id), self.keyboard);
        if self.keyboard {
            self.request_scroll(ReqKind::IntoNode(id));
        }
        true
    }

    /// A key went down. It goes to the `on_key` of the element in focus, then of each element
    /// around it outward, until one returns true. Unhandled, matching `El::shortcuts` tables run
    /// from the focused element outward (stopping at an open overlay or modal barrier), then the
    /// window's `Runtime::set_shortcuts` table. After shortcuts, Tab and Shift+Tab move the focus
    /// through the focusable elements in tree order, wrapping at the ends; Space and Enter
    /// press the focused element when it has `on_press`; and when the focus is in a scroll
    /// view that can move that way, the arrow keys, Page Up and Down, Home and End, and Space
    /// (Shift+Space goes back) scroll it. True when the key did something.
    pub fn key_down(&mut self, ev: &KeyEvent) -> bool {
        self.note(Why::Input);
        let handled = self.dispatch_key(ev);
        self.settle_focus();
        handled
    }

    fn dispatch_key(&mut self, ev: &KeyEvent) -> bool {
        self.ensure_layout();
        if self.inspect_key(ev) {
            return true;
        }
        self.tip_hide();
        self.keyboard = true;
        if !self.key_last {
            self.key_last = true;
            self.light_slides = true;
            self.relight();
        }
        if ev.key == "Escape" && self.dnd_cancel() {
            // A held element goes back where it was.
            return true;
        }
        let focus = self.focus.and_then(|id| self.index_of(id));
        let mut handled = false;
        let mut ran = false;
        // With nothing focused a key goes to the root, as if it held the focus.
        let mut at = focus.or((!self.nodes.is_empty()).then_some(0));
        let mut act = Act::new();
        act.set_context(Mods::default(), self.apple_keys);
        // Whether a handler that ran changed what the view reads: each says so for itself.
        let mut changed = false;
        while let Some(i) = at {
            // A disabled element the focus can still reach (`focus_when_disabled`) hears no key.
            let off = self.nodes[i].props.disabled;
            // The keys of a field belong to the input method while it composes: its `on_key` does
            // not see them, as the field's own keys do not.
            let composing = Some(i) == focus
                && self.nodes[i]
                    .field
                    .as_deref()
                    .is_some_and(|f| f.buf.is_composing());
            if !off && let Some(h) = self.nodes[i].props.on_key.clone().filter(|_| !composing) {
                ran = true;
                act.set_rtl(self.nodes[i].rtl);
                let done = h(&mut *self.state, &mut act, ev);
                changed |= !act.take_kept();
                if done {
                    self.keys_heard(i);
                    handled = true;
                    break;
                }
            }
            if !off && Some(i) == focus && self.nodes[i].field.is_some() && self.field_key(i, ev) {
                handled = true;
                break;
            }
            if self.nodes[i].props.nav.is_some() && self.nav_key(i, focus, ev) {
                handled = true;
                break;
            }
            at = self.key_parent(i);
        }
        if ran {
            if changed {
                self.state_changed();
            }
            self.apply(act);
        }
        if !handled && let Some(h) = self.shortcut_action(focus, ev) {
            self.act(|s, a| h(s, a));
            return true;
        }
        if handled || self.default_key(focus, ev) {
            return true;
        }
        let Some(h) = self.key_window.clone() else {
            return false;
        };
        self.act(|s, a| h(s, a, ev))
    }

    /// What a key does that no `on_key` took: copy, select all, paste into an element that
    /// takes one (`El::on_text_paste`), Tab, Enter and Space on a button, the scroll keys.
    fn default_key(&mut self, focus: Option<usize>, ev: &KeyEvent) -> bool {
        if context::is_context_key(ev) {
            return self.context_key(focus);
        }
        if let Some(i) = focus
            && !self.nodes[i].props.disabled
            && self.zoom_key(i, ev)
        {
            return true;
        }
        if self.browse_toggle_key(ev) {
            return true;
        }
        if self.browse && self.focused_field().is_none() && self.browse_key(ev) {
            return true;
        }
        if ev.mods.cmd && !ev.mods.ctrl && !ev.mods.alt && !ev.mods.shift {
            match ev.key.to_ascii_lowercase().as_str() {
                "c" => return self.copy_selection(),
                "a" => return self.select_all_content(),
                "v" if self.focused_field().is_none() => return self.paste_outside_fields(None),
                _ => {}
            }
        }
        let m = ev.mods;
        if m.ctrl || m.alt || m.cmd {
            return false;
        }
        if ev.key == "Escape" && !m.shift {
            return self.dismiss_top();
        }
        match ev.key.as_str() {
            "Tab" => self.move_focus(!m.shift),
            "Enter" | "Space" | " " => focus.is_some_and(|i| {
                if self.nodes[i].props.disabled {
                    false
                } else if Self::presses(&self.nodes[i]) {
                    self.press(i)
                } else {
                    self.scroll_key(i, ev)
                }
            }),
            "ArrowUp" | "ArrowDown" | "ArrowLeft" | "ArrowRight" | "PageUp" | "PageDown"
            | "Home" | "End" => focus.is_some_and(|i| self.scroll_key(i, ev)),
            _ => false,
        }
    }

    // ---- Inside ----

    fn run(&mut self, handler: &Handler) -> bool {
        self.act(|s, a| handler(s, a));
        true
    }

    /// Whether pressing the node does something: it has `on_press`, or is a link of a
    /// paragraph with `on_link`.
    fn presses(n: &Node) -> bool {
        n.props.on_press.is_some() || (n.props.link.is_some() && n.props.on_link.is_some())
    }

    /// Presses the node: runs its `on_press`, or, for a link, the paragraph's `on_link` with
    /// its address. False when it has neither.
    fn press(&mut self, i: usize) -> bool {
        let p = &self.nodes[i].props;
        if let Some(h) = p.on_press.clone() {
            return self.run(&h);
        }
        if let (Some(link), Some(h)) = (&p.link, p.on_link.clone()) {
            let url = link.url.clone();
            self.act(|s, a| h.run(s, a, &url));
            return true;
        }
        false
    }

    /// Runs `f` with the state and an `Act` for it to write its requests in; marks the state
    /// changed, then does what was asked.
    fn act<R>(&mut self, f: impl FnOnce(&mut AnyState, &mut Act) -> R) -> R {
        let mut act = Act::clicked(self.click_count);
        act.set_context(self.click_mods, self.apple_keys);
        let r = f(&mut *self.state, &mut act);
        if !act.take_kept() {
            self.note(Why::State);
            self.state_changed();
        }
        self.apply(act);
        r
    }

    /// Does what a handler asked, in the order it asked. None of it moves or removes a node, so
    /// it is safe in the middle of input that holds indices into the nodes: what needs a layout
    /// waits for the next one (`after_layout`).
    fn apply(&mut self, act: Act) {
        for request in act.into_requests() {
            match request {
                Request::Focus(key) => {
                    if self.focused().as_ref() == Some(&key) || !self.try_focus(key.as_str()) {
                        // The handler may add, enable, or reparent the element.
                        self.pending_focus = Some(key);
                    }
                }
                Request::After(later) => self.delay(later),
                Request::CancelAfter(name) => self.delays.retain(|d| !d.is(&name)),
                Request::CancelPress => {
                    if let Some(press) = &mut self.press {
                        let target = press.target.take();
                        press.double = None;
                        if let Some(i) = target.and_then(|id| self.index_of(id)) {
                            self.set_pressed(i, false);
                        }
                    }
                }
                Request::Blur => {
                    self.pending_focus = None;
                    self.set_focus(None, false);
                }
                Request::FocusNext => {
                    self.pending_focus = None;
                    self.move_focus(true);
                }
                Request::FocusPrev => {
                    self.pending_focus = None;
                    self.move_focus(false);
                }
                Request::Scheme(choice) => self.set_scheme(choice),
                Request::Theme(theme) => self.set_theme(*theme),
                Request::Themes(themes) => {
                    let (light, dark) = *themes;
                    self.set_themes(light, dark);
                }
                Request::ReducedMotion(on) => self.set_reduced_motion(on),
                Request::Direction(d) => self.set_direction(d),
                Request::Strings(t) => self.set_strings(*t),
                Request::Formats(f) => self.set_formats(*f),
                Request::Locales(l) => self.set_locale_override(l),
                Request::ScrollIntoView(key) => self.request_scroll(ReqKind::Into(key, false)),
                Request::GlideIntoView(key) => self.request_scroll(ReqKind::Into(key, true)),
                Request::ScrollToEnd(key) => self.request_scroll(ReqKind::End(key, 0, f64::NAN)),
                Request::ScrollToRow(key, row, align) => self.request_row(key, row, align),
                Request::Find(query, options) => {
                    self.find_reqs.push(finding::FindReq::Set(query, options));
                    self.settle_stale = true;
                }
                Request::FindNext => {
                    self.find_reqs.push(finding::FindReq::Next);
                    self.settle_stale = true;
                }
                Request::FindPrev => {
                    self.find_reqs.push(finding::FindReq::Prev);
                    self.settle_stale = true;
                }
                Request::FindClear => {
                    self.find_reqs.push(finding::FindReq::Clear);
                    self.settle_stale = true;
                }
                Request::ScrollCentre(key) => self.request_centre(gliding::Centre::Element(key)),
                Request::ScrollCentreRow(key, row) => {
                    self.request_centre(gliding::Centre::Row(key, row));
                }
                Request::ScrollCentreInRow(list, row, target) => {
                    self.request_centre(gliding::Centre::RowElement(list, row, target));
                }
                Request::StopScroll(key) => self.stop_glide(&key),
                Request::Wheel(settings) => self.set_wheel(settings),
                Request::DoubleClick(secs) => self.set_double_click_interval(secs),
                Request::Pacing(p) => self.set_pacing(p),
                Request::UnsteeredFps(fps) => self.pacing.unsteered_fps = fps,
                Request::Copy(text) => self.copy(text),
                Request::CopyRich(item) => self.copy_item(*item),
                Request::CopyPicture(picture) => {
                    self.copy_picture(&picture);
                }
                Request::Zoom(key, scale) => self.ask_after_layout(AfterLayout::Zoom(key, scale)),
                Request::FileAction(what, path) => self.file_action(what, path),
                Request::CopySelection { markdown } => {
                    self.copy_selected(markdown);
                }
                Request::Select(key, from, to) => self.pending_selects.push((key, from, to)),
                Request::InsertMark(key, text, mark) => {
                    self.pending_marks.push((key, text, mark));
                }
                Request::ReplaceWord(key, range, text) => {
                    self.pending_words.push((key, range, text));
                    self.list = None;
                }
                Request::Frame => self.list = None,
                Request::OpenPanel(tag, options) => {
                    self.show_panel(PanelRequest {
                        tag,
                        options: PanelOptions::Open(options),
                    });
                }
                Request::SavePanel(tag, options) => {
                    self.show_panel(PanelRequest {
                        tag,
                        options: PanelOptions::Save(options),
                    });
                }
                Request::OpenUrl(url) => self.open_link(url),
                Request::ShowAddress(name) => self.show_address(name),
                Request::Travel(by) => self.travel(by),
                Request::Share(text) => self.share_text(text),
                Request::OpenWindow(opening) => self.open_asked(opening),
                Request::CloseWindow(id) => self.close_asked(id),
                Request::Quit => self.ask_app(AppRequest::Quit),
                Request::ShowMain => self.ask_app(AppRequest::ShowMain),
                Request::BringForward(id) => self.ask_app(AppRequest::BringForward(id)),
                Request::Badge(label) => self.ask_app(AppRequest::Badge(label)),
                Request::Title(title) => self.set_title(title),
                Request::RepresentedFile(path, edited) => self.set_represented_file(path, edited),
                Request::CaretBrowsing(on) => {
                    self.ask_after_layout(AfterLayout::CaretBrowsing(on));
                }
                Request::Announce(text, live) => self.announce(text, live),
                Request::Video(call) => self.video_asked(*call),
                Request::Sound(call) => self.sound_asked(*call),
                Request::StopSounds => self.stop_sounds(),
                Request::Record(cmd) => self.record_asked(cmd),
                Request::Notify(n) => self.notify_asked(*n),
                Request::NotificationPermission { request } => self.permission_asked(request),
                Request::Credential(call) => self.credential_asked(*call),
                Request::LaunchAtLogin(on) => self.login_asked(on),
                Request::Window(request) => self.window_asked(request),
                Request::MinSize(size) => {
                    self.app.options.limits.min = size.map(|(w, h)| Size::new(w, h));
                }
                Request::MaxSize(size) => {
                    self.app.options.limits.max = size.map(|(w, h)| Size::new(w, h));
                }
                Request::Aspect(aspect) => self.app.options.limits.aspect = aspect,
                Request::CloseContextMenu => self.close_auto_menu(),
                Request::LookUp(text) => self.look_up(text),
                Request::SavePicture(picture) => self.save_picture(picture),
                Request::MenuHover(key, has_sub) => self.menu_hover(key, has_sub),
                Request::MenuOpen(key, first) => self.menu_open(key, first),
                Request::MenuClose(key, back) => self.menu_close(key, back),
                Request::FieldEdit(id, command) => self.pending_edits.push((id, command)),
                Request::SelectionAction(id) => self.selection_action(id),
            }
        }
    }

    /// At the end of an input: a focus request that waited for the view is met now, so that
    /// `focused` is right when the call returns, and so is what else its handlers asked that
    /// needs a layout. (Not earlier, while the input still holds indices into the nodes the view
    /// is about to replace.)
    fn settle_focus(&mut self) {
        if self.pending_focus.is_some()
            || !self.pending_words.is_empty()
            || !self.after_layout.is_empty()
        {
            self.ensure_layout();
        }
    }

    fn ask_after_layout(&mut self, what: AfterLayout) {
        self.after_layout.push(what);
        // A frame is due even when the handler changed nothing else.
        self.list = None;
    }

    /// Does what waited for a layout. True when there was something.
    fn do_after_layout(&mut self) -> bool {
        let asked = std::mem::take(&mut self.after_layout);
        let some = !asked.is_empty();
        for what in asked {
            match what {
                AfterLayout::Zoom(key, scale) => self.zoom_request(key, scale),
                AfterLayout::CaretBrowsing(on) => self.set_caret_browsing(on),
            }
        }
        some
    }

    fn copy(&mut self, text: String) {
        self.copy_item(ClipboardItem::text(text));
    }

    fn copy_item(&mut self, item: ClipboardItem) {
        self.clipboard_changes = self.clipboard_changes.wrapping_add(1);
        match &mut self.clipboard {
            Clipboard::Memory(slot) => *slot = Some(item),
            Clipboard::System => weft_platform::clipboard_write(&item),
        }
    }

    fn state_changed(&mut self) {
        self.view_asked();
        self.find_state_changed();
    }

    /// The view is to run again: something it asked about (where a view is scrolled, where a
    /// caret is) is not what it was, which is not a change of the state.
    fn view_asked(&mut self) {
        self.view_stale = true;
        self.app.stale = true;
        self.list = None;
    }

    /// Puts `nodes` in the place of the ones there are.
    fn set_nodes(&mut self, nodes: Vec<Node>) {
        self.nodes = nodes;
        self.stateful.clear();
        self.lively.clear();
        self.pictured.clear();
        self.nudged.clear();
        self.ids.clear();
        self.placed += 1;
        for (i, n) in self.nodes.iter().enumerate() {
            self.ids.push(n.id);
            if n.scroll.is_some() || n.list.is_some() || n.field.is_some() {
                self.stateful.push(i);
            }
            if lively(n) {
                self.lively.push(i);
            }
            if n.props.image.is_some() || n.props.video.is_some() {
                self.pictured.push(i);
            }
            if n.nudge != 0.0 {
                self.nudged.push(i);
            }
        }
    }

    fn index_of(&self, id: NodeId) -> Option<usize> {
        self.ids.iter().position(|&n| n == id)
    }

    /// The node with this key that is not leaving.
    fn find_key(&self, key: &str) -> Option<usize> {
        (0..self.nodes.len()).find(|&i| self.has_key(i, key) && !self.is_leaving(i))
    }

    fn find_leaving(&self, key: &str) -> Option<usize> {
        (0..self.nodes.len()).find(|&i| self.has_key(i, key))
    }

    fn has_key(&self, i: usize, key: &str) -> bool {
        self.nodes[i]
            .props
            .key
            .as_ref()
            .is_some_and(|k| k.as_str() == key)
    }

    /// The node or something around it is leaving: drawn still, but out of reach.
    fn is_leaving(&self, mut i: usize) -> bool {
        loop {
            if self.nodes[i].leaving {
                return true;
            }
            match self.nodes[i].parent {
                Some(p) => i = p,
                None => return false,
            }
        }
    }

    /// The box of a node where it is drawn in the window: carried by its own transform and
    /// by those of everything around it.
    fn on_screen(&self, i: usize) -> Rect {
        let mut r = self.nodes[i].shape().0;
        let mut at = Some(i);
        while let Some(j) = at {
            let (_, xf) = self.nodes[j].shape();
            if !xf.is_identity() {
                r = xf.map_rect(&r);
            }
            at = self.frame_parent(j);
            // What is in the parent is carried by its shift (a scroll offset, a list's rows).
            if let Some(p) = at {
                let (dx, dy) = self.nodes[p].shift;
                if (dx, dy) != (0.0, 0.0) {
                    r = Rect::new(r.x + dx as f32, r.y + dy as f32, r.w, r.h);
                }
            }
        }
        r
    }

    /// The box of a node at its settled layout and static transform, ignoring transient animations
    /// such as a button's `pressed_scale` bounce. Used to anchor popovers, dropdowns, and selects
    /// so they never open shifted or narrower while their trigger springs back from a press.
    pub(super) fn on_screen_settled(&self, i: usize) -> Rect {
        let mut r = self.nodes[i].rect;
        let mut at = Some(i);
        while let Some(j) = at {
            let n = &self.nodes[j];
            let p = &n.props;
            let xf = crate::motion::transform(
                n.rect,
                p.translate,
                p.scale,
                p.rotate,
                p.rotate_x,
                p.rotate_y,
                p.perspective,
                p.transform_origin,
            );
            let xf = n.turned(&n.rect, xf);
            if !xf.is_identity() {
                r = xf.map_rect(&r);
            }
            let (cx, cy) = n.carried();
            if cx != 0.0 || cy != 0.0 {
                r = Rect::new(r.x + cx, r.y + cy, r.w, r.h);
            }
            at = self.frame_parent(j);
            if let Some(p) = at {
                let (dx, dy) = self.nodes[p].shift;
                if (dx, dy) != (0.0, 0.0) {
                    r = Rect::new(r.x + dx as f32, r.y + dy as f32, r.w, r.h);
                }
            }
        }
        r
    }

    /// The node an overlay's frame is not in: an overlay is placed in the window, whatever it
    /// was written inside of (a row of a list, a part kept by `memo`), so what is around it
    /// neither shifts, clips, scrolls nor carries it. Its keys go to the window's root after it.
    pub(super) fn frame_parent(&self, i: usize) -> Option<usize> {
        if i != 0 && self.nodes[i].props.overlay.is_some() {
            None
        } else {
            self.nodes[i].parent
        }
    }

    /// The theme node `i` is drawn with: that of the part it is in (`Cx::themed`), or the window's.
    pub(super) fn theme_at(&self, i: usize) -> &Theme {
        keep::part_theme(&self.nodes, i).map_or(&self.theme, |t| t)
    }

    /// The node that hears a key after node `i` did: its parent, or the root for an overlay.
    fn key_parent(&self, i: usize) -> Option<usize> {
        if i != 0 && self.nodes[i].props.overlay.is_some() {
            Some(0)
        } else {
            self.nodes[i].parent
        }
    }

    /// Whether the node can take the focus: it is focusable and not disabled, or disabled by its
    /// own say and asked to be reached anyway (`focus_when_disabled`).
    fn can_focus(&self, i: usize) -> bool {
        let n = &self.nodes[i];
        n.props.focusable
            && (!self.is_disabled(i)
                || (n.props.a11y.focus_disabled
                    && n.props.disabled
                    && n.parent.is_none_or(|p| !self.is_disabled(p))))
    }

    /// The node or something around it is disabled.
    fn is_disabled(&self, mut i: usize) -> bool {
        loop {
            if self.nodes[i].props.disabled {
                return true;
            }
            match self.nodes[i].parent {
                Some(p) => i = p,
                None => return false,
            }
        }
    }

    /// The first text field in `i` that can take the focus.
    fn field_in(&self, i: usize) -> Option<usize> {
        let n = &self.nodes[i];
        if n.props.disabled {
            None
        } else if n.field.is_some() {
            Some(i)
        } else {
            n.children.iter().find_map(|&c| self.field_in(c))
        }
    }

    /// The nodes from the root down to the deepest one the point is on, which is on top.
    /// Empty when the point is on none.
    fn path_at(&self, p: Point) -> Vec<usize> {
        let mut path = self.path_through(p);
        // What is under an open overlay does not answer: only the window is where the pointer is.
        if let Some(o) = self.top_overlay()
            && !self.in_top(&path, o)
        {
            path.truncate(1);
        }
        path
    }

    /// What the pointer's hover is on at `p`: [`path_at`](Self::path_at), and also the element
    /// an open overlay lets the hover through to (`El::hover_through`).
    fn hover_path_at(&self, p: Point) -> Vec<usize> {
        let mut path = self.path_through(p);
        if let Some(o) = self.top_overlay()
            && !self.in_top(&path, o)
            && !self.hovers_through(&path, o)
        {
            path.truncate(1);
        }
        path
    }

    /// The nodes from the root down to the deepest one the point is on, as if no overlay held
    /// the pointer.
    fn path_through(&self, p: Point) -> Vec<usize> {
        let mut path = Vec::new();
        if !self.nodes.is_empty() {
            // The overlays are above what they were written in, the last in the tree on top;
            // each is in the window's space.
            let over = (1..self.nodes.len())
                .rev()
                .filter(|&i| self.nodes[i].props.overlay.is_some() && !self.is_leaving(i));
            let mut hit = false;
            for i in over {
                let mut up = vec![0];
                if self.descend(i, p, &mut up) {
                    path = up;
                    hit = true;
                    break;
                }
            }
            if !hit {
                self.descend(0, p, &mut path);
            }
        }
        path
    }

    /// `p` is in the space of the node's parent; the node's own transform carries its box and
    /// what is in it away from the layout.
    fn descend(&self, i: usize, p: Point, path: &mut Vec<usize>) -> bool {
        let n = &self.nodes[i];
        if n.leaving {
            return false;
        }
        if n.lift.is_some() {
            // A held element is where the pointer has it, and is not under it.
            return false;
        }
        if n.props.ignore_pointer {
            return false;
        }
        if n.props.overlay.as_deref().is_some_and(|o| o.passive) {
            // A tooltip is not there for the pointer.
            return false;
        }
        let (rect, xf) = n.shape();
        let p = if xf.is_identity() {
            p
        } else {
            match xf.invert().and_then(|inv| inv.apply(p)) {
                Some(p) => p,
                None => return false,
            }
        };
        if n.clips() && !rect.contains(p) {
            return false;
        }
        path.push(i);
        // What is in the node is where its shift puts it: the point is that much the other way.
        let inner = Point::new(p.x - n.shift.0 as f32, p.y - n.shift.1 as f32);
        // What is kept at the top of a scroll view is over what passes under it, and a child
        // with a higher z-index is over its siblings: the topmost is found first.
        for &c in keep::stack(&self.nodes, i).iter().rev() {
            // An overlay is not where it was written: it is found first, from the window.
            if self.nodes[c].props.overlay.is_none() && self.descend(c, inner, path) {
                return true;
            }
        }
        let inside = if n.props.link.is_some() {
            n.frags.iter().any(|f| f.contains(p))
        } else {
            rect.contains(p)
        };
        if inside {
            return true;
        }
        path.pop();
        false
    }

    /// The nodes the pointer is over, root first.
    fn hover_path(&self) -> Vec<usize> {
        (0..self.nodes.len())
            .filter(|&i| self.nodes[i].hovered)
            .collect()
    }

    /// Tells the elements on `path` that hear the pointer where it is in their boxes: all of
    /// them when it moved (`moved`) or a view ran since they were last told, else those whose
    /// box moved or changed size under it (a layout under a pointer at rest).
    fn tell_pointer(&mut self, path: &[usize], p: Point, moved: bool) {
        let mut told = Vec::new();
        for &i in path {
            let n = &self.nodes[i];
            if let Some(h) = &n.props.on_pointer_move {
                let (h, id, reads) = (h.clone(), n.id, n.props.pointer_reads);
                let r = self.on_screen(i);
                told.push((
                    h,
                    id,
                    Point::new(p.x - r.x, p.y - r.y),
                    Size::new(r.w, r.h),
                    reads,
                ));
            }
        }
        let before = std::mem::take(&mut self.pointer_told);
        for (h, id, at, size, reads) in told {
            let last = before.iter().find(|t| t.id == id);
            // An element whose keys moved on from what the pointer read keeps what they said
            // until the pointer moves.
            let keyed = !moved && last.is_some_and(|t| t.keyed);
            self.pointer_told.push(Told {
                id,
                at,
                size,
                reads,
                keyed,
            });
            let same = last.is_some_and(|t| (t.at, t.size, t.reads) == (at, size, reads));
            if !moved && (keyed || same) {
                continue;
            }
            self.act(|s, a| {
                a.set_pointer(p, size);
                h(s, a, at)
            });
        }
    }

    /// The keys went to element `i`, which took them: under a pointer at rest, it is not told
    /// the pointer again until it moves.
    fn keys_heard(&mut self, i: usize) {
        let id = self.nodes[i].id;
        if let Some(t) = self.pointer_told.iter_mut().find(|t| t.id == id) {
            t.keyed = true;
        }
    }

    /// Makes `path` (root first) the hovered nodes and tells the ones that changed.
    fn set_hover(&mut self, path: &[usize]) {
        self.tip_follow(path);
        let mut left = Vec::new();
        let mut entered = Vec::new();
        // The links the pointer left and came over: what to tell, and where each is.
        let mut links_left = Vec::new();
        let mut links_entered = Vec::new();
        let mut changed = false;
        let mut invalidated = Vec::new();
        for (i, n) in self.nodes.iter_mut().enumerate() {
            let now = path.binary_search(&i).is_ok();
            if n.hovered == now {
                continue;
            }
            n.hovered = now;
            changed = true;
            if n.props.hover_fill.is_some()
                || n.props.hover_border.is_some()
                || n.props.link.is_some()
            {
                self.list = None;
                self.targets_stale = true;
                invalidated.push(i);
            }
            if let Some(sc) = n.scroll.as_deref_mut()
                && !self.theme.scrollbar.on_scroll_only
            {
                // The bars show while the pointer is over the view, and fade after it left.
                sc.wake();
                self.bars_fading = true;
                self.list = None;
                invalidated.push(i);
            }
            if let Some(h) = &n.props.on_hover {
                if now { &mut entered } else { &mut left }.push(h.clone());
            }
            if let (Some(h), Some(l)) = (&n.props.on_link_hover, &n.props.link) {
                let hover = (l.url.clone(), n.props.label.clone().unwrap_or_default());
                if now {
                    links_entered.push((h.clone(), hover, i));
                } else {
                    links_left.push(h.clone());
                }
            }
        }
        for i in invalidated {
            keep::invalidate_paint(&mut self.nodes, i);
        }
        if changed {
            // The pointer went over something else: it, not the keyboard, is what acts now.
            self.key_last = false;
            self.relight();
        }
        // Something that shows on hover shows or goes.
        if changed && self.nodes.iter().any(|n| n.props.reveal.is_some()) {
            self.list = None;
            self.targets_stale = true;
        }
        for (h, on) in left
            .iter()
            .map(|h| (h, false))
            .chain(entered.iter().map(|h| (h, true)))
        {
            self.act(|s, a| h(s, a, on));
        }
        for h in &links_left {
            self.act(|s, a| h(s, a, None));
        }
        for (h, (url, label), i) in links_entered {
            let rect = self.on_screen(i);
            let hover = LinkHover { url, label, rect };
            self.act(|s, a| h(s, a, Some(&hover)));
        }
    }

    fn set_pressed(&mut self, i: usize, on: bool) {
        if self.nodes[i].pressed != on {
            // What looks otherwise while this press is held changes too.
            let poses = self.holds_poses(i);
            let n = &mut self.nodes[i];
            n.pressed = on;
            if n.props.pressed_fill.is_some()
                || n.props.pressed_scale.is_some()
                || n.props.hover_fill.is_some()
                || n.props.hover_border.is_some()
                || poses
            {
                self.list = None;
                self.targets_stale = true;
                keep::invalidate_paint(&mut self.nodes, i);
            }
        }
    }

    /// The press target shows pressed while the pointer is over it, and gives that up when
    /// the pointer is not; the press itself is not given up, so the pointer can come back
    /// with the button still down and a release over the target presses.
    fn arm_press(&mut self, path: &[usize]) {
        let Some(id) = self.press.as_ref().and_then(|p| p.target) else {
            return;
        };
        if let Some(i) = self.index_of(id) {
            self.set_pressed(i, path.contains(&i));
        }
    }

    /// What the pointer is over is `path`: hover and a held press follow it.
    fn follow(&mut self, path: &[usize]) {
        self.set_hover(path);
        self.arm_press(path);
    }

    /// The views around node `i` that scroll, and how far each is.
    fn scrolled_around(&self, i: usize) -> Vec<(NodeId, (f64, f64))> {
        std::iter::successors(self.frame_parent(i), |&j| self.frame_parent(j))
            .filter_map(|j| {
                let s = self.nodes[j].scroll.as_ref()?;
                Some((self.nodes[j].id, (s.x, s.y)))
            })
            .collect()
    }

    fn drag(&mut self, p: Point, phase: DragPhase) {
        let Some(d) = self.press.as_ref().and_then(|p| p.drag.as_ref()) else {
            return;
        };
        let handler = d.held.clone().or_else(|| {
            self.index_of(d.id)
                .and_then(|i| self.nodes[i].props.on_drag.clone())
        });
        let at = self.index_of(d.id).map(|i| self.on_screen(i));
        let around = self
            .index_of(d.id)
            .and_then(|i| self.nodes[i].parent)
            .map(|i| self.on_screen(i));
        // What scrolled under the pointer since the press is a way it went as well, once the
        // pointer has gone a way itself: a click on a page that is still scrolling drags nothing.
        let (mut dx, mut dy) = (p.x - d.start.x, p.y - d.start.y);
        let moved = d.moved || dx.hypot(dy) >= dragging::SLOP;
        for (id, was) in d.scrolled.iter().filter(|_| moved) {
            let now = self
                .index_of(*id)
                .and_then(|i| self.nodes[i].scroll.as_ref());
            if let Some(now) = now {
                dx += (now.x - was.0) as f32;
                dy += (now.y - was.1) as f32;
            }
        }
        let mods = self.press.as_ref().map_or(Mods::default(), |p| p.mods);
        let ev = DragEvent {
            rtl: d.rtl,
            phase,
            dx,
            dy,
            at: at.map_or(p, |r| Point::new(p.x - r.x, p.y - r.y)),
            size: at.map_or(Size::new(0.0, 0.0), |r| Size::new(r.w, r.h)),
            within: around.map_or(Size::new(0.0, 0.0), |r| Size::new(r.w, r.h)),
        };
        if phase == DragPhase::End
            && let Some(press) = &mut self.press
        {
            press.drag = None;
        } else if let Some(d) = self.press.as_mut().and_then(|p| p.drag.as_mut()) {
            d.moved = moved;
        }
        if let Some(h) = handler {
            // The keys held when the button went down (`Act::mods`): Shift adds to a choice.
            self.click_mods = mods;
            self.act(|s, a| h(s, a, ev));
            self.click_mods = Mods::default();
        }
    }

    fn set_focus(&mut self, id: Option<NodeId>, visible: bool) {
        if self.focus != id || self.focus_visible != visible {
            let old = self.focus;
            self.focus = id;
            self.focus_visible = visible;
            self.list = None;
            self.a11y.stale = true;
            self.light_slides |= visible;
            self.relight();
            if old != id {
                self.field_focus_changed(old, id);
                self.focus_moved();
                self.subs_focus_moved();
                self.focus_handlers(old, id);
            } else {
                // The focus stayed but now shows or hides: a view that asked whether it shows
                // runs again.
                self.focus_moved();
            }
        }
    }

    /// Where the focus is, as keys: what a view asks about it.
    fn focus_path(&self) -> FocusPath {
        let mut path = FocusPath {
            visible: self.focus.is_some() && self.focus_visible,
            ..FocusPath::default()
        };
        path.held = self
            .press
            .as_ref()
            .and_then(|p| p.drag.as_ref())
            .and_then(|d| self.index_of(d.id))
            .and_then(|i| self.nodes[i].props.key.clone());
        let mut at = self.focus.and_then(|id| self.index_of(id));
        if let Some(i) = at {
            path.focused = self.nodes[i].props.key.clone();
        }
        while let Some(i) = at {
            if let Some(k) = &self.nodes[i].props.key {
                path.within.push(k.clone());
            }
            at = self.nodes[i].parent;
        }
        path
    }

    /// The focus moved: the view runs again if an answer it was given is not the same now, and
    /// what shows while the focus is in it is looked at again.
    fn focus_moved(&mut self) {
        if !self.focus_asks.is_empty() {
            let now = self.focus_path();
            if self.focus_asks.iter().any(|a| now.answer(a) != a.answer) {
                self.state_changed();
            }
        }
        if self.nodes.iter().any(|n| n.props.reveal.is_some()) {
            self.targets_stale = true;
            self.list = None;
        }
    }

    /// Whether the node is drawn: it is, unless it shows on hover and the pointer is not over
    /// what is around it and the focus is not in it. What is around it is its parent, or the
    /// nearest pressable element it is in: the shaft of an arrow deep in a card shows while
    /// the card is hovered or has the focus from the keyboard (a click focuses the card too,
    /// but what it reveals goes when the pointer leaves).
    fn shown(&self, i: usize) -> bool {
        let n = &self.nodes[i];
        if n.props.reveal.is_none() || n.parent.is_some_and(|p| self.nodes[p].hovered) {
            return true;
        }
        let focus = self.focus.and_then(|id| self.index_of(id));
        let mut up = n.parent;
        while let Some(p) = up {
            if self.nodes[p].props.on_press.is_some() {
                if self.nodes[p].hovered || (focus == Some(p) && self.focus_visible) {
                    return true;
                }
                break;
            }
            up = self.nodes[p].parent;
        }
        let mut at = focus;
        while let Some(j) = at {
            if j == i {
                return true;
            }
            at = self.nodes[j].parent;
        }
        false
    }

    /// Whether a node under pressable node `i` takes a pose while its press is held: one whose
    /// nearest pressable element is `i`, not one deeper in.
    fn holds_poses(&self, i: usize) -> bool {
        self.nodes[i].children.iter().any(|&c| {
            let n = &self.nodes[c];
            n.props.reveal.is_some_and(|r| r.held.is_some())
                || (n.props.on_press.is_none() && self.holds_poses(c))
        })
    }

    /// Whether a press on what is around node `i` (its nearest pressable element) is held.
    fn held(&self, i: usize) -> bool {
        let mut up = self.nodes[i].parent;
        while let Some(p) = up {
            if self.nodes[p].props.on_press.is_some() {
                return self.nodes[p].pressed;
            }
            up = self.nodes[p].parent;
        }
        false
    }

    /// The look node `i` takes from its [`Reveal`](crate::motion::Reveal) now, and the motion
    /// it moves to it on; `None` for a node without one.
    fn pose(&self, i: usize, reduced: bool) -> Option<(Away, Option<Motion>)> {
        let n = &self.nodes[i];
        let r = n.props.reveal?;
        let motion = r.motion.or(n.props.animate);
        Some(match r.held {
            // The held look comes on its own motion.
            Some(h) if self.held(i) => (Away::of(&h, reduced, n.rtl), Some(h.motion)),
            _ if self.shown(i) => (Away::PRESENT, motion),
            _ => (Away::of(&r.rest, reduced, n.rtl), motion),
        })
    }

    /// Nodes that can take the focus, in tree order. While an overlay is open, those in it: the
    /// focus does not leave it by Tab. While the focus is in a focus scope that is in the top
    /// overlay (or anywhere, when none is open), those in the innermost such scope; a scope
    /// outside the top overlay does not hold the focus.
    fn focus_order(&self) -> Vec<usize> {
        let top = self.top_overlay().unwrap_or(0);
        let mut scope = None;
        let mut at = self.focus.and_then(|id| self.index_of(id));
        while let Some(i) = at {
            if i == top {
                return self.focus_order_from(scope.unwrap_or(top));
            }
            if scope.is_none() && self.nodes[i].props.focus_scope {
                scope = Some(i);
            }
            at = self.nodes[i].parent;
        }
        self.focus_order_from(top)
    }

    /// Nodes in the subtree of `from` that can take the focus, in tree order.
    fn focus_order_from(&self, from: usize) -> Vec<usize> {
        fn walk(nodes: &[Node], from: usize, i: usize, out: &mut Vec<usize>) {
            let n = &nodes[i];
            if n.leaving || (n.props.link.is_some() && n.frags.is_empty()) {
                return;
            }
            // A disabled element is passed over, unless it asked to be reached; nothing in it is.
            if n.props.disabled {
                if n.props.focusable && n.props.a11y.focus_disabled {
                    out.push(i);
                }
                return;
            }
            // The suggestions under a field and the submenus of a menu are not in the order Tab
            // goes through; the keys of a group made of one are the group's own.
            if i != from && n.props.overlay.as_deref().is_some_and(|o| o.keep_focus) {
                return;
            }
            if n.props.focusable {
                out.push(i);
            }
            for &c in &n.children {
                walk(nodes, from, c, out);
            }
        }
        let mut out = Vec::new();
        if !self.nodes.is_empty() {
            walk(&self.nodes, from, from, &mut out);
        }
        out
    }

    fn move_focus(&mut self, forward: bool) -> bool {
        let order = self.focus_order();
        if order.is_empty() {
            return false;
        }
        let at = self
            .focus
            .and_then(|id| self.index_of(id))
            .and_then(|i| order.iter().position(|&o| o == i));
        let next = match (at, forward) {
            (Some(p), true) => (p + 1) % order.len(),
            (Some(p), false) => (p + order.len() - 1) % order.len(),
            (None, true) => 0,
            (None, false) => order.len() - 1,
        };
        let id = self.nodes[order[next]].id;
        self.set_focus(Some(id), true);
        self.request_scroll(ReqKind::IntoNode(id));
        true
    }

    /// Where the search is found in this text, in graphemes, and which one is current. Apart from
    /// `node_json`, which recurses, so that each level of a deep tree costs a small frame.
    #[inline(never)]
    fn found_json(n: &Node) -> Option<Value> {
        if n.found.is_empty() {
            return None;
        }
        let text = n.props.text.as_deref().unwrap_or("");
        let at = |b: usize| crate::select::graphemes_before(text, b);
        let found: Vec<Value> = n
            .found
            .iter()
            .map(|(r, current)| {
                if *current {
                    json!([at(r.start), at(r.end), "current"])
                } else {
                    json!([at(r.start), at(r.end)])
                }
            })
            .collect();
        Some(Value::Array(found))
    }

    /// The marks of a field, in graphemes.
    #[inline(never)]
    fn marks_json(st: &crate::field::FieldState, masked: bool) -> Option<Value> {
        if st.buf.marks().is_empty() || masked {
            return None;
        }
        let at = |b: usize| st.buf.grapheme_index(b);
        let marks: Vec<Value> = st
            .buf
            .marks()
            .iter()
            .map(|m| {
                let mut o = json!({
                    "from": at(m.range.start),
                    "to": at(m.range.end),
                    "kind": m.kind,
                    "payload": m.payload,
                });
                if let Some(s) = &m.shown {
                    o["shown"] = json!(s);
                }
                if let Some(name) = &m.name {
                    o["name"] = json!(name);
                }
                o
            })
            .collect();
        Some(Value::Array(marks))
    }

    /// One node of the tree for a script, without its children. A function of its own so that
    /// `node_json`, which recurses, holds no more than it must: each level of a deep tree costs
    /// the frame of this one only while it runs.
    #[inline(never)]
    fn node_obj(
        &self,
        i: usize,
        row: Option<usize>,
        disabled: bool,
        leaving: bool,
        to_window: &Projective,
        rect: Rect,
    ) -> serde_json::Map<String, Value> {
        let n = &self.nodes[i];
        let p = &n.props;
        let to_window = *to_window;
        let role = p.role.unwrap_or(Role::Generic);
        let mut obj = serde_json::Map::new();
        obj.insert("role".into(), json!(role.as_str()));
        if let Some(k) = &p.key {
            obj.insert("key".into(), json!(k.as_str()));
        }
        if let Some(l) = &p.label {
            obj.insert("label".into(), json!(l));
        } else if p.icon.is_some() || p.path.is_some() {
            obj.insert("decorative".into(), json!(true));
        }
        if p.path.is_some() {
            // How much of its line is drawn now, while it moves too.
            let (start, end) = n.anim.as_ref().map_or_else(
                || p.path.as_deref().map_or((0.0, 1.0), |s| s.trim),
                |a| a.trim(),
            );
            obj.insert("trim_start".into(), json!(start));
            obj.insert("trim_end".into(), json!(end));
        }
        if let Some(t) = &p.text {
            obj.insert("text".into(), json!(t));
        }
        if let Some(l) = &p.link {
            obj.insert("url".into(), json!(l.url));
        }
        if let Some(found) = Self::found_json(n) {
            obj.insert("found".into(), found);
        }
        if let Some(c) = p.checked {
            obj.insert("checked".into(), json!(c));
        }
        if let (Some(st), Some(f)) = (n.field.as_deref(), p.field.as_deref()) {
            // Positions are counted in graphemes, as a person counts letters.
            if f.masked {
                // A secret is not in the tree: how many characters it has, as the dots say.
                obj.insert("masked".into(), json!(true));
                obj.insert(
                    "length".into(),
                    json!(st.buf.grapheme_index(st.buf.text().len())),
                );
            } else {
                obj.insert("value".into(), json!(st.buf.text()));
            }
            if let Some(ph) = &f.placeholder {
                obj.insert("placeholder".into(), json!(ph));
            }
            let sel = st.buf.selection_graphemes();
            obj.insert("selection".into(), json!([sel.start, sel.end]));
            obj.insert("caret".into(), json!(st.buf.grapheme_index(st.buf.head())));
            obj.insert("multiline".into(), json!(f.multiline));
            obj.insert("read_only".into(), json!(f.read_only));
            if !f.masked
                && let Some(pre) = st.buf.preedit_text()
            {
                obj.insert("preedit".into(), json!(pre));
            }
            if let Some(marks) = Self::marks_json(st, f.masked) {
                obj.insert("marks".into(), marks);
            }
        }
        if let Some(r) = row {
            obj.insert("index".into(), json!(r));
        }
        // A field scrolls inside the parts it is made of; the textbox says how far.
        let scrolled = n.scroll.as_deref().or_else(|| {
            self.field_parts(i)
                .and_then(|(view, _)| self.nodes[view].scroll.as_deref())
        });
        if let Some(sc) = scrolled {
            obj.insert(
                "scroll".into(),
                json!({
                    "x": sc.x as f32,
                    "y": sc.y as f32,
                    "max_x": sc.max_x as f32,
                    "max_y": sc.max_y as f32,
                    "at_end": sc.at_end(),
                }),
            );
        }
        if let (Some(st), Some(spec)) = (n.list.as_deref(), p.list.as_ref()) {
            let mut list = json!({
                "count": spec.count,
                "first": st.first,
                "last": st.last.saturating_sub(1).max(st.first),
            });
            if let Some(pin) = st.pinned {
                list["pinned"] = json!(pin);
            }
            if let Some(h) = st.header {
                list["header"] = json!(h);
            }
            obj.insert("list".into(), list);
        }
        if leaving {
            obj.insert("leaving".into(), json!(true));
        } else {
            if self.focus == Some(n.id) {
                obj.insert("focused".into(), json!(true));
            }
            if n.hovered {
                obj.insert("hovered".into(), json!(true));
            }
            if disabled {
                obj.insert("disabled".into(), json!(true));
            } else if p.focusable && !(p.link.is_some() && n.frags.is_empty()) {
                obj.insert("focusable".into(), json!(true));
            }
        }
        if p.overlay.is_some() {
            obj.insert("overlay".into(), json!(true));
            if let Some(side) = n.placed.and_then(|at| at.side) {
                obj.insert("side".into(), json!(side.as_str()));
            }
        }
        if let Some(t) = &p.tooltip {
            obj.insert("tooltip".into(), json!(t));
        }
        // A held element is drawn where the pointer has it, over whatever is there.
        if n.lift.is_some() {
            obj.insert("held".into(), json!(true));
        }
        if let Some(d) = &self.file_drag {
            if d.over.contains(&n.id) {
                obj.insert("drop_over".into(), json!(true));
            }
            if d.rejected.contains(&n.id) {
                obj.insert("drop_rejected".into(), json!(true));
            }
        }
        if p.zoom.is_some() {
            let z = self.drawn_zoom(i);
            obj.insert("zoom".into(), json!(z.scale));
            if z.x != 0.0 || z.y != 0.0 {
                obj.insert("pan_x".into(), json!(z.x));
                obj.insert("pan_y".into(), json!(z.y));
            }
        }
        let r = if to_window.is_identity() {
            rect
        } else {
            to_window.map_rect(&rect)
        };
        obj.insert(
            "bounds".into(),
            json!({ "x": r.x, "y": r.y, "w": r.w, "h": r.h }),
        );
        if p.link.is_some() && !n.frags.is_empty() {
            let frags: Vec<Value> = n
                .frags
                .iter()
                .map(|f| {
                    let f = if to_window.is_identity() {
                        *f
                    } else {
                        to_window.map_rect(f)
                    };
                    json!({ "x": f.x, "y": f.y, "w": f.w, "h": f.h })
                })
                .collect();
            obj.insert("fragments".into(), Value::Array(frags));
        }
        obj
    }

    fn node_json(
        &self,
        i: usize,
        row: Option<usize>,
        disabled: bool,
        leaving: bool,
        acc: &Projective,
    ) -> Value {
        let n = &self.nodes[i];
        let disabled = disabled || n.props.disabled;
        let leaving = leaving || n.leaving;
        let (rect, xf) = n.shape();
        let to_window = if xf.is_identity() { *acc } else { xf.then(acc) };
        let mut obj = self.node_obj(i, row, disabled, leaving, &to_window, rect);
        // A field is one node to what reads the tree; the parts it is made of are not shown.
        if !n.children.is_empty() && n.field.is_none() {
            // What is in the node is carried by its shift on the way to the window.
            let inner = if n.shift == (0.0, 0.0) {
                to_window
            } else {
                Projective::translate(n.shift.0 as f32, n.shift.1 as f32).then(&to_window)
            };
            let rows = n.list.as_deref().map(|l| &l.idx);
            // A loop, not an iterator: each adapter would be a frame of its own at every level.
            let mut kids = Vec::with_capacity(n.children.len());
            for (k, &c) in n.children.iter().enumerate() {
                let row = rows.and_then(|r| r.get(k).copied());
                let mut kid = self.node_json(c, row, disabled, leaving, &inner);
                if n.list.as_deref().is_some_and(|l| l.is_placeholder(k)) {
                    kid["placeholder"] = json!(true);
                }
                kids.push(kid);
            }
            obj.insert("children".into(), Value::Array(kids));
        }
        Value::Object(obj)
    }

    /// Brings the nodes up to date with the state, the size and the pointer: runs the view,
    /// places the elements, points the motions at what the nodes ask for, and, when the
    /// places changed, tests again what is under the pointer where it last was. That can run
    /// a hover handler, which can change the state; so this goes round again, a few times at
    /// most (a handler that moves its own element out from under the pointer and back must
    /// not hold the runtime in a loop; what is left is done by the next call).
    fn ensure_layout(&mut self) {
        for _ in 0..SETTLE_PASSES {
            let views = self.stats.views_run;
            let relaid = self.refresh();
            let viewed = self.stats.views_run > views;
            if let Some(p) = self.pointer
                && (relaid || viewed)
            {
                let path = self.hover_path_at(p);
                if relaid {
                    self.follow(&path);
                }
                self.tell_pointer(&path, p, false);
            }
            let stale = self.view_stale
                || self.layout_stale
                || self.targets_stale
                || self.settle_stale
                || self.overlays_stale;
            // Scroll views and fields tell what they show once everything else is settled.
            if !stale {
                let scrolled = self.report_scrolls();
                let selected = self.report_selections();
                let found = self.report_find();
                let asked = self.do_after_layout();
                if !scrolled && !selected && !found && !asked {
                    return;
                }
            }
        }
    }

    /// One pass of `ensure_layout`. True when the nodes were placed again.
    fn refresh(&mut self) -> bool {
        self.sync_font_generation();
        let mut relaid = false;
        if self.view_stale || self.layout_stale {
            self.drop_drag_anchors();
        }
        if self.view_stale && self.eased_only && self.layout_stale {
            // The view is made again in a frame whose sizes that ease moved on: what they moved
            // is placed and carried first, so the view's own changes are what animates.
            self.layout();
            self.layout_stale = false;
            relaid = true;
            self.overlays_stale = true;
            self.retarget();
        }
        if self.view_stale {
            let lapped = self.lap_start();
            self.stats.views_run += 1;
            view_cx!(self, cx, drag);
            let mut root = (self.view)(&*self.state, &cx);
            self.view_reads = cx.reads();
            self.focus_asks = cx.take_asked();
            self.scroll_asks = cx.take_scroll_asked();
            self.phase_asks = cx.take_phased();
            self.next_ask += self.phase_asks.len() as u64;
            self.selection_asks = cx.take_selection_asked();
            self.composition_asks = cx.take_composition_asked();
            self.picture_asks = cx.take_picture_asked();
            // A picture asked about that the cache does not hold yet is sent to be decoded.
            self.layout_stale |= self
                .picture_asks
                .iter()
                .any(|a| !self.pictures.holds(a.picture.key()));
            self.media.asks = cx.take_media_asked();
            self.drag_seen = drag;
            self.add_overlays(&mut root);
            self.note_shared();
            let old = std::mem::take(&mut self.nodes);
            let (nodes, changed) = keep::reconcile(old, root, &mut self.next_id, &mut self.stats);
            self.set_nodes(nodes);
            self.relight();
            self.view_stale = false;
            self.eased_only = false;
            self.targets_stale = true;
            self.layout_stale |= changed;
            self.list = None;
            self.prune();
            self.prune_auto_menu();
            self.prune_subs();
            self.sync_layers(false);
            self.sel_stale = true;
            self.find_layout_changed();
            // The rows of the lists are made again with this state.
            self.rows_force = true;
            self.settle_stale = true;
            self.lap(Phase::View, lapped);
        }
        // Rows are built for where the view is, laid out and measured, which moves the view
        // (what is read stays where it is while the rows above are measured) and asks for other
        // rows: so it goes round until it holds still. What it does not finish is left for the
        // next call.
        for _ in 0..LAYOUT_PASSES {
            let lapped = self.lap_start();
            let built = self.sync_rows();
            self.lap(Phase::Rows, lapped);
            if built || !self.layers.is_empty() {
                // An overlay in a row shows when the row is built, and is gone with it.
                self.sync_layers(true);
            }
            if let Some(key) = self.pending_focus.take() {
                self.try_focus(key.as_str());
            }
            for (key, range, text) in std::mem::take(&mut self.pending_words) {
                self.replace_word_in(key.as_str(), range, &text);
            }
            for (key, from, to) in std::mem::take(&mut self.pending_selects) {
                self.select_in(key.as_str(), from, to);
            }
            for (key, text, mark) in std::mem::take(&mut self.pending_marks) {
                self.insert_mark_in(key.as_str(), &text, mark);
            }
            self.run_find_reqs();
            for (id, command) in std::mem::take(&mut self.pending_edits) {
                self.run_field_edit(id, command);
            }
            if self.layout_stale {
                self.sync_videos();
                self.sync_pictures();
                self.stamp_lists();
                self.layout();
                self.layout_stale = false;
                self.targets_stale = true;
                self.list = None;
                self.overlays_stale = true;
                self.settle_stale = true;
                relaid = true;
            }
            if self.overlays_stale {
                self.layout_overlays();
                // A layout of the rest always comes by here too: only now has every picture its
                // box, one in an overlay with it.
                self.fit_pictures();
                self.list = None;
                self.targets_stale = true;
                self.settle_stale = true;
                relaid = true;
            }
            if !self.settle_stale {
                break;
            }
            self.settle_stale = false;
            let lapped = self.lap_start();
            // Everything that can change what a tool reads (the view, places, scrolling, edits)
            // passes through here.
            self.a11y.stale = true;
            if self.settle() {
                self.settle_stale = true;
            }
            if self.update_sticky() {
                self.a11y.stale = true;
            }
            if self.overlays_moved() {
                self.overlays_stale = true;
            }
            self.lap(Phase::Settle, lapped);
            if !(self.settle_stale || self.layout_stale || self.overlays_stale || self.rows_wanted)
            {
                break;
            }
        }
        self.stats.elements_alive = self.nodes.len() as u64;
        if self.targets_stale {
            let lapped = self.lap_start();
            self.retarget();
            self.lap(Phase::Targets, lapped);
        }
        if self.sel_stale {
            self.refresh_selection();
        }
        if self.find.is_some() {
            if relaid {
                self.find_layout_changed();
            }
            self.refresh_find();
        }
        relaid
    }

    /// What the view, the layout and the pointer say a node should look like.
    fn targets(&self, i: usize, disabled: bool) -> Targets {
        let n = &self.nodes[i];
        let p = &n.props;
        let origin = self
            .frame_parent(i)
            .map_or(Point::ZERO, |pi| self.nodes[pi].rect.origin());
        Targets {
            pos: Point::new(n.rect.x - origin.x, n.rect.y - origin.y),
            size: n.rect.size(),
            translate: p.translate + self.drawn_toward(i),
            round: p.round,
            scale: paint::scale_target(n, disabled),
            rotate: p.rotate,
            rotate_x: p.rotate_x,
            rotate_y: p.rotate_y,
            perspective: p.perspective,
            transform_origin: pivot(n),
            opacity: p.opacity.clamp(0.0, 1.0),
            blur: p.blur,
            effect: p.effect.as_deref().map_or(0.0, |e| e.progress),
            radius: p.radii,
            fill: paint::fill_target(n, disabled),
            border: paint::border_target(n, disabled),
            text: p
                .text
                .is_some()
                .then(|| paint::text_color(n, self.theme_at(i).scheme.is_dark())),
            trim: p.path.as_deref().map_or((0.0, 1.0), |s| s.trim),
            path: p.path.as_deref().map(|s| (Arc::clone(&s.path), s.morph)),
        }
    }

    /// How far node `i` is drawn towards the pointer (`El::toward_pointer`).
    fn drawn_toward(&self, i: usize) -> Point {
        /// The pointer this far off, in px, draws it half the way.
        const HALF: f32 = 90.0;
        let (Some(most), Some(p)) = (self.nodes[i].props.toward, self.pointer) else {
            return Point::ZERO;
        };
        if self.reduced {
            return Point::ZERO;
        }
        let r = self.on_screen_settled(i);
        let (dx, dy) = (p.x - r.x - r.w / 2.0, p.y - r.y - r.h / 2.0);
        let share = 1.0 / (dx.hypot(dy) + HALF);
        Point::new(most.x * dx * share, most.y * dy * share)
    }

    /// The pointer moved: what is drawn towards it is aimed again.
    fn aim_toward(&mut self) {
        if self
            .lively
            .iter()
            .any(|&i| self.nodes[i].props.toward.is_some())
        {
            self.targets_stale = true;
            self.list = None;
        }
    }

    /// Keeps where each `shared` element is drawn, for the one that takes its place when the
    /// view is built again.
    fn note_shared(&mut self) {
        self.shared_from.clear();
        for n in &self.nodes {
            if let Some(k) = &n.props.shared
                && !n.leaving
            {
                let drawn = n.anim.as_ref().map_or(n.rect, |a| a.drawn(n.rect));
                self.shared_from.insert(k.clone(), drawn);
            }
        }
    }

    /// For node `i` that has nothing moving yet and is `shared` with an element drawn before
    /// the view was built: what it looks like there, at that one's place and size.
    fn came_from(&self, i: usize, disabled: bool) -> Option<Targets> {
        let n = &self.nodes[i];
        if n.anim.is_some() {
            return None;
        }
        let was = *self.shared_from.get(n.props.shared.as_ref()?)?;
        let origin = self
            .frame_parent(i)
            .map_or(Point::ZERO, |pi| self.nodes[pi].rect.origin());
        let mut t = self.targets(i, disabled);
        t.pos = Point::new(was.x - origin.x, was.y - origin.y);
        t.size = was.size();
        Some(t)
    }

    /// Points what moves on the nodes at what the nodes now ask for. A value that differs
    /// from the target it had starts to move to the new one; a node that is leaving moves to
    /// how its `exit` ends; a node that came in new starts from how its `enter` begins.
    fn retarget(&mut self) {
        self.targets_stale = false;
        let carry = std::mem::take(&mut self.eased_only);
        let swapped = self.aim_lights();
        let moving: Vec<usize> = self
            .lively
            .iter()
            .copied()
            .filter(|&i| moves(&self.nodes[i]))
            .collect();
        if moving.is_empty() {
            self.animating = false;
            self.shared_from.clear();
            return;
        }
        let reduced = self.reduced;
        for &i in &moving {
            // What is in a node that leaves goes with it, as it is.
            if self.nodes[i].parent.is_some_and(|p| self.is_leaving(p)) {
                continue;
            }
            let disabled = self.is_disabled(i);
            let t = self.targets(i, disabled);
            let n = &mut *self.nodes[i];
            if n.leaving {
                let Some(exit) = n.props.exit else { continue };
                let a = n
                    .anim
                    .get_or_insert_with(|| Box::new(Anim::at(&t, &Away::PRESENT)));
                let away = Away::of(&exit, reduced, n.rtl);
                a.go_away(&away, Some(exit.motion), reduced);
                continue;
            }
            let came = self.came_from(i, disabled);
            let pose = self.pose(i, reduced);
            let n = &mut *self.nodes[i];
            let entering = std::mem::take(&mut n.entering);
            let from = match (entering, n.props.enter, &pose) {
                (true, Some(enter), _) => Away::of(&enter, reduced, n.rtl),
                // A node that shows on hover starts in the look it has now.
                (_, _, Some((look, _))) => *look,
                _ => Away::PRESENT,
            };
            let a = n
                .anim
                .get_or_insert_with(|| Box::new(Anim::at(came.as_ref().unwrap_or(&t), &from)));
            if carry {
                a.carry(&t);
            }
            a.go(&t, n.props.animate, reduced);
            if std::mem::take(&mut n.shaken) && !reduced {
                a.shake();
            }
            match pose {
                Some((look, motion)) => a.go_away(&look, motion, reduced),
                None => {
                    let back = n.props.enter.or(n.props.exit).map(|e| e.motion);
                    a.go_away(&Away::PRESENT, back, reduced);
                }
            }
        }
        for i in swapped {
            self.settle_fill(i);
        }
        self.share_fills();
        self.shared_from.clear();
        self.animating = self.any_moving();
        self.drop_finished();
    }

    /// Takes out the leaving nodes whose exit is over, with what is in them.
    fn drop_finished(&mut self) {
        let done = |n: &Node| n.leaving && n.anim.as_ref().is_some_and(|a| !a.away_running());
        if !self.lively.iter().any(|&i| done(&self.nodes[i])) {
            return;
        }
        let count = self.nodes.len();
        let mut dead = vec![false; count];
        let mut at = vec![0usize; count];
        let mut live = 0;
        for i in 0..count {
            let n = &self.nodes[i];
            dead[i] = done(n) || n.parent.is_some_and(|p| dead[p]);
            at[i] = live;
            live += usize::from(!dead[i]);
        }
        let old = std::mem::take(&mut self.nodes);
        let left = old
            .into_iter()
            .enumerate()
            .filter(|&(i, _)| !dead[i])
            .map(|(_, mut n)| {
                n.parent = n.parent.map(|p| at[p]);
                n.children = n
                    .children
                    .iter()
                    .filter(|&&c| !dead[c])
                    .map(|&c| at[c])
                    .collect();
                n
            })
            .collect();
        self.set_nodes(left);
        self.list = None;
        self.sel_stale = true;
        self.prune();
    }

    /// Lets go of what the new tree no longer has or allows.
    fn prune(&mut self) {
        if let Some(id) = self.focus {
            let ok = self
                .index_of(id)
                .is_some_and(|i| self.can_focus(i) && !self.is_leaving(i));
            if !ok {
                self.focus = None;
                self.focus_visible = false;
                self.focus_moved();
            }
        }
        let alive = |rt: &Self, id: NodeId| rt.index_of(id).is_some_and(|i| !rt.is_leaving(i));
        let target_gone = self
            .press
            .as_ref()
            .and_then(|p| p.target)
            .is_some_and(|id| !alive(self, id));
        let drag_gone = self
            .press
            .as_ref()
            .and_then(|p| p.drag.as_ref())
            .is_some_and(|d| d.held.is_none() && !alive(self, d.id));
        if let Some(press) = &mut self.press {
            if target_gone {
                press.target = None;
            }
            if drag_gone {
                press.drag = None;
            }
        }
        self.dnd_prune();
    }

    /// Places the nodes of the page; the overlays are placed after it.
    fn layout(&mut self) {
        if !self.eased_only || self.probe_stale {
            self.probe_stale = false;
            self.probe_widths(easing::Part::Page);
        }
        self.layout_eased(easing::Part::Page);
    }

    /// Places every node with flex layout and shapes the text to the width it got. The flex
    /// tree is kept: only what changed since the last time is updated, and only what is in or
    /// under a node that changed is placed and shaped again.
    fn layout_once(&mut self) {
        self.stats.layouts_run += 1;
        self.placed += 1;
        if self.nodes.is_empty() {
            return;
        }
        let tracing = self.trace.is_some();
        let mark = || tracing.then(web_time::Instant::now);
        let RuntimeCore {
            nodes,
            fonts,
            size,
            stats,
            theme,
            placing,
            direction,
            layout_limits,
            layout_caches,
            layout_trailing,
            ..
        } = self;
        let fonts = fonts.get_or_insert_with(FontSystem::new);
        crate::direction::resolve(nodes, *direction);
        let mono = rich::Families::of(&theme.text);
        fill_row_limits(nodes, fonts, layout_limits);
        layout_caches.clear();
        layout_caches.extend(nodes.iter_mut().map(|n| std::mem::take(&mut n.cache)));
        let t0 = mark();
        let root = placing.sync(nodes, *size, layout_limits, mono, stats);
        layout_trailing.clear();
        layout_trailing
            .extend((0..nodes.len()).filter(|&i| nodes[i].props.trailing && placing.in_layout(i)));
        let mut env = ShapeEnv {
            caches: layout_caches,
            fonts,
            stats,
            mono,
        };
        let trails = lay_trails(nodes, layout_trailing, &mut env, layout_limits, *size);
        let t1 = mark();
        let avail = TSize {
            width: AvailableSpace::Definite(size.0),
            height: AvailableSpace::Definite(size.1),
        };
        let (tree, via) = placing.solving();
        solve(tree, root, avail, nodes, &mut env, Some(via));
        let t2 = mark();
        let ct = CollectTree {
            tree: placing.tree(),
            ids: placing.ids(),
            touched: Some(placing.touched()),
            trails: &trails,
        };
        collect(&ct, nodes, &mut env, 0, Point::ZERO, None);
        let t3 = mark();
        for (n, c) in nodes.iter_mut().zip(layout_caches.drain(..)) {
            n.cache = c;
            n.relayout = false;
        }
        if let (Some(t0), Some(t1), Some(t2), Some(t3)) = (t0, t1, t2, t3)
            && let Some(t) = self.trace.as_mut()
        {
            t.add(Phase::Place, t1 - t0);
            t.add(Phase::Solve, t2 - t1);
            t.add(Phase::Collect, t3 - t2);
        }
    }
}

/// Lays out the taffy tree under `root` in `avail`, shaping the text it holds as it is measured.
fn solve(
    tree: &mut TaffyTree<usize>,
    root: taffy::NodeId,
    avail: TSize<AvailableSpace>,
    nodes: &[Node],
    env: &mut ShapeEnv<'_>,
    via: Option<&[usize]>,
) {
    let ShapeEnv {
        caches,
        fonts,
        stats,
        mono,
    } = env;
    let mono = *mono;
    let _ = tree.compute_layout_with_measure(
        root,
        avail,
        |inputs: LayoutInput, _id, ctx, style| -> LayoutOutput {
            match ctx {
                Some(&mut c) => {
                    let i = via.map_or(c, |v| v[c]);
                    taffy::compute_leaf_layout(
                        inputs,
                        style,
                        |_, _| 0.0,
                        |known, avail| {
                            let mut t = TSize::ZERO;
                            if let (Some(w), Some(h)) = (known.width, known.height) {
                                return TSize {
                                    width: w,
                                    height: h,
                                };
                            }
                            // The viewport of an area takes the room there is for it, whatever
                            // its text asks for. Its text in no room at all, which is asked for
                            // on the way to its size, is the slowest of all to lay out.
                            let p = &nodes[i].props;
                            let no_room = match avail.width {
                                AvailableSpace::Definite(w) => w <= 0.0,
                                AvailableSpace::MinContent => true,
                                AvailableSpace::MaxContent => false,
                            };
                            if no_room && p.part == Part::Text && !p.para.no_wrap {
                                return known.unwrap_or(t);
                            }
                            let narrowest = known.width.is_none()
                                && matches!(avail.width, AvailableSpace::MinContent);
                            // A known width is the whole box; the text wraps in what its padding
                            // and border leave, which taffy gives as the available width. Wrapping
                            // at the known width measures one line that paint then breaks in two.
                            let max = match avail.width {
                                AvailableSpace::Definite(w) => Some(w),
                                AvailableSpace::MinContent => Some(0.0),
                                AvailableSpace::MaxContent => None,
                            };
                            let l = if narrowest {
                                let spec = spec_of(&nodes[i], mono);
                                caches[i].narrowest(fonts, stats, &spec)
                            } else {
                                shape(fonts, stats, &mut caches[i], &nodes[i], mono, max)
                            };
                            let (mut w, mut h) = (l.size.w, l.size.h);
                            if let Some(tr) = nodes[i].trail_size() {
                                // The element goes where the text leaves room for it.
                                let room = if narrowest { Some(l.size.w) } else { max };
                                let p =
                                    trailing::place(&l, tr, room, nodes[i].props.trailing_close);
                                (w, h) = p.size;
                            }
                            t.width = known.width.unwrap_or(w);
                            t.height = known.height.unwrap_or(h);
                            t
                        },
                    )
                }
                None => taffy::compute_leaf_layout(inputs, style, |_, _| 0.0, |_, _| TSize::ZERO),
            }
        },
    );
}

/// The least and most height of the viewport of each area with no height of its own: that many
/// of its rows, a row being as tall as the line height or, without one, the font's.
fn row_limits(nodes: &[Node], fonts: &mut FontSystem) -> Vec<RowLimit> {
    let mut out = Vec::new();
    fill_row_limits(nodes, fonts, &mut out);
    out
}

/// Populates `out` with the multiline viewport row limits for every node, reusing its allocation.
fn fill_row_limits(nodes: &[Node], fonts: &mut FontSystem, out: &mut Vec<RowLimit>) {
    out.clear();
    out.resize(nodes.len(), None);
    for n in nodes {
        let Some(f) = n.props.field.as_deref().filter(|f| f.multiline) else {
            continue;
        };
        if n.props.height != Len::Auto
            || (f.resize.is_some() && n.field.as_deref().is_some_and(|s| s.height.is_some()))
        {
            continue;
        }
        let Some(&view) = n
            .children
            .iter()
            .find(|&&c| nodes[c].props.part == Part::Viewport)
        else {
            continue;
        };
        let p = &n.props;
        let m = fonts.metrics(&weft_text::TextStyle {
            size: p.font_size,
            weight: p.weight,
            line_height: p.para.line_height,
            ..weft_text::TextStyle::default()
        });
        let row = p
            .para
            .line_height
            .unwrap_or(m.ascent.round() + m.descent.round() + m.leading.round());
        out[view] = Some((f.min_rows as f32 * row, f.max_rows.map(|r| r as f32 * row)));
    }
}

/// The base direction the paragraphs of a text node are set in.
fn para_dir(n: &Node) -> weft_base::Direction {
    n.dir.unwrap_or_default()
}

fn shape(
    fonts: &mut FontSystem,
    stats: &mut Stats,
    cache: &mut TextCache,
    n: &Node,
    mono: rich::Families,
    max_width: Option<f32>,
) -> Arc<weft_text::TextLayout> {
    // With an element right after its last letter, the text has the room the element leaves.
    let max_width = match n.trail_size() {
        Some((w, _)) if n.props.trailing_close => max_width.map(|m| (m - w).max(0.0)),
        _ => max_width,
    };
    cache.layout(fonts, stats, &spec_of(n, mono), max_width)
}

/// What a text node is laid out from: its props, with room left at the end of its last line for
/// the element it has there.
fn spec_of(n: &Node, mono: rich::Families) -> Spec<'_> {
    let spec = Spec::of(&n.props, para_dir(n), mono);
    match n.trail_size() {
        Some((w, _)) if !n.props.trailing_close => spec.reserving(w),
        _ => spec,
    }
}

/// The scratch layout of the elements at the end of texts (see [`lay_trails`]).
pub(crate) struct Trails {
    tree: TaffyTree<usize>,
    ids: Vec<taffy::NodeId>,
}

impl Trails {
    pub(crate) fn none() -> Trails {
        Trails {
            tree: TaffyTree::new(),
            ids: Vec::new(),
        }
    }
}

/// The texts under `root` (itself included) that have an element at their end.
pub(crate) fn trailing_texts(nodes: &[Node], root: usize) -> Vec<usize> {
    let mut out = Vec::new();
    let mut open = vec![root];
    while let Some(i) = open.pop() {
        if nodes[i].props.trailing {
            out.push(i);
        }
        if nodes[i].props.text.is_none() {
            open.extend(
                nodes[i]
                    .children
                    .iter()
                    .copied()
                    .filter(|&c| !nodes[c].leaving && nodes[c].props.overlay.is_none()),
            );
        }
    }
    out
}

/// The element at the end of text `t`, when it has one that is in the layout.
fn trailing_child(nodes: &[Node], t: usize) -> Option<usize> {
    if !nodes[t].props.trailing {
        return None;
    }
    nodes[t]
        .children
        .last()
        .copied()
        .filter(|&c| !nodes[c].leaving && nodes[c].props.overlay.is_none())
}

/// Lays out the elements at the end of the texts `texts` at the size each wants, apart from the
/// tree the texts are in, and tells each text how large its element is: the text needs it to
/// measure itself. Where the element goes is set once the text has its width (`collect`).
pub(crate) fn lay_trails(
    nodes: &mut [Node],
    texts: &[usize],
    env: &mut ShapeEnv<'_>,
    limits: &[RowLimit],
    viewport: (f32, f32),
) -> Trails {
    if texts.is_empty() {
        return Trails::none();
    }
    let mut tree: TaffyTree<usize> = TaffyTree::new();
    tree.disable_rounding();
    let mut ids = vec![taffy::NodeId::from(0u64); nodes.len()];
    let open = TSize {
        width: AvailableSpace::MaxContent,
        height: AvailableSpace::MaxContent,
    };
    for &t in texts {
        let Some(c) = trailing_child(nodes, t) else {
            nodes[t].trail = None;
            continue;
        };
        let root = build(
            &mut tree,
            nodes,
            c,
            viewport,
            &mut ids,
            limits,
            nodes[t].rtl,
        );
        solve(&mut tree, root, open, nodes, env, None);
        let l = tree.layout(root).expect("the element was placed");
        let m = nodes[c].margin;
        nodes[t].trail = Some(Trail {
            size: (
                l.size.width + m.left + m.right,
                l.size.height + m.top + m.bottom,
            ),
        });
    }
    Trails { tree, ids }
}

fn dim(len: Len) -> tf::Dimension {
    match len {
        Len::Auto => tf::Dimension::auto(),
        Len::Px(v) => tf::Dimension::length(v),
        Len::Full => tf::Dimension::percent(1.0),
        Len::Frac(f) => tf::Dimension::percent(f),
    }
}

/// A least or most size: none is no limit.
fn limit(v: Option<f32>) -> tf::LengthPercentageAuto {
    v.map_or_else(
        tf::LengthPercentageAuto::auto,
        tf::LengthPercentageAuto::length,
    )
}

fn inset(v: Option<f32>) -> tf::LengthPercentageAuto {
    v.map_or(tf::LengthPercentageAuto::auto(), |v| {
        tf::LengthPercentageAuto::length(v)
    })
}

fn align_items(a: Align) -> tf::AlignItems {
    match a {
        Align::Start => tf::AlignItems::FLEX_START,
        Align::Center => tf::AlignItems::CENTER,
        Align::End => tf::AlignItems::FLEX_END,
        Align::Stretch => tf::AlignItems::STRETCH,
    }
}

/// What a node scales and turns about. An overlay that had no room on the side it asked for is on
/// the other side of its anchor, and the point of its edge that faced the anchor is as well.
fn pivot(n: &Node) -> Point {
    let p = n.props.transform_origin;
    let asked = n.props.overlay.as_deref().map(|o| o.placement.side);
    let (Some(asked), Some(side)) = (asked, n.placed.and_then(|at| at.side)) else {
        return p;
    };
    let side = side.physical(n.rtl);
    if side != asked.physical(n.rtl).opposite() {
        return p;
    }
    match side {
        crate::Side::Top | crate::Side::Bottom => Point::new(p.x, 1.0 - p.y),
        _ => Point::new(1.0 - p.x, p.y),
    }
}

/// The flex style of an element laid out in `rtl`, inside a box laid out in `outer_rtl`. A box
/// is placed as if it were left to right, with its start on the left, and its children are
/// mirrored after (see `direction`): the padding of the start and the end go on the left and
/// the right as they come, and the physical left and right are put on the side they end up on.
fn style_of(p: &Props, root: Option<(f32, f32)>, rtl: bool, outer_rtl: bool) -> tf::Style {
    let (pad_start, pad_end) = crate::direction::pad_of(p, rtl);
    let margin = crate::direction::margin_of(p, rtl);
    let (margin_left, margin_right) = if outer_rtl {
        (margin.right, margin.left)
    } else {
        (margin.left, margin.right)
    };
    let mut st = tf::Style {
        display: tf::Display::Flex,
        box_sizing: tf::BoxSizing::BorderBox,
        flex_direction: match p.dir {
            Dir::Row => tf::FlexDirection::Row,
            Dir::Col => tf::FlexDirection::Column,
        },
        size: TSize {
            width: dim(p.width),
            height: dim(p.height),
        },
        flex_grow: p.grow,
        flex_shrink: p.shrink,
        // Relative, so that an absolute child is placed from the edges of this box and not of
        // some box further out: taffy's default does not make a box a containing block.
        position: tf::Position::Relative,
        gap: TSize {
            width: tf::LengthPercentage::length(p.gap),
            height: tf::LengthPercentage::length(p.gap),
        },
        padding: taffy::geometry::Rect {
            left: tf::LengthPercentage::length(pad_start),
            right: tf::LengthPercentage::length(pad_end),
            top: tf::LengthPercentage::length(p.pad.top),
            bottom: tf::LengthPercentage::length(p.pad.bottom),
        },
        margin: taffy::geometry::Rect {
            left: tf::LengthPercentageAuto::length(margin_left),
            right: tf::LengthPercentageAuto::length(margin_right),
            top: tf::LengthPercentageAuto::length(margin.top),
            bottom: tf::LengthPercentageAuto::length(margin.bottom),
        },
        ..tf::Style::default()
    };
    if p.wrap && p.dir == Dir::Row {
        // Lines pack at the top of a row that is taller than they are together.
        st.flex_wrap = tf::FlexWrap::Wrap;
        st.align_content = tf::AlignContent::FLEX_START;
        st.gap.height = tf::LengthPercentage::length(p.line_gap.unwrap_or(p.gap));
    }
    crate::grid::style(p, &mut st);
    st.min_size = TSize {
        width: limit(p.min_w),
        height: limit(p.min_h),
    };
    // A ratio with a most on one side has the matching most on the other: without it the box
    // is as tall as its unclamped width would make it when what is around it is measured.
    let (mut max_w, mut max_h) = (p.max_w, p.max_h);
    if let Some(r) = p.aspect.filter(|r| *r > 0.0) {
        if let Some(w) = p.max_w {
            max_h = Some(max_h.map_or(w / r, |h| h.min(w / r)));
        }
        if let Some(h) = p.max_h {
            max_w = Some(max_w.map_or(h * r, |w| w.min(h * r)));
        }
    }
    st.max_size = TSize {
        width: limit(max_w),
        height: limit(max_h),
    };
    st.aspect_ratio = p.aspect;
    if let Some((w, _)) = p.border {
        st.border = taffy::geometry::Rect {
            left: tf::LengthPercentage::length(w),
            right: tf::LengthPercentage::length(w),
            top: tf::LengthPercentage::length(w),
            bottom: tf::LengthPercentage::length(w),
        };
    }
    if let Some(a) = p.align {
        st.align_items = align_items(a);
    }
    if let Some(a) = p.align_self {
        st.align_self = Some(align_items(a));
    }
    if let Some(j) = p.justify {
        st.justify_content = match j {
            Justify::Start => tf::AlignContent::FLEX_START,
            Justify::Center => tf::AlignContent::CENTER,
            Justify::End => tf::AlignContent::FLEX_END,
            Justify::SpaceBetween => tf::AlignContent::SPACE_BETWEEN,
            Justify::SpaceAround => tf::AlignContent::SPACE_AROUND,
            Justify::SpaceEvenly => tf::AlignContent::SPACE_EVENLY,
        };
    }
    if p.absolute {
        st.position = tf::Position::Absolute;
        // From the left and the right of the box it is in, as it is drawn: `start` and `end`
        // are the left and the right for a box laid out left to right, and the right and the
        // left for one laid out right to left.
        let start = match p.inset_start_frac {
            Some(f) => tf::LengthPercentageAuto::percent(f),
            None => inset(p.inset_start),
        };
        let end = inset(p.inset_end);
        let (from_left, from_right) = if rtl { (end, start) } else { (start, end) };
        let left = p.left.map_or(from_left, tf::LengthPercentageAuto::length);
        let right = p.right.map_or(from_right, tf::LengthPercentageAuto::length);
        let (left, right) = if outer_rtl {
            (right, left)
        } else {
            (left, right)
        };
        st.inset = taffy::geometry::Rect {
            left,
            right,
            top: inset(p.top),
            bottom: inset(p.bottom),
        };
    }
    if let Some((w, h)) = root {
        st.size = TSize {
            width: tf::Dimension::length(w),
            height: tf::Dimension::length(h),
        };
        st.position = tf::Position::Relative;
    }
    st
}

/// What an element that hears the pointer (`on_pointer_move_with`) was last told.
struct Told {
    id: NodeId,
    /// Where the pointer was in its box, and the box's size.
    at: Point,
    size: Size,
    /// What it said it reads at a point (`El::pointer_reads`).
    reads: u64,
    /// Its keys took over from the pointer since (`keys_heard`).
    keyed: bool,
}

/// The heights an area's viewport is held to: at least `.0` and, if it has one, at most `.1`.
type RowLimit = Option<(f32, Option<f32>)>;

/// What the style of node `i` has besides what its props say: a scroll view does not give way to
/// its content, what is in it does not give way to the view, a list is as long as its rows are
/// together, a row kept built for the focus is out of the flow, where it would be, and the
/// viewport of an area is as tall as its rows, between its least and its most.
fn adjust_style(nodes: &[Node], i: usize, st: &mut tf::Style, limits: &[RowLimit]) -> bool {
    let n = &nodes[i];
    if n.props.scroll.x {
        st.overflow.x = tf::Overflow::Hidden;
    }
    if n.props.scroll.y {
        st.overflow.y = tf::Overflow::Hidden;
    }
    if let Some(e) = n.ease.as_deref().filter(|e| e.forced) {
        // Held back while it eases: the height is the eased one, whatever the content asks for.
        st.size.height = tf::Dimension::length(e.value());
        st.min_size.height = tf::LengthPercentageAuto::auto();
        st.max_size.height = tf::LengthPercentageAuto::auto();
        st.flex_shrink = 0.0;
    }
    if n.props.ease_width.is_some() && n.parent.is_some_and(|p| nodes[p].props.dir == Dir::Row) {
        // In a row its width is the one it asks for, never what flex gives or takes: else a
        // width of its own under a shrink or a grow is never the one it reads back, and it
        // eases for ever.
        st.flex_shrink = 0.0;
        st.flex_grow = 0.0;
    }
    if let Some(e) = n.ease_w.as_deref().filter(|e| e.forced) {
        // The same along the width.
        st.size.width = tf::Dimension::length(e.value());
        st.min_size.width = tf::LengthPercentageAuto::auto();
        st.max_size.width = tf::LengthPercentageAuto::auto();
    }
    if let Some(parent) = n.parent.map(|p| &nodes[p]) {
        // What is in an eased size does not give way along it: it asks for its own.
        let along = match parent.props.dir {
            Dir::Row => parent.props.ease_width.is_some(),
            Dir::Col => parent.props.ease_height.is_some(),
        };
        if parent.props.scroll.any() || along {
            st.flex_shrink = 0.0;
        }
        // The text of a one-line field that is set from the right in a box that is laid out
        // from the left fills the line, so that it sits against the right edge of the field.
        if matches!(n.props.part, Part::Text | Part::Placeholder)
            && parent.props.part == Part::Viewport
            && !n.rtl
            && match n.dir {
                Some(Direction::Rtl) => true,
                Some(Direction::Ltr) => false,
                _ => {
                    n.props.text.as_deref().and_then(weft_text::first_strong)
                        == Some(Direction::Rtl)
                }
            }
        {
            st.flex_grow = 1.0;
        }
        if let Some(l) = parent.list.as_deref()
            && let Some(row) = l
                .pinned
                .filter(|_| l.pinned_id == Some(n.id))
                .or(l.header.filter(|_| l.header_id == Some(n.id)))
        {
            let y =
                (l.heights.offset(row) - l.heights.offset(l.first)) as f32 + parent.props.pad.top;
            let (start, end) = crate::direction::pad_of(&parent.props, parent.rtl);
            st.position = tf::Position::Absolute;
            st.inset = taffy::geometry::Rect {
                left: tf::LengthPercentageAuto::length(start),
                right: tf::LengthPercentageAuto::length(end),
                top: tf::LengthPercentageAuto::length(y),
                bottom: tf::LengthPercentageAuto::auto(),
            };
        }
    }
    if let Some(l) = n.list.as_deref()
        && rows::sized_by_rows(&n.props)
    {
        let edge = n.props.pad.y() + 2.0 * n.props.border.map_or(0.0, |(w, _)| w);
        st.size.height = tf::Dimension::length(l.heights.total() as f32 + edge);
    }
    if let Some((min, max)) = limits[i] {
        st.min_size.height = tf::LengthPercentageAuto::length(min);
        if let Some(max) = max {
            st.max_size.height = tf::LengthPercentageAuto::length(max);
        }
    }
    if let Some(f) = n.props.field.as_deref()
        && let Some((min, max)) = f.resize
    {
        // A resizable area is no shorter and no taller than its limits, and as tall as it was
        // dragged to.
        st.min_size.height = tf::LengthPercentageAuto::length(min);
        st.max_size.height = tf::LengthPercentageAuto::length(max);
        if let Some(h) = n.field.as_deref().and_then(|s| s.height) {
            st.size.height = tf::Dimension::length(h.clamp(min, max));
        }
    }
    // A picture, and a video once the decoder knows its size, has its own proportions.
    let own = intrinsic_size(n);
    if (n.props.image.is_some() || n.props.video.is_some())
        && let Some((w, h)) = own
        && h > 0
    {
        // A picture has its own proportions, and its own size when nothing else gives it one.
        if st.aspect_ratio.is_none() {
            st.aspect_ratio = Some(w as f32 / h as f32);
        }
        if st.size.width.is_auto() && st.size.height.is_auto() {
            st.size.width = tf::Dimension::length(w as f32);
            st.max_size.width = tf::LengthPercentageAuto::percent(1.0);
        }
    }
    let fixed = fixed_text(nodes, i, st);
    if fixed {
        // The least a flex item may be is what is in it, up to its own size: for one that
        // neither shrinks nor grows that says nothing, and the text would be shaped to find it
        // out. On both axes, whichever its parent lays it out along.
        for least in [&mut st.min_size.width, &mut st.min_size.height] {
            if least.is_auto() {
                *least = tf::LengthPercentageAuto::length(0.0);
            }
        }
    }
    fixed
}

/// Whether the node at `i` is text in a box that is as large as its style says, whatever the
/// text is: nothing around it is laid out again for other words.
fn fixed_text(nodes: &[Node], i: usize, st: &tf::Style) -> bool {
    let n = &nodes[i];
    let (Some(_), Some(p)) = (&n.props.text, n.parent) else {
        return false;
    };
    let (Some(w), Some(h)) = (st.size.width.into_option(), st.size.height.into_option()) else {
        return false;
    };
    let edge = 2.0 * n.props.border.map_or(0.0, |(w, _)| w);
    let (start, end) = crate::direction::pad_of(&n.props, n.rtl);
    st.position == tf::Position::Relative
        && st.flex_shrink == 0.0
        && st.flex_grow == 0.0
        && st.aspect_ratio.is_none()
        && st.max_size.width.is_auto()
        && st.max_size.height.is_auto()
        && nodes[p].props.grid.is_none()
        && start + end + edge <= w
        && n.props.pad.y() + edge <= h
}

/// The decoded intrinsic pixel size of an image or video node, when known.
fn intrinsic_size(n: &Node) -> Option<(u32, u32)> {
    n.video
        .as_ref()
        .and_then(|v| v.size)
        .filter(|_| n.props.video.is_some())
        .or_else(|| {
            n.props
                .image
                .as_ref()
                .and(n.picture.as_ref())
                .map(|s| (s.decoded.width, s.decoded.height))
        })
}

/// Makes the flex tree of the subtree at `i`. `outer_rtl` is whether the box `i` is in is laid
/// out right to left (false for the top of a tree: an overlay is placed on its own).
fn build(
    tree: &mut TaffyTree<usize>,
    nodes: &[Node],
    i: usize,
    viewport: (f32, f32),
    ids: &mut [taffy::NodeId],
    limits: &[RowLimit],
    outer_rtl: bool,
) -> taffy::NodeId {
    let kids: Vec<taffy::NodeId> = if nodes[i].props.text.is_some() {
        Vec::new()
    } else {
        let mut kids = Vec::with_capacity(nodes[i].children.len());
        for &c in &nodes[i].children {
            if !nodes[c].leaving && nodes[c].props.overlay.is_none() {
                kids.push(build(tree, nodes, c, viewport, ids, limits, nodes[i].rtl));
            }
        }
        kids
    };
    let id = flex_node(tree, nodes, i, viewport, limits, outer_rtl, &kids);
    ids[i] = id;
    id
}

/// The flex node of the node at `i`, over the flex nodes of its children, `kids`. Out of
/// `build`, which recurses: a style is big, and a debug build keeps every copy of it in the
/// frame.
#[inline(never)]
fn flex_node(
    tree: &mut TaffyTree<usize>,
    nodes: &[Node],
    i: usize,
    viewport: (f32, f32),
    limits: &[RowLimit],
    outer_rtl: bool,
    kids: &[taffy::NodeId],
) -> taffy::NodeId {
    let root = (i == 0).then_some(viewport);
    let mut style = style_of(&nodes[i].props, root, nodes[i].rtl, outer_rtl);
    adjust_style(nodes, i, &mut style, limits);
    if nodes[i].props.text.is_some() {
        tree.new_leaf_with_context(style, i)
    } else {
        tree.new_with_children(style, kids)
    }
    .expect("taffy accepts a new node")
}

/// Copies the placed boxes into the nodes and shapes the text to its final width. `flip` is
/// the width a box laid out right to left is mirrored about, when the box `i` is in one: the
/// flex layout puts the start on the left, and the places of its children are turned about
/// its middle here, which is the whole of what a right-to-left layout is.
fn collect(
    ct: &CollectTree<'_>,
    nodes: &mut [Node],
    env: &mut ShapeEnv<'_>,
    i: usize,
    origin: Point,
    flip: Option<f32>,
) {
    match place(ct, nodes, env, i, origin, flip) {
        Next::Done => {}
        Next::Trail(c, from) => {
            let trails = ct.trails;
            let trail_ct = CollectTree {
                tree: &trails.tree,
                ids: &trails.ids,
                touched: None,
                trails,
            };
            collect(&trail_ct, nodes, env, c, from, None);
        }
        Next::Kids(kids, origin, about) => {
            for c in kids {
                collect(ct, nodes, env, c, origin, about);
            }
        }
    }
}

/// What `collect` goes on to after `place`: nothing, the element at the end of a text, placed
/// at a point in the trails' own layout, or the children of a box, placed from its origin and
/// turned about a width when it is laid out right to left.
enum Next {
    Done,
    Trail(usize, Point),
    Kids(Vec<usize>, Point, Option<f32>),
}

/// Places the node at `i` and shapes its text, and says which nodes are placed next. Out of
/// `collect`, which recurses: a layout and the text shaped in it are big, and a debug build
/// keeps every copy of them in the frame.
#[inline(never)]
fn place(
    ct: &CollectTree<'_>,
    nodes: &mut [Node],
    env: &mut ShapeEnv<'_>,
    i: usize,
    origin: Point,
    flip: Option<f32>,
) -> Next {
    let CollectTree {
        tree,
        ids,
        touched,
        trails,
    } = *ct;
    let l = tree.layout(ids[i]).expect("every node was placed");
    let x = match flip {
        Some(width) => width - l.location.x - l.size.width,
        None => l.location.x,
    };
    let rect = Rect::new(
        origin.x + x,
        origin.y + l.location.y,
        l.size.width,
        l.size.height,
    );
    let border = [l.border.top, l.border.right, l.border.bottom, l.border.left];
    // The padding is laid out with its start on the left, and drawn with it on the right.
    let rtl = nodes[i].rtl;
    let padding = if rtl {
        [
            l.padding.top,
            l.padding.left,
            l.padding.bottom,
            l.padding.right,
        ]
    } else {
        [
            l.padding.top,
            l.padding.right,
            l.padding.bottom,
            l.padding.left,
        ]
    };
    if let Some(t) = touched
        && !t[i]
        && nodes[i].border == border
        && nodes[i].padding == padding
    {
        if nodes[i].rect == rect {
            // Nothing in this subtree changed and it is where it was: what it holds is as it was.
            return Next::Done;
        }
        if nodes[i].rect.w == rect.w && nodes[i].rect.h == rect.h {
            // Subtree is untouched and kept its exact size/padding/border; only its position
            // shifted (e.g. a virtualized list prepended a row above it). Translate cached boxes,
            // link/mark geometry, and paint cache offsets without re-shaping or repainting.
            let dx = rect.x - nodes[i].rect.x;
            let dy = rect.y - nodes[i].rect.y;
            translate_subtree(nodes, i, dx, dy);
            if let Some(p) = nodes[i].parent {
                keep::invalidate_paint(nodes, p);
            }
            return Next::Done;
        }
    }
    let text = nodes[i].props.text.is_some().then(|| {
        let inner = rect.w - border[1] - border[3] - padding[1] - padding[3];
        shape(
            env.fonts,
            env.stats,
            &mut env.caches[i],
            &nodes[i],
            env.mono,
            Some(inner.max(0.0) + WRAP_SLACK),
        )
    });
    let geometry = text.as_ref().and_then(|layout| {
        let at = Point::new(
            rect.x + border[3] + padding[3],
            rect.y + border[0] + padding[0],
        );
        rich::geometry(env.fonts, &spec_of(&nodes[i], env.mono), layout, at)
    });
    let kids: Vec<usize> = nodes[i]
        .children
        .iter()
        .copied()
        .filter(|&c| !nodes[c].leaving && nodes[c].props.overlay.is_none())
        .collect();
    let n = &mut nodes[i];
    n.rect = rect;
    n.border = border;
    n.padding = padding;
    n.text = text;
    n.redraw();
    let parent_of_i = n.parent;
    if let Some(p) = parent_of_i {
        keep::invalidate_paint(nodes, p);
    }
    let n = &mut nodes[i];
    if n.props.text.is_some() {
        // The children of a text node are its links, placed where their letters are; the
        // flex layout knows nothing of them.
        let geometry = geometry.unwrap_or(rich::Geometry {
            marks: Vec::new(),
            links: Vec::new(),
            inlines: Vec::new(),
        });
        n.marks = geometry.marks;
        let mut links = geometry.links.into_iter();
        let pictures = rich::picture_runs(&n.props);
        let mut kids = kids;
        let trailing = (n.trail_size().is_some() && !kids.is_empty())
            .then(|| kids.pop())
            .flatten();
        // The links come first among the children, then the inline pictures.
        let own = kids.len().saturating_sub(pictures.len());
        let pics = kids.split_off(own.min(kids.len()));
        for (c, run) in pics.into_iter().zip(pictures) {
            let k = &mut nodes[c];
            k.rect = geometry
                .inlines
                .iter()
                .find(|(r, _)| *r == run)
                .map_or(Rect::ZERO, |(_, r)| *r);
            k.border = [0.0; 4];
            k.padding = [0.0; 4];
            k.frags.clear();
            k.marks.clear();
        }
        let mut trail = None;
        if let Some(c) = trailing {
            let layout = nodes[i].text.clone();
            if let (Some(layout), Some(tr)) = (layout, nodes[i].trail) {
                let inner = (rect.w - border[1] - border[3] - padding[1] - padding[3]).max(0.0);
                let p =
                    trailing::place(&layout, tr.size, Some(inner), nodes[i].props.trailing_close);
                let m = nodes[c].margin;
                let at = Point::new(
                    rect.x + border[3] + padding[3] + p.at.x + m.left,
                    rect.y + border[0] + padding[0] + p.at.y + m.top,
                );
                let held = trails
                    .tree
                    .layout(trails.ids[c])
                    .expect("the element was placed");
                trail = Some((
                    c,
                    Point::new(at.x - held.location.x, at.y - held.location.y),
                ));
            }
        }
        for c in kids {
            let link = links.next().unwrap_or(rich::LinkGeometry {
                frags: Vec::new(),
                marks: Vec::new(),
            });
            let k = &mut nodes[c];
            k.rect = link
                .frags
                .iter()
                .copied()
                .reduce(|a, b| a.union(&b))
                .unwrap_or(Rect::ZERO);
            k.border = [0.0; 4];
            k.padding = [0.0; 4];
            k.frags = link.frags;
            k.marks = link.marks;
        }
        return match trail {
            Some((c, from)) => Next::Trail(c, from),
            None => Next::Done,
        };
    }
    // What a box laid out right to left turns its children about: its own width, or, for a
    // view that scrolls sideways, the width of its content when that is more, so that the
    // content runs on to the left of the start, where it is scrolled to.
    let about = rtl.then(|| {
        let n = &nodes[i];
        if !n.props.scroll.x {
            return l.size.width;
        }
        let reach = kids
            .iter()
            .map(|&c| {
                let k = tree.layout(ids[c]).expect("every node was placed");
                // Laid out with its start on the left, a child's margin at its end is the one
                // that is drawn on its left.
                k.location.x + k.size.width + nodes[c].margin.left
            })
            .fold(0.0, f32::max);
        l.size.width.max(reach + l.padding.right + l.border.right)
    });
    Next::Kids(kids, rect.origin(), about)
}

/// Shifts a static, untouched subtree by `(dx, dy)` in window space, keeping its shaped text,
/// rich-text mark/link geometry, and cached display commands valid without re-shaping or repainting.
fn translate_subtree(nodes: &mut [Node], root: usize, dx: f32, dy: f32) {
    let mut stack = vec![root];
    let dx64 = f64::from(dx);
    let dy64 = f64::from(dy);
    while let Some(i) = stack.pop() {
        let n = &mut nodes[i];
        n.rect.x += dx;
        n.rect.y += dy;
        for f in &mut n.frags {
            f.x += dx;
            f.y += dy;
        }
        for m in &mut n.marks {
            m.rect.x += dx;
            m.rect.y += dy;
        }
        n.bands = None;
        if let Some(cache) = n.paint.as_deref_mut() {
            if cache.has_layer {
                n.paint = None;
            } else {
                cache.off.0 -= dx64;
                cache.off.1 -= dy64;
            }
        }
        for k in 0..n.children.len() {
            let c = nodes[i].children[k];
            if !nodes[c].leaving && nodes[c].props.overlay.is_none() {
                stack.push(c);
            }
        }
    }
}
