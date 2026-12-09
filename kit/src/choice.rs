//! What a group of choices shares: a choice, a tone, and the keys that walk a group.

use weft::{Act, Builtin, Cx, El, KeyEvent};

/// How serious a notice, a badge or a status is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    /// Default unemphasised tone.
    #[default]
    Neutral,
    /// Primary theme accent tone.
    Accent,
    /// Positive or completed state tone.
    Success,
    /// Cautionary state tone.
    Warning,
    /// Error or destructive action tone.
    Danger,
}

/// One choice of a radio group, a segmented control or a list: its words, which the app gives,
/// and whether it can be taken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    /// Visible and accessible label for this choice.
    pub label: String,
    /// Optional leading vector icon (rendered by controls like [`Segmented`](crate::Segmented)).
    pub icon: Option<Builtin>,
    /// Whether this choice cannot be selected.
    pub disabled: bool,
}

impl Choice {
    /// Creates an enabled choice with the given label.
    pub fn new(label: impl Into<String>) -> Choice {
        Choice {
            label: label.into(),
            icon: None,
            disabled: false,
        }
    }

    /// Sets an optional leading vector icon for rich segmented controls.
    pub fn icon(mut self, glyph: Builtin) -> Choice {
        self.icon = Some(glyph);
        self
    }

    /// Marks the choice disabled when `true`.
    pub fn disabled(mut self, disabled: bool) -> Choice {
        self.disabled = disabled;
        self
    }
}

impl From<&str> for Choice {
    fn from(label: &str) -> Choice {
        Choice::new(label)
    }
}

impl From<String> for Choice {
    fn from(label: String) -> Choice {
        Choice::new(label)
    }
}

impl From<&String> for Choice {
    fn from(label: &String) -> Choice {
        Choice::new(label.as_str())
    }
}

/// Which arrow keys walk a group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Axis {
    Horizontal,
    /// Up and Down: a list stacked top to bottom.
    Vertical,
    /// Both: a radio group is walked by any arrow.
    Both,
}

/// Where a key takes the choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Move {
    Previous,
    Next,
    First,
    Last,
}

/// The move a key asks for, when it asks for one and no chord is held. The left arrow is the
/// way forward in a group laid out right to left (`rtl`).
pub(crate) fn key_move(ev: &KeyEvent, axis: Axis, rtl: bool) -> Option<Move> {
    let m = ev.mods;
    if m.cmd || m.ctrl || m.alt {
        return None;
    }
    let across = axis != Axis::Vertical;
    let down = axis != Axis::Horizontal;
    match ev.key.as_str() {
        "ArrowLeft" if across => Some(if rtl { Move::Next } else { Move::Previous }),
        "ArrowRight" if across => Some(if rtl { Move::Previous } else { Move::Next }),
        "ArrowUp" if down => Some(Move::Previous),
        "ArrowDown" if down => Some(Move::Next),
        "Home" => Some(Move::First),
        "End" => Some(Move::Last),
        _ => None,
    }
}

/// The choice a move reaches from `from`, skipping those that are disabled; the ends are
/// joined, so the last is followed by the first. `None` when no choice can be taken.
pub(crate) fn reach(choices: &[Choice], from: Option<usize>, mv: Move) -> Option<usize> {
    let n = choices.len();
    if n == 0 {
        return None;
    }
    let open = |i: &usize| !choices[*i].disabled;
    match mv {
        Move::First => (0..n).find(open),
        Move::Last => (0..n).rev().find(open),
        Move::Next => {
            let start = from.map_or(0, |f| f + 1);
            (0..n).map(|k| (start + k) % n).find(open)
        }
        Move::Previous => {
            let start = from.unwrap_or(0);
            (1..=n).map(|k| (start + n - k % n) % n).find(open)
        }
    }
}

/// The Tab stop of a single-select list of `count` options keyed by `key_of`: `current`, else
/// the option in focus, else the first. Only the stop takes the focus by Tab; the arrows walk
/// the rest ([`roving_keys`]), and the option they pick becomes `current`, so the focus they
/// ask for lands once the view runs again.
pub(crate) fn roving_stop(
    cx: &Cx,
    count: usize,
    key_of: impl Fn(usize) -> String,
    current: Option<usize>,
) -> usize {
    current
        .filter(|&i| i < count)
        .or_else(|| (0..count).find(|&i| cx.is_focused(&key_of(i))))
        .unwrap_or(0)
}

/// Up and Down, Home and End on `list` walk its `count` options from the Tab stop `from`, the
/// ends joined: `pick` gets the option reached, and that option takes the focus.
pub(crate) fn roving_keys<S: 'static>(
    list: El<S>,
    count: usize,
    from: usize,
    key_of: impl Fn(usize) -> String + 'static,
    pick: impl Fn(&mut S, &mut Act, usize) + 'static,
) -> El<S> {
    if count == 0 {
        return list;
    }
    list.on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
        let Some(mv) = key_move(ev, Axis::Vertical, a.rtl()) else {
            return false;
        };
        let to = match mv {
            Move::First => 0,
            Move::Last => count - 1,
            Move::Next => (from + 1) % count,
            Move::Previous => (from + count - 1) % count,
        };
        pick(s, a, to);
        a.focus(key_of(to));
        true
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choices(disabled: &[bool]) -> Vec<Choice> {
        disabled
            .iter()
            .map(|&d| Choice::new("x").disabled(d))
            .collect()
    }

    #[test]
    fn a_move_wraps_and_skips_what_is_disabled() {
        let c = choices(&[false, true, false]);
        assert_eq!(reach(&c, Some(0), Move::Next), Some(2));
        assert_eq!(reach(&c, Some(2), Move::Next), Some(0));
        assert_eq!(reach(&c, Some(0), Move::Previous), Some(2));
        assert_eq!(reach(&c, Some(2), Move::Previous), Some(0));
        assert_eq!(reach(&c, None, Move::Next), Some(0));
        assert_eq!(reach(&c, Some(1), Move::First), Some(0));
        assert_eq!(reach(&c, Some(0), Move::Last), Some(2));
    }

    #[test]
    fn nothing_is_reached_when_all_are_disabled() {
        let c = choices(&[true, true]);
        assert_eq!(reach(&c, Some(0), Move::Next), None);
        assert_eq!(reach(&[], None, Move::First), None);
    }
}
