//! What a file is, by its name, and the icon it is drawn with.

use std::sync::LazyLock;

use weft::{Builtin, Icon};

/// The kinds of file the icons tell apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FileKind {
    /// Directory or folder.
    Folder,
    /// Raster or vector image file.
    Image,
    /// Audio file.
    Audio,
    /// Video file.
    Video,
    /// Compressed archive file.
    Archive,
    /// Source code, and markup and styles.
    Code,
    /// Text people read: notes, documents, PDFs.
    Document,
    /// Tables and records: JSON, CSV, spreadsheets, databases.
    Data,
    /// Settings: TOML, YAML, ini files, lock files, dotfiles of tools.
    Config,
    /// Any other or unrecognised file type.
    Other,
}

const IMAGE: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "webp", "svg", "bmp", "ico", "heic", "tif", "tiff", "avif",
];
const AUDIO: &[&str] = &["mp3", "wav", "flac", "ogg", "m4a", "aac", "opus", "aiff"];
const VIDEO: &[&str] = &["mp4", "mov", "mkv", "webm", "avi", "m4v"];
const ARCHIVE: &[&str] = &[
    "zip", "tar", "gz", "tgz", "bz2", "xz", "7z", "rar", "zst", "jar",
];
const CODE: &[&str] = &[
    "rs", "py", "js", "mjs", "ts", "tsx", "jsx", "c", "h", "cpp", "hpp", "cc", "go", "java", "kt",
    "swift", "rb", "php", "lua", "sh", "bash", "zsh", "sql", "html", "htm", "css", "scss", "vue",
    "svelte", "cs", "zig", "dart", "scala", "ex", "exs", "hs", "ml", "nix", "wgsl", "glsl", "m",
    "mm",
];
const DOCUMENT: &[&str] = &[
    "md", "markdown", "txt", "rtf", "pdf", "doc", "docx", "odt", "tex", "rst", "log", "pages",
];
const DATA: &[&str] = &[
    "json", "csv", "tsv", "xml", "ndjson", "jsonl", "parquet", "db", "sqlite", "xlsx", "xls",
    "ods", "numbers", "ipynb",
];
const CONFIG: &[&str] = &[
    "toml",
    "yaml",
    "yml",
    "ini",
    "cfg",
    "conf",
    "env",
    "lock",
    "plist",
    "editorconfig",
    "gitignore",
    "gitattributes",
    "properties",
];

impl FileKind {
    /// The kind of a file by its name (the extension, and a few names that have none:
    /// `Makefile`, `Dockerfile`, `LICENSE`).
    pub fn of(name: &str) -> FileKind {
        let lower = name.to_ascii_lowercase();
        match lower.as_str() {
            "makefile" | "dockerfile" | "cargo.lock" | "justfile" => return FileKind::Config,
            "license" | "readme" | "notice" | "changelog" | "authors" => return FileKind::Document,
            _ => {}
        }
        // A dotfile's "extension" is its name: `.gitignore`.
        let ext = match lower.rsplit_once('.') {
            Some((_, ext)) => ext,
            None => return FileKind::Other,
        };
        let any = |list: &[&str]| list.contains(&ext);
        if any(IMAGE) {
            FileKind::Image
        } else if any(AUDIO) {
            FileKind::Audio
        } else if any(VIDEO) {
            FileKind::Video
        } else if any(ARCHIVE) {
            FileKind::Archive
        } else if any(CODE) {
            FileKind::Code
        } else if any(DOCUMENT) {
            FileKind::Document
        } else if any(DATA) {
            FileKind::Data
        } else if any(CONFIG) {
            FileKind::Config
        } else {
            FileKind::Other
        }
    }

    /// The icon for the kind; a folder that is open has its own.
    pub fn icon(self, open: bool) -> Icon {
        static SET: LazyLock<Vec<Icon>> = LazyLock::new(|| {
            let make = |name: &str, body: &str| {
                let svg = format!(
                    "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" fill=\"none\" \
                     stroke=\"#000\" stroke-width=\"2\" stroke-linecap=\"round\" \
                     stroke-linejoin=\"round\">{body}</svg>"
                );
                Icon::from_svg(name, &svg).expect("a drawing of a file kind is valid SVG")
            };
            vec![
                Builtin::Folder.icon(),
                make(
                    "folder-open",
                    r#"<path d="M3.5 18V7.5a2 2 0 0 1 2-2H9l2 2.5h6.5a2 2 0 0 1 2 2V10"/><path d="M3.5 18.5l2.3-7.4a1.5 1.5 0 0 1 1.4-1.1h13.1a1 1 0 0 1 1 1.3L18.8 18a1.5 1.5 0 0 1-1.4 1H4.5a1 1 0 0 1-1-.5z"/>"#,
                ),
                make(
                    "file-image",
                    r#"<rect x="4" y="5" width="16" height="14" rx="2"/><circle cx="9" cy="10" r="1.5"/><path d="M4 16l4.5-4.5L13 16l2.5-2.5L20 18"/>"#,
                ),
                make(
                    "file-audio",
                    r#"<path d="M9 18V6l10-2v12"/><circle cx="6.5" cy="18" r="2.5"/><circle cx="16.5" cy="16" r="2.5"/>"#,
                ),
                make(
                    "file-video",
                    r#"<rect x="3.5" y="6" width="12" height="12" rx="2"/><path d="M15.5 10.5l5-3v9l-5-3"/>"#,
                ),
                make(
                    "file-archive",
                    r#"<rect x="4" y="4" width="16" height="4" rx="1"/><path d="M5.5 8v10.5A1.5 1.5 0 0 0 7 20h10a1.5 1.5 0 0 0 1.5-1.5V8M10 12h4"/>"#,
                ),
                make(
                    "file-code",
                    r#"<path d="M9 8l-4 4 4 4M15 8l4 4-4 4M13 6l-2 12"/>"#,
                ),
                Builtin::File.icon(),
                make(
                    "file-data",
                    r#"<rect x="4" y="5" width="16" height="14" rx="2"/><path d="M4 10h16M4 14.5h16M10 5v14"/>"#,
                ),
                Builtin::Settings.icon(),
                make(
                    "file-plain",
                    r#"<path d="M7 3.5h6.5l5 5V19a1.5 1.5 0 0 1-1.5 1.5H7A1.5 1.5 0 0 1 5.5 19V5A1.5 1.5 0 0 1 7 3.5zM13.5 3.5v4a1 1 0 0 0 1 1h4"/>"#,
                ),
            ]
        });
        let at = match self {
            FileKind::Folder if open => 1,
            FileKind::Folder => 0,
            FileKind::Image => 2,
            FileKind::Audio => 3,
            FileKind::Video => 4,
            FileKind::Archive => 5,
            FileKind::Code => 6,
            FileKind::Document => 7,
            FileKind::Data => 8,
            FileKind::Config => 9,
            FileKind::Other => 10,
        };
        SET[at].clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_told_by_its_extension_in_any_case() {
        assert_eq!(FileKind::of("photo.JPG"), FileKind::Image);
        assert_eq!(FileKind::of("main.rs"), FileKind::Code);
        assert_eq!(FileKind::of("notes.md"), FileKind::Document);
        assert_eq!(FileKind::of("data.json"), FileKind::Data);
        assert_eq!(FileKind::of("Cargo.toml"), FileKind::Config);
        assert_eq!(FileKind::of("archive.tar.gz"), FileKind::Archive);
        assert_eq!(FileKind::of("Makefile"), FileKind::Config);
        assert_eq!(FileKind::of(".gitignore"), FileKind::Config);
        assert_eq!(FileKind::of("LICENSE"), FileKind::Document);
        assert_eq!(FileKind::of("blob"), FileKind::Other);
        assert_eq!(FileKind::of("weird.xyz"), FileKind::Other);
    }

    #[test]
    fn every_kind_has_a_drawing() {
        for kind in [
            FileKind::Folder,
            FileKind::Image,
            FileKind::Audio,
            FileKind::Video,
            FileKind::Archive,
            FileKind::Code,
            FileKind::Document,
            FileKind::Data,
            FileKind::Config,
            FileKind::Other,
        ] {
            let _ = kind.icon(false);
            let _ = kind.icon(true);
        }
    }
}
