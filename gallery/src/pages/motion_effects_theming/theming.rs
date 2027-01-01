//! Theming: the appearance, the live theme settings, settings cards and the data theme.

use std::rc::Rc;

use weft::{Cx, Density, El, Scheme, SchemeChoice, col, list, row, text};
use weft_kit::{
    BarChart, BarPoint, Button, ButtonSize, ButtonVariant, DataMode, DataTheme, DataThemeProvider,
    DataVariant, Edge, GridLines, LineChart, LineSeries, Segmented, Select, SettingsCard,
    SettingsRow, StyleOverlay, StylePanel, Switch, ThemeSwitcher,
};

use super::staged;
use crate::doc::{DocPage, Example, readout, stage_w};
use crate::{App, GRADIENTS};

/// The models of the Theming pages.
#[derive(Default)]
pub struct Theming {
    pub part_choice: usize,
    pub part_open: bool,
    pub overlay_open: bool,
    pub overlay_edge: usize,
    pub notify: bool,
    pub digest: usize,
    pub public: bool,
    pub danger_note: String,
    pub data_mode: usize,
    pub data_variant: usize,
    pub data_grid: usize,
}

/// The words of the appearance choices, in the order `ThemeSwitcher` takes them.
const SCHEMES: [&str; 3] = ["Light", "Dark", "System"];

fn scheme_name(c: SchemeChoice) -> &'static str {
    match c {
        SchemeChoice::Light => SCHEMES[0],
        SchemeChoice::Dark => SCHEMES[1],
        SchemeChoice::System => SCHEMES[2],
    }
}

pub fn theme_switcher(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let choice = s.style.scheme;
    DocPage::of("theme-switcher")
        .example(
            Example::new(
                "theme-switcher-basic",
                "Icons",
                staged(
                    cx,
                    ThemeSwitcher::new("theme-switcher-demo", "Appearance", SCHEMES, choice)
                        .on_change(App::set_scheme)
                        .build(cx),
                    [readout(
                        cx,
                        "theme-switcher-note",
                        format!("Appearance: {}", scheme_name(choice)),
                    )],
                ),
            )
            .description("A sun, a moon and a screen. This one is the gallery's own appearance.")
            .code(
                r#"ThemeSwitcher::new("theme", "Appearance", ["Light", "Dark", "System"], s.scheme)
    .on_change(|s: &mut App, _, choice| s.scheme = choice)
    .build(cx)"#,
            )
            .note("A press asks the window for the scheme, then tells on_change, where the app keeps it.")
            .note("The segments are keyed <key>:0 (light), <key>:1 (dark) and <key>:2 (system)."),
        )
        .example(
            Example::new(
                "theme-switcher-labels",
                "With words and sizes",
                col()
                    .gap(t.spacing.s3)
                    .child(
                        ThemeSwitcher::new("theme-switcher-words", "Appearance", SCHEMES, choice)
                            .show_labels(true)
                            .on_change(App::set_scheme)
                            .build(cx),
                    )
                    .child(
                        ThemeSwitcher::new("theme-switcher-large", "Appearance", SCHEMES, choice)
                            .size(ButtonSize::Large)
                            .on_change(App::set_scheme)
                            .build(cx),
                    ),
            )
            .description("The words show beside the icons; the size matches a button's.")
            .code(
                r#"ThemeSwitcher::new("theme", "Appearance", ["Light", "Dark", "System"], s.scheme)
    .show_labels(true)
    .size(ButtonSize::Large)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new("theme-switcher-part", "A part with a theme of its own", part(s, cx))
                .description("This part is dark and compact whatever the window is.")
                .code(
                    r#"let dark = Rc::new(cx.theme_for(Scheme::Dark).with_density(Density::Compact));
cx.themed(&dark, |cx| col().fill(cx.theme().colors.page).child(panel(s, cx)))"#,
                )
                .note("Lists, menus, tooltips, the selection and the scroll bars in it follow."),
        )
        .build(s, cx)
}

/// A dark, compact part in a window of either scheme: the kit's parts, a list and an overlay.
fn part(s: &App, cx: &Cx) -> El<App> {
    let st = &s.motion_effects_theming.theming;
    let theme = Rc::new(cx.theme_for(Scheme::Dark).with_density(Density::Compact));
    cx.themed(&theme, |cx| {
        let t = cx.theme();
        col()
            .key("theme-part")
            .w(stage_w(cx, 320.0))
            .gap(t.spacing.s3)
            .pad(t.spacing.s4)
            .radius(t.radii.large)
            .fill(t.colors.page)
            .child(text("Always dark").key("theme-part-words").selectable())
            .child(
                Select::new("theme-part-select", "Pick a level")
                    .open(st.part_open)
                    .option("Low")
                    .option("Medium")
                    .option("High")
                    .selected(Some(st.part_choice))
                    .on_open(|s: &mut App, open| s.motion_effects_theming.theming.part_open = open)
                    .on_choose(|s: &mut App, i| {
                        let st = &mut s.motion_effects_theming.theming;
                        (st.part_choice, st.part_open) = (i, false);
                    })
                    .build(cx),
            )
            .child(
                row()
                    .gap(t.spacing.s2)
                    .child(Button::new("theme-part-run", "Run").build(cx))
                    .child(
                        Button::new("theme-part-stop", "Stop")
                            .variant(ButtonVariant::Outline)
                            .build(cx),
                    ),
            )
            .child(
                list(
                    "theme-part-rows",
                    40,
                    |i| format!("theme-part-row:{i}"),
                    |_: &App, cx: &Cx, i| {
                        let t = cx.theme();
                        row().h(24.0).child(
                            text(format!("Row {i}"))
                                .font_size(t.text.sm.size)
                                .color(t.colors.text_muted),
                        )
                    },
                )
                .h(96.0)
                .scroll_y(),
            )
    })
}

pub fn style_panel(s: &App, cx: &Cx) -> El<App> {
    DocPage::of("style-panel")
        .example(
            Example::new(
                "style-panel-basic",
                "The gallery's own settings",
                StylePanel::new("style-panel-demo", "Style", &s.style, |s: &mut App| {
                    &mut s.style
                })
                .gradient_labels("Gradient", GRADIENTS)
                .on_change(App::keep_style)
                .build(cx),
            )
            .description(
                "Scheme, accent, gradient, greys, corners, scaling, transitions, solid style and lines.",
            )
            .code(
                r#"StylePanel::new("style", "Style", &s.style, |s: &mut App| &mut s.style)
    .gradient_labels("Gradient", GradientColor::ALL.map(|g| s.words.gradient(g)))
    .build(cx)"#,
            )
            .note("A change is written to the StyleSettings and the window gets the new themes at once.")
            .note("on_change runs after each change: write the settings (to_string) to a file, and start with StyleSettings::read and install.")
            .note("gradient_labels adds the gradients: they turn every fill of the accent and of the tones into one, charts and tints with them: Theme::with_gradient does it for an app without the panel.")
            .note("StyleWords gives it the app's words; base gives it the app's own themes."),
        )
        .build(s, cx)
}

const EDGES: [(&str, Edge); 3] = [
    ("Right", Edge::Right),
    ("Left", Edge::Left),
    ("Bottom", Edge::Bottom),
];

pub fn style_overlay(s: &App, cx: &Cx) -> El<App> {
    let st = &s.motion_effects_theming.theming;
    DocPage::of("style-overlay")
        .example(
            Example::new(
                "style-overlay-basic",
                "From an edge",
                staged(
                    cx,
                    Segmented::new(
                        "style-overlay-edge",
                        "Edge",
                        EDGES.iter().map(|(name, _)| *name),
                    )
                    .selected(Some(st.overlay_edge))
                    .on_select(|s: &mut App, _, i| {
                        s.motion_effects_theming.theming.overlay_edge = i
                    })
                    .build(cx),
                    [Button::new("style-overlay-open", "Open the style overlay")
                        .variant(ButtonVariant::Primary)
                        .on_press(|s: &mut App, _| {
                            s.motion_effects_theming.theming.overlay_open = true
                        })
                        .build(cx)],
                ),
            )
            .description("A sheet that holds a StylePanel, from the edge you pick.")
            .code(
                r#"// In the view, while it is open:
let panel = StylePanel::new("style-panel", "Style", &s.style, |s: &mut App| &mut s.style);
root.children(
    StyleOverlay::new("style", "Style", panel)
        .edge(Edge::Left)
        .close_label("Close")
        .on_dismiss(|s: &mut App, _| s.style_open = false)
        .build(cx),
)"#,
            )
            .note("It holds the focus while open and closes by its button, Escape or a press on the dimmed window.")
            .note("build gives the scrim and the sheet; lay both over the window."),
        )
        .build(s, cx)
}

/// The overlay of the StyleOverlay page while it is open.
pub fn overlays(s: &App, cx: &Cx) -> Vec<El<App>> {
    let st = &s.motion_effects_theming.theming;
    if !st.overlay_open {
        return Vec::new();
    }
    let edge = EDGES[st.overlay_edge.min(EDGES.len() - 1)].1;
    let panel = StylePanel::new("style-overlay-panel", "Style", &s.style, |s: &mut App| {
        &mut s.style
    })
    .gradient_labels("Gradient", GRADIENTS)
    .on_change(App::keep_style);
    StyleOverlay::new("style-overlay-sheet", "Style", panel)
        .edge(edge)
        .size(if edge == Edge::Bottom { 360.0 } else { 320.0 })
        .close_label("Close")
        .on_dismiss(|s: &mut App, _| s.motion_effects_theming.theming.overlay_open = false)
        .build(cx)
        .into()
}

pub fn setting(s: &App, cx: &Cx) -> El<App> {
    let st = &s.motion_effects_theming.theming;
    let card = SettingsCard::new()
        .key("setting-card")
        .title("Notifications")
        .description("How and when we reach you.")
        .row(
            SettingsRow::new(
                "Email me",
                Switch::new("setting-notify", "Email me")
                    .hide_label()
                    .on(st.notify)
                    .on_change(|s: &mut App, _, on| s.motion_effects_theming.theming.notify = on)
                    .build(cx),
            )
            .hint("Mentions, replies and reviews."),
        )
        .row(
            SettingsRow::new(
                "Digest",
                Segmented::new("setting-digest", "Digest", ["Daily", "Weekly", "Never"])
                    .selected(Some(st.digest))
                    .on_select(|s: &mut App, _, i| s.motion_effects_theming.theming.digest = i)
                    .build(cx),
            )
            .hint("A summary of what you missed."),
        )
        .row(
            SettingsRow::new(
                "Public profile",
                Switch::new("setting-public", "Public profile")
                    .hide_label()
                    .on(st.public)
                    .on_change(|s: &mut App, _, on| s.motion_effects_theming.theming.public = on)
                    .build(cx),
            )
            .hint("Anyone can see your name and avatar.")
            .stacked(),
        )
        .footer(readout(
            cx,
            "setting-note",
            format!(
                "Email {}, digest {}, profile {}",
                if st.notify { "on" } else { "off" },
                ["daily", "weekly", "never"][st.digest],
                if st.public { "public" } else { "private" }
            ),
        ))
        .build(cx);
    let danger = SettingsCard::new()
        .key("setting-danger")
        .title("Danger zone")
        .description("These cannot be undone.")
        .danger(true)
        .aside(true)
        .row(
            SettingsRow::new(
                "Delete the workspace",
                Button::new("setting-delete", "Delete")
                    .danger(true)
                    .size(ButtonSize::Small)
                    .on_press(|s: &mut App, _| {
                        s.motion_effects_theming.theming.danger_note =
                            "Asked to delete the workspace".into()
                    })
                    .build(cx),
            )
            .hint("Every page, file and member goes.")
            .danger(true),
        )
        .footer(readout(
            cx,
            "setting-danger-note",
            if st.danger_note.is_empty() {
                "Nothing asked yet".to_string()
            } else {
                st.danger_note.clone()
            },
        ))
        .build(cx);
    DocPage::of("setting")
        .example(
            Example::new("setting-rows", "A card of settings", card)
                .description("Each row is a label, a hint and its control; stacked puts the control under.")
                .code(
                    r#"SettingsCard::new()
    .title("Notifications")
    .description("How and when we reach you.")
    .row(
        SettingsRow::new("Email me", Switch::new("notify", "Email me").hide_label().on(s.notify).build(cx))
            .hint("Mentions, replies and reviews."),
    )
    .row(SettingsRow::new("Public profile", switch).stacked())
    .footer(footer)
    .build(cx)"#,
                ),
        )
        .example(
            Example::new("setting-danger-zone", "A danger zone beside its heading", danger)
                .description("danger tints the frame and the heading; aside puts the heading beside the card.")
                .code(
                    r#"SettingsCard::new()
    .title("Danger zone")
    .danger(true)
    .aside(true)
    .row(
        SettingsRow::new("Delete the workspace", Button::new("delete", "Delete").danger(true).build(cx))
            .danger(true),
    )
    .build(cx)"#,
                )
                .note("aside falls back to the heading above the card below the S breakpoint."),
        )
        .build(s, cx)
}

pub fn data_theme_provider(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let st = &s.motion_effects_theming.theming;
    let mode = [
        DataMode::Categorical,
        DataMode::Divergent,
        DataMode::Sequential,
    ][st.data_mode];
    let variant = [
        DataVariant::Gradient,
        DataVariant::Flat,
        DataVariant::Outline,
    ][st.data_variant];
    let grid = [GridLines::Y, GridLines::Both, GridLines::None][st.data_grid];
    let theme = DataTheme::new()
        .mode(mode)
        .variant(variant)
        .grid(grid)
        .height(160.0);
    let charts = DataThemeProvider::new(theme).build(|| {
        col()
            .w_full()
            .gap(t.spacing.s3)
            .child(
                LineChart::new(
                    "data-theme-line",
                    "Visits",
                    [
                        LineSeries::new("Web", [12.0, 18.0, 15.0, 24.0, 28.0, 26.0]),
                        LineSeries::new("Desktop", [8.0, 10.0, 14.0, 13.0, 17.0, 21.0]),
                        LineSeries::new("Mobile", [4.0, 7.0, 6.0, 9.0, 12.0, 15.0]),
                    ],
                )
                .x_labels(["Jan", "Feb", "Mar", "Apr", "May", "Jun"])
                .height(160.0)
                .build(cx),
            )
            .child(
                BarChart::new(
                    "data-theme-bars",
                    "Releases",
                    [
                        BarPoint::new("Core", 14.0),
                        BarPoint::new("Kit", 22.0),
                        BarPoint::new("Text", 9.0),
                        BarPoint::new("Gallery", 17.0),
                    ],
                )
                .height(140.0)
                .build(cx),
            )
    });
    let pick = |key: &str, label: &str, words: [&str; 3], at: usize, set: fn(&mut App, usize)| {
        Segmented::new(key.to_string(), label, words)
            .selected(Some(at))
            .size(ButtonSize::Small)
            .on_select(move |s: &mut App, _, i| set(s, i))
            .build(cx)
    };
    DocPage::of("data-theme-provider")
        .example(
            Example::new(
                "data-theme-provider-basic",
                "One theme for every chart inside",
                staged(
                    cx,
                    charts,
                    [
                        pick(
                            "data-theme-mode",
                            "Mode",
                            ["Categorical", "Divergent", "Sequential"],
                            st.data_mode,
                            |s, i| s.motion_effects_theming.theming.data_mode = i,
                        ),
                        pick(
                            "data-theme-variant",
                            "Variant",
                            ["Gradient", "Flat", "Outline"],
                            st.data_variant,
                            |s, i| s.motion_effects_theming.theming.data_variant = i,
                        ),
                        pick(
                            "data-theme-grid",
                            "Grid",
                            ["Y", "Both", "None"],
                            st.data_grid,
                            |s, i| s.motion_effects_theming.theming.data_grid = i,
                        ),
                    ],
                ),
            )
            .description(
                "The palette mode, the fill, the grid and the height come from the provider.",
            )
            .code(
                r#"let theme = DataTheme::new()
    .mode(DataMode::Sequential)
    .variant(DataVariant::Flat)
    .grid(GridLines::Both)
    .height(160.0);
DataThemeProvider::new(theme).build(|| {
    col()
        .child(LineChart::new("visits", "Visits", series).build(cx))
        .child(BarChart::new("releases", "Releases", bars).build(cx))
})"#,
            )
            .note("Providers nest; the innermost wins. A chart's own data theme wins over both.")
            .note("Keep the theme's settings in the state: a change redraws every chart under it."),
        )
        .build(s, cx)
}
