//! Icons the kit's modules draw that the built-in set does not have, drawn the way the built-ins
//! are: 24 by 24, 1.5 px round strokes.

use std::sync::LazyLock;

use weft::Icon;

/// A kit icon; [`Glyph::icon`] is its drawing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Glyph {
    /// Two chain links: a link to something.
    Link,
    /// A box with an arrow out of it: share.
    Share,
    /// A bold `B`.
    Bold,
    /// A slanted `I`.
    Italic,
    /// An `S` struck through.
    Strike,
    /// An `H`: a heading.
    Heading,
    /// A quotation mark.
    Quote,
    /// Three dotted lines.
    ListBullet,
    /// Three numbered lines.
    ListOrdered,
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
                    r#"<path d="M12 15V4"/><path d="M8 7.5L12 3.5L16 7.5"/><path d="M8 11H6.5a1.5 1.5 0 0 0-1.5 1.5v6A1.5 1.5 0 0 0 6.5 20h11a1.5 1.5 0 0 0 1.5-1.5v-6a1.5 1.5 0 0 0-1.5-1.5H16"/>"#,
                ),
                make(
                    "kit-bold",
                    r#"<path stroke-width="2" d="M7 5h6a3.5 3.5 0 0 1 0 7H7z"/><path stroke-width="2" d="M7 12h7a3.5 3.5 0 0 1 0 7H7z"/>"#,
                ),
                make(
                    "kit-italic",
                    r#"<path d="M10 5h8"/><path d="M6 19h8"/><path d="M14.5 5l-5 14"/>"#,
                ),
                make(
                    "kit-strike",
                    r#"<path d="M4 12h16"/><path d="M16.5 7.5C16 6 14.3 5 12 5c-2.8 0-4.5 1.4-4.5 3.2 0 1.4.9 2.3 2.6 2.8"/><path d="M8 16.5C8.6 18 10.2 19 12.3 19c2.8 0 4.7-1.4 4.7-3.3 0-.7-.2-1.2-.6-1.7"/>"#,
                ),
                make(
                    "kit-heading",
                    r#"<path d="M6 5v14"/><path d="M18 5v14"/><path d="M6 12h12"/>"#,
                ),
                make(
                    "kit-quote",
                    r#"<path d="M5 18c2.5-1 4-3 4-6V8H5v4h4"/><path d="M15 18c2.5-1 4-3 4-6V8h-4v4h4"/>"#,
                ),
                make(
                    "kit-list-bullet",
                    r#"<path d="M9 6h11"/><path d="M9 12h11"/><path d="M9 18h11"/><circle cx="4.5" cy="6" r=".75"/><circle cx="4.5" cy="12" r=".75"/><circle cx="4.5" cy="18" r=".75"/>"#,
                ),
                make(
                    "kit-list-ordered",
                    r#"<path d="M10 6h10"/><path d="M10 12h10"/><path d="M10 18h10"/><path d="M4 5l1.5-1v5"/><path d="M4 14.5c0-.8.7-1.5 1.5-1.5S7 13.6 7 14.4c0 1.4-3 2.1-3 3.6h3"/>"#,
                ),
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
