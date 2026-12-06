//! Penta-inspired settings & callout primitives: [`SettingsCard`], [`SettingsRow`],
//! [`SwatchPicker`], [`Swatch`], and [`Callout`].
//!
//! Modelled after clean flat bordered preference surfaces: hairline-divided rows with left
//! label/hint metadata and right-aligned controls, circular accent swatches with concentric active
//! rings, and a 2 px vertical-rule callout card.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Color, Cx, El, Key, KeyEvent, Role, col, el, icon, row, text};

use crate::choice::{Axis, Choice, Tone, key_move, reach};
use crate::look::{Action, Handler, icon_button, pressable, quick, tone_color};

/// One row inside a [`SettingsCard`]: a label + optional hint on the left and a control on the
/// right (or stacked below via [`SettingsRow::stacked`]).
pub struct SettingsRow<S> {
    label: String,
    hint: Option<String>,
    control: El<S>,
    stacked: bool,
}

impl<S: 'static> SettingsRow<S> {
    /// Creates a horizontal settings row with `label` and a right-aligned `control`.
    pub fn new(label: impl Into<String>, control: El<S>) -> SettingsRow<S> {
        SettingsRow {
            label: label.into(),
            hint: None,
            control,
            stacked: false,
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

    fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let mut meta = col().grow(1.0).min_w(0.0).gap(2.0).child(
            text(self.label)
                .font_size(t.text.sm.size)
                .weight(t.text.weight.medium)
                .color(c.text_strong),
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

    /// Builds the settings card (plus optional heading/description above it).
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let mut card = col()
            .w_full()
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.large)
            .clip();
        if let Some(k) = self.key {
            card = card.key(k);
        }
        for (i, item) in self.rows.into_iter().enumerate() {
            if i > 0 {
                card = card.child(el().w_full().h(1.0).fill(c.line));
            }
            card = card.child(item.build(cx));
        }
        if let Some(footer) = self.footer {
            card = card.child(el().w_full().h(1.0).fill(c.line)).child(
                row()
                    .w_full()
                    .min_h(42.0)
                    .pad_xy(t.spacing.s4, t.spacing.s2)
                    .align(Align::Center)
                    .fill(c.sunken.with_alpha(0.5))
                    .child(footer),
            );
        }

        if self.title.is_some() || self.description.is_some() {
            let mut head = col().gap(2.0);
            if let Some(title) = self.title {
                head = head.child(
                    text(title)
                        .role(Role::Heading)
                        .font_size(t.text.md.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong),
                );
            }
            if let Some(desc) = self.description {
                head = head.child(text(desc).font_size(t.text.xs.size).color(c.text_muted));
            }
            col().w_full().gap(t.spacing.s2).child(head).child(card)
        } else {
            card
        }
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
}

impl Swatch {
    /// Creates a swatch option.
    pub fn new(id: impl Into<String>, label: impl Into<String>, color: Color) -> Swatch {
        Swatch {
            id: id.into(),
            label: label.into(),
            color,
        }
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
        let mut strip = row()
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
                .pressed_scale(0.92)
                .animate(quick(t))
                .child(
                    el().size(self.size, self.size)
                        .radius(t.radii.pill)
                        .fill(sw.color),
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

/// A flat bordered callout card with a crisp 2 px rounded vertical tone rule, leading Solar status
/// icon, title, description, optional body children, and optional dismiss button (Penta's
/// `RuneCallout`).
pub struct Callout<S> {
    key: Option<Key>,
    tone: Tone,
    title: Option<String>,
    description: Option<String>,
    children: Vec<El<S>>,
    on_dismiss: Option<Action<S>>,
}

impl<S: 'static> Callout<S> {
    /// Creates a callout with semantic `tone`.
    pub fn new(tone: Tone) -> Callout<S> {
        Callout {
            key: None,
            tone,
            title: None,
            description: None,
            children: Vec::new(),
            on_dismiss: None,
        }
    }

    /// Sets the element key on the callout container.
    pub fn key(mut self, key: impl Into<Key>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Sets an optional bold title line.
    pub fn title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Sets the body copy.
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Appends extra content below the description.
    pub fn child(mut self, child: El<S>) -> Self {
        self.children.push(child);
        self
    }

    /// Shows a compact close button and runs `f` when pressed.
    pub fn on_dismiss(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(f));
        self
    }

    /// Builds the callout card.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let accent = tone_color(t, self.tone);
        let glyph = match self.tone {
            Tone::Success => Builtin::CircleCheck,
            Tone::Warning | Tone::Danger => Builtin::Warning,
            Tone::Accent | Tone::Neutral => Builtin::CircleAlert,
        };

        let mut head_left = row()
            .grow(1.0)
            .min_w(0.0)
            .align(Align::Center)
            .gap(t.spacing.s2)
            .child(icon(glyph).size(15.0).color(accent).el());

        let has_title = self.title.is_some();
        if let Some(title) = self.title {
            head_left = head_left.child(
                text(title)
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong),
            );
        } else if let Some(desc) = &self.description {
            head_left = head_left.child(
                text(desc.clone())
                    .grow(1.0)
                    .font_size(t.text.xs.size)
                    .color(c.text_body),
            );
        }

        let mut head = row()
            .w_full()
            .align(Align::Center)
            .gap(t.spacing.s2)
            .child(head_left);
        if let Some(dismiss) = self.on_dismiss {
            let dismiss_key = self
                .key
                .as_ref()
                .map(|k| format!("{k}:dismiss"))
                .unwrap_or_else(|| "callout:dismiss".into());
            head = head.child(icon_button(
                t,
                dismiss_key,
                "Dismiss",
                Builtin::Close,
                c.text_muted,
                dismiss,
            ));
        }

        let mut body = col().grow(1.0).min_w(0.0).gap(4.0).child(head);
        if has_title && let Some(desc) = self.description {
            body = body.child(text(desc).font_size(t.text.xs.size).color(c.text_body));
        }
        for child in self.children {
            body = body.child(child);
        }

        let mut card = row()
            .role(match self.tone {
                Tone::Warning | Tone::Danger => Role::Alert,
                _ => Role::Status,
            })
            .w_full()
            .pad(t.spacing.s3)
            .gap(t.spacing.s3)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.medium)
            .child(el().w(2.0).shrink(0.0).radius(t.radii.pill).fill(accent))
            .child(body);
        if let Some(k) = self.key {
            card = card.key(k);
        }
        card
    }
}
