//! Basics: the foundations every component is made of. Structure, colour, spacing, type,
//! borders, icons, breakpoints and tokens, each read live from the theme, so the Style panel and
//! the appearance in the top bar change them as you look.

use weft::{Align, Builtin, Color, Cx, El, Role, col, el, icon, row, wrap_row};
use weft_kit::{
    Breakpoint, Card, CardStyle, Collapsible, DesignSystemGallery, Divider, Heading, Layout,
    Responsive, SearchBar, SystemProfile, Tag, Text, TextInk, TokenParityTable, Tone, TypeSize,
    TypeWeight,
};

use crate::App;
use crate::doc::{DocPage, Example};

/// A token's name, what it is for, and a chip of its colour.
fn swatch(cx: &Cx, name: &str, note: &str, fill: Color) -> El<App> {
    let t = cx.theme();
    Card::new()
        .style(CardStyle::Sunken)
        .pad(t.spacing.s2)
        .child(
            row()
                .align(Align::Center)
                .gap(t.spacing.s2)
                .child(
                    el().size(28.0, 28.0)
                        .shrink(0.0)
                        .radius(t.radii.small)
                        .fill(fill)
                        .border(1.0, t.colors.line_strong),
                )
                .child(
                    col()
                        .gap(1.0)
                        .child(
                            Text::new(name)
                                .size(TypeSize::Xs)
                                .weight(TypeWeight::Semibold)
                                .ink(TextInk::Strong)
                                .build(cx),
                        )
                        .child(
                            Text::new(note)
                                .size(TypeSize::Xs)
                                .ink(TextInk::Muted)
                                .build(cx),
                        ),
                ),
        )
        .build(cx)
        .w(190.0)
        .shrink(0.0)
}

fn swatches(cx: &Cx, items: &[(&str, &str, Color)]) -> El<App> {
    let t = cx.theme();
    wrap_row()
        .w_full()
        .gap(t.spacing.s2)
        .children(items.iter().map(|(n, note, c)| swatch(cx, n, note, *c)))
}

pub fn structure(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let block = |words: &str| {
        Card::new()
            .style(CardStyle::Sunken)
            .pad(t.spacing.s3)
            .child(Text::new(words).ink(TextInk::Muted).build(cx))
            .build(cx)
    };
    let layers = [
        ("1 Foundations", Tone::Accent),
        ("2 Primitives · Effects", Tone::Neutral),
        ("3 Controls · Data", Tone::Neutral),
        ("4 Modules", Tone::Neutral),
        ("5 Blocks", Tone::Neutral),
    ];
    DocPage::of("structure")
        .once_ui("basics/structure")
        .example(
            Example::new(
                "structure-rows",
                "Rows and columns",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(Heading::new("A title").size(TypeSize::Md).build(cx))
                    .child(
                        row()
                            .w_full()
                            .gap(t.spacing.s3)
                            .child(block("One").w(0.0).grow(1.0))
                            .child(block("Two").w(0.0).grow(1.0))
                            .child(block("Three").w(0.0).grow(2.0)),
                    ),
            )
            .description("A page is columns of rows; the room between things is the gap of what holds them.")
            .code(
                r#"col()
    .gap(t.spacing.s3)
    .child(Heading::new("A title").size(TypeSize::Md).build(cx))
    .child(
        row()
            .gap(t.spacing.s3)
            .child(block("One").w(0.0).grow(1.0))
            .child(block("Two").w(0.0).grow(1.0))
            .child(block("Three").w(0.0).grow(2.0)),
    )"#,
            )
            .note("Space comes from gap and pad on the container, never from margins on the children.")
            .note("grow shares the free width; w(0.0) first makes the shares exact."),
        )
        .example(
            Example::new(
                "structure-layers",
                "The layers of the kit",
                wrap_row().w_full().gap(t.spacing.s2).children(
                    layers
                        .iter()
                        .map(|(words, tone)| Tag::new(*words).tone(*tone).build(cx)),
                ),
            )
            .description("Each layer is built from the ones before it, never the reverse.")
            .code(
                r#"use weft_kit::{foundations, primitives, controls, dataviz, modules, blocks, effects};
// Every type is also at the crate root: weft_kit::Button == weft_kit::primitives::Button."#,
            )
            .note("A control calls Button, InputShell and OptionRow; it never draws its own."),
        )
        .example(
            Example::new(
                "structure-disclosure",
                "Disclosure",
                Collapsible::new(
                    "foundations-disclosure",
                    "Shared disclosure motion",
                    s.foundation_layout.disclosure_open,
                )
                .subtitle("Chevron, height and reveal on one spring")
                .body(
                    col().role(Role::Region).child(
                        Text::new(
                            "Every expandable part of the kit opens with this motion and settles to rest.",
                        )
                        .wrap(true)
                        .build(cx),
                    ),
                )
                .on_toggle(|s: &mut App, _, open| s.foundation_layout.disclosure_open = open)
                .build(cx),
            )
            .code(
                r#"Collapsible::new("details", "Shared disclosure motion", s.open)
    .subtitle("Chevron, height and reveal on one spring")
    .body(Text::new("...").build(cx))
    .on_toggle(|s: &mut App, _, open| s.open = open)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn color(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let c = &t.colors;
    let tones = [
        Tone::Neutral,
        Tone::Accent,
        Tone::Success,
        Tone::Warning,
        Tone::Danger,
    ];
    DocPage::of("color")
        .once_ui("basics/color")
        .example(
            Example::new(
                "color-surfaces",
                "Surfaces",
                swatches(
                    cx,
                    &[
                        ("page", "The window", c.page),
                        ("raised", "Cards and overlays", c.raised),
                        ("sunken", "Wells and tracks", c.sunken),
                        ("overlay", "A tint over a surface", c.overlay),
                    ],
                ),
            )
            .description(
                "Cards, dialogs, sheets, popovers and menus share raised; there are no shadows.",
            )
            .code("let c = &cx.theme().colors;\ncol().fill(c.raised).border(1.0, c.line)"),
        )
        .example(
            Example::new(
                "color-ink",
                "Ink and lines",
                swatches(
                    cx,
                    &[
                        ("text_strong", "Titles and values", c.text_strong),
                        ("text_body", "Reading text", c.text_body),
                        ("text_muted", "Secondary words", c.text_muted),
                        ("text_faint", "Placeholders", c.text_faint),
                        ("line", "The hairline", c.line),
                        ("line_strong", "Borders of overlays", c.line_strong),
                    ],
                ),
            )
            .code("Text::new(\"Muted\").ink(TextInk::Muted).build(cx)")
            .note("Pick an ink through Text and Heading rather than a colour of the theme."),
        )
        .example(
            Example::new(
                "color-tones",
                "Accent and tones",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(swatches(
                        cx,
                        &[
                            ("accent", "The primary action", c.accent),
                            ("success", "It worked", c.success),
                            ("warning", "Look at this", c.warning),
                            ("danger", "It failed, or cannot be undone", c.danger),
                        ],
                    ))
                    .child(
                        wrap_row().gap(t.spacing.s2).children(
                            tones
                                .iter()
                                .map(|tone| Tag::new(format!("{tone:?}")).tone(*tone).build(cx)),
                        ),
                    ),
            )
            .description(
                "A Tone names a state; each part turns it into its own ink, tint and line.",
            )
            .code("Tag::new(\"Success\").tone(Tone::Success).build(cx)")
            .note(
                "The accent follows the Style panel; the tones keep their meaning in every theme.",
            ),
        )
        .build(s, cx)
}

pub fn spacing(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let steps = [
        ("s1", t.spacing.s1),
        ("s2", t.spacing.s2),
        ("s3", t.spacing.s3),
        ("s4", t.spacing.s4),
        ("s5", t.spacing.s5),
        ("s6", t.spacing.s6),
    ];
    let scale = col()
        .w_full()
        .gap(t.spacing.s2)
        .children(steps.iter().map(|(name, px)| {
            row()
                .w_full()
                .align(Align::Center)
                .gap(t.spacing.s3)
                .child(
                    Text::new(*name)
                        .mono(true)
                        .ink(TextInk::Strong)
                        .build(cx)
                        .w(36.0)
                        .shrink(0.0),
                )
                .child(
                    el().w((px * 4.5).max(8.0))
                        .h(12.0)
                        .shrink(0.0)
                        .radius(t.radii.small)
                        .fill(t.colors.accent),
                )
                .child(
                    Text::new(format!("{px:.0} px"))
                        .size(TypeSize::Xs)
                        .ink(TextInk::Muted)
                        .mono(true)
                        .build(cx),
                )
        }));
    DocPage::of("spacing")
        .once_ui("basics/spacing")
        .example(
            Example::new("spacing-scale", "The scale", scale)
                .description("Six steps; every gap and padding of the kit is one of them.")
                .code("row().gap(t.spacing.s2).pad(t.spacing.s4)")
                .note("Scaling in the Style panel rescales every step at once."),
        )
        .build(s, cx)
}

pub fn typography(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let sizes = [
        (TypeSize::Xl, "Xl", "The title of a page"),
        (TypeSize::Lg, "Lg", "The title of a section or a card"),
        (TypeSize::Md, "Md", "Reading text"),
        (TypeSize::Sm, "Sm", "The body of controls and lists"),
        (TypeSize::Xs, "Xs", "Captions, counts and hints"),
    ];
    let ramp =
        col()
            .w_full()
            .gap(t.spacing.s2)
            .children(sizes.iter().map(|(size, name, words)| {
                row()
                    .w_full()
                    .align(Align::Center)
                    .gap(t.spacing.s3)
                    .child(
                        Text::new(format!("{name} · {:.0} px", size.of(t).size))
                            .size(TypeSize::Xs)
                            .ink(TextInk::Muted)
                            .mono(true)
                            .build(cx)
                            .w(96.0)
                            .shrink(0.0),
                    )
                    .child(
                        Heading::new(*words)
                            .size(*size)
                            .weight(TypeWeight::Medium)
                            .build(cx),
                    )
            }));
    let weights = wrap_row().gap(t.spacing.s4).children(
        [
            (TypeWeight::Regular, "Regular"),
            (TypeWeight::Medium, "Medium"),
            (TypeWeight::Semibold, "Semibold"),
            (TypeWeight::Bold, "Bold"),
        ]
        .iter()
        .map(|(w, name)| Text::new(*name).size(TypeSize::Md).weight(*w).build(cx)),
    );
    let inks = wrap_row().gap(t.spacing.s4).children(
        [
            (TextInk::Strong, "Strong"),
            (TextInk::Body, "Body"),
            (TextInk::Muted, "Muted"),
            (TextInk::Faint, "Faint"),
        ]
        .iter()
        .map(|(ink, name)| Text::new(*name).size(TypeSize::Md).ink(*ink).build(cx)),
    );
    DocPage::of("typography")
        .once_ui("basics/typography")
        .example(
            Example::new("typography-scale", "The scale", ramp)
                .description("Heading and Text take a step of the scale, never a size of their own.")
                .code("Heading::new(\"Section\").size(TypeSize::Lg).build(cx)\nText::new(\"Body\").size(TypeSize::Sm).build(cx)")
                .note("11 px is the floor: nothing in the kit is set smaller."),
        )
        .example(
            Example::new(
                "typography-weights",
                "Weights and inks",
                col().gap(t.spacing.s3).child(weights).child(inks).child(
                    Text::new("inset = ((h - 2 * b) - child_h) / 2")
                        .mono(true)
                        .build(cx),
                ),
            )
            .code("Text::new(\"Muted\").weight(TypeWeight::Medium).ink(TextInk::Muted).build(cx)\nText::new(\"x = 1\").mono(true).build(cx)"),
        )
        .build(s, cx)
}

pub fn border(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let c = &t.colors;
    let radii = [
        ("small", t.radii.small),
        ("medium", t.radii.medium),
        ("large", t.radii.large),
        ("pill", t.radii.pill.min(999.0)),
    ];
    let tiles = row()
        .w_full()
        .gap(t.spacing.s2)
        .children(radii.iter().map(|(name, px)| {
            Card::new()
                .style(CardStyle::Sunken)
                .pad(t.spacing.s3)
                .child(
                    col()
                        .w_full()
                        .align(Align::Center)
                        .gap(t.spacing.s1)
                        .child(
                            el().size(56.0, 32.0)
                                .radius(*px)
                                .fill(c.raised)
                                .border(1.0, c.line_strong),
                        )
                        .child(
                            Text::new(*name)
                                .size(TypeSize::Xs)
                                .ink(TextInk::Strong)
                                .build(cx),
                        )
                        .child(
                            Text::new(format!("{px:.0} px"))
                                .size(TypeSize::Xs)
                                .ink(TextInk::Muted)
                                .mono(true)
                                .build(cx),
                        ),
                )
                .build(cx)
                .w(0.0)
                .grow(1.0)
        }));
    DocPage::of("border")
        .once_ui("basics/border")
        .example(
            Example::new("border-radii", "Radii", tiles)
                .description("Four radii; Sharp, Soft and Round in the Style panel set them all.")
                .code("col().radius(t.radii.medium)\nCard::new().style(CardStyle::Panel) // medium; Raised is large"),
        )
        .example(
            Example::new(
                "border-lines",
                "Lines",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(Divider::horizontal().build(cx))
                    .child(Divider::horizontal().label("or").build(cx))
                    .child(
                        row()
                            .h(32.0)
                            .gap(t.spacing.s3)
                            .align(Align::Center)
                            .child(Text::new("Left").build(cx))
                            .child(Divider::vertical().build(cx))
                            .child(Text::new("Right").build(cx)),
                    ),
            )
            .description("One hairline in the line colour; overlays use line_strong.")
            .code("Divider::horizontal().label(\"or\").build(cx)\nDivider::vertical().build(cx)"),
        )
        .build(s, cx)
}

pub fn icons(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let c = &t.colors;
    let query = s.foundation_layout.icon_query.trim().to_lowercase();
    let shown: Vec<Builtin> = Builtin::ALL
        .iter()
        .copied()
        .filter(|b| query.is_empty() || b.name().contains(&query))
        .collect();
    let grid = wrap_row()
        .key("icons-grid")
        .w_full()
        .gap(t.spacing.s1)
        .children(shown.iter().map(|b| {
            col()
                .w(92.0)
                .shrink(0.0)
                .align(Align::Center)
                .gap(t.spacing.s1)
                .pad_xy(t.spacing.s1, t.spacing.s2)
                .radius(t.radii.small)
                .fill(c.sunken)
                .border(1.0, c.line)
                .child(icon(*b).size(18.0).color(c.text_strong).el())
                .child(
                    Text::new(b.name())
                        .size(TypeSize::Xs)
                        .ink(TextInk::Muted)
                        .max_lines(1)
                        .build(cx),
                )
        }));
    let set = col()
        .w_full()
        .gap(t.spacing.s3)
        .child(
            SearchBar::new(
                "icons-search",
                "Filter icons",
                s.foundation_layout.icon_query.clone(),
            )
            .placeholder("Filter icons by name")
            .matches(usize::from(!shown.is_empty()), shown.len())
            .on_change(|s: &mut App, _, q| s.foundation_layout.icon_query = q)
            .on_clear(|s: &mut App, _| s.foundation_layout.icon_query.clear())
            .build(cx),
        )
        .child(
            Text::new(format!("{} of {} icons", shown.len(), Builtin::ALL.len()))
                .size(TypeSize::Xs)
                .ink(TextInk::Muted)
                .build(cx)
                .key("icons-count"),
        )
        .child(grid);
    DocPage::of("icons")
        .once_ui("basics/icons")
        .example(
            Example::new("icons-set", "The built-in set", set)
                .description("24 by 24 vector drawings with 1.5 px strokes, drawn crisp at any scale.")
                .code("icon(Builtin::Search).size(16.0).color(c.text_strong).el()\nButton::new(\"save\", \"Save\").icon(Builtin::Check)")
                .note("IconProvider::new().replace(Builtin::Search, my_icon).install() draws an app's own icon in place of a built-in."),
        )
        .build(s, cx)
}

pub fn breakpoints(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let layout = Layout::of(cx);
    let now = layout.breakpoint();
    let bands = col()
        .w_full()
        .gap(t.spacing.s1)
        .children(Breakpoint::ALL.iter().map(|b| {
            let upto = b
                .max_width()
                .map_or("above 1440 px".to_string(), |w| format!("up to {w:.0} px"));
            row()
                .w_full()
                .align(Align::Center)
                .gap(t.spacing.s3)
                .child(
                    Text::new(format!("{b:?}"))
                        .mono(true)
                        .ink(TextInk::Strong)
                        .build(cx)
                        .w(48.0)
                        .shrink(0.0),
                )
                .child(Text::new(upto).ink(TextInk::Muted).build(cx).grow(1.0))
                .child(if *b == now {
                    Tag::new("Now").tone(Tone::Accent).build(cx)
                } else {
                    el()
                })
        }));
    let columns = Responsive::new(4).at(Breakpoint::M, 2).at(Breakpoint::S, 1);
    DocPage::of("breakpoints")
        .once_ui("basics/responsive")
        .example(
            Example::new("breakpoints-bands", "The bands", bands)
                .description(format!(
                    "The window is {:.0} px wide: the {now:?} band.",
                    layout.width()
                ))
                .code("let layout = Layout::of(cx);\nif layout.at_most(Breakpoint::S) { /* one column */ }"),
        )
        .example(
            Example::new(
                "breakpoints-responsive",
                "A value per band",
                Text::new(format!(
                    "Columns here: {} (4 wide, 2 from M down, 1 from S down)",
                    layout.resolve(&columns)
                ))
                .build(cx)
                .key("breakpoints-columns"),
            )
            .code("let columns = Responsive::new(4).at(Breakpoint::M, 2).at(Breakpoint::S, 1);\nGrid::new().columns(layout.resolve(&columns))"),
        )
        .build(s, cx)
}

pub fn tokens(s: &App, cx: &Cx) -> El<App> {
    let st = &s.foundation_layout;
    let systems =
        DesignSystemGallery::new("tokens-system", SystemProfile::presets(), st.token_system)
            .on_select(|s: &mut App, _, idx| {
                let st = &mut s.foundation_layout;
                st.token_system = idx;
                let name = SystemProfile::presets()
                    .get(idx)
                    .map_or("System".to_string(), |p| p.name.clone());
                st.token_note = format!("Selected system: {name}");
            })
            .on_apply(|s: &mut App, _, name| {
                s.foundation_layout.token_note = format!("Applied {name} design tokens");
            })
            .build(cx);
    let parity = TokenParityTable::new("tokens-parity", st.tokens.clone(), st.token_filter)
        .on_filter(|s: &mut App, _, group| {
            let st = &mut s.foundation_layout;
            st.token_filter = group;
            st.token_note = match group {
                Some(g) => format!("Filtered tokens: {}", g.label()),
                None => "Showing all design tokens".into(),
            };
        })
        .on_toggle_sync(|s: &mut App, _, path| {
            let st = &mut s.foundation_layout;
            if let Some(v) = st.tokens.iter_mut().find(|v| v.path == path) {
                v.synced = !v.synced;
                st.token_note = format!(
                    "{}: {}",
                    v.path,
                    if v.synced { "Synced" } else { "Override" }
                );
            }
        })
        .build(cx);
    let note = Text::new(if st.token_note.is_empty() {
        "Pick a system, filter the variables or toggle their parity.".to_string()
    } else {
        st.token_note.clone()
    })
    .ink(TextInk::Muted)
    .build(cx)
    .key("tokens-note");
    DocPage::of("tokens")
        .example(
            Example::new("tokens-systems", "Design systems", systems)
                .description(
                    "Distinct systems side by side: palette, radius, type voice and live controls.",
                )
                .code(
                    r#"DesignSystemGallery::new("systems", SystemProfile::presets(), s.system)
    .on_select(|s: &mut App, _, idx| s.system = idx)
    .build(cx)"#,
                ),
        )
        .example(
            Example::new(
                "tokens-parity-example",
                "Token parity",
                col()
                    .w_full()
                    .gap(cx.theme().spacing.s2)
                    .child(parity)
                    .child(note),
            )
            .description(
                "Each variable of the design file beside its value in code, synced or overridden.",
            )
            .code(
                r#"TokenParityTable::new("parity", s.tokens.clone(), s.filter)
    .on_filter(|s: &mut App, _, group| s.filter = group)
    .on_toggle_sync(|s: &mut App, _, path| { /* flip the variable at path */ })
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}
