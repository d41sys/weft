//! [`Barcode`] and [`BarcodeLabel`]: the linear codes on the screen.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use weft::{
    Align, Color, Cx, El, Family, Key, Path, Rect, Role, TextAlign, col, el, path, row, text,
};

use super::draw::{self, cached, colors};
use super::{BarcodeKind, Bars, CodeError, barcode};

const MODULE: f32 = 2.0;
const HEIGHT: f32 = 64.0;

type Made = Result<Arc<(Bars, Arc<Path>)>, CodeError>;

/// Value, kind, add-on, and the bars' height and module as their bits.
type Spec = (String, BarcodeKind, Option<String>, u32, u32);

thread_local! {
    static KEPT: RefCell<HashMap<Spec, Made>> = RefCell::default();
}

/// How far guard bars run past the others, in modules.
const GUARD: f32 = 5.0;
/// The units the bars' path is drawn in, tall.
const UNITS: f32 = 1000.0;

fn guard_of(bars: &Bars, module: f32) -> f32 {
    if bars.bars.iter().any(|b| b.tall) {
        GUARD * module
    } else {
        0.0
    }
}

/// The bars as one path, `UNITS` tall: a guard runs to the bottom, another bar stops at
/// `short`, and the bars of an add-on start under its digits at `below`.
fn outline(bars: &Bars, short: f32, below: f32) -> Path {
    let addon = bars.texts.iter().find(|t| t.above).map(|t| t.from);
    let mut out = Path::new();
    for b in &bars.bars {
        let top = match addon {
            Some(from) if b.x as i32 >= from => below,
            _ => 0.0,
        };
        let bottom = if b.tall { UNITS } else { short };
        let (x, w) = (b.x as f32, b.width as f32);
        out.move_to(weft::Point::new(x, top))
            .line_to(weft::Point::new(x + w, top))
            .line_to(weft::Point::new(x + w, bottom))
            .line_to(weft::Point::new(x, bottom))
            .close();
    }
    out
}

/// A linear barcode of a value, with its characters printed as its standard lays them out.
pub struct Barcode<S> {
    key: Key,
    name: String,
    value: String,
    kind: BarcodeKind,
    addon: Option<String>,
    height: f32,
    module: f32,
    text: bool,
    colors: Option<(Color, Color)>,
    fallback: Option<Box<dyn FnOnce(CodeError) -> El<S>>>,
}

impl<S: 'static> Barcode<S> {
    /// A code of `value`; `name` is what assistive tools call it.
    pub fn new(key: impl Into<Key>, name: impl Into<String>, value: impl Into<String>) -> Self {
        Barcode {
            key: key.into(),
            name: name.into(),
            value: value.into(),
            kind: BarcodeKind::Code128,
            addon: None,
            height: HEIGHT,
            module: MODULE,
            text: true,
            colors: None,
            fallback: None,
        }
    }

    /// Which code; Code 128 by default.
    pub fn kind(mut self, kind: BarcodeKind) -> Self {
        self.kind = kind;
        self
    }

    /// The 2 or 5 digit add-on beside an EAN-13 or a UPC.
    pub fn addon(mut self, digits: impl Into<String>) -> Self {
        self.addon = Some(digits.into());
        self
    }

    /// The height of the bars in px.
    pub fn height(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.height = px.clamp(8.0, 1024.0);
        }
        self
    }

    /// The width of the narrowest bar in px; 2 by default.
    pub fn module(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.module = px.clamp(0.5, 16.0);
        }
        self
    }

    /// Whether the characters are printed with the bars; they are by default.
    pub fn text(mut self, on: bool) -> Self {
        self.text = on;
        self
    }

    /// The colour of the bars and of the paper. Colours a scanner could not tell apart, or
    /// light on dark, are refused and the code stays black on white.
    pub fn colors(mut self, ink: Color, paper: Color) -> Self {
        self.colors = Some((ink, paper));
        self
    }

    /// What stands in the code's place when the value cannot be encoded.
    pub fn fallback(mut self, f: impl FnOnce(CodeError) -> El<S> + 'static) -> Self {
        self.fallback = Some(Box::new(f));
        self
    }

    /// Builds the barcode.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let m = self.module;
        let height = self.height;
        let spec = (
            self.value,
            self.kind,
            self.addon,
            height.to_bits(),
            m.to_bits(),
        );
        let font = (m * 8.0).clamp(t.text.xs.size, 40.0_f32.max(t.text.xs.size));
        let line = (font * 1.25).ceil();
        let made = cached(&KEPT, spec, |(value, kind, addon, ..)| -> Made {
            let bars = barcode(value, *kind, addon.as_deref())?;
            // Guards run past the other bars; an add-on's start under its digits.
            let tall = height + guard_of(&bars, m);
            let short = UNITS * height / tall;
            let below = UNITS * line.min(height * 0.5) / tall;
            let path = Arc::new(outline(&bars, short, below));
            Ok(Arc::new((bars, path)))
        });
        let made = match made {
            Ok(made) => made,
            Err(e) => {
                let size = (height * 2.5, height);
                return draw::failed(cx, &self.name, e, self.fallback, size).key(self.key);
            }
        };
        let (bars, outline) = (&made.0, &made.1);
        let (ink, paper) = colors(self.colors);
        let guard = guard_of(bars, m);
        let frame = if self.kind == BarcodeKind::Itf14 {
            // The bearer bar round the symbol and its quiet zones.
            (2.0 * m).max(2.0)
        } else {
            0.0
        };
        let tall = height + guard;
        let (before, after) = (bars.quiet.0 as f32 * m, bars.quiet.1 as f32 * m);
        let wide = bars.width as f32 * m;
        let pad = m * 2.0;
        let paper_w = before + wide + after;
        // The characters sit beside the lower part of the guards.
        let under = if self.text {
            (line - guard * 0.6).max(0.0)
        } else {
            0.0
        };
        let paper_h = tall + under + frame * 2.0 + pad * 2.0;
        // Bars read left to right in every writing direction, so places are physical.
        let mut root = el()
            .key(self.key.clone())
            .role(Role::Image)
            .label(self.name)
            .size(paper_w, paper_h)
            .shrink(0.0)
            .fill(paper)
            .radius(t.radii.small)
            .child(
                path(Arc::clone(outline))
                    .view_box_stretched(Rect::new(0.0, 0.0, bars.width as f32, UNITS))
                    .size(wide, tall)
                    .path_fill(ink)
                    .key(format!("{}:bars", self.key))
                    .absolute()
                    .left(before)
                    .top(pad + frame),
            );
        if frame > 0.0 {
            root = root.child(
                el().key(format!("{}:bearer", self.key))
                    .absolute()
                    .left(0.0)
                    .top(pad)
                    .size(paper_w, tall + frame * 2.0)
                    .border(frame, ink),
            );
        }
        if self.text {
            for (i, group) in bars.texts.iter().enumerate() {
                let x = before + group.from as f32 * m;
                let w = (group.to - group.from) as f32 * m;
                let y = if group.above {
                    pad
                } else {
                    pad + height + frame * 2.0 + guard * 0.4
                };
                // A long value may be wider than its bars: it is centred on them still.
                let spill = if group.above { 0.0 } else { before.min(after) };
                root = root.child(
                    text(group.text.clone())
                        .key(format!("{}:text:{i}", self.key))
                        .absolute()
                        .left(x - spill)
                        .top(y)
                        .w(w + spill * 2.0)
                        .h(line)
                        .font_size(font)
                        .line_height(line)
                        .family(Family::Mono)
                        .color(ink)
                        .max_lines(1)
                        .text_align(TextAlign::Center),
                );
            }
        }
        root
    }
}

/// A product label: a name, a price and the product's barcode.
pub struct BarcodeLabel<S> {
    key: Key,
    name: String,
    price: String,
    code: Barcode<S>,
}

impl<S: 'static> BarcodeLabel<S> {
    /// A label for the product `name` at `price` (already formatted), over `code`.
    pub fn new(
        key: impl Into<Key>,
        name: impl Into<String>,
        price: impl Into<String>,
        code: Barcode<S>,
    ) -> Self {
        BarcodeLabel {
            key: key.into(),
            name: name.into(),
            price: price.into(),
            code,
        }
    }

    /// Builds the label.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        // A label is printed: black on white in either theme, as its code is.
        let (ink, paper) = colors(None);
        col()
            .key(self.key.clone())
            .role(Role::Group)
            .label(self.name.clone())
            .shrink(0.0)
            .align(Align::Center)
            .gap(t.spacing.s2)
            .pad(t.spacing.s3)
            .radius(t.radii.medium)
            .fill(paper)
            .border(1.0, t.colors.line_strong)
            .child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .gap(t.spacing.s4)
                    .child(
                        text(self.name)
                            .key(format!("{}:name", self.key))
                            .grow(1.0)
                            .font_size(t.text.sm.size)
                            .weight(t.text.weight.medium)
                            .color(ink),
                    )
                    .child(
                        text(self.price)
                            .key(format!("{}:price", self.key))
                            .font_size(t.text.xl.size)
                            .weight(t.text.weight.semibold)
                            .tabular_nums()
                            .color(ink),
                    ),
            )
            .child(self.code.build(cx))
    }
}
