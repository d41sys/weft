//! Rich text: one paragraph made of runs.
//!
//! `rich([span("plain "), span("bold").weight(700), span("docs").link(url)])` is one text
//! element: its runs wrap together as one paragraph, are shaped once, and are drawn with a
//! font and colour each. A run may carry an underline, a strike, a highlight behind it and a
//! link. A link is a child of the paragraph for focus and for the tree: it is hit where its
//! letters are (a link that wraps is hit on each line it covers and nowhere in the gap), it
//! shows a pointer, is underlined while the pointer is over it, and takes Tab and Enter.
//! What a link does is the paragraph's `on_link`; with none, nothing happens.
//!
//! The paragraph options (`line_height`, `text_align`, `max_lines`, `wrap`) belong to every
//! text element, `text()` included, which keeps its single-run path.

use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

use weft_base::{Color, Direction, Point, Radii, Rect, TextAlign, TextWrap};
use weft_gfx::{Cmd, Paint};
use weft_text::{
    FontFeatures, FontMetrics, FontSystem, LayoutOptions, Ligatures, SmallCaps, TextLayout,
    TextRun, TextStyle,
};

use crate::act::Act;
use crate::decoration::{self, Line, LineStyle};
use crate::el::{Cursor, El, Props, Role, el};
use crate::image::{Picture, image};
use crate::keep::Node;
use crate::paint::moved;

/// Extra room a highlight takes around the letters, so that they do not touch its edge.
const BACKGROUND_PAD_X: f32 = 1.5;
const BACKGROUND_PAD_Y: f32 = 1.0;
const BACKGROUND_RADIUS: f32 = 4.0;

/// Which of the theme's font families a text is set in: the text family (`Type::family_text`,
/// the system's by default), the serif one (`Type::family_serif`, the system's serif) or the
/// monospace one (`Type::family_mono`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Family {
    /// Default UI text font family.
    #[default]
    Text,
    /// Serif font family.
    Serif,
    /// Monospace font family.
    Mono,
}

/// The family lists of the theme, as the shaper is given them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Families {
    pub text: &'static str,
    pub serif: &'static str,
    pub mono: &'static str,
}

impl Families {
    pub(crate) fn of(t: &crate::theme::Type) -> Families {
        Families {
            text: t.family_text,
            serif: t.family_serif,
            mono: t.family_mono,
        }
    }

    pub(crate) fn list(&self, family: Family) -> &'static str {
        match family {
            Family::Text => self.text,
            Family::Serif => self.serif,
            Family::Mono => self.mono,
        }
    }

    /// The list as a style holds it: the same one each time, so that styles made again for each
    /// layout of a text are found equal without a look at the names.
    fn shared(&self, family: Family) -> Arc<Vec<String>> {
        /// A theme has three.
        const KEPT: usize = 16;
        type Lists = Vec<(&'static str, Arc<Vec<String>>)>;
        thread_local! {
            static LISTS: RefCell<Lists> = const { RefCell::new(Vec::new()) };
        }
        let list = self.list(family);
        LISTS.with_borrow_mut(|kept| {
            if let Some((_, shared)) = kept.iter().find(|(l, _)| *l == list) {
                return Arc::clone(shared);
            }
            let shared = Arc::new(vec![list.to_string()]);
            if kept.len() == KEPT {
                kept.remove(0);
            }
            kept.push((list, Arc::clone(&shared)));
            shared
        })
    }
}

/// What a link does when it is pressed.
#[derive(Clone)]
pub(crate) enum LinkHandler {
    /// `Act::open_link` (`El::open_links`): the runtime knows which addresses it opens.
    Open,
    /// `on_link`: runs with the state, the window and the link's address.
    App(Rc<AppLink>),
}

pub(crate) type AppLink = dyn Fn(&mut crate::el::AnyState, &mut Act, &str);

impl LinkHandler {
    pub(crate) fn run(&self, s: &mut crate::el::AnyState, a: &mut Act, url: &str) {
        match self {
            LinkHandler::Open => a.open_link(url),
            LinkHandler::App(h) => h(s, a, url),
        }
    }

    /// Whether running it on `url` may do something: what the app's own does is not known.
    pub(crate) fn takes(&self, url: &str) -> bool {
        match self {
            LinkHandler::Open => weft_platform::link_is_openable(url),
            LinkHandler::App(_) => true,
        }
    }
}

/// What `on_link_hover` runs: the state, the window and the link the pointer is over, or `None`
/// when it left.
pub(crate) type LinkHoverHandler =
    Rc<dyn Fn(&mut crate::el::AnyState, &mut Act, Option<&LinkHover>)>;

/// A link of a paragraph the pointer is over.
#[derive(Clone, Debug, PartialEq)]
pub struct LinkHover {
    /// The address of the link, as the span gives it.
    pub url: String,
    /// What the link says: its text.
    pub label: String,
    /// Where it is drawn, in window px: the box round all the lines it is on (a link that
    /// wraps has the box of its first line and its last, and the lines between).
    pub rect: Rect,
}

/// One run of a rich paragraph: some text and how it looks.
#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    text: String,
    weight: Option<u16>,
    italic: bool,
    color: Option<Color>,
    family: Option<Family>,
    letter_spacing: Option<f32>,
    size: Option<f32>,
    features: FontFeatures,
    underline: Option<Line>,
    strike: Option<Line>,
    background: Option<Color>,
    link: Option<String>,
    nowrap: bool,
    inline: Option<Inline>,
}

/// What stands in a line in place of letters: a box of a size, or a picture in one.
#[derive(Clone, Debug, PartialEq)]
enum Inline {
    Box { w: f32, h: f32 },
    Picture { picture: Picture, w: f32, h: f32 },
}

impl Inline {
    fn size(&self) -> (f32, f32) {
        let clean = |v: f32| if v.is_finite() && v > 0.0 { v } else { 0.0 };
        match self {
            Inline::Box { w, h } | Inline::Picture { w, h, .. } => (clean(*w), clean(*h)),
        }
    }
}

/// What a run holds in place of letters: the object replacement character. It is not drawn
/// and is left out of what is copied.
pub(crate) const OBJECT: char = '\u{FFFC}';

/// A run of `text` that looks as its paragraph does until a builder says otherwise.
pub fn span(text: impl Into<String>) -> Span {
    Span {
        text: text.into(),
        weight: None,
        italic: false,
        color: None,
        family: None,
        letter_spacing: None,
        size: None,
        features: FontFeatures::NONE,
        underline: None,
        strike: None,
        background: None,
        link: None,
        nowrap: false,
        inline: None,
    }
}

/// An empty box `w` by `h` px that sits in a line of its paragraph like a letter and wraps with
/// it: its bottom on the baseline, the line made taller if it needs room. It is a gap for the
/// app to fill with what it draws over the paragraph, or, with `background`, a chip; a `link`
/// makes it a hit target.
pub fn inline_box(w: f32, h: f32) -> Span {
    let mut s = span(OBJECT.to_string());
    s.inline = Some(Inline::Box { w, h });
    s
}

/// A picture `w` by `h` px that sits in a line of its paragraph like a letter and wraps with it
/// (an emoji, a logo, an avatar): its bottom on the baseline. It is an `image` child of the
/// paragraph, put where its place in the line is.
pub fn inline_image(picture: &Picture, w: f32, h: f32) -> Span {
    let mut s = span(OBJECT.to_string());
    s.inline = Some(Inline::Picture {
        picture: picture.clone(),
        w,
        h,
    });
    s
}

impl Span {
    /// Keeps the run on one line: it is not broken inside, so it moves to the next line as a
    /// whole when it does not fit (a name, a date, a number with its unit). A run wider than
    /// a whole line breaks as a word that long does.
    pub fn nowrap(mut self) -> Self {
        self.nowrap = true;
        self
    }

    /// 100 to 900; the paragraph's weight when not set.
    pub fn weight(mut self, weight: u16) -> Self {
        self.weight = Some(weight);
        self
    }

    /// Renders this run in italics.
    pub fn italic(mut self) -> Self {
        self.italic = true;
        self
    }

    /// The colour of the run's letters, and of its underline and strike.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// The theme's monospace family.
    pub fn mono(self) -> Self {
        self.family(Family::Mono)
    }

    /// The theme's serif family.
    pub fn serif(self) -> Self {
        self.family(Family::Serif)
    }

    /// One of the theme's families; the paragraph's when not set.
    pub fn family(mut self, family: Family) -> Self {
        self.family = Some(family);
        self
    }

    /// Room added after each letter of the run, in px (negative tightens it); the paragraph's
    /// when not set.
    pub fn letter_spacing(mut self, px: f32) -> Self {
        self.letter_spacing = Some(px);
        self
    }

    /// Size in px; the paragraph's when not set.
    pub fn size(mut self, size: f32) -> Self {
        self.size = Some(size);
        self
    }

    /// Font features for the run, laid on those of its paragraph (see `El::font_features`).
    pub fn font_features(mut self, features: FontFeatures) -> Self {
        self.features = self.features.merged(features);
        self
    }

    /// Figures of one width, so that a column of them lines up.
    pub fn tabular_nums(self) -> Self {
        self.font_features(FontFeatures {
            tabular_nums: true,
            ..FontFeatures::NONE
        })
    }

    /// Lower case letters as small capitals (the font's, where it has them).
    pub fn small_caps(self) -> Self {
        self.font_features(FontFeatures {
            small_caps: SmallCaps::Lower,
            ..FontFeatures::NONE
        })
    }

    /// No ligatures and no contextual alternates.
    pub fn no_ligatures(self) -> Self {
        self.font_features(FontFeatures {
            ligatures: Ligatures::Off,
            ..FontFeatures::NONE
        })
    }

    /// Stylistic set `n`, 1 to 20 (`ss01` to `ss20`), for a font that has it.
    pub fn stylistic_set(self, n: u32) -> Self {
        self.font_features(FontFeatures::NONE.with_set(n))
    }

    /// A solid line under the run, in its colour.
    pub fn underline(self) -> Self {
        self.underline_with(Line::solid())
    }

    /// A line under the run of the style, colour and thickness `line` says (see `Line`).
    pub fn underline_with(mut self, line: Line) -> Self {
        self.underline = Some(line);
        self
    }

    /// A solid line through the run, in its colour.
    pub fn strikethrough(self) -> Self {
        self.strikethrough_with(Line::solid())
    }

    /// A line through the run of the style, colour and thickness `line` says.
    pub fn strikethrough_with(mut self, line: Line) -> Self {
        self.strike = Some(line);
        self
    }

    /// A rounded highlight behind the run, one box for each line it covers.
    pub fn background(mut self, color: Color) -> Self {
        self.background = Some(color);
        self
    }

    /// Makes the run a link to `url`: see the module's text. Runs next to each other with
    /// the same address are one link.
    pub fn link(mut self, url: impl Into<String>) -> Self {
        self.link = Some(url.into());
        self
    }
}

/// One paragraph of several runs, wrapping as one text. Empty runs are dropped. Children of
/// a text element are ignored; its links are made from the runs. Its size, weight and colour
/// are the defaults of its runs.
#[track_caller]
pub fn rich<S>(spans: impl IntoIterator<Item = Span>) -> El<S> {
    let spans: Vec<Span> = spans.into_iter().filter(|s| !s.text.is_empty()).collect();
    let text: String = spans.iter().map(|s| s.text.as_str()).collect();
    let mut e = crate::el::text(text);
    if !spans.is_empty() {
        e.raw.props.para.spans = Some(spans.into());
    }
    e
}

/// The paragraph options every text element has, and the runs of a rich one.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Para {
    pub line_height: Option<f32>,
    pub align: TextAlign,
    pub max_lines: Option<u32>,
    pub no_wrap: bool,
    /// A word too long for a line stays whole instead of being broken to fit.
    pub whole_words: bool,
    pub family: Family,
    pub letter_spacing: f32,
    pub features: FontFeatures,
    pub spans: Option<Arc<[Span]>>,
}

impl Para {
    /// Whether the two place their text the same way: the same runs as far as fonts, sizes
    /// and what is drawn around them go (not colours), and the same options.
    pub(crate) fn layout_eq(&self, o: &Para) -> bool {
        self.line_height == o.line_height
            && self.align == o.align
            && self.max_lines == o.max_lines
            && self.no_wrap == o.no_wrap
            && self.whole_words == o.whole_words
            && self.family == o.family
            && self.letter_spacing == o.letter_spacing
            && self.features == o.features
            && match (&self.spans, &o.spans) {
                (None, None) => true,
                (Some(a), Some(b)) => {
                    a.len() == b.len()
                        && a.iter().zip(b.iter()).all(|(a, b)| {
                            a.text == b.text
                                && a.weight == b.weight
                                && a.italic == b.italic
                                && a.family == b.family
                                && a.letter_spacing == b.letter_spacing
                                && a.size == b.size
                                && a.features == b.features
                                && a.underline == b.underline
                                && a.strike == b.strike
                                && a.background.is_some() == b.background.is_some()
                                && a.link == b.link
                                && a.nowrap == b.nowrap
                                && a.inline.as_ref().map(Inline::size)
                                    == b.inline.as_ref().map(Inline::size)
                        })
                }
                _ => false,
            }
    }
}

/// What makes a node a link: where it goes, and which runs of the paragraph it is.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Link {
    pub url: String,
    pub runs: Range<usize>,
}

/// What the shaper is asked to lay out, apart from its width.
pub(crate) struct Spec<'a> {
    pub text: &'a str,
    pub size: f32,
    pub weight: u16,
    /// The theme's family lists.
    pub fonts: Families,
    pub para: &'a Para,
    /// The base direction of its paragraphs.
    pub dir: Direction,
    /// Room a trailing element needs at the end of the last line that `max_lines` keeps.
    pub reserve: f32,
}

impl<'a> Spec<'a> {
    pub(crate) fn of(p: &'a Props, dir: Direction, fonts: Families) -> Spec<'a> {
        Spec {
            text: p.text.as_deref().unwrap_or(""),
            size: p.font_size,
            weight: p.weight,
            fonts,
            para: &p.para,
            dir,
            reserve: 0.0,
        }
    }

    /// The same, with `width` kept free at the end of the last line when `max_lines` cuts the
    /// text: a text that is not cut has no use for it.
    pub(crate) fn reserving(mut self, width: f32) -> Spec<'a> {
        if self.para.max_lines.is_some() {
            self.reserve = width;
        }
        self
    }

    /// `runs`, with each inline box and picture made as wide as it says: its run takes a font
    /// size whose ascent is its height when that is more than the paragraph's, and the spacing
    /// that, with the width of the character it holds, is the width of the box.
    pub(crate) fn runs_fitted(&self, fonts: &mut FontSystem) -> Vec<TextRun> {
        let mut runs = self.runs();
        let Some(spans) = &self.para.spans else {
            return runs;
        };
        for (run, span) in runs.iter_mut().zip(spans.iter()) {
            let Some(inline) = &span.inline else { continue };
            let (w, h) = inline.size();
            let ascent = fonts.metrics(&run.style).ascent.round().max(1.0);
            if h > ascent {
                let scaled = run.style.size * (h / ascent);
                if scaled.is_finite() {
                    run.style.size = scaled;
                }
            }
            run.style.letter_spacing = 0.0;
            let alone = TextRun {
                range: 0..OBJECT.len_utf8(),
                style: run.style.clone(),
            };
            let adv = fonts
                .layout(
                    &OBJECT.to_string(),
                    std::slice::from_ref(&alone),
                    &LayoutOptions::default(),
                )
                .size
                .w;
            run.style.letter_spacing = w - adv;
        }
        runs
    }

    /// The runs the text crate lays out: one for plain text, one for each span otherwise.
    pub(crate) fn runs(&self) -> Vec<TextRun> {
        let base = self.base();
        let Some(spans) = &self.para.spans else {
            return vec![TextRun {
                range: 0..self.text.len(),
                style: base,
            }];
        };
        let mut at = 0;
        spans
            .iter()
            .map(|s| {
                let range = at..at + s.text.len();
                at = range.end;
                TextRun {
                    range,
                    style: self.style_of(s, &base),
                }
            })
            .collect()
    }

    /// The style of the paragraph's text.
    fn base(&self) -> TextStyle {
        TextStyle {
            families: self.fonts.shared(self.para.family),
            size: self.size,
            weight: self.weight,
            letter_spacing: self.para.letter_spacing,
            line_height: self.para.line_height,
            features: self.para.features,
            ..TextStyle::default()
        }
    }

    /// The style of the span `s` of a paragraph in the style `base`.
    fn style_of(&self, s: &Span, base: &TextStyle) -> TextStyle {
        TextStyle {
            families: match s.family {
                Some(f) => self.fonts.shared(f),
                None => Arc::clone(&base.families),
            },
            size: s.size.unwrap_or(self.size),
            weight: s.weight.unwrap_or(self.weight),
            italic: s.italic,
            letter_spacing: s.letter_spacing.unwrap_or(base.letter_spacing),
            line_height: base.line_height,
            features: self.para.features.merged(s.features),
            no_break: s.nowrap,
        }
    }

    pub(crate) fn options(&self, max_width: Option<f32>) -> LayoutOptions {
        LayoutOptions {
            max_width,
            wrap: if self.para.no_wrap {
                TextWrap::None
            } else if self.para.whole_words {
                TextWrap::WordsOnly
            } else {
                TextWrap::Word
            },
            align: self.para.align,
            direction: self.dir,
            max_lines: self.para.max_lines,
            ellipsis: self.para.max_lines.is_some(),
            end_reserve: self.reserve,
        }
    }
}

/// What a shaped layout was made from: while a `Spec` matches it, the layout stands.
#[derive(Default)]
pub(crate) struct ShapeKey {
    text: String,
    size: f32,
    weight: u16,
    fonts: Families,
    line_height: Option<f32>,
    align: TextAlign,
    dir: Direction,
    max_lines: Option<u32>,
    no_wrap: bool,
    whole_words: bool,
    family: Family,
    letter_spacing: f32,
    features: FontFeatures,
    /// Some of the text is written right to left.
    has_rtl: bool,
    reserve: f32,
    /// `Some` for a rich paragraph.
    spans: Option<Vec<SpanShape>>,
    /// The spans that were last found to be as `spans`: the same ones are, with no look at them.
    same: Option<Arc<[Span]>>,
}

/// What of a span decides where its letters go.
#[derive(PartialEq)]
struct SpanShape {
    len: usize,
    weight: Option<u16>,
    italic: bool,
    family: Option<Family>,
    letter_spacing: Option<f32>,
    size: Option<f32>,
    features: FontFeatures,
    nowrap: bool,
    inline: Option<(f32, f32)>,
}

impl SpanShape {
    fn of(s: &Span) -> SpanShape {
        SpanShape {
            len: s.text.len(),
            weight: s.weight,
            italic: s.italic,
            family: s.family,
            letter_spacing: s.letter_spacing,
            size: s.size,
            features: s.features,
            nowrap: s.nowrap,
            inline: s.inline.as_ref().map(Inline::size),
        }
    }
}

impl ShapeKey {
    pub(crate) fn matches(&mut self, spec: &Spec) -> bool {
        self.options_match(spec) && self.spans_match(spec)
    }

    fn spans_match(&mut self, spec: &Spec) -> bool {
        match (&self.spans, &spec.para.spans) {
            (None, None) => true,
            (Some(_), Some(b)) if self.same.as_ref().is_some_and(|s| Arc::ptr_eq(s, b)) => true,
            (Some(a), Some(b)) => {
                let same = a.len() == b.len()
                    && a.iter().zip(b.iter()).all(|(a, b)| *a == SpanShape::of(b));
                if same {
                    self.same = Some(Arc::clone(b));
                }
                same
            }
            _ => false,
        }
    }

    fn options_match(&self, spec: &Spec) -> bool {
        self.text == spec.text
            && self.size == spec.size
            && self.weight == spec.weight
            && self.fonts == spec.fonts
            && self.family == spec.para.family
            && self.letter_spacing == spec.para.letter_spacing
            && self.features == spec.para.features
            && self.line_height == spec.para.line_height
            && self.align == spec.para.align
            && self.dir == spec.dir
            && self.max_lines == spec.para.max_lines
            && self.no_wrap == spec.para.no_wrap
            && self.reserve == spec.reserve
            && self.whole_words == spec.para.whole_words
    }

    pub(crate) fn set(&mut self, spec: &Spec) {
        self.text.clear();
        self.text.push_str(spec.text);
        self.size = spec.size;
        self.weight = spec.weight;
        self.fonts = spec.fonts;
        self.family = spec.para.family;
        self.letter_spacing = spec.para.letter_spacing;
        self.features = spec.para.features;
        self.line_height = spec.para.line_height;
        self.align = spec.para.align;
        self.dir = spec.dir;
        self.has_rtl = spec.dir == Direction::Auto
            && spec.para.align == TextAlign::Start
            && weft_text::contains_rtl(spec.text);
        self.max_lines = spec.para.max_lines;
        self.no_wrap = spec.para.no_wrap;
        self.reserve = spec.reserve;
        self.whole_words = spec.para.whole_words;
        self.spans = spec
            .para
            .spans
            .as_ref()
            .map(|s| s.iter().map(SpanShape::of).collect());
        self.same.clone_from(&spec.para.spans);
    }

    /// Whether the lines sit where they do whatever the width: only left-aligned text does,
    /// and that is `Start` in a paragraph set left to right.
    pub(crate) fn width_free(&self) -> bool {
        match self.align {
            TextAlign::Left => true,
            TextAlign::Start => {
                self.dir == Direction::Ltr || (self.dir == Direction::Auto && !self.has_rtl)
            }
            _ => false,
        }
    }
}

// ---- Links ----

/// Runs next to each other with the same address: the range of runs, the address, the name.
fn link_groups(spans: &[Span]) -> Vec<(Range<usize>, &str, String)> {
    let mut out: Vec<(Range<usize>, &str, String)> = Vec::new();
    let mut prev: Option<&str> = None;
    for (i, s) in spans.iter().enumerate() {
        let Some(url) = s.link.as_deref() else {
            prev = None;
            continue;
        };
        let push_label = |dst: &mut String, text: &str| {
            dst.extend(text.chars().filter(|&c| c != OBJECT));
        };
        match out.last_mut() {
            Some(last) if prev == Some(url) => {
                last.0.end = i + 1;
                push_label(&mut last.2, &s.text);
            }
            _ => {
                let mut label = String::new();
                push_label(&mut label, &s.text);
                out.push((i..i + 1, url, label));
            }
        }
        prev = Some(url);
    }
    out
}

/// The children of a rich paragraph: one element for each link, in the order they are read.
/// Each is keyed after the paragraph (`<key>/link-<n>`) when the paragraph has a key.
pub(crate) fn link_els(p: &Props) -> Vec<crate::el::RawEl> {
    let Some(spans) = &p.para.spans else {
        return Vec::new();
    };
    link_groups(spans)
        .into_iter()
        .enumerate()
        .map(|(n, (runs, url, label))| {
            let mut e = el::<()>()
                .role(Role::Link)
                .cursor(Cursor::Pointer)
                .focusable();
            if !label.is_empty() {
                e = e.label(label);
            }
            if let Some(color) = p.focus_ring {
                e = e.focus_ring(color);
            }
            if let Some(k) = &p.key {
                e = e.key(format!("{k}/link-{n}"));
            }
            // The runtime runs the handler when the link is pressed.
            let mut raw = e.into_raw();
            raw.props.on_link = p.on_link.clone();
            raw.props.on_link_hover = p.on_link_hover.clone();
            raw.props.link = Some(Link {
                url: url.to_string(),
                runs,
            });
            raw
        })
        .collect()
}

/// The children of a rich paragraph after its links: an `image` for each inline picture, in the
/// order of the runs. Each is keyed after the paragraph (`<key>/inline-<n>`) when it has a key.
pub(crate) fn picture_els(p: &Props) -> Vec<crate::el::RawEl> {
    let Some(spans) = &p.para.spans else {
        return Vec::new();
    };
    spans
        .iter()
        .filter_map(|s| match &s.inline {
            Some(inline @ Inline::Picture { picture, .. }) => {
                let (w, h) = inline.size();
                Some((picture, w, h))
            }
            _ => None,
        })
        .enumerate()
        .map(|(n, (picture, w, h))| {
            let mut e = image::<()>(picture).size(w, h);
            if let Some(k) = &p.key {
                e = e.key(format!("{k}/inline-{n}"));
            }
            e.into_raw()
        })
        .collect()
}

/// The runs that are inline pictures, in order: the runs the children after the links are for.
pub(crate) fn picture_runs(p: &Props) -> Vec<usize> {
    p.para.spans.as_deref().map_or_else(Vec::new, |spans| {
        spans
            .iter()
            .enumerate()
            .filter(|(_, s)| matches!(s.inline, Some(Inline::Picture { .. })))
            .map(|(i, _)| i)
            .collect()
    })
}

// ---- Geometry ----

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Background,
    Underline,
    Strike,
}

/// Something drawn for a run of a paragraph, where its letters are on one line.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Mark {
    pub kind: Kind,
    pub run: usize,
    /// Window space.
    pub rect: Rect,
}

/// Where the decorations and the links of a paragraph are.
pub(crate) struct Geometry {
    pub marks: Vec<Mark>,
    pub links: Vec<LinkGeometry>,
    /// Where each inline box and picture that is laid out is: its run and its place, in window
    /// space.
    pub inlines: Vec<(usize, Rect)>,
}

pub(crate) struct LinkGeometry {
    /// Where the link is hit: one box for each line it is on.
    pub frags: Vec<Rect>,
    /// The underline it shows while the pointer is over it.
    pub marks: Vec<Mark>,
}

/// The letters of one run on one line.
struct Piece {
    line: usize,
    run: usize,
    l: f32,
    r: f32,
    baseline: f32,
}

struct RunBox {
    ascent: f32,
    descent: f32,
    underline_offset: f32,
    thickness: f32,
    x_height: f32,
}

impl RunBox {
    fn of(m: FontMetrics) -> RunBox {
        RunBox {
            ascent: m.ascent.round(),
            descent: m.descent.round(),
            underline_offset: m.underline_offset,
            thickness: m.underline_thickness.max(1.0),
            x_height: m.x_height,
        }
    }
}

/// Where the decorations and links of the paragraph `spec` are in `layout`, whose top left
/// is at `origin`. `None` for a text with no runs.
pub(crate) fn geometry(
    fonts: &mut FontSystem,
    spec: &Spec,
    layout: &TextLayout,
    origin: Point,
) -> Option<Geometry> {
    let spans = spec.para.spans.as_deref()?;
    let drawn = |s: &Span| {
        s.underline.is_some()
            || s.strike.is_some()
            || s.background.is_some()
            || s.link.is_some()
            || s.inline.is_some()
    };
    if !spans.iter().any(drawn) {
        return Some(Geometry {
            marks: Vec::new(),
            links: Vec::new(),
            inlines: Vec::new(),
        });
    }
    let base = spec.base();
    let boxes: Vec<Option<RunBox>> = spans
        .iter()
        .map(|s| drawn(s).then(|| RunBox::of(fonts.metrics(&spec.style_of(s, &base)))))
        .collect();
    let run_box = |run: usize| boxes[run].as_ref().expect("a decorated run has metrics");

    let mut pieces: Vec<Piece> = Vec::new();
    for (line_no, line) in layout.lines.iter().enumerate() {
        let first = pieces.len();
        for of_run in layout.glyphs[line.glyphs.clone()].chunk_by(|a, b| a.run == b.run) {
            let run = usize::from(of_run[0].run).min(spans.len() - 1);
            if boxes[run].is_none() {
                continue;
            }
            let (l, r) = of_run.iter().fold((f32::MAX, f32::MIN), |(l, r), g| {
                let end = g.x + g.advance;
                (l.min(g.x.min(end)), r.max(g.x.max(end)))
            });
            match pieces[first..].iter_mut().find(|p| p.run == run) {
                Some(p) => {
                    p.l = p.l.min(l);
                    p.r = p.r.max(r);
                }
                None => pieces.push(Piece {
                    line: line_no,
                    run,
                    l,
                    r,
                    baseline: line.baseline,
                }),
            }
        }
        // Spaces that end a line hang past its edge; they are not part of what is drawn.
        let edge = line.x + line.width;
        let kept: Vec<Piece> = pieces
            .drain(first..)
            .filter_map(|mut p| {
                p.r = p.r.min(edge);
                (p.r - p.l > 0.01).then_some(p)
            })
            .collect();
        pieces.extend(kept);
    }

    let at = |x: f32, y: f32, w: f32, h: f32| Rect::new(origin.x + x, origin.y + y, w, h);
    let underline = |p: &Piece| {
        let b = run_box(p.run);
        let t = spans[p.run]
            .underline
            .and_then(|l| l.thickness)
            .unwrap_or(b.thickness);
        at(p.l, p.baseline + b.underline_offset, p.r - p.l, t)
    };
    let mut marks = Vec::new();
    let mut inlines = Vec::new();
    for p in &pieces {
        let s = &spans[p.run];
        let b = run_box(p.run);
        if let Some(inline) = &s.inline {
            let (_, h) = inline.size();
            let rect = at(p.l, p.baseline - h, p.r - p.l, h);
            if s.background.is_some() {
                marks.push(Mark {
                    kind: Kind::Background,
                    run: p.run,
                    rect,
                });
            }
            inlines.push((p.run, rect));
            continue;
        }
        if s.background.is_some() {
            marks.push(Mark {
                kind: Kind::Background,
                run: p.run,
                rect: at(
                    p.l - BACKGROUND_PAD_X,
                    p.baseline - b.ascent - BACKGROUND_PAD_Y,
                    p.r - p.l + 2.0 * BACKGROUND_PAD_X,
                    b.ascent + b.descent + 2.0 * BACKGROUND_PAD_Y,
                ),
            });
        }
        if s.underline.is_some() {
            marks.push(Mark {
                kind: Kind::Underline,
                run: p.run,
                rect: underline(p),
            });
        }
        if let Some(line) = s.strike {
            let t = line.thickness.unwrap_or(b.thickness);
            marks.push(Mark {
                kind: Kind::Strike,
                run: p.run,
                rect: at(p.l, p.baseline - b.x_height / 2.0 - t / 2.0, p.r - p.l, t),
            });
        }
    }

    let links = link_groups(spans)
        .into_iter()
        .map(|(runs, _, _)| {
            let mut frags: Vec<Rect> = Vec::new();
            let mut marks = Vec::new();
            let mut open: Option<(usize, Rect)> = None;
            for p in pieces.iter().filter(|p| runs.contains(&p.run)) {
                let (up, down) = match &spans[p.run].inline {
                    // A box or a picture stands on the baseline, as tall as it is.
                    Some(inline) => (inline.size().1, 0.0),
                    None => {
                        let b = run_box(p.run);
                        (b.ascent, b.descent)
                    }
                };
                let here = at(p.l, p.baseline - up, p.r - p.l, up + down);
                match &mut open {
                    Some((line, r)) if *line == p.line => *r = r.union(&here),
                    _ => {
                        frags.extend(open.take().map(|(_, r)| r));
                        open = Some((p.line, here));
                    }
                }
                marks.push(Mark {
                    kind: Kind::Underline,
                    run: p.run,
                    rect: underline(p),
                });
            }
            frags.extend(open.map(|(_, r)| r));
            LinkGeometry { frags, marks }
        })
        .collect();
    Some(Geometry {
        marks,
        links,
        inlines,
    })
}

/// Where what the marks of node `n` draw can reach.
pub(crate) fn reaches(n: &Node) -> impl Iterator<Item = Rect> + '_ {
    let spans = n.props.para.spans.as_deref();
    n.marks
        .iter()
        // A link keeps the underline it shows while the pointer is over it.
        .filter(move |_| spans.is_some() || n.hovered)
        .map(move |m| {
            let span = spans.map(|s| &s[m.run]);
            let line = match m.kind {
                Kind::Background => None,
                Kind::Underline => span.and_then(|s| s.underline),
                Kind::Strike => span.and_then(|s| s.strike),
            };
            match line.map(|l| l.style) {
                // The second line, or the crests of the wave, are off the plain line.
                Some(LineStyle::Double | LineStyle::Wavy) => {
                    let off = 2.0 * m.rect.h;
                    Rect::new(m.rect.x, m.rect.y - off, m.rect.w, m.rect.h + 2.0 * off)
                }
                _ => m.rect,
            }
        })
}

// ---- Paint ----

/// The colour of each run: its own, or `text`. Indexed by the glyphs' run.
pub(crate) fn run_colors(spans: &[Span], text: Color) -> Arc<[Color]> {
    if spans.is_empty() {
        return Arc::from([text]);
    }
    spans
        .iter()
        .map(|s| {
            if s.inline.is_some() {
                Color::TRANSPARENT
            } else {
                s.color.unwrap_or(text)
            }
        })
        .collect()
}

/// What is drawn behind the letters of a text node: the highlights of its runs.
pub(crate) fn paint_under(n: &Node, (dx, dy): (f32, f32), cmds: &mut Vec<Cmd>) {
    let Some(spans) = &n.props.para.spans else {
        return;
    };
    for m in n.marks.iter().filter(|m| m.kind == Kind::Background) {
        if let Some(color) = spans[m.run].background {
            let rect = moved(m.rect, dx, dy);
            cmds.push(Cmd::Rect {
                rect,
                radii: Radii::all(BACKGROUND_RADIUS).clamp_to(rect.size()),
                paint: Paint::Solid(color),
            });
        }
    }
}

/// What is drawn over the letters of a text node: underlines and strikes, and the underline
/// of the link the pointer is over.
pub(crate) fn paint_over(
    nodes: &[Node],
    i: usize,
    text: Color,
    (dx, dy): (f32, f32),
    cmds: &mut Vec<Cmd>,
) {
    let n = &nodes[i];
    let Some(spans) = &n.props.para.spans else {
        return;
    };
    // A mark is drawn as its run's line says; the underline a hovered link shows is plain.
    let line = |m: &Mark, cmds: &mut Vec<Cmd>| {
        let span = &spans[m.run];
        let (own, down) = match m.kind {
            Kind::Strike => (span.strike, false),
            _ => (span.underline, true),
        };
        let own = own.unwrap_or_default();
        let color = own.color.or(span.color).unwrap_or(text);
        let shapes = decoration::shapes(own.style, m.rect, down);
        decoration::paint(&shapes, color, (dx, dy), cmds);
    };
    for m in n.marks.iter().filter(|m| m.kind != Kind::Background) {
        line(m, cmds);
    }
    for &c in &n.children {
        if nodes[c].hovered {
            for m in nodes[c]
                .marks
                .iter()
                .filter(|m| spans[m.run].underline.is_none())
            {
                line(m, cmds);
            }
        }
    }
}

// ---- Builders ----

impl<S> El<S> {
    /// The height of each line of a text, in px; the font's own when not set.
    #[track_caller]
    pub fn line_height(mut self, height: f32) -> Self {
        self.p().para.line_height = Some(height);
        self
    }

    /// Where the lines of a text sit in its width: start (the default), center or end.
    #[track_caller]
    pub fn text_align(mut self, align: TextAlign) -> Self {
        self.p().para.align = align;
        self
    }

    /// A text with more lines than `lines` is cut there and its last line ends with "…". The
    /// tree still has all of it.
    #[track_caller]
    pub fn max_lines(mut self, lines: u32) -> Self {
        self.p().para.max_lines = Some(lines);
        self
    }

    /// The family a text is set in: the theme's text family (the default), its serif or its
    /// monospace. The runs of a `rich` paragraph take it unless they name another.
    #[track_caller]
    pub fn family(mut self, family: Family) -> Self {
        self.p().para.family = family;
        self
    }

    /// Room added after each letter of a text, in px: positive opens it up (small capitals and
    /// labels), negative tightens it (large headings). A line is that much longer for every
    /// letter in it, the last included. The runs of a `rich` paragraph take it unless they
    /// name their own.
    #[track_caller]
    pub fn letter_spacing(mut self, px: f32) -> Self {
        self.p().para.letter_spacing = px;
        self
    }

    /// The OpenType features of a text (see `FontFeatures`), laid on those it has. The runs of
    /// a `rich` paragraph take them and may add their own. A font that does not have a feature
    /// draws as it did.
    #[track_caller]
    pub fn font_features(mut self, features: FontFeatures) -> Self {
        let para = &mut self.p().para;
        para.features = para.features.merged(features);
        self
    }

    /// Figures of one width (`tnum`): a column of numbers lines up, and a number that counts
    /// does not shift what is beside it.
    #[track_caller]
    pub fn tabular_nums(self) -> Self {
        self.font_features(FontFeatures {
            tabular_nums: true,
            ..FontFeatures::NONE
        })
    }

    /// Lower case letters as small capitals, for a font that has them (`smcp`).
    #[track_caller]
    pub fn small_caps(self) -> Self {
        self.font_features(FontFeatures {
            small_caps: SmallCaps::Lower,
            ..FontFeatures::NONE
        })
    }

    /// Capitals as small capitals too (`smcp` and `c2sc`).
    #[track_caller]
    pub fn all_small_caps(self) -> Self {
        self.font_features(FontFeatures {
            small_caps: SmallCaps::All,
            ..FontFeatures::NONE
        })
    }

    /// No ligatures and no contextual alternates: the letters are drawn one by one (code, and
    /// text that is spaced out).
    #[track_caller]
    pub fn no_ligatures(self) -> Self {
        self.font_features(FontFeatures {
            ligatures: Ligatures::Off,
            ..FontFeatures::NONE
        })
    }

    /// The decorative ligatures as well as the common ones (`dlig`).
    #[track_caller]
    pub fn discretionary_ligatures(self) -> Self {
        self.font_features(FontFeatures {
            ligatures: Ligatures::Discretionary,
            ..FontFeatures::NONE
        })
    }

    /// Stylistic set `n`, 1 to 20 (`ss01` to `ss20`), for a font that has it.
    #[track_caller]
    pub fn stylistic_set(self, n: u32) -> Self {
        self.font_features(FontFeatures::NONE.with_set(n))
    }

    /// Whether a text breaks into lines to fit its width (the default). Off, it breaks at
    /// newlines only; with `max_lines` as well, a line too wide for the box ends in "…".
    #[track_caller]
    pub fn wrap(mut self, on: bool) -> Self {
        self.p().para.no_wrap = !on;
        self
    }

    /// Whether a word too long for its line is broken to fit the width (the default), or stays
    /// whole and runs past the box, as a long address does in a column that scrolls.
    #[track_caller]
    pub fn break_words(mut self, on: bool) -> Self {
        self.p().para.whole_words = !on;
        self
    }
}

impl<S: 'static> El<S> {
    /// Runs when the pointer comes over a link of this paragraph, with the link and where it
    /// is drawn, and when it leaves, with `None`. Moving from one link to the next is both.
    #[track_caller]
    pub fn on_link_hover(
        mut self,
        handler: impl Fn(&mut S, &mut Act, Option<&LinkHover>) + 'static,
    ) -> Self {
        self.p().on_link_hover = Some(Rc::new(move |s, a, h| {
            handler(crate::el::downcast_mut::<S>(s), a, h)
        }));
        self
    }

    /// Runs when a link of this paragraph is pressed, or has the focus and gets Enter, with
    /// its address. Without it (or [`El::open_links`]) a press on a link does nothing.
    #[track_caller]
    pub fn on_link(mut self, handler: impl Fn(&mut S, &mut Act, &str) + 'static) -> Self {
        self.p().on_link = Some(LinkHandler::App(Rc::new(move |s, a, url| {
            handler(crate::el::downcast_mut::<S>(s), a, url)
        })));
        self
    }

    /// A press on a link of this paragraph opens it with [`Act::open_link`]; Open Link in its
    /// menu is disabled for an address that does not open. In place of [`El::on_link`].
    #[track_caller]
    pub fn open_links(mut self) -> Self {
        self.p().on_link = Some(LinkHandler::Open);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn link_groups_strip_object_placeholders() {
        let pic = Picture::from_bytes(vec![0u8; 4]);
        let url = "https://example.org/docs";
        let spans = [
            inline_image(&pic, 14.0, 14.0).link(url),
            span("Docs").link(url),
        ];
        let groups = link_groups(&spans);
        assert_eq!(groups, vec![(0..2, url, "Docs".to_string())]);

        let raw = rich::<()>(spans).into_raw();
        let links = link_els(&raw.props);
        assert_eq!(links.len(), 1);
        assert_eq!(links[0].props.label.as_deref(), Some("Docs"));

        // An inline-only link keeps its hit target run without a U+FFFC label.
        let box_only = [inline_box(16.0, 16.0).link(url)];
        assert_eq!(link_groups(&box_only), vec![(0..1, url, String::new())]);
        let raw_box = rich::<()>(box_only).into_raw();
        let links_box = link_els(&raw_box.props);
        assert_eq!(links_box.len(), 1);
        assert_eq!(links_box[0].props.label, None);

        // Inline box between two text spans in the same link omits U+FFFC.
        let middle = [
            span("Read ").link(url),
            inline_box(10.0, 10.0).link(url),
            span("more").link(url),
        ];
        assert_eq!(link_groups(&middle), vec![(0..3, url, "Read more".into())]);
    }

    #[test]
    fn runs_fitted_sanitizes_non_finite_and_negative_inline_dimensions() {
        let pic = Picture::from_bytes(vec![0u8; 4]);
        let el = rich::<()>([
            span("a"),
            inline_box(f32::NAN, f32::INFINITY),
            inline_box(f32::NEG_INFINITY, -12.0),
            inline_box(16.0, f32::MAX),
            inline_image(&pic, -5.0, f32::NAN),
            span("b"),
        ])
        .into_raw();
        let mut fonts = FontSystem::new();
        let spec = Spec::of(&el.props, Direction::Ltr, Families::default());
        let runs = spec.runs_fitted(&mut fonts);
        assert_eq!(runs.len(), 6);
        for (i, run) in runs.iter().enumerate() {
            assert!(
                run.style.size.is_finite() && run.style.size > 0.0,
                "run {i} size: {}",
                run.style.size
            );
            assert!(
                run.style.letter_spacing.is_finite(),
                "run {i} letter_spacing: {}",
                run.style.letter_spacing
            );
        }
    }
}
