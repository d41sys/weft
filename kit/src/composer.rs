//! A composer: the box a chat message is written in. A growing text area with a send button at
//! the end of its last line, a row of attached files above it, and suggestions for `@` and `/`.
//! Enter sends and Shift+Enter starts a new line, and what is sent is the text, the marks in it
//! (mentions, files) and the attachments. The box eases to its new height as it grows; while
//! the reply is being written ([`Composer::stop`]) the send button turns into a stop button.

use std::ops::Range;
use std::rc::Rc;

use weft::motion::Transition;
use weft::{
    Act, Align, Builtin, Cx, El, Key, Mark, Role, Side, col, icon, row, text, text_area, wrap_row,
};

use crate::button::{ButtonSize, ButtonVariant, IconButton};
use crate::choice::Tone;
use crate::look::{Action, FieldLine, Handler, Inset, eased_height, pop_spring, quick};
use crate::suggest::{Suggest, SuggestEvent, SuggestModel, Suggestion, Trigger};

/// The height of an attachment's chip, and of the remove button in it.
const CHIP_H: f32 = 26.0;
const CHIP_BUTTON: f32 = 20.0;

/// A file attached to a message: an id the app knows it by, and the name shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attachment {
    /// Application-defined identifier for this attachment.
    pub id: String,
    /// Display name shown on the attachment chip.
    pub name: String,
}

impl Attachment {
    /// Creates an attachment with identifier `id` and display `name`.
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Attachment {
        Attachment {
            id: id.into(),
            name: name.into(),
        }
    }
}

/// What is sent: the text, the marks in it (bytes of the text) and the attachments.
#[derive(Clone, Debug, PartialEq)]
pub struct Outgoing {
    /// Message text.
    pub text: String,
    /// Inline marks (such as mentions) positioned by byte range in `text`.
    pub marks: Vec<Mark>,
    /// Files attached to the message.
    pub attachments: Vec<Attachment>,
}

/// What a composer tells the app.
#[derive(Clone, Debug, PartialEq)]
pub enum ComposerEvent {
    /// The text changed: all of it.
    Edit(String),
    /// The marks of the text are these now.
    Marks(Vec<Mark>),
    /// An attachment's remove button was pressed.
    Remove(String),
    /// The suggestion list had something happen.
    Suggest(SuggestEvent),
    /// The message was sent (it passed `before_send`): the composer is empty after it.
    Send(Outgoing),
    /// The message was written while a reply was being written, and Enter queued it
    /// ([`Composer::on_queue`]): the composer is empty after it.
    Queue(Outgoing),
}

/// What a composer needs the app to keep. Keep one in the state and bind the composer to it
/// ([`Composer::bind`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ComposerModel {
    text: String,
    marks: Vec<Mark>,
    attachments: Vec<Attachment>,
    suggest: SuggestModel,
}

impl ComposerModel {
    /// Creates an empty composer model.
    pub fn new() -> ComposerModel {
        ComposerModel::default()
    }

    /// Current message text.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Inline marks in the current message text.
    pub fn marks(&self) -> &[Mark] {
        &self.marks
    }

    /// Currently attached files.
    pub fn attachments(&self) -> &[Attachment] {
        &self.attachments
    }

    /// The row of the suggestion list that is lit.
    pub fn suggest_active(&self) -> usize {
        self.suggest.active()
    }

    /// Adds a file to the row above the text (one with the same id is not added twice).
    pub fn attach(&mut self, attachment: Attachment) {
        if !self.attachments.iter().any(|a| a.id == attachment.id) {
            self.attachments.push(attachment);
        }
    }

    /// Updates the model state from a composer event.
    pub fn apply(&mut self, ev: ComposerEvent) {
        match ev {
            ComposerEvent::Edit(text) => {
                self.text = text;
                self.prune_invalid_marks();
            }
            ComposerEvent::Marks(marks) => {
                self.marks = marks;
                self.prune_invalid_marks();
            }
            ComposerEvent::Remove(id) => self.attachments.retain(|a| a.id != id),
            ComposerEvent::Suggest(ev) => {
                if let SuggestEvent::Replace { range, with } = &ev {
                    self.replace(range.clone(), with);
                }
                self.suggest.apply(ev);
            }
            ComposerEvent::Send(_) | ComposerEvent::Queue(_) => {
                self.text.clear();
                self.marks.clear();
                self.attachments.clear();
                self.suggest = SuggestModel::new();
            }
        }
    }

    /// Drops any mark whose byte range is inverted, out of bounds, or off a UTF-8 char boundary.
    fn prune_invalid_marks(&mut self) {
        let text = &self.text;
        self.marks.retain(|m| {
            m.range.start <= m.range.end
                && m.range.end <= text.len()
                && text.is_char_boundary(m.range.start)
                && text.is_char_boundary(m.range.end)
        });
    }

    /// Words put in the place of `range`: overlapping marks are dropped and marks after it move
    /// with the text.
    fn replace(&mut self, range: Range<usize>, with: &str) {
        if range.start > range.end
            || range.end > self.text.len()
            || !self.text.is_char_boundary(range.start)
            || !self.text.is_char_boundary(range.end)
        {
            return;
        }
        let old_text_len = self.text.len();
        let old_len = range.len();
        let new_len = with.len();
        self.text.replace_range(range.clone(), with);
        self.marks.retain_mut(|m| {
            if m.range.start > m.range.end || m.range.end > old_text_len {
                return false;
            }
            if m.range.end <= range.start {
                // Strictly before the replaced range; keep unchanged.
            } else if m.range.start >= range.end {
                let start = (m.range.start - old_len) + new_len;
                let end = (m.range.end - old_len) + new_len;
                m.range = start..end;
            } else {
                // Overlaps `range` (including zero-width marks strictly inside `(start, end)`).
                return false;
            }
            m.range.end <= self.text.len()
                && self.text.is_char_boundary(m.range.start)
                && self.text.is_char_boundary(m.range.end)
        });
    }
}

type PasteFilter = Rc<dyn Fn(&str) -> String>;
type SendGuard = Rc<dyn Fn(&Outgoing) -> bool>;

/// The box a message is written in. Pass what the model says (or bind it), and the words: the
/// name, the placeholder, the send button's name, what the suggestions say when none fits.
pub struct Composer<S> {
    key: Key,
    label: String,
    placeholder: Option<String>,
    send_label: String,
    remove_label: String,
    text: String,
    marks: Vec<Mark>,
    attachments: Vec<Attachment>,
    suggest_state: SuggestModel,
    suggest: Option<SuggestSpec>,
    suggest_side: Side,
    min_rows: u32,
    max_rows: u32,
    paste: Option<PasteFilter>,
    before_send: Option<SendGuard>,
    disabled: bool,
    stop: Option<(String, Action<S>)>,
    queue: Option<Handler<S, Outgoing>>,
    toolbar: Option<El<S>>,
    on_event: Option<Handler<S, ComposerEvent>>,
    on_send: Option<Handler<S, Outgoing>>,
}

struct SuggestSpec {
    label: String,
    empty: String,
    triggers: Vec<Trigger>,
    source: Rc<dyn Fn(char) -> Vec<Suggestion>>,
}

impl<S: 'static> Composer<S> {
    /// `label` names the text area for assistive tools; `send_label` names the send button.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        send_label: impl Into<String>,
    ) -> Composer<S> {
        Composer {
            key: key.into(),
            label: label.into(),
            placeholder: None,
            send_label: send_label.into(),
            remove_label: "Remove".into(),
            text: String::new(),
            marks: Vec::new(),
            attachments: Vec::new(),
            suggest_state: SuggestModel::new(),
            suggest: None,
            suggest_side: Side::Bottom,
            min_rows: 1,
            max_rows: 8,
            paste: None,
            before_send: None,
            disabled: false,
            stop: None,
            queue: None,
            toolbar: None,
            on_event: None,
            on_send: None,
        }
    }

    /// Sets placeholder text shown when the composer is empty.
    pub fn placeholder(mut self, words: impl Into<String>) -> Self {
        self.placeholder = Some(words.into());
        self
    }

    /// The name of the button that takes an attachment away, which is followed by the file's.
    pub fn remove_label(mut self, words: impl Into<String>) -> Self {
        self.remove_label = words.into();
        self
    }

    /// Sets the current draft text.
    pub fn text(mut self, text: &str) -> Self {
        self.text = text.to_string();
        self
    }

    /// Sets the inline marks in the draft text.
    pub fn marks(mut self, marks: &[Mark]) -> Self {
        self.marks = marks.to_vec();
        self
    }

    /// Sets the attached files shown above the text area.
    pub fn attachments(mut self, attachments: &[Attachment]) -> Self {
        self.attachments = attachments.to_vec();
        self
    }

    /// How many rows tall the text area is when it is empty, and how many it grows to before it
    /// scrolls.
    pub fn rows(mut self, min: u32, max: u32) -> Self {
        self.min_rows = min.max(1);
        self.max_rows = max.max(self.min_rows);
        self
    }

    /// What is pasted goes through `f` first: strip formatting marks, turn tabs to spaces, cut a
    /// long paste.
    pub fn paste_transform(mut self, f: impl Fn(&str) -> String + 'static) -> Self {
        self.paste = Some(Rc::new(f));
        self
    }

    /// A message is sent only when `f` says so for it, which it is asked when Enter or the send
    /// button is pressed on a message that is not empty (a limit of length, a check that a
    /// mention has a name).
    pub fn before_send(mut self, f: impl Fn(&Outgoing) -> bool + 'static) -> Self {
        self.before_send = Some(Rc::new(f));
        self
    }

    /// Offers choices at `triggers` (see [`Suggest`]).
    pub fn suggestions(
        mut self,
        label: impl Into<String>,
        empty: impl Into<String>,
        triggers: impl IntoIterator<Item = Trigger>,
        source: impl Fn(char) -> Vec<Suggestion> + 'static,
    ) -> Self {
        self.suggest = Some(SuggestSpec {
            label: label.into(),
            empty: empty.into(),
            triggers: triggers.into_iter().collect(),
            source: Rc::new(source),
        });
        self
    }

    /// The side of the caret the suggestions open on: under it (the default), or
    /// [`Side::Top`] for a composer docked at the bottom of its window, so the list covers the
    /// conversation and not the composer's own controls.
    pub fn suggest_side(mut self, side: Side) -> Self {
        self.suggest_side = side;
        self
    }

    /// Disables the composer when `true`.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// The reply is being written: the send button turns into a stop button named `label`
    /// that runs `f` (the same button, keyed `{key}:send`, so the focus stays on it; a press
    /// on Stop gives the focus back to the text), and Enter sends nothing until the app stops
    /// passing this. The text area stays open, so the next message can be written meanwhile.
    pub fn stop(
        mut self,
        label: impl Into<String>,
        f: impl Fn(&mut S, &mut Act) + 'static,
    ) -> Self {
        self.stop = Some((label.into(), Rc::new(f)));
        self
    }

    /// While the reply is being written ([`Composer::stop`]), Enter queues the message instead
    /// of sending nothing: `f` hears it, and the composer empties for the next one.
    pub fn on_queue(mut self, f: impl Fn(&mut S, &mut Act, Outgoing) + 'static) -> Self {
        self.queue = Some(Rc::new(f));
        self
    }

    /// A row of controls under the text (a model picker, an attach button, a meter), with the
    /// send button at its end: the text then has the whole width of the box.
    pub fn toolbar(mut self, controls: El<S>) -> Self {
        self.toolbar = Some(controls);
        self
    }

    /// Sets the handler called for composer events.
    pub fn on_event(mut self, f: impl Fn(&mut S, &mut Act, ComposerEvent) + 'static) -> Self {
        self.on_event = Some(Rc::new(f));
        self
    }

    /// Runs with the message when it is sent, before the composer empties.
    pub fn on_send(mut self, f: impl Fn(&mut S, &mut Act, Outgoing) + 'static) -> Self {
        self.on_send = Some(Rc::new(f));
        self
    }

    /// The composer shows and changes the model `get` finds in the state.
    pub fn bind(
        mut self,
        model: &ComposerModel,
        get: impl Fn(&mut S) -> &mut ComposerModel + 'static,
    ) -> Self {
        self.text = model.text.clone();
        self.marks = model.marks.clone();
        self.attachments = model.attachments.clone();
        self.suggest_state = model.suggest.clone();
        self.on_event(move |s, _, ev| get(s).apply(ev))
    }

    /// Builds the composer element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let field_key = format!("{key}:field");
        let emit = self.on_event.clone();

        // What sending does: nothing for a message with nothing in it, nothing when `before_send`
        // says no, else the app is told and the caret goes to the start of the empty text.
        let outgoing = Outgoing {
            text: self.text.clone(),
            marks: self.marks.clone(),
            attachments: self.attachments.clone(),
        };
        let empty = self.text.trim().is_empty() && self.attachments.is_empty();
        let busy = self.stop.is_some();
        let can_send = !empty && !self.disabled && !busy;
        let queue = self
            .queue
            .clone()
            .filter(|_| busy && !empty && !self.disabled);
        let send: Action<S> = {
            let (before, on_send, emit, fkey) = (
                self.before_send.clone(),
                self.on_send.clone(),
                emit.clone(),
                field_key.clone(),
            );
            Rc::new(move |s, a| {
                if let Some(q) = &queue {
                    if before.as_ref().is_some_and(|f| !f(&outgoing)) {
                        return;
                    }
                    q(s, a, outgoing.clone());
                    if let Some(h) = &emit {
                        h(s, a, ComposerEvent::Queue(outgoing.clone()));
                    }
                    a.set_caret(fkey.as_str(), 0);
                    return;
                }
                if !can_send || before.as_ref().is_some_and(|f| !f(&outgoing)) {
                    return;
                }
                if let Some(h) = &on_send {
                    h(s, a, outgoing.clone());
                }
                if let Some(h) = &emit {
                    h(s, a, ComposerEvent::Send(outgoing.clone()));
                }
                a.set_caret(fkey.as_str(), 0);
            })
        };

        // One button that morphs: it keeps its key (and the focus a key press left on it) while
        // its picture, name and handler swap between send and stop.
        let action_btn = match &self.stop {
            Some((label, stop)) => {
                let (stop, fkey) = (Rc::clone(stop), field_key.clone());
                IconButton::new(format!("{key}:send"), label.clone(), Builtin::Stop)
                    .swap("stop")
                    .variant(ButtonVariant::Primary)
                    .disabled(self.disabled)
                    .on_press(move |s, a| {
                        stop(s, a);
                        // Send has nothing to send now and cannot hold the focus: it goes
                        // back to the words.
                        a.focus(fkey.as_str());
                    })
            }
            None => {
                let send = Rc::clone(&send);
                IconButton::new(
                    format!("{key}:send"),
                    self.send_label.clone(),
                    Builtin::Send,
                )
                .swap("send")
                .variant(if can_send {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Ghost
                })
                .disabled(!can_send)
                .on_press(move |s, a| send(s, a))
            }
        };
        let send_btn = action_btn.size(ButtonSize::Compact).build(cx).shrink(0.0);

        // The frame's line is the kit's field focus, for the words only: a button of the
        // toolbar shows its own ring, and the frame stays as it is.
        let typing = cx.focus_within(&field_key);
        let line = FieldLine::new(
            t,
            !self.disabled,
            typing,
            typing && cx.focus_visible(),
            false,
            false,
        )
        // The box eases to its height on its own motion; its line only changes colour.
        .stepped();
        // What the box holds (the send button, the attachments, the toolbar) sits the kit's one
        // inset in from the frame on every side, the frame's corners their radius plus the
        // inset; a chip's remove button sits concentric in its chip. A wider line takes its
        // room from that padding.
        let nest = Inset::of(t);
        let edge = nest.pad(1.0) - line.give();
        // The words are the size of a message's, and start `s3` in from the frame: where the
        // text of a message laid out above the box starts. Beside the send button their line
        // is centred on it.
        let body = t.text.md;
        let text_x = (t.spacing.s3 - nest.gap).max(0.0);
        let text_y = if self.toolbar.is_some() {
            // As far from the top as from the start.
            text_x
        } else {
            ((ButtonSize::Compact.height() - body.line) / 2.0).max(0.0)
        };
        let mut field = text_area(field_key.as_str())
            .label(self.label.clone())
            .value(&self.text)
            .marks(&self.marks)
            .plain()
            .focus_ring(weft::Color::TRANSPARENT)
            .grow(1.0)
            .pad_xy(text_x, text_y)
            .font_size(body.size)
            .line_height(body.line)
            .color(c.text_strong)
            .min_rows(self.min_rows)
            .max_rows(self.max_rows)
            .submit_on_enter(true)
            .disabled(self.disabled);
        if let Some(p) = &self.placeholder {
            field = field.placeholder(p);
        }
        if let Some(paste) = self.paste.clone() {
            field = field.on_paste_text(move |_, pasted| paste(pasted));
        }
        {
            let submit = Rc::clone(&send);
            field = field.on_submit(move |s, a| submit(s, a));
        }
        if let Some(h) = &emit {
            let (edit, marks) = (Rc::clone(h), Rc::clone(h));
            field = field
                .on_change(move |s, a, new: &str| edit(s, a, ComposerEvent::Edit(new.to_string())))
                .on_marks(move |s, a, new: &[Mark]| {
                    marks(s, a, ComposerEvent::Marks(new.to_vec()))
                });
        }
        if let Some(spec) = &self.suggest {
            let mut sg = Suggest::new(
                field_key.as_str(),
                spec.label.clone(),
                spec.empty.clone(),
                spec.triggers.clone(),
                {
                    let source = Rc::clone(&spec.source);
                    move |c| source(c)
                },
            )
            .text(&self.text)
            .marks(&self.marks)
            .state(&self.suggest_state)
            .side(self.suggest_side);
            if let Some(h) = &emit {
                let h = Rc::clone(h);
                sg = sg.on_event(move |s, a, ev| h(s, a, ComposerEvent::Suggest(ev)));
            }
            field = sg.wrap(field, cx);
        }

        let chip_nest = Inset::at(nest.radius, (CHIP_H - CHIP_BUTTON) / 2.0);
        let mut shell = line.on(
            t,
            col()
                .key(key.clone())
                .role(Role::Group)
                .label(self.label.clone())
                .fill(c.raised)
                .radius(nest.outer())
                .pad(edge)
                .gap(t.spacing.s1)
                .clip(),
        );
        if !self.attachments.is_empty() {
            let mut chips = wrap_row()
                .key(format!("{key}:attachments"))
                .gap(t.spacing.s2);
            for att in &self.attachments {
                let disabled = self.disabled;
                let remove: Action<S> = {
                    let (emit, id) = (emit.clone(), att.id.clone());
                    Rc::new(move |s, a| {
                        if disabled {
                            return;
                        }
                        if let Some(h) = &emit {
                            h(s, a, ComposerEvent::Remove(id.clone()));
                        }
                    })
                };
                chips = chips.child(
                    row()
                        .enter(Transition::fade(pop_spring()).scale(0.8))
                        .exit(Transition::fade(quick(t)).scale(0.8))
                        .key(format!("{key}:att:{}", att.id))
                        .role(Role::Group)
                        .label(att.name.clone())
                        .h(CHIP_H)
                        .align(Align::Center)
                        .gap(t.spacing.s1)
                        .pad_start(t.spacing.s2)
                        .pad_end(chip_nest.pad(1.0))
                        .fill(c.sunken)
                        .border(1.0, c.line)
                        .radius(nest.radius)
                        .child(icon(Builtin::File).size(13.0).color(c.text_muted).el())
                        .child(
                            text(att.name.clone())
                                .font_size(t.text.xs.size)
                                .color(c.text_body),
                        )
                        .child(
                            IconButton::new(
                                format!("{key}:att:{}:remove", att.id),
                                format!("{} {}", self.remove_label, att.name),
                                Builtin::Close,
                            )
                            .size(ButtonSize::XSmall)
                            .tone(Tone::Neutral)
                            .disabled(self.disabled)
                            .on_press(move |s, a| remove(s, a))
                            .build(cx)
                            .size(CHIP_BUTTON, CHIP_BUTTON)
                            .radius(chip_nest.radius),
                        ),
                );
            }
            shell = shell.child(chips);
        }
        let shell = match self.toolbar {
            // The text across the whole box, and under it the controls with send at their end.
            Some(controls) => shell.child(row().w_full().child(field)).child(
                row()
                    .key(format!("{key}:toolbar"))
                    .w_full()
                    .align(Align::Center)
                    .gap(t.spacing.s2)
                    .child(controls.grow(1.0).min_w(0.0))
                    .child(send_btn.radius(nest.radius)),
            ),
            None => shell.child(
                row()
                    .w_full()
                    .align(Align::End)
                    .gap(t.spacing.s2)
                    .child(field)
                    .child(send_btn.radius(nest.radius)),
            ),
        };
        eased_height(shell)
    }
}
