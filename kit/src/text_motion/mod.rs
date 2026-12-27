//! Text that comes, changes, is marked and is shaped.
//!
//! Coming: [`TextReveal`], [`ReadingText`]. Changing: [`TextSwap`], [`RotatingWord`]. Marked:
//! [`TextMark`]. Shaped: [`CurvedText`], [`DecorText`], [`FitText`], [`NearText`].
//!
//! Every part gives assistive tools its plain text once; the letters it is drawn from are
//! hidden from them.

mod curved;
mod decor;
mod face;
mod fit;
mod mark;
mod near;
mod reading;
mod reveal;
mod swap;
mod ticker;

pub use curved::{CurveShape, CurvedText, curve_place};
pub use decor::{DecorLook, DecorText};
pub use fit::{FitText, fit_size};
pub use mark::{TextMark, TextMarkKind};
pub use near::{NearEffect, NearModel, NearText, near_strength};
pub use reading::{ReadingText, reading_index};
pub use reveal::{TextReveal, TextRevealStyle, TextRevealUnit, text_stagger};
pub use swap::{SwapWay, TextSwap};
pub use ticker::{RotatingWord, RotatingWordLabels, RotatingWordModel};
