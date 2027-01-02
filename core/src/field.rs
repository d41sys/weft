//! Text fields: `text_field(key)` for one line and `text_area(key)` for many.
//!
//! The app owns the text. A field is given its text with `value` and told of every change with
//! `on_change`, and the view runs again with the new text, so what a field shows is always what
//! the state says. What the app does not own lives on the kept node: the caret and the
//! selection, the undo history, how far the text is scrolled, a composition in progress and
//! the blink of the caret. When the view sets a text that differs from the node's, the node
//! takes it: the caret stays on what did not change, and the history stays when only what was
//! just typed was changed (see `EditBuffer::adopt`).
//!
//! Inside, a field is made of a box (the field, with the padding, fill and border the view
//! gives it), a viewport in it that scrolls (sideways for one line, up and down for an area)
//! and the text in the viewport. The runtime makes the last two; the tree dump shows one node,
//! the textbox. The editing itself (keys, pointer, clipboard, composition) is in
//! `runtime/editing.rs`; the caret, the selection and the composition are drawn by `paint`.

use std::borrow::Cow;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

use unicode_segmentation::UnicodeSegmentation;
use weft_base::{Color, Point};
use weft_edit::{
    EditBuffer, LineNav, Mark, Motion, Unit, grapheme_after, grapheme_before, grapheme_start,
};
use weft_platform::ClipboardItem;
use weft_text::TextLayout;

use crate::act::Act;
use crate::el::{Align, Cursor, El, Handler, Key, KeyEvent, Mods, Role, col, row, text};
use crate::scroll::ScrollProps;
use crate::spell::SpellState;

/// Room left of and right of the text inside a field's viewport, in px, so that a caret at
/// either end of a line is not cut by the viewport's edge. What is drawn under a field's text
/// to line up with it (an editor's highlighted rows) is set in by as much.
pub const FIELD_TEXT_INSET: f32 = 2.0;

/// The width of the caret, in px.
pub(crate) const CARET_WIDTH: f32 = 1.5;

/// Seconds the caret is shown, and then hidden, while it blinks. Every edit and every move
/// of the caret shows it again, so it is solid while someone types.
pub(crate) const BLINK_HALF: f32 = 0.53;

/// What `on_change` runs: the state, the window and the text the field has now.
pub(crate) type ChangeHandler = Rc<dyn Fn(&mut crate::el::AnyState, &mut Act, &str)>;

/// What `on_paste` runs: the state, the window and what was pasted that is not text.
pub(crate) type PasteHandler = Rc<dyn Fn(&mut crate::el::AnyState, &mut Act, ClipboardItem)>;

/// What `on_marks` runs: the state, the window and the marks the text has now.
pub(crate) type MarksHandler = Rc<dyn Fn(&mut crate::el::AnyState, &mut Act, &[Mark])>;

/// What `on_mark_press` and `on_mark_context` run: the state, the window, the mark and the
/// point of the window the pointer is at.
pub(crate) type MarkHandler = Rc<dyn Fn(&mut crate::el::AnyState, &mut Act, &Mark, Point)>;

/// What `on_copy` runs: the state, the window and the text about to be copied; the text it
/// answers with is copied instead.
pub(crate) type CopyHandler =
    Rc<dyn Fn(&mut crate::el::AnyState, &mut Act, &str) -> Option<String>>;

/// What `on_paste_text` runs: the text about to be pasted, and the text to paste instead.
pub(crate) type PasteTextHandler = Rc<dyn Fn(&mut crate::el::AnyState, &str) -> String>;

/// What `on_mouse_down` and `on_mouse_up` run: the state, the window and what the pointer did.
pub(crate) type MouseHandler = Rc<dyn Fn(&mut crate::el::AnyState, &mut Act, FieldMouse)>;

/// What `on_history` runs: the state, the window and whether undo and redo have a step now.
pub(crate) type HistoryHandler = Rc<dyn Fn(&mut crate::el::AnyState, &mut Act, History)>;

/// A press or release of the primary button in a text field.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldMouse {
    /// Where the pointer is, in the window.
    pub at: Point,
    /// The byte of the text nearest it.
    pub offset: usize,
    /// How many presses in a row this is (1 for a release after one).
    pub clicks: u8,
    /// The modifier keys held during the pointer event.
    pub mods: Mods,
    /// The mark the pointer is over, if any.
    pub mark: Option<Mark>,
}

/// Whether undo and redo of a field have something to go back or forward to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct History {
    /// Whether there is an edit to undo.
    pub can_undo: bool,
    /// Whether there is an undone edit to redo.
    pub can_redo: bool,
}

/// Which part of a field an element is, for the elements the runtime makes for it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Part {
    #[default]
    None,
    /// The box that clips and scrolls the text.
    Viewport,
    /// The text of the field, with a composition in it.
    Text,
    /// The placeholder, shown in the place of the text while there is none.
    Placeholder,
    /// The handle in a corner of an area that is dragged to change its height.
    Grip,
}

/// What `on_select` runs: the state, the window and where the caret and the selection are now.
pub(crate) type SelectHandler = Rc<dyn Fn(&mut crate::el::AnyState, &mut Act, FieldSelection)>;

/// What `on_resize` runs: the state, the window and the height the area was dragged to.
pub(crate) type ResizeHandler = Rc<dyn Fn(&mut crate::el::AnyState, &mut Act, f32)>;

/// The side of the handle of a resizable area, in px.
pub(crate) const GRIP: f32 = 14.0;

/// Where the caret and the selection of a text field are, as byte offsets of its text (the
/// text the app gave it with `value`, as changed since): what `El::on_select` is told and
/// `Cx::selection` answers. The selection is between `anchor` and `head`; the caret is at
/// `head`, which is before `anchor` when the selection was made backwards.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FieldSelection {
    /// Byte offset where the selection began.
    pub anchor: usize,
    /// Byte offset of the active caret end of the selection.
    pub head: usize,
}

impl FieldSelection {
    /// Where the caret is.
    pub fn caret(&self) -> usize {
        self.head
    }

    /// The first byte selected, or the caret's when nothing is.
    pub fn start(&self) -> usize {
        self.anchor.min(self.head)
    }

    /// The byte after the last one selected, or the caret's when nothing is.
    pub fn end(&self) -> usize {
        self.anchor.max(self.head)
    }

    /// Nothing is selected: there is a caret only.
    pub fn is_empty(&self) -> bool {
        self.anchor == self.head
    }

    /// The bytes selected.
    pub fn range(&self) -> Range<usize> {
        self.start()..self.end()
    }
}

/// What an input method is composing in a text field: text that is not in the field's text yet
/// (`on_change` has not heard of it), shown in the place of the bytes `over` of that text (an
/// empty range where it goes in at the caret). What `Cx::composing` answers.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FieldComposition {
    /// The bytes of the field's text the composition is shown in the place of.
    pub over: Range<usize>,
    /// The text being composed.
    pub text: String,
}

/// What the app says about a field.
pub(crate) struct FieldProps {
    pub multiline: bool,
    /// The text, when the app owns it (it always should).
    pub value: Option<String>,
    pub placeholder: Option<String>,
    pub read_only: bool,
    pub max_len: Option<usize>,
    pub on_change: Option<ChangeHandler>,
    pub on_submit: Option<Handler>,
    pub on_paste: Option<PasteHandler>,
    pub min_rows: u32,
    pub max_rows: Option<u32>,
    pub submit_on_enter: bool,
    pub select_all_on_focus: bool,
    /// Whether the text is checked for spelling; `None` is the default: on in an area, off in a
    /// field of one line.
    pub spellcheck: Option<bool>,
    /// The language the text is checked in; empty lets the checker choose.
    pub spell_lang: String,
    /// Whether the text is drawn as dots and kept from the clipboard and assistive tools.
    pub masked: bool,
    /// True once `masked(true)` was ever set on these props, so `Drop` zeroizes `value`.
    pub(crate) ever_masked: bool,
    /// Told when the caret or the selection moves.
    pub on_select: Option<SelectHandler>,
    /// For an area: the least and most height it is dragged to, in px (see `resizable`).
    pub resize: Option<(f32, f32)>,
    pub on_resize: Option<ResizeHandler>,
    /// The marks of the text, as the app says them; `None` leaves the field's own.
    pub marks: Option<Vec<Mark>>,
    pub on_marks: Option<MarksHandler>,
    pub on_mark_press: Option<MarkHandler>,
    pub on_mark_context: Option<MarkHandler>,
    pub on_copy: Option<CopyHandler>,
    pub on_paste_text: Option<PasteTextHandler>,
    pub on_mouse_down: Option<MouseHandler>,
    pub on_mouse_up: Option<MouseHandler>,
    pub on_history: Option<HistoryHandler>,
    pub on_blur: Option<Handler>,
    /// The box is drawn by whatever holds the field: no ring of its own.
    pub plain: bool,
    /// The colour of the caret; the theme's strongest text when not set.
    pub caret: Option<Color>,
}

impl Drop for FieldProps {
    fn drop(&mut self) {
        if (self.masked || self.ever_masked)
            && let Some(val) = &mut self.value
        {
            use zeroize::Zeroize;
            let cap = val.capacity();
            val.clear();
            while val.len() < cap {
                val.push('\0');
            }
            val.zeroize();
        }
    }
}

impl FieldProps {
    /// Whether the text is checked: it was asked for (or is an area), and it can be changed.
    pub(crate) fn checks_spelling(&self, disabled: bool) -> bool {
        self.spellcheck.unwrap_or(self.multiline) && !self.masked && !self.read_only && !disabled
    }

    /// Whether two fields are placed alike.
    pub(crate) fn layout_eq(&self, o: &FieldProps) -> bool {
        self.multiline == o.multiline
            && self.min_rows == o.min_rows
            && self.max_rows == o.max_rows
            && self.resize == o.resize
    }
}

#[track_caller]
fn make<S>(key: Key, multiline: bool) -> El<S> {
    // A field of one line keeps its text level with the middle however tall it is made.
    let mut e = row::<S>().key(key);
    if !multiline {
        e = e.align(Align::Center);
    }
    let p = &mut e.raw.props;
    p.role = Some(Role::Textbox);
    p.focusable = true;
    p.cursor = Some(Cursor::Text);
    p.field = Some(Box::new(FieldProps {
        multiline,
        value: None,
        placeholder: None,
        read_only: false,
        max_len: None,
        on_change: None,
        on_submit: None,
        on_paste: None,
        min_rows: if multiline { 2 } else { 1 },
        max_rows: None,
        submit_on_enter: false,
        select_all_on_focus: false,
        spellcheck: None,
        spell_lang: String::new(),
        masked: false,
        ever_masked: false,
        on_select: None,
        resize: None,
        on_resize: None,
        marks: None,
        on_marks: None,
        on_mark_press: None,
        on_mark_context: None,
        on_copy: None,
        on_paste_text: None,
        on_mouse_down: None,
        on_mouse_up: None,
        on_history: None,
        on_blur: None,
        plain: false,
        caret: None,
    }));
    e
}

/// A field of one line. Give it a width (`w`, `w_full`, `grow`), a look (`pad_xy`, `fill`,
/// `border`, `radius`), the text it shows (`value`) and what to do when the text changes
/// (`on_change`):
///
/// ```no_run
/// use weft_core::{El, text_field};
///
/// struct Form {
///     name: String,
/// }
///
/// fn name_field(s: &Form) -> El<Form> {
///     text_field("name")
///         .w(240.0)
///         .pad_xy(8.0, 6.0)
///         .value(&s.name)
///         .placeholder("Your name")
///         .on_change(|s: &mut Form, _, text| s.name = text.to_string())
/// }
/// ```
///
/// Pasted newlines become spaces. Enter runs `on_submit`.
#[track_caller]
pub fn text_field<S>(key: impl Into<Key>) -> El<S> {
    make(key.into(), false)
}

/// A field of many lines: the lines wrap to its width, Enter starts a new one and Cmd+Enter runs
/// `on_submit` (`submit_on_enter` swaps them: Enter submits and Shift+Enter starts a line). It
/// is `min_rows` tall (2 by default) and grows with its text up to `max_rows` (no limit by
/// default), then scrolls; a height of its own (`h`) fixes it instead.
#[track_caller]
pub fn text_area<S>(key: impl Into<Key>) -> El<S> {
    make(key.into(), true)
}

impl<S> El<S> {
    #[track_caller]
    fn field_props(&mut self, what: &str) -> &mut FieldProps {
        let p = self.p();
        if p.field.is_none() {
            panic!("`{what}` is for the elements made by `text_field` and `text_area`");
        }
        p.field.as_deref_mut().expect("checked above")
    }

    /// The text of the field. The app owns it: set it from the state on every view, and
    /// change the state in `on_change`. A text that differs from what the field holds
    /// replaces it (the caret stays on what did not change).
    #[track_caller]
    pub fn value(mut self, value: &str) -> Self {
        self.field_props("value").value = Some(value.to_string());
        self
    }

    /// Shown, in the muted colour, while the field has no text.
    #[track_caller]
    pub fn placeholder(mut self, text: &str) -> Self {
        self.field_props("placeholder").placeholder = Some(text.to_string());
        self
    }

    /// A field that can be focused, selected in and copied from, but not changed.
    #[track_caller]
    pub fn read_only(mut self, on: bool) -> Self {
        self.field_props("read_only").read_only = on;
        self
    }

    /// The most graphemes the text may have: what a person types or pastes is cut to fit.
    #[track_caller]
    pub fn max_len(mut self, graphemes: usize) -> Self {
        self.field_props("max_len").max_len = Some(graphemes);
        self
    }

    /// For an area: whether Enter submits and Shift+Enter starts a new line, instead of the
    /// other way round. Cmd+Enter submits either way.
    #[track_caller]
    pub fn submit_on_enter(mut self, on: bool) -> Self {
        self.field_props("submit_on_enter").submit_on_enter = on;
        self
    }

    /// For an area: the fewest lines it is tall, whatever its text.
    #[track_caller]
    pub fn min_rows(mut self, rows: u32) -> Self {
        self.field_props("min_rows").min_rows = rows.max(1);
        self
    }

    /// For an area: the most lines it grows to; a text of more lines scrolls.
    #[track_caller]
    pub fn max_rows(mut self, rows: u32) -> Self {
        self.field_props("max_rows").max_rows = Some(rows.max(1));
        self
    }

    /// Whether the text is checked for spelling, once typing has paused: the words that are
    /// wrong get a dotted wavy line (the theme's `misspelled`). On by default in an area, off in
    /// a field of one line. A field that cannot be changed is not checked. Needs a checker in
    /// the runtime (a window has the system's; see `Runtime::use_speller`).
    #[track_caller]
    pub fn spellcheck(mut self, on: bool) -> Self {
        self.field_props("spellcheck").spellcheck = Some(on);
        self
    }

    /// The language the text is checked in, as a tag (`"en"`, `"vi"`); the checker chooses
    /// without one.
    #[track_caller]
    pub fn spell_lang(mut self, lang: &str) -> Self {
        self.field_props("spell_lang").spell_lang = lang.to_string();
        self
    }

    /// Draws a dot for each character of a field of one line, for a secret: a password or a
    /// key. The text is never drawn, never copied (Cmd+C and Cmd+X do nothing, a double click
    /// selects all of it, the word keys go to its ends), never checked for spelling, and it is
    /// not the value assistive tools read: the field is a password field to them
    /// (`Role::Password`, and the tree says `masked` and its `length`, not its text). The
    /// system's input methods are off in it, as in the system's own secure fields. Typing and
    /// pasting go in as they do into any field. Turn it off, with the text of the field the
    /// app already holds, for a button that shows the secret:
    ///
    /// ```no_run
    /// use weft_core::{El, text_field};
    ///
    /// struct Login {
    ///     secret: String,
    ///     shown: bool,
    /// }
    ///
    /// fn secret_field(s: &Login) -> El<Login> {
    ///     text_field("secret")
    ///         .w(240.0)
    ///         .pad_xy(8.0, 6.0)
    ///         .value(&s.secret)
    ///         .masked(!s.shown)
    ///         .on_change(|s: &mut Login, _, text| s.secret = text.to_string())
    /// }
    /// ```
    ///
    /// For `text_field` only: a secret has one line.
    #[track_caller]
    pub fn masked(mut self, on: bool) -> Self {
        let f = self.field_props("masked");
        assert!(
            !f.multiline,
            "`masked` is for `text_field`: a secret has one line"
        );
        f.masked = on;
        if on {
            f.ever_masked = true;
        }
        self.p().role = Some(if on { Role::Password } else { Role::Textbox });
        self
    }

    /// For an area: a handle in its bottom right corner that is dragged to change its height,
    /// between `min` and `max` px (the box's height, padding and border included). The height
    /// a person gives it stays on the area, as its scroll offset does, whatever `h` says; before
    /// the first drag it is as tall as its rows (`min_rows`, `max_rows`) make it.
    #[track_caller]
    pub fn resizable(mut self, min: f32, max: f32) -> Self {
        let f = self.field_props("resizable");
        assert!(f.multiline, "`resizable` is for `text_area`");
        if min.is_finite() && max.is_finite() {
            let a = min.max(0.0);
            let b = max.max(0.0);
            f.resize = Some((a.min(b), a.max(b)));
        } else {
            f.resize = None;
        }
        self
    }

    /// The marks of the text, in bytes of what `value` says: a mention, an attached file, a link
    /// (see [`Mark`]). Each is one unit in the field: the caret goes over it, Backspace and
    /// Delete take all of it, a selection that touches it holds all of it, a copy gives its
    /// payload, and undo brings it back. Set from the state on every view along with `value`;
    /// `on_marks` tells the state what they are after a change. A field that never says is left
    /// with the marks it has (`Act::insert_mark` puts one in).
    #[track_caller]
    pub fn marks(mut self, marks: &[Mark]) -> Self {
        self.field_props("marks").marks = Some(marks.to_vec());
        self
    }

    /// An element at the end of a text's last line, or at the end of a field's box.
    ///
    /// On a text or a `rich` paragraph it sits on the last line when it fits there, with the
    /// element's margin around it, and else on a line of its own below, at the end: a message's
    /// time. Both are in the one layout pass the paragraph's size comes from, whatever width it
    /// gets, and a paragraph cut by `max_lines` leaves it room on the line it is cut at. It is
    /// a child of the paragraph for pointer, focus and the tree; selecting and copying the
    /// paragraph leave it out.
    ///
    /// On a field it takes the room it needs at the end of the box, which the text wraps
    /// around: a send button. It stays at the bottom of an area and in the middle of a field.
    #[track_caller]
    pub fn trailing(mut self, el: El<S>) -> Self {
        if self.raw.props.text.is_some() {
            if self.raw.props.trailing {
                self.raw.children.pop();
            }
            self.raw.props.trailing = true;
            self.raw.children.push(el.into_raw());
            return self;
        }
        self.field_props("trailing");
        self.raw.children.push(el.align_self(Align::End).into_raw());
        self
    }

    /// The element at the end of a text's last line ([`El::trailing`]) comes right after its
    /// last letter, instead of standing at the end of the box: the kept end of a name that is
    /// cut in its middle.
    #[track_caller]
    pub fn trailing_close(mut self) -> Self {
        self.raw.props.trailing_close = true;
        self
    }

    /// The field draws no box of its own, no focus ring: whatever holds it draws the box, and
    /// can show the focus with `Cx::focus_within`. Give it no padding, fill or border.
    #[track_caller]
    pub fn plain(mut self) -> Self {
        self.field_props("plain").plain = true;
        self
    }

    /// The colour of the caret (the theme's strongest text unless set). A field that draws
    /// its own caret over the text, one that glides from place to place, makes this one clear.
    #[track_caller]
    pub fn caret_color(mut self, color: Color) -> Self {
        self.field_props("caret_color").caret = Some(color);
        self
    }

    /// Everything in the field is selected when it gets the focus (by Tab, by `focus`, and by
    /// a press that was not on it before).
    #[track_caller]
    pub fn select_all_on_focus(mut self, on: bool) -> Self {
        self.field_props("select_all_on_focus").select_all_on_focus = on;
        self
    }
}

impl<S: 'static> El<S> {
    /// Runs after every change of the text a person makes (typing, deleting, pasting, cutting,
    /// undo, redo, a composition that is committed), with the new text. Not for a text the
    /// view sets, and not while a composition is in progress.
    #[track_caller]
    pub fn on_change(mut self, handler: impl Fn(&mut S, &mut Act, &str) + 'static) -> Self {
        self.field_props("on_change").on_change = Some(Rc::new(move |s, a, txt| {
            handler(crate::el::downcast_mut::<S>(s), a, txt)
        }));
        self
    }

    /// Runs when a picture or files are pasted into the field, with what was pasted
    /// (`ClipboardItem`: its `image`, its `files`). Without it such a paste does nothing. A paste
    /// that has text is that text; HTML or RTF alone is turned into plain text; a paste over
    /// 20 MB is refused.
    #[track_caller]
    pub fn on_paste(mut self, handler: impl Fn(&mut S, &mut Act, ClipboardItem) + 'static) -> Self {
        self.field_props("on_paste").on_paste = Some(Rc::new(move |s, a, item| {
            handler(crate::el::downcast_mut::<S>(s), a, item)
        }));
        self
    }

    /// Runs on Enter in a field, and on Cmd+Enter in an area (Enter when it `submit_on_enter`).
    #[track_caller]
    pub fn on_submit(mut self, handler: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.field_props("on_submit").on_submit = Some(Rc::new(move |s, a| {
            handler(crate::el::downcast_mut::<S>(s), a)
        }));
        self
    }

    /// Runs when the caret or the selection of the field moves, from a key, the pointer, an
    /// edit, an input method or an assistive tool, with where they are now
    /// ([`FieldSelection`], byte offsets of the text). Not for a text the view sets, which may
    /// move them too (`Cx::selection` and `Runtime::selection_of` read them whenever). It runs
    /// once the layout is up to date, so a burst of moves in one input is told as its end.
    #[track_caller]
    pub fn on_select(
        mut self,
        handler: impl Fn(&mut S, &mut Act, FieldSelection) + 'static,
    ) -> Self {
        self.field_props("on_select").on_select = Some(Rc::new(move |s, a, sel| {
            handler(crate::el::downcast_mut::<S>(s), a, sel)
        }));
        self
    }

    /// For a `resizable` area: runs while the handle is dragged, with the height the area has
    /// now, in px.
    #[track_caller]
    pub fn on_resize(mut self, handler: impl Fn(&mut S, &mut Act, f32) + 'static) -> Self {
        self.field_props("on_resize").on_resize = Some(Rc::new(move |s, a, h| {
            handler(crate::el::downcast_mut::<S>(s), a, h)
        }));
        self
    }

    /// Runs after every change of the text, right after `on_change`, with the marks the text
    /// has now (in bytes of that text).
    #[track_caller]
    pub fn on_marks(mut self, handler: impl Fn(&mut S, &mut Act, &[Mark]) + 'static) -> Self {
        self.field_props("on_marks").on_marks = Some(Rc::new(move |s, a, m| {
            handler(crate::el::downcast_mut::<S>(s), a, m)
        }));
        self
    }

    /// Runs when the primary button goes down on a mark, with the mark and the point. The caret
    /// goes beside it as for any press. A mark of kind `"link"` (see [`Mark::link`]) also runs the
    /// element's `on_link` with its payload, so a link opens with no other handler.
    #[track_caller]
    pub fn on_mark_press(
        mut self,
        handler: impl Fn(&mut S, &mut Act, &Mark, Point) + 'static,
    ) -> Self {
        self.field_props("on_mark_press").on_mark_press = Some(Rc::new(move |s, a, m, pt| {
            handler(crate::el::downcast_mut::<S>(s), a, m, pt)
        }));
        self
    }

    /// Runs on a secondary press (or the Menu key with the caret beside it, which is not a
    /// press and gives the point of the mark's start) on a mark, in the place of the field's
    /// menu, with the mark and the point.
    #[track_caller]
    pub fn on_mark_context(
        mut self,
        handler: impl Fn(&mut S, &mut Act, &Mark, Point) + 'static,
    ) -> Self {
        self.field_props("on_mark_context").on_mark_context = Some(Rc::new(move |s, a, m, pt| {
            handler(crate::el::downcast_mut::<S>(s), a, m, pt)
        }));
        self
    }

    /// Runs when Copy or Cut takes text from the field, with the text (marks as their payload);
    /// what it answers is put on the clipboard instead, and `None` leaves the text as it is.
    #[track_caller]
    pub fn on_copy(
        mut self,
        handler: impl Fn(&mut S, &mut Act, &str) -> Option<String> + 'static,
    ) -> Self {
        self.field_props("on_copy").on_copy = Some(Rc::new(move |s, a, txt| {
            handler(crate::el::downcast_mut::<S>(s), a, txt)
        }));
        self
    }

    /// Runs on text about to be pasted (the clipboard's text, or what a script pastes), and
    /// the text it answers is what goes in: a trimmed text, a link made short. Typing is not
    /// pasting.
    #[track_caller]
    pub fn on_paste_text(mut self, handler: impl Fn(&mut S, &str) -> String + 'static) -> Self {
        self.field_props("on_paste_text").on_paste_text = Some(Rc::new(move |s, txt| {
            handler(crate::el::downcast_mut::<S>(s), txt)
        }));
        self
    }

    /// Runs when the primary button goes down in the field (after the caret has moved), with
    /// where, how many presses in a row, the keys held and the mark under the pointer.
    #[track_caller]
    pub fn on_mouse_down(
        mut self,
        handler: impl Fn(&mut S, &mut Act, FieldMouse) + 'static,
    ) -> Self {
        self.field_props("on_mouse_down").on_mouse_down = Some(Rc::new(move |s, a, ev| {
            handler(crate::el::downcast_mut::<S>(s), a, ev)
        }));
        self
    }

    /// Runs when the primary button is let go after a press in the field, wherever the pointer
    /// is by then.
    #[track_caller]
    pub fn on_mouse_up(mut self, handler: impl Fn(&mut S, &mut Act, FieldMouse) + 'static) -> Self {
        self.field_props("on_mouse_up").on_mouse_up = Some(Rc::new(move |s, a, ev| {
            handler(crate::el::downcast_mut::<S>(s), a, ev)
        }));
        self
    }

    /// Runs when whether the field can undo or redo changes, once the layout is up to date
    /// (and the first time it is laid out), so that a button for either can be dimmed.
    #[track_caller]
    pub fn on_history(mut self, handler: impl Fn(&mut S, &mut Act, History) + 'static) -> Self {
        self.field_props("on_history").on_history = Some(Rc::new(move |s, a, h| {
            handler(crate::el::downcast_mut::<S>(s), a, h)
        }));
        self
    }

    /// Runs when the focus leaves the field (a composition in it has been dropped first).
    #[track_caller]
    pub fn on_blur(mut self, handler: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.field_props("on_blur").on_blur = Some(Rc::new(move |s, a| {
            handler(crate::el::downcast_mut::<S>(s), a)
        }));
        self
    }
}

/// What a field holds on its kept node.
pub(crate) struct FieldState {
    pub buf: EditBuffer,
    /// Seconds on the motion clock since the caret was last called up by an edit or a move.
    pub blink: f32,
    /// The caret is drawn now (it blinks).
    pub caret_on: bool,
    /// The caret is to be scrolled into view once the layout has the text it is in.
    pub reveal: bool,
    /// A selection that a pressed button is making.
    pub drag: Option<SelDrag>,
    /// What the last `on_select` was told, and the view that asked (`Cx::selection`) was
    /// given.
    pub reported: Option<FieldSelection>,
    /// The height a person dragged the area to (`resizable`).
    pub height: Option<f32>,
    /// What the last `on_history` was told.
    pub history: Option<History>,
    /// The misspelled words, and what is needed to keep and renew them (see `spell`).
    pub spell: SpellState,
}

/// The unit a drag selects by: a click selects characters, two a word, three a paragraph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Grain {
    Char,
    Word,
    Paragraph,
}

pub(crate) struct SelDrag {
    pub grain: Grain,
    /// What the press selected, which a drag grows from.
    pub origin: Range<usize>,
}

impl FieldState {
    pub(crate) fn new(f: &FieldProps) -> FieldState {
        let mut buf = EditBuffer::new(f.value.as_deref().unwrap_or(""), f.multiline);
        buf.set_max_len(f.max_len);
        buf.set_secure(f.masked);
        if let Some(m) = &f.marks {
            buf.set_marks(m);
        }
        // Never copy secret text into spellcheck state.
        let spell = if f.masked {
            let mut s = SpellState::new("", buf.revision());
            s.wipe();
            s
        } else {
            SpellState::new(buf.text(), buf.revision())
        };
        FieldState {
            buf,
            blink: 0.0,
            caret_on: true,
            reveal: true,
            drag: None,
            reported: None,
            height: None,
            history: None,
            spell,
        }
    }

    /// Takes what the view says: the limit, whether it is masked, and a text that differs from
    /// the one held.
    pub(crate) fn sync(&mut self, f: &FieldProps) {
        if self.buf.is_multiline() != f.multiline {
            *self = FieldState::new(f);
            return;
        }
        self.buf.set_max_len(f.max_len);
        if self.buf.is_secure() != f.masked {
            // A composition is the text of an input method that a masked field turns away.
            self.buf.clear_preedit();
            self.buf.set_secure(f.masked);
        }
        if f.masked {
            self.spell.wipe();
        }
        if let Some(v) = &f.value
            && self.buf.adopt(v)
        {
            self.reveal = true;
        }
        if let Some(m) = &f.marks
            && self.buf.set_marks(m)
        {
            self.reveal = true;
        }
    }

    /// Calls up the caret: shown now, and again for a moment after the next edit.
    pub(crate) fn wake(&mut self) {
        self.blink = 0.0;
        self.caret_on = true;
        self.reveal = true;
    }

    /// Whether the caret is shown `t` seconds after it was called up.
    pub(crate) fn caret_shown(t: f32) -> bool {
        ((t / BLINK_HALF) as u64).is_multiple_of(2)
    }
}

/// The elements a field is made of for the text it holds: a viewport with the text in it. The
/// text is the placeholder, in its own part, while there is no text to show.
pub(crate) fn part_els(p: &crate::el::Props, st: &FieldState) -> Vec<crate::el::RawEl> {
    let f = p.field.as_deref().expect("a field has its props");
    let key = p
        .key
        .as_ref()
        .map(|k| k.as_str().to_string())
        .unwrap_or_default();
    let placeholder =
        st.buf.display_text().is_empty() && f.placeholder.as_deref().is_some_and(|s| !s.is_empty());
    let mut t = text::<()>(if placeholder {
        f.placeholder.clone().unwrap_or_default()
    } else {
        st.shown().text().into_owned()
    })
    .key(format!("{key}/text"));
    let tp = &mut t.raw.props;
    tp.part = if placeholder {
        Part::Placeholder
    } else {
        Part::Text
    };
    tp.font_size = p.font_size;
    tp.weight = p.weight;
    tp.color = p.color;
    tp.pad.left = FIELD_TEXT_INSET;
    tp.pad.right = FIELD_TEXT_INSET;
    tp.para.line_height = p.para.line_height;
    tp.para.align = p.para.align;
    tp.para.family = p.para.family;
    tp.para.letter_spacing = p.para.letter_spacing;
    tp.para.features = p.para.features;
    tp.para.no_wrap = !f.multiline;
    // A composition is a run of its own (the second when there is text before it), so that a
    // field whose text is drawn clear still shows it (`paint`).
    if !placeholder && let Some(range) = st.buf.preedit_range() {
        let shown = st.shown();
        let all = shown.text();
        if range.end <= all.len() {
            let runs: Vec<crate::rich::Span> =
                [&all[..range.start], &all[range.clone()], &all[range.end..]]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .map(crate::rich::span)
                    .collect();
            tp.para.spans = Some(runs.into());
        }
    }
    if placeholder && !f.multiline {
        tp.para.max_lines = Some(1);
    }
    let mut v = if f.multiline {
        col::<()>()
    } else {
        row::<()>()
    }
    .key(format!("{key}/view"))
    .w(0.0)
    .grow(1.0)
    .child(t);
    let vp = &mut v.raw.props;
    vp.part = Part::Viewport;
    vp.clip = true;
    vp.scroll = if f.multiline {
        ScrollProps {
            y: true,
            ..ScrollProps::default()
        }
    } else {
        ScrollProps {
            x: true,
            hide_bar_x: true,
            ..ScrollProps::default()
        }
    };
    let mut out = vec![v.into_raw()];
    if f.resize.is_some() {
        let mut grip = crate::el::el::<()>()
            .key(format!("{key}/grip"))
            .absolute()
            .right(1.0)
            .bottom(1.0)
            .size(GRIP, GRIP)
            .cursor(Cursor::ResizeY);
        grip.raw.props.part = Part::Grip;
        out.push(grip.into_raw());
    }
    out
}

/// The dot a masked field draws for each grapheme of its text.
pub(crate) const MASK: char = '\u{2022}';

/// The text of a field as it is drawn, and the way from the offsets of the text it stands for
/// to the offsets of what is drawn. A masked field draws one dot for each grapheme, so that
/// none of its text reaches the layout, the display list, the tree or an assistive tool; a mark
/// that conceals its bytes is drawn as its label.
pub(crate) struct Shown<'a> {
    real: Cow<'a, str>,
    masked: bool,
    /// The places of the text drawn as a label: the bytes they are and how long the label is.
    conceals: Vec<(Range<usize>, usize)>,
}

impl Shown<'static> {
    /// Text that is drawn as it is, with nothing in it standing for other bytes.
    pub(crate) fn plain(text: &str) -> Shown<'static> {
        Shown {
            real: Cow::Owned(text.to_string()),
            masked: false,
            conceals: Vec::new(),
        }
    }
}

impl Shown<'_> {
    /// The text as drawn.
    pub(crate) fn text(&self) -> Cow<'_, str> {
        if self.masked {
            Cow::Owned(MASK.to_string().repeat(self.real.graphemes(true).count()))
        } else {
            Cow::Borrowed(&self.real)
        }
    }

    /// The length of the text as drawn, in bytes.
    pub(crate) fn len(&self) -> usize {
        if self.masked {
            self.real.graphemes(true).count() * MASK.len_utf8()
        } else {
            self.real.len()
        }
    }

    /// Where the offset `offset` of the text the model holds is in the text as drawn.
    pub(crate) fn at(&self, offset: usize) -> usize {
        let mut shift: isize = 0;
        let mut at = offset;
        for (over, label) in &self.conceals {
            if offset <= over.start {
                break;
            }
            if offset >= over.end {
                shift += *label as isize - over.len() as isize;
            } else {
                at = over.start;
                break;
            }
        }
        self.at_display(at.saturating_add_signed(shift))
    }

    /// Where the offset `offset` of the text with its composition in it is in the text as drawn
    /// (the offsets an input method gives).
    pub(crate) fn at_display(&self, offset: usize) -> usize {
        if !self.masked {
            return offset;
        }
        let before = &self.real[..grapheme_start(&self.real, offset)];
        before.graphemes(true).count() * MASK.len_utf8()
    }

    /// The range of the text as drawn that `range` of the model's text is.
    pub(crate) fn range(&self, range: Range<usize>) -> Range<usize> {
        self.at(range.start)..self.at(range.end)
    }

    /// The offset of the model's text that the offset `shown` of the text as drawn is: inside
    /// a label, the nearer end of the bytes it stands for.
    pub(crate) fn real_at(&self, shown: usize) -> usize {
        self.real_biased(shown, 0)
    }

    /// `real_at`, with the bytes a label stands for given their start when `bias` is below
    /// zero and their end when it is above, so a move goes over a label in the way it goes.
    pub(crate) fn real_biased(&self, shown: usize, bias: i8) -> usize {
        let display = if self.masked {
            match self
                .real
                .grapheme_indices(true)
                .nth(shown / MASK.len_utf8())
            {
                Some((i, _)) => i,
                None => self.real.len(),
            }
        } else {
            shown
        };
        let mut shift: isize = 0;
        for (over, label) in &self.conceals {
            let from = over.start.saturating_add_signed(shift);
            let to = from + label;
            if display <= from {
                break;
            }
            if display >= to {
                shift += *label as isize - over.len() as isize;
            } else if bias < 0 || (bias == 0 && display - from <= to - display) {
                return over.start;
            } else {
                return over.end;
            }
        }
        display.saturating_add_signed(-shift)
    }
}

impl FieldState {
    fn conceals(&self) -> Vec<(Range<usize>, usize)> {
        self.buf
            .marks()
            .iter()
            .filter_map(|m| Some((m.range.clone(), m.shown.as_deref()?.len())))
            .collect()
    }

    /// The text as it is drawn: the dots of a masked field, the text, with a composition in
    /// it, of any other.
    pub(crate) fn shown(&self) -> Shown<'_> {
        Shown {
            real: self.buf.display_text(),
            masked: self.buf.is_secure(),
            conceals: self.conceals(),
        }
    }

    /// As `shown`, owning the text.
    pub(crate) fn shown_owned(&self) -> Shown<'static> {
        Shown {
            real: Cow::Owned(self.buf.display_text().into_owned()),
            masked: self.buf.is_secure(),
            conceals: self.conceals(),
        }
    }
}

// ---- Lines ----

/// The lines of a shaped text for the model to move by, and for a point to be turned into an
/// offset. Offsets are bytes of the text the layout was made from.
pub(crate) struct Lines {
    layout: Arc<TextLayout>,
    /// The text as drawn, which `layout` was made from.
    text: String,
    /// What it stands for: the offsets the model uses are in this text.
    shown: Shown<'static>,
    page: usize,
}

impl Lines {
    pub(crate) fn new(layout: Arc<TextLayout>, shown: Shown<'static>, page: usize) -> Lines {
        Lines {
            layout,
            text: shown.text().into_owned(),
            shown,
            page,
        }
    }

    /// Where the caret is across, at `offset`, from the left of the layout.
    pub(crate) fn caret_x(&self, offset: usize) -> f32 {
        self.layout.caret_rect(offset).x
    }

    /// The box of `line`, from the top left of the layout.
    pub(crate) fn line_box(&self, line: usize) -> weft_base::Rect {
        let l = &self.layout.lines[line.min(self.layout.lines.len().saturating_sub(1))];
        weft_base::Rect::new(l.x, l.y, l.width, l.height)
    }

    fn is_wrapped(&self, line: usize) -> bool {
        self.layout
            .lines
            .get(line + 1)
            .is_some_and(|n| n.range.start == self.layout.lines[line].range.end)
    }

    /// Where the caret goes to at the end of a line. A line that wrapped ends before the spaces
    /// that hang off it, or, if there are none, before its last grapheme: the offset where one
    /// line ends and the next begins is the start of the next, and the caret never goes there
    /// by moving along the line.
    fn visual_end(&self, line: usize) -> usize {
        let l = &self.layout.lines[line];
        let (start, end) = (l.range.start, l.range.end);
        if !self.is_wrapped(line) {
            return end;
        }
        let kept = start
            + self.text[start..end]
                .trim_end_matches(char::is_whitespace)
                .len();
        if kept < end {
            kept
        } else {
            grapheme_before(&self.text, end).max(start)
        }
    }

    /// The nearest grapheme boundary to `x` among those around `offset`.
    fn nearest_boundary(&self, offset: usize, x: f32) -> usize {
        let at = grapheme_start(&self.text, offset);
        if at == offset {
            return offset;
        }
        let after = grapheme_after(&self.text, offset);
        let (l, r) = (
            self.layout.caret_rect(at).x,
            self.layout.caret_rect(after).x,
        );
        if (x - l).abs() <= (r - x).abs() {
            at
        } else {
            after
        }
    }

    /// The offset in the text of the point `p`, from the top left of the layout: the grapheme
    /// boundary nearest it, on the line it is level with (the first or the last when it is above
    /// or below them all).
    pub(crate) fn hit(&self, p: Point) -> usize {
        self.shown.real_at(self.hit_shown(p))
    }

    /// `hit`, as an offset in the text as drawn.
    pub(crate) fn hit_shown(&self, p: Point) -> usize {
        let n = self.layout.lines.len();
        if n == 0 {
            return 0;
        }
        let line = self
            .layout
            .lines
            .iter()
            .position(|l| p.y < l.y + l.height)
            .unwrap_or(n - 1);
        self.shown_at(line, p.x)
    }

    /// The offset in the text as drawn of the boundary nearest `x` on `line`.
    fn shown_at(&self, line: usize, x: f32) -> usize {
        let o = self.layout.offset_at(line, x);
        self.nearest_boundary(o, x).min(self.visual_end(line))
    }
}

impl LineNav for Lines {
    fn line_count(&self) -> usize {
        self.layout.lines.len()
    }

    fn line_of(&self, offset: usize) -> usize {
        self.layout
            .line_of(self.shown.at(offset))
            .min(self.layout.lines.len().saturating_sub(1))
    }

    fn line_range(&self, line: usize) -> (usize, usize) {
        (
            self.shown.real_at(self.layout.lines[line].range.start),
            self.shown.real_at(self.visual_end(line)),
        )
    }

    fn x_of(&self, offset: usize) -> f32 {
        self.layout.caret_rect(self.shown.at(offset)).x
    }

    fn offset_at(&self, line: usize, x: f32) -> usize {
        let line = line.min(self.layout.lines.len().saturating_sub(1));
        self.shown.real_at(self.shown_at(line, x))
    }

    fn page_lines(&self) -> usize {
        self.page
    }

    fn visual_step(&self, offset: usize, right: bool) -> Option<usize> {
        let from = self.shown.at(offset);
        let to = self.layout.move_visual(from, right)?;
        Some(self.shown.real_biased(to, if to < from { -1 } else { 1 }))
    }

    fn rtl_at(&self, offset: usize) -> bool {
        self.layout
            .lines
            .get(self.line_of(offset))
            .is_some_and(|l| l.rtl)
    }
}

// ---- Keys ----

/// What a key means in a field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Intent {
    Move(Motion, bool),
    Back(Unit),
    Forward(Unit),
    Insert(String),
    Newline,
    Cut,
    Paste,
    Undo,
    Redo,
    SelectAll,
    Copy,
    Submit,
}

impl Intent {
    /// Whether it changes the text, so a read-only field does not do it.
    pub(crate) fn edits(&self) -> bool {
        matches!(
            self,
            Intent::Back(_)
                | Intent::Forward(_)
                | Intent::Insert(_)
                | Intent::Newline
                | Intent::Cut
                | Intent::Paste
                | Intent::Undo
                | Intent::Redo
        )
    }
}

/// The text a key types, if it types any: a character, or "Space". The others have names
/// (`Enter`, `ArrowLeft`, `F1`) that are plain words.
fn typed(key: &str) -> Option<&str> {
    if key == "Space" {
        return Some(" ");
    }
    let named = key.chars().count() > 1 && key.chars().all(|c| c.is_ascii_alphanumeric());
    (!named && !key.is_empty() && !key.chars().any(char::is_control)).then_some(key)
}

/// What the key means in a field, or `None` when it is not for the field (Tab, Escape, a
/// chord the field does not know), so that it goes on outward.
pub(crate) fn intent(ev: &KeyEvent, multiline: bool, submit_on_enter: bool) -> Option<Intent> {
    use Intent::*;
    let m = ev.mods;
    let key = ev.key.as_str();
    if m.cmd {
        return match key.to_ascii_lowercase().as_str() {
            "a" => Some(SelectAll),
            "c" => Some(Copy),
            "x" => Some(Cut),
            "v" => Some(Paste),
            "z" => Some(if m.shift { Redo } else { Undo }),
            "arrowleft" => Some(Move(Motion::LineLeft, m.shift)),
            "arrowright" => Some(Move(Motion::LineRight, m.shift)),
            "arrowup" | "home" => Some(Move(Motion::DocStart, m.shift)),
            "arrowdown" | "end" => Some(Move(Motion::DocEnd, m.shift)),
            "backspace" => Some(Back(Unit::Line)),
            "delete" => Some(Forward(Unit::Line)),
            "enter" => Some(Submit),
            _ => None,
        };
    }
    if m.ctrl {
        return match key.to_ascii_lowercase().as_str() {
            "a" => Some(Move(Motion::LineStart, m.shift)),
            "e" => Some(Move(Motion::LineEnd, m.shift)),
            "b" => Some(Move(Motion::Left, m.shift)),
            "f" => Some(Move(Motion::Right, m.shift)),
            "p" => Some(Move(Motion::Up, m.shift)),
            "n" => Some(Move(Motion::Down, m.shift)),
            "d" => Some(Forward(Unit::Grapheme)),
            "h" => Some(Back(Unit::Grapheme)),
            "k" => Some(Forward(Unit::Line)),
            _ => None,
        };
    }
    let by_word = m.alt;
    match key {
        // The arrows go the way they point on the screen, whichever way the text runs.
        "ArrowLeft" => Some(Move(
            if by_word {
                Motion::VisualWordLeft
            } else {
                Motion::VisualLeft
            },
            m.shift,
        )),
        "ArrowRight" => Some(Move(
            if by_word {
                Motion::VisualWordRight
            } else {
                Motion::VisualRight
            },
            m.shift,
        )),
        "ArrowUp" => Some(Move(Motion::Up, m.shift)),
        "ArrowDown" => Some(Move(Motion::Down, m.shift)),
        "Home" => Some(Move(Motion::LineStart, m.shift)),
        "End" => Some(Move(Motion::LineEnd, m.shift)),
        "PageUp" if multiline => Some(Move(Motion::PageUp, m.shift)),
        "PageDown" if multiline => Some(Move(Motion::PageDown, m.shift)),
        "Backspace" => Some(Back(if by_word { Unit::Word } else { Unit::Grapheme })),
        "Delete" => Some(Forward(if by_word { Unit::Word } else { Unit::Grapheme })),
        "Enter" => Some(if !multiline || (submit_on_enter && !m.shift) {
            Submit
        } else {
            Newline
        }),
        _ => typed(key).map(|t| Insert(t.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(key: &str) -> KeyEvent {
        KeyEvent::new(key)
    }

    #[test]
    fn keys_that_type_and_keys_that_do_not() {
        assert_eq!(typed("a"), Some("a"));
        assert_eq!(typed("Space"), Some(" "));
        assert_eq!(typed("é"), Some("é"));
        assert_eq!(typed("1"), Some("1"));
        assert_eq!(typed("/"), Some("/"));
        assert_eq!(typed("Enter"), None);
        assert_eq!(typed("Tab"), None);
        assert_eq!(typed("F1"), None);
        assert_eq!(typed("e\u{302}\u{301}"), Some("e\u{302}\u{301}"));
        assert_eq!(typed(""), None);
        assert_eq!(typed("\u{7f}"), None);
    }

    #[test]
    fn the_keys_of_a_field_on_the_mac() {
        let i = |e: KeyEvent| intent(&e, true, false);
        assert_eq!(i(ev("a")), Some(Intent::Insert("a".into())));
        assert_eq!(
            i(ev("ArrowLeft")),
            Some(Intent::Move(Motion::VisualLeft, false))
        );
        assert_eq!(
            i(ev("ArrowLeft").alt().shift()),
            Some(Intent::Move(Motion::VisualWordLeft, true))
        );
        assert_eq!(
            i(ev("ArrowRight").cmd()),
            Some(Intent::Move(Motion::LineRight, false))
        );
        assert_eq!(
            i(ev("ArrowUp").cmd().shift()),
            Some(Intent::Move(Motion::DocStart, true))
        );
        assert_eq!(i(ev("Backspace").alt()), Some(Intent::Back(Unit::Word)));
        assert_eq!(i(ev("Backspace").cmd()), Some(Intent::Back(Unit::Line)));
        assert_eq!(i(ev("Delete")), Some(Intent::Forward(Unit::Grapheme)));
        assert_eq!(i(ev("z").cmd()), Some(Intent::Undo));
        assert_eq!(i(ev("Z").cmd().shift()), Some(Intent::Redo));
        assert_eq!(i(ev("a").cmd()), Some(Intent::SelectAll));
        assert_eq!(
            i(ev("a").ctrl()),
            Some(Intent::Move(Motion::LineStart, false))
        );
        // Not the field's: they go on outward.
        assert_eq!(i(ev("Tab")), None);
        assert_eq!(i(ev("Escape")), None);
        assert_eq!(i(ev("k").cmd()), None);
        assert_eq!(i(ev("q").ctrl()), None);
    }

    #[test]
    fn enter_is_a_new_line_or_a_submit() {
        let enter = |shift: bool, cmd: bool, multi: bool, submit: bool| {
            let mut e = ev("Enter");
            e.mods.shift = shift;
            e.mods.cmd = cmd;
            intent(&e, multi, submit)
        };
        // One line: always a submit.
        assert_eq!(enter(false, false, false, false), Some(Intent::Submit));
        assert_eq!(enter(true, false, false, false), Some(Intent::Submit));
        // Many lines: Enter makes a line, Cmd+Enter submits.
        assert_eq!(enter(false, false, true, false), Some(Intent::Newline));
        assert_eq!(enter(true, false, true, false), Some(Intent::Newline));
        assert_eq!(enter(false, true, true, false), Some(Intent::Submit));
        // Submit on Enter: Shift+Enter makes the line.
        assert_eq!(enter(false, false, true, true), Some(Intent::Submit));
        assert_eq!(enter(true, false, true, true), Some(Intent::Newline));
        assert_eq!(enter(false, true, true, true), Some(Intent::Submit));
    }

    #[test]
    fn pages_are_for_an_area() {
        assert_eq!(intent(&ev("PageDown"), false, false), None);
        assert_eq!(
            intent(&ev("PageDown"), true, false),
            Some(Intent::Move(Motion::PageDown, false))
        );
    }

    #[test]
    fn the_caret_blinks_on_and_off() {
        assert!(FieldState::caret_shown(0.0));
        assert!(FieldState::caret_shown(BLINK_HALF * 0.99));
        assert!(!FieldState::caret_shown(BLINK_HALF * 1.01));
        assert!(!FieldState::caret_shown(BLINK_HALF * 1.99));
        assert!(FieldState::caret_shown(BLINK_HALF * 2.01));
    }
}
