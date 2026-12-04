//! Tokens and literal values in a text file, so that they can be changed while the app runs.
//!
//! ```text
//! # A line that starts with # is a comment.
//! colors.accent = #7c3aed          # every scheme (what comes before a [section])
//! spacing.s3 = 14
//! text.md.size = 16
//!
//! [dark]                           # only while the theme is dark; [light] likewise
//! colors.page = #101014
//!
//! [tune]                           # values the app's own code reads: Cx::tune, Cx::tune_color
//! card.gap = 18
//! card.fill = rgba(124, 58, 237, 0.2)
//! ```
//!
//! A colour is `#rgb`, `#rrggbb`, `#rrggbbaa`, `rgb(r, g, b)` or `rgba(r, g, b, a)` (`a` from 0
//! to 1), or one of the wide gamut of Display P3 screens, `color(display-p3 r g b)` or
//! `color(display-p3 r g b / a)` (each from 0 to 1; one sRGB cannot show is drawn as the nearest
//! it can). A number is what Rust reads as an `f32`. The names of the tokens are the fields of
//! [`Theme`], with a dot between a group and its field: `colors.page`, `spacing.s1` to `s8`,
//! `radii.small`, `text.xs.size` and `.line` (`xs sm md lg xl`), `text.menu`, `motion.fast`,
//! `shadows.low.blur`, `scrollbar.width`, `prose.gap`, `prose.h1.size`, `code.keyword`; a token
//! that does not exist is an error with its line. `colors.accent` sets what follows the accent
//! (the text on it, its hover colour, the ring and the selection), and a later line may set
//! those one by one. What the file sets wins over the theme the app chose and over the system's
//! accent, and goes on winning when the scheme changes.
//!
//! A file with an error is not applied at all: the values it had are kept, and the error says
//! which line.

use std::collections::BTreeMap;
use std::fmt;

use weft_base::Color;

use crate::theme::{Scheme, TextSize, Theme};

/// A value the app asked for by name in `Cx::tune` and the file set.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Tuned {
    Number(f32),
    Color(Color),
}

/// The values of the `[tune]` section.
pub(crate) type Tuning = BTreeMap<String, Tuned>;

/// A line of a theme file that cannot be used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThemeFileError {
    /// Counted from 1; 0 when the file could not be read at all.
    pub line: usize,
    /// Description of the parse or I/O error.
    pub message: String,
}

impl fmt::Display for ThemeFileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.line == 0 {
            f.write_str(&self.message)
        } else {
            write!(f, "line {}: {}", self.line, self.message)
        }
    }
}

impl std::error::Error for ThemeFileError {}

#[derive(Clone, Debug, PartialEq)]
struct Setting {
    path: String,
    value: String,
}

/// What a theme file says.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ThemeFile {
    every: Vec<Setting>,
    light: Vec<Setting>,
    dark: Vec<Setting>,
    pub(crate) tune: Tuning,
}

enum Section {
    Every,
    Light,
    Dark,
    Tune,
}

impl ThemeFile {
    /// Reads `source`, and checks every token against a theme.
    pub(crate) fn parse(source: &str) -> Result<ThemeFile, ThemeFileError> {
        let mut file = ThemeFile::default();
        let mut section = Section::Every;
        let mut scratch = Theme::light();
        for (i, raw) in source.lines().enumerate() {
            let at = |message: String| ThemeFileError {
                line: i + 1,
                message,
            };
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(name) = line.strip_prefix('[') {
                let name = name
                    .strip_suffix(']')
                    .ok_or_else(|| at(format!("`{line}` has no closing `]`")))?;
                section = match name.trim() {
                    "light" => Section::Light,
                    "dark" => Section::Dark,
                    "tune" => Section::Tune,
                    "theme" | "all" => Section::Every,
                    other => {
                        return Err(at(format!(
                            "no section `[{other}]`: the sections are [light], [dark] and [tune]"
                        )));
                    }
                };
                continue;
            }
            let (path, value) = line
                .split_once('=')
                .ok_or_else(|| at(format!("`{line}` is not `name = value`")))?;
            let (path, value) = (path.trim(), strip_comment(value.trim()));
            if path.is_empty() || value.is_empty() {
                return Err(at(format!("`{line}` is not `name = value`")));
            }
            let tuned = match section {
                Section::Tune => Some(path),
                _ => path.strip_prefix("tune."),
            };
            if let Some(name) = tuned {
                let value =
                    match number(value) {
                        Ok(n) => Tuned::Number(n),
                        Err(_) => Tuned::Color(color(value).map_err(|_| {
                            at(format!("`{value}` is neither a number nor a colour"))
                        })?),
                    };
                file.tune.insert(name.to_string(), value);
                continue;
            }
            set(&mut scratch, path, value).map_err(at)?;
            let setting = Setting {
                path: path.to_string(),
                value: value.to_string(),
            };
            match section {
                Section::Every => file.every.push(setting),
                Section::Light => file.light.push(setting),
                Section::Dark => file.dark.push(setting),
                Section::Tune => unreachable!("handled above"),
            }
        }
        Ok(file)
    }

    fn settings(&self, scheme: Scheme) -> impl Iterator<Item = &Setting> {
        let own = if scheme.is_dark() {
            &self.dark
        } else {
            &self.light
        };
        self.every.iter().chain(own)
    }

    /// `theme` with what the file sets for its scheme.
    pub(crate) fn apply(&self, theme: &Theme) -> Theme {
        let mut theme = theme.clone();
        for s in self.settings(theme.scheme) {
            // Checked when the file was read.
            let _ = set(&mut theme, &s.path, &s.value);
        }
        theme
    }
}

/// What follows `//` is a comment; a colour has no `//` in it.
fn strip_comment(value: &str) -> &str {
    value.split("//").next().unwrap_or(value).trim()
}

fn number(value: &str) -> Result<f32, String> {
    value
        .parse::<f32>()
        .ok()
        .filter(|n| n.is_finite())
        .ok_or_else(|| format!("`{value}` is not a number"))
}

pub(crate) fn color(value: &str) -> Result<Color, String> {
    let bad = || {
        format!(
            "`{value}` is not a colour (`#rrggbb`, `#rrggbbaa`, `rgb(…)`, `rgba(…)` or \
             `color(display-p3 r g b)`)"
        )
    };
    if let Some(inner) = value
        .strip_prefix("color(display-p3")
        .and_then(|i| i.strip_suffix(')'))
        .filter(|i| i.starts_with(char::is_whitespace))
    {
        let (parts, alpha) = match inner.split_once('/') {
            Some((p, a)) => (p, Some(a)),
            None => (inner, None),
        };
        let n: Vec<f32> = parts
            .split_whitespace()
            .map(|p| p.parse::<f32>().ok().filter(|n| (0.0..=1.0).contains(n)))
            .collect::<Option<_>>()
            .ok_or_else(bad)?;
        let alpha = match alpha {
            Some(a) => a
                .trim()
                .parse::<f32>()
                .ok()
                .filter(|a| (0.0..=1.0).contains(a))
                .ok_or_else(bad)?,
            None => 1.0,
        };
        return match n[..] {
            [r, g, b] => Ok(Color::display_p3(r, g, b, alpha)),
            _ => Err(bad()),
        };
    }
    if let Some(hex) = value.strip_prefix('#') {
        let digit = |c: char| c.to_digit(16).map(|d| d as u8);
        let digits: Option<Vec<u8>> = hex.chars().map(digit).collect();
        let d = digits.ok_or_else(bad)?;
        return match d.len() {
            3 => Ok(Color::rgba8(d[0] * 17, d[1] * 17, d[2] * 17, 255)),
            6 => Ok(Color::rgba8(
                d[0] * 16 + d[1],
                d[2] * 16 + d[3],
                d[4] * 16 + d[5],
                255,
            )),
            8 => Ok(Color::rgba8(
                d[0] * 16 + d[1],
                d[2] * 16 + d[3],
                d[4] * 16 + d[5],
                d[6] * 16 + d[7],
            )),
            _ => Err(bad()),
        };
    }
    let (inner, with_alpha) = if let Some(i) = value.strip_prefix("rgba(") {
        (i, true)
    } else if let Some(i) = value.strip_prefix("rgb(") {
        (i, false)
    } else {
        return Err(bad());
    };
    let inner = inner.strip_suffix(')').ok_or_else(bad)?;
    let parts: Vec<f32> = inner
        .split(',')
        .map(|p| p.trim().parse::<f32>().ok().filter(|n| n.is_finite()))
        .collect::<Option<_>>()
        .ok_or_else(bad)?;
    let want = if with_alpha { 4 } else { 3 };
    if parts.len() != want || parts[..3].iter().any(|c| !(0.0..=255.0).contains(c)) {
        return Err(bad());
    }
    let alpha = if with_alpha { parts[3] } else { 1.0 };
    if !(0.0..=1.0).contains(&alpha) {
        return Err(bad());
    }
    Ok(Color::rgba8(parts[0] as u8, parts[1] as u8, parts[2] as u8, 255).with_alpha(alpha))
}

fn text_size<'a>(t: &'a mut TextSize, field: &str) -> Option<&'a mut f32> {
    match field {
        "size" => Some(&mut t.size),
        "line" => Some(&mut t.line),
        _ => None,
    }
}

/// Sets the token `path` of `theme` to the text `value`.
fn set(theme: &mut Theme, path: &str, value: &str) -> Result<(), String> {
    macro_rules! num {
        ($place:expr) => {{
            $place = number(value)?;
        }};
    }
    macro_rules! col {
        ($place:expr) => {{
            $place = color(value)?;
        }};
    }
    if path == "colors.accent" {
        *theme = theme.clone().with_accent(color(value)?);
        return Ok(());
    }
    let t = theme;
    match path {
        "colors.page" => col!(t.colors.page),
        "colors.raised" => col!(t.colors.raised),
        "colors.sunken" => col!(t.colors.sunken),
        "colors.overlay" => col!(t.colors.overlay),
        "colors.text_strong" => col!(t.colors.text_strong),
        "colors.text_body" => col!(t.colors.text_body),
        "colors.text_muted" => col!(t.colors.text_muted),
        "colors.text_faint" => col!(t.colors.text_faint),
        "colors.on_accent" => col!(t.colors.on_accent),
        "colors.line" => col!(t.colors.line),
        "colors.line_strong" => col!(t.colors.line_strong),
        "colors.accent_hover" => col!(t.colors.accent_hover),
        "colors.danger" => col!(t.colors.danger),
        "colors.warning" => col!(t.colors.warning),
        "colors.success" => col!(t.colors.success),
        "colors.focus_ring" => col!(t.colors.focus_ring),
        "colors.selection" => col!(t.colors.selection),
        "colors.misspelled" => col!(t.colors.misspelled),
        "spacing.s1" => num!(t.spacing.s1),
        "spacing.s2" => num!(t.spacing.s2),
        "spacing.s3" => num!(t.spacing.s3),
        "spacing.s4" => num!(t.spacing.s4),
        "spacing.s5" => num!(t.spacing.s5),
        "spacing.s6" => num!(t.spacing.s6),
        "spacing.s7" => num!(t.spacing.s7),
        "spacing.s8" => num!(t.spacing.s8),
        "radii.small" => num!(t.radii.small),
        "radii.medium" => num!(t.radii.medium),
        "radii.large" => num!(t.radii.large),
        "radii.pill" => num!(t.radii.pill),
        "text.menu" => num!(t.text.menu),
        "text.select" => num!(t.text.select),
        "text.tooltip" => num!(t.text.tooltip),
        "text.weight.regular" => t.text.weight.regular = weight(value)?,
        "text.weight.medium" => t.text.weight.medium = weight(value)?,
        "text.weight.semibold" => t.text.weight.semibold = weight(value)?,
        "text.weight.bold" => t.text.weight.bold = weight(value)?,
        "motion.fast" => num!(t.motion.fast),
        "motion.normal" => num!(t.motion.normal),
        "motion.slow" => num!(t.motion.slow),
        "motion.tooltip_delay" => num!(t.motion.tooltip_delay),
        "motion.submenu_delay" => num!(t.motion.submenu_delay),
        "scrollbar.width" => num!(t.scrollbar.width),
        "scrollbar.width_active" => num!(t.scrollbar.width_active),
        "scrollbar.inset" => num!(t.scrollbar.inset),
        "scrollbar.min_thumb" => num!(t.scrollbar.min_thumb),
        "scrollbar.hold" => num!(t.scrollbar.hold),
        "scrollbar.fade" => num!(t.scrollbar.fade),
        "scrollbar.thumb" => col!(t.scrollbar.thumb),
        "scrollbar.thumb_active" => col!(t.scrollbar.thumb_active),
        "scrollbar.track" => col!(t.scrollbar.track),
        "prose.gap" => num!(t.prose.gap),
        "prose.gap_tight" => num!(t.prose.gap_tight),
        "prose.indent" => num!(t.prose.indent),
        "prose.marker_w" => num!(t.prose.marker_w),
        "prose.quote_bar" => num!(t.prose.quote_bar),
        "prose.quote_pad_x" => num!(t.prose.quote_pad_x),
        "prose.quote_pad_y" => num!(t.prose.quote_pad_y),
        "prose.code_pad_x" => num!(t.prose.code_pad_x),
        "prose.code_pad_y" => num!(t.prose.code_pad_y),
        "code.surface" => col!(t.code.surface),
        "code.strip" => col!(t.code.strip),
        "code.plain" => col!(t.code.plain),
        "code.keyword" => col!(t.code.keyword),
        "code.string" => col!(t.code.string),
        "code.number" => col!(t.code.number),
        "code.comment" => col!(t.code.comment),
        "code.function" => col!(t.code.function),
        "code.ty" => col!(t.code.ty),
        "code.punctuation" => col!(t.code.punctuation),
        "code.added" => col!(t.code.added),
        "code.removed" => col!(t.code.removed),
        _ => return set_nested(t, path, value),
    }
    Ok(())
}

fn weight(value: &str) -> Result<u16, String> {
    value
        .parse::<u16>()
        .ok()
        .filter(|w| (1..=1000).contains(w))
        .ok_or_else(|| format!("`{value}` is not a font weight (1 to 1000)"))
}

/// The tokens with three names in their path: sizes of text, springs and shadows.
fn set_nested(t: &mut Theme, path: &str, value: &str) -> Result<(), String> {
    let parts: Vec<&str> = path.split('.').collect();
    let unknown = || format!("no token `{path}` (see the module `themefile`)");
    let num_into = |place: Option<&mut f32>| -> Result<(), String> {
        *place.ok_or_else(unknown)? = number(value)?;
        Ok(())
    };
    match parts.as_slice() {
        ["text", size, field] => {
            let ty = &mut t.text;
            let slot = match *size {
                "xs" => &mut ty.xs,
                "sm" => &mut ty.sm,
                "md" => &mut ty.md,
                "lg" => &mut ty.lg,
                "xl" => &mut ty.xl,
                _ => return Err(unknown()),
            };
            num_into(text_size(slot, field))
        }
        ["prose", level, field] => {
            let p = &mut t.prose;
            let slot = match *level {
                "h1" => &mut p.h1,
                "h2" => &mut p.h2,
                "h3" => &mut p.h3,
                "h4" => &mut p.h4,
                "h5" => &mut p.h5,
                "h6" => &mut p.h6,
                _ => return Err(unknown()),
            };
            num_into(text_size(slot, field))
        }
        ["motion", spring, field] => {
            let m = &mut t.motion;
            let slot = match *spring {
                "spring_gentle" => &mut m.spring_gentle,
                "spring_snappy" => &mut m.spring_snappy,
                "spring_bouncy" => &mut m.spring_bouncy,
                _ => return Err(unknown()),
            };
            num_into(match *field {
                "stiffness" => Some(&mut slot.stiffness),
                "damping" => Some(&mut slot.damping),
                _ => None,
            })
        }
        ["shadows", which, field] => {
            let s = &mut t.shadows;
            let slot = match *which {
                "low" => &mut s.low,
                "mid" => &mut s.mid,
                "high" => &mut s.high,
                _ => return Err(unknown()),
            };
            if *field == "color" {
                slot.color = color(value)?;
                return Ok(());
            }
            num_into(match *field {
                "x" => Some(&mut slot.offset.x),
                "y" => Some(&mut slot.offset.y),
                "blur" => Some(&mut slot.blur),
                "spread" => Some(&mut slot.spread),
                _ => None,
            })
        }
        _ => Err(unknown()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_are_read_in_every_form_and_refused_when_wrong() {
        assert_eq!(color("#fff"), Ok(Color::rgba8(255, 255, 255, 255)));
        assert_eq!(color("#0a60d0"), Ok(Color::rgba8(10, 96, 208, 255)));
        assert_eq!(color("#0a60d080"), Ok(Color::rgba8(10, 96, 208, 128)));
        assert_eq!(
            color("rgb(10, 96, 208)"),
            Ok(Color::rgba8(10, 96, 208, 255))
        );
        assert_eq!(
            color("rgba(0, 0, 0, 0.5)"),
            Ok(Color::rgba8(0, 0, 0, 255).with_alpha(0.5))
        );
        assert_eq!(
            color("color(display-p3 0 1 0 / 0.5)"),
            Ok(Color::display_p3(0.0, 1.0, 0.0, 0.5))
        );
        assert!(!color("color(display-p3 0 1 0)").unwrap().in_srgb());
        // Grey is the same grey in both gamuts.
        let grey = color("color(display-p3 0.5 0.5 0.5)").unwrap();
        assert!((grey.r - 0.5).abs() < 2e-3 && (grey.g - 0.5).abs() < 2e-3);
        for bad in [
            "#ff",
            "#gggggg",
            "rgb(1, 2)",
            "rgb(300, 0, 0)",
            "rgba(0,0,0,2)",
            "color(display-p3 1 0)",
            "color(display-p3 2 0 0)",
            "color(display-p3 1 0 0 / 3)",
            "color(display-p3)",
            "red",
        ] {
            assert!(color(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_wrong_line_is_named_and_nothing_is_applied() {
        let err = ThemeFile::parse("spacing.s1 = 5\n\ncolors.page = nope\n").unwrap_err();
        assert_eq!(err.line, 3);
        assert!(err.message.contains("not a colour"), "{err}");
        let err = ThemeFile::parse("colours.page = #fff").unwrap_err();
        assert!(err.message.contains("no token"), "{err}");
        let err = ThemeFile::parse("[sepia]").unwrap_err();
        assert_eq!(err.line, 1);
        assert!(ThemeFile::parse("spacing.s1").is_err());
    }

    #[test]
    fn sections_pick_the_scheme_and_tune_is_kept_apart() {
        let file = ThemeFile::parse(
            "spacing.s2 = 9\n[dark]\ncolors.page = #101010\n[light]\ncolors.page = #fefefe\n\
             [tune]\ncard.gap = 18\ncard.fill = #ff0000 // red\n",
        )
        .unwrap();
        let light = file.apply(&Theme::light());
        let dark = file.apply(&Theme::dark());
        assert_eq!(light.spacing.s2, 9.0);
        assert_eq!(dark.spacing.s2, 9.0);
        assert_eq!(light.colors.page, Color::rgba8(254, 254, 254, 255));
        assert_eq!(dark.colors.page, Color::rgba8(16, 16, 16, 255));
        assert_eq!(file.tune["card.gap"], Tuned::Number(18.0));
        assert_eq!(
            file.tune["card.fill"],
            Tuned::Color(Color::rgba8(255, 0, 0, 255))
        );
    }

    #[test]
    fn the_accent_carries_what_follows_it_and_a_later_line_overrides_that() {
        let file =
            ThemeFile::parse("colors.accent = #7c3aed\ncolors.on_accent = #000000\n").unwrap();
        let t = file.apply(&Theme::light());
        assert_eq!(t.colors.accent, Color::rgba8(124, 58, 237, 255));
        assert_eq!(t.colors.on_accent, Color::rgba8(0, 0, 0, 255));
        assert_eq!(t.colors.focus_ring.a, Theme::light().colors.focus_ring.a);
        assert_ne!(t.colors.accent_hover, Theme::light().colors.accent_hover);
    }

    #[test]
    fn nested_tokens_reach_sizes_springs_and_shadows() {
        let file = ThemeFile::parse(
            "text.md.size = 17\ntext.md.line = 25\nmotion.spring_snappy.stiffness = 400\n\
             shadows.mid.blur = 30\nprose.h2.size = 22\n",
        )
        .unwrap();
        let t = file.apply(&Theme::light());
        assert_eq!((t.text.md.size, t.text.md.line), (17.0, 25.0));
        assert_eq!(t.motion.spring_snappy.stiffness, 400.0);
        assert_eq!(t.shadows.mid.blur, 30.0);
        assert_eq!(t.prose.h2.size, 22.0);
        assert!(ThemeFile::parse("text.huge.size = 1").is_err());
        assert!(ThemeFile::parse("text.md.height = 1").is_err());
    }
}
