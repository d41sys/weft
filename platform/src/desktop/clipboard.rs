//! The system clipboard (`arboard`): Windows' and X11's and Wayland's.
//!
//! One copy puts one form on it, with at most a plain-text alternative: files, else a picture,
//! else HTML with its text, else text. A paste reads every form that is there. RTF is neither
//! read nor written.

use std::borrow::Cow;
use std::io::Cursor;
use std::sync::{Mutex, MutexGuard, PoisonError};

use arboard::{Clipboard, ImageData};

use crate::clipboard::{
    CLIPBOARD_FILES, CLIPBOARD_LIMIT, ClipboardImage, ClipboardItem, ImageFormat,
};

/// The one handle of the process: on X11 what was copied is served by it for as long as it lives.
static HANDLE: Mutex<Option<Clipboard>> = Mutex::new(None);

/// Acquires `mutex`, recovering the inner value if a previous holder panicked.
fn lock_recover<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn with<T>(f: impl FnOnce(&mut Clipboard) -> Option<T>) -> Option<T> {
    let mut guard = lock_recover(&HANDLE);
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
    if item.is_oversized() {
        return;
    }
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
    if img.width == 0 || img.height == 0 {
        return None;
    }
    let width = u32::try_from(img.width).ok()?;
    let height = u32::try_from(img.height).ok()?;
    let expected = usize::try_from(width)
        .ok()?
        .checked_mul(usize::try_from(height).ok()?)?
        .checked_mul(4)?;
    if expected != img.bytes.len() || expected > CLIPBOARD_LIMIT {
        return None;
    }
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, width, height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header().ok()?;
    writer.write_image_data(&img.bytes).ok()?;
    writer.finish().ok()?;
    Some(out)
}

/// The pixels of a PNG picture. `None` for a TIFF, which is not written.
fn decode_png(image: &ClipboardImage) -> Option<ImageData<'static>> {
    if image.format != ImageFormat::Png || image.data.len() > CLIPBOARD_LIMIT {
        return None;
    }
    let mut decoder = png::Decoder::new(Cursor::new(&image.data));
    decoder.set_limits(png::Limits {
        bytes: CLIPBOARD_LIMIT,
    });
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let header = reader.info();
    if header.width == 0 || header.height == 0 {
        return None;
    }
    let header_rgba = usize::try_from(header.width)
        .ok()?
        .checked_mul(usize::try_from(header.height).ok()?)?
        .checked_mul(4)?;
    if header_rgba > CLIPBOARD_LIMIT {
        return None;
    }
    let out_size = reader.output_buffer_size()?;
    if out_size > CLIPBOARD_LIMIT {
        return None;
    }
    let mut data = vec![0; out_size];
    let info = reader.next_frame(&mut data).ok()?;
    let frame_w = usize::try_from(info.width).ok()?;
    let frame_h = usize::try_from(info.height).ok()?;
    let expected_rgba = frame_w.checked_mul(frame_h)?.checked_mul(4)?;
    if frame_w == 0 || frame_h == 0 || expected_rgba > CLIPBOARD_LIMIT {
        return None;
    }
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
    if rgba.len() != expected_rgba {
        return None;
    }
    Some(ImageData {
        width: frame_w,
        height: frame_h,
        bytes: Cow::Owned(rgba),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn crc32(bytes: &[u8]) -> u32 {
        let mut crc = 0xFFFF_FFFFu32;
        for &b in bytes {
            crc ^= u32::from(b);
            for _ in 0..8 {
                let mask = (crc & 1).wrapping_neg();
                crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
            }
        }
        !crc
    }

    fn png_chunk(kind: [u8; 4], data: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(12 + data.len());
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        out.extend_from_slice(&kind);
        out.extend_from_slice(data);
        let crc = crc32(&out[4..]);
        out.extend_from_slice(&crc.to_be_bytes());
        out
    }

    fn make_ihdr_png(width: u32, height: u32, color_type: u8) -> Vec<u8> {
        let mut png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        let mut ihdr = Vec::with_capacity(13);
        ihdr.extend_from_slice(&width.to_be_bytes());
        ihdr.extend_from_slice(&height.to_be_bytes());
        ihdr.push(8); // bit depth
        ihdr.push(color_type);
        ihdr.push(0); // compression
        ihdr.push(0); // filter
        ihdr.push(0); // interlace
        png.extend_from_slice(&png_chunk(*b"IHDR", &ihdr));
        png.extend_from_slice(&png_chunk(*b"IEND", &[]));
        png
    }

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

    #[test]
    fn png_bomb_ihdr_returns_none_without_oom() {
        // Tiny PNG claiming 65535 x 65535 RGBA (~17 GiB decoded) must be rejected immediately.
        let bomb = ClipboardImage {
            format: ImageFormat::Png,
            data: make_ihdr_png(65535, 65535, 6),
        };
        assert!(decode_png(&bomb).is_none());

        // 4000 x 4000 grayscale has a 16 MB raw buffer (<= CLIPBOARD_LIMIT) but 64 MB RGBA.
        let gray_bomb = ClipboardImage {
            format: ImageFormat::Png,
            data: make_ihdr_png(4000, 4000, 0),
        };
        assert!(decode_png(&gray_bomb).is_none());

        // Zero dimensions are rejected cleanly.
        let zero = ClipboardImage {
            format: ImageFormat::Png,
            data: make_ihdr_png(0, 10, 6),
        };
        assert!(decode_png(&zero).is_none());
    }

    #[test]
    fn encode_png_validates_dimensions_and_length() {
        let empty_w = ImageData {
            width: 0,
            height: 2,
            bytes: Cow::Borrowed(&[]),
        };
        assert!(encode_png(&empty_w).is_none());

        let empty_h = ImageData {
            width: 2,
            height: 0,
            bytes: Cow::Borrowed(&[]),
        };
        assert!(encode_png(&empty_h).is_none());

        let mismatch = ImageData {
            width: 2,
            height: 2,
            bytes: Cow::Borrowed(&[0; 12]),
        };
        assert!(encode_png(&mismatch).is_none());

        let overflow = ImageData {
            width: usize::MAX,
            height: 2,
            bytes: Cow::Borrowed(&[]),
        };
        assert!(encode_png(&overflow).is_none());
    }

    #[test]
    fn lock_recover_survives_poisoned_mutex() {
        let mutex = std::sync::Arc::new(Mutex::new(42u32));
        let poisoned = std::sync::Arc::clone(&mutex);
        let _ = std::thread::spawn(move || {
            let mut guard = poisoned.lock().expect("unpoisoned");
            *guard = 99;
            panic!("simulate panic while holding clipboard lock");
        })
        .join();
        assert!(mutex.is_poisoned());
        assert_eq!(*lock_recover(&mutex), 99);
    }

    #[test]
    fn write_skips_oversized_items() {
        let mut item = ClipboardItem::text("small");
        item.oversized = true;
        assert!(item.is_oversized());
        // Must early-return without panicking or accessing the clipboard.
        write(&item);
    }
}
