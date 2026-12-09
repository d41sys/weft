//! [`FlipFx`]: a card that turns over on a press to show its back.

use weft::{Color, Cursor, Cx, El, Key, Role, el};

use super::clock::{FxClock, ease_in_out, fill_parent, frames};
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
        from + (to - from) * ease_in_out(self.turn.progress(duration))
    }
}

/// A card that turns over on a press (Once UI's `FlipFx`): its front narrows to an edge, the
/// back opens out from it, and a shade crosses the face as it turns. Enter and Space turn it as
/// a press does; `auto_flip` turns it every so many seconds. The card is as big as its front;
/// the back is laid over the same box.
///
/// It asks for frames only while it turns. Under reduced motion it changes face at once.
pub struct FlipFx<S> {
    key: Key,
    label: String,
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
        let reduced = cx.reduced_motion();
        let angle = if reduced {
            if self.model.is_flipped() { 180.0 } else { 0.0 }
        } else {
            self.model.angle(self.duration)
        };
        let back_up = angle > 90.0;
        let turn = angle.to_radians();
        let narrow = turn.cos().abs().max(0.02);
        let rise = 1.0 + 0.04 * turn.sin();
        let shade = 0.35 * turn.sin();
        let k = self.key.as_str().to_owned();

        let front = el()
            .key(format!("{k}:front"))
            .opacity(if back_up { 0.0 } else { 1.0 })
            .child(self.front);
        let back = fill_parent()
            .key(format!("{k}:back"))
            .opacity(if back_up { 1.0 } else { 0.0 })
            .child(self.back);
        let mut face = el()
            .key(format!("{k}:face"))
            .scale_xy(narrow, rise)
            .child(front)
            .child(back);
        if shade > 0.01 {
            face = face.child(fill_parent().fill(Color::BLACK.with_alpha(shade)));
        }

        let mut card = el().key(self.key).label(self.label).child(face);
        let Some(get) = self.get else { return card };
        if self.pressable {
            card = card
                .role(Role::Button)
                .focusable()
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
        assert!(a < 180.0 && a > 90.0, "on its way back: {a}");
    }

    #[test]
    fn set_changes_face_without_a_turn() {
        let mut m = FlipModel::new();
        m.set(true);
        assert!(!m.is_turning());
        assert_eq!(m.angle(0.6), 180.0);
    }
}
