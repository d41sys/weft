//! [`DotGlobe`]: the world as a ball of dots that is turned by hand and turns itself to a place.

use std::rc::Rc;

use weft::{Act, Cursor, Cx, DragEvent, DragPhase, El, Key, KeyEvent, Rect, Role, el, path};

use super::globe_shader;
use super::land::{COLS, ROWS, map};
use crate::choice::Tone;
use crate::geo_map::{GeoPin, GeoPoint};
use crate::look::{Handler, Press, Pressing, pressable, quick, tone_color};

const FRAME: f32 = 1.0 / 60.0;
/// Degrees a second it turns by itself.
const SPIN: f32 = 6.0;
/// The highest latitude it can be tilted to.
const TILT: f32 = 75.0;
/// The part of the way to where it turns that is left after a second.
const LEFT: f32 = 0.004;
/// A drag held still this long (s) before it is let go does not roll on.
const PAUSE: f32 = 0.05;
/// How long (s) at its speed a drag that is let go rolls on for, and the slowest that does
/// (degrees a second).
const ROLL: f32 = 0.1;
const SLOWEST: f32 = 30.0;

/// Which place faces the viewer, and where the globe is turning to. Keep one in the state for
/// each [`DotGlobe`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlobeModel {
    lat: f32,
    lon: f32,
    /// Where it is on its way to, the longitude counted on past 180 so that it is the short way.
    to: Option<(f32, f32)>,
    /// Where it was when a drag took hold of it.
    held: Option<(f32, f32)>,
    /// How far the drag went since the clock last ran, how long ago it last went anywhere (s),
    /// and how fast it went then (degrees a second, smoothed).
    went: (f32, f32),
    since: f32,
    pace: (f32, f32),
    hovered: bool,
}

impl GlobeModel {
    /// A globe with `place` in front.
    pub fn new(place: GeoPoint) -> GlobeModel {
        let place = GeoPoint::new(place.lat, place.lon);
        GlobeModel {
            lat: place.lat.clamp(-TILT, TILT),
            lon: place.lon,
            to: None,
            held: None,
            went: (0.0, 0.0),
            since: 0.0,
            pace: (0.0, 0.0),
            hovered: false,
        }
    }

    /// The place in front.
    pub fn facing(&self) -> GeoPoint {
        GeoPoint::new(self.lat, wrapped(self.lon))
    }

    /// Whether it is on its way to a place.
    pub fn is_turning(&self) -> bool {
        self.to.is_some()
    }

    /// Turns `place` to the front, the short way round.
    pub fn turn_to(&mut self, place: GeoPoint) {
        // Its fields are open: a turn to what is no number would never end.
        let place = GeoPoint::new(place.lat, place.lon);
        self.held = None;
        self.to = Some((
            place.lat.clamp(-TILT, TILT),
            self.lon + wrapped(place.lon - self.lon),
        ));
    }

    fn turn_by(&mut self, lat: f32, lon: f32) {
        let (from_lat, from_lon) = self.to.unwrap_or((self.lat, self.lon));
        self.held = None;
        self.to = Some(((from_lat + lat).clamp(-TILT, TILT), from_lon + lon));
    }

    /// Whether a drag is held whose speed is still being measured.
    fn is_measuring(&self) -> bool {
        self.held.is_some() && (self.went != (0.0, 0.0) || self.pace != (0.0, 0.0))
    }

    /// A drag that is `lat` and `lon` from where it began. `still` lets go without a roll.
    fn drag(&mut self, phase: DragPhase, lat: f32, lon: f32, still: bool) {
        if phase == DragPhase::Start {
            self.held = Some((self.lat, self.lon));
            (self.went, self.since, self.pace) = ((0.0, 0.0), 0.0, (0.0, 0.0));
            self.to = None;
        }
        let Some((from_lat, from_lon)) = self.held else {
            return;
        };
        let now = ((from_lat + lat).clamp(-TILT, TILT), from_lon + lon);
        self.went.0 += now.0 - self.lat;
        self.went.1 += now.1 - self.lon;
        (self.lat, self.lon) = now;
        if phase == DragPhase::End {
            self.held = None;
            // It rolls on a little, as far as it was quick when it was let go.
            let roll = |v: f32| (v * ROLL).clamp(-40.0, 40.0);
            if !still && self.pace.0.hypot(self.pace.1) > SLOWEST {
                self.turn_by(roll(self.pace.0), roll(self.pace.1));
            }
        }
    }

    /// The speed of the drag that is held, `seconds` later.
    fn measure(&mut self, seconds: f32) {
        if seconds <= 0.0 {
            return;
        }
        self.since += seconds;
        if self.went != (0.0, 0.0) {
            // Over the time since it last went anywhere, whatever the rate the pointer reports at.
            let mix = |went: f32, pace: f32| 0.6 * went / self.since + 0.4 * pace;
            self.pace = (mix(self.went.0, self.pace.0), mix(self.went.1, self.pace.1));
            (self.went, self.since) = ((0.0, 0.0), 0.0);
        } else if self.since >= PAUSE {
            self.pace = (0.0, 0.0);
        }
    }

    /// `seconds` later. `still` puts it where it is going at once.
    fn step(&mut self, seconds: f32, spin: bool, still: bool) {
        if self.held.is_some() {
            self.measure(seconds);
            return;
        }
        match self.to {
            Some((lat, lon)) => {
                let part = if still {
                    1.0
                } else {
                    1.0 - LEFT.powf(seconds.clamp(0.0, 0.1))
                };
                self.lat += (lat - self.lat) * part;
                self.lon += (lon - self.lon) * part;
                if (lat - self.lat).abs() + (lon - self.lon).abs() < 0.05 {
                    (self.lat, self.lon) = (lat, wrapped(lon));
                    self.to = None;
                }
            }
            None if spin => self.lon = wrapped(self.lon + SPIN * seconds.clamp(0.0, 0.1)),
            None => {}
        }
    }

    /// Where `place` is on a ball of radius 1: right, down, and towards the viewer.
    fn seen(&self, place: GeoPoint) -> (f32, f32, f32) {
        let (sin_lat, cos_lat) = place.lat.to_radians().sin_cos();
        let (sin_lon, cos_lon) = (place.lon - self.lon).to_radians().sin_cos();
        let (sin_tilt, cos_tilt) = self.lat.to_radians().sin_cos();
        let (y, z) = (sin_lat, cos_lat * cos_lon);
        (
            cos_lat * sin_lon,
            z * sin_tilt - y * cos_tilt,
            y * sin_tilt + z * cos_tilt,
        )
    }
}

impl Default for GlobeModel {
    fn default() -> GlobeModel {
        GlobeModel::new(GeoPoint::new(15.0, 0.0))
    }
}

/// `degrees` between -180 and 180.
fn wrapped(degrees: f32) -> f32 {
    (degrees + 180.0).rem_euclid(360.0) - 180.0
}

/// The world as a ball of dots, the land strong and the sea faint. A drag or the arrow keys turn
/// it; choosing a pin turns to it and lights the land round it. At rest it draws no frames.
pub struct DotGlobe<S> {
    key: Key,
    label: String,
    model: GlobeModel,
    get: fn(&mut S) -> &mut GlobeModel,
    pins: Vec<GeoPin>,
    selected: Option<String>,
    on_select: Option<Handler<S, String>>,
    size: f32,
    tone: Tone,
    spin: bool,
}

impl<S: 'static> DotGlobe<S> {
    /// A globe named `label`, turned by the [`GlobeModel`] that `get` finds in the state and
    /// `model` is now.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        model: &GlobeModel,
        get: fn(&mut S) -> &mut GlobeModel,
    ) -> DotGlobe<S> {
        DotGlobe {
            key: key.into(),
            label: label.into(),
            model: *model,
            get,
            pins: Vec::new(),
            selected: None,
            on_select: None,
            size: 280.0,
            tone: Tone::Accent,
            spin: false,
        }
    }

    /// The places marked on it.
    pub fn pins(mut self, pins: impl IntoIterator<Item = GeoPin>) -> Self {
        self.pins.extend(pins);
        self
    }

    /// The pin that is chosen.
    pub fn selected(mut self, id: Option<impl Into<String>>) -> Self {
        self.selected = id.map(Into::into);
        self
    }

    /// Runs with the `id` of a pin that is pressed or reached with the arrow keys; the globe
    /// turns to it by itself.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// How wide the ball is, px (280 unless set).
    pub fn size(mut self, px: f32) -> Self {
        if px.is_finite() {
            // The map its dots are read from is laid out in the same box.
            self.size = px.clamp(COLS as f32, 800.0);
        }
        self
    }

    /// The tone of the light round the chosen pin.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Turns slowly by itself while nothing holds it, the pointer is not over it and no pin is
    /// chosen. The view runs at every frame while it does. Still under reduced motion.
    pub fn spin(mut self, on: bool) -> Self {
        self.spin = on;
        self
    }

    /// Builds the globe.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let dark = t.scheme.is_dark();
        let (size, model, get) = (self.size, self.model, self.get);
        let radius = size * 0.5;
        let key = self.key.as_str().to_owned();
        let land = c.text_strong.with_alpha(if dark { 0.4 } else { 0.36 });
        let sea = c.text_strong.with_alpha(if dark { 0.14 } else { 0.13 });
        let light = tone_color(t, self.tone);
        let chosen = self
            .selected
            .as_deref()
            .and_then(|id| self.pins.iter().find(|p| p.id == id));
        let lit = chosen.map_or([0.0; 3], |p| {
            [p.coord.lon.to_radians(), p.coord.lat.to_radians(), 0.26]
        });

        let (cols, rows) = (COLS as f32, ROWS as f32);
        let ball = el()
            .size(size, size)
            .absolute()
            .left(0.0)
            .top(0.0)
            .a11y_hidden(true)
            .child(
                path(map())
                    .view_box(Rect::new(0.0, 0.0, cols, rows))
                    .path_fill(c.text_strong.with_alpha(1.0))
                    .absolute()
                    .left(0.0)
                    .top(0.0)
                    .size(cols, rows),
            )
            .effect(globe_shader())
            .shader_values(
                [
                    model.lon.to_radians(),
                    model.lat.to_radians(),
                    // Dots about as far apart on a small ball as on a large one.
                    (480.0 / radius).clamp(1.8, 5.0),
                    land.r,
                    land.g,
                    land.b,
                    land.a,
                    sea.r,
                    sea.g,
                    sea.b,
                    sea.a,
                    light.r,
                    light.g,
                    light.b,
                    light.a,
                ]
                .into_iter()
                .chain(lit),
            );

        let ids: Rc<[(String, GeoPoint)]> =
            self.pins.iter().map(|p| (p.id.clone(), p.coord)).collect();
        let pins = self.pins.iter().enumerate().map(|(i, pin)| {
            const HIT: f32 = 24.0;
            let (x, y, near) = model.seen(pin.coord);
            let on = self.selected.as_deref() == Some(pin.id.as_str());
            let color = tone_color(t, pin.tone);
            let words = match &pin.metric {
                Some(m) => format!("{}, {m}", pin.label),
                None => pin.label.clone(),
            };
            let dot = if on { 14.0 } else { 10.0 };
            // One on the far side stays in the order of the keys, and comes round when it is
            // reached; the pointer finds nothing there.
            let seen = near > 0.08;
            let (tell, coord, id) = (self.on_select.clone(), pin.coord, pin.id.clone());
            let (key_tell, key_ids, key_name) =
                (self.on_select.clone(), Rc::clone(&ids), key.clone());
            let marker = el()
                .key(format!("{key}:pin-{}", pin.id))
                .role(Role::Button)
                .label(words)
                .selected(on)
                .press(t, Press::Compact)
                .absolute()
                .left(radius + x * radius - HIT * 0.5)
                .top(radius + y * radius - HIT * 0.5)
                .size(HIT, HIT)
                .radius(HIT * 0.5)
                .center()
                .hover_fill(color.with_alpha(0.2))
                .pressed_fill(color.with_alpha(0.3))
                .child(
                    el().size(dot, dot)
                        .radius(dot * 0.5)
                        .fill(color)
                        .border(2.0, c.raised)
                        .animate(quick(t)),
                )
                .on_press_with(move |s, a| {
                    get(s).turn_to(coord);
                    if let Some(tell) = &tell {
                        tell(s, a, id.clone());
                    }
                })
                .on_focus_change(move |s, within| {
                    if within && !seen {
                        get(s).turn_to(coord);
                    }
                })
                .on_key_with(move |s, a, ev: &KeyEvent| {
                    let n = key_ids.len();
                    let next = match ev.key.as_str() {
                        "ArrowRight" | "ArrowDown" => (i + 1) % n,
                        "ArrowLeft" | "ArrowUp" => (i + n - 1) % n,
                        "Home" => 0,
                        "End" => n - 1,
                        _ => return false,
                    };
                    let (id, coord) = &key_ids[next];
                    a.focus(format!("{key_name}:pin-{id}"));
                    get(s).turn_to(*coord);
                    if let Some(tell) = &key_tell {
                        tell(s, a, id.clone());
                    }
                    true
                });
            pressable(t, marker, false)
                .opacity(if seen { (near * 4.0).min(1.0) } else { 0.0 })
                .scale(if seen { 1.0 } else { 0.0 })
        });

        let still = cx.reduced_motion();
        let mut globe = el()
            .key(self.key)
            .role(Role::Group)
            .label(self.label)
            .size(size, size)
            .shrink(0.0)
            .radius(radius)
            .focusable()
            .focus_ring(c.focus_ring)
            .cursor(if model.held.is_some() {
                Cursor::Grabbing
            } else {
                Cursor::Grab
            })
            .on_drag_with(move |s, _, ev: DragEvent| {
                let degrees = (1.0 / radius).to_degrees();
                get(s).drag(ev.phase, ev.dy * degrees, -ev.dx * degrees, still);
            })
            .on_key(move |s, ev: &KeyEvent| {
                let (lat, lon) = match ev.key.as_str() {
                    "ArrowRight" => (0.0, 20.0),
                    "ArrowLeft" => (0.0, -20.0),
                    "ArrowUp" => (15.0, 0.0),
                    "ArrowDown" => (-15.0, 0.0),
                    _ => return false,
                };
                get(s).turn_by(lat, lon);
                true
            })
            .child(ball)
            .children(pins);
        if self.spin {
            globe = globe.on_hover(move |s, over| get(s).hovered = over);
        }
        let spin =
            self.spin && !still && !model.hovered && model.held.is_none() && chosen.is_none();
        if spin || model.is_turning() || model.is_measuring() {
            globe = globe.on_visible_interval_with(FRAME, move |s, a| {
                get(s).step(a.elapsed(), spin, still);
            });
        }
        globe
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_turns_the_short_way_and_stops_there() {
        let mut m = GlobeModel::new(GeoPoint::new(0.0, 170.0));
        m.turn_to(GeoPoint::new(10.0, -170.0));
        m.step(FRAME, false, false);
        assert!(
            m.lon > 170.0,
            "over the date line, not back round: {}",
            m.lon
        );
        for _ in 0..240 {
            m.step(FRAME, false, false);
        }
        assert!(!m.is_turning());
        assert_eq!(m.facing(), GeoPoint::new(10.0, -170.0));
    }

    #[test]
    fn the_place_in_front_is_in_the_middle_and_the_other_side_is_away() {
        let m = GlobeModel::new(GeoPoint::new(40.0, -74.0));
        let (x, y, z) = m.seen(GeoPoint::new(40.0, -74.0));
        assert!(x.abs() < 1e-4 && y.abs() < 1e-4 && z > 0.999);
        assert!(m.seen(GeoPoint::new(-40.0, 106.0)).2 < -0.999);
        assert!(m.seen(GeoPoint::new(40.0, -60.0)).0 > 0.0, "east is right");
        assert!(m.seen(GeoPoint::new(60.0, -74.0)).1 < 0.0, "north is up");
    }

    #[test]
    fn a_drag_follows_the_hand_and_rolls_on() {
        let mut m = GlobeModel::new(GeoPoint::new(0.0, 0.0));
        pull(&mut m);
        assert_eq!(m.facing().lon, -10.0);
        m.drag(DragPhase::End, 0.0, -10.0, false);
        assert!(m.to.is_some_and(|(_, lon)| lon < -10.0));
    }

    /// Ten degrees in five frames.
    fn pull(m: &mut GlobeModel) {
        m.drag(DragPhase::Start, 0.0, 0.0, false);
        for i in 1..=5 {
            m.drag(DragPhase::Move, 0.0, -2.0 * i as f32, false);
            m.step(FRAME, false, false);
        }
    }

    #[test]
    fn a_drag_held_still_or_under_reduced_motion_stops_where_it_is_let_go() {
        let mut m = GlobeModel::new(GeoPoint::new(0.0, 0.0));
        pull(&mut m);
        for _ in 0..6 {
            m.step(FRAME, false, false);
        }
        assert!(!m.is_measuring(), "the clock has nothing more to measure");
        m.drag(DragPhase::End, 0.0, -10.0, false);
        assert_eq!((m.is_turning(), m.facing().lon), (false, -10.0));

        let mut m = GlobeModel::new(GeoPoint::new(0.0, 0.0));
        pull(&mut m);
        m.drag(DragPhase::End, 0.0, -10.0, true);
        assert_eq!((m.is_turning(), m.facing().lon), (false, -10.0));
    }

    #[test]
    fn a_turn_to_what_is_no_number_ends() {
        let nowhere = GeoPoint {
            lat: f32::NAN,
            lon: f32::INFINITY,
        };
        let mut m = GlobeModel::new(nowhere);
        m.turn_to(nowhere);
        m.step(FRAME, false, true);
        assert_eq!(
            (m.is_turning(), m.facing()),
            (false, GeoPoint::new(0.0, 0.0))
        );
    }
}
