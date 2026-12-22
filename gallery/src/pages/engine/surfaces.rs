//! Fills, borders, radii, shadows, opacity and clipping.

use weft::{Align, BlendMode, Color, ColorExt, Shadow, Theme, col, el, row, text};

use super::parts::{View, caption, ink_on, section, tag, tile};
use super::paths;

/// A demo box with its name under it.
fn labelled(t: &Theme, name: &str, shape: View) -> View {
    col()
        .gap(t.spacing.s1)
        .align(Align::Start)
        .child(shape)
        .child(tag(t, name))
}

fn fills(t: &Theme) -> View {
    let c = &t.colors;
    let item = |name: &str, fill: Color| {
        labelled(
            t,
            name,
            el().size(64.0, 44.0)
                .radius(t.radii.small)
                .fill(fill)
                .border(1.0, c.line),
        )
    };
    section(
        t,
        "Fills",
        row()
            .gap(t.spacing.s3)
            .child(item("page", c.page))
            .child(item("raised", c.raised))
            .child(item("sunken", c.sunken))
            .child(item("overlay", c.overlay))
            .child(item("accent", c.accent)),
    )
}

fn borders(t: &Theme) -> View {
    let c = &t.colors;
    let item = |name: &str, width: f32, color: Color| {
        labelled(
            t,
            name,
            el().size(64.0, 44.0)
                .radius(t.radii.small)
                .fill(c.raised)
                .border(width, color),
        )
    };
    section(
        t,
        "Borders",
        row()
            .gap(t.spacing.s3)
            .child(item("1 line", 1.0, c.line))
            .child(item("1 strong", 1.0, c.line_strong))
            .child(item("2 accent", 2.0, c.accent))
            .child(item("4 danger", 4.0, c.danger)),
    )
}

fn radii(t: &Theme) -> View {
    let c = &t.colors;
    let r = &t.radii;
    let item = |name: &str, radius: f32| {
        labelled(
            t,
            name,
            el().size(64.0, 44.0)
                .radius(radius)
                .fill(c.accent.with_alpha(0.16))
                .border(1.5, c.accent),
        )
    };
    section(
        t,
        "Radii",
        row()
            .gap(t.spacing.s3)
            .child(item("none", 0.0))
            .child(item("small", r.small))
            .child(item("medium", r.medium))
            .child(item("large", r.large))
            .child(item("pill", r.pill)),
    )
}

/// Boxes with only some corners round: a strip of tabs, a segmented control, a bubble.
fn corners(t: &Theme) -> View {
    let c = &t.colors;
    let r = t.radii.large;
    let tab = |key: &str, name: &str, on: bool| {
        row()
            .key(key)
            .h(34.0)
            .pad_xy(t.spacing.s4, 0.0)
            .align(Align::Center)
            .radius_corners([r, r, 0.0, 0.0])
            .fill(if on { c.raised } else { c.sunken })
            .border(1.0, c.line_strong)
            .child(text(name).font_size(t.text.sm.size).color(if on {
                c.text_strong
            } else {
                c.text_muted
            }))
    };
    let segment = |key: &str, name: &str, radii: [f32; 4]| {
        row()
            .key(key)
            .size(64.0, 32.0)
            .shrink(0.0)
            .center()
            .radius_corners(radii)
            .fill(c.accent.with_alpha(0.16))
            .border(1.0, c.accent)
            .child(text(name).font_size(t.text.sm.size).color(c.text_strong))
    };
    let (m, z) = (t.radii.medium, 0.0);
    let bubble = |key: &str, name: &str, radii: [f32; 4], fill: Color| {
        labelled(
            t,
            name,
            el().key(key)
                .size(88.0, 44.0)
                .radius_corners(radii)
                .fill(fill),
        )
    };
    section(
        t,
        "Corners",
        col()
            .gap(t.spacing.s3)
            .child(
                row()
                    .gap(t.spacing.s1)
                    .child(tab("corner-tab-a", "Files", true))
                    .child(tab("corner-tab-b", "Recent", false))
                    .child(tab("corner-tab-c", "Shared", false)),
            )
            .child(
                row()
                    .child(segment("corner-seg-a", "Day", [m, z, z, m]))
                    .child(segment("corner-seg-b", "Week", [z; 4]))
                    .child(segment("corner-seg-c", "Month", [z, m, m, z])),
            )
            .child(
                row()
                    .gap(t.spacing.s3)
                    .child(bubble("corner-sent", "sent", [m, m, 2.0, m], c.accent))
                    .child(bubble("corner-got", "received", [m, m, m, 2.0], c.sunken)),
            )
            .child(caption(
                t,
                "radius_corners([top left, top right, bottom right, bottom left]).",
            )),
    )
}

fn shadows(t: &Theme) -> View {
    let c = &t.colors;
    let item = |name: &str, shadow: weft::Shadow| {
        labelled(
            t,
            name,
            el().size(72.0, 48.0)
                .radius(t.radii.medium)
                .fill(c.raised)
                .shadow(shadow),
        )
    };
    // Several at once, the first drawn on top.
    let stacked = |key: &str, name: &str, shadows: Vec<weft::Shadow>| {
        labelled(
            t,
            name,
            el().key(key)
                .size(72.0, 48.0)
                .radius(t.radii.medium)
                .fill(c.raised)
                .shadows(shadows),
        )
    };
    let ring = weft::Shadow::new(0.0, 0.0, 0.0, 2.0, c.accent.mix(Color::TRANSPARENT, 0.45));
    let tray = |row: View| {
        row.gap(t.spacing.s5)
            .pad(t.spacing.s4)
            .fill(c.page)
            .radius(t.radii.medium)
    };
    section(
        t,
        "Shadows",
        col()
            .gap(t.spacing.s3)
            .child(
                tray(row())
                    .child(item("low", t.shadows.low))
                    .child(item("mid", t.shadows.mid))
                    .child(item("high", t.shadows.high)),
            )
            .child(
                tray(row())
                    .child(stacked(
                        "shadows-pair",
                        "low + high",
                        vec![t.shadows.low, t.shadows.high],
                    ))
                    .child(stacked(
                        "shadows-ring",
                        "ring + mid",
                        vec![ring, t.shadows.mid],
                    ))
                    .child(stacked(
                        "shadows-three",
                        "three",
                        vec![ring, t.shadows.low, t.shadows.high],
                    )),
            )
            .child(caption(
                t,
                "More than one shadow on an element: the first is on top.",
            )),
    )
}

fn opacity(t: &Theme) -> View {
    let c = &t.colors;
    let item = |pct: u32| {
        labelled(
            t,
            &format!("{pct}%"),
            el().size(64.0, 44.0)
                .radius(t.radii.small)
                .fill(c.accent)
                .opacity(pct as f32 / 100.0)
                .center()
                .child(
                    text("Aa")
                        .font_size(t.text.md.size)
                        .weight(t.text.weight.bold)
                        .color(ink_on(c.accent)),
                ),
        )
    };
    section(
        t,
        "Opacity",
        col()
            .gap(t.spacing.s2)
            .child(
                row()
                    .gap(t.spacing.s3)
                    .child(item(100))
                    .child(item(70))
                    .child(item(40))
                    .child(item(15)),
            )
            .child(caption(t, "It applies to the box and what is in it.")),
    )
}

fn clipping(t: &Theme) -> View {
    let c = &t.colors;
    // A disc bigger than the box it sits in, hanging out of its corner.
    let disc = || {
        el().absolute()
            .left(64.0)
            .top(4.0)
            .size(56.0, 56.0)
            .radius(28.0)
            .fill(c.accent.with_alpha(0.75))
    };
    let frame = || {
        el().size(96.0, 64.0)
            .radius(t.radii.large)
            .fill(c.sunken)
            .border(1.0, c.line_strong)
    };
    section(
        t,
        "Clip",
        row()
            .gap(t.spacing.s7)
            .child(labelled(
                t,
                "not clipped",
                frame().key("frame-open").child(disc()),
            ))
            .child(labelled(
                t,
                "clipped",
                frame().key("frame-clipped").clip().child(disc()),
            )),
    )
}

/// Inset shadows: drawn inside the box, over its fill, as a pressed-in field or a well.
fn inset(t: &Theme) -> View {
    let c = &t.colors;
    let ink = t.shadows.high.color.with_alpha(0.4);
    let item = |key: &str, name: &str, shadows: Vec<Shadow>| {
        labelled(
            t,
            name,
            el().key(key)
                .size(72.0, 48.0)
                .radius(t.radii.medium)
                .fill(c.raised)
                .border(1.0, c.line)
                .shadows(shadows),
        )
    };
    section(
        t,
        "Inset shadow",
        col()
            .gap(t.spacing.s3)
            .child(
                row()
                    .gap(t.spacing.s3)
                    .child(item(
                        "inset-top",
                        "from the top",
                        vec![Shadow::inset(0.0, 3.0, 6.0, 0.0, ink)],
                    ))
                    .child(item(
                        "inset-all",
                        "all round",
                        vec![Shadow::inset(0.0, 0.0, 8.0, 0.0, ink)],
                    ))
                    .child(item(
                        "inset-and-out",
                        "inset + outer",
                        vec![t.shadows.low, Shadow::inset(0.0, 2.0, 4.0, 0.0, ink)],
                    )),
            )
            .child(caption(
                t,
                "An inset shadow lies on the fill and stays inside the border.",
            )),
    )
}

/// Linear and radial gradients as backgrounds, with their corners rounded.
fn gradients(t: &Theme) -> View {
    let c = &t.colors;
    let swatch = |key: &str, name: &str, shape: View| {
        labelled(
            t,
            name,
            shape.key(key).size(96.0, 64.0).radius(t.radii.medium),
        )
    };
    section(
        t,
        "Gradients",
        col()
            .gap(t.spacing.s3)
            .child(
                row()
                    .gap(t.spacing.s3)
                    .child(swatch(
                        "grad-linear",
                        "90°",
                        el().linear_gradient(90.0, [(0.0, c.accent), (1.0, c.success)]),
                    ))
                    .child(swatch(
                        "grad-angled",
                        "135°, three stops",
                        el().linear_gradient(
                            135.0,
                            [(0.0, c.accent), (0.5, c.warning), (1.0, c.danger)],
                        ),
                    ))
                    .child(swatch(
                        "grad-radial",
                        "radial",
                        el().fill(c.accent)
                            .radial_gradient([(0.0, c.on_accent), (1.0, c.accent)]),
                    )),
            )
            .child(
                row()
                    .gap(t.spacing.s3)
                    .child(swatch(
                        "grad-conic",
                        "conic",
                        el().conic_gradient([(0.0, c.accent), (0.5, c.success), (1.0, c.accent)]),
                    ))
                    .child(labelled(
                        t,
                        "a slow gradient, 8 levels over 200 px",
                        el().key("grad-dither")
                            .size(204.0, 64.0)
                            .radius(t.radii.medium)
                            .linear_gradient(
                                90.0,
                                [(0.0, Color::hex(0x303030)), (1.0, Color::hex(0x383838))],
                            ),
                    )),
            )
            .child(caption(
                t,
                "linear_gradient(angle, stops) runs clockwise from up: 0° is up, 90° to the right. \
                 radial_gradient starts at the middle and reaches the farthest corner; \
                 conic_gradient turns round it. All are dithered, so a slow one has no steps.",
            )),
    )
}

/// Frosted glass over stripes, two boxes that multiply, and boxes turned and scaled.
fn glass_and_transforms(t: &Theme) -> View {
    let c = &t.colors;
    let stripes = [c.accent, c.success, c.warning, c.danger];
    let stage = |blur: f32, key: &str| {
        let mut bars = row().size(144.0, 72.0).radius(t.radii.medium).clip();
        for i in 0..12 {
            bars = bars.child(el().w(12.0).fill(stripes[i % stripes.len()]));
        }
        let mut glass = el()
            .key(key)
            .absolute()
            .left(24.0)
            .top(14.0)
            .size(96.0, 44.0)
            .radius(t.radii.medium)
            .fill(c.raised.with_alpha(0.35))
            .border(1.0, c.line)
            .center()
            .child(tag(t, "glass"));
        if blur > 0.0 {
            glass = glass.backdrop_blur(blur);
        }
        el().size(144.0, 72.0).child(bars).child(glass)
    };
    let blend = |mode: BlendMode, key: &str| {
        el().size(96.0, 56.0)
            .child(
                el().absolute()
                    .left(0.0)
                    .top(0.0)
                    .size(56.0, 56.0)
                    .radius(28.0)
                    .fill(c.accent),
            )
            .child(
                el().key(key)
                    .absolute()
                    .left(36.0)
                    .top(0.0)
                    .size(56.0, 56.0)
                    .radius(28.0)
                    .fill(c.warning)
                    .blend(mode),
            )
    };
    let turned = |key: &str, name: &str, shape: View| {
        labelled(
            t,
            name,
            el().size(64.0, 64.0).center().child(shape.key(key)),
        )
    };
    section(
        t,
        "Backdrop blur, blend, rotate and scale",
        col()
            .gap(t.spacing.s3)
            .child(
                row()
                    .gap(t.spacing.s4)
                    .child(labelled(t, "no blur", stage(0.0, "glass-clear")))
                    .child(labelled(t, "backdrop_blur(6)", stage(6.0, "glass-blurred"))),
            )
            .child(
                row()
                    .gap(t.spacing.s4)
                    .child(labelled(
                        t,
                        "normal",
                        blend(BlendMode::Normal, "blend-normal"),
                    ))
                    .child(labelled(
                        t,
                        "multiply",
                        blend(BlendMode::Multiply, "blend-multiply"),
                    )),
            )
            .child(
                row()
                    .gap(t.spacing.s4)
                    .child(turned(
                        "turn-rotated",
                        "rotate(20)",
                        tile(t, "20°", c.accent).size(44.0, 28.0).rotate(20.0),
                    ))
                    .child(turned(
                        "turn-scaled",
                        "scale_xy(1.4, 0.8)",
                        tile(t, "x", c.success).size(36.0, 36.0).scale_xy(1.4, 0.8),
                    ))
                    .child(turned(
                        "turn-both",
                        "rotate + scale",
                        tile(t, "both", c.warning)
                            .size(36.0, 28.0)
                            .scale(1.3)
                            .rotate(-30.0),
                    )),
            )
            .child(caption(
                t,
                "A turned or scaled box is found by the pointer where it is drawn; layout does not \
                 see the transform. Blur and blend need a layer, so use them where they show.",
            )),
    )
}

pub fn surfaces(t: &Theme) -> View {
    let s = &t.spacing;
    row()
        .gap(s.s4)
        .align(Align::Start)
        .child(
            col()
                .w(0.0)
                .grow(1.0)
                .gap(s.s4)
                .child(fills(t))
                .child(radii(t))
                .child(corners(t))
                .child(opacity(t))
                .child(gradients(t)),
        )
        .child(
            col()
                .w(0.0)
                .grow(1.0)
                .gap(s.s4)
                .child(borders(t))
                .child(shadows(t))
                .child(clipping(t))
                .child(paths::clips(t))
                .child(inset(t))
                .child(glass_and_transforms(t)),
        )
}
