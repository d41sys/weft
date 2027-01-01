//! What an SVG asks for before any of it is made: how much it comes to once every reference is
//! followed, and whether the numbers in its shapes are ones the parser can take. It is read with
//! the parsers of XML, CSS and paths the SVG library uses, so the two see the same document.
//!
//! Where the library picks one of several values, or reads a thing in a way of its own, this does
//! not copy how: it counts all of them, or refuses the document. An SVG that is counted for too
//! much is drawn by no one; one counted for too little hangs the app.

use std::collections::{HashMap, HashSet};

use resvg::usvg::roxmltree::{Document, Node};
use simplecss::{AttributeOperator, DeclarationTokenizer, PseudoClass, StyleSheet};
use svgtypes::IRI;

/// Elements nested deeper than this are refused, those of a reference inside what refers to them.
pub(super) const MAX_NESTING: usize = 48;
/// Largest permitted count of `<use>` elements.
const MAX_USE_ELEMENTS: usize = 256;
/// How much may be made: an element is `ELEMENT`, an arc 1, and so are 8 other segments of a path,
/// 4 bytes of its attributes and 16 selectors it is held against. What is referred to counts once
/// for every time it is made.
const MAX_MADE: u64 = 1 << 17;
/// Making an element takes some times as long as cutting an arc.
const ELEMENT: u64 = 6;
/// How many elements may be held against how many selectors in this file, with the steps up the
/// tree that takes.
const MAX_MATCHES: u64 = 1 << 22;
/// Longest text of all the style sheets together, and the most declarations times selectors in
/// it: the parser gives each selector of a list its own copy of the declarations.
const MAX_SHEETS: usize = 32 << 10;
const MAX_RULES: usize = 1 << 20;
/// How many elements a selector may name one inside another. Each is looked for from every place
/// the one before was found at.
const MAX_PARTS: u32 = 3;
/// Most bytes of declarations the rules may give the elements of this file.
const MAX_STYLED: usize = 1 << 24;
/// Longest `style` attribute. A mistake in one is looked for from its start.
const MAX_STYLE: usize = 4 << 10;
/// Longest value of an attribute that is neither the outline of a shape nor only carried along.
const MAX_VALUE: usize = 1 << 10;
/// Largest permitted number in an attribute, and radius of an arc. One that is too large for the
/// library's own numbers makes it panic. It cuts an
/// arc into more pieces the larger its radius is: some 50 at this one, and with one of 1e36 it takes
/// seconds and gigabytes.
const MAX_NUMBER: f64 = 1e9;

/// The namespaces whose attributes the SVG library reads, beside none.
const NAMESPACES: [&str; 3] = [
    "http://www.w3.org/2000/svg",
    "http://www.w3.org/1999/xlink",
    "http://www.w3.org/XML/1998/namespace",
];

/// An error for a document that would take too long, or too much memory, to parse.
pub(super) fn check(doc: &Document<'_>) -> Result<(), String> {
    // The same elements and the same text of them as the library reads.
    let styles: Vec<String> = doc
        .descendants()
        .filter(|n| n.tag_name().name() == "style")
        .filter(|n| {
            n.attribute("type")
                .is_none_or(|t| t.is_empty() || t.eq_ignore_ascii_case("text/css"))
        })
        .map(|n| {
            n.children()
                .filter(|c| c.is_text())
                .filter_map(|c| c.text())
                .collect()
        })
        .collect();
    let count = |byte: u8| -> usize {
        let of = |s: &String| s.bytes().filter(|b| *b == byte).count();
        styles.iter().map(of).sum::<usize>() + styles.len()
    };
    // Without the long pieces, which are pictures and fonts put in whole: those are passed over.
    let length = |s: &String| -> usize {
        let pieces = s.split([';', '{', '}', ',']).map(|p| p.len() + 1);
        pieces.filter(|n| *n <= MAX_VALUE).sum()
    };
    if styles.iter().map(length).sum::<usize>() > MAX_SHEETS
        || (count(b',') + count(b'{')).saturating_mul(count(b';')) > MAX_RULES
    {
        return Err("the style sheets are too long".into());
    }
    let mut sheet = StyleSheet::new();
    for text in &styles {
        sheet.parse_more(text);
    }
    // All the others are inside the outermost one.
    Source::read(doc, &sheet)?.weigh(0, 0).map(|_| ())
}

/// A paint or a marker, which an element takes from the one it is in.
#[derive(Clone, Copy, PartialEq)]
enum Inherited {
    Fill,
    Stroke,
    /// The first and the last corner of a path.
    Ends,
    /// Every corner between them.
    Middle,
}

const INHERITED: [Inherited; 4] = [
    Inherited::Fill,
    Inherited::Stroke,
    Inherited::Ends,
    Inherited::Middle,
];

struct Element {
    parent: Option<usize>,
    children: Vec<usize>,
    is_use: bool,
    /// A shape, which is filled, outlined and given markers.
    is_shape: bool,
    /// What it refers to other than by `inherited`.
    targets: Vec<usize>,
    /// Its own values of what an element takes from the one it is in.
    inherited: [Vec<usize>; 4],
    shape: Shape,
    /// Bytes of its text, its attributes and the declarations for it, without those of an outline.
    bytes: u64,
    /// Bytes of its outline, which are read once more for every copy.
    outline: u64,
}

/// The outline of an element.
#[derive(Clone, Copy, Default)]
struct Shape {
    arcs: u64,
    /// Its segments, an arc counted as the pieces it is cut into.
    segments: u64,
    /// The largest radius an attribute gives it.
    radius: f64,
}

/// What an element comes to, with all it holds and refers to.
#[derive(Clone, Copy)]
struct Weight {
    made: u64,
    segments: u64,
    depth: usize,
}

#[derive(Clone, Copy)]
enum Visit {
    Not,
    Now,
    Done(Weight),
}

struct Source {
    elements: Vec<Element>,
    visits: Vec<Visit>,
    /// Some element is copied by a `<use>`.
    copies: bool,
    /// A marker may be painted as the shape it is on, and then has the paints made once more.
    paints_as_shape: bool,
    /// What it takes to hold one element against all the selectors.
    matching: u64,
}

/// The elements with an id: `None` for an id that several have, where the library takes one of
/// them here and another there.
type Ids<'a> = HashMap<&'a str, Option<usize>>;

impl Source {
    fn read(doc: &Document<'_>, sheet: &StyleSheet<'_>) -> Result<Source, String> {
        // In the order of the document, so a parent comes before what it holds.
        let nodes: Vec<Node<'_, '_>> = doc.descendants().filter(Node::is_element).collect();
        let mut places = HashMap::with_capacity(nodes.len());
        let mut depths: Vec<usize> = Vec::with_capacity(nodes.len());
        let mut ids = Ids::new();
        let (mut uses, mut views) = (0usize, 0usize);
        for (at, node) in nodes.iter().enumerate() {
            places.insert(node.id(), at);
            let depth = node
                .parent_element()
                .map_or(1, |p| depths[places[&p.id()]] + 1);
            if depth > MAX_NESTING {
                return Err(too_deep());
            }
            depths.push(depth);
            for id in node.attributes().filter(|a| a.name() == "id") {
                ids.entry(id.value())
                    .and_modify(|held| *held = held.filter(|i| *i == at))
                    .or_insert(Some(at));
            }
            let name = node.tag_name().name();
            uses += usize::from(name == "use");
            views += usize::from(matches!(name, "svg" | "symbol"));
        }
        if uses > MAX_USE_ELEMENTS {
            return Err(format!(
                "more than {MAX_USE_ELEMENTS} `<use>` elements are not permitted"
            ));
        }
        // What one step of a selector may have to go through: the attributes of an element, the
        // words of the one it asks for, and the comments and texts before an element.
        let asked = asked_for(sheet);
        let words = nodes
            .iter()
            .flat_map(Node::attributes)
            .filter(|a| asked.contains(a.name()))
            .map(|a| a.value().len())
            .max();
        let mut longest = 0;
        for node in &nodes {
            longest = longest.max(node.attributes().len());
            let mut run = 0;
            for child in node.children() {
                run = if child.is_element() { 0 } else { run + 1 };
                longest = longest.max(run);
            }
        }
        let step = 1 + (words.unwrap_or(0) + longest) as u64 / 32;
        // A copy is as deep as all it is inside of.
        let deepest = match uses {
            0 => depths.iter().copied().max().unwrap_or(1),
            _ => MAX_NESTING,
        };
        let matching = matching(sheet, deepest as u64)?.saturating_mul(step);
        if matching.saturating_mul(nodes.len() as u64) > MAX_MATCHES {
            return Err("the style sheets have too many rules for its elements".into());
        }

        let mut styled = 0usize;
        let (mut relative, mut sets_font, mut paints_as_shape) = (false, false, false);
        let mut elements: Vec<Element> = Vec::with_capacity(nodes.len());
        for (at, node) in nodes.iter().enumerate() {
            let name = node.tag_name().name();
            let parent = node.parent_element().map(|p| places[&p.id()]);
            if let Some(parent) = parent {
                elements[parent].children.push(at);
            }
            // A comment in it is gone through as well, each time it is copied.
            let other = node.children().filter(|c| !c.is_element());
            let mut element = Element {
                parent,
                children: Vec::new(),
                is_use: name == "use",
                is_shape: matches!(
                    name,
                    "path" | "rect" | "circle" | "ellipse" | "line" | "polyline" | "polygon"
                ),
                targets: Vec::new(),
                inherited: Default::default(),
                shape: Shape::default(),
                bytes: other.map(|t| 4 + t.text().map_or(0, str::len) as u64).sum(),
                outline: 0,
            };
            let is_round = matches!(name, "circle" | "ellipse" | "rect");
            let mut own_relative = false;
            let mut declare = |name: &str, value: &str| {
                sets_font |= matches!(name, "font" | "font-size");
                own_relative |= is_round
                    && matches!(name, "r" | "rx" | "ry")
                    && ["%", "em", "ex"].iter().any(|u| value.contains(u));
                paints_as_shape |= value.contains("context-");
                element.declare(name, value, &ids)
            };
            for attribute in node.attributes() {
                let (name, space) = (attribute.name(), attribute.namespace());
                // These the library takes from any namespace.
                if matches!(name, "class" | "style" | "id")
                    || space.is_none_or(|n| NAMESPACES.contains(&n))
                {
                    declare(name, attribute.value())?;
                }
            }
            for rule in sheet
                .rules
                .iter()
                .filter(|r| r.selector.matches(&Css(*node)))
            {
                for d in &rule.declarations {
                    styled += d.name.len() + d.value.len() + 8;
                    if styled > MAX_STYLED {
                        return Err("the style sheets give its elements too much".into());
                    }
                    declare(d.name, d.value)?;
                }
            }
            for d in DeclarationTokenizer::from(node.attribute("style").unwrap_or_default()) {
                declare(d.name, d.value)?;
            }
            // The library is given no picture, and an `<a>` is a group.
            if matches!(
                name,
                "use"
                    | "tref"
                    | "linearGradient"
                    | "radialGradient"
                    | "pattern"
                    | "filter"
                    | "feImage"
            ) {
                for href in node.attributes().filter(|a| a.name() == "href") {
                    if let Ok(IRI(id)) = IRI::from_str(href.value()) {
                        element.targets.extend(holder(&ids, id)?);
                    }
                }
            }
            relative |= own_relative;
            if element.is_shape && !matches!(name, "path" | "polyline" | "polygon") {
                // Four corners, or as many arcs. The radius may be in inches, or of a large view.
                let radius = match own_relative {
                    true => MAX_NUMBER,
                    false => element.shape.radius * 100.0,
                };
                element.shape.segments += 2 + 4 * (1 + pieces(radius));
            }
            elements.push(element);
        }
        // Views and font sizes multiply from one element to the next, so what a part of one comes
        // to is known only where there is one view and no font size.
        if relative && (views > 1 || sets_font) {
            return Err(
                "a radius is relative to a view or a font size that is not the outermost".into(),
            );
        }
        Ok(Source {
            visits: vec![Visit::Not; elements.len()],
            elements,
            copies: uses > 0,
            paints_as_shape,
            matching,
        })
    }

    /// What the element at `at` comes to, where it is `outside` levels deep.
    fn weigh(&mut self, at: usize, outside: usize) -> Result<Weight, String> {
        match self.visits[at] {
            Visit::Now => return Err("an element refers to itself".into()),
            Visit::Done(weight) => {
                return if outside + weight.depth > MAX_NESTING {
                    Err(too_deep())
                } else {
                    Ok(weight)
                };
            }
            Visit::Not if outside >= MAX_NESTING => return Err(too_deep()),
            Visit::Not => self.visits[at] = Visit::Now,
        }
        let element = &self.elements[at];
        let Shape { arcs, segments, .. } = element.shape;
        let (is_use, is_shape) = (element.is_use, element.is_shape);
        let mut made = ELEMENT
            + arcs
            + segments / 8
            + element.bytes / 4
            + element.outline / 64
            + self.matching / 16;
        let mut all_segments = segments;
        let mut depth = 0;
        // What is made only where it is referred to counts here as well: a `<use>` copies it.
        for i in 0..self.elements[at].children.len() {
            let inner = self.weigh(self.elements[at].children[i], outside + 1)?;
            made = made.saturating_add(inner.made);
            all_segments = all_segments.saturating_add(inner.segments);
            depth = depth.max(inner.depth);
        }
        for i in 0..self.elements[at].targets.len() {
            let inner = self.weigh(self.elements[at].targets[i], outside + 1)?;
            made = made.saturating_add(inner.made);
            if is_use {
                all_segments = all_segments.saturating_add(inner.segments);
            }
            depth = depth.max(inner.depth);
        }
        // A shape has its paints and markers made for itself. What a `<use>` copies may take them
        // from the `<use>`, each of the shapes in it.
        if is_shape || is_use {
            // At most: what is made of paths counts here as well.
            let shapes = match is_shape {
                true => 1,
                false => made.div_ceil(ELEMENT),
            };
            let mut paints = 0u64;
            for kind in INHERITED {
                for target in self.inherited(at, kind) {
                    let inner = self.weigh(target, outside + 1)?;
                    let each = match kind {
                        Inherited::Fill | Inherited::Stroke => {
                            paints = paints.saturating_add(inner.made);
                            inner.made.saturating_mul(shapes)
                        }
                        Inherited::Ends | Inherited::Middle => {
                            let times = match kind {
                                Inherited::Middle => all_segments,
                                _ => shapes.saturating_mul(2),
                            };
                            let painted = match self.paints_as_shape {
                                // Each part of it may have both.
                                true => paints.saturating_mul(inner.made.div_ceil(ELEMENT)),
                                false => 0,
                            };
                            inner.made.saturating_add(painted).saturating_mul(times)
                        }
                    };
                    made = made.saturating_add(each);
                    depth = depth.max(inner.depth);
                }
            }
        }
        if made > MAX_MADE {
            return Err(format!(
                "the SVG expands to more than {} nodes, or to as much in paths and styles",
                MAX_MADE / ELEMENT
            ));
        }
        let weight = Weight {
            made,
            segments: all_segments,
            depth: depth + 1,
        };
        if outside + weight.depth > MAX_NESTING {
            return Err(too_deep());
        }
        self.visits[at] = Visit::Done(weight);
        Ok(weight)
    }

    /// What the element at `at` may refer to by `kind`: by itself, and by all it is in.
    fn inherited(&self, at: usize, kind: Inherited) -> Vec<usize> {
        let around = || std::iter::successors(Some(at), |&i| self.elements[i].parent);
        around()
            .flat_map(|i| &self.elements[i].inherited[kind as usize])
            .copied()
            // The library leaves out a marker on a path of that same marker. A copy of the path is
            // elsewhere, and has it.
            .filter(|target| self.copies || around().all(|i| i != *target))
            .collect()
    }
}

/// The names of the attributes the selectors ask for.
fn asked_for(sheet: &StyleSheet<'_>) -> HashSet<String> {
    let mut names = HashSet::new();
    for rule in &sheet.rules {
        // A class is written out as an attribute too: `[class~='a']`.
        for part in rule.selector.to_string().split('[').skip(1) {
            let name = part.split(['=', '~', '|', ']']).next();
            names.extend(name.map(str::to_owned));
        }
    }
    names
}

/// What it takes to hold one element, `deepest` levels deep, against every selector.
fn matching(sheet: &StyleSheet<'_>, deepest: u64) -> Result<u64, String> {
    let mut all = 0u64;
    for rule in &sheet.rules {
        let selector = rule.selector.to_string();
        // As it writes itself, only the parts one inside another have a lone space between them. A
        // space in a value counts for one more.
        let selector = selector.replace(" > ", ">").replace(" + ", "+");
        let inside = selector.matches(' ').count() as u32;
        if inside >= MAX_PARTS {
            return Err("a selector of a style sheet has too many parts".into());
        }
        let parts = 1 + selector.matches(['>', '+', '[', ':']).count() as u64;
        all = all.saturating_add(deepest.pow(inside).saturating_mul(parts));
    }
    Ok(all)
}

/// The one element with the id `id`, if there is one.
fn holder(ids: &Ids<'_>, id: &str) -> Result<Option<usize>, String> {
    match ids.get(id) {
        Some(None) => Err(format!(
            "`#{id}` is referred to, and more than one element has that id"
        )),
        Some(one) => Ok(*one),
        None => Ok(None),
    }
}

/// The elements the `url(#id)`s in `value` name. An error for one written in a way that the
/// library may read as something else.
fn targets(value: &str, ids: &Ids<'_>) -> Result<Vec<usize>, String> {
    let mut found = Vec::new();
    let mut rest = value;
    while let Some(after) = after_url(rest) {
        rest = after;
        if !after.trim_start().starts_with('(') {
            continue;
        }
        let (id, end) = after
            .strip_prefix('(')
            .and_then(|r| r.split_once(')'))
            .and_then(|(inside, end)| Some((plain_id(inside)?, end)))
            .ok_or("a reference is not written as `url(#id)`")?;
        found.extend(holder(ids, id)?);
        rest = end;
    }
    Ok(found)
}

/// What is after the next `url` in `text`, in capitals or not.
fn after_url(text: &str) -> Option<&str> {
    let at = text
        .as_bytes()
        .windows(3)
        .position(|w| w.eq_ignore_ascii_case(b"url"))?;
    Some(&text[at + 3..])
}

/// The id in `#id`, `'#id'` or `"#id"`, or `None` for anything less plain.
fn plain_id(text: &str) -> Option<&str> {
    let text = text.trim();
    let bare = ['\'', '"']
        .iter()
        .find_map(|q| text.strip_prefix(*q)?.strip_suffix(*q))
        .unwrap_or(text);
    let odd = |c: char| matches!(c, '(' | '\'' | '"' | '\\') || c.is_whitespace();
    bare.trim().strip_prefix('#').filter(|id| !id.contains(odd))
}

impl Element {
    /// Takes in one attribute or declaration. All the values of a name count, whichever wins.
    fn declare(&mut self, name: &str, value: &str, ids: &Ids<'_>) -> Result<(), String> {
        if matches!(name, "d" | "points") {
            self.outline += value.len() as u64;
        } else {
            // A picture put in whole is carried along, after what says its kind.
            let (read, carried) = match value.split_once(',') {
                Some((kind, picture)) if name == "href" => (kind, picture),
                _ => (value, ""),
            };
            self.bytes += (name.len() + read.len() + carried.len() / 16) as u64;
        }
        let most = match name {
            "d" | "points" | "href" | "class" | "id" | "title" => usize::MAX,
            "style" => MAX_STYLE,
            _ if name.starts_with("data-") || name.starts_with("aria-") => usize::MAX,
            _ => MAX_VALUE,
        };
        if value.len() > most {
            return Err(format!("the value of a `{name}` is over {most} bytes"));
        }
        if most == MAX_VALUE || matches!(name, "d" | "points") {
            self.measure(name, value)?;
        }
        let kinds: &[Inherited] = match name {
            "fill" => &[Inherited::Fill],
            "stroke" => &[Inherited::Stroke],
            "marker-start" | "marker-end" => &[Inherited::Ends],
            "marker-mid" => &[Inherited::Middle],
            "marker" => &[Inherited::Ends, Inherited::Middle],
            "clip-path" | "mask" | "filter" => {
                if value.trim() == "inherit" {
                    return Err(format!("a `{name}` that is inherited is not permitted"));
                }
                self.targets.extend(targets(value, ids)?);
                return Ok(());
            }
            _ => return Ok(()),
        };
        let found = targets(value, ids)?;
        for kind in kinds {
            self.inherited[*kind as usize].extend(&found);
        }
        Ok(())
    }

    /// Takes in the numbers in the value of an attribute, and the outline it may be.
    fn measure(&mut self, name: &str, value: &str) -> Result<(), String> {
        let mut count = 0;
        // Not those in a colour or an id: `#12e456`.
        let tokens = value
            .split(|c: char| c.is_whitespace() || matches!(c, ',' | '(' | ')' | '\'' | '"'))
            .filter(|token| !token.starts_with('#'));
        for number in tokens.flat_map(|token| numbers(token.as_bytes())) {
            count += 1;
            if number > MAX_NUMBER {
                return Err(format!("a number in `{name}` is over {MAX_NUMBER}"));
            }
            if matches!(name, "r" | "rx" | "ry") {
                self.shape.radius = self.shape.radius.max(number);
            }
        }
        match name {
            "d" => {
                let shape = outline(value)
                    .ok_or_else(|| format!("the radius of an arc comes to over {MAX_NUMBER}"))?;
                self.shape.arcs += shape.arcs;
                self.shape.segments += shape.segments;
            }
            "points" => self.shape.segments += count / 2 + 1,
            _ => {}
        }
        Ok(())
    }
}

fn too_deep() -> String {
    format!("elements nest deeper than {MAX_NESTING} levels")
}

/// How many pieces a full turn of this radius is cut into, to stay within 0.1 of it.
fn pieces(radius: f64) -> u64 {
    (1.1163 * radius / 0.1).powf(1.0 / 6.0).ceil().max(4.0) as u64
}

/// An element as the rules of a style sheet see it, the same way as in the SVG library.
struct Css<'a, 'input>(Node<'a, 'input>);

impl simplecss::Element for Css<'_, '_> {
    fn parent_element(&self) -> Option<Self> {
        self.0.parent_element().map(Css)
    }

    fn prev_sibling_element(&self) -> Option<Self> {
        self.0.prev_sibling_element().map(Css)
    }

    fn has_local_name(&self, name: &str) -> bool {
        self.0.tag_name().name() == name
    }

    fn attribute_matches(&self, name: &str, operator: AttributeOperator<'_>) -> bool {
        self.0.attribute(name).is_some_and(|v| operator.matches(v))
    }

    fn pseudo_class_matches(&self, class: PseudoClass<'_>) -> bool {
        matches!(class, PseudoClass::FirstChild) && self.prev_sibling_element().is_none()
    }
}

/// The segments of the path `d`, or `None` when an arc has a radius over `MAX_NUMBER`. An arc too
/// small to join its ends is made larger, by as much as half their distance over its shorter radius.
fn outline(d: &str) -> Option<Shape> {
    use svgtypes::PathSegment as P;
    let mut shape = Shape::default();
    let (mut start, mut at) = ((0.0, 0.0), (0.0, 0.0));
    // The parser of the SVG too draws a path up to its first mistake.
    for segment in svgtypes::PathParser::from(d).map_while(Result::ok) {
        shape.segments += 1;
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
                if short > 1e-5 {
                    let radius = long * (half / short).max(1.0);
                    if radius > MAX_NUMBER {
                        return None;
                    }
                    shape.arcs += 1;
                    shape.segments += pieces(radius);
                }
            }
        }
    }
    Some(shape)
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
