//! A message as plain text: what copying the whole of it gives, made from the blocks alone. The
//! elements of a block say the same with `copy_after`, `copy_prefix` and `unselectable`.

use std::borrow::Cow;

use crate::block::{Block, IMAGE, Item, Run};
use crate::math;
use crate::table::grid_dims;
use crate::view::{Words, item_mark};

/// Between paragraphs, between the items of a list or the rows of a table, and between cells.
const BLANK: &str = "\n\n";
const LINE: &str = "\n";
const TAB: &str = "\t";

struct Plain<'a> {
    out: String,
    /// What goes before the next text, once there is one.
    sep: &'static str,
    /// The marks of the list items around that have no text yet, outermost first.
    marks: Vec<String>,
    words: &'a Words,
    /// Whether the app shows the picture at an address, which then has no text.
    shown: &'a dyn Fn(&str) -> bool,
}

/// The text of the blocks of a message.
pub(crate) fn plain<'b>(
    blocks: impl Iterator<Item = &'b Block>,
    words: &Words,
    shown: &dyn Fn(&str) -> bool,
) -> String {
    let mut p = Plain {
        out: String::new(),
        sep: BLANK,
        marks: Vec::new(),
        words,
        shown,
    };
    for b in blocks {
        p.block(b, 0);
    }
    p.out
}

impl Plain<'_> {
    /// Adds one text, unless there is nothing in it.
    fn text<'t>(&mut self, pieces: impl IntoIterator<Item = Cow<'t, str>>) {
        let mut pieces = pieces.into_iter().filter(|p| !p.is_empty()).peekable();
        if pieces.peek().is_none() {
            return;
        }
        if !self.out.is_empty() {
            self.out.push_str(self.sep);
        }
        self.sep = BLANK;
        self.out.extend(self.marks.drain(..));
        self.out.extend(pieces);
    }

    fn runs(&mut self, runs: &[Run]) {
        let words = self.words;
        self.text(runs.iter().map(|r| {
            if r.flags & IMAGE == 0 {
                Cow::Borrowed(r.text.as_str())
            } else {
                Cow::Owned(words.picture(&r.text))
            }
        }));
    }

    /// Says what follows the text added since `from`, when there is any.
    fn after(&mut self, from: usize, sep: &'static str) {
        if self.out.len() > from {
            self.sep = sep;
        }
    }

    /// `depth` is how many containers are around the block.
    fn block(&mut self, b: &Block, depth: usize) {
        let from = self.out.len();
        match b {
            Block::Para(runs) | Block::Heading(_, runs) => self.runs(runs),
            Block::Quote(blocks) | Block::Callout(_, blocks) | Block::Footnote(_, blocks) => {
                for b in blocks {
                    self.block(b, depth + 1);
                }
            }
            Block::List { start, items, .. } => {
                for (i, item) in items.iter().enumerate() {
                    self.item(item, item_mark(item, *start, i, depth), depth);
                }
                self.after(from, BLANK);
            }
            // Code with nothing in it is drawn as a space.
            Block::Code(c) if c.text.is_empty() => self.text([" ".into()]),
            Block::Code(c) => self.text([c.text.as_str().into()]),
            Block::Table(t) => {
                let (columns, rows) = grid_dims(t);
                for row in std::iter::once(&t.head).chain(t.rows.iter().take(rows)) {
                    for (j, cell) in row.iter().take(columns).enumerate() {
                        let from = self.out.len();
                        self.runs(cell);
                        self.after(from, if j + 1 == columns { LINE } else { TAB });
                    }
                }
                self.after(from, BLANK);
            }
            Block::Html(html) => self.text([html.as_str().into()]),
            Block::Image(i) if !(self.shown)(&i.src) => self.runs(&i.fallback),
            Block::Math(tex) if math::parse(tex).is_none() => self.text([tex.as_str().into()]),
            // Drawn, with no text in it that can be selected.
            Block::Image(_) | Block::Math(_) | Block::Diagram(_) | Block::Rule => {}
        }
    }

    fn item(&mut self, item: &Item, mark: String, depth: usize) {
        let around = self.marks.len();
        self.marks.push(mark);
        for b in &item.blocks {
            let from = self.out.len();
            self.block(b, depth + 1);
            self.after(from, LINE);
        }
        self.marks.truncate(around);
    }
}
