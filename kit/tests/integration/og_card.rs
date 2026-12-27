//! OgCard: what tools hear of a preview, loading or loaded, and what pressing it does.

use weft::{Cx, El, Runtime, col};
use weft_kit::{OgCard, OgData, OgPart};

#[derive(Default)]
struct Ui {
    loading: bool,
    opened: u32,
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    col().size(500.0, 500.0).child(
        OgCard::new(
            "og",
            OgData::new("https://www.weft.dev/blog")
                .title("Studio primitives")
                .description("Notes"),
        )
        .hide(OgPart::Url)
        .loading(s.loading)
        .on_press(|s: &mut Ui, _| s.opened += 1)
        .build(cx),
    )
}

#[test]
fn a_loaded_card_opens_and_a_loading_one_does_not() {
    let mut rt = Runtime::new(Ui::default(), view, (500.0, 500.0), 1.0, false);
    rt.frame();
    assert!(rt.press_key("og"));
    rt.frame();
    assert_eq!(rt.state().opened, 1);
    rt.update(|s, _| s.loading = true);
    rt.frame();
    assert!(!rt.press_key("og"));
    assert_eq!(rt.state().opened, 1);
}

#[test]
fn the_site_is_the_host_until_named() {
    assert_eq!(OgData::new("https://www.weft.dev/blog").site, "weft.dev");
    assert_eq!(OgData::new("https://weft.dev").site("Weft").site, "Weft");
}
