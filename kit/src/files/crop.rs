//! [`ImageCropper`]: a frame to drag and size over a picture, and [`crop_pixels`], which cuts
//! the chosen part out of the pixels.

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cursor, Cx, Direction, DragEvent, DragPhase, El, FillRule, Key,
    KeyEvent, Path, Picture, Rect, Role, col, el, image, path, row,
};

use super::crop_model::{CropEvent, CropHandle, CropperModel, ZOOM_MAX, clean_aspect};
use crate::button::{Button, ButtonSize, ButtonVariant, IconButton};
use crate::look::{Handler, quick, slip_spring};
use crate::segmented::Segmented;
use crate::slider::{Slider, SliderEvent};

/// The part of a picture a person chose: plain data, in whole picture pixels.
///
/// `turns` quarter turns clockwise are applied to the picture first; `x`, `y`, `width` and
/// `height` are in the turned picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Crop {
    /// Pixels from the left of the turned picture.
    pub x: u32,
    /// Pixels from its top.
    pub y: u32,
    /// The width of the part.
    pub width: u32,
    /// The height of the part.
    pub height: u32,
    /// Quarter turns clockwise, `0..=3`.
    pub turns: u8,
}

/// Pixels cut out of a picture, in the form they were given in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CroppedPixels {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// `width * height * 4` bytes, rows top to bottom.
    pub rgba: Vec<u8>,
}

/// Cuts `crop` out of `rgba`, a picture of `width` by `height` pixels of 4 bytes each.
///
/// `None` when the bytes are not those of such a picture, when the part is empty or when it
/// reaches outside the (turned) picture. Nothing is allocated before that is known.
pub fn crop_pixels(rgba: &[u8], width: u32, height: u32, crop: Crop) -> Option<CroppedPixels> {
    let (w, h) = (width as usize, height as usize);
    let bytes = w.checked_mul(h)?.checked_mul(4)?;
    if bytes == 0 || rgba.len() != bytes {
        return None;
    }
    let turns = crop.turns % 4;
    let (tw, th) = if turns.is_multiple_of(2) {
        (width, height)
    } else {
        (height, width)
    };
    let inside = |at: u32, len: u32, side: u32| at.checked_add(len).is_some_and(|end| end <= side);
    if crop.width == 0
        || crop.height == 0
        || !inside(crop.x, crop.width, tw)
        || !inside(crop.y, crop.height, th)
    {
        return None;
    }
    let (cw, ch) = (crop.width as usize, crop.height as usize);
    // No larger than the picture, so the product fits as `bytes` did.
    let mut out = Vec::with_capacity(cw * ch * 4);
    for oy in 0..ch {
        let ty = crop.y as usize + oy;
        if turns == 0 {
            let at = (ty * w + crop.x as usize) * 4;
            out.extend_from_slice(&rgba[at..at + cw * 4]);
            continue;
        }
        for ox in 0..cw {
            let tx = crop.x as usize + ox;
            let (sx, sy) = match turns {
                1 => (ty, h - 1 - tx),
                2 => (w - 1 - tx, h - 1 - ty),
                _ => (w - 1 - ty, tx),
            };
            let at = (sy * w + sx) * 4;
            out.extend_from_slice(&rgba[at..at + 4]);
        }
    }
    Some(CroppedPixels {
        width: crop.width,
        height: crop.height,
        rgba: out,
    })
}

/// One choice of shape for the frame.
#[derive(Clone, Debug, PartialEq)]
pub struct CropAspect {
    /// What it is called ("Free", "16:9").
    pub label: String,
    /// Width over height; `None` for any.
    pub ratio: Option<f32>,
}

impl CropAspect {
    /// A choice called `label`.
    pub fn new(label: impl Into<String>, ratio: Option<f32>) -> CropAspect {
        CropAspect {
            label: label.into(),
            ratio: clean_aspect(ratio),
        }
    }
}

/// The words of an [`ImageCropper`].
#[derive(Clone, Debug)]
pub struct CropperLabels {
    /// The frame's name ("Crop frame").
    pub frame: String,
    /// The zoom slider's ("Zoom").
    pub zoom: String,
    /// The turn button's ("Turn").
    pub turn: String,
    /// The reset button's ("Reset").
    pub reset: String,
    /// The name of the row of shapes ("Shape").
    pub shape: String,
}

/// A picture with a frame over it that is dragged and sized; what is outside is dimmed.
///
/// The frame is focusable: arrows move it, Shift with arrows sizes it, `+` and `-` zoom, `r`
/// turns, Home resets and Escape gives a drag up. The wheel zooms. The picture itself is never
/// read; [`CropperModel::crop`] is the answer, and [`crop_pixels`] applies it.
pub struct ImageCropper<S> {
    key: Key,
    picture: Picture,
    model: CropperModel,
    labels: CropperLabels,
    round: bool,
    aspects: Vec<CropAspect>,
    on_event: Option<Handler<S, CropEvent>>,
    on_change: Option<Handler<S, Crop>>,
    get: Option<fn(&mut S) -> &mut CropperModel>,
}

impl<S: 'static> ImageCropper<S> {
    /// A cropper over `picture`, whose size in pixels `model` was made with.
    pub fn new(
        key: impl Into<Key>,
        picture: &Picture,
        model: &CropperModel,
        labels: CropperLabels,
    ) -> ImageCropper<S> {
        ImageCropper {
            key: key.into(),
            picture: picture.clone(),
            model: model.clone(),
            labels,
            round: false,
            aspects: Vec::new(),
            on_event: None,
            on_change: None,
            get: None,
        }
    }

    /// Draws the frame as a circle. Give the model the aspect `1.0`.
    pub fn round(mut self, on: bool) -> Self {
        self.round = on;
        self
    }

    /// Offers these shapes under the picture.
    pub fn aspects(mut self, aspects: impl IntoIterator<Item = CropAspect>) -> Self {
        self.aspects = aspects.into_iter().collect();
        self
    }

    /// The model `get` finds takes what the person does.
    pub fn bind(mut self, get: fn(&mut S) -> &mut CropperModel) -> Self {
        self.get = Some(get);
        self
    }

    /// Hears every [`CropEvent`], for an app that applies them itself instead of [`Self::bind`].
    pub fn on_event(mut self, f: impl Fn(&mut S, &mut Act, CropEvent) + 'static) -> Self {
        self.on_event = Some(Rc::new(f));
        self
    }

    /// With [`Self::bind`]: hears the chosen part each time it has changed, once a drag ends.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, Crop) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    fn emitter(&self) -> Option<Handler<S, CropEvent>> {
        let Some(get) = self.get else {
            return self.on_event.clone();
        };
        let (heard, changed) = (self.on_event.clone(), self.on_change.clone());
        Some(Rc::new(move |s: &mut S, a: &mut Act, ev: CropEvent| {
            let model = get(s);
            let before = match (ev, model.drag) {
                // A drag is measured from where the frame was taken hold of.
                (CropEvent::Drop, Some((_, from))) => {
                    let mut was = model.clone();
                    was.frame = from;
                    was.crop()
                }
                _ => model.crop(),
            };
            model.apply(ev);
            let now = model.crop();
            let settled = !model.is_dragging();
            if let Some(f) = &heard {
                f(s, a, ev);
            }
            if settled
                && now != before
                && let Some(f) = &changed
            {
                f(s, a, now);
            }
        }))
    }

    /// Builds the stage and the controls under it.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let emit = self.emitter();
        let m = &self.model;
        let k = self.key.clone();
        let (sw, sh) = m.stage;
        let s = m.scale();
        let dragging = m.is_dragging();
        let (left, top) = m.on_stage(m.frame.x, m.frame.y);
        let (fw, fh) = (m.frame.w * s, m.frame.h * s);
        let side = m.side();

        let (mid_x, mid_y) = m.on_stage(side.0 / 2.0, side.1 / 2.0);
        let (iw, ih) = (m.source.0 as f32 * s, m.source.1 as f32 * s);
        let mut shot = image(&self.picture)
            .fit(weft::ImageFit::Fill)
            .key(format!("{k}:picture"))
            .a11y_hidden(true)
            .absolute()
            .left(mid_x - iw / 2.0)
            .top(mid_y - ih / 2.0)
            .size(iw, ih)
            .rotate(90.0 * m.turns as f32);
        if !dragging {
            shot = shot.animate(slip_spring());
        }

        let hole = Rect::new(left, top, fw, fh);
        let mut dim = Path::rect(Rect::new(0.0, 0.0, sw, sh));
        let cut = if self.round {
            Path::ellipse(hole)
        } else {
            Path::rect(hole)
        };
        append(&mut dim, &cut);
        let dim = path(dim)
            .view_box(Rect::new(0.0, 0.0, sw, sh))
            .absolute()
            .left(0.0)
            .top(0.0)
            .size(sw, sh)
            .path_fill(Color::BLACK.with_alpha(0.55))
            .fill_rule(FillRule::EvenOdd)
            .a11y_hidden(true);

        let now = m.crop();
        let mut frame = el()
            .key(format!("{k}:frame"))
            .role(Role::Group)
            .label(self.labels.frame.clone())
            .value_text(format!(
                "{} × {}, {}, {}",
                now.width, now.height, now.x, now.y
            ))
            .absolute()
            .left(left)
            .top(top)
            .size(fw, fh)
            .radius(if self.round { fw.min(fh) / 2.0 } else { 0.0 })
            .border(1.0, Color::WHITE.with_alpha(0.9))
            .focusable()
            .focus_ring(c.focus_ring)
            .cursor(if dragging {
                Cursor::Grabbing
            } else {
                Cursor::Grab
            });
        // The thirds, while the frame is in hand.
        for i in 1..3 {
            let f = i as f32 / 3.0;
            let line = || {
                el().absolute()
                    .fill(Color::WHITE.with_alpha(0.55))
                    .opacity(if dragging { 1.0 } else { 0.0 })
                    .ignore_pointer()
                    .animate(quick(t))
            };
            // Inside a circle a third's line is shorter than the box.
            let inset = if self.round {
                (1.0 - (1.0 - (2.0 * f - 1.0).powi(2)).sqrt()) / 2.0
            } else {
                0.0
            };
            frame = frame
                .child(
                    line()
                        .key(format!("{k}:third-v{i}"))
                        .left(fw * f - 1.0)
                        .top(fh * inset)
                        .size(1.0, fh * (1.0 - 2.0 * inset)),
                )
                .child(
                    line()
                        .key(format!("{k}:third-h{i}"))
                        .left(fw * inset)
                        .top(fh * f - 1.0)
                        .size(fw * (1.0 - 2.0 * inset), 1.0),
                );
        }

        let take = |e: El<S>, handle: CropHandle, emit: &Option<Handler<S, CropEvent>>| {
            let Some(f) = emit.clone() else {
                return e;
            };
            let focus = format!("{k}:frame");
            e.on_drag_with(move |s, a, ev: DragEvent| match ev.phase {
                DragPhase::Start => {
                    a.focus(focus.clone());
                    f(s, a, CropEvent::Grab(handle));
                }
                DragPhase::Move => f(s, a, CropEvent::Drag(ev.dx, ev.dy)),
                DragPhase::End => {
                    f(s, a, CropEvent::Drag(ev.dx, ev.dy));
                    f(s, a, CropEvent::Drop);
                }
            })
        };
        frame = take(frame, CropHandle::Move, &emit);
        if let Some(f) = emit.clone() {
            let zoom = m.zoom;
            frame = frame.on_key_with(move |s, a, ev: &KeyEvent| {
                if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt {
                    return false;
                }
                let step = if ev.mods.shift { 1.0 } else { 4.0 };
                let arrow = match ev.key.as_str() {
                    "ArrowLeft" => Some((-step, 0.0)),
                    "ArrowRight" => Some((step, 0.0)),
                    "ArrowUp" => Some((0.0, -step)),
                    "ArrowDown" => Some((0.0, step)),
                    _ => None,
                };
                let what = match (arrow, ev.key.as_str()) {
                    (Some((x, y)), _) if ev.mods.shift => CropEvent::Grow(x * 6.0, y * 6.0),
                    (Some((x, y)), _) => CropEvent::Nudge(x, y),
                    (None, "+" | "=") => CropEvent::Zoom(zoom * 1.2),
                    (None, "-") => CropEvent::Zoom(zoom / 1.2),
                    (None, "r" | "R") => CropEvent::Turn,
                    (None, "Home") => CropEvent::Reset,
                    (None, "Escape") if dragging => CropEvent::Cancel,
                    _ => return false,
                };
                f(s, a, what);
                true
            });
        }

        let mut stage = el()
            .key(format!("{k}:stage"))
            .size(sw, sh)
            .shrink(0.0)
            .clip()
            .radius(t.radii.medium)
            .fill(c.sunken)
            // A picture reads the same way in every layout.
            .dir(Direction::Ltr)
            .child(shot)
            .child(dim)
            .child(frame);

        // The handles sit on the frame's edge, over it, with room to take hold of.
        for handle in CropHandle::SIZING {
            let (hx, hy) = handle.signs();
            let corner = hx != 0 && hy != 0;
            let (x, y) = (
                left + fw * (f32::from(hx) + 1.0) / 2.0,
                top + fh * (f32::from(hy) + 1.0) / 2.0,
            );
            // A circle has its corners off the line: only the four edges are offered.
            if self.round && corner && fw.min(fh) > 0.0 {
                continue;
            }
            let (mw, mh) = if corner {
                (10.0, 10.0)
            } else if hy == 0 {
                (4.0, 18.0)
            } else {
                (18.0, 4.0)
            };
            let cursor = match (hx, hy) {
                (0, _) => Cursor::ResizeY,
                (_, 0) => Cursor::ResizeX,
                _ => Cursor::Pointer,
            };
            let hit = el()
                .key(format!("{k}:{}", handle.id()))
                .absolute()
                .left(x - 12.0)
                .top(y - 12.0)
                .size(24.0, 24.0)
                .center()
                .cursor(cursor)
                .a11y_hidden(true)
                .child(
                    el().size(mw, mh)
                        .radius(if corner { 3.0 } else { 2.0 })
                        .fill(Color::WHITE)
                        .border(1.0, Color::BLACK.with_alpha(0.35)),
                );
            stage = stage.child(take(hit, handle, &emit));
        }
        if let Some(f) = emit.clone() {
            let zoom = m.zoom;
            stage = stage.claims_wheel(|_| true).on_wheel_with(move |s, a, ev| {
                f(s, a, CropEvent::Zoom(zoom * (-ev.dy * 0.004).exp()));
            });
        }

        let mut bar = row().w(sw).align(Align::Center).gap(t.spacing.s2);
        let mut zoom = Slider::new(format!("{k}:zoom"), self.labels.zoom.clone())
            .range(1.0, f64::from(ZOOM_MAX))
            .step(0.1)
            .value(f64::from(m.zoom))
            .value_text(format!("{:.1}×", m.zoom));
        if let Some(f) = emit.clone() {
            zoom = zoom.on_event(move |s, a, ev| {
                if let SliderEvent::Drag(v) | SliderEvent::Step(v) = ev {
                    f(s, a, CropEvent::Zoom(v as f32));
                }
            });
        }
        bar = bar.child(el().grow(1.0).child(zoom.build(cx).grow(1.0)));
        let mut turn = IconButton::new(
            format!("{k}:turn"),
            self.labels.turn.clone(),
            Builtin::RotateCcw,
        )
        .size(ButtonSize::Compact);
        let mut reset = Button::new(format!("{k}:reset"), self.labels.reset.clone())
            .variant(ButtonVariant::Ghost)
            .size(ButtonSize::Compact);
        if let Some(f) = emit.clone() {
            let turning = f.clone();
            turn = turn.on_press(move |s, a| turning(s, a, CropEvent::Turn));
            reset = reset.on_press(move |s, a| f(s, a, CropEvent::Reset));
        }
        bar = bar.child(turn.build(cx)).child(reset.build(cx));

        let mut out = col()
            .key(self.key.clone())
            .gap(t.spacing.s2)
            .align(Align::Start)
            .child(stage)
            .child(bar);
        if !self.aspects.is_empty() && !self.round {
            let ratios: Vec<Option<f32>> = self.aspects.iter().map(|a| a.ratio).collect();
            // A turned frame shows the shape it was given, turned.
            let chosen = ratios.iter().position(|r| *r == m.aspect);
            let mut pick = Segmented::new(
                format!("{k}:shape"),
                self.labels.shape.clone(),
                self.aspects.iter().map(|a| a.label.clone()),
            )
            .size(ButtonSize::Compact)
            .equal(false)
            .selected(chosen);
            if let Some(f) = emit {
                pick = pick.on_select(move |s, a, i| {
                    f(s, a, CropEvent::Aspect(ratios.get(i).copied().flatten()));
                });
            }
            out = out.child(pick.build(cx));
        }
        out
    }
}

/// Adds the pieces of `more` to `to`.
fn append(to: &mut Path, more: &Path) {
    for seg in more.segments() {
        match *seg {
            weft::Seg::Move(p) => to.move_to(p),
            weft::Seg::Line(p) => to.line_to(p),
            weft::Seg::Quad(c, p) => to.quad_to(c, p),
            weft::Seg::Cubic(a, b, p) => to.cubic_to(a, b, p),
            weft::Seg::Close => to.close(),
        };
    }
}
