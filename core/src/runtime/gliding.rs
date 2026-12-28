//! Scrolling that glides: a view that eases to where it is going on a spring that keeps its
//! speed when the place changes, what the wheel does when it is set to glide, and the requests
//! to bring an element or a row to the middle of its view (`Act::scroll_center`).

use weft_base::{Point, Size};
use weft_platform::WheelDelta;

use super::RuntimeCore;
use crate::el::{Key, Mods, WheelEvent};
use crate::motion::MAX_STEP;
use crate::scroll::{
    BOUNCE_OMEGA, GLIDE_NEAR, Glide, LINE, NOTCH, WheelSettings, snap_offset, spring_step,
};
use crate::trace::Why;

/// Something a request asked to have in the middle of its view, until it is there.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Centre {
    /// The element with this key.
    Element(Key),
    /// Row `.1` of the list with this key: it is asked for again while it is not built, as
    /// its place moves when the rows before it are measured.
    Row(Key, usize),
    /// The element with key `.2` inside row `.1` of the list with key `.0`: glides toward the
    /// row while it is not built, then aims at the child element once the row is built.
    RowElement(Key, usize, Key),
}

/// Where a [`Centre`] request currently aims a scroll view.
struct Target {
    si: usize,
    x: f64,
    y: f64,
    /// True once the resolved node itself is built (not an unbuilt row estimate).
    built: bool,
    /// Owning virtualized list, whose row height measurements can shift content offsets mid-glide.
    list: Option<usize>,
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
    /// keeps the speed it has. Under reduced motion the view goes there at once and returns
    /// whether its offset moved.
    pub(super) fn glide_to(&mut self, si: usize, x: f64, y: f64) -> bool {
        if self.reduced {
            self.gliding = true;
            let moved = self.set_offset(si, x, y);
            self.gliding = false;
            return moved;
        }
        let Some(sc) = self.nodes[si].scroll.as_deref_mut() else {
            return false;
        };
        // A place that is no number keeps the view where it is.
        let to = (
            if x.is_finite() { x } else { sc.x }.clamp(0.0, sc.max_x),
            if y.is_finite() { y } else { sc.y }.clamp(0.0, sc.max_y),
        );
        let vel = sc.glide.map_or((0.0, 0.0), |g| g.vel);
        let near = (to.0 - sc.x).abs() < GLIDE_NEAR && (to.1 - sc.y).abs() < GLIDE_NEAR;
        sc.glide = if near && vel == (0.0, 0.0) {
            None
        } else {
            Some(Glide { to, vel })
        };
        self.glides |= sc.glide.is_some();
        false
    }

    /// Moves every gliding, rubber-banding, or snap-settling view `seconds` along its spring.
    pub(super) fn step_glides(&mut self, seconds: f32) {
        if !self.glides && self.centres.is_empty() {
            return;
        }
        let mut moved = self.update_centres();
        let stiffness = self.theme.motion.spring_gentle.stiffness;
        let omega = (stiffness.is_finite() && stiffness > 0.0).then(|| f64::from(stiffness).sqrt());
        let dt = f64::from(seconds.min(MAX_STEP));
        let dt_f32 = seconds.min(MAX_STEP);
        let mut any = false;
        for k in 0..self.stateful.len() {
            let si = self.stateful[k];
            let props = self.nodes[si].props.scroll;
            let Some(sc) = self.nodes[si].scroll.as_deref_mut() else {
                continue;
            };
            // 1. Active glide spring.
            if let Some(g) = sc.glide {
                // The content may have become shorter than the place it was going to.
                let to = (g.to.0.min(sc.max_x), g.to.1.min(sc.max_y));
                // A spring with no stiffness to pull is there at once.
                let (x, y, done, next_vel) = if let Some(omega) = omega {
                    let (x, vx) = spring_step(sc.x, g.vel.0, to.0, omega, dt);
                    let (y, vy) = spring_step(sc.y, g.vel.1, to.1, omega, dt);
                    (x, y, (x, y) == to, (vx, vy))
                } else {
                    (to.0, to.1, true, (0.0, 0.0))
                };
                sc.glide = (!done).then_some(Glide { to, vel: next_vel });
                any |= !done;
                self.gliding = true;
                moved |= self.set_offset(si, x, y);
                self.gliding = false;
            }
            // 2. Rubber-band overscroll bounce-back.
            let mut ov_moved = false;
            let mut snap_target = None;
            if let Some(sc) = self.nodes[si].scroll.as_deref_mut() {
                if sc.overscroll != (0.0, 0.0) || sc.overscroll_vel != (0.0, 0.0) {
                    if self.reduced {
                        sc.overscroll = (0.0, 0.0);
                        sc.overscroll_vel = (0.0, 0.0);
                        sc.overscroll_hold = 0.0;
                        ov_moved = true;
                    } else if sc.overscroll_hold > 0.0 {
                        sc.overscroll_hold = (sc.overscroll_hold - dt_f32).max(0.0);
                        any = true;
                    } else {
                        let (ox, vx) = spring_step(
                            sc.overscroll.0,
                            sc.overscroll_vel.0,
                            0.0,
                            BOUNCE_OMEGA,
                            dt,
                        );
                        let (oy, vy) = spring_step(
                            sc.overscroll.1,
                            sc.overscroll_vel.1,
                            0.0,
                            BOUNCE_OMEGA,
                            dt,
                        );
                        sc.overscroll = (ox, oy);
                        sc.overscroll_vel = (vx, vy);
                        ov_moved = true;
                        any |= ox != 0.0 || oy != 0.0 || vx != 0.0 || vy != 0.0;
                    }
                }
                // 3. Scroll-snap settle timer.
                if sc.snap_hold > 0.0 {
                    sc.snap_hold = (sc.snap_hold - dt_f32).max(0.0);
                    if sc.snap_hold > 0.0 {
                        any = true;
                    } else if sc.overscroll == (0.0, 0.0) && sc.glide.is_none() {
                        let tx = snap_offset(sc.x, props.snap_x(), sc.max_x);
                        let ty = snap_offset(sc.y, props.snap_y(), sc.max_y);
                        if (tx - sc.x).abs() > 1e-6 || (ty - sc.y).abs() > 1e-6 {
                            snap_target = Some((tx, ty));
                        }
                    }
                }
            }
            if ov_moved {
                self.refresh_shift(si);
                self.list = None;
                moved = true;
            }
            if let Some((tx, ty)) = snap_target {
                moved |= self.glide_to(si, tx, ty);
                any |= self.nodes[si]
                    .scroll
                    .as_deref()
                    .is_some_and(|s| s.glide.is_some());
            }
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
        self.glides = self.stateful.iter().any(|&i| {
            self.nodes[i]
                .scroll
                .as_deref()
                .is_some_and(|s| s.glide.is_some() || s.has_physics())
        });
    }

    // ---- Centring ----

    /// Asks for `what` to be glided to the middle of its view.
    pub(super) fn request_centre(&mut self, what: Centre) {
        self.request_scroll(super::scrolling::ReqKind::Centre(what));
    }

    /// Starts to bring `what` to the middle of its view, once there is a layout with it.
    pub(super) fn start_centre(&mut self, what: Centre) {
        if let Some(t) = self.centre_target(&what) {
            let si = t.si;
            let mut kept = Vec::with_capacity(self.centres.len());
            for c in std::mem::take(&mut self.centres) {
                if c != what && self.centre_target(&c).is_none_or(|other| other.si != si) {
                    kept.push(c);
                }
            }
            self.centres = kept;
        } else {
            self.centres.retain(|c| *c != what);
        }
        self.centres.push(what);
        self.update_centres();
    }

    /// Aims the glides at where what is to be centred is now, and drops what has arrived or
    /// cannot be materialized. Returns true when reduced motion jumped a scroll offset.
    pub(super) fn update_centres(&mut self) -> bool {
        let mut jumped = false;
        for c in std::mem::take(&mut self.centres) {
            let Some(t) = self.centre_target(&c) else {
                continue;
            };
            let moved = self.glide_to(t.si, t.x, t.y);
            jumped |= moved;
            let gliding = self.nodes[t.si]
                .scroll
                .as_deref()
                .is_some_and(|s| s.glide.is_some());
            let keep = if t.built {
                t.list.is_some() && gliding
            } else {
                gliding
                    || moved
                    || t.list
                        .is_some_and(|li| self.wants_rows(li) || self.wants_more_rows(li))
                    || self.rows_pending
            };
            if keep {
                self.centres.push(c);
            }
        }
        self.glides = !self.centres.is_empty()
            || self.stateful.iter().any(|&i| {
                self.nodes[i]
                    .scroll
                    .as_deref()
                    .is_some_and(|s| s.glide.is_some() || s.has_physics())
            });
        jumped
    }

    /// The offset of scroll view `si` that puts node `i` in the middle along each axis `si`
    /// scrolls.
    fn element_centre(&self, i: usize, si: usize) -> Option<(f64, f64)> {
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
        Some((x, y))
    }

    /// The node with `key` inside the subtree rooted at `root`, skipping leaving subtrees.
    fn find_key_in(&self, root: usize, key: &str) -> Option<usize> {
        let mut stack = vec![root];
        while let Some(i) = stack.pop() {
            if self.nodes[i].leaving {
                continue;
            }
            if self.has_key(i, key) {
                return Some(i);
            }
            stack.extend(self.nodes[i].children.iter().rev().copied());
        }
        None
    }

    /// The view that shows `what`, the offset that puts it in the middle, and whether that place
    /// comes from a built node (it does not for a row that is not built: its place is guessed
    /// from the heights the list has).
    fn centre_target(&self, what: &Centre) -> Option<Target> {
        match what {
            Centre::Element(key) => {
                let i = self.find_key(key.as_str())?;
                let si = self.scroller_at_or_above(self.frame_parent(i)?)?;
                let (x, y) = self.element_centre(i, si)?;
                Some(Target {
                    si,
                    x,
                    y,
                    built: true,
                    list: None,
                })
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
                Some(Target {
                    si,
                    x: sc.x,
                    y,
                    built: built.is_some(),
                    list: Some(li),
                })
            }
            Centre::RowElement(list, row, target) => {
                let li = self
                    .find_key(list.as_str())
                    .filter(|&i| self.nodes[i].list.is_some())?;
                let si = self.scroller_at_or_above(li)?;
                let count = self.nodes[li].props.list.as_ref().map_or(0, |s| s.count);
                if *row >= count {
                    return None;
                }
                let st = self.nodes[li].list.as_deref()?;
                if let Some(k) = st.child_of(*row) {
                    let row_node = self.nodes[li].children[k];
                    let ti = self.find_key_in(row_node, target.as_str())?;
                    let (x, y) = self.element_centre(ti, si)?;
                    Some(Target {
                        si,
                        x,
                        y,
                        built: true,
                        list: Some(li),
                    })
                } else {
                    let top = self.stack_origin(li, si) + st.heights.offset(*row);
                    let h = st.heights.height(*row);
                    let sc = self.nodes[si].scroll.as_deref()?;
                    let y = top + h / 2.0 - f64::from(sc.view.1) / 2.0;
                    Some(Target {
                        si,
                        x: sc.x,
                        y,
                        built: false,
                        list: Some(li),
                    })
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::scroll::{NOTCH, WheelSettings};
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
    fn glides_settle_at_once_on_invalid_stiffness_or_no_number() {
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

        // A place that is no number starts no glide.
        let mut rt = glide_runtime();
        let si = rt.core.find_key("s").expect("scroller");
        rt.core.glide_to(si, f64::NAN, f64::NAN);
        assert!(!rt.core.is_gliding());
    }
}
