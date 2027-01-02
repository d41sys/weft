//! A guided [`Tour`] of a window: everything is dimmed but the element a step is about, and a
//! card beside it says what it is.

use std::rc::Rc;

use weft::motion::{Motion, Transition};
use weft::{Act, Builtin, Cx, El, Key, Live, Placement, Role, Side, overlay};

use crate::look::{dialog_enter, dialog_exit, expand_spring, overlay_border, scrim_for};
use crate::teaching_bubble::TeachingBubble;

/// The room between an element and the edge of the light on it, px.
const PAD: f32 = 8.0;
/// The room between the light and the card, px.
const CARD_GAP: f32 = 8.0;
/// How thick the dim is round the light, px: more than any window, from an element scrolled far
/// out of it too. It does not follow the size of the window, for the line of a box changes at
/// once where its place and size slide: the light would close, or the dim open, in between.
const REACH: f32 = 16384.0;
/// The width of the card, px.
const CARD_W: f32 = 320.0;

/// Where a [`Tour`] is. Keep one per tour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TourModel {
    step: Option<usize>,
}

impl TourModel {
    /// A tour that is not running.
    pub fn new() -> TourModel {
        TourModel::default()
    }

    /// Starts it at its first step. An element the first step is about that may be scrolled
    /// away is for the app to bring back (`Act::scroll_into_view`); the steps after it scroll
    /// theirs into view.
    pub fn start(&mut self) {
        self.step = Some(0);
    }

    /// Ends it where it is. [`Tour::on_end`] is not run.
    pub fn close(&mut self) {
        self.step = None;
    }

    /// Whether it is running.
    pub fn is_open(&self) -> bool {
        self.step.is_some()
    }

    /// The step it is at, from 0, while it runs.
    pub fn step(&self) -> Option<usize> {
        self.step
    }
}

/// One step of a [`Tour`]: a title, a few words, and the element they are about.
#[derive(Clone, Debug, PartialEq)]
pub struct TourStep {
    title: String,
    body: String,
    target: Option<Key>,
    icon: Option<Builtin>,
    side: Side,
    radius: Option<f32>,
}

impl TourStep {
    /// A step that is about no element: its card is in the middle of the window.
    pub fn new(title: impl Into<String>, body: impl Into<String>) -> TourStep {
        TourStep {
            title: title.into(),
            body: body.into(),
            target: None,
            icon: None,
            side: Side::Bottom,
            radius: None,
        }
    }

    /// The key of the element the step is about: it stays lit, and the card is beside it. While
    /// there is no such element the step is as one without.
    pub fn target(mut self, key: impl Into<Key>) -> Self {
        self.target = Some(key.into());
        self
    }

    /// The side of the element the card goes on when there is room (default: under it).
    pub fn side(mut self, side: Side) -> Self {
        self.side = side;
        self
    }

    /// A picture before the title.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.icon = Some(glyph);
        self
    }

    /// The corner of the element, px, for the light to be concentric with it (default: the
    /// theme's medium radius).
    pub fn radius(mut self, px: f32) -> Self {
        self.radius = Some(px);
        self
    }
}

/// The words of the buttons of a [`Tour`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TourLabels {
    /// Goes to the next step ("Next").
    pub next: String,
    /// Goes back a step ("Back").
    pub back: String,
    /// Ends it at the last step ("Done").
    pub done: String,
    /// What tools call the close button ("End tour").
    pub close: String,
}

type OnEnd<S> = Rc<dyn Fn(&mut S, &mut Act, bool)>;

/// A tour of a window, a step at a time. The light and the card slide from one step to the next
/// and follow their element when it moves. What is under the tour takes no press and no focus
/// until it ends; a press on the dim does nothing, so that a slip of the hand does not end it,
/// and Escape or the close button does. The focus goes to Next, and comes back when the tour
/// ends. As from any dialog, a key the card does not take goes on to the root, the shortcuts and
/// the window's own handler.
///
/// ```
/// use weft::{Cx, El, col, el};
/// use weft_kit::{Tour, TourLabels, TourModel, TourStep};
///
/// struct App {
///     tour: TourModel,
/// }
///
/// fn view(s: &App, cx: &Cx) -> El<App> {
///     let steps = [
///         TourStep::new("Welcome", "A look round the window."),
///         TourStep::new("Search", "Find a page by its name.").target("search"),
///     ];
///     let labels = TourLabels {
///         next: "Next".into(),
///         back: "Back".into(),
///         done: "Done".into(),
///         close: "End tour".into(),
///     };
///     col()
///         .child(el().key("search").size(200.0, 28.0))
///         .children(Tour::new("tour", steps, &s.tour, |s: &mut App| &mut s.tour, labels).build(cx))
/// }
/// ```
pub struct Tour<S> {
    key: Key,
    steps: Vec<TourStep>,
    model: TourModel,
    get: fn(&mut S) -> &mut TourModel,
    labels: TourLabels,
    on_end: Option<OnEnd<S>>,
}

impl<S: 'static> Tour<S> {
    /// The tour of `steps`, which runs while `model` says so.
    pub fn new(
        key: impl Into<Key>,
        steps: impl IntoIterator<Item = TourStep>,
        model: &TourModel,
        get: fn(&mut S) -> &mut TourModel,
        labels: TourLabels,
    ) -> Tour<S> {
        Tour {
            key: key.into(),
            steps: steps.into_iter().collect(),
            model: *model,
            get,
            labels,
            on_end: None,
        }
    }

    /// Runs when the person ends it: `true` when they went through to Done, `false` when they
    /// closed it before. The tour is not running any more by then.
    pub fn on_end(mut self, f: impl Fn(&mut S, &mut Act, bool) + 'static) -> Self {
        self.on_end = Some(Rc::new(f));
        self
    }

    /// Builds the light and the card: write all of it as children of the root, at the end. There is
    /// nothing while the tour does not run, or has no steps.
    pub fn build(self, cx: &Cx) -> Vec<El<S>> {
        let Some(last) = self.steps.len().checked_sub(1) else {
            return Vec::new();
        };
        let Some(at) = self.model.step.map(|i| i.min(last)) else {
            return Vec::new();
        };
        let t = cx.theme();
        let (w, _) = cx.size();
        let get = self.get;
        let step = &self.steps[at];
        let labels = self.labels;

        // The dim is the line of one box that lies over the element, thick enough to cover the
        // window from wherever the element is: what is inside the line is the light. So it is
        // one element, whose place, size and corner slide.
        let (pad, corner) = match step.target {
            Some(_) => (PAD, step.radius.unwrap_or(t.radii.medium) + PAD),
            None => (0.0, 0.0),
        };
        let mut light = overlay()
            .key(format!("{}:light", self.key))
            .passive()
            .over_anchor(REACH + pad)
            .border(REACH, scrim_for(cx))
            .radius(REACH + corner)
            .a11y_hidden(true)
            .animate(expand_spring())
            .enter(Transition::fade(Motion::ease(t.motion.normal)))
            .exit(Transition::fade(Motion::ease(t.motion.fast)));

        let card_key = format!("{}:card", self.key);
        let edge_key = format!("{}:edge", self.key);
        let next_key = format!("{card_key}:next");
        // Goes to step `i`: brings its element into view and reads its words out, for the focus
        // stays where it is. The first step has no Back to keep it: there it goes to Next.
        let go = |i: usize| {
            let to = &self.steps[i];
            let focus = (i == 0).then(|| next_key.clone());
            let (target, said) = (to.target.clone(), format!("{}. {}", to.title, to.body));
            move |s: &mut S, a: &mut Act| {
                get(s).step = Some(i);
                if let Some(key) = &focus {
                    a.focus(key.clone());
                }
                if let Some(key) = &target {
                    a.glide_into_view(key.clone());
                }
                a.announce(said.clone(), Live::Polite);
            }
        };
        let end = |finished: bool| {
            let on_end = self.on_end.clone();
            move |s: &mut S, a: &mut Act| {
                get(s).close();
                if let Some(f) = &on_end {
                    f(s, a, finished);
                }
            }
        };
        let mut bubble = TeachingBubble::new(card_key.clone(), &step.title, &step.body)
            .step(at, self.steps.len())
            .back_label(labels.back)
            .close_label(labels.close)
            .next_label(if at == last { labels.done } else { labels.next })
            .floating()
            .on_dismiss(end(false));
        bubble = match step.icon {
            Some(glyph) => bubble.icon(glyph),
            None => bubble.plain(),
        };
        if at > 0 {
            bubble = bubble.on_back(go(at - 1));
        }
        bubble = if at == last {
            bubble.on_next(end(true))
        } else {
            bubble.on_next(go(at + 1))
        };

        let mut card = overlay()
            .key(self.key)
            .role(Role::Dialog)
            .label(step.title.clone())
            .describe(step.body.clone())
            .modal()
            .placement(Placement::default().side(step.side).gap(PAD + CARD_GAP))
            .w(CARD_W)
            .max_w((w - 32.0).max(120.0))
            .initial_focus(next_key.clone())
            .animate(expand_spring())
            .enter(dialog_enter(t))
            .exit(dialog_exit(t))
            .child(bubble.build(cx));
        // On a dark page the dim is hardly darker than what it lies on: a line says where the
        // light ends.
        let mut edge = t.scheme.is_dark().then(|| {
            overlay()
                .key(edge_key)
                .passive()
                .over_anchor(pad)
                .border(1.0, overlay_border(t))
                .radius(corner)
                .opacity(if step.target.is_some() { 1.0 } else { 0.0 })
                .a11y_hidden(true)
                .animate(expand_spring())
                .enter(Transition::fade(Motion::ease(t.motion.normal)))
                .exit(Transition::fade(Motion::ease(t.motion.fast)))
        });
        if let Some(key) = &step.target {
            light = light.anchor(key.clone());
            edge = edge.map(|edge| edge.anchor(key.clone()));
            card = card.anchor(key.clone());
        }
        [Some(light), edge, Some(card)]
            .into_iter()
            .flatten()
            .collect()
    }
}
