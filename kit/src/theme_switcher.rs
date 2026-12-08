//! [`ThemeSwitcher`]: light, dark or the system's, as a segmented toggle bound to the scheme.

use std::rc::Rc;

use weft::{Act, Builtin, Cx, El, Key, SchemeChoice};

use crate::button::ButtonSize;
use crate::choice::Choice;
use crate::look::Handler;
use crate::segmented::Segmented;

/// The choices in the order the switcher shows them.
const CHOICES: [SchemeChoice; 3] = [
    SchemeChoice::Light,
    SchemeChoice::Dark,
    SchemeChoice::System,
];

/// Light, dark or the system's appearance (Once UI's `ThemeSwitcher`): a [`Segmented`] of a sun,
/// a moon and a screen. A press asks the window for that scheme (`Act::set_scheme`) and then
/// tells [`ThemeSwitcher::on_change`], where the app keeps the choice it shows. The arrow keys
/// walk it as a radio group. Segments are keyed `<key>:0` (light), `<key>:1` (dark) and
/// `<key>:2` (system).
pub struct ThemeSwitcher<S> {
    key: Key,
    label: String,
    choice: SchemeChoice,
    words: [String; 3],
    show_labels: bool,
    size: ButtonSize,
    on_change: Option<Handler<S, SchemeChoice>>,
}

impl<S: 'static> ThemeSwitcher<S> {
    /// A switcher named `label` for tools, showing `choice` as the one taken.
    pub fn new(key: impl Into<Key>, label: impl Into<String>, choice: SchemeChoice) -> Self {
        ThemeSwitcher {
            key: key.into(),
            label: label.into(),
            choice,
            words: ["Light".into(), "Dark".into(), "System".into()],
            show_labels: false,
            size: ButtonSize::Small,
            on_change: None,
        }
    }

    /// The words of the three choices (English unless told otherwise); they name the icons for
    /// tools, and show with [`ThemeSwitcher::show_labels`].
    pub fn labels(
        mut self,
        light: impl Into<String>,
        dark: impl Into<String>,
        system: impl Into<String>,
    ) -> Self {
        self.words = [light.into(), dark.into(), system.into()];
        self
    }

    /// Shows the words beside the icons (icons alone unless told otherwise).
    pub fn show_labels(mut self, on: bool) -> Self {
        self.show_labels = on;
        self
    }

    /// The height, as a button of this size ([`ButtonSize::Small`] unless told otherwise).
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    /// Runs with the choice taken, after the window was asked for it.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, SchemeChoice) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the switcher.
    pub fn build(self, cx: &Cx) -> El<S> {
        let glyphs = [Builtin::Sun, Builtin::Moon, Builtin::Monitor];
        let choices = self
            .words
            .into_iter()
            .zip(glyphs)
            .map(|(w, g)| Choice::new(w).icon(g));
        let on_change = self.on_change;
        Segmented::new(self.key, self.label, choices)
            .icons_only(!self.show_labels)
            .size(self.size)
            .selected(CHOICES.iter().position(|&c| c == self.choice))
            .on_select(move |s, a, i| {
                let choice = CHOICES[i];
                a.set_scheme(choice);
                if let Some(f) = &on_change {
                    f(s, a, choice);
                }
            })
            .build(cx)
    }
}
