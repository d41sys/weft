//! `StyleEngine`: sheet list, rule index, cascade and computed-style production.

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock};

use smallvec::SmallVec;

use crate::computed::*;
use crate::decl::{CustomResolver, Decl, DeclKind, Deferred, Global, all_defs, substitute};
use crate::selector::BucketKey;
use crate::sheet::{SheetData, StyleRule, parse_declaration_list, parse_sheet};
use crate::value::{Env, Motion, Parsed, PropDef};
use crate::{
    DeclarationBlock, ElementState, FontFace, Keyframes, MatchedRule, PseudoElement, SheetId,
    StyleContext, StyleElement, StyleEngine,
};

/// Rank of rules outside any `@layer`: above every layer for normal declarations.
const UNLAYERED: u32 = u32::MAX;

pub(crate) struct SheetEntry {
    id: SheetId,
    name: Arc<str>,
    text: String,
    data: Arc<SheetData>,
}

struct RuleRef {
    data: Arc<SheetData>,
    idx: usize,
    sheet: Arc<str>,
    ua: bool,
    rank: u32,
    order: u32,
}

impl RuleRef {
    fn rule(&self) -> &StyleRule {
        &self.data.rules[self.idx]
    }
}

#[derive(Clone, Copy)]
struct Entry {
    rule: u32,
    sel: u32,
}

/// Rules bucketed by the rightmost compound's id / class / tag.
#[derive(Default)]
pub(crate) struct Index {
    rules: Vec<RuleRef>,
    by_id: HashMap<Box<str>, Vec<Entry>>,
    by_class: HashMap<Box<str>, Vec<Entry>>,
    by_tag: HashMap<Box<str>, Vec<Entry>>,
    universal: Vec<Entry>,
    keyframes: Vec<Keyframes>,
    kf_by_name: HashMap<String, usize>,
    font_faces: Vec<FontFace>,
    state_mask: u16,
}

/// `(level, layer rank, specificity, rule order, declaration index)`; later sorts higher.
type Key = (u8, u32, (u32, u32, u32), u32, u32);

/// CSS initial values for cascade purposes. Differs from `ComputedStyle::default()` only in
/// border/outline width: the initial width is `medium` (3px) and `finalize` zeroes it
/// when the style is none/hidden, so `border-style: solid` alone gives 3px.
fn default_style() -> &'static ComputedStyle {
    static DEFAULT: LazyLock<ComputedStyle> = LazyLock::new(|| ComputedStyle {
        border_width: weft_base::Edges::all(3.0),
        outline_width: 3.0,
        ..ComputedStyle::default()
    });
    &DEFAULT
}

/// A fresh style holding the parent's inherited values.
fn base_style(parent: Option<&ComputedStyle>) -> ComputedStyle {
    let mut s = default_style().clone();
    if let Some(p) = parent {
        s.color = p.color;
        s.font_family = p.font_family.clone();
        s.font_size = p.font_size;
        s.font_weight = p.font_weight;
        s.font_italic = p.font_italic;
        s.line_height = p.line_height;
        s.letter_spacing = p.letter_spacing;
        s.text_align = p.text_align;
        s.white_space = p.white_space;
        s.overflow_wrap = p.overflow_wrap;
        s.text_transform = p.text_transform;
        s.tabular_nums = p.tabular_nums;
        s.caret_color = p.caret_color;
        s.cursor = p.cursor;
        s.visibility = p.visibility;
        s.pointer_events = p.pointer_events;
        s.user_select = p.user_select;
        s.custom = p.custom.clone();
    }
    s
}

fn global_source<'a>(
    g: Global,
    def: &PropDef,
    parent: Option<&'a ComputedStyle>,
    default: &'a ComputedStyle,
) -> &'a ComputedStyle {
    match g {
        Global::Initial => default,
        Global::Inherit => parent.unwrap_or(default),
        Global::Unset => {
            if def.inherited {
                parent.unwrap_or(default)
            } else {
                default
            }
        }
    }
}

fn layer_display(layer: &Option<Arc<str>>) -> Option<String> {
    layer.as_ref().map(|l| {
        if l.contains('\u{1}') {
            "(anonymous)".to_string()
        } else {
            l.to_string()
        }
    })
}

impl Index {
    fn build(ua: &SheetEntry, sheets: &[SheetEntry]) -> Index {
        let mut index = Index::default();
        let all: Vec<&SheetEntry> = std::iter::once(ua).chain(sheets.iter()).collect();

        // Layer order: a tree by first appearance; a layer's own rules rank above its sublayers.
        let mut paths: Vec<&str> = Vec::new();
        let mut node_of: HashMap<&str, usize> = HashMap::new();
        let mut children: Vec<Vec<usize>> = Vec::new();
        let mut roots: Vec<usize> = Vec::new();
        for e in &all {
            for path in &e.data.layers {
                if node_of.contains_key(path.as_str()) {
                    continue;
                }
                let n = paths.len();
                paths.push(path);
                node_of.insert(path, n);
                children.push(Vec::new());
                match path
                    .rsplit_once('.')
                    .and_then(|(parent, _)| node_of.get(parent))
                {
                    Some(&p) => children[p].push(n),
                    None => roots.push(n),
                }
            }
        }
        let mut ranks = vec![0u32; paths.len()];
        let mut counter = 0u32;
        fn assign(n: usize, children: &[Vec<usize>], ranks: &mut [u32], counter: &mut u32) {
            for &c in &children[n] {
                assign(c, children, ranks, counter);
            }
            ranks[n] = *counter;
            *counter += 1;
        }
        for &r in &roots {
            assign(r, &children, &mut ranks, &mut counter);
        }

        let mut order = 0u32;
        for (si, e) in all.iter().enumerate() {
            for (ri, rule) in e.data.rules.iter().enumerate() {
                let rank = rule
                    .layer
                    .as_ref()
                    .and_then(|l| node_of.get(&**l))
                    .map_or(UNLAYERED, |&n| ranks[n]);
                let rule_id = index.rules.len() as u32;
                index.rules.push(RuleRef {
                    data: e.data.clone(),
                    idx: ri,
                    sheet: e.name.clone(),
                    ua: si == 0,
                    rank,
                    order,
                });
                order += 1;
                for (i, sel) in rule.selectors.selectors.iter().enumerate() {
                    let entry = Entry {
                        rule: rule_id,
                        sel: i as u32,
                    };
                    match sel.bucket_key() {
                        BucketKey::Id(k) => index.by_id.entry(k).or_default().push(entry),
                        BucketKey::Class(k) => index.by_class.entry(k).or_default().push(entry),
                        BucketKey::Tag(k) => index.by_tag.entry(k).or_default().push(entry),
                        BucketKey::Universal => index.universal.push(entry),
                    }
                    index.state_mask |= sel.state_mask();
                }
            }
            for kf in &e.data.keyframes {
                index
                    .kf_by_name
                    .insert(kf.name.clone(), index.keyframes.len());
                index.keyframes.push(kf.clone());
            }
            index.font_faces.extend(e.data.font_faces.iter().cloned());
        }
        index
    }
}

type Cands = SmallVec<[(u32, (u32, u32, u32)); 32]>;
type Sorted<'a> = SmallVec<[(Key, &'a Decl); 64]>;

impl StyleEngine {
    /// An engine holding only the user-agent sheet (`ua.css` in this crate).
    pub fn new() -> StyleEngine {
        let (data, _errors) = parse_sheet("user-agent", 0, include_str!("ua.css"));
        let ua = SheetEntry {
            id: SheetId(0),
            name: "user-agent".into(),
            text: String::new(),
            data: Arc::new(data),
        };
        let index = Index::build(&ua, &[]);
        StyleEngine {
            ua,
            sheets: Vec::new(),
            next_id: 1,
            generation: 1,
            index,
        }
    }

    fn rebuild(&mut self) {
        self.index = Index::build(&self.ua, &self.sheets);
        self.generation += 1;
    }

    /// Appends an author sheet after all earlier ones. Bad rules and
    /// declarations are skipped and reported; the rest still applies.
    pub fn add_sheet(&mut self, name: &str, css: &str) -> (SheetId, Vec<crate::ParseError>) {
        let id = SheetId(self.next_id);
        self.next_id += 1;
        let (data, errors) = parse_sheet(name, id.0, css);
        self.sheets.push(SheetEntry {
            id,
            name: name.into(),
            text: css.to_string(),
            data: Arc::new(data),
        });
        self.rebuild();
        (id, errors)
    }

    /// Replaces a sheet's text in place (same position in the order).
    pub fn replace_sheet(&mut self, id: SheetId, css: &str) -> Vec<crate::ParseError> {
        let Some(pos) = self.sheets.iter().position(|s| s.id == id) else {
            return Vec::new();
        };
        let (data, errors) = parse_sheet(&self.sheets[pos].name, id.0, css);
        self.sheets[pos].text = css.to_string();
        self.sheets[pos].data = Arc::new(data);
        self.rebuild();
        errors
    }

    pub fn remove_sheet(&mut self, id: SheetId) {
        self.sheets.retain(|s| s.id != id);
        self.rebuild();
    }

    /// `(id, name, source text)` in cascade order, user-agent sheet excluded.
    pub fn sheets(&self) -> Vec<(SheetId, &str, &str)> {
        self.sheets
            .iter()
            .map(|s| (s.id, &*s.name, s.text.as_str()))
            .collect()
    }

    /// Changes whenever a sheet is added, replaced or removed.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Cascades every matching rule (layers, specificity, order, `!important`),
    /// then `inline`, inherits from `parent`, and resolves units and `var()`.
    pub fn compute<E: StyleElement>(
        &self,
        el: &E,
        parent: Option<&ComputedStyle>,
        inline: Option<&DeclarationBlock>,
        cx: &StyleContext,
    ) -> ComputedStyle {
        let mut cands = Cands::new();
        self.collect(el, cx, None, &mut cands);
        self.cascade(&cands, inline, parent, cx)
    }

    /// The style of `el::before` etc.; `None` when no rule targets it
    /// (for `Before`/`After`, also when `content` is unset).
    pub fn compute_pseudo<E: StyleElement>(
        &self,
        el: &E,
        pseudo: PseudoElement,
        el_style: &ComputedStyle,
        cx: &StyleContext,
    ) -> Option<ComputedStyle> {
        let mut cands = Cands::new();
        self.collect(el, cx, Some(pseudo), &mut cands);
        if cands.is_empty() {
            return None;
        }
        let style = self.cascade(&cands, None, Some(el_style), cx);
        if matches!(pseudo, PseudoElement::Before | PseudoElement::After) && style.content.is_none()
        {
            return None;
        }
        Some(style)
    }

    /// Applies one block on top of `style` (keyframes use it). `parent` is for `inherit`.
    pub fn apply_block(
        &self,
        style: &mut ComputedStyle,
        block: &DeclarationBlock,
        parent: Option<&ComputedStyle>,
        cx: &StyleContext,
    ) {
        let mut decls: SmallVec<[&Decl; 16]> = block.decls.iter().collect();
        decls.sort_by_key(|d| d.important);
        self.apply_decls(style, &decls, parent, cx);
    }

    /// Rules that matched `el`, highest priority last.
    pub fn matched_rules<E: StyleElement>(&self, el: &E, cx: &StyleContext) -> Vec<MatchedRule> {
        let mut cands = Cands::new();
        self.collect(el, cx, None, &mut cands);
        // One entry per rule, with its most specific matching selector.
        cands.sort_unstable_by_key(|&(rule, spec)| (rule, spec));
        let mut best: SmallVec<[(u32, (u32, u32, u32)); 16]> = SmallVec::new();
        for &(rule, spec) in &cands {
            match best.last_mut() {
                Some(last) if last.0 == rule => last.1 = spec,
                _ => best.push((rule, spec)),
            }
        }
        best.sort_by_key(|&(rule, spec)| {
            let rr = &self.index.rules[rule as usize];
            (if rr.ua { 0u8 } else { 1 }, rr.rank, spec, rr.order)
        });
        best.iter()
            .map(|&(rule, spec)| {
                let rr = &self.index.rules[rule as usize];
                let r = rr.rule();
                MatchedRule {
                    sheet: rr.sheet.to_string(),
                    selector: r.selector_text.clone(),
                    specificity: spec,
                    layer: layer_display(&r.layer),
                    declarations: r.block.to_pairs(),
                }
            })
            .collect()
    }

    /// The last `@keyframes name` in cascade order.
    pub fn keyframes(&self, name: &str) -> Option<&Keyframes> {
        self.index
            .kf_by_name
            .get(name)
            .map(|&i| &self.index.keyframes[i])
    }

    /// Every `@font-face`, in order.
    pub fn font_faces(&self) -> Vec<&FontFace> {
        self.index.font_faces.iter().collect()
    }

    /// Whether any selector reads the given state bit; a state change that no
    /// selector reads needs no restyle.
    pub fn uses_state(&self, state: ElementState) -> bool {
        self.index.state_mask & state.0 != 0
    }

    // -----------------------------------------------------------------------

    /// Finds every rule whose selector matches `el` (for `pseudo`).
    fn collect<E: StyleElement>(
        &self,
        el: &E,
        cx: &StyleContext,
        pseudo: Option<PseudoElement>,
        out: &mut Cands,
    ) {
        let idx = &self.index;
        let mut visit = |entries: &[Entry]| {
            for e in entries {
                let rule = idx.rules[e.rule as usize].rule();
                let sel = &rule.selectors.selectors[e.sel as usize];
                if sel.pseudo != pseudo || !rule.media.iter().all(|m| m.matches(cx)) {
                    continue;
                }
                if sel.matches(el) {
                    out.push((e.rule, sel.specificity));
                }
            }
        };
        if let Some(id) = el.id()
            && let Some(v) = idx.by_id.get(id)
        {
            visit(v);
        }
        if let Some(classes) = el.class_list() {
            for c in classes.split_ascii_whitespace() {
                if let Some(v) = idx.by_class.get(c) {
                    visit(v);
                }
            }
        }
        if let Some(v) = idx.by_tag.get(el.local_name()) {
            visit(v);
        }
        visit(&idx.universal);
    }

    fn cascade(
        &self,
        cands: &Cands,
        inline: Option<&DeclarationBlock>,
        parent: Option<&ComputedStyle>,
        cx: &StyleContext,
    ) -> ComputedStyle {
        let mut list = Sorted::new();
        for &(rule, spec) in cands {
            let rr = &self.index.rules[rule as usize];
            for (j, d) in rr.rule().block.decls.iter().enumerate() {
                let (level, rank) = match (rr.ua, d.important) {
                    (true, false) => (0, 0),
                    (false, false) => (1, rr.rank),
                    (false, true) => (3, UNLAYERED - rr.rank),
                    (true, true) => (5, 0),
                };
                list.push(((level, rank, spec, rr.order, j as u32), d));
            }
        }
        if let Some(block) = inline {
            for (j, d) in block.decls.iter().enumerate() {
                list.push((
                    (if d.important { 4 } else { 2 }, 0, (0, 0, 0), 0, j as u32),
                    d,
                ));
            }
        }
        list.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        let decls: SmallVec<[&Decl; 64]> = list.iter().map(|(_, d)| *d).collect();
        let mut style = base_style(parent);
        self.apply_decls(&mut style, &decls, parent, cx);
        style
    }

    /// Applies declarations (ascending priority) to `style`: custom properties,
    /// then the font-size/colour pass, then everything else.
    fn apply_decls(
        &self,
        style: &mut ComputedStyle,
        decls: &[&Decl],
        parent: Option<&ComputedStyle>,
        cx: &StyleContext,
    ) {
        let default = default_style();

        // Custom properties, resolved against the inherited ones.
        let mut own: HashMap<&str, &str> = HashMap::new();
        for d in decls {
            if matches!(d.kind, DeclKind::Custom) {
                own.insert(&d.name, &d.text);
            }
        }
        if !own.is_empty() {
            let base = style.custom.clone();
            let map = CustomResolver::new(own, &base).finish();
            style.custom = Arc::new(map);
        }

        let dep = Cell::new(false);
        let mut motion = Motion::default();
        let parent_fs = parent.map_or(default.font_size, |p| p.font_size);

        // Pass 1: font-size and colour.
        let env1 = Env::new(
            &dep,
            cx,
            parent_fs,
            parent_fs,
            parent.map_or(default.color, |p| p.color),
        );
        for d in decls {
            match &d.kind {
                DeclKind::Typed(p) => {
                    if let Some(f) = &p.early {
                        f(style, &mut motion);
                    }
                }
                DeclKind::Deferred(df) if df.early => match resolve(df, d, &env1, &style.custom) {
                    Some(p) => {
                        if let Some(f) = &p.early {
                            f(style, &mut motion);
                        }
                    }
                    None => {
                        if let Some(copy) = df.def.copy_early {
                            copy(style, global_source(Global::Unset, df.def, parent, default));
                        }
                    }
                },
                DeclKind::Global(g, def) => {
                    if let Some(copy) = def.copy_early {
                        copy(style, global_source(*g, def, parent, default));
                    }
                }
                DeclKind::AllGlobal(g) => {
                    for def in all_defs() {
                        if let Some(copy) = def.copy_early {
                            copy(style, global_source(*g, def, parent, default));
                        }
                    }
                }
                _ => {}
            }
        }

        // Pass 2: everything else, with the final font size and colour.
        let env2 = Env::new(&dep, cx, style.font_size, parent_fs, style.color);
        for d in decls {
            match &d.kind {
                DeclKind::Typed(p) => {
                    if let Some(f) = &p.rest {
                        f(style, &mut motion);
                    }
                }
                DeclKind::Deferred(df) if df.rest => match resolve(df, d, &env2, &style.custom) {
                    Some(p) => {
                        if let Some(f) = &p.rest {
                            f(style, &mut motion);
                        }
                    }
                    None => {
                        if let Some(copy) = df.def.copy {
                            copy(style, global_source(Global::Unset, df.def, parent, default));
                        }
                    }
                },
                DeclKind::Global(g, def) => {
                    if let Some(copy) = def.copy {
                        copy(style, global_source(*g, def, parent, default));
                    }
                }
                DeclKind::AllGlobal(g) => {
                    for def in all_defs() {
                        if let Some(copy) = def.copy {
                            copy(style, global_source(*g, def, parent, default));
                        }
                    }
                }
                _ => {}
            }
        }

        motion.finish(style);
        finalize(style);
    }
}

/// Computed-value fix-ups: a border or outline with no style has no width.
fn finalize(s: &mut ComputedStyle) {
    let none = |b: BorderStyle| matches!(b, BorderStyle::None | BorderStyle::Hidden);
    if none(s.border_style.top) {
        s.border_width.top = 0.0;
    }
    if none(s.border_style.right) {
        s.border_width.right = 0.0;
    }
    if none(s.border_style.bottom) {
        s.border_width.bottom = 0.0;
    }
    if none(s.border_style.left) {
        s.border_width.left = 0.0;
    }
    if none(s.outline_style) {
        s.outline_width = 0.0;
    }
}

/// The setter of a deferred declaration for this environment; `None` when the
/// value is invalid at computed-value time (`var()` missing or result unparsable).
fn resolve(df: &Deferred, d: &Decl, env: &Env, custom: &HashMap<String, String>) -> Option<Parsed> {
    if df.has_var {
        let text = substitute(&d.text, &mut |n| custom.get(n).cloned())?;
        df.parse(&text, env)
    } else {
        df.parse(&d.text, env)
    }
}

impl DeclarationBlock {
    pub fn is_empty(&self) -> bool {
        self.decls.is_empty()
    }

    /// `(property, value text, !important)` in source order, for inspectors.
    pub fn to_pairs(&self) -> Vec<(String, String, bool)> {
        self.decls
            .iter()
            .map(|d| (d.name.to_string(), d.text.to_string(), d.important))
            .collect()
    }
}

/// Parses a `style=""` attribute.
pub fn parse_inline(css: &str) -> DeclarationBlock {
    DeclarationBlock {
        decls: Arc::new(parse_declaration_list(css)),
    }
}
