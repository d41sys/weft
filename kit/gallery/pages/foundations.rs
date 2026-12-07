//! Layer 1 Foundations showcase: live color/surface tokens, spacing & density scale, corner
//! radii, typography ramp, built-in vector icon catalog, and canonical Inspector disclosure
//! motion.

use weft::{Align, Builtin, Color, Cx, El, Family, Role, col, el, icon, row, text, wrap_row};
use weft_kit::{Badge, Collapsible, Tone};

use super::panel;
use crate::Kit;

pub fn foundations(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    let c = &t.colors;

    // 1. Color & Surface Tokens
    let swatch = |name: &str, role_note: &str, fill: Color| {
        row()
            .w(180.0)
            .shrink(0.0)
            .align(Align::Center)
            .gap(10.0)
            .pad(8.0)
            .radius(t.radii.medium)
            .fill(c.sunken)
            .border(1.0, c.line)
            .child(
                el().size(28.0, 28.0)
                    .shrink(0.0)
                    .radius(t.radii.small)
                    .fill(fill)
                    .border(1.0, c.line_strong),
            )
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(1.0)
                    .child(
                        text(name)
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    )
                    .child(text(role_note).font_size(11.0).color(c.text_muted)),
            )
    };

    let colors_panel = panel(
        t,
        "Color & Surface Tokens",
        "Flat zero-shadow hierarchy: cards, dialogs, sheets, popovers, and menus share c.raised.",
        wrap_row()
            .w_full()
            .gap(8.0)
            .child(swatch("page", "Window canvas", c.page))
            .child(swatch("raised", "Cards & overlays", c.raised))
            .child(swatch("sunken", "Wells & tracks", c.sunken))
            .child(swatch("overlay", "Elevated tint", c.overlay))
            .child(swatch("accent", "Primary action", c.accent))
            .child(swatch("success", "Positive state", c.success))
            .child(swatch("warning", "Caution state", c.warning))
            .child(swatch("danger", "Destructive state", c.danger))
            .child(swatch("line", "Default hairline", c.line))
            .child(swatch("line_strong", "Overlay border", c.line_strong))
            .child(swatch("text_strong", "Headings & values", c.text_strong))
            .child(swatch("text_muted", "Secondary labels", c.text_muted)),
    );

    // 2. Spacing & Density Scale
    let space_row = |tok: &str, px: f32| {
        row()
            .w_full()
            .align(Align::Center)
            .gap(10.0)
            .child(
                text(tok)
                    .w(28.0)
                    .shrink(0.0)
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.medium)
                    .color(c.text_strong),
            )
            .child(
                el().w((px * 4.5).max(8.0))
                    .h(12.0)
                    .shrink(0.0)
                    .radius(t.radii.small)
                    .fill(c.accent),
            )
            .child(
                text(format!("{px:.0} px"))
                    .family(Family::Mono)
                    .font_size(11.0)
                    .color(c.text_muted),
            )
    };

    let spacing_panel = panel(
        t,
        "Spacing & Density Scale",
        "Switch Spacing in the sidebar to rescale all spacing tokens live.",
        col()
            .w_full()
            .gap(8.0)
            .child(space_row("s1", t.spacing.s1))
            .child(space_row("s2", t.spacing.s2))
            .child(space_row("s3", t.spacing.s3))
            .child(space_row("s4", t.spacing.s4))
            .child(space_row("s5", t.spacing.s5))
            .child(space_row("s6", t.spacing.s6)),
    );

    // 3. Corner Radii
    let radius_tile = |name: &str, px: f32| {
        col()
            .w(0.0)
            .grow(1.0)
            .align(Align::Center)
            .gap(6.0)
            .pad_xy(6.0, 12.0)
            .radius(t.radii.medium)
            .fill(c.sunken)
            .border(1.0, c.line)
            .child(
                el().size(44.0, 28.0)
                    .radius(px)
                    .fill(c.raised)
                    .border(1.0, c.line_strong),
            )
            .child(
                text(name)
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.medium)
                    .color(c.text_strong),
            )
            .child(
                text(format!("{px:.0} px"))
                    .family(Family::Mono)
                    .font_size(11.0)
                    .color(c.text_muted),
            )
    };

    let radii_panel = panel(
        t,
        "Corner Radii",
        "Controlled globally by Sharp, Soft, and Round corner presets.",
        row()
            .w_full()
            .gap(8.0)
            .child(radius_tile("small", t.radii.small))
            .child(radius_tile("medium", t.radii.medium))
            .child(radius_tile("large", t.radii.large))
            .child(radius_tile("pill", t.radii.pill.min(999.0))),
    );

    // 4. Typography Ramp
    let type_row = |name: &str, size: f32, weight: u16, sample: &str, mono: bool| {
        let mut s_txt = text(sample)
            .grow(1.0)
            .min_w(0.0)
            .font_size(size)
            .weight(weight)
            .color(c.text_strong);
        if mono {
            s_txt = s_txt.family(Family::Mono);
        }
        row()
            .w_full()
            .align(Align::Center)
            .gap(12.0)
            .child(
                text(format!("{name} · {size:.0}px"))
                    .w(96.0)
                    .shrink(0.0)
                    .family(Family::Mono)
                    .font_size(11.0)
                    .color(c.text_muted),
            )
            .child(s_txt)
    };

    let type_panel = panel(
        t,
        "Typography Scale",
        "Minimum 11 px text floor across all labels, inputs, badges, and data views.",
        col()
            .w_full()
            .gap(8.0)
            .child(type_row(
                "xl",
                t.text.xl.size,
                t.text.weight.semibold,
                "Layered Native Interface",
                false,
            ))
            .child(type_row(
                "lg",
                t.text.lg.size,
                t.text.weight.semibold,
                "Section Heading",
                false,
            ))
            .child(type_row(
                "md",
                t.text.md.size,
                t.text.weight.medium,
                "Card title and primary copy",
                false,
            ))
            .child(type_row(
                "sm",
                t.text.sm.size,
                t.text.weight.regular,
                "Body copy and form labels",
                false,
            ))
            .child(type_row(
                "xs",
                t.text.xs.size,
                t.text.weight.regular,
                "Metadata, hints, and secondary captions",
                false,
            ))
            .child(type_row(
                "mono",
                t.text.xs.size,
                t.text.weight.regular,
                "inset = ((H - 2 * b) - child_h) / 2",
                true,
            )),
    );

    // 5. Vector Icon Catalog
    let icons = [
        ("Search", Builtin::Search),
        ("Settings", Builtin::Settings),
        ("Wrench", Builtin::Wrench),
        ("Folder", Builtin::Folder),
        ("File", Builtin::File),
        ("Key", Builtin::KeyRound),
        ("Check", Builtin::Check),
        ("Close", Builtin::Close),
        ("Plus", Builtin::Plus),
        ("Trash", Builtin::Trash),
        ("Pencil", Builtin::Pencil),
        ("Copy", Builtin::Copy),
        ("Send", Builtin::Send),
        ("Mail", Builtin::Mail),
        ("Calendar", Builtin::Calendar),
        ("Clock", Builtin::Clock),
        ("Eye", Builtin::Eye),
        ("Play", Builtin::Play),
        ("Volume", Builtin::Volume),
        ("Shield", Builtin::Shield),
        ("Zap", Builtin::Zap),
        ("Compass", Builtin::Compass),
        ("Inbox", Builtin::Inbox),
        ("Globe", Builtin::Globe),
    ];
    let mut icon_grid = wrap_row().w_full().gap(6.0);
    for (name, glyph) in icons {
        icon_grid = icon_grid.child(
            col()
                .w(78.0)
                .shrink(0.0)
                .align(Align::Center)
                .gap(5.0)
                .pad_xy(6.0, 8.0)
                .radius(t.radii.small)
                .fill(c.sunken)
                .border(1.0, c.line)
                .child(icon(glyph).size(16.0).color(c.text_strong).el())
                .child(text(name).font_size(11.0).color(c.text_muted)),
        );
    }
    let icons_panel = panel(
        t,
        "Vector Icon Set",
        "Crisp GPU vector icons scaled cleanly at any DPI.",
        icon_grid,
    );

    // 6. Motion, Layer Contract & Disclosure Standard
    let motion_panel = panel(
        t,
        "Motion, Layers & Disclosure Standard",
        "Strict A < B layering, unified 0.98 press scale, and Inspector expand/close choreography.",
        col()
            .w_full()
            .gap(10.0)
            .child(
                wrap_row()
                    .w_full()
                    .gap(6.0)
                    .child(Badge::new("1 Foundations").tone(Tone::Accent).build(cx))
                    .child(Badge::new("2 Primitives").tone(Tone::Neutral).build(cx))
                    .child(Badge::new("3 Controls & DataViz").tone(Tone::Neutral).build(cx))
                    .child(Badge::new("4 Modules").tone(Tone::Neutral).build(cx))
                    .child(Badge::new("5 Blocks").tone(Tone::Neutral).build(cx)),
            )
            .child(
                Collapsible::new(
                    "foundations-disclosure",
                    "Inspector disclosure animation standard",
                    s.foundations_disclosure_open,
                )
                .subtitle("slip_spring chevron + ease_height(expand_spring) + reveal_slip")
                .body(
                    col()
                        .gap(4.0)
                        .role(Role::Region)
                        .child(
                            text("Every expandable section in weft-kit shares this smooth zero-overshoot spring choreography and settles to 0 Hz idle CPU.")
                                .font_size(t.text.sm.size)
                                .color(c.text_body),
                        ),
                )
                .on_toggle(|k: &mut Kit, _, open| k.foundations_disclosure_open = open)
                .build(cx),
            ),
    );

    col()
        .w_full()
        .gap(t.spacing.s4)
        .child(colors_panel)
        .child(
            row()
                .w_full()
                .gap(t.spacing.s4)
                .child(col().w(0.0).grow(1.0).child(spacing_panel))
                .child(col().w(0.0).grow(1.0).child(radii_panel)),
        )
        .child(type_panel)
        .child(icons_panel)
        .child(motion_panel)
}
