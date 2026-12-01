//! A message in a view, with no window: the state keeps a `Markdown`, a button appends the
//! next chunk of a script to it, and the tree says what was drawn.

#![allow(dead_code)]

use serde_json::Value;
use weft::{Cx, El, Runtime, col, el};
use weft_md::Markdown;

pub struct Doc {
    pub md: Markdown<Doc>,
    /// What the `append` button adds, one piece at each press.
    pub chunks: Vec<String>,
    pub next: usize,
    /// The addresses of the links that were followed.
    pub followed: Vec<String>,
    /// What the pointer over links reported: the link and where it is drawn, or `None` for
    /// leaving.
    pub hovers: Vec<Option<(String, weft::Rect)>>,
    /// The task boxes that were pressed.
    pub tasks: Vec<weft_md::TaskToggle>,
    /// Another message in the view, to see that two do not share keys.
    pub other: Option<Markdown<Doc>>,
}

impl Doc {
    pub fn new(md: Markdown<Doc>) -> Doc {
        Doc {
            md,
            chunks: Vec::new(),
            next: 0,
            followed: Vec::new(),
            hovers: Vec::new(),
            tasks: Vec::new(),
            other: None,
        }
    }

    pub fn with_chunks(mut self, chunks: impl IntoIterator<Item = String>) -> Doc {
        self.chunks = chunks.into_iter().collect();
        self
    }
}

pub fn view(s: &Doc, cx: &Cx) -> El<Doc> {
    let mut c =
        col()
            .pad(8.0)
            .gap(8.0)
            .child(
                el().key("append")
                    .absolute()
                    .size(1.0, 1.0)
                    .on_press(|s: &mut Doc| {
                        if let Some(chunk) = s.chunks.get(s.next).cloned() {
                            s.next += 1;
                            s.md.push_str(&chunk);
                        }
                    }),
            );
    c = c.child(s.md.view(cx));
    if let Some(o) = &s.other {
        c = c.child(o.view(cx));
    }
    c
}

/// A markdown document that follows its links into `Doc::followed`.
pub fn markdown() -> Markdown<Doc> {
    Markdown::new().on_link(|s: &mut Doc, _, url| s.followed.push(url.to_string()))
}

pub fn runtime(doc: Doc, width: f32) -> Runtime<Doc> {
    Runtime::new(doc, view, (width, 900.0), 1.0, false)
}

pub fn from_text(text: &str, width: f32) -> Runtime<Doc> {
    let mut md = markdown();
    md.set(text);
    runtime(Doc::new(md), width)
}

/// The element with this key, anywhere in the tree.
pub fn find<'a>(node: &'a Value, key: &str) -> Option<&'a Value> {
    if node["key"] == key {
        return Some(node);
    }
    node["children"]
        .as_array()?
        .iter()
        .find_map(|c| find(c, key))
}

/// Every element, in reading order.
pub fn walk<'a>(node: &'a Value, out: &mut Vec<&'a Value>) {
    out.push(node);
    for c in node["children"].as_array().into_iter().flatten() {
        walk(c, out);
    }
}

pub fn all(tree: &Value) -> Vec<&Value> {
    let mut v = Vec::new();
    walk(tree, &mut v);
    v
}

/// The text of every text element, in reading order.
pub fn texts(tree: &Value) -> Vec<String> {
    all(tree)
        .iter()
        .filter_map(|n| n["text"].as_str().map(str::to_string))
        .collect()
}

pub fn by_role<'a>(tree: &'a Value, role: &str) -> Vec<&'a Value> {
    all(tree)
        .into_iter()
        .filter(|n| n["role"] == role)
        .collect()
}

pub fn bounds(node: &Value) -> (f32, f32, f32, f32) {
    let b = &node["bounds"];
    (
        b["x"].as_f64().unwrap_or(0.0) as f32,
        b["y"].as_f64().unwrap_or(0.0) as f32,
        b["w"].as_f64().unwrap_or(0.0) as f32,
        b["h"].as_f64().unwrap_or(0.0) as f32,
    )
}
