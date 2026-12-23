//! The pages of the kit's `gallery3d`: pictures and things in space: walls, rings and corridors of pictures, a coin, dice.

use std::sync::OnceLock;

use weft::{Builtin, Cx, El, ImageFit, Picture, col, icon, image, row, text, wrap_row};
use weft_kit::{
    BounceLoader, Button, ButtonVariant, Coin3d, CordModel, Corridor, CoverFlow, Cradle, Cube3d,
    CubeModel, Dice3d, FlipCard, Helix3d, Hotspots, LogoRotator, Orbit, Orbits, PanModel,
    PanoramaView, PullCord, Ring3d, RotatorModel, Switch, TossModel, Wall3d, WallShape,
};

use crate::App;
use crate::doc::{DocPage, Example, note, say, stage_w, with_note};

/// The demo models of these pages.
pub struct State {
    ring: Orbit,
    turning: bool,
    flow: Orbit,
    helix: Orbit,
    hall: Orbit,
    pan: PanModel,
    cube: CubeModel,
    card: bool,
    coin: TossModel,
    heads: bool,
    dice: TossModel,
    values: [u8; 3],
    marks: RotatorModel,
    spot: Option<usize>,
    cord: CordModel,
    lamp: bool,
}

impl Default for State {
    fn default() -> State {
        State {
            ring: Orbit::new(0),
            turning: false,
            flow: Orbit::new(3),
            helix: Orbit::new(2),
            hall: Orbit::new(0),
            pan: PanModel::default(),
            cube: CubeModel::default(),
            card: false,
            coin: TossModel::default(),
            heads: true,
            dice: TossModel::default(),
            values: [3, 5, 1],
            marks: RotatorModel::default(),
            spot: None,
            cord: CordModel::default(),
            lamp: false,
        }
    }
}

/// The page of the entry `id`, or `None` for one that is not here.
pub fn page(id: &str, s: &App, cx: &Cx) -> Option<El<App>> {
    Some(match id {
        "ring3d" => ring(s, cx),
        "cover-flow" => cover_flow(s, cx),
        "helix3d" => helix(s, cx),
        "corridor" => corridor(s, cx),
        "wall3d" => wall(s, cx),
        "panorama-view" => panorama(s, cx),
        "cube3d" => cube(s, cx),
        "flip-card" => flip_card(s, cx),
        "coin3d" => coin(s, cx),
        "dice3d" => dice(s, cx),
        "logo-rotator" => rotator(s, cx),
        "hotspots" => hotspots(s, cx),
        "pull-cord" => pull_cord(s, cx),
        "orbits" => orbits(s, cx),
        "cradle" => cradle(s, cx),
        "bounce-loader" => bounce(s, cx),
        _ => return None,
    })
}

/// What the page of `id` puts over the window.
pub fn overlays(_id: &str, _s: &App, _cx: &Cx) -> Vec<El<App>> {
    Vec::new()
}

const PLACES: [&str; 8] = [
    "Dawn ridge",
    "Salt flats",
    "Pine lake",
    "Red canyon",
    "Fog harbour",
    "Night pass",
    "Green terraces",
    "Snow field",
];

/// Sky top, sky bottom, sun, far hills, near hills.
const HUES: [[[u8; 3]; 5]; 8] = [
    [
        [64, 82, 148],
        [244, 170, 128],
        [255, 224, 170],
        [138, 92, 122],
        [62, 46, 82],
    ],
    [
        [108, 170, 214],
        [224, 236, 240],
        [255, 250, 222],
        [196, 178, 160],
        [150, 122, 104],
    ],
    [
        [42, 96, 128],
        [170, 214, 208],
        [252, 242, 200],
        [58, 112, 104],
        [24, 60, 62],
    ],
    [
        [236, 140, 92],
        [250, 208, 150],
        [255, 240, 204],
        [176, 84, 62],
        [108, 44, 44],
    ],
    [
        [126, 142, 160],
        [210, 214, 218],
        [244, 244, 236],
        [108, 122, 138],
        [58, 70, 88],
    ],
    [
        [14, 20, 48],
        [62, 62, 112],
        [228, 232, 255],
        [44, 42, 82],
        [16, 16, 36],
    ],
    [
        [96, 160, 196],
        [216, 232, 196],
        [255, 246, 196],
        [106, 152, 82],
        [52, 96, 52],
    ],
    [
        [132, 176, 220],
        [232, 240, 250],
        [255, 255, 240],
        [168, 190, 214],
        [96, 122, 156],
    ],
];

/// A made landscape whose left and right ends meet.
fn paint_land(w: u32, h: u32, which: usize) -> Picture {
    let [top, low, sun, far, near] = HUES[which % HUES.len()].map(|c| c.map(f32::from));
    let mix = |a: [f32; 3], b: [f32; 3], t: f32| {
        let t = t.clamp(0.0, 1.0);
        [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t)
    };
    let seed = which as f32 * 1.7;
    let turns = (w as f32 / h as f32).round().max(1.0);
    let ridge = |x: f32, base: f32, high: f32, f: f32, shift: f32| {
        let a = x / w as f32 * std::f32::consts::TAU * turns;
        // One slow swell over the whole width keeps a wide picture from repeating itself.
        let swell = (x / w as f32 * std::f32::consts::TAU + shift * 0.7).sin();
        base - high * (0.6 * (a * f + shift).sin() + 0.4 * (a * (f + 2.0) + shift * 2.3).sin())
            - (turns - 1.0).min(1.0) * high * 0.6 * swell
    };
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let (fx, fy) = (x as f32, y as f32 / h as f32);
            let mut c = mix(top, low, fy / 0.7);
            let sx = w as f32 * (0.28 + 0.06 * (which % 5) as f32);
            let d = ((fx - sx).powi(2) + (y as f32 - h as f32 * 0.3).powi(2)).sqrt();
            c = mix(c, sun, h as f32 * 0.09 - d + 0.5);
            let back = ridge(fx, 0.62, 0.11, 1.0, seed);
            c = mix(c, far, (fy - back) * h as f32 + 0.5);
            let front = ridge(fx, 0.8, 0.08, 2.0, seed * 2.0 + 1.0);
            c = mix(c, near, (fy - front) * h as f32 + 0.5);
            out.extend_from_slice(&[c[0] as u8, c[1] as u8, c[2] as u8, 255]);
        }
    }
    Picture::from_rgba(w, h, out)
}

fn land(i: usize) -> &'static Picture {
    static ALL: OnceLock<Vec<Picture>> = OnceLock::new();
    &ALL.get_or_init(|| (0..PLACES.len()).map(|i| paint_land(240, 240, i)).collect())
        [i % PLACES.len()]
}

fn round_the_bay() -> &'static Picture {
    static ONE: OnceLock<Picture> = OnceLock::new();
    ONE.get_or_init(|| paint_land(1600, 400, 2))
}

/// Picture `i`, filling a box of `w` by `h`.
fn photo(cx: &Cx, i: usize, w: f32, h: f32) -> El<App> {
    image(land(i))
        .fit(ImageFit::Cover)
        .size(w, h)
        .radius(cx.theme().radii.large)
}

fn places(cx: &Cx, w: f32, h: f32) -> Vec<(String, El<App>)> {
    PLACES
        .iter()
        .enumerate()
        .map(|(i, name)| (name.to_string(), photo(cx, i, w, h)))
        .collect()
}

/// A stage over the name of what is in front.
fn named(cx: &Cx, stage: El<App>, name: &str) -> El<App> {
    let t = cx.theme();
    col()
        .w_full()
        .align(weft::Align::Center)
        .gap(t.spacing.s3)
        .child(stage)
        .child(
            text(name.to_string())
                .weight(t.text.weight.medium)
                .color(t.colors.text_strong),
        )
}

fn ring(s: &App, cx: &Cx) -> El<App> {
    let st = &s.library.gallery3d;
    let w = stage_w(cx, 640.0);
    let mut ring = Ring3d::new(
        "ring",
        "Places",
        places(cx, 140.0, 172.0),
        &st.ring,
        |s: &mut App| &mut s.library.gallery3d.ring,
    )
    .size(w, 260.0)
    .item_size(140.0, 172.0)
    .on_change(|s: &mut App, _, i| say(s, "ring3d", format!("Turned to {}", PLACES[i])))
    .on_open(|s: &mut App, _, i| say(s, "ring3d", format!("Opened {}", PLACES[i])));
    if st.turning {
        ring = ring.idle(2.5);
    }
    let demo = col()
        .w_full()
        .gap(cx.theme().spacing.s3)
        .child(named(
            cx,
            ring.build(cx),
            PLACES[st.ring.index(PLACES.len())],
        ))
        .child(
            Switch::new("ring-turning", "Turns by itself")
                .on(st.turning)
                .on_change(|s: &mut App, _, on| s.library.gallery3d.turning = on)
                .build(cx),
        );
    DocPage::of("ring3d")
        .example(
            Example::new(
                "ring3d-places",
                "A ring of places",
                with_note(
                    cx,
                    demo,
                    note(s, cx, "ring3d", "Drag it, or use the arrow keys."),
                ),
            )
            .description("A flick keeps it going. A press on an item brings it to the front.")
            .code(
                r#"Ring3d::new("ring", "Places", items, &s.ring, |s| &mut s.ring)
    .idle(2.5)
    .on_change(|s, _, i| s.front = i)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

fn cover_flow(s: &App, cx: &Cx) -> El<App> {
    let st = &s.library.gallery3d;
    let stage = CoverFlow::new(
        "flow",
        "Albums",
        places(cx, 168.0, 168.0),
        &st.flow,
        |s: &mut App| &mut s.library.gallery3d.flow,
    )
    .size(stage_w(cx, 640.0), 220.0)
    .item_size(168.0, 168.0)
    .on_change(|s: &mut App, _, i| say(s, "cover-flow", format!("Chose {}", PLACES[i])))
    .build(cx);
    let demo = named(cx, stage, PLACES[st.flow.index(PLACES.len())]);
    DocPage::of("cover-flow")
        .example(
            Example::new(
                "cover-flow-albums",
                "Albums",
                with_note(
                    cx,
                    demo,
                    note(s, cx, "cover-flow", "Drag along, or press a cover."),
                ),
            )
            .description("Home and End go to the first and the last.")
            .code(
                r#"CoverFlow::new("flow", "Albums", covers, &s.flow, |s| &mut s.flow).build(cx)"#,
            ),
        )
        .build(s, cx)
}

fn helix(s: &App, cx: &Cx) -> El<App> {
    let st = &s.library.gallery3d;
    let stage = Helix3d::new(
        "helix",
        "Trips",
        places(cx, 132.0, 96.0),
        &st.helix,
        |s: &mut App| &mut s.library.gallery3d.helix,
    )
    .size(stage_w(cx, 560.0), 340.0)
    .item_size(132.0, 96.0)
    .on_change(|s: &mut App, _, i| say(s, "helix3d", format!("Stepped to {}", PLACES[i])))
    .build(cx);
    let demo = named(cx, stage, PLACES[st.helix.index(PLACES.len())]);
    DocPage::of("helix3d")
        .example(
            Example::new(
                "helix3d-trips",
                "A year of trips",
                with_note(
                    cx,
                    demo,
                    note(s, cx, "helix3d", "Arrow keys climb one step."),
                ),
            )
            .code(r#"Helix3d::new("helix", "Trips", items, &s.helix, |s| &mut s.helix).build(cx)"#),
        )
        .build(s, cx)
}

fn corridor(s: &App, cx: &Cx) -> El<App> {
    let st = &s.library.gallery3d;
    let items: Vec<(String, El<App>)> = (0..14)
        .map(|i| {
            (
                format!("{} {}", PLACES[i % PLACES.len()], i + 1),
                photo(cx, i, 200.0, 150.0),
            )
        })
        .collect();
    let at = st.hall.index(items.len());
    let name = items[at].0.clone();
    let stage = Corridor::new("hall", "The long hall", items, &st.hall, |s: &mut App| {
        &mut s.library.gallery3d.hall
    })
    .size(stage_w(cx, 640.0), 300.0)
    .item_size(200.0, 150.0)
    .on_change(|s: &mut App, _, i| {
        say(s, "corridor", format!("Stopped at picture {}", i + 1));
    })
    .build(cx);
    DocPage::of("corridor")
        .example(
            Example::new(
                "corridor-hall",
                "A hall of pictures",
                with_note(
                    cx,
                    named(cx, stage, &name),
                    note(
                        s,
                        cx,
                        "corridor",
                        "Up goes on, Down goes back; or drag down.",
                    ),
                ),
            )
            .code(r#"Corridor::new("hall", "The long hall", items, &s.hall, |s| &mut s.hall)"#),
        )
        .build(s, cx)
}

fn wall(s: &App, cx: &Cx) -> El<App> {
    let w = stage_w(cx, 640.0);
    let one = |key: &str, shape: WallShape| {
        let picture = |i: usize| image(land(i)).fit(ImageFit::Cover).radius(8.0);
        let wall = Wall3d::new(key, "Pictures from the trips", 15, picture)
            .shape(shape)
            .size(w, 300.0)
            .item_size(116.0, 88.0)
            .build(cx);
        col().w_full().align(weft::Align::Center).child(wall)
    };
    DocPage::of("wall3d")
        .example(
            Example::new("wall3d-curved", "Curved", one("wall", WallShape::Curved))
                .description(
                    "The columns drift past one another and stand still under reduced motion.",
                )
                .code(r#"Wall3d::new("wall", "Pictures", n, picture).build(cx)"#),
        )
        .example(
            Example::new(
                "wall3d-slanted",
                "Slanted",
                one("wall-slant", WallShape::Slanted),
            )
            .code(r#"Wall3d::new("wall", "Pictures", n, picture).shape(WallShape::Slanted)"#),
        )
        .build(s, cx)
}

fn panorama(s: &App, cx: &Cx) -> El<App> {
    let st = &s.library.gallery3d;
    let view = PanoramaView::new(
        "pan",
        "The bay",
        round_the_bay(),
        4.0,
        &st.pan,
        |s: &mut App| &mut s.library.gallery3d.pan,
    )
    .size(stage_w(cx, 640.0), 280.0)
    .build(cx);
    let view = col().w_full().align(weft::Align::Center).child(view);
    DocPage::of("panorama-view")
        .example(
            Example::new("panorama-view-bay", "All the way round", view)
                .description("Drag, or use the arrow keys; Page Up and Down turn a quarter.")
                .code(
                    r#"PanoramaView::new("pan", "The bay", &picture, 4.0, &s.pan, |s| &mut s.pan)"#,
                ),
        )
        .build(s, cx)
}

const FACES: [&str; 6] = [
    "Overview", "Activity", "Members", "Billing", "Alerts", "Archive",
];

fn cube(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let c = &t.colors;
    let st = &s.library.gallery3d;
    let numbers = [
        "128 open",
        "37 today",
        "12 people",
        "$420",
        "2 unread",
        "1,904",
    ];
    let faces = std::array::from_fn(|i| {
        let face = col()
            .w(200.0)
            .h(200.0)
            .center()
            .gap(t.spacing.s2)
            .fill(c.raised)
            .border(1.0, c.line_strong)
            .radius(t.radii.large)
            .child(text(FACES[i]).color(c.text_muted))
            .child(
                text(numbers[i])
                    .font_size(28.0)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong),
            );
        (FACES[i].to_string(), face)
    });
    let cube = Cube3d::new("cube", "Workspace", faces, &st.cube, |s: &mut App| {
        &mut s.library.gallery3d.cube
    })
    .on_change(|s: &mut App, _, i| say(s, "cube3d", format!("Showing {}", FACES[i])))
    .build(cx);
    let picks = wrap_row()
        .gap(t.spacing.s2)
        .children(FACES.iter().enumerate().map(|(i, name)| {
            Button::new(format!("cube-face-{i}"), *name)
                .variant(ButtonVariant::Outline)
                .on_press(move |s: &mut App, _| {
                    s.library.gallery3d.cube.turn_to(i);
                    say(s, "cube3d", format!("Showing {}", FACES[i]));
                })
                .build(cx)
        }));
    let demo = col()
        .w_full()
        .align(weft::Align::Center)
        .gap(t.spacing.s3)
        .child(cube)
        .child(picks);
    DocPage::of("cube3d")
        .example(
            Example::new(
                "cube3d-workspace",
                "Six views of a workspace",
                with_note(
                    cx,
                    demo,
                    note(s, cx, "cube3d", "Drag a face or use the arrow keys."),
                ),
            )
            .code(
                r#"Cube3d::new("cube", "Workspace", faces, &s.cube, |s| &mut s.cube)
    .on_change(|s, _, face| s.view = face)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

fn flip_card(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let c = &t.colors;
    let side = |title: &str, line: &str| {
        col()
            .w(280.0)
            .h(168.0)
            .pad(t.spacing.s5)
            .justify(weft::Justify::SpaceBetween)
            .fill(c.raised)
            .border(1.0, c.line_strong)
            .radius(t.radii.large)
            .child(
                text(title.to_string())
                    .font_size(18.0)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong),
            )
            .child(text(line.to_string()).color(c.text_muted))
    };
    let turned = s.library.gallery3d.card;
    let card = FlipCard::new(
        "pass",
        "Day pass",
        ["Front".into(), "Back".into()],
        side("Day pass", "Valid today, all lines"),
        side("Code 4815", "Show this at the gate"),
    )
    .turned(turned)
    .on_flip(|s: &mut App, _, on| {
        s.library.gallery3d.card = on;
        say(s, "flip-card", if on { "Back up" } else { "Front up" });
    })
    .build(cx);
    let demo = col().w_full().align(weft::Align::Center).child(card);
    DocPage::of("flip-card")
        .example(
            Example::new(
                "flip-card-pass",
                "A pass with its code on the back",
                with_note(
                    cx,
                    demo,
                    note(s, cx, "flip-card", "Press the card to turn it."),
                ),
            )
            .code(
                r#"FlipCard::new("pass", "Day pass", sides, front, back)
    .turned(s.turned)
    .on_flip(|s, _, on| s.turned = on)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

/// The next of a fixed run of numbers that looks like chance, so that the pages and their
/// scripts repeat.
fn chance(n: u64) -> u64 {
    let x = n.wrapping_add(1).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    (x ^ (x >> 29)) >> 17
}

fn coin(s: &App, cx: &Cx) -> El<App> {
    let st = &s.library.gallery3d;
    let coin = Coin3d::new(
        "coin",
        "Toss for who starts",
        st.heads,
        ["Heads".into(), "Tails".into()],
        "In the air",
        &st.coin,
        |s: &mut App| &mut s.library.gallery3d.coin,
    )
    .on_toss(|s: &mut App, _| {
        let g = &mut s.library.gallery3d;
        g.heads = chance(g.coin.count()).is_multiple_of(2);
        g.coin.toss();
    })
    .build(cx);
    let demo = col().w_full().align(weft::Align::Center).child(coin);
    DocPage::of("coin3d")
        .example(
            Example::new("coin3d-toss", "Press to toss", demo)
                .description("The app decides the side; the coin lands on it.")
                .code(
                    r#"Coin3d::new("coin", "Toss", s.heads, sides, "In the air", &s.coin, |s| &mut s.coin)
    .on_toss(|s, _| {
        s.heads = decide();
        s.coin.toss();
    })"#,
                ),
        )
        .build(s, cx)
}

fn dice(s: &App, cx: &Cx) -> El<App> {
    let st = &s.library.gallery3d;
    let dice = Dice3d::new(
        "dice",
        "Roll the dice",
        st.values,
        "Rolling",
        &st.dice,
        |s: &mut App| &mut s.library.gallery3d.dice,
    )
    .on_roll(|s: &mut App, _| {
        let g = &mut s.library.gallery3d;
        let n = g.dice.count() * 3;
        g.values = std::array::from_fn(|i| (chance(n + i as u64) % 6) as u8 + 1);
        g.dice.toss();
    })
    .build(cx);
    let demo = col().w_full().align(weft::Align::Center).child(dice);
    DocPage::of("dice3d")
        .example(
            Example::new("dice3d-three", "Three dice", demo)
                .description("Press to roll. The meshes are turned by the GPU.")
                .code(
                    r#"Dice3d::new("dice", "Roll", s.values, "Rolling", &s.roll, |s| &mut s.roll)
    .on_roll(|s, _| {
        s.values = decide();
        s.roll.toss();
    })"#,
                ),
        )
        .build(s, cx)
}

const MARKS: [&str; 12] = [
    "Northwind",
    "Lumen",
    "Harbor",
    "Quill",
    "Meridian",
    "Copper",
    "Juniper",
    "Atlas",
    "Ember",
    "Tidal",
    "Orchard",
    "Beacon",
];

fn rotator(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let c = &t.colors;
    let glyphs = [
        Builtin::Star,
        Builtin::Check,
        Builtin::Search,
        Builtin::Close,
    ];
    let marks = MARKS
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let mark = row()
                .gap(t.spacing.s2)
                .align(weft::Align::Center)
                .child(El::from(icon(glyphs[i % 3]).size(16.0).color(c.text_muted)))
                .child(
                    text(*name)
                        .font_size(16.0)
                        .weight(t.text.weight.semibold)
                        .color(c.text_body),
                );
            (name.to_string(), mark)
        })
        .collect();
    let rows = LogoRotator::new(
        "marks",
        "Teams that use it",
        marks,
        &s.library.gallery3d.marks,
        |s: &mut App| &mut s.library.gallery3d.marks,
    )
    .cell(136.0, 56.0)
    .build(cx);
    let demo = col().w_full().align(weft::Align::Center).child(rows);
    DocPage::of("logo-rotator")
        .example(
            Example::new("logo-rotator-teams", "Twelve marks, eight places", demo)
                .description("One place changes at a time. It waits while the page is still.")
                .code(r#"LogoRotator::new("marks", "Teams", marks, &s.marks, |s| &mut s.marks)"#),
        )
        .build(s, cx)
}

fn hotspots(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let w = stage_w(cx, 520.0);
    let h = 320.0;
    let line = |words: &str| {
        text(words.to_string())
            .font_size(t.text.sm.size)
            .color(t.colors.text_body)
    };
    let picture = image(land(3)).fit(ImageFit::Cover).size(w, h);
    let view = Hotspots::new("spots", "The canyon walk", picture, w, h)
        .spot(
            "Lookout",
            0.34,
            0.3,
            line("Open from sunrise. Two benches, no shade."),
        )
        .spot("Old bridge", 0.66, 0.62, line("Closed after rain."))
        .spot("Camp", 0.2, 0.84, line("Water and eight pitches."))
        .open(s.library.gallery3d.spot)
        .on_open(|s: &mut App, _, i| s.library.gallery3d.spot = i)
        .build(cx);
    let demo = col().w_full().align(weft::Align::Center).child(view);
    DocPage::of("hotspots")
        .example(
            Example::new("hotspots-walk", "Places on a picture", demo)
                .description("Escape or a press outside closes what a pin opened.")
                .code(
                    r#"Hotspots::new("spots", "The walk", picture, 520.0, 320.0)
    .spot("Lookout", 0.34, 0.3, about_the_lookout)
    .open(s.spot)
    .on_open(|s, _, spot| s.spot = spot)"#,
                ),
        )
        .build(s, cx)
}

fn pull_cord(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let c = &t.colors;
    let on = s.library.gallery3d.lamp;
    let cord = PullCord::new(
        "lamp",
        "Lamp",
        on,
        &s.library.gallery3d.cord,
        |s: &mut App| &mut s.library.gallery3d.cord,
    )
    .on_toggle(|s: &mut App, _, on| {
        s.library.gallery3d.lamp = on;
        say(s, "pull-cord", if on { "Lamp on" } else { "Lamp off" });
    })
    .build(cx);
    let demo = row().w_full().center().gap(t.spacing.s6).child(cord).child(
        text(if on { "On" } else { "Off" })
            .w(48.0)
            .font_size(22.0)
            .weight(t.text.weight.semibold)
            .color(if on { c.accent } else { c.text_muted }),
    );
    DocPage::of("pull-cord")
        .example(
            Example::new(
                "pull-cord-lamp",
                "A lamp",
                with_note(
                    cx,
                    demo,
                    note(s, cx, "pull-cord", "Pull the bead down, or press it."),
                ),
            )
            .code(
                r#"PullCord::new("lamp", "Lamp", s.on, &s.cord, |s| &mut s.cord)
    .on_toggle(|s, _, on| s.on = on)"#,
            ),
        )
        .build(s, cx)
}

fn orbits(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let c = &t.colors;
    let item = |name: &str, glyph: Builtin| {
        (
            name.to_string(),
            El::from(icon(glyph).size(18.0).color(c.text_strong)),
        )
    };
    let middle = col()
        .size(72.0, 72.0)
        .center()
        .radius(36.0)
        .fill(c.accent)
        .child(
            text("Hub")
                .weight(t.text.weight.semibold)
                .color(c.on_accent),
        );
    let view = Orbits::new("orbits", "What connects to the hub", middle)
        .ring(vec![
            item("Search", Builtin::Search),
            item("Favourites", Builtin::Star),
            item("Tasks", Builtin::Check),
        ])
        .ring(vec![
            item("Archive", Builtin::Close),
            item("Reviews", Builtin::Star),
            item("Audit", Builtin::Search),
            item("Approvals", Builtin::Check),
            item("Reports", Builtin::Star),
        ])
        .size(stage_w(cx, 320.0))
        .build(cx);
    let demo = col().w_full().align(weft::Align::Center).child(view);
    DocPage::of("orbits")
        .example(
            Example::new("orbits-hub", "Round a hub", demo)
                .code(r#"Orbits::new("orbits", "Connections", hub).ring(inner).ring(outer)"#),
        )
        .build(s, cx)
}

fn cradle(s: &App, cx: &Cx) -> El<App> {
    let demo = row()
        .w_full()
        .center()
        .gap(cx.theme().spacing.s6)
        .child(Cradle::new("cradle", "Working").build(cx))
        .child(
            Cradle::new("cradle-small", "Syncing")
                .balls(3)
                .size(110.0, 80.0)
                .build(cx),
        );
    DocPage::of("cradle")
        .example(
            Example::new("cradle-busy", "Busy", demo)
                .code(r#"Cradle::new("cradle", "Working").build(cx)"#),
        )
        .build(s, cx)
}

fn bounce(s: &App, cx: &Cx) -> El<App> {
    let demo = row()
        .w_full()
        .center()
        .gap(cx.theme().spacing.s6)
        .child(BounceLoader::new("bounce", "Loading").build(cx))
        .child(
            BounceLoader::new("bounce-five", "Uploading")
                .balls(5)
                .size(160.0, 72.0)
                .build(cx),
        );
    DocPage::of("bounce-loader")
        .example(
            Example::new("bounce-loader-busy", "Busy", demo)
                .code(r#"BounceLoader::new("bounce", "Loading").build(cx)"#),
        )
        .build(s, cx)
}
