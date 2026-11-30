//! winit window events → `weft_ui::InputEvent`.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use weft_base::{Cursor, Modifiers, Point};
use weft_ui::{ImeEvent, InputEvent, Key, PointerButton};
use winit::event::{ElementState, Ime, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::keyboard::{Key as WKey, ModifiersState, NamedKey};
use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;
use winit::window::CursorIcon;

/// Slop in logical px within which a second press still counts as a double click.
const CLICK_SLOP: f32 = 4.0;
/// A wheel line in logical px: 3 lines of 16 px.
const WHEEL_LINE_PX: f32 = 3.0 * 16.0;

/// Per-window input state: pointer position, modifiers, click counting.
pub struct Input {
    pub mods: Modifiers,
    pub pos: Point,
    interval: Duration,
    last_click: Option<Click>,
    dropped: Vec<PathBuf>,
}

struct Click {
    at: Instant,
    pos: Point,
    button: PointerButton,
    count: u8,
}

pub fn modifiers(state: ModifiersState) -> Modifiers {
    Modifiers {
        shift: state.shift_key(),
        ctrl: state.control_key(),
        alt: state.alt_key(),
        meta: state.super_key(),
    }
}

pub fn pointer_button(button: MouseButton) -> PointerButton {
    match button {
        MouseButton::Left => PointerButton::Primary,
        MouseButton::Right => PointerButton::Secondary,
        MouseButton::Middle => PointerButton::Middle,
        MouseButton::Back => PointerButton::Other(3),
        MouseButton::Forward => PointerButton::Other(4),
        MouseButton::Other(n) => PointerButton::Other(n),
    }
}

pub fn cursor_icon(cursor: Cursor) -> CursorIcon {
    match cursor {
        Cursor::Default => CursorIcon::Default,
        Cursor::Pointer => CursorIcon::Pointer,
        Cursor::Text => CursorIcon::Text,
        Cursor::Move => CursorIcon::Move,
        Cursor::Grab => CursorIcon::Grab,
        Cursor::Grabbing => CursorIcon::Grabbing,
        Cursor::NotAllowed => CursorIcon::NotAllowed,
        Cursor::Wait => CursorIcon::Wait,
        Cursor::Progress => CursorIcon::Progress,
        Cursor::Crosshair => CursorIcon::Crosshair,
        Cursor::EwResize => CursorIcon::EwResize,
        Cursor::NsResize => CursorIcon::NsResize,
        Cursor::NeswResize => CursorIcon::NeswResize,
        Cursor::NwseResize => CursorIcon::NwseResize,
        Cursor::ColResize => CursorIcon::ColResize,
        Cursor::RowResize => CursorIcon::RowResize,
    }
}

fn named_key(key: NamedKey) -> Key {
    match key {
        NamedKey::Enter => Key::Enter,
        NamedKey::Tab => Key::Tab,
        NamedKey::Backspace => Key::Backspace,
        NamedKey::Delete => Key::Delete,
        NamedKey::Escape => Key::Escape,
        NamedKey::Space => Key::Space,
        NamedKey::ArrowLeft => Key::ArrowLeft,
        NamedKey::ArrowRight => Key::ArrowRight,
        NamedKey::ArrowUp => Key::ArrowUp,
        NamedKey::ArrowDown => Key::ArrowDown,
        NamedKey::Home => Key::Home,
        NamedKey::End => Key::End,
        NamedKey::PageUp => Key::PageUp,
        NamedKey::PageDown => Key::PageDown,
        NamedKey::F1 => Key::F(1),
        NamedKey::F2 => Key::F(2),
        NamedKey::F3 => Key::F(3),
        NamedKey::F4 => Key::F(4),
        NamedKey::F5 => Key::F(5),
        NamedKey::F6 => Key::F(6),
        NamedKey::F7 => Key::F(7),
        NamedKey::F8 => Key::F(8),
        NamedKey::F9 => Key::F(9),
        NamedKey::F10 => Key::F(10),
        NamedKey::F11 => Key::F(11),
        NamedKey::F12 => Key::F(12),
        other => Key::Other(format!("{other:?}")),
    }
}

/// The key without modifiers: lower-case characters, named keys by name.
fn map_key(event: &KeyEvent) -> Key {
    match event.key_without_modifiers() {
        WKey::Named(named) => named_key(named),
        WKey::Character(c) => Key::Character(c.to_lowercase()),
        WKey::Dead(_) => Key::Other("Dead".to_string()),
        WKey::Unidentified(_) => Key::Other("Unidentified".to_string()),
    }
}

impl Input {
    pub fn new(interval: Duration) -> Input {
        Input {
            mods: Modifiers::default(),
            pos: Point::ZERO,
            interval,
            last_click: None,
            dropped: Vec::new(),
        }
    }

    /// Dropped files collected since the last call, with the pointer position.
    pub fn take_drop(&mut self) -> Option<InputEvent> {
        if self.dropped.is_empty() {
            return None;
        }
        Some(InputEvent::FileDrop {
            pos: self.pos,
            paths: std::mem::take(&mut self.dropped),
        })
    }

    /// Translates one window event. `scale` is physical px per Ui logical px.
    pub fn translate(
        &mut self,
        event: &WindowEvent,
        scale: f32,
        now: Instant,
    ) -> Option<InputEvent> {
        match event {
            WindowEvent::CursorMoved { position, .. } => {
                self.pos = Point::new(position.x as f32 / scale, position.y as f32 / scale);
                Some(InputEvent::PointerMove { pos: self.pos })
            }
            WindowEvent::CursorLeft { .. } => Some(InputEvent::PointerLeave),
            WindowEvent::MouseInput { state, button, .. } => {
                let button = pointer_button(*button);
                match state {
                    ElementState::Pressed => {
                        let count = self.click_count(button, now);
                        Some(InputEvent::PointerDown {
                            pos: self.pos,
                            button,
                            count,
                        })
                    }
                    ElementState::Released => Some(InputEvent::PointerUp {
                        pos: self.pos,
                        button,
                    }),
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                // winit: positive = content moves right/down; the Ui scrolls by the opposite sign.
                let (delta, precise) = match delta {
                    MouseScrollDelta::PixelDelta(p) => (
                        Point::new(-(p.x as f32) / scale, -(p.y as f32) / scale),
                        true,
                    ),
                    MouseScrollDelta::LineDelta(x, y) => {
                        (Point::new(-x * WHEEL_LINE_PX, -y * WHEEL_LINE_PX), false)
                    }
                };
                Some(InputEvent::Wheel {
                    pos: self.pos,
                    delta,
                    precise,
                })
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let key = map_key(event);
                let text = if event.state == ElementState::Pressed
                    && !self.mods.meta
                    && !self.mods.ctrl
                    && matches!(
                        event.logical_key,
                        WKey::Character(_) | WKey::Named(NamedKey::Space)
                    ) {
                    event
                        .text
                        .as_ref()
                        .map(|t| t.to_string())
                        .filter(|t| !t.is_empty() && !t.chars().any(char::is_control))
                } else {
                    None
                };
                Some(InputEvent::Key {
                    key,
                    mods: self.mods,
                    pressed: event.state == ElementState::Pressed,
                    repeat: event.repeat,
                    text,
                })
            }
            WindowEvent::ModifiersChanged(m) => {
                self.mods = modifiers(m.state());
                Some(InputEvent::Modifiers(self.mods))
            }
            WindowEvent::Ime(ime) => Some(InputEvent::Ime(match ime {
                Ime::Enabled => ImeEvent::Enabled,
                Ime::Preedit(text, range) => ImeEvent::Preedit(text.clone(), *range),
                Ime::Commit(text) => ImeEvent::Commit(text.clone()),
                Ime::Disabled => ImeEvent::Disabled,
            })),
            WindowEvent::Focused(on) => Some(InputEvent::WindowFocus(*on)),
            WindowEvent::DroppedFile(path) => {
                self.dropped.push(path.clone());
                None
            }
            _ => None,
        }
    }

    fn click_count(&mut self, button: PointerButton, now: Instant) -> u8 {
        let count = match &self.last_click {
            Some(c)
                if c.button == button
                    && now.duration_since(c.at) <= self.interval
                    && (c.pos.x - self.pos.x).abs() <= CLICK_SLOP
                    && (c.pos.y - self.pos.y).abs() <= CLICK_SLOP =>
            {
                c.count.saturating_add(1)
            }
            _ => 1,
        };
        self.last_click = Some(Click {
            at: now,
            pos: self.pos,
            button,
            count,
        });
        count
    }
}
