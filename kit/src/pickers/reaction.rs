//! [`ReactionPicker`]: a row of emoji that grows from the button that opens it.

use std::rc::Rc;

use weft::motion::{Motion, Transition};
use weft::{
    Act, Builtin, Cross, Cx, El, Key, KeyEvent, Placement, Popup, Role, Side, col, el, overlay,
    row, text,
};

use super::trigger_key;
use crate::button::{ButtonSize, ButtonVariant, IconButton};
use crate::choice::Tone;
use crate::look::{
    Handler, Press, Pressing, hover, overlay_surface, popover_exit, pressable, scaled, slip_spring,
};

/// One emoji of a [`ReactionPicker`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reaction {
    /// The emoji itself.
    pub emoji: String,
    /// Its name ("Celebrate").
    pub label: String,
}

impl Reaction {
    /// An emoji and its name.
    pub fn new(emoji: impl Into<String>, label: impl Into<String>) -> Reaction {
        Reaction {
            emoji: emoji.into(),
            label: label.into(),
        }
    }
}

/// What a [`ReactionPicker`] keeps between frames.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReactionPickerModel {
    open: bool,
    hover: Option<usize>,
    active: usize,
}

impl ReactionPickerModel {
    /// Whether the row is open.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Closes the row.
    pub fn close(&mut self) {
        self.open = false;
        self.hover = None;
    }
}

/// A button that opens a row of emoji over it. The row grows out of the button; the emoji under
/// the pointer or the focus lifts, and its neighbours a little. Left, Right, Home and End walk
/// the row, Enter or Space takes one, and Escape closes.
pub struct ReactionPicker<S> {
    key: Key,
    label: String,
    reactions: Vec<Reaction>,
    chosen: Option<String>,
    model: ReactionPickerModel,
    get: Option<fn(&mut S) -> &mut ReactionPickerModel>,
    on_pick: Option<Handler<S, String>>,
}

impl<S: 'static> ReactionPicker<S> {
    /// A picker named `label` ("React") of `reactions`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        reactions: impl IntoIterator<Item = Reaction>,
    ) -> ReactionPicker<S> {
        ReactionPicker {
            key: key.into(),
            label: label.into(),
            reactions: reactions.into_iter().collect(),
            chosen: None,
            model: ReactionPickerModel::default(),
            get: None,
            on_pick: None,
        }
    }

    /// The emoji already given: the button shows it.
    pub fn chosen(mut self, emoji: Option<&str>) -> Self {
        self.chosen = emoji.map(str::to_string);
        self
    }

    /// The model the app keeps.
    pub fn bind(
        mut self,
        model: &ReactionPickerModel,
        get: fn(&mut S) -> &mut ReactionPickerModel,
    ) -> Self {
        self.model = *model;
        self.get = Some(get);
        self
    }

    /// Runs with the emoji that was picked.
    pub fn on_pick(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_pick = Some(Rc::new(f));
        self
    }

    /// Builds the button, and the row while it is open.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let key = self.key.as_str().to_string();
        let anchor = trigger_key(&key);
        let count = self.reactions.len();
        let active = self.model.active.min(count.saturating_sub(1));
        let toggle = self.get.map(|get| {
            let at = self
                .chosen
                .as_ref()
                .and_then(|e| self.reactions.iter().position(|r| &r.emoji == e));
            move |s: &mut S| {
                let m = get(s);
                if m.open {
                    m.close();
                } else {
                    m.open = true;
                    m.active = at.unwrap_or(0);
                }
            }
        });
        // The button shows the emoji already given, or the face that asks for one.
        let button = match &self.chosen {
            Some(emoji) => {
                let side = ButtonSize::Medium.height();
                let mut face = el()
                    .key(anchor.clone())
                    .role(Role::Button)
                    .label(self.label.clone())
                    .value_text(emoji.clone())
                    .size(side, side)
                    .center()
                    .radius(t.radii.medium)
                    .border(1.0, t.colors.line)
                    .hover_fill(hover(t))
                    .press(t, Press::Compact)
                    .child(
                        text(emoji.clone())
                            .font_size(scaled(t, 18.0))
                            .a11y_hidden(true),
                    );
                if let Some(toggle) = toggle {
                    face = face.on_press_with(move |s, _| toggle(s));
                }
                pressable(t, face, false)
            }
            None => {
                let mut b = IconButton::new(anchor.clone(), self.label.clone(), Builtin::Smile)
                    .variant(ButtonVariant::Outline)
                    .tone(Tone::Neutral);
                if let Some(toggle) = toggle {
                    b = b.on_press(move |s, _| toggle(s));
                }
                b.build(cx)
            }
        }
        .expanded(self.model.open)
        .has_popup(Popup::Dialog);
        let mut out = col().key(key.clone()).child(button);
        let Some(get) = self.get.filter(|_| self.model.open) else {
            return out;
        };
        let item_key = {
            let key = key.clone();
            move |i: usize| format!("{key}:react:{i}")
        };
        // The one lifted: under the pointer, else under the keyboard.
        let lifted = self
            .model
            .hover
            .or_else(|| (cx.focus_visible() && cx.is_focused(&item_key(active))).then_some(active));
        let keys = item_key.clone();
        let mut line = row()
            .key(format!("{key}:row"))
            .role(Role::Toolbar)
            .label(self.label.clone())
            .gap(2.0)
            .on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
                if ev.mods != weft::Mods::default() || count == 0 {
                    return false;
                }
                let step = match ev.key.as_str() {
                    "ArrowRight" if a.rtl() => count - 1,
                    "ArrowLeft" if a.rtl() => 1,
                    "ArrowRight" | "ArrowDown" => 1,
                    "ArrowLeft" | "ArrowUp" => count - 1,
                    "Home" | "End" => 0,
                    _ => return false,
                };
                let to = match ev.key.as_str() {
                    "Home" => 0,
                    "End" => count - 1,
                    _ => (active + step) % count,
                };
                let m = get(s);
                m.active = to;
                m.hover = None;
                a.focus(keys(to));
                true
            });
        let side = scaled(t, 36.0);
        for (i, r) in self.reactions.into_iter().enumerate() {
            let near = lifted.map(|l| l.abs_diff(i));
            let (lift, size) = match near {
                Some(0) => (-3.0, 1.3),
                Some(1) => (-1.0, 1.12),
                _ => (0.0, 1.0),
            };
            let on = self.chosen.as_ref() == Some(&r.emoji);
            let (pick, emoji) = (self.on_pick.clone(), r.emoji.clone());
            let delay = (i as f32 * 0.025).min(0.2);
            let mut b = el()
                .key(item_key(i))
                .role(Role::Button)
                .label(r.label)
                .checked(on)
                .size(side, side)
                .shrink(0.0)
                .center()
                .radius(t.radii.pill)
                .fill(if on {
                    crate::look::selected_fill(t)
                } else {
                    weft::Color::TRANSPARENT
                })
                .press(t, Press::Compact)
                .enter(
                    Transition::fade(Motion::spring_bouncy(0.22, 0.2).delay(delay))
                        .offset(0.0, 10.0)
                        .scale(0.3),
                )
                .on_hover_with(move |s, _, over| {
                    let m = get(s);
                    if over {
                        m.hover = Some(i);
                    } else if m.hover == Some(i) {
                        m.hover = None;
                    }
                })
                .on_press_with(move |s, a| {
                    get(s).close();
                    if let Some(f) = &pick {
                        f(s, a, emoji.clone());
                    }
                })
                .child(
                    el().key(format!("{key}:face:{i}"))
                        .translate(0.0, lift)
                        .scale(size)
                        .transform_origin(0.5, 1.0)
                        .animate(slip_spring())
                        .a11y_hidden(true)
                        .child(text(r.emoji).font_size(scaled(t, 20.0))),
                );
            b = if i == active {
                pressable(t, b, false)
            } else {
                b.cursor(weft::Cursor::Pointer)
            };
            line = line.child(b);
        }
        out = out.child(
            overlay_surface(t, overlay())
                .key(format!("{key}:popup"))
                .role(Role::Dialog)
                .label(self.label)
                .anchor(anchor)
                .placement(
                    Placement::default()
                        .side(Side::Top)
                        .cross(Cross::Start)
                        .gap(6.0),
                )
                .radius(t.radii.pill)
                .pad(crate::look::Inset::GAP)
                .transform_origin(0.1, 1.0)
                .enter(Transition::fade(Motion::spring_bouncy(0.24, 0.12)).scale(0.5))
                .exit(popover_exit(t))
                .press_through(true)
                .on_dismiss(move |s| get(s).close())
                .initial_focus(item_key(active))
                .child(line),
        );
        out
    }
}
