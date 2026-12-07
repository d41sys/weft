//! A segmented control: a few choices side by side, of which one is taken.

use std::rc::Rc;

use weft::{Act, Align, Cx, El, Justify, Key, KeyEvent, Role, el, icon, row, text};

use crate::choice::{Axis, Choice, key_move, reach};
use crate::look::{Handler, held, hover, pressable, quick, slip_spring};

/// A row of segments in a sunken track; the one that is taken is raised. The arrow keys walk it
/// and take the segment they reach, as a radio group does; the segments are radios in a radio
/// group for assistive tools. The words are the app's.
pub struct Segmented<S> {
    key: Key,
    label: String,
    choices: Vec<Choice>,
    selected: Option<usize>,
    disabled: bool,
    on_select: Option<Handler<S, usize>>,
}

impl<S: 'static> Segmented<S> {
    /// Creates a segmented control from `choices`.
    pub fn new<C: Into<Choice>>(
        key: impl Into<Key>,
        label: impl Into<String>,
        choices: impl IntoIterator<Item = C>,
    ) -> Segmented<S> {
        Segmented {
            key: key.into(),
            label: label.into(),
            choices: choices.into_iter().map(Into::into).collect(),
            selected: None,
            disabled: false,
            on_select: None,
        }
    }

    /// Sets the currently selected segment index.
    pub fn selected(mut self, selected: Option<usize>) -> Self {
        self.selected = selected;
        self
    }

    /// Disables the entire segmented control when `true`.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets the handler called with the chosen segment index.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the segmented control element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let count = self.choices.len();
        let mut track = row()
            .key(self.key.clone())
            .role(Role::RadioGroup)
            .label(self.label.clone())
            .vertical(false)
            .h(36.0)
            .pad(3.0)
            .fill(c.sunken)
            .radius(t.radii.medium)
            .clip()
            .disabled(self.disabled);
        let active_bg = if t.scheme.is_dark() {
            c.overlay
        } else {
            c.raised
        };
        if let Some(sel) = self.selected.filter(|&s| s < count)
            && count > 0
        {
            let pill = el()
                .key(format!("{key}:pill"))
                .w(0.0)
                .grow(1.0)
                .h_full()
                .radius(t.radii.small)
                .fill(active_bg)
                .border(
                    1.0,
                    if t.scheme.is_dark() {
                        c.line_strong
                    } else {
                        c.line
                    },
                )
                .animate(slip_spring());
            let glide = row()
                .key(format!("{key}:glide"))
                .absolute()
                .left(3.0)
                .right(3.0)
                .top(3.0)
                .bottom(3.0)
                .a11y_hidden(true)
                .child(el().key(format!("{key}:pre")).w(0.0).grow(sel as f32))
                .child(pill)
                .child(
                    el().key(format!("{key}:post"))
                        .w(0.0)
                        .grow((count - 1 - sel) as f32),
                );
            track = track.child(glide);
        }
        let min_seg_w = self
            .choices
            .iter()
            .map(|ch| {
                ch.label.chars().count() as f32 * 7.8
                    + if ch.icon.is_some() { 20.0 } else { 0.0 }
                    + 28.0
            })
            .fold(56.0_f32, f32::max);
        for (i, choice) in self.choices.iter().enumerate() {
            let on = self.selected == Some(i);
            let mut seg = row()
                .key(format!("{key}:{i}"))
                .role(Role::Radio)
                .label(choice.label.clone())
                .checked(on)
                .a11y_position(i, count)
                .min_w(min_seg_w)
                .w(0.0)
                .grow(1.0)
                .h_full()
                .pad_xy(t.spacing.s3, 0.0)
                .radius(t.radii.small)
                .fill(weft::Color::TRANSPARENT)
                .hover_fill(if on {
                    weft::Color::TRANSPARENT
                } else {
                    hover(t)
                })
                .pressed_fill(if on {
                    weft::Color::TRANSPARENT
                } else {
                    held(t)
                })
                .pressed_scale(crate::look::PRESS_SCALE)
                .animate(quick(t))
                .align(Align::Center)
                .justify(Justify::Center)
                .gap(6.0);
            let ink = if on { c.text_strong } else { c.text_muted };
            if let Some(g) = choice.icon {
                seg = seg.child(icon(g).size(14.0).color(ink).el().shrink(0.0));
            }
            seg = seg.child(
                text(choice.label.clone())
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.medium)
                    .color(ink)
                    .wrap(false),
            );
            if let Some(h) = &self.on_select {
                let h = Rc::clone(h);
                seg = seg.on_press_with(move |s, a| h(s, a, i));
            }
            track = track.child(pressable(t, seg, self.disabled || choice.disabled));
        }
        if let Some(h) = self.on_select {
            let choices = self.choices;
            let from = (0..choices.len())
                .find(|i| cx.is_focused(&format!("{key}:{i}")))
                .or(self.selected);
            track = track.on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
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
        track
    }
}
