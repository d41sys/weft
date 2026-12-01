//! Files and links in the runtime: file panels and their answers, links, files dragged onto the
//! window, and the app's shortcuts.

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use weft_base::Point;
use weft_platform::KeyEvent;

use super::Runtime;
use crate::act::Act;
use crate::drops::{DropEvent, DropPhase};
use crate::files::{FileChoice, PanelOptions, PanelRequest};
use crate::keep::NodeId;
use crate::shortcuts::Shortcuts;

/// A drag of files over the window: what is dragged and the elements with an `on_drop` that the
/// pointer is over.
pub(super) struct FileDrag {
    paths: Vec<PathBuf>,
    pub(super) over: Vec<NodeId>,
}

impl<S: 'static> Runtime<S> {
    /// Sets where the answers of the file panels go: `Act::open_panel` and `Act::save_panel`
    /// return at once, and what the person chose, or that they cancelled, comes here later,
    /// tagged with what the panel was asked for.
    pub fn on_file_choice(&mut self, handler: impl Fn(&mut S, &mut Act, &FileChoice) + 'static) {
        self.file_handler = Some(Rc::new(handler));
    }

    /// File panels and links go to the system, as a window has them. Without it (a test, a
    /// script) they are kept, to be looked at and answered: see `pending_panels`,
    /// `answer_panel` and `opened_urls`.
    pub fn use_system_files(&mut self) {
        self.system_files = true;
    }

    /// The panels that were asked for and not answered yet, oldest first. Only a runtime that
    /// does not use the system's files keeps them.
    pub fn pending_panels(&self) -> &[PanelRequest] {
        &self.panels
    }

    /// Answers the oldest panel that waits with `paths` (empty: the person cancelled), as the
    /// window would. False when none waits.
    pub fn answer_panel(&mut self, mut paths: Vec<PathBuf>) -> bool {
        if self.panels.is_empty() {
            return false;
        }
        let asked = self.panels.remove(0);
        if matches!(asked.options, PanelOptions::Save(_)) {
            paths.truncate(1);
        }
        self.deliver_choice(FileChoice {
            tag: asked.tag,
            kind: asked.options.kind(),
            paths,
        });
        true
    }

    /// The links this runtime was asked to open, in order, when it does not use the system's
    /// files.
    pub fn opened_urls(&self) -> &[String] {
        &self.opened
    }

    pub(super) fn show_panel(&mut self, asked: PanelRequest) {
        if !self.system_files {
            self.panels.push(asked);
            return;
        }
        let shared = Arc::clone(&self.choices);
        let tag = asked.tag;
        match asked.options {
            PanelOptions::Open(options) => weft_platform::open_panel(&options, move |paths| {
                shared.send(FileChoice {
                    tag,
                    kind: crate::files::PanelKind::Open,
                    paths,
                });
            }),
            PanelOptions::Save(options) => weft_platform::save_panel(&options, move |path| {
                shared.send(FileChoice {
                    tag,
                    kind: crate::files::PanelKind::Save,
                    paths: path.into_iter().collect(),
                });
            }),
        }
    }

    pub(super) fn deliver_choice(&mut self, choice: FileChoice) {
        if let Some(h) = self.file_handler.clone() {
            self.act(|s, a| h(s, a, &choice));
        }
    }

    pub(super) fn open_link(&mut self, url: String) {
        if !weft_platform::url_is_openable(&url) {
            return;
        }
        if self.system_files {
            weft_platform::open_url(&url);
        } else {
            self.opened.push(url);
        }
    }

    /// Sets the app's shortcuts: a key that no focused element took and that is a chord of the
    /// table runs its action, and menus show the chord (see `Cx::shortcut`).
    pub fn set_shortcuts(&mut self, table: Shortcuts<S>) {
        self.shortcut_labels = table.labels();
        self.shortcuts = Some(table);
        self.view_stale = true;
        self.app.stale = true;
    }

    pub(super) fn shortcut_action(&self, ev: &KeyEvent) -> Option<Rc<dyn Fn(&mut S, &mut Act)>> {
        self.shortcuts.as_ref()?.action_for(ev)
    }

    /// Files from another program are being dragged over the window, the pointer at `(x, y)`.
    /// Call it again when the pointer moves. The `on_drop` elements under it hear
    /// `DropPhase::Enter` when it comes on them and `Leave` when it goes off.
    pub fn drop_over(&mut self, paths: &[PathBuf], x: f32, y: f32) {
        self.ensure_layout();
        let at = Point::new(x, y);
        let path = self.path_at(at);
        let drag = self.file_drag.get_or_insert_with(|| FileDrag {
            paths: Vec::new(),
            over: Vec::new(),
        });
        drag.paths = paths.to_vec();
        self.drag_follow(&path, at);
    }

    /// The drag of files left the window or was cancelled.
    pub fn drop_leave(&mut self) {
        self.drag_end(Point::ZERO);
    }

    /// Files were let go at `(x, y)`. The innermost `on_drop` element there hears
    /// `DropPhase::Drop`, and then the ones that had `Enter` hear `Leave`. True when one took
    /// them.
    pub fn drop_files(&mut self, paths: Vec<PathBuf>, x: f32, y: f32) -> bool {
        self.ensure_layout();
        let at = Point::new(x, y);
        let path = self.path_at(at);
        self.file_drag = Some(FileDrag {
            paths: paths.clone(),
            over: Vec::new(),
        });
        self.drag_follow(&path, at);
        let target = path
            .iter()
            .rev()
            .find_map(|&i| self.nodes[i].props.on_drop.clone());
        let taken = target.is_some();
        if let Some(h) = target {
            let ev = DropEvent {
                phase: DropPhase::Drop,
                paths,
                at,
            };
            self.act(|s, a| h(s, a, &ev));
        }
        self.drag_end(at);
        taken
    }

    /// Tells the elements that the drag came on or went off them, given where it is now.
    fn drag_follow(&mut self, path: &[usize], at: Point) {
        let now: Vec<NodeId> = path
            .iter()
            .filter(|&&i| self.nodes[i].props.on_drop.is_some())
            .map(|&i| self.nodes[i].id)
            .collect();
        let Some(drag) = &mut self.file_drag else {
            return;
        };
        let paths = drag.paths.clone();
        let before = std::mem::replace(&mut drag.over, now.clone());
        let left: Vec<NodeId> = before
            .iter()
            .rev()
            .filter(|id| !now.contains(id))
            .copied()
            .collect();
        let entered: Vec<NodeId> = now
            .iter()
            .filter(|id| !before.contains(id))
            .copied()
            .collect();
        self.tell_drop(&left, DropPhase::Leave, &paths, at);
        self.tell_drop(&entered, DropPhase::Enter, &paths, at);
        if !(left.is_empty() && entered.is_empty()) {
            self.state_changed();
        }
    }

    fn drag_end(&mut self, at: Point) {
        let Some(drag) = self.file_drag.take() else {
            return;
        };
        let left: Vec<NodeId> = drag.over.iter().rev().copied().collect();
        self.tell_drop(&left, DropPhase::Leave, &drag.paths, at);
        self.state_changed();
    }

    fn tell_drop(&mut self, ids: &[NodeId], phase: DropPhase, paths: &[PathBuf], at: Point) {
        for &id in ids {
            let Some(h) = self
                .index_of(id)
                .and_then(|i| self.nodes[i].props.on_drop.clone())
            else {
                continue;
            };
            let ev = DropEvent {
                phase,
                paths: paths.to_vec(),
                at,
            };
            self.act(|s, a| h(s, a, &ev));
        }
    }
}
