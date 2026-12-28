//! Interactive 2D [`ZoomPan`] viewport: a drag or the wheel pans, a pinch or the wheel with Cmd
//! or Ctrl held zooms, and there are compact floating zoom controls.

use weft::{
    Align, Builtin, Cursor, Cx, DragEvent, DragPhase, El, GestureStep, Key, KeyEvent, Point, Role,
    Size, WheelEvent, el, row,
};

use crate::button::{Button, ButtonSize, ButtonVariant, IconButton};
use crate::card::{CardStyle, card_frame};

/// Persistent pan & zoom state for a [`ZoomPan`] viewport.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZoomPanModel {
    /// Horizontal pan offset in logical px.
    pub pan_x: f32,
    /// Vertical pan offset in logical px.
    pub pan_y: f32,
    /// Current zoom scale factor (default `1.0`).
    pub zoom: f32,
    /// Minimum allowed zoom factor.
    pub min_zoom: f32,
    /// Maximum allowed zoom factor.
    pub max_zoom: f32,
    drag_origin: Option<(f32, f32, f32, f32)>,
}

impl Default for ZoomPanModel {
    fn default() -> Self {
        ZoomPanModel {
            pan_x: 0.0,
            pan_y: 0.0,
            zoom: 1.0,
            min_zoom: 0.25,
            max_zoom: 4.0,
            drag_origin: None,
        }
    }
}

impl ZoomPanModel {
    /// Creates a default `1.0×` zoom-pan model.
    pub fn new() -> ZoomPanModel {
        ZoomPanModel::default()
    }

    /// Multiplies zoom by `factor`, clamped within `[min_zoom, max_zoom]`.
    pub fn zoom_by(&mut self, factor: f32) {
        self.zoom = (self.zoom * factor).clamp(self.min_zoom, self.max_zoom);
    }

    /// Multiplies zoom by `factor` keeping the content point under `at` where it is: `at` is
    /// from the top left of a viewport of `size` whose content is scaled about its centre.
    pub fn zoom_at(&mut self, factor: f32, at: Point, size: Size) {
        let old = self.zoom;
        self.zoom_by(factor);
        let k = self.zoom / old;
        if !k.is_finite() {
            return;
        }
        let (ax, ay) = (at.x - size.w * 0.5, at.y - size.h * 0.5);
        self.pan_x = ax - k * (ax - self.pan_x);
        self.pan_y = ay - k * (ay - self.pan_y);
    }

    /// Resets pan to `(0, 0)` and zoom to `1.0`.
    pub fn reset(&mut self) {
        self.pan_x = 0.0;
        self.pan_y = 0.0;
        self.zoom = 1.0;
    }

    /// Applies a pointer drag event for panning.
    pub fn handle_drag(&mut self, ev: DragEvent) {
        match ev.phase {
            DragPhase::Start => {
                self.drag_origin = Some((self.pan_x, self.pan_y, ev.at.x, ev.at.y));
            }
            DragPhase::Move => {
                if let Some((ox, oy, sx, sy)) = self.drag_origin {
                    self.pan_x = ox + (ev.at.x - sx);
                    self.pan_y = oy + (ev.at.y - sy);
                }
            }
            DragPhase::End => {
                self.drag_origin = None;
            }
        }
    }

    /// Applies a wheel scroll event: Cmd/Ctrl zooms about the pointer, plain scroll moves the
    /// content as a page would.
    pub fn handle_wheel(&mut self, ev: &WheelEvent) {
        if ev.mods.cmd || ev.mods.ctrl {
            self.zoom_at(ev.zoom_factor(), ev.at, ev.size);
        } else {
            self.pan_x += ev.dx;
            self.pan_y += ev.dy;
        }
    }

    /// Follows a pinch: it zooms about the point between the fingers.
    pub fn handle_gesture(&mut self, ev: &GestureStep) {
        if let Some(factor) = ev.pinch() {
            self.zoom_at(factor, ev.at, ev.size);
        }
    }
}

/// Interactive zoomable and pannable 2D viewport with floating zoom HUD controls.
pub struct ZoomPan<S> {
    key: Key,
    label: String,
    model: ZoomPanModel,
    get: fn(&mut S) -> &mut ZoomPanModel,
    height: f32,
    controls: bool,
    content: El<S>,
}

impl<S: 'static> ZoomPan<S> {
    /// Creates a zoom-pan viewport wrapping `content`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        model: &ZoomPanModel,
        get: fn(&mut S) -> &mut ZoomPanModel,
        content: El<S>,
    ) -> ZoomPan<S> {
        ZoomPan {
            key: key.into(),
            label: label.into(),
            model: *model,
            get,
            height: 240.0,
            controls: true,
            content,
        }
    }

    /// Sets the viewport height in logical px (minimum `100.0`).
    pub fn height(mut self, px: f32) -> Self {
        self.height = px.max(100.0);
        self
    }

    /// Shows or hides the compact bottom-right zoom HUD pill (shown by default).
    pub fn controls(mut self, on: bool) -> Self {
        self.controls = on;
        self
    }

    /// Builds the zoom-pan viewport element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let get = self.get;
        let pct = (self.model.zoom * 100.0).round() as i32;

        let stage = el()
            .w_full()
            .h_full()
            .center()
            .translate(self.model.pan_x, self.model.pan_y)
            .scale(self.model.zoom)
            .child(self.content);

        let mut viewport = card_frame(
            t,
            CardStyle::Sunken,
            el().key(self.key.clone())
                .role(Role::Group)
                .label(self.label)
                .value_text(format!("{pct}%"))
                .w_full()
                .h(self.height)
                .clip()
                .focusable()
                .focus_ring(t.colors.focus_ring)
                .cursor(Cursor::Grab)
                .on_drag_with(move |s, _, ev: DragEvent| get(s).handle_drag(ev))
                .on_wheel_with(move |s, _, ev: WheelEvent| {
                    get(s).handle_wheel(&ev);
                })
                .on_gesture_with(move |s, _, ev| get(s).handle_gesture(ev))
                .on_key_with(move |s, _, ev: &KeyEvent| {
                    if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt {
                        return false;
                    }
                    const PAN_STEP: f32 = 24.0;
                    let m = get(s);
                    match ev.key.as_str() {
                        "ArrowLeft" => m.pan_x += PAN_STEP,
                        "ArrowRight" => m.pan_x -= PAN_STEP,
                        "ArrowUp" => m.pan_y += PAN_STEP,
                        "ArrowDown" => m.pan_y -= PAN_STEP,
                        "+" | "=" => m.zoom_by(1.25),
                        "-" => m.zoom_by(0.8),
                        "0" => m.reset(),
                        _ => return false,
                    }
                    true
                })
                .child(stage),
        );

        if self.controls {
            let key = self.key.as_str().to_string();
            let hud_btn =
                |suffix: &str, words: String, lbl: &str, action: fn(&mut ZoomPanModel)| {
                    Button::new(format!("{key}:{suffix}"), words)
                        .variant(ButtonVariant::Ghost)
                        .size(ButtonSize::XSmall)
                        .on_press(move |s, _| action(get(s)))
                        .build(cx)
                        .label(lbl.to_string())
                };

            let hud = row()
                .absolute()
                .end(10.0)
                .bottom(10.0)
                .pad(3.0)
                .gap(2.0)
                .align(Align::Center)
                .fill(c.raised)
                .border(1.0, c.line)
                .radius(t.radii.small)
                .child(
                    IconButton::new(format!("{key}:out"), "Zoom out", Builtin::Minus)
                        .size(ButtonSize::XSmall)
                        .on_press(move |s, _| get(s).zoom_by(0.8))
                        .build(cx),
                )
                .child(hud_btn(
                    "reset",
                    format!("{pct}%"),
                    "Reset zoom",
                    ZoomPanModel::reset,
                ))
                .child(
                    IconButton::new(format!("{key}:in"), "Zoom in", Builtin::Plus)
                        .size(ButtonSize::XSmall)
                        .on_press(move |s, _| get(s).zoom_by(1.25))
                        .build(cx),
                );
            viewport = viewport.child(hud);
        }
        viewport
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_pan_clamps_zoom_and_resets() {
        let mut m = ZoomPanModel::new();
        m.zoom_by(10.0);
        assert_eq!(m.zoom, 4.0);
        m.zoom_by(0.01);
        assert_eq!(m.zoom, 0.25);
        m.pan_x = 42.0;
        m.reset();
        assert_eq!((m.pan_x, m.pan_y, m.zoom), (0.0, 0.0, 1.0));
    }

    #[test]
    fn wheel_zoom_keeps_the_point_under_the_pointer() {
        let size = Size::new(400.0, 300.0);
        let mut m = ZoomPanModel::new();
        m.pan_x = 30.0;
        m.pan_y = -10.0;
        let at = Point::new(320.0, 60.0);
        // The content point under `at`: screen = centre + pan + zoom * (p - centre).
        let content = |m: &ZoomPanModel| {
            (
                200.0 + (at.x - 200.0 - m.pan_x) / m.zoom,
                150.0 + (at.y - 150.0 - m.pan_y) / m.zoom,
            )
        };
        let before = content(&m);
        m.zoom_at(1.25, at, size);
        let after = content(&m);
        assert!((m.zoom - 1.25).abs() < 1e-6);
        assert!((before.0 - after.0).abs() < 1e-3 && (before.1 - after.1).abs() < 1e-3);
        // Clamped at the most: nothing moves.
        m.zoom = m.max_zoom;
        let (px, py) = (m.pan_x, m.pan_y);
        m.zoom_at(2.0, at, size);
        assert_eq!((m.pan_x, m.pan_y), (px, py));
    }
}
