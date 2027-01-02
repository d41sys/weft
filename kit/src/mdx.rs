//! MDX: components written in Markdown, drawn by builders registered by name: [`Mdx`].
//!
//! [`Mdx::kit`] has a builder for each of these; every word they show comes from the text:
//!
//! | Name | Attributes | Body |
//! |---|---|---|
//! | `Tag` | `label`, `tone`, `size` (`s` `m` `l`) | the label, without `label` |
//! | `Button` | `label`, `variant` (`primary` `secondary` `outline` `ghost`), `size` (`xs` `compact` `s` `m` `l`), `danger`, `href` | the label, without `label` |
//! | `Card` | `style` (`raised` `panel` `sunken`), `tone` | Markdown, with components |
//! | `Banner`, `Feedback` | `tone`, `title`, `variant` (`callout`) | the message |
//! | `CodeBlock` | `lang`, `filename`, `copy` (the copy button's name), `copied`, `numbers`, `highlight` (`3` or `2-4`), `diff` | the code |
//! | `HeadingLink` | `link` (the link button's name), `level`, `slug`, `base` | the heading |
//! | `Media`, `Image` | `src`, `alt` | — |
//! | `Math`, `Latex` | `expr`, `inline`, `display` (`false`), `tag`, `framed`, `size` (`s` `m` `l`) | TeX source, without `expr` |
//!
//! `tone` is one of `neutral`, `accent` (or `info`, `brand`), `success`, `warning` and `danger`
//! (or `error`). A press on a `Button` with an `href` goes to [`Mdx::on_link`], and so do the
//! links of the Markdown the `Mdx` is put on; a `Media` picture is the one [`Mdx::images`] makes
//! of its `src`, or its `alt` as text.
//!
//! A component is a block of its own: its opening tag is alone on its line (`<Tag label="New" />`,
//! or `<Card>`, the body, and `</Card>` on lines of their own), and its body has no blank line.
//! `<Tag>New</Tag>` on one line is a paragraph with HTML in it, as CommonMark reads it, and is
//! drawn as written.

use std::collections::HashMap;
use std::ops::RangeInclusive;
use std::rc::Rc;

use weft::{Act, Cx, El, ImageFit, Picture, Role, col, image, row, text};
use weft_md::{Component, Markdown};

use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::card::{Card, CardStyle};
use crate::choice::Tone;
use crate::code_block::CodeBlock;
use crate::heading_link::HeadingLink;
use crate::math::Math;
use crate::surface::{Banner, BannerVariant};
use crate::tag::{Tag, TagSize};

type Builder<S> = Rc<dyn Fn(&Cx, &Component) -> El<S>>;
type LinkFn<S> = Rc<dyn Fn(&mut S, &mut Act, &str)>;
type ImageFn = Rc<dyn Fn(&str) -> Option<Picture>>;

/// The kit's own builders, which read the `Mdx`'s link and picture handlers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KitPart {
    Tag,
    Button,
    Card,
    Banner,
    CodeBlock,
    HeadingLink,
    Media,
    Math,
}

enum Entry<S> {
    Kit(KitPart),
    App(Builder<S>),
}

impl<S> Clone for Entry<S> {
    fn clone(&self) -> Self {
        match self {
            Entry::Kit(p) => Entry::Kit(*p),
            Entry::App(f) => Entry::App(Rc::clone(f)),
        }
    }
}

/// How many components may be in one another before the body of the innermost is drawn as it is
/// written.
const MAX_NESTED: usize = 16;

/// A registry of component builders by name, put on a [`Markdown`] with [`Mdx::apply`]: a
/// component written in the text (`<Card tone="success">…</Card>`, see [`Component`]) is drawn
/// by the builder of its name, and one with no builder is drawn as written. Cloning is cheap.
///
/// ```
/// use weft::{El, text};
/// use weft_kit::Mdx;
/// use weft_md::Markdown;
///
/// struct App;
/// let mdx = Mdx::<App>::kit()
///     .register("Hello", |_, c| text(format!("Hello, {}", c.attr("name").unwrap_or(""))));
/// let mut md = mdx.apply(Markdown::new());
/// md.set("<Hello name=\"Ada\" />\n");
/// assert!(mdx.has("Hello") && mdx.has("Card"));
/// ```
pub struct Mdx<S> {
    entries: Rc<HashMap<String, Entry<S>>>,
    link: Option<LinkFn<S>>,
    images: Option<ImageFn>,
    /// How many components are around what this draws.
    depth: usize,
}

impl<S> Clone for Mdx<S> {
    fn clone(&self) -> Self {
        Mdx {
            entries: Rc::clone(&self.entries),
            link: self.link.clone(),
            images: self.images.clone(),
            depth: self.depth,
        }
    }
}

impl<S> Default for Mdx<S> {
    fn default() -> Self {
        Mdx::new()
    }
}

impl<S> Mdx<S> {
    /// A registry with no builders.
    pub fn new() -> Mdx<S> {
        Mdx {
            entries: Rc::new(HashMap::new()),
            link: None,
            images: None,
            depth: 0,
        }
    }

    /// A registry with the kit's builders (see the module's table).
    pub fn kit() -> Mdx<S> {
        let parts = [
            ("Tag", KitPart::Tag),
            ("Button", KitPart::Button),
            ("Card", KitPart::Card),
            ("Banner", KitPart::Banner),
            ("Feedback", KitPart::Banner),
            ("CodeBlock", KitPart::CodeBlock),
            ("HeadingLink", KitPart::HeadingLink),
            ("Media", KitPart::Media),
            ("Image", KitPart::Media),
            ("Math", KitPart::Math),
            ("Latex", KitPart::Math),
        ];
        Mdx {
            entries: Rc::new(
                parts
                    .into_iter()
                    .map(|(n, p)| (n.to_string(), Entry::Kit(p)))
                    .collect(),
            ),
            link: None,
            images: None,
            depth: 0,
        }
    }

    /// Draws the component `name` with `f`, in place of the builder it had.
    pub fn register(
        mut self,
        name: impl Into<String>,
        f: impl Fn(&Cx, &Component) -> El<S> + 'static,
    ) -> Self {
        Rc::make_mut(&mut self.entries).insert(name.into(), Entry::App(Rc::new(f)));
        self
    }

    /// Takes the builder of `name` out: the component is drawn as written.
    pub fn unregister(mut self, name: &str) -> Self {
        Rc::make_mut(&mut self.entries).remove(name);
        self
    }

    /// Whether `name` has a builder.
    pub fn has(&self, name: &str) -> bool {
        self.entries.contains_key(name)
    }

    /// The names that have a builder, in no order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }

    /// What a link does: a `Button`'s `href` and the links of the Markdown. Without it a link is
    /// opened with [`Act::open_link`], which drops all but `http:`, `https:` and `mailto:`
    /// addresses; an app that wants more opens them here with [`Act::open_url`].
    /// [`Router::link_handler`](crate::Router::link_handler) sends the app's own addresses to its
    /// screens.
    pub fn on_link(mut self, f: impl Fn(&mut S, &mut Act, &str) + 'static) -> Self {
        self.link = Some(Rc::new(f));
        self
    }

    /// The picture of a `Media`'s `src`; it must give the same `Picture` for the same address,
    /// as [`Markdown::on_image`] must.
    pub fn images(mut self, f: impl Fn(&str) -> Option<Picture> + 'static) -> Self {
        self.images = Some(Rc::new(f));
        self
    }
}

impl<S: 'static> Mdx<S> {
    /// Puts the registry on `md`: its components are drawn by the builders, and its links go to
    /// [`Mdx::on_link`] (or [`Act::open_link`]).
    pub fn apply(&self, md: Markdown<S>) -> Markdown<S> {
        let mdx = self.clone();
        let md = md.on_component(move |cx, c| mdx.build(cx, c));
        match self.link.clone() {
            Some(link) => md.on_link(move |s, a, url| link(s, a, url)),
            None => md.open_links(),
        }
    }

    /// The element of `c`, or `None` when its name has no builder.
    pub fn build(&self, cx: &Cx, c: &Component) -> Option<El<S>> {
        Some(match self.entries.get(&c.name)? {
            Entry::App(f) => f(cx, c),
            Entry::Kit(p) => self.kit_part(*p, cx, c),
        })
    }

    fn kit_part(&self, part: KitPart, cx: &Cx, c: &Component) -> El<S> {
        let key = &c.key;
        let words = || c.attr("label").unwrap_or(&c.body).trim().to_string();
        let tone = c.attr("tone").and_then(tone_attr);
        match part {
            KitPart::Tag => {
                let mut tag = Tag::new(words())
                    .key(format!("{key}:tag"))
                    .tone(tone.unwrap_or_default());
                if let Some(size) = c.attr("size").and_then(tag_size_attr) {
                    tag = tag.size(size);
                }
                // At the start of the line, at its own width, as the words round it are.
                row().child(tag.build(cx))
            }
            KitPart::Button => {
                let mut b = Button::new(format!("{key}:button"), words()).danger(c.flag("danger"));
                if let Some(v) = c.attr("variant").and_then(variant_attr) {
                    b = b.variant(v);
                }
                if let Some(size) = c.attr("size").and_then(button_size_attr) {
                    b = b.size(size);
                }
                if let Some(href) = c.attr("href") {
                    let (link, href) = (self.link.clone(), href.to_string());
                    b = b.on_press(move |s, a: &mut Act| match &link {
                        Some(link) => link(s, a, &href),
                        None => a.open_link(&href),
                    });
                }
                row().child(b.build(cx))
            }
            KitPart::Card => {
                let style = match (c.attr("style"), tone) {
                    (_, Some(tone)) => CardStyle::Tone(tone),
                    (Some("panel"), _) => CardStyle::Panel,
                    (Some("sunken"), _) => CardStyle::Sunken,
                    _ => CardStyle::Raised,
                };
                Card::new()
                    .key(format!("{key}:card"))
                    .style(style)
                    .child(self.body(cx, c))
                    .build(cx)
            }
            KitPart::Banner => {
                let mut b = Banner::new(
                    format!("{key}:banner"),
                    tone.unwrap_or(Tone::Accent),
                    c.body.trim(),
                );
                if c.attr("variant") == Some("callout") {
                    b = b.variant(BannerVariant::Callout);
                }
                if let Some(title) = c.attr("title") {
                    b = b.title(title);
                }
                b.build(cx)
            }
            KitPart::CodeBlock => {
                let lang = c.attr("lang").or(c.attr("language")).unwrap_or("");
                let mut code = CodeBlock::new(format!("{key}:code"), lang, c.body.as_str())
                    .line_numbers(c.flag("numbers"))
                    .diff(c.flag("diff"));
                if let Some(name) = c.attr("filename") {
                    code = code.filename(name);
                }
                if let Some(label) = c.attr("copy") {
                    code = code.copy(label, c.flag("copied"));
                }
                if let Some(lines) = c.attr("highlight").and_then(line_range) {
                    code = code.highlight(lines);
                }
                if let Some(tone) = tone {
                    code = code.tone(tone);
                }
                code.build(cx)
            }
            KitPart::HeadingLink => {
                let words = c.attr("title").unwrap_or(&c.body).trim().to_string();
                let mut h = HeadingLink::new(
                    format!("{key}:heading"),
                    words,
                    c.attr("link").unwrap_or(""),
                );
                if let Some(level) = c.attr("level").and_then(|l| l.parse().ok()) {
                    h = h.level(level);
                }
                if let Some(slug) = c.attr("slug") {
                    h = h.slug(slug);
                }
                if let Some(base) = c.attr("base") {
                    h = h.base(base);
                }
                h.build(cx)
            }
            KitPart::Media => {
                let src = c.attr("src").unwrap_or("");
                let alt = c.attr("alt").unwrap_or("");
                match self.images.as_ref().and_then(|f| f(src)) {
                    Some(p) => image(&p)
                        .key(format!("{key}:media"))
                        .fit(ImageFit::Contain)
                        .radius(cx.theme().radii.medium)
                        .role(Role::Image)
                        .label(alt),
                    None => text(alt)
                        .key(format!("{key}:media"))
                        .font_size(cx.theme().text.sm.size)
                        .color(cx.theme().colors.text_muted),
                }
            }
            KitPart::Math => {
                let expr = c.attr("expr").unwrap_or(&c.body).trim();
                let mut m = Math::new(format!("{key}:math"), expr);
                let inline = c.flag("inline")
                    || c.attr("display")
                        .is_some_and(|v| v.eq_ignore_ascii_case("false"));
                if inline {
                    m = m.inline();
                } else if c.flag("display")
                    || c.attr("display")
                        .is_some_and(|v| v.eq_ignore_ascii_case("true"))
                {
                    m = m.display(true);
                }
                if let Some(tag) = c.attr("tag") {
                    m = m.tag(tag);
                }
                if c.flag("framed") {
                    m = m.framed(true);
                }
                if let Some(sz) = c.attr("size").and_then(|s| math_size_attr(s, cx)) {
                    m = m.font_size(sz);
                }
                m.build(cx)
            }
        }
    }

    /// The body of `c` as Markdown, with this registry on it, keyed under the component.
    fn body(&self, cx: &Cx, c: &Component) -> El<S> {
        if c.body.trim().is_empty() {
            return col();
        }
        if self.depth >= MAX_NESTED {
            return text(c.body.trim());
        }
        let mut inner = self.clone();
        inner.depth += 1;
        let mut md = inner.apply(Markdown::new().key(format!("{}:body", c.key)));
        md.set(&c.body);
        md.view(cx)
    }
}

/// The tone a `tone` attribute names.
fn tone_attr(words: &str) -> Option<Tone> {
    Some(match words.trim().to_ascii_lowercase().as_str() {
        "neutral" => Tone::Neutral,
        "accent" | "info" | "brand" => Tone::Accent,
        "success" => Tone::Success,
        "warning" => Tone::Warning,
        "danger" | "error" => Tone::Danger,
        _ => return None,
    })
}

/// The button variant a `variant` attribute names.
fn variant_attr(words: &str) -> Option<ButtonVariant> {
    Some(match words.trim().to_ascii_lowercase().as_str() {
        "primary" => ButtonVariant::Primary,
        "secondary" => ButtonVariant::Secondary,
        "outline" | "tertiary" => ButtonVariant::Outline,
        "ghost" => ButtonVariant::Ghost,
        _ => return None,
    })
}

/// The button size a `size` attribute names.
fn button_size_attr(words: &str) -> Option<ButtonSize> {
    Some(match words.trim().to_ascii_lowercase().as_str() {
        "xs" => ButtonSize::XSmall,
        "compact" => ButtonSize::Compact,
        "s" | "small" => ButtonSize::Small,
        "m" | "medium" => ButtonSize::Medium,
        "l" | "large" => ButtonSize::Large,
        _ => return None,
    })
}

/// The tag size a `size` attribute names.
fn tag_size_attr(words: &str) -> Option<TagSize> {
    Some(match words.trim().to_ascii_lowercase().as_str() {
        "s" | "small" => TagSize::Small,
        "m" | "medium" => TagSize::Medium,
        "l" | "large" => TagSize::Large,
        _ => return None,
    })
}

fn math_size_attr(words: &str, cx: &Cx) -> Option<f32> {
    let base = cx.theme().text.md.size;
    Some(match words.trim().to_ascii_lowercase().as_str() {
        "s" | "small" => base * 0.95,
        "m" | "medium" => base * 1.15,
        "l" | "large" => base * 1.4,
        _ => return None,
    })
}

/// The lines `3` or `2-4` (from 1, first to last) name.
fn line_range(words: &str) -> Option<RangeInclusive<usize>> {
    let (a, b) = words.split_once('-').unwrap_or((words, words));
    let (a, b) = (a.trim().parse().ok()?, b.trim().parse().ok()?);
    (a >= 1 && a <= b).then_some(a..=b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attributes_name_tones_variants_and_sizes() {
        assert_eq!(tone_attr("Info"), Some(Tone::Accent));
        assert_eq!(tone_attr("error"), Some(Tone::Danger));
        assert_eq!(tone_attr("loud"), None);
        assert_eq!(variant_attr("ghost"), Some(ButtonVariant::Ghost));
        assert_eq!(button_size_attr("xs"), Some(ButtonSize::XSmall));
        assert_eq!(tag_size_attr("l"), Some(TagSize::Large));
        assert_eq!(tag_size_attr("xl"), None);
    }

    #[test]
    fn a_highlight_names_one_line_or_a_run() {
        assert_eq!(line_range("3"), Some(3..=3));
        assert_eq!(line_range("2 - 4"), Some(2..=4));
        assert_eq!(line_range("4-2"), None);
        assert_eq!(line_range("0"), None);
        assert_eq!(line_range("a-b"), None);
    }

    #[test]
    fn registering_replaces_a_kit_builder_and_unregistering_removes_it() {
        let mdx = Mdx::<()>::kit()
            .register("Card", |_, _| col())
            .unregister("Image");
        assert!(mdx.has("Card") && mdx.has("Media") && !mdx.has("Image"));
        assert!(matches!(mdx.entries.get("Card"), Some(Entry::App(_))));
        assert!(Mdx::<()>::new().names().next().is_none());
    }
}
