//! Layouts and effects that follow the scroll or the pointer.
//!
//! Rows that fold what does not fit ([`OverflowList`]) and the marks a box can carry
//! ([`Watermark`], [`CornerRibbon`], [`BorderBeam`]); rows, cards and sheets that are swiped or
//! dragged ([`SwipeActions`], [`SwipeDeck`], [`SwipeConfirm`], [`PullToRefresh`],
//! [`DragDismiss`]); views that act out their own scrolling ([`StickyStack`], [`SectionStack`],
//! [`ParallaxLayers`], [`ZoomReveal`], [`FooterReveal`], [`ScrollStory`], [`ScrollTimeline`],
//! [`InfiniteLoader`]); and things that answer the pointer ([`Magnetic`],
//! [`CursorSpotlight`], [`CursorSparks`], [`CursorFollower`], [`Magnifier`], [`ImageTrail`],
//! [`ScratchCard`]).
//!
//! What a part remembers between frames is a small model the app keeps. A scroll or a pointer
//! move runs the view only when what the part draws has changed. Under reduced motion nothing
//! moves on its own, nothing follows the pointer as decoration, and every part still shows
//! all of its content.

mod layout;
mod marks;
mod pointer;
mod scrolling;
mod swipe;

pub use layout::{OverflowList, overflow_fit};
pub(crate) use marks::beam_light;
pub use marks::{BeamStyle, BorderBeam, CornerRibbon, RibbonCorner, Watermark};
pub use pointer::{
    CursorFollower, CursorSparks, CursorSpotlight, ImageTrail, Magnetic, Magnifier, PointerSpot,
    ScratchCard, ScratchModel, TrailModel,
};
pub use scrolling::{
    FooterReveal, InfiniteLoader, LoaderLabels, LoaderState, ParallaxLayers, ScrollSpot,
    ScrollStory, ScrollTimeline, SectionStack, StickyStack, ZoomReveal,
};
pub use swipe::{
    DismissWay, DragDismiss, DragDismissModel, PullLabels, PullModel, PullToRefresh, SwipeAction,
    SwipeActions, SwipeConfirm, SwipeConfirmModel, SwipeDeck, SwipeDeckLabels, SwipeDeckModel,
    SwipeModel, SwipeSide, SwipeWay, swipe_settle,
};

/// `v`, or 0 for what is not a number.
fn finite(v: f32) -> f32 {
    if v.is_finite() { v } else { 0.0 }
}

/// `v` as a length: a number of px that is not negative and not absurd.
fn length(v: f32) -> f32 {
    finite(v).clamp(0.0, 100_000.0)
}
