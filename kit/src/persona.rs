//! User identity [`Persona`] with live [`Presence`] badge ring (inspired by Microsoft Fluent UI
//! `Persona` & Slack/Linear user rows).

use weft::{Align, Cx, El, Key, Role, col, row, text};

use crate::badge::Avatar;
use crate::choice::Tone;

/// Live availability presence state overlaid on a [`Persona`] avatar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presence {
    /// Available / active (green).
    Available,
    /// Busy / in a meeting (red).
    Busy,
    /// Away / idle (amber).
    Away,
    /// Do not disturb (red ring).
    DoNotDisturb,
    /// Offline / invisible (muted gray).
    Offline,
}

impl Presence {
    /// Human-readable presence label.
    pub fn label(self) -> &'static str {
        match self {
            Presence::Available => "Available",
            Presence::Busy => "Busy",
            Presence::Away => "Away",
            Presence::DoNotDisturb => "Do not disturb",
            Presence::Offline => "Offline",
        }
    }

    fn tone(self) -> Tone {
        match self {
            Presence::Available => Tone::Success,
            Presence::Busy | Presence::DoNotDisturb => Tone::Danger,
            Presence::Away => Tone::Warning,
            Presence::Offline => Tone::Neutral,
        }
    }
}

/// Visual size scale for a [`Persona`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PersonaSize {
    /// Compact `28px` avatar.
    Small,
    /// Standard `36px` avatar.
    #[default]
    Medium,
    /// Prominent `44px` avatar.
    Large,
}

impl PersonaSize {
    fn avatar_px(self) -> f32 {
        match self {
            PersonaSize::Small => 28.0,
            PersonaSize::Medium => 36.0,
            PersonaSize::Large => 44.0,
        }
    }
}

/// Rich user identity badge combining initials avatar, presence indicator, name, secondary title,
/// and optional trailing element.
pub struct Persona<S> {
    key: Option<Key>,
    name: String,
    secondary: Option<String>,
    initials: Option<String>,
    presence: Option<Presence>,
    tone: Tone,
    size: PersonaSize,
    trailing: Option<El<S>>,
}

impl<S: 'static> Persona<S> {
    /// Creates a persona for `name`.
    pub fn new(name: impl Into<String>) -> Persona<S> {
        Persona {
            key: None,
            name: name.into(),
            secondary: None,
            initials: None,
            presence: None,
            tone: Tone::Neutral,
            size: PersonaSize::Medium,
            trailing: None,
        }
    }

    /// Sets an element key.
    pub fn key(mut self, key: impl Into<Key>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// Sets secondary text under the name (e.g. role, team, or handle).
    pub fn secondary(mut self, words: impl Into<String>) -> Self {
        self.secondary = Some(words.into());
        self
    }

    /// Overrides the auto-derived initials shown in the avatar coin.
    pub fn initials(mut self, letters: impl Into<String>) -> Self {
        self.initials = Some(letters.into());
        self
    }

    /// Overlays a live presence badge at the bottom-right of the avatar.
    pub fn presence(mut self, state: Presence) -> Self {
        self.presence = Some(state);
        self
    }

    /// Sets the avatar background tone.
    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    /// Sets the persona size scale (`Small`, `Medium`, `Large`).
    pub fn size(mut self, size: PersonaSize) -> Self {
        self.size = size;
        self
    }

    /// Appends a trailing badge, action, or timestamp at the end of the row.
    pub fn trailing(mut self, el: El<S>) -> Self {
        self.trailing = Some(el);
        self
    }

    /// Builds the persona element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let letters = self.initials.unwrap_or_else(|| derive_initials(&self.name));

        let mut avatar = Avatar::new(self.name.clone(), letters)
            .size(self.size.avatar_px())
            .tone(self.tone);
        if let Some(pres) = self.presence {
            avatar = avatar.status(pres.tone(), pres.label());
            if pres == Presence::DoNotDisturb {
                avatar = avatar.status_bar(true);
            }
        }
        let coin = avatar.build(cx);

        let mut info = col().grow(1.0).min_w(0.0).gap(1.0).child(
            text(self.name.clone())
                .font_size(match self.size {
                    PersonaSize::Small => t.text.xs.size,
                    PersonaSize::Medium => t.text.sm.size,
                    PersonaSize::Large => t.text.md.size,
                })
                .weight(t.text.weight.medium)
                .color(c.text_strong),
        );
        if let Some(sec) = self.secondary {
            info = info.child(text(sec).font_size(t.text.xs.size).color(c.text_muted));
        }

        let a11y_name = match self.presence {
            Some(p) => format!("{}, {}", self.name, p.label()),
            None => self.name,
        };
        let mut r = row()
            .role(Role::Group)
            .label(a11y_name)
            .w_full()
            .align(Align::Center)
            .gap(t.spacing.s2 + 2.0)
            .child(coin)
            .child(info);
        if let Some(k) = self.key {
            r = r.key(k);
        }
        if let Some(tr) = self.trailing {
            r = r.child(tr);
        }
        r
    }
}

/// Derives up to two uppercase initials from a person's full name.
pub fn derive_initials(name: &str) -> String {
    let mut parts = name.split_whitespace();
    let first = parts.next().and_then(|w| w.chars().next());
    let second = parts.next().and_then(|w| w.chars().next());
    match (first, second) {
        (Some(a), Some(b)) => format!("{}{}", a.to_ascii_uppercase(), b.to_ascii_uppercase()),
        (Some(a), None) => a.to_ascii_uppercase().to_string(),
        _ => "?".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derive_initials_extracts_up_to_two_letters() {
        assert_eq!(derive_initials("Ada Lovelace"), "AL");
        assert_eq!(derive_initials("Zed"), "Z");
        assert_eq!(derive_initials("  grace hopper  "), "GH");
        assert_eq!(derive_initials(""), "?");
    }
}
