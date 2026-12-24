//! The keys and the sheet of a phone.

use std::rc::Rc;

use weft::motion::Transition;
use weft::{
    Act, Align, Builtin, Color, Cx, Direction, El, Icon, Justify, Key, KeyEvent, Role, col, el,
    icon, rich, row, span, text,
};

use crate::avatar::Avatar;
use crate::devices::phone::{key_held, solid_states, tile_step};
use crate::look::{
    Action, Handler, Inset, Press, Pressing, expand_spring, held, held_surface, hover,
    hover_surface, pressable, quick, scaled, text_scale,
};

/// How far the keys and their words grow with the text: a phone's keys have only so much room.
const KEY_GROWTH: f32 = 1.3;

// ---------------------------------------------------------------------------
// Keypad
// ---------------------------------------------------------------------------

/// What a [`Keypad`] is for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KeypadStyle {
    /// A telephone's: the digits with their letters, `*` and `#`.
    #[default]
    Dial,
    /// A passcode's: the digits, and a key that takes the last one back.
    Passcode,
}

const DIAL: [(char, &str); 12] = [
    ('1', ""),
    ('2', "ABC"),
    ('3', "DEF"),
    ('4', "GHI"),
    ('5', "JKL"),
    ('6', "MNO"),
    ('7', "PQRS"),
    ('8', "TUV"),
    ('9', "WXYZ"),
    ('*', ""),
    ('0', "+"),
    ('#', ""),
];

/// The round keys of a phone's dialler or lock. The digits can be typed while the focus is in
/// it. What was typed is the app's to show.
pub struct Keypad<S> {
    key: Key,
    name: String,
    style: KeypadStyle,
    on_key: Option<Handler<S, char>>,
    delete: Option<(String, Action<S>)>,
}

impl<S: 'static> Keypad<S> {
    /// A dialling keypad named `name`.
    pub fn new(key: impl Into<Key>, name: impl Into<String>) -> Keypad<S> {
        Keypad {
            key: key.into(),
            name: name.into(),
            style: KeypadStyle::Dial,
            on_key: None,
            delete: None,
        }
    }

    /// What it is for.
    pub fn style(mut self, style: KeypadStyle) -> Self {
        self.style = style;
        self
    }

    /// Called with the digit, `*` or `#` of a key that is pressed or typed.
    pub fn on_key(mut self, f: impl Fn(&mut S, &mut Act, char) + 'static) -> Self {
        self.on_key = Some(Rc::new(f));
        self
    }

    /// Shows a key named `name` that takes the last digit back (also Backspace).
    pub fn on_delete(
        mut self,
        name: impl Into<String>,
        f: impl Fn(&mut S, &mut Act) + 'static,
    ) -> Self {
        self.delete = Some((name.into(), Rc::new(f)));
        self
    }

    /// Builds the keypad.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let passcode = self.style == KeypadStyle::Passcode;
        let prefix = self.key.to_string();
        let id = {
            let prefix = prefix.clone();
            move |ch: char| format!("{prefix}:{ch}")
        };
        // The keys in reading order, `None` where there is no key.
        let mut cells: Vec<Option<(char, &str)>> = DIAL.iter().map(|&k| Some(k)).collect();
        if passcode {
            cells[9] = None;
            cells[10] = Some(('0', ""));
            cells[11] = None;
        }
        let delete_at = self.delete.as_ref().map(|_| 11);
        if delete_at.is_some() && !passcode {
            cells.extend([None, None, None]);
        }
        let delete_at = delete_at.map(|at| if passcode { at } else { 14 });
        let keys: Rc<[Option<String>]> = cells
            .iter()
            .enumerate()
            .map(|(i, cell)| {
                if Some(i) == delete_at {
                    Some(format!("{prefix}:delete"))
                } else {
                    cell.map(|(ch, _)| id(ch))
                }
            })
            .collect();

        let size = 68.0 * text_scale(t).min(KEY_GROWTH);
        let arrows = |i: usize, key_el: El<S>| -> El<S> {
            let keys = keys.clone();
            key_el.on_key_with(move |_, a: &mut Act, ev: &KeyEvent| {
                if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt {
                    return false;
                }
                let mut at = i;
                // Past the places with no key.
                while let Some(to) = tile_step(at, keys.len(), 3, &ev.key, false) {
                    if let Some(to_key) = &keys[to] {
                        a.focus(to_key.clone());
                        return true;
                    }
                    if to == at {
                        break;
                    }
                    at = to;
                }
                false
            })
        };
        let round = |key: String| {
            row()
                .key(key)
                .size(size, size)
                .radius(size / 2.0)
                .align(Align::Center)
                .justify(Justify::Center)
        };

        // A telephone's keys run left to right in every language.
        let mut grid = col()
            .key(self.key)
            .dir(Direction::Ltr)
            .role(Role::Group)
            .label(self.name)
            .gap(12.0)
            .align_self(Align::Center);
        for (row_at, line) in cells.chunks(3).enumerate() {
            let mut across = row().gap(18.0);
            for (col_at, cell) in line.iter().enumerate() {
                let i = row_at * 3 + col_at;
                if Some(i) == delete_at {
                    let Some((name, action)) = &self.delete else {
                        continue;
                    };
                    let action = action.clone();
                    let key = pressable(t, round(format!("{prefix}:delete")), false)
                        .role(Role::Button)
                        .label(name.clone())
                        .hover_fill(hover(t))
                        .pressed_fill(held(t))
                        .press(t, Press::Compact)
                        .on_press_with(move |s, a| action(s, a))
                        .child(
                            icon(Builtin::ArrowLeft)
                                .size(24.0)
                                .color(c.text_strong)
                                .el()
                                .a11y_hidden(true),
                        );
                    across = across.child(arrows(i, key));
                    continue;
                }
                let Some(&(ch, letters)) = cell.as_ref() else {
                    across = across.child(el().size(size, size));
                    continue;
                };
                let mut face = col().align(Align::Center).child(
                    rich([span(ch.to_string()).tabular_nums()])
                        .font_size(scaled(t, 27.0).min(27.0 * KEY_GROWTH))
                        .color(c.text_strong),
                );
                if !passcode && !letters.is_empty() {
                    face = face.child(
                        text(letters)
                            .font_size(scaled(t, 9.0))
                            .weight(t.text.weight.semibold)
                            .letter_spacing(1.0)
                            .color(c.text_muted)
                            .a11y_hidden(true),
                    );
                }
                let mut key = pressable(t, round(id(ch)), false)
                    .role(Role::Button)
                    .label(ch.to_string())
                    .fill(c.sunken)
                    .hover_fill(hover_surface(t, c.sunken))
                    .pressed_fill(key_held(t, c.sunken))
                    .press(t, Press::Compact)
                    .child(face);
                if let Some(f) = self.on_key.clone() {
                    key = key.on_press_with(move |s, a| f(s, a, ch));
                }
                across = across.child(arrows(i, key));
            }
            grid = grid.child(across);
        }
        let on_key = self.on_key;
        let delete = self.delete.map(|d| d.1);
        grid.on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
            if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt {
                return false;
            }
            if ev.key == "Backspace" || ev.key == "Delete" {
                let Some(delete) = &delete else {
                    return false;
                };
                delete(s, a);
                return true;
            }
            let mut chars = ev.key.chars();
            let (Some(ch), None) = (chars.next(), chars.next()) else {
                return false;
            };
            let allowed = ch.is_ascii_digit() || (!passcode && matches!(ch, '*' | '#'));
            let (true, Some(f)) = (allowed, &on_key) else {
                return false;
            };
            f(s, a, ch);
            a.focus(id(ch));
            true
        })
    }
}

// ---------------------------------------------------------------------------
// Soft keyboard
// ---------------------------------------------------------------------------

/// A key of a [`SoftKeyboard`] that was tapped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SoftTap {
    /// A letter, digit or sign, as it is to be typed.
    Text(String),
    /// The shift key.
    Shift,
    /// The delete key.
    Delete,
    /// The key that goes between letters and numbers.
    Layer,
    /// The space bar.
    Space,
    /// The enter key.
    Enter,
}

/// The words of a [`SoftKeyboard`].
#[derive(Clone, Debug)]
pub struct SoftKeyboardLabels {
    /// The keyboard's name.
    pub name: String,
    /// The shift key.
    pub shift: String,
    /// The delete key.
    pub delete: String,
    /// On the key that shows the numbers ("123").
    pub numbers: String,
    /// On the key that shows the letters.
    pub letters: String,
    /// On the space bar.
    pub space: String,
    /// On the enter key.
    pub enter: String,
}

const LETTERS: [&str; 3] = ["qwertyuiop", "asdfghjkl", "zxcvbnm"];
const NUMBERS: [&str; 3] = ["1234567890", "-/:;()$&@\"", ".,?!'"];

/// The keyboard on a phone's screen. It shows the key that is down: the one named with
/// [`SoftKeyboard::pressed`], and typing its character while the focus is in it taps it.
pub struct SoftKeyboard<S> {
    key: Key,
    labels: SoftKeyboardLabels,
    rows: Option<[String; 3]>,
    numbers: bool,
    shift: bool,
    pressed: Option<String>,
    width: f32,
    on_tap: Option<Handler<S, SoftTap>>,
}

impl<S: 'static> SoftKeyboard<S> {
    /// A keyboard showing the Latin letters.
    pub fn new(key: impl Into<Key>, labels: SoftKeyboardLabels) -> SoftKeyboard<S> {
        SoftKeyboard {
            key: key.into(),
            labels,
            rows: None,
            numbers: false,
            shift: false,
            pressed: None,
            width: 320.0,
            on_tap: None,
        }
    }

    /// The letters of another script: three rows.
    pub fn rows(mut self, rows: [String; 3]) -> Self {
        self.rows = Some(rows);
        self
    }

    /// Shows numbers and signs in place of letters.
    pub fn numbers(mut self, on: bool) -> Self {
        self.numbers = on;
        self
    }

    /// Writes capitals.
    pub fn shift(mut self, on: bool) -> Self {
        self.shift = on;
        self
    }

    /// The key to show as down, by its character.
    pub fn pressed(mut self, key: Option<impl Into<String>>) -> Self {
        self.pressed = key.map(Into::into);
        self
    }

    /// Its width (320 by default, at least 200).
    pub fn width(mut self, width: f32) -> Self {
        if width.is_finite() {
            self.width = width.clamp(200.0, 2000.0);
        }
        self
    }

    /// Called with what was tapped.
    pub fn on_tap(mut self, f: impl Fn(&mut S, &mut Act, SoftTap) + 'static) -> Self {
        self.on_tap = Some(Rc::new(f));
        self
    }

    /// Builds the keyboard.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        const GAP: f32 = 5.0;
        const PAD: f32 = 4.0;
        let prefix = self.key.to_string();
        let typed = |ch: char| -> String {
            if self.shift && !self.numbers {
                ch.to_uppercase().collect()
            } else {
                ch.to_string()
            }
        };
        let source: [&str; 3] = match (&self.rows, self.numbers) {
            (_, true) => NUMBERS,
            (Some(rows), false) => [&rows[0], &rows[1], &rows[2]],
            (None, false) => LETTERS,
        };
        let longest = source
            .iter()
            .map(|r| r.chars().count())
            .max()
            .unwrap_or(1)
            .max(1);
        let unit = (self.width - 2.0 * PAD - GAP * (longest - 1) as f32) / longest as f32;

        // What each key is: (tap, key, name, face, width, plain).
        let text_key = |ch: char| {
            let words = typed(ch);
            (
                SoftTap::Text(words.clone()),
                format!("{prefix}:{ch}"),
                words.clone(),
                Face::Words(words, 20.0),
                unit,
                true,
            )
        };
        let l = &self.labels;
        let side = unit * 1.35;
        let mut lines: Vec<Vec<_>> = source[..2]
            .iter()
            .map(|r| r.chars().map(text_key).collect())
            .collect();
        let mut third = vec![(
            SoftTap::Shift,
            format!("{prefix}:shift"),
            l.shift.clone(),
            Face::Glyph(Builtin::ArrowUp.into()),
            side,
            false,
        )];
        third.extend(source[2].chars().map(text_key));
        third.push((
            SoftTap::Delete,
            format!("{prefix}:delete"),
            l.delete.clone(),
            Face::Glyph(Builtin::ArrowLeft.into()),
            side,
            false,
        ));
        lines.push(third);
        let layer = if self.numbers {
            l.letters.clone()
        } else {
            l.numbers.clone()
        };
        let wide = unit * 2.5;
        lines.push(vec![
            (
                SoftTap::Layer,
                format!("{prefix}:layer"),
                layer.clone(),
                Face::Words(layer, 14.0),
                wide,
                false,
            ),
            (
                SoftTap::Space,
                format!("{prefix}:space"),
                l.space.clone(),
                Face::Words(l.space.clone(), 14.0),
                self.width - 2.0 * PAD - 2.0 * (wide + GAP),
                true,
            ),
            (
                SoftTap::Enter,
                format!("{prefix}:enter"),
                l.enter.clone(),
                Face::Words(l.enter.clone(), 14.0),
                wide,
                false,
            ),
        ]);
        let names: Rc<[Vec<String>]> = lines
            .iter()
            .map(|line| line.iter().map(|k| k.1.clone()).collect())
            .collect();

        let mut board = col()
            .key(self.key)
            .role(Role::Group)
            .label(self.labels.name.clone())
            .w(self.width)
            .shrink(0.0)
            .dir(Direction::Ltr)
            .gap(9.0)
            .pad_xy(PAD, 8.0)
            .align(Align::Center)
            .fill(c.sunken);
        let down = self.pressed.map(|p| p.to_lowercase());
        for (y, line) in lines.into_iter().enumerate() {
            let mut across = row().gap(GAP);
            for (x, (tap, key, name, face, width, plain)) in line.into_iter().enumerate() {
                let is_down = matches!(&tap, SoftTap::Text(words) if down.as_deref() == Some(&words.to_lowercase()))
                    || (tap == SoftTap::Space && down.as_deref() == Some(" "));
                let shifted = tap == SoftTap::Shift && self.shift;
                let base = if is_down || tap == SoftTap::Enter {
                    c.accent
                } else if plain || shifted {
                    c.raised
                } else {
                    c.line
                };
                let ink = if is_down || tap == SoftTap::Enter {
                    c.on_accent
                } else {
                    c.text_strong
                };
                let face: El<S> = match face {
                    Face::Words(words, size) => text(words)
                        .font_size(scaled(t, size).min(size * KEY_GROWTH))
                        .color(ink)
                        .max_lines(1),
                    Face::Glyph(glyph) => icon(glyph).size(18.0).color(ink).el().a11y_hidden(true),
                };
                let mut cap = row()
                    .key(key)
                    .size(width, 40.0)
                    .align(Align::Center)
                    .justify(Justify::Center)
                    .radius(t.radii.small)
                    .fill(base)
                    .border(1.0, c.line)
                    .child(face);
                cap = solid_states(pressable(t, cap, false), base, ink)
                    .role(Role::Button)
                    .label(name)
                    .selected(is_down)
                    .press(t, Press::Compact);
                if shifted {
                    cap = cap.checked(true);
                }
                if is_down {
                    cap = cap.scale(1.12).translate(0.0, -4.0);
                }
                if let Some(f) = self.on_tap.clone() {
                    let tap = tap.clone();
                    cap = cap.on_press_with(move |s, a| f(s, a, tap.clone()));
                }
                let names = names.clone();
                cap = cap.on_key_with(move |_, a: &mut Act, ev: &KeyEvent| {
                    if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt {
                        return false;
                    }
                    let (to_y, to_x) = match ev.key.as_str() {
                        "ArrowUp" if y > 0 => (y - 1, nearest(x, &names[y], &names[y - 1])),
                        "ArrowDown" if y + 1 < names.len() => {
                            (y + 1, nearest(x, &names[y], &names[y + 1]))
                        }
                        "ArrowLeft" => (y, step(x, -1, names[y].len())),
                        "ArrowRight" => (y, step(x, 1, names[y].len())),
                        "Home" => (y, 0),
                        "End" => (y, names[y].len() - 1),
                        _ => return false,
                    };
                    a.focus(names[to_y][to_x].clone());
                    true
                });
                across = across.child(cap);
            }
            board = board.child(across);
        }
        let on_tap = self.on_tap;
        let shift = self.shift;
        board.on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
            let Some(f) = &on_tap else {
                return false;
            };
            if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt {
                return false;
            }
            let tap = match ev.key.as_str() {
                "Backspace" => SoftTap::Delete,
                key => {
                    let mut chars = key.chars();
                    let (Some(ch), None) = (chars.next(), chars.next()) else {
                        return false;
                    };
                    // Space presses the key that has the focus.
                    if ch.is_control() || ch == ' ' {
                        return false;
                    }
                    SoftTap::Text(if shift {
                        ch.to_uppercase().collect()
                    } else {
                        ch.to_string()
                    })
                }
            };
            f(s, a, tap);
            true
        })
    }
}

enum Face {
    Words(String, f32),
    Glyph(Icon),
}

/// One along a row of `len`, stopping at its ends.
fn step(x: usize, by: isize, len: usize) -> usize {
    x.saturating_add_signed(by).min(len.saturating_sub(1))
}

/// The key of the row `to` that sits at about the same place as key `x` of the row `from`.
fn nearest(x: usize, from: &[String], to: &[String]) -> usize {
    let at = (x as f32 + 0.5) / from.len().max(1) as f32;
    ((at * to.len() as f32) as usize).min(to.len().saturating_sub(1))
}

// ---------------------------------------------------------------------------
// Share sheet
// ---------------------------------------------------------------------------

/// A person or place to send to, in a [`ShareSheet`].
#[derive(Clone, Debug)]
pub struct ShareRecipient {
    id: String,
    name: String,
    initials: String,
}

impl ShareRecipient {
    /// A target called `name`.
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        initials: impl Into<String>,
    ) -> Self {
        ShareRecipient {
            id: id.into(),
            name: name.into(),
            initials: initials.into(),
        }
    }
}

/// A thing to do, in a [`ShareSheet`].
#[derive(Clone, Debug)]
pub struct ShareAction {
    id: String,
    name: String,
    icon: Icon,
}

impl ShareAction {
    /// An act called `name`.
    pub fn new(id: impl Into<String>, name: impl Into<String>, glyph: impl Into<Icon>) -> Self {
        ShareAction {
            id: id.into(),
            name: name.into(),
            icon: glyph.into(),
        }
    }
}

/// The sheet that rises from the foot of a phone's screen to send something on: what is sent,
/// people to send it to, and things to do with it. Lay it over the screen it belongs to (it
/// fills the box it is in while open). To put the focus in it, ask for `"<key>:<first id>"`.
pub struct ShareSheet<S> {
    key: Key,
    open: bool,
    title: String,
    detail: String,
    targets: Vec<ShareRecipient>,
    actions: Vec<ShareAction>,
    close: Option<(String, Action<S>)>,
    on_pick: Option<Handler<S, String>>,
}

impl<S: 'static> ShareSheet<S> {
    /// A sheet about the thing called `title`.
    pub fn new(key: impl Into<Key>, open: bool, title: impl Into<String>) -> ShareSheet<S> {
        ShareSheet {
            key: key.into(),
            open,
            title: title.into(),
            detail: String::new(),
            targets: Vec::new(),
            actions: Vec::new(),
            close: None,
            on_pick: None,
        }
    }

    /// A second line about the thing (its kind, its size).
    pub fn detail(mut self, words: impl Into<String>) -> Self {
        self.detail = words.into();
        self
    }

    /// The people, in a row.
    pub fn targets(mut self, targets: impl IntoIterator<Item = ShareRecipient>) -> Self {
        self.targets = targets.into_iter().collect();
        self
    }

    /// The things to do, in a list.
    pub fn actions(mut self, actions: impl IntoIterator<Item = ShareAction>) -> Self {
        self.actions = actions.into_iter().collect();
        self
    }

    /// Called to shut it: the close button named `name`, a press beside it, or Escape.
    pub fn on_close(
        mut self,
        name: impl Into<String>,
        f: impl Fn(&mut S, &mut Act) + 'static,
    ) -> Self {
        self.close = Some((name.into(), Rc::new(f)));
        self
    }

    /// Called with the id of the person or act that was chosen.
    pub fn on_pick(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_pick = Some(Rc::new(f));
        self
    }

    /// Builds the sheet's place, with the sheet in it while open.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.clone();
        let root = col()
            .key(self.key)
            .absolute()
            .left(0.0)
            .top(0.0)
            .right(0.0)
            .bottom(0.0)
            .justify(Justify::End);
        if !self.open {
            return root;
        }
        let on_pick = self.on_pick;
        let pick = |e: El<S>, id: String| -> El<S> {
            match on_pick.clone() {
                Some(f) => e.on_press_with(move |s, a| f(s, a, id.clone())),
                None => e,
            }
        };

        let mut head = row().w_full().align(Align::Center).gap(10.0).child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(
                    text(self.title.clone())
                        .font_size(t.text.md.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong)
                        .max_lines(1),
                )
                .child(
                    text(self.detail)
                        .font_size(t.text.xs.size)
                        .color(c.text_muted)
                        .max_lines(1),
                ),
        );
        let mut scrim = el()
            .key(format!("{key}:scrim"))
            .absolute()
            .left(0.0)
            .top(0.0)
            .right(0.0)
            .bottom(0.0)
            .fill(Color::BLACK.with_alpha(0.3))
            .a11y_hidden(true)
            .enter(Transition::fade(quick(t)))
            .exit(Transition::fade(quick(t)));
        let mut escape = None;
        if let Some((name, close)) = self.close {
            let button = row()
                .key(format!("{key}:close"))
                .size(30.0, 30.0)
                .radius(15.0)
                .shrink(0.0)
                .align(Align::Center)
                .justify(Justify::Center)
                .fill(c.sunken)
                .hover_fill(hover_surface(t, c.sunken))
                .pressed_fill(held_surface(t, c.sunken))
                .child(
                    icon(Builtin::Close)
                        .size(14.0)
                        .color(c.text_muted)
                        .el()
                        .a11y_hidden(true),
                );
            let by_button = close.clone();
            head = head.child(
                pressable(t, button, false)
                    .role(Role::Button)
                    .label(name)
                    .press(t, Press::Compact)
                    .on_press_with(move |s, a| by_button(s, a)),
            );
            let by_scrim = close.clone();
            scrim = scrim.on_press_with(move |s, a| by_scrim(s, a));
            escape = Some(close);
        }

        let mut panel = col()
            .key(format!("{key}:panel"))
            .role(Role::Dialog)
            .label(self.title)
            .focus_scope(true)
            .w_full()
            .gap(14.0)
            .pad(16.0)
            .pad_edges(weft::Edges {
                top: 16.0,
                left: 16.0,
                right: 16.0,
                bottom: 24.0,
            })
            .radius_corners([28.0, 28.0, 0.0, 0.0])
            .fill(c.raised)
            .border(1.0, c.line)
            .enter(Transition::fade(expand_spring()).offset(0.0, 260.0))
            .exit(Transition::fade(quick(t)).offset(0.0, 160.0))
            .child(head);
        if !self.targets.is_empty() {
            let mut people = row()
                .w_full()
                .gap(6.0)
                .pad(3.0)
                .scroll_x()
                .arrow_nav(weft::Nav::Horizontal);
            for target in self.targets {
                let person = col()
                    .key(format!("{key}:{}", target.id))
                    .w(66.0)
                    .shrink(0.0)
                    .align(Align::Center)
                    .gap(5.0)
                    .pad_xy(0.0, 6.0)
                    .radius(t.radii.large)
                    .hover_fill(hover(t))
                    .pressed_fill(held(t))
                    .child(
                        Avatar::new(target.name.clone(), target.initials)
                            .size(44.0)
                            .build(cx)
                            .a11y_hidden(true),
                    )
                    .child(
                        text(target.name.clone())
                            .font_size(t.text.xs.size)
                            .color(c.text_body)
                            .max_lines(1),
                    );
                let person = pressable(t, person, false)
                    .role(Role::Button)
                    .label(target.name)
                    .press(t, Press::Compact);
                people = people.child(pick(person, target.id));
            }
            panel = panel.child(people);
        }
        if !self.actions.is_empty() {
            let inset = Inset::of(t);
            let mut list = col()
                .w_full()
                .radius(inset.outer())
                .fill(c.sunken)
                .pad(inset.gap)
                .arrow_nav(weft::Nav::Vertical);
            for action in self.actions {
                let line = row()
                    .key(format!("{key}:{}", action.id))
                    .w_full()
                    .h(scaled(t, 42.0))
                    .align(Align::Center)
                    .pad_xy(12.0, 0.0)
                    .radius(inset.radius)
                    .hover_fill(hover(t))
                    .pressed_fill(held(t))
                    .child(
                        text(action.name.clone())
                            .font_size(t.text.sm.size)
                            .color(c.text_strong)
                            .grow(1.0),
                    )
                    .child(
                        icon(action.icon)
                            .size(18.0)
                            .color(c.text_muted)
                            .el()
                            .a11y_hidden(true),
                    );
                let line = pressable(t, line, false)
                    .role(Role::Button)
                    .label(action.name);
                list = list.child(pick(line, action.id));
            }
            panel = panel.child(list);
        }
        if let Some(close) = escape {
            panel = panel.on_key_with(move |s, a, ev: &KeyEvent| {
                if ev.key == "Escape" {
                    close(s, a);
                    return true;
                }
                false
            });
        }
        root.child(scrim).child(panel)
    }
}
