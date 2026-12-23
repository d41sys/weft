//! [`PullCord`]: a cord that is pulled to switch something, and swings when let go.

use std::rc::Rc;

use weft::motion::Motion;
use weft::{Act, Cursor, Cx, DragPhase, El, Key, Role, Transition, el};

use crate::look::Handler;

/// How far a cord has to be pulled to switch, and how far it gives.
const SWITCHES: f32 = 28.0;
const GIVES: f32 = 48.0;

/// How far a [`PullCord`] is pulled and how often it has been let go. Keep one in the state.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CordModel {
    pull: f32,
    swings: u64,
    held: bool,
}

/// A cord with a bead: pull it down and let go, or press it, to switch something on or off.
pub struct PullCord<S> {
    key: Key,
    label: String,
    on: bool,
    model: CordModel,
    get: fn(&mut S) -> &mut CordModel,
    length: f32,
    on_toggle: Option<Handler<S, bool>>,
}

impl<S: 'static> PullCord<S> {
    /// A cord named `label` that shows `on`, with the model `get` finds and `model` is now.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        on: bool,
        model: &CordModel,
        get: fn(&mut S) -> &mut CordModel,
    ) -> PullCord<S> {
        PullCord {
            key: key.into(),
            label: label.into(),
            on,
            model: *model,
            get,
            length: 96.0,
            on_toggle: None,
        }
    }

    /// The length of the cord at rest in px (96 unless set).
    pub fn length(mut self, px: f32) -> Self {
        if px.is_finite() {
            self.length = px.clamp(24.0, 2000.0);
        }
        self
    }

    /// Runs when it is pulled or pressed, with what it should now be.
    pub fn on_toggle(mut self, f: impl Fn(&mut S, &mut Act, bool) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }

    /// Builds the cord.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();
        let (get, on, m) = (self.get, self.on, self.model);
        let bead = 22.0;
        let width = 56.0;
        let pull = if m.pull.is_finite() { m.pull } else { 0.0 };
        let long = self.length + pull;
        let height = self.length + GIVES + bead + 8.0;

        let mut line = el()
            .absolute()
            .left(width * 0.5 - 1.0)
            .top(0.0)
            .size(2.0, long)
            .fill(c.line_strong);
        let mut knob = el()
            .absolute()
            .left((width - bead) * 0.5)
            .top(0.0)
            .translate(0.0, long - 2.0)
            .size(bead, bead)
            .radius(bead * 0.5)
            .fill(if on { c.accent } else { c.raised })
            .border(1.0, if on { c.accent } else { c.line_strong })
            .shadows([weft::Shadow::new(
                0.0,
                2.0,
                6.0,
                0.0,
                weft::Color::BLACK.with_alpha(0.18),
            )]);
        // Under the pointer it goes with it; let go, it springs back.
        let spring = if m.held {
            Motion::ease(0.0)
        } else {
            Motion::spring_bouncy(0.35, 0.45)
        };
        line = line.animate(spring);
        knob = knob.animate(spring);
        let mut cord = el()
            .key(format!("{k}:cord:{}", m.swings))
            .absolute()
            .left(0.0)
            .top(0.0)
            .size(width, self.length + bead)
            .transform_origin(0.5, 0.0)
            .child(line)
            .child(knob);
        if m.swings > 0 {
            let way = if m.swings % 2 == 0 { -1.0 } else { 1.0 };
            cord = cord.enter(Transition::new(Motion::spring_bouncy(0.7, 0.75)).turn(9.0 * way));
        }

        let on_toggle = self.on_toggle;
        let drag_toggle = on_toggle.clone();
        el().key(self.key)
            .role(Role::Switch)
            .label(self.label)
            .checked(on)
            .size(width, height)
            .shrink(0.0)
            .radius(t.radii.medium)
            .focusable()
            .focus_ring(c.focus_ring)
            .cursor(Cursor::Pointer)
            .on_press_with(move |s, a| {
                let m = get(s);
                m.swings += 1;
                if let Some(f) = &on_toggle {
                    f(s, a, !on);
                }
            })
            .on_drag_with(move |s, a, ev| {
                let dy = if ev.dy.is_finite() { ev.dy } else { 0.0 };
                if dy.abs() > 4.0 {
                    a.cancel_press();
                }
                let m = get(s);
                match ev.phase {
                    DragPhase::Start => m.held = true,
                    DragPhase::Move => m.pull = dy.clamp(0.0, GIVES),
                    DragPhase::End => {
                        m.held = false;
                        m.pull = 0.0;
                        if dy > 4.0 {
                            m.swings += 1;
                        }
                        if dy >= SWITCHES
                            && let Some(f) = &drag_toggle
                        {
                            f(s, a, !on);
                        }
                    }
                }
            })
            .child(
                el().absolute()
                    .left(width * 0.5 - 8.0)
                    .top(0.0)
                    .size(16.0, 4.0)
                    .radius(2.0)
                    .fill(c.line_strong),
            )
            .child(cord)
    }
}
