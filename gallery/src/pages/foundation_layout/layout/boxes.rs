//! Layout: the boxes a page is laid out with. Flex, Grid, SplitView, Line, Mask, Section,
//! AspectRatio, Page and Grip.

use weft::{Align, Builtin, Cx, El, col, icon, row, wrap_row};
use weft_kit::{
    AspectRatio, Background, Breakpoint, Button, ButtonSize, ButtonVariant, Card, CardStyle,
    Corner, Divider, DotsLayer, Flex, FlexAxis, GradientLayer, Grid, GridLayer, Grip, Heading,
    Mask, Page, Place, Section, SectionLayout, Segmented, Space, Split, SplitAxis, SplitStyle,
    Surface, Tag, Text, TextInk, Tone, TypeSize, TypeWeight,
};

use super::{cell, st};
use crate::App;
use crate::doc::{DocPage, Example, readout, stage_w};

const PLACES_ALONG: [(&str, Place); 4] = [
    ("Start", Place::Start),
    ("Center", Place::Center),
    ("End", Place::End),
    ("Between", Place::Between),
];

const PLACES_ACROSS: [(&str, Place); 4] = [
    ("Start", Place::Start),
    ("Center", Place::Center),
    ("End", Place::End),
    ("Stretch", Place::Stretch),
];

pub fn flex(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let ls = &s.foundation_layout.layout;
    let row_axis = ls.flex_axis == 0;
    let (h_name, h_place) = if row_axis {
        PLACES_ALONG[ls.flex_horizontal]
    } else {
        PLACES_ACROSS[ls.flex_horizontal]
    };
    let (v_name, v_place) = if row_axis {
        PLACES_ACROSS[ls.flex_vertical]
    } else {
        PLACES_ALONG[ls.flex_vertical]
    };
    let names = |places: &[(&'static str, Place); 4]| places.map(|(n, _)| n);
    let controls = wrap_row()
        .w_full()
        .gap(t.spacing.s3)
        .align(Align::Center)
        .child(
            Segmented::new("flex-axis", "Axis", ["Row", "Column"])
                .size(ButtonSize::Small)
                .selected(Some(ls.flex_axis))
                .on_select(|s: &mut App, _, i| {
                    let st = st(s);
                    st.flex_axis = i;
                    st.flex_horizontal = 0;
                    st.flex_vertical = 1;
                })
                .build(cx),
        )
        .child(
            Segmented::new(
                "flex-horizontal",
                "Horizontal",
                names(if row_axis {
                    &PLACES_ALONG
                } else {
                    &PLACES_ACROSS
                }),
            )
            .size(ButtonSize::Small)
            .selected(Some(ls.flex_horizontal))
            .on_select(|s: &mut App, _, i| st(s).flex_horizontal = i)
            .build(cx),
        )
        .child(
            Segmented::new(
                "flex-vertical",
                "Vertical",
                names(if row_axis {
                    &PLACES_ACROSS
                } else {
                    &PLACES_ALONG
                }),
            )
            .size(ButtonSize::Small)
            .selected(Some(ls.flex_vertical))
            .on_select(|s: &mut App, _, i| st(s).flex_vertical = i)
            .build(cx),
        );
    let axis = if row_axis {
        FlexAxis::Row
    } else {
        FlexAxis::Column
    };
    let playground = Flex::new(axis)
        .key("flex-box")
        .horizontal(h_place)
        .vertical(v_place)
        .gap(Space::S2)
        .pad(Space::S3)
        .surface(Surface::Sunken)
        .border(true)
        .corner(Corner::Medium)
        .fill_width()
        .children(["One", "Two", "Three"].map(|w| Tag::new(w).tone(Tone::Accent).build(cx)))
        .build(cx)
        .h(200.0);
    let call = format!(
        "Flex::{}().horizontal(Place::{h_name}).vertical(Place::{v_name})",
        if row_axis { "row" } else { "column" }
    );

    let surfaces = [
        ("Page", Surface::Page),
        ("Raised", Surface::Raised),
        ("Sunken", Surface::Sunken),
        ("Overlay", Surface::Overlay),
        ("Tone(Accent)", Surface::Tone(Tone::Accent)),
    ];
    let surface_row =
        Flex::row()
            .wrap(true)
            .gap(Space::S3)
            .children(surfaces.map(|(name, surface)| {
                Flex::column()
                    .surface(surface)
                    .border(true)
                    .corner(Corner::Medium)
                    .pad(Space::S4)
                    .gap(Space::S1)
                    .child(
                        Text::new("Surface")
                            .size(TypeSize::Xs)
                            .ink(TextInk::Muted)
                            .build(cx),
                    )
                    .child(Text::new(name).weight(TypeWeight::Semibold).build(cx))
                    .build(cx)
            }));
    let corners = [
        ("None", Corner::None),
        ("Small", Corner::Small),
        ("Medium", Corner::Medium),
        ("Large", Corner::Large),
        ("Pill", Corner::Pill),
    ];
    let corner_row =
        Flex::row()
            .wrap(true)
            .gap(Space::S3)
            .children(corners.map(|(name, corner)| {
                Flex::row()
                    .surface(Surface::Raised)
                    .border(true)
                    .corner(corner)
                    .pad_x(Space::S4)
                    .pad_y(Space::S2)
                    .child(Text::new(name).build(cx))
                    .build(cx)
            }));

    let width = stage_w(cx, if ls.flex_width == 0 { 600.0 } else { 360.0 });
    // A third of the row each, and all of the column's width.
    let stacks = Breakpoint::of(width).at_most(Breakpoint::Xs);
    let share = |words: &str| {
        let part = cell(cx, words);
        if stacks {
            part.w_full()
        } else {
            part.w(0.0).grow(1.0)
        }
    };
    let responsive = col()
        .gap(t.spacing.s3)
        .child(
            Segmented::new("flex-width", "Width of the box", ["600 px", "360 px"])
                .size(ButtonSize::Small)
                .selected(Some(ls.flex_width))
                .on_select(|s: &mut App, _, i| st(s).flex_width = i)
                .build(cx),
        )
        .child(
            col().w(width).child(
                Flex::row()
                    .key("flex-responsive")
                    .axis_at(Breakpoint::Xs, FlexAxis::Column)
                    .width_hint(width)
                    .gap(Space::S2)
                    .children(["Name", "Email", "Role"].map(share))
                    .build(cx),
            ),
        )
        .child(readout(
            cx,
            "flex-responsive-readout",
            format!(
                "At {width:.0} px the box is a {}",
                if width > 480.0 { "row" } else { "column" }
            ),
        ));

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
        "row",
        "column",
    ];
    let wrapping = Flex::row()
        .wrap(true)
        .gap(Space::S2)
        .max_width(420.0)
        .children(tags.map(|w| Tag::new(w).build(cx)))
        .build(cx);

    DocPage::of("flex")
        .example(
            Example::new(
                "flex-align",
                "Axis and alignment",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(controls)
                    .child(playground)
                    .child(readout(cx, "flex-call", call)),
            )
            .description("Alignment is said by side, so a row that becomes a column keeps its children where they were meant to be.")
            .code(
                r#"Flex::row()
    .horizontal(Place::Between)
    .vertical(Place::Center)
    .gap(Space::S2)
    .pad(Space::S3)
    .surface(Surface::Sunken)
    .border(true)
    .corner(Corner::Medium)
    .fill_width()
    .children(tags)
    .build(cx)"#,
            )
            .note("Between, Around and Evenly share the room along the run; Stretch works across it.")
            .note("Every value is a theme token: Space for gaps and padding, Corner for radii, Surface for fills."),
        )
        .example(
            Example::new(
                "flex-surfaces",
                "Surfaces and corners",
                col()
                    .w_full()
                    .gap(t.spacing.s4)
                    .child(surface_row.build(cx))
                    .child(corner_row.build(cx)),
            )
            .code(
                r#"Flex::column()
    .surface(Surface::Tone(Tone::Accent))
    .border(true)
    .corner(Corner::Medium)
    .pad(Space::S4)
    .child(Text::new("Tone(Accent)").build(cx))
    .build(cx)"#,
            ),
        )
        .example(
            Example::new("flex-breakpoints", "A row that stacks", responsive)
                .description("The axis can change at a breakpoint of the window, or of the width the app gives the box.")
                .code(
                    r#"Flex::row()
    .axis_at(Breakpoint::Xs, FlexAxis::Column)
    .width_hint(pane_width)
    .gap(Space::S2)
    .children(fields)
    .build(cx)"#,
                )
                .note("Without width_hint the breakpoints are the window's; give the pane's width when the box sits in a pane.")
                .note("hide_at(band) leaves the box out at that band and narrower."),
        )
        .example(
            Example::new("flex-wrap", "Wrapping", wrapping)
                .code(
                    r#"Flex::row()
    .wrap(true)
    .gap(Space::S2)
    .max_width(420.0)
    .children(tags)
    .build(cx)"#,
                )
                .note("max_width holds a box to a measure: the usual way to keep a column of text readable."),
        )
        .build(s, cx)
}

pub fn grid(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let ls = &s.foundation_layout.layout;
    let numbered = |prefix: &str, n: usize| -> Vec<El<App>> {
        (1..=n)
            .map(|i| cell(cx, &format!("{prefix} {i}")))
            .collect()
    };
    let fixed = Grid::new()
        .key("grid-fixed")
        .columns(4)
        .gap(Space::S2)
        .children(numbered("Cell", 8))
        .build(cx);

    let widths = [640.0_f32, 420.0, 260.0];
    let width = stage_w(cx, widths[ls.grid_width]);
    let gap = t.spacing.s3;
    let fitting = Grid::new()
        .key("grid-fit")
        .min_column_width(140.0)
        .width_hint(width)
        .gap(Space::S3);
    let count = fitting.column_count(width, gap);
    let fit = col()
        .gap(t.spacing.s3)
        .child(
            Segmented::new(
                "grid-width",
                "Width of the grid",
                ["640 px", "420 px", "260 px"],
            )
            .size(ButtonSize::Small)
            .selected(Some(ls.grid_width))
            .on_select(|s: &mut App, _, i| st(s).grid_width = i)
            .build(cx),
        )
        .child(
            col()
                .w(width)
                .child(fitting.children(numbered("Item", 6)).build(cx)),
        )
        .child(readout(
            cx,
            "grid-fit-readout",
            format!(
                "{count} column{} of at least 140 px fit in {width:.0} px",
                if count == 1 { "" } else { "s" }
            ),
        ));

    let heights = [72.0_f32, 128.0, 96.0, 56.0, 112.0, 80.0, 64.0];
    let mut masonry = Grid::new()
        .key("grid-masonry")
        .columns(3)
        .gap(Space::S2)
        .masonry(true);
    for (i, h) in heights.iter().enumerate() {
        masonry = masonry.sized_child(
            Card::new()
                .style(CardStyle::Sunken)
                .pad(t.spacing.s3)
                .child(
                    Text::new(format!("{} · {h:.0} px", i + 1))
                        .ink(TextInk::Muted)
                        .build(cx),
                )
                .build(cx)
                .h(*h),
            *h,
        );
    }

    DocPage::of("grid")
        .example(
            Example::new("grid-columns", "Equal columns", fixed)
                .code(
                    r#"Grid::new()
    .columns(4)
    .gap(Space::S2)
    .children(cells)
    .build(cx)"#,
                )
                .note("Every column has the same width; a row is as tall as its tallest cell."),
        )
        .example(
            Example::new("grid-fit-example", "As many as fit", fit)
                .description("min_column_width fits as many columns as the width holds, each at least that wide.")
                .code(
                    r#"Grid::new()
    .min_column_width(140.0)
    .width_hint(pane_width)
    .gap(Space::S3)
    .children(items)
    .build(cx)"#,
                )
                .note("columns_at(band, n) names a count per breakpoint, and wins over min_column_width at its band.")
                .note("The width is the window's unless width_hint gives the pane's."),
        )
        .example(
            Example::new("grid-masonry-example", "Masonry", masonry.build(cx))
                .description("Children of uneven height go one at a time into the shortest column so far.")
                .code(
                    r#"let mut grid = Grid::new().columns(3).gap(Space::S2).masonry(true);
for (card, height) in cards {
    grid = grid.sized_child(card, height);
}
grid.build(cx)"#,
                )
                .note("The grid cannot measure a child before layout, so sized_child tells it the height to pack by."),
        )
        .build(s, cx)
}

/// A pane of a split demo: a title and a line under it on the sunken surface.
fn pane(cx: &Cx, title: &str, words: &str) -> El<App> {
    let t = cx.theme();
    Flex::column()
        .surface(Surface::Sunken)
        .corner(Corner::Medium)
        .pad(Space::S3)
        .gap(Space::S1)
        .fill_height()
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
        .build(cx)
        .min_w(0.0)
        .radius(t.radii.medium)
}

pub fn split_view(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let ls = &s.foundation_layout.layout;
    let pixels = col()
        .w_full()
        .gap(t.spacing.s2)
        .child(
            Split::new(
                "split-view-px",
                "Resize the panes",
                pane(
                    cx,
                    "Navigation",
                    "The first pane keeps the size the model says.",
                ),
                pane(
                    cx,
                    "Content",
                    "The second takes what is left, at least 120 px.",
                ),
            )
            .min_second(120.0)
            .bind(&ls.split, |s: &mut App| &mut st(s).split)
            .build(cx)
            .h(180.0),
        )
        .child(readout(
            cx,
            "split-view-px-readout",
            format!("First pane: {:.0} px", ls.split.size()),
        ));

    let inner = Split::ratio(
        "split-view-inner",
        ls.split_inner,
        pane(cx, "Editor", "Top of the right pane."),
        pane(cx, "Terminal", "Bottom of the right pane."),
    )
    .axis(SplitAxis::Vertical)
    .on_change(|s: &mut App, _, r| st(s).split_inner = r)
    .build(cx);
    let nested = col()
        .w_full()
        .gap(t.spacing.s2)
        .child(
            Split::ratio(
                "split-view-ratio",
                ls.split_ratio,
                pane(cx, "Files", "A ratio of the whole width."),
                inner,
            )
            .on_change(|s: &mut App, _, r| st(s).split_ratio = r)
            .build(cx)
            .h(240.0),
        )
        .child(readout(
            cx,
            "split-view-ratio-readout",
            format!(
                "Files {:.0} %, editor {:.0} % of the right pane",
                ls.split_ratio * 100.0,
                ls.split_inner * 100.0
            ),
        ));

    let width = stage_w(cx, if ls.split_narrow { 420.0 } else { 640.0 });
    let folding = col()
        .gap(t.spacing.s3)
        .child(
            Segmented::new(
                "split-view-width",
                "Width of the split",
                ["640 px", "420 px"],
            )
            .size(ButtonSize::Small)
            .selected(Some(usize::from(ls.split_narrow)))
            .on_select(|s: &mut App, _, i| st(s).split_narrow = i == 1)
            .build(cx),
        )
        .child(
            col().w(width).h(200.0).child(
                Split::new(
                    "split-view-fold",
                    "Resize the list",
                    pane(cx, "Inbox", "Twelve conversations."),
                    pane(cx, "Message", "The conversation that is open."),
                )
                .min_second(160.0)
                .bind(&ls.split_fold, |s: &mut App| &mut st(s).split_fold)
                .collapse_below(560.0, "Inbox", "Message")
                .width_hint(width)
                .build(cx),
            ),
        )
        .child(readout(
            cx,
            "split-view-fold-readout",
            if width < 560.0 {
                format!(
                    "Folded into tabs: {} shown",
                    ["Inbox", "Message"][ls.split_fold.pane()]
                )
            } else {
                "Side by side".to_string()
            },
        ));

    let seamless = col().w_full().gap(t.spacing.s3).children(
        [
            ("Hairline (zero-gap 1 px rule)", SplitStyle::Hairline),
            ("Flush (0 px seamless seam)", SplitStyle::Flush),
            ("Bar (4 px recessed track)", SplitStyle::Bar),
            ("Ghost (hover-reveal handle)", SplitStyle::Ghost),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (label, style))| {
            col()
                .w_full()
                .gap(t.spacing.s1)
                .child(
                    Text::new(label)
                        .size(TypeSize::Xs)
                        .ink(TextInk::Muted)
                        .build(cx),
                )
                .child(
                    Split::ratio(
                        format!("split-view-style-{i}"),
                        0.38,
                        col()
                            .w_full()
                            .h_full()
                            .pad(t.spacing.s3)
                            .fill(t.colors.sunken)
                            .child(Text::new("Sidebar").weight(TypeWeight::Medium).build(cx)),
                        col()
                            .w_full()
                            .h_full()
                            .pad(t.spacing.s3)
                            .fill(t.colors.raised)
                            .child(Text::new("Workspace").weight(TypeWeight::Medium).build(cx)),
                    )
                    .style(style)
                    .build(cx)
                    .h(84.0)
                    .radius(t.radii.medium)
                    .border(1.0, t.colors.line)
                    .clip(),
                )
        }),
    );

    DocPage::of("split-view")
        .example(
            Example::new("split-view-pixels", "Pixel sizes", pixels)
                .description("Drag the divider, step it with the arrow keys (Shift for bigger steps), Home and End for the ends, a double press or Enter to put it back.")
                .code(
                    r#"// state: split: SplitModel::new(180.0).range(80.0, 360.0)
Split::new("split", "Resize the panes", navigation, content)
    .min_second(120.0)
    .bind(&s.split, |s: &mut App| &mut s.split)
    .build(cx)"#,
                )
                .note("The divider is a splitter for tools: they hear its value and can set it.")
                .note("size_second(true) sizes the second pane instead: an inspector at the end of a row."),
        )
        .example(
            Example::new("split-view-nested", "Ratios, nested", nested)
                .description("A ratio split shares the room by a fraction, and its panes can be splits themselves.")
                .code(
                    r#"let right = Split::ratio("inner", s.inner, editor, terminal)
    .axis(SplitAxis::Vertical)
    .on_change(|s: &mut App, _, r| s.inner = r)
    .build(cx);
Split::ratio("outer", s.ratio, files, right)
    .on_change(|s: &mut App, _, r| s.ratio = r)
    .build(cx)"#,
                )
                .note("bounds(min, max) holds the ratio in a range (15 % to 85 % by default)."),
        )
        .example(
            Example::new("split-view-folding", "Folding into tabs", folding)
                .description("Narrower than a width, the split shows one pane at a time under two tabs named after the panes.")
                .code(
                    r#"Split::new("mail", "Resize the list", inbox, message)
    .bind(&s.mail, |s: &mut App| &mut s.mail)
    .collapse_below(560.0, "Inbox", "Message")
    .width_hint(pane_width)
    .build(cx)"#,
                )
                .note("The pane shown while folded is the model's (SplitModel::pane), so it survives a resize."),
        )
        .example(
            Example::new("split-view-styles", "Divider styles & zero-gap seams", seamless)
                .description("SplitStyle::Hairline and Flush place panes edge-to-edge with zero visual gap while keeping a full 9 px overlapping drag target.")
                .code(
                    r#"Split::ratio("ide", s.ratio, sidebar, editor)
    .style(SplitStyle::Hairline)
    .on_change(|s: &mut App, _, r| s.ratio = r)
    .build(cx)"#,
                ),
        )
        .build(s, cx)
}

pub fn line(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let horizontal = col()
        .w_full()
        .gap(t.spacing.s3)
        .child(
            Text::new("Billing address")
                .weight(TypeWeight::Semibold)
                .build(cx),
        )
        .child(Divider::horizontal().build(cx))
        .child(
            Text::new("Same as the shipping address.")
                .ink(TextInk::Muted)
                .build(cx),
        );

    let labelled = col()
        .w(stage_w(cx, 320.0))
        .gap(t.spacing.s3)
        .child(
            Button::new("line-email", "Continue with email")
                .variant(ButtonVariant::Primary)
                .build(cx)
                .w_full(),
        )
        .child(Divider::horizontal().label("or").build(cx))
        .child(
            Button::new("line-passkey", "Use a passkey")
                .variant(ButtonVariant::Secondary)
                .icon(Builtin::KeyRound)
                .build(cx)
                .w_full(),
        );

    let rows = [
        (Builtin::Inbox, "Inbox"),
        (Builtin::Send, "Sent"),
        (Builtin::Trash, "Trash"),
    ];
    let mut list = col().w_full();
    for (i, (glyph, words)) in rows.iter().enumerate() {
        if i > 0 {
            list = list.child(Divider::horizontal().inset(36.0).build(cx));
        }
        list = list.child(
            row()
                .align(Align::Center)
                .gap(t.spacing.s3)
                .pad_xy(t.spacing.s2, t.spacing.s2)
                .child(icon(*glyph).size(16.0).color(t.colors.text_muted).el())
                .child(Text::new(*words).build(cx)),
        );
    }
    let inset = Card::new().pad(t.spacing.s2).child(list).build(cx);

    let vertical = row()
        .align(Align::Center)
        .gap(t.spacing.s3)
        .child(Text::new("main").mono(true).build(cx))
        .child(Divider::vertical().build(cx))
        .child(Text::new("3 changes").ink(TextInk::Muted).build(cx))
        .child(Divider::vertical().build(cx))
        .child(Text::new("Saved 2 min ago").ink(TextInk::Muted).build(cx));

    DocPage::of("line")
        .example(
            Example::new("line-horizontal", "Horizontal", horizontal)
                .code("Divider::horizontal().build(cx)")
                .note("A line is as wide as what holds it, in the theme's line colour, and tools do not hear it."),
        )
        .example(
            Example::new("line-label", "With words", labelled)
                .code(r#"Divider::horizontal().label("or").build(cx)"#),
        )
        .example(
            Example::new("line-inset", "Inset", inset)
                .description("Room cut off both ends: a list's rule that starts after the icons.")
                .code("Divider::horizontal().inset(36.0).build(cx)"),
        )
        .example(
            Example::new("line-vertical", "Vertical", vertical)
                .code("row().child(a).child(Divider::vertical().build(cx)).child(b)")
                .note("A vertical line is as tall as its row, and 16 px at least."),
        )
        .build(s, cx)
}

/// What the masks show: a glow and dots behind a title, `w` × `h` px.
fn mask_content(cx: &Cx, key: &str, w: f32, h: f32) -> El<App> {
    Background::new(key.to_string())
        .size(w, h)
        .gradient(GradientLayer {
            at: (0.3, 0.2),
            ..GradientLayer::default()
        })
        .dots(DotsLayer {
            spacing: 14.0,
            radius: 1.5,
            ..DotsLayer::default()
        })
        .child(
            col()
                .w(w)
                .h(h)
                .center()
                .child(Heading::new("weft").size(TypeSize::Xl).build(cx)),
        )
        .build(cx)
}

pub fn mask(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let ls = &s.foundation_layout.layout;
    let (w, h) = (300.0, 180.0);
    let soft = Mask::radial("mask-soft", w, h, mask_content(cx, "mask-soft-bg", w, h))
        .radius(140.0)
        .build(cx);
    let sharp = Mask::radial("mask-sharp", w, h, mask_content(cx, "mask-sharp-bg", w, h))
        .radius(80.0)
        .feather(0.0)
        .build(cx);
    let linear = Mask::linear(
        "mask-linear",
        w,
        h,
        180.0,
        mask_content(cx, "mask-linear-bg", w, h),
    )
    .fade(0.3, 1.0)
    .build(cx);
    let follow = col()
        .gap(t.spacing.s2)
        .child(
            Mask::radial(
                "mask-follow",
                w,
                h,
                mask_content(cx, "mask-follow-bg", w, h),
            )
            .radius(90.0)
            .feather(60.0)
            .follow(&ls.mask_pointer, |s: &mut App| &mut st(s).mask_pointer)
            .build(cx),
        )
        .child(readout(
            cx,
            "mask-follow-readout",
            match ls.mask_pointer.at() {
                Some((x, y)) => format!("Pointer at {:.0} %, {:.0} %", x * 100.0, y * 100.0),
                None => "Pointer away: the window rests in the middle".to_string(),
            },
        ));

    DocPage::of("mask")
        .example(
            Example::new("mask-radial", "Radial", soft)
                .description("A circle, solid in the middle and fading at its edge; outside it the surface behind shows.")
                .code(
                    r#"Mask::radial("mask", 300.0, 180.0, content)
    .radius(140.0)
    .build(cx)"#,
                ),
        )
        .example(
            Example::new("mask-sharp-example", "A sharp window", sharp)
                .code(
                    r#"Mask::radial("mask", 300.0, 180.0, content)
    .at(0.35, 0.5)
    .radius(80.0)
    .feather(0.0)
    .build(cx)"#,
                )
                .note("feather is how much of the radius the edge fades over: 0 is a sharp circle, 100 a fade from the middle."),
        )
        .example(
            Example::new("mask-linear-example", "Linear", linear)
                .description("A fade along a line: here toward the bottom, solid for the first 30 %.")
                .code(
                    r#"Mask::linear("mask", 300.0, 180.0, 180.0, content)
    .fade(0.3, 1.0)
    .build(cx)"#,
                ),
        )
        .example(
            Example::new("mask-follow-example", "Following the pointer", follow)
                .description("Move the pointer over the picture: the window follows it on a spring.")
                .code(
                    r#"// state: pointer: FxPointer::new()
Mask::radial("mask", 300.0, 180.0, content)
    .radius(90.0)
    .feather(60.0)
    .follow(&s.pointer, |s: &mut App| &mut s.pointer)
    .build(cx)"#,
                )
                .note("The pointer is kept to the nearest of 8 × 8 zones, so the view runs again only when it crosses one."),
        )
        .build(s, cx)
}

const SECTION_LAYOUTS: [(&str, SectionLayout); 5] = [
    ("Stack", SectionLayout::Stack),
    ("Split", SectionLayout::Split),
    ("SplitReverse", SectionLayout::SplitReverse),
    ("Grid(3)", SectionLayout::Grid(3)),
    ("Banner", SectionLayout::Banner),
];

pub fn section(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let ls = &s.foundation_layout.layout;
    let (name, layout) = SECTION_LAYOUTS[ls.section_layout];
    let media = Background::new("section-media")
        .size(260.0, 160.0)
        .radius(t.radii.large)
        .gradient(GradientLayer::default())
        .grid(GridLayer {
            cell: 20.0,
            ..GridLayer::default()
        })
        .build(cx);
    let feature = |title: &str, words: &str| {
        Card::new()
            .style(CardStyle::Panel)
            .pad(t.spacing.s4)
            .child(
                col()
                    .gap(t.spacing.s1)
                    .child(Text::new(title).weight(TypeWeight::Semibold).build(cx))
                    .child(
                        Text::new(words)
                            .size(TypeSize::Xs)
                            .ink(TextInk::Muted)
                            .wrap(true)
                            .build(cx),
                    ),
            )
            .build(cx)
    };
    let mut demo = Section::new("section-demo", "Ship the interface, not the plumbing")
        .layout(layout)
        .eyebrow("New")
        .description("One band of a landing page: the same parts, laid out five ways.")
        .action(Button::new("section-start", "Get started").build(cx))
        .action(
            Button::new("section-docs", "Read the docs")
                .variant(ButtonVariant::Secondary)
                .build(cx),
        );
    if !matches!(layout, SectionLayout::Banner) {
        demo = demo.media(media);
    }
    if matches!(layout, SectionLayout::Grid(_)) {
        demo = demo.children([
            feature("Typed", "Every part checked when it is built."),
            feature("Themed", "Colours, room and type from tokens."),
            feature("Tested", "Scripts drive every page."),
        ]);
    }
    let layouts = col()
        .w_full()
        .gap(t.spacing.s4)
        .child(
            Segmented::new("section-layout", "Layout", SECTION_LAYOUTS.map(|(n, _)| n))
                .size(ButtonSize::Small)
                .selected(Some(ls.section_layout))
                .on_select(|s: &mut App, _, i| st(s).section_layout = i)
                .build(cx),
        )
        .child(demo.build(cx))
        .child(readout(
            cx,
            "section-layout-readout",
            format!("SectionLayout::{name}"),
        ));

    DocPage::of("section")
        .example(
            Example::new("section-layouts", "Layouts", layouts)
                .description("A heading, words, actions, media and content, arranged by one SectionLayout.")
                .code(
                    r#"Section::new("hero", "Ship the interface, not the plumbing")
    .layout(SectionLayout::Split)
    .eyebrow("New")
    .description("One band of a landing page.")
    .action(Button::new("start", "Get started").build(cx))
    .media(picture)
    .build(cx)"#,
                )
                .note("Split and SplitReverse stack from the M breakpoint down; Grid(n) drops to two columns at M and one at S.")
                .note("A section is a region for tools, named by its heading."),
        )
        .build(s, cx)
}

const RATIOS: [(&str, f32); 4] = [
    ("16:9", 16.0 / 9.0),
    ("4:3", 4.0 / 3.0),
    ("1:1", 1.0),
    ("21:9", 21.0 / 9.0),
];

pub fn aspect_ratio(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let ls = &s.foundation_layout.layout;
    let (name, ratio) = RATIOS[ls.aspect];
    let width = stage_w(cx, 360.0);
    let height = (width / ratio).round();
    let frame = col()
        .gap(t.spacing.s3)
        .child(
            Segmented::new("aspect-ratio-choice", "Ratio", RATIOS.map(|(n, _)| n))
                .size(ButtonSize::Small)
                .selected(Some(ls.aspect))
                .on_select(|s: &mut App, _, i| st(s).aspect = i)
                .build(cx),
        )
        .child(
            AspectRatio::new(
                width,
                ratio,
                col()
                    .align(Align::Center)
                    .gap(t.spacing.s1)
                    .child(
                        icon(Builtin::Camera)
                            .size(24.0)
                            .color(t.colors.text_muted)
                            .el(),
                    )
                    .child(Text::new(name).ink(TextInk::Muted).build(cx)),
            )
            .build(cx)
            .key("aspect-ratio-frame"),
        )
        .child(readout(
            cx,
            "aspect-ratio-readout",
            format!("{width:.0} × {height:.0} px"),
        ));

    let thumb = |key: &str, ratio: f32| {
        let w = 160.0;
        AspectRatio::new(
            w,
            ratio,
            Background::new(key.to_string())
                .size(w, (w / ratio).round())
                .gradient(GradientLayer::default())
                .lines(Default::default())
                .build(cx),
        )
        .build(cx)
    };
    let thumbs = wrap_row()
        .gap(t.spacing.s3)
        .align(Align::Start)
        .child(thumb("aspect-ratio-a", 1.0))
        .child(thumb("aspect-ratio-b", 4.0 / 3.0))
        .child(thumb("aspect-ratio-c", 3.0 / 4.0));

    DocPage::of("aspect-ratio")
        .example(
            Example::new("aspect-ratio-ratios", "Ratios", frame)
                .description("The frame is as tall as its width over the ratio, and clips what is in it.")
                .code("AspectRatio::new(360.0, 16.0 / 9.0, picture).build(cx)")
                .note("For a picture, Media::aspect sets the ratio with a placeholder while it loads."),
        )
        .example(
            Example::new("aspect-ratio-thumbs", "Thumbnails", thumbs)
                .code(
                    r#"row()
    .child(AspectRatio::new(160.0, 1.0, a).build(cx))
    .child(AspectRatio::new(160.0, 4.0 / 3.0, b).build(cx))
    .child(AspectRatio::new(160.0, 3.0 / 4.0, c).build(cx))"#,
                ),
        )
        .build(s, cx)
}

pub fn page(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let ls = &s.foundation_layout.layout;
    let builds = [
        (
            "a3f9c21",
            "Fix the toast's focus ring",
            Tone::Success,
            "Ready",
        ),
        ("7be04d8", "Bump the font cache", Tone::Success, "Ready"),
        (
            "c19a6e0",
            "Add the Section layouts",
            Tone::Accent,
            "Building",
        ),
        ("52d8b7f", "Drop the old pages", Tone::Danger, "Failed"),
        ("e04c3aa", "Theme the Banner", Tone::Success, "Ready"),
        ("91f2d6b", "Split folds into tabs", Tone::Success, "Ready"),
        (
            "0d7e5c4",
            "Mask follows the pointer",
            Tone::Success,
            "Ready",
        ),
    ];
    let rows = builds.map(|(sha, words, tone, state)| {
        Card::new()
            .style(CardStyle::Panel)
            .pad(t.spacing.s3)
            .child(
                row()
                    .align(Align::Center)
                    .gap(t.spacing.s3)
                    .child(
                        Text::new(sha)
                            .mono(true)
                            .size(TypeSize::Xs)
                            .ink(TextInk::Muted)
                            .build(cx),
                    )
                    .child(Text::new(words).build(cx).grow(1.0))
                    .child(Tag::new(state).tone(tone).build(cx)),
            )
            .build(cx)
    });
    let demo = Page::new("page-demo", "Deployments")
        .description("Every build of the main branch.")
        .tool(
            Button::new("page-demo-filter", "Filter")
                .variant(ButtonVariant::Secondary)
                .size(ButtonSize::Small)
                .icon(Builtin::Search)
                .on_press(|s: &mut App, _| st(s).page_note = "Filter pressed".to_string())
                .build(cx),
        )
        .tool(
            Button::new("page-demo-deploy", "Deploy")
                .size(ButtonSize::Small)
                .icon(Builtin::Rocket)
                .on_press(|s: &mut App, _| st(s).page_note = "Deploy pressed".to_string())
                .build(cx),
        )
        .children(rows)
        .build(cx)
        .h(340.0);
    let framed = col()
        .w_full()
        .gap(t.spacing.s2)
        .child(
            Card::new()
                .style(CardStyle::Sunken)
                .pad(0.0)
                .child(demo)
                .build(cx),
        )
        .child(readout(
            cx,
            "page-note",
            if ls.page_note.is_empty() {
                "No tool pressed yet"
            } else {
                &ls.page_note
            },
        ));

    DocPage::of("page")
        .example(
            Example::new("page-basic", "A region with a toolbar", framed)
                .description("A title, a line under it, the toolbar at the end of the header, and content that scrolls when it is taller than the room left.")
                .code(
                    r#"Page::new("deployments", "Deployments")
    .description("Every build of the main branch.")
    .tool(Button::new("filter", "Filter").variant(ButtonVariant::Secondary).build(cx))
    .tool(Button::new("deploy", "Deploy").build(cx))
    .children(rows)
    .build(cx)
    .h(340.0)"#,
                )
                .note("Give a page a height, or a parent that lets it grow; its content scrolls inside.")
                .note("scrolls(false) is for content that scrolls by itself, as a long virtual list does.")
                .note("The toolbar is one stop for Tab; the arrow keys move inside it."),
        )
        .build(s, cx)
}

pub fn grip(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let both = row()
        .align(Align::Center)
        .gap(t.spacing.s6)
        .child(
            row()
                .align(Align::Center)
                .gap(t.spacing.s2)
                .child(Grip::vertical().build(cx))
                .child(Text::new("vertical: rows").ink(TextInk::Muted).build(cx)),
        )
        .child(
            row()
                .align(Align::Center)
                .gap(t.spacing.s2)
                .child(Grip::horizontal().build(cx))
                .child(
                    Text::new("horizontal: splitters")
                        .ink(TextInk::Muted)
                        .build(cx),
                ),
        );
    let tasks = ["Write the release notes", "Record the demo", "Tag v0.4"];
    let rows = col()
        .w(stage_w(cx, 360.0))
        .gap(t.spacing.s2)
        .children(tasks.map(|words| {
            Card::new()
                .style(CardStyle::Panel)
                .pad(t.spacing.s2)
                .child(
                    row()
                        .align(Align::Center)
                        .gap(t.spacing.s2)
                        .child(Grip::vertical().build(cx))
                        .child(Text::new(words).build(cx)),
                )
                .build(cx)
        }));

    DocPage::of("grip")
        .example(
            Example::new("grip-orientations", "Orientations", both)
                .code("Grip::vertical().build(cx)\nGrip::horizontal().build(cx)"),
        )
        .example(
            Example::new("grip-rows", "On rows", rows)
                .description("The handle that says a row can be moved.")
                .code(
                    r#"row()
    .gap(t.spacing.s2)
    .child(Grip::vertical().build(cx))
    .child(Text::new("Write the release notes").build(cx))"#,
                )
                .note("A grip is only a picture: the sortable list or the split that holds it does the dragging (see SortableList)."),
        )
        .build(s, cx)
}
