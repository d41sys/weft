//! What the parts share of the look: every value comes from the theme.

use std::rc::Rc;

use weft::motion::{Motion, Transition};
use weft::{
    Act, Align, Builtin, Color, ColorExt, Cursor, Cx, El, Role, Shadow, Theme, icon, row, text,
};

use crate::choice::Tone;

/// What a part tells the app: the state, the window, and what happened.
pub(crate) type Handler<S, T> = Rc<dyn Fn(&mut S, &mut Act, T)>;

/// What a part runs when it is pressed.
pub(crate) type Action<S> = Rc<dyn Fn(&mut S, &mut Act)>;

/// The fill of a quiet thing under the pointer (shadcn `--accent`: zinc-100 / zinc-800).
pub(crate) fn hover(t: &Theme) -> Color {
    if t.scheme.is_dark() {
        t.colors.overlay
    } else {
        t.colors.sunken
    }
}

/// The fill of a thing that is held down (tactile active step: zinc-200 / zinc-700).
pub(crate) fn held(t: &Theme) -> Color {
    if t.scheme.is_dark() {
        t.colors.line_strong
    } else {
        t.colors.line
    }
}

/// Subtle neutral fill for a selected row or item (shadcn active sidebar/list look).
pub(crate) fn selected_fill(t: &Theme) -> Color {
    if t.scheme.is_dark() {
        t.colors.overlay
    } else {
        t.colors.sunken
    }
}

/// Two-layer shadcn `shadow-xs` / `shadow-sm` for cards and raised surfaces.
pub(crate) fn card_shadows(t: &Theme) -> [Shadow; 2] {
    if t.scheme.is_dark() {
        [
            Shadow::new(0.0, 1.0, 2.0, 0.0, Color::new(0.0, 0.0, 0.0, 0.28)),
            Shadow::new(0.0, 2.0, 4.0, -1.0, Color::new(0.0, 0.0, 0.0, 0.22)),
        ]
    } else {
        [
            Shadow::new(0.0, 1.0, 2.0, 0.0, Color::new(0.0, 0.0, 0.0, 0.04)),
            Shadow::new(0.0, 1.0, 3.0, 0.0, Color::new(0.0, 0.0, 0.0, 0.05)),
        ]
    }
}

/// Two-layer shadcn `shadow-md` for popovers, hover cards, dropdowns, and toasts.
pub(crate) fn popover_shadows(t: &Theme) -> [Shadow; 2] {
    if t.scheme.is_dark() {
        [
            Shadow::new(0.0, 4.0, 8.0, -1.0, Color::new(0.0, 0.0, 0.0, 0.40)),
            Shadow::new(0.0, 2.0, 4.0, -2.0, Color::new(0.0, 0.0, 0.0, 0.28)),
        ]
    } else {
        [
            Shadow::new(0.0, 4.0, 8.0, -1.0, Color::new(0.0, 0.0, 0.0, 0.07)),
            Shadow::new(0.0, 2.0, 4.0, -2.0, Color::new(0.0, 0.0, 0.0, 0.05)),
        ]
    }
}

/// Two-layer shadcn `shadow-lg` for modal dialogs and sheets.
pub(crate) fn dialog_shadows(t: &Theme) -> [Shadow; 2] {
    if t.scheme.is_dark() {
        [
            Shadow::new(0.0, 12.0, 24.0, -4.0, Color::new(0.0, 0.0, 0.0, 0.55)),
            Shadow::new(0.0, 4.0, 8.0, -2.0, Color::new(0.0, 0.0, 0.0, 0.35)),
        ]
    } else {
        [
            Shadow::new(0.0, 12.0, 24.0, -4.0, Color::new(0.0, 0.0, 0.0, 0.11)),
            Shadow::new(0.0, 4.0, 8.0, -2.0, Color::new(0.0, 0.0, 0.0, 0.06)),
        ]
    }
}

/// shadcn `animate-in fade-in-0 zoom-in-95 slide-in-from-top-2` for popovers and menus.
pub(crate) fn popover_enter(t: &Theme) -> Transition {
    Transition::fade(snappy(t)).scale(0.95).offset(0.0, 4.0)
}

/// shadcn `animate-out fade-out-0 zoom-out-95` for popovers and menus.
pub(crate) fn popover_exit(t: &Theme) -> Transition {
    Transition::fade(quick(t)).scale(0.95)
}

/// shadcn modal dialog zoom-in + fade entrance.
pub(crate) fn dialog_enter(t: &Theme) -> Transition {
    Transition::fade(gentle(t)).scale(0.95).offset(0.0, 6.0)
}

/// shadcn modal dialog zoom-out + fade exit.
pub(crate) fn dialog_exit(t: &Theme) -> Transition {
    Transition::fade(quick(t)).scale(0.95)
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

/// Opaque or translucent tone tint respecting the system's reduced-transparency preference.
pub(crate) fn tone_tint_for(cx: &Cx, tone: Tone) -> Color {
    let t = cx.theme();
    let tint = tone_tint(t, tone);
    if cx.reduce_transparency() {
        t.colors.page.mix(tint.with_alpha(1.0), tint.a)
    } else {
        tint
    }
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
pub(crate) fn tone_ink(t: &Theme, tone: Tone) -> Color {
    let base = tone_color(t, tone);
    if tone == Tone::Neutral {
        return t.colors.text_body;
    }
    base.mix(t.colors.text_strong, 0.55)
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
        .pressed_scale(0.97)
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
        .pressed_scale(0.97)
        .animate(quick(t))
        .center()
        .child(icon(glyph).size(14.0).color(ink).el())
        .on_press_with(move |s, a| action(s, a));
    pressable(t, b, false)
}
