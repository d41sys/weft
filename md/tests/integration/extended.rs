//! Added prose and link presentation stays native and stable while text streams.
use crate::common;
use common::*;

#[test]
fn callouts_and_footnotes_have_their_own_elements() {
    let t = from_text("> [!NOTE]\n> A note.\n\n> [!WARNING]\n> Watch out.\n\nRead this[^a].\n\n[^a]: Source text.\n", 600.0).tree();
    assert_eq!(find(&t, "md/b1/title").unwrap()["text"], "Note");
    assert_eq!(find(&t, "md/b2/title").unwrap()["text"], "Warning");
    assert!(texts(&t).iter().any(|s| s.contains("Source text.")));
    assert!(find(&t, "md/b1/mark").is_some());
}

#[test]
fn each_prefix_of_new_diagrams_draws_without_panicking_and_only_closed_fences_are_native() {
    for (body, shape) in [
        ("stateDiagram-v2\n  A --> B", "md/b1/node1"),
        ("classDiagram\n  class A\n  class B", "md/b1/node1"),
        ("erDiagram\n  A ||--o{ B : has", "md/b1/node1"),
        ("pie\n  \"A\" : 1", "md/b1/slice0"),
        ("gantt\n  Task: 2026-01-01, 2d", "md/b1/bar0"),
        ("timeline\n  2026 : Done", "md/b1/marker0"),
    ] {
        let source = format!("```mermaid\n{body}\n```\n");
        let close = source.rfind("```").unwrap();
        for cut in 0..close + 3 {
            if !source.is_char_boundary(cut) {
                continue;
            }
            let t = from_text(&source[..cut], 500.0).tree();
            assert!(
                find(&t, shape).is_none(),
                "native before close: {cut} {body}"
            );
        }
        let t = from_text(&source, 500.0).tree();
        assert!(find(&t, shape).is_some(), "{body}");
    }
}

#[test]
fn app_supplied_favicon_is_drawn_and_preview_is_optional() {
    use weft::{Cx, LinkHover, Picture, Rect, RgbaImage, Theme, text};
    use weft_gfx::encode_png;
    use weft_md::Markdown;
    let png = encode_png(&RgbaImage {
        width: 16,
        height: 16,
        data: [200, 80, 40, 255].repeat(16 * 16),
        space: Default::default(),
    });
    let picture = Picture::from_bytes(png);
    let mut md: Markdown<Doc> = markdown()
        .on_favicon(move |url| (url == "/a").then(|| picture.clone()))
        .on_link_preview(|link| {
            (link.url == "/a").then(|| text(format!("Preview: {}", link.label)))
        });
    md.set("Read [A](/a) and [B](/b).");
    let mut rt = runtime(Doc::new(md), 500.0);
    assert!(rt.wait_for_pictures(std::time::Duration::from_secs(10)));
    let tree = rt.tree();
    assert!(find(&tree, "md/b1/link-0").is_some());
    assert!(find(&tree, "md/b1/link-1").is_some());
    assert!(find(&tree, "md/b1/link-2").is_none());
    let links = by_role(&tree, "link");
    assert_eq!(links.len(), 2, "favicon merges into one link: {tree}");
    assert_eq!(links[0]["key"], "md/b1/link-0");
    assert_eq!(links[0]["url"], "/a");
    assert_eq!(links[1]["key"], "md/b1/link-1");
    assert_eq!(links[1]["url"], "/b");
    let theme = Theme::light();
    let cx = Cx::new(&theme, (500.0, 500.0), 1.0, false);
    let hover = LinkHover {
        url: "/a".into(),
        label: "A".into(),
        rect: Rect::new(0.0, 0.0, 20.0, 20.0),
    };
    assert!(rt.state().md.link_preview(&cx, Some(&hover)).is_some());
    assert!(
        rt.state()
            .md
            .link_preview(
                &cx,
                Some(&LinkHover {
                    url: "/b".into(),
                    ..hover
                })
            )
            .is_none()
    );
}

#[test]
fn favicon_link_is_a_single_tab_stop_and_keeps_following_link_indices() {
    use weft::{KeyEvent, Picture, RgbaImage};
    use weft_gfx::encode_png;
    use weft_md::Markdown;

    let png = encode_png(&RgbaImage {
        width: 16,
        height: 16,
        data: [200, 80, 40, 255].repeat(16 * 16),
        space: Default::default(),
    });
    let picture = Picture::from_bytes(png);
    let mut md: Markdown<Doc> =
        markdown().on_favicon(move |url| (url == "/a").then(|| picture.clone()));
    md.set("[A](/a) and [B](/b)");
    let mut rt = runtime(Doc::new(md), 500.0);
    assert!(rt.wait_for_pictures(std::time::Duration::from_secs(10)));

    let tree = rt.tree();
    let links = by_role(&tree, "link");
    assert_eq!(links.len(), 2, "{tree}");
    assert_eq!(links[0]["key"], "md/b1/link-0");
    assert_eq!(links[0]["url"], "/a");
    assert_eq!(links[1]["key"], "md/b1/link-1");
    assert_eq!(links[1]["url"], "/b");

    assert!(rt.key_down(&KeyEvent::new("Tab")));
    assert_eq!(
        rt.focused().map(|k| k.to_string()).as_deref(),
        Some("md/b1/link-0")
    );
    assert!(rt.key_down(&KeyEvent::new("Enter")));

    assert!(rt.key_down(&KeyEvent::new("Tab")));
    assert_eq!(
        rt.focused().map(|k| k.to_string()).as_deref(),
        Some("md/b1/link-1")
    );
    assert!(rt.key_down(&KeyEvent::new("Enter")));

    assert_eq!(rt.state().followed, ["/a", "/b"]);
}

#[test]
fn inline_code_clamps_tiny_font_size_to_at_least_one_px() {
    use weft::Theme;

    let mut rt = from_text("Use `x` here.", 400.0);
    let mut t = Theme::light();
    t.text.md.size = 0.5;
    t.text.md.line = 2.0;
    rt.set_theme(t);

    let tree = rt.tree();
    let para = find(&tree, "md/b1").expect("paragraph");
    let (x, y, w, h) = bounds(para);
    assert!(
        x.is_finite() && y.is_finite() && w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0,
        "non-finite or empty layout for tiny inline code: ({x}, {y}, {w}, {h})"
    );
}
