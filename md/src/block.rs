//! What a block of Markdown is once parsed: the blocks a document is made of, with their text
//! in runs of one look each. A block is plain data, parsed once and kept; the elements are
//! made from it (see `view`).

use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use pulldown_cmark::{
    Alignment, BlockQuoteKind, BrokenLink, CodeBlockKind, CowStr, Event, HeadingLevel, LinkType,
    Options, Parser, Tag, TagEnd,
};

use crate::highlight::{Lang, Run as Colour};

/// How deep lists and quotes may nest before what is deeper is drawn flat, in the block that
/// holds it.
pub const MAX_DEPTH: usize = 32;
/// Largest Markdown source accepted in a single document (16 MiB).
pub const MAX_SOURCE_BYTES: usize = 16 * 1024 * 1024;
/// Maximum number of top-level blocks parsed from one source slice.
pub const MAX_BLOCKS: usize = 250_000;
/// Maximum number of table cells parsed in a single table.
pub const MAX_TABLE_CELLS: usize = 20_000;
/// Maximum number of link reference definitions retained per document.
pub const MAX_REFS: usize = 4_096;

pub const BOLD: u16 = 1;
pub const ITALIC: u16 = 2;
pub const STRIKE: u16 = 4;
pub const CODE: u16 = 8;
/// A picture: its description stands for it unless the app shows the picture.
pub const IMAGE: u16 = 16;
/// A formula written in line (`$x^2$`): set in the serif, with the signs Unicode has.
pub const MATH: u16 = 32;
/// A footnote's mark: its label, small and raised, in the colour of a link and not a link.
pub const FOOTNOTE: u16 = 64;
/// How faint the run is while it steps in (`reveal`): 0 whole, 1 to 3 a quarter to three
/// quarters of its colour. Set only on a copy made to be drawn, never on the parsed block.
pub const FADE: u16 = 0b11 << FADE_SHIFT;
pub const FADE_SHIFT: u32 = 8;

/// Some text that looks one way.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub text: String,
    pub flags: u16,
    pub link: Option<Rc<str>>,
}

/// A line of the paragraph's width: where text in a table's column sits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Start,
    Center,
    End,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// `Some` for an item of a task list: whether it is done.
    pub task: Option<bool>,
    /// Where the `[ ]` or `[x]` of a task is, in bytes from the start of the top-level block.
    pub task_at: Option<Range<usize>>,
    pub blocks: Vec<Block>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CodeBlock {
    /// The language as the fence names it, for the label; empty for none.
    pub label: String,
    pub lang: Option<Lang>,
    pub text: String,
    /// The coloured runs of `text`; the gaps between are plain.
    pub runs: Vec<Colour>,
}

pub type Cell = Vec<Run>;

#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub aligns: Vec<Align>,
    pub head: Vec<Cell>,
    pub rows: Vec<Vec<Cell>>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    Para(Vec<Run>),
    Heading(u8, Vec<Run>),
    Quote(Vec<Block>),
    /// A quote that begins with `[!NOTE]`, `[!TIP]`, `[!IMPORTANT]`, `[!WARNING]` or
    /// `[!CAUTION]`: a panel with a mark and a name, and the blocks of the quote.
    Callout(Callout, Vec<Block>),
    /// The text of a footnote (`[^1]: ...`), under the label it is named by.
    Footnote(String, Vec<Block>),
    List {
        start: Option<u64>,
        tight: bool,
        items: Vec<Item>,
    },
    Code(CodeBlock),
    Rule,
    Table(Table),
    /// Shown as it is written; never interpreted.
    Html(String),
    /// A paragraph of one picture and nothing else.
    Image(ImageBlock),
    /// A formula of its own (`$$ ... $$`), as it is written in TeX.
    Math(String),
    /// A fenced `mermaid` block that is a diagram this reads, with the text it was made from.
    Diagram(DiagramBlock),
}

/// The kinds of callout (also called an admonition).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Callout {
    Note,
    Tip,
    Important,
    Warning,
    Caution,
}

impl Callout {
    fn of(kind: BlockQuoteKind) -> Callout {
        match kind {
            BlockQuoteKind::Note => Callout::Note,
            BlockQuoteKind::Tip => Callout::Tip,
            BlockQuoteKind::Important => Callout::Important,
            BlockQuoteKind::Warning => Callout::Warning,
            BlockQuoteKind::Caution => Callout::Caution,
        }
    }
}

/// What a footnote's label is written as: a number in small raised digits, any other label in
/// brackets.
pub fn footnote_mark(label: &str) -> String {
    if !label.is_empty() && label.chars().all(|c| c.is_ascii_digit()) {
        label
            .chars()
            .map(|c| ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'][(c as u8 - b'0') as usize])
            .collect()
    } else {
        format!("[{label}]")
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DiagramBlock {
    pub diagram: crate::diagram::Diagram,
    pub source: String,
}

/// A picture that is a paragraph of its own: the app may show it (`Markdown::on_image`), and
/// where it does not, its description stands for it.
#[derive(Clone, Debug, PartialEq)]
pub struct ImageBlock {
    /// What the picture is of, as the text of the link says; empty for none.
    pub alt: String,
    /// The address as it is written.
    pub src: Rc<str>,
    /// The address of the link that holds the picture, if one does.
    pub link: Option<Rc<str>>,
    /// The stand-in paragraph.
    pub fallback: Vec<Run>,
}

/// The link definitions (`[name]: address`) the blocks before this one made, which a
/// reference link in it may use.
#[derive(Clone, Debug, Default)]
pub struct Refs(pub HashMap<String, String>);

impl Refs {
    fn key(name: &str) -> String {
        name.split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
    }
}

/// What colours a block of code: the language and the text go in, the runs come out. It is
/// asked for each block of code in the order they are read.
pub type Colourer<'a> = dyn FnMut(Option<Lang>, &str) -> Vec<Colour> + 'a;

/// A link definition (`[name]: address`) that was read.
pub struct Def {
    key: String,
    dest: String,
    /// Where it ends in the text.
    pub end: usize,
}

impl Refs {
    /// Keeps a definition. The first of a name is the one that counts.
    pub fn add(&mut self, def: Def) {
        if self.0.len() < MAX_REFS {
            self.0.entry(def.key).or_insert(def.dest);
        }
    }
}

/// Parses `src` into its top-level blocks, with the byte range each has in it, and the link
/// definitions in it. `refs` has the definitions of the text before `src`.
///
/// With `soft_breaks`, a line break inside a paragraph is a line break of the text; without, a
/// space, as CommonMark has it.
pub fn parse(
    src: &str,
    refs: &Refs,
    colour: &mut Colourer<'_>,
    soft_breaks: bool,
) -> (Vec<(Range<usize>, Block)>, Vec<Def>) {
    let src = clamp_utf8(src, MAX_SOURCE_BYTES);
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_MATH
        | Options::ENABLE_GFM
        | Options::ENABLE_FOOTNOTES;
    let links = resolver(refs, src.len());
    let parser = Parser::new_with_broken_link_callback(src, options, Some(links));
    let mut b = Builder::new(colour, soft_breaks, src);
    let mut iter = parser.into_offset_iter();
    for (event, range) in iter.by_ref() {
        if b.top.len() >= MAX_BLOCKS {
            break;
        }
        b.event(event, range);
    }
    let defs = iter
        .reference_definitions()
        .iter()
        .take(MAX_REFS)
        .map(|(label, def)| Def {
            key: Refs::key(label),
            dest: def.dest.to_string(),
            end: def.span.end,
        })
        .collect();
    (b.finish(), defs)
}

/// Truncates `s` to at most `max_bytes` on a valid UTF-8 character boundary.
pub(crate) fn clamp_utf8(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

/// Whether the source of a fenced block ends with the line that closes the fence: the same mark,
/// at least as long as the one that opened it.
fn fence_closed(block: &str) -> bool {
    let block = block.trim_end();
    let Some(first) = block.lines().next() else {
        return false;
    };
    let Some(at) = first.find(['`', '~']) else {
        return false;
    };
    let mark = first.as_bytes()[at];
    let open = first[at..].bytes().take_while(|&b| b == mark).count();
    if open < 3 || block.lines().count() < 2 {
        return false;
    }
    let last = block.lines().last().unwrap_or("");
    let last = last.trim_start_matches([' ', '>', '\t']);
    last.len() >= open && last.bytes().all(|b| b == mark)
}

/// How many bytes of addresses the reference links of a short text may take. A longer one may
/// take its own length, as the parser has it for the definitions it finds itself.
const MIN_ADDRESSES: usize = 100_000;

/// Finds the address of a reference link whose definition an earlier block made, for a text of
/// `len` bytes. Each link has a copy of the address, so there is an end to what they take.
fn resolver<'a>(
    known: &Refs,
    len: usize,
) -> impl FnMut(BrokenLink<'a>) -> Option<(CowStr<'a>, CowStr<'a>)> {
    let mut room = len.max(MIN_ADDRESSES);
    move |l| {
        let url = known.0.get(&Refs::key(&l.reference))?;
        // One address may be longer than the room: it is the count of them that is bounded.
        if room == 0 {
            return None;
        }
        room = room.saturating_sub(url.len());
        Some((CowStr::from(url.clone()), CowStr::from("")))
    }
}

/// The addresses of the pictures that stand alone in a block or in the blocks inside it, in the
/// order they are read.
pub fn pictures(block: &Block, out: &mut Vec<Rc<str>>) {
    match block {
        Block::Image(i) => out.push(Rc::clone(&i.src)),
        Block::Quote(blocks) | Block::Callout(_, blocks) | Block::Footnote(_, blocks) => {
            blocks.iter().for_each(|b| pictures(b, out))
        }
        Block::List { items, .. } => items
            .iter()
            .flat_map(|i| &i.blocks)
            .for_each(|b| pictures(b, out)),
        _ => {}
    }
}

/// The addresses of the links in a block or in the blocks inside it, in the order they are read
/// (an address may come more than once).
pub fn links(block: &Block, out: &mut Vec<Rc<str>>) {
    let runs = |runs: &[Run], out: &mut Vec<Rc<str>>| {
        out.extend(
            runs.iter()
                .filter(|r| r.flags & IMAGE == 0)
                .filter_map(|r| r.link.clone()),
        );
    };
    match block {
        Block::Para(r) | Block::Heading(_, r) => runs(r, out),
        Block::Quote(blocks) | Block::Callout(_, blocks) | Block::Footnote(_, blocks) => {
            blocks.iter().for_each(|b| links(b, out))
        }
        Block::List { items, .. } => items
            .iter()
            .flat_map(|i| &i.blocks)
            .for_each(|b| links(b, out)),
        Block::Table(t) => {
            for cell in t.head.iter().chain(t.rows.iter().flatten()) {
                runs(cell, out);
            }
        }
        _ => {}
    }
}

/// Moves the places that blocks inside this one name from the start of the text to the start of
/// the block.
fn rebase(block: &mut Block, start: usize) {
    match block {
        Block::Quote(blocks) | Block::Callout(_, blocks) | Block::Footnote(_, blocks) => {
            blocks.iter_mut().for_each(|b| rebase(b, start))
        }
        Block::List { items, .. } => {
            for item in items {
                if let Some(at) = &mut item.task_at {
                    *at = at.start.saturating_sub(start)..at.end.saturating_sub(start);
                }
                item.blocks.iter_mut().for_each(|b| rebase(b, start));
            }
        }
        _ => {}
    }
}

/// The blocks being made: each container is a frame until it ends.
enum Frame {
    Quote(Option<Callout>, Vec<Block>),
    Footnote(String, Vec<Block>),
    List {
        start: Option<u64>,
        loose: bool,
        items: Vec<Item>,
    },
    Item {
        task: Option<bool>,
        task_at: Option<Range<usize>>,
        blocks: Vec<Block>,
    },
}

type TableBuilder = (Vec<Align>, Vec<Cell>, Vec<Vec<Cell>>);

struct Builder<'c, 'f> {
    top: Vec<(Range<usize>, Block)>,
    frames: Vec<Frame>,
    /// Containers entered past `MAX_DEPTH`, which are not made.
    flat: usize,
    /// How deep the events are, to know where a top-level block starts and ends.
    depth: usize,
    /// The range of the top-level block being made.
    cur: Range<usize>,
    inline: Vec<Run>,
    flags: [u32; 3],
    links: Vec<Rc<str>>,
    image: Option<(String, Rc<str>, usize)>,
    /// The pictures of the paragraph being made: what each says, where it is, and the link
    /// that holds it.
    images: Vec<(String, Rc<str>, Option<Rc<str>>)>,
    heading: Option<u8>,
    code: Option<(String, Option<Lang>, String)>,
    html: Option<String>,
    table: Option<TableBuilder>,
    table_cells: usize,
    row: Vec<Cell>,
    in_head: bool,
    soft_breaks: bool,
    src: &'c str,
    /// The fenced block being read has its closing line.
    code_closed: bool,
    /// The paragraph being made has had a formula of its own taken out of it.
    split: bool,
    colour: &'c mut Colourer<'f>,
}

impl<'c, 'f> Builder<'c, 'f> {
    fn new(colour: &'c mut Colourer<'f>, soft_breaks: bool, src: &'c str) -> Builder<'c, 'f> {
        Builder {
            top: Vec::new(),
            frames: Vec::new(),
            flat: 0,
            depth: 0,
            cur: 0..0,
            split: false,
            src,
            code_closed: false,
            inline: Vec::new(),
            flags: [0; 3],
            links: Vec::new(),
            image: None,
            images: Vec::new(),
            heading: None,
            code: None,
            html: None,
            table: None,
            table_cells: 0,
            row: Vec::new(),
            in_head: false,
            soft_breaks,
            colour,
        }
    }

    fn finish(mut self) -> Vec<(Range<usize>, Block)> {
        self.flush();
        // What a task says of its place is from the start of its block, which is where the
        // block is kept from (the block is not moved: the text before it is not touched).
        for (range, block) in &mut self.top {
            rebase(block, range.start);
        }
        self.top
    }

    fn style(&self) -> u16 {
        let mut f = 0;
        if self.flags[0] > 0 {
            f |= BOLD;
        }
        if self.flags[1] > 0 {
            f |= ITALIC;
        }
        if self.flags[2] > 0 {
            f |= STRIKE;
        }
        f
    }

    fn text(&mut self, s: &str, extra: u16) {
        if s.is_empty() {
            return;
        }
        let flags = self.style() | extra;
        let link = self.links.last().cloned();
        if let Some(last) = self.inline.last_mut()
            && last.flags == flags
            && last.link == link
        {
            last.text.push_str(s);
            return;
        }
        self.inline.push(Run {
            text: s.to_string(),
            flags,
            link,
        });
    }

    /// Puts a finished block where it goes: into the container being made, or the document.
    fn put(&mut self, block: Block) {
        match self.frames.last_mut() {
            Some(Frame::Quote(_, blocks))
            | Some(Frame::Footnote(_, blocks))
            | Some(Frame::Item { blocks, .. }) => blocks.push(block),
            Some(Frame::List { .. }) => {
                // A block straight in a list, which only a flattened item leaves; it is an
                // item of its own.
                if let Some(Frame::List { items, .. }) = self.frames.last_mut() {
                    items.push(Item {
                        task: None,
                        task_at: None,
                        blocks: vec![block],
                    });
                }
            }
            None => self.top.push((self.cur.clone(), block)),
        }
    }

    /// Text that was not in a paragraph (an item of a tight list) becomes one.
    fn flush(&mut self) {
        if self.inline.is_empty() || self.heading.is_some() || self.table.is_some() {
            return;
        }
        self.images.clear();
        let runs = std::mem::take(&mut self.inline);
        self.put(Block::Para(runs));
    }

    fn container(&mut self) -> bool {
        if self.frames.len() >= MAX_DEPTH {
            self.flat += 1;
            return false;
        }
        true
    }

    fn push_math_inline(&mut self, t: &str) {
        if let Some((alt, _, _)) = &mut self.image {
            match crate::math::inline(t) {
                Some(pieces) => {
                    for (text, _) in pieces {
                        alt.push_str(&text);
                    }
                }
                None => alt.push_str(t),
            }
        } else {
            match crate::math::inline(t) {
                Some(pieces) => {
                    for (text, italic) in pieces {
                        self.text(&text, MATH | if italic { ITALIC } else { 0 });
                    }
                }
                None => self.text(t, 0),
            }
        }
    }

    fn event(&mut self, event: Event<'_>, range: Range<usize>) {
        match event {
            Event::Start(tag) => self.start(tag, range),
            Event::End(tag) => self.end_tag(tag),
            Event::Text(t) => {
                if let Some((_, _, code)) = &mut self.code {
                    code.push_str(&t);
                } else if let Some(html) = &mut self.html {
                    html.push_str(&t);
                } else if let Some((alt, _, _)) = &mut self.image {
                    alt.push_str(&t);
                } else {
                    self.text(&t, 0);
                }
            }
            Event::Code(t) => {
                if let Some((alt, _, _)) = &mut self.image {
                    alt.push_str(&t);
                } else {
                    self.text(&t, CODE);
                }
            }
            Event::Html(t) => {
                if let Some(html) = &mut self.html {
                    html.push_str(&t);
                } else if let Some((alt, _, _)) = &mut self.image {
                    alt.push_str(&t);
                } else {
                    self.text(&t, 0);
                }
            }
            Event::InlineHtml(t) => {
                if let Some((alt, _, _)) = &mut self.image {
                    alt.push_str(&t);
                } else {
                    self.text(&t, 0);
                }
            }
            Event::SoftBreak => {
                if let Some((alt, _, _)) = &mut self.image {
                    alt.push(' ');
                } else {
                    self.text(if self.soft_breaks { "\n" } else { " " }, 0);
                }
            }
            Event::HardBreak => {
                if let Some((alt, _, _)) = &mut self.image {
                    alt.push(' ');
                } else {
                    self.text("\n", 0);
                }
            }
            Event::Rule => {
                self.flush();
                if self.depth == 0 {
                    self.cur = range;
                }
                self.put(Block::Rule);
            }
            Event::TaskListMarker(done) => {
                if let Some(Frame::Item { task, task_at, .. }) = self.frames.last_mut() {
                    *task = Some(done);
                    *task_at = Some(range);
                }
            }
            // A closing `$` that a digit follows does not close: `$5-$10` is two prices.
            Event::InlineMath(_)
                if self
                    .src
                    .get(range.end..)
                    .is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit()))
                    && self.src.get(range.clone()).is_some() =>
            {
                let source = self.src[range.clone()].to_string();
                if let Some((alt, _, _)) = &mut self.image {
                    alt.push_str(&source);
                } else {
                    self.text(&source, 0);
                }
            }
            Event::InlineMath(t) => self.push_math_inline(&t),
            Event::DisplayMath(t) => {
                if self.code.is_some()
                    || self.html.is_some()
                    || self.image.is_some()
                    || self.heading.is_some()
                    || self.table.is_some()
                {
                    // Where a block cannot be, the formula is a line of text.
                    self.push_math_inline(&t);
                } else {
                    // Trim whitespace around a split formula so each paragraph piece stands alone.
                    if self.split
                        && let Some(first) = self.inline.first_mut()
                    {
                        first.text = first.text.trim_start().to_string();
                    }
                    if let Some(last) = self.inline.last_mut() {
                        last.text.truncate(last.text.trim_end().len());
                    }
                    self.inline.retain(|r| !r.text.is_empty());
                    if self.frames.is_empty() {
                        if self.depth == 0 {
                            self.flush();
                            self.split = true;
                            self.cur = range;
                            self.put(Block::Math(t.trim().to_string()));
                        } else {
                            let para_end = self.cur.end.max(range.end);
                            let math_start = range.start.clamp(self.cur.start, para_end);
                            let math_end = range.end.clamp(math_start, para_end);
                            self.cur.end = math_start;
                            self.flush();
                            self.split = true;
                            self.cur = math_start..math_end;
                            self.put(Block::Math(t.trim().to_string()));
                            let tail = self.src.get(math_end..para_end).unwrap_or("");
                            let lead = tail.len() - tail.trim_start().len();
                            self.cur = (math_end + lead)..para_end;
                        }
                    } else {
                        self.flush();
                        self.split = true;
                        self.put(Block::Math(t.trim().to_string()));
                    }
                }
            }
            Event::FootnoteReference(t) => {
                let mark = footnote_mark(&t);
                if let Some((alt, _, _)) = &mut self.image {
                    alt.push_str(&mark);
                } else {
                    self.text(&mark, FOOTNOTE);
                }
            }
        }
    }

    fn start(&mut self, tag: Tag<'_>, range: Range<usize>) {
        if self.depth == 0 {
            self.cur = range.clone();
        }
        self.depth += 1;
        match tag {
            Tag::Paragraph => {
                self.flush();
                self.images.clear();
                self.split = false;
            }
            Tag::Heading { level, .. } => {
                self.flush();
                self.heading = Some(match level {
                    HeadingLevel::H1 => 1,
                    HeadingLevel::H2 => 2,
                    HeadingLevel::H3 => 3,
                    HeadingLevel::H4 => 4,
                    HeadingLevel::H5 => 5,
                    HeadingLevel::H6 => 6,
                });
            }
            Tag::BlockQuote(kind) => {
                self.flush();
                if self.container() {
                    self.frames
                        .push(Frame::Quote(kind.map(Callout::of), Vec::new()));
                }
            }
            Tag::CodeBlock(kind) => {
                self.flush();
                let label = match kind {
                    CodeBlockKind::Fenced(info) => {
                        info.split_whitespace().next().unwrap_or("").to_string()
                    }
                    CodeBlockKind::Indented => String::new(),
                };
                let lang = Lang::from_name(&label);
                self.code_closed = self.src.get(range.clone()).is_some_and(fence_closed);
                self.code = Some((label, lang, String::new()));
            }
            Tag::HtmlBlock => {
                self.flush();
                self.html = Some(String::new());
            }
            Tag::List(start) => {
                self.flush();
                if self.container() {
                    self.frames.push(Frame::List {
                        start,
                        loose: false,
                        items: Vec::new(),
                    });
                }
            }
            Tag::Item => {
                self.flush();
                if self.container() {
                    self.frames.push(Frame::Item {
                        task: None,
                        task_at: None,
                        blocks: Vec::new(),
                    });
                }
            }
            Tag::Table(aligns) => {
                self.flush();
                let aligns = aligns
                    .iter()
                    .map(|a| match a {
                        Alignment::Center => Align::Center,
                        Alignment::Right => Align::End,
                        _ => Align::Start,
                    })
                    .collect();
                self.table = Some((aligns, Vec::new(), Vec::new()));
                self.table_cells = 0;
            }
            Tag::TableHead => {
                self.in_head = true;
                self.row.clear();
            }
            Tag::TableRow => self.row.clear(),
            Tag::TableCell => self.inline.clear(),
            Tag::Emphasis => self.flags[1] += 1,
            Tag::Strong => self.flags[0] += 1,
            Tag::Strikethrough => self.flags[2] += 1,
            Tag::Link {
                dest_url,
                link_type,
                ..
            } => {
                let url = if matches!(link_type, LinkType::Email) {
                    format!("mailto:{dest_url}")
                } else {
                    dest_url.to_string()
                };
                self.links.push(Rc::from(url));
            }
            Tag::Image { dest_url, .. } => {
                if let Some((_, _, depth)) = &mut self.image {
                    *depth += 1;
                } else {
                    self.image = Some((String::new(), Rc::from(dest_url.as_ref()), 0));
                }
            }
            Tag::FootnoteDefinition(label) => {
                self.flush();
                if self.container() {
                    self.frames
                        .push(Frame::Footnote(label.to_string(), Vec::new()));
                }
            }
            Tag::DefinitionList
            | Tag::DefinitionListTitle
            | Tag::DefinitionListDefinition
            | Tag::MetadataBlock(_)
            | Tag::Superscript
            | Tag::Subscript => {}
        }
    }

    fn end_tag(&mut self, tag: TagEnd) {
        self.depth = self.depth.saturating_sub(1);
        match tag {
            TagEnd::Paragraph => {
                let mut runs = std::mem::take(&mut self.inline);
                if std::mem::take(&mut self.split) {
                    // What follows a formula of its own starts a line of its own.
                    if let Some(first) = runs.first_mut() {
                        first.text = first.text.trim_start().to_string();
                    }
                    runs.retain(|r| !r.text.is_empty());
                    if runs.is_empty() {
                        return;
                    }
                }
                if let Some(Frame::Item { .. }) = self.frames.last()
                    && let Some(Frame::List { loose, .. }) = self
                        .frames
                        .len()
                        .checked_sub(2)
                        .and_then(|i| self.frames.get_mut(i))
                {
                    *loose = true;
                }
                let images = std::mem::take(&mut self.images);
                match (runs.as_slice(), images.as_slice()) {
                    ([run], [(alt, src, link)]) if run.flags & IMAGE != 0 => {
                        self.put(Block::Image(ImageBlock {
                            alt: alt.clone(),
                            src: Rc::clone(src),
                            link: link.clone(),
                            fallback: runs,
                        }));
                    }
                    _ => self.put(Block::Para(runs)),
                }
            }
            TagEnd::Heading(_) => {
                let level = self.heading.take().unwrap_or(1);
                let runs = std::mem::take(&mut self.inline);
                self.put(Block::Heading(level, runs));
            }
            TagEnd::BlockQuote(_) => {
                self.flush();
                if self.flat > 0 {
                    self.flat -= 1;
                } else if let Some(Frame::Quote(kind, blocks)) = self.frames.pop() {
                    self.put(match kind {
                        Some(kind) => Block::Callout(kind, blocks),
                        None => Block::Quote(blocks),
                    });
                }
            }
            TagEnd::FootnoteDefinition => {
                self.flush();
                if self.flat > 0 {
                    self.flat -= 1;
                } else if let Some(Frame::Footnote(label, blocks)) = self.frames.pop() {
                    self.put(Block::Footnote(label, blocks));
                }
            }
            TagEnd::CodeBlock => {
                if let Some((label, lang, mut text)) = self.code.take() {
                    // The newline that ends the last line is not part of the code.
                    if text.ends_with('\n') {
                        text.pop();
                    }
                    let runs = (self.colour)(lang, &text);
                    // A fence that has its closing line and holds a diagram that is read.
                    if self.code_closed
                        && label.eq_ignore_ascii_case("mermaid")
                        && let Some(diagram) = crate::diagram::parse(&text)
                    {
                        self.put(Block::Diagram(DiagramBlock {
                            diagram,
                            source: text,
                        }));
                        return;
                    }
                    self.put(Block::Code(CodeBlock {
                        label,
                        lang,
                        text,
                        runs,
                    }));
                }
            }
            TagEnd::HtmlBlock => {
                if let Some(html) = self.html.take() {
                    self.put(Block::Html(html.trim_end().to_string()));
                }
            }
            TagEnd::List(_) => {
                if self.flat > 0 {
                    self.flat -= 1;
                } else if let Some(Frame::List {
                    start,
                    loose,
                    items,
                }) = self.frames.pop()
                {
                    self.put(Block::List {
                        start,
                        tight: !loose,
                        items,
                    });
                }
            }
            TagEnd::Item => {
                self.flush();
                if self.flat > 0 {
                    self.flat -= 1;
                } else if let Some(Frame::Item {
                    task,
                    task_at,
                    blocks,
                }) = self.frames.pop()
                    && let Some(Frame::List { items, .. }) = self.frames.last_mut()
                {
                    items.push(Item {
                        task,
                        task_at,
                        blocks,
                    });
                }
            }
            TagEnd::Table => {
                if let Some((aligns, head, rows)) = self.table.take() {
                    self.put(Block::Table(Table { aligns, head, rows }));
                }
            }
            TagEnd::TableHead => {
                self.in_head = false;
                if let Some((_, head, _)) = &mut self.table {
                    *head = std::mem::take(&mut self.row);
                }
            }
            TagEnd::TableRow => {
                let row = std::mem::take(&mut self.row);
                if !row.is_empty()
                    && let Some((_, _, rows)) = &mut self.table
                {
                    rows.push(row);
                }
            }
            TagEnd::TableCell => {
                let cell = std::mem::take(&mut self.inline);
                if self.table_cells < MAX_TABLE_CELLS {
                    self.table_cells += 1;
                    self.row.push(cell);
                }
            }
            TagEnd::Emphasis => self.flags[1] = self.flags[1].saturating_sub(1),
            TagEnd::Strong => self.flags[0] = self.flags[0].saturating_sub(1),
            TagEnd::Strikethrough => self.flags[2] = self.flags[2].saturating_sub(1),
            TagEnd::Link => {
                self.links.pop();
            }
            TagEnd::Image => {
                if let Some((_, _, depth)) = &mut self.image
                    && *depth > 0
                {
                    *depth -= 1;
                    return;
                }
                if let Some((alt, url, _)) = self.image.take() {
                    // The run holds the description; what it is shown as is the view's.
                    let label = alt.trim().to_string();
                    self.images.push((
                        alt.trim().to_string(),
                        Rc::clone(&url),
                        self.links.last().cloned(),
                    ));
                    let own = self.links.is_empty();
                    if own {
                        self.links.push(url);
                    }
                    // A run of its own, empty when the picture has no description: two
                    // pictures in a row are two stand-ins.
                    let run = Run {
                        text: label,
                        flags: self.style() | IMAGE,
                        link: self.links.last().cloned(),
                    };
                    self.inline.push(run);
                    if own {
                        self.links.pop();
                    }
                }
            }
            TagEnd::DefinitionList
            | TagEnd::DefinitionListTitle
            | TagEnd::DefinitionListDefinition
            | TagEnd::MetadataBlock(_)
            | TagEnd::Superscript
            | TagEnd::Subscript => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_blocks(src: &str, soft_breaks: bool) -> Vec<(Range<usize>, Block)> {
        let mut colour = |_: Option<Lang>, _: &str| Vec::new();
        parse(src, &Refs::default(), &mut colour, soft_breaks).0
    }

    #[test]
    fn rule_records_its_own_source_span() {
        let src = "Hello\n\n---\n\nWorld";
        let blocks = parse_blocks(src, false);
        assert_eq!(blocks.len(), 3);
        assert!(matches!(blocks[0].1, Block::Para(_)));
        assert_eq!(src[blocks[0].0.clone()].trim_end(), "Hello");
        assert!(matches!(blocks[1].1, Block::Rule));
        assert_eq!(src[blocks[1].0.clone()].trim_end(), "---");
        assert!(matches!(blocks[2].1, Block::Para(_)));
        assert_eq!(src[blocks[2].0.clone()].trim_end(), "World");

        let leading = "---\n\nWorld";
        let blocks = parse_blocks(leading, false);
        assert_eq!(blocks.len(), 2);
        assert!(matches!(blocks[0].1, Block::Rule));
        assert_eq!(leading[blocks[0].0.clone()].trim_end(), "---");
        assert!(matches!(blocks[1].1, Block::Para(_)));
        assert_eq!(leading[blocks[1].0.clone()].trim_end(), "World");
    }

    #[test]
    fn display_math_splits_top_level_paragraph_with_disjoint_utf8_spans() {
        for src in [
            "Before\n$$x^2$$\nAfter",
            "Before $$x^2$$ After",
            "é\n$$x^2$$\n日",
        ] {
            let blocks = parse_blocks(src, false);
            assert_eq!(blocks.len(), 3, "{src:?}: {blocks:?}");
            assert!(matches!(blocks[0].1, Block::Para(_)));
            assert_eq!(blocks[1].1, Block::Math("x^2".into()));
            assert!(matches!(blocks[2].1, Block::Para(_)));
            for (range, _) in &blocks {
                assert!(range.start <= range.end, "{src:?}: {range:?}");
                assert!(src.is_char_boundary(range.start), "{src:?}: {range:?}");
                assert!(src.is_char_boundary(range.end), "{src:?}: {range:?}");
            }
            assert!(blocks[0].0.end <= blocks[1].0.start, "{blocks:?}");
            assert!(blocks[1].0.end <= blocks[2].0.start, "{blocks:?}");
            assert_eq!(&src[blocks[1].0.clone()], "$$x^2$$");
        }
        let multi = "A $$x^2$$ B $$y^2$$ C";
        let blocks = parse_blocks(multi, false);
        assert_eq!(blocks.len(), 5, "{blocks:?}");
        assert_eq!(multi[blocks[0].0.clone()].trim(), "A");
        assert_eq!(&multi[blocks[1].0.clone()], "$$x^2$$");
        assert_eq!(multi[blocks[2].0.clone()].trim(), "B");
        assert_eq!(&multi[blocks[3].0.clone()], "$$y^2$$");
        assert_eq!(multi[blocks[4].0.clone()].trim(), "C");
    }

    #[test]
    fn links_to_an_earlier_definition_take_no_more_than_the_length_of_the_text() {
        let mut refs = Refs::default();
        refs.add(Def {
            key: "d".into(),
            dest: "x".repeat(40_000),
            end: 0,
        });
        let mut colour = |_: Option<Lang>, _: &str| Vec::new();
        let (blocks, _) = parse(&"[d] ".repeat(1_000), &refs, &mut colour, false);
        let mut urls = Vec::new();
        links(&blocks[0].1, &mut urls);
        // The room for 100,000 bytes, and the one that takes the last of it.
        assert_eq!(urls.len(), 3);
    }

    #[test]
    fn image_alt_text_routes_breaks_and_rich_inlines_into_standalone_image() {
        let cases = [
            ("![a\nb](https://example.org/x.png)", "a b", false),
            ("![a\nb](https://example.org/x.png)", "a b", true),
            ("![a\\\nb](https://example.org/x.png)", "a b", false),
            ("![a  \nb](https://example.org/x.png)", "a b", false),
            ("![plot $x^2$](https://example.org/x.png)", "plot x²", false),
            (
                "![costs $5-$10](https://example.org/x.png)",
                "costs $5-$10",
                false,
            ),
            (
                "![formula $$x^2$$](https://example.org/x.png)",
                "formula x²",
                false,
            ),
            (
                "![a<span>b</span>c](https://example.org/x.png)",
                "a<span>b</span>c",
                false,
            ),
            (
                "![outer ![inner](https://example.org/b.png)](https://example.org/x.png)",
                "outer inner",
                false,
            ),
        ];
        for (src, want_alt, soft_breaks) in cases {
            let blocks = parse_blocks(src, soft_breaks);
            assert_eq!(blocks.len(), 1, "{src:?} (soft_breaks={soft_breaks})");
            match &blocks[0].1 {
                Block::Image(img) => {
                    assert_eq!(img.alt, want_alt, "{src:?}");
                    assert_eq!(&*img.src, "https://example.org/x.png", "{src:?}");
                }
                other => panic!("expected Block::Image for {src:?}, got {other:?}"),
            }
        }

        // Direct Builder check for Event::FootnoteReference inside Tag::Image.
        let mut colour = |_: Option<Lang>, _: &str| Vec::new();
        let src = "![note[^1]](https://example.org/x.png)";
        let mut b = Builder::new(&mut colour, false, src);
        b.event(Event::Start(Tag::Paragraph), 0..src.len());
        b.event(
            Event::Start(Tag::Image {
                link_type: LinkType::Inline,
                dest_url: CowStr::from("https://example.org/x.png"),
                title: CowStr::from(""),
                id: CowStr::from(""),
            }),
            0..src.len(),
        );
        b.event(Event::Text(CowStr::from("note")), 2..6);
        b.event(Event::FootnoteReference(CowStr::from("1")), 6..10);
        b.event(Event::End(TagEnd::Image), 0..src.len());
        b.event(Event::End(TagEnd::Paragraph), 0..src.len());
        let blocks = b.finish();
        assert_eq!(blocks.len(), 1, "{blocks:?}");
        match &blocks[0].1 {
            Block::Image(img) => {
                assert_eq!(img.alt, "note¹");
                assert_eq!(&*img.src, "https://example.org/x.png");
            }
            other => panic!("expected Block::Image for footnote alt, got {other:?}"),
        }
    }
}
