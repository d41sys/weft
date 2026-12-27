//! Bounded readers and geometry for the smaller Mermaid diagram families.
//! Unsupported statements reject the whole diagram so its exact source remains visible.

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
    Pie(String, Vec<(String, f32)>),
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
                let value: f32 = value.trim().parse().ok()?;
                if !bounded(label) || !value.is_finite() || value < 0.0 {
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
        "pie"
            if !pie.is_empty()
                && pie.iter().map(|(_, v)| *v as f64).sum::<f64>().is_finite()
                && pie.iter().any(|(_, v)| *v > 0.0) =>
        {
            Some(Extra::Pie(title, pie))
        }
        "gantt" if !tasks.is_empty() => Some(Extra::Gantt(title, tasks)),
        "timeline" if !events.is_empty() => Some(Extra::Timeline(title, events)),
        _ => None,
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
            let count = nodes.len();
            let cols = if count <= 3 { count } else { 3 };
            let nw = 180.0;
            let gap = 80.0;
            let step =
                65.0 + nodes.iter().map(|n| n.members.len()).max().unwrap_or(0) as f32 * 20.0;
            let pos = |i: usize| {
                let c = i % cols;
                let r = i / cols;
                (20.0 + c as f32 * (nw + gap), 35.0 + r as f32 * step)
            };
            for (i, n) in nodes.iter().enumerate() {
                let (x, y) = pos(i);
                let nh = 36.0 + n.members.len() as f32 * 20.0;
                kids.push(at(
                    el().size(nw, nh)
                        .key(format!("{key}/node{i}"))
                        .fill(t.colors.raised)
                        .border(1.0, t.colors.line)
                        .radius(6.0),
                    x,
                    y,
                ));
                kids.push(label(&n.label, x + 10.0, y + 8.0, t));
                if !n.members.is_empty() {
                    kids.push(line(x, y + 34.0, nw, 1.0, t));
                }
                for (j, m) in n.members.iter().enumerate() {
                    kids.push(label(m, x + 10.0, y + 38.0 + j as f32 * 20.0, t));
                }
            }
            for (i, e) in edges.iter().enumerate() {
                let a = nodes.iter().position(|n| n.id == e.from).unwrap();
                let b = nodes.iter().position(|n| n.id == e.to).unwrap();
                let (ax, ay) = pos(a);
                let (bx, by) = pos(b);
                let (x1, y1, x2, y2) = if a == b {
                    (ax + nw, ay + 18.0, ax + nw + 30.0, ay + 18.0)
                } else if ay == by && ax < bx {
                    (ax + nw, ay + 18.0, bx, by + 18.0)
                } else if ay == by {
                    (ax, ay + 18.0, bx + nw, by + 18.0)
                } else {
                    (ax + nw / 2.0, ay + 36.0, bx + nw / 2.0, by)
                };
                if (y1 - y2).abs() < 1.0 {
                    kids.push(line(x1.min(x2), y1, (x2 - x1).abs(), 2.0, t));
                } else {
                    let mid = (y1 + y2) / 2.0;
                    kids.push(line(x1.min(x2), mid, (x2 - x1).abs(), 2.0, t));
                    kids.push(line(x1, y1.min(mid), 2.0, (mid - y1).abs(), t));
                    kids.push(line(x2, y2.min(mid), 2.0, (y2 - mid).abs(), t));
                }
                kids.push(dot(x2, y2, t));
                let caption = if e.label.is_empty() {
                    e.relation.clone()
                } else {
                    format!("{} {}", e.relation, e.label)
                };
                kids.push(label(
                    &caption,
                    x1.min(x2) + 4.0,
                    y1.min(y2) - 18.0 - (i % 2) as f32 * 16.0,
                    t,
                ));
            }
            (
                cols as f32 * (nw + gap) + 40.0,
                35.0 + count.div_ceil(cols) as f32 * step + 35.0,
            )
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
            let total: f64 = entries.iter().map(|(_, v)| *v as f64).sum();
            let mut angle = -std::f32::consts::FRAC_PI_2;
            for (i, (name, value)) in entries.iter().enumerate() {
                let sweep = (*value as f64 / total * std::f64::consts::TAU) as f32;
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
                kids.push(label(
                    &format!(
                        "{}: {} ({:.0}%)",
                        name,
                        value,
                        *value as f64 / total * 100.0
                    ),
                    220.0,
                    45.0 + i as f32 * 25.0,
                    t,
                ));
            }
            (500.0, 240.0f32.max(50.0 + entries.len() as f32 * 25.0))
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
            let mut y = 35.0;
            for (i, task) in tasks.iter().enumerate() {
                kids.push(label(
                    &format!(
                        "{}{}",
                        if task.section.is_empty() {
                            String::new()
                        } else {
                            format!("{} · ", task.section)
                        },
                        task.label
                    ),
                    10.0,
                    y,
                    t,
                ));
                let x = 220.0 + (task.start - start) as f32 * scale;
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
            (680.0, y + 10.0)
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
            let step = 190.0;
            if events.len() > 1 {
                kids.push(line(55.0, y, (events.len() - 1) as f32 * step, 2.0, t));
            }
            for (i, (when, event)) in events.iter().enumerate() {
                let x = 55.0 + i as f32 * step;
                kids.push(dot(x, y, t).key(format!("{key}/marker{i}")));
                kids.push(label(when, x - 25.0, y + 18.0, t));
                kids.push(label(event, x - 25.0, y + 42.0, t));
            }
            (events.len() as f32 * step + 45.0, 125.0)
        }
    };
    canvas(kids, w, h, source, key, t)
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
