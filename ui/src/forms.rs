//! Form controls: `<input>` (text, password, search, email, number,
//! checkbox, radio, range), `<textarea>`, `<select>` (in-document popup),
//! `<progress>`. Text editing with `EditBuffer`, IME, caret and selection
//! geometry, checkbox/radio/range behaviour.
//!
//! OWNER: forms agent. Called by `events.rs` (events agent) and painted by
//! `controls.rs` (controls agent) through the types and functions below.
//!
//! Notes for neighbours:
//! - Text field geometry (`TextFieldView`) is in the node's local (border-box) coordinates.
//! - A textarea's vertical scroll is `Element::scroll.offset.y`; this module only writes it
//!   (through `scroll_to`) to keep the caret visible. Its scroll range needs
//!   `form_text_height` in `NodeLayout::scroll_size`.
//! - The select popup is a `div.weft-select-popup[tabindex=-1]` in `<body>`; the select keeps
//!   its popup open while focus is on the select or inside the popup.

use std::ops::Range;
use std::sync::Arc;
use std::time::{Duration, Instant};

use slotmap::Key as _;
use unicode_segmentation::UnicodeSegmentation;
use weft_base::{Point, Rect, TextAlign, TextWrap};
use weft_edit::{EditBuffer, LineNav, Motion, Unit};
use weft_style::{ComputedStyle, ElementState, LineHeight, WhiteSpace};
use weft_text::{LayoutOptions, TextLayout, TextRun, TextStyle};

use crate::{ImeEvent, Key, Modifiers, NodeId, PlatformRequest, Ui, UiEvent};

/// Half-period of the caret blink.
const BLINK: Duration = Duration::from_millis(500);
/// Replacement for each grapheme of a password.
const BULLET: char = '\u{2022}';
/// Height of one select popup row.
const ROW_H: f32 = 28.0;
/// Class names of the select popup.
const POPUP_CLASS: &str = "weft-select-popup";
const OPTION_CLASS: &str = "weft-select-option";

/// Per-element form state (field of `Element::form`), created lazily by `ensure_form`.
pub(crate) struct FormNode {
    kind: ControlKind,
    /// Text of inputs/textareas, with caret, selection, undo and IME preedit.
    buf: EditBuffer,
    /// Horizontal scroll of the text inside the content box.
    scroll_x: f32,
    /// The user (or `set_value`) changed the value: later `value` attribute changes are ignored.
    dirty: bool,
    checked: bool,
    checked_dirty: bool,
    /// Range value once set by the user or `set_value` (else the `value` attribute).
    range_val: Option<f64>,
    /// Value at the last `Change` (blur) or attribute/programmatic update.
    committed: String,
    /// The user edited since `committed`.
    edited: bool,
    /// Start of the caret blink cycle.
    epoch: Instant,
    drag: Option<Drag>,
    /// The caret must be scrolled into view at the next opportunity.
    follow: bool,
    /// Bumped whenever the preedit changes (part of the layout cache key).
    preedit_gen: u32,
    cache: Option<ViewCache>,
    placeholder_cache: Option<PlaceholderCache>,
    /// Text of the children a `<textarea>` last took its default value from.
    children_snapshot: String,
    /// The selected `<option>` once chosen by the user or `set_value`.
    sel_option: Option<NodeId>,
    /// The open popup node.
    popup: Option<NodeId>,
    /// Highlighted option index of the open popup.
    highlight: usize,
    /// Last IME rect sent to the platform (window coordinates).
    ime_sent: Option<Rect>,
}

impl FormNode {
    fn new(kind: ControlKind) -> FormNode {
        FormNode {
            kind,
            buf: EditBuffer::new("", kind == ControlKind::Textarea),
            scroll_x: 0.0,
            dirty: false,
            checked: false,
            checked_dirty: false,
            range_val: None,
            committed: String::new(),
            edited: false,
            epoch: Instant::now(),
            drag: None,
            follow: false,
            preedit_gen: 0,
            cache: None,
            placeholder_cache: None,
            children_snapshot: String::new(),
            sel_option: None,
            popup: None,
            highlight: 0,
            ime_sent: None,
        }
    }
}

enum Drag {
    /// Text selection drag; the selection stays anchored on `lo..hi` (word/paragraph clicks keep their unit).
    Text { lo: usize, hi: usize },
    /// Range thumb drag; `moved` when the value changed since the press.
    Range { moved: bool },
}

#[derive(PartialEq)]
struct LayoutKey {
    rev: u64,
    preedit_gen: u32,
    preedit_head: usize,
    width: Option<u32>,
    password: bool,
    wrap: TextWrap,
    align: TextAlign,
    style: TextStyle,
}

struct ViewCache {
    key: LayoutKey,
    layout: Arc<TextLayout>,
    map: Arc<OffsetMap>,
}

struct PlaceholderCache {
    text: String,
    width: Option<u32>,
    wrap: TextWrap,
    style: TextStyle,
    layout: Arc<TextLayout>,
}

/// Maps byte offsets between `EditBuffer::text()`, its display text (preedit spliced in) and the
/// text actually laid out (display text, or one bullet per grapheme for passwords).
struct OffsetMap {
    /// Caret of the buffer (where the preedit sits).
    head: usize,
    /// Preedit length in bytes (0 = none).
    plen: usize,
    /// Display-text offset of each grapheme start (passwords only).
    starts: Option<Vec<usize>>,
    /// Length of the display text.
    dlen: usize,
}

impl OffsetMap {
    fn display_to_layout(&self, d: usize) -> usize {
        match &self.starts {
            None => d,
            Some(s) => s.partition_point(|&x| x < d) * BULLET.len_utf8(),
        }
    }

    fn buf_to_layout(&self, b: usize) -> usize {
        let d = if self.plen > 0 && b > self.head {
            b + self.plen
        } else {
            b
        };
        self.display_to_layout(d)
    }

    fn layout_to_display(&self, l: usize) -> usize {
        match &self.starts {
            None => l,
            Some(s) => s.get(l / BULLET.len_utf8()).copied().unwrap_or(self.dlen),
        }
    }

    fn layout_to_buf(&self, l: usize) -> usize {
        let d = self.layout_to_display(l);
        if self.plen == 0 || d <= self.head {
            d
        } else if d < self.head + self.plen {
            self.head
        } else {
            d - self.plen
        }
    }
}

/// Visual line navigation for the buffer over the field's layout.
struct Nav {
    layout: Arc<TextLayout>,
    map: Arc<OffsetMap>,
    page: usize,
}

impl LineNav for Nav {
    fn line_count(&self) -> usize {
        self.layout.lines.len()
    }
    fn line_of(&self, offset: usize) -> usize {
        self.layout.line_of(self.map.buf_to_layout(offset))
    }
    fn line_range(&self, line: usize) -> (usize, usize) {
        match self
            .layout
            .lines
            .get(line.min(self.layout.lines.len().saturating_sub(1)))
        {
            Some(l) => (
                self.map.layout_to_buf(l.range.start),
                self.map.layout_to_buf(l.range.end),
            ),
            None => (0, 0),
        }
    }
    fn x_of(&self, offset: usize) -> f32 {
        self.layout.caret_rect(self.map.buf_to_layout(offset)).x
    }
    fn offset_at(&self, line: usize, x: f32) -> usize {
        self.map.layout_to_buf(self.layout.offset_at(line, x))
    }
    fn page_lines(&self) -> usize {
        self.page
    }
}

/// Everything needed to place a text field's text: content box, text style, layout and origin.
struct Field {
    content: Rect,
    line_h: f32,
    layout: Arc<TextLayout>,
    map: Arc<OffsetMap>,
    /// Top-left of the layout in the node's local coordinates (scroll applied).
    origin: Point,
    /// The text wraps at the content width.
    wrap: bool,
    multiline: bool,
}

/// What a form element is, derived from its tag and `type` attribute.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ControlKind {
    /// text, password, search, email, url, tel, number
    TextInput,
    Textarea,
    Checkbox,
    Radio,
    Range,
    Select,
    Progress,
}

/// Geometry of a text field's text for painting, in the node's local (border-box) coordinates.
pub(crate) struct TextFieldView {
    /// Layout of the display text (password bullets, preedit spliced in) or of the placeholder.
    pub layout: Arc<TextLayout>,
    /// Where the layout's top-left is (padding, scroll and vertical centring applied).
    pub origin: Point,
    /// Content box the text is clipped to.
    pub clip: Rect,
    /// `layout` is the placeholder, not the value.
    pub placeholder: bool,
    /// Selection highlight rects (empty when collapsed or unfocused).
    pub selection: Vec<Rect>,
    /// Caret rect when focused with a collapsed selection.
    pub caret: Option<Rect>,
    /// Underlines for the IME preedit.
    pub preedit: Vec<Rect>,
}

fn text_style_of(cs: &ComputedStyle) -> TextStyle {
    TextStyle {
        families: cs.font_family.clone(),
        size: cs.font_size,
        weight: cs.font_weight,
        italic: cs.font_italic,
        letter_spacing: cs.letter_spacing,
        line_height: match cs.line_height {
            LineHeight::Normal => None,
            lh => Some(lh.resolve(cs.font_size)),
        },
        tabular_nums: cs.tabular_nums,
    }
}

fn fmt_num(v: f64) -> String {
    let r = (v * 1e9).round() / 1e9;
    if r.fract() == 0.0 && r.abs() < 1e15 {
        format!("{}", r as i64)
    } else {
        format!("{r}")
    }
}

/// The text a key press types (None when the key is not text or Ctrl/Cmd is held).
fn typed_text<'a>(key: &Key, text: Option<&'a str>, mods: Modifiers) -> Option<&'a str> {
    if mods.ctrl || mods.meta {
        return None;
    }
    let t = match (text, key) {
        (Some(t), _) if !t.is_empty() => t,
        (_, Key::Space) => " ",
        _ => return None,
    };
    (!t.chars().any(char::is_control)).then_some(t)
}

fn row_css(selected: bool, highlighted: bool, disabled: bool) -> String {
    let bg = if highlighted {
        "background-color:rgba(255,255,255,0.14);"
    } else if selected {
        "background-color:rgba(255,255,255,0.07);"
    } else {
        ""
    };
    let dim = if disabled { "opacity:0.4;" } else { "" };
    format!(
        "height:{ROW_H}px;line-height:{ROW_H}px;padding:0 10px;border-radius:5px;white-space:nowrap;\
         overflow:hidden;text-overflow:ellipsis;cursor:pointer;{bg}{dim}"
    )
}

impl Ui {
    // ---- small accessors ----

    fn fm(&self, node: NodeId) -> Option<&FormNode> {
        self.dom.element(node)?.form.as_deref()
    }

    fn fm_mut(&mut self, node: NodeId) -> Option<&mut FormNode> {
        self.dom.element_mut(node)?.form.as_deref_mut()
    }

    fn is_password(&self, node: NodeId) -> bool {
        self.dom
            .attr(node, "type")
            .is_some_and(|t| t.trim().eq_ignore_ascii_case("password"))
    }

    fn form_disabled(&self, node: NodeId) -> bool {
        self.dom
            .element(node)
            .is_some_and(|e| e.state.contains(ElementState::DISABLED))
    }

    fn is_readonly(&self, node: NodeId) -> bool {
        self.dom.attr(node, "readonly").is_some()
    }

    fn num_attr(&self, node: NodeId, name: &str) -> Option<f64> {
        self.dom
            .attr(node, name)
            .and_then(|v| v.trim().parse::<f64>().ok())
            .filter(|v| v.is_finite())
    }

    /// Content box (inside border and padding) in local coordinates.
    fn content_box(&self, node: NodeId) -> Rect {
        let Some(el) = self.dom.element(node) else {
            return Rect::ZERO;
        };
        let l = &el.layout;
        Rect::new(
            l.border.left + l.padding.left,
            l.border.top + l.padding.top,
            (l.size.w - l.border.horizontal() - l.padding.horizontal()).max(0.0),
            (l.size.h - l.border.vertical() - l.padding.vertical()).max(0.0),
        )
    }

    /// The form state of `node`, created (or rebuilt after a `type` change) on demand. For an unedited
    /// textarea the default value follows its text children.
    fn ensure_form(&mut self, node: NodeId) -> Option<ControlKind> {
        let kind = self.control_kind(node)?;
        let existing = self.dom.element(node)?.form.as_ref().map(|f| f.kind);
        if existing != Some(kind) {
            let mut f = FormNode::new(kind);
            match kind {
                ControlKind::TextInput => {
                    let v = self.dom.attr(node, "value").unwrap_or("");
                    f.buf.set_text(v);
                    f.committed = f.buf.text().to_string();
                    f.buf.set_max_len(
                        self.num_attr(node, "maxlength")
                            .map(|n| n.max(0.0) as usize),
                    );
                }
                ControlKind::Textarea => {
                    let txt = self.text_content(node);
                    f.buf.set_text(&txt);
                    f.committed = f.buf.text().to_string();
                    f.children_snapshot = txt;
                    f.buf.set_max_len(
                        self.num_attr(node, "maxlength")
                            .map(|n| n.max(0.0) as usize),
                    );
                }
                ControlKind::Checkbox | ControlKind::Radio => {
                    f.checked = self.dom.attr(node, "checked").is_some();
                }
                _ => {}
            }
            self.dom.element_mut(node)?.form = Some(Box::new(f));
            self.sync_states(node);
        } else if kind == ControlKind::Textarea && self.fm(node).is_some_and(|f| !f.dirty) {
            let txt = self.text_content(node);
            if self.fm(node).is_some_and(|f| f.children_snapshot != txt) {
                if let Some(f) = self.fm_mut(node) {
                    f.buf.set_text(&txt);
                    f.committed = f.buf.text().to_string();
                    f.children_snapshot = txt;
                    f.preedit_gen += 1;
                }
                self.sync_states(node);
                self.layout_content_changed(node);
                self.dirty.paint = true;
            }
        }
        Some(kind)
    }

    /// Updates `PLACEHOLDER_SHOWN` / `CHECKED` from the form state.
    fn sync_states(&mut self, node: NodeId) {
        let Some(kind) = self.fm(node).map(|f| f.kind) else {
            return;
        };
        let (bit, on) = match kind {
            ControlKind::TextInput | ControlKind::Textarea => {
                let has_ph = self
                    .dom
                    .attr(node, "placeholder")
                    .is_some_and(|p| !p.is_empty());
                let empty = self
                    .fm(node)
                    .is_some_and(|f| f.buf.text().is_empty() && f.buf.preedit_range().is_none());
                (ElementState::PLACEHOLDER_SHOWN, has_ph && empty)
            }
            ControlKind::Checkbox | ControlKind::Radio => (
                ElementState::CHECKED,
                self.fm(node).is_some_and(|f| f.checked),
            ),
            _ => return,
        };
        if self
            .dom
            .element(node)
            .is_some_and(|e| e.state.contains(bit) != on)
        {
            self.set_state(node, bit, on);
        }
    }

    // ---- kinds and text ----

    /// The control kind of an element (None for non-controls).
    pub(crate) fn control_kind(&self, node: NodeId) -> Option<ControlKind> {
        let el = self.dom.element(node)?;
        match el.tag.as_str() {
            "textarea" => Some(ControlKind::Textarea),
            "select" => Some(ControlKind::Select),
            "progress" => Some(ControlKind::Progress),
            "input" => {
                let ty = el.attr("type").unwrap_or("").trim();
                let is = |n: &str| ty.eq_ignore_ascii_case(n);
                if is("checkbox") {
                    Some(ControlKind::Checkbox)
                } else if is("radio") {
                    Some(ControlKind::Radio)
                } else if is("range") {
                    Some(ControlKind::Range)
                } else if [
                    "button", "submit", "reset", "image", "file", "hidden", "color",
                ]
                .iter()
                .any(|t| is(t))
                {
                    None
                } else {
                    Some(ControlKind::TextInput)
                }
            }
            _ => None,
        }
    }

    /// Text shown inside an input/textarea for sizing (value, or password bullets), `None` if not a text field.
    pub(crate) fn form_display_text(&self, node: NodeId) -> Option<String> {
        let kind = self.control_kind(node)?;
        if !matches!(kind, ControlKind::TextInput | ControlKind::Textarea) {
            return None;
        }
        let text = match self.fm(node) {
            Some(f) if f.dirty || kind == ControlKind::TextInput => {
                f.buf.display_text().into_owned()
            }
            Some(_) => self.text_content(node),
            None if kind == ControlKind::Textarea => self.text_content(node),
            None => self.dom.attr(node, "value").unwrap_or("").to_string(),
        };
        if self.is_password(node) {
            Some(text.graphemes(true).map(|_| BULLET).collect())
        } else {
            Some(text)
        }
    }

    /// Height of the laid-out text of a `<textarea>` at `content_w` (0 for anything else). Layout uses it
    /// for the scroll extent of the field.
    pub(crate) fn form_text_height(&mut self, node: NodeId, content_w: f32) -> f32 {
        if self.ensure_form(node) != Some(ControlKind::Textarea) {
            return 0.0;
        }
        let Some(cs) = self.style_arc(node).cloned() else {
            return 0.0;
        };
        let ts = text_style_of(&cs);
        let wrap = self.wraps(node, &cs);
        let width = (wrap && content_w > 0.0).then_some(content_w);
        match self.cached_layout(
            node,
            &ts,
            width,
            if wrap { TextWrap::Word } else { TextWrap::None },
            cs.text_align,
        ) {
            Some((l, _)) => l.size.h,
            None => 0.0,
        }
    }

    /// Whether a textarea wraps at its content width.
    fn wraps(&self, node: NodeId, cs: &ComputedStyle) -> bool {
        self.control_kind(node) == Some(ControlKind::Textarea)
            && !self
                .dom
                .attr(node, "wrap")
                .is_some_and(|w| w.trim().eq_ignore_ascii_case("off"))
            && !matches!(cs.white_space, WhiteSpace::NoWrap | WhiteSpace::Pre)
    }

    /// Layout of the display text, from the cache when the key matches.
    fn cached_layout(
        &mut self,
        node: NodeId,
        ts: &TextStyle,
        width: Option<f32>,
        wrap: TextWrap,
        align: TextAlign,
    ) -> Option<(Arc<TextLayout>, Arc<OffsetMap>)> {
        let password = self.is_password(node);
        let key = {
            let f = self.fm(node)?;
            LayoutKey {
                rev: f.buf.revision(),
                preedit_gen: f.preedit_gen,
                preedit_head: if f.buf.preedit_range().is_some() {
                    f.buf.head()
                } else {
                    0
                },
                width: width.map(f32::to_bits),
                password,
                wrap,
                align,
                style: ts.clone(),
            }
        };
        if let Some(c) = &self.fm(node)?.cache
            && c.key == key
        {
            return Some((c.layout.clone(), c.map.clone()));
        }
        let (display, head, plen) = {
            let b = &self.fm(node)?.buf;
            (
                b.display_text().into_owned(),
                b.head(),
                b.preedit_range().map_or(0, |r| r.len()),
            )
        };
        let dlen = display.len();
        let (text, starts) = if password {
            let starts: Vec<usize> = display.grapheme_indices(true).map(|(i, _)| i).collect();
            (
                starts.iter().map(|_| BULLET).collect::<String>(),
                Some(starts),
            )
        } else {
            (display, None)
        };
        let runs = [TextRun {
            range: 0..text.len(),
            style: ts.clone(),
        }];
        let opts = LayoutOptions {
            max_width: width,
            wrap,
            align,
            max_lines: None,
            ellipsis: false,
        };
        let layout = self.fonts.layout(&text, &runs, &opts);
        let map = Arc::new(OffsetMap {
            head,
            plen,
            starts,
            dlen,
        });
        self.fm_mut(node)?.cache = Some(ViewCache {
            key,
            layout: layout.clone(),
            map: map.clone(),
        });
        Some((layout, map))
    }

    /// The text field's current geometry; None when it is not a text field or not styled yet.
    fn field(&mut self, node: NodeId) -> Option<Field> {
        let kind = self.ensure_form(node)?;
        if !matches!(kind, ControlKind::TextInput | ControlKind::Textarea) {
            return None;
        }
        let cs = self.style_arc(node)?.clone();
        let content = self.content_box(node);
        let ts = text_style_of(&cs);
        let multiline = kind == ControlKind::Textarea;
        let wrap = self.wraps(node, &cs);
        let width = (wrap && content.w > 0.0).then_some(content.w);
        let align = if multiline {
            cs.text_align
        } else {
            TextAlign::Start
        };
        let (layout, map) = self.cached_layout(
            node,
            &ts,
            width,
            if multiline && wrap {
                TextWrap::Word
            } else {
                TextWrap::None
            },
            align,
        )?;
        let m = self.fonts.metrics(&ts);
        let line_h = ts
            .line_height
            .unwrap_or(m.ascent + m.descent + m.leading)
            .max(1.0);
        let scroll_x = self.fm(node)?.scroll_x;
        let scroll = self.dom.element(node)?.scroll.offset;
        let origin = if multiline {
            Point::new(content.x - scroll_x, content.y - scroll.y)
        } else {
            let h = if layout.size.h > 0.0 {
                layout.size.h
            } else {
                line_h
            };
            Point::new(
                content.x - scroll_x,
                content.y + ((content.h - h) / 2.0).round(),
            )
        };
        Some(Field {
            content,
            line_h,
            layout,
            map,
            origin,
            wrap,
            multiline,
        })
    }

    /// Caret rect in layout coordinates (preedit aware).
    fn caret_in_layout(&self, node: NodeId, f: &Field) -> Rect {
        let Some(form) = self.fm(node) else {
            return Rect::new(0.0, 0.0, 1.0, f.line_h);
        };
        let b = &form.buf;
        let d = match (b.preedit_cursor(), b.preedit_range()) {
            (Some(c), _) => c.start,
            (None, Some(r)) => r.end,
            _ => b.head(),
        };
        if f.layout.lines.is_empty() {
            return Rect::new(0.0, 0.0, 1.0, f.line_h);
        }
        f.layout.caret_rect(f.map.display_to_layout(d))
    }

    fn nav_of(f: &Field) -> Nav {
        Nav {
            layout: f.layout.clone(),
            map: f.map.clone(),
            page: ((f.content.h / f.line_h).floor() as usize).max(1),
        }
    }

    /// Painting data of a text field (lays out with the element's font; uses `::placeholder`/`::selection` styles).
    pub(crate) fn form_view(&mut self, node: NodeId, now: Instant) -> Option<TextFieldView> {
        let _ = now;
        self.ensure_form(node)?;
        if self.fm(node)?.follow {
            self.apply_follow(node);
        }
        let f = self.field(node)?;
        let focused = self.focused() == Some(node);
        let (sel, preedit, empty) = {
            let b = &self.fm(node)?.buf;
            (
                b.selection(),
                b.preedit_range(),
                b.text().is_empty() && b.preedit_range().is_none(),
            )
        };
        let selection = if focused && !sel.is_empty() {
            let r = f.map.buf_to_layout(sel.start)..f.map.buf_to_layout(sel.end);
            f.layout
                .selection_rects(r)
                .into_iter()
                .map(|r| r.translate(f.origin))
                .collect()
        } else {
            Vec::new()
        };
        let caret_local = self.caret_in_layout(node, &f).translate(f.origin);
        let caret = (focused && sel.is_empty()).then_some(caret_local);
        let preedit_rects = match preedit {
            Some(r) => {
                let r = f.map.display_to_layout(r.start)..f.map.display_to_layout(r.end);
                f.layout
                    .selection_rects(r)
                    .into_iter()
                    .map(|r| r.translate(f.origin))
                    .collect()
            }
            None => Vec::new(),
        };
        if focused {
            self.push_ime_rect(node, caret_local, false);
        }
        let placeholder_text = self
            .dom
            .attr(node, "placeholder")
            .filter(|p| !p.is_empty() && empty)
            .map(str::to_string);
        if let Some(text) = placeholder_text
            && let Some((layout, origin)) = self.placeholder_layout(node, &f, &text)
        {
            return Some(TextFieldView {
                layout,
                origin,
                clip: f.content,
                placeholder: true,
                selection,
                caret,
                preedit: preedit_rects,
            });
        }
        Some(TextFieldView {
            layout: f.layout.clone(),
            origin: f.origin,
            clip: f.content,
            placeholder: false,
            selection,
            caret,
            preedit: preedit_rects,
        })
    }

    fn placeholder_layout(
        &mut self,
        node: NodeId,
        f: &Field,
        text: &str,
    ) -> Option<(Arc<TextLayout>, Point)> {
        let el = self.dom.element(node)?;
        let cs = el
            .style
            .placeholder
            .clone()
            .or_else(|| self.style_arc(node).cloned())?;
        let ts = text_style_of(&cs);
        let width = (f.wrap && f.content.w > 0.0).then_some(f.content.w);
        let wrap = if f.wrap {
            TextWrap::Word
        } else {
            TextWrap::None
        };
        let cached = self
            .fm(node)?
            .placeholder_cache
            .as_ref()
            .filter(|c| {
                c.text == text
                    && c.width == width.map(f32::to_bits)
                    && c.wrap == wrap
                    && c.style == ts
            })
            .map(|c| c.layout.clone());
        let layout = match cached {
            Some(l) => l,
            None => {
                let runs = [TextRun {
                    range: 0..text.len(),
                    style: ts.clone(),
                }];
                let opts = LayoutOptions {
                    max_width: width,
                    wrap,
                    align: TextAlign::Start,
                    max_lines: None,
                    ellipsis: false,
                };
                let l = self.fonts.layout(text, &runs, &opts);
                self.fm_mut(node)?.placeholder_cache = Some(PlaceholderCache {
                    text: text.to_string(),
                    width: width.map(f32::to_bits),
                    wrap,
                    style: ts,
                    layout: l.clone(),
                });
                l
            }
        };
        let y = if f.multiline {
            f.content.y - self.dom.element(node)?.scroll.offset.y
        } else {
            f.content.y + ((f.content.h - layout.size.h) / 2.0).round()
        };
        Some((layout, Point::new(f.content.x, y)))
    }

    /// Scrolls the field so the caret is inside the content box.
    fn apply_follow(&mut self, node: NodeId) {
        let Some(f) = self.field(node) else { return };
        let c = self.caret_in_layout(node, &f);
        let Some(form) = self.fm_mut(node) else {
            return;
        };
        form.follow = false;
        let mut sx = form.scroll_x;
        if f.wrap {
            sx = 0.0;
        } else {
            if c.x < sx {
                sx = c.x;
            } else if c.x + c.w > sx + f.content.w {
                sx = c.x + c.w - f.content.w;
            }
            sx = sx.clamp(0.0, (f.layout.size.w + 1.0 - f.content.w).max(0.0));
        }
        if (sx - form.scroll_x).abs() > f32::EPSILON {
            form.scroll_x = sx;
            self.dirty.paint = true;
        }
        if f.multiline {
            let cur = self
                .dom
                .element(node)
                .map_or(Point::ZERO, |e| e.scroll.offset);
            let mut sy = cur.y;
            if c.y < sy {
                sy = c.y;
            } else if c.y + c.h > sy + f.content.h {
                sy = c.y + c.h - f.content.h;
            }
            let sy = sy.max(0.0);
            if (sy - cur.y).abs() > 0.01 {
                self.scroll_to(node, Point::new(cur.x, sy), false);
            }
        }
    }

    /// Sends the IME candidate-window rect (caret in window coordinates) when it changed (or `force`).
    fn push_ime_rect(&mut self, node: NodeId, caret_local: Rect, force: bool) {
        let rect = self.node_to_window(node, true).map_rect(&caret_local);
        let Some(form) = self.fm_mut(node) else {
            return;
        };
        if force || form.ime_sent != Some(rect) {
            form.ime_sent = Some(rect);
            self.requests.push(PlatformRequest::Ime(Some(rect)));
        }
    }

    // ---- value helpers ----

    fn range_params(&self, node: NodeId) -> (f64, f64, f64) {
        let min = self.num_attr(node, "min").unwrap_or(0.0);
        let max = self.num_attr(node, "max").unwrap_or(100.0).max(min);
        let step = match self.dom.attr(node, "step") {
            Some(s) if s.trim().eq_ignore_ascii_case("any") => 0.0,
            _ => self
                .num_attr(node, "step")
                .filter(|s| *s > 0.0)
                .unwrap_or(1.0),
        };
        (min, max, step)
    }

    fn snap_range(&self, node: NodeId, v: f64) -> f64 {
        let (min, max, step) = self.range_params(node);
        let v = if step > 0.0 {
            min + ((v - min) / step).round() * step
        } else {
            v
        };
        v.clamp(min, max)
    }

    fn range_value(&self, node: NodeId) -> f64 {
        let (min, max, _) = self.range_params(node);
        let raw = self
            .fm(node)
            .and_then(|f| f.range_val)
            .or_else(|| self.num_attr(node, "value"))
            .unwrap_or(min + (max - min) / 2.0);
        self.snap_range(node, raw)
    }

    /// Sets the range value; true when it changed.
    fn set_range(&mut self, node: NodeId, v: f64) -> bool {
        self.ensure_form(node);
        let v = self.snap_range(node, v);
        let changed = (self.range_value(node) - v).abs() > f64::EPSILON;
        if let Some(f) = self.fm_mut(node) {
            f.range_val = Some(v);
            f.dirty = true;
        }
        if changed {
            self.dirty.paint = true;
            self.a11y_mark_dirty();
        }
        changed
    }

    fn range_from_x(&self, node: NodeId, x: f32) -> f64 {
        let (min, max, _) = self.range_params(node);
        let c = self.content_box(node);
        let track = (c.w - 16.0).max(1.0);
        let frac = f64::from(((x - c.x - 8.0) / track).clamp(0.0, 1.0));
        min + frac * (max - min)
    }

    /// Range/progress fill fraction 0..=1 (None for other controls or indeterminate progress).
    pub(crate) fn form_fraction(&self, node: NodeId) -> Option<f32> {
        match self.control_kind(node)? {
            ControlKind::Range => {
                let (min, max, _) = self.range_params(node);
                let v = self.range_value(node);
                Some(if max > min {
                    ((v - min) / (max - min)).clamp(0.0, 1.0) as f32
                } else {
                    0.0
                })
            }
            ControlKind::Progress => {
                let v = self.num_attr(node, "value")?;
                let max = self
                    .num_attr(node, "max")
                    .filter(|m| *m > 0.0)
                    .unwrap_or(1.0);
                Some((v / max).clamp(0.0, 1.0) as f32)
            }
            _ => None,
        }
    }

    fn options(&self, select: NodeId) -> Vec<NodeId> {
        self.dom
            .descendants(select)
            .into_iter()
            .filter(|&n| self.dom.tag(n) == Some("option"))
            .collect()
    }

    fn form_option_label(&self, opt: NodeId) -> String {
        self.text_content(opt)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn option_value(&self, opt: NodeId) -> String {
        match self.dom.attr(opt, "value") {
            Some(v) => v.to_string(),
            None => self.form_option_label(opt),
        }
    }

    fn option_disabled(&self, opt: NodeId) -> bool {
        self.dom.attr(opt, "disabled").is_some()
    }

    fn selected_option(&self, select: NodeId) -> Option<NodeId> {
        let opts = self.options(select);
        if let Some(s) = self.fm(select).and_then(|f| f.sel_option)
            && opts.contains(&s)
        {
            return Some(s);
        }
        opts.iter()
            .copied()
            .find(|&o| self.dom.attr(o, "selected").is_some())
            .or_else(|| opts.iter().copied().find(|&o| !self.option_disabled(o)))
            .or_else(|| opts.first().copied())
    }

    // ---- caret blink ----

    /// The focused text field's form state, when the caret blinks.
    fn blinking(&self) -> Option<&FormNode> {
        if self.anim_st.frozen || self.cx.reduce_motion {
            return None;
        }
        let f = self.fm(self.focused()?)?;
        matches!(f.kind, ControlKind::TextInput | ControlKind::Textarea).then_some(f)
    }

    /// The caret blink phase for the focused text field (0 when none, frozen animations or reduced motion);
    /// changes every 500 ms. `paint` repaints when it changes.
    pub(crate) fn form_caret_phase(&self, now: Instant) -> u64 {
        match self.blinking() {
            Some(f) => {
                (now.saturating_duration_since(f.epoch).as_millis() / BLINK.as_millis()) as u64
            }
            None => 0,
        }
    }

    /// Whether the caret is in its visible half-period now.
    pub(crate) fn form_caret_visible(&self, now: Instant) -> bool {
        self.form_caret_phase(now).is_multiple_of(2)
    }

    /// When the caret next toggles (None when no caret blinks).
    pub(crate) fn form_next_due(&self, now: Instant) -> Option<Instant> {
        let f = self.blinking()?;
        let phase = self.form_caret_phase(now);
        Some(f.epoch + BLINK * (phase as u32 + 1))
    }

    // ---- attributes and focus ----

    /// A form-relevant attribute changed (`value`, `checked`, `placeholder`, `type`, `maxlength`, `min`, `max`,
    /// `step`, `disabled`, `readonly`...). Updates the control and `PLACEHOLDER_SHOWN`/`CHECKED` state bits.
    pub(crate) fn form_attr_changed(&mut self, node: NodeId, name: &str) {
        if !matches!(
            name,
            "type"
                | "value"
                | "checked"
                | "placeholder"
                | "maxlength"
                | "disabled"
                | "readonly"
                | "min"
                | "max"
                | "step"
                | "wrap"
                | "selected"
        ) {
            return;
        }
        match self.dom.tag(node) {
            Some("option" | "optgroup") => {
                if let Some(sel) = self
                    .dom
                    .ancestors(node)
                    .find(|&a| self.dom.tag(a) == Some("select"))
                {
                    self.layout_content_changed(sel);
                    self.dirty.paint = true;
                }
                return;
            }
            Some("input" | "textarea" | "select" | "progress") => {}
            _ => return,
        }
        let Some(kind) = self.ensure_form(node) else {
            if name == "type"
                && let Some(e) = self.dom.element_mut(node)
            {
                e.form = None;
            }
            return;
        };
        let text_kind = matches!(kind, ControlKind::TextInput | ControlKind::Textarea);
        match name {
            "type" => {
                self.sync_states(node);
                self.layout_content_changed(node);
            }
            "value" => {
                let attr = self.dom.attr(node, "value").unwrap_or("").to_string();
                if let Some(f) = self.fm_mut(node)
                    && !f.dirty
                {
                    match kind {
                        ControlKind::TextInput => {
                            f.buf.set_text(&attr);
                            f.committed = f.buf.text().to_string();
                            f.preedit_gen += 1;
                            f.follow = true;
                        }
                        ControlKind::Range => f.range_val = None,
                        _ => {}
                    }
                }
                self.sync_states(node);
                self.layout_content_changed(node);
            }
            "checked" => {
                let on = self.dom.attr(node, "checked").is_some();
                if let Some(f) = self.fm_mut(node)
                    && !f.checked_dirty
                {
                    f.checked = on;
                }
                self.sync_states(node);
                if on && kind == ControlKind::Radio && self.fm(node).is_some_and(|f| f.checked) {
                    self.uncheck_group(node);
                }
            }
            "placeholder" => {
                self.sync_states(node);
                self.layout_content_changed(node);
            }
            "maxlength" => {
                let max = self
                    .num_attr(node, "maxlength")
                    .map(|n| n.max(0.0) as usize);
                if let Some(f) = self.fm_mut(node) {
                    f.buf.set_max_len(max);
                }
            }
            "disabled" => {
                if kind == ControlKind::Select {
                    self.close_select(node);
                }
            }
            "wrap" if text_kind => self.layout_content_changed(node),
            _ => {}
        }
        self.dirty.paint = true;
        self.a11y_mark_dirty();
    }

    /// Focus moved onto (`true`) or off (`false`) a form control: caret blink restart, IME request
    /// (`PlatformRequest::Ime`), `Change` on blur after edits, select popup closing.
    pub(crate) fn form_focus_changed(&mut self, node: NodeId, focused: bool, now: Instant) {
        if let Some(owner) = self.popup_owner(node) {
            if !focused {
                self.close_select(owner);
            }
            return;
        }
        let Some(kind) = self.ensure_form(node) else {
            return;
        };
        match kind {
            ControlKind::TextInput | ControlKind::Textarea => {
                if focused {
                    if let Some(f) = self.fm_mut(node) {
                        f.epoch = now;
                        f.follow = true;
                    }
                    self.dirty.paint = true;
                    if let Some(f) = self.field(node) {
                        let caret = self.caret_in_layout(node, &f).translate(f.origin);
                        self.push_ime_rect(node, caret, true);
                    }
                } else {
                    let mut change = None;
                    if let Some(f) = self.fm_mut(node) {
                        f.buf.clear_preedit();
                        f.preedit_gen += 1;
                        f.drag = None;
                        f.ime_sent = None;
                        if f.edited {
                            f.edited = false;
                            if f.buf.text() != f.committed {
                                f.committed = f.buf.text().to_string();
                                change = Some(f.committed.clone());
                            }
                        }
                    }
                    if let Some(value) = change {
                        self.events.push(UiEvent::Change { node, value });
                    }
                    self.sync_states(node);
                    self.requests.push(PlatformRequest::Ime(None));
                    self.dirty.paint = true;
                }
            }
            ControlKind::Select if !focused => {
                let open = self.fm(node).and_then(|f| f.popup);
                if let Some(p) = open {
                    let keep = self.focused().is_some_and(|c| self.dom.is_inside(p, c));
                    if !keep {
                        self.close_select(node);
                    }
                }
            }
            ControlKind::Range => {
                if let Some(f) = self.fm_mut(node) {
                    f.drag = None;
                }
            }
            _ => {}
        }
    }

    // ---- keyboard ----

    /// A key reached the focused control. Returns true when consumed (typing, caret movement, editing,
    /// clipboard shortcuts, Enter -> `Submit`, checkbox/radio Space, range arrows, select navigation...).
    /// `pressed` is false for releases (ignored). Emits `Input`/`Change`/`Submit` events.
    pub(crate) fn form_key(
        &mut self,
        node: NodeId,
        key: &Key,
        mods: Modifiers,
        text: Option<&str>,
        pressed: bool,
        now: Instant,
    ) -> bool {
        if !pressed {
            return false;
        }
        if let Some(owner) = self.popup_owner(node) {
            return self.select_key(owner, key, mods, text, now);
        }
        let Some(kind) = self.ensure_form(node) else {
            return false;
        };
        if self.form_disabled(node) {
            return false;
        }
        match kind {
            ControlKind::TextInput | ControlKind::Textarea => {
                self.text_key(node, kind, key, mods, text, now)
            }
            ControlKind::Checkbox | ControlKind::Radio => {
                if matches!(key, Key::Space) && !mods.ctrl && !mods.meta {
                    self.toggle_check(node);
                    true
                } else {
                    false
                }
            }
            ControlKind::Range => self.range_key(node, key, now),
            ControlKind::Select => self.select_key(node, key, mods, text, now),
            ControlKind::Progress => false,
        }
    }

    /// Applies `f` to the buffer (with line navigation when `nav`), then emits `Input` on text changes and
    /// refreshes the caret. Returns whether text or selection changed.
    fn edit(
        &mut self,
        node: NodeId,
        now: Instant,
        nav: bool,
        f: impl FnOnce(&mut EditBuffer, Option<&dyn LineNav>),
    ) -> bool {
        let nav = if nav {
            self.field(node).map(|fl| Self::nav_of(&fl))
        } else {
            None
        };
        let Some(form) = self.fm_mut(node) else {
            return false;
        };
        let (rev, sel) = (form.buf.revision(), (form.buf.anchor(), form.buf.head()));
        f(&mut form.buf, nav.as_ref().map(|n| n as &dyn LineNav));
        let text_changed = form.buf.revision() != rev;
        let sel_changed = (form.buf.anchor(), form.buf.head()) != sel;
        if text_changed {
            form.dirty = true;
            form.edited = true;
            form.preedit_gen += 1;
        }
        if text_changed {
            let value = self.value(node);
            self.events.push(UiEvent::Input { node, value });
            self.sync_states(node);
            self.layout_content_changed(node);
            self.a11y_mark_dirty();
        }
        if text_changed || sel_changed {
            self.form_touch(node, now);
        }
        text_changed || sel_changed
    }

    fn put_clipboard(&mut self, text: String) {
        if let Some(c) = self.clipboard.as_mut() {
            c.set(text.clone());
        }
        self.requests.push(PlatformRequest::SetClipboard(text));
    }

    fn text_key(
        &mut self,
        node: NodeId,
        kind: ControlKind,
        key: &Key,
        mods: Modifiers,
        text: Option<&str>,
        now: Instant,
    ) -> bool {
        let readonly = self.is_readonly(node);
        let password = self.is_password(node);
        let multiline = kind == ControlKind::Textarea;
        let extend = mods.shift;

        if mods.meta
            && !mods.ctrl
            && let Key::Character(c) = key
        {
            match c.to_ascii_lowercase().as_str() {
                "a" => {
                    self.edit(node, now, false, |b, _| b.select_all());
                }
                "c" => {
                    if !password && let Some(t) = self.fm(node).and_then(|f| f.buf.copy()) {
                        self.put_clipboard(t);
                    }
                }
                "x" => {
                    if !readonly && !password {
                        let mut cut = None;
                        self.edit(node, now, false, |b, _| cut = b.cut());
                        if let Some(t) = cut {
                            self.put_clipboard(t);
                        }
                    }
                }
                "v" => {
                    if !readonly && let Some(t) = self.clipboard.as_mut().and_then(|c| c.get()) {
                        self.edit(node, now, false, |b, _| b.insert(&t));
                    }
                }
                "z" => {
                    if !readonly {
                        self.edit(node, now, false, |b, _| {
                            if extend {
                                b.redo();
                            } else {
                                b.undo();
                            }
                        });
                    }
                }
                "y" => {
                    if !readonly {
                        self.edit(node, now, false, |b, _| {
                            b.redo();
                        });
                    }
                }
                _ => return false,
            }
            return true;
        }

        let motion = match key {
            Key::ArrowLeft => Some(if mods.meta {
                Motion::LineStart
            } else if mods.alt {
                Motion::WordLeft
            } else {
                Motion::Left
            }),
            Key::ArrowRight => Some(if mods.meta {
                Motion::LineEnd
            } else if mods.alt {
                Motion::WordRight
            } else {
                Motion::Right
            }),
            Key::ArrowUp => Some(if !multiline || mods.meta {
                Motion::DocStart
            } else {
                Motion::Up
            }),
            Key::ArrowDown => Some(if !multiline || mods.meta {
                Motion::DocEnd
            } else {
                Motion::Down
            }),
            Key::Home => Some(if mods.meta || mods.ctrl {
                Motion::DocStart
            } else {
                Motion::LineStart
            }),
            Key::End => Some(if mods.meta || mods.ctrl {
                Motion::DocEnd
            } else {
                Motion::LineEnd
            }),
            Key::PageUp => Some(if multiline {
                Motion::PageUp
            } else {
                Motion::DocStart
            }),
            Key::PageDown => Some(if multiline {
                Motion::PageDown
            } else {
                Motion::DocEnd
            }),
            _ => None,
        };
        if let Some(m) = motion {
            self.edit(node, now, true, |b, nav| b.move_caret(m, extend, nav));
            return true;
        }

        let unit = if mods.meta {
            Unit::Line
        } else if mods.alt {
            Unit::Word
        } else {
            Unit::Grapheme
        };
        match key {
            Key::Backspace => {
                if !readonly {
                    self.edit(node, now, unit == Unit::Line, |b, nav| {
                        b.delete_backward(unit, nav)
                    });
                }
                true
            }
            Key::Delete => {
                if !readonly {
                    self.edit(node, now, unit == Unit::Line, |b, nav| {
                        b.delete_forward(unit, nav)
                    });
                }
                true
            }
            Key::Enter => {
                if multiline {
                    let submit = self.dom.attr(node, "data-submit").is_some();
                    if submit && !mods.shift {
                        let value = self.value(node);
                        self.events.push(UiEvent::Submit { node, value });
                    } else if !readonly {
                        self.edit(node, now, false, |b, _| b.insert("\n"));
                    }
                } else {
                    let value = self.value(node);
                    self.events.push(UiEvent::Submit { node, value });
                }
                true
            }
            Key::Tab | Key::Escape => false,
            _ => match typed_text(key, text, mods) {
                Some(t) => {
                    if !readonly {
                        self.edit(node, now, false, |b, _| b.insert(t));
                    }
                    true
                }
                None => false,
            },
        }
    }

    fn range_key(&mut self, node: NodeId, key: &Key, now: Instant) -> bool {
        let _ = now;
        let (min, max, step) = self.range_params(node);
        let unit = if step > 0.0 {
            step
        } else {
            (max - min) / 100.0
        };
        let page = (unit).max((max - min) / 10.0);
        let cur = self.range_value(node);
        let target = match key {
            Key::ArrowLeft | Key::ArrowDown => cur - unit,
            Key::ArrowRight | Key::ArrowUp => cur + unit,
            Key::PageDown => cur - page,
            Key::PageUp => cur + page,
            Key::Home => min,
            Key::End => max,
            _ => return false,
        };
        if self.set_range(node, target) {
            self.emit_input(node);
            self.emit_change(node);
        }
        true
    }

    fn emit_input(&mut self, node: NodeId) {
        let value = self.value(node);
        self.events.push(UiEvent::Input { node, value });
    }

    fn emit_change(&mut self, node: NodeId) {
        let value = self.value(node);
        self.events.push(UiEvent::Change { node, value });
    }

    // ---- IME ----

    /// IME event for the focused text field. Returns true when consumed.
    pub(crate) fn form_ime(&mut self, node: NodeId, event: &ImeEvent, now: Instant) -> bool {
        if !matches!(
            self.ensure_form(node),
            Some(ControlKind::TextInput | ControlKind::Textarea)
        ) {
            return false;
        }
        if self.form_disabled(node) {
            return false;
        }
        let readonly = self.is_readonly(node);
        match event {
            ImeEvent::Enabled => {}
            ImeEvent::Preedit(s, cursor) => {
                if readonly {
                    return true;
                }
                if let Some(f) = self.fm_mut(node) {
                    if s.is_empty() {
                        f.buf.clear_preedit();
                    } else {
                        f.buf.set_preedit(s, cursor.map(|(a, b)| a..b));
                    }
                    f.preedit_gen += 1;
                }
                self.sync_states(node);
                self.layout_content_changed(node);
                self.form_touch(node, now);
            }
            ImeEvent::Commit(s) => {
                if let Some(f) = self.fm_mut(node) {
                    f.buf.clear_preedit();
                    f.preedit_gen += 1;
                }
                if readonly {
                    self.form_touch(node, now);
                } else if !self.edit(node, now, false, |b, _| b.insert(s)) {
                    self.sync_states(node);
                    self.layout_content_changed(node);
                    self.form_touch(node, now);
                }
            }
            ImeEvent::Disabled => {
                if let Some(f) = self.fm_mut(node) {
                    f.buf.clear_preedit();
                    f.preedit_gen += 1;
                }
                self.sync_states(node);
                self.layout_content_changed(node);
                self.form_touch(node, now);
            }
        }
        true
    }

    // ---- pointer ----

    /// Primary pointer pressed on a control (`local` is in the control's local coordinates). Handles caret
    /// placement, double/triple click, range thumb grab, select popup, checkbox/radio toggling on click is done in
    /// `form_click`. Returns true when the control wants pointer capture (drag selection, range drag).
    pub(crate) fn form_pointer_down(
        &mut self,
        node: NodeId,
        local: Point,
        count: u8,
        mods: Modifiers,
        now: Instant,
    ) -> bool {
        let Some(kind) = self.ensure_form(node) else {
            return false;
        };
        if self.form_disabled(node) {
            return false;
        }
        match kind {
            ControlKind::TextInput | ControlKind::Textarea => {
                let Some(f) = self.field(node) else {
                    return false;
                };
                let off = self.hit_offset(&f, local);
                let shift = mods.shift;
                let mut anchor = off;
                self.edit(node, now, false, |b, _| {
                    anchor = b.anchor();
                    if count >= 3 {
                        b.select_paragraph_at(off);
                    } else if count == 2 {
                        b.select_word_at(off);
                    } else if shift {
                        let a = b.anchor();
                        b.set_selection(a, off);
                    } else {
                        b.set_selection(off, off);
                    }
                });
                let (lo, hi) = match self.fm(node).map(|f| f.buf.selection()) {
                    Some(sel) if count >= 2 => (sel.start, sel.end),
                    _ if shift => (anchor, anchor),
                    _ => (off, off),
                };
                if let Some(form) = self.fm_mut(node) {
                    form.drag = Some(Drag::Text { lo, hi });
                    form.epoch = now;
                }
                self.dirty.paint = true;
                true
            }
            ControlKind::Range => {
                let v = self.range_from_x(node, local.x);
                let moved = self.set_range(node, v);
                if moved {
                    self.emit_input(node);
                }
                if let Some(f) = self.fm_mut(node) {
                    f.drag = Some(Drag::Range { moved });
                }
                true
            }
            _ => false,
        }
    }

    /// Byte offset in the buffer nearest the local point.
    fn hit_offset(&self, f: &Field, local: Point) -> usize {
        if f.layout.lines.is_empty() {
            return 0;
        }
        f.map.layout_to_buf(f.layout.hit_test(local - f.origin))
    }

    /// Pointer moved while the control has capture.
    pub(crate) fn form_pointer_move(&mut self, node: NodeId, local: Point, now: Instant) {
        let drag = match self.fm(node).and_then(|f| f.drag.as_ref()) {
            Some(Drag::Text { lo, hi }) => Some((*lo, *hi)),
            Some(Drag::Range { .. }) => None,
            None => return,
        };
        let Some((lo, hi)) = drag else {
            let v = self.range_from_x(node, local.x);
            if self.set_range(node, v) {
                self.emit_input(node);
                if let Some(Drag::Range { moved }) = self.fm_mut(node).and_then(|f| f.drag.as_mut())
                {
                    *moved = true;
                }
            }
            return;
        };
        let Some(mut f) = self.field(node) else {
            return;
        };
        // Autoscroll while the pointer is outside the content box.
        let c = f.content;
        let over = |p: f32, lo: f32, hi: f32| {
            if p < lo {
                p - lo
            } else if p > hi {
                p - hi
            } else {
                0.0
            }
        };
        let dx = over(local.x, c.x, c.right()).clamp(-24.0, 24.0);
        let dy = over(local.y, c.y, c.bottom()).clamp(-24.0, 24.0);
        if dx != 0.0 && !f.wrap {
            let max = (f.layout.size.w + 1.0 - c.w).max(0.0);
            if let Some(form) = self.fm_mut(node) {
                form.scroll_x = (form.scroll_x + dx).clamp(0.0, max);
            }
        }
        if dy != 0.0 && f.multiline {
            let cur = self
                .dom
                .element(node)
                .map_or(Point::ZERO, |e| e.scroll.offset);
            self.scroll_to(node, Point::new(cur.x, (cur.y + dy).max(0.0)), false);
        }
        if dx != 0.0 || dy != 0.0 {
            match self.field(node) {
                Some(nf) => f = nf,
                None => return,
            }
        }
        let off = self.hit_offset(&f, local);
        self.edit(node, now, false, |b, _| {
            if off < lo {
                b.set_selection(hi, off);
            } else if off > hi {
                b.set_selection(lo, off);
            } else {
                b.set_selection(lo, hi);
            }
        });
    }

    /// Pointer released while the control had capture.
    pub(crate) fn form_pointer_up(&mut self, node: NodeId, local: Point, now: Instant) {
        let _ = now;
        match self.fm_mut(node).and_then(|f| f.drag.take()) {
            Some(Drag::Range { moved }) => {
                let v = self.range_from_x(node, local.x);
                let mut moved = moved;
                if self.set_range(node, v) {
                    self.emit_input(node);
                    moved = true;
                }
                if moved {
                    self.emit_change(node);
                }
            }
            Some(Drag::Text { .. }) | None => {}
        }
    }

    // ---- click: checkbox, radio, label, select ----

    /// A click (down+up on the same element) landed on `node` or inside it. Toggles checkboxes/radios (and
    /// their `<label>`), picks a select option when `node` is inside the popup, opens the popup.
    /// Returns true when consumed.
    pub(crate) fn form_click(&mut self, node: NodeId, now: Instant) -> bool {
        if let Some((popup, owner)) = self.popup_of(node) {
            let mut cur = Some(node);
            while let Some(c) = cur {
                if c == popup {
                    break;
                }
                if self.dom.parent(c) == Some(popup) && self.has_class(c, OPTION_CLASS) {
                    if let Some(idx) = self.dom.children(popup).iter().position(|&k| k == c) {
                        self.pick_option(owner, idx, now);
                    }
                    return true;
                }
                cur = self.dom.parent(c);
            }
            return true;
        }
        let mut cur = Some(node);
        while let Some(c) = cur {
            if self.dom.element(c).is_none() {
                cur = self.dom.parent(c);
                continue;
            }
            if let Some(kind) = self.control_kind(c)
                && kind != ControlKind::Progress
            {
                if self.form_disabled(c) {
                    return false;
                }
                return self.activate(c, kind, now);
            }
            if self.dom.tag(c) == Some("label") {
                let target = self.label_target(c);
                return match target {
                    Some(t) if !self.form_disabled(t) => match self.control_kind(t) {
                        Some(kind) => self.activate(t, kind, now),
                        None => false,
                    },
                    _ => false,
                };
            }
            cur = self.dom.parent(c);
        }
        false
    }

    /// Click behaviour of one control (reached directly or through its label).
    fn activate(&mut self, node: NodeId, kind: ControlKind, now: Instant) -> bool {
        let via_label = self.focused() != Some(node);
        match kind {
            ControlKind::Checkbox | ControlKind::Radio => {
                self.toggle_check(node);
                true
            }
            ControlKind::Select => {
                if via_label {
                    self.focus(Some(node));
                }
                if self.fm(node).is_some_and(|f| f.popup.is_some()) {
                    self.close_select(node);
                } else {
                    self.open_select(node, now);
                }
                true
            }
            ControlKind::TextInput | ControlKind::Textarea | ControlKind::Range => {
                if via_label {
                    self.focus(Some(node));
                    true
                } else {
                    false
                }
            }
            ControlKind::Progress => false,
        }
    }

    /// The control a `<label>` forwards to: its `for` target or its first descendant control.
    fn label_target(&self, label: NodeId) -> Option<NodeId> {
        if let Some(id) = self.dom.attr(label, "for").filter(|v| !v.is_empty()) {
            return self.dom.descendants(self.dom.root).into_iter().find(|&n| {
                self.dom
                    .element(n)
                    .is_some_and(|e| e.id.as_deref() == Some(id))
                    && self.control_kind(n).is_some()
            });
        }
        self.dom.descendants(label).into_iter().find(|&n| {
            self.control_kind(n)
                .is_some_and(|k| k != ControlKind::Progress)
        })
    }

    fn toggle_check(&mut self, node: NodeId) {
        let Some(kind) = self.ensure_form(node) else {
            return;
        };
        match kind {
            ControlKind::Checkbox => {
                let on = !self.fm(node).is_some_and(|f| f.checked);
                self.apply_checked(node, on);
                self.events.push(UiEvent::Change {
                    node,
                    value: if on { "on".into() } else { String::new() },
                });
            }
            ControlKind::Radio => {
                if self.fm(node).is_some_and(|f| f.checked) {
                    return;
                }
                self.apply_checked(node, true);
                let value = self.dom.attr(node, "value").unwrap_or("on").to_string();
                self.events.push(UiEvent::Change { node, value });
            }
            _ => {}
        }
    }

    /// Sets the checked state (state bit, radio group exclusion); true when it changed.
    fn apply_checked(&mut self, node: NodeId, on: bool) -> bool {
        let Some(kind) = self.ensure_form(node) else {
            return false;
        };
        if !matches!(kind, ControlKind::Checkbox | ControlKind::Radio) {
            return false;
        }
        let Some(f) = self.fm_mut(node) else {
            return false;
        };
        let changed = f.checked != on;
        f.checked = on;
        f.checked_dirty = true;
        if changed {
            self.sync_states(node);
            self.dirty.paint = true;
            self.a11y_mark_dirty();
            if on && kind == ControlKind::Radio {
                self.uncheck_group(node);
            }
        }
        changed
    }

    /// The other radios in `node`'s group: same non-empty `name` inside the nearest `<form>` (or the document).
    fn radio_group(&self, node: NodeId) -> Vec<NodeId> {
        let Some(name) = self.dom.attr(node, "name").filter(|n| !n.is_empty()) else {
            return Vec::new();
        };
        let scope = self
            .dom
            .ancestors(node)
            .find(|&a| self.dom.tag(a) == Some("form"))
            .unwrap_or(self.dom.root);
        self.dom
            .descendants(scope)
            .into_iter()
            .filter(|&n| {
                n != node
                    && self.control_kind(n) == Some(ControlKind::Radio)
                    && self.dom.attr(n, "name") == Some(name)
            })
            .collect()
    }

    fn uncheck_group(&mut self, node: NodeId) {
        for other in self.radio_group(node) {
            if self.ensure_form(other).is_some() && self.fm(other).is_some_and(|f| f.checked) {
                if let Some(f) = self.fm_mut(other) {
                    f.checked = false;
                }
                self.sync_states(other);
                self.dirty.paint = true;
            }
        }
    }

    // ---- select popup ----

    /// The select a popup node belongs to (`node` is the popup root).
    fn popup_owner(&self, node: NodeId) -> Option<NodeId> {
        let el = self.dom.element(node)?;
        if !el.classes.iter().any(|c| c == POPUP_CLASS) {
            return None;
        }
        let raw: u64 = el.attr("data-weft-owner")?.parse().ok()?;
        let id = NodeId::from(slotmap::KeyData::from_ffi(raw));
        self.dom.nodes.contains_key(id).then_some(id)
    }

    /// The popup root and select that `node` is inside.
    fn popup_of(&self, node: NodeId) -> Option<(NodeId, NodeId)> {
        let mut cur = Some(node);
        while let Some(c) = cur {
            if let Some(owner) = self.popup_owner(c) {
                return Some((c, owner));
            }
            cur = self.dom.parent(c);
        }
        None
    }

    fn open_select(&mut self, node: NodeId, now: Instant) {
        let _ = now;
        if self.ensure_form(node) != Some(ControlKind::Select)
            || self.fm(node).is_some_and(|f| f.popup.is_some())
        {
            return;
        }
        let opts = self.options(node);
        if opts.is_empty() {
            return;
        }
        let selected = self.selected_option(node);
        let rect = self.rect(node);
        let vp = self.cx.viewport;
        let full = opts.len() as f32 * ROW_H + 10.0;
        let below = vp.h - rect.bottom() - 12.0;
        let above = rect.y - 12.0;
        let (top, h) = if full <= below {
            (rect.bottom() + 4.0, full)
        } else if full <= above {
            (rect.y - 4.0 - full, full)
        } else if below >= above {
            (rect.bottom() + 4.0, below.max(40.0).min(full))
        } else {
            let h = above.max(40.0).min(full);
            (rect.y - 4.0 - h, h)
        };
        let (family, size) = match self.style_of(node) {
            Some(cs) => {
                let fam = cs
                    .font_family
                    .iter()
                    .map(|f| {
                        if matches!(
                            f.as_str(),
                            "system-ui"
                                | "sans-serif"
                                | "serif"
                                | "monospace"
                                | "ui-monospace"
                                | "cursive"
                                | "fantasy"
                        ) {
                            f.clone()
                        } else {
                            format!("\"{}\"", f.replace('"', ""))
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(",");
                (fam, cs.font_size)
            }
            None => ("system-ui".to_string(), 14.0),
        };
        let popup = self.create_element("div");
        self.set_attr(popup, "class", POPUP_CLASS);
        self.set_attr(popup, "tabindex", "-1");
        self.set_attr(popup, "role", "listbox");
        self.set_attr(popup, "data-weft-owner", &node.data().as_ffi().to_string());
        let css = format!(
            "position:fixed;z-index:2147483000;left:{:.1}px;top:{:.1}px;min-width:{:.1}px;height:{:.1}px;box-sizing:border-box;\
             padding:4px;background-color:#26262b;color:#ececee;border:1px solid rgba(255,255,255,0.14);border-radius:8px;\
             box-shadow:0 10px 30px rgba(0,0,0,0.5);overflow-y:auto;font-family:{family};font-size:{size}px;outline:none",
            rect.x.max(4.0),
            top,
            rect.w,
            h
        );
        self.set_style(popup, &css);
        let mut highlight = 0;
        for (i, &o) in opts.iter().enumerate() {
            let is_sel = Some(o) == selected;
            if is_sel {
                highlight = i;
            }
            let row = self.create_element("div");
            let class = if is_sel {
                format!("{OPTION_CLASS} selected highlighted")
            } else {
                OPTION_CLASS.to_string()
            };
            self.set_attr(row, "class", &class);
            self.set_attr(row, "role", "option");
            self.set_style(row, &row_css(is_sel, is_sel, self.option_disabled(o)));
            let label = self.form_option_label(o);
            let t = self.create_text(&label);
            self.append_child(row, t);
            self.append_child(popup, row);
        }
        let body = self.dom.body;
        self.append_child(body, popup);
        if let Some(f) = self.fm_mut(node) {
            f.popup = Some(popup);
            f.highlight = highlight;
        }
        self.dirty.paint = true;
    }

    fn close_select(&mut self, node: NodeId) {
        let popup = self.fm_mut(node).and_then(|f| f.popup.take());
        if let Some(p) = popup {
            self.remove(p);
            self.dirty.paint = true;
        }
    }

    /// Moves the highlight of the open popup to `idx`.
    fn form_set_highlight(&mut self, node: NodeId, idx: usize) {
        let Some((popup, old)) = self
            .fm(node)
            .and_then(|f| f.popup.map(|p| (p, f.highlight)))
        else {
            return;
        };
        let rows: Vec<NodeId> = self.dom.children(popup).to_vec();
        let opts = self.options(node);
        let selected = self.selected_option(node);
        for (i, on) in [(old, false), (idx, true)] {
            let (Some(&row), Some(&opt)) = (rows.get(i), opts.get(i)) else {
                continue;
            };
            let is_sel = Some(opt) == selected;
            let class = match (is_sel, on) {
                (true, true) => format!("{OPTION_CLASS} selected highlighted"),
                (true, false) => format!("{OPTION_CLASS} selected"),
                (false, true) => format!("{OPTION_CLASS} highlighted"),
                (false, false) => OPTION_CLASS.to_string(),
            };
            self.set_attr(row, "class", &class);
            self.set_style(row, &row_css(is_sel, on, self.option_disabled(opt)));
        }
        if let Some(f) = self.fm_mut(node) {
            f.highlight = idx;
        }
        if let Some(&row) = rows.get(idx) {
            self.scroll_into_view(row, false);
        }
    }

    /// Chooses option `idx`, closes the popup and emits `Change` when the value changed.
    fn pick_option(&mut self, node: NodeId, idx: usize, now: Instant) {
        let _ = now;
        let Some(&opt) = self.options(node).get(idx) else {
            return;
        };
        if self.option_disabled(opt) {
            return;
        }
        self.close_select(node);
        self.select_option(node, opt);
        if self.focused() != Some(node) {
            self.focus(Some(node));
        }
    }

    /// Selects `opt`; emits `Change` when it differs from the current selection.
    fn select_option(&mut self, node: NodeId, opt: NodeId) {
        let changed = self.selected_option(node) != Some(opt);
        if let Some(f) = self.fm_mut(node) {
            f.sel_option = Some(opt);
        }
        if changed {
            self.layout_content_changed(node);
            self.dirty.paint = true;
            self.a11y_mark_dirty();
            let value = self.option_value(opt);
            self.events.push(UiEvent::Change { node, value });
        }
    }

    /// Next enabled option index from `from` in direction `dir` (-1/+1), staying put at the ends.
    fn next_enabled(&self, opts: &[NodeId], from: usize, dir: i32) -> usize {
        let mut i = from as i32 + dir;
        while i >= 0 && (i as usize) < opts.len() {
            if !self.option_disabled(opts[i as usize]) {
                return i as usize;
            }
            i += dir;
        }
        from
    }

    fn select_key(
        &mut self,
        node: NodeId,
        key: &Key,
        mods: Modifiers,
        text: Option<&str>,
        now: Instant,
    ) -> bool {
        if self.ensure_form(node) != Some(ControlKind::Select) || self.form_disabled(node) {
            return false;
        }
        let opts = self.options(node);
        let open = self.fm(node).is_some_and(|f| f.popup.is_some());
        let cur_sel = self
            .selected_option(node)
            .and_then(|s| opts.iter().position(|&o| o == s))
            .unwrap_or(0);
        let cur = if open {
            self.fm(node).map_or(0, |f| f.highlight)
        } else {
            cur_sel
        };
        let target = match key {
            Key::ArrowDown | Key::ArrowRight if !(!open && mods.alt) => {
                Some(self.next_enabled(&opts, cur, 1))
            }
            Key::ArrowUp | Key::ArrowLeft => Some(self.next_enabled(&opts, cur, -1)),
            Key::Home | Key::PageUp => Some(
                opts.iter()
                    .position(|&o| !self.option_disabled(o))
                    .unwrap_or(cur),
            ),
            Key::End | Key::PageDown => Some(
                opts.iter()
                    .rposition(|&o| !self.option_disabled(o))
                    .unwrap_or(cur),
            ),
            _ => None,
        };
        let is_open_key =
            matches!(key, Key::Enter | Key::Space) || (matches!(key, Key::ArrowDown) && mods.alt);
        if let Some(t) = target {
            if open {
                self.form_set_highlight(node, t);
            } else if let Some(&o) = opts.get(t) {
                self.select_option(node, o);
            }
            return true;
        }
        if is_open_key {
            if open {
                let idx = self.fm(node).map_or(0, |f| f.highlight);
                self.pick_option(node, idx, now);
            } else {
                self.open_select(node, now);
            }
            return true;
        }
        match key {
            Key::Escape => {
                if open {
                    self.close_select(node);
                }
                open
            }
            Key::Tab => {
                if open {
                    self.close_select(node);
                }
                false
            }
            _ => {
                // Type-ahead: the next option whose label starts with the typed character.
                let Some(ch) = typed_text(key, text, mods)
                    .and_then(|t| t.chars().next())
                    .filter(|c| !c.is_whitespace())
                else {
                    return false;
                };
                let lower = ch.to_lowercase().next().unwrap_or(ch);
                let n = opts.len();
                let found = (1..=n).map(|d| (cur + d) % n.max(1)).find(|&i| {
                    !self.option_disabled(opts[i])
                        && self
                            .form_option_label(opts[i])
                            .chars()
                            .next()
                            .and_then(|c| c.to_lowercase().next())
                            == Some(lower)
                });
                if let Some(i) = found {
                    if open {
                        self.form_set_highlight(node, i);
                    } else {
                        self.select_option(node, opts[i]);
                    }
                }
                true
            }
        }
    }

    // ---- touch ----

    /// A text field's text or caret changed visually: sets `dirty.paint`, keeps the caret visible (scroll),
    /// resets the blink, updates the IME rect request. Used internally and by `set_value`.
    pub(crate) fn form_touch(&mut self, node: NodeId, now: Instant) {
        self.dirty.paint = true;
        let Some(f) = self.fm_mut(node) else { return };
        f.epoch = now;
        f.follow = true;
        if !matches!(f.kind, ControlKind::TextInput | ControlKind::Textarea) {
            return;
        }
        self.apply_follow(node);
        if self.focused() == Some(node)
            && let Some(f) = self.field(node)
        {
            let caret = self.caret_in_layout(node, &f).translate(f.origin);
            self.push_ime_rect(node, caret, false);
        }
    }

    // ---- public API owned by this module ----

    /// `<input>`/`<textarea>` text; `<select>` value; range value; checkbox "on"/"".
    pub fn value(&self, node: NodeId) -> String {
        let Some(kind) = self.control_kind(node) else {
            return String::new();
        };
        match kind {
            ControlKind::TextInput => match self.fm(node) {
                Some(f) => f.buf.text().to_string(),
                None => self.dom.attr(node, "value").unwrap_or("").to_string(),
            },
            ControlKind::Textarea => match self.fm(node) {
                Some(f) if f.dirty => f.buf.text().to_string(),
                _ => self.text_content(node),
            },
            ControlKind::Checkbox => {
                if self.checked(node) {
                    "on".to_string()
                } else {
                    String::new()
                }
            }
            ControlKind::Radio => {
                if self.checked(node) {
                    self.dom.attr(node, "value").unwrap_or("on").to_string()
                } else {
                    String::new()
                }
            }
            ControlKind::Range => fmt_num(self.range_value(node)),
            ControlKind::Select => self
                .selected_option(node)
                .map(|o| self.option_value(o))
                .unwrap_or_default(),
            ControlKind::Progress => self.dom.attr(node, "value").unwrap_or("").to_string(),
        }
    }

    pub fn set_value(&mut self, node: NodeId, value: &str) {
        let Some(kind) = self.ensure_form(node) else {
            return;
        };
        match kind {
            ControlKind::TextInput | ControlKind::Textarea => {
                if let Some(f) = self.fm_mut(node) {
                    f.buf.set_text(value);
                    f.dirty = true;
                    f.edited = false;
                    f.committed = f.buf.text().to_string();
                    f.preedit_gen += 1;
                }
                self.sync_states(node);
                self.layout_content_changed(node);
                self.a11y_mark_dirty();
                let now = self.now;
                self.form_touch(node, now);
            }
            ControlKind::Range => {
                let v = value.trim().parse::<f64>().unwrap_or(0.0);
                self.set_range(node, if v.is_finite() { v } else { 0.0 });
            }
            ControlKind::Select => {
                if let Some(o) = self
                    .options(node)
                    .into_iter()
                    .find(|&o| self.option_value(o) == value)
                {
                    if let Some(f) = self.fm_mut(node) {
                        f.sel_option = Some(o);
                    }
                    self.layout_content_changed(node);
                    self.dirty.paint = true;
                    self.a11y_mark_dirty();
                }
            }
            ControlKind::Checkbox | ControlKind::Radio | ControlKind::Progress => {}
        }
    }

    pub fn checked(&self, node: NodeId) -> bool {
        match self.control_kind(node) {
            Some(ControlKind::Checkbox | ControlKind::Radio) => match self.fm(node) {
                Some(f) => f.checked,
                None => self.dom.attr(node, "checked").is_some(),
            },
            _ => false,
        }
    }

    pub fn set_checked(&mut self, node: NodeId, on: bool) {
        self.apply_checked(node, on);
    }

    /// Text selection of an input, in bytes.
    pub fn selection(&self, node: NodeId) -> Option<Range<usize>> {
        if !matches!(
            self.control_kind(node)?,
            ControlKind::TextInput | ControlKind::Textarea
        ) {
            return None;
        }
        match self.fm(node) {
            Some(f) => Some(f.buf.selection()),
            None => {
                let n = self.value(node).len();
                Some(n..n)
            }
        }
    }

    pub fn set_selection(&mut self, node: NodeId, anchor: usize, head: usize) {
        if !matches!(
            self.ensure_form(node),
            Some(ControlKind::TextInput | ControlKind::Textarea)
        ) {
            return;
        }
        let now = self.now;
        self.edit(node, now, false, |b, _| b.set_selection(anchor, head));
    }
}
