//! What the system says the person wants (larger text, more contrast, less transparency, an
//! accent colour), and how the theme and the paint follow it.
//!
//! The theme a view sees is the one the app chose (or the default of the scheme) with the
//! settings applied: its text sizes scaled, its text and lines raised to a floor of contrast,
//! and, while the app has not chosen colours of its own, the system's accent. Without a setting
//! the theme is the app's, untouched.

use weft_base::Color;
use weft_platform::SystemSettings;

use super::RuntimeCore;
use crate::cx::READ_SYSTEM;
use crate::theme::{Scheme, Theme};
use crate::themefile::{ThemeFile, ThemeFileError};
use crate::trace::Why;

/// The seconds between the presses of a double click when neither the app nor the system say.
pub(crate) const DOUBLE_CLICK_SECONDS: f32 = 0.5;

/// The settings and the theme they were applied to.
pub(crate) struct System {
    /// What the system last told.
    pub settings: SystemSettings,
    /// The theme as the app chose it, before the settings are applied.
    pub base: Theme,
    /// The app chose colours of its own (`set_theme`, `set_themes`): the accent is its.
    pub own_accent: bool,
    /// The app's time for a double click, when it has one.
    pub double_click: Option<f32>,
    /// The theme file, and why the last one was not applied.
    pub file: Option<ThemeFile>,
    pub file_error: Option<ThemeFileError>,
}

impl System {
    pub(crate) fn new(base: Theme) -> System {
        System {
            settings: SystemSettings::default(),
            base,
            own_accent: false,
            double_click: None,
            file: None,
            file_error: None,
        }
    }
}

/// The themes the app has, as a view may ask for the one it is not in (`Cx::theme_for`).
#[derive(Clone, Copy)]
pub(crate) struct Looks<'a> {
    pub themes: Option<&'a (Theme, Theme)>,
    pub sys: &'a System,
}

impl Looks<'_> {
    pub(crate) fn theme_for(self, scheme: Scheme) -> Theme {
        adjusted(
            &chosen(self.themes, scheme),
            self.sys.file.as_ref(),
            &self.sys.settings,
            self.sys.own_accent,
        )
    }
}

/// The theme the app gave for `scheme`, or the default one.
pub(crate) fn chosen(themes: Option<&(Theme, Theme)>, scheme: Scheme) -> Theme {
    match themes {
        Some((light, dark)) => if scheme.is_dark() { dark } else { light }.clone(),
        None => Theme::for_scheme(scheme),
    }
}

/// The theme `base` with the settings applied.
pub(crate) fn adjusted(
    base: &Theme,
    file: Option<&ThemeFile>,
    settings: &SystemSettings,
    own_accent: bool,
) -> Theme {
    let mut theme = base.clone();
    if !own_accent && let Some([r, g, b]) = settings.accent {
        theme = theme.with_accent(Color::rgba8(r, g, b, 255));
    }
    // What the file sets is the last word of the app's look, then the person's settings of
    // contrast and size are applied to it.
    if let Some(file) = file {
        theme = file.apply(&theme);
    }
    if settings.more_contrast {
        theme = theme.more_contrast();
    }
    if settings.text_scale != 1.0 {
        theme = theme.with_text_scale(settings.text_scale);
    }
    theme
}

impl RuntimeCore {
    /// Puts `base` as the theme the settings are applied to, and the result as the theme the view
    /// sees. The view runs again when that is not the theme it has.
    pub(super) fn put_theme(&mut self, base: Theme) {
        self.sys.base = base;
        self.apply_theme();
    }

    pub(super) fn apply_theme(&mut self) {
        let theme = adjusted(
            &self.sys.base,
            self.sys.file.as_ref(),
            &self.sys.settings,
            self.sys.own_accent,
        );
        if self.theme != theme {
            // Only a change in the size of the text moves anything.
            let sized = self.theme.text != theme.text || self.theme.prose != theme.prose;
            self.theme = theme;
            self.view_stale = true;
            self.targets_stale = true;
            self.layout_stale |= sized;
            self.list = None;
        }
    }

    /// The system's settings, told by the window when it opens and when the person changes one:
    /// the theme follows (see the module), a view that read a setting that is not part of the
    /// theme (`Cx::reduce_transparency`, `Cx::wide_color`) runs again, and less transparency
    /// turns the materials and the blur behind boxes into plain colours.
    pub fn set_system(&mut self, settings: SystemSettings) {
        let settings = settings.sanitised();
        if settings == self.sys.settings {
            return;
        }
        self.note(Why::Settings);
        let before = std::mem::replace(&mut self.sys.settings, settings);
        self.apply_theme();
        if before.reduce_transparency != settings.reduce_transparency {
            self.shell.transparency_reduced = settings.reduce_transparency;
            self.list = None;
        }
        if (
            before.reduce_transparency,
            before.wide_color,
            before.more_contrast,
        ) != (
            settings.reduce_transparency,
            settings.wide_color,
            settings.more_contrast,
        ) || before.accent != settings.accent
            || before.text_scale != settings.text_scale
        {
            self.view_stale |= self.view_reads & READ_SYSTEM != 0;
        }
    }

    /// The system's settings as the runtime last was told.
    pub fn system(&self) -> SystemSettings {
        self.sys.settings
    }

    /// The most seconds between the presses of a double click: the app's own time, `None`
    /// follows the system's.
    pub fn set_double_click_interval(&mut self, seconds: Option<f32>) {
        self.sys.double_click = seconds.filter(|s| s.is_finite() && *s > 0.0);
    }

    /// How frames are paced: whether they wait for the display, the cap for motion nobody
    /// steers, and the ceiling on every frame (`weft_platform::Pacing`). The window asks again
    /// after each frame.
    pub fn set_pacing(&mut self, pacing: weft_platform::Pacing) {
        self.pacing = pacing;
    }

    /// How frames are paced now.
    pub fn pacing(&self) -> weft_platform::Pacing {
        self.pacing
    }

    /// The app's own time for a double click, when it has one.
    pub(crate) fn app_double_click(&self) -> Option<f32> {
        self.sys.double_click
    }

    /// The most seconds between the presses of a double click now: the app's, else the system's,
    /// else half a second.
    pub fn double_click_interval(&self) -> f32 {
        self.sys
            .double_click
            .or(self.sys.settings.double_click_seconds)
            .unwrap_or(DOUBLE_CLICK_SECONDS)
    }
}
