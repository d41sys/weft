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
use web_sys::{DataTransfer, DragEvent, File, HtmlCanvasElement, HtmlInputElement};
use weft_base::Point;

use super::{Listener, document};
use crate::browser;
use crate::drag::{Dragged, DropAction};
use crate::files::OpenOptions;
use crate::scene::Scene;
use crate::windows::SharedScene;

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

/// Reads the file. `None` when it is too big or the browser would not give it.
async fn bytes(file: &File) -> Option<Vec<u8>> {
    if file.size() > FILE_LIMIT as f64 {
        super::warn(&format!(
            "weft: {} is over {} MB and is not taken",
            file.name(),
            FILE_LIMIT >> 20
        ));
        return None;
    }
    let buffer = JsFuture::from(file.array_buffer()).await.ok()?;
    Some(Uint8Array::new(&buffer).to_vec())
}

async fn take(file: File) -> Option<PathBuf> {
    Some(hold(&file.name(), bytes(&file).await?))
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

// ---- Dragging over the canvas ----

/// The browser reveals the kinds of the items, but does not let us read their data until drop.
fn preview(d: &DataTransfer, scene: &mut dyn Scene, at: Point) -> Option<Dragged> {
    let items = d.items();
    let mut files = (0..items.length())
        .filter_map(|i| items.get(i))
        .filter(|it| it.kind() == "file");
    if let Some(first) = files.next() {
        let count = files.count() + 1;
        return Some(file_preview(scene, count, &first.type_(), at));
    }
    let types = d.types();
    let has = |kind: &str| types.iter().any(|t| t.as_string().as_deref() == Some(kind));
    if has("Files") {
        Some(Dragged::Files(placeholders(1)))
    } else if has("text/uri-list") {
        Some(Dragged::Url(String::new()))
    } else if has("text/plain") {
        Some(Dragged::Text(String::new()))
    } else {
        None
    }
}

fn file_preview(scene: &mut dyn Scene, count: usize, mime: &str, at: Point) -> Dragged {
    let paths = Dragged::Files(placeholders(count));
    if browser::is_picture_offer(count, mime) {
        let picture = Dragged::Image(Vec::new());
        if scene.prefers_drop(&picture, &paths, at) {
            return picture;
        }
    }
    paths
}

fn point(canvas: &HtmlCanvasElement, event: &DragEvent) -> Point {
    let r = canvas.get_bounding_client_rect();
    Point::new(
        (event.client_x() - r.left()) as f32,
        (event.client_y() - r.top()) as f32,
    )
}

/// Shows the action at this position, not the action at the previous drag event's position.
fn show_effect(e: &DragEvent, d: &DataTransfer, action: Option<DropAction>) {
    e.prevent_default();
    d.set_drop_effect(match action {
        Some(DropAction::Copy) => "copy",
        Some(DropAction::Move) => "move",
        Some(DropAction::Link) => "link",
        None => "none",
    });
}

/// What the files being dragged are called until they are dropped: the browser tells a page how
/// many, and nothing more, until the drop.
fn placeholders(count: usize) -> Vec<PathBuf> {
    (1..=count)
        .map(|i| browser::file_path(0, &format!("file {i}")))
        .collect()
}

/// Delivers canvas drags to the scene and asks the browser to show the scene's drop action.
pub(crate) fn watch(
    canvas: &HtmlCanvasElement,
    scene: &SharedScene,
    wake: Rc<dyn Fn()>,
) -> Vec<Listener> {
    let target: web_sys::EventTarget = canvas.clone().into();
    let over = |kind: &'static str| {
        let (canvas, scene, wake) = (canvas.clone(), Rc::clone(scene), Rc::clone(&wake));
        Listener::new(&target, kind, false, move |e: DragEvent| {
            let Some(d) = e.data_transfer() else { return };
            let at = point(&canvas, &e);
            let Ok(mut scene) = scene.try_borrow_mut() else {
                return;
            };
            if let Some(payload) = preview(&d, &mut *scene, at) {
                scene.payload_over(&payload, at);
                show_effect(&e, &d, scene.drop_action());
            }
            wake();
        })
    };
    let leave = {
        let (scene, wake) = (Rc::clone(scene), Rc::clone(&wake));
        Listener::new(&target, "dragleave", false, move |_: DragEvent| {
            finish(&scene, &*wake, None, Point::ZERO);
        })
    };
    let dropped = {
        let (canvas, scene, wake) = (canvas.clone(), Rc::clone(scene), Rc::clone(&wake));
        Listener::new(&target, "drop", false, move |e: DragEvent| {
            let Some(d) = e.data_transfer() else { return };
            e.prevent_default();
            let at = point(&canvas, &e);
            let files = list(d.files());
            if !files.is_empty() {
                let picture = scene.try_borrow_mut().is_ok_and(|mut scene| {
                    matches!(
                        file_preview(&mut *scene, files.len(), &files[0].type_(), at),
                        Dragged::Image(_)
                    )
                });
                let (scene, wake) = (Rc::clone(&scene), Rc::clone(&wake));
                spawn_local(async move {
                    let payload = if picture {
                        bytes(&files[0]).await.map(Dragged::Image)
                    } else {
                        let paths = take_all(files).await;
                        (!paths.is_empty()).then_some(Dragged::Files(paths))
                    };
                    finish(&scene, &*wake, payload, at);
                });
            } else {
                let payload = match scene
                    .try_borrow_mut()
                    .ok()
                    .and_then(|mut scene| preview(&d, &mut *scene, at))
                {
                    Some(Dragged::Url(_)) => d.get_data("text/uri-list").ok().and_then(|list| {
                        list.lines()
                            .find(|l| !l.is_empty() && !l.starts_with('#'))
                            .map(|url| Dragged::Url(url.to_string()))
                    }),
                    Some(Dragged::Text(_)) => d.get_data("text/plain").ok().map(Dragged::Text),
                    _ => None,
                };
                finish(&scene, &*wake, payload, at);
            }
        })
    };
    vec![over("dragenter"), over("dragover"), leave, dropped]
}

fn finish(scene: &SharedScene, wake: &dyn Fn(), payload: Option<Dragged>, at: Point) {
    if let Ok(mut scene) = scene.try_borrow_mut() {
        if let Some(payload) = payload {
            scene.payload_dropped(payload, at);
        } else {
            scene.files_left();
        }
    }
    wake();
}
