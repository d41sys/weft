//! Accessible form error summaries, searchable emoji picker, reusable chat messaging primitives,
//! and zero-idle-CPU AI status & voice visualizers:
//! [`FormErrorSummary`], [`EmojiPicker`], [`ChatMessage`], [`ConversationItem`],
//! [`TypingIndicator`], [`WorkingIndicator`], and [`VoiceVisualizer`].

use std::f32::consts::{FRAC_PI_2, TAU};
use std::rc::Rc;

use weft::motion::Transition;
use weft::{
    Act, Align, Builtin, Cap, Color, Cx, El, Family, Justify, Key, Path, Point, Rect, Role, col,
    el, icon, inline_box, path, rich, row, span, text, text_field, wrap_row,
};

use crate::app_patterns::{ReactionBar, ReactionItem};
use crate::avatar::Avatar;
use crate::button::{Button, ButtonSize, ButtonVariant, IconButton};
use crate::card::{Card, CardStyle, card_frame};
use crate::choice::Tone;
use crate::dropdown::Dropdown;
use crate::input_shell::{InputShell, InputSize};
use crate::look::{
    Action, Handler, Press, Pressing, count_words, eased_height, gentle, held, hover,
    hover_selected, input_font_size, pressable, quick, reveal_slip, selected_fill, selection_mark,
    tone_color, tone_ink, tone_tint,
};
use crate::persona::{Presence, derive_initials};
use crate::segment_track::{Segment, SegmentTrack};
use crate::tag::Tag;
use crate::tag::TagSize;
use crate::typography::{Text, TextInk, TypeSize, TypeWeight};

/// Seconds between the steps of the typing dots and the voice orb, and between the working
/// indicator's verbs (`VERB_STEPS` of them).
const TYPING_STEP: f32 = 0.22;
const WORKING_STEP: f32 = 0.14;
/// Steps of `WORKING_STEP` a verb of the working indicator is shown for.
const VERB_STEPS: f32 = 14.0;
/// Seconds the working indicator's arc takes to turn once.
const WORKING_TURN: f32 = 1.4;
const VOICE_STEP: f32 = 0.08;

fn presence_tone(p: Presence) -> Tone {
    match p {
        Presence::Available => Tone::Success,
        Presence::Busy | Presence::DoNotDisturb => Tone::Danger,
        Presence::Away => Tone::Warning,
        Presence::Offline => Tone::Neutral,
    }
}

// ---------------------------------------------------------------------------
// 1. FormErrorSummary (WCAG 2.2 top-of-form alert with focus-jump links)
// ---------------------------------------------------------------------------

/// One validation error entry in a [`FormErrorSummary`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormErrorItem {
    /// Element key / identifier of the invalid form control to focus on activation.
    pub field_id: String,
    /// Optional field name prepended before the message (e.g. `"Email"`).
    pub field_label: Option<String>,
    /// Human-readable validation error message.
    pub message: String,
}

impl FormErrorItem {
    /// Creates a validation error entry targeting `field_id` with `message`.
    pub fn new(field_id: impl Into<String>, message: impl Into<String>) -> FormErrorItem {
        FormErrorItem {
            field_id: field_id.into(),
            field_label: None,
            message: message.into(),
        }
    }

    /// Sets an optional bold field label prefix shown before `message`.
    pub fn field_label(mut self, label: impl Into<String>) -> Self {
        self.field_label = Some(label.into());
        self
    }
}

/// WCAG 2.2 top-of-form [`Role::Alert`] validation summary card.
///
/// Renders empty (`h(0.0)`) when `items` is empty. When errors are present, each entry renders
/// as a keyboard-focusable link/button that focuses the target field (`Act::focus`) and invokes
/// `on_focus(field_id)`.
pub struct FormErrorSummary<S> {
    key: Key,
    title: Option<String>,
    items: Vec<FormErrorItem>,
    on_focus: Option<Handler<S, String>>,
}

impl<S: 'static> FormErrorSummary<S> {
    /// Creates a form error summary for `items`.
    pub fn new(
        key: impl Into<Key>,
        items: impl IntoIterator<Item = FormErrorItem>,
    ) -> FormErrorSummary<S> {
        FormErrorSummary {
            key: key.into(),
            title: None,
            items: items.into_iter().collect(),
            on_focus: None,
        }
    }

    /// Overrides the default heading (`"{N} errors need attention"`).
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Called with `item.field_id` when the user activates an error jump link.
    pub fn on_focus(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_focus = Some(Rc::new(f));
        self
    }

    /// Builds the WCAG error summary card, or a zero-height element when `items` is empty.
    pub fn build(self, cx: &Cx) -> El<S> {
        if self.items.is_empty() {
            return el().key(self.key).h(0.0);
        }

        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();
        let count = self.items.len();
        let heading = self.title.unwrap_or_else(|| {
            if count == 1 {
                "1 error needs attention".to_string()
            } else {
                format!("{count} errors need attention")
            }
        });

        let mut list = col().w_full().gap(t.spacing.s1);
        for item in self.items {
            let fid = item.field_id.clone();
            let on_f = self.on_focus.clone();
            let display = match &item.field_label {
                Some(lbl) => format!("{lbl}: {}", item.message),
                None => item.message.clone(),
            };

            let link = Button::new(format!("{k}:err-{}", item.field_id), display.clone())
                .variant(ButtonVariant::Ghost)
                .size(ButtonSize::Compact)
                .danger(true)
                .icon(Builtin::ArrowRight)
                .on_press(move |s: &mut S, a: &mut Act| {
                    a.focus(Key::from(fid.clone()));
                    if let Some(f) = &on_f {
                        f(s, a, fid.clone());
                    }
                })
                .build(cx)
                .label(format!("Jump to {display}"));

            list = list.child(link);
        }

        card_frame(t, CardStyle::Tone(Tone::Danger), col())
            .key(self.key)
            .role(Role::Alert)
            .label(heading.clone())
            .w_full()
            .pad(t.spacing.s3)
            .gap(8.0)
            .child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .gap(8.0)
                    .child(
                        icon(Builtin::CircleAlert)
                            .size(15.0)
                            .color(c.danger)
                            .el()
                            .shrink(0.0),
                    )
                    .child(
                        text(heading)
                            .font_size(t.text.sm.size)
                            .weight(t.text.weight.semibold)
                            .color(tone_ink(t, Tone::Danger)),
                    ),
            )
            .child(list)
    }
}

// ---------------------------------------------------------------------------
// 2. EmojiPicker (Curated zero-dep Unicode catalog + search + categories)
// ---------------------------------------------------------------------------

/// Category tab inside [`EmojiPicker`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum EmojiCategory {
    /// Expressive faces and reactions.
    #[default]
    Smileys,
    /// Hand gestures and approvals.
    Hands,
    /// Tools, workspaces, and everyday objects.
    Objects,
    /// Status marks, sparks, and symbols.
    Symbols,
    /// Plants, weather, and nature.
    Nature,
}

impl EmojiCategory {
    /// All five curated categories in display order.
    pub const ALL: [EmojiCategory; 5] = [
        EmojiCategory::Smileys,
        EmojiCategory::Hands,
        EmojiCategory::Objects,
        EmojiCategory::Symbols,
        EmojiCategory::Nature,
    ];

    /// Short display label for this category.
    pub fn label(self) -> &'static str {
        match self {
            EmojiCategory::Smileys => "Smileys",
            EmojiCategory::Hands => "Hands",
            EmojiCategory::Objects => "Objects",
            EmojiCategory::Symbols => "Symbols",
            EmojiCategory::Nature => "Nature",
        }
    }

    /// Slug used for deterministic element keys.
    pub fn id(self) -> &'static str {
        match self {
            EmojiCategory::Smileys => "smileys",
            EmojiCategory::Hands => "hands",
            EmojiCategory::Objects => "objects",
            EmojiCategory::Symbols => "symbols",
            EmojiCategory::Nature => "nature",
        }
    }

    /// Leading vector icon for the category tab.
    pub fn icon(self) -> Builtin {
        match self {
            EmojiCategory::Smileys => Builtin::Smile,
            EmojiCategory::Hands => Builtin::ThumbsUp,
            EmojiCategory::Objects => Builtin::Wrench,
            EmojiCategory::Symbols => Builtin::Sparkle,
            EmojiCategory::Nature => Builtin::Leaf,
        }
    }
}

/// One searchable entry in an [`EmojiPicker`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EmojiItem {
    /// Unicode emoji grapheme (e.g. `"🚀"`).
    pub glyph: String,
    /// Short name / shortcode slug (e.g. `"rocket"`).
    pub name: String,
    /// Search keywords associated with this emoji.
    pub keywords: Vec<String>,
    /// Curated category group.
    pub category: EmojiCategory,
}

impl EmojiItem {
    /// Creates an emoji catalog entry.
    pub fn new(
        glyph: impl Into<String>,
        name: impl Into<String>,
        category: EmojiCategory,
        keywords: impl IntoIterator<Item = impl Into<String>>,
    ) -> EmojiItem {
        EmojiItem {
            glyph: glyph.into(),
            name: name.into(),
            keywords: keywords.into_iter().map(Into::into).collect(),
            category,
        }
    }
}

/// Returns the curated built-in zero-dependency Unicode emoji catalog across all five categories.
pub fn default_emojis() -> Vec<EmojiItem> {
    use EmojiCategory::*;
    let raw: &[(&str, &str, EmojiCategory, &[&str])] = &[
        // Smileys
        ("😀", "grinning", Smileys, &["smile", "happy", "joy"]),
        ("😄", "smile", Smileys, &["happy", "laugh", "cheerful"]),
        ("😊", "blush", Smileys, &["warm", "thanks", "kind"]),
        ("🥳", "party", Smileys, &["celebrate", "launch", "tada"]),
        ("🤔", "thinking", Smileys, &["hmm", "consider", "review"]),
        ("😎", "cool", Smileys, &["sunglasses", "ship", "smooth"]),
        ("🤩", "star-struck", Smileys, &["amazing", "wow", "excited"]),
        ("😅", "sweat-smile", Smileys, &["phew", "relief", "whew"]),
        // Hands
        ("👍", "thumbs-up", Hands, &["approve", "lgtm", "yes", "ok"]),
        ("👏", "clap", Hands, &["applause", "bravo", "congrats"]),
        ("🙌", "raised-hands", Hands, &["hooray", "win", "celebrate"]),
        ("🤝", "handshake", Hands, &["deal", "agree", "sync"]),
        ("👋", "wave", Hands, &["hello", "hi", "welcome"]),
        (
            "🙏",
            "folded-hands",
            Hands,
            &["please", "thanks", "grateful"],
        ),
        ("👌", "ok-hand", Hands, &["perfect", "nice", "good"]),
        ("✌️", "victory", Hands, &["peace", "done", "two"]),
        // Objects
        (
            "🚀",
            "rocket",
            Objects,
            &["launch", "deploy", "ship", "fast"],
        ),
        ("💡", "bulb", Objects, &["idea", "insight", "tip"]),
        ("🛠️", "tools", Objects, &["build", "fix", "wrench", "dev"]),
        ("📦", "package", Objects, &["release", "crate", "bundle"]),
        ("📌", "pushpin", Objects, &["pin", "note", "important"]),
        ("🧭", "compass", Objects, &["explore", "roadmap", "guide"]),
        ("🔒", "lock", Objects, &["security", "auth", "private"]),
        ("🎯", "target", Objects, &["goal", "focus", "bullseye"]),
        // Symbols
        ("✨", "sparkles", Symbols, &["magic", "ai", "polish", "new"]),
        ("⚡", "zap", Symbols, &["fast", "bolt", "perf", "instant"]),
        ("🔥", "fire", Symbols, &["hot", "lit", "trending"]),
        (
            "✅",
            "check",
            Symbols,
            &["done", "pass", "verified", "green"],
        ),
        ("⚠️", "warning", Symbols, &["caution", "alert", "careful"]),
        ("❤️", "heart", Symbols, &["love", "favorite", "like"]),
        ("💯", "hundred", Symbols, &["perfect", "score", "full"]),
        ("🔔", "bell", Symbols, &["notify", "ping", "reminder"]),
        // Nature
        ("🌿", "herb", Nature, &["leaf", "green", "fresh", "eco"]),
        ("🌱", "seedling", Nature, &["grow", "new", "sprout"]),
        ("☀️", "sun", Nature, &["light", "bright", "day"]),
        ("🌙", "moon", Nature, &["dark", "night", "sleep"]),
        ("🌊", "wave-water", Nature, &["ocean", "flow", "calm"]),
        ("🏔️", "mountain", Nature, &["peak", "summit", "milestone"]),
        ("🌈", "rainbow", Nature, &["color", "prism", "palette"]),
        ("⭐", "star", Nature, &["bookmark", "featured", "highlight"]),
    ];
    raw.iter()
        .map(|&(g, name, cat, kws)| EmojiItem::new(g, name, cat, kws.iter().copied()))
        .collect()
}

/// Filters `items` by `query` (case-insensitive across name, glyph, and keywords across all
/// categories when non-empty) or by `category` when `query` is empty.
pub fn filter_emojis<'a>(
    items: &'a [EmojiItem],
    category: Option<EmojiCategory>,
    query: &str,
) -> Vec<&'a EmojiItem> {
    let q = query.trim().to_ascii_lowercase();
    if !q.is_empty() {
        items
            .iter()
            .filter(|it| {
                it.glyph.contains(&q)
                    || it.name.to_ascii_lowercase().contains(&q)
                    || it
                        .keywords
                        .iter()
                        .any(|kw| kw.to_ascii_lowercase().contains(&q))
            })
            .collect()
    } else if let Some(cat) = category {
        items.iter().filter(|it| it.category == cat).collect()
    } else {
        items.iter().collect()
    }
}

/// What an [`EmojiPicker`] keeps between frames: the search, the category shown and, behind a
/// trigger, whether it is open. Keep one in the state and [`EmojiPicker::bind`] it, so the
/// search field, the tabs and the trigger work with no handler of the app's.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EmojiPickerModel {
    query: String,
    category: EmojiCategory,
    open: bool,
}

impl EmojiPickerModel {
    /// An empty search on the first category, closed.
    pub fn new() -> EmojiPickerModel {
        EmojiPickerModel::default()
    }

    /// The words searched for.
    pub fn query(&self) -> &str {
        &self.query
    }

    /// The category shown while nothing is searched for.
    pub fn category(&self) -> EmojiCategory {
        self.category
    }

    /// Whether the picker behind a trigger is showing.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Searches for these words; empty words show the category again.
    pub fn set_query(&mut self, query: impl Into<String>) {
        self.query = query.into();
    }

    /// Shows the category, ending any search so its emojis are what the grid holds.
    pub fn set_category(&mut self, category: EmojiCategory) {
        self.category = category;
        self.query.clear();
    }

    /// Shows the picker behind its trigger.
    pub fn open(&mut self) {
        self.open = true;
    }

    /// Hides the picker behind its trigger.
    pub fn close(&mut self) {
        self.open = false;
    }
}

/// How many cells a row of an [`EmojiPicker`]'s grid holds: the picker is as wide as they are.
const EMOJI_COLUMNS: usize = 8;

/// The width of a cell of the grid.
const EMOJI_CELL: f32 = 36.0;

/// The room between the cells of the grid.
const EMOJI_GAP: f32 = 4.0;

/// Searchable categorized emoji picker with a recent strip, category tabs, crisp hover grid,
/// and selected emoji preview footer.
pub struct EmojiPicker<S> {
    key: Key,
    items: Vec<EmojiItem>,
    query: String,
    category: EmojiCategory,
    recent: Vec<String>,
    selected: Option<String>,
    on_query: Option<Handler<S, String>>,
    on_category: Option<Handler<S, EmojiCategory>>,
    on_select: Option<Handler<S, String>>,
    trigger: Option<EmojiTrigger<S>>,
    open: bool,
    on_open: Option<crate::dropdown::OnOpen<S>>,
    close_after_pick: bool,
}

/// What opens an [`EmojiPicker`] given a trigger.
enum EmojiTrigger<S> {
    Button(String),
    Icon(String),
    Custom(String, Box<El<S>>),
}

impl<S: 'static> EmojiPicker<S> {
    /// Creates an emoji picker initialized with the built-in curated Unicode catalog.
    pub fn new(
        key: impl Into<Key>,
        category: EmojiCategory,
        query: impl Into<String>,
    ) -> EmojiPicker<S> {
        EmojiPicker {
            key: key.into(),
            items: default_emojis(),
            query: query.into(),
            category,
            recent: Vec::new(),
            selected: None,
            on_query: None,
            on_category: None,
            on_select: None,
            trigger: None,
            open: false,
            on_open: None,
            close_after_pick: true,
        }
    }

    /// Replaces the emoji catalog with custom items.
    pub fn items(mut self, items: impl IntoIterator<Item = EmojiItem>) -> Self {
        self.items = items.into_iter().collect();
        self
    }

    /// Sets recently used emoji glyphs displayed in a quick strip above the category grid.
    pub fn recent(mut self, glyphs: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.recent = glyphs.into_iter().map(Into::into).collect();
        self
    }

    /// Highlights the currently selected emoji glyph and shows it in the footer preview.
    pub fn selected(mut self, glyph: Option<impl Into<String>>) -> Self {
        self.selected = glyph.map(Into::into);
        self
    }

    /// Called whenever the search query text changes.
    pub fn on_query(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_query = Some(Rc::new(f));
        self
    }

    /// Called when the user switches to a different [`EmojiCategory`] tab.
    pub fn on_category(mut self, f: impl Fn(&mut S, &mut Act, EmojiCategory) + 'static) -> Self {
        self.on_category = Some(Rc::new(f));
        self
    }

    /// Called with the chosen emoji glyph when clicked or activated via keyboard.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Opens the picker in a [`Dropdown`] from a secondary button that says `label`, in place
    /// of showing it inline. The trigger is keyed `<key>:trigger`.
    pub fn trigger_button(mut self, label: impl Into<String>) -> Self {
        self.trigger = Some(EmojiTrigger::Button(label.into()));
        self
    }

    /// Opens the picker in a [`Dropdown`] from a smiley icon button named `label`.
    pub fn trigger_icon(mut self, label: impl Into<String>) -> Self {
        self.trigger = Some(EmojiTrigger::Icon(label.into()));
        self
    }

    /// Opens the picker in a [`Dropdown`] from the app's own element, named `label` for tools.
    pub fn trigger(mut self, label: impl Into<String>, trigger: El<S>) -> Self {
        self.trigger = Some(EmojiTrigger::Custom(label.into(), Box::new(trigger)));
        self
    }

    /// With a trigger: whether the picker is showing.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// With a trigger: hears `true` when the trigger asks to open the picker and `false` when it
    /// should close (a pick, Escape, a press outside).
    pub fn on_open(mut self, f: impl Fn(&mut S, bool) + 'static) -> Self {
        self.on_open = Some(Rc::new(f));
        self
    }

    /// With a trigger: whether a pick closes the picker (`true` by default).
    pub fn close_after_pick(mut self, on: bool) -> Self {
        self.close_after_pick = on;
        self
    }

    /// Reads the search, the category and, behind a trigger, the open state from `model`, and
    /// keeps them there through `get`, so typing, the tabs and the trigger work by themselves.
    /// [`EmojiPicker::on_select`] still tells the app what was picked.
    pub fn bind(
        mut self,
        model: &EmojiPickerModel,
        get: impl Fn(&mut S) -> &mut EmojiPickerModel + 'static,
    ) -> Self {
        self.query = model.query.clone();
        self.category = model.category;
        self.open = model.open;
        let get = Rc::new(get);
        let g = Rc::clone(&get);
        self.on_query = Some(Rc::new(move |s, _, q| g(s).set_query(q)));
        let g = Rc::clone(&get);
        self.on_category = Some(Rc::new(move |s, _, c| g(s).set_category(c)));
        self.on_open = Some(Rc::new(move |s, open| {
            let m = get(s);
            if open { m.open() } else { m.close() }
        }));
        self
    }

    /// Builds the emoji picker, or its trigger and, while open, the picker under it.
    pub fn build(mut self, cx: &Cx) -> El<S> {
        let Some(trigger) = self.trigger.take() else {
            return self.build_picker(cx, true);
        };
        let key = format!("{}:trigger", self.key.as_str());
        let open = self.open;
        let on_open = self.on_open.clone();
        if self.close_after_pick
            && let Some(pick) = self.on_select.take()
        {
            let close = on_open.clone();
            self.on_select = Some(Rc::new(move |s, a, glyph| {
                pick(s, a, glyph);
                if let Some(f) = &close {
                    f(s, false);
                }
            }));
        }
        // The dropdown's panel is the surface: the picker brings no frame of its own there.
        let picker = self.build_picker(cx, false);
        let d = match trigger {
            EmojiTrigger::Button(label) => Dropdown::new(key, label),
            EmojiTrigger::Icon(label) => {
                Dropdown::icon(key, label, Builtin::Smile).variant(ButtonVariant::Secondary)
            }
            EmojiTrigger::Custom(label, el) => Dropdown::custom(key, label, *el),
        };
        let mut d = d.panel(picker).open(open);
        if let Some(f) = on_open {
            d = d.on_open(move |s, on| f(s, on));
        }
        d.build(cx)
    }

    /// The picker itself: in a card of its own when `framed` (inline), bare inside a dropdown's
    /// panel. It is as wide as [`EMOJI_COLUMNS`] cells of the grid, whatever it is put in.
    fn build_picker(self, cx: &Cx, framed: bool) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();
        let searching = !self.query.trim().is_empty();
        let matches = filter_emojis(&self.items, Some(self.category), &self.query);

        // Search input row
        let search_key = format!("{k}:search");
        let focused = cx.is_focused(search_key.as_str());
        let mut field = text_field(search_key)
            .label("Search emojis")
            .value(&self.query)
            .placeholder("Search emojis…")
            .grow(1.0)
            .h_full()
            .align(Align::Center)
            .font_size(input_font_size(t))
            .color(c.text_strong)
            .focus_ring(Color::TRANSPARENT);
        if let Some(ref on_q) = self.on_query {
            let f = Rc::clone(on_q);
            field = field.on_change(move |s, a, next| f(s, a, next.to_string()));
        }

        let mut search_bar = InputShell::new()
            .size(InputSize::Small)
            .focused(focused)
            .gap(6.0)
            .leading_icon(Builtin::Search)
            .child(field);

        if searching && let Some(on_q) = &self.on_query {
            let f = Rc::clone(on_q);
            search_bar = search_bar.trailing(
                IconButton::new(format!("{k}:clear"), "Clear emoji search", Builtin::Close)
                    .size(ButtonSize::XSmall)
                    .tone(Tone::Neutral)
                    .on_press(move |s, a| f(s, a, String::new()))
                    .build(cx),
            );
        }
        let search_bar = search_bar.build(cx).w_full();

        // Category tabs
        let active_cat = (!searching)
            .then(|| {
                EmojiCategory::ALL
                    .iter()
                    .position(|&cat| cat == self.category)
            })
            .flatten();
        // Icons alone, so the five fit any width; tools hear each tab by its category's name,
        // and the name of the one shown heads the grid.
        let mut tabs = SegmentTrack::new(format!("{k}:cats"), "Emoji categories")
            .role(Role::TabList)
            .size(ButtonSize::Compact)
            .equal(true)
            .selected(active_cat);
        for cat in EmojiCategory::ALL {
            tabs = tabs.segment(Segment::new("").icon(cat.icon()));
        }
        let tabs = tabs
            .build_with(cx, |i, cell| {
                let cat = EmojiCategory::ALL[i];
                let mut tab = cell
                    .key(format!("{k}:cat-{}", cat.id()))
                    .role(Role::Tab)
                    .label(cat.label())
                    .selected(active_cat == Some(i))
                    .focusable();
                if let Some(cb) = self.on_category.clone() {
                    tab = tab.on_press_with(move |s, a| cb(s, a, cat));
                }
                tab
            })
            .w_full();

        // In a dropdown's panel the panel pads it, as much as the frame does here.
        let pad = if framed { t.spacing.s3 } else { 0.0 };
        let grid_w = EMOJI_COLUMNS as f32 * (EMOJI_CELL + EMOJI_GAP) - EMOJI_GAP;
        let body = col()
            .key(self.key)
            .role(Role::Group)
            .label("Emoji picker")
            .w(grid_w + 2.0 * pad + if framed { 2.0 } else { 0.0 })
            .pad(pad)
            .gap(8.0)
            .child(search_bar)
            .child(tabs);
        let mut root = if framed {
            card_frame(t, CardStyle::Raised, body)
        } else {
            body
        };

        // Recent strip when not searching
        if !searching && !self.recent.is_empty() {
            let mut rec_row = row().w_full().align(Align::Center).gap(4.0).child(
                text("Recent")
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.medium)
                    .color(c.text_muted)
                    .margin_end(4.0),
            );
            for (ri, g) in self.recent.iter().enumerate() {
                let is_sel = self.selected.as_deref() == Some(g.as_str());
                let glyph_click = g.clone();
                let on_s = self.on_select.clone();
                let mut btn = el()
                    .key(format!("{k}:recent-{ri}"))
                    .role(Role::Button)
                    .press(t, Press::Standard)
                    .label(format!("Recent emoji {g}"))
                    .selected(is_sel)
                    .size(30.0, 30.0)
                    .shrink(0.0)
                    .center()
                    .radius(t.radii.small)
                    .fill(if is_sel {
                        selected_fill(t)
                    } else {
                        Color::TRANSPARENT
                    })
                    .hover_fill(if is_sel { hover_selected(t) } else { hover(t) })
                    .pressed_fill(held(t))
                    .animate(quick(t))
                    .child(text(g.clone()).font_size(t.text.md.size));
                if let Some(cb) = on_s {
                    btn = btn.on_press_with(move |s, a| cb(s, a, glyph_click.clone()));
                }
                rec_row = rec_row.child(pressable(t, btn, false));
            }
            root = root.child(rec_row);
        }

        // Main emoji grid
        if matches.is_empty() {
            root = root.child(
                row().w_full().h(72.0).center().child(
                    text("No matching emoji")
                        .font_size(t.text.sm.size)
                        .color(c.text_muted),
                ),
            );
        } else {
            if !searching {
                root = root.child(
                    Text::new(self.category.label())
                        .size(TypeSize::Xs)
                        .weight(TypeWeight::Medium)
                        .ink(TextInk::Muted)
                        .build(cx),
                );
            }
            // A new category or search slips its grid in, so a switch reads as one.
            let mut grid = wrap_row()
                .key(format!(
                    "{k}:grid:{}",
                    if searching {
                        "search"
                    } else {
                        self.category.id()
                    }
                ))
                .w_full()
                .gap(EMOJI_GAP)
                .enter(reveal_slip(4.0));
            for item in &matches {
                let is_sel = self.selected.as_deref() == Some(item.glyph.as_str());
                let glyph_click = item.glyph.clone();
                let on_s = self.on_select.clone();
                let mut cell = el()
                    .key(format!("{k}:em-{}", item.name))
                    .role(Role::Button)
                    .press(t, Press::Standard)
                    .label(item.name.clone())
                    .selected(is_sel)
                    .size(EMOJI_CELL, 34.0)
                    .shrink(0.0)
                    .center()
                    .radius(t.radii.small)
                    .fill(if is_sel {
                        selected_fill(t)
                    } else {
                        Color::TRANSPARENT
                    })
                    .hover_fill(if is_sel { hover_selected(t) } else { hover(t) })
                    .pressed_fill(held(t))
                    .border(
                        1.0,
                        if is_sel {
                            c.accent.with_alpha(0.55)
                        } else {
                            Color::TRANSPARENT
                        },
                    )
                    .animate(quick(t))
                    .child(text(item.glyph.clone()).font_size(t.text.lg.size));
                if let Some(cb) = on_s {
                    cell = cell.on_press_with(move |s, a| cb(s, a, glyph_click.clone()));
                }
                grid = grid.child(pressable(t, cell, false));
            }
            root = root.child(grid);
        }

        // Selected footer preview
        let sel_item = self
            .selected
            .as_deref()
            .and_then(|g| self.items.iter().find(|it| it.glyph == g));
        let footer = match sel_item {
            Some(it) => card_frame(t, CardStyle::Sunken, row())
                .w_full()
                .align(Align::Center)
                .gap(8.0)
                .pad_xy(8.0, 6.0)
                .child(text(it.glyph.clone()).font_size(t.text.md.size))
                .child(
                    text(it.name.replace('-', " "))
                        .font_size(t.text.sm.size)
                        .weight(t.text.weight.medium)
                        .color(c.text_strong),
                )
                .child(el().grow(1.0))
                .child(
                    text(format!(":{}:", it.name))
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .color(c.text_muted),
                ),
            None => card_frame(t, CardStyle::Sunken, row())
                .w_full()
                .align(Align::Center)
                .pad_xy(8.0, 6.0)
                .child(
                    text("Select an emoji to insert")
                        .font_size(t.text.xs.size)
                        .color(c.text_muted),
                ),
        };

        root.child(footer)
    }
}

// ---------------------------------------------------------------------------
// 3. ChatMessage (Reusable message bubble/row composing canonical Avatar)
// ---------------------------------------------------------------------------

/// Author role for a [`ChatMessage`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MessageRole {
    /// Human user message.
    #[default]
    User,
    /// AI assistant or bot reply.
    Assistant,
    /// System notice or workflow event.
    System,
}

impl MessageRole {
    /// Short default badge label for this role.
    pub fn label(self) -> &'static str {
        match self {
            MessageRole::User => "You",
            MessageRole::Assistant => "Assistant",
            MessageRole::System => "System",
        }
    }

    /// Semantic tone paired with this role.
    pub fn tone(self) -> Tone {
        match self {
            MessageRole::User => Tone::Accent,
            MessageRole::Assistant => Tone::Success,
            MessageRole::System => Tone::Neutral,
        }
    }
}

/// Delivery status shown on a [`ChatMessage`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeliveryStatus {
    /// Queued or in flight.
    Pending,
    /// Accepted and delivered.
    Sent,
    /// Delivery failed.
    Failed,
}

impl DeliveryStatus {
    /// Semantic [`Tone`] for this delivery status.
    pub fn tone(self) -> Tone {
        match self {
            DeliveryStatus::Pending | DeliveryStatus::Sent => Tone::Neutral,
            DeliveryStatus::Failed => Tone::Danger,
        }
    }

    /// Vector icon paired with this delivery status.
    pub fn icon(self) -> Builtin {
        match self {
            DeliveryStatus::Pending => Builtin::Clock,
            DeliveryStatus::Sent => Builtin::Check,
            DeliveryStatus::Failed => Builtin::CircleAlert,
        }
    }
}

/// Reusable chat message row/bubble composing canonical [`Avatar`], sender name, optional role
/// badge, timestamp, wrapping message body, and optional footer/actions slot.
///
/// For a reply as it is written: [`ChatMessage::thinking`] shows the app's words ("Thinking…")
/// under a band of light until the first words come, and [`ChatMessage::streaming`] puts a caret
/// after the last word and eases the bubble's height as lines arrive. [`ChatMessage::actions`]
/// float at the top end of the bubble while the pointer is on it or the focus is in it.
pub struct ChatMessage<S> {
    key: Key,
    sender: String,
    role: MessageRole,
    timestamp: String,
    body: String,
    initials: Option<String>,
    badge_label: Option<String>,
    show_badge: bool,
    continued: bool,
    reactions: Vec<ReactionItem>,
    on_react: Option<Handler<S, String>>,
    delivery: Option<(DeliveryStatus, String)>,
    footer: Option<El<S>>,
    actions: Option<El<S>>,
    thinking: Option<String>,
    streaming: bool,
}

impl<S: 'static> ChatMessage<S> {
    /// Creates a chat message row with `sender`, `role`, `timestamp`, and `body`.
    pub fn new(
        key: impl Into<Key>,
        sender: impl Into<String>,
        role: MessageRole,
        timestamp: impl Into<String>,
        body: impl Into<String>,
    ) -> ChatMessage<S> {
        ChatMessage {
            key: key.into(),
            sender: sender.into(),
            role,
            timestamp: timestamp.into(),
            body: body.into(),
            initials: None,
            badge_label: None,
            show_badge: role != MessageRole::User,
            continued: false,
            reactions: Vec::new(),
            on_react: None,
            delivery: None,
            footer: None,
            actions: None,
            thinking: None,
            streaming: false,
        }
    }

    /// Overrides the auto-derived initials shown in the [`Avatar`].
    pub fn initials(mut self, letters: impl Into<String>) -> Self {
        self.initials = Some(letters.into());
        self
    }

    /// Sets an explicit role badge label and forces it visible.
    pub fn badge(mut self, label: impl Into<String>) -> Self {
        self.badge_label = Some(label.into());
        self.show_badge = true;
        self
    }

    /// Controls whether the role badge is shown beside the sender name.
    pub fn show_badge(mut self, on: bool) -> Self {
        self.show_badge = on;
        self
    }

    /// Compact grouping for consecutive messages from the same sender: hides the repeated avatar
    /// and sender header while keeping the message body aligned with the lead message.
    pub fn continued(mut self, on: bool) -> Self {
        self.continued = on;
        self
    }

    /// Attaches interactive reaction chips rendered via [`ReactionBar`] below the body.
    pub fn reactions(mut self, items: impl IntoIterator<Item = ReactionItem>) -> Self {
        self.reactions = items.into_iter().collect();
        self
    }

    /// Called with the toggled reaction's `id` when a chip in [`ChatMessage::reactions`] is pressed.
    pub fn on_react(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_react = Some(Rc::new(f));
        self
    }

    /// Attaches a delivery indicator (`Pending`, `Sent`, or `Failed`) with a caller-supplied label.
    pub fn delivery(mut self, status: DeliveryStatus, label: impl Into<String>) -> Self {
        self.delivery = Some((status, label.into()));
        self
    }

    /// Attaches an optional footer slot (e.g. reaction bar, copy button, token count).
    pub fn footer(mut self, footer: El<S>) -> Self {
        self.footer = Some(footer);
        self
    }

    /// Actions on the message (copy, rate, retry) that float at the top end of the bubble
    /// while the pointer is on it or the focus is in it; the keyboard reaches them as it does
    /// any button.
    pub fn actions(mut self, actions: El<S>) -> Self {
        self.actions = Some(actions);
        self
    }

    /// The app's words while the reply is worked out (`"Thinking…"`), crossed by a band of
    /// light. They stand above the body, or in its place while it is empty.
    pub fn thinking(mut self, words: impl Into<String>) -> Self {
        self.thinking = Some(words.into());
        self
    }

    /// The body is still being written: a caret follows the last word, and the bubble eases
    /// to each new height instead of jumping.
    pub fn streaming(mut self, on: bool) -> Self {
        self.streaming = on;
        self
    }

    /// Builds the chat message element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();

        let avatar_w = t.spacing.s6 - t.spacing.s1 * 0.5;
        let lead = if self.continued {
            el().w(avatar_w).shrink(0.0).a11y_hidden(true)
        } else {
            let letters = self
                .initials
                .unwrap_or_else(|| derive_initials(&self.sender));
            Avatar::new(self.sender.clone(), letters)
                .size(avatar_w)
                .tone(self.role.tone())
                .build(cx)
        };

        let style = match self.role {
            MessageRole::User => CardStyle::Tone(Tone::Accent),
            MessageRole::Assistant => CardStyle::Panel,
            MessageRole::System => CardStyle::Sunken,
        };

        let delivery_el = self.delivery.as_ref().map(|(status, lbl)| {
            let ink = match status {
                DeliveryStatus::Failed => tone_ink(t, Tone::Danger),
                DeliveryStatus::Pending | DeliveryStatus::Sent => c.text_muted,
            };
            let mut r = row()
                .key(format!("{key}:delivery"))
                .align(Align::Center)
                .gap(t.spacing.s1 * 0.75)
                .child(
                    icon(status.icon())
                        .size(12.0)
                        .color(ink)
                        .el()
                        .shrink(0.0)
                        .a11y_hidden(true),
                );
            if !lbl.is_empty() {
                r = r.child(
                    text(lbl.clone())
                        .font_size(t.text.xs.size)
                        .color(ink)
                        .wrap(false),
                );
            }
            r
        });

        let size = t.text.sm.size;
        let mut content = col().grow(1.0).min_w(0.0).gap(t.spacing.s1 * 1.25);
        if !self.continued {
            let mut head = row()
                .w_full()
                .align(Align::Center)
                .gap((t.spacing.s1 + t.spacing.s2) * 0.5)
                .child(
                    text(self.sender.clone())
                        .font_size(t.text.sm.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong),
                );
            if self.show_badge {
                let lbl = self
                    .badge_label
                    .unwrap_or_else(|| self.role.label().to_string());
                head = head.child(
                    Tag::new(lbl)
                        .tone(self.role.tone())
                        .size(TagSize::Small)
                        .build(cx),
                );
            }
            head = head.child(el().grow(1.0));
            if let Some(deliv) = delivery_el {
                head = head.child(deliv);
            }
            head = head.child(
                text(self.timestamp.clone())
                    .font_size(t.text.xs.size)
                    .color(c.text_muted),
            );
            content = content.child(head);
        }
        if let Some(words) = &self.thinking {
            content = content.child(
                crate::look::shimmer_text(
                    cx,
                    Key::from(format!("{key}:thinking")),
                    words,
                    Family::Text,
                    size,
                    t.text.weight.medium,
                    c.text_strong,
                )
                .enter(Transition::fade(quick(t))),
            );
        }
        if !self.body.is_empty() || self.thinking.is_none() {
            let body = if self.streaming {
                // The caret is a box in the line after the last word, so it wraps with them. It
                // blinks on a coarse clock (the view runs twice a second while it streams, and
                // not while the words are off screen), and holds still under reduced motion.
                let ask = (!cx.reduced_motion()).then(|| cx.phased(0.53));
                let lit = ask.is_none_or(|p| p.step.is_multiple_of(2));
                rich([
                    span(self.body).color(c.text_body),
                    inline_box(2.0, (size * 1.05).round()).background(if lit {
                        c.accent
                    } else {
                        Color::TRANSPARENT
                    }),
                ])
                .font_size(size)
                .phased(ask)
            } else {
                text(self.body).font_size(size).color(c.text_body)
            };
            // The thinking line is gone at once (it would fade over the first words), and the
            // words fade in where it was.
            content = content.child(
                body.key(format!("{key}:body"))
                    .w_full()
                    .enter(Transition::fade(quick(t))),
            );
        }
        if self.continued
            && let Some((status, lbl)) = &self.delivery
        {
            let ink = match status {
                DeliveryStatus::Failed => tone_ink(t, Tone::Danger),
                DeliveryStatus::Pending | DeliveryStatus::Sent => c.text_muted,
            };
            let mut meta = row()
                .key(format!("{key}:delivery"))
                .w_full()
                .align(Align::Center)
                .gap(t.spacing.s1)
                .child(el().grow(1.0))
                .child(
                    icon(status.icon())
                        .size(12.0)
                        .color(ink)
                        .el()
                        .shrink(0.0)
                        .a11y_hidden(true),
                );
            if !lbl.is_empty() {
                meta = meta.child(
                    text(lbl.clone())
                        .font_size(t.text.xs.size)
                        .color(ink)
                        .wrap(false),
                );
            }
            content = content.child(meta);
        }
        if !self.reactions.is_empty() {
            let mut bar = ReactionBar::new(format!("{key}:reactions"), self.reactions);
            if let Some(cb) = self.on_react {
                bar = bar.on_toggle(move |s, a, id| cb(s, a, id));
            }
            content = content.child(bar.build(cx));
        }
        if let Some(foot) = self.footer {
            content = content.child(foot);
        }
        let content = eased_height(content.key(format!("{key}:content")));

        let pad_y = if self.continued { 6.0 } else { 10.0 };
        let mut bubble = card_frame(t, style, row())
            .key(self.key)
            .role(Role::ListItem)
            .label(format!("{}, {}", self.sender, self.timestamp))
            .w_full()
            .align(Align::Start)
            .gap(10.0)
            .pad_xy(12.0, pad_y)
            .child(lead)
            .child(content);
        if let Some(actions) = self.actions {
            bubble = bubble.child(
                row()
                    .key(format!("{key}:actions"))
                    .absolute()
                    .top(t.spacing.s1)
                    .end(t.spacing.s1)
                    .align(Align::Center)
                    .gap(2.0)
                    .pad(2.0)
                    .radius(t.radii.medium)
                    .fill(c.raised)
                    .border(1.0, c.line)
                    .show_on_hover()
                    .animate(quick(t))
                    .child(actions),
            );
        }
        bubble
    }
}

// ---------------------------------------------------------------------------
// 4. ConversationItem (Reusable sidebar thread item)
// ---------------------------------------------------------------------------

/// How far in from a [`ConversationItem`]'s sides its text starts, px: what a heading over a
/// list of them lines up with.
pub(crate) const ITEM_PAD_X: f32 = 10.0;

/// Reusable sidebar conversation thread item composing canonical [`Avatar`] + presence dot,
/// thread title, 1-line preview, timestamp, unread count pill, pinned indicator, and active state.
///
/// Items given the same [`ConversationItem::group`] share one selection mark that slides to
/// the item chosen. Put items of a list `t.spacing.s1` apart at most: never more than the item's
/// own side padding, so the list reads as one column of rows.
pub struct ConversationItem<S> {
    key: Key,
    title: String,
    preview: String,
    timestamp: String,
    initials: Option<String>,
    presence: Option<Presence>,
    tone: Option<Tone>,
    unread: u32,
    pinned: bool,
    selected: bool,
    avatar: bool,
    group: Option<Key>,
    on_press: Option<Action<S>>,
}

impl<S: 'static> ConversationItem<S> {
    /// Creates a conversation thread item.
    pub fn new(
        key: impl Into<Key>,
        title: impl Into<String>,
        preview: impl Into<String>,
        timestamp: impl Into<String>,
    ) -> ConversationItem<S> {
        ConversationItem {
            key: key.into(),
            title: title.into(),
            preview: preview.into(),
            timestamp: timestamp.into(),
            initials: None,
            presence: None,
            tone: None,
            unread: 0,
            pinned: false,
            selected: false,
            avatar: true,
            group: None,
            on_press: None,
        }
    }

    /// Overrides the auto-derived initials inside the avatar.
    pub fn initials(mut self, letters: impl Into<String>) -> Self {
        self.initials = Some(letters.into());
        self
    }

    /// Sets the live [`Presence`] status dot on the avatar.
    pub fn presence(mut self, state: Presence) -> Self {
        self.presence = Some(state);
        self
    }

    /// Overrides the avatar semantic tone.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// Displays an unread count pill when `count > 0` (`"99+"` above 99).
    pub fn unread(mut self, count: u32) -> Self {
        self.unread = count;
        self
    }

    /// Shows a pinned icon beside the timestamp when `true`.
    pub fn pinned(mut self, pinned: bool) -> Self {
        self.pinned = pinned;
        self
    }

    /// Marks this thread as currently active/selected.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Shows the avatar before the words (`true`, the default); without it the item is the
    /// title and the time, with the preview under them when there is one: a session of an
    /// agent, a thread with no person to it.
    pub fn avatar(mut self, on: bool) -> Self {
        self.avatar = on;
        self
    }

    /// Names the list the item is in (`"inbox"`): the selected item of a group is marked by
    /// one fill that slides from the item chosen before.
    pub fn group(mut self, list: impl Into<Key>) -> Self {
        self.group = Some(list.into());
        self
    }

    /// Called when the thread item is clicked or activated via keyboard.
    pub fn on_press(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_press = Some(Rc::new(f));
        self
    }

    /// Builds the conversation item element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let letters = self
            .initials
            .unwrap_or_else(|| derive_initials(&self.title));

        let mut avatar = Avatar::new(self.title.clone(), letters).size(34.0);
        if let Some(tone) = self.tone {
            avatar = avatar.tone(tone);
        }
        if let Some(pres) = self.presence {
            avatar = avatar.status(presence_tone(pres), pres.label());
            if pres == Presence::DoNotDisturb {
                avatar = avatar.status_bar(true);
            }
        }

        let mut top_row = row().w_full().align(Align::Center).gap(6.0).child(
            text(self.title.clone())
                .grow(1.0)
                .min_w(0.0)
                .font_size(t.text.sm.size)
                .weight(if self.selected || self.unread > 0 {
                    t.text.weight.semibold
                } else {
                    t.text.weight.medium
                })
                .color(c.text_strong)
                .max_lines(1),
        );
        if self.pinned {
            top_row = top_row.child(
                icon(Builtin::Pin)
                    .size(11.0)
                    .color(c.text_muted)
                    .el()
                    .shrink(0.0),
            );
        }
        top_row = top_row.child(
            text(self.timestamp.clone())
                .shrink(0.0)
                .font_size(t.text.xs.size)
                .color(c.text_muted)
                .wrap(false),
        );

        let mut bot_row = row().w_full().align(Align::Center).gap(6.0).child(
            text(self.preview.clone())
                .grow(1.0)
                .min_w(0.0)
                .font_size(t.text.sm.size)
                .color(if self.unread > 0 {
                    c.text_body
                } else {
                    c.text_muted
                })
                .max_lines(1),
        );
        if self.unread > 0 {
            bot_row = bot_row.child(
                Tag::new(count_words(self.unread))
                    .tone(Tone::Accent)
                    .build(cx),
            );
        }

        let a11y_label = if self.unread > 0 {
            format!("{}, {} unread, {}", self.title, self.unread, self.timestamp)
        } else {
            format!("{}, {}", self.title, self.timestamp)
        };

        let sliding = self.group.is_some();
        let mut item = row()
            .key(self.key.clone())
            .role(Role::ListItem)
            .label(a11y_label)
            .selected(self.selected)
            .w_full()
            .align(Align::Center)
            .gap(10.0)
            .pad_xy(ITEM_PAD_X, 8.0)
            .radius(t.radii.medium)
            .fill(if self.selected && !sliding {
                selected_fill(t)
            } else {
                Color::TRANSPARENT
            })
            .hover_fill(if self.selected {
                hover_selected(t)
            } else {
                hover(t)
            })
            .pressed_fill(held(t))
            .animate(quick(t));
        if let (Some(group), true) = (&self.group, self.selected) {
            item = item.child(selection_mark(
                format!("{}:mark", group.as_str()),
                el().key(format!("{}:mark", self.key.as_str()))
                    .absolute()
                    .start(0.0)
                    .end(0.0)
                    .top(0.0)
                    .bottom(0.0)
                    .radius(t.radii.medium)
                    .fill(selected_fill(t)),
            ));
        }
        if self.avatar {
            item = item.child(avatar.build(cx));
        }
        let mut words = col().grow(1.0).min_w(0.0).gap(2.0).child(top_row);
        if !self.preview.is_empty() {
            words = words.child(bot_row);
        }
        item = item.child(words);

        if let Some(on_p) = self.on_press {
            item = item.on_press_with(move |s, a| on_p(s, a));
        }
        pressable(t, item, false)
    }
}

// ---------------------------------------------------------------------------
// 5. TypingIndicator (Accessible 3-dot status, strictly 0 Hz when idle)
// ---------------------------------------------------------------------------

/// Accessible [`Role::Status`] 3-dot typing indicator (`"Ana is typing"`), with optional
/// `.bubble(bool)` wrapper.
///
/// Strictly `0 Hz` idle CPU: never calls `cx.phase` when `!active` or when `reduced_motion` is
/// enabled.
pub struct TypingIndicator {
    key: Key,
    label: String,
    active: bool,
    bubble: bool,
    tone: Tone,
}

impl TypingIndicator {
    /// Creates an active typing indicator with accessible status `label`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> TypingIndicator {
        TypingIndicator {
            key: key.into(),
            label: label.into(),
            active: true,
            bubble: false,
            tone: Tone::Accent,
        }
    }

    /// Toggles active animation; when `false`, renders empty and schedules zero timers.
    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    /// Wraps the indicator in a subtle chat bubble surface when `true`.
    pub fn bubble(mut self, bubble: bool) -> Self {
        self.bubble = bubble;
        self
    }

    /// Sets the semantic tone of the animated dots.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Builds the typing indicator element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        if !self.active {
            return el().key(self.key).h(0.0);
        }

        let t = cx.theme();
        let c = &t.colors;
        let dot_col = tone_color(t, self.tone);
        let reduced = cx.reduced_motion();
        let ask = (!reduced).then(|| cx.phased(TYPING_STEP));
        let phase = ask.map_or(1, |p| p.step % 6);

        let mut dots = row().align(Align::Center).gap(4.0).a11y_hidden(true);
        for i in 0..3u64 {
            let lit = (phase == i * 2) || (phase == i * 2 + 1);
            let op = if reduced {
                0.70 - (i as f32) * 0.14
            } else if lit {
                1.0
            } else {
                0.30
            };
            dots = dots.child(el().size(6.0, 6.0).radius(3.0).fill(dot_col).opacity(op));
        }

        let mut out = row()
            .key(self.key)
            .role(Role::Status)
            .label(self.label.clone())
            .busy(true)
            .align(Align::Center)
            .gap(8.0)
            .child(dots)
            .child(
                text(self.label)
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.medium)
                    .color(c.text_muted),
            );

        if self.bubble {
            out = out
                .pad_xy(12.0, 7.0)
                .radius(t.radii.pill)
                .fill(c.sunken)
                .border(1.0, c.line);
        }
        out.phased(ask)
    }
}

// ---------------------------------------------------------------------------
// 6. WorkingIndicator (Agent status pill, strictly 0 Hz when idle)
// ---------------------------------------------------------------------------

/// Agent working status indicator showing a fixed or cycling verb (`"Inspecting shaders…"`)
/// with a crisp vector arc indicator.
///
/// The arc turns on the renderer's clock, so a running indicator runs no view; only cycling
/// verbs ask the view's clock. Idle, or under reduced motion, nothing moves.
pub struct WorkingIndicator {
    key: Key,
    verbs: Vec<String>,
    idle_label: String,
    active: bool,
    tone: Tone,
    elapsed: Option<String>,
    quiet: bool,
    hint: Option<(String, String)>,
}

impl WorkingIndicator {
    /// Creates an active working indicator with a single verb (e.g. `"Inspecting shaders…"`).
    pub fn new(key: impl Into<Key>, verb: impl Into<String>) -> WorkingIndicator {
        WorkingIndicator {
            key: key.into(),
            verbs: vec![verb.into()],
            idle_label: "Ready".to_string(),
            active: true,
            tone: Tone::Accent,
            elapsed: None,
            quiet: false,
            hint: None,
        }
    }

    /// Replaces the verb list with cycling verbs shown while active.
    pub fn verbs(mut self, verbs: impl IntoIterator<Item = impl Into<String>>) -> Self {
        let collected: Vec<String> = verbs.into_iter().map(Into::into).collect();
        if !collected.is_empty() {
            self.verbs = collected;
        }
        self
    }

    /// Sets the label shown when `active(false)` (default `"Ready"`).
    pub fn idle_label(mut self, label: impl Into<String>) -> Self {
        self.idle_label = label.into();
        self
    }

    /// Sets whether the agent is actively working (`false` = `0 Hz` calm idle state).
    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }

    /// Sets the semantic tone of the active indicator.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// The time the work has taken so far ("12s"), quiet after the verb. Tools are not told
    /// it: a status that changed every second would be read out every second.
    pub fn elapsed(mut self, time: impl Into<String>) -> Self {
        self.elapsed = Some(time.into());
        self
    }

    /// Draws the indicator as a quiet line across its box, the verb shimmering, with no pill:
    /// the status line over a composer, its spinner and verb in the columns of the icons and
    /// titles of the transcript's rows above it.
    pub fn quiet(mut self, on: bool) -> Self {
        self.quiet = on;
        self
    }

    /// A key and what it does, at the end of the line (`"esc"`, `"Stop"`).
    pub fn hint(mut self, keycap: impl Into<String>, words: impl Into<String>) -> Self {
        self.hint = Some((keycap.into(), words.into()));
        self
    }

    /// Builds the working indicator element.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();

        if !self.active {
            return Tag::new(self.idle_label.clone())
                .size(TagSize::Large)
                .icon(Builtin::CircleCheck)
                .build(cx)
                .key(self.key)
                .role(Role::Status)
                .label(self.idle_label);
        }

        let reduced = cx.reduced_motion();
        // The verbs are the status an assistive tool reads: they turn on the plain clock, which
        // is not held while the indicator is out of sight. One verb asks no clock at all.
        let verb_idx = if self.verbs.len() > 1 && !reduced {
            (cx.phase(WORKING_STEP * VERB_STEPS) as usize) % self.verbs.len()
        } else {
            0
        };
        let label = self
            .verbs
            .get(verb_idx)
            .cloned()
            .unwrap_or_else(|| "Working…".to_string());

        let accent = tone_color(t, self.tone);
        let s = 14.0f32;
        let r = 5.25f32;
        let view = Rect::new(0.0, 0.0, s, s);
        let mut ring = Path::new();
        ring.arc(Point::new(s * 0.5, s * 0.5), r, r, -FRAC_PI_2, TAU);

        // The lit arc turns on the renderer's clock, a whole turn a loop: a running status
        // costs no view run. Under reduced motion it stays at the top; it is another arc then
        // (`:arc:still`), so the one that turns starts again when motion comes back.
        let arc_key = if reduced {
            format!("{}:arc:still", self.key.as_str())
        } else {
            format!("{}:arc", self.key.as_str())
        };
        let mut arc = path(ring.clone())
            .key(arc_key)
            .view_box(view)
            .size(s, s)
            .absolute()
            .start(0.0)
            .top(0.0)
            .path_stroke(accent, 1.75)
            .stroke_cap(Cap::Round)
            .trim(0.0, 0.32);
        if !reduced {
            arc = arc.enter(
                Transition::new(
                    weft::motion::Motion::linear(WORKING_TURN)
                        .repeat(weft::motion::Repeat::Forever, false),
                )
                .turn(-360.0),
            );
        }
        let spinner = el()
            .size(s, s)
            .shrink(0.0)
            .a11y_hidden(true)
            .child(
                path(ring)
                    .view_box(view)
                    .size(s, s)
                    .path_stroke(accent.with_alpha(0.24), 1.75),
            )
            .child(arc);

        if self.quiet {
            let c = &t.colors;
            let mut line = row()
                .key(self.key.clone())
                .role(Role::Status)
                .label(label.clone())
                .busy(true)
                .w_full()
                .h(32.0)
                .pad_start(crate::disclosure::disclosure_glyph_start(t))
                .pad_end(t.spacing.s3)
                .gap(t.spacing.s2)
                .align(Align::Center)
                .child(spinner)
                .child(
                    crate::look::shimmer_text(
                        cx,
                        Key::from(format!("{}:verb", self.key.as_str())),
                        &label,
                        weft::Family::Text,
                        t.text.sm.size,
                        t.text.weight.medium,
                        c.text_strong,
                    )
                    .shrink(0.0)
                    .a11y_hidden(true),
                );
            if let Some(time) = self.elapsed {
                line = line.child(
                    text(time)
                        .family(weft::Family::Mono)
                        .font_size(t.text.xs.size)
                        .color(c.text_muted)
                        .wrap(false)
                        .a11y_hidden(true),
                );
            }
            line = line.child(el().grow(1.0));
            if let Some((keycap, words)) = self.hint {
                line = line.child(
                    row()
                        .gap(6.0)
                        .align(Align::Center)
                        .a11y_hidden(true)
                        .child(
                            crate::kbd::Kbd::new([keycap])
                                .variant(crate::kbd::KbdVariant::Subtle)
                                .build(cx),
                        )
                        .child(text(words).font_size(t.text.xs.size).color(c.text_muted)),
                );
            }
            return line;
        }
        let mut pill = row()
            .key(self.key)
            .role(Role::Status)
            .label(label.clone())
            .busy(true)
            .align(Align::Center)
            .gap(8.0)
            .pad_xy(11.0, 6.0)
            .radius(t.radii.pill)
            .fill(tone_tint(t, self.tone))
            .border(
                1.0,
                accent.with_alpha(if t.scheme.is_dark() { 0.40 } else { 0.30 }),
            )
            .child(spinner)
            .child(
                text(label)
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.medium)
                    .color(tone_ink(t, self.tone)),
            );
        if let Some(time) = self.elapsed {
            pill = pill.child(
                text(time)
                    .family(weft::Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(tone_ink(t, self.tone))
                    .wrap(false)
                    .a11y_hidden(true),
            );
        }
        pill
    }
}

// ---------------------------------------------------------------------------
// 7. VoiceVisualizer (Orb + Bars reactive audio states, 0 Hz when Idle)
// ---------------------------------------------------------------------------

/// Lifecycle state of a [`VoiceVisualizer`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VoiceState {
    /// Resting idle state (strictly `0 Hz`, zero timers).
    #[default]
    Idle,
    /// Capturing live microphone audio.
    Listening,
    /// Processing / reasoning on utterance.
    Thinking,
    /// Synthesizing spoken reply.
    Speaking,
}

impl VoiceState {
    /// Human-readable status label for this voice state.
    pub fn label(self) -> &'static str {
        match self {
            VoiceState::Idle => "Idle",
            VoiceState::Listening => "Listening",
            VoiceState::Thinking => "Thinking",
            VoiceState::Speaking => "Speaking",
        }
    }

    /// Semantic tone for this voice state.
    pub fn tone(self) -> Tone {
        match self {
            VoiceState::Idle => Tone::Neutral,
            VoiceState::Listening => Tone::Accent,
            VoiceState::Thinking => Tone::Warning,
            VoiceState::Speaking => Tone::Success,
        }
    }

    /// Center vector icon corresponding to this voice state.
    pub fn icon(self) -> Builtin {
        match self {
            VoiceState::Idle | VoiceState::Listening => Builtin::Microphone,
            VoiceState::Thinking => Builtin::Brain,
            VoiceState::Speaking => Builtin::Volume,
        }
    }
}

/// Visual presentation style of a [`VoiceVisualizer`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VoiceVariant {
    /// Concentric GPU vector `Path` reactive rings around a glowing core.
    #[default]
    Orb,
    /// Symmetrical array of reactive vertical audio bars.
    Bars,
}

/// Computes normalized symmetrical bar heights (`0.12..=1.0`) for [`VoiceVariant::Bars`] given
/// finite-guarded `loudness`, `state`, `phase` (radians), and bar `count`.
pub fn voice_bar_levels(loudness: f32, state: VoiceState, phase: f32, count: usize) -> Vec<f32> {
    let n = count.clamp(3, 25);
    let loud = if loudness.is_finite() {
        loudness.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let ph = if phase.is_finite() { phase } else { 0.0 };
    let mid = (n - 1) as f32 * 0.5;
    let denom = mid.max(1.0);

    (0..n)
        .map(|i| {
            let dist = ((i as f32 - mid) / denom).abs(); // 0 at center, 1 at edge
            let env = 1.0 - dist * 0.62;
            let level = match state {
                VoiceState::Idle => 0.14 + (1.0 - dist) * 0.08,
                VoiceState::Listening => {
                    let ripple = 0.84 + 0.16 * (ph + dist * 3.2).sin();
                    0.18 + loud * 0.80 * env * ripple
                }
                VoiceState::Thinking => {
                    let wave = 0.5 + 0.5 * (ph - i as f32 * 0.7).sin();
                    0.20 + (0.25 + loud * 0.45) * env * wave
                }
                VoiceState::Speaking => {
                    let harmonic = 0.76 + 0.24 * (ph * 1.5 + dist * 4.5).cos();
                    0.22 + (0.28 + loud * 0.72) * env * harmonic
                }
            };
            level.clamp(0.12, 1.0)
        })
        .collect()
}

/// Audio-reactive voice state visualizer in [`VoiceVariant::Orb`] (GPU `Path` concentric rings)
/// or [`VoiceVariant::Bars`] (symmetrical bar array) form.
///
/// Strictly `0 Hz` idle CPU: never calls `cx.phase` when `state == VoiceState::Idle` or when
/// `reduced_motion` is enabled.
pub struct VoiceVisualizer<S> {
    key: Key,
    state: VoiceState,
    variant: VoiceVariant,
    loudness: f32,
    size: f32,
    bars: usize,
    label: Option<String>,
    on_press: Option<Action<S>>,
}

impl<S: 'static> VoiceVisualizer<S> {
    /// Creates a voice visualizer in `state` with `loudness` (`0.0..=1.0`).
    pub fn new(key: impl Into<Key>, state: VoiceState, loudness: f32) -> VoiceVisualizer<S> {
        let clamped = if loudness.is_finite() {
            loudness.clamp(0.0, 1.0)
        } else {
            0.0
        };
        VoiceVisualizer {
            key: key.into(),
            state,
            variant: VoiceVariant::Orb,
            loudness: clamped,
            size: 88.0,
            bars: 9,
            label: None,
            on_press: None,
        }
    }

    /// Selects [`VoiceVariant::Orb`] or [`VoiceVariant::Bars`].
    pub fn variant(mut self, variant: VoiceVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Sets the visualizer diameter (for `Orb`) or stage height (for `Bars`), clamped `44..=180`.
    pub fn size(mut self, px: f32) -> Self {
        let v = if px.is_finite() { px } else { 88.0 };
        self.size = v.clamp(44.0, 180.0);
        self
    }

    /// Sets the number of bars in [`VoiceVariant::Bars`] (default `9`, clamped `3..=25`).
    pub fn bars(mut self, count: usize) -> Self {
        self.bars = count.clamp(3, 25);
        self
    }

    /// Overrides the visible/accessible caption (defaults to `state.label()`).
    pub fn label(mut self, words: impl Into<String>) -> Self {
        self.label = Some(words.into());
        self
    }

    /// Optional click handler (e.g. to cycle states or toggle listening).
    pub fn on_press(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_press = Some(Rc::new(f));
        self
    }

    /// Builds the voice visualizer element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let dark = t.scheme.is_dark();
        let tone = self.state.tone();
        let accent = if self.state == VoiceState::Idle {
            c.text_muted
        } else {
            tone_color(t, tone)
        };
        let caption = self.label.unwrap_or_else(|| self.state.label().to_string());

        // Strict 0 Hz idle guarantee: NEVER invoke cx.phase when Idle or reduced_motion.
        let ask =
            (self.state != VoiceState::Idle && !cx.reduced_motion()).then(|| cx.phased(VOICE_STEP));
        let phase_rad = ask.map_or(0.0, |p| (p.step % 32) as f32 / 32.0 * TAU);

        let visual = match self.variant {
            VoiceVariant::Orb => {
                let sz = self.size;
                let half = sz * 0.5;
                let view = Rect::new(0.0, 0.0, sz, sz);
                let pulse = if self.state == VoiceState::Idle {
                    0.0
                } else {
                    0.06 * phase_rad.sin()
                };
                let energy = if self.state == VoiceState::Idle {
                    0.0
                } else {
                    (self.loudness + pulse).clamp(0.08, 1.0)
                };

                let core_r = (sz * (0.21 + energy * 0.06)).min(half - 4.0);
                let mid_r = (sz * (0.30 + energy * 0.09)).min(half - 3.0);
                let outer_r = (sz * (0.37 + energy * 0.11)).min(half - 1.5);

                let circle_path = |r: f32| {
                    let mut p = Path::new();
                    p.arc(Point::new(half, half), r, r, -FRAC_PI_2, TAU);
                    p
                };

                let outer_alpha = if self.state == VoiceState::Idle {
                    0.18
                } else if dark {
                    0.34
                } else {
                    0.28
                };
                let mid_alpha = if self.state == VoiceState::Idle {
                    0.26
                } else if dark {
                    0.55
                } else {
                    0.46
                };

                el().size(sz, sz)
                    .shrink(0.0)
                    .a11y_hidden(true)
                    .child(
                        path(circle_path(outer_r))
                            .view_box(view)
                            .size(sz, sz)
                            .absolute()
                            .left(0.0)
                            .top(0.0)
                            .path_fill(accent.with_alpha(if self.state == VoiceState::Idle {
                                0.05
                            } else {
                                0.10
                            }))
                            .path_stroke(accent.with_alpha(outer_alpha), 1.25),
                    )
                    .child(
                        path(circle_path(mid_r))
                            .view_box(view)
                            .size(sz, sz)
                            .absolute()
                            .left(0.0)
                            .top(0.0)
                            .path_fill(accent.with_alpha(if self.state == VoiceState::Idle {
                                0.08
                            } else {
                                0.18
                            }))
                            .path_stroke(accent.with_alpha(mid_alpha), 1.5),
                    )
                    .child(
                        path(circle_path(core_r))
                            .view_box(view)
                            .size(sz, sz)
                            .absolute()
                            .left(0.0)
                            .top(0.0)
                            .path_fill(if self.state == VoiceState::Idle {
                                c.sunken
                            } else {
                                accent
                            })
                            .path_stroke(accent, 1.5),
                    )
                    .child(
                        el().absolute()
                            .left(0.0)
                            .top(0.0)
                            .size(sz, sz)
                            .center()
                            .child(
                                icon(self.state.icon())
                                    .size((sz * 0.22).clamp(13.0, 22.0))
                                    .color(if self.state == VoiceState::Idle {
                                        c.text_muted
                                    } else {
                                        c.on_accent
                                    })
                                    .el(),
                            ),
                    )
            }
            VoiceVariant::Bars => {
                let levels = voice_bar_levels(self.loudness, self.state, phase_rad, self.bars);
                let stage_h = (self.size * 0.72).clamp(36.0, 120.0);
                let bar_w = if self.bars <= 9 { 6.0 } else { 4.5 };
                let bar_gap = if self.bars <= 9 { 5.0 } else { 3.5 };
                let mut bar_row = row()
                    .h(stage_h)
                    .align(Align::Center)
                    .justify(Justify::Center)
                    .gap(bar_gap)
                    .a11y_hidden(true);

                for (bi, lvl) in levels.into_iter().enumerate() {
                    let bh = (lvl * stage_h).max(6.0);
                    let mut bar = el()
                        .key(format!("{}:bar{bi}", self.key))
                        .w(bar_w)
                        .h(bh)
                        .radius(bar_w * 0.5)
                        .fill(if self.state == VoiceState::Idle {
                            c.line_strong
                        } else {
                            accent
                        });
                    if self.state == VoiceState::Idle || cx.reduced_motion() {
                        bar = bar.animate(gentle(t));
                    }
                    bar_row = bar_row.child(bar);
                }
                row()
                    .h(self.size)
                    .align(Align::Center)
                    .justify(Justify::Center)
                    .child(bar_row)
            }
        };

        let status_pill = Tag::new(caption.clone())
            .tone(tone)
            .size(TagSize::Medium)
            .build(cx);

        let mut card = Card::new()
            .key(self.key)
            .style(CardStyle::Raised)
            .pad(14.0)
            .child(visual)
            .child(status_pill);
        let pressable_card = self.on_press.is_some();
        if let Some(on_p) = self.on_press {
            card = card.on_press(format!("Voice: {caption}"), move |s, a| on_p(s, a));
        }
        let mut card = card
            .build(cx)
            .busy(self.state != VoiceState::Idle)
            .align(Align::Center)
            .justify(Justify::Center);
        if !pressable_card {
            card = card.role(Role::Status).label(format!("Voice: {caption}"));
        }
        card.phased(ask)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choosing_a_category_ends_the_search_so_the_tab_shows_its_emojis() {
        let mut m = EmojiPickerModel::new();
        m.set_query("rock");
        m.set_category(EmojiCategory::Nature);
        assert_eq!(m.query(), "");
        assert_eq!(m.category(), EmojiCategory::Nature);
    }

    #[test]
    fn filter_emojis_searches_across_all_categories_and_by_category() {
        let catalog = default_emojis();
        assert!(catalog.len() >= 40);

        // Category filter when query is empty
        let hands = filter_emojis(&catalog, Some(EmojiCategory::Hands), "");
        assert!(!hands.is_empty());
        assert!(hands.iter().all(|e| e.category == EmojiCategory::Hands));

        // Non-empty query ignores active category and matches keywords case-insensitively
        let deploy = filter_emojis(&catalog, Some(EmojiCategory::Nature), "DEPLOY");
        assert!(deploy.iter().any(|e| e.name == "rocket"));

        // Non-matching query returns empty
        assert!(filter_emojis(&catalog, Some(EmojiCategory::Smileys), "zzzz-nope").is_empty());
    }

    #[test]
    fn voice_bar_levels_is_finite_guarded_and_symmetrical() {
        let idle = voice_bar_levels(f32::NAN, VoiceState::Idle, f32::INFINITY, 9);
        assert_eq!(idle.len(), 9);
        assert!(
            idle.iter()
                .all(|v| v.is_finite() && *v >= 0.12 && *v <= 1.0)
        );
        // Symmetrical in Idle
        assert!((idle[0] - idle[8]).abs() < 1e-5);
        assert!(idle[4] > idle[0]);

        let active = voice_bar_levels(0.75, VoiceState::Listening, 0.0, 9);
        assert!(active[4] > idle[4]);
    }

    #[test]
    fn voice_state_and_message_role_metadata() {
        assert_eq!(VoiceState::Idle.tone(), Tone::Neutral);
        assert_eq!(VoiceState::Listening.tone(), Tone::Accent);
        assert_eq!(VoiceState::Thinking.tone(), Tone::Warning);
        assert_eq!(VoiceState::Speaking.tone(), Tone::Success);
        assert_eq!(MessageRole::Assistant.tone(), Tone::Success);
        assert_eq!(MessageRole::User.label(), "You");
    }

    #[test]
    fn form_error_item_builder_preserves_fields() {
        let item = FormErrorItem::new("email-input", "Enter a valid email address")
            .field_label("Work email");
        assert_eq!(item.field_id, "email-input");
        assert_eq!(item.field_label.as_deref(), Some("Work email"));
        assert_eq!(item.message, "Enter a valid email address");
    }
}
