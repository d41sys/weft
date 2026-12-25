//! Paying: a plastic card that turns for its code, the ways to pay, the steps of a checkout,
//! where an order is, and the receipt.

use std::rc::Rc;

use weft::motion::{Motion, Transition};
use weft::{
    Act, Align, Color, ColorExt, Cx, El, Family, Icon, Justify, Key, KeyEvent, Rect, Repeat, Role,
    TextAlign, col, el, icon, path, row, text,
};

use super::{Money, caption, outline, painted_width, rule, strong, title, words};
use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::card::{CardStyle, card_frame};
use crate::look::{
    Action, Handler, Inset, check_enter, collapse_exit, disclosure_body, drawn_check, eased_height,
    gentle, pressable, quick, reveal_slip, scaled, stagger_enter,
};

/// How a [`PaymentCard`] is painted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CardFace {
    /// Near black.
    #[default]
    Ink,
    /// The theme's accent.
    Accent,
    /// Warm: orange into rose.
    Sunset,
    /// Cool: teal into blue.
    Tide,
    /// A light card in the theme's surface.
    Paper,
}

impl CardFace {
    /// All the faces.
    pub const ALL: [CardFace; 5] = [
        CardFace::Ink,
        CardFace::Accent,
        CardFace::Sunset,
        CardFace::Tide,
        CardFace::Paper,
    ];

    fn paint<S>(self, t: &weft::Theme, el: El<S>) -> (El<S>, Color) {
        let accent = t.colors.accent;
        let two = |a: u32, b: u32| [(0.0, Color::hex(a)), (1.0, Color::hex(b))];
        let white = Color::WHITE;
        match self {
            // On a dark surface the dark card needs an edge to end at.
            CardFace::Ink => (
                el.linear_gradient(135.0, two(0x2B2D36, 0x0E0F13)).border(
                    if t.scheme.is_dark() { 1.0 } else { 0.0 },
                    t.colors.line_strong,
                ),
                white,
            ),
            CardFace::Accent => (
                el.linear_gradient(135.0, [(0.0, accent), (1.0, accent.mix(Color::BLACK, 0.5))]),
                crate::look::ink_on_fill(accent.mix(Color::BLACK, 0.2)),
            ),
            CardFace::Sunset => (el.linear_gradient(135.0, two(0xC2410C, 0x9D174D)), white),
            CardFace::Tide => (el.linear_gradient(135.0, two(0x0F766E, 0x1E3A8A)), white),
            CardFace::Paper => (
                el.fill(t.colors.raised).border(1.0, t.colors.line_strong),
                t.colors.text_strong,
            ),
        }
    }
}

/// The card's network, as the app names it: the kit draws no mark of its own.
#[derive(Clone, Debug)]
pub struct CardBrand {
    /// Its name.
    pub name: String,
    /// Its mark, drawn before the name.
    pub mark: Option<Icon>,
}

impl CardBrand {
    /// A network called `name`.
    pub fn new(name: impl Into<String>) -> CardBrand {
        CardBrand {
            name: name.into(),
            mark: None,
        }
    }

    /// Its mark.
    pub fn mark(mut self, mark: impl Into<Icon>) -> Self {
        self.mark = Some(mark.into());
        self
    }
}

/// The groups a card number is written in: 4-6-5 for fifteen digits, 4-6-4 for fourteen, and
/// fours otherwise. Anything that is not a digit or a mask dot is left out.
pub fn card_groups(number: &str) -> Vec<String> {
    let digits: Vec<char> = number
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '•' || *c == '*')
        .take(19)
        .collect();
    let pattern: &[usize] = match digits.len() {
        15 => &[4, 6, 5],
        14 => &[4, 6, 4],
        _ => &[4, 4, 4, 4, 3],
    };
    let mut groups = Vec::new();
    let mut at = 0;
    for &n in pattern {
        if at >= digits.len() {
            break;
        }
        let end = (at + n).min(digits.len());
        groups.push(digits[at..end].iter().collect());
        at = end;
    }
    groups
}

/// The words of a [`PaymentCard`].
#[derive(Clone, Debug)]
pub struct PaymentCardLabels {
    /// What it is ("Payment card").
    pub name: String,
    /// Over the holder's name ("Card holder").
    pub holder: String,
    /// Over the end date ("Expires").
    pub expires: String,
    /// Over the code on the back ("Security code").
    pub code: String,
    /// The press that turns it over ("Turn the card over").
    pub turn: String,
}

/// A plastic card: number in groups, holder and end date on the front, the code on the back.
/// Pressed, it turns over.
pub struct PaymentCard<S> {
    key: Key,
    labels: PaymentCardLabels,
    number: String,
    holder: String,
    expires: String,
    code: String,
    brand: Option<CardBrand>,
    face: CardFace,
    turned: bool,
    width: f32,
    on_turn: Option<Action<S>>,
}

impl<S: 'static> PaymentCard<S> {
    /// The card with `number`, `holder` and end date `expires` (as written, "08/29").
    pub fn new(
        key: impl Into<Key>,
        labels: PaymentCardLabels,
        number: impl Into<String>,
        holder: impl Into<String>,
        expires: impl Into<String>,
    ) -> PaymentCard<S> {
        PaymentCard {
            key: key.into(),
            labels,
            number: number.into(),
            holder: holder.into(),
            expires: expires.into(),
            code: String::new(),
            brand: None,
            face: CardFace::Ink,
            turned: false,
            width: 320.0,
            on_turn: None,
        }
    }

    /// The code on the back.
    pub fn code(mut self, code: impl Into<String>) -> Self {
        self.code = code.into();
        self
    }

    /// The network.
    pub fn brand(mut self, brand: CardBrand) -> Self {
        self.brand = Some(brand);
        self
    }

    /// How it is painted.
    pub fn face(mut self, face: CardFace) -> Self {
        self.face = face;
        self
    }

    /// Whether the back is up.
    pub fn turned(mut self, on: bool) -> Self {
        self.turned = on;
        self
    }

    /// Its width, px; the height follows.
    pub fn width(mut self, px: f32) -> Self {
        self.width = px.clamp(200.0, 480.0);
        self
    }

    /// Runs when it is pressed, to turn it over.
    pub fn on_turn(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_turn = Some(Rc::new(f));
        self
    }

    /// Builds the card.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let key = self.key.as_str().to_string();
        let l = self.labels;
        let w = painted_width(cx, self.width);
        let h = (w / 1.586).round();
        let pad = (w * 0.06).round();
        let radius = t.radii.large.max(10.0);
        let turned = self.turned;
        let side = |suffix: &str, up: bool, away: f32, content: El<S>| {
            let (body, _) = self.face.paint(t, el().radius(radius).clip());
            // The two sides turn together; which of them is seen changes half way, edge on.
            el().key(format!("{key}:{suffix}"))
                .absolute()
                .left(0.0)
                .top(0.0)
                .w(w)
                .h(h)
                .perspective(900.0)
                .rotate_y(if up { 0.0 } else { away })
                .animate(Motion::ease_in_out(0.4))
                .child(
                    body.key(format!("{key}:{suffix}:face"))
                        .w(w)
                        .h(h)
                        .opacity(if up { 1.0 } else { 0.0 })
                        .animate(Motion::linear(0.02).delay(0.19))
                        .child(content),
                )
        };
        let (_, ink) = self.face.paint::<S>(t, el());
        let dim = ink.with_alpha(0.72);
        let small = |s: String| {
            text(s)
                .font_size(t.text.xs.size)
                .line_height(t.text.xs.line)
                .color(dim)
                .max_lines(1)
        };
        let big = |s: String, px: f32| {
            text(s)
                .font_size(px)
                .line_height((px * 1.4).round())
                .color(ink)
                .weight(t.text.weight.medium)
                .max_lines(1)
        };
        let chip = el().w(w * 0.12).h(w * 0.09).radius(5.0).linear_gradient(
            135.0,
            [(0.0, Color::hex(0xF5D98B)), (1.0, Color::hex(0xB8902F))],
        );
        let mut top = row().justify(Justify::SpaceBetween).align(Align::Center);
        top = top.child(chip);
        if let Some(brand) = &self.brand {
            let mut mark = row().align(Align::Center).gap(6.0);
            if let Some(glyph) = &brand.mark {
                mark = mark.child(icon(glyph.clone()).size(20.0).color(ink).el());
            }
            top = top.child(mark.child(big(brand.name.clone(), t.text.md.size)));
        }
        let groups = card_groups(&self.number);
        let digit = (w / 17.0).round();
        let mut number = row().dir(weft::Direction::Ltr).gap((digit * 0.6).round());
        for group in &groups {
            number = number.child(big(group.clone(), digit).family(Family::Mono));
        }
        let pair = |label: String, value: String| {
            col()
                .min_w(0.0)
                .child(small(label))
                .child(big(value, t.text.sm.size))
        };
        let front = col()
            .w(w)
            .h(h)
            .pad(pad)
            .justify(Justify::SpaceBetween)
            .child(top)
            .child(number)
            .child(
                row()
                    .justify(Justify::SpaceBetween)
                    .gap(12.0)
                    .child(pair(l.holder, self.holder.clone()).grow(1.0))
                    .child(pair(l.expires.clone(), self.expires.clone()).shrink(0.0)),
            );
        let stripe = el().w(w).h(h * 0.2).shrink(0.0).fill(Color::hex(0x08080A));
        let strip = row()
            .dir(weft::Direction::Ltr)
            .justify(Justify::End)
            .align(Align::Center)
            .h(h * 0.17)
            .pad_xy(10.0, 0.0)
            .radius(4.0)
            .fill(Color::hex(0xF1F1F4))
            .child(
                text(self.code.clone())
                    .font_size(t.text.sm.size)
                    .family(Family::Mono)
                    .color(Color::hex(0x18181B)),
            );
        let back = col()
            .w(w)
            .h(h)
            .gap(12.0)
            .child(el().h(h * 0.08).shrink(0.0))
            .child(stripe)
            .child(
                col()
                    .pad_xy(pad, 0.0)
                    .gap(4.0)
                    .child(small(l.code.clone()))
                    .child(strip),
            );
        let number_words = groups.join(" ");
        let spoken = if turned {
            format!("{} {}", l.code, self.code)
        } else {
            format!(
                "{number_words}, {}, {} {}",
                self.holder, l.expires, self.expires
            )
        };
        let mut card = el()
            .key(self.key.clone())
            .role(Role::Group)
            .label(l.name)
            .value_text(spoken)
            .w(w)
            .h(h)
            .shrink(0.0)
            .radius(radius)
            .child(side("front", !turned, -180.0, front).a11y_hidden(true))
            .child(side("back", turned, 180.0, back).a11y_hidden(true));
        if let Some(f) = self.on_turn {
            card = card
                .role(Role::Button)
                .label(l.turn)
                .checked(turned)
                .on_press_with(move |s, a| f(s, a));
            card = pressable(t, card, false);
        }
        card
    }
}

/// One way to pay.
pub struct PayMethod<S> {
    /// Its id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// A line about it.
    pub note: String,
    /// Its picture.
    pub icon: Icon,
    /// What opens under it once it is chosen: its fields.
    pub body: Option<El<S>>,
}

impl<S> PayMethod<S> {
    /// The way `id`, called `name`.
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        icon: impl Into<Icon>,
    ) -> PayMethod<S> {
        PayMethod {
            id: id.into(),
            name: name.into(),
            note: String::new(),
            icon: icon.into(),
            body: None,
        }
    }

    /// A line about it.
    pub fn note(mut self, words: impl Into<String>) -> Self {
        self.note = words.into();
        self
    }

    /// What opens under it once chosen.
    pub fn body(mut self, body: El<S>) -> Self {
        self.body = Some(body);
        self
    }
}

/// The ways to pay as rows of one choice; the chosen one opens with its fields. The arrows,
/// Home and End choose.
pub struct PaymentMethods<S> {
    key: Key,
    label: String,
    methods: Vec<PayMethod<S>>,
    chosen: String,
    on_choose: Option<Handler<S, String>>,
}

impl<S: 'static> PaymentMethods<S> {
    /// The `methods`, the one with the id `chosen` open.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        methods: impl IntoIterator<Item = PayMethod<S>>,
        chosen: impl Into<String>,
    ) -> PaymentMethods<S> {
        PaymentMethods {
            key: key.into(),
            label: label.into(),
            methods: methods.into_iter().collect(),
            chosen: chosen.into(),
            on_choose: None,
        }
    }

    /// Told the id chosen.
    pub fn on_choose(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_choose = Some(Rc::new(f));
        self
    }

    /// Builds the rows.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let ids: Vec<String> = self.methods.iter().map(|m| m.id.clone()).collect();
        let count = ids.len();
        let at = ids.iter().position(|id| *id == self.chosen);
        let mut root = col()
            .key(self.key)
            .role(Role::RadioGroup)
            .label(self.label)
            .w_full()
            .clip();
        for (i, m) in self.methods.into_iter().enumerate() {
            let on = Some(i) == at;
            let k = format!("{key}:{}", m.id);
            let dot = el()
                .size(18.0, 18.0)
                .shrink(0.0)
                .center()
                .radius(9.0)
                .border(
                    if on { 5.0 } else { 1.5 },
                    if on {
                        c.accent
                    } else {
                        crate::look::mark_border(t)
                    },
                )
                .key(format!("{k}:dot"))
                .animate(quick(t));
            let mut head = row()
                .key(format!("{k}:head"))
                .role(Role::Radio)
                .label(m.name.clone())
                .describe(m.note.clone())
                .checked(on)
                .w_full()
                .align(Align::Center)
                .gap(t.spacing.s3)
                .pad_xy(t.spacing.s4 - Inset::GAP, t.spacing.s3 - Inset::GAP)
                // In from the card's edge by the gap and its line, so the focus ring shows
                // whole and the two corners share a centre.
                .radius(Inset::at(t.radii.large, Inset::GAP + 1.0).radius)
                .hover_fill(crate::look::hover(t))
                .pressed_fill(crate::look::held(t))
                .child(dot)
                .child(icon(m.icon).size(18.0).color(c.text_muted).el())
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .child(strong(t, m.name))
                        .child(caption(t, m.note)),
                );
            if let Some(f) = self.on_choose.clone() {
                let id = m.id.clone();
                head = head.on_press_with(move |s, a| f(s, a, id.clone()));
            }
            head = pressable(t, head, false);
            if i > 0 {
                root = root.child(rule(t));
            }
            let body = m
                .body
                .filter(|_| on)
                .map(|b| el().w_full().pad(t.spacing.s4).child(b));
            root = root.child(
                col()
                    .w_full()
                    .child(el().w_full().pad(Inset::GAP).child(head))
                    .child(disclosure_body(format!("{k}:body"), t, body)),
            );
        }
        if let Some(f) = self.on_choose {
            root = root.on_key_with(move |s, a, ev: &KeyEvent| {
                // Keys of a field in an open row are the field's own.
                let Some(from) = at.filter(|_| count > 0) else {
                    return false;
                };
                let to = match (ev.key.as_str(), a.rtl()) {
                    ("ArrowDown", _) | ("ArrowRight", false) | ("ArrowLeft", true) => {
                        (from + 1) % count
                    }
                    ("ArrowUp", _) | ("ArrowLeft", false) | ("ArrowRight", true) => {
                        (from + count - 1) % count
                    }
                    ("Home", _) => 0,
                    ("End", _) => count - 1,
                    _ => return false,
                };
                f(s, a, ids[to].clone());
                a.focus(format!("{key}:{}:head", ids[to]));
                true
            });
        }
        card_frame(t, CardStyle::Raised, root)
    }
}

/// The words of [`CheckoutSteps`].
#[derive(Clone, Debug)]
pub struct CheckoutLabels {
    /// What the steps are ("Checkout").
    pub name: String,
    /// The press that opens a done step again ("Edit").
    pub edit: String,
    /// Said of a done step ("Done").
    pub done: String,
}

/// One step of a checkout.
pub struct CheckoutStep<S> {
    /// Its title.
    pub title: String,
    /// What was chosen there, said once it is done.
    pub summary: String,
    /// Its form, open while it is the step being filled in.
    pub body: El<S>,
}

impl<S> CheckoutStep<S> {
    /// The step `title` with its form.
    pub fn new(title: impl Into<String>, body: El<S>) -> CheckoutStep<S> {
        CheckoutStep {
            title: title.into(),
            summary: String::new(),
            body,
        }
    }

    /// What was chosen there.
    pub fn summary(mut self, words: impl Into<String>) -> Self {
        self.summary = words.into();
        self
    }
}

/// A checkout in steps down the page: one open at a time, the done ones closed to a line that
/// says what was chosen, with a press to change it.
pub struct CheckoutSteps<S> {
    key: Key,
    labels: CheckoutLabels,
    steps: Vec<CheckoutStep<S>>,
    current: usize,
    on_edit: Option<Handler<S, usize>>,
}

impl<S: 'static> CheckoutSteps<S> {
    /// The `steps`, the one at `current` open; `current` past the last means all are done.
    pub fn new(
        key: impl Into<Key>,
        labels: CheckoutLabels,
        steps: impl IntoIterator<Item = CheckoutStep<S>>,
        current: usize,
    ) -> CheckoutSteps<S> {
        CheckoutSteps {
            key: key.into(),
            labels,
            steps: steps.into_iter().collect(),
            current,
            on_edit: None,
        }
    }

    /// Told a done step's number to open again.
    pub fn on_edit(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_edit = Some(Rc::new(f));
        self
    }

    /// Builds the steps.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let l = self.labels;
        let mut root = col().key(self.key).role(Role::List).label(l.name).w_full();
        let side = scaled(t, 26.0);
        for (i, step) in self.steps.into_iter().enumerate() {
            let done = i < self.current;
            let now = i == self.current;
            let k = format!("{key}:{i}");
            let mark = if done {
                drawn_check(t, format!("{k}:check"), 14.0, c.on_accent)
            } else {
                text((i + 1).to_string())
                    .key(format!("{k}:number"))
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.semibold)
                    .color(if now { c.on_accent } else { c.text_muted })
                    .tabular_nums()
                    .enter(check_enter(t))
            };
            let dot = el()
                .key(format!("{k}:dot"))
                .size(side, side)
                .shrink(0.0)
                .center()
                .radius(side / 2.0)
                .fill(if done || now {
                    c.accent
                } else {
                    c.accent.with_alpha(0.0)
                })
                .border(1.5, if done || now { c.accent } else { c.line_strong })
                .animate(quick(t))
                .a11y_hidden(true)
                .child(mark);
            let mut name = col()
                .grow(1.0)
                .min_w(0.0)
                .child(strong(t, step.title.clone()).color(if done || now {
                    c.text_strong
                } else {
                    c.text_muted
                }));
            if done && !step.summary.is_empty() {
                name = name.child(
                    el().key(format!("{k}:summary"))
                        .enter(reveal_slip(4.0))
                        .child(caption(t, step.summary.clone())),
                );
            }
            let mut head = row()
                .align(Align::Center)
                .gap(t.spacing.s3)
                .pad_xy(t.spacing.s4, t.spacing.s3)
                .min_h(side + t.spacing.s3 * 2.0)
                .child(dot)
                .child(name);
            if done && let Some(f) = self.on_edit.clone() {
                head = head.child(
                    Button::new(format!("{k}:edit"), l.edit.clone())
                        .variant(ButtonVariant::Ghost)
                        .size(ButtonSize::Compact)
                        .on_press(move |s, a| f(s, a, i))
                        .build(cx)
                        .describe(step.title.clone()),
                );
            }
            let body = now.then(|| {
                el().w_full()
                    .pad_edges(weft::Edges {
                        left: t.spacing.s4,
                        right: t.spacing.s4,
                        bottom: t.spacing.s4,
                        ..Default::default()
                    })
                    .child(step.body)
            });
            let mut item = col()
                .key(format!("{k}:step"))
                .role(Role::ListItem)
                .label(step.title)
                .selected(now)
                .w_full();
            if done {
                item = item.value_text(l.done.clone());
            }
            if i > 0 {
                root = root.child(rule(t));
            }
            root = root.child(item.child(head).child(disclosure_body(
                format!("{k}:body"),
                t,
                body,
            )));
        }
        card_frame(t, CardStyle::Raised, root)
    }
}

/// One stage of an order.
#[derive(Clone, Debug)]
pub struct OrderStage {
    /// Its name ("Shipped").
    pub title: String,
    /// When, in the app's words; empty while unknown.
    pub when: String,
}

impl OrderStage {
    /// The stage `title`.
    pub fn new(title: impl Into<String>, when: impl Into<String>) -> OrderStage {
        OrderStage {
            title: title.into(),
            when: when.into(),
        }
    }
}

/// Where an order is: its stages on a line that fills as far as it has come, the stage it is at
/// marked by a ring that breathes. Across where there is room, down where there is not.
pub struct OrderTracker {
    key: Key,
    label: String,
    stages: Vec<OrderStage>,
    at: usize,
    width: Option<f32>,
}

impl OrderTracker {
    /// The order named `label`, at stage number `at`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        stages: impl IntoIterator<Item = OrderStage>,
        at: usize,
    ) -> OrderTracker {
        OrderTracker {
            key: key.into(),
            label: label.into(),
            stages: stages.into_iter().collect(),
            at,
            width: None,
        }
    }

    /// The width it has, px, which says whether it runs across or down.
    pub fn width(mut self, px: f32) -> Self {
        self.width = Some(px);
        self
    }

    /// Builds the tracker.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let count = self.stages.len();
        let width = self.width.unwrap_or_else(|| cx.size().0.min(720.0));
        let across = width >= scaled(t, 120.0) * count as f32;
        let at = self.at.min(count.saturating_sub(1));
        let dot_side = 22.0;
        let dot = |i: usize| {
            let done = i < at || (i == at && at + 1 == count);
            let now = i == at && !done;
            let mut mark = el()
                .key(format!("{key}:dot:{i}"))
                .size(dot_side, dot_side)
                .shrink(0.0)
                .center()
                .radius(dot_side / 2.0)
                .fill(if done { c.accent } else { c.raised })
                .border(
                    if now { 2.0 } else { 1.5 },
                    if done || now { c.accent } else { c.line_strong },
                )
                .animate(quick(t));
            if done {
                mark = mark.child(drawn_check(
                    t,
                    format!("{key}:check:{i}"),
                    13.0,
                    c.on_accent,
                ));
            } else if now {
                mark = mark.child(
                    el().key(format!("{key}:now:{i}"))
                        .size(8.0, 8.0)
                        .radius(4.0)
                        .fill(c.accent)
                        .enter(
                            Transition::new(Motion::ease(0.9).repeat(Repeat::Forever, true))
                                .opacity(0.25),
                        ),
                );
            }
            mark
        };
        let bar = |i: usize, across: bool, end: &str| {
            let full = i < at;
            let fill = el()
                .key(format!("{key}:run:{i}:{end}"))
                .absolute()
                .left(0.0)
                .top(0.0)
                .fill(c.accent)
                .opacity(if full { 1.0 } else { 0.0 })
                .animate(gentle(t));
            let fill = if across {
                fill.h(2.0).right(0.0)
            } else {
                fill.w(2.0).bottom(0.0)
            };
            let line = el().fill(c.line_strong).child(fill);
            if across {
                line.h(2.0).grow(1.0)
            } else {
                line.w(2.0).grow(1.0).min_h(t.spacing.s4)
            }
        };
        let blank = || el().h(2.0).grow(1.0);
        let mut root = if across { row() } else { col() }
            .key(self.key)
            .role(Role::List)
            .label(self.label)
            .w_full();
        for (i, stage) in self.stages.into_iter().enumerate() {
            let reached = i <= at;
            let name = strong::<S>(t, stage.title.clone()).color(if reached {
                c.text_strong
            } else {
                c.text_muted
            });
            let mut item = if across { col() } else { row() }
                .key(format!("{key}:stage:{i}"))
                .role(Role::ListItem)
                .label(format!("{} {}", stage.title, stage.when))
                .selected(i == at);
            if across {
                let line = row()
                    .w_full()
                    .align(Align::Center)
                    .child(if i == 0 {
                        blank()
                    } else {
                        bar(i - 1, true, "in")
                    })
                    .child(dot(i))
                    .child(if i + 1 == count {
                        blank()
                    } else {
                        bar(i, true, "out")
                    });
                item = item
                    .w(0.0)
                    .grow(1.0)
                    .min_w(0.0)
                    .align(Align::Center)
                    .gap(t.spacing.s2)
                    .child(line)
                    .child(name.text_align(TextAlign::Center))
                    .child(caption(t, stage.when).text_align(TextAlign::Center));
            } else {
                let mut rail = col().align(Align::Center).child(dot(i));
                if i + 1 < count {
                    rail = rail.child(bar(i, false, "out"));
                }
                item = item.w_full().gap(t.spacing.s3).child(rail).child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .pad_edges(weft::Edges {
                            bottom: t.spacing.s4,
                            ..Default::default()
                        })
                        .child(name)
                        .child(caption(t, stage.when)),
                );
            }
            root = root.child(item);
        }
        root
    }
}

/// One line of a receipt.
#[derive(Clone, Debug)]
pub struct ReceiptLine {
    /// What was bought.
    pub label: String,
    /// What it came to.
    pub amount: i64,
}

impl ReceiptLine {
    /// `label` for `amount`.
    pub fn new(label: impl Into<String>, amount: i64) -> ReceiptLine {
        ReceiptLine {
            label: label.into(),
            amount,
        }
    }
}

/// A paper receipt with a torn lower edge. Given a new [`Receipt::print`] number it prints in
/// again, line by line.
pub struct Receipt<S> {
    key: Key,
    heading: String,
    total_label: String,
    money: Money,
    lines: Vec<ReceiptLine>,
    meta: Vec<(String, String)>,
    foot: String,
    print: u64,
    extra: Option<El<S>>,
}

impl<S: 'static> Receipt<S> {
    /// The receipt of `heading` (the shop), its sum named `total_label`.
    pub fn new(
        key: impl Into<Key>,
        heading: impl Into<String>,
        total_label: impl Into<String>,
        money: Money,
        lines: impl IntoIterator<Item = ReceiptLine>,
    ) -> Receipt<S> {
        Receipt {
            key: key.into(),
            heading: heading.into(),
            total_label: total_label.into(),
            money,
            lines: lines.into_iter().collect(),
            meta: Vec::new(),
            foot: String::new(),
            print: 0,
            extra: None,
        }
    }

    /// A pair in small words under the heading: the date, the order's number.
    pub fn meta(mut self, label: impl Into<String>, value: impl Into<String>) -> Self {
        self.meta.push((label.into(), value.into()));
        self
    }

    /// The words at the foot ("Thank you").
    pub fn foot(mut self, words: impl Into<String>) -> Self {
        self.foot = words.into();
        self
    }

    /// A code or a mark at the foot.
    pub fn extra(mut self, el: El<S>) -> Self {
        self.extra = Some(el);
        self
    }

    /// The number of the printing: a new one prints it again.
    pub fn print(mut self, n: u64) -> Self {
        self.print = n;
        self
    }

    /// Builds the receipt.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let width = painted_width(cx, 300.0);
        let print = self.print;
        let total: i64 = self
            .lines
            .iter()
            .fold(0i64, |sum, l| sum.saturating_add(l.amount));
        let paper = c.sunken;
        let mono = |s: String, ink: Color| words::<S>(t, s, ink).family(Family::Mono);
        let pair = |a: String, b: String, ink: Color| {
            row()
                .justify(Justify::SpaceBetween)
                .gap(t.spacing.s3)
                .child(mono(a, ink).min_w(0.0))
                .child(mono(b, ink))
        };
        let mut n = 0;
        let mut printed = |el: El<S>| {
            n += 1;
            el.key(format!("{key}:{print}:{n}"))
                .enter(stagger_enter(t, n))
        };
        let mut body = col()
            .w_full()
            .pad(t.spacing.s5)
            .gap(t.spacing.s2)
            .fill(paper)
            .child(printed(
                title(t, self.heading.clone()).text_align(TextAlign::Center),
            ));
        for (label, value) in self.meta {
            body = body.child(printed(pair(label, value, c.text_muted)));
        }
        body = body.child(printed(rule(t)));
        for line in self.lines {
            body = body.child(printed(pair(
                line.label,
                self.money.write(cx, line.amount),
                c.text_body,
            )));
        }
        body = body.child(printed(rule(t))).child(printed(
            pair(self.total_label, self.money.write(cx, total), c.text_strong)
                .pad_xy(0.0, t.spacing.s1),
        ));
        if !self.foot.is_empty() {
            body = body.child(printed(caption(t, self.foot).text_align(TextAlign::Center)));
        }
        if let Some(extra) = self.extra {
            body = body.child(printed(row().justify(Justify::Center).child(extra)));
        }
        // The torn edge: teeth of the paper hanging under it.
        let teeth = 25;
        let step = width / teeth as f32;
        let depth = 7.0;
        let mut points = vec![(0.0, 0.0)];
        for i in 0..teeth {
            let x = i as f32 * step;
            points.push((x + step / 2.0, depth));
            points.push((x + step, 0.0));
        }
        let edge = path(outline(&points, true))
            .view_box(Rect::new(0.0, 0.0, width, depth))
            .size(width, depth)
            .shrink(0.0)
            .path_fill(paper)
            .a11y_hidden(true);
        let sheet = col()
            .key(format!("{key}:sheet:{print}"))
            .w(width)
            .enter(Transition::fade(gentle(t)).offset(0.0, -28.0))
            .exit(collapse_exit(t))
            .child(body.radius_corners([t.radii.small, t.radii.small, 0.0, 0.0]))
            .child(edge);
        el().key(self.key)
            .role(Role::Group)
            .label(self.heading)
            .w(width)
            .max_w(width)
            .child(eased_height(el().child(sheet)))
    }
}
