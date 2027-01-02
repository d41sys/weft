//! Clean layout, display, and disclosure containers: [`Grip`], [`Collapsible`], [`Accordion`],
//! [`List`], and [`RollingText`].

use std::rc::Rc;

use weft::motion::Motion;
use weft::{
    Align, BlendMode, Builtin, Color, Cx, Direction, El, Key, KeyEvent, Role, RoundWay, col, el,
    icon, row, text,
};

use crate::card::{CardStyle, card_frame};
use crate::choice::{Axis, Choice, Tone, key_move, reach};
use crate::disclosure::Disclosure;
use crate::divider::Divider;
use crate::kbd::{Kbd, KbdVariant};
use crate::look::{
    Action, Handler, RowLight, collapse_exit, disclosure_body, eased_height, graphemes, held,
    pressable, quick, reveal_slip, row_ink, row_weight, tone_ink,
};
use crate::tag::Tag;
use crate::typography::TypeSize;
use crate::values::{Face, rolling, written};

// ---- Grip ----

/// A minimal 6-dot drag handle used on sortable rows, split panes, and draggable tabs.
pub struct Grip {
    horizontal: bool,
}

impl Grip {
    /// Creates a vertical 2×3 dot grip handle (for dragging rows vertically).
    pub fn vertical() -> Grip {
        Grip { horizontal: false }
    }

    /// Creates a horizontal 3×2 dot grip handle (for dragging horizontal splitters).
    pub fn horizontal() -> Grip {
        Grip { horizontal: true }
    }

    /// Builds the grip element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let dot_color = cx.theme().colors.text_muted;
        let dot = || el().size(2.5, 2.5).radius(1.25).fill(dot_color).shrink(0.0);
        if self.horizontal {
            col()
                .gap(2.5)
                .shrink(0.0)
                .opacity(0.6)
                .child(row().gap(2.5).child(dot()).child(dot()).child(dot()))
                .child(row().gap(2.5).child(dot()).child(dot()).child(dot()))
        } else {
            row()
                .gap(2.5)
                .shrink(0.0)
                .opacity(0.6)
                .child(col().gap(2.5).child(dot()).child(dot()).child(dot()))
                .child(col().gap(2.5).child(dot()).child(dot()).child(dot()))
        }
    }
}

// ---- Collapsible ----

type HeaderKeyHandler<S> = Rc<dyn Fn(&mut S, &mut weft::Act, &KeyEvent) -> bool>;

/// A clean expandable section with a clickable header, chevron indicator, and hidden body.
pub struct Collapsible<S> {
    key: Key,
    title: String,
    subtitle: Option<String>,
    badge: Option<(String, Tone)>,
    open: bool,
    disabled: bool,
    bordered: bool,
    body: Option<El<S>>,
    on_toggle: Option<Handler<S, bool>>,
    on_header_key: Option<HeaderKeyHandler<S>>,
}

impl<S: 'static> Collapsible<S> {
    /// Creates a collapsible section with `key`, `title`, and current `open` state.
    pub fn new(key: impl Into<Key>, title: impl Into<String>, open: bool) -> Collapsible<S> {
        Collapsible {
            key: key.into(),
            title: title.into(),
            subtitle: None,
            badge: None,
            open,
            disabled: false,
            bordered: true,
            body: None,
            on_toggle: None,
            on_header_key: None,
        }
    }

    /// Adds a subtle secondary subtitle below or beside the title.
    pub fn subtitle(mut self, words: impl Into<String>) -> Self {
        self.subtitle = Some(words.into());
        self
    }

    /// Adds a trailing status badge on the header.
    pub fn badge(mut self, words: impl Into<String>, tone: Tone) -> Self {
        self.badge = Some((words.into(), tone));
        self
    }

    /// Removes the outer card border (for embedding inside an [`Accordion`]).
    pub fn borderless(mut self) -> Self {
        self.bordered = false;
        self
    }

    /// Disables user interaction.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// Sets the content shown while open.
    pub fn body(mut self, content: El<S>) -> Self {
        self.body = Some(content);
        self
    }

    /// Called with the next `open` boolean whenever the header is activated.
    pub fn on_toggle(mut self, f: impl Fn(&mut S, &mut weft::Act, bool) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }

    pub(crate) fn on_header_key(
        mut self,
        f: impl Fn(&mut S, &mut weft::Act, &KeyEvent) -> bool + 'static,
    ) -> Self {
        self.on_header_key = Some(Rc::new(f));
        self
    }

    /// Builds the collapsible element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let next = !self.open;
        let body_key = format!("{}:body", self.key);
        let mut header = Disclosure::new(format!("{}:header", self.key), self.title, self.open)
            .disabled(self.disabled);
        if let Some(sub) = self.subtitle {
            header = header.subtitle(sub);
        }
        if let Some((words, tone)) = self.badge {
            header = header.trailing(Tag::new(words).tone(tone).build(cx));
        }
        if let Some(cb) = self.on_toggle {
            header = header.on_press(move |s, a| cb(s, a, next));
        }
        let mut header = header.build(cx);
        if self.open && self.body.is_some() {
            header = header.controls(body_key);
        }
        if let Some(kh) = self.on_header_key {
            header = header.on_key_with(move |s, a, k| kh(s, a, k));
        }

        let key_str = self.key.as_str().to_string();
        let mut root = col().key(self.key).w_full();
        if self.bordered {
            root = card_frame(t, CardStyle::Panel, root).clip();
        }
        root = root.child(header);
        let body_el = match self.body {
            Some(body) if self.open => Some(
                col()
                    .w_full()
                    .child(Divider::horizontal().build(cx))
                    .child(col().w_full().pad(t.spacing.s3).child(body)),
            ),
            _ => None,
        };
        root.child(disclosure_body(key_str, t, body_el))
    }
}

// ---- Accordion ----

enum AccordionBody<S> {
    El(Box<El<S>>),
    Text(String),
}

/// One entry inside an [`Accordion`].
pub struct AccordionItem<S> {
    id: String,
    title: String,
    subtitle: Option<String>,
    badge: Option<(String, Tone)>,
    body: AccordionBody<S>,
}

impl<S> AccordionItem<S> {
    /// Creates an accordion section identified by `id` with `title` and expandable `body`.
    pub fn new(id: impl Into<String>, title: impl Into<String>, body: El<S>) -> AccordionItem<S> {
        AccordionItem {
            id: id.into(),
            title: title.into(),
            subtitle: None,
            badge: None,
            body: AccordionBody::El(Box::new(body)),
        }
    }

    /// Creates an accordion section whose expandable body is a themed text paragraph.
    pub fn text(
        id: impl Into<String>,
        title: impl Into<String>,
        body: impl Into<String>,
    ) -> AccordionItem<S> {
        AccordionItem {
            id: id.into(),
            title: title.into(),
            subtitle: None,
            badge: None,
            body: AccordionBody::Text(body.into()),
        }
    }

    /// Adds a subtle secondary subtitle to the header.
    pub fn subtitle(mut self, words: impl Into<String>) -> Self {
        self.subtitle = Some(words.into());
        self
    }

    /// Adds a trailing badge to the header.
    pub fn badge(mut self, words: impl Into<String>, tone: Tone) -> Self {
        self.badge = Some((words.into(), tone));
        self
    }
}

/// A stacked group of collapsible sections with hairline dividers and arrow-key header navigation.
pub struct Accordion<S> {
    key: Key,
    items: Vec<AccordionItem<S>>,
    open: Vec<String>,
    on_toggle: Option<Handler<S, String>>,
}

impl<S: 'static> Accordion<S> {
    /// Creates an accordion with `key` and currently open section ids.
    pub fn new(
        key: impl Into<Key>,
        open: impl IntoIterator<Item = impl Into<String>>,
    ) -> Accordion<S> {
        Accordion {
            key: key.into(),
            items: Vec::new(),
            open: open.into_iter().map(Into::into).collect(),
            on_toggle: None,
        }
    }

    /// Appends one [`AccordionItem`].
    pub fn item(mut self, item: AccordionItem<S>) -> Self {
        self.items.push(item);
        self
    }

    /// Called with the toggled section's `id` whenever a header is activated.
    pub fn on_toggle(mut self, f: impl Fn(&mut S, &mut weft::Act, String) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }

    /// Builds the accordion element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let ids: Vec<String> = self
            .items
            .iter()
            .map(|it| format!("{}:{}:header", self.key, it.id))
            .collect();
        let count = self.items.len();

        let mut stack = card_frame(t, CardStyle::Panel, col())
            .key(self.key.clone())
            .w_full()
            .clip();

        for (idx, item) in self.items.into_iter().enumerate() {
            if idx > 0 {
                stack = stack.child(Divider::horizontal().build(cx));
            }
            let is_open = self.open.iter().any(|o| o == &item.id);
            let item_id = item.id.clone();
            let cb = self.on_toggle.clone();
            let nav_ids = ids.clone();

            let body_el = match item.body {
                AccordionBody::El(e) => *e,
                AccordionBody::Text(words) => {
                    text(words).font_size(t.text.sm.size).color(c.text_muted)
                }
            };
            let mut sec =
                Collapsible::new(format!("{}:{}", self.key, item.id), item.title, is_open)
                    .borderless()
                    .body(body_el);
            if let Some(sub) = item.subtitle {
                sec = sec.subtitle(sub);
            }
            if let Some((w, tone)) = item.badge {
                sec = sec.badge(w, tone);
            }
            if let Some(cb) = cb {
                sec = sec.on_toggle(move |s, a, _| cb(s, a, item_id.clone()));
            }
            let built = sec
                .on_header_key(move |_, a, k: &KeyEvent| {
                    if k.mods.ctrl || k.mods.alt || k.mods.cmd {
                        return false;
                    }
                    let target = match k.key.as_str() {
                        "ArrowDown" => Some((idx + 1) % count),
                        "ArrowUp" => Some((idx + count - 1) % count),
                        "Home" => Some(0),
                        "End" => Some(count.saturating_sub(1)),
                        _ => None,
                    };
                    if let Some(next_i) = target {
                        a.focus(nav_ids[next_i].clone());
                        true
                    } else {
                        false
                    }
                })
                .build(cx);
            stack = stack.child(built);
        }
        stack
    }
}

// ---- List & ListItem ----

/// One styled row inside a [`List`].
pub struct ListItem<S> {
    key: String,
    title: String,
    subtitle: Option<String>,
    leading: Option<Builtin>,
    badge: Option<(String, Tone)>,
    shortcut: Option<Vec<String>>,
    selected: bool,
    disabled: bool,
    chevron: bool,
    on_press: Option<Action<S>>,
}

impl<S: 'static> ListItem<S> {
    /// Creates a list item with unique `key` and primary `title`.
    pub fn new(key: impl Into<String>, title: impl Into<String>) -> ListItem<S> {
        ListItem {
            key: key.into(),
            title: title.into(),
            subtitle: None,
            leading: None,
            badge: None,
            shortcut: None,
            selected: false,
            disabled: false,
            chevron: false,
            on_press: None,
        }
    }

    /// Sets secondary muted subtitle text.
    pub fn subtitle(mut self, words: impl Into<String>) -> Self {
        self.subtitle = Some(words.into());
        self
    }

    /// Sets a leading vector icon.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.leading = Some(glyph);
        self
    }

    /// Adds a trailing semantic badge.
    pub fn badge(mut self, words: impl Into<String>, tone: Tone) -> Self {
        self.badge = Some((words.into(), tone));
        self
    }

    /// Adds a trailing keyboard shortcut hint.
    pub fn shortcut(mut self, keys: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.shortcut = Some(keys.into_iter().map(Into::into).collect());
        self
    }

    /// Marks this row as selected.
    pub fn selected(mut self, on: bool) -> Self {
        self.selected = on;
        self
    }

    /// Shows a subtle trailing chevron (for drill-down rows).
    pub fn chevron(mut self) -> Self {
        self.chevron = true;
        self
    }

    /// Disables user interaction on this row.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// Handler invoked when the row is activated.
    pub fn on_press(mut self, f: impl Fn(&mut S, &mut weft::Act) + 'static) -> Self {
        self.on_press = Some(Rc::new(f));
        self
    }
}

/// A clean styled interactive list with hairline dividers, selection state, and keyboard navigation.
pub struct List<S> {
    key: Key,
    label: String,
    items: Vec<ListItem<S>>,
    divided: bool,
}

impl<S: 'static> List<S> {
    /// Creates a list container with `key` and accessible `label`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> List<S> {
        List {
            key: key.into(),
            label: label.into(),
            items: Vec::new(),
            divided: true,
        }
    }

    /// Appends one [`ListItem`].
    pub fn item(mut self, item: ListItem<S>) -> Self {
        self.items.push(item);
        self
    }

    /// Toggles 1 px hairline dividers between rows (on by default).
    pub fn divided(mut self, on: bool) -> Self {
        self.divided = on;
        self
    }

    /// Builds the list element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let keys: Rc<[String]> = self
            .items
            .iter()
            .map(|it| format!("{}:{}", self.key, it.key))
            .collect();
        let choices: Rc<[Choice]> = self
            .items
            .iter()
            .map(|it| Choice::new("").disabled(it.disabled))
            .collect();
        let any_shortcut = self.items.iter().any(|it| it.shortcut.is_some());
        let any_chevron = self.items.iter().any(|it| it.chevron);

        let mut container = card_frame(t, CardStyle::Panel, col())
            .key(self.key.clone())
            .role(Role::List)
            .label(self.label)
            .w_full()
            .hover_group()
            .clip();

        for (idx, item) in self.items.into_iter().enumerate() {
            if self.divided && idx > 0 {
                container = container.child(Divider::horizontal().build(cx));
            }
            let row_key = keys[idx].clone();
            let (keys, choices) = (Rc::clone(&keys), Rc::clone(&choices));

            let mut text_col = col().grow(1.0).gap(2.0).child(
                text(item.title.clone())
                    .font_size(t.text.sm.size)
                    .weight(row_weight(t, item.selected))
                    .color(row_ink(t, item.selected)),
            );
            if let Some(sub) = item.subtitle {
                text_col = text_col.child(text(sub).font_size(t.text.xs.size).color(c.text_muted));
            }

            let mut line = row()
                .key(row_key)
                .role(Role::ListItem)
                .label(item.title)
                .selected(item.selected)
                .w_full()
                .align(Align::Center)
                .gap(t.spacing.s3)
                .pad_xy(t.spacing.s3, t.spacing.s2 + 2.0)
                .row_light(t, item.selected)
                .pressed_fill(held(t))
                .animate(quick(t))
                // A row that comes slips in, one that goes fades, and the rows after it glide.
                .enter(reveal_slip(-4.0))
                .exit(collapse_exit(t));

            if let Some(g) = item.leading {
                line = line.child(
                    icon(g)
                        .size(16.0)
                        .color(if item.selected {
                            c.text_strong
                        } else {
                            c.text_muted
                        })
                        .el(),
                );
            }
            line = line.child(text_col);
            if let Some((w, tone)) = item.badge {
                line = line.child(Tag::new(w).tone(tone).build(cx));
            }
            if any_shortcut {
                let mut sc_slot = row()
                    .w(44.0)
                    .shrink(0.0)
                    .justify(weft::Justify::End)
                    .align(Align::Center);
                if let Some(sc) = item.shortcut {
                    let variant = if item.selected {
                        KbdVariant::Boxed
                    } else {
                        KbdVariant::Subtle
                    };
                    sc_slot = sc_slot.child(Kbd::new(sc).variant(variant).build(cx));
                }
                line = line.child(sc_slot);
            }
            if any_chevron {
                let mut chev_slot = row().w(14.0).shrink(0.0).center();
                if item.chevron {
                    chev_slot = chev_slot.child(
                        icon(Builtin::ChevronRight)
                            .size(14.0)
                            .color(c.text_muted)
                            .el(),
                    );
                }
                line = line.child(chev_slot);
            }
            if let Some(cb) = item.on_press
                && !item.disabled
            {
                line = line.on_press_with(move |s, a| cb(s, a));
            }
            line = line.on_key_with(move |_, a, k: &KeyEvent| {
                let to = key_move(k, Axis::Vertical, false)
                    .and_then(|mv| reach(&choices, Some(idx), mv));
                if let Some(to) = to {
                    a.focus(keys[to].clone());
                }
                to.is_some()
            });
            container = container.child(pressable(t, line, item.disabled));
        }
        // The card follows as rows come and go, so what is under it does not jump.
        eased_height(container)
    }
}

// ---- RollingText ----

/// Animation style for [`RollingText`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RollStyle {
    /// Smooth eased odometer wheels for each numeric digit (default).
    #[default]
    Odometer,
    /// Snappy spring physics on each numeric wheel.
    Spring,
    /// Departure-board mechanical split-flap tiles with center crease line.
    SplitFlap,
    /// Whole-word or phrase vertical roll-swap whenever the string value changes.
    WordSwap,
    /// Staggered per-character vertical slip for arbitrary alphanumeric words.
    PerChar,
    /// Only the figures that change move: each comes into place out of a blur as the old one
    /// leaves. What [`RollingText::number`] uses.
    Soft,
}

/// Direction a [`RollingText`] rolls when entering or stepping.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RollDirection {
    /// The way the number went ([`RollingText::since`]). Without it a wheel goes the shorter way
    /// round, and words roll upwards.
    #[default]
    Auto,
    /// Rolls upward from below.
    Up,
    /// Rolls downward from above.
    Down,
}

/// Smooth odometer / rolling text widget: each digit rolls on its own wheel to its new figure
/// whenever the value changes, slowing onto it with no overshoot. Also supports spring wheels,
/// split-flap departure tiles, whole-word roll swaps, staggered per-character rolls, and figures
/// that change out of a blur ([`RollStyle`]).
pub struct RollingText {
    key: Key,
    value: String,
    number: Option<(f64, usize)>,
    previous: Option<f64>,
    prefix: String,
    suffix: String,
    size: TypeSize,
    font_size: Option<f32>,
    bold: bool,
    tone: Option<Tone>,
    color: Option<Color>,
    style: RollStyle,
    direction: RollDirection,
    duration: Option<f32>,
}

impl RollingText {
    /// Creates a rolling text / odometer display for `value`.
    pub fn new(key: impl Into<Key>, value: impl Into<String>) -> RollingText {
        RollingText {
            key: key.into(),
            value: value.into(),
            number: None,
            previous: None,
            prefix: String::new(),
            suffix: String::new(),
            size: TypeSize::Lg,
            font_size: None,
            bold: false,
            tone: None,
            color: None,
            style: RollStyle::Odometer,
            direction: RollDirection::Auto,
            duration: None,
        }
    }

    /// The number `value`, written as the person's number format does, in [`RollStyle::Soft`].
    pub fn number(key: impl Into<Key>, value: f64) -> RollingText {
        let mut out = RollingText::new(key, "").style(RollStyle::Soft).bold();
        out.number = Some((value, 0));
        out
    }

    /// Figures after the decimal point of a [`RollingText::number`] (default `0`, at most `6`).
    pub fn decimals(mut self, n: usize) -> Self {
        if let Some(number) = &mut self.number {
            number.1 = n.min(6);
        }
        self
    }

    /// The number it was before a [`RollingText::number`]: a fall rolls the figures downwards.
    pub fn since(mut self, previous: f64) -> Self {
        self.previous = Some(previous);
        self
    }

    /// Written before the value (`$`).
    pub fn prefix(mut self, words: impl Into<String>) -> Self {
        self.prefix = words.into();
        self
    }

    /// Written after it (`%`).
    pub fn suffix(mut self, words: impl Into<String>) -> Self {
        self.suffix = words.into();
        self
    }

    /// The text size (default [`TypeSize::Lg`]).
    pub fn size(mut self, size: TypeSize) -> Self {
        self.size = size;
        self
    }

    /// Sets the rolling animation style ([`RollStyle::Odometer`] by default).
    pub fn style(mut self, style: RollStyle) -> Self {
        self.style = style;
        self
    }

    /// Sets the vertical roll direction ([`RollDirection::Auto`] by default).
    pub fn direction(mut self, direction: RollDirection) -> Self {
        self.direction = direction;
        self
    }

    /// Sets the animation duration in seconds for eased styles (default `0.42`).
    pub fn duration(mut self, seconds: f32) -> Self {
        if seconds.is_finite() {
            self.duration = Some(seconds.clamp(0.08, 2.0));
        }
        self
    }

    /// Sets the font size in logical px.
    pub fn font_size(mut self, px: f32) -> Self {
        self.font_size = Some(px.max(10.0));
        self
    }

    /// Renders digits in semibold weight.
    pub fn bold(mut self) -> Self {
        self.bold = true;
        self
    }

    /// Draws the text in `color`, over any tone: a series' colour in a chart's legend.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Tints the text with a semantic tone.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// Builds the rolling text element.
    pub fn build<S>(mut self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        if let Some((value, decimals)) = self.number {
            self.value = written(cx, value, decimals);
        }
        if !(self.prefix.is_empty() && self.suffix.is_empty()) {
            self.value = format!("{}{}{}", self.prefix, self.value, self.suffix);
        }
        let sz = self.font_size.unwrap_or(self.size.of(t).size);
        let cell = (sz * 1.3).round();
        let weight = if self.bold {
            t.text.weight.semibold
        } else {
            t.text.weight.medium
        };
        let color = self.color.unwrap_or_else(|| {
            self.tone
                .map_or(t.colors.text_strong, |tone| tone_ink(t, tone))
        });
        // The row's label carries the value; the wheels and the other glyphs are only its
        // picture.
        let glyph = |s: String| {
            text(s)
                .font_size(sz)
                .weight(weight)
                .color(color)
                .tabular_nums()
                .a11y_hidden(true)
        };

        // Figures run left to right in any window.
        let mut out = row()
            .key(self.key.clone())
            .role(Role::Text)
            .label(self.value.clone())
            .dir(Direction::Ltr)
            .align(Align::Center)
            .shrink(0.0);
        let sign = match self.direction {
            RollDirection::Down => -1.0,
            RollDirection::Auto | RollDirection::Up => 1.0,
        };
        let dur = self.duration.unwrap_or(0.42);
        let was = self.previous.zip(self.number.map(|n| n.0));
        let way = match (self.direction, was) {
            (RollDirection::Up, _) => RoundWay::Up,
            (RollDirection::Down, _) => RoundWay::Down,
            (RollDirection::Auto, Some((was, now))) if now > was => RoundWay::Up,
            (RollDirection::Auto, Some((was, now))) if now < was => RoundWay::Down,
            (RollDirection::Auto, _) => RoundWay::Nearest,
        };
        match self.style {
            RollStyle::Soft => {
                let face = Face {
                    size: sz,
                    weight,
                    color,
                    falling: self.direction == RollDirection::Down
                        || was.is_some_and(|(was, now)| now < was),
                    still: was.is_some_and(|(was, now)| now == was),
                };
                out.child(rolling(
                    cx,
                    &format!("{}:figures", self.key),
                    &self.value,
                    face,
                ))
            }
            RollStyle::WordSwap => {
                let enter = weft::motion::Transition::fade(Motion::ease(dur * 0.85))
                    .offset(0.0, cell * 0.55 * sign);
                out.h(cell).clip().child(
                    el().key(format!("{}:word:{}", self.key, self.value))
                        .h(cell)
                        .center()
                        .enter(enter)
                        .child(glyph(self.value)),
                )
            }
            RollStyle::PerChar => {
                for (i, ch) in self.value.chars().enumerate() {
                    let delay = i as f32 * 0.025;
                    let enter =
                        weft::motion::Transition::fade(Motion::ease(dur * 0.8).delay(delay))
                            .offset(0.0, cell * 0.6 * sign);
                    out = out.child(
                        el().h(cell).clip().child(
                            el().key(format!("{}:ch:{i}:{ch}", self.key))
                                .h(cell)
                                .center()
                                .enter(enter)
                                .child(glyph(ch.to_string())),
                        ),
                    );
                }
                out
            }
            RollStyle::SplitFlap => {
                let flap_w = (sz * 0.82).max(18.0).round();
                let flap_h = (cell * 1.15).round();
                let c = &t.colors;
                let tile_bg = if t.scheme.is_dark() {
                    c.overlay
                } else {
                    c.sunken
                };
                out = out.gap(3.0);
                let mut place = graphemes(&self.value).filter_map(figure).count();
                for (i, ch) in graphemes(&self.value).enumerate() {
                    let inner = match figure(ch) {
                        Some(d) => {
                            place -= 1;
                            digit_wheel(
                                format!("{}:p{place}", self.key),
                                d as f32,
                                flap_h,
                                Some((crate::look::snappy(t).delay(place as f32 * 0.03), way)),
                                &|d| glyph(d.to_string()),
                            )
                        }
                        None => el()
                            .key(format!("{}:f:{i}:{ch}", self.key))
                            .h(flap_h)
                            .center()
                            .child(glyph(ch.to_owned())),
                    };
                    let tile = el()
                        .size(flap_w, flap_h)
                        .radius(t.radii.small)
                        .fill(tile_bg)
                        .border(1.0, c.line_strong)
                        .clip()
                        .center()
                        .child(inner)
                        .child(
                            el().absolute()
                                .left(0.0)
                                .right(0.0)
                                .top((flap_h * 0.5).floor())
                                .h(1.0)
                                .fill(c.line_strong.with_alpha(0.55))
                                .a11y_hidden(true),
                        );
                    out = out.child(tile);
                }
                out
            }
            RollStyle::Odometer | RollStyle::Spring => {
                let mut place = graphemes(&self.value).filter_map(figure).count();
                for ch in graphemes(&self.value) {
                    out = out.child(match figure(ch) {
                        Some(d) => {
                            place -= 1;
                            let m = if self.style == RollStyle::Spring {
                                crate::look::snappy(t).delay(place as f32 * 0.03)
                            } else {
                                // It slows onto its figure: no overshoot on a value.
                                Motion::ease(dur).delay(place as f32 * 0.035)
                            };
                            digit_wheel(
                                format!("{}:p{place}", self.key),
                                d as f32,
                                cell,
                                Some((m, way)),
                                &|d| glyph(d.to_string()),
                            )
                        }
                        None => el().h(cell).center().child(glyph(ch.to_owned())),
                    });
                }
                out
            }
        }
    }
}

/// The figure a letter is, when it is one of `0` to `9`.
fn figure(letter: &str) -> Option<u32> {
    letter.parse::<char>().ok()?.to_digit(10)
}

/// One wheel of the figures `0` to `9`, and `0` again after them for a wheel that rolls over,
/// in a slot `cell` px tall that shows the one at `at` (`0.0..=10.0`; a fraction is part way to
/// the next). [`RollingText`] eases it to a figure on `motion`, which says which way round too
/// (from 9 to 0 is one step up); a counter sets it each frame.
/// The slot is keyed `<key>:slot`, so a wheel that moves among its neighbours (a sign or a
/// prefix that comes before it) is the same wheel and rolls.
pub(crate) fn digit_wheel<S>(
    key: String,
    at: f32,
    cell: f32,
    motion: Option<(Motion, RoundWay)>,
    glyph: &dyn Fn(u32) -> El<S>,
) -> El<S> {
    let slot = format!("{key}:slot");
    let mut strip = col().key(key).translate(0.0, -at * cell);
    if let Some((m, way)) = motion {
        strip = strip.animate(m).translate_round(10.0 * cell, way);
    }
    for d in 0..=10 {
        strip = strip.child(el().h(cell).center().child(glyph(d % 10)));
    }
    // The figures fade out at the edges of the slot as they roll past them: the slot is a layer
    // of its own (an opacity a hair under one makes it) and its edges are worn away.
    let edge = |top: bool| {
        let e = el()
            .absolute()
            .left(0.0)
            .right(0.0)
            .h((cell * 0.16).round())
            .blend(BlendMode::DestinationOut);
        let (from, to) = if top {
            (Color::WHITE, Color::TRANSPARENT)
        } else {
            (Color::TRANSPARENT, Color::WHITE)
        };
        let e = e.linear_gradient(180.0, [(0.0, from), (1.0, to)]);
        if top { e.top(0.0) } else { e.bottom(0.0) }
    };
    el().key(slot)
        .h(cell)
        .clip()
        .opacity(0.999)
        .child(strip)
        .child(edge(true))
        .child(edge(false))
}
