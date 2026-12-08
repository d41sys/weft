//! Freehand vector [`SignaturePad`]: captures smooth
//! multi-stroke GPU vector paths via pointer dragging, with undo and clear controls.

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Cap, Cursor, Cx, DragEvent, DragPhase, El, Key, Path, Point, Rect, Role,
    col, el, path, row, text,
};

use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::card::{CardStyle, card_frame};
use crate::look::{Action, scaled};

/// Persistent multi-stroke vector ink state for [`SignaturePad`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SignatureModel {
    strokes: Vec<Vec<Point>>,
}

impl SignatureModel {
    /// Creates a blank signature model.
    pub fn new() -> SignatureModel {
        SignatureModel::default()
    }

    /// Creates a signature model seeded with pre-drawn vector `strokes`.
    pub fn with_strokes(strokes: Vec<Vec<Point>>) -> SignatureModel {
        SignatureModel { strokes }
    }

    /// Returns all recorded vector strokes.
    pub fn strokes(&self) -> &[Vec<Point>] {
        &self.strokes
    }

    /// Returns `true` when no ink strokes are present.
    pub fn is_empty(&self) -> bool {
        self.strokes.is_empty()
    }

    /// Starts a new stroke at `pt`.
    pub fn begin_stroke(&mut self, pt: Point) {
        self.strokes.push(vec![pt]);
    }

    /// Appends `pt` to the active stroke if it moved at least `1.5 px` from the previous sample.
    pub fn push_point(&mut self, pt: Point) {
        let Some(last_stroke) = self.strokes.last_mut() else {
            self.strokes.push(vec![pt]);
            return;
        };
        if let Some(&prev) = last_stroke.last()
            && (pt.x - prev.x).hypot(pt.y - prev.y) < 1.5
        {
            return;
        }
        last_stroke.push(pt);
    }

    /// Removes the most recent stroke.
    pub fn undo(&mut self) -> bool {
        self.strokes.pop().is_some()
    }

    /// Clears all ink strokes.
    pub fn clear(&mut self) {
        self.strokes.clear();
    }
}

type SignatureGetter<S> = fn(&mut S) -> &mut SignatureModel;

/// Freehand vector drawing & signature canvas with undo and clear buttons.
pub struct SignaturePad<S> {
    key: Key,
    label: String,
    width: f32,
    height: f32,
    stroke_width: f32,
    model: Option<(SignatureModel, SignatureGetter<S>)>,
    on_change: Option<Action<S>>,
}

impl<S: 'static> SignaturePad<S> {
    /// Creates a signature pad bound to `model`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        model: &SignatureModel,
        get: SignatureGetter<S>,
    ) -> SignaturePad<S> {
        SignaturePad {
            key: key.into(),
            label: label.into(),
            width: 340.0,
            height: 156.0,
            stroke_width: 2.2,
            model: Some((model.clone(), get)),
            on_change: None,
        }
    }

    /// Sets the canvas size in logical px (default `340 × 156`).
    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.width = width.max(180.0);
        self.height = height.max(96.0);
        self
    }

    /// Sets the ink stroke width in logical px (default `2.2`).
    pub fn stroke_width(mut self, px: f32) -> Self {
        self.stroke_width = px.clamp(1.0, 8.0);
        self
    }

    /// Optional callback invoked when strokes are drawn, undone, or cleared.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the signature pad element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key_str = self.key.as_str().to_string();
        let w = self.width;
        let h = self.height;
        let view = Rect::new(0.0, 0.0, w, h);
        let (m, get) = match self.model {
            Some((m, g)) => (m, Some(g)),
            None => (SignatureModel::default(), None),
        };

        let mut ink_path = Path::new();
        for stroke in &m.strokes {
            if let Some(&first) = stroke.first() {
                ink_path.move_to(first);
                if stroke.len() == 1 {
                    ink_path.line_to(Point::new(first.x + 0.5, first.y + 0.5));
                } else {
                    for &pt in &stroke[1..] {
                        ink_path.line_to(pt);
                    }
                }
            }
        }

        let scale = crate::look::text_scale(t);
        let baseline_y = if scale > 1.0 {
            h - (30.0 * scale).min(h * 0.45)
        } else {
            h - 30.0
        };
        let mut canvas = card_frame(
            t,
            CardStyle::Sunken,
            el().key(format!("{key_str}:canvas"))
                .size(w, h)
                .shrink(0.0)
                .clip()
                .cursor(Cursor::Crosshair)
                .child(
                    el().absolute()
                        .left(16.0)
                        .right(16.0)
                        .top(baseline_y)
                        .h(1.0)
                        .fill(c.line_strong.with_alpha(0.6)),
                )
                .child(
                    text("Sign above line")
                        .font_size(scaled(t, 11.0))
                        .color(c.text_muted)
                        .absolute()
                        .left(16.0)
                        .top(baseline_y + 6.0),
                ),
        );

        if !m.strokes.is_empty() {
            canvas = canvas.child(
                path(ink_path)
                    .view_box(view)
                    .path_stroke(c.text_strong, self.stroke_width)
                    .stroke_cap(Cap::Round)
                    .size(w, h)
                    .absolute()
                    .left(0.0)
                    .top(0.0),
            );
        }

        if let Some(get) = get {
            let cb_draw = self.on_change.clone();
            canvas = canvas.on_drag_with(move |s, a, ev: DragEvent| {
                let pt = Point::new(ev.at.x.clamp(0.0, w), ev.at.y.clamp(0.0, h));
                match ev.phase {
                    DragPhase::Start => get(s).begin_stroke(pt),
                    DragPhase::Move | DragPhase::End => get(s).push_point(pt),
                }
                if ev.phase == DragPhase::End
                    && let Some(cb) = &cb_draw
                {
                    cb(s, a);
                }
            });
        }

        let empty = m.is_empty();
        let tool = |suffix: &str, words: &str, glyph: Builtin| {
            Button::new(format!("{key_str}:{suffix}"), words)
                .variant(ButtonVariant::Secondary)
                .size(ButtonSize::XSmall)
                .icon(glyph)
                .disabled(empty)
        };
        let mut undo_btn = tool("undo", "Undo", Builtin::RotateCcw);
        let mut clear_btn = tool("clear", "Clear", Builtin::Trash);

        if let Some(get) = get {
            let cb_u = self.on_change.clone();
            let cb_c = self.on_change;
            undo_btn = undo_btn.on_press(move |s, a| {
                if get(s).undo()
                    && let Some(cb) = &cb_u
                {
                    cb(s, a);
                }
            });
            clear_btn = clear_btn.on_press(move |s, a| {
                get(s).clear();
                if let Some(cb) = &cb_c {
                    cb(s, a);
                }
            });
        }

        let footer = row()
            .w(w)
            .align(Align::Center)
            .gap(6.0)
            .child(
                text(format!(
                    "{} {}",
                    m.strokes.len(),
                    if m.strokes.len() == 1 {
                        "stroke"
                    } else {
                        "strokes"
                    }
                ))
                .font_size(t.text.xs.size)
                .color(c.text_muted)
                .grow(1.0),
            )
            .child(undo_btn.build(cx).label("Undo stroke"))
            .child(clear_btn.build(cx).label("Clear signature"));

        col()
            .key(self.key)
            .role(Role::Group)
            .label(self.label)
            .gap(8.0)
            .child(canvas)
            .child(footer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signature_model_records_undoes_and_clears_strokes() {
        let mut m = SignatureModel::new();
        assert!(m.is_empty());
        m.begin_stroke(Point::new(10.0, 20.0));
        m.push_point(Point::new(10.5, 20.2)); // filtered (< 1.5 px)
        m.push_point(Point::new(24.0, 30.0));
        assert_eq!(m.strokes().len(), 1);
        assert_eq!(m.strokes()[0].len(), 2);
        assert!(m.undo());
        assert!(m.is_empty());
    }
}
