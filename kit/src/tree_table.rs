//! Expandable nested-rows [`TreeTable`] (`TableRowNesting`) with single-click expand/collapse,
//! rotating chevrons, aligned columns, and semantic status badges.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Color, Cx, El, Family, Key, Role, col, el, icon, row, text};

use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::look::{Handler, disclosure_body, disclosure_chevron, held, hover, pressable, quick};
use crate::table::{TableLook, TableStyle};
use crate::tag::Tag;

/// One hierarchical row in a [`TreeTable`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeTableRow {
    /// Stable row identifier.
    pub id: String,
    /// Primary label shown in the first hierarchical column.
    pub label: String,
    /// Optional leading vector icon.
    pub icon: Option<Builtin>,
    /// Additional column values matching the table's trailing column headers.
    pub cells: Vec<String>,
    /// Optional status pill rendered in the last cell or beside the label.
    pub badge: Option<(String, Tone)>,
    /// Nested child rows revealed when this row's `id` is expanded.
    pub children: Vec<TreeTableRow>,
}

impl TreeTableRow {
    /// Creates a leaf row.
    pub fn new(
        id: impl Into<String>,
        label: impl Into<String>,
        cells: impl IntoIterator<Item = impl Into<String>>,
    ) -> TreeTableRow {
        TreeTableRow {
            id: id.into(),
            label: label.into(),
            icon: None,
            cells: cells.into_iter().map(Into::into).collect(),
            badge: None,
            children: Vec::new(),
        }
    }

    /// Sets a leading vector icon.
    pub fn icon(mut self, glyph: Builtin) -> Self {
        self.icon = Some(glyph);
        self
    }

    /// Sets a trailing status badge pill.
    pub fn badge(mut self, label: impl Into<String>, tone: Tone) -> Self {
        self.badge = Some((label.into(), tone));
        self
    }

    /// Attaches nested child rows.
    pub fn children(mut self, children: impl IntoIterator<Item = TreeTableRow>) -> Self {
        self.children = children.into_iter().collect();
        self
    }
}

/// A bordered data table with expandable nested rows (single-click toggles branch expansion).
pub struct TreeTable<S> {
    key: Key,
    headers: Vec<String>,
    rows: Vec<TreeTableRow>,
    expanded: Vec<String>,
    on_toggle: Option<Handler<S, String>>,
    style: TableStyle,
}

impl<S: 'static> TreeTable<S> {
    /// Creates a nested tree table with column `headers`, root `rows`, and currently `expanded`
    /// row ids.
    pub fn new(
        key: impl Into<Key>,
        headers: impl IntoIterator<Item = impl Into<String>>,
        rows: impl IntoIterator<Item = TreeTableRow>,
        expanded: impl IntoIterator<Item = impl Into<String>>,
    ) -> TreeTable<S> {
        TreeTable {
            key: key.into(),
            headers: headers.into_iter().map(Into::into).collect(),
            rows: rows.into_iter().collect(),
            expanded: expanded.into_iter().map(Into::into).collect(),
            on_toggle: None,
            style: TableStyle::default(),
        }
    }

    /// How it is drawn, as a [`Table`](crate::Table) is. Its rows open into one another, so
    /// [`TableStyle::Grid`] draws no lines between columns and [`TableStyle::Cards`] is
    /// [`TableStyle::Plain`].
    pub fn style(mut self, style: TableStyle) -> Self {
        self.style = if style == TableStyle::Cards {
            TableStyle::Plain
        } else {
            style
        };
        self
    }

    /// Called with a branch row's `id` when clicked to expand or collapse.
    pub fn on_toggle(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(f));
        self
    }

    /// Builds the nested tree table element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let look = self.style.look(t);

        let mut head = row()
            .w_full()
            .h(32.0)
            .align(Align::Center)
            .pad_xy(12.0, 0.0)
            .gap(12.0)
            .fill(look.head);
        for (i, h) in self.headers.iter().enumerate() {
            let mut cell = text(h.clone())
                .font_size(t.text.xs.size)
                .weight(t.text.weight.medium)
                .color(look.head_ink);
            cell = if i == 0 {
                cell.grow(1.0)
            } else {
                cell.w(60.0).shrink(0.0)
            };
            head = head.child(cell);
        }

        let mut body = col().w_full().hover_group();
        let mut at = 0;
        for (idx, r) in self.rows.iter().enumerate() {
            body = body.child(self.build_row(cx, &look, r, 0, idx > 0, &mut at));
        }

        let grid = col()
            .key(self.key)
            .role(Role::Grid)
            .w_full()
            .child(head)
            .child(el().w_full().h(1.0).shrink(0.0).fill(look.head_line))
            .child(body);
        if look.framed {
            card_frame(t, CardStyle::Panel, grid.clip())
        } else {
            grid
        }
    }

    /// Row `r` and what is open under it; `at` counts the rows shown, for the stripes.
    fn build_row(
        &self,
        cx: &Cx,
        look: &TableLook,
        r: &TreeTableRow,
        depth: usize,
        top_divider: bool,
        at: &mut usize,
    ) -> El<S> {
        let stripe = look.stripe.filter(|_| *at % 2 == 1);
        *at += 1;
        let t = cx.theme();
        let c = &t.colors;
        let is_branch = !r.children.is_empty();
        let is_open = is_branch && self.expanded.iter().any(|id| id == &r.id);

        let mut first = row()
            .grow(1.0)
            .min_w(0.0)
            .align(Align::Center)
            .gap(6.0)
            .pad_edges(weft::Edges {
                top: 0.0,
                right: 0.0,
                bottom: 0.0,
                left: (depth as f32) * 18.0,
            });

        if is_branch {
            first = first.child(disclosure_chevron(is_open, 12.0, c.text_muted));
        } else {
            first = first.child(el().w(12.0).shrink(0.0));
        }
        if let Some(g) = r.icon {
            first = first.child(icon(g).size(14.0).color(c.text_muted).el().shrink(0.0));
        }
        first = first.child(
            text(r.label.clone())
                .font_size(t.text.sm.size)
                .weight(if is_branch {
                    t.text.weight.medium
                } else {
                    t.text.weight.regular
                })
                .color(c.text_strong),
        );
        if let Some((b_txt, tone)) = &r.badge {
            first = first.child(Tag::new(b_txt.clone()).tone(*tone).build(cx));
        }

        let mut tr = row()
            .key(format!("{}:r:{}", self.key, r.id))
            .role(Role::ListItem)
            .label(r.label.clone())
            .w_full()
            .h(34.0)
            .align(Align::Center)
            .pad_xy(12.0, 0.0)
            .gap(12.0)
            .fill(stripe.unwrap_or(Color::TRANSPARENT))
            .hover_fill(hover(t))
            .animate(quick(t))
            .child(first);

        for cell in &r.cells {
            tr = tr.child(
                text(cell.clone())
                    .w(60.0)
                    .shrink(0.0)
                    .font_size(t.text.xs.size)
                    .family(Family::Mono)
                    .color(c.text_muted),
            );
        }

        if is_branch && let Some(ref on_toggle) = self.on_toggle {
            let f = Rc::clone(on_toggle);
            let id = r.id.clone();
            tr = pressable(
                t,
                tr.expanded(is_open)
                    .pressed_fill(held(t))
                    .on_press_with(move |s, a| f(s, a, id.clone())),
                false,
            );
        }

        let mut node_col = col().w_full();
        if top_divider && let Some(line) = look.row_line {
            node_col = node_col.child(el().w_full().h(1.0).shrink(0.0).fill(line));
        }
        node_col = node_col.child(tr);

        if is_branch {
            let children_col = is_open.then(|| {
                let mut kids = col().w_full();
                for child in &r.children {
                    kids = kids.child(self.build_row(cx, look, child, depth + 1, true, at));
                }
                kids
            });
            node_col = node_col.child(disclosure_body(
                format!("{}:branch:{}", self.key, r.id),
                t,
                children_col,
            ));
        }
        node_col
    }
}

#[cfg(test)]
fn flatten_rows<'a>(
    rows: &'a [TreeTableRow],
    expanded: &[String],
    depth: usize,
    out: &mut Vec<(usize, &'a TreeTableRow)>,
) {
    for r in rows {
        out.push((depth, r));
        if !r.children.is_empty() && expanded.iter().any(|id| id == &r.id) {
            flatten_rows(&r.children, expanded, depth + 1, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{TreeTableRow, flatten_rows};

    #[test]
    fn flatten_rows_only_descends_into_expanded_branches() {
        let rows = vec![TreeTableRow::new("g1", "Core", ["14"]).children([
            TreeTableRow::new("c1", "paint.rs", ["420"]),
            TreeTableRow::new("c2", "layout.rs", ["310"]),
        ])];
        let mut collapsed = Vec::new();
        flatten_rows(&rows, &[], 0, &mut collapsed);
        assert_eq!(collapsed.len(), 1);

        let mut opened = Vec::new();
        flatten_rows(&rows, &["g1".into()], 0, &mut opened);
        assert_eq!(opened.len(), 3);
        assert_eq!(opened[1].0, 1);
    }
}
