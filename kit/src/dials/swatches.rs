//! Colours to read and pick: a scale of one colour, named palettes and a grid of swatches.

use std::rc::Rc;

use weft::{
    Act, Align, Color, ColorExt, Cx, El, Key, KeyEvent, Role, TextAlign, col, el, row, text,
    wrap_row,
};

use super::fit;
use crate::color_picker::Hsv;
use crate::look::ExactFill;
use crate::look::{
    Handler, Press, Pressing, drawn_check, held, hover, ink_on_fill, pressable, quick, scaled,
};

/// `#RRGGBB` of the opaque colour.
pub(crate) fn hex_of(color: Color) -> String {
    Hsv::from_color(color.with_alpha(1.0)).to_hex()
}

/// The names of the steps of a [`color_scale`], lightest first.
const STEPS: [&str; 11] = [
    "50", "100", "200", "300", "400", "500", "600", "700", "800", "900", "950",
];

/// Eleven tints and shades of `base`, lightest first, the sixth being `base` itself: the
/// lighter ones mixed with white and the darker ones with black.
pub fn color_scale(base: Color) -> [Color; 11] {
    let base = base.with_alpha(1.0);
    const TINT: [f32; 5] = [0.94, 0.85, 0.68, 0.48, 0.24];
    const SHADE: [f32; 5] = [0.16, 0.32, 0.47, 0.61, 0.76];
    std::array::from_fn(|i| match i {
        0..5 => base.mix(Color::WHITE, TINT[i]),
        5 => base,
        _ => base.mix(Color::BLACK, SHADE[i - 6]),
    })
}

/// Where the arrows take the focus in a grid of `n` items, `cols` to a line.
fn grid_step(i: usize, n: usize, cols: usize, key: &str, rtl: bool) -> Option<usize> {
    let cols = cols.max(1);
    let to = match key {
        "ArrowRight" if rtl => i.checked_sub(1)?,
        "ArrowLeft" if rtl => i + 1,
        "ArrowRight" => i + 1,
        "ArrowLeft" => i.checked_sub(1)?,
        "ArrowUp" => i.checked_sub(cols)?,
        "ArrowDown" => i + cols,
        "Home" => 0,
        "End" => n.saturating_sub(1),
        _ => return None,
    };
    (to < n).then_some(to)
}

/// Gives item `i` the arrows: they move the focus, and `then` runs for the item moved to.
fn roving<S: 'static>(
    item: El<S>,
    owner: String,
    i: usize,
    n: usize,
    cols: usize,
    then: impl Fn(&mut S, &mut Act, usize) + 'static,
) -> El<S> {
    item.on_key_with(move |s, a, ev: &KeyEvent| {
        if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt {
            return false;
        }
        match grid_step(i, n, cols, ev.key.as_str(), a.rtl()) {
            Some(to) => {
                a.focus(format!("{owner}:{to}"));
                then(s, a, to);
                true
            }
            None => false,
        }
    })
}

/// A scale of one colour in eleven steps, each with its name, its hex and the contrast of the
/// words on it. A press copies the hex.
pub struct ColorScale<S> {
    key: Key,
    label: String,
    base: Color,
    copied: Option<usize>,
    on_copy: Option<Handler<S, (usize, String)>>,
}

impl<S: 'static> ColorScale<S> {
    /// The scale of `base`, named `label`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>, base: Color) -> ColorScale<S> {
        ColorScale {
            key: key.into(),
            label: label.into(),
            base,
            copied: None,
            on_copy: None,
        }
    }

    /// The step to mark as copied.
    pub fn copied(mut self, step: Option<usize>) -> Self {
        self.copied = step;
        self
    }

    /// Told the step and its hex after the hex was copied.
    pub fn on_copy(mut self, f: impl Fn(&mut S, &mut Act, (usize, String)) + 'static) -> Self {
        self.on_copy = Some(Rc::new(f));
        self
    }

    /// The element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let steps = color_scale(self.base);
        let owner = self.key.to_string();
        let tiles = steps.into_iter().enumerate().map(|(i, color)| {
            let ink = ink_on_fill(color);
            let hex = hex_of(color);
            let ratio = format!("{:.1}", color.contrast(ink));
            let mark = el()
                .size(14.0, 14.0)
                .center()
                .child(if self.copied == Some(i) {
                    drawn_check(t, format!("{owner}:check{i}"), 14.0, ink)
                } else {
                    el()
                });
            let line = |words: String| {
                text(words)
                    .tabular_nums()
                    .font_size(t.text.xs.size)
                    .color(ink)
                    .a11y_hidden(true)
            };
            let tile = col()
                .key(format!("{owner}:{i}"))
                .role(Role::Button)
                .press(t, Press::Card)
                .label(format!("{} {}, {hex}", self.label, STEPS[i]))
                .value_text(format!("{ratio}:1"))
                .grow(1.0)
                .w(0.0)
                // Where the steps would be too narrow for their numbers, they wrap.
                .min_w(scaled(t, 28.0))
                .h(scaled(t, 92.0))
                .align(Align::Center)
                .pad_xy(0.0, t.spacing.s2)
                .gap(2.0)
                // The ends of the strip are rounded here: a clip would cut off the focus ring.
                .radius_corners(match i {
                    0 => [t.radii.medium, 0.0, 0.0, t.radii.medium],
                    10 => [0.0, t.radii.medium, t.radii.medium, 0.0],
                    _ => [0.0; 4],
                })
                .exact_fill(color)
                .child(line(STEPS[i].to_owned()).weight(t.text.weight.semibold))
                .child(mark.grow(1.0))
                .child(line(ratio));
            let copy = self.on_copy.clone();
            let tile = pressable(t, tile, false).on_press_with(move |s, a| {
                let hex = hex.clone();
                a.copy(hex.clone());
                if let Some(f) = &copy {
                    f(s, a, (i, hex));
                }
            });
            roving(
                tile,
                owner.clone(),
                i,
                STEPS.len(),
                STEPS.len(),
                |_, a, _| a.view_unchanged(),
            )
        });
        let under = self
            .copied
            .filter(|&i| i < steps.len())
            .map_or_else(|| hex_of(steps[5]), |i| hex_of(steps[i]));
        col()
            .key(self.key)
            .role(Role::Group)
            .label(self.label.clone())
            .min_w(fit(cx, 440.0))
            .gap(t.spacing.s2)
            .child(
                wrap_row()
                    .line_gap(t.spacing.s1)
                    // The scale is read from light to dark in every language.
                    .dir(weft::Direction::Ltr)
                    .children(tiles),
            )
            .child(
                row()
                    .gap(t.spacing.s2)
                    .a11y_hidden(true)
                    .child(
                        text(self.label)
                            .font_size(t.text.sm.size)
                            .color(c.text_strong),
                    )
                    .child(
                        text(under)
                            .tabular_nums()
                            .font_size(t.text.sm.size)
                            .color(c.text_muted),
                    ),
            )
    }
}

/// A palette by name.
#[derive(Clone, Debug, PartialEq)]
pub struct NamedPalette {
    id: String,
    name: String,
    colors: Vec<Color>,
}

impl NamedPalette {
    /// The palette `name`, told to the app as `id`, of up to 16 colours.
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        colors: impl IntoIterator<Item = Color>,
    ) -> NamedPalette {
        NamedPalette {
            id: id.into(),
            name: name.into(),
            colors: colors.into_iter().take(16).collect(),
        }
    }
}

/// One palette chosen from a list, each shown as a strip.
pub struct PalettePicker<S> {
    key: Key,
    label: String,
    palettes: Vec<NamedPalette>,
    selected: Option<String>,
    disabled: bool,
    on_select: Option<Handler<S, String>>,
}

impl<S: 'static> PalettePicker<S> {
    /// A list named `label` of `palettes`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        palettes: impl IntoIterator<Item = NamedPalette>,
    ) -> PalettePicker<S> {
        PalettePicker {
            key: key.into(),
            label: label.into(),
            palettes: palettes.into_iter().collect(),
            selected: None,
            disabled: false,
            on_select: None,
        }
    }

    /// The id of the chosen palette.
    pub fn selected(mut self, id: impl Into<String>) -> Self {
        self.selected = Some(id.into());
        self
    }

    /// Refuses the pointer and the keys.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// Told the id of the palette chosen.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// The element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let owner = self.key.to_string();
        let ids: Rc<[String]> = self.palettes.iter().map(|p| p.id.clone()).collect();
        let n = ids.len();
        let rows = self.palettes.into_iter().enumerate().map(|(i, p)| {
            let on = self.selected.as_deref() == Some(p.id.as_str());
            let strip = row()
                .h(scaled(t, 24.0))
                .radius(t.radii.small)
                .clip()
                .a11y_hidden(true)
                .children(
                    p.colors
                        .iter()
                        .map(|&color| el().grow(1.0).w(0.0).h_full().exact_fill(color)),
                );
            let tick = el().size(14.0, 14.0).child(if on {
                drawn_check(t, format!("{owner}:check{i}"), 14.0, c.accent)
            } else {
                el()
            });
            let item = col()
                .key(format!("{owner}:{i}"))
                .role(Role::Radio)
                .label(p.name.clone())
                .checked(on)
                .gap(t.spacing.s1)
                .pad(t.spacing.s2)
                .radius(t.radii.small + t.spacing.s2)
                .border(1.0, if on { c.accent } else { c.line })
                .animate(quick(t))
                .child(strip)
                .child(
                    row()
                        .align(Align::Center)
                        .gap(t.spacing.s2)
                        .a11y_hidden(true)
                        .child(
                            text(p.name)
                                .grow(1.0)
                                .font_size(t.text.sm.size)
                                .color(c.text_strong),
                        )
                        .child(tick),
                );
            let pick = self.on_select.clone();
            let ids_press = Rc::clone(&ids);
            let item = pressable(t, item, self.disabled);
            if self.disabled {
                return item;
            }
            let item = item.hover_fill(hover(t)).pressed_fill(held(t));
            let item = item.on_press_with(move |s, a| {
                if let Some(f) = &pick {
                    f(s, a, ids_press[i].clone());
                }
            });
            let pick = self.on_select.clone();
            let ids_key = Rc::clone(&ids);
            roving(item, owner.clone(), i, n, 1, move |s, a, to| {
                if let Some(f) = &pick {
                    f(s, a, ids_key[to].clone());
                }
            })
        });
        col()
            .key(self.key)
            .role(Role::RadioGroup)
            .label(self.label)
            .min_w(200.0)
            .gap(t.spacing.s2)
            .children(rows)
    }
}

/// A colour by name.
#[derive(Clone, Debug, PartialEq)]
pub struct NamedColor {
    name: String,
    color: Color,
}

impl NamedColor {
    /// `color`, called `name`.
    pub fn new(name: impl Into<String>, color: Color) -> NamedColor {
        NamedColor {
            name: name.into(),
            color,
        }
    }
}

/// A grid of colours to choose one from, with the chosen one's name and hex under it.
pub struct SwatchGrid<S> {
    key: Key,
    label: String,
    colors: Vec<NamedColor>,
    columns: usize,
    selected: Option<usize>,
    disabled: bool,
    on_select: Option<Handler<S, usize>>,
}

impl<S: 'static> SwatchGrid<S> {
    /// A grid named `label`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        colors: impl IntoIterator<Item = NamedColor>,
    ) -> SwatchGrid<S> {
        SwatchGrid {
            key: key.into(),
            label: label.into(),
            colors: colors.into_iter().take(256).collect(),
            columns: 8,
            selected: None,
            disabled: false,
            on_select: None,
        }
    }

    /// How many to a line (8).
    pub fn columns(mut self, n: usize) -> Self {
        self.columns = n.clamp(1, 32);
        self
    }

    /// The number of the chosen colour.
    pub fn selected(mut self, i: usize) -> Self {
        self.selected = Some(i);
        self
    }

    /// Refuses the pointer and the keys.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// Told the number of the colour chosen.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// The element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let owner = self.key.to_string();
        let n = self.colors.len();
        let cols = self.columns;
        let side = 32.0;
        let selected = self.selected.filter(|&i| i < n);
        let chosen = selected.map(|i| {
            let s = &self.colors[i];
            (s.name.clone(), hex_of(s.color))
        });
        let mut lines = col().gap(t.spacing.s2);
        let mut line = row().gap(t.spacing.s2);
        for (i, swatch) in self.colors.into_iter().enumerate() {
            let on = selected == Some(i);
            let ink = ink_on_fill(swatch.color.with_alpha(1.0));
            let cell = row()
                .key(format!("{owner}:{i}"))
                .role(Role::Radio)
                .label(swatch.name)
                .checked(on)
                .size(side, side)
                .shrink(0.0)
                .center()
                .radius(t.radii.small)
                .exact_fill(swatch.color)
                .border(1.0, c.text_strong.with_alpha(0.12))
                .press(t, Press::Compact)
                .child(if on {
                    drawn_check(t, format!("{owner}:check{i}"), 18.0, ink)
                } else {
                    el()
                });
            let mut cell = pressable(t, cell, self.disabled);
            if !self.disabled {
                let pick = self.on_select.clone();
                cell = cell.on_press_with(move |s, a| {
                    if let Some(f) = &pick {
                        f(s, a, i);
                    }
                });
                let pick = self.on_select.clone();
                cell = roving(cell, owner.clone(), i, n, cols, move |s, a, to| {
                    if let Some(f) = &pick {
                        f(s, a, to);
                    }
                });
            }
            line = line.child(cell);
            if (i + 1) % cols == 0 {
                lines = lines.child(std::mem::replace(&mut line, row().gap(t.spacing.s2)));
            }
        }
        if !n.is_multiple_of(cols) {
            lines = lines.child(line);
        }
        let (name, hex) = chosen.unwrap_or_default();
        col()
            .key(self.key)
            .align(Align::Start)
            .gap(t.spacing.s3)
            .child(lines.role(Role::RadioGroup).label(self.label))
            .child(
                row()
                    .h(t.text.sm.line)
                    .gap(t.spacing.s2)
                    .a11y_hidden(true)
                    .child(
                        text(name)
                            .text_align(TextAlign::Start)
                            .font_size(t.text.sm.size)
                            .weight(t.text.weight.medium)
                            .color(c.text_strong),
                    )
                    .child(
                        text(hex)
                            .tabular_nums()
                            .font_size(t.text.sm.size)
                            .color(c.text_muted),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scale_goes_from_light_to_dark_through_its_base() {
        let base = Color::hex(0x3366CC);
        let s = color_scale(base);
        assert_eq!(s[5], base);
        assert!(s.windows(2).all(|w| w[0].luminance() > w[1].luminance()));
    }

    #[test]
    fn the_arrows_stop_at_the_edges() {
        assert_eq!(grid_step(0, 5, 3, "ArrowUp", false), None);
        assert_eq!(grid_step(2, 5, 3, "ArrowDown", false), None);
        assert_eq!(grid_step(1, 5, 3, "ArrowDown", false), Some(4));
        assert_eq!(grid_step(1, 5, 3, "ArrowRight", true), Some(0));
    }
}
