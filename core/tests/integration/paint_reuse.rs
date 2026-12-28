//! Unchanged paint reuse (#84): static subtrees and scrolled virtual list rows reuse cached
//! display commands while invalidating accurately on state, hover, focus, theme, and selection
//! changes.

use weft_core::{
    Color, Cx, El, Runtime, Scheme, Shadow, TextAlign, Theme, col, el, list, memo, row, text,
};
use weft_gfx::{Cmd, Paint};

struct Panel {
    tick: u32,
    header_version: u64,
}

fn panel_view(s: &Panel, _cx: &Cx) -> El<Panel> {
    col()
        .pad(8.0)
        .gap(8.0)
        .child(memo("header", s.header_version, || {
            row()
                .fill(Color::rgba8(240, 240, 244, 255))
                .pad(10.0)
                .radius(6.0)
                .child(text("Static Header"))
        }))
        .child(
            col()
                .key("sidebar")
                .fill(Color::rgba8(230, 232, 238, 255))
                .pad(10.0)
                .child(text("Navigation Item A"))
                .child(text("Navigation Item B")),
        )
        .child(
            el().key("counter")
                .fill(Color::rgba8(20, 100, 220, 255))
                .hover_fill(Color::rgba8(40, 120, 240, 255))
                .pad(8.0)
                .focusable()
                .child(text(format!("Count: {}", s.tick))),
        )
}

#[test]
fn unchanged_subtrees_reuse_cached_paint_and_match_fresh_render() {
    let mut rt = Runtime::new(
        Panel {
            tick: 0,
            header_version: 1,
        },
        panel_view,
        (600.0, 400.0),
        2.0,
        false,
    );
    let _ = rt.frame();
    let before = rt.stats().paint_reused;

    // Mutating only the counter rebuilds the display list while reusing static siblings.
    rt.update(|s, _| s.tick = 1);
    let cached = rt.frame().clone();
    let after = rt.stats().paint_reused;
    assert!(
        after > before,
        "expected unchanged subtrees to reuse cached paint (before={before}, after={after})"
    );

    // A fresh runtime at the same state must produce an identical DisplayList.
    let mut fresh = Runtime::new(
        Panel {
            tick: 1,
            header_version: 1,
        },
        panel_view,
        (600.0, 400.0),
        2.0,
        false,
    );
    assert_eq!(cached, *fresh.frame());

    // Hovering the counter updates its fill (no stale cache).
    let rect = rt.rect_of("counter").expect("counter rect");
    rt.pointer_move(rect.x + 4.0, rect.y + 4.0);
    let hovered = rt.frame().clone();
    assert_ne!(hovered, cached, "hover fill change must invalidate cache");

    // Switching theme updates colors (no stale cache).
    rt.set_theme(Theme::for_scheme(Scheme::Dark));
    let dark = rt.frame().clone();
    assert_ne!(dark, hovered, "theme switch must invalidate cache");
}

struct Feed {
    count: usize,
}

fn feed_view(s: &Feed, _cx: &Cx) -> El<Feed> {
    list(
        "feed",
        s.count,
        |i| format!("msg-{i}"),
        |_s, _cx, i| {
            row()
                .fill(if i % 2 == 0 {
                    Color::rgba8(248, 248, 250, 255)
                } else {
                    Color::WHITE
                })
                .pad(8.0)
                .gap(6.0)
                .child(text(format!("Author {i}")))
                .child(text(format!("Message body #{i} in the conversation")))
        },
    )
    .h(300.0)
    .w(500.0)
    .scroll_y()
}

#[test]
fn scrolling_virtual_list_reuses_row_paint_via_translation() {
    let mut rt = Runtime::new(Feed { count: 200 }, feed_view, (500.0, 300.0), 2.0, false);
    let _ = rt.frame();
    let before = rt.stats().paint_reused;

    // Small scroll keeps the same rows in view, translating their cached commands.
    rt.wheel(250.0, 150.0, 0.0, -12.0);
    let scrolled = rt.frame().clone();
    let after = rt.stats().paint_reused;
    assert!(
        after > before,
        "expected scrolled list rows to reuse cached paint (before={before}, after={after})"
    );

    // Larger scroll brings in new rows while still reusing overlapping rows.
    rt.wheel(250.0, 150.0, 0.0, -180.0);
    let scrolled2 = rt.frame().clone();
    assert!(
        rt.stats().paint_reused > after,
        "expected overlapping rows to reuse paint across larger scroll"
    );
    assert_ne!(scrolled, scrolled2);
}

const ROWS: u8 = 200;
const ROW_H: f32 = 20.0;

/// Rows with a colour of their own and a shadow below each, in a view that scrolls: right in it,
/// or all in one box.
fn long_view(boxed: &bool, _cx: &Cx) -> El<bool> {
    let rows = (0..ROWS).map(|i| {
        el().h(ROW_H)
            .shrink(0.0)
            .fill(Color::rgba8(i, 7, 7, 255))
            .shadow(Shadow::new(0.0, 30.0, 0.0, 0.0, Color::rgba8(i, 9, 9, 255)))
    });
    let view = col().key("view").w(100.0).h(110.0).scroll();
    col().child(if *boxed {
        view.child(col().shrink(0.0).children(rows))
    } else {
        view.children(rows)
    })
}

#[test]
fn a_long_list_draws_what_can_be_seen_of_it_and_no_more() {
    for boxed in [false, true] {
        let mut rt = Runtime::new(boxed, long_view, (300.0, 300.0), 2.0, false);
        let mut at = 0.0;
        for step in [0.0, 7.0, 500.0, 1.0, -300.0, 9999.0, -9999.0] {
            rt.wheel(50.0, 50.0, 0.0, -step);
            at = (at + step).clamp(0.0, f32::from(ROWS) * ROW_H - 110.0);
            let cmds = &rt.frame().cmds;
            let mut drawn = 0;
            for i in 0..ROWS {
                let top = f32::from(i) * ROW_H - at;
                let fill = cmds.iter().find_map(|c| match c {
                    Cmd::Rect {
                        rect,
                        paint: Paint::Solid(c),
                        ..
                    } if *c == Color::rgba8(i, 7, 7, 255) => Some(rect.y),
                    _ => None,
                });
                let shadow = cmds.iter().any(|c| match c {
                    Cmd::Shadow { color, .. } => *color == Color::rgba8(i, 9, 9, 255),
                    _ => false,
                });
                if top + ROW_H > 0.0 && top < 110.0 {
                    let y = fill.unwrap_or_else(|| panic!("row {i} at {at} is drawn"));
                    assert!((y - top).abs() < 0.01, "row {i} at {at}: {y}, not {top}");
                }
                // The shadow of a row above the view reaches into it.
                if top + ROW_H + 30.0 > 0.0 && top + 30.0 < 110.0 {
                    assert!(shadow, "the shadow of row {i} at {at} is drawn");
                }
                drawn += usize::from(fill.is_some());
            }
            assert!(drawn < 40, "{drawn} rows drawn at {at}");
        }
    }
}

#[test]
fn text_at_the_end_of_a_wide_row_is_drawn_when_the_view_is_there() {
    let view = |_: &(), _: &Cx| {
        let rows = (0..40).map(|i| {
            text(format!("{i}"))
                .key(format!("t{i}"))
                .w(400.0)
                .shrink(0.0)
                .text_align(TextAlign::End)
        });
        col().child(col().key("view").w(100.0).h(110.0).scroll().children(rows))
    };
    let mut rt = Runtime::new((), view, (300.0, 300.0), 2.0, false);
    let texts = |rt: &mut Runtime<()>| {
        let is_text = |c: &&Cmd| matches!(c, Cmd::Text { .. });
        rt.frame().cmds.iter().filter(is_text).count()
    };
    rt.wheel(50.0, 50.0, -300.0, 0.0);
    assert!(texts(&mut rt) >= 5, "the numbers are at the end that shows");
}
