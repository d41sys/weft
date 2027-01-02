//! Bounded readers and geometry for the smaller Mermaid diagram families.
//! Unsupported statements reject the whole diagram so its exact source remains visible.

use crate::diagram::{LABEL_LIMIT, Metrics, widest, width_of, wrap};
use crate::view::Ctx;
use weft::{El, Path, Point, Rect, Role, Theme, col, el, path, text};

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Node {
    pub id: String,
    pub label: String,
    pub members: Vec<String>,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Edge {
    pub from: String,
    pub to: String,
    pub label: String,
    pub relation: String,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Task {
    pub label: String,
    pub section: String,
    pub start: i32,
    pub days: i32,
}
/// What a diagram is called when it has no title of its own: the table's words for it
/// (`Words::diagram`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    State,
    Class,
    Entity,
    Pie,
    Gantt,
    Timeline,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Extra {
    Graph(Kind, Vec<Node>, Vec<Edge>),
    Pie(String, Vec<(String, f64)>),
    Gantt(String, Vec<Task>),
    Timeline(String, Vec<(String, String)>),
}
fn ident(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 80
        && s.chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
}
fn bounded(s: &str) -> bool {
    !s.trim().is_empty() && s.len() <= 160
}
fn node(nodes: &mut Vec<Node>, id: &str) -> Option<usize> {
    if !ident(id) && id != "[*]" {
        return None;
    }
    if let Some(i) = nodes.iter().position(|n| n.id == id) {
        return Some(i);
    }
    if nodes.len() >= 100 {
        return None;
    }
    nodes.push(Node {
        id: id.into(),
        label: id.into(),
        members: Vec::new(),
    });
    Some(nodes.len() - 1)
}
fn date(s: &str) -> Option<i32> {
    let mut p = s.split('-');
    let y: i32 = p.next()?.parse().ok()?;
    let m: u32 = p.next()?.parse().ok()?;
    let d: u32 = p.next()?.parse().ok()?;
    if p.next().is_some() || !(1..=9999).contains(&y) || !(1..=12).contains(&m) {
        return None;
    }
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let days = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    if d == 0 || d > days[(m - 1) as usize] {
        return None;
    }
    let prior = y - 1;
    let before = 365 * prior + prior / 4 - prior / 100 + prior / 400;
    Some(before + days[..(m - 1) as usize].iter().sum::<u32>() as i32 + d as i32)
}
pub(crate) fn parse(head: &str, lines: &[&str]) -> Option<Extra> {
    let graph_kind = match head {
        "stateDiagram" | "stateDiagram-v2" => Some(Kind::State),
        "classDiagram" => Some(Kind::Class),
        "erDiagram" => Some(Kind::Entity),
        _ => None,
    };
    let mut nodes = Vec::new();
    let mut edges = Vec::new();
    let mut pie = Vec::new();
    let mut tasks = Vec::new();
    let mut events = Vec::new();
    let mut title = String::new();
    let mut section = String::new();
    let mut active: Option<usize> = None;
    let mut date_format = false;
    if graph_kind.is_none() && !matches!(head, "pie" | "gantt" | "timeline") {
        return None;
    }
    for raw in lines {
        if raw.len() > 512 {
            return None;
        }
        let line = raw.trim().trim_end_matches(';').trim();
        if line.is_empty() || line.starts_with("%%") {
            continue;
        }
        if let Some(s) = line.strip_prefix("title ") {
            if graph_kind.is_some() || !title.is_empty() || !bounded(s) {
                return None;
            }
            title = s.trim().into();
            continue;
        }
        match head {
            "stateDiagram" | "stateDiagram-v2" => {
                if matches!(line, "direction LR" | "direction TB") {
                    continue;
                }
                if let Some((a, b)) = line.split_once("-->") {
                    let (b, label) = b.split_once(':').unwrap_or((b, ""));
                    let (a, b) = (a.trim(), b.trim());
                    if label.len() > 160 {
                        return None;
                    }
                    node(&mut nodes, a)?;
                    node(&mut nodes, b)?;
                    edges.push(Edge {
                        from: a.into(),
                        to: b.into(),
                        label: label.trim().into(),
                        relation: "-->".into(),
                    });
                } else if let Some((id, label)) = line
                    .strip_prefix("state ")
                    .and_then(|s| s.split_once(" as "))
                {
                    if !bounded(label) {
                        return None;
                    }
                    let i = node(&mut nodes, id.trim())?;
                    nodes[i].label = label.trim().into();
                } else if let Some((id, label)) = line.split_once(':') {
                    if !bounded(label) {
                        return None;
                    }
                    let i = node(&mut nodes, id.trim())?;
                    nodes[i].label = label.trim().into();
                } else {
                    return None;
                }
            }
            "classDiagram" | "erDiagram" => {
                if line == "}" {
                    active.take()?;
                    continue;
                }
                if let Some(i) = active {
                    if !bounded(line) || line.contains('{') || nodes[i].members.len() >= 30 {
                        return None;
                    }
                    nodes[i].members.push(line.into());
                    continue;
                }
                if let Some(s) = line.strip_suffix('{') {
                    let id = s.trim().strip_prefix("class ").unwrap_or(s.trim());
                    if !ident(id) {
                        return None;
                    }
                    active = Some(node(&mut nodes, id)?);
                    continue;
                }
                if let Some(id) = line.strip_prefix("class ") {
                    node(&mut nodes, id.trim())?;
                    continue;
                }
                if head == "classDiagram"
                    && let Some((id, member)) = line.split_once(':')
                    && ident(id.trim())
                    && bounded(member)
                {
                    let i = node(&mut nodes, id.trim())?;
                    if nodes[i].members.len() >= 30 {
                        return None;
                    }
                    nodes[i].members.push(member.trim().into());
                    continue;
                }
                let (relation, label) = if head == "erDiagram" {
                    let (a, b) = line.split_once(':')?;
                    (a, b.trim())
                } else {
                    (line, "")
                };
                let parts: Vec<_> = relation.split_whitespace().collect();
                if parts.len() != 3
                    || !ident(parts[0])
                    || !ident(parts[2])
                    || !bounded(parts[1])
                    || label.len() > 160
                {
                    return None;
                }
                let valid = if head == "classDiagram" {
                    matches!(
                        parts[1],
                        "<|--"
                            | "--|>"
                            | "*--"
                            | "--*"
                            | "o--"
                            | "--o"
                            | "-->"
                            | "<--"
                            | "--"
                            | "..>"
                            | "<.."
                            | ".."
                    )
                } else {
                    parts[1].split_once("--").is_some_and(|(a, b)| {
                        !a.is_empty()
                            && !b.is_empty()
                            && a.chars().all(|c| "|o{}".contains(c))
                            && b.chars().all(|c| "|o{}".contains(c))
                    })
                };
                if !valid {
                    return None;
                }
                node(&mut nodes, parts[0])?;
                node(&mut nodes, parts[2])?;
                edges.push(Edge {
                    from: parts[0].into(),
                    to: parts[2].into(),
                    label: label.into(),
                    relation: parts[1].into(),
                });
            }
            "pie" => {
                if line == "showData" {
                    continue;
                }
                let (label, value) = line.rsplit_once(':')?;
                let label = label.trim().trim_matches('"');
                let value: f64 = value.trim().parse().ok()?;
                // A number past these would be written with hundreds of digits.
                let drawn = f64::from(f32::MIN_POSITIVE)..=f64::from(f32::MAX);
                if !bounded(label) || !(value == 0.0 || drawn.contains(&value)) {
                    return None;
                }
                pie.push((label.into(), value));
            }
            "gantt" => {
                if let Some(fmt) = line.strip_prefix("dateFormat ") {
                    if fmt != "YYYY-MM-DD" || date_format {
                        return None;
                    }
                    date_format = true;
                    continue;
                }
                if let Some(s) = line.strip_prefix("section ") {
                    if !bounded(s) {
                        return None;
                    }
                    section = s.trim().into();
                    continue;
                }
                let (label, spec) = line.split_once(':')?;
                if !bounded(label) {
                    return None;
                }
                let parts: Vec<_> = spec.split(',').map(str::trim).collect();
                if parts.len() != 2 {
                    return None;
                }
                let start = date(parts[0])?;
                let days: i32 = parts[1].strip_suffix('d')?.parse().ok()?;
                if !(1..=36500).contains(&days) {
                    return None;
                }
                tasks.push(Task {
                    label: label.trim().into(),
                    section: section.clone(),
                    start,
                    days,
                });
            }
            "timeline" => {
                if let Some(s) = line.strip_prefix("section ") {
                    if !bounded(s) {
                        return None;
                    }
                    section = s.trim().into();
                    continue;
                }
                let (when, event) = line.split_once(':')?;
                if !bounded(when) || !bounded(event) {
                    return None;
                }
                let detail = if section.is_empty() {
                    event.trim().into()
                } else {
                    format!("{} · {}", section, event.trim())
                };
                events.push((when.trim().into(), detail));
            }
            _ => return None,
        }
        if nodes.len() > 100
            || edges.len() > 100
            || pie.len() > 100
            || tasks.len() > 100
            || events.len() > 100
        {
            return None;
        }
    }
    if active.is_some() {
        return None;
    }
    match head {
        "stateDiagram" | "stateDiagram-v2" | "classDiagram" | "erDiagram" if !nodes.is_empty() => {
            Some(Extra::Graph(graph_kind?, nodes, edges))
        }
        "pie" if !pie.is_empty() && pie.iter().any(|(_, v)| *v > 0.0) => {
            Some(Extra::Pie(title, pie))
        }
        "gantt" if !tasks.is_empty() => Some(Extra::Gantt(title, tasks)),
        "timeline" if !events.is_empty() => Some(Extra::Timeline(title, events)),
        _ => None,
    }
}
/// The type of these drawings. Boxes, columns and steps are sized from it.
const TYPE: Metrics = Metrics {
    size: 14.0,
    line: 20.0,
};
/// How far apart the lines of the words on a link are.
const CAPTION: f32 = 16.0;
/// How wide the words on a link may be before they are broken.
const CAPTION_LIMIT: f32 = 160.0;
/// How wide the words of a timeline may be before they are broken.
const EVENT_LIMIT: f32 = 170.0;

fn wide(s: &str) -> f32 {
    width_of(s, TYPE.size, false)
}

/// A link of a graph, as it is drawn: the corners of its line, and its words with the place of
/// the first.
struct Way {
    points: Vec<(f32, f32)>,
    words: Vec<String>,
    x: f32,
    y: f32,
}

/// A graph laid out: nodes in rows of three, links between them.
struct Grid {
    /// The box of each node: its left, top, width and height.
    boxes: Vec<(f32, f32, f32, f32)>,
    /// The lines of each node's name.
    names: Vec<Vec<String>>,
    ways: Vec<Way>,
    width: f32,
    height: f32,
}

/// Where a link runs.
enum Run {
    /// Straight, beside the node or to the next, above it this many lines of the words of others.
    Beside(usize),
    /// Above the row it leaves by and the row it comes in by, this high over the lowest there.
    Above {
        leave: (usize, f32),
        enter: (usize, f32),
    },
}

fn grid(nodes: &[Node], edges: &[Edge]) -> Grid {
    let cols = nodes.len().clamp(1, 3);
    let rows = nodes.len().div_ceil(cols);
    let names: Vec<Vec<String>> = nodes
        .iter()
        .map(|n| wrap(&n.label, TYPE, LABEL_LIMIT))
        .collect();
    let node_w = nodes
        .iter()
        .zip(&names)
        .flat_map(|(n, name)| name.iter().chain(&n.members))
        .map(|s| wide(s) + 20.0)
        .fold(180.0, f32::max);
    let node_h = |i: usize| 16.0 + (names[i].len() + nodes[i].members.len()) as f32 * TYPE.line;
    let tallest = (0..nodes.len()).map(node_h).fold(0.0, f32::max);
    let place = |id: &str| nodes.iter().position(|n| n.id == id).unwrap();

    // Which way each link goes: straight where nothing is between its ends, else over the rows,
    // where each has a height of its own.
    let mut gap = 80.0f32;
    let mut beside = vec![(0usize, 0usize); rows * cols];
    let mut above = vec![0.0f32; rows];
    let mut runs = Vec::with_capacity(edges.len());
    for e in edges {
        let caption = if e.label.is_empty() {
            e.relation.clone()
        } else {
            format!("{} {}", e.relation, e.label)
        };
        let words = wrap(&caption, TYPE, CAPTION_LIMIT);
        let (a, b) = (place(&e.from), place(&e.to));
        let (row_a, row_b) = (a / cols, b / cols);
        let (links, lines) = &mut beside[a.min(b)];
        let run = if a == b || (row_a == row_b && a.abs_diff(b) == 1 && *links < 2) {
            let under = *lines;
            *links += 1;
            *lines += words.len();
            gap = gap.max(widest(&words, TYPE, false) + 24.0);
            Run::Beside(under)
        } else {
            let (leave, enter) = match row_a.cmp(&row_b) {
                std::cmp::Ordering::Equal => (row_a, row_a),
                std::cmp::Ordering::Less => (row_a + 1, row_b),
                std::cmp::Ordering::Greater => (row_a, row_b + 1),
            };
            let out = above[leave];
            above[leave] += words.len() as f32 * CAPTION + 6.0;
            let into = if enter == leave {
                out
            } else {
                let into = above[enter];
                above[enter] += 8.0;
                into
            };
            Run::Above {
                leave: (leave, out),
                enter: (enter, into),
            }
        };
        runs.push((a, b, run, words));
    }

    // Each row under the links that pass over it and the words that rise from beside its nodes.
    let mut tops = Vec::with_capacity(rows);
    let mut lowest = Vec::with_capacity(rows);
    let mut y = 19.0;
    for (r, links) in above.iter().enumerate() {
        let lines = beside[r * cols..(r + 1) * cols].iter().map(|b| b.1).max();
        let rise = lines.unwrap_or(0).saturating_sub(1) as f32 * CAPTION;
        let room = rise.max(if r == 0 { 16.0 } else { 29.0 });
        y += links;
        lowest.push(y);
        y += room;
        tops.push(y);
        y += tallest;
    }
    let boxes: Vec<(f32, f32, f32, f32)> = (0..nodes.len())
        .map(|i| {
            let x = 20.0 + (i % cols) as f32 * (node_w + gap);
            (x, tops[i / cols], node_w, node_h(i))
        })
        .collect();

    let mut width = cols as f32 * (node_w + gap) + 40.0;
    let mut ways = Vec::with_capacity(runs.len());
    for (a, b, run, words) in runs {
        let (from, to) = (boxes[a], boxes[b]);
        let tall = words.len() as f32 * CAPTION;
        let (points, over) = match run {
            Run::Beside(under) => {
                let y = from.1 + 18.0;
                let (x1, x2) = if a == b {
                    (from.0 + node_w, from.0 + node_w + 30.0)
                } else if a < b {
                    (from.0 + node_w, to.0)
                } else {
                    (from.0, to.0 + node_w)
                };
                (vec![(x1, y), (x2, y)], y - under as f32 * CAPTION)
            }
            Run::Above { leave, enter } => {
                let (x1, x2) = (from.0 + node_w / 2.0, to.0 + node_w / 2.0);
                let (out, into) = (lowest[leave.0] - leave.1, lowest[enter.0] - enter.1);
                // From the side of the one that faces the other.
                let y1 = if out < from.1 {
                    from.1
                } else {
                    from.1 + from.3
                };
                let y2 = if into < to.1 { to.1 } else { to.1 + to.3 };
                let mut points = vec![(x1, y1), (x1, out)];
                if leave.0 != enter.0 {
                    // Past the rows between, in the gap before the column.
                    points.extend([(to.0 - 8.0, out), (to.0 - 8.0, into)]);
                }
                points.extend([(x2, into), (x2, y2)]);
                (points, out)
            }
        };
        let x = points[0].0.min(points[points.len() - 1].0) + 4.0;
        width = width.max(x + widest(&words, TYPE, false) + 10.0);
        ways.push(Way {
            points,
            words,
            x,
            y: over - 2.0 - tall,
        });
    }
    Grid {
        boxes,
        names,
        ways,
        width,
        height: y + 64.0,
    }
}

fn at<S>(e: El<S>, x: f32, y: f32) -> El<S> {
    e.absolute().left(x).top(y)
}
fn line<S>(x: f32, y: f32, w: f32, h: f32, t: &Theme) -> El<S> {
    at(el().size(w.max(1.0), h.max(1.0)).fill(t.colors.line), x, y)
}
fn label<S: 'static>(s: &str, x: f32, y: f32, t: &Theme) -> El<S> {
    at(
        text(s.to_string())
            .font_size(TYPE.size)
            .color(t.colors.text_strong)
            .wrap(false)
            .unselectable(),
        x,
        y,
    )
}
fn dot<S: 'static>(x: f32, y: f32, t: &Theme) -> El<S> {
    at(
        el().size(12.0, 12.0).radius(6.0).fill(t.colors.accent),
        x - 6.0,
        y - 6.0,
    )
}
fn canvas<S: 'static>(
    kids: Vec<El<S>>,
    w: f32,
    h: f32,
    source: &str,
    key: String,
    t: &Theme,
) -> El<S> {
    col()
        .key(key)
        .role(Role::Image)
        .label(source.trim())
        .fill(t.colors.sunken)
        .border(1.0, t.colors.line)
        .radius(t.radii.medium)
        .pad(t.spacing.s3)
        .scroll_x()
        .child(el().size(w, h).shrink(0.0).children(kids))
}
pub(crate) fn view<S: 'static>(d: &Extra, source: &str, key: String, cx: &Ctx<S>) -> El<S> {
    let t = cx.t;
    let mut kids = Vec::new();
    let (w, h) = match d {
        Extra::Graph(kind, nodes, edges) => {
            kids.push(label(cx.w.diagram(*kind), 10.0, 0.0, t));
            let Grid {
                boxes,
                names,
                ways,
                width,
                height,
            } = grid(nodes, edges);
            for w in &ways {
                for ends in w.points.windows(2) {
                    let ((x1, y1), (x2, y2)) = (ends[0], ends[1]);
                    if x1 != x2 {
                        kids.push(line(x1.min(x2), y1, (x2 - x1).abs(), 2.0, t));
                    } else if y1 != y2 {
                        kids.push(line(x1, y1.min(y2), 2.0, (y2 - y1).abs(), t));
                    }
                }
            }
            for (i, n) in nodes.iter().enumerate() {
                let (x, y, w, h) = boxes[i];
                kids.push(at(
                    el().size(w, h)
                        .key(format!("{key}/node{i}"))
                        .fill(t.colors.raised)
                        .border(1.0, t.colors.line)
                        .radius(6.0),
                    x,
                    y,
                ));
                for (j, l) in names[i].iter().enumerate() {
                    kids.push(label(l, x + 10.0, y + 8.0 + j as f32 * TYPE.line, t));
                }
                let under = y + 14.0 + names[i].len() as f32 * TYPE.line;
                if !n.members.is_empty() {
                    kids.push(line(x, under, w, 1.0, t));
                }
                for (j, m) in n.members.iter().enumerate() {
                    kids.push(label(m, x + 10.0, under + 4.0 + j as f32 * TYPE.line, t));
                }
            }
            for w in &ways {
                let (x, y) = w.points[w.points.len() - 1];
                kids.push(dot(x, y, t));
                // Another link may pass behind the words.
                for (j, l) in w.words.iter().enumerate() {
                    let l = label(l, w.x, w.y + j as f32 * CAPTION, t);
                    kids.push(l.fill(t.colors.sunken));
                }
            }
            (width, height)
        }
        Extra::Pie(title, entries) => {
            kids.push(label(
                if title.is_empty() {
                    cx.w.diagram(Kind::Pie)
                } else {
                    title
                },
                10.0,
                0.0,
                t,
            ));
            let total: f64 = entries.iter().map(|(_, v)| v).sum();
            let mut angle = -std::f32::consts::FRAC_PI_2;
            let mut w = 500.0f32;
            for (i, (name, value)) in entries.iter().enumerate() {
                let sweep = (value / total * std::f64::consts::TAU) as f32;
                if sweep > 0.0 {
                    let mut p = Path::new();
                    let center = Point::new(105.0, 125.0);
                    if sweep >= std::f32::consts::TAU - 0.00001 {
                        p = Path::circle(center, 80.0);
                    } else {
                        p.move_to(center).line_to(Point::new(
                            105.0 + 80.0 * angle.cos(),
                            125.0 + 80.0 * angle.sin(),
                        ));
                        p.arc(center, 80.0, 80.0, angle, sweep).close();
                    }
                    let colors = [
                        t.colors.accent,
                        t.colors.success,
                        t.colors.warning,
                        t.colors.danger,
                        t.code.keyword,
                    ];
                    kids.push(at(
                        path(p)
                            .key(format!("{key}/slice{i}"))
                            .view_box(Rect::new(0.0, 0.0, 210.0, 240.0))
                            .size(210.0, 240.0)
                            .path_fill(colors[i % colors.len()]),
                        0.0,
                        0.0,
                    ));
                }
                angle += sweep;
                let words = format!("{name}: {value} ({:.0}%)", value / total * 100.0);
                w = w.max(230.0 + wide(&words));
                kids.push(label(&words, 220.0, 45.0 + i as f32 * 25.0, t));
            }
            (w, 240.0f32.max(50.0 + entries.len() as f32 * 25.0))
        }
        Extra::Gantt(title, tasks) => {
            kids.push(label(
                if title.is_empty() {
                    cx.w.diagram(Kind::Gantt)
                } else {
                    title
                },
                10.0,
                0.0,
                t,
            ));
            let start = tasks.iter().map(|e| e.start).min().unwrap();
            let end = tasks.iter().map(|e| e.start + e.days).max().unwrap();
            let span = (end - start) as f32;
            let scale = (440.0 / span).min(32.0);
            let names: Vec<String> = tasks
                .iter()
                .map(|task| match task.section.as_str() {
                    "" => task.label.clone(),
                    section => format!("{section} · {}", task.label),
                })
                .collect();
            // The bars begin after the longest name.
            let bars = names
                .iter()
                .map(|n| 10.0 + wide(n) + 20.0)
                .fold(220.0, f32::max);
            let mut y = 35.0;
            for (i, (task, name)) in tasks.iter().zip(&names).enumerate() {
                kids.push(label(name, 10.0, y, t));
                let x = bars + (task.start - start) as f32 * scale;
                kids.push(at(
                    el().size(task.days as f32 * scale, 16.0)
                        .fill(t.colors.accent)
                        .radius(3.0)
                        .key(format!("{key}/bar{i}")),
                    x,
                    y + 2.0,
                ));
                y += 30.0;
            }
            (bars + 460.0, y + 10.0)
        }
        Extra::Timeline(title, events) => {
            kids.push(label(
                if title.is_empty() {
                    cx.w.diagram(Kind::Timeline)
                } else {
                    title
                },
                10.0,
                0.0,
                t,
            ));
            let y = 55.0;
            let words: Vec<_> = events
                .iter()
                .map(|(when, event)| [when, event].map(|s| wrap(s, TYPE, EVENT_LIMIT)))
                .collect();
            let step = words
                .iter()
                .flatten()
                .map(|lines| widest(lines, TYPE, false) + 20.0)
                .fold(190.0, f32::max);
            let most = |k: usize| words.iter().map(|w| w[k].len()).max().unwrap_or(1) as f32;
            // Every event begins under the longest date.
            let under = y + 22.0 + most(0) * TYPE.line;
            if events.len() > 1 {
                kids.push(line(55.0, y, (events.len() - 1) as f32 * step, 2.0, t));
            }
            for (i, [when, event]) in words.iter().enumerate() {
                let x = 55.0 + i as f32 * step;
                kids.push(dot(x, y, t).key(format!("{key}/marker{i}")));
                for (lines, top) in [(when, y + 18.0), (event, under)] {
                    for (j, l) in lines.iter().enumerate() {
                        kids.push(label(l, x - 25.0, top + j as f32 * TYPE.line, t));
                    }
                }
            }
            (
                events.len() as f32 * step + 45.0,
                under + 8.0 + most(1) * TYPE.line,
            )
        }
    };
    let title = match d {
        Extra::Graph(..) => "",
        Extra::Pie(title, _) | Extra::Gantt(title, _) | Extra::Timeline(title, _) => title.as_str(),
    };
    canvas(kids, w.max(20.0 + wide(title)), h, source, key, t)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pie_zero_total_falls_back() {
        assert!(parse("pie", &["A : 0", "B : 0"]).is_none());
    }
    #[test]
    fn gantt_dates_determine_offsets_and_lengths() {
        let Extra::Gantt(_, v) = parse(
            "gantt",
            &[
                "dateFormat YYYY-MM-DD",
                "A: 2026-01-01, 2d",
                "B: 2026-01-05, 5d",
            ],
        )
        .unwrap() else {
            panic!()
        };
        assert_eq!(v[1].start - v[0].start, 4);
        assert_eq!((v[0].days, v[1].days), (2, 5));
    }
    #[test]
    fn unsupported_schedule_falls_back() {
        for s in ["A: after b, 3d", "A: 2026-02-30, 2d", "A: 2026-01-01, 2w"] {
            assert!(parse("gantt", &[s]).is_none());
        }
    }
    #[test]
    fn graph_has_distinct_nodes_and_edges() {
        let Extra::Graph(_, n, e) = parse(
            "stateDiagram-v2",
            &["[*] --> Idle", "Idle --> Busy: go", "Busy --> Idle: stop"],
        )
        .unwrap() else {
            panic!()
        };
        assert_eq!(n.len(), 3);
        assert_eq!(e.len(), 3);
        assert_eq!(e[1].label, "go");
    }

    #[test]
    fn class_diagram_inline_members_respect_30_member_cap() {
        let ok_lines: Vec<String> = (0..30).map(|i| format!("A: m{i}")).collect();
        let ok_refs: Vec<&str> = ok_lines.iter().map(String::as_str).collect();
        let Extra::Graph(_, nodes, _) = parse("classDiagram", &ok_refs).expect("30 inline members")
        else {
            panic!("expected graph");
        };
        assert_eq!(nodes[0].members.len(), 30);

        let over_lines: Vec<String> = (0..31).map(|i| format!("A: m{i}")).collect();
        let over_refs: Vec<&str> = over_lines.iter().map(String::as_str).collect();
        assert!(parse("classDiagram", &over_refs).is_none());

        let spam_lines: Vec<String> = (0..500).map(|_| "A: m".to_string()).collect();
        let spam_refs: Vec<&str> = spam_lines.iter().map(String::as_str).collect();
        assert!(parse("classDiagram", &spam_refs).is_none());

        // Block + inline combined also respects the 30-member cap.
        let mut mixed = vec!["class A {".to_string()];
        for i in 0..20 {
            mixed.push(format!("b{i}"));
        }
        mixed.push("}".to_string());
        for i in 0..11 {
            mixed.push(format!("A: in{i}"));
        }
        let mixed_refs: Vec<&str> = mixed.iter().map(String::as_str).collect();
        assert!(parse("classDiagram", &mixed_refs).is_none());
    }
}
