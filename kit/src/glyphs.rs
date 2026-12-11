//! Icons the kit's modules draw that the built-in set does not have, drawn the way the built-ins
//! are: 24 by 24, 1.5 px round strokes.

use std::sync::LazyLock;

use weft::Icon;

/// A kit icon; [`Glyph::icon`] is its drawing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Glyph {
    /// Two chain links: a link to something.
    Link,
    /// Three joined dots: send this somewhere else.
    Share,
    /// A heavy `B`: bold text.
    Bold,
    /// A slanted `I`: italic text.
    Italic,
    /// An `S` struck through: struck-out text.
    Strike,
    /// An `H`: a heading.
    Heading,
    /// A bar and lines: a quoted passage.
    Quote,
    /// Dots and lines: a bulleted list.
    List,
    /// A large opening quote mark, filled: two round heads with tails that rise to the end
    /// edge. Turned about in a layout right to left.
    QuoteMark,
}

impl Glyph {
    /// Its drawing.
    pub(crate) fn icon(self) -> Icon {
        static SET: LazyLock<Vec<Icon>> = LazyLock::new(|| {
            let make = |name: &str, body: &str| {
                let svg = format!(
                    "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" fill=\"none\" \
                     stroke=\"#000\" stroke-width=\"1.5\" stroke-linecap=\"round\" \
                     stroke-linejoin=\"round\">{body}</svg>"
                );
                Icon::from_svg(name, &svg).expect("a kit glyph is valid SVG")
            };
            vec![
                make(
                    "kit-link",
                    r#"<path d="M10 14a4 4 0 0 0 5.66 0l3-3a4 4 0 0 0-5.66-5.66l-1 1"/><path d="M14 10a4 4 0 0 0-5.66 0l-3 3a4 4 0 0 0 5.66 5.66l1-1"/>"#,
                ),
                make(
                    "kit-share",
                    r#"<circle cx="18" cy="5" r="2.5"/><circle cx="6" cy="12" r="2.5"/><circle cx="18" cy="19" r="2.5"/><path d="M8.2 13.3l7.6 4.4M15.8 6.3l-7.6 4.4"/>"#,
                ),
                make(
                    "kit-bold",
                    r#"<path stroke-width="2.25" d="M7 5h6a3.5 3.5 0 0 1 0 7H7zM7 12h7a3.5 3.5 0 0 1 0 7H7z"/>"#,
                ),
                make("kit-italic", r#"<path d="M10 5h8M6 19h8M14.5 5l-5 14"/>"#),
                make(
                    "kit-strike",
                    r#"<path d="M4 12h16M16.5 7.5A4 3.5 0 0 0 12 5c-2.5 0-4.5 1.3-4.5 3.3 0 1.4 1 2.4 3 3.2M8 16.5c.6 1.5 2.1 2.5 4.2 2.5 2.6 0 4.3-1.3 4.3-3.2 0-.9-.3-1.6-1-2.2"/>"#,
                ),
                make("kit-heading", r#"<path d="M6 5v14M18 5v14M6 12h12"/>"#),
                make(
                    "kit-quote",
                    r#"<path stroke-width="2" d="M5 5v14"/><path d="M10 7h9M10 12h9M10 17h6"/>"#,
                ),
                make(
                    "kit-list",
                    r#"<path d="M10 6h10M10 12h10M10 18h10"/><circle cx="5" cy="6" r="1"/><circle cx="5" cy="12" r="1"/><circle cx="5" cy="18" r="1"/>"#,
                ),
                // Each head and its tail are wound the same way round, so they fill as one.
                make(
                    "kit-quote-mark",
                    r##"<path fill="#000" stroke="none" d="M1.5 15a4.5 4.5 0 1 1 9 0a4.5 4.5 0 1 1-9 0zM1.5 15C1.5 11 .5 5 8 2L9 3C5.1 4.5 10.5 8 10.5 15zM12.5 15a4.5 4.5 0 1 1 9 0a4.5 4.5 0 1 1-9 0zM12.5 15C12.5 11 11.5 5 19 2L20 3C16.1 4.5 21.5 8 21.5 15z"/>"##,
                )
                .mirrorable(),
            ]
        });
        SET[self as usize].clone()
    }
}

impl From<Glyph> for Icon {
    fn from(g: Glyph) -> Icon {
        g.icon()
    }
}
