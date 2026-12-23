//! The small parts of an assistant: its voice as an orb, what an answer can be done with, its
//! sources, the model and how full it is, what to ask next, a run in steps, what changed, and
//! a question before it acts.

use std::rc::Rc;
use std::sync::LazyLock;

use weft::motion::Transition;
use weft::{
    Act, Align, Builtin, Color, ColorExt, Cross, Cx, El, Family, Justify, Key, KeyEvent, Live,
    Path, Placement, Point, Rect, Role, Shader, Side, col, el, icon, overlay, path, row, shader,
    text, wrap_row,
};

use super::{caption, rule, share, strong, words};
use crate::button::{Button, ButtonSize, ButtonVariant, CopyButton, IconButton};
use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::look::{
    Action, Handler, Press, Pressing, collapse_exit, disclosure_body, drawn_check, expand_spring,
    overlay_surface, popover_enter, popover_exit, pressable, reveal_slip, scaled, stagger_enter,
    tone_color, tone_ink, tone_tint,
};
use crate::persona::derive_initials;
use crate::progress::Spinner;
use crate::values::MiddleTruncate;

static ORB: LazyLock<Shader> =
    LazyLock::new(|| Shader::picture(include_str!("orb.wgsl")).expect("the orb shader compiles"));

/// What a voice is doing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VoiceOrbState {
    /// Waiting.
    #[default]
    Idle,
    /// Hearing the person.
    Listening,
    /// Working on an answer.
    Thinking,
    /// Saying it.
    Speaking,
}

/// A ball of light for a voice: calm when idle, its edge and glow following the loudness while
/// it listens and speaks, turning while it thinks. Under reduced motion it holds still and only
/// its size and glow tell the state.
pub struct VoiceOrb<S> {
    key: Key,
    name: String,
    state: VoiceOrbState,
    state_words: String,
    level: f32,
    size: f32,
    tint: Option<(Color, Color)>,
    on_press: Option<Action<S>>,
}

impl<S: 'static> VoiceOrb<S> {
    /// An orb called `name` ("Voice"), in `state`, which `state_words` says ("Listening").
    pub fn new(
        key: impl Into<Key>,
        name: impl Into<String>,
        state: VoiceOrbState,
        state_words: impl Into<String>,
    ) -> VoiceOrb<S> {
        VoiceOrb {
            key: key.into(),
            name: name.into(),
            state,
            state_words: state_words.into(),
            level: 0.0,
            size: 160.0,
            tint: None,
            on_press: None,
        }
    }

    /// How loud the voice is now, 0 to 1.
    pub fn level(mut self, level: f32) -> Self {
        self.level = if level.is_finite() {
            level.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self
    }

    /// Its width and height, px.
    pub fn size(mut self, px: f32) -> Self {
        self.size = px.clamp(32.0, 480.0);
        self
    }

    /// Its two colours, in place of the theme's accent and a white light.
    pub fn tint(mut self, from: Color, to: Color) -> Self {
        self.tint = Some((from, to));
        self
    }

    /// Runs when it is pressed: start or stop listening.
    pub fn on_press(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_press = Some(Rc::new(f));
        self
    }

    /// Builds the orb.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let (accent, light) = self.tint.unwrap_or((t.colors.accent, Color::hex(0xF4F7FF)));
        let state = match self.state {
            VoiceOrbState::Idle => 0.0,
            VoiceOrbState::Listening => 1.0,
            VoiceOrbState::Thinking => 2.0,
            VoiceOrbState::Speaking => 3.0,
        };
        let size = self.size;
        let ball = shader(&ORB)
            .shader_values(vec![
                state, self.level, accent.r, accent.g, accent.b, 1.0, light.r, light.g, light.b,
                1.0,
            ])
            .shader_plays(!cx.reduced_motion())
            .size(size, size)
            .a11y_hidden(true);
        let mut orb = el()
            .key(self.key)
            .role(Role::Status)
            .label(self.name)
            .value_text(self.state_words.clone())
            .live(Live::Polite)
            .size(size, size)
            .shrink(0.0)
            .radius(size / 2.0)
            .child(ball);
        if let Some(f) = self.on_press {
            orb = orb
                .role(Role::Button)
                .on_press_with(move |s, a| f(s, a))
                .press(t, Press::Card);
            orb = pressable(t, orb, false);
        }
        orb
    }
}

/// The words of [`AnswerActions`].
#[derive(Clone, Debug)]
pub struct AnswerLabels {
    /// The group's name ("Answer").
    pub name: String,
    /// The press that copies it ("Copy").
    pub copy: String,
    /// The press that asks again ("Try again").
    pub retry: String,
    /// The press that rates it well ("Good answer").
    pub good: String,
    /// The press that rates it badly ("Bad answer").
    pub bad: String,
    /// Said after a rating ("Thanks for the feedback").
    pub thanks: String,
}

/// The row under an answer: copy it, ask again, rate it. A rating pressed again is taken back.
pub struct AnswerActions<S> {
    key: Key,
    labels: AnswerLabels,
    answer: String,
    copied: bool,
    rating: Option<bool>,
    on_copy: Option<Action<S>>,
    on_retry: Option<Action<S>>,
    on_rate: Option<Handler<S, Option<bool>>>,
}

impl<S: 'static> AnswerActions<S> {
    /// The actions on `answer`, which the copy press puts on the clipboard.
    pub fn new(
        key: impl Into<Key>,
        labels: AnswerLabels,
        answer: impl Into<String>,
    ) -> AnswerActions<S> {
        AnswerActions {
            key: key.into(),
            labels,
            answer: answer.into(),
            copied: false,
            rating: None,
            on_copy: None,
            on_retry: None,
            on_rate: None,
        }
    }

    /// Whether it was just copied.
    pub fn copied(mut self, on: bool) -> Self {
        self.copied = on;
        self
    }

    /// The rating given: `true` for good.
    pub fn rating(mut self, rating: Option<bool>) -> Self {
        self.rating = rating;
        self
    }

    /// Runs when it is copied.
    pub fn on_copy(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_copy = Some(Rc::new(f));
        self
    }

    /// Runs when it is to be answered again.
    pub fn on_retry(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_retry = Some(Rc::new(f));
        self
    }

    /// Told the rating asked for.
    pub fn on_rate(mut self, f: impl Fn(&mut S, &mut Act, Option<bool>) + 'static) -> Self {
        self.on_rate = Some(Rc::new(f));
        self
    }

    /// Builds the row.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let key = self.key.as_str().to_string();
        let l = self.labels;
        let mut copy = CopyButton::new(format!("{key}:copy"), l.copy, self.answer, self.copied);
        if let Some(f) = self.on_copy {
            copy = copy.on_copy(move |s, a| f(s, a));
        }
        let mut line = wrap_row()
            .key(self.key)
            .role(Role::Group)
            .label(l.name)
            .align(Align::Center)
            .gap(t.spacing.s1)
            .child(copy.build(cx));
        if let Some(f) = self.on_retry {
            line = line.child(
                IconButton::new(format!("{key}:retry"), l.retry, Builtin::Refresh)
                    .size(ButtonSize::Compact)
                    .on_press(move |s, a| f(s, a))
                    .build(cx),
            );
        }
        for (good, name) in [(true, l.good), (false, l.bad)] {
            let on = self.rating == Some(good);
            let suffix = if good { "good" } else { "bad" };
            let mut press = IconButton::new(format!("{key}:{suffix}"), name, Builtin::ThumbsUp)
                .size(ButtonSize::Compact)
                .selected(on);
            if let Some(f) = self.on_rate.clone() {
                let next = (!on).then_some(good);
                press = press.on_press(move |s, a| f(s, a, next));
            }
            let mut thumb = press.build(cx);
            if !good {
                // The same hand, turned over.
                thumb = thumb.rotate(180.0);
            }
            line = line.child(thumb);
        }
        if self.rating.is_some() {
            line = line.child(
                el().key(format!("{key}:thanks"))
                    .enter(reveal_slip(4.0))
                    .exit(collapse_exit(t))
                    .live(Live::Polite)
                    .margin_start(t.spacing.s1)
                    .child(caption(t, l.thanks)),
            );
        }
        line
    }
}

/// A place an answer drew on.
#[derive(Clone, Debug)]
pub struct SourceLink {
    /// Its id.
    pub id: String,
    /// The title of the page or file.
    pub title: String,
    /// Where it is from ("docs.example.org").
    pub site: String,
}

impl SourceLink {
    /// The source `title` from `site`.
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        site: impl Into<String>,
    ) -> SourceLink {
        SourceLink {
            id: id.into(),
            title: title.into(),
            site: site.into(),
        }
    }
}

/// The sources of an answer as a small stack of marks with their count; pressed, it lists them.
pub struct SourceStack<S> {
    key: Key,
    label: String,
    sources: Vec<SourceLink>,
    open: bool,
    on_toggle: Option<Handler<S, bool>>,
    on_open: Option<Handler<S, String>>,
}

impl<S: 'static> SourceStack<S> {
    /// The `sources`; `label` says how many, in the app's words ("4 sources").
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        sources: impl IntoIterator<Item = SourceLink>,
        open: bool,
    ) -> SourceStack<S> {
        SourceStack {
            key: key.into(),
            label: label.into(),
            sources: sources.into_iter().collect(),
            open,
            on_toggle: None,
            on_open: None,
        }
    }

    /// Told whether the list is to be open.
    pub fn on_toggle(mut self, f: impl Fn(&mut S, &mut Act, bool) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }

    /// Told the id of a source pressed.
    pub fn on_open(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_open = Some(Rc::new(f));
        self
    }

    /// Builds the stack.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let trigger = format!("{key}:trigger");
        let mark = |s: &SourceLink, i: usize| {
            const TONES: [Tone; 4] = [Tone::Accent, Tone::Success, Tone::Warning, Tone::Danger];
            let tone = TONES[i % TONES.len()];
            el().size(22.0, 22.0)
                .shrink(0.0)
                .center()
                .radius(11.0)
                .fill(c.raised.mix(tone_color(t, tone), 0.18))
                .border(1.5, c.raised)
                .a11y_hidden(true)
                .child(
                    text(derive_initials(&s.site).chars().take(1).collect::<String>())
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.bold)
                        .color(tone_ink(t, tone)),
                )
        };
        let mut marks = row().shrink(0.0).a11y_hidden(true);
        for (i, s) in self.sources.iter().take(3).enumerate() {
            let mut m = mark(s, i);
            if i > 0 {
                m = m.margin_start(-7.0);
            }
            marks = marks.child(m);
        }
        let open = self.open;
        let mut button = row()
            .key(trigger.as_str())
            .role(Role::Button)
            .label(self.label.clone())
            .expanded(open)
            .align(Align::Center)
            .gap(t.spacing.s2)
            .min_h(scaled(t, 28.0))
            .pad_xy(t.spacing.s2, 0.0)
            .radius(t.radii.pill)
            .border(1.0, c.line)
            .hover_fill(crate::look::hover(t))
            .child(marks)
            .child(caption(t, self.label.clone()).color(c.text_body));
        if let Some(f) = self.on_toggle.clone() {
            button = button.on_press_with(move |s, a| f(s, a, !open));
        }
        let mut root = col().align(Align::Start).child(pressable(t, button, false));
        if open && !self.sources.is_empty() {
            let mut list = overlay_surface(t, overlay())
                .key(format!("{key}:list"))
                .role(Role::Dialog)
                .label(self.label)
                .anchor(trigger.as_str())
                .placement(
                    Placement::default()
                        .side(Side::Bottom)
                        .cross(Cross::Start)
                        .gap(4.0),
                )
                .w(scaled(t, 280.0))
                .pad(t.spacing.s1)
                .enter(popover_enter(t))
                .exit(popover_exit(t))
                .initial_focus(format!("{key}:source:0"));
            for (i, s) in self.sources.iter().enumerate() {
                let mut line = row()
                    .key(format!("{key}:source:{i}"))
                    .role(Role::Link)
                    .label(format!("{}, {}", s.title, s.site))
                    .w_full()
                    .align(Align::Center)
                    .gap(t.spacing.s3)
                    .pad(t.spacing.s2)
                    .radius(t.radii.small)
                    .hover_fill(crate::look::hover(t))
                    .child(mark(s, i))
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .child(words(t, s.title.clone(), c.text_strong).max_lines(1))
                            .child(caption(t, s.site.clone()).max_lines(1)),
                    );
                if let Some(f) = self.on_open.clone() {
                    let id = s.id.clone();
                    line = line.on_press_with(move |s, a| f(s, a, id.clone()));
                }
                list = list.child(pressable(t, line, false));
            }
            if let Some(f) = self.on_toggle {
                list = list.on_dismiss_with(move |s, a| f(s, a, false));
            }
            root = root.child(list);
        }
        root.key(self.key)
    }
}

/// A model the app can use.
#[derive(Clone, Debug)]
pub struct ModelOption {
    /// Its id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// What it is good at.
    pub note: String,
    /// A word on it ("New").
    pub badge: String,
}

impl ModelOption {
    /// The model `id`, called `name`.
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> ModelOption {
        ModelOption {
            id: id.into(),
            name: name.into(),
            note: String::new(),
            badge: String::new(),
        }
    }

    /// What it is good at.
    pub fn note(mut self, words: impl Into<String>) -> Self {
        self.note = words.into();
        self
    }

    /// A word on it.
    pub fn badge(mut self, words: impl Into<String>) -> Self {
        self.badge = words.into();
        self
    }
}

/// Whether a [`ModelPicker`] is open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ModelPickerModel {
    open: bool,
}

impl ModelPickerModel {
    /// Whether the list is open.
    pub fn is_open(&self) -> bool {
        self.open
    }
}

/// The model in use, small enough for the line under a composer, with a list to change it: the
/// arrows walk it, Enter takes one, Escape closes.
pub struct ModelPicker<S> {
    key: Key,
    label: String,
    options: Vec<ModelOption>,
    chosen: String,
    model: ModelPickerModel,
    get: fn(&mut S) -> &mut ModelPickerModel,
    on_choose: Option<Handler<S, String>>,
}

impl<S: 'static> ModelPicker<S> {
    /// The picker named `label` ("Model") with the id `chosen`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        options: impl IntoIterator<Item = ModelOption>,
        chosen: impl Into<String>,
        model: &ModelPickerModel,
        get: fn(&mut S) -> &mut ModelPickerModel,
    ) -> ModelPicker<S> {
        ModelPicker {
            key: key.into(),
            label: label.into(),
            options: options.into_iter().collect(),
            chosen: chosen.into(),
            model: *model,
            get,
            on_choose: None,
        }
    }

    /// Told the id chosen.
    pub fn on_choose(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_choose = Some(Rc::new(f));
        self
    }

    /// Builds the picker.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let trigger = format!("{key}:trigger");
        let get = self.get;
        let open = self.model.open;
        let count = self.options.len();
        let at = self.options.iter().position(|o| o.id == self.chosen);
        let shown = at.map(|i| self.options[i].name.clone()).unwrap_or_default();
        let button = Button::new(trigger.as_str(), shown)
            .variant(ButtonVariant::Ghost)
            .size(ButtonSize::Compact)
            .icon(Builtin::Sparkle)
            .trailing_icon(Builtin::ChevronDown)
            .expanded(open)
            .on_press(move |s, _| get(s).open = !open)
            .build(cx)
            .describe(self.label.clone());
        let mut root = col().key(self.key).align(Align::Start).child(button);
        if open && count > 0 {
            let row_key = {
                let key = key.clone();
                move |i: usize| format!("{key}:option:{i}")
            };
            let mut list = overlay_surface(t, overlay())
                .key(format!("{key}:list"))
                .role(Role::Menu)
                .label(self.label)
                .anchor(trigger.as_str())
                .placement(
                    Placement::default()
                        .side(Side::Bottom)
                        .cross(Cross::Start)
                        .gap(4.0),
                )
                .w(scaled(t, 260.0))
                .pad(t.spacing.s1)
                .enter(popover_enter(t))
                .exit(popover_exit(t))
                .initial_focus(row_key(at.unwrap_or(0)))
                .on_dismiss_with(move |s, a| {
                    get(s).open = false;
                    a.focus(trigger.clone());
                });
            for (i, o) in self.options.into_iter().enumerate() {
                let on = Some(i) == at;
                let mut name = row()
                    .align(Align::Center)
                    .gap(t.spacing.s2)
                    .child(words(t, o.name.clone(), c.text_strong).weight(t.text.weight.medium));
                if !o.badge.is_empty() {
                    name = name.child(
                        crate::tag::Tag::new(o.badge)
                            .size(crate::tag::TagSize::Small)
                            .tone(Tone::Accent)
                            .build(cx),
                    );
                }
                let mut line = row()
                    .key(row_key(i))
                    .role(Role::MenuItem)
                    .label(o.name)
                    .describe(o.note.clone())
                    .checked(on)
                    .w_full()
                    .align(Align::Center)
                    .gap(t.spacing.s2)
                    .pad(t.spacing.s2)
                    .radius(t.radii.small)
                    .hover_fill(crate::look::hover(t))
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .child(name)
                            .child(caption(t, o.note)),
                    );
                if on {
                    line = line.child(icon(Builtin::Check).size(14.0).color(c.accent).el());
                }
                let choose = self.on_choose.clone();
                let id = o.id;
                line = line.on_press_with(move |s, a| {
                    get(s).open = false;
                    if let Some(f) = &choose {
                        f(s, a, id.clone());
                    }
                });
                list = list.child(pressable(t, line, false));
            }
            let from = (0..count).find(|&i| cx.is_focused(&row_key(i))).or(at);
            list = list.on_key_with(move |_, a, ev: &KeyEvent| {
                let to = match ev.key.as_str() {
                    "ArrowDown" => from.map_or(0, |i| (i + 1) % count),
                    "ArrowUp" => from.map_or(count - 1, |i| (i + count - 1) % count),
                    "Home" => 0,
                    "End" => count - 1,
                    _ => return false,
                };
                a.focus(row_key(to));
                true
            });
            root = root.child(list);
        }
        root
    }
}

/// How full a model's context is: a small ring and the share, with the counts after it. Near
/// the end it turns to the warning tone, then danger.
pub struct ContextGauge {
    key: Key,
    label: String,
    used: u64,
    limit: u64,
    detail: String,
}

impl ContextGauge {
    /// The gauge named `label` ("Context"): `used` of `limit`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        used: u64,
        limit: u64,
    ) -> ContextGauge {
        ContextGauge {
            key: key.into(),
            label: label.into(),
            used,
            limit,
            detail: String::new(),
        }
    }

    /// The counts in words ("86k of 200k").
    pub fn detail(mut self, words: impl Into<String>) -> Self {
        self.detail = words.into();
        self
    }

    /// Builds the gauge.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let part = share(self.used as f64, self.limit as f64);
        let color = if part >= 0.9 {
            c.danger
        } else if part >= 0.75 {
            c.warning
        } else {
            c.accent
        };
        let percent = format!("{}%", cx.number(f64::from(part) * 100.0, 0));
        let ring = |share: f32, ink: Color| {
            let mut p = Path::new();
            p.arc(
                Point::new(10.0, 10.0),
                8.0,
                8.0,
                -std::f32::consts::FRAC_PI_2,
                std::f32::consts::TAU * share,
            );
            path(p)
                .view_box(Rect::new(0.0, 0.0, 20.0, 20.0))
                .size(18.0, 18.0)
                .path_stroke(ink, 3.0)
        };
        let mut dial = el()
            .size(18.0, 18.0)
            .shrink(0.0)
            .a11y_hidden(true)
            .child(ring(1.0, c.line_strong));
        if part > 0.0 {
            dial = dial.child(
                ring(part, color)
                    .key(format!("{key}:fill"))
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .animate(expand_spring()),
            );
        }
        let value = if self.detail.is_empty() {
            percent.clone()
        } else {
            format!("{percent}, {}", self.detail)
        };
        let mut line = row()
            .key(self.key)
            .role(Role::ProgressBar)
            .label(self.label)
            .value_text(value)
            .align(Align::Center)
            .gap(t.spacing.s2)
            .child(dial)
            .child(
                caption(t, percent)
                    .color(c.text_body)
                    .tabular_nums()
                    .a11y_hidden(true),
            );
        if !self.detail.is_empty() {
            line = line.child(caption(t, self.detail).a11y_hidden(true));
        }
        line
    }
}

/// Things to ask next, as chips that wrap. The arrows move among them.
pub struct PromptSuggestions<S> {
    key: Key,
    label: String,
    prompts: Vec<String>,
    on_pick: Option<Handler<S, String>>,
}

impl<S: 'static> PromptSuggestions<S> {
    /// The `prompts`, the group named `label`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        prompts: impl IntoIterator<Item = impl Into<String>>,
    ) -> PromptSuggestions<S> {
        PromptSuggestions {
            key: key.into(),
            label: label.into(),
            prompts: prompts.into_iter().map(Into::into).collect(),
            on_pick: None,
        }
    }

    /// Told the prompt pressed.
    pub fn on_pick(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_pick = Some(Rc::new(f));
        self
    }

    /// Builds the chips.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let count = self.prompts.len();
        let chip_key = {
            let key = key.clone();
            move |i: usize| format!("{key}:{i}")
        };
        let mut line = wrap_row()
            .key(self.key)
            .role(Role::Group)
            .label(self.label)
            .w_full()
            .gap(t.spacing.s2);
        let from = (0..count).find(|&i| cx.is_focused(&chip_key(i)));
        for (i, prompt) in self.prompts.into_iter().enumerate() {
            let mut chip = row()
                .key(chip_key(i))
                .role(Role::Button)
                .label(prompt.clone())
                .align(Align::Center)
                .gap(t.spacing.s2)
                .min_h(scaled(t, 30.0))
                .pad_xy(t.spacing.s3, t.spacing.s1)
                .radius(t.radii.large)
                .fill(c.raised)
                .border(1.0, c.line)
                .hover_fill(crate::look::hover_surface(t, c.raised))
                .enter(stagger_enter(t, i))
                .child(words(t, prompt.clone(), c.text_body))
                .child(
                    icon(Builtin::ArrowUpRight)
                        .size(13.0)
                        .color(c.text_muted)
                        .el(),
                )
                .press(t, Press::Standard);
            if let Some(f) = self.on_pick.clone() {
                chip = chip.on_press_with(move |s, a| f(s, a, prompt.clone()));
            }
            line = line.child(pressable(t, chip, false));
        }
        line.on_key_with(move |_, a, ev: &KeyEvent| {
            let Some(from) = from else {
                return false;
            };
            let to = match (ev.key.as_str(), a.rtl()) {
                ("ArrowRight", false) | ("ArrowLeft", true) | ("ArrowDown", _) => {
                    (from + 1) % count
                }
                ("ArrowLeft", false) | ("ArrowRight", true) | ("ArrowUp", _) => {
                    (from + count - 1) % count
                }
                ("Home", _) => 0,
                ("End", _) => count - 1,
                _ => return false,
            };
            a.focus(chip_key(to));
            true
        })
    }
}

/// Where a step of a run is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RunStep {
    /// Not begun.
    #[default]
    Waiting,
    /// Being done.
    Running,
    /// Done.
    Done,
    /// Failed.
    Failed,
}

/// One step of a run.
#[derive(Clone, Debug)]
pub struct AgentStep {
    /// What it does ("Read the config").
    pub title: String,
    /// What it found or why it failed.
    pub detail: String,
    /// Where it is.
    pub state: RunStep,
    /// How long it took, in the app's words.
    pub time: String,
}

impl AgentStep {
    /// The step `title` at `state`.
    pub fn new(title: impl Into<String>, state: RunStep) -> AgentStep {
        AgentStep {
            title: title.into(),
            detail: String::new(),
            state,
            time: String::new(),
        }
    }

    /// What it found, or why it failed.
    pub fn detail(mut self, words: impl Into<String>) -> Self {
        self.detail = words.into();
        self
    }

    /// How long it took.
    pub fn time(mut self, words: impl Into<String>) -> Self {
        self.time = words.into();
        self
    }
}

/// The words of [`AgentSteps`].
#[derive(Clone, Debug)]
pub struct AgentStepLabels {
    /// Said of a step not begun.
    pub waiting: String,
    /// Said of the step being done.
    pub running: String,
    /// Said of a step done.
    pub done: String,
    /// Said of a step failed.
    pub failed: String,
    /// The press that runs a failed step again ("Retry").
    pub retry: String,
}

/// A run as steps that settle one by one on a line: a ring while one runs, a drawn check when
/// done, a cross where it failed with a press to run it again. The header opens and closes the
/// list; closed, it still says how the run goes.
pub struct AgentSteps<S> {
    key: Key,
    labels: AgentStepLabels,
    heading: String,
    steps: Vec<AgentStep>,
    open: bool,
    on_toggle: Option<Handler<S, bool>>,
    on_retry: Option<Handler<S, usize>>,
}

impl<S: 'static> AgentSteps<S> {
    /// The `steps` of the run `heading` names, listed while `open`.
    pub fn new(
        key: impl Into<Key>,
        labels: AgentStepLabels,
        heading: impl Into<String>,
        steps: impl IntoIterator<Item = AgentStep>,
        open: bool,
    ) -> AgentSteps<S> {
        AgentSteps {
            key: key.into(),
            labels,
            heading: heading.into(),
            steps: steps.into_iter().collect(),
            open,
            on_toggle: None,
            on_retry: None,
        }
    }

    /// Told whether the list is to be open.
    pub fn on_toggle(mut self, f: impl Fn(&mut S, &mut Act, bool) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }

    /// Told the number of a failed step to run again.
    pub fn on_retry(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_retry = Some(Rc::new(f));
        self
    }

    /// Builds the run.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let l = self.labels;
        let count = self.steps.len();
        let done = self
            .steps
            .iter()
            .filter(|s| s.state == RunStep::Done)
            .count();
        let failed = self.steps.iter().any(|s| s.state == RunStep::Failed);
        let running = self.steps.iter().any(|s| s.state == RunStep::Running);
        let tally = format!(
            "{}/{}",
            cx.number(done as f64, 0),
            cx.number(count as f64, 0)
        );
        let side = 18.0;
        let mark = |state: RunStep, k: String| -> El<S> {
            let slot = el().size(side, side).shrink(0.0).center().a11y_hidden(true);
            match state {
                RunStep::Waiting => slot.child(
                    el().key(format!("{k}:waiting"))
                        .size(8.0, 8.0)
                        .radius(4.0)
                        .border(1.5, c.line_strong),
                ),
                RunStep::Running => slot.child(
                    Spinner::new(format!("{k}:running"), "")
                        .size(14.0)
                        .build(cx)
                        .a11y_hidden(true),
                ),
                RunStep::Done => slot.child(drawn_check(
                    t,
                    format!("{k}:done"),
                    16.0,
                    tone_ink(t, Tone::Success),
                )),
                RunStep::Failed => slot.child(
                    el().key(format!("{k}:failed"))
                        .enter(Transition::fade(crate::look::pop_spring()).scale(0.5))
                        .child(
                            icon(Builtin::Close)
                                .size(14.0)
                                .color(tone_ink(t, Tone::Danger))
                                .el(),
                        ),
                ),
            }
        };
        let overall = if failed {
            RunStep::Failed
        } else if running {
            RunStep::Running
        } else if count > 0 && done == count {
            RunStep::Done
        } else {
            RunStep::Waiting
        };
        let open = self.open;
        let mut head = row()
            .key(format!("{key}:head"))
            .role(Role::Button)
            .label(format!("{} {tally}", self.heading))
            .expanded(open)
            .w_full()
            .align(Align::Center)
            .gap(t.spacing.s3)
            .pad_xy(t.spacing.s4, t.spacing.s3)
            .radius(t.radii.large)
            .hover_fill(crate::look::hover(t))
            .child(mark(overall, format!("{key}:overall")))
            .child(
                strong(t, self.heading.clone())
                    .grow(1.0)
                    .min_w(0.0)
                    .max_lines(1),
            )
            .child(caption(t, tally).tabular_nums())
            .child(crate::look::disclosure_chevron(open, 14.0, c.text_muted));
        if let Some(f) = self.on_toggle {
            head = head.on_press_with(move |s, a| f(s, a, !open));
        }
        let body = open.then(|| {
            let mut list = col().w_full().role(Role::List).pad_edges(weft::Edges {
                left: t.spacing.s4,
                right: t.spacing.s4,
                bottom: t.spacing.s3,
                ..Default::default()
            });
            for (i, step) in self.steps.into_iter().enumerate() {
                let k = format!("{key}:{i}");
                let said = match step.state {
                    RunStep::Waiting => &l.waiting,
                    RunStep::Running => &l.running,
                    RunStep::Done => &l.done,
                    RunStep::Failed => &l.failed,
                };
                let mut rail = col().align(Align::Center).gap(2.0).child(
                    row()
                        .h(t.text.sm.line)
                        .align(Align::Center)
                        .child(mark(step.state, k.clone())),
                );
                if i + 1 < count {
                    rail = rail.child(el().w(1.0).grow(1.0).min_h(6.0).fill(c.line));
                }
                let ink = match step.state {
                    RunStep::Waiting => c.text_muted,
                    RunStep::Failed => tone_ink(t, Tone::Danger),
                    _ => c.text_strong,
                };
                let mut about = col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(t.spacing.s1)
                    .pad_edges(weft::Edges {
                        bottom: t.spacing.s3,
                        ..Default::default()
                    })
                    .child(
                        row()
                            .gap(t.spacing.s3)
                            .child(words(t, step.title.clone(), ink).grow(1.0).min_w(0.0))
                            .child(caption(t, step.time).tabular_nums()),
                    );
                if !step.detail.is_empty() && step.state != RunStep::Waiting {
                    about = about.child(
                        el().key(format!("{k}:detail"))
                            .enter(reveal_slip(4.0))
                            .child(caption(t, step.detail)),
                    );
                }
                if step.state == RunStep::Failed
                    && let Some(f) = self.on_retry.clone()
                {
                    about = about.child(
                        row().child(
                            Button::new(format!("{k}:retry"), l.retry.clone())
                                .variant(ButtonVariant::Secondary)
                                .size(ButtonSize::XSmall)
                                .icon(Builtin::Refresh)
                                .on_press(move |s, a| f(s, a, i))
                                .build(cx),
                        ),
                    );
                }
                list = list.child(
                    row()
                        .key(k)
                        .role(Role::ListItem)
                        .label(step.title)
                        .value_text(said.clone())
                        .w_full()
                        .gap(t.spacing.s3)
                        .animate(expand_spring())
                        .child(rail)
                        .child(about),
                );
            }
            list
        });
        card_frame(
            t,
            CardStyle::Raised,
            col()
                .key(self.key)
                .role(Role::Group)
                .label(self.heading)
                .w_full()
                .child(pressable(t, head, false))
                .child(disclosure_body(format!("{key}:body"), t, body)),
        )
    }
}

/// One changed file.
#[derive(Clone, Debug)]
pub struct DiffFile {
    /// Its path.
    pub path: String,
    /// The lines added.
    pub added: u32,
    /// The lines taken out.
    pub removed: u32,
}

impl DiffFile {
    /// The changes of `path`.
    pub fn new(path: impl Into<String>, added: u32, removed: u32) -> DiffFile {
        DiffFile {
            path: path.into(),
            added,
            removed,
        }
    }
}

/// The words of a [`DiffSummary`].
#[derive(Clone, Debug)]
pub struct DiffSummaryLabels {
    /// What changed, in the app's words ("3 files changed").
    pub heading: String,
    /// Before a count of lines added, for tools ("added").
    pub added: String,
    /// Before a count of lines taken out ("removed").
    pub removed: String,
}

/// What a change did: the sum of lines added and removed, and each file with its counts and
/// five squares that show the proportion. A file pressed opens.
pub struct DiffSummary<S> {
    key: Key,
    labels: DiffSummaryLabels,
    files: Vec<DiffFile>,
    on_open: Option<Handler<S, usize>>,
}

impl<S: 'static> DiffSummary<S> {
    /// The changes of `files`.
    pub fn new(
        key: impl Into<Key>,
        labels: DiffSummaryLabels,
        files: impl IntoIterator<Item = DiffFile>,
    ) -> DiffSummary<S> {
        DiffSummary {
            key: key.into(),
            labels,
            files: files.into_iter().collect(),
            on_open: None,
        }
    }

    /// Told the number of the file pressed.
    pub fn on_open(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_open = Some(Rc::new(f));
        self
    }

    /// Builds the summary.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let l = self.labels;
        let (added, removed) = self.files.iter().fold((0u64, 0u64), |(a, r), f| {
            (a + u64::from(f.added), r + u64::from(f.removed))
        });
        let counts = |a: u64, r: u64| {
            row()
                .shrink(0.0)
                .gap(t.spacing.s2)
                .a11y_hidden(true)
                .dir(weft::Direction::Ltr)
                .child(
                    caption(t, format!("+{}", cx.number(a as f64, 0)))
                        .color(tone_ink(t, Tone::Success))
                        .tabular_nums(),
                )
                .child(
                    caption(t, format!("−{}", cx.number(r as f64, 0)))
                        .color(tone_ink(t, Tone::Danger))
                        .tabular_nums(),
                )
        };
        let mut card = col()
            .key(self.key)
            .role(Role::Group)
            .label(format!(
                "{}, {added} {}, {removed} {}",
                l.heading, l.added, l.removed
            ))
            .w_full()
            .pad(t.spacing.s1)
            .child(
                row()
                    .justify(Justify::SpaceBetween)
                    .align(Align::Center)
                    .gap(t.spacing.s3)
                    .pad_xy(t.spacing.s3, t.spacing.s2)
                    .child(strong(t, l.heading).min_w(0.0))
                    .child(counts(added, removed)),
            )
            .child(rule(t));
        for (i, f) in self.files.into_iter().enumerate() {
            let total = u64::from(f.added) + u64::from(f.removed);
            // Of five squares, those added and those removed, in proportion.
            let green = (share(f64::from(f.added), total as f64) * 5.0).round() as usize;
            let mut squares = row().gap(2.0).shrink(0.0).a11y_hidden(true);
            for n in 0..5 {
                let ink = if total == 0 {
                    c.line_strong
                } else if n < green {
                    c.success
                } else {
                    c.danger
                };
                squares = squares.child(el().size(7.0, 7.0).radius(2.0).fill(ink));
            }
            let mut line = row()
                .key(format!("{key}:{i}"))
                .label(format!(
                    "{}, {} {}, {} {}",
                    f.path, f.added, l.added, f.removed, l.removed
                ))
                .w_full()
                .align(Align::Center)
                .gap(t.spacing.s3)
                .pad_xy(t.spacing.s3, t.spacing.s2)
                .radius(t.radii.medium)
                .child(
                    el().grow(1.0).w(0.0).min_w(0.0).child(
                        MiddleTruncate::new(format!("{key}:{i}:path"), f.path)
                            .mono(true)
                            .build(cx),
                    ),
                )
                .child(counts(u64::from(f.added), u64::from(f.removed)))
                .child(squares);
            if let Some(open) = self.on_open.clone() {
                line = line
                    .role(Role::Button)
                    .hover_fill(crate::look::hover(t))
                    .on_press_with(move |s, a| open(s, a, i));
                line = pressable(t, line, false);
            } else {
                line = line.role(Role::Group);
            }
            card = card.child(line);
        }
        card_frame(t, CardStyle::Raised, card)
    }
}

/// What a person answered to an [`ApprovalCard`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// This once.
    Once,
    /// Every time.
    Always,
    /// Not at all.
    Deny,
}

/// The words of an [`ApprovalCard`].
#[derive(Clone, Debug)]
pub struct ApprovalLabels {
    /// The question ("Run this command?").
    pub title: String,
    /// The press that allows it this once ("Allow once").
    pub once: String,
    /// The press that allows it from now on ("Always allow").
    pub always: String,
    /// The press that refuses ("Deny").
    pub deny: String,
    /// Said once allowed this time ("Allowed").
    pub allowed: String,
    /// Said once allowed for good ("Always allowed").
    pub allowed_always: String,
    /// Said once refused ("Denied").
    pub denied: String,
}

/// A question before an assistant acts: what it wants to do, and three answers. Once answered
/// it closes to one line that says which.
pub struct ApprovalCard<S> {
    key: Key,
    labels: ApprovalLabels,
    detail: String,
    reason: String,
    verdict: Option<Verdict>,
    on_answer: Option<Handler<S, Verdict>>,
}

impl<S: 'static> ApprovalCard<S> {
    /// The question about `detail`: the command, the file, the address.
    pub fn new(
        key: impl Into<Key>,
        labels: ApprovalLabels,
        detail: impl Into<String>,
    ) -> ApprovalCard<S> {
        ApprovalCard {
            key: key.into(),
            labels,
            detail: detail.into(),
            reason: String::new(),
            verdict: None,
            on_answer: None,
        }
    }

    /// Why it wants to.
    pub fn reason(mut self, words: impl Into<String>) -> Self {
        self.reason = words.into();
        self
    }

    /// What was answered.
    pub fn verdict(mut self, verdict: Option<Verdict>) -> Self {
        self.verdict = verdict;
        self
    }

    /// Told the answer.
    pub fn on_answer(mut self, f: impl Fn(&mut S, &mut Act, Verdict) + 'static) -> Self {
        self.on_answer = Some(Rc::new(f));
        self
    }

    /// Builds the card.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let l = self.labels;
        let asking = self.verdict.is_none();
        let code = el()
            .w_full()
            .pad_xy(t.spacing.s3, t.spacing.s2)
            .radius(t.radii.medium)
            .fill(c.sunken)
            .child(
                words(t, self.detail.clone(), c.text_strong)
                    .family(Family::Mono)
                    .dir(weft::Direction::Ltr),
            );
        let body: El<S> = if let Some(verdict) = self.verdict {
            let (said, tone) = match verdict {
                Verdict::Once => (l.allowed, Tone::Success),
                Verdict::Always => (l.allowed_always, Tone::Success),
                Verdict::Deny => (l.denied, Tone::Danger),
            };
            let glyph: El<S> = if verdict == Verdict::Deny {
                icon(Builtin::Close)
                    .size(14.0)
                    .color(tone_ink(t, tone))
                    .el()
            } else {
                drawn_check(t, format!("{key}:check"), 16.0, tone_ink(t, tone))
            };
            row()
                .key(format!("{key}:answered"))
                .w_full()
                .align(Align::Center)
                .gap(t.spacing.s2)
                .pad_xy(t.spacing.s4, t.spacing.s3)
                .enter(reveal_slip(4.0))
                .live(Live::Polite)
                .child(glyph)
                .child(words(t, said, c.text_strong).weight(t.text.weight.medium))
                .child(
                    words(t, self.detail, c.text_muted)
                        .family(Family::Mono)
                        .grow(1.0)
                        .min_w(0.0)
                        .max_lines(1),
                )
        } else {
            let answer = |suffix: &str, label: String, variant: ButtonVariant, v: Verdict| {
                let mut press = Button::new(format!("{key}:{suffix}"), label)
                    .variant(variant)
                    .size(ButtonSize::Compact);
                if let Some(f) = self.on_answer.clone() {
                    press = press.on_press(move |s, a| f(s, a, v));
                }
                press.build(cx)
            };
            let mut head = col().child(strong(t, l.title.clone()));
            if !self.reason.is_empty() {
                head = head.child(words(t, self.reason, c.text_muted));
            }
            col()
                .key(format!("{key}:asking"))
                .w_full()
                .pad(t.spacing.s4)
                .gap(t.spacing.s3)
                .exit(collapse_exit(t))
                .child(
                    row()
                        .gap(t.spacing.s3)
                        .align(Align::Start)
                        .child(
                            el().size(28.0, 28.0)
                                .shrink(0.0)
                                .center()
                                .radius(14.0)
                                .fill(tone_tint(t, Tone::Warning))
                                .child(
                                    icon(Builtin::Shield)
                                        .size(15.0)
                                        .color(tone_ink(t, Tone::Warning))
                                        .el(),
                                ),
                        )
                        .child(head.grow(1.0).min_w(0.0)),
                )
                .child(code)
                .child(
                    wrap_row()
                        .justify(Justify::End)
                        .gap(t.spacing.s2)
                        .child(answer("deny", l.deny, ButtonVariant::Ghost, Verdict::Deny))
                        .child(answer(
                            "always",
                            l.always,
                            ButtonVariant::Secondary,
                            Verdict::Always,
                        ))
                        .child(answer(
                            "once",
                            l.once,
                            ButtonVariant::Primary,
                            Verdict::Once,
                        )),
                )
        };
        let mut card = col()
            .key(self.key)
            .role(Role::Group)
            .label(l.title)
            .w_full()
            .clip()
            .child(crate::look::eased_height(el().w_full().child(body)));
        if asking {
            card = card.on_key_with(move |s, a, ev: &KeyEvent| {
                if ev.key != "Escape" {
                    return false;
                }
                if let Some(f) = &self.on_answer {
                    f(s, a, Verdict::Deny);
                }
                true
            });
        }
        card_frame(t, CardStyle::Raised, card)
    }
}
