//! A button's trailing icon: drawn after the words, at the size of a leading one.

use weft::{Builtin, Cx, El, Rect, Runtime, col};
use weft_gfx::Cmd;
use weft_kit::{Button, ButtonSize};

fn view(_: &(), cx: &Cx) -> El<()> {
    col()
        .size(400.0, 200.0)
        .pad(16.0)
        .gap(12.0)
        .child(
            Button::new("next", "Next")
                .size(ButtonSize::Small)
                .trailing_icon(Builtin::ChevronRight)
                .build(cx),
        )
        .child(
            Button::new("prev", "Previous")
                .size(ButtonSize::Small)
                .icon(Builtin::ChevronLeft)
                .build(cx),
        )
}

/// The icon and the words drawn inside `area`.
fn parts(cmds: &[Cmd], area: Rect) -> (Rect, Rect) {
    let inside = |r: Rect| r.y >= area.y && r.y + r.h <= area.y + area.h + 0.5;
    let glyph = cmds
        .iter()
        .find_map(|c| match c {
            Cmd::Image { rect, .. } if inside(*rect) => Some(*rect),
            _ => None,
        })
        .expect("an icon is drawn in the button");
    let words = cmds
        .iter()
        .find_map(|c| match c {
            Cmd::Text { origin, layout, .. } => {
                let r = Rect::new(origin.x, origin.y, layout.size.w, layout.size.h);
                inside(r).then_some(r)
            }
            _ => None,
        })
        .expect("the words are drawn in the button");
    (glyph, words)
}

#[test]
fn a_trailing_icon_comes_after_the_words_at_the_size_of_a_leading_one() {
    let mut rt = Runtime::new((), view, (400.0, 200.0), 1.0, false);
    let cmds = rt.frame().cmds.clone();
    let next = rt.rect_of("next").expect("next button");
    let prev = rt.rect_of("prev").expect("previous button");
    let (trail, words) = parts(&cmds, next);
    assert!(
        trail.x >= words.x + words.w,
        "the chevron {trail:?} follows the words {words:?}"
    );
    assert!(
        trail.x + trail.w <= next.x + next.w,
        "and stays in the button"
    );
    let (lead, words) = parts(&cmds, prev);
    assert!(lead.x + lead.w <= words.x, "a leading icon comes first");
    assert_eq!((trail.w, trail.h), (lead.w, lead.h));
    assert_eq!(trail.w, ButtonSize::Small.glyph());
}
