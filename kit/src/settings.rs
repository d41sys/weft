//! Penta-inspired settings primitives: [`SettingsCard`], [`SettingsRow`], [`SwatchPicker`],
//! and [`Swatch`], and the page they make up, [`SettingsBlocks`]:
//! sections of rows, a danger zone and a save bar.
//!
//! Modelled after clean flat bordered preference surfaces: hairline-divided rows with left
//! label/hint metadata and right-aligned controls, and circular accent swatches with concentric
//! active rings.

use std::rc::Rc;

use weft::{Act, Align, Color, Cx, El, Key, KeyEvent, Role, col, el, row, text};

use crate::breakpoint::{Breakpoint, Layout, is_narrow, row_or_wrap};
use crate::card::{CardStyle, card_frame};
use crate::choice::{Axis, Choice, Tone, key_move, reach};
use crate::divider::Divider;
use crate::look::{Handler, Press, Pressing, pressable, tone_ink};
use crate::save_bar::ContextualSaveBar;

/// One row inside a [`SettingsCard`]: a label + optional hint on the left and a control on the
/// right (or stacked below via [`SettingsRow::stacked`]).
pub struct SettingsRow<S> {
    label: String,
    hint: Option<String>,
    control: El<S>,
    stacked: bool,
    danger: bool,
}

impl<S: 'static> SettingsRow<S> {
    /// Creates a horizontal settings row with `label` and a right-aligned `control`.
    pub fn new(label: impl Into<String>, control: El<S>) -> SettingsRow<S> {
        SettingsRow {
            label: label.into(),
            hint: None,
            control,
            stacked: false,
            danger: false,
        }
    }

    /// Adds secondary helper copy under the row label.
    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    /// Stacks the control full-width underneath the label and hint instead of to the right.
    pub fn stacked(mut self) -> Self {
        self.stacked = true;
        self
    }

    /// Labels the row in the danger ink: an action that cannot be undone (delete the account).
    pub fn danger(mut self, on: bool) -> Self {
        self.danger = on;
        self
    }

    fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let label = if self.danger {
            tone_ink(t, Tone::Danger)
        } else {
            c.text_strong
        };
        let mut meta = col().grow(1.0).min_w(0.0).gap(2.0).child(
            text(self.label)
                .font_size(t.text.sm.size)
                .weight(t.text.weight.medium)
                .color(label),
        );
        if let Some(hint) = self.hint {
            meta = meta.child(text(hint).font_size(t.text.xs.size).color(c.text_muted));
        }

        if self.stacked {
            col()
                .w_full()
                .pad_xy(t.spacing.s4, t.spacing.s3)
                .gap(t.spacing.s2)
                .child(meta)
                .child(self.control)
        } else {
            row()
                .w_full()
                .min_h(52.0)
                .pad_xy(t.spacing.s4, t.spacing.s3)
                .gap(t.spacing.s4)
                .align(Align::Center)
                .child(meta)
                .child(self.control)
        }
    }
}

/// A flat bordered settings group card with hairline-divided [`SettingsRow`] items and an optional
/// tinted footer bar.
pub struct SettingsCard<S> {
    key: Option<Key>,
    title: Option<String>,
    description: Option<String>,
    rows: Vec<SettingsRow<S>>,
    footer: Option<El<S>>,
    danger: bool,
    aside: bool,
    width_hint: Option<f32>,
}

impl<S: 'static> Default for SettingsCard<S> {
    fn default() -> Self {
        Self::new()
    }
}

impl<S: 'static> SettingsCard<S> {
    /// Creates an empty settings card.
    pub fn new() -> SettingsCard<S> {
        SettingsCard {
            key: None,
            title: None,
            description: None,
            rows: Vec::new(),
            footer: None,
            danger: false,
            aside: false,
            width_hint: None,
        }
    }

    /// Sets the element key on the outer card.
    pub fn key(mut self, key: impl Into<Key>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Sets an optional section heading rendered above the card.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Sets optional helper copy under the section heading.
    pub fn description(mut self, desc: impl Into<String>) -> Self {
        self.description = Some(desc.into());
        self
    }

    /// Appends one [`SettingsRow`].
    pub fn row(mut self, row: SettingsRow<S>) -> Self {
        self.rows.push(row);
        self
    }

    /// Appends a subtle tinted footer strip at the bottom of the card.
    pub fn footer(mut self, footer: El<S>) -> Self {
        self.footer = Some(footer);
        self
    }

    /// A danger zone: the frame and the heading take the danger tone. Its rows are the actions
    /// that cannot be undone, each with a danger [`Button`](crate::Button).
    pub fn danger(mut self, on: bool) -> Self {
        self.danger = on;
        self
    }

    /// Puts the heading and its description beside the card, on the start side, when there is
    /// room (wider than [`Breakpoint::S`]); above it otherwise.
    pub fn aside(mut self, on: bool) -> Self {
        self.aside = on;
        self
    }

    /// The width the card is laid out in, px, for [`SettingsCard::aside`] (the window's by
    /// default).
    pub fn width_hint(mut self, px: f32) -> Self {
        self.width_hint = Some(px);
        self
    }

    /// Builds the settings card (plus optional heading/description above it).
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let style = if self.danger {
            CardStyle::Tone(Tone::Danger)
        } else {
            CardStyle::Raised
        };
        let mut card = card_frame(t, style, col().w_full().clip());
        if let Some(k) = self.key {
            card = card.key(k);
        }
        for (i, item) in self.rows.into_iter().enumerate() {
            if i > 0 {
                card = card.child(Divider::horizontal().build(cx));
            }
            card = card.child(item.build(cx));
        }
        if let Some(footer) = self.footer {
            card = card.child(Divider::horizontal().build(cx)).child(
                row()
                    .w_full()
                    .min_h(42.0)
                    .pad_xy(t.spacing.s4, t.spacing.s2)
                    .align(Align::Center)
                    .fill(c.sunken.with_alpha(0.5))
                    .child(footer),
            );
        }

        if self.title.is_none() && self.description.is_none() {
            return card;
        }
        let mut head = col().gap(2.0);
        if let Some(title) = self.title {
            head = head.child(
                text(title)
                    .role(Role::Heading)
                    .font_size(t.text.md.size)
                    .weight(t.text.weight.semibold)
                    .color(if self.danger {
                        tone_ink(t, Tone::Danger)
                    } else {
                        c.text_strong
                    }),
            );
        }
        if let Some(desc) = self.description {
            head = head.child(text(desc).font_size(t.text.xs.size).color(c.text_muted));
        }
        let beside = self.aside && !Layout::of_hint(cx, self.width_hint).at_most(Breakpoint::S);
        if beside {
            row()
                .w_full()
                .gap(t.spacing.s6)
                .child(head.w(240.0).pad_xy(0.0, t.spacing.s2))
                .child(card.grow(1.0).min_w(0.0))
        } else {
            col().w_full().gap(t.spacing.s2).child(head).child(card)
        }
    }
}

/// A settings page: sections of [`SettingsCard`]s, a danger zone
/// last, and a [`ContextualSaveBar`] under them that shows while there are unsaved changes.
/// Given a height, the sections scroll and the save bar stays in view below them.
pub struct SettingsBlocks<S> {
    key: Key,
    sections: Vec<SettingsCard<S>>,
    danger: Option<SettingsCard<S>>,
    save: Option<ContextualSaveBar<S>>,
    aside: bool,
    height: Option<f32>,
}

impl<S: 'static> SettingsBlocks<S> {
    /// An empty settings page keyed `key`; its sections scroll in `{key}:sections`.
    pub fn new(key: impl Into<Key>) -> SettingsBlocks<S> {
        SettingsBlocks {
            key: key.into(),
            sections: Vec::new(),
            danger: None,
            save: None,
            aside: false,
            height: None,
        }
    }

    /// Appends a section.
    pub fn section(mut self, card: SettingsCard<S>) -> Self {
        self.sections.push(card);
        self
    }

    /// The danger zone, shown after the sections (it is made a danger card).
    pub fn danger_zone(mut self, card: SettingsCard<S>) -> Self {
        self.danger = Some(card.danger(true));
        self
    }

    /// The save bar under the sections.
    pub fn save_bar(mut self, bar: ContextualSaveBar<S>) -> Self {
        self.save = Some(bar);
        self
    }

    /// Puts every section's heading beside it when there is room ([`SettingsCard::aside`]).
    pub fn aside(mut self, on: bool) -> Self {
        self.aside = on;
        self
    }

    /// The height of the page, px: the sections scroll inside it.
    pub fn height(mut self, px: f32) -> Self {
        self.height = Some(px.max(0.0));
        self
    }

    /// Builds the settings page.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let key = self.key.as_str().to_string();
        let aside = self.aside;
        let mut sections = col()
            .key(format!("{key}:sections"))
            .w_full()
            .gap(t.spacing.s6);
        for card in self.sections.into_iter().chain(self.danger) {
            let beside = aside || card.aside;
            sections = sections.child(card.aside(beside).build(cx));
        }
        let mut page = col()
            .key(self.key)
            .role(Role::Group)
            .w_full()
            .gap(t.spacing.s4);
        if let Some(h) = self.height {
            page = page.h(h);
            sections = sections.grow(1.0).min_h(0.0).scroll_y();
        }
        page = page.child(sections);
        if let Some(bar) = self.save {
            page = page.child(bar.build(cx));
        }
        page
    }
}

/// One circular color option inside a [`SwatchPicker`].
#[derive(Clone, Debug, PartialEq)]
pub struct Swatch {
    /// Stable identifier passed to `on_select`.
    pub id: String,
    /// Accessible label (e.g. `"Tern Cyan"`).
    pub label: String,
    /// Fill color rendered inside the circle.
    pub color: Color,
    /// Where the fill runs to, for a swatch that stands for a gradient.
    pub to: Option<Color>,
}

impl Swatch {
    /// Creates a swatch option.
    pub fn new(id: impl Into<String>, label: impl Into<String>, color: Color) -> Swatch {
        Swatch {
            id: id.into(),
            label: label.into(),
            color,
            to: None,
        }
    }

    /// Fills the circle with a gradient from its color to `to`.
    pub fn to(mut self, to: Color) -> Swatch {
        self.to = Some(to);
        self
    }
}

/// A horizontal row of circular accent swatches with a crisp concentric active ring and tactile
/// press scale (Penta's `.pro-swatch-row`).
pub struct SwatchPicker<S> {
    key: Key,
    label: String,
    swatches: Vec<Swatch>,
    selected: Option<String>,
    size: f32,
    on_select: Option<Handler<S, String>>,
}

impl<S: 'static> SwatchPicker<S> {
    /// Creates a swatch picker with `swatches` and the currently active `selected` id.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        swatches: impl IntoIterator<Item = Swatch>,
        selected: Option<impl Into<String>>,
    ) -> SwatchPicker<S> {
        SwatchPicker {
            key: key.into(),
            label: label.into(),
            swatches: swatches.into_iter().collect(),
            selected: selected.map(Into::into),
            size: 20.0,
            on_select: None,
        }
    }

    /// Sets the swatch diameter in logical px (default `20.0`).
    pub fn size(mut self, px: f32) -> Self {
        self.size = px.max(14.0);
        self
    }

    /// Called with the chosen swatch's `id`.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the swatch picker row.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let outer = self.size + 6.0;
        let key = self.key.as_str().to_string();
        let ids: Vec<String> = self.swatches.iter().map(|sw| sw.id.clone()).collect();
        let mut strip = row_or_wrap(is_narrow(cx))
            .key(self.key.clone())
            .role(Role::RadioGroup)
            .label(self.label)
            .align(Align::Center)
            .gap(t.spacing.s2);

        for sw in self.swatches {
            let active = self.selected.as_deref() == Some(sw.id.as_str());
            let mut btn = row()
                .key(format!("{key}:{}", sw.id))
                .role(Role::Radio)
                .label(sw.label)
                .checked(active)
                .size(outer, outer)
                .shrink(0.0)
                .center()
                .radius(t.radii.pill)
                .fill(if active { c.raised } else { Color::TRANSPARENT })
                .border(
                    if active { 1.5 } else { 1.0 },
                    if active {
                        c.text_strong
                    } else {
                        Color::TRANSPARENT
                    },
                )
                .hover_border(if active { c.text_strong } else { c.line_strong })
                .press(t, Press::Compact)
                .child(
                    el().size(self.size, self.size)
                        .radius(t.radii.pill)
                        .linear_gradient(
                            135.0,
                            [(0.0, sw.color), (1.0, sw.to.unwrap_or(sw.color))],
                        ),
                );
            if let Some(cb) = &self.on_select {
                let cb = Rc::clone(cb);
                let id = sw.id;
                btn = btn.on_press_with(move |s, a| cb(s, a, id.clone()));
            }
            strip = strip.child(pressable(t, btn, false));
        }

        if !ids.is_empty() {
            let choices: Vec<Choice> = ids.iter().map(|id| Choice::new(id.as_str())).collect();
            let from = ids
                .iter()
                .position(|id| cx.is_focused(&format!("{key}:{id}")))
                .or_else(|| {
                    self.selected
                        .as_deref()
                        .and_then(|sel| ids.iter().position(|id| id == sel))
                });
            let on_select = self.on_select;
            strip = strip.on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
                if ev.mods.shift {
                    return false;
                }
                let Some(mv) = key_move(ev, Axis::Both, a.rtl()) else {
                    return false;
                };
                let Some(to) = reach(&choices, from, mv) else {
                    return false;
                };
                let next_id = ids[to].clone();
                a.focus(format!("{key}:{next_id}"));
                if let Some(ref cb) = on_select {
                    cb(s, a, next_id);
                }
                true
            });
        }
        strip
    }
}
