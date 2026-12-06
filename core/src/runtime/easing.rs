//! Heights that ease (`El::ease_height`): an element whose content grows takes the new height over
//! a motion, and everything that is laid out after it, and the end of a list that sticks to it,
//! follow it frame by frame.
//!
//! The layout is told how tall such an element is while it eases (a fixed height, which its
//! content overflows and is clipped to), so what it asks for is read from where its children
//! end. Once it is at rest it has no height of its own again, and the layout measures it.

use super::RuntimeCore;
use crate::motion::{Grow, MAX_STEP};

/// A height is the same as another within this many px.
const SAME: f32 = 0.01;

/// A layout is made again, for a height that was held back, at most this many times in a row.
pub(super) const RELAYOUTS: usize = 3;

impl RuntimeCore {
    /// Where the children of node `i` end, as a height of the node: what it asks for when it
    /// is held to another.
    fn content_height(&self, i: usize) -> f32 {
        let n = &self.nodes[i];
        let top = n.rect.y + n.border[0] + n.padding[0];
        let bottom = n
            .children
            .iter()
            .map(|&c| &self.nodes[c])
            .filter(|c| !c.leaving && c.props.overlay.is_none() && !c.props.absolute)
            .map(|c| c.rect.bottom() + c.props.margin.bottom)
            .filter(|b| b.is_finite())
            .fold(top, f32::max);
        let raw = bottom - n.rect.y + n.padding[2] + n.border[2];
        let mut h = if raw.is_finite() { raw.max(0.0) } else { 0.0 };
        let min_h = n
            .props
            .min_h
            .filter(|v| v.is_finite())
            .map_or(0.0, |v| v.max(0.0));
        h = h.max(min_h);
        if let Some(max_h) = n.props.max_h.filter(|v| v.is_finite()) {
            h = h.min(max_h.max(min_h));
        }
        h
    }

    /// After a layout: notes the height each easing element asks for, and starts it moving to
    /// it from the height it has. True when the elements are to be placed again because of it:
    /// one that begins to be held back, or ends being held, or has a height other than the one
    /// it was given.
    pub(super) fn ease_heights(&mut self) -> bool {
        let reduced = self.reduced;
        let mut again = false;
        let mut growing = false;
        for i in 0..self.nodes.len() {
            let n = &self.nodes[i];
            let Some(motion) = n.props.ease_height else {
                continue;
            };
            if n.leaving || n.props.overlay.is_some() || n.props.text.is_some() {
                continue;
            }
            let (width, laid) = (n.rect.w, n.rect.h);
            let held = n.ease.as_deref().is_some_and(|e| e.forced);
            if !width.is_finite() || !laid.is_finite() {
                if let Some(e) = self.nodes[i].ease.as_deref_mut() {
                    e.snap(0.0);
                    e.forced = false;
                }
                again |= held;
                continue;
            }
            let natural = if held {
                self.content_height(i)
            } else {
                laid.max(0.0)
            };
            if !natural.is_finite() {
                if let Some(e) = self.nodes[i].ease.as_deref_mut() {
                    e.snap(laid.max(0.0));
                    e.forced = false;
                }
                again |= held;
                continue;
            }
            let e = self.nodes[i]
                .ease
                .get_or_insert_with(|| Box::new(Grow::at(natural, width)));
            if !e.value().is_finite()
                || !e.target().is_finite()
                || !e.width.is_finite()
                || (e.width - width).abs() > 0.5
            {
                e.snap(natural);
                e.width = width;
            } else if (natural - e.target()).abs() > SAME {
                e.go(natural, motion, reduced);
            }
            if !e.value().is_finite() || !e.target().is_finite() {
                e.snap(natural);
            }
            let want = e.running() || (e.value() - e.target()).abs() > SAME;
            e.forced = want;
            growing |= want;
            again |= if want {
                !held || (laid - e.value()).abs() > SAME
            } else {
                held
            };
        }
        self.growing = growing;
        again
    }

    /// Takes the heights that ease to where they are going, as reduced motion asks.
    pub(super) fn finish_eases(&mut self) {
        let mut any = false;
        for n in &mut self.nodes {
            if let Some(e) = n.ease.as_deref_mut().filter(|e| e.forced) {
                let to = e.target();
                e.snap(if to.is_finite() { to.max(0.0) } else { 0.0 });
                any = true;
            }
        }
        if any {
            self.layout_stale = true;
            self.list = None;
        }
    }

    /// Moves the heights that ease `seconds` on. True when any was moving: the nodes are to be
    /// placed again.
    pub(super) fn step_eases(&mut self, seconds: f32) -> bool {
        if !seconds.is_finite() || seconds <= 0.0 {
            return false;
        }
        let dt = seconds.min(MAX_STEP);
        let mut moved = false;
        for n in &mut self.nodes {
            if let Some(e) = n.ease.as_deref_mut().filter(|e| e.forced) {
                e.step(dt);
                moved = true;
            }
        }
        if moved {
            self.layout_stale = true;
            self.list = None;
        }
        moved
    }
}

#[cfg(test)]
mod tests {
    use crate::motion::Motion;
    use crate::{Cx, El, Runtime, col, el};

    struct Ui {
        lines: usize,
    }

    fn view(s: &Ui, _: &Cx) -> El<Ui> {
        let mut box_el = col().key("msg").ease_height(Motion::ease(0.3));
        for i in 0..s.lines {
            box_el = box_el.child(el().key(format!("l{i}")).h(20.0).shrink(0.0));
        }
        col().child(box_el)
    }

    fn msg_index(rt: &Runtime<Ui>) -> usize {
        rt.core
            .nodes
            .iter()
            .position(|n| n.props.key.as_ref().is_some_and(|k| k.as_str() == "msg"))
            .expect("msg node")
    }

    #[test]
    fn step_eases_ignores_non_finite_and_non_positive_dt() {
        let mut rt = Runtime::new(Ui { lines: 2 }, view, (300.0, 400.0), 1.0, false);
        rt.frame();
        rt.update(|s, _| s.lines = 5);
        rt.frame();
        assert!(rt.is_animating());

        let idx = msg_index(&rt);
        let before = rt.core.nodes[idx].ease.as_deref().unwrap().value();
        rt.core.layout_stale = false;

        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.0, -0.016] {
            assert!(!rt.core.step_eases(bad), "dt={bad} must return false");
            assert!(!rt.core.layout_stale, "dt={bad} must not dirty layout");
            let val = rt.core.nodes[idx].ease.as_deref().unwrap().value();
            assert!(val.is_finite() && val == before, "dt={bad} corrupted value");
        }
    }

    #[test]
    fn content_height_sanitizes_non_finite_and_clamps_min_max() {
        let mut rt = Runtime::new(Ui { lines: 4 }, view, (300.0, 400.0), 1.0, false);
        rt.frame();
        let idx = msg_index(&rt);

        // Normal max_h clamp (4 * 20 = 80 -> clamped to 50).
        rt.core.nodes[idx].props.min_h = Some(10.0);
        rt.core.nodes[idx].props.max_h = Some(50.0);
        assert_eq!(rt.core.content_height(idx), 50.0);

        // Inverted max_h < min_h does not panic and respects min_h.
        rt.core.nodes[idx].props.min_h = Some(90.0);
        rt.core.nodes[idx].props.max_h = Some(50.0);
        assert_eq!(rt.core.content_height(idx), 90.0);

        // Non-finite min_h / max_h are ignored; negative min_h clamped to 0.
        rt.core.nodes[idx].props.min_h = Some(-20.0);
        rt.core.nodes[idx].props.max_h = Some(f32::NAN);
        assert_eq!(rt.core.content_height(idx), 80.0);
        rt.core.nodes[idx].props.min_h = Some(f32::INFINITY);
        rt.core.nodes[idx].props.max_h = Some(f32::NEG_INFINITY);
        assert_eq!(rt.core.content_height(idx), 80.0);

        // Non-finite node rect sanitizes raw height to 0.0 (then applies min_h).
        rt.core.nodes[idx].props.min_h = Some(12.0);
        rt.core.nodes[idx].props.max_h = None;
        rt.core.nodes[idx].rect.y = f32::NAN;
        assert_eq!(rt.core.content_height(idx), 12.0);
    }

    #[test]
    fn ease_heights_handles_non_finite_without_sticking_growing() {
        let mut rt = Runtime::new(Ui { lines: 2 }, view, (300.0, 400.0), 1.0, false);
        rt.frame();
        rt.update(|s, _| s.lines = 5);
        rt.frame();
        assert!(rt.core.growing);

        let idx = msg_index(&rt);
        // Non-finite laid height releases forced and clears growing (0 Hz idle).
        rt.core.nodes[idx].rect.h = f32::NAN;
        let again = rt.core.ease_heights();
        assert!(again, "was forced, so one relayout clears forced state");
        assert!(!rt.core.growing);
        assert!(!rt.core.nodes[idx].ease.as_deref().unwrap().forced);

        // A second pass with NaN width/height does not relayout or spin.
        rt.core.nodes[idx].rect.w = f32::INFINITY;
        assert!(!rt.core.ease_heights());
        assert!(!rt.core.growing);

        // Poisoned Grow value snaps cleanly to finite natural height and settles.
        rt.core.nodes[idx].rect.w = 300.0;
        rt.core.nodes[idx].rect.h = 40.0;
        if let Some(e) = rt.core.nodes[idx].ease.as_deref_mut() {
            e.snap(f32::INFINITY);
            e.forced = true;
        }
        let _ = rt.core.ease_heights();
        assert!(!rt.core.growing);
        let e = rt.core.nodes[idx].ease.as_deref().unwrap();
        assert!(!e.forced);
        assert!(e.value().is_finite());
    }
}
