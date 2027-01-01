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
//! A built-in set of vector icons, drawn on a 24 by 24 grid with 1.5 px strokes and soft rounded
//! geometry, is [`Builtin`].

use std::collections::HashMap;
use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, RwLock};

use resvg::tiny_skia::{self, Transform};
use resvg::usvg;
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
/// Smallest permitted intrinsic SVG viewBox/document side (prevents non-finite raster scale).
const MIN_VIEWBOX_SIDE: f32 = 1e-3;
/// How far from the origin anything drawn may be, in longest sides of the view. Much further out
/// (some 500,000) the rasteriser's fixed point fails, and it panics in a release build too.
const MAX_REACH: f32 = 4_096.0;
/// How wide and how high one tile of a pattern may be drawn, in longest sides of the view. Each is
/// a picture of its own: a tile of a million sides asks for petabytes, and that ends the process.
const MAX_TILE: f32 = 4.0;
/// How many pictures the size of the drawing may be held at once: one for each group drawn apart,
/// clip, mask and pattern that is inside another.
const MAX_LAYERS: usize = 12;
/// How many nodes may be drawn, those of a clip, a mask or a pattern once for every use of it.
const MAX_DRAWN_NODES: usize = 4 * MAX_TREE_NODES;
/// Largest permitted number in the shape of an element, and radius of an arc. The parser cuts an
/// arc into more pieces the larger its radius is: some 50 at this one, and with one of 1e36 it takes
/// seconds and gigabytes.
const MAX_NUMBER: f64 = 1e9;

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
    /// when the SVG is malformed, too long (128 KiB), nested too deep, has no size or draws
    /// thousands of times further out than that size (or has a number over 1e9 in a shape).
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
        validate_svg_structure(svg).map_err(&fail)?;
        let opt = options();
        let tree = usvg::Tree::from_str(svg, &opt).map_err(|e| fail(e.to_string()))?;
        let s = tree.size();
        if !(s.width().is_finite()
            && s.height().is_finite()
            && s.width() >= MIN_VIEWBOX_SIDE
            && s.height() >= MIN_VIEWBOX_SIDE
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
        let mut bounds = Bounds {
            side: s.width().max(s.height()),
            left: MAX_DRAWN_NODES,
            layers: 0,
        };
        bounds
            .group(tree.root(), Transform::identity())
            .map_err(|why| fail(why.into()))?;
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
        let (tw, th) = self.view_size();
        if !(tw.is_finite() && th.is_finite() && tw >= MIN_VIEWBOX_SIDE && th >= MIN_VIEWBOX_SIDE) {
            return None;
        }
        let s = (width as f32 / tw).min(height as f32 / th);
        // Whole when the shape is the box's: float noise must not move an edge off the grid.
        let off = |box_px: u32, extent: f32| {
            let o = (box_px as f32 - extent * s) / 2.0;
            if o.abs() < 1e-3 { 0.0 } else { o }
        };
        let (off_x, off_y) = (off(width, tw), off(height, th));
        if !(s.is_finite() && s > 0.0 && off_x.is_finite() && off_y.is_finite()) {
            return None;
        }
        let mut pixmap = tiny_skia::Pixmap::new(width, height)?;
        let mut transform = Transform::from_scale(s, s).post_translate(off_x, off_y);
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

struct XmlElem {
    children: Vec<usize>,
    refs: Vec<String>,
    is_defs: bool,
    is_non_rendered: bool,
}

#[derive(Clone, Copy)]
enum Visit {
    Unvisited,
    Visiting,
    Visited { nodes: usize, depth: usize },
}

enum ExpansionError {
    Cycle,
    TooDeep,
    TooManyNodes,
}

fn is_xml_ws(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\r' | b'\n')
}

fn xml_local_name(name: &[u8]) -> &[u8] {
    match name.iter().rposition(|&c| c == b':') {
        Some(p) => &name[p + 1..],
        None => name,
    }
}

fn is_use_tag(tag_name: &[u8]) -> bool {
    xml_local_name(tag_name).eq_ignore_ascii_case(b"use")
}

/// Where a declaration ends, and whether it holds declarations of its own.
fn skip_declaration(b: &[u8], mut i: usize) -> (usize, bool) {
    let mut quote = 0u8;
    while i < b.len() {
        let c = b[i];
        if quote != 0 {
            if c == quote {
                quote = 0;
            }
        } else if c == b'"' || c == b'\'' {
            quote = c;
        } else if c == b'[' {
            return (i, true);
        } else if c == b'>' {
            return (i + 1, false);
        }
        i += 1;
    }
    (b.len(), false)
}

fn unescape_xml_attr(raw: &str) -> String {
    if !raw.contains('&') {
        return raw.to_string();
    }
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        rest = &rest[amp + 1..];
        let Some(semi) = rest.find(';') else {
            out.push('&');
            break;
        };
        let entity = &rest[..semi];
        let decoded = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ if entity.starts_with("#x") || entity.starts_with("#X") => {
                u32::from_str_radix(&entity[2..], 16)
                    .ok()
                    .and_then(char::from_u32)
            }
            _ if entity.starts_with('#') => {
                entity[1..].parse::<u32>().ok().and_then(char::from_u32)
            }
            _ => None,
        };
        if let Some(ch) = decoded {
            out.push(ch);
            rest = &rest[semi + 1..];
        } else {
            out.push('&');
        }
    }
    out.push_str(rest);
    out
}

/// Reads the attributes of an element, and says whether a radius is a part of the view or of the
/// font size.
fn parse_tag_attrs(
    attrs: &[u8],
    is_use: bool,
    elem_idx: usize,
    ids: &mut HashMap<String, Vec<usize>>,
    refs: &mut Vec<String>,
) -> Result<bool, String> {
    let mut relative = false;
    let mut pos = 0usize;
    while pos < attrs.len() {
        while pos < attrs.len() && is_xml_ws(attrs[pos]) {
            pos += 1;
        }
        if pos >= attrs.len() {
            break;
        }
        let name_start = pos;
        while pos < attrs.len()
            && !is_xml_ws(attrs[pos])
            && attrs[pos] != b'='
            && attrs[pos] != b'/'
            && attrs[pos] != b'>'
        {
            pos += 1;
        }
        let attr_name = &attrs[name_start..pos];
        if attr_name.is_empty() {
            pos += 1;
            continue;
        }
        while pos < attrs.len() && is_xml_ws(attrs[pos]) {
            pos += 1;
        }
        if pos >= attrs.len() || attrs[pos] != b'=' {
            continue;
        }
        pos += 1;
        while pos < attrs.len() && is_xml_ws(attrs[pos]) {
            pos += 1;
        }
        if pos >= attrs.len() {
            break;
        }
        let quote = attrs[pos];
        if quote != b'"' && quote != b'\'' {
            continue;
        }
        pos += 1;
        let val_start = pos;
        while pos < attrs.len() && attrs[pos] != quote {
            pos += 1;
        }
        let val_bytes = &attrs[val_start..pos];
        if pos < attrs.len() {
            pos += 1;
        }
        let local = xml_local_name(attr_name);
        if local == b"id" {
            if let Ok(raw) = std::str::from_utf8(val_bytes) {
                let id = unescape_xml_attr(raw);
                if !id.is_empty() {
                    ids.entry(id).or_default().push(elem_idx);
                }
            }
        } else if is_use
            && local == b"href"
            && let Ok(raw) = std::str::from_utf8(val_bytes)
        {
            let decoded = unescape_xml_attr(raw);
            if let Some(target) = decoded.trim().strip_prefix('#')
                && !target.is_empty()
            {
                refs.push(target.to_string());
            }
        } else if matches!(
            local,
            b"d" | b"r" | b"rx" | b"ry" | b"width" | b"height" | b"viewBox"
        ) && let Ok(raw) = std::str::from_utf8(val_bytes)
        {
            let value = unescape_xml_attr(raw);
            if numbers(value.as_bytes()).any(|n| n > MAX_NUMBER) {
                return Err(format!("a number in a shape is over {MAX_NUMBER}"));
            }
            match local {
                b"d" if !arcs_within(&value, MAX_NUMBER) => {
                    return Err(format!("the radius of an arc comes to over {MAX_NUMBER}"));
                }
                b"r" | b"rx" | b"ry" => {
                    relative |= ["%", "em", "ex"].iter().any(|u| value.contains(u));
                }
                _ => {}
            }
        }
    }
    Ok(relative)
}

/// Whether no arc of the path `d` has a radius over `most`. An arc too small to join its ends is
/// made larger, by as much as half their distance over its shorter radius.
fn arcs_within(d: &str, most: f64) -> bool {
    use svgtypes::PathSegment as P;
    let (mut start, mut at) = ((0.0, 0.0), (0.0, 0.0));
    // The parser of the SVG too draws a path up to its first mistake.
    for segment in svgtypes::PathParser::from(d).map_while(Result::ok) {
        let from = at;
        let to = |abs: bool, x: f64, y: f64| {
            if abs {
                (x, y)
            } else {
                (from.0 + x, from.1 + y)
            }
        };
        match segment {
            P::MoveTo { abs, x, y } => {
                at = to(abs, x, y);
                start = at;
            }
            P::LineTo { abs, x, y }
            | P::CurveTo { abs, x, y, .. }
            | P::SmoothCurveTo { abs, x, y, .. }
            | P::Quadratic { abs, x, y, .. }
            | P::SmoothQuadratic { abs, x, y } => at = to(abs, x, y),
            P::HorizontalLineTo { abs, x } => at.0 = to(abs, x, 0.0).0,
            P::VerticalLineTo { abs, y } => at.1 = to(abs, 0.0, y).1,
            P::ClosePath { .. } => at = start,
            P::EllipticalArc {
                abs, rx, ry, x, y, ..
            } => {
                at = to(abs, x, y);
                let (long, short) = (rx.abs().max(ry.abs()), rx.abs().min(ry.abs()));
                let half = (at.0 - from.0).hypot(at.1 - from.1) / 2.0;
                // With a radius of 1e-5 or less it is drawn as a line.
                if short > 1e-5 && long * (half / short).max(1.0) > most {
                    return false;
                }
            }
        }
    }
    true
}

/// The numbers in `text`, without their signs.
fn numbers(text: &[u8]) -> impl Iterator<Item = f64> + '_ {
    let digits = |mut i: usize| {
        while text.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        i
    };
    let mut i = 0;
    std::iter::from_fn(move || {
        while i < text.len() {
            let start = i;
            i = digits(i);
            if text.get(i) == Some(&b'.') {
                i = digits(i + 1);
            }
            if i == start {
                i += 1;
                continue;
            }
            // An `e` with no digits after it starts a unit: `2em`.
            if matches!(text.get(i), Some(b'e' | b'E')) {
                let sign = usize::from(matches!(text.get(i + 1), Some(b'+' | b'-')));
                let end = digits(i + 1 + sign);
                if end > i + 1 + sign {
                    i = end;
                }
            }
            let number = std::str::from_utf8(&text[start..i]).ok();
            if let Some(n) = number.and_then(|n| n.parse().ok()) {
                return Some(n);
            }
        }
        None
    })
}

fn eval_expansion(
    idx: usize,
    current_depth: usize,
    elems: &[XmlElem],
    ids: &HashMap<String, Vec<usize>>,
    state: &mut [Visit],
) -> Result<(usize, usize), ExpansionError> {
    if current_depth >= MAX_NESTING {
        return Err(ExpansionError::TooDeep);
    }
    match state[idx] {
        Visit::Visiting => return Err(ExpansionError::Cycle),
        Visit::Visited { nodes, depth } => {
            if current_depth.saturating_add(depth) > MAX_NESTING {
                return Err(ExpansionError::TooDeep);
            }
            return Ok((nodes, depth));
        }
        Visit::Unvisited => state[idx] = Visit::Visiting,
    }
    let mut nodes = 1usize;
    let mut max_child_depth = 0usize;
    for &child in &elems[idx].children {
        if elems[child].is_non_rendered {
            continue;
        }
        let (cn, cd) = eval_expansion(child, current_depth + 1, elems, ids, state)?;
        nodes = nodes.saturating_add(cn);
        if nodes > MAX_TREE_NODES {
            return Err(ExpansionError::TooManyNodes);
        }
        max_child_depth = max_child_depth.max(cd);
    }
    if !elems[idx].refs.is_empty() {
        let mut max_ref_nodes = 0usize;
        let mut max_ref_depth = 0usize;
        for target_id in &elems[idx].refs {
            if let Some(targets) = ids.get(target_id) {
                for &t in targets {
                    let (tn, td) = eval_expansion(t, current_depth + 1, elems, ids, state)?;
                    max_ref_nodes = max_ref_nodes.max(tn);
                    max_ref_depth = max_ref_depth.max(td);
                }
            }
        }
        nodes = nodes.saturating_add(max_ref_nodes);
        if nodes > MAX_TREE_NODES {
            return Err(ExpansionError::TooManyNodes);
        }
        max_child_depth = max_child_depth.max(max_ref_depth);
    }
    let depth = 1usize.saturating_add(max_child_depth);
    if current_depth.saturating_add(depth) > MAX_NESTING {
        return Err(ExpansionError::TooDeep);
    }
    state[idx] = Visit::Visited { nodes, depth };
    Ok((nodes, depth))
}

/// Pre-parse structural guard: bounds element nesting, `<use>` / `<prefix:use>` counts, cyclic
/// references, memoized expanded node count and the numbers of shapes before `usvg::Tree::from_str` runs.
fn validate_svg_structure(src: &str) -> Result<(), String> {
    let b = src.as_bytes();
    let find = |from: usize, pat: &[u8]| {
        b[from.min(b.len())..]
            .windows(pat.len())
            .position(|w| w == pat)
            .map_or(b.len(), |p| from + p + pat.len())
    };
    let mut elems: Vec<XmlElem> = Vec::new();
    let mut ids: HashMap<String, Vec<usize>> = HashMap::new();
    let mut stack: Vec<usize> = Vec::new();
    let mut use_count = 0usize;
    let mut relative = false;
    let mut views = 0usize;
    let mut i = 0usize;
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
        if b[i..].starts_with(b"<?") {
            i = find(i + 2, b"?>");
            continue;
        }
        if b[i..].starts_with(b"<!") {
            let (end, nested) = skip_declaration(b, i + 2);
            if nested {
                // Its comments and quotes could hide the rest of the SVG from what follows.
                return Err("declarations in the document type are not permitted".into());
            }
            i = end;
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
        if next == Some(b'/') {
            stack.pop();
            i = j.saturating_add(1);
            continue;
        }
        let name_start = i + 1;
        let mut name_end = name_start;
        while name_end < j && !is_xml_ws(b[name_end]) && b[name_end] != b'/' && b[name_end] != b'>'
        {
            name_end += 1;
        }
        let tag_name = &b[name_start..name_end];
        if tag_name.is_empty() {
            i = j.saturating_add(1);
            continue;
        }
        let is_use = is_use_tag(tag_name);
        if is_use {
            use_count += 1;
            if use_count > MAX_USE_ELEMENTS {
                return Err(format!(
                    "more than {MAX_USE_ELEMENTS} `<use>` elements are not permitted"
                ));
            }
        }
        let self_closing = j < b.len() && j > i + 1 && b[j - 1] == b'/';
        let attrs_end = if self_closing { j - 1 } else { j };
        let attrs = if name_end < attrs_end {
            &b[name_end..attrs_end]
        } else {
            &[]
        };
        let local = xml_local_name(tag_name);
        let is_defs = local == b"defs";
        let is_non_rendered = is_defs || local == b"symbol";
        let elem_idx = elems.len();
        let mut refs = Vec::new();
        let by_part = parse_tag_attrs(attrs, is_use, elem_idx, &mut ids, &mut refs)?;
        relative |= by_part && matches!(local, b"circle" | b"ellipse" | b"rect");
        views += usize::from(matches!(local, b"svg" | b"symbol"));
        if let Some(&parent) = stack.last() {
            elems[parent].children.push(elem_idx);
        }
        elems.push(XmlElem {
            children: Vec::new(),
            refs,
            is_defs,
            is_non_rendered,
        });
        if !self_closing {
            stack.push(elem_idx);
            if stack.len() > MAX_NESTING {
                return Err(format!("elements nest deeper than {MAX_NESTING} levels"));
            }
        }
        i = j.saturating_add(1);
    }

    // Views and font sizes multiply from one element to the next, so what a part of one comes to is
    // known only where there is one view and no font size. That name can be written with character
    // references in a `style`.
    let sets_font = || contains_ascii_case_insensitive(b, b"font") || src.contains("&#");
    if relative && (views > 1 || sets_font()) {
        return Err(
            "a radius is relative to a view or a font size that is not the outermost".into(),
        );
    }

    let mut state = vec![Visit::Unvisited; elems.len()];
    for idx in 0..elems.len() {
        if elems[idx].is_defs {
            continue;
        }
        eval_expansion(idx, 0, &elems, &ids, &mut state).map_err(|err| match err {
            ExpansionError::Cycle => "cyclic `<use>` references are not permitted".into(),
            ExpansionError::TooDeep => format!("elements nest deeper than {MAX_NESTING} levels"),
            ExpansionError::TooManyNodes => {
                format!("the SVG expands to more than {MAX_TREE_NODES} nodes")
            }
        })?;
    }
    Ok(())
}

fn contains_ascii_case_insensitive(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() || haystack.len() < needle.len() {
        return false;
    }
    haystack
        .windows(needle.len())
        .any(|w| w.eq_ignore_ascii_case(needle))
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

/// Goes through what the rasteriser will draw, with the transforms it will use, and stops at what
/// it has no way to draw.
struct Bounds {
    /// The longest side of the view.
    side: f32,
    /// How many more nodes may be drawn.
    left: usize,
    /// How many pictures are held where it is now.
    layers: usize,
}

impl Bounds {
    /// What `group` holds, drawn `at`. The transforms are put together as the rasteriser does it:
    /// the absolute ones of the parser leave out how a pattern is fitted to its tile.
    fn group(&mut self, group: &usvg::Group, at: Transform) -> Result<(), &'static str> {
        for node in group.children() {
            self.left = self
                .left
                .checked_sub(1)
                .ok_or("the SVG draws its clips, masks and patterns too many times")?;
            match node {
                usvg::Node::Group(g) => {
                    let at = at.pre_concat(g.transform());
                    let apart = usize::from(g.should_isolate());
                    self.layered(apart, |s| {
                        s.group(g, at)?;
                        s.around(g, at)
                    })?;
                }
                usvg::Node::Path(p) => {
                    self.reach(p.stroke_bounding_box(), at)?;
                    let fill = p.fill().map(usvg::Fill::paint);
                    let stroke = p.stroke().map(usvg::Stroke::paint);
                    for paint in fill.into_iter().chain(stroke) {
                        if let usvg::Paint::Pattern(pattern) = paint {
                            self.pattern(pattern, at)?;
                        }
                    }
                }
                usvg::Node::Image(_) | usvg::Node::Text(_) => {}
            }
        }
        Ok(())
    }

    fn layered(
        &mut self,
        more: usize,
        inside: impl FnOnce(&mut Self) -> Result<(), &'static str>,
    ) -> Result<(), &'static str> {
        self.layers += more;
        if self.layers > MAX_LAYERS {
            return Err("the SVG puts too many layers inside one another");
        }
        inside(self)?;
        self.layers -= more;
        Ok(())
    }

    /// What clips and masks `group`, whose own content is drawn `at`.
    fn around(&mut self, group: &usvg::Group, at: Transform) -> Result<(), &'static str> {
        // One that is clipped or masked itself is held while the next is drawn.
        let mut held = 0;
        let mut clip = group.clip_path();
        while let Some(c) = clip {
            held += 1;
            let at = at.pre_concat(c.transform());
            self.layered(held, |s| s.group(c.root(), at))?;
            clip = c.clip_path();
        }
        held = 0;
        let mut mask = group.mask();
        while let Some(m) = mask {
            held += 1;
            self.reach(Some(m.rect().to_rect()), at)?;
            self.layered(held, |s| s.group(m.root(), at))?;
            mask = m.mask();
        }
        for filter in group.filters() {
            for primitive in filter.primitives() {
                if let usvg::filter::Kind::Image(image) = primitive.kind() {
                    self.group(image.root(), at)?;
                }
            }
        }
        Ok(())
    }

    fn pattern(&mut self, pattern: &usvg::Pattern, at: Transform) -> Result<(), &'static str> {
        let (sx, sy) = at.pre_concat(pattern.transform()).get_scale();
        let (w, h) = (pattern.rect().width() * sx, pattern.rect().height() * sy);
        let most = self.side * MAX_TILE;
        // Not `>`: what is not a number is refused too.
        if !(w <= most && h <= most) {
            return Err("a tile of a pattern is too large");
        }
        self.layered(1, |s| {
            s.group(pattern.root(), Transform::from_scale(sx, sy))
        })
    }

    fn reach(&self, drawn: Option<tiny_skia::Rect>, at: Transform) -> Result<(), &'static str> {
        let most = self.side * MAX_REACH;
        drawn
            .and_then(|b| b.transform(at))
            .filter(|b| {
                [b.left(), b.top(), b.right(), b.bottom()]
                    .iter()
                    .all(|v| v.abs() <= most)
            })
            .map(|_| ())
            .ok_or("the SVG draws too far outside its view")
    }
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
    #[track_caller]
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
        /// Built-in vector icons: 24 by 24 stroked drawings with 1.5 px strokes and soft rounded
        /// corners.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Builtin {
            $(
                #[doc = concat!("The `", $name, "` built-in vector icon.")]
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

            /// Looks up a built-in icon by kebab-case name or alias slug (for example `"close"`
            /// or `"x"`, `"search"` or `"magnifier"`, `"warning"` or `"danger-triangle"`).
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
                    "mic" | "microphone-2" => Some(Builtin::Microphone),
                    "add" => Some(Builtin::Plus),
                    "magnifier" => Some(Builtin::Search),
                    "plane" => Some(Builtin::Send),
                    "document-text" => Some(Builtin::File),
                    "menu-dots" => Some(Builtin::Dots),
                    "danger-triangle" => Some(Builtin::Warning),
                    "volume-loud" => Some(Builtin::Volume),
                    "maximize" => Some(Builtin::Expand),
                    "minimize" => Some(Builtin::Shrink),
                    "bolt" => Some(Builtin::Zap),
                    "letter" => Some(Builtin::Mail),
                    "global" => Some(Builtin::Globe),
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
    Plus, "plus", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><path d="M4 12L20 12"/><path d="M12.0204 4L12.0205 20.0003"/></g>"###;
    Close, "close", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><path d="M19.0068 5L5.00684 19"/><path d="M19 19L5 5"/></g>"###;
    Check, "check", r###"<path fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M5 13L9 17L19 7"/>"###;
    ChevronUp, "chevron-up", r###"<path fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M19 15L12 9L5 15"/>"###;
    ChevronDown, "chevron-down", r###"<path fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M19 9L12 15L5 9"/>"###;
    ChevronLeft, "chevron-left", r###"<path fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M15 5L9 12L15 19"/>"###;
    ChevronRight, "chevron-right", r###"<path fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M9 5L15 12L9 19"/>"###;
    ArrowUp, "arrow-up", r###"<path fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M12 20L12 4M6 10L12 4L18 10"/>"###;
    ArrowDown, "arrow-down", r###"<path fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M12 4L12 20M6 14L12 20L18 14"/>"###;
    ArrowLeft, "arrow-left", r###"<path fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M20 12H4M10 18L4 12L10 6"/>"###;
    ArrowRight, "arrow-right", r###"<path fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M4 12H20M14 18L20 12L14 6"/>"###;
    Search, "search", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><circle cx="11.5" cy="11.5" r="9.5"/><path d="M18.2168 18.2178L21.9994 22.0004"/></g>"###;
    Settings, "settings", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><circle cx="12" cy="12" r="3"/><path d="M12.0005 2C12.9324 2 13.3983 2 13.7658 2.15224C14.2559 2.35523 14.6452 2.74458 14.8482 3.23463C14.9409 3.45833 14.9772 3.71848 14.9914 4.09794C15.0122 4.65566 15.2982 5.17191 15.7816 5.45096C16.2649 5.73002 16.855 5.71959 17.3484 5.4588C17.6841 5.28136 17.9276 5.18269 18.1676 5.15109C18.6935 5.08185 19.2254 5.22436 19.6462 5.54727C19.9618 5.78945 20.1948 6.19297 20.6607 7C21.1267 7.80703 21.3596 8.21055 21.4116 8.60497C21.4808 9.13087 21.3383 9.66273 21.0154 10.0835C20.868 10.2757 20.6608 10.4371 20.3392 10.6392C19.8667 10.9361 19.5626 11.4418 19.5626 11.9999C19.5626 12.558 19.8666 13.0639 20.3392 13.3608C20.6607 13.5628 20.8679 13.7243 21.0153 13.9164C21.3382 14.3372 21.4807 14.8691 21.4115 15.395C21.3595 15.7894 21.1266 16.1929 20.6606 16.9999C20.1947 17.807 19.9617 18.2105 19.6461 18.4527C19.2253 18.7756 18.6934 18.9181 18.1675 18.8488C17.9275 18.8172 17.6841 18.7186 17.3484 18.5412C16.8549 18.2804 16.2648 18.2699 15.7815 18.549C15.2982 18.8281 15.0122 19.3443 14.9914 19.902C14.9772 20.2815 14.9409 20.5417 14.8482 20.7654C14.6452 21.2554 14.2559 21.6448 13.7658 21.8478C13.3983 22 12.9324 22 12.0005 22C11.0686 22 10.6027 22 10.2351 21.8478C9.74505 21.6448 9.35571 21.2554 9.15272 20.7654C9.06006 20.5417 9.0238 20.2815 9.0096 19.9021C8.98874 19.3443 8.70273 18.8281 8.21939 18.549C7.73605 18.27 7.14596 18.2804 6.65253 18.5412C6.31681 18.7186 6.07338 18.8173 5.83333 18.8489C5.30743 18.9181 4.77557 18.7756 4.35475 18.4527C4.03913 18.2106 3.80616 17.807 3.34022 17C2.87428 16.193 2.64131 15.7894 2.58938 15.395C2.52015 14.8691 2.66266 14.3373 2.98557 13.9165C3.13297 13.7244 3.34013 13.5629 3.66167 13.3608C4.13424 13.0639 4.43832 12.5581 4.43835 12C4.43838 11.4419 4.13429 10.936 3.66167 10.639C3.34019 10.437 3.13305 10.2756 2.98566 10.0835C2.66276 9.66266 2.52025 9.1308 2.58948 8.60491C2.64141 8.21048 2.87438 7.80697 3.34032 6.99993C3.80626 6.1929 4.03923 5.78938 4.35485 5.5472C4.77567 5.22429 5.30753 5.08178 5.83342 5.15102C6.07349 5.18262 6.31693 5.2813 6.65268 5.45876C7.14608 5.71954 7.73612 5.72996 8.21943 5.45093C8.70274 5.17189 8.98875 4.65568 9.0096 4.09799C9.02379 3.7185 9.06005 3.45834 9.15272 3.23463C9.35571 2.74458 9.74505 2.35523 10.2351 2.15224C10.6027 2 11.0686 2 12.0005 2Z"/></g>"###;
    Copy, "copy", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><path d="M12 22H15C17.8284 22 19.2426 22 20.1213 21.1213C21 20.2426 21 18.8284 21 16V11C21 8.17157 21 6.75736 20.1213 5.87868C19.2426 5 17.8284 5 15 5H12C9.17157 5 7.75736 5 6.87868 5.87868C6 6.75736 6 8.17157 6 11V16C6 18.8284 6 20.2426 6.87868 21.1213C7.75736 22 9.17157 22 12 22Z"/><path d="M6 19C4.34315 19 3 17.6569 3 16V10C3 6.22876 3 4.34315 4.17157 3.17157C5.34315 2 7.22876 2 11 2H15C16.6569 2 18 3.34315 18 5"/></g>"###;
    Trash, "trash", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><path d="M20.5001 6H3.5"/><path d="M18.8332 8.5L18.3732 15.3991C18.1962 18.054 18.1077 19.3815 17.2427 20.1907C16.3777 21 15.0473 21 12.3865 21H11.6132C8.95235 21 7.62195 21 6.75694 20.1907C5.89194 19.3815 5.80344 18.054 5.62644 15.3991L5.1665 8.5"/><path d="M9.5 11L10 16"/><path d="M14.5 11L14 16"/><path d="M6.5 6C6.55588 6 6.58382 6 6.60915 5.99936C7.43259 5.97849 8.15902 5.45491 8.43922 4.68032C8.44784 4.65649 8.45667 4.62999 8.47434 4.57697L8.57143 4.28571L8.57143 4.2857C8.65431 4.03708 8.69575 3.91275 8.75071 3.8072C8.97001 3.38607 9.37574 3.09364 9.84461 3.01877C9.96213 3 10.0932 3 10.3553 3H13.6447C13.9068 3 14.0379 3 14.1554 3.01877C14.6243 3.09364 15.03 3.38607 15.2493 3.8072C15.3043 3.91276 15.3457 4.03708 15.4286 4.28571L15.5257 4.57697L15.5258 4.57733C15.5433 4.63004 15.5522 4.65656 15.5608 4.68032C15.841 5.45491 16.5674 5.97849 17.3909 5.99936C17.4162 6 17.4441 6 17.5 6"/></g>"###;
    Pencil, "pencil", r###"<path fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5" d="M14.3601 4.07866L15.2869 3.15178C16.8226 1.61607 19.3125 1.61607 20.8482 3.15178C22.3839 4.68748 22.3839 7.17735 20.8482 8.71306L19.9213 9.63993M14.3601 4.07866C14.3601 4.07866 14.4759 6.04828 16.2138 7.78618C17.9517 9.52407 19.9213 9.63993 19.9213 9.63993M19.9213 9.63993L11.4001 18.1612C10.8229 18.7383 10.5344 19.0269 10.2162 19.2751C9.84082 19.5679 9.43469 19.8189 9.00498 20.0237C8.6407 20.1973 8.25352 20.3263 7.47918 20.5844L4.19792 21.6782L3.39584 21.9456C3.01478 22.0726 2.59466 21.9734 2.31063 21.6894C2.0266 21.4053 1.92743 20.9852 2.05445 20.6042L2.32181 19.8021L3.41556 16.5208C3.67368 15.7465 3.80273 15.3593 3.97634 14.995C4.18114 14.5653 4.43213 14.1592 4.7249 13.7838C4.97308 13.4656 5.26166 13.1771 5.83882 12.5999L14.3601 4.07866M4.19792 21.6782L2.32181 19.8021"/>"###;
    Send, "send", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><path d="M18.6357 15.6701L20.3521 10.5208C21.8516 6.02242 22.6013 3.77322 21.414 2.58595C20.2268 1.39869 17.9776 2.14842 13.4792 3.64788L8.32987 5.36432C4.69923 6.57453 2.88392 7.17964 2.36806 8.06698C1.87731 8.91112 1.87731 9.95369 2.36806 10.7978C2.88392 11.6852 4.69923 12.2903 8.32986 13.5005C8.91282 13.6948 9.2043 13.792 9.44793 13.9551C9.68404 14.1131 9.88687 14.316 10.0449 14.5521C10.208 14.7957 10.3052 15.0872 10.4995 15.6701C11.7097 19.3008 12.3148 21.1161 13.2022 21.6319C14.0463 22.1227 15.0889 22.1227 15.933 21.6319C16.8204 21.1161 17.4255 19.3008 18.6357 15.6701Z"/><path d="M10.1357 13.803L15.6847 8.31521"/></g>"###;
    Stop, "stop", r###"<path fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5" d="M12 22C7.28595 22 4.92893 22 3.46447 20.5355C2 19.0711 2 16.714 2 12C2 7.28595 2 4.92893 3.46447 3.46447C4.92893 2 7.28595 2 12 2C16.714 2 19.0711 2 20.5355 3.46447C22 4.92893 22 7.28595 22 12C22 16.714 22 19.0711 20.5355 20.5355C19.0711 22 16.714 22 12 22Z"/>"###;
    Sidebar, "sidebar", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><path d="M14 21H10C6.22876 21 4.34315 21 3.17157 19.8284C2 18.6569 2 16.7712 2 13V11C2 7.22876 2 5.34315 3.17157 4.17157C4.34315 3 6.22876 3 10 3H14C17.7712 3 19.6569 3 20.8284 4.17157C22 5.34315 22 7.22876 22 11V13C22 16.7712 22 18.6569 20.8284 19.8284C19.6569 21 17.7712 21 14 21Z"/><path d="M9 21L9 3"/></g>"###;
    Sun, "sun", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><circle cx="12" cy="12" r="5"/><path d="M12 2V4"/><path d="M12 20V22"/><path d="M4 12L2 12"/><path d="M22 12L20 12"/><path d="M19.7773 4.22217L17.5553 6.25375"/><path d="M4.22266 4.22217L6.44467 6.25375"/><path d="M6.44531 17.5557L4.22309 19.7779"/><path d="M19.7773 19.7778L17.5553 17.5555"/></g>"###;
    Moon, "moon", r###"<path fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M12 22C17.5228 22 22 17.5228 22 12C22 11.5373 21.3065 11.4608 21.0672 11.8568C19.9289 13.7406 17.8615 15 15.5 15C11.9101 15 9 12.0899 9 8.5C9 6.13845 10.2594 4.07105 12.1432 2.93276C12.5392 2.69347 12.4627 2 12 2C6.47715 2 2 6.47715 2 12C2 17.5228 6.47715 22 12 22Z"/>"###;
    Folder, "folder", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><path d="M18 10L13 10"/><path d="M11 4L10.4497 3.44975C10.1763 3.17633 10.0396 3.03961 9.89594 2.92051C9.27652 2.40704 8.51665 2.09229 7.71557 2.01738C7.52976 2 7.33642 2 6.94975 2C6.06722 2 5.62595 2 5.25839 2.06935C3.64031 2.37464 2.37464 3.64031 2.06935 5.25839C2 5.62595 2 6.06722 2 6.94975V14C2 17.7712 2 19.6569 3.17157 20.8284C4.34315 22 6.22876 22 10 22H14C17.7712 22 19.6569 22 20.8284 20.8284C22 19.6569 22 17.7712 22 14V11.7979C22 9.16554 22 7.84935 21.2305 6.99383C21.1598 6.91514 21.0849 6.84024 21.0062 6.76946C20.1506 6 18.8345 6 16.2021 6H15.8284C14.6747 6 14.0979 6 13.5604 5.84678C13.2651 5.7626 12.9804 5.64471 12.7121 5.49543C12.2237 5.22367 11.8158 4.81578 11 4Z"/></g>"###;
    File, "file", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><path d="M11 22H13C16.7712 22 18.6569 22 19.8284 20.8284C21 19.6569 21 17.7712 21 14V10C21 6.22876 21 4.34315 19.8284 3.17157C18.6569 2 16.7712 2 13 2H11C7.22876 2 5.34315 2 4.17157 3.17157C3 4.34315 3 6.22876 3 10V14C3 17.7712 3 19.6569 4.17157 20.8284C5.34315 22 7.22876 22 11 22Z"/><path d="M8 12H16"/><path d="M8 8H16"/><path d="M8 16H13"/></g>"###;
    Dots, "dots", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><circle cx="5" cy="12" r="2"/><circle cx="12" cy="12" r="2"/><circle cx="19" cy="12" r="2"/></g>"###;
    Warning, "warning", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><path d="M11.6363 21H12.3637C17.7864 21 20.4978 21 21.5937 19.428C22.6897 17.856 21.4771 15.7061 19.0519 11.4063L18.6883 10.7615C15.7699 5.58716 14.3107 3 12 3C9.68925 3 8.23007 5.58716 5.31171 10.7615L4.94805 11.4063C2.52291 15.7061 1.31034 17.856 2.40626 19.428C3.50217 21 6.21356 21 11.6363 21Z"/><path d="M12 8V13"/><path stroke-linejoin="round" d="M12 16H12.0001"/></g>"###;
    Play, "play", r###"<path fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5" d="M3 5.0329L3 18.9671C3 21.2763 5.53435 22.736 7.59662 21.6145L20.4086 14.6474C22.5305 13.4935 22.5305 10.5065 20.4086 9.35258L7.59661 2.38548C5.53435 1.26402 3 2.72368 3 5.0329Z"/>"###;
    Pause, "pause", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><path d="M6 22C4.11438 22 3.17157 22 2.58579 21.4142C2 20.8284 2 19.8856 2 18V6C2 4.11438 2 3.17157 2.58579 2.58579C3.17157 2 4.11438 2 6 2C7.88562 2 8.82843 2 9.41421 2.58579C10 3.17157 10 4.11438 10 6V18C10 19.8856 10 20.8284 9.41421 21.4142C8.82843 22 7.88562 22 6 22Z"/><path d="M18 22C16.1144 22 15.1716 22 14.5858 21.4142C14 20.8284 14 19.8856 14 18V6C14 4.11438 14 3.17157 14.5858 2.58579C15.1716 2 16.1144 2 18 2C19.8856 2 20.8284 2 21.4142 2.58579C22 3.17157 22 4.11438 22 6V18C22 19.8856 22 20.8284 21.4142 21.4142C20.8284 22 19.8856 22 18 22Z"/></g>"###;
    Volume, "volume", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><path d="M1.5 11.9998C1.5 12.3222 1.51299 12.6706 1.53479 13.0282C1.60847 14.237 1.64531 14.8414 1.95854 15.4228C2.24473 15.9539 2.7923 16.4692 3.33988 16.7225C3.93921 16.9998 4.62617 16.9998 6.00008 16.9998C6.51215 16.9998 6.76819 16.9998 7.0162 17.0417C7.26138 17.0831 7.50046 17.1548 7.72795 17.2552C7.95806 17.3567 8.17181 17.4977 8.59932 17.7796L8.81825 17.9239C11.3612 19.6006 12.6327 20.4389 13.7001 20.0747C13.9047 20.0049 14.1028 19.9041 14.2797 19.7797C15.2024 19.1313 15.2725 17.6226 15.4127 14.6052C15.4646 13.4879 15.5 12.5317 15.5 11.9998C15.5 11.4679 15.4646 10.5117 15.4127 9.3944C15.2725 6.37699 15.2024 4.86829 14.2797 4.21984C14.1028 4.09551 13.9047 3.9947 13.7001 3.92487C12.6327 3.56063 11.3612 4.39898 8.81825 6.07566L8.59932 6.22002C8.17181 6.50189 7.95806 6.64283 7.72795 6.74438C7.50046 6.84478 7.26138 6.9165 7.0162 6.95791C6.76819 6.99979 6.51215 6.99979 6.00008 6.99979C4.62617 6.99979 3.93921 6.99979 3.33988 7.27707C2.7923 7.53042 2.24473 8.04563 1.95854 8.57679C1.64531 9.15814 1.60847 9.76255 1.53479 10.9714C1.51299 11.329 1.5 11.6774 1.5 11.9998Z"/><path d="M20 6C20 6 21.5 7.8 21.5 12C21.5 16.2 20 18 20 18"/><path d="M18 9C18 9 18.5 9.9 18.5 12C18.5 14.1 18 15 18 15"/></g>"###;
    VolumeOff, "volume-off", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M6.9658 6.96582C6.7325 6.99982 6.4776 6.99982 6.0001 6.99982C4.6262 6.99982 3.9392 6.99982 3.3399 7.27712C2.7923 7.53042 2.2447 8.04562 1.9585 8.57682C1.6453 9.15812 1.6085 9.76252 1.5348 10.9714C1.513 11.329 1.5 11.6774 1.5 11.9998C1.5 12.3222 1.513 12.6706 1.5348 13.0282C1.6085 14.237 1.6453 14.8414 1.9585 15.4228C2.2447 15.9539 2.7923 16.4692 3.3399 16.7225C3.9392 16.9998 4.6262 16.9998 6.0001 16.9998C6.5122 16.9998 6.7682 16.9998 7.0162 17.0417C7.2614 17.0831 7.5005 17.1548 7.7279 17.2552C7.9581 17.3567 8.1718 17.4977 8.5993 17.7796L8.8183 17.9239C11.3612 19.6006 12.6327 20.4389 13.7001 20.0747C13.9047 20.0049 14.1028 19.9041 14.2797 19.7797C15.1202 19.1891 15.2532 17.8846 15.3762 15.3762"/><path d="M15.4998 12.0443C15.4999 12.0292 15.4999 12.0143 15.4999 11.9998C15.4999 11.4679 15.4645 10.5117 15.4126 9.39437C15.2724 6.37697 15.2023 4.86827 14.2796 4.21977C14.1027 4.09547 13.9046 3.99467 13.7 3.92487C12.6945 3.58177 11.5079 4.30577 9.24805 5.79247"/><path d="M20 6C20 6 21.5 7.8 21.5 12C21.5 14.5044 20.9667 16.1555 20.536 17.0804"/><path d="M18 9C18 9 18.5 9.9 18.5 12C18.5 13.3879 18.2816 14.2517 18.1335 14.6779"/><path d="M2 2L22 22"/></g>"###;
    Expand, "expand", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M9 15L2 22M2 16.1429V22H7.85714"/><path d="M15 9L22 2M22 7.85714V2H16.1429"/></g>"###;
    Shrink, "shrink", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M2 22L9 15M9 20.8571V15H3.14286"/><path d="M22 2L15 9M15 3.14286V9H20.8571"/></g>"###;
    Microphone, "microphone", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><path d="M12 16C9.23858 16 7 13.7614 7 11V8C7 5.23858 9.23858 3 12 3C14.7614 3 17 5.23858 17 8V11C17 13.7614 14.7614 16 12 16Z"/><path d="M13.5 8L17 8"/><path d="M13.5 11L17 11"/><path d="M7 8L9 8"/><path d="M7 11L9 11"/><path d="M20 10V11C20 15.4183 16.4183 19 12 19C7.58172 19 4 15.4183 4 11V10"/><path d="M12 19V22"/></g>"###;
    Record, "record", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><path d="M18.5002 11.9999C18.5002 13.3807 17.381 14.4999 16.0002 14.4999C14.6195 14.4999 13.5002 13.3807 13.5002 11.9999C13.5002 10.6192 14.6195 9.49994 16.0002 9.49994C17.381 9.49994 18.5002 10.6192 18.5002 11.9999Z"/><path d="M22 12C22 17.5228 17.5228 22 12 22C6.47715 22 2 17.5228 2 12C2 6.47715 6.47715 2 12 2C17.5228 2 22 6.47715 22 12Z"/><path d="M10.5 12C10.5 13.3807 9.38071 14.5 8 14.5C6.61929 14.5 5.5 13.3807 5.5 12C5.5 10.6193 6.61929 9.5 8 9.5C9.38071 9.5 10.5 10.6193 10.5 12Z"/><path d="M8 14.5H16"/></g>"###;
    SquarePen, "square-pen", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><path d="M22 10.5V12C22 16.714 22 19.0711 20.5355 20.5355C19.0711 22 16.714 22 12 22C7.28595 22 4.92893 22 3.46447 20.5355C2 19.0711 2 16.714 2 12C2 7.28595 2 4.92893 3.46447 3.46447C4.92893 2 7.28595 2 12 2H13.5"/><path d="M16.652 3.45506L17.3009 2.80624C18.3759 1.73125 20.1188 1.73125 21.1938 2.80624C22.2687 3.88124 22.2687 5.62415 21.1938 6.69914L20.5449 7.34795M16.652 3.45506C16.652 3.45506 16.7331 4.83379 17.9497 6.05032C19.1662 7.26685 20.5449 7.34795 20.5449 7.34795M16.652 3.45506L10.6872 9.41993C10.2832 9.82394 10.0812 10.0259 9.90743 10.2487C9.70249 10.5114 9.52679 10.7957 9.38344 11.0965C9.26191 11.3515 9.17157 11.6225 8.99089 12.1646L8.41242 13.9M8.41242 13.9L8.03811 15.0229C7.9492 15.2897 8.01862 15.5837 8.21744 15.7826C8.41626 15.9814 8.71035 16.0508 8.97709 15.9619L10.1 15.5876L11.8354 15.0091C12.3775 14.8284 12.6485 14.7381 12.9035 14.6166C13.2043 14.4732 13.4886 14.2975 13.7513 14.0926C13.9741 13.9188 14.1761 13.7168 14.5801 13.3128L20.5449 7.34795M10.1 15.5876L8.41242 13.9"/></g>"###;
    Circle, "circle", r###"<path fill="none" stroke="#000" stroke-width="1.5" d="M22 12C22 17.5228 17.5228 22 12 22C6.47715 22 2 17.5228 2 12C2 6.47715 6.47715 2 12 2C17.5228 2 22 6.47715 22 12Z"/>"###;
    CircleDot, "circle-dot", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><circle cx="12" cy="12" r="10"/><path stroke-linejoin="round" d="M12 12H12.0001"/></g>"###;
    CircleCheck, "circle-check", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><circle cx="12" cy="12" r="10"/><path stroke-linejoin="round" d="M8.5 12.5L10.5 14.5L15.5 9.5"/></g>"###;
    CircleAlert, "circle-alert", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><circle cx="12" cy="12" r="10"/><path d="M12 7V13"/><path stroke-linejoin="round" d="M12 16H12.0001"/></g>"###;
    Inbox, "inbox", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><path d="M12 22C7.28595 22 4.92893 22 3.46447 20.5355C2 19.0711 2 16.714 2 12C2 7.28595 2 4.92893 3.46447 3.46447C4.92893 2 7.28595 2 12 2C16.714 2 19.0711 2 20.5355 3.46447C22 4.92893 22 7.28595 22 12C22 16.714 22 19.0711 20.5355 20.5355C19.0711 22 16.714 22 12 22Z"/><path d="M2 13H5.16026C6.06543 13 6.51802 13 6.91584 13.183C7.31367 13.3659 7.60821 13.7096 8.19729 14.3968L8.80271 15.1032C9.39179 15.7904 9.68633 16.1341 10.0842 16.317C10.482 16.5 10.9346 16.5 11.8397 16.5H12.1603C13.0654 16.5 13.518 16.5 13.9158 16.317C14.3137 16.1341 14.6082 15.7904 15.1973 15.1032L15.8027 14.3968C16.3918 13.7096 16.6863 13.3659 17.0842 13.183C17.482 13 17.9346 13 18.8397 13H22"/></g>"###;
    Clock, "clock", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><circle cx="12" cy="12" r="10"/><path stroke-linejoin="round" d="M12 8V12L14.5 14.5"/></g>"###;
    RotateCcw, "rotate-ccw", r###"<path fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M18.364 8.05026L17.6569 7.34315C14.5327 4.21896 9.46734 4.21896 6.34315 7.34315C3.21895 10.4673 3.21895 15.5327 6.34315 18.6569C9.46734 21.7811 14.5327 21.7811 17.6569 18.6569C19.4737 16.84 20.234 14.3668 19.9377 12.0005M18.364 3.80762V8.05026H14.1213"/>"###;
    GitFork, "git-fork", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><path d="M8 5C8 6.65685 6.65685 8 5 8C3.34315 8 2 6.65685 2 5C2 3.34315 3.34315 2 5 2C6.65685 2 8 3.34315 8 5Z"/><path d="M22 5C22 6.65686 20.6569 8 19 8C17.3431 8 16 6.65686 16 5C16 3.34315 17.3431 2 19 2C20.6569 2 22 3.34315 22 5Z"/><path d="M15 19.0039C15 20.6608 13.6569 22.0039 12 22.0039C10.3431 22.0039 9 20.6608 9 19.0039C9 17.3471 10.3431 16.0039 12 16.0039C13.6569 16.0039 15 17.3471 15 19.0039Z"/><path d="M12 15.999L12 12"/><path d="M5 8C5 9.88562 5 10.8284 6.02513 11.4142C7.05025 12 8.70017 12 12 12C15.2998 12 16.9497 12 17.9749 11.4142C19 10.8284 19 9.88562 19 8"/></g>"###;
    GitBranch, "git-branch", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><circle cx="6" cy="6" r="3"/><circle cx="18" cy="6" r="3"/><circle cx="6" cy="18" r="3"/><path d="M6 9V15"/><path d="M18 9C18 12 15 14 9 14H6"/></g>"###;
    GitCommit, "git-commit", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><circle cx="12" cy="12" r="3.5"/><path d="M3 12H8.5"/><path d="M15.5 12H21"/></g>"###;
    GitMerge, "git-merge", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><circle cx="6" cy="6" r="3"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="18" r="3"/><path d="M6 9V15"/><path d="M6 9C6 13 9 15 15 18"/></g>"###;
    GitPullRequest, "git-pull-request", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><circle cx="6" cy="6" r="3"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="18" r="3"/><path d="M6 9V15"/><path d="M13 6H16C17.1046 6 18 6.89543 18 8V15"/><path d="M15 4L13 6L15 8"/></g>"###;
    Pin, "pin", r###"<path fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5" d="M2 22L6.65323 17.342M19.0716 8.03562L15.9894 4.9502C13.8823 2.84101 12.8288 1.78641 11.6973 2.03606C10.5657 2.28571 10.0527 3.68593 9.02665 6.48636L8.3322 8.38177C8.05866 9.12835 7.92189 9.50164 7.67582 9.79038C7.56541 9.91994 7.43978 10.0357 7.30167 10.1351C6.99386 10.3567 6.61092 10.4623 5.84504 10.6735C4.11881 11.1494 3.2557 11.3873 2.93045 11.9521C2.78985 12.1962 2.71668 12.4734 2.71846 12.7552C2.72258 13.4071 3.35561 14.0408 4.62169 15.3081L8.73837 19.429C10.0125 20.7044 10.6496 21.3421 11.3052 21.3431C11.5816 21.3435 11.8532 21.2717 12.0933 21.1347C12.6629 20.8096 12.9021 19.9401 13.3806 18.2012C13.5909 17.4366 13.6961 17.0543 13.9169 16.7466C14.0136 16.6119 14.1257 16.489 14.251 16.3805C14.5372 16.1326 14.9081 15.9933 15.6498 15.7146L17.5669 14.9943C20.3364 13.9537 21.7211 13.4335 21.9652 12.3049C22.2092 11.1764 21.1633 10.1295 19.0716 8.03562Z"/>"###;
    Eye, "eye", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><path d="M12 4C7.81811 4 4.97196 6.49956 3.27489 8.70433C2.42496 9.80853 2 10.3606 2 12C2 13.6394 2.42496 14.1915 3.27489 15.2957C4.97196 17.5004 7.81811 20 12 20C16.1819 20 19.028 17.5004 20.7251 15.2957C21.575 14.1915 22 13.6394 22 12C22 10.3606 21.575 9.80853 20.7251 8.70433C19.028 6.49956 16.1819 4 12 4Z"/><path d="M15 12C15 13.6569 13.6569 15 12 15C10.3431 15 9 13.6569 9 12C9 10.3431 10.3431 9 12 9C13.6569 9 15 10.3431 15 12Z"/></g>"###;
    EyeOff, "eye-off", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M19.8211 16.3655C20.1524 16.009 20.4535 15.6486 20.7251 15.2957C21.575 14.1915 22 13.6394 22 12C22 10.3606 21.575 9.8085 20.7251 8.7043C19.028 6.4996 16.1819 4 12 4C10.5848 4 9.32255 4.2863 8.20605 4.7505"/><path d="M6.0017 6.00171C4.8851 6.81961 3.9806 7.78751 3.2749 8.70431C2.425 9.80851 2 10.3606 2 12C2 13.6394 2.425 14.1915 3.2749 15.2957C4.972 17.5004 7.8181 20 12 20C14.4428 20 16.4298 19.1471 17.9983 17.9983"/><path d="M14.1213 14.1213C13.5785 14.6642 12.8285 15 12 15C10.3431 15 9 13.6569 9 12C9 11.1715 9.3358 10.4215 9.8787 9.87869"/><path d="M12.4961 9.04089C13.7552 9.25059 14.749 10.2444 14.9587 11.5035"/><path d="M2 2L22 22"/></g>"###;
    Paperclip, "paperclip", r###"<path fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5" d="M7.9175 17.8068L15.8084 10.2535C16.7558 9.34668 16.7558 7.87637 15.8084 6.96951C14.861 6.06265 13.325 6.06265 12.3776 6.96951L4.54387 14.4681C2.74382 16.1911 2.74382 18.9847 4.54387 20.7077C6.34391 22.4308 9.26237 22.4308 11.0624 20.7077L19.0105 13.0997C21.6632 10.5605 21.6632 6.44362 19.0105 3.90441C16.3578 1.3652 12.0569 1.3652 9.40419 3.90441L3 10.0346"/>"###;
    Blocks, "blocks", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><path d="M6.5 10.5C4.61438 10.5 3.67157 10.5 3.08579 9.91421C2.5 9.32843 2.5 8.38562 2.5 6.5C2.5 4.61438 2.5 3.67157 3.08579 3.08579C3.67157 2.5 4.61438 2.5 6.5 2.5C8.38562 2.5 9.32843 2.5 9.91421 3.08579C10.5 3.67157 10.5 4.61438 10.5 6.5C10.5 8.38562 10.5 9.32843 9.91421 9.91421C9.32843 10.5 8.38562 10.5 6.5 10.5Z"/><path d="M17.5 21.5C15.6144 21.5 14.6716 21.5 14.0858 20.9142C13.5 20.3284 13.5 19.3856 13.5 17.5C13.5 15.6144 13.5 14.6716 14.0858 14.0858C14.6716 13.5 15.6144 13.5 17.5 13.5C19.3856 13.5 20.3284 13.5 20.9142 14.0858C21.5 14.6716 21.5 15.6144 21.5 17.5C21.5 19.3856 21.5 20.3284 20.9142 20.9142C20.3284 21.5 19.3856 21.5 17.5 21.5Z"/><path d="M6.5 21.5C4.61438 21.5 3.67157 21.5 3.08579 20.9142C2.5 20.3284 2.5 19.3856 2.5 17.5C2.5 15.6144 2.5 14.6716 3.08579 14.0858C3.67157 13.5 4.61438 13.5 6.5 13.5C8.38562 13.5 9.32843 13.5 9.91421 14.0858C10.5 14.6716 10.5 15.6144 10.5 17.5C10.5 19.3856 10.5 20.3284 9.91421 20.9142C9.32843 21.5 8.38562 21.5 6.5 21.5Z"/><path d="M17.5 10.5C15.6144 10.5 14.6716 10.5 14.0858 9.91421C13.5 9.32843 13.5 8.38562 13.5 6.5C13.5 4.61438 13.5 3.67157 14.0858 3.08579C14.6716 2.5 15.6144 2.5 17.5 2.5C19.3856 2.5 20.3284 2.5 20.9142 3.08579C21.5 3.67157 21.5 4.61438 21.5 6.5C21.5 8.38562 21.5 9.32843 20.9142 9.91421C20.3284 10.5 19.3856 10.5 17.5 10.5Z"/></g>"###;
    CalendarClock, "calendar-clock", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><path stroke-linejoin="round" d="M9 14.25L10.5 12.75V16.75"/><path d="M13 13.75V15.75C13 16.3023 13.4477 16.75 14 16.75C14.5523 16.75 15 16.3023 15 15.75V13.75C15 13.1977 14.5523 12.75 14 12.75C13.4477 12.75 13 13.1977 13 13.75Z"/><path d="M10 21.75H14C17.7712 21.75 19.6569 21.75 20.8284 20.5784C22 19.4069 22 17.5212 22 13.75V11.75C22 7.97876 22 6.09315 20.8284 4.92157C19.6569 3.75 17.7712 3.75 14 3.75H10C6.22876 3.75 4.34315 3.75 3.17157 4.92157C2 6.09315 2 7.97876 2 11.75V13.75C2 17.5212 2 19.4069 3.17157 20.5784C4.34315 21.75 6.22876 21.75 10 21.75Z"/><path d="M2.03516 8.75H21.965"/><path d="M7 3.78496V2.25"/><path d="M17 3.78496V2.25"/></g>"###;
    ListChecks, "list-checks", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><path d="M12 22C7.28595 22 4.92893 22 3.46447 20.5355C2 19.0711 2 16.714 2 12C2 7.28595 2 4.92893 3.46447 3.46447C4.92893 2 7.28595 2 12 2C16.714 2 19.0711 2 20.5355 3.46447C22 4.92893 22 7.28595 22 12C22 16.714 22 19.0711 20.5355 20.5355C19.0711 22 16.714 22 12 22Z"/><path stroke-linejoin="round" d="M6 15.8L7.14286 17L10 14"/><path stroke-linejoin="round" d="M6 8.8L7.14286 10L10 7"/><path d="M13 9L18 9"/><path d="M13 16L18 16"/></g>"###;
    PenLine, "pen-line", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><path d="M4 22H20"/><path d="M13.8881 3.66293L14.6296 2.92142C15.8581 1.69286 17.85 1.69286 19.0786 2.92142C20.3071 4.14999 20.3071 6.14188 19.0786 7.37044L18.3371 8.11195M13.8881 3.66293C13.8881 3.66293 13.9807 5.23862 15.3711 6.62894C16.7614 8.01926 18.3371 8.11195 18.3371 8.11195M13.8881 3.66293L7.07106 10.4799C6.60933 10.9416 6.37846 11.1725 6.17992 11.4271C5.94571 11.7273 5.74491 12.0522 5.58107 12.396C5.44219 12.6874 5.33894 12.9972 5.13245 13.6167L4.25745 16.2417M4.25745 16.2417L4.04356 16.8833C3.94194 17.1882 4.02128 17.5243 4.2485 17.7515C4.47573 17.9787 4.81182 18.0581 5.11667 17.9564L5.75834 17.7426L8.38334 16.8675C9.00282 16.6611 9.31256 16.5578 9.60398 16.4189C9.94775 16.2551 10.2727 16.0543 10.5729 15.8201C10.8275 15.6215 11.0584 15.3907 11.5201 14.9289L18.3371 8.11195M5.75834 17.7426L4.25745 16.2417"/></g>"###;
    BookOpen, "book-open", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><path d="M10 22H14C16.8284 22 18.2426 22 19.1213 21.1213C20 20.2426 20 18.8284 20 16V8C20 5.17157 20 3.75736 19.1213 2.87868C18.2426 2 16.8284 2 14 2H10C7.17157 2 5.75736 2 4.87868 2.87868C4 3.75736 4 5.17157 4 8V16C4 18.8284 4 20.2426 4.87868 21.1213C5.75736 22 7.17157 22 10 22Z"/><path d="M19.9997 16H7.89749C6.96751 16 6.50253 16 6.12103 16.1022C5.08575 16.3796 4.29986 17.1212 4.02246 18.1564"/><path d="M8 7H16"/><path d="M8 10.5H13"/><path d="M19.9239 19H8"/></g>"###;
    Bot, "bot", r###"<g fill="none" stroke="#000" stroke-linecap="round"><path stroke-width="1.5" d="M19.9458 12.5732C20.5207 12.6331 20.9393 12.7418 21.268 12.9391C22.0003 13.3784 22.0003 14.0855 22.0003 15.4997C22.0003 16.9139 22.0003 17.621 21.268 18.0604C20.9393 18.2576 20.5207 18.3663 19.9458 18.4262"/><path stroke-width="1.5" d="M4.05448 18.4262C3.47962 18.3663 3.06096 18.2576 2.73223 18.0604C2 17.621 2 16.9139 2 15.4997C2 14.0855 2 13.3784 2.73223 12.9391C3.06096 12.7418 3.47962 12.6331 4.05448 12.5732"/><path stroke-width="1.5" d="M10.4 22H13.6C16.617 22 18.1255 22 19.0627 21.0481C19.6369 20.4649 19.8594 19.664 19.9455 18.4265C20 17.644 20 16.6869 20 15.5C20 14.3131 20 13.356 19.9455 12.5735C19.8594 11.336 19.6369 10.5351 19.0627 9.9519C18.1255 9 16.617 9 13.6 9H10.4C7.38301 9 5.87452 9 4.93726 9.9519C4.36306 10.5351 4.14064 11.336 4.05448 12.5735C4 13.356 4 14.3131 4 15.5C4 16.6869 4 17.644 4.05448 18.4265C4.14064 19.664 4.36306 20.4649 4.93726 21.0481C5.87452 22 7.38301 22 10.4 22Z"/><circle cx="12" cy="3.5" r="1.5" stroke-width="1.5"/><path stroke-width="1.5" d="M12 5V9"/><path stroke-width="1.5" d="M9 18C9.85038 18.6303 10.8846 19 12 19C13.1154 19 14.1496 18.6303 15 18"/><path d="M15.5 13.5C15.5 14.0523 15.2761 14.5 15 14.5C14.7239 14.5 14.5 14.0523 14.5 13.5C14.5 12.9477 14.7239 12.5 15 12.5C15.2761 12.5 15.5 12.9477 15.5 13.5Z"/><ellipse cx="9" cy="13.5" rx=".5" ry="1"/></g>"###;
    Brain, "brain", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><path d="M11.7509 18.741C11.7509 19.1375 11.5995 22.0306 7.99889 21.9998C3.49813 21.9614 0.122706 16.1828 2.5739 12.1378C1.82374 10.7123 1.1512 7.46073 4.46233 5.85814C4.42387 3.65296 6.71718 2.04115 8.74963 2.00088C10.1826 1.97248 11.7509 3.2091 11.7509 4.60204V18.741Z"/><path d="M11.7511 18.741C11.7511 19.1375 11.9025 22.0306 15.5031 21.9998C20.0038 21.9614 23.3792 16.1828 20.928 12.1378C21.6782 10.7123 22.3507 7.46073 19.0396 5.85814C19.0781 3.65296 16.7848 2.04115 14.7523 2.00088C13.3194 1.97248 11.7511 3.2091 11.7511 4.60204V18.741Z"/><path d="M9.34699 10.1999C7.98371 10.7054 6.53659 10.0275 6.11475 8.68582M8.45587 17.2585C7.0926 17.764 5.64547 17.0861 5.22363 15.7444M14.1554 10.1999C15.5186 10.7054 16.9658 10.0275 17.3876 8.68582M15.0465 17.2585C16.4097 17.764 17.8569 17.0861 18.2787 15.7444"/></g>"###;
    Bug, "bug", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><path d="M19 11.9375V15C19 18.866 15.866 22 12 22C8.13401 22 5 18.866 5 15V11.9375C5 9.76288 6.76288 8 8.9375 8H15.0625C17.2371 8 19 9.76288 19 11.9375Z"/><path d="M16.5 8.27065V7.5C16.5 5.01472 14.4853 3 12 3C9.51472 3 7.5 5.01472 7.5 7.5V8.27065"/><path d="M19 14H22"/><path d="M5 14H2"/><path d="M14.29 3.62571L16.9996 2"/><path d="M9.70996 3.62569L7.00047 2"/><path d="M17.7998 18.9202L20.4997 20.0002"/><path d="M17.7803 9.08786L20.5004 7.99981"/><path d="M6.2002 18.9203L3.50036 20.0002"/><path d="M12 22V15"/><path d="M6.2207 9.08781L3.50067 7.9998"/></g>"###;
    Calendar, "calendar", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><path d="M10 21.75H14C17.7712 21.75 19.6569 21.75 20.8284 20.5784C22 19.4069 22 17.5212 22 13.75V11.75C22 7.97876 22 6.09315 20.8284 4.92157C19.6569 3.75 17.7712 3.75 14 3.75H10C6.22876 3.75 4.34315 3.75 3.17157 4.92157C2 6.09315 2 7.97876 2 11.75V13.75C2 17.5212 2 19.4069 3.17157 20.5784C4.34315 21.75 6.22876 21.75 10 21.75Z"/><path d="M2.03516 8.75H21.965"/><path stroke-linejoin="round" d="M17 12.75H17.0001"/><path stroke-linejoin="round" d="M12 12.75H12.0001"/><path stroke-linejoin="round" d="M7 12.75H7.0001"/><path stroke-linejoin="round" d="M17 16.7734H17.0001"/><path stroke-linejoin="round" d="M12 16.7734H12.0001"/><path stroke-linejoin="round" d="M7 16.7734H7.0001"/><path d="M7 3.78496V2.25"/><path d="M17 3.78496V2.25"/></g>"###;
    Camera, "camera", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><circle cx="12" cy="13" r="3"/><path d="M14.2222 21H9.77778C6.65675 21 5.09624 21 3.97524 20.2646C3.48995 19.9462 3.07328 19.5371 2.74902 19.0607C2 17.9601 2 16.4279 2 13.3636C2 10.2994 2 8.76721 2.74902 7.6666C3.07328 7.19014 3.48995 6.78104 3.97524 6.46268C4.69555 5.99013 5.59733 5.82123 6.978 5.76086C7.63685 5.76086 8.20412 5.27068 8.33333 4.63636C8.52715 3.68489 9.37805 3 10.3663 3H13.6337C14.6219 3 15.4728 3.68489 15.6667 4.63636C15.7959 5.27068 16.3631 5.76086 17.022 5.76086C18.4027 5.82123 19.3044 5.99013 20.0248 6.46268C20.51 6.78104 20.9267 7.19014 21.251 7.6666C22 8.76721 22 10.2994 22 13.3636C22 16.4279 22 17.9601 21.251 19.0607C20.9267 19.5371 20.51 19.9462 20.0248 20.2646C18.9038 21 17.3433 21 14.2222 21Z"/><path d="M19 10H18"/></g>"###;
    ChartLine, "chart-line", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><path d="M12 22C7.28595 22 4.92893 22 3.46447 20.5355C2 19.0711 2 16.714 2 12C2 7.28595 2 4.92893 3.46447 3.46447C4.92893 2 7.28595 2 12 2C16.714 2 19.0711 2 20.5355 3.46447C22 4.92893 22 7.28595 22 12C22 16.714 22 19.0711 20.5355 20.5355C19.0711 22 16.714 22 12 22Z"/><path stroke-linejoin="round" d="M7 14L9.29289 11.7071C9.68342 11.3166 10.3166 11.3166 10.7071 11.7071L12.2929 13.2929C12.6834 13.6834 13.3166 13.6834 13.7071 13.2929L17 10M14.5 10H17V12.5"/></g>"###;
    CodeXml, "code-xml", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><path d="M16 11L17.6965 12.5268C19.239 13.9151 20.0103 14.6093 20.0103 15.5C20.0103 16.3907 19.239 17.0849 17.6965 18.4732L16 20"/><path d="M13.9863 5L11.9929 12.5L9.99951 20"/><path d="M7.99956 4.82959L6.30309 6.35641C4.76054 7.74471 3.98926 8.43886 3.98926 9.32959C3.98926 10.2203 4.76054 10.9145 6.30309 12.3028L7.99956 13.8296"/></g>"###;
    Compass, "compass", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><circle cx="12" cy="12" r="10"/><path d="M13.024 14.5601C13.5166 14.363 13.763 14.2645 13.9562 14.095C14.0055 14.0518 14.0518 14.0055 14.095 13.9562C14.2645 13.763 14.363 13.5166 14.5601 13.024C15.484 10.7142 15.946 9.5593 15.4977 8.89964C15.3914 8.74324 15.2565 8.60834 15.1001 8.50206C14.4405 8.0538 13.2856 8.51575 10.9758 9.43966C10.4831 9.63673 10.2368 9.73527 10.0435 9.90474C9.99429 9.94792 9.94792 9.99429 9.90474 10.0435C9.73527 10.2368 9.63673 10.4831 9.43967 10.9758C8.51575 13.2856 8.0538 14.4405 8.50206 15.1001C8.60834 15.2565 8.74324 15.3914 8.89964 15.4977C9.5593 15.946 10.7142 15.484 13.024 14.5601Z"/></g>"###;
    Database, "database", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><path d="M4 18V6"/><path d="M20 6V18"/><path d="M4 6C4 8.20914 7.58172 10 12 10C16.4183 10 20 8.20914 20 6C20 3.79086 16.4183 2 12 2C7.58172 2 4 3.79086 4 6Z"/><path d="M20 12C20 14.2091 16.4183 16 12 16C7.58172 16 4 14.2091 4 12"/><path d="M20 18C20 20.2091 16.4183 22 12 22C7.58172 22 4 20.2091 4 18"/></g>"###;
    FlaskConical, "flask-conical", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M8.2002 3.4C8.2002 2.74 8.2002 2.4101 8.4052 2.205C8.6103 2 8.9402 2 9.6002 2H14.4002C15.0602 2 15.3901 2 15.5952 2.205C15.8002 2.4101 15.8002 2.74 15.8002 3.4C15.8002 4.06 15.8002 4.3899 15.5952 4.595C15.3901 4.8 15.0602 4.8 14.4002 4.8H9.6002C8.9402 4.8 8.6103 4.8 8.4052 4.595C8.2002 4.3899 8.2002 4.06 8.2002 3.4Z"/><path d="M9.79986 4.80005V7.20005C9.79986 9.00005 8.39986 10.4 6.79986 12.8L4.39986 16.4C2.79986 18.8 4.19986 22 7.19986 22H16.7999C19.7999 22 21.1999 18.8 19.5999 16.4L17.1999 12.8C15.5999 10.4 14.1999 9.00005 14.1999 7.20005V4.80005"/><path d="M5.33301 15C7.79971 14.1 10.1997 14.1 11.9997 15C13.7997 15.9 16.1997 15.9 18.6664 15"/><path d="M10.2002 18.5H10.2003"/></g>"###;
    Globe, "globe", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><path d="M22 12C22 13.3132 21.7413 14.6136 21.2388 15.8268C20.7362 17.0401 19.9997 18.1425 19.0711 19.0711C18.1425 19.9997 17.0401 20.7362 15.8268 21.2388C14.6136 21.7413 13.3132 22 12 22C10.6868 22 9.38642 21.7413 8.17317 21.2388C6.95991 20.7362 5.85752 19.9997 4.92893 19.0711C4.00035 18.1425 3.26375 17.0401 2.7612 15.8268C2.25866 14.6136 2 13.3132 2 12C2 10.6868 2.25866 9.38642 2.76121 8.17316C3.26375 6.95991 4.00035 5.85752 4.92893 4.92893C5.85752 4.00035 6.95991 3.26375 8.17317 2.7612C9.38642 2.25866 10.6868 2 12 2C13.3132 2 14.6136 2.25866 15.8268 2.76121C17.0401 3.26375 18.1425 4.00035 19.0711 4.92893C19.9997 5.85752 20.7362 6.95991 21.2388 8.17317C21.7413 9.38642 22 10.6868 22 12L22 12Z"/><path d="M16 12C16 13.3132 15.8965 14.6136 15.6955 15.8268C15.4945 17.0401 15.1999 18.1425 14.8284 19.0711C14.457 19.9997 14.016 20.7362 13.5307 21.2388C13.0454 21.7413 12.5253 22 12 22C11.4747 22 10.9546 21.7413 10.4693 21.2388C9.98396 20.7362 9.54301 19.9997 9.17157 19.0711C8.80014 18.1425 8.5055 17.0401 8.30448 15.8268C8.10346 14.6136 8 13.3132 8 12C8 10.6868 8.10346 9.38642 8.30448 8.17316C8.5055 6.95991 8.80014 5.85752 9.17157 4.92893C9.54301 4.00035 9.98396 3.26375 10.4693 2.7612C10.9546 2.25866 11.4747 2 12 2C12.5253 2 13.0454 2.25866 13.5307 2.76121C14.016 3.26375 14.457 4.00035 14.8284 4.92893C15.1999 5.85752 15.4945 6.95991 15.6955 8.17317C15.8965 9.38642 16 10.6868 16 12L16 12Z"/><path d="M2 12H22"/></g>"###;
    KeyRound, "key-round", r###"<path fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5" d="M8.85996 19.3261L7.61956 20.5665C7.30164 20.8844 6.85645 21.0406 6.4096 20.9909L4.32101 20.7589C4.09834 20.7341 3.89072 20.6343 3.73229 20.4759L3.52408 20.2677C3.36566 20.1093 3.26587 19.9017 3.24113 19.679L3.00906 17.5904C2.95941 17.1435 3.11558 16.6984 3.43349 16.3804L7.14558 12.6684C7.41492 12.399 7.49906 12 7.40432 11.6311C6.8169 9.34366 7.41866 6.81385 9.20961 5.02291C11.9068 2.3257 16.2799 2.3257 18.9771 5.02291C21.6743 7.72013 21.6743 12.0932 18.9771 14.7904C17.1861 16.5813 14.6563 17.1831 12.3689 16.5957C12 16.5009 11.6013 16.5848 11.3319 16.8541L8.85996 19.3261ZM8.85996 19.3261L7.11091 17.5962M12.5858 8.58579C13.3668 7.80474 14.6332 7.80474 15.4142 8.58579C16.1953 9.36683 16.1953 10.6332 15.4142 11.4142C14.6332 12.1953 13.3668 12.1953 12.5858 11.4142C11.8047 10.6332 11.8047 9.36683 12.5858 8.58579Z"/>"###;
    Leaf, "leaf", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><path d="M12 9.00005L16.4317 4.56839M12 14.5L18.6143 7.88579M12 19.5L19.811 11.689"/><path d="M12 22C16.4183 22 20 18.3541 20 13.8567C20 9.39453 17.4467 4.18759 13.4629 2.32555C12.9986 2.10852 12.4993 2 12 2M12 22C7.58172 22 4 18.3541 4 13.8567C4 9.39453 6.55332 4.18759 10.5371 2.32555C11.0014 2.10852 11.5007 2 12 2M12 22V2"/></g>"###;
    Mail, "mail", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><path d="M10 20H14C17.7712 20 19.6569 20 20.8284 18.8284C22 17.6569 22 15.7712 22 12C22 8.22876 22 6.34315 20.8284 5.17157C19.6569 4 17.7712 4 14 4H10C6.22876 4 4.34315 4 3.17157 5.17157C2 6.34315 2 8.22876 2 12C2 15.7712 2 17.6569 3.17157 18.8284C4.34315 20 6.22876 20 10 20Z"/><path d="M6 8L8.1589 9.79908C9.99553 11.3296 10.9139 12.0949 12 12.0949C13.0861 12.0949 14.0045 11.3296 15.8411 9.79908L18 8"/></g>"###;
    Music, "music", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><path d="M13 18V10V2"/><circle cx="9" cy="18" r="4"/><path d="M19 8C15.6863 8 13 5.31371 13 2"/></g>"###;
    Rocket, "rocket", r###"<path fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M7.86223 10.4352C7.79729 10.5965 7.76482 10.756 7.76482 10.9233C7.76482 11.6203 8.32805 12.1811 9.45453 13.3029L10.6493 14.4926C11.7758 15.6144 12.339 16.1752 13.0389 16.1752C13.1936 16.1752 13.3416 16.1478 13.4904 16.0931C14.0152 15.9 14.551 15.3665 15.4286 14.4926L20.5153 9.42733C21.2479 8.69785 21.6141 8.33311 21.8071 7.86929C22 7.40547 22 6.88965 22 5.85801L22 5.36519C22 3.77882 22 2.98564 21.5051 2.49282C21.0102 2 20.2137 2 18.6206 2H18.1257C17.0897 2 16.5717 2 16.1059 2.19212C15.6401 2.38424 15.2738 2.74898 14.5412 3.47846L9.45453 8.54376C8.59853 9.39616 8.06776 9.92469 7.86223 10.4352ZM13.4904 16.0931L13.7351 16.3374L14.19 16.7358C14.5583 17.1026 14.7425 17.286 14.9015 17.4887C15.0428 17.6687 15.1691 17.8599 15.2792 18.0603C15.4031 18.286 15.4993 18.527 15.6917 19.0091C15.8483 19.4016 16.3687 19.5053 16.6709 19.2043L16.7441 19.1315C17.7186 18.161 18.8887 16.9959 19.1237 16.4335C19.331 15.9376 19.3999 15.4019 19.323 14.8852C19.2358 14.2993 18.8813 13.7526 18.1724 12.6591L17.8191 12.114M7.86223 10.4352L7.7089 10.282L6.87307 9.44972C6.83214 9.40896 6.81167 9.38858 6.79112 9.36866C6.40655 8.99598 5.9542 8.69967 5.45826 8.49558C5.43176 8.48468 5.40486 8.47403 5.35106 8.45274L5.02164 8.32237C4.57537 8.14575 4.45643 7.57194 4.79601 7.2338C5.77061 6.26333 6.94066 5.09822 7.5054 4.86419C8.00342 4.6578 8.54141 4.58913 9.06028 4.66572C9.64866 4.75257 10.1977 5.10552 11.2958 5.81143L11.8432 6.16332M10.0519 13.8977L11.8441 12.1131M5.5482 12.8865L3.85646 14.5762C3.43177 15.0004 2.74321 15.0004 2.31852 14.5762C1.89383 14.152 1.89383 13.4643 2.31852 13.0401L2.47231 12.8865M11.0757 18.4561L9.38395 20.1458C8.95926 20.57 8.95926 21.2577 9.38395 21.6819C9.80864 22.106 10.4972 22.106 10.9219 21.6819L11.0757 21.5283M10.1024 16.6554L8 18.7579M7.32672 13.8831L5.20981 16M6.93603 17.0453L5.22645 18.7173M17.8182 8.54376C17.1583 9.20085 16.0884 9.20085 15.4286 8.54376C14.7687 7.88666 14.7687 6.82131 15.4286 6.16421C16.0884 5.50712 17.1583 5.50712 17.8182 6.16421C18.478 6.82131 18.478 7.88666 17.8182 8.54376Z"/>"###;
    Shield, "shield", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><path d="M21 11.9914C21 11.4234 21 10.8996 21 10.4167C21 7.21907 21 5.62028 20.6225 5.08241C20.245 4.54454 18.7417 4.02996 15.7351 3.00079L15.1623 2.80472C13.595 2.26824 12.8114 2 12 2C11.1886 2 10.405 2.26824 8.83772 2.80472L8.26491 3.00079C5.25832 4.02996 3.75503 4.54454 3.37752 5.08241C3 5.62028 3 7.21907 3 10.4167C3 10.8996 3 11.4234 3 11.9914C3 17.6294 7.23896 20.3655 9.89856 21.5273C10.62 21.8424 10.9807 22 12 22C13.0193 22 13.38 21.8424 14.1014 21.5273C16.761 20.3655 21 17.6294 21 11.9914Z"/><path d="M3 11L12 8L21 11"/><path d="M12 2V21.5"/></g>"###;
    Sprout, "sprout", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M11.9678 20.669V10.869"/><path d="M11.9678 15.269C8.16782 15.269 4.16782 12.669 3.56782 9.46898C3.16782 7.26898 5.16782 6.26898 7.56782 6.96898C10.3678 7.76898 11.9678 10.869 11.9678 15.269Z"/><path d="M11.9678 10.869C11.9678 6.46903 13.7678 3.26902 16.7678 2.46902C19.1678 1.86902 20.9678 3.26902 20.3678 5.66902C19.5678 8.86902 15.7678 10.869 11.9678 10.869Z"/><path d="M6.46777 21.669C9.46777 20.269 14.4678 20.269 17.4678 21.669"/></g>"###;
    SquareTerminal, "square-terminal", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><path d="M15.5 9L15.6716 9.17157C17.0049 10.5049 17.6716 11.1716 17.6716 12C17.6716 12.8284 17.0049 13.4951 15.6716 14.8284L15.5 15"/><path d="M13.2939 7.17038L11.9998 12L10.7058 16.8296"/><path d="M8.4997 9L8.32813 9.17157C6.99479 10.5049 6.32812 11.1716 6.32812 12C6.32812 12.8284 6.99479 13.4951 8.32813 14.8284L8.4997 15"/><path d="M12 22C7.28595 22 4.92893 22 3.46447 20.5355C2 19.0711 2 16.714 2 12C2 7.28595 2 4.92893 3.46447 3.46447C4.92893 2 7.28595 2 12 2C16.714 2 19.0711 2 20.5355 3.46447C22 4.92893 22 7.28595 22 12C22 16.714 22 19.0711 20.5355 20.5355C19.0711 22 16.714 22 12 22Z"/></g>"###;
    Wrench, "wrench", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M17.7418 9.01595L19.5304 7.22725C19.805 6.95275 20.2136 6.86185 20.5786 6.99435C20.9436 7.12675 21.1989 7.45855 21.2335 7.84525C21.3995 9.70145 20.6313 11.5185 19.1842 12.6927C17.7371 13.8669 15.8007 14.2443 14.0185 13.6994C13.6052 13.506 12.6506 13.6828 11.5192 14.8141C10.5293 15.8041 11.3424 16.6172 10.3525 17.6072L7.52407 20.4356C6.43057 21.5291 4.65767 21.5291 3.56427 20.4356C2.47077 19.3422 2.47077 17.5693 3.56427 16.4758L6.39267 13.6474C7.38267 12.6575 8.19577 13.4706 9.18577 12.4807C10.3171 11.3493 10.4939 10.3947 10.3005 9.98145C9.75557 8.19925 10.133 6.26285 11.3072 4.81575C12.4814 3.36865 14.2985 2.60045 16.1547 2.76645C16.5414 2.80105 16.8732 3.05635 17.0056 3.42135C17.1381 3.78635 17.0472 4.19495 16.7727 4.46955L14.984 6.25815C14.2225 7.01975 14.2225 8.25435 14.984 9.01595C15.7456 9.77745 16.9802 9.77745 17.7418 9.01595Z"/><path d="M5.54395 18.4558H5.54405"/></g>"###;
    Zap, "zap", r###"<path fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5" d="M8.73167 5.77133L5.66953 9.91436C4.3848 11.6526 3.74244 12.5217 4.09639 13.205C4.10225 13.2164 4.10829 13.2276 4.1145 13.2387C4.48945 13.9117 5.59888 13.9117 7.81775 13.9117C9.05079 13.9117 9.6673 13.9117 10.054 14.2754L10.074 14.2946C10.4526 14.6662 10.4526 15.2585 10.4526 16.4433L10.4525 16.7528C10.4525 20.0375 10.4525 21.6798 11.3758 21.9628C12.2992 22.2458 13.2889 20.9067 15.2683 18.2287L18.3304 14.0857C19.6152 12.3475 20.2576 11.4784 19.9036 10.795C19.8977 10.7837 19.8917 10.7724 19.8855 10.7613C19.5106 10.0884 18.4011 10.0884 16.1822 10.0884C14.9492 10.0884 14.3327 10.0884 13.946 9.72466L13.926 9.70541C13.5474 9.33386 13.5474 8.74151 13.5474 7.55682V7.24712C13.5474 3.96249 13.5474 2.32018 12.6241 2.03721C11.7007 1.75425 10.711 3.09327 8.73167 5.77133Z"/>"###;
    Menu, "menu", r###"<path fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5" d="M4 6H20M4 12H20M4 18H20"/>"###;
    Info, "info", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><circle cx="12" cy="12" r="10"/><path d="M12 11V17"/><path stroke-linejoin="round" d="M12 7.5H12.0001"/></g>"###;
    HelpCircle, "help-circle", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><circle cx="12" cy="12" r="10"/><path d="M9.5 9.5C9.5 8.1 10.6 7 12 7C13.4 7 14.5 8.1 14.5 9.5C14.5 10.6 13.8 11.3 13 11.8C12.4 12.2 12 12.7 12 13.5V14"/><path stroke-linejoin="round" d="M12 17H12.0001"/></g>"###;
    CircleX, "circle-x", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><circle cx="12" cy="12" r="10"/><path d="M15 9L9 15M9 9L15 15"/></g>"###;
    CirclePlus, "circle-plus", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><circle cx="12" cy="12" r="10"/><path d="M12 8V16M8 12H16"/></g>"###;
    CircleMinus, "circle-minus", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><circle cx="12" cy="12" r="10"/><path d="M8 12H16"/></g>"###;
    Minus, "minus", r###"<path fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5" d="M4 12H20"/>"###;
    Home, "home", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M3 10.5L12 3L21 10.5"/><path d="M5 9V19C5 20.1 5.9 21 7 21H17C18.1 21 19 20.1 19 19V9"/><path d="M10 21V15H14V21"/></g>"###;
    Bell, "bell", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M6 9C6 5.7 8.7 3 12 3C15.3 3 18 5.7 18 9V13L20 16H4L6 13Z"/><path d="M10 19C10 20.1 10.9 21 12 21C13.1 21 14 20.1 14 19"/></g>"###;
    User, "user", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><circle cx="12" cy="8" r="4"/><path d="M4 21C4 17 7.6 14 12 14C16.4 14 20 17 20 21"/></g>"###;
    Users, "users", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><circle cx="9" cy="8" r="3.5"/><path d="M2 20C2 16.5 5 14 9 14C13 14 16 16.5 16 20"/><path d="M16 4.5C17.9 4.5 19.5 6.1 19.5 8C19.5 9.9 17.9 11.5 16 11.5"/><path d="M18 14C20.4 14.6 22 16.9 22 20"/></g>"###;
    Heart, "heart", r###"<path fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M12 20C12 20 3 15.2 3 9.2C3 6.3 5.2 4 8 4C9.7 4 11.2 4.9 12 6.3C12.8 4.9 14.3 4 16 4C18.8 4 21 6.3 21 9.2C21 15.2 12 20 12 20Z"/>"###;
    Star, "star", r###"<path fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M12 3L14.7 8.6L20.8 9.5L16.4 13.8L17.4 19.9L12 17L6.6 19.9L7.6 13.8L3.2 9.5L9.3 8.6Z"/>"###;
    Link, "link", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M10 14C11.6 15.6 14.1 15.6 15.7 14L18.7 11C20.3 9.4 20.3 6.9 18.7 5.3C17.1 3.7 14.6 3.7 13 5.3L12 6.3"/><path d="M14 10C12.4 8.4 9.9 8.4 8.3 10L5.3 13C3.7 14.6 3.7 17.1 5.3 18.7C6.9 20.3 9.4 20.3 11 18.7L12 17.7"/></g>"###;
    ExternalLink, "external-link", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M14 4H20V10"/><path d="M20 4L11 13"/><path d="M18 14V18C18 19.1 17.1 20 16 20H6C4.9 20 4 19.1 4 18V8C4 6.9 4.9 6 6 6H10"/></g>"###;
    ArrowUpRight, "arrow-up-right", r###"<path fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M6 18L18 6M8 6H18V16"/>"###;
    LogOut, "log-out", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M9 20H6C4.9 20 4 19.1 4 18V6C4 4.9 4.9 4 6 4H9"/><path d="M16 16L20 12L16 8"/><path d="M20 12H9"/></g>"###;
    LogIn, "log-in", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M15 4H18C19.1 4 20 4.9 20 6V18C20 19.1 19.1 20 18 20H15"/><path d="M10 16L14 12L10 8"/><path d="M14 12H3"/></g>"###;
    Monitor, "monitor", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><rect x="2" y="3" width="20" height="14" rx="2"/><path d="M8 21H16M12 17V21"/></g>"###;
    Smile, "smile", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><circle cx="12" cy="12" r="10"/><path d="M8 14C9 15.5 10.4 16 12 16C13.6 16 15 15.5 16 14"/><path stroke-width="2" d="M9 9.5H9.0001M15 9.5H15.0001"/></g>"###;
    Upload, "upload", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M12 15V3M7 8L12 3L17 8"/><path d="M4 15V19C4 20.1 4.9 21 6 21H18C19.1 21 20 20.1 20 19V15"/></g>"###;
    Download, "download", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M12 3V15M7 10L12 15L17 10"/><path d="M4 15V19C4 20.1 4.9 21 6 21H18C19.1 21 20 20.1 20 19V15"/></g>"###;
    Filter, "filter", r###"<path fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M3 5H21L14 13V19L10 21V13Z"/>"###;
    Grid, "grid", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><rect x="3" y="3" width="7" height="7" rx="1.5"/><rect x="14" y="3" width="7" height="7" rx="1.5"/><rect x="3" y="14" width="7" height="7" rx="1.5"/><rect x="14" y="14" width="7" height="7" rx="1.5"/></g>"###;
    List, "list", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><path d="M9 6H20M9 12H20M9 18H20"/><path stroke-width="2.5" d="M4.5 6H4.5001M4.5 12H4.5001M4.5 18H4.5001"/></g>"###;
    Lock, "lock", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><rect x="4" y="10" width="16" height="11" rx="2"/><path d="M8 10V7C8 4.8 9.8 3 12 3C14.2 3 16 4.8 16 7V10"/></g>"###;
    Unlock, "unlock", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><rect x="4" y="10" width="16" height="11" rx="2"/><path d="M8 10V7C8 4.8 9.8 3 12 3C13.6 3 14.9 3.9 15.6 5.2"/></g>"###;
    Refresh, "refresh", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M20 11C19.5 7 16.1 4 12 4C9.1 4 6.6 5.5 5.2 7.8M4 4V8H8"/><path d="M4 13C4.5 17 7.9 20 12 20C14.9 20 17.4 18.5 18.8 16.2M20 20V16H16"/></g>"###;
    Share, "share", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><circle cx="18" cy="5" r="3"/><circle cx="6" cy="12" r="3"/><circle cx="18" cy="19" r="3"/><path d="M8.6 13.5L15.4 17.5M15.4 6.5L8.6 10.5"/></g>"###;
    Bookmark, "bookmark", r###"<path fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M6 5C6 3.9 6.9 3 8 3H16C17.1 3 18 3.9 18 5V21L12 17L6 21Z"/>"###;
    TagIcon, "tag", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M3 12V4C3 3.4 3.4 3 4 3H12L21 12L12 21Z"/><circle cx="7.5" cy="7.5" r="1.5"/></g>"###;
    Image, "image", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><rect x="3" y="3" width="18" height="18" rx="2"/><circle cx="9" cy="9" r="2"/><path d="M21 15L16 10L5 21"/></g>"###;
    Video, "video", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><rect x="2" y="6" width="14" height="12" rx="2"/><path d="M16 10L22 7V17L16 14"/></g>"###;
    Phone, "phone", r###"<path fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M5 4H9L11 9L8.5 10.5C9.6 12.7 11.3 14.4 13.5 15.5L15 13L20 15V19C20 20.1 19.1 21 18 21C9.7 21 3 14.3 3 6C3 4.9 3.9 4 5 4Z"/>"###;
    MapPin, "map-pin", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M12 21C12 21 5 14.9 5 10C5 6.1 8.1 3 12 3C15.9 3 19 6.1 19 10C19 14.9 12 21 12 21Z"/><circle cx="12" cy="10" r="2.5"/></g>"###;
    Palette, "palette", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M12 3C7 3 3 7 3 12C3 17 7 21 12 21C13 21 13.5 20.3 13.5 19.5C13.5 19.1 13.3 18.7 13.1 18.4C12.8 18.1 12.7 17.7 12.7 17.3C12.7 16.5 13.4 15.8 14.2 15.8H16C18.8 15.8 21 13.6 21 10.8C21 6.4 17 3 12 3Z"/><circle cx="7.5" cy="11" r="1"/><circle cx="10" cy="7" r="1"/><circle cx="15" cy="7.5" r="1"/></g>"###;
    Sparkle, "sparkle", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M11 3C11.6 8 13 9.4 18 10C13 10.6 11.6 12 11 17C10.4 12 9 10.6 4 10C9 9.4 10.4 8 11 3Z"/><path d="M19 15V21M16 18H22"/></g>"###;
    Cloud, "cloud", r###"<path fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M7 19C4.2 19 2 16.8 2 14C2 11.4 4 9.3 6.5 9C7.4 6.1 10 4 13 4C16.9 4 20 7.1 20 11C21.2 11.7 22 13.1 22 14.5C22 17 20 19 17.5 19Z"/>"###;
    DotsVertical, "dots-vertical", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><circle cx="12" cy="5" r="2"/><circle cx="12" cy="12" r="2"/><circle cx="12" cy="19" r="2"/></g>"###;
    ChevronsUpDown, "chevrons-up-down", r###"<path fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M7 15L12 20L17 15M7 9L12 4L17 9"/>"###;
    ArrowUpDown, "arrow-up-down", r###"<path fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M7 4V20M3 8L7 4L11 8M17 20V4M13 16L17 20L21 16"/>"###;
    Building, "building", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M4 21V5C4 3.9 4.9 3 6 3H14C15.1 3 16 3.9 16 5V21"/><path d="M16 9H18C19.1 9 20 9.9 20 11V21"/><path d="M2 21H22M8 7H12M8 11H12M8 15H12"/></g>"###;
    CreditCard, "credit-card", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><rect x="2" y="5" width="20" height="14" rx="2"/><path d="M2 10H22M6 15H10"/></g>"###;
    ShoppingCart, "shopping-cart", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M3 4H5L7.5 15H18L20.5 7H6"/><circle cx="9" cy="19.5" r="1.5"/><circle cx="17" cy="19.5" r="1.5"/></g>"###;
    Store, "store", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M4 11V20H20V11"/><path d="M3 7L5 3H19L21 7V8C21 9.7 19.7 11 18 11C16.3 11 15 9.7 15 8C15 9.7 13.7 11 12 11C10.3 11 9 9.7 9 8C9 9.7 7.7 11 6 11C4.3 11 3 9.7 3 8Z"/><path d="M10 20V15H14V20"/></g>"###;
    Layers, "layers", r###"<path fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M12 3L21 8L12 13L3 8ZM3 12L12 17L21 12M3 16L12 21L21 16"/>"###;
    Layout, "layout", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><rect x="3" y="3" width="18" height="18" rx="2"/><path d="M3 9H21M9 9V21"/></g>"###;
    Hash, "hash", r###"<path fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5" d="M5 9H19M5 15H19M10 4L8 20M16 4L14 20"/>"###;
    AtSign, "at-sign", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><circle cx="12" cy="12" r="4"/><path d="M16 8V13C16 14.7 17.3 16 19 16C20.7 16 22 14.7 22 13V12C22 6.5 17.5 2 12 2C6.5 2 2 6.5 2 12C2 17.5 6.5 22 12 22C14.1 22 16.1 21.3 17.7 20.2"/></g>"###;
    Flag, "flag", r###"<path fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M5 21V4M5 4H18L15.5 8.5L18 13H5"/>"###;
    Gift, "gift", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><rect x="3" y="8" width="18" height="4" rx="1"/><path d="M5 12V20H19V12M12 8V20"/><path d="M12 8C10 8 7.5 7 7.5 5C7.5 3.9 8.4 3 9.5 3C11 3 12 5 12 8C12 5 13 3 14.5 3C15.6 3 16.5 3.9 16.5 5C16.5 7 14 8 12 8Z"/></g>"###;
    ThumbsUp, "thumbs-up", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M7 10V21H4V10Z"/><path d="M7 10L11 3C12.4 3 13.5 4.1 13.5 5.5V9H19C20.2 9 21.2 10.1 21 11.3L19.6 18.8C19.4 20 18.3 21 17.1 21H7"/></g>"###;
    Message, "message", r###"<path fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M4 6C4 4.9 4.9 4 6 4H18C19.1 4 20 4.9 20 6V15C20 16.1 19.1 17 18 17H9L4 21Z"/>"###;
    Sliders, "sliders", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><path d="M4 6H14M18 6H20M4 12H8M12 12H20M4 18H12M16 18H20"/><circle cx="16" cy="6" r="2"/><circle cx="10" cy="12" r="2"/><circle cx="14" cy="18" r="2"/></g>"###;
    Contrast, "contrast", r###"<g stroke="#000" stroke-width="1.5"><circle cx="12" cy="12" r="9" fill="none"/><path d="M12 3C17 3 21 7 21 12C21 17 17 21 12 21Z" fill="#000"/></g>"###;
    TrendingUp, "trending-up", r###"<path fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M3 17L9 11L13 15L21 7M15 7H21V13"/>"###;
    TrendingDown, "trending-down", r###"<path fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M3 7L9 13L13 9L21 17M15 17H21V11"/>"###;
    Save, "save", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M5 3H16L21 8V19C21 20.1 20.1 21 19 21H5C3.9 21 3 20.1 3 19V5C3 3.9 3.9 3 5 3Z"/><path d="M7 3V8H15V3M7 21V14H17V21"/></g>"###;
    CommandKey, "command", r###"<path fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M9 9V6C9 4.3 7.7 3 6 3C4.3 3 3 4.3 3 6C3 7.7 4.3 9 6 9H18C19.7 9 21 7.7 21 6C21 4.3 19.7 3 18 3C16.3 3 15 4.3 15 6V18C15 19.7 16.3 21 18 21C19.7 21 21 19.7 21 18C21 16.3 19.7 15 18 15H6C4.3 15 3 16.3 3 18C3 19.7 4.3 21 6 21C7.7 21 9 19.7 9 18Z"/>"###;
    TypeIcon, "type", r###"<path fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M4 7V4H20V7M12 4V20M9 20H15"/>"###;
    Cube, "cube", r###"<path fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M12 2L21 7V17L12 22L3 17V7ZM3 7L12 12L21 7M12 12V22"/>"###;
    Target, "target", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-width="1.5"><circle cx="12" cy="12" r="10"/><circle cx="12" cy="12" r="6"/><circle cx="12" cy="12" r="2"/></g>"###;
    ZoomIn, "zoom-in", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><circle cx="11.5" cy="11.5" r="9.5"/><path d="M18.2168 18.2178L21.9994 22.0004"/><path d="M8.5 11.5H14.5M11.5 8.5V14.5"/></g>"###;
    ZoomOut, "zoom-out", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><circle cx="11.5" cy="11.5" r="9.5"/><path d="M18.2168 18.2178L21.9994 22.0004"/><path d="M8.5 11.5H14.5"/></g>"###;
    ChevronsLeft, "chevrons-left", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M18 5L12 12L18 19M12 5L6 12L12 19"/></g>"###;
    ChevronsRight, "chevrons-right", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M6 5L12 12L6 19M12 5L18 12L12 19"/></g>"###;
    ArrowUpLeft, "arrow-up-left", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M18 18L6 6M6 15V6H15"/></g>"###;
    ArrowDownLeft, "arrow-down-left", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M18 6L6 18M6 9V18H15"/></g>"###;
    ArrowDownRight, "arrow-down-right", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M6 6L18 18M18 9V18H9"/></g>"###;
    AlignLeft, "align-left", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M3 6H21M3 10H15M3 14H21M3 18H15"/></g>"###;
    AlignCenter, "align-center", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M3 6H21M6 10H18M3 14H21M6 18H18"/></g>"###;
    AlignRight, "align-right", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M3 6H21M9 10H21M3 14H21M9 18H21"/></g>"###;
    Undo, "undo", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M9 14L4 9L9 4"/><path d="M4 9H14.5C17.5376 9 20 11.4624 20 14.5C20 17.5376 17.5376 20 14.5 20H11"/></g>"###;
    Redo, "redo", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M15 14L20 9L15 4"/><path d="M20 9H9.5C6.46243 9 4 11.4624 4 14.5C4 17.5376 6.46243 20 9.5 20H13"/></g>"###;
    Clipboard, "clipboard", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M16 4H17C18.6569 4 20 5.34315 20 7V19C20 20.6569 18.6569 22 17 22H7C5.34315 22 4 20.6569 4 19V7C4 5.34315 5.34315 4 7 4H8"/><path d="M9 2H15C15.5523 2 16 2.44772 16 3V5C16 5.55228 15.5523 6 15 6H9C8.44772 6 8 5.55228 8 5V3C8 2.44772 8.44772 2 9 2Z"/></g>"###;
    Wifi, "wifi", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M2 8.5C7.5 3.83 16.5 3.83 22 8.5"/><path d="M5 12C9 8.67 15 8.67 19 12"/><path d="M8.5 15.5C10.5 13.83 13.5 13.83 15.5 15.5"/><path d="M12 19.5H12.0001"/></g>"###;
    Battery, "battery", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M6 7H15C16.6569 7 18 8.34315 18 10V14C18 15.6569 16.6569 17 15 17H6C4.34315 17 3 15.6569 3 14V10C3 8.34315 4.34315 7 6 7Z"/><path d="M21 10.5V13.5"/><path d="M6.5 10.5V13.5M9.5 10.5V13.5"/></g>"###;
    Printer, "printer", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M7 9V3H17V9"/><path d="M7 18H5C3.89543 18 3 17.1046 3 16V11C3 9.89543 3.89543 9 5 9H19C20.1046 9 21 9.89543 21 11V16C21 17.1046 20.1046 18 19 18H17"/><path d="M7 14H17V21H7V14Z"/></g>"###;
    Move, "move", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M12 2V22M2 12H22"/><path d="M9 5L12 2L15 5M9 19L12 22L15 19M5 9L2 12L5 15M19 9L22 12L19 15"/></g>"###;
    Bold, "bold", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M6 4H13C15.2091 4 17 5.79086 17 8C17 10.2091 15.2091 12 13 12H6V4Z"/><path d="M6 12H14C16.2091 12 18 13.7909 18 16C18 18.2091 16.2091 20 14 20H6V12Z"/></g>"###;
    Italic, "italic", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M10 4H19M5 20H14M15 4L9 20"/></g>"###;
    Underline, "underline", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M6 4V10C6 13.3137 8.68629 16 12 16C15.3137 16 18 13.3137 18 10V4"/><path d="M4 20H20"/></g>"###;
    Strikethrough, "strikethrough", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M4 12H20"/><path d="M17 7.5C16.5 5.5 14.5 4 12 4C9.23858 4 7 5.79086 7 8C7 9.6 8 10.8 10 11.5M8 16.5C8.5 18.5 10.5 20 12.5 20C15.2614 20 17.5 18.2091 17.5 16C17.5 15 17.2 14.2 16.6 13.5"/></g>"###;
    Unlink, "unlink", r###"<g fill="none" stroke="#000" stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5"><path d="M9.5 6.5L10.8 5.2C12.9 3.1 16.4 3.1 18.5 5.2C20.6 7.3 20.6 10.8 18.5 12.9L17.2 14.2"/><path d="M14.5 17.5L13.2 18.8C11.1 20.9 7.6 20.9 5.5 18.8C3.4 16.7 3.4 13.2 5.5 11.1L6.8 9.8"/><path d="M3 3L21 21"/></g>"###;
}

impl Builtin {
    /// The drawing points a way along the line of text, so that it is turned about in an
    /// element laid out right to left: the arrows and chevrons that go left and right, Send, log
    /// in and out, and undo and redo.
    pub fn points(self) -> bool {
        matches!(
            self,
            Builtin::ChevronLeft
                | Builtin::ChevronRight
                | Builtin::ArrowLeft
                | Builtin::ArrowRight
                | Builtin::Send
                | Builtin::LogIn
                | Builtin::LogOut
                | Builtin::ChevronsLeft
                | Builtin::ChevronsRight
                | Builtin::Undo
                | Builtin::Redo
        )
    }

    /// The drawing as SVG source (24×24 grid, 1.5 px strokes, with subtle
    /// optical padding so strokes never clip at small sizes like 12 px).
    pub fn svg(self) -> String {
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\"><g transform=\"translate(1.2 1.2) scale(0.9)\">{}</g></svg>",
            self.body()
        )
    }

    /// The parsed icon, made the first time it is asked for and shared after. An icon the app
    /// gave under this one's name ([`provide_icons`]) is drawn in its place.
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
        if let Some(own) = provided_icon(self.name()) {
            return own;
        }
        SET[Builtin::ALL
            .iter()
            .position(|b| *b == self)
            .expect("every built-in is in ALL")]
        .clone()
    }
}

/// The icons the app gave by name, over the built-in set; `None` until it gives some, so the
/// built-ins cost one atomic read.
static PROVIDED: RwLock<Option<HashMap<String, Icon>>> = RwLock::new(None);
static ANY_PROVIDED: AtomicBool = AtomicBool::new(false);

/// Gives the app's own icons by name, in place of the ones given before. A name a [`Builtin`]
/// has (`"close"`, `"menu"`) replaces that built-in wherever it is drawn, in the kit's parts
/// too; another name adds an icon that [`named_icon`] finds. An empty list goes back to the
/// built-in set. The views that run after it draw the new icons. An icon that stands in for a
/// built-in that points a way (an arrow, a chevron) is turned about in right-to-left layouts as
/// that built-in is ([`Icon::mirrorable`]).
pub fn provide_icons(icons: impl IntoIterator<Item = (String, Icon)>) {
    let map: HashMap<String, Icon> = icons
        .into_iter()
        .map(|(name, icon)| {
            let points = !icon.mirrors() && Builtin::from_name(&name).is_some_and(Builtin::points);
            let icon = if points { icon.mirrorable() } else { icon };
            (name, icon)
        })
        .collect();
    let any = !map.is_empty();
    *PROVIDED.write().unwrap_or_else(|e| e.into_inner()) = any.then_some(map);
    ANY_PROVIDED.store(any, Ordering::Release);
}

/// The icon the app gave under `name`, if it gave one.
pub fn provided_icon(name: &str) -> Option<Icon> {
    if !ANY_PROVIDED.load(Ordering::Acquire) {
        return None;
    }
    PROVIDED
        .read()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .and_then(|m| m.get(name).cloned())
}

/// The icon called `name`: the app's own ([`provide_icons`]) first, then the built-in of that
/// name or alias ([`Builtin::from_name`]).
pub fn named_icon(name: &str) -> Option<Icon> {
    provided_icon(name).or_else(|| Builtin::from_name(name).map(Builtin::icon))
}

impl From<Builtin> for Icon {
    fn from(b: Builtin) -> Icon {
        b.icon()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pre_parse_guard_rejects_exponential_use_bomb_quickly() {
        let mut svg =
            String::from(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><defs>"##);
        svg.push_str(r##"<rect id="g0" width="1" height="1"/>"##);
        for i in 1..=8 {
            svg.push_str(&format!(r##"<g id="g{i}">"##));
            for _ in 0..10 {
                svg.push_str(&format!(r##"<use href="#g{}"/>"##, i - 1));
            }
            svg.push_str("</g>");
        }
        svg.push_str(r##"</defs><use href="#g8"/></svg>"##);
        assert!(svg.len() < 4096);
        let t0 = std::time::Instant::now();
        let err = validate_svg_structure(&svg).expect_err("10^8 bomb must fail pre-parse");
        let elapsed = t0.elapsed();
        assert!(err.contains("nodes"), "unexpected error: {err}");
        assert!(
            elapsed.as_millis() < 100,
            "pre-parse guard took too long: {elapsed:?}"
        );
    }

    #[test]
    fn pre_parse_guard_counts_namespaced_use_and_skips_comments_and_cdata() {
        let mut ns_bomb = String::from(
            r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:s="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><defs><rect id="r" width="1" height="1"/></defs>"##,
        );
        for _ in 0..300 {
            ns_bomb.push_str(r##"<s:use href="#r"/>"##);
        }
        ns_bomb.push_str("</svg>");
        assert!(validate_svg_structure(&ns_bomb).is_err());

        // Comments and CDATA containing `<use/>` must not count against MAX_USE_ELEMENTS.
        let mut commented =
            String::from(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><!--"##);
        for _ in 0..300 {
            commented.push_str(r##"<use href="#r"/>"##);
        }
        commented.push_str("--><![CDATA[");
        for _ in 0..300 {
            commented.push_str(r##"<s:use href="#r"/>"##);
        }
        commented.push_str(r##"]]><rect width="10" height="10"/></svg>"##);
        assert!(validate_svg_structure(&commented).is_ok());
    }

    #[test]
    fn pre_parse_guard_rejects_cycles_and_entity_obfuscated_bombs() {
        let self_cycle = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><defs><g id="a"><use href="#a"/></g></defs><use href="#a"/></svg>"##;
        assert!(validate_svg_structure(self_cycle).is_err());

        let mutual_cycle = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><defs><g id="a"><use xlink:href="#b"/></g><g id="b"><use href="#a"/></g></defs><use href="#a"/></svg>"##;
        assert!(validate_svg_structure(mutual_cycle).is_err());

        // Entity-obfuscated `#g{k}` in href still triggers the expansion guard.
        let mut obf =
            String::from(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><defs>"##);
        obf.push_str(r##"<rect id="g0" width="1" height="1"/>"##);
        for i in 1..=6 {
            obf.push_str(&format!(r##"<g id="g{i}">"##));
            for _ in 0..10 {
                obf.push_str(&format!(r##"<use href="&#35;g{}"/>"##, i - 1));
            }
            obf.push_str("</g>");
        }
        obf.push_str(r##"</defs><use href="&#x23;g6"/></svg>"##);
        assert!(validate_svg_structure(&obf).is_err());
    }
}
