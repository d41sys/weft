//! Verifies WCAG 2.2 SC 2.4.7 (Focus Visible) across the core input and navigation
//! modules audited in #248:
//! - `TextInput` (plain & prefix/suffix addons) & `Textarea` (`text_input.rs`)
//! - `Transfer` (`transfer.rs`)
//! - `InputOtp` (`input_otp.rs`)
//! - `Sidebar` (`sidebar.rs`)
//! - `Terminal` (`terminal.rs`)
//!
//! Every suppressed `.focus_ring(Color::TRANSPARENT)` must be paired with a real GPU
//! `DisplayList` `Cmd::Border` focus indicator when focused, preserve clean resting appearance,
//! and settle cleanly to `0 Hz` idle (`!rt.is_animating()`, `rt.frame_delay().is_none()`).

use weft::{Builtin, Color, Cx, El, KeyEvent, Rect, Runtime, Theme, col};
use weft_gfx::Cmd;
use weft_kit::{
    CopyButton, InputOtp, InputOtpModel, Sidebar, SidebarModel, SidebarRow, SidebarSection,
    Terminal, TerminalLine, TerminalModel, TextInput, Textarea, Tone, Transfer, TransferItem,
    TransferModel,
};

struct State {
    group_val: String,
    group_bad: String,
    copied: bool,
    area_val: String,
    area_bad: String,
    transfer: TransferModel,
    target: Vec<String>,
    otp: InputOtpModel,
    sidebar: SidebarModel,
    terminal: TerminalModel,
    input_val: String,
    input_bad: String,
    revealed: bool,
}

impl Default for State {
    fn default() -> Self {
        let mut transfer = TransferModel::new();
        transfer.toggle_left("a");
        State {
            group_val: "weft.dev".into(),
            group_bad: "bad host".into(),
            copied: false,
            area_val: "Release notes".into(),
            area_bad: "Too long".into(),
            transfer,
            target: vec!["c".into()],
            otp: InputOtpModel::new(6).with_value("42"),
            sidebar: SidebarModel::new(),
            terminal: TerminalModel::with_lines([
                TerminalLine::command("weft status"),
                TerminalLine::toned(Tone::Success, "ready"),
            ]),
            input_val: "secret-token".into(),
            input_bad: "invalid".into(),
            revealed: false,
        }
    }
}

fn view(s: &State, cx: &Cx) -> El<State> {
    let t = cx.theme();
    col()
        .fill(t.colors.page)
        .pad(12.0)
        .gap(8.0)
        .child(
            TextInput::new("ig", "Domain", &s.group_val)
                .prefix("https://")
                .trailing(
                    CopyButton::new("ig-copy", "Copy domain", &s.group_val, s.copied)
                        .on_copy(|s: &mut State, _| s.copied = true)
                        .build(cx),
                )
                .on_change(|s: &mut State, _, v| s.group_val = v)
                .build(cx),
        )
        .child(
            TextInput::new("ig-bad", "Invalid domain", &s.group_bad)
                .prefix("https://")
                .invalid(true)
                .on_change(|s: &mut State, _, v| s.group_bad = v)
                .build(cx),
        )
        .child(
            Textarea::new("ta", "Notes", &s.area_val)
                .min_height(56.0)
                .on_change(|s: &mut State, _, v| s.area_val = v)
                .build(cx),
        )
        .child(
            Textarea::new("ta-bad", "Invalid notes", &s.area_bad)
                .min_height(56.0)
                .invalid(true)
                .on_change(|s: &mut State, _, v| s.area_bad = v)
                .build(cx),
        )
        .child(
            Transfer::new(
                "tr",
                [
                    TransferItem::new("a", "Alpha"),
                    TransferItem::new("b", "Beta"),
                    TransferItem::new("c", "Gamma"),
                ],
                s.target.iter().cloned(),
            )
            .height(120.0)
            .bind(&s.transfer, |s: &mut State| &mut s.transfer)
            .on_change(|s: &mut State, _, next| s.target = next)
            .build(cx),
        )
        .child(
            InputOtp::new("otp", "Verification code", &s.otp, |s: &mut State| {
                &mut s.otp
            })
            .build(cx),
        )
        .child(
            col().h(150.0).child(
                Sidebar::new(
                    "side",
                    "Navigation",
                    "Toggle sidebar",
                    [SidebarSection::new(
                        "mail",
                        "Mail",
                        [
                            SidebarRow::new("inbox", "Inbox").icon(Builtin::Folder),
                            SidebarRow::new("drafts", "Drafts").icon(Builtin::File),
                        ],
                    )],
                )
                .bind(&s.sidebar, |s: &mut State| &mut s.sidebar)
                .on_rename(|_: &mut State, _, _, _| {})
                .build(cx),
            ),
        )
        .child(
            Terminal::new("term", "Console", &s.terminal, |s: &mut State| {
                &mut s.terminal
            })
            .height(100.0)
            .build(cx),
        )
        .child(
            TextInput::new("ti", "API key", &s.input_val)
                .clearable(true)
                .password(true)
                .revealed(s.revealed)
                .copyable(true)
                .copied(s.copied)
                .on_change(|s: &mut State, _, v| s.input_val = v)
                .on_toggle_reveal(|s: &mut State, _| s.revealed = !s.revealed)
                .on_copy(|s: &mut State, _| s.copied = true)
                .build(cx),
        )
        .child(
            TextInput::new("ti-bad", "Invalid URL", &s.input_bad)
                .invalid(true)
                .on_change(|s: &mut State, _, v| s.input_bad = v)
                .build(cx),
        )
}

fn app(dark: bool) -> Runtime<State> {
    let mut rt = Runtime::new(State::default(), view, (860.0, 1400.0), 2.0, false);
    rt.set_theme(if dark { Theme::dark() } else { Theme::light() });
    rt.frame();
    rt
}

fn rect_encloses(outer: Rect, inner: Rect) -> bool {
    const EPS: f32 = 1.0;
    outer.x <= inner.x + EPS
        && outer.y <= inner.y + EPS
        && outer.x + outer.w >= inner.x + inner.w - EPS
        && outer.y + outer.h >= inner.y + inner.h - EPS
}

fn count_enclosing_borders<S: 'static>(
    rt: &mut Runtime<S>,
    target: Rect,
    color: Color,
    min_width: f32,
) -> usize {
    rt.frame()
        .cmds
        .iter()
        .filter(|cmd| {
            matches!(
                cmd,
                Cmd::Border {
                    rect,
                    widths,
                    colors,
                    ..
                } if colors.top == color
                    && widths.top >= min_width - 0.01
                    && rect_encloses(*rect, target)
            )
        })
        .count()
}

fn assert_settled_zero_hz<S: 'static>(rt: &mut Runtime<S>, label: &str) {
    rt.advance(0.5);
    rt.frame();
    assert!(
        !rt.is_animating(),
        "{label}: expected 0 Hz idle (!is_animating) after settle"
    );
    assert!(
        rt.frame_delay().is_none(),
        "{label}: expected 0 Hz idle (frame_delay == None) after settle"
    );
}

fn assert_focus_ring_visible<S: 'static>(rt: &mut Runtime<S>, key: &str) {
    let ring = rt.theme().colors.focus_ring;
    assert!(ring.a > 0.0, "theme focus_ring must be visible");

    rt.blur();
    assert_settled_zero_hz(rt, &format!("{key} rest"));
    let rest_rings = rt
        .frame()
        .cmds
        .iter()
        .filter(|cmd| matches!(cmd, Cmd::Border { colors, .. } if colors.top == ring))
        .count();
    assert_eq!(rest_rings, 0, "{key}: no focus ring should paint at rest");

    rt.key_down(&KeyEvent::new("Tab"));
    assert!(rt.focus(key), "{key}: control must accept focus");
    assert_eq!(
        rt.focused().as_ref().map(|k| k.as_str()),
        Some(key),
        "{key}: control must hold focus"
    );
    let target = rt
        .rect_of(key)
        .unwrap_or_else(|| panic!("{key}: missing layout rect"));
    let focused_rings = count_enclosing_borders(rt, target, ring, 1.0);
    assert_eq!(
        focused_rings, 1,
        "{key}: expected 1 visible focus ring around focused control bounds {target:?}"
    );
    assert_settled_zero_hz(rt, &format!("{key} focused"));
}

fn assert_wrapped_input_focus_border<S: 'static>(rt: &mut Runtime<S>, key: &str, min_width: f32) {
    let accent = rt.theme().colors.accent;
    assert!(accent.a > 0.0, "theme accent must be visible");

    rt.blur();
    assert_settled_zero_hz(rt, &format!("{key} rest"));
    let target = rt
        .rect_of(key)
        .unwrap_or_else(|| panic!("{key}: missing layout rect"));
    let rest_accent = count_enclosing_borders(rt, target, accent, min_width);

    rt.key_down(&KeyEvent::new("Tab"));
    assert!(rt.focus(key), "{key}: input must accept focus");
    assert_eq!(
        rt.focused().as_ref().map(|k| k.as_str()),
        Some(key),
        "{key}: input must hold focus"
    );
    rt.frame();
    rt.advance(0.5);
    let focused_accent = count_enclosing_borders(rt, target, accent, min_width);
    assert_eq!(
        focused_accent,
        rest_accent + 1,
        "{key}: expected enclosing border (>= {min_width}px) to switch to accent when focused \
         (rest={rest_accent}, focused={focused_accent})"
    );

    rt.blur();
    assert_settled_zero_hz(rt, &format!("{key} blurred"));
}

/// A search inside a panel draws no frame of its own: focused, it shows its caret and no
/// border comes round it.
fn assert_frameless_search_focus<S: 'static>(rt: &mut Runtime<S>, key: &str) {
    rt.blur();
    rt.frame();
    rt.advance(0.5);
    let target = rt
        .rect_of(key)
        .unwrap_or_else(|| panic!("{key}: missing layout rect"));
    let drawn = |rt: &mut Runtime<S>| {
        let (mut borders, mut carets) = (0, 0);
        for cmd in &rt.frame().cmds {
            match cmd {
                Cmd::Border { rect, colors, .. }
                    if colors.top.a > 0.0 && rect_encloses(*rect, target) =>
                {
                    borders += 1;
                }
                Cmd::Rect { rect, .. } if rect.w <= 2.0 && rect_encloses(target, *rect) => {
                    carets += 1;
                }
                _ => {}
            }
        }
        (borders, carets)
    };
    let (borders, carets) = drawn(rt);
    rt.key_down(&KeyEvent::new("Tab"));
    assert!(rt.focus(key), "{key}: the search must accept focus");
    assert_eq!(
        drawn(rt),
        (borders, carets + 1),
        "{key}: a caret, no border"
    );
}

fn assert_invalid_input_focus_border<S: 'static>(rt: &mut Runtime<S>, key: &str) {
    let danger = rt.theme().colors.danger;
    assert!(danger.a > 0.0, "theme danger must be visible");

    rt.blur();
    assert_settled_zero_hz(rt, &format!("{key} rest"));
    let target = rt
        .rect_of(key)
        .unwrap_or_else(|| panic!("{key}: missing layout rect"));
    let rest_thick = count_enclosing_borders(rt, target, danger, 2.0);
    assert_eq!(
        rest_thick, 0,
        "{key}: invalid input at rest should keep 1px danger border"
    );

    rt.key_down(&KeyEvent::new("Tab"));
    assert!(rt.focus(key), "{key}: invalid input must accept focus");
    assert_eq!(
        rt.focused().as_ref().map(|k| k.as_str()),
        Some(key),
        "{key}: invalid input must hold focus"
    );
    rt.frame();
    rt.advance(0.5);
    let focused_thick = count_enclosing_borders(rt, target, danger, 2.0);
    assert_eq!(
        focused_thick, 1,
        "{key}: invalid input must paint a distinct >= 2px danger border when focused"
    );

    rt.blur();
    assert_settled_zero_hz(rt, &format!("{key} blurred"));
}

#[test]
fn addon_text_input_and_textarea_emit_visible_focus_borders() {
    for dark in [true, false] {
        let mut rt = app(dark);
        assert_wrapped_input_focus_border(&mut rt, "ig:input", 1.0);
        assert_focus_ring_visible(&mut rt, "ig-copy");
        assert_invalid_input_focus_border(&mut rt, "ig-bad:input");

        assert_wrapped_input_focus_border(&mut rt, "ta:area", 1.0);
        assert_invalid_input_focus_border(&mut rt, "ta-bad:area");
    }
}

#[test]
fn transfer_search_inputs_and_controls_emit_visible_focus() {
    for dark in [true, false] {
        let mut rt = app(dark);
        assert_frameless_search_focus(&mut rt, "tr:left:search");
        assert_frameless_search_focus(&mut rt, "tr:right:search");
        assert_focus_ring_visible(&mut rt, "tr:left:a");
        assert_focus_ring_visible(&mut rt, "tr:to-right");
    }
}

/// The OTP cells sit in a bordered frame, a rule between them. Only the foot of the active cell
/// is marked: a 2 px accent line drawn after the frame, so it covers the frame's bottom line
/// under that cell, clipped to the frame's rounded corners. There is no fill box, no ring round
/// the cell and no accent ring round the frame.
#[test]
fn input_otp_marks_only_the_foot_of_the_focused_cell() {
    for dark in [true, false] {
        let mut rt = app(dark);
        let accent = rt.theme().colors.accent;
        let is_mark = |c: &Cmd, foot: Rect| {
            matches!(c, Cmd::Rect { rect, paint: weft_gfx::Paint::Solid(col), .. }
                if *col == accent
                    && (rect.y - foot.y).abs() < 0.5
                    && (rect.h - foot.h).abs() < 0.1
                    && (rect.w - foot.w).abs() < 0.5)
        };
        for slot in ["otp:s0", "otp:s1", "otp:s3", "otp:s5"] {
            let line = format!("{slot}:line");
            rt.blur();
            assert_settled_zero_hz(&mut rt, &format!("{slot} rest"));
            let cell = rt
                .rect_of(slot)
                .unwrap_or_else(|| panic!("{slot}: missing layout rect"));
            let foot = rt.rect_of(&line).expect("every cell has its foot line");
            assert!(
                (foot.h - 2.0).abs() < 0.1
                    && foot.x <= cell.x + 0.5
                    && foot.x + foot.w >= cell.x + cell.w - 0.5
                    && foot.w <= cell.w + 1.5,
                "{slot}: a 2 px line under the cell ({foot:?}, {cell:?})"
            );
            let cmds = rt.frame().cmds.clone();
            assert!(
                !cmds.iter().any(|c| is_mark(c, foot)),
                "{slot}: no accent at rest"
            );
            let line_color = control_border(&rt);
            let frame = cmds
                .iter()
                .find_map(|c| match c {
                    Cmd::Border { rect, colors, .. }
                        if colors.bottom == line_color && rect_encloses(*rect, cell) =>
                    {
                        Some(*rect)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("{slot}: the cell sits in a bordered frame"));
            assert!(
                (foot.y + foot.h - frame.y - frame.h).abs() < 0.5,
                "{slot}: the line lies on the frame's bottom edge ({foot:?}, {frame:?})"
            );

            rt.key_down(&KeyEvent::new("Tab"));
            assert!(rt.focus(slot), "{slot}: cell must accept focus");
            assert_settled_zero_hz(&mut rt, &format!("{slot} focused"));
            let cmds = rt.frame().cmds.clone();
            let mark = cmds
                .iter()
                .position(|c| is_mark(c, foot))
                .unwrap_or_else(|| panic!("{slot}: the focused cell's foot turns the accent"));
            let border = cmds
                .iter()
                .rposition(|c| {
                    matches!(c, Cmd::Border { rect, .. }
                        if (rect.x - frame.x).abs() < 0.5 && (rect.w - frame.w).abs() < 0.5
                            && (rect.h - frame.h).abs() < 0.5)
                })
                .expect("the frame's line is drawn");
            assert!(
                mark > border,
                "{slot}: the accent is drawn over the frame's bottom line"
            );
            // The mark is clipped to the frame's outline, so it bends round its corners.
            let mut clips = Vec::new();
            for c in &cmds[..mark] {
                match c {
                    Cmd::PushClip { rect, .. } => clips.push(*rect),
                    Cmd::PopClip => {
                        clips.pop();
                    }
                    _ => {}
                }
            }
            let clip = clips.last().expect("the mark is drawn under a clip");
            assert!(
                (clip.x - frame.x).abs() < 0.5
                    && (clip.y - frame.y).abs() < 0.5
                    && (clip.w - frame.w).abs() < 0.5
                    && (clip.h - frame.h).abs() < 0.5,
                "{slot}: the frame's outline clips the mark ({clip:?}, {frame:?})"
            );
            assert!(
                !cmds.iter().any(|c| matches!(c, Cmd::Rect { rect, .. }
                    if (rect.x - cell.x).abs() < 0.5
                        && (rect.y - cell.y).abs() < 0.5
                        && (rect.h - cell.h).abs() < 0.5)),
                "{slot}: the active cell draws no fill box"
            );
            assert_eq!(
                count_enclosing_borders(&mut rt, cell, accent, 1.0),
                0,
                "{slot}: neither the cell nor its frame is ringed in the accent"
            );
        }
    }
}

/// The resting line of a form control, as the kit draws it.
fn control_border(rt: &Runtime<State>) -> Color {
    rt.theme().colors.line_strong
}

#[test]
fn sidebar_rows_controls_and_rename_field_emit_visible_focus() {
    for dark in [true, false] {
        let mut rt = app(dark);
        assert_focus_ring_visible(&mut rt, "side:toggle");
        assert_focus_ring_visible(&mut rt, "side:section:mail");
        assert_focus_ring_visible(&mut rt, "side:row:inbox");

        // Programmatic rename before focus: border stays muted (not falsely accent).
        rt.blur();
        rt.update(|s, _| s.sidebar.start_rename("inbox", "Inbox"));
        assert_settled_zero_hz(&mut rt, "side:rename unfocused");
        let target = rt
            .rect_of("side:rename")
            .expect("side:rename missing layout rect");
        let accent = rt.theme().colors.accent;
        assert_eq!(
            count_enclosing_borders(&mut rt, target, accent, 1.0),
            0,
            "side:rename must not paint an accent border before receiving focus"
        );

        // Focusing the inline rename field must paint an enclosing accent border.
        rt.key_down(&KeyEvent::new("Tab"));
        assert!(rt.focus("side:rename"));
        rt.frame();
        rt.advance(0.5);
        assert_eq!(
            count_enclosing_borders(&mut rt, target, accent, 1.0),
            1,
            "side:rename must paint an enclosing accent border when focused"
        );
        rt.blur();
        assert_settled_zero_hz(&mut rt, "side:rename blurred");
    }
}

#[test]
fn terminal_prompt_emits_visible_focus_border() {
    for dark in [true, false] {
        let mut rt = app(dark);
        assert_wrapped_input_focus_border(&mut rt, "term:input", 1.0);
    }
}

#[test]
fn text_input_and_trailing_buttons_emit_visible_focus() {
    for dark in [true, false] {
        let mut rt = app(dark);
        assert_wrapped_input_focus_border(&mut rt, "ti:input", 1.0);
        assert_focus_ring_visible(&mut rt, "ti:clear");
        assert_focus_ring_visible(&mut rt, "ti:reveal");
        assert_focus_ring_visible(&mut rt, "ti:copy");
        assert_invalid_input_focus_border(&mut rt, "ti-bad:input");
    }
}
