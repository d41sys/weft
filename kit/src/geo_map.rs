//! Pure 2D `weft::Path` dotted world map [`GeoMap`] with geographic pins, curved vector arcs,
//! equirectangular projection, and interactive keyboard/pointer pin selection.
//!
//! Zero external dependencies, zero WebGL, strictly `0 Hz` idle, and `reduced_motion` compliant.

use std::f32::consts::TAU;
use std::rc::Rc;

use weft::{
    Act, Align, Cap, Color, Cx, El, Family, Justify, Key, KeyEvent, Path, Point, Rect, Role, col,
    el, path, row, text, wrap_row,
};

use crate::choice::Tone;
use crate::look::{
    Handler, PRESS_SCALE, PRESS_SCALE_COMPACT, held, hover, hover_selected, pressable, quick,
    scaled, selected_fill, tone_color, tone_ink,
};

const MAP_COLS: usize = 72;
const MAP_ROWS: usize = 27;
const LAT_MAX: f32 = 75.0;
const LAT_MIN: f32 = -60.0;

/// Compact 72×27 equirectangular dotted world landmass mask (`5°` grid, `+75°N` to `-60°S`).
const WORLD_MASK: [&str; MAP_ROWS] = [
    "..............######.....########.......................................",
    "......#####..#########..#########...........#####..#################....",
    "...###################...#######..........###########################...",
    "...####################...#####.........##############################..",
    ".....###################....##.........###############################..",
    "........################..............############################......",
    ".........##############..............###########################..#.....",
    "..........#############..............#########################...#......",
    "...........###########...............########################...##......",
    "...........##########...............#########################..#........",
    "............########................######..##################..........",
    ".............######.................#######..####.##############........",
    "..............####.................#########..###..####..######.........",
    "................###..####.........############.....###....####..........",
    "..................########........############......#......####.........",
    "...................########.......###########...............###..#......",
    "...................#########.......#########.................#...###....",
    "....................#########.......########.......................###..",
    ".....................########........######..................######.....",
    ".....................#######.........######.................########....",
    ".....................######..........#####.................#########....",
    ".....................#####............###..................#########....",
    ".....................####...................................######....#.",
    ".....................###.............................................##.",
    ".....................##.................................................",
    "......................#.................................................",
    "........................................................................",
];

/// Geographic latitude/longitude coordinate in decimal degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GeoPoint {
    /// Latitude in degrees (`-90.0..=90.0`, north positive).
    pub lat: f32,
    /// Longitude in degrees (`-180.0..=180.0`, east positive).
    pub lon: f32,
}

impl GeoPoint {
    /// Creates a finite-clamped geographic point (`lat` in `-90..=90`, `lon` in `-180..=180`).
    pub fn new(lat: f32, lon: f32) -> GeoPoint {
        GeoPoint {
            lat: if lat.is_finite() {
                lat.clamp(-90.0, 90.0)
            } else {
                0.0
            },
            lon: if lon.is_finite() {
                lon.clamp(-180.0, 180.0)
            } else {
                0.0
            },
        }
    }

    /// Formats the coordinate concisely (e.g. `"37.8°N, 122.4°W"`).
    pub fn format_dms_short(self) -> String {
        let ns = if self.lat >= 0.0 { 'N' } else { 'S' };
        let ew = if self.lon >= 0.0 { 'E' } else { 'W' };
        format!("{:.1}°{}, {:.1}°{}", self.lat.abs(), ns, self.lon.abs(), ew)
    }
}

/// Interactive location pin displayed on a [`GeoMap`].
#[derive(Clone, Debug, PartialEq)]
pub struct GeoPin {
    /// Stable identifier passed back to `on_select`.
    pub id: String,
    /// City, region, or cluster label.
    pub label: String,
    /// Geographic coordinate.
    pub coord: GeoPoint,
    /// Optional concise metric readout (e.g. `"12 ms"` or `"4.8k req/s"`).
    pub metric: Option<String>,
    /// Semantic pin tone.
    pub tone: Tone,
}

impl GeoPin {
    /// Creates a map pin at `(lat, lon)`.
    pub fn new(id: impl Into<String>, label: impl Into<String>, lat: f32, lon: f32) -> GeoPin {
        GeoPin {
            id: id.into(),
            label: label.into(),
            coord: GeoPoint::new(lat, lon),
            metric: None,
            tone: Tone::Accent,
        }
    }

    /// Attaches a concise metric shown in the active detail footer.
    pub fn metric(mut self, metric: impl Into<String>) -> Self {
        self.metric = Some(metric.into());
        self
    }

    /// Sets the semantic tone of this pin.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }
}

/// Curved vector connection arc between two geographic coordinates on a [`GeoMap`].
#[derive(Clone, Debug, PartialEq)]
pub struct GeoArc {
    /// Starting coordinate.
    pub from: GeoPoint,
    /// Ending coordinate.
    pub to: GeoPoint,
    /// Optional route description.
    pub label: Option<String>,
    /// Semantic stroke tone.
    pub tone: Tone,
}

impl GeoArc {
    /// Creates an arc linking `from` to `to`.
    pub fn new(from: GeoPoint, to: GeoPoint) -> GeoArc {
        GeoArc {
            from,
            to,
            label: None,
            tone: Tone::Accent,
        }
    }

    /// Sets an optional route label.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Sets the arc's semantic stroke tone.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }
}

/// Projects a [`GeoPoint`] onto `bounds` using the map's equirectangular projection
/// (`[-180°, +180°]` longitude, `[+75°N, -60°S]` latitude).
pub fn project_equirectangular(coord: GeoPoint, bounds: Rect) -> Point {
    let lon = if coord.lon.is_finite() {
        coord.lon.clamp(-180.0, 180.0)
    } else {
        0.0
    };
    let lat = if coord.lat.is_finite() {
        coord.lat.clamp(LAT_MIN, LAT_MAX)
    } else {
        0.0
    };
    let u = (lon + 180.0) / 360.0;
    let v = (LAT_MAX - lat) / (LAT_MAX - LAT_MIN);
    Point::new(bounds.x + u * bounds.w, bounds.y + v * bounds.h)
}

/// Computes an elevated quadratic Bézier control point curving gracefully between `a` and `b`.
pub fn geo_arc_control(a: Point, b: Point, lift: f32) -> Point {
    let mid_x = (a.x + b.x) * 0.5;
    let mid_y = (a.y + b.y) * 0.5;
    let dist = (b.x - a.x).hypot(b.y - a.y);
    let arch = (dist * lift).clamp(12.0, 84.0);
    Point::new(mid_x, (mid_y - arch).max(4.0))
}

fn append_dot(p: &mut Path, cx: f32, cy: f32, r: f32) {
    const SIDES: usize = 8;
    for i in 0..SIDES {
        let ang = (i as f32 / SIDES as f32) * TAU;
        let pt = Point::new(cx + r * ang.cos(), cy + r * ang.sin());
        if i == 0 {
            p.move_to(pt);
        } else {
            p.line_to(pt);
        }
    }
    p.close();
}

/// Pure 2D `weft::Path` dotted world map displaying location pins, curved routes, optional
/// lat/lon graticule hairlines, and an interactive pin detail bar.
pub struct GeoMap<S> {
    key: Key,
    label: String,
    width: f32,
    height: f32,
    pins: Vec<GeoPin>,
    arcs: Vec<GeoArc>,
    graticule: bool,
    selected: Option<String>,
    on_select: Option<Handler<S, String>>,
}

impl<S: 'static> GeoMap<S> {
    /// Creates a world map with accessible `label`.
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> GeoMap<S> {
        GeoMap {
            key: key.into(),
            label: label.into(),
            width: 560.0,
            height: 260.0,
            pins: Vec::new(),
            arcs: Vec::new(),
            graticule: true,
            selected: None,
            on_select: None,
        }
    }

    /// Sets the map canvas size in logical px (default `560.0 × 260.0`).
    pub fn size(mut self, width: f32, height: f32) -> Self {
        if width.is_finite() {
            self.width = width.clamp(280.0, 1200.0);
        }
        if height.is_finite() {
            self.height = height.clamp(140.0, 600.0);
        }
        self
    }

    /// Adds one location pin.
    pub fn pin(mut self, pin: GeoPin) -> Self {
        self.pins.push(pin);
        self
    }

    /// Adds multiple location pins.
    pub fn pins(mut self, pins: impl IntoIterator<Item = GeoPin>) -> Self {
        self.pins.extend(pins);
        self
    }

    /// Adds one curved connection arc.
    pub fn arc(mut self, arc: GeoArc) -> Self {
        self.arcs.push(arc);
        self
    }

    /// Adds multiple curved connection arcs.
    pub fn arcs(mut self, arcs: impl IntoIterator<Item = GeoArc>) -> Self {
        self.arcs.extend(arcs);
        self
    }

    /// Shows or hides subtle latitude/longitude graticule hairlines (default `true`).
    pub fn graticule(mut self, on: bool) -> Self {
        self.graticule = on;
        self
    }

    /// Highlights the pin matching `id`.
    pub fn selected(mut self, id: Option<impl Into<String>>) -> Self {
        self.selected = id.map(Into::into);
        self
    }

    /// Called with the pin's `id` when clicked or navigated via keyboard.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Builds the world map element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let dark = t.scheme.is_dark();
        let k = self.key.as_str().to_owned();
        let reduced = cx.reduced_motion();

        let w = self.width;
        let h = self.height;
        let pad = 12.0f32;
        let map_bounds = Rect::new(
            pad,
            pad,
            (w - pad * 2.0).max(40.0),
            (h - pad * 2.0).max(40.0),
        );

        // 1. Batched dotted landmass Path (single GPU vector pass).
        let cell_w = map_bounds.w / (MAP_COLS as f32);
        let cell_h = map_bounds.h / (MAP_ROWS as f32);
        let dot_r = (cell_w.min(cell_h) * 0.27).clamp(1.2, 2.4);
        let mut land_dots = Path::new();
        for (r_idx, row_str) in WORLD_MASK.iter().enumerate() {
            let cy = map_bounds.y + (r_idx as f32 + 0.5) * cell_h;
            for (c_idx, ch) in row_str.bytes().enumerate() {
                if ch == b'#' && c_idx < MAP_COLS {
                    let cx_pt = map_bounds.x + (c_idx as f32 + 0.5) * cell_w;
                    append_dot(&mut land_dots, cx_pt, cy, dot_r);
                }
            }
        }
        let dot_col = if dark {
            c.text_faint.with_alpha(0.55)
        } else {
            c.text_muted.with_alpha(0.36)
        };

        let mut canvas = el()
            .w(w)
            .h(h)
            .shrink(0.0)
            .radius(t.radii.medium)
            .fill(c.sunken)
            .border(1.0, c.line)
            .clip();

        // 2. Subtle graticule hairlines (equator, tropics, prime meridian).
        if self.graticule {
            let mut grat = Path::new();
            for lat in [-30.0f32, 0.0, 30.0, 60.0] {
                let p0 = project_equirectangular(GeoPoint::new(lat, -180.0), map_bounds);
                let p1 = project_equirectangular(GeoPoint::new(lat, 180.0), map_bounds);
                grat.move_to(p0);
                grat.line_to(p1);
            }
            for lon in [-120.0f32, -60.0, 0.0, 60.0, 120.0] {
                let p0 = project_equirectangular(GeoPoint::new(LAT_MAX, lon), map_bounds);
                let p1 = project_equirectangular(GeoPoint::new(LAT_MIN, lon), map_bounds);
                grat.move_to(p0);
                grat.line_to(p1);
            }
            canvas = canvas.child(
                path(grat)
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .w(w)
                    .h(h)
                    .view_box(Rect::new(0.0, 0.0, w, h))
                    .path_stroke(c.line.with_alpha(0.55), 1.0),
            );
        }

        canvas = canvas.child(
            path(land_dots)
                .absolute()
                .left(0.0)
                .top(0.0)
                .w(w)
                .h(h)
                .view_box(Rect::new(0.0, 0.0, w, h))
                .path_fill(dot_col),
        );

        // 3. Curved GeoArc vector routes.
        for arc in &self.arcs {
            let a = project_equirectangular(arc.from, map_bounds);
            let b = project_equirectangular(arc.to, map_bounds);
            let ctrl = geo_arc_control(a, b, 0.24);
            let mut curve = Path::new();
            curve.move_to(a);
            curve.quad_to(ctrl, b);
            let stroke_col = tone_color(t, arc.tone);
            canvas = canvas.child(
                path(curve)
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .w(w)
                    .h(h)
                    .view_box(Rect::new(0.0, 0.0, w, h))
                    .path_stroke(stroke_col.with_alpha(if dark { 0.85 } else { 0.78 }), 1.6)
                    .stroke_cap(Cap::Round)
                    .stroke_dash([4.0, 3.0]),
            );
        }

        // 4. Interactive GeoPin markers.
        let pin_ids: Vec<String> = self.pins.iter().map(|p| p.id.clone()).collect();
        for (idx, pin) in self.pins.iter().enumerate() {
            let pt = project_equirectangular(pin.coord, map_bounds);
            let is_sel = self.selected.as_deref() == Some(pin.id.as_str());
            let pin_col = tone_color(t, pin.tone);
            let hit = 20.0f32;
            let dot_d = if is_sel { 10.0 } else { 8.0 };

            if is_sel {
                let halo_d = 18.0f32;
                canvas = canvas.child(
                    el().absolute()
                        .left((pt.x - halo_d * 0.5).round())
                        .top((pt.y - halo_d * 0.5).round())
                        .size(halo_d, halo_d)
                        .radius(halo_d * 0.5)
                        .fill(pin_col.with_alpha(0.22))
                        .border(1.0, pin_col.with_alpha(0.65)),
                );
            }

            let a11y_lbl = match &pin.metric {
                Some(m) => format!("{}, {} ({})", pin.label, m, pin.coord.format_dms_short()),
                None => format!("{} ({})", pin.label, pin.coord.format_dms_short()),
            };

            let mut marker = row()
                .key(format!("{k}:pin-{}", pin.id))
                .role(Role::Button)
                .label(a11y_lbl)
                .selected(is_sel)
                .pressed_scale(PRESS_SCALE_COMPACT)
                .absolute()
                .left((pt.x - hit * 0.5).round())
                .top((pt.y - hit * 0.5).round())
                .size(hit, hit)
                .radius(hit * 0.5)
                .center()
                .hover_fill(pin_col.with_alpha(0.18))
                .pressed_fill(pin_col.with_alpha(0.28))
                .child(
                    el().size(dot_d, dot_d)
                        .radius(dot_d * 0.5)
                        .fill(pin_col)
                        .border(1.5, c.raised),
                );

            if !reduced {
                marker = marker.animate(quick(t));
            }
            if let Some(ref f) = self.on_select {
                let cb = Rc::clone(f);
                let pid = pin.id.clone();
                marker = marker.on_press_with(move |s, a| cb(s, a, pid.clone()));
            }
            let nav_ids = pin_ids.clone();
            let k_nav = k.clone();
            let on_sel_k = self.on_select.clone();
            marker = marker.on_key_with(move |s, a, ev: &KeyEvent| {
                if nav_ids.is_empty() {
                    return false;
                }
                let next = match ev.key.as_str() {
                    "ArrowRight" | "ArrowDown" => Some((idx + 1) % nav_ids.len()),
                    "ArrowLeft" | "ArrowUp" => Some((idx + nav_ids.len() - 1) % nav_ids.len()),
                    "Home" => Some(0),
                    "End" => Some(nav_ids.len() - 1),
                    _ => None,
                };
                if let Some(ni) = next {
                    let tid = nav_ids[ni].clone();
                    a.focus(Key::from(format!("{k_nav}:pin-{tid}")));
                    if let Some(ref cb) = on_sel_k {
                        cb(s, a, tid);
                    }
                    true
                } else {
                    false
                }
            });

            canvas = canvas.child(pressable(t, marker, false));
        }

        // 4b. Render the selected pin's callout badge LAST (above all pins) so it never gets
        // occluded by neighboring markers, positioned cleanly above the pin (or below near top).
        if let Some(sel_pin) = self
            .selected
            .as_deref()
            .and_then(|id| self.pins.iter().find(|p| p.id == id))
        {
            let pt = project_equirectangular(sel_pin.coord, map_bounds);
            let pin_col = tone_color(t, sel_pin.tone);
            let label_txt = match &sel_pin.metric {
                Some(m) => format!("{} · {}", sel_pin.label, m),
                None => sel_pin.label.clone(),
            };
            let est_w = (label_txt.chars().count() as f32 * 6.4 + 16.0).clamp(72.0, 210.0);
            let tag_x = (pt.x - est_w * 0.5).clamp(6.0, (w - est_w - 6.0).max(6.0));
            let tag_y = if pt.y >= 36.0 {
                pt.y - 32.0
            } else {
                (pt.y + 12.0).min(h - 28.0)
            };
            canvas = canvas.child(
                row()
                    .absolute()
                    .left(tag_x.round())
                    .top(tag_y.round())
                    .h(22.0)
                    .pad_xy(8.0, 0.0)
                    .align(Align::Center)
                    .radius(t.radii.small)
                    .fill(c.raised)
                    .border(1.0, pin_col.with_alpha(0.65))
                    .child(
                        text(label_txt)
                            .family(Family::Mono)
                            .font_size(scaled(t, 10.0))
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong)
                            .wrap(false),
                    ),
            );
        }

        // 5. Interactive pin legend chips below the map.
        let mut chips = wrap_row().w_full().gap(6.0);
        for pin in &self.pins {
            let is_sel = self.selected.as_deref() == Some(pin.id.as_str());
            let pin_col = tone_color(t, pin.tone);
            let mut chip = row()
                .key(format!("{k}:chip-{}", pin.id))
                .role(Role::Button)
                .label(format!("Select {}", pin.label))
                .selected(is_sel)
                .pressed_scale(PRESS_SCALE)
                .h(24.0)
                .pad_xy(8.0, 0.0)
                .gap(5.0)
                .align(Align::Center)
                .radius(t.radii.pill)
                .fill(if is_sel {
                    selected_fill(t)
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(if is_sel { hover_selected(t) } else { hover(t) })
                .pressed_fill(held(t))
                .border(1.0, if is_sel { c.accent } else { c.line })
                .child(el().size(6.0, 6.0).radius(3.0).fill(pin_col).shrink(0.0))
                .child(
                    text(pin.label.clone())
                        .font_size(t.text.xs.size)
                        .weight(if is_sel {
                            t.text.weight.semibold
                        } else {
                            t.text.weight.medium
                        })
                        .color(if is_sel { c.text_strong } else { c.text_body })
                        .wrap(false),
                );
            if let Some(ref metric) = pin.metric {
                chip = chip.child(
                    text(metric.clone())
                        .family(Family::Mono)
                        .font_size((t.text.xs.size - 0.5).max(10.0))
                        .color(tone_ink(t, pin.tone))
                        .wrap(false),
                );
            }
            if !reduced {
                chip = chip.animate(quick(t));
            }
            if let Some(ref f) = self.on_select {
                let cb = Rc::clone(f);
                let pid = pin.id.clone();
                chip = chip.on_press_with(move |s, a| cb(s, a, pid.clone()));
            }
            chips = chips.child(pressable(t, chip, false));
        }

        let summary = self
            .selected
            .as_deref()
            .and_then(|id| self.pins.iter().find(|p| p.id == id))
            .map(|p| match &p.metric {
                Some(m) => format!("{} ({}) · {}", p.label, p.coord.format_dms_short(), m),
                None => format!("{} ({})", p.label, p.coord.format_dms_short()),
            })
            .unwrap_or_else(|| format!("{} regions · {} routes", self.pins.len(), self.arcs.len()));

        col()
            .key(self.key)
            .role(Role::Group)
            .label(self.label)
            .w_full()
            .gap(8.0)
            .child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .justify(Justify::SpaceBetween)
                    .child(
                        text(summary)
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.medium)
                            .color(c.text_muted),
                    )
                    .child(
                        text(format!("{} arcs", self.arcs.len()))
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                    ),
            )
            .child(
                row()
                    .w_full()
                    .justify(Justify::Center)
                    .scroll_x()
                    .child(canvas),
            )
            .child(chips)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn world_mask_dimensions_and_projection_bounds_are_valid() {
        for row_str in WORLD_MASK {
            assert_eq!(row_str.len(), MAP_COLS);
        }
        let bounds = Rect::new(10.0, 20.0, 500.0, 250.0);
        let sf = project_equirectangular(GeoPoint::new(37.77, -122.42), bounds);
        let tokyo = project_equirectangular(GeoPoint::new(35.68, 139.69), bounds);
        assert!(sf.x > bounds.x && sf.x < bounds.x + bounds.w * 0.25);
        assert!(tokyo.x > bounds.x + bounds.w * 0.80 && tokyo.x < bounds.x + bounds.w);
        assert!(sf.y > bounds.y && sf.y < bounds.y + bounds.h);

        let nan_pt = project_equirectangular(GeoPoint::new(f32::NAN, f32::INFINITY), bounds);
        assert!(nan_pt.x.is_finite() && nan_pt.y.is_finite());

        let ctrl = geo_arc_control(sf, tokyo, 0.24);
        assert!(ctrl.y < sf.y && ctrl.y < tokyo.y);
    }
}
