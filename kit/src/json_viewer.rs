//! Interactive collapsible [`JsonViewer`] tree: syntax-colored typed JSON values (`Object`,
//! `Array`, `Str`, `Num`, `Bool`, `Null`),
//! single-click expand/collapse, item counts, and one-click JSON path copy.

use std::collections::BTreeSet;
use std::rc::Rc;

use weft::{Act, Align, Builtin, Color, Cx, El, Family, Key, KeyEvent, Role, col, icon, row, text};

use crate::choice::Tone;
use crate::look::{
    Handler, collapse_exit, expand_spring, held, hover, pressable, quick, reveal_slip, slip_spring,
    tone_ink,
};

/// Typed JSON-like value tree rendered by [`JsonViewer`].
#[derive(Clone, Debug, PartialEq)]
pub enum JsonValue {
    /// JSON `null`.
    Null,
    /// JSON boolean.
    Bool(bool),
    /// JSON numeric value.
    Number(f64),
    /// JSON string value.
    Str(String),
    /// Ordered JSON array.
    Array(Vec<JsonValue>),
    /// Ordered key-value JSON object.
    Object(Vec<(String, JsonValue)>),
}

impl JsonValue {
    /// Shorthand for `JsonValue::Str`.
    pub fn str(s: impl Into<String>) -> JsonValue {
        JsonValue::Str(s.into())
    }

    /// Shorthand for `JsonValue::Object`.
    pub fn object(entries: impl IntoIterator<Item = (impl Into<String>, JsonValue)>) -> JsonValue {
        JsonValue::Object(entries.into_iter().map(|(k, v)| (k.into(), v)).collect())
    }

    /// Shorthand for `JsonValue::Array`.
    pub fn array(items: impl IntoIterator<Item = JsonValue>) -> JsonValue {
        JsonValue::Array(items.into_iter().collect())
    }

    /// Returns a compact summary label for collapsed containers (`"{3}"`, `"[4]"`).
    pub fn container_badge(&self) -> Option<String> {
        match self {
            JsonValue::Object(m) => Some(format!("{{{}}}", m.len())),
            JsonValue::Array(a) => Some(format!("[{}]", a.len())),
            _ => None,
        }
    }
}

/// Interactive collapsible JSON tree inspector.
pub struct JsonViewer<S> {
    key: Key,
    root: JsonValue,
    expanded: BTreeSet<String>,
    max_height: f32,
    on_toggle: Option<Handler<S, String>>,
    on_copy_path: Option<Handler<S, String>>,
}

impl<S: 'static> JsonViewer<S> {
    /// Creates a JSON viewer rooted at `root` with `expanded` dot-paths (e.g. `"$"`, `"$.meta"`).
    pub fn new(key: impl Into<Key>, root: JsonValue, expanded: &BTreeSet<String>) -> JsonViewer<S> {
        JsonViewer {
            key: key.into(),
            root,
            expanded: expanded.clone(),
            max_height: 240.0,
            on_toggle: None,
            on_copy_path: None,
        }
    }

    /// Sets the scrollable max height in logical px (default `240.0`).
    pub fn max_height(mut self, px: f32) -> Self {
        self.max_height = px.max(100.0);
        self
    }

    /// Called with the JSON path when a branch node is toggled open or closed.
    pub fn on_toggle(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }

    /// Optional callback invoked after copying a node's JSON path (`$.foo.bar`) to clipboard.
    pub fn on_copy_path(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_copy_path = Some(Rc::new(f));
        self
    }

    /// Builds the JSON viewer element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let root_key: Rc<str> = Rc::from(self.key.as_str());
        let mut visible = Vec::new();
        collect_visible("$", None, &self.root, &self.expanded, &mut visible);
        let visible = Rc::new(visible);
        let mut cursor = 0usize;
        let root_node = render_node(
            cx,
            &root_key,
            "$",
            None,
            &self.root,
            0,
            &self.expanded,
            &self.on_toggle,
            &self.on_copy_path,
            &visible,
            &mut cursor,
        );

        col()
            .key(self.key)
            .role(Role::Tree)
            .label("JSON viewer")
            .w_full()
            .max_h(self.max_height)
            .scroll_y()
            .pad(t.spacing.s2)
            .gap(1.0)
            .fill(c.sunken)
            .border(1.0, c.line)
            .radius(t.radii.medium)
            .child(root_node)
    }
}

#[derive(Clone, Debug)]
struct VisibleNode {
    path: String,
    parent_path: Option<String>,
    is_container: bool,
    is_open: bool,
    first_child_path: Option<String>,
}

fn collect_visible(
    path: &str,
    parent_path: Option<String>,
    val: &JsonValue,
    expanded: &BTreeSet<String>,
    out: &mut Vec<VisibleNode>,
) {
    let is_container = matches!(val, JsonValue::Object(_) | JsonValue::Array(_));
    let is_open = is_container && expanded.contains(path);
    let first_child_path = if is_open {
        match val {
            JsonValue::Object(entries) => entries.first().map(|(k, _)| format!("{path}.{k}")),
            JsonValue::Array(items) => (!items.is_empty()).then(|| format!("{path}[0]")),
            _ => None,
        }
    } else {
        None
    };
    out.push(VisibleNode {
        path: path.to_string(),
        parent_path,
        is_container,
        is_open,
        first_child_path,
    });
    if is_open {
        match val {
            JsonValue::Object(entries) => {
                for (k, v) in entries {
                    let child_path = format!("{path}.{k}");
                    collect_visible(&child_path, Some(path.to_string()), v, expanded, out);
                }
            }
            JsonValue::Array(items) => {
                for (i, v) in items.iter().enumerate() {
                    let child_path = format!("{path}[{i}]");
                    collect_visible(&child_path, Some(path.to_string()), v, expanded, out);
                }
            }
            _ => {}
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_node<S: 'static>(
    cx: &Cx,
    root_key: &Rc<str>,
    path: &str,
    field: Option<&str>,
    val: &JsonValue,
    depth: usize,
    expanded: &BTreeSet<String>,
    on_toggle: &Option<Handler<S, String>>,
    on_copy_path: &Option<Handler<S, String>>,
    visible: &Rc<Vec<VisibleNode>>,
    cursor: &mut usize,
) -> El<S> {
    let idx = *cursor;
    *cursor += 1;
    debug_assert_eq!(visible[idx].path, path);

    let t = cx.theme();
    let c = &t.colors;
    let indent = (depth as f32 * 14.0).min(84.0);
    let is_container = matches!(val, JsonValue::Object(_) | JsonValue::Array(_));
    let is_open = is_container && expanded.contains(path);

    let mut line = row()
        .key(format!("{root_key}:{path}"))
        .role(Role::TreeItem)
        .label(format!("{}: {}", field.unwrap_or("root"), path))
        .tree_level(u8::try_from(depth + 1).unwrap_or(u8::MAX))
        .w_full()
        .min_h(24.0)
        .pad_xy(6.0, 2.0)
        .gap(5.0)
        .align(Align::Center)
        .radius(4.0)
        .fill(Color::TRANSPARENT)
        .hover_fill(hover(t))
        .pressed_fill(held(t))
        .animate(quick(t));
    if is_container {
        line = line.expanded(is_open);
    }

    if indent > 0.0 {
        line = line.child(weft::el().w(indent).h(1.0).shrink(0.0));
    }

    if is_container {
        line = line.child(
            icon(Builtin::ChevronRight)
                .size(11.0)
                .color(c.text_muted)
                .el()
                .key(format!("{root_key}:{path}:chev"))
                .rotate(if is_open { 90.0 } else { 0.0 })
                .animate(slip_spring())
                .shrink(0.0),
        );
    } else {
        line = line.child(weft::el().w(11.0).h(1.0).shrink(0.0));
    }

    if let Some(k) = field {
        line = line
            .child(
                text(format!("\"{k}\""))
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(c.text_strong)
                    .wrap(false),
            )
            .child(
                text(":")
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(c.text_muted),
            );
    }

    match val {
        JsonValue::Null => {
            line = line.child(
                text("null")
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(c.text_muted),
            );
        }
        JsonValue::Bool(b) => {
            line = line.child(
                text(if *b { "true" } else { "false" })
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(tone_ink(t, Tone::Warning)),
            );
        }
        JsonValue::Number(n) => {
            let s = if n.fract().abs() < 1e-9 {
                format!("{n:.0}")
            } else {
                format!("{n}")
            };
            line = line.child(
                text(s)
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(c.accent),
            );
        }
        JsonValue::Str(s) => {
            line = line.child(
                text(format!("\"{s}\""))
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(tone_ink(t, Tone::Success)),
            );
        }
        JsonValue::Object(entries) => {
            line = line.child(
                text(if is_open {
                    format!("{{ {} keys", entries.len())
                } else {
                    format!("{{ … {} keys }}", entries.len())
                })
                .family(Family::Mono)
                .font_size(t.text.xs.size)
                .color(c.text_muted),
            );
        }
        JsonValue::Array(items) => {
            line = line.child(
                text(if is_open {
                    format!("[ {} items", items.len())
                } else {
                    format!("[ … {} items ]", items.len())
                })
                .family(Family::Mono)
                .font_size(t.text.xs.size)
                .color(c.text_muted),
            );
        }
    }

    line = line.child(weft::el().grow(1.0));

    if is_container {
        if let Some(cb) = on_toggle {
            let cb = Rc::clone(cb);
            let p = path.to_string();
            line = line.on_press_with(move |s, a| cb(s, a, p.clone()));
        }
    } else if let Some(cb) = on_copy_path {
        let cb = Rc::clone(cb);
        let p = path.to_string();
        line = line.on_press_with(move |s, a| {
            a.copy(p.clone());
            cb(s, a, p.clone());
        });
    }

    let nav_visible = Rc::clone(visible);
    let nav_root = Rc::clone(root_key);
    let nav_toggle = on_toggle.clone();
    line = line.on_key_with(move |s, a, k: &KeyEvent| {
        if k.mods.ctrl || k.mods.alt || k.mods.cmd {
            return false;
        }
        let last = nav_visible.len().saturating_sub(1);
        let cur = &nav_visible[idx];
        let focus_path = |a: &mut Act, next_path: &str| {
            let target = format!("{nav_root}:{next_path}");
            a.focus(target.clone());
            a.scroll_into_view(target);
        };
        match k.key.as_str() {
            "ArrowDown" => {
                focus_path(a, &nav_visible[(idx + 1).min(last)].path);
                true
            }
            "ArrowUp" => {
                focus_path(a, &nav_visible[idx.saturating_sub(1)].path);
                true
            }
            "Home" => {
                focus_path(a, &nav_visible[0].path);
                true
            }
            "End" => {
                focus_path(a, &nav_visible[last].path);
                true
            }
            "ArrowRight" => {
                if cur.is_container && !cur.is_open {
                    if let Some(cb) = &nav_toggle {
                        cb(s, a, cur.path.clone());
                        true
                    } else {
                        false
                    }
                } else if cur.is_open {
                    if let Some(child) = &cur.first_child_path {
                        focus_path(a, child);
                        true
                    } else {
                        false
                    }
                } else {
                    false
                }
            }
            "ArrowLeft" => {
                if cur.is_container && cur.is_open {
                    if let Some(cb) = &nav_toggle {
                        cb(s, a, cur.path.clone());
                        true
                    } else {
                        false
                    }
                } else if let Some(parent) = &cur.parent_path {
                    focus_path(a, parent);
                    true
                } else {
                    false
                }
            }
            _ => false,
        }
    });

    let header_row = pressable(t, line, false);
    if !is_container {
        return header_row;
    }

    let mut wrap = col()
        .key(format!("{root_key}:{path}:wrap"))
        .w_full()
        .clip()
        .ease_height(expand_spring());
    if is_open {
        let mut kids = col()
            .key(format!("{root_key}:{path}:kids"))
            .w_full()
            .gap(1.0)
            .enter(reveal_slip(-3.0))
            .exit(collapse_exit(t));
        match val {
            JsonValue::Object(entries) => {
                for (k, v) in entries {
                    let child_path = format!("{path}.{k}");
                    kids = kids.child(render_node(
                        cx,
                        root_key,
                        &child_path,
                        Some(k),
                        v,
                        depth + 1,
                        expanded,
                        on_toggle,
                        on_copy_path,
                        visible,
                        cursor,
                    ));
                }
            }
            JsonValue::Array(items) => {
                for (i, v) in items.iter().enumerate() {
                    let child_path = format!("{path}[{i}]");
                    let idx_lbl = i.to_string();
                    kids = kids.child(render_node(
                        cx,
                        root_key,
                        &child_path,
                        Some(&idx_lbl),
                        v,
                        depth + 1,
                        expanded,
                        on_toggle,
                        on_copy_path,
                        visible,
                        cursor,
                    ));
                }
            }
            _ => {}
        }
        wrap = wrap.child(kids);
    }
    col().w_full().gap(1.0).child(header_row).child(wrap)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_value_container_badges_report_sizes() {
        let v = JsonValue::object([
            ("ok", JsonValue::Bool(true)),
            (
                "ids",
                JsonValue::array([JsonValue::Number(1.0), JsonValue::Number(2.0)]),
            ),
        ]);
        assert_eq!(v.container_badge().as_deref(), Some("{2}"));
        if let JsonValue::Object(e) = &v {
            assert_eq!(e[1].1.container_badge().as_deref(), Some("[2]"));
        }
        assert_eq!(JsonValue::Null.container_badge(), None);
    }
}
