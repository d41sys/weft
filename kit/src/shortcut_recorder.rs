//! Interactive keyboard shortcut recorder: click to arm, press a key chord to record, Escape to
//! cancel, Backspace/Delete to clear.

use std::rc::Rc;

use weft::{Align, Builtin, Cx, El, Key, KeyEvent, Mods, Role, icon, row, text};

use crate::choice::Tone;
use crate::containers::{Keybind, KeybindVariant};
use crate::look::{Handler, held, hover, pressable, quick, tone_tint};

/// A recorded keyboard shortcut chord (`mods` + primary `key`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShortcutChord {
    /// Active modifier keys.
    pub mods: Mods,
    /// Primary non-modifier key name (e.g. `"k"`, `"Enter"`, `"F5"`).
    pub key: String,
}

impl ShortcutChord {
    /// Creates a shortcut chord.
    pub fn new(mods: Mods, key: impl Into<String>) -> ShortcutChord {
        ShortcutChord {
            mods,
            key: key.into(),
        }
    }

    /// Renders the chord as human-readable keycap labels (`["⌘", "⇧", "K"]`).
    pub fn keycaps(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.mods.ctrl {
            out.push("Ctrl".to_string());
        }
        if self.mods.alt {
            out.push("⌥".to_string());
        }
        if self.mods.shift {
            out.push("⇧".to_string());
        }
        if self.mods.cmd {
            out.push("⌘".to_string());
        }
        let k = if self.key.len() == 1 {
            self.key.to_ascii_uppercase()
        } else {
            self.key.clone()
        };
        out.push(k);
        out
    }
}

/// Persistent state for a [`ShortcutRecorder`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ShortcutRecorderModel {
    chord: Option<ShortcutChord>,
    recording: bool,
}

impl ShortcutRecorderModel {
    /// Creates a recorder model initialized with an optional `chord`.
    pub fn new(chord: Option<ShortcutChord>) -> ShortcutRecorderModel {
        ShortcutRecorderModel {
            chord,
            recording: false,
        }
    }

    /// Current recorded shortcut, if any.
    pub fn chord(&self) -> Option<&ShortcutChord> {
        self.chord.as_ref()
    }

    /// Whether the recorder is currently armed for key capture.
    pub fn is_recording(&self) -> bool {
        self.recording
    }

    /// Arms or disarms key capture.
    pub fn set_recording(&mut self, on: bool) {
        self.recording = on;
    }

    /// Clears the recorded shortcut.
    pub fn clear(&mut self) {
        self.chord = None;
        self.recording = false;
    }

    /// Processes a key event while recording; returns `Some(new_chord)` when captured.
    pub fn handle_key(&mut self, ev: &KeyEvent) -> Option<Option<ShortcutChord>> {
        if !self.recording {
            return None;
        }
        match ev.key.as_str() {
            "Escape" => {
                self.recording = false;
                None
            }
            "Backspace" | "Delete" if !ev.mods.cmd && !ev.mods.ctrl && !ev.mods.alt => {
                self.chord = None;
                self.recording = false;
                Some(None)
            }
            "Shift" | "Control" | "Alt" | "Meta" | "Super" => None,
            k => {
                let chord = ShortcutChord::new(ev.mods, k);
                self.chord = Some(chord.clone());
                self.recording = false;
                Some(Some(chord))
            }
        }
    }
}

/// Interactive shortcut recorder pill: click to arm, press a chord to save, Escape to cancel.
pub struct ShortcutRecorder<S> {
    key: Key,
    label: String,
    placeholder: String,
    chord: Option<ShortcutChord>,
    recording: bool,
    get: Option<fn(&mut S) -> &mut ShortcutRecorderModel>,
    on_change: Option<Handler<S, Option<ShortcutChord>>>,
}

impl<S: 'static> ShortcutRecorder<S> {
    /// Creates a shortcut recorder bound to `model`.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        model: &ShortcutRecorderModel,
        get: fn(&mut S) -> &mut ShortcutRecorderModel,
    ) -> ShortcutRecorder<S> {
        ShortcutRecorder {
            key: key.into(),
            label: label.into(),
            placeholder: "Record shortcut".to_string(),
            chord: model.chord.clone(),
            recording: model.recording,
            get: Some(get),
            on_change: None,
        }
    }

    /// Sets placeholder copy shown when no chord is bound.
    pub fn placeholder(mut self, words: impl Into<String>) -> Self {
        self.placeholder = words.into();
        self
    }

    /// Optional callback invoked when a chord is recorded or cleared.
    pub fn on_change(
        mut self,
        f: impl Fn(&mut S, &mut weft::Act, Option<ShortcutChord>) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the shortcut recorder element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let recording = self.recording;
        let get = self.get;
        let on_change = self.on_change;

        let value_text = if recording {
            "Recording...".to_string()
        } else if let Some(chord) = &self.chord {
            chord.keycaps().join(" ")
        } else {
            self.placeholder.clone()
        };

        let content = if recording {
            text("Press keys…")
                .font_size(t.text.xs.size)
                .weight(t.text.weight.medium)
                .color(c.accent)
        } else if let Some(chord) = &self.chord {
            Keybind::new(chord.keycaps())
                .variant(KeybindVariant::Boxed)
                .build(cx)
        } else {
            text(self.placeholder)
                .font_size(t.text.xs.size)
                .color(c.text_muted)
        };

        let focused = cx.focus_within(&format!("{}:box", self.key));
        let mut pill = row()
            .key(self.key.clone())
            .role(Role::Button)
            .pressed_scale(crate::look::PRESS_SCALE)
            .label(self.label)
            .value_text(value_text)
            .grow(1.0)
            .min_w(0.0)
            .h_full()
            .pad_xy(t.spacing.s3, 0.0)
            .gap(t.spacing.s2)
            .align(Align::Center)
            .fill(weft::Color::TRANSPARENT)
            .child(
                icon(Builtin::KeyRound)
                    .size(14.0)
                    .color(if recording { c.accent } else { c.text_muted })
                    .el()
                    .shrink(0.0),
            )
            .child(row().grow(1.0).align(Align::Center).child(content));

        if let Some(get) = get {
            let key_cb = on_change.clone();
            pill = pill
                .on_press_with(move |s, _| {
                    let m = get(s);
                    let next = !m.is_recording();
                    m.set_recording(next);
                })
                .on_key_with(move |s, a, ev: &KeyEvent| {
                    let m = get(s);
                    if !m.is_recording() {
                        return false;
                    }
                    if let Some(captured) = m.handle_key(ev)
                        && let Some(cb) = &key_cb
                    {
                        cb(s, a, captured);
                    }
                    true
                })
                .on_focus_change_with(move |s, _, within| {
                    if !within {
                        get(s).set_recording(false);
                    }
                });
        }

        let frame_bg = if recording {
            tone_tint(t, Tone::Accent)
        } else {
            c.raised
        };
        let mut frame = row()
            .key(format!("{}:box", self.key))
            .w_full()
            .min_w(168.0)
            .h(36.0)
            .align(Align::Center)
            .radius(t.radii.medium)
            .fill(frame_bg)
            .hover_fill(if recording {
                frame_bg
            } else {
                crate::look::hover_surface(t, c.raised)
            })
            .border(
                1.0,
                if recording || focused {
                    c.accent
                } else {
                    c.line
                },
            )
            .hover_border(if recording || focused {
                c.accent
            } else {
                c.line_strong
            })
            .animate(quick(t))
            .child(pressable(t, pill, false).focus_ring(weft::Color::TRANSPARENT));
        if self.chord.is_some()
            && !recording
            && let Some(get) = get
        {
            let clear_cb = on_change;
            let clear = row()
                .key(format!("{}:clear", self.key))
                .role(Role::Button)
                .pressed_scale(crate::look::PRESS_SCALE_COMPACT)
                .label("Clear shortcut")
                .size(28.0, 28.0)
                .shrink(0.0)
                .margin_xy(3.0, 0.0)
                .radius(t.radii.small)
                .hover_fill(hover(t))
                .pressed_fill(held(t))
                .animate(quick(t))
                .center()
                .child(icon(Builtin::Close).size(14.0).color(c.text_muted).el())
                .on_press_with(move |s, a| {
                    get(s).clear();
                    if let Some(cb) = &clear_cb {
                        cb(s, a, None);
                    }
                });
            frame = frame.child(pressable(t, clear, false));
        }
        frame
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcut_recorder_captures_cancels_and_clears() {
        let mut m = ShortcutRecorderModel::new(None);
        m.set_recording(true);
        let ev = KeyEvent {
            key: "k".into(),
            mods: Mods {
                cmd: true,
                shift: true,
                ..Mods::default()
            },
        };
        let got = m.handle_key(&ev).flatten().unwrap();
        assert_eq!(got.keycaps(), vec!["⇧", "⌘", "K"]);
        assert!(!m.is_recording());

        m.set_recording(true);
        let esc = KeyEvent::new("Escape");
        assert!(m.handle_key(&esc).is_none());
        assert_eq!(m.chord().unwrap().key, "k");
    }
}
