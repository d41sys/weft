//! Selectable card-surface radio group ([`RadioCards`] and [`RadioCard`]) for plan and mode
//! pickers.

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, ColorExt, Cx, El, Key, KeyEvent, Role, Transition, col, el, icon,
    row, text,
};

use crate::breakpoint::is_under;
use crate::choice::{Axis, Choice, Tone, key_move, reach};
use crate::look::{
    Handler, Press, Pressing, held_surface, hover_surface, mark_border, pop_spring, pressable,
    quick, snappy,
};
use crate::tag::Tag;

/// One selectable option inside a [`RadioCards`] group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RadioCard {
    /// Primary heading label.
    pub title: String,
    /// Optional supporting description below the title.
    pub description: Option<String>,
    /// Optional leading vector icon.
    pub icon: Option<Builtin>,
    /// Optional trailing badge text and semantic tone.
    pub badge: Option<(String, Tone)>,
    /// Disables selection of this card when `true`.
    pub disabled: bool,
}

impl RadioCard {
    /// Creates a radio card with `title`.
    pub fn new(title: impl Into<String>) -> RadioCard {
        RadioCard {
            title: title.into(),
            description: None,
            icon: None,
            badge: None,
            disabled: false,
        }
    }

    /// Adds a supporting description line.
    pub fn description(mut self, text: impl Into<String>) -> Self {
        self.description = Some(text.into());
        self
    }

    /// Sets a leading vector icon.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.icon = Some(glyph);
        self
    }

    /// Sets a trailing pill badge.
    pub fn badge(mut self, label: impl Into<String>, tone: Tone) -> Self {
        self.badge = Some((label.into(), tone));
        self
    }

    /// Disables this card when `true`.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
}

/// A bordered card-surface radio group with roving arrow keyboard navigation, spring pop-in
/// selection indicator, and horizontal or vertical layout.
pub struct RadioCards<S> {
    key: Key,
    label: String,
    cards: Vec<RadioCard>,
    selected: Option<usize>,
    horizontal: bool,
    disabled: bool,
    on_select: Option<Handler<S, usize>>,
}

impl<S: 'static> RadioCards<S> {
    /// Creates a radio card group from `cards`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        cards: impl IntoIterator<Item = RadioCard>,
    ) -> RadioCards<S> {
        RadioCards {
            key: key.into(),
            label: label.into(),
            cards: cards.into_iter().collect(),
            selected: None,
            horizontal: true,
            disabled: false,
            on_select: None,
        }
    }

    /// Sets the currently selected card index.
    pub fn selected(mut self, selected: Option<usize>) -> Self {
        self.selected = selected;
        self
    }

    /// Lays cards out in a horizontal row (`true`, default) or vertical column (`false`). A
    /// window narrower than 560 px, or than 660 px with three cards or more, always has the
    /// column.
    pub fn horizontal(mut self, on: bool) -> Self {
        self.horizontal = on;
        self
    }

    /// Disables the entire group when `true`.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// Called with the selected card index on click or roving arrow key.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the radio cards group element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let choices: Vec<Choice> = self
            .cards
            .iter()
            .map(|card| Choice::new(card.title.clone()).disabled(card.disabled))
            .collect();

        // Three cards on a line need more than a phone does, or their tags run out of them.
        let least = if self.cards.len() > 2 { 660.0 } else { 560.0 };
        let horizontal = self.horizontal && !is_under(cx, least);
        let mut group = if horizontal {
            row().w_full().gap(t.spacing.s3)
        } else {
            col().w_full().gap(t.spacing.s2)
        };
        group = group
            .key(self.key)
            .role(Role::RadioGroup)
            .label(self.label)
            .disabled(self.disabled);

        for (i, card) in self.cards.into_iter().enumerate() {
            let on = self.selected == Some(i);
            let off = self.disabled || card.disabled;
            let k = format!("{key}:{i}");
            let border = if on { c.accent } else { c.line };
            // The chosen line is thicker, taken from the room inside, so nothing moves.
            let line: f32 = if on { 1.5 } else { 1.0 };
            let fill = if on {
                c.raised
                    .mix(c.accent, if t.scheme.is_dark() { 0.10 } else { 0.05 })
            } else {
                c.raised
            };

            let mut dot = el()
                .size(16.0, 16.0)
                .shrink(0.0)
                .radius(t.radii.pill)
                .border(1.0, if on { c.accent } else { mark_border(t) })
                .fill(if on { c.accent } else { Color::TRANSPARENT })
                .center()
                .animate(snappy(t));
            if on {
                dot = dot.child(
                    el().key(format!("{key}:{i}:dot"))
                        .size(6.0, 6.0)
                        .radius(t.radii.pill)
                        .fill(c.on_accent)
                        .enter(Transition::fade(pop_spring()).scale(0.35)),
                );
            }

            let mut head = row().w_full().align(Align::Center).gap(8.0);
            if let Some(g) = card.icon {
                head = head.child(
                    icon(g)
                        .size(16.0)
                        .color(if on { c.accent } else { c.text_muted })
                        .el()
                        .shrink(0.0),
                );
            }
            head = head.child(
                text(card.title.clone())
                    .grow(1.0)
                    .font_size(t.text.md.size)
                    .weight(t.text.weight.medium)
                    .color(if off { c.text_muted } else { c.text_strong }),
            );
            if let Some((badge_text, tone)) = card.badge {
                head = head.child(Tag::new(badge_text).tone(tone).build(cx));
            }
            head = head.child(dot);

            let mut item = col()
                .key(k)
                .role(Role::Radio)
                .label(card.title)
                .checked(on)
                .gap(6.0)
                .pad(15.0 - line)
                .radius(t.radii.medium)
                .fill(fill)
                .border(line, border)
                .hover_fill(if off || on {
                    fill
                } else {
                    hover_surface(t, fill)
                })
                .hover_border(if off {
                    border
                } else if on {
                    c.accent
                } else {
                    c.line_strong
                })
                .pressed_fill(if off { fill } else { held_surface(t, fill) })
                .animate(quick(t))
                .child(head);

            if horizontal {
                item = item.w(0.0).grow(1.0);
            } else {
                item = item.w_full();
            }

            if let Some(desc) = card.description {
                item = item
                    .describe(desc.clone())
                    .child(text(desc).font_size(t.text.sm.size).color(c.text_muted));
            }

            if !off {
                item = item.press(t, Press::Card);
                if let Some(ref f) = self.on_select {
                    let f = Rc::clone(f);
                    item = item.on_press_with(move |s, a| f(s, a, i));
                }
            }

            group = group.child(pressable(t, item, off));
        }

        if !self.disabled
            && let Some(h) = self.on_select
        {
            let from = (0..choices.len())
                .find(|i| cx.is_focused(&format!("{key}:{i}")))
                .or(self.selected);
            group = group.on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
                let Some(mv) = key_move(ev, Axis::Both, a.rtl()) else {
                    return false;
                };
                let Some(to) = reach(&choices, from, mv) else {
                    return false;
                };
                h(s, a, to);
                a.focus(format!("{key}:{to}"));
                true
            });
        }

        group
    }
}
