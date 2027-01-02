//! Files and links in the runtime: file panels and their answers, links, files dragged onto the
//! window, and the app's shortcuts.

use std::borrow::Cow;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use weft_base::Point;
use weft_platform::{Dragged, KeyEvent};

use super::{Runtime, RuntimeCore};
use crate::act::Act;
use crate::drops::{DropAction, DropEvent, DropPayload, DropPhase};
use crate::el::{Handler, downcast_mut};
use crate::files::{FileAction, FileChoice, PanelOptions, PanelRequest, SaveOptions};
use crate::keep::NodeId;
use crate::shortcuts::{RawShortcuts, Shortcuts};
use crate::trace::Why;

/// A drag from another program over the window: what is dragged, the elements with an `on_drop`
/// that take it and that the pointer is over, and the ones that refuse it.
pub(super) struct FileDrag {
    payload: DropPayload,
    pub(super) over: Vec<NodeId>,
    /// The `on_drop` elements that refuse the drag, when no element under the pointer takes it.
    pub(super) rejected: Vec<NodeId>,
}

impl FileDrag {
    fn new(payload: DropPayload) -> Self {
        FileDrag {
            payload,
            over: Vec::new(),
            rejected: Vec::new(),
        }
    }
}

/// Writes `bytes` to the file at `path`, all of them or none: they go to a new file beside it,
/// which then takes its place. A failure leaves the file that was there as it was, unless the
/// folder takes no new file or does not let it take the old one's place: then the file itself is
/// written.
fn replace_file(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    // A link stays one: what it points to is replaced.
    let target = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    // A file that may not be written is not replaced either.
    match std::fs::OpenOptions::new().write(true).open(&target) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    let mut n = 0;
    let (beside, file) = loop {
        let beside = target.with_file_name(format!(".weft-save-{n}.tmp"));
        match options.open(&beside) {
            Ok(file) => break (beside, file),
            // Another save is under way there, or one was cut off.
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && n < 100 => n += 1,
            // The file may be written and its folder not: then there is no other way.
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                return std::fs::write(&target, bytes);
            }
            Err(e) => return Err(e),
        }
    };
    // The file is closed at the end of the block, before it is renamed.
    let written = {
        let mut file = file;
        file.write_all(bytes)
            // A disk that is full may say so only here.
            .and_then(|()| file.sync_all())
            .and_then(|()| match std::fs::metadata(&target) {
                Ok(old) => file.set_permissions(old.permissions()),
                Err(_) => Ok(()),
            })
    };
    let done = written.and_then(|()| match std::fs::rename(&beside, &target) {
        // A sticky folder lets another's file be written and not replaced.
        Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
            std::fs::write(&target, bytes)
        }
        renamed => renamed,
    });
    // It is gone when it took the file's place.
    let _ = std::fs::remove_file(&beside);
    done
}

impl<S: 'static> Runtime<S> {
    /// Sets where the answers of the file panels go: `Act::open_panel` and `Act::save_panel`
    /// return at once, and what the person chose, or that they cancelled, comes here later,
    /// tagged with what the panel was asked for.
    pub fn on_file_choice(&mut self, handler: impl Fn(&mut S, &mut Act, &FileChoice) + 'static) {
        self.core.file_handler = Some(Rc::new(move |s, a, c| handler(downcast_mut::<S>(s), a, c)));
    }

    /// Sets the app's shortcuts: a key that no focused element took and that is a chord of the
    /// table runs its action, and menus show the chord (see `Cx::shortcut`).
    pub fn set_shortcuts(&mut self, table: Shortcuts<S>) {
        self.core.set_shortcuts_raw(table.raw);
    }
}

impl RuntimeCore {
    pub(crate) fn set_shortcuts_raw(&mut self, table: RawShortcuts) {
        self.shortcut_labels = table.labels();
        self.shortcuts = Some(table);
        self.view_stale = true;
        self.app.stale = true;
    }

    /// File panels and links go to the system, as a window has them. Without it (a test, a
    /// script) they are kept, to be looked at and answered: see `pending_panels`,
    /// `answer_panel` and `opened_urls`.
    pub fn use_system_files(&mut self) {
        self.system_files = true;
        self.set_share_sheet(weft_platform::can_share());
    }

    /// Whether the view is told the system has a share sheet ([`crate::Cx::can_share`]). A
    /// window sets it from the system (`use_system_files`); a test or a script sets it to see
    /// a view as it is on a system that has one. Off until then.
    pub fn set_share_sheet(&mut self, on: bool) {
        if self.share_sheet != on {
            self.share_sheet = on;
            self.view_stale = true;
            self.app.stale = true;
        }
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

    pub(super) fn show_panel(&mut self, mut asked: PanelRequest) {
        let (PanelOptions::Open(crate::files::OpenOptions { filter_name, .. })
        | PanelOptions::Save(SaveOptions { filter_name, .. })) = &mut asked.options;
        filter_name.get_or_insert_with(|| {
            self.strings
                .get(crate::strings::key::FILES_FILTER)
                .to_string()
        });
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
        // The place a picture was to be saved at is for the runtime, not the app.
        if let Some(at) = self.saving.iter().position(|(tag, _)| *tag == choice.tag) {
            let (_, picture) = self.saving.remove(at);
            if let Some(path) = choice.paths.first()
                && let Err(e) = picture
                    .png()
                    .and_then(|png| replace_file(path, &png).map_err(|e| e.to_string()))
            {
                eprintln!("weft: picture not saved to {}: {e}", path.display());
            }
            return;
        }
        if let Some(h) = self.file_handler.clone() {
            self.act(|s, a| h(s, a, &choice));
        }
    }

    /// What this runtime was asked to do with paths in the file manager, in order, when it does
    /// not use the system's files.
    pub fn file_actions(&self) -> &[(FileAction, PathBuf)] {
        &self.file_actions
    }

    pub(super) fn file_action(&mut self, what: FileAction, path: PathBuf) {
        if self.system_files {
            match what {
                FileAction::Reveal => weft_platform::reveal_in_file_manager(&path),
                FileAction::OpenFolder => weft_platform::open_folder(&path),
                FileAction::Preview => weft_platform::preview_file(&path),
            };
        } else {
            self.file_actions.push((what, path));
        }
    }

    /// The texts this runtime was asked to share, in order, when it does not use the system's.
    pub fn shared_texts(&self) -> &[String] {
        &self.shared
    }

    pub(super) fn share_text(&mut self, text: String) {
        if text.is_empty() {
            return;
        }
        if self.system_files {
            weft_platform::share_text(&text);
        } else {
            self.shared.push(text);
        }
    }

    /// Asks where `picture` is to be saved; the runtime writes it there as a PNG.
    pub(super) fn save_picture(&mut self, picture: crate::image::Picture) {
        self.saving_next += 1;
        let tag = format!("weft-save-picture:{}", self.saving_next);
        let options = SaveOptions::new()
            .name(picture.file_name())
            .extensions(["png"]);
        self.saving.push((tag.clone(), picture));
        self.show_panel(PanelRequest {
            tag,
            options: PanelOptions::Save(options),
        });
    }

    /// The words this runtime was asked to look up, in order, when it does not use the system's.
    pub fn looked_up(&self) -> &[String] {
        &self.looked_up
    }

    pub(super) fn look_up(&mut self, text: String) {
        if text.trim().is_empty() {
            return;
        }
        if self.system_files {
            weft_platform::look_up(&text);
        } else {
            self.looked_up.push(text);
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

    /// Finds the action for shortcut chord `ev`: innermost matching `El::shortcuts` on the
    /// focused element or its ancestors (stopping at an input-taking overlay or modal barrier),
    /// then the window's `Runtime::set_shortcuts` table. Suppressed while the focused field is
    /// composing with an input method.
    pub(super) fn shortcut_action(&self, focus: Option<usize>, ev: &KeyEvent) -> Option<Handler> {
        if focus.is_some_and(|f| {
            self.nodes[f]
                .field
                .as_deref()
                .is_some_and(|s| s.buf.is_composing())
        }) {
            return None;
        }
        self.scoped_shortcut_action(focus, ev)
            .or_else(|| self.shortcuts.as_ref()?.action_for(ev))
    }

    pub(super) fn scoped_shortcut_action(
        &self,
        focus: Option<usize>,
        ev: &KeyEvent,
    ) -> Option<Handler> {
        let mut at = if let Some(top) = self.top_overlay() {
            match focus {
                Some(f) if self.within(f, top) => Some(f),
                _ => Some(top),
            }
        } else {
            focus.or((!self.nodes.is_empty()).then_some(0))
        };
        while let Some(i) = at {
            let n = &self.nodes[i];
            if !self.is_disabled(i)
                && let Some(h) = n.props.shortcuts.as_deref().and_then(|s| s.action_for(ev))
            {
                return Some(h);
            }
            if n.props.takes_input() || n.props.a11y.modal {
                break;
            }
            at = self.key_parent(i);
        }
        None
    }

    /// Files from another program are being dragged over the window, the pointer at `(x, y)`.
    /// Call it again when the pointer moves. The `on_drop` elements under it hear
    /// `DropPhase::Enter` when it comes on them and `Leave` when it goes off.
    pub fn drop_over(&mut self, paths: &[PathBuf], x: f32, y: f32) {
        self.drag_at(Cow::Owned(Dragged::Files(paths.to_vec())), Point::new(x, y));
    }

    /// `drop_over` for text, an address or a picture as well as files.
    pub fn drop_payload_over(&mut self, dragged: &Dragged, x: f32, y: f32) {
        self.drag_at(Cow::Borrowed(dragged), Point::new(x, y));
    }

    fn drag_at(&mut self, dragged: Cow<'_, Dragged>, at: Point) {
        self.note(Why::Input);
        let mut previous = None;
        if !self
            .file_drag
            .as_ref()
            .is_some_and(|d| d.payload.matches_dragged(&dragged))
        {
            let payload = DropPayload::from_dragged(dragged.into_owned());
            if self
                .file_drag
                .as_ref()
                .is_some_and(|d| d.payload.kind() != payload.kind())
            {
                self.drag_end(at);
            }
            match &mut self.file_drag {
                Some(drag) => previous = Some(std::mem::replace(&mut drag.payload, payload)),
                slot => *slot = Some(FileDrag::new(payload)),
            }
        }
        self.ensure_layout();
        self.drag_follow(&self.path_at(at), at, previous.as_ref());
    }

    /// The drag left the window or was cancelled.
    pub fn drop_leave(&mut self) {
        self.note(Why::Input);
        self.drag_end(Point::ZERO);
    }

    /// Files were let go at `(x, y)`. The innermost `on_drop` element there that takes them
    /// hears `DropPhase::Drop`, and then the ones that had `Enter` hear `Leave`. True when one
    /// took them.
    pub fn drop_files(&mut self, paths: Vec<PathBuf>, x: f32, y: f32) -> bool {
        self.drop_payload(Dragged::Files(paths), x, y)
    }

    /// `drop_files` for text, an address or a picture as well as files.
    pub fn drop_payload(&mut self, dragged: Dragged, x: f32, y: f32) -> bool {
        let at = Point::new(x, y);
        self.drag_at(Cow::Owned(dragged), at);
        let target = self
            .file_drag
            .as_ref()
            .and_then(|d| d.over.last().copied())
            .and_then(|id| self.index_of(id));
        if let Some(i) = target {
            self.tell_drop(&[self.nodes[i].id], DropPhase::Drop, at, None);
        }
        self.drag_end(at);
        target.is_some()
    }

    /// What a drop of the drag over the window would be now: the action of the innermost element
    /// that takes it. `None` when none does.
    pub fn drop_action(&self) -> Option<DropAction> {
        let drag = self.file_drag.as_ref()?;
        let i = self.index_of(*drag.over.last()?)?;
        self.action_of(i, &drag.payload)
    }

    pub(crate) fn prefers_drop(
        &mut self,
        preferred: &Dragged,
        fallback: &Dragged,
        at: Point,
    ) -> bool {
        self.ensure_layout();
        let preferred = DropPayload::from_dragged(preferred.clone());
        let fallback = DropPayload::from_dragged(fallback.clone());
        for i in self.path_at(at).into_iter().rev() {
            let p = &self.nodes[i].props;
            if p.on_drop.is_none() || self.is_disabled(i) {
                continue;
            }
            match &p.drop_accepts {
                None => return false,
                Some(accept) if accept(&preferred).is_some() => return true,
                Some(accept) if accept(&fallback).is_some() => return false,
                Some(_) => {}
            }
        }
        false
    }

    pub(super) fn drop_rejections(&self) -> Vec<crate::Key> {
        self.file_drag
            .iter()
            .flat_map(|d| &d.rejected)
            .filter_map(|&id| self.nodes[self.index_of(id)?].props.key.clone())
            .collect()
    }

    /// What element `i` does with `payload`: `None` when it refuses it.
    fn action_of(&self, i: usize, payload: &DropPayload) -> Option<DropAction> {
        match &self.nodes[i].props.drop_accepts {
            Some(f) => f(payload),
            None => Some(DropAction::Copy),
        }
    }

    /// Tells the elements that the drag came on or went off them, given where it is now.
    fn drag_follow(&mut self, path: &[usize], at: Point, previous: Option<&DropPayload>) {
        let Some(drag) = &self.file_drag else {
            return;
        };
        let (mut taking, mut refusing) = (Vec::new(), Vec::new());
        for &i in path {
            if self.nodes[i].props.on_drop.is_none() || self.is_disabled(i) {
                continue;
            }
            if self.action_of(i, &drag.payload).is_some() {
                taking.push(self.nodes[i].id);
            } else {
                refusing.push(self.nodes[i].id);
            }
        }
        // A refusal shows only where nothing takes the drag.
        if !taking.is_empty() {
            refusing.clear();
        }
        let Some(drag) = &mut self.file_drag else {
            return;
        };
        let before = std::mem::replace(&mut drag.over, taking);
        let rejected_changed = drag.rejected != refusing;
        drag.rejected = refusing;
        let left: Vec<NodeId> = before
            .iter()
            .rev()
            .filter(|id| !drag.over.contains(id))
            .copied()
            .collect();
        let entered: Vec<NodeId> = drag
            .over
            .iter()
            .filter(|id| !before.contains(id))
            .copied()
            .collect();
        self.tell_drop(&left, DropPhase::Leave, at, previous);
        self.tell_drop(&entered, DropPhase::Enter, at, None);
        if !(left.is_empty() && entered.is_empty()) || rejected_changed {
            self.state_changed();
        }
    }

    fn drag_end(&mut self, at: Point) {
        let Some(drag) = self.file_drag.as_ref() else {
            return;
        };
        let left: Vec<NodeId> = drag.over.iter().rev().copied().collect();
        self.tell_drop(&left, DropPhase::Leave, at, None);
        self.file_drag = None;
        self.state_changed();
    }

    /// Tells `phase` to the `on_drop` of each element in `ids` that is still there.
    fn tell_drop(
        &mut self,
        ids: &[NodeId],
        phase: DropPhase,
        at: Point,
        previous: Option<&DropPayload>,
    ) {
        for &id in ids {
            let Some(i) = self.index_of(id) else {
                continue;
            };
            let (Some(h), Some(drag)) =
                (self.nodes[i].props.on_drop.clone(), self.file_drag.as_ref())
            else {
                continue;
            };
            let payload = previous.unwrap_or(&drag.payload).clone();
            let action = self.action_of(i, &payload).unwrap_or_default();
            let paths = match &payload {
                DropPayload::Files(p) => p.clone(),
                _ => Vec::new(),
            };
            let ev = DropEvent {
                phase,
                payload,
                action,
                paths,
                at,
            };
            self.act(|s, a| h(s, a, &ev));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(unix)]
    fn a_file_that_may_not_be_written_is_not_replaced() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("weft-readonly-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("kept.png");
        std::fs::write(&file, b"old").unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o444)).unwrap();
        assert!(replace_file(&file, b"new").is_err());
        assert_eq!(std::fs::read(&file).unwrap(), b"old");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_file_that_cannot_be_written_is_an_error_and_leaves_nothing_behind() {
        let dir = std::env::temp_dir().join(format!("weft-replace-{}", std::process::id()));
        // A folder where the file is to go: all is written, and then it cannot take the place.
        let taken = dir.join("taken.png");
        std::fs::create_dir_all(taken.join("inside")).unwrap();
        assert!(replace_file(&taken, b"new").is_err());
        assert!(replace_file(&dir.join("missing/new.png"), b"new").is_err());
        let left: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(left, ["taken.png"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
