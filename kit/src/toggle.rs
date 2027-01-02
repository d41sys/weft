//! Toggles on [`Button`]: a pressable [`Toggle`], a single/multi-select [`ToggleGroup`], and an
//! attached [`ButtonGroup`]. Each of their buttons is a [`Button`] or an [`IconButton`].

use std::rc::Rc;

use weft::{Act, Align, Builtin, Cx, El, Key, Nav, Role, col, row, wrap_row};

use crate::breakpoint::is_narrow;
use crate::button::{Button, ButtonSize, ButtonVariant, IconButton};
use crate::choice::Tone;
use crate::divider::Divider;
use crate::look::{Action, Handler, Inset, tone_color};

/// Visual style override for [`Toggle`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToggleStyle {
    /// Follows [`ButtonVariant`] (default).
    #[default]
    Default,
    /// Soft tinted pill wash when pressed, transparent at rest.
    Soft,
    /// Fully rounded capsule toggle button.
    Pill,
    /// Crisp bordered outline toggle with tinted fill when pressed.
    Outline,
}

/// The button of a toggle: an [`IconButton`] when it shows its picture alone, else a [`Button`].
#[allow(clippy::too_many_arguments)]
fn toggle_button<S: 'static>(
    cx: &Cx,
    key: Key,
    label: String,
    glyph: Option<Builtin>,
    show_label: bool,
    on: bool,
    variant: ButtonVariant,
    size: ButtonSize,
    disabled: bool,
    press: Option<Action<S>>,
) -> El<S> {
    match glyph {
        Some(g) if !show_label => {
            let mut b = IconButton::new(key, label, g)
                .variant(variant)
                .size(size)
                .selected(on)
                .disabled(disabled);
            if let Some(f) = press {
                b = b.on_press(move |s, a| f(s, a));
            }
            b.build(cx)
        }
        _ => {
            let mut b = Button::new(key, label)
                .variant(variant)
                .size(size)
                .selected(on)
                .disabled(disabled);
            if let Some(g) = glyph {
                b = b.icon(g);
            }
            if let Some(f) = press {
                b = b.on_press(move |s, a| f(s, a));
            }
            b.build(cx)
        }
    }
}

/// A two-state [`Button`] (Bold, Italic, Mute, Grid view): tools hear it as pressed or not, and
/// it is lit while it is on. Ghost and medium unless told otherwise.
pub struct Toggle<S> {
    key: Key,
    label: String,
    glyph: Option<Builtin>,
    show_label: bool,
    pressed: bool,
    variant: ButtonVariant,
    style: ToggleStyle,
    tone: Option<Tone>,
    size: ButtonSize,
    disabled: bool,
    on_change: Option<Handler<S, bool>>,
}

impl<S: 'static> Toggle<S> {
    /// Creates a toggle button with accessible `label` and current `pressed` state.
    pub fn new(key: impl Into<Key>, label: impl Into<String>, pressed: bool) -> Toggle<S> {
        Toggle {
            key: key.into(),
            label: label.into(),
            glyph: None,
            show_label: true,
            pressed,
            variant: ButtonVariant::Ghost,
            style: ToggleStyle::Default,
            tone: None,
            size: ButtonSize::Medium,
            disabled: false,
            on_change: None,
        }
    }

    /// Sets the visual toggle style ([`ToggleStyle::Default`] by default).
    pub fn style(mut self, style: ToggleStyle) -> Self {
        self.style = style;
        self
    }

    /// Sets a semantic tone for the pressed state.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = Some(tone);
        self
    }

    /// Sets a leading icon.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.glyph = Some(glyph);
        self
    }

    /// Controls whether the text label is visually shown beside the icon (an icon-only toggle is
    /// an [`IconButton`]).
    pub fn show_label(mut self, on: bool) -> Self {
        self.show_label = on;
        self
    }

    /// Sets the button variant ([`ButtonVariant::Ghost`] unless told otherwise).
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Sets the button size.
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// Disables user interaction when `true`.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// Called with the next pressed state when activated.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, bool) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the toggle button element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let next = !self.pressed;
        let press = self.on_change.map(|cb| {
            Rc::new(move |s: &mut S, a: &mut Act| cb(s, a, next)) as Rc<dyn Fn(&mut S, &mut Act)>
        });
        let variant = match self.style {
            ToggleStyle::Outline => ButtonVariant::Outline,
            _ => self.variant,
        };
        let mut built = toggle_button(
            cx,
            self.key,
            self.label,
            self.glyph,
            self.show_label,
            self.pressed,
            variant,
            self.size,
            self.disabled,
            press,
        );
        let accent = self
            .tone
            .map_or(t.colors.accent, |tone| tone_color(t, tone));
        let pill_r = t.radii.pill;
        let soft_r = t.radii.medium;
        match self.style {
            ToggleStyle::Default => {}
            ToggleStyle::Pill => {
                built = built.radius(pill_r);
                if self.pressed && self.tone.is_some() {
                    built =
                        built.fill(accent.with_alpha(if t.scheme.is_dark() { 0.22 } else { 0.14 }));
                }
            }
            ToggleStyle::Soft => {
                built = built.radius(soft_r);
                if self.pressed {
                    built =
                        built.fill(accent.with_alpha(if t.scheme.is_dark() { 0.22 } else { 0.14 }));
                }
            }
            ToggleStyle::Outline => {
                if self.pressed {
                    built = built
                        .fill(accent.with_alpha(if t.scheme.is_dark() { 0.18 } else { 0.10 }))
                        .border(1.0, accent);
                }
            }
        }
        built
    }
}

/// One option inside a [`ToggleGroup`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToggleGroupItem {
    /// Stable option identifier.
    pub id: String,
    /// Accessible label (also displayed unless `show_label` is `false`).
    pub label: String,
    /// Optional leading icon.
    pub icon: Option<Builtin>,
    /// Whether the text label is displayed.
    pub show_label: bool,
    /// Whether this item is disabled.
    pub disabled: bool,
}

impl ToggleGroupItem {
    /// Creates a toggle group option with `id` and `label`.
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> ToggleGroupItem {
        ToggleGroupItem {
            id: id.into(),
            label: label.into(),
            icon: None,
            show_label: true,
            disabled: false,
        }
    }

    /// Sets a leading icon.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.icon = Some(glyph);
        self
    }

    /// Hides the visual label for icon-only groups while keeping it for assistive tools.
    pub fn icon_only(mut self) -> Self {
        self.show_label = false;
        self
    }

    /// Disables this item when `true`.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }
}

/// A row of related toggles ([`ToggleGroupItem`]s), one or many of which are on, walked with the
/// arrow keys. [`ButtonVariant::Outline`] (the default) joins them in one framed strip with lines
/// between them, each at the kit's one [`Inset`] in its frame; any other variant spaces them
/// apart as buttons of that variant.
pub struct ToggleGroup<S> {
    key: Key,
    label: String,
    items: Vec<ToggleGroupItem>,
    active: Vec<String>,
    variant: ButtonVariant,
    attached: Option<bool>,
    vertical: bool,
    size: ButtonSize,
    on_toggle: Option<Handler<S, String>>,
}

impl<S: 'static> ToggleGroup<S> {
    /// Creates a toggle group with `key`, accessible `label`, and currently active item IDs.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        active: impl IntoIterator<Item = impl Into<String>>,
    ) -> ToggleGroup<S> {
        ToggleGroup {
            key: key.into(),
            label: label.into(),
            items: Vec::new(),
            active: active.into_iter().map(Into::into).collect(),
            variant: ButtonVariant::Outline,
            attached: None,
            vertical: false,
            size: ButtonSize::Medium,
            on_toggle: None,
        }
    }

    /// Explicitly joins (`true`) or spaces (`false`) items, overriding the default for `variant`.
    pub fn attached(mut self, on: bool) -> Self {
        self.attached = Some(on);
        self
    }

    /// Stacks the toggle items vertically when `true`.
    pub fn vertical(mut self, on: bool) -> Self {
        self.vertical = on;
        self
    }

    /// Appends one option.
    pub fn item(mut self, item: ToggleGroupItem) -> Self {
        self.items.push(item);
        self
    }

    /// Sets the variant: `Outline` attached, any other spaced.
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Sets the button size.
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// Called with the toggled item's `id`.
    pub fn on_toggle(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }

    /// Builds the toggle group element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let attached = self
            .attached
            .unwrap_or(self.variant == ButtonVariant::Outline);
        let nest = Inset::of(t);
        let strip = if self.vertical {
            col().shrink(0.0)
        } else if attached || !is_narrow(cx) {
            row().shrink(0.0)
        } else {
            // Buttons apart from each other may take a second line.
            wrap_row()
        };
        let mut strip = strip
            .key(self.key.clone())
            .role(Role::Group)
            .label(self.label)
            .align(if self.vertical {
                Align::Stretch
            } else {
                Align::Center
            })
            .arrow_nav(if self.vertical {
                Nav::Vertical
            } else {
                Nav::Horizontal
            })
            .hover_group();
        if !attached {
            strip = strip.gap(t.spacing.s1);
        }
        let inner_h = nest.inner(self.size.resolved_height(t));
        for (i, item) in self.items.into_iter().enumerate() {
            if attached && i > 0 {
                if self.vertical {
                    strip = strip.child(Divider::horizontal().build(cx));
                } else {
                    strip = strip.child(seam(cx, nest, inner_h));
                }
            }
            let on = self.active.iter().any(|id| id == &item.id);
            let icon_only = item.icon.is_some() && !item.show_label;
            let press = self.on_toggle.as_ref().map(|cb| {
                let cb = Rc::clone(cb);
                let id = item.id.clone();
                Rc::new(move |s: &mut S, a: &mut Act| cb(s, a, id.clone()))
                    as Rc<dyn Fn(&mut S, &mut Act)>
            });
            let b = toggle_button(
                cx,
                format!("{}:{}", self.key, item.id).into(),
                item.label,
                item.icon,
                item.show_label,
                on,
                if attached {
                    ButtonVariant::Ghost
                } else {
                    self.variant
                },
                self.size,
                item.disabled,
                press,
            );
            strip = strip.child(if !attached {
                b
            } else if icon_only {
                b.size(inner_h, inner_h).radius(nest.radius)
            } else {
                b.h(inner_h).min_w(inner_h).radius(nest.radius)
            });
        }
        if attached {
            attach(t, nest, strip)
        } else {
            strip
        }
    }
}

/// The line between two buttons of an attached strip: shorter than they are by the inset at
/// each end, with the strip's room on either side.
fn seam<S>(cx: &Cx, nest: Inset, inner_h: f32) -> El<S> {
    Divider::vertical().build(cx).h(nest.inner(inner_h))
}

/// The frame of an attached strip of buttons: raised, a line round it, its buttons the kit's one
/// [`Inset`] in from its outer edge on every side and as far apart, its corners theirs plus the
/// inset. It is as wide as its buttons: it sits at the start of a row of its own, which a column
/// stretches across instead of the frame, while a row places the frame on its cross axis as it
/// would any child (`align_self` would hug too, but top-aligns it in a row that centres its
/// children).
fn attach<S>(t: &weft::Theme, nest: Inset, strip: El<S>) -> El<S> {
    row().shrink(0.0).child(
        strip
            .pad(nest.pad(1.0))
            .gap(nest.pad(1.0))
            .fill(t.colors.raised)
            .border(1.0, t.colors.line)
            .radius(nest.outer())
            .clip(),
    )
}

/// Related action buttons joined in one framed strip, with lines between them. Each is a ghost
/// [`Button`] ([`ButtonGroup::button`]), a ghost [`IconButton`] ([`ButtonGroup::icon_button`])
/// or an element of the app's ([`ButtonGroup::child`]); each sits at the kit's one [`Inset`] in
/// the frame, so its fill under the pointer is rounded and set in from the frame's line.
pub struct ButtonGroup<S> {
    key: Key,
    label: String,
    size: ButtonSize,
    /// Each item, and whether it is a square icon button.
    items: Vec<(El<S>, bool)>,
}

impl<S: 'static> ButtonGroup<S> {
    /// Creates a button group container.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> ButtonGroup<S> {
        ButtonGroup {
            key: key.into(),
            label: label.into(),
            size: ButtonSize::Medium,
            items: Vec::new(),
        }
    }

    /// Sets the size of the group: its frame is as high as a button of this size, and its
    /// buttons are as high as the frame less the inset (set it before [`ButtonGroup::button`]).
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// Appends one interactive element (a button, a text segment) to the strip; the strip makes
    /// it as high as its buttons and rounds it like them. A square icon button goes in by
    /// [`ButtonGroup::icon_button`], which keeps it square.
    pub fn child(mut self, item: El<S>) -> Self {
        self.items.push((item, false));
        self
    }

    /// Appends a ghost [`Button`] with `label` and an optional picture.
    pub fn button(
        self,
        cx: &Cx,
        key: impl Into<Key>,
        label: impl Into<String>,
        glyph: Option<Builtin>,
        on_press: impl Fn(&mut S, &mut Act) + 'static,
    ) -> Self {
        let mut b = Button::new(key, label)
            .variant(ButtonVariant::Ghost)
            .size(self.size)
            .on_press(on_press);
        if let Some(g) = glyph {
            b = b.icon(g);
        }
        let el = b.build(cx);
        self.child(el)
    }

    /// Appends a square ghost [`IconButton`] named `label`.
    pub fn icon_button(
        mut self,
        cx: &Cx,
        key: impl Into<Key>,
        label: impl Into<String>,
        glyph: Builtin,
        on_press: impl Fn(&mut S, &mut Act) + 'static,
    ) -> Self {
        let el = IconButton::new(key, label, glyph)
            .variant(ButtonVariant::Ghost)
            .size(self.size)
            .on_press(on_press)
            .build(cx);
        self.items.push((el, true));
        self
    }

    /// Builds the attached button group element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let nest = Inset::of(t);
        let inner_h = nest.inner(self.size.resolved_height(t));
        let mut out = row()
            .key(self.key)
            .role(Role::Group)
            .label(self.label)
            .align(Align::Center)
            .shrink(0.0);
        for (i, (item, square)) in self.items.into_iter().enumerate() {
            if i > 0 {
                out = out.child(seam(cx, nest, inner_h));
            }
            let item = if square { item.w(inner_h) } else { item };
            out = out.child(item.h(inner_h).radius(nest.radius));
        }
        attach(t, nest, out)
    }
}
