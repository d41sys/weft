//! What the parts share of the look: every value comes from the theme.

use std::rc::Rc;

use weft::motion::{Motion, Transition};
use weft::{
    Act, Align, Builtin, Cap, Color, ColorExt, ControlShape, Cross, Cursor, Cx, Direction, El,
    Family, Join, Justify, Key, Path, Point, Rect, Repeat, Side, Theme, col, el, icon, path, row,
    text,
};

use crate::choice::Tone;

/// How far a standalone pressable sinks while it is held ([`Pressing::press`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    /// A button, a pill, a tag, a trigger: `0.97`.
    Standard,
    /// A small square (an icon button, a switch, a checkbox): `0.95`, the Toolbar's press.
    Compact,
    /// A large card or tile: `0.99`.
    Card,
}

impl Press {
    /// The scale a held element is drawn at, about its centre.
    pub const fn scale(self) -> f32 {
        match self {
            Press::Standard => 0.97,
            Press::Compact => 0.95,
            Press::Card => 0.99,
        }
    }
}

/// The one press feedback of the kit, the Toolbar's: held, the element sinks to the scale of
/// its [`Press`] over the theme's quick time, and comes back when it is let go. For a thing
/// pressed on its own (a button, a tag, a card, a cell). Never for a row that opens a section
/// or sits in a menu, a list or a tree: a [`Disclosure`](crate::Disclosure), an
/// [`OptionRow`](crate::OptionRow), a tree item. Those only highlight, and an expandable moves
/// with [`disclosure_body`].
pub trait Pressing {
    /// Sinks the element as `kind` says while it is held. It sets the element's `animate` to the
    /// quick time, so an `animate` that the element needs to be other goes after it.
    fn press(self, t: &Theme, kind: Press) -> Self;

    /// Sinks the element as `kind` says while it is held, and sets no `animate`: for a handle
    /// the pointer drags (a gradient stop, an event on a calendar), whose place has to follow
    /// the pointer at once rather than ease after it, and for an element whose motion is the
    /// app's (a custom trigger).
    fn press_in_place(self, kind: Press) -> Self;
}

impl<S> Pressing for El<S> {
    fn press(self, t: &Theme, kind: Press) -> Self {
        self.pressed_scale(kind.scale()).animate(quick(t))
    }

    fn press_in_place(self, kind: Press) -> Self {
        self.pressed_scale(kind.scale())
    }
}

/// Canonical floating overlay border color (`line_strong` in dark, `line` in light).
pub(crate) fn overlay_border(t: &Theme) -> Color {
    if t.scheme.is_dark() {
        t.colors.line_strong
    } else {
        t.colors.line
    }
}

/// The corner of every floating surface: a menu panel's, a popover's, a picker's. It is the
/// frame of the kit's one inset ([`Inset::of`]), so the rows a menu holds at that inset are
/// concentric with it, and a floating surface rounds like a field or a bar.
pub(crate) fn overlay_radius(t: &Theme) -> f32 {
    Inset::of(t).outer()
}

/// Applies the canonical floating overlay surface (`c.raised`, theme overlay border,
/// [`overlay_radius`], and standard popover enter/exit transitions). What sits inside takes its
/// corners from the surface's by [`Inset`].
pub(crate) fn overlay_surface<S>(t: &Theme, el: El<S>) -> El<S> {
    el.fill(t.colors.raised)
        .border(1.0, overlay_border(t))
        .radius(overlay_radius(t))
        .enter(popover_enter(t))
        .exit(popover_exit(t))
}

/// The row of a confirmation's buttons (a dialog's, a popover's): at the end of its line, a
/// small step apart, the one that confirms last.
pub(crate) fn action_row<S>(t: &Theme, actions: impl IntoIterator<Item = El<S>>) -> El<S> {
    row()
        .w_full()
        .justify(Justify::End)
        .align(Align::Center)
        .gap(t.spacing.s2)
        .children(actions)
}

/// The chevron of everything that opens and closes, the [`Nav`](crate::Nav) group's:
/// `Builtin::ChevronRight` turning `0° -> 90°` on [`slip_spring`].
pub(crate) fn disclosure_chevron<S>(open: bool, size: f32, color: Color) -> El<S> {
    icon(Builtin::ChevronRight)
        .size(size)
        .color(color)
        .el()
        .shrink(0.0)
        .rotate(if open { 90.0 } else { 0.0 })
        .animate(slip_spring())
}

/// The [`disclosure_chevron`] in `boxed`, a pressable box in a row whose own press does something
/// else (a tree of choices, a trace). The row is the one fill under the pointer, so the box takes
/// none: the chevron comes up to the full ink instead, which says it is a button of its own.
pub(crate) fn row_chevron<S>(t: &Theme, boxed: El<S>, open: bool) -> El<S> {
    boxed
        .child(disclosure_chevron(open, 12.0, t.colors.text_muted))
        .child(
            row()
                .absolute()
                .start(0.0)
                .end(0.0)
                .top(0.0)
                .bottom(0.0)
                .center()
                .show_on_hover()
                .animate(quick(t))
                .child(disclosure_chevron(open, 12.0, t.colors.text_strong)),
        )
}

/// The one expand and collapse of the kit, the [`Nav`](crate::Nav) group's: a clipped wrapper
/// keyed `<key>:wrap` whose height eases on [`expand_spring`] (what is below moves with it),
/// and while open (`Some`) the `body`, keyed `<key>:body`, which slips in from 4 px up as it
/// fades in and fades back up as it goes. Every section that opens and closes is drawn through
/// it, or through [`expand_body`] when its parts have keys of their own. A closed section's body
/// is `None`, so a caller does not build what it would not show.
pub(crate) fn disclosure_body<S>(key: impl Into<Key>, t: &Theme, body: Option<El<S>>) -> El<S> {
    let key = key.into();
    expand_body(
        col().key(format!("{key}:wrap")).w_full(),
        body.map(|body| body.key(format!("{key}:body"))),
        t,
    )
}

/// [`disclosure_body`] for parts the caller keys: `wrap` (keyed, and laid out from its top)
/// clips and eases its height, and `body`, shown while it is `Some`, slips in and out.
pub(crate) fn expand_body<S>(wrap: El<S>, body: Option<El<S>>, t: &Theme) -> El<S> {
    let wrap = eased_height(wrap.clip());
    match body {
        Some(body) => wrap.child(body.enter(reveal_slip(-4.0)).exit(collapse_exit(t))),
        None => wrap,
    }
}

/// A box whose height eases to what its content asks for on [`expand_spring`], the motion of
/// [`disclosure_body`], for content that grows or shrinks in place without a section that
/// opens (a code block shown whole, a stack of alerts, a form that becomes its result). The
/// box must be keyed or stay at its place in the tree.
pub(crate) fn eased_height<S>(e: El<S>) -> El<S> {
    e.ease_height(expand_spring())
}

/// [`eased_height`] along the width: a box whose width eases to what it asks for on
/// [`expand_spring`] (its own `w`, or what its content takes up), and what is after it in its
/// row moves with it. What is in it is laid out at the width it is held to, so give what must
/// not reflow a width of its own (a pane that becomes a rail). The box must be keyed or stay
/// at its place in the tree.
pub(crate) fn eased_width<S>(e: El<S>) -> El<S> {
    e.ease_width(expand_spring())
}

/// [`expand_body`] along a row: `wrap` (keyed) eases its width, clipping what is in it while it
/// is on its way (at rest it does not, so the focus rings of what is in it show whole), and
/// `body`, shown while it is `Some`, slips in from 4 px toward the start as it fades in and
/// slips back as it goes (the tabs of a group in a strip that folds).
pub(crate) fn expand_along<S>(wrap: El<S>, body: Option<El<S>>, t: &Theme) -> El<S> {
    let wrap = eased_width(wrap);
    match body {
        Some(body) => wrap.child(
            body.enter(
                Transition::fade(expand_spring())
                    .offset(-4.0, 0.0)
                    .along_line(),
            )
            .exit(Transition::fade(quick(t)).offset(-4.0, 0.0).along_line()),
        ),
        None => wrap,
    }
}

/// A row of a flat list that opens and closes its rows in place (a [`Tree`](crate::Tree)): it
/// moves to its place on [`expand_spring`], so the rows below an opened item slide down to make
/// room as [`disclosure_body`] pushes what is below it. A row shown because an item above it
/// was just opened starts `unfold` px up, in the place of the item's first row (never over the
/// item, so a press on the item still reaches it), and fades in on the same spring: the rows
/// unfold in order and never cross the ones sliding down.
pub(crate) fn expand_row<S>(row: El<S>, unfold: Option<f32>) -> El<S> {
    let row = row.animate(expand_spring());
    match unfold {
        Some(dy) => row.enter(Transition::fade(expand_spring()).offset(0.0, -dy)),
        None => row,
    }
}

/// The one rule for a button, pill or cell nested in a framed container (a field's trailing
/// button, a segment in its track, a menu in its bar, a send button in its composer): it sits
/// [`Inset::gap`] px in from the frame's outer edge, its line included, on every side it is
/// near (top, bottom, start and end), and the frame's corners are the nested element's
/// [`Inset::radius`] plus that gap ([`Inset::outer`]), so the two curves share a centre and the
/// inner one keeps a real radius.
///
/// The kit nests at one gap, [`Inset::GAP`], everywhere: a frame takes its radius and its
/// height from what it holds ([`Inset::of`], [`Inset::around`]), never the other way round.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Inset {
    /// From the frame's outer edge, its line included, to the nested element, on every side.
    pub gap: f32,
    /// The corner radius of the nested element.
    pub radius: f32,
}

impl Inset {
    /// The gap of every nested bar, track, group and field: from the frame's outer edge, its
    /// line included, to what it holds.
    pub const GAP: f32 = 4.0;

    /// The kit's nesting: a box rounded by the theme's small radius, [`Inset::GAP`] in from a
    /// frame rounded by [`Inset::outer`].
    pub fn of(t: &Theme) -> Inset {
        Inset::around(t.radii.small)
    }

    /// Nesting for pill-eligible controls (buttons, single-line inputs, segmented tracks):
    /// switches to [`Radii::pill`](weft::Radii::pill) when `allow_pill` is true and the theme's
    /// `control_shape` is [`ControlShape::Pill`], otherwise matches [`Inset::of`].
    pub fn control(t: &Theme, allow_pill: bool) -> Inset {
        if allow_pill && t.control_shape == ControlShape::Pill {
            Inset::around(t.radii.pill)
        } else {
            Inset::of(t)
        }
    }

    /// A box rounded by `radius` (half its height for a pill), [`Inset::GAP`] in from its frame.
    pub const fn around(radius: f32) -> Inset {
        Inset {
            gap: Inset::GAP,
            radius,
        }
    }

    /// A box `gap` px in from a frame whose corners something else fixes (an overlay's
    /// surface): the frame's radius less the gap, so the two stay concentric. Prefer
    /// [`Inset::of`], which keeps the inner radius real.
    pub fn at(frame_r: f32, gap: f32) -> Inset {
        Inset {
            gap,
            radius: (frame_r - gap).max(0.0),
        }
    }

    /// The corner radius of the frame: the nested element's plus the gap. A square element
    /// (a theme with no rounding) sits in a square frame.
    pub fn outer(self) -> f32 {
        if self.radius > 0.0 {
            self.radius + self.gap
        } else {
            0.0
        }
    }

    /// The height of a frame that holds an element `inner` px high.
    pub fn frame(self, inner: f32) -> f32 {
        inner + 2.0 * self.gap
    }

    /// The height of what fills a frame `frame` px high.
    pub fn inner(self, frame: f32) -> f32 {
        (frame - 2.0 * self.gap).max(0.0)
    }

    /// The padding a frame with a `line` px line puts inside it, so what it holds sits at the
    /// gap; nested siblings sit this far apart, so the room round each is the same.
    pub fn pad(self, line: f32) -> f32 {
        (self.gap - line).max(0.0)
    }
}

/// The mark of what is chosen in a row of items (the pill of a segmented control, the line
/// under a tab, the bar beside a nav link), drawn inside the chosen item only. It slides and
/// stretches from the item it left to the one it is in on [`slip_spring`]: every mark given the
/// same `group` is one mark on the screen (`El::shared`). `group` names the whole strip, as
/// `<strip key>:mark`; the mark's own key can name the item.
pub fn selection_mark<S>(group: impl Into<Key>, mark: El<S>) -> El<S> {
    mark.shared(group).animate(slip_spring())
}

/// Which way a selection went, for [`switch_in`]: the new content comes in from that side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Travel {
    /// No side: it rises 5 px as it fades in (a tab panel).
    #[default]
    Fade,
    /// To a later item: it comes from the end side.
    Forward,
    /// To an earlier item: it comes from the start side.
    Back,
    /// No side, between the levels of one thing (a calendar's days, months and years): it
    /// grows in from a little smaller as it fades in.
    Zoom,
    /// In place, words for words (Save, Saved): the old ones leave upward as the new ones rise,
    /// both a little out of focus, so the eye reads one thing changing.
    Swap,
    /// In place, a glyph for a glyph (play, pause): the old one shrinks out of focus as the new
    /// one grows into it.
    Icon,
}

impl Travel {
    /// The way from item `from` to item `to`; [`Travel::Fade`] when there was none before or it
    /// is the same.
    pub fn between(from: Option<usize>, to: usize) -> Travel {
        match from {
            Some(f) if to > f => Travel::Forward,
            Some(f) if to < f => Travel::Back,
            _ => Travel::Fade,
        }
    }
}

/// The one switch of the kit: content that takes the place of other content when a selection
/// changes (a tab panel, a slide, a step). Give it a `key` of its own per selection, as
/// `<panel>:<selected id>`: the new content slips in from the side `travel` says (mirrored where
/// the layout runs right to left) while the content it replaces fades out where it was.
pub fn switch_in<S>(key: impl Into<Key>, travel: Travel, t: &Theme, content: El<S>) -> El<S> {
    let enter = match travel {
        Travel::Fade => reveal_slip(5.0),
        Travel::Forward => Transition::fade(expand_spring())
            .offset(24.0, 0.0)
            .along_line()
            .scale(0.98),
        Travel::Back => Transition::fade(expand_spring())
            .offset(-24.0, 0.0)
            .along_line()
            .scale(0.98),
        Travel::Zoom => Transition::fade(expand_spring()).scale(0.94),
        Travel::Swap => Transition::fade(slip_spring()).offset(0.0, 4.0).blur(2.0),
        Travel::Icon => Transition::fade(slip_spring()).scale(0.4).blur(2.0),
    };
    let exit = match travel {
        Travel::Swap => Transition::fade(quick(t)).offset(0.0, -4.0).blur(2.0),
        Travel::Icon => Transition::fade(quick(t)).scale(0.4).blur(2.0),
        _ => Transition::fade(quick(t)).scale(0.98),
    };
    content.key(key).enter(enter).exit(exit)
}

/// What a part tells the app: the state, the window, and what happened.
pub(crate) type Handler<S, T> = Rc<dyn Fn(&mut S, &mut Act, T)>;

/// What a part runs when it is pressed.
pub(crate) type Action<S> = Rc<dyn Fn(&mut S, &mut Act)>;

/// Translucent hover veil for transparent / ghost controls (rows, icon buttons, tabs, menus).
/// Composites cleanly over any parent surface (`page`, `raised`, `sunken`, `overlay`) so hover
/// never duplicates the background color.
pub fn hover_veil(t: &Theme) -> Color {
    hover(t)
}

/// Translucent hover veil for transparent / ghost controls (rows, icon buttons, tabs, menus).
/// Composites cleanly over any parent surface (`page`, `raised`, `sunken`, `overlay`) so hover
/// never duplicates the background color.
pub(crate) fn hover(t: &Theme) -> Color {
    if t.scheme.is_dark() {
        Color::WHITE.with_alpha(0.07)
    } else {
        Color::BLACK.with_alpha(0.05)
    }
}

/// Translucent pressed veil for transparent / ghost controls.
pub(crate) fn held(t: &Theme) -> Color {
    if t.scheme.is_dark() {
        Color::WHITE.with_alpha(0.13)
    } else {
        Color::BLACK.with_alpha(0.10)
    }
}

/// Translucent active/selected fill for list, sidebar, tab, and menu items.
/// Clearly stronger than [`hover`] and distinct on every parent surface.
pub(crate) fn selected_fill(t: &Theme) -> Color {
    if t.scheme.is_dark() {
        Color::WHITE.with_alpha(0.11)
    } else {
        Color::BLACK.with_alpha(0.085)
    }
}

/// Hover fill for an already-selected item (steps noticeably above [`selected_fill`]).
pub(crate) fn hover_selected(t: &Theme) -> Color {
    if t.scheme.is_dark() {
        Color::WHITE.with_alpha(0.15)
    } else {
        Color::BLACK.with_alpha(0.115)
    }
}

/// Opaque hover fill shifted cleanly away from an opaque resting `base` surface (`c.raised`,
/// `c.sunken`, `c.overlay`, etc.) so hover never duplicates the resting fill or swallows child
/// badges and dividers.
pub(crate) fn hover_surface(t: &Theme, base: Color) -> Color {
    if t.scheme.is_dark() {
        base.mix(Color::WHITE, 0.065)
    } else {
        base.mix(Color::BLACK, 0.055)
    }
}

/// Opaque pressed fill shifted cleanly further than [`hover_surface`] from an opaque `base`.
pub(crate) fn held_surface(t: &Theme, base: Color) -> Color {
    if t.scheme.is_dark() {
        base.mix(Color::WHITE, 0.12)
    } else {
        base.mix(Color::BLACK, 0.10)
    }
}

/// Returns the theme's text scale factor relative to the `13.0 px` baseline `sm` token,
/// clamped to `[0.5, 4.0]` with a `1.0` fallback for non-finite or non-positive sizes.
pub(crate) fn text_scale(t: &Theme) -> f32 {
    let s = t.text.sm.size / 13.0;
    if s.is_finite() && s > 0.0 {
        s.clamp(0.5, 4.0)
    } else {
        1.0
    }
}

/// Scales a `1.0x` pixel font size proportionally with [`Theme::with_text_scale`] (relative to
/// the `13.0 px` baseline `sm` token) so widgets honor WCAG 2.2 SC 1.4.4 with zero 1.0x drift.
pub(crate) fn scaled(t: &Theme, px: f32) -> f32 {
    if !px.is_finite() || px <= 0.0 {
        return 0.0;
    }
    px * text_scale(t)
}

/// Crisp input typography size inside text boxes, pickers, steppers, and editable fields
/// (`12 px` on the default `13 px` `sm` scale — 1–2 px tighter than body copy).
pub(crate) fn input_font_size(t: &Theme) -> f32 {
    (t.text.sm.size - 1.0).max(11.0)
}

/// The line of an empty box or dot that is ticked (a checkbox, a radio button, the mark of a
/// choice card). The line is all there is to see of it, so it stands 3:1 from the surface it is
/// on (WCAG 2.2 SC 1.4.11), where a field's quieter [`control_border`] has words in it.
pub(crate) fn mark_border(t: &Theme) -> Color {
    t.colors.text_faint
}

/// Resting border for the other form controls (`Switch`, inputs): `line_strong` in both light
/// and dark schemes — a grey line one step firmer than a card's `line`, without glaring white
/// edges on dark surfaces.
pub(crate) fn control_border(t: &Theme) -> Color {
    t.colors.line_strong
}

/// The border of a form control under the pointer (or pressed into): one step deeper than
/// [`control_border`], at the same width.
pub(crate) fn control_border_hover(t: &Theme) -> Color {
    if t.scheme.is_dark() {
        t.colors.line_strong.mix(t.colors.text_faint, 0.45)
    } else {
        t.colors.text_faint
    }
}

/// The line round a field's frame, the kit's one field focus: while selected/focused, the line
/// is the primary (`accent`) colour — 2 px at once when reached from the keyboard (`ring`), 1 px
/// when pressed into or typed in. When `inner_focus` is set (an OTP cell or a date segment that
/// shows focus inside the frame), the frame keeps a deeper grey line instead of the accent. Under
/// the pointer at rest, the line deepens one grey step. An `invalid` value keeps the danger line
/// in every state. The extra width of the ring is taken from the frame's padding
/// ([`FieldLine::give`]), so nothing inside moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FieldLine {
    color: Color,
    width: f32,
    ring: bool,
    hover: Option<Color>,
    eased: bool,
}

impl FieldLine {
    /// The line of a field that is `live` (not disabled).
    pub(crate) fn new(
        t: &Theme,
        live: bool,
        focused: bool,
        ring: bool,
        inner_focus: bool,
        invalid: bool,
    ) -> Self {
        let ring = ring && live && !inner_focus;
        let selected = live && focused && !inner_focus;
        let deep = control_border_hover(t);
        let (color, width) = if invalid {
            (t.colors.danger, if ring { 2.0 } else { 1.0 })
        } else if ring {
            (t.colors.accent, 2.0)
        } else if selected {
            (t.colors.accent, 1.0)
        } else if live && focused {
            (deep, 1.0)
        } else {
            (control_border(t), 1.0)
        };
        FieldLine {
            color,
            width,
            ring,
            hover: (live && !invalid && !ring && !selected).then_some(deep),
            eased: true,
        }
    }

    /// The line changes colour in one step: for a frame whose size moves on its own motion
    /// (a box that eases to its height), which an `animate` would make trail its content.
    pub(crate) fn stepped(mut self) -> Self {
        self.eased = false;
        self
    }

    /// What the line takes from the frame's padding past one pixel.
    pub(crate) fn give(self) -> f32 {
        self.width - 1.0
    }

    /// `frame` with the line: the ring arrives at once, the other lines ease between colours
    /// unless [`FieldLine::stepped`].
    pub(crate) fn on<S>(self, t: &Theme, frame: El<S>) -> El<S> {
        let mut frame = frame.border(self.width, self.color);
        if self.eased && !self.ring {
            frame = frame.animate(quick(t));
        }
        match self.hover {
            Some(deep) => frame.hover_border(deep),
            None => frame,
        }
    }
}

/// Hidden characters as `count` drawn dots `size` px across in `ink`. A font's bullet sits on its
/// baseline, below the middle of the line; these sit on the middle, level with an icon or a
/// caret beside them.
pub fn mask_dots<S>(t: &Theme, count: usize, size: f32, ink: Color) -> El<S> {
    let dot = || {
        weft::el()
            .size(size, size)
            .shrink(0.0)
            .radius(t.radii.pill)
            .fill(ink)
    };
    (0..count).fold(
        weft::row()
            .gap((size * 0.6).round())
            .align(weft::Align::Center)
            .shrink(0.0),
        |dots, _| dots.child(dot()),
    )
}

/// Normalized `(ox, oy)` transform origin on the overlay edge facing its anchor trigger.
pub(crate) fn origin_for(side: Side, cross: Cross, rtl: bool) -> (f32, f32) {
    let cross_t = match cross {
        Cross::Start => 0.15,
        Cross::Center => 0.5,
        Cross::End => 0.85,
    };
    let resolved = match (side, rtl) {
        (Side::Start, false) | (Side::End, true) => Side::Left,
        (Side::End, false) | (Side::Start, true) => Side::Right,
        (s, _) => s,
    };
    match resolved {
        Side::Bottom => (if rtl { 1.0 - cross_t } else { cross_t }, 0.0),
        Side::Top => (if rtl { 1.0 - cross_t } else { cross_t }, 1.0),
        Side::Right => (0.0, cross_t),
        Side::Left => (1.0, cross_t),
        Side::Start | Side::End => unreachable!(),
    }
}

/// How an anchored surface (a menu, a popover, a tooltip with a card) comes in: it fades and
/// grows from 97 % about the point of its edge that faces its trigger (`transform_origin`).
pub(crate) fn grow_enter(t: &Theme) -> Transition {
    popover_enter(t).scale(0.97)
}

/// How an anchored surface goes: a quick fade, hardly shrinking.
pub(crate) fn grow_exit(t: &Theme) -> Transition {
    popover_exit(t).scale(0.99)
}

/// Applies origin-aware transform pivot, [`grow_enter`] and [`grow_exit`] to an anchored
/// overlay, so it grows from its trigger's side.
pub(crate) fn overlay_origin<S>(cx: &Cx, el: El<S>, side: Side, cross: Cross) -> El<S> {
    let t = cx.theme();
    let rtl = cx.direction() == Some(Direction::Rtl);
    let (ox, oy) = origin_for(side, cross, rtl);
    el.transform_origin(ox, oy)
        .enter(grow_enter(t))
        .exit(grow_exit(t))
}

/// Work shorter than this shows no sign of being busy, in seconds.
pub(crate) const BUSY_WAIT: f32 = 0.15;

/// How what is at rest in a slot and what stands in for it while at work (a label and a
/// spinner) change places: after [`BUSY_WAIT`] on the way in, at once on the way back.
pub(crate) fn busy_motion(t: &Theme, busy: bool) -> Motion {
    if busy {
        quick(t).delay(BUSY_WAIT)
    } else {
        quick(t)
    }
}

/// `el`, drawn while `shown` and otherwise faded, a little small and out of focus, with the
/// motion [`busy_motion`] gives: one side of the cross between a button's words and its
/// spinner. It keeps its place either way. The motion is on a box around `el`, keyed `key`, so
/// that the words in it still take a new size (a larger text scale) at once.
pub(crate) fn busy_face<S>(
    t: &Theme,
    key: impl Into<Key>,
    busy: bool,
    shown: bool,
    el: El<S>,
) -> El<S> {
    row()
        .key(key)
        .shrink(0.0)
        .center()
        .child(el)
        .opacity(if shown { 1.0 } else { 0.0 })
        .scale(if shown { 1.0 } else { 0.8 })
        .blur(if shown { 0.0 } else { 2.0 })
        .animate(busy_motion(t, busy))
}

/// How a spinner comes over what it stands in for: after [`BUSY_WAIT`], growing into place.
pub(crate) fn busy_enter(t: &Theme) -> Transition {
    Transition::fade(busy_motion(t, true)).scale(0.8).blur(2.0)
}

/// How a spinner leaves once the work is done.
pub(crate) fn busy_exit(t: &Theme) -> Transition {
    Transition::fade(quick(t)).scale(0.8).blur(2.0)
}

/// How a choice's mark (a radio's dot, a checkbox's dash, a badge) lands: it pops in.
pub(crate) fn mark_enter() -> Transition {
    Transition::fade(pop_spring()).scale(0.45)
}

/// How a choice's mark goes: quickly, with no bounce, so only the new choice draws the eye.
pub(crate) fn mark_exit(t: &Theme) -> Transition {
    Transition::fade(quick(t)).scale(0.6)
}

/// How a check comes: its line is drawn from the short arm to the end of the long one.
pub(crate) fn check_enter(t: &Theme) -> Transition {
    Transition::fade(Motion::ease(t.motion.normal)).draw(0.0)
}

/// The kit's check as a line that draws itself in ([`check_enter`]) when it comes after the
/// first frame: the same shape as [`Builtin::Check`], `size` px square. It needs a `key`.
pub(crate) fn drawn_check<S>(t: &Theme, key: impl Into<Key>, size: f32, color: Color) -> El<S> {
    let mut check = Path::new();
    check
        .move_to(Point::new(5.0, 13.0))
        .line_to(Point::new(9.0, 17.0))
        .line_to(Point::new(19.0, 7.0));
    path(check)
        .key(key)
        .view_box(Rect::new(0.0, 0.0, 24.0, 24.0))
        .size(size, size)
        .shrink(0.0)
        .path_stroke(color, 1.5)
        .stroke_cap(Cap::Round)
        .stroke_join(Join::Round)
        .enter(check_enter(t))
        .exit(mark_exit(t))
}

/// How a skeleton goes as its content comes: it fades off over it through a small blur, so the
/// two cross in the same spot. The content itself has no entrance, which would play each time
/// it was shown.
pub(crate) fn loaded_exit(t: &Theme) -> Transition {
    Transition::fade(quick(t)).blur(2.0)
}

/// Cascaded spring entrance for list items, cards, and metric tiles: rises 6 px and fades in
/// with a tight ~30 ms stagger (capped at 8 steps so long lists stay responsive).
pub fn stagger_enter(t: &Theme, index: usize) -> Transition {
    let delay = (t.motion.fast * 0.25).clamp(0.02, 0.04) * index.min(8) as f32;
    Transition::fade(expand_spring().delay(delay))
        .offset(0.0, 6.0)
        .scale(0.98)
}

/// Fade entrance for popovers, menus and tooltips. Fade only: an anchored surface opens where it
/// will stay, so a menu's rows never move under the pointer that opened it.
pub fn popover_enter(t: &Theme) -> Transition {
    Transition::fade(quick(t))
}

/// Fade exit for popovers, menus and tooltips; it leaves in place, as it entered.
pub fn popover_exit(t: &Theme) -> Transition {
    Transition::fade(quick(t))
}

/// Modal dialog zoom-in + fade entrance, in step with its dim. Not the gentle spring: it starts
/// slowly, which reads as a delay after the press.
pub(crate) fn dialog_enter(t: &Theme) -> Transition {
    Transition::fade(Motion::ease(t.motion.normal))
        .scale(0.95)
        .offset(0.0, 6.0)
}

/// Modal dialog zoom-out + fade exit.
pub(crate) fn dialog_exit(t: &Theme) -> Transition {
    Transition::fade(quick(t)).scale(0.95)
}

/// Crisp physical spring for gliding pill indicators, tabs, sliders, and rotating chevrons.
pub(crate) fn slip_spring() -> Motion {
    Motion::spring_bouncy(0.19, 0.02)
}

/// Tactile physical spring for switch thumbs (tight deceleration, never overshoots track).
pub(crate) fn switch_spring() -> Motion {
    Motion::spring_bouncy(0.18, 0.04)
}

/// Critically damped zero-overshoot spring for smooth `ease_height` expand/collapse animations.
pub(crate) fn expand_spring() -> Motion {
    Motion::spring_bouncy(0.24, 0.0)
}

/// Lively spring for checkmark, radio dot, and star pops.
pub(crate) fn pop_spring() -> Motion {
    Motion::spring_bouncy(0.20, 0.22)
}

/// Smooth slip-and-fade entrance for tab panels, pages, and collapsible reveals.
pub(crate) fn reveal_slip(dy: f32) -> Transition {
    Transition::fade(Motion::spring_bouncy(0.22, 0.0)).offset(0.0, dy)
}

/// How a chart's line comes in: drawn from its start in 240 ms, `order` lines a little later
/// each.
pub(crate) fn draw_in(t: &Theme, order: usize) -> Transition {
    Transition::new(drawing_in(t, order)).draw(0.0)
}

/// How long the `order`-th line of a chart takes to draw itself in (`draw_in`).
fn drawing_in(t: &Theme, order: usize) -> Motion {
    Motion::ease(0.24 + t.motion.fast * 0.5 * order.min(6) as f32)
}

/// How a mark at the end of the `order`-th line that draws itself in (`draw_in`) comes in: it
/// fades in over the same time, so it is there as the line reaches it.
pub(crate) fn lands_with_line(t: &Theme, order: usize) -> Transition {
    Transition::fade(drawing_in(t, order))
}

/// How a mark of a sequence comes in (a chart's bar, a timeline's entry): it fades in from
/// `(dx, dy)` away, where it grows from, and the `order`-th mark settles a little after the one
/// before, so a row of bars sweeps in.
pub(crate) fn mark_in(t: &Theme, order: usize, dx: f32, dy: f32) -> Transition {
    Transition::fade(Motion::ease(
        t.motion.normal * 1.5 + t.motion.fast * 0.5 * order.min(16) as f32,
    ))
    .offset(dx, dy)
}

/// Crisp exit transition paired with [`reveal_slip`] for switching & collapsing panels.
pub(crate) fn collapse_exit(t: &Theme) -> Transition {
    Transition::fade(Motion::ease(t.motion.fast)).offset(0.0, -4.0)
}

/// How a notice (a toast, an alert of a stack) comes in: it fades in a little small, `dy` away
/// from its place on the side it comes from, and settles on the gentle spring. Pair it with
/// [`notice_exit`] and `animate(gentle(t))`, so the others glide into the room it makes or leaves.
pub(crate) fn notice_enter(t: &Theme, dy: f32) -> Transition {
    Transition::fade(gentle(t)).scale(0.96).offset(0.0, dy)
}

/// How a notice goes: quickly, a little small, half of `dy` toward the side it came from.
pub(crate) fn notice_exit(t: &Theme, dy: f32) -> Transition {
    Transition::fade(quick(t)).scale(0.96).offset(0.0, dy * 0.5)
}

/// How a colour or a place changes: over the theme's quick time (reduced motion shortens it).
pub(crate) fn quick(t: &Theme) -> Motion {
    Motion::ease(t.motion.fast)
}

/// Interruptible snappy spring for interactive controls (toggles, tabs, segments, sliders).
pub(crate) fn snappy(t: &Theme) -> Motion {
    t.motion.spring_snappy.into()
}

/// Interruptible gentle spring for panels, progress bars, sheets, dialogs and toasts.
pub(crate) fn gentle(t: &Theme) -> Motion {
    t.motion.spring_gentle.into()
}

/// Dialog/sheet scrim respecting the system's reduced-transparency preference.
pub(crate) fn scrim_for(cx: &Cx) -> Color {
    let t = cx.theme();
    let s = scrim(t);
    if cx.reduce_transparency() {
        t.colors.page.mix(s.with_alpha(1.0), (s.a * 1.4).min(0.85))
    } else {
        s
    }
}

/// A thing the pointer can press, the keyboard can reach, and that shows both.
pub(crate) fn pressable<S>(t: &Theme, e: El<S>, disabled: bool) -> El<S> {
    e.focusable()
        .focus_ring(t.colors.focus_ring)
        .cursor(if disabled {
            Cursor::NotAllowed
        } else {
            Cursor::Pointer
        })
        .disabled(disabled)
        .opacity(if disabled { 0.5 } else { 1.0 })
}

/// The colour a tone is drawn in.
pub(crate) fn tone_color(t: &Theme, tone: Tone) -> Color {
    let c = &t.colors;
    match tone {
        Tone::Neutral => c.text_muted,
        Tone::Accent => c.accent,
        Tone::Success => c.success,
        Tone::Warning => c.warning,
        Tone::Danger => c.danger,
    }
}

/// The text of a tone on its own tint: the tone moved towards the strong text colour until
/// it reads on either scheme.
pub fn tone_ink(t: &Theme, tone: Tone) -> Color {
    let base = tone_color(t, tone);
    if tone == Tone::Neutral {
        return t.colors.text_body;
    }
    base.mix(t.colors.text_strong, 0.55)
}

/// The part of a meter that nothing has filled: it shows how far the scale goes, so it stands
/// off the card in both schemes.
pub(crate) fn meter_track(t: &Theme) -> Color {
    if t.scheme.is_dark() {
        t.colors.line_strong
    } else {
        t.colors.line
    }
}

/// The text on a solid `fill`: near black or white, whichever stands out more.
pub(crate) fn ink_on_fill(fill: Color) -> Color {
    let dark = Color::hex(0x09090B);
    if fill.contrast(dark) >= fill.contrast(Color::WHITE) {
        dark
    } else {
        Color::WHITE
    }
}

/// A count as a badge writes it, in the digits of the window's language: the number, or `99+`
/// past 99.
pub(crate) fn count_words(cx: &Cx, n: u32) -> String {
    let words = cx.number(f64::from(n.min(99)), 0);
    if n > 99 { format!("{words}+") } else { words }
}

/// "+3": how many more there are than are shown, in the digits of the window's language.
pub(crate) fn more_words(cx: &Cx, n: usize) -> String {
    format!("+{}", cx.number(n as f64, 0))
}

/// High-contrast solid danger fill preserving `>= 4.5:1` WCAG 2.1 AA contrast with
/// [`Color::WHITE`] ink across all light and dark themes.
pub(crate) fn solid_danger_fill(t: &Theme) -> Color {
    if t.scheme.is_dark() {
        t.colors.danger.mix(Color::BLACK, 0.25)
    } else {
        t.colors.danger
    }
}

/// A solid success fill that [`Color::WHITE`] reads on in light themes, as it does on
/// [`solid_danger_fill`]; dark themes keep the bright green under dark ink. Take the ink from
/// [`ink_on_fill`].
pub(crate) fn solid_success_fill(t: &Theme) -> Color {
    if t.scheme.is_dark() {
        t.colors.success
    } else {
        t.colors.success.mix(Color::BLACK, 0.2)
    }
}

/// The solid fill of `tone` behind words or a picture in [`ink_on_fill`].
pub(crate) fn solid_fill(t: &Theme, tone: Tone) -> Color {
    match tone {
        Tone::Success => solid_success_fill(t),
        Tone::Danger => solid_danger_fill(t),
        tone => tone_color(t, tone),
    }
}

/// The faint wash of a tone behind its text.
pub(crate) fn tone_tint(t: &Theme, tone: Tone) -> Color {
    let base = tone_color(t, tone);
    let wash = if t.scheme.is_dark() { 0.18 } else { 0.10 };
    if tone == Tone::Neutral {
        if t.scheme.is_dark() {
            t.colors.overlay
        } else {
            t.colors.sunken
        }
    } else {
        base.with_alpha(wash)
    }
}

/// The dim behind a dialog or a sheet, from the theme's shadow: darker in dark mode, but not
/// black.
pub(crate) fn scrim(t: &Theme) -> Color {
    let s = t.shadows.high.color;
    s.with_alpha((s.a * 2.0).min(0.5))
}

/// The letters of `text` as a person counts them: a letter with its marks is one, and so is a
/// picture made of several characters.
pub(crate) fn graphemes(text: &str) -> impl Iterator<Item = &str> {
    let mut at = 0;
    std::iter::from_fn(move || {
        let from = at;
        at = weft::grapheme_after(text, from);
        (at > from).then(|| &text[from..at])
    })
}

/// `pct` as the whole percentage that is written: 100 only once all of it is there.
pub(crate) fn whole_percent(pct: f64) -> f64 {
    let whole = pct.round();
    if pct < 100.0 { whole.min(99.0) } else { whole }
}

/// `v` rounded to the step grid that starts at `min`, within `[min, max]`.
pub(crate) fn snap(v: f64, min: f64, max: f64, step: f64) -> f64 {
    let v = v.clamp(min, max);
    if step.is_nan() || step <= 0.0 {
        return v;
    }
    let n = ((v - min) / step).round();
    let snapped = (min + n * step).clamp(min, max);
    // Steps like 0.1 land on 0.30000000000000004: tidy what a person would not write.
    (snapped * 1e9).round() / 1e9
}

/// Words a soft band of light crosses over and over: the AI kit's "working on it" (a step being
/// thought through, the output of a tool while it runs, a reply that has not begun). The words
/// are drawn once, in `light` at about two thirds of its strength, and the band
/// (`El::text_sheen`) lights them to full as it passes, measured on the laid-out line; it moves
/// on the renderer's clock from the first frame, so the view does not run for it, and rests
/// before the start between passes.
/// One line, cut with an ellipsis where the box ends; under reduced motion the words are
/// still, in `light`.
pub(crate) fn shimmer_text<S>(
    cx: &Cx,
    key: Key,
    words: &str,
    family: Family,
    size: f32,
    weight: u16,
    light: Color,
) -> El<S> {
    let key = key.as_str();
    let line = text(words.to_string())
        .key(format!("{key}:words"))
        .family(family)
        .font_size(size)
        .weight(weight)
        .color(light)
        .max_lines(1);
    if cx.reduced_motion() || words.is_empty() {
        return col().key(key).min_w(0.0).child(line);
    }
    let band = (size * 5.0).max(40.0);
    // The pace is about even whatever the length: only how long a pass takes is guessed from
    // the words, never where the light is.
    let across = words.chars().count() as f32 * size * 0.55 + band;
    let secs = (across * 1.5 / 130.0).clamp(1.8, 4.5);
    col()
        .key(key)
        .min_w(0.0)
        .child(sheen(line, 0.65, band, secs))
}

/// `part` turning about its centre for ever, a whole turn every `secs`, on the renderer's clock:
/// no view runs for it. While `moves` is false (reduced motion) it is another part that holds
/// still, so the one that turns starts again when motion comes back.
pub(crate) fn turning<S>(part: El<S>, key: &str, secs: f32, clockwise: bool, moves: bool) -> El<S> {
    if !moves {
        return part.key(format!("{key}:still"));
    }
    part.key(key.to_string()).enter(
        Transition::new(Motion::linear(secs).repeat(Repeat::Forever, false)).turn(if clockwise {
            -360.0
        } else {
            360.0
        }),
    )
}

/// The breathing halo of what is live now, `side` px across: it swells from `from` of its size
/// and back on the renderer's clock, and holds still under reduced motion.
pub(crate) fn halo<S>(color: Color, side: f32, from: f32) -> El<S> {
    el().absolute()
        .start(0.0)
        .top(0.0)
        .size(side, side)
        .radius(side / 2.0)
        .fill(color.with_alpha(0.28))
        .enter(
            Transition::new(Motion::ease(0.9).repeat(Repeat::Forever, true))
                .scale(from)
                .opacity(0.2),
        )
}

/// The kit's one sheen: the text `line`, drawn once at `rest` opacity, lit to full by a band
/// `band` px wide that crosses it every `secs`, the third of each pass before the start being
/// the rest. It runs on the renderer's clock; a caller under reduced motion shows the line
/// without it.
pub(crate) fn sheen<S>(line: El<S>, rest: f32, band: f32, secs: f32) -> El<S> {
    line.text_sheen(rest, band)
        .enter(Transition::new(Motion::linear(secs).repeat(Repeat::Forever, false)).sweep(-0.5))
}

/// `color` itself as the fill of a swatch, a colour to be read or chosen: a theme that makes
/// gradients of its colours ([`weft::Theme::with_gradient`]) leaves it as it is.
pub(crate) trait ExactFill {
    fn exact_fill(self, color: Color) -> Self;
}

impl<S> ExactFill for El<S> {
    fn exact_fill(self, color: Color) -> Self {
        // A box with a gradient of its own keeps its fill as given; this one draws nothing.
        self.fill(color)
            .linear_gradient(0.0, [(0.0, Color::TRANSPARENT), (1.0, Color::TRANSPARENT)])
    }
}

/// The light of a row in a list of which one is chosen (put `hover_group` on the list).
pub(crate) trait RowLight {
    /// Lights the row under the pointer, and at rest when it is the chosen one (`on`), which
    /// gives its light up to the row under the pointer: its words say it is chosen meanwhile.
    fn row_light(self, t: &Theme, on: bool) -> Self;

    /// The same for a cell with only a picture in it, which has no words to say it is chosen
    /// while another has the light: a line round it does.
    fn picture_light(self, t: &Theme, on: bool) -> Self;
}

/// The weight of the title of a row with [`RowLight::row_light`]. Only the chosen row is heavy,
/// so it still reads as chosen while another has the light.
pub(crate) fn row_weight(t: &Theme, on: bool) -> u16 {
    if on {
        t.text.weight.semibold
    } else {
        t.text.weight.regular
    }
}

/// The ink of the title of a row with [`RowLight::row_light`].
pub(crate) fn row_ink(t: &Theme, on: bool) -> Color {
    if on {
        t.colors.text_strong
    } else {
        t.colors.text_body
    }
}

impl<S> RowLight for El<S> {
    fn row_light(self, t: &Theme, on: bool) -> Self {
        if on {
            self.fill(selected_fill(t))
                .hover_fill(hover_selected(t))
                .yield_fill(Color::TRANSPARENT)
        } else {
            self.fill(Color::TRANSPARENT).hover_fill(hover(t))
        }
    }

    fn picture_light(self, t: &Theme, on: bool) -> Self {
        let line = if on {
            t.colors.accent.with_alpha(0.55)
        } else {
            Color::TRANSPARENT
        };
        self.row_light(t, on).border(1.0, line)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A box with two motions, there or not.
    struct Pair {
        how: (Transition, Transition),
        here: bool,
    }

    fn boxed(s: &Pair, _: &weft::Cx) -> weft::El<Pair> {
        weft::col().children(s.here.then(|| {
            weft::el()
                .key("box")
                .size(40.0, 40.0)
                .enter(s.how.0)
                .exit(s.how.1)
        }))
    }

    /// Seconds until nothing moves, after the box of `how` is brought in or taken out.
    fn takes(how: &(Transition, Transition), here: bool) -> f32 {
        let how = *how;
        let start = Pair { how, here: !here };
        let mut rt = weft::Runtime::new(start, boxed, (100.0, 100.0), 1.0, false);
        rt.frame();
        rt.update(|s, _| s.here = here);
        rt.frame();
        let mut frames = 0;
        while rt.is_animating() && frames < 600 {
            rt.advance(1.0 / 240.0);
            frames += 1;
        }
        frames as f32 / 240.0
    }

    #[test]
    fn no_exit_is_slower_than_its_enter() {
        let t = &Theme::light();
        let pairs = [
            ("popover", (popover_enter(t), popover_exit(t))),
            ("grow", (grow_enter(t), grow_exit(t))),
            ("dialog", (dialog_enter(t), dialog_exit(t))),
            ("reveal", (reveal_slip(-4.0), collapse_exit(t))),
            ("notice", (notice_enter(t, 8.0), notice_exit(t, 8.0))),
            ("busy", (busy_enter(t), busy_exit(t))),
            ("mark", (mark_enter(), mark_exit(t))),
            ("check", (check_enter(t), mark_exit(t))),
        ];
        for (name, how) in pairs {
            let (come, go) = (takes(&how, true), takes(&how, false));
            assert!(go <= come, "{name}: leaves in {go} s, comes in {come} s");
            assert!(go <= 0.2, "{name}: leaves in {go} s");
        }
    }

    #[test]
    fn text_scale_and_scaled_guard_non_finite_and_extreme_values() {
        let base = Theme::penta_dark();
        assert_eq!(text_scale(&base), 1.0);
        assert_eq!(scaled(&base, 12.0), 12.0);

        let doubled = Theme::penta_dark().with_text_scale(2.0);
        assert_eq!(text_scale(&doubled), 2.0);
        assert_eq!(scaled(&doubled, 12.0), 24.0);

        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.0, -5.0] {
            let mut t = Theme::penta_dark();
            t.text.sm.size = bad;
            assert_eq!(text_scale(&t), 1.0, "text_scale for sm.size={bad}");
            assert_eq!(scaled(&t, 12.0), 12.0, "scaled for sm.size={bad}");
        }

        let mut tiny = Theme::penta_dark();
        tiny.text.sm.size = 0.01;
        assert_eq!(text_scale(&tiny), 0.5);
        assert_eq!(scaled(&tiny, 12.0), 6.0);

        let mut huge = Theme::penta_dark();
        huge.text.sm.size = 1000.0;
        assert_eq!(text_scale(&huge), 4.0);
        assert_eq!(scaled(&huge, 12.0), 48.0);

        for bad_px in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.0, -8.0] {
            assert_eq!(scaled(&base, bad_px), 0.0, "scaled for px={bad_px}");
            assert_eq!(scaled(&doubled, bad_px), 0.0, "scaled(2x) for px={bad_px}");
        }

        assert_eq!(scaled(&base, 1000.0), 1000.0);
        assert_eq!(scaled(&doubled, 1000.0), 2000.0);
        assert_eq!(scaled(&huge, 1000.0), 4000.0);
    }

    #[test]
    fn an_empty_tick_box_can_be_seen_in_every_theme() {
        for (name, t) in [
            ("light", Theme::light()),
            ("dark", Theme::dark()),
            ("classic_light", Theme::classic_light()),
            ("classic_dark", Theme::classic_dark()),
            ("penta_light", Theme::penta_light()),
            ("penta_dark", Theme::penta_dark()),
        ] {
            let seen = mark_border(&t).contrast(t.colors.raised);
            assert!(seen >= 3.0, "{name}: {seen}");
        }
    }

    #[test]
    fn control_borders_stay_grey_and_step_cleanly_across_themes() {
        let presets = [
            ("light", Theme::light()),
            ("dark", Theme::dark()),
            ("classic_light", Theme::classic_light()),
            ("classic_dark", Theme::classic_dark()),
            ("penta_light", Theme::penta_light()),
            ("penta_dark", Theme::penta_dark()),
        ];
        for (name, t) in presets {
            let rest = control_border(&t);
            let over = control_border_hover(&t);
            assert_eq!(rest, t.colors.line_strong, "{name}: resting control border");
            assert!(
                over.contrast(t.colors.raised) > rest.contrast(t.colors.raised),
                "{name}: hover border must step firmer than resting border"
            );
            if t.scheme.is_dark() {
                assert!(
                    over.luminance() < t.colors.text_faint.luminance(),
                    "{name}: dark hover border must stay darker grey than text_faint"
                );
            }
            let at_rest = FieldLine::new(&t, true, false, false, false, false);
            assert_eq!((at_rest.color, at_rest.width), (rest, 1.0));
            assert_eq!(at_rest.hover, Some(over));

            let selected = FieldLine::new(&t, true, true, false, false, false);
            assert_eq!((selected.color, selected.width), (t.colors.accent, 1.0));
            assert_eq!(selected.hover, None);

            let tabbed = FieldLine::new(&t, true, true, true, false, false);
            assert_eq!((tabbed.color, tabbed.width), (t.colors.accent, 2.0));
            assert_eq!(tabbed.hover, None);

            let inner = FieldLine::new(&t, true, true, true, true, false);
            assert_eq!((inner.color, inner.width), (over, 1.0));
        }
    }

    #[test]
    fn origin_for_tracks_trigger_edge_and_rtl() {
        assert_eq!(origin_for(Side::Bottom, Cross::Center, false), (0.5, 0.0));
        assert_eq!(origin_for(Side::Top, Cross::Center, false), (0.5, 1.0));
        assert_eq!(origin_for(Side::Right, Cross::Start, false), (0.0, 0.15));
        assert_eq!(origin_for(Side::Left, Cross::End, false), (1.0, 0.85));
        assert_eq!(origin_for(Side::End, Cross::Start, false), (0.0, 0.15));
        assert_eq!(origin_for(Side::End, Cross::Start, true), (1.0, 0.15));
        assert_eq!(origin_for(Side::Bottom, Cross::Start, true), (0.85, 0.0));
    }
}
