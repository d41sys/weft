//! Font discovery and resolution: the installed font files (and the one bundled), CSS family
//! lists to faces, a stable `FontKey` per face, and the fallback for characters a style's
//! families lack.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use fontdb::{Database, FaceInfo, Source, Style};
use rustybuzz::ttf_parser::{self, Tag};

use super::generics::{self, BUNDLED_FAMILY, Generic};
use crate::{FontKey, FontMetrics, TextStyle};

/// The font bundled with this crate: Inter (SIL Open Font License), Latin subset, variable
/// weight. It is what every generic name ends in, and all that `WEFT_FONTS=bundled` uses.
const BUNDLED: &[u8] = include_bytes!("../../fonts/Inter-subset.ttf");

/// Largest cache of resolved styles before it is dropped wholesale.
const RESOLVED_CAP: usize = 1024;

/// Largest cache of character fallbacks before it is dropped wholesale: room for the
/// characters of a long CJK document.
const FALLBACK_CAP: usize = 65_536;

/// Horizontal slope of synthetic oblique (fonts without a real italic).
pub(crate) const OBLIQUE_SKEW: f32 = 0.25;

const WGHT: Tag = Tag::from_bytes(b"wght");

type Data = Arc<dyn AsRef<[u8]> + Send + Sync>;

/// A HarfBuzz face and the bytes it reads.
struct Shaping {
    // Declared first, so that it is dropped before `_data`.
    face: rustybuzz::Face<'static>,
    _data: Data,
}

impl Shaping {
    fn open(data: &Data, index: u32, wght: Option<f32>) -> Option<Shaping> {
        let bytes: &[u8] = (**data).as_ref();
        // SAFETY: `bytes` points into the allocation `data` owns. The `Arc` is cloned into the
        // returned value and never replaced, so the allocation outlives and does not move under
        // the face, which is dropped before it.
        let bytes: &'static [u8] = unsafe { std::mem::transmute::<&[u8], &'static [u8]>(bytes) };
        let mut face = rustybuzz::Face::from_slice(bytes, index)?;
        if let Some(value) = wght {
            face.set_variations(&[rustybuzz::Variation { tag: WGHT, value }]);
        }
        Some(Shaping {
            face,
            _data: data.clone(),
        })
    }
}

/// Distances in font units, and the scale to pixels.
#[derive(Clone, Copy, Default)]
struct UnitMetrics {
    ascent: f32,
    descent: f32,
    leading: f32,
    x_height: f32,
    cap_height: f32,
    underline_offset: f32,
    underline_thickness: f32,
}

/// One face of one font file at one weight and slant.
pub(crate) struct Face {
    shaping: Shaping,
    data: Data,
    /// Offset of the face's table directory in `data`, for the rasterizer.
    swash_offset: u32,
    swash_key: swash::CacheKey,
    pub(crate) wght: Option<f32>,
    pub(crate) oblique: bool,
    pub(crate) color: bool,
    name: String,
    family: String,
    units_per_em: f32,
    /// The largest glyph edge in ems, from the font's bounding box; infinite when unknown.
    pub(crate) extent_em: f32,
    unit: UnitMetrics,
}

impl Face {
    pub(crate) fn hb(&self) -> &rustybuzz::Face<'static> {
        &self.shaping.face
    }

    pub(crate) fn units_per_em(&self) -> f32 {
        self.units_per_em
    }

    /// Whether the font maps `c` to a glyph.
    pub(crate) fn has(&self, c: char) -> bool {
        self.shaping.face.glyph_index(c).is_some()
    }

    /// The font for the rasterizer.
    pub(crate) fn swash(&self) -> swash::FontRef<'_> {
        swash::FontRef {
            data: (*self.data).as_ref(),
            offset: self.swash_offset,
            key: self.swash_key,
        }
    }

    /// Ascent, descent and leading in px at `size`, as the line box wants them.
    pub(crate) fn vertical(&self, size: f32) -> (f32, f32, f32) {
        let k = size / self.units_per_em;
        (
            self.unit.ascent * k,
            self.unit.descent * k,
            self.unit.leading * k,
        )
    }

    pub(crate) fn metrics(&self, size: f32) -> FontMetrics {
        let k = size / self.units_per_em;
        let u = &self.unit;
        FontMetrics {
            ascent: u.ascent * k,
            descent: u.descent * k,
            leading: u.leading * k,
            x_height: u.x_height * k,
            cap_height: u.cap_height * k,
            underline_offset: u.underline_offset * k,
            underline_thickness: u.underline_thickness * k,
        }
    }
}

/// Faces of one set of font files, by lower-cased family name.
struct Catalog {
    db: Database,
    by_family: HashMap<String, Vec<fontdb::ID>>,
}

impl Catalog {
    fn new(db: Database) -> Catalog {
        let mut by_family: HashMap<String, Vec<fontdb::ID>> = HashMap::new();
        for face in db.faces() {
            for (family, _) in &face.families {
                let ids = by_family.entry(family.to_lowercase()).or_default();
                if !ids.contains(&face.id) {
                    ids.push(face.id);
                }
            }
        }
        Catalog { db, by_family }
    }

    fn empty() -> Catalog {
        Catalog::new(Database::new())
    }

    /// The face of `family` (lower-cased) that is nearest the weight and slant asked for, by the
    /// order CSS gives: slant first, then weight, preferring the side the weight asks for.
    fn find(&self, family: &str, weight: u16, italic: bool) -> Option<&FaceInfo> {
        let ids = self.by_family.get(family)?;
        ids.iter()
            .filter_map(|id| self.db.face(*id))
            .min_by_key(|f| {
                let slant = match (italic, f.style) {
                    (true, Style::Italic) | (false, Style::Normal) => 0,
                    (true, Style::Oblique) => 1,
                    (false, Style::Oblique) => 2,
                    (true, Style::Normal) => 3,
                    (false, Style::Italic) => 3,
                };
                let w = f.weight.0;
                let wrong_side = if weight > 500 { w < weight } else { w > weight };
                let narrow = f.stretch != fontdb::Stretch::Normal;
                (
                    narrow,
                    slant,
                    u32::from(wrong_side) * 1000 + u32::from(w.abs_diff(weight)),
                    f.id,
                )
            })
    }

    fn families(&self) -> impl Iterator<Item = &str> {
        self.db
            .faces()
            .filter_map(|f| f.families.first())
            .map(|(name, _)| name.as_str())
    }
}

#[derive(PartialEq, Eq, Hash)]
struct FaceKey {
    /// 0 registered, 1 system, 2 bundled.
    set: u8,
    id: fontdb::ID,
    wght: Option<u32>,
    oblique: bool,
}

#[derive(PartialEq, Eq, Hash)]
struct ResolveKey {
    families: Arc<Vec<String>>,
    weight: u16,
    italic: bool,
}

#[derive(PartialEq, Eq, Hash)]
struct FallbackKey {
    c: char,
    weight: u16,
    italic: bool,
    emoji: bool,
}

pub(crate) struct Fonts {
    registered: Catalog,
    system: Arc<OnceLock<Catalog>>,
    bundled: Catalog,
    /// Only the bundled font and registered ones: the same on every machine.
    bundled_only: bool,
    faces: Vec<Face>,
    face_index: HashMap<FaceKey, u32>,
    /// Open font files by path, shared by the faces of a collection.
    files: HashMap<PathBuf, Data>,
    resolved: HashMap<ResolveKey, Arc<Vec<u32>>>,
    fallbacks: HashMap<FallbackKey, Option<u32>>,
}

/// Where Android keeps its font files: the system's, and the ones a vendor or an update adds.
#[cfg(target_os = "android")]
const ANDROID_FONT_DIRS: &[&str] = &[
    "/system/fonts",
    "/system/product/fonts",
    "/system_ext/fonts",
    "/product/fonts",
    "/vendor/fonts",
    "/data/fonts/files",
];

/// The font files installed on the system.
fn load_system() -> Catalog {
    let mut db = Database::new();
    db.load_system_fonts();
    // The window library's database knows no Android: the system's font files are these.
    #[cfg(target_os = "android")]
    for dir in ANDROID_FONT_DIRS {
        db.load_fonts_dir(dir);
    }
    Catalog::new(db)
}

fn normalize(name: &str) -> String {
    name.trim()
        .trim_matches(|c| c == '"' || c == '\'')
        .trim()
        .to_lowercase()
}

impl Fonts {
    pub(crate) fn new(bundled_only: bool) -> Fonts {
        let mut db = Database::new();
        db.load_font_data(BUNDLED.to_vec());
        let system = Arc::new(OnceLock::new());
        if !bundled_only {
            // Finding the installed fonts reads their files' headers (tens to hundreds of ms),
            // which would be in the first frame: it is done on another thread while the app
            // makes its window, and a frame that comes first waits for it, as it did.
            let found = Arc::clone(&system);
            let _ = std::thread::Builder::new()
                .name("weft-text-fonts".into())
                .spawn(move || {
                    found.get_or_init(load_system);
                });
        }
        Fonts {
            registered: Catalog::empty(),
            system,
            bundled: Catalog::new(db),
            bundled_only,
            faces: Vec::new(),
            face_index: HashMap::new(),
            files: HashMap::new(),
            resolved: HashMap::new(),
            fallbacks: HashMap::new(),
        }
    }

    /// The installed fonts, found the first time they are asked for.
    fn system(&self) -> &Catalog {
        let bundled_only = self.bundled_only;
        self.system.get_or_init(|| {
            if bundled_only {
                Catalog::empty()
            } else {
                load_system()
            }
        })
    }

    fn catalogs(&self) -> [&Catalog; 3] {
        [&self.registered, self.system(), &self.bundled]
    }

    pub(crate) fn len(&self) -> usize {
        self.faces.len()
    }

    pub(crate) fn face(&self, key: u32) -> &Face {
        &self.faces[key as usize]
    }

    pub(crate) fn name(&self, key: FontKey) -> Option<&str> {
        self.faces.get(key.0 as usize).map(|f| f.name.as_str())
    }

    pub(crate) fn family(&self, key: FontKey) -> Option<&str> {
        self.faces.get(key.0 as usize).map(|f| f.family.as_str())
    }

    pub(crate) fn trim(&mut self) {
        self.resolved.clear();
        self.fallbacks.clear();
    }

    /// Every family name installed or registered, sorted.
    pub(crate) fn families(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .catalogs()
            .iter()
            .flat_map(|c| c.families())
            .filter(|n| !n.starts_with('.'))
            .map(str::to_string)
            .collect();
        sort_and_dedup_families(&mut names);
        names
    }

    /// Makes the font's faces available under their own family names, ahead of the installed
    /// fonts; returns those names.
    pub(crate) fn register(&mut self, data: Vec<u8>) -> Result<Vec<String>, String> {
        if data.is_empty() {
            return Err("empty font data".to_string());
        }
        let mut db = std::mem::take(&mut self.registered.db);
        let before = db.len();
        let ids = db.load_font_source(Source::Binary(Arc::new(data)));
        if ids.is_empty() {
            self.registered = Catalog::new(db);
            return Err("not a font this engine can read (TTF, OTF or TTC)".to_string());
        }
        let mut families: Vec<String> = Vec::new();
        for id in &ids {
            if let Some(name) = db
                .face(*id)
                .and_then(|f| f.families.first())
                .map(|(n, _)| n.clone())
                && !families.contains(&name)
            {
                families.push(name);
            }
        }
        debug_assert!(db.len() > before);
        self.registered = Catalog::new(db);
        self.resolved.clear();
        self.fallbacks.clear();
        Ok(families)
    }

    /// The faces a style asks for, in the order of its families (a family that is not installed
    /// is skipped); never empty.
    pub(crate) fn resolve(&mut self, style: &TextStyle) -> Arc<Vec<u32>> {
        let key = ResolveKey {
            families: style.families.clone(),
            weight: style.weight,
            italic: style.italic,
        };
        if let Some(hit) = self.resolved.get(&key) {
            return hit.clone();
        }
        let mut chain: Vec<u32> = Vec::new();
        for family in style.families.iter() {
            if let Some(face) = self.family_face(&normalize(family), style.weight, style.italic)
                && !chain.contains(&face)
            {
                chain.push(face);
            }
        }
        if chain.is_empty() {
            let face = self
                .generic_face(Generic::System, style.weight, style.italic)
                .or_else(|| {
                    self.named_face(&BUNDLED_FAMILY.to_lowercase(), style.weight, style.italic)
                })
                .expect("the bundled font is always there");
            chain.push(face);
        }
        if self.resolved.len() >= RESOLVED_CAP {
            self.resolved.clear();
        }
        let chain = Arc::new(chain);
        self.resolved.insert(key, chain.clone());
        chain
    }

    /// A family name from a CSS list: a generic one, or the family of that name.
    fn family_face(&mut self, lc: &str, weight: u16, italic: bool) -> Option<u32> {
        match generics::generic(lc) {
            Some(g) => self.generic_face(g, weight, italic),
            None => self.named_face(lc, weight, italic),
        }
    }

    fn generic_face(&mut self, g: Generic, weight: u16, italic: bool) -> Option<u32> {
        let found = generics::candidates(g)
            .iter()
            .find_map(|name| self.named_face(&name.to_lowercase(), weight, italic));
        found.or_else(|| self.named_face(&BUNDLED_FAMILY.to_lowercase(), weight, italic))
    }

    /// The face of the installed (or registered) family `lc`.
    fn named_face(&mut self, lc: &str, weight: u16, italic: bool) -> Option<u32> {
        let found = self
            .catalogs()
            .iter()
            .enumerate()
            .find_map(|(set, c)| c.find(lc, weight, italic).map(|f| (set as u8, f.clone())))?;
        self.face_of(found.0, &found.1, weight, italic)
    }

    /// The key of `info` at the weight and slant asked for, made on first sight.
    fn face_of(&mut self, set: u8, info: &FaceInfo, weight: u16, italic: bool) -> Option<u32> {
        let data = self.data_of(&info.source)?;
        let probe = ttf_parser::Face::parse((*data).as_ref(), info.index).ok()?;
        let wght = probe
            .variation_axes()
            .into_iter()
            .find(|a| a.tag == WGHT)
            .map(|a| f32::from(weight).clamp(a.min_value, a.max_value).round());
        let oblique = italic && info.style == Style::Normal;
        let key = FaceKey {
            set,
            id: info.id,
            wght: wght.map(f32::to_bits),
            oblique,
        };
        if let Some(&i) = self.face_index.get(&key) {
            return Some(i);
        }
        let shaping = Shaping::open(&data, info.index, wght)?;
        let hb = &shaping.face;
        let upem = f32::from(hb.units_per_em() as u16).max(1.0);
        let glyph_top = |c: char| {
            hb.glyph_index(c)
                .and_then(|g| hb.glyph_bounding_box(g))
                .map(|r| f32::from(r.y_max))
        };
        let (underline_pos, underline_thickness) = hb
            .underline_metrics()
            .map_or((-0.1 * upem, 0.05 * upem), |m| {
                (f32::from(m.position), f32::from(m.thickness))
            });
        let unit = UnitMetrics {
            ascent: f32::from(hb.ascender()),
            descent: -f32::from(hb.descender()),
            leading: f32::from(hb.line_gap()),
            x_height: hb
                .x_height()
                .map(f32::from)
                .or_else(|| glyph_top('x'))
                .unwrap_or(0.5 * upem),
            cap_height: hb
                .capital_height()
                .map(f32::from)
                .or_else(|| glyph_top('H'))
                .unwrap_or(0.7 * upem),
            underline_offset: -underline_pos,
            underline_thickness,
        };
        let tables = hb.tables();
        let color = tables.colr.is_some()
            || tables.sbix.is_some()
            || tables.cbdt.is_some()
            || tables.svg.is_some();
        // The largest glyph edge in ems, from the font's bounding box (slanted when oblique);
        // infinite when the font gives no box, so the rasterizer measures every glyph.
        let bbox = hb.global_bounding_box();
        let (bw, bh) = (
            f32::from(bbox.x_max) - f32::from(bbox.x_min),
            f32::from(bbox.y_max) - f32::from(bbox.y_min),
        );
        let extent_em = if bw > 0.0 && bh > 0.0 {
            (bw + if oblique { OBLIQUE_SKEW * bh } else { 0.0 }).max(bh) / upem
        } else {
            f32::INFINITY
        };
        let swash_font = swash::FontRef::from_index((*data).as_ref(), info.index as usize)?;
        let name = info.post_script_name.clone();
        let family = info
            .families
            .first()
            .map(|(n, _)| n.clone())
            .unwrap_or_default();
        let index = self.faces.len() as u32;
        self.faces.push(Face {
            shaping,
            data: data.clone(),
            swash_offset: swash_font.offset,
            swash_key: swash_font.key,
            wght,
            oblique,
            color,
            name,
            family,
            units_per_em: upem,
            extent_em,
            unit,
        });
        self.face_index.insert(key, index);
        Some(index)
    }

    /// The bytes of a font file, mapped once and kept.
    fn data_of(&mut self, source: &Source) -> Option<Data> {
        match source {
            Source::Binary(data) => Some(data.clone()),
            Source::SharedFile(_, data) => Some(data.clone()),
            Source::File(path) => {
                if let Some(data) = self.files.get(path) {
                    return Some(data.clone());
                }
                let file = std::fs::File::open(path).ok()?;
                // SAFETY: the file is only read, and fonts are not rewritten while in use (the
                // same assumption every program that maps its fonts makes).
                let map = unsafe { memmap2::Mmap::map(&file) }.ok()?;
                let data: Data = Arc::new(map);
                self.files.insert(path.clone(), data.clone());
                Some(data)
            }
        }
    }

    /// A face that has a glyph for `c` and is not one of the style's: the first family of the
    /// system's list for the kind of character that has one, else any installed face. `emoji`
    /// asks for colour fonts first.
    pub(crate) fn fallback(
        &mut self,
        c: char,
        weight: u16,
        italic: bool,
        emoji: bool,
    ) -> Option<u32> {
        let key = FallbackKey {
            c,
            weight,
            italic,
            emoji,
        };
        if let Some(hit) = self.fallbacks.get(&key) {
            return *hit;
        }
        let mut found = None;
        let lists: [&[&str]; 2] = if emoji {
            [generics::candidates(Generic::Emoji), generics::FALLBACKS]
        } else {
            [generics::FALLBACKS, generics::candidates(Generic::Emoji)]
        };
        'lists: for list in lists {
            for name in list {
                if let Some(face) = self.named_face(&name.to_lowercase(), weight, italic)
                    && self.faces[face as usize].has(c)
                {
                    found = Some(face);
                    break 'lists;
                }
            }
        }
        if found.is_none() {
            found = self.scan_for(c, weight, italic);
        }
        if self.fallbacks.len() >= FALLBACK_CAP {
            self.fallbacks.clear();
        }
        self.fallbacks.insert(key, found);
        found
    }

    /// Any face of the installed fonts that has a glyph for `c`, families in alphabetical order.
    fn scan_for(&mut self, c: char, weight: u16, italic: bool) -> Option<u32> {
        let mut hit: Option<(u8, FaceInfo)> = None;
        'sets: for (set, catalog) in self.catalogs().into_iter().enumerate() {
            let mut families: Vec<&String> = catalog.by_family.keys().collect();
            families.sort();
            for family in families {
                if family.starts_with('.') || family.contains("last resort") {
                    continue;
                }
                let Some(info) = catalog.find(family, weight, italic) else {
                    continue;
                };
                let covers = catalog
                    .db
                    .with_face_data(info.id, |data, index| {
                        ttf_parser::Face::parse(data, index)
                            .is_ok_and(|f| f.glyph_index(c).is_some())
                    })
                    .unwrap_or(false);
                if covers {
                    hit = Some((set as u8, info.clone()));
                    break 'sets;
                }
            }
        }
        let (set, info) = hit?;
        self.face_of(set, &info, weight, italic)
    }
}

/// Sorts family names case-insensitively with an exact tie-breaker so `dedup` collapses all
/// exact duplicates even when case variants appear between them.
fn sort_and_dedup_families(names: &mut Vec<String>) {
    names.sort_by_cached_key(|n| (n.to_lowercase(), n.clone()));
    names.dedup();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sort_and_dedup_families_collapses_duplicates_across_case_variants() {
        let mut names = vec![
            "Arial".to_string(),
            "arial".to_string(),
            "Arial".to_string(),
            "beta".to_string(),
            "Beta".to_string(),
            "beta".to_string(),
        ];
        sort_and_dedup_families(&mut names);
        assert_eq!(names, ["Arial", "arial", "Beta", "beta"]);
    }

    #[test]
    fn families_deduplicates_across_registered_and_bundled_catalogs() {
        let mut fonts = Fonts::new(true);
        fonts.register(BUNDLED.to_vec()).unwrap();
        let names = fonts.families();
        assert_eq!(names, ["Inter"]);
    }

    #[test]
    fn fallbacks_cache_is_bounded() {
        let mut fonts = Fonts::new(true);
        let mut evicted = false;
        let mut prev_len = 0;

        for i in 0..(FALLBACK_CAP + 64) {
            let c = char::from_u32(0x1_0000 + i as u32).unwrap();
            let _ = fonts.fallback(c, 400, false, false);
            let len = fonts.fallbacks.len();
            assert!(
                len <= FALLBACK_CAP,
                "fallbacks exceeded FALLBACK_CAP ({FALLBACK_CAP}): {len}"
            );
            if len < prev_len {
                evicted = true;
            }
            prev_len = len;
        }
        assert!(
            evicted,
            "expected fallbacks cache to clear once it reached FALLBACK_CAP"
        );
    }
}
