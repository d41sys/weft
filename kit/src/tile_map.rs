//! A slippy map, [`TileMap`]: square Web-Mercator tiles the app supplies, pins that gather into
//! clusters, a popup for the chosen pin, and an attribution slot.
//!
//! The kit fetches nothing. The app hands it a [`Picture`] for each [`TileId`] it has (from its
//! own cache on disk, from the network on a worker it owns, or bundled with it through
//! [`BundledTiles`]) and hears through [`TileMap::on_need`] which tiles the map would show and
//! has not got. While a tile is read, the nearest tile above it that is ready is drawn scaled up
//! in its place, so the map never shows a hole where it has something coarser.
//!
//! The pure parts are public: [`lonlat_to_px`] and [`px_to_lonlat`] (the projection),
//! [`visible_tiles`] (what a view needs) and [`cluster`] (pins near each other on screen).

use std::collections::HashMap;
use std::f64::consts::PI;
use std::rc::Rc;
use std::sync::Arc;

use weft::{
    Act, Builtin, Cursor, Cx, DragEvent, DragPhase, El, GestureStep, ImageFit, Key, KeyEvent,
    Picture, PictureState, Point, Popup, Rect, Role, Size, Transition, WheelEvent, col, el, image,
    row,
};

use crate::button::{ButtonSize, IconButton};
use crate::card::{CardStyle, card_frame};
use crate::geo_map::{GeoPin, GeoPoint};
use crate::look::{Inset, Press, Pressing, pressable, quick, tone_color};
use crate::popover::Popover;
use crate::typography::{Text, TypeSize, TypeWeight};

/// The side of a tile in px, as the usual tile servers draw them.
pub const TILE_SIZE: f32 = 256.0;

/// The most a Web-Mercator map shows of the poles: the latitude at which the world is square.
const MAX_LAT: f64 = 85.051_128_779_806_59;

/// How many tiles a map asks for at most before it forgets what it asked.
const ASKED_CAP: usize = 1024;

/// One square tile of the world: `2^z` tiles across and down at zoom `z`, `x` from the
/// antimeridian eastwards and `y` from the north.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TileId {
    /// Zoom level: `0` is the whole world in one tile.
    pub z: u8,
    /// Column, `0..2^z`.
    pub x: u32,
    /// Row, `0..2^z`.
    pub y: u32,
}

impl TileId {
    /// The tile at `(z, x, y)`.
    pub fn new(z: u8, x: u32, y: u32) -> TileId {
        TileId { z, x, y }
    }

    /// The tile one zoom level out that covers this one, or `None` at zoom 0.
    pub fn parent(self) -> Option<TileId> {
        (self.z > 0).then(|| TileId::new(self.z - 1, self.x / 2, self.y / 2))
    }
}

/// World px of `p` at `zoom`: the world is `TILE_SIZE * 2^zoom` px square, `(0, 0)` at the
/// antimeridian and the northern edge. Latitudes beyond about ±85.05° are held at the edge.
pub fn lonlat_to_px(p: GeoPoint, zoom: f32) -> (f64, f64) {
    let world = world_px(zoom);
    let lat = f64::from(p.lat).clamp(-MAX_LAT, MAX_LAT).to_radians();
    let x = (f64::from(p.lon) + 180.0) / 360.0 * world;
    let y = (1.0 - (lat.tan() + 1.0 / lat.cos()).ln() / PI) / 2.0 * world;
    (x, y)
}

/// The point at world px `(x, y)` at `zoom`; `x` wraps around the world.
pub fn px_to_lonlat(x: f64, y: f64, zoom: f32) -> GeoPoint {
    let world = world_px(zoom);
    let lon = (x / world).rem_euclid(1.0) * 360.0 - 180.0;
    let n = PI * (1.0 - 2.0 * (y / world).clamp(0.0, 1.0));
    let lat = n.sinh().atan().to_degrees();
    GeoPoint::new(lat as f32, lon as f32)
}

fn world_px(zoom: f32) -> f64 {
    f64::from(TILE_SIZE) * 2f64.powf(f64::from(zoom))
}

/// What a [`TileMap`] keeps between frames: where it looks, how close, the range it zooms in,
/// a drag in progress and which tiles it has asked the app for. Keep one in the state and give
/// the map a function to it.
#[derive(Clone, Debug, PartialEq)]
pub struct MapView {
    /// The point at the middle of the map.
    pub center: GeoPoint,
    /// The zoom level, fractional; a tile of zoom `z` is drawn at its own size at `zoom == z`.
    pub zoom: f32,
    /// The least zoom.
    pub min_zoom: f32,
    /// The most zoom.
    pub max_zoom: f32,
    /// The centre in world px and the pointer when a drag took hold.
    grab: Option<(f64, f64, Point)>,
    /// Where the pointer of a drag was last; how far it went since the frame clock last ran;
    /// how long ago it last went anywhere (s); and how fast it went then (px a second,
    /// smoothed). The clock runs while the drag is held ([`MapView::step`]).
    trail: Option<Point>,
    went: (f32, f32),
    still: f32,
    pace: (f32, f32),
    /// A zoom on its way, and the pan a released drag carries on with (px a second).
    glide: Option<Glide>,
    fling: (f32, f32),
    asked: Vec<TileId>,
}

/// Where a gliding zoom goes: a zoom about a point that stays put, or onto a centre.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Glide {
    zoom: f32,
    to: GlideTo,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum GlideTo {
    /// Keeps what is under `at` on a map of `size` there.
    About(Point, Size),
    /// From the centre and zoom it left, `done` of the way (`0..=1`) to `goal`.
    Centre {
        from: GeoPoint,
        from_zoom: f32,
        goal: GeoPoint,
        done: f32,
    },
}

/// How fast a glide closes on its zoom and a fling slows, a second (exponential).
const GLIDE_RATE: f32 = 14.0;
const FLING_DRAG: f32 = 4.5;
/// A fling slower than this (px a second) stops.
const FLING_REST: f32 = 24.0;
/// A drag held still this long (s) before it is let go does not fling.
const FLING_PAUSE: f32 = 0.05;

impl MapView {
    /// A view of `center` at `zoom`, zooming from 0 to 19.
    pub fn new(center: GeoPoint, zoom: f32) -> MapView {
        MapView {
            center,
            zoom: zoom.clamp(0.0, 19.0),
            min_zoom: 0.0,
            max_zoom: 19.0,
            grab: None,
            trail: None,
            went: (0.0, 0.0),
            still: 0.0,
            pace: (0.0, 0.0),
            glide: None,
            fling: (0.0, 0.0),
            asked: Vec::new(),
        }
    }

    /// Zooms by `levels` about `at` on a map of `size` as [`MapView::zoom_at`] does, but over
    /// a few frames ([`MapView::step`] moves it). Zooms that come before it ends add up.
    pub fn glide_zoom(&mut self, levels: f32, at: Point, size: Size) {
        let from = self.glide.map_or(self.zoom, |g| g.zoom);
        let zoom = (from + levels).clamp(self.min_zoom, self.max_zoom);
        self.fling = (0.0, 0.0);
        self.glide = (zoom != self.zoom).then_some(Glide {
            zoom,
            to: GlideTo::About(at, size),
        });
    }

    /// Glides to show `points` as [`MapView::fit`] would, zooming in at least `least` levels.
    pub fn glide_fit(&mut self, points: &[GeoPoint], size: Size, pad: f32, least: f32) {
        let mut goal = self.clone();
        goal.fit(points, size, pad);
        if goal.zoom < self.zoom + least {
            goal.zoom_to(self.zoom + least);
        }
        self.fling = (0.0, 0.0);
        self.glide = Some(Glide {
            zoom: goal.zoom,
            to: GlideTo::Centre {
                from: self.center,
                from_zoom: self.zoom,
                goal: goal.center,
                done: 0.0,
            },
        });
    }

    /// Whether a zoom glides, a fling carries the map on or a drag is held (its speed is
    /// measured by the clock): [`MapView::step`] is due.
    pub fn moving(&self) -> bool {
        self.glide.is_some() || self.fling != (0.0, 0.0) || self.grab.is_some()
    }

    /// Ends a glide or a fling where it is.
    pub fn stop(&mut self) {
        self.glide = None;
        self.fling = (0.0, 0.0);
    }

    /// Moves a glide or a fling on by `dt` seconds, and measures a drag's speed over them.
    pub fn step(&mut self, dt: f32) {
        if dt <= 0.0 {
            return;
        }
        if self.grab.is_some() {
            self.still += dt;
            if self.went != (0.0, 0.0) {
                // The speed over the time since the pointer last went anywhere, whatever the
                // rate it reports at.
                let v = (self.went.0 / self.still, self.went.1 / self.still);
                self.pace = (0.6 * v.0 + 0.4 * self.pace.0, 0.6 * v.1 + 0.4 * self.pace.1);
                self.went = (0.0, 0.0);
                self.still = 0.0;
            } else if self.still >= FLING_PAUSE {
                // Held still: the speed it went before is gone, whatever it does next.
                self.pace = (0.0, 0.0);
            }
        }
        let k = 1.0 - (-dt * GLIDE_RATE).exp();
        if let Some(g) = self.glide {
            self.glide = match g.to {
                GlideTo::About(at, size) => {
                    // The last step lands on the zoom itself.
                    let left = g.zoom - self.zoom;
                    let last = (left * (1.0 - k)).abs() < 0.004;
                    self.zoom_about(if last { g.zoom } else { self.zoom + left * k }, at, size);
                    (!last).then_some(g)
                }
                GlideTo::Centre {
                    from,
                    from_zoom,
                    goal,
                    done,
                } => {
                    let done = if (1.0 - done) * (1.0 - k) < 0.002 {
                        1.0
                    } else {
                        done + (1.0 - done) * k
                    };
                    self.zoom_to(from_zoom + (g.zoom - from_zoom) * done);
                    self.center = GeoPoint::new(
                        from.lat + (goal.lat - from.lat) * done,
                        from.lon + (goal.lon - from.lon) * done,
                    );
                    (done < 1.0).then_some(Glide {
                        to: GlideTo::Centre {
                            from,
                            from_zoom,
                            goal,
                            done,
                        },
                        ..g
                    })
                }
            };
        }
        let (vx, vy) = self.fling;
        if (vx, vy) != (0.0, 0.0) {
            // As far as the speed, slowing all the while, carries it over `dt`.
            let slow = (-dt * FLING_DRAG).exp();
            let carry = (1.0 - slow) / FLING_DRAG;
            self.pan_by(vx * carry, vy * carry);
            self.fling = (vx * slow, vy * slow);
            if vx.hypot(vy) * slow < FLING_REST {
                self.fling = (0.0, 0.0);
            }
        }
    }

    /// The least and the most zoom.
    pub fn range(mut self, min: f32, max: f32) -> MapView {
        self.min_zoom = min.max(0.0);
        self.max_zoom = max.max(self.min_zoom);
        self.zoom = self.zoom.clamp(self.min_zoom, self.max_zoom);
        self
    }

    /// Goes to `zoom`, held to the range, keeping the centre.
    pub fn zoom_to(&mut self, zoom: f32) {
        if zoom.is_finite() {
            self.zoom = zoom.clamp(self.min_zoom, self.max_zoom);
        }
    }

    /// Zooms by `levels` (positive in) keeping the point under `at` (from the top left of a map
    /// of `size`) where it is on the screen.
    pub fn zoom_at(&mut self, levels: f32, at: Point, size: Size) {
        self.zoom_about(self.zoom + levels, at, size);
    }

    /// Goes to `zoom`, held to the range, keeping the point under `at` where it is.
    fn zoom_about(&mut self, zoom: f32, at: Point, size: Size) {
        let under = self.unproject(at, size);
        let old = self.zoom;
        self.zoom_to(zoom);
        if self.zoom == old {
            return;
        }
        let (ux, uy) = lonlat_to_px(under, self.zoom);
        let (dx, dy) = (
            f64::from(at.x - size.w * 0.5),
            f64::from(at.y - size.h * 0.5),
        );
        self.center = px_to_lonlat(ux - dx, uy - dy, self.zoom);
    }

    /// Moves what is shown by `(dx, dy)` screen px: the map follows a pointer that moves so.
    pub fn pan_by(&mut self, dx: f32, dy: f32) {
        let (x, y) = lonlat_to_px(self.center, self.zoom);
        self.center = px_to_lonlat(x - f64::from(dx), y - f64::from(dy), self.zoom);
    }

    /// Where `p` is on a map of `size`, from its top left, taking the copy of the world nearest
    /// the centre.
    pub fn project(&self, p: GeoPoint, size: Size) -> Point {
        let (cx, cy) = lonlat_to_px(self.center, self.zoom);
        let (mut x, y) = lonlat_to_px(p, self.zoom);
        let world = world_px(self.zoom);
        x -= ((x - cx) / world).round() * world;
        Point::new(
            (x - cx) as f32 + size.w * 0.5,
            (y - cy) as f32 + size.h * 0.5,
        )
    }

    /// The point under `at` on a map of `size`.
    pub fn unproject(&self, at: Point, size: Size) -> GeoPoint {
        let (cx, cy) = lonlat_to_px(self.center, self.zoom);
        px_to_lonlat(
            cx + f64::from(at.x - size.w * 0.5),
            cy + f64::from(at.y - size.h * 0.5),
            self.zoom,
        )
    }

    /// Centres on `points` at the closest zoom that shows them all with `pad` px to spare on a
    /// map of `size`. One point is centred without zooming.
    pub fn fit(&mut self, points: &[GeoPoint], size: Size, pad: f32) {
        let Some(&first) = points.first() else {
            return;
        };
        let z = self.zoom;
        let (fx, fy) = lonlat_to_px(first, z);
        let (mut x0, mut y0, mut x1, mut y1) = (fx, fy, fx, fy);
        for &p in &points[1..] {
            let (x, y) = lonlat_to_px(p, z);
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
        self.center = px_to_lonlat((x0 + x1) * 0.5, (y0 + y1) * 0.5, z);
        let (bw, bh) = (x1 - x0, y1 - y0);
        if bw <= 0.0 && bh <= 0.0 {
            return;
        }
        let room_w = f64::from((size.w - pad * 2.0).max(1.0));
        let room_h = f64::from((size.h - pad * 2.0).max(1.0));
        let k = (room_w / bw.max(1e-9)).min(room_h / bh.max(1e-9));
        self.zoom_to(z + k.log2() as f32);
        let (nx, ny) = lonlat_to_px(px_to_lonlat((x0 + x1) * 0.5, (y0 + y1) * 0.5, z), self.zoom);
        self.center = px_to_lonlat(nx, ny, self.zoom);
    }

    /// Follows a drag on the map.
    pub fn handle_drag(&mut self, ev: DragEvent) {
        match ev.phase {
            DragPhase::Start => {
                self.stop();
                let (x, y) = lonlat_to_px(self.center, self.zoom);
                self.grab = Some((x, y, ev.at));
                self.trail = Some(ev.at);
                self.went = (0.0, 0.0);
                self.still = 0.0;
                self.pace = (0.0, 0.0);
            }
            DragPhase::Move => {
                if let Some((x, y, from)) = self.grab {
                    let (dx, dy) = (f64::from(ev.at.x - from.x), f64::from(ev.at.y - from.y));
                    self.center = px_to_lonlat(x - dx, y - dy, self.zoom);
                }
                if let Some(last) = self.trail.replace(ev.at) {
                    self.went.0 += ev.at.x - last.x;
                    self.went.1 += ev.at.y - last.y;
                }
            }
            DragPhase::End => {
                // Let go while moving, the map carries on the way it went and slows; held
                // still a moment first, it stays.
                let moving = self.went != (0.0, 0.0) || self.still < FLING_PAUSE;
                let v = self.pace;
                self.fling = if moving && v.0.hypot(v.1) > FLING_REST * 4.0 {
                    (v.0.clamp(-4000.0, 4000.0), v.1.clamp(-4000.0, 4000.0))
                } else {
                    (0.0, 0.0)
                };
                self.grab = None;
                self.trail = None;
                self.went = (0.0, 0.0);
            }
        }
    }

    /// Follows the wheel: with Cmd or Ctrl held it zooms about the pointer, else the map moves as
    /// a page would.
    pub fn handle_wheel(&mut self, ev: &WheelEvent) {
        if ev.mods.cmd || ev.mods.ctrl {
            self.zoom_at(ev.zoom_factor().log2(), ev.at, ev.size);
        } else {
            self.pan_by(ev.dx, ev.dy);
        }
    }

    /// Follows a pinch: it zooms about the point between the fingers.
    pub fn handle_gesture(&mut self, ev: &GestureStep) {
        if let Some(factor) = ev.pinch() {
            self.stop();
            self.zoom_at(factor.log2(), ev.at, ev.size);
        }
    }

    /// Whether the map has asked for `id` through `on_need`.
    pub fn asked(&self, id: TileId) -> bool {
        self.asked.contains(&id)
    }

    /// Forgets that `id` was asked for, so the map asks again (after a fetch failed).
    pub fn forget(&mut self, id: TileId) {
        self.asked.retain(|&a| a != id);
    }

    fn note_asked(&mut self, ids: &[TileId]) {
        if self.asked.len() + ids.len() > ASKED_CAP {
            self.asked.clear();
        }
        self.asked.extend_from_slice(ids);
    }
}

/// The zoom of the tiles a view draws: its own, rounded, no more than `max_tile_zoom` (past it
/// the tiles of that zoom are drawn larger).
fn tile_zoom(view: &MapView, max_tile_zoom: u8) -> u8 {
    view.zoom.round().clamp(0.0, f32::from(max_tile_zoom)) as u8
}

/// Each tile a view of `size` shows and its box on the screen; a tile shows once for each copy
/// of the world in view.
fn tile_layout(view: &MapView, size: Size, max_tile_zoom: u8) -> Vec<(TileId, Rect)> {
    let z = tile_zoom(view, max_tile_zoom);
    let n = 1i64 << z;
    let scale = 2f64.powf(f64::from(view.zoom) - f64::from(z));
    let ts = f64::from(TILE_SIZE) * scale;
    let (cx, cy) = lonlat_to_px(view.center, f32::from(z));
    let (cx, cy) = (cx * scale, cy * scale);
    let (hw, hh) = (f64::from(size.w) * 0.5, f64::from(size.h) * 0.5);
    let x0 = ((cx - hw) / ts).floor() as i64;
    let x1 = ((cx + hw) / ts).floor() as i64;
    let y0 = (((cy - hh) / ts).floor() as i64).max(0);
    let y1 = (((cy + hh) / ts).floor() as i64).min(n - 1);
    let mut out = Vec::new();
    for ty in y0..=y1 {
        for tx in x0..=x1 {
            let left = (tx as f64 * ts - cx + hw).floor();
            let top = (ty as f64 * ts - cy + hh).floor();
            let right = ((tx + 1) as f64 * ts - cx + hw).floor();
            let bottom = ((ty + 1) as f64 * ts - cy + hh).floor();
            out.push((
                TileId::new(z, tx.rem_euclid(n) as u32, ty as u32),
                Rect::new(
                    left as f32,
                    top as f32,
                    (right - left) as f32,
                    (bottom - top) as f32,
                ),
            ));
        }
    }
    out
}

/// The tiles a view of `size` shows, each once, in rows from the top: what the app should have
/// ready. Tiles are of the view's zoom rounded and no more than `max_tile_zoom`.
pub fn visible_tiles(view: &MapView, size: Size, max_tile_zoom: u8) -> Vec<TileId> {
    let mut out: Vec<TileId> = Vec::new();
    for (id, _) in tile_layout(view, size, max_tile_zoom) {
        if !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

/// Pins near each other on the screen, gathered.
#[derive(Clone, Debug, PartialEq)]
pub struct Cluster {
    /// The mean of the pins' places, on the screen's projection.
    pub center: GeoPoint,
    /// The places of the pins in the list given to [`cluster`], in that order.
    pub members: Vec<usize>,
}

/// Gathers `pins` that fall in the same `cell_px` square of a grid laid over the world at the
/// view's zoom. A pin alone in its square is a cluster of one. Clusters come in the order of
/// their first pin, so the result is the same for the same input.
pub fn cluster(pins: &[GeoPin], view: &MapView, cell_px: f32) -> Vec<Cluster> {
    let cell = f64::from(cell_px.max(1.0));
    let world = world_px(view.zoom);
    let mut at: HashMap<(i64, i64), usize> = HashMap::new();
    let mut sums: Vec<(f64, f64)> = Vec::new();
    let mut out: Vec<Cluster> = Vec::new();
    for (i, pin) in pins.iter().enumerate() {
        let (x, y) = lonlat_to_px(pin.coord, view.zoom);
        let x = x.rem_euclid(world);
        let key = ((x / cell).floor() as i64, (y / cell).floor() as i64);
        let c = *at.entry(key).or_insert_with(|| {
            out.push(Cluster {
                center: pin.coord,
                members: Vec::new(),
            });
            sums.push((0.0, 0.0));
            out.len() - 1
        });
        out[c].members.push(i);
        sums[c].0 += x;
        sums[c].1 += y;
    }
    for (c, (sx, sy)) in out.iter_mut().zip(sums) {
        let n = c.members.len() as f64;
        c.center = px_to_lonlat(sx / n, sy / n, view.zoom);
    }
    out
}

/// The tile `name` stands for: a file name such as `3-4-2.png` (zoom 3, column 4, row 2), or
/// a path whose last three parts are `3/4/2.png`.
pub fn parse_tile_name(name: &str) -> Option<TileId> {
    let stem = name
        .strip_suffix(".png")
        .or_else(|| name.strip_suffix(".jpg"))?;
    let parts: Vec<&str> = stem.rsplit(['/', '\\']).take(3).collect();
    let parts: Vec<&str> = if parts.len() == 3 && !parts[0].contains('-') {
        parts.into_iter().rev().collect()
    } else {
        let file = stem.rsplit(['/', '\\']).next()?;
        file.split('-').collect()
    };
    let [z, x, y] = parts.as_slice() else {
        return None;
    };
    let id = TileId::new(z.parse().ok()?, x.parse().ok()?, y.parse().ok()?);
    let n = 1u64 << id.z.min(31);
    (id.z <= 30 && u64::from(id.x) < n && u64::from(id.y) < n).then_some(id)
}

/// Tiles an app carries in its own files (`include_bytes!`), made into pictures once. Keep it
/// in the state, clone it into [`TileMap::tiles`] (a clone shares the pictures), and give the
/// map `.max_tile_zoom(tiles.max_zoom())` so that it draws the deepest bundled tiles larger
/// past their zoom instead of asking for more.
#[derive(Clone, Debug, Default)]
pub struct BundledTiles {
    tiles: Rc<HashMap<TileId, Picture>>,
    max_zoom: u8,
}

impl BundledTiles {
    /// The tiles in `files`, each its name (as [`parse_tile_name`] reads it) and its bytes;
    /// a file whose name names no tile is left out.
    pub fn new<'a>(files: impl IntoIterator<Item = (&'a str, &'static [u8])>) -> BundledTiles {
        let mut tiles = HashMap::new();
        let mut max_zoom = 0;
        for (name, bytes) in files {
            if let Some(id) = parse_tile_name(name) {
                max_zoom = max_zoom.max(id.z);
                tiles.insert(id, Picture::from_bytes(Arc::<[u8]>::from(bytes)));
            }
        }
        BundledTiles {
            tiles: Rc::new(tiles),
            max_zoom,
        }
    }

    /// The picture of `id`, if it is bundled.
    pub fn get(&self, id: TileId) -> Option<Picture> {
        self.tiles.get(&id).cloned()
    }

    /// The deepest zoom bundled.
    pub fn max_zoom(&self) -> u8 {
        self.max_zoom
    }

    /// How many tiles are bundled.
    pub fn len(&self) -> usize {
        self.tiles.len()
    }

    /// Whether none are.
    pub fn is_empty(&self) -> bool {
        self.tiles.is_empty()
    }
}

type TileSource = Rc<dyn Fn(TileId) -> Option<Picture>>;
type NeedHandler<S> = Rc<dyn Fn(&mut S, &mut Act, Vec<TileId>)>;
type SelectHandler<S> = Rc<dyn Fn(&mut S, &mut Act, Option<String>)>;
type PopupContent<S> = Box<dyn Fn(&GeoPin) -> El<S>>;

/// A slippy map of app-supplied tiles with pins, clusters, a popup and an attribution.
///
/// Drag pans; the wheel pans, and zooms about the pointer with Cmd or Ctrl (a pinch); the
/// arrow keys pan and `+` / `-` zoom while it has the focus. A pin is a button keyed
/// `{key}:pin:{id}`; pressing it selects it and opens the popup against it. With
/// [`TileMap::cluster`], pins within a cell of each other are one bubble keyed
/// `{key}:cluster:{first pin id}` that zooms the map onto them when pressed.
pub struct TileMap<S> {
    key: Key,
    label: String,
    view: MapView,
    get: fn(&mut S) -> &mut MapView,
    size: Size,
    max_tile_zoom: u8,
    tiles: Option<TileSource>,
    on_need: Option<NeedHandler<S>>,
    pins: Vec<GeoPin>,
    cluster_px: Option<f32>,
    cluster_label: Option<Rc<dyn Fn(usize) -> String>>,
    selected: Option<String>,
    on_select: Option<SelectHandler<S>>,
    popup: Option<PopupContent<S>>,
    close_label: Option<String>,
    attribution: Option<El<S>>,
    zoom_labels: Option<(String, String)>,
}

impl<S: 'static> TileMap<S> {
    /// A map named `label` for tools, showing `view`, which `get` finds in the state.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        view: &MapView,
        get: fn(&mut S) -> &mut MapView,
    ) -> TileMap<S> {
        TileMap {
            key: key.into(),
            label: label.into(),
            view: view.clone(),
            get,
            size: Size::new(560.0, 320.0),
            max_tile_zoom: 19,
            tiles: None,
            on_need: None,
            pins: Vec::new(),
            cluster_px: None,
            cluster_label: None,
            selected: None,
            on_select: None,
            popup: None,
            close_label: None,
            attribution: None,
            zoom_labels: None,
        }
    }

    /// The size of the map in px (`560 x 320` unless set).
    pub fn size(mut self, width: f32, height: f32) -> Self {
        if width.is_finite() && height.is_finite() {
            self.size = Size::new(width.max(64.0), height.max(64.0));
        }
        self
    }

    /// The deepest zoom of the tiles there are (19 unless set); past it those tiles are drawn
    /// larger.
    pub fn max_tile_zoom(mut self, z: u8) -> Self {
        self.max_tile_zoom = z.min(30);
        self
    }

    /// Where tiles come from: `f` gives the picture of a tile, or `None` for one the app has
    /// not got (yet). It runs at every build for each tile in view, so it must be quick and give
    /// the same `Picture` for the same tile.
    pub fn tiles(mut self, f: impl Fn(TileId) -> Option<Picture> + 'static) -> Self {
        self.tiles = Some(Rc::new(f));
        self
    }

    /// Runs, just after a build, with the tiles in view that `tiles` had no picture for and
    /// that were not asked for before ([`MapView::forget`] to ask again).
    pub fn on_need(mut self, f: impl Fn(&mut S, &mut Act, Vec<TileId>) + 'static) -> Self {
        self.on_need = Some(Rc::new(f));
        self
    }

    /// Adds pins.
    pub fn pins(mut self, pins: impl IntoIterator<Item = GeoPin>) -> Self {
        self.pins.extend(pins);
        self
    }

    /// Gathers pins within `cell_px` of each other into one bubble (see [`cluster`]).
    pub fn cluster(mut self, cell_px: f32) -> Self {
        self.cluster_px = Some(cell_px);
        self
    }

    /// The name tools give a cluster bubble of `n` pins ("12 places"); the count alone unless
    /// set.
    pub fn cluster_label(mut self, f: impl Fn(usize) -> String + 'static) -> Self {
        self.cluster_label = Some(Rc::new(f));
        self
    }

    /// The pin whose popup is open.
    pub fn selected(mut self, id: Option<&str>) -> Self {
        self.selected = id.map(str::to_string);
        self
    }

    /// Runs with the pin pressed, or `None` when its popup is dismissed.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, Option<String>) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// What the popup of the selected pin shows below its name and metric.
    pub fn popup(mut self, f: impl Fn(&GeoPin) -> El<S> + 'static) -> Self {
        self.popup = Some(Box::new(f));
        self
    }

    /// The name of the popup's close button; with none it has no close button.
    pub fn close_label(mut self, words: impl Into<String>) -> Self {
        self.close_label = Some(words.into());
        self
    }

    /// What is shown in the lower corner: the tile provider's credit, which most require
    /// ("© OpenStreetMap contributors").
    pub fn attribution(mut self, credit: El<S>) -> Self {
        self.attribution = Some(credit);
        self
    }

    /// Shows zoom buttons with these names.
    pub fn zoom_controls(
        mut self,
        zoom_in: impl Into<String>,
        zoom_out: impl Into<String>,
    ) -> Self {
        self.zoom_labels = Some((zoom_in.into(), zoom_out.into()));
        self
    }

    /// Builds the map.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_string();
        let get = self.get;
        let size = self.size;
        let view = &self.view;

        // Tiles: the nearest ready ancestor under each, the tile itself on top (it draws
        // nothing until it is decoded, and showing it is what has it decoded).
        let mut layer = el()
            .absolute()
            .left(0.0)
            .top(0.0)
            .size(size.w, size.h)
            .a11y_hidden(true);
        let mut missing: Vec<TileId> = Vec::new();
        // A tile shows once for each copy of the world in view; the copy is in its key.
        let mut copies: HashMap<TileId, u32> = HashMap::new();
        for (id, r) in tile_layout(view, size, self.max_tile_zoom) {
            let copy = copies.entry(id).or_insert(0);
            *copy += 1;
            let pic = self.tiles.as_ref().and_then(|f| f(id));
            let ready = pic
                .as_ref()
                .is_some_and(|p| matches!(cx.picture(p), PictureState::Ready { .. }));
            let name = format!("{k}:tile:{}/{}/{}:{copy}", id.z, id.x, id.y);
            let mut cell = el()
                .key(format!("{name}:at"))
                .absolute()
                .left(r.x)
                .top(r.y)
                .size(r.w, r.h)
                .clip();
            // Until the tile is ready, the nearest coarser tile that is lies under it, larger.
            // Once it is, that one stays for as long as the tile takes to fade in over it (a
            // tile decoded, or one zoom level for another), and goes.
            if !ready && let Some((anc, depth, picture)) = self.ancestor(cx, id) {
                let span = (1u32 << depth) as f32;
                let (ox, oy) = (
                    (id.x - (anc.x << depth)) as f32,
                    (id.y - (anc.y << depth)) as f32,
                );
                cell = cell.child(
                    image(&picture)
                        .key(format!("{name}:under"))
                        .fit(ImageFit::Fill)
                        .absolute()
                        .left(-ox * r.w)
                        .top(-oy * r.h)
                        .size(r.w * span, r.h * span)
                        // Keep the layer opaque to the eye until the new tile is in.
                        .exit(Transition::new(quick(t)).opacity(1.0 - f32::EPSILON)),
                );
            }
            match pic {
                Some(p) => {
                    // Keyed only once it is decoded, so it fades in when it is, not before.
                    let tile = image(&p)
                        .fit(ImageFit::Fill)
                        .absolute()
                        .z_index(1)
                        .left(0.0)
                        .top(0.0)
                        .size(r.w, r.h);
                    cell = cell.child(if ready {
                        tile.key(name).enter(Transition::fade(quick(t)))
                    } else {
                        tile.key(format!("{name}:wait"))
                    });
                }
                None => {
                    if !missing.contains(&id) && !view.asked(id) {
                        missing.push(id);
                    }
                }
            }
            layer = layer.child(cell);
        }

        // Zooms glide and a let-go drag flings, unless motion is to be kept down.
        let still = cx.reduced_motion();
        let sel_open = self.selected.is_some();
        let dismiss = self.on_select.clone();
        let mut map = card_frame(
            t,
            CardStyle::Sunken,
            el().key(k.clone())
                .role(Role::Group)
                .label(self.label.clone())
                .value_text(format!("{:.1}", view.zoom))
                .size(size.w, size.h)
                .shrink(0.0)
                .clip()
                .focusable()
                .focus_ring(c.focus_ring)
                .cursor(Cursor::Grab)
                .on_drag_with(move |s, _, ev| {
                    let m = get(s);
                    m.handle_drag(ev);
                    if still {
                        m.stop();
                    }
                })
                .on_wheel_with(move |s, _, ev| get(s).handle_wheel(&ev))
                .on_gesture_with(move |s, _, ev| get(s).handle_gesture(ev))
                .on_key_with(move |s, a, ev: &KeyEvent| {
                    if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt {
                        return false;
                    }
                    let m = get(s);
                    let centre = Point::new(size.w * 0.5, size.h * 0.5);
                    match ev.key.as_str() {
                        "ArrowLeft" => m.pan_by(64.0, 0.0),
                        "ArrowRight" => m.pan_by(-64.0, 0.0),
                        "ArrowUp" => m.pan_by(0.0, 64.0),
                        "ArrowDown" => m.pan_by(0.0, -64.0),
                        "Escape" if sel_open => {
                            if let Some(f) = &dismiss {
                                f(s, a, None);
                            }
                            return true;
                        }
                        "+" | "=" if still => m.zoom_at(1.0, centre, size),
                        "-" if still => m.zoom_at(-1.0, centre, size),
                        "+" | "=" => m.glide_zoom(1.0, centre, size),
                        "-" => m.glide_zoom(-1.0, centre, size),
                        _ => return false,
                    }
                    true
                })
                .child(layer),
        );

        // While a zoom glides, a fling carries on or a drag is held, a frame clock moves it; it
        // is gone when the map is still.
        if view.moving() {
            map = map.child(
                el().key(format!("{k}:tick"))
                    .absolute()
                    .size(0.0, 0.0)
                    .on_interval_with(1.0 / 60.0, move |s, a| get(s).step(a.elapsed())),
            );
        }

        if !missing.is_empty()
            && let Some(f) = &self.on_need
        {
            let f = Rc::clone(f);
            map = map.child(
                el().key(format!("{k}:need"))
                    .absolute()
                    .size(0.0, 0.0)
                    .on_interval_with(0.01, move |s, a| {
                        let fresh: Vec<TileId> = missing
                            .iter()
                            .copied()
                            .filter(|&id| !get(s).asked(id))
                            .collect();
                        if !fresh.is_empty() {
                            get(s).note_asked(&fresh);
                            f(s, a, fresh);
                        }
                    }),
            );
        }

        // Pins, or clusters of them.
        let groups = match self.cluster_px {
            Some(cell) => cluster(&self.pins, view, cell),
            None => (0..self.pins.len())
                .map(|i| Cluster {
                    center: self.pins[i].coord,
                    members: vec![i],
                })
                .collect(),
        };
        let mut popup_pin = None;
        for g in &groups {
            let at = view.project(g.center, size);
            if at.x < -24.0 || at.y < -24.0 || at.x > size.w + 24.0 || at.y > size.h + 24.0 {
                continue;
            }
            if let [only] = g.members.as_slice() {
                let pin = &self.pins[*only];
                let chosen = self.selected.as_deref() == Some(pin.id.as_str());
                if chosen {
                    popup_pin = Some(pin);
                }
                map = map.child(self.marker(cx, &k, pin, at, chosen));
            } else {
                let members: Vec<GeoPoint> =
                    g.members.iter().map(|&i| self.pins[i].coord).collect();
                let first = &self.pins[g.members[0]].id;
                let n = g.members.len();
                let words = self
                    .cluster_label
                    .as_ref()
                    .map_or_else(|| n.to_string(), |f| f(n));
                let d = (26.0 + (n as f32).log2() * 4.0).min(44.0);
                let halo = d + 12.0;
                let pad = self.cluster_px.unwrap_or(48.0);
                // A solid disc with the count, in a soft ring of the accent.
                let bubble = el()
                    .key(format!("{k}:cluster:{first}"))
                    .role(Role::Button)
                    .label(words)
                    .absolute()
                    .left((at.x - halo * 0.5).round())
                    .top((at.y - halo * 0.5).round())
                    .size(halo, halo)
                    .radius(halo * 0.5)
                    .center()
                    .fill(c.accent.with_alpha(0.2))
                    .hover_fill(c.accent.with_alpha(0.32))
                    .press(t, Press::Compact)
                    .on_press_with(move |s, _| {
                        let m = get(s);
                        if still {
                            let z = m.zoom;
                            m.fit(&members, size, pad);
                            if m.zoom < z + 1.0 {
                                m.zoom_to(z + 1.0);
                            }
                        } else {
                            m.glide_fit(&members, size, pad, 1.0);
                        }
                    })
                    .child(
                        el().size(d, d)
                            .radius(d * 0.5)
                            .center()
                            .fill(c.accent)
                            .child(
                                Text::new(n.to_string())
                                    .size(TypeSize::Xs)
                                    .weight(TypeWeight::Semibold)
                                    .build(cx)
                                    .tabular_nums()
                                    .color(c.on_accent),
                            ),
                    );
                map = map.child(pressable(t, bubble, false));
            }
        }

        // The credit and the zoom buttons have a key each: a press on them holds the map, which
        // puts the clock before them, and a press is lost on an element that is not the same
        // one when it is let go.
        if let Some(credit) = self.attribution {
            map = map.child(
                row()
                    .key(format!("{k}:credit"))
                    .absolute()
                    .end(6.0)
                    .bottom(6.0)
                    .pad_xy(6.0, 2.0)
                    .fill(c.raised.with_alpha(0.86))
                    .radius(t.radii.small)
                    .child(credit),
            );
        }

        if let Some((zin, zout)) = self.zoom_labels {
            let centre = Point::new(size.w * 0.5, size.h * 0.5);
            let zoom = |key: &str, words: String, glyph: Builtin, by: f32| {
                IconButton::new(format!("{k}:{key}"), words, glyph)
                    .size(ButtonSize::Compact)
                    .on_press(move |s, _| {
                        if still {
                            get(s).zoom_at(by, centre, size);
                        } else {
                            get(s).glide_zoom(by, centre, size);
                        }
                    })
                    .build(cx)
            };
            let nest = Inset::of(t);
            // One stack, in and out a line apart, the way most maps put them.
            map = map.child(
                col()
                    .key(format!("{k}:zoom"))
                    .absolute()
                    .end(10.0)
                    .top(10.0)
                    .pad(nest.pad(1.0))
                    .fill(c.raised)
                    .border(1.0, c.line)
                    .radius(nest.outer())
                    .child(zoom("zoom-in", zin, Builtin::Plus, 1.0))
                    .child(el().h(1.0).w_full().fill(c.line).a11y_hidden(true))
                    .child(zoom("zoom-out", zout, Builtin::Minus, -1.0)),
            );
        }

        // The chosen pin's popup: an overlay against the pin, which a press anywhere else or
        // Escape closes, the focus going into it.
        let mut root = col().w(size.w).child(map);
        if let Some(pin) = popup_pin {
            let mut pop = Popover::new(
                format!("{k}:popup"),
                format!("{k}:pin:{}", pin.id),
                pin.label.clone(),
            )
            .width(240.0);
            if let Some(m) = &pin.metric {
                pop = pop.description(m.clone());
            }
            if let Some(words) = self.close_label {
                pop = pop.close_label(words);
            }
            if let Some(f) = &self.on_select {
                let f = Rc::clone(f);
                pop = pop.on_dismiss(move |s, a| f(s, a, None));
            }
            if let Some(content) = &self.popup {
                pop = pop.child(content(pin));
            }
            root = root.child(pop.build(cx));
        }
        root
    }

    /// The nearest tile above `id` (at most 6 levels up) whose picture is decoded, and how many
    /// levels up it is.
    fn ancestor(&self, cx: &Cx, id: TileId) -> Option<(TileId, u8, Picture)> {
        let f = self.tiles.as_ref()?;
        let mut cur = id;
        for depth in 1..=6u8 {
            cur = cur.parent()?;
            if let Some(p) = f(cur)
                && matches!(cx.picture(&p), PictureState::Ready { .. })
            {
                return Some((cur, depth, p));
            }
        }
        None
    }

    fn marker(&self, cx: &Cx, k: &str, pin: &GeoPin, at: Point, chosen: bool) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let ink = tone_color(t, pin.tone);
        let hit = 24.0f32;
        let dot = if chosen { 12.0 } else { 10.0 };
        let mut m = row()
            .key(format!("{k}:pin:{}", pin.id))
            .role(Role::Button)
            .label(pin.label.clone())
            .has_popup(Popup::Dialog)
            .expanded(chosen)
            .absolute()
            .left((at.x - hit * 0.5).round())
            .top((at.y - hit * 0.5).round())
            .size(hit, hit)
            .radius(hit * 0.5)
            .center()
            .hover_fill(ink.with_alpha(0.18))
            .animate(quick(t))
            .child(
                el().size(dot, dot)
                    .radius(dot * 0.5)
                    .fill(ink)
                    .border(2.0, c.raised),
            );
        if let Some(desc) = &pin.metric {
            m = m.describe(desc.clone());
        }
        if let Some(f) = &self.on_select {
            let f = Rc::clone(f);
            let id = pin.id.clone();
            m = m.on_press_with(move |s, a| f(s, a, Some(id.clone())));
        }
        pressable(t, m, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    #[test]
    fn the_projection_puts_the_origin_in_the_middle_and_comes_back() {
        let (x, y) = lonlat_to_px(GeoPoint::new(0.0, 0.0), 0.0);
        assert!((x - 128.0).abs() < 1e-9 && (y - 128.0).abs() < 1e-9);
        let (x, _) = lonlat_to_px(GeoPoint::new(0.0, -180.0), 2.0);
        assert!(x.abs() < 1e-9);
        let p = GeoPoint::new(51.5, -0.12);
        let (x, y) = lonlat_to_px(p, 7.3);
        let back = px_to_lonlat(x, y, 7.3);
        assert!(close(back.lat, p.lat) && close(back.lon, p.lon));
        // Past the antimeridian the longitude wraps.
        let east = px_to_lonlat(world_px(1.0) + 10.0, 256.0, 1.0);
        assert!((east.lon + 172.97).abs() < 0.01, "{east:?}");
    }

    #[test]
    fn a_view_needs_the_tiles_it_covers_wrapping_around_the_world() {
        // The whole world at zoom 1 in a 512 px map: the four tiles, each once.
        let v = MapView::new(GeoPoint::new(0.0, 0.0), 1.0);
        let mut tiles = visible_tiles(&v, Size::new(512.0, 512.0), 19);
        tiles.sort();
        assert_eq!(
            tiles,
            [
                TileId::new(1, 0, 0),
                TileId::new(1, 0, 1),
                TileId::new(1, 1, 0),
                TileId::new(1, 1, 1)
            ]
        );
        // On the antimeridian a small view takes the last column and the first.
        let v = MapView::new(GeoPoint::new(10.0, 180.0), 3.0);
        let cols: Vec<u32> = visible_tiles(&v, Size::new(100.0, 40.0), 19)
            .iter()
            .map(|t| t.x)
            .collect();
        assert!(cols.contains(&7) && cols.contains(&0), "{cols:?}");
        // Past the deepest tiles, those are drawn larger.
        let v = MapView::new(GeoPoint::new(0.0, 0.0), 5.0);
        assert!(
            visible_tiles(&v, Size::new(300.0, 300.0), 2)
                .iter()
                .all(|t| t.z == 2)
        );
    }

    #[test]
    fn a_tile_drawn_larger_covers_the_screen_without_gaps() {
        let v = MapView::new(GeoPoint::new(20.0, 30.0), 2.4);
        let size = Size::new(300.0, 200.0);
        let layout = tile_layout(&v, size, 2);
        let mut row: Vec<&Rect> = layout
            .iter()
            .map(|(_, r)| r)
            .filter(|r| r.y == layout[0].1.y)
            .collect();
        row.sort_by(|a, b| a.x.total_cmp(&b.x));
        for w in row.windows(2) {
            assert_eq!(w[0].x + w[0].w, w[1].x, "neighbours meet");
        }
        assert!(row[0].x <= 0.0 && row.last().unwrap().x + row.last().unwrap().w >= size.w);
    }

    #[test]
    fn zooming_at_the_pointer_keeps_what_is_under_it() {
        let size = Size::new(400.0, 300.0);
        let mut v = MapView::new(GeoPoint::new(40.0, -3.0), 4.0);
        let at = Point::new(310.0, 80.0);
        let under = v.unproject(at, size);
        v.zoom_at(1.5, at, size);
        assert!(close(v.zoom, 5.5));
        let back = v.project(under, size);
        assert!((back.x - at.x).abs() < 0.01 && (back.y - at.y).abs() < 0.01);
        // At the most zoom nothing moves.
        let mut v = MapView::new(GeoPoint::new(1.0, 2.0), 19.0);
        v.zoom_at(1.0, at, size);
        assert_eq!(v.center, GeoPoint::new(1.0, 2.0));
    }

    #[test]
    fn a_gliding_zoom_arrives_and_keeps_what_is_under_the_pointer_all_the_way() {
        let size = Size::new(400.0, 300.0);
        let mut v = MapView::new(GeoPoint::new(40.0, -3.0), 4.0);
        let at = Point::new(310.0, 80.0);
        let under = v.unproject(at, size);
        v.glide_zoom(1.0, at, size);
        // A second press before it ends adds to where it goes.
        v.glide_zoom(1.0, at, size);
        let mut frames = 0;
        while v.moving() {
            v.step(1.0 / 60.0);
            let back = v.project(under, size);
            assert!((back.x - at.x).abs() < 0.05 && (back.y - at.y).abs() < 0.05);
            assert!(v.zoom > 4.0 && v.zoom <= 6.0);
            frames += 1;
            assert!(frames < 120, "a glide ends within two seconds");
        }
        assert_eq!(v.zoom, 6.0, "it lands on the zoom itself");
        assert!(frames > 3, "it took a few frames, not one");
    }

    #[test]
    fn a_glide_onto_points_ends_on_the_fit_and_a_drag_stops_it() {
        let size = Size::new(400.0, 300.0);
        let pts = [GeoPoint::new(48.0, 2.0), GeoPoint::new(51.0, 0.0)];
        let mut v = MapView::new(GeoPoint::new(0.0, 0.0), 2.0);
        let mut goal = v.clone();
        goal.fit(&pts, size, 40.0);
        v.glide_fit(&pts, size, 40.0, 1.0);
        for _ in 0..240 {
            v.step(1.0 / 60.0);
        }
        assert!(!v.moving());
        assert!(close(v.zoom, goal.zoom));
        assert!(close(v.center.lat, goal.center.lat) && close(v.center.lon, goal.center.lon));
        v.glide_zoom(2.0, Point::new(10.0, 10.0), size);
        v.handle_drag(drag(DragPhase::Start, 0.0));
        v.handle_drag(drag(DragPhase::End, 0.0));
        assert!(
            !v.moving(),
            "the glide stopped, and a drag that went nowhere flings nothing"
        );
    }

    fn drag(phase: DragPhase, x: f32) -> DragEvent {
        DragEvent {
            phase,
            dx: x,
            dy: 0.0,
            at: Point::new(100.0 + x, 100.0),
            size: Size::new(400.0, 300.0),
            within: Size::new(400.0, 300.0),
            rtl: false,
        }
    }

    /// A drag east at `speed` px a second for a fifth of a second, the pointer reporting
    /// `rate` times a second and the clock running at 60 Hz, then still for `pause` seconds;
    /// then, for each of `jitter`, the pointer a px further and the clock run that many seconds.
    fn dragged(speed: f32, rate: u32, pause: f32, jitter: &[f32]) -> MapView {
        let mut v = MapView::new(GeoPoint::new(0.0, 0.0), 3.0);
        v.handle_drag(drag(DragPhase::Start, 0.0));
        let (mut t, mut tick, mut x) = (0.0f32, 0.0f32, 0.0f32);
        while t < 0.2 {
            t += 1.0 / rate as f32;
            x = speed * t;
            v.handle_drag(drag(DragPhase::Move, x));
            while tick + 1.0 / 60.0 <= t + 1e-4 {
                tick += 1.0 / 60.0;
                v.step(1.0 / 60.0);
            }
        }
        let mut held = 0.0;
        while held < pause {
            held += 1.0 / 60.0;
            v.step(1.0 / 60.0);
        }
        for &dt in jitter {
            x += 1.0;
            v.handle_drag(drag(DragPhase::Move, x));
            v.step(dt);
        }
        v.handle_drag(drag(DragPhase::End, x));
        v
    }

    #[test]
    fn a_drag_let_go_while_moving_carries_on_and_slows_to_a_stop() {
        let mut v = dragged(720.0, 60, 0.0, &[]);
        assert!(v.moving());
        let mut last = v.center.lon;
        let mut frames = 0;
        while v.moving() {
            v.step(1.0 / 60.0);
            // Dragged east, the map shows what is west: the centre goes west, ever slower.
            assert!(v.center.lon < last);
            last = v.center.lon;
            frames += 1;
            assert!(frames < 600);
        }
        assert!(frames > 10);
    }

    #[test]
    fn a_fling_goes_as_fast_as_the_drag_whatever_rate_the_pointer_reports_at() {
        for rate in [60, 120, 240] {
            let v = dragged(720.0, rate, 0.0, &[]);
            assert!(
                (v.fling.0 - 720.0).abs() < 72.0 && v.fling.1 == 0.0,
                "{rate} Hz: {:?}",
                v.fling
            );
        }
    }

    #[test]
    fn a_drag_held_still_before_it_is_let_go_does_not_fling() {
        assert!(
            dragged(720.0, 60, 0.02, &[]).moving(),
            "a moment is not a pause"
        );
        assert!(!dragged(720.0, 60, 0.1, &[]).moving());
        assert!(!dragged(720.0, 120, 0.1, &[]).moving());
        // A px of jitter after the pause, let go before the clock runs or after it does.
        assert!(!dragged(720.0, 60, 0.1, &[0.0]).moving());
        assert!(!dragged(720.0, 60, 0.1, &[1.0 / 60.0]).moving());
    }

    #[test]
    fn pins_near_each_other_gather_and_far_ones_do_not() {
        let pins = [
            GeoPin::new("a", "A", 48.85, 2.35),
            GeoPin::new("b", "B", 48.86, 2.36),
            GeoPin::new("c", "C", -33.9, 151.2),
            GeoPin::new("d", "D", 48.84, 2.34),
        ];
        let v = MapView::new(GeoPoint::new(0.0, 0.0), 3.0);
        let cs = cluster(&pins, &v, 48.0);
        assert_eq!(cs.len(), 2);
        assert_eq!(cs[0].members, [0, 1, 3]);
        assert_eq!(cs[1].members, [2]);
        assert!(close(cs[1].center.lat, -33.9));
        assert!((cs[0].center.lat - 48.85).abs() < 0.02);
        // Closer in, they part.
        let v = MapView::new(GeoPoint::new(48.85, 2.35), 16.0);
        assert_eq!(cluster(&pins, &v, 48.0).len(), 4);
    }

    #[test]
    fn fitting_points_shows_them_all() {
        let size = Size::new(400.0, 300.0);
        let pts = [GeoPoint::new(48.0, 2.0), GeoPoint::new(52.0, 13.0)];
        let mut v = MapView::new(GeoPoint::new(0.0, 0.0), 2.0);
        v.fit(&pts, size, 20.0);
        assert!(v.zoom > 2.0);
        for p in pts {
            let at = v.project(p, size);
            assert!(
                at.x >= 19.0 && at.x <= 381.0 && at.y >= 19.0 && at.y <= 281.0,
                "{at:?}"
            );
        }
    }

    #[test]
    fn tile_names_are_read_as_files_or_paths() {
        assert_eq!(parse_tile_name("2-3-1.png"), Some(TileId::new(2, 3, 1)));
        assert_eq!(parse_tile_name("osm/2-3-1.png"), Some(TileId::new(2, 3, 1)));
        assert_eq!(
            parse_tile_name("tiles/5/10/12.png"),
            Some(TileId::new(5, 10, 12))
        );
        assert_eq!(
            parse_tile_name("2-4-1.png"),
            None,
            "column out of the world"
        );
        assert_eq!(parse_tile_name("ATTRIBUTION"), None);
        assert_eq!(TileId::new(3, 5, 6).parent(), Some(TileId::new(2, 2, 3)));
        assert_eq!(TileId::new(0, 0, 0).parent(), None);
    }
}
