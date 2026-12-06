//! A split view: two panes with a divider between them that is dragged, moved with the keys,
//! and put back by a double press.

use weft::{Adjust, Cursor, Cx, DragPhase, El, Key, KeyEvent, Role, col, el, row};

/// What a split view needs the app to keep: how large the first pane is, the size it goes back
/// to, the range it moves in, and where on the divider the pointer took hold. Keep one in the
/// state and bind the split to it ([`Split::bind`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SplitModel {
    size: f32,
    default: f32,
    min: f32,
    max: f32,
    grab: Option<f32>,
}

/// What the divider tells the model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum SplitEvent {
    /// The pointer took hold, this far along the divider's own width (or height).
    Begin(f32),
    /// The pointer moved, this far along the divider's (moving) width.
    Drag(f32),
    End,
    /// A key or an assistive tool asked for this size.
    Resize(f32),
    /// A double press, or Enter.
    Reset,
}

impl SplitModel {
    /// A split whose first pane is `size` px, which is the size a double press goes back to.
    pub fn new(size: f32) -> SplitModel {
        SplitModel {
            size,
            default: size,
            min: 0.0,
            max: f32::MAX,
            grab: None,
        }
    }

    /// The least and most the first pane may be, in px. (The second pane's least is the
    /// split's own: `Split::min_second`.)
    pub fn range(mut self, min: f32, max: f32) -> SplitModel {
        self.min = min;
        self.max = max.max(min);
        self.size = self.size.clamp(self.min, self.max);
        self.default = self.default.clamp(self.min, self.max);
        self
    }

    /// Current size of the first pane in pixels.
    pub fn size(&self) -> f32 {
        self.size
    }

    /// Sets the first pane's size in pixels, clamped to the configured range.
    pub fn set_size(&mut self, size: f32) {
        if !size.is_finite() {
            return;
        }
        self.size = size.clamp(self.min, self.max);
    }

    /// Returns `true` while the divider is being dragged.
    pub fn is_dragging(&self) -> bool {
        self.grab.is_some()
    }

    pub(crate) fn apply(&mut self, ev: SplitEvent) {
        match ev {
            SplitEvent::Begin(at) => {
                if at.is_finite() {
                    self.grab = Some(at);
                }
            }
            SplitEvent::Drag(at) => {
                // The divider is where the pane's end is, so how far the pointer is from where
                // it took hold is how far the divider is to move.
                if !at.is_finite() {
                    return;
                }
                if let Some(grab) = self.grab {
                    let next = self.size + at - grab;
                    if next.is_finite() {
                        self.size = next.clamp(self.min, self.max);
                    }
                }
            }
            SplitEvent::End => self.grab = None,
            SplitEvent::Resize(to) => {
                if !to.is_finite() {
                    return;
                }
                self.size = to.clamp(self.min, self.max);
            }
            SplitEvent::Reset => self.size = self.default,
        }
    }
}

/// Two panes and a divider. The first has the size the model says; the second has what is left,
/// and at least `min_second`. The divider takes the focus: the arrow keys along the split move
/// it by 16 px (Shift: 64), Home and End go to the ends of its range, Enter and a double press
/// put it back, and a tool can increment, decrement or set it. It is a splitter for tools,
/// named `label`, with the pane's size as its value.
pub struct Split<S> {
    key: Key,
    label: String,
    first: El<S>,
    second: El<S>,
    vertical: bool,
    min_second: f32,
    model: SplitModel,
    get: Option<fn(&mut S) -> &mut SplitModel>,
}

impl<S: 'static> Split<S> {
    /// Panes side by side. `label` names the divider for tools.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        first: El<S>,
        second: El<S>,
    ) -> Split<S> {
        Split {
            key: key.into(),
            label: label.into(),
            first,
            second,
            vertical: false,
            min_second: 0.0,
            model: SplitModel::new(240.0),
            get: None,
        }
    }

    /// Panes one above the other, the divider between them a horizontal line.
    pub fn stacked(mut self) -> Self {
        self.vertical = true;
        self
    }

    /// Sets the minimum size in pixels for the second pane.
    pub fn min_second(mut self, px: f32) -> Self {
        self.min_second = px;
        self
    }

    /// The split shows and changes the model `get` finds in the state.
    pub fn bind(mut self, model: &SplitModel, get: fn(&mut S) -> &mut SplitModel) -> Self {
        self.model = *model;
        self.get = Some(get);
        self
    }

    /// Builds the split view element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let m = self.model;
        let stacked = self.vertical;
        let size = if m.size.is_finite() {
            m.size.clamp(m.min, m.max)
        } else if m.default.is_finite() {
            m.default.clamp(m.min, m.max)
        } else {
            m.min
        };

        let first = if stacked {
            self.first.h(size).grow(0.0).shrink(1.0).min_h(m.min).clip()
        } else {
            self.first.w(size).grow(0.0).shrink(1.0).min_w(m.min).clip()
        };
        let second = if stacked {
            self.second
                .grow(1.0)
                .shrink(0.0)
                .min_h(self.min_second)
                .clip()
        } else {
            self.second
                .grow(1.0)
                .shrink(0.0)
                .min_w(self.min_second)
                .clip()
        };

        let divider_key = format!("{key}:divider");
        let held = m.is_dragging();
        let focused = cx.is_focused(&divider_key);
        let active = held || focused;
        let mut bar = el()
            .key(divider_key)
            .role(Role::Splitter)
            .label(self.label)
            .range(
                f64::from(size),
                f64::from(m.min),
                f64::from(m.max.min(1.0e6)),
                16.0,
            )
            .vertical(!stacked)
            .shrink(0.0)
            .focusable()
            .focus_ring(weft::Color::TRANSPARENT)
            .center()
            .cursor(if stacked {
                Cursor::ResizeY
            } else {
                Cursor::ResizeX
            });
        bar = if stacked { bar.h(10.0) } else { bar.w(10.0) };
        // Clean centered pill handle with zero drag lag (no outer layout animation, no protruding hairline).
        let (gw, gh) = match (stacked, active) {
            (true, true) => (36.0, 4.0),
            (true, false) => (28.0, 3.0),
            (false, true) => (4.0, 36.0),
            (false, false) => (3.0, 28.0),
        };
        let grip = el()
            .size(gw, gh)
            .radius(2.0)
            .fill(if active { c.accent } else { c.line_strong })
            .hover_fill(c.text_muted)
            .animate(crate::look::quick(t));
        bar = bar.child(grip);
        if let Some(get) = self.get {
            bar = bar
                .on_drag_with(move |s, _, ev| {
                    // The first pane is on the right in a split laid out right to left, and
                    // grows as the divider goes left.
                    let at = if stacked {
                        ev.at.y
                    } else if ev.rtl {
                        -ev.at.x
                    } else {
                        ev.at.x
                    };
                    get(s).apply(match ev.phase {
                        DragPhase::Start => SplitEvent::Begin(at),
                        DragPhase::Move => SplitEvent::Drag(at),
                        DragPhase::End => SplitEvent::End,
                    });
                })
                .on_double_click_with(move |s, _| get(s).apply(SplitEvent::Reset))
                .on_key_with(move |s, a, ev: &KeyEvent| {
                    let model = *get(s);
                    let (less, more) = if stacked {
                        ("ArrowUp", "ArrowDown")
                    } else if a.rtl() {
                        ("ArrowRight", "ArrowLeft")
                    } else {
                        ("ArrowLeft", "ArrowRight")
                    };
                    let m = ev.mods;
                    if m.cmd || m.ctrl || m.alt {
                        return false;
                    }
                    let jump = if m.shift { 64.0 } else { 16.0 };
                    let ev = match ev.key.as_str() {
                        k if k == less => SplitEvent::Resize(model.size - jump),
                        k if k == more => SplitEvent::Resize(model.size + jump),
                        "Home" => SplitEvent::Resize(model.min),
                        "End" => SplitEvent::Resize(model.max),
                        "Enter" => SplitEvent::Reset,
                        _ => return false,
                    };
                    get(s).apply(ev);
                    true
                })
                .on_adjust_with(move |s, _, adjust| {
                    let size = get(s).size;
                    let to = match adjust {
                        Adjust::Increment => size + 16.0,
                        Adjust::Decrement => size - 16.0,
                        Adjust::Set(v) => {
                            if !v.is_finite() {
                                return;
                            }
                            let v = v as f32;
                            if !v.is_finite() {
                                return;
                            }
                            v
                        }
                    };
                    get(s).apply(SplitEvent::Resize(to));
                });
        }

        let mut out = if stacked { col() } else { row() }
            .key(self.key)
            .child(first)
            .child(bar)
            .child(second);
        out = if stacked { out.w_full() } else { out.h_full() };
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dragging_moves_the_size_by_how_far_the_pointer_went_and_stays_in_range() {
        let mut m = SplitModel::new(200.0).range(100.0, 300.0);
        m.apply(SplitEvent::Begin(4.0));
        m.apply(SplitEvent::Drag(34.0));
        assert_eq!(m.size(), 230.0);
        m.apply(SplitEvent::Drag(500.0));
        assert_eq!(m.size(), 300.0);
        m.apply(SplitEvent::End);
        m.apply(SplitEvent::Drag(0.0));
        assert_eq!(m.size(), 300.0, "moves with no button down change nothing");
    }

    #[test]
    fn a_reset_goes_back_to_the_first_size() {
        let mut m = SplitModel::new(200.0).range(100.0, 300.0);
        m.apply(SplitEvent::Resize(120.0));
        m.apply(SplitEvent::Reset);
        assert_eq!(m.size(), 200.0);
    }

    #[test]
    fn non_finite_events_never_corrupt_split_size() {
        let mut m = SplitModel::new(200.0).range(100.0, 300.0);
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            m.apply(SplitEvent::Resize(bad));
            assert_eq!(m.size(), 200.0);
            m.apply(SplitEvent::Begin(bad));
            assert!(!m.is_dragging());
        }
        m.apply(SplitEvent::Begin(10.0));
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            m.apply(SplitEvent::Drag(bad));
            assert_eq!(m.size(), 200.0);
        }
        m.apply(SplitEvent::End);
        assert_eq!(m.size(), 200.0);
    }
}
