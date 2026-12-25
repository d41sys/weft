//! [`Book`]: pages shown two at a time, as an open book, turned one leaf at a time.

use std::f32::consts::PI;

use weft::{Align, Builtin, Color, Cx, El, Key, KeyEvent, Role, col, el, row};

use crate::button::{ButtonSize, ButtonVariant, IconButton};
use crate::card::{CardStyle, card_frame};
use crate::effects::frames;

/// A leaf on its way over.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Turn {
    forward: bool,
    elapsed: f32,
}

/// What a [`Book`] needs the app to keep: the spread that is open and the leaf that is turning.
/// Keep one in the state and bind the book to it ([`Book::bind`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BookModel {
    spread: usize,
    turn: Option<Turn>,
}

impl BookModel {
    /// A book open at its first spread.
    pub fn new() -> BookModel {
        BookModel::default()
    }

    /// The spread that is open (or that a turning leaf comes from), from 0.
    pub fn spread(&self) -> usize {
        self.spread
    }

    /// Whether a leaf is turning.
    pub fn is_turning(&self) -> bool {
        self.turn.is_some()
    }

    /// How far the turning leaf is over, `0.0..=1.0`, over `duration` seconds; `None` with no
    /// leaf turning.
    pub fn progress(&self, duration: f32) -> Option<f32> {
        self.turn
            .map(|t| (t.elapsed / duration.max(0.01)).clamp(0.0, 1.0))
    }

    /// Turns a leaf forward (or back) in a book of `spreads` spreads: it moves over the next
    /// [`advance`](BookModel::advance)s, or at once when `instant`. Nothing happens at the end
    /// the leaf would go past, or while another leaf turns. True when a leaf turned.
    pub fn turn(&mut self, forward: bool, spreads: usize, instant: bool) -> bool {
        let can = if forward {
            self.spread + 1 < spreads
        } else {
            self.spread > 0
        };
        if !can || self.turn.is_some() {
            return false;
        }
        if instant {
            self.land(forward);
        } else {
            self.turn = Some(Turn {
                forward,
                elapsed: 0.0,
            });
        }
        true
    }

    /// Opens spread `spread` at once (held to the last of `spreads`), ending any turn.
    pub fn go_to(&mut self, spread: usize, spreads: usize) {
        self.turn = None;
        self.spread = spread.min(spreads.saturating_sub(1));
    }

    /// Lets `seconds` go by on a leaf that takes `duration` seconds to turn; the spread it goes
    /// to is open when it lands.
    pub fn advance(&mut self, seconds: f32, duration: f32) {
        let Some(t) = &mut self.turn else { return };
        t.elapsed += seconds.max(0.0);
        if t.elapsed >= duration {
            let forward = t.forward;
            self.land(forward);
        }
    }

    fn land(&mut self, forward: bool) {
        self.turn = None;
        self.spread = if forward {
            self.spread + 1
        } else {
            self.spread.saturating_sub(1)
        };
    }
}

/// How wide the turning leaf shows at `progress` of its turn, as a share of a page: it narrows
/// to nothing at the spine half way over, then widens on the other side.
pub fn leaf_width(progress: f32) -> f32 {
    (PI * progress.clamp(0.0, 1.0)).cos().abs()
}

/// Pages shown two at a time as an open book (a reader, a catalogue, a portfolio): the left
/// page and the right page of a spread, with a leaf that turns over the spine to the next
/// spread or back. Left and Right (and the two buttons under it) turn a leaf, Home and End go
/// to the first and the last spread. A turn is a leaf that narrows to the spine and opens on
/// the other side with a shade on it; under reduced motion the spread changes at once.
///
/// Bind it to a [`BookModel`] in the state ([`Book::bind`]); unbound it shows its first spread.
pub struct Book<S> {
    key: Key,
    label: String,
    pages: Vec<El<S>>,
    page_size: (f32, f32),
    labels: (String, String),
    duration: f32,
    model: BookModel,
    get: Option<fn(&mut S) -> &mut BookModel>,
}

impl<S: 'static> Book<S> {
    /// A book named `label` of `pages`, two to a spread.
    pub fn new(key: impl Into<Key>, label: impl Into<String>, pages: Vec<El<S>>) -> Book<S> {
        Book {
            key: key.into(),
            label: label.into(),
            pages,
            page_size: (240.0, 320.0),
            labels: (String::new(), String::new()),
            duration: 0.6,
            model: BookModel::new(),
            get: None,
        }
    }

    /// The size of one page, px (240 × 320 by default).
    pub fn page_size(mut self, width: f32, height: f32) -> Self {
        self.page_size = (width.max(40.0), height.max(40.0));
        self
    }

    /// The names of the buttons that turn back and forward.
    pub fn labels(mut self, previous: impl Into<String>, next: impl Into<String>) -> Self {
        self.labels = (previous.into(), next.into());
        self
    }

    /// Seconds a leaf takes to turn (default `0.6`).
    pub fn duration(mut self, seconds: f32) -> Self {
        self.duration = seconds.clamp(0.1, 3.0);
        self
    }

    /// The book shows and turns the model `get` finds in the state.
    pub fn bind(mut self, model: &BookModel, get: fn(&mut S) -> &mut BookModel) -> Self {
        self.model = *model;
        self.get = Some(get);
        self
    }

    /// Builds the book.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_owned();
        let (w, h) = self.page_size;
        let spreads = self.pages.len().div_ceil(2).max(1);
        let m = self.model;
        let spread = m.spread.min(spreads - 1);
        let mut pages: Vec<Option<El<S>>> = self.pages.into_iter().map(Some).collect();
        let mut take = |i: usize| pages.get_mut(i).and_then(Option::take);
        let reduced = cx.reduced_motion();
        let duration = self.duration;

        let page = |content: Option<El<S>>, side: &str| -> El<S> {
            let mut p = el()
                .key(format!("{k}:{side}"))
                .size(w, h)
                .clip()
                .fill(c.raised);
            p = p.children(content.map(|e| e.w_full().h_full()));
            p
        };
        // What lies under the leaf: the spread it comes from on the side it leaves, the one it
        // goes to on the other.
        let turn = m.turn.filter(|_| !reduced);
        let (left, right, leaf) = match turn {
            None => (take(spread * 2), take(spread * 2 + 1), None),
            Some(tn) => {
                let p = m.progress(duration).unwrap_or(0.0);
                let first_half = p < 0.5;
                if tn.forward {
                    let next = spread + 1;
                    let leaf = if first_half {
                        (take(spread * 2 + 1), true)
                    } else {
                        (take(next * 2), false)
                    };
                    (take(spread * 2), take(next * 2 + 1), Some((leaf, p)))
                } else {
                    let prev = spread.saturating_sub(1);
                    let leaf = if first_half {
                        (take(spread * 2), false)
                    } else {
                        (take(prev * 2 + 1), true)
                    };
                    (take(prev * 2), take(spread * 2 + 1), Some((leaf, p)))
                }
            }
        };

        let mut spine = row()
            .key(format!("{k}:spread"))
            .size(w * 2.0, h)
            .child(page(left, "left"))
            .child(page(right, "right"));
        if let Some(((content, on_right), p)) = leaf {
            let lw = (w * leaf_width(p)).max(0.5);
            let shade = Color::BLACK.with_alpha(0.22 * (PI * p).sin());
            let mut leaf = el()
                .key(format!("{k}:leaf"))
                .absolute()
                .top(0.0)
                .size(lw, h)
                .clip()
                .fill(c.raised)
                .border(1.0, c.line);
            let mut body = el()
                .absolute()
                .top(0.0)
                .size(w, h)
                .children(content.map(|e| e.w_full().h_full()));
            if on_right {
                leaf = leaf.left(w);
                body = body.left(0.0);
            } else {
                leaf = leaf.left(w - lw);
                body = body.right(0.0);
            }
            leaf = leaf
                .child(body)
                .child(el().absolute().left(0.0).top(0.0).size(lw, h).fill(shade));
            spine = spine.child(leaf);
        }
        // Where the two pages meet: a fold's shadow on light paper, a line on dark.
        let fold = if t.scheme.is_dark() {
            c.line_strong
        } else {
            Color::BLACK.with_alpha(0.18)
        };
        let spine = spine.child(
            el().absolute()
                .left(w - 1.0)
                .top(0.0)
                .size(2.0, h)
                .linear_gradient(
                    90.0,
                    [
                        (0.0, fold.with_alpha(0.0)),
                        (0.5, fold),
                        (1.0, fold.with_alpha(0.0)),
                    ],
                ),
        );
        let frame = card_frame(t, CardStyle::Raised, el().clip().child(spine));

        let busy = m.turn.is_some();
        let button = |suffix: &str, words: &str, glyph: Builtin, forward: bool, off: bool| {
            let mut b = IconButton::new(format!("{k}:{suffix}"), words, glyph)
                .variant(ButtonVariant::Secondary)
                .size(ButtonSize::Compact)
                .disabled(off);
            if let Some(get) = self.get {
                b = b.on_press(move |s, _| {
                    get(s).turn(forward, spreads, reduced);
                });
            }
            b.build(cx)
        };
        let controls = row()
            .gap(t.spacing.s2)
            .align(Align::Center)
            .child(button(
                "prev",
                &self.labels.0,
                Builtin::ChevronLeft,
                false,
                spread == 0 || busy,
            ))
            .child(button(
                "next",
                &self.labels.1,
                Builtin::ChevronRight,
                true,
                spread + 1 >= spreads || busy,
            ));

        let mut out = col()
            .key(self.key)
            .role(Role::Group)
            .label(self.label)
            .align(Align::Center)
            .gap(t.spacing.s3)
            .focusable()
            .focus_ring(c.focus_ring)
            .child(frame)
            .child(controls);
        if let Some(get) = self.get {
            out = out.on_key_with(move |s, a, ev: &KeyEvent| {
                let m = ev.mods;
                if m.cmd || m.ctrl || m.alt {
                    return false;
                }
                let model = get(s);
                match ev.key.as_str() {
                    "ArrowLeft" | "ArrowRight" => {
                        let forward = (ev.key == "ArrowRight") != a.rtl();
                        model.turn(forward, spreads, reduced);
                    }
                    "Home" => model.go_to(0, spreads),
                    "End" => model.go_to(spreads - 1, spreads),
                    _ => return false,
                }
                true
            });
            out = frames(out, cx, busy, move |s, dt| get(s).advance(dt, duration));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_leaf_turns_over_its_duration_and_opens_the_next_spread() {
        let mut m = BookModel::new();
        assert!(m.turn(true, 3, false));
        assert!(!m.turn(true, 3, false), "one leaf at a time");
        m.advance(0.3, 0.6);
        assert_eq!(m.progress(0.6), Some(0.5));
        assert_eq!(m.spread(), 0, "still on its way");
        m.advance(0.4, 0.6);
        assert!(!m.is_turning());
        assert_eq!(m.spread(), 1);
    }

    #[test]
    fn no_leaf_turns_past_either_end() {
        let mut m = BookModel::new();
        assert!(!m.turn(false, 2, true));
        assert!(m.turn(true, 2, true));
        assert_eq!(m.spread(), 1);
        assert!(!m.turn(true, 2, true));
        m.go_to(9, 2);
        assert_eq!(m.spread(), 1);
    }

    #[test]
    fn the_leaf_narrows_to_the_spine_half_way() {
        assert_eq!(leaf_width(0.0), 1.0);
        assert!(leaf_width(0.5) < 1e-6);
        assert!((leaf_width(1.0) - 1.0).abs() < 1e-6);
    }
}
