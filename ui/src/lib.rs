//! weft-ui: the document. An element tree (HTML vocabulary) styled by
//! `weft-style`, laid out by Taffy (block, flex, grid) with inline text from
//! `weft-text`, painted into a `weft-gfx` display list, with event dispatch,
//! hover/active/focus, scrolling, form controls, transitions, keyframe
//! animations and an AccessKit tree.
//!
//! Apps build the tree with `create_element`/`append_child` or
//! `append_html`, style it with sheets, and react to `UiEvent`s. Clicking an
//! element (or pressing Enter/Space on a focused one) whose ancestor-or-self
//! has `data-action="x"` emits `UiEvent::Action { action: "x" }`.
//!
//! Frame pipeline (`Ui::frame`): scroll/caret timers, restyle of dirty
//! elements, transitions and keyframes, relayout of dirty subtrees, paint
//! into the display list, accessibility diff. Each stage is skipped when
//! its input did not change.
//!
//! # Module map
//! `dom` arena and HTML parser, `style` restyle and state bits, `anim`
//! transitions/keyframes, `layout` box tree on Taffy, `inline` paragraphs,
//! `replaced` images and controls as leaves, `paint` display list and hit
//! list, `controls` control/scrollbar drawing, `events` input and focus,
//! `scroll` offsets and scrollbars, `forms` editing, `a11y`, `images`,
//! `inspect`, `geom` coordinate helpers.
//!
//! # Supported
//! Block, flex and grid layout (gaps, order, auto margins, min/max, aspect
//! ratio, box-sizing), absolute (nearest positioned ancestor), fixed
//! (viewport), relative and sticky positioning; inline text with one run per
//! styled span (`white-space`, `text-transform`, `text-align`, `overflow-wrap`,
//! ellipsis, `line-clamp`); painting in CSS order with stacking contexts,
//! shadows, gradients, background images, borders, outlines, clips, layers
//! (opacity, transform, filters, backdrop); hit testing through transforms,
//! clips and scroll offsets; hover/active/focus/focus-visible/focus-within;
//! `app-region`; `data-drag`; overlay scrollbars and smooth scrolling;
//! `<input>`, `<textarea>`, `<select>`, `<progress>`, `<img>` with editing,
//! IME and clipboard; transitions (spring easing included) and keyframes;
//! AccessKit; PNG and SVG images.
//!
//! # Known approximations
//! - Inline-block, inline-flex, inline-grid and replaced atoms inside a run
//!   of text are laid out as separate block-level items on their own line
//!   (consecutive atoms separated only by whitespace share one wrapping row);
//!   an inline element containing an atom is treated as an atom.
//! - Padding and margin of `display:inline` elements paint (background,
//!   border) but do not push the surrounding text.
//! - There are no floats, tables or multi-column layout; `border-style:
//!   double` paints as solid; checkmarks and chevrons are drawn from small
//!   rounded rects (the display list has no path command).
//! - Sticky offsets are applied at paint time and do not change layout.
//!
//! CONTRACT (fixed; other crates code against it): every `pub` item in this
//! file.

mod a11y;
mod anim;
mod controls;
mod dom;
mod events;
mod forms;
mod geom;
mod images;
mod inline;
mod inspect;
mod layout;
mod paint;
mod replaced;
mod scroll;
mod style;

use std::path::PathBuf;
use std::time::Instant;

pub use weft_base::{Color, Cursor, Modifiers, Point, Rect, Size, ThemeMode};
pub use weft_gfx::{DisplayList, ImageData};
pub use weft_style::{ComputedStyle, MatchedRule, ParseError, SheetId, StyleEngine};
pub use weft_text::FontSystem;

slotmap::new_key_type! {
    /// A node (element or text) in a `Ui` tree. Stale ids are ignored by every method.
    pub struct NodeId;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PointerButton {
    Primary,
    Secondary,
    Middle,
    Other(u16),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    /// Printable key; the string is what it types without modifiers (lower case for letters).
    Character(String),
    Enter,
    Tab,
    Backspace,
    Delete,
    Escape,
    Space,
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    ArrowDown,
    Home,
    End,
    PageUp,
    PageDown,
    F(u8),
    Other(String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum ImeEvent {
    Enabled,
    /// Composition text and the selected byte range inside it.
    Preedit(String, Option<(usize, usize)>),
    Commit(String),
    Disabled,
}

/// Platform input, in logical px relative to the window's content top-left.
#[derive(Clone, Debug, PartialEq)]
pub enum InputEvent {
    PointerMove {
        pos: Point,
    },
    /// `count` is the click count (2 = double click), from the platform.
    PointerDown {
        pos: Point,
        button: PointerButton,
        count: u8,
    },
    PointerUp {
        pos: Point,
        button: PointerButton,
    },
    PointerLeave,
    /// px to scroll by; positive y moves content up (scrolls down). `precise`
    /// = trackpad (pixel deltas), otherwise wheel lines already converted to px.
    Wheel {
        pos: Point,
        delta: Point,
        precise: bool,
    },
    Key {
        key: Key,
        mods: Modifiers,
        pressed: bool,
        repeat: bool,
        text: Option<String>,
    },
    Modifiers(Modifiers),
    Ime(ImeEvent),
    WindowFocus(bool),
    FileDrop {
        pos: Point,
        paths: Vec<PathBuf>,
    },
}

/// What happened in the document, for the app. Drained with `Ui::events`.
#[derive(Clone, Debug, PartialEq)]
pub enum UiEvent {
    /// A primary click released over the element it started on (the deepest
    /// element hit). `count` is the click count.
    Click {
        node: NodeId,
        pos: Point,
        count: u8,
        mods: Modifiers,
    },
    /// Click (or Enter/Space on a focused element) inside `data-action`.
    /// `node` is the element carrying the attribute.
    Action {
        node: NodeId,
        action: String,
        mods: Modifiers,
    },
    ContextMenu {
        node: NodeId,
        pos: Point,
    },
    /// The text of an `<input>`/`<textarea>` changed.
    Input {
        node: NodeId,
        value: String,
    },
    /// A checkbox/radio toggled, a `<select>` or range changed, or an input lost focus after edits.
    Change {
        node: NodeId,
        value: String,
    },
    /// Enter in a single-line input, or Enter without Shift in a `<textarea data-submit>`.
    Submit {
        node: NodeId,
        value: String,
    },
    /// A key no element consumed. `node` is the focused element, if any.
    KeyDown {
        node: Option<NodeId>,
        key: Key,
        mods: Modifiers,
    },
    Focus {
        node: NodeId,
    },
    Blur {
        node: NodeId,
    },
    Scroll {
        node: NodeId,
        offset: Point,
    },
    /// Pointer pressed on an element with `data-drag` (or inside one) and moved.
    /// `start` is where it was pressed; `pos` is the pointer now.
    Drag {
        node: NodeId,
        phase: DragPhase,
        start: Point,
        pos: Point,
    },
    FileDrop {
        node: NodeId,
        paths: Vec<PathBuf>,
    },
    /// An assistive technology asked for something the app must decide.
    A11yAction {
        node: NodeId,
        action: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DragPhase {
    Start,
    Move,
    End,
}

/// What the document needs the window to do. Drained with `Ui::requests`.
#[derive(Clone, Debug, PartialEq)]
pub enum PlatformRequest {
    /// Pointer went down on an `app-region: drag` area: start a window move now.
    DragWindow,
    /// Double click on a drag area (titlebar behaviour: zoom or minimize).
    TitlebarDoubleClick,
    SetClipboard(String),
    OpenUrl(String),
    /// Show (Some, caret rect in window coords) or hide the IME candidate window.
    Ime(Option<Rect>),
}

/// Clipboard access the platform supplies (`Ui::set_clipboard`).
pub trait Clipboard {
    fn get(&mut self) -> Option<String>;
    fn set(&mut self, text: String);
}

pub struct FrameOutput {
    pub list: DisplayList,
    pub cursor: Cursor,
    /// When the next frame is due (running animation, caret blink, timer);
    /// `None` = idle until the next input.
    pub next_frame: Option<Instant>,
    /// Accessibility changes since the last frame.
    pub a11y: Option<accesskit::TreeUpdate>,
}

/// One node, for inspectors and the harness.
#[derive(Clone, Debug, PartialEq)]
pub struct NodeInfo {
    pub id: NodeId,
    /// Tag name, or `#text`.
    pub tag: String,
    pub attrs: Vec<(String, String)>,
    /// Own text for text nodes; concatenated descendant text for elements, first 200 chars.
    pub text: String,
    /// Border box in window coordinates.
    pub rect: Rect,
    pub children: Vec<NodeId>,
    pub display_none: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UiStats {
    pub nodes: u32,
    pub restyled: u32,
    pub relaid: u32,
    pub style_ms: f32,
    pub layout_ms: f32,
    pub paint_ms: f32,
    pub animations: u32,
    pub frame: u64,
}

/// Which stages have pending work.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Dirty {
    pub style: bool,
    pub layout: bool,
    pub paint: bool,
    pub a11y: bool,
}

/// The document and everything that runs it.
pub struct Ui {
    pub(crate) dom: dom::Dom,
    pub(crate) fonts: FontSystem,
    pub(crate) styles: StyleEngine,
    /// Viewport, theme, root font size, reduced motion.
    pub(crate) cx: weft_style::StyleContext,
    pub(crate) scale: f32,
    pub(crate) clear: Color,
    pub(crate) clipboard: Option<Box<dyn Clipboard>>,
    pub(crate) events: Vec<UiEvent>,
    pub(crate) requests: Vec<PlatformRequest>,
    pub(crate) dirty: Dirty,
    /// Time of the last `handle`/`frame` call.
    pub(crate) now: Instant,
    pub(crate) stats: UiStats,
    pub(crate) style_st: style::StyleState,
    pub(crate) anim_st: anim::AnimState,
    pub(crate) layout_st: layout::LayoutState,
    pub(crate) paint_st: paint::PaintState,
    pub(crate) scroll_st: scroll::ScrollState,
    pub(crate) input: events::InputState,
    pub(crate) a11y_st: a11y::A11yState,
    pub(crate) images: images::ImageStore,
}

impl Default for Ui {
    fn default() -> Self {
        Ui::new()
    }
}

impl Ui {
    /// An empty document: `<html><body></body></html>` with the UA sheet.
    pub fn new() -> Ui {
        let mut ui = Ui {
            dom: dom::Dom::new(),
            fonts: FontSystem::new(),
            styles: StyleEngine::new(),
            cx: weft_style::StyleContext::default(),
            scale: 1.0,
            clear: Color::TRANSPARENT,
            clipboard: None,
            events: Vec::new(),
            requests: Vec::new(),
            dirty: Dirty {
                style: true,
                layout: true,
                paint: true,
                a11y: true,
            },
            now: Instant::now(),
            stats: UiStats::default(),
            style_st: Default::default(),
            anim_st: Default::default(),
            layout_st: Default::default(),
            paint_st: Default::default(),
            scroll_st: Default::default(),
            input: Default::default(),
            a11y_st: Default::default(),
            images: Default::default(),
        };
        ui.style_dirty_all();
        ui
    }

    // ---- environment ----

    pub fn fonts(&mut self) -> &mut FontSystem {
        &mut self.fonts
    }
    pub fn styles(&self) -> &StyleEngine {
        &self.styles
    }
    /// Adds an author sheet; marks everything for restyle.
    pub fn add_sheet(&mut self, name: &str, css: &str) -> (SheetId, Vec<ParseError>) {
        let r = self.styles.add_sheet(name, css);
        self.style_dirty_all();
        r
    }
    pub fn replace_sheet(&mut self, id: SheetId, css: &str) -> Vec<ParseError> {
        let r = self.styles.replace_sheet(id, css);
        self.style_dirty_all();
        r
    }
    pub fn remove_sheet(&mut self, id: SheetId) {
        self.styles.remove_sheet(id);
        self.style_dirty_all();
    }
    pub fn set_viewport(&mut self, size: Size, scale: f32) {
        let scale = if scale > 0.0 { scale } else { 1.0 };
        if self.cx.viewport == size && self.scale == scale {
            return;
        }
        let size_changed = self.cx.viewport != size;
        self.cx.viewport = size;
        self.scale = scale;
        self.dirty.paint = true;
        if size_changed {
            self.style_dirty_all();
            self.layout_all_dirty();
        }
    }
    pub fn viewport(&self) -> Size {
        self.cx.viewport
    }
    pub fn scale(&self) -> f32 {
        self.scale
    }
    pub fn set_theme(&mut self, theme: ThemeMode) {
        if self.cx.theme != theme {
            self.cx.theme = theme;
            self.style_dirty_all();
        }
    }
    pub fn theme(&self) -> ThemeMode {
        self.cx.theme
    }
    /// Window background colour put in `DisplayList::clear`.
    pub fn set_clear_color(&mut self, color: Color) {
        if self.clear != color {
            self.clear = color;
            self.dirty.paint = true;
        }
    }
    pub fn set_clipboard(&mut self, clipboard: Box<dyn Clipboard>) {
        self.clipboard = Some(clipboard);
    }

    // ---- geometry (valid after `frame` or `layout`) ----

    /// Runs style, layout and paint now if anything changed (normally `frame` does it), so
    /// `rect`, `hit_test` and the scroll queries are current.
    pub fn layout(&mut self) {
        let now = self.now;
        self.update(now);
    }

    // ---- running ----

    pub fn events(&mut self) -> Vec<UiEvent> {
        std::mem::take(&mut self.events)
    }
    pub fn requests(&mut self) -> Vec<PlatformRequest> {
        std::mem::take(&mut self.requests)
    }
    /// Something changed (tree, style, animation due) since the last frame.
    pub fn needs_frame(&self, now: Instant) -> bool {
        let d = self.dirty;
        d.style || d.layout || d.paint || d.a11y || self.next_due(now).is_some_and(|t| t <= now)
    }

    /// Soonest instant any timer (animation, smooth scroll, scrollbar fade, caret blink) needs a frame.
    fn next_due(&self, now: Instant) -> Option<Instant> {
        [
            self.anim_next_due(now),
            self.scroll_next_due(now),
            self.form_next_due(now),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    /// Runs every pipeline stage that has work and returns whether the display list changed.
    /// Fetch it with `display_list` (no copy). `frame` is `update` plus a copy.
    pub fn update(&mut self, now: Instant) -> bool {
        self.now = now;
        self.stats.frame += 1;
        let t0 = Instant::now();
        self.scroll_tick(now);
        let mut restyled = false;
        for _ in 0..3 {
            if self.dirty.style {
                self.restyle();
                restyled = true;
            }
            self.animate(now);
            if !self.dirty.style {
                break;
            }
        }
        let t1 = Instant::now();
        let mut relaid = false;
        if self.dirty.layout {
            self.relayout();
            self.scroll_after_layout();
            relaid = true;
        }
        let t2 = Instant::now();
        let phase = self.form_caret_phase(now);
        if phase != self.paint_st.caret_phase {
            self.paint_st.caret_phase = phase;
            self.dirty.paint = true;
        }
        let painted = self.dirty.paint;
        if painted {
            self.paint(now);
        }
        let t3 = Instant::now();
        if restyled {
            self.stats.style_ms = (t1 - t0).as_secs_f32() * 1000.0;
        }
        if relaid {
            self.stats.layout_ms = (t2 - t1).as_secs_f32() * 1000.0;
        }
        if painted {
            self.stats.paint_ms = (t3 - t2).as_secs_f32() * 1000.0;
        }
        self.stats.animations = self.anim_count();
        painted
    }

    /// The display list of the last `update`/`frame`.
    pub fn display_list(&self) -> &DisplayList {
        &self.paint_st.list
    }

    /// Style, layout, animations, paint. Cheap when nothing changed (use `update` + `display_list`
    /// to avoid the copy of the display list).
    pub fn frame(&mut self, now: Instant) -> FrameOutput {
        self.update(now);
        let a11y = self.a11y_take_update();
        FrameOutput {
            list: self.paint_st.list.clone(),
            cursor: self.current_cursor(),
            next_frame: self.next_due(now),
            a11y,
        }
    }
}
