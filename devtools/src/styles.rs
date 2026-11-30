//! Styles panel: matched rules, computed values (filterable) and the box
//! model diagram of the selected node.

use std::collections::HashMap;

use weft_style::{LengthPct, LengthPctAuto, parse_inline};
use weft_ui::{ComputedStyle, NodeId, Rect, Ui};

use crate::util::{describe, num, push_esc};
use crate::{Devtools, Tab};

/// What the panel was last built from; equal keys need no rebuild.
#[derive(Clone, PartialEq)]
pub(crate) struct StyleKey {
    node: NodeId,
    generation: u64,
    attrs: Vec<(String, String)>,
    rect: Rect,
    computed: Option<ComputedStyle>,
    rules: usize,
}

fn push_decl(out: &mut String, prop: &str, value: &str, important: bool, overridden: bool) {
    out.push_str(if overridden {
        "<div class=\"decl ovr\"><span class=\"pn\">"
    } else {
        "<div class=\"decl\"><span class=\"pn\">"
    });
    push_esc(out, prop);
    out.push_str("</span>: <span class=\"pv\">");
    push_esc(out, value);
    out.push_str("</span>");
    if important {
        out.push_str(" <span class=\"imp\">!important</span>");
    }
    out.push_str(";</div>");
}

fn px_auto(v: LengthPctAuto, basis: f32) -> String {
    v.resolve(basis)
        .map(num)
        .unwrap_or_else(|| "auto".to_string())
}

fn px(v: LengthPct, basis: f32) -> String {
    num(v.resolve(basis))
}

fn box_level(class: &str, label: &str, v: [String; 4], inner: &str) -> String {
    format!(
        "<div class=\"bm {class}\"><span class=\"bl\">{label}</span><div class=\"bt\">{}</div><div class=\"bmid\"><div class=\"bv\">{}</div>{inner}<div class=\"bv\">{}</div></div><div class=\"bb\">{}</div></div>",
        v[0], v[3], v[1], v[2]
    )
}

/// Box model from computed margin/border/padding and the laid-out border box.
fn box_html(insp: &Ui, node: NodeId, cs: &ComputedStyle, rect: Rect) -> String {
    let basis = insp
        .parent(node)
        .map(|p| insp.content_rect(p).w)
        .unwrap_or(rect.w);
    let b = cs.border_width;
    let p = cs.padding;
    let m = cs.margin;
    let pad = |l: LengthPct| l.resolve(basis);
    let cw = (rect.w - b.left - b.right - pad(p.left) - pad(p.right)).max(0.0);
    let ch = (rect.h - b.top - b.bottom - pad(p.top) - pad(p.bottom)).max(0.0);
    let content = format!(
        "<div class=\"bm c\"><span class=\"cv\">{} × {}</span></div>",
        num(cw),
        num(ch)
    );
    let padding = box_level(
        "p",
        "padding",
        [
            px(p.top, basis),
            px(p.right, basis),
            px(p.bottom, basis),
            px(p.left, basis),
        ],
        &content,
    );
    let border = box_level(
        "b",
        "border",
        [num(b.top), num(b.right), num(b.bottom), num(b.left)],
        &padding,
    );
    box_level(
        "m",
        "margin",
        [
            px_auto(m.top, basis),
            px_auto(m.right, basis),
            px_auto(m.bottom, basis),
            px_auto(m.left, basis),
        ],
        &border,
    )
}

impl Devtools {
    /// Rebuilds the Styles panel when the selection, its rules, its computed
    /// values or its box changed.
    pub(crate) fn refresh_styles(&mut self, own: &mut Ui, insp: &Ui) {
        if !matches!(self.tab, Tab::Elements | Tab::Styles) {
            return;
        }
        let Some(sel) = self.selected else {
            if self.style_key.take().is_some() || !self.styles_empty {
                self.styles_empty = true;
                own.set_text(self.st_head, "No element selected");
                own.set_inner_html(self.st_rules, "<div class=\"empty\">Select an element in the Elements panel or with Pick.</div>");
                own.clear_children(self.st_box);
                own.clear_children(self.st_computed);
                self.computed_pairs.clear();
            }
            return;
        };
        let Some(info) = insp.node_info(sel) else {
            return;
        };
        let rules = insp.matched_rules(sel);
        let computed = insp.computed(sel).cloned();
        let key = StyleKey {
            node: sel,
            generation: insp.styles().generation(),
            attrs: info.attrs.clone(),
            rect: info.rect,
            computed,
            rules: rules.len(),
        };
        if self.style_key.as_ref() == Some(&key) {
            return;
        }
        self.styles_empty = false;

        let head = format!(
            "<{}>  {} × {}",
            describe(insp, sel),
            num(info.rect.w),
            num(info.rect.h)
        );
        own.set_text(self.st_head, &head);

        let mut html = String::new();
        let mut seen: HashMap<String, bool> = HashMap::new();
        let mut block =
            |out: &mut String, selector: &str, meta: &str, decls: &[(String, String, bool)]| {
                out.push_str("<div class=\"rule\"><div class=\"rh\"><span class=\"rs\">");
                push_esc(out, selector);
                out.push_str("</span><span class=\"rm\">");
                push_esc(out, meta);
                out.push_str("</span></div><div class=\"rb\">");
                for (prop, value, important) in decls {
                    let overridden = seen
                        .get(prop)
                        .is_some_and(|&seen_important| seen_important || !important);
                    push_decl(out, prop, value, *important, overridden);
                    if !overridden {
                        seen.insert(prop.clone(), *important);
                    }
                }
                out.push_str("</div></div>");
            };
        if let Some(style) = info
            .attrs
            .iter()
            .find(|(k, _)| k == "style")
            .map(|(_, v)| v.as_str())
        {
            let decls = parse_inline(style).to_pairs();
            if !decls.is_empty() {
                block(&mut html, "element.style", "inline", &decls);
            }
        }
        for rule in rules.iter().rev() {
            let mut meta = rule.sheet.clone();
            if let Some(layer) = &rule.layer {
                meta.push_str(&format!(" · @layer {layer}"));
            }
            let (a, b, c) = rule.specificity;
            meta.push_str(&format!(" · ({a},{b},{c})"));
            block(&mut html, &rule.selector, &meta, &rule.declarations);
        }
        if html.is_empty() {
            html.push_str("<div class=\"empty\">No rules match.</div>");
        }
        own.set_inner_html(self.st_rules, &html);

        match &key.computed {
            Some(cs) => {
                own.set_inner_html(self.st_box, &box_html(insp, sel, cs, info.rect));
                self.computed_pairs = cs.to_css_pairs();
            }
            None => {
                own.clear_children(self.st_box);
                self.computed_pairs.clear();
            }
        }
        self.render_computed(own);
        self.style_key = Some(key);
    }

    /// Redraws the computed-values list through the current filter text.
    pub(crate) fn render_computed(&mut self, own: &mut Ui) {
        let needle = self.filter.trim().to_lowercase();
        let mut html = String::new();
        for (name, value) in &self.computed_pairs {
            if !needle.is_empty()
                && !name.contains(needle.as_str())
                && !value.to_lowercase().contains(&needle)
            {
                continue;
            }
            html.push_str("<div class=\"cprop\"><span class=\"pn\">");
            push_esc(&mut html, name);
            html.push_str("</span><span class=\"pv\">");
            push_esc(&mut html, value);
            html.push_str("</span></div>");
        }
        if html.is_empty() && !self.computed_pairs.is_empty() {
            html.push_str("<div class=\"empty\">No property matches the filter.</div>");
        }
        own.set_inner_html(self.st_computed, &html);
    }
}
