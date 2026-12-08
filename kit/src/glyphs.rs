//! Icons the kit's modules draw that the built-in set does not have, drawn the way the built-ins
//! are: 24 by 24, 1.5 px round strokes.

use std::sync::LazyLock;

use weft::Icon;

/// A kit icon; [`Glyph::icon`] is its drawing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Glyph {
    /// Two chain links: a link to something.
    Link,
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
            vec![make(
                "kit-link",
                r#"<path d="M10 14a4 4 0 0 0 5.66 0l3-3a4 4 0 0 0-5.66-5.66l-1 1"/><path d="M14 10a4 4 0 0 0-5.66 0l-3 3a4 4 0 0 0 5.66 5.66l1-1"/>"#,
            )]
        });
        SET[self as usize].clone()
    }
}

impl From<Glyph> for Icon {
    fn from(g: Glyph) -> Icon {
        g.icon()
    }
}
