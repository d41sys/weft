//! Mdx: components written in Markdown are drawn by the kit's builders or the app's, and links go
//! where the registry sends them.

use serde_json::Value;
use weft::{Cx, El, Runtime, col, text};
use weft_kit::Mdx;
use weft_md::Markdown;

struct Doc {
    md: Markdown<Doc>,
    followed: Vec<String>,
}

fn view(s: &Doc, cx: &Cx) -> El<Doc> {
    col().size(600.0, 900.0).child(s.md.view(cx))
}

fn runtime(mdx: &Mdx<Doc>, src: &str) -> Runtime<Doc> {
    let mut md = mdx.apply(Markdown::new());
    md.set(src);
    let doc = Doc {
        md,
        followed: Vec::new(),
    };
    let mut rt = Runtime::new(doc, view, (600.0, 900.0), 1.0, false);
    rt.frame();
    rt
}

fn texts(n: &Value, out: &mut Vec<String>) {
    if let Some(t) = n["text"].as_str() {
        out.push(t.to_string());
    }
    for c in n["children"].as_array().into_iter().flatten() {
        texts(c, out);
    }
}

fn all_text(rt: &mut Runtime<Doc>) -> Vec<String> {
    let mut out = Vec::new();
    texts(&rt.tree(), &mut out);
    out
}

#[test]
fn kit_components_are_drawn_and_an_unknown_one_is_drawn_as_written() {
    let mut rt = runtime(
        &Mdx::kit(),
        "<Tag tone=\"success\" label=\"Stable\" />\n\n\
         <Card style=\"panel\">\n<Tag label=\"Inner\" />\n</Card>\n\n\
         <CodeBlock lang=\"rust\" copy=\"Copy code\">\nfn main() {}\n</CodeBlock>\n\n\
         <Feedback tone=\"warning\" title=\"Heads up\">\nMind the gap\n</Feedback>\n\n\
         <Chart kind=\"pie\" />\n",
    );
    assert!(rt.rect_of("md/b1:tag").is_some());
    assert!(rt.rect_of("md/b2:card").is_some());
    // The card's body is Markdown with the same registry: its Tag is a kit tag, not text.
    assert!(rt.rect_of("md/b2:body/b1:tag").is_some());
    assert!(rt.rect_of("md/b3:code").is_some());
    let t = all_text(&mut rt);
    for words in ["Stable", "Inner", "Heads up", "Mind the gap"] {
        assert!(t.iter().any(|s| s == words), "{words} in {t:?}");
    }
    assert!(t.iter().any(|s| s.contains("<Chart")), "{t:?}");
    assert!(!t.iter().any(|s| s.contains("<Tag")), "{t:?}");
}

#[test]
fn an_app_builder_replaces_the_kit_one() {
    let mdx = Mdx::kit().register("Tag", |_, c| {
        text(format!("#{}", c.body)).key(format!("{}:mine", c.key))
    });
    let mut rt = runtime(&mdx, "<Tag>\nrust\n</Tag>\n");
    assert!(rt.rect_of("md/b1:mine").is_some());
    assert!(rt.rect_of("md/b1:tag").is_none());
    assert!(all_text(&mut rt).iter().any(|s| s == "#rust"));
}

#[test]
fn a_button_href_opens_the_address_or_goes_to_on_link() {
    let src = "<Button href=\"https://weft.dev\" variant=\"outline\" label=\"Docs\" />\n";
    let mut rt = runtime(&Mdx::kit(), src);
    assert!(rt.press_key("md/b1:button"));
    assert_eq!(rt.opened_urls(), ["https://weft.dev"]);

    let mdx = Mdx::kit().on_link(|s: &mut Doc, _, url| s.followed.push(url.to_string()));
    let mut rt = runtime(&mdx, src);
    assert!(rt.press_key("md/b1:button"));
    assert_eq!(rt.state().followed, ["https://weft.dev"]);
    assert!(rt.opened_urls().is_empty());
}
