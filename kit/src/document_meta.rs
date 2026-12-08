//! What the window says about the document it shows: [`DocumentMeta`].

use std::path::PathBuf;

use weft::Act;

/// The window's title, the file it shows and whether that has unsaved changes, and the badge on
/// the application's icon: Once UI's `Meta`, for a window. [`DocumentMeta::apply`] tells the
/// window what changed since it was last applied, and nothing when nothing did.
///
/// Where it shows: the title in the title bar, the window list and the switcher (the page's
/// title on the web); the file's icon and the edited dot in a Mac's title bar; the badge on the
/// Dock icon. A system without one of these keeps the value and shows nothing.
///
/// ```
/// use weft_kit::DocumentMeta;
///
/// let meta = DocumentMeta::new("Report.md — Notes").file("/tmp/Report.md").edited(true).badge("2");
/// assert_eq!(meta.title, "Report.md — Notes");
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DocumentMeta {
    /// The window's title; empty leaves the title the window has.
    pub title: String,
    /// The file the window shows.
    pub represented_file: Option<PathBuf>,
    /// The file has changes that are not saved.
    pub edited: bool,
    /// The words on the application's icon (a count); empty shows none.
    pub badge: String,
}

impl DocumentMeta {
    /// The meta of a window titled `title`.
    pub fn new(title: impl Into<String>) -> DocumentMeta {
        DocumentMeta {
            title: title.into(),
            ..DocumentMeta::default()
        }
    }

    /// The file the window shows.
    pub fn file(mut self, path: impl Into<PathBuf>) -> Self {
        self.represented_file = Some(path.into());
        self
    }

    /// Whether the file has changes that are not saved.
    pub fn edited(mut self, on: bool) -> Self {
        self.edited = on;
        self
    }

    /// The words on the application's icon; empty shows none.
    pub fn badge(mut self, label: impl Into<String>) -> Self {
        self.badge = label.into();
        self
    }

    /// Tells the window what differs from `applied` (what was applied last; the default for a
    /// window that has had none), through `a`, and makes `applied` this. A value that is the
    /// same is not sent again, so this may run after every change of the state.
    pub fn apply(&self, applied: &mut DocumentMeta, a: &mut Act) {
        let changed = self.changes(applied);
        if changed.title {
            a.set_title(self.title.clone());
        }
        if changed.file {
            a.set_represented_file(self.represented_file.clone(), self.edited);
        }
        if changed.badge {
            a.set_badge(self.badge.clone());
        }
        applied.clone_from(self);
    }

    /// Which of the window's values differ from `applied`. An empty title is not sent: it
    /// would leave the window with no name.
    fn changes(&self, applied: &DocumentMeta) -> Changes {
        Changes {
            title: !self.title.is_empty() && self.title != applied.title,
            file: self.represented_file != applied.represented_file
                || self.edited != applied.edited,
            badge: self.badge != applied.badge,
        }
    }
}

/// What [`DocumentMeta::apply`] sends.
#[derive(Debug, PartialEq, Eq)]
struct Changes {
    title: bool,
    file: bool,
    badge: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_values_that_differ_are_sent() {
        let none = DocumentMeta::default();
        assert_eq!(
            none.changes(&none),
            Changes {
                title: false,
                file: false,
                badge: false
            }
        );
        let a = DocumentMeta::new("A").file("/a").badge("1");
        assert_eq!(
            a.changes(&none),
            Changes {
                title: true,
                file: true,
                badge: true
            }
        );
        let edited = a.clone().edited(true);
        assert_eq!(
            edited.changes(&a),
            Changes {
                title: false,
                file: true,
                badge: false
            }
        );
        // An empty title keeps the window's name.
        assert!(!DocumentMeta::default().changes(&a).title);
        assert!(DocumentMeta::default().changes(&a).badge);
    }
}
