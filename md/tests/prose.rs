//! The prose tokens of the theme that blocks are set with: margins of headings and rules, the
//! room in quotes, code and table cells, the colour of a quote and the type of a cell. Each
//! one moves the laid-out tree as it says; with the theme's own values nothing moves.

mod common;

use common::*;
use serde_json::Value;
use weft::{Color, Edges, Margin, Prose, Runtime, TextSize, Theme};
use weft_gfx::Cmd;
use weft_md::{MdStyle, Quote};

fn light() -> Theme {
    Theme::light()
}

/// A document drawn with the light theme's prose tokens as `change` leaves them.
fn drawn(text: &str, style: MdStyle, change: impl FnOnce(&mut Prose)) -> Runtime<Doc> {
    let mut p = light().prose;
    change(&mut p);
    let mut md = markdown().style(style).prose(p);
    md.set(text);
    runtime(Doc::new(md), 500.0)
}

fn plain(text: &str, style: MdStyle) -> Runtime<Doc> {
    drawn(text, style, |_| {})
}

fn soft() -> MdStyle {
    MdStyle {
        quote: Quote::Soft,
        ..MdStyle::default()
    }
}

fn at(tree: &Value, key: &str) -> (f32, f32, f32, f32) {
    bounds(find(tree, key).unwrap_or_else(|| panic!("no {key}")))
}

/// The distinct colours the glyphs of the text drawn inside `key` take.
fn colours(rt: &mut Runtime<Doc>, key: &str) -> Vec<Color> {
    let tree = rt.tree();
    let n = at(&tree, key);
    let mut out = Vec::new();
    for c in &rt.frame().cmds {
        if let Cmd::Text {
            origin,
            layout,
            colors,
        } = c
            && origin.x >= n.0 - 0.5
            && origin.y >= n.1 - 0.5
            && origin.x <= n.0 + n.2
            && origin.y <= n.1 + n.3
        {
            for g in &layout.glyphs {
                let col = colors[(g.run as usize).min(colors.len() - 1)];
                if !out.contains(&col) {
                    out.push(col);
                }
            }
        }
    }
    out
}

const EVERYTHING: &str = "intro\n\n# One\n\n## Two\n\n---\n\n> a quote\n> of two lines\n\n\
```rust\nfn main() {}\n```\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\nouter\n";
const HEADINGS: &str = "intro\n\n# One\n\n## Two\n\n### Three\n\nouter\n";
const QUOTE: &str = "> a quote\n> of two lines\n";
const CODE: &str = "```rust\nfn main() {}\n```\n";
const TABLE: &str = "| a | b |\n|---|---|\n| 1 | 2 |\n| 3 | 4 |\n";

/// The width of the first line of each text drawn, in the order they were drawn.
fn text_widths(rt: &mut Runtime<Doc>) -> Vec<f32> {
    rt.frame()
        .cmds
        .iter()
        .filter_map(|c| match c {
            Cmd::Text { layout, .. } => layout.lines.first().map(|l| l.width),
            _ => None,
        })
        .collect()
}

// ---- the defaults ----

#[test]
fn the_themes_own_prose_draws_what_it_always_drew() {
    // `prose` with the theme's tokens, and no `prose` at all, are the same tree, in every style.
    let styles = [
        MdStyle::default(),
        MdStyle {
            quote: Quote::Soft,
            code_border: false,
            code_header: weft_md::CodeHeader::Hover,
            table_rules: weft_md::TableRules::HeadLine,
        },
    ];
    for style in styles {
        let mut bare = {
            let mut md = markdown().style(style);
            md.set(EVERYTHING);
            runtime(Doc::new(md), 500.0)
        };
        let mut set = plain(EVERYTHING, style);
        assert_eq!(bare.tree(), set.tree());
    }
}

#[test]
fn prose_tokens_that_equal_the_defaults_change_nothing() {
    // Written out, the values the blocks had before the tokens were there.
    let mut written = drawn(EVERYTHING, MdStyle::default(), |p| {
        p.heading_margin = [Margin::new(0.0, 0.0); 6];
        p.rule_margin = Margin::new(0.0, 0.0);
        p.quote_pad_x = 12.0;
        p.quote_pad_y = 12.0;
        p.quote_bar_pad_y = 0.0;
        p.quote_text = None;
        p.code_pad_x = 12.0;
        p.code_pad_y = 12.0;
        p.cell_text = Some(light().text.sm);
        p.cell_pad = Edges::xy(10.0, 6.0);
    });
    let mut bare = from_text(EVERYTHING, 500.0);
    assert_eq!(written.tree(), bare.tree());
}

// ---- headings and rules ----

#[test]
fn a_tool_is_told_the_level_of_each_heading() {
    fn walk(n: &serde_json::Value, out: &mut Vec<(String, u64)>) {
        if n["role"] == "heading" {
            out.push((
                n["name"].as_str().unwrap_or_default().to_string(),
                n["level"].as_u64().unwrap(),
            ));
        }
        for c in n["children"].as_array().into_iter().flatten() {
            walk(c, out);
        }
    }
    let mut rt = plain(
        "# One\n\n## Two\n\n###### Six\n\ntext\n",
        MdStyle::default(),
    );
    rt.set_a11y_active(true);
    let tree = rt.a11y_json().expect("a tool is attached");
    let mut found = Vec::new();
    walk(&tree, &mut found);
    assert_eq!(
        found,
        [
            ("One".to_string(), 1),
            ("Two".to_string(), 2),
            ("Six".to_string(), 6)
        ]
    );
}

#[test]
fn a_heading_has_the_margin_of_its_level() {
    let mut base = plain(HEADINGS, MdStyle::default());
    let b = base.tree();
    let mut set = drawn(HEADINGS, MdStyle::default(), |p| {
        p.heading_margin[0] = Margin::new(7.0, 5.0);
        p.heading_margin[2] = Margin::new(0.0, 9.0);
    });
    let s = set.tree();
    let gap = light().prose.gap;
    // The paragraph before is where it was; the h1 takes 12 px more, 7 above its line.
    assert_eq!(at(&b, "md/b1"), at(&s, "md/b1"));
    let (h, hs) = (at(&b, "md#one"), at(&s, "md#one"));
    assert_eq!(hs.1, h.1);
    assert_eq!(hs.3, h.3 + 12.0);
    assert_eq!(hs.1 - (at(&s, "md/b1").1 + at(&s, "md/b1").3), gap);
    // The h2 has none, and follows the h1's margin and the gap.
    let (h2, h2s) = (at(&b, "md#two"), at(&s, "md#two"));
    assert_eq!(h2s.3, h2.3);
    assert_eq!(h2s.1, h2.1 + 12.0);
    // The h3 has 9 below.
    let (h3, h3s) = (at(&b, "md#three"), at(&s, "md#three"));
    assert_eq!(h3s.3, h3.3 + 9.0);
    assert_eq!(at(&s, "md/b5").1, at(&b, "md/b5").1 + 12.0 + 9.0);
    let tree = set.tree();
    assert_eq!(find(&tree, "md#one").unwrap()["role"], "heading");
}

#[test]
fn one_pair_sets_every_level() {
    let mut base = plain(HEADINGS, MdStyle::default());
    let b = base.tree();
    let mut set = drawn(HEADINGS, MdStyle::default(), |p| {
        *p = p.clone().heading_margins(Margin::new(4.0, 6.0));
    });
    let s = set.tree();
    for (i, k) in ["md#one", "md#two", "md#three"].iter().enumerate() {
        assert_eq!(at(&s, k).3, at(&b, k).3 + 10.0, "{k}");
        // each heading before it has added 10, and this one is as far down as those make it
        assert_eq!(at(&s, k).1, at(&b, k).1 + 10.0 * i as f32, "{k}");
    }
    assert_eq!(at(&s, "md/b5").1, at(&b, "md/b5").1 + 30.0);
}

#[test]
fn a_heading_margin_does_not_move_its_text_beyond_the_margin() {
    // The text is drawn below the margin above it: its glyphs start 7 px lower, a margin below
    // does not move them.
    let mut base = plain("# One\n", MdStyle::default());
    let mut set = drawn("# One\n", MdStyle::default(), |p| {
        p.heading_margin[0] = Margin::new(7.0, 5.0);
    });
    let top = |rt: &mut Runtime<Doc>| {
        rt.frame()
            .cmds
            .iter()
            .find_map(|c| match c {
                Cmd::Text { origin, .. } => Some(origin.y),
                _ => None,
            })
            .expect("text")
    };
    assert_eq!(top(&mut set), top(&mut base) + 7.0);
}

#[test]
fn a_rule_has_its_margin_and_none_by_default() {
    let doc = "one\n\n---\n\ntwo\n";
    let mut base = plain(doc, MdStyle::default());
    let b = base.tree();
    assert_eq!(at(&b, "md/b2").3, 1.0);
    assert!(find(&b, "md/b2/line").is_none());
    let mut set = drawn(doc, MdStyle::default(), |p| {
        p.rule_margin = Margin::new(10.0, 6.0);
    });
    let s = set.tree();
    assert_eq!(at(&s, "md/b2").3, 17.0);
    let line = at(&s, "md/b2/line");
    assert_eq!(line.3, 1.0);
    assert_eq!(line.1 - at(&s, "md/b2").1, 10.0);
    assert_eq!(line.2, at(&s, "md/b2").2, "as wide as the document");
    assert_eq!(at(&s, "md/b3").1, at(&b, "md/b3").1 + 16.0);
}

// ---- quotes ----

#[test]
fn a_bar_quote_has_its_inline_room_between_bar_and_text() {
    let mut base = plain(QUOTE, MdStyle::default());
    let b = base.tree();
    let mut set = drawn(QUOTE, MdStyle::default(), |p| p.quote_pad_x = 20.0);
    let s = set.tree();
    let room = |t: &Value| {
        let bar = at(t, "md/b1/bar");
        at(t, "md/b1/body").0 - (bar.0 + bar.2)
    };
    assert_eq!(room(&b), 12.0);
    assert_eq!(room(&s), 20.0);
    assert_eq!(at(&s, "md/b1/body").2, at(&b, "md/b1/body").2 - 8.0);
}

#[test]
fn a_soft_quote_has_its_inline_and_block_room_separately() {
    let mut base = plain(QUOTE, soft());
    let b = base.tree();
    let mut set = drawn(QUOTE, soft(), |p| {
        p.quote_pad_x = 20.0;
        p.quote_pad_y = 5.0;
    });
    let s = set.tree();
    let (panel, body) = (at(&s, "md/b1"), at(&s, "md/b1/body"));
    assert_eq!(body.0 - panel.0, 20.0);
    assert_eq!(body.1 - panel.1, 5.0);
    assert_eq!(panel.2 - body.2 - 20.0, 20.0);
    assert_eq!(panel.3 - body.3, 10.0);
    let (panel, body) = (at(&b, "md/b1"), at(&b, "md/b1/body"));
    assert_eq!((body.0 - panel.0, body.1 - panel.1), (12.0, 12.0));
}

#[test]
fn the_block_room_of_a_soft_quote_is_not_a_bar_quotes() {
    let mut base = plain(QUOTE, MdStyle::default());
    let mut set = drawn(QUOTE, MdStyle::default(), |p| p.quote_pad_y = 40.0);
    assert_eq!(base.tree(), set.tree());
    let mut base = plain(QUOTE, soft());
    let mut set = drawn(QUOTE, soft(), |p| p.quote_bar_pad_y = 40.0);
    assert_eq!(base.tree(), set.tree());
}

#[test]
fn a_bar_quote_can_have_room_above_and_below_with_the_bar_as_tall() {
    let mut base = plain(QUOTE, MdStyle::default());
    let b = base.tree();
    let mut set = drawn(QUOTE, MdStyle::default(), |p| p.quote_bar_pad_y = 6.0);
    let s = set.tree();
    let (quote, body, bar) = (at(&s, "md/b1"), at(&s, "md/b1/body"), at(&s, "md/b1/bar"));
    assert_eq!(
        at(&s, "md/b1/0").1 - quote.1,
        6.0,
        "the text, the room above it"
    );
    assert_eq!(body.1, quote.1, "the room is the body's own");
    assert_eq!(quote.3, at(&b, "md/b1").3 + 12.0);
    assert_eq!(bar.3, quote.3, "the bar is as tall as the quote");
    assert_eq!(body.3, at(&b, "md/b1/body").3 + 12.0);
}

#[test]
fn a_quote_has_the_colour_the_theme_gives_its_text() {
    let t = light();
    let red = Color::rgba8(200, 30, 30, 255);
    let mut bar = plain(QUOTE, MdStyle::default());
    assert_eq!(colours(&mut bar, "md/b1/body"), vec![t.colors.text_muted]);
    let mut soft_default = plain(QUOTE, soft());
    assert_eq!(
        colours(&mut soft_default, "md/b1/body"),
        vec![t.colors.text_body]
    );
    for style in [MdStyle::default(), soft()] {
        let mut set = drawn("> a quote\n>\n> > and one in it\n", style, |p| {
            p.quote_text = Some(red);
        });
        assert_eq!(colours(&mut set, "md/b1/body"), vec![red], "{style:?}");
    }
    // Text outside the quote is the body's.
    let mut set = drawn("> in\n\nout\n", MdStyle::default(), |p| {
        p.quote_text = Some(red);
    });
    assert_eq!(colours(&mut set, "md/b2"), vec![t.colors.text_body]);
}

// ---- code ----

#[test]
fn a_block_of_code_has_its_room_by_axis() {
    let mut base = plain(CODE, MdStyle::default());
    let b = base.tree();
    let room = |t: &Value| {
        let (body, code) = (at(t, "md/b1/body"), at(t, "md/b1/code"));
        // The code is as wide as its lines, so only the room at its left, above and below is
        // the padding's; the block scrolls along x.
        (code.0 - body.0, code.1 - body.1, body.3 - code.3)
    };
    assert_eq!(room(&b), (12.0, 12.0, 24.0));
    let mut set = drawn(CODE, MdStyle::default(), |p| {
        p.code_pad_x = 20.0;
        p.code_pad_y = 4.0;
    });
    let s = set.tree();
    assert_eq!(room(&s), (20.0, 4.0, 8.0));
    assert_eq!(at(&s, "md/b1").3, at(&b, "md/b1").3 - 16.0);
    // The strip's text lines up with the code's: the same room at the left.
    let (strip, label) = (at(&s, "md/b1/strip"), at(&s, "md/b1/label"));
    assert_eq!(label.0 - strip.0, 20.0);
    assert_eq!(strip.3, 32.0, "the strip is as tall as it was");
}

#[test]
fn the_block_room_of_code_counts_in_its_greatest_height() {
    let tall = |pad_y: f32| {
        let mut md = markdown().code_max_height(40.0).prose({
            let mut p = light().prose;
            p.code_pad_y = pad_y;
            p
        });
        md.set(CODE);
        let mut rt = runtime(Doc::new(md), 500.0);
        at(&rt.tree(), "md/b1/body").3
    };
    // One line is 20 px: with 12 above and below it is more than 40 and is held to it, with 4
    // it is 28 and it is all there.
    assert_eq!(tall(12.0), 40.0);
    assert_eq!(tall(4.0), 28.0);
}

// ---- tables ----

#[test]
fn the_text_of_a_cell_has_a_size_of_its_own() {
    let t = light();
    let doc = format!("{TABLE}\n```rust\nfn main() {{}}\n```\n");
    let mut base = plain(&doc, MdStyle::default());
    let b = base.tree();
    assert_eq!(at(&b, "md/b1/r1c0/t").3, t.text.sm.line);
    let mut set = drawn(&doc, MdStyle::default(), |p| {
        p.cell_text = Some(TextSize {
            size: 16.0,
            line: 26.0,
        });
    });
    let s = set.tree();
    assert_eq!(at(&s, "md/b1/r1c0/t").3, 26.0);
    assert_eq!(
        at(&s, "md/b1/r1c0").3,
        at(&b, "md/b1/r1c0").3 + 8.0,
        "the cell is taller by what its line is"
    );
    // The code under it is set as it was.
    assert_eq!(at(&s, "md/b2/code").3, at(&b, "md/b2/code").3);
    assert_eq!(at(&s, "md/b2/body").3, at(&b, "md/b2/body").3);
}

#[test]
fn without_a_size_of_its_own_a_cell_follows_the_themes_small_type() {
    let mut rt = from_text(TABLE, 500.0);
    let mut t = light();
    t.text.sm = TextSize {
        size: 14.0,
        line: 21.0,
    };
    rt.set_theme(t);
    assert_eq!(at(&rt.tree(), "md/b1/r1c0/t").3, 21.0);
}

#[test]
fn a_cell_has_its_room_on_each_side() {
    let mut base = plain(TABLE, MdStyle::default());
    let b = base.tree();
    let room = |t: &Value| {
        let (cell, text) = (at(t, "md/b1/r1c0"), at(t, "md/b1/r1c0/t"));
        (
            text.1 - cell.1,
            cell.0 + cell.2 - (text.0 + text.2),
            cell.1 + cell.3 - (text.1 + text.3),
            text.0 - cell.0,
        )
    };
    assert_eq!(room(&b), (6.0, 10.0, 6.0, 10.0));
    let mut set = drawn(TABLE, MdStyle::default(), |p| {
        p.cell_pad = Edges {
            top: 1.0,
            right: 2.0,
            bottom: 3.0,
            left: 4.0,
        };
    });
    let s = set.tree();
    assert_eq!(room(&s), (1.0, 2.0, 3.0, 4.0));
    let (cb, cs) = (at(&b, "md/b1/r1c0"), at(&s, "md/b1/r1c0"));
    assert_eq!(
        cs.2,
        cb.2 - 14.0,
        "6 px of room in place of 20 at the sides"
    );
    assert_eq!(cs.3, cb.3 - 8.0, "4 in place of 12 above and below");
}

// ---- heading tracking ----

const TRACKED: &str = "# Tracking\n\n## Second line\n\n### Third\n\nbody words\n";
/// The letters of each of the four texts above.
const LETTERS: [f32; 4] = [8.0, 11.0, 5.0, 10.0];

#[test]
fn heading_tracking_is_none_by_default_and_changes_no_width() {
    assert_eq!(light().prose.heading_tracking, [0.0; 6]);
    assert_eq!(Theme::dark().prose.heading_tracking, [0.0; 6]);
    let mut a = plain(TRACKED, MdStyle::default());
    let mut b = drawn(TRACKED, MdStyle::default(), |p| {
        p.heading_tracking = [0.0; 6]
    });
    assert_eq!(text_widths(&mut a), text_widths(&mut b));
    assert_eq!(a.tree(), b.tree());
}

#[test]
fn a_level_has_its_own_tracking_and_the_other_levels_and_the_body_do_not_move() {
    let mut base = plain(TRACKED, MdStyle::default());
    let w = text_widths(&mut base);
    assert_eq!(w.len(), 4);
    let mut set = drawn(TRACKED, MdStyle::default(), |p| {
        p.heading_tracking[0] = 2.0;
        p.heading_tracking[2] = -0.5;
    });
    let t = text_widths(&mut set);
    // h1: 2 px after each of 8 letters; h2 none; h3 half a px closer for each of 5; the body none.
    assert!(
        (t[0] - (w[0] + 16.0)).abs() < 0.05,
        "{} against {}",
        t[0],
        w[0]
    );
    assert!((t[1] - w[1]).abs() < 0.05);
    assert!(
        (t[2] - (w[2] - 2.5)).abs() < 0.05,
        "{} against {}",
        t[2],
        w[2]
    );
    assert!((t[3] - w[3]).abs() < 0.05);
    // The element reports the room it has: the heading's box is no narrower than its text.
    let tree = set.tree();
    assert_eq!(find(&tree, "md#tracking").unwrap()["role"], "heading");
}

#[test]
fn one_value_sets_the_tracking_of_every_level() {
    let mut base = plain(TRACKED, MdStyle::default());
    let w = text_widths(&mut base);
    let mut set = drawn(TRACKED, MdStyle::default(), |p| {
        *p = p.clone().heading_trackings(1.5);
    });
    assert_eq!(
        light()
            .prose
            .clone()
            .heading_trackings(1.5)
            .heading_tracking,
        [1.5; 6]
    );
    let t = text_widths(&mut set);
    for i in 0..3 {
        assert!(
            (t[i] - (w[i] + 1.5 * LETTERS[i])).abs() < 0.05,
            "heading {i}: {} against {}",
            t[i],
            w[i]
        );
    }
    assert!((t[3] - w[3]).abs() < 0.05, "the body is not a heading");
}

#[test]
fn tracked_headings_wrap_earlier() {
    let doc = "# aaaa bbbb cccc dddd\n";
    let rows = |rt: &mut Runtime<Doc>| {
        rt.frame()
            .cmds
            .iter()
            .find_map(|c| match c {
                Cmd::Text { layout, .. } => Some(layout.lines.len()),
                _ => None,
            })
            .expect("text")
    };
    let mut narrow = drawn(doc, MdStyle::default(), |_| {});
    let mut spaced = drawn(doc, MdStyle::default(), |p| p.heading_tracking[0] = 12.0);
    assert!(rows(&mut spaced) > rows(&mut narrow));
}
