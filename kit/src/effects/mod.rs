//! Layer 2b — effects: the `*Fx` set, drawn by weft.
//!
//! Text: [`TypeFx`] (typewriter, fading letters), [`LetterFx`] (random characters before the
//! reveal), [`ShineFx`] (a band of light), [`GlitchFx`], [`CountFx`] (numbers that count),
//! [`CountdownFx`] (wheels to a moment). Content: [`RevealFx`] (slide in on enter; a
//! [`RevealScroll`] plays it as each item is scrolled into view),
//! [`TiltFx`] (3D lean to the pointer), [`HoloFx`] (holographic sheen), [`FlipFx`] (a card
//! that turns over). Ambient areas: [`GradientFx`], [`BlobFx`], [`MatrixFx`], [`ParticleFx`],
//! [`WeatherFx`], [`CelebrationFx`], and [`Effect`], one slot that picks one by setting.
//!
//! Every effect is still under reduced motion and asks for no frames once it is done or
//! paused. What moves on its own does so on one of three clocks:
//!
//! - the renderer's: a value that loops (`Motion::repeat`) or springs to a new place, with no
//!   view run per frame (drift, fall, twinkle, tilt, reveal, a sweep of light);
//! - a bound [`FxClock`], advanced only while it runs and the element is in sight
//!   (`El::on_visible_interval_with`: typing, counting, settling letters, a wave, a burst, a
//!   turn);
//! - the ambient phase, asked only while `playing` and woken for only while what it draws is
//!   in sight (`Cx::phased` with `El::phased`: a glitch, the rain's flicker, lightning).
//!
//! A loop on the renderer's clock cannot see whether it is scrolled out of view: set
//! `playing(false)` then, and the window sleeps.

mod blob;
mod celebration;
mod clock;
mod count;
mod countdown;
mod effect;
mod flip;
mod glitch;
mod gradient;
mod holo;
mod letter;
mod matrix;
mod particle;
mod reveal;
mod shine;
mod tilt;
mod type_fx;
mod weather;

pub use blob::BlobFx;
pub use celebration::{CelebrationFx, CelebrationKind, celebration_duration};
pub(crate) use clock::{FRAME, PointerGet, frames, rand01, theme_palette, track_pointer};
pub use clock::{FxClock, FxPointer};
pub use count::{CountEffect, CountFx, count_value};
pub use countdown::{CountdownFx, CountdownLabels, CountdownModel, split_countdown};
pub use effect::{Effect, EffectKind};
pub use flip::{FlipFx, FlipModel};
pub use glitch::{GlitchFx, glitch_burst};
pub use gradient::GradientFx;
pub use holo::HoloFx;
pub use letter::{LETTER_CHARSET, LetterFx, LetterSpeed, LetterTrigger, letter_scramble};
pub use matrix::{MatrixFx, MatrixTrigger, RevealFrom, matrix_delay, matrix_light};
pub use particle::{ParticleFx, mark_points, particle_push};
pub use reveal::{RevealFx, RevealModel, RevealScroll, RevealStyle, reveal_stagger};
pub use shine::ShineFx;
pub use tilt::{TiltCard, TiltCardModel, TiltEffect, TiltFx, tilt_angles, tilt_pose};
pub use type_fx::{TypeFx, TypeMode};
pub use weather::{WeatherFx, WeatherKind, lightning_flash};
