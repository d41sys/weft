//! What a view can see of the window besides the app's state.

use std::cell::Cell;

use crate::theme::{Scheme, Theme};

pub(crate) const READ_SIZE: u8 = 1;
pub(crate) const READ_SCALE: u8 = 2;
pub(crate) const READ_REDUCED: u8 = 4;

/// The window as a view finds it: the theme that follows the system appearance, the size,
/// the display scale and whether motion is reduced. A view takes it as its second argument,
/// `fn(&State, &Cx) -> El<State>`.
///
/// The runtime runs the view again when the theme changes, and when the size, the scale or
/// reduced motion changes and the last run read it; a view that never asks for the size is
/// not run on every step of a resize.
pub struct Cx<'a> {
    theme: &'a Theme,
    size: (f32, f32),
    scale: f32,
    reduced: bool,
    read: Cell<u8>,
}

impl<'a> Cx<'a> {
    pub fn new(theme: &'a Theme, size: (f32, f32), scale: f32, reduced: bool) -> Cx<'a> {
        Cx {
            theme,
            size,
            scale,
            reduced,
            read: Cell::new(0),
        }
    }

    /// Light or dark.
    pub fn scheme(&self) -> Scheme {
        self.theme.scheme
    }

    pub fn is_dark(&self) -> bool {
        self.theme.scheme.is_dark()
    }

    /// The tokens of the look: colours, spacing, radii, type, motion and shadows.
    pub fn theme(&self) -> &Theme {
        self.theme
    }

    /// The window's logical size in px.
    pub fn size(&self) -> (f32, f32) {
        self.mark(READ_SIZE);
        self.size
    }

    /// Physical px per logical px.
    pub fn scale(&self) -> f32 {
        self.mark(READ_SCALE);
        self.scale
    }

    /// Whether the person asked for less movement (see `Runtime::set_reduced_motion`).
    pub fn reduced_motion(&self) -> bool {
        self.mark(READ_REDUCED);
        self.reduced
    }

    fn mark(&self, bit: u8) {
        self.read.set(self.read.get() | bit);
    }

    pub(crate) fn reads(&self) -> u8 {
        self.read.get()
    }
}
