//! Multi-phase task checklist: [`PhasedChecklist`], [`ChecklistPhase`], [`ChecklistItem`],
//! [`ChecklistState`], [`ChecklistMode`], and [`ChecklistLabels`].
//!
//! Displays structured agent execution phases with progress bars, item status icons, optional
//! notes, interactive item toggling, and Compact / Full display modes. Every user-visible string
//! is supplied by the caller through [`ChecklistLabels`] or item data.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Color, Cx, El, Family, Key, Role, col, el, icon, row, text};

use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::divider::Divider;
use crate::look::{Handler, Press, Pressing, held, hover, pressable, quick, tone_color, tone_ink};
use crate::progress::ProgressBar;
use crate::tag::{Tag, TagSize};

/// Completion state of a single [`ChecklistItem`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChecklistState {
    /// Not started yet.
    #[default]
    Pending,
    /// Currently in progress.
    Active,
    /// Completed.
    Done,
    /// Waiting on a dependency or error resolution.
    Blocked,
    /// Explicitly skipped.
    Skipped,
}

impl ChecklistState {
    /// Semantic [`Tone`] for this checklist item state.
    pub fn tone(self) -> Tone {
        match self {
            ChecklistState::Pending => Tone::Neutral,
            ChecklistState::Active => Tone::Accent,
            ChecklistState::Done => Tone::Success,
            ChecklistState::Blocked => Tone::Danger,
            ChecklistState::Skipped => Tone::Warning,
        }
    }

    /// Vector icon paired with this checklist item state.
    pub fn icon(self) -> Builtin {
        match self {
            ChecklistState::Pending => Builtin::Circle,
            ChecklistState::Active => Builtin::CircleDot,
            ChecklistState::Done => Builtin::CircleCheck,
            ChecklistState::Blocked => Builtin::CircleAlert,
            ChecklistState::Skipped => Builtin::CircleMinus,
        }
    }

    /// Returns `true` when the item no longer requires action (`Done` or `Skipped`).
    pub fn is_complete(self) -> bool {
        matches!(self, ChecklistState::Done | ChecklistState::Skipped)
    }
}

/// Display density mode for [`PhasedChecklist`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChecklistMode {
    /// Condenses completed phases to one summary row and hides item notes.
    Compact,
    /// Shows all phases, items, and optional notes.
    #[default]
    Full,
}

/// One task item inside a [`ChecklistPhase`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChecklistItem {
    /// Stable identifier passed to [`PhasedChecklist::on_toggle_item`].
    pub id: String,
    /// Task label.
    pub label: String,
    /// Current completion state.
    pub state: ChecklistState,
    /// Optional note shown underneath the label in [`ChecklistMode::Full`].
    pub note: Option<String>,
}

impl ChecklistItem {
    /// Creates a checklist item with `id`, `label`, and `state`.
    pub fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        state: ChecklistState,
    ) -> ChecklistItem {
        ChecklistItem {
            id: id.into(),
            label: label.into(),
            state,
            note: None,
        }
    }

    /// Attaches an optional supporting note shown in [`ChecklistMode::Full`].
    pub fn note(mut self, text: impl Into<String>) -> Self {
        self.note = Some(text.into());
        self
    }
}

/// A named group of [`ChecklistItem`]s in a [`PhasedChecklist`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChecklistPhase {
    /// Stable phase identifier.
    pub id: String,
    /// Phase heading.
    pub title: String,
    /// Ordered task items in this phase.
    pub items: Vec<ChecklistItem>,
}

impl ChecklistPhase {
    /// Creates a phase with `id`, `title`, and `items`.
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        items: impl IntoIterator<Item = ChecklistItem>,
    ) -> ChecklistPhase {
        ChecklistPhase {
            id: id.into(),
            title: title.into(),
            items: items.into_iter().collect(),
        }
    }

    /// Number of items in this phase with [`ChecklistState::Done`].
    pub fn done_count(&self) -> usize {
        self.items
            .iter()
            .filter(|it| it.state == ChecklistState::Done)
            .count()
    }

    /// Returns `true` if the phase has at least one item and all items are complete.
    pub fn is_complete(&self) -> bool {
        !self.items.is_empty() && self.items.iter().all(|it| it.state.is_complete())
    }
}

/// Caller-supplied words for a [`PhasedChecklist`] (the kit carries no strings of its own).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChecklistLabels {
    /// Panel heading and accessible region label.
    pub heading: String,
    /// Button label for switching to [`ChecklistMode::Compact`].
    pub compact: String,
    /// Button label for switching to [`ChecklistMode::Full`].
    pub full: String,
    /// State word for [`ChecklistState::Pending`].
    pub pending: String,
    /// State word for [`ChecklistState::Active`].
    pub active: String,
    /// State word for [`ChecklistState::Done`].
    pub done: String,
    /// State word for [`ChecklistState::Blocked`].
    pub blocked: String,
    /// State word for [`ChecklistState::Skipped`].
    pub skipped: String,
}

impl ChecklistLabels {
    /// Returns the caller-supplied word for `state`.
    pub fn state(&self, state: ChecklistState) -> &str {
        match state {
            ChecklistState::Pending => &self.pending,
            ChecklistState::Active => &self.active,
            ChecklistState::Done => &self.done,
            ChecklistState::Blocked => &self.blocked,
            ChecklistState::Skipped => &self.skipped,
        }
    }
}

/// Multi-phase task checklist with per-phase progress bars, item toggles, and Compact/Full modes.
///
/// Keys emitted:
/// - `<key>` — root region
/// - `<key>:mode` — Compact/Full toggle button (when `on_mode` is set)
/// - `<key>:item:<id>` — interactive checklist item checkbox
pub struct PhasedChecklist<S> {
    key: Key,
    phases: Vec<ChecklistPhase>,
    mode: ChecklistMode,
    labels: ChecklistLabels,
    on_toggle_item: Option<Handler<S, String>>,
    on_mode: Option<Handler<S, ChecklistMode>>,
}

impl<S: 'static> PhasedChecklist<S> {
    /// Creates a phased checklist from `phases` and caller-supplied `labels`.
    pub fn new(
        key: impl Into<Key>,
        phases: impl IntoIterator<Item = ChecklistPhase>,
        labels: ChecklistLabels,
    ) -> PhasedChecklist<S> {
        PhasedChecklist {
            key: key.into(),
            phases: phases.into_iter().collect(),
            mode: ChecklistMode::Full,
            labels,
            on_toggle_item: None,
            on_mode: None,
        }
    }

    /// Sets the display density mode ([`ChecklistMode::Full`] or [`ChecklistMode::Compact`]).
    pub fn mode(mut self, mode: ChecklistMode) -> Self {
        self.mode = mode;
        self
    }

    /// Invoked with the item's `id` when an item row is toggled.
    pub fn on_toggle_item(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_toggle_item = Some(Rc::new(f));
        self
    }

    /// Invoked with the next [`ChecklistMode`] when the header mode toggle button is pressed.
    pub fn on_mode(mut self, f: impl Fn(&mut S, &mut Act, ChecklistMode) + 'static) -> Self {
        self.on_mode = Some(Rc::new(f));
        self
    }

    /// Builds the phased checklist element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();

        let total_items: usize = self.phases.iter().map(|p| p.items.len()).sum();
        let done_items: usize = self.phases.iter().map(ChecklistPhase::done_count).sum();
        let ratio = if total_items == 0 {
            0.0
        } else {
            done_items as f32 / total_items as f32
        };

        let mut head = row()
            .w_full()
            .align(Align::Center)
            .gap(t.spacing.s2)
            .child(
                icon(Builtin::ListChecks)
                    .size(15.0)
                    .color(c.accent)
                    .el()
                    .shrink(0.0),
            )
            .child(
                text(self.labels.heading.clone())
                    .role(Role::Heading)
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong)
                    .grow(1.0)
                    .min_w(0.0)
                    .max_lines(1),
            )
            .child(
                text(format!("{done_items}/{total_items}"))
                    .key(format!("{k}:count"))
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(c.text_muted)
                    .wrap(false),
            );

        if let Some(cb) = self.on_mode {
            let (next_mode, btn_label) = match self.mode {
                ChecklistMode::Full => (ChecklistMode::Compact, self.labels.compact.clone()),
                ChecklistMode::Compact => (ChecklistMode::Full, self.labels.full.clone()),
            };
            head = head.child(
                Button::new(format!("{k}:mode"), btn_label)
                    .variant(ButtonVariant::Ghost)
                    .size(ButtonSize::XSmall)
                    .on_press(move |s, a| cb(s, a, next_mode))
                    .build(cx),
            );
        }

        let bar = ProgressBar::new(format!("{k}:progress"), self.labels.heading.clone())
            .value(Some(f64::from(ratio)))
            .tone(if total_items > 0 && done_items == total_items {
                Tone::Success
            } else {
                Tone::Accent
            })
            .build(cx);

        let mut root = card_frame(t, CardStyle::Panel, col())
            .key(self.key)
            .role(Role::Region)
            .label(self.labels.heading.clone())
            .w_full()
            .pad(t.spacing.s3)
            .gap(t.spacing.s2)
            .child(head)
            .child(bar);

        let phase_count = self.phases.len();
        for (pi, phase) in self.phases.into_iter().enumerate() {
            let p_total = phase.items.len();
            let p_done = phase.done_count();
            let p_complete = phase.is_complete();
            let p_ratio = if p_total == 0 {
                0.0
            } else {
                p_done as f32 / p_total as f32
            };

            if pi > 0 {
                root = root.child(Divider::horizontal().build(cx));
            }

            let mut phase_head = row()
                .w_full()
                .align(Align::Center)
                .gap(t.spacing.s2)
                .child(
                    text(phase.title.clone())
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.semibold)
                        .color(if p_complete {
                            c.text_muted
                        } else {
                            c.text_strong
                        })
                        .grow(1.0)
                        .min_w(0.0)
                        .max_lines(1),
                )
                .child(
                    text(format!("{p_done}/{p_total}"))
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .color(c.text_muted)
                        .wrap(false),
                );
            if p_complete {
                phase_head = phase_head.child(
                    icon(Builtin::CircleCheck)
                        .size(13.0)
                        .color(c.success)
                        .el()
                        .shrink(0.0)
                        .a11y_hidden(true),
                );
            }

            let mut phase_col = col()
                .key(format!("{k}:phase:{}", phase.id))
                .role(Role::Group)
                .label(phase.title)
                .w_full()
                .gap(t.spacing.s1)
                .child(phase_head);

            if self.mode == ChecklistMode::Full && phase_count > 1 {
                // Slim per-phase meter
                phase_col = phase_col.child(
                    row()
                        .w_full()
                        .h(3.0)
                        .radius(t.radii.pill)
                        .fill(c.sunken)
                        .clip()
                        .child(
                            el().h_full()
                                .grow(p_ratio.clamp(0.0, 1.0))
                                .fill(if p_complete { c.success } else { c.accent }),
                        )
                        .child(el().h_full().grow((1.0 - p_ratio).clamp(0.0, 1.0))),
                );
            }

            // In Compact mode, collapse fully complete phases to their summary header.
            if self.mode == ChecklistMode::Compact && p_complete {
                root = root.child(phase_col);
                continue;
            }

            let mut items_list = col().role(Role::List).w_full().gap(t.spacing.s1 * 0.5);
            for item in phase.items {
                let tone = item.state.tone();
                let state_word = self.labels.state(item.state);
                let is_done = item.state == ChecklistState::Done;
                let mut text_col = col().grow(1.0).min_w(0.0).gap(t.spacing.s1 * 0.25).child(
                    text(item.label.clone())
                        .font_size(t.text.sm.size)
                        .weight(if item.state == ChecklistState::Active {
                            t.text.weight.semibold
                        } else {
                            t.text.weight.regular
                        })
                        .color(if is_done || item.state == ChecklistState::Skipped {
                            c.text_muted
                        } else {
                            c.text_strong
                        }),
                );
                if self.mode == ChecklistMode::Full
                    && let Some(note) = &item.note
                {
                    text_col = text_col.child(text(note.clone()).font_size(t.text.xs.size).color(
                        if item.state == ChecklistState::Blocked {
                            tone_ink(t, Tone::Danger)
                        } else {
                            c.text_muted
                        },
                    ));
                }

                let mut item_row = row()
                    .key(format!("{k}:item:{}", item.id))
                    .role(Role::Checkbox)
                    .label(item.label)
                    .checked(is_done)
                    .value_text(state_word.to_string())
                    .w_full()
                    .align(Align::Start)
                    .gap(t.spacing.s2)
                    .pad_xy(
                        t.spacing.s2,
                        if self.mode == ChecklistMode::Compact {
                            t.spacing.s1
                        } else {
                            t.spacing.s1 * 1.25
                        },
                    )
                    .radius(t.radii.small)
                    .fill(Color::TRANSPARENT)
                    .hover_fill(hover(t))
                    .pressed_fill(held(t))
                    .press(t, Press::Card)
                    .animate(quick(t))
                    .child(
                        el().h(t.text.sm.line)
                            .center()
                            .shrink(0.0)
                            .a11y_hidden(true)
                            .child(
                                icon(item.state.icon())
                                    .size(15.0)
                                    .color(tone_color(t, tone))
                                    .el(),
                            ),
                    )
                    .child(text_col);

                if matches!(
                    item.state,
                    ChecklistState::Active | ChecklistState::Blocked | ChecklistState::Skipped
                ) && !state_word.is_empty()
                {
                    item_row = item_row.child(
                        Tag::new(state_word.to_string())
                            .tone(tone)
                            .size(TagSize::Small)
                            .build(cx),
                    );
                }

                if let Some(cb) = &self.on_toggle_item {
                    let f = Rc::clone(cb);
                    let id = item.id;
                    item_row = item_row.on_press_with(move |s, a| f(s, a, id.clone()));
                }
                items_list = items_list.child(
                    row()
                        .role(Role::ListItem)
                        .w_full()
                        .child(pressable(t, item_row, false)),
                );
            }

            phase_col = phase_col.child(items_list);
            root = root.child(phase_col);
        }

        root
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phase_counts_done_and_complete() {
        let p = ChecklistPhase::new(
            "p1",
            "Build",
            [
                ChecklistItem::new("a", "Compile", ChecklistState::Done),
                ChecklistItem::new("b", "Skip optional", ChecklistState::Skipped),
            ],
        );
        assert_eq!(p.done_count(), 1);
        assert!(p.is_complete());
    }
}
