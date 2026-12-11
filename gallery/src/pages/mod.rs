//! One function for each page of the gallery; each returns the body under the page's title.

mod accessibility;
mod buttons;
mod files;
mod icons;
mod layout;
mod long_list;
mod markdown;
mod media;
mod motion;
mod overlays;
mod paths;
mod rich;
mod rtl;
mod scrolling;
mod selection;
mod settings;
mod shortcuts;
mod spelling;
mod streaming;
mod surfaces;
mod system;
mod text_fields;
mod tokens;
mod typography;

pub(crate) use accessibility::{Accessibility, accessibility};
pub use buttons::buttons;
pub use files::files;
pub use icons::icons;
pub use layout::layout;
pub use long_list::long_list;
pub use markdown::{
    DIAGRAMS, LANGUAGES, LONG, MATHS, PROSE, SAMPLE, SOFT, STYLED, markdown, spaced_prose,
};
pub use media::{VIETNAMESE_CAPTIONS, media};
pub use motion::motion;
pub use overlays::overlays;
pub use paths::{clips, shapes, trims};
pub use rich::rich_text;
pub use rtl::{catalogs, rtl};
pub use scrolling::scrolling;
pub use selection::{CHAT_REPLY, selection};
pub use settings::settings;
pub use shortcuts::shortcuts;
pub use spelling::spelling;
pub use streaming::streaming;
pub use surfaces::surfaces;
pub use system::{chrome, lifecycle, notifications, secrets};
pub use text_fields::text_fields;
pub use tokens::tokens;
pub use typography::typography;
