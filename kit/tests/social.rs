//! SocialLinks open their profiles; ShareButton shares through the sheet or its menu.

use weft::{Cx, El, Runtime, col};
use weft_kit::{Brand, ShareButton, ShareTarget, ShareVia, SocialLink, SocialLinks};

#[derive(Default)]
struct Ui {
    open: bool,
    sheet: bool,
    shared: Vec<ShareVia>,
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    col()
        .size(600.0, 600.0)
        .child(
            SocialLinks::new(
                "social",
                "Find us",
                [
                    SocialLink::new("GitHub", Brand::GitHub, "https://github.com/weft"),
                    SocialLink::new("X", Brand::X, "https://x.com/weft"),
                ],
            )
            .build(cx),
        )
        .child(
            ShareButton::new("share", "Share", "https://weft.dev/a b")
                .title("Weft")
                .system_sheet(s.sheet)
                .open(s.open)
                .on_open(|s: &mut Ui, _, open| s.open = open)
                .copy_link("Copy link", Some("Link copied".into()))
                .targets([
                    ShareTarget::brand(Brand::X, "Post on X").unwrap(),
                    ShareTarget::email("Email"),
                ])
                .on_share(|s: &mut Ui, _, via| s.shared.push(via))
                .build(cx),
        )
}

fn runtime(ui: Ui) -> Runtime<Ui> {
    let mut rt = Runtime::new(ui, view, (600.0, 600.0), 1.0, false);
    rt.frame();
    rt
}

#[test]
fn a_social_link_opens_its_profile() {
    let mut rt = runtime(Ui::default());
    assert!(rt.press_key("social:1"));
    rt.frame();
    assert_eq!(rt.opened_urls(), ["https://x.com/weft"]);
}

#[test]
fn the_menu_copies_the_link_and_opens_share_pages() {
    let mut rt = runtime(Ui::default());
    assert!(rt.press_key("share"));
    rt.frame();
    assert!(rt.state().open);
    assert!(rt.press_key("share:menu:0"));
    rt.frame();
    assert_eq!(rt.clipboard().as_deref(), Some("https://weft.dev/a b"));
    assert!(!rt.state().open, "choosing an item closes the menu");

    assert!(rt.press_key("share"));
    rt.frame();
    // 0 copy, 1 separator, 2 X, 3 email.
    assert!(rt.press_key("share:menu:2"));
    rt.frame();
    assert_eq!(
        rt.opened_urls(),
        ["https://x.com/intent/post?text=Weft&url=https%3A%2F%2Fweft.dev%2Fa%20b"]
    );
    assert_eq!(rt.state().shared, [ShareVia::Copy, ShareVia::Target(0)]);
}

#[test]
fn with_the_system_sheet_a_press_shares_at_once() {
    let mut rt = runtime(Ui {
        sheet: true,
        ..Ui::default()
    });
    assert!(rt.press_key("share"));
    rt.frame();
    assert_eq!(rt.shared_texts(), ["Weft https://weft.dev/a b"]);
    assert!(!rt.state().open);
    assert_eq!(rt.state().shared, [ShareVia::Sheet]);
}
