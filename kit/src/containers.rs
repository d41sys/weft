//! Clean layout, display, and disclosure containers: [`Divider`], [`Grip`], [`Keybind`],
//! [`Collapsible`], [`Accordion`], [`List`], and [`RollingText`].

use std::rc::Rc;

use weft::{Align, Builtin, Cx, El, Key, KeyEvent, Role, col, el, icon, row, text};

use crate::badge::Badge;
use crate::choice::Tone;
use crate::look::{
    Action, Handler, disclosure_body, disclosure_chevron, held, hover, panel_surface, pressable,
    quick, selected_fill, snappy, tone_ink,
};

// ---- Divider ----

/// A 1 px hairline divider, horizontal (default) or vertical, with an optional subtle label.
pub struct Divider {
    vertical: bool,
    label: Option<String>,
}

impl Divider {
    /// Creates a horizontal hairline divider.
    pub fn horizontal() -> Divider {
        Divider {
            vertical: false,
            label: None,
        }
    }

    /// Creates a vertical hairline divider.
    pub fn vertical() -> Divider {
        Divider {
            vertical: true,
            label: None,
        }
    }

    /// Adds a subtle centered text label along a horizontal divider.
    pub fn label(mut self, words: impl Into<String>) -> Self {
        self.label = Some(words.into());
        self
    }

    /// Builds the divider element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let line_color = t.colors.line;
        if self.vertical {
            return el()
                .w(1.0)
                .h_full()
                .min_h(16.0)
                .shrink(0.0)
                .fill(line_color);
        }
        match self.label {
            Some(words) => row()
                .w_full()
                .align(Align::Center)
                .gap(t.spacing.s3)
                .child(el().h(1.0).grow(1.0).fill(line_color))
                .child(
                    text(words)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.medium)
                        .color(t.colors.text_muted),
                )
                .child(el().h(1.0).grow(1.0).fill(line_color)),
            None => el().w_full().h(1.0).shrink(0.0).fill(line_color),
        }
    }
}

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

// ---- Keybind ----

/// Visual appearance of a [`Keybind`] hint.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KeybindVariant {
    /// Individual raised keycap pills with a subtle border (default).
    #[default]
    Boxed,
    /// Quiet tinted keycap pills with no border.
    Subtle,
    /// Compact monospace text with no keycap chrome.
    Inline,
}

/// Clean keyboard shortcut hint rendered as keycaps or inline text.
pub struct Keybind {
    keys: Vec<String>,
    variant: KeybindVariant,
    label: Option<String>,
}

impl Keybind {
    /// Creates a keybind display from keycap strings (e.g. `["⌘", "K"]`).
    pub fn new(keys: impl IntoIterator<Item = impl Into<String>>) -> Keybind {
        Keybind {
            keys: keys.into_iter().map(Into::into).collect(),
            variant: KeybindVariant::Boxed,
            label: None,
        }
    }

    /// Sets the visual variant (`Boxed`, `Subtle`, or `Inline`).
    pub fn variant(mut self, variant: KeybindVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Sets the spoken label for assistive tools.
    pub fn label(mut self, words: impl Into<String>) -> Self {
        self.label = Some(words.into());
        self
    }

    /// Builds the keybind element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let a11y = self.label.unwrap_or_else(|| self.keys.join(" "));
        if self.variant == KeybindVariant::Inline {
            return text(self.keys.join(" "))
                .role(Role::Group)
                .label(a11y)
                .font_size(t.text.xs.size)
                .weight(t.text.weight.medium)
                .color(c.text_muted);
        }
        let mut out = row()
            .role(Role::Group)
            .label(a11y)
            .shrink(0.0)
            .align(Align::Center)
            .gap(3.0);
        for k in self.keys {
            let mut cap = row()
                .min_w(20.0)
                .h(20.0)
                .pad_xy(5.0, 0.0)
                .radius(t.radii.small)
                .center()
                .child(
                    text(k)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.medium)
                        .color(if self.variant == KeybindVariant::Boxed {
                            c.text_body
                        } else {
                            c.text_muted
                        }),
                );
            cap = match self.variant {
                KeybindVariant::Boxed => cap.fill(c.raised).border(1.0, c.line_strong),
                KeybindVariant::Subtle => cap.fill(c.sunken),
                KeybindVariant::Inline => cap,
            };
            out = out.child(cap);
        }
        out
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
        let c = &t.colors;
        let next = !self.open;
        let mut title_col = col().grow(1.0).gap(2.0).child(
            text(self.title.clone())
                .font_size(t.text.sm.size)
                .weight(t.text.weight.semibold)
                .color(c.text_strong),
        );
        if let Some(sub) = self.subtitle {
            title_col = title_col.child(text(sub).font_size(t.text.xs.size).color(c.text_muted));
        }

        let body_key = format!("{}:body", self.key);
        let mut header = row()
            .key(format!("{}:header", self.key))
            .role(Role::Button)
            .pressed_scale(crate::look::PRESS_SCALE)
            .label(self.title)
            .expanded(self.open)
            .w_full()
            .align(Align::Center)
            .gap(t.spacing.s2)
            .pad_xy(t.spacing.s3, t.spacing.s2 + 2.0)
            .hover_fill(hover(t))
            .pressed_fill(held(t))
            .animate(quick(t))
            .child(
                disclosure_chevron(self.open, 14.0, c.text_muted)
                    .key(format!("{}:chevron", self.key)),
            )
            .child(title_col);

        if self.open && self.body.is_some() {
            header = header.controls(body_key);
        }

        if let Some((words, tone)) = self.badge {
            header = header.child(Badge::new(words).tone(tone).build(cx));
        }

        if let Some(cb) = self.on_toggle
            && !self.disabled
        {
            header = header.on_press_with(move |s, a| cb(s, a, next));
        }
        if let Some(kh) = self.on_header_key {
            header = header.on_key_with(move |s, a, k| kh(s, a, k));
        }
        let header = pressable(t, header, self.disabled);

        let key_str = self.key.as_str().to_string();
        let mut root = col().key(self.key).w_full();
        if self.bordered {
            root = panel_surface(t, root).clip();
        }
        root = root.child(header);
        let has_body = self.open && self.body.is_some();
        let body_el = match self.body {
            Some(body) if self.open => col()
                .w_full()
                .child(el().w_full().h(1.0).fill(c.line))
                .child(col().w_full().pad(t.spacing.s3).child(body)),
            _ => col().w_full(),
        };
        root.child(disclosure_body(key_str, has_body, t, body_el))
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

        let mut stack = col()
            .key(self.key.clone())
            .w_full()
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.medium)
            .clip();

        for (idx, item) in self.items.into_iter().enumerate() {
            if idx > 0 {
                stack = stack.child(el().w_full().h(1.0).fill(c.line));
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
        let keys: Vec<String> = self
            .items
            .iter()
            .map(|it| format!("{}:{}", self.key, it.key))
            .collect();
        let count = self.items.len();
        let any_shortcut = self.items.iter().any(|it| it.shortcut.is_some());
        let any_chevron = self.items.iter().any(|it| it.chevron);

        let mut container = col()
            .key(self.key.clone())
            .role(Role::List)
            .label(self.label)
            .w_full()
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.medium)
            .clip();

        for (idx, item) in self.items.into_iter().enumerate() {
            if self.divided && idx > 0 {
                container = container.child(el().w_full().h(1.0).fill(c.line));
            }
            let row_key = keys[idx].clone();
            let nav_keys = keys.clone();

            let mut text_col = col().grow(1.0).gap(2.0).child(
                text(item.title.clone())
                    .font_size(t.text.sm.size)
                    .weight(if item.selected {
                        t.text.weight.semibold
                    } else {
                        t.text.weight.medium
                    })
                    .color(c.text_strong),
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
                .fill(if item.selected {
                    selected_fill(t)
                } else {
                    weft::Color::TRANSPARENT
                })
                .hover_fill(if item.selected {
                    crate::look::hover_selected(t)
                } else {
                    hover(t)
                })
                .pressed_fill(held(t))
                .animate(quick(t));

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
                line = line.child(Badge::new(w).tone(tone).build(cx));
            }
            if any_shortcut {
                let mut sc_slot = row()
                    .w(44.0)
                    .shrink(0.0)
                    .justify(weft::Justify::End)
                    .align(Align::Center);
                if let Some(sc) = item.shortcut {
                    let variant = if item.selected {
                        KeybindVariant::Boxed
                    } else {
                        KeybindVariant::Subtle
                    };
                    sc_slot = sc_slot.child(Keybind::new(sc).variant(variant).build(cx));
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
                let target = match k.key.as_str() {
                    "ArrowDown" => Some((idx + 1) % count),
                    "ArrowUp" => Some((idx + count - 1) % count),
                    "Home" => Some(0),
                    "End" => Some(count.saturating_sub(1)),
                    _ => None,
                };
                if let Some(ni) = target {
                    a.focus(nav_keys[ni].clone());
                    true
                } else {
                    false
                }
            });
            container = container.child(pressable(t, line, item.disabled));
        }
        container
    }
}

// ---- RollingText ----

/// Smooth odometer / rolling text widget: numeric digits roll vertically inside clipped slots
/// using Weft's snappy spring whenever the value changes.
pub struct RollingText {
    key: Key,
    value: String,
    font_size: Option<f32>,
    bold: bool,
    tone: Option<Tone>,
}

impl RollingText {
    /// Creates a rolling text / odometer display for `value`.
    pub fn new(key: impl Into<Key>, value: impl Into<String>) -> RollingText {
        RollingText {
            key: key.into(),
            value: value.into(),
            font_size: None,
            bold: false,
            tone: None,
        }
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

    /// Tints the text with a semantic tone.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// Builds the rolling text element.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let sz = self.font_size.unwrap_or(t.text.lg.size);
        let cell_h = (sz * 1.3).round();
        let weight = if self.bold {
            t.text.weight.semibold
        } else {
            t.text.weight.medium
        };
        let color = self
            .tone
            .map_or(t.colors.text_strong, |tone| tone_ink(t, tone));

        let mut out = row()
            .key(self.key.clone())
            .role(Role::Text)
            .label(self.value.clone())
            .align(Align::Center)
            .shrink(0.0);

        for (i, ch) in self.value.chars().enumerate() {
            if let Some(d) = ch.to_digit(10) {
                let mut strip = col()
                    .key(format!("{}:d{i}", self.key))
                    .translate(0.0, -(d as f32) * cell_h)
                    .animate(snappy(t));
                for digit in 0..10u32 {
                    strip = strip.child(
                        el().h(cell_h).center().child(
                            text(digit.to_string())
                                .font_size(sz)
                                .weight(weight)
                                .color(color),
                        ),
                    );
                }
                let slot = el().h(cell_h).min_w((sz * 0.62).ceil()).clip().child(strip);
                out = out.child(slot);
            } else {
                out = out.child(
                    el().h(cell_h).center().child(
                        text(ch.to_string())
                            .font_size(sz)
                            .weight(weight)
                            .color(color),
                    ),
                );
            }
        }
        out
    }
}
