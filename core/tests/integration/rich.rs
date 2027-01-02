//! Rich text with no window: what a paragraph of several runs does when it wraps, is cut,
//! is pointed at, focused and pressed, and when only its colours change.

use std::sync::Arc;

use serde_json::Value;
use weft_core::{
    Color, Cursor, Cx, El, KeyEvent, Runtime, TextAlign, col, el, rich, row, span, text,
};
use weft_gfx::Cmd;
use weft_text::{FontSystem, GlyphRasterKey, LayoutOptions, TextLayout, TextRun, TextStyle};

const BLUE: Color = Color::new(0.1, 0.2, 0.9, 1.0);
const RED: Color = Color::new(0.9, 0.1, 0.1, 1.0);
const YELLOW: Color = Color::new(1.0, 0.9, 0.2, 1.0);

const FOX: &str = "the quick brown fox jumps over the lazy dog and keeps running far away";

#[derive(Clone, Copy, PartialEq)]
enum Scene {
    /// A bold run in the middle of a sentence.
    Bold,
    /// The same text, plain.
    Plain,
    /// Long text cut to two lines.
    Clamp,
    /// The same, plain element.
    ClampPlain,
    /// A link that wraps, then plain text after it, then a second link.
    Links,
    /// As `Links` with no handler.
    LinksQuiet,
    /// A paragraph whose second run's colour and weight the state sets.
    Tint,
    /// Decorations.
    Marks,
    /// Latin, Vietnamese, CJK and emoji.
    Mixed,
    /// Paragraph options.
    Options,
}

struct Doc {
    scene: Scene,
    opened: Vec<String>,
    tint: bool,
    heavy: bool,
    /// Counts presses of a button next to the paragraph, which changes nothing in it.
    beside: u32,
}

impl Doc {
    fn new(scene: Scene) -> Doc {
        Doc {
            scene,
            opened: Vec::new(),
            tint: false,
            heavy: false,
            beside: 0,
        }
    }
}

fn link_el(s: &Doc, quiet: bool) -> El<Doc> {
    let p = rich([
        span("Read the "),
        span("long documentation page")
            .color(BLUE)
            .link("https://example.org/docs"),
        span(" before you ask, and then also see the "),
        span("changelog")
            .color(BLUE)
            .link("https://example.org/log"),
        span(" for what is new."),
    ])
    .key("p");
    let _ = s;
    if quiet {
        p
    } else {
        p.on_link(|s: &mut Doc, _, url| s.opened.push(url.to_string()))
    }
}

fn view(s: &Doc, _: &Cx) -> El<Doc> {
    let body = match s.scene {
        Scene::Bold => rich([
            span("alpha beta "),
            span("gamma delta epsilon").weight(700),
            span(" zeta eta theta iota kappa"),
        ])
        .key("p"),
        Scene::Plain => text("gamma delta epsilon").key("p"),
        Scene::Clamp => rich([span(FOX), span(" "), span(FOX).weight(700)])
            .max_lines(2)
            .key("p"),
        Scene::ClampPlain => text(format!("{FOX} {FOX}")).max_lines(2).key("p"),
        Scene::Links => link_el(s, false),
        Scene::LinksQuiet => link_el(s, true),
        Scene::Tint => rich([
            span("shaped "),
            span("once")
                .color(if s.tint { RED } else { BLUE })
                .weight(if s.heavy { 800 } else { 400 }),
            span(" and reused"),
        ])
        .key("p"),
        Scene::Marks => rich([
            span("some "),
            span("highlighted words that wrap onto a second line").background(YELLOW),
            span(" and "),
            span("struck").strikethrough(),
            span(" and "),
            span("underlined").underline(),
            span(" and a "),
            span("link").link("https://example.org/x").color(BLUE),
        ])
        .key("p")
        .on_link(|s: &mut Doc, _, url| s.opened.push(url.to_string())),
        Scene::Mixed => rich([
            span("Latin "),
            span("ti\u{1ebf}ng Vi\u{1ec7}t ").italic(),
            span("\u{65e5}\u{672c}\u{8a9e}\u{306e}\u{6587}\u{7ae0} ").weight(700),
            span("\u{1f600}\u{1f680} ").mono(),
            span("end"),
        ])
        .key("p"),
        Scene::Options => col()
            .gap(8.0)
            .child(text("centred").key("center").text_align(TextAlign::Center))
            .child(text("at the end").key("end").text_align(TextAlign::End))
            .child(text(FOX).key("tall").line_height(30.0))
            .child(text(FOX).key("one").wrap(false))
            .child(text(FOX).key("cut").wrap(false).max_lines(1))
            .child(
                rich([span("a "), span("rich").weight(700), span(" one, centred")])
                    .key("rich-center")
                    .text_align(TextAlign::Center),
            ),
    };
    col()
        .child(body)
        .child(
            el().key("beside")
                .size(10.0, 10.0)
                .on_press(|s: &mut Doc| s.beside += 1),
        )
        .child(
            el().key("tint")
                .size(10.0, 10.0)
                .on_press(|s: &mut Doc| s.tint = !s.tint),
        )
        .child(
            el().key("heavy")
                .size(10.0, 10.0)
                .on_press(|s: &mut Doc| s.heavy = !s.heavy),
        )
}

fn runtime(scene: Scene, width: f32) -> Runtime<Doc> {
    Runtime::new(Doc::new(scene), view, (width, 400.0), 1.0, false)
}

fn find<'a>(node: &'a Value, key: &str) -> Option<&'a Value> {
    if node["key"] == key {
        return Some(node);
    }
    node["children"]
        .as_array()?
        .iter()
        .find_map(|c| find(c, key))
}

/// The rects of a node's `fragments` (or its bounds).
fn rects(node: &Value, field: &str) -> Vec<(f32, f32, f32, f32)> {
    let one = |v: &Value| {
        (
            v["x"].as_f64().expect("x") as f32,
            v["y"].as_f64().expect("y") as f32,
            v["w"].as_f64().expect("w") as f32,
            v["h"].as_f64().expect("h") as f32,
        )
    };
    match field {
        "bounds" => vec![one(&node["bounds"])],
        _ => node[field]
            .as_array()
            .expect(field)
            .iter()
            .map(one)
            .collect(),
    }
}

/// The shaped text of every text element, in paint order.
fn layouts<S>(rt: &mut Runtime<S>) -> Vec<Arc<TextLayout>> {
    rt.frame()
        .cmds
        .iter()
        .filter_map(|c| match c {
            Cmd::Text { layout, .. } => Some(Arc::clone(layout)),
            _ => None,
        })
        .collect()
}

fn text_of(layout: &TextLayout, full: &str, line: usize) -> String {
    full[layout.lines[line].range.clone()].to_string()
}

fn tree_text(rt: &mut Runtime<Doc>, key: &str) -> String {
    let tree = rt.tree();
    find(&tree, key).expect("the element")["text"]
        .as_str()
        .expect("text")
        .to_string()
}

#[test]
fn a_bold_run_in_the_middle_wraps_at_the_width_it_was_measured_at() {
    let mut rt = runtime(Scene::Bold, 190.0);
    let tree = rt.tree();
    let b = rects(find(&tree, "p").expect("p"), "bounds")[0];
    let l = &layouts(&mut rt)[0];
    assert!(l.lines.len() >= 2, "it wraps at 190 px");
    assert!(
        (b.3 - l.size.h).abs() < 0.01,
        "the height it was given ({}) is the height it needs ({})",
        b.3,
        l.size.h
    );
    for line in &l.lines {
        assert!(line.width <= b.2 + 0.01, "no line is wider than the box");
    }
    // The bold words stay whole on their lines: no line break was missed because the bold
    // glyphs were measured as regular ones.
    let full = "alpha beta gamma delta epsilon zeta eta theta iota kappa";
    let joined: String = (0..l.lines.len())
        .map(|i| text_of(l, full, i))
        .collect::<Vec<_>>()
        .join("|");
    assert!(
        !joined.contains("gam|ma") && !joined.contains("eps|ilon"),
        "{joined}"
    );
}

#[test]
fn the_glyphs_of_a_bold_run_are_wider_than_regular_ones() {
    let mut wide = runtime(Scene::Bold, 900.0);
    let bold = layouts(&mut wide).remove(0);
    assert_eq!(bold.lines.len(), 1);
    let advance: f32 = bold
        .glyphs
        .iter()
        .filter(|g| g.run == 1)
        .map(|g| g.advance)
        .sum();
    let mut plain = runtime(Scene::Plain, 900.0);
    let regular = layouts(&mut plain).remove(0).size.w;
    assert!(
        advance > regular + 2.0,
        "bold {advance} px against regular {regular} px for the same words"
    );
    // The runs after it are placed after the wider words.
    let after = bold.glyphs.iter().find(|g| g.run == 2).expect("run 2").x;
    let before = bold.glyphs.iter().find(|g| g.run == 1).expect("run 1").x;
    assert!(after - before > regular + 2.0);
}

#[test]
fn max_lines_gives_exactly_that_many_lines_and_an_ellipsis() {
    let full = format!("{FOX} {FOX}");
    for scene in [Scene::Clamp, Scene::ClampPlain] {
        let mut rt = runtime(scene, 200.0);
        let l = layouts(&mut rt).remove(0);
        assert_eq!(l.lines.len(), 2, "two lines");
        assert!(l.truncated);
        let last = l.glyphs.last().expect("glyphs");
        let mut fonts = FontSystem::new();
        let dots = fonts.layout(
            "\u{2026}",
            &[TextRun {
                range: 0..3,
                style: TextStyle::default(),
            }],
            &LayoutOptions::default(),
        );
        assert_eq!(last.id, dots.glyphs[0].id, "the last glyph is the ellipsis");
        assert!(last.x + last.advance <= 200.0 + 0.5);
        // The tree still has all of it.
        assert_eq!(tree_text(&mut rt, "p"), full);
        let tree = rt.tree();
        let b = rects(find(&tree, "p").expect("p"), "bounds")[0];
        assert!((b.3 - l.size.h).abs() < 0.01, "the box is two lines tall");
    }
}

fn tab() -> KeyEvent {
    KeyEvent::new("Tab")
}

#[test]
fn a_link_that_wraps_is_hit_on_each_line_and_not_in_the_gap() {
    let mut rt = runtime(Scene::Links, 220.0);
    let tree = rt.tree();
    let link = find(&tree, "p/link-0").expect("the first link").clone();
    assert_eq!(link["role"], "link");
    assert_eq!(link["label"], "long documentation page");
    assert_eq!(link["url"], "https://example.org/docs");
    let frags = rects(&link, "fragments");
    assert_eq!(frags.len(), 2, "it is on two lines: {frags:?}");
    assert!(frags[1].1 > frags[0].1, "the second piece is lower");

    let hovered = |rt: &mut Runtime<Doc>| {
        let tree = rt.tree();
        find(&tree, "p/link-0").expect("link")["hovered"] == true
    };
    for (n, f) in frags.iter().enumerate() {
        rt.pointer_move(f.0 + f.2 / 2.0, f.1 + f.3 / 2.0);
        assert!(hovered(&mut rt), "hit on piece {n}");
        assert_eq!(rt.cursor(), Cursor::Pointer);
    }
    // The box that holds both pieces also holds the text before the first and the gap after
    // the second; the link is not there.
    let first = frags[0];
    let second = frags[1];
    rt.pointer_move(first.0 - 4.0, first.1 + first.3 / 2.0);
    assert!(!hovered(&mut rt), "before the first piece");
    assert_ne!(rt.cursor(), Cursor::Pointer);
    rt.pointer_move(second.0 + second.2 + 3.0, second.1 + second.3 / 2.0);
    assert!(!hovered(&mut rt), "after the second piece");
    rt.pointer_move(second.0 + second.2 / 2.0, second.1 + second.3 + 6.0);
    assert!(!hovered(&mut rt), "under the second piece");
    let bounds = rects(&link, "bounds")[0];
    let inside = |x: f32, y: f32| {
        x >= bounds.0 && x <= bounds.0 + bounds.2 && y >= bounds.1 && y <= bounds.1 + bounds.3
    };
    assert!(
        inside(first.0 - 4.0, first.1 + first.3 / 2.0)
            && inside(second.0 + second.2 + 3.0, second.1 + second.3 / 2.0),
        "the points tried are inside the bounds of the link, so that only its pieces tell"
    );

    // A press on a piece reaches the handler with the address.
    let f = frags[1];
    assert!(rt.press_at(f.0 + 2.0, f.1 + f.3 / 2.0));
    assert_eq!(rt.state().opened, ["https://example.org/docs"]);
    // A press in the gap does not.
    assert!(!rt.press_at(first.0 - 4.0, first.1 + first.3 / 2.0));
    assert_eq!(rt.state().opened.len(), 1);
}

#[test]
fn tab_focuses_the_links_in_order_and_enter_calls_the_handler() {
    let mut rt = runtime(Scene::Links, 220.0);
    assert!(rt.key_down(&tab()));
    assert_eq!(
        rt.focused().map(|k| k.to_string()).as_deref(),
        Some("p/link-0")
    );
    let tree = rt.tree();
    assert_eq!(find(&tree, "p/link-0").expect("link")["focused"], true);
    assert!(rt.key_down(&KeyEvent::new("Enter")));
    assert_eq!(rt.state().opened, ["https://example.org/docs"]);

    assert!(rt.key_down(&tab()));
    assert_eq!(
        rt.focused().map(|k| k.to_string()).as_deref(),
        Some("p/link-1")
    );
    assert!(rt.key_down(&KeyEvent::new("Enter")));
    assert_eq!(
        rt.state().opened,
        ["https://example.org/docs", "https://example.org/log"]
    );

    // Past the last one the focus goes to the elements after the paragraph, and the links
    // come round again.
    for _ in 0..5 {
        rt.key_down(&tab());
    }
    let seen: Vec<String> = (0..3)
        .map(|_| {
            rt.key_down(&tab());
            rt.focused().map(|k| k.to_string()).unwrap_or_default()
        })
        .collect();
    assert!(seen.iter().any(|k| k == "p/link-0"));
    // Shift+Tab goes back.
    rt.focus("p/link-1");
    rt.key_down(&KeyEvent::new("Tab").shift());
    assert_eq!(
        rt.focused().map(|k| k.to_string()).as_deref(),
        Some("p/link-0")
    );
}

#[test]
fn the_focus_ring_has_a_piece_for_each_line_of_the_link() {
    let mut rt = runtime(Scene::Links, 220.0);
    let rings = |rt: &mut Runtime<Doc>| {
        rt.frame()
            .cmds
            .iter()
            .filter(|c| matches!(c, Cmd::Border { .. }))
            .count()
    };
    assert_eq!(rings(&mut rt), 0);
    rt.key_down(&tab());
    assert_eq!(rings(&mut rt), 2, "two lines, two pieces");
    let tree = rt.tree();
    let frags = rects(find(&tree, "p/link-0").expect("link"), "fragments");
    let outer = rt
        .frame()
        .cmds
        .iter()
        .find_map(|c| match c {
            Cmd::Border { rect, .. } => Some(*rect),
            _ => None,
        })
        .expect("a ring");
    let f = frags[0];
    assert!(outer.x < f.0 && outer.x > f.0 - 6.0, "it hugs the piece");
    assert!(outer.w < f.2 + 12.0);
}

#[test]
fn a_link_with_no_handler_does_nothing() {
    let mut rt = runtime(Scene::LinksQuiet, 220.0);
    assert!(rt.key_down(&tab()), "it still takes the focus");
    assert_eq!(
        rt.focused().map(|k| k.to_string()).as_deref(),
        Some("p/link-0")
    );
    assert!(!rt.key_down(&KeyEvent::new("Enter")));
    let tree = rt.tree();
    let f = rects(find(&tree, "p/link-0").expect("link"), "fragments")[0];
    assert!(!rt.press_at(f.0 + 2.0, f.1 + f.3 / 2.0));
    assert!(rt.state().opened.is_empty());
    assert_eq!(rt.cursor(), Cursor::Pointer, "it still looks like a link");
}

#[test]
fn the_tree_has_the_text_once_and_the_links_as_children() {
    let mut rt = runtime(Scene::Links, 220.0);
    let tree = rt.tree();
    let p = find(&tree, "p").expect("p");
    let full = "Read the long documentation page before you ask, and then also see the changelog \
                for what is new.";
    assert_eq!(p["text"], full);
    assert_eq!(p["role"], "text");
    let kids = p["children"].as_array().expect("links");
    assert_eq!(kids.len(), 2);
    for (k, (label, url)) in kids.iter().zip([
        ("long documentation page", "https://example.org/docs"),
        ("changelog", "https://example.org/log"),
    ]) {
        assert_eq!(k["role"], "link");
        assert_eq!(k["label"], label);
        assert_eq!(k["url"], url);
        assert!(k.get("text").is_none(), "the text is the paragraph's alone");
        assert_eq!(k["focusable"], true);
    }
    assert_eq!(
        tree.to_string().matches("long documentation page").count(),
        2
    );
    // (once as text of the paragraph, once as the name of its link)
}

#[test]
fn a_colour_change_alone_does_not_shape_again() {
    let mut rt = runtime(Scene::Tint, 300.0);
    rt.frame();
    let shaped = rt.stats().texts_shaped;
    assert!(shaped >= 1);
    let colour = |rt: &mut Runtime<Doc>| {
        rt.frame()
            .cmds
            .iter()
            .find_map(|c| match c {
                Cmd::Text { colors, .. } => Some(colors.to_vec()),
                _ => None,
            })
            .expect("text")
    };
    let before = colour(&mut rt);
    assert!(rt.press_key("tint"));
    let after = colour(&mut rt);
    assert_ne!(before, after, "the run changed colour");
    assert_eq!(after[1], RED);
    assert_eq!(rt.stats().texts_shaped, shaped, "and nothing was shaped");
    // A change in something that is not in the paragraph does not shape it either.
    assert!(rt.press_key("beside"));
    rt.frame();
    assert_eq!(rt.stats().texts_shaped, shaped);
    // A weight does.
    assert!(rt.press_key("heavy"));
    rt.frame();
    assert!(rt.stats().texts_shaped > shaped);
}

#[test]
fn vietnamese_has_the_same_width_precomposed_and_decomposed() {
    let nfc = "ti\u{1ebf}ng Vi\u{1ec7}t";
    let nfd = "tie\u{302}\u{301}ng Vie\u{323}\u{302}t";
    assert_ne!(nfc, nfd);

    struct Two(&'static str, &'static str);
    fn two(s: &Two, _: &Cx) -> El<Two> {
        col()
            .align(weft_core::Align::Start)
            .child(text(s.0).key("a").font_size(20.0))
            .child(text(s.1).key("b").font_size(20.0))
            .child(
                rich([span(s.0).weight(600), span(" "), span(s.1).italic()])
                    .key("rich")
                    .font_size(20.0),
            )
    }
    let mut rt = Runtime::new(Two(nfc, nfd), two, (600.0, 300.0), 1.0, false);
    let tree = rt.tree();
    let w = |k: &str| rects(find(&tree, k).expect("el"), "bounds")[0].2;
    assert!(
        (w("a") - w("b")).abs() < 0.5,
        "{} px against {} px",
        w("a"),
        w("b")
    );
    assert!(w("a") > 40.0);

    // Narrow: words break, and a line never starts with a mark.
    let mut narrow = Runtime::new(Two(nfd, nfd), two, (36.0, 600.0), 1.0, false);
    let layouts: Vec<Arc<TextLayout>> = narrow
        .frame()
        .cmds
        .iter()
        .filter_map(|c| match c {
            Cmd::Text { layout, .. } => Some(Arc::clone(layout)),
            _ => None,
        })
        .collect();
    let rich_text = format!("{nfd} {nfd}");
    for (l, full) in layouts.iter().zip([nfd, nfd, rich_text.as_str()]) {
        assert!(l.lines.len() >= 2, "it wraps at 36 px");
        for (i, line) in l.lines.iter().enumerate() {
            let s = &full[line.range.clone()];
            let first = s.chars().next().expect("a line has a letter");
            assert!(
                !('\u{300}'..='\u{36f}').contains(&first),
                "line {i} of {full:?} starts with a mark: {s:?}"
            );
        }
    }
}

#[test]
fn mixed_scripts_all_have_glyphs_and_emoji_stay_in_colour() {
    if !weft_text::system_fonts() {
        eprintln!("skipped: the bundled font has only Latin (run without WEFT_FONTS=bundled)");
        return;
    }
    let mut rt = runtime(Scene::Mixed, 600.0);
    let l = layouts(&mut rt).remove(0);
    assert_eq!(l.lines.len(), 1);
    assert!(l.glyphs.iter().all(|g| g.id != 0), "no missing glyph");
    for run in 0..5u16 {
        assert!(
            l.glyphs.iter().any(|g| g.run == run),
            "run {run} has glyphs"
        );
    }
    // The run index follows the text through fallback fonts.
    let cjk: Vec<_> = l.glyphs.iter().filter(|g| g.run == 2).collect();
    assert!(cjk.len() >= 5);
    let (_, fonts) = rt.parts();
    let emoji = l
        .glyphs
        .iter()
        .find(|g| g.run == 3)
        .expect("an emoji glyph");
    let bitmap = fonts
        .rasterize(GlyphRasterKey {
            font: emoji.font,
            id: emoji.id,
            size_64: (emoji.size * 64.0) as u32,
            subpixel: 0,
        })
        .expect("the emoji has a picture");
    assert!(bitmap.color, "an emoji is drawn in colour");
    // The decomposed marks stay with their letters: the run of the Vietnamese words has
    // as many clusters as letters.
    let viet: Vec<_> = l.glyphs.iter().filter(|g| g.run == 1).collect();
    assert!(viet.len() >= 9);
    // Wrapped, it keeps every run and does not lose a glyph.
    let mut narrow = runtime(Scene::Mixed, 90.0);
    let n = layouts(&mut narrow).remove(0);
    assert!(n.lines.len() >= 2);
    assert_eq!(n.glyphs.len(), l.glyphs.len());
}

fn rect_cmds(rt: &mut Runtime<Doc>, color: Color) -> Vec<weft_core::Rect> {
    rt.frame()
        .cmds
        .iter()
        .filter_map(|c| match c {
            Cmd::Rect {
                rect,
                paint: weft_gfx::Paint::Solid(p),
                ..
            } if *p == color => Some(*rect),
            _ => None,
        })
        .collect()
}

#[test]
fn highlights_strikes_underlines_and_the_hover_underline_are_drawn_per_line() {
    let mut rt = runtime(Scene::Marks, 240.0);
    let l = layouts(&mut rt).remove(0);
    let lines_of_run = |run: u16| {
        l.lines
            .iter()
            .filter(|line| l.glyphs[line.glyphs.clone()].iter().any(|g| g.run == run))
            .count()
    };
    let highlights = rect_cmds(&mut rt, YELLOW);
    assert!(lines_of_run(1) >= 2, "the highlighted run wraps");
    assert_eq!(highlights.len(), lines_of_run(1), "one box for each line");
    // Strike and underline are thin and have the paragraph's ink: look for thin rects.
    let thin: Vec<_> = rt
        .frame()
        .cmds
        .iter()
        .filter_map(|c| match c {
            Cmd::Rect { rect, .. } if rect.h <= 2.5 && rect.w > 10.0 => Some(*rect),
            _ => None,
        })
        .collect();
    assert_eq!(thin.len(), 2, "one strike and one underline: {thin:?}");
    assert!(thin[0].y < thin[1].y || l.lines.len() > 1);

    // The link shows an underline while the pointer is over it, and not otherwise.
    let tree = rt.tree();
    let f = rects(find(&tree, "p/link-0").expect("link"), "fragments")[0];
    let count = |rt: &mut Runtime<Doc>| {
        rt.frame()
            .cmds
            .iter()
            .filter(|c| matches!(c, Cmd::Rect { rect, .. } if rect.h <= 2.5 && rect.w > 10.0))
            .count()
    };
    assert_eq!(count(&mut rt), 2);
    rt.pointer_move(f.0 + f.2 / 2.0, f.1 + f.3 / 2.0);
    assert_eq!(
        count(&mut rt),
        3,
        "the link is underlined under the pointer"
    );
    rt.pointer_move(1.0, 390.0);
    assert_eq!(count(&mut rt), 2);
}

#[test]
fn paragraph_options_apply_to_plain_text_too() {
    let mut rt = runtime(Scene::Options, 300.0);
    let tree = rt.tree();
    let all = layouts(&mut rt);
    // centred: the one line sits in the middle of the width
    let c = &all[0];
    let b = rects(find(&tree, "center").expect("el"), "bounds")[0];
    assert!(c.lines[0].x > 50.0, "centred at x = {}", c.lines[0].x);
    assert!((c.lines[0].x * 2.0 + c.lines[0].width - b.2).abs() < 1.0);
    let e = &all[1];
    assert!(e.lines[0].x > 100.0 && (e.lines[0].x + e.lines[0].width - b.2).abs() < 1.0);
    // line height
    let t = &all[2];
    assert!(t.lines.len() >= 2);
    assert!(t.lines.iter().all(|l| (l.height - 30.0).abs() < 0.01));
    assert!((t.size.h - 30.0 * t.lines.len() as f32).abs() < 0.01);
    // no wrap: one line, wider than the box
    let one = &all[3];
    assert_eq!(one.lines.len(), 1);
    assert!(one.size.w > 300.0);
    // no wrap, one line: cut at the width with an ellipsis
    let cut = &all[4];
    assert_eq!(cut.lines.len(), 1);
    assert!(cut.truncated);
    assert!(cut.size.w <= 300.5, "{}", cut.size.w);
    // rich and centred
    let r = &all[5];
    assert!(r.lines[0].x > 30.0);
    // the same options in a box that is wider: still centred
    rt.resize((500.0, 400.0), 1.0);
    let wider = layouts(&mut rt);
    assert!(wider[0].lines[0].x > c.lines[0].x + 50.0);
    let _ = row::<Doc>;
}

#[test]
fn a_rich_paragraph_is_shaped_once_while_nothing_in_it_changes() {
    let mut rt = runtime(Scene::Bold, 300.0);
    rt.frame();
    let shaped = rt.stats().texts_shaped;
    for _ in 0..3 {
        assert!(rt.press_key("beside"));
        rt.frame();
    }
    assert_eq!(rt.stats().texts_shaped, shaped);
    // A new width shapes it; the old width is kept for when it comes back.
    rt.resize((220.0, 400.0), 1.0);
    rt.frame();
    let at_220 = rt.stats().texts_shaped;
    assert!(at_220 > shaped);
    rt.resize((300.0, 400.0), 1.0);
    rt.frame();
    assert_eq!(rt.stats().texts_shaped, at_220);
}

#[test]
fn inline_favicon_link_omits_object_replacement_from_a11y_and_hover_label() {
    use weft_core::{LinkHover, Picture, inline_image};

    struct State {
        pic: Picture,
        hovered: Option<LinkHover>,
    }

    fn v(s: &State, _: &Cx) -> El<State> {
        let url = "https://example.org/docs";
        col().pad(10.0).child(
            rich([
                span("Read "),
                inline_image(&s.pic, 14.0, 14.0).link(url),
                span("Docs").link(url),
            ])
            .key("p")
            .on_link_hover(|s: &mut State, _, h| s.hovered = h.cloned()),
        )
    }

    let mut rt = Runtime::new(
        State {
            pic: Picture::from_bytes(vec![0u8; 4]),
            hovered: None,
        },
        v,
        (400.0, 200.0),
        1.0,
        false,
    );
    rt.set_a11y_active(true);
    let tree = rt.tree();
    let link = find(&tree, "p/link-0").expect("link");
    assert_eq!(link["label"], "Docs");

    let update = rt.a11y_update().expect("a11y tree");
    let ak_link = update
        .nodes
        .iter()
        .find(|(_, n)| n.role() == accesskit::Role::Link)
        .map(|(_, n)| n)
        .expect("a11y link node");
    assert_eq!(ak_link.label(), Some("Docs"));

    let f = rects(link, "fragments")[0];
    rt.pointer_move(f.0 + f.2 / 2.0, f.1 + f.3 / 2.0);
    let hovered = rt.state().hovered.as_ref().expect("link hovered");
    assert_eq!(hovered.label, "Docs");
    assert_eq!(hovered.url, "https://example.org/docs");
}

#[test]
fn non_finite_and_negative_inline_box_dimensions_layout_finitely() {
    use weft_core::inline_box;

    struct State;
    fn v(_: &State, _: &Cx) -> El<State> {
        col().pad(10.0).child(
            rich([
                span("start "),
                inline_box(f32::NAN, f32::INFINITY),
                inline_box(-10.0, -5.0),
                span(" end"),
            ])
            .key("p"),
        )
    }

    let mut rt = Runtime::new(State, v, (400.0, 200.0), 1.0, false);
    let layout = rt
        .frame()
        .cmds
        .iter()
        .find_map(|c| match c {
            Cmd::Text { layout, .. } => Some(Arc::clone(layout)),
            _ => None,
        })
        .expect("text layout");
    assert!(layout.size.w.is_finite() && layout.size.w > 0.0);
    assert!(layout.size.h.is_finite() && layout.size.h > 0.0);
    for g in &layout.glyphs {
        assert!(g.x.is_finite() && g.y.is_finite() && g.advance.is_finite());
    }
}

#[test]
fn a_tall_box_that_is_a_link_is_pressed_all_the_way_up() {
    use weft_core::inline_box;

    struct Opened(Vec<String>);
    fn v(_: &Opened, _: &Cx) -> El<Opened> {
        col().pad(10.0).child(
            rich([
                span("See "),
                inline_box(40.0, 40.0).link("https://example.org/pic"),
                span(" and "),
                span("more").link("https://example.org/more"),
            ])
            .key("p")
            .on_link(|s: &mut Opened, _, url| s.0.push(url.to_string())),
        )
    }
    let mut rt = Runtime::new(Opened(Vec::new()), v, (400.0, 200.0), 1.0, false);
    let tree = rt.tree();
    let of = |key: &str, field: &str| rects(find(&tree, key).expect("the link"), field)[0];
    let (x, y, w, h) = of("p/link-0", "fragments");
    assert!(
        (w - 40.0).abs() < 0.01 && (h - 40.0).abs() < 0.01,
        "{w} x {h}"
    );
    assert_eq!(of("p/link-0", "bounds"), (x, y, w, h));
    assert!(rt.press_at(x + 20.0, y + 5.0), "near its top");
    assert_eq!(rt.state().0, ["https://example.org/pic"]);
    // The link of words on the same line is as tall as its letters.
    let words = of("p/link-1", "fragments");
    assert!(words.3 < 30.0 && words.1 > y + 5.0, "{words:?}");
}

/// The bounds of the first layer that is drawn.
fn layer_bounds<S>(rt: &mut Runtime<S>) -> weft_core::Rect {
    rt.frame()
        .cmds
        .iter()
        .find_map(|c| match c {
            Cmd::PushLayer(l) => Some(l.bounds),
            _ => None,
        })
        .expect("a layer")
}

#[test]
fn the_layer_of_a_faded_text_holds_what_reaches_out_of_its_box_and_no_more() {
    enum Of {
        Highlight,
        Wide,
        Inside,
    }
    fn v(of: &Of, _: &Cx) -> El<Of> {
        col().pad(20.0).child(match of {
            Of::Highlight => rich([span("marked").background(YELLOW), span(" words")])
                .key("p")
                .opacity(0.5),
            Of::Wide => text(FOX)
                .key("p")
                .wrap(false)
                .w(60.0)
                .fill(RED)
                .opacity(0.5),
            Of::Inside => rich([span("plain "), span("words").color(BLUE)])
                .key("p")
                .w(200.0)
                .fill(RED)
                .opacity(0.5),
        })
    }
    let at = |of: Of| Runtime::new(of, v, (400.0, 200.0), 1.0, false);

    let mut rt = at(Of::Highlight);
    let bounds = layer_bounds(&mut rt);
    let mark = rt
        .frame()
        .cmds
        .iter()
        .find_map(|c| match c {
            Cmd::Rect {
                rect,
                paint: weft_gfx::Paint::Solid(p),
                ..
            } if *p == YELLOW => Some(*rect),
            _ => None,
        })
        .expect("the highlight");
    assert!(
        bounds.x <= mark.x && bounds.right() > mark.right() - 0.01,
        "{bounds:?} holds {mark:?}"
    );

    let mut rt = at(Of::Wide);
    let wide = layouts(&mut rt).remove(0).size.w;
    let bounds = layer_bounds(&mut rt);
    assert!(
        wide > 200.0 && bounds.w > wide - 0.01,
        "{bounds:?} holds {wide}"
    );

    let mut rt = at(Of::Inside);
    assert_eq!(layer_bounds(&mut rt), rt.rect_of("p").expect("the text"));
}
