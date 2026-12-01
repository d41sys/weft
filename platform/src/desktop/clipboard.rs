//! The system clipboard (`arboard`): Windows' and X11's and Wayland's.
//!
//! One copy puts one form on it, with at most a plain-text alternative: files, else a picture,
//! else HTML with its text, else text. A paste reads every form that is there. RTF is neither
//! read nor written.

use std::borrow::Cow;
use std::io::Cursor;
use std::sync::Mutex;

use arboard::{Clipboard, ImageData};

use crate::clipboard::{
    CLIPBOARD_FILES, CLIPBOARD_LIMIT, ClipboardImage, ClipboardItem, ImageFormat,
};

/// The one handle of the process: on X11 what was copied is served by it for as long as it lives.
static HANDLE: Mutex<Option<Clipboard>> = Mutex::new(None);

fn with<T>(f: impl FnOnce(&mut Clipboard) -> Option<T>) -> Option<T> {
    let mut guard = HANDLE.lock().ok()?;
    if guard.is_none() {
        *guard = Some(Clipboard::new().ok()?);
    }
    f(guard.as_mut()?)
}

pub(crate) fn read_text() -> Option<String> {
    with(|c| c.get_text().ok()).filter(|t| t.len() <= CLIPBOARD_LIMIT)
}

pub(crate) fn read(picture: bool) -> ClipboardItem {
    let mut item = ClipboardItem::default();
    with(|c| {
        match c.get().text() {
            Ok(t) if t.len() > CLIPBOARD_LIMIT => item.oversized = true,
            Ok(t) => item.text = Some(t),
            Err(_) => {}
        }
        match c.get().html() {
            Ok(h) if h.len() > CLIPBOARD_LIMIT => item.oversized = true,
            Ok(h) => item.html = Some(h),
            Err(_) => {}
        }
        if let Ok(files) = c.get().file_list() {
            item.files = files.into_iter().take(CLIPBOARD_FILES).collect();
        }
        if picture {
            match c.get().image() {
                Ok(img) if img.bytes.len() > CLIPBOARD_LIMIT => item.oversized = true,
                Ok(img) => {
                    item.image = encode_png(&img).map(|data| ClipboardImage {
                        format: ImageFormat::Png,
                        data,
                    });
                }
                Err(_) => {}
            }
        }
        Some(())
    });
    item
}

pub(crate) fn write(item: &ClipboardItem) {
    with(|c| {
        if !item.files.is_empty() && c.set().file_list(&item.files).is_ok() {
            return Some(());
        }
        if let Some(img) = item.image.as_ref().and_then(decode_png)
            && c.set().image(img).is_ok()
        {
            return Some(());
        }
        let text = item.text.as_deref().filter(|t| !t.is_empty());
        if let Some(html) = item.html.as_deref().filter(|h| !h.is_empty())
            && c.set().html(html, text).is_ok()
        {
            return Some(());
        }
        match text {
            Some(t) => c.set_text(t).ok(),
            None => c.clear().ok(),
        }
    });
}

/// The picture as the bytes of a PNG file.
fn encode_png(img: &ImageData<'_>) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(
        &mut out,
        u32::try_from(img.width).ok()?,
        u32::try_from(img.height).ok()?,
    );
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header().ok()?;
    writer.write_image_data(&img.bytes).ok()?;
    writer.finish().ok()?;
    Some(out)
}

/// The pixels of a PNG picture. `None` for a TIFF, which is not written.
fn decode_png(image: &ClipboardImage) -> Option<ImageData<'static>> {
    if image.format != ImageFormat::Png {
        return None;
    }
    let mut decoder = png::Decoder::new(Cursor::new(&image.data));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let mut data = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut data).ok()?;
    data.truncate(info.buffer_size());
    let rgba: Vec<u8> = match info.color_type {
        png::ColorType::Rgba => data,
        png::ColorType::Rgb => data
            .chunks_exact(3)
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        png::ColorType::Grayscale => data.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::GrayscaleAlpha => data
            .chunks_exact(2)
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
        png::ColorType::Indexed => return None,
    };
    Some(ImageData {
        width: info.width as usize,
        height: info.height as usize,
        bytes: Cow::Owned(rgba),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_survives_the_trip_through_png() {
        let bytes: Vec<u8> = vec![255, 0, 0, 255, 0, 255, 0, 128, 0, 0, 255, 0, 9, 9, 9, 255];
        let img = ImageData {
            width: 2,
            height: 2,
            bytes: Cow::Owned(bytes.clone()),
        };
        let png = encode_png(&img).expect("encodes");
        let back = decode_png(&ClipboardImage {
            format: ImageFormat::Png,
            data: png,
        })
        .expect("decodes");
        assert_eq!((back.width, back.height), (2, 2));
        assert_eq!(back.bytes.as_ref(), bytes.as_slice());
    }

    #[test]
    fn a_tiff_is_not_decoded() {
        let tiff = ClipboardImage {
            format: ImageFormat::Tiff,
            data: vec![1, 2, 3],
        };
        assert!(decode_png(&tiff).is_none());
    }
}
