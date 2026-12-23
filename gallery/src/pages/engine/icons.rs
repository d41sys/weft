//! Icons that keep the colours of their SVG, and the paths an icon is drawn with.

use std::sync::LazyLock;

use weft::{Align, Icon, Theme, col, icon, row};

use super::parts::{View, caption, section, tag, well};
use super::paths;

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

pub fn icons(t: &Theme) -> View {
    col()
        .gap(t.spacing.s4)
        .child(originals(t))
        .child(paths::shapes(t))
}
