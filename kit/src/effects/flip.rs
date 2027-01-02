//! [`FlipFx`]: a card that turns over on a press to show its back.

use weft::{Align, Color, Cursor, Cx, El, Key, Role, el};

use super::clock::{FxClock, fill_parent, frames};
use crate::look::{Press, Pressing};

/// Whether a [`FlipFx`] shows its back, and the turn under way. Keep one in the state and bind
/// the card to it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FlipModel {
    flipped: bool,
    turn: FxClock,
}

impl FlipModel {
    /// Shows the front.
    pub fn new() -> FlipModel {
        FlipModel::default()
    }

    /// Whether it shows (or is turning to) the back.
    pub fn is_flipped(&self) -> bool {
        self.flipped
    }

    /// Turns it over.
    pub fn flip(&mut self) {
        self.flipped = !self.flipped;
        self.turn.start();
    }

    /// Shows the back (`true`) or the front at once, without a turn.
    pub fn set(&mut self, flipped: bool) {
        self.flipped = flipped;
        self.turn.stop();
    }

    /// Whether it is turning.
    pub fn is_turning(&self) -> bool {
        self.turn.is_running()
    }

    /// The angle it is at, in degrees: 0 for the front, 180 for the back, on its way between
    /// over a turn of `duration` seconds.
    pub fn angle(&self, duration: f32) -> f32 {
        let to = if self.flipped { 180.0 } else { 0.0 };
        if !self.turn.is_running() {
            return to;
        }
        let from = 180.0 - to;
        from + (to - from) * turn_ease(self.turn.progress(duration))
    }
}

/// A card that turns over on a press, in space: its front swings away to an edge, the back comes
/// round from it and swings a touch past before it settles.
/// The side turning away darkens and a band of light crosses the face as it turns. Enter and Space turn it as
/// a press does; `auto_flip` turns it every so many seconds. The card is as big as its front;
/// the back is laid over the same box. The side that is away is not there for assistive tools.
///
/// It asks for frames only while it turns. Under reduced motion it changes face at once.
pub struct FlipFx<S> {
    key: Key,
    label: String,
    sides: Option<[String; 2]>,
    front: El<S>,
    back: El<S>,
    model: FlipModel,
    get: Option<fn(&mut S) -> &mut FlipModel>,
    duration: f32,
    auto: Option<f32>,
    pressable: bool,
}

impl<S: 'static> FlipFx<S> {
    /// A card named `label` for assistive tools, with `front` and `back` faces.
    pub fn new(key: impl Into<Key>, label: impl Into<String>, front: El<S>, back: El<S>) -> Self {
        FlipFx {
            key: key.into(),
            label: label.into(),
            sides: None,
            front,
            back,
            model: FlipModel::new(),
            get: None,
            duration: 0.6,
            auto: None,
            pressable: true,
        }
    }

    /// Shows and turns the model `get` finds in the state. Unbound, it shows its front.
    pub fn bind(mut self, model: &FlipModel, get: fn(&mut S) -> &mut FlipModel) -> Self {
        self.model = *model;
        self.get = Some(get);
        self
    }

    /// What assistive tools call its two sides: they hear which one is up.
    pub fn sides(mut self, front: impl Into<String>, back: impl Into<String>) -> Self {
        self.sides = Some([front.into(), back.into()]);
        self
    }

    /// Seconds a turn takes (default `0.6`).
    pub fn duration(mut self, seconds: f32) -> Self {
        self.duration = seconds.clamp(0.1, 5.0);
        self
    }

    /// Turns it over by itself every `seconds`.
    pub fn auto_flip(mut self, seconds: f32) -> Self {
        self.auto = Some(seconds.max(0.5));
        self
    }

    /// Whether a press turns it (default `true`); `false` leaves the turning to the app.
    pub fn pressable(mut self, on: bool) -> Self {
        self.pressable = on;
        self
    }

    /// Builds the card.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let reduced = cx.reduced_motion();
        let angle = if reduced {
            if self.model.is_flipped() { 180.0 } else { 0.0 }
        } else {
            self.model.angle(self.duration)
        };
        let back_up = angle > 90.0;
        let turn = angle.to_radians();
        // How far it is from lying flat: 0 face on, 1 edge on.
        let lift = turn.sin().abs();
        let radius = t.radii.large;
        let k = self.key.as_str().to_owned();

        let front = el()
            .key(format!("{k}:front"))
            .opacity(if back_up { 0.0 } else { 1.0 })
            .a11y_hidden(back_up)
            .disabled(back_up)
            .child(self.front);
        let back = fill_parent()
            .key(format!("{k}:back"))
            .opacity(if back_up { 1.0 } else { 0.0 })
            .a11y_hidden(!back_up)
            .disabled(!back_up)
            .child(self.back);
        // The side that is not up takes no press.
        let (front, back) = if back_up {
            (front.ignore_pointer(), back)
        } else {
            (front, back.ignore_pointer())
        };
        let mut face = el()
            .key(format!("{k}:face"))
            .align_self(Align::Center)
            .rotate_y(if back_up { angle - 180.0 } else { angle })
            .perspective(900.0)
            .child(front)
            .child(back);
        if lift > 0.01 {
            // The side turning away darkens: the end of the front as it goes, the start of the
            // back as it comes.
            let deep = Color::BLACK.with_alpha(0.34 * lift);
            let near = Color::BLACK.with_alpha(0.04 * lift);
            let (start, end) = if back_up { (deep, near) } else { (near, deep) };
            face = face.child(
                fill_parent()
                    .radius(radius)
                    .linear_gradient(90.0, [(0.0, start), (1.0, end)]),
            );
            // A band of light crosses the face with the turn.
            let mid = -0.15 + (angle / 180.0).clamp(0.0, 1.0) * 1.3;
            let at = |f: f32| f.clamp(0.0, 1.0);
            face = face.child(fill_parent().radius(radius).linear_gradient(
                105.0,
                [
                    (0.0, Color::TRANSPARENT),
                    (at(mid - 0.22), Color::TRANSPARENT),
                    (at(mid), Color::WHITE.with_alpha(0.3 * lift)),
                    (at(mid + 0.22), Color::TRANSPARENT),
                    (1.0, Color::TRANSPARENT),
                ],
            ));
        }

        let mut card = el()
            .key(self.key)
            // A group, not a button: what a button holds is not read out, and a side is to be.
            .role(Role::Group)
            .label(self.label)
            .align_self(Align::Center)
            .child(face);
        if let Some([front, back]) = self.sides {
            card = card.value_text(if self.model.is_flipped() { back } else { front });
        }
        let Some(get) = self.get else { return card };
        if self.pressable {
            card = card
                .focusable()
                .focus_ring(t.colors.focus_ring)
                .press(cx.theme(), Press::Standard)
                .cursor(Cursor::Pointer)
                .on_press_with(move |s, _| turn_over(get(s), reduced));
        }
        if let Some(every) = self.auto
            && !self.model.is_turning()
        {
            card = card.on_visible_interval_with(every, move |s, _| turn_over(get(s), reduced));
        }
        let duration = self.duration;
        frames(card, cx, self.model.is_turning(), move |s, dt| {
            get(s).turn.advance(dt, Some(duration));
        })
    }
}

/// How far through a turn it is at `p` (`0.0..=1.0` of its time): it leans back a touch before
/// it goes, and swings a touch past the face before it settles, as a card turned by hand does.
fn turn_ease(p: f32) -> f32 {
    const BACK: f32 = 1.2;
    let p = p.clamp(0.0, 1.0) * 2.0;
    if p < 1.0 {
        p * p * ((BACK + 1.0) * p - BACK) / 2.0
    } else {
        let q = p - 2.0;
        (q * q * ((BACK + 1.0) * q + BACK) + 2.0) / 2.0
    }
}

/// Turns `m` over, at once when motion is reduced (no turn is left waiting for frames).
fn turn_over(m: &mut FlipModel, reduced: bool) {
    if reduced {
        m.set(!m.is_flipped());
    } else {
        m.flip();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flip_turns_half_round_and_back_again() {
        let mut m = FlipModel::new();
        assert_eq!(m.angle(1.0), 0.0);
        m.flip();
        assert!(m.is_flipped() && m.is_turning());
        assert_eq!(m.angle(1.0), 0.0, "the turn starts at the front");
        m.turn.advance(0.5, Some(1.0));
        assert!((m.angle(1.0) - 90.0).abs() < 1e-3, "edge on half way");
        m.turn.advance(0.6, Some(1.0));
        assert!(!m.is_turning());
        assert_eq!(m.angle(1.0), 180.0);
        m.flip();
        m.turn.advance(0.25, Some(1.0));
        let a = m.angle(1.0);
        assert!(
            a > 90.0 && a < 195.0,
            "on its way back, a lean past the face at most: {a}"
        );
    }

    #[test]
    fn set_changes_face_without_a_turn() {
        let mut m = FlipModel::new();
        m.set(true);
        assert!(!m.is_turning());
        assert_eq!(m.angle(0.6), 180.0);
    }
}
