//! Vector icons: the built-in set, sizes, colours, original colours, and icons in buttons.

use std::sync::LazyLock;

use weft::motion::Motion;
use weft::{
    Act, Align, Builtin, Color, ColorExt, Cursor, Icon, Justify, Role, Theme, col, icon, row, text,
};

use super::parts::{View, caption, hover, section, tag, well};
use super::paths;
use crate::App;

/// A two-colour drawing: kept in a static, because an icon is parsed once and its bitmaps are
/// kept by the icon, not by its source.
static BADGE: LazyLock<Icon> = LazyLock::new(|| {
    Icon::from_svg(
        "badge",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">
            <circle cx="12" cy="12" r="10" fill="#E5484D"/>
            <path d="M7.5 12.5l3 3L16.5 9" fill="none" stroke="#FFFFFF" stroke-width="2.4"
                  stroke-linecap="round" stroke-linejoin="round"/>
        </svg>"##,
    )
    .expect("the badge is valid SVG")
});

static BARS: LazyLock<Icon> = LazyLock::new(|| {
    Icon::from_svg(
        "bars",
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">
            <rect x="3" y="10" width="4" height="11" rx="1.2" fill="#30A46C"/>
            <rect x="10" y="3" width="4" height="18" rx="1.2" fill="#3E63DD"/>
            <rect x="17" y="14" width="4" height="7" rx="1.2" fill="#F5A524"/>
        </svg>"##,
    )
    .expect("the bars are valid SVG")
});

const PER_ROW: usize = 9;

fn the_set(t: &Theme) -> View {
    let cell = |b: Builtin| {
        col()
            .w(84.0)
            .shrink(0.0)
            .align(Align::Center)
            .gap(t.spacing.s2)
            .child(
                icon(b)
                    .size(24.0)
                    .color(t.colors.text_strong)
                    .key(format!("set-{}", b.name()))
                    .el(),
            )
            .child(tag(t, b.name()))
    };
    section(
        t,
        "The set",
        col()
            .gap(t.spacing.s3)
            .children(
                Builtin::ALL
                    .chunks(PER_ROW)
                    .map(|rowful| row().children(rowful.iter().map(|&b| cell(b)))),
            )
            .child(caption(
                t,
                "Built-in vector icons (1.5 stroke on a 24 grid) — soft rounded geometry that \
                 snaps cleanly to device pixels at every scale.",
            )),
    )
}

fn sizes(t: &Theme) -> View {
    let group = |px: f32| {
        col()
            .align(Align::Center)
            .gap(t.spacing.s2)
            .child(
                row().gap(t.spacing.s3).align(Align::Center).children(
                    [
                        Builtin::Search,
                        Builtin::Send,
                        Builtin::Folder,
                        Builtin::Settings,
                    ]
                    .map(|b| {
                        icon(b)
                            .size(px)
                            .color(t.colors.text_strong)
                            .key(format!("size-{px}-{}", b.name()))
                            .el()
                    }),
                ),
            )
            .child(tag(t, format!("{px} px")))
    };
    section(
        t,
        "Sizes",
        well(t)
            .child(
                row()
                    .gap(t.spacing.s6)
                    .align(Align::End)
                    .children([12.0, 16.0, 20.0, 24.0, 32.0].map(group)),
            )
            .gap(t.spacing.s3),
    )
}

fn colours(t: &Theme) -> View {
    let c = &t.colors;
    let line = |name: &str, color: Color| {
        row()
            .align(Align::Center)
            .gap(t.spacing.s3)
            .child(tag(t, name).w(64.0).shrink(0.0))
            .children(
                [
                    Builtin::Plus,
                    Builtin::Check,
                    Builtin::Search,
                    Builtin::Settings,
                    Builtin::Send,
                    Builtin::Trash,
                    Builtin::Sun,
                    Builtin::Warning,
                ]
                .map(|b| icon(b).size(20.0).color(color).el()),
            )
    };
    section(
        t,
        "Colours",
        col()
            .gap(t.spacing.s3)
            .child(
                well(t)
                    .gap(t.spacing.s3)
                    .child(line("strong", c.text_strong))
                    .child(line("accent", c.accent))
                    .child(line("danger", c.danger)),
            )
            .child(caption(
                t,
                "One bitmap for each icon and size; the colour is put on when it is drawn, so \
                 these three rows cost one bitmap each, not three.",
            ))
            .child(
                row()
                    .gap(t.spacing.s4)
                    .align(Align::Center)
                    .child(
                        icon(Builtin::Check)
                            .size(20.0)
                            .color(c.success)
                            .label("Saved")
                            .key("meaning-ok")
                            .el(),
                    )
                    .child(
                        icon(Builtin::Warning)
                            .size(20.0)
                            .color(c.warning)
                            .label("Careful")
                            .key("meaning-warn")
                            .el(),
                    )
                    .child(
                        icon(Builtin::Close)
                            .size(20.0)
                            .color(c.danger)
                            .label("Failed")
                            .key("meaning-fail")
                            .el(),
                    )
                    .child(caption(
                        t,
                        "These three carry a name for assistive tools; the others are decoration.",
                    )),
            ),
    )
}

fn originals(t: &Theme) -> View {
    let pair = |name: &str, i: &Icon, key: &str| {
        row()
            .align(Align::Center)
            .gap(t.spacing.s3)
            .child(tag(t, name).w(64.0).shrink(0.0))
            .child(
                icon(i.clone())
                    .size(32.0)
                    .color(t.colors.accent)
                    .key(format!("{key}-tint"))
                    .el(),
            )
            .child(
                icon(i.clone())
                    .size(32.0)
                    .original_colors()
                    .key(format!("{key}-own"))
                    .el(),
            )
    };
    section(
        t,
        "Original colours",
        col()
            .gap(t.spacing.s3)
            .child(
                well(t)
                    .gap(t.spacing.s3)
                    .child(pair("badge", &BADGE, "badge"))
                    .child(pair("bars", &BARS, "bars")),
            )
            .child(caption(
                t,
                "Tinted, an icon is only its shape. With original colours the SVG keeps its own.",
            )),
    )
}

/// A button with an icon, with or without words: the icon takes the text colour of the button.
fn icon_button(
    t: &Theme,
    key: &str,
    name: &str,
    glyph: Builtin,
    words: Option<&str>,
    primary: bool,
    on_press: impl Fn(&mut App, &mut Act) + 'static,
) -> View {
    let c = &t.colors;
    let (fill, hov, ink) = if primary {
        (c.accent, c.accent_hover, c.on_accent)
    } else {
        (c.raised, hover(t), c.text_strong)
    };
    let b = row()
        .key(key)
        .role(Role::Button)
        .label(name)
        .h(36.0)
        .shrink(0.0)
        .pad_xy(if words.is_some() { t.spacing.s4 } else { 10.0 }, 0.0)
        .gap(t.spacing.s2)
        .radius(t.radii.medium)
        .fill(fill)
        .hover_fill(hov)
        .pressed_fill(hov.mix(Color::BLACK, 0.2))
        .animate(Motion::ease(t.motion.fast))
        .cursor(Cursor::Pointer)
        .focusable()
        .focus_ring(c.focus_ring)
        .align(Align::Center)
        .justify(Justify::Center)
        .on_press_with(on_press)
        .child(icon(glyph).size(18.0).color(ink).el());
    let b = match words {
        Some(w) => b.child(
            text(w)
                .font_size(t.text.sm.size)
                .weight(t.text.weight.semibold)
                .color(ink),
        ),
        None => b,
    };
    if primary {
        b
    } else {
        b.border(1.0, c.line_strong)
    }
}

fn in_buttons(s: &App, t: &Theme) -> View {
    let c = &t.colors;
    let press = |s: &mut App, _: &mut Act| s.engine.count += 1;
    let (glyph, tint, name) = if s.engine.moon {
        (Builtin::Moon, c.accent, "Moon")
    } else {
        (Builtin::Sun, c.warning, "Sun")
    };
    section(
        t,
        "In buttons",
        col()
            .gap(t.spacing.s3)
            .child(
                row()
                    .gap(t.spacing.s3)
                    .align(Align::Center)
                    .child(icon_button(
                        t,
                        "ib-send",
                        "Send",
                        Builtin::Send,
                        Some("Send"),
                        true,
                        press,
                    ))
                    .child(icon_button(
                        t,
                        "ib-copy",
                        "Copy",
                        Builtin::Copy,
                        Some("Copy"),
                        false,
                        press,
                    ))
                    .child(icon_button(
                        t,
                        "ib-edit",
                        "Edit",
                        Builtin::Pencil,
                        None,
                        false,
                        press,
                    ))
                    .child(icon_button(
                        t,
                        "ib-more",
                        "More",
                        Builtin::Dots,
                        None,
                        false,
                        press,
                    )),
            )
            .child(
                row()
                    .gap(t.spacing.s3)
                    .align(Align::Center)
                    .child(
                        // The glyph and its colour change on a press: a new bitmap for the other
                        // glyph, and a colour that eases over.
                        row()
                            .key("ib-mode")
                            .role(Role::Button)
                            .label(format!("Showing the {}", name.to_lowercase()))
                            .size(36.0, 36.0)
                            .shrink(0.0)
                            .radius(t.radii.pill)
                            .fill(Color::TRANSPARENT)
                            .hover_fill(hover(t))
                            .animate(Motion::ease(t.motion.fast))
                            .cursor(Cursor::Pointer)
                            .focusable()
                            .focus_ring(c.focus_ring)
                            .center()
                            .on_press(|s: &mut App| s.engine.moon = !s.engine.moon)
                            .child(
                                icon(glyph)
                                    .size(20.0)
                                    .color(tint)
                                    .key("ib-mode-icon")
                                    .el()
                                    .animate(Motion::ease(t.motion.normal)),
                            ),
                    )
                    .child(
                        text(format!(
                            "{name}, {}",
                            if s.engine.moon { "night" } else { "day" }
                        ))
                        .key("ib-mode-text")
                        .font_size(t.text.md.size)
                        .color(c.text_body),
                    ),
            )
            .child(caption(
                t,
                "The icon is as big as its box and takes the text colour of the button. A press \
                 on the round one swaps the glyph and eases its colour.",
            )),
    )
}

pub fn icons(s: &App, t: &Theme) -> View {
    col()
        .gap(t.spacing.s4)
        .child(the_set(t))
        .child(sizes(t))
        .child(colours(t))
        .child(originals(t))
        .child(in_buttons(s, t))
        .child(paths::shapes(t))
}
