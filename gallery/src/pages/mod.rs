//! One function for each page of the gallery; each returns the body under the page's title.

mod buttons;
mod icons;
mod layout;
mod motion;
mod rich;
mod surfaces;
mod tokens;
mod typography;

pub use buttons::buttons;
pub use icons::icons;
pub use layout::layout;
pub use motion::motion;
pub use rich::rich_text;
pub use surfaces::surfaces;
pub use tokens::tokens;
pub use typography::typography;
