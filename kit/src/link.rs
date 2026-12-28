//! Accessible hyperlink control: [`Link`], [`LinkVariant`], and [`LinkUnderline`].

use std::rc::Rc;

use weft::{Act, Align, Builtin, Color, Cx, El, Key, Role, col, el, icon, row, text};

use crate::look::{Action, Press, Pressing, pressable, quick};
use crate::typography::TypeSize;

/// Visual tone of a [`Link`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LinkVariant {
    /// Theme accent link color (default).
    #[default]
    Accent,
    /// Primary strong text foreground.
    Default,
    /// Muted secondary text that strengthens on hover.
    Muted,
    /// Destructive danger link color.
    Danger,
}

/// Underline rule for a [`Link`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LinkUnderline {
    /// Always shows a 1 px hairline underline.
    Always,
    /// Shows a 1 px underline only while hovered or keyboard-focused.
    #[default]
    Hover,
    /// Never shows an underline.
    None,
}

/// An accessible hyperlink with optional leading icon, external indicator, underline modes, and
/// keyboard activation (`Enter` / `Space`).
pub struct Link<S> {
    key: Key,
    label: String,
    variant: LinkVariant,
    underline: LinkUnderline,
    leading: Option<Builtin>,
    external: bool,
    disabled: bool,
    size: TypeSize,
    on_press: Option<Action<S>>,
}

impl<S: 'static> Link<S> {
    /// Creates a link with `key` and visible `label`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> Link<S> {
        Link {
            key: key.into(),
            label: label.into(),
            variant: LinkVariant::Accent,
            underline: LinkUnderline::Hover,
            leading: None,
            external: false,
            disabled: false,
            size: TypeSize::Md,
            on_press: None,
        }
    }

    /// Sets the visual tone variant.
    pub fn variant(mut self, variant: LinkVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Controls when the underline is shown.
    pub fn underline(mut self, underline: LinkUnderline) -> Self {
        self.underline = underline;
        self
    }

    /// Sets an optional leading vector icon.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.leading = Some(glyph);
        self
    }

    /// Appends a subtle trailing external arrow indicator when `true`.
    pub fn external(mut self, on: bool) -> Self {
        self.external = on;
        self
    }

    /// Disables pointer and keyboard activation when `true`.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// Sets the step of the text scale the words are in ([`TypeSize::Md`] unless told
    /// otherwise): a link in a caption, a crumb of a path.
    pub fn size(mut self, size: TypeSize) -> Self {
        self.size = size;
        self
    }

    /// Sets the activation handler (called on click, `Enter`, or `Space`).
    pub fn on_press(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_press = Some(Rc::new(f));
        self
    }

    /// Builds the link element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let focused = !self.disabled && cx.is_focused(self.key.as_str());

        let base_ink = match self.variant {
            LinkVariant::Accent => c.accent,
            LinkVariant::Default => c.text_strong,
            LinkVariant::Muted => {
                if focused {
                    c.text_strong
                } else {
                    c.text_muted
                }
            }
            LinkVariant::Danger => c.danger,
        };
        // A disabled link is dimmed as a whole, as every control is.
        let ink = if self.disabled {
            c.text_muted
        } else {
            base_ink
        };

        let mut content = row().align(Align::Center).gap(5.0);
        if let Some(glyph) = self.leading {
            content = content.child(icon(glyph).size(14.0).color(ink).el());
        }
        content = content.child(
            text(self.label.clone())
                .font_size(self.size.of(t).size)
                .weight(t.text.weight.medium)
                .color(ink),
        );
        if self.external {
            content = content.child(
                icon(Builtin::ArrowRight)
                    .size(12.0)
                    .color(ink.with_alpha(0.8))
                    .el()
                    .rotate(-45.0),
            );
        }

        let mut rule = el().w_full().h(1.0);
        match self.underline {
            LinkUnderline::Always => {
                rule = rule
                    .fill(ink.with_alpha(if self.disabled { 0.35 } else { 0.72 }))
                    .animate(quick(t));
            }
            LinkUnderline::Hover if !self.disabled && !focused => {
                rule = rule
                    .fill(ink.with_alpha(0.75))
                    .show_on_hover()
                    .animate(quick(t));
            }
            LinkUnderline::Hover if !self.disabled => {
                rule = rule.fill(ink.with_alpha(0.72)).animate(quick(t));
            }
            LinkUnderline::Hover | LinkUnderline::None => {
                rule = rule.fill(Color::TRANSPARENT);
            }
        }

        let mut node = col()
            .key(self.key)
            .role(Role::Link)
            .label(self.label)
            .shrink(0.0)
            .gap(1.0)
            .pad_xy(2.0, 1.0)
            .radius(t.radii.small)
            .child(content)
            .child(rule)
            .animate(quick(t));

        if self.external {
            node = node.describe("Opens externally");
        }

        if !self.disabled {
            node = node.press(t, Press::Standard);
            if let Some(f) = self.on_press {
                node = node.on_press_with(move |s, a| f(s, a));
            }
        }
        pressable(t, node, self.disabled)
    }
}
