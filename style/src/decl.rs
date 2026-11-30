//! Declarations: parsing `name: value [!important]` into typed setters,
//! the property registry, and `var()` substitution.

use std::cell::Cell;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::{LazyLock, Mutex};

use cssparser::{ParseError, Parser, ToCss, Token};

use crate::value::{Env, PResult, Parsed, PropDef};
use crate::{props_box, props_paint, props_text};

/// CSS-wide keywords.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Global {
    Inherit,
    Initial,
    /// `unset` and `revert` / `revert-layer`.
    Unset,
}

/// Values that make a deferred declaration's result differ between elements.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct EnvKey([u32; 11]);

impl EnvKey {
    pub fn of(env: &Env) -> EnvKey {
        let c = env.current;
        EnvKey([
            env.em.to_bits(),
            env.rem.to_bits(),
            env.vw.to_bits(),
            env.vh.to_bits(),
            env.theme as u32,
            env.parent_font_size.to_bits(),
            c.r.to_bits(),
            c.g.to_bits(),
            c.b.to_bits(),
            c.a.to_bits(),
            0,
        ])
    }
}

/// A declaration whose result depends on the element or on `var()`; re-parsed at
/// compute time. Without `var()` the last result is memoised per environment.
pub(crate) struct Deferred {
    pub def: &'static PropDef,
    pub has_var: bool,
    /// The probe parse produced a first-pass part.
    pub early: bool,
    /// The probe parse produced a second-pass part (always true with `var()`).
    pub rest: bool,
    memo: Mutex<Option<(EnvKey, Parsed)>>,
}

impl Deferred {
    /// Parses `text` (already `var()`-substituted when needed) under `env`.
    pub fn parse(&self, text: &str, env: &Env) -> Option<Parsed> {
        if !self.has_var {
            let key = EnvKey::of(env);
            if let Ok(memo) = self.memo.lock()
                && let Some((k, parsed)) = memo.as_ref()
                && *k == key
            {
                return Some(parsed.clone());
            }
            let parsed = parse_text(self.def, text, env).ok()?;
            if let Ok(mut memo) = self.memo.lock() {
                *memo = Some((key, parsed.clone()));
            }
            return Some(parsed);
        }
        parse_text(self.def, text, env).ok()
    }
}

fn parse_text(def: &PropDef, text: &str, env: &Env) -> PResult<Parsed> {
    let mut p = Parser::new(text);
    let parsed = (def.parse)(&mut p, env)?;
    p.expect_exhausted()?;
    Ok(parsed)
}

pub(crate) enum DeclKind {
    /// Context-free: the setter is final.
    Typed(Parsed),
    Deferred(Deferred),
    /// `--name: value`; the property name and text are in the `Decl`.
    Custom,
    Global(Global, &'static PropDef),
    /// `all: <global>`.
    AllGlobal(Global),
}

pub(crate) struct Decl {
    /// Property name as written (lower-case, except custom properties).
    pub name: Box<str>,
    /// Value text, trimmed, without `!important`.
    pub text: Box<str>,
    pub important: bool,
    pub kind: DeclKind,
}

impl std::fmt::Debug for Decl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}: {}{}",
            self.name,
            self.text,
            if self.important { " !important" } else { "" }
        )
    }
}

static REGISTRY: LazyLock<HashMap<&'static str, &'static PropDef>> = LazyLock::new(|| {
    let mut m = HashMap::new();
    for def in props_box::PROPS
        .iter()
        .chain(props_paint::PROPS)
        .chain(props_text::PROPS)
    {
        m.insert(def.name, def);
    }
    m
});

fn registry() -> &'static HashMap<&'static str, &'static PropDef> {
    &REGISTRY
}

/// Every known property (for `all`).
pub(crate) fn all_defs() -> impl Iterator<Item = &'static PropDef> {
    registry().values().copied()
}

pub(crate) fn lookup(name: &str) -> Option<&'static PropDef> {
    registry().get(name).copied()
}

/// Consumes every remaining token (descending into blocks); reports `var(` use.
fn scan_rest(p: &mut Parser<'_>, has_var: &mut bool) {
    while let Ok(t) = p.next_including_whitespace_and_comments() {
        let (is_var, opens) = match t {
            Token::Function(name) => (name.eq_ignore_ascii_case("var"), true),
            Token::ParenthesisBlock | Token::SquareBracketBlock | Token::CurlyBracketBlock => {
                (false, true)
            }
            _ => (false, false),
        };
        if is_var {
            *has_var = true;
        }
        if opens {
            let _: Result<(), ParseError<()>> = p.parse_nested_block(|p| {
                scan_rest(p, has_var);
                Ok(())
            });
        }
    }
}

/// Splits a declaration value into trimmed text, the `!important` flag and
/// whether it uses `var()`. Consumes the whole (delimited) parser.
pub(crate) fn scan_value(p: &mut Parser<'_>) -> (String, bool, bool) {
    p.skip_whitespace();
    let start = p.position();
    let mut has_var = false;
    let end;
    let mut important = false;
    loop {
        let before = p.position();
        let tok = match p.next_including_whitespace_and_comments() {
            Ok(t) => t.clone(),
            Err(_) => {
                end = p.position();
                break;
            }
        };
        match tok {
            Token::Delim('!') => {
                let ok = p.try_parse(|p| {
                    p.expect_ident_matching("important")?;
                    p.expect_exhausted()
                });
                if ok.is_ok() {
                    important = true;
                    end = before;
                    break;
                }
            }
            Token::Function(name) => {
                if name.eq_ignore_ascii_case("var") {
                    has_var = true;
                }
                let _: Result<(), ParseError<()>> = p.parse_nested_block(|p| {
                    scan_rest(p, &mut has_var);
                    Ok(())
                });
            }
            Token::ParenthesisBlock | Token::SquareBracketBlock | Token::CurlyBracketBlock => {
                let _: Result<(), ParseError<()>> = p.parse_nested_block(|p| {
                    scan_rest(p, &mut has_var);
                    Ok(())
                });
            }
            _ => {}
        }
    }
    let text = p.slice(start..end).trim().to_string();
    (text, important, has_var)
}

fn global_keyword(text: &str) -> Option<Global> {
    match text.to_ascii_lowercase().as_str() {
        "inherit" => Some(Global::Inherit),
        "initial" => Some(Global::Initial),
        "unset" | "revert" | "revert-layer" => Some(Global::Unset),
        _ => None,
    }
}

/// Builds a declaration from its name and scanned value.
pub(crate) fn build_decl(
    name: &str,
    text: String,
    important: bool,
    has_var: bool,
) -> Result<Decl, String> {
    if name.starts_with("--") {
        return Ok(Decl {
            name: name.into(),
            text: text.into(),
            important,
            kind: DeclKind::Custom,
        });
    }
    let lname = name.to_ascii_lowercase();
    if text.is_empty() {
        return Err(format!("empty value for `{lname}`"));
    }
    if lname == "all" {
        return match global_keyword(&text) {
            Some(g) => Ok(Decl {
                name: lname.into(),
                text: text.into(),
                important,
                kind: DeclKind::AllGlobal(g),
            }),
            None => Err("`all` only accepts inherit, initial, unset or revert".into()),
        };
    }
    let Some(def) = lookup(&lname) else {
        return Err(format!("unknown property `{lname}`"));
    };
    if let Some(g) = global_keyword(&text) {
        return Ok(Decl {
            name: lname.into(),
            text: text.into(),
            important,
            kind: DeclKind::Global(g, def),
        });
    }
    if has_var {
        let d = Deferred {
            def,
            has_var: true,
            early: def.copy_early.is_some(),
            rest: def.copy.is_some(),
            memo: Mutex::new(None),
        };
        return Ok(Decl {
            name: lname.into(),
            text: text.into(),
            important,
            kind: DeclKind::Deferred(d),
        });
    }
    let dep = Cell::new(false);
    let env = Env::probe(&dep);
    let parsed = parse_text(def, &text, &env)
        .map_err(|_| format!("invalid value `{text}` for `{lname}`"))?;
    let kind = if dep.get() {
        DeclKind::Deferred(Deferred {
            def,
            has_var: false,
            early: parsed.early.is_some(),
            rest: parsed.rest.is_some(),
            memo: Mutex::new(None),
        })
    } else {
        DeclKind::Typed(parsed)
    };
    Ok(Decl {
        name: lname.into(),
        text: text.into(),
        important,
        kind,
    })
}

/// Parses one declaration value from a delimited parser (name already consumed).
pub(crate) fn parse_declaration(name: &str, p: &mut Parser<'_>) -> Result<Decl, String> {
    let (text, important, has_var) = scan_value(p);
    build_decl(name, text, important, has_var)
}

// ---------------------------------------------------------------------------
// var() substitution

fn subst_tokens(
    p: &mut Parser<'_>,
    lookup: &mut dyn FnMut(&str) -> Option<String>,
    out: &mut String,
    depth: u32,
) -> Option<()> {
    if depth > 24 {
        return None;
    }
    loop {
        let tok = match p.next_including_whitespace_and_comments() {
            Ok(t) => t.clone(),
            Err(_) => return Some(()),
        };
        match &tok {
            Token::Comment(_) => {}
            Token::Function(name) if name.eq_ignore_ascii_case("var") => {
                let (vname, fallback) = p
                    .parse_nested_block(|p| {
                        p.skip_whitespace();
                        let n = p.expect_ident()?.to_string();
                        let fb = if p.try_parse(|p| p.expect_comma()).is_ok() {
                            let start = p.position();
                            while p.next_including_whitespace_and_comments().is_ok() {}
                            Some(p.slice_from(start).to_string())
                        } else {
                            None
                        };
                        Ok::<_, ParseError<()>>((n, fb))
                    })
                    .ok()?;
                if let Some(v) = lookup(&vname) {
                    out.push_str(&v);
                } else if let Some(fb) = fallback {
                    let mut fp = Parser::new(&fb);
                    subst_tokens(&mut fp, lookup, out, depth + 1)?;
                } else {
                    return None;
                }
            }
            Token::Function(name) => {
                let _ = write!(out, "{}(", name.as_ref());
                p.parse_nested_block(|p| {
                    subst_tokens(p, lookup, out, depth + 1)
                        .ok_or_else(ParseError::<()>::unexpected_token)
                })
                .ok()?;
                out.push(')');
            }
            Token::ParenthesisBlock => {
                out.push('(');
                p.parse_nested_block(|p| {
                    subst_tokens(p, lookup, out, depth + 1)
                        .ok_or_else(ParseError::<()>::unexpected_token)
                })
                .ok()?;
                out.push(')');
            }
            Token::SquareBracketBlock => {
                out.push('[');
                p.parse_nested_block(|p| {
                    subst_tokens(p, lookup, out, depth + 1)
                        .ok_or_else(ParseError::<()>::unexpected_token)
                })
                .ok()?;
                out.push(']');
            }
            Token::CurlyBracketBlock => {
                out.push('{');
                p.parse_nested_block(|p| {
                    subst_tokens(p, lookup, out, depth + 1)
                        .ok_or_else(ParseError::<()>::unexpected_token)
                })
                .ok()?;
                out.push('}');
            }
            t => {
                let _ = t.to_css(out);
            }
        }
    }
}

/// Replaces every `var(--x, fallback)` in `text`; `None` when a variable is
/// missing without fallback (invalid at computed-value time).
pub(crate) fn substitute(
    text: &str,
    lookup: &mut dyn FnMut(&str) -> Option<String>,
) -> Option<String> {
    if !text.contains("var(")
        && !text.contains("VAR(")
        && !text.to_ascii_lowercase().contains("var(")
    {
        return Some(text.to_string());
    }
    let mut out = String::with_capacity(text.len() + 16);
    let mut p = Parser::new(text);
    subst_tokens(&mut p, lookup, &mut out, 0)?;
    Some(out.trim().to_string())
}

/// Resolves an element's own custom properties on top of the inherited ones.
pub(crate) struct CustomResolver<'a> {
    own: HashMap<&'a str, &'a str>,
    parent: &'a HashMap<String, String>,
    done: HashMap<&'a str, Option<String>>,
    stack: Vec<&'a str>,
}

impl<'a> CustomResolver<'a> {
    pub fn new(own: HashMap<&'a str, &'a str>, parent: &'a HashMap<String, String>) -> Self {
        CustomResolver {
            own,
            parent,
            done: HashMap::new(),
            stack: Vec::new(),
        }
    }

    pub fn get(&mut self, name: &str) -> Option<String> {
        let Some((&key, &raw)) = self.own.get_key_value(name) else {
            return self.parent.get(name).cloned();
        };
        if let Some(r) = self.done.get(key) {
            return r.clone();
        }
        if self.stack.contains(&key) {
            return None;
        }
        self.stack.push(key);
        let raw = raw.trim();
        let result = match global_keyword(raw) {
            Some(Global::Initial) => None,
            Some(_) => self.parent.get(key).cloned(),
            None => substitute(raw, &mut |n| self.get(n)),
        };
        self.stack.pop();
        self.done.insert(key, result.clone());
        result
    }

    /// Final map: the inherited properties overlaid with the resolved own ones.
    /// Own properties that are invalid or `initial` are removed.
    pub fn finish(mut self) -> HashMap<String, String> {
        let mut map = self.parent.clone();
        let names: Vec<&str> = self.own.keys().copied().collect();
        for n in names {
            match self.get(n) {
                Some(v) => {
                    map.insert(n.to_string(), v);
                }
                None => {
                    if matches!(
                        self.own.get(n).and_then(|r| global_keyword(r.trim())),
                        Some(Global::Initial)
                    ) {
                        map.remove(n);
                    }
                }
            }
        }
        map
    }
}
