//! What is dragged between the window and other programs: what comes in over the window
//! (`Dragged`), what goes out of it (`DragOut`), and what a window does with a drop (`DropAction`).

use std::path::PathBuf;

use weft_base::Point;

/// What another program drags over the window. Some hosts only give file paths.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dragged {
    /// Files, by their paths.
    Files(Vec<PathBuf>),
    /// Plain text.
    Text(String),
    /// An address.
    Url(String),
    /// A picture, in the bytes of its file.
    Image(Vec<u8>),
}

/// What a window does with what it is given: the way the system labels a drop, and what its
/// pointer shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DropAction {
    /// What is dropped is copied. The default.
    #[default]
    Copy,
    /// It is moved: the program it came from gives it up.
    Move,
    /// A link to it is made.
    Link,
}

/// One thing the person is taking out of the window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DragItem {
    /// A file that is on disk.
    File(PathBuf),
    /// A picture, as the bytes of a PNG, to land in another program as a file named `name`.
    Image {
        /// Encoded PNG bytes of the image.
        png: Vec<u8>,
        /// Suggested file name for the dropped image.
        name: String,
    },
}

/// A drag out of the window, begun at `at` (logical px from the window's top left).
#[derive(Clone, Debug, PartialEq)]
pub struct DragOut {
    /// Items carried by the outgoing drag.
    pub items: Vec<DragItem>,
    /// Starting position in logical px from the window's top left.
    pub at: Point,
}

/// The files `items` come to when they are put on disk: a file is itself, a picture is written to
/// a folder of this program's temporary files and named by its `name` (a name another picture has
/// already is made unique). The first error ends it.
#[cfg(not(target_family = "wasm"))]
pub fn materialize(items: &[DragItem]) -> std::io::Result<Vec<PathBuf>> {
    let mut out = Vec::with_capacity(items.len());
    let mut dir: Option<PathBuf> = None;
    for item in items {
        match item {
            DragItem::File(p) => out.push(p.clone()),
            DragItem::Image { png, name } => {
                let d = match &dir {
                    Some(d) => d.clone(),
                    None => {
                        let made =
                            std::env::temp_dir().join(format!("weft-drag-{}", std::process::id()));
                        std::fs::create_dir_all(&made)?;
                        dir = Some(made.clone());
                        made
                    }
                };
                let safe: String = name
                    .chars()
                    .map(|c| {
                        if matches!(c, '/' | '\\' | ':' | '\0') {
                            '_'
                        } else {
                            c
                        }
                    })
                    .collect();
                let safe = if safe.is_empty() {
                    "picture.png".to_string()
                } else {
                    safe
                };
                let mut at = d.join(&safe);
                let mut n = 1;
                while at.exists() {
                    let stem = std::path::Path::new(&safe)
                        .file_stem()
                        .map_or_else(|| "picture".into(), |s| s.to_string_lossy().into_owned());
                    at = d.join(format!("{stem} {n}.png"));
                    n += 1;
                }
                std::fs::write(&at, png)?;
                out.push(at);
            }
        }
    }
    Ok(out)
}

/// Converts the common straight RGB and BGRA Windows bitmap formats into a picture.
#[cfg(any(windows, all(test, not(target_family = "wasm"))))]
pub(crate) fn bitmap_png(dib: &[u8]) -> Option<Vec<u8>> {
    let word = |at| Some(u16::from_le_bytes(dib.get(at..at + 2)?.try_into().ok()?));
    let dword = |at| Some(u32::from_le_bytes(dib.get(at..at + 4)?.try_into().ok()?));
    let header = dword(0)? as usize;
    let width = dword(4)? as i32;
    let height = dword(8)? as i32;
    let planes = word(12)?;
    let bpp = usize::from(word(14)?);
    if !matches!(header, 40 | 108 | 124)
        || width <= 0
        || height == 0
        || planes != 1
        || dword(32)? != 0
        || !matches!(bpp, 24 | 32)
    {
        return None;
    }
    let (w, h) = (width as usize, height.unsigned_abs() as usize);
    if w > 8192 || h > 8192 || w * h > 16_000_000 {
        return None;
    }
    let (offset, alpha) = match dword(16)? {
        0 => (header, false),
        3 if bpp == 32
            && dword(40)? == 0x00ff_0000
            && dword(44)? == 0x0000_ff00
            && dword(48)? == 0x0000_00ff =>
        {
            (header.max(52), header >= 108 && dword(52)? == 0xff00_0000)
        }
        _ => return None,
    };
    let stride = (w * (bpp / 8)).next_multiple_of(4);
    let pixels = dib.get(offset..offset + h * stride)?;
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        let row = if height > 0 { h - y - 1 } else { y };
        let row = &pixels[row * stride..][..w * (bpp / 8)];
        for px in row.chunks_exact(bpp / 8) {
            rgba.extend_from_slice(&[px[2], px[1], px[0], if alpha { px[3] } else { 255 }]);
        }
    }
    Some(weft_gfx::encode_png(&weft_gfx::RgbaImage {
        width: w as u32,
        height: h as u32,
        data: rgba,
        space: weft_gfx::OutputSpace::Srgb,
    }))
}

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use super::*;

    #[test]
    fn a_windows_bitmap_becomes_an_upright_picture_without_row_padding() {
        let mut dib = [0; 48];
        dib[0..4].copy_from_slice(&40u32.to_le_bytes());
        dib[4..8].copy_from_slice(&1u32.to_le_bytes());
        dib[8..12].copy_from_slice(&2u32.to_le_bytes());
        dib[12..14].copy_from_slice(&1u16.to_le_bytes());
        dib[14..16].copy_from_slice(&24u16.to_le_bytes());
        dib[40..48].copy_from_slice(&[255, 0, 0, 99, 0, 0, 255, 99]);
        assert_eq!(
            bitmap_png(&dib),
            Some(weft_gfx::encode_png(&weft_gfx::RgbaImage {
                width: 1,
                height: 2,
                data: vec![255, 0, 0, 255, 0, 0, 255, 255],
                space: weft_gfx::OutputSpace::Srgb,
            }))
        );
        assert_eq!(bitmap_png(&dib[..47]), None);
    }

    #[test]
    fn a_picture_is_written_where_another_program_can_read_it_and_two_of_a_name_are_both_kept() {
        let items = [
            DragItem::File(PathBuf::from("/tmp/real.txt")),
            DragItem::Image {
                png: vec![1, 2, 3],
                name: "a/b.png".into(),
            },
            DragItem::Image {
                png: vec![4, 5],
                name: "a/b.png".into(),
            },
        ];
        let paths = materialize(&items).unwrap();
        assert_eq!(paths[0], PathBuf::from("/tmp/real.txt"));
        assert_eq!(std::fs::read(&paths[1]).unwrap(), [1, 2, 3]);
        assert_eq!(std::fs::read(&paths[2]).unwrap(), [4, 5]);
        assert_ne!(paths[1], paths[2]);
        assert!(
            paths[1]
                .file_name()
                .unwrap()
                .to_string_lossy()
                .ends_with("a_b.png")
        );
        for p in &paths[1..] {
            std::fs::remove_file(p).unwrap();
        }
    }
}
