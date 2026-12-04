//! Files and links: the system's open and save panels, and what comes back from them.
//!
//! A handler asks for a panel with `Act::open_panel` or `Act::save_panel` and a tag of its own
//! that says what the answer is for. The panel is shown and the handler returns; when the
//! person has chosen or cancelled, the answer comes to the function the app gave
//! `Runtime::on_file_choice`, on the main thread, through the same queue other threads send
//! closures through (`Proxy`), so the window is woken for it and nothing is polled. A runtime
//! with no window shows no panel: it keeps the requests (`Runtime::pending_panels`) and a test
//! or a script answers them (`Runtime::answer_panel`).

use std::path::PathBuf;

pub use weft_platform::{OpenOptions, SaveOptions};

/// Which panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelKind {
    /// A system open-file panel.
    Open,
    /// A system save-file panel.
    Save,
}

/// What a handler asked the system's file manager to do with a path (`Act::reveal_in_file_manager`,
/// `Act::open_folder`, `Act::preview_file`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileAction {
    /// Show it, selected, in the folder that holds it.
    Reveal,
    /// Open the folder.
    OpenFolder,
    /// Show it in the system's preview.
    Preview,
}

/// What a panel was asked for.
#[derive(Clone, Debug, PartialEq)]
pub enum PanelOptions {
    /// Options for an open-file panel.
    Open(OpenOptions),
    /// Options for a save-file panel.
    Save(SaveOptions),
}

impl PanelOptions {
    /// Returns whether these options are for an open or save panel.
    pub fn kind(&self) -> PanelKind {
        match self {
            PanelOptions::Open(_) => PanelKind::Open,
            PanelOptions::Save(_) => PanelKind::Save,
        }
    }
}

/// A panel that was asked for and has not been answered.
#[derive(Clone, Debug, PartialEq)]
pub struct PanelRequest {
    /// What the handler that asked called it.
    pub tag: String,
    /// Options configuring the requested panel.
    pub options: PanelOptions,
}

/// The answer of a panel.
#[derive(Clone, Debug, PartialEq)]
pub struct FileChoice {
    /// The tag the panel was asked for with.
    pub tag: String,
    /// Whether this choice came from an open or save panel.
    pub kind: PanelKind,
    /// What was chosen: one or more files or folders for an open panel, the one place for a
    /// save panel. Empty when the person cancelled.
    pub paths: Vec<PathBuf>,
}

impl FileChoice {
    /// The person cancelled the panel.
    pub fn cancelled(&self) -> bool {
        self.paths.is_empty()
    }
}
