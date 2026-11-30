//! `calc()` expressions that compare lengths with different percentage parts,
//! such as `min(100%, 600px)`. Which side wins depends on the percentage basis,
//! known only during layout, so the expression is kept and resolved there.
//!
//! Expressions are interned: `CalcId` is a small `Copy` handle, so
//! `LengthPct` stays `Copy`. The table only grows by distinct expressions
//! (after `var()`, `em`, `rem` and viewport units are resolved), like an
//! interned-string table.

use std::collections::HashMap;
use std::fmt::Write;
use std::hash::{Hash, Hasher};
use std::sync::{LazyLock, RwLock};

/// A deferred `calc()` expression. `resolve(basis)` gives its value in px.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CalcId(u32);

impl CalcId {
    /// The value in px when a percentage means `pct · basis`.
    pub fn resolve(self, basis: f32) -> f32 {
        let table = TABLE.read().unwrap_or_else(|e| e.into_inner());
        table.exprs[self.0 as usize].eval(basis)
    }

    /// The expression as CSS text (`min(100%, 600px)`).
    pub fn to_css(self) -> String {
        let table = TABLE.read().unwrap_or_else(|e| e.into_inner());
        let mut out = String::new();
        table.exprs[self.0 as usize].write_css(&mut out, true);
        out
    }

    pub(crate) fn intern(e: Expr) -> CalcId {
        if let Some(&id) = TABLE.read().unwrap_or_else(|e| e.into_inner()).ids.get(&e) {
            return CalcId(id);
        }
        let mut table = TABLE.write().unwrap_or_else(|e| e.into_inner());
        if let Some(&id) = table.ids.get(&e) {
            return CalcId(id);
        }
        let id = u32::try_from(table.exprs.len()).expect("fewer than 2^32 calc expressions");
        table.exprs.push(e.clone());
        table.ids.insert(e, id);
        CalcId(id)
    }
}

#[derive(Default)]
struct Table {
    exprs: Vec<Expr>,
    ids: HashMap<Expr, u32>,
}

static TABLE: LazyLock<RwLock<Table>> = LazyLock::new(|| RwLock::new(Table::default()));

/// A `calc()` tree. `Lin` is `px + pct·basis`; everything else combines those.
#[derive(Clone, Debug)]
pub(crate) enum Expr {
    Lin { px: f32, pct: f32 },
    Sum(Vec<Expr>),
    Scale(Box<Expr>, f32),
    Min(Vec<Expr>),
    Max(Vec<Expr>),
}

impl Expr {
    fn eval(&self, basis: f32) -> f32 {
        match self {
            Expr::Lin { px, pct } => px + pct * basis,
            Expr::Sum(v) => v.iter().map(|e| e.eval(basis)).sum(),
            Expr::Scale(e, k) => e.eval(basis) * k,
            Expr::Min(v) => v
                .iter()
                .map(|e| e.eval(basis))
                .fold(f32::INFINITY, f32::min),
            Expr::Max(v) => v
                .iter()
                .map(|e| e.eval(basis))
                .fold(f32::NEG_INFINITY, f32::max),
        }
    }

    /// `min`/`max` of `a` and `b`, flattening nested lists of the same kind.
    pub(crate) fn pick(a: Expr, b: Expr, want_max: bool) -> Expr {
        let mut items = Vec::new();
        for e in [a, b] {
            match e {
                Expr::Max(v) if want_max => items.extend(v),
                Expr::Min(v) if !want_max => items.extend(v),
                other => items.push(other),
            }
        }
        if want_max {
            Expr::Max(items)
        } else {
            Expr::Min(items)
        }
    }

    pub(crate) fn sum(a: Expr, b: Expr) -> Expr {
        let mut items = Vec::new();
        for e in [a, b] {
            match e {
                Expr::Sum(v) => items.extend(v),
                other => items.push(other),
            }
        }
        Expr::Sum(items)
    }

    pub(crate) fn scale(self, k: f32) -> Expr {
        match self {
            Expr::Lin { px, pct } => Expr::Lin {
                px: px * k,
                pct: pct * k,
            },
            Expr::Scale(e, j) => Expr::Scale(e, j * k),
            other => Expr::Scale(Box::new(other), k),
        }
    }

    fn write_css(&self, out: &mut String, top: bool) {
        match self {
            Expr::Lin { px, pct } => match (*px == 0.0, *pct == 0.0) {
                (_, true) => {
                    let _ = write!(out, "{px}px");
                }
                (true, false) => {
                    let _ = write!(out, "{}%", pct * 100.0);
                }
                (false, false) => {
                    out.push_str(if top { "calc(" } else { "(" });
                    let _ = write!(
                        out,
                        "{px}px {} {}%",
                        if *pct < 0.0 { '-' } else { '+' },
                        pct.abs() * 100.0
                    );
                    out.push(')');
                }
            },
            Expr::Sum(v) => {
                out.push_str(if top { "calc(" } else { "(" });
                for (i, e) in v.iter().enumerate() {
                    match e {
                        Expr::Lin { px, pct } if i > 0 && *px <= 0.0 && *pct <= 0.0 => {
                            out.push_str(" - ");
                            Expr::Lin { px: -px, pct: -pct }.write_css(out, false);
                        }
                        _ => {
                            if i > 0 {
                                out.push_str(" + ");
                            }
                            e.write_css(out, false);
                        }
                    }
                }
                out.push(')');
            }
            Expr::Scale(e, k) => {
                out.push_str(if top { "calc(" } else { "(" });
                e.write_css(out, false);
                let _ = write!(out, " * {k})");
            }
            Expr::Min(v) | Expr::Max(v) => {
                out.push_str(if matches!(self, Expr::Min(_)) {
                    "min("
                } else {
                    "max("
                });
                for (i, e) in v.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    e.write_css(out, false);
                }
                out.push(')');
            }
        }
    }
}

// Interning compares floats by bit pattern: `-0.0` and `0.0` intern separately,
// which only costs one duplicate entry.
impl PartialEq for Expr {
    fn eq(&self, other: &Expr) -> bool {
        match (self, other) {
            (Expr::Lin { px: a, pct: b }, Expr::Lin { px: c, pct: d }) => {
                a.to_bits() == c.to_bits() && b.to_bits() == d.to_bits()
            }
            (Expr::Sum(a), Expr::Sum(b))
            | (Expr::Min(a), Expr::Min(b))
            | (Expr::Max(a), Expr::Max(b)) => a == b,
            (Expr::Scale(a, j), Expr::Scale(b, k)) => j.to_bits() == k.to_bits() && a == b,
            _ => false,
        }
    }
}

impl Eq for Expr {}

impl Hash for Expr {
    fn hash<H: Hasher>(&self, h: &mut H) {
        std::mem::discriminant(self).hash(h);
        match self {
            Expr::Lin { px, pct } => {
                px.to_bits().hash(h);
                pct.to_bits().hash(h);
            }
            Expr::Sum(v) | Expr::Min(v) | Expr::Max(v) => v.hash(h),
            Expr::Scale(e, k) => {
                e.hash(h);
                k.to_bits().hash(h);
            }
        }
    }
}
