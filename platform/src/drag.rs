//! What is dragged between the window and other programs: what comes in over the window
//! (`Dragged`), what goes out of it (`DragOut`), and what a window does with a drop (`DropAction`).

use std::path::PathBuf;

use weft_base::Point;

/// What another program drags over the window. The window library names files only, so on a
/// desktop it is always `Files`; a page is given text, addresses and pictures too.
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

#[cfg(all(test, not(target_family = "wasm")))]
mod tests {
    use super::*;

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
