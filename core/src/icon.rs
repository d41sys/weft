//! Icons: vector pictures drawn at the exact device size and tinted with the text colour.
//!
//! An [`Icon`] is SVG source parsed once. The element, `icon(source)`, is a square box; when
//! it is drawn the icon is rasterised to a bitmap of exactly the box's size in device pixels,
//! placed on the pixel grid, so a stroke that sits on the grid in the drawing sits on it on the
//! screen. The bitmap holds coverage only and the colour is applied when it is drawn, so a
//! change of colour (hover, a theme switch, an animated colour) never rasterises again. Bitmaps
//! are kept by icon and device size, up to a byte budget; the least recently used go first.
//! [`IconEl::original_colors`] draws the SVG's own colours instead (such a bitmap has no tint).
//!
//! A built-in set of icons from [Lucide](https://lucide.dev) (ISC license), drawn on a 24 by 24
//! grid with 1.75 px strokes and round caps/joins, is [`Builtin`].

use std::collections::HashMap;
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock};

use resvg::{tiny_skia, usvg};
use weft_base::{Color, Radii, Rect};
use weft_gfx::{Cmd, ImageData};

use crate::cx::Cx;
use crate::el::{El, Key, Role, el};

/// The size of an icon (logical px) when nothing says otherwise: the default text size.
const DEFAULT_SIZE: f32 = 14.0;
/// The largest icon box, logical px.
const MAX_SIZE: f32 = 1024.0;
/// The most device pixels a bitmap has on a side; a larger box is drawn from a bitmap of this
/// size, stretched.
const MAX_RASTER: u32 = 1024;
/// Bytes of bitmaps kept; the least recently used are dropped past it (one bitmap is always kept).
const BUDGET: usize = 4 << 20;
/// SVG source longer than this, in bytes, is refused.
const MAX_SOURCE: usize = 128 << 10;
/// Elements nested deeper than this are refused.
const MAX_NESTING: usize = 48;
/// Largest permitted `<use>` reference count before parsing (blocks exponential `<use>` bombs).
const MAX_USE_ELEMENTS: usize = 256;
/// Largest permitted expanded usvg node count.
const MAX_TREE_NODES: usize = 4_096;
/// Largest permitted intrinsic SVG viewBox/document side.
const MAX_VIEWBOX_SIDE: f32 = 16_384.0;

/// Why an SVG was not made into an icon.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IconError(String);

impl fmt::Display for IconError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for IconError {}

struct Inner {
    id: u64,
    name: String,
    tree: usvg::Tree,
    /// The drawing points a way (an arrow, a chevron): it is turned about in a box laid out
    /// right to left.
    mirror: bool,
}

/// A vector picture made from SVG source. Cloning shares it; the SVG is parsed once, when the
/// icon is made. Text and raster images inside the SVG are not drawn, and nothing outside the
/// source is read.
#[derive(Clone)]
pub struct Icon(Arc<Inner>);

impl PartialEq for Icon {
    fn eq(&self, other: &Self) -> bool {
        self.0.id == other.0.id
    }
}

impl fmt::Debug for Icon {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Icon")
            .field("name", &self.0.name)
            .field("id", &self.0.id)
            .finish()
    }
}

impl Icon {
    /// Parses `svg`. `name` is what the icon is called in messages. An error, not a panic,
    /// when the SVG is malformed, too long (128 KiB), nested too deep or has no size.
    pub fn from_svg(name: &str, svg: &str) -> Result<Icon, IconError> {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let fail = |why: String| IconError(format!("icon `{name}`: {why}"));
        if svg.len() > MAX_SOURCE {
            return Err(fail(format!(
                "the SVG is {} bytes; the limit is {MAX_SOURCE}",
                svg.len()
            )));
        }
        if contains_ascii_case_insensitive(svg.as_bytes(), b"<!entity") {
            return Err(fail("XML entity declarations are not permitted".into()));
        }
        if count_use_elements(svg.as_bytes()) > MAX_USE_ELEMENTS {
            return Err(fail(format!(
                "more than {MAX_USE_ELEMENTS} `<use>` elements are not permitted"
            )));
        }
        if nesting(svg) > MAX_NESTING {
            return Err(fail(format!(
                "elements nest deeper than {MAX_NESTING} levels"
            )));
        }
        let opt = options();
        let tree = usvg::Tree::from_str(svg, &opt).map_err(|e| fail(e.to_string()))?;
        let s = tree.size();
        if !(s.width() > 0.0
            && s.height() > 0.0
            && s.width().is_finite()
            && s.height().is_finite()
            && s.width() <= MAX_VIEWBOX_SIDE
            && s.height() <= MAX_VIEWBOX_SIDE)
        {
            return Err(fail("the SVG has no valid size".into()));
        }
        let mut nodes = 0usize;
        if !count_tree_nodes(tree.root(), &mut nodes) {
            return Err(fail(format!(
                "the SVG expands to more than {MAX_TREE_NODES} nodes"
            )));
        }
        Ok(Icon(Arc::new(Inner {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            name: name.to_string(),
            tree,
            mirror: false,
        })))
    }

    /// Returns the icon's name.
    pub fn name(&self) -> &str {
        &self.0.name
    }

    /// The same drawing, marked as one that points a way (an arrow, a chevron, a paper plane
    /// that is sent), so that it is drawn turned about, left for right, in an element laid out
    /// right to left. A drawing that does not point (a magnifier, a cross) is not.
    pub fn mirrorable(&self) -> Icon {
        static NEXT: AtomicU64 = AtomicU64::new(1 << 40);
        Icon(Arc::new(Inner {
            id: NEXT.fetch_add(1, Ordering::Relaxed),
            name: self.0.name.clone(),
            tree: self.0.tree.clone(),
            mirror: true,
        }))
    }

    /// Whether the drawing is turned about in an element laid out right to left.
    pub fn mirrors(&self) -> bool {
        self.0.mirror
    }

    /// The size the SVG says it has, in its own units.
    pub fn view_size(&self) -> (f32, f32) {
        let s = self.0.tree.size();
        (s.width(), s.height())
    }

    /// The icon drawn, in its own colours, into a bitmap of exactly `width` by `height` px,
    /// fitted and centred with its proportions kept. The pixels are premultiplied RGBA; a tinted
    /// icon uses only their opacity, which is its coverage. `None` for a size of 0 or more than
    /// 1024 px on a side.
    pub fn rasterize(&self, width: u32, height: u32) -> Option<Arc<ImageData>> {
        self.raster(width, height, false)
    }

    /// `rasterize`, turned about left for right when `flip`.
    fn raster(&self, width: u32, height: u32, flip: bool) -> Option<Arc<ImageData>> {
        if width == 0 || height == 0 || width > MAX_RASTER || height > MAX_RASTER {
            return None;
        }
        let mut pixmap = tiny_skia::Pixmap::new(width, height)?;
        let (tw, th) = self.view_size();
        let s = (width as f32 / tw).min(height as f32 / th);
        // Whole when the shape is the box's: float noise must not move an edge off the grid.
        let off = |box_px: u32, extent: f32| {
            let o = (box_px as f32 - extent * s) / 2.0;
            if o.abs() < 1e-3 { 0.0 } else { o }
        };
        let mut transform =
            tiny_skia::Transform::from_scale(s, s).post_translate(off(width, tw), off(height, th));
        if flip {
            transform = transform
                .post_scale(-1.0, 1.0)
                .post_translate(width as f32, 0.0);
        }
        resvg::render(&self.0.tree, transform, &mut pixmap.as_mut());
        Some(ImageData::new(width, height, pixmap.take()))
    }
}

fn options() -> usvg::Options<'static> {
    usvg::Options {
        max_depth: MAX_NESTING as u32,
        // The SVG is the whole of what an icon is: it names no file and no picture.
        image_href_resolver: usvg::ImageHrefResolver {
            resolve_data: Box::new(|_, _, _| None),
            resolve_string: Box::new(|_, _| None),
        },
        ..usvg::Options::default()
    }
}

/// The deepest nesting of elements in `src`, found without building anything.
fn nesting(src: &str) -> usize {
    let b = src.as_bytes();
    let find = |from: usize, pat: &[u8]| {
        b[from.min(b.len())..]
            .windows(pat.len())
            .position(|w| w == pat)
            .map_or(b.len(), |p| from + p + pat.len())
    };
    let (mut depth, mut deepest, mut i) = (0usize, 0usize, 0usize);
    while i < b.len() {
        if b[i] != b'<' {
            i += 1;
            continue;
        }
        if b[i..].starts_with(b"<!--") {
            i = find(i + 4, b"-->");
            continue;
        }
        if b[i..].starts_with(b"<![CDATA[") {
            i = find(i + 9, b"]]>");
            continue;
        }
        let next = b.get(i + 1).copied();
        let mut j = i + 1;
        let mut quote = 0u8;
        while j < b.len() {
            let c = b[j];
            if quote != 0 {
                if c == quote {
                    quote = 0;
                }
            } else if c == b'"' || c == b'\'' {
                quote = c;
            } else if c == b'>' {
                break;
            }
            j += 1;
        }
        match next {
            Some(b'/') => depth = depth.saturating_sub(1),
            Some(b'!') | Some(b'?') => {}
            _ if j < b.len() && b[j - 1] == b'/' => {}
            _ => {
                depth += 1;
                deepest = deepest.max(depth);
            }
        }
        i = j + 1;
    }
    deepest
}

fn contains_ascii_case_insensitive(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() || haystack.len() < needle.len() {
        return false;
    }
    haystack
        .windows(needle.len())
        .any(|w| w.eq_ignore_ascii_case(needle))
}

fn count_use_elements(bytes: &[u8]) -> usize {
    let mut count = 0usize;
    for w in bytes.windows(5) {
        if w[0] == b'<'
            && w[1..4].eq_ignore_ascii_case(b"use")
            && (w[4].is_ascii_whitespace() || w[4] == b'/' || w[4] == b'>')
        {
            count += 1;
        }
    }
    count
}

fn count_tree_nodes(group: &usvg::Group, count: &mut usize) -> bool {
    for child in group.children() {
        *count += 1;
        if *count > MAX_TREE_NODES {
            return false;
        }
        if let usvg::Node::Group(sub) = child
            && !count_tree_nodes(sub, count)
        {
            return false;
        }
    }
    true
}

/// An icon an element shows, as the kept tree holds it.
#[derive(Clone, PartialEq)]
pub(crate) struct IconPaint {
    pub icon: Icon,
    pub original: bool,
    /// Turned about when drawn in an element laid out right to left.
    pub mirror: bool,
}

/// An icon element being built: `icon(source).size(16.0).color(c)`, then [`IconEl::el`] for the
/// element, which takes everything an element takes (a key, grow, padding, a fill, a handler,
/// `animate`, ...). Its tint is the element's text colour, so `animate` moves it like text.
#[derive(Clone, Debug)]
pub struct IconEl {
    icon: Icon,
    size: f32,
    color: Option<Color>,
    label: Option<String>,
    key: Option<Key>,
    original: bool,
    mirror: bool,
}

/// An icon element. `source` is an [`Icon`] or one of the [`Builtin`] set.
pub fn icon(source: impl Into<Icon>) -> IconEl {
    IconEl {
        icon: source.into(),
        size: DEFAULT_SIZE,
        color: None,
        label: None,
        key: None,
        original: false,
        mirror: false,
    }
}

impl Cx<'_> {
    /// An icon in the theme's body text colour and medium text size.
    pub fn icon(&self, source: impl Into<Icon>) -> IconEl {
        let t = self.theme();
        icon(source).size(t.text.md.size).color(t.colors.text_body)
    }
}

impl IconEl {
    /// The side of the square the icon is drawn in, logical px (14, the text size, by
    /// default). The bitmap is that times the display scale, in whole device pixels.
    pub fn size(mut self, px: f32) -> Self {
        self.size = if px.is_finite() {
            px.clamp(0.0, MAX_SIZE)
        } else {
            DEFAULT_SIZE
        };
        self
    }

    /// The tint. Without one, the colour text has when it names none.
    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Draws the SVG's own colours; there is no tint.
    pub fn original_colors(mut self) -> Self {
        self.original = true;
        self
    }

    /// The icon is turned about, left for right, where the element is laid out right to left,
    /// as the built-in arrows and chevrons are without this (see `Icon::mirrorable`).
    pub fn mirrored(mut self) -> Self {
        self.mirror = true;
        self
    }

    /// The name assistive tools know the icon by. An icon with none is decoration: the tree
    /// marks it `decorative`.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Assigns a stable key to the resulting icon element.
    pub fn key(mut self, key: impl Into<Key>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// The element.
    pub fn el<S>(self) -> El<S> {
        let mut e: El<S> = el()
            .role(Role::Image)
            .size(self.size, self.size)
            .shrink(0.0);
        e.raw.props.icon = Some(IconPaint {
            mirror: self.mirror || self.icon.mirrors(),
            icon: self.icon,
            original: self.original,
        });
        e.raw.props.color = self.color;
        e.raw.props.label = self.label;
        e.raw.props.key = self.key;
        e
    }
}

impl<S> From<IconEl> for El<S> {
    fn from(i: IconEl) -> El<S> {
        i.el()
    }
}

/// Bitmaps by icon and device size, within a byte budget. A tinted icon and one in its own
/// colours share a bitmap: the tint is applied when it is drawn.
#[derive(Default)]
pub(crate) struct IconCache {
    map: HashMap<(u64, u32, u32, bool), Entry>,
    bytes: usize,
    tick: u64,
    /// Bitmaps made, cumulative.
    pub rasterised: u64,
}

struct Entry {
    image: Arc<ImageData>,
    used: u64,
}

impl IconCache {
    fn get(&mut self, icon: &Icon, w: u32, h: u32, flip: bool) -> Option<Arc<ImageData>> {
        self.tick += 1;
        let key = (icon.0.id, w, h, flip);
        if let Some(e) = self.map.get_mut(&key) {
            e.used = self.tick;
            return Some(Arc::clone(&e.image));
        }
        let image = icon.raster(w, h, flip)?;
        self.rasterised += 1;
        self.bytes += image.rgba.len();
        self.map.insert(
            key,
            Entry {
                image: Arc::clone(&image),
                used: self.tick,
            },
        );
        while self.bytes > BUDGET && self.map.len() > 1 {
            let oldest = *self
                .map
                .iter()
                .min_by_key(|(_, e)| e.used)
                .map(|(k, _)| k)
                .expect("the map is not empty");
            if let Some(e) = self.map.remove(&oldest) {
                self.bytes -= e.image.rgba.len();
            }
        }
        Some(image)
    }
}

/// Adds the command that draws `paint` in `inner` (logical px) tinted `tint`: the bitmap is
/// as many device pixels as the box rounds to, and its corner is on the pixel grid.
pub(crate) fn draw(
    paint: &IconPaint,
    inner: Rect,
    tint: Color,
    rtl: bool,
    scale: f32,
    cache: &mut IconCache,
    cmds: &mut Vec<Cmd>,
) {
    let (dw, dh) = ((inner.w * scale).round(), (inner.h * scale).round());
    if !(dw >= 1.0 && dh >= 1.0) {
        return;
    }
    let exact = dw <= MAX_RASTER as f32 && dh <= MAX_RASTER as f32;
    let (w, h) = (
        dw.min(MAX_RASTER as f32) as u32,
        dh.min(MAX_RASTER as f32) as u32,
    );
    let Some(image) = cache.get(&paint.icon, w, h, paint.mirror && rtl) else {
        return;
    };
    let rect = if exact {
        Rect::new(
            (inner.x * scale).round() / scale,
            (inner.y * scale).round() / scale,
            dw / scale,
            dh / scale,
        )
    } else {
        inner
    };
    cmds.push(Cmd::Image {
        rect,
        radii: Radii::ZERO,
        image,
        opacity: 1.0,
        tint: (!paint.original).then_some(tint),
        exact,
    });
}

macro_rules! builtins {
    ($($variant:ident, $name:literal, $body:literal;)*) => {
        /// Built-in icons from [Lucide](https://lucide.dev) (ISC license): 24 by 24 stroked
        /// drawings, 1.75 wide with round ends and joins.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Builtin {
            $(
                #[doc = concat!("The `", $name, "` built-in Lucide icon.")]
                $variant
            ),*
        }

        impl Builtin {
            /// Every one, in the order of the list above.
            pub const ALL: &'static [Builtin] = &[$(Builtin::$variant),*];

            /// What the icon is called, in kebab case.
            pub fn name(self) -> &'static str {
                match self {
                    $(Builtin::$variant => $name),*
                }
            }

            /// Looks up a built-in icon by kebab-case name or Lucide slug (for example `"close"`
            /// or `"x"`, `"warning"` or `"triangle-alert"`, `"microphone"` or `"mic"`).
            pub fn from_name(name: &str) -> Option<Builtin> {
                match name {
                    $($name => Some(Builtin::$variant),)*
                    "x" => Some(Builtin::Close),
                    "trash-2" => Some(Builtin::Trash),
                    "square" => Some(Builtin::Stop),
                    "panel-left" => Some(Builtin::Sidebar),
                    "file-text" => Some(Builtin::File),
                    "ellipsis" => Some(Builtin::Dots),
                    "triangle-alert" => Some(Builtin::Warning),
                    "volume-2" => Some(Builtin::Volume),
                    "volume-x" => Some(Builtin::VolumeOff),
                    "maximize-2" => Some(Builtin::Expand),
                    "minimize-2" => Some(Builtin::Shrink),
                    "mic" => Some(Builtin::Microphone),
                    _ => None,
                }
            }

            /// The drawing: the inside of the SVG, whose frame is 24 by 24 with 1.75 stroke.
            fn body(self) -> &'static str {
                match self {
                    $(Builtin::$variant => $body),*
                }
            }
        }
    };
}

builtins! {
    Plus, "plus", r#"<path d="M5 12h14"/><path d="M12 5v14"/>"#;
    Close, "close", r#"<path d="M18 6 6 18"/><path d="m6 6 12 12"/>"#;
    Check, "check", r#"<path d="M20 6 9 17l-5-5"/>"#;
    ChevronUp, "chevron-up", r#"<path d="m18 15-6-6-6 6"/>"#;
    ChevronDown, "chevron-down", r#"<path d="m6 9 6 6 6-6"/>"#;
    ChevronLeft, "chevron-left", r#"<path d="m15 18-6-6 6-6"/>"#;
    ChevronRight, "chevron-right", r#"<path d="m9 18 6-6-6-6"/>"#;
    ArrowUp, "arrow-up", r#"<path d="m5 12 7-7 7 7"/><path d="M12 19V5"/>"#;
    ArrowDown, "arrow-down", r#"<path d="M12 5v14"/><path d="m19 12-7 7-7-7"/>"#;
    ArrowLeft, "arrow-left", r#"<path d="m12 19-7-7 7-7"/><path d="M19 12H5"/>"#;
    ArrowRight, "arrow-right", r#"<path d="M5 12h14"/><path d="m12 5 7 7-7 7"/>"#;
    Search, "search", r#"<path d="m21 21-4.34-4.34"/><circle cx="11" cy="11" r="8"/>"#;
    Settings, "settings", r#"<path d="M9.671 4.136a2.34 2.34 0 0 1 4.659 0 2.34 2.34 0 0 0 3.319 1.915 2.34 2.34 0 0 1 2.33 4.033 2.34 2.34 0 0 0 0 3.831 2.34 2.34 0 0 1-2.33 4.033 2.34 2.34 0 0 0-3.319 1.915 2.34 2.34 0 0 1-4.659 0 2.34 2.34 0 0 0-3.32-1.915 2.34 2.34 0 0 1-2.33-4.033 2.34 2.34 0 0 0 0-3.831A2.34 2.34 0 0 1 6.35 6.051a2.34 2.34 0 0 0 3.319-1.915"/><circle cx="12" cy="12" r="3"/>"#;
    Copy, "copy", r#"<rect width="14" height="14" x="8" y="8" rx="2" ry="2"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"/>"#;
    Trash, "trash", r#"<path d="M10 11v6"/><path d="M14 11v6"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6"/><path d="M3 6h18"/><path d="M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/>"#;
    Pencil, "pencil", r#"<path d="M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497z"/><path d="m15 5 4 4"/>"#;
    Send, "send", r#"<path d="M14.536 21.686a.5.5 0 0 0 .937-.024l6.5-19a.496.496 0 0 0-.635-.635l-19 6.5a.5.5 0 0 0-.024.937l7.93 3.18a2 2 0 0 1 1.112 1.11z"/><path d="m21.854 2.147-10.94 10.939"/>"#;
    Stop, "stop", r#"<rect width="18" height="18" x="3" y="3" rx="2"/>"#;
    Sidebar, "sidebar", r#"<rect width="18" height="18" x="3" y="3" rx="2"/><path d="M9 3v18"/>"#;
    Sun, "sun", r#"<circle cx="12" cy="12" r="4"/><path d="M12 2v2"/><path d="M12 20v2"/><path d="m4.93 4.93 1.41 1.41"/><path d="m17.66 17.66 1.41 1.41"/><path d="M2 12h2"/><path d="M20 12h2"/><path d="m6.34 17.66-1.41 1.41"/><path d="m19.07 4.93-1.41 1.41"/>"#;
    Moon, "moon", r#"<path d="M20.985 12.486a9 9 0 1 1-9.473-9.472c.405-.022.617.46.402.803a6 6 0 0 0 8.268 8.268c.344-.215.825-.004.803.401"/>"#;
    Folder, "folder", r#"<path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z"/>"#;
    File, "file", r#"<path d="M6 22a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h8a2.4 2.4 0 0 1 1.704.706l3.588 3.588A2.4 2.4 0 0 1 20 8v12a2 2 0 0 1-2 2z"/><path d="M14 2v5a1 1 0 0 0 1 1h5"/><path d="M10 9H8"/><path d="M16 13H8"/><path d="M16 17H8"/>"#;
    Dots, "dots", r#"<circle cx="12" cy="12" r="1"/><circle cx="19" cy="12" r="1"/><circle cx="5" cy="12" r="1"/>"#;
    Warning, "warning", r#"<path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3"/><path d="M12 9v4"/><path d="M12 17h.01"/>"#;
    Play, "play", r#"<path d="M5 5a2 2 0 0 1 3.008-1.728l11.997 6.998a2 2 0 0 1 .003 3.458l-12 7A2 2 0 0 1 5 19z"/>"#;
    Pause, "pause", r#"<rect x="14" y="3" width="5" height="18" rx="1"/><rect x="5" y="3" width="5" height="18" rx="1"/>"#;
    Volume, "volume", r#"<path d="M11 4.702a.705.705 0 0 0-1.203-.498L6.413 7.587A1.4 1.4 0 0 1 5.416 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2.416a1.4 1.4 0 0 1 .997.413l3.383 3.384A.705.705 0 0 0 11 19.298z"/><path d="M16 9a5 5 0 0 1 0 6"/><path d="M19.364 18.364a9 9 0 0 0 0-12.728"/>"#;
    VolumeOff, "volume-off", r#"<path d="M11 4.702a.7.7 0 0 0-1.203-.498L6.413 7.587A1.4 1.4 0 0 1 5.416 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2.416a1.4 1.4 0 0 1 .997.413l3.383 3.384A.7.7 0 0 0 11 19.298z"/><path d="m16.5 14.5 5-5"/><path d="m16.5 9.5 5 5"/>"#;
    Expand, "expand", r#"<path d="M15 3h6v6"/><path d="m21 3-7 7"/><path d="m3 21 7-7"/><path d="M9 21H3v-6"/>"#;
    Shrink, "shrink", r#"<path d="m14 10 7-7"/><path d="M20 10h-6V4"/><path d="m3 21 7-7"/><path d="M4 14h6v6"/>"#;
    Microphone, "microphone", r#"<path d="M12 19v3"/><path d="M19 10v2a7 7 0 0 1-14 0v-2"/><rect x="9" y="2" width="6" height="13" rx="3"/>"#;
    Record, "record", r##"<circle cx="12" cy="12" r="6" fill="#000"/>"##;
    SquarePen, "square-pen", r#"<path d="M12 3H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7"/><path d="M18.375 2.625a1 1 0 0 1 3 3l-9.013 9.014a2 2 0 0 1-.853.505l-2.873.84a.5.5 0 0 1-.62-.62l.84-2.873a2 2 0 0 1 .506-.852z"/>"#;
    Circle, "circle", r#"<circle cx="12" cy="12" r="10"/>"#;
    CircleDot, "circle-dot", r#"<circle cx="12" cy="12" r="1"/><circle cx="12" cy="12" r="10"/>"#;
    CircleCheck, "circle-check", r#"<circle cx="12" cy="12" r="10"/><path d="m16 9-5.5 5.5L8 12"/>"#;
    CircleAlert, "circle-alert", r#"<circle cx="12" cy="12" r="10"/><line x1="12" x2="12" y1="8" y2="12"/><line x1="12" x2="12.01" y1="16" y2="16"/>"#;
    Inbox, "inbox", r#"<polyline points="22 12 16 12 14 15 10 15 8 12 2 12"/><path d="M5.45 5.11 2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z"/>"#;
    Clock, "clock", r#"<circle cx="12" cy="12" r="10"/><path d="M12 6v6l4 2"/>"#;
    RotateCcw, "rotate-ccw", r#"<path d="M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8"/><path d="M3 3v5h5"/>"#;
    GitFork, "git-fork", r#"<circle cx="12" cy="18" r="3"/><circle cx="6" cy="6" r="3"/><circle cx="18" cy="6" r="3"/><path d="M18 9v2c0 .6-.4 1-1 1H7c-.6 0-1-.4-1-1V9"/><path d="M12 12v3"/>"#;
    Pin, "pin", r#"<path d="M12 17v5"/><path d="M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z"/>"#;
    Eye, "eye", r#"<path d="M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0"/><circle cx="12" cy="12" r="3"/>"#;
    EyeOff, "eye-off", r#"<path d="M10.733 5.076a10.744 10.744 0 0 1 11.205 6.575 1 1 0 0 1 0 .696 10.747 10.747 0 0 1-1.444 2.49"/><path d="M14.084 14.158a3 3 0 0 1-4.242-4.242"/><path d="M17.479 17.499a10.75 10.75 0 0 1-15.417-5.151 1 1 0 0 1 0-.696 10.75 10.75 0 0 1 4.446-5.143"/><path d="m2 2 20 20"/>"#;
    Paperclip, "paperclip", r#"<path d="m16 6-8.414 8.586a2 2 0 0 0 2.829 2.829l8.414-8.586a4 4 0 1 0-5.657-5.657l-8.379 8.551a6 6 0 1 0 8.485 8.485l8.379-8.551"/>"#;
    Blocks, "blocks", r#"<path d="M10 22V7a1 1 0 0 0-1-1H4a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-5a1 1 0 0 0-1-1H2"/><rect x="14" y="2" width="8" height="8" rx="1"/>"#;
    CalendarClock, "calendar-clock", r#"<path d="M16 2v3"/><path d="M17 15.5v1.7l1 .625"/><path d="M21 8.936V5a2 2 0 00-2-2H5a2 2 0 00-2 2v14a2 2 0 002 2h3.935"/><path d="M3 9h9.873"/><path d="M8 2v3"/><circle cx="17" cy="17" r="5"/>"#;
    ListChecks, "list-checks", r#"<path d="M13 5h8"/><path d="M13 12h8"/><path d="M13 19h8"/><path d="m3 17 2 2 4-4"/><path d="m3 7 2 2 4-4"/>"#;
    PenLine, "pen-line", r#"<path d="M13 21h8"/><path d="M21.174 6.812a1 1 0 0 0-3.986-3.987L3.842 16.174a2 2 0 0 0-.5.83l-1.321 4.352a.5.5 0 0 0 .623.622l4.353-1.32a2 2 0 0 0 .83-.497z"/>"#;
    BookOpen, "book-open", r#"<path d="M12 5v16"/><path d="M20.001 19A2 2 0 0022 17V5a2 2 0 00-1.999-2L16 3.002A5 5 0 0012 5a5 5 0 00-4-2H4a2 2 0 00-2 2v12a2 2 0 001.999 2H8a5 5 0 014 2 5 5 0 014-2z"/>"#;
    Bot, "bot", r#"<path d="M12 8V4H8"/><rect width="16" height="12" x="4" y="8" rx="2"/><path d="M2 14h2"/><path d="M20 14h2"/><path d="M15 13v2"/><path d="M9 13v2"/>"#;
    Brain, "brain", r#"<path d="M12 18V5"/><path d="M15 13a4.17 4.17 0 01-3-4 4.17 4.17 0 01-3 4"/><path d="M17.707 6.294A3 3 0 1012 5a3 3 0 10-5.707 1.294"/><path d="M17.996 5.125a4 4 0 012.526 5.77"/><path d="M18 18a4 4 0 002-7.465"/><path d="M19.967 17.482a4 4 0 11-7.967.517 4 4 0 11-7.967-.517"/><path d="M6 18a4 4 0 01-2-7.465"/><path d="M6.004 5.125a4 4 0 00-2.526 5.77"/>"#;
    Bug, "bug", r#"<path d="M12 20v-9"/><path d="M14 7a4 4 0 0 1 4 4v3a6 6 0 0 1-12 0v-3a4 4 0 0 1 4-4z"/><path d="M14.12 3.88 16 2"/><path d="M21 21a4 4 0 0 0-3.81-4"/><path d="M21 5a4 4 0 0 1-3.55 3.97"/><path d="M22 13h-4"/><path d="M3 21a4 4 0 0 1 3.81-4"/><path d="M3 5a4 4 0 0 0 3.55 3.97"/><path d="M6 13H2"/><path d="m8 2 1.88 1.88"/><path d="M9 7.13V6a3 3 0 1 1 6 0v1.13"/>"#;
    Calendar, "calendar", r#"<path d="M8 2v3"/><path d="M16 2v3"/><rect x="3" y="3" width="18" height="18" rx="2"/><path d="M3 9h18"/>"#;
    Camera, "camera", r#"<path d="M13.997 4a2 2 0 0 1 1.76 1.05l.486.9A2 2 0 0 0 18.003 7H20a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V9a2 2 0 0 1 2-2h1.997a2 2 0 0 0 1.759-1.048l.489-.904A2 2 0 0 1 10.004 4z"/><circle cx="12" cy="13" r="3"/>"#;
    ChartLine, "chart-line", r#"<path d="M3 3v16a2 2 0 0 0 2 2h16"/><path d="m19 9-5 5-4-4-3 3"/>"#;
    CodeXml, "code-xml", r#"<path d="m18 16 4-4-4-4"/><path d="m6 8-4 4 4 4"/><path d="m14.5 4-5 16"/>"#;
    Compass, "compass", r#"<circle cx="12" cy="12" r="10"/><path d="m16.24 7.76-1.804 5.411a2 2 0 0 1-1.265 1.265L7.76 16.24l1.804-5.411a2 2 0 0 1 1.265-1.265z"/>"#;
    Database, "database", r#"<ellipse cx="12" cy="5" rx="9" ry="3"/><path d="M3 5V19A9 3 0 0 0 21 19V5"/><path d="M3 12A9 3 0 0 0 21 12"/>"#;
    FlaskConical, "flask-conical", r#"<path d="M14 2v6a2 2 0 0 0 .245.96l5.51 10.08A2 2 0 0 1 18 22H6a2 2 0 0 1-1.755-2.96l5.51-10.08A2 2 0 0 0 10 8V2"/><path d="M6.453 15h11.094"/><path d="M8.5 2h7"/>"#;
    Globe, "globe", r#"<circle cx="12" cy="12" r="10"/><path d="M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20"/><path d="M2 12h20"/>"#;
    KeyRound, "key-round", r##"<path d="M2.586 17.414A2 2 0 0 0 2 18.828V21a1 1 0 0 0 1 1h3a1 1 0 0 0 1-1v-1a1 1 0 0 1 1-1h1a1 1 0 0 0 1-1v-1a1 1 0 0 1 1-1h.172a2 2 0 0 0 1.414-.586l.814-.814a6.5 6.5 0 1 0-4-4z"/><circle cx="16.5" cy="7.5" r=".5" fill="#000"/>"##;
    Leaf, "leaf", r#"<path d="M11 20a10 10 0 0010-10 25.9 25.9 0 00-1.04-7.281 1 1 0 00-1.755-.325C15.833 5.5 13 5.5 9.8 6.1A7 7 0 0011 20"/><path d="M2 21a5 5 0 012.911-4.544C7.613 15.212 8.351 15.24 11 13"/>"#;
    Mail, "mail", r#"<path d="m22 7-8.991 5.727a2 2 0 0 1-2.009 0L2 7"/><rect x="2" y="4" width="20" height="16" rx="2"/>"#;
    Music, "music", r#"<path d="M21 16V3a1 1 0 0 0-1.28-.96l-10 2.917a1 1 0 0 0-.72.96V19"/><circle cx="18" cy="16" r="3"/><circle cx="6" cy="19" r="3"/>"#;
    Rocket, "rocket", r#"<path d="M12 15v5s3.03-.55 4-2c1.08-1.62 0-5 0-5"/><path d="M4.5 16.5c-1.5 1.26-2 5-2 5s3.74-.5 5-2c.71-.84.7-2.13-.09-2.91a2.18 2.18 0 0 0-2.91-.09"/><path d="M9 12a22 22 0 0 1 2-3.95A12.88 12.88 0 0 1 22 2c0 2.72-.78 7.5-6 11a22.4 22.4 0 0 1-4 2z"/><path d="M9 12H4s.55-3.03 2-4c1.62-1.08 5 .05 5 .05"/>"#;
    Shield, "shield", r#"<path d="M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z"/>"#;
    Sprout, "sprout", r#"<path d="M14 9.536V7a4 4 0 0 1 4-4h1.5a.5.5 0 0 1 .5.5V5a4 4 0 0 1-4 4 4 4 0 0 0-4 4c0 2 1 3 1 5a5 5 0 0 1-1 3"/><path d="M4 9a5 5 0 0 1 8 4 5 5 0 0 1-8-4"/><path d="M5 21h14"/>"#;
    SquareTerminal, "square-terminal", r#"<path d="m7 11 2-2-2-2"/><path d="M11 13h4"/><rect width="18" height="18" x="3" y="3" rx="2" ry="2"/>"#;
    Wrench, "wrench", r#"<path d="M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.106-3.105c.32-.322.863-.22.983.218a6 6 0 0 1-8.259 7.057l-7.91 7.91a1 1 0 0 1-2.999-3l7.91-7.91a6 6 0 0 1 7.057-8.259c.438.12.54.662.219.984z"/>"#;
    Zap, "zap", r#"<path d="M15.914 4a1.5 1.5 0 00-2.474-1.561l-9 9A1.5 1.5 0 005.5 14h4.002a.5.5 0 01.471.666L8.086 20a1.5 1.5 0 002.475 1.56l9-9A1.5 1.5 0 0018.5 10h-3.997a.5.5 0 01-.472-.667z"/>"#;
}

impl Builtin {
    /// The drawing points a way along the line of text, so that it is turned about in an
    /// element laid out right to left: the arrows and chevrons that go left and right, and Send.
    pub fn points(self) -> bool {
        matches!(
            self,
            Builtin::ChevronLeft
                | Builtin::ChevronRight
                | Builtin::ArrowLeft
                | Builtin::ArrowRight
                | Builtin::Send
        )
    }

    /// The drawing as SVG source (Lucide 24×24 grid, 1.75 stroke weight, round caps/joins,
    /// with subtle optical padding so strokes never clip at small sizes like 12 px).
    pub fn svg(self) -> String {
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" fill=\"none\" \
             stroke=\"#000\" stroke-width=\"1.85\" stroke-linecap=\"round\" stroke-linejoin=\"round\">\
             <g transform=\"translate(1.2 1.2) scale(0.9)\">{}</g></svg>",
            self.body()
        )
    }

    /// The parsed icon, made the first time it is asked for and shared after.
    pub fn icon(self) -> Icon {
        static SET: LazyLock<Vec<Icon>> = LazyLock::new(|| {
            Builtin::ALL
                .iter()
                .map(|b| {
                    let icon = Icon::from_svg(b.name(), &b.svg())
                        .expect("a built-in drawing is valid SVG");
                    if b.points() { icon.mirrorable() } else { icon }
                })
                .collect()
        });
        SET[Builtin::ALL
            .iter()
            .position(|b| *b == self)
            .expect("every built-in is in ALL")]
        .clone()
    }
}

impl From<Builtin> for Icon {
    fn from(b: Builtin) -> Icon {
        b.icon()
    }
}
