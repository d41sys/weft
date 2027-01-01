//! What an SVG asks for before any of it is made: how much it comes to once every reference is
//! followed, and whether the numbers in its shapes are ones the parser can take. It is read with
//! the parsers of XML, CSS and paths the SVG library uses, so the two see the same document.
//!
//! Where the library picks one of several values, or reads a thing in a way of its own, this does
//! not copy how: it counts all of them, or refuses the document. An SVG that is counted for too
//! much is drawn by no one; one counted for too little hangs the app.

use std::cell::Cell;
use std::collections::HashMap;

use resvg::usvg::roxmltree::{Document, Node};
use simplecss::{AttributeOperator, DeclarationTokenizer, PseudoClass, Rule, StyleSheet};
use svgtypes::IRI;

/// Elements nested deeper than this are refused, those of a reference inside what refers to them.
pub(super) const MAX_NESTING: usize = 48;
/// Largest permitted count of `<use>` elements.
const MAX_USE_ELEMENTS: usize = 256;
/// How much may be made: an element is `ELEMENT`, an arc 1, and so are 8 other segments of a path,
/// 4 bytes of its attributes and 64 steps of holding it against the selectors (`Css`). What is
/// referred to counts once for every time it is made.
const MAX_MADE: u64 = 1 << 17;
/// Making an element takes some times as long as cutting an arc.
const ELEMENT: u64 = 6;
/// Most steps it may take to hold every element of this file against every selector.
const MAX_MATCHES: u64 = 1 << 22;
/// Most declarations times selectors in the style sheets: the parser gives each selector of a list
/// its own copy of the declarations.
const MAX_RULES: usize = 1 << 20;
/// Most letters the parser may go through in the style sheets to say where a mistake is
/// (`mistakes`).
const MAX_MISTAKES: u64 = 200_000_000;
/// Most comments in the style sheets. One after another in a selector are each a call inside the one
/// before.
const MAX_COMMENTS: usize = 256;
/// Most spaces in a selector, one or two of which are at every step from one element to another.
/// Each step is one more call inside the one before.
const MAX_SPACES: usize = 128;
/// Most bytes of declarations the rules may give the elements of this file.
const MAX_STYLED: usize = 1 << 24;
/// Longest `style` attribute. A mistake in one is looked for from its start.
const MAX_STYLE: usize = 4 << 10;
/// Longest value of an attribute that is neither the outline of a shape nor only carried along.
/// What is not known to be one of those is held to this, so a new one of the library's is too.
const MAX_VALUE: usize = 1 << 10;
/// Largest permitted number in an attribute, and radius of an arc. One that is too large for the
/// library's own numbers makes it panic. It cuts an
/// arc into more pieces the larger its radius is: some 50 at this one, and with one of 1e36 it takes
/// seconds and gigabytes.
const MAX_NUMBER: f64 = 1e9;

/// Elements of SVG the library passes over, with their attributes. So it does all those of another
/// namespace.
const UNREAD: [&str; 9] = [
    "animate",
    "animateColor",
    "animateMotion",
    "animateTransform",
    "desc",
    "metadata",
    "script",
    "set",
    "title",
];

/// The namespaces whose attributes the SVG library reads, beside none. Of elements it reads only
/// those of the first, and of none.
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
    // None of them is without its mark, and one in a comment or a string counts as well. A sheet
    // may end in the middle of one. A `;` is no such mark: the parser goes without it.
    let count = |marks: &[u8]| -> usize {
        let of = |s: &String| 1 + s.bytes().filter(|b| marks.contains(b)).count();
        styles.iter().map(of).sum()
    };
    // A rule has one selector more than it has commas, so all the copies there can be are fewer
    // than this.
    let (selectors, declarations) = (count(b","), count(b":"));
    let wrong: u64 = styles.iter().map(|s| mistakes(s)).sum();
    let comments: usize = styles.iter().map(|s| s.matches("/*").count()).sum();
    if selectors.saturating_mul(declarations) > MAX_RULES
        || wrong > MAX_MISTAKES
        || comments > MAX_COMMENTS
    {
        return Err("the style sheets are too long".into());
    }
    let mut sheet = StyleSheet::new();
    for text in &styles {
        sheet.parse_more(text);
    }
    // As a selector writes itself: ` > ` between two of its steps.
    let spaces = |r: &Rule<'_>| r.selector.to_string().matches(' ').count();
    if sheet.rules.iter().any(|r| spaces(r) > MAX_SPACES) {
        return Err("a selector of a style sheet has too many parts".into());
    }
    // All the others are inside the outermost one.
    Source::read(doc, &sheet)?.weigh(0, 0).map(|_| ())
}

/// The most letters the parser may go through in this CSS to say where a mistake is: for each, all
/// that are before it. A selector, a declaration and a rule with an `@` may each end in one, and in
/// a value a `#` and a number are first tried as the start of a name. Each is made before the mark
/// of the next, so it counts as being there.
fn mistakes(css: &str) -> u64 {
    let (mut letters, mut before) = (0u64, b' ');
    for (at, byte) in css.bytes().enumerate() {
        let mark = match byte {
            b',' | b'{' | b':' | b'@' | b'#' | b'+' | b'.' => true,
            // Not those inside a name.
            b'-' => !(before.is_ascii_alphabetic() || before == b'_'),
            b'0'..=b'9' => !(before.is_ascii_alphanumeric() || matches!(before, b'_' | b'-')),
            _ => false,
        };
        if mark {
            letters += at as u64;
        }
        before = byte;
    }
    letters + css.len() as u64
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
    /// The steps it took to hold it against the selectors. A copy is held against them again, where
    /// it is in the file.
    steps: u64,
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
        let mut styled = 0usize;
        let mut all_steps = 0u64;
        let all_attributes: usize = nodes.iter().map(|n| n.attributes().len()).sum();
        let all = doc.descendants().count() + all_attributes;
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
                steps: 0,
            };
            // The library does not read these, whatever they say.
            let space = node.tag_name().namespace();
            if UNREAD.contains(&name) || space.is_some_and(|s| s != NAMESPACES[0]) {
                let all = node.attributes().map(|a| a.value().len() as u64);
                element.bytes += all.sum::<u64>();
                elements.push(element);
                continue;
            }
            // Each is looked at, of whatever namespace.
            element.bytes += node.attributes().len() as u64 / 2;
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
            // Each declaration is looked for in the attributes there are: a font as its 14 parts.
            let mut searches = 0u64;
            let parts = |name: &str| if name == "font" { 14 } else { 1 };
            let steps = Cell::new(0);
            for rule in &sheet.rules {
                steps.set(steps.get() + 1);
                let applies = rule.selector.matches(&Css(*node, &steps));
                if all_steps + steps.get() > MAX_MATCHES {
                    return Err("the style sheets have too many rules for its elements".into());
                }
                if !applies {
                    continue;
                }
                for d in &rule.declarations {
                    styled += d.name.len() + d.value.len() + 8;
                    if styled > MAX_STYLED {
                        return Err("the style sheets give its elements too much".into());
                    }
                    searches += parts(d.name);
                    declare(d.name, d.value)?;
                }
            }
            for d in DeclarationTokenizer::from(node.attribute("style").unwrap_or_default()) {
                searches += parts(d.name);
                declare(d.name, d.value)?;
            }
            element.bytes += searches * node.attributes().len() as u64 / 16;
            if name == "tref" {
                // It is looked for in all of the file, and again for every copy.
                element.bytes += (all / 16) as u64;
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
            element.steps = steps.get();
            all_steps += element.steps;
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
            + element.steps / 64;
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

/// The elements the `url(#id)`s in `value` name. One of another file names none, and is an error
/// when it is written in a way that the library may read as something else.
fn targets(value: &str, ids: &Ids<'_>) -> Result<Vec<usize>, String> {
    let mut found = Vec::new();
    let mut rest = value;
    while let Some(after) = after_url(rest) {
        rest = after;
        if !after.trim_start().starts_with('(') {
            continue;
        }
        let (link, end) = after
            .strip_prefix('(')
            .and_then(|r| r.split_once(')'))
            .and_then(|(inside, end)| Some((plain_link(inside)?, end)))
            .ok_or("a reference is not written as `url(#id)`")?;
        if let Some(id) = link.strip_prefix('#') {
            found.extend(holder(ids, id)?);
        }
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

/// The link in `#id`, `'#id'` or `"#id"`, or in `https://a.b/c#id` written in the same ways, and
/// `None` for anything less plain.
fn plain_link(text: &str) -> Option<&str> {
    let text = text.trim();
    let bare = ['\'', '"']
        .iter()
        .find_map(|q| text.strip_prefix(*q)?.strip_suffix(*q))
        .unwrap_or(text)
        .trim();
    let odd = |c: char| matches!(c, '(' | '\'' | '"' | '\\') || c.is_whitespace();
    let plain =
        bare.starts_with('#') || bare.starts_with("https://") || bare.starts_with("http://");
    (plain && !bare.contains(odd)).then_some(bare)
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
            if name == "style" {
                self.bytes += mistakes(value) / 64;
            }
        }
        let most = match name {
            "d" | "points" | "href" | "class" | "id" | "title" => usize::MAX,
            // Where a drawing program keeps its own file.
            "content" => usize::MAX,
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

/// An element as the rules of a style sheet see it, the same way as in the SVG library, and a count
/// of what looking at it took. Past `MAX_MATCHES` it matches nothing, and has no parent and nothing
/// before it, which ends the search.
struct Css<'a, 'input>(Node<'a, 'input>, &'a Cell<u64>);

impl Css<'_, '_> {
    fn took(&self, steps: usize) {
        self.1.set(self.1.get() + 1 + steps as u64 / 8);
    }

    fn goes_on(&self) -> bool {
        self.1.get() <= MAX_MATCHES
    }
}

impl simplecss::Element for Css<'_, '_> {
    fn parent_element(&self) -> Option<Self> {
        self.took(0);
        let parent = self.0.parent_element().filter(|_| self.goes_on());
        parent.map(|p| Css(p, self.1))
    }

    fn prev_sibling_element(&self) -> Option<Self> {
        // Past the comments and the texts before it.
        let mut passed = 0;
        let mut before = self.0.prev_siblings().skip(1).inspect(|_| passed += 1);
        let found = before.find(Node::is_element);
        drop(before);
        self.took(passed);
        found.filter(|_| self.goes_on()).map(|p| Css(p, self.1))
    }

    fn has_local_name(&self, name: &str) -> bool {
        self.took(name.len());
        self.0.tag_name().name() == name
    }

    fn attribute_matches(&self, name: &str, operator: AttributeOperator<'_>) -> bool {
        let value = self.0.attribute(name);
        // Names of one length are compared to the end.
        let same = self.0.attributes().filter(|a| a.name().len() == name.len());
        let names = same.count() * name.len() + self.0.attributes().len();
        self.took(names + value.map_or(0, str::len));
        self.goes_on() && value.is_some_and(|v| operator.matches(v))
    }

    fn pseudo_class_matches(&self, class: PseudoClass<'_>) -> bool {
        self.took(0);
        matches!(class, PseudoClass::FirstChild)
            && self.prev_sibling_element().is_none()
            && self.goes_on()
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
