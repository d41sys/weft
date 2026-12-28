//! The parts of `text_motion`: what a person sees and can do with them.

use weft::{Cx, El, KeyEvent, Runtime, col};
use weft_kit::{
    CurveShape, CurvedText, DecorLook, DecorText, FitText, FxClock, NearEffect, NearModel,
    NearText, ReadingText, RotatingWord, RotatingWordLabels, RotatingWordModel, SwapWay, TextMark,
    TextMarkKind, TextReveal, TextRevealStyle, TextRevealUnit, TextSwap,
};

#[derive(Default)]
struct Ui {
    play: u64,
    way: usize,
    value: &'static str,
    clock: FxClock,
    near: NearModel,
    word: RotatingWordModel,
}

fn app(view: fn(&Ui, &Cx) -> El<Ui>) -> Runtime<Ui> {
    let ui = Ui {
        value: "ab",
        ..Ui::default()
    };
    let mut rt = Runtime::new(ui, view, (600.0, 600.0), 1.0, false);
    rt.frame();
    rt
}

/// How many nodes of the tree assistive tools are given are named `name`, and how many are
/// named at all with one letter.
fn named(rt: &mut Runtime<Ui>, name: &str) -> (usize, usize) {
    rt.a11y_tree_update();
    let update = rt.a11y_tree_update();
    let names: Vec<String> = update
        .nodes
        .iter()
        .filter(|(_, n)| !n.is_hidden())
        .filter_map(|(_, n)| n.label().or_else(|| n.value()).map(str::to_owned))
        .collect();
    (
        names.iter().filter(|n| *n == name).count(),
        names.iter().filter(|n| n.chars().count() == 1).count(),
    )
}

fn reveals(s: &Ui, cx: &Cx) -> El<Ui> {
    let mut out = col();
    for (i, style) in TextRevealStyle::ALL.into_iter().enumerate() {
        out = out.child(
            TextReveal::new(format!("r{i}"), format!("Line {i}\nof text"))
                .style(style)
                .by(TextRevealUnit::Letter)
                .play(s.play)
                .build(cx),
        );
    }
    out
}

#[test]
fn a_reveal_plays_when_asked_and_is_read_as_one_text() {
    let mut rt = app(reveals);
    assert!(!rt.is_animating(), "nothing plays in the first frame");
    assert_eq!(named(&mut rt, "Line 0\nof text"), (1, 0));
    rt.update(|s, _| s.play += 1);
    rt.frame();
    assert!(rt.is_animating());
    for _ in 0..200 {
        rt.advance(0.02);
        rt.frame();
    }
    assert!(!rt.is_animating(), "and comes to rest");
}

fn swaps(s: &Ui, cx: &Cx) -> El<Ui> {
    col().align(weft::Align::Start).child(
        TextSwap::new("swap", s.value)
            .way(SwapWay::ALL[s.way])
            .bind(&s.clock, |s: &mut Ui| &mut s.clock)
            .build(cx),
    )
}

#[test]
fn every_way_of_swapping_ends_on_the_new_value_and_its_width() {
    for way in 0..SwapWay::ALL.len() {
        let mut rt = app(swaps);
        rt.update(|s, _| s.way = way);
        rt.frame();
        let short = rt.rect_of("swap").unwrap().w;
        rt.update(|s, _| {
            s.value = "a much longer value";
            s.clock.start();
        });
        rt.frame();
        for _ in 0..200 {
            rt.advance(0.02);
            rt.frame();
        }
        let long = rt.rect_of("swap").unwrap().w;
        assert!(long > short * 3.0, "{way}: {short} {long}");
        assert_eq!(named(&mut rt, "a much longer value").0, 1, "way {way}");
        assert_eq!(named(&mut rt, "ab").0, 0, "way {way}: the old one is gone");
        if SwapWay::ALL[way] == SwapWay::Scramble {
            assert!(rt.state().clock.is_done(), "the scramble stops its clock");
        }
    }
}

fn marks(_: &Ui, cx: &Cx) -> El<Ui> {
    let mut out = col().w(240.0);
    for (i, kind) in TextMarkKind::ALL.into_iter().enumerate() {
        out = out.child(
            TextMark::new(format!("m{i}"), "a phrase that is long enough to wrap")
                .kind(kind)
                .around(format!("Mark {i}:"), "done.")
                .build(cx),
        );
    }
    col()
        .align(weft::Align::Start)
        .child(out.child(TextMark::new("empty", "").build(cx)))
}

#[test]
fn a_marked_sentence_is_read_whole_and_line_marks_follow_a_wrap() {
    let mut rt = app(marks);
    assert_eq!(
        named(
            &mut rt,
            "Mark 0: a phrase that is long enough to wrap done."
        )
        .0,
        1
    );
    let underline = rt.rect_of("m0").unwrap().h;
    let line = rt.rect_of("empty").map_or(0.0, |r| r.h);
    assert!(
        underline > 40.0 && underline > line,
        "more than one line: {underline} {line} {:?}",
        rt.rect_of("m0")
    );
}

fn shapes(_: &Ui, cx: &Cx) -> El<Ui> {
    let nan = f32::NAN;
    let mut out = col()
        .align(weft::Align::Start)
        .child(CurvedText::new("circle", "round", CurveShape::Circle { radius: 50.0 }).build(cx))
        .child(CurvedText::new("bad", "", CurveShape::Arch { radius: nan }).build(cx))
        .child(FitText::new("short", "Hello", 300.0).build(cx))
        .child(FitText::new("long", "Hello there, this is a much longer heading", 300.0).build(cx))
        .child(FitText::new("none", "", nan).range(nan, nan).build(cx))
        .child(ReadingText::new("read", "one two three", nan).build(cx));
    for (i, look) in DecorLook::ALL.into_iter().enumerate() {
        out = out.child(
            DecorText::new(format!("d{i}"), if i == 0 { "Deco" } else { "" })
                .look(look)
                .font_size(nan)
                .build(cx),
        );
    }
    out
}

#[test]
fn shaped_and_fitted_text_keeps_to_its_box_and_takes_any_input() {
    let mut rt = app(shapes);
    let circle = rt.rect_of("circle").unwrap();
    assert!(circle.w > 100.0 && (circle.w - circle.h).abs() < 1.0);
    let short = rt.rect_of("short").unwrap();
    let long = rt.rect_of("long").unwrap();
    assert!(
        long.w <= 300.0 && short.h > long.h * 2.0,
        "{short:?} {long:?}"
    );
    for name in ["round", "Deco", "one two three"] {
        assert_eq!(named(&mut rt, name).0, 1, "{name}");
    }
}

fn nears(s: &Ui, cx: &Cx) -> El<Ui> {
    let mut out = col().align(weft::Align::Start).pad(40.0);
    for (i, effect) in NearEffect::ALL.into_iter().enumerate() {
        out = out.child(
            NearText::new(format!("n{i}"), "near me")
                .effect(effect)
                .bind(&s.near, |s: &mut Ui| &mut s.near)
                .build(cx),
        );
    }
    out
}

#[test]
fn letters_follow_the_pointer_and_let_go_when_it_leaves() {
    let mut rt = app(nears);
    let letter = rt.rect_of("n0:l:2").unwrap();
    rt.pointer_move(letter.x + 1.0, letter.y + letter.h / 2.0);
    rt.frame();
    let at = rt.state().near.at().expect("over the third letter");
    assert!((2.0..3.0).contains(&at), "{at}");
    rt.pointer_move(590.0, 590.0);
    rt.frame();
    assert_eq!(rt.state().near.at(), None);
    assert_eq!(named(&mut rt, "near me").0, 4);
}

fn turns(s: &Ui, cx: &Cx) -> El<Ui> {
    let labels = RotatingWordLabels {
        pause: "Pause".into(),
        resume: "Play".into(),
    };
    col().child(
        RotatingWord::new("turn", ["fast", "calm", "small"], labels)
            .before("Made to be")
            .every(1.0)
            .bind(&s.word, |s: &mut Ui| &mut s.word)
            .build(cx),
    )
}

#[test]
fn a_rotating_word_takes_turns_under_the_pointer_too_until_it_is_stopped() {
    let mut rt = app(turns);
    let step = |rt: &mut Runtime<Ui>| {
        for _ in 0..11 {
            rt.advance(0.1);
            rt.frame();
        }
    };
    step(&mut rt);
    assert_eq!(rt.state().word.index(), 1);
    assert_eq!(named(&mut rt, "Made to be fast, calm, and small").0, 1);

    let word = rt.rect_of("turn:word").unwrap();
    rt.pointer_move(word.x + 2.0, word.y + word.h / 2.0);
    step(&mut rt);
    assert_eq!(rt.state().word.index(), 2, "the pointer does not hold it");
    rt.pointer_move(590.0, 590.0);

    rt.focus("turn:word");
    rt.key_down(&KeyEvent::new("Enter"));
    assert!(rt.state().word.is_stopped());
    step(&mut rt);
    assert_eq!(rt.state().word.index(), 2, "stopped");
    rt.key_down(&KeyEvent::new("Space"));
    step(&mut rt);
    assert_eq!(rt.state().word.index(), 0);
}
