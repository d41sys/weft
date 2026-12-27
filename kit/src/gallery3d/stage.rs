//! [`Ring3d`], [`CoverFlow`], [`Helix3d`] and [`Corridor`]: the same items and the same
//! [`Orbit`], each placing them its own way.

use std::f32::consts::TAU;
use std::rc::Rc;

use weft::{Act, Adjust, Cursor, Cx, Direction, DragPhase, El, Key, KeyEvent, Role, Size, el};

use super::follow;
use super::orbit::{Orbit, Pose, panel, wrap};
use crate::look::Handler;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    Ring,
    Flow,
    Helix,
    Corridor,
}

impl Shape {
    fn loops(self) -> bool {
        self == Shape::Ring
    }
}

struct Placed {
    pose: Pose,
    /// Larger is drawn over smaller.
    front: i32,
    /// How much of the page's colour lies over it, for depth.
    veil: f32,
    shown: bool,
}

/// Where the item `rel` items on from the one in front goes, on a stage of size `stage` holding
/// items of size `item` among `count`, seen from `cam` px.
fn place(
    shape: Shape,
    rel: f32,
    side: usize,
    count: usize,
    stage: Size,
    item: Size,
    cam: f32,
) -> Placed {
    let n = count.max(1) as f32;
    let (w, h) = (item.w, item.h);
    match shape {
        Shape::Ring => {
            let a = wrap(rel, n) * TAU / n;
            let (s, c) = a.sin_cos();
            let r = ((stage.w - w) * 0.5).max(0.0);
            let back = (1.0 - c) * 0.5;
            let pose = panel(
                [r * s, -back * h * 0.55, r * (1.0 - c)],
                s * 0.55,
                w,
                h,
                cam,
            );
            Placed {
                pose,
                front: (c * 1000.0) as i32,
                veil: back * 0.55,
                shown: true,
            }
        }
        Shape::Flow => {
            let t = rel.clamp(-1.0, 1.0);
            let x = t * w * 0.82 + (rel - t) * w * 0.36;
            let pose = panel([x, 0.0, t.abs() * w * 0.7], -t * 1.05, w, h, cam);
            Placed {
                pose,
                front: -(rel.abs() * 1000.0) as i32,
                veil: (rel.abs() * 0.16).min(0.6),
                shown: rel.abs() <= 4.5,
            }
        }
        Shape::Helix => {
            let per = n.clamp(3.0, 8.0);
            let a = rel * TAU / per;
            let (s, c) = a.sin_cos();
            let r = ((stage.w - w) * 0.42).max(0.0);
            let back = (1.0 - c) * 0.5;
            let pose = panel([r * s, rel * h * 0.34, r * (1.0 - c)], s * 0.7, w, h, cam);
            Placed {
                pose,
                front: (c * 1000.0 - rel.abs() * 10.0) as i32,
                veil: (back * 0.4 + rel.abs() / per * 0.5).min(0.8),
                shown: rel.abs() <= per * 0.8,
            }
        }
        Shape::Corridor => {
            let way = if side.is_multiple_of(2) { -1.0 } else { 1.0 };
            let z = rel * w * 0.62 + cam * 0.16;
            let wall = stage.w * 0.44;
            let pose = panel([way * wall, 0.0, z], -way * 1.15, w, h, cam);
            Placed {
                pose,
                front: -(rel * 1000.0) as i32,
                veil: (rel / 9.0).clamp(0.0, 0.75),
                shown: pose.shown && rel > -1.5 && rel < 8.5,
            }
        }
    }
}

struct Stage<S> {
    key: Key,
    label: String,
    items: Vec<(String, El<S>)>,
    orbit: Orbit,
    get: fn(&mut S) -> &mut Orbit,
    size: Size,
    item: Size,
    idle: Option<f32>,
    on_change: Option<Handler<S, usize>>,
    on_open: Option<Handler<S, usize>>,
}

/// Turns the orbit by `f` and tells the app when another item is in front.
fn turn<S>(
    s: &mut S,
    a: &mut Act,
    get: fn(&mut S) -> &mut Orbit,
    count: usize,
    on: &Option<Handler<S, usize>>,
    f: impl FnOnce(&mut Orbit),
) {
    let before = get(s).index(count);
    f(get(s));
    let after = get(s).index(count);
    if before != after
        && let Some(on) = on
    {
        on(s, a, after);
    }
}

impl<S: 'static> Stage<S> {
    fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        items: Vec<(String, El<S>)>,
        orbit: &Orbit,
        get: fn(&mut S) -> &mut Orbit,
        size: Size,
        item: Size,
    ) -> Stage<S> {
        Stage {
            key: key.into(),
            label: label.into(),
            items,
            orbit: *orbit,
            get,
            size,
            item,
            idle: None,
            on_change: None,
            on_open: None,
        }
    }

    fn build(self, shape: Shape, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let Stage {
            key,
            label,
            items,
            orbit,
            get,
            size,
            item,
            idle,
            on_change,
            on_open,
        } = self;
        let k = key.as_str().to_owned();
        let count = items.len();
        let loops = shape.loops();
        let index = orbit.index(count);
        let rtl = cx.direction() == Some(Direction::Rtl);
        let cam = size.w * 1.5;
        let name = items.get(index).map(|(n, _)| n.clone()).unwrap_or_default();

        let mut kids = Vec::with_capacity(count);
        for (i, (_, content)) in items.into_iter().enumerate() {
            let mut rel = i as f32
                - if orbit.position().is_finite() {
                    orbit.position()
                } else {
                    0.0
                };
            if loops {
                rel = wrap(rel, count as f32);
            }
            // Far off the stage there is nothing to draw.
            if rel.abs() > 12.0 && !loops {
                continue;
            }
            let p = place(shape, rel, i, count, size, item, cam);
            let pose = if rtl { p.pose.mirrored() } else { p.pose };
            let shown = p.shown && (pose.shown || shape != Shape::Corridor);
            let mut veil = el()
                .absolute()
                .left(0.0)
                .top(0.0)
                .size(item.w, item.h)
                .radius(t.radii.large)
                .fill(c.page)
                .opacity(p.veil)
                .ignore_pointer();
            veil = veil.animate(follow(t, !orbit.is_dragging()));
            let mut card = pose
                .on(el().key(format!("{k}:item:{i}")), cam)
                .absolute()
                .left((size.w - item.w) * 0.5)
                .top((size.h - item.h) * 0.5)
                .size(item.w, item.h)
                .z_index(p.front)
                .opacity(if shown { 1.0 } else { 0.0 })
                .a11y_hidden(true)
                .child(content)
                .child(veil);
            card = card.animate(follow(t, !orbit.is_dragging()));
            if shown {
                let (on_change, on_open) = (on_change.clone(), on_open.clone());
                card = card.cursor(Cursor::Pointer).on_press_with(move |s, a| {
                    if get(s).index(count) == i {
                        if let Some(open) = &on_open {
                            open(s, a, i);
                        }
                    } else {
                        turn(s, a, get, count, &on_change, |o| o.go_to(i, count, loops));
                    }
                });
            } else {
                card = card.ignore_pointer();
            }
            kids.push(card);
        }

        let step_px = match shape {
            Shape::Ring => item.w * 0.8,
            Shape::Flow => item.w * 0.5,
            Shape::Helix => item.w * 0.7,
            Shape::Corridor => item.h * 0.45,
        }
        .max(24.0);
        let (drag_on, key_on, adjust_on, open_on) = (
            on_change.clone(),
            on_change.clone(),
            on_change.clone(),
            on_open.clone(),
        );
        let step_on = on_change.clone();
        let mut view = el()
            .key(key)
            .role(Role::Slider)
            .label(label)
            .range((index + 1) as f64, 1.0, count.max(1) as f64, 1.0)
            .value_text(name)
            .size(size.w, size.h)
            .shrink(0.0)
            .radius(t.radii.large)
            .clip()
            .focusable()
            .focus_ring(c.focus_ring)
            .cursor(Cursor::Grab)
            .on_drag_with(move |s, a, ev| {
                if ev.dx.abs() + ev.dy.abs() > 4.0 {
                    a.cancel_press();
                }
                let along = if ev.rtl { -ev.dx } else { ev.dx };
                let items = if shape == Shape::Corridor {
                    ev.dy / step_px
                } else {
                    -along / step_px
                };
                if ev.phase == DragPhase::Start && count == 0 {
                    return;
                }
                turn(s, a, get, count, &drag_on, |o| {
                    o.drag(ev.phase, items, count, loops);
                });
            })
            .on_key_with(move |s, a, ev: &KeyEvent| {
                if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt || count == 0 {
                    return false;
                }
                let ahead = if a.rtl() { -1 } else { 1 };
                let by = match ev.key.as_str() {
                    "ArrowRight" => ahead,
                    "ArrowLeft" => -ahead,
                    "ArrowUp" => 1,
                    "ArrowDown" => -1,
                    "Home" => {
                        turn(s, a, get, count, &key_on, |o| o.go_to(0, count, loops));
                        return true;
                    }
                    "End" => {
                        turn(s, a, get, count, &key_on, |o| {
                            o.go_to(count - 1, count, loops)
                        });
                        return true;
                    }
                    "Enter" | " " | "Space" => {
                        let at = get(s).index(count);
                        if let Some(open) = &open_on {
                            open(s, a, at);
                        }
                        return open_on.is_some();
                    }
                    _ => return false,
                };
                turn(s, a, get, count, &key_on, |o| o.step(by, count, loops));
                true
            })
            .on_adjust_with(move |s, a, how| {
                let by = match how {
                    Adjust::Increment => 1,
                    Adjust::Decrement => -1,
                    Adjust::Set(v) => {
                        let at = (v.max(1.0) as usize).saturating_sub(1);
                        turn(s, a, get, count, &adjust_on, |o| o.go_to(at, count, loops));
                        return;
                    }
                };
                turn(s, a, get, count, &adjust_on, |o| o.step(by, count, loops));
            })
            .children(kids);
        if let Some(every) = idle {
            view = view.on_hover_with(move |s, _, on| get(s).hover(on));
            if !cx.reduced_motion() && !orbit.is_dragging() && !orbit.is_hovered() {
                view = view.on_visible_interval_with(every, move |s, a| {
                    turn(s, a, get, count, &step_on, |o| o.step(1, count, loops));
                });
            }
        }
        view
    }
}

macro_rules! stage_options {
    () => {
        /// The size of the whole stage in px.
        pub fn size(mut self, width: f32, height: f32) -> Self {
            self.0.size = sized(width, height, self.0.size);
            self
        }

        /// The size each item is laid out at when it is in front.
        pub fn item_size(mut self, width: f32, height: f32) -> Self {
            self.0.item = sized(width, height, self.0.item);
            self
        }

        /// Runs when another item comes to the front, with its index.
        pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
            self.0.on_change = Some(Rc::new(f));
            self
        }

        /// Runs when the item in front is pressed, or on Enter or Space, with its index.
        pub fn on_open(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
            self.0.on_open = Some(Rc::new(f));
            self
        }
    };
}

fn sized(width: f32, height: f32, or: Size) -> Size {
    let one = |v: f32, or: f32| {
        if v.is_finite() {
            v.clamp(24.0, 4000.0)
        } else {
            or
        }
    };
    Size::new(one(width, or.w), one(height, or.h))
}

/// Items on a ring that turns: a drag spins it and a flick keeps it going, the arrow keys take it
/// one item on. The one in front is its value.
pub struct Ring3d<S>(Stage<S>);

impl<S: 'static> Ring3d<S> {
    /// A ring named `label`, of `items` (each a name and what is drawn), turned by the [`Orbit`]
    /// that `get` finds in the state and `orbit` is now.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        items: Vec<(String, El<S>)>,
        orbit: &Orbit,
        get: fn(&mut S) -> &mut Orbit,
    ) -> Ring3d<S> {
        let (size, item) = (Size::new(520.0, 240.0), Size::new(132.0, 168.0));
        Ring3d(Stage::new(key, label, items, orbit, get, size, item))
    }

    stage_options!();

    /// Turns one item on every `seconds` while the pointer is not over it. Still under reduced
    /// motion.
    pub fn idle(mut self, seconds: f32) -> Self {
        self.0.idle = seconds.is_finite().then(|| seconds.max(1.0));
        self
    }

    /// Builds the ring.
    pub fn build(self, cx: &Cx) -> El<S> {
        self.0.build(Shape::Ring, cx)
    }
}

/// A row of covers: the one in front faces the person, the others stand turned at its sides.
pub struct CoverFlow<S>(Stage<S>);

impl<S: 'static> CoverFlow<S> {
    /// A row named `label` of `items` (each a name and what is drawn), moved by `orbit`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        items: Vec<(String, El<S>)>,
        orbit: &Orbit,
        get: fn(&mut S) -> &mut Orbit,
    ) -> CoverFlow<S> {
        let (size, item) = (Size::new(520.0, 220.0), Size::new(160.0, 160.0));
        CoverFlow(Stage::new(key, label, items, orbit, get, size, item))
    }

    stage_options!();

    /// Builds the row.
    pub fn build(self, cx: &Cx) -> El<S> {
        self.0.build(Shape::Flow, cx)
    }
}

/// Items on a spiral stair: each step turns it and lifts the next one to the middle.
pub struct Helix3d<S>(Stage<S>);

impl<S: 'static> Helix3d<S> {
    /// A spiral named `label` of `items` (each a name and what is drawn), moved by `orbit`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        items: Vec<(String, El<S>)>,
        orbit: &Orbit,
        get: fn(&mut S) -> &mut Orbit,
    ) -> Helix3d<S> {
        let (size, item) = (Size::new(520.0, 340.0), Size::new(128.0, 92.0));
        Helix3d(Stage::new(key, label, items, orbit, get, size, item))
    }

    stage_options!();

    /// Builds the spiral.
    pub fn build(self, cx: &Cx) -> El<S> {
        self.0.build(Shape::Helix, cx)
    }
}

/// A walk between two walls of pictures: Up and Down, or a drag, go along it.
pub struct Corridor<S>(Stage<S>);

impl<S: 'static> Corridor<S> {
    /// A corridor named `label`; `items` hang on its two walls in turn, moved by `orbit`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        items: Vec<(String, El<S>)>,
        orbit: &Orbit,
        get: fn(&mut S) -> &mut Orbit,
    ) -> Corridor<S> {
        let (size, item) = (Size::new(520.0, 300.0), Size::new(200.0, 150.0));
        Corridor(Stage::new(key, label, items, orbit, get, size, item))
    }

    stage_options!();

    /// Builds the corridor.
    pub fn build(self, cx: &Cx) -> El<S> {
        self.0.build(Shape::Corridor, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_item_in_front_is_flat_and_largest() {
        let (stage, item) = (Size::new(520.0, 240.0), Size::new(132.0, 168.0));
        for shape in [Shape::Ring, Shape::Flow, Shape::Helix] {
            let front = place(shape, 0.0, 0, 8, stage, item, 780.0);
            let next = place(shape, 1.0, 1, 8, stage, item, 780.0);
            assert_eq!((front.pose.x, front.pose.yaw, front.veil), (0.0, 0.0, 0.0));
            assert!(front.front > next.front && next.pose.x > 0.0, "{shape:?}");
        }
        let left = place(Shape::Corridor, 1.0, 0, 8, stage, item, 780.0);
        let right = place(Shape::Corridor, 1.0, 1, 8, stage, item, 780.0);
        assert!(left.pose.x < 0.0 && right.pose.x > 0.0);
        assert!((left.pose.x + right.pose.x).abs() < 0.01);
    }
}
