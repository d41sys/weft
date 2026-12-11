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
/// a private folder of this program's temporary files and named by its `name` (a name another
/// picture has already is made unique). The first error ends it.
#[cfg(not(target_family = "wasm"))]
pub fn materialize(items: &[DragItem]) -> std::io::Result<Vec<PathBuf>> {
    let mut out = Vec::with_capacity(items.len());
    let mut dir: Option<PathBuf> = None;
    for item in items {
        match item {
            DragItem::File(p) => out.push(p.clone()),
            DragItem::Image { png, name } => {
                let d = match &dir {
                    Some(d) => d,
                    None => dir.insert(fs_ops::drag_dir()?),
                };
                let stem = fs_ops::sanitize_stem(name);
                let at = fs_ops::write_unique_file(d, &stem, png)?;
                out.push(at);
            }
        }
    }
    Ok(out)
}

#[cfg(not(target_family = "wasm"))]
mod fs_ops {
    use std::collections::hash_map::RandomState;
    use std::fs::{DirBuilder, OpenOptions};
    use std::hash::BuildHasher;
    use std::io::{self, ErrorKind, Write};
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static DRAG_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);
    static NONCE: AtomicU64 = AtomicU64::new(0);

    pub(super) fn drag_dir() -> io::Result<PathBuf> {
        let mut slot = DRAG_DIR.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(dir) = slot.as_ref() {
            return Ok(dir.clone());
        }
        let created = create_private_dir_in(&std::env::temp_dir())?;
        *slot = Some(created.clone());
        Ok(created)
    }

    /// Creates a new uniquely named private directory directly inside `base`, retrying on
    /// collisions and never reusing an existing path.
    pub(super) fn create_private_dir_in(base: &Path) -> io::Result<PathBuf> {
        const MAX_ATTEMPTS: usize = 64;
        let builder = {
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                let mut b = DirBuilder::new();
                b.mode(0o700);
                b
            }
            #[cfg(not(unix))]
            {
                DirBuilder::new()
            }
        };
        let pid = std::process::id();
        for _ in 0..MAX_ATTEMPTS {
            let seq = NONCE.fetch_add(1, Ordering::Relaxed);
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos());
            let hi = RandomState::new().hash_one((pid, nanos, seq, 1u8));
            let lo = RandomState::new().hash_one((pid, nanos, seq, 2u8));
            let candidate = base.join(format!("weft-drag-{pid}-{hi:016x}{lo:016x}"));
            match builder.create(&candidate) {
                Ok(()) => return Ok(candidate),
                Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        Err(io::Error::new(
            ErrorKind::AlreadyExists,
            "could not allocate a unique temporary drag directory",
        ))
    }

    fn is_windows_reserved(stem: &str) -> bool {
        const RESERVED: &[&str] = &[
            "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7",
            "COM8", "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
        ];
        let base = stem.split('.').next().unwrap_or(stem);
        RESERVED.iter().any(|r| base.eq_ignore_ascii_case(r))
    }

    /// Returns a safe file stem (without `.png`) suitable for macOS, Linux and Windows.
    pub(super) fn sanitize_stem(name: &str) -> String {
        let replaced: String = name
            .chars()
            .map(|c| {
                if matches!(c, '/' | '\\' | ':' | '<' | '>' | '"' | '|' | '?' | '*')
                    || c.is_ascii_control()
                {
                    '_'
                } else {
                    c
                }
            })
            .collect();
        let trimmed = replaced.trim_end_matches(['.', ' ']);
        let without_ext = if trimmed.len() >= 4
            && trimmed.as_bytes()[trimmed.len() - 4..].eq_ignore_ascii_case(b".png")
        {
            &trimmed[..trimmed.len() - 4]
        } else {
            trimmed
        };
        let stem = without_ext.trim_matches(['.', ' ']);
        if stem.is_empty() || stem == "." || stem == ".." || is_windows_reserved(stem) {
            "picture".to_string()
        } else {
            stem.to_string()
        }
    }

    /// Atomically creates a new `.png` file inside `dir` using `create_new(true)` (`O_EXCL` on
    /// Unix), avoiding symlink following and TOCTOU races.
    pub(super) fn write_unique_file(dir: &Path, stem: &str, png: &[u8]) -> io::Result<PathBuf> {
        let mut opts = OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut n = 0u64;
        loop {
            let file_name = if n == 0 {
                format!("{stem}.png")
            } else {
                format!("{stem} {n}.png")
            };
            let at = dir.join(file_name);
            match opts.open(&at) {
                Ok(mut file) => {
                    if let Err(e) = file.write_all(png) {
                        let _ = std::fs::remove_file(&at);
                        return Err(e);
                    }
                    return Ok(at);
                }
                Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                    n = n.checked_add(1).ok_or(e)?;
                }
                Err(e) => return Err(e),
            }
        }
    }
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

    #[test]
    fn sanitize_stem_rejects_traversal_windows_chars_and_controls() {
        assert_eq!(fs_ops::sanitize_stem(""), "picture");
        assert_eq!(fs_ops::sanitize_stem("   "), "picture");
        assert_eq!(fs_ops::sanitize_stem("."), "picture");
        assert_eq!(fs_ops::sanitize_stem(".."), "picture");
        assert_eq!(fs_ops::sanitize_stem("..."), "picture");
        assert_eq!(fs_ops::sanitize_stem(" . . "), "picture");
        assert_eq!(fs_ops::sanitize_stem(".png"), "picture");
        assert_eq!(fs_ops::sanitize_stem("..png"), "picture");
        assert_eq!(fs_ops::sanitize_stem("CON.png"), "picture");
        assert_eq!(fs_ops::sanitize_stem("nul"), "picture");
        assert_eq!(fs_ops::sanitize_stem("a/b.png"), "a_b");
        assert_eq!(fs_ops::sanitize_stem("photo.PNG"), "photo");
        assert_eq!(fs_ops::sanitize_stem("  ..hello.png..  "), "hello");
        assert_eq!(
            fs_ops::sanitize_stem("a\\b:c<d>e\"f|g?h*i.png"),
            "a_b_c_d_e_f_g_h_i"
        );
        assert_eq!(
            fs_ops::sanitize_stem("bad\x00\x01\x1f\x7fname.png"),
            "bad____name"
        );
        // Multi-byte UTF-8 boundary check.
        assert_eq!(fs_ops::sanitize_stem("🦀"), "🦀");
        assert_eq!(fs_ops::sanitize_stem("🦀.png"), "🦀");
    }

    #[test]
    fn private_dir_is_unique_and_atomic_write_handles_collisions() {
        let dir1 = fs_ops::create_private_dir_in(&std::env::temp_dir()).unwrap();
        let dir2 = fs_ops::create_private_dir_in(&std::env::temp_dir()).unwrap();
        assert_ne!(dir1, dir2);

        let first = fs_ops::write_unique_file(&dir1, "shot", b"one").unwrap();
        let second = fs_ops::write_unique_file(&dir1, "shot", b"two").unwrap();
        assert_eq!(first.file_name().unwrap(), "shot.png");
        assert_eq!(second.file_name().unwrap(), "shot 1.png");
        assert_eq!(std::fs::read(&first).unwrap(), b"one");
        assert_eq!(std::fs::read(&second).unwrap(), b"two");

        std::fs::remove_dir_all(&dir1).unwrap();
        std::fs::remove_dir_all(&dir2).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn unix_private_dir_and_file_permissions_and_dangling_symlink_refusal() {
        use std::os::unix::fs::{PermissionsExt, symlink};

        let dir = fs_ops::create_private_dir_in(&std::env::temp_dir()).unwrap();
        let dir_mode = std::fs::metadata(&dir).unwrap().permissions().mode();
        assert_eq!(
            dir_mode & 0o077,
            0,
            "drag dir must not be group/other accessible"
        );

        // Place a dangling symlink at the first candidate filename.
        let victim = dir.join("victim-must-not-be-created");
        let link = dir.join("shot.png");
        symlink(&victim, &link).unwrap();

        let written = fs_ops::write_unique_file(&dir, "shot", b"safe").unwrap();
        assert_eq!(written.file_name().unwrap(), "shot 1.png");
        assert!(
            !victim.exists(),
            "create_new must never follow a dangling symlink"
        );
        assert_eq!(std::fs::read(&written).unwrap(), b"safe");

        let file_mode = std::fs::metadata(&written).unwrap().permissions().mode();
        assert_eq!(
            file_mode & 0o177,
            0,
            "drag file must not be executable or group/other accessible"
        );

        std::fs::remove_dir_all(&dir).unwrap();
    }
}
