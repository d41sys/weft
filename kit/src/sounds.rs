//! Interface sounds: [`UiSounds`] keeps a short sound for each [`UiSound`] moment (a tap, a
//! switch, a message, an error) and plays it from a handler.
//!
//! The sounds are 16 small files from the "minimal" pack of UI SFX (CC0, see `sounds/NOTICE`),
//! built into the program. An app with sounds of its own puts them in place of these with
//! [`UiSounds::with`]. No part of the kit plays a sound by itself: the app decides what is
//! heard, and should offer the person a way to turn it off ([`UiSounds::set_muted`]).
//!
//! Playing needs the `media` feature of weft and a platform with a player; without them the
//! calls do nothing that is heard.

use weft::{Act, Sound};

/// A moment of an interface that has a sound.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum UiSound {
    /// A button is pressed.
    Tap,
    /// The pointer comes over something: barely there.
    Hover,
    /// A key is typed.
    Key,
    /// A switch goes on: two notes up.
    ToggleOn,
    /// A switch goes off: two notes down.
    ToggleOff,
    /// Something small appears.
    Pop,
    /// A panel, a menu or a dialog opens.
    Open,
    /// It closes.
    Close,
    /// Something is moved or swept aside.
    Move,
    /// A message goes out.
    Send,
    /// A message comes in.
    Receive,
    /// Something asks for attention.
    Notify,
    /// An action worked.
    Success,
    /// An action failed.
    Error,
    /// Something is thrown away.
    Delete,
    /// A milestone is reached.
    Celebrate,
}

impl UiSound {
    /// Every sound, in the order of the enum.
    pub const ALL: [UiSound; 16] = [
        UiSound::Tap,
        UiSound::Hover,
        UiSound::Key,
        UiSound::ToggleOn,
        UiSound::ToggleOff,
        UiSound::Pop,
        UiSound::Open,
        UiSound::Close,
        UiSound::Move,
        UiSound::Send,
        UiSound::Receive,
        UiSound::Notify,
        UiSound::Success,
        UiSound::Error,
        UiSound::Delete,
        UiSound::Celebrate,
    ];

    /// The MP3 file the kit has for it.
    fn file(self) -> &'static [u8] {
        match self {
            UiSound::Tap => include_bytes!("sounds/press.mp3"),
            UiSound::Hover => include_bytes!("sounds/hover.mp3"),
            UiSound::Key => include_bytes!("sounds/typing.mp3"),
            UiSound::ToggleOn => include_bytes!("sounds/toggle-on.mp3"),
            UiSound::ToggleOff => include_bytes!("sounds/toggle-off.mp3"),
            UiSound::Pop => include_bytes!("sounds/reaction.mp3"),
            UiSound::Open => include_bytes!("sounds/open.mp3"),
            UiSound::Close => include_bytes!("sounds/close.mp3"),
            UiSound::Move => include_bytes!("sounds/swipe.mp3"),
            UiSound::Send => include_bytes!("sounds/send.mp3"),
            UiSound::Receive => include_bytes!("sounds/receive.mp3"),
            UiSound::Notify => include_bytes!("sounds/notification.mp3"),
            UiSound::Success => include_bytes!("sounds/success.mp3"),
            UiSound::Error => include_bytes!("sounds/error.mp3"),
            UiSound::Delete => include_bytes!("sounds/delete.mp3"),
            UiSound::Celebrate => include_bytes!("sounds/achievement.mp3"),
        }
    }
}

/// The sounds of an interface. Make it once, keep it in the app's state, and play from a handler:
///
/// ```
/// use weft_kit::{Button, UiSound, UiSounds};
///
/// struct App {
///     sounds: UiSounds,
/// }
///
/// fn save(cx: &weft::Cx) -> weft::El<App> {
///     Button::new("save", "Save")
///         .on_press(|s: &mut App, act| s.sounds.play(UiSound::Success, act))
///         .build(cx)
/// }
/// ```
#[derive(Debug)]
pub struct UiSounds {
    sounds: [Sound; UiSound::ALL.len()],
    volume: f32,
    muted: bool,
}

impl Default for UiSounds {
    fn default() -> UiSounds {
        UiSounds::new()
    }
}

impl UiSounds {
    /// The sounds of the kit, at full volume.
    pub fn new() -> UiSounds {
        UiSounds {
            sounds: UiSound::ALL.map(|s| Sound::from_bytes(s.file(), "mp3")),
            volume: 1.0,
            muted: false,
        }
    }

    /// Plays `file` for `sound` in place of the kit's own.
    pub fn with(mut self, sound: UiSound, file: Sound) -> UiSounds {
        self.sounds[sound as usize] = file;
        self
    }

    /// The volume of all of them, 0 to 1.
    pub fn volume(mut self, volume: f32) -> UiSounds {
        self.set_volume(volume);
        self
    }

    /// Changes the volume, 0 to 1, of what plays from now on.
    pub fn set_volume(&mut self, volume: f32) {
        self.volume = if volume.is_finite() {
            volume.clamp(0.0, 1.0)
        } else {
            1.0
        };
    }

    /// Turns the sounds off, or on again. What sounds now plays to its end.
    pub fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
    }

    /// Whether they are turned off.
    pub fn is_muted(&self) -> bool {
        self.muted
    }

    /// The handle behind `sound`, to follow with `Cx::sound`.
    pub fn sound(&self, sound: UiSound) -> &Sound {
        &self.sounds[sound as usize]
    }

    /// Opens every sound, so that the first play has no wait. Optional.
    pub fn preload(&self, act: &mut Act) {
        for sound in UiSound::ALL {
            act.sound_preload(self.sound(sound));
        }
    }

    /// Plays `sound` from its start, unless the sounds are turned off.
    pub fn play(&self, sound: UiSound, act: &mut Act) {
        if self.muted {
            return;
        }
        let handle = self.sound(sound);
        act.sound_set_volume(handle, self.volume);
        act.sound_play(handle);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_has_its_place_and_a_file_of_its_own() {
        for (at, sound) in UiSound::ALL.into_iter().enumerate() {
            assert_eq!(sound as usize, at, "{sound:?} is out of order in ALL");
            let shared = UiSound::ALL[..at].iter().find(|s| s.file() == sound.file());
            assert_eq!(shared, None, "{sound:?} plays the file of another");
        }
    }
}
