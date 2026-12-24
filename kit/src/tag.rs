//! [`Tag`]: the one small pill of the kit, in place of a badge and a chip:
//! words in a tone, with a picture, a count, a remove button, or a toggle state, in three sizes.
//! [`Tag::dot`] is the dot alone and [`Tag::workflow`] a lifecycle state.

use std::rc::Rc;

use weft::motion::Transition;
use weft::{
    Act, Align, Builtin, Color, ColorExt, Cx, Edges, El, Family, Key, Live, Role, el, icon, row,
    text,
};

use crate::choice::Tone;
use crate::input_shell::InputSize;
use crate::look::{
    Action, Inset, Press, Pressing, Travel, count_words, held, hover, hover_surface, mark_enter,
    mark_exit, more_words, pop_spring, pressable, quick, snappy, solid_danger_fill, switch_in,
    tone_color, tone_ink, tone_tint,
};

/// Workflow or repository lifecycle state for [`Tag::workflow`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkflowState {
    /// Active / open issue or PR.
    Open,
    /// Work actively underway.
    InProgress,
    /// Merged / shipped.
    Merged,
    /// Closed / completed.
    Closed,
    /// Draft / backlog.
    Draft,
    /// Blocked / failing checks.
    Blocked,
}

impl WorkflowState {
    /// Default visible label for this workflow state.
    pub fn default_label(self) -> &'static str {
        match self {
            WorkflowState::Open => "Open",
            WorkflowState::InProgress => "In progress",
            WorkflowState::Merged => "Merged",
            WorkflowState::Closed => "Closed",
            WorkflowState::Draft => "Draft",
            WorkflowState::Blocked => "Blocked",
        }
    }

    /// Semantic [`Tone`] for this state.
    pub fn tone(self) -> Tone {
        match self {
            WorkflowState::Open => Tone::Success,
            WorkflowState::InProgress => Tone::Warning,
            WorkflowState::Merged => Tone::Accent,
            WorkflowState::Closed | WorkflowState::Blocked => Tone::Danger,
            WorkflowState::Draft => Tone::Neutral,
        }
    }

    /// Leading vector icon for this workflow state.
    pub fn icon(self) -> Builtin {
        match self {
            WorkflowState::Open => Builtin::CircleDot,
            WorkflowState::InProgress => Builtin::Clock,
            WorkflowState::Merged => Builtin::GitFork,
            WorkflowState::Closed => Builtin::CircleCheck,
            WorkflowState::Draft => Builtin::Circle,
            WorkflowState::Blocked => Builtin::CircleAlert,
        }
    }
}

/// How big a [`Tag`] is: its height and the room round its words.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TagSize {
    /// 16 px: a count on the corner of an icon.
    XSmall,
    /// 20 px: a count or a state beside other words.
    #[default]
    Small,
    /// 24 px: a removable value in a field, a filter.
    Medium,
    /// 28 px: a tag on its own, in a toolbar or a header.
    Large,
}

impl TagSize {
    /// The height of the tag in px.
    pub fn height(self) -> f32 {
        match self {
            TagSize::XSmall => 16.0,
            TagSize::Small => 20.0,
            TagSize::Medium => 24.0,
            TagSize::Large => 28.0,
        }
    }

    fn pad(self) -> f32 {
        match self {
            TagSize::XSmall => 5.0,
            TagSize::Small => 8.0,
            TagSize::Medium => 9.0,
            TagSize::Large => 11.0,
        }
    }

    fn glyph(self) -> f32 {
        match self {
            TagSize::XSmall => 10.0,
            TagSize::Small => 11.0,
            TagSize::Medium => 12.0,
            TagSize::Large => 13.0,
        }
    }
}

/// A short word or count in a pill, tinted by its tone. It may have a picture before the words
/// ([`Tag::icon`]), quiet monospace words after them ([`Tag::detail`]), a remove button
/// ([`Tag::on_remove`]), or be a toggle the person presses ([`Tag::selected`] with
/// [`Tag::on_press`]). A tag with no handler is text for tools; a workflow tag is a status.
/// [`Tag::hue`] colours it from data in place of a tone, and [`Tag::roll`] moves its words
/// when they change.
pub struct Tag<S> {
    key: Option<Key>,
    label: String,
    tone: Tone,
    size: TagSize,
    glyph: Option<Builtin>,
    detail: Option<String>,
    dot: bool,
    status_role: bool,
    weight_strong: bool,
    selected: Option<bool>,
    expanded: Option<bool>,
    on_press: Option<Action<S>>,
    on_remove: Option<Action<S>>,
    press_to_remove: bool,
    announce: bool,
    lead: Option<String>,
    hue: Option<Color>,
    roll: Option<bool>,
    radius: Option<f32>,
    /// It stands in a field ([`Tag::in_field`]).
    fielded: bool,
}

impl<S: 'static> Tag<S> {
    fn with(label: String) -> Tag<S> {
        Tag {
            key: None,
            label,
            tone: Tone::Neutral,
            size: TagSize::Small,
            glyph: None,
            detail: None,
            dot: false,
            status_role: false,
            weight_strong: false,
            selected: None,
            expanded: None,
            on_press: None,
            on_remove: None,
            press_to_remove: false,
            announce: false,
            lead: None,
            hue: None,
            roll: None,
            radius: None,
            fielded: false,
        }
    }

    /// A tag with these words (the app writes a count as it likes: `9`, `99+`).
    pub fn new(label: impl Into<String>) -> Tag<S> {
        Tag::with(label.into())
    }

    /// A lifecycle state: its words, tone and picture, a status for tools that is not
    /// announced when it appears.
    pub fn workflow(state: WorkflowState) -> Tag<S> {
        let mut tag = Tag::with(state.default_label().to_string());
        tag.tone = state.tone();
        tag.glyph = Some(state.icon());
        tag.status_role = true;
        tag.weight_strong = true;
        tag.size = TagSize::Medium;
        tag
    }

    /// The dot alone (8 px, the accent unless told otherwise), named `label` for tools.
    pub fn dot(label: impl Into<String>) -> Tag<S> {
        let mut tag = Tag::with(label.into());
        tag.dot = true;
        tag.tone = Tone::Accent;
        tag
    }

    /// An announcement pill: the words with an arrow
    /// after them, and an optional [`Tag::lead`] badge in front ("New"). With [`Tag::on_press`]
    /// it is a link for tools, named by its words.
    pub fn announce(label: impl Into<String>) -> Tag<S> {
        let mut tag = Tag::with(label.into());
        tag.announce = true;
        tag.size = TagSize::Large;
        tag.fielded = true;
        tag
    }

    /// The short badge at the front of an announcement ("New", "Beta"), in the tag's tone
    /// filled (the accent for a neutral tag).
    pub fn lead(mut self, words: impl Into<String>) -> Self {
        self.lead = Some(words.into());
        self
    }

    /// The tag of a value inside a field's frame, the one size and corner that sit at the
    /// field's one [`Inset`](crate::foundations::Inset) above, below and before it. Every
    /// field that holds tags makes them here.
    pub(crate) fn in_field(t: &weft::Theme, label: impl Into<String>) -> Tag<S> {
        let mut tag = Tag::with(label.into());
        tag.size = TagSize::Large;
        tag.fielded = true;
        tag.radius = Some(Inset::of(t).radius);
        tag
    }

    /// Sets an element key.
    pub fn key(mut self, key: impl Into<Key>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Sets the words (a workflow tag's own words, for one).
    pub fn label(mut self, words: impl Into<String>) -> Self {
        self.label = words.into();
        self
    }

    /// Sets the tone (`Neutral` unless told otherwise).
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Sets the size ([`TagSize::Small`], 20 px, unless told otherwise).
    pub fn size(mut self, size: TagSize) -> Self {
        self.size = size;
        self
    }

    /// A picture before the words.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.glyph = Some(glyph);
        self
    }

    /// Quiet monospace words after the label (a token count, a version).
    pub fn detail(mut self, words: impl Into<String>) -> Self {
        self.detail = Some(words.into());
        self
    }

    /// Makes the tag a toggle that is on (`true`) or off: an `on` tag is lit in the accent (in
    /// its [`Tag::hue`] if it has one), and tools hear it as pressed. Give it [`Tag::on_press`].
    pub fn selected(mut self, on: bool) -> Self {
        self.selected = Some(on);
        self
    }

    /// Makes the pressable tag the header of something it opens and closes (a group of tabs):
    /// tools hear whether it is `open`, and it does not sink when pressed, as only what it
    /// opens moves.
    pub fn expanded(mut self, open: bool) -> Self {
        self.expanded = Some(open);
        self
    }

    /// Colours the tag from data (a category, a reaction) in place of its tone: the picture is
    /// in `color`, and the tag is washed and edged in it; a toggle that is off sits in the
    /// neutral well with only its picture in `color`.
    pub fn hue(mut self, color: Color) -> Self {
        self.hue = Some(color);
        self
    }

    /// The words move when they change: the new words come in from below when `up` (a count
    /// that grew) or from above, while the old ones leave the other way, and the picture of a
    /// toggle pops when it flips. Needs [`Tag::key`].
    pub fn roll(mut self, up: bool) -> Self {
        self.roll = Some(up);
        self
    }

    /// The whole tag is a button that runs `f`.
    pub fn on_press(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_press = Some(Rc::new(f));
        self
    }

    /// A round `×` after the words, named "Remove <label>", that runs `f`.
    pub fn on_remove(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_remove = Some(Rc::new(f));
        self
    }

    /// Rounds the tag by `r` px in place of a pill: a tag nested in a frame takes the frame's
    /// [`Inset::radius`](crate::foundations::Inset), and its remove button stays concentric.
    pub fn radius(mut self, r: f32) -> Self {
        self.radius = Some(r);
        self
    }

    /// With [`Tag::on_remove`], the whole tag is the remove button (keyed as the tag) in place
    /// of a `×` inside it.
    pub fn press_to_remove(mut self, whole: bool) -> Self {
        self.press_to_remove = whole;
        self
    }

    /// Builds the tag element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        if self.dot {
            let mut d = el()
                .role(Role::Image)
                .label(self.label)
                .size(8.0, 8.0)
                .shrink(0.0)
                .align_self(Align::Center)
                .radius(t.radii.pill)
                .fill(tone_color(t, self.tone));
            if let Some(k) = self.key {
                d = d.key(k);
            }
            return d;
        }
        let on = self.selected == Some(true);
        let tone = if on && self.hue.is_none() {
            Tone::Accent
        } else {
            self.tone
        };
        // A hue washes the tag unless it is a toggle that is off.
        let wash = self.hue.filter(|_| self.selected != Some(false));
        let dark = t.scheme.is_dark();
        let ink = wash.map_or_else(|| tone_ink(t, tone), |h| h.mix(c.text_strong, 0.55));
        // A neutral tag a person can act on sits in a well; one that only says something has the
        // neutral wash.
        let acts = self.on_press.is_some() || self.on_remove.is_some();
        let fill = match wash {
            Some(h) => h.with_alpha(if dark { 0.18 } else { 0.10 }),
            None if tone == Tone::Neutral && acts => c.sunken,
            None => tone_tint(t, tone),
        };
        let border = match wash {
            Some(h) => h.with_alpha(if dark { 0.45 } else { 0.35 }),
            None if tone == Tone::Neutral => c.line,
            None => tone_color(t, tone).with_alpha(if dark { 0.32 } else { 0.22 }),
        };
        let inner_remove = self.on_remove.is_some() && !self.press_to_remove;
        let pad = self.size.pad();
        // As high as large words need; in a field, as high as the field's buttons.
        let high = if self.fielded {
            in_field_height(t)
        } else {
            self.size.height().max(t.text.xs.line)
        };
        // A pill unless the theme's control shape is Box (non-pill) or the caller sets a radius;
        // the remove button is concentric with it either way.
        let default_r = match t.control_shape {
            weft::ControlShape::Box => t.radii.small,
            weft::ControlShape::Default | weft::ControlShape::Pill => high / 2.0,
        };
        let pill_r = self.radius.unwrap_or(default_r);
        let rm_nest = Inset::at(pill_r, Inset::GAP);
        let side = rm_nest.inner(high);
        let rm_key = self
            .key
            .as_ref()
            .map(|k| format!("{k}:remove"))
            .unwrap_or_else(|| format!("tag-rm:{}", self.label));
        let rm_r = rm_nest.radius;
        // A concentric box reads round only while its radius is a quarter of its side or more
        // (a pill tag's round box); a remove button with no room for one draws none, and the keyboard's
        // ring goes round the whole tag; the wider line takes its room from the padding, so
        // nothing inside moves.
        let boxed = rm_r * 4.0 >= side;
        let ring = inner_remove && !boxed && cx.focus_visible() && cx.is_focused(&rm_key);
        let (line, line_w) = if ring {
            (c.focus_ring, 2.0)
        } else {
            (border, 1.0)
        };
        let give = line_w - 1.0;
        let mut pill = row()
            .h(high)
            .shrink(0.0)
            .align_self(Align::Center)
            .align(Align::Center)
            .gap(5.0)
            .pad_edges(Edges {
                top: 0.0,
                right: if inner_remove { 3.0 } else { pad } - give,
                bottom: 0.0,
                left: if self.lead.is_some() { 3.0 } else { pad } - give,
            })
            .radius(pill_r)
            .fill(fill)
            .border(line_w, line);
        if let Some(k) = self.key.clone() {
            pill = pill.key(k);
        }
        if self.status_role {
            pill = pill
                .role(Role::Status)
                .live(Live::Off)
                .label(self.label.clone());
        }
        if let Some(lead) = self.lead.clone() {
            let lead_tone = if tone == Tone::Neutral {
                Tone::Accent
            } else {
                tone
            };
            let lead_fill = tone_color(t, lead_tone);
            let lead_ink = if lead_tone == Tone::Accent {
                c.on_accent
            } else if lead_fill.luminance() > 0.45 {
                Color::BLACK
            } else {
                Color::WHITE
            };
            let mut badge = row()
                .h(side)
                .shrink(0.0)
                .align(Align::Center)
                .pad_xy(7.0, 0.0)
                .radius(rm_r)
                .fill(lead_fill)
                .child(
                    text(lead)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.semibold)
                        .color(lead_ink)
                        .wrap(false),
                );
            if let Some(k) = &self.key {
                badge = badge.key(format!("{k}:lead"));
            }
            pill = pill.child(badge);
        }
        if let Some(g) = self.glyph {
            let glyph_ink = match self.hue {
                Some(h) => h,
                None if tone == Tone::Neutral => c.text_muted,
                None => tone_color(t, tone),
            };
            let mut glyph = icon(g)
                .size(self.size.glyph())
                .color(glyph_ink)
                .el()
                .a11y_hidden(true)
                .shrink(0.0);
            if let (Some(k), Some(_)) = (&self.key, self.roll) {
                glyph = glyph.key(format!("{k}:icon:{}", u8::from(on)));
                // Only turning it on is celebrated; turning it off is at once.
                if on {
                    glyph = glyph.enter(Transition::fade(pop_spring()).scale(0.6));
                }
            }
            pill = pill.child(glyph);
        }
        let words = text(self.label.clone())
            .font_size(t.text.xs.size)
            .weight(if self.weight_strong {
                t.text.weight.semibold
            } else {
                t.text.weight.medium
            })
            .color(ink)
            .wrap(false);
        pill = pill.child(match (&self.key, self.roll) {
            // The words in a window one line tall, keyed by what they say.
            (Some(k), Some(up)) => {
                let dy = if up { 8.0 } else { -8.0 };
                el().h(t.text.xs.size + 4.0).clip().center().child(
                    words
                        .key(format!("{k}:words:{}", self.label))
                        .enter(Transition::fade(pop_spring()).offset(0.0, dy))
                        .exit(Transition::fade(quick(t)).offset(0.0, -dy)),
                )
            }
            _ => words,
        });
        if let Some(det) = self.detail {
            pill = pill.child(
                text(det)
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(c.text_muted),
            );
        }
        if self.announce {
            pill = pill.child(
                icon(Builtin::ArrowRight)
                    .size(self.size.glyph())
                    .color(ink)
                    .el()
                    .a11y_hidden(true)
                    .shrink(0.0),
            );
        }
        let still = self.expanded.is_some();
        let press = move |pill: El<S>, label: String, f: Action<S>| {
            let pill = pill
                .role(Role::Button)
                .label(label)
                .hover_fill(hover_surface(t, fill))
                .pressed_fill(held(t));
            let pill = if still {
                pill.animate(quick(t))
            } else {
                pill.press(t, Press::Standard)
            };
            pressable(t, pill.on_press_with(move |s, a| f(s, a)), false)
        };
        if let Some(remove) = self.on_remove {
            let name = format!("Remove {}", self.label);
            if self.press_to_remove {
                return press(
                    pill.child(
                        icon(Builtin::Close)
                            .size(self.size.glyph() - 1.0)
                            .color(c.text_muted)
                            .el(),
                    ),
                    name,
                    remove,
                );
            }
            let mut rm = el()
                .key(rm_key)
                .role(Role::Button)
                .label(name)
                .size(side, side)
                .shrink(0.0)
                .center()
                .press(t, Press::Compact)
                .animate(snappy(t));
            let x = |color: Color| {
                icon(Builtin::Close)
                    .size(rm_nest.inner(self.size.height()) - 6.0)
                    .color(color)
                    .el()
            };
            rm = if boxed {
                // Room for a box concentric with the tag: it lights under the pointer.
                rm.radius(rm_r)
                    .fill(Color::TRANSPARENT)
                    .hover_fill(hover(t))
                    .pressed_fill(held(t))
                    .child(x(ink))
            } else {
                // A box this square in a tag this square would read as a second tag: the ×,
                // in the tag's ink, comes up to full strength instead.
                rm.child(x(ink.with_alpha(ink.a * 0.7))).child(
                    row()
                        .absolute()
                        .start(0.0)
                        .end(0.0)
                        .top(0.0)
                        .bottom(0.0)
                        .center()
                        .show_on_hover()
                        .animate(quick(t))
                        .child(x(ink)),
                )
            };
            let mut rm = pressable(t, rm.on_press_with(move |s, a| remove(s, a)), false);
            if !boxed {
                rm = rm.focus_ring(Color::TRANSPARENT);
            }
            pill = pill.child(rm);
            return pill;
        }
        if let Some(f) = self.on_press {
            let mut b = press(pill, self.label, f);
            if self.announce {
                b = b.role(Role::Link);
            }
            if let Some(on) = self.selected {
                b = b.checked(on);
            }
            if let Some(open) = self.expanded {
                b = b.expanded(open);
            }
            return b;
        }
        pill
    }
}

/// How high a tag, and any chip, is inside a field: as a button of the field is.
pub(crate) fn in_field_height(t: &weft::Theme) -> f32 {
    InputSize::Medium.action().resolved_height(t)
}

/// "+3" after the tags a field shows: how many more it holds, an [`Inset::GAP`] clear of the
/// last tag's box.
pub(crate) fn more_in_field<S>(cx: &Cx, key: String, n: usize) -> El<S> {
    let t = cx.theme();
    text(more_words(cx, n))
        .key(key)
        .margin_start(1.0)
        .font_size(crate::look::input_font_size(t))
        .weight(t.text.weight.medium)
        .tabular_nums()
        .color(t.colors.text_muted)
}

/// A count on the corner of a picture (unread mail on a bell): white on the solid danger fill,
/// in a ring of `ring`, the surface it sits on, so it stands off the picture. Absolute; the
/// caller places it. Tools do not hear it: the thing it marks says the count in its name.
pub(crate) fn corner_count<S: 'static>(
    cx: &Cx,
    key: String,
    n: u32,
    size: TagSize,
    ring: Color,
) -> El<S> {
    let t = cx.theme();
    let h = size.height();
    let words = count_words(cx, n);
    let figure = text(words.clone())
        .font_size(size.glyph())
        .weight(t.text.weight.semibold)
        .color(Color::WHITE)
        .wrap(false);
    // It pops when it arrives, and a new number crosses over the old one in place.
    row()
        .key(format!("{key}:badge"))
        .enter(mark_enter())
        .exit(mark_exit(t))
        .absolute()
        .pad(2.0)
        .radius(t.radii.pill)
        .fill(ring)
        .a11y_hidden(true)
        .child(
            row()
                .h(h)
                .min_w(h)
                .shrink(0.0)
                .align(Align::Center)
                .justify(weft::Justify::Center)
                .pad_xy((h * 0.25).round(), 0.0)
                .radius(t.radii.pill)
                .fill(solid_danger_fill(t))
                .child(switch_in(
                    format!("{key}:count:{words}"),
                    Travel::Swap,
                    t,
                    figure,
                )),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workflow_state_defaults_are_distinct() {
        assert_eq!(WorkflowState::Open.tone(), Tone::Success);
        assert_eq!(WorkflowState::InProgress.tone(), Tone::Warning);
        assert_eq!(WorkflowState::Merged.tone(), Tone::Accent);
        assert_eq!(WorkflowState::Closed.tone(), Tone::Danger);
        assert_eq!(WorkflowState::Blocked.tone(), Tone::Danger);
        assert_eq!(WorkflowState::Draft.default_label(), "Draft");
        assert_eq!(WorkflowState::Merged.icon(), Builtin::GitFork);
    }

    #[test]
    fn workflow_tag_carries_state_defaults() {
        let b: Tag<()> = Tag::workflow(WorkflowState::InProgress)
            .size(TagSize::Small)
            .label("Running");
        assert_eq!(b.label, "Running");
        assert_eq!(b.tone, Tone::Warning);
        assert_eq!(b.glyph, Some(Builtin::Clock));
        assert_eq!(b.size, TagSize::Small);
        assert!(b.status_role);
    }
}
