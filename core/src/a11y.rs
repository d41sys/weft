//! What the engine tells assistive tools. The runtime builds the tree (`runtime/a11y.rs`)
//! only while a tool is attached; this file holds what that code is made of and what needs no
//! runtime: the props an element can add for these tools (`live`, `expanded`, `selected`), how
//! the nodes are named, the text runs of a field read from its shaped layout, the tracking of
//! live regions, and the tree as data for scripts.
//!
//! Every kept node that matters has a node here, and node ids are made from the kept node's id
//! (`node_id`): they stay the same from frame to frame, which is what lets the runtime send only
//! the nodes that changed. The text runs of a field are the nodes after its own id in the same
//! id space (`run_id`).

use std::collections::HashMap;

use accesskit::{Action, Live as AkLive, Node, NodeId, Role, Toggled, TreeUpdate};
use serde_json::{Map, Value, json};
use weft_edit::grapheme_after;
use weft_text::TextLayout;

use crate::el::{El, Key};

/// How urgently a change of a live region is told to the person.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Live {
    /// Told when the person is not in the middle of something else.
    #[default]
    Polite,
    /// Told at once.
    Assertive,
    /// Never told, though the role would have it so: an alert or a status that is not to speak
    /// (while it is being set up, or because the same words are said another way).
    Off,
}

impl Live {
    pub(crate) fn to_ak(self) -> AkLive {
        match self {
            Live::Off => AkLive::Off,
            Live::Polite => AkLive::Polite,
            Live::Assertive => AkLive::Assertive,
        }
    }
}

/// What an assistive tool can ask of a control that holds a number: a step up, a step down, or
/// a value (a slider's, a stepper's). See `El::on_adjust`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Adjust {
    /// Step the value up by one increment.
    Increment,
    /// Step the value down by one increment.
    Decrement,
    /// The value the tool asks for, as it gave it; the control rounds and limits it.
    Set(f64),
}

/// What an element opens, which a tool says before it is pressed ("menu button").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Popup {
    /// Opens a menu.
    Menu,
    /// Opens a list box.
    ListBox,
    /// Opens a tree view.
    Tree,
    /// Opens a grid.
    Grid,
    /// Opens a dialog.
    Dialog,
}

impl Popup {
    pub(crate) fn to_ak(self) -> accesskit::HasPopup {
        match self {
            Popup::Menu => accesskit::HasPopup::Menu,
            Popup::ListBox => accesskit::HasPopup::Listbox,
            Popup::Tree => accesskit::HasPopup::Tree,
            Popup::Grid => accesskit::HasPopup::Grid,
            Popup::Dialog => accesskit::HasPopup::Dialog,
        }
    }
}

/// How a field offers to finish what is typed in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Autocomplete {
    /// The rest of the word is put in the field, selected.
    Inline,
    /// A list of what could follow is shown.
    List,
    /// Both.
    Both,
}

impl Autocomplete {
    pub(crate) fn to_ak(self) -> accesskit::AutoComplete {
        match self {
            Autocomplete::Inline => accesskit::AutoComplete::Inline,
            Autocomplete::List => accesskit::AutoComplete::List,
            Autocomplete::Both => accesskit::AutoComplete::Both,
        }
    }
}

/// How a column or a row is ordered, as a tool is told it (`El::sort_order`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortOrder {
    /// Sorted in ascending order.
    Ascending,
    /// Sorted in descending order.
    Descending,
    /// Sorted in a way that is neither.
    Other,
}

impl SortOrder {
    pub(crate) fn to_ak(self) -> accesskit::SortDirection {
        match self {
            SortOrder::Ascending => accesskit::SortDirection::Ascending,
            SortOrder::Descending => accesskit::SortDirection::Descending,
            SortOrder::Other => accesskit::SortDirection::Other,
        }
    }
}

/// Which kind of current item an element represents within a set (`El::current_kind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Current {
    /// The current page within a set of pages (navigation bar, pagination).
    Page,
    /// The current step within a multi-step process or stepper.
    Step,
    /// The current location within a breadcrumb or path hierarchy.
    Location,
    /// The current date within a calendar or date grid.
    Date,
    /// The current time within a schedule or time picker.
    Time,
    /// The current item within a general set.
    Item,
}

impl Current {
    pub(crate) fn to_ak(self) -> accesskit::AriaCurrent {
        match self {
            Current::Page => accesskit::AriaCurrent::Page,
            Current::Step => accesskit::AriaCurrent::Step,
            Current::Location => accesskit::AriaCurrent::Location,
            Current::Date => accesskit::AriaCurrent::Date,
            Current::Time => accesskit::AriaCurrent::Time,
            Current::Item => accesskit::AriaCurrent::True,
        }
    }
}

/// What an element says to assistive tools beyond its role, label and handlers.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct A11yProps {
    pub live: Option<Live>,
    pub expanded: Option<bool>,
    pub selected: Option<bool>,
    /// What the value is, in words ("40%", "Tuesday").
    pub value: Option<String>,
    /// The value, its least and most, and the step of a key: `(now, min, max, step)`.
    pub range: Option<(f64, f64, f64, f64)>,
    /// A checkbox that is neither on nor off.
    pub mixed: bool,
    pub invalid: bool,
    pub required: bool,
    /// Things around it are out of reach while it is there.
    pub modal: bool,
    /// The one of its kind that is where the person is: the last crumb of a trail, the active
    /// page, or the active step.
    pub current: Option<Current>,
    pub busy: bool,
    /// The way it runs: `Some(true)` up and down, `Some(false)` left and right.
    pub vertical: Option<bool>,
    /// What more there is to say about it: the help line of a field.
    pub description: Option<String>,
    /// What it is called as a kind of thing when the role's name is not enough ("message").
    pub role_description: Option<String>,
    /// What it opens.
    pub popup: Option<Popup>,
    /// How it offers to finish what is typed.
    pub autocomplete: Option<Autocomplete>,
    /// The level of a heading (1 to 6), or of an item in a tree.
    pub level: Option<u8>,
    /// How many rows and columns a grid has in all (rows not built included), from 0.
    pub grid: Option<(usize, usize)>,
    /// The place of a row in its grid and of a cell in its row, from 0. A row of a `list` that
    /// is a grid has its row's place from the list.
    pub row_index: Option<usize>,
    pub column_index: Option<usize>,
    /// The place of an item among its siblings, from 0, and how many there are: for an item of a
    /// tree, whose siblings are not the rows of the list around it. It wins over the place a
    /// `list` tells.
    pub position: Option<(usize, usize)>,
    pub sort: Option<SortOrder>,
    /// More than one of the items can be chosen.
    pub multiselectable: bool,
    /// The element of a group that has the focus for the person while the group has the real
    /// one: a row of a grid.
    pub active: Option<Key>,
    /// Left out of what the tools are given, with everything in it.
    pub hidden: bool,
    /// The elements, by key, that this one controls, is named by and is described by.
    pub controls: Vec<Key>,
    pub labelled_by: Vec<Key>,
    pub described_by: Vec<Key>,
    /// The names of the custom actions, which `Props::on_custom` has the handlers of.
    pub actions: Vec<String>,
    /// A disabled element that Tab still reaches, so that a person hears it is there.
    pub focus_disabled: bool,
}

impl<S> El<S> {
    /// Makes the element a live region: when what it says changes, the change is told to the
    /// person, as `live` asks, without the focus moving. An element with children is read
    /// block by block (each child is a block): a block is told when the next one begins, and the
    /// last one when it has stopped changing for a moment (see `Runtime::a11y_delay`), so a reply
    /// that grows letter by letter is told by its paragraphs, not by its letters. A text is one
    /// block. What is there when the tools attach is not told.
    #[track_caller]
    pub fn live(mut self, live: Live) -> Self {
        self.p().a11y.live = Some(live);
        self
    }

    /// The element opens something and it is open (`true`) or closed (`false`): a disclosure,
    /// a menu button. Pressing it is also what the tools' expand and collapse do.
    #[track_caller]
    pub fn expanded(mut self, on: bool) -> Self {
        self.p().a11y.expanded = Some(on);
        self
    }

    /// The element is one of several that can be chosen, and is (`true`) or is not (`false`).
    #[track_caller]
    pub fn selected(mut self, on: bool) -> Self {
        self.p().a11y.selected = Some(on);
        self
    }

    /// What the value of the element is in words ("40%", "Low"), which a tool says after its
    /// name. For a number the tool can also step, give `range`.
    #[track_caller]
    pub fn value_text(mut self, words: impl Into<String>) -> Self {
        self.p().a11y.value = Some(words.into());
        self
    }

    /// The number the element holds, its least and most, and how far a key moves it, for a
    /// slider, a progress bar or a splitter. A tool reads it as a number as well as in
    /// `value_text`.
    #[track_caller]
    pub fn range(mut self, now: f64, min: f64, max: f64, step: f64) -> Self {
        self.p().a11y.range = Some((now, min, max, step));
        self
    }

    /// A checkbox that is neither on nor off (some of what it stands for is on).
    #[track_caller]
    pub fn mixed(mut self) -> Self {
        self.p().a11y.mixed = true;
        self
    }

    /// What was entered is not accepted.
    #[track_caller]
    pub fn invalid(mut self, on: bool) -> Self {
        self.p().a11y.invalid = on;
        self
    }

    /// The person has to give an answer.
    #[track_caller]
    pub fn required(mut self, on: bool) -> Self {
        self.p().a11y.required = on;
        self
    }

    /// The element holds the person until it is answered: a dialog.
    #[track_caller]
    pub fn modal(mut self) -> Self {
        self.p().a11y.modal = true;
        self
    }

    /// The one of its set that is where the person is (defaults to [`Current::Page`]).
    ///
    /// Use [`El::current_kind`] when a more specific kind such as [`Current::Step`] or
    /// [`Current::Location`] applies.
    #[track_caller]
    pub fn current(mut self) -> Self {
        self.p().a11y.current = Some(Current::Page);
        self
    }

    /// Marks the element as the current item of `kind` within its set (for example,
    /// [`Current::Step`] in a stepper or [`Current::Location`] in a breadcrumb trail).
    #[track_caller]
    pub fn current_kind(mut self, kind: Current) -> Self {
        self.p().a11y.current = Some(kind);
        self
    }

    /// It is working and what it holds is not final.
    #[track_caller]
    pub fn busy(mut self, on: bool) -> Self {
        self.p().a11y.busy = on;
        self
    }

    /// Which way a slider, a splitter or a list runs: `true` up and down.
    #[track_caller]
    pub fn vertical(mut self, on: bool) -> Self {
        self.p().a11y.vertical = Some(on);
        self
    }

    /// What more there is to know about the element, told after its name and role: a field's
    /// help line or its error.
    #[track_caller]
    pub fn describe(mut self, words: impl Into<String>) -> Self {
        self.p().a11y.description = Some(words.into());
        self
    }

    /// What kind of thing the element is, in words, where the role's own is too general: a
    /// tool says it in place of the role ("message", "card").
    #[track_caller]
    pub fn role_description(mut self, words: impl Into<String>) -> Self {
        self.p().a11y.role_description = Some(words.into());
        self
    }

    /// The element opens something of this kind when it is pressed.
    #[track_caller]
    pub fn has_popup(mut self, popup: Popup) -> Self {
        self.p().a11y.popup = Some(popup);
        self
    }

    /// How a text field offers to finish what is typed.
    #[track_caller]
    pub fn autocomplete(mut self, how: Autocomplete) -> Self {
        self.p().a11y.autocomplete = Some(how);
        self
    }

    /// The element is a heading of this level, 1 (the largest) to 6. A heading with no level
    /// is told as level 2.
    #[track_caller]
    pub fn heading_level(mut self, level: u8) -> Self {
        let p = self.p();
        p.role = Some(crate::el::Role::Heading);
        p.a11y.level = Some(level.clamp(1, 6));
        self
    }

    /// How many rows and columns the grid has in all, which may be more than are built (a
    /// `list` of rows has only those in view). A tool says "row 4 of 100000".
    #[track_caller]
    pub fn a11y_grid(mut self, rows: usize, columns: usize) -> Self {
        self.p().a11y.grid = Some((rows, columns));
        self
    }

    /// The place of a row in its grid (from 0, a header row counted), for a row that is not
    /// one of the rows of a `list` (which tell theirs).
    #[track_caller]
    pub fn a11y_row_index(mut self, index: usize) -> Self {
        self.p().a11y.row_index = Some(index);
        self
    }

    /// The column a cell is in (from 0), for a tool that says "column 3".
    #[track_caller]
    pub fn a11y_column_index(mut self, index: usize) -> Self {
        self.p().a11y.column_index = Some(index);
        self
    }

    /// The place of the element among its siblings (from 0) and how many there are, for an
    /// item of a tree.
    #[track_caller]
    pub fn a11y_position(mut self, index: usize, of: usize) -> Self {
        self.p().a11y.position = Some((index, of));
        self
    }

    /// The level of an item of a tree: 1 for the items at the top.
    #[track_caller]
    pub fn tree_level(mut self, level: u8) -> Self {
        self.p().a11y.level = Some(level.max(1));
        self
    }

    /// The header of a column or a row that the data is sorted by, and how.
    #[track_caller]
    pub fn sort_order(mut self, order: SortOrder) -> Self {
        self.p().a11y.sort = Some(order);
        self
    }

    /// More than one of the items of the list, tree or grid can be chosen.
    #[track_caller]
    pub fn multiselectable(mut self) -> Self {
        self.p().a11y.multiselectable = true;
        self
    }

    /// The element with this key is the one of this group the person is on, though the focus is
    /// on the group itself (the active row of a grid that is not built row by row for the
    /// focus). Nothing is said when the element is not built.
    #[track_caller]
    pub fn active_descendant(mut self, key: impl Into<Key>) -> Self {
        self.p().a11y.active = Some(key.into());
        self
    }

    /// Leaves the element, and what is in it, out of what assistive tools are given: it is
    /// drawn and heard by the pointer, but a screen reader does not say it. For what is there to
    /// look at and says nothing new (a drawing that repeats the text beside it).
    #[track_caller]
    pub fn a11y_hidden(mut self, on: bool) -> Self {
        self.p().a11y.hidden = on;
        self
    }

    /// The element controls the one with this key (a tab its panel, a button the list it
    /// opens). It may be said again for each.
    #[track_caller]
    pub fn controls(mut self, key: impl Into<Key>) -> Self {
        self.p().a11y.controls.push(key.into());
        self
    }

    /// The element is named by the one with this key, which stays where it is, text for a
    /// field drawn beside it. It may be said again for each. A `label` on the element wins.
    #[track_caller]
    pub fn labelled_by(mut self, key: impl Into<Key>) -> Self {
        self.p().a11y.labelled_by.push(key.into());
        self
    }

    /// The element is described by the one with this key: the help line under a field. It may
    /// be said again for each.
    #[track_caller]
    pub fn described_by(mut self, key: impl Into<Key>) -> Self {
        self.p().a11y.described_by.push(key.into());
        self
    }

    /// A disabled element that Tab and a tool's focus request still reach, so that a person
    /// finds a control that is there and hears why they cannot use it (`describe`). It takes no
    /// press and none of what is in it does.
    #[track_caller]
    pub fn focus_when_disabled(mut self) -> Self {
        let p = self.p();
        p.focusable = true;
        p.a11y.focus_disabled = true;
        self
    }
}

impl<S: 'static> El<S> {
    /// A custom action assistive tools offer on this element (VoiceOver's Actions rotor,
    /// TalkBack's actions menu). `name` is what the person hears; `handler` runs when they
    /// choose it.
    #[track_caller]
    pub fn a11y_action(self, name: impl Into<String>, handler: impl Fn(&mut S) + 'static) -> Self {
        self.a11y_action_with(name, move |s, _| handler(s))
    }

    /// `a11y_action`, with the window to act on as the second argument.
    #[track_caller]
    pub fn a11y_action_with(
        mut self,
        name: impl Into<String>,
        handler: impl Fn(&mut S, &mut crate::Act) + 'static,
    ) -> Self {
        let p = self.p();
        p.a11y.actions.push(name.into());
        p.on_custom.push(std::rc::Rc::new(move |s, a| {
            handler(crate::el::downcast_mut::<S>(s), a)
        }));
        self
    }

    /// What an assistive tool's increment, decrement and set-value do to the element, which
    /// holds a number (it names a `range`). The handler is to change the app's state the way
    /// the arrow keys do.
    #[track_caller]
    pub fn on_adjust(self, handler: impl Fn(&mut S, Adjust) + 'static) -> Self {
        self.on_adjust_with(move |s, _, adjust| handler(s, adjust))
    }

    /// `on_adjust`, with the window to act on as the second argument.
    #[track_caller]
    pub fn on_adjust_with(
        mut self,
        handler: impl Fn(&mut S, &mut crate::Act, Adjust) + 'static,
    ) -> Self {
        self.p().on_adjust = Some(std::rc::Rc::new(move |s, a, adj| {
            handler(crate::el::downcast_mut::<S>(s), a, adj)
        }));
        self
    }

    /// What an assistive tool's expand and collapse do to an element that says it is `expanded`:
    /// the handler is told whether the tool asks for it to open (`true`) or close. Without it
    /// they press the element, which is right for a button that opens and closes; an item of a
    /// tree that a press chooses needs this.
    #[track_caller]
    pub fn on_expand(self, handler: impl Fn(&mut S, bool) + 'static) -> Self {
        self.on_expand_with(move |s, _, open| handler(s, open))
    }

    /// `on_expand`, with the window to act on as the second argument.
    #[track_caller]
    pub fn on_expand_with(
        mut self,
        handler: impl Fn(&mut S, &mut crate::Act, bool) + 'static,
    ) -> Self {
        self.p().on_expand = Some(std::rc::Rc::new(move |s, a, open| {
            handler(crate::el::downcast_mut::<S>(s), a, open)
        }));
        self
    }
}

// ---- Ids ----

/// The root of the tree: the window.
pub(crate) const ROOT: NodeId = NodeId(0);

const SLOT_BITS: u32 = 24;
/// The most text runs a field has.
const MAX_RUNS: usize = (1 << SLOT_BITS) - 2;

/// Announcements are nodes with ids from here.
const ANNOUNCE: u64 = 1 << 62;

pub(crate) fn node_id(kept: u64) -> NodeId {
    NodeId(kept << SLOT_BITS)
}

/// The node of text run `k` of the field with kept id `kept`.
pub(crate) fn run_id(kept: u64, k: usize) -> NodeId {
    NodeId(kept << SLOT_BITS | (k.min(MAX_RUNS) as u64 + 1))
}

/// The kept id a node id is made from, and which run of it it is (`None` for the node itself).
pub(crate) fn split_id(id: NodeId) -> (u64, Option<usize>) {
    let slot = id.0 & ((1 << SLOT_BITS) - 1);
    (id.0 >> SLOT_BITS, slot.checked_sub(1).map(|s| s as usize))
}

pub(crate) fn announce_id(n: u64) -> NodeId {
    NodeId(ANNOUNCE + n)
}

/// What was told, in order, in an update: the priority and the text.
pub fn announced(update: &TreeUpdate) -> Vec<(Live, String)> {
    let mut found: Vec<(u64, Live, String)> = update
        .nodes
        .iter()
        .filter(|(id, _)| id.0 >= ANNOUNCE)
        .map(|(id, n)| {
            let live = if n.live() == Some(AkLive::Assertive) {
                Live::Assertive
            } else {
                Live::Polite
            };
            (id.0, live, n.value().unwrap_or_default().to_string())
        })
        .collect();
    found.sort_by_key(|f| f.0);
    found.into_iter().map(|(_, l, t)| (l, t)).collect()
}

// ---- State ----

/// What the runtime keeps for the tool that is attached.
pub(crate) struct State {
    pub active: bool,
    /// The tool has had the whole tree: updates are the nodes that changed since.
    pub initialized: bool,
    /// Something that can change the tree happened since it was last built.
    pub stale: bool,
    /// What the tool has, by id.
    pub sent: HashMap<NodeId, Node>,
    pub keys: HashMap<NodeId, String>,
    pub focus: NodeId,
    /// Live regions, by kept id.
    pub tracks: HashMap<u64, Track>,
    /// Told, and not yet in an update.
    pub queue: Vec<(Live, String)>,
    /// Announcements made so far: the next one's number.
    pub made: u64,
    /// The announcement nodes the tool has, to be taken out by the next update.
    pub showing: Vec<NodeId>,
}

impl Default for State {
    fn default() -> State {
        State {
            active: false,
            initialized: false,
            stale: false,
            sent: HashMap::new(),
            keys: HashMap::new(),
            focus: ROOT,
            tracks: HashMap::new(),
            queue: Vec::new(),
            made: 0,
            showing: Vec::new(),
        }
    }
}

impl State {
    /// Forgets what the tool had: the next update is the whole tree.
    pub(crate) fn reset(&mut self) {
        self.initialized = false;
        self.sent.clear();
        self.keys.clear();
        self.focus = ROOT;
        self.showing.clear();
        self.stale = true;
    }
}

// ---- Text runs ----

/// Where the letters of a run are, from the layout.
pub(crate) struct Geom {
    /// The line's box, from the layout's top left.
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// Where each character starts and how wide it is, from `x`.
    pub starts: Vec<f32>,
    pub widths: Vec<f32>,
}

/// One line of a field's text, as the tools read it: its bytes, and for each character (a
/// grapheme, the unit a person selects) its length in bytes, where it is, and where words begin.
pub(crate) struct Run {
    pub start: usize,
    pub end: usize,
    pub lengths: Vec<u8>,
    /// Where words begin, as the tools count them: in a byte, so only those in the first 256
    /// characters of a line are told.
    pub words: Vec<u8>,
    pub geom: Option<Geom>,
}

impl Run {
    /// The byte where character `n` of the run starts (`n` may be the number of characters).
    fn offset(&self, n: usize) -> usize {
        self.start
            + self
                .lengths
                .iter()
                .take(n)
                .map(|&l| usize::from(l))
                .sum::<usize>()
    }
}

/// The runs of `text`, one for each line of `layout`: a line takes the bytes up to the next
/// line's start, so a hard break ends the run it follows, as the tools expect. A text with no
/// layout (or one made for other text) is one run with no places.
pub(crate) fn runs(text: &str, layout: Option<&TextLayout>) -> Vec<Run> {
    let layout = layout.filter(|l| l.text_len == text.len() && !l.lines.is_empty());
    let spans: Vec<(usize, usize)> = match layout {
        Some(l) => (0..l.lines.len().min(MAX_RUNS))
            .map(|k| {
                let start = if k == 0 {
                    0
                } else {
                    l.lines[k].range.start.min(text.len())
                };
                let end = match l.lines.get(k + 1) {
                    Some(next) if k + 1 < MAX_RUNS => next.range.start.min(text.len()),
                    _ => text.len(),
                };
                (start, end.max(start))
            })
            .collect(),
        None => vec![(0, text.len())],
    };
    // A word begins at the start of a paragraph, and at the first letter after a space.
    let mut paragraph_start = true;
    let mut after_space = true;
    spans
        .into_iter()
        .enumerate()
        .map(|(k, (start, end))| {
            let stops = layout.map(|l| l.caret_stops(k)).unwrap_or_default();
            let line = layout.map(|l| &l.lines[k]);
            let x_at = |off: usize| {
                let i = stops.partition_point(|s| s.0 <= off);
                stops.get(i.saturating_sub(1)).map_or(0.0, |s| s.1)
            };
            let left = line.map_or(0.0, |l| l.x);
            let line_end = line.map_or(end, |l| l.range.end);
            let mut lengths = Vec::new();
            let mut words = Vec::new();
            let mut starts = Vec::new();
            let mut widths = Vec::new();
            let mut at = start;
            while at < end {
                let next = match grapheme_after(text, at).min(end) {
                    n if n > at => n,
                    _ => end,
                };
                let first = text[at..].chars().next();
                let space = first.is_some_and(char::is_whitespace);
                if (paragraph_start || (after_space && !space))
                    && let Ok(w) = u8::try_from(lengths.len())
                {
                    words.push(w);
                }
                paragraph_start = first == Some('\n');
                after_space = space;
                let (x, w) = if at < line_end {
                    let x = x_at(at);
                    (x - left, (x_at(next.min(line_end)) - x).abs())
                } else {
                    (x_at(line_end) - left, 0.0)
                };
                // A length is a byte, so a cluster longer than that is split between letters.
                let mut from = at;
                while from < next {
                    let mut to = from;
                    for c in text[from..next].chars() {
                        if to - from + c.len_utf8() > usize::from(u8::MAX) {
                            break;
                        }
                        to += c.len_utf8();
                    }
                    lengths.push((to - from) as u8);
                    let first_piece = from == at;
                    starts.push(x);
                    widths.push(if first_piece { w } else { 0.0 });
                    from = to;
                }
                at = next;
            }
            let geom = line.map(|l| Geom {
                x: l.x,
                y: l.y,
                w: l.width,
                h: l.height,
                starts,
                widths,
            });
            Run {
                start,
                end,
                lengths,
                words,
                geom,
            }
        })
        .collect()
}

/// Where the byte `at` of the text is, as the run it is in and the number of characters before
/// it in the run.
pub(crate) fn locate(runs: &[Run], at: usize) -> (usize, usize) {
    let k = runs.partition_point(|r| r.start <= at).saturating_sub(1);
    let Some(run) = runs.get(k) else {
        return (0, 0);
    };
    let mut pos = run.start;
    let mut n = 0;
    for &len in &run.lengths {
        if pos >= at {
            break;
        }
        pos += usize::from(len);
        n += 1;
    }
    (k, n)
}

/// The byte of character `n` of run `k`: the inverse of `locate`.
pub(crate) fn byte_of(runs: &[Run], k: usize, n: usize) -> Option<usize> {
    let run = runs.get(k)?;
    (n <= run.lengths.len()).then(|| run.offset(n))
}

// ---- Live regions ----

/// How long, on the runtime's clock, the last block of a live region has to stay as it is
/// before it is told.
pub(crate) const QUIET: f64 = 0.6;

/// What is known of a live region: which of its blocks were told, and how the last one is
/// doing.
pub(crate) struct Track {
    /// What each of `blocks` said when it was last told; empty for one that was not told yet.
    said: Vec<String>,
    blocks: Vec<String>,
    /// The last block as of the last look, and since when it has been so.
    last: String,
    quiet_since: f64,
    pending: bool,
    /// Told as soon as it changes, with no wait for it to settle: a region that is live by its
    /// role (an alert or a status) says something whole each time, not something that grows.
    immediate: bool,
    live: Live,
}

/// What the tools hear for a block that grew from what they heard: only the new part when it
/// begins or follows a space, else the whole block.
fn told(said: &str, now: &str) -> String {
    let rest = now.strip_prefix(said).filter(|r| !r.is_empty());
    match rest {
        Some(r)
            if !said.is_empty()
                && (said.ends_with(char::is_whitespace) || r.starts_with(char::is_whitespace)) =>
        {
            r.trim().to_string()
        }
        _ => now.trim().to_string(),
    }
}

/// What was told of each block of `now`, where the region said `was` at the last look and `said`
/// was told of those. Blocks may have come or gone anywhere, so a block is found again by its
/// text; one that is in the place of a block that is no longer there is that block, changed.
fn carried(was: &[String], mut said: Vec<String>, now: &[String]) -> Vec<String> {
    let head = was.iter().zip(now).take_while(|(a, b)| a == b).count();
    let tail = was[head..]
        .iter()
        .rev()
        .zip(now[head..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let (was_end, now_end) = (was.len() - tail, now.len() - tail);
    let mut out = Vec::with_capacity(now.len());
    out.extend(said[..head].iter_mut().map(std::mem::take));
    let mut at = head;
    for (k, b) in now[..now_end].iter().enumerate().skip(head) {
        let left = &was[at..was_end];
        let same = left.iter().position(|old| old == b);
        let changed = || {
            let old = left.first()?;
            (!now[k + 1..now_end].contains(old)).then_some(0)
        };
        out.push(match same.or_else(changed) {
            Some(skip) => {
                at += skip + 1;
                std::mem::take(&mut said[at - 1])
            }
            None => String::new(),
        });
    }
    out.extend(said[was_end..].iter_mut().map(std::mem::take));
    out
}

impl Track {
    /// A region seen for the first time: what it says now is not told.
    pub(crate) fn new(blocks: Vec<String>, live: Live, clock: f64) -> Track {
        Track {
            said: blocks.clone(),
            last: blocks.last().cloned().unwrap_or_default(),
            blocks,
            quiet_since: clock,
            pending: false,
            immediate: false,
            live,
        }
    }

    /// A region that came while the tool was listening, an alert or a status: everything it
    /// says is told now, block by block, with no wait for it to stop changing.
    pub(crate) fn appeared(
        blocks: &[String],
        live: Live,
        clock: f64,
        out: &mut Vec<(Live, String)>,
    ) -> Track {
        for b in blocks {
            let text = b.trim();
            if !text.is_empty() {
                out.push((live, text.to_string()));
            }
        }
        let mut track = Track::new(blocks.to_vec(), live, clock);
        track.immediate = true;
        track
    }

    /// Makes the region told as soon as it changes (see `immediate`).
    pub(crate) fn set_immediate(&mut self, on: bool) {
        self.immediate = on;
    }

    /// The region says `blocks` now. Blocks that another follows are told at once; the last one
    /// waits for `QUIET` (see `tick`).
    pub(crate) fn observe(
        &mut self,
        blocks: Vec<String>,
        live: Live,
        clock: f64,
        out: &mut Vec<(Live, String)>,
    ) {
        self.live = live;
        self.pending = false;
        self.said = carried(&self.blocks, std::mem::take(&mut self.said), &blocks);
        for (i, b) in blocks.iter().enumerate() {
            if self.said[i] == *b {
                continue;
            }
            if self.immediate || i + 1 < blocks.len() {
                let text = if self.immediate {
                    b.trim().to_string()
                } else {
                    told(&self.said[i], b)
                };
                self.said[i].clone_from(b);
                if !text.is_empty() {
                    out.push((live, text));
                }
            } else {
                self.pending = true;
            }
        }
        let last = blocks.last().cloned().unwrap_or_default();
        if last != self.last {
            self.last = last;
            self.quiet_since = clock;
        }
        self.blocks = blocks;
    }

    /// The clock is `clock`: the last block is told when it has been still for `QUIET`.
    pub(crate) fn tick(&mut self, clock: f64, out: &mut Vec<(Live, String)>) {
        if !self.pending || clock - self.quiet_since < QUIET {
            return;
        }
        self.pending = false;
        let Some(b) = self.blocks.last() else { return };
        let i = self.blocks.len() - 1;
        let text = told(&self.said[i], b);
        self.said[i].clone_from(b);
        if !text.is_empty() {
            out.push((self.live, text));
        }
    }

    /// Seconds on the clock until the last block is told, when it waits.
    pub(crate) fn due(&self, clock: f64) -> Option<f32> {
        self.pending
            .then(|| (self.quiet_since + QUIET - clock).max(0.0) as f32)
    }
}

// ---- The tree as data ----

fn kebab(role: Role) -> String {
    let name = format!("{role:?}");
    let mut out = String::with_capacity(name.len() + 2);
    for (i, c) in name.chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            out.push('-');
        }
        out.extend(c.to_lowercase());
    }
    out
}

const ACTIONS: [(Action, &str); 15] = [
    (Action::Click, "click"),
    (Action::Focus, "focus"),
    (Action::Expand, "expand"),
    (Action::Collapse, "collapse"),
    (Action::ScrollIntoView, "scroll-into-view"),
    (Action::ScrollUp, "scroll-up"),
    (Action::ScrollDown, "scroll-down"),
    (Action::ScrollLeft, "scroll-left"),
    (Action::ScrollRight, "scroll-right"),
    (Action::SetValue, "set-value"),
    (Action::Increment, "increment"),
    (Action::Decrement, "decrement"),
    (Action::ReplaceSelectedText, "replace-selected-text"),
    (Action::SetTextSelection, "set-text-selection"),
    (Action::CustomAction, "custom-action"),
];

/// The states of a node that a person would be told, in alphabetical order.
fn states(node: &Node, focused: bool) -> Vec<&'static str> {
    let mut out = Vec::new();
    match node.toggled() {
        Some(Toggled::True) => out.push("checked"),
        Some(Toggled::Mixed) => out.push("mixed"),
        Some(Toggled::False) => out.push("unchecked"),
        None => {}
    }
    match node.is_expanded() {
        Some(true) => out.push("expanded"),
        Some(false) => out.push("collapsed"),
        None => {}
    }
    if node.is_busy() {
        out.push("busy");
    }
    if node.is_hidden() {
        out.push("hidden");
    }
    if matches!(node.aria_current(), Some(c) if c != accesskit::AriaCurrent::False) {
        out.push("current");
    }
    if node.is_disabled() {
        out.push("disabled");
    }
    if node.invalid().is_some() {
        out.push("invalid");
    }
    if node.is_modal() {
        out.push("modal");
    }
    if node.is_required() {
        out.push("required");
    }
    if node.is_multiselectable() {
        out.push("multiselectable");
    }
    if node.orientation() == Some(accesskit::Orientation::Vertical) {
        out.push("vertical");
    }
    if focused {
        out.push("focused");
    }
    if node.role() == Role::MultilineTextInput {
        out.push("multiline");
    }
    if node.is_read_only() {
        out.push("read-only");
    }
    if node.is_selected() == Some(true) {
        out.push("selected");
    }
    out.sort_unstable();
    out
}

fn round(v: f32) -> f64 {
    (f64::from(v) * 100.0).round() / 100.0
}

/// The tree the tool has, from the root, as data. Bounds are in logical px.
pub(crate) fn dump(
    sent: &HashMap<NodeId, Node>,
    keys: &HashMap<NodeId, String>,
    focus: NodeId,
    scale: f32,
) -> Value {
    fn go(
        id: NodeId,
        sent: &HashMap<NodeId, Node>,
        keys: &HashMap<NodeId, String>,
        focus: NodeId,
        scale: f64,
    ) -> Value {
        let Some(node) = sent.get(&id) else {
            return Value::Null;
        };
        let mut o = fields(id, node, keys, focus, scale);
        let mut kids = Vec::with_capacity(node.children().len());
        for &c in node.children() {
            kids.push(go(c, sent, keys, focus, scale));
        }
        if !kids.is_empty() {
            o.insert("children".into(), Value::Array(kids));
        }
        Value::Object(o)
    }
    /// What `go` writes of the node `id` but its children. Out of `go`, which recurses: a debug
    /// build keeps a slot in the frame for every value made here.
    #[inline(never)]
    fn fields(
        id: NodeId,
        node: &Node,
        keys: &HashMap<NodeId, String>,
        focus: NodeId,
        scale: f64,
    ) -> Map<String, Value> {
        let mut o = Map::new();
        o.insert("id".into(), json!(id.0));
        o.insert("role".into(), json!(kebab(node.role())));
        if let Some(k) = keys.get(&id) {
            o.insert("key".into(), json!(k));
        }
        if node.role() == Role::Label {
            o.insert("name".into(), json!(node.value().unwrap_or_default()));
        } else {
            if let Some(l) = node.label() {
                o.insert("name".into(), json!(l));
            }
            if let Some(v) = node.value() {
                o.insert("value".into(), json!(v));
            }
        }
        if let Some(p) = node.placeholder() {
            o.insert("placeholder".into(), json!(p));
        }
        if let Some(u) = node.url() {
            o.insert("url".into(), json!(u));
        }
        if let Some(d) = node.description() {
            o.insert("description".into(), json!(d));
        }
        if let Some(d) = node.role_description() {
            o.insert("role_description".into(), json!(d));
        }
        if let Some(p) = node.has_popup() {
            o.insert("popup".into(), json!(format!("{p:?}").to_lowercase()));
        }
        if let Some(a) = node.auto_complete() {
            o.insert(
                "autocomplete".into(),
                json!(format!("{a:?}").to_lowercase()),
            );
        }
        if let Some(l) = node.level() {
            o.insert("level".into(), json!(l));
        }
        for (name, ids) in [
            ("controls", node.controls()),
            ("labelled_by", node.labelled_by()),
            ("described_by", node.described_by()),
        ] {
            if !ids.is_empty() {
                let named: Vec<&String> = ids.iter().filter_map(|i| keys.get(i)).collect();
                o.insert(name.into(), json!(named));
            }
        }
        let custom = node.custom_actions();
        if !custom.is_empty() {
            let names: Vec<&str> = custom.iter().map(|c| c.description.as_str()).collect();
            o.insert("custom_actions".into(), json!(names));
        }
        for (name, v) in [
            ("now", node.numeric_value()),
            ("min", node.min_numeric_value()),
            ("max", node.max_numeric_value()),
            ("step", node.numeric_value_step()),
        ] {
            if let Some(v) = v {
                o.insert(name.into(), json!(v));
            }
        }
        o.insert("states".into(), json!(states(node, id == focus)));
        if let Some(n) = node.size_of_set() {
            o.insert("set_size".into(), json!(n));
        }
        if let Some(p) = node.position_in_set() {
            // Counted from 1, as it is spoken.
            o.insert("position".into(), json!(p.saturating_add(1)));
        }
        // Places in a grid are counted from 1 too.
        if let Some(n) = node.row_index() {
            o.insert("row_index".into(), json!(n.saturating_add(1)));
        }
        if let Some(n) = node.column_index() {
            o.insert("column_index".into(), json!(n.saturating_add(1)));
        }
        if let Some(n) = node.row_count() {
            o.insert("row_count".into(), json!(n));
        }
        if let Some(n) = node.column_count() {
            o.insert("column_count".into(), json!(n));
        }
        if let Some(d) = node.sort_direction() {
            o.insert("sort".into(), json!(format!("{d:?}").to_lowercase()));
        }
        if let Some(id) = node.active_descendant()
            && let Some(k) = keys.get(&id)
        {
            o.insert("active".into(), json!(k));
        }
        if let Some(c) = node.aria_current()
            && c != accesskit::AriaCurrent::False
        {
            let kind = match c {
                accesskit::AriaCurrent::True => "item",
                accesskit::AriaCurrent::Page => "page",
                accesskit::AriaCurrent::Step => "step",
                accesskit::AriaCurrent::Location => "location",
                accesskit::AriaCurrent::Date => "date",
                accesskit::AriaCurrent::Time => "time",
                accesskit::AriaCurrent::False => unreachable!(),
            };
            o.insert("current".into(), json!(kind));
        }
        if let Some(b) = node.bounds() {
            o.insert(
                "bounds".into(),
                json!({
                    "x": round((b.x0 / scale) as f32),
                    "y": round((b.y0 / scale) as f32),
                    "w": round(((b.x1 - b.x0) / scale) as f32),
                    "h": round(((b.y1 - b.y0) / scale) as f32),
                }),
            );
        }
        let actions: Vec<&str> = ACTIONS
            .iter()
            .filter(|(a, _)| node.supports_action(*a))
            .map(|(_, n)| *n)
            .collect();
        o.insert("actions".into(), json!(actions));
        if node.role() == Role::TextRun {
            o.insert("lengths".into(), json!(node.character_lengths()));
            o.insert("words".into(), json!(node.word_starts()));
            if let Some(p) = node.character_positions() {
                let p: Vec<f64> = p.iter().map(|&v| round(v / scale as f32)).collect();
                o.insert("positions".into(), json!(p));
            }
            if let Some(w) = node.character_widths() {
                let w: Vec<f64> = w.iter().map(|&v| round(v / scale as f32)).collect();
                o.insert("widths".into(), json!(w));
            }
        }
        if let Some(s) = node.text_selection() {
            let at = |p: &accesskit::TextPosition| {
                json!([split_id(p.node).1.unwrap_or(0), p.character_index])
            };
            o.insert(
                "selection".into(),
                json!({ "anchor": at(&s.anchor), "focus": at(&s.focus) }),
            );
        }
        o
    }
    go(ROOT, sent, keys, focus, f64::from(scale))
}

/// The fields `expect-a11y` reads.
pub(crate) const FIELDS: &str = "role name value description states actions set_size position row_index column_index row_count column_count \
     now min max step level x y w h role_description popup autocomplete sort active current controls labelled_by described_by custom_actions";

fn find<'a>(node: &'a Value, key: &str) -> Option<&'a Value> {
    if node.get("key").and_then(Value::as_str) == Some(key) {
        return Some(node);
    }
    node.get("children")?
        .as_array()?
        .iter()
        .find_map(|c| find(c, key))
}

/// Checks one thing of the node with `key` in `tree` (see `dump`): `op` is `=`, `!=`, `<`, `>`
/// or `contains` (for `states` and `actions`, whether the list has the item; for the others,
/// whether the text does).
pub(crate) fn check(
    tree: &Value,
    key: &str,
    field: &str,
    op: &str,
    want: &str,
) -> Result<(), String> {
    let node = find(tree, key)
        .ok_or_else(|| format!("no node of the accessibility tree has the key `{key}`"))?;
    let text = |name: &str| {
        node.get(name)
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string()
    };
    let list = |name: &str| -> Vec<String> {
        node.get(name)
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(String::from)
                    .collect()
            })
            .unwrap_or_default()
    };
    let bound = |name: &str| node["bounds"][name].as_f64();
    let number = match field {
        "set_size" | "position" | "row_index" | "column_index" | "row_count" | "column_count" => {
            Some(node.get(field).and_then(Value::as_f64))
        }
        "now" | "min" | "max" | "step" | "level" => Some(node.get(field).and_then(Value::as_f64)),
        "x" | "y" | "w" | "h" => Some(bound(field)),
        _ => None,
    };
    let (ok, actual) = if let Some(actual) = number {
        let w: f64 = want
            .parse()
            .map_err(|_| format!("`{field}` is a number, got `{want}`"))?;
        let a = actual.unwrap_or(f64::NAN);
        let ok = match op {
            "=" => (a - w).abs() < 0.005,
            "!=" => (a - w).abs() >= 0.005 || a.is_nan(),
            "<" => a < w,
            ">" => a > w,
            _ => return Err(format!("`{op}` is not for the number `{field}`")),
        };
        (
            ok,
            if a.is_nan() {
                "none".into()
            } else {
                format!("{a}")
            },
        )
    } else {
        let (joined, items) = match field {
            "states" | "actions" | "controls" | "labelled_by" | "described_by"
            | "custom_actions" => (list(field).join(","), Some(list(field))),
            "role" | "name" | "value" | "description" | "role_description" | "popup"
            | "autocomplete" | "sort" | "active" | "current" => (text(field), None),
            other => return Err(format!("`{other}` is not a field; the fields are {FIELDS}")),
        };
        let ok = match (op, &items) {
            ("=", _) => joined == want,
            ("!=", _) => joined != want,
            ("contains", Some(items)) => items.iter().any(|i| i == want),
            ("contains", None) => joined.contains(want),
            _ => return Err(format!("`{op}` is for numbers; `{field}` is not one")),
        };
        (ok, format!("{joined:?}"))
    };
    if ok {
        Ok(())
    } else {
        Err(format!(
            "expected {key}.{field} {op} {want:?}, but it is {actual}"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn track_observe_updates_leading_block_without_reannouncing_trailing_blocks() {
        let mut track = Track::new(
            vec!["alpha".into(), "beta".into(), "gamma".into()],
            Live::Polite,
            0.0,
        );
        let mut out = Vec::new();
        track.observe(
            vec!["ALPHA".into(), "beta".into(), "gamma".into()],
            Live::Polite,
            0.1,
            &mut out,
        );
        assert_eq!(out, [(Live::Polite, "ALPHA".to_string())]);
        assert!(track.due(0.1).is_none());

        track.tick(10.0, &mut out);
        assert_eq!(out, [(Live::Polite, "ALPHA".to_string())]);

        // A block that went is forgotten, so it is told when it comes again.
        out.clear();
        track.observe(
            vec!["ALPHA".into(), "beta".into()],
            Live::Polite,
            11.0,
            &mut out,
        );
        assert!(out.is_empty());
        track.observe(
            vec!["ALPHA".into(), "beta".into(), "gamma".into()],
            Live::Polite,
            12.0,
            &mut out,
        );
        assert!(out.is_empty());
        track.tick(12.0 + QUIET + 0.1, &mut out);
        assert_eq!(out, [(Live::Polite, "gamma".to_string())]);
    }

    #[test]
    fn a_region_that_loses_its_first_block_says_only_what_is_new() {
        let blocks = |b: &[&str]| b.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let mut track = Track::new(blocks(&["a", "b", "c"]), Live::Polite, 0.0);
        let mut out = Vec::new();
        track.observe(blocks(&["b", "c"]), Live::Polite, 1.0, &mut out);
        track.tick(1.0 + QUIET + 0.1, &mut out);
        assert!(out.is_empty(), "{out:?}");

        // The oldest goes as a new one comes: the new one is told, once.
        track.observe(blocks(&["c", "d"]), Live::Polite, 3.0, &mut out);
        track.tick(3.0 + QUIET + 0.1, &mut out);
        assert_eq!(out, [(Live::Polite, "d".to_string())]);

        // One that had not been told yet still is when those before it go.
        out.clear();
        track.observe(blocks(&["c", "d", "e"]), Live::Polite, 5.0, &mut out);
        track.observe(blocks(&["e"]), Live::Polite, 5.1, &mut out);
        assert!(out.is_empty(), "{out:?}");
        track.tick(5.0 + QUIET + 0.1, &mut out);
        assert_eq!(out, [(Live::Polite, "e".to_string())]);
    }

    #[test]
    fn a_block_put_before_the_others_is_told_alone() {
        let blocks = |b: &[&str]| b.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let mut track = Track::new(blocks(&["b", "c"]), Live::Polite, 0.0);
        let mut out = Vec::new();
        track.observe(blocks(&["a", "b", "c"]), Live::Polite, 1.0, &mut out);
        track.tick(1.0 + QUIET + 0.1, &mut out);
        assert_eq!(out, [(Live::Polite, "a".to_string())]);
    }

    #[test]
    fn dump_saturates_usize_max_indices() {
        let child_id = NodeId(42);
        let mut root = Node::new(Role::Window);
        root.set_children(vec![child_id]);

        let mut cell = Node::new(Role::Cell);
        cell.set_position_in_set(usize::MAX);
        cell.set_row_index(usize::MAX);
        cell.set_column_index(usize::MAX);

        let mut sent = HashMap::new();
        sent.insert(ROOT, root);
        sent.insert(child_id, cell);

        let mut keys = HashMap::new();
        keys.insert(child_id, "extreme".to_string());

        let tree = dump(&sent, &keys, ROOT, 1.0);
        let dumped = &tree["children"][0];
        assert_eq!(dumped["position"], json!(usize::MAX));
        assert_eq!(dumped["row_index"], json!(usize::MAX));
        assert_eq!(dumped["column_index"], json!(usize::MAX));
    }
}
