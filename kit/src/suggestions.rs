//! Follow-up prompt suggestion chip strip: [`SuggestionChips`], [`SuggestionChip`], and
//! [`SuggestionLayout`].
//!
//! Renders clickable and keyboard-navigable prompt chips in either a wrapping flow or horizontal
//! scroll strip. Every user-visible string is supplied by the caller.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Cx, El, Key, Role, icon, row, text, wrap_row};

use crate::choice::Tone;
use crate::look::{Handler, Press, Pressing, held, hover, pressable, quick, tone_color};

/// Arrangement mode for [`SuggestionChips`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SuggestionLayout {
    /// Wrap chips across multiple lines.
    #[default]
    Wrap,
    /// Keep chips on one horizontally scrollable line.
    Scroll,
}

/// One follow-up suggestion chip in a [`SuggestionChips`] strip.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SuggestionChip {
    /// Stable chip identifier passed to [`SuggestionChips::on_activate`].
    pub id: String,
    /// Visible prompt text.
    pub label: String,
    /// Optional leading vector icon.
    pub icon: Option<Builtin>,
    /// Optional semantic accent tone for the icon and border hover.
    pub tone: Option<Tone>,
}

impl SuggestionChip {
    /// Creates a suggestion chip with `id` and `label`.
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> SuggestionChip {
        SuggestionChip {
            id: id.into(),
            label: label.into(),
            icon: None,
            tone: None,
        }
    }

    /// Sets an optional leading icon.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.icon = Some(glyph);
        self
    }

    /// Sets an optional semantic [`Tone`] for the chip's leading icon.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }
}

/// Follow-up prompt suggestion chip strip with wrapping or scrolling layout and arrow-key focus.
///
/// Keys emitted:
/// - `<key>` — root strip container
/// - `<key>:chip:<id>` — individual chip button
pub struct SuggestionChips<S> {
    key: Key,
    aria_label: String,
    chips: Vec<SuggestionChip>,
    layout: SuggestionLayout,
    on_activate: Option<Handler<S, String>>,
}

impl<S: 'static> SuggestionChips<S> {
    /// Creates a suggestion chip strip with accessible `aria_label` and `chips`.
    pub fn new(
        key: impl Into<Key>,
        aria_label: impl Into<String>,
        chips: impl IntoIterator<Item = SuggestionChip>,
    ) -> SuggestionChips<S> {
        SuggestionChips {
            key: key.into(),
            aria_label: aria_label.into(),
            chips: chips.into_iter().collect(),
            layout: SuggestionLayout::Wrap,
            on_activate: None,
        }
    }

    /// Chooses whether chips wrap across lines or scroll horizontally.
    pub fn layout(mut self, layout: SuggestionLayout) -> Self {
        self.layout = layout;
        self
    }

    /// Invoked with the chip's `id` when activated by pointer or keyboard.
    pub fn on_activate(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_activate = Some(Rc::new(f));
        self
    }

    /// Builds the suggestion chip strip element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();
        let count = self.chips.len();
        let ids: Vec<String> = self.chips.iter().map(|ch| ch.id.clone()).collect();

        let mut container = match self.layout {
            SuggestionLayout::Wrap => wrap_row().w_full().gap(t.spacing.s2).align(Align::Center),
            SuggestionLayout::Scroll => row()
                .w_full()
                .scroll_x()
                .gap(t.spacing.s2)
                .align(Align::Center),
        }
        .key(self.key)
        .role(Role::Group)
        .label(self.aria_label);

        for (i, chip) in self.chips.into_iter().enumerate() {
            let k_nav = k.clone();
            let nav_ids = ids.clone();
            let mut btn = row()
                .key(format!("{k}:chip:{}", chip.id))
                .role(Role::Button)
                .label(chip.label.clone())
                .align(Align::Center)
                .gap((t.spacing.s1 + t.spacing.s2) * 0.5)
                .pad_xy(t.spacing.s3, 6.0)
                .radius(t.radii.pill)
                .fill(c.raised)
                .hover_fill(hover(t))
                .pressed_fill(held(t))
                .border(1.0, c.line)
                .press(t, Press::Standard)
                .animate(quick(t))
                .shrink(0.0)
                .on_key_with(move |_s, a, ev| {
                    let target = match ev.key.as_str() {
                        "ArrowRight" | "ArrowDown" => Some((i + 1).min(count.saturating_sub(1))),
                        "ArrowLeft" | "ArrowUp" => Some(i.saturating_sub(1)),
                        "Home" => Some(0),
                        "End" => Some(count.saturating_sub(1)),
                        _ => None,
                    };
                    if let Some(next) = target
                        && next != i
                    {
                        a.focus(format!("{k_nav}:chip:{}", nav_ids[next]));
                        return true;
                    }
                    false
                });

            if let Some(glyph) = chip.icon {
                let ink = chip.tone.map_or(c.accent, |tone| tone_color(t, tone));
                btn = btn.child(
                    icon(glyph)
                        .size(13.0)
                        .color(ink)
                        .el()
                        .shrink(0.0)
                        .a11y_hidden(true),
                );
            }

            btn = btn.child(
                text(chip.label)
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.medium)
                    .color(c.text_strong)
                    .wrap(false),
            );

            if let Some(cb) = &self.on_activate {
                let f = Rc::clone(cb);
                let id = chip.id;
                btn = btn.on_press_with(move |s, a| f(s, a, id.clone()));
            }
            container = container.child(pressable(t, btn, false));
        }

        container
    }
}
