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
//! A small set of icons an app needs, drawn here as stroked 24 by 24 paths, is [`Builtin`].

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
        /// The icons that come with weft: stroked 24 by 24 drawings, 2 wide with round ends.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Builtin {
            $(
                #[doc = concat!("The `", $name, "` built-in icon.")]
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

            /// The drawing: the inside of the SVG, whose frame is `STROKED`.
            fn body(self) -> &'static str {
                match self {
                    $(Builtin::$variant => $body),*
                }
            }
        }
    };
}

builtins! {
    Plus, "plus", r#"<path d="M12 5v14M5 12h14"/>"#;
    Close, "close", r#"<path d="M6 6l12 12M18 6L6 18"/>"#;
    Check, "check", r#"<path d="M5 12.5l4.5 4.5L19 7.5"/>"#;
    ChevronUp, "chevron-up", r#"<path d="M6 15l6-6 6 6"/>"#;
    ChevronDown, "chevron-down", r#"<path d="M6 9l6 6 6-6"/>"#;
    ChevronLeft, "chevron-left", r#"<path d="M15 6l-6 6 6 6"/>"#;
    ChevronRight, "chevron-right", r#"<path d="M9 6l6 6-6 6"/>"#;
    ArrowUp, "arrow-up", r#"<path d="M12 19V5M6 11l6-6 6 6"/>"#;
    ArrowDown, "arrow-down", r#"<path d="M12 5v14M6 13l6 6 6-6"/>"#;
    ArrowLeft, "arrow-left", r#"<path d="M19 12H5M11 6l-6 6 6 6"/>"#;
    ArrowRight, "arrow-right", r#"<path d="M5 12h14M13 6l6 6-6 6"/>"#;
    Search, "search", r#"<circle cx="11" cy="11" r="6.5"/><path d="M16 16l4.5 4.5"/>"#;
    Settings, "settings", r#"<path d="M10.04 5.59L10.49 3.43L13.51 3.43L13.96 5.59L15.15 6.08L16.99 4.87L19.13 7.01L17.92 8.85L18.41 10.04L20.57 10.49L20.57 13.51L18.41 13.96L17.92 15.15L19.13 16.99L16.99 19.13L15.15 17.92L13.96 18.41L13.51 20.57L10.49 20.57L10.04 18.41L8.85 17.92L7.01 19.13L4.87 16.99L6.08 15.15L5.59 13.96L3.43 13.51L3.43 10.49L5.59 10.04L6.08 8.85L4.87 7.01L7.01 4.87L8.85 6.08z"/><circle cx="12" cy="12" r="3"/>"#;
    Copy, "copy", r#"<rect x="9" y="9" width="11" height="11" rx="2"/><path d="M9 15H7a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h7a2 2 0 0 1 2 2v3"/>"#;
    Trash, "trash", r#"<path d="M4 7h16M10 11v6M14 11v6M6 7l1 12a2 2 0 0 0 2 2h6a2 2 0 0 0 2-2l1-12M9 7V5a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v2"/>"#;
    Pencil, "pencil", r#"<path d="M4 20l1-4L16.5 4.5a2.1 2.1 0 0 1 3 3L8 19zM14.5 6.5l3 3"/>"#;
    Send, "send", r#"<path d="M20 4L10.8 13.2M20 4l-5.5 16.5-3.7-7.3L3.5 9.8z"/>"#;
    Stop, "stop", r#"<rect x="6" y="6" width="12" height="12" rx="2" fill="black"/>"#;
    Sidebar, "sidebar", r#"<rect x="3" y="4" width="18" height="16" rx="2.5"/><path d="M9.5 4v16"/>"#;
    Sun, "sun", r#"<circle cx="12" cy="12" r="4"/><path d="M12 2.5v2.5M12 19v2.5M2.5 12H5M19 12h2.5M5.3 5.3l1.8 1.8M16.9 16.9l1.8 1.8M5.3 18.7l1.8-1.8M16.9 7.1l1.8-1.8"/>"#;
    Moon, "moon", r#"<path d="M19.5 14.2A8 8 0 0 1 9.8 4.5a6.6 6.6 0 1 0 9.7 9.7z"/>"#;
    Folder, "folder", r#"<path d="M3.5 7.5a2 2 0 0 1 2-2H9l2 2.5h7.5a2 2 0 0 1 2 2v7.5a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z"/>"#;
    File, "file", r#"<path d="M7 3.5h6.5l5 5V19a1.5 1.5 0 0 1-1.5 1.5H7A1.5 1.5 0 0 1 5.5 19V5A1.5 1.5 0 0 1 7 3.5zM13.5 3.5v4a1 1 0 0 0 1 1h4M9 13h6M9 16.5h6"/>"#;
    Dots, "dots", r#"<circle cx="5" cy="12" r="1.3" fill="black"/><circle cx="12" cy="12" r="1.3" fill="black"/><circle cx="19" cy="12" r="1.3" fill="black"/>"#;
    Warning, "warning", r#"<path d="M12 4l9 15.5H3zM12 10v4.5M12 17.3h.01"/>"#;
    Play, "play", r#"<path d="M8 5.5v13l11-6.5z" fill="black"/>"#;
    Pause, "pause", r#"<rect x="6.5" y="5" width="3.6" height="14" rx="1" fill="black"/><rect x="13.9" y="5" width="3.6" height="14" rx="1" fill="black"/>"#;
    Volume, "volume", r#"<path d="M4 9.5h3.5L12 5.5v13l-4.5-4H4z"/><path d="M15.5 9a4 4 0 0 1 0 6M18 6.5a8 8 0 0 1 0 11"/>"#;
    VolumeOff, "volume-off", r#"<path d="M4 9.5h3.5L12 5.5v13l-4.5-4H4z"/><path d="M16 9.5l5 5M21 9.5l-5 5"/>"#;
    Expand, "expand", r#"<path d="M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5"/>"#;
    Shrink, "shrink", r#"<path d="M9 4v5H4M15 4v5h5M9 20v-5H4M15 20v-5h5"/>"#;
    Microphone, "microphone", r#"<rect x="9" y="3.5" width="6" height="11" rx="3"/><path d="M5.5 11.5a6.5 6.5 0 0 0 13 0M12 18v3"/>"#;
    Record, "record", r#"<circle cx="12" cy="12" r="6" fill="black"/>"#;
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

    /// The drawing as SVG source.
    pub fn svg(self) -> String {
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" fill=\"none\" \
             stroke=\"#000\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\">{}</svg>",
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
