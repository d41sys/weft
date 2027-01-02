//! Mdx: components written in Markdown are drawn by the kit's builders or the app's, and links go
//! where the registry sends them.

use serde_json::Value;
use weft::{Act, Cx, El, KeyEvent, Runtime, col, text};
use weft_kit::{Mdx, Route, Router};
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

/// What the system is asked to open when `url` is pressed as a link of the text, as a link in a
/// card, and as a `Button`.
fn opened_by_a_press(mdx: &Mdx<Doc>, url: &str) -> Vec<String> {
    let link = format!("[words]({url})\n");
    let card = format!("<Card>\n[words]({url})\n</Card>\n");
    let mut opened = Vec::new();
    for src in [link, card] {
        let mut rt = runtime(mdx, &src);
        rt.key_down(&KeyEvent::new("Tab"));
        assert!(rt.focused().is_some(), "{src} has a link to press");
        rt.key_down(&KeyEvent::new("Enter"));
        opened.extend_from_slice(rt.opened_urls());
    }
    let mut rt = runtime(mdx, &format!("<Button href=\"{url}\" label=\"Go\" />\n"));
    assert!(rt.press_key("md/b1:button"));
    opened.extend_from_slice(rt.opened_urls());
    opened
}

const WEB: [&str; 4] = [
    "https://weft.dev/a?b=c#d",
    "HTTPS://weft.dev",
    "http://localhost:8080",
    "mailto:me@weft.dev",
];

const OTHER: [&str; 6] = [
    "shortcuts://run-shortcut?name=x",
    "vscode://file/x",
    "file:///etc/hosts",
    "tel:+15551234567",
    "httpsx://weft.dev",
    "/docs",
];

#[test]
fn only_web_and_mail_links_open_without_on_link() {
    let mdx = Mdx::kit();
    for url in WEB {
        assert_eq!(opened_by_a_press(&mdx, url), [url; 3]);
    }
    for url in OTHER {
        assert!(opened_by_a_press(&mdx, url).is_empty(), "{url}");
    }
    // The app's own `on_link` may open more.
    let mdx = Mdx::kit().on_link(|_: &mut Doc, a, url| a.open_url(url));
    assert_eq!(opened_by_a_press(&mdx, OTHER[1]), [OTHER[1]; 3]);
}

/// Whether Open Link in the menu of the link is there to be chosen, and what choosing it opens.
fn open_link_of_the_menu(md: Markdown<Doc>, url: &str) -> (bool, Vec<String>) {
    fn find<'a>(n: &'a Value, key: &str) -> Option<&'a Value> {
        if n["key"] == key {
            return Some(n);
        }
        n["children"].as_array()?.iter().find_map(|c| find(c, key))
    }
    let mut md = md;
    md.set(&format!("[words]({url})\n"));
    let followed = Vec::new();
    let mut rt = Runtime::new(Doc { md, followed }, view, (600.0, 900.0), 1.0, false);
    rt.frame();
    let r = rt.rect_of("md/b1/link-0").expect("the link is drawn");
    assert!(rt.context_click(r.x + 4.0, r.y + r.h / 2.0));
    rt.frame();
    let tree = rt.tree();
    let item = find(&tree, "weft-context-menu:0").expect("the menu is open");
    assert_eq!(item["label"], "Open Link");
    let enabled = item["disabled"] != true;
    rt.press_key("weft-context-menu:0");
    (enabled, rt.opened_urls().to_vec())
}

#[test]
fn open_link_in_the_menu_is_disabled_for_what_a_press_would_not_open() {
    let mdx = Mdx::kit();
    for url in WEB {
        let got = open_link_of_the_menu(mdx.apply(Markdown::new()), url);
        assert_eq!(got, (true, vec![url.to_string()]));
    }
    for url in OTHER {
        let got = open_link_of_the_menu(mdx.apply(Markdown::new()), url);
        assert_eq!(got, (false, vec![]), "{url}");
    }
    // What an app's own handler opens is the app's to know, set on either.
    let own = |_: &mut Doc, a: &mut Act, url: &str| a.open_url(url);
    let opened = (true, vec![OTHER[1].to_string()]);
    let on_mdx = Mdx::kit().on_link(own).apply(Markdown::new());
    assert_eq!(open_link_of_the_menu(on_mdx, OTHER[1]), opened);
    let on_markdown = mdx.apply(Markdown::new()).on_link(own);
    assert_eq!(open_link_of_the_menu(on_markdown, OTHER[1]), opened);
}

#[derive(Clone, PartialEq)]
struct Page(String);

impl Route for Page {
    fn parse(path: &str) -> Option<Page> {
        Some(Page(path.to_string()))
    }
    fn format(&self) -> String {
        self.0.clone()
    }
}

#[test]
fn a_highlight_that_names_more_lines_than_there_are_marks_those_there_are() {
    for lines in ["1-9999999999", "1-18446744073709551615", "7-9999999999"] {
        let src =
            format!("<CodeBlock lang=\"rust\" highlight=\"{lines}\">\nlet a = 1;\n</CodeBlock>\n");
        let mut rt = runtime(&Mdx::kit(), &src);
        assert!(rt.rect_of("md/b1:code:line:1").is_some(), "{lines}");
    }
}

#[test]
fn cards_in_cards_far_past_the_limit_are_drawn_as_written() {
    fn depth(n: &Value) -> usize {
        let inner = n["children"].as_array().into_iter().flatten().map(depth);
        1 + inner.max().unwrap_or(0)
    }
    let n = 20_000;
    let src = "<Card>\n".repeat(n) + "in the middle\n" + &"</Card>\n".repeat(n);
    let mut rt = runtime(&Mdx::kit(), &src);
    assert!(depth(&rt.tree()) < 400);
    let text = all_text(&mut rt);
    assert!(
        text.iter().any(|t| t.contains("in the middle")),
        "{}",
        text.len()
    );
    // A few in one another are cards all the way.
    let mut rt = runtime(&Mdx::kit(), &src[(n - 3) * 7..src.len() - (n - 3) * 8]);
    assert!(all_text(&mut rt).iter().any(|t| t == "in the middle"));
}

#[test]
fn a_routers_link_handler_shows_screens_and_opens_only_web_and_mail_links() {
    struct App {
        md: Markdown<App>,
        router: Router<Page>,
    }
    let follow = |url: &str| {
        let mdx = Mdx::<App>::kit().on_link(Router::link_handler(|s: &mut App| &mut s.router));
        let mut md = mdx.apply(Markdown::new());
        md.set(&format!("<Button href=\"{url}\" label=\"Go\" />\n"));
        let router = Router::new(Page("/".into())).scheme("notes");
        let view = |s: &App, cx: &Cx| col().size(600.0, 900.0).child(s.md.view(cx));
        let mut rt = Runtime::new(App { md, router }, view, (600.0, 900.0), 1.0, false);
        rt.frame();
        assert!(rt.press_key("md/b1:button"));
        (
            rt.state().router.current().0.clone(),
            rt.opened_urls().to_vec(),
        )
    };
    assert_eq!(follow("notes://docs"), ("/docs".to_string(), vec![]));
    for url in WEB {
        assert_eq!(follow(url), ("/".to_string(), vec![url.to_string()]));
    }
    for url in &OTHER[..5] {
        assert_eq!(follow(url), ("/".to_string(), vec![]), "{url}");
    }
}
