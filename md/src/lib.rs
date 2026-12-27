//! Markdown as elements.
//!
//! A [`Markdown`] is the document of one message. The app keeps it in its state and adds to it
//! as a reply streams (`push_str`); its `view` returns a column of blocks. A block that is
//! finished was parsed once and is kept: its elements are built through `weft::memo`, so they
//! are not built, laid out or shaped again. Only the last block, the one still open, is parsed
//! again when text arrives, after the marks it has not closed yet are drawn closed (`repair`).
//!
//! Headings, paragraphs, lists (nested, numbered, tasks), quotes, code (coloured by language,
//! with a strip that names it and copies it), rules, tables (columns sized from their text),
//! pictures (a labelled stand-in, or the picture itself when the app's `on_image` allows the
//! address; nothing is fetched here) and HTML (shown as written, or, for a block that is one
//! `<Name …/>` component, drawn by the app's `on_component`: MDX) are blocks;
//! emphasis, strong, strike, inline code, links and line breaks are runs of a paragraph, laid
//! out by `weft::rich`. A link calls the `on_link` the app set. What it all looks like comes
//! from the theme's tokens (`prose`, `code` and the colours); `Markdown::style` chooses between a
//! few looks (a bar or a soft quote, code with or without a line and a strip, a ruled or an open table),
//! and `Markdown::prose` draws one message with prose tokens of its own.
//!
//! Code is coloured by more than eighty languages, from a single table (`highlight::Lang::ALL`);
//! a name that is not in it stays plain. `$...$` and `$$...$$` are maths: a small subset of TeX,
//! a formula of its own drawn from boxes, rules and small pictures, one in a line written as the
//! text of the line. A closed diagram fence with a supported flow, sequence, state, class, relationship, pie,
//! gantt or timeline form is drawn as elements (and, while it is open or when it is not understood, it is the code block
//! it was). For long replies, `readable_width` caps prose (code and tables keep the whole
//! width), `soft_breaks` draws a line break as one, `break_words` decides what a word longer
//! than a line does, `on_task` with `toggle_task` ticks a box in the text, and `on_link_hover`
//! reports the link under the pointer and where it is drawn. `Markdown::headings` lists the
//! headings with their anchors (`slugify`) and keys, for a table of contents.
//!
//! The crate stays on top of the core: the core knows no parser.

#![forbid(unsafe_code)]

mod block;
mod callout;
mod code;
mod component;
mod diagram;
mod diagram_extra;
mod doc;
pub mod highlight;
mod html;
pub mod math;
mod plain;
mod repair;
mod reveal;
mod style;
mod table;
mod view;

pub use component::{Component, slugify};
pub use doc::{DocHeading, Markdown};
pub use html::{MAX_HTML_BYTES, to_html};
pub use style::{CodeHeader, MdStyle, Quote, TableRules};
pub use view::TaskToggle;
