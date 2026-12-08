//! [`Disclosure`]: the one header row that opens and closes a section, as the header of an
//! accordion item, a collapsible, a section of an inspector or of a sidebar.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Cx, El, Key, Role, col, icon, row, text};

use crate::look::{Action, PRESS_SCALE, disclosure_chevron, held, hover, pressable, quick};

/// How big a [`Disclosure`] is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DisclosureSize {
    /// A small, quiet title with a little room round it: a section of a sidebar or an
    /// inspector.
    Small,
    /// At least 36 px with the title in the body size: the header of a card or an accordion
    /// item.
    #[default]
    Medium,
}

/// A pressable header row with a chevron that turns as its section opens and closes, a title,
/// and if it has them a picture, a line under the title and things at its end (a tag, a count).
/// Tools hear it as a button that is expanded or not; Space and Enter press it, and the ring
/// shows while the keyboard has the focus. The owner draws the section and flips `expanded`.
pub struct Disclosure<S> {
    key: Key,
    title: String,
    expanded: bool,
    size: DisclosureSize,
    glyph: Option<Builtin>,
    subtitle: Option<String>,
    trailing: Vec<El<S>>,
    disabled: bool,
    on_press: Option<Action<S>>,
}

impl<S: 'static> Disclosure<S> {
    /// A header named `title` for a section that is open when `expanded`. Its chevron is keyed
    /// `<key>:chevron`.
    pub fn new(key: impl Into<Key>, title: impl Into<String>, expanded: bool) -> Disclosure<S> {
        Disclosure {
            key: key.into(),
            title: title.into(),
            expanded,
            size: DisclosureSize::default(),
            glyph: None,
            subtitle: None,
            trailing: Vec::new(),
            disabled: false,
            on_press: None,
        }
    }

    /// Sets the size ([`DisclosureSize::Medium`] unless told otherwise).
    pub fn size(mut self, size: DisclosureSize) -> Self {
        self.size = size;
        self
    }

    /// A picture between the chevron and the title.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.glyph = Some(glyph);
        self
    }

    /// A quiet line under the title.
    pub fn subtitle(mut self, words: impl Into<String>) -> Self {
        self.subtitle = Some(words.into());
        self
    }

    /// Appends an element to the end of the row, after the title.
    pub fn trailing(mut self, el: El<S>) -> Self {
        self.trailing.push(el);
        self
    }

    /// Takes no press when `true`.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// Runs when the header is pressed; the owner flips `expanded`.
    pub fn on_press(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_press = Some(Rc::new(f));
        self
    }

    /// Builds the header element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let small = self.size == DisclosureSize::Small;
        let (glyph, title_size, title_ink) = if small {
            (12.0, t.text.xs.size, c.text_muted)
        } else {
            (14.0, t.text.sm.size, c.text_strong)
        };
        let mut head = row()
            .key(self.key.clone())
            .role(Role::Button)
            .label(self.title.clone())
            .expanded(self.expanded)
            .w_full()
            .align(Align::Center)
            .animate(quick(t))
            .child(
                disclosure_chevron(self.expanded, glyph, c.text_muted)
                    .key(format!("{}:chevron", self.key)),
            );
        head = if small {
            head.gap(6.0)
                .pad_xy(t.spacing.s2, t.spacing.s1)
                .radius(t.radii.small)
        } else {
            head.min_h(36.0)
                .gap(t.spacing.s2)
                .pad_xy(t.spacing.s3, t.spacing.s2)
        };
        if let Some(g) = self.glyph {
            head = head.child(icon(g).size(14.0).color(c.text_muted).el().shrink(0.0));
        }
        let title = text(self.title)
            .font_size(title_size)
            .weight(t.text.weight.semibold)
            .color(title_ink);
        head = match self.subtitle {
            Some(sub) => head.child(
                col()
                    .grow(1.0)
                    .gap(2.0)
                    .child(title)
                    .child(text(sub).font_size(t.text.xs.size).color(c.text_muted)),
            ),
            None => head.child(title.grow(1.0)),
        };
        head = head.children(self.trailing);
        if !self.disabled {
            head = head
                .hover_fill(hover(t))
                .pressed_fill(held(t))
                .pressed_scale(PRESS_SCALE);
            if let Some(f) = self.on_press {
                head = head.on_press_with(move |s, a| f(s, a));
            }
        }
        pressable(t, head, self.disabled)
    }
}
