//! Blocks of a page, for a site or an app: questions, steps, an announcement, a newsletter, a
//! team, figures, a feed, a list to get started, a profile and an invitation.

use std::rc::Rc;

use weft::motion::Transition;
use weft::{
    Act, Align, Builtin, Color, ColorExt, Cx, El, Icon, Justify, Key, KeyEvent, Live, Role,
    TextAlign, col, el, icon, row, text, wrap_row,
};

use super::{caption, face, rule, share, strong, title, words};
use crate::button::{Button, ButtonSize, CopyButton, IconButton};
use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::containers::RollingText;
use crate::containers::{Accordion, AccordionItem};
use crate::gauge::Sparkline;
use crate::look::{
    Action, Handler, Inset, Press, Pressing, Travel, collapse_exit, disclosure_body, drawn_check,
    expand_spring, gentle, pop_spring, pressable, reveal_slip, scaled, selection_mark, switch_in,
    tone_ink, tone_tint,
};
use crate::segmented::Segmented;
use crate::tag::{Tag, TagSize};
use crate::text_input::TextInput;
use crate::typography::TypeSize;
use crate::values::{Delta, DeltaLabels};

/// One question and its answer.
#[derive(Clone, Debug)]
pub struct FaqEntry {
    /// Its id.
    pub id: String,
    /// The question.
    pub question: String,
    /// The answer.
    pub answer: String,
}

impl FaqEntry {
    /// `question` answered by `answer`.
    pub fn new(
        id: impl Into<String>,
        question: impl Into<String>,
        answer: impl Into<String>,
    ) -> FaqEntry {
        FaqEntry {
            id: id.into(),
            question: question.into(),
            answer: answer.into(),
        }
    }
}

/// Common questions: a heading beside them where there is room and over them where there is
/// not, each opening to its answer.
pub struct FaqBlock<S> {
    key: Key,
    heading: String,
    lead: String,
    entries: Vec<FaqEntry>,
    open: Vec<String>,
    aside: Option<El<S>>,
    on_toggle: Option<Handler<S, String>>,
}

impl<S: 'static> FaqBlock<S> {
    /// The questions under `heading`, those with an id in `open` answered.
    pub fn new(
        key: impl Into<Key>,
        heading: impl Into<String>,
        entries: impl IntoIterator<Item = FaqEntry>,
        open: impl IntoIterator<Item = impl Into<String>>,
    ) -> FaqBlock<S> {
        FaqBlock {
            key: key.into(),
            heading: heading.into(),
            lead: String::new(),
            entries: entries.into_iter().collect(),
            open: open.into_iter().map(Into::into).collect(),
            aside: None,
            on_toggle: None,
        }
    }

    /// A line under the heading.
    pub fn lead(mut self, words: impl Into<String>) -> Self {
        self.lead = words.into();
        self
    }

    /// What goes under the lead: a press to ask something else.
    pub fn aside(mut self, el: El<S>) -> Self {
        self.aside = Some(el);
        self
    }

    /// Told the id of a question pressed.
    pub fn on_toggle(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }

    /// Builds the block.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let key = self.key.as_str().to_string();
        let mut list = Accordion::new(format!("{key}:list"), self.open);
        for e in self.entries {
            list = list.item(AccordionItem::text(e.id, e.question, e.answer));
        }
        if let Some(f) = self.on_toggle {
            list = list.on_toggle(move |s, a, id| f(s, a, id));
        }
        let mut head = col()
            .w(scaled(t, 220.0))
            .grow(1.0)
            .gap(t.spacing.s2)
            .align(Align::Start)
            .child(
                title(t, self.heading.clone())
                    .font_size(t.text.xl.size)
                    .line_height(t.text.xl.line),
            )
            .child(words(t, self.lead, t.colors.text_muted));
        if let Some(aside) = self.aside {
            head = head.child(aside);
        }
        wrap_row()
            .key(self.key)
            .role(Role::Region)
            .label(self.heading)
            .w_full()
            .align(Align::Start)
            .gap(t.spacing.s6)
            .child(head)
            .child(col().w(scaled(t, 340.0)).grow(3.0).child(list.build(cx)))
    }
}

/// One step of how a thing is done.
#[derive(Clone, Debug)]
pub struct SiteStep {
    /// Its name.
    pub title: String,
    /// What happens in it.
    pub text: String,
}

impl SiteStep {
    /// The step `title`, with what happens in it.
    pub fn new(title: impl Into<String>, text: impl Into<String>) -> SiteStep {
        SiteStep {
            title: title.into(),
            text: text.into(),
        }
    }
}

/// How it works, in numbered steps joined by a line: across where there is room, down where
/// there is not.
pub struct StepsBlock {
    key: Key,
    heading: String,
    steps: Vec<SiteStep>,
    width: Option<f32>,
}

impl StepsBlock {
    /// The `steps` under `heading`.
    pub fn new(
        key: impl Into<Key>,
        heading: impl Into<String>,
        steps: impl IntoIterator<Item = SiteStep>,
    ) -> StepsBlock {
        StepsBlock {
            key: key.into(),
            heading: heading.into(),
            steps: steps.into_iter().collect(),
            width: None,
        }
    }

    /// The width it has, px, which says whether it runs across or down.
    pub fn width(mut self, px: f32) -> Self {
        self.width = Some(px);
        self
    }

    /// Builds the block.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let count = self.steps.len();
        let width = self.width.unwrap_or_else(|| cx.size().0.min(720.0));
        let across = width >= scaled(t, 170.0) * count as f32;
        let side = scaled(t, 32.0);
        let mut list = if across { row() } else { col() }
            .w_full()
            .align(Align::Start);
        for (i, step) in self.steps.into_iter().enumerate() {
            let number = el()
                .size(side, side)
                .shrink(0.0)
                .center()
                .radius(side / 2.0)
                .fill(tone_tint(t, Tone::Accent))
                .child(
                    text((i + 1).to_string())
                        .font_size(t.text.sm.size)
                        .weight(t.text.weight.semibold)
                        .color(tone_ink(t, Tone::Accent))
                        .tabular_nums(),
                );
            let last = i + 1 == count;
            let said = col()
                .gap(t.spacing.s1)
                .min_w(0.0)
                .child(strong(t, step.title.clone()))
                .child(words(t, step.text.clone(), c.text_muted));
            let mut item = if across { col() } else { row() }
                .role(Role::ListItem)
                .label(format!("{}. {} {}", i + 1, step.title, step.text))
                .gap(t.spacing.s3);
            if across {
                let line = el().grow(1.0).h(1.0).fill(if last {
                    c.line.with_alpha(0.0)
                } else {
                    c.line_strong
                });
                item = item
                    .w(0.0)
                    .grow(1.0)
                    .min_w(0.0)
                    .child(
                        row()
                            .w_full()
                            .align(Align::Center)
                            .gap(t.spacing.s2)
                            .child(number)
                            .child(line),
                    )
                    .child(said.pad_end(t.spacing.s4));
            } else {
                let mut rail = col().align(Align::Center).gap(t.spacing.s1).child(number);
                if !last {
                    rail = rail.child(
                        el().w(1.0)
                            .grow(1.0)
                            .min_h(t.spacing.s3)
                            .fill(c.line_strong),
                    );
                }
                item = item
                    .w_full()
                    .child(rail)
                    .child(said.grow(1.0).pad_edges(weft::Edges {
                        bottom: if last { 0.0 } else { t.spacing.s4 },
                        ..Default::default()
                    }));
            }
            list = list.child(item);
        }
        col()
            .key(self.key)
            .role(Role::Region)
            .label(self.heading.clone())
            .w_full()
            .gap(t.spacing.s5)
            .child(title(t, self.heading))
            .child(list.role(Role::List))
    }
}

/// The words of an [`AnnouncementBar`].
#[derive(Clone, Debug)]
pub struct AnnouncementLabels {
    /// The bar's name ("Announcements").
    pub name: String,
    /// The press back.
    pub previous: String,
    /// The press on.
    pub next: String,
    /// The press that puts the bar away ("Dismiss").
    pub dismiss: String,
}

/// A slim bar over a page with news, one item at a time, a press to follow it and one to put
/// the bar away.
pub struct AnnouncementBar<S> {
    key: Key,
    labels: AnnouncementLabels,
    items: Vec<(String, String)>,
    shown: usize,
    on_change: Option<Handler<S, usize>>,
    on_follow: Option<Handler<S, usize>>,
    on_dismiss: Option<Action<S>>,
}

impl<S: 'static> AnnouncementBar<S> {
    /// The `items`, each its words and its link's words (empty for none).
    pub fn new(
        key: impl Into<Key>,
        labels: AnnouncementLabels,
        items: impl IntoIterator<Item = (impl Into<String>, impl Into<String>)>,
        shown: usize,
    ) -> AnnouncementBar<S> {
        AnnouncementBar {
            key: key.into(),
            labels,
            items: items
                .into_iter()
                .map(|(a, b)| (a.into(), b.into()))
                .collect(),
            shown,
            on_change: None,
            on_follow: None,
            on_dismiss: None,
        }
    }

    /// Told the item asked for.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Told the item whose link is pressed.
    pub fn on_follow(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_follow = Some(Rc::new(f));
        self
    }

    /// Runs when the bar is put away.
    pub fn on_dismiss(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(f));
        self
    }

    /// Builds the bar.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let count = self.items.len();
        let root = row()
            .key(self.key)
            .role(Role::Region)
            .label(self.labels.name)
            .w_full()
            .align(Align::Center)
            .gap(t.spacing.s2)
            .pad(Inset::GAP)
            .min_h(scaled(t, 24.0) + 2.0 * Inset::GAP)
            .radius(Inset::of(t).outer())
            .fill(tone_tint(t, Tone::Accent));
        if count == 0 {
            return root;
        }
        let at = self.shown.min(count - 1);
        let (said, link) = self.items[at].clone();
        let arrow = |suffix: &str, label: String, glyph: Builtin, to: usize| {
            let change = self.on_change.clone();
            IconButton::new(format!("{key}:{suffix}"), label, glyph)
                .size(ButtonSize::XSmall)
                .on_press(move |s, a| {
                    if let Some(f) = &change {
                        f(s, a, to);
                    }
                })
                .build(cx)
        };
        let mut line = wrap_row()
            .w_full()
            .justify(Justify::Center)
            .align(Align::Center)
            .gap(t.spacing.s2)
            .live(Live::Polite)
            .child(
                words(t, said, c.text_strong)
                    .min_w(0.0)
                    .text_align(TextAlign::Center),
            );
        if !link.is_empty() {
            let follow = self.on_follow.clone();
            let mut press = row()
                .key(format!("{key}:link"))
                .role(Role::Link)
                .label(link.clone())
                .align(Align::Center)
                .gap(2.0)
                .min_h(24.0)
                .pad_xy(t.spacing.s1, 0.0)
                .radius(t.radii.small)
                .hover_fill(crate::look::hover(t))
                .pressed_fill(crate::look::held(t))
                .child(words(t, link, tone_ink(t, Tone::Accent)).weight(t.text.weight.semibold))
                .child(
                    icon(Builtin::ChevronRight)
                        .size(14.0)
                        .color(tone_ink(t, Tone::Accent))
                        .el()
                        .mirror_rtl(),
                )
                .press(t, Press::Standard);
            if let Some(f) = follow {
                press = press.on_press_with(move |s, a| f(s, a, at));
            }
            line = line.child(pressable(t, press, false));
        }
        let mut root = root;
        if count > 1 {
            root = root.child(arrow(
                "previous",
                self.labels.previous,
                Builtin::ChevronLeft,
                (at + count - 1) % count,
            ));
        }
        root = root.child(el().grow(1.0).min_w(0.0).child(switch_in(
            format!("{key}:item:{at}"),
            Travel::Swap,
            t,
            line,
        )));
        if count > 1 {
            root = root.child(arrow(
                "next",
                self.labels.next,
                Builtin::ChevronRight,
                (at + 1) % count,
            ));
        }
        if let Some(f) = self.on_dismiss {
            root = root.child(
                IconButton::new(
                    format!("{key}:dismiss"),
                    self.labels.dismiss,
                    Builtin::Close,
                )
                .size(ButtonSize::XSmall)
                .on_press(move |s, a| f(s, a))
                .build(cx),
            );
        }
        root
    }
}

/// Whether `value` has the shape of an address: something, an at sign, and a dotted name.
pub fn looks_like_email(value: &str) -> bool {
    let value = value.trim();
    let Some((user, host)) = value.split_once('@') else {
        return false;
    };
    !user.is_empty()
        && !host.contains('@')
        && !value.contains(char::is_whitespace)
        && host
            .split_once('.')
            .is_some_and(|(a, b)| !a.is_empty() && !b.is_empty() && !b.ends_with('.'))
}

/// Where a [`NewsletterForm`] is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NewsletterState {
    /// Waiting for an address.
    #[default]
    Idle,
    /// Sending it.
    Busy,
    /// Signed up.
    Done,
    /// Refused; the number counts the tries, so each one shakes the field.
    Refused(u64),
}

/// The words of a [`NewsletterForm`].
#[derive(Clone, Debug)]
pub struct NewsletterLabels {
    /// The field's name ("Email address").
    pub email: String,
    /// Its placeholder.
    pub hint: String,
    /// The press ("Subscribe").
    pub subscribe: String,
    /// Said once signed up ("Check your inbox to confirm").
    pub done: String,
    /// Said of a refusal ("That address is not complete").
    pub refused: String,
}

/// A heading, a line, and a field with a press to sign up. A refusal shakes the field and says
/// why; success takes the field's place.
pub struct NewsletterForm<S> {
    key: Key,
    labels: NewsletterLabels,
    heading: String,
    lead: String,
    value: String,
    state: NewsletterState,
    on_input: Option<Handler<S, String>>,
    on_submit: Option<Action<S>>,
}

impl<S: 'static> NewsletterForm<S> {
    /// The form under `heading`, its field holding `value`.
    pub fn new(
        key: impl Into<Key>,
        labels: NewsletterLabels,
        heading: impl Into<String>,
        value: impl Into<String>,
        state: NewsletterState,
    ) -> NewsletterForm<S> {
        NewsletterForm {
            key: key.into(),
            labels,
            heading: heading.into(),
            lead: String::new(),
            value: value.into(),
            state,
            on_input: None,
            on_submit: None,
        }
    }

    /// A line under the heading.
    pub fn lead(mut self, words: impl Into<String>) -> Self {
        self.lead = words.into();
        self
    }

    /// Told what is typed.
    pub fn on_input(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_input = Some(Rc::new(f));
        self
    }

    /// Runs when the address is sent, by the press or Enter.
    pub fn on_submit(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_submit = Some(Rc::new(f));
        self
    }

    /// Builds the form.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let l = self.labels;
        let refused = matches!(self.state, NewsletterState::Refused(_));
        let bottom: El<S> = if self.state == NewsletterState::Done {
            row()
                .justify(Justify::Center)
                .align(Align::Center)
                .gap(t.spacing.s2)
                .min_h(scaled(t, 32.0))
                .live(Live::Polite)
                .child(drawn_check(
                    t,
                    format!("{key}:check"),
                    18.0,
                    tone_ink(t, Tone::Success),
                ))
                .child(words(t, l.done, c.text_strong))
        } else {
            let mut field = TextInput::new(format!("{key}:email"), l.email, self.value)
                .placeholder(l.hint)
                .leading_icon(Builtin::Mail)
                .invalid(refused);
            if let NewsletterState::Refused(n) = self.state {
                field = field.attempt(n);
            }
            if let Some(f) = self.on_input {
                field = field.on_change(move |s, a, v| f(s, a, v));
            }
            let mut press = Button::new(format!("{key}:send"), l.subscribe)
                .loading(self.state == NewsletterState::Busy);
            if let Some(f) = self.on_submit {
                let g = Rc::clone(&f);
                field = field.on_submit(move |s, a| g(s, a));
                press = press.on_press(move |s, a| f(s, a));
            }
            let line = wrap_row()
                .w_full()
                .justify(Justify::Center)
                .gap(t.spacing.s2)
                .child(col().w(scaled(t, 240.0)).grow(1.0).child(field.build(cx)))
                .child(press.build(cx));
            let mut form = col().w_full().gap(t.spacing.s2).child(line);
            if refused {
                form = form.child(
                    el().key(format!("{key}:refused"))
                        .enter(reveal_slip(4.0))
                        .exit(collapse_exit(t))
                        .live(Live::Assertive)
                        .child(
                            caption(t, l.refused)
                                .color(tone_ink(t, Tone::Danger))
                                .text_align(TextAlign::Center),
                        ),
                );
            }
            form
        };
        let body = col()
            .key(self.key)
            .role(Role::Region)
            .label(self.heading.clone())
            .w_full()
            .align(Align::Center)
            .pad(t.spacing.s6)
            .gap(t.spacing.s4)
            .child(
                col()
                    .w_full()
                    .gap(t.spacing.s1)
                    .child(title(t, self.heading).text_align(TextAlign::Center))
                    .child(words(t, self.lead, c.text_muted).text_align(TextAlign::Center)),
            )
            .child(col().w_full().max_w(scaled(t, 420.0)).child(switch_in(
                format!("{key}:{}", self.state == NewsletterState::Done),
                Travel::Swap,
                t,
                bottom,
            )));
        card_frame(t, CardStyle::Raised, body)
    }
}

/// One person of a team.
#[derive(Clone, Debug)]
pub struct TeamPerson {
    /// Their name.
    pub name: String,
    /// What they do.
    pub role: String,
    /// A line about them.
    pub about: String,
    /// Their links: a name and a picture.
    pub links: Vec<(String, Icon)>,
}

impl TeamPerson {
    /// `name`, who does `role`.
    pub fn new(name: impl Into<String>, role: impl Into<String>) -> TeamPerson {
        TeamPerson {
            name: name.into(),
            role: role.into(),
            about: String::new(),
            links: Vec::new(),
        }
    }

    /// A line about them.
    pub fn about(mut self, words: impl Into<String>) -> Self {
        self.about = words.into();
        self
    }

    /// A link called `name`.
    pub fn link(mut self, name: impl Into<String>, glyph: impl Into<Icon>) -> Self {
        self.links.push((name.into(), glyph.into()));
        self
    }
}

/// The people of a team, each on a card with their face, role, a line and links. As many
/// across as fit.
pub struct TeamGrid<S> {
    key: Key,
    label: String,
    people: Vec<TeamPerson>,
    on_link: Option<Handler<S, (usize, usize)>>,
}

impl<S: 'static> TeamGrid<S> {
    /// The `people`, the block named `label`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        people: impl IntoIterator<Item = TeamPerson>,
    ) -> TeamGrid<S> {
        TeamGrid {
            key: key.into(),
            label: label.into(),
            people: people.into_iter().collect(),
            on_link: None,
        }
    }

    /// Told a person's number and their link's.
    pub fn on_link(mut self, f: impl Fn(&mut S, &mut Act, (usize, usize)) + 'static) -> Self {
        self.on_link = Some(Rc::new(f));
        self
    }

    /// Builds the grid.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let mut grid = wrap_row()
            .key(self.key)
            .role(Role::List)
            .label(self.label)
            .w_full()
            .gap(t.spacing.s3);
        for (i, p) in self.people.into_iter().enumerate() {
            let mut card = col()
                .role(Role::ListItem)
                .label(format!("{}, {}", p.name, p.role))
                .w(scaled(t, 180.0))
                .grow(1.0)
                .align(Align::Center)
                .pad(t.spacing.s5)
                .gap(t.spacing.s2)
                .child(face(cx, &p.name, 64.0))
                .child(
                    col()
                        .w_full()
                        .child(strong(t, p.name.clone()).text_align(TextAlign::Center))
                        .child(caption(t, p.role).text_align(TextAlign::Center)),
                )
                .child(
                    words(t, p.about, c.text_body)
                        .w_full()
                        .grow(1.0)
                        .text_align(TextAlign::Center),
                );
            if !p.links.is_empty() {
                let mut links = row().gap(t.spacing.s1);
                for (j, (name, glyph)) in p.links.into_iter().enumerate() {
                    let mut press = IconButton::new(
                        format!("{key}:{i}:link:{j}"),
                        format!("{}: {name}", p.name),
                        glyph,
                    )
                    .size(ButtonSize::Compact);
                    if let Some(f) = self.on_link.clone() {
                        press = press.on_press(move |s, a| f(s, a, (i, j)));
                    }
                    links = links.child(press.build(cx));
                }
                card = card.child(links);
            }
            grid = grid.child(card_frame(t, CardStyle::Raised, card));
        }
        grid
    }
}

/// A large figure of a [`StatsBand`].
#[derive(Clone, Debug)]
pub struct StatFigure {
    /// The number.
    pub value: f64,
    /// Its decimals.
    pub decimals: usize,
    /// Before it ("$").
    pub prefix: String,
    /// After it ("%", "k").
    pub suffix: String,
    /// What it counts.
    pub caption: String,
}

impl StatFigure {
    /// `value` of `caption`.
    pub fn new(value: f64, caption: impl Into<String>) -> StatFigure {
        StatFigure {
            value,
            decimals: 0,
            prefix: String::new(),
            suffix: String::new(),
            caption: caption.into(),
        }
    }

    /// The decimals shown.
    pub fn decimals(mut self, n: usize) -> Self {
        self.decimals = n;
        self
    }

    /// Words before the number.
    pub fn prefix(mut self, words: impl Into<String>) -> Self {
        self.prefix = words.into();
        self
    }

    /// Words after the number.
    pub fn suffix(mut self, words: impl Into<String>) -> Self {
        self.suffix = words.into();
        self
    }
}

/// A band of a few large figures with what they count; the digits roll when a figure changes.
pub struct StatsBand {
    key: Key,
    label: String,
    figures: Vec<StatFigure>,
}

impl StatsBand {
    /// The `figures`, the band named `label`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        figures: impl IntoIterator<Item = StatFigure>,
    ) -> StatsBand {
        StatsBand {
            key: key.into(),
            label: label.into(),
            figures: figures.into_iter().collect(),
        }
    }

    /// Builds the band.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let mut band = wrap_row()
            .key(self.key)
            .role(Role::Group)
            .label(self.label)
            .w_full()
            .pad_xy(t.spacing.s3, t.spacing.s5)
            .line_gap(t.spacing.s5);
        for (i, f) in self.figures.into_iter().enumerate() {
            let value = if f.value.is_finite() { f.value } else { 0.0 };
            let spoken = format!(
                "{}{}{} {}",
                f.prefix,
                cx.number(value, f.decimals.min(6)),
                f.suffix,
                f.caption
            );
            band = band.child(
                col()
                    .role(Role::Text)
                    .label(spoken)
                    .w(scaled(t, 140.0))
                    .grow(1.0)
                    .align(Align::Center)
                    .gap(t.spacing.s1)
                    .pad_xy(t.spacing.s2, 0.0)
                    .child(
                        el().a11y_hidden(true).child(
                            RollingText::number(format!("{key}:{i}"), value)
                                .decimals(f.decimals)
                                .prefix(f.prefix.replace(' ', "\u{a0}"))
                                .suffix(f.suffix.replace(' ', "\u{a0}"))
                                .size(TypeSize::Xl)
                                .build(cx),
                        ),
                    )
                    .child(
                        words(t, f.caption, c.text_muted)
                            .w_full()
                            .text_align(TextAlign::Center)
                            .a11y_hidden(true),
                    ),
            );
        }
        card_frame(t, CardStyle::Raised, band)
    }
}

/// One measure of a [`MetricGrid`].
#[derive(Clone, Debug)]
pub struct Metric {
    /// Its id.
    pub id: String,
    /// What is measured.
    pub label: String,
    /// The value as written.
    pub value: String,
    /// The change since the period before.
    pub change: Option<f64>,
    /// Whether a fall is the good way.
    pub down_is_good: bool,
    /// Its course, for a small line.
    pub course: Vec<f64>,
}

impl Metric {
    /// `value` of `label`.
    pub fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        value: impl Into<String>,
    ) -> Metric {
        Metric {
            id: id.into(),
            label: label.into(),
            value: value.into(),
            change: None,
            down_is_good: false,
            course: Vec::new(),
        }
    }

    /// The change since before, in percent.
    pub fn change(mut self, percent: f64) -> Self {
        self.change = Some(percent);
        self
    }

    /// A fall is the good way.
    pub fn down_is_good(mut self) -> Self {
        self.down_is_good = true;
        self
    }

    /// Its course over the period.
    pub fn course(mut self, values: impl IntoIterator<Item = f64>) -> Self {
        self.course = values.into_iter().collect();
        self
    }
}

/// Measures in one sheet, divided by hairlines: each a value, its change and its course. With
/// [`MetricGrid::on_select`] one is chosen, to drive what is under it.
pub struct MetricGrid<S> {
    key: Key,
    label: String,
    delta: DeltaLabels,
    metrics: Vec<Metric>,
    selected: String,
    on_select: Option<Handler<S, String>>,
}

impl<S: 'static> MetricGrid<S> {
    /// The `metrics`; `delta` says which way a change went, for tools.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        delta: DeltaLabels,
        metrics: impl IntoIterator<Item = Metric>,
    ) -> MetricGrid<S> {
        MetricGrid {
            key: key.into(),
            label: label.into(),
            delta,
            metrics: metrics.into_iter().collect(),
            selected: String::new(),
            on_select: None,
        }
    }

    /// The id of the chosen measure.
    pub fn selected(mut self, id: impl Into<String>) -> Self {
        self.selected = id.into();
        self
    }

    /// Told the id of the measure pressed.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the grid.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let ids: Vec<String> = self.metrics.iter().map(|m| m.id.clone()).collect();
        let at = ids.iter().position(|id| *id == self.selected);
        let count = ids.len();
        // Each cell's face sits in from its hairlines, rounded with the card: its focus ring
        // shows whole and nothing square meets a corner.
        let face_radius = Inset::at(t.radii.large, Inset::GAP + 1.0).radius;
        let cell_w = scaled(t, 190.0);
        let edge = t.spacing.s4 - Inset::GAP;
        let picks = self.on_select.is_some();
        let mut cells = Vec::with_capacity(count);
        for m in self.metrics {
            let on = m.id == self.selected;
            let mut head = wrap_row().gap(t.spacing.s2).align(Align::Center).child(
                words(t, m.value.clone(), c.text_strong)
                    .font_size(t.text.xl.size)
                    .line_height(t.text.xl.line)
                    .weight(t.text.weight.semibold)
                    .tabular_nums(),
            );
            if let Some(change) = m.change {
                head = head.child(
                    Delta::new(format!("{key}:{}:delta", m.id), change, &self.delta)
                        .suffix("%")
                        .down_is_good(m.down_is_good)
                        .build(cx),
                );
            }
            let mut cell = col()
                .key(format!("{key}:{}", m.id))
                .label(format!("{} {}", m.label, m.value))
                .w_full()
                .grow(1.0)
                .pad(edge)
                .gap(t.spacing.s2)
                .radius(face_radius);
            if on && picks {
                // One light for the whole grid, under the words: it slides, with its bar, from
                // the measure that was chosen.
                let lit = el()
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .right(0.0)
                    .bottom(0.0)
                    .radius(face_radius)
                    .a11y_hidden(true)
                    .fill(tone_tint(t, Tone::Accent))
                    .child(
                        el().absolute()
                            .left(edge)
                            .right(edge)
                            .bottom(0.0)
                            .h(2.0)
                            .radius(1.0)
                            .fill(c.accent),
                    );
                cell = cell.child(selection_mark(format!("{key}:mark"), lit));
            }
            cell = cell.child(caption(t, m.label.clone())).child(head);
            if m.course.len() > 1 {
                let mut course =
                    Sparkline::new(format!("{key}:{}:course", m.id), m.label.clone(), m.course);
                // The line says good or bad as the change beside it does.
                if let Some(change) = m.change.filter(|c| *c != 0.0) {
                    course = course.tone(if (change < 0.0) == m.down_is_good {
                        Tone::Success
                    } else {
                        Tone::Danger
                    });
                }
                cell = cell.child(
                    course
                        .build(cx)
                        // The chosen course stands out from the quieter rest.
                        .opacity(if on || !picks || at.is_none() {
                            1.0
                        } else {
                            0.55
                        })
                        .animate(crate::look::quick(t)),
                );
            }
            if let Some(f) = self.on_select.clone() {
                let id = m.id.clone();
                cell = cell
                    .role(Role::Radio)
                    .checked(on)
                    .press(t, Press::Card)
                    .hover_fill(crate::look::hover(t))
                    .pressed_fill(crate::look::held(t))
                    .on_press_with(move |s, a| f(s, a, id.clone()));
                cell = pressable(t, cell, false);
            } else {
                cell = cell.role(Role::Group);
            }
            cells.push(
                col()
                    .w(cell_w)
                    .grow(1.0)
                    .pad(Inset::GAP)
                    .fill(c.raised)
                    // The light on its way here passes over the cells it leaves.
                    .z_index(i32::from(on))
                    .child(cell),
            );
        }
        // One hairline between the cells: the gap shows the line colour under them.
        let grid = halved(cells, cell_w)
            .w_full()
            .fill(c.line)
            .radius(Inset::at(t.radii.large, 1.0).radius)
            .clip();
        let mut root = col()
            .key(self.key)
            .role(if self.on_select.is_some() {
                Role::RadioGroup
            } else {
                Role::Group
            })
            .label(self.label)
            .w_full()
            .child(grid);
        if let Some(f) = self.on_select {
            root = root.on_key_with(move |s, a, ev: &KeyEvent| {
                let from = at.unwrap_or(0);
                let to = match (ev.key.as_str(), a.rtl()) {
                    ("ArrowDown", _) | ("ArrowRight", false) | ("ArrowLeft", true) => {
                        (from + 1) % count.max(1)
                    }
                    ("ArrowUp", _) | ("ArrowLeft", false) | ("ArrowRight", true) => {
                        (from + count.saturating_sub(1)) % count.max(1)
                    }
                    ("Home", _) => 0,
                    ("End", _) => count.saturating_sub(1),
                    _ => return false,
                };
                let Some(id) = ids.get(to) else {
                    return false;
                };
                f(s, a, id.clone());
                a.focus(format!("{key}:{id}"));
                true
            });
        }
        card_frame(t, CardStyle::Raised, root)
    }
}

/// `cells`, each `width` px at least, in rows with a hairline between them. An even number
/// of four or more folds by halves (four: across, two and two, down), so no row is left with
/// one cell the rest do not match.
fn halved<S>(mut cells: Vec<El<S>>, width: f32) -> El<S> {
    let out = wrap_row().gap(1.0).line_gap(1.0);
    if cells.len() < 4 || !cells.len().is_multiple_of(2) {
        return out.children(cells);
    }
    let back = cells.split_off(cells.len() / 2);
    out.children([cells, back].map(|half| {
        let n = half.len() as f32;
        halved(half, width).w(n * width + n - 1.0).grow(1.0)
    }))
}

/// One thing someone did.
#[derive(Clone, Debug)]
pub struct ActivityEntry {
    /// Its id.
    pub id: String,
    /// The day it is under, in the app's words; entries of one day follow each other.
    pub day: String,
    /// Who.
    pub who: String,
    /// What they did ("commented on").
    pub did: String,
    /// What to ("Pricing page").
    pub what: String,
    /// When in the day.
    pub time: String,
    /// What they wrote.
    pub note: String,
}

impl ActivityEntry {
    /// `who` `did` `what`.
    pub fn new(
        id: impl Into<String>,
        who: impl Into<String>,
        did: impl Into<String>,
        what: impl Into<String>,
    ) -> ActivityEntry {
        ActivityEntry {
            id: id.into(),
            day: String::new(),
            who: who.into(),
            did: did.into(),
            what: what.into(),
            time: String::new(),
            note: String::new(),
        }
    }

    /// The day and the time of it.
    pub fn at(mut self, day: impl Into<String>, time: impl Into<String>) -> Self {
        self.day = day.into();
        self.time = time.into();
        self
    }

    /// What they wrote with it.
    pub fn note(mut self, words: impl Into<String>) -> Self {
        self.note = words.into();
        self
    }
}

/// Who did what, newest first, under the days, the faces joined by a line. A new entry slips in
/// and the rest make room.
pub struct ActivityFeed<S> {
    key: Key,
    label: String,
    entries: Vec<ActivityEntry>,
    on_open: Option<Handler<S, String>>,
}

impl<S: 'static> ActivityFeed<S> {
    /// The `entries`, the feed named `label`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        entries: impl IntoIterator<Item = ActivityEntry>,
    ) -> ActivityFeed<S> {
        ActivityFeed {
            key: key.into(),
            label: label.into(),
            entries: entries.into_iter().collect(),
            on_open: None,
        }
    }

    /// Told the id of an entry whose subject is pressed.
    pub fn on_open(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_open = Some(Rc::new(f));
        self
    }

    /// Builds the feed.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let mut feed = col()
            .key(self.key)
            .role(Role::List)
            .label(self.label)
            .w_full()
            .live(Live::Polite);
        let side = 28.0;
        let mut day = String::new();
        let count = self.entries.len();
        for (i, e) in self.entries.iter().enumerate() {
            if !e.day.is_empty() && e.day != day {
                day = e.day.clone();
                feed = feed.child(
                    col()
                        .key(format!("{key}:day:{day}"))
                        .animate(expand_spring())
                        .pad_edges(weft::Edges {
                            bottom: t.spacing.s3,
                            ..Default::default()
                        })
                        .child(
                            caption(t, day.clone())
                                .role(Role::Heading)
                                .weight(t.text.weight.semibold),
                        ),
                );
            }
            let last = i + 1 == count || self.entries[i + 1].day != e.day;
            let mut rail = col()
                .align(Align::Center)
                .gap(t.spacing.s1)
                .child(face(cx, &e.who, side));
            if !last {
                rail = rail.child(el().w(1.0).grow(1.0).fill(c.line));
            }
            let mut subject = words::<S>(t, e.what.clone(), c.text_strong)
                .key(format!("{key}:{}:what", e.id))
                .weight(t.text.weight.semibold);
            if let Some(f) = self.on_open.clone() {
                let id = e.id.clone();
                subject = pressable(
                    t,
                    subject
                        .role(Role::Link)
                        .label(e.what.clone())
                        .radius(t.radii.small)
                        .hover_fill(crate::look::hover(t))
                        .pressed_fill(crate::look::held(t))
                        .on_press_with(move |s, a| f(s, a, id.clone())),
                    false,
                );
            }
            let line = wrap_row()
                .gap(t.spacing.s1)
                .align(Align::Center)
                // The first line shares its middle with the face beside it.
                .pad_xy(0.0, ((side - t.text.sm.line) * 0.5).max(0.0))
                .child(words(t, e.who.clone(), c.text_strong).weight(t.text.weight.semibold))
                .child(words(t, e.did.clone(), c.text_muted))
                .child(subject)
                .child(caption(t, e.time.clone()).margin_start(t.spacing.s1));
            let mut said = col()
                .grow(1.0)
                .min_w(0.0)
                .gap(t.spacing.s1)
                .pad_edges(weft::Edges {
                    bottom: t.spacing.s4,
                    ..Default::default()
                })
                .child(line);
            if !e.note.is_empty() {
                said = said.child(
                    el().pad_xy(t.spacing.s3, t.spacing.s2)
                        .radius(t.radii.medium)
                        .fill(c.sunken)
                        .child(words(t, e.note.clone(), c.text_body)),
                );
            }
            feed = feed.child(
                row()
                    .key(format!("{key}:{}", e.id))
                    .role(Role::ListItem)
                    .w_full()
                    .gap(t.spacing.s3)
                    .animate(expand_spring())
                    .enter(reveal_slip(-8.0))
                    .exit(collapse_exit(t))
                    .child(rail)
                    .child(said),
            );
        }
        feed
    }
}

/// One thing to do to get started.
#[derive(Clone, Debug)]
pub struct ChecklistItem {
    /// Its id.
    pub id: String,
    /// Its name.
    pub title: String,
    /// Why, or how.
    pub text: String,
    /// The press that does it.
    pub action: String,
    /// Whether it is done.
    pub done: bool,
}

impl ChecklistItem {
    /// The task `title`.
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> ChecklistItem {
        ChecklistItem {
            id: id.into(),
            title: title.into(),
            text: String::new(),
            action: String::new(),
            done: false,
        }
    }

    /// Why or how, and the press that does it.
    pub fn about(mut self, text: impl Into<String>, action: impl Into<String>) -> Self {
        self.text = text.into();
        self.action = action.into();
        self
    }

    /// Whether it is done.
    pub fn done(mut self, on: bool) -> Self {
        self.done = on;
        self
    }
}

/// The words of an [`OnboardingChecklist`].
#[derive(Clone, Debug)]
pub struct ChecklistLabels {
    /// Its heading ("Get started").
    pub heading: String,
    /// How far, with `{done}` and `{all}` in it ("{done} of {all} done").
    pub progress: String,
    /// Said once all is done ("You are all set").
    pub finished: String,
}

/// What is left to do to get started: a bar of how far, and the tasks, one open at a time with
/// what it is for and a press that does it. A task done draws its check.
pub struct OnboardingChecklist<S> {
    key: Key,
    labels: ChecklistLabels,
    items: Vec<ChecklistItem>,
    open: String,
    on_open: Option<Handler<S, String>>,
    on_act: Option<Handler<S, String>>,
}

impl<S: 'static> OnboardingChecklist<S> {
    /// The `items`, the one with the id `open` opened.
    pub fn new(
        key: impl Into<Key>,
        labels: ChecklistLabels,
        items: impl IntoIterator<Item = ChecklistItem>,
        open: impl Into<String>,
    ) -> OnboardingChecklist<S> {
        OnboardingChecklist {
            key: key.into(),
            labels,
            items: items.into_iter().collect(),
            open: open.into(),
            on_open: None,
            on_act: None,
        }
    }

    /// Told the id of the task asked to open (the open one's asks to close: an empty id).
    pub fn on_open(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_open = Some(Rc::new(f));
        self
    }

    /// Told the id of the task whose press is pressed.
    pub fn on_act(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_act = Some(Rc::new(f));
        self
    }

    /// Builds the list.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let l = self.labels;
        let all = self.items.len();
        let done = self.items.iter().filter(|i| i.done).count();
        let finished = all > 0 && done == all;
        let said = if finished {
            l.finished
        } else {
            l.progress
                .replace("{done}", &cx.number(done as f64, 0))
                .replace("{all}", &cx.number(all as f64, 0))
        };
        let part = share(done as f64, all as f64);
        let mut card = col()
            .key(self.key)
            .role(Role::Group)
            .label(l.heading.clone())
            .w_full()
            .pad(t.spacing.s3)
            .gap(t.spacing.s1)
            .child(
                col()
                    .pad(t.spacing.s2)
                    .gap(t.spacing.s2)
                    .child(
                        wrap_row()
                            .justify(Justify::SpaceBetween)
                            .align(Align::Center)
                            .gap(t.spacing.s2)
                            .child(title(t, l.heading.clone()))
                            .child(caption(t, said.clone()).live(Live::Polite)),
                    )
                    .child(
                        el().w_full()
                            .h(6.0)
                            .radius(3.0)
                            .fill(c.line)
                            .role(Role::ProgressBar)
                            .label(l.heading)
                            .value_text(said)
                            .child(
                                el().key(format!("{key}:fill"))
                                    .w_frac(part)
                                    .h(6.0)
                                    .radius(3.0)
                                    .fill(if finished { c.success } else { c.accent })
                                    .animate(gentle(t)),
                            ),
                    ),
            );
        let side = 22.0;
        let done_fill = crate::look::solid_success_fill(t);
        for item in self.items {
            let k = format!("{key}:{}", item.id);
            let open = item.id == self.open;
            let mut mark = el()
                .key(format!("{k}:mark"))
                .size(side, side)
                .shrink(0.0)
                .center()
                .radius(side / 2.0)
                .fill(if item.done {
                    done_fill
                } else {
                    done_fill.with_alpha(0.0)
                })
                .border(
                    1.5,
                    if item.done {
                        done_fill
                    } else {
                        crate::look::mark_border(t)
                    },
                )
                .animate(pop_spring());
            if item.done {
                mark = mark.child(drawn_check(
                    t,
                    format!("{k}:check"),
                    13.0,
                    crate::look::ink_on_fill(done_fill),
                ));
            }
            let ink = if item.done {
                c.text_muted
            } else {
                c.text_strong
            };
            let mut head = row()
                .key(format!("{k}:head"))
                .role(Role::Button)
                .label(item.title.clone())
                .checked(item.done)
                .expanded(open)
                .w_full()
                .align(Align::Center)
                .gap(t.spacing.s3)
                .pad(t.spacing.s2)
                .radius(t.radii.medium)
                .hover_fill(crate::look::hover(t))
                .pressed_fill(crate::look::held(t))
                .child(mark)
                .child(
                    words(t, item.title, ink)
                        .weight(t.text.weight.medium)
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(crate::look::disclosure_chevron(open, 14.0, c.text_muted));
            if let Some(f) = self.on_open.clone() {
                let next = if open { String::new() } else { item.id.clone() };
                head = head.on_press_with(move |s, a| f(s, a, next.clone()));
            }
            let body = open.then(|| {
                let mut body = col()
                    .w_full()
                    .align(Align::Start)
                    .gap(t.spacing.s3)
                    .pad_edges(weft::Edges {
                        bottom: t.spacing.s3,
                        ..Default::default()
                    })
                    .pad_start(t.spacing.s2 + side + t.spacing.s3)
                    .pad_end(t.spacing.s2)
                    .child(words(t, item.text, c.text_muted));
                if !item.action.is_empty() && !item.done {
                    let mut press =
                        Button::new(format!("{k}:act"), item.action).size(ButtonSize::Compact);
                    if let Some(f) = self.on_act.clone() {
                        let id = item.id.clone();
                        press = press.on_press(move |s, a| f(s, a, id.clone()));
                    }
                    body = body.child(press.build(cx));
                }
                body
            });
            card = card.child(
                col()
                    .w_full()
                    .child(pressable(t, head, false))
                    .child(disclosure_body(format!("{k}:body"), t, body)),
            );
        }
        card_frame(t, CardStyle::Raised, card)
    }
}

/// A figure on a profile.
#[derive(Clone, Debug)]
pub struct ProfileStat {
    /// The figure as written.
    pub value: String,
    /// What it counts.
    pub label: String,
}

impl ProfileStat {
    /// `value` of `label`.
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> ProfileStat {
        ProfileStat {
            value: value.into(),
            label: label.into(),
        }
    }
}

/// The head of a profile: a cover, the face over its edge, the name, handle and words, a few
/// figures, and the app's presses at the end.
pub struct ProfileHeader<S> {
    key: Key,
    name: String,
    handle: String,
    about: String,
    cover: Option<(Color, Color)>,
    stats: Vec<ProfileStat>,
    actions: Vec<El<S>>,
}

impl<S: 'static> ProfileHeader<S> {
    /// The profile of `name`.
    pub fn new(key: impl Into<Key>, name: impl Into<String>) -> ProfileHeader<S> {
        ProfileHeader {
            key: key.into(),
            name: name.into(),
            handle: String::new(),
            about: String::new(),
            cover: None,
            stats: Vec::new(),
            actions: Vec::new(),
        }
    }

    /// The name they are addressed by ("@nora").
    pub fn handle(mut self, words: impl Into<String>) -> Self {
        self.handle = words.into();
        self
    }

    /// Words about them.
    pub fn about(mut self, words: impl Into<String>) -> Self {
        self.about = words.into();
        self
    }

    /// The two ends of the cover's colour.
    pub fn cover(mut self, from: Color, to: Color) -> Self {
        self.cover = Some((from, to));
        self
    }

    /// Figures under the words.
    pub fn stats(mut self, stats: impl IntoIterator<Item = ProfileStat>) -> Self {
        self.stats = stats.into_iter().collect();
        self
    }

    /// A press at the end of the name's line.
    pub fn action(mut self, el: El<S>) -> Self {
        self.actions.push(el);
        self
    }

    /// Builds the header.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let (from, to) = self
            .cover
            .unwrap_or((c.accent.mix(c.raised, 0.55), c.accent));
        let face_side = 76.0;
        let big = scaled(t, face_side);
        let mut head = wrap_row()
            .w_full()
            .justify(Justify::SpaceBetween)
            .align(Align::End)
            .gap(t.spacing.s3)
            .child(
                el().margin_edges(weft::Edges {
                    top: -big / 2.0,
                    ..Default::default()
                })
                .pad(3.0)
                .radius(big / 2.0 + 3.0)
                .fill(c.raised)
                .child(face(cx, &self.name, face_side)),
            );
        if !self.actions.is_empty() {
            head = head.child(row().gap(t.spacing.s2).children(self.actions));
        }
        let mut body = col()
            .w_full()
            .pad_edges(weft::Edges {
                left: t.spacing.s5,
                right: t.spacing.s5,
                bottom: t.spacing.s5,
                ..Default::default()
            })
            .gap(t.spacing.s3)
            .child(head)
            .child(
                col()
                    .child(title(t, self.name.clone()))
                    .child(caption(t, self.handle)),
            );
        if !self.about.is_empty() {
            body = body.child(words(t, self.about, c.text_body));
        }
        if !self.stats.is_empty() {
            let mut stats = wrap_row().gap(t.spacing.s5).line_gap(t.spacing.s2);
            for s in self.stats {
                stats = stats.child(
                    row()
                        .role(Role::Text)
                        .label(format!("{} {}", s.value, s.label))
                        .gap(t.spacing.s1)
                        .child(strong(t, s.value).tabular_nums().a11y_hidden(true))
                        .child(words(t, s.label, c.text_muted).a11y_hidden(true)),
                );
            }
            body = body.child(stats);
        }
        card_frame(
            t,
            CardStyle::Raised,
            col()
                .key(self.key)
                .role(Role::Group)
                .label(self.name)
                .w_full()
                .clip()
                .child(
                    el().w_full()
                        .h(96.0)
                        .linear_gradient(120.0, [(0.0, from), (1.0, to)])
                        .a11y_hidden(true),
                )
                .child(body),
        )
    }
}

/// One person asked in and not yet here.
#[derive(Clone, Debug)]
pub struct Invitee {
    /// Their address.
    pub email: String,
    /// The role they were asked in as.
    pub role: String,
}

impl Invitee {
    /// `email`, asked in as `role`.
    pub fn new(email: impl Into<String>, role: impl Into<String>) -> Invitee {
        Invitee {
            email: email.into(),
            role: role.into(),
        }
    }
}

/// The words of an [`InviteBlock`].
#[derive(Clone, Debug)]
pub struct InviteLabels {
    /// Its heading ("Invite your team").
    pub heading: String,
    /// A line under it.
    pub lead: String,
    /// The field's name ("Email").
    pub email: String,
    /// Its placeholder.
    pub hint: String,
    /// The roles' name ("Role").
    pub role: String,
    /// The press ("Invite").
    pub invite: String,
    /// The press that takes one back ("Revoke").
    pub revoke: String,
    /// The press that copies the link ("Copy invite link").
    pub copy: String,
}

/// Asking people in: an address and a role, those asked and not yet here, and a link to copy.
pub struct InviteBlock<S> {
    key: Key,
    labels: InviteLabels,
    value: String,
    roles: Vec<String>,
    role: usize,
    pending: Vec<Invitee>,
    link: String,
    copied: bool,
    on_input: Option<Handler<S, String>>,
    on_role: Option<Handler<S, usize>>,
    on_invite: Option<Action<S>>,
    on_revoke: Option<Handler<S, String>>,
    on_copy: Option<Action<S>>,
}

impl<S: 'static> InviteBlock<S> {
    /// The block with its field holding `value` and the roles to choose from.
    pub fn new(
        key: impl Into<Key>,
        labels: InviteLabels,
        value: impl Into<String>,
        roles: impl IntoIterator<Item = impl Into<String>>,
        role: usize,
    ) -> InviteBlock<S> {
        InviteBlock {
            key: key.into(),
            labels,
            value: value.into(),
            roles: roles.into_iter().map(Into::into).collect(),
            role,
            pending: Vec::new(),
            link: String::new(),
            copied: false,
            on_input: None,
            on_role: None,
            on_invite: None,
            on_revoke: None,
            on_copy: None,
        }
    }

    /// Those asked and not yet here.
    pub fn pending(mut self, people: impl IntoIterator<Item = Invitee>) -> Self {
        self.pending = people.into_iter().collect();
        self
    }

    /// The link anyone can join by, and whether it was just copied.
    pub fn link(mut self, link: impl Into<String>, copied: bool) -> Self {
        self.link = link.into();
        self.copied = copied;
        self
    }

    /// Told what is typed.
    pub fn on_input(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_input = Some(Rc::new(f));
        self
    }

    /// Told the role chosen.
    pub fn on_role(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_role = Some(Rc::new(f));
        self
    }

    /// Runs when an address is to be asked in. The press is off until it looks like one.
    pub fn on_invite(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_invite = Some(Rc::new(f));
        self
    }

    /// Told the address to take back.
    pub fn on_revoke(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_revoke = Some(Rc::new(f));
        self
    }

    /// Runs when the link is copied.
    pub fn on_copy(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_copy = Some(Rc::new(f));
        self
    }

    /// Builds the block.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let l = self.labels;
        let ready = looks_like_email(&self.value);
        let mut field = TextInput::new(format!("{key}:email"), l.email, self.value)
            .placeholder(l.hint)
            .leading_icon(Builtin::Mail);
        if let Some(f) = self.on_input {
            field = field.on_change(move |s, a, v| f(s, a, v));
        }
        let mut press = Button::new(format!("{key}:invite"), l.invite).disabled(!ready);
        if let Some(f) = self.on_invite {
            let g = Rc::clone(&f);
            field = field.on_submit(move |s, a| {
                if ready {
                    g(s, a);
                }
            });
            press = press.on_press(move |s, a| f(s, a));
        }
        let mut roles = Segmented::new(format!("{key}:role"), l.role, self.roles.clone())
            .selected(Some(self.role.min(self.roles.len().saturating_sub(1))));
        if let Some(f) = self.on_role {
            roles = roles.on_select(move |s, a, i| f(s, a, i));
        }
        let mut card = col()
            .key(self.key)
            .role(Role::Group)
            .label(l.heading.clone())
            .w_full()
            .pad(t.spacing.s5)
            .gap(t.spacing.s4)
            .animate(expand_spring())
            .child(
                col()
                    .gap(t.spacing.s1)
                    .child(title(t, l.heading))
                    .child(words(t, l.lead, c.text_muted)),
            )
            .child(col().w_full().child(field.build(cx)))
            .child(
                wrap_row()
                    .justify(Justify::SpaceBetween)
                    .align(Align::Center)
                    .gap(t.spacing.s2)
                    .child(roles.build(cx))
                    .child(press.build(cx)),
            );
        if !self.pending.is_empty() {
            let mut list = col().w_full().role(Role::List).animate(expand_spring());
            for p in self.pending {
                let mut line = row()
                    .key(format!("{key}:pending:{}", p.email))
                    .role(Role::ListItem)
                    .label(format!("{}, {}", p.email, p.role))
                    .w_full()
                    .align(Align::Center)
                    .gap(t.spacing.s3)
                    .pad_xy(0.0, t.spacing.s2)
                    .animate(expand_spring())
                    .enter(Transition::fade(expand_spring()).offset(0.0, -6.0))
                    .exit(collapse_exit(t))
                    .child(face(cx, &p.email, 28.0))
                    .child(
                        words(t, p.email.clone(), c.text_strong)
                            .grow(1.0)
                            .min_w(0.0)
                            .max_lines(1),
                    )
                    .child(Tag::new(p.role).size(TagSize::Small).build(cx));
                if let Some(f) = self.on_revoke.clone() {
                    let email = p.email.clone();
                    line = line.child(
                        IconButton::new(
                            format!("{key}:revoke:{}", p.email),
                            format!("{}: {}", l.revoke, p.email),
                            Builtin::Close,
                        )
                        .size(ButtonSize::XSmall)
                        .on_press(move |s, a| f(s, a, email.clone()))
                        .build(cx),
                    );
                }
                list = list.child(line);
            }
            card = card.child(rule(t)).child(list);
        }
        if !self.link.is_empty() {
            let mut copy = CopyButton::new(
                format!("{key}:copy"),
                l.copy,
                self.link.clone(),
                self.copied,
            );
            if let Some(f) = self.on_copy {
                copy = copy.on_copy(move |s, a| f(s, a));
            }
            card = card.child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .gap(t.spacing.s2)
                    .pad(Inset::GAP)
                    .pad_start(t.spacing.s3)
                    .radius(Inset::of(t).outer())
                    .fill(c.sunken)
                    .child(icon(Builtin::Link).size(14.0).color(c.text_muted).el())
                    .child(
                        words(t, self.link, c.text_body)
                            .grow(1.0)
                            .min_w(0.0)
                            .max_lines(1),
                    )
                    .child(copy.build(cx)),
            );
        }
        card_frame(t, CardStyle::Raised, card)
    }
}
