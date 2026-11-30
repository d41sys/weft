//! Elements panel: the inspected tree as rows. Only expanded subtrees are
//! walked; rows are rebuilt only when a cheap structural hash changes.

use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};

use weft_ui::{NodeId, Ui};

use crate::util::{push_esc, trunc};
use crate::{Devtools, Tab};

/// Rows the tree shows at most; deeper/later rows are cut with a notice.
const MAX_ROWS: usize = 3000;
const MAX_DEPTH: u16 = 256;

/// How an element row presents its children.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Fold {
    /// No significant children: `<a></a>`.
    Leaf,
    /// A single text child shown inline: `<a>text</a>`.
    Inline,
    Collapsed,
    Expanded,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Kind {
    Elem(Fold),
    /// Closing tag row of an expanded element.
    Close,
    Text,
    Truncated,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Row {
    pub node: NodeId,
    pub depth: u16,
    pub kind: Kind,
}

impl Row {
    pub(crate) fn selectable(&self) -> bool {
        matches!(self.kind, Kind::Elem(_) | Kind::Text)
    }
}

fn is_blank_text(ui: &Ui, node: NodeId) -> bool {
    ui.is_text(node) && ui.text_content(node).trim().is_empty()
}

fn is_void(tag: &str) -> bool {
    matches!(
        tag,
        "input" | "br" | "img" | "hr" | "link" | "meta" | "source" | "col" | "area" | "wbr"
    )
}

fn walk(ui: &Ui, expanded: &HashSet<NodeId>, node: NodeId, depth: u16, out: &mut Vec<Row>) {
    if out.len() >= MAX_ROWS {
        return;
    }
    if ui.is_text(node) {
        out.push(Row {
            node,
            depth,
            kind: Kind::Text,
        });
        return;
    }
    if depth > MAX_DEPTH {
        out.push(Row {
            node,
            depth,
            kind: Kind::Truncated,
        });
        return;
    }
    let sig: Vec<NodeId> = ui
        .children(node)
        .iter()
        .copied()
        .filter(|&c| !is_blank_text(ui, c))
        .collect();
    let fold = if sig.is_empty() {
        Fold::Leaf
    } else if sig.len() == 1 && ui.is_text(sig[0]) {
        Fold::Inline
    } else if expanded.contains(&node) {
        Fold::Expanded
    } else {
        Fold::Collapsed
    };
    out.push(Row {
        node,
        depth,
        kind: Kind::Elem(fold),
    });
    if fold == Fold::Expanded {
        for c in sig {
            walk(ui, expanded, c, depth + 1, out);
        }
        out.push(Row {
            node,
            depth,
            kind: Kind::Close,
        });
    }
}

/// Structural hash of the visible rows plus what their text shows (id, class, style, text).
fn hash_rows(ui: &Ui, rows: &[Row]) -> u64 {
    let mut h = DefaultHasher::new();
    for r in rows {
        r.hash(&mut h);
        match r.kind {
            Kind::Elem(fold) => {
                for name in ["id", "class", "style"] {
                    ui.attr(r.node, name).hash(&mut h);
                }
                if fold == Fold::Inline {
                    ui.text_content(r.node).hash(&mut h);
                }
            }
            Kind::Text => ui.text_content(r.node).hash(&mut h),
            Kind::Close | Kind::Truncated => {}
        }
    }
    h.finish()
}

impl Devtools {
    /// Walks the visible part of the inspected tree and rebuilds the rows if
    /// the node count or structural hash changed.
    pub(crate) fn refresh_tree(&mut self, own: &mut Ui, insp: &Ui) {
        if self.tab != Tab::Elements {
            return;
        }
        let mut rows = Vec::with_capacity(self.rows.len());
        walk(insp, &self.expanded, insp.root(), 0, &mut rows);
        if rows.len() >= MAX_ROWS {
            rows.push(Row {
                node: insp.root(),
                depth: 0,
                kind: Kind::Truncated,
            });
        }
        let nodes = insp.stats().nodes;
        let hash = hash_rows(insp, &rows);
        if self.tree_built && hash == self.tree_hash && nodes == self.tree_nodes {
            return;
        }
        self.tree_built = true;
        self.tree_hash = hash;
        self.tree_nodes = nodes;
        self.build_tree(own, insp, rows);
    }

    fn build_tree(&mut self, own: &mut Ui, insp: &Ui, rows: Vec<Row>) {
        let mut html = String::with_capacity(rows.len() * 160);
        for r in &rows {
            self.row_html(insp, r, &mut html);
        }
        own.set_inner_html(self.tree, &html);
        let kids: Vec<NodeId> = own.children(self.tree).to_vec();
        let mut tree_rows = HashMap::with_capacity(rows.len());
        let mut tree_rev = HashMap::with_capacity(rows.len());
        for (r, &k) in rows.iter().zip(kids.iter()) {
            tree_rows.insert(k, r.node);
            if r.selectable() {
                tree_rev.entry(r.node).or_insert(k);
            }
        }
        self.tree_rows = tree_rows;
        self.tree_rev = tree_rev;
        self.rows = rows;
    }

    fn row_html(&self, insp: &Ui, r: &Row, out: &mut String) {
        let selected = r.selectable() && self.selected == Some(r.node);
        let mut class = String::from("row");
        if selected {
            class.push_str(" sel");
        }
        if r.selectable() && self.pick_hover == Some(r.node) {
            class.push_str(" ph");
        }
        let info = if matches!(r.kind, Kind::Elem(_)) {
            insp.node_info(r.node)
        } else {
            None
        };
        if info.as_ref().is_some_and(|i| i.display_none) {
            class.push_str(" dim");
        }
        out.push_str(&format!(
            "<div class=\"{class}\" data-action=\"sel\" style=\"padding-left:{}px\">",
            6 + r.depth as usize * 12
        ));
        match r.kind {
            Kind::Truncated => {
                out.push_str(
                    "<span class=\"tog\"></span><span class=\"ell\">… tree truncated</span></div>",
                );
                return;
            }
            Kind::Text => {
                let text = insp.text_content(r.node);
                out.push_str("<span class=\"tog\"></span><span class=\"txt\">\"");
                push_esc(out, &trunc(text.trim(), 160));
                out.push_str("\"</span></div>");
                return;
            }
            Kind::Close => {
                out.push_str("<span class=\"tog\"></span><span class=\"lt\">&lt;/</span><span class=\"tag\">");
                push_esc(out, insp.tag(r.node).unwrap_or("?"));
                out.push_str("</span><span class=\"lt\">&gt;</span></div>");
                return;
            }
            Kind::Elem(_) => {}
        }
        let Kind::Elem(fold) = r.kind else { return };
        let tag = insp.tag(r.node).unwrap_or("?").to_string();
        match fold {
            Fold::Collapsed => out.push_str("<span class=\"tog\" data-action=\"toggle\">▸</span>"),
            Fold::Expanded => out.push_str("<span class=\"tog\" data-action=\"toggle\">▾</span>"),
            _ => out.push_str("<span class=\"tog\"></span>"),
        }
        out.push_str("<span class=\"lt\">&lt;</span><span class=\"tag\">");
        push_esc(out, &tag);
        out.push_str("</span>");
        if let Some(info) = &info {
            for (k, v) in info.attrs.iter().take(8) {
                out.push_str(" <span class=\"an\">");
                push_esc(out, k);
                out.push_str("</span><span class=\"lt\">=</span><span class=\"av\">\"");
                push_esc(out, &trunc(v, 48));
                out.push_str("\"</span>");
            }
            if info.attrs.len() > 8 {
                out.push_str(" <span class=\"ell\">…</span>");
            }
        }
        out.push_str("<span class=\"lt\">&gt;</span>");
        let close = format!(
            "<span class=\"lt\">&lt;/</span><span class=\"tag\">{}</span><span class=\"lt\">&gt;</span>",
            tag
        );
        match fold {
            Fold::Leaf if is_void(&tag) => {}
            Fold::Leaf => out.push_str(&close),
            Fold::Inline => {
                let text = insp.text_content(r.node);
                out.push_str("<span class=\"txt\">");
                push_esc(out, &trunc(text.trim(), 120));
                out.push_str("</span>");
                out.push_str(&close);
            }
            Fold::Collapsed => {
                out.push_str("<span class=\"ell\">…</span>");
                out.push_str(&close);
            }
            Fold::Expanded => {}
        }
        out.push_str("</div>");
    }

    /// The inspected node behind a row (or a child of a row) of the tree.
    pub(crate) fn tree_target(&self, own: &Ui, node: NodeId) -> Option<NodeId> {
        let row = own.closest(node, ".row")?;
        self.tree_rows.get(&row).copied()
    }

    /// Expands or collapses `node`; collapsing over the selection moves the selection to `node`.
    pub(crate) fn toggle(&mut self, own: &mut Ui, insp: &Ui, node: NodeId) {
        if self.expanded.remove(&node) {
            if let Some(sel) = self.selected
                && sel != node
                && is_inside(insp, sel, node)
            {
                self.select(own, insp, Some(node), false);
            }
        } else {
            self.expanded.insert(node);
        }
        self.wake = true;
    }

    /// Arrow-key navigation over the visible rows.
    pub(crate) fn tree_key(&mut self, own: &mut Ui, insp: &Ui, key: &weft_ui::Key) {
        use weft_ui::Key;
        let idx = self
            .selected
            .and_then(|s| self.rows.iter().position(|r| r.node == s && r.selectable()));
        let Some(idx) = idx else {
            if matches!(key, Key::ArrowDown | Key::Home)
                && let Some(first) = self.rows.iter().find(|r| r.selectable()).map(|r| r.node)
            {
                self.select(own, insp, Some(first), false);
                self.pending_scroll = true;
            }
            return;
        };
        let row = self.rows[idx];
        let target = match key {
            Key::ArrowDown => self.rows[idx + 1..]
                .iter()
                .find(|r| r.selectable())
                .map(|r| r.node),
            Key::ArrowUp => self.rows[..idx]
                .iter()
                .rev()
                .find(|r| r.selectable())
                .map(|r| r.node),
            Key::Home => self.rows.iter().find(|r| r.selectable()).map(|r| r.node),
            Key::End => self
                .rows
                .iter()
                .rev()
                .find(|r| r.selectable())
                .map(|r| r.node),
            Key::ArrowRight => match row.kind {
                Kind::Elem(Fold::Collapsed) => {
                    self.expanded.insert(row.node);
                    self.wake = true;
                    None
                }
                Kind::Elem(Fold::Expanded) => self
                    .rows
                    .get(idx + 1)
                    .filter(|r| r.selectable())
                    .map(|r| r.node),
                _ => None,
            },
            Key::ArrowLeft => match row.kind {
                Kind::Elem(Fold::Expanded) => {
                    self.expanded.remove(&row.node);
                    self.wake = true;
                    None
                }
                _ => insp.parent(row.node),
            },
            _ => None,
        };
        if let Some(t) = target {
            self.select(own, insp, Some(t), false);
            self.pending_scroll = true;
        }
    }
}

/// Whether `node` is a strict descendant of `ancestor`.
pub(crate) fn is_inside(ui: &Ui, node: NodeId, ancestor: NodeId) -> bool {
    let mut p = ui.parent(node);
    while let Some(a) = p {
        if a == ancestor {
            return true;
        }
        p = ui.parent(a);
    }
    false
}
