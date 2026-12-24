//! A stacked button: the picture over the words, as in a bottom tab bar, still one press.

use weft::{Builtin, Cx, El, Rect, Runtime, row};
use weft_gfx::Cmd;
use weft_kit::{Button, ButtonSize};

fn view(_: &u32, cx: &Cx) -> El<u32> {
    row().size(400.0, 200.0).pad(16.0).child(
        Button::new("home", "Home")
            .size(ButtonSize::Small)
            .icon(Builtin::Home)
            .stacked(true)
            .on_press(|n: &mut u32, _| *n += 1)
            .build(cx),
    )
}

#[test]
fn a_stacked_button_draws_its_icon_over_its_words_and_still_presses() {
    let mut rt = Runtime::new(0u32, view, (400.0, 200.0), 1.0, false);
    let cmds = rt.frame().cmds.clone();
    let home = rt.rect_of("home").expect("the button");
    let inside = |r: Rect| r.y >= home.y - 0.5 && r.y + r.h <= home.y + home.h + 0.5;
    let glyph = cmds
        .iter()
        .find_map(|c| match c {
            Cmd::Image { rect, .. } if inside(*rect) => Some(*rect),
            _ => None,
        })
        .expect("the icon is drawn in the button");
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
    assert!(
        glyph.y + glyph.h <= words.y + 0.5,
        "the icon {glyph:?} is over the words {words:?}"
    );
    let (gc, wc) = (glyph.x + glyph.w / 2.0, words.x + words.w / 2.0);
    assert!((gc - wc).abs() < 1.0, "both are centred on one line");
    assert!(
        home.h >= ButtonSize::Small.height(),
        "no shorter than its size"
    );

    rt.press_at(home.x + home.w / 2.0, home.y + home.h / 2.0);
    assert_eq!(*rt.state(), 1);
}
