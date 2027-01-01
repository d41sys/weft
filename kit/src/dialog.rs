//! Dialogs, confirmation alerts, and edge-anchored sheets: a panel over a dimmed window that asks
//! for the person's attention, holds the focus until it is closed, and gives it back.

use std::rc::Rc;

use weft::motion::{Motion, Transition};
use weft::{
    Act, Adjust, Align, Builtin, Cross, Cursor, Cx, DragEvent, DragPhase, Edges, El, Key, KeyEvent,
    Mods, Placement, Rect, Role, Side, col, el, overlay, row, text,
};

use crate::button::{Button, ButtonVariant};
use crate::button::{ButtonSize, IconButton};
use crate::choice::Tone;
use crate::look::{
    Action, action_row, dialog_enter, dialog_exit, expand_spring, overlay_border, quick, scrim_for,
};

/// The edge of the window a sheet comes from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Edge {
    /// Leading (left) edge of the window.
    Left,
    /// Trailing (right) edge of the window.
    #[default]
    Right,
    /// Top edge of the window.
    Top,
    /// Bottom edge of the window.
    Bottom,
}

/// A dialog: a panel in the middle of the window, over a dim. Tab stays inside it, the focus
/// goes to `initial_focus` (or the first thing that can take it) and comes back when it is
/// closed, and a press outside or Escape runs `on_dismiss`. For tools it is a modal dialog
/// named by its title; its words (the title, the description, the close button's name, what
/// the children say) are the app's.
pub struct Dialog<S> {
    key: Key,
    title: String,
    description: Option<String>,
    close_label: Option<String>,
    width: f32,
    edge: Option<Edge>,
    grab_handle: bool,
    scroll_body: bool,
    stops: Option<Stops<S>>,
    children: Vec<El<S>>,
    footer: Option<El<S>>,
    initial_focus: Option<Key>,
    on_dismiss: Option<Action<S>>,
}

impl<S: 'static> Dialog<S> {
    /// Creates a modal dialog with the given key and title.
    pub fn new(key: impl Into<Key>, title: impl Into<String>) -> Dialog<S> {
        Dialog {
            key: key.into(),
            title: title.into(),
            description: None,
            close_label: None,
            width: 420.0,
            edge: None,
            grab_handle: false,
            scroll_body: false,
            stops: None,
            children: Vec::new(),
            footer: None,
            initial_focus: None,
            on_dismiss: None,
        }
    }

    /// Sets the descriptive text shown under the title.
    pub fn description(mut self, words: impl Into<String>) -> Self {
        self.description = Some(words.into());
        self
    }

    /// A close button in the corner, named `label`, that does what `on_dismiss` does.
    pub fn close_label(mut self, label: impl Into<String>) -> Self {
        self.close_label = Some(label.into());
        self
    }

    /// The panel's width in px (a sheet from the top or the bottom: its height).
    pub fn size(mut self, px: f32) -> Self {
        self.width = px;
        self
    }

    /// Appends a child element to the dialog body.
    pub fn child(mut self, child: El<S>) -> Self {
        self.children.push(child);
        self
    }

    /// Appends multiple child elements to the dialog body.
    pub fn children(mut self, children: impl IntoIterator<Item = El<S>>) -> Self {
        self.children.extend(children);
        self
    }

    /// Sets the key of the element that receives focus when the dialog opens.
    pub fn initial_focus(mut self, key: impl Into<Key>) -> Self {
        self.initial_focus = Some(key.into());
        self
    }

    /// Runs when a press lands outside the panel, on Escape, and on the close button.
    pub fn on_dismiss(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_dismiss = Some(Rc::new(f));
        self
    }

    /// The dialog is built as two overlays, the dim and the panel, one after the other: write
    /// both as children of the root, at the end.
    pub fn build(self, cx: &Cx) -> [El<S>; 2] {
        let t = cx.theme();
        let c = &t.colors;
        let (w, h) = cx.size();
        let key = self.key.as_str().to_string();
        let fade = Motion::ease(t.motion.normal);
        let stops = self
            .stops
            .filter(|_| self.edge == Some(Edge::Bottom))
            .map(|stops| stops.measured((h - 40.0).max(120.0)));
        // A sheet that goes away in the hand is let go: opened again it is at its stop.
        let on_dismiss = match (&stops, self.on_dismiss) {
            (Some(stops), Some(f)) => {
                let get = stops.get;
                let f: Action<S> = Rc::new(move |s, a| {
                    get(s).held = None;
                    f(s, a);
                });
                Some(f)
            }
            (_, f) => f,
        };
        let scroll_body = self.scroll_body || stops.is_some();

        let dim = overlay()
            .key(format!("{key}:scrim"))
            .passive()
            .placement(Placement::default().margin(0.0))
            .size(w, h)
            .fill(scrim_for(cx))
            .enter(Transition::fade(fade))
            .exit(Transition::fade(Motion::ease(t.motion.fast)));

        let mut title_stack = col().grow(1.0).gap(6.0).child(
            text(self.title.clone())
                .key(format!("{key}:title"))
                .role(Role::Heading)
                .font_size(t.text.lg.size)
                .weight(t.text.weight.semibold)
                .color(c.text_strong),
        );
        let described = self.description.clone();
        if let Some(d) = self.description {
            title_stack = title_stack.child(
                text(d)
                    .key(format!("{key}:description"))
                    .font_size(t.text.sm.size)
                    .color(c.text_muted),
            );
        }
        let mut head = row()
            .align(Align::Start)
            .gap(t.spacing.s3)
            .child(title_stack);
        if let (Some(label), Some(f)) = (&self.close_label, &on_dismiss) {
            let f = Rc::clone(f);
            head = head.child(
                IconButton::new(format!("{key}:close"), label.clone(), Builtin::Close)
                    .size(ButtonSize::XSmall)
                    .tone(Tone::Neutral)
                    .on_press(move |s, a| f(s, a))
                    .build(cx),
            );
        }
        let mut body = col().gap(t.spacing.s4);
        if scroll_body || self.footer.is_some() {
            body = body.w_full().h_full();
        }
        let handle = self.grab_handle || stops.is_some();
        if handle {
            // The strip takes the room over the head, so the whole of it is what a hand gets.
            let held = stops.as_ref().is_some_and(Measured::is_held);
            let bar = el()
                .key(format!("{key}:bar"))
                .size(48.0, 5.0)
                .radius(2.5)
                .shrink(0.0)
                .fill(if held { c.text_muted } else { c.line_strong })
                .animate(quick(t));
            let strip = row().w_full().h(t.spacing.s5).shrink(0.0).center();
            body = body.child(match &stops {
                None => strip.child(bar),
                Some(stops) => stops.grip(&key, strip, bar, &on_dismiss),
            });
        }
        if let Some(stops) = &stops {
            head = head.on_drag_from_press(stops.drag(false, &on_dismiss));
        }
        body = body.child(head);
        // What scrolls goes to the end of the panel: the room under it is the last of what
        // scrolls, not a strip that cuts it off.
        let to_end = scroll_body && self.footer.is_none();
        if scroll_body {
            body = body.child(
                col()
                    .w_full()
                    .grow(1.0)
                    .gap(t.spacing.s3)
                    .pad_edges(Edges {
                        bottom: if to_end { t.spacing.s5 } else { 0.0 },
                        ..Edges::all(0.0)
                    })
                    .scroll_y()
                    .children(self.children),
            );
        } else {
            body = body.children(self.children);
        }
        if let Some(foot) = self.footer {
            body = body.child(foot);
        }

        let sheet = self.edge;
        let border_col = overlay_border(t);
        let mut panel = overlay()
            .key(self.key.clone())
            .role(Role::Dialog)
            .label(self.title)
            .labelled_by(format!("{key}:title"))
            .modal()
            .pad_edges(Edges {
                top: if handle { 0.0 } else { t.spacing.s5 },
                bottom: if to_end { 0.0 } else { t.spacing.s5 },
                ..Edges::all(t.spacing.s5)
            })
            .fill(c.raised)
            .border(1.0, border_col)
            .child(body);
        if let Some(d) = described {
            panel = panel.describe(d).described_by(format!("{key}:description"));
        }
        panel = match sheet {
            None => panel
                .w(self.width)
                .max_w((w - 32.0).max(120.0))
                .radius(t.radii.large)
                .enter(dialog_enter(t))
                .exit(dialog_exit(t)),
            Some(edge) => {
                let r = t.radii.large;
                let tall = match &stops {
                    Some(stops) => stops.tall(),
                    None => self.width.min((h - 40.0).max(120.0)),
                };
                let (anchor, side, size, away, corners) = match edge {
                    Edge::Right => (
                        Rect::new(w, 0.0, 0.0, h),
                        Side::Left,
                        (self.width, h),
                        (self.width, 0.0),
                        [r, 0.0, 0.0, r],
                    ),
                    Edge::Left => (
                        Rect::new(0.0, 0.0, 0.0, h),
                        Side::Right,
                        (self.width, h),
                        (-self.width, 0.0),
                        [0.0, r, r, 0.0],
                    ),
                    Edge::Bottom => (
                        Rect::new(0.0, h, w, 0.0),
                        Side::Top,
                        (w, tall),
                        (0.0, tall),
                        [r, r, 0.0, 0.0],
                    ),
                    Edge::Top => (
                        Rect::new(0.0, 0.0, w, 0.0),
                        Side::Bottom,
                        (w, tall),
                        (0.0, -tall),
                        [0.0, 0.0, r, r],
                    ),
                };
                // It slides whole from its edge, solid, along with the dim. Without motion
                // there is only the fade.
                let slide = |seconds: f32| {
                    let m = Motion::ease(seconds);
                    if cx.reduced_motion() {
                        Transition::fade(m)
                    } else {
                        Transition::new(m).offset(away.0, away.1)
                    }
                };
                let panel = match &stops {
                    Some(stops) => stops.carry(panel),
                    None => panel,
                };
                panel
                    .anchor_rect(anchor)
                    .placement(
                        Placement::default()
                            .side(side)
                            .cross(Cross::Start)
                            .gap(0.0)
                            .margin(0.0),
                    )
                    .size(size.0, size.1)
                    .radius_corners(corners)
                    .enter(slide(t.motion.normal))
                    .exit(slide(t.motion.fast))
            }
        };
        if let Some(f) = on_dismiss {
            panel = panel.on_dismiss_with(move |s, a| f(s, a));
        }
        if let Some(k) = self.initial_focus {
            panel = panel.initial_focus(k);
        }
        [dim, panel]
    }
}

/// One height a bottom [`Sheet`] rests at, and what tools call it ("Half").
#[derive(Clone, Debug, PartialEq)]
pub struct SheetStop {
    name: String,
    at: StopAt,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum StopAt {
    Px(f32),
    Part(f32),
}

impl SheetStop {
    /// A stop `px` tall.
    pub fn px(name: impl Into<String>, px: f32) -> SheetStop {
        SheetStop {
            name: name.into(),
            at: StopAt::Px(px),
        }
    }

    /// A stop as tall as `part` of the window, from 0 to 1. A sheet leaves 40 px of the window
    /// at the top whatever its stop asks for, so `1.0` is as tall as a sheet gets.
    pub fn part(name: impl Into<String>, part: f32) -> SheetStop {
        SheetStop {
            name: name.into(),
            at: StopAt::Part(part),
        }
    }
}

/// The stop a [`Sheet`] with [stops](Sheet::stops) rests at, and the drag that is moving it. Keep
/// one per sheet; it stays at its stop when the sheet is closed and opened again.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SheetModel {
    stop: usize,
    held: Option<Held>,
}

/// A sheet in the hand.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Held {
    /// How tall the sheet was when it was taken hold of.
    from: f32,
    /// How tall the hand asks it to be.
    h: f32,
    /// `h` as of the last tick, and the px per second it grows at.
    seen: f32,
    speed: f32,
    /// The hand went further than a press does.
    moved: bool,
}

impl SheetModel {
    /// Resting at the stop at place `stop`.
    pub fn new(stop: usize) -> SheetModel {
        SheetModel { stop, held: None }
    }

    /// The place of the stop it rests at, or rested at before it was taken hold of.
    pub fn stop(&self) -> usize {
        self.stop
    }

    /// Slides it to the stop at place `stop`.
    pub fn set_stop(&mut self, stop: usize) {
        self.stop = stop;
        self.held = None;
    }
}

/// How far a pointer goes before a press on the grip is a drag, px.
const SLOP: f32 = 4.0;
/// How long a sheet that is let go would run on at its speed, in seconds: where it would get to
/// says which stop it goes to.
const COAST: f32 = 0.15;
/// How much of the way past its last stop a sheet follows the hand.
const GIVE: f32 = 0.2;
/// How often the speed of a held sheet is read, in seconds.
const TICK: f32 = 1.0 / 60.0;

/// The stop a sheet `h` tall that grows at `speed` px per second comes to rest at when it is let
/// go; `None` when it goes away, which only one already pulled under its lowest stop does.
fn landing(heights: &[f32], h: f32, speed: f32) -> Option<usize> {
    let low = lowest(heights);
    let mut to = h + speed * COAST;
    if h >= low {
        to = to.max(low);
    } else if to < low * 0.5 {
        return None;
    }
    (0..heights.len()).min_by(|&a, &b| {
        let off = |i: usize| (heights[i] - to).abs();
        off(a).total_cmp(&off(b))
    })
}

fn lowest(heights: &[f32]) -> f32 {
    heights.iter().copied().fold(f32::INFINITY, f32::min)
}

/// The stops of a sheet as the app gave them.
struct Stops<S> {
    stops: Vec<SheetStop>,
    model: SheetModel,
    get: fn(&mut S) -> &mut SheetModel,
    label: String,
}

/// The stops of a sheet in this window: never none of them.
struct Measured<S> {
    names: Rc<[String]>,
    heights: Rc<[f32]>,
    at: usize,
    held: Option<Held>,
    get: fn(&mut S) -> &mut SheetModel,
    label: String,
}

impl<S: 'static> Stops<S> {
    fn measured(self, most: f32) -> Measured<S> {
        let height = |stop: &SheetStop| {
            let px = match stop.at {
                StopAt::Px(px) => px,
                StopAt::Part(part) => part * (most + 40.0),
            };
            if px.is_finite() {
                px.clamp(80.0, most)
            } else {
                most
            }
        };
        let heights: Rc<[f32]> = self.stops.iter().map(height).collect();
        Measured {
            at: self.model.stop.min(heights.len() - 1),
            heights,
            names: self.stops.into_iter().map(|s| s.name).collect(),
            held: self.model.held.filter(|h| h.moved),
            get: self.get,
            label: self.label,
        }
    }
}

impl<S: 'static> Measured<S> {
    fn is_held(&self) -> bool {
        self.held.is_some()
    }

    /// How tall the panel is laid out: what the hand asks for, past the tallest stop a part of
    /// it, and under the lowest no less, for there the sheet sinks whole.
    fn tall(&self) -> f32 {
        let Some(held) = self.held else {
            return self.heights[self.at];
        };
        let top = self.heights.iter().copied().fold(0.0, f32::max);
        let over = (held.h - top).max(0.0);
        held.h.min(top).max(lowest(&self.heights)) + over * GIVE
    }

    /// The panel with its motion: still under the hand, else on its way to its stop.
    fn carry(&self, panel: El<S>) -> El<S> {
        let get = self.get;
        let Some(held) = self.held else {
            return panel.animate(expand_spring());
        };
        panel
            .translate(0.0, (lowest(&self.heights) - held.h).max(0.0))
            .on_interval_with(TICK, move |s, a| {
                let dt = a.elapsed();
                if let Some(held) = &mut get(s).held
                    && dt > 0.0
                {
                    held.speed = (held.speed + (held.h - held.seen) / dt) * 0.5;
                    held.seen = held.h;
                }
                a.view_unchanged();
            })
    }

    /// What a drag of the sheet does, for `on_drag_from_press`: the sheet may be closed in the
    /// hand, and its end is heard then too. A press that did not move goes to the next stop, and
    /// round from the last to the first, when it is on the `grip`.
    fn drag(
        &self,
        grip: bool,
        on_dismiss: &Option<Action<S>>,
    ) -> impl Fn(&mut S, &mut Act, DragEvent) + 'static {
        let (get, heights, at) = (self.get, Rc::clone(&self.heights), self.at);
        let on_dismiss = on_dismiss.clone();
        move |s, a, e| {
            let model = get(s);
            // No box any more: the app closed the sheet in the hand, which lets go of it.
            let gone = e.size.w <= 0.0;
            if gone && model.held.take().is_some() {
                return;
            }
            match e.phase {
                DragPhase::Start => {
                    let from = heights[at];
                    model.held = Some(Held {
                        from,
                        h: from,
                        seen: from,
                        speed: 0.0,
                        moved: false,
                    });
                    a.view_unchanged();
                }
                DragPhase::Move => match &mut model.held {
                    Some(held) if held.moved || e.dy.abs() >= SLOP => {
                        if !held.moved {
                            // What the hand took it by, the close button too, is not pressed.
                            a.cancel_press();
                        }
                        held.moved = true;
                        held.h = held.from - e.dy;
                    }
                    _ => a.view_unchanged(),
                },
                DragPhase::End => {
                    let Some(held) = model.held.take() else {
                        return a.view_unchanged();
                    };
                    if !held.moved {
                        if grip {
                            model.stop = (at + 1) % heights.len();
                        }
                        return;
                    }
                    match (landing(&heights, held.h, held.speed), &on_dismiss) {
                        (Some(i), _) => model.stop = i,
                        (None, Some(f)) => f(s, a),
                        (None, None) => {
                            model.stop = landing(&heights, lowest(&heights), 0.0).unwrap_or(0);
                        }
                    }
                }
            }
        }
    }

    /// The strip over the head with its `bar`: what a hand drags, and a slider over the stops
    /// for the keyboard and for tools.
    fn grip(&self, key: &str, strip: El<S>, bar: El<S>, on_dismiss: &Option<Action<S>>) -> El<S> {
        let (get, at, last) = (self.get, self.at, self.heights.len() - 1);
        let slider = row()
            .key(format!("{key}:grip"))
            .role(Role::Slider)
            .label(self.label.clone())
            .range(at as f64, 0.0, last as f64, 1.0)
            .value_text(self.names[at].clone())
            .focusable()
            .pad_xy(4.0, 2.0)
            .radius(4.5)
            .center()
            .child(bar)
            .on_key_with(move |s, _, ev: &KeyEvent| {
                if ev.mods != Mods::default() {
                    return false;
                }
                let to = match ev.key.as_str() {
                    "ArrowUp" | "ArrowRight" => (at + 1).min(last),
                    "ArrowDown" | "ArrowLeft" => at.saturating_sub(1),
                    "Home" => 0,
                    "End" => last,
                    "Enter" | "Space" | " " => (at + 1) % (last + 1),
                    _ => return false,
                };
                get(s).set_stop(to);
                true
            })
            .on_adjust_with(move |s, _, adjust| {
                let to = match adjust {
                    Adjust::Increment => at + 1,
                    Adjust::Decrement => at.saturating_sub(1),
                    Adjust::Set(v) if v.is_finite() => v.round().max(0.0) as usize,
                    Adjust::Set(_) => return,
                };
                get(s).set_stop(to.min(last));
            });
        strip
            .cursor(if self.is_held() {
                Cursor::Grabbing
            } else {
                Cursor::Grab
            })
            .on_drag_from_press(self.drag(true, on_dismiss))
            .child(slider)
    }
}

/// A sheet: a dialog that comes from an edge of the window and is as tall (or as wide) as it.
/// It has what a [`Dialog`] has; `size` is its width, or its height from the top or the bottom.
/// One from the bottom can rest at several heights ([`Sheet::stops`]).
pub struct Sheet<S>(Dialog<S>);

impl<S: 'static> Sheet<S> {
    /// Creates a sheet anchored to `edge` with the given key and title.
    pub fn new(key: impl Into<Key>, title: impl Into<String>, edge: Edge) -> Sheet<S> {
        let mut d = Dialog::new(key, title);
        d.edge = Some(edge);
        d.width = 360.0;
        Sheet(d)
    }

    /// Sets the descriptive text shown under the title.
    pub fn description(self, words: impl Into<String>) -> Self {
        Sheet(self.0.description(words))
    }

    /// Adds a close button in the corner with accessible `label`.
    pub fn close_label(self, label: impl Into<String>) -> Self {
        Sheet(self.0.close_label(label))
    }

    /// Sets the sheet's width (for left/right) or height (for top/bottom) in pixels.
    pub fn size(self, px: f32) -> Self {
        Sheet(self.0.size(px))
    }

    /// Appends a child element to the sheet body.
    pub fn child(self, child: El<S>) -> Self {
        Sheet(self.0.child(child))
    }

    /// Appends multiple child elements to the sheet body.
    pub fn children(self, children: impl IntoIterator<Item = El<S>>) -> Self {
        Sheet(self.0.children(children))
    }

    /// Shows or hides a centered drag-handle pill above the header (typically used on bottom sheets).
    pub fn grab_handle(mut self, on: bool) -> Self {
        self.0.grab_handle = on;
        self
    }

    /// Makes the sheet body vertically scrollable inside a full-height flex slot.
    pub fn scroll_body(mut self, on: bool) -> Self {
        self.0.scroll_body = on;
        self
    }

    /// Pins an optional footer element beneath the sheet body.
    pub fn footer(mut self, footer: El<S>) -> Self {
        self.0.footer = Some(footer);
        self
    }

    /// The heights a sheet from the bottom rests at, the lowest first, instead of `size`. It is
    /// dragged between them by its grip or its head: let go, it slides to the stop nearest where
    /// its speed would take it, and under the lowest one far enough it runs `on_dismiss`. A press
    /// on the grip goes to the next stop. For the keyboard and for tools the grip is a slider
    /// named `label` whose value is the name of the stop. Its body scrolls, whatever
    /// [`Sheet::scroll_body`] says. No stops, or another edge, and the sheet is as it is without.
    pub fn stops(
        mut self,
        stops: impl IntoIterator<Item = SheetStop>,
        model: &SheetModel,
        get: fn(&mut S) -> &mut SheetModel,
        label: impl Into<String>,
    ) -> Self {
        let stops: Vec<SheetStop> = stops.into_iter().collect();
        self.0.stops = (!stops.is_empty()).then(|| Stops {
            stops,
            model: *model,
            get,
            label: label.into(),
        });
        self
    }

    /// Sets the key of the element that receives focus when the sheet opens.
    pub fn initial_focus(self, key: impl Into<Key>) -> Self {
        Sheet(self.0.initial_focus(key))
    }

    /// Sets the dismiss handler for backdrop press, Escape, and the close button.
    pub fn on_dismiss(self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        Sheet(self.0.on_dismiss(f))
    }

    /// Builds the scrim and sheet overlay elements.
    pub fn build(self, cx: &Cx) -> [El<S>; 2] {
        self.0.build(cx)
    }
}

/// Modal confirmation dialog with dedicated Cancel + Confirm/Destructive footer actions.
///
/// Built on [`Dialog`] with initial focus placed on the Cancel button (`{key}:cancel`).
pub struct AlertDialog<S> {
    key: Key,
    title: String,
    description: String,
    cancel_label: String,
    confirm_label: String,
    destructive: bool,
    width: f32,
    on_cancel: Option<Action<S>>,
    on_confirm: Option<Action<S>>,
}

impl<S: 'static> AlertDialog<S> {
    /// Creates an alert dialog with `title` and explanatory `description`.
    pub fn new(
        key: impl Into<Key>,
        title: impl Into<String>,
        description: impl Into<String>,
    ) -> AlertDialog<S> {
        AlertDialog {
            key: key.into(),
            title: title.into(),
            description: description.into(),
            cancel_label: "Cancel".to_string(),
            confirm_label: "Continue".to_string(),
            destructive: false,
            width: 440.0,
            on_cancel: None,
            on_confirm: None,
        }
    }

    /// Sets custom labels for the Cancel and Confirm buttons.
    pub fn labels(mut self, cancel: impl Into<String>, confirm: impl Into<String>) -> Self {
        self.cancel_label = cancel.into();
        self.confirm_label = confirm.into();
        self
    }

    /// Styles the confirm button as destructive danger when `true`.
    pub fn destructive(mut self, on: bool) -> Self {
        self.destructive = on;
        self
    }

    /// Sets the dialog width in logical px (default `440.0`).
    pub fn width(mut self, px: f32) -> Self {
        self.width = px.max(280.0);
        self
    }

    /// Called when Cancel is pressed or Escape is hit.
    pub fn on_cancel(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_cancel = Some(Rc::new(f));
        self
    }

    /// Called when the Confirm action button is pressed.
    pub fn on_confirm(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_confirm = Some(Rc::new(f));
        self
    }

    /// Builds `[scrim, dialog]` overlays to append at the end of the root view.
    pub fn build(self, cx: &Cx) -> [El<S>; 2] {
        let key = self.key.as_str().to_string();

        let mut cancel_btn =
            Button::new(format!("{key}:cancel"), self.cancel_label).variant(ButtonVariant::Outline);
        if let Some(cb) = &self.on_cancel {
            let cb = Rc::clone(cb);
            cancel_btn = cancel_btn.on_press(move |s, a| cb(s, a));
        }

        let mut confirm_btn = Button::new(format!("{key}:confirm"), self.confirm_label)
            .variant(ButtonVariant::Primary)
            .danger(self.destructive);
        if let Some(cb) = &self.on_confirm {
            let cb = Rc::clone(cb);
            confirm_btn = confirm_btn.on_press(move |s, a| cb(s, a));
        }

        let footer = action_row(cx.theme(), [cancel_btn.build(cx), confirm_btn.build(cx)]);

        let mut dlg = Dialog::new(self.key, self.title)
            .description(self.description)
            .size(self.width)
            .initial_focus(format!("{key}:cancel"))
            .child(footer);
        if let Some(cb) = self.on_cancel {
            dlg = dlg.on_dismiss(move |s, a| cb(s, a));
        }
        dlg.build(cx)
    }
}
