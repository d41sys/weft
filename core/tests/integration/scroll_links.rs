//! Links of rich text inside scroll views and list rows: the pieces of a link are hit, hovered,
//! ringed, underlined and reported where the view's offset puts them, and the keyboard brings a
//! link into view.

use serde_json::Value;
use weft_core::{Color, Cx, El, KeyEvent, Runtime, col, el, list, rich, span};
use weft_gfx::Cmd;

const BLUE: Color = Color::new(0.0, 0.3, 0.9, 1.0);
const MARK: Color = Color::new(1.0, 0.9, 0.2, 1.0);

struct Ui;

fn paragraph(tag: &str) -> El<Ui> {
    rich([
        span("Read the "),
        span(format!("{tag} page"))
            .color(BLUE)
            .link(format!("https://example.org/{tag}")),
        span(" and then carry on.").background(MARK),
    ])
    .key(format!("p-{tag}"))
    .on_link(|_: &mut Ui, _, _| {})
}

/// A 300 x 100 scroller: 300 px of filler, a paragraph with a link, 300 px more.
fn plain(_: &Ui, _: &Cx) -> El<Ui> {
    col()
        .child(
            col()
                .key("s")
                .size(300.0, 100.0)
                .scroll_y()
                .child(el().h(300.0))
                .child(paragraph("a"))
                .child(el().h(300.0)),
        )
        .child(
            el().key("go")
                .size(40.0, 20.0)
                .on_press_with(|_, a| a.scroll_into_view("p-a/link-0")),
        )
}

/// A 300 x 100 list of 100 rows of 40 px, each a paragraph with a link.
fn rows(_: &Ui, _: &Cx) -> El<Ui> {
    col().child(col().key("s").size(300.0, 100.0).scroll_y().child(list(
        "l",
        100,
        |i| format!("r{i}"),
        |_: &Ui, _: &Cx, i| col().h(40.0).child(paragraph(&format!("row{i}"))),
    )))
}

type Rt = Runtime<Ui>;

fn runtime(v: fn(&Ui, &Cx) -> El<Ui>) -> Rt {
    Runtime::new(Ui, v, (400.0, 300.0), 1.0, false)
}

fn find_role<'a>(node: &'a Value, role: &str, out: &mut Vec<&'a Value>) {
    if node["role"] == role {
        out.push(node);
    }
    for c in node["children"].as_array().into_iter().flatten() {
        find_role(c, role, out);
    }
}

/// The links of the tree with the first fragment of each: (key, x, y, w, h).
fn links(rt: &mut Rt) -> Vec<(String, [f32; 4])> {
    let tree = rt.tree();
    let mut all = Vec::new();
    find_role(&tree, "link", &mut all);
    all.into_iter()
        .filter_map(|l| {
            let f = l["fragments"].as_array()?.first()?;
            let g = |k: &str| f[k].as_f64().expect(k) as f32;
            Some((
                l["key"].as_str().expect("key").to_string(),
                [g("x"), g("y"), g("w"), g("h")],
            ))
        })
        .collect()
}

fn link(rt: &mut Rt, key: &str) -> [f32; 4] {
    links(rt)
        .into_iter()
        .find(|(k, _)| k == key)
        .unwrap_or_else(|| panic!("no link {key}"))
        .1
}

fn mid(f: [f32; 4]) -> (f32, f32) {
    (f[0] + f[2] / 2.0, f[1] + f[3] / 2.0)
}

fn hovered(rt: &mut Rt, key: &str) -> bool {
    let tree = rt.tree();
    let mut all = Vec::new();
    find_role(&tree, "link", &mut all);
    all.iter()
        .find(|l| l["key"] == key)
        .is_some_and(|l| l["hovered"] == true)
}

fn rings(rt: &mut Rt) -> Vec<weft_core::Rect> {
    rt.frame()
        .cmds
        .iter()
        .filter_map(|c| match c {
            Cmd::Border { rect, .. } => Some(*rect),
            _ => None,
        })
        .collect()
}

fn tab() -> KeyEvent {
    KeyEvent::new("Tab")
}

#[test]
fn a_link_in_a_scrolled_view_is_hit_where_it_is_drawn_and_not_where_it_was() {
    let mut rt = runtime(plain);
    rt.frame();
    rt.scroll_by("s", 0.0, 280.0);
    rt.frame();
    let f = link(&mut rt, "p-a/link-0");
    assert!(
        (0.0..100.0).contains(&f[1]),
        "the link is in the view: {f:?}"
    );
    let (x, y) = mid(f);
    rt.pointer_move(x, y);
    assert!(hovered(&mut rt, "p-a/link-0"), "hit at its shifted place");
    // Where it was before the scroll: 280 px lower, which is outside the view and the link.
    rt.pointer_move(x, y + 280.0);
    assert!(!hovered(&mut rt, "p-a/link-0"));
    // A point in the view above the link's line is not the link either.
    rt.pointer_move(x, f[1] - 12.0);
    assert!(!hovered(&mut rt, "p-a/link-0"));
}

#[test]
fn a_link_that_is_scrolled_out_of_the_view_is_not_hit() {
    let mut rt = runtime(plain);
    rt.frame();
    let f = link(&mut rt, "p-a/link-0");
    assert!(f[1] > 100.0, "below the view to begin with: {f:?}");
    let (x, y) = mid(f);
    rt.pointer_move(x, 50.0);
    rt.pointer_move(x, y);
    assert!(!hovered(&mut rt, "p-a/link-0"));
}

#[test]
fn the_tree_reports_the_fragments_where_they_are_drawn() {
    let mut rt = runtime(plain);
    rt.frame();
    let before = link(&mut rt, "p-a/link-0");
    rt.scroll_by("s", 0.0, 120.0);
    rt.frame();
    let after = link(&mut rt, "p-a/link-0");
    assert!((before[1] - after[1] - 120.0).abs() < 0.01);
    assert!((before[0] - after[0]).abs() < 0.01);
}

#[test]
fn the_ring_of_a_focused_link_is_drawn_around_its_shifted_place() {
    let mut rt = runtime(plain);
    rt.frame();
    assert!(rt.key_down(&tab()));
    rt.frame();
    rt.scroll_by("s", 0.0, -20.0);
    rt.frame();
    assert!(rt.scroll_offset("s").expect("view").1 > 100.0, "scrolled");
    let f = link(&mut rt, "p-a/link-0");
    let rings = rings(&mut rt);
    assert_eq!(rings.len(), 1, "one line, one piece");
    let r = rings[0];
    assert!(
        r.x < f[0] && r.x > f[0] - 6.0 && r.y < f[1] && r.y > f[1] - 6.0,
        "the ring {r:?} hugs the fragment {f:?}"
    );
    assert!(r.w < f[2] + 12.0 && r.h < f[3] + 12.0);
}

#[test]
fn tab_to_a_link_below_the_view_scrolls_it_into_view() {
    let mut rt = runtime(plain);
    rt.frame();
    assert_eq!(rt.scroll_offset("s").expect("view").1, 0.0);
    assert!(rt.key_down(&tab()));
    rt.frame();
    assert_eq!(
        rt.focused().map(|k| k.to_string()).as_deref(),
        Some("p-a/link-0")
    );
    let y = rt.scroll_offset("s").expect("view").1;
    assert!(y > 200.0, "scrolled to it: {y}");
    let f = link(&mut rt, "p-a/link-0");
    assert!(
        f[1] >= 0.0 && f[1] + f[3] <= 100.0,
        "the link is inside the view: {f:?}"
    );
    let r = rings(&mut rt);
    assert_eq!(r.len(), 1);
    assert!(
        r[0].y >= -6.0 && r[0].y + r[0].h <= 106.0,
        "and so is its ring"
    );
}

#[test]
fn scroll_into_view_of_a_link_brings_it_in() {
    let mut rt = runtime(plain);
    rt.frame();
    assert!(rt.press_key("go"));
    rt.frame();
    let f = link(&mut rt, "p-a/link-0");
    assert!(f[1] >= 0.0 && f[1] + f[3] <= 100.0, "{f:?}");
}

#[test]
fn links_in_list_rows_follow_the_scroll_and_the_row_offset() {
    let mut rt = runtime(rows);
    rt.frame();
    rt.scroll_by("s", 0.0, 4000.0);
    rt.frame();
    let all = links(&mut rt);
    assert!(!all.is_empty());
    let (key, f) = all
        .into_iter()
        .find(|(_, f)| f[1] >= 0.0 && f[1] + f[3] <= 100.0)
        .expect("a link in the view");
    assert!(key.contains("row"), "{key}");
    let (x, y) = mid(f);
    rt.pointer_move(x, y);
    assert!(hovered(&mut rt, &key), "hit where drawn: {f:?}");
    rt.pointer_move(x, y + 4000.0 - 300.0);
    assert!(!hovered(&mut rt, &key));
    // Tab goes to a link in view: its ring is around the place it is drawn at.
    rt.pointer_move(390.0, 290.0);
    assert!(rt.key_down(&tab()));
    rt.frame();
    let key = rt.focused().expect("focus").to_string();
    let f = link(&mut rt, &key);
    let rings = rings(&mut rt);
    assert_eq!(rings.len(), 1, "{key}");
    assert!(
        rings[0].y < f[1] && rings[0].y > f[1] - 6.0,
        "{rings:?} {f:?}"
    );
    assert!(f[1] >= 0.0 && f[1] + f[3] <= 100.0, "{key} {f:?}");
}

#[test]
fn tab_through_links_in_list_rows_brings_each_into_view() {
    let mut rt = runtime(rows);
    rt.frame();
    for _ in 0..6 {
        assert!(rt.key_down(&tab()));
        rt.frame();
        let key = rt.focused().expect("focus").to_string();
        let f = link(&mut rt, &key);
        assert!(
            f[1] >= 0.0 && f[1] + f[3] <= 100.0,
            "{key} is in the view: {f:?}"
        );
    }
    assert!(rt.scroll_offset("s").expect("view").1 > 0.0);
}

#[test]
fn the_underline_of_a_hovered_link_is_drawn_at_the_shifted_place() {
    let mut rt = runtime(plain);
    rt.frame();
    rt.scroll_by("s", 0.0, 280.0);
    rt.frame();
    let f = link(&mut rt, "p-a/link-0");
    let (x, y) = mid(f);
    rt.pointer_move(x, y);
    let thin: Vec<weft_core::Rect> = rt
        .frame()
        .cmds
        .iter()
        .filter_map(|c| match c {
            Cmd::Rect { rect, .. } if rect.h <= 2.0 && rect.w > 10.0 => Some(*rect),
            _ => None,
        })
        .collect();
    assert!(
        thin.iter().any(|r| r.x >= f[0] - 1.0
            && r.x + r.w <= f[0] + f[2] + 1.0
            && r.y >= f[1]
            && r.y <= f[1] + f[3] + 2.0),
        "an underline under the fragment {f:?}: {thin:?}"
    );
}

#[test]
fn the_highlight_of_a_run_in_a_scrolled_view_is_drawn_where_the_text_is() {
    let mut rt = runtime(plain);
    rt.frame();
    rt.scroll_by("s", 0.0, 280.0);
    let marks: Vec<weft_core::Rect> = rt
        .frame()
        .cmds
        .iter()
        .filter_map(|c| match c {
            Cmd::Rect {
                rect,
                paint: weft_gfx::Paint::Solid(c),
                ..
            } if *c == MARK => Some(*rect),
            _ => None,
        })
        .collect();
    let f = link(&mut rt, "p-a/link-0");
    assert!(!marks.is_empty());
    for m in marks {
        assert!(
            (0.0..100.0).contains(&m.y) && (m.y - f[1]).abs() < f[3],
            "the highlight {m:?} is on the line of the link {f:?}"
        );
    }
}
