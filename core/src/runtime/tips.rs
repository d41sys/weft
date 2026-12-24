//! Tooltips: the text of `El::tooltip` shows in a passive overlay after the pointer has rested
//! on the element for the delay of the theme, on a disabled element as on any other. While one
//! is up, and for `TIP_GRACE` after the pointer has left its element, the next element's shows
//! at once. The text wraps at the width the element names (`El::tooltip_max_width`),
//! `TIP_WIDTH` by default. A text that asks for it (`El::tooltip_when_cut`) shows itself whole
//! while its line is cut.

use super::RuntimeCore;
use crate::el::{RawEl, Role, text};
use crate::keep::NodeId;
use crate::motion::{Motion, Transition};
use crate::overlay::overlay;
use crate::place::{Cross, Placement, Side};

/// The key of the tooltip's overlay: there is one at a time.
const KEY: &str = "weft-tooltip";

/// The most a tooltip is wide when its element names no other width, in px.
pub(crate) const TIP_WIDTH: f32 = 280.0;

/// How long after the pointer leaves an element whose tooltip is up another element's tooltip
/// still shows with no wait, in seconds: the time it takes to cross the gap to a neighbour.
const TIP_GRACE: f64 = 0.3;

/// The element the pointer is on that has a tooltip.
pub(super) struct Tip {
    id: NodeId,
    /// The clock when the pointer came on it.
    since: f64,
    shown: bool,
    /// A press, a key or the wheel hid it: it stays hidden until the pointer leaves.
    dismissed: bool,
}

/// Sanitizes `Motion::tooltip_delay` so non-finite or negative delays do not spin `tip_delay`.
fn tip_wait(delay: f32) -> f64 {
    let d = f64::from(delay);
    if d.is_finite() { d.max(0.0) } else { 0.0 }
}

/// Sanitizes `El::tooltip_max_width`, falling back to `TIP_WIDTH` for non-positive or non-finite values.
fn tip_width(width: Option<f32>) -> f32 {
    match width {
        Some(w) if w.is_finite() && w > 0.0 => w,
        _ => TIP_WIDTH,
    }
}

impl RuntimeCore {
    /// What the tooltip of node `i` says: its own words, or the whole of a text that is cut.
    fn tip_words(&self, i: usize) -> Option<&str> {
        let n = &self.nodes[i];
        let cut =
            || n.props.tooltip_cut && n.text.as_ref().is_some_and(|laid_out| laid_out.truncated);
        n.props
            .tooltip
            .as_deref()
            .or_else(|| n.props.text.as_deref().filter(|_| cut()))
            .filter(|s| !s.trim().is_empty())
    }

    /// Whether node `i` has something for a tooltip to say.
    pub(super) fn has_tip_words(&self, i: usize) -> bool {
        self.tip_words(i).is_some()
    }

    /// Whether node `i` is not leaving and has non-empty tooltip text.
    fn has_live_tip(&self, i: usize) -> bool {
        !self.is_leaving(i) && self.has_tip_words(i)
    }

    /// Resolves `id` to a live, non-leaving node index with non-empty tooltip text.
    fn live_tip(&self, id: NodeId) -> Option<usize> {
        self.index_of(id).filter(|&i| self.has_live_tip(i))
    }

    /// The pointer is on the nodes of `path` (root first): starts the wait for the innermost
    /// one that has a tooltip, or ends the tooltip when there is none.
    pub(super) fn tip_follow(&mut self, path: &[usize]) {
        let target = path
            .iter()
            .rev()
            .copied()
            .find(|&i| self.has_live_tip(i))
            .map(|i| self.nodes[i].id);
        if self.tip.as_ref().map(|t| t.id) == target {
            return;
        }
        let was_shown = self.tip.as_ref().is_some_and(|t| t.shown);
        if was_shown {
            self.tip_left = Some(self.clock);
        }
        let warm = self.tip_left.is_some_and(|at| self.clock - at <= TIP_GRACE);
        self.tip = target.map(|id| Tip {
            id,
            since: self.clock,
            shown: warm,
            dismissed: false,
        });
        if was_shown || (warm && self.tip.is_some()) {
            self.state_changed();
        }
    }

    /// Hides the tooltip until the pointer has left the element and come back.
    pub(super) fn tip_hide(&mut self) {
        self.tip_left = None;
        let Some(t) = &mut self.tip else { return };
        t.dismissed = true;
        if std::mem::take(&mut t.shown) {
            self.state_changed();
        }
    }

    /// Shows the tooltip when the pointer has waited long enough.
    pub(super) fn tip_tick(&mut self) {
        let Some(id) = self.tip.as_ref().map(|t| t.id) else {
            return;
        };
        if self.live_tip(id).is_none() {
            let was_shown = self.tip.take().is_some_and(|t| t.shown);
            if was_shown {
                self.state_changed();
            }
            return;
        }
        let delay = tip_wait(self.theme.motion.tooltip_delay);
        let clock = self.clock;
        let Some(t) = &mut self.tip else { return };
        if !t.shown && !t.dismissed && clock - t.since >= delay {
            t.shown = true;
            self.state_changed();
        }
    }

    /// Seconds until the tooltip shows, when the pointer is waiting for one.
    pub(crate) fn tip_delay(&self) -> Option<f32> {
        let t = self
            .tip
            .as_ref()
            .filter(|t| !t.shown && !t.dismissed && self.live_tip(t.id).is_some())?;
        let left = tip_wait(self.theme.motion.tooltip_delay) - (self.clock - t.since);
        Some(left.max(0.0) as f32)
    }

    /// Whether a tooltip is on screen.
    pub fn tooltip_shown(&self) -> bool {
        self.tip
            .as_ref()
            .is_some_and(|t| t.shown && self.live_tip(t.id).is_some())
    }

    /// The overlay of the tooltip, when it is time for it.
    pub(super) fn tip_el(&self) -> Option<RawEl> {
        let t = self.tip.as_ref().filter(|t| t.shown)?;
        let i = self.live_tip(t.id)?;
        let words = self.tip_words(i)?.to_string();
        let width = tip_width(self.nodes[i].props.tooltip_w);
        let th = self.theme_at(i);
        let mut tip = overlay::<()>()
            .key(KEY)
            .passive()
            .role(Role::Tooltip)
            .label(words.clone())
            .anchor_rect(self.on_screen(i))
            .placement(
                Placement::default()
                    .side(Side::Bottom)
                    .cross(Cross::Center)
                    .gap(6.0),
            )
            .pad_xy(th.spacing.s3, th.spacing.s2)
            .fill(th.colors.text_strong)
            .radius(th.radii.small)
            .shadow(th.shadows.mid)
            .max_w(width)
            .child(text(words).font_size(th.text.tooltip).color(th.colors.page));
        if !self.reduced {
            // Reduced motion drops the fade; the delay before it shows is the same.
            let come = Transition::fade(Motion::ease(th.motion.fast));
            let go = Transition::fade(Motion::ease(th.motion.fast * 0.5));
            tip = tip.enter(come).exit(go);
        }
        Some(tip.into_raw())
    }
}
