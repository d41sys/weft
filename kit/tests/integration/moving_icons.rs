//! The parts of `moving_icons`: what a person sees and can do with them.

use weft::{Cx, El, Runtime, col};
use weft_gfx::Cmd;
use weft_kit::{Illustration, IsoKind, IsoScene, MovingGlyph, MovingIcon, Scene};

#[derive(Default)]
struct Ui {
    hovered: bool,
    replay: u64,
    on: bool,
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    col().child(
        MovingIcon::new("bell", MovingGlyph::Bell)
            .hovered(s.hovered)
            .replay(s.replay)
            .label("Alerts")
            .build(cx),
    )
}

fn lock(s: &Ui, cx: &Cx) -> El<Ui> {
    col().child(
        MovingIcon::new("lock", MovingGlyph::Lock)
            .on(s.on)
            .build(cx),
    )
}

fn app(view: fn(&Ui, &Cx) -> El<Ui>) -> Runtime<Ui> {
    Runtime::new(Ui::default(), view, (300.0, 200.0), 1.0, false)
}

/// How many parts are being drawn along their motion.
fn moving(rt: &mut Runtime<Ui>) -> usize {
    rt.frame()
        .cmds
        .iter()
        .filter(|c| matches!(c, Cmd::PushLayer(l) if l.effect.is_some()))
        .count()
}

/// The lines as they are drawn.
fn lines(rt: &mut Runtime<Ui>) -> String {
    format!("{:?}", rt.frame().cmds)
}

#[test]
fn an_icon_plays_when_hovered_or_replayed_and_comes_to_rest() {
    let mut rt = app(view);
    assert_eq!(moving(&mut rt), 0, "nothing plays at first");
    rt.update(|s, _| s.hovered = true);
    rt.advance(0.2);
    assert_eq!(moving(&mut rt), 3, "the bell, its nub and its clapper");
    rt.advance(2.0);
    assert_eq!(moving(&mut rt), 0);
    rt.update(|s, _| s.replay += 1);
    rt.advance(0.2);
    assert_eq!(moving(&mut rt), 3);
}

#[test]
fn under_reduced_motion_an_icon_holds_still() {
    let mut rt = app(view);
    rt.set_reduced_motion(true);
    rt.frame();
    rt.update(|s, _| {
        s.hovered = true;
        s.replay = 4;
    });
    rt.advance(0.2);
    assert_eq!(moving(&mut rt), 0);
}

#[test]
fn a_padlock_opens_when_it_is_turned_off_and_closes_when_on() {
    let mut rt = app(lock);
    let open = lines(&mut rt);
    rt.update(|s, _| s.on = true);
    rt.advance(2.0);
    let closed = lines(&mut rt);
    assert_ne!(open, closed);
    rt.update(|s, _| s.on = false);
    rt.advance(2.0);
    assert_eq!(lines(&mut rt), open);
}

#[test]
fn a_label_names_the_picture_to_assistive_tools() {
    let mut rt = app(view);
    rt.frame();
    assert!(rt.tree().to_string().contains("Alerts"));
}

#[test]
fn every_icon_and_scene_builds_at_any_size() {
    fn all(_: &Ui, cx: &Cx) -> El<Ui> {
        let mut out = col();
        for (i, &size) in [0.0, f32::NAN, f32::INFINITY, 1e6, 24.0].iter().enumerate() {
            for (n, &g) in MovingGlyph::ALL.iter().enumerate() {
                let icon = MovingIcon::new(i * 1000 + n, g)
                    .size(size)
                    .stroke(size)
                    .on(i % 2 == 0)
                    .looping(true);
                out = out.child(icon.build(cx));
            }
            for (n, &scene) in Scene::ALL.iter().enumerate() {
                let picture = Illustration::new(i * 1000 + 100 + n, scene)
                    .width(size)
                    .idle(true);
                out = out.child(picture.build(cx));
            }
            for (n, &kind) in IsoKind::ALL.iter().enumerate() {
                let picture = IsoScene::new(i * 1000 + 200 + n, kind)
                    .size(size)
                    .float_in(u64::MAX);
                out = out.child(picture.build(cx));
            }
        }
        out
    }
    let mut rt = app(all);
    rt.frame();
    rt.advance(0.5);
    rt.frame();
}
