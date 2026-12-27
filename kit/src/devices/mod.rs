//! Frames of devices and windows around a picture of an app, and the things seen on a phone.
//!
//! A frame holds any element. It is laid out at a fixed design size (a phone is a screen of
//! 320 by 680) and drawn at its `scale`, so one number sizes the whole of it, the app inside
//! included. A frame is decoration: it has no role and no name of its own, so what is inside
//! keeps the names it has. Everything is drawn with boxes and paths, in the theme's colours.
//! Nothing that has to be read or pressed is part of a frame.

mod frames;
mod keys;
mod phone;
mod screens;
mod windows;

pub use frames::{
    Cutout, DeviceShowcase, FoldFrame, HandheldFrame, LaptopFrame, MonitorFrame, PhoneFrame,
    TabletFrame, TvFrame, WatchFrame, WatchShape,
};
pub use keys::{
    Keypad, KeypadStyle, ShareAction, ShareRecipient, ShareSheet, SoftKeyboard, SoftKeyboardLabels,
    SoftTap,
};
pub use phone::{
    AppGrid, AppItem, ControlLevel, ControlTiles, ControlToggle, DynamicIsland, HomeBar,
    LockButton, LockScreen, Notice, NoticeBanner, NoticeModel, PhoneStatusBar, PhoneStatusLabels,
    tile_step,
};
pub use screens::{
    CallScreen, CallScreenAction, CallScreenLabels, CallScreenState, Delivery, MessageThread,
    MessageThreadLabels, NowPlaying, NowPlayingLabels, PhoneMessage, track_time,
};
pub use windows::{
    BrowserFrame, BrowserLabels, BrowserStyle, BrowserTab, EditorFrame, TerminalFrame,
    WindowControls, WindowFrame,
};

use weft::{Color, ColorExt, El, Key, Theme, col, el};

/// The colour of a device's body.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Finish {
    /// A dark grey.
    #[default]
    Graphite,
    /// A light grey.
    Silver,
    /// A warm light tone.
    Sand,
    /// The theme's accent.
    Accent,
    /// Any colour the app gives.
    Tint(Color),
}

impl Finish {
    /// The colour of the body.
    pub fn color(self, t: &Theme) -> Color {
        match self {
            Finish::Graphite => Color::BLACK.mix(Color::WHITE, 0.22),
            Finish::Silver => Color::WHITE.mix(Color::BLACK, 0.17),
            Finish::Sand => Color::WHITE
                .mix(t.colors.warning, 0.28)
                .mix(Color::BLACK, 0.08),
            Finish::Accent => t.colors.accent,
            Finish::Tint(color) => color,
        }
    }

    /// The line round the body, a step lighter than it, so it shows on a dark page too.
    fn rim(self, t: &Theme) -> Color {
        self.color(t).mix(Color::WHITE, 0.3)
    }
}

/// The black ring round a screen.
fn bezel() -> Color {
    Color::BLACK.mix(Color::WHITE, 0.055)
}

/// A scale that can be drawn: 1 for what is no number, else from 0.1 to 4.
fn clean_scale(scale: f32) -> f32 {
    if scale.is_finite() {
        scale.clamp(0.1, 4.0)
    } else {
        1.0
    }
}

/// `inner`, designed at `w` by `h`, drawn at `scale`: the box keyed `key` takes the scaled size
/// in the layout, and what is in it is laid out at the design size and scaled from its top left.
fn framed<S>(key: Key, w: f32, h: f32, scale: f32, inner: El<S>) -> El<S> {
    el().key(key).size(w * scale, h * scale).shrink(0.0).child(
        inner
            .absolute()
            .left(0.0)
            .top(0.0)
            .size(w, h)
            .transform_origin(0.0, 0.0)
            .scale(scale),
    )
}

/// A box of a frame at a place in its design.
fn part<S>(x: f32, y: f32, w: f32, h: f32) -> El<S> {
    el().absolute().left(x).top(y).size(w, h)
}

/// A body of `finish`: the slab a screen sits in.
fn body<S>(t: &Theme, finish: Finish, x: f32, y: f32, w: f32, h: f32, radius: f32) -> El<S> {
    part(x, y, w, h)
        .radius(radius)
        .fill(finish.color(t))
        .border(1.5, finish.rim(t))
}

/// A screen at a place in a frame: the app's element, clipped to round corners, on the page
/// colour.
fn screen<S>(t: &Theme, x: f32, y: f32, w: f32, h: f32, radius: f32, content: El<S>) -> El<S> {
    col()
        .absolute()
        .left(x)
        .top(y)
        .size(w, h)
        .radius(radius)
        .clip()
        .fill(t.colors.page)
        .child(content)
}
