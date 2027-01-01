//! Surfaces: what content sits on. Card, Background, Fade, Banner, Book, Accordion and
//! Collapsible (with the Disclosure header they are built on).

use weft::{Align, Builtin, Cx, El, Justify, col, row, wrap_row};
use weft_kit::{
    Accordion, AccordionItem, Background, BackgroundVariant, Banner, BannerVariant, Book, Button,
    ButtonSize, ButtonVariant, Card, CardStyle, Collapsible, Disclosure, DisclosureSize, DotsLayer,
    Fade, FadeEdge, FadeStyle, GradientLayer, GridLayer, Heading, LinesLayer, List, ListItem,
    ScrollShadow, Segmented, Tag, Text, TextInk, Tone, TypeSize, TypeWeight,
};

use super::st;
use crate::App;
use crate::doc::{DocPage, Example, demos, readout, stage_w};

pub fn card(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let ls = &s.foundation_layout.layout;
    let body = |title: &str, words: &str| {
        col()
            .gap(t.spacing.s1)
            .child(
                Text::new(title)
                    .weight(TypeWeight::Semibold)
                    .ink(TextInk::Strong)
                    .build(cx),
            )
            .child(
                Text::new(words)
                    .size(TypeSize::Xs)
                    .ink(TextInk::Muted)
                    .wrap(true)
                    .build(cx),
            )
    };
    // Three to a row, each row as wide as the example.
    let grid = |cells: Vec<El<App>>| {
        let mut rows = col().w_full().gap(t.spacing.s3);
        let mut cells = cells.into_iter().peekable();
        while cells.peek().is_some() {
            rows = rows.child(
                row()
                    .w_full()
                    .gap(t.spacing.s3)
                    .children(cells.by_ref().take(3).map(|c| c.w(0.0).grow(1.0))),
            );
        }
        rows
    };
    let styles = [
        ("Raised", CardStyle::Raised, "A card on a page."),
        ("Panel", CardStyle::Panel, "A section of a form."),
        ("Sunken", CardStyle::Sunken, "A step down inside a card."),
        (
            "Tone(Success)",
            CardStyle::Tone(Tone::Success),
            "Says how something is.",
        ),
        ("Ghost", CardStyle::Ghost, "Framed when hovered."),
        ("Outline", CardStyle::Outline, "A frame on any surface."),
        ("Soft", CardStyle::Soft, "Filled, and quiet about it."),
        ("Well", CardStyle::Well, "Cut into what holds it."),
        (
            "Elevated",
            CardStyle::Elevated,
            "One tone up from the page.",
        ),
    ];
    // On the page's own tone, where each surface shows for what it is.
    let backdrop = |cards: El<App>| {
        col()
            .w_full()
            .pad(t.spacing.s4)
            .radius(t.radii.large)
            .fill(t.colors.page)
            .child(cards)
    };
    let style_row = grid(
        styles
            .iter()
            .map(|(name, style, words)| {
                Card::new()
                    .key(format!("card-style-{}", name.to_lowercase()))
                    .style(*style)
                    .pad(t.spacing.s4)
                    .child(body(name, words))
                    .build(cx)
            })
            .collect(),
    );
    let style_row = backdrop(style_row);

    let lifts = [
        ("Elevated", CardStyle::Elevated, "Lifts one tone more."),
        ("Soft", CardStyle::Soft, "Its wash deepens."),
        ("Outline", CardStyle::Outline, "Its line firms up."),
    ];
    let lift_row = grid(
        lifts
            .iter()
            .map(|(name, style, words)| {
                Card::new()
                    .key(format!("card-lift-{}", name.to_lowercase()))
                    .style(*style)
                    .pad(t.spacing.s4)
                    .on_press(format!("{name} card"), |s: &mut App, _| {
                        st(s).card_presses += 1;
                    })
                    .child(body(name, words))
                    .build(cx)
            })
            .collect(),
    );
    let lift_row = backdrop(lift_row);

    let media = Card::new()
        .key("card-media")
        .style(CardStyle::Elevated)
        .pad(t.spacing.s4)
        .media(
            Background::new("card-media-art")
                .height(132.0)
                .variant(BackgroundVariant::Mesh)
                .build(cx),
        )
        .child(body(
            "Field notes",
            "Twelve short essays on building interfaces that feel quick.",
        ))
        .child(
            row()
                .gap(t.spacing.s2)
                .child(Tag::new("Essays").build(cx))
                .child(Tag::new("12 min").build(cx)),
        )
        .build(cx)
        .w(stage_w(cx, 320.0));

    let divided = Card::new()
        .key("card-divided")
        .pad(t.spacing.s4)
        .header(
            row()
                .w_full()
                .align(Align::Center)
                .gap(t.spacing.s2)
                .child(
                    Text::new("Deploy settings")
                        .weight(TypeWeight::Semibold)
                        .ink(TextInk::Strong)
                        .build(cx)
                        .grow(1.0),
                )
                .child(Tag::new("Production").tone(Tone::Success).build(cx)),
        )
        .child(
            Text::new("Every push to the main branch builds and ships to the production site once its checks pass.")
                .size(TypeSize::Sm)
                .ink(TextInk::Muted)
                .wrap(true)
                .build(cx),
        )
        .footer(
            row()
                .w_full()
                .justify(Justify::End)
                .gap(t.spacing.s2)
                .child(
                    Button::new("card-divided-cancel", "Cancel")
                        .variant(ButtonVariant::Ghost)
                        .size(ButtonSize::Small)
                        .build(cx),
                )
                .child(
                    Button::new("card-divided-save", "Save")
                        .size(ButtonSize::Small)
                        .build(cx),
                ),
        )
        .build(cx)
        .w(stage_w(cx, 420.0));

    let presses = ls.card_presses;
    let pressable = col()
        .gap(t.spacing.s2)
        .child(
            Card::new()
                .key("card-press")
                .on_press("Open the weft project", |s: &mut App, _| {
                    st(s).card_presses += 1;
                })
                .child(
                    row()
                        .align(Align::Center)
                        .gap(t.spacing.s3)
                        .child(Tag::new("Rust").tone(Tone::Accent).build(cx))
                        .child(
                            body("weft", "A native UI toolkit. Press the card to open it.")
                                .grow(1.0),
                        ),
                )
                .build(cx)
                .w(stage_w(cx, 360.0)),
        )
        .child(readout(
            cx,
            "card-press-readout",
            format!(
                "Opened {presses} time{}",
                if presses == 1 { "" } else { "s" }
            ),
        ));

    let plans = [
        ("Hobby", "$0 a month", "One project, community help."),
        ("Pro", "$12 a month", "Every project, email help."),
        ("Team", "$40 a month", "Seats, roles and an audit log."),
    ];
    let plan_cards = row()
        .w_full()
        .gap(t.spacing.s3)
        .children(plans.iter().enumerate().map(|(i, (name, price, words))| {
            Card::new()
                .key(format!("card-plan-{i}"))
                .selected(ls.card_plan == i)
                .on_press(format!("{name} plan"), move |s: &mut App, _| {
                    st(s).card_plan = i;
                })
                .child(
                    col()
                        .gap(t.spacing.s1)
                        .child(Text::new(*name).weight(TypeWeight::Semibold).build(cx))
                        .child(Heading::new(*price).size(TypeSize::Md).build(cx))
                        .child(
                            Text::new(*words)
                                .size(TypeSize::Xs)
                                .ink(TextInk::Muted)
                                .wrap(true)
                                .build(cx),
                        ),
                )
                .build(cx)
                .w(0.0)
                .grow(1.0)
        }));
    let selectable = col()
        .w_full()
        .gap(t.spacing.s2)
        .child(plan_cards)
        .child(readout(
            cx,
            "card-plan-readout",
            format!("Chosen: {}", plans[ls.card_plan].0),
        ));

    let extended_cards = demos(cx).children(
        [
            ("Frosted", CardStyle::Frosted, "Translucent glass backdrop"),
            ("Dashed", CardStyle::Dashed, "Draft or add-item slot"),
            (
                "Accent bar",
                CardStyle::AccentBar(Tone::Accent),
                "Leading semantic stripe",
            ),
            ("Flat", CardStyle::Flat, "Borderless clean surface"),
            ("Gradient", CardStyle::Gradient, "Subtle tinted wash"),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (name, style, desc))| {
            Card::new()
                .key(format!("card-ext-{i}"))
                .style(style)
                .pad(t.spacing.s3)
                .child(Text::new(name).weight(TypeWeight::Semibold).build(cx))
                .child(
                    Text::new(desc)
                        .size(TypeSize::Xs)
                        .ink(TextInk::Muted)
                        .build(cx),
                )
                .build(cx)
                .w(180.0)
        }),
    );

    DocPage::of("card")
        .example(
            Example::new("card-styles", "Styles", style_row)
                .code(
                    r#"Card::new()
    .style(CardStyle::Tone(Tone::Success))
    .pad(t.spacing.s3)
    .child(content)
    .build(cx)"#,
                )
                .note("Cards share the raised surface of dialogs and menus; there are no shadows.")
                .note("Outline, Soft, Well and Elevated climb the theme's own surfaces and lines: depth is tone and a hairline."),
        )
        .example(
            Example::new("card-lift", "Lift by tone", lift_row)
                .description("Pressable, each style answers the pointer in its own way, without a shadow.")
                .code(
                    r#"Card::new()
    .style(CardStyle::Elevated)
    .on_press("Elevated card", |s: &mut App, _| s.open())
    .child(content)
    .build(cx)"#,
                ),
        )
        .example(
            Example::new(
                "card-media-example",
                "Media",
                demos(cx).align(Align::Start).child(media).child(divided),
            )
            .description("A picture flush with the top edge, and a header and footer parted by hairlines.")
            .code(
                r#"Card::new()
    .style(CardStyle::Elevated)
    .media(Background::new("art").height(132.0).variant(BackgroundVariant::Mesh).build(cx))
    .child(content)
    .build(cx);
Card::new()
    .header(row().child(title).child(tag))
    .child(words)
    .footer(row().justify(Justify::End).child(cancel).child(save))
    .build(cx)"#,
            )
            .note("The media's top corners curve inside the card's; the header and footer take the card's room on every side."),
        )
        .example(
            Example::new("card-pressable", "Pressable", pressable)
                .description("Given a press, the whole card is one button: it shows hover, press and the focus ring.")
                .code(
                    r#"Card::new()
    .on_press("Open the weft project", |s: &mut App, _| s.open_project())
    .child(content)
    .build(cx)"#,
                )
                .note("The label names the card for tools, since its content is read as one button."),
        )
        .example(
            Example::new("card-selectable", "Selected", selectable)
                .description("The chosen card of a set has an accent line round it on a wash of the accent.")
                .code(
                    r#"Card::new()
    .selected(s.plan == i)
    .on_press("Pro plan", move |s: &mut App, _| s.plan = i)
    .child(content)
    .build(cx)"#,
                )
                .note("A card that stands for a radio or a check adds that role and its checked state itself."),
        )
        .example(
            Example::new("card-extended", "Frosted, dashed, accent bar, flat & gradient", extended_cards)
                .description("Additional surface treatments: frosted backdrop blur, dashed drop-slot outline, leading tone bar, borderless flat card, and subtle tinted gradient.")
                .code(
                    r#"Card::new().style(CardStyle::Frosted).child(content).build(cx);
Card::new().style(CardStyle::Dashed).child(content).build(cx);
Card::new().style(CardStyle::AccentBar(Tone::Accent)).child(content).build(cx);"#,
                ),
        )
        .build(s, cx)
}

/// Every look of the Background, with the name its title shows.
const BACKGROUND_LOOKS: [(BackgroundVariant, &str); 12] = [
    (BackgroundVariant::DotGrid, "Dot grid"),
    (BackgroundVariant::FadedGrid, "Faded grid"),
    (BackgroundVariant::Glow, "Glow"),
    (BackgroundVariant::Mesh, "Mesh"),
    (BackgroundVariant::Grain, "Grain"),
    (BackgroundVariant::Diagonal, "Diagonal"),
    (BackgroundVariant::Spotlight, "Spotlight"),
    (BackgroundVariant::PlusGrid, "Plus grid"),
    (BackgroundVariant::Concentric, "Concentric"),
    (BackgroundVariant::HexGrid, "Hex grid"),
    (BackgroundVariant::Aurora, "Aurora"),
    (BackgroundVariant::Stripes, "Stripes"),
];

pub fn background(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let ls = &s.foundation_layout.layout;
    let masked = ls.background_masked;
    let title = |words: &str| {
        col()
            .w(stage_w(cx, 360.0))
            .h(180.0)
            .center()
            .child(Heading::new(words).size(TypeSize::Lg).build(cx))
    };
    let mask = |b: Background<App>| if masked { b.mask(0.5, 0.5, 220.0) } else { b };
    let layers = [
        mask(
            Background::new("background-gradient")
                .size(360.0, 180.0)
                .radius(t.radii.large)
                .gradient(GradientLayer {
                    at: (0.5, 0.0),
                    ..GradientLayer::default()
                }),
        )
        .child(title("Gradient")),
        mask(
            Background::new("background-dots")
                .size(360.0, 180.0)
                .radius(t.radii.large)
                .dots(DotsLayer::default()),
        )
        .child(title("Dots")),
        mask(
            Background::new("background-grid")
                .size(360.0, 180.0)
                .radius(t.radii.large)
                .grid(GridLayer {
                    cell: 24.0,
                    dash: Some((3.0, 3.0)),
                    ..GridLayer::default()
                }),
        )
        .child(title("Grid")),
        mask(
            Background::new("background-lines")
                .size(360.0, 180.0)
                .radius(t.radii.large)
                .lines(LinesLayer {
                    spacing: 10.0,
                    opacity: 0.7,
                    ..LinesLayer::default()
                }),
        )
        .child(title("Lines")),
    ];
    let layer_grid = col()
        .w_full()
        .gap(t.spacing.s3)
        .child(
            Segmented::new("background-mask", "Mask", ["Masked", "Unmasked"])
                .size(ButtonSize::Small)
                .selected(Some(usize::from(!masked)))
                .on_select(|s: &mut App, _, i| st(s).background_masked = i == 0)
                .build(cx),
        )
        .child(
            wrap_row()
                .w_full()
                .gap(t.spacing.s3)
                .children(layers.map(|b| b.build(cx))),
        );

    let looks = wrap_row()
        .w_full()
        .gap(t.spacing.s3)
        .children(BACKGROUND_LOOKS.map(|(variant, name)| {
            let key = format!("background-look-{}", name.to_lowercase().replace(' ', "-"));
            let b = Background::new(key)
                .size(360.0, 180.0)
                .radius(t.radii.large)
                .variant(variant);
            let b = if variant == BackgroundVariant::Spotlight {
                b.follow(&ls.background_spot, |s: &mut App| {
                    &mut st(s).background_spot
                })
            } else {
                b
            };
            b.child(title(name)).build(cx)
        }));

    let hero = Background::new("background-hero")
        .size(stage_w(cx, 720.0), 260.0)
        .radius(t.radii.large)
        .gradient(GradientLayer {
            at: (0.5, 0.0),
            ..GradientLayer::default()
        })
        .grid(GridLayer {
            cell: 32.0,
            opacity: 0.6,
            ..GridLayer::default()
        })
        .mask(0.5, 0.0, 320.0)
        .child(
            col()
                .w(stage_w(cx, 720.0))
                .h(260.0)
                .center()
                .gap(t.spacing.s3)
                .child(Tag::new("Layers").tone(Tone::Accent).build(cx))
                .child(
                    Heading::new("A glow over a grid")
                        .size(TypeSize::Xl)
                        .build(cx),
                )
                .child(
                    Text::new("Layers draw in order: gradient, dots, grid, lines.")
                        .ink(TextInk::Muted)
                        .build(cx),
                )
                .child(Button::new("background-hero-cta", "Start building").build(cx)),
        )
        .build(cx);

    DocPage::of("background")
        .example(
            Example::new("background-layers", "Layers", layer_grid)
                .description("Each layer on its own, faded out toward the edges by a radial mask (or not).")
                .code(
                    r#"Background::new("bg")
    .size(360.0, 180.0)
    .grid(GridLayer { cell: 24.0, dash: Some((3.0, 3.0)), ..GridLayer::default() })
    .mask(0.5, 0.5, 220.0)
    .child(content)
    .build(cx)"#,
                )
                .note("A layer with no colour takes the theme's: the accent's wash for a glow, the line colours for the patterns."),
        )
        .example(
            Example::new("background-looks", "Looks", looks)
                .description("Ready-made looks from the theme's colours, at a quiet contrast. Move the pointer over Spotlight.")
                .code(
                    r#"Background::new("bg")
    .size(360.0, 180.0)
    .variant(BackgroundVariant::Mesh)
    .child(content)
    .build(cx)"#,
                )
                .note("A layer or mask the app sets itself takes the place of the look's of that kind.")
                .note("Glow and Spotlight take the accent, or the warning tone when the accent is a grey; Mesh takes the family of colours round it, never a pair of far-apart hues.")
                .note("All of them are still. Spotlight follows an FxPointer bound with follow, to the nearest zone, and the view runs again only when the zone changes."),
        )
        .example(
            Example::new("background-hero-example", "Behind a hero", hero)
                .code(
                    r#"Background::new("hero")
    .size(720.0, 260.0)
    .gradient(GradientLayer::default())
    .grid(GridLayer { cell: 32.0, opacity: 0.6, ..GridLayer::default() })
    .mask(0.5, 0.0, 320.0)
    .child(hero_content)
    .build(cx)"#,
                )
                .note("The layers are decoration and hidden from tools; the children on top are not.")
                .note("ShaderBackdrop is the GPU counterpart, for animated backgrounds."),
        )
        .build(s, cx)
}

const FADE_EDGES: [(&str, FadeEdge); 4] = [
    ("Top", FadeEdge::Top),
    ("Bottom", FadeEdge::Bottom),
    ("Start", FadeEdge::Start),
    ("End", FadeEdge::End),
];

pub fn fade(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let ls = &s.foundation_layout.layout;
    let (name, edge) = FADE_EDGES[ls.fade_edge];
    let vertical = matches!(edge, FadeEdge::Top | FadeEdge::Bottom);
    let content = if vertical {
        let mut list = List::new("fade-list", "Releases");
        for i in (1..=12).rev() {
            list = list.item(
                ListItem::new(format!("v0.{i}"), format!("Release 0.{i}"))
                    .subtitle(format!("{} changes", i * 7))
                    .icon(Builtin::Rocket),
            );
        }
        col().w_full().h(220.0).scroll_y().child(list.build(cx))
    } else {
        let tags = [
            "layout",
            "spacing",
            "surface",
            "radius",
            "border",
            "breakpoints",
            "wrap",
            "gap",
            "alignment",
            "tokens",
            "motion",
            "type",
        ];
        row()
            .w_full()
            .h(56.0)
            .align(Align::Center)
            .gap(t.spacing.s2)
            .scroll_x()
            .children(tags.map(|w| Tag::new(w).build(cx)))
    };
    let boxed = Card::new()
        .key("fade-box")
        .style(CardStyle::Panel)
        .pad(0.0)
        .child(content)
        .child(Fade::new(edge).base(t.colors.raised).build(cx))
        .build(cx)
        .w(stage_w(cx, 420.0))
        .gap(0.0)
        .clip();
    let edges = col()
        .gap(t.spacing.s3)
        .child(
            Segmented::new("fade-edge", "Edge", FADE_EDGES.map(|(n, _)| n))
                .size(ButtonSize::Small)
                .selected(Some(ls.fade_edge))
                .on_select(|s: &mut App, _, i| st(s).fade_edge = i)
                .build(cx),
        )
        .child(boxed)
        .child(readout(
            cx,
            "fade-readout",
            format!("Fade::new(FadeEdge::{name})"),
        ));

    let blurred = Card::new()
        .style(CardStyle::Panel)
        .pad(0.0)
        .child(
            col()
                .w_full()
                .pad(t.spacing.s3)
                .gap(t.spacing.s2)
                .child(Heading::new("Reading on").size(TypeSize::Md).build(cx))
                .child(
                    Text::new(
                        "Content scrolled under a fade dissolves into the surface instead of being cut at the edge. A blur softens what still shows through it, as the frosted bar at the foot of a sheet does.",
                    )
                    .wrap(true)
                    .build(cx),
                ),
        )
        .child(
            Fade::new(FadeEdge::Bottom)
                .size(80.0)
                .blur(4.0)
                .base(t.colors.raised)
                .build(cx),
        )
        .build(cx)
        .w(stage_w(cx, 420.0))
        .h(160.0)
        .gap(0.0)
        .clip();

    let mut shadow_list = List::new("fade-shadow-items", "Changelog");
    for i in (1..=10).rev() {
        shadow_list = shadow_list.item(
            ListItem::new(format!("r0.{i}"), format!("Build 0.{i}"))
                .subtitle(format!("{} updates", i * 5))
                .icon(Builtin::Rocket),
        );
    }
    let reactive_shadow = Card::new()
        .key("fade-shadow-card")
        .style(CardStyle::Panel)
        .pad(0.0)
        .child(
            col()
                .key("fade-shadow-list")
                .w_full()
                .h(200.0)
                .scroll_y()
                .overscroll_bounce()
                .smooth_scroll()
                .child(shadow_list.build(cx)),
        )
        .child(
            ScrollShadow::for_scroll("fade-shadow-overlay", "fade-shadow-list")
                .base(t.colors.raised)
                .size(40.0)
                .build(cx),
        )
        .build(cx)
        .w(stage_w(cx, 420.0))
        .gap(0.0)
        .clip();

    let fade_styles = demos(cx).children(
        [
            ("Scrim", FadeStyle::Scrim, false),
            ("Hairline", FadeStyle::Hairline, true),
            ("Progressive blur", FadeStyle::ProgressiveBlur, true),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (name, style, use_raised))| {
            let mut f = Fade::new(FadeEdge::Bottom).style(style).size(56.0);
            if use_raised {
                f = f.base(t.colors.raised);
            }
            Card::new()
                .key(format!("fade-style-{i}"))
                .style(CardStyle::Panel)
                .pad(0.0)
                .child(
                    col()
                        .w_full()
                        .h(120.0)
                        .pad(t.spacing.s3)
                        .gap(t.spacing.s2)
                        .child(Text::new(name).weight(TypeWeight::Semibold).build(cx))
                        .child(
                            Text::new("Scrolled content dissolves smoothly beneath the edge mask.")
                                .size(TypeSize::Xs)
                                .ink(TextInk::Muted)
                                .wrap(true)
                                .build(cx),
                        )
                        .child(
                            Text::new("Line three fades smoothly into the edge.")
                                .size(TypeSize::Xs)
                                .ink(TextInk::Body)
                                .build(cx),
                        ),
                )
                .child(f.build(cx))
                .build(cx)
                .w(210.0)
                .clip()
        }),
    );

    DocPage::of("fade")
        .example(
            Example::new("fade-edges", "Edges", edges)
                .description("Scroll the list: rows dissolve at the edge instead of being cut.")
                .code(
                    r#"col()
    .clip()
    .child(scrolling_content)
    .child(Fade::new(FadeEdge::Bottom).base(t.colors.raised).build(cx))"#,
                )
                .note("Put a fade in a box that clips: it lies over the edge and takes no presses.")
                .note("base is the colour behind the box: the page's unless told otherwise."),
        )
        .example(
            Example::new("fade-blur", "Deeper, with a blur", blurred).code(
                r#"Fade::new(FadeEdge::Bottom)
    .size(80.0)
    .blur(4.0)
    .base(t.colors.raised)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "fade-scroll-shadow",
                "Reactive scroll shadows & bounce",
                reactive_shadow,
            )
            .description(
                "ScrollShadow watches the container via Cx::scroll, fading each edge in only when \
                 more content overflows past it, paired with rubber-band overscroll and smooth \
                 keyboard scrolling.",
            )
            .code(
                r#"col()
    .clip()
    .child(
        col().key("list").h(200.0)
            .scroll_y().overscroll_bounce().smooth_scroll()
            .child(items),
    )
    .child(
        ScrollShadow::for_scroll("list-shadow", "list")
            .base(t.colors.raised)
            .build(cx),
    )"#,
            )
            .note("Click-through by default: items under active edge shadows stay interactive."),
        )
        .example(
            Example::new("fade-styles", "Scrim, hairline & progressive blur", fade_styles)
                .description("FadeStyle adds eased scrims, crisp hairline separators, and multi-band progressive blur.")
                .code(
                    r#"Fade::new(FadeEdge::Bottom)
    .style(FadeStyle::ProgressiveBlur)
    .size(56.0)
    .base(t.colors.raised)
    .build(cx)"#,
                ),
        )
        .build(s, cx)
}

pub fn banner(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let ls = &s.foundation_layout.layout;
    let tones = col()
        .w_full()
        .gap(t.spacing.s2)
        .child(
            Banner::new(
                "banner-info",
                Tone::Accent,
                "Builds now run on the new runners.",
            )
            .build(cx),
        )
        .child(
            Banner::new(
                "banner-success",
                Tone::Success,
                "Your changes were published.",
            )
            .build(cx),
        )
        .child(
            Banner::new(
                "banner-warning",
                Tone::Warning,
                "Your trial ends in 3 days.",
            )
            .title("Trial ending")
            .build(cx),
        )
        .child(
            Banner::new(
                "banner-danger",
                Tone::Danger,
                "The last deploy failed at the build step.",
            )
            .title("Deploy failed")
            .build(cx),
        );
    let callouts = col()
        .w_full()
        .gap(t.spacing.s2)
        .child(
            Banner::callout(
                "banner-callout-tip",
                Tone::Accent,
                "A Flex with fill_width takes the whole row.",
            )
            .title("Tip")
            .build(cx),
        )
        .child(
            Banner::callout(
                "banner-callout-warn",
                Tone::Warning,
                "This API is going away in the next release.",
            )
            .title("Deprecated")
            .build(cx),
        );

    let interactive = if ls.banner_closed {
        Button::new("banner-reset", "Show the banner again")
            .variant(ButtonVariant::Secondary)
            .size(ButtonSize::Small)
            .on_press(|s: &mut App, _| {
                let st = st(s);
                st.banner_closed = false;
                st.banner_note = "Shown again".to_string();
            })
            .build(cx)
    } else {
        Banner::new("banner-update", Tone::Accent, "Restart to use version 0.4.")
            .title("An update is ready")
            .action("Restart", |s: &mut App, _| {
                st(s).banner_note = "Restarting".to_string();
            })
            .dismiss("Dismiss", |s: &mut App, _| {
                let st = st(s);
                st.banner_closed = true;
                st.banner_note = "Dismissed".to_string();
            })
            .build(cx)
    };
    let actions = col()
        .w_full()
        .gap(t.spacing.s2)
        .child(interactive)
        .child(readout(
            cx,
            "banner-note",
            if ls.banner_note.is_empty() {
                "Nothing yet"
            } else {
                &ls.banner_note
            },
        ));

    let icons = col()
        .w_full()
        .gap(t.spacing.s2)
        .child(
            Banner::new("banner-rocket", Tone::Success, "Version 0.4 is out.")
                .icon(Builtin::Rocket)
                .child(
                    Text::new("Read the release notes for what changed.")
                        .size(TypeSize::Xs)
                        .ink(TextInk::Muted)
                        .build(cx),
                )
                .build(cx),
        )
        .child(
            Banner::new(
                "banner-plain",
                Tone::Neutral,
                "Maintenance is planned for Sunday at 02:00 UTC.",
            )
            .show_icon(false)
            .build(cx),
        );

    let more_variants = col()
        .w_full()
        .gap(t.spacing.s2)
        .child(
            Banner::new(
                "banner-solid",
                Tone::Accent,
                "High-emphasis solid announcement.",
            )
            .variant(BannerVariant::Solid)
            .title("Solid")
            .build(cx),
        )
        .child(
            Banner::new(
                "banner-outline",
                Tone::Success,
                "Transparent frame with semantic border.",
            )
            .variant(BannerVariant::Outline)
            .title("Outline")
            .build(cx),
        )
        .child(
            Banner::new(
                "banner-soft",
                Tone::Warning,
                "Quiet borderless wash for inline hints.",
            )
            .variant(BannerVariant::Soft)
            .title("Soft")
            .build(cx),
        )
        .child(
            Banner::new(
                "banner-top-rule",
                Tone::Danger,
                "Raised card with a crisp top tone bar.",
            )
            .variant(BannerVariant::TopRule)
            .title("Top rule")
            .build(cx),
        )
        .child(
            Banner::new(
                "banner-ribbon",
                Tone::Accent,
                "Full-bleed announcement ribbon strip.",
            )
            .variant(BannerVariant::Ribbon)
            .build(cx),
        )
        .child(
            Banner::new(
                "banner-compact",
                Tone::Neutral,
                "Compact single-line status notice.",
            )
            .variant(BannerVariant::Compact)
            .build(cx),
        );

    DocPage::of("banner")
        .example(
            Example::new("banner-tones", "Severities", tones)
                .description("The tone is the severity: accent or neutral is information, then success, warning and danger.")
                .code(
                    r#"Banner::new("deploy", Tone::Danger, "The last deploy failed at the build step.")
    .title("Deploy failed")
    .build(cx)"#,
                )
                .note("Warning and danger are alerts for tools, which read them out at once; the others are a status."),
        )
        .example(
            Example::new("banner-callout", "Callout", callouts)
                .description("A raised card with a rule of its tone at the start: a note in a page of text.")
                .code(r#"Banner::callout("tip", Tone::Accent, "A Flex with fill_width takes the whole row.").title("Tip").build(cx)"#),
        )
        .example(
            Example::new("banner-actions", "Action and dismiss", actions)
                .code(
                    r#"Banner::new("update", Tone::Accent, "Restart to use version 0.4.")
    .title("An update is ready")
    .action("Restart", |s: &mut App, _| s.restart())
    .dismiss("Dismiss", |s: &mut App, _| s.update_banner = false)
    .build(cx)"#,
                )
                .note("The app keeps whether the banner is closed: dismiss only asks."),
        )
        .example(
            Example::new("banner-icons", "Icon and extra lines", icons)
                .code(
                    r#"Banner::new("release", Tone::Success, "Version 0.4 is out.")
    .icon(Builtin::Rocket)
    .child(Text::new("Read the release notes for what changed.").build(cx))
    .build(cx)"#,
                ),
        )
        .example(
            Example::new("banner-variants", "Surface variants", more_variants)
                .description("Solid, Outline, Soft, TopRule, Ribbon and Compact variants cover high-emphasis alerts through quiet inline notices.")
                .code(
                    r#"Banner::new("deploy", Tone::Accent, "High-emphasis solid announcement.")
    .variant(BannerVariant::Solid)
    .build(cx)"#,
                ),
        )
        .build(s, cx)
}

pub fn book(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let ls = &s.foundation_layout.layout;
    let chapters = [
        (
            "Field notes",
            "A season of walks along the river, written down the evening after.",
        ),
        (
            "March",
            "The ice goes out in a single night. Herons by the weir.",
        ),
        (
            "April",
            "Willow catkins, then the first swallows over the water meadow.",
        ),
        (
            "May",
            "Cuckoo at dawn. The meadow is cut for hay in the last week.",
        ),
        (
            "June",
            "Long light. Dragonflies on the still reach below the mill.",
        ),
        ("Afterword", "Walked 212 miles. Saw 94 kinds of bird."),
    ];
    let pages: Vec<El<App>> = chapters
        .iter()
        .enumerate()
        .map(|(i, (title, words))| {
            col()
                .w_full()
                .h_full()
                .pad(t.spacing.s4)
                .gap(t.spacing.s2)
                .child(Heading::new(*title).size(TypeSize::Md).build(cx))
                .child(
                    Text::new(*words)
                        .size(TypeSize::Sm)
                        .wrap(true)
                        .build(cx)
                        .grow(1.0),
                )
                .child(
                    Text::new(format!("{}", i + 1))
                        .size(TypeSize::Xs)
                        .ink(TextInk::Faint)
                        .build(cx),
                )
        })
        .collect();
    let spreads = pages.len().div_ceil(2);
    // Two pages and the frame round them. A narrower page is taller, so its words still fit.
    let page_w = (stage_w(cx, 402.0) - 2.0) * 0.5;
    let page_h = (200.0 * 260.0 / page_w).min(330.0);
    let demo = col()
        .gap(t.spacing.s2)
        .align(Align::Center)
        .child(
            Book::new("book-demo", "Field notes", pages)
                .page_size(page_w, page_h)
                .labels("Previous spread", "Next spread")
                .bind(&ls.book, |s: &mut App| &mut st(s).book)
                .build(cx),
        )
        .child(readout(
            cx,
            "book-readout",
            format!("Spread {} of {spreads}", ls.book.spread() + 1),
        ));

    DocPage::of("book")
        .example(
            Example::new("book-reader", "A reader", demo)
                .description("Turn a leaf with the buttons or the arrow keys; Home and End go to the first and last spread.")
                .code(
                    r#"// state: book: BookModel::new()
Book::new("notes", "Field notes", pages)
    .page_size(200.0, 260.0)
    .labels("Previous spread", "Next spread")
    .bind(&s.book, |s: &mut App| &mut s.book)
    .build(cx)"#,
                )
                .note("A leaf narrows to the spine and opens on the other side with a shade on it; under reduced motion the spread changes at once.")
                .note("duration(seconds) sets how long a leaf takes to turn (0.6 by default)."),
        )
        .build(s, cx)
}

/// Adds `id` to the open items if it is closed, or takes it out.
fn toggle(open: &mut Vec<String>, id: String) {
    if let Some(at) = open.iter().position(|o| *o == id) {
        open.remove(at);
    } else {
        open.push(id);
    }
}

pub fn accordion(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let ls = &s.foundation_layout.layout;
    let faq = Accordion::new("accordion-faq", ls.accordion_open.iter().cloned())
        .item(AccordionItem::text(
            "install",
            "How do I add weft to a project?",
            "Add weft and weft-kit to Cargo.toml; the kit's components are at the crate root.",
        ))
        .item(AccordionItem::text(
            "platforms",
            "Which platforms does it run on?",
            "macOS, Linux and the web, with the same pictures from a portable renderer in CI.",
        ))
        .item(AccordionItem::text(
            "themes",
            "Can I bring my own theme?",
            "Every colour, radius and size is a token of the theme; the Style panel edits them live.",
        ))
        .on_toggle(|s: &mut App, _, id| toggle(&mut st(s).accordion_open, id))
        .build(cx);

    let single = Accordion::new("accordion-single", ls.accordion_single.iter().cloned())
        .item(AccordionItem::text(
            "monthly",
            "Monthly",
            "Billed on the first of each month.",
        ))
        .item(AccordionItem::text(
            "yearly",
            "Yearly",
            "Two months free, billed once a year.",
        ))
        .item(AccordionItem::text(
            "lifetime",
            "Lifetime",
            "One payment, every update.",
        ))
        .on_toggle(|s: &mut App, _, id| {
            let open = &mut st(s).accordion_single;
            let was_open = open.first() == Some(&id);
            open.clear();
            if !was_open {
                open.push(id);
            }
        })
        .build(cx);

    let rich = Accordion::new("accordion-rich", ["checks"])
        .item(
            AccordionItem::new(
                "checks",
                "Checks",
                col()
                    .gap(t.spacing.s2)
                    .child(Text::new("fmt, clippy and the script suite passed.").build(cx))
                    .child(
                        row()
                            .gap(t.spacing.s2)
                            .child(Tag::new("fmt").tone(Tone::Success).build(cx))
                            .child(Tag::new("clippy").tone(Tone::Success).build(cx))
                            .child(Tag::new("scripts").tone(Tone::Success).build(cx)),
                    ),
            )
            .subtitle("3 of 3")
            .badge("Passed", Tone::Success),
        )
        .item(
            AccordionItem::text("review", "Review", "Waiting for one more approval.")
                .subtitle("1 of 2")
                .badge("Pending", Tone::Warning),
        )
        .build(cx);

    DocPage::of("accordion")
        .example(
            Example::new("accordion-free", "Several open", faq)
                .description("Any number of items open at once; the arrow keys move between the headers.")
                .code(
                    r#"Accordion::new("faq", s.open.iter().cloned())
    .item(AccordionItem::text("install", "How do I add weft to a project?", "Add weft and weft-kit…"))
    .item(AccordionItem::text("platforms", "Which platforms does it run on?", "macOS, Linux and the web…"))
    .on_toggle(|s: &mut App, _, id| toggle(&mut s.open, id))
    .build(cx)"#,
                )
                .note("The app keeps which items are open; on_toggle hears the id of the header pressed."),
        )
        .example(
            Example::new("accordion-one", "One at a time", single)
                .description("Opening an item closes the others: the app keeps one id at most.")
                .code(
                    r#".on_toggle(|s: &mut App, _, id| {
    s.open = if s.open.first() == Some(&id) { vec![] } else { vec![id] };
})"#,
                ),
        )
        .example(
            Example::new("accordion-rich-example", "Subtitles, badges and any body", rich)
                .code(
                    r#"AccordionItem::new("checks", "Checks", body)
    .subtitle("3 of 3")
    .badge("Passed", Tone::Success)"#,
                ),
        )
        .build(s, cx)
}

pub fn collapsible(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let ls = &s.foundation_layout.layout;
    let paragraph = |words: &str| Text::new(words).wrap(true).build(cx);
    let basic = Collapsible::new(
        "collapsible-basic",
        "Shipping details",
        ls.collapsible_basic,
    )
    .body(paragraph(
        "Ships in 2 to 3 working days from Lisbon. Tracking arrives by email.",
    ))
    .on_toggle(|s: &mut App, _, open| st(s).collapsible_basic = open)
    .build(cx);
    let rich = Collapsible::new("collapsible-rich", "Build #1482", ls.collapsible_rich)
        .subtitle("main · 4 min ago")
        .badge("Passed", Tone::Success)
        .body(paragraph("All 214 tests passed in 3 min 12 s."))
        .on_toggle(|s: &mut App, _, open| st(s).collapsible_rich = open)
        .build(cx);
    let states = col()
        .w_full()
        .gap(t.spacing.s3)
        .child(
            Collapsible::new("collapsible-bare", "Without a frame", ls.collapsible_bare)
                .borderless()
                .body(paragraph("borderless() drops the card round it, for a collapsible inside a card of its own."))
                .on_toggle(|s: &mut App, _, open| st(s).collapsible_bare = open)
                .build(cx),
        )
        .child(
            Collapsible::new("collapsible-disabled", "Locked settings", false)
                .subtitle("Ask an admin to change these")
                .disabled(true)
                .build(cx),
        );

    let open = ls.disclosure_open;
    let mut own = col().w_full().gap(t.spacing.s2).child(
        Disclosure::new("collapsible-disclosure", "Advanced", open)
            .icon(Builtin::Settings)
            .subtitle("Proxy, cache and logging")
            .trailing(Tag::new("3").build(cx))
            .on_press(|s: &mut App, _| {
                let st = st(s);
                st.disclosure_open = !st.disclosure_open;
            })
            .build(cx),
    );
    if open {
        own = own.child(
            Card::new()
                .key("collapsible-disclosure-body")
                .style(CardStyle::Sunken)
                .pad(t.spacing.s3)
                .child(
                    col()
                        .gap(t.spacing.s1)
                        .child(Text::new("Proxy: none").build(cx))
                        .child(Text::new("Cache: 512 MB").build(cx))
                        .child(Text::new("Logging: warnings").build(cx)),
                )
                .build(cx),
        );
    }

    let sections = [("Layers", Builtin::Blocks), ("Assets", Builtin::Folder)];
    let mut sidebar = col().w(260.0).gap(t.spacing.s1);
    for (i, (title, glyph)) in sections.iter().enumerate() {
        let open = ls.disclosure_small[i];
        sidebar = sidebar.child(
            Disclosure::new(format!("collapsible-small-{i}"), *title, open)
                .size(DisclosureSize::Small)
                .icon(*glyph)
                .on_press(move |s: &mut App, _| {
                    let o = &mut st(s).disclosure_small[i];
                    *o = !*o;
                })
                .build(cx),
        );
        if open {
            sidebar = sidebar.child(
                col()
                    .key(format!("collapsible-small-{i}-body"))
                    .pad_xy(t.spacing.s6, t.spacing.s1)
                    .gap(t.spacing.s1)
                    .children(["Header", "Body", "Footer"].map(|w| {
                        Text::new(w)
                            .size(TypeSize::Xs)
                            .ink(TextInk::Muted)
                            .build(cx)
                    })),
            );
        }
    }
    let sidebar = Card::new()
        .style(CardStyle::Panel)
        .pad(t.spacing.s2)
        .child(sidebar)
        .build(cx);

    DocPage::of("collapsible")
        .example(
            Example::new("collapsible-basic-example", "Basic", basic)
                .description("A header that opens and closes the section under it, on one spring.")
                .code(
                    r#"Collapsible::new("shipping", "Shipping details", s.open)
    .body(Text::new("Ships in 2 to 3 working days…").wrap(true).build(cx))
    .on_toggle(|s: &mut App, _, open| s.open = open)
    .build(cx)"#,
                )
                .note("Space and Enter press the header; tools hear a button that is expanded or collapsed."),
        )
        .example(
            Example::new("collapsible-rich-example", "Subtitle and badge", rich)
                .code(
                    r#"Collapsible::new("build", "Build #1482", s.open)
    .subtitle("main · 4 min ago")
    .badge("Passed", Tone::Success)
    .body(content)
    .on_toggle(|s: &mut App, _, open| s.open = open)
    .build(cx)"#,
                ),
        )
        .example(
            Example::new("collapsible-states", "Borderless and disabled", states)
                .code(
                    r#"Collapsible::new("bare", "Without a frame", s.open).borderless()
Collapsible::new("locked", "Locked settings", false).disabled(true)"#,
                ),
        )
        .example(
            Example::new("collapsible-disclosure-example", "Disclosure: a header of your own", own)
                .description("Disclosure is the header row Collapsible, Accordion and the inspector's sections are built on; the owner draws the section.")
                .code(
                    r#"col()
    .child(
        Disclosure::new("advanced", "Advanced", s.open)
            .icon(Builtin::Settings)
            .subtitle("Proxy, cache and logging")
            .trailing(Tag::new("3").build(cx))
            .on_press(|s: &mut App, _| s.open = !s.open)
            .build(cx),
    )
    .child(if s.open { settings } else { el() })"#,
                ),
        )
        .example(
            Example::new("collapsible-small", "Small disclosures", sidebar)
                .description("DisclosureSize::Small: a quiet title for the sections of a sidebar or an inspector.")
                .code(
                    r#"Disclosure::new("layers", "Layers", s.layers_open)
    .size(DisclosureSize::Small)
    .icon(Builtin::Blocks)
    .on_press(|s: &mut App, _| s.layers_open = !s.layers_open)
    .build(cx)"#,
                ),
        )
        .build(s, cx)
}
