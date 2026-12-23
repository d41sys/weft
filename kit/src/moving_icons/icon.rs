//! [`MovingIcon`]: a line icon that makes the one movement that is in its nature.

use std::sync::{Arc, LazyLock};

use weft::motion::{Motion, Repeat, Transition};
use weft::{Cap, Color, Cx, El, Join, Key, Path, Rect, Role, Shader, el};

use super::MovingGlyph;
use super::data::{self, Part, Pose};
use super::path::parse;
use crate::look::quick;

static KEYS: LazyLock<Shader> =
    LazyLock::new(|| Shader::effect(include_str!("keys.wgsl")).expect("the kit's own shader"));

/// The paths of each icon, at rest and in the shape it morphs to.
type Shapes = Vec<(Arc<Path>, Option<Arc<Path>>)>;

static SHAPES: LazyLock<Vec<Shapes>> = LazyLock::new(|| {
    MovingGlyph::ALL
        .iter()
        .map(|&g| {
            data::spec(g)
                .parts
                .iter()
                .map(|p| (parse(p.d), p.morph.map(parse)))
                .collect()
        })
        .collect()
});

/// A looping icon rests this share of a play between two plays.
const LOOP_REST: f32 = 0.5;

/// A small line icon that makes one movement: a bell swings, a lid lifts, an arrow drops into
/// its tray. It plays when it is told to: while the pointer is on it or on what it belongs to
/// ([`hovered`](MovingIcon::hovered)), each time a number changes
/// ([`replay`](MovingIcon::replay)), when it is turned on ([`on`](MovingIcon::on)), or over and
/// over ([`looping`](MovingIcon::looping)). Under reduced motion it holds still and a change of
/// state fades across.
///
/// It is decoration unless it is given a [`label`](MovingIcon::label).
pub struct MovingIcon {
    key: Key,
    glyph: MovingGlyph,
    size: f32,
    stroke: f32,
    color: Option<Color>,
    label: Option<String>,
    hovered: bool,
    replay: u64,
    on: Option<bool>,
    looping: bool,
}

impl MovingIcon {
    /// The icon `glyph`, 24 px, at rest.
    pub fn new(key: impl Into<Key>, glyph: MovingGlyph) -> Self {
        MovingIcon {
            key: key.into(),
            glyph,
            size: 24.0,
            stroke: 1.5,
            color: None,
            label: None,
            hovered: false,
            replay: 0,
            on: None,
            looping: false,
        }
    }

    /// The side of its box, in px.
    pub fn size(mut self, px: f32) -> Self {
        self.size = if px.is_finite() { px.max(1.0) } else { 24.0 };
        self
    }

    /// The width of its lines on the icon's grid of 24: they grow with the icon.
    pub fn stroke(mut self, width: f32) -> Self {
        self.stroke = if width.is_finite() {
            width.clamp(0.25, 4.0)
        } else {
            1.5
        };
        self
    }

    /// Its colour; the body text's unless told otherwise.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// What it says to assistive tools.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Whether the pointer is on it, or on the row or button it belongs to: it plays each time
    /// this becomes true.
    pub fn hovered(mut self, hovered: bool) -> Self {
        self.hovered = hovered;
        self
    }

    /// Plays once each time the number is another one. Zero, the start, plays nothing.
    pub fn replay(mut self, times: u64) -> Self {
        self.replay = times;
        self
    }

    /// Its state. An icon with two states (a padlock, play and pause, a menu and its cross)
    /// moves to the one asked for; any other plays when it is turned on.
    pub fn on(mut self, on: bool) -> Self {
        self.on = Some(on);
        self
    }

    /// Plays over and over: for something that is going on.
    pub fn looping(mut self, looping: bool) -> Self {
        self.looping = looping;
        self
    }

    /// Builds the icon.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let spec = data::spec(self.glyph);
        let shapes = &SHAPES[self.glyph as usize];
        let ink = self.color.unwrap_or(t.colors.text_body);
        let still = cx.reduced_motion();
        let side = self.size;
        // Whether the parts are held in the pose of the other state.
        let other = spec.alt_is.is_some_and(|alt| self.on == Some(alt));
        let turned_on = spec.alt_is.is_none() && self.on == Some(true);
        let plays = !still && (self.looping || self.hovered || self.replay > 0 || turned_on);
        // Under reduced motion a new state is a new element that fades over the old one.
        let play_key = if still {
            format!("{}:still-{other}", self.key)
        } else {
            format!(
                "{}:play-{}-{}{}{}",
                self.key,
                self.replay,
                u8::from(self.hovered),
                u8::from(self.looping),
                u8::from(turned_on),
            )
        };
        let mut body = el()
            .key(play_key)
            .size(side, side)
            .exit(Transition::fade(quick(t)));
        if still {
            body = body.enter(Transition::fade(quick(t)));
        }
        for (part, shape) in spec.parts.iter().zip(shapes) {
            let mut line = self.part(cx, part, shape, other, ink);
            if plays {
                line = self.play(line, part, spec.seconds);
            }
            body = body.child(line);
        }
        let out = el().key(self.key).size(side, side).shrink(0.0).child(body);
        match self.label {
            Some(label) => out.role(Role::Image).label(label),
            None => out.a11y_hidden(true),
        }
    }

    /// One stroke, held as its state has it.
    fn part<S: 'static>(
        &self,
        cx: &Cx,
        part: &Part,
        (shape, morphed): &(Arc<Path>, Option<Arc<Path>>),
        other: bool,
        ink: Color,
    ) -> El<S> {
        let side = self.size;
        let unit = side / 24.0;
        let pose: Pose = if other { part.alt } else { part.rest };
        let shape = match morphed {
            Some(m) if other => m,
            _ => shape,
        };
        let mut line = weft::path(Arc::clone(shape))
            .view_box(Rect::new(0.0, 0.0, 24.0, 24.0))
            .size(side, side)
            .absolute()
            .left(0.0)
            .top(0.0)
            .a11y_hidden(true)
            .path_stroke(ink, self.stroke)
            .stroke_cap(Cap::Round)
            .stroke_join(Join::Round)
            .transform_origin(pose.pivot.0 / 24.0, pose.pivot.1 / 24.0)
            .translate(pose.dx * unit, pose.dy * unit)
            .rotate(pose.turn)
            .scale_xy(pose.sx, pose.sy)
            .opacity(pose.opacity)
            .trim(0.0, pose.drawn)
            .animate(cx.theme().motion.spring_snappy);
        if part.fill {
            line = line.path_fill(ink);
        }
        if part.morph.is_some() {
            line = line.path_morph(1);
        }
        line
    }

    /// Gives a stroke its movement.
    fn play<S: 'static>(&self, line: El<S>, part: &Part, seconds: f32) -> El<S> {
        let unit = self.size / 24.0;
        let rest = if self.looping { LOOP_REST } else { 0.0 };
        let total = seconds * (1.0 + rest);
        let repeat = |m: Motion| {
            if self.looping {
                m.repeat(Repeat::Forever, false)
            } else {
                m
            }
        };
        if let Some((from, to)) = part.draw {
            // In a loop every stroke takes the same time, so that they keep their order.
            let length = if self.looping {
                total
            } else {
                (to - from) * seconds
            };
            let motion = repeat(Motion::ease(length).delay(from * seconds));
            return line.enter(Transition::new(motion).draw(0.0));
        }
        let Some(k) = part.key else { return line };
        line.effect(&KEYS)
            .effect_reach(self.size * 0.6)
            .effect_only_away()
            .shader_values([
                k.turn.to_radians(),
                k.dx * unit,
                k.dy * unit,
                k.sx,
                k.sy,
                k.fade,
                k.curve as u8 as f32,
                k.from / (1.0 + rest),
                k.to / (1.0 + rest),
                k.pivot.0 * unit,
                k.pivot.1 * unit,
            ])
            .enter(Transition::new(repeat(Motion::linear(total))).effect(1.0))
    }
}
