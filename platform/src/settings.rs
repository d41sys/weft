//! What the person set in the system, beyond the colour scheme and the wish for less motion:
//! larger text, more contrast, less transparency, the accent colour, a screen that shows more
//! than sRGB, the time of a double click and the lines of a wheel notch.
//!
//! `read` takes what the system says now; `watch` calls a function when it changes, so that a
//! window follows a change made while it runs. Each system says what it has and the rest keeps
//! its default (see the table in the README):
//!
//! | | text | contrast | transparency | accent | wide colour | double click | wheel |
//! |---|---|---|---|---|---|---|---|
//! | macOS | none | yes | yes | yes | yes | yes | none |
//! | Windows | yes | yes | yes | yes | none | yes | yes |
//! | Linux (portal) | yes | yes | none | yes | none | yes | none |
//! | a page | root font size | yes | yes | yes | yes | none | none |

use std::sync::Arc;

/// The settings a window follows. A value the system does not report keeps the one `Default`
/// says (1 for the text scale, nothing asked for, no accent).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SystemSettings {
    /// How much larger than usual the person asked text to be: 1 for the usual size, 1.5 for half
    /// as large again.
    pub text_scale: f32,
    /// The person asked for more contrast between text and what it is on.
    pub more_contrast: bool,
    /// The person asked for less transparency: no frosted glass, no material.
    pub reduce_transparency: bool,
    /// The accent colour the person chose, sRGB, when the system has one.
    pub accent: Option<[u8; 3]>,
    /// The screen shows colours beyond sRGB (Display P3).
    pub wide_color: bool,
    /// The most seconds between the presses of a double click, when the system says.
    pub double_click_seconds: Option<f32>,
    /// How many lines one notch of a wheel moves, when the system says.
    pub wheel_lines: Option<f32>,
}

impl Default for SystemSettings {
    fn default() -> SystemSettings {
        SystemSettings {
            text_scale: 1.0,
            more_contrast: false,
            reduce_transparency: false,
            accent: None,
            wide_color: false,
            double_click_seconds: None,
            wheel_lines: None,
        }
    }
}

/// The smallest and the largest text scale a window follows: a number outside is a mistake of
/// the system's report, or a layout nobody can use.
pub const TEXT_SCALE_RANGE: (f32, f32) = (0.5, 3.0);

impl SystemSettings {
    /// The settings with every number held to what makes sense: a text scale outside
    /// `TEXT_SCALE_RANGE` (or not a number) is the nearest end (or 1), a double click time or a
    /// wheel that is not positive is not reported.
    pub fn sanitised(mut self) -> SystemSettings {
        self.text_scale = if self.text_scale.is_finite() {
            self.text_scale
                .clamp(TEXT_SCALE_RANGE.0, TEXT_SCALE_RANGE.1)
        } else {
            1.0
        };
        let positive = |v: Option<f32>| v.filter(|v| v.is_finite() && *v > 0.0);
        self.double_click_seconds = positive(self.double_click_seconds);
        self.wheel_lines = positive(self.wheel_lines);
        self
    }
}

/// The accent colour of a CSS colour such as `rgb(10, 132, 255)` or `rgba(10 132 255 / 1)`: the
/// first three numbers. `None` for anything else.
pub fn parse_css_rgb(css: &str) -> Option<[u8; 3]> {
    let css = css.trim();
    let inner = if css
        .get(..5)
        .is_some_and(|p| p.eq_ignore_ascii_case("rgba("))
    {
        css.get(5..)?.strip_suffix(')')?
    } else if css.get(..4).is_some_and(|p| p.eq_ignore_ascii_case("rgb(")) {
        css.get(4..)?.strip_suffix(')')?
    } else {
        return None;
    };
    let mut parts = inner
        .split(|c: char| c == ',' || c == '/' || c.is_whitespace())
        .filter(|s| !s.is_empty());
    let mut channel = || -> Option<u8> {
        let v = parts.next()?.parse::<f32>().ok()?;
        v.is_finite().then(|| v.round().clamp(0.0, 255.0) as u8)
    };
    let rgb = [channel()?, channel()?, channel()?];
    if let Some(alpha) = parts.next() {
        let alpha = alpha.strip_suffix('%').unwrap_or(alpha);
        let v = alpha.parse::<f32>().ok()?;
        if !v.is_finite() {
            return None;
        }
    }
    if parts.next().is_some() {
        return None;
    }
    Some(rgb)
}

/// What a portal says of the accent colour: three numbers from 0 to 1 (red, green, blue). A
/// number outside that range is how it says no accent was chosen.
pub fn accent_from_portal(rgb: (f64, f64, f64)) -> Option<[u8; 3]> {
    let ok = |v: f64| (0.0..=1.0).contains(&v);
    if !(ok(rgb.0) && ok(rgb.1) && ok(rgb.2)) {
        return None;
    }
    let byte = |v: f64| (v * 255.0).round() as u8;
    Some([byte(rgb.0), byte(rgb.1), byte(rgb.2)])
}

/// Maps a macOS / iOS Dynamic Type content size category name (for example
/// `UICTContentSizeCategoryAccessibilityLarge` or `UICTContentSizeCategoryExtraLarge`) to a
/// text scale multiplier.
pub fn text_scale_from_content_size(category: &str) -> Option<f32> {
    let scale = match category {
        "UICTContentSizeCategoryXS" => 0.85,
        "UICTContentSizeCategoryS" => 0.9,
        "UICTContentSizeCategoryM" => 0.95,
        "UICTContentSizeCategoryL" => 1.0,
        "UICTContentSizeCategoryXL" => 1.12,
        "UICTContentSizeCategoryXXL" => 1.24,
        "UICTContentSizeCategoryXXXL" => 1.35,
        "UICTContentSizeCategoryAccessibilityM" => 1.5,
        "UICTContentSizeCategoryAccessibilityL" => 1.65,
        "UICTContentSizeCategoryAccessibilityXL" => 1.8,
        "UICTContentSizeCategoryAccessibilityXXL" => 2.0,
        "UICTContentSizeCategoryAccessibilityXXXL" => 2.2,
        _ => return None,
    };
    Some(scale)
}

/// A double click time in milliseconds as seconds, `None` when it is not a time.
pub fn seconds_from_millis(ms: f64) -> Option<f32> {
    if !ms.is_finite() || ms <= 0.0 {
        return None;
    }
    let secs = (ms / 1000.0) as f32;
    (secs.is_finite() && secs > 0.0).then_some(secs)
}

/// A function the system's changes call, on a thread of its choosing.
pub type Changed = Arc<dyn Fn() + Send + Sync>;

/// Reads what the system says now. A change made while the program runs is read again.
pub fn read() -> SystemSettings {
    imp::read().sanitised()
}

/// Has `changed` called when the person changes one of the settings, on a thread of the
/// system's choosing. Call it once for the process. A system with no such notice (and a setting
/// this one has no notice for) is read again when a window gets the focus back.
pub fn watch(changed: Changed) {
    imp::watch(changed);
}

#[cfg(target_os = "macos")]
mod imp {
    use objc2_app_kit::{NSColor, NSColorSpace, NSDisplayGamut, NSEvent, NSScreen, NSWorkspace};
    use objc2_foundation::{MainThreadMarker, NSString, NSUserDefaults};

    use super::{Changed, SystemSettings};

    pub(super) fn read() -> SystemSettings {
        let workspace = NSWorkspace::sharedWorkspace();
        let accent = NSColor::controlAccentColor()
            .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
            .map(|c| {
                let byte = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
                [
                    byte(c.redComponent()),
                    byte(c.greenComponent()),
                    byte(c.blueComponent()),
                ]
            });
        let wide_color = MainThreadMarker::new()
            .and_then(NSScreen::mainScreen)
            .is_some_and(|s| s.canRepresentDisplayGamut(NSDisplayGamut::P3));
        let text_scale = NSUserDefaults::standardUserDefaults()
            .stringForKey(&NSString::from_str("ApplePreferredContentSizeCategoryName"))
            .and_then(|s| super::text_scale_from_content_size(&s.to_string()))
            .unwrap_or(1.0);
        SystemSettings {
            text_scale,
            more_contrast: workspace.accessibilityDisplayShouldIncreaseContrast(),
            reduce_transparency: workspace.accessibilityDisplayShouldReduceTransparency(),
            accent,
            wide_color,
            double_click_seconds: super::seconds_from_millis(
                NSEvent::doubleClickInterval() * 1000.0,
            ),
            ..SystemSettings::default()
        }
    }

    pub(super) fn watch(changed: Changed) {
        // The workspace says when an accessibility display option changes (contrast,
        // transparency), and the system's colours (the accent) are posted to the centre of the
        // process.
        let again = changed.clone();
        crate::power::observe(
            "NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification",
            move || again(),
        );
        crate::power::observe_default("NSSystemColorsDidChangeNotification", move || changed());
    }
}

#[cfg(target_os = "windows")]
mod imp {
    use std::sync::Mutex;

    use windows::Foundation::TypedEventHandler;
    use windows::UI::ViewManagement::{AccessibilitySettings, UIColorType, UISettings};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_GETWHEELSCROLLLINES, SystemParametersInfoW,
    };

    use super::{Changed, SystemSettings};

    /// The objects the notices come from, kept while the process runs.
    static WATCHED: Mutex<Option<(UISettings, AccessibilitySettings)>> = Mutex::new(None);

    pub(super) fn read() -> SystemSettings {
        let mut s = SystemSettings::default();
        if let Ok(ui) = UISettings::new() {
            if let Ok(scale) = ui.TextScaleFactor() {
                s.text_scale = scale as f32;
            }
            if let Ok(c) = ui.GetColorValue(UIColorType::Accent) {
                s.accent = Some([c.R, c.G, c.B]);
            }
            if let Ok(effects) = ui.AdvancedEffectsEnabled() {
                s.reduce_transparency = !effects;
            }
        }
        if let Ok(a) = AccessibilitySettings::new()
            && let Ok(high) = a.HighContrast()
        {
            s.more_contrast = high;
        }
        // SAFETY: a plain read of the system's double click time, and a call that writes one
        // `u32` through the pointer, which is to a live one.
        unsafe {
            s.double_click_seconds = super::seconds_from_millis(f64::from(GetDoubleClickTime()));
            let mut lines: u32 = 0;
            if SystemParametersInfoW(
                SPI_GETWHEELSCROLLLINES,
                0,
                (&mut lines as *mut u32).cast(),
                0,
            ) != 0
            {
                s.wheel_lines = Some(lines as f32).filter(|l| *l > 0.0);
            }
        }
        s
    }

    pub(super) fn watch(changed: Changed) {
        let (Ok(ui), Ok(access)) = (UISettings::new(), AccessibilitySettings::new()) else {
            return;
        };
        let handler = |changed: &Changed| {
            let changed = changed.clone();
            TypedEventHandler::<UISettings, windows::core::IInspectable>::new(move |_, _| {
                changed();
                Ok(())
            })
        };
        let _ = ui.ColorValuesChanged(&handler(&changed));
        let _ = ui.TextScaleFactorChanged(&handler(&changed));
        let _ = ui.AdvancedEffectsEnabledChanged(&handler(&changed));
        let again = changed.clone();
        let _ = access.HighContrastChanged(&TypedEventHandler::<
            AccessibilitySettings,
            windows::core::IInspectable,
        >::new(move |_, _| {
            again();
            Ok(())
        }));
        if let Ok(mut held) = WATCHED.lock() {
            *held = Some((ui, access));
        }
    }
}

#[cfg(desktop_unix)]
mod imp {
    use std::sync::Mutex;

    use zbus::blocking::{Connection, Proxy};
    use zbus::zvariant::{OwnedValue, Value};

    use super::{Changed, SystemSettings};

    const SERVICE: &str = "org.freedesktop.portal.Desktop";
    const PATH: &str = "/org/freedesktop/portal/desktop";
    const SETTINGS: &str = "org.freedesktop.portal.Settings";

    /// What the portal said last, kept by the thread that listens to it; `read` hands it out.
    static LATEST: Mutex<Option<SystemSettings>> = Mutex::new(None);

    /// The value of `key` in `namespace`, the variants around it taken off.
    fn value(proxy: &Proxy<'_>, namespace: &str, key: &str) -> Option<OwnedValue> {
        let v: OwnedValue = proxy.call("Read", &(namespace, key)).ok()?;
        let mut inner: Value<'_> = (*v).try_clone().ok()?;
        while let Value::Value(next) = inner {
            inner = *next;
        }
        OwnedValue::try_from(inner).ok()
    }

    fn number(v: &OwnedValue) -> Option<f64> {
        match &**v {
            Value::F64(x) => Some(*x),
            Value::U32(x) => Some(f64::from(*x)),
            Value::I32(x) => Some(f64::from(*x)),
            _ => None,
        }
    }

    fn take(proxy: &Proxy<'_>) -> SystemSettings {
        let mut s = SystemSettings::default();
        let get = |ns: &str, key: &str| value(proxy, ns, key);
        if let Some(scale) = get("org.gnome.desktop.interface", "text-scaling-factor")
            .as_ref()
            .and_then(number)
        {
            s.text_scale = scale as f32;
        }
        // 0 is no preference and 1 asks for more contrast.
        s.more_contrast = get("org.freedesktop.appearance", "contrast")
            .as_ref()
            .and_then(number)
            .is_some_and(|c| c == 1.0);
        if let Some(v) = get("org.freedesktop.appearance", "accent-color")
            && let Value::Structure(fields) = &*v
            && let [Value::F64(r), Value::F64(g), Value::F64(b)] = fields.fields()
        {
            s.accent = super::accent_from_portal((*r, *g, *b));
        }
        s.double_click_seconds = get("org.gnome.desktop.peripherals.mouse", "double-click")
            .as_ref()
            .and_then(number)
            .and_then(super::seconds_from_millis);
        s
    }

    pub(super) fn read() -> SystemSettings {
        LATEST.lock().ok().and_then(|l| *l).unwrap_or_default()
    }

    pub(super) fn watch(changed: Changed) {
        let _ = std::thread::Builder::new()
            .name("weft-settings".into())
            .spawn(move || {
                let Ok(connection) = Connection::session() else {
                    return;
                };
                let Ok(proxy) = Proxy::new(&connection, SERVICE, PATH, SETTINGS) else {
                    return;
                };
                let Ok(signals) = proxy.receive_signal("SettingChanged") else {
                    return;
                };
                let publish = |s: SystemSettings| {
                    if let Ok(mut latest) = LATEST.lock() {
                        *latest = Some(s);
                    }
                    changed();
                };
                publish(take(&proxy));
                for _ in signals {
                    publish(take(&proxy));
                }
            });
    }
}

#[cfg(mobile)]
mod imp {
    use super::{Changed, SystemSettings};

    pub(super) fn read() -> SystemSettings {
        crate::mobile::settings::read()
    }

    pub(super) fn watch(changed: Changed) {
        crate::mobile::settings::watch(changed);
    }
}

#[cfg(target_family = "wasm")]
mod imp {
    use super::{Changed, SystemSettings};
    use crate::web;

    pub(super) fn read() -> SystemSettings {
        web::media::settings()
    }

    pub(super) fn watch(_: Changed) {
        // The page's media queries have their own listeners (`web::media::watch`), which tell
        // the host of a change.
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn css_colours_give_their_first_three_numbers() {
        assert_eq!(parse_css_rgb("rgb(10, 132, 255)"), Some([10, 132, 255]));
        assert_eq!(
            parse_css_rgb("rgba(10 132 255 / 0.5)"),
            Some([10, 132, 255])
        );
        assert_eq!(parse_css_rgb(" rgb(0,0,0) "), Some([0, 0, 0]));
        assert_eq!(parse_css_rgb("rgb(999, -4, 12.6)"), Some([255, 0, 13]));
        assert_eq!(parse_css_rgb("AccentColor"), None);
        assert_eq!(parse_css_rgb("rgb(1, 2)"), None);
        assert_eq!(parse_css_rgb("rgb(a, b, c)"), None);
    }

    #[test]
    fn css_colours_handle_case_alpha_and_reject_non_finite_or_trailing_tokens() {
        assert_eq!(parse_css_rgb("RGB(10, 132, 255)"), Some([10, 132, 255]));
        assert_eq!(
            parse_css_rgb("RgBa(10 132 255 / 50%)"),
            Some([10, 132, 255])
        );
        assert_eq!(
            parse_css_rgb("rgba(10, 132, 255, 100%)"),
            Some([10, 132, 255])
        );
        assert_eq!(parse_css_rgb("rgb(NaN, 0, 0)"), None);
        assert_eq!(parse_css_rgb("rgb(0, inf, 0)"), None);
        assert_eq!(parse_css_rgb("rgb(0, 0, -inf)"), None);
        assert_eq!(parse_css_rgb("rgb(0, 0, infinity)"), None);
        assert_eq!(parse_css_rgb("rgba(10, 20, 30, NaN)"), None);
        assert_eq!(parse_css_rgb("rgba(10, 20, 30, inf%)"), None);
        assert_eq!(parse_css_rgb("rgba(10, 20, 30, bogus)"), None);
        assert_eq!(parse_css_rgb("rgba(10, 20, 30, 50%%)"), None);
        assert_eq!(parse_css_rgb("rgba(10, 20, 30, 0.5, extra)"), None);
        assert_eq!(parse_css_rgb("rgb(10, 20, 30, 40, 50)"), None);
        assert_eq!(parse_css_rgb("🔥"), None);
    }

    #[test]
    fn seconds_from_millis_rejects_underflow_and_overflow() {
        assert_eq!(seconds_from_millis(0.0), None);
        assert_eq!(seconds_from_millis(f64::NAN), None);
        assert_eq!(seconds_from_millis(f64::INFINITY), None);
        assert_eq!(seconds_from_millis(f64::NEG_INFINITY), None);
        assert_eq!(seconds_from_millis(1e-300), None);
        assert_eq!(seconds_from_millis(1e45), None);
        assert_eq!(seconds_from_millis(f64::MAX), None);
    }

    #[test]
    fn a_portal_accent_is_three_fractions_or_none() {
        assert_eq!(accent_from_portal((0.0, 0.5, 1.0)), Some([0, 128, 255]));
        assert_eq!(accent_from_portal((-1.0, 0.0, 0.0)), None);
        assert_eq!(accent_from_portal((0.0, 2.0, 0.0)), None);
    }

    #[test]
    fn what_the_system_reports_is_held_to_what_makes_sense() {
        let s = SystemSettings {
            text_scale: 9.0,
            double_click_seconds: Some(0.0),
            wheel_lines: Some(f32::NAN),
            ..SystemSettings::default()
        }
        .sanitised();
        assert_eq!(s.text_scale, TEXT_SCALE_RANGE.1);
        assert_eq!(s.double_click_seconds, None);
        assert_eq!(s.wheel_lines, None);
        let nan = SystemSettings {
            text_scale: f32::NAN,
            ..SystemSettings::default()
        }
        .sanitised();
        assert_eq!(nan.text_scale, 1.0);
        let small = SystemSettings {
            text_scale: 0.1,
            ..SystemSettings::default()
        }
        .sanitised();
        assert_eq!(small.text_scale, TEXT_SCALE_RANGE.0);
        assert_eq!(seconds_from_millis(400.0), Some(0.4));
        assert_eq!(seconds_from_millis(-1.0), None);
    }

    #[test]
    fn apple_content_size_categories_map_monotonically_to_text_scale() {
        let xs = text_scale_from_content_size("UICTContentSizeCategoryXS").unwrap();
        let l = text_scale_from_content_size("UICTContentSizeCategoryL").unwrap();
        let xl = text_scale_from_content_size("UICTContentSizeCategoryXL").unwrap();
        let ax = text_scale_from_content_size("UICTContentSizeCategoryAccessibilityXL").unwrap();
        assert!(xs < l && (l - 1.0).abs() < f32::EPSILON && l < xl && xl < ax);
        assert_eq!(text_scale_from_content_size("UnknownCategory"), None);
    }
}
