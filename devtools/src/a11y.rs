//! Accessibility panel: a simple role/name derivation per node (tag, `role`,
//! `aria-label`, text), the same mapping the document's a11y tree uses.

use std::collections::HashMap;

use weft_ui::{NodeId, NodeInfo, Ui};

use crate::util::{describe, push_esc, squash, trunc};
use crate::{Devtools, Tab};

const MAX_ROWS: usize = 600;

/// One entry of the accessibility outline.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct A11yRow {
    pub node: NodeId,
    pub depth: u16,
    pub role: String,
    pub name: String,
    pub props: String,
}

/// Roles whose accessible name comes from their text content; their text children add nothing.
fn named_from_content(role: &str) -> bool {
    matches!(
        role,
        "button"
            | "link"
            | "heading"
            | "tab"
            | "menuitem"
            | "option"
            | "cell"
            | "columnheader"
            | "rowheader"
            | "label"
            | "listitem"
    )
}

fn attr<'a>(info: &'a NodeInfo, name: &str) -> Option<&'a str> {
    info.attrs
        .iter()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.as_str())
}

fn role_of(info: &NodeInfo) -> String {
    if let Some(role) = attr(info, "role").and_then(|r| r.split_whitespace().next()) {
        return role.to_string();
    }
    let has = |n: &str| attr(info, n).is_some();
    let role = match info.tag.as_str() {
        "html" => "document",
        "a" if has("href") => "link",
        "button" => "button",
        "input" => match attr(info, "type").unwrap_or("text") {
            "checkbox" => "checkbox",
            "radio" => "radio",
            "range" => "slider",
            "number" => "spinbutton",
            "search" => "searchbox",
            "button" | "submit" | "reset" | "image" => "button",
            "hidden" => "none",
            _ => "textbox",
        },
        "textarea" => "textbox",
        "select" if has("multiple") => "listbox",
        "select" => "combobox",
        "option" => "option",
        "img" if attr(info, "alt") == Some("") => "presentation",
        "img" => "img",
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => "heading",
        "ul" | "ol" => "list",
        "li" => "listitem",
        "nav" => "navigation",
        "main" => "main",
        "header" => "banner",
        "footer" => "contentinfo",
        "aside" => "complementary",
        "section" if has("aria-label") || has("aria-labelledby") => "region",
        "form" => "form",
        "table" => "table",
        "tr" => "row",
        "td" => "cell",
        "th" => "columnheader",
        "p" => "paragraph",
        "label" => "label",
        "progress" => "progressbar",
        "dialog" => "dialog",
        "hr" => "separator",
        _ => "generic",
    };
    role.to_string()
}

fn name_of(ui: &Ui, info: &NodeInfo, role: &str) -> String {
    if let Some(label) = attr(info, "aria-label")
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return trunc(label, 80);
    }
    if let Some(ids) = attr(info, "aria-labelledby") {
        let mut parts = Vec::new();
        for id in ids.split_whitespace().filter(|id| {
            id.chars()
                .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
        }) {
            if let Some(n) = ui.query(&format!("#{id}")) {
                parts.push(squash(&ui.text_content(n)));
            }
        }
        let joined = parts.join(" ");
        if !joined.is_empty() {
            return trunc(&joined, 80);
        }
    }
    let own = match info.tag.as_str() {
        "img" => attr(info, "alt").unwrap_or("").to_string(),
        "input" if role == "button" => attr(info, "value").unwrap_or("").to_string(),
        "input" | "textarea" => attr(info, "placeholder").unwrap_or("").to_string(),
        _ if named_from_content(role) => squash(&info.text),
        _ => String::new(),
    };
    let own = own.trim();
    if !own.is_empty() {
        return trunc(own, 80);
    }
    trunc(attr(info, "title").unwrap_or("").trim(), 80)
}

fn props_of(info: &NodeInfo) -> String {
    let mut out: Vec<String> = Vec::new();
    if let Some(level) = info
        .tag
        .strip_prefix('h')
        .filter(|l| l.len() == 1 && l.as_bytes()[0].is_ascii_digit())
    {
        out.push(format!("level={level}"));
    }
    for (k, v) in &info.attrs {
        match k.as_str() {
            "disabled" | "checked" | "required" | "readonly" | "multiple" | "selected" => {
                out.push(k.clone())
            }
            "aria-label" | "aria-labelledby" | "aria-hidden" => {}
            k if k.starts_with("aria-") => out.push(format!("{}={}", &k[5..], v)),
            _ => {}
        }
    }
    out.join(" ")
}

/// Outline of the subtree at `node`. Unnamed generic wrappers collapse into their children.
pub(crate) fn outline(ui: &Ui, node: NodeId) -> Vec<A11yRow> {
    let mut out = Vec::new();
    match ui.node_info(node) {
        Some(info) if info.display_none || attr(&info, "aria-hidden") == Some("true") => {
            out.push(A11yRow {
                node,
                depth: 0,
                role: "none".into(),
                name: "(hidden from the accessibility tree)".into(),
                props: String::new(),
            })
        }
        Some(_) => walk(ui, node, 0, false, &mut out),
        None => {}
    }
    out
}

fn walk(ui: &Ui, node: NodeId, depth: u16, in_named: bool, out: &mut Vec<A11yRow>) {
    if out.len() >= MAX_ROWS || depth > 200 {
        return;
    }
    let Some(info) = ui.node_info(node) else {
        return;
    };
    if info.tag == "#text" {
        let text = squash(&info.text);
        if !in_named && !text.is_empty() {
            out.push(A11yRow {
                node,
                depth,
                role: "text".into(),
                name: trunc(&text, 80),
                props: String::new(),
            });
        }
        return;
    }
    if info.display_none || attr(&info, "aria-hidden") == Some("true") {
        return;
    }
    let role = role_of(&info);
    let name = name_of(ui, &info, &role);
    let shown = role != "generic" && role != "none" && role != "presentation" || !name.is_empty();
    let child_depth = if shown {
        out.push(A11yRow {
            node,
            depth,
            role: role.clone(),
            name,
            props: props_of(&info),
        });
        depth + 1
    } else {
        depth
    };
    let child_named =
        in_named || named_from_content(&role) || matches!(role.as_str(), "textbox" | "img");
    for &child in &info.children {
        walk(ui, child, child_depth, child_named, out);
    }
}

impl Devtools {
    /// Rebuilds the accessibility outline of the selected subtree when it changed.
    pub(crate) fn refresh_a11y(&mut self, own: &mut Ui, insp: &Ui) {
        if self.tab != Tab::Accessibility {
            return;
        }
        let rows = match self.selected {
            Some(sel) => outline(insp, sel),
            None => Vec::new(),
        };
        if rows == self.a11y_cache && self.a11y_built {
            return;
        }
        self.a11y_built = true;
        let mut html = String::new();
        if rows.is_empty() {
            html.push_str(
                "<div class=\"empty\">Select an element to see its accessibility outline.</div>",
            );
        }
        for r in &rows {
            html.push_str(&format!(
                "<div class=\"row\" data-action=\"goto\" style=\"padding-left:{}px\"><span class=\"role\">",
                8 + r.depth as usize * 12
            ));
            push_esc(&mut html, &r.role);
            html.push_str("</span>");
            if !r.name.is_empty() {
                html.push_str("<span class=\"nm\">\"");
                push_esc(&mut html, &r.name);
                html.push_str("\"</span>");
            }
            if !r.props.is_empty() {
                html.push_str("<span class=\"props\">");
                push_esc(&mut html, &r.props);
                html.push_str("</span>");
            }
            html.push_str("</div>");
        }
        own.set_inner_html(self.a11y_list, &html);
        let kids: Vec<NodeId> = own.children(self.a11y_list).to_vec();
        let mut map = HashMap::new();
        if !rows.is_empty() {
            for (r, k) in rows.iter().zip(kids) {
                map.insert(k, r.node);
            }
        }
        self.a11y_rows = map;
        let title = match self.selected {
            Some(sel) => format!("Accessibility  ·  subtree of {}", describe(insp, sel)),
            None => "Accessibility".to_string(),
        };
        own.set_text(self.a11y_title, &title);
        self.a11y_cache = rows;
    }
}
