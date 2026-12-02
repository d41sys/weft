//! Small, bounded readers and native layouts for the other common diagram families.
//! A line outside the supported grammar rejects the entire diagram.

use crate::view::Ctx;
use weft::{Align, El, Role, Theme, col, el, row, text};

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Entry {
    pub label: String,
    pub detail: String,
    pub value: f32,
}
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Extra {
    State(Vec<Entry>),
    Class(Vec<Entry>),
    Er(Vec<Entry>),
    Pie(String, Vec<Entry>),
    Gantt(String, Vec<Entry>),
    Timeline(String, Vec<Entry>),
}

fn ident(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
}
fn item(label: &str, detail: &str, value: f32) -> Option<Entry> {
    let label = label.trim().trim_matches('"');
    if label.is_empty() || label.len() > 160 || detail.len() > 240 || !value.is_finite() {
        return None;
    }
    Some(Entry {
        label: label.into(),
        detail: detail.trim().into(),
        value,
    })
}
fn nonempty(v: Vec<Entry>) -> Option<Vec<Entry>> {
    (v.len() > 0 && v.len() <= 100).then_some(v)
}

pub(crate) fn parse(head: &str, lines: &[&str]) -> Option<Extra> {
    let mut entries = Vec::new();
    let mut title = String::new();
    let mut section = String::new();
    let mut active_class: Option<String> = None;
    for raw in lines {
        let line = raw.trim().trim_end_matches(';').trim();
        if line.is_empty() || line.starts_with("%%") {
            continue;
        }
        if let Some(t) = line.strip_prefix("title ") {
            if !matches!(head, "pie" | "gantt" | "timeline")
                || !title.is_empty()
                || t.trim().is_empty()
            {
                return None;
            }
            title = t.trim().into();
            continue;
        }
        match head {
            "stateDiagram" | "stateDiagram-v2" => {
                if line == "direction LR" || line == "direction TB" {
                    continue;
                }
                if let Some((a, b)) = line.split_once("-->") {
                    let a = a.trim();
                    let (b, label) = b.split_once(':').unwrap_or((b, ""));
                    let b = b.trim();
                    if !(a == "[*]" || ident(a)) || !(b == "[*]" || ident(b)) {
                        return None;
                    }
                    entries.push(item(
                        if a == "[*]" { b } else { a },
                        &format!("→ {b} {}", label.trim()),
                        1.0,
                    )?);
                } else if let Some((id, label)) = line
                    .strip_prefix("state ")
                    .and_then(|s| s.split_once(" as "))
                {
                    if !ident(id) {
                        return None;
                    }
                    entries.push(item(label, id, 1.0)?);
                } else if let Some((id, label)) = line.split_once(':') {
                    if !ident(id.trim()) {
                        return None;
                    }
                    entries.push(item(id, label, 1.0)?);
                } else {
                    return None;
                }
            }
            "classDiagram" => {
                if line == "}" {
                    if active_class.take().is_none() {
                        return None;
                    }
                    continue;
                }
                if let Some(c) = line
                    .strip_prefix("class ")
                    .and_then(|s| s.strip_suffix('{'))
                {
                    let c = c.trim();
                    if !ident(c) || active_class.is_some() {
                        return None;
                    }
                    active_class = Some(c.into());
                    entries.push(item(c, "", 1.0)?);
                    continue;
                }
                if let Some(c) = &active_class {
                    entries.push(item(c, line, 1.0)?);
                    continue;
                }
                if let Some(c) = line.strip_prefix("class ") {
                    if !ident(c) {
                        return None;
                    }
                    entries.push(item(c, "", 1.0)?);
                    continue;
                }
                if let Some((a, b)) = line.split_once(':') {
                    if !ident(a.trim()) {
                        return None;
                    }
                    entries.push(item(a, b, 1.0)?);
                    continue;
                }
                if line.contains("--") || line.contains("<|") || line.contains("..") {
                    let parts: Vec<_> = line.split_whitespace().collect();
                    if parts.len() < 3 || !ident(parts[0]) || !ident(parts[2]) {
                        return None;
                    }
                    entries.push(item(parts[0], &format!("{} {}", parts[1], parts[2]), 1.0)?);
                } else {
                    return None;
                }
            }
            "erDiagram" => {
                if line == "}" {
                    if active_class.take().is_none() {
                        return None;
                    }
                    continue;
                }
                if let Some(c) = line.strip_suffix('{') {
                    let c = c.trim();
                    if !ident(c) || active_class.is_some() {
                        return None;
                    }
                    active_class = Some(c.into());
                    entries.push(item(c, "", 1.0)?);
                    continue;
                }
                if let Some(c) = &active_class {
                    entries.push(item(c, line, 1.0)?);
                    continue;
                }
                let (relation, label) = line.split_once(':')?;
                let p: Vec<_> = relation.split_whitespace().collect();
                if p.len() != 3 || !ident(p[0]) || !ident(p[2]) || !p[1].contains("--") {
                    return None;
                }
                entries.push(item(
                    p[0],
                    &format!("{} {}: {}", p[1], p[2], label.trim()),
                    1.0,
                )?);
            }
            "pie" => {
                if line.starts_with("showData") {
                    if line != "showData" {
                        return None;
                    }
                    continue;
                }
                let (label, value) = line.rsplit_once(':')?;
                let value: f32 = value.trim().parse().ok()?;
                if value < 0.0 {
                    return None;
                }
                entries.push(item(label, "", value)?);
            }
            "gantt" => {
                if line.starts_with("dateFormat ")
                    || line.starts_with("axisFormat ")
                    || line.starts_with("excludes ")
                    || line.starts_with("todayMarker ")
                {
                    continue;
                }
                if let Some(s) = line.strip_prefix("section ") {
                    section = s.trim().into();
                    if section.is_empty() {
                        return None;
                    }
                    continue;
                }
                let (label, spec) = line.split_once(':')?;
                if spec.trim().is_empty() {
                    return None;
                }
                entries.push(item(label, &format!("{} {}", section, spec.trim()), 1.0)?);
            }
            "timeline" => {
                if let Some(s) = line.strip_prefix("section ") {
                    section = s.trim().into();
                    if section.is_empty() {
                        return None;
                    }
                    continue;
                }
                let (when, event) = line.split_once(':')?;
                if event.trim().is_empty() {
                    return None;
                }
                entries.push(item(when, &format!("{} {}", section, event.trim()), 1.0)?);
            }
            _ => return None,
        }
        if entries.len() > 100 {
            return None;
        }
    }
    if active_class.is_some() {
        return None;
    }
    let entries = nonempty(entries)?;
    Some(match head {
        "stateDiagram" | "stateDiagram-v2" => Extra::State(entries),
        "classDiagram" => Extra::Class(entries),
        "erDiagram" => Extra::Er(entries),
        "pie" if entries.iter().any(|e| e.value > 0.0) => Extra::Pie(title, entries),
        "gantt" => Extra::Gantt(title, entries),
        "timeline" => Extra::Timeline(title, entries),
        _ => return None,
    })
}

pub(crate) fn view<S: 'static>(d: &Extra, source: &str, key: String, cx: &Ctx<S>) -> El<S> {
    let t: &Theme = cx.t;
    let (kind, title, entries) = match d {
        Extra::State(e) => ("State", "", e),
        Extra::Class(e) => ("Class", "", e),
        Extra::Er(e) => ("Relationship", "", e),
        Extra::Pie(s, e) => ("Pie", s.as_str(), e),
        Extra::Gantt(s, e) => ("Gantt", s.as_str(), e),
        Extra::Timeline(s, e) => ("Timeline", s.as_str(), e),
    };
    let mut body = col()
        .key(key.clone())
        .role(Role::Image)
        .label(source.trim())
        .gap(t.spacing.s2)
        .fill(t.colors.sunken)
        .border(1.0, t.colors.line)
        .radius(t.radii.medium)
        .pad(t.spacing.s3);
    body = body.child(
        text(if title.is_empty() {
            kind.to_string()
        } else {
            title.into()
        })
        .key(format!("{key}/title"))
        .weight(t.text.weight.semibold)
        .color(t.colors.text_strong),
    );
    let total: f32 = entries.iter().map(|e| e.value).sum();
    for (i, e) in entries.iter().enumerate() {
        let mut line = row()
            .key(format!("{key}/entry{i}"))
            .gap(t.spacing.s2)
            .align(Align::Center)
            .child(
                text(e.label.clone())
                    .key(format!("{key}/label{i}"))
                    .color(t.colors.text_strong),
            );
        if !e.detail.is_empty() {
            line = line.child(
                text(e.detail.clone())
                    .key(format!("{key}/detail{i}"))
                    .color(t.colors.text_muted),
            );
        }
        if matches!(d, Extra::Pie(..)) {
            let width = if total > 0.0 {
                (e.value / total * 180.0).max(2.0)
            } else {
                2.0
            };
            line = line
                .child(
                    el().key(format!("{key}/slice{i}"))
                        .size(width, 12.0)
                        .fill(t.colors.accent)
                        .radius(4.0),
                )
                .child(
                    text(format!("{}%", (e.value / total * 100.0).round()))
                        .color(t.colors.text_muted),
                );
        } else if matches!(d, Extra::Gantt(..)) {
            line = line.child(
                el().key(format!("{key}/bar{i}"))
                    .size(90.0, 12.0)
                    .fill(t.colors.accent)
                    .radius(4.0),
            );
        }
        body = body.child(line);
    }
    body
}
