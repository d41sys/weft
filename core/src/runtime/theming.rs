//! A theme file (see `themefile`): read once, or watched while the app runs so that a saved
//! change is on the screen at the next frame, with no rebuild.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use weft_platform::Waker;

use super::Runtime;
use crate::cx::READ_TUNE;
use crate::themefile::{ThemeFile, ThemeFileError};
use crate::trace::Why;

/// How often a watched file is looked at.
#[cfg(not(target_family = "wasm"))]
const POLL: std::time::Duration = std::time::Duration::from_millis(200);

/// What the thread that watches a file hands over: the text of the file after a change.
#[derive(Default)]
pub(crate) struct Live {
    inbox: Mutex<Option<String>>,
    waker: Mutex<Option<Waker>>,
    /// Which watch is current: a thread of an older one ends.
    watch: AtomicU64,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Live {
    pub(crate) fn pending(&self) -> bool {
        lock(&self.inbox).is_some()
    }

    fn take(&self) -> Option<String> {
        lock(&self.inbox).take()
    }

    #[cfg(not(target_family = "wasm"))]
    fn send(&self, text: String) {
        *lock(&self.inbox) = Some(text);
        let waker = lock(&self.waker).clone();
        if let Some(wake) = waker {
            wake();
        }
    }

    pub(crate) fn set_waker(&self, waker: Waker) {
        *lock(&self.waker) = Some(Waker::clone(&waker));
        if self.pending() {
            waker();
        }
    }
}

/// What tells that a file was written again.
#[cfg(not(target_family = "wasm"))]
fn stamp(path: &Path) -> Option<(std::time::SystemTime, u64)> {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

#[cfg(not(target_family = "wasm"))]
fn spawn_watch(path: PathBuf, live: &Arc<Live>) {
    let id = live.watch.fetch_add(1, Ordering::SeqCst) + 1;
    let weak = Arc::downgrade(live);
    let mut seen = stamp(&path);
    // A thread that cannot be made means a file that is not watched; the theme still loads.
    let _ = std::thread::Builder::new()
        .name("weft-theme-watch".into())
        .spawn(move || {
            loop {
                std::thread::sleep(POLL);
                let Some(live) = weak.upgrade() else { return };
                if live.watch.load(Ordering::SeqCst) != id {
                    return;
                }
                let now = stamp(&path);
                if now != seen {
                    seen = now;
                    // A file in the middle of being saved is read again when it is done: its
                    // stamp changes again.
                    if let Ok(text) = std::fs::read_to_string(&path) {
                        live.send(text);
                    }
                }
            }
        });
}

#[cfg(target_family = "wasm")]
fn spawn_watch(_: PathBuf, _: &Arc<Live>) {}

impl<S: 'static> Runtime<S> {
    /// Reads tokens and values from the text of a theme file (see the module `themefile` for
    /// what it says). What it sets replaces what an earlier one set; a file with an error is not
    /// applied, the earlier one stays, and the error names the line. The view runs again when
    /// the theme is not the one it has, or when it read a value (`Cx::tune`) that changed.
    pub fn set_theme_source(&mut self, source: &str) -> Result<(), ThemeFileError> {
        let file = match ThemeFile::parse(source) {
            Ok(file) => file,
            Err(e) => {
                self.sys.file_error = Some(e.clone());
                return Err(e);
            }
        };
        self.sys.file_error = None;
        self.note(Why::Tokens);
        let tune_changed = self.sys.file.as_ref().map(|f| &f.tune) != Some(&file.tune)
            && !(self.sys.file.is_none() && file.tune.is_empty());
        self.sys.file = Some(file);
        self.apply_theme();
        if tune_changed {
            self.view_stale |= self.view_reads & READ_TUNE != 0;
        }
        Ok(())
    }

    /// `set_theme_source` with the text of the file at `path`.
    pub fn load_theme_file(&mut self, path: impl AsRef<Path>) -> Result<(), ThemeFileError> {
        let path = path.as_ref();
        let text = std::fs::read_to_string(path).map_err(|e| ThemeFileError {
            line: 0,
            message: format!("cannot read {}: {e}", path.display()),
        })?;
        self.set_theme_source(&text)
    }

    /// Loads the theme file at `path`, and, in a debug build (or one made with the `dev-env`
    /// feature of `weft-base`), watches it: each time it is saved the new text is applied at the
    /// next frame, and one with an error is reported on stderr and left out (see
    /// `theme_file_error`). A release build reads the file once and does not watch it. A page
    /// has no files. Fails when the file cannot be read now or has an error in it; it is watched
    /// all the same (where watching is on), so that the one that mends it is taken.
    pub fn watch_theme_file(&mut self, path: impl Into<PathBuf>) -> Result<(), ThemeFileError> {
        let path = path.into();
        let loaded = self.load_theme_file(&path);
        if weft_base::dev::ENABLED {
            self.watched = Some(path.clone());
            spawn_watch(path, &self.live);
        }
        loaded
    }

    /// Stops watching the theme file and puts the theme back to what it was without one.
    pub fn clear_theme_file(&mut self) {
        self.live.watch.fetch_add(1, Ordering::SeqCst);
        self.watched = None;
        self.sys.file_error = None;
        if self.sys.file.take().is_some() {
            self.note(Why::Tokens);
            self.apply_theme();
            self.view_stale |= self.view_reads & READ_TUNE != 0;
        }
    }

    /// Why the last theme file was not applied, until one is.
    pub fn theme_file_error(&self) -> Option<&ThemeFileError> {
        self.sys.file_error.as_ref()
    }

    /// Applies what the watcher found. True when something came.
    pub(super) fn take_live(&mut self) -> bool {
        let Some(text) = self.live.take() else {
            return false;
        };
        if let Err(e) = self.set_theme_source(&text) {
            let name = self
                .watched
                .as_deref()
                .map_or_else(String::new, |p| p.display().to_string());
            eprintln!("weft: {name}: {e} (the theme file is not applied)");
        }
        true
    }
}
