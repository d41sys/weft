//! Dragging out of the canvas: the browser's drag of a file or a picture the scene says is under
//! the pointer.
//!
//! The canvas is `draggable` while the pointer is over such an element (the scene is asked at each
//! move) and the `dragstart` that follows puts what is dragged in the drag's data: its address as
//! a link (`text/uri-list`) and, for a browser that takes one, as a download (`DownloadURL`),
//! made from the bytes the page holds (`files`). A `dragstart` over an element that goes nowhere is
//! cancelled so that the canvas does not drag its own picture.

use std::rc::Rc;

use js_sys::{Array, Uint8Array};
use web_sys::{Blob, BlobPropertyBag, DragEvent, HtmlCanvasElement, PointerEvent, Url};
use weft_base::Point;

use super::{Listener, files};
use crate::drag::DragItem;
use crate::windows::SharedScene;

fn at(canvas: &HtmlCanvasElement, x: f64, y: f64) -> Point {
    let r = canvas.get_bounding_client_rect();
    Point::new((x - r.left()) as f32, (y - r.top()) as f32)
}

/// The mime type a file of this name is given for the download that is dragged out.
fn mime_of(name: &str) -> &'static str {
    match name
        .rsplit('.')
        .next()
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("pdf") => "application/pdf",
        Some("txt") => "text/plain",
        Some("json") => "application/json",
        _ => "application/octet-stream",
    }
}

/// A blob address for `bytes`, which the browser keeps for the life of the page.
fn blob_url(bytes: &[u8], mime: &str) -> Option<String> {
    let array = Uint8Array::from(bytes);
    let parts = Array::of1(&array);
    let options = BlobPropertyBag::new();
    options.set_type(mime);
    let blob = Blob::new_with_u8_array_sequence_and_options(&parts, &options).ok()?;
    Url::create_object_url_with_blob(&blob).ok()
}

pub(crate) fn watch(canvas: &HtmlCanvasElement, scene: &SharedScene) -> Vec<Listener> {
    let target: web_sys::EventTarget = canvas.clone().into();
    let mut listeners = Vec::new();
    // The canvas can be dragged while the pointer is over something that goes out.
    {
        let (canvas, scene) = (canvas.clone(), Rc::clone(scene));
        listeners.push(Listener::new(
            &target,
            "pointermove",
            false,
            move |e: PointerEvent| {
                let place = at(&canvas, e.client_x(), e.client_y());
                let can = scene.try_borrow().is_ok_and(|s| s.can_drag_out(place));
                let _ = canvas.set_attribute("draggable", if can { "true" } else { "false" });
            },
        ));
    }
    {
        let (canvas, scene) = (canvas.clone(), Rc::clone(scene));
        listeners.push(Listener::new(
            &target,
            "dragstart",
            false,
            move |e: DragEvent| {
                let place = at(&canvas, e.client_x(), e.client_y());
                let out = scene
                    .try_borrow_mut()
                    .ok()
                    .and_then(|mut s| s.drag_out_at(place));
                let (Some(out), Some(data)) = (out, e.data_transfer()) else {
                    e.prevent_default();
                    return;
                };
                let mut downloads = Vec::new();
                let mut addresses = Vec::new();
                for item in &out.items {
                    let (name, bytes) = match item {
                        DragItem::File(path) => {
                            let Ok(bytes) = files::read(path) else {
                                continue;
                            };
                            let name = path.file_name().map_or_else(
                                || "file".into(),
                                |n| n.to_string_lossy().into_owned(),
                            );
                            (name, bytes)
                        }
                        DragItem::Image { png, name } => (name.clone(), png.clone()),
                    };
                    let mime = mime_of(&name);
                    if let Some(url) = blob_url(&bytes, mime) {
                        downloads.push(format!("{mime}:{name}:{url}"));
                        addresses.push(url);
                    }
                }
                if downloads.is_empty() {
                    e.prevent_default();
                    return;
                }
                data.set_effect_allowed("copy");
                // Chrome's way of saying a drag is a file to be saved where it is dropped.
                let _ = data.set_data("DownloadURL", &downloads[0]);
                let _ = data.set_data("text/uri-list", &addresses.join("\r\n"));
                let _ = data.set_data("text/plain", &addresses[0]);
            },
        ));
    }
    listeners
}
