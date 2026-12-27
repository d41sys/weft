//! A picture of a paragraph of its own: drawn through the app's hook, or as its description.

use crate::common;

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use common::*;
use weft::{Picture, RgbaImage};
use weft_gfx::encode_png;
use weft_md::Markdown;

fn png() -> Vec<u8> {
    encode_png(&RgbaImage {
        width: 40,
        height: 20,
        data: [30, 120, 200, 255].repeat(40 * 20),
        space: Default::default(),
    })
}

/// A message whose hook allows the addresses that do not name a host, and keeps what it was asked.
fn allowing(text: &str) -> (Doc, Rc<RefCell<Vec<String>>>, Picture) {
    let asked = Rc::new(RefCell::new(Vec::new()));
    let picture = Picture::from_bytes(png());
    let (log, pic) = (Rc::clone(&asked), picture.clone());
    let mut md: Markdown<Doc> = markdown().on_image(move |src| {
        log.borrow_mut().push(src.to_string());
        (!src.contains("://")).then(|| pic.clone())
    });
    md.set(text);
    (Doc::new(md), asked, picture)
}

#[test]
fn a_picture_alone_in_its_paragraph_is_drawn_through_the_hook_with_its_alt_text() {
    let (doc, asked, _) = allowing("before\n\n![a cat on a sofa](img/cat.png)\n\nafter");
    let mut rt = runtime(doc, 300.0);
    assert!(rt.wait_for_pictures(Duration::from_secs(10)));
    let tree = rt.tree();
    let imgs = by_role(&tree, "image");
    assert_eq!(imgs.len(), 1, "{tree}");
    assert_eq!(imgs[0]["label"], "a cat on a sofa");
    assert_eq!(imgs[0]["key"], "md/b2");
    assert!(
        asked.borrow().iter().all(|a| a == "img/cat.png"),
        "{:?}",
        asked.borrow()
    );
    // It is as large as it has pixels, and the stand-in is not drawn as well.
    assert_eq!(bounds(imgs[0]).2, 40.0);
    assert_eq!(bounds(imgs[0]).3, 20.0);
    let t = texts(&tree);
    assert!(!t.iter().any(|s| s.contains("Image")), "{t:?}");
    assert!(t.contains(&"before".to_string()) && t.contains(&"after".to_string()));
}

#[test]
fn assistive_tools_are_told_the_alt_text_as_the_name_of_an_image() {
    let (doc, _, _) = allowing("![a cat on a sofa](img/cat.png)");
    let mut rt = runtime(doc, 300.0);
    rt.set_a11y_active(true);
    let update = rt.a11y_update().expect("the whole tree");
    let named: Vec<_> = update
        .nodes
        .iter()
        .filter(|(_, n)| n.role() == accesskit::Role::Image)
        .map(|(_, n)| n.label().map(str::to_string))
        .collect();
    assert_eq!(named, [Some("a cat on a sofa".to_string())]);
}

#[test]
fn a_picture_without_alt_text_is_named_image() {
    let (doc, _, _) = allowing("![](img/a.png)");
    let mut rt = runtime(doc, 300.0);
    let tree = rt.tree();
    assert_eq!(by_role(&tree, "image")[0]["label"], "Image");
}

#[test]
fn an_address_the_hook_refuses_stays_a_description_and_is_not_fetched() {
    let (doc, asked, _) = allowing("![a cat](https://example.org/cat.png)");
    let mut rt = runtime(doc, 300.0);
    let tree = rt.tree();
    assert!(by_role(&tree, "image").is_empty());
    assert!(texts(&tree).contains(&"Image: a cat".to_string()));
    assert!(!asked.borrow().is_empty());
    assert!(
        asked
            .borrow()
            .iter()
            .all(|a| a == "https://example.org/cat.png"),
        "the hook saw it as written: {:?}",
        asked.borrow()
    );
    // Without a hook no picture is shown whatever the address.
    let mut rt = from_text("![a cat](img/cat.png)", 300.0);
    let tree = rt.tree();
    assert!(by_role(&tree, "image").is_empty());
    assert!(texts(&tree).contains(&"Image: a cat".to_string()));
}

#[test]
fn a_picture_inside_a_line_of_text_is_left_as_text() {
    let (doc, asked, _) =
        allowing("see ![a cat](img/cat.png) here\n\n![a](img/a.png) ![b](img/b.png)");
    let mut rt = runtime(doc, 300.0);
    let tree = rt.tree();
    assert!(by_role(&tree, "image").is_empty());
    assert!(
        asked.borrow().is_empty(),
        "the hook is asked only for pictures it could show"
    );
    assert!(texts(&tree).iter().any(|t| t == "see Image: a cat here"));
}

#[test]
fn a_picture_wider_than_the_message_is_made_to_fit_and_a_taller_one_is_capped() {
    let (doc, _, _) = allowing("![a](img/a.png)");
    let mut rt = runtime(doc, 24.0 + 16.0);
    assert!(rt.wait_for_pictures(Duration::from_secs(10)));
    let tree = rt.tree();
    let (_, _, w, h) = bounds(by_role(&tree, "image")[0]);
    assert!(w <= 24.0 && (h - w / 2.0).abs() < 0.6, "{w} x {h}");

    let pic = Picture::from_bytes(png());
    let mut md: Markdown<Doc> = markdown()
        .on_image(move |_| Some(pic.clone()))
        .image_max_height(10.0);
    md.set("![a](img/a.png)");
    let mut rt = runtime(Doc::new(md), 300.0);
    assert!(rt.wait_for_pictures(Duration::from_secs(10)));
    let tree = rt.tree();
    let (_, _, w, h) = bounds(by_role(&tree, "image")[0]);
    assert!(h <= 10.0 && w <= 300.0, "{w} x {h}");
}

#[test]
fn a_picture_that_is_a_link_follows_it_when_pressed() {
    let (doc, _, _) = allowing("[![a cat](img/cat.png)](https://example.org/page)");
    let mut rt = runtime(doc, 300.0);
    let tree = rt.tree();
    assert_eq!(by_role(&tree, "image").len(), 1);
    assert!(rt.press_key("md/b1"));
    assert_eq!(rt.state().followed, ["https://example.org/page"]);
}

#[test]
fn a_picture_in_a_list_or_a_quote_is_drawn_too() {
    let (doc, _, _) = allowing("- one\n\n  ![x](img/x.png)\n\n> ![y](img/y.png)");
    let mut rt = runtime(doc, 300.0);
    let tree = rt.tree();
    let names: Vec<_> = by_role(&tree, "image")
        .iter()
        .map(|n| n["label"].clone())
        .collect();
    assert_eq!(names, ["x", "y"]);
}

#[test]
fn while_a_picture_is_read_a_box_of_a_few_lines_stands_where_it_will_be_and_then_it_is_its_own_size()
 {
    let (doc, _, _) = allowing("before\n\n![a cat](img/cat.png)\n\nafter");
    let mut rt = runtime(doc, 300.0);
    // The first view: nothing has been decoded yet.
    let tree = rt.tree();
    let imgs = by_role(&tree, "image");
    assert_eq!(imgs.len(), 1, "{tree}");
    let (_, _, w, h) = bounds(imgs[0]);
    let line = rt.theme().text.md.line;
    assert!(
        w > 200.0 && (h - line * 6.0).abs() < 0.5,
        "a stand-in as wide as the message and some lines tall: {w} x {h}"
    );
    assert_eq!(imgs[0]["label"], "a cat");
    assert!(rt.wait_for_pictures(Duration::from_secs(10)));
    let tree = rt.tree();
    let (_, _, w, h) = bounds(by_role(&tree, "image")[0]);
    assert_eq!((w, h), (40.0, 20.0), "the picture's own size");
}

#[test]
fn a_picture_that_cannot_be_read_is_its_description_as_text() {
    let broken = Picture::from_bytes(b"this is not a picture".to_vec());
    let mut md: Markdown<Doc> = markdown().on_image(move |_| Some(broken.clone()));
    md.set("![a cat](img/cat.png)");
    let mut rt = runtime(Doc::new(md), 300.0);
    rt.tree();
    assert!(rt.wait_for_pictures(Duration::from_secs(10)));
    let tree = rt.tree();
    assert!(by_role(&tree, "image").is_empty(), "{tree}");
    assert!(
        texts(&tree).contains(&"Image: a cat".to_string()),
        "{:?}",
        texts(&tree)
    );
}

#[test]
fn a_picture_with_multiline_or_rich_alt_text_stays_a_standalone_image() {
    for (src, want_label) in [
        ("![a\nb](img/cat.png)", "a b"),
        ("![a\\\nb](img/cat.png)", "a b"),
        ("![a  \nb](img/cat.png)", "a b"),
        ("![plot of $x^2$](img/cat.png)", "plot of x²"),
        ("![tag <em>em</em>](img/cat.png)", "tag <em>em</em>"),
    ] {
        let (doc, asked, _) = allowing(src);
        let mut rt = runtime(doc, 300.0);
        assert!(rt.wait_for_pictures(Duration::from_secs(10)));
        let tree = rt.tree();
        let imgs = by_role(&tree, "image");
        assert_eq!(imgs.len(), 1, "{src:?}: {tree}");
        assert_eq!(imgs[0]["label"], want_label, "{src:?}");
        assert!(
            !asked.borrow().is_empty() && asked.borrow().iter().all(|a| a == "img/cat.png"),
            "{src:?}: {:?}",
            asked.borrow()
        );
    }

    // Soft-breaks mode still collapses soft breaks inside image alt text into a space.
    let picture = Picture::from_bytes(png());
    let mut md: Markdown<Doc> = markdown()
        .soft_breaks(true)
        .on_image(move |_| Some(picture.clone()));
    md.set("![a\nb](img/cat.png)");
    let mut rt = runtime(Doc::new(md), 300.0);
    assert!(rt.wait_for_pictures(Duration::from_secs(10)));
    let tree = rt.tree();
    let imgs = by_role(&tree, "image");
    assert_eq!(imgs.len(), 1, "{tree}");
    assert_eq!(imgs[0]["label"], "a b");
}

#[test]
fn a_linked_picture_is_keyboard_focusable_shows_pointer_and_focus_ring_and_activates_on_enter_and_space()
 {
    use weft::{Cursor, KeyEvent};
    use weft_gfx::Cmd;

    let (doc, _, _) = allowing("[![a cat](img/cat.png)](https://example.org/page)");
    let mut rt = runtime(doc, 300.0);
    assert!(rt.wait_for_pictures(Duration::from_secs(10)));

    let tree = rt.tree();
    let imgs = by_role(&tree, "image");
    assert_eq!(imgs.len(), 1);
    assert_eq!(imgs[0]["focusable"], true);
    let (x, y, w, h) = bounds(imgs[0]);

    // Pointer affordance over the linked image.
    rt.pointer_move(x + w / 2.0, y + h / 2.0);
    assert_eq!(rt.cursor(), Cursor::Pointer);

    // Keyboard Tab focuses the linked image and paints the theme focus ring.
    assert!(rt.key_down(&KeyEvent::new("Tab")));
    assert_eq!(
        rt.focused().map(|k| k.to_string()).as_deref(),
        Some("md/b1")
    );
    let ring = rt.theme().colors.focus_ring;
    assert!(
        rt.frame()
            .cmds
            .iter()
            .any(|c| matches!(c, Cmd::Border { colors, .. } if colors.top == ring)),
        "expected focus ring border with theme focus_ring color"
    );

    // Enter and Space both activate on_link.
    assert!(rt.key_down(&KeyEvent::new("Enter")));
    assert!(rt.key_down(&KeyEvent::new("Space")));
    assert_eq!(
        rt.state().followed,
        ["https://example.org/page", "https://example.org/page"]
    );

    // An unlinked image is not focusable and keeps the default cursor.
    let (plain, _, _) = allowing("![a cat](img/cat.png)");
    let mut plain_rt = runtime(plain, 300.0);
    assert!(plain_rt.wait_for_pictures(Duration::from_secs(10)));
    let plain_tree = plain_rt.tree();
    let plain_img = by_role(&plain_tree, "image")[0];
    assert!(plain_img.get("focusable").is_none());
    let (px, py, pw, ph) = bounds(plain_img);
    plain_rt.pointer_move(px + pw / 2.0, py + ph / 2.0);
    assert_eq!(plain_rt.cursor(), Cursor::Default);
    assert!(!plain_rt.key_down(&KeyEvent::new("Tab")));
    assert_eq!(plain_rt.focused(), None);
}

#[test]
fn whitespace_only_alt_text_falls_back_to_localized_image_label() {
    let (doc, _, _) = allowing("![   ](img/a.png)");
    let mut rt = runtime(doc, 300.0);
    let tree = rt.tree();
    assert_eq!(by_role(&tree, "image")[0]["label"], "Image");

    rt.set_a11y_active(true);
    let update = rt.a11y_update().expect("the whole tree");
    let named: Vec<_> = update
        .nodes
        .iter()
        .filter(|(_, n)| n.role() == accesskit::Role::Image)
        .map(|(_, n)| n.label().map(str::to_string))
        .collect();
    assert_eq!(named, [Some("Image".to_string())]);

    let (padded, _, _) = allowing("![  a cat  ](img/cat.png)");
    let mut padded_rt = runtime(padded, 300.0);
    let padded_tree = padded_rt.tree();
    assert_eq!(by_role(&padded_tree, "image")[0]["label"], "a cat");
}

#[test]
fn non_finite_or_non_positive_image_max_height_keeps_finite_non_negative_layout() {
    for bad in [-10.0_f32, 0.0, f32::NAN, f32::NEG_INFINITY, f32::INFINITY] {
        let pic = Picture::from_bytes(png());
        let mut md: Markdown<Doc> = markdown()
            .on_image(move |_| Some(pic.clone()))
            .image_max_height(bad);
        md.set("![a](img/a.png)");
        let mut rt = runtime(Doc::new(md), 300.0);

        // Loading stand-in before decode.
        let loading_tree = rt.tree();
        let (_, _, lw, lh) = bounds(by_role(&loading_tree, "image")[0]);
        assert!(
            lw.is_finite() && lh.is_finite() && lw > 0.0 && lh > 0.0,
            "loading bounds invalid for image_max_height({bad}): {lw} x {lh}"
        );

        // Decoded picture bounds.
        assert!(rt.wait_for_pictures(Duration::from_secs(10)));
        let ready_tree = rt.tree();
        let (_, _, rw, rh) = bounds(by_role(&ready_tree, "image")[0]);
        assert!(
            rw.is_finite() && rh.is_finite() && rw == 40.0 && rh == 20.0,
            "ready bounds invalid for image_max_height({bad}): {rw} x {rh}"
        );
    }
}
