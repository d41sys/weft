//! A split view: two panes with a divider between them that is dragged, moved with the keys,
//! and put back by a double press. Supports both pixel-sized ([`Split::new`]) and nestable
//! ratio-based ([`Split::ratio`]) layouts along [`SplitAxis::Horizontal`] or [`SplitAxis::Vertical`].
//! Below a width ([`Split::collapse_below`]) the panes fold into tabs, one pane at a time.

use std::rc::Rc;

use weft::{Act, Adjust, Cursor, Cx, DragPhase, El, Key, KeyEvent, Role, col, el, row};

use crate::divider::Divider;
use crate::look::Handler;
use crate::tabs::Tabs;

/// Layout axis of a [`Split`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SplitAxis {
    /// Side-by-side panes separated by a vertical divider.
    #[default]
    Horizontal,
    /// Top-and-bottom panes separated by a horizontal divider.
    Vertical,
}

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
    /// The pane shown while the split is folded into tabs.
    pane: usize,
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
            pane: 0,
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

    /// The pane (0 or 1) shown while the split is folded into tabs.
    pub fn pane(&self) -> usize {
        self.pane
    }

    /// Shows pane `pane` (0 or 1) while the split is folded into tabs.
    pub fn set_pane(&mut self, pane: usize) {
        self.pane = pane.min(1);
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

enum SplitSizing<S> {
    Pixels {
        min_second: f32,
        model: SplitModel,
        get: Option<fn(&mut S) -> &mut SplitModel>,
    },
    Ratio {
        ratio: f32,
        min_ratio: f32,
        max_ratio: f32,
        step: f32,
        on_change: Option<Handler<S, f32>>,
    },
}

/// Two panes and a divider. In pixel mode ([`Split::new`]), the first pane has the size the
/// [`SplitModel`] says and the second takes what is left (at least `min_second`). In ratio mode
/// ([`Split::ratio`]), panes flex by a normalized `0.0..=1.0` ratio and can be nested recursively
/// into binary split trees (`A | (B / C)`). The divider takes focus (`Role::Splitter`): arrow keys
/// step it, Home and End go to the ends of its range, Enter and double press reset it, and
/// assistive tools can increment, decrement, or set its value.
///
/// With [`Split::collapse_below`], a split narrower than a width (the window's, or the one given
/// to [`Split::width_hint`]) shows one pane at a time under a strip of two tabs named after the
/// panes. The pane shown is the bound model's
/// ([`SplitModel::pane`]), or the one given to [`Split::pane`].
/// Visual style of the divider seam between a [`Split`]'s two panes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SplitStyle {
    /// 10 px gap with a centered pill grip (default).
    #[default]
    Handle,
    /// Zero-gap 1 px crisp hairline rule with an overlapping 9 px grab zone.
    Hairline,
    /// Completely flush edge-to-edge panes (0 px gap) with an invisible 9 px grab seam that
    /// reveals a 2 px accent rule on hover or drag.
    Flush,
    /// Slim 4 px recessed track bar with a subtle centered rule, highlighted on hover or drag.
    Bar,
    /// 10 px gap that stays visually clean at rest and reveals the pill grip on hover or focus.
    Ghost,
}

impl SplitStyle {
    /// Hit-target thickness along the split axis, in logical px.
    fn hit_thickness(self) -> f32 {
        match self {
            SplitStyle::Handle | SplitStyle::Ghost => 10.0,
            SplitStyle::Hairline | SplitStyle::Flush => 9.0,
            SplitStyle::Bar => 4.0,
        }
    }
}

/// The axis along which [`Split::ratio`] lays out its panes.
pub struct Split<S> {
    key: Key,
    label: String,
    first: El<S>,
    second: El<S>,
    vertical: bool,
    style: SplitStyle,
    sizing: SplitSizing<S>,
    collapse: Option<Collapse<S>>,
    width_hint: Option<f32>,
    size_second: bool,
}

/// How a split folds into tabs.
struct Collapse<S> {
    below: f32,
    names: [String; 2],
    pane: Option<usize>,
    on_pane: Option<Handler<S, usize>>,
}

/// Whether a split `width` px wide that folds below `below` px is folded.
pub(crate) fn folds(width: f32, below: f32) -> bool {
    width < below
}

impl<S: 'static> Split<S> {
    /// Panes side by side with pixel sizing. `label` names the divider for tools.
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
            style: SplitStyle::Handle,
            collapse: None,
            width_hint: None,
            sizing: SplitSizing::Pixels {
                min_second: 0.0,
                model: SplitModel::new(240.0),
                get: None,
            },
            size_second: false,
        }
    }

    /// Nestable ratio-based split (`0.0..=1.0`) along [`SplitAxis::Horizontal`] (default) or
    /// [`SplitAxis::Vertical`] via [`Self::axis`].
    pub fn ratio(key: impl Into<Key>, ratio: f32, first: El<S>, second: El<S>) -> Split<S> {
        Split {
            key: key.into(),
            label: "Resize panes".to_string(),
            first,
            second,
            vertical: false,
            style: SplitStyle::Handle,
            collapse: None,
            width_hint: None,
            sizing: SplitSizing::Ratio {
                ratio: ratio.clamp(0.05, 0.95),
                min_ratio: 0.15,
                max_ratio: 0.85,
                step: 0.04,
                on_change: None,
            },
            size_second: false,
        }
    }

    /// Sets the visual style of the divider seam ([`SplitStyle::Handle`] by default).
    /// Use [`SplitStyle::Hairline`] or [`SplitStyle::Flush`] for zero-gap IDE/workspace panes.
    pub fn style(mut self, style: SplitStyle) -> Self {
        self.style = style;
        self
    }

    /// Panes one above the other, the divider between them a horizontal line.
    pub fn stacked(mut self) -> Self {
        self.vertical = true;
        self
    }

    /// Sets horizontal (side-by-side) or vertical (top-and-bottom) axis.
    pub fn axis(mut self, axis: SplitAxis) -> Self {
        self.vertical = matches!(axis, SplitAxis::Vertical);
        self
    }

    /// Sets the accessible divider label.
    pub fn label(mut self, words: impl Into<String>) -> Self {
        self.label = words.into();
        self
    }

    /// The model sizes the second pane and the first takes what is left (pixel mode): an
    /// inspector at the end of a row, or a panel at the bottom. The divider and its keys move
    /// the same way on the screen; `min_second` then holds for the first pane.
    pub fn size_second(mut self, on: bool) -> Self {
        self.size_second = on;
        self
    }

    /// Sets the minimum size in pixels for the second pane (pixel mode).
    pub fn min_second(mut self, px: f32) -> Self {
        if let SplitSizing::Pixels { min_second, .. } = &mut self.sizing {
            *min_second = px;
        }
        self
    }

    /// Clamps allowed split ratios to `[min, max]` (ratio mode).
    pub fn bounds(mut self, min: f32, max: f32) -> Self {
        if let SplitSizing::Ratio {
            min_ratio,
            max_ratio,
            ..
        } = &mut self.sizing
        {
            *min_ratio = min.clamp(0.05, 0.9);
            *max_ratio = max.clamp(*min_ratio, 0.95);
        }
        self
    }

    /// The split shows and changes the model `get` finds in the state (pixel mode).
    pub fn bind(mut self, model: &SplitModel, get: fn(&mut S) -> &mut SplitModel) -> Self {
        if let SplitSizing::Pixels {
            model: slot,
            get: getter,
            ..
        } = &mut self.sizing
        {
            *slot = *model;
            *getter = Some(get);
        }
        self
    }

    /// Called with the next normalized ratio when dragged or adjusted via keyboard (ratio mode).
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, f32) + 'static) -> Self {
        if let SplitSizing::Ratio { on_change, .. } = &mut self.sizing {
            *on_change = Some(Rc::new(f));
        }
        self
    }

    /// Below `width` px the split shows one pane at a time under two tabs named `first` and
    /// `second`.
    pub fn collapse_below(
        mut self,
        width: f32,
        first: impl Into<String>,
        second: impl Into<String>,
    ) -> Self {
        let (pane, on_pane) = self
            .collapse
            .take()
            .map_or((None, None), |c| (c.pane, c.on_pane));
        self.collapse = Some(Collapse {
            below: width,
            names: [first.into(), second.into()],
            pane,
            on_pane,
        });
        self
    }

    /// The pane (0 or 1) shown while folded, for a split with no bound model (ratio mode).
    pub fn pane(mut self, pane: usize) -> Self {
        if let Some(c) = &mut self.collapse {
            c.pane = Some(pane.min(1));
        }
        self
    }

    /// Runs with the pane (0 or 1) a tab opened while folded, after a bound model has it.
    pub fn on_pane(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        if let Some(c) = &mut self.collapse {
            c.on_pane = Some(Rc::new(f));
        }
        self
    }

    /// The width the split has, in logical px, for [`Split::collapse_below`]: the window's by
    /// default.
    pub fn width_hint(mut self, px: f32) -> Self {
        self.width_hint = Some(px);
        self
    }

    /// Builds the split view element.
    pub fn build(mut self, cx: &Cx) -> El<S> {
        if let Some(collapse) = self.collapse.take()
            && folds(
                crate::breakpoint::Layout::of_hint(cx, self.width_hint).width(),
                collapse.below,
            )
        {
            return self.build_tabs(cx, collapse);
        }
        let t = cx.theme();
        let key = self.key.as_str().to_string();
        let stacked = self.vertical;
        let divider_key = format!("{key}:divider");
        let focused = cx.is_focused(&divider_key);

        match self.sizing {
            SplitSizing::Pixels {
                min_second,
                model: m,
                get,
            } => {
                let size = if m.size.is_finite() {
                    m.size.clamp(m.min, m.max)
                } else if m.default.is_finite() {
                    m.default.clamp(m.min, m.max)
                } else {
                    m.min
                };
                let flip = self.size_second;
                let (sized, rest) = if flip {
                    (self.second, self.first)
                } else {
                    (self.first, self.second)
                };
                let sized = if stacked {
                    sized.h(size).grow(0.0).shrink(1.0).min_h(m.min).clip()
                } else {
                    sized.w(size).grow(0.0).shrink(1.0).min_w(m.min).clip()
                };
                // The rest takes what the sized pane leaves, whatever its own content would
                // ask for: from nothing, never past the split.
                let rest = if stacked {
                    rest.h(0.0).grow(1.0).shrink(1.0).min_h(min_second).clip()
                } else {
                    rest.w(0.0).grow(1.0).shrink(1.0).min_w(min_second).clip()
                };
                let (first, second) = if flip { (rest, sized) } else { (sized, rest) };

                let active = m.is_dragging() || focused;
                let mut bar = divider_shell(
                    t,
                    divider_key,
                    self.label,
                    stacked,
                    self.style,
                    active,
                    (
                        f64::from(size),
                        f64::from(m.min),
                        f64::from(m.max.min(1.0e6)),
                        16.0,
                    ),
                );
                if let Some(get) = get {
                    bar = bar
                        .on_drag_with(move |s, _, ev| {
                            // The first pane is on the right in a split laid out right to left, and
                            // grows as the divider goes left; a sized second pane grows as the
                            // divider goes back.
                            let at = if stacked {
                                ev.at.y
                            } else if ev.rtl {
                                -ev.at.x
                            } else {
                                ev.at.x
                            };
                            let at = if flip { -at } else { at };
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
                            let (less, more) = if flip { (more, less) } else { (less, more) };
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
            SplitSizing::Ratio {
                ratio,
                min_ratio,
                max_ratio,
                step,
                on_change,
            } => {
                let ratio = if ratio.is_finite() {
                    ratio.clamp(min_ratio, max_ratio)
                } else {
                    0.5_f32.clamp(min_ratio, max_ratio)
                };
                let (vw, vh) = cx.size();
                let span = if stacked {
                    vh
                } else {
                    self.width_hint.unwrap_or(vw)
                }
                .max(100.0);
                let hit_half = self.style.hit_thickness() * 0.5;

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

                let mut bar = divider_shell(
                    t,
                    divider_key,
                    self.label,
                    stacked,
                    self.style,
                    focused,
                    (
                        f64::from(ratio),
                        f64::from(min_ratio),
                        f64::from(max_ratio),
                        f64::from(step),
                    ),
                )
                .value_text(format!("{:.0}%", ratio * 100.0));
                if let Some(cb) = on_change {
                    let drag_cb = Rc::clone(&cb);
                    let dbl_cb = Rc::clone(&cb);
                    let key_cb = Rc::clone(&cb);
                    let adj_cb = cb;
                    bar = bar
                        .on_drag_with(move |s, a, ev| {
                            if ev.phase != DragPhase::Move {
                                return;
                            }
                            let delta_px = if stacked {
                                ev.at.y - hit_half
                            } else if ev.rtl {
                                hit_half - ev.at.x
                            } else {
                                ev.at.x - hit_half
                            };
                            let next = (ratio + delta_px / span).clamp(min_ratio, max_ratio);
                            drag_cb(s, a, next);
                        })
                        .on_double_click_with(move |s, a| {
                            dbl_cb(s, a, 0.5_f32.clamp(min_ratio, max_ratio));
                        })
                        .on_key_with(move |s, a, ev: &KeyEvent| {
                            let m = ev.mods;
                            if m.cmd || m.ctrl || m.alt {
                                return false;
                            }
                            let (less, more) = if stacked {
                                ("ArrowUp", "ArrowDown")
                            } else if a.rtl() {
                                ("ArrowRight", "ArrowLeft")
                            } else {
                                ("ArrowLeft", "ArrowRight")
                            };
                            let jump = if m.shift { step * 2.5 } else { step };
                            let next = match ev.key.as_str() {
                                k if k == less => (ratio - jump).clamp(min_ratio, max_ratio),
                                k if k == more => (ratio + jump).clamp(min_ratio, max_ratio),
                                "Home" => min_ratio,
                                "End" => max_ratio,
                                "Enter" => 0.5_f32.clamp(min_ratio, max_ratio),
                                _ => return false,
                            };
                            key_cb(s, a, next);
                            true
                        })
                        .on_adjust_with(move |s, a, adjust| {
                            let next = match adjust {
                                Adjust::Increment => (ratio + step).clamp(min_ratio, max_ratio),
                                Adjust::Decrement => (ratio - step).clamp(min_ratio, max_ratio),
                                Adjust::Set(v) => {
                                    if !v.is_finite() {
                                        return;
                                    }
                                    let v = v as f32;
                                    if !v.is_finite() {
                                        return;
                                    }
                                    v.clamp(min_ratio, max_ratio)
                                }
                            };
                            adj_cb(s, a, next);
                        });
                }

                // Hairline separator behind the centered pill grip for Handle ratio splits.
                let bar = if self.style == SplitStyle::Handle {
                    let line = if stacked {
                        Divider::horizontal().build(cx)
                    } else {
                        Divider::vertical().build(cx)
                    };
                    bar.child(el().absolute().w_full().h_full().center().child(line))
                } else {
                    bar
                };

                if stacked { col() } else { row() }
                    .key(self.key)
                    .w_full()
                    .h_full()
                    .child(first_box)
                    .child(bar)
                    .child(second_box)
            }
        }
    }
}

impl<S: 'static> Split<S> {
    /// The split folded: two tabs named after the panes and the open one under them.
    fn build_tabs(self, cx: &Cx, collapse: Collapse<S>) -> El<S> {
        let key = self.key.as_str().to_string();
        let tabs_key = format!("{key}:tabs");
        let get = match &self.sizing {
            SplitSizing::Pixels { get, .. } => *get,
            SplitSizing::Ratio { .. } => None,
        };
        let pane = match &self.sizing {
            SplitSizing::Pixels {
                model,
                get: Some(_),
                ..
            } => model.pane,
            _ => collapse.pane.unwrap_or(0),
        }
        .min(1);
        let open = collapse.names[pane].clone();
        let on_pane = collapse.on_pane;
        let strip = Tabs::new(tabs_key.clone(), self.label, collapse.names)
            .selected(pane)
            .on_select(move |s, a, i| {
                if let Some(get) = get {
                    get(s).set_pane(i);
                }
                if let Some(f) = &on_pane {
                    f(s, a, i);
                }
            })
            .build(cx);
        let content = if pane == 0 { self.first } else { self.second };
        col()
            .key(self.key)
            .w_full()
            .h_full()
            .child(strip)
            .child(Tabs::panel(tabs_key, open, content.grow(1.0)).grow(1.0))
    }
}

fn divider_shell<S>(
    t: &weft::Theme,
    divider_key: String,
    label: String,
    stacked: bool,
    style: SplitStyle,
    active: bool,
    range: (f64, f64, f64, f64),
) -> El<S> {
    let c = &t.colors;
    let hit = style.hit_thickness();
    let mut bar = el()
        .key(divider_key)
        .role(Role::Splitter)
        .label(label)
        .range(range.0, range.1, range.2, range.3)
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
    bar = if stacked { bar.h(hit) } else { bar.w(hit) };
    match style {
        SplitStyle::Handle => {
            // Clean centered pill handle with zero drag lag (no outer layout animation).
            let (gw, gh) = match (stacked, active) {
                (true, true) => (36.0, 4.0),
                (true, false) => (28.0, 3.0),
                (false, true) => (4.0, 36.0),
                (false, false) => (3.0, 28.0),
            };
            let grip = el()
                .size(gw, gh)
                .radius(t.radii.pill)
                .fill(if active { c.accent } else { c.line_strong })
                .hover_fill(c.text_muted)
                .animate(crate::look::quick(t));
            bar.child(grip)
        }
        SplitStyle::Hairline => {
            // 1 px layout footprint with 9 px overlapping hit band centered on the seam.
            bar = if stacked {
                bar.margin_xy(0.0, -4.0)
            } else {
                bar.margin_xy(-4.0, 0.0)
            }
            .z_index(2);
            let mut rule = el()
                .fill(if active { c.accent } else { c.line })
                .hover_fill(c.accent)
                .animate(crate::look::quick(t));
            rule = if stacked {
                rule.w_full().h(if active { 2.0 } else { 1.0 })
            } else {
                rule.h_full().w(if active { 2.0 } else { 1.0 })
            };
            bar.child(rule)
        }
        SplitStyle::Flush => {
            // 0 px layout footprint: panes touch edge-to-edge, seam reveals on hover/active.
            bar = if stacked {
                bar.margin_xy(0.0, -4.5)
            } else {
                bar.margin_xy(-4.5, 0.0)
            }
            .z_index(2);
            let mut rule = el()
                .fill(if active {
                    c.accent
                } else {
                    weft::Color::TRANSPARENT
                })
                .hover_fill(c.accent.with_alpha(0.75))
                .animate(crate::look::quick(t));
            rule = if stacked {
                rule.w_full().h(2.0)
            } else {
                rule.h_full().w(2.0)
            };
            bar.child(rule)
        }
        SplitStyle::Bar => {
            // 4 px recessed track bar with crisp centered rule.
            bar = bar
                .fill(if active {
                    c.accent.with_alpha(0.16)
                } else {
                    c.sunken
                })
                .hover_fill(c.accent.with_alpha(0.12))
                .animate(crate::look::quick(t));
            let mut rule = el()
                .fill(if active { c.accent } else { c.line })
                .hover_fill(c.accent)
                .animate(crate::look::quick(t));
            rule = if stacked {
                rule.w_full().h(1.0)
            } else {
                rule.h_full().w(1.0)
            };
            bar.child(rule)
        }
        SplitStyle::Ghost => {
            // Clean 10 px gap at rest; reveals a pill grip on hover or active focus.
            let (gw, gh) = match (stacked, active) {
                (true, true) => (36.0, 4.0),
                (true, false) => (28.0, 3.0),
                (false, true) => (4.0, 36.0),
                (false, false) => (3.0, 28.0),
            };
            let grip = el()
                .size(gw, gh)
                .radius(t.radii.pill)
                .fill(if active {
                    c.accent
                } else {
                    weft::Color::TRANSPARENT
                })
                .hover_fill(c.line_strong)
                .animate(crate::look::quick(t));
            bar.child(grip)
        }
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
    fn a_split_folds_only_below_its_width() {
        assert!(folds(599.0, 600.0));
        assert!(!folds(600.0, 600.0));
        let mut m = SplitModel::new(200.0);
        m.set_pane(5);
        assert_eq!(m.pane(), 1, "there are two panes");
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
