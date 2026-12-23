//! [`FlipCard`]: two sides of one card, turned by a press or by the app's value.

use std::rc::Rc;

use weft::motion::Motion;
use weft::{Act, Cursor, Cx, El, Key, Role, el};

use crate::look::{Handler, Press, Pressing};

/// A card with two sides. Whether the back is up is the app's: a press, Enter or Space asks to
/// turn it, and the side that is away is not there for assistive tools. The card is as large as
/// its front; the back fills the same box.
pub struct FlipCard<S> {
    key: Key,
    label: String,
    sides: [String; 2],
    front: El<S>,
    back: El<S>,
    turned: bool,
    on_flip: Option<Handler<S, bool>>,
}

impl<S: 'static> FlipCard<S> {
    /// A card named `label`, its two sides named `sides` (front, back) and drawn by `front` and
    /// `back`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        sides: [String; 2],
        front: El<S>,
        back: El<S>,
    ) -> FlipCard<S> {
        FlipCard {
            key: key.into(),
            label: label.into(),
            sides,
            front,
            back,
            turned: false,
            on_flip: None,
        }
    }

    /// Whether the back is up.
    pub fn turned(mut self, on: bool) -> Self {
        self.turned = on;
        self
    }

    /// Makes it turn by a press: `f` is told whether the back should now be up.
    pub fn on_flip(mut self, f: impl Fn(&mut S, &mut Act, bool) + 'static) -> Self {
        self.on_flip = Some(Rc::new(f));
        self
    }

    /// Builds the card.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let k = self.key.as_str().to_owned();
        let turned = self.turned;
        let [front_name, back_name] = self.sides;
        // The side that leaves is edge on before the other one starts out from the edge.
        let leave = Motion::ease_in_out(0.13);
        let arrive = Motion::ease(0.22).delay(0.13);
        let side = |key: String, away: bool, edge: f32, content: El<S>| {
            let mut side = el()
                .key(key)
                .rotate_y(if away { edge } else { 0.0 })
                .perspective(900.0)
                .animate(if away { leave } else { arrive })
                .a11y_hidden(away)
                .child(content);
            if away {
                side = side.ignore_pointer();
            }
            side
        };
        let front = side(format!("{k}:front"), turned, 90.0, self.front);
        let back = side(format!("{k}:back"), !turned, -90.0, self.back)
            .absolute()
            .left(0.0)
            .top(0.0)
            .w_full()
            .h_full();
        let mut card = el()
            .key(self.key)
            .role(Role::Group)
            .label(self.label)
            .value_text(if turned { back_name } else { front_name })
            .shrink(0.0)
            .radius(t.radii.large)
            .child(front)
            .child(back);
        if let Some(on) = self.on_flip {
            // It stays a group: what a button holds is not read out, and a side is to be read.
            card = card
                .focusable()
                .focus_ring(t.colors.focus_ring)
                .press(t, Press::Standard)
                .cursor(Cursor::Pointer)
                .on_press_with(move |s, a| on(s, a, !turned));
        }
        card
    }
}
