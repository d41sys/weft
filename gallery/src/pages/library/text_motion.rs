//! The pages of the kit's `text_motion`: text that comes, changes, is marked and is shaped.

use weft::{Cx, El, Family, col, row, text, wrap_row};
use weft_kit::{
    Button, ButtonVariant, CurveShape, CurvedText, DecorLook, DecorText, FitText, FxClock,
    NearEffect, NearModel, NearText, ReadingText, RotatingWord, RotatingWordLabels,
    RotatingWordModel, Segmented, Slider, SliderModel, SwapWay, TextMark, TextMarkKind, TextReveal,
    TextRevealStyle, TextRevealUnit, TextSwap,
};

use crate::App;
use crate::doc::{DocPage, Example, readout};

/// The demo models of these pages.
pub struct State {
    style: usize,
    unit: usize,
    play: u64,
    way: usize,
    word: usize,
    clock: FxClock,
    mark: usize,
    mark_play: u64,
    near: [NearModel; 4],
    read: SliderModel,
    title: usize,
    rotating: RotatingWordModel,
}

impl Default for State {
    fn default() -> State {
        State {
            style: 1,
            unit: 1,
            play: 0,
            way: 0,
            word: 0,
            clock: FxClock::new(),
            mark: 0,
            mark_play: 0,
            near: [NearModel::new(); 4],
            read: SliderModel::new(0.4),
            title: 0,
            rotating: RotatingWordModel::new(),
        }
    }
}

/// The page of the entry `id`, or `None` for one that is not here.
pub fn page(id: &str, s: &App, cx: &Cx) -> Option<El<App>> {
    Some(match id {
        "text-reveal" => reveal(s, cx),
        "text-swap" => swap(s, cx),
        "text-mark" => mark(s, cx),
        "curved-text" => curved(s, cx),
        "near-text" => near(s, cx),
        "decor-text" => decor(s, cx),
        "fit-text" => fit(s, cx),
        "reading-text" => reading(s, cx),
        "rotating-word" => rotating(s, cx),
        _ => return None,
    })
}

/// What the page of `id` puts over the window.
pub fn overlays(_id: &str, _s: &App, _cx: &Cx) -> Vec<El<App>> {
    Vec::new()
}

/// A demo's display size in px at the theme's text scale.
fn display(cx: &Cx, px: f32) -> f32 {
    px * cx.theme().text.sm.size / 13.0
}

/// A column of demo parts under one another.
fn parts(cx: &Cx) -> El<App> {
    col().w_full().gap(cx.theme().spacing.s4)
}

/// A choice among more names than one row of segments holds.
fn choice(
    cx: &Cx,
    id: &'static str,
    names: impl IntoIterator<Item = String>,
    picked: usize,
    pick: fn(&mut State, usize),
) -> El<App> {
    wrap_row()
        .w_full()
        .gap(cx.theme().spacing.s2)
        .line_gap(cx.theme().spacing.s2)
        .children(names.into_iter().enumerate().map(|(i, name)| {
            Button::new(format!("{id}-{i}"), name)
                .variant(if i == picked {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Outline
                })
                .on_press(move |s: &mut App, _| pick(&mut s.library.text_motion, i))
                .build(cx)
        }))
}

/// A small muted name over a variant.
fn named(cx: &Cx, name: &str, demo: El<App>) -> El<App> {
    let t = cx.theme();
    col()
        .gap(t.spacing.s3)
        .child(
            text(name)
                .font_size(t.text.xs.size)
                .color(t.colors.text_muted),
        )
        .child(demo)
}

const UNITS: [(&str, TextRevealUnit); 3] = [
    ("Letters", TextRevealUnit::Letter),
    ("Words", TextRevealUnit::Word),
    ("Lines", TextRevealUnit::Line),
];

fn reveal(s: &App, cx: &Cx) -> El<App> {
    let st = &s.library.text_motion;
    let styles = TextRevealStyle::ALL.map(|x| format!("{x:?}"));
    let line = "Good tools stay out of the way.\nThe work is what you see.";
    let demo = parts(cx)
        .child(choice(cx, "reveal-style", styles, st.style, |st, i| {
            st.style = i;
            st.play += 1;
        }))
        .child(
            wrap_row()
                .gap(cx.theme().spacing.s3)
                .line_gap(cx.theme().spacing.s2)
                .child(
                    Segmented::new("reveal-unit", "By", UNITS.map(|u| u.0))
                        .selected(Some(st.unit))
                        .on_select(|s: &mut App, _, i| {
                            let st = &mut s.library.text_motion;
                            st.unit = i;
                            st.play += 1;
                        })
                        .build(cx),
                )
                .child(
                    Button::new("reveal-play", "Play again")
                        .variant(ButtonVariant::Outline)
                        .on_press(|s: &mut App, _| s.library.text_motion.play += 1)
                        .build(cx),
                ),
        )
        .child(
            col().w_full().min_h(96.0).child(
                TextReveal::new("reveal-line", line)
                    .style(TextRevealStyle::ALL[st.style])
                    .by(UNITS[st.unit].1)
                    .play(st.play)
                    .font_size(display(cx, 26.0))
                    .build(cx),
            ),
        )
        .child(readout(
            cx,
            "reveal-note",
            format!("Played {} times", st.play),
        ));
    DocPage::of("text-reveal")
        .example(
            Example::new("reveal-basic", "Every way of coming in", demo)
                .description("Pick a style and what it comes in by; another number plays it again.")
                .code(
                    r#"TextReveal::new("headline", "Good tools stay out of the way.")
    .style(TextRevealStyle::Rise)
    .by(TextRevealUnit::Word)
    .play(s.plays)
    .build(cx)"#,
                )
                .note("The last piece starts within a quarter of a second, however long the text.")
                .note("Under reduced motion the pieces only fade."),
        )
        .build(s, cx)
}

const PHRASES: [&str; 3] = ["Saving draft", "Draft saved", "Sent to review"];
const PRICES: [&str; 3] = ["FLIGHT 204", "GATE 17 B", "BOARDING"];

fn swap(s: &App, cx: &Cx) -> El<App> {
    let st = &s.library.text_motion;
    let way = SwapWay::ALL[st.way];
    let value = if matches!(way, SwapWay::Flap | SwapWay::Slots) {
        PRICES[st.word]
    } else {
        PHRASES[st.word]
    };
    let demo = parts(cx)
        .child(choice(
            cx,
            "swap-way",
            SwapWay::ALL.map(|w| format!("{w:?}")),
            st.way,
            |st, i| st.way = i,
        ))
        .child(
            row().w_full().min_h(56.0).align(weft::Align::Center).child(
                TextSwap::new("swap-value", value)
                    .way(way)
                    .bind(&st.clock, |s: &mut App| &mut s.library.text_motion.clock)
                    .font_size(display(cx, 28.0))
                    .build(cx),
            ),
        )
        .child(
            row().child(
                Button::new("swap-next", "Next value")
                    .on_press(|s: &mut App, _| {
                        let st = &mut s.library.text_motion;
                        st.word = (st.word + 1) % PHRASES.len();
                        st.clock.start();
                    })
                    .build(cx),
            ),
        );
    DocPage::of("text-swap")
        .example(
            Example::new("swap-basic", "One text for another", demo)
                .description("The slot eases to the new width while the letters change.")
                .code(
                    r#"TextSwap::new("status", s.status.clone())
    .way(SwapWay::Scramble)
    .bind(&s.clock, |s| &mut s.clock) // start it when the value changes
    .build(cx)"#,
                )
                .note("A screen reader is given the new value, never the letters on the way.")
                .note("A counter or a price is better with RollingText."),
        )
        .build(s, cx)
}

fn mark(s: &App, cx: &Cx) -> El<App> {
    let st = &s.library.text_motion;
    let kind = TextMarkKind::ALL[st.mark];
    let names = TextMarkKind::ALL.map(|k| format!("{k:?}"));
    let pick = choice(cx, "mark-kind", names, st.mark, |st, i| {
        st.mark = i;
        st.mark_play += 1;
    });
    let demo = parts(cx)
        .child(pick)
        .child(
            col().w_full().pad_xy(0.0, 8.0).child(
                TextMark::new("mark-one", "read twice")
                    .kind(kind)
                    .hand(7)
                    .play(st.mark_play)
                    .around("A plan worth keeping is", "before anyone builds it.")
                    .font_size(display(cx, 26.0))
                    .build(cx),
            ),
        )
        .child(
            row().child(
                Button::new("mark-draw", "Draw it again")
                    .variant(ButtonVariant::Outline)
                    .on_press(|s: &mut App, _| s.library.text_motion.mark_play += 1)
                    .build(cx),
            ),
        )
        .child(readout(cx, "mark-note", format!("Drawn: {kind:?}")));
    let mut kinds = wrap_row()
        .w_full()
        .gap(36.0)
        .line_gap(24.0)
        .pad_xy(12.0, 0.0);
    for (i, k) in TextMarkKind::ALL.into_iter().enumerate() {
        kinds = kinds.child(
            TextMark::new(format!("mark-clean-{i}"), format!("{k:?}"))
                .kind(k)
                .font_size(display(cx, 22.0))
                .build(cx),
        );
    }
    let long = col().w_full().max_w(360.0).child(
        TextMark::new(
            "mark-wrap",
            "a phrase long enough to run over onto the next line",
        )
        .kind(TextMarkKind::Highlight)
        .hand(3)
        .around("Here is", "and the sentence goes on.")
        .font_size(display(cx, 18.0))
        .build(cx),
    );
    DocPage::of("text-mark")
        .example(
            Example::new("mark-basic", "By hand, in a sentence", demo)
                .description("The mark draws itself in when asked again.")
                .code(
                    r#"TextMark::new("m", "read twice")
    .kind(TextMarkKind::Circle)
    .hand(7)            // drawn by hand; another seed, another hand
    .around("A plan worth keeping is", "before anyone builds it.")
    .build(cx)"#,
                ),
        )
        .example(Example::new("mark-clean", "Clean lines", kinds))
        .example(
            Example::new("mark-wrapped", "A phrase that wraps", long)
                .note("Line marks follow the phrase; loops, frames and brackets keep it whole."),
        )
        .build(s, cx)
}

fn curved(s: &App, cx: &Cx) -> El<App> {
    let c = &cx.theme().colors;
    let demo = wrap_row()
        .w_full()
        .gap(40.0)
        .line_gap(24.0)
        .align(weft::Align::Center)
        .child(
            CurvedText::new(
                "curved-circle",
                "MADE BY HAND · BUILT TO LAST · SINCE SPRING · ",
                CurveShape::Circle { radius: 64.0 },
            )
            .spacing(1.5)
            .font_size(13.0)
            .turning(18.0)
            .build(cx),
        )
        .child(
            CurvedText::new(
                "curved-arch",
                "Summer reading list",
                CurveShape::Arch { radius: 130.0 },
            )
            .font_size(22.0)
            .build(cx),
        )
        .child(
            CurvedText::new(
                "curved-smile",
                "thank you for coming",
                CurveShape::Smile { radius: 130.0 },
            )
            .font_size(20.0)
            .color(c.accent)
            .build(cx),
        )
        .child(
            CurvedText::new(
                "curved-wave",
                "the tide comes in and goes out again",
                CurveShape::Wave {
                    amplitude: 10.0,
                    length: 180.0,
                },
            )
            .font_size(18.0)
            .build(cx),
        );
    DocPage::of("curved-text")
        .example(
            Example::new("curved-basic", "Circle, arch, smile and wave", demo)
                .description("The first one turns on the renderer's clock.")
                .code(
                    r#"CurvedText::new("seal", "MADE BY HAND · ", CurveShape::Circle { radius: 64.0 })
    .turning(18.0)
    .build(cx)"#,
                )
                .note("Under reduced motion the circle holds still."),
        )
        .build(s, cx)
}

fn near(s: &App, cx: &Cx) -> El<App> {
    let st = &s.library.text_motion;
    let gets: [fn(&mut App) -> &mut NearModel; 4] = [
        |s| &mut s.library.text_motion.near[0],
        |s| &mut s.library.text_motion.near[1],
        |s| &mut s.library.text_motion.near[2],
        |s| &mut s.library.text_motion.near[3],
    ];
    let mut demo = parts(cx);
    for (i, effect) in NearEffect::ALL.into_iter().enumerate() {
        demo = demo.child(named(
            cx,
            &format!("{effect:?}"),
            NearText::new(format!("near-{i}"), "Move the pointer along me")
                .effect(effect)
                .font_size(display(cx, 28.0))
                .bind(&st.near[i], gets[i])
                .build(cx),
        ));
    }
    DocPage::of("near-text")
        .example(
            Example::new("near-basic", "Letters that notice", demo)
                .code(
                    r#"NearText::new("title", "Move the pointer along me")
    .effect(NearEffect::Grow)
    .bind(&s.near, |s| &mut s.near)
    .build(cx)"#,
                )
                .note(
                    "The view runs only when the pointer crosses into another third of a letter.",
                ),
        )
        .build(s, cx)
}

fn decor(s: &App, cx: &Cx) -> El<App> {
    let c = &cx.theme().colors;
    let mut demo = wrap_row().w_full().gap(32.0).line_gap(28.0);
    for (i, look) in DecorLook::ALL.into_iter().enumerate() {
        let mut part = DecorText::new(format!("decor-{i}"), "Harvest")
            .look(look)
            .font_size(48.0)
            .weight(800);
        if look == DecorLook::Neon {
            part = part.accent(c.danger);
        }
        let body = if look == DecorLook::Neon {
            let dark = std::rc::Rc::new(cx.theme_for(weft::Scheme::Dark));
            cx.themed(&dark, |cx| {
                col()
                    .pad_xy(16.0, 4.0)
                    .radius(cx.theme().radii.large)
                    .fill(cx.theme().colors.page)
                    .child(part.build(cx))
            })
        } else if look == DecorLook::Letterpress {
            col()
                .pad_xy(16.0, 6.0)
                .radius(cx.theme().radii.large)
                .fill(c.sunken)
                .child(part.on(c.sunken).build(cx))
        } else {
            part.on(c.raised).build(cx)
        };
        demo = demo.child(named(cx, &format!("{look:?}"), body));
    }
    DocPage::of("decor-text")
        .example(Example::new("decor-basic", "Six treatments", demo).code(
            r#"DecorText::new("title", "Harvest")
    .look(DecorLook::Extruded)
    .font_size(48.0)
    .build(cx)"#,
        ))
        .build(s, cx)
}

const TITLES: [&str; 3] = [
    "Open late",
    "A slow guide to the northern lakes",
    "Everything we learned from a year of building small things in the open",
];

fn fit(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let st = &s.library.text_motion;
    let width = crate::doc::stage_w(cx, 420.0);
    let title = TITLES[st.title];
    let part = |key: &str, lines| {
        FitText::new(key.to_string(), title, width - 32.0)
            .lines(lines)
            .height(120.0)
            .range(14.0, 72.0)
    };
    let framed = |body: El<App>| {
        col()
            .w(width)
            .h(152.0)
            .pad(16.0)
            .justify(weft::Justify::Center)
            .radius(t.radii.large)
            .border(1.0, t.colors.line)
            .child(body)
    };
    let one = part("fit-one", 1);
    let size = one.size(cx);
    let demo = parts(cx)
        .child(
            Segmented::new("fit-title", "Title", ["Short", "Longer", "Very long"])
                .selected(Some(st.title))
                .on_select(|s: &mut App, _, i| s.library.text_motion.title = i)
                .build(cx),
        )
        .child(named(cx, "One line", framed(one.build(cx))))
        .child(named(
            cx,
            "Up to three lines",
            framed(part("fit-three", 3).build(cx)),
        ))
        .child(readout(cx, "fit-note", format!("One line: {size:.0} px")));
    DocPage::of("fit-text")
        .example(
            Example::new("fit-basic", "As large as the box allows", demo).code(
                r#"FitText::new("title", s.title.clone(), 388.0)
    .lines(3)
    .height(120.0)
    .range(14.0, 72.0)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

const PASSAGE: &str = "The first morning on the water was still. We let the boat drift and \
    listened to the reeds.\nBy noon the wind had found us, and there was nothing to do but \
    follow it across the lake.";

fn reading(s: &App, cx: &Cx) -> El<App> {
    let st = &s.library.text_motion;
    let demo = parts(cx)
        .child(
            Slider::new("reading-progress", "Progress")
                .range(0.0, 1.0)
                .step(0.05)
                .bind(&st.read, |s: &mut App| &mut s.library.text_motion.read)
                .build(cx),
        )
        .child(
            ReadingText::new("reading", PASSAGE, st.read.value() as f32)
                .mark_current()
                .family(Family::Serif)
                .font_size(display(cx, 22.0))
                .weight(500)
                .build(cx),
        )
        .child(readout(
            cx,
            "reading-note",
            format!("{:.0} % read", st.read.value() * 100.0),
        ));
    DocPage::of("reading-text")
        .example(
            Example::new("reading-basic", "Words light as they are reached", demo)
                .description("Drive it from a scroll or from where a recording is.")
                .code(
                    r#"ReadingText::new("t", passage, s.progress)
    .mark_current()
    .build(cx)"#,
                ),
        )
        .build(s, cx)
}

fn rotating(s: &App, cx: &Cx) -> El<App> {
    let st = &s.library.text_motion;
    let labels = RotatingWordLabels {
        pause: "Pause the words".into(),
        resume: "Play the words".into(),
    };
    let demo = parts(cx)
        .child(
            RotatingWord::new("rotating", ["fast", "calm", "small"], labels)
                .before("Software should be")
                .after("to use.")
                .font_size(display(cx, 28.0))
                .bind(&st.rotating, |s: &mut App| {
                    &mut s.library.text_motion.rotating
                })
                .build(cx),
        )
        .child(readout(
            cx,
            "rotating-note",
            if st.rotating.is_stopped() {
                "Stopped"
            } else {
                "Turning"
            },
        ));
    DocPage::of("rotating-word")
        .example(
            Example::new("rotating-basic", "A word that takes turns", demo)
                .description("The word rolls over every two seconds; a press stops it.")
                .code(
                    r#"RotatingWord::new("w", ["fast", "calm", "small"], labels)
    .before("Software should be")
    .after("to use.")
    .bind(&s.word, |s| &mut s.word)
    .build(cx)"#,
                )
                .note("A screen reader reads one sentence with all the words."),
        )
        .build(s, cx)
}
