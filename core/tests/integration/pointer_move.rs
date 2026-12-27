//! `on_pointer_move_with`: the element hears where the pointer is in its own box, and in the
//! window through `Act::pointer`, with the size of its box through `Act::box_size`.

use weft_core::{Cx, El, Point, Runtime, Size, col, el};

#[derive(Default)]
struct Track {
    seen: Vec<Point>,
    window: Vec<Option<Point>>,
    boxes: Vec<Option<Size>>,
    outer: u32,
    pressed: Option<(Option<Point>, Option<Size>)>,
}

fn view(_: &Track, _: &Cx) -> El<Track> {
    col()
        .size(300.0, 200.0)
        .pad(40.0)
        .on_pointer_move_with(|s: &mut Track, _, _| s.outer += 1)
        .child(
            el().key("pad")
                .size(100.0, 50.0)
                .on_pointer_move_with(|s: &mut Track, a, at| {
                    s.seen.push(at);
                    s.window.push(a.pointer());
                    s.boxes.push(a.box_size());
                })
                .on_press_with(|s: &mut Track, a| s.pressed = Some((a.pointer(), a.box_size()))),
        )
}

#[test]
fn the_point_is_in_the_elements_own_box_and_only_while_over_it() {
    let mut rt = Runtime::new(Track::default(), view, (300.0, 200.0), 1.0, false);
    rt.frame();
    let r = rt.rect_of("pad").expect("pad laid out");
    rt.pointer_move(r.x + 10.0, r.y + 5.0);
    rt.pointer_move(r.x + 30.0, r.y + 20.0);
    assert_eq!(
        rt.state().seen,
        vec![Point::new(10.0, 5.0), Point::new(30.0, 20.0)]
    );
    assert_eq!(
        rt.state().window,
        vec![
            Some(Point::new(r.x + 10.0, r.y + 5.0)),
            Some(Point::new(r.x + 30.0, r.y + 20.0))
        ]
    );
    assert_eq!(rt.state().boxes, vec![Some(Size::new(100.0, 50.0)); 2]);
    // Off the pad but still on the column: the column hears it, the pad does not.
    rt.pointer_move(r.x + r.w + 20.0, r.y);
    assert_eq!(rt.state().seen.len(), 2);
    assert_eq!(rt.state().outer, 3);
    // Neither is told in a handler that is not a pointer move.
    assert!(rt.press_key("pad"));
    assert_eq!(rt.state().pressed, Some((None, None)));
}

#[derive(Default)]
struct Zone {
    zone: Option<u8>,
}

/// Hears which tenth of the box the pointer is in, and keeps the view while that is the same.
fn zoned(_: &Zone, _: &Cx) -> El<Zone> {
    el().size(300.0, 200.0)
        .on_pointer_move_with(|s: &mut Zone, a, at| {
            let zone = Some((at.x / 30.0) as u8);
            if s.zone == zone {
                a.view_unchanged();
            } else {
                s.zone = zone;
            }
        })
}

#[test]
fn a_move_that_keeps_the_view_does_not_run_it_again() {
    let mut rt = Runtime::new(Zone::default(), zoned, (300.0, 200.0), 1.0, false);
    rt.frame();
    rt.pointer_move(10.0, 10.0);
    rt.frame();
    let runs = rt.stats().views_run;
    // Within the same zone: the handler runs, the view does not.
    rt.pointer_move(14.0, 40.0);
    rt.pointer_move(20.0, 90.0);
    rt.frame();
    assert_eq!(rt.stats().views_run, runs);
    // Into the next zone: the view runs again.
    rt.pointer_move(45.0, 90.0);
    rt.frame();
    assert_eq!(rt.state().zone, Some(1));
    assert!(rt.stats().views_run > runs);
}

#[derive(Default)]
struct Shift {
    /// Room above the pad, which a press elsewhere grows.
    room: f32,
    /// What the pad's handler is made with: what it reads at a point.
    reading: u32,
    /// What the view shows besides: a change of it reads nothing new.
    other: u32,
    keys: u32,
    seen: Vec<Point>,
    read: Vec<u32>,
}

fn shifted(s: &Shift, _: &Cx) -> El<Shift> {
    col()
        .size(300.0, 300.0)
        .child(
            el().key("grow")
                .size(300.0, s.room)
                .on_press(|s: &mut Shift| s.room += 40.0),
        )
        .child(
            el().key("pad")
                .size(300.0, 100.0)
                .label(format!("{}", s.other))
                .focusable()
                .on_key_with(|s: &mut Shift, _, _| {
                    s.keys += 1;
                    true
                })
                .pointer_reads(u64::from(s.reading))
                .on_pointer_move_with({
                    let reading = s.reading;
                    move |s: &mut Shift, _, at| {
                        s.seen.push(at);
                        s.read.push(reading);
                    }
                }),
        )
}

#[test]
fn a_box_that_moves_under_a_pointer_at_rest_hears_where_it_is_now() {
    let mut rt = Runtime::new(
        Shift {
            room: 20.0,
            ..Shift::default()
        },
        shifted,
        (300.0, 300.0),
        1.0,
        false,
    );
    rt.frame();
    rt.pointer_move(50.0, 90.0);
    rt.frame();
    assert_eq!(rt.state().seen, vec![Point::new(50.0, 70.0)]);
    // The pad moves down 40 px while the pointer rests: it is told the new point, once.
    assert!(rt.press_key("grow"));
    rt.frame();
    rt.frame();
    assert_eq!(
        rt.state().seen,
        vec![Point::new(50.0, 70.0), Point::new(50.0, 30.0)]
    );
}

#[test]
fn a_view_that_changes_what_a_box_reads_tells_it_again_and_no_other_does() {
    let mut rt = Runtime::new(Shift::default(), shifted, (300.0, 300.0), 1.0, false);
    rt.frame();
    rt.pointer_move(50.0, 50.0);
    rt.frame();
    assert_eq!(rt.state().read, vec![0]);
    // A view that changes nothing it reads does not tell it again.
    let views = rt.stats().views_run;
    rt.update(|s, _| s.other += 1);
    rt.frame();
    assert_eq!(rt.state().read, vec![0]);
    assert_eq!(rt.stats().views_run, views + 1);
    // Other data under a pointer at rest: it is told again, with what it reads now.
    rt.update(|s, _| s.reading = 1);
    rt.frame();
    rt.frame();
    assert_eq!(rt.state().read, vec![0, 1]);
}

#[test]
fn keys_the_box_takes_win_over_a_pointer_at_rest() {
    let mut rt = Runtime::new(Shift::default(), shifted, (300.0, 300.0), 1.0, false);
    rt.frame();
    rt.pointer_move(50.0, 50.0);
    rt.frame();
    assert!(rt.focus("pad"));
    rt.key_down(&weft_core::KeyEvent::new("ArrowRight"));
    rt.frame();
    assert_eq!(rt.state().keys, 1);
    // What it reads changes, and the box moves: the keys said last, so it is not told.
    rt.update(|s, _| s.reading = 1);
    rt.frame();
    assert!(rt.press_key("grow"));
    rt.frame();
    assert_eq!(rt.state().read, vec![0]);
    // Until the pointer moves.
    rt.pointer_move(51.0, 90.0);
    rt.frame();
    assert_eq!(rt.state().read, vec![0, 1]);
}

#[test]
fn a_duplicate_move_at_the_same_point_does_not_undo_the_keys() {
    let mut rt = Runtime::new(Shift::default(), shifted, (300.0, 300.0), 1.0, false);
    rt.frame();
    rt.pointer_move(50.0, 50.0);
    rt.frame();
    assert!(rt.focus("pad"));
    rt.key_down(&weft_core::KeyEvent::new("ArrowRight"));
    rt.frame();
    rt.update(|s, _| s.reading = 1);
    rt.frame();
    assert_eq!(rt.state().read, vec![0]);
    // The platform sends the same point again: the keys still win.
    rt.pointer_move(50.0, 50.0);
    rt.frame();
    assert_eq!(rt.state().read, vec![0]);
    // A real move tells it.
    rt.pointer_move(51.0, 50.0);
    rt.frame();
    assert_eq!(rt.state().read, vec![0, 1]);
}
