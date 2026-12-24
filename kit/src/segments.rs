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
    Handler, Inset, Press, Pressing, hover, hover_selected, pressable, quick, selected_fill,
};

/// The value a letter key makes in a word segment, if the letter means anything there.
type Letter<V> = Rc<dyn Fn(V, char) -> Option<V>>;

/// One segment as the engine sees it. A number segment (`width > 0`) holds `min..=max` and is
/// typed in; a word segment (`width == 0`, AM/PM) is stepped, pressed or set by a letter.
pub(crate) struct Seg<V> {
    pub key: String,
    /// What assistive tools call the segment, from the app.
    pub name: String,
    pub width: u32,
    pub shown: String,
    pub now: u32,
    pub min: u32,
    pub max: u32,
    /// The highest number typing takes, at least `max`: a day takes 31 whatever month is shown,
    /// and `set` pulls it back into the month.
    pub cap: u32,
    /// A number typed in may not fit the value now (a day past the end of the month shown); the
    /// field keeps it and tries it again as the other segments are set.
    pub held: bool,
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

/// A number typed into a held segment ([`Seg::held`]) at `slot`, tried again as the other
/// segments are set: `31` typed before the month is March stays 31 once it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Wanted {
    slot: usize,
    n: u32,
}

/// What a segmented field keeps between keys: its value, the digits typed so far into a
/// segment, and a day typed before its month. A field bound to it
/// ([`DateField::bind`](crate::DateField::bind), [`TimeField::bind`](crate::TimeField::bind))
/// is typed in; [`DatePickerModel`](crate::DatePickerModel) and
/// [`DateRangeModel`](crate::DateRangeModel) hold one for their fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SegmentedModel<V> {
    value: V,
    typing: Option<Typing>,
    wanted: Option<Wanted>,
}

impl<V: Copy> SegmentedModel<V> {
    /// A model holding `value`, nothing typed.
    pub fn new(value: V) -> SegmentedModel<V> {
        SegmentedModel {
            value,
            typing: None,
            wanted: None,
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
        self.wanted = None;
    }

    /// Whether a segment holds digits that are not the value yet.
    pub fn is_typing(&self) -> bool {
        self.typing.is_some()
    }
}

/// The value of `ch` as a decimal digit: ASCII, and the other decimal digits of Unicode whose
/// ten run in a block (Arabic-Indic, Extended Arabic-Indic, Devanagari, Bengali, Thai,
/// fullwidth and more), so a field takes the digits of the keyboard a person types with.
pub(crate) fn decimal_digit(ch: char) -> Option<u32> {
    if let Some(d) = ch.to_digit(10) {
        return Some(d);
    }
    if !ch.is_numeric() {
        return None;
    }
    // The zero of each run of ten decimal digits (Unicode category Nd) in the planes a
    // keyboard types from.
    const ZEROS: [u32; 24] = [
        0x0660, 0x06F0, 0x07C0, 0x0966, 0x09E6, 0x0A66, 0x0AE6, 0x0B66, 0x0BE6, 0x0C66, 0x0CE6,
        0x0D66, 0x0DE6, 0x0E50, 0x0ED0, 0x0F20, 0x1040, 0x1090, 0x17E0, 0x1810, 0x1946, 0x19D0,
        0xA8D0, 0xFF10,
    ];
    let c = u32::from(ch);
    ZEROS
        .iter()
        .find(|&&zero| (zero..zero + 10).contains(&c))
        .map(|&zero| c - zero)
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

/// A value held to a field's bounds.
pub(crate) type Fit<V> = Rc<dyn Fn(V) -> V>;

/// Holds a value between `min` and `max`; `None` with no bound.
pub(crate) fn fit_between<V: Copy + Ord + 'static>(
    (min, max): (Option<V>, Option<V>),
) -> Option<Fit<V>> {
    if min.is_none() && max.is_none() {
        return None;
    }
    Some(Rc::new(move |v: V| {
        let v = min.map_or(v, |lo| v.max(lo));
        max.map_or(v, |hi| v.min(hi))
    }))
}

/// Whether `v` is past `min` or `max`.
pub(crate) fn out_of<V: Ord>(v: V, (min, max): (Option<V>, Option<V>)) -> bool {
    min.is_some_and(|lo| v < lo) || max.is_some_and(|hi| v > hi)
}

/// What a paste holds for a dated or timed field: its numbers, the words right after the last
/// one, and whether it reads as a clock.
pub(crate) struct Pasted {
    /// The runs of decimal digits of any script, in order: `2026-05-01T09:30` is 2026, 5, 1,
    /// 9, 30.
    pub nums: Vec<u32>,
    /// The letters (and dots) right after the last number, in lower case: `pm` in `2:30 PM`,
    /// nothing in `2:30 Europe/Paris`.
    pub tail: String,
    /// A `:` follows the first number: `10:11:12` is a time, not a date.
    pub clock: bool,
}

impl Pasted {
    /// The half of the day the words after the last number name: the field's own words for
    /// it (`words`: the morning, the afternoon), or `am`, `a.m.`, `a`, `pm`, `p.m.`, `p`.
    pub fn period(&self, words: Option<&[String; 2]>) -> Option<bool> {
        let tail = self.tail.as_str();
        if tail.is_empty() {
            return None;
        }
        if let Some([am, pm]) = words {
            if am.to_lowercase() == tail {
                return Some(false);
            }
            if pm.to_lowercase() == tail {
                return Some(true);
            }
        }
        match tail {
            "a" | "am" | "a.m." | "a.m" => Some(false),
            "p" | "pm" | "p.m." | "p.m" => Some(true),
            _ => None,
        }
    }
}

/// Reads `text` for its numbers ([`Pasted`]); `None` for a run too long for a `u32`.
pub(crate) fn pasted_numbers(text: &str) -> Option<Pasted> {
    let mut nums = Vec::new();
    let mut run: Option<u32> = None;
    // The letters after the last number, while they are one run.
    let mut tail = String::new();
    let mut tail_open = false;
    let mut clock = false;
    for ch in text.chars() {
        if let Some(d) = decimal_digit(ch) {
            run = Some(run.unwrap_or(0).checked_mul(10)?.checked_add(d)?);
            continue;
        }
        if let Some(n) = run.take() {
            if nums.is_empty() {
                clock = ch == ':';
            }
            nums.push(n);
            tail.clear();
            tail_open = true;
        }
        if !tail_open {
            continue;
        }
        if ch.is_alphabetic() || ch == '.' {
            tail.extend(ch.to_lowercase());
        } else if !(ch.is_whitespace() && tail.is_empty()) {
            tail_open = false;
        }
    }
    if let Some(n) = run {
        nums.push(n);
        tail.clear();
    }
    Some(Pasted { nums, tail, clock })
}

/// The value, what is typed, and a held number: what the engine reads from the model and
/// writes back.
#[derive(Clone, Copy)]
struct Now<V> {
    value: V,
    typing: Option<Typing>,
    wanted: Option<Wanted>,
}

/// The segments of one field: its value, what is typed, and where it goes.
pub(crate) struct Segments<S, V> {
    pub value: V,
    pub typing: Option<Typing>,
    pub wanted: Option<Wanted>,
    pub get: Option<Getter<S, SegmentedModel<V>>>,
    pub on_change: Option<Handler<S, V>>,
    pub disabled: bool,
    /// Holds a stepped value to the field's bounds. A value typed or pasted is kept as it is,
    /// and the field shows it invalid when it is past them.
    pub fit: Option<Fit<V>>,
    /// Reads a whole value pasted into the field.
    pub parse: Option<Parse<V>>,
}

/// What the group round a field's segments takes: a whole value pasted while the focus is
/// anywhere in it, and the focus leaving it, which forgets a held number.
pub(crate) struct Group<S>(Option<(PasteHandler<S>, BlurHandler<S>)>);

type PasteHandler<S> = Rc<dyn Fn(&mut S, &mut Act, &str)>;
type BlurHandler<S> = Rc<dyn Fn(&mut S, &mut Act, bool)>;

impl<S: 'static> Group<S> {
    /// Puts the handlers on `group`, the element that holds the segments.
    pub fn on(&self, group: El<S>) -> El<S> {
        let Some((paste, blur)) = &self.0 else {
            return group;
        };
        let (paste, blur) = (Rc::clone(paste), Rc::clone(blur));
        group
            .on_text_paste(move |s, a, words| paste(s, a, words))
            .on_focus_change_with(move |s, a, has| blur(s, a, has))
    }
}

impl<S: 'static, V: Copy + PartialEq + 'static> Segments<S, V> {
    /// The segments of a field showing `value`, unbound.
    pub fn new(value: V) -> Segments<S, V> {
        Segments {
            value,
            typing: None,
            wanted: None,
            get: None,
            on_change: None,
            disabled: false,
            fit: None,
            parse: None,
        }
    }

    /// Shows `model` and keeps it.
    pub fn bind(&mut self, model: &SegmentedModel<V>, get: Getter<S, SegmentedModel<V>>) {
        self.value = model.value;
        self.typing = model.typing;
        self.wanted = model.wanted;
        self.get = Some(get);
    }

    /// Draws `segs`, in order, with their keys, as pills in a field of `size`, and what the
    /// group round them takes ([`Group::on`]). The arrows across the field (mirrored right to
    /// left), a separator typed after digits, and a complete segment move the focus along this
    /// order; Backspace in an empty segment goes back one. A step is held to the bounds
    /// (`fit`); what is typed or pasted is kept as it is.
    pub fn pills(self, cx: &Cx, segs: Vec<Seg<V>>, size: InputSize) -> (Vec<El<S>>, Group<S>) {
        let t = cx.theme();
        let c = &t.colors;
        let font = crate::look::input_font_size(t);
        // A pill sits in its field as the field's own buttons do: at its inset, concentric.
        let nest = Inset::of(t);
        let pill_h = size.action().resolved_height(t);
        let keys: Rc<[String]> = segs.iter().map(|s| s.key.clone()).collect();
        let segs: Rc<[Seg<V>]> = segs.into();
        let (value, typing, wanted, disabled) =
            (self.value, self.typing, self.wanted, self.disabled);
        let get = self.get;
        let on_change = self.on_change;
        let fit = self.fit;
        let adjustable = get.is_some() || on_change.is_some();
        let typed_in = get.is_some();
        // Keeps the new state in the model, and tells the app when the value changed.
        let commit = {
            let get = get.clone();
            Rc::new(move |s: &mut S, a: &mut Act, next: Now<V>| {
                let was = get.as_ref().map_or(value, |get| {
                    let m = get(s);
                    let was = m.value;
                    m.value = next.value;
                    m.typing = next.typing;
                    m.wanted = next.wanted;
                    was
                });
                if next.value != was
                    && let Some(f) = &on_change
                {
                    f(s, a, next.value);
                }
            })
        };
        // Keys can come faster than the view is built: the model is the truth.
        let now = {
            let get = get.clone();
            Rc::new(move |s: &mut S| {
                get.as_ref().map_or(
                    Now {
                        value,
                        typing,
                        wanted,
                    },
                    |g| {
                        let m = g(s);
                        Now {
                            value: m.value,
                            typing: m.typing,
                            wanted: m.wanted,
                        }
                    },
                )
            })
        };
        // The held number tried again on `v`, unless it is the segment at `slot` that changed.
        let again = {
            let segs = Rc::clone(&segs);
            Rc::new(
                move |v: V, wanted: Option<Wanted>, slot: usize| match wanted {
                    Some(w) if w.slot != slot => (segs[w.slot].set)(v, w.n),
                    _ => v,
                },
            )
        };
        // Number `n` set in the segment at `slot`: kept when the segment is held.
        let set_in = {
            let (segs, again) = (Rc::clone(&segs), Rc::clone(&again));
            Rc::new(move |st: Now<V>, slot: usize, n: u32| {
                let seg = &segs[slot];
                let wanted = if seg.held {
                    Some(Wanted { slot, n })
                } else {
                    st.wanted
                };
                Now {
                    value: again((seg.set)(st.value, n), wanted, slot),
                    typing: None,
                    wanted,
                }
            })
        };
        // A step of the segment at `slot`, held to the bounds; it forgets a number held there.
        let step_in = {
            let (segs, again, set_in) = (Rc::clone(&segs), Rc::clone(&again), Rc::clone(&set_in));
            let fit = fit.clone();
            Rc::new(move |st: Now<V>, slot: usize, delta: i32| {
                let seg = &segs[slot];
                let st = match typed_number(st.typing, slot, seg) {
                    Some(n) => set_in(st, slot, n),
                    None => st,
                };
                let wanted = st.wanted.filter(|w| w.slot != slot);
                let v = again((seg.step)(st.value, delta), wanted, slot);
                Now {
                    value: fit.as_ref().map_or(v, |f| f(v)),
                    typing: None,
                    wanted,
                }
            })
        };

        let pills = segs
            .iter()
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
                    .role(Role::SpinButton)
                    .label(seg.name.clone())
                    .value_text(seg.shown.clone())
                    .h(pill_h)
                    .pad_xy(Inset::GAP, 0.0)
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
                if number {
                    pill = pill.range(
                        f64::from(seg.now),
                        f64::from(seg.min),
                        f64::from(seg.max),
                        1.0,
                    );
                } else {
                    pill = pill.press(t, Press::Standard);
                }
                if disabled {
                    return pill;
                }

                let focus_self = seg.key.clone();
                let (press_step, press_commit, press_now) =
                    (Rc::clone(&step_in), Rc::clone(&commit), Rc::clone(&now));
                let (key_segs, key_commit, key_now, keys) = (
                    Rc::clone(&segs),
                    Rc::clone(&commit),
                    Rc::clone(&now),
                    Rc::clone(&keys),
                );
                let (key_set, key_step) = (Rc::clone(&set_in), Rc::clone(&step_in));
                let (blur_segs, blur_commit, blur_get, blur_set) = (
                    Rc::clone(&segs),
                    Rc::clone(&commit),
                    get.clone(),
                    Rc::clone(&set_in),
                );
                pill = pill
                    .on_press_with(move |s, a| {
                        // A word segment flips with a press, as a button does.
                        if !number {
                            let st = press_now(s);
                            press_commit(s, a, press_step(st, slot, 1));
                        }
                        a.focus(focus_self.clone());
                    })
                    .on_key_with(move |s, a, ev: &KeyEvent| {
                        let m = ev.mods;
                        let seg = &key_segs[slot];
                        let st = key_now(s);
                        // Alt+Down opens what the field opens: the digits typed are the value
                        // first, then the key goes on to the field.
                        if m.alt && !m.cmd && !m.ctrl && ev.key == "ArrowDown" {
                            if let Some(n) = typed_number(st.typing, slot, seg) {
                                key_commit(s, a, key_set(st, slot, n));
                            }
                            return false;
                        }
                        if m.cmd || m.ctrl || m.alt {
                            return false;
                        }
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
                            key_commit(s, a, key_step(st, slot, delta));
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
                                if st.typing.is_some_and(|tp| tp.slot == slot && tp.count == 0) {
                                    return move_to(a, slot.checked_sub(1)) || {
                                        a.view_unchanged();
                                        true
                                    };
                                }
                                let typing = Some(erase_digit(st.typing, slot, seg.now));
                                key_commit(s, a, Now { typing, ..st });
                                true
                            }
                            _ => {
                                let Some(ch) = single else {
                                    return false;
                                };
                                if let (true, Some(d)) = (number && typed_in, decimal_digit(ch)) {
                                    match type_digit(
                                        st.typing, slot, seg.width, seg.min, seg.cap, d,
                                    ) {
                                        Typed::Refused => a.view_unchanged(),
                                        Typed::Pending(tp) => key_commit(
                                            s,
                                            a,
                                            Now {
                                                typing: Some(tp),
                                                ..st
                                            },
                                        ),
                                        Typed::Done(n) => {
                                            key_commit(s, a, key_set(st, slot, n));
                                            move_to(a, Some(slot + 1));
                                        }
                                    }
                                    return true;
                                }
                                // A separator after digits ends the segment early: `3/` is
                                // March, and the focus moves on.
                                if number && matches!(ch, '/' | '-' | '.' | ':' | ' ' | ',') {
                                    match typed_number(st.typing, slot, seg) {
                                        Some(n) => {
                                            key_commit(s, a, key_set(st, slot, n));
                                            move_to(a, Some(slot + 1));
                                        }
                                        None => a.view_unchanged(),
                                    }
                                    return true;
                                }
                                match seg.letter.as_ref().and_then(|f| f(st.value, ch)) {
                                    Some(value) => {
                                        key_commit(
                                            s,
                                            a,
                                            Now {
                                                value,
                                                typing: None,
                                                ..st
                                            },
                                        );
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
                            let st = Now {
                                value: m.value,
                                typing: m.typing,
                                wanted: m.wanted,
                            };
                            let next = match typed_number(m.typing, slot, &blur_segs[slot]) {
                                Some(n) => blur_set(st, slot, n),
                                None => Now { typing: None, ..st },
                            };
                            blur_commit(s, a, next);
                        }
                    });
                if adjustable {
                    let (adj_segs, adj_commit, adj_now, adj_step, adj_again) = (
                        Rc::clone(&segs),
                        Rc::clone(&commit),
                        Rc::clone(&now),
                        Rc::clone(&step_in),
                        Rc::clone(&again),
                    );
                    let adj_fit = fit.clone();
                    pill = pill.on_adjust_with(move |s, a, adjust| {
                        let st = adj_now(s);
                        let seg = &adj_segs[slot];
                        let next = match adjust {
                            Adjust::Increment => adj_step(st, slot, 1),
                            Adjust::Decrement => adj_step(st, slot, -1),
                            Adjust::Set(raw) if raw.is_finite() && number => {
                                let n = raw.round().clamp(f64::from(seg.min), f64::from(seg.max));
                                // A number held in another segment stays, as for a step.
                                let wanted = st.wanted.filter(|w| w.slot != slot);
                                let v = adj_again((seg.set)(st.value, n as u32), wanted, slot);
                                Now {
                                    value: adj_fit.as_ref().map_or(v, |f| f(v)),
                                    typing: None,
                                    wanted,
                                }
                            }
                            Adjust::Set(_) => return,
                        };
                        adj_commit(s, a, next);
                    });
                }
                pressable(t, pill, false).focus_ring(Color::TRANSPARENT)
            })
            .collect();

        let group = match (self.parse, get.is_some() && !disabled) {
            (Some(parse), true) => {
                let (paste_commit, paste_now) = (Rc::clone(&commit), Rc::clone(&now));
                let paste: PasteHandler<S> = Rc::new(move |s, a, words| {
                    let st = paste_now(s);
                    match parse(st.value, words) {
                        Some(value) => paste_commit(
                            s,
                            a,
                            Now {
                                value,
                                typing: None,
                                wanted: None,
                            },
                        ),
                        None => a.view_unchanged(),
                    }
                });
                let (blur_commit, blur_now) = (Rc::clone(&commit), Rc::clone(&now));
                let blur: BlurHandler<S> = Rc::new(move |s, a, has| {
                    let st = blur_now(s);
                    if !has && st.wanted.is_some() {
                        blur_commit(s, a, Now { wanted: None, ..st });
                    }
                });
                Group(Some((paste, blur)))
            }
            _ => Group(None),
        };
        (pills, group)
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
        let names = ["Y", "M", "D"].map(String::from);
        let segs =
            crate::date_picker::date_segments(feb, DateOrder::Dmy, keys, &names, |v| v, |_, d| d);
        let day = &segs[0];
        assert_eq!((day.name.as_str(), day.max, day.cap), ("D", 28, 31));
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
