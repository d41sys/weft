//! The node arena: elements and text nodes, tree surgery with invalidation,
//! attributes, queries and the HTML fragment parser.
//!
//! Generated pseudo-elements (`::before`/`::after`) are real element nodes in
//! the arena whose `parent` is the owner but which are NOT in the owner's
//! `children`; they are reachable through `Element::pseudo`.

use slotmap::SlotMap;
use weft_style::{
    DeclarationBlock, ElementState, PseudoElement, SelectorList, StyleElement, parse_inline,
};

use crate::anim::NodeAnim;
use crate::forms::FormNode;
use crate::layout::NodeLayout;
use crate::scroll::NodeScroll;
use crate::style::NodeStyle;
use crate::{NodeId, Ui};

pub(crate) struct Node {
    pub parent: Option<NodeId>,
    pub children: Vec<NodeId>,
    pub prev: Option<NodeId>,
    pub next: Option<NodeId>,
    pub data: NodeData,
}

pub(crate) enum NodeData {
    Element(Box<Element>),
    Text(String),
}

/// Inline style of one element: the `style` attribute text plus `--vars` set with `set_var`.
#[derive(Default)]
pub(crate) struct Inline {
    pub vars: Vec<(String, String)>,
    pub block: Option<DeclarationBlock>,
}

pub(crate) struct Element {
    /// Lower case.
    pub tag: String,
    /// Lower-case names; includes `id`, `class` and `style` when set.
    pub attrs: Vec<(String, String)>,
    pub id: Option<String>,
    pub classes: Vec<String>,
    pub inline: Inline,
    pub state: ElementState,
    /// Generated `::before` and `::after` boxes (see module doc).
    pub pseudo: [Option<NodeId>; 2],
    /// `Some` when this element is itself a generated pseudo-element box.
    pub generated: Option<PseudoElement>,
    pub style: NodeStyle,
    pub layout: NodeLayout,
    pub scroll: NodeScroll,
    pub form: Option<Box<FormNode>>,
    pub anim: Option<Box<NodeAnim>>,
}

impl Element {
    pub fn new(tag: &str) -> Element {
        Element {
            tag: tag.to_ascii_lowercase(),
            attrs: Vec::new(),
            id: None,
            classes: Vec::new(),
            inline: Inline::default(),
            state: ElementState::default(),
            pseudo: [None, None],
            generated: None,
            style: NodeStyle::default(),
            layout: NodeLayout::default(),
            scroll: NodeScroll::default(),
            form: None,
            anim: None,
        }
    }

    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }
}

pub(crate) struct Dom {
    pub nodes: SlotMap<NodeId, Node>,
    pub root: NodeId,
    pub body: NodeId,
}

impl Dom {
    pub fn new() -> Dom {
        let mut nodes = SlotMap::with_key();
        let mk = |nodes: &mut SlotMap<NodeId, Node>, tag: &str| {
            nodes.insert(Node {
                parent: None,
                children: Vec::new(),
                prev: None,
                next: None,
                data: NodeData::Element(Box::new(Element::new(tag))),
            })
        };
        let root = mk(&mut nodes, "html");
        let body = mk(&mut nodes, "body");
        nodes[root].children.push(body);
        nodes[body].parent = Some(root);
        Dom { nodes, root, body }
    }

    pub fn element(&self, id: NodeId) -> Option<&Element> {
        match &self.nodes.get(id)?.data {
            NodeData::Element(e) => Some(e),
            NodeData::Text(_) => None,
        }
    }

    pub fn element_mut(&mut self, id: NodeId) -> Option<&mut Element> {
        match &mut self.nodes.get_mut(id)?.data {
            NodeData::Element(e) => Some(e),
            NodeData::Text(_) => None,
        }
    }

    pub fn text(&self, id: NodeId) -> Option<&str> {
        match &self.nodes.get(id)?.data {
            NodeData::Text(t) => Some(t),
            NodeData::Element(_) => None,
        }
    }

    pub fn parent(&self, id: NodeId) -> Option<NodeId> {
        self.nodes.get(id)?.parent
    }

    pub fn children(&self, id: NodeId) -> &[NodeId] {
        self.nodes
            .get(id)
            .map(|n| n.children.as_slice())
            .unwrap_or(&[])
    }

    pub fn tag(&self, id: NodeId) -> Option<&str> {
        self.element(id).map(|e| e.tag.as_str())
    }

    pub fn attr(&self, id: NodeId, name: &str) -> Option<&str> {
        self.element(id)?.attr(name)
    }

    pub fn prev_sibling(&self, id: NodeId) -> Option<NodeId> {
        self.nodes.get(id)?.prev
    }

    pub fn next_sibling(&self, id: NodeId) -> Option<NodeId> {
        self.nodes.get(id)?.next
    }

    /// Ancestors from the parent up to the root (pseudo-element boxes report their owner as parent).
    pub fn ancestors(&self, id: NodeId) -> Ancestors<'_> {
        Ancestors {
            dom: self,
            cur: self.parent(id),
        }
    }

    /// `node` is `ancestor` or inside it.
    pub fn is_inside(&self, ancestor: NodeId, node: NodeId) -> bool {
        let mut cur = Some(node);
        while let Some(c) = cur {
            if c == ancestor {
                return true;
            }
            cur = self.parent(c);
        }
        false
    }

    pub fn handle(&self, id: NodeId) -> El<'_> {
        El { dom: self, id }
    }

    /// Elements in tree order (document order, pseudo-element boxes excluded) under `scope`, scope excluded.
    pub fn descendants(&self, scope: NodeId) -> Vec<NodeId> {
        let mut out = Vec::new();
        let mut stack: Vec<NodeId> = self.children(scope).iter().rev().copied().collect();
        while let Some(n) = stack.pop() {
            out.push(n);
            stack.extend(self.children(n).iter().rev().copied());
        }
        out
    }

    /// Re-links `prev`/`next` of the children of `parent` from `from` on.
    fn relink(&mut self, parent: NodeId, from: usize) {
        let kids = std::mem::take(&mut self.nodes[parent].children);
        let start = from.saturating_sub(1);
        for i in start..kids.len() {
            let prev = if i > 0 { Some(kids[i - 1]) } else { None };
            let next = kids.get(i + 1).copied();
            if let Some(n) = self.nodes.get_mut(kids[i]) {
                n.prev = prev;
                n.next = next;
            }
        }
        self.nodes[parent].children = kids;
    }
}

pub(crate) struct Ancestors<'a> {
    dom: &'a Dom,
    cur: Option<NodeId>,
}

impl Iterator for Ancestors<'_> {
    type Item = NodeId;
    fn next(&mut self) -> Option<NodeId> {
        let c = self.cur?;
        self.cur = self.dom.parent(c);
        Some(c)
    }
}

/// A cheap `Copy` handle that lets `weft-style` match selectors against the tree.
#[derive(Clone, Copy)]
pub(crate) struct El<'a> {
    pub dom: &'a Dom,
    pub id: NodeId,
}

impl<'a> El<'a> {
    fn element(&self) -> &'a Element {
        self.dom.element(self.id).expect("El handle on an element")
    }
}

impl StyleElement for El<'_> {
    fn local_name(&self) -> &str {
        &self.element().tag
    }
    fn id(&self) -> Option<&str> {
        self.element().id.as_deref()
    }
    fn has_class(&self, class: &str) -> bool {
        self.element().classes.iter().any(|c| c == class)
    }
    fn attr(&self, name: &str) -> Option<&str> {
        self.element().attr(name)
    }
    fn parent_element(&self) -> Option<Self> {
        let p = self.dom.parent(self.id)?;
        self.dom.element(p)?;
        Some(El {
            dom: self.dom,
            id: p,
        })
    }
    fn prev_sibling_element(&self) -> Option<Self> {
        let mut cur = self.dom.prev_sibling(self.id);
        while let Some(c) = cur {
            if self.dom.element(c).is_some() {
                return Some(El {
                    dom: self.dom,
                    id: c,
                });
            }
            cur = self.dom.prev_sibling(c);
        }
        None
    }
    fn first_child_element(&self) -> Option<Self> {
        self.dom
            .children(self.id)
            .iter()
            .copied()
            .find(|&c| self.dom.element(c).is_some())
            .map(|c| El {
                dom: self.dom,
                id: c,
            })
    }
    fn next_sibling_element(&self) -> Option<Self> {
        let mut cur = self.dom.next_sibling(self.id);
        while let Some(c) = cur {
            if self.dom.element(c).is_some() {
                return Some(El {
                    dom: self.dom,
                    id: c,
                });
            }
            cur = self.dom.next_sibling(c);
        }
        None
    }
    fn has_children(&self) -> bool {
        self.dom
            .children(self.id)
            .iter()
            .any(|&c| match &self.dom.nodes[c].data {
                NodeData::Element(_) => true,
                NodeData::Text(t) => !t.is_empty(),
            })
    }
    /// The element's own bits plus `WINDOW_INACTIVE` when the root element carries it
    /// (the whole window is inactive, so every element matches `:window-inactive`).
    fn state(&self) -> ElementState {
        let mut s = self.element().state;
        if let Some(root) = self.dom.element(self.dom.root)
            && root.state.contains(ElementState::WINDOW_INACTIVE)
        {
            s.set(ElementState::WINDOW_INACTIVE, true);
        }
        s
    }
}

const VOID: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track",
    "wbr",
];

const BLOCKISH: &[&str] = &[
    "div",
    "p",
    "ul",
    "ol",
    "li",
    "section",
    "header",
    "footer",
    "nav",
    "main",
    "article",
    "aside",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "form",
    "table",
    "thead",
    "tbody",
    "tr",
    "td",
    "th",
    "pre",
    "blockquote",
    "hr",
    "dl",
    "dt",
    "dd",
    "fieldset",
    "figure",
    "details",
    "summary",
    "body",
    "html",
    "textarea",
    "select",
    "option",
    "label",
    "button",
];

const RAW_TEXT: &[&str] = &["script", "style", "textarea", "title"];

fn is_blockish(tag: &str) -> bool {
    BLOCKISH.contains(&tag)
}

fn decode_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let Some(end) = rest[..rest.len().min(12)].find(';') else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let name = &rest[1..end];
        let decoded = match name {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some('\u{a0}'),
            "copy" => Some('©'),
            "reg" => Some('®'),
            "hellip" => Some('…'),
            "mdash" => Some('—'),
            "ndash" => Some('–'),
            "middot" => Some('·'),
            "bull" => Some('•'),
            "times" => Some('×'),
            "rarr" => Some('→'),
            "larr" => Some('←'),
            "uarr" => Some('↑'),
            "darr" => Some('↓'),
            "laquo" => Some('«'),
            "raquo" => Some('»'),
            _ => {
                if let Some(num) = name.strip_prefix('#') {
                    let code = if let Some(hex) = num.strip_prefix(['x', 'X']) {
                        u32::from_str_radix(hex, 16).ok()
                    } else {
                        num.parse::<u32>().ok()
                    };
                    code.and_then(char::from_u32)
                } else {
                    None
                }
            }
        };
        match decoded {
            Some(c) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

enum Tok<'a> {
    Text(&'a str),
    Open {
        tag: String,
        attrs: Vec<(String, String)>,
        self_closing: bool,
    },
    Close(String),
}

/// Splits a fragment into tokens. Raw-text elements (`textarea`, `style`...) yield their body as one `Text`.
fn tokenize(html: &str) -> Vec<Tok<'_>> {
    let b = html.as_bytes();
    let mut toks = Vec::new();
    let mut i = 0;
    let mut text_start = 0;
    while i < b.len() {
        if b[i] != b'<' {
            i += 1;
            continue;
        }
        let next = b.get(i + 1).copied().unwrap_or(0);
        let is_tag = next.is_ascii_alphabetic() || next == b'/' || next == b'!' || next == b'?';
        if !is_tag {
            i += 1;
            continue;
        }
        if text_start < i {
            toks.push(Tok::Text(&html[text_start..i]));
        }
        if html[i..].starts_with("<!--") {
            i = html[i + 4..]
                .find("-->")
                .map(|p| i + 4 + p + 3)
                .unwrap_or(b.len());
            text_start = i;
            continue;
        }
        if next == b'!' || next == b'?' {
            i = html[i..].find('>').map(|p| i + p + 1).unwrap_or(b.len());
            text_start = i;
            continue;
        }
        if next == b'/' {
            let end = html[i..].find('>').map(|p| i + p).unwrap_or(b.len());
            let name = html[i + 2..end].trim().to_ascii_lowercase();
            toks.push(Tok::Close(name));
            i = (end + 1).min(b.len());
            text_start = i;
            continue;
        }
        // Start tag.
        let mut j = i + 1;
        while j < b.len() && !b[j].is_ascii_whitespace() && b[j] != b'>' && b[j] != b'/' {
            j += 1;
        }
        let tag = html[i + 1..j].to_ascii_lowercase();
        let mut attrs = Vec::new();
        let mut self_closing = false;
        loop {
            while j < b.len() && b[j].is_ascii_whitespace() {
                j += 1;
            }
            if j >= b.len() {
                break;
            }
            match b[j] {
                b'>' => {
                    j += 1;
                    break;
                }
                b'/' => {
                    if b.get(j + 1) == Some(&b'>') {
                        self_closing = true;
                        j += 2;
                        break;
                    }
                    j += 1;
                }
                _ => {
                    let ns = j;
                    while j < b.len()
                        && !b[j].is_ascii_whitespace()
                        && !matches!(b[j], b'=' | b'>' | b'/')
                    {
                        j += 1;
                    }
                    let name = html[ns..j].to_ascii_lowercase();
                    while j < b.len() && b[j].is_ascii_whitespace() {
                        j += 1;
                    }
                    let mut value = String::new();
                    if b.get(j) == Some(&b'=') {
                        j += 1;
                        while j < b.len() && b[j].is_ascii_whitespace() {
                            j += 1;
                        }
                        match b.get(j) {
                            Some(&q) if q == b'"' || q == b'\'' => {
                                let vs = j + 1;
                                let ve = html[vs..]
                                    .find(q as char)
                                    .map(|p| vs + p)
                                    .unwrap_or(b.len());
                                value = decode_entities(&html[vs..ve]);
                                j = (ve + 1).min(b.len());
                            }
                            _ => {
                                let vs = j;
                                while j < b.len() && !b[j].is_ascii_whitespace() && b[j] != b'>' {
                                    if b[j] == b'/' && b.get(j + 1) == Some(&b'>') {
                                        break;
                                    }
                                    j += 1;
                                }
                                value = decode_entities(&html[vs..j]);
                            }
                        }
                    }
                    if !name.is_empty() {
                        attrs.push((name, value));
                    }
                }
            }
        }
        i = j;
        text_start = i;
        if RAW_TEXT.contains(&tag.as_str()) && !self_closing {
            let close = format!("</{tag}");
            let lower = html[i..].to_ascii_lowercase();
            let end = lower.find(&close).map(|p| i + p).unwrap_or(b.len());
            toks.push(Tok::Open {
                tag: tag.clone(),
                attrs,
                self_closing: false,
            });
            if end > i {
                toks.push(Tok::Text(&html[i..end]));
            }
            toks.push(Tok::Close(tag));
            i = html[end..]
                .find('>')
                .map(|p| end + p + 1)
                .unwrap_or(b.len());
            text_start = i;
            continue;
        }
        toks.push(Tok::Open {
            tag,
            attrs,
            self_closing,
        });
    }
    if text_start < b.len() {
        toks.push(Tok::Text(&html[text_start..]));
    }
    toks
}

impl Ui {
    fn alloc(&mut self, data: NodeData) -> NodeId {
        self.dom.nodes.insert(Node {
            parent: None,
            children: Vec::new(),
            prev: None,
            next: None,
            data,
        })
    }

    /// Detaches `child` from its parent (keeps it alive) and notifies style/layout.
    fn detach(&mut self, child: NodeId) {
        let Some(parent) = self.dom.parent(child) else {
            return;
        };
        let Some(idx) = self.dom.nodes[parent]
            .children
            .iter()
            .position(|&c| c == child)
        else {
            return;
        };
        let (prev, next) = (self.dom.nodes[child].prev, self.dom.nodes[child].next);
        self.dom.nodes[parent].children.remove(idx);
        let n = &mut self.dom.nodes[child];
        n.parent = None;
        n.prev = None;
        n.next = None;
        self.dom.relink(parent, idx);
        self.style_removed(parent, prev, next);
        self.layout_children_changed(parent);
        self.a11y_mark_dirty();
    }

    fn attach(&mut self, parent: NodeId, child: NodeId, index: usize) {
        self.dom.nodes[parent].children.insert(index, child);
        self.dom.nodes[child].parent = Some(parent);
        self.dom.relink(parent, index);
        self.style_inserted(child);
        self.layout_children_changed(parent);
        self.a11y_mark_dirty();
    }

    /// Frees `node` and everything below it (including generated pseudo boxes) and tells every module.
    fn free_subtree(&mut self, node: NodeId) {
        let mut stack = vec![node];
        while let Some(n) = stack.pop() {
            let Some(data) = self.dom.nodes.get(n) else {
                continue;
            };
            stack.extend(data.children.iter().copied());
            if let NodeData::Element(e) = &data.data {
                stack.extend(e.pseudo.iter().flatten().copied());
            }
            self.layout_node_freed(n);
            self.input_node_freed(n);
            self.anim_node_freed(n);
            self.a11y_node_freed(n);
            self.dom.nodes.remove(n);
        }
    }

    // ---- tree ----

    /// The `<html>` element.
    pub fn root(&self) -> NodeId {
        self.dom.root
    }
    /// The `<body>` element.
    pub fn body(&self) -> NodeId {
        self.dom.body
    }
    pub fn create_element(&mut self, tag: &str) -> NodeId {
        self.alloc(NodeData::Element(Box::new(Element::new(tag))))
    }
    pub fn create_text(&mut self, text: &str) -> NodeId {
        self.alloc(NodeData::Text(text.to_string()))
    }
    /// Moves `child` (detaching it from any old parent) to the end of `parent`.
    pub fn append_child(&mut self, parent: NodeId, child: NodeId) {
        self.insert_before(parent, child, None);
    }
    /// Inserts `child` before `before` (None = at the end).
    pub fn insert_before(&mut self, parent: NodeId, child: NodeId, before: Option<NodeId>) {
        if parent == child
            || !self.dom.nodes.contains_key(parent)
            || !self.dom.nodes.contains_key(child)
            || self.dom.element(parent).is_none()
            || child == self.dom.root
            || child == self.dom.body
            || self.dom.is_inside(child, parent)
            || self
                .dom
                .element(child)
                .is_some_and(|e| e.generated.is_some())
        {
            return;
        }
        self.detach(child);
        let index = before
            .and_then(|b| self.dom.nodes[parent].children.iter().position(|&c| c == b))
            .unwrap_or(self.dom.nodes[parent].children.len());
        self.attach(parent, child, index);
    }
    /// Detaches and frees `node` and its subtree.
    pub fn remove(&mut self, node: NodeId) {
        if !self.dom.nodes.contains_key(node) || node == self.dom.root || node == self.dom.body {
            return;
        }
        if self
            .dom
            .element(node)
            .is_some_and(|e| e.generated.is_some())
        {
            return;
        }
        self.detach(node);
        self.free_subtree(node);
    }
    pub fn clear_children(&mut self, node: NodeId) {
        let Some(n) = self.dom.nodes.get_mut(node) else {
            return;
        };
        if n.children.is_empty() {
            return;
        }
        let kids = std::mem::take(&mut n.children);
        for &k in &kids {
            let kn = &mut self.dom.nodes[k];
            kn.parent = None;
            kn.prev = None;
            kn.next = None;
        }
        self.style_removed(node, None, None);
        self.layout_children_changed(node);
        self.a11y_mark_dirty();
        for k in kids {
            self.free_subtree(k);
        }
    }
    /// Parses an HTML fragment (elements, attributes, text, entities `&amp; &lt;
    /// &gt; &quot; &#39; &nbsp;`, void tags, no scripts) and appends it; returns the top-level nodes.
    pub fn append_html(&mut self, parent: NodeId, html: &str) -> Vec<NodeId> {
        if self.dom.element(parent).is_none() {
            return Vec::new();
        }
        let toks = tokenize(html);
        let mut top: Vec<NodeId> = Vec::new();
        // Open elements; `None` is the (virtual) fragment root.
        let mut stack: Vec<NodeId> = Vec::new();
        let mut kids: Vec<Vec<NodeId>> = vec![Vec::new()];
        let tag_of = |ui: &Ui, n: NodeId| ui.dom.tag(n).unwrap_or("").to_string();

        fn close_top(
            ui: &mut Ui,
            stack: &mut Vec<NodeId>,
            kids: &mut Vec<Vec<NodeId>>,
            top: &mut Vec<NodeId>,
        ) {
            let node = stack.pop().expect("open element");
            let mine = kids.pop().expect("child list");
            ui.finish_children(node, mine);
            match stack.last() {
                Some(_) => kids.last_mut().expect("parent list").push(node),
                None => top.push(node),
            }
            let _ = &kids;
        }

        for tok in toks {
            match tok {
                Tok::Text(t) => {
                    let text = decode_entities(t);
                    let raw = stack
                        .last()
                        .is_some_and(|&n| matches!(tag_of(self, n).as_str(), "script" | "style"));
                    let node = self.create_text(if raw { t } else { &text });
                    match stack.last() {
                        Some(_) => kids.last_mut().expect("list").push(node),
                        None => top.push(node),
                    }
                }
                Tok::Open {
                    tag,
                    attrs,
                    self_closing,
                } => {
                    // Implied end tags.
                    if let Some(&cur) = stack.last() {
                        let ct = tag_of(self, cur);
                        let closes = match tag.as_str() {
                            "li" => ct == "li",
                            "option" => ct == "option",
                            "dt" | "dd" => ct == "dt" || ct == "dd",
                            "tr" => ct == "tr",
                            "td" | "th" => ct == "td" || ct == "th",
                            t => ct == "p" && is_blockish(t) && t != "label" && t != "button",
                        };
                        if closes {
                            close_top(self, &mut stack, &mut kids, &mut top);
                        }
                    }
                    let node = self.create_element(&tag);
                    for (n, v) in &attrs {
                        self.set_attr(node, n, v);
                    }
                    if self_closing || VOID.contains(&tag.as_str()) {
                        match stack.last() {
                            Some(_) => kids.last_mut().expect("list").push(node),
                            None => top.push(node),
                        }
                    } else {
                        stack.push(node);
                        kids.push(Vec::new());
                    }
                }
                Tok::Close(name) => {
                    if let Some(pos) = stack.iter().rposition(|&n| tag_of(self, n) == name) {
                        while stack.len() > pos {
                            close_top(self, &mut stack, &mut kids, &mut top);
                        }
                    } else if name == "br" {
                        let br = self.create_element("br");
                        match stack.last() {
                            Some(_) => kids.last_mut().expect("list").push(br),
                            None => top.push(br),
                        }
                    }
                }
            }
        }
        while !stack.is_empty() {
            close_top(self, &mut stack, &mut kids, &mut top);
        }
        let top = self.drop_blank_text(None, top);
        for &n in &top {
            self.append_child(parent, n);
        }
        top
    }

    /// Attaches the parsed children of an element built by `append_html`, dropping blank text between blocks.
    fn finish_children(&mut self, node: NodeId, children: Vec<NodeId>) {
        let children = self.drop_blank_text(Some(node), children);
        for &c in &children {
            self.dom.nodes[c].parent = Some(node);
        }
        self.dom.nodes[node].children = children;
        self.dom.relink(node, 0);
    }

    /// Drops whitespace-only text that is first/last in its parent or sits next to a block-level element.
    fn drop_blank_text(&mut self, parent: Option<NodeId>, list: Vec<NodeId>) -> Vec<NodeId> {
        let keep_all = parent.is_some_and(|p| matches!(self.dom.tag(p), Some("pre" | "textarea")));
        let blank = |ui: &Ui, n: NodeId| {
            ui.dom
                .text(n)
                .is_some_and(|t| t.chars().all(|c| c.is_ascii_whitespace()))
        };
        let block = |ui: &Ui, n: NodeId| ui.dom.tag(n).is_some_and(is_blockish);
        let mut out = Vec::with_capacity(list.len());
        for (i, &n) in list.iter().enumerate() {
            let drop = !keep_all
                && blank(self, n)
                && (i == 0
                    || i + 1 == list.len()
                    || block(self, list[i - 1])
                    || block(self, list[i + 1]));
            if drop {
                self.dom.nodes.remove(n);
            } else {
                out.push(n);
            }
        }
        out
    }

    /// `clear_children` + `append_html`.
    pub fn set_inner_html(&mut self, node: NodeId, html: &str) -> Vec<NodeId> {
        self.clear_children(node);
        self.append_html(node, html)
    }
    /// Creates `tag.class1.class2#id` and appends it to `parent`.
    pub fn el(&mut self, parent: NodeId, spec: &str) -> NodeId {
        let mut tag = String::new();
        let mut classes: Vec<String> = Vec::new();
        let mut id: Option<String> = None;
        let mut cur = String::new();
        let mut mode = 't';
        let flush = |mode: char,
                     cur: &mut String,
                     tag: &mut String,
                     classes: &mut Vec<String>,
                     id: &mut Option<String>| {
            if !cur.is_empty() {
                match mode {
                    't' => *tag = std::mem::take(cur),
                    '.' => classes.push(std::mem::take(cur)),
                    _ => *id = Some(std::mem::take(cur)),
                }
            }
        };
        for ch in spec.chars() {
            match ch {
                '.' | '#' => {
                    flush(mode, &mut cur, &mut tag, &mut classes, &mut id);
                    mode = ch;
                }
                c => cur.push(c),
            }
        }
        flush(mode, &mut cur, &mut tag, &mut classes, &mut id);
        if tag.is_empty() {
            tag = "div".into();
        }
        let node = self.create_element(&tag);
        if !classes.is_empty() {
            self.set_attr(node, "class", &classes.join(" "));
        }
        if let Some(id) = id {
            self.set_attr(node, "id", &id);
        }
        self.append_child(parent, node);
        node
    }
    pub fn parent(&self, node: NodeId) -> Option<NodeId> {
        let p = self.dom.parent(node)?;
        // A generated box is not a child of its owner.
        if self
            .dom
            .element(node)
            .is_some_and(|e| e.generated.is_some())
        {
            None
        } else {
            Some(p)
        }
    }
    pub fn children(&self, node: NodeId) -> &[NodeId] {
        self.dom.children(node)
    }
    pub fn is_text(&self, node: NodeId) -> bool {
        self.dom.text(node).is_some()
    }
    pub fn contains(&self, node: NodeId) -> bool {
        self.dom.nodes.contains_key(node)
    }
    pub fn tag(&self, node: NodeId) -> Option<&str> {
        self.dom.tag(node)
    }

    // ---- attributes and content ----

    pub fn set_attr(&mut self, node: NodeId, name: &str, value: &str) {
        let name = name.to_ascii_lowercase();
        if name == "style" {
            self.set_style(node, value);
            return;
        }
        let Some(e) = self.dom.element_mut(node) else {
            return;
        };
        match e.attrs.iter_mut().find(|(n, _)| *n == name) {
            Some((_, v)) => {
                if v == value {
                    return;
                }
                *v = value.to_string();
            }
            None => e.attrs.push((name.clone(), value.to_string())),
        }
        self.attr_side_effects(node, &name, Some(value));
    }
    pub fn remove_attr(&mut self, node: NodeId, name: &str) {
        let name = name.to_ascii_lowercase();
        if name == "style" {
            self.set_style(node, "");
            return;
        }
        let Some(e) = self.dom.element_mut(node) else {
            return;
        };
        let before = e.attrs.len();
        e.attrs.retain(|(n, _)| *n != name);
        if e.attrs.len() != before {
            self.attr_side_effects(node, &name, None);
        }
    }

    fn attr_side_effects(&mut self, node: NodeId, name: &str, value: Option<&str>) {
        let Some(e) = self.dom.element_mut(node) else {
            return;
        };
        match name {
            "id" => e.id = value.filter(|v| !v.is_empty()).map(str::to_string),
            "class" => {
                e.classes = value
                    .map(|v| v.split_whitespace().map(str::to_string).collect())
                    .unwrap_or_default()
            }
            _ => {}
        }
        if name == "disabled" {
            self.set_state(node, ElementState::DISABLED, value.is_some());
        }
        self.style_attr_changed(node);
        self.layout_attr_changed(node, name);
        self.form_attr_changed(node, name);
        self.a11y_mark_dirty();
    }

    pub fn attr(&self, node: NodeId, name: &str) -> Option<&str> {
        self.dom.attr(node, name)
    }
    pub fn set_class(&mut self, node: NodeId, class: &str, on: bool) {
        let Some(e) = self.dom.element(node) else {
            return;
        };
        let has = e.classes.iter().any(|c| c == class);
        if has == on {
            return;
        }
        let mut classes = e.classes.clone();
        if on {
            classes.push(class.to_string());
        } else {
            classes.retain(|c| c != class);
        }
        let joined = classes.join(" ");
        self.set_attr(node, "class", &joined);
    }
    pub fn has_class(&self, node: NodeId, class: &str) -> bool {
        self.dom
            .element(node)
            .is_some_and(|e| e.classes.iter().any(|c| c == class))
    }
    /// Inline `style=""` text (replaces the old inline style).
    pub fn set_style(&mut self, node: NodeId, css: &str) {
        let Some(e) = self.dom.element_mut(node) else {
            return;
        };
        match e.attrs.iter_mut().find(|(n, _)| n == "style") {
            Some((_, v)) => {
                if v == css {
                    return;
                }
                *v = css.to_string();
            }
            None => {
                if css.is_empty() {
                    return;
                }
                e.attrs.push(("style".into(), css.to_string()));
            }
        }
        if css.is_empty() {
            e.attrs.retain(|(n, _)| n != "style");
        }
        self.rebuild_inline(node);
    }
    /// Sets one custom property inline (`--name`), keeping the others; cheap for per-frame values.
    pub fn set_var(&mut self, node: NodeId, name: &str, value: &str) {
        let name = if name.starts_with("--") {
            name.to_string()
        } else {
            format!("--{name}")
        };
        let Some(e) = self.dom.element_mut(node) else {
            return;
        };
        match e.inline.vars.iter_mut().find(|(n, _)| *n == name) {
            Some((_, v)) => {
                if v == value {
                    return;
                }
                *v = value.to_string();
            }
            None => e.inline.vars.push((name, value.to_string())),
        }
        self.rebuild_inline(node);
    }

    /// Re-parses the `style` attribute plus `--vars` into `Inline::block` and restyles the element.
    fn rebuild_inline(&mut self, node: NodeId) {
        let Some(e) = self.dom.element_mut(node) else {
            return;
        };
        let mut css = e.attr("style").unwrap_or("").trim_end().to_string();
        if !css.is_empty() && !css.ends_with(';') {
            css.push(';');
        }
        for (n, v) in &e.inline.vars {
            css.push_str(n);
            css.push(':');
            css.push_str(v);
            css.push(';');
        }
        e.inline.block = if css.is_empty() {
            None
        } else {
            let b = parse_inline(&css);
            if b.is_empty() { None } else { Some(b) }
        };
        self.style_inline_changed(node);
        self.a11y_mark_dirty();
    }

    /// Text node: replaces its text. Element: replaces its children with one text node.
    pub fn set_text(&mut self, node: NodeId, text: &str) {
        match self.dom.nodes.get_mut(node).map(|n| &mut n.data) {
            Some(NodeData::Text(t)) => {
                if t != text {
                    *t = text.to_string();
                    self.layout_text_changed(node);
                    self.a11y_mark_dirty();
                }
            }
            Some(NodeData::Element(_)) => {
                if let [only] = self.dom.children(node)
                    && self.dom.text(*only).is_some()
                {
                    let only = *only;
                    self.set_text(only, text);
                    return;
                }
                self.clear_children(node);
                if !text.is_empty() {
                    let t = self.create_text(text);
                    self.append_child(node, t);
                }
            }
            None => {}
        }
    }
    /// Concatenated text of the subtree.
    pub fn text_content(&self, node: NodeId) -> String {
        let mut out = String::new();
        self.collect_text(node, &mut out, usize::MAX);
        out
    }

    /// Appends the subtree text to `out` until it holds `limit` bytes (cut on a char boundary).
    pub(crate) fn collect_text(&self, node: NodeId, out: &mut String, limit: usize) {
        let mut stack = vec![node];
        while let Some(n) = stack.pop() {
            if out.len() >= limit {
                return;
            }
            match self.dom.nodes.get(n).map(|x| &x.data) {
                Some(NodeData::Text(t)) => out.push_str(t),
                Some(NodeData::Element(_)) => {
                    stack.extend(self.dom.children(n).iter().rev().copied())
                }
                None => {}
            }
        }
    }

    // ---- queries ----

    fn parse_selector(selector: &str) -> Option<SelectorList> {
        SelectorList::parse(selector).ok()
    }

    pub fn query(&self, selector: &str) -> Option<NodeId> {
        let list = Self::parse_selector(selector)?;
        let root = self.dom.root;
        if list.matches(&self.dom.handle(root)) {
            return Some(root);
        }
        self.dom
            .descendants(root)
            .into_iter()
            .find(|&n| self.dom.element(n).is_some() && list.matches(&self.dom.handle(n)))
    }
    pub fn query_all(&self, selector: &str) -> Vec<NodeId> {
        let Some(list) = Self::parse_selector(selector) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        if list.matches(&self.dom.handle(self.dom.root)) {
            out.push(self.dom.root);
        }
        out.extend(
            self.dom
                .descendants(self.dom.root)
                .into_iter()
                .filter(|&n| self.dom.element(n).is_some() && list.matches(&self.dom.handle(n))),
        );
        out
    }
    /// Descendants of `scope` (not `scope` itself) matching `selector`.
    pub fn query_in(&self, scope: NodeId, selector: &str) -> Vec<NodeId> {
        let Some(list) = Self::parse_selector(selector) else {
            return Vec::new();
        };
        self.dom
            .descendants(scope)
            .into_iter()
            .filter(|&n| self.dom.element(n).is_some() && list.matches(&self.dom.handle(n)))
            .collect()
    }
    pub fn matches(&self, node: NodeId, selector: &str) -> bool {
        self.dom.element(node).is_some()
            && Self::parse_selector(selector).is_some_and(|l| l.matches(&self.dom.handle(node)))
    }
    /// Nearest ancestor-or-self matching `selector`.
    pub fn closest(&self, node: NodeId, selector: &str) -> Option<NodeId> {
        let list = Self::parse_selector(selector)?;
        let mut cur = Some(node);
        while let Some(c) = cur {
            if self.dom.element(c).is_some() && list.matches(&self.dom.handle(c)) {
                return Some(c);
            }
            cur = self.dom.parent(c);
        }
        None
    }
}
