//! The looks an app can choose (`Markdown::style`): a quote with a bar or a soft panel, code with
//! or without a line and a strip, a table ruled all round or under its header; and links that
//! reach the app's hook wherever they are.

use crate::common;

use common::*;
use serde_json::Value;
use weft::{Color, KeyEvent, Runtime, Theme};
use weft_gfx::{Cmd, DisplayList, Paint};
use weft_md::{CodeHeader, Markdown, MdStyle, Quote, TableRules};

fn styled(text: &str, style: MdStyle) -> Runtime<Doc> {
    let mut md = markdown().style(style);
    md.set(text);
    runtime(Doc::new(md), 500.0)
}

fn solids(list: &DisplayList, color: Color) -> usize {
    list.cmds
        .iter()
        .filter(|c| matches!(c, Cmd::Rect { paint: Paint::Solid(p), .. } if *p == color))
        .count()
}

fn borders(list: &DisplayList, color: Color) -> usize {
    list.cmds
        .iter()
        .filter(|c| matches!(c, Cmd::Border { colors, .. } if colors.top == color))
        .count()
}

fn light() -> Theme {
    Theme::light()
}

const QUOTE: &str = "> a quote\n> of two lines\n";
const CODE: &str = "```rust\nfn main() {}\n```\n";
const TABLE: &str = "| a | b |\n|---|---|\n| 1 | 2 |\n| 3 | 4 |\n";

#[test]
fn the_default_style_is_the_look_it_always_had() {
    let mut plain = from_text(TABLE, 500.0);
    let mut chosen = styled(TABLE, MdStyle::default());
    assert_eq!(plain.tree(), chosen.tree());
    let mut plain = from_text(CODE, 500.0);
    let mut chosen = styled(CODE, MdStyle::default());
    assert_eq!(plain.tree(), chosen.tree());
    let mut plain = from_text(QUOTE, 500.0);
    let mut chosen = styled(QUOTE, MdStyle::default());
    assert_eq!(plain.tree(), chosen.tree());
}

// ---- quotes ----

#[test]
fn a_bar_quote_has_a_bar_and_a_soft_one_a_panel() {
    let t = light();
    let mut bar = styled(QUOTE, MdStyle::default());
    let tree = bar.tree();
    let bar_bounds = bounds(find(&tree, "md/b1/bar").expect("a bar"));
    assert!(bar_bounds.2 > 0.0 && bar_bounds.2 < 6.0, "{bar_bounds:?}");
    let bar_body = bounds(find(&tree, "md/b1/body").unwrap());
    assert_eq!(solids(bar.frame(), t.colors.sunken), 0);

    let mut soft = styled(
        QUOTE,
        MdStyle {
            quote: Quote::Soft,
            ..MdStyle::default()
        },
    );
    let tree = soft.tree();
    assert!(find(&tree, "md/b1/bar").is_none(), "no bar");
    let panel = bounds(find(&tree, "md/b1").unwrap());
    let body = bounds(find(&tree, "md/b1/body").unwrap());
    assert!(
        body.0 > panel.0 && body.1 > panel.1,
        "the text sits in the panel"
    );
    assert!(body.0 + body.2 < panel.0 + panel.2 + 0.5);
    assert!(
        solids(soft.frame(), t.colors.sunken) >= 1,
        "the panel is drawn from the theme's sunken colour"
    );
    assert_ne!(bar.tree(), soft.tree());
    assert!(body.1 - panel.1 > bar_body.1 - bounds(find(&bar.tree(), "md/b1").unwrap()).1);
}

#[test]
fn a_soft_quote_keeps_what_is_in_it() {
    let mut rt = styled(
        "> a quote with [a link](https://example.org/q)\n>\n> - and a list\n",
        MdStyle {
            quote: Quote::Soft,
            ..MdStyle::default()
        },
    );
    let tree = rt.tree();
    let t = texts(&tree);
    assert!(t.iter().any(|s| s.starts_with("a quote with")), "{t:?}");
    assert!(t.iter().any(|s| s == "and a list"), "{t:?}");
}

// ---- code ----

#[test]
fn the_border_of_a_block_of_code_is_a_choice() {
    let t = light();
    let mut with = styled(CODE, MdStyle::default());
    let mut without = styled(
        CODE,
        MdStyle {
            code_border: false,
            ..MdStyle::default()
        },
    );
    assert_eq!(borders(with.frame(), t.colors.line), 1);
    assert_eq!(borders(without.frame(), t.colors.line), 0);
    let a = bounds(find(&with.tree(), "md/b1").unwrap());
    let b = bounds(find(&without.tree(), "md/b1").unwrap());
    assert_eq!(a.2, b.2, "as wide");
    assert_eq!(
        a.3 - b.3,
        2.0,
        "less the line, which took 1 px on each side"
    );
}

fn header(style: CodeHeader) -> Runtime<Doc> {
    styled(
        CODE,
        MdStyle {
            code_header: style,
            ..MdStyle::default()
        },
    )
}

#[test]
fn the_strip_is_always_there_or_never_there() {
    let mut always = header(CodeHeader::Always);
    let tree = always.tree();
    let strip = bounds(find(&tree, "md/b1/strip").expect("a strip"));
    assert_eq!(strip.3, 32.0);
    assert!(find(&tree, "md/b1/copy").is_some());
    assert_eq!(find(&tree, "md/b1/label").unwrap()["text"], "rust");

    let mut never = header(CodeHeader::Never);
    let tree = never.tree();
    assert!(find(&tree, "md/b1/strip").is_none());
    assert!(find(&tree, "md/b1/copy").is_none());
    assert!(find(&tree, "md/b1/label").is_none());
    let a = bounds(find(&always.tree(), "md/b1").unwrap());
    let n = bounds(find(&tree, "md/b1").unwrap());
    assert_eq!(a.3 - n.3, 32.0, "the strip's height is not there");
    assert!(texts(&tree).contains(&"fn main() {}".to_string()));
}

/// The opacity the strip is drawn at: its layer's, or 1 with none.
fn strip_opacity(rt: &mut Runtime<Doc>) -> f32 {
    let rect = rt.rect_of("md/b1/strip").expect("a strip");
    rt.frame()
        .cmds
        .iter()
        .find_map(|c| match c {
            Cmd::PushLayer(l) if l.bounds.x <= rect.x + 0.5 && l.bounds.y <= rect.y + 0.5 => {
                Some(l.opacity)
            }
            _ => None,
        })
        .unwrap_or(1.0)
}

fn settle(rt: &mut Runtime<Doc>) {
    for _ in 0..60 {
        rt.advance(1.0 / 60.0);
    }
}

#[test]
fn a_strip_on_hover_shows_while_the_block_is_looked_at() {
    let mut rt = header(CodeHeader::Hover);
    settle(&mut rt);
    let tree = rt.tree();
    let block = bounds(find(&tree, "md/b1").unwrap());
    let body = bounds(find(&tree, "md/b1/body").unwrap());
    let strip = bounds(find(&tree, "md/b1/strip").unwrap());
    assert!(
        body.1 <= block.1 + 1.0 + 0.5,
        "the code starts at the top: it has no strip over it"
    );
    assert!(
        strip.0 + strip.2 <= block.0 + block.2,
        "in the corner, inside"
    );
    assert!(strip.1 >= block.1);
    assert_eq!(strip_opacity(&mut rt), 0.0, "pointer elsewhere");

    rt.pointer_move(block.0 + 20.0, block.1 + block.3 / 2.0);
    settle(&mut rt);
    assert_eq!(strip_opacity(&mut rt), 1.0, "over the block");

    rt.pointer_move(block.0 + block.2 + 100.0, 5.0);
    settle(&mut rt);
    assert_eq!(strip_opacity(&mut rt), 0.0, "gone again");

    // The keyboard finds the button in it, and that shows it.
    assert!(rt.key_down(&KeyEvent::new("Tab")));
    assert_eq!(
        rt.focused().map(|k| k.to_string()).as_deref(),
        Some("md/b1/copy")
    );
    settle(&mut rt);
    assert_eq!(strip_opacity(&mut rt), 1.0, "focus is in it");
    assert!(rt.press_key("md/b1/copy"));
    assert_eq!(rt.clipboard().as_deref(), Some("fn main() {}"));
}

#[test]
fn the_three_headers_are_three_trees() {
    let trees: Vec<Value> = [CodeHeader::Always, CodeHeader::Hover, CodeHeader::Never]
        .into_iter()
        .map(|h| header(h).tree())
        .collect();
    assert_ne!(trees[0], trees[1]);
    assert_ne!(trees[1], trees[2]);
    assert_ne!(trees[0], trees[2]);
}

// ---- tables ----

fn rules(r: TableRules) -> Runtime<Doc> {
    styled(
        TABLE,
        MdStyle {
            table_rules: r,
            ..MdStyle::default()
        },
    )
}

#[test]
fn a_grid_is_ruled_all_round_and_a_head_line_only_under_the_header() {
    let t = light();
    let mut grid = rules(TableRules::Grid);
    let tree = grid.tree();
    assert!(find(&tree, "md/b1/r0c0/rule").is_none());
    assert_eq!(borders(grid.frame(), t.colors.line), 1, "the box");
    assert!(
        solids(grid.frame(), t.colors.sunken) >= 1,
        "the header's tint"
    );
    assert!(solids(grid.frame(), t.colors.raised) >= 1, "and the cells'");

    let mut open = rules(TableRules::HeadLine);
    let tree = open.tree();
    assert_eq!(borders(open.frame(), t.colors.line), 0, "no box");
    assert_eq!(solids(open.frame(), t.colors.sunken), 0, "no tints");
    assert_eq!(solids(open.frame(), t.colors.raised), 0);
    for j in 0..2 {
        let cell = bounds(find(&tree, &format!("md/b1/r0c{j}")).unwrap());
        let rule = bounds(find(&tree, &format!("md/b1/r0c{j}/rule")).expect("a line"));
        assert_eq!(rule.3, 1.0);
        assert_eq!(rule.2, cell.2, "as wide as the cell");
        assert_eq!(rule.1 + rule.3, cell.1 + cell.3, "at its foot");
        assert!(
            find(&tree, &format!("md/b1/r1c{j}/rule")).is_none(),
            "none under the rows"
        );
    }
    assert_eq!(
        solids(open.frame(), t.colors.line_strong),
        2,
        "one line per header cell"
    );
    assert_ne!(grid.tree(), open.tree());
    // The same words are there.
    assert_eq!(texts(&grid.tree()), texts(&open.tree()));
}

#[test]
fn a_head_line_table_is_laid_out_like_the_grid_without_the_gaps() {
    let mut grid = rules(TableRules::Grid);
    let mut open = rules(TableRules::HeadLine);
    let g = bounds(find(&grid.tree(), "md/b1/grid").unwrap());
    let o = bounds(find(&open.tree(), "md/b1/grid").unwrap());
    assert!(
        o.3 < g.3,
        "no 1 px gaps between the rows: {} < {}",
        o.3,
        g.3
    );
    assert!(o.2 <= g.2);
}

// ---- links ----

#[test]
fn a_link_reaches_the_hook_wherever_it_is() {
    let styles = [
        MdStyle::default(),
        MdStyle {
            quote: Quote::Soft,
            table_rules: TableRules::HeadLine,
            code_header: CodeHeader::Never,
            code_border: false,
        },
    ];
    let text = "# A [heading](h://1)\n\nA [paragraph](p://1) link.\n\n> a [quoted](q://1) link\n\n\
- a [list](l://1) link\n\n| a | b |\n|---|---|\n| [cell](c://1) | x |\n";
    for style in styles {
        let mut rt = styled(text, style);
        let tree = rt.tree();
        let links: Vec<(String, String)> = all(&tree)
            .iter()
            .filter_map(|n| {
                Some((
                    n["key"].as_str()?.to_string(),
                    n["url"].as_str()?.to_string(),
                ))
            })
            .collect();
        let urls: Vec<&str> = links.iter().map(|(_, u)| u.as_str()).collect();
        assert_eq!(
            urls,
            ["h://1", "p://1", "q://1", "l://1", "c://1"],
            "{style:?}"
        );
        for (key, _) in &links {
            assert!(rt.press_key(key), "{key}");
        }
        assert_eq!(
            rt.state().followed,
            ["h://1", "p://1", "q://1", "l://1", "c://1"],
            "{style:?}"
        );
    }
}

#[test]
fn a_link_is_followed_from_the_keyboard_and_a_hook_set_late_reaches_links_already_built() {
    let mut md: Markdown<Doc> = Markdown::new();
    md.push_str("go [here](https://example.org/a) now");
    let mut rt = runtime(Doc::new(md), 400.0);
    rt.tree();
    // No hook yet: the link does nothing.
    assert!(!rt.press_key("md/b1/link-0"));

    // The hook comes after the text: what was built before it is built again with it.
    let mut md: Markdown<Doc> = Markdown::new();
    md.push_str("go [here](https://example.org/a) now");
    let md = md.on_link(|s: &mut Doc, _, url| s.followed.push(url.to_string()));
    let mut rt = runtime(Doc::new(md), 400.0);
    rt.tree();
    assert!(rt.key_down(&KeyEvent::new("Tab")));
    assert_eq!(
        rt.focused().map(|k| k.to_string()).as_deref(),
        Some("md/b1/link-0")
    );
    assert!(rt.key_down(&KeyEvent::new("Enter")));
    assert_eq!(rt.state().followed, ["https://example.org/a"]);
}

#[test]
fn the_hook_gets_the_window_too() {
    let mut md = Markdown::new().on_link(|s: &mut Doc, act, url| {
        s.followed.push(url.to_string());
        act.copy(url);
    });
    md.push_str("[a](https://example.org/copy-me)");
    let mut rt = runtime(Doc::new(md), 400.0);
    rt.tree();
    assert!(rt.press_key("md/b1/link-0"));
    assert_eq!(
        rt.clipboard().as_deref(),
        Some("https://example.org/copy-me")
    );
}
