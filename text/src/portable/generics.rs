//! The names CSS gives to kinds of fonts, and what each system has for them.
//!
//! A generic name stands for the first family of its list that is installed; the lists end with
//! the font bundled with this crate, so that every name finds something.

/// What a generic family name asks for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Generic {
    System,
    Rounded,
    Serif,
    Mono,
    Cursive,
    Fantasy,
    Emoji,
    Math,
}

/// The generic a lower-cased family name stands for, if it is one.
pub(crate) fn generic(lc: &str) -> Option<Generic> {
    Some(match lc {
        "system-ui" | "-apple-system" | "blinkmacsystemfont" | "ui-sans-serif" | "sans-serif"
        | "sf pro" | "sf pro text" | "sf pro display" | "san francisco" | ".sf ns" => {
            Generic::System
        }
        "ui-rounded" | "sf pro rounded" => Generic::Rounded,
        "serif" | "ui-serif" | "new york" => Generic::Serif,
        "monospace" | "ui-monospace" | "sf mono" => Generic::Mono,
        "cursive" => Generic::Cursive,
        "fantasy" => Generic::Fantasy,
        "emoji" => Generic::Emoji,
        "math" => Generic::Math,
        _ => return None,
    })
}

/// The family bundled with this crate; the end of every list.
pub(crate) const BUNDLED_FAMILY: &str = "Inter";

#[cfg(target_os = "windows")]
pub(crate) fn candidates(g: Generic) -> &'static [&'static str] {
    match g {
        Generic::System => &["Segoe UI Variable Text", "Segoe UI", "Tahoma", "Arial"],
        Generic::Rounded => &[
            "Segoe UI Variable Display",
            "Segoe UI",
            "Arial Rounded MT Bold",
        ],
        Generic::Serif => &["Cambria", "Georgia", "Times New Roman"],
        Generic::Mono => &["Cascadia Mono", "Consolas", "Courier New"],
        Generic::Cursive => &["Segoe Script", "Comic Sans MS"],
        Generic::Fantasy => &["Impact", "Gabriola"],
        Generic::Emoji => EMOJI,
        Generic::Math => &["Cambria Math", "Segoe UI Symbol"],
    }
}

#[cfg(target_os = "macos")]
pub(crate) fn candidates(g: Generic) -> &'static [&'static str] {
    match g {
        Generic::System => &["Helvetica Neue", "Helvetica", "Arial"],
        Generic::Rounded => &["Arial Rounded MT Bold", "Helvetica Neue"],
        Generic::Serif => &["Times New Roman", "Times", "Georgia"],
        Generic::Mono => &["Menlo", "Monaco", "Courier New"],
        Generic::Cursive => &["Apple Chancery", "Snell Roundhand"],
        Generic::Fantasy => &["Papyrus", "Impact"],
        Generic::Emoji => EMOJI,
        Generic::Math => &["STIX Two Math", "Apple Symbols"],
    }
}

/// Android's families: Roboto is the system's, Noto the rest of what `/system/fonts` holds.
#[cfg(target_os = "android")]
pub(crate) fn candidates(g: Generic) -> &'static [&'static str] {
    match g {
        Generic::System => &["Roboto", "Noto Sans", "Droid Sans", "Open Sans"],
        Generic::Rounded => &["Google Sans", "Google Sans Text", "Roboto", "Noto Sans"],
        Generic::Serif => &["Noto Serif", "Droid Serif", "Source Serif 4"],
        Generic::Mono => &[
            "Roboto Mono",
            "Droid Sans Mono",
            "Cutive Mono",
            "Noto Sans Mono",
        ],
        Generic::Cursive => &["Dancing Script", "Cursive", "Noto Serif"],
        Generic::Fantasy => &["Roboto Condensed", "Noto Sans"],
        Generic::Emoji => EMOJI,
        Generic::Math => &["Noto Sans Math", "Noto Sans Symbols 2", "Roboto"],
    }
}

#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "android")))]
pub(crate) fn candidates(g: Generic) -> &'static [&'static str] {
    match g {
        Generic::System => &[
            "Cantarell",
            "Noto Sans",
            "Ubuntu",
            "Roboto",
            "Open Sans",
            "Fira Sans",
            "DejaVu Sans",
            "Liberation Sans",
            "FreeSans",
        ],
        Generic::Rounded => &["Nunito", "Quicksand", "Cantarell", "Noto Sans"],
        Generic::Serif => &[
            "Noto Serif",
            "DejaVu Serif",
            "Liberation Serif",
            "Source Serif 4",
            "FreeSerif",
        ],
        Generic::Mono => &[
            "Noto Sans Mono",
            "DejaVu Sans Mono",
            "Liberation Mono",
            "Ubuntu Mono",
            "Cousine",
            "Source Code Pro",
            "FreeMono",
        ],
        Generic::Cursive => &["Z003", "URW Chancery L", "Comic Neue"],
        Generic::Fantasy => &["Impact", "Purisa"],
        Generic::Emoji => EMOJI,
        Generic::Math => &["STIX Two Math", "Noto Sans Math", "DejaVu Math TeX Gyre"],
    }
}

const EMOJI: &[&str] = &[
    "Apple Color Emoji",
    "Segoe UI Emoji",
    "Noto Color Emoji",
    "Twemoji Mozilla",
    "JoyPixels",
    "EmojiOne Color",
];

/// Families tried, in this order, for a character the style's own families lack, before every
/// installed face is searched.
#[cfg(target_os = "windows")]
pub(crate) const FALLBACKS: &[&str] = &[
    "Segoe UI",
    "Segoe UI Symbol",
    "Microsoft YaHei UI",
    "Microsoft JhengHei UI",
    "Yu Gothic UI",
    "Malgun Gothic",
    "Nirmala UI",
    "Leelawadee UI",
    "Segoe UI Historic",
    "Ebrima",
    "Gadugi",
    "Myanmar Text",
    "Mongolian Baiti",
    "Microsoft Himalaya",
    "Arial Unicode MS",
    "Cambria Math",
];

#[cfg(target_os = "macos")]
pub(crate) const FALLBACKS: &[&str] = &[
    "Helvetica Neue",
    "Hiragino Sans",
    "PingFang SC",
    "Apple SD Gothic Neo",
    "Geeza Pro",
    "Arial Unicode MS",
    "Apple Symbols",
    "Menlo",
];

#[cfg(target_os = "android")]
pub(crate) const FALLBACKS: &[&str] = &[
    "Roboto",
    "Noto Sans",
    "Noto Sans CJK JP",
    "Noto Sans CJK SC",
    "Noto Sans CJK KR",
    "Noto Sans CJK TC",
    "Noto Sans Arabic",
    "Noto Sans Hebrew",
    "Noto Sans Devanagari",
    "Noto Sans Thai",
    "Noto Sans Symbols",
    "Noto Sans Symbols 2",
    "Noto Sans Math",
    "Droid Sans Fallback",
];

#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "android")))]
pub(crate) const FALLBACKS: &[&str] = &[
    "Noto Sans",
    "DejaVu Sans",
    "Noto Sans CJK SC",
    "Noto Sans CJK JP",
    "Noto Sans CJK KR",
    "Noto Sans Arabic",
    "Noto Sans Hebrew",
    "Noto Sans Devanagari",
    "Noto Sans Thai",
    "Noto Sans Symbols",
    "Noto Sans Symbols 2",
    "Noto Sans Math",
    "Liberation Sans",
    "FreeSans",
    "Unifont",
];
