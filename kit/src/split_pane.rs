//! Nestable ratio-based two-pane [`SplitPane`] along [`SplitAxis::Horizontal`] or
//! [`SplitAxis::Vertical`] with draggable divider and keyboard stepping.

use std::rc::Rc;

use weft::{Adjust, Cursor, Cx, DragEvent, El, Key, KeyEvent, Role, col, el, row};

use crate::containers::Grip;
use crate::look::{Handler, pressable};

/// Layout axis of a [`SplitPane`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SplitAxis {
    /// Side-by-side panes separated by a vertical divider.
    #[default]
    Horizontal,
    /// Top-and-bottom panes separated by a horizontal divider.
    Vertical,
}

/// Nestable two-pane flex split driven by a normalized ratio (`0.0..=1.0`).
///
/// Compose multiple [`SplitPane`]s recursively to build arbitrary binary split trees (`A | (B / C)`).
pub struct SplitPane<S> {
    key: Key,
    axis: SplitAxis,
    ratio: f32,
    min_ratio: f32,
    max_ratio: f32,
    step: f32,
    label: String,
    first: El<S>,
    second: El<S>,
    on_change: Option<Handler<S, f32>>,
}

impl<S: 'static> SplitPane<S> {
    /// Creates a split pane with `first` and `second` children at `ratio` (`0.0..=1.0`).
    pub fn new(key: impl Into<Key>, ratio: f32, first: El<S>, second: El<S>) -> SplitPane<S> {
        SplitPane {
            key: key.into(),
            axis: SplitAxis::Horizontal,
            ratio: ratio.clamp(0.05, 0.95),
            min_ratio: 0.15,
            max_ratio: 0.85,
            step: 0.04,
            label: "Resize panes".to_string(),
            first,
            second,
            on_change: None,
        }
    }

    /// Sets horizontal (side-by-side) or vertical (top-and-bottom) axis.
    pub fn axis(mut self, axis: SplitAxis) -> Self {
        self.axis = axis;
        self
    }

    /// Clamps allowed split ratios to `[min, max]`.
    pub fn bounds(mut self, min: f32, max: f32) -> Self {
        self.min_ratio = min.clamp(0.05, 0.9);
        self.max_ratio = max.clamp(self.min_ratio, 0.95);
        self
    }

    /// Sets accessible separator label.
    pub fn label(mut self, words: impl Into<String>) -> Self {
        self.label = words.into();
        self
    }

    /// Called with the next normalized ratio when dragged or adjusted via keyboard.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut weft::Act, f32) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the split pane element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let ratio = self.ratio.clamp(self.min_ratio, self.max_ratio);
        let (min_r, max_r, step) = (self.min_ratio, self.max_ratio, self.step);
        let axis = self.axis;

        let mut handle = match axis {
            SplitAxis::Horizontal => el()
                .w(8.0)
                .h_full()
                .shrink(0.0)
                .center()
                .cursor(Cursor::ResizeX)
                .child(el().w(1.0).h_full().fill(c.line))
                .child(el().absolute().center().child(Grip::vertical().build(cx))),
            SplitAxis::Vertical => el()
                .h(8.0)
                .w_full()
                .shrink(0.0)
                .center()
                .cursor(Cursor::ResizeY)
                .child(el().h(1.0).w_full().fill(c.line))
                .child(el().absolute().center().child(Grip::horizontal().build(cx))),
        }
        .key(format!("{}:divider", self.key))
        .role(Role::Slider)
        .label(self.label)
        .range(
            f64::from(ratio),
            f64::from(min_r),
            f64::from(max_r),
            f64::from(step),
        )
        .value_text(format!("{:.0}%", ratio * 100.0));

        if let Some(cb) = &self.on_change {
            let key_cb = Rc::clone(cb);
            let drag_cb = Rc::clone(cb);
            let adjust_cb = Rc::clone(cb);
            handle = handle
                .on_key_with(move |s, a, ev: &KeyEvent| {
                    if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt {
                        return false;
                    }
                    let delta = match (axis, ev.key.as_str()) {
                        (SplitAxis::Horizontal, "ArrowRight")
                        | (SplitAxis::Vertical, "ArrowDown") => step,
                        (SplitAxis::Horizontal, "ArrowLeft") | (SplitAxis::Vertical, "ArrowUp") => {
                            -step
                        }
                        (_, "Home") => min_r - ratio,
                        (_, "End") => max_r - ratio,
                        _ => return false,
                    };
                    key_cb(s, a, (ratio + delta).clamp(min_r, max_r));
                    true
                })
                .on_adjust_with(move |s, a, adjust: Adjust| {
                    let next = match adjust {
                        Adjust::Increment => ratio + step,
                        Adjust::Decrement => ratio - step,
                        Adjust::Set(v) if v.is_finite() => v as f32,
                        Adjust::Set(_) => return,
                    };
                    adjust_cb(s, a, next.clamp(min_r, max_r));
                })
                .on_drag_with(move |s, a, ev: DragEvent| {
                    let span = match axis {
                        SplitAxis::Horizontal => ev.size.w.max(200.0),
                        SplitAxis::Vertical => ev.size.h.max(200.0),
                    };
                    let delta = match axis {
                        SplitAxis::Horizontal => ev.at.x / span,
                        SplitAxis::Vertical => ev.at.y / span,
                    };
                    drag_cb(s, a, (ratio + delta * 0.15).clamp(min_r, max_r));
                });
        }
        let handle = pressable(t, handle, false);

        let first_box = col()
            .grow(ratio)
            .min_w(0.0)
            .min_h(0.0)
            .clip()
            .child(self.first);
        let second_box = col()
            .grow((1.0 - ratio).max(0.01))
            .min_w(0.0)
            .min_h(0.0)
            .clip()
            .child(self.second);

        match axis {
            SplitAxis::Horizontal => row()
                .key(self.key)
                .w_full()
                .h_full()
                .child(first_box)
                .child(handle)
                .child(second_box),
            SplitAxis::Vertical => col()
                .key(self.key)
                .w_full()
                .h_full()
                .child(first_box)
                .child(handle)
                .child(second_box),
        }
    }
}
