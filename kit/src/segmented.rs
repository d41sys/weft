//! A segmented control: a few choices side by side, of which one is taken.

use std::rc::Rc;

use weft::{Act, Cx, El, Key, KeyEvent, Role};

use crate::button::ButtonSize;
use crate::choice::{Axis, Choice, Tone, key_move, reach};
use crate::look::Handler;
use crate::segment_track::{Segment, SegmentTrack, SegmentedVariant};

/// A row of segments in a [`SegmentTrack`]; the one that is taken is raised. The arrow keys walk it
/// and take the segment they reach, as a radio group does; the segments are radios in a radio
/// group for assistive tools. The words are the app's.
pub struct Segmented<S> {
    key: Key,
    label: String,
    choices: Vec<Choice>,
    selected: Option<usize>,
    size: ButtonSize,
    variant: SegmentedVariant,
    tone: Option<Tone>,
    equal: bool,
    vertical: bool,
    disabled: bool,
    icons_only: bool,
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
            size: ButtonSize::Medium,
            variant: SegmentedVariant::Track,
            tone: None,
            equal: true,
            vertical: false,
            disabled: false,
            icons_only: false,
            on_select: None,
        }
    }

    /// Sets the visual variant ([`SegmentedVariant::Track`] by default).
    pub fn variant(mut self, variant: SegmentedVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Sets a semantic tone for [`SegmentedVariant::Accent`] and [`SegmentedVariant::Underline`].
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// Whether segments share width equally (`true` by default) or hug their content (`false`).
    pub fn equal(mut self, equal: bool) -> Self {
        self.equal = equal;
        self
    }

    /// Stacks segments vertically when `true`.
    pub fn vertical(mut self, on: bool) -> Self {
        self.vertical = on;
        self
    }

    /// Sets the currently selected segment index.
    pub fn selected(mut self, selected: Option<usize>) -> Self {
        self.selected = selected;
        self
    }

    /// Sets the height of the track, as a button of this size.
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// Disables the entire segmented control when `true`.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Shows each choice's icon alone, in a square segment; its words name it for tools.
    pub fn icons_only(mut self, on: bool) -> Self {
        self.icons_only = on;
        self
    }

    /// Sets the handler called with the chosen segment index.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the segmented control element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let key = self.key.as_str().to_string();
        let count = self.choices.len();
        let mut track = SegmentTrack::new(self.key.clone(), self.label.clone())
            .role(Role::RadioGroup)
            .size(self.size)
            .variant(self.variant)
            .equal(self.equal)
            .vertical(self.vertical)
            .selected(self.selected)
            .disabled(self.disabled);
        if let Some(tone) = self.tone {
            track = track.tone(tone);
        }
        for choice in &self.choices {
            let label = if self.icons_only {
                String::new()
            } else {
                choice.label.clone()
            };
            let mut seg = Segment::new(label).disabled(choice.disabled);
            if let Some(g) = choice.icon {
                seg = seg.icon(g);
            }
            track = track.segment(seg);
        }
        let mut track = track.build_with(cx, |i, cell| {
            let choice = &self.choices[i];
            let mut cell = cell
                .key(format!("{key}:{i}"))
                .role(Role::Radio)
                .label(choice.label.clone())
                .checked(self.selected == Some(i))
                .a11y_position(i, count);
            if !(self.disabled || choice.disabled) {
                cell = cell.focusable();
                if let Some(h) = &self.on_select {
                    let h = Rc::clone(h);
                    cell = cell.on_press_with(move |s, a| h(s, a, i));
                }
            }
            cell
        });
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
