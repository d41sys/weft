//! Diagrams: a supported fenced diagram is drawn as
//! elements, and any other text in such a fence stays the code block it was.
//!
//! What is read is a subset of the notation that is common in replies:
//!
//! - `flowchart` / `graph` with a direction (`TD`, `TB`, `BT`, `LR`, `RL`); nodes as `id`,
//!   `id[text]`, `id(text)`, `id([text])`, `id[[text]]`, `id((text))`, `id{text}`, `id{{text}}`
//!   and `id[/text/]`; links `-->`, `---`, `-.->`, `==>`, `<-->`, `--o`, `--x`, with text
//!   (`-->|text|` or `-- text -->`); chains (`A --> B --> C`), `A & B --> C`; `subgraph` ... `end`
//!   nested; comments, `style`, `classDef`, `class`, `linkStyle`, `click` and `direction` lines
//!   are read and not used.
//! - `sequenceDiagram` with `participant` / `actor` (and `as`), messages `->>`, `-->>`, `->`,
//!   `-->`, `-x`, `--x`, `-)`, `--)` (an activation mark `+` or `-` before the receiver is read
//!   and not drawn), `Note over|left of|right of`, `loop`, `alt` / `else`, `opt`, `par` / `and`,
//!   `critical` / `option`, `break` and `autonumber`.
//!
//! Anything else (a line that is not in this list, another kind of diagram, too many nodes) makes
//! the whole text "not a diagram", so a reader sees the code, which is true, and not a part of a
//! drawing, which is not.
//!
//! The flowchart is laid out in layers: the links are made to run one way (a link that closes a
//! cycle is turned about for the layering and drawn with its head where it was), every node takes
//! the layer after the last of those that lead to it, a link that skips layers passes through a
//! place in each, the order in a layer is swept to cross less, and nodes are put at the middle of
//! their neighbours. Links are drawn with right angles, between the layers. A subgraph is the box
//! round its nodes, which are kept next to each other in their layers. Text is not measured by the
//! core before a view is built, so the width of a line of text is estimated from its characters,
//! with room to spare; each box is its text's size and no more than that, and no more than a line
//! of the diagram is wrapped (a long label breaks at spaces).
//!
//! Both kinds are made into a `Scene` (boxes, segments, text, arrow heads, polygons: numbers and
//! the roles of colours, no elements) that `emit` turns into absolutely placed elements in a box
//! of the diagram's size, which scrolls along x where it is wider than the message.

use std::collections::HashMap;

use weft::{Align, Color, El, Icon, Justify, Role, Theme, col, el, icon, row, text};

use crate::view::Ctx;

/// A diagram of more nodes than this is code.
const MAX_NODES: usize = 150;
const MAX_EDGES: usize = 400;
const MAX_LEN: usize = 12_000;
/// Groups inside one another, deepest.
const MAX_GROUPS: usize = 40;
/// Dash elements emitted for one dashed segment, most.
const MAX_DASHES_PER_SEG: usize = 128;
/// Dash elements emitted across an entire diagram, most.
const MAX_TOTAL_DASHES: usize = 2_048;
/// Class suffixes (`:::name`) accepted on one node, most.
const MAX_NODE_CLASSES: usize = 8;

// ---- The model ----

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Diagram {
    Flow(Flow),
    Sequence(Sequence),
    Extra(crate::diagram_extra::Extra),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Dir {
    TopDown,
    BottomUp,
    LeftRight,
    RightLeft,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shape {
    Rect,
    Round,
    Stadium,
    Subroutine,
    Circle,
    Diamond,
    Hexagon,
    Slanted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Line {
    Solid,
    Dotted,
    Thick,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Head {
    None,
    Arrow,
    Circle,
    Cross,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Node {
    pub id: String,
    pub label: String,
    pub shape: Shape,
    pub group: Option<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Edge {
    pub from: usize,
    pub to: usize,
    pub label: String,
    pub line: Line,
    pub start: Head,
    pub end: Head,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Group {
    pub id: String,
    pub title: String,
    pub parent: Option<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Flow {
    pub dir: Dir,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    pub groups: Vec<Group>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Participant {
    pub id: String,
    pub label: String,
    pub actor: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tip {
    Arrow,
    Open,
    Cross,
    Async,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Step {
    Message {
        from: usize,
        to: usize,
        label: String,
        dashed: bool,
        tip: Tip,
    },
    Note {
        from: usize,
        /// The last participant it is over, or the same as `from`.
        to: usize,
        side: Side,
        text: String,
    },
    /// The start of a `loop`, `alt`, ...: its name and the text after it.
    Begin(String, String),
    /// `else`, `and`, `option`: the line across the block and its text.
    Branch(String),
    End,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    Over,
    Left,
    Right,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Sequence {
    pub people: Vec<Participant>,
    pub steps: Vec<Step>,
    pub numbered: bool,
}

// ---- Reading ----

/// The diagram in `src`, `None` where it is not one that is read here.
pub(crate) fn parse(src: &str) -> Option<Diagram> {
    if src.len() > MAX_LEN {
        return None;
    }
    let mut lines = src.lines().map(str::trim).peekable();
    // A front matter block (`---` ... `---`) and comments before the first line.
    if lines.peek() == Some(&"---") {
        lines.next();
        loop {
            match lines.next() {
                Some("---") => break,
                Some(_) => {}
                None => return None,
            }
        }
    }
    let head = loop {
        match lines.next()? {
            "" => {}
            l if l.starts_with("%%") => {}
            l => break l,
        }
    };
    let rest: Vec<&str> = lines.collect();
    let mut words = head.split_whitespace();
    match words.next()? {
        kw @ ("flowchart" | "graph") => {
            let dir = match words.next().map(|w| w.trim_end_matches(';')) {
                None | Some("TD") | Some("TB") => Dir::TopDown,
                Some("BT") => Dir::BottomUp,
                Some("LR") => Dir::LeftRight,
                Some("RL") => Dir::RightLeft,
                Some(_) => return None,
            };
            let _ = kw;
            if words.next().is_some() {
                return None;
            }
            flow(dir, &rest).map(Diagram::Flow)
        }
        "sequenceDiagram" if words.next().is_none() => sequence(&rest).map(Diagram::Sequence),
        other if words.next().is_none() => {
            crate::diagram_extra::parse(other, &rest).map(Diagram::Extra)
        }
        _ => None,
    }
}

/// A cursor over one statement.
struct Cur<'a> {
    s: &'a str,
    i: usize,
}

impl<'a> Cur<'a> {
    fn rest(&self) -> &'a str {
        &self.s[self.i..]
    }

    fn eat(&mut self, p: &str) -> bool {
        if self.rest().starts_with(p) {
            self.i += p.len();
            true
        } else {
            false
        }
    }

    fn space(&mut self) {
        while self.rest().starts_with([' ', '\t']) {
            self.i += 1;
        }
    }

    fn done(&self) -> bool {
        self.i >= self.s.len()
    }

    fn id(&mut self) -> Option<&'a str> {
        let r = self.rest();
        let n = r
            .char_indices()
            .find(|(_, c)| !(c.is_alphanumeric() || *c == '_'))
            .map_or(r.len(), |(i, _)| i);
        if n == 0 {
            return None;
        }
        self.i += n;
        Some(&r[..n])
    }
}

fn clean(label: &str) -> String {
    let t = label.trim();
    let t = t
        .strip_prefix('"')
        .and_then(|t| t.strip_suffix('"'))
        .unwrap_or(t);
    let t = t
        .strip_prefix("`")
        .and_then(|t| t.strip_suffix('`'))
        .unwrap_or(t);
    let mut out = String::with_capacity(t.len());
    let mut rest = t;
    while let Some(p) = rest.find('<') {
        out.push_str(&rest[..p]);
        let tail = &rest[p..];
        let lower = tail.get(..5).unwrap_or(tail).to_ascii_lowercase();
        if lower.starts_with("<br") {
            match tail.find('>') {
                Some(e) => {
                    out.push('\n');
                    rest = &tail[e + 1..];
                    continue;
                }
                None => {
                    out.push_str(tail);
                    rest = "";
                    break;
                }
            }
        }
        out.push('<');
        rest = &tail[1..];
    }
    out.push_str(rest);
    out.replace("#quot;", "\"")
        .replace("#amp;", "&")
        .replace("#lt;", "<")
        .replace("#gt;", ">")
        .trim()
        .to_string()
}

struct FlowReader {
    flow: Flow,
    index: HashMap<String, usize>,
    /// Groups still open, innermost last.
    open: Vec<usize>,
}

impl FlowReader {
    fn node(&mut self, id: &str, label: Option<(String, Shape)>) -> Option<usize> {
        if self.flow.groups.iter().any(|g| g.id == id) {
            // A link to a subgraph itself is not drawn here.
            return None;
        }
        let at = match self.index.get(id) {
            Some(&k) => k,
            None => {
                if self.flow.nodes.len() >= MAX_NODES {
                    return None;
                }
                let k = self.flow.nodes.len();
                self.flow.nodes.push(Node {
                    id: id.to_string(),
                    label: id.to_string(),
                    shape: Shape::Rect,
                    group: self.open.last().copied(),
                });
                self.index.insert(id.to_string(), k);
                k
            }
        };
        if let Some((label, shape)) = label {
            let n = &mut self.flow.nodes[at];
            n.label = label;
            n.shape = shape;
        }
        Some(at)
    }

    /// One node: its id and, in brackets of one of the kinds, its text.
    fn one(&mut self, c: &mut Cur<'_>) -> Option<usize> {
        c.space();
        let id = c.id()?;
        // Brackets, longest first.
        const OPEN: [(&str, &[&str], Shape); 12] = [
            ("(((", &[")))"], Shape::Circle),
            ("((", &["))"], Shape::Circle),
            ("([", &["])"], Shape::Stadium),
            ("[[", &["]]"], Shape::Subroutine),
            ("[(", &[")]"], Shape::Round),
            ("{{", &["}}"], Shape::Hexagon),
            ("[/", &["/]", "\\]"], Shape::Slanted),
            ("[\\", &["\\]", "/]"], Shape::Slanted),
            ("[", &["]"], Shape::Rect),
            ("(", &[")"], Shape::Round),
            ("{", &["}"], Shape::Diamond),
            (">", &["]"], Shape::Rect),
        ];
        let mut label = None;
        for (open, closes, shape) in OPEN {
            if c.eat(open) {
                let r = c.rest();
                // The closing bracket is the first one outside quotes.
                let mut quoted = false;
                let mut end = None;
                for (i, ch) in r.char_indices() {
                    if ch == '"' {
                        quoted = !quoted;
                    }
                    if !quoted && closes.iter().any(|cl| r[i..].starts_with(cl)) {
                        end = Some((
                            i,
                            closes
                                .iter()
                                .find(|cl| r[i..].starts_with(**cl))
                                .map_or(1, |cl| cl.len()),
                        ));
                        break;
                    }
                }
                let (i, n) = end?;
                label = Some((clean(&r[..i]), shape));
                c.i += i + n;
                break;
            }
        }
        // Class suffixes (`:::c1:::c2`, with optional spaces) are read and not used.
        let mut classes = 0usize;
        loop {
            let saved = c.i;
            c.space();
            if !c.eat(":::") {
                c.i = saved;
                break;
            }
            if classes >= MAX_NODE_CLASSES {
                return None;
            }
            c.space();
            c.id()?;
            classes += 1;
        }
        self.node(id, label)
    }

    /// `A & B`: the nodes of one side of a link.
    fn side(&mut self, c: &mut Cur<'_>) -> Option<Vec<usize>> {
        let mut v = vec![self.one(c)?];
        loop {
            c.space();
            if c.rest().starts_with('&') && !c.rest().starts_with("&&") {
                c.i += 1;
                v.push(self.one(c)?);
            } else {
                return Some(v);
            }
        }
    }

    fn statement(&mut self, line: &str) -> Option<()> {
        let mut c = Cur { s: line, i: 0 };
        let first = line.split_whitespace().next().unwrap_or("");
        match first {
            "style" | "classDef" | "class" | "linkStyle" | "click" | "direction" => {
                return Some(());
            }
            w if is_meta_directive(w) => return Some(()),
            "title" if !starts_like_flow_continuation(line["title".len()..].trim_start()) => {
                return Some(());
            }
            "subgraph" => {
                if self.open.len() >= MAX_GROUPS || self.flow.groups.len() >= MAX_GROUPS {
                    return None;
                }
                c.i = "subgraph".len();
                c.space();
                let rest = c.rest();
                let (id, title) = match (rest.find('['), rest.strip_suffix(']')) {
                    (Some(p), Some(_)) if !rest[..p].trim().is_empty() => {
                        let id = rest[..p].trim();
                        let inner = &rest[p + 1..rest.len() - 1];
                        (id.to_string(), clean(inner))
                    }
                    _ => (rest.trim().to_string(), clean(rest)),
                };
                if id.is_empty() || self.index.contains_key(&id) {
                    return None;
                }
                let id = id.split_whitespace().collect::<Vec<_>>().join("_");
                let k = self.flow.groups.len();
                self.flow.groups.push(Group {
                    id,
                    title,
                    parent: self.open.last().copied(),
                });
                self.open.push(k);
                return Some(());
            }
            "end" if line.trim_end_matches(';').trim() == "end" => {
                self.open.pop()?;
                return Some(());
            }
            _ => {}
        }
        let mut left = self.side(&mut c)?;
        loop {
            c.space();
            if c.done() || c.rest().starts_with(';') {
                return Some(());
            }
            let (spec, label) = link(&mut c)?;
            let right = self.side(&mut c)?;
            for &a in &left {
                for &b in &right {
                    if self.flow.edges.len() >= MAX_EDGES {
                        return None;
                    }
                    self.flow.edges.push(Edge {
                        from: a,
                        to: b,
                        label: label.clone(),
                        line: spec.0,
                        start: spec.1,
                        end: spec.2,
                    });
                }
            }
            left = right;
        }
    }
}

type Spec = (Line, Head, Head);

/// A link and its text, at the cursor.
fn link(c: &mut Cur<'_>) -> Option<(Spec, String)> {
    c.space();
    let r = c.rest();
    let mut start = Head::None;
    let mut skip = 0;
    let rb = r.as_bytes();
    let after = |k: usize| r.get(k..).unwrap_or("");
    if rb.first() == Some(&b'<') {
        start = Head::Arrow;
        skip = 1;
    } else if matches!(rb.first(), Some(b'o' | b'x'))
        && (after(1).starts_with("--") || after(1).starts_with("==") || after(1).starts_with("-."))
    {
        start = if rb[0] == b'o' {
            Head::Circle
        } else {
            Head::Cross
        };
        skip = 1;
    }
    let body = after(skip);
    let (line, ch) = if body.starts_with("==") {
        (Line::Thick, '=')
    } else if body.starts_with("-.") {
        (Line::Dotted, '.')
    } else if body.starts_with("--") {
        (Line::Solid, '-')
    } else {
        return None;
    };
    let mut p = skip + 2;
    let mut label = String::new();
    let head = |s: &str| -> (Head, usize) {
        match s.chars().next() {
            Some('>') => (Head::Arrow, 1),
            Some('o') if !s[1..].starts_with(|c: char| c.is_alphanumeric()) => (Head::Circle, 1),
            Some('x') if !s[1..].starts_with(|c: char| c.is_alphanumeric()) => (Head::Cross, 1),
            _ => (Head::None, 0),
        }
    };
    let end;
    match line {
        Line::Dotted => {
            // `-.->`, `-.-`, `-..->`, or `-. text .->`.
            let mut q = p;
            while after(q).starts_with('.') {
                q += 1;
            }
            if after(q).starts_with(' ') {
                let t = &after(q)[1..];
                let e = t.find(".-")?;
                label = clean(&t[..e]);
                q += 1 + e + 2;
                end = head(after(q));
                p = q + end.1;
            } else {
                if !after(q).starts_with('-') {
                    return None;
                }
                q += 1;
                end = head(after(q));
                p = q + end.1;
            }
        }
        _ => {
            let run = |from: usize| after(from).chars().take_while(|&c| c == ch).count();
            let n = run(p);
            let e = head(after(p + n));
            if e.0 != Head::None || n >= 1 {
                // `-->`, `--o`, `--x`, `---` and `-----` (a longer link is a longer line).
                if e.0 == Head::None && n == 0 {
                    // `-- text -->`: the text, then the closing run.
                    let t = after(p);
                    let (mark, minimum) = if line == Line::Thick {
                        ("==", 1)
                    } else {
                        ("--", 1)
                    };
                    let at = t.find(mark)?;
                    label = clean(&t[..at]);
                    let q = p + at + 2;
                    let n2 = run(q);
                    let e2 = head(after(q + n2));
                    if e2.0 == Head::None && n2 < minimum {
                        return None;
                    }
                    end = e2;
                    p = q + n2 + e2.1;
                } else {
                    end = e;
                    p += n + e.1;
                }
            } else {
                // `-- text -->`.
                let t = after(p);
                let mark = if line == Line::Thick { "==" } else { "--" };
                let at = t.find(mark)?;
                label = clean(&t[..at]);
                let q = p + at + 2;
                let n2 = run(q);
                let e2 = head(after(q + n2));
                end = e2;
                p = q + n2 + e2.1;
            }
        }
    }
    // A link of two dashes with no head is not a link (`A -- B`): it needs a third.
    c.i += p;
    c.space();
    if c.rest().starts_with('|') {
        let t = &c.rest()[1..];
        let e = t.find('|')?;
        label = clean(&t[..e]);
        c.i += e + 2;
    }
    Some(((line, start, end.0), label))
}

/// Whether `word` is an accessibility or title metadata directive: `accTitle` or `accDescr`, or
/// one of them or `title` with a colon on it. `title:::big` is a node with a class.
fn is_meta_directive(word: &str) -> bool {
    matches!(word, "accTitle" | "accDescr")
        || ["accTitle:", "accDescr:", "title:"].iter().any(|name| {
            word.strip_prefix(name)
                .is_some_and(|r| !r.starts_with("::"))
        })
}

/// Whether `rest` after a bare `title` token looks like a flowchart node/edge continuation
/// (e.g. `title --> body`) rather than a `title <text>` metadata directive.
fn starts_like_flow_continuation(rest: &str) -> bool {
    rest.is_empty()
        || rest.starts_with([';', '&', '<'])
        || rest.starts_with(":::")
        || rest.starts_with("~~~")
        || rest.starts_with("--")
        || rest.starts_with("==")
        || rest.starts_with("-.")
        || ((rest.starts_with('o') || rest.starts_with('x'))
            && (rest[1..].starts_with("--")
                || rest[1..].starts_with("==")
                || rest[1..].starts_with("-.")))
}

fn flow(dir: Dir, lines: &[&str]) -> Option<Flow> {
    let mut r = FlowReader {
        flow: Flow {
            dir,
            nodes: Vec::new(),
            edges: Vec::new(),
            groups: Vec::new(),
        },
        index: HashMap::new(),
        open: Vec::new(),
    };
    for line in lines {
        if line.starts_with("%%") {
            continue;
        }
        for stmt in split_statements(line) {
            let stmt = stmt.trim();
            if stmt.is_empty() || stmt.starts_with("%%") {
                continue;
            }
            r.statement(stmt)?;
        }
    }
    (r.open.is_empty() && !r.flow.nodes.is_empty()).then_some(r.flow)
}

/// A line is statements between `;`, which are not those inside quotes or brackets.
fn split_statements(line: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut start, mut depth, mut quoted) = (0, 0i32, false);
    for (i, c) in line.char_indices() {
        match c {
            '"' => quoted = !quoted,
            '[' | '(' | '{' if !quoted => depth += 1,
            ']' | ')' | '}' if !quoted => depth -= 1,
            ';' if !quoted && depth <= 0 => {
                out.push(&line[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(&line[start..]);
    out
}

fn sequence(lines: &[&str]) -> Option<Sequence> {
    let mut seq = Sequence {
        people: Vec::new(),
        steps: Vec::new(),
        numbered: false,
    };
    let mut depth = 0usize;
    let find = |seq: &mut Sequence, id: &str| -> usize {
        match seq.people.iter().position(|p| p.id == id) {
            Some(k) => k,
            None => {
                seq.people.push(Participant {
                    id: id.to_string(),
                    label: id.to_string(),
                    actor: false,
                });
                seq.people.len() - 1
            }
        }
    };
    for line in lines {
        let line = line.trim_end_matches(';').trim();
        if line.is_empty() || line.starts_with("%%") {
            continue;
        }
        let (word, rest) = line
            .split_once(char::is_whitespace)
            .map_or((line, ""), |(w, r)| (w, r.trim()));
        match word {
            "participant" | "actor" => {
                let (id, label) = match rest.split_once(" as ") {
                    Some((id, label)) => (id.trim(), clean(label)),
                    None => (rest, rest.to_string()),
                };
                if id.is_empty() || id.contains(char::is_whitespace) {
                    return None;
                }
                let k = find(&mut seq, id);
                seq.people[k].label = label;
                seq.people[k].actor = word == "actor";
            }
            "autonumber" => seq.numbered = true,
            "activate" | "deactivate" | "title" => {}
            w if is_meta_directive(w) => {}
            "loop" | "alt" | "opt" | "par" | "critical" | "break" => {
                depth += 1;
                if depth > 6 {
                    return None;
                }
                seq.steps.push(Step::Begin(word.to_string(), clean(rest)));
            }
            "else" | "and" | "option" => {
                if depth == 0 {
                    return None;
                }
                seq.steps.push(Step::Branch(clean(rest)));
            }
            "end" => {
                depth = depth.checked_sub(1)?;
                seq.steps.push(Step::End);
            }
            "Note" | "note" => {
                let (side, who, text) = {
                    let (head, text) = rest.split_once(':')?;
                    let head = head.trim();
                    let (side, who) = if let Some(w) = head.strip_prefix("over ") {
                        (Side::Over, w)
                    } else if let Some(w) = head.strip_prefix("left of ") {
                        (Side::Left, w)
                    } else if let Some(w) = head.strip_prefix("right of ") {
                        (Side::Right, w)
                    } else {
                        return None;
                    };
                    (side, who, clean(text))
                };
                let mut ids = who.split(',').map(str::trim);
                let a = find(&mut seq, ids.next().filter(|i| !i.is_empty())?);
                let b = match ids.next() {
                    Some(i) if !i.is_empty() => find(&mut seq, i),
                    _ => a,
                };
                if ids.next().is_some() {
                    return None;
                }
                seq.steps.push(Step::Note {
                    from: a.min(b),
                    to: a.max(b),
                    side,
                    text,
                });
            }
            _ => {
                let (lhs, label) = line.split_once(':')?;
                // The arrow, longest first.
                const ARROWS: [(&str, bool, Tip); 8] = [
                    ("-->>", true, Tip::Arrow),
                    ("->>", false, Tip::Arrow),
                    ("--x", true, Tip::Cross),
                    ("-x", false, Tip::Cross),
                    ("--)", true, Tip::Async),
                    ("-)", false, Tip::Async),
                    ("-->", true, Tip::Open),
                    ("->", false, Tip::Open),
                ];
                let (at, arrow) = ARROWS
                    .iter()
                    .filter_map(|a| lhs.find(a.0).map(|p| (p, a)))
                    .min_by_key(|(p, a)| (*p, std::cmp::Reverse(a.0.len())))?;
                let from = lhs[..at].trim();
                let to = lhs[at + arrow.0.len()..]
                    .trim()
                    .trim_start_matches(['+', '-']);
                let from = from.trim_end_matches(['+', '-']);
                if from.is_empty()
                    || to.is_empty()
                    || from.contains(char::is_whitespace)
                    || to.contains(char::is_whitespace)
                {
                    return None;
                }
                let (a, b) = (find(&mut seq, from), find(&mut seq, to));
                seq.steps.push(Step::Message {
                    from: a,
                    to: b,
                    label: clean(label),
                    dashed: arrow.1,
                    tip: arrow.2,
                });
            }
        }
        if seq.people.len() > MAX_NODES || seq.steps.len() > MAX_EDGES {
            return None;
        }
    }
    if depth != 0 || seq.people.is_empty() {
        return None;
    }
    Some(seq)
}

// ---- Scenes ----

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Paint {
    Raised,
    Sunken,
    Page,
    Line,
    LineStrong,
    Body,
    Muted,
    Strong,
}

fn color(p: Paint, t: &Theme) -> Color {
    let c = &t.colors;
    match p {
        Paint::Raised => c.raised,
        Paint::Sunken => c.sunken,
        Paint::Page => c.page,
        Paint::Line => c.line,
        Paint::LineStrong => c.line_strong,
        Paint::Body => c.text_body,
        Paint::Muted => c.text_muted,
        Paint::Strong => c.text_strong,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Toward {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Prim {
    Box {
        key: Option<String>,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        fill: Option<Paint>,
        line: Option<Paint>,
        radius: f32,
    },
    /// A straight line along an axis, `thick` wide, in dashes when `dash` is on.
    Seg {
        key: Option<String>,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        thick: f32,
        dash: bool,
        paint: Paint,
    },
    Text {
        key: Option<String>,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        lines: Vec<String>,
        bold: bool,
        paint: Paint,
        centre: bool,
    },
    /// An arrow head with its tip at `(x, y)`.
    Head {
        key: Option<String>,
        x: f32,
        y: f32,
        toward: Toward,
        paint: Paint,
    },
    /// A shape that is not a rectangle, in the box.
    Poly {
        key: Option<String>,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        shape: Shape,
        fill: Paint,
        line: Paint,
    },
}

impl Prim {
    fn bounds(&self) -> (f32, f32, f32, f32) {
        match self {
            Prim::Box { x, y, w, h, .. }
            | Prim::Text { x, y, w, h, .. }
            | Prim::Poly { x, y, w, h, .. } => (*x, *y, x + w, y + h),
            Prim::Seg {
                x1,
                y1,
                x2,
                y2,
                thick,
                ..
            } => (
                x1.min(*x2) - thick / 2.0,
                y1.min(*y2) - thick / 2.0,
                x1.max(*x2) + thick / 2.0,
                y1.max(*y2) + thick / 2.0,
            ),
            Prim::Head { x, y, toward, .. } => {
                let (w, h) = match toward {
                    Toward::Up | Toward::Down => (HEAD_W, HEAD_L),
                    _ => (HEAD_L, HEAD_W),
                };
                let (x0, y0) = match toward {
                    Toward::Down => (x - w / 2.0, y - h),
                    Toward::Up => (x - w / 2.0, *y),
                    Toward::Right => (x - w, y - h / 2.0),
                    Toward::Left => (*x, y - h / 2.0),
                };
                (x0, y0, x0 + w, y0 + h)
            }
        }
    }
}

const HEAD_L: f32 = 8.0;
const HEAD_W: f32 = 9.0;
const EDGE: f32 = 1.5;

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Scene {
    pub prims: Vec<Prim>,
}

/// What the layout needs of the type: the size and line height of the text.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Metrics {
    pub size: f32,
    pub line: f32,
}

/// How wide a character is, in em, for the faces the core uses; a little more than is, so a box
/// made from it holds the text.
fn glyph(c: char) -> f32 {
    match c {
        ' ' => 0.29,
        'i' | 'j' | 'l' | 'I' | '!' | '|' | '.' | ',' | ':' | ';' | '\'' | '`' => 0.28,
        'f' | 't' | 'r' | '(' | ')' | '[' | ']' | '{' | '}' | '-' | '/' | '"' => 0.36,
        'm' | 'w' => 0.88,
        'M' | 'W' => 0.94,
        'A'..='Z' => 0.7,
        '0'..='9' => 0.6,
        c if c as u32 >= 0x2E80 => 1.05,
        c if c.is_ascii_lowercase() => 0.58,
        _ => 0.64,
    }
}

pub(crate) fn width_of(s: &str, size: f32, bold: bool) -> f32 {
    s.chars().map(glyph).sum::<f32>() * size * if bold { BOLD } else { 1.0 }
}

/// A label broken at spaces into lines no wider than `limit`, and where it already breaks.
pub(crate) fn wrap(label: &str, m: Metrics, limit: f32) -> Vec<String> {
    let mut out = Vec::new();
    for part in label.split('\n') {
        let mut cur = String::new();
        for word in part.split_whitespace() {
            let next = if cur.is_empty() {
                word.to_string()
            } else {
                format!("{cur} {word}")
            };
            if !cur.is_empty() && width_of(&next, m.size, false) > limit {
                out.push(std::mem::take(&mut cur));
                cur = word.to_string();
            } else {
                cur = next;
            }
        }
        out.push(cur);
    }
    out
}

pub(crate) fn widest(lines: &[String], m: Metrics, bold: bool) -> f32 {
    lines
        .iter()
        .map(|l| width_of(l, m.size, bold))
        .fold(0.0, f32::max)
}

// ---- Flowchart layout ----

const PAD_X: f32 = 14.0;
const PAD_Y: f32 = 8.0;
const NODE_GAP: f32 = 26.0;
const GROUP_PAD: f32 = 12.0;
const TITLE_H: f32 = 22.0;
/// How far inside its box a group's title begins.
const TITLE_X: f32 = 8.0;
/// How much wider bold text is.
const BOLD: f32 = 1.07;
/// How far a link of a node to itself goes out from it.
const LOOP: f32 = 18.0;
pub(crate) const LABEL_LIMIT: f32 = 220.0;

/// The size of a node's box.
fn node_size(n: &Node, m: Metrics) -> (f32, f32, Vec<String>) {
    let lines = wrap(&n.label, m, LABEL_LIMIT);
    let tw = widest(&lines, m, false);
    let th = lines.len() as f32 * m.line;
    let (w, h) = match n.shape {
        Shape::Rect | Shape::Round | Shape::Subroutine => (tw + 2.0 * PAD_X, th + 2.0 * PAD_Y),
        Shape::Stadium => (tw + 2.0 * PAD_X + th * 0.5, th + 2.0 * PAD_Y),
        Shape::Circle => {
            let d = (tw * tw + th * th).sqrt() + 14.0;
            (d, d)
        }
        Shape::Diamond => {
            let (a, b) = (tw + 10.0, th + 8.0);
            let h = b * 2.4;
            (a / (1.0 - b / h), h)
        }
        Shape::Hexagon => {
            let h = th + 2.0 * PAD_Y;
            (tw + 2.0 * PAD_X + h * 0.6, h)
        }
        Shape::Slanted => {
            let h = th + 2.0 * PAD_Y;
            (tw + 2.0 * PAD_X + h * 0.5, h)
        }
    };
    (
        w.max(40.0).ceil(),
        h.max(m.line + 2.0 * PAD_Y).ceil(),
        lines,
    )
}

/// Where a vertex of the layered graph is.
#[derive(Clone, Copy, Default)]
struct Spot {
    /// Along the direction of the layers (down, in a top-down diagram).
    rank: f32,
    /// Across it.
    across: f32,
    /// Sizes along and across; a point to pass through has none.
    r: f32,
    c: f32,
}

struct Layering {
    layer: Vec<usize>,
    /// Edges as the layering sees them, with whether each was turned about.
    forward: Vec<(usize, usize, bool)>,
}

fn layering(n: usize, edges: &[(usize, usize)]) -> Layering {
    // Cycles: a link to a vertex that is on the way down to it is turned about.
    let mut out: Vec<Vec<usize>> = vec![Vec::new(); n];
    for (k, &(a, b)) in edges.iter().enumerate() {
        out[a].push(k);
        let _ = b;
    }
    let mut state = vec![0u8; n];
    let mut back = vec![false; edges.len()];
    fn visit(
        v: usize,
        out: &[Vec<usize>],
        edges: &[(usize, usize)],
        state: &mut [u8],
        back: &mut [bool],
    ) {
        state[v] = 1;
        for &k in &out[v] {
            let t = edges[k].1;
            match state[t] {
                0 => visit(t, out, edges, state, back),
                1 => back[k] = true,
                _ => {}
            }
        }
        state[v] = 2;
    }
    for v in 0..n {
        if state[v] == 0 {
            visit(v, &out, edges, &mut state, &mut back);
        }
    }
    let forward: Vec<(usize, usize, bool)> = edges
        .iter()
        .zip(&back)
        .map(|(&(a, b), &r)| if r { (b, a, true) } else { (a, b, false) })
        .collect();
    // Longest path from the vertices nothing leads to.
    let mut indeg = vec![0usize; n];
    let mut succ: Vec<Vec<usize>> = vec![Vec::new(); n];
    for &(a, b, _) in &forward {
        indeg[b] += 1;
        succ[a].push(b);
    }
    let mut layer = vec![0usize; n];
    let mut order: Vec<usize> = Vec::with_capacity(n);
    let mut ready: Vec<usize> = (0..n).filter(|&v| indeg[v] == 0).collect();
    let mut left = indeg.clone();
    while let Some(v) = ready.pop() {
        order.push(v);
        for &s in &succ[v] {
            layer[s] = layer[s].max(layer[v] + 1);
            left[s] -= 1;
            if left[s] == 0 {
                ready.push(s);
            }
        }
    }
    // A vertex nothing leads to is put as late as its first successor allows.
    for &v in order.iter().rev() {
        if indeg[v] == 0
            && let Some(m) = succ[v].iter().map(|&s| layer[s]).min()
        {
            layer[v] = m.saturating_sub(1);
        }
    }
    Layering { layer, forward }
}

/// Group `g` and the groups it is in, outermost first.
fn path_of(groups: &[Group], mut g: Option<usize>) -> Vec<usize> {
    let mut p = Vec::new();
    while let Some(k) = g {
        p.push(k);
        g = groups[k].parent;
    }
    p.reverse();
    p
}

/// `items` (a vertex and where it would like to be) in an order that keeps the vertices of a
/// group together, the groups and the free ones by their mean place.
fn grouped(items: &[(usize, f32)], paths: &[Vec<usize>], depth: usize) -> Vec<usize> {
    enum Unit {
        One(usize),
        Group(usize, Vec<(usize, f32)>),
    }
    let mut units: Vec<(f32, Unit)> = Vec::new();
    for &(v, key) in items {
        match paths[v].get(depth) {
            None => units.push((key, Unit::One(v))),
            Some(&g) => match units.iter_mut().find_map(|(_, u)| match u {
                Unit::Group(h, m) if *h == g => Some(m),
                _ => None,
            }) {
                Some(members) => members.push((v, key)),
                None => units.push((key, Unit::Group(g, vec![(v, key)]))),
            },
        }
    }
    for (k, u) in &mut units {
        if let Unit::Group(_, m) = u {
            *k = m.iter().map(|x| x.1).sum::<f32>() / m.len() as f32;
        }
    }
    units.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out = Vec::with_capacity(items.len());
    for (_, u) in units {
        match u {
            Unit::One(v) => out.push(v),
            Unit::Group(_, m) => out.extend(grouped(&m, paths, depth + 1)),
        }
    }
    out
}

pub(crate) fn flow_scene(f: &Flow, m: Metrics) -> Scene {
    let n = f.nodes.len();
    let horizontal = matches!(f.dir, Dir::LeftRight | Dir::RightLeft);
    let mut sizes: Vec<(f32, f32, Vec<String>)> = f.nodes.iter().map(|x| node_size(x, m)).collect();
    // Vertices: the nodes, then the places a long link passes through.
    let mut paths: Vec<Vec<usize>> = f
        .nodes
        .iter()
        .map(|x| path_of(&f.groups, x.group))
        .collect();
    // A word of a group's title is not broken, so a node in the group is as wide as the longest.
    for (g, group) in f.groups.iter().enumerate() {
        let words = group.title.split_whitespace();
        let word = words.map(|w| width_of(w, m.size, true)).fold(0.0, f32::max);
        let need = (word + 2.0 * TITLE_X - 2.0 * GROUP_PAD).ceil();
        let inside = (0..n).filter(|&v| paths[v].contains(&g));
        if let Some(v) = inside.max_by(|&a, &b| sizes[a].0.total_cmp(&sizes[b].0)) {
            sizes[v].0 = sizes[v].0.max(need);
        }
    }
    // Along and across the layers.
    let (rs, cs): (Vec<f32>, Vec<f32>) = sizes
        .iter()
        .map(|&(w, h, _)| if horizontal { (w, h) } else { (h, w) })
        .unzip();
    let links: Vec<(usize, usize)> = f
        .edges
        .iter()
        .filter(|e| e.from != e.to)
        .map(|e| (e.from, e.to))
        .collect();
    let link_of: Vec<usize> = f
        .edges
        .iter()
        .enumerate()
        .filter(|(_, e)| e.from != e.to)
        .map(|(k, _)| k)
        .collect();
    let lay = layering(n, &links);
    let mut layer = lay.layer.clone();
    let mut chains: Vec<Vec<usize>> = Vec::with_capacity(lay.forward.len());
    for &(a, b, _) in &lay.forward {
        let mut chain = vec![a];
        let common: Vec<usize> = paths[a]
            .iter()
            .zip(&paths[b])
            .take_while(|(x, y)| x == y)
            .map(|(x, _)| *x)
            .collect();
        for l in layer[a] + 1..layer[b] {
            layer.push(l);
            paths.push(common.clone());
            chain.push(layer.len() - 1);
        }
        chain.push(b);
        chains.push(chain);
    }
    let total = layer.len();
    let depth = layer.iter().copied().max().map_or(0, |d| d + 1);
    let mut layers: Vec<Vec<usize>> = vec![Vec::new(); depth];
    for v in 0..total {
        layers[layer[v]].push(v);
    }
    let mut up: Vec<Vec<usize>> = vec![Vec::new(); total];
    let mut down: Vec<Vec<usize>> = vec![Vec::new(); total];
    for chain in &chains {
        for w in chain.windows(2) {
            down[w[0]].push(w[1]);
            up[w[1]].push(w[0]);
        }
    }
    let at = |layers: &[Vec<usize>], total: usize| -> Vec<usize> {
        let mut p = vec![0; total];
        for l in layers {
            for (i, &v) in l.iter().enumerate() {
                p[v] = i;
            }
        }
        p
    };
    // Order: sweep down and up, each vertex to the mean of its neighbours' places.
    for sweep in 0..8 {
        let pos = at(&layers, total);
        let mut pos = pos;
        let order: Vec<usize> = if sweep % 2 == 0 {
            (1..depth).collect()
        } else {
            (0..depth.saturating_sub(1)).rev().collect()
        };
        for l in order {
            let near = if sweep % 2 == 0 { &up } else { &down };
            let items: Vec<(usize, f32)> = layers[l]
                .iter()
                .map(|&v| {
                    let ns = &near[v];
                    let key = if ns.is_empty() {
                        pos[v] as f32
                    } else {
                        ns.iter().map(|&u| pos[u] as f32).sum::<f32>() / ns.len() as f32
                    };
                    (v, key)
                })
                .collect();
            let mut items = items;
            items.sort_by(|a, b| a.1.total_cmp(&b.1));
            layers[l] = grouped(&items, &paths, 0);
            for (i, &v) in layers[l].iter().enumerate() {
                pos[v] = i;
            }
        }
    }
    // Sizes of every vertex, across and along; a point to pass through is a little wide so that
    // two lines that pass do not touch.
    let c_of = |v: usize| if v < n { cs[v] } else { 4.0 };
    let r_of = |v: usize| if v < n { rs[v] } else { 0.0 };
    // Along: layers one after another, with room for the boxes of groups that begin or end.
    let first: Vec<Option<usize>> = (0..f.groups.len())
        .map(|g| {
            (0..n)
                .filter(|&v| paths[v].contains(&g))
                .map(|v| layer[v])
                .min()
        })
        .collect();
    let last: Vec<Option<usize>> = (0..f.groups.len())
        .map(|g| {
            (0..n)
                .filter(|&v| paths[v].contains(&g))
                .map(|v| layer[v])
                .max()
        })
        .collect();
    let labels: Vec<Vec<String>> = f
        .edges
        .iter()
        .map(|e| {
            if e.label.is_empty() {
                Vec::new()
            } else {
                wrap(&e.label, m, 160.0)
            }
        })
        .collect();
    let widest_label = labels
        .iter()
        .map(|l| widest(l, m, false))
        .fold(0.0, f32::max);
    let any_label = labels.iter().any(|l| !l.is_empty());
    let rank_gap = if horizontal {
        (widest_label + 30.0).max(46.0)
    } else if any_label {
        m.line + 30.0
    } else {
        38.0
    };
    // A link of a node to itself is a loop beside it, with its words after that: how far across
    // they reach, and how many lines of words are there.
    let mut loops = vec![(0.0f32, 0usize); n];
    for (e, lines) in f.edges.iter().zip(&labels).filter(|(e, _)| e.from == e.to) {
        let (reach, count) = &mut loops[e.from];
        *count += lines.len();
        *reach = if horizontal {
            LOOP + *count as f32 * m.line + 4.0
        } else {
            (*reach).max(LOOP + widest(lines, m, false) + 8.0)
        };
    }
    // The lines of a group's title, as wide as the box round its nodes lets them be.
    let title = |g: usize, inner: f32| -> Vec<String> {
        let room = inner + 2.0 * GROUP_PAD - 2.0 * TITLE_X;
        wrap(&f.groups[g].title, m, (room / BOLD).max(40.0))
    };
    let mut titles: Vec<Vec<String>> = vec![Vec::new(); f.groups.len()];
    if horizontal {
        for (g, lines) in titles.iter_mut().enumerate() {
            let (Some(a), Some(b)) = (first[g], last[g]) else {
                continue;
            };
            let along: f32 = (a..=b)
                .map(|l| {
                    let inside = layers[l]
                        .iter()
                        .filter(|&&v| v < n && paths[v].contains(&g));
                    inside.map(|&v| rs[v]).fold(0.0, f32::max)
                })
                .sum();
            *lines = title(g, along + (b - a) as f32 * rank_gap);
        }
    }
    // What a title has past its first line.
    let more = |titles: &[Vec<String>], g: usize| titles[g].len().saturating_sub(1) as f32 * m.line;
    let gap_between = |a: usize, b: usize| -> f32 {
        let (pa, pb) = (&paths[a], &paths[b]);
        let common = pa.iter().zip(pb).take_while(|(x, y)| x == y).count();
        let crossings = (pa.len() - common + pb.len() - common) as f32;
        let base = if a >= n || b >= n { 12.0 } else { NODE_GAP };
        let over: f32 = pb[common..].iter().map(|&g| more(&titles, g)).sum();
        base + crossings * GROUP_PAD + over + loops.get(a).map_or(0.0, |l| l.0)
    };
    // Across: each layer packed and centred, then moved toward the neighbours.
    let mut across = vec![0.0f32; total];
    let mut extent = vec![0.0f32; depth];
    for (l, vs) in layers.iter().enumerate() {
        let mut x = 0.0;
        for (i, &v) in vs.iter().enumerate() {
            if i > 0 {
                x += gap_between(vs[i - 1], v);
            }
            across[v] = x;
            x += c_of(v);
        }
        extent[l] = x;
    }
    let widest_layer = extent.iter().copied().fold(0.0, f32::max);
    for (l, vs) in layers.iter().enumerate() {
        let shift = (widest_layer - extent[l]) / 2.0;
        for &v in vs {
            across[v] += shift;
        }
    }
    let centre = |across: &[f32], v: usize| across[v] + c_of(v) / 2.0;
    for pass in 0..10 {
        let order: Vec<usize> = if pass % 2 == 0 {
            (1..depth).collect()
        } else {
            (0..depth.saturating_sub(1)).rev().collect()
        };
        for l in order {
            let near = if pass % 2 == 0 { &up } else { &down };
            let vs = &layers[l];
            let mut want = Vec::with_capacity(vs.len());
            for &v in vs {
                let ns = &near[v];
                let d = if ns.is_empty() {
                    centre(&across, v)
                } else {
                    ns.iter().map(|&u| centre(&across, u)).sum::<f32>() / ns.len() as f32
                };
                want.push(d - c_of(v) / 2.0);
            }
            let mut placed = vec![0.0f32; vs.len()];
            let mut edge = f32::MIN;
            for (i, &v) in vs.iter().enumerate() {
                let min = if i == 0 {
                    f32::MIN
                } else {
                    edge + gap_between(vs[i - 1], v)
                };
                placed[i] = want[i].max(min);
                edge = placed[i] + c_of(v);
            }
            // Where the pushing left them, the whole row moves back toward what they wanted.
            let err = want.iter().zip(&placed).map(|(w, p)| w - p).sum::<f32>()
                / placed.len().max(1) as f32;
            for (i, &v) in vs.iter().enumerate() {
                across[v] = placed[i] + err;
            }
        }
    }
    let margin = GROUP_PAD * (paths.iter().map(Vec::len).max().unwrap_or(0) as f32);
    let low = layers
        .iter()
        .flatten()
        .map(|&v| across[v])
        .fold(f32::MAX, f32::min);
    for a in &mut across {
        *a += margin - if low.is_finite() { low } else { 0.0 };
    }
    if !horizontal {
        for (g, lines) in titles.iter_mut().enumerate() {
            let inside = (0..n).filter(|&v| paths[v].contains(&g));
            let (lo, hi) = inside.fold((f32::MAX, f32::MIN), |(lo, hi), v| {
                (lo.min(across[v]), hi.max(across[v] + cs[v]))
            });
            *lines = title(g, hi - lo);
        }
    }
    let mut top = vec![0.0f32; depth];
    let mut bottom = vec![0.0f32; depth];
    for v in 0..n {
        let l = layer[v];
        let starts: f32 = paths[v]
            .iter()
            .filter(|&&g| first[g] == Some(l))
            .map(|&g| TITLE_H + GROUP_PAD + if horizontal { 0.0 } else { more(&titles, g) })
            .sum();
        let ends = paths[v].iter().filter(|&&g| last[g] == Some(l)).count() as f32;
        top[l] = top[l].max(starts);
        bottom[l] = bottom[l].max(ends * GROUP_PAD);
    }
    let mut start = vec![0.0f32; depth];
    let mut len = vec![0.0f32; depth];
    let mut cursor = GROUP_PAD;
    for l in 0..depth {
        len[l] = layers[l].iter().map(|&v| r_of(v)).fold(0.0, f32::max);
        cursor += top[l];
        start[l] = cursor;
        cursor += len[l] + bottom[l] + rank_gap;
    }
    let total_rank = cursor - rank_gap + GROUP_PAD;
    let spots: Vec<Spot> = (0..total)
        .map(|v| {
            let l = layer[v];
            let r = r_of(v);
            Spot {
                rank: start[l] + (len[l] - r) / 2.0,
                across: across[v],
                r,
                c: c_of(v),
            }
        })
        .collect();
    // To the page: which way is down.
    let rect_of = |s: &Spot| -> (f32, f32, f32, f32) {
        let rank = match f.dir {
            Dir::BottomUp | Dir::RightLeft => total_rank - s.rank - s.r,
            _ => s.rank,
        };
        if horizontal {
            (rank, s.across, s.r, s.c)
        } else {
            (s.across, rank, s.c, s.r)
        }
    };
    let point = |rank: f32, across: f32| -> (f32, f32) {
        let rank = match f.dir {
            Dir::BottomUp | Dir::RightLeft => total_rank - rank,
            _ => rank,
        };
        if horizontal {
            (rank, across)
        } else {
            (across, rank)
        }
    };
    let toward_rank = |sign: f32| -> Toward {
        // The way along the layers, `sign` 1 for forward and -1 for back, on the page.
        let down = match f.dir {
            Dir::BottomUp | Dir::RightLeft => -sign,
            _ => sign,
        };
        match (horizontal, down > 0.0) {
            (false, true) => Toward::Down,
            (false, false) => Toward::Up,
            (true, true) => Toward::Right,
            (true, false) => Toward::Left,
        }
    };
    let mut scene = Scene::default();
    // Groups: a box round the nodes in it and the boxes of the groups in it.
    let mut boxes: Vec<Option<(f32, f32, f32, f32)>> = vec![None; f.groups.len()];
    for g in (0..f.groups.len()).rev() {
        let mut b: Option<(f32, f32, f32, f32)> = None;
        let mut add = |r: (f32, f32, f32, f32)| {
            b = Some(match b {
                None => r,
                Some(o) => (o.0.min(r.0), o.1.min(r.1), o.2.max(r.2), o.3.max(r.3)),
            });
        };
        for (v, (node, spot)) in f.nodes.iter().zip(&spots).enumerate() {
            if node.group == Some(g) {
                let (x, y, w, h) = rect_of(spot);
                let room = loops[v].0;
                let (right, down) = if horizontal { (0.0, room) } else { (room, 0.0) };
                add((x, y, x + w + right, y + h + down));
            }
        }
        for (group, bx) in f.groups.iter().zip(&boxes) {
            if group.parent == Some(g)
                && let Some(r) = *bx
            {
                add(r);
            }
        }
        boxes[g] = b.map(|(x0, y0, x1, y1)| {
            let title = TITLE_H + more(&titles, g);
            let (over, under) = match f.dir {
                Dir::BottomUp => (0.0, title),
                _ => (title, 0.0),
            };
            (
                x0 - GROUP_PAD,
                y0 - GROUP_PAD - over,
                x1 + GROUP_PAD,
                y1 + GROUP_PAD + under,
            )
        });
    }
    // Outermost first, so that what is inside is drawn over it.
    for (g, bx) in boxes.iter().enumerate() {
        let Some((x0, y0, x1, y1)) = *bx else {
            continue;
        };
        let key = Some(format!("g{g}"));
        scene.prims.push(Prim::Box {
            key,
            x: x0,
            y: y0,
            w: x1 - x0,
            h: y1 - y0,
            fill: Some(Paint::Page),
            line: Some(Paint::Line),
            radius: 6.0,
        });
        let title = TITLE_H + more(&titles, g);
        let ty = if matches!(f.dir, Dir::BottomUp) {
            y1 - title
        } else {
            y0
        };
        scene.prims.push(Prim::Text {
            key: Some(format!("g{g}/t")),
            x: x0 + TITLE_X,
            y: ty + 2.0,
            w: (x1 - x0 - 2.0 * TITLE_X).max(0.0),
            h: title - 2.0,
            lines: titles[g].clone(),
            bold: true,
            paint: Paint::Muted,
            centre: false,
        });
    }
    // Where a link leaves or enters a node: when several do, they are spread along its side, in
    // the order of what they lead to, so that they do not run over each other. A shape that is
    // pointed at that side has one place.
    let mut outs: Vec<Vec<(f32, usize, usize)>> = vec![Vec::new(); total];
    let mut ins: Vec<Vec<(f32, usize, usize)>> = vec![Vec::new(); total];
    let middle = |v: usize| spots[v].across + spots[v].c / 2.0;
    for (j, chain) in chains.iter().enumerate() {
        for (w, pair) in chain.windows(2).enumerate() {
            outs[pair[0]].push((middle(pair[1]), j, w));
            ins[pair[1]].push((middle(pair[0]), j, w));
        }
    }
    // A port: the place across, and how far into the box along, where the line meets its side.
    let mut out_port: HashMap<(usize, usize), (f32, f32)> = HashMap::new();
    let mut in_port: HashMap<(usize, usize), (f32, f32)> = HashMap::new();
    for v in 0..total {
        let shape = if v < n { Some(f.nodes[v].shape) } else { None };
        // A hexagon and a slanted box are pointed at the sides, which are the ends of a row.
        let spreads = match shape {
            None => false,
            Some(Shape::Hexagon | Shape::Slanted) => !horizontal,
            Some(_) => true,
        };
        for (list, ports) in [(&mut outs[v], &mut out_port), (&mut ins[v], &mut in_port)] {
            list.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            let count = list.len() as f32;
            for (i, &(_, j, w)) in list.iter().enumerate() {
                let sp = &spots[v];
                if !(spreads && count > 1.0) {
                    ports.insert((j, w), (middle(v), 0.0));
                    continue;
                }
                let pointed = matches!(shape, Some(Shape::Diamond | Shape::Circle));
                // Not to the very corner of a rounded box, and not past the middle half of a
                // shape that narrows.
                let inner = if pointed {
                    sp.c * 0.5
                } else {
                    (sp.c - 12.0).max(sp.c * 0.5)
                };
                let at =
                    sp.across + (sp.c - inner) / 2.0 + inner * (i as f32 + 1.0) / (count + 1.0);
                let d = ((at - middle(v)) / (sp.c / 2.0)).abs().min(1.0);
                let off = match shape {
                    Some(Shape::Diamond) => d * sp.r / 2.0,
                    Some(Shape::Circle) => sp.r / 2.0 * (1.0 - (1.0 - d * d).sqrt()),
                    _ => 0.0,
                };
                ports.insert((j, w), (at, off));
            }
        }
    }
    // Links, under the nodes.
    for (j, chain) in chains.iter().enumerate() {
        let e = &f.edges[link_of[j]];
        let reversed = lay.forward[j].2;
        let (head_front, head_back) = if reversed {
            (e.start, e.end)
        } else {
            (e.end, e.start)
        };
        let mut pts: Vec<(f32, f32)> = Vec::new();
        let mut mids: Vec<(f32, f32, f32)> = Vec::new();
        for (wi, w) in chain.windows(2).enumerate() {
            let (p, q) = (&spots[w[0]], &spots[w[1]]);
            let (lp, lq) = (layer[w[0]], layer[w[1]]);
            let mid = (start[lp] + len[lp] + bottom[lp] + start[lq] - top[lq]) / 2.0;
            let ((cp, off_p), (cq, off_q)) = (out_port[&(j, wi)], in_port[&(j, wi)]);
            let out_r = if w[0] < n {
                p.rank + p.r - off_p
            } else {
                start[lp] + len[lp] / 2.0
            };
            let in_r = if w[1] < n {
                q.rank + off_q
            } else {
                start[lq] + len[lq] / 2.0
            };
            pts.push(point(out_r, cp));
            pts.push(point(mid, cp));
            pts.push(point(mid, cq));
            pts.push(point(in_r, cq));
            mids.push((mid, cp, cq));
        }
        let paint = Paint::Muted;
        let thick = if e.line == Line::Thick { 2.5 } else { EDGE };
        let key = format!("e{}", link_of[j]);
        // Where the lines of the heads are: the line stops where a head starts.
        let end_pad = |h: Head| if h == Head::None { 0.0 } else { HEAD_L };
        let mut path = simplify(&pts);
        shorten(&mut path, end_pad(head_back), end_pad(head_front));
        for (s, w) in path.windows(2).enumerate() {
            scene.prims.push(Prim::Seg {
                key: Some(format!("{key}/s{s}")),
                x1: w[0].0,
                y1: w[0].1,
                x2: w[1].0,
                y2: w[1].1,
                thick,
                dash: e.line == Line::Dotted,
                paint,
            });
        }
        let full = simplify(&pts);
        if let (Some(&last), true) = (full.last(), head_front != Head::None) {
            let (x, y) = last;
            let toward = toward_rank(1.0);
            scene.prims.push(tip(
                Some(format!("{key}/head")),
                x,
                y,
                toward,
                head_front,
                paint,
            ));
        }
        if let (Some(&first), true) = (full.first(), head_back != Head::None) {
            let (x, y) = first;
            let toward = toward_rank(-1.0);
            scene.prims.push(tip(
                Some(format!("{key}/tail")),
                x,
                y,
                toward,
                head_back,
                paint,
            ));
        }
        if !labels[link_of[j]].is_empty() {
            let lines = &labels[link_of[j]];
            let (mid, cp, cq) = mids[mids.len() / 2];
            let (px, py) = point(mid, (cp + cq) / 2.0);
            let w = widest(lines, m, false) + 10.0;
            let h = lines.len() as f32 * m.line + 4.0;
            scene.prims.push(Prim::Box {
                key: None,
                x: px - w / 2.0,
                y: py - h / 2.0,
                w,
                h,
                fill: Some(Paint::Sunken),
                line: None,
                radius: 3.0,
            });
            scene.prims.push(Prim::Text {
                key: Some(format!("{key}/label")),
                x: px - w / 2.0,
                y: py - h / 2.0,
                w,
                h,
                lines: lines.clone(),
                bold: false,
                paint: Paint::Body,
                centre: true,
            });
        }
    }
    // Links from a node to itself: a loop at the side no other link leaves by.
    let mut said = vec![0usize; n];
    for (k, e) in f.edges.iter().enumerate() {
        if e.from != e.to {
            continue;
        }
        let (x, y, w, h) = rect_of(&spots[e.from]);
        let key = format!("e{k}");
        // Its corners, `out` from the side and `over` from the middle of it.
        let corner = |out: f32, over: f32| {
            if horizontal {
                (x + w / 2.0 + over, y + h + out)
            } else {
                (x + w + out, y + h / 2.0 + over)
            }
        };
        let pad = |head: Head| if head == Head::None { 0.0 } else { HEAD_L };
        let pts = [
            corner(pad(e.start), -7.0),
            corner(LOOP, -7.0),
            corner(LOOP, 7.0),
            corner(pad(e.end), 7.0),
        ];
        for (s, wv) in pts.windows(2).enumerate() {
            scene.prims.push(Prim::Seg {
                key: Some(format!("{key}/s{s}")),
                x1: wv[0].0,
                y1: wv[0].1,
                x2: wv[1].0,
                y2: wv[1].1,
                thick: if e.line == Line::Thick { 2.5 } else { EDGE },
                dash: e.line == Line::Dotted,
                paint: Paint::Muted,
            });
        }
        let toward = if horizontal { Toward::Up } else { Toward::Left };
        for (head, over, name) in [(e.end, 7.0, "head"), (e.start, -7.0, "tail")] {
            if head != Head::None {
                let (px, py) = corner(0.0, over);
                let key = Some(format!("{key}/{name}"));
                scene
                    .prims
                    .push(tip(key, px, py, toward, head, Paint::Muted));
            }
        }
        let lines = &labels[k];
        if !lines.is_empty() {
            let above = said[e.from] as f32 * m.line;
            said[e.from] += lines.len();
            let (tw, th) = (widest(lines, m, false), lines.len() as f32 * m.line);
            let (lx, ly) = if horizontal {
                (x + (w - tw) / 2.0, y + h + LOOP + 2.0 + above)
            } else {
                let all = loops[e.from].1 as f32 * m.line;
                (x + w + LOOP + 5.0, y + (h - all) / 2.0 + above)
            };
            scene.prims.push(Prim::Text {
                key: Some(format!("{key}/label")),
                x: lx,
                y: ly,
                w: tw,
                h: th,
                lines: lines.clone(),
                bold: false,
                paint: Paint::Body,
                centre: false,
            });
        }
    }
    // Nodes.
    for (v, node) in f.nodes.iter().enumerate() {
        let (x, y, w, h) = rect_of(&spots[v]);
        let key = Some(format!("n{v}"));
        let lines = sizes[v].2.clone();
        match node.shape {
            Shape::Rect | Shape::Round | Shape::Stadium | Shape::Subroutine | Shape::Circle => {
                let radius = match node.shape {
                    Shape::Rect | Shape::Subroutine => 4.0,
                    Shape::Round => 10.0,
                    _ => h.min(w) / 2.0,
                };
                scene.prims.push(Prim::Box {
                    key,
                    x,
                    y,
                    w,
                    h,
                    fill: Some(Paint::Raised),
                    line: Some(Paint::LineStrong),
                    radius,
                });
                if node.shape == Shape::Subroutine {
                    for dx in [7.0, w - 7.0] {
                        scene.prims.push(Prim::Seg {
                            key: None,
                            x1: x + dx,
                            y1: y + 1.0,
                            x2: x + dx,
                            y2: y + h - 1.0,
                            thick: 1.0,
                            dash: false,
                            paint: Paint::LineStrong,
                        });
                    }
                }
            }
            Shape::Diamond | Shape::Hexagon | Shape::Slanted => scene.prims.push(Prim::Poly {
                key,
                x,
                y,
                w,
                h,
                shape: node.shape,
                fill: Paint::Raised,
                line: Paint::LineStrong,
            }),
        }
        scene.prims.push(Prim::Text {
            key: Some(format!("n{v}/t")),
            x,
            y,
            w,
            h,
            lines,
            bold: false,
            paint: Paint::Strong,
            centre: true,
        });
    }
    scene
}

fn tip(key: Option<String>, x: f32, y: f32, toward: Toward, head: Head, paint: Paint) -> Prim {
    // Heads that are not arrows are drawn as arrows: the kind of end is in the text of the
    // diagram; its drawing is a head.
    let _ = head;
    Prim::Head {
        key,
        x,
        y,
        toward,
        paint,
    }
}

/// The corners of a path, without the points that are on a line between others or twice.
fn simplify(pts: &[(f32, f32)]) -> Vec<(f32, f32)> {
    let mut out: Vec<(f32, f32)> = Vec::with_capacity(pts.len());
    for &p in pts {
        if out
            .last()
            .is_some_and(|l| (l.0 - p.0).abs() < 0.01 && (l.1 - p.1).abs() < 0.01)
        {
            continue;
        }
        while out.len() >= 2 {
            let (a, b) = (out[out.len() - 2], out[out.len() - 1]);
            let along_x = (a.1 - b.1).abs() < 0.01 && (b.1 - p.1).abs() < 0.01;
            let along_y = (a.0 - b.0).abs() < 0.01 && (b.0 - p.0).abs() < 0.01;
            if along_x || along_y {
                out.pop();
            } else {
                break;
            }
        }
        out.push(p);
    }
    out
}

/// The path with its first segment shortened by `front` and its last by `back`.
fn shorten(path: &mut [(f32, f32)], front: f32, back: f32) {
    let n = path.len();
    if n < 2 {
        return;
    }
    let pull = |a: &mut (f32, f32), b: (f32, f32), by: f32| {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len = (dx * dx + dy * dy).sqrt();
        if len > 0.01 && by > 0.0 {
            let k = by.min(len) / len;
            a.0 += dx * k;
            a.1 += dy * k;
        }
    };
    let second = path[1];
    pull(&mut path[0], second, front);
    let before = path[n - 2];
    pull(&mut path[n - 1], before, back);
}

// ---- Sequence layout ----

pub(crate) fn sequence_scene(s: &Sequence, m: Metrics) -> Scene {
    let people = s.people.len();
    let heads: Vec<(f32, Vec<String>)> = s
        .people
        .iter()
        .map(|p| {
            let lines = wrap(&p.label, m, 180.0);
            (
                (widest(&lines, m, true) + 2.0 * PAD_X).max(64.0).ceil(),
                lines,
            )
        })
        .collect();
    let head_h = heads.iter().map(|h| h.1.len()).max().unwrap_or(1) as f32 * m.line + 2.0 * PAD_Y;
    // The distance between neighbours: the boxes and what is said between them.
    let mut gaps: Vec<f32> = (0..people.saturating_sub(1))
        .map(|i| (heads[i].0 + heads[i + 1].0) / 2.0 + 24.0)
        .collect();
    let spread = |gaps: &mut Vec<f32>, a: usize, b: usize, need: f32| {
        if a >= b {
            return;
        }
        let have: f32 = gaps[a..b].iter().sum();
        if have < need {
            let extra = (need - have) / (b - a) as f32;
            for g in &mut gaps[a..b] {
                *g += extra;
            }
        }
    };
    let mut number = 0;
    let numbered = |label: &str, k: usize| -> String {
        if label.is_empty() {
            format!("{k}")
        } else {
            format!("{k}. {label}")
        }
    };
    let mut labels: Vec<String> = Vec::new();
    for st in &s.steps {
        match st {
            Step::Message {
                from, to, label, ..
            } => {
                let label = if s.numbered {
                    number += 1;
                    numbered(label, number)
                } else {
                    label.clone()
                };
                let w = wrap(&label, m, 240.0);
                let lw = widest(&w, m, false);
                if from == to {
                    if *from + 1 < people {
                        spread(
                            &mut gaps,
                            *from,
                            *from + 1,
                            lw + 48.0 + heads[*from + 1].0 / 2.0,
                        );
                    }
                } else {
                    let (a, b) = (*from.min(to), *from.max(to));
                    spread(&mut gaps, a, b, lw + 30.0);
                }
                labels.push(label);
            }
            Step::Note { from, to, text, .. } => {
                let w = wrap(text, m, 240.0);
                let nw = widest(&w, m, false) + 20.0;
                if from != to {
                    spread(&mut gaps, *from, *to, nw - 20.0);
                }
                labels.push(String::new());
            }
            _ => labels.push(String::new()),
        }
    }
    let mut xs = Vec::with_capacity(people);
    let mut x = 0.0;
    for i in 0..people {
        if i > 0 {
            x += gaps[i - 1];
        }
        xs.push(x);
    }
    let mut scene = Scene::default();
    let mut frames: Vec<Prim> = Vec::new();
    let mut body: Vec<Prim> = Vec::new();
    let mut y = head_h + 14.0;
    // Open blocks: where each began, and how far across its contents go.
    struct Open {
        name: String,
        text: String,
        y: f32,
        x0: f32,
        x1: f32,
        branches: Vec<(f32, String)>,
    }
    let mut open: Vec<Open> = Vec::new();
    let (mut lo, mut hi) = (
        xs.first().copied().unwrap_or(0.0) - heads[0].0 / 2.0,
        xs.last().copied().unwrap_or(0.0) + heads[people - 1].0 / 2.0,
    );
    let widen = |open: &mut Vec<Open>, a: f32, b: f32| {
        for o in open.iter_mut() {
            o.x0 = o.x0.min(a);
            o.x1 = o.x1.max(b);
        }
    };
    let mut m_index = 0;
    let mut block_no = 0;
    for (k, st) in s.steps.iter().enumerate() {
        match st {
            Step::Message {
                from,
                to,
                dashed,
                tip: kind,
                ..
            } => {
                let label = wrap(&labels[k], m, 240.0);
                let lh = label.len() as f32 * m.line;
                let paint = Paint::Body;
                let key = format!("m{m_index}");
                m_index += 1;
                let (x1, x2) = (xs[*from], xs[*to]);
                if from == to {
                    let ly = y + lh + 4.0;
                    let right = x1 + 34.0;
                    widen(&mut open, x1 - 8.0, right + widest(&label, m, false) + 4.0);
                    hi = hi.max(right + widest(&label, m, false) + 8.0);
                    body.push(Prim::Text {
                        key: Some(format!("{key}/label")),
                        x: x1 + 8.0,
                        y,
                        w: widest(&label, m, false) + 4.0,
                        h: lh,
                        lines: label,
                        bold: false,
                        paint: Paint::Body,
                        centre: false,
                    });
                    let pts = [
                        (x1, ly),
                        (right - 12.0, ly),
                        (right - 12.0, ly + 18.0),
                        (x1 + HEAD_L, ly + 18.0),
                    ];
                    for (j, w) in pts.windows(2).enumerate() {
                        body.push(Prim::Seg {
                            key: Some(format!("{key}/s{j}")),
                            x1: w[0].0,
                            y1: w[0].1,
                            x2: w[1].0,
                            y2: w[1].1,
                            thick: 1.2,
                            dash: *dashed,
                            paint,
                        });
                    }
                    body.push(tip(
                        Some(format!("{key}/head")),
                        x1,
                        ly + 18.0,
                        Toward::Left,
                        Head::Arrow,
                        paint,
                    ));
                    y += lh + 4.0 + 18.0 + 14.0;
                } else {
                    let ly = y + lh + 6.0;
                    let right = x2 > x1;
                    widen(&mut open, x1.min(x2) - 8.0, x1.max(x2) + 8.0);
                    let (a, b) = (x1.min(x2), x1.max(x2));
                    let lw = widest(&label, m, false) + 6.0;
                    body.push(Prim::Text {
                        key: Some(format!("{key}/label")),
                        x: (a + b) / 2.0 - lw / 2.0,
                        y,
                        w: lw,
                        h: lh,
                        lines: label,
                        bold: false,
                        paint: Paint::Body,
                        centre: true,
                    });
                    let stop = if matches!(kind, Tip::Open) {
                        0.0
                    } else {
                        HEAD_L
                    };
                    let (sx, ex) = if right {
                        (x1, x2 - stop)
                    } else {
                        (x1, x2 + stop)
                    };
                    body.push(Prim::Seg {
                        key: Some(format!("{key}/line")),
                        x1: sx,
                        y1: ly,
                        x2: ex,
                        y2: ly,
                        thick: 1.2,
                        dash: *dashed,
                        paint,
                    });
                    if !matches!(kind, Tip::Open) {
                        let toward = if right { Toward::Right } else { Toward::Left };
                        body.push(tip(
                            Some(format!("{key}/head")),
                            x2,
                            ly,
                            toward,
                            Head::Arrow,
                            paint,
                        ));
                    }
                    y += lh + 6.0 + 16.0;
                }
            }
            Step::Note {
                from,
                to,
                side,
                text,
            } => {
                let lines = wrap(text, m, 240.0);
                let nw = (widest(&lines, m, false) + 20.0).max(48.0);
                let nh = lines.len() as f32 * m.line + 10.0;
                let (x0, x1) = match side {
                    Side::Over if from == to => (xs[*from] - nw / 2.0, xs[*from] + nw / 2.0),
                    Side::Over => {
                        let mid = (xs[*from] + xs[*to]) / 2.0;
                        let w = nw.max(xs[*to] - xs[*from] + 20.0);
                        (mid - w / 2.0, mid + w / 2.0)
                    }
                    Side::Left => (xs[*from] - 12.0 - nw, xs[*from] - 12.0),
                    Side::Right => (xs[*from] + 12.0, xs[*from] + 12.0 + nw),
                };
                lo = lo.min(x0);
                hi = hi.max(x1);
                widen(&mut open, x0 - 4.0, x1 + 4.0);
                body.push(Prim::Box {
                    key: Some(format!("note{k}")),
                    x: x0,
                    y,
                    w: x1 - x0,
                    h: nh,
                    fill: Some(Paint::Sunken),
                    line: Some(Paint::Line),
                    radius: 3.0,
                });
                body.push(Prim::Text {
                    key: Some(format!("note{k}/t")),
                    x: x0,
                    y,
                    w: x1 - x0,
                    h: nh,
                    lines,
                    bold: false,
                    paint: Paint::Body,
                    centre: true,
                });
                y += nh + 12.0;
            }
            Step::Begin(name, text) => {
                open.push(Open {
                    name: name.clone(),
                    text: text.clone(),
                    y,
                    x0: f32::MAX,
                    x1: f32::MIN,
                    branches: Vec::new(),
                });
                y += m.line + 10.0;
            }
            Step::Branch(text) => {
                if let Some(o) = open.last_mut() {
                    o.branches.push((y + 2.0, text.clone()));
                }
                y += m.line + 10.0;
            }
            Step::End => {
                if let Some(o) = open.pop() {
                    let (mut x0, mut x1) = (o.x0, o.x1);
                    if x0 > x1 {
                        (x0, x1) = (lo, hi);
                    }
                    let (x0, x1) = (x0 - 6.0, x1 + 6.0);
                    // Blocks inside one another: the outer one is wider.
                    for outer in open.iter_mut() {
                        outer.x0 = outer.x0.min(x0 - 6.0);
                        outer.x1 = outer.x1.max(x1 + 6.0);
                    }
                    let h = y - o.y;
                    let id = block_no;
                    block_no += 1;
                    frames.push(Prim::Box {
                        key: Some(format!("block{id}")),
                        x: x0,
                        y: o.y,
                        w: x1 - x0,
                        h,
                        fill: None,
                        line: Some(Paint::LineStrong),
                        radius: 3.0,
                    });
                    let tag = width_of(&o.name, m.size, true) + 14.0;
                    frames.push(Prim::Box {
                        key: Some(format!("block{id}/tag")),
                        x: x0,
                        y: o.y,
                        w: tag,
                        h: m.line + 2.0,
                        fill: Some(Paint::Sunken),
                        line: Some(Paint::LineStrong),
                        radius: 3.0,
                    });
                    frames.push(Prim::Text {
                        key: None,
                        x: x0,
                        y: o.y + 1.0,
                        w: tag,
                        h: m.line,
                        lines: vec![o.name.clone()],
                        bold: true,
                        paint: Paint::Strong,
                        centre: true,
                    });
                    if !o.text.is_empty() {
                        frames.push(Prim::Text {
                            key: Some(format!("block{id}/text")),
                            x: x0 + tag + 8.0,
                            y: o.y + 1.0,
                            w: width_of(&format!("[{}]", o.text), m.size, false) + 4.0,
                            h: m.line,
                            lines: vec![format!("[{}]", o.text)],
                            bold: false,
                            paint: Paint::Body,
                            centre: false,
                        });
                    }
                    for (by, text) in o.branches {
                        frames.push(Prim::Seg {
                            key: None,
                            x1: x0,
                            y1: by,
                            x2: x1,
                            y2: by,
                            thick: 1.0,
                            dash: true,
                            paint: Paint::LineStrong,
                        });
                        if !text.is_empty() {
                            let t = format!("[{text}]");
                            frames.push(Prim::Text {
                                key: None,
                                x: x0 + 8.0,
                                y: by + 1.0,
                                w: width_of(&t, m.size, false) + 4.0,
                                h: m.line,
                                lines: vec![t],
                                bold: false,
                                paint: Paint::Body,
                                centre: false,
                            });
                        }
                    }
                    y += 8.0;
                }
            }
        }
    }
    let bottom = y + 6.0;
    // Lifelines, then the boxes of the people at both ends.
    scene.prims.extend(frames);
    for (i, &x) in xs.iter().enumerate().take(people) {
        scene.prims.push(Prim::Seg {
            key: Some(format!("life{i}")),
            x1: x,
            y1: head_h,
            x2: x,
            y2: bottom,
            thick: 1.0,
            dash: true,
            paint: Paint::LineStrong,
        });
    }
    scene.prims.extend(body);
    for (i, (w, lines)) in heads.iter().enumerate() {
        for (top, tag) in [(0.0, "p"), (bottom, "q")] {
            scene.prims.push(Prim::Box {
                key: Some(format!("{tag}{i}")),
                x: xs[i] - w / 2.0,
                y: top,
                w: *w,
                h: head_h,
                fill: Some(Paint::Raised),
                line: Some(Paint::LineStrong),
                radius: if s.people[i].actor { head_h / 2.0 } else { 4.0 },
            });
            scene.prims.push(Prim::Text {
                key: Some(format!("{tag}{i}/t")),
                x: xs[i] - w / 2.0,
                y: top,
                w: *w,
                h: head_h,
                lines: lines.clone(),
                bold: true,
                paint: Paint::Strong,
                centre: true,
            });
        }
    }
    scene
}

// ---- Elements ----

struct Icons {
    cache: HashMap<String, Option<Icon>>,
}

impl Icons {
    fn get(&mut self, name: &str, svg: impl FnOnce() -> String) -> Option<Icon> {
        self.cache
            .entry(name.to_string())
            .or_insert_with(|| Icon::from_svg(name, &svg()).ok())
            .clone()
    }
}

fn head_svg(toward: Toward) -> String {
    let (w, h, pts) = match toward {
        Toward::Down => (
            HEAD_W,
            HEAD_L,
            format!("0,0 {HEAD_W},0 {},{HEAD_L}", HEAD_W / 2.0),
        ),
        Toward::Up => (
            HEAD_W,
            HEAD_L,
            format!("0,{HEAD_L} {HEAD_W},{HEAD_L} {},0", HEAD_W / 2.0),
        ),
        Toward::Right => (
            HEAD_L,
            HEAD_W,
            format!("0,0 0,{HEAD_W} {HEAD_L},{}", HEAD_W / 2.0),
        ),
        Toward::Left => (
            HEAD_L,
            HEAD_W,
            format!("{HEAD_L},0 {HEAD_L},{HEAD_W} 0,{}", HEAD_W / 2.0),
        ),
    };
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\"><polygon points=\"{pts}\"/></svg>"
    )
}

fn poly_svg(shape: Shape, w: f32, h: f32, stroke: bool) -> String {
    let pts: Vec<(f32, f32)> = match shape {
        Shape::Diamond => vec![(w / 2.0, 0.0), (w, h / 2.0), (w / 2.0, h), (0.0, h / 2.0)],
        Shape::Hexagon => {
            let i = h * 0.3;
            vec![
                (i, 0.0),
                (w - i, 0.0),
                (w, h / 2.0),
                (w - i, h),
                (i, h),
                (0.0, h / 2.0),
            ]
        }
        _ => {
            let k = h * 0.25;
            vec![(k, 0.0), (w, 0.0), (w - k, h), (0.0, h)]
        }
    };
    let list = pts
        .iter()
        .map(|(x, y)| format!("{x},{y}"))
        .collect::<Vec<_>>()
        .join(" ");
    if stroke {
        // Inset by half a line, so that the line is inside the box.
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\"><polygon points=\"{list}\" fill=\"none\" stroke=\"#000\" stroke-width=\"1.2\" stroke-linejoin=\"round\" transform=\"translate(0.6 0.6) scale({} {})\"/></svg>",
            (w - 1.2) / w,
            (h - 1.2) / h
        )
    } else {
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\"><polygon points=\"{list}\"/></svg>"
        )
    }
}

/// The scene as elements in a box as large as the drawing, with `PAD` round it.
fn emit<S: 'static>(scene: &Scene, t: &Theme, m: Metrics, key: &str) -> (El<S>, f32, f32) {
    const PAD: f32 = 10.0;
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for p in &scene.prims {
        let b = p.bounds();
        x0 = x0.min(b.0);
        y0 = y0.min(b.1);
        x1 = x1.max(b.2);
        y1 = y1.max(b.3);
    }
    if x0 > x1 {
        return (el().size(0.0, 0.0), 0.0, 0.0);
    }
    let (ox, oy) = (PAD - x0, PAD - y0);
    let (w, h) = ((x1 - x0 + 2.0 * PAD).ceil(), (y1 - y0 + 2.0 * PAD).ceil());
    let mut icons = Icons {
        cache: HashMap::new(),
    };
    let mut kids: Vec<El<S>> = Vec::with_capacity(scene.prims.len());
    let place = |e: El<S>, k: &Option<String>, x: f32, y: f32| -> El<S> {
        let e = e.absolute().left(x + ox).top(y + oy);
        match k {
            Some(k) => e.key(format!("{key}/{k}")),
            None => e,
        }
    };
    let dashed_segs = scene
        .prims
        .iter()
        .filter(|p| matches!(p, Prim::Seg { dash: true, .. }))
        .count();
    let per_seg_cap = (MAX_TOTAL_DASHES / dashed_segs.max(1)).min(MAX_DASHES_PER_SEG);
    let mut total_dashes = 0usize;
    for p in &scene.prims {
        match p {
            Prim::Box {
                key: k,
                x,
                y,
                w,
                h,
                fill,
                line,
                radius,
            } => {
                let mut e = el().size(*w, *h).radius(*radius);
                if let Some(f) = fill {
                    e = e.fill(color(*f, t));
                }
                if let Some(l) = line {
                    e = e.border(1.0, color(*l, t));
                }
                kids.push(place(e, k, *x, *y));
            }
            Prim::Seg {
                key: k,
                x1,
                y1,
                x2,
                y2,
                thick,
                dash,
                paint,
            } => {
                let c = color(*paint, t);
                let (ax, ay) = (x1.min(*x2), y1.min(*y2));
                let (len_x, len_y) = ((x2 - x1).abs(), (y2 - y1).abs());
                let horizontal = len_x >= len_y;
                let len = if horizontal { len_x } else { len_y };
                let remaining = MAX_TOTAL_DASHES.saturating_sub(total_dashes);
                let cap = per_seg_cap.min(remaining);
                if !dash || cap < 2 {
                    let (w, h) = if horizontal {
                        (len + thick, *thick)
                    } else {
                        (*thick, len + thick)
                    };
                    let (px, py) = (ax - thick / 2.0, ay - thick / 2.0);
                    kids.push(place(el().size(w, h).fill(c), k, px, py));
                } else if len.is_finite() && len > 0.0 {
                    const BASE_ON: f32 = 4.0;
                    const BASE_OFF: f32 = 3.0;
                    const BASE_STEP: f32 = BASE_ON + BASE_OFF;
                    let (on, step) = if len > BASE_STEP * cap as f32 {
                        let step = len / cap as f32;
                        (step * (BASE_ON / BASE_STEP), step)
                    } else {
                        (BASE_ON, BASE_STEP)
                    };
                    for j in 0..cap {
                        let at = j as f32 * step;
                        if at >= len {
                            break;
                        }
                        let d = on.min(len - at);
                        let (w, h) = if horizontal { (d, *thick) } else { (*thick, d) };
                        let (px, py) = if horizontal {
                            (ax + at, ay - thick / 2.0)
                        } else {
                            (ax - thick / 2.0, ay + at)
                        };
                        let kk = if j == 0 { k.clone() } else { None };
                        kids.push(place(el().size(w, h).fill(c), &kk, px, py));
                        total_dashes += 1;
                    }
                }
            }
            Prim::Text {
                key: k,
                x,
                y,
                w,
                h,
                lines,
                bold,
                paint,
                centre,
            } => {
                let c = color(*paint, t);
                let mut e = col()
                    .size(*w, *h)
                    .justify(Justify::Center)
                    .align(if *centre { Align::Center } else { Align::Start });
                for (i, l) in lines.iter().enumerate() {
                    let mut line = text::<S>(l.as_str())
                        .font_size(m.size)
                        .line_height(m.line)
                        .color(c)
                        .wrap(false)
                        .unselectable();
                    if *bold {
                        line = line.weight(t.text.weight.semibold);
                    }
                    if let Some(k) = k {
                        line = line.key(format!("{key}/{k}/l{i}"));
                    }
                    e = e.child(line);
                }
                kids.push(place(e, k, *x, *y));
            }
            Prim::Head {
                key: k,
                x,
                y,
                toward,
                paint,
            } => {
                let (w, h) = match toward {
                    Toward::Up | Toward::Down => (HEAD_W, HEAD_L),
                    _ => (HEAD_L, HEAD_W),
                };
                let (px, py) = match toward {
                    Toward::Down => (x - w / 2.0, y - h),
                    Toward::Up => (x - w / 2.0, *y),
                    Toward::Right => (x - w, y - h / 2.0),
                    Toward::Left => (*x, y - h / 2.0),
                };
                let tw = *toward;
                if let Some(i) = icons.get(&format!("arrow {tw:?}"), || head_svg(tw)) {
                    let e = icon(i).color(color(*paint, t)).el::<S>().size(w, h);
                    kids.push(place(e, k, px, py));
                }
            }
            Prim::Poly {
                key: k,
                x,
                y,
                w,
                h,
                shape,
                fill,
                line,
            } => {
                let (sh, wv, hv) = (*shape, *w, *h);
                let name = format!("shape {sh:?} {wv:.1}x{hv:.1}");
                if let Some(i) = icons.get(&format!("{name} fill"), || poly_svg(sh, wv, hv, false))
                {
                    let e = icon(i).color(color(*fill, t)).el::<S>().size(wv, hv);
                    kids.push(place(e, k, *x, *y));
                }
                if let Some(i) = icons.get(&format!("{name} line"), || poly_svg(sh, wv, hv, true)) {
                    let e = icon(i).color(color(*line, t)).el::<S>().size(wv, hv);
                    kids.push(place(e, &None, *x, *y));
                }
            }
        }
    }
    let canvas = el().size(w, h).shrink(0.0).children(kids);
    (canvas, w, h)
}

/// The diagram as an element: a box that holds the drawing, which scrolls along x where the
/// message is narrower.
pub(crate) fn view<S: 'static>(d: &Diagram, source: &str, key: String, cx: &Ctx<S>) -> El<S> {
    let t = cx.t;
    let m = Metrics {
        size: t.text.sm.size,
        line: t.text.sm.line,
    };
    let scene = match d {
        Diagram::Flow(f) => flow_scene(f, m),
        Diagram::Sequence(s) => sequence_scene(s, m),
        Diagram::Extra(e) => return crate::diagram_extra::view(e, source, key, cx),
    };
    let (canvas, _, h) = emit::<S>(&scene, t, m, &key);
    let body = row()
        .child(el().grow(1.0).w(0.0))
        .child(canvas)
        .child(el().grow(1.0).w(0.0));
    let _ = h;
    col()
        .key(key)
        .role(Role::Image)
        .label(source.trim())
        .fill(t.colors.sunken)
        .border(1.0, t.colors.line)
        .radius(t.radii.medium)
        .pad(t.spacing.s3)
        .scroll_x()
        .child(body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[test]
    fn dashed_segment_emission_is_bounded_for_wide_sequence_diagram() {
        let mut src = format!("sequenceDiagram\nparticipant A as {}\n", "a".repeat(8_000));
        for _ in 0..390 {
            src.push_str("A-->>B:x\n");
        }
        assert!(src.len() <= MAX_LEN, "len={}", src.len());

        let Some(Diagram::Sequence(seq)) = parse(&src) else {
            panic!("expected wide sequence diagram to parse");
        };
        let t = Theme::light();
        let m = Metrics {
            size: t.text.sm.size,
            line: t.text.sm.line,
        };
        let t0 = Instant::now();
        let scene = sequence_scene(&seq, m);
        let (_canvas, w, h) = emit::<()>(&scene, &t, m, "diag");
        assert!(
            t0.elapsed().as_secs() < 2,
            "wide dashed sequence diagram emit took {:?}",
            t0.elapsed()
        );
        assert!(w > 1000.0 && h > 100.0);
    }

    #[test]
    fn normal_dashed_segments_keep_crisp_dash_count() {
        let mut scene = Scene { prims: Vec::new() };
        scene.prims.push(Prim::Seg {
            key: Some("seg".into()),
            x1: 0.0,
            y1: 0.0,
            x2: 70.0,
            y2: 0.0,
            thick: 1.0,
            dash: true,
            paint: Paint::LineStrong,
        });
        let t = Theme::light();
        let m = Metrics {
            size: t.text.sm.size,
            line: t.text.sm.line,
        };
        let (_canvas, w, h) = emit::<()>(&scene, &t, m, "diag");
        assert!(w >= 70.0 && h >= 20.0);
    }

    #[test]
    fn flow_and_sequence_ignore_accessibility_and_title_directives() {
        let flow_src = "\
flowchart TD
  accTitle: Deploy flow
  accDescr: Release pipeline stages
  title Release overview
  accTitle:CompactTitle
  accDescr:CompactDescr
  title: Colon title
  A[Build] --> B[Deploy]
";
        let Some(Diagram::Flow(f)) = parse(flow_src) else {
            panic!("expected flowchart with accessibility and title directives to parse");
        };
        assert_eq!(f.nodes.len(), 2);
        assert_eq!(f.edges.len(), 1);
        assert_eq!(f.nodes[0].label, "Build");
        assert_eq!(f.nodes[1].label, "Deploy");

        // A node literally named `title` still links normally.
        let Some(Diagram::Flow(named_title)) = parse("flowchart TD\n  title --> body") else {
            panic!("expected node named `title` to remain parseable");
        };
        assert_eq!(named_title.nodes.len(), 2);
        assert_eq!(named_title.nodes[0].id, "title");
        assert_eq!(named_title.edges.len(), 1);

        let seq_src = "\
sequenceDiagram
  accTitle: Auth handshake
  accDescr: Token exchange between client and server
  title Auth flow
  accTitle:TightTitle
  accDescr:TightDescr
  title: Colon title
  Alice->>Bob: Request
  Bob-->>Alice: Token
";
        let Some(Diagram::Sequence(s)) = parse(seq_src) else {
            panic!("expected sequence diagram with accessibility and title directives to parse");
        };
        assert_eq!(s.people.len(), 2);
        assert_eq!(s.steps.len(), 2);
    }

    #[test]
    fn a_comment_is_a_line_of_its_own_and_two_percent_signs_in_a_line_are_words() {
        let flow_src = "\
%% before the first line
flowchart LR
  %% a note; A --> Z
  A[50%% done] --> B[\"100%% ok\"]
";
        let Some(Diagram::Flow(f)) = parse(flow_src) else {
            panic!("expected a flowchart with comments and %% in labels to parse");
        };
        let labels: Vec<_> = f.nodes.iter().map(|n| n.label.as_str()).collect();
        assert_eq!(labels, ["50%% done", "100%% ok"]);
        assert_eq!(f.edges.len(), 1);

        let seq_src = "\
sequenceDiagram
  %% a note
  Alice->>Bob: progress 100%% done
";
        let Some(Diagram::Sequence(s)) = parse(seq_src) else {
            panic!("expected a sequence diagram with %% in a message to parse");
        };
        assert_eq!(s.steps.len(), 1);
        match &s.steps[0] {
            Step::Message { label, .. } => assert_eq!(label, "progress 100%% done"),
            other => panic!("unexpected step: {other:?}"),
        }
    }

    #[test]
    fn a_node_called_title_with_a_class_is_a_node() {
        let Some(Diagram::Flow(f)) = parse("flowchart TD\n  title:::big --> B") else {
            panic!("expected `title:::big` to parse as a node");
        };
        assert_eq!(f.nodes[0].id, "title");
        assert_eq!(f.edges.len(), 1);
    }

    #[test]
    fn chained_node_class_suffixes_are_accepted_up_to_bound() {
        let chained = "\
flowchart TD
  A[Start]:::primary:::bold --> B[End] :::secondary :::muted
";
        let Some(Diagram::Flow(f)) = parse(chained) else {
            panic!("expected chained ::: class suffixes to parse");
        };
        assert_eq!(f.nodes.len(), 2);
        assert_eq!(f.nodes[0].label, "Start");
        assert_eq!(f.nodes[1].label, "End");
        assert_eq!(f.edges.len(), 1);

        let at_limit = "flowchart TD\n  A:::c1:::c2:::c3:::c4:::c5:::c6:::c7:::c8 --> B";
        assert!(matches!(parse(at_limit), Some(Diagram::Flow(_))));

        let over_limit = "flowchart TD\n  A:::c1:::c2:::c3:::c4:::c5:::c6:::c7:::c8:::c9 --> B";
        assert!(parse(over_limit).is_none());

        let malformed = "flowchart TD\n  A::: --> B";
        assert!(parse(malformed).is_none());
    }
}
