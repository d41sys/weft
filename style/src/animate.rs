//! Animation support on `ComputedStyle`: change detection, interpolation of
//! one animatable property, and the stacking-context test.
//!
//! Values that cannot interpolate switch halfway (`t < 0.5` keeps `from`),
//! the CSS discrete rule.

use crate::computed::*;
use crate::value::auto_of as len_to_auto;
use weft_base::*;

impl ComputedStyle {
    /// Whether `prop` differs between the two styles (starts a transition).
    pub fn differs(&self, other: &ComputedStyle, prop: PropertyId) -> bool {
        match prop {
            PropertyId::Opacity => self.opacity != other.opacity,
            PropertyId::Color => self.color != other.color,
            PropertyId::BackgroundColor => self.background_color != other.background_color,
            PropertyId::BackgroundImage => self.background_image != other.background_image,
            PropertyId::BorderColor => self.border_color != other.border_color,
            PropertyId::BorderWidth => self.border_width != other.border_width,
            PropertyId::BorderRadius => self.border_radius != other.border_radius,
            PropertyId::OutlineColor => self.outline_color != other.outline_color,
            PropertyId::OutlineWidth => self.outline_width != other.outline_width,
            PropertyId::OutlineOffset => self.outline_offset != other.outline_offset,
            PropertyId::BoxShadow => self.box_shadow != other.box_shadow,
            PropertyId::Width => self.width != other.width,
            PropertyId::Height => self.height != other.height,
            PropertyId::MinWidth => self.min_width != other.min_width,
            PropertyId::MinHeight => self.min_height != other.min_height,
            PropertyId::MaxWidth => self.max_width != other.max_width,
            PropertyId::MaxHeight => self.max_height != other.max_height,
            PropertyId::Top => self.inset.top != other.inset.top,
            PropertyId::Right => self.inset.right != other.inset.right,
            PropertyId::Bottom => self.inset.bottom != other.inset.bottom,
            PropertyId::Left => self.inset.left != other.inset.left,
            PropertyId::Margin => self.margin != other.margin,
            PropertyId::Padding => self.padding != other.padding,
            PropertyId::Gap => self.row_gap != other.row_gap || self.column_gap != other.column_gap,
            PropertyId::FlexGrow => self.flex_grow != other.flex_grow,
            PropertyId::FlexShrink => self.flex_shrink != other.flex_shrink,
            PropertyId::FlexBasis => self.flex_basis != other.flex_basis,
            PropertyId::Transform => self.transform != other.transform,
            PropertyId::TransformOrigin => self.transform_origin != other.transform_origin,
            PropertyId::Filter => self.filter != other.filter,
            PropertyId::BackdropFilter => self.backdrop_filter != other.backdrop_filter,
            PropertyId::FontSize => self.font_size != other.font_size,
            PropertyId::FontWeight => self.font_weight != other.font_weight,
            PropertyId::LetterSpacing => self.letter_spacing != other.letter_spacing,
            PropertyId::LineHeight => self.line_height != other.line_height,
            PropertyId::Visibility => self.visibility != other.visibility,
            PropertyId::ZIndex => self.z_index != other.z_index,
            PropertyId::GridTemplateColumns => {
                self.grid_template_columns != other.grid_template_columns
            }
            PropertyId::GridTemplateRows => self.grid_template_rows != other.grid_template_rows,
        }
    }

    /// Sets `prop` on `self` to the value between `from` (t = 0) and `to` (t = 1).
    /// `t` may leave 0..=1 (springs overshoot). Values that cannot interpolate
    /// switch at t = 0.5 (CSS discrete rule: `t < 0.5` takes `from`, else `to`).
    pub fn interpolate(
        &mut self,
        prop: PropertyId,
        from: &ComputedStyle,
        to: &ComputedStyle,
        t: f32,
    ) {
        match prop {
            PropertyId::Opacity => self.opacity = lerp(from.opacity, to.opacity, t),
            PropertyId::Color => self.color = from.color.lerp(to.color, t),
            PropertyId::BackgroundColor => {
                self.background_color = from.background_color.lerp(to.background_color, t)
            }
            PropertyId::BackgroundImage => {
                self.background_image =
                    lerp_bg_images(&from.background_image, &to.background_image, t).unwrap_or_else(
                        || pick(&from.background_image, &to.background_image, t).clone(),
                    );
            }
            PropertyId::BorderColor => {
                self.border_color = edges(from.border_color, to.border_color, |a, b| a.lerp(b, t));
            }
            PropertyId::BorderWidth => {
                self.border_width = edges(from.border_width, to.border_width, |a, b| {
                    non_negative(lerp(a, b, t))
                });
            }
            PropertyId::BorderRadius => {
                let (a, b) = (&from.border_radius, &to.border_radius);
                self.border_radius =
                    std::array::from_fn(|i| non_negative_len(lerp_len(a[i], b[i], t)));
            }
            PropertyId::OutlineColor => {
                self.outline_color = from.outline_color.lerp(to.outline_color, t)
            }
            PropertyId::OutlineWidth => {
                self.outline_width = non_negative(lerp(from.outline_width, to.outline_width, t));
            }
            PropertyId::OutlineOffset => {
                self.outline_offset = lerp(from.outline_offset, to.outline_offset, t)
            }
            PropertyId::BoxShadow => {
                self.box_shadow = lerp_shadows(&from.box_shadow, &to.box_shadow, t);
            }
            PropertyId::Width => self.width = size_auto(from.width, to.width, t),
            PropertyId::Height => self.height = size_auto(from.height, to.height, t),
            PropertyId::MinWidth => self.min_width = size_auto(from.min_width, to.min_width, t),
            PropertyId::MinHeight => self.min_height = size_auto(from.min_height, to.min_height, t),
            PropertyId::MaxWidth => self.max_width = size_auto(from.max_width, to.max_width, t),
            PropertyId::MaxHeight => self.max_height = size_auto(from.max_height, to.max_height, t),
            PropertyId::Top => self.inset.top = lerp_auto(from.inset.top, to.inset.top, t),
            PropertyId::Right => self.inset.right = lerp_auto(from.inset.right, to.inset.right, t),
            PropertyId::Bottom => {
                self.inset.bottom = lerp_auto(from.inset.bottom, to.inset.bottom, t)
            }
            PropertyId::Left => self.inset.left = lerp_auto(from.inset.left, to.inset.left, t),
            PropertyId::Margin => {
                self.margin = edges(from.margin, to.margin, |a, b| lerp_auto(a, b, t))
            }
            PropertyId::Padding => {
                self.padding = edges(from.padding, to.padding, |a, b| {
                    non_negative_len(lerp_len(a, b, t))
                });
            }
            PropertyId::Gap => {
                self.row_gap = non_negative_len(lerp_len(from.row_gap, to.row_gap, t));
                self.column_gap = non_negative_len(lerp_len(from.column_gap, to.column_gap, t));
            }
            PropertyId::FlexGrow => {
                self.flex_grow = non_negative(lerp(from.flex_grow, to.flex_grow, t))
            }
            PropertyId::FlexShrink => {
                self.flex_shrink = non_negative(lerp(from.flex_shrink, to.flex_shrink, t))
            }
            PropertyId::FlexBasis => self.flex_basis = size_auto(from.flex_basis, to.flex_basis, t),
            PropertyId::Transform => {
                self.transform = lerp_transforms(&from.transform, &to.transform, t)
                    .unwrap_or_else(|| pick(&from.transform, &to.transform, t).clone());
            }
            PropertyId::TransformOrigin => {
                self.transform_origin = (
                    lerp_len(from.transform_origin.0, to.transform_origin.0, t),
                    lerp_len(from.transform_origin.1, to.transform_origin.1, t),
                );
            }
            PropertyId::Filter => {
                self.filter = lerp_filters(&from.filter, &to.filter, t)
                    .unwrap_or_else(|| pick(&from.filter, &to.filter, t).clone());
            }
            PropertyId::BackdropFilter => {
                self.backdrop_filter = lerp_filters(&from.backdrop_filter, &to.backdrop_filter, t)
                    .unwrap_or_else(|| pick(&from.backdrop_filter, &to.backdrop_filter, t).clone());
            }
            PropertyId::FontSize => {
                self.font_size = non_negative(lerp(from.font_size, to.font_size, t))
            }
            PropertyId::FontWeight => {
                let w = lerp(from.font_weight as f32, to.font_weight as f32, t);
                self.font_weight = w.round().clamp(1.0, 1000.0) as u16;
            }
            PropertyId::LetterSpacing => {
                self.letter_spacing = lerp(from.letter_spacing, to.letter_spacing, t)
            }
            PropertyId::LineHeight => {
                self.line_height = match (from.line_height, to.line_height) {
                    (LineHeight::Number(a), LineHeight::Number(b)) => {
                        LineHeight::Number(non_negative(lerp(a, b, t)))
                    }
                    (LineHeight::Px(a), LineHeight::Px(b)) => {
                        LineHeight::Px(non_negative(lerp(a, b, t)))
                    }
                    (a, b) => *pick(&a, &b, t),
                };
            }
            PropertyId::Visibility => {
                self.visibility = if t <= 0.0 {
                    from.visibility
                } else if t >= 1.0 {
                    to.visibility
                } else if from.visibility == Visibility::Visible
                    || to.visibility == Visibility::Visible
                {
                    Visibility::Visible
                } else {
                    Visibility::Hidden
                };
            }
            PropertyId::ZIndex => {
                self.z_index = match (from.z_index, to.z_index) {
                    (Some(a), Some(b)) => Some(lerp(a as f32, b as f32, t).round() as i32),
                    (a, b) => *pick(&a, &b, t),
                };
            }
            PropertyId::GridTemplateColumns => {
                self.grid_template_columns =
                    lerp_tracks(&from.grid_template_columns, &to.grid_template_columns, t)
                        .unwrap_or_else(|| {
                            pick(&from.grid_template_columns, &to.grid_template_columns, t).clone()
                        });
            }
            PropertyId::GridTemplateRows => {
                self.grid_template_rows =
                    lerp_tracks(&from.grid_template_rows, &to.grid_template_rows, t)
                        .unwrap_or_else(|| {
                            pick(&from.grid_template_rows, &to.grid_template_rows, t).clone()
                        });
            }
        }
    }

    /// Whether the element creates a stacking context / compositing layer:
    /// opacity < 1, a transform, a filter, a backdrop filter, a blend mode,
    /// or a `z-index` on a positioned element.
    pub fn needs_layer(&self) -> bool {
        self.opacity < 1.0
            || !self.transform.is_empty()
            || !self.filter.is_empty()
            || !self.backdrop_filter.is_empty()
            || self.mix_blend_mode != BlendMode::Normal
            || (self.z_index.is_some() && self.position != Position::Static)
    }
}

// ---- scalars and picks ----

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Overshoot below zero is invalid for sizes, so it clamps at zero.
fn non_negative(v: f32) -> f32 {
    v.max(0.0)
}

/// The discrete rule.
fn pick<'a, T>(from: &'a T, to: &'a T, t: f32) -> &'a T {
    if t < 0.5 { from } else { to }
}

/// Applies `f` to each pair of edges.
fn edges<T: Copy, U>(a: Edges<T>, b: Edges<T>, f: impl Fn(T, T) -> U) -> Edges<U> {
    Edges {
        top: f(a.top, b.top),
        right: f(a.right, b.right),
        bottom: f(a.bottom, b.bottom),
        left: f(a.left, b.left),
    }
}

// ---- lengths ----

/// `(px, pct)` of a linear length; `None` for a basis-dependent `min()`/`max()`.
fn len_parts(l: LengthPct) -> Option<(f32, f32)> {
    match l {
        LengthPct::Px(v) => Some((v, 0.0)),
        LengthPct::Percent(p) => Some((0.0, p)),
        LengthPct::Calc { px, pct } => Some((px, pct)),
        LengthPct::Expr(_) => None,
    }
}

/// Interpolates `px` and `pct` separately; keeps the plain form when both
/// ends share it. A `min()`/`max()` end is discrete: blending it would need a
/// new expression per frame.
fn lerp_len(a: LengthPct, b: LengthPct, t: f32) -> LengthPct {
    match (a, b) {
        (LengthPct::Px(x), LengthPct::Px(y)) => LengthPct::Px(lerp(x, y, t)),
        (LengthPct::Percent(x), LengthPct::Percent(y)) => LengthPct::Percent(lerp(x, y, t)),
        _ => match (len_parts(a), len_parts(b)) {
            (Some((apx, apct)), Some((bpx, bpct))) => LengthPct::Calc {
                px: lerp(apx, bpx, t),
                pct: lerp(apct, bpct, t),
            },
            _ => *pick(&a, &b, t),
        },
    }
}

fn non_negative_len(l: LengthPct) -> LengthPct {
    match l {
        LengthPct::Px(v) => LengthPct::Px(non_negative(v)),
        LengthPct::Percent(p) => LengthPct::Percent(non_negative(p)),
        LengthPct::Calc { px, pct } => LengthPct::Calc {
            px: non_negative(px),
            pct: non_negative(pct),
        },
        // Parsed through a non-negative parser, which already clamps at 0.
        LengthPct::Expr(e) => LengthPct::Expr(e),
    }
}

fn auto_to_len(l: LengthPctAuto) -> Option<LengthPct> {
    match l {
        LengthPctAuto::Auto => None,
        LengthPctAuto::Px(v) => Some(LengthPct::Px(v)),
        LengthPctAuto::Percent(p) => Some(LengthPct::Percent(p)),
        LengthPctAuto::Calc { px, pct } => Some(LengthPct::Calc { px, pct }),
        LengthPctAuto::Expr(e) => Some(LengthPct::Expr(e)),
    }
}

/// Like `lerp_len`, but `auto` on either side is discrete.
fn lerp_auto(a: LengthPctAuto, b: LengthPctAuto, t: f32) -> LengthPctAuto {
    match (auto_to_len(a), auto_to_len(b)) {
        (Some(x), Some(y)) => len_to_auto(lerp_len(x, y, t)),
        _ => *pick(&a, &b, t),
    }
}

/// `lerp_auto` for size-like properties that cannot go negative.
fn size_auto(a: LengthPctAuto, b: LengthPctAuto, t: f32) -> LengthPctAuto {
    match lerp_auto(a, b, t) {
        LengthPctAuto::Auto => LengthPctAuto::Auto,
        l => len_to_auto(non_negative_len(auto_to_len(l).unwrap_or_default())),
    }
}

// ---- lists ----

/// Interpolates two lists index by index. The shorter list is padded with the
/// `identity` of the counterpart item; `pair` returns `None` when two items
/// cannot interpolate, which makes the whole list discrete.
fn lerp_padded<T: Copy>(
    from: &[T],
    to: &[T],
    identity: impl Fn(&T) -> T,
    pair: impl Fn(&T, &T) -> Option<T>,
) -> Option<Vec<T>> {
    let n = from.len().max(to.len());
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let item = match (from.get(i), to.get(i)) {
            (Some(a), Some(b)) => pair(a, b)?,
            (Some(a), None) => pair(a, &identity(a))?,
            (None, Some(b)) => pair(&identity(b), b)?,
            (None, None) => break,
        };
        out.push(item);
    }
    Some(out)
}

// ---- box-shadow ----

fn lerp_shadows(from: &[BoxShadow], to: &[BoxShadow], t: f32) -> Vec<BoxShadow> {
    let zero = |s: &BoxShadow| BoxShadow {
        color: Color::TRANSPARENT,
        inset: s.inset,
        ..BoxShadow::default()
    };
    let pair = |a: &BoxShadow, b: &BoxShadow| {
        if a.inset != b.inset {
            return Some(*pick(a, b, t));
        }
        Some(BoxShadow {
            x: lerp(a.x, b.x, t),
            y: lerp(a.y, b.y, t),
            blur: non_negative(lerp(a.blur, b.blur, t)),
            spread: lerp(a.spread, b.spread, t),
            color: a.color.lerp(b.color, t),
            inset: a.inset,
        })
    };
    // `pair` never fails, so the padded list always exists.
    lerp_padded(from, to, zero, pair).unwrap_or_default()
}

// ---- filter ----

fn filter_identity(f: &Filter) -> Filter {
    match f {
        Filter::Blur(_) => Filter::Blur(0.0),
        Filter::Brightness(_) => Filter::Brightness(1.0),
        Filter::Contrast(_) => Filter::Contrast(1.0),
        Filter::Saturate(_) => Filter::Saturate(1.0),
        Filter::Grayscale(_) => Filter::Grayscale(0.0),
        Filter::Sepia(_) => Filter::Sepia(0.0),
        Filter::Invert(_) => Filter::Invert(0.0),
        Filter::Opacity(_) => Filter::Opacity(1.0),
        Filter::HueRotate(_) => Filter::HueRotate(0.0),
        Filter::DropShadow { .. } => Filter::DropShadow {
            x: 0.0,
            y: 0.0,
            blur: 0.0,
            color: Color::TRANSPARENT,
        },
    }
}

fn lerp_filter_pair(a: &Filter, b: &Filter, t: f32) -> Option<Filter> {
    let nn = |a: f32, b: f32| non_negative(lerp(a, b, t));
    let unit = |a: f32, b: f32| lerp(a, b, t).clamp(0.0, 1.0);
    Some(match (*a, *b) {
        (Filter::Blur(x), Filter::Blur(y)) => Filter::Blur(nn(x, y)),
        (Filter::Brightness(x), Filter::Brightness(y)) => Filter::Brightness(nn(x, y)),
        (Filter::Contrast(x), Filter::Contrast(y)) => Filter::Contrast(nn(x, y)),
        (Filter::Saturate(x), Filter::Saturate(y)) => Filter::Saturate(nn(x, y)),
        (Filter::Grayscale(x), Filter::Grayscale(y)) => Filter::Grayscale(unit(x, y)),
        (Filter::Sepia(x), Filter::Sepia(y)) => Filter::Sepia(unit(x, y)),
        (Filter::Invert(x), Filter::Invert(y)) => Filter::Invert(unit(x, y)),
        (Filter::Opacity(x), Filter::Opacity(y)) => Filter::Opacity(unit(x, y)),
        (Filter::HueRotate(x), Filter::HueRotate(y)) => Filter::HueRotate(lerp(x, y, t)),
        (
            Filter::DropShadow {
                x: ax,
                y: ay,
                blur: ab,
                color: ac,
            },
            Filter::DropShadow {
                x: bx,
                y: by,
                blur: bb,
                color: bc,
            },
        ) => Filter::DropShadow {
            x: lerp(ax, bx, t),
            y: lerp(ay, by, t),
            blur: nn(ab, bb),
            color: ac.lerp(bc, t),
        },
        _ => return None,
    })
}

fn lerp_filters(from: &[Filter], to: &[Filter], t: f32) -> Option<Vec<Filter>> {
    lerp_padded(from, to, filter_identity, |a, b| lerp_filter_pair(a, b, t))
}

// ---- transform ----

fn transform_identity(op: &TransformOp) -> TransformOp {
    match op {
        TransformOp::Translate(..) => {
            TransformOp::Translate(LengthPct::Px(0.0), LengthPct::Px(0.0))
        }
        TransformOp::Scale(..) => TransformOp::Scale(1.0, 1.0),
        TransformOp::Rotate(_) => TransformOp::Rotate(0.0),
        TransformOp::Skew(..) => TransformOp::Skew(0.0, 0.0),
        TransformOp::Matrix(_) => TransformOp::Matrix(Transform::IDENTITY.m),
    }
}

fn lerp_transform_pair(a: &TransformOp, b: &TransformOp, t: f32) -> Option<TransformOp> {
    Some(match (*a, *b) {
        (TransformOp::Translate(ax, ay), TransformOp::Translate(bx, by)) => {
            TransformOp::Translate(lerp_len(ax, bx, t), lerp_len(ay, by, t))
        }
        (TransformOp::Scale(ax, ay), TransformOp::Scale(bx, by)) => {
            TransformOp::Scale(lerp(ax, bx, t), lerp(ay, by, t))
        }
        (TransformOp::Rotate(x), TransformOp::Rotate(y)) => TransformOp::Rotate(lerp(x, y, t)),
        (TransformOp::Skew(ax, ay), TransformOp::Skew(bx, by)) => {
            TransformOp::Skew(lerp(ax, bx, t), lerp(ay, by, t))
        }
        (TransformOp::Matrix(x), TransformOp::Matrix(y)) => {
            TransformOp::Matrix(std::array::from_fn(|i| lerp(x[i], y[i], t)))
        }
        _ => return None,
    })
}

fn lerp_transforms(from: &[TransformOp], to: &[TransformOp], t: f32) -> Option<Vec<TransformOp>> {
    lerp_padded(from, to, transform_identity, |a, b| {
        lerp_transform_pair(a, b, t)
    })
}

// ---- background-image ----

fn lerp_stops(a: &[ColorStop], b: &[ColorStop], t: f32) -> Option<Vec<ColorStop>> {
    if a.len() != b.len() {
        return None;
    }
    a.iter()
        .zip(b)
        .map(|(x, y)| {
            let pos = match (x.pos, y.pos) {
                (Some(p), Some(q)) => Some(lerp_len(p, q, t)),
                (None, None) => None,
                _ => return None,
            };
            Some(ColorStop {
                color: x.color.lerp(y.color, t),
                pos,
            })
        })
        .collect()
}

fn lerp_bg_pair(a: &BgImage, b: &BgImage, t: f32) -> Option<BgImage> {
    match (a, b) {
        (
            BgImage::Linear {
                angle: aa,
                stops: asx,
                repeating: ar,
            },
            BgImage::Linear {
                angle: ba,
                stops: bsx,
                repeating: br,
            },
        ) if ar == br => Some(BgImage::Linear {
            angle: lerp(*aa, *ba, t),
            stops: lerp_stops(asx, bsx, t)?,
            repeating: *ar,
        }),
        (
            BgImage::Radial {
                shape: ash,
                at: aat,
                stops: asx,
                repeating: ar,
            },
            BgImage::Radial {
                shape: bsh,
                at: bat,
                stops: bsx,
                repeating: br,
            },
        ) if ash == bsh && ar == br => Some(BgImage::Radial {
            shape: *ash,
            at: (lerp_len(aat.0, bat.0, t), lerp_len(aat.1, bat.1, t)),
            stops: lerp_stops(asx, bsx, t)?,
            repeating: *ar,
        }),
        _ => None,
    }
}

fn lerp_bg_images(from: &[BgImage], to: &[BgImage], t: f32) -> Option<Vec<BgImage>> {
    if from.len() != to.len() {
        return None;
    }
    from.iter()
        .zip(to)
        .map(|(a, b)| lerp_bg_pair(a, b, t))
        .collect()
}

// ---- grid tracks ----

fn lerp_breadth(a: TrackBreadth, b: TrackBreadth, t: f32) -> Option<TrackBreadth> {
    Some(match (a, b) {
        (TrackBreadth::Px(x), TrackBreadth::Px(y)) => TrackBreadth::Px(non_negative(lerp(x, y, t))),
        (TrackBreadth::Percent(x), TrackBreadth::Percent(y)) => {
            TrackBreadth::Percent(non_negative(lerp(x, y, t)))
        }
        (TrackBreadth::Fr(x), TrackBreadth::Fr(y)) => TrackBreadth::Fr(non_negative(lerp(x, y, t))),
        (TrackBreadth::Auto, TrackBreadth::Auto) => TrackBreadth::Auto,
        (TrackBreadth::MinContent, TrackBreadth::MinContent) => TrackBreadth::MinContent,
        (TrackBreadth::MaxContent, TrackBreadth::MaxContent) => TrackBreadth::MaxContent,
        _ => return None,
    })
}

fn lerp_track_size(a: TrackSize, b: TrackSize, t: f32) -> Option<TrackSize> {
    Some(match (a, b) {
        (TrackSize::Breadth(x), TrackSize::Breadth(y)) => {
            TrackSize::Breadth(lerp_breadth(x, y, t)?)
        }
        (TrackSize::MinMax(a1, a2), TrackSize::MinMax(b1, b2)) => {
            TrackSize::MinMax(lerp_breadth(a1, b1, t)?, lerp_breadth(a2, b2, t)?)
        }
        (TrackSize::FitContent(x), TrackSize::FitContent(y)) => {
            TrackSize::FitContent(non_negative_len(lerp_len(x, y, t)))
        }
        _ => return None,
    })
}

fn lerp_track_item(a: &TrackListItem, b: &TrackListItem, t: f32) -> Option<TrackListItem> {
    match (a, b) {
        (TrackListItem::Single(x), TrackListItem::Single(y)) => {
            Some(TrackListItem::Single(lerp_track_size(*x, *y, t)?))
        }
        (
            TrackListItem::Repeat(RepeatCount::Count(n), xs),
            TrackListItem::Repeat(RepeatCount::Count(m), ys),
        ) if n == m && xs.len() == ys.len() => {
            let inner = xs
                .iter()
                .zip(ys)
                .map(|(x, y)| lerp_track_size(*x, *y, t))
                .collect::<Option<Vec<_>>>()?;
            Some(TrackListItem::Repeat(RepeatCount::Count(*n), inner))
        }
        _ => None,
    }
}

fn lerp_tracks(from: &[TrackListItem], to: &[TrackListItem], t: f32) -> Option<Vec<TrackListItem>> {
    if from.len() != to.len() {
        return None;
    }
    from.iter()
        .zip(to)
        .map(|(a, b)| lerp_track_item(a, b, t))
        .collect()
}
