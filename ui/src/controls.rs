//! Painting of form controls and scrollbars.
//!
//! OWNER: controls agent. Called by `paint.rs` (paint agent). All rects are in
//! the space the paint pass currently emits into (the enclosing layer's
//! space), NOT local space: the caller passes the node's border box in that
//! space and local coordinates from `forms.rs`/`scroll.rs` are translated by its origin.
//!
//! Strokes (check mark, select chevron) are chains of small round dots: the display list has no
//! path command, and rotated rects would each need a layer. Translucent strokes are wrapped in one
//! group layer so overlapping dots do not darken each other.

use std::sync::Arc;
use std::time::Instant;

use slotmap::Key;
use weft_base::{BlendMode, Color, Edges, Point, Radii, Rect, TextAlign, TextWrap, Transform};
use weft_gfx::{BorderKind, Cmd, Layer, Paint};
use weft_style::{BorderStyle, ElementState};
use weft_text::{LayoutOptions, TextRun, TextStyle};

use crate::forms::ControlKind;
use crate::{NodeId, Ui};

/// Half-width of the range thumb; the track is inset by it so the thumb stays inside the content box.
const THUMB_R: f32 = 8.0;
/// Room the select reserves on the right for its chevron.
const SELECT_ARROW: f32 = 22.0;
/// Fallback accent when the element's colour is fully transparent.
const FALLBACK_ACCENT: Color = Color::new(0.231, 0.510, 0.965, 1.0);

/// The style values every control painter needs, copied out so `self` can be borrowed mutably.
struct Look {
    color: Color,
    bg: Color,
    caret: Option<Color>,
    border: Edges<f32>,
    /// CSS gives the box a background or a visible border, so only the mark is drawn here.
    styled: bool,
    /// Border box inset by border and padding.
    content: Rect,
    disabled: bool,
}

impl Look {
    fn accent(&self) -> Color {
        if self.color.a > 0.0 {
            self.color
        } else {
            FALLBACK_ACCENT
        }
    }
}

fn solid(rect: Rect, radii: Radii, color: Color) -> Cmd {
    Cmd::Rect {
        rect,
        radii,
        paint: Paint::Solid(color),
    }
}

fn luminance(c: Color) -> f32 {
    0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b
}

/// Black or white, whichever reads on `c`.
fn contrast_on(c: Color) -> Color {
    if luminance(c) > 0.6 {
        Color::new(0.1, 0.1, 0.1, 1.0)
    } else {
        Color::WHITE
    }
}

fn layer_id(node: NodeId, salt: u64) -> u64 {
    node.data().as_ffi().rotate_left(7) ^ (0xC0DE_0000_0000_0000 | salt)
}

/// Runs `body` inside a layer of `opacity` (no layer when opaque).
fn group(
    out: &mut Vec<Cmd>,
    id: u64,
    bounds: Rect,
    opacity: f32,
    body: impl FnOnce(&mut Vec<Cmd>),
) {
    if opacity >= 0.999 {
        body(out);
        return;
    }
    out.push(Cmd::PushLayer(Layer {
        id,
        bounds,
        radii: Radii::ZERO,
        opacity,
        transform: Transform::IDENTITY,
        blend: BlendMode::Normal,
        filters: Vec::new(),
        backdrop: Vec::new(),
    }));
    body(out);
    out.push(Cmd::PopLayer);
}

/// A stroke from `a` to `b` of thickness `t` made of overlapping round dots.
fn stroke(out: &mut Vec<Cmd>, a: Point, b: Point, t: f32, color: Color) {
    let len = ((b.x - a.x).powi(2) + (b.y - a.y).powi(2)).sqrt();
    let n = (len / (t * 0.5)).ceil().max(1.0) as usize;
    let r = t * 0.5;
    for i in 0..=n {
        let k = i as f32 / n as f32;
        let x = a.x + (b.x - a.x) * k;
        let y = a.y + (b.y - a.y) * k;
        out.push(solid(Rect::new(x - r, y - r, t, t), Radii::all(r), color));
    }
}

fn draw_check_radio(out: &mut Vec<Cmd>, rect: Rect, look: &Look, radio: bool, checked: bool) {
    let side = rect.w.min(rect.h).min(16.0);
    if side <= 0.0 {
        return;
    }
    let b = Rect::new(
        rect.x + (rect.w - side) * 0.5,
        rect.y + (rect.h - side) * 0.5,
        side,
        side,
    );
    let radii = Radii::all(if radio {
        side * 0.5
    } else {
        3.0_f32.min(side * 0.5)
    });
    let accent = look.accent();
    let mark = if look.styled {
        if look.bg.a > 0.0 {
            contrast_on(look.bg)
        } else {
            look.color
        }
    } else {
        if checked {
            out.push(solid(b, radii, accent));
        } else {
            out.push(solid(b, radii, look.color.with_alpha(0.08)));
            out.push(Cmd::Border {
                rect: b,
                radii,
                widths: Edges::all(1.0),
                colors: Edges::all(look.color.with_alpha(0.5)),
                kind: BorderKind::Solid,
            });
        }
        contrast_on(accent)
    };
    if !checked {
        return;
    }
    if radio {
        let d = side * 0.38;
        let c = b.center();
        out.push(solid(
            Rect::new(c.x - d * 0.5, c.y - d * 0.5, d, d),
            Radii::all(d * 0.5),
            mark,
        ));
    } else {
        let p = |fx: f32, fy: f32| Point::new(b.x + fx * side, b.y + fy * side);
        let t = (side * 0.13).max(1.5);
        stroke(out, p(0.25, 0.52), p(0.43, 0.70), t, mark);
        stroke(out, p(0.43, 0.70), p(0.76, 0.31), t, mark);
    }
}

fn draw_range(out: &mut Vec<Cmd>, rect: Rect, look: &Look, frac: f32) {
    let cy = rect.y + rect.h * 0.5;
    let x0 = look.content.x + THUMB_R;
    let w = (look.content.right() - THUMB_R - x0).max(0.0);
    let accent = look.accent();
    let track = Rect::new(x0, cy - 2.0, w, 4.0);
    out.push(solid(track, Radii::all(2.0), look.color.mul_alpha(0.2)));
    let fill_w = w * frac;
    if fill_w > 0.0 {
        out.push(solid(
            Rect::new(x0, cy - 2.0, fill_w, 4.0),
            Radii::all(2.0),
            accent,
        ));
    }
    let cx = x0 + fill_w;
    let thumb = Rect::new(cx - THUMB_R, cy - THUMB_R, THUMB_R * 2.0, THUMB_R * 2.0);
    let round = Radii::all(THUMB_R);
    out.push(Cmd::Shadow {
        rect: thumb,
        radii: round,
        offset: Point::new(0.0, 1.0),
        blur: 3.0,
        spread: 0.0,
        color: Color::new(0.0, 0.0, 0.0, 0.3),
        inset: false,
    });
    out.push(solid(thumb, round, Color::WHITE));
    out.push(Cmd::Border {
        rect: thumb,
        radii: round,
        widths: Edges::all(1.0),
        colors: Edges::all(Color::new(0.0, 0.0, 0.0, 0.15)),
        kind: BorderKind::Solid,
    });
}

fn draw_progress(out: &mut Vec<Cmd>, rect: Rect, look: &Look, frac: Option<f32>) {
    let accent = look.accent();
    let track = if look.styled {
        look.content
    } else {
        let th = rect.h.min(8.0);
        let t = Rect::new(rect.x, rect.y + (rect.h - th) * 0.5, rect.w, th);
        out.push(solid(t, Radii::all(th * 0.5), look.color.mul_alpha(0.2)));
        t
    };
    if track.is_empty() {
        return;
    }
    let (x, w) = match frac {
        Some(f) => (track.x, track.w * f.clamp(0.0, 1.0)),
        None => (track.x, track.w * 0.3),
    };
    if w > 0.0 {
        out.push(solid(
            Rect::new(x, track.y, w, track.h),
            Radii::all(track.h * 0.5),
            accent,
        ));
    }
}

fn draw_chevron(out: &mut Vec<Cmd>, cx: f32, cy: f32, color: Color) {
    let t = 1.6;
    stroke(
        out,
        Point::new(cx - 3.5, cy - 1.5),
        Point::new(cx, cy + 2.0),
        t,
        color,
    );
    stroke(
        out,
        Point::new(cx, cy + 2.0),
        Point::new(cx + 3.5, cy - 1.5),
        t,
        color,
    );
}

impl Ui {
    /// Draws the content of a form control above its CSS background/border:
    /// text inputs/textareas (text from `form_view`, selection under the text, placeholder, preedit underline,
    /// caret blinking via `form_caret_visible`), checkbox/radio marks, range track and thumb, progress bar,
    /// select label and arrow. Does nothing for other elements. `rect` = border box.
    /// Text fields clip to their content box (push/pop clip inside `out`).
    pub(crate) fn paint_control(
        &mut self,
        node: NodeId,
        rect: Rect,
        now: Instant,
        out: &mut Vec<Cmd>,
    ) {
        let Some(kind) = self.control_kind(node) else {
            return;
        };
        let Some(look) = self.control_look(node, rect) else {
            return;
        };
        match kind {
            ControlKind::TextInput | ControlKind::Textarea => {
                self.paint_text_field(node, rect, &look, now, out)
            }
            ControlKind::Checkbox | ControlKind::Radio => {
                let checked = self
                    .dom
                    .element(node)
                    .is_some_and(|e| e.state.contains(ElementState::CHECKED));
                let radio = kind == ControlKind::Radio;
                let dim = if look.disabled { 0.5 } else { 1.0 };
                group(out, layer_id(node, 1), rect.outset(1.0), dim, |out| {
                    draw_check_radio(out, rect, &look, radio, checked)
                });
            }
            ControlKind::Range => {
                let frac = self.form_fraction(node).unwrap_or(0.0).clamp(0.0, 1.0);
                let dim = if look.disabled { 0.5 } else { 1.0 };
                group(out, layer_id(node, 2), rect.outset(5.0), dim, |out| {
                    draw_range(out, rect, &look, frac)
                });
            }
            ControlKind::Progress => {
                let frac = self.form_fraction(node);
                let dim = if look.disabled { 0.5 } else { 1.0 };
                group(out, layer_id(node, 3), rect, dim, |out| {
                    draw_progress(out, rect, &look, frac)
                });
            }
            ControlKind::Select => self.paint_select(node, rect, &look, out),
        }
    }

    /// Draws the overlay scrollbars of a scroll container (`scrollbar_paint` from `scroll.rs`), after its
    /// content and outside its content clip. `rect` = border box.
    pub(crate) fn paint_scrollbars(
        &mut self,
        node: NodeId,
        rect: Rect,
        now: Instant,
        out: &mut Vec<Cmd>,
    ) {
        let Some(sp) = self.scrollbar_paint(node, now) else {
            return;
        };
        if sp.opacity <= 0.0 {
            return;
        }
        let o = rect.origin();
        let thumb_color = sp.thumb.mul_alpha(sp.opacity);
        let track_color = sp.track.mul_alpha(sp.opacity);
        for (a, b) in [sp.vertical, sp.horizontal].into_iter().flatten() {
            // The thumb is the smaller rect, whichever order the model reports them in.
            let (track, thumb) = if a.w * a.h >= b.w * b.h {
                (a, b)
            } else {
                (b, a)
            };
            let round = |r: Rect| Radii::all(r.w.min(r.h) * 0.5);
            if !track_color.is_transparent() && !track.is_empty() {
                let t = track.translate(o);
                out.push(solid(t, round(t), track_color));
            }
            if !thumb_color.is_transparent() && !thumb.is_empty() {
                let t = thumb.translate(o);
                out.push(solid(t, round(t), thumb_color));
            }
        }
    }

    /// Copies the style values the control painters use.
    fn control_look(&self, node: NodeId, rect: Rect) -> Option<Look> {
        let s = self.style_of(node)?;
        let el = self.dom.element(node)?;
        let border = Edges::new(
            if s.border_style.top == BorderStyle::None {
                0.0
            } else {
                s.border_width.top
            },
            if s.border_style.right == BorderStyle::None {
                0.0
            } else {
                s.border_width.right
            },
            if s.border_style.bottom == BorderStyle::None {
                0.0
            } else {
                s.border_width.bottom
            },
            if s.border_style.left == BorderStyle::None {
                0.0
            } else {
                s.border_width.left
            },
        );
        let pad = Edges::new(
            s.padding.top.resolve(rect.w),
            s.padding.right.resolve(rect.w),
            s.padding.bottom.resolve(rect.w),
            s.padding.left.resolve(rect.w),
        );
        let content = rect.inset(border).inset(pad);
        Some(Look {
            color: s.color,
            bg: s.background_color,
            caret: s.caret_color,
            border,
            styled: s.background_color.a > 0.0
                || border.top > 0.0
                || border.right > 0.0
                || border.bottom > 0.0
                || border.left > 0.0,
            content,
            disabled: el.state.contains(ElementState::DISABLED),
        })
    }

    fn paint_text_field(
        &mut self,
        node: NodeId,
        rect: Rect,
        look: &Look,
        now: Instant,
        out: &mut Vec<Cmd>,
    ) {
        let Some(view) = self.form_view(node, now) else {
            return;
        };
        let o = rect.origin();
        let dim = if look.disabled { 0.5 } else { 1.0 };
        let (sel_bg, placeholder_color) = match self.dom.element(node) {
            Some(el) => (
                el.style
                    .selection
                    .as_ref()
                    .map(|s| s.background_color)
                    .filter(|c| c.a > 0.0),
                el.style.placeholder.as_ref().map(|s| s.color),
            ),
            None => (None, None),
        };
        let text_color = if view.placeholder {
            placeholder_color.unwrap_or_else(|| look.color.mul_alpha(0.5))
        } else {
            look.color
        }
        .mul_alpha(dim);

        out.push(Cmd::PushClip {
            rect: view.clip.translate(o),
            radii: Radii::ZERO,
        });
        let sel_color = sel_bg
            .unwrap_or_else(|| look.accent().with_alpha(0.35))
            .mul_alpha(dim);
        for r in &view.selection {
            out.push(solid(r.translate(o), Radii::ZERO, sel_color));
        }
        let colors: Arc<[Color]> = Arc::new([text_color]);
        out.push(Cmd::Text {
            origin: view.origin + o,
            layout: view.layout.clone(),
            colors,
        });
        let underline = look.color.mul_alpha(dim);
        for r in &view.preedit {
            let r = r.translate(o);
            let line = if r.h <= 2.0 {
                r
            } else {
                Rect::new(r.x, r.bottom() - 1.0, r.w, 1.0)
            };
            out.push(solid(line, Radii::ZERO, underline));
        }
        if let Some(c) = view.caret
            && !look.disabled
            && self.form_caret_visible(now)
        {
            let c = c.translate(o);
            out.push(solid(
                Rect::new(c.x, c.y, 1.0, c.h),
                Radii::ZERO,
                look.caret.unwrap_or(look.color),
            ));
        }
        out.push(Cmd::PopClip);
    }

    fn paint_select(&mut self, node: NodeId, rect: Rect, look: &Look, out: &mut Vec<Cmd>) {
        let value = self.value(node);
        let label = self.option_label(node, &value).unwrap_or(value);
        let avail = look.content.w - SELECT_ARROW;
        if !label.is_empty()
            && avail > 0.0
            && let Some(s) = self.style_of(node)
        {
            let style = TextStyle {
                families: s.font_family.clone(),
                size: s.font_size,
                weight: s.font_weight,
                italic: s.font_italic,
                letter_spacing: s.letter_spacing,
                line_height: Some(s.line_height.resolve(s.font_size)),
                tabular_nums: s.tabular_nums,
            };
            let runs = [TextRun {
                range: 0..label.len(),
                style,
            }];
            let opts = LayoutOptions {
                max_width: Some(avail),
                wrap: TextWrap::None,
                align: TextAlign::Start,
                max_lines: Some(1),
                ellipsis: true,
            };
            let layout = self.fonts.layout(&label, &runs, &opts);
            let y = look.content.y + (look.content.h - layout.size.h) * 0.5;
            let color = look.color.mul_alpha(if look.disabled { 0.5 } else { 1.0 });
            let colors: Arc<[Color]> = Arc::new([color]);
            out.push(Cmd::Text {
                origin: Point::new(look.content.x, y),
                layout,
                colors,
            });
        }
        let cx = rect.right() - look.border.right - 11.0;
        let cy = rect.y + rect.h * 0.5;
        let opacity = if look.disabled { 0.35 } else { 0.7 };
        group(
            out,
            layer_id(node, 4),
            Rect::new(cx - 6.0, cy - 5.0, 12.0, 10.0),
            opacity,
            |out| {
                draw_chevron(out, cx, cy, look.color.with_alpha(1.0));
            },
        );
    }

    /// Text of the `<option>` whose value (attribute, else trimmed text) is `value`; the first
    /// option when none matches, as browsers show.
    fn option_label(&self, select: NodeId, value: &str) -> Option<String> {
        fn walk(
            ui: &Ui,
            parent: NodeId,
            value: &str,
            first: &mut Option<String>,
        ) -> Option<String> {
            for &c in ui.dom.children(parent) {
                match ui.dom.tag(c) {
                    Some("option") => {
                        let text = ui.text_content(c);
                        let text = text.trim();
                        if ui.dom.attr(c, "value").unwrap_or(text) == value {
                            return Some(text.to_string());
                        }
                        if first.is_none() {
                            *first = Some(text.to_string());
                        }
                    }
                    Some("optgroup") => {
                        if let Some(found) = walk(ui, c, value, first) {
                            return Some(found);
                        }
                    }
                    _ => {}
                }
            }
            None
        }
        let mut first = None;
        walk(self, select, value, &mut first).or(first)
    }
}
