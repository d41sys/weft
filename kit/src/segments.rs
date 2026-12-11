//! The one engine of the segmented fields: [`DateField`](crate::DateField),
//! [`DatePicker`](crate::DatePicker), [`TimeField`](crate::TimeField) and
//! [`DateTimeField`](crate::DateTimeField). Each field describes its segments ([`Seg`]); the
//! engine draws them and runs their keys: digits typed into a segment, Backspace, the arrows,
//! letters for a word segment (AM/PM), a whole value pasted, and the assistive adjustments,
//! and it holds every value between the field's bounds. What is typed and not yet a value
//! lives in a [`SegmentedModel`].

use std::rc::Rc;

use weft::{Act, Adjust, Color, Cx, El, Family, KeyEvent, Role, row, text};

use crate::input_shell::InputSize;
use crate::look::{
    Handler, Press, Pressing, hover, hover_selected, pressable, quick, selected_fill,
};

/// The value a letter key makes in a word segment, if the letter means anything there.
type Letter<V> = Rc<dyn Fn(V, char) -> Option<V>>;

/// One segment as the engine sees it. A number segment (`width > 0`) holds `min..=max` and is
/// typed in; a word segment (`width == 0`, AM/PM) is stepped, pressed or set by a letter.
pub(crate) struct Seg<V> {
    pub key: String,
    pub name: &'static str,
    pub width: u32,
    pub shown: String,
    pub now: u32,
    pub min: u32,
    pub max: u32,
    /// The highest number typing takes, at least `max`: a day takes 31 whatever month is shown,
    /// and `set` pulls it back into the month.
    pub cap: u32,
    /// The value with this segment at `n`, which is in `min..=cap`.
    pub set: Rc<dyn Fn(V, u32) -> V>,
    /// The value with this segment stepped by `delta`, wrapping as the segment does.
    pub step: Rc<dyn Fn(V, i32) -> V>,
    /// The value a letter key makes, for a word segment.
    pub letter: Option<Letter<V>>,
}

/// The digits typed so far into the segment at `slot`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Typing {
    slot: usize,
    digits: u32,
    count: u32,
}

/// What a segmented field keeps between keys: its value, and the digits typed so far into a
/// segment. A field bound to it ([`DateField::bind`](crate::DateField::bind),
/// [`TimeField::bind`](crate::TimeField::bind),
/// [`DateTimeField::bind`](crate::DateTimeField::bind)) is typed in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SegmentedModel<V> {
    value: V,
    typing: Option<Typing>,
}

impl<V: Copy> SegmentedModel<V> {
    /// A model holding `value`, nothing typed.
    pub fn new(value: V) -> SegmentedModel<V> {
        SegmentedModel {
            value,
            typing: None,
        }
    }

    /// The value.
    pub fn value(&self) -> V {
        self.value
    }

    /// Sets the value and drops what was being typed.
    pub fn set(&mut self, value: V) {
        self.value = value;
        self.typing = None;
    }

    /// Whether a segment holds digits that are not the value yet.
    pub fn is_typing(&self) -> bool {
        self.typing.is_some()
    }
}

/// What a digit typed into a segment does.
#[derive(Debug, PartialEq, Eq)]
enum Typed {
    /// Refused: the segment could not end in its range (`00` for a month).
    Refused,
    /// Kept: more digits could follow.
    Pending(Typing),
    /// The segment is complete at this number, and the focus moves on.
    Done(u32),
}

/// Types digit `d` into the segment at `slot`. The digits add up while they can still make a
/// number of the segment; one that would pass its highest starts the segment again. The
/// segment is complete when it has all its digits or no further digit could fit (`4` for a
/// month, `7` for a minute).
fn type_digit(
    typing: Option<Typing>,
    slot: usize,
    width: u32,
    min: u32,
    max: u32,
    d: u32,
) -> Typed {
    let (mut digits, mut count) = match typing {
        Some(t) if t.slot == slot => (t.digits * 10 + d, t.count + 1),
        _ => (d, 1),
    };
    if digits > max {
        (digits, count) = (d, 1);
    }
    if count >= width || digits * 10 > max {
        if digits < min {
            Typed::Refused
        } else {
            Typed::Done(digits)
        }
    } else {
        Typed::Pending(Typing {
            slot,
            digits,
            count,
        })
    }
}

/// Backspace in the segment at `slot`: drops the last digit typed, or the last digit shown.
fn erase_digit(typing: Option<Typing>, slot: usize, now: u32) -> Typing {
    let (digits, count) = match typing {
        Some(t) if t.slot == slot => (t.digits, t.count),
        _ => (now, now.checked_ilog10().map_or(1, |l| l + 1)),
    };
    let count = count.saturating_sub(1);
    Typing {
        slot,
        digits: if count == 0 { 0 } else { digits / 10 },
        count,
    }
}

/// The digits typed into `seg` (at `slot`) as a number it takes, if they make one.
fn typed_number<V>(typing: Option<Typing>, slot: usize, seg: &Seg<V>) -> Option<u32> {
    typing
        .filter(|t| t.slot == slot && t.count > 0)
        .map(|t| t.digits)
        .filter(|n| (seg.min..=seg.cap).contains(n))
}

/// Where a bound field keeps its model, from the app's state.
pub(crate) type Getter<S, M> = Rc<dyn Fn(&mut S) -> &mut M>;

/// A [`Getter`] from a closure; the closure's signature is taken from the bound, which plain
/// `Rc::new` cannot do for one that returns a borrow of its argument.
pub(crate) fn getter<S, M>(f: impl Fn(&mut S) -> &mut M + 'static) -> Getter<S, M> {
    Rc::new(f)
}

/// What a whole value pasted into a field makes of the value it holds, if the text is one.
pub(crate) type Parse<V> = Rc<dyn Fn(V, &str) -> Option<V>>;

/// The numbers in `text`, in order, as runs of ASCII digits (`2026-05-01T09:30` is 2026, 5, 1,
/// 9, 30), and whether the text names the afternoon (a `p` or `P` after a digit, as in
/// `9:30 PM`) or the morning (`a`). `None` for a run too long for a `u32`.
pub(crate) fn pasted_numbers(text: &str) -> Option<(Vec<u32>, Option<bool>)> {
    let mut nums = Vec::new();
    let mut run: Option<u32> = None;
    let mut period = None;
    for ch in text.chars() {
        if let Some(d) = ch.to_digit(10) {
            run = Some(run.unwrap_or(0).checked_mul(10)?.checked_add(d)?);
            continue;
        }
        if let Some(n) = run.take() {
            nums.push(n);
        }
        if !nums.is_empty() && period.is_none() {
            match ch.to_ascii_lowercase() {
                'a' => period = Some(false),
                'p' => period = Some(true),
                _ => {}
            }
        }
    }
    nums.extend(run);
    Some((nums, period))
}

/// The segments of one field: its value, what is typed, and where it goes.
pub(crate) struct Segments<S, V> {
    pub value: V,
    pub typing: Option<Typing>,
    pub get: Option<Getter<S, SegmentedModel<V>>>,
    pub on_change: Option<Handler<S, V>>,
    pub disabled: bool,
    /// The least and the most value the field takes; a value past one is held to it.
    pub bounds: (Option<V>, Option<V>),
    /// Reads a whole value pasted into the field.
    pub parse: Option<Parse<V>>,
}

impl<S: 'static, V: Copy + Ord + 'static> Segments<S, V> {
    /// The segments of a field showing `value`, unbound.
    pub fn new(value: V) -> Segments<S, V> {
        Segments {
            value,
            typing: None,
            get: None,
            on_change: None,
            disabled: false,
            bounds: (None, None),
            parse: None,
        }
    }

    /// Shows `model` and keeps it.
    pub fn bind(&mut self, model: &SegmentedModel<V>, get: Getter<S, SegmentedModel<V>>) {
        self.value = model.value;
        self.typing = model.typing;
        self.get = Some(get);
    }

    /// Draws `segs`, in order, with their keys, as pills in a field of `size`. The arrows
    /// across the field (mirrored right to left), a separator typed after digits, and a
    /// complete segment move the focus along this order; Backspace in an empty segment goes
    /// back one. Every value is held between the bounds, and a whole value pasted into any
    /// segment is read by `parse`.
    pub fn pills(self, cx: &Cx, segs: Vec<Seg<V>>, size: InputSize) -> Vec<El<S>> {
        let t = cx.theme();
        let c = &t.colors;
        let font = crate::look::input_font_size(t);
        // A pill sits in its field as the field's own buttons do: at its inset, concentric.
        let nest = size.inset(t);
        let pill_h = size.action().height();
        let keys: Rc<[String]> = segs.iter().map(|s| s.key.clone()).collect();
        let segs: Vec<Rc<Seg<V>>> = segs.into_iter().map(Rc::new).collect();
        let (value, typing, disabled) = (self.value, self.typing, self.disabled);
        let get = self.get;
        let on_change = self.on_change;
        let parse = self.parse;
        let (min, max) = self.bounds;
        let adjustable = get.is_some() || on_change.is_some();
        // Keeps the new state, between the bounds, in the model, and tells the app when the
        // value changed.
        let commit = {
            let get = get.clone();
            Rc::new(
                move |s: &mut S, a: &mut Act, next: V, typing: Option<Typing>| {
                    let next = min.map_or(next, |lo| next.max(lo));
                    let next = max.map_or(next, |hi| next.min(hi));
                    let was = get.as_ref().map_or(value, |get| {
                        let m = get(s);
                        let was = m.value;
                        m.value = next;
                        m.typing = typing;
                        was
                    });
                    if next != was
                        && let Some(f) = &on_change
                    {
                        f(s, a, next);
                    }
                },
            )
        };
        // Keys can come faster than the view is built: the model is the truth.
        let now = {
            let get = get.clone();
            Rc::new(move |s: &mut S| {
                get.as_ref().map_or((value, typing), |g| {
                    let m = g(s);
                    (m.value, m.typing)
                })
            })
        };
        let typed_in = get.is_some();

        segs.iter()
            .enumerate()
            .map(|(slot, seg)| {
                let focused = !disabled && cx.is_focused(&seg.key);
                let number = seg.width > 0;
                let width = seg.width as usize;
                // The digits typed so far stand in for the value, right-aligned in its width.
                let typed = typing.filter(|tp| focused && tp.slot == slot).map(|tp| {
                    let words = if tp.count == 0 {
                        String::new()
                    } else {
                        format!("{:0n$}", tp.digits, n = tp.count as usize)
                    };
                    format!("{words:>width$}")
                });
                let mut pill = row()
                    .key(seg.key.clone())
                    .role(if number { Role::Slider } else { Role::Button })
                    .label(seg.name)
                    .value_text(seg.shown.clone())
                    .h(pill_h)
                    .pad_xy(6.0, 0.0)
                    .center()
                    .radius(nest.radius)
                    .fill(if focused {
                        selected_fill(t)
                    } else {
                        Color::TRANSPARENT
                    })
                    .hover_fill(if disabled {
                        Color::TRANSPARENT
                    } else if focused {
                        hover_selected(t)
                    } else {
                        hover(t)
                    })
                    .focus_ring(Color::TRANSPARENT)
                    .animate(quick(t))
                    .child(
                        text(typed.clone().unwrap_or_else(|| seg.shown.clone()))
                            .font_size(font)
                            .family(Family::Mono)
                            .weight(if focused {
                                t.text.weight.medium
                            } else {
                                t.text.weight.regular
                            })
                            .color(if typed.is_some() {
                                c.accent
                            } else {
                                c.text_strong
                            }),
                    );
                if !number {
                    pill = pill.press(t, Press::Standard);
                }
                if number {
                    pill = pill.range(
                        f64::from(seg.now),
                        f64::from(seg.min),
                        f64::from(seg.max),
                        1.0,
                    );
                }
                if disabled {
                    return pill;
                }

                let focus_self = seg.key.clone();
                let (press_seg, press_commit, press_now) =
                    (Rc::clone(seg), Rc::clone(&commit), Rc::clone(&now));
                let (key_seg, key_commit, key_now, keys) = (
                    Rc::clone(seg),
                    Rc::clone(&commit),
                    Rc::clone(&now),
                    Rc::clone(&keys),
                );
                let (blur_seg, blur_commit, blur_get) =
                    (Rc::clone(seg), Rc::clone(&commit), get.clone());
                pill = pill
                    .on_press_with(move |s, a| {
                        // A word segment flips with a press, as a button does.
                        if !number {
                            let (v, _) = press_now(s);
                            press_commit(s, a, (press_seg.step)(v, 1), None);
                        }
                        a.focus(focus_self.clone());
                    })
                    .on_key_with(move |s, a, ev: &KeyEvent| {
                        let m = ev.mods;
                        if m.cmd || m.ctrl || m.alt {
                            return false;
                        }
                        let seg = &key_seg;
                        let (v, typing) = key_now(s);
                        let mut chars = ev.key.chars();
                        let single = chars.next().filter(|_| chars.next().is_none());
                        let delta = match ev.key.as_str() {
                            "ArrowUp" => Some(1),
                            "ArrowDown" => Some(-1),
                            "PageUp" => Some(5),
                            "PageDown" => Some(-5),
                            _ => None,
                        };
                        if let Some(delta) = delta {
                            let from =
                                typed_number(typing, slot, seg).map_or(v, |n| (seg.set)(v, n));
                            key_commit(s, a, (seg.step)(from, delta), None);
                            return true;
                        }
                        let move_to =
                            |a: &mut Act, to: Option<usize>| match to.and_then(|i| keys.get(i)) {
                                Some(k) => {
                                    a.focus(k.clone());
                                    true
                                }
                                None => false,
                            };
                        match ev.key.as_str() {
                            "ArrowLeft" | "ArrowRight" => {
                                // The segments read along the line: the arrow toward its
                                // start goes back, mirrored right to left.
                                let back = (ev.key == "ArrowLeft") != a.rtl();
                                move_to(
                                    a,
                                    if back {
                                        slot.checked_sub(1)
                                    } else {
                                        Some(slot + 1)
                                    },
                                )
                            }
                            "Backspace" if number && typed_in => {
                                // An emptied segment hands Backspace to the one before it.
                                if typing.is_some_and(|tp| tp.slot == slot && tp.count == 0) {
                                    return move_to(a, slot.checked_sub(1)) || {
                                        a.view_unchanged();
                                        true
                                    };
                                }
                                key_commit(s, a, v, Some(erase_digit(typing, slot, seg.now)));
                                true
                            }
                            _ => {
                                let Some(ch) = single else {
                                    return false;
                                };
                                if let (true, Some(d)) = (number && typed_in, ch.to_digit(10)) {
                                    match type_digit(typing, slot, seg.width, seg.min, seg.cap, d) {
                                        Typed::Refused => a.view_unchanged(),
                                        Typed::Pending(tp) => key_commit(s, a, v, Some(tp)),
                                        Typed::Done(n) => {
                                            key_commit(s, a, (seg.set)(v, n), None);
                                            move_to(a, Some(slot + 1));
                                        }
                                    }
                                    return true;
                                }
                                // A separator after digits ends the segment early: `3/` is
                                // March, and the focus moves on.
                                if number && matches!(ch, '/' | '-' | '.' | ':' | ' ' | ',') {
                                    match typed_number(typing, slot, seg) {
                                        Some(n) => {
                                            key_commit(s, a, (seg.set)(v, n), None);
                                            move_to(a, Some(slot + 1));
                                        }
                                        None => a.view_unchanged(),
                                    }
                                    return true;
                                }
                                match seg.letter.as_ref().and_then(|f| f(v, ch)) {
                                    Some(next) => {
                                        key_commit(s, a, next, None);
                                        true
                                    }
                                    None => false,
                                }
                            }
                        }
                    })
                    .on_focus_change_with(move |s, a, has| {
                        // Leaving a segment keeps what its digits make, or puts the value back.
                        let Some(get) = blur_get.as_ref().filter(|_| !has) else {
                            return;
                        };
                        let m = *get(s);
                        if m.typing.is_some_and(|tp| tp.slot == slot) {
                            let next = typed_number(m.typing, slot, &blur_seg)
                                .map_or(m.value, |n| (blur_seg.set)(m.value, n));
                            blur_commit(s, a, next, None);
                        }
                    });
                if let Some(parse) = parse.clone().filter(|_| adjustable) {
                    let (paste_commit, paste_now) = (Rc::clone(&commit), Rc::clone(&now));
                    pill = pill.on_text_paste(move |s, a, words| {
                        let (v, _) = paste_now(s);
                        match parse(v, words) {
                            Some(next) => paste_commit(s, a, next, None),
                            None => a.view_unchanged(),
                        }
                    });
                }
                if adjustable {
                    let (adj_seg, adj_commit, adj_now) =
                        (Rc::clone(seg), Rc::clone(&commit), Rc::clone(&now));
                    pill = pill.on_adjust_with(move |s, a, adjust| {
                        let (v, _) = adj_now(s);
                        let seg = &adj_seg;
                        let next = match adjust {
                            Adjust::Increment => (seg.step)(v, 1),
                            Adjust::Decrement => (seg.step)(v, -1),
                            Adjust::Set(raw) if raw.is_finite() && number => (seg.set)(
                                v,
                                raw.round().clamp(f64::from(seg.min), f64::from(seg.max)) as u32,
                            ),
                            Adjust::Set(_) => return,
                        };
                        adj_commit(s, a, next, None);
                    });
                }
                pressable(t, pill, false).focus_ring(Color::TRANSPARENT)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(width: u32, min: u32, max: u32, keys: &[u32]) -> Typed {
        let mut typing = None;
        let mut last = Typed::Refused;
        for &d in keys {
            last = type_digit(typing, 0, width, min, max, d);
            typing = match last {
                Typed::Pending(tp) => Some(tp),
                _ => None,
            };
        }
        last
    }

    #[test]
    fn digits_complete_a_segment_refuse_and_start_again() {
        // A month: 4 is complete at once, 1 waits for a second digit, 00 is refused.
        assert_eq!(typed(2, 1, 12, &[4]), Typed::Done(4));
        assert!(matches!(typed(2, 1, 12, &[1]), Typed::Pending(_)));
        assert_eq!(typed(2, 1, 12, &[1, 2]), Typed::Done(12));
        assert_eq!(typed(2, 1, 12, &[0, 0]), Typed::Refused);
        // Past the highest, the segment starts again at the digit: 1 then 3 is March.
        assert_eq!(typed(2, 1, 12, &[1, 3]), Typed::Done(3));
        // An hour of a 24-hour clock takes 00; a minute is complete at 7.
        assert_eq!(typed(2, 0, 23, &[0, 0]), Typed::Done(0));
        assert_eq!(typed(2, 0, 59, &[7]), Typed::Done(7));
        // A year waits for its four digits.
        assert!(matches!(typed(4, 1, 9999, &[2, 0, 2]), Typed::Pending(_)));
        assert_eq!(typed(4, 1, 9999, &[2, 0, 2, 6]), Typed::Done(2026));
        // A digit typed into another segment starts afresh.
        let other = Some(Typing {
            slot: 1,
            digits: 1,
            count: 1,
        });
        assert_eq!(type_digit(other, 0, 2, 1, 12, 5), Typed::Done(5));
    }

    #[test]
    fn a_typed_day_takes_31_and_is_pulled_back_into_the_month() {
        use crate::{DateOrder, DateValue};
        let feb = DateValue::new(2027, 2, 28);
        let keys = ["d", "m", "y"].map(String::from);
        let segs = crate::date_picker::date_segments(feb, DateOrder::Dmy, keys, |v| v, |_, d| d);
        let day = &segs[0];
        assert_eq!((day.name, day.max, day.cap), ("Day", 28, 31));
        // "31" and "29" are whole days, not a 3 or a 2 that jump on to the month.
        for (keys, want) in [(&[3, 1], 28), (&[2, 9], 28), (&[1, 5], 15)] {
            let Typed::Done(n) = typed(day.width, day.min, day.cap, keys) else {
                panic!("{keys:?} should complete the day");
            };
            assert_eq!((day.set)(feb, n), DateValue::new(2027, 2, want));
        }
    }

    #[test]
    fn backspace_drops_one_digit() {
        let tp = erase_digit(None, 0, 2026);
        assert_eq!((tp.digits, tp.count), (202, 3));
        let tp = erase_digit(Some(tp), 0, 2026);
        assert_eq!((tp.digits, tp.count), (20, 2));
        let tp = erase_digit(None, 0, 7);
        assert_eq!((tp.digits, tp.count), (0, 0));
    }
}
