//! [`Hotspots`], pins on a picture that open what they mark, and [`PanoramaView`], a wide
//! picture that is looked round.

use std::rc::Rc;

use weft::{
    Act, Adjust, Cursor, Cx, DragPhase, El, ImageFit, Key, KeyEvent, Picture, Role, el, image, text,
};

use super::follow;
use crate::look::{Handler, Press, Pressing, held_surface, hover_surface, scaled};
use crate::popover::Popover;

struct Spot<S> {
    name: String,
    x: f32,
    y: f32,
    content: El<S>,
}

/// Numbered pins on a picture; a press on one opens what is known about that place.
pub struct Hotspots<S> {
    key: Key,
    label: String,
    picture: El<S>,
    size: (f32, f32),
    spots: Vec<Spot<S>>,
    open: Option<usize>,
    on_open: Option<Handler<S, Option<usize>>>,
}

impl<S: 'static> Hotspots<S> {
    /// Pins on `picture`, shown `width` by `height` px and named `label`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        picture: El<S>,
        width: f32,
        height: f32,
    ) -> Hotspots<S> {
        let one = |v: f32| {
            if v.is_finite() {
                v.clamp(48.0, 4000.0)
            } else {
                320.0
            }
        };
        Hotspots {
            key: key.into(),
            label: label.into(),
            picture,
            size: (one(width), one(height)),
            spots: Vec::new(),
            open: None,
            on_open: None,
        }
    }

    /// A pin named `name` at `x` across and `y` down the picture (each 0 to 1), opening
    /// `content`.
    pub fn spot(mut self, name: impl Into<String>, x: f32, y: f32, content: El<S>) -> Self {
        let unit = |v: f32| {
            if v.is_finite() {
                v.clamp(0.0, 1.0)
            } else {
                0.5
            }
        };
        self.spots.push(Spot {
            name: name.into(),
            x: unit(x),
            y: unit(y),
            content,
        });
        self
    }

    /// The pin that is open, by its place in the order they were given.
    pub fn open(mut self, open: Option<usize>) -> Self {
        self.open = open;
        self
    }

    /// Runs when a pin is pressed or what it opened is left.
    pub fn on_open(mut self, f: impl Fn(&mut S, &mut Act, Option<usize>) + 'static) -> Self {
        self.on_open = Some(Rc::new(f));
        self
    }

    /// Builds the picture with its pins.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();
        let (w, h) = self.size;
        // The number in it grows with the text, and it with the number.
        let pin = scaled(t, 28.0).clamp(24.0, w.min(h));
        let open = self.open;
        let on_open = self.on_open;
        let mut view = el()
            .key(self.key)
            .role(Role::Group)
            .label(self.label)
            .size(w, h)
            .shrink(0.0)
            .child(
                el().absolute()
                    .left(0.0)
                    .top(0.0)
                    .size(w, h)
                    .radius(t.radii.large)
                    .clip()
                    .dir(weft::Direction::Ltr)
                    .child(self.picture),
            );
        for (i, spot) in self.spots.into_iter().enumerate() {
            let is_open = open == Some(i);
            let anchor = format!("{k}:pin:{i}");
            let fill = if is_open { c.accent } else { c.raised };
            let mut button = el()
                .key(anchor.clone())
                .role(Role::Button)
                .label(spot.name.clone())
                .expanded(is_open)
                .absolute()
                // A pin at an edge stays whole inside the picture.
                .left((spot.x * w - pin * 0.5).clamp(0.0, w - pin))
                .top((spot.y * h - pin * 0.5).clamp(0.0, h - pin))
                .size(pin, pin)
                .center()
                .radius(pin * 0.5)
                .fill(fill)
                .hover_fill(hover_surface(t, fill))
                .pressed_fill(held_surface(t, fill))
                .border(2.0, if is_open { c.on_accent } else { c.accent })
                .focusable()
                .focus_ring(c.focus_ring)
                .cursor(Cursor::Pointer)
                .press_in_place(Press::Compact)
                .child(
                    text((i + 1).to_string())
                        .font_size(t.text.sm.size)
                        .weight(t.text.weight.bold)
                        .color(if is_open { c.on_accent } else { c.text_strong })
                        .a11y_hidden(true),
                );
            if let Some(f) = &on_open {
                let f = Rc::clone(f);
                button = button.on_press_with(move |s, a| f(s, a, (!is_open).then_some(i)));
            }
            view = view.child(button);
            if is_open {
                let mut pop = Popover::new(format!("{k}:popover"), anchor, spot.name)
                    .width(240.0)
                    .child(spot.content);
                if let Some(f) = &on_open {
                    let f = Rc::clone(f);
                    pop = pop.on_dismiss(move |s, a| f(s, a, None));
                }
                view = view.child(pop.build(cx));
            }
        }
        view
    }
}

/// Which way a [`PanoramaView`] looks. Keep one in the state.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PanModel {
    /// Turns of the whole picture, not held to one so that it never unwinds.
    at: f32,
    from: f32,
    held: bool,
}

impl PanModel {
    /// Where it looks, in degrees from the start of the picture, 0 to under 360.
    pub fn degrees(&self) -> f32 {
        let d = (self.at * 360.0).rem_euclid(360.0);
        if d.is_finite() && d < 359.95 { d } else { 0.0 }
    }

    /// Looks `degrees` further to the right.
    pub fn turn(&mut self, degrees: f32) {
        if degrees.is_finite() {
            self.at += degrees / 360.0;
        }
    }

    /// Looks at `degrees`, the shorter way round.
    pub fn look_at(&mut self, degrees: f32) {
        if degrees.is_finite() {
            self.turn((degrees - self.degrees() + 180.0).rem_euclid(360.0) - 180.0);
        }
    }

    fn drag(&mut self, phase: DragPhase, turns: f32) {
        let turns = if turns.is_finite() { turns } else { 0.0 };
        match phase {
            DragPhase::Start => {
                self.from = self.at;
                self.held = true;
            }
            DragPhase::Move => self.at = self.from + turns,
            DragPhase::End => {
                self.at = self.from + turns;
                self.held = false;
            }
        }
    }
}

/// A picture that goes all the way round, seen a part at a time: a drag or the arrow keys look
/// further round, with no end.
pub struct PanoramaView<S> {
    key: Key,
    label: String,
    picture: Picture,
    ratio: f32,
    model: PanModel,
    get: fn(&mut S) -> &mut PanModel,
    size: (f32, f32),
}

impl<S: 'static> PanoramaView<S> {
    /// A view named `label` of `picture`, which is `ratio` times as wide as it is high and whose
    /// two ends meet.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        picture: &Picture,
        ratio: f32,
        model: &PanModel,
        get: fn(&mut S) -> &mut PanModel,
    ) -> PanoramaView<S> {
        PanoramaView {
            key: key.into(),
            label: label.into(),
            picture: picture.clone(),
            ratio: if ratio.is_finite() {
                ratio.clamp(0.5, 32.0)
            } else {
                4.0
            },
            model: *model,
            get,
            size: (520.0, 260.0),
        }
    }

    /// The size of the window on the picture in px.
    pub fn size(mut self, width: f32, height: f32) -> Self {
        if width.is_finite() && height.is_finite() {
            self.size = (width.clamp(48.0, 4000.0), height.clamp(48.0, 4000.0));
        }
        self
    }

    /// Builds the view.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();
        let (w, h) = self.size;
        let (get, m) = (self.get, self.model);
        // At least as wide as the window, so that no place of it is seen twice at once.
        let round = (h * self.ratio).max(w);
        let offset = if m.at.is_finite() { m.at } else { 0.0 } * round - w * 0.5;
        let first = (offset / round).floor() as i64 - 1;
        let copies = (w / round).ceil() as i64 + 3;
        let pictures = (first..first.saturating_add(copies)).map(|n| {
            let copy = image(&self.picture)
                .fit(ImageFit::Fill)
                .key(format!("{k}:copy:{n}"))
                .absolute()
                .left(0.0)
                .top(0.0)
                // A hair wider, so that no line shows where two copies meet.
                .size(round + 0.5, h)
                .translate(n as f32 * round - offset, 0.0)
                .a11y_hidden(true);
            copy.animate(follow(t, !m.held))
        });
        let degrees = m.degrees().round();
        el().key(self.key)
            .role(Role::Slider)
            .label(self.label)
            .range(f64::from(degrees), 0.0, 359.0, 15.0)
            .value_text(format!("{degrees:.0}°"))
            .size(w, h)
            .shrink(0.0)
            .radius(t.radii.large)
            .clip()
            .dir(weft::Direction::Ltr)
            .focusable()
            .focus_ring(c.focus_ring)
            .cursor(Cursor::Grab)
            .on_drag_with(move |s, _, ev| get(s).drag(ev.phase, -ev.dx / round))
            .on_key_with(move |s, _, ev: &KeyEvent| {
                if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt {
                    return false;
                }
                let m = get(s);
                match ev.key.as_str() {
                    "ArrowRight" | "ArrowUp" => m.turn(15.0),
                    "ArrowLeft" | "ArrowDown" => m.turn(-15.0),
                    "PageUp" => m.turn(90.0),
                    "PageDown" => m.turn(-90.0),
                    "Home" => m.look_at(0.0),
                    _ => return false,
                }
                true
            })
            .on_adjust_with(move |s, _, how| match how {
                Adjust::Increment => get(s).turn(15.0),
                Adjust::Decrement => get(s).turn(-15.0),
                Adjust::Set(v) => get(s).look_at(v as f32),
            })
            .children(pictures)
            .child(
                text(format!("{degrees:.0}°"))
                    .absolute()
                    .end(t.spacing.s2)
                    .bottom(t.spacing.s2)
                    .pad_xy(t.spacing.s2, t.spacing.s1)
                    .radius(t.radii.small)
                    .fill(c.overlay.with_alpha(0.9))
                    .font_size(t.text.xs.size)
                    .color(c.text_strong)
                    .a11y_hidden(true),
            )
    }
}
