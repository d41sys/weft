//! Selector parsing and matching.
//!
//! A complex selector is compiled into a flat list of compounds stored left to
//! right; every compound remembers the combinator that joins it to the compound
//! on its left. Matching starts at the rightmost compound and walks left, so a
//! miss on the subject is rejected without touching ancestors. Nothing is
//! allocated while matching.

use cssparser::{ParseError, Parser, Token, parse_nth};
use smallvec::SmallVec;

use crate::{ElementState, PseudoElement, StyleElement};

type Specificity = (u32, u32, u32);
type PResult<T> = Result<T, ParseError<String>>;

fn fail<T>(msg: impl Into<String>) -> PResult<T> {
    Err(ParseError::custom(msg.into()))
}

fn add(total: &mut Specificity, other: Specificity) {
    total.0 += other.0;
    total.1 += other.1;
    total.2 += other.2;
}

/// Comma-separated list of complex selectors.
#[derive(Clone, Debug)]
pub(crate) struct SelectorSet {
    pub selectors: Vec<Selector>,
}

/// One complex selector in compiled form.
#[derive(Clone, Debug)]
pub(crate) struct Selector {
    /// Left to right. `compounds[i].comb` joins `compounds[i - 1]` and `compounds[i]`;
    /// for `compounds[0]` it is the leading combinator of a relative selector
    /// (`Descendant` otherwise).
    compounds: Box<[Compound]>,
    pub specificity: Specificity,
    pub pseudo: Option<PseudoElement>,
}

/// Index key of a selector's rightmost compound.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum BucketKey {
    Id(Box<str>),
    Class(Box<str>),
    Tag(Box<str>),
    Universal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Combinator {
    Descendant,
    Child,
    NextSibling,
    LaterSibling,
}

#[derive(Clone, Debug)]
struct Compound {
    comb: Combinator,
    /// Empty for a bare `*`.
    parts: SmallVec<[Component; 3]>,
}

#[derive(Clone, Debug)]
enum Component {
    Tag(Box<str>),
    Id(Box<str>),
    Class(Box<str>),
    Attr(Box<AttrSel>),
    State(ElementState),
    Enabled,
    Root,
    Empty,
    Nth(Box<Nth>),
    /// `:is()`, `:where()` and `&` (specificity differs only at parse time).
    Is(SelectorSet),
    Not(SelectorSet),
    /// Relative selectors; `compounds[0].comb` is the leading combinator.
    Has(Box<[Selector]>),
}

#[derive(Clone, Copy, Debug)]
enum AttrOp {
    Exists,
    Eq,
    Includes,
    Dash,
    Prefix,
    Suffix,
    Substr,
}

#[derive(Clone, Debug)]
struct AttrSel {
    /// Lower-cased.
    name: Box<str>,
    op: AttrOp,
    value: Box<str>,
    /// ASCII case-insensitive value comparison (`i` flag).
    ci: bool,
}

/// `An+B` over siblings, optionally counting only matches of a selector or of the same type.
#[derive(Clone, Debug)]
struct Nth {
    a: i32,
    b: i32,
    last: bool,
    of_type: bool,
    of: Option<SelectorSet>,
}

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

impl SelectorSet {
    /// Parses a selector list from `p` up to its end. With `nest = Some(parent)`
    /// the list is inside a style rule: `&` stands for `:is(parent)` and a
    /// selector without `&` is relative (`.b` = `& .b`, `> .b` = `& > .b`).
    /// A top-level `&` behaves like `:root`.
    pub(crate) fn parse(
        p: &mut Parser<'_>,
        nest: Option<&SelectorSet>,
    ) -> Result<SelectorSet, String> {
        let mut cx = Cx {
            nest,
            saw_amp: false,
            in_has: false,
        };
        parse_list(p, &mut cx, Mode::Top).map_err(|e| e.to_string())
    }

    /// Parses a whole string as a top-level selector list.
    pub(crate) fn parse_str(text: &str) -> Result<SelectorSet, String> {
        let mut p = Parser::new(text);
        SelectorSet::parse(&mut p, None)
    }

    /// True when any selector without a pseudo-element matches `el`.
    pub(crate) fn matches<E: StyleElement>(&self, el: &E) -> bool {
        self.selectors
            .iter()
            .any(|s| s.pseudo.is_none() && s.matches(el))
    }

    /// Union of every `ElementState` bit any selector reads.
    pub(crate) fn state_mask(&self) -> u16 {
        self.selectors.iter().fold(0, |m, s| m | s.state_mask())
    }

    fn max_specificity(&self) -> Specificity {
        self.selectors
            .iter()
            .map(|s| s.specificity)
            .max()
            .unwrap_or((0, 0, 0))
    }

    /// Whether any selector matches `el`, ignoring pseudo-elements.
    fn any<E: StyleElement>(&self, el: E) -> bool {
        self.selectors.iter().any(|s| s.matches_el(el))
    }
}

impl Selector {
    /// Matches the subject compound and its ancestors/siblings. The pseudo-element
    /// is ignored; callers filter on `self.pseudo`.
    pub(crate) fn matches<E: StyleElement>(&self, el: &E) -> bool {
        self.matches_el(*el)
    }

    /// Index key of the rightmost compound: `#id`, else the first `.class`, else
    /// the type name, else `Universal`. Simple selectors inside `:is()`/`:not()`
    /// and friends are not used.
    pub(crate) fn bucket_key(&self) -> BucketKey {
        let Some(last) = self.compounds.last() else {
            return BucketKey::Universal;
        };
        let mut class = None;
        let mut tag = None;
        for part in &last.parts {
            match part {
                Component::Id(id) => return BucketKey::Id(id.clone()),
                Component::Class(c) if class.is_none() => class = Some(c),
                Component::Tag(t) if tag.is_none() => tag = Some(t),
                _ => {}
            }
        }
        match (class, tag) {
            (Some(c), _) => BucketKey::Class(c.clone()),
            (None, Some(t)) => BucketKey::Tag(t.clone()),
            (None, None) => BucketKey::Universal,
        }
    }

    /// Union of every `ElementState` bit this selector reads.
    pub(crate) fn state_mask(&self) -> u16 {
        self.compounds
            .iter()
            .flat_map(|c| c.parts.iter())
            .fold(0, |m, part| m | part.state_mask())
    }

    fn matches_el<E: StyleElement>(&self, el: E) -> bool {
        match self.compounds.len().checked_sub(1) {
            Some(last) => {
                compound_matches(&self.compounds[last], el) && match_left(&self.compounds, last, el)
            }
            None => false,
        }
    }
}

// ---------------------------------------------------------------------------
// Matching
// ---------------------------------------------------------------------------

fn compound_matches<E: StyleElement>(c: &Compound, el: E) -> bool {
    c.parts.iter().all(|part| part.matches(el))
}

/// `el` already matches `comps[i]`; checks the compounds to its left.
fn match_left<E: StyleElement>(comps: &[Compound], i: usize, el: E) -> bool {
    if i == 0 {
        return true;
    }
    let left = &comps[i - 1];
    match comps[i].comb {
        Combinator::Child => match el.parent_element() {
            Some(p) => compound_matches(left, p) && match_left(comps, i - 1, p),
            None => false,
        },
        Combinator::Descendant => {
            let mut anc = el.parent_element();
            while let Some(p) = anc {
                if compound_matches(left, p) && match_left(comps, i - 1, p) {
                    return true;
                }
                anc = p.parent_element();
            }
            false
        }
        Combinator::NextSibling => match el.prev_sibling_element() {
            Some(s) => compound_matches(left, s) && match_left(comps, i - 1, s),
            None => false,
        },
        Combinator::LaterSibling => {
            let mut sib = el.prev_sibling_element();
            while let Some(s) = sib {
                if compound_matches(left, s) && match_left(comps, i - 1, s) {
                    return true;
                }
                sib = s.prev_sibling_element();
            }
            false
        }
    }
}

/// Walks the elements reachable from `root` through one combinator, in document order.
struct Walk<E> {
    kind: Combinator,
    root: E,
    last: Option<E>,
    /// Descendant walk only: levels below `root` that `last` sits at, minus one.
    depth: u32,
}

impl<E: StyleElement> Walk<E> {
    fn new(root: E, kind: Combinator) -> Walk<E> {
        Walk {
            kind,
            root,
            last: None,
            depth: 0,
        }
    }

    fn advance(&mut self) -> Option<E> {
        let next = match self.last {
            None => match self.kind {
                Combinator::Descendant | Combinator::Child => self.root.first_child_element(),
                Combinator::NextSibling | Combinator::LaterSibling => {
                    self.root.next_sibling_element()
                }
            },
            Some(cur) => match self.kind {
                Combinator::Child | Combinator::LaterSibling => cur.next_sibling_element(),
                Combinator::NextSibling => None,
                Combinator::Descendant => match cur.first_child_element() {
                    Some(child) => {
                        self.depth += 1;
                        Some(child)
                    }
                    None => {
                        let mut n = cur;
                        loop {
                            if let Some(s) = n.next_sibling_element() {
                                break Some(s);
                            }
                            if self.depth == 0 {
                                break None;
                            }
                            self.depth -= 1;
                            match n.parent_element() {
                                Some(p) => n = p,
                                None => break None,
                            }
                        }
                    }
                },
            },
        };
        self.last = next;
        next
    }
}

/// Forward match of a relative selector: finds elements reachable from `from`
/// that match `comps[0]` through its leading combinator, then the rest of the chain.
fn chain_matches<E: StyleElement>(comps: &[Compound], from: E) -> bool {
    let Some((first, rest)) = comps.split_first() else {
        return true;
    };
    let mut walk = Walk::new(from, first.comb);
    while let Some(c) = walk.advance() {
        if compound_matches(first, c) && chain_matches(rest, c) {
            return true;
        }
    }
    false
}

impl Component {
    fn matches<E: StyleElement>(&self, el: E) -> bool {
        match self {
            Component::Tag(t) => el.local_name() == &**t,
            Component::Id(i) => el.id() == Some(&**i),
            Component::Class(c) => el.has_class(c),
            Component::Attr(a) => a.matches(el),
            Component::State(s) => el.state().contains(*s),
            Component::Enabled => {
                !el.state().contains(ElementState::DISABLED)
                    && matches!(el.local_name(), "button" | "input" | "select" | "textarea")
            }
            Component::Root => el.parent_element().is_none(),
            Component::Empty => !el.has_children(),
            Component::Nth(n) => n.matches(el),
            Component::Is(set) => set.any(el),
            Component::Not(set) => !set.any(el),
            Component::Has(rels) => rels.iter().any(|r| chain_matches(&r.compounds, el)),
        }
    }

    fn state_mask(&self) -> u16 {
        match self {
            Component::State(s) => s.0,
            Component::Enabled => ElementState::DISABLED.0,
            Component::Nth(n) => n.of.as_ref().map_or(0, SelectorSet::state_mask),
            Component::Is(set) | Component::Not(set) => set.state_mask(),
            Component::Has(rels) => rels.iter().fold(0, |m, s| m | s.state_mask()),
            Component::Tag(_)
            | Component::Id(_)
            | Component::Class(_)
            | Component::Attr(_)
            | Component::Root
            | Component::Empty => 0,
        }
    }
}

impl AttrSel {
    fn matches<E: StyleElement>(&self, el: E) -> bool {
        let Some(actual) = el.attr(&self.name) else {
            return false;
        };
        let (v, w) = (actual.as_bytes(), self.value.as_bytes());
        let eq = |a: &[u8], b: &[u8]| {
            if self.ci {
                a.eq_ignore_ascii_case(b)
            } else {
                a == b
            }
        };
        match self.op {
            AttrOp::Exists => true,
            AttrOp::Eq => eq(v, w),
            AttrOp::Includes => {
                !w.is_empty()
                    && !w.iter().any(u8::is_ascii_whitespace)
                    && v.split(u8::is_ascii_whitespace).any(|token| eq(token, w))
            }
            AttrOp::Dash => {
                eq(v, w) || (v.len() > w.len() && v[w.len()] == b'-' && eq(&v[..w.len()], w))
            }
            AttrOp::Prefix => !w.is_empty() && v.len() >= w.len() && eq(&v[..w.len()], w),
            AttrOp::Suffix => !w.is_empty() && v.len() >= w.len() && eq(&v[v.len() - w.len()..], w),
            AttrOp::Substr => !w.is_empty() && v.windows(w.len()).any(|win| eq(win, w)),
        }
    }
}

impl Nth {
    fn matches<E: StyleElement>(&self, el: E) -> bool {
        if let Some(of) = &self.of
            && !of.any(el)
        {
            return false;
        }
        let (a, b) = (i64::from(self.a), i64::from(self.b));
        // With a <= 0 every solution is <= b, so counting can stop once the index passes it.
        let cap = if a <= 0 { b } else { i64::MAX };
        if cap < 1 {
            return false;
        }
        let mut idx = 1i64;
        let mut cur = self.step(el);
        while let Some(s) = cur {
            if self.counts(s, el) {
                idx += 1;
                if idx > cap {
                    return false;
                }
            }
            cur = self.step(s);
        }
        if a == 0 {
            return idx == b;
        }
        let d = idx - b;
        d % a == 0 && d / a >= 0
    }

    fn step<E: StyleElement>(&self, el: E) -> Option<E> {
        if self.last {
            el.next_sibling_element()
        } else {
            el.prev_sibling_element()
        }
    }

    /// Whether sibling `s` is counted in the position of `el`.
    fn counts<E: StyleElement>(&self, s: E, el: E) -> bool {
        if self.of_type {
            s.local_name() == el.local_name()
        } else if let Some(of) = &self.of {
            of.any(s)
        } else {
            true
        }
    }
}

// ---------------------------------------------------------------------------
// Parsing
// ---------------------------------------------------------------------------

struct Cx<'a> {
    nest: Option<&'a SelectorSet>,
    /// A `&` was seen in the complex selector being parsed (including inside its functions).
    saw_amp: bool,
    in_has: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// An item of the rule's own selector list: pseudo-elements, and implicit
    /// relative nesting when inside a style rule.
    Top,
    /// Argument of `:is/:where/:not/:nth-child(of)`: no pseudo-elements, no leading combinator.
    Inner,
    /// Argument of `:has()`: leading combinator allowed, no pseudo-elements.
    Relative,
}

/// `parse_nested_block` with the error type pinned.
fn nested<'i, T>(p: &mut Parser<'i>, f: impl FnOnce(&mut Parser<'i>) -> PResult<T>) -> PResult<T> {
    p.parse_nested_block(f)
}

fn parse_list(p: &mut Parser<'_>, cx: &mut Cx<'_>, mode: Mode) -> PResult<SelectorSet> {
    let selectors = p.parse_comma_separated(|p| parse_complex(p, cx, mode))?;
    Ok(SelectorSet { selectors })
}

/// `:is()`/`:where()` arguments: invalid selectors are dropped.
fn parse_list_forgiving(p: &mut Parser<'_>, cx: &mut Cx<'_>) -> SelectorSet {
    let selectors = p.parse_comma_separated_ignoring_errors(|p| parse_complex(p, cx, Mode::Inner));
    SelectorSet { selectors }
}

fn combinator_token(t: &Token<'_>) -> Option<Combinator> {
    match t {
        Token::Delim('>') => Some(Combinator::Child),
        Token::Delim('+') => Some(Combinator::NextSibling),
        Token::Delim('~') => Some(Combinator::LaterSibling),
        _ => None,
    }
}

fn parse_complex(p: &mut Parser<'_>, cx: &mut Cx<'_>, mode: Mode) -> PResult<Selector> {
    let outer_amp = std::mem::replace(&mut cx.saw_amp, false);
    let parsed = parse_chain(p, cx, mode);
    let saw_amp = cx.saw_amp;
    cx.saw_amp = outer_amp || saw_amp;
    let (mut compounds, mut specificity, mut pseudo, leading) = parsed?;

    if mode == Mode::Top
        && let Some(parent) = cx.nest
    {
        if leading.is_some() || !saw_amp {
            // Relative selector: implicit `& ` in front.
            let mut parts = SmallVec::new();
            parts.push(Component::Is(parent.clone()));
            compounds.insert(
                0,
                Compound {
                    comb: Combinator::Descendant,
                    parts,
                },
            );
            add(&mut specificity, parent.max_specificity());
        }
        if pseudo.is_none() {
            pseudo = parent.selectors.iter().find_map(|s| s.pseudo);
        }
    }

    Ok(Selector {
        compounds: compounds.into_boxed_slice(),
        specificity,
        pseudo,
    })
}

type Chain = (
    Vec<Compound>,
    Specificity,
    Option<PseudoElement>,
    Option<Combinator>,
);

fn parse_chain(p: &mut Parser<'_>, cx: &mut Cx<'_>, mode: Mode) -> PResult<Chain> {
    let mut specificity = (0, 0, 0);
    let mut pseudo = None;
    let mut compounds: Vec<Compound> = Vec::new();
    let mut comb = Combinator::Descendant;
    let mut leading = None;

    let allow_leading = mode == Mode::Relative || (mode == Mode::Top && cx.nest.is_some());
    p.skip_whitespace();
    let state = p.state();
    match p.next().ok().and_then(combinator_token) {
        Some(c) if allow_leading => {
            leading = Some(c);
            comb = c;
        }
        Some(_) => return fail("a selector cannot start with a combinator"),
        None => p.reset(&state),
    }

    loop {
        let mut parts = SmallVec::new();
        parse_compound(p, cx, mode, &mut parts, &mut specificity, &mut pseudo)?;
        compounds.push(Compound { comb, parts });

        if pseudo.is_some() {
            if !p.is_exhausted() {
                return fail("a pseudo-element must be last in a selector");
            }
            break;
        }

        let state = p.state();
        let had_space = matches!(p.next_including_whitespace(), Ok(Token::WhiteSpace(_)));
        p.reset(&state);
        p.skip_whitespace();
        let state = p.state();
        let found = match p.next() {
            Ok(t) => Some(combinator_token(t)),
            Err(_) => None,
        };
        match found {
            None => break,
            Some(Some(c)) => comb = c,
            Some(None) => {
                if !had_space {
                    return fail("unexpected token in selector");
                }
                p.reset(&state);
                comb = Combinator::Descendant;
            }
        }
    }
    Ok((compounds, specificity, pseudo, leading))
}

fn parse_compound(
    p: &mut Parser<'_>,
    cx: &mut Cx<'_>,
    mode: Mode,
    parts: &mut SmallVec<[Component; 3]>,
    specificity: &mut Specificity,
    pseudo: &mut Option<PseudoElement>,
) -> PResult<()> {
    p.skip_whitespace();
    let mut any = false;
    loop {
        let state = p.state();
        let tok = match p.next_including_whitespace() {
            Ok(t) => t.clone(),
            Err(_) => break,
        };
        match tok {
            Token::Ident(name) => {
                if any {
                    return fail("a type selector must come first in a compound selector");
                }
                parts.push(Component::Tag(name.to_ascii_lowercase().into_boxed_str()));
                specificity.2 += 1;
            }
            Token::Delim('*') => {
                if any {
                    return fail("`*` must come first in a compound selector");
                }
            }
            Token::Delim('|') => return fail("namespace selectors are not supported"),
            Token::Delim('&') => {
                cx.saw_amp = true;
                match cx.nest {
                    Some(parent) => {
                        add(specificity, parent.max_specificity());
                        parts.push(Component::Is(parent.clone()));
                    }
                    None => {
                        specificity.1 += 1;
                        parts.push(Component::Root);
                    }
                }
            }
            Token::Delim('.') => match p.next_including_whitespace()?.clone() {
                Token::Ident(class) => {
                    parts.push(Component::Class(Box::from(&*class)));
                    specificity.1 += 1;
                }
                _ => return fail("expected a class name after `.`"),
            },
            Token::IDHash(id) => {
                parts.push(Component::Id(Box::from(&*id)));
                specificity.0 += 1;
            }
            Token::Hash(_) => return fail("invalid id selector"),
            Token::SquareBracketBlock => {
                let attr = nested(p, parse_attr)?;
                parts.push(Component::Attr(Box::new(attr)));
                specificity.1 += 1;
            }
            Token::Colon => parse_pseudo(p, cx, mode, parts, specificity, pseudo)?,
            _ => {
                p.reset(&state);
                break;
            }
        }
        any = true;
        if pseudo.is_some() {
            break;
        }
    }
    if any {
        Ok(())
    } else {
        fail("expected a selector")
    }
}

/// Body of `[...]`.
fn parse_attr(p: &mut Parser<'_>) -> PResult<AttrSel> {
    let name: Box<str> = match p.next()?.clone() {
        Token::Ident(n) => n.to_ascii_lowercase().into_boxed_str(),
        _ => return fail("expected an attribute name"),
    };
    let op = match p.next() {
        Err(_) => {
            return Ok(AttrSel {
                name,
                op: AttrOp::Exists,
                value: Box::from(""),
                ci: false,
            });
        }
        Ok(Token::Delim('=')) => AttrOp::Eq,
        Ok(Token::IncludeMatch) => AttrOp::Includes,
        Ok(Token::DashMatch) => AttrOp::Dash,
        Ok(Token::PrefixMatch) => AttrOp::Prefix,
        Ok(Token::SuffixMatch) => AttrOp::Suffix,
        Ok(Token::SubstringMatch) => AttrOp::Substr,
        Ok(Token::Delim('|')) => return fail("namespace selectors are not supported"),
        Ok(_) => return fail("invalid attribute selector operator"),
    };
    let value: Box<str> = match p.next()?.clone() {
        Token::Ident(v) | Token::QuotedString(v) => Box::from(&*v),
        _ => return fail("expected an attribute value"),
    };
    let ci = match p.next() {
        Err(_) => false,
        Ok(Token::Ident(f)) if f.eq_ignore_ascii_case("i") => true,
        Ok(Token::Ident(f)) if f.eq_ignore_ascii_case("s") => false,
        Ok(_) => return fail("invalid attribute selector flag"),
    };
    p.expect_exhausted()?;
    Ok(AttrSel {
        name,
        op,
        value,
        ci,
    })
}

fn pseudo_element(
    name: &str,
    mode: Mode,
    pseudo: &mut Option<PseudoElement>,
    specificity: &mut Specificity,
) -> PResult<()> {
    let pe = match name {
        "before" => PseudoElement::Before,
        "after" => PseudoElement::After,
        "placeholder" => PseudoElement::Placeholder,
        "selection" => PseudoElement::Selection,
        _ => return fail(format!("unknown pseudo-element `::{name}`")),
    };
    if mode != Mode::Top {
        return fail("pseudo-elements are not allowed here");
    }
    if pseudo.is_some() {
        return fail("only one pseudo-element is allowed");
    }
    *pseudo = Some(pe);
    specificity.2 += 1;
    Ok(())
}

fn nth_component(a: i32, b: i32, last: bool, of_type: bool) -> Component {
    Component::Nth(Box::new(Nth {
        a,
        b,
        last,
        of_type,
        of: None,
    }))
}

/// Parses what follows a `:` (the colon is already consumed).
fn parse_pseudo(
    p: &mut Parser<'_>,
    cx: &mut Cx<'_>,
    mode: Mode,
    parts: &mut SmallVec<[Component; 3]>,
    specificity: &mut Specificity,
    pseudo: &mut Option<PseudoElement>,
) -> PResult<()> {
    match p.next_including_whitespace()?.clone() {
        Token::Colon => match p.next_including_whitespace()?.clone() {
            Token::Ident(name) => {
                pseudo_element(&name.to_ascii_lowercase(), mode, pseudo, specificity)
            }
            _ => fail("expected a pseudo-element name"),
        },
        Token::Ident(name) => {
            let lname = name.to_ascii_lowercase();
            match lname.as_str() {
                "hover" => parts.push(Component::State(ElementState::HOVER)),
                "active" => parts.push(Component::State(ElementState::ACTIVE)),
                "focus" => parts.push(Component::State(ElementState::FOCUS)),
                "focus-visible" => parts.push(Component::State(ElementState::FOCUS_VISIBLE)),
                "focus-within" => parts.push(Component::State(ElementState::FOCUS_WITHIN)),
                "disabled" => parts.push(Component::State(ElementState::DISABLED)),
                "checked" => parts.push(Component::State(ElementState::CHECKED)),
                "placeholder-shown" => {
                    parts.push(Component::State(ElementState::PLACEHOLDER_SHOWN))
                }
                "window-inactive" => parts.push(Component::State(ElementState::WINDOW_INACTIVE)),
                "enabled" => parts.push(Component::Enabled),
                "root" => parts.push(Component::Root),
                "empty" => parts.push(Component::Empty),
                "first-child" => parts.push(nth_component(0, 1, false, false)),
                "last-child" => parts.push(nth_component(0, 1, true, false)),
                "only-child" => {
                    parts.push(nth_component(0, 1, false, false));
                    parts.push(nth_component(0, 1, true, false));
                }
                "first-of-type" => parts.push(nth_component(0, 1, false, true)),
                "last-of-type" => parts.push(nth_component(0, 1, true, true)),
                "only-of-type" => {
                    parts.push(nth_component(0, 1, false, true));
                    parts.push(nth_component(0, 1, true, true));
                }
                // Legacy single-colon pseudo-elements.
                "before" | "after" => return pseudo_element(&lname, mode, pseudo, specificity),
                _ => return fail(format!("unknown pseudo-class `:{lname}`")),
            }
            specificity.1 += 1;
            Ok(())
        }
        Token::Function(name) => {
            let lname = name.to_ascii_lowercase();
            match lname.as_str() {
                "is" | "where" => {
                    let set = nested(p, |p| Ok(parse_list_forgiving(p, cx)))?;
                    if lname == "is" {
                        add(specificity, set.max_specificity());
                    }
                    parts.push(Component::Is(set));
                }
                "not" => {
                    let set = nested(p, |p| parse_list(p, cx, Mode::Inner))?;
                    add(specificity, set.max_specificity());
                    parts.push(Component::Not(set));
                }
                "has" => {
                    if cx.in_has {
                        return fail(":has() cannot be nested");
                    }
                    cx.in_has = true;
                    let set = nested(p, |p| parse_list(p, cx, Mode::Relative));
                    cx.in_has = false;
                    let set = set?;
                    add(specificity, set.max_specificity());
                    parts.push(Component::Has(set.selectors.into_boxed_slice()));
                }
                "nth-child" | "nth-last-child" | "nth-of-type" | "nth-last-of-type" => {
                    let last = lname.contains("last");
                    let of_type = lname.ends_with("of-type");
                    let nth = nested(p, |p| {
                        let (a, b) = parse_nth(p)?;
                        let of =
                            if !of_type && p.try_parse(|p| p.expect_ident_matching("of")).is_ok() {
                                Some(parse_list(p, cx, Mode::Inner)?)
                            } else {
                                p.expect_exhausted()?;
                                None
                            };
                        Ok(Nth {
                            a,
                            b,
                            last,
                            of_type,
                            of,
                        })
                    })?;
                    specificity.1 += 1;
                    if let Some(of) = &nth.of {
                        add(specificity, of.max_specificity());
                    }
                    parts.push(Component::Nth(Box::new(nth)));
                    return Ok(());
                }
                _ => return fail(format!("unknown pseudo-class `:{lname}()`")),
            }
            Ok(())
        }
        _ => fail("expected a pseudo-class name"),
    }
}
