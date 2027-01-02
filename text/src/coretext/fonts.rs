//! Font resolution: CSS family lists to `CTFont`, stable `FontKey`s per face,
//! per-size font caches and registered (in-memory) fonts.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::ptr;
use std::sync::Arc;

use foldhash::fast::RandomState;
use objc2_core_foundation::*;
use objc2_core_text::*;

use super::cf::{self, Dict};
use crate::{FontFeatures, FontKey, FontMetrics, Setting, TextStyle};

/// OpenType axis tags as the integers CoreText uses for variation identifiers.
const AXIS_WGHT: i64 = 0x7767_6874;
const AXIS_OPSZ: i64 = 0x6f70_737a;

/// AppKit `NSFontWeight*` values for CSS weights 100..=900.
const WEIGHT_ANCHORS: [f64; 9] = [-0.8, -0.6, -0.4, 0.0, 0.23, 0.3, 0.4, 0.56, 0.62];

/// Horizontal skew of synthetic oblique (fonts without a real italic).
const OBLIQUE_SKEW: f64 = 0.25;

/// Largest cache of resolved styles before it is dropped wholesale.
const RESOLVED_CAP: usize = 1024;

/// Largest cache of derived sizes per face before it is dropped wholesale.
const SIZES_CAP: usize = 128;

/// Smallest quantized font size (in 1/64 px) accepted by CoreText; strictly positive so
/// CoreText's `0.0` "keep current size" sentinel is never passed.
const MIN_SIZE_64: u32 = 1;

/// Largest quantized font size (in 1/64 px) accepted by CoreText (4096 px).
const MAX_SIZE_64: u32 = 4096 * 64;

const MIN_FONT_SIZE: f64 = MIN_SIZE_64 as f64 / 64.0;
const MAX_FONT_SIZE: f64 = MAX_SIZE_64 as f64 / 64.0;

fn ct_font_size(font: &CTFont) -> f64 {
    // SAFETY: `font` is a valid retained `CTFont`; `CTFontGetSize` is a read-only getter.
    unsafe { font.size() }
}

/// CoreText's `kCTFontWeightTrait` (-1..1) for a CSS weight, interpolating between the AppKit anchors.
pub(crate) fn ct_weight(css: u16) -> f64 {
    let w = (f64::from(css.clamp(100, 900)) - 100.0) / 100.0;
    let i = (w.floor() as usize).min(7);
    let t = w - i as f64;
    WEIGHT_ANCHORS[i] + (WEIGHT_ANCHORS[i + 1] - WEIGHT_ANCHORS[i]) * t
}

#[derive(Clone, Copy, PartialEq)]
enum Generic {
    System,
    Rounded,
    Serif,
    Mono,
}

impl Generic {
    /// `kCTFontUIFontDesignTrait` value, `None` for the default design.
    fn design(self) -> Option<&'static str> {
        match self {
            Generic::System => None,
            Generic::Rounded => Some("NSCTFontUIFontDesignRounded"),
            Generic::Serif => Some("NSCTFontUIFontDesignSerif"),
            Generic::Mono => Some("NSCTFontUIFontDesignMonospaced"),
        }
    }

    /// Family prefix CoreText reports when the design was honoured.
    fn family_prefix(self) -> &'static str {
        match self {
            Generic::System => ".AppleSystemUIFont",
            Generic::Rounded => ".AppleSystemUIFontRounded",
            Generic::Serif => ".AppleSystemUIFontSerif",
            Generic::Mono => ".AppleSystemUIFontMonospaced",
        }
    }
}

fn generic(lc: &str) -> Option<Generic> {
    Some(match lc {
        "system-ui" | "-apple-system" | "blinkmacsystemfont" | "ui-sans-serif" | "sans-serif"
        | "sf pro" | "sf pro text" | "sf pro display" | "san francisco" | ".sf ns" => {
            Generic::System
        }
        "ui-rounded" | "sf pro rounded" => Generic::Rounded,
        "serif" | "ui-serif" | "new york" => Generic::Serif,
        "monospace" | "ui-monospace" | "sf mono" => Generic::Mono,
        _ => return None,
    })
}

/// Installed families that stand in for the remaining CSS generic names.
fn alias(lc: &str) -> Option<&'static str> {
    Some(match lc {
        "cursive" => "Apple Chancery",
        "fantasy" => "Papyrus",
        "emoji" => "Apple Color Emoji",
        "math" => "STIX Two Math",
        _ => return None,
    })
}

fn normalize(name: &str) -> String {
    name.trim()
        .trim_matches(|c| c == '"' || c == '\'')
        .trim()
        .to_lowercase()
}

/// A resolved font face: the first CTFont seen for it plus what is needed to
/// recreate it at other sizes with the same variation settings.
struct Face {
    base: CFRetained<CTFont>,
    /// Variation (including optical size) to pin when resizing; `None` for static fonts.
    pin: Option<CFRetained<CTFontDescriptor>>,
    name: String,
    family: String,
    color: bool,
    /// Fonts derived from `base`, by size in 1/64 px.
    sizes: HashMap<u32, CFRetained<CTFont>>,
}

/// A font added by `register_font`.
struct Registered {
    family: String,
    family_lc: String,
    descriptor: CFRetained<CTFontDescriptor>,
    weight: f64,
    italic: bool,
    wght: Option<(f64, f64)>,
}

#[derive(PartialEq, Eq, Hash)]
struct ResolveKey {
    families: Arc<Vec<String>>,
    size: u32,
    weight: u16,
    italic: bool,
    features: FontFeatures,
}

pub(crate) struct Fonts {
    faces: Vec<Face>,
    face_index: HashMap<String, u32>,
    /// The font of a style, and its metrics, which each layout asks for.
    resolved: HashMap<ResolveKey, (CFRetained<CTFont>, FontMetrics), RandomState>,
    registered: Vec<Registered>,
    /// Lower-cased family name to whether CoreText has it installed.
    installed: HashMap<String, bool>,
}

impl Fonts {
    pub(crate) fn new() -> Fonts {
        Fonts {
            faces: Vec::new(),
            face_index: HashMap::new(),
            resolved: HashMap::default(),
            registered: Vec::new(),
            installed: HashMap::new(),
        }
    }

    /// The CTFont for a style: the first available family, with the rest of the
    /// list as its cascade so per-character fallback follows CSS order.
    pub(crate) fn resolve(&mut self, style: &TextStyle) -> CFRetained<CTFont> {
        self.entry(style).0.clone()
    }

    /// The metrics of the CTFont for a style.
    pub(crate) fn metrics(&mut self, style: &TextStyle) -> FontMetrics {
        self.entry(style).1
    }

    fn entry(&mut self, style: &TextStyle) -> &(CFRetained<CTFont>, FontMetrics) {
        let key = ResolveKey {
            families: style.families.clone(),
            size: style.size.to_bits(),
            weight: style.weight,
            italic: style.italic,
            features: style.features,
        };
        if self.resolved.contains_key(&key) {
            return &self.resolved[&key];
        }
        let size = if style.size.is_finite() && style.size > 0.0 {
            f64::from(style.size).clamp(MIN_FONT_SIZE, MAX_FONT_SIZE)
        } else {
            MIN_FONT_SIZE
        };
        let mut found: Vec<CFRetained<CTFont>> = Vec::new();
        for family in style.families.iter() {
            if let Some(font) = self.family_font(family, style.weight, style.italic, size) {
                found.push(font);
            }
        }
        if found.is_empty() {
            found.push(
                system_font(Generic::System, style.weight, style.italic, size).unwrap_or_else(
                    || {
                        // SAFETY: fallback to Helvetica with null matrix; `size` is finite > 0.
                        unsafe {
                            CTFont::with_name(&CFString::from_str("Helvetica"), size, ptr::null())
                        }
                    },
                ),
            );
        }
        let mut font = found.remove(0);
        let mut extra: Vec<(&CFString, CFRetained<CFType>)> = Vec::new();
        if !found.is_empty() {
            let descriptors: Vec<CFRetained<CTFontDescriptor>> = found
                .iter()
                .map(|f| {
                    // SAFETY: `f` is a valid retained `CTFont`.
                    unsafe { f.font_descriptor() }
                })
                .collect();
            let cascade = CFArray::from_retained_objects(&descriptors);
            // SAFETY: `kCTFontCascadeListAttribute` is an immutable CoreText static.
            extra.push((
                unsafe { kCTFontCascadeListAttribute },
                cf::retained_type(&*cascade),
            ));
        }
        if !style.features.is_none() {
            // Letter spacing turns ligatures off with the string's own attribute, so the font
            // is asked for what the style says, spaced or not.
            // SAFETY: `kCTFontFeatureSettingsAttribute` is an immutable CoreText static.
            extra.push((
                unsafe { kCTFontFeatureSettingsAttribute },
                cf::retained_type(&*feature_settings(&style.features.settings(false))),
            ));
        }
        if !extra.is_empty() {
            let entries: Vec<(&CFString, &CFType)> =
                extra.iter().map(|(k, v)| (*k, &**v)).collect();
            let attrs = cf::dict(&entries);
            // SAFETY: `attrs` holds valid CoreText font descriptor attributes; `size` is > 0
            // and null matrix uses identity.
            font = unsafe {
                let desc = CTFontDescriptor::with_attributes(attrs.as_ref());
                font.copy_with_attributes(size, ptr::null(), Some(&desc))
            };
        }
        if self.resolved.len() >= RESOLVED_CAP {
            self.resolved.clear();
        }
        // SAFETY: plain getters on a live CTFont.
        let metrics = unsafe {
            FontMetrics {
                ascent: font.ascent() as f32,
                descent: font.descent() as f32,
                leading: font.leading() as f32,
                x_height: font.x_height() as f32,
                cap_height: font.cap_height() as f32,
                underline_offset: -font.underline_position() as f32,
                underline_thickness: font.underline_thickness() as f32,
            }
        };
        self.resolved.entry(key).or_insert((font, metrics))
    }

    /// Resolves one CSS family name (generic or concrete) to a font, or `None`.
    fn family_font(
        &mut self,
        family: &str,
        weight: u16,
        italic: bool,
        size: f64,
    ) -> Option<CFRetained<CTFont>> {
        let lc = normalize(family);
        if lc.is_empty() {
            return None;
        }
        if let Some(g) = generic(&lc) {
            if let Some(font) = system_font(g, weight, italic, size) {
                return Some(font);
            }
            return match g {
                Generic::Serif => self.named_font("Times", "times", weight, italic, size),
                _ => None,
            };
        }
        let (name, lc) = match alias(&lc) {
            Some(real) => (real.to_string(), real.to_lowercase()),
            None => (
                family
                    .trim()
                    .trim_matches(|c| c == '"' || c == '\'')
                    .trim()
                    .to_string(),
                lc,
            ),
        };
        self.named_font(&name, &lc, weight, italic, size)
    }

    fn named_font(
        &mut self,
        name: &str,
        lc: &str,
        weight: u16,
        italic: bool,
        size: f64,
    ) -> Option<CFRetained<CTFont>> {
        if let Some(font) = self.registered_font(lc, weight, italic, size) {
            return Some(font);
        }
        let family = CFString::from_str(name);
        let installed = *self.installed.entry(lc.to_string()).or_insert_with(|| {
            // SAFETY: `kCTFontFamilyNameAttribute` is an immutable CoreText static and `attrs`
            // holds valid descriptor attributes.
            unsafe {
                let attrs = cf::dict(&[(kCTFontFamilyNameAttribute, family.as_ref())]);
                let desc = CTFontDescriptor::with_attributes(attrs.as_ref());
                desc.matching_font_descriptor(None).is_some()
            }
        });
        if !installed {
            return None;
        }
        let weight_trait = CFNumber::new_f64(ct_weight(weight));
        let italic_trait = CFNumber::new_i32(CTFontSymbolicTraits::TraitItalic.0 as i32);
        // SAFETY: CoreText attribute keys are immutable framework statics; `attrs` holds valid
        // family and trait entries and `size` is finite > 0 with null identity matrix.
        let mut font = unsafe {
            let mut traits: Vec<(&CFString, &CFType)> =
                vec![(kCTFontWeightTrait, weight_trait.as_ref())];
            if italic {
                traits.push((kCTFontSymbolicTrait, italic_trait.as_ref()));
            }
            let traits = cf::dict(&traits);
            let attrs = cf::dict(&[
                (kCTFontFamilyNameAttribute, family.as_ref()),
                (kCTFontTraitsAttribute, traits.as_ref()),
            ]);
            let desc = CTFontDescriptor::with_attributes(attrs.as_ref());
            CTFont::with_font_descriptor(&desc, size, ptr::null())
        };
        font = with_wght(font, size, weight);
        if italic && !has_italic(&font) {
            font = oblique(&font, size);
        }
        Some(font)
    }

    /// The closest registered face of `lc`, set to `weight` when it is variable.
    fn registered_font(
        &self,
        lc: &str,
        weight: u16,
        italic: bool,
        size: f64,
    ) -> Option<CFRetained<CTFont>> {
        let want = ct_weight(weight);
        let best = self
            .registered
            .iter()
            .filter(|r| r.family_lc == lc)
            .min_by(|a, b| {
                let score = |r: &Registered| {
                    let w = if r.wght.is_some() {
                        0.0
                    } else {
                        (r.weight - want).abs()
                    };
                    w + if r.italic == italic { 0.0 } else { 2.0 }
                };
                score(a).total_cmp(&score(b))
            })?;
        // SAFETY: `best.descriptor` is a valid retained `CTFontDescriptor` and null matrix is identity.
        let mut font = unsafe { CTFont::with_font_descriptor(&best.descriptor, size, ptr::null()) };
        font = with_wght(font, size, weight);
        if italic && !best.italic {
            font = oblique(&font, size);
        }
        Some(font)
    }

    /// The stable key of the face `font` belongs to, registering it on first sight.
    pub(crate) fn key_for(&mut self, font: &CTFont) -> FontKey {
        let id = face_id(font);
        if let Some(&i) = self.face_index.get(&id) {
            return FontKey(i);
        }
        // SAFETY: `font` is a valid retained `CTFont`.
        let variation = unsafe { font.variation() }
            .map(cf::number_keyed)
            .filter(|v| !v.is_empty());
        let pin = variation.map(|var| {
            let (keys, values) = var.to_vecs();
            let opsz = keys.iter().zip(values.iter()).find_map(|(k, v)| {
                (k.as_i64() == Some(AXIS_OPSZ))
                    .then(|| v.as_f64())
                    .flatten()
            });
            let optical = opsz.map(CFNumber::new_f64);
            // SAFETY: CoreText variation/optical-size keys are immutable framework statics and
            // `attrs` holds valid CoreText attribute values.
            unsafe {
                let mut entries: Vec<(&CFString, &CFType)> =
                    vec![(kCTFontVariationAttribute, var.as_ref())];
                if let Some(o) = &optical {
                    entries.push((kCTFontOpticalSizeAttribute, o.as_ref()));
                }
                let attrs = cf::dict(&entries);
                CTFontDescriptor::with_attributes(attrs.as_ref())
            }
        });
        let index = self.faces.len() as u32;
        // SAFETY: `font` is a valid retained `CTFont`; name and trait queries are read-only.
        let (name, family, color) = unsafe {
            (
                font.post_script_name().to_string(),
                font.family_name().to_string(),
                font.symbolic_traits()
                    .contains(CTFontSymbolicTraits::TraitColorGlyphs),
            )
        };
        self.faces.push(Face {
            base: font.retain(),
            pin,
            name,
            family,
            color,
            sizes: HashMap::new(),
        });
        self.face_index.insert(id, index);
        FontKey(index)
    }

    /// The face at `size` px (variation and optical size as first laid out).
    pub(crate) fn face_font(&mut self, key: FontKey, size: f64) -> Option<CFRetained<CTFont>> {
        if !size.is_finite() || size <= 0.0 {
            return None;
        }
        let face = self.faces.get_mut(key.0 as usize)?;
        let q = (size * 64.0)
            .round()
            .clamp(f64::from(MIN_SIZE_64), f64::from(MAX_SIZE_64)) as u32;
        if (ct_font_size(&face.base) * 64.0).round() as u32 == q {
            return Some(face.base.clone());
        }
        if let Some(font) = face.sizes.get(&q) {
            return Some(font.clone());
        }
        // SAFETY: `face.base` and optional `face.pin` are valid retained CoreText objects;
        // `q >= MIN_SIZE_64` ensures the size is strictly positive (never CoreText's `0.0`
        // "keep base size" sentinel).
        let font = unsafe {
            face.base
                .copy_with_attributes(f64::from(q) / 64.0, ptr::null(), face.pin.as_deref())
        };
        if face.sizes.len() >= SIZES_CAP {
            face.sizes.clear();
        }
        face.sizes.insert(q, font.clone());
        Some(font)
    }

    pub(crate) fn face_name(&self, key: FontKey) -> Option<&str> {
        self.faces.get(key.0 as usize).map(|f| f.name.as_str())
    }

    pub(crate) fn face_family(&self, key: FontKey) -> Option<&str> {
        self.faces.get(key.0 as usize).map(|f| f.family.as_str())
    }

    pub(crate) fn face_is_color(&self, key: FontKey) -> bool {
        self.faces.get(key.0 as usize).is_some_and(|f| f.color)
    }

    /// Drops derived fonts; faces keep their keys.
    pub(crate) fn trim(&mut self) {
        self.resolved.clear();
        for face in &mut self.faces {
            face.sizes.clear();
        }
    }

    /// Registers font data for this process; returns the new family names.
    pub(crate) fn register(&mut self, data: &[u8]) -> Result<Vec<String>, String> {
        if data.is_empty() {
            return Err("empty font data".to_string());
        }
        let cf_data = CFData::from_bytes(data);
        // SAFETY: `cf_data` is a live `CFData` containing non-empty font bytes.
        let descriptors = cf::typed_array::<CTFontDescriptor>(unsafe {
            CTFontManagerCreateFontDescriptorsFromData(&cf_data)
        });
        if descriptors.is_empty() {
            return Err(
                "CoreText cannot read this font (not TTF, OTF, TTC, WOFF or WOFF2)".to_string(),
            );
        }
        let mut families: Vec<String> = Vec::new();
        let mut added: Vec<Registered> = Vec::new();
        for descriptor in descriptors.iter() {
            // SAFETY: `descriptor` is a live `CTFontDescriptor` returned by CoreText; all
            // attribute key globals are immutable framework statics.
            let (font, wanted, got, family, weight, italic) = unsafe {
                let font = CTFont::with_font_descriptor(&descriptor, 16.0, ptr::null());
                let wanted = descriptor
                    .attribute(kCTFontNameAttribute)
                    .and_then(|v| v.downcast::<CFString>().ok())
                    .map(|s| s.to_string());
                let got = font.post_script_name().to_string();
                let family = descriptor
                    .attribute(kCTFontFamilyNameAttribute)
                    .and_then(|v| v.downcast::<CFString>().ok())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| font.family_name().to_string());
                let traits = cf::string_keyed(font.traits());
                let weight = traits
                    .get(kCTFontWeightTrait)
                    .and_then(cf::as_f64)
                    .unwrap_or(0.0);
                let italic = font
                    .symbolic_traits()
                    .contains(CTFontSymbolicTraits::TraitItalic);
                (font, wanted, got, family, weight, italic)
            };
            if wanted.as_deref().is_some_and(|w| w != got) {
                return Err(format!(
                    "CoreText could not instantiate the font {}",
                    wanted.unwrap_or_default()
                ));
            }
            if !families.contains(&family) {
                families.push(family.clone());
            }
            added.push(Registered {
                family: family.clone(),
                family_lc: family.to_lowercase(),
                descriptor: descriptor.clone(),
                weight,
                italic,
                wght: wght_axis(&font),
            });
        }
        let array = CFArray::<CTFontDescriptor>::from_retained_objects(
            &added
                .iter()
                .map(|r| r.descriptor.clone())
                .collect::<Vec<_>>(),
        );
        // SAFETY: `array` contains valid retained `CTFontDescriptor`s; `None` skips error callback.
        unsafe {
            CTFontManagerRegisterFontDescriptors(
                array.as_ref(),
                CTFontManagerScope::Process,
                true,
                None,
            )
        };
        for family in &families {
            self.installed.remove(&family.to_lowercase());
        }
        self.registered.extend(added);
        self.resolved.clear();
        // A font may have the name of one seen before and number its glyphs differently. The
        // faces stay, so the keys given out still name theirs.
        self.face_index.clear();
        Ok(families)
    }

    pub(crate) fn registered_families(&self) -> impl Iterator<Item = &str> {
        self.registered.iter().map(|r| r.family.as_str())
    }
}

/// Identity of a face: PostScript name, variation settings and any synthetic skew.
fn face_id(font: &CTFont) -> String {
    // SAFETY: `font` is a valid retained `CTFont`; getters are read-only.
    let (mut id, variation, m) = unsafe {
        (
            font.post_script_name().to_string(),
            font.variation().map(cf::number_keyed),
            font.matrix(),
        )
    };
    if let Some(var) = variation {
        let (keys, values) = var.to_vecs();
        let mut axes: Vec<(i64, f64)> = keys
            .iter()
            .zip(values.iter())
            .filter_map(|(k, v)| Some((k.as_i64()?, v.as_f64()?)))
            .collect();
        axes.sort_by_key(|a| a.0);
        for (axis, value) in axes {
            let _ = write!(id, "|{axis}={value:.2}");
        }
    }
    if m.a != 1.0 || m.b != 0.0 || m.c != 0.0 || m.d != 1.0 {
        let _ = write!(id, "|m{:.3},{:.3},{:.3},{:.3}", m.a, m.b, m.c, m.d);
    }
    id
}

/// The weight axis `(min, max)` of a variable font.
fn wght_axis(font: &CTFont) -> Option<(f64, f64)> {
    // SAFETY: `font` is a valid retained `CTFont`; variation axis keys are immutable statics.
    let (axes, k_id, k_min, k_max) = unsafe {
        (
            cf::typed_array::<Dict>(font.variation_axes()?),
            kCTFontVariationAxisIdentifierKey,
            kCTFontVariationAxisMinimumValueKey,
            kCTFontVariationAxisMaximumValueKey,
        )
    };
    axes.iter().find_map(|axis| {
        let id = axis.get(k_id).and_then(|v| v.downcast::<CFNumber>().ok())?;
        if id.as_i64()? != AXIS_WGHT {
            return None;
        }
        let min = axis.get(k_min).and_then(cf::as_f64)?;
        let max = axis.get(k_max).and_then(cf::as_f64)?;
        Some((min, max))
    })
}

/// Pins the `wght` axis of a variable font to the CSS weight (clamped to the axis range).
fn with_wght(font: CFRetained<CTFont>, size: f64, css_weight: u16) -> CFRetained<CTFont> {
    let Some((min, max)) = wght_axis(&font) else {
        return font;
    };
    let target = f64::from(css_weight).clamp(min, max);
    // SAFETY: `font` is a valid retained `CTFont`.
    let current = unsafe { font.variation() }
        .map(cf::number_keyed)
        .and_then(|var| {
            let (keys, values) = var.to_vecs();
            keys.iter().zip(values.iter()).find_map(|(k, v)| {
                (k.as_i64() == Some(AXIS_WGHT))
                    .then(|| v.as_f64())
                    .flatten()
            })
        });
    if current.is_some_and(|c| (c - target).abs() < 0.01) {
        return font;
    }
    let var = cf::number_dict(&[(AXIS_WGHT, target)]);
    // SAFETY: `kCTFontVariationAttribute` is an immutable CoreText static and `var` is valid.
    unsafe {
        let attrs = cf::dict(&[(kCTFontVariationAttribute, var.as_ref())]);
        let desc = CTFontDescriptor::with_attributes(attrs.as_ref());
        font.copy_with_attributes(size, ptr::null(), Some(&desc))
    }
}

fn has_italic(font: &CTFont) -> bool {
    // SAFETY: `font` is a valid retained `CTFont`.
    unsafe { font.symbolic_traits() }.contains(CTFontSymbolicTraits::TraitItalic)
}

/// Synthetic oblique for fonts that have no italic face.
fn oblique(font: &CTFont, size: f64) -> CFRetained<CTFont> {
    let skew = CGAffineTransform {
        a: 1.0,
        b: 0.0,
        c: OBLIQUE_SKEW,
        d: 1.0,
        tx: 0.0,
        ty: 0.0,
    };
    // SAFETY: `font` is a valid retained `CTFont` and `skew` is a live stack affine transform.
    unsafe { font.copy_with_attributes(size, &skew, None) }
}

/// The system UI font in a design, at a CSS weight and slant.
fn system_font(g: Generic, weight: u16, italic: bool, size: f64) -> Option<CFRetained<CTFont>> {
    let weight_trait = CFNumber::new_f64(ct_weight(weight));
    let design = g.design().map(CFString::from_static_str);
    let design_key = CFString::from_static_str("NSCTFontUIFontDesignTrait");
    // SAFETY: all CoreText UI font constructors, copy helpers, and static attribute keys are
    // invoked with valid retained CoreFoundation objects and non-zero finite `size`.
    unsafe {
        let base = CTFont::new_ui_font_for_language(CTFontUIFontType::System, size, None)?;
        let mut traits: Vec<(&CFString, &CFType)> =
            vec![(kCTFontWeightTrait, weight_trait.as_ref())];
        if let Some(d) = &design {
            traits.push((&design_key, d.as_ref()));
        }
        let traits = cf::dict(&traits);
        let attrs = cf::dict(&[(kCTFontTraitsAttribute, traits.as_ref())]);
        let desc = CTFontDescriptor::with_attributes(attrs.as_ref());
        let mut font = base.copy_with_attributes(size, ptr::null(), Some(&desc));
        if !font
            .family_name()
            .to_string()
            .starts_with(g.family_prefix())
        {
            if g != Generic::Mono {
                return None;
            }
            let fixed =
                CTFont::new_ui_font_for_language(CTFontUIFontType::UserFixedPitch, size, None)?;
            let weight_only = cf::dict(&[(kCTFontWeightTrait, weight_trait.as_ref())]);
            let plain = cf::dict(&[(kCTFontTraitsAttribute, weight_only.as_ref())]);
            let plain = CTFontDescriptor::with_attributes(plain.as_ref());
            font = fixed.copy_with_attributes(size, ptr::null(), Some(&plain));
        }
        if italic {
            let real = font.copy_with_symbolic_traits(
                size,
                ptr::null(),
                CTFontSymbolicTraits::TraitItalic,
                CTFontSymbolicTraits::TraitItalic,
            );
            font = match real {
                Some(i) if has_italic(&i) => i,
                _ => oblique(&font, size),
            };
        }
        Some(font)
    }
}

/// Feature settings as CoreText takes them: for each, the AAT type and selector when it has
/// one, and the OpenType tag and value, so that a font of either kind answers.
fn feature_settings(settings: &[Setting]) -> CFRetained<CFArray<Dict>> {
    // SAFETY: CoreText feature setting key globals are immutable framework statics.
    let (k_type, k_sel, k_ot_tag, k_ot_val) = unsafe {
        (
            kCTFontFeatureTypeIdentifierKey,
            kCTFontFeatureSelectorIdentifierKey,
            kCTFontOpenTypeFeatureTag,
            kCTFontOpenTypeFeatureValue,
        )
    };
    let mut dicts: Vec<CFRetained<Dict>> = Vec::new();
    for s in settings {
        if let Some((kind, selector)) = s.aat {
            let kind = CFNumber::new_i32(kind);
            let selector = CFNumber::new_i32(selector);
            dicts.push(cf::dict(&[
                (k_type, kind.as_ref()),
                (k_sel, selector.as_ref()),
            ]));
        }
        let tag = CFString::from_str(std::str::from_utf8(&s.tag).expect("feature tags are ASCII"));
        let value = CFNumber::new_i32(s.value as i32);
        dicts.push(cf::dict(&[
            (k_ot_tag, tag.as_ref()),
            (k_ot_val, value.as_ref()),
        ]));
    }
    CFArray::from_retained_objects(&dicts)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_face(fonts: &mut Fonts, size: f32) -> FontKey {
        let style = TextStyle {
            size,
            ..TextStyle::default()
        };
        let font = fonts.resolve(&style);
        fonts.key_for(&font)
    }

    #[test]
    fn face_font_rejects_non_finite_and_non_positive_sizes() {
        let mut fonts = Fonts::new();
        let key = base_face(&mut fonts, 16.0);
        for bad in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(
                fonts.face_font(key, bad).is_none(),
                "expected None for size={bad}"
            );
        }
    }

    #[test]
    fn face_font_sub_quantum_size_never_triggers_zero_sentinel() {
        let mut fonts = Fonts::new();
        let key = base_face(&mut fonts, 16.0);

        let tiny = fonts
            .face_font(key, 0.005)
            .expect("positive sub-quantum size derives a tiny font");
        let tiny_px = ct_font_size(&tiny);
        assert!(
            (tiny_px - MIN_FONT_SIZE).abs() < 1e-6,
            "expected {MIN_FONT_SIZE} px, got {tiny_px} px (must not fall back to 16 px base)"
        );

        let huge = fonts
            .face_font(key, 100_000.0)
            .expect("oversized request clamps to MAX_FONT_SIZE");
        assert!((ct_font_size(&huge) - MAX_FONT_SIZE).abs() < 1e-6);
    }

    #[test]
    fn resolve_clamps_extreme_and_non_finite_sizes() {
        let mut fonts = Fonts::new();
        for bad in [0.0_f32, -8.0, f32::NAN, f32::INFINITY, 0.001] {
            let font = fonts.resolve(&TextStyle {
                size: bad,
                ..TextStyle::default()
            });
            assert!((ct_font_size(&font) - MIN_FONT_SIZE).abs() < 1e-6);
        }
        let huge = fonts.resolve(&TextStyle {
            size: 100_000.0,
            ..TextStyle::default()
        });
        assert!((ct_font_size(&huge) - MAX_FONT_SIZE).abs() < 1e-6);
    }

    #[test]
    fn face_sizes_cache_is_bounded_during_smooth_zoom() {
        let mut fonts = Fonts::new();
        let key = base_face(&mut fonts, 16.0);
        let mut evicted = false;
        let mut prev_len = 0;

        for i in 0..(SIZES_CAP + 40) {
            let size = 8.0 + (i as f64) * 0.25;
            assert!(fonts.face_font(key, size).is_some());
            let len = fonts.faces[key.0 as usize].sizes.len();
            assert!(
                len <= SIZES_CAP,
                "face.sizes exceeded SIZES_CAP ({SIZES_CAP}): {len}"
            );
            if len < prev_len {
                evicted = true;
            }
            prev_len = len;
        }
        assert!(
            evicted,
            "expected face.sizes to clear once it reached SIZES_CAP"
        );
    }
}
