//! Interactive 2D [`ZoomPan`] viewport (also exported as [`Canvas`]) with wheel-zoom, drag-pan,
//! and compact floating zoom controls.

use weft::{
    Align, Builtin, Cursor, Cx, DragEvent, DragPhase, El, Key, KeyEvent, Role, WheelEvent, el,
    icon, row, text,
};

use crate::look::{hover, pressable, quick};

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

    /// Applies a wheel scroll event (Cmd/Ctrl zooms; plain scroll pans).
    pub fn handle_wheel(&mut self, ev: &WheelEvent) {
        if ev.mods.cmd || ev.mods.ctrl {
            let factor = (1.0 - ev.dy * 0.002).clamp(0.8, 1.25);
            self.zoom_by(factor);
        } else {
            self.pan_x -= ev.dx;
            self.pan_y -= ev.dy;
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

/// Type alias matching Rune's `Canvas` naming for [`ZoomPan`].
pub type Canvas<S> = ZoomPan<S>;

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

        let mut viewport = el()
            .key(self.key.clone())
            .role(Role::Group)
            .label(self.label)
            .value_text(format!("{pct}%"))
            .w_full()
            .h(self.height)
            .fill(c.sunken)
            .border(1.0, c.line)
            .radius(t.radii.medium)
            .clip()
            .focusable()
            .focus_ring(t.colors.focus_ring)
            .cursor(Cursor::Grab)
            .on_drag_with(move |s, _, ev: DragEvent| get(s).handle_drag(ev))
            .on_wheel_with(move |s, _, ev: WheelEvent| {
                get(s).handle_wheel(&ev);
            })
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
            .child(stage);

        if self.controls {
            let hud_btn = |suffix: &str, lbl: &str, child: El<S>, action: fn(&mut ZoomPanModel)| {
                pressable(
                    t,
                    el().key(format!("{}:{suffix}", self.key))
                        .role(Role::Button)
                        .label(lbl.to_string())
                        .h(24.0)
                        .min_w(24.0)
                        .pad_xy(6.0, 0.0)
                        .radius(t.radii.small)
                        .hover_fill(hover(t))
                        .animate(quick(t))
                        .center()
                        .child(child)
                        .on_press_with(move |s, _| action(get(s))),
                    false,
                )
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
                .child(hud_btn(
                    "out",
                    "Zoom out",
                    text("−").font_size(t.text.sm.size).color(c.text_strong),
                    |m| m.zoom_by(0.8),
                ))
                .child(hud_btn(
                    "reset",
                    "Reset zoom",
                    text(format!("{pct}%"))
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.medium)
                        .color(c.text_strong),
                    ZoomPanModel::reset,
                ))
                .child(hud_btn(
                    "in",
                    "Zoom in",
                    icon(Builtin::Plus).size(12.0).color(c.text_strong).el(),
                    |m| m.zoom_by(1.25),
                ));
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
}
