//! The document of one message: its source, the blocks that are finished and the one that is
//! still open.
//!
//! The source is split into top-level blocks. A block that a later block has started after is
//! finished: it was parsed once, and its elements are built through `memo` under a key that
//! stays and a version that changes only with the look (theme, options), so they are not made,
//! laid out or shaped again. The last block may still grow: when text is added, the source from
//! the start of that block is parsed again, after `repair::visible` has decided what of it is
//! shown, and nothing before it is touched.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use weft::{
    Act, Cx, El, Key, LinkHover, Picture, PictureState, Prose, Side, Theme, col, memo, overlay,
};

use crate::block::{self, Block, Item, Refs};
use crate::component::{Component, slugify};
use crate::highlight::{Highlighter, Lang, Run};
use crate::plain::plain;
use crate::repair;
use crate::reveal::{self, Reveal};
use crate::style::MdStyle;
use crate::view::{self, Ctx, LinkHandler, Opts, TaskToggle};

/// A top-level block of the message.
struct Part {
    id: u64,
    key: Key,
    block: Rc<Block>,
    /// Where the block is in the source.
    range: Range<usize>,
    /// The source at `range`, for a copy as Markdown: the element of the block has this alone,
    /// so one that is kept does not keep the whole text as it was when the block was built.
    text: Rc<str>,
    /// Changes when the block is read again.
    rev: u32,
}

/// What `Markdown::on_component` is: the window, and the component, to the element drawn for it.
type ComponentHook<S> = Rc<dyn Fn(&Cx, &Component) -> Option<El<S>>>;

/// A heading of a message (`Markdown::headings`): for a table of contents.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocHeading {
    /// 1 to 6.
    pub level: u8,
    /// Its words, without their marks.
    pub text: String,
    /// Its anchor: `slugify` of its words, with `-1`, `-2` ... after it when an earlier heading
    /// has that anchor. For a link to the heading (`HeadingLink`, a page's `#fragment`).
    pub slug: String,
    /// The key its element has, for `Act::scroll_into_view`: the key of its block, which is
    /// where the block is in the message (as every block's), so it stays while the heading's
    /// words are still coming in.
    pub key: Key,
}

/// `slugify(text)`, with `-1`, `-2` ... after it until it is unlike every slug in `seen`, and
/// put in `seen`, which has the last number that was put after each.
fn unique_slug(seen: &mut HashMap<String, usize>, text: &str) -> String {
    let base = slugify(text);
    let mut slug = base.clone();
    if let Some(&last) = seen.get(&base) {
        let mut n = last;
        while seen.contains_key(&slug) {
            n += 1;
            slug = format!("{base}-{n}");
        }
        seen.insert(base, n);
    }
    seen.insert(slug.clone(), 0);
    slug
}

/// How many of the blocks at `spans` are finished, and where the text of the rest starts: at the
/// start of a line that every one of them begins after and every finished one ends before, so a
/// block is neither read twice nor cut in two. `line_start` finds the start of the line a place
/// is in.
fn commit_point(spans: &[Range<usize>], line_start: impl Fn(usize) -> usize) -> (usize, usize) {
    let mut before = Vec::with_capacity(spans.len());
    let mut end = 0;
    for s in spans {
        before.push(end);
        end = end.max(s.end);
    }
    let mut start = usize::MAX;
    let mut line = usize::MAX;
    for split in (1..spans.len()).rev() {
        start = start.min(spans[split].start);
        // Many blocks may begin on one line: it is looked for once.
        if start < line {
            line = line_start(start);
        }
        // `start` only falls as `split` does, so no later split has a line boundary.
        if line == 0 {
            break;
        }
        if before[split] <= line {
            return (split, line);
        }
    }
    (0, 0)
}

/// Markdown that is read as it is written. `S` is the app's state (what a link's handler gets).
///
/// ```
/// use weft_md::Markdown;
///
/// let mut md: Markdown<()> = Markdown::new();
/// md.push_str("Some **bold");
/// md.push_str(" text** and a list:\n\n- one\n- two\n");
/// assert_eq!(md.blocks_parsed(), 3);
/// ```
pub struct Markdown<S> {
    src: String,
    refs: Refs,
    /// The finished blocks, kept as they are.
    done: Vec<Part>,
    /// Where the open tail starts in `src`.
    tail_start: usize,
    /// Whether the text is whole ([`Markdown::finish`]) and not a reply that may still go on.
    complete: bool,
    /// The names the open tail blocks have, or will have.
    open_ids: Vec<u64>,
    /// The blocks that may still grow.
    open: Vec<Part>,
    next_id: u64,
    /// The colours of the code blocks of the open region, kept between parses so that a block of
    /// code that grows is coloured from its new lines. In the order the blocks are read.
    hls: Vec<Option<Highlighter>>,
    blocks_parsed: u64,
    lines_highlighted: u64,
    rev: u32,
    /// A line break in a paragraph is a line break of the text, not a space.
    soft_breaks: bool,
    opts: Opts<S>,
    /// The theme the blocks were last built for, and how many looks there have been: a block is
    /// built again when it is not the look it was built in.
    theme: RefCell<Option<Rc<Theme>>>,
    /// The table's words the blocks were last built with.
    words: RefCell<Option<Rc<view::Words>>>,
    looks: Cell<u64>,
    /// Builds the card that opens over a link the pointer rests on (`on_link_preview`).
    #[allow(clippy::type_complexity)]
    preview: Option<Rc<dyn Fn(&LinkHover) -> Option<El<S>>>>,
    /// Builds a component written in the text (`on_component`).
    component: Option<ComponentHook<S>>,
    /// The prose tokens this message is drawn with in place of the theme's own.
    prose: Option<Prose>,
    /// The message takes a new height over the theme's gentle spring (on, the default), or at
    /// once.
    ease: bool,
    /// Words step in as they arrive (`reveal`), and which are still stepping.
    reveal: bool,
    fading: RefCell<Reveal>,
}

impl<S> Default for Markdown<S> {
    fn default() -> Self {
        Markdown::new()
    }
}

impl<S> Markdown<S> {
    /// Creates an empty markdown document.
    pub fn new() -> Markdown<S> {
        Markdown {
            src: String::new(),
            refs: Refs::default(),
            done: Vec::new(),
            tail_start: 0,
            complete: false,
            open_ids: Vec::new(),
            open: Vec::new(),
            next_id: 1,
            hls: Vec::new(),
            blocks_parsed: 0,
            lines_highlighted: 0,
            rev: 0,
            soft_breaks: false,
            opts: Opts {
                key: "md".to_string(),
                on_link: None,
                on_link_hover: None,
                on_task: None,
                on_image: None,
                on_favicon: None,
                image_max_height: None,
                wrap_code: false,
                code_max_height: None,
                readable_width: None,
                break_words: true,
                style: MdStyle::default(),
                copied: Default::default(),
            },
            theme: RefCell::new(None),
            words: RefCell::new(None),
            looks: Cell::new(0),
            preview: None,
            component: None,
            prose: None,
            ease: true,
            reveal: false,
            fading: RefCell::new(Reveal::default()),
        }
    }

    /// Names the message: its elements are keyed `<key>`, `<key>/b<n>` for its blocks and so on,
    /// so that two messages in one view do not share keys. `md` by default.
    pub fn key(mut self, key: impl Into<String>) -> Self {
        self.opts.key = key.into();
        self.restyle();
        self
    }

    /// What a link of the text does when it is pressed (or has the focus and gets Enter): the
    /// app's state, the window, and the link's address. With none (and no
    /// [`Markdown::open_links`]) a press does nothing. The link's menu has Open Link for every
    /// address, as what `f` does with one is not known.
    pub fn on_link(mut self, f: impl Fn(&mut S, &mut Act, &str) + 'static) -> Self {
        self.opts.on_link = Some(LinkHandler::App(Rc::new(f)));
        self.restyle();
        self
    }

    /// A press on a link of the text opens it with [`Act::open_link`]: an `http:`, `https:` or
    /// `mailto:` address, and no other. Open Link in the link's menu is disabled for any other. In
    /// place of [`Markdown::on_link`], for an app that does nothing else with a link.
    pub fn open_links(mut self) -> Self {
        self.opts.on_link = Some(LinkHandler::Open);
        self.restyle();
        self
    }

    /// What the pointer coming over a link of the text does, and leaving it: the app's state, the
    /// window, and the link it is over with where it is drawn (window px), or `None` when it
    /// left. A link that wraps over lines reports the box round all its lines. This is for what
    /// a bar at the foot of a window shows, or a card that opens beside the link; it does not
    /// open the link (that is `on_link`).
    pub fn on_link_hover(
        mut self,
        f: impl Fn(&mut S, &mut Act, Option<&LinkHover>) + 'static,
    ) -> Self {
        self.opts.on_link_hover = Some(Rc::new(f));
        self.restyle();
        self
    }

    /// Makes the box of a task list item (`- [ ] write the test`) a control: pressing it (or
    /// Space or Enter with the focus on it) calls `f` with a [`TaskToggle`] that says where the
    /// mark is in the text and what it becomes. The text is the app's to change: it calls
    /// [`Markdown::toggle_task`] with it, or writes the change elsewhere (to a file, a server)
    /// and sets the text again. With none, the box only shows what the text says.
    pub fn on_task(mut self, f: impl Fn(&mut S, &mut Act, TaskToggle) + 'static) -> Self {
        self.opts.on_task = Some(Rc::new(f));
        self.restyle();
        self
    }

    /// Caps the width of prose (paragraphs, headings, quotes and lists at the top of the
    /// message) at `px`, as a line of text is easier to read when it is not too long; code,
    /// tables, pictures and rules take the width the message has. A message narrower than
    /// this is unchanged.
    pub fn readable_width(mut self, px: f32) -> Self {
        self.opts.readable_width = Some(px);
        self.restyle();
        self
    }

    /// Whether a line break inside a paragraph (a single newline) is drawn as a line break
    /// (on), as chat messages are written, or as a space (off, the default), as CommonMark
    /// has it. Two spaces or a backslash before the newline are a line break either way.
    pub fn soft_breaks(mut self, on: bool) -> Self {
        if self.soft_breaks != on {
            self.soft_breaks = on;
            self.reparse();
        }
        self
    }

    /// Whether a word too long for its line is broken to fit the width (on, the default), or
    /// kept whole and let run past the box (off).
    pub fn break_words(mut self, on: bool) -> Self {
        self.opts.break_words = on;
        self.restyle();
        self
    }

    /// Makes the change a [`TaskToggle`] asks of the text: the `[ ]` becomes `[x]` or the other
    /// way, and the message is read again. Does nothing when what is at the place is no longer
    /// a mark (the text changed since the box was drawn).
    pub fn toggle_task(&mut self, task: &TaskToggle) {
        let Some(mark) = self.src.get(task.range.clone()) else {
            return;
        };
        if !matches!(mark, "[ ]" | "[x]" | "[X]") {
            return;
        }
        self.src
            .replace_range(task.range.clone(), if task.done { "[x]" } else { "[ ]" });
        // The mark is as long as what it becomes, so no place in the text moves: only the block
        // that holds it is read again, and it keeps its name, so the box keeps the focus.
        let at = task.range.start;
        if at >= self.tail_start {
            self.parse_tail();
            return;
        }
        let Some(k) = self.done.iter().position(|d| d.range.contains(&at)) else {
            return self.reparse();
        };
        let text = &self.src[self.done[k].range.clone()];
        let mut colour = |lang: Option<Lang>, text: &str| -> Vec<Run> {
            lang.map_or_else(Vec::new, |lang| Highlighter::new(lang).update(text))
        };
        // A definition further down may not be kept yet: it is read with what is still open.
        let tail = &self.src[self.tail_start..];
        let mut refs = self.refs.clone();
        for def in block::parse(tail, &self.refs, &mut |_, _| Vec::new(), self.soft_breaks).1 {
            refs.add(def);
        }
        let (mut parsed, _) = block::parse(text, &refs, &mut colour, self.soft_breaks);
        if parsed.len() == 1 {
            let d = &mut self.done[k];
            d.block = Rc::new(parsed.remove(0).1);
            d.text = text.into();
            d.rev += 1;
            self.blocks_parsed += 1;
        } else {
            self.reparse();
        }
    }

    /// Shows a small picture before each link of the text (the site's icon): `f` gets the address
    /// of a link as it is written and returns the [`Picture`] to show, or `None` for a link
    /// that has none. Nothing is fetched by the message: the hook is where an address is
    /// reduced to a host and the icon for it is looked up or loaded. As with `on_image`, `f`
    /// is run each time the message is viewed, for each link in it, so it must give the same
    /// `Picture` for the same address, and be quick. The picture is drawn 14 px high and wide in
    /// the line, before the link's text, and is part of the link: pressing it follows it. One
    /// that could not be read is not shown.
    pub fn on_favicon(mut self, f: impl Fn(&str) -> Option<Picture> + 'static) -> Self {
        self.opts.on_favicon = Some(Rc::new(f));
        self.restyle();
        self
    }

    /// Makes the card that [`Markdown::link_preview`] draws over a link the pointer rests on:
    /// `f` gets the link (its address, its words and where it is drawn) and returns the content
    /// of the card, or `None` for a link that has no preview. What the card holds (a title and
    /// a description fetched for the address, an excerpt) is the app's. The message does not
    /// know when the pointer is over a link: the app keeps what `on_link_hover` reports in its
    /// state and passes it to `link_preview`.
    pub fn on_link_preview(mut self, f: impl Fn(&LinkHover) -> Option<El<S>> + 'static) -> Self {
        self.preview = Some(Rc::new(f));
        self
    }

    /// Draws components written in the text (MDX): an HTML block at the top of the message that
    /// is one `<Name …/>` or `<Name …>…</Name>` with a capitalised name (see [`Component`]) is
    /// given to `f` with the window's `Cx`, and the element `f` returns is drawn in its place.
    /// A block `f` returns `None` for, an HTML block that is not one component, and one inside
    /// a quote or a list are drawn as written, as without a hook.
    ///
    /// A component's block is built each time the message is viewed (it is not kept as the
    /// other blocks are), so what it shows may follow the app's state. Its element is put in a
    /// box keyed [`Component::key`]; key what it makes under that key.
    pub fn on_component(mut self, f: impl Fn(&Cx, &Component) -> Option<El<S>> + 'static) -> Self {
        self.component = Some(Rc::new(f));
        self
    }

    /// The headings of the message in order, with their anchors (`slugify`, made unlike the
    /// earlier ones) and the key each is drawn under. Give the key to `Act::scroll_into_view` to
    /// bring the heading into view; find the heading of a link's `#fragment` by its slug.
    pub fn headings(&self) -> Vec<DocHeading> {
        let mut seen = HashMap::new();
        self.blocks()
            .filter_map(|(key, b)| match b {
                Block::Heading(level, runs) => Some((key, *level, runs)),
                _ => None,
            })
            .map(|(key, level, runs)| {
                let text: String = runs.iter().map(|r| r.text.as_str()).collect();
                let slug = unique_slug(&mut seen, &text);
                DocHeading {
                    level,
                    text,
                    slug,
                    key: key.clone(),
                }
            })
            .collect()
    }

    /// The top-level blocks and their keys, finished then open.
    fn blocks(&self) -> impl Iterator<Item = (&Key, &Block)> {
        self.done
            .iter()
            .map(|d| (&d.key, &*d.block))
            .chain(self.open.iter().map(|o| (&o.key, &*o.block)))
    }

    /// Shows a picture that stands alone in a paragraph (`![alt](address)`) as a picture. The
    /// app decides: `f` gets the address as it is written and returns the [`Picture`] to show,
    /// or `None` for an address it does not allow, and then the description is shown as text,
    /// as it is when no hook is set. Nothing is fetched by the message itself, so the hook is
    /// where an address is resolved against a folder or checked against a list of hosts, and
    /// where a picture from the network is the app's to get: `f` is run each time the
    /// message is viewed, for each picture in it, so it must give the same `Picture` for the same address (a `Picture`
    /// made from bytes, made again, is another picture), and be quick. The picture is as large as
    /// it has pixels and no wider than the message; its description is its name for a screen
    /// reader. While the picture is read it is a quiet panel of a few lines' height; one that
    /// cannot be read is its description as text.
    pub fn on_image(mut self, f: impl Fn(&str) -> Option<Picture> + 'static) -> Self {
        self.opts.on_image = Some(Rc::new(f));
        self.restyle();
        self
    }

    /// A picture shown by `on_image` is no taller than this many px (and is drawn smaller to
    /// fit).
    pub fn image_max_height(mut self, max: f32) -> Self {
        self.opts.image_max_height = Some(max);
        self.restyle();
        self
    }

    /// Whether a line of code wraps at the width of its block (on), or the block is as wide as
    /// its longest line and scrolls (off, the default).
    pub fn wrap_code(mut self, wrap: bool) -> Self {
        self.opts.wrap_code = wrap;
        self.restyle();
        self
    }

    /// A block of code taller than this many px (a block with more lines than fit) is this
    /// tall and scrolls.
    pub fn code_max_height(mut self, max: f32) -> Self {
        self.opts.code_max_height = Some(max);
        self.restyle();
        self
    }

    /// Chooses the looks of quotes, code and tables (see [`MdStyle`]); each is drawn from the
    /// theme's tokens.
    pub fn style(mut self, style: MdStyle) -> Self {
        self.opts.style = style;
        self.restyle();
        self
    }

    /// Draws this message with these prose tokens (margins, padding, quote and table text)
    /// instead of the theme's, whatever the theme is: the rest of the look still follows it.
    pub fn prose(mut self, prose: Prose) -> Self {
        self.prose = Some(prose);
        self.restyle();
        self
    }

    /// Whether the message eases to the height its text asks for as a reply grows, with the
    /// theme's gentle spring, instead of taking it at once (on by default). What is below it
    /// moves with it, and a log that sticks to its end stays on it. The first height a message
    /// has, and a new width, are taken at once.
    pub fn ease(mut self, on: bool) -> Self {
        self.ease = on;
        self
    }

    /// Whether the words of a message that streams step in: each word that arrives since the
    /// last frame is drawn faint and grows to the whole of its colour over a few steps (about
    /// 0.15 s), where the text would otherwise appear whole. Only the words of the block being
    /// written (and of one that was finished while its words were still stepping) are looked
    /// at: a finished block is not read or built again for it, and the window is woken at each
    /// step and at no other time, and not at all once the last word has settled. When the
    /// person asked for less motion every word is whole at once. What is there when the
    /// message is first drawn, and what [`Markdown::set`] puts in place of the text, is shown
    /// whole: a message read back from a file does not step in. Off by default.
    pub fn reveal(mut self, on: bool) -> Self {
        self.reveal = on;
        self
    }

    fn restyle(&mut self) {
        self.looks.set(self.looks.get() + 1);
        // The key of every block is named after the message's.
        let keys: Vec<Key> = self.done.iter().map(|d| self.key_of(d.id)).collect();
        for (d, k) in self.done.iter_mut().zip(keys) {
            d.key = k;
        }
        let keys: Vec<Key> = self.open.iter().map(|o| self.key_of(o.id)).collect();
        for (o, k) in self.open.iter_mut().zip(keys) {
            o.key = k;
        }
    }

    /// The text so far.
    pub fn source(&self) -> &str {
        &self.src
    }

    /// What a copy of the whole message gives as plain text: its words without the Markdown
    /// around them, `- ` before an item of a list, a tab between the cells of a table. For the
    /// `row_text` of a list of messages, so that a message that is not built is copied as one
    /// that is.
    ///
    /// The stand-in of a picture is in the words the message was last drawn with (English before
    /// that), a picture `on_image` shows has none, and what `on_component` draws is as it is
    /// written.
    pub fn plain_text(&self) -> String {
        let words = self.words.borrow().clone();
        let words = words.unwrap_or_else(|| {
            Rc::new(view::Words::new(
                &weft::Strings::new(),
                weft::Formats::default(),
            ))
        });
        let shown = |src: &str| {
            self.opts
                .on_image
                .as_ref()
                .is_some_and(|f| f(src).is_some())
        };
        plain(self.blocks().map(|(_, b)| b), &words, &shown)
    }

    /// Returns `true` if the document source is empty.
    pub fn is_empty(&self) -> bool {
        self.src.is_empty()
    }

    /// How many top-level blocks the parser has made, summed over every parse since this was
    /// made: appending to the last block costs one.
    pub fn blocks_parsed(&self) -> u64 {
        self.blocks_parsed
    }

    /// How many lines of code have been coloured, summed: a block of code that grows by a line
    /// costs that line (and the line being typed, again).
    pub fn lines_highlighted(&self) -> u64 {
        self.lines_highlighted
    }

    /// How many blocks are finished (kept as they are); the one being written is not counted.
    pub fn finished_blocks(&self) -> usize {
        self.done.len()
    }

    /// Whether any open block is shown and may still change.
    pub fn has_open_block(&self) -> bool {
        !self.open.is_empty()
    }

    /// Replaces the text. When the new text begins with the old, this is `push_str` of the rest.
    pub fn set(&mut self, text: &str) {
        if let Some(rest) = text.strip_prefix(self.src.as_str()) {
            let rest = rest.to_string();
            self.push_str(&rest);
            return;
        }
        self.clear();
        self.push_str(text);
    }

    /// Reads the whole text again: blocks that were made with another reading are not kept.
    fn reparse(&mut self) {
        let text = std::mem::take(&mut self.src);
        let complete = self.complete;
        self.clear();
        self.push_str(&text);
        if complete {
            self.finish();
        }
    }

    /// Forgets the text.
    pub fn clear(&mut self) {
        self.src.clear();
        self.complete = false;
        self.refs = Refs::default();
        self.done.clear();
        self.tail_start = 0;
        self.open.clear();
        self.open_ids.clear();
        self.hls.clear();
        self.fading.get_mut().clear();
    }

    /// Adds to the end of the text, as a reply does while it streams. Only the block that was
    /// last is parsed again.
    pub fn push_str(&mut self, more: &str) {
        if more.is_empty() {
            return;
        }
        let remaining = block::MAX_SOURCE_BYTES.saturating_sub(self.src.len());
        if remaining == 0 {
            return;
        }
        let more = block::clamp_utf8(more, remaining);
        if more.is_empty() {
            return;
        }
        self.src.push_str(more);
        self.complete = false;
        self.parse_tail();
    }

    /// The text is whole. The end of it is then read as it is written, where until then a mark
    /// not closed is drawn as if it were, and a line that may become something else is held
    /// back. Call it when a reply ends, or after [`Markdown::set`] of a text that will not go
    /// on; [`Markdown::push_str`] goes on from it as before.
    pub fn finish(&mut self) {
        if !self.complete {
            self.complete = true;
            self.parse_tail();
        }
    }

    fn alloc(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    fn key_of(&self, id: u64) -> Key {
        Key::from(format!("{}/b{id}", self.opts.key))
    }

    fn parse_tail(&mut self) {
        let tail = &self.src[self.tail_start..];
        let shown = if self.complete {
            std::borrow::Cow::Borrowed(tail)
        } else {
            repair::visible(tail)
        };
        let mut hls = std::mem::take(&mut self.hls);
        let mut ordinal = 0;
        let mut lines = 0u64;
        let (parsed, defs) = {
            let mut colour = |lang: Option<Lang>, text: &str| -> Vec<Run> {
                let k = ordinal;
                ordinal += 1;
                while hls.len() <= k {
                    hls.push(None);
                }
                let Some(lang) = lang else {
                    hls[k] = None;
                    return Vec::new();
                };
                let h = match &mut hls[k] {
                    Some(h) if h.lang() == lang => h,
                    slot => slot.insert(Highlighter::new(lang)),
                };
                let before = h.lines_highlighted;
                let runs = h.update(text);
                lines += h.lines_highlighted - before;
                runs
            };
            block::parse(&shown, &self.refs, &mut colour, self.soft_breaks)
        };
        hls.truncate(ordinal);
        self.hls = hls;
        self.lines_highlighted += lines;
        self.blocks_parsed += parsed.len() as u64;

        let n = parsed.len();
        // Where each block is in the source, without the blank lines after it. Of what is shown
        // the open block may reach past what there is (a mark that closes it was added).
        let spans: Vec<Range<usize>> = parsed
            .iter()
            .map(|(range, _)| {
                let len = self.src.len();
                let at = (self.tail_start + range.start).min(len);
                let end = (self.tail_start + range.end).min(len).max(at);
                at..at + self.src.get(at..end).unwrap_or("").trim_end().len()
            })
            .collect();
        // A last paragraph that begins with a pipe may be the start of a table whose second line
        // has not come: it is not drawn until it is more.
        let hidden = !self.complete
            && parsed.last().is_some_and(|(range, b)| {
                matches!(b, Block::Para(_)) && shown[range.clone()].trim_start().starts_with('|')
            });
        let ranges: Vec<Range<usize>> = parsed.iter().map(|(range, _)| range.clone()).collect();
        let (commit, tail_shift) = commit_point(&ranges, |at| {
            let at = at.min(shown.len());
            let line = shown[..at].rfind('\n').map_or(0, |p| p + 1);
            line.min(tail.len())
        });
        let prev_ids = std::mem::take(&mut self.open_ids);
        let mut finished_code = 0;
        self.open.clear();
        let mut bumped_rev = false;
        for (k, (_, b)) in parsed.into_iter().enumerate() {
            let id = prev_ids.get(k).copied().unwrap_or_else(|| self.alloc());
            let mut part = Part {
                id,
                key: self.key_of(id),
                block: Rc::new(b),
                range: spans[k].clone(),
                text: self.src[spans[k].clone()].into(),
                rev: 0,
            };
            if k < commit {
                finished_code += count_code(&part.block);
                self.done.push(part);
            } else {
                self.open_ids.push(id);
                if !(k + 1 == n && hidden) {
                    if !bumped_rev {
                        self.rev = self.rev.wrapping_add(1);
                        bumped_rev = true;
                    }
                    part.rev = self.rev;
                    self.open.push(part);
                }
            }
        }
        if commit > 0 {
            // The text of a definition may still grow until what follows it is finished.
            for def in defs.into_iter().filter(|d| d.end <= tail_shift) {
                self.refs.add(def);
            }
            self.tail_start += tail_shift;
            self.hls.drain(..finished_code.min(self.hls.len()));
        }
    }

    /// The tokens of the look: the blocks are built again when the theme or an option changes.
    fn look(&self, cx: &Cx) -> (Rc<Theme>, Rc<view::Words>) {
        let words = view::Words::of(cx);
        let mut said = self.words.borrow_mut();
        let words = match &*said {
            Some(w) if **w == words => Rc::clone(w),
            _ => {
                let w = Rc::new(words);
                *said = Some(Rc::clone(&w));
                self.looks.set(self.looks.get() + 1);
                w
            }
        };
        let mut cached = self.theme.borrow_mut();
        let mut want = std::borrow::Cow::Borrowed(cx.theme());
        if let Some(p) = &self.prose {
            want.to_mut().prose = p.clone();
        }
        match &*cached {
            Some(t) if **t == *want => (Rc::clone(t), words),
            _ => {
                let t = Rc::new(want.into_owned());
                *cached = Some(Rc::clone(&t));
                self.looks.set(self.looks.get() + 1);
                (t, words)
            }
        }
    }
}

fn count_code(b: &Block) -> usize {
    match b {
        Block::Code(_) | Block::Diagram(_) => 1,
        Block::Quote(blocks) | Block::Callout(_, blocks) | Block::Footnote(_, blocks) => {
            blocks.iter().map(count_code).sum()
        }
        Block::List { items, .. } => items
            .iter()
            .map(|i: &Item| i.blocks.iter().map(count_code).sum::<usize>())
            .sum(),
        _ => 0,
    }
}

impl<S: 'static> Markdown<S> {
    /// The message as elements: a column of its blocks. A finished block is a `memo`, so while
    /// its look is the same it is neither built, laid out nor shaped again.
    pub fn view(&self, cx: &Cx) -> El<S> {
        let (theme, words) = self.look(cx);
        let looks = self.looks.get();
        let opts = Rc::new(self.opts.clone());
        let gap = theme.prose.gap;
        // The fade steps with `phased`, and the message says it is drawn from it: a reply that
        // has scrolled out of sight does not wake the window.
        let phase = std::cell::Cell::new(None);
        let fades = if self.reveal {
            let blocks = self
                .done
                .iter()
                .map(|d| (d.id, &*d.block, false))
                .chain(self.open.iter().map(|o| (o.id, &*o.block, true)));
            self.fading
                .borrow_mut()
                .view(blocks, cx.reduced_motion(), || {
                    let p = cx.phased(reveal::STEP);
                    phase.set(Some(p));
                    p.step
                })
        } else {
            HashMap::new()
        };
        // How far the pictures of a block have got: it is built again when that changes.
        let pictures = |block: &Block| -> (view::Pictures, view::Favicons, u64) {
            let mut srcs = Vec::new();
            block::pictures(block, &mut srcs);
            let mut said = view::Pictures::new();
            let mut bits = 0u64;
            let mut read = |state: &PictureState| {
                let n = match state {
                    PictureState::Loading => 0,
                    PictureState::Ready { .. } => 1,
                    PictureState::Failed(_) => 2,
                };
                bits = bits.wrapping_mul(3).wrapping_add(n);
            };
            for src in srcs {
                let Some(pic) = opts.on_image.as_ref().and_then(|f| f(&src)) else {
                    continue;
                };
                let state = cx.picture(&pic);
                read(&state);
                said.insert(src, (pic, state));
            }
            // The small pictures before links; one that failed is left out.
            let mut icons = view::Favicons::new();
            if let Some(f) = &opts.on_favicon {
                let mut urls = Vec::new();
                block::links(block, &mut urls);
                for url in urls {
                    if icons.contains_key(&url) {
                        continue;
                    }
                    let Some(pic) = f(&url) else { continue };
                    let state = cx.picture(&pic);
                    read(&state);
                    if !matches!(state, PictureState::Failed(_)) {
                        icons.insert(url, pic);
                    }
                }
            }
            (said, icons, bits % 251)
        };
        let make = |part: &Part| -> El<S> {
            let (said, icons, bits) = pictures(&part.block);
            let version = looks << 40 | u64::from(part.rev);
            let mut version = version | bits << 32;
            let fading = fades.get(&part.id).inspect(|f| {
                version = version.wrapping_add(f.signature().wrapping_mul(0x9E37_79B9_7F4A_7C15));
            });
            // The block with the copy button that says it copied is built again for that.
            if opts
                .copied
                .borrow()
                .strip_prefix(part.key.as_str())
                .is_some_and(|rest| rest.starts_with('/'))
            {
                version = version.wrapping_add(0x8000_0000_0000_0001);
            }
            let block = &fading.map_or_else(
                || Rc::clone(&part.block),
                |f| Rc::new(reveal::apply(&part.block, f)),
            );
            let (theme, words, opts, block, k) = (
                Rc::clone(&theme),
                Rc::clone(&words),
                Rc::clone(&opts),
                Rc::clone(block),
                part.key.to_string(),
            );
            let (text, start) = (Rc::clone(&part.text), part.range.start);
            memo(part.key.clone(), version, move || {
                let cx = Ctx::new(&theme, &words, &opts, start, &said, &icons);
                view::top(&block, k.clone(), &cx)
                    .markdown_source(Rc::clone(&text), crate::html::to_html)
            })
        };
        let mut root = col()
            .key(self.opts.key.clone())
            .gap(gap)
            .phased(phase.take());
        if self.ease {
            root = root.ease_height(theme.motion.spring_gentle);
        }
        for part in self.done.iter().chain(&self.open) {
            root = root.child(match &*part.block {
                Block::Html(html) => match self.component(cx, &part.key, html) {
                    Some(el) => el.markdown_source(Rc::clone(&part.text), crate::html::to_html),
                    None => make(part),
                },
                _ => make(part),
            });
        }
        root
    }

    /// The element the app's `on_component` makes of an HTML block, in a box keyed as the block.
    fn component(&self, cx: &Cx, key: &Key, html: &str) -> Option<El<S>> {
        let hook = self.component.as_ref()?;
        let mut c = Component::parse(html)?;
        c.key = key.to_string();
        let el = hook(cx, &c)?;
        Some(col().key(key.clone()).child(el))
    }

    /// The card of `on_link_preview` for the link the pointer is over, an overlay under the link
    /// that the pointer goes through (it takes no press, key or focus). Put it in the app's view
    /// while the app's state holds what `on_link_hover` last reported; `None` when there is no
    /// link, no hook, or the hook has no card for this link.
    pub fn link_preview(&self, cx: &Cx, hover: Option<&LinkHover>) -> Option<El<S>> {
        let hover = hover?;
        let card = self.preview.as_ref()?(hover)?;
        let t = cx.theme();
        Some(
            overlay()
                .key(format!("{}/preview", self.opts.key))
                .anchor_rect(hover.rect)
                .side(Side::Bottom)
                .passive()
                .child(
                    col()
                        .fill(t.colors.overlay)
                        .border(1.0, t.colors.line)
                        .radius(t.radii.medium)
                        .shadow(t.shadows.high)
                        .pad(t.spacing.s3)
                        .max_w(360.0)
                        .child(card),
                ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot(md: &Markdown<()>) -> Vec<(String, Block)> {
        md.done
            .iter()
            .map(|d| (md.src[d.range.clone()].to_string(), (*d.block).clone()))
            .chain(
                md.open
                    .iter()
                    .map(|o| (md.src[o.range.clone()].to_string(), (*o.block).clone())),
            )
            .collect()
    }

    fn assert_streaming_invariants(md: &Markdown<()>) {
        assert!(md.src.is_char_boundary(md.tail_start));
        for d in &md.done {
            assert!(
                d.range.end <= md.tail_start,
                "done block {:?} extends past tail_start {}",
                d.range,
                md.tail_start
            );
        }
        for o in &md.open {
            assert!(
                o.range.start >= md.tail_start,
                "open block {:?} starts before tail_start {}",
                o.range,
                md.tail_start
            );
        }
    }

    #[test]
    fn streaming_rule_does_not_duplicate_preceding_block_and_keeps_rule_span() {
        let mut md: Markdown<()> = Markdown::new();
        md.push_str("Hello\n\n---\n\n");
        assert_streaming_invariants(&md);
        assert_eq!(md.finished_blocks(), 1);
        assert_eq!(md.done[0].range, 0..5);
        assert_eq!(md.open.len(), 1);
        assert!(matches!(*md.open[0].block, Block::Rule));
        assert_eq!(&md.src[md.open[0].range.clone()], "---");

        md.push_str("World");
        assert_streaming_invariants(&md);
        assert_eq!(md.finished_blocks(), 2);
        let got = snapshot(&md);
        assert_eq!(got.len(), 3);
        assert_eq!(got[0].0, "Hello");
        assert_eq!(got[1].0, "---");
        assert!(matches!(got[1].1, Block::Rule));
        assert_eq!(got[2].0, "World");

        let mut whole: Markdown<()> = Markdown::new();
        whole.set("Hello\n\n---\n\nWorld");
        assert_eq!(got, snapshot(&whole));
    }

    #[test]
    fn non_streaming_rule_spans_are_exact() {
        let mut md: Markdown<()> = Markdown::new();
        md.set("---\n\nWorld");
        assert_streaming_invariants(&md);
        let got = snapshot(&md);
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].0, "---");
        assert!(matches!(got[0].1, Block::Rule));
        assert_eq!(got[1].0, "World");
    }

    #[test]
    fn streaming_display_math_multiline_and_same_line_never_duplicates() {
        // Multiline split
        let mut md: Markdown<()> = Markdown::new();
        md.push_str("Before\n$$x^2$$\n");
        assert_streaming_invariants(&md);
        assert_eq!(md.finished_blocks(), 1);
        md.push_str("After");
        assert_streaming_invariants(&md);
        assert_eq!(md.finished_blocks(), 2);
        let mut whole: Markdown<()> = Markdown::new();
        whole.set("Before\n$$x^2$$\nAfter");
        assert_eq!(snapshot(&md), snapshot(&whole));

        // Same-line split stays in open until a later newline advances tail_start
        let mut same: Markdown<()> = Markdown::new();
        same.push_str("Before $$x^2$$");
        assert_streaming_invariants(&same);
        assert_eq!(same.finished_blocks(), 0);
        assert_eq!(same.open.len(), 2);
        let id0 = same.open[0].id;
        let id1 = same.open[1].id;

        same.push_str(" After");
        assert_streaming_invariants(&same);
        assert_eq!(same.finished_blocks(), 0);
        assert_eq!(same.open.len(), 3);
        assert_eq!((same.open[0].id, same.open[1].id), (id0, id1));

        same.push_str("\n\nNext");
        assert_streaming_invariants(&same);
        assert_eq!(same.finished_blocks(), 3);
        assert_eq!((same.done[0].id, same.done[1].id), (id0, id1));
        assert_eq!(same.open.len(), 1);
        let mut whole_same: Markdown<()> = Markdown::new();
        whole_same.set("Before $$x^2$$ After\n\nNext");
        assert_eq!(snapshot(&same), snapshot(&whole_same));
    }

    #[test]
    fn streaming_multiline_para_followed_by_same_line_math_preserves_open_prefix() {
        let mut md: Markdown<()> = Markdown::new();
        md.push_str("A\n\nB\nC $$x$$");
        assert_streaming_invariants(&md);
        assert_eq!(md.finished_blocks(), 1);
        assert_eq!(md.open.len(), 2);
        md.push_str(" after");
        assert_streaming_invariants(&md);
        let mut whole: Markdown<()> = Markdown::new();
        whole.set("A\n\nB\nC $$x$$ after");
        assert_eq!(snapshot(&md), snapshot(&whole));
    }

    #[test]
    fn a_line_that_many_blocks_begin_on_is_looked_for_once() {
        // A paragraph of two lines, and a thousand formulas of their own on the second.
        let spans: Vec<Range<usize>> = std::iter::once(0..4)
            .chain((0..1_000).map(|k| 4 + k * 6..9 + k * 6))
            .collect();
        let looked = Cell::new(0);
        let at = commit_point(&spans, |_| {
            looked.set(looked.get() + 1);
            2
        });
        assert_eq!(at, (0, 0));
        assert_eq!(looked.get(), 1);
    }

    #[test]
    fn a_task_toggled_keeps_the_links_whose_definitions_are_further_down() {
        let text = "- [ ] read [the guide] ![x][pic]\n\nThat is all.\n\n\
                    [the guide]: https://example.com/guide\n[pic]: https://example.com/x.png\n";
        let read = |md: &Markdown<()>| {
            md.blocks()
                .map(|(_, b)| format!("{b:?}"))
                .collect::<Vec<_>>()
        };
        let mut md: Markdown<()> = Markdown::new();
        md.set(text);
        md.toggle_task(&TaskToggle {
            range: 2..5,
            done: true,
        });
        let mut whole: Markdown<()> = Markdown::new();
        whole.set(&text.replacen("[ ]", "[x]", 1));
        assert_eq!(read(&md), read(&whole));
    }

    #[test]
    fn a_text_that_is_whole_stays_so_when_it_is_read_again() {
        let read = |md: &Markdown<()>| {
            md.blocks()
                .map(|(_, b)| format!("{b:?}"))
                .collect::<Vec<_>>()
        };
        let mut md: Markdown<()> = Markdown::new();
        md.set("a **bold");
        md.finish();
        let whole = read(&md);
        let md = md.soft_breaks(true);
        assert_eq!(read(&md), whole);
    }

    #[test]
    fn a_link_goes_to_the_whole_of_an_address_that_came_in_pieces() {
        let text = "[docs]: https://example.com\n\nSee [docs].\n\nAlso [docs] and more";
        let whole_address = |md: &Markdown<()>| {
            let mut urls = Vec::new();
            for (_, b) in md.blocks() {
                block::links(b, &mut urls);
            }
            assert_eq!(urls.len(), 2);
            assert!(
                urls.iter().all(|u| &**u == "https://example.com"),
                "{urls:?}"
            );
        };
        let mut md: Markdown<()> = Markdown::new();
        for piece in [&text[..19], &text[19..48], &text[48..]] {
            md.push_str(piece);
        }
        whole_address(&md);
        let mut md: Markdown<()> = Markdown::new();
        for c in text.chars() {
            md.push_str(c.encode_utf8(&mut [0; 4]));
        }
        whole_address(&md);
    }

    #[test]
    fn char_by_char_streaming_matches_whole_parse_for_rules_and_display_math() {
        for src in [
            "Hello\n\n---\n\nWorld",
            "Before\n$$x^2$$\nAfter",
            "Before\n$$x^2$$\nAfter\n\nTail",
            "Before $$x^2$$ After",
            "Before $$x^2$$ After\n\nTail",
            "A\n\nB\nC $$x^2$$ D\n\nE",
        ] {
            let mut streamed: Markdown<()> = Markdown::new();
            for ch in src.chars() {
                let mut buf = [0u8; 4];
                streamed.push_str(ch.encode_utf8(&mut buf));
                assert_streaming_invariants(&streamed);
            }
            let mut whole: Markdown<()> = Markdown::new();
            whole.set(src);
            assert_eq!(
                snapshot(&streamed),
                snapshot(&whole),
                "mismatch for {src:?}"
            );
        }
    }
}
