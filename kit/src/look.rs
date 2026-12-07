//! What the parts share of the look: every value comes from the theme.

use std::rc::Rc;

use weft::motion::{Motion, Transition};
use weft::{
    Act, Align, Builtin, Color, ColorExt, Cursor, Cx, El, Key, Role, Theme, col, icon, row, text,
};

use crate::choice::Tone;

/// Canonical press-down scale for standard buttons, pills, tabs, and interactive rows.
pub const PRESS_SCALE: f32 = 0.98;

/// Canonical press-down scale for compact square icon buttons, switches, and checkboxes.
pub const PRESS_SCALE_COMPACT: f32 = 0.95;

/// Canonical press-down scale for large clickable cards and tiles.
pub const PRESS_SCALE_CARD: f32 = 0.99;

/// Canonical floating overlay border color (`line_strong` in dark, `line` in light).
pub(crate) fn overlay_border(t: &Theme) -> Color {
    if t.scheme.is_dark() {
        t.colors.line_strong
    } else {
        t.colors.line
    }
}

/// Applies the canonical raised card surface (`c.raised`, 1 px `c.line` border, `radii.large`).
pub(crate) fn card_surface<S>(t: &Theme, el: El<S>) -> El<S> {
    el.fill(t.colors.raised)
        .border(1.0, t.colors.line)
        .radius(t.radii.large)
}

/// Applies the canonical raised panel surface (`c.raised`, 1 px `c.line` border, `radii.medium`).
pub(crate) fn panel_surface<S>(t: &Theme, el: El<S>) -> El<S> {
    el.fill(t.colors.raised)
        .border(1.0, t.colors.line)
        .radius(t.radii.medium)
}

/// Applies the canonical floating overlay surface (`c.raised`, theme overlay border, `radii.medium`,
/// and standard popover enter/exit transitions).
pub(crate) fn overlay_surface<S>(t: &Theme, el: El<S>) -> El<S> {
    el.fill(t.colors.raised)
        .border(1.0, overlay_border(t))
        .radius(t.radii.medium)
        .enter(popover_enter(t))
        .exit(popover_exit(t))
}

/// Canonical rotating disclosure chevron matching [`Inspector`](crate::Inspector):
/// `Builtin::ChevronRight` rotating smoothly `0° -> 90°` on [`slip_spring`].
pub(crate) fn disclosure_chevron<S>(open: bool, size: f32, color: Color) -> El<S> {
    icon(Builtin::ChevronRight)
        .size(size)
        .color(color)
        .el()
        .shrink(0.0)
        .rotate(if open { 90.0 } else { 0.0 })
        .animate(slip_spring())
}

/// Canonical animated expand/collapse body matching [`Inspector`](crate::Inspector):
/// clipped `ease_height(expand_spring())` wrapper with `reveal_slip(-4.0)` enter and
/// `collapse_exit(t)` exit.
pub(crate) fn disclosure_body<S>(key: impl Into<Key>, open: bool, t: &Theme, body: El<S>) -> El<S> {
    let key = key.into();
    let mut wrap = col()
        .key(format!("{key}:wrap"))
        .w_full()
        .clip()
        .ease_height(expand_spring());
    if open {
        wrap = wrap.child(
            body.key(format!("{key}:body"))
                .enter(reveal_slip(-4.0))
                .exit(collapse_exit(t)),
        );
    }
    wrap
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

/// High-contrast resting border for interactive form controls (`Checkbox`, `Radio`, `Switch`,
/// inputs) guaranteeing >= 3:1 edge contrast against `c.raised` in both dark and light schemes.
pub(crate) fn control_border(t: &Theme) -> Color {
    if t.scheme.is_dark() {
        t.colors.text_faint
    } else {
        t.colors.line_strong
    }
}

/// Subtle fade-and-zoom entrance animation for popovers and menus.
pub fn popover_enter(t: &Theme) -> Transition {
    Transition::fade(snappy(t)).scale(0.95).offset(0.0, 4.0)
}

/// Subtle fade-and-zoom exit animation for popovers and menus.
pub fn popover_exit(t: &Theme) -> Transition {
    Transition::fade(quick(t)).scale(0.95)
}

/// Modal dialog zoom-in + fade entrance.
pub(crate) fn dialog_enter(t: &Theme) -> Transition {
    Transition::fade(gentle(t)).scale(0.95).offset(0.0, 6.0)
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

/// Crisp exit transition paired with [`reveal_slip`] for switching & collapsing panels.
pub(crate) fn collapse_exit(t: &Theme) -> Transition {
    Transition::fade(Motion::ease(t.motion.fast)).offset(0.0, -4.0)
}

/// Crisp horizontal slip-and-fade entrance for carousel slides.
pub(crate) fn slide_slip() -> Transition {
    Transition::fade(Motion::spring_bouncy(0.24, 0.02))
        .offset(24.0, 0.0)
        .scale(0.98)
}

/// Matching horizontal slip-and-fade exit for outgoing carousel slides.
pub(crate) fn slide_exit(t: &Theme) -> Transition {
    Transition::fade(Motion::ease(t.motion.fast))
        .offset(-20.0, 0.0)
        .scale(0.98)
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

/// High-contrast solid danger fill preserving `>= 4.5:1` WCAG 2.1 AA contrast with
/// [`Color::WHITE`] ink across all light and dark themes.
pub(crate) fn solid_danger_fill(t: &Theme) -> Color {
    if t.scheme.is_dark() {
        t.colors.danger.mix(Color::BLACK, 0.25)
    } else {
        t.colors.danger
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

/// A quiet button with words, as a banner or a toast has: hover and press shown, the ring for
/// the keyboard.
pub(crate) fn text_button<S: 'static>(
    t: &Theme,
    key: String,
    label: &str,
    ink: Color,
    action: Action<S>,
) -> El<S> {
    let b = row()
        .key(key)
        .role(Role::Button)
        .label(label.to_string())
        .pad_xy(t.spacing.s2, t.spacing.s1)
        .radius(t.radii.small)
        .hover_fill(hover(t))
        .pressed_fill(held(t))
        .pressed_scale(PRESS_SCALE)
        .animate(quick(t))
        .align(Align::Center)
        .child(
            text(label.to_string())
                .font_size(t.text.sm.size)
                .weight(t.text.weight.medium)
                .color(ink),
        )
        .on_press_with(move |s, a| action(s, a));
    pressable(t, b, false)
}

/// A square button with a picture and a name (which is all a tool has of it).
pub(crate) fn icon_button<S: 'static>(
    t: &Theme,
    key: String,
    label: &str,
    glyph: Builtin,
    ink: Color,
    action: Action<S>,
) -> El<S> {
    let b = row()
        .key(key)
        .role(Role::Button)
        .label(label.to_string())
        .size(24.0, 24.0)
        .shrink(0.0)
        .radius(t.radii.small)
        .hover_fill(hover(t))
        .pressed_fill(held(t))
        .pressed_scale(PRESS_SCALE_COMPACT)
        .animate(quick(t))
        .center()
        .child(icon(glyph).size(14.0).color(ink).el())
        .on_press_with(move |s, a| action(s, a));
    pressable(t, b, false)
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
