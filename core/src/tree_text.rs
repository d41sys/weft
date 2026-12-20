//! The text a snapshot's tree is stored in: one line per element, so a golden is small and a
//! change to it reads as a change to the elements it names.
//!
//! ```text
//! generic @0,0,1100,760
//!  listitem #nav-layout @33,95,166,32 lb="Layout" tab
//!   text @33,102.5,43.35,17 t="Layout"
//! ```
//!
//! A line is indented by one space per level of depth, then the element's role, then what it
//! has, in this order: `#key` (quoted as a JSON string when it has anything but letters, digits
//! and `_-.:/`), `@x,y,w,h` (the bounds, in window space), `~x,y,w,h` for each fragment of a
//! link, then the other fields: `name=value` with the value as JSON (strings quoted), or just
//! the name for a field that is `true`. Names are the short ones of [`FIELDS`]; a field that is
//! not there is written under its own name. `sc=x,y,max_x,max_y` (and `end` when the scroll is
//! at its end) is the scroll, `ls=count,first,last` (and `pin=n`) the window of a long list.
//!
//! What is the same on almost every element is not written: a field that is `false` where `true`
//! is the thing to say (`multiline`, `read_only`, `at_end`), and the caret and the selection of a
//! field when they are at its start. Numbers are rounded to [`PLACES`] decimals, which is a
//! hundredth of a pixel, and those that come out whole have no point. [`normalize`] does all of
//! this to a tree (the form two trees are compared in); [`encode`] and [`decode`] are exact
//! inverses of one another on a normalized tree.

use serde_json::{Map, Value};

/// Hundredths of a pixel: the number of places a stored number keeps is `log10` of this.
const PLACES: f64 = 100.0;

/// The fields the tree has, by name and in the order they are written, with their short names.
const FIELDS: &[(&str, &str)] = &[
    ("label", "lb"),
    ("decorative", "deco"),
    ("text", "t"),
    ("url", "url"),
    ("checked", "ck"),
    ("value", "v"),
    ("masked", "mask"),
    ("length", "len"),
    ("placeholder", "ph"),
    ("selection", "sel"),
    ("caret", "caret"),
    ("multiline", "multi"),
    ("read_only", "ro"),
    ("preedit", "pre"),
    ("index", "i"),
    ("leaving", "leave"),
    ("focused", "foc"),
    ("hovered", "hov"),
    ("disabled", "dis"),
    ("focusable", "tab"),
    ("overlay", "ovl"),
    ("side", "side"),
    ("tooltip", "tip"),
    ("held", "held"),
    ("drop_over", "drop"),
    ("drop_rejected", "nodrop"),
];

/// Fields written by a line of their own kind rather than as `name=value`.
const SPECIAL: &[&str] = &[
    "role",
    "key",
    "bounds",
    "fragments",
    "scroll",
    "list",
    "children",
];

fn short(long: &str) -> &str {
    FIELDS
        .iter()
        .find(|(l, _)| *l == long)
        .map_or(long, |(_, s)| s)
}

fn long(short: &str) -> &str {
    FIELDS
        .iter()
        .find(|(_, s)| *s == short)
        .map_or(short, |(l, _)| l)
}

// ---- Normal form ----

/// The tree as it is stored: numbers rounded to hundredths (whole ones as integers), and the
/// fields that say nothing left out. Trees are compared in this form.
pub fn normalize(tree: &Value) -> Value {
    match tree {
        Value::Number(n) if n.is_f64() => {
            let f = n.as_f64().unwrap_or(0.0);
            let r = (f * PLACES).round() / PLACES;
            if r.fract() == 0.0 && r.abs() < 9e15 {
                Value::from(r as i64)
            } else {
                Value::from(r)
            }
        }
        Value::Array(items) => Value::Array(items.iter().map(normalize).collect()),
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .filter(|(k, v)| !is_default(k, v))
                .map(|(k, v)| (k.clone(), normalize(v)))
                .collect(),
        ),
        other => other.clone(),
    }
}

fn is_default(name: &str, value: &Value) -> bool {
    match name {
        "multiline" | "read_only" | "at_end" => *value == Value::Bool(false),
        "caret" => value.as_u64() == Some(0),
        "selection" => value
            .as_array()
            .is_some_and(|a| a.len() == 2 && a.iter().all(|n| n.as_u64() == Some(0))),
        _ => false,
    }
}

// ---- Writing ----

/// The text of a normalized tree.
pub fn encode(tree: &Value) -> String {
    let mut out = String::new();
    match tree {
        Value::Object(node) => write_node(node, 0, &mut out),
        other => {
            out.push_str(&other.to_string());
            out.push('\n');
        }
    }
    out
}

fn write_node(node: &Map<String, Value>, depth: usize, out: &mut String) {
    write_line(node, depth, out);
    if let Some(kids) = node.get("children").and_then(Value::as_array) {
        for kid in kids {
            if let Value::Object(k) = kid {
                write_node(k, depth + 1, out);
            }
        }
    }
}

/// The line of one node, without its children. Out of `write_node`, which recurses: a debug
/// build keeps a slot in the frame for every value made here.
#[inline(never)]
fn write_line(node: &Map<String, Value>, depth: usize, out: &mut String) {
    out.extend(std::iter::repeat_n(' ', depth));
    out.push_str(
        node.get("role")
            .and_then(Value::as_str)
            .unwrap_or("generic"),
    );
    if let Some(key) = node.get("key").and_then(Value::as_str) {
        out.push_str(" #");
        let plain = !key.is_empty()
            && key
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "_-.:/".contains(c));
        if plain {
            out.push_str(key);
        } else {
            out.push_str(&Value::from(key).to_string());
        }
    }
    let mut rest = Vec::new();
    if let Some(b) = node.get("bounds") {
        match numbers(b, &["x", "y", "w", "h"], &[]) {
            Some(n) => {
                out.push_str(" @");
                out.push_str(&n);
            }
            None => rest.push("bounds"),
        }
    }
    if let Some(frags) = node.get("fragments").and_then(Value::as_array) {
        let all = frags
            .iter()
            .map(|f| numbers(f, &["x", "y", "w", "h"], &[]))
            .collect::<Option<Vec<_>>>();
        match all {
            Some(all) => {
                for f in all {
                    out.push_str(" ~");
                    out.push_str(&f);
                }
            }
            None => rest.push("fragments"),
        }
    }
    for (name, _) in FIELDS {
        if let Some(v) = node.get(*name) {
            field(short(name), v, out);
        }
    }
    if let Some(s) = node.get("scroll") {
        match numbers(s, &["x", "y", "max_x", "max_y"], &["at_end"]) {
            Some(n) => {
                out.push_str(" sc=");
                out.push_str(&n);
                if s.get("at_end") == Some(&Value::Bool(true)) {
                    out.push_str(" end");
                }
            }
            None => rest.push("scroll"),
        }
    }
    if let Some(l) = node.get("list") {
        match numbers(l, &["count", "first", "last"], &["pinned", "header"]) {
            Some(n) => {
                out.push_str(" ls=");
                out.push_str(&n);
                if let Some(p) = l.get("pinned") {
                    out.push_str(" pin=");
                    out.push_str(&p.to_string());
                }
                if let Some(h) = l.get("header") {
                    out.push_str(" hdr=");
                    out.push_str(&h.to_string());
                }
            }
            None => rest.push("list"),
        }
    }
    // What this does not know by name keeps its own, so nothing a tree has is lost.
    for (name, v) in node {
        let known = FIELDS.iter().any(|(l, _)| l == name);
        let special = SPECIAL.contains(&name.as_str());
        if (!known && !special) || rest.contains(&name.as_str()) {
            field(name, v, out);
        }
    }
    out.push('\n');
}

fn field(name: &str, value: &Value, out: &mut String) {
    out.push(' ');
    out.push_str(name);
    if *value != Value::Bool(true) {
        out.push('=');
        out.push_str(&value.to_string());
    }
}

/// The numbers of `obj` for `names`, joined by commas, when it has exactly those (and perhaps
/// the `extra` ones, which are not written here) and they are numbers; `None` otherwise.
fn numbers(obj: &Value, names: &[&str], extra: &[&str]) -> Option<String> {
    let obj = obj.as_object()?;
    if obj
        .keys()
        .any(|k| !names.contains(&k.as_str()) && !extra.contains(&k.as_str()))
    {
        return None;
    }
    let mut parts = Vec::with_capacity(names.len());
    for n in names {
        let v = obj.get(*n)?;
        if !v.is_number() {
            return None;
        }
        parts.push(v.to_string());
    }
    for e in extra {
        match obj.get(*e) {
            None => {}
            Some(Value::Bool(true)) => {}
            Some(v) if v.is_number() => {}
            Some(_) => return None,
        }
    }
    Some(parts.join(","))
}

// ---- Reading ----

/// The tree a text describes. The inverse of [`encode`].
pub fn decode(text: &str) -> Result<Value, String> {
    if text.trim() == "null" {
        return Ok(Value::Null);
    }
    let mut open: Vec<Map<String, Value>> = Vec::new();
    let mut root = None;
    for (n, line) in text.split('\n').enumerate() {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if line.trim().is_empty() {
            continue;
        }
        let at = |e: String| format!("line {}: {e}", n + 1);
        let body = line.trim_start_matches(' ');
        let depth = line.len() - body.len();
        while open.len() > depth {
            close(&mut open, &mut root);
        }
        if depth > open.len() {
            return Err(at(format!(
                "indented to depth {depth} under a parent at depth {}",
                open.len().saturating_sub(1)
            )));
        }
        if depth == 0 && root.is_some() {
            return Err(at("a second root".into()));
        }
        open.push(read_node(body).map_err(at)?);
    }
    while !open.is_empty() {
        close(&mut open, &mut root);
    }
    root.map(Value::Object)
        .ok_or_else(|| "the tree has no elements".into())
}

/// The innermost open node is finished: it goes into its parent's children, or is the root.
fn close(open: &mut Vec<Map<String, Value>>, root: &mut Option<Map<String, Value>>) {
    let Some(done) = open.pop() else { return };
    match open.last_mut() {
        Some(parent) => {
            let kids = parent
                .entry("children")
                .or_insert_with(|| Value::Array(Vec::new()));
            if let Value::Array(kids) = kids {
                kids.push(Value::Object(done));
            }
        }
        None => *root = Some(done),
    }
}

/// A number, as the tree would hold it.
fn number(text: &str) -> Result<Value, String> {
    serde_json::from_str::<Value>(text)
        .ok()
        .filter(Value::is_number)
        .ok_or_else(|| format!("`{text}` is not a number"))
}

/// `names` and the numbers in `text`, which are separated by commas, as an object.
fn object(text: &str, names: &[&str]) -> Result<Value, String> {
    let parts: Vec<&str> = text.split(',').collect();
    if parts.len() != names.len() {
        return Err(format!(
            "`{text}` has {} numbers, expected {}",
            parts.len(),
            names.len()
        ));
    }
    let mut map = Map::new();
    for (n, p) in names.iter().zip(parts) {
        map.insert((*n).to_string(), number(p)?);
    }
    Ok(Value::Object(map))
}

fn read_node(body: &str) -> Result<Map<String, Value>, String> {
    let (role, mut rest) = body.split_once(' ').unwrap_or((body, ""));
    let mut node = Map::new();
    node.insert("role".into(), Value::from(role));
    let mut fragments = Vec::new();
    let mut at_end = false;
    loop {
        rest = rest.trim_start_matches(' ');
        if rest.is_empty() {
            break;
        }
        let after = match rest.as_bytes()[0] {
            b'#' => {
                let (key, after) = if rest[1..].starts_with('"') {
                    json_value(&rest[1..])?
                } else {
                    let end = rest.find(' ').unwrap_or(rest.len());
                    (Value::from(&rest[1..end]), &rest[end..])
                };
                node.insert("key".into(), key);
                after
            }
            b'@' | b'~' => {
                let end = rest.find(' ').unwrap_or(rest.len());
                let rect = object(&rest[1..end], &["x", "y", "w", "h"])?;
                if rest.starts_with('@') {
                    node.insert("bounds".into(), rect);
                } else {
                    fragments.push(rect);
                }
                &rest[end..]
            }
            _ => {
                let end = rest.find([' ', '=']).unwrap_or(rest.len());
                let name = &rest[..end];
                if name.is_empty() {
                    return Err(format!("unexpected `{}`", &rest[..1]));
                }
                let (value, after) = if rest[end..].starts_with('=') {
                    let after_eq = &rest[end + 1..];
                    match name {
                        "sc" | "ls" => {
                            let stop = after_eq.find(' ').unwrap_or(after_eq.len());
                            let names: &[&str] = if name == "sc" {
                                &["x", "y", "max_x", "max_y"]
                            } else {
                                &["count", "first", "last"]
                            };
                            (object(&after_eq[..stop], names)?, &after_eq[stop..])
                        }
                        _ => json_value(after_eq)?,
                    }
                } else {
                    (Value::Bool(true), &rest[end..])
                };
                match name {
                    "end" => at_end = true,
                    "sc" => {
                        node.insert("scroll".into(), value);
                    }
                    "ls" => {
                        node.insert("list".into(), value);
                    }
                    "pin" => {
                        let list = node
                            .entry("list")
                            .or_insert_with(|| Value::Object(Map::new()));
                        if let Value::Object(l) = list {
                            l.insert("pinned".into(), value);
                        }
                    }
                    "hdr" => {
                        let list = node
                            .entry("list")
                            .or_insert_with(|| Value::Object(Map::new()));
                        if let Value::Object(l) = list {
                            l.insert("header".into(), value);
                        }
                    }
                    _ => {
                        node.insert(long(name).to_string(), value);
                    }
                }
                after
            }
        };
        if !after.is_empty() && !after.starts_with(' ') {
            return Err(format!("unexpected `{after}`"));
        }
        rest = after;
    }
    if at_end {
        match node.get_mut("scroll") {
            Some(Value::Object(s)) => {
                s.insert("at_end".into(), Value::Bool(true));
            }
            _ => return Err("`end` without `sc=`".into()),
        }
    }
    if !fragments.is_empty() {
        node.insert("fragments".into(), Value::Array(fragments));
    }
    Ok(node)
}

/// The JSON value at the start of `text`, and what follows it.
fn json_value(text: &str) -> Result<(Value, &str), String> {
    let mut stream = serde_json::Deserializer::from_str(text).into_iter::<Value>();
    match stream.next() {
        Some(Ok(v)) => Ok((v, &text[stream.byte_offset()..])),
        Some(Err(e)) => Err(format!("bad value in `{text}`: {e}")),
        None => Err("a value is missing".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Short names that mean something besides a field of [`FIELDS`].
    const RESERVED: &[&str] = &["sc", "end", "ls", "pin", "hdr"];

    fn sample() -> Value {
        json!({
            "role": "generic",
            "bounds": {"x": 0.0, "y": 0.0, "w": 1100.0, "h": 760.0},
            "selection": {"anchor": {"key": "a b", "at": 1}, "focus": {"key": "c", "at": 2}},
            "children": [
                {
                    "role": "listitem", "key": "nav-layout", "label": "Layout \"one\"\n",
                    "focusable": true, "checked": false, "decorative": true,
                    "bounds": {"x": 33.0, "y": 102.5, "w": 43.353515625, "h": 17.0},
                    "children": [
                        {"role": "text", "text": "Layout", "key": "needs quotes", "tooltip": "t",
                         "bounds": {"x": -0.004, "y": 1.006, "w": 2.0, "h": 3.0}},
                        {"role": "text", "key": "", "bounds": {"x": 1.0, "y": 2.0, "w": 3.0, "h": 4.0}}
                    ]
                },
                {
                    "role": "textbox", "value": "héllo", "placeholder": "type", "masked": true,
                    "length": 5, "selection": [1, 3], "caret": 3, "multiline": true,
                    "read_only": false, "preedit": "ab",
                    "scroll": {"x": 0.0, "y": 12.5, "max_x": 0.0, "max_y": 320.0, "at_end": true},
                    "bounds": {"x": 1.0, "y": 2.0, "w": 3.0, "h": 4.0}
                },
                {
                    "role": "list", "overlay": true, "side": "bottom", "index": 4,
                    "list": {"count": 100, "first": 3, "last": 9, "pinned": 5},
                    "fragments": [{"x": 1.0, "y": 2.0, "w": 3.0, "h": 4.0},
                                  {"x": 5.5, "y": 6.0, "w": 7.0, "h": 8.0}],
                    "bounds": {"x": 1.0, "y": 2.0, "w": 3.0, "h": 4.0},
                    "mystery": {"a": [1, 2.5]}, "placeholder": true
                }
            ]
        })
    }

    #[test]
    fn a_tree_survives_the_text() {
        let tree = normalize(&sample());
        let text = encode(&tree);
        assert_eq!(decode(&text).unwrap(), tree, "{text}");
    }

    #[test]
    fn a_node_is_a_line() {
        let text = encode(&normalize(&sample()));
        assert_eq!(text.lines().count(), 6, "{text}");
        let mut lines = text.lines();
        assert_eq!(
            lines.next().unwrap(),
            "generic @0,0,1100,760 sel={\"anchor\":{\"at\":1,\"key\":\"a b\"},\"focus\":{\"at\":2,\"key\":\"c\"}}"
        );
        assert_eq!(
            lines.next().unwrap(),
            " listitem #nav-layout @33,102.5,43.35,17 lb=\"Layout \\\"one\\\"\\n\" deco ck=false tab"
        );
        assert_eq!(
            lines.next().unwrap(),
            "  text #\"needs quotes\" @0,1.01,2,3 t=\"Layout\" tip=\"t\""
        );
        assert_eq!(lines.next().unwrap(), "  text #\"\" @1,2,3,4");
        assert_eq!(
            lines.next().unwrap(),
            " textbox @1,2,3,4 v=\"héllo\" mask len=5 ph=\"type\" sel=[1,3] caret=3 multi pre=\"ab\" sc=0,12.5,0,320 end"
        );
    }

    #[test]
    fn what_says_nothing_is_not_written() {
        let tree = normalize(&json!({
            "role": "textbox", "multiline": false, "read_only": false, "caret": 0,
            "selection": [0, 0], "scroll": {"x": 0.0, "y": 0.0, "max_x": 0.0, "max_y": 0.0, "at_end": false},
            "bounds": {"x": 0.0, "y": 0.0, "w": 10.0, "h": 10.0}
        }));
        assert_eq!(encode(&tree), "textbox @0,0,10,10 sc=0,0,0,0\n");
    }

    #[test]
    fn numbers_are_rounded_to_hundredths() {
        assert_eq!(normalize(&json!(43.353_515_625)), json!(43.35));
        assert_eq!(normalize(&json!(2.0)), json!(2));
        assert_eq!(normalize(&json!(-0.001)), json!(0));
        assert_eq!(normalize(&json!(7)), json!(7));
        let n = normalize(&json!(0.125));
        assert_eq!(normalize(&n), n);
    }

    #[test]
    fn an_empty_tree_is_null() {
        assert_eq!(encode(&Value::Null), "null\n");
        assert_eq!(decode("null\n").unwrap(), Value::Null);
    }

    #[test]
    fn a_text_that_is_not_a_tree_says_where() {
        assert!(decode("").is_err());
        for (text, line) in [
            ("text\n  text\n", 2),
            ("text\ntext\n", 2),
            ("text @1,2,3\n", 1),
            ("text\n text t=\"a\" extra=\n", 2),
            ("text end\n", 1),
            ("text t=\"a\"x\n", 1),
        ] {
            let e = decode(text).unwrap_err();
            assert!(e.starts_with(&format!("line {line}: ")), "{text:?}: {e}");
        }
    }

    #[test]
    fn short_names_are_not_taken() {
        for (l, s) in FIELDS {
            assert!(
                !RESERVED.contains(s) && !SPECIAL.contains(s),
                "{s} is a field and more"
            );
            assert!(
                FIELDS.iter().all(|(l2, _)| l2 != s) || l == s,
                "{s} is a field's name and another's short name"
            );
        }
    }
}
