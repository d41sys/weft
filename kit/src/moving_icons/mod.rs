//! Icons that act out what they mean, and pictures for empty places: [`MovingIcon`], small line
//! icons that each make the one movement in their nature; [`Illustration`], flat two-tone
//! scenes for when there is nothing to show; and [`IsoScene`], things seen from above a corner.
//! All of them are paths of the kit's own, sharp at any size.

mod data;
mod glyph;
mod icon;
mod iso;
mod path;
mod scenes;

pub use glyph::MovingGlyph;
pub use icon::MovingIcon;
pub use iso::{IsoKind, IsoScene};
pub use scenes::{Illustration, Scene};
