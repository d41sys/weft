//! Scrolling that glides: a view that eases to where it is going on a spring that keeps its
//! speed when the place changes, what the wheel does when it is set to glide, and the requests
//! to bring an element or a row to the middle of its view (`Act::scroll_center`).

use weft_base::{Point, Size};
use weft_platform::WheelDelta;

use super::RuntimeCore;
use super::scrolling::{finite_non_neg, finite_or_zero};
use crate::el::{Key, Mods, WheelEvent};
use crate::motion::MAX_STEP;
use crate::scroll::{GLIDE_NEAR, Glide, LINE, NOTCH, WheelSettings, spring_step};
use crate::trace::Why;

/// Something a request asked to have in the middle of its view, until it is there.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Centre {
    /// The element with this key.
    Element(Key),
    /// Row `.1` of the list with this key: it is asked for again while it is not built, as
    /// its place moves when the rows before it are measured.
    Row(Key, usize),
}

impl RuntimeCore {
    // ---- What the wheel does ----

    /// How the wheel scrolls: how far a notch goes and whether it glides (`WheelSettings`).
    pub fn set_wheel(&mut self, settings: WheelSettings) {
        self.wheel_settings = settings;
    }

    /// How the wheel scrolls now.
    pub fn wheel_settings(&self) -> WheelSettings {
        self.wheel_settings
    }

    /// How far a notch of the wheel moves the content, in logical px: what the app set, else
    /// what the system says (its lines to a notch), else 120.
    pub fn notch_px(&self) -> f32 {
        self.wheel_settings
            .notch
            .filter(|n| n.is_finite() && *n > 0.0)
            .or_else(|| {
                self.sys
                    .settings
                    .wheel_lines
                    .filter(|lines| lines.is_finite() && *lines > 0.0)
                    .map(|lines| lines * LINE as f32)
                    .filter(|px| px.is_finite() && *px > 0.0)
            })
            .unwrap_or(NOTCH)
    }

    /// The wheel or trackpad scrolled at `(x, y)` by `(dx, dy)` logical px, as the system
    /// reports it: positive `dy` moves the content down. See `wheel_with`.
    pub fn wheel(&mut self, x: f32, y: f32, dx: f32, dy: f32) -> bool {
        self.wheel_with(
            Point::new(x, y),
            WheelDelta::Pixels(dx, dy),
            Mods::default(),
        )
    }

    /// The wheel scrolled at `at` with `mods` held, by `delta`: notches are as far as
    /// `notch_px` says, and glide when `WheelSettings::glide` is on (a trackpad is not glided,
    /// it is smooth already). First, going out from the deepest element under the point, the
    /// first one that claims the wheel for these modifiers (`El::claims_wheel`) gets it. Else,
    /// going out the same way, the first one with `on_wheel` that has no claim gets it, and the
    /// first scroll view that can move that way scrolls. True when one did.
    pub fn wheel_with(&mut self, at: Point, delta: WheelDelta, mods: Mods) -> bool {
        self.note(Why::Input);
        self.ensure_layout();
        let (raw_dx, raw_dy) = delta.px(self.notch_px());
        let dx = if raw_dx.is_finite() { raw_dx } else { 0.0 };
        let dy = if raw_dy.is_finite() { raw_dy } else { 0.0 };
        let smooth =
            self.wheel_settings.glide && !self.reduced && matches!(delta, WheelDelta::Notches(..));
        let path = self.path_at(at);
        self.tip_hide();
        let claimed = path.iter().rev().copied().find(|&i| {
            let p = &self.nodes[i].props;
            p.on_wheel.is_some() && p.wheel_claim.as_ref().is_some_and(|claim| claim(mods))
        });
        for &i in claimed
            .iter()
            .chain(path.iter().rev().filter(|_| claimed.is_none()))
        {
            let p = &self.nodes[i].props;
            let handler = p
                .on_wheel
                .clone()
                .filter(|_| claimed.is_some() || p.wheel_claim.is_none());
            if let Some(handler) = handler {
                self.pointer = Some(at);
                let r = self.on_screen(i);
                let ev = WheelEvent {
                    dx,
                    dy,
                    mods,
                    at: Point::new(at.x - r.x, at.y - r.y),
                    size: Size::new(r.w, r.h),
                };
                self.act(|s, a| handler(s, a, ev));
                self.settle_focus();
                return true;
            }
            if self.zoom_wheel(i, dx, dy) {
                self.pointer = Some(at);
                self.settle_focus();
                return true;
            }
            if self.nodes[i].scroll.is_some() && self.wheel_scroll(i, dx, dy, smooth) {
                self.pointer = Some(at);
                self.after_scroll();
                self.settle_focus();
                return true;
            }
        }
        false
    }

    // ---- Gliding ----

    /// Sends the view `si` gliding to `(x, y)`, held to its content. A view that is gliding
    /// keeps the speed it has. Under reduced motion the view goes there at once.
    pub(super) fn glide_to(&mut self, si: usize, x: f64, y: f64) {
        if self.reduced {
            self.set_offset(si, x, y);
            return;
        }
        let Some(sc) = self.nodes[si].scroll.as_deref_mut() else {
            return;
        };
        let max_x = finite_non_neg(sc.max_x);
        let max_y = finite_non_neg(sc.max_y);
        let cur_x = finite_or_zero(sc.x).clamp(0.0, max_x);
        let cur_y = finite_or_zero(sc.y).clamp(0.0, max_y);
        let to = (
            if x.is_finite() { x } else { cur_x }.clamp(0.0, max_x),
            if y.is_finite() { y } else { cur_y }.clamp(0.0, max_y),
        );
        let vel = sc.glide.map_or((0.0, 0.0), |g| {
            (finite_or_zero(g.vel.0), finite_or_zero(g.vel.1))
        });
        let near = (to.0 - cur_x).abs() < GLIDE_NEAR && (to.1 - cur_y).abs() < GLIDE_NEAR;
        sc.glide = if near && vel == (0.0, 0.0) {
            None
        } else {
            Some(Glide { to, vel })
        };
        self.glides |= sc.glide.is_some();
    }

    /// Moves every gliding view `seconds` along its spring.
    pub(super) fn step_glides(&mut self, seconds: f32) {
        if !seconds.is_finite() || seconds <= 0.0 {
            return;
        }
        if !self.glides && self.centres.is_empty() {
            return;
        }
        self.update_centres();
        let stiffness = self.theme.motion.spring_gentle.stiffness;
        let omega = (stiffness.is_finite() && stiffness > 0.0).then(|| f64::from(stiffness).sqrt());
        let dt = f64::from(seconds.min(MAX_STEP));
        let mut moved = false;
        let mut any = false;
        for si in 0..self.nodes.len() {
            let Some(sc) = self.nodes[si].scroll.as_deref_mut() else {
                continue;
            };
            let Some(g) = sc.glide else {
                continue;
            };
            let max_x = finite_non_neg(sc.max_x);
            let max_y = finite_non_neg(sc.max_y);
            let cur_x = finite_or_zero(sc.x).clamp(0.0, max_x);
            let cur_y = finite_or_zero(sc.y).clamp(0.0, max_y);
            // The content may have become shorter than the place it was going to.
            let to = (
                if g.to.0.is_finite() { g.to.0 } else { cur_x }.clamp(0.0, max_x),
                if g.to.1.is_finite() { g.to.1 } else { cur_y }.clamp(0.0, max_y),
            );
            let (x, y, done, next_vel) = if let Some(omega) = omega {
                let (nx, vx) = spring_step(cur_x, finite_or_zero(g.vel.0), to.0, omega, dt);
                let (ny, vy) = spring_step(cur_y, finite_or_zero(g.vel.1), to.1, omega, dt);
                if nx.is_finite() && ny.is_finite() && vx.is_finite() && vy.is_finite() {
                    let done = (nx, ny) == to;
                    (nx, ny, done, (vx, vy))
                } else {
                    (to.0, to.1, true, (0.0, 0.0))
                }
            } else {
                (to.0, to.1, true, (0.0, 0.0))
            };
            sc.glide = (!done).then_some(Glide { to, vel: next_vel });
            any |= !done;
            self.gliding = true;
            moved |= self.set_offset(si, x, y);
            self.gliding = false;
        }
        self.glides = any || !self.centres.is_empty();
        if moved {
            self.after_scroll();
        }
    }

    /// Whether any view is gliding, or something is waiting to be centred.
    pub(super) fn is_gliding(&self) -> bool {
        self.glides || !self.centres.is_empty()
    }

    /// Stops the glide of the view at or around the element with this key, where it is, and
    /// forgets what was to be centred.
    pub(super) fn stop_glide(&mut self, key: &Key) {
        self.centres.clear();
        if let Some(si) = self
            .find_key(key.as_str())
            .and_then(|i| self.scroller_at_or_above(i))
            && let Some(sc) = self.nodes[si].scroll.as_deref_mut()
        {
            sc.glide = None;
        }
        self.glides = self
            .nodes
            .iter()
            .any(|n| n.scroll.as_deref().is_some_and(|s| s.glide.is_some()));
    }

    // ---- Centring ----

    /// Asks for `what` to be glided to the middle of its view.
    pub(super) fn request_centre(&mut self, what: Centre) {
        self.request_scroll(super::scrolling::ReqKind::Centre(what));
    }

    /// Starts to bring `what` to the middle of its view, once there is a layout with it.
    pub(super) fn start_centre(&mut self, what: Centre) {
        self.centres.retain(|c| *c != what);
        self.centres.push(what);
        self.update_centres();
        self.glides |= !self.centres.is_empty();
    }

    /// Aims the glides at where what is to be centred is now, and drops what has got a place that
    /// will not move.
    fn update_centres(&mut self) {
        for c in std::mem::take(&mut self.centres) {
            let Some((si, x, y, exact)) = self.centre_target(&c) else {
                continue;
            };
            self.glide_to(si, x, y);
            if !exact {
                self.centres.push(c);
            }
        }
    }

    /// The view that shows `what`, the offset that puts it in the middle, and whether that place
    /// is where it is for good (it is not for a row that is not built: its place is guessed
    /// from the heights the list has).
    fn centre_target(&self, what: &Centre) -> Option<(usize, f64, f64, bool)> {
        match what {
            Centre::Element(key) => {
                let i = self.find_key(key.as_str())?;
                let si = self.scroller_at_or_above(self.frame_parent(i)?)?;
                let props = self.nodes[si].props.scroll;
                let sc = self.nodes[si].scroll.as_deref()?;
                let (cx, cy) = self.content_pos(i, si);
                let r = self.nodes[i].rect;
                let x = if props.x {
                    cx + f64::from(r.w) / 2.0 - f64::from(sc.view.0) / 2.0
                } else {
                    sc.x
                };
                let y = if props.y {
                    cy + f64::from(r.h) / 2.0 - f64::from(sc.view.1) / 2.0
                } else {
                    sc.y
                };
                Some((si, x, y, true))
            }
            Centre::Row(key, row) => {
                let li = self
                    .find_key(key.as_str())
                    .filter(|&i| self.nodes[i].list.is_some())?;
                let si = self.scroller_at_or_above(li)?;
                let count = self.nodes[li].props.list.as_ref().map_or(0, |s| s.count);
                if count == 0 {
                    return None;
                }
                let row = (*row).min(count - 1);
                let st = self.nodes[li].list.as_deref()?;
                let built = st.child_of(row).map(|k| self.nodes[li].children[k]);
                let top = self.stack_origin(li, si) + st.heights.offset(row);
                let h = built.map_or_else(
                    || st.heights.height(row),
                    |c| f64::from(self.nodes[c].rect.h),
                );
                let sc = self.nodes[si].scroll.as_deref()?;
                let y = top + h / 2.0 - f64::from(sc.view.1) / 2.0;
                Some((si, sc.x, y, built.is_some()))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::scroll::{Glide, NOTCH, WheelSettings};
    use crate::{Cx, El, Runtime, SystemSettings, col, el};

    fn glide_runtime() -> Runtime<()> {
        fn view(_: &(), _: &Cx) -> El<()> {
            col()
                .key("s")
                .size(200.0, 100.0)
                .scroll_y()
                .child(el().size(200.0, 600.0))
        }
        let mut rt = Runtime::new((), view, (400.0, 300.0), 1.0, false);
        rt.frame();
        rt
    }

    #[test]
    fn notch_px_rejects_non_finite_and_non_positive_values() {
        let mut rt = glide_runtime();
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 0.0, -40.0] {
            rt.set_wheel(WheelSettings {
                notch: Some(bad),
                glide: true,
            });
            assert_eq!(rt.notch_px(), NOTCH, "bad notch {bad} must fall back");
        }
        rt.set_wheel(WheelSettings {
            notch: None,
            glide: true,
        });
        for bad_lines in [
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            0.0,
            -3.0,
            f32::MAX,
        ] {
            rt.set_system(SystemSettings {
                wheel_lines: Some(bad_lines),
                ..Default::default()
            });
            assert_eq!(
                rt.notch_px(),
                NOTCH,
                "bad wheel_lines {bad_lines} must fall back"
            );
        }
    }

    #[test]
    fn step_glides_ignores_non_positive_and_non_finite_dt() {
        let mut rt = glide_runtime();
        let si = rt.core.find_key("s").expect("scroller");
        rt.core.glide_to(si, 0.0, 200.0);
        assert!(rt.core.is_gliding());

        for bad_dt in [
            -1.0,
            -0.016,
            0.0,
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
        ] {
            rt.core.step_glides(bad_dt);
            let sc = rt.core.nodes[si].scroll.as_deref().unwrap();
            assert_eq!(sc.y, 0.0, "offset must not move on bad dt {bad_dt}");
            let g = sc.glide.expect("glide must stay intact");
            assert!(g.to.1.is_finite() && g.vel.1.is_finite());
        }

        for _ in 0..300 {
            if !rt.core.is_gliding() {
                break;
            }
            rt.core.step_glides(1.0 / 60.0);
        }
        assert!(!rt.core.is_gliding(), "glide settles to 0 Hz idle");
        assert_eq!(rt.scroll_offset("s"), Some((0.0, 200.0)));
    }

    #[test]
    fn step_glides_settles_cleanly_on_invalid_stiffness_or_poisoned_glide() {
        for bad_stiffness in [
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            0.0,
            -50.0,
            f32::MAX,
        ] {
            let mut rt = glide_runtime();
            rt.core.theme.motion.spring_gentle.stiffness = bad_stiffness;
            let si = rt.core.find_key("s").expect("scroller");
            rt.core.glide_to(si, 0.0, 150.0);
            assert!(rt.core.is_gliding());
            rt.core.step_glides(1.0 / 60.0);
            assert!(
                !rt.core.is_gliding(),
                "stiffness {bad_stiffness} must settle to 0 Hz idle"
            );
            let sc = rt.core.nodes[si].scroll.as_deref().unwrap();
            assert!(sc.glide.is_none());
            assert_eq!(sc.y, 150.0);
        }

        // Non-finite glide_to never writes NaN into sc.glide, and poisoned g.to stays at cur_y.
        let mut rt = glide_runtime();
        let si = rt.core.find_key("s").expect("scroller");
        rt.core.glide_to(si, f64::NAN, f64::NAN);
        assert!(!rt.core.is_gliding());
        assert!(rt.core.nodes[si].scroll.as_deref().unwrap().glide.is_none());

        rt.core.nodes[si].scroll.as_deref_mut().unwrap().glide = Some(Glide {
            to: (f64::NAN, f64::NAN),
            vel: (f64::NAN, f64::INFINITY),
        });
        rt.core.glides = true;
        rt.core.step_glides(1.0 / 60.0);
        assert!(!rt.core.is_gliding());
        assert_eq!(rt.scroll_offset("s"), Some((0.0, 0.0)));
    }
}
