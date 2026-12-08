//! [`Logo`]: a brand's mark and its name set beside it, at a size, optionally a link.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Cx, El, Family, Key, Picture, Role, el, icon, image, row, text};

use crate::look::{Action, pressable};

/// The size of a [`Logo`]: the height of its mark.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LogoSize {
    /// A 16 px mark.
    Xs,
    /// A 20 px mark.
    S,
    /// A 24 px mark.
    #[default]
    M,
    /// A 32 px mark.
    L,
    /// A 40 px mark.
    Xl,
}

impl LogoSize {
    /// The height of the mark, px.
    pub fn height(self) -> f32 {
        match self {
            LogoSize::Xs => 16.0,
            LogoSize::S => 20.0,
            LogoSize::M => 24.0,
            LogoSize::L => 32.0,
            LogoSize::Xl => 40.0,
        }
    }
}

/// The mark of a [`Logo`].
enum Mark<S> {
    None,
    Icon(Builtin),
    Picture(Picture),
    Custom(Box<El<S>>),
    Monogram,
}

/// The letters of a monogram for `name`: the first letter of its first two words, capitals
/// (one letter for a one-word name).
pub fn monogram(name: &str) -> String {
    name.split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .flat_map(char::to_uppercase)
        .collect()
}

/// A brand's mark and its name (Once UI's `Logo`): an icon, a picture or a drawn mark, a
/// monogram for a brand with no mark yet, and the name set as a wordmark beside it in the
/// heading weight, both at a [`LogoSize`]. With [`Logo::href`] or [`Logo::on_press`] the whole
/// logo is a link, named by the brand's name.
pub struct Logo<S> {
    key: Key,
    name: String,
    mark: Mark<S>,
    wordmark: bool,
    size: LogoSize,
    href: Option<String>,
    on_press: Option<Action<S>>,
}

impl<S: 'static> Logo<S> {
    /// The logo of the brand called `name`: the name alone until it is given a mark.
    pub fn new(key: impl Into<Key>, name: impl Into<String>) -> Logo<S> {
        Logo {
            key: key.into(),
            name: name.into(),
            mark: Mark::None,
            wordmark: true,
            size: LogoSize::M,
            href: None,
            on_press: None,
        }
    }

    /// The mark is a built-in icon.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.mark = Mark::Icon(glyph);
        self
    }

    /// The mark is a picture (drawn square at the logo's height).
    pub fn picture(mut self, picture: &Picture) -> Self {
        self.mark = Mark::Picture(picture.clone());
        self
    }

    /// The mark is an element the app draws, at the logo's height.
    pub fn mark(mut self, mark: El<S>) -> Self {
        self.mark = Mark::Custom(Box::new(mark));
        self
    }

    /// The mark is a monogram of the brand's name in a rounded tile.
    pub fn monogram(mut self) -> Self {
        self.mark = Mark::Monogram;
        self
    }

    /// Whether the name is set beside the mark (default `true`; a mark alone is named for tools
    /// by the brand's name).
    pub fn wordmark(mut self, on: bool) -> Self {
        self.wordmark = on;
        self
    }

    /// The size of the logo.
    pub fn size(mut self, size: LogoSize) -> Self {
        self.size = size;
        self
    }

    /// The logo is a link to `url`, opened by the system when it is pressed.
    pub fn href(mut self, url: impl Into<String>) -> Self {
        self.href = Some(url.into());
        self
    }

    /// The logo is a link that runs `f` when it is pressed (the app's own home, say).
    pub fn on_press(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_press = Some(Rc::new(f));
        self
    }

    /// Builds the logo.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let h = self.size.height();
        let ink = c.text_strong;
        let mark = match self.mark {
            Mark::None => None,
            Mark::Icon(glyph) => Some(icon(glyph).size(h).color(ink).el()),
            Mark::Picture(p) => Some(image(&p).size(h, h).radius(t.radii.small)),
            Mark::Custom(e) => Some(el().size(h, h).center().child(*e)),
            Mark::Monogram => Some(
                el().size(h, h)
                    .radius((h * 0.28).round())
                    .fill(ink)
                    .center()
                    .child(
                        text(monogram(&self.name))
                            .font_size((h * 0.5).round())
                            .weight(t.text.weight.bold)
                            .color(c.page)
                            .wrap(false),
                    ),
            ),
        };
        let mut out = row()
            .key(self.key)
            .align(Align::Center)
            .gap((h * 0.33).round())
            .shrink(0.0);
        // The name is set when asked for, and always when there is no mark to show.
        let words = self.wordmark || mark.is_none();
        if let Some(m) = mark {
            out = out.child(m.a11y_hidden(true));
        }
        if words {
            out = out.child(
                text(self.name.clone())
                    .font_size((h * 0.72).round().max(t.text.sm.size))
                    .weight(t.text.weight.bold)
                    .family(Family::Text)
                    .color(ink)
                    .wrap(false),
            );
        }
        let link = self.href.is_some() || self.on_press.is_some();
        out = out.label(self.name);
        if link {
            let href = self.href;
            let f = self.on_press;
            out = pressable(
                t,
                out.role(Role::Link)
                    .radius(t.radii.small)
                    .focusable()
                    .focus_ring(c.focus_ring)
                    .on_press_with(move |s, a| {
                        if let Some(url) = &href {
                            a.open_url(url.clone());
                        }
                        if let Some(f) = &f {
                            f(s, a);
                        }
                    }),
                false,
            );
        } else {
            out = out.role(Role::Image);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_monogram_takes_the_first_letters_of_two_words() {
        assert_eq!(monogram("halden and co"), "HA");
        assert_eq!(monogram("Quill"), "Q");
        assert_eq!(monogram("  "), "");
    }
}
