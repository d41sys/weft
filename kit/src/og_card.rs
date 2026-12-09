//! [`OgCard`]: a link drawn as its own preview, from the page's Open Graph data: the cover
//! image, the site's icon and name, the title and the description.
//!
//! The kit fetches nothing: the app reads the page's `og:` tags and loads the two pictures, and
//! hands them over in an [`OgData`]; while it does, the card shows its skeleton
//! ([`OgCard::loading`]).

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Cx, El, Family, ImageFit, Key, Picture, Role, col, icon, image, row, text,
};

use crate::card::{Card, CardStyle, card_frame};
use crate::look::Action;
use crate::progress::Skeleton;

/// What a page says of itself in its Open Graph tags, with the pictures loaded.
#[derive(Clone, Debug, Default)]
pub struct OgData {
    /// The page's address.
    pub url: String,
    /// The site's name (`og:site_name`, or the host of `url`).
    pub site: String,
    /// `og:title`.
    pub title: Option<String>,
    /// `og:description`.
    pub description: Option<String>,
    /// `og:image`, loaded.
    pub cover: Option<Picture>,
    /// The site's icon, loaded.
    pub favicon: Option<Picture>,
}

impl OgData {
    /// The data of the page at `url`; the site is its host until [`OgData::site`] names it.
    pub fn new(url: impl Into<String>) -> OgData {
        let url = url.into();
        OgData {
            site: og_host(&url).to_string(),
            url,
            ..OgData::default()
        }
    }

    /// The site's name.
    pub fn site(mut self, name: impl Into<String>) -> Self {
        self.site = name.into();
        self
    }

    /// The title.
    pub fn title(mut self, words: impl Into<String>) -> Self {
        self.title = Some(words.into());
        self
    }

    /// The description.
    pub fn description(mut self, words: impl Into<String>) -> Self {
        self.description = Some(words.into());
        self
    }

    /// The cover picture.
    pub fn cover(mut self, picture: Picture) -> Self {
        self.cover = Some(picture);
        self
    }

    /// The site's icon.
    pub fn favicon(mut self, picture: Picture) -> Self {
        self.favicon = Some(picture);
        self
    }
}

/// The host of `url`: what is between `//` and the next `/`, `?` or `#`, without a `www.`.
/// A string with no `//` is taken as starting with the host.
pub fn og_host(url: &str) -> &str {
    let rest = url.split_once("//").map_or(url, |(_, r)| r);
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let host = &rest[..end];
    let host = host.rsplit_once('@').map_or(host, |(_, h)| h);
    host.strip_prefix("www.").unwrap_or(host)
}

/// Where the cover sits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OgDirection {
    /// Above the words.
    #[default]
    Column,
    /// Before the words (on the left in a left-to-right layout).
    Row,
    /// After the words.
    RowReverse,
}

/// How big the card is: the cover and the text step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OgSize {
    /// Small: a short cover and small text.
    S,
    /// Medium.
    #[default]
    M,
    /// Large.
    L,
}

impl OgSize {
    /// The cover's height in a column, its width in a row, px.
    fn cover(self) -> f32 {
        match self {
            OgSize::S => 96.0,
            OgSize::M => 140.0,
            OgSize::L => 200.0,
        }
    }
}

/// A part of the card that can be left out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OgPart {
    /// The cover picture.
    Cover,
    /// The site's icon and name.
    Site,
    /// The title.
    Title,
    /// The description.
    Description,
    /// The page's address.
    Url,
}

/// A link preview; pressing it runs `on_press` (where the app opens `url`). See the module.
pub struct OgCard<S> {
    key: Key,
    data: OgData,
    direction: OgDirection,
    size: OgSize,
    hidden: Vec<OgPart>,
    loading: bool,
    on_press: Option<Action<S>>,
}

impl<S: 'static> OgCard<S> {
    /// The card for `data`.
    pub fn new(key: impl Into<Key>, data: OgData) -> OgCard<S> {
        OgCard {
            key: key.into(),
            data,
            direction: OgDirection::Column,
            size: OgSize::M,
            hidden: Vec::new(),
            loading: false,
            on_press: None,
        }
    }

    /// Where the cover sits (above by default).
    pub fn direction(mut self, direction: OgDirection) -> Self {
        self.direction = direction;
        self
    }

    /// How big the card is.
    pub fn size(mut self, size: OgSize) -> Self {
        self.size = size;
        self
    }

    /// Leaves `part` out, though the data has it.
    pub fn hide(mut self, part: OgPart) -> Self {
        self.hidden.push(part);
        self
    }

    /// Shows the skeleton of the card while the app loads the data; tools hear it as busy and
    /// named by the site.
    pub fn loading(mut self, on: bool) -> Self {
        self.loading = on;
        self
    }

    /// Called when the card is pressed.
    pub fn on_press(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_press = Some(Rc::new(f));
        self
    }

    fn shows(&self, part: OgPart) -> bool {
        !self.hidden.contains(&part)
    }

    fn frame(&self, cover: Option<El<S>>, words: El<S>) -> El<S> {
        let base = match self.direction {
            OgDirection::Column => col(),
            OgDirection::Row | OgDirection::RowReverse => row().align(Align::Stretch),
        }
        .w_full();
        match (cover, self.direction) {
            (None, _) => base.child(words),
            (Some(c), OgDirection::RowReverse) => base.child(words).child(c),
            (Some(c), _) => base.child(c).child(words),
        }
    }

    fn cover_box(&self) -> El<S> {
        let along = self.size.cover();
        match self.direction {
            OgDirection::Column => weft::el().w_full().h(along),
            _ => weft::el().w(along).shrink(0.0).min_h(along * 0.75),
        }
        .clip()
    }

    /// Builds the card.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let (title_size, body_size) = match self.size {
            OgSize::S => (t.text.sm.size, t.text.xs.size),
            OgSize::M => (t.text.md.size, t.text.sm.size),
            OgSize::L => (t.text.lg.size, t.text.md.size),
        };

        if self.loading {
            let cover = self.shows(OgPart::Cover).then(|| {
                self.cover_box()
                    .child(Skeleton::rect(self.size.cover()).radius(0.0).build(cx))
            });
            let words = col()
                .grow(1.0)
                .min_w(0.0)
                .pad(t.spacing.s3)
                .gap(8.0)
                .child(
                    row()
                        .align(Align::Center)
                        .gap(6.0)
                        .child(Skeleton::circle(16.0).build(cx))
                        .child(Skeleton::rect(11.0).w(92.0).build(cx)),
                )
                .child(Skeleton::rect(title_size).w(210.0).build(cx))
                .child(Skeleton::text(2).build(cx));
            return card_frame(t, CardStyle::Raised, self.frame(cover, words))
                .key(self.key.clone())
                .role(Role::ProgressBar)
                .label(self.data.site.clone())
                .busy(true)
                .w_full()
                .clip();
        }

        let cover = match (&self.data.cover, self.shows(OgPart::Cover)) {
            (Some(p), true) => Some(
                self.cover_box()
                    .child(image(p).w_full().h_full().fit(ImageFit::Cover)),
            ),
            _ => None,
        };
        let mut words = col().grow(1.0).min_w(0.0).pad(t.spacing.s3).gap(6.0);
        if self.shows(OgPart::Site) {
            let mark = match &self.data.favicon {
                Some(p) => image(p).size(16.0, 16.0).radius(t.radii.small).clip(),
                None => icon(Builtin::Globe).size(14.0).color(c.text_muted).el(),
            };
            words = words.child(
                row()
                    .align(Align::Center)
                    .gap(6.0)
                    .child(mark.shrink(0.0))
                    .child(
                        text(self.data.site.clone())
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.medium)
                            .color(c.text_muted)
                            .max_lines(1),
                    ),
            );
        }
        if let (Some(title), true) = (&self.data.title, self.shows(OgPart::Title)) {
            words = words.child(
                text(title.clone())
                    .font_size(title_size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong)
                    .max_lines(2),
            );
        }
        if let (Some(d), true) = (&self.data.description, self.shows(OgPart::Description)) {
            words = words.child(
                text(d.clone())
                    .font_size(body_size)
                    .color(c.text_muted)
                    .max_lines(2),
            );
        }
        if self.shows(OgPart::Url) && !self.data.url.is_empty() {
            words = words.child(
                text(self.data.url.clone())
                    .font_size(t.text.xs.size)
                    .family(Family::Mono)
                    .color(c.text_muted)
                    .max_lines(1),
            );
        }
        let label = self
            .data
            .title
            .clone()
            .unwrap_or_else(|| self.data.site.clone());
        let on_press = self.on_press.clone();
        let body = self.frame(cover, words);
        let mut card = Card::new().key(self.key).pad(0.0).child(body);
        if let Some(f) = on_press {
            card = card.on_press(label, move |s, a| f(s, a));
        }
        card.build(cx).w_full().clip().describe(self.data.url)
    }
}

#[cfg(test)]
mod tests {
    use super::og_host;

    #[test]
    fn the_host_is_read_from_any_address() {
        assert_eq!(og_host("https://www.example.com/about?x#y"), "example.com");
        assert_eq!(og_host("http://user@weft.dev:8080/a"), "weft.dev:8080");
        assert_eq!(og_host("weft.dev/blog"), "weft.dev");
        assert_eq!(og_host(""), "");
    }
}
