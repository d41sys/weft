//! HeadingLink: the link button scrolls to the heading and copies its link; a Markdown
//! document's headings feed an AnchorToc.

use weft::{Cx, El, Runtime, col};
use weft_kit::{AnchorToc, HeadingLink, TocHeading, slugify};
use weft_md::Markdown;

struct Ui {
    copied: u32,
    md: Markdown<Ui>,
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    let toc: Vec<TocHeading> =
        s.md.headings()
            .iter()
            .map(|h| TocHeading::from_doc(h, 2))
            .collect();
    col()
        .size(600.0, 600.0)
        .child(
            HeadingLink::new("intro", "Getting started: the basics", "Copy link")
                .base("https://weft.dev/docs")
                .on_copy(|s: &mut Ui, _| s.copied += 1)
                .build(cx),
        )
        .child(
            AnchorToc::new("toc", toc, "")
                .label("On this page")
                .build(cx),
        )
}

fn doc() -> Markdown<Ui> {
    let mut md = Markdown::new().key("doc");
    md.set("## Install\n\ntext\n\n### From source\n\n## Install\n");
    md
}

#[test]
fn the_link_button_copies_the_heading_address() {
    let mut rt = Runtime::new(
        Ui {
            copied: 0,
            md: doc(),
        },
        view,
        (600.0, 600.0),
        1.0,
        false,
    );
    rt.frame();
    assert!(rt.press_key("intro:link"));
    rt.frame();
    assert_eq!(rt.state().copied, 1);
    assert_eq!(
        rt.clipboard().as_deref(),
        Some("https://weft.dev/docs#getting-started-the-basics")
    );
}

#[test]
fn a_documents_headings_become_toc_entries_keyed_for_scrolling() {
    let toc: Vec<TocHeading> = doc()
        .headings()
        .iter()
        .map(|h| TocHeading::from_doc(h, 2))
        .collect();
    assert_eq!(
        toc,
        [
            TocHeading::new("doc#install", "Install", 0),
            TocHeading::new("doc#from-source", "From source", 1),
            TocHeading::new("doc#install-1", "Install", 0),
        ]
    );
    assert_eq!(
        slugify("Getting started: the basics"),
        "getting-started-the-basics"
    );
}
