//! [`Brand`], the brand marks the kit bundles, and [`BrandMark`], one drawn at a height in the
//! brand's colour or in the text colour.
//!
//! NOTICE: the drawings in `brand_marks/*.svg` are the Simple Icons paths
//! (<https://simpleicons.org>, `simple-icons` 13.21.0; Mistral AI and DeepSeek from 16.40.0),
//! dedicated to the public domain under CC0 1.0, and xAI's from Lobe Icons
//! (`@lobehub/icons-static-svg` 1.107.0, MIT, © 2023 LobeHub); the colours are Simple Icons'
//! brand hexes. The wordmarks (Visa, Discover, Apple Pay, Google Pay, Mastercard) have their
//! `viewBox` trimmed to the drawing. The marks remain trademarks of their owners. See
//! `brand_marks/NOTICE` and the repository's NOTICE.

use std::sync::LazyLock;

use weft::{Color, ColorExt, Cx, El, Icon, icon};

/// A brand whose mark the kit bundles (from `simple-icons`, CC0 1.0, and one from Lobe Icons,
/// MIT).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Brand {
    /// American Express.
    AmericanExpress,
    /// Anthropic.
    Anthropic,
    /// Apple.
    Apple,
    /// Apple Pay.
    ApplePay,
    /// Bluesky.
    Bluesky,
    /// DeepSeek.
    DeepSeek,
    /// Discord.
    Discord,
    /// Discover.
    Discover,
    /// Facebook.
    Facebook,
    /// GitHub.
    GitHub,
    /// Google.
    Google,
    /// Google Gemini.
    GoogleGemini,
    /// Google Pay.
    GooglePay,
    /// Instagram.
    Instagram,
    /// LinkedIn.
    LinkedIn,
    /// Mastercard.
    Mastercard,
    /// Mastodon.
    Mastodon,
    /// Meta.
    Meta,
    /// Mistral AI.
    MistralAi,
    /// Ollama.
    Ollama,
    /// OpenAI.
    OpenAi,
    /// PayPal.
    PayPal,
    /// Reddit.
    Reddit,
    /// Stripe.
    Stripe,
    /// Telegram.
    Telegram,
    /// Threads.
    Threads,
    /// Visa.
    Visa,
    /// X (formerly Twitter).
    X,
    /// xAI.
    XAi,
    /// YouTube.
    YouTube,
}

/// Each brand's file and hex (Simple Icons'; xAI's mark is black), in the order of the enum.
const MARKS: [(&str, &str, u32); 30] = [
    (
        "americanexpress",
        include_str!("brand_marks/americanexpress.svg"),
        0x2E77BC,
    ),
    (
        "anthropic",
        include_str!("brand_marks/anthropic.svg"),
        0x191919,
    ),
    ("apple", include_str!("brand_marks/apple.svg"), 0x000000),
    (
        "applepay",
        include_str!("brand_marks/applepay.svg"),
        0x000000,
    ),
    ("bluesky", include_str!("brand_marks/bluesky.svg"), 0x0285FF),
    (
        "deepseek",
        include_str!("brand_marks/deepseek.svg"),
        0x5786FE,
    ),
    ("discord", include_str!("brand_marks/discord.svg"), 0x5865F2),
    (
        "discover",
        include_str!("brand_marks/discover.svg"),
        0xFF6000,
    ),
    (
        "facebook",
        include_str!("brand_marks/facebook.svg"),
        0x0866FF,
    ),
    ("github", include_str!("brand_marks/github.svg"), 0x181717),
    ("google", include_str!("brand_marks/google.svg"), 0x4285F4),
    (
        "googlegemini",
        include_str!("brand_marks/googlegemini.svg"),
        0x8E75B2,
    ),
    (
        "googlepay",
        include_str!("brand_marks/googlepay.svg"),
        0x4285F4,
    ),
    (
        "instagram",
        include_str!("brand_marks/instagram.svg"),
        0xFF0069,
    ),
    (
        "linkedin",
        include_str!("brand_marks/linkedin.svg"),
        0x0A66C2,
    ),
    (
        "mastercard",
        include_str!("brand_marks/mastercard.svg"),
        0xEB001B,
    ),
    (
        "mastodon",
        include_str!("brand_marks/mastodon.svg"),
        0x6364FF,
    ),
    ("meta", include_str!("brand_marks/meta.svg"), 0x0467DF),
    (
        "mistralai",
        include_str!("brand_marks/mistralai.svg"),
        0xFA520F,
    ),
    ("ollama", include_str!("brand_marks/ollama.svg"), 0x000000),
    ("openai", include_str!("brand_marks/openai.svg"), 0x412991),
    ("paypal", include_str!("brand_marks/paypal.svg"), 0x003087),
    ("reddit", include_str!("brand_marks/reddit.svg"), 0xFF4500),
    ("stripe", include_str!("brand_marks/stripe.svg"), 0x635BFF),
    (
        "telegram",
        include_str!("brand_marks/telegram.svg"),
        0x26A5E4,
    ),
    ("threads", include_str!("brand_marks/threads.svg"), 0x000000),
    ("visa", include_str!("brand_marks/visa.svg"), 0x1A1F71),
    ("x", include_str!("brand_marks/x.svg"), 0x000000),
    ("xai", include_str!("brand_marks/xai.svg"), 0x000000),
    ("youtube", include_str!("brand_marks/youtube.svg"), 0xFF0000),
];

impl Brand {
    /// Every bundled brand, in the order of the enum.
    pub const ALL: [Brand; 30] = [
        Brand::AmericanExpress,
        Brand::Anthropic,
        Brand::Apple,
        Brand::ApplePay,
        Brand::Bluesky,
        Brand::DeepSeek,
        Brand::Discord,
        Brand::Discover,
        Brand::Facebook,
        Brand::GitHub,
        Brand::Google,
        Brand::GoogleGemini,
        Brand::GooglePay,
        Brand::Instagram,
        Brand::LinkedIn,
        Brand::Mastercard,
        Brand::Mastodon,
        Brand::Meta,
        Brand::MistralAi,
        Brand::Ollama,
        Brand::OpenAi,
        Brand::PayPal,
        Brand::Reddit,
        Brand::Stripe,
        Brand::Telegram,
        Brand::Threads,
        Brand::Visa,
        Brand::X,
        Brand::XAi,
        Brand::YouTube,
    ];

    /// The brand's mark. A wordmark's drawing is wider than it is tall (`Icon::view_size`).
    pub fn icon(self) -> Icon {
        static SET: LazyLock<Vec<Icon>> = LazyLock::new(|| {
            MARKS
                .iter()
                .map(|(name, src, _)| {
                    Icon::from_svg(name, src).expect("a bundled brand mark parses")
                })
                .collect()
        });
        SET[self as usize].clone()
    }

    /// The brand's colour, as Simple Icons gives it.
    pub fn color(self) -> Color {
        Color::hex(MARKS[self as usize].2)
    }

    /// Whether the brand's mark is several colours (Mastercard's two circles, Google's four,
    /// Gemini's and Meta's gradients), which one Simple Icons hex cannot draw as the owner's
    /// guidelines allow: it defaults to [`MarkInk::Mono`].
    pub fn many_colours(self) -> bool {
        matches!(
            self,
            Brand::Discover
                | Brand::Google
                | Brand::GoogleGemini
                | Brand::GooglePay
                | Brand::Instagram
                | Brand::Mastercard
                | Brand::Meta
                | Brand::PayPal
        )
    }
}

impl From<Brand> for Icon {
    fn from(b: Brand) -> Icon {
        b.icon()
    }
}

/// How a [`BrandMark`] is coloured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkInk {
    /// The brand's colour; a colour too dark or too light to read on the surface under the
    /// mark (a black mark in a dark theme) takes the text colour.
    Brand,
    /// The theme's strong text colour, for a quiet row of marks and for a brand of many
    /// colours.
    Mono,
}

/// A brand's mark drawn `height` px tall and as wide as its drawing is (a wordmark is wider
/// than a mark), in the brand's colour or the text colour.
pub struct BrandMark {
    brand: Brand,
    label: String,
    height: f32,
    ink: Option<MarkInk>,
    surface: Option<Color>,
}

impl BrandMark {
    /// `brand`'s mark, named `label` for assistive tools (the app's words, `"Visa"`); an empty
    /// label makes it decoration, for a mark beside words that already name the brand.
    pub fn new(brand: Brand, label: impl Into<String>) -> BrandMark {
        BrandMark {
            brand,
            label: label.into(),
            height: 16.0,
            ink: None,
            surface: None,
        }
    }

    /// The mark's height in logical px (default 16).
    pub fn height(mut self, px: f32) -> Self {
        self.height = px.max(1.0);
        self
    }

    /// How the mark is coloured: by default [`MarkInk::Mono`] for a brand of many colours
    /// ([`Brand::many_colours`]), else [`MarkInk::Brand`].
    pub fn ink(mut self, ink: MarkInk) -> Self {
        self.ink = Some(ink);
        self
    }

    /// The fill under the mark, which the brand's colour has to stand out from (default the
    /// theme's `raised`, a card's).
    pub fn on(mut self, surface: Color) -> Self {
        self.surface = Some(surface);
        self
    }

    /// Builds the mark.
    pub fn build<S>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let brand = self.brand.color();
        let surface = self.surface.unwrap_or(c.raised);
        let ink = self.ink.unwrap_or(if self.brand.many_colours() {
            MarkInk::Mono
        } else {
            MarkInk::Brand
        });
        let color = match ink {
            MarkInk::Brand if brand.contrast(surface) >= 3.0 => brand,
            MarkInk::Brand | MarkInk::Mono => c.text_strong,
        };
        let mark = self.brand.icon();
        let (vw, vh) = mark.view_size();
        let width = (self.height * vw / vh).round();
        let mut el = icon(mark).color(color);
        if !self.label.is_empty() {
            el = el.label(self.label);
        }
        el.el().size(width, self.height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_brand_mark_parses() {
        for b in Brand::ALL {
            let (w, h) = b.icon().view_size();
            // Wordmarks keep Simple Icons' width and trim the empty rows above and below.
            assert_eq!(w, 24.0, "{b:?}");
            assert!(h > 0.0 && h <= 24.0, "{b:?}: {h}");
        }
    }
}
