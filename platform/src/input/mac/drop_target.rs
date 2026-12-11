//! The AppKit drag destination on the same content view that answers text input.

use std::path::PathBuf;

use objc2::declare::ClassBuilder;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool, Sel};
use objc2::{msg_send, sel};
use objc2_app_kit::{
    NSPasteboard, NSPasteboardTypeFileURL, NSPasteboardTypePNG, NSPasteboardTypeString,
    NSPasteboardTypeTIFF, NSPasteboardTypeURL, NSView,
};
use objc2_foundation::{NSArray, NSPoint, NSString};
use weft_base::Point;

use super::{changed, client_of, with_scene};
use crate::clipboard::{CLIPBOARD_LIMIT, path_of_file_url};
use crate::drag::{Dragged, DropAction};

pub(super) fn add_methods(builder: &mut ClassBuilder) {
    // SAFETY: the methods match the signatures of AppKit's NSDraggingDestination protocol.
    unsafe {
        builder.add_method(
            sel!(draggingEntered:),
            entered as extern "C" fn(*mut AnyObject, Sel, *const AnyObject) -> usize,
        );
        builder.add_method(
            sel!(draggingUpdated:),
            updated as extern "C" fn(*mut AnyObject, Sel, *const AnyObject) -> usize,
        );
        builder.add_method(
            sel!(draggingExited:),
            ended as extern "C" fn(*mut AnyObject, Sel, *const AnyObject),
        );
        builder.add_method(
            sel!(draggingEnded:),
            ended as extern "C" fn(*mut AnyObject, Sel, *const AnyObject),
        );
        builder.add_method(
            sel!(prepareForDragOperation:),
            prepare as extern "C" fn(*mut AnyObject, Sel, *const AnyObject) -> Bool,
        );
        builder.add_method(
            sel!(performDragOperation:),
            dropped as extern "C" fn(*mut AnyObject, Sel, *const AnyObject) -> Bool,
        );
    }
}

/// Registers the content view, which gets the drag instead of winit's file-only window delegate.
pub(super) fn register(view: &AnyObject) {
    if let Some(view) = view.downcast_ref::<NSView>() {
        view.registerForDraggedTypes(&types());
    }
}

#[allow(deprecated)]
fn legacy_file_type() -> &'static NSString {
    // SAFETY: the immutable type name is still used by older drag sources.
    unsafe { objc2_app_kit::NSFilenamesPboardType }
}

fn types() -> Retained<NSArray<NSString>> {
    // SAFETY: these are immutable AppKit pasteboard type names.
    unsafe {
        NSArray::from_slice(&[
            NSPasteboardTypeFileURL,
            legacy_file_type(),
            NSPasteboardTypePNG,
            NSPasteboardTypeTIFF,
            NSPasteboardTypeURL,
            NSPasteboardTypeString,
        ])
    }
}

fn preview(pb: &NSPasteboard) -> Option<Dragged> {
    let kind = pb.availableTypeFromArray(&types())?;
    // SAFETY: the types are immutable AppKit statics; returned property list objects are
    // checked before use.
    unsafe {
        if *kind == *NSPasteboardTypeFileURL {
            let paths: Vec<_> = pb
                .pasteboardItems()?
                .iter()
                .filter_map(|item| item.stringForType(NSPasteboardTypeFileURL))
                .filter_map(|url| path_of_file_url(&url.to_string()))
                .collect();
            return (!paths.is_empty()).then_some(Dragged::Files(paths));
        }
        if *kind == *legacy_file_type() {
            let list = pb.propertyListForType(legacy_file_type())?;
            let paths: Vec<_> = list
                .downcast_ref::<NSArray<AnyObject>>()?
                .iter()
                .filter_map(|item| item.downcast_ref::<NSString>().map(ToString::to_string))
                .map(PathBuf::from)
                .collect();
            return (!paths.is_empty()).then_some(Dragged::Files(paths));
        }
        if *kind == *NSPasteboardTypePNG || *kind == *NSPasteboardTypeTIFF {
            // Some sources render the picture on demand. Don't make them do so until release.
            return Some(Dragged::Image(Vec::new()));
        }
        let text = pb.stringForType(&kind)?;
        if text.len() > CLIPBOARD_LIMIT {
            return None;
        }
        if *kind == *NSPasteboardTypeURL {
            Some(Dragged::Url(text.to_string()))
        } else {
            Some(Dragged::Text(text.to_string()))
        }
    }
}

fn picture(pb: &NSPasteboard) -> Option<Vec<u8>> {
    // SAFETY: the types are immutable AppKit statics. The immutable data stays alive while read.
    let tiff = unsafe {
        if let Some(data) = pb.dataForType(NSPasteboardTypePNG)
            && data.len() <= CLIPBOARD_LIMIT
        {
            return Some(data.to_vec());
        }
        pb.dataForType(NSPasteboardTypeTIFF)?
    };
    // Pictures don't decode TIFF. ImageIO reads it with the same bounds as other native images.
    // SAFETY: this immutable NSData is retained while ImageIO copies its bytes.
    let bytes = unsafe { tiff.as_bytes_unchecked() };
    let decoded = crate::heic::decode(bytes, 8192, 8192, 16_000_000).ok()?;
    let (width, height) = decoded.bitmap_size;
    let mut data = decoded.rgba;
    for px in data.chunks_exact_mut(4) {
        let alpha = u16::from(px[3]);
        if alpha != 0 && alpha != 255 {
            for channel in &mut px[..3] {
                *channel = ((u16::from(*channel) * 255 + alpha / 2) / alpha).min(255) as u8;
            }
        }
    }
    Some(weft_gfx::encode_png(&weft_gfx::RgbaImage {
        width,
        height,
        data,
        space: weft_gfx::OutputSpace::Srgb,
    }))
}

fn pasteboard(sender: &AnyObject) -> Retained<NSPasteboard> {
    // SAFETY: the sender of the destination methods conforms to NSDraggingInfo.
    unsafe { msg_send![sender, draggingPasteboard] }
}

fn at(view: *const AnyObject, sender: &AnyObject) -> Point {
    // SAFETY: AppKit gives a live content view and NSDraggingInfo. The view is flipped by winit.
    let point: NSPoint = unsafe {
        let in_window: NSPoint = msg_send![sender, draggingLocation];
        msg_send![&*view, convertPoint: in_window, fromView: None::<&AnyObject>]
    };
    Point::new(point.x as f32, point.y as f32)
}

extern "C" fn entered(view: *mut AnyObject, cmd: Sel, sender: *const AnyObject) -> usize {
    let Some(client) = client_of(view) else {
        return 0;
    };
    // SAFETY: AppKit hands the destination a live NSDraggingInfo.
    client
        .incoming
        .replace(preview(&pasteboard(unsafe { &*sender })));
    updated(view, cmd, sender)
}

extern "C" fn updated(view: *mut AnyObject, _: Sel, sender: *const AnyObject) -> usize {
    // SAFETY: AppKit hands the destination a live NSDraggingInfo.
    let sender = unsafe { &*sender };
    let Some(client) = client_of(view) else {
        return 0;
    };
    let incoming = client.incoming.borrow();
    let Some(payload) = incoming.as_ref() else {
        return 0;
    };
    // AppKit repeats this while the pointer rests: a frame is wanted only when the scene changed.
    let Some((action, dirty)) = with_scene(view, |scene| {
        scene.payload_over(payload, at(view, sender));
        (scene.drop_action(), scene.is_dirty())
    }) else {
        return 0;
    };
    if dirty {
        changed(view);
    }
    operation(sender, action)
}

fn operation(sender: &AnyObject, action: Option<DropAction>) -> usize {
    // SAFETY: the `NSDraggingInfo` sender reports the operations allowed by the source.
    let allowed: usize = unsafe { msg_send![sender, draggingSourceOperationMask] };
    allowed
        & match action {
            Some(DropAction::Copy) => 1,
            Some(DropAction::Link) => 2,
            Some(DropAction::Move) => 16,
            None => 0,
        }
}

extern "C" fn prepare(view: *mut AnyObject, cmd: Sel, sender: *const AnyObject) -> Bool {
    Bool::new(updated(view, cmd, sender) != 0)
}

extern "C" fn ended(view: *mut AnyObject, _: Sel, _: *const AnyObject) {
    if let Some(client) = client_of(view)
        && client.incoming.take().is_some()
    {
        with_scene(view, |scene| scene.files_left());
        changed(view);
    }
}

extern "C" fn dropped(view: *mut AnyObject, _: Sel, sender: *const AnyObject) -> Bool {
    // SAFETY: AppKit hands the destination a live NSDraggingInfo.
    let sender = unsafe { &*sender };
    let Some(client) = client_of(view) else {
        return Bool::NO;
    };
    let Some(payload) = client.incoming.take() else {
        return Bool::NO;
    };
    let payload = match payload {
        Dragged::Image(_) => picture(&pasteboard(sender)).map(Dragged::Image),
        other => Some(other),
    };
    let taken = with_scene(view, |scene| {
        if let Some(payload) = payload {
            let at = at(view, sender);
            scene.payload_over(&payload, at);
            if operation(sender, scene.drop_action()) != 0 {
                return scene.payload_dropped(payload, at);
            }
        }
        scene.files_left();
        false
    });
    changed(view);
    Bool::new(taken.unwrap_or(false))
}
