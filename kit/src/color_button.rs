//! [`ColorButton`]: a button that shows a colour and opens the [`ColorPicker`] to change it.

use std::rc::Rc;

use weft::{Act, Color, Cross, Cx, El, Key, Placement, Popup, Side, el, overlay};

use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::color_picker::{ColorPicker, Hsv, default_presets, in_popover};
use crate::look::{Handler, overlay_surface};

/// What a [`ColorButton`] knows between frames: whether its picker is open, the colour it had
/// when it opened, and the last colour picked since.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ColorButtonModel {
    open: bool,
    opened_with: Option<Hsv>,
    picked: Option<Hsv>,
}

impl ColorButtonModel {
    /// A closed picker.
    pub fn new() -> ColorButtonModel {
        ColorButtonModel::default()
    }

    /// Whether the picker is open.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Opens the picker on `value`.
    pub fn open(&mut self, value: Option<Hsv>) {
        *self = ColorButtonModel {
            open: true,
            opened_with: value,
            picked: None,
        };
    }

    /// Notes a colour picked while open.
    pub fn pick(&mut self, value: Hsv) {
        self.picked = Some(value);
    }

    /// Closes the picker, and returns the colour to commit: the last one picked, when it differs
    /// from the one it opened with.
    pub fn close(&mut self) -> Option<Hsv> {
        let commit = self.picked.filter(|p| Some(*p) != self.opened_with);
        *self = ColorButtonModel::default();
        commit
    }
}

/// A button showing a colour: a swatch and the colour's hex, or, before a colour is picked, the
/// app's words and a swatch of every hue. Pressing it opens a [`ColorPicker`] under it;
/// [`ColorButton::on_change`] hears each colour while it is open, for a live preview, and
/// [`ColorButton::on_commit`] hears the colour once, when the picker closes on a new one. The
/// label is always its name for tools. Keys: `key` on the button, `{key}:picker` on the picker.
pub struct ColorButton<S> {
    key: Key,
    label: String,
    value: Option<Hsv>,
    show_value: bool,
    swatches: Vec<Color>,
    size: ButtonSize,
    disabled: bool,
    model: ColorButtonModel,
    get: Option<fn(&mut S) -> &mut ColorButtonModel>,
    on_change: Option<Handler<S, Hsv>>,
    on_commit: Option<Handler<S, Hsv>>,
}

impl<S: 'static> ColorButton<S> {
    /// A colour button named `label`, showing `value` (`None` before one is picked).
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        value: Option<Hsv>,
    ) -> ColorButton<S> {
        ColorButton {
            key: key.into(),
            label: label.into(),
            value,
            show_value: true,
            swatches: Vec::new(),
            size: ButtonSize::Small,
            disabled: false,
            model: ColorButtonModel::new(),
            get: None,
            on_change: None,
            on_commit: None,
        }
    }

    /// Writes the hex once there is a colour (default), or keeps the label when `false`.
    pub fn show_value(mut self, on: bool) -> Self {
        self.show_value = on;
        self
    }

    /// Colours offered as swatches in the picker (the picker's own when none); with no value,
    /// the picker opens on the first.
    pub fn swatches(mut self, colors: impl IntoIterator<Item = Color>) -> Self {
        self.swatches = colors.into_iter().collect();
        self
    }

    /// Sets the button's size (small by default).
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// Dims it and takes no presses.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// Opens, closes and remembers through the model `get` finds in the state.
    pub fn bind(
        mut self,
        model: &ColorButtonModel,
        get: fn(&mut S) -> &mut ColorButtonModel,
    ) -> Self {
        self.model = *model;
        self.get = Some(get);
        self
    }

    /// Hears each colour picked while the picker is open.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, Hsv) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Hears the colour once, when the picker closes on a colour other than the one it opened
    /// with.
    pub fn on_commit(mut self, f: impl Fn(&mut S, &mut Act, Hsv) + 'static) -> Self {
        self.on_commit = Some(Rc::new(f));
        self
    }

    /// Builds the button and, while open, its picker.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let side = self.size.glyph();
        let swatch = match self.value {
            Some(v) => el().fill(v.to_color()),
            None => el().linear_gradient(
                90.0,
                (0..=6).map(|i| {
                    let f = i as f32 / 6.0;
                    (f, Hsv::new(f * 360.0, 0.75, 0.95, 1.0).to_color())
                }),
            ),
        }
        .size(side, side)
        .shrink(0.0)
        .radius(t.radii.small * 0.75)
        .border(1.0, c.line_strong);
        let words = match self.value {
            Some(v) if self.show_value => v.to_hex(),
            _ => self.label.clone(),
        };
        let open = self.model.open;
        let mut button = Button::new(key.clone(), words)
            .variant(ButtonVariant::Secondary)
            .size(self.size)
            .disabled(self.disabled)
            .lead(swatch);
        if let Some(get) = self.get {
            let value = self.value;
            let commit = self.on_commit.clone();
            button = button.on_press(move |s, a| {
                if get(s).is_open() {
                    close(s, a, get, commit.as_ref());
                } else {
                    get(s).open(value);
                }
            });
        }
        let button = button
            .build(cx)
            .label(self.label.clone())
            .expanded(open)
            .has_popup(Popup::Dialog);
        if !open {
            return button;
        }

        let swatches = if self.swatches.is_empty() {
            default_presets()
        } else {
            self.swatches
        };
        // The colour last picked while open, else the button's, else the first swatch.
        let start = self
            .model
            .picked
            .or(self.value)
            .unwrap_or_else(|| Hsv::from_color(swatches[0]));
        let mut picker =
            ColorPicker::new(format!("{key}:picker"), self.label, start).presets(swatches);
        let get = self.get;
        let on_change = self.on_change;
        picker = picker.on_change(move |s, a, next| {
            if let Some(get) = get {
                get(s).pick(next);
            }
            if let Some(f) = &on_change {
                f(s, a, next);
            }
        });
        let mut ov = overlay_surface(
            t,
            overlay()
                .key(format!("{key}:ov"))
                .anchor(key.clone())
                .placement(
                    Placement::default()
                        .side(Side::Bottom)
                        .cross(Cross::Start)
                        .gap(4.0),
                )
                .child(in_popover(cx.theme(), picker.build(cx))),
        );
        if let Some(get) = self.get {
            let commit = self.on_commit;
            ov = ov.on_dismiss_with(move |s, a| close(s, a, get, commit.as_ref()));
        }
        el().child(button).child(ov)
    }
}

fn close<S>(
    s: &mut S,
    a: &mut Act,
    get: fn(&mut S) -> &mut ColorButtonModel,
    commit: Option<&Handler<S, Hsv>>,
) {
    if let Some(v) = get(s).close()
        && let Some(f) = commit
    {
        f(s, a, v);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closing_commits_only_a_new_colour() {
        let red = Hsv::new(0.0, 1.0, 1.0, 1.0);
        let blue = Hsv::new(220.0, 1.0, 1.0, 1.0);
        let mut m = ColorButtonModel::new();
        m.open(Some(red));
        assert_eq!(m.close(), None);
        m.open(Some(red));
        m.pick(blue);
        m.pick(red);
        assert_eq!(m.close(), None);
        m.open(None);
        m.pick(blue);
        assert!(m.is_open());
        assert_eq!(m.close(), Some(blue));
        assert!(!m.is_open());
    }
}
