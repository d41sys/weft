//! The pages of the kit's `dissolves`: ways for an element to come apart and together, and backgrounds that live, drawn by shaders.

use std::collections::HashSet;

use weft::{Align, Builtin, ColorExt, Cx, El, Role, col, el, icon, row, text, wrap_row};
use weft_kit::{
    Button, ButtonVariant, Dissolve, DissolveWay, LetterBackdrop, LetterKind, LiveBackdrop,
    LiveKind, PictureFx, PictureLook, PlasmaBar, PlasmaKind, Slider, SliderModel, Switch,
};

use crate::App;
use crate::doc::{DocPage, Example};

/// The demo models of these pages.
pub struct State {
    gone: HashSet<usize>,
    look: usize,
    live: usize,
    letters: usize,
    playing: bool,
    level: SliderModel,
}

impl Default for State {
    fn default() -> State {
        State {
            gone: HashSet::new(),
            look: 1,
            live: 0,
            letters: 0,
            playing: true,
            level: SliderModel::new(0.62),
        }
    }
}

/// The page of the entry `id`, or `None` for one that is not here.
pub fn page(id: &str, s: &App, cx: &Cx) -> Option<El<App>> {
    Some(match id {
        "dissolve" => dissolve(s, cx),
        "picture-fx" => picture_fx(s, cx),
        "live-backdrop" => live_backdrop(s, cx),
        "letter-backdrop" => letter_backdrop(s, cx),
        "plasma-bar" => plasma_bar(s, cx),
        _ => return None,
    })
}

/// What the page of `id` puts over the window.
pub fn overlays(_id: &str, _s: &App, _cx: &Cx) -> Vec<El<App>> {
    Vec::new()
}

/// A small ticket, something to take apart.
fn ticket(cx: &Cx, name: &str, note: &str) -> El<App> {
    let t = cx.theme();
    let c = &t.colors;
    col()
        .w_full()
        .min_h(116.0)
        .pad(t.spacing.s4)
        .gap(t.spacing.s2)
        .fill(c.raised)
        .border(1.0, c.line)
        .radius(t.radii.large)
        .child(
            row()
                .gap(t.spacing.s2)
                .child(El::from(icon(Builtin::Star).size(16.0).color(c.accent)))
                .child(text(name).weight(600).color(c.text_strong)),
        )
        .child(text(note).font_size(t.text.xs.size).color(c.text_muted))
        .child(
            el().h(8.0)
                .w(96.0)
                .radius(4.0)
                .fill(c.accent.with_alpha(0.55)),
        )
}

/// Tiles of every kind; the one that is picked has the accent around it.
fn wall(
    cx: &Cx,
    id: &'static str,
    picked: usize,
    tiles: Vec<(String, El<App>)>,
    pick: impl Fn(&mut State, usize) + Copy + 'static,
) -> El<App> {
    let t = cx.theme();
    let c = &t.colors;
    wrap_row()
        .w_full()
        .gap(t.spacing.s3)
        .children(tiles.into_iter().enumerate().map(|(i, (name, face))| {
            col()
                .key(format!("{id}-{i}"))
                .role(Role::Radio)
                .label(name.clone())
                .checked(i == picked)
                .focusable()
                .focus_ring(c.focus_ring)
                .cursor(weft::Cursor::Pointer)
                .radius(t.radii.medium)
                .hover_fill(weft_kit::hover_veil(t))
                .animate(weft::motion::Motion::ease(t.motion.fast))
                .w(150.0)
                .gap(t.spacing.s1)
                .on_press(move |s: &mut App| pick(&mut s.library.dissolves, i))
                .child(
                    col()
                        .w_full()
                        .h(84.0)
                        .clip()
                        .radius(t.radii.medium)
                        .border(
                            if i == picked { 2.0 } else { 1.0 },
                            if i == picked { c.accent } else { c.line },
                        )
                        .child(face),
                )
                .child(text(name).font_size(t.text.xs.size).color(c.text_muted))
        }))
}

fn playing(s: &App, cx: &Cx, id: &'static str) -> El<App> {
    Switch::new(id, "Playing")
        .on(s.library.dissolves.playing)
        .on_change(|s: &mut App, _, on| s.library.dissolves.playing = on)
        .build(cx)
}

/// Words in front of a backdrop.
fn front(cx: &Cx, name: String) -> El<App> {
    let t = cx.theme();
    col().w_full().h(280.0).center().child(
        // A plate of the page's colour under the words: some kinds draw lines as strong as
        // letters.
        col()
            .align(Align::Center)
            .gap(t.spacing.s2)
            .pad_xy(t.spacing.s5, t.spacing.s3)
            .radius(t.radii.large)
            .fill(t.colors.page.with_alpha(0.72))
            .child(
                text(name)
                    .font_size(t.text.xl.size * 1.5)
                    .weight(600)
                    .color(t.colors.text_strong),
            )
            .child(text("Behind any content").color(t.colors.text_strong)),
    )
}

fn dissolve(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let st = &s.library.dissolves;
    let cards = DissolveWay::ALL.into_iter().enumerate().map(|(i, way)| {
        let name = format!("{way:?}");
        let shown = !st.gone.contains(&i);
        col()
            .key(format!("dissolve-{i}"))
            .w(206.0)
            .min_h(116.0)
            .role(Role::Button)
            .label(name.clone())
            .focusable()
            .focus_ring(t.colors.focus_ring)
            .cursor(weft::Cursor::Pointer)
            .radius(t.radii.large)
            .on_press(move |s: &mut App| {
                let gone = &mut s.library.dissolves.gone;
                if !gone.remove(&i) {
                    gone.insert(i);
                }
            })
            .child(
                Dissolve::new(
                    format!("card-{i}"),
                    shown,
                    ticket(cx, &name, "Press to send it away"),
                )
                .way(way)
                .from(0.2, 0.5)
                .comes()
                .build(cx),
            )
    });
    DocPage::of("dissolve")
        .example(
            Example::new(
                "dissolve-basic",
                "Every way of going",
                col()
                    .w_full()
                    .gap(t.spacing.s4)
                    .child(
                        wrap_row()
                            .gap(t.spacing.s2)
                            .line_gap(t.spacing.s2)
                            .child(
                                Button::new("dissolve-all", "Send all away")
                                    .on_press(|s: &mut App, _| {
                                        s.library.dissolves.gone =
                                            (0..DissolveWay::ALL.len()).collect();
                                    })
                                    .build(cx),
                            )
                            .child(
                                Button::new("dissolve-back", "Bring back")
                                    .variant(ButtonVariant::Outline)
                                    .on_press(|s: &mut App, _| s.library.dissolves.gone.clear())
                                    .build(cx),
                            ),
                    )
                    .child(wrap_row().w_full().gap(t.spacing.s4).children(cards)),
            )
            .description("A press sends a card away; another in the same place brings it back.")
            .code(
                r#"Dissolve::new("card", s.shown, card(s))
    .way(DissolveWay::Ember)
    .from(0.2, 0.5) // where it was pressed
    .comes()        // and together again the same way
    .build(cx)"#,
            )
            .note("Under reduced motion it fades. The layout closes at once, whatever the way."),
        )
        .build(s, cx)
}

/// A picture with something in it for the looks to work on.
fn scene(cx: &Cx, key: &str, high: f32, playing: bool) -> El<App> {
    let k = high / 240.0;
    el().w_full().h(high).child(
        LiveBackdrop::new(key.to_owned(), LiveKind::Silk)
            .playing(playing)
            .scale(k)
            .seed(4)
            .colors([
                weft::Color::hex(0xf2_7a_4b),
                weft::Color::hex(0x7a_3f_d6),
                weft::Color::hex(0x1c_9c_c4),
            ])
            .build(cx)
            .h_full(),
    )
}

fn picture_fx(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let st = &s.library.dissolves;
    let look = PictureLook::ALL[st.look];
    let tiles = PictureLook::ALL
        .into_iter()
        .map(|look| {
            let face = PictureFx::new(
                format!("face-{look:?}"),
                look,
                scene(cx, &format!("scene-{look:?}"), 84.0, false),
            )
            .playing(false)
            .build(cx);
            (format!("{look:?}"), face)
        })
        .collect();
    DocPage::of("picture-fx")
        .example(
            Example::new(
                "picture-fx-basic",
                "Another look at what it holds",
                col()
                    .w_full()
                    .gap(t.spacing.s4)
                    // The words stand on a plate of their own over the picture, so that they
                    // read whatever the look makes of what is under them.
                    .child(
                        col()
                            .w_full()
                            .radius(t.radii.large)
                            .clip()
                            .child(
                                PictureFx::new(
                                    "picture-fx-demo",
                                    look,
                                    scene(cx, "scene", 240.0, st.playing),
                                )
                                .playing(st.playing)
                                .build(cx)
                                .w_full(),
                            )
                            .child(
                                text("Harbour, 6 am")
                                    .absolute()
                                    .start(t.spacing.s4)
                                    .bottom(t.spacing.s4)
                                    .pad_xy(t.spacing.s3, t.spacing.s1)
                                    .radius(t.radii.medium)
                                    .fill(t.colors.overlay)
                                    .font_size(t.text.lg.size)
                                    .weight(t.text.weight.semibold)
                                    .color(t.colors.text_strong),
                            ),
                    )
                    .child(playing(s, cx, "picture-fx-play"))
                    .child(wall(cx, "picture-fx-look", st.look, tiles, |s, i| {
                        s.look = i
                    })),
            )
            .description("Photos, video or a whole card, seen through a shader.")
            .code(
                r#"PictureFx::new("photo", PictureLook::Halftone, image(&photo))
    .size(6.0)      // px of a dot
    .strength(0.8)
    .build(cx)"#,
            )
            .note("What is inside is still laid out, pressed and read aloud as it was."),
        )
        .build(s, cx)
}

fn live_backdrop(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let st = &s.library.dissolves;
    let kind = LiveKind::ALL[st.live];
    let tiles = LiveKind::ALL
        .into_iter()
        .map(|kind| {
            let face = LiveBackdrop::new(format!("face-{kind:?}"), kind)
                .playing(false)
                .scale(0.3)
                .build(cx)
                .h_full();
            (format!("{kind:?}"), face)
        })
        .collect();
    DocPage::of("live-backdrop")
        .example(
            Example::new(
                "live-backdrop-basic",
                "Behind any content",
                col()
                    .w_full()
                    .gap(t.spacing.s4)
                    .child(
                        LiveBackdrop::new("live-backdrop-demo", kind)
                            .playing(st.playing)
                            .child(front(cx, format!("{kind:?}")))
                            .build(cx)
                            .radius(t.radii.large),
                    )
                    .child(playing(s, cx, "live-backdrop-play"))
                    .child(wall(cx, "live-backdrop-kind", st.live, tiles, |s, i| {
                        s.live = i
                    })),
            )
            .description("In the colours of the theme, or three of your own.")
            .code(
                r#"LiveBackdrop::new("hero", LiveKind::Aurora)
    .strength(0.6) // quieter, for text on top
    .child(hero(s))
    .build(cx)"#,
            )
            .note("The view does not run while it moves; out of sight it is not drawn at all."),
        )
        .build(s, cx)
}

fn letter_backdrop(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let st = &s.library.dissolves;
    let kind = LetterKind::ALL[st.letters];
    let tiles = LetterKind::ALL
        .into_iter()
        .map(|kind| {
            let face = LetterBackdrop::new(format!("face-{kind:?}"), kind)
                .playing(false)
                .scale(0.7)
                .build(cx)
                .h_full();
            (format!("{kind:?}"), face)
        })
        .collect();
    DocPage::of("letter-backdrop")
        .example(
            Example::new(
                "letter-backdrop-basic",
                "Letters for light",
                col()
                    .w_full()
                    .gap(t.spacing.s4)
                    .child(
                        LetterBackdrop::new("letter-backdrop-demo", kind)
                            .playing(st.playing)
                            .strength(0.5)
                            .child(front(cx, format!("{kind:?}")))
                            .build(cx)
                            .radius(t.radii.large),
                    )
                    .child(playing(s, cx, "letter-backdrop-play"))
                    .child(wall(
                        cx,
                        "letter-backdrop-kind",
                        st.letters,
                        tiles,
                        |s, i| s.letters = i,
                    )),
            )
            .description("Light letters for what is faint, heavy ones for what is bright.")
            .code(
                r#"LetterBackdrop::new("hero", LetterKind::Vortex)
    .scale(1.2)
    .child(hero(s))
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

fn plasma_bar(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let st = &s.library.dissolves;
    let bars = PlasmaKind::ALL.into_iter().enumerate().map(|(i, kind)| {
        let name = format!("{kind:?}");
        let mut bar = PlasmaBar::new(format!("plasma-{i}"), name.clone(), kind)
            .seed(i as u32)
            .playing(st.playing)
            .words(name);
        if i == 0 {
            bar = bar.icon(Builtin::Zap).detail("full power");
        }
        bar.build(cx)
    });
    let lines = [
        PlasmaKind::Ember,
        PlasmaKind::Aurora,
        PlasmaKind::Ocean,
        PlasmaKind::Ultraviolet,
    ]
    .into_iter()
    .enumerate()
    .map(|(i, kind)| {
        PlasmaBar::new(format!("plasma-line-{i}"), format!("{kind:?} line"), kind)
            .height(4.0)
            .glow(10.0)
            .sparks(0.0)
            .seed(20 + i as u32)
            .playing(st.playing)
            .build(cx)
    });
    DocPage::of("plasma-bar")
        .example(
            Example::new(
                "plasma-bar-kinds",
                "Eight palettes",
                col()
                    .w_full()
                    .gap(t.spacing.s6)
                    .child(col().w_full().gap(28.0).pad(t.spacing.s4).children(bars))
                    .child(playing(s, cx, "plasma-bar-play")),
            )
            .description("Something at full power: a mode, a call, a thing that is live.")
            .code(
                r#"PlasmaBar::new("mode", "Full power", PlasmaKind::Ember)
    .icon(Builtin::Zap)
    .words("max")
    .detail("full power")
    .build(cx)"#,
            )
            .note("It runs on the renderer's clock, so the view does not run while it moves."),
        )
        .example(
            Example::new(
                "plasma-bar-level",
                "A level",
                col()
                    .w_full()
                    .gap(t.spacing.s5)
                    .pad(t.spacing.s4)
                    .child(
                        PlasmaBar::new("plasma-level", "Charge", PlasmaKind::Acid)
                            .height(14.0)
                            .value(st.level.value() as f32)
                            .seed(9)
                            .playing(st.playing)
                            .build(cx),
                    )
                    .child(
                        Slider::new("plasma-level-set", "Charge")
                            .bind(&st.level, |s: &mut App| &mut s.library.dissolves.level)
                            .build(cx),
                    ),
            )
            .description("The lit part glows; the rest is its trough.")
            .code(
                r#"PlasmaBar::new("charge", "Charge", PlasmaKind::Acid)
    .height(14.0)
    .value(s.charge)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "plasma-bar-line",
                "A line of light",
                col().w_full().gap(28.0).pad(t.spacing.s4).children(lines),
            )
            .code(
                r#"PlasmaBar::new("live", "Live", PlasmaKind::Aurora)
    .height(4.0)
    .sparks(0.0)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}
