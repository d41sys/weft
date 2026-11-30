//! Style resolution: dirty tracking, restyle (cascade through `weft-style`),
//! element state bits, generated pseudo-element boxes, `::placeholder` /
//! `::selection` styles, font-face loading and rule inspection.
//!
//! Invalidation sets `SD_*` bits on `NodeStyle::dirty`; every node with a bit set
//! has all its ancestors marked at least `SD_DESC`, so `restyle` walks only the
//! dirty paths. Which selectors can react to what (sibling combinators, `:has()`,
//! state + combinator, structural pseudo-classes) is learned by scanning the
//! sheet text once per `StyleEngine::generation`.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use weft_style::{ComputedStyle, ElementState, FontSource, MatchedRule, PseudoElement};

use crate::dom::{Element, Node, NodeData};
use crate::{NodeId, Ui};

/// `NodeStyle::dirty` bits.
pub(crate) const SD_SELF: u8 = 1;
/// The node and every descendant need a new cascade.
pub(crate) const SD_SUBTREE: u8 = 2;
/// Some descendant is dirty (traversal hint).
pub(crate) const SD_DESC: u8 = 4;
/// The node is dirty only because an inherited value of an animating parent changed.
const SD_INHERIT: u8 = 8;
/// Only the generated boxes / `::placeholder` / `::selection` of the node need an update.
const SD_PSEUDO: u8 = 16;

/// The UA sheet is not part of `StyleEngine::sheets`; it is scanned from source like the others.
const UA_CSS: &str = include_str!("../../style/src/ua.css");

/// Per-element style data (field of `Element::style`).
#[derive(Default)]
pub(crate) struct NodeStyle {
    pub dirty: u8,
    /// Result of the cascade (the transition/animation target).
    pub computed: Option<Arc<ComputedStyle>>,
    /// Style after transitions and keyframes; `None` when nothing animates the node.
    /// Written ONLY by `anim.rs`. Children inherit from `used` when present.
    pub used: Option<Arc<ComputedStyle>>,
    /// `::placeholder` / `::selection` styles (None = no rule).
    pub placeholder: Option<Arc<ComputedStyle>>,
    pub selection: Option<Arc<ComputedStyle>>,
}

/// One element whose cascade result changed in the last `restyle`.
pub(crate) struct StyleChange {
    pub node: NodeId,
    /// The previous computed style (`None` for a node styled for the first time).
    pub old: Option<Arc<ComputedStyle>>,
    /// Caused only by a change of an inherited value of an animating ancestor
    /// (transitions must not start for it).
    pub inherit_only: bool,
}

/// What the sheets can react to, found by scanning their text.
#[derive(Clone, Copy, Default)]
struct SheetScan {
    /// Some selector uses `+` or `~`.
    sibling: bool,
    /// A sibling combinator is followed by a descendant/child combinator.
    sibling_deep: bool,
    /// `:nth-*` or `*-of-type`: a tree change shifts every sibling.
    structural: bool,
    /// `:has()` appears.
    has: bool,
    /// The `inherit` keyword appears (a child may copy any property of its parent).
    inherit: bool,
    /// `::before` / `::after` rules exist.
    pseudo_boxes: bool,
    /// State bits that appear in a selector followed by a combinator.
    state_desc: u16,
}

/// Global style state (field `Ui::style_st`).
#[derive(Default)]
pub(crate) struct StyleState {
    /// Filled by `restyle`, drained by `anim::animate`.
    pub changes: Vec<StyleChange>,
    /// `StyleEngine::generation` the cached `scan` belongs to.
    pub(crate) sheet_gen: u64,
    scan_valid: bool,
    scan: SheetScan,
    /// Font files already registered by `load_font_faces`.
    loaded_fonts: HashSet<PathBuf>,
}

/// Selector-relevant facts of one scanned text.
#[derive(Clone, Copy, Default)]
struct Combs {
    /// A descendant or child combinator.
    nested: bool,
    /// A sibling combinator.
    sibling: bool,
}

/// Combinators in `s` (outside `[...]`). `after_comb`: `s` starts right after a combinator.
fn combinators(s: &str, mut after_comb: bool) -> Combs {
    let mut out = Combs::default();
    let mut ws = false;
    let mut bracket = 0u32;
    let mut quote: Option<char> = None;
    for c in s.chars() {
        if let Some(q) = quote {
            if c == q {
                quote = None;
            }
            continue;
        }
        if bracket > 0 {
            match c {
                ']' => bracket -= 1,
                '"' | '\'' => quote = Some(c),
                _ => {}
            }
            continue;
        }
        match c {
            c if c.is_whitespace() => ws = true,
            '>' => {
                out.nested = true;
                ws = false;
                after_comb = true;
            }
            '+' | '~' => {
                out.sibling = true;
                ws = false;
                after_comb = true;
            }
            '[' => {
                if ws && !after_comb {
                    out.nested = true;
                }
                ws = false;
                after_comb = false;
                bracket += 1;
            }
            _ => {
                if ws && !after_comb {
                    out.nested = true;
                }
                ws = false;
                after_comb = false;
            }
        }
    }
    out
}

/// Byte index of the first `+` or `~` outside brackets and strings.
fn first_sibling_combinator(s: &str) -> Option<usize> {
    let mut bracket = 0u32;
    let mut quote: Option<char> = None;
    for (i, c) in s.char_indices() {
        if let Some(q) = quote {
            if c == q {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '[' => bracket += 1,
            ']' => bracket = bracket.saturating_sub(1),
            '+' | '~' if bracket == 0 => return Some(i),
            _ => {}
        }
    }
    None
}

/// The `ElementState` bits a pseudo-class name reads.
fn state_bit(name: &str) -> u16 {
    match name {
        "hover" => ElementState::HOVER.0,
        "active" => ElementState::ACTIVE.0,
        "focus" => ElementState::FOCUS.0,
        "focus-visible" => ElementState::FOCUS_VISIBLE.0,
        "focus-within" => ElementState::FOCUS_WITHIN.0,
        "disabled" | "enabled" => ElementState::DISABLED.0,
        "checked" => ElementState::CHECKED.0,
        "placeholder-shown" => ElementState::PLACEHOLDER_SHOWN.0,
        "window-inactive" => ElementState::WINDOW_INACTIVE.0,
        _ => 0,
    }
}

impl SheetScan {
    /// Folds one sheet's source text in. Over-approximates: a false positive only costs extra restyling.
    fn add(&mut self, css: &str) {
        if css.contains("inherit") {
            self.inherit = true;
        }
        if css.contains(":before") || css.contains(":after") {
            self.pseudo_boxes = true;
        }
        let b = css.as_bytes();
        let (mut start, mut i) = (0usize, 0usize);
        while i < b.len() {
            match b[i] {
                b'/' if b.get(i + 1) == Some(&b'*') => {
                    let end = css[i + 2..].find("*/").map_or(b.len(), |p| i + 2 + p + 2);
                    if css[start..i].trim().is_empty() {
                        start = end;
                    }
                    i = end;
                    continue;
                }
                q @ (b'"' | b'\'') => {
                    i += 1;
                    while i < b.len() && b[i] != q {
                        if b[i] == b'\\' {
                            i += 1;
                        }
                        i += 1;
                    }
                }
                b'{' => {
                    self.prelude(&css[start..i]);
                    start = i + 1;
                }
                b'}' | b';' => start = i + 1,
                _ => {}
            }
            i += 1;
        }
    }

    /// One rule prelude: a selector list split at top-level commas.
    fn prelude(&mut self, p: &str) {
        if p.trim_start().starts_with('@') {
            return;
        }
        let (mut depth, mut from) = (0i32, 0usize);
        for (i, c) in p.char_indices() {
            match c {
                '(' => depth += 1,
                ')' => depth -= 1,
                ',' if depth <= 0 => {
                    self.segment(&p[from..i]);
                    from = i + 1;
                }
                _ => {}
            }
        }
        self.segment(&p[from..]);
    }

    /// One complex selector.
    fn segment(&mut self, s: &str) {
        let s = s.trim();
        if s.is_empty() {
            return;
        }
        if s.contains(":has(") {
            self.has = true;
        }
        if s.contains(":nth-") || s.contains("-of-type") {
            self.structural = true;
        }
        if let Some(pos) = first_sibling_combinator(s) {
            self.sibling = true;
            if combinators(&s[pos + 1..], true).nested {
                self.sibling_deep = true;
            }
        }
        let bytes = s.as_bytes();
        for (i, _) in s.match_indices(':') {
            let rest = &s[i + 1..];
            if rest.starts_with(':') || (i > 0 && bytes[i - 1] == b':') {
                continue;
            }
            let len = rest
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
                .unwrap_or(rest.len());
            let bit = state_bit(&rest[..len]);
            if bit != 0 {
                let c = combinators(&rest[len..], false);
                if c.nested || c.sibling {
                    self.state_desc |= bit;
                }
            }
        }
    }
}

/// Decodes `%XX` escapes (file URLs).
fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && i + 2 < b.len()
            && let (Some(h), Some(l)) = (
                (b[i + 1] as char).to_digit(16),
                (b[i + 2] as char).to_digit(16),
            )
        {
            out.push((h * 16 + l) as u8);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The local file a `url(...)` font source points at; `None` for remote/data URLs and empty text.
fn font_path(url: &str, base: &Path) -> Option<PathBuf> {
    let u = url.trim().trim_matches(&['"', '\''][..]).trim();
    if u.is_empty() {
        return None;
    }
    let raw = if let Some(rest) = u.strip_prefix("file://") {
        percent_decode(rest)
    } else {
        let lower = u.to_ascii_lowercase();
        if lower.starts_with("data:") || lower.starts_with("blob:") || lower.contains("://") {
            return None;
        }
        u.to_string()
    };
    let p = Path::new(&raw);
    Some(if p.is_absolute() {
        p.to_path_buf()
    } else {
        base.join(p)
    })
}

/// Whether a child counts for `:empty` (an element or non-empty text).
fn counts_as_child(dom: &crate::dom::Dom, c: NodeId) -> bool {
    match dom.nodes.get(c).map(|n| &n.data) {
        Some(NodeData::Element(_)) => true,
        Some(NodeData::Text(t)) => !t.is_empty(),
        None => false,
    }
}

/// Whether an inherited value differs. `all`: compare every property (the sheets use `inherit`).
fn inherited_differs(a: &ComputedStyle, b: &ComputedStyle, all: bool) -> bool {
    if all {
        return a != b;
    }
    a.color != b.color
        || a.font_size != b.font_size
        || a.font_weight != b.font_weight
        || a.font_italic != b.font_italic
        || a.line_height != b.line_height
        || a.letter_spacing != b.letter_spacing
        || a.text_align != b.text_align
        || a.white_space != b.white_space
        || a.overflow_wrap != b.overflow_wrap
        || a.text_transform != b.text_transform
        || a.tabular_nums != b.tabular_nums
        || a.caret_color != b.caret_color
        || a.cursor != b.cursor
        || a.visibility != b.visibility
        || a.pointer_events != b.pointer_events
        || a.user_select != b.user_select
        || a.font_family != b.font_family
        || a.custom != b.custom
}

impl Ui {
    /// The style layout, paint and events read: `used` if animating, else `computed`.
    pub(crate) fn style_of(&self, node: NodeId) -> Option<&ComputedStyle> {
        let s = &self.dom.element(node)?.style;
        s.used.as_deref().or(s.computed.as_deref())
    }

    /// Same as `style_of` but shareable.
    pub(crate) fn style_arc(&self, node: NodeId) -> Option<&Arc<ComputedStyle>> {
        let s = &self.dom.element(node)?.style;
        s.used.as_ref().or(s.computed.as_ref())
    }

    // ---- scan of the sheets ----

    /// What the sheets react to; rescanned only when the sheets changed.
    fn sheet_scan(&mut self) -> SheetScan {
        let generation = self.styles.generation();
        if !self.style_st.scan_valid || self.style_st.sheet_gen != generation {
            let mut scan = SheetScan::default();
            scan.add(UA_CSS);
            for (_, _, text) in self.styles.sheets() {
                scan.add(text);
            }
            self.style_st.scan = scan;
            self.style_st.sheet_gen = generation;
            self.style_st.scan_valid = true;
        }
        self.style_st.scan
    }

    // ---- dirty marking ----

    /// Sets `bits` on `node` and the traversal hint on its ancestors.
    fn mark(&mut self, node: NodeId, bits: u8, keep_inherit: bool) {
        let Some(e) = self.dom.element_mut(node) else {
            return;
        };
        e.style.dirty |= bits;
        if !keep_inherit {
            e.style.dirty &= !SD_INHERIT;
        }
        let mut cur = self.dom.parent(node);
        while let Some(a) = cur {
            let Some(e) = self.dom.element_mut(a) else {
                break;
            };
            let had = e.style.dirty != 0;
            e.style.dirty |= SD_DESC;
            if had {
                break;
            }
            cur = self.dom.parent(a);
        }
        self.dirty.style = true;
        self.dirty.paint = true;
    }

    fn mark_style(&mut self, node: NodeId, bits: u8) {
        self.mark(node, bits, false);
    }

    /// `node` and its ancestors self-dirty (for `:has()`).
    fn mark_chain(&mut self, start: Option<NodeId>) {
        let mut cur = start;
        while let Some(a) = cur {
            cur = self.dom.parent(a);
            self.mark_style(a, SD_SELF);
        }
    }

    /// `start` and every sibling after it.
    fn mark_from(&mut self, start: Option<NodeId>, bits: u8) {
        let mut cur = start;
        while let Some(s) = cur {
            cur = self.dom.next_sibling(s);
            self.mark_style(s, bits);
        }
    }

    fn mark_children_of(&mut self, parent: NodeId, bits: u8) {
        let mut i = 0;
        while let Some(&c) = self.dom.children(parent).get(i) {
            i += 1;
            self.mark_style(c, bits);
        }
    }

    fn prev_element(&self, mut cur: Option<NodeId>) -> Option<NodeId> {
        while let Some(c) = cur {
            if self.dom.element(c).is_some() {
                return Some(c);
            }
            cur = self.dom.prev_sibling(c);
        }
        None
    }

    fn next_element(&self, mut cur: Option<NodeId>) -> Option<NodeId> {
        while let Some(c) = cur {
            if self.dom.element(c).is_some() {
                return Some(c);
            }
            cur = self.dom.next_sibling(c);
        }
        None
    }

    // ---- invalidation entry points (called by dom.rs, events.rs, forms.rs, anim.rs) ----

    /// `node` (maybe with a subtree) was just attached to its parent. Tolerate detached nodes.
    pub(crate) fn style_inserted(&mut self, node: NodeId) {
        let scan = self.sheet_scan();
        self.mark_style(node, SD_SUBTREE);
        let Some(parent) = self.dom.parent(node) else {
            return;
        };
        if self.dom.element(node).is_some() {
            // `:first-child` / `:last-child` / `:only-child` of the neighbours.
            let prev = self.prev_element(self.dom.prev_sibling(node));
            let next = self.next_element(self.dom.next_sibling(node));
            for n in [prev, next].into_iter().flatten() {
                self.mark_style(n, SD_SELF);
            }
        }
        if scan.sibling {
            let bits = if scan.sibling_deep {
                SD_SUBTREE
            } else {
                SD_SELF
            };
            self.mark_from(self.dom.next_sibling(node), bits);
        }
        if scan.structural || scan.has {
            self.mark_children_of(parent, SD_SELF);
        }
        if scan.has {
            self.mark_chain(Some(parent));
        }
        // `:empty` of the parent.
        let others = self
            .dom
            .children(parent)
            .iter()
            .any(|&c| c != node && counts_as_child(&self.dom, c));
        if !others {
            self.mark_style(parent, SD_SELF);
        }
    }

    /// A child was detached from `parent`; `prev`/`next` are the former neighbours.
    pub(crate) fn style_removed(
        &mut self,
        parent: NodeId,
        prev: Option<NodeId>,
        next: Option<NodeId>,
    ) {
        let scan = self.sheet_scan();
        let p = self.prev_element(prev);
        let n = self.next_element(next);
        for e in [p, n].into_iter().flatten() {
            self.mark_style(e, SD_SELF);
        }
        if scan.sibling {
            let bits = if scan.sibling_deep {
                SD_SUBTREE
            } else {
                SD_SELF
            };
            self.mark_from(next, bits);
        }
        if scan.structural || scan.has {
            self.mark_children_of(parent, SD_SELF);
        }
        if scan.has {
            self.mark_chain(Some(parent));
        }
        let empty = !self
            .dom
            .children(parent)
            .iter()
            .any(|&c| counts_as_child(&self.dom, c));
        if empty {
            self.mark_style(parent, SD_SELF);
        }
        self.dirty.style = true;
        self.dirty.paint = true;
    }

    /// Class, id or any other attribute changed (descendant/sibling selectors may react).
    pub(crate) fn style_attr_changed(&mut self, node: NodeId) {
        let scan = self.sheet_scan();
        self.mark_style(node, SD_SUBTREE);
        if scan.sibling {
            let bits = if scan.sibling_deep {
                SD_SUBTREE
            } else {
                SD_SELF
            };
            self.mark_from(self.dom.next_sibling(node), bits);
        }
        if scan.has {
            self.mark_chain(self.dom.parent(node));
            if let Some(parent) = self.dom.parent(node) {
                self.mark_children_of(parent, SD_SELF);
            }
        }
    }

    /// The inline `style` or an inline `--var` changed: restyle only `node`.
    pub(crate) fn style_inline_changed(&mut self, node: NodeId) {
        self.style_dirty_self(node);
    }

    /// Sheets, theme, viewport or root font size changed: everything restyles.
    pub(crate) fn style_dirty_all(&mut self) {
        let root = self.dom.root;
        self.mark_style(root, SD_SUBTREE);
    }

    /// Restyle `node` only (its children follow when inherited values change).
    pub(crate) fn style_dirty_self(&mut self, node: NodeId) {
        self.mark_style(node, SD_SELF);
    }

    /// An inherited value of `node`'s `used` style changed during animation:
    /// restyle its children as `inherit_only` changes.
    pub(crate) fn style_inherit_changed(&mut self, node: NodeId) {
        let mut i = 0;
        while let Some(&c) = self.dom.children(node).get(i) {
            i += 1;
            let Some(e) = self.dom.element(c) else {
                continue;
            };
            if e.style.dirty & (SD_SELF | SD_SUBTREE) == 0 {
                self.mark(c, SD_SELF | SD_INHERIT, true);
            }
        }
        let has_pseudo = self.dom.element(node).is_some_and(|e| {
            e.pseudo.iter().any(Option::is_some) || matches!(e.tag.as_str(), "input" | "textarea")
        });
        if has_pseudo {
            self.mark(node, SD_PSEUDO, true);
        }
        self.dirty.style = true;
        self.dirty.paint = true;
    }

    /// Sets or clears one state bit and restyles when a selector reads it
    /// (`StyleEngine::uses_state`); descendants restyle only when a rule combines the state with a descendant
    /// or sibling combinator. Also sets `dirty.paint`. Cheap when nothing changes.
    pub(crate) fn set_state(&mut self, node: NodeId, bit: ElementState, on: bool) {
        let Some(e) = self.dom.element_mut(node) else {
            return;
        };
        let mut state = e.state;
        state.set(bit, on);
        if state == e.state {
            return;
        }
        e.state = state;
        self.dirty.paint = true;
        if !self.styles.uses_state(bit) {
            return;
        }
        let scan = self.sheet_scan();
        if bit.0 & ElementState::WINDOW_INACTIVE.0 != 0 {
            // `El::state` ORs the root's bit into every element.
            let root = self.dom.root;
            self.mark_style(root, SD_SUBTREE);
            return;
        }
        let deep = scan.state_desc & bit.0 != 0;
        self.mark_style(node, if deep { SD_SUBTREE } else { SD_SELF });
        if deep && scan.sibling {
            let bits = if scan.sibling_deep {
                SD_SUBTREE
            } else {
                SD_SELF
            };
            self.mark_from(self.dom.next_sibling(node), bits);
        }
        if scan.has {
            self.mark_chain(self.dom.parent(node));
            if let Some(parent) = self.dom.parent(node) {
                self.mark_children_of(parent, SD_SELF);
            }
        }
    }

    // ---- restyle ----

    /// Re-cascades every dirty element (children of a changed element whose inherited
    /// values changed too), maintains generated `::before`/`::after` boxes and
    /// `::placeholder`/`::selection` styles, fills `style_st.changes`, calls
    /// `layout_style_changed` for layout-affecting differences and sets `dirty.paint`.
    /// Clears `dirty.style`.
    pub(crate) fn restyle(&mut self) {
        self.sheet_scan();
        let root = self.dom.root;
        let flags = self.dom.element(root).map_or(0, |e| e.style.dirty);
        let mut count = 0u32;
        if flags != 0 {
            let root_unstyled = self
                .dom
                .element(root)
                .is_some_and(|e| e.style.computed.is_none());
            if flags & (SD_SELF | SD_SUBTREE) != 0 || root_unstyled {
                self.sync_root_font_size();
            }
            self.restyle_node(root, None, false, &mut count);
        }
        self.stats.restyled = count;
        self.dirty.style = false;
    }

    /// Keeps `cx.root_font_size` equal to the root element's font size (`rem` units) and
    /// restyles everything when it changes.
    fn sync_root_font_size(&mut self) {
        let root = self.dom.root;
        let mut changed = false;
        for _ in 0..3 {
            let Some(e) = self.dom.element(root) else {
                return;
            };
            let size = self
                .styles
                .compute(
                    &self.dom.handle(root),
                    None,
                    e.inline.block.as_ref(),
                    &self.cx,
                )
                .font_size;
            if !size.is_finite() || size == self.cx.root_font_size {
                break;
            }
            self.cx.root_font_size = size;
            changed = true;
        }
        if changed {
            self.mark_style(root, SD_SUBTREE);
        }
    }

    /// Restyles `node` if dirty and walks into the dirty parts of its subtree.
    /// `parent`: the inheritance source (the parent's `used` else `computed`).
    fn restyle_node(
        &mut self,
        node: NodeId,
        parent: Option<&Arc<ComputedStyle>>,
        force: bool,
        count: &mut u32,
    ) {
        let Some(e) = self.dom.element(node) else {
            return;
        };
        let flags = e.style.dirty;
        let subtree = force || flags & SD_SUBTREE != 0;
        let own = subtree || flags & SD_SELF != 0 || e.style.computed.is_none();
        let mut inherit_changed = false;
        if own {
            *count += 1;
            inherit_changed = self.restyle_self(node, parent, !subtree && flags & SD_INHERIT != 0);
        } else if flags & SD_PSEUDO != 0 {
            self.update_pseudos(node);
        }
        if subtree || inherit_changed || flags & SD_DESC != 0 {
            let inherit = self.style_arc(node).cloned();
            let mut i = 0;
            while let Some(&c) = self.dom.children(node).get(i) {
                i += 1;
                let Some(ce) = self.dom.element(c) else {
                    continue;
                };
                if subtree {
                    self.restyle_node(c, inherit.as_ref(), true, count);
                    continue;
                }
                if !inherit_changed && ce.style.dirty == 0 && ce.style.computed.is_some() {
                    continue;
                }
                if inherit_changed && let Some(ce) = self.dom.element_mut(c) {
                    ce.style.dirty = (ce.style.dirty | SD_SELF) & !SD_INHERIT;
                }
                self.restyle_node(c, inherit.as_ref(), false, count);
            }
        }
        if let Some(e) = self.dom.element_mut(node) {
            e.style.dirty = 0;
        }
    }

    /// Cascades one element, records the change and updates its generated boxes.
    /// Returns whether an inherited value changed (children must restyle).
    #[inline(never)]
    fn restyle_self(
        &mut self,
        node: NodeId,
        parent: Option<&Arc<ComputedStyle>>,
        inherit_only: bool,
    ) -> bool {
        let new = {
            let Some(e) = self.dom.element(node) else {
                return false;
            };
            self.styles.compute(
                &self.dom.handle(node),
                parent.map(|p| &**p),
                e.inline.block.as_ref(),
                &self.cx,
            )
        };
        let old = self
            .dom
            .element(node)
            .and_then(|e| e.style.computed.clone());
        let mut inherited = false;
        if old.as_deref() != Some(&new) {
            let new = Arc::new(new);
            let (mut layout, mut display, mut a11y, mut hidden_flip) = (false, false, false, None);
            match old.as_deref() {
                Some(o) => {
                    inherited = inherited_differs(o, &new, self.style_st.scan.inherit);
                    layout = Self::layout_differs(o, &new);
                    display = o.display != new.display;
                    a11y = display || o.visibility != new.visibility;
                    let none = weft_style::Display::None;
                    let (was, is) = (o.display == none, new.display == none);
                    if was != is {
                        hidden_flip = Some(is);
                    }
                }
                None => inherited = true,
            }
            if let Some(e) = self.dom.element_mut(node) {
                e.style.computed = Some(new);
            }
            self.style_st.changes.push(StyleChange {
                node,
                old,
                inherit_only,
            });
            self.dirty.paint = true;
            if layout {
                self.layout_style_changed(node);
            }
            if display && let Some(p) = self.dom.parent(node) {
                self.layout_children_changed(p);
            }
            if a11y {
                self.a11y_mark_dirty();
            }
            if let Some(hidden) = hidden_flip {
                self.anim_display_changed(node, hidden);
            }
        }
        self.update_pseudos(node);
        inherited
    }

    /// Whether two styles differ in a property that needs a new layout (not paint-only).
    pub(crate) fn layout_differs(a: &ComputedStyle, b: &ComputedStyle) -> bool {
        a.display != b.display
            || a.position != b.position
            || a.box_sizing != b.box_sizing
            || a.inset != b.inset
            || a.width != b.width
            || a.height != b.height
            || a.min_width != b.min_width
            || a.min_height != b.min_height
            || a.max_width != b.max_width
            || a.max_height != b.max_height
            || a.aspect_ratio != b.aspect_ratio
            || a.margin != b.margin
            || a.padding != b.padding
            || a.border_width != b.border_width
            || a.border_style != b.border_style
            || a.flex_direction != b.flex_direction
            || a.flex_wrap != b.flex_wrap
            || a.justify_content != b.justify_content
            || a.align_content != b.align_content
            || a.align_items != b.align_items
            || a.align_self != b.align_self
            || a.justify_items != b.justify_items
            || a.justify_self != b.justify_self
            || a.flex_grow != b.flex_grow
            || a.flex_shrink != b.flex_shrink
            || a.flex_basis != b.flex_basis
            || a.row_gap != b.row_gap
            || a.column_gap != b.column_gap
            || a.order != b.order
            || a.grid_template_columns != b.grid_template_columns
            || a.grid_template_rows != b.grid_template_rows
            || a.grid_auto_columns != b.grid_auto_columns
            || a.grid_auto_rows != b.grid_auto_rows
            || a.grid_auto_flow != b.grid_auto_flow
            || a.grid_column != b.grid_column
            || a.grid_row != b.grid_row
            || a.overflow_x != b.overflow_x
            || a.overflow_y != b.overflow_y
            || a.scrollbar_width != b.scrollbar_width
            || a.z_index != b.z_index
            || a.font_family != b.font_family
            || a.font_size != b.font_size
            || a.font_weight != b.font_weight
            || a.font_italic != b.font_italic
            || a.line_height != b.line_height
            || a.letter_spacing != b.letter_spacing
            || a.text_align != b.text_align
            || a.white_space != b.white_space
            || a.overflow_wrap != b.overflow_wrap
            || a.text_transform != b.text_transform
            || a.tabular_nums != b.tabular_nums
            || a.text_overflow != b.text_overflow
            || a.line_clamp != b.line_clamp
            || a.content != b.content
    }

    // ---- generated boxes, ::placeholder, ::selection ----

    /// Brings `::before`/`::after` boxes and `::placeholder`/`::selection` styles of `node` up to date.
    fn update_pseudos(&mut self, node: NodeId) {
        let Some(style) = self.style_arc(node).cloned() else {
            return;
        };
        let Some(e) = self.dom.element(node) else {
            return;
        };
        if e.generated.is_some() {
            return;
        }
        let input = matches!(e.tag.as_str(), "input" | "textarea");
        self.update_pseudo(node, 0, PseudoElement::Before, &style);
        self.update_pseudo(node, 1, PseudoElement::After, &style);
        if input {
            self.update_input_pseudos(node, &style);
        }
    }

    fn update_pseudo(
        &mut self,
        owner: NodeId,
        idx: usize,
        pe: PseudoElement,
        owner_style: &Arc<ComputedStyle>,
    ) {
        let existing = self.dom.element(owner).and_then(|e| e.pseudo[idx]);
        if existing.is_none() && !self.style_st.scan.pseudo_boxes {
            return;
        }
        let new = self
            .styles
            .compute_pseudo(&self.dom.handle(owner), pe, owner_style, &self.cx);
        match (existing, new) {
            (None, None) => {}
            (None, Some(style)) => self.create_pseudo(owner, idx, pe, style),
            (Some(b), None) => self.free_pseudo(owner, idx, b),
            (Some(b), Some(style)) => self.update_pseudo_box(b, style),
        }
    }

    fn create_pseudo(
        &mut self,
        owner: NodeId,
        idx: usize,
        pe: PseudoElement,
        style: ComputedStyle,
    ) {
        let content = style.content.clone().unwrap_or_default();
        let mut el = Element::new(if idx == 0 { "::before" } else { "::after" });
        el.generated = Some(pe);
        let style = Arc::new(style);
        el.style.computed = Some(style);
        let id = self.dom.nodes.insert(Node {
            parent: Some(owner),
            children: Vec::new(),
            prev: None,
            next: None,
            data: NodeData::Element(Box::new(el)),
        });
        if !content.is_empty() {
            self.push_pseudo_text(id, content);
        }
        if let Some(e) = self.dom.element_mut(owner) {
            e.pseudo[idx] = Some(id);
        }
        self.style_st.changes.push(StyleChange {
            node: id,
            old: None,
            inherit_only: false,
        });
        self.layout_children_changed(owner);
        self.a11y_mark_dirty();
        self.dirty.paint = true;
    }

    /// Adds the single text child holding the generated content.
    fn push_pseudo_text(&mut self, boxed: NodeId, text: String) {
        let t = self.dom.nodes.insert(Node {
            parent: Some(boxed),
            children: Vec::new(),
            prev: None,
            next: None,
            data: NodeData::Text(text),
        });
        self.dom.nodes[boxed].children.push(t);
    }

    /// Frees a generated box and its text child, telling every module.
    fn free_pseudo(&mut self, owner: NodeId, idx: usize, boxed: NodeId) {
        if let Some(e) = self.dom.element_mut(owner) {
            e.pseudo[idx] = None;
        }
        let mut ids = vec![boxed];
        ids.extend_from_slice(self.dom.children(boxed));
        for &id in &ids {
            self.layout_node_freed(id);
            self.input_node_freed(id);
            self.anim_node_freed(id);
            self.a11y_node_freed(id);
        }
        for &id in &ids {
            self.dom.nodes.remove(id);
        }
        self.style_st.changes.retain(|c| !ids.contains(&c.node));
        self.layout_children_changed(owner);
        self.a11y_mark_dirty();
        self.dirty.paint = true;
    }

    /// An existing generated box: new style and content.
    fn update_pseudo_box(&mut self, boxed: NodeId, style: ComputedStyle) {
        let content = style.content.clone().unwrap_or_default();
        let old = self
            .dom
            .element(boxed)
            .and_then(|e| e.style.computed.clone());
        if old.as_deref() != Some(&style) {
            let layout = old
                .as_deref()
                .is_some_and(|o| Self::layout_differs(o, &style));
            if let Some(e) = self.dom.element_mut(boxed) {
                e.style.computed = Some(Arc::new(style));
            }
            self.style_st.changes.push(StyleChange {
                node: boxed,
                old,
                inherit_only: false,
            });
            self.dirty.paint = true;
            if layout {
                self.layout_style_changed(boxed);
            }
        }
        let child = self.dom.children(boxed).first().copied();
        match (child, content.is_empty()) {
            (None, true) => {}
            (None, false) => {
                self.push_pseudo_text(boxed, content);
                self.layout_children_changed(boxed);
            }
            (Some(t), true) => {
                self.dom.nodes[boxed].children.clear();
                self.layout_node_freed(t);
                self.input_node_freed(t);
                self.anim_node_freed(t);
                self.a11y_node_freed(t);
                self.dom.nodes.remove(t);
                self.layout_children_changed(boxed);
            }
            (Some(t), false) => {
                if self.dom.text(t) != Some(content.as_str())
                    && let Some(Node {
                        data: NodeData::Text(s),
                        ..
                    }) = self.dom.nodes.get_mut(t)
                {
                    *s = content;
                    self.layout_text_changed(t);
                }
            }
        }
    }

    /// `::placeholder` and `::selection` of a text control.
    fn update_input_pseudos(&mut self, node: NodeId, style: &Arc<ComputedStyle>) {
        let (placeholder, selection) = {
            let el = self.dom.handle(node);
            (
                self.styles
                    .compute_pseudo(&el, PseudoElement::Placeholder, style, &self.cx),
                self.styles
                    .compute_pseudo(&el, PseudoElement::Selection, style, &self.cx),
            )
        };
        let Some(e) = self.dom.element_mut(node) else {
            return;
        };
        let mut changed = false;
        if e.style.placeholder.as_deref() != placeholder.as_ref() {
            e.style.placeholder = placeholder.map(Arc::new);
            changed = true;
        }
        if e.style.selection.as_deref() != selection.as_ref() {
            e.style.selection = selection.map(Arc::new);
            changed = true;
        }
        if changed {
            self.dirty.paint = true;
        }
    }

    // ---- public API owned by this module ----

    pub fn computed(&self, node: NodeId) -> Option<&ComputedStyle> {
        self.style_of(node)
    }

    pub fn matched_rules(&self, node: NodeId) -> Vec<MatchedRule> {
        if self.dom.element(node).is_none_or(|e| e.generated.is_some()) {
            return Vec::new();
        }
        self.styles.matched_rules(&self.dom.handle(node), &self.cx)
    }

    /// Loads every `@font-face` whose `src` is a file path (relative paths
    /// against `base`) into the font system. Returns errors as text.
    pub fn load_font_faces(&mut self, base: &std::path::Path) -> Vec<String> {
        let faces: Vec<Vec<PathBuf>> = self
            .styles
            .font_faces()
            .iter()
            .map(|f| {
                f.src
                    .iter()
                    .filter_map(|s| match s {
                        FontSource::Url(u) => font_path(u, base),
                        FontSource::Local(_) => None,
                    })
                    .collect()
            })
            .collect();
        let mut errors = Vec::new();
        let mut loaded = false;
        for paths in faces {
            for path in paths {
                if self.style_st.loaded_fonts.contains(&path) {
                    break;
                }
                let result = std::fs::read(&path)
                    .map_err(|e| e.to_string())
                    .and_then(|b| self.fonts.register_font(b));
                match result {
                    Ok(_) => {
                        self.style_st.loaded_fonts.insert(path);
                        loaded = true;
                        break;
                    }
                    Err(e) => errors.push(format!("{}: {e}", path.display())),
                }
            }
        }
        if loaded {
            self.style_dirty_all();
            self.layout_all_dirty();
        }
        errors
    }
}
