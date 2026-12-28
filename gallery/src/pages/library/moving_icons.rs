//! The pages of the kit's `moving_icons`: icons that act out what they mean, and pictures for
//! empty places.

use weft::{Align, Cx, El, Role, col, row, wrap_row};
use weft_kit::{
    Illustration, IsoKind, IsoScene, MovingGlyph, MovingIcon, Scene, Switch, Text, TextInk,
    TextInput, TypeSize,
};

use crate::App;
use crate::doc::{DocPage, Example, captioned, demos, note, say, stack};

/// The demo models of these pages.
#[derive(Default)]
pub struct State {
    icon_query: String,
    scene_query: String,
    iso_query: String,
    /// The icon under the pointer.
    over: Option<usize>,
    /// How often each icon was pressed.
    plays: Vec<u64>,
    /// The two-state icons that are on.
    on: [bool; 8],
    looping: bool,
    row_over: bool,
    /// The scene shown large.
    scene: usize,
    idle: bool,
    runs: [u64; 10],
}

fn st(s: &mut App) -> &mut State {
    &mut s.library.moving_icons
}

/// The page of the entry `id`, or `None` for one that is not here.
pub fn page(id: &str, s: &App, cx: &Cx) -> Option<El<App>> {
    let examples = match id {
        "moving-icon" => icons(s, cx),
        "illustration" => illustrations(s, cx),
        "iso-scene" => isometric(s, cx),
        _ => return None,
    };
    Some(
        examples
            .into_iter()
            .fold(DocPage::of(id), DocPage::example)
            .build(s, cx),
    )
}

/// What the page of `id` puts over the window.
pub fn overlays(_id: &str, _s: &App, _cx: &Cx) -> Vec<El<App>> {
    Vec::new()
}

/// "MenuClose" as "menu close".
fn words(name: impl std::fmt::Debug) -> String {
    let mut out = String::new();
    for c in format!("{name:?}").chars() {
        if c.is_uppercase() && !out.is_empty() {
            out.push(' ');
        }
        out.extend(c.to_lowercase());
    }
    out
}

fn matches(name: &str, query: &str) -> bool {
    name.contains(&query.trim().to_lowercase())
}

fn search(
    cx: &Cx,
    key: &'static str,
    label: &'static str,
    value: &str,
    set: fn(&mut State) -> &mut String,
) -> El<App> {
    TextInput::new(key, label, value)
        .placeholder(label)
        .clearable(true)
        .on_change(move |s: &mut App, _, v| *set(st(s)) = v)
        .build(cx)
        .w(240.0)
}

/// A pressable tile of a wall: a picture over its name.
fn tile(cx: &Cx, key: String, name: String, width: f32, picture: El<App>) -> El<App> {
    let t = cx.theme();
    col()
        .key(key)
        .role(Role::Button)
        .label(name.clone())
        .focusable()
        .focus_ring(t.colors.accent)
        .w(width)
        .align(Align::Center)
        .gap(t.spacing.s2)
        .pad(t.spacing.s3)
        .radius(t.radii.medium)
        .hover_fill(weft_kit::hover_veil(t))
        .animate(weft::motion::Motion::ease(t.motion.fast))
        .child(picture)
        .child(
            Text::new(name)
                .size(TypeSize::Xs)
                .ink(TextInk::Muted)
                .build(cx),
        )
}

fn wall(cx: &Cx, key: &'static str, tiles: Vec<El<App>>) -> El<App> {
    let t = cx.theme();
    if tiles.is_empty() {
        return Text::new("Nothing by that name.")
            .ink(TextInk::Muted)
            .build(cx)
            .key(key);
    }
    wrap_row()
        .key(key)
        .w_full()
        .gap(t.spacing.s1)
        .children(tiles)
}

fn icon_wall(s: &App, cx: &Cx) -> El<App> {
    let d = &s.library.moving_icons;
    let tiles = MovingGlyph::ALL
        .iter()
        .enumerate()
        .filter(|(_, g)| matches(&words(g), &d.icon_query))
        .map(|(i, &g)| {
            let icon = MovingIcon::new(format!("icon-{i}"), g)
                .size(32.0)
                .hovered(d.over == Some(i))
                .replay(d.plays.get(i).copied().unwrap_or(0))
                .looping(d.looping)
                .build(cx);
            tile(cx, format!("moving-{g:?}"), words(g), 96.0, icon)
                .on_hover(move |s: &mut App, on| {
                    let d = st(s);
                    if on {
                        d.over = Some(i);
                    } else if d.over == Some(i) {
                        d.over = None;
                    }
                })
                .on_press(move |s: &mut App| {
                    let d = st(s);
                    d.plays.resize(MovingGlyph::ALL.len(), 0);
                    d.plays[i] += 1;
                    say(s, "moving-icon", format!("Played {}", words(g)));
                })
        })
        .collect();
    wall(cx, "moving-wall", tiles)
}

const TWO: [MovingGlyph; 8] = [
    MovingGlyph::PlayPause,
    MovingGlyph::MenuClose,
    MovingGlyph::PlusMinus,
    MovingGlyph::Lock,
    MovingGlyph::Mic,
    MovingGlyph::Volume,
    MovingGlyph::Heart,
    MovingGlyph::Bookmark,
];

fn icons(s: &App, cx: &Cx) -> Vec<Example> {
    let t = cx.theme();
    let d = &s.library.moving_icons;
    let all = stack(
        cx,
        [
            wrap_row()
                .w_full()
                .align(Align::Center)
                .gap(t.spacing.s4)
                .child(search(
                    cx,
                    "moving-search",
                    "Search icons",
                    &d.icon_query,
                    |d| &mut d.icon_query,
                ))
                .child(
                    Switch::new("moving-loop", "Loop")
                        .on(d.looping)
                        .on_change(|s: &mut App, _, on| st(s).looping = on)
                        .build(cx),
                ),
            icon_wall(s, cx),
            note(s, cx, "moving-icon", "Point at one, or press it."),
        ],
    );
    let toggles = demos(cx).children(TWO.iter().enumerate().map(|(i, &g)| {
        let icon = MovingIcon::new(format!("icon-two-{i}"), g)
            .size(32.0)
            .on(d.on[i])
            .build(cx);
        let name = words(g);
        tile(cx, format!("moving-two-{g:?}"), name, 96.0, icon)
            .role(Role::Switch)
            .checked(d.on[i])
            .on_press(move |s: &mut App| st(s).on[i] = !st(s).on[i])
    }));
    let save_row = row()
        .key("moving-row")
        .align(Align::Center)
        .gap(t.spacing.s3)
        .pad(t.spacing.s3)
        .radius(t.radii.medium)
        .hover_fill(weft_kit::hover_veil(t))
        .on_hover(|s: &mut App, on| st(s).row_over = on)
        .child(
            MovingIcon::new("row-icon", MovingGlyph::Download)
                .hovered(d.row_over)
                .build(cx),
        )
        .child(Text::new("Download the yearly summary").build(cx));
    let looks = demos(cx)
        .align(Align::End)
        .child(captioned(
            cx,
            "16 px",
            MovingIcon::new("small", MovingGlyph::Bell)
                .size(16.0)
                .label("Alerts")
                .build(cx),
        ))
        .child(captioned(
            cx,
            "64 px, thin",
            MovingIcon::new("large", MovingGlyph::Gear)
                .size(64.0)
                .stroke(1.0)
                .looping(true)
                .build(cx),
        ))
        .child(captioned(
            cx,
            "Danger",
            MovingIcon::new("danger", MovingGlyph::Trash)
                .size(32.0)
                .color(t.colors.danger)
                .looping(true)
                .build(cx),
        ))
        .child(captioned(
            cx,
            "Working",
            MovingIcon::new("working", MovingGlyph::Coffee)
                .size(32.0)
                .looping(true)
                .build(cx),
        ));
    vec![
        Example::new("moving-all", "Sixty-six icons", all)
            .description("Each makes the one movement that is in its nature.")
            .code(
                r#"MovingIcon::new("bell", MovingGlyph::Bell)
    .hovered(s.over_row)
    .replay(s.new_alerts)
    .label("Alerts")
    .build(cx)"#,
            ),
        Example::new("moving-states", "Two states", toggles)
            .description("Press one: it moves from one state to the other.")
            .code(
                r#"MovingIcon::new("play", MovingGlyph::PlayPause)
    .on(s.playing)
    .build(cx)"#,
            ),
        Example::new("moving-parent", "Played by what it belongs to", save_row)
            .description("The row says when the pointer is on it.")
            .code(
                r#"row()
    .on_hover(|s: &mut App, on| s.over_row = on)
    .child(MovingIcon::new("get", MovingGlyph::Download).hovered(s.over_row).build(cx))"#,
            ),
        Example::new("moving-looks", "Size, line and colour", looks).code(
            r#"MovingIcon::new("busy", MovingGlyph::Coffee).size(32.0).looping(true).build(cx)"#,
        ),
    ]
}

fn illustrations(s: &App, cx: &Cx) -> Vec<Example> {
    let t = cx.theme();
    let d = &s.library.moving_icons;
    let shown = Scene::ALL[d.scene];
    let large = col()
        .w_full()
        .align(Align::Center)
        .gap(t.spacing.s2)
        .child(
            Illustration::new("illustration-large", shown)
                .width(320.0)
                .idle(d.idle)
                .label(words(shown))
                .build(cx),
        )
        .child(
            Text::new(words(shown))
                .ink(TextInk::Muted)
                .build(cx)
                .key("illustration-shown"),
        )
        .child(
            Switch::new("illustration-idle", "Idle motion")
                .on(d.idle)
                .on_change(|s: &mut App, _, on| st(s).idle = on)
                .build(cx),
        );
    let tiles = Scene::ALL
        .iter()
        .enumerate()
        .filter(|(_, g)| matches(&words(g), &d.scene_query))
        .map(|(i, &g)| {
            let picture = Illustration::new(format!("picture-{i}"), g)
                .width(144.0)
                .build(cx);
            tile(cx, format!("scene-{g:?}"), words(g), 164.0, picture)
                .on_press(move |s: &mut App| st(s).scene = i)
        })
        .collect();
    let all = stack(
        cx,
        [
            search(cx, "scene-search", "Search scenes", &d.scene_query, |d| {
                &mut d.scene_query
            }),
            wall(cx, "scene-wall", tiles),
        ],
    );
    vec![
        Example::new("illustration-one", "One, large", large)
            .description("Sharp at any size, and still unless asked to move.")
            .code(
                r#"Illustration::new("empty", Scene::NoMessages)
    .width(320.0)
    .idle(true)
    .build(cx)"#,
            ),
        Example::new("illustration-all", "Eighteen empty places", all)
            .description("Press one to see it large."),
    ]
}

fn isometric(s: &App, cx: &Cx) -> Vec<Example> {
    let t = cx.theme();
    let d = &s.library.moving_icons;
    let tiles = IsoKind::ALL
        .iter()
        .enumerate()
        .filter(|(_, g)| matches(&words(g), &d.iso_query))
        .map(|(i, &g)| {
            let picture = IsoScene::new(format!("picture-{i}"), g)
                .size(176.0)
                .float_in(d.runs[i])
                .build(cx);
            tile(cx, format!("iso-{g:?}"), words(g), 196.0, picture).on_press(move |s: &mut App| {
                st(s).runs[i] += 1;
                say(s, "iso-scene", format!("Replayed {}", words(g)));
            })
        })
        .collect();
    let all = stack(
        cx,
        [
            search(cx, "iso-search", "Search scenes", &d.iso_query, |d| {
                &mut d.iso_query
            }),
            wall(cx, "iso-wall", tiles),
            note(s, cx, "iso-scene", "Press one to see it float in again."),
        ],
    );
    let coloured = demos(cx)
        .child(captioned(
            cx,
            "Success",
            IsoScene::new("success", IsoKind::ServerRack)
                .size(176.0)
                .color(t.colors.success)
                .build(cx),
        ))
        .child(captioned(
            cx,
            "Warning",
            IsoScene::new("warning", IsoKind::Warehouse)
                .size(176.0)
                .color(t.colors.warning)
                .build(cx),
        ))
        .child(captioned(
            cx,
            "Danger",
            IsoScene::new("alarm", IsoKind::Network)
                .size(176.0)
                .color(t.colors.danger)
                .build(cx),
        ));
    vec![
        Example::new("iso-all", "Ten scenes", all).code(
            r#"IsoScene::new("rack", IsoKind::ServerRack)
    .size(176.0)
    .float_in(s.run)
    .build(cx)"#,
        ),
        Example::new("iso-colour", "One colour, three shades", coloured).code(
            r#"IsoScene::new("rack", IsoKind::ServerRack).color(t.colors.success).build(cx)"#,
        ),
    ]
}
