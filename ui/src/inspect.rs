//! Introspection for inspectors and the harness: node info, tree dump, stats.
//!
//! OWNER: misc agent.

use weft_base::Rect;
use weft_style::Display;

use crate::{NodeId, NodeInfo, Ui, UiStats};

impl Ui {
    /// Detailed information about one node (for inspectors and the devtools).
    pub fn node_info(&self, node: NodeId) -> Option<NodeInfo> {
        let (tag, attrs, text, display_none) = if let Some(el) = self.dom.element(node) {
            let mut text = String::new();
            self.collect_text(node, &mut text, 200);
            let display_none = self
                .style_of(node)
                .is_some_and(|s| s.display == Display::None);
            (el.tag.clone(), el.attrs.clone(), text, display_none)
        } else if let Some(t) = self.dom.text(node) {
            (
                "#text".to_string(),
                Vec::new(),
                t.chars().take(200).collect(),
                false,
            )
        } else {
            return None;
        };
        let rect = self.rect(node);
        let children = self.dom.children(node).to_vec();
        Some(NodeInfo {
            id: node,
            tag,
            attrs,
            text,
            rect,
            children,
            display_none,
        })
    }

    /// The subtree as indented HTML-like text with rects, for logs and the harness.
    /// One line per element `<tag #id .class> [x,y wxh]`, text nodes as quoted text.
    pub fn dump(&self, node: NodeId) -> String {
        let mut out = String::new();
        self.dump_node(node, 0, &mut out);
        out
    }

    fn dump_node(&self, node: NodeId, depth: usize, out: &mut String) {
        let indent = "  ".repeat(depth);
        if let Some(t) = self.dom.text(node) {
            let trimmed = t.trim();
            if trimmed.is_empty() {
                return;
            }
            let collapsed: String = trimmed.split_whitespace().collect::<Vec<_>>().join(" ");
            let text: String = collapsed.chars().take(80).collect();
            out.push_str(&format!("{indent}\"{text}\"\n"));
            return;
        }

        let Some(el) = self.dom.element(node) else {
            return;
        };
        let is_none = self
            .style_of(node)
            .is_some_and(|s| s.display == Display::None);

        let mut header = String::new();
        header.push('<');
        header.push_str(&el.tag);
        if let Some(id) = &el.id {
            header.push_str(" #");
            header.push_str(id);
        }
        for c in &el.classes {
            header.push('.');
            header.push_str(c);
        }
        header.push('>');

        let rect_str = if is_none {
            "(none)".to_string()
        } else {
            format_rect(self.rect(node))
        };

        out.push_str(&format!("{indent}{header} {rect_str}\n"));

        // Generated ::before box.
        if let Some(before) = el.pseudo[0] {
            self.dump_pseudo("::before", before, depth + 1, out);
        }

        for &child in self.dom.children(node) {
            self.dump_node(child, depth + 1, out);
        }

        // Generated ::after box.
        if let Some(after) = el.pseudo[1] {
            self.dump_pseudo("::after", after, depth + 1, out);
        }
    }

    fn dump_pseudo(&self, tag: &str, node: NodeId, depth: usize, out: &mut String) {
        let indent = "  ".repeat(depth);
        let rect_str = format_rect(self.rect(node));
        let mut text = String::new();
        self.collect_text(node, &mut text, 80);
        let text = text.trim();
        if text.is_empty() {
            out.push_str(&format!("{indent}<{tag}> {rect_str}\n"));
        } else {
            out.push_str(&format!("{indent}<{tag}> {rect_str} \"{text}\"\n"));
        }
    }

    pub fn stats(&self) -> UiStats {
        self.stats
    }
}

/// Formats a rectangle as `[x,y wxh]` with coordinates rounded to one decimal place.
fn format_rect(r: Rect) -> String {
    format!(
        "[{},{} {}x{}]",
        fmt_num(r.x),
        fmt_num(r.y),
        fmt_num(r.w),
        fmt_num(r.h)
    )
}

fn fmt_num(v: f32) -> String {
    let rounded = (v * 10.0).round() / 10.0;
    let abs = rounded.abs();
    let norm = if abs < 0.0001 { 0.0 } else { rounded };
    let mut s = format!("{norm:.1}");
    if s.ends_with(".0") {
        s.truncate(s.len() - 2);
    }
    s
}
