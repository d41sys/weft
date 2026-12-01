//! Files in a page: the person gives them through an input element (`open_panel`) or by dropping
//! them on the canvas.
//!
//! A page has no file system. A file it is given is read into memory at once (the browser only
//! lets it read a file's bytes through a promise), and is named by a path of the folder
//! `FILES_ROOT` that only `read` knows: the rest of weft names a file by a path, and reads it
//! with `read_file`. What is held is capped (`HELD_LIMIT`), oldest first.

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use js_sys::Uint8Array;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{DragEvent, File, HtmlCanvasElement, HtmlInputElement};
use weft_base::Point;

use super::{Listener, document};
use crate::browser;
use crate::drag::{Dragged, DropAction};
use crate::files::OpenOptions;

/// The most bytes of files held, and the most of one file the page takes.
const HELD_LIMIT: usize = 256 * 1024 * 1024;
const FILE_LIMIT: usize = 128 * 1024 * 1024;

#[derive(Default)]
struct Held {
    serial: u64,
    bytes: usize,
    order: VecDeque<PathBuf>,
    files: HashMap<PathBuf, Vec<u8>>,
}

thread_local! {
    static HELD: RefCell<Held> = RefCell::new(Held::default());
    /// The input elements of panels that wait for an answer.
    static PANELS: RefCell<HashMap<u64, Vec<Listener>>> = RefCell::new(HashMap::new());
}

/// The bytes of a file the page was given.
pub(crate) fn read(path: &Path) -> io::Result<Vec<u8>> {
    HELD.with(|h| h.borrow().files.get(path).cloned())
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "a page can read only the files it was given",
            )
        })
}

/// Holds `bytes` under a new path named for `name`; the oldest files go to make room.
fn hold(name: &str, bytes: Vec<u8>) -> PathBuf {
    HELD.with(|h| {
        let mut h = h.borrow_mut();
        h.serial += 1;
        let path = browser::file_path(h.serial, name);
        h.bytes += bytes.len();
        h.files.insert(path.clone(), bytes);
        h.order.push_back(path.clone());
        while h.bytes > HELD_LIMIT && h.order.len() > 1 {
            if let Some(old) = h.order.pop_front()
                && let Some(gone) = h.files.remove(&old)
            {
                h.bytes -= gone.len();
            }
        }
        path
    })
}

/// Reads `file` and holds it. `None` when it is too big or the browser would not give it.
async fn take(file: File) -> Option<PathBuf> {
    if file.size() > FILE_LIMIT as f64 {
        super::warn(&format!(
            "weft: {} is over {} MB and is not taken",
            file.name(),
            FILE_LIMIT >> 20
        ));
        return None;
    }
    let buffer = JsFuture::from(file.array_buffer()).await.ok()?;
    let bytes = Uint8Array::new(&buffer).to_vec();
    Some(hold(&file.name(), bytes))
}

async fn take_all(files: Vec<File>) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for file in files {
        paths.extend(take(file).await);
    }
    paths
}

fn list(files: Option<web_sys::FileList>) -> Vec<File> {
    files.map_or_else(Vec::new, |l| {
        (0..l.length()).filter_map(|i| l.get(i)).collect()
    })
}

/// An open panel: a file input the person is made to click. `done` gets the files once they are
/// read, or nothing when the person cancels.
pub(crate) fn open_panel(options: &OpenOptions, done: Box<dyn FnOnce(Vec<PathBuf>) + Send>) {
    let Some(doc) = document() else {
        return done(Vec::new());
    };
    let Some(body) = doc.body() else {
        return done(Vec::new());
    };
    let Some(input) = doc
        .create_element("input")
        .ok()
        .and_then(|e| e.dyn_into::<HtmlInputElement>().ok())
    else {
        return done(Vec::new());
    };
    input.set_type("file");
    input.set_multiple(options.multiple || options.directories);
    if options.directories {
        let _ = input.set_attribute("webkitdirectory", "");
    } else {
        let accept = browser::accept(&options.extensions);
        if !accept.is_empty() {
            input.set_accept(&accept);
        }
    }
    let _ = input.set_attribute("style", "display:none");
    let _ = body.append_child(&input);
    let serial = HELD.with(|h| {
        let mut h = h.borrow_mut();
        h.serial += 1;
        h.serial
    });
    let done = Rc::new(RefCell::new(Some(done)));
    let finish = {
        let input = input.clone();
        move |paths: Vec<PathBuf>| {
            input.remove();
            // Dropped after this call returns: a listener cannot end itself while it runs.
            if let Some(done) = done.borrow_mut().take() {
                done(paths);
            }
            let panels = PANELS.with(|p| p.borrow_mut().remove(&serial));
            spawn_local(async move { drop(panels) });
        }
    };
    let finish = Rc::new(finish);
    let on_change = {
        let input = input.clone();
        let finish = Rc::clone(&finish);
        Listener::new(
            &input.clone().into(),
            "change",
            false,
            move |_: web_sys::Event| {
                let files = list(input.files());
                let finish = Rc::clone(&finish);
                spawn_local(async move { finish(take_all(files).await) });
            },
        )
    };
    let on_cancel = {
        let finish = Rc::clone(&finish);
        Listener::new(
            &input.clone().into(),
            "cancel",
            false,
            move |_: web_sys::Event| finish(Vec::new()),
        )
    };
    PANELS.with(|p| p.borrow_mut().insert(serial, vec![on_change, on_cancel]));
    input.click();
}

// ---- Dragging files over the canvas ----

/// What a drag of files over the canvas did.
pub(crate) enum Drag {
    /// Files are over the canvas at `at`, logical px from its top left; the page is told only
    /// how many.
    Over { count: usize, at: Point },
    /// The drag left, or was given up.
    Left,
    /// The files were dropped at `at`, and are held under `paths`.
    Drop { paths: Vec<PathBuf>, at: Point },
    /// Text or an address is over the canvas at `at`. The page is told which, and not what: the
    /// content is the drop's to give, so the text here is empty.
    Kind { dragged: Dragged, at: Point },
    /// Text or an address was dropped at `at`.
    Typed { dragged: Dragged, at: Point },
}

/// What a drag that is not of files carries, when it is text or an address: the address when it
/// has one, else the text. `with_content` reads it (only a drop may).
fn typed(event: &DragEvent, with_content: bool) -> Option<Dragged> {
    let d = event.data_transfer()?;
    let has = |kind: &str| {
        d.types()
            .iter()
            .any(|t| t.as_string().as_deref() == Some(kind))
    };
    let read = |kind: &str| {
        if with_content {
            d.get_data(kind).unwrap_or_default()
        } else {
            String::new()
        }
    };
    if has("Files") {
        None
    } else if has("text/uri-list") {
        // The first address of the list, which may have comments in it.
        let list = read("text/uri-list");
        let first = list
            .lines()
            .find(|l| !l.is_empty() && !l.starts_with('#'))
            .unwrap_or("");
        Some(Dragged::Url(first.to_string()))
    } else if has("text/plain") {
        Some(Dragged::Text(read("text/plain")))
    } else {
        None
    }
}

fn carries_files(event: &DragEvent) -> bool {
    event.data_transfer().is_some_and(|d| {
        d.types()
            .iter()
            .any(|t| t.as_string().as_deref() == Some("Files"))
    })
}

fn point(canvas: &HtmlCanvasElement, event: &DragEvent) -> Point {
    let r = canvas.get_bounding_client_rect();
    Point::new(
        (event.client_x() - r.left()) as f32,
        (event.client_y() - r.top()) as f32,
    )
}

/// The pointer of the drag for what a drop would be; a refused drag is not let drop (without
/// `prevent_default` the browser does not deliver the drop).
fn show_effect(e: &DragEvent, action: Option<DropAction>) {
    let Some(d) = e.data_transfer() else {
        return;
    };
    match action {
        // Nothing has told the scene yet (the first event of a drag), or it takes it.
        None => d.set_drop_effect("none"),
        Some(a) => {
            e.prevent_default();
            d.set_drop_effect(match a {
                DropAction::Copy => "copy",
                DropAction::Move => "move",
                DropAction::Link => "link",
            });
        }
    }
}

/// What the files being dragged are called until they are dropped: the browser tells a page how
/// many, and nothing more, until the drop.
pub(crate) fn placeholders(count: usize) -> Vec<PathBuf> {
    (1..=count)
        .map(|i| browser::file_path(0, &format!("file {i}")))
        .collect()
}

/// Listens for drags of files over `canvas` and tells `send`.
///
/// `effect` says what a drop here would be, as the scene last said (`None`: refused), which the
/// drag shows as its pointer and, when refused, is not let drop.
pub(crate) fn watch(
    canvas: &HtmlCanvasElement,
    send: Rc<dyn Fn(Drag)>,
    effect: Rc<dyn Fn() -> Option<DropAction>>,
) -> Vec<Listener> {
    let target: web_sys::EventTarget = canvas.clone().into();
    let over = |kind: &'static str| {
        let (canvas, send, effect) = (canvas.clone(), Rc::clone(&send), Rc::clone(&effect));
        Listener::new(&target, kind, false, move |e: DragEvent| {
            if !carries_files(&e) {
                if let Some(dragged) = typed(&e, false) {
                    show_effect(&e, effect());
                    send(Drag::Kind {
                        dragged,
                        at: point(&canvas, &e),
                    });
                }
                return;
            }
            show_effect(&e, effect());
            let count = e.data_transfer().map_or(1, |d| {
                let items = d.items();
                (0..items.length())
                    .filter_map(|i| items.get(i))
                    .filter(|it| it.kind() == "file")
                    .count()
                    .max(1)
            });
            send(Drag::Over {
                count,
                at: point(&canvas, &e),
            });
        })
    };
    let leave = {
        let send = Rc::clone(&send);
        Listener::new(&target, "dragleave", false, move |_: DragEvent| {
            send(Drag::Left)
        })
    };
    let dropped = {
        let (canvas, send) = (canvas.clone(), Rc::clone(&send));
        Listener::new(&target, "drop", false, move |e: DragEvent| {
            if !carries_files(&e) {
                if let Some(dragged) = typed(&e, true) {
                    e.prevent_default();
                    send(Drag::Typed {
                        dragged,
                        at: point(&canvas, &e),
                    });
                }
                return;
            }
            e.prevent_default();
            let at = point(&canvas, &e);
            let files = list(e.data_transfer().and_then(|d| d.files()));
            let send = Rc::clone(&send);
            spawn_local(async move {
                let paths = take_all(files).await;
                send(if paths.is_empty() {
                    Drag::Left
                } else {
                    Drag::Drop { paths, at }
                });
            });
        })
    };
    vec![over("dragenter"), over("dragover"), leave, dropped]
}
