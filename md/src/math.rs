//! Maths: a small subset of TeX, read and set with the text and the boxes the core has.
//!
//! `$$ ... $$` is a block of its own, typeset: fractions, scripts, roots, big operators with
//! their limits, delimiters that stretch, matrices and cases, Greek letters, operators and
//! relations. `$ ... $` is part of a line of text: it flows with the words round it and wraps
//! with them, so it is set in the line's own text, as letters, Unicode signs and (where Unicode
//! has them) raised and lowered digits and letters; a fraction or a root that no line of text can
//! hold is written in line, `a⁄b` and `√(a+b)`.
//!
//! The reader does not fail: an unclosed group is closed at the end, a stray `}` is skipped, a
//! command it does not know is shown as it was written, a script with nothing after it is empty.
//! So a formula that is still being written (see `repair`) is drawn each time it grows, without
//! errors that come and go. What it does refuse is a text longer than `MAX_LEN` bytes (a
//! formula that long is not one a reply has), which stays the text it was.
//!
//! The typesetting is made of elements. The core measures the width of every piece of text, so
//! nothing here needs a font: what the layout needs of its own is the heights, which it chooses
//! (every piece of text has a line height this module sets), and so where each box's baseline
//! is, and boxes are put together on their baselines: rows of boxes, columns for a fraction or
//! a script, a rule that stretches to the width of its column. Roots, delimiters and accents are
//! small vector pictures (`Icon`) drawn at the size of what they hold.

use std::collections::HashMap;

use weft::{
    Align, Color, Cx, Edges, El, Icon, Justify, Key, Role, Theme, col, el, icon, rich, row, span,
};

use crate::view::Ctx;

/// A formula longer than this is not read.
pub const MAX_LEN: usize = 6000;
/// Groups, scripts and fractions inside one another, deepest.
const MAX_DEPTH: usize = 14;
/// Pieces a formula is made of, most.
const MAX_NODES: usize = 3000;
/// Cells (`rows * columns`) a matrix or alignment holds, most.
const MAX_MATRIX_CELLS: usize = 512;
/// Work budget for inline rendering, preventing exponential expansion.
const MAX_INLINE_WORK: usize = 65_536;

// ---- What a formula is ----

/// How a piece sits between its neighbours, which says how much room is left round it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Class {
    Ord,
    /// A big operator (`∑`) or a function name (`sin`).
    Op,
    /// `+`, `×`: room on both sides.
    Bin,
    /// `=`, `≤`: more room on both sides.
    Rel,
    Open,
    Close,
    /// `,`: room after.
    Punct,
}

/// A delimiter that grows with what it holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Delim {
    None,
    Paren,
    Bracket,
    Brace,
    Bar,
    DoubleBar,
    Angle,
    Floor,
    Ceil,
}

/// How letters and digits are set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Face {
    /// Variables: slanted.
    Italic,
    Upright,
    Bold,
    /// `\mathbb`.
    Double,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Accent {
    Hat,
    Tilde,
    Vec,
    Dot,
    DoubleDot,
    Bar,
    Over,
    Under,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Node {
    /// Letters of a variable.
    Var(String),
    Num(String),
    /// A sign, and how it sits.
    Sym(String, Class),
    /// Words set as they are (`\text`, `\sin`, `\mathrm`), with whether limits go under them.
    Text(String, Face, Class, bool),
    /// `∑`, `∫`: a big operator, with whether its limits go above and below in a display.
    Big(&'static str, bool),
    Group(Vec<Node>),
    /// A group set in a face of its own.
    Styled(Face, Vec<Node>),
    Frac(Vec<Node>, Vec<Node>, bool),
    Script {
        base: Box<Node>,
        sup: Option<Vec<Node>>,
        sub: Option<Vec<Node>>,
    },
    Sqrt {
        index: Option<Vec<Node>>,
        body: Vec<Node>,
    },
    Matrix {
        rows: Vec<Vec<Vec<Node>>>,
        left: Delim,
        right: Delim,
        /// How the columns are aligned, repeating: `l`, `c` or `r`.
        align: &'static str,
    },
    LeftRight {
        left: Delim,
        right: Delim,
        body: Vec<Node>,
    },
    Accent(Accent, Vec<Node>),
    /// `\boxed{...}`: framed box around an expression.
    Boxed(Vec<Node>),
    /// `\color{name}{...}`: semantic or hex tinted sub-expression.
    Colored(String, Vec<Node>),
    /// `\tag{...}`: right-aligned equation tag in display mode.
    Tag(String),
    /// Room, in em.
    Space(f32),
    /// A command that is not known, as it was written.
    Raw(String),
}

// ---- Reading ----

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stop {
    /// To the end.
    End,
    /// To the `}` that closes a group.
    Brace,
    /// To the `]` that closes an optional argument.
    Bracket,
    /// To `\right`.
    Right,
    /// To the `&`, `\\` or `\end` that ends a cell of a matrix.
    Cell,
}

struct Reader {
    c: Vec<char>,
    i: usize,
    depth: usize,
    count: usize,
}

/// The symbols of TeX, by name: what they look like and how they sit.
fn symbol(name: &str) -> Option<(&'static str, Class)> {
    use Class::*;
    Some(match name {
        "pm" => ("±", Bin),
        "mp" => ("∓", Bin),
        "times" => ("×", Bin),
        "div" => ("÷", Bin),
        "cdot" => ("⋅", Bin),
        "ast" => ("∗", Bin),
        "star" => ("⋆", Bin),
        "circ" => ("∘", Bin),
        "bullet" => ("∙", Bin),
        "cup" => ("∪", Bin),
        "cap" => ("∩", Bin),
        "setminus" => ("∖", Bin),
        "oplus" => ("⊕", Bin),
        "ominus" => ("⊖", Bin),
        "otimes" => ("⊗", Bin),
        "odot" => ("⊙", Bin),
        "wedge" | "land" => ("∧", Bin),
        "vee" | "lor" => ("∨", Bin),
        "leq" | "le" => ("≤", Rel),
        "geq" | "ge" => ("≥", Rel),
        "neq" | "ne" => ("≠", Rel),
        "approx" => ("≈", Rel),
        "equiv" => ("≡", Rel),
        "sim" => ("∼", Rel),
        "simeq" => ("≃", Rel),
        "cong" => ("≅", Rel),
        "propto" => ("∝", Rel),
        "ll" => ("≪", Rel),
        "gg" => ("≫", Rel),
        "subset" => ("⊂", Rel),
        "supset" => ("⊃", Rel),
        "subseteq" => ("⊆", Rel),
        "supseteq" => ("⊇", Rel),
        "in" => ("∈", Rel),
        "notin" => ("∉", Rel),
        "ni" => ("∋", Rel),
        "to" | "rightarrow" => ("→", Rel),
        "leftarrow" | "gets" => ("←", Rel),
        "leftrightarrow" => ("↔", Rel),
        "Rightarrow" | "implies" => ("⇒", Rel),
        "Leftarrow" | "impliedby" => ("⇐", Rel),
        "Leftrightarrow" | "iff" => ("⇔", Rel),
        "mapsto" => ("↦", Rel),
        "longrightarrow" => ("⟶", Rel),
        "longleftarrow" => ("⟵", Rel),
        "uparrow" => ("↑", Rel),
        "downarrow" => ("↓", Rel),
        "perp" => ("⊥", Rel),
        "parallel" => ("∥", Rel),
        "mid" => ("∣", Rel),
        "vdash" => ("⊢", Rel),
        "models" => ("⊨", Rel),
        "prec" => ("≺", Rel),
        "succ" => ("≻", Rel),
        "asymp" => ("≍", Rel),
        "infty" => ("∞", Ord),
        "partial" => ("∂", Ord),
        "nabla" => ("∇", Ord),
        "emptyset" | "varnothing" => ("∅", Ord),
        "forall" => ("∀", Ord),
        "exists" => ("∃", Ord),
        "nexists" => ("∄", Ord),
        "neg" | "lnot" => ("¬", Ord),
        "angle" => ("∠", Ord),
        "triangle" => ("△", Ord),
        "hbar" => ("ℏ", Ord),
        "ell" => ("ℓ", Ord),
        "aleph" => ("ℵ", Ord),
        "Re" => ("ℜ", Ord),
        "Im" => ("ℑ", Ord),
        "wp" => ("℘", Ord),
        "prime" => ("′", Ord),
        "degree" => ("°", Ord),
        "ldots" | "dots" => ("…", Ord),
        "cdots" => ("⋯", Ord),
        "vdots" => ("⋮", Ord),
        "ddots" => ("⋱", Ord),
        "top" => ("⊤", Ord),
        "bot" => ("⊥", Ord),
        "square" => ("□", Ord),
        "lbrace" => ("{", Open),
        "rbrace" => ("}", Close),
        "langle" => ("⟨", Open),
        "rangle" => ("⟩", Close),
        "lfloor" => ("⌊", Open),
        "rfloor" => ("⌋", Close),
        "lceil" => ("⌈", Open),
        "rceil" => ("⌉", Close),
        "lvert" | "rvert" | "vert" => ("|", Ord),
        "lVert" | "rVert" | "Vert" => ("‖", Ord),
        _ => return None,
    })
}

/// The Greek letters, lower case (slanted like variables) and upper (upright).
fn greek(name: &str) -> Option<(&'static str, bool)> {
    Some(match name {
        "alpha" => ("α", true),
        "beta" => ("β", true),
        "gamma" => ("γ", true),
        "delta" => ("δ", true),
        "epsilon" => ("ϵ", true),
        "varepsilon" => ("ε", true),
        "zeta" => ("ζ", true),
        "eta" => ("η", true),
        "theta" => ("θ", true),
        "vartheta" => ("ϑ", true),
        "iota" => ("ι", true),
        "kappa" => ("κ", true),
        "lambda" => ("λ", true),
        "mu" => ("μ", true),
        "nu" => ("ν", true),
        "xi" => ("ξ", true),
        "pi" => ("π", true),
        "varpi" => ("ϖ", true),
        "rho" => ("ρ", true),
        "varrho" => ("ϱ", true),
        "sigma" => ("σ", true),
        "varsigma" => ("ς", true),
        "tau" => ("τ", true),
        "upsilon" => ("υ", true),
        "phi" => ("ϕ", true),
        "varphi" => ("φ", true),
        "chi" => ("χ", true),
        "psi" => ("ψ", true),
        "omega" => ("ω", true),
        "Gamma" => ("Γ", false),
        "Delta" => ("Δ", false),
        "Theta" => ("Θ", false),
        "Lambda" => ("Λ", false),
        "Xi" => ("Ξ", false),
        "Pi" => ("Π", false),
        "Sigma" => ("Σ", false),
        "Upsilon" => ("Υ", false),
        "Phi" => ("Φ", false),
        "Psi" => ("Ψ", false),
        "Omega" => ("Ω", false),
        _ => return None,
    })
}

fn big(name: &str) -> Option<(&'static str, bool)> {
    Some(match name {
        "sum" => ("∑", true),
        "prod" => ("∏", true),
        "coprod" => ("∐", true),
        "int" => ("∫", false),
        "iint" => ("∬", false),
        "iiint" => ("∭", false),
        "oint" => ("∮", false),
        "bigcup" => ("⋃", true),
        "bigcap" => ("⋂", true),
        "bigoplus" => ("⨁", true),
        "bigotimes" => ("⨂", true),
        "bigvee" => ("⋁", true),
        "bigwedge" => ("⋀", true),
        _ => return None,
    })
}

/// A function name: set upright, with its limits under it where it has them.
fn function(name: &str) -> Option<bool> {
    Some(match name {
        "sin" | "cos" | "tan" | "cot" | "sec" | "csc" | "arcsin" | "arccos" | "arctan" | "sinh"
        | "cosh" | "tanh" | "coth" | "log" | "ln" | "lg" | "exp" | "deg" | "arg" | "dim"
        | "ker" | "hom" => false,
        "lim" | "limsup" | "liminf" | "max" | "min" | "sup" | "inf" | "det" | "gcd" | "Pr" => true,
        _ => return None,
    })
}

fn delim_of(c: char) -> Option<Delim> {
    Some(match c {
        '(' | ')' => Delim::Paren,
        '[' | ']' => Delim::Bracket,
        '|' => Delim::Bar,
        '⟨' | '⟩' => Delim::Angle,
        '⌊' | '⌋' => Delim::Floor,
        '⌈' | '⌉' => Delim::Ceil,
        '<' | '>' => Delim::Angle,
        '.' => Delim::None,
        _ => return None,
    })
}

/// Whether `\name` is something the reader knows: a half-typed command is not shown, so that a
/// formula that grows does not show `\alp` before it shows `α`.
pub fn is_command(name: &str) -> bool {
    symbol(name).is_some()
        || greek(name).is_some()
        || big(name).is_some()
        || function(name).is_some()
        || matches!(
            name,
            "frac"
                | "dfrac"
                | "tfrac"
                | "cfrac"
                | "binom"
                | "sqrt"
                | "text"
                | "textrm"
                | "textbf"
                | "mathrm"
                | "mathbf"
                | "mathit"
                | "mathbb"
                | "mathcal"
                | "mathfrak"
                | "mathsf"
                | "mathtt"
                | "boldsymbol"
                | "bm"
                | "operatorname"
                | "left"
                | "right"
                | "begin"
                | "end"
                | "hat"
                | "widehat"
                | "tilde"
                | "widetilde"
                | "vec"
                | "dot"
                | "ddot"
                | "bar"
                | "overline"
                | "underline"
                | "quad"
                | "qquad"
                | "displaystyle"
                | "textstyle"
                | "scriptstyle"
                | "limits"
                | "nolimits"
                | "big"
                | "Big"
                | "bigg"
                | "Bigg"
                | "bigl"
                | "bigr"
                | "Bigl"
                | "Bigr"
                | "biggl"
                | "biggr"
                | "Biggl"
                | "Biggr"
                | "mod"
                | "bmod"
                | "not"
        )
}

impl Reader {
    fn new(src: &str) -> Reader {
        Reader {
            c: src.chars().collect(),
            i: 0,
            depth: 0,
            count: 0,
        }
    }

    fn peek(&self) -> Option<char> {
        self.c.get(self.i).copied()
    }

    fn peek_at(&self, k: usize) -> Option<char> {
        self.c.get(self.i + k).copied()
    }

    fn skip_space(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.i += 1;
        }
    }

    /// The name of the command after a backslash that is at `i - 1`.
    fn command_name(&mut self) -> String {
        let start = self.i;
        while self.peek().is_some_and(|c| c.is_ascii_alphabetic()) {
            self.i += 1;
        }
        if self.i == start && self.peek().is_some() {
            self.i += 1;
        }
        self.c[start..self.i].iter().collect()
    }

    /// Nodes up to what `stop` ends them at (which is left for the caller to take).
    fn seq(&mut self, stop: Stop) -> Vec<Node> {
        let mut out: Vec<Node> = Vec::new();
        let mut script_chain = 0usize;
        loop {
            self.skip_space();
            let Some(c) = self.peek() else { break };
            match c {
                '}' if stop == Stop::Brace => break,
                '}' => {
                    self.i += 1;
                    continue;
                }
                ']' if stop == Stop::Bracket => break,
                '&' if stop == Stop::Cell => break,
                '&' => {
                    self.i += 1;
                    continue;
                }
                '\\' if self.peek_at(1) == Some('\\') => {
                    if stop == Stop::Cell {
                        break;
                    }
                    self.i += 2;
                    continue;
                }
                '\\' if stop == Stop::Cell && self.at_word("end") => break,
                '\\' if stop == Stop::Right && self.at_word("right") => break,
                '^' | '_' => {
                    if self.count >= MAX_NODES {
                        self.i = self.c.len();
                        break;
                    }
                    if script_chain >= MAX_DEPTH {
                        self.i += 1;
                        let _ = self.arg();
                        continue;
                    }
                    script_chain += 1;
                    // A script with nothing before it is on an empty base.
                    let base = out.pop().unwrap_or(Node::Group(Vec::new()));
                    let node = self.scripts(base);
                    out.push(node);
                    continue;
                }
                _ => {}
            }
            if self.count >= MAX_NODES {
                self.i = self.c.len();
                break;
            }
            script_chain = 0;
            let Some(atom) = self.atom() else { continue };
            let atom = self.scripts(atom);
            out.push(atom);
        }
        merge(out)
    }

    /// Whether the text at `i` is `\name` and the command ends there.
    fn at_word(&self, name: &str) -> bool {
        if self.peek() != Some('\\') {
            return false;
        }
        let mut k = 1;
        for ch in name.chars() {
            if self.peek_at(k) != Some(ch) {
                return false;
            }
            k += 1;
        }
        !self.peek_at(k).is_some_and(|c| c.is_ascii_alphabetic())
    }

    /// Takes the scripts that follow `base`, if any.
    fn scripts(&mut self, base: Node) -> Node {
        let (mut sup, mut sub) = (None, None);
        loop {
            self.skip_space();
            match self.peek() {
                Some('^') if sup.is_none() => {
                    self.i += 1;
                    sup = Some(self.arg());
                }
                Some('_') if sub.is_none() => {
                    self.i += 1;
                    sub = Some(self.arg());
                }
                // `x'` is `x^{\prime}`.
                Some('\'') if sup.is_none() => {
                    self.i += 1;
                    let mut primes = String::from("′");
                    while self.peek() == Some('\'') {
                        self.i += 1;
                        primes.push('′');
                    }
                    sup = Some(vec![Node::Sym(primes, Class::Ord)]);
                }
                _ => break,
            }
        }
        if sup.is_none() && sub.is_none() {
            return base;
        }
        self.count += 1;
        Node::Script {
            base: Box::new(base),
            sup,
            sub,
        }
    }

    /// What follows `^`, `_` or a command that takes one thing: a group, or one character.
    fn arg(&mut self) -> Vec<Node> {
        self.skip_space();
        if self.count >= MAX_NODES {
            return Vec::new();
        }
        match self.peek() {
            Some('{') => {
                self.i += 1;
                self.group_body()
            }
            Some(c) if c.is_ascii_digit() => {
                self.i += 1;
                self.count += 1;
                vec![Node::Num(c.to_string())]
            }
            Some(c) if c.is_alphabetic() => {
                self.i += 1;
                self.count += 1;
                vec![Node::Var(c.to_string())]
            }
            Some(_) => {
                if self.depth >= MAX_DEPTH {
                    return Vec::new();
                }
                self.depth += 1;
                let out = self.atom().into_iter().collect();
                self.depth -= 1;
                out
            }
            None => Vec::new(),
        }
    }

    /// The inside of a group whose `{` has been taken, and its `}`.
    fn group_body(&mut self) -> Vec<Node> {
        if self.depth >= MAX_DEPTH {
            // Too deep: what is inside is skipped to its end.
            self.skip_group();
            return Vec::new();
        }
        self.depth += 1;
        let body = self.seq(Stop::Brace);
        self.depth -= 1;
        if self.peek() == Some('}') {
            self.i += 1;
        }
        body
    }

    fn skip_group(&mut self) {
        let mut depth = 1;
        while let Some(c) = self.peek() {
            self.i += 1;
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                '\\' => self.i += 1,
                _ => {}
            }
        }
    }

    /// The text of a group taken as it is written, braces inside it kept in pairs.
    fn raw_group(&mut self) -> String {
        self.skip_space();
        if self.peek() != Some('{') {
            return self.arg_text();
        }
        self.i += 1;
        let mut depth = 1;
        let mut s = String::new();
        while let Some(c) = self.peek() {
            self.i += 1;
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                '\\' => {
                    // `\ `, `\%`, `\$`, `\{`: the sign; any other command is dropped.
                    match self.peek() {
                        Some(n) if !n.is_ascii_alphabetic() => {
                            s.push(n);
                            self.i += 1;
                        }
                        _ => {
                            self.command_name();
                        }
                    }
                    continue;
                }
                _ => {}
            }
            if depth > 0 && c != '{' && c != '}' {
                s.push(c);
            }
        }
        s
    }

    fn arg_text(&mut self) -> String {
        match self.peek() {
            Some(c) => {
                self.i += 1;
                c.to_string()
            }
            None => String::new(),
        }
    }

    fn delim(&mut self) -> Delim {
        self.skip_space();
        let Some(c) = self.peek() else {
            return Delim::None;
        };
        self.i += 1;
        if c == '\\' {
            let name = self.command_name();
            return match name.as_str() {
                "{" | "}" | "lbrace" | "rbrace" => Delim::Brace,
                "langle" | "rangle" => Delim::Angle,
                "lfloor" | "rfloor" => Delim::Floor,
                "lceil" | "rceil" => Delim::Ceil,
                "|" | "Vert" | "lVert" | "rVert" => Delim::DoubleBar,
                "vert" | "lvert" | "rvert" => Delim::Bar,
                _ => Delim::None,
            };
        }
        delim_of(c).unwrap_or(Delim::None)
    }

    /// One piece, without the scripts after it. `None` for what draws nothing.
    fn atom(&mut self) -> Option<Node> {
        let c = self.peek()?;
        self.count += 1;
        match c {
            '{' => {
                self.i += 1;
                Some(Node::Group(self.group_body()))
            }
            '\\' => {
                self.i += 1;
                self.command()
            }
            c if c.is_ascii_digit() => {
                let start = self.i;
                while self.peek().is_some_and(|c| {
                    c.is_ascii_digit()
                        || (c == '.' && self.peek_at(1).is_some_and(|d| d.is_ascii_digit()))
                }) {
                    self.i += 1;
                }
                Some(Node::Num(self.c[start..self.i].iter().collect()))
            }
            c if c.is_alphabetic() => {
                self.i += 1;
                // Greek written as letters, `π`, is a variable like any other; capitals upright.
                if ('α'..='ω').contains(&c) || c.is_ascii_alphabetic() {
                    Some(Node::Var(c.to_string()))
                } else {
                    Some(Node::Sym(c.to_string(), Class::Ord))
                }
            }
            '+' => {
                self.i += 1;
                Some(Node::Sym("+".into(), Class::Bin))
            }
            '-' => {
                self.i += 1;
                Some(Node::Sym("−".into(), Class::Bin))
            }
            '*' => {
                self.i += 1;
                Some(Node::Sym("∗".into(), Class::Bin))
            }
            '=' | '<' | '>' => {
                self.i += 1;
                Some(Node::Sym(c.to_string(), Class::Rel))
            }
            '(' | '[' => {
                self.i += 1;
                Some(Node::Sym(c.to_string(), Class::Open))
            }
            ')' | ']' => {
                self.i += 1;
                Some(Node::Sym(c.to_string(), Class::Close))
            }
            ',' | ';' => {
                self.i += 1;
                Some(Node::Sym(c.to_string(), Class::Punct))
            }
            ':' => {
                self.i += 1;
                Some(Node::Sym(":".into(), Class::Rel))
            }
            '~' => {
                self.i += 1;
                Some(Node::Space(0.33))
            }
            '\'' => {
                self.i += 1;
                Some(Node::Sym("′".into(), Class::Ord))
            }
            _ => {
                self.i += 1;
                let class = match c {
                    '≤' | '≥' | '≠' | '≈' | '≡' | '∈' | '∉' | '⊂' | '⊃' | '⊆' | '⊇' | '→' | '←'
                    | '⇒' | '⇔' | '↔' | '∝' | '∼' => Class::Rel,
                    '±' | '∓' | '×' | '÷' | '⋅' | '∪' | '∩' | '∧' | '∨' | '⊕' | '⊗' | '−' => {
                        Class::Bin
                    }
                    _ => Class::Ord,
                };
                Some(Node::Sym(c.to_string(), class))
            }
        }
    }

    fn command(&mut self) -> Option<Node> {
        let name = self.command_name();
        let n = name.as_str();
        if let Some((g, lower)) = greek(n) {
            return Some(if lower {
                Node::Var(g.to_string())
            } else {
                Node::Sym(g.to_string(), Class::Ord)
            });
        }
        if let Some((g, class)) = symbol(n) {
            return Some(Node::Sym(g.to_string(), class));
        }
        if let Some((g, limits)) = big(n) {
            return Some(Node::Big(g, limits));
        }
        if let Some(limits) = function(n) {
            return Some(Node::Text(n.to_string(), Face::Upright, Class::Op, limits));
        }
        match n {
            "frac" | "dfrac" | "tfrac" | "cfrac" => {
                let a = self.arg();
                let b = self.arg();
                Some(Node::Frac(a, b, true))
            }
            "binom" => {
                let a = self.arg();
                let b = self.arg();
                Some(Node::LeftRight {
                    left: Delim::Paren,
                    right: Delim::Paren,
                    body: vec![Node::Frac(a, b, false)],
                })
            }
            "sqrt" => {
                self.skip_space();
                let index = if self.peek() == Some('[') {
                    self.i += 1;
                    if self.depth >= MAX_DEPTH {
                        while self.peek().is_some_and(|c| c != ']') {
                            self.i += 1;
                        }
                        if self.peek() == Some(']') {
                            self.i += 1;
                        }
                        None
                    } else {
                        self.depth += 1;
                        let idx = self.seq(Stop::Bracket);
                        self.depth -= 1;
                        if self.peek() == Some(']') {
                            self.i += 1;
                        }
                        Some(idx)
                    }
                } else {
                    None
                };
                let body = self.arg();
                Some(Node::Sqrt { index, body })
            }
            "text" | "textrm" | "mathrm" | "operatorname" | "mathsf" | "mathtt" | "mathfrak" => {
                let t = self.raw_group();
                Some(Node::Text(t, Face::Upright, Class::Ord, false))
            }
            "textbf" => {
                let t = self.raw_group();
                Some(Node::Text(t, Face::Bold, Class::Ord, false))
            }
            "mathbf" | "boldsymbol" | "bm" => Some(Node::Styled(Face::Bold, self.arg())),
            "mathit" | "mathcal" => Some(Node::Styled(Face::Italic, self.arg())),
            "mathbb" => Some(Node::Styled(Face::Double, self.arg())),
            "hat" | "widehat" => Some(Node::Accent(Accent::Hat, self.arg())),
            "tilde" | "widetilde" => Some(Node::Accent(Accent::Tilde, self.arg())),
            "vec" => Some(Node::Accent(Accent::Vec, self.arg())),
            "dot" => Some(Node::Accent(Accent::Dot, self.arg())),
            "ddot" => Some(Node::Accent(Accent::DoubleDot, self.arg())),
            "bar" => Some(Node::Accent(Accent::Bar, self.arg())),
            "overline" => Some(Node::Accent(Accent::Over, self.arg())),
            "underline" => Some(Node::Accent(Accent::Under, self.arg())),
            "boxed" => Some(Node::Boxed(self.arg())),
            "color" | "textcolor" => {
                let name = self.raw_group();
                let body = self.arg();
                Some(Node::Colored(name, body))
            }
            "tag" => Some(Node::Tag(self.raw_group())),
            "quad" => Some(Node::Space(1.0)),
            "qquad" => Some(Node::Space(2.0)),
            "," => Some(Node::Space(0.17)),
            ":" | ">" => Some(Node::Space(0.22)),
            ";" => Some(Node::Space(0.28)),
            "!" => Some(Node::Space(-0.17)),
            " " => Some(Node::Space(0.33)),
            "displaystyle" | "textstyle" | "scriptstyle" | "limits" | "nolimits" => None,
            "not" => self.negated(),
            "mod" | "bmod" => Some(Node::Text("mod".into(), Face::Upright, Class::Op, false)),
            "{" => Some(Node::Sym("{".into(), Class::Open)),
            "}" => Some(Node::Sym("}".into(), Class::Close)),
            "|" => Some(Node::Sym("‖".into(), Class::Ord)),
            "%" | "$" | "#" | "&" | "_" => Some(Node::Sym(name.clone(), Class::Ord)),
            "left" => {
                let left = self.delim();
                let body = if self.depth >= MAX_DEPTH {
                    Vec::new()
                } else {
                    self.depth += 1;
                    let b = self.seq(Stop::Right);
                    self.depth -= 1;
                    b
                };
                let right = if self.at_word("right") {
                    self.i += 6;
                    self.delim()
                } else {
                    Delim::None
                };
                Some(Node::LeftRight { left, right, body })
            }
            "right" => {
                // A `\right` with no `\left`: its delimiter is only a sign.
                let d = self.delim();
                let _ = d;
                None
            }
            "big" | "Big" | "bigg" | "Bigg" | "bigl" | "bigr" | "Bigl" | "Bigr" | "biggl"
            | "biggr" | "Biggl" | "Biggr" => {
                self.skip_space();
                let c = self.peek()?;
                self.i += 1;
                if c == '\\' {
                    let w = self.command_name();
                    return symbol(&w)
                        .map(|(g, k)| Node::Sym(g.to_string(), k))
                        .or(Some(Node::Raw(format!("\\{w}"))));
                }
                let class = match c {
                    '(' | '[' => Class::Open,
                    ')' | ']' => Class::Close,
                    _ => Class::Ord,
                };
                Some(Node::Sym(c.to_string(), class))
            }
            "begin" => Some(self.environment()),
            "end" => {
                // An `\end` that closes nothing.
                self.raw_group();
                None
            }
            _ => Some(Node::Raw(format!("\\{name}"))),
        }
    }

    /// What follows `\not`, struck through.
    fn negated(&mut self) -> Option<Node> {
        self.skip_space();
        let ends = matches!(self.peek(), None | Some('}' | '&' | '^' | '_'))
            || (self.peek() == Some('\\') && self.peek_at(1) == Some('\\'))
            || self.at_word("end")
            || self.at_word("right");
        if ends || self.depth >= MAX_DEPTH {
            return None;
        }
        self.depth += 1;
        let next = self.atom();
        self.depth -= 1;
        next.map(strike)
    }

    /// `\begin{name} rows \end{name}` with the `\begin{name}` read up to the name.
    fn environment(&mut self) -> Node {
        let env = self.raw_group();
        let (left, right, align) = match env.as_str() {
            "pmatrix" => (Delim::Paren, Delim::Paren, "c"),
            "bmatrix" => (Delim::Bracket, Delim::Bracket, "c"),
            "Bmatrix" => (Delim::Brace, Delim::Brace, "c"),
            "vmatrix" => (Delim::Bar, Delim::Bar, "c"),
            "Vmatrix" => (Delim::DoubleBar, Delim::DoubleBar, "c"),
            "cases" => (Delim::Brace, Delim::None, "l"),
            "aligned" | "align" | "align*" | "split" | "gathered" | "gather" | "gather*" => {
                (Delim::None, Delim::None, "rl")
            }
            _ => (Delim::None, Delim::None, "c"),
        };
        let mut rows: Vec<Vec<Vec<Node>>> = Vec::new();
        let mut row: Vec<Vec<Node>> = Vec::new();
        let mut max_cols: usize = 1;
        if self.depth >= MAX_DEPTH {
            return Node::Group(Vec::new());
        }
        self.depth += 1;
        loop {
            let cell = self.seq(Stop::Cell);
            row.push(cell);
            self.skip_space();
            match self.peek() {
                Some('&') => {
                    self.i += 1;
                    self.count += 1;
                    let cols = max_cols.max(row.len() + 1);
                    if self.count >= MAX_NODES
                        || (rows.len() + 1).saturating_mul(cols) > MAX_MATRIX_CELLS
                    {
                        break;
                    }
                }
                Some('\\') if self.peek_at(1) == Some('\\') => {
                    self.i += 2;
                    self.count += 1;
                    max_cols = max_cols.max(row.len());
                    rows.push(std::mem::take(&mut row));
                    if self.count >= MAX_NODES
                        || (rows.len() + 1).saturating_mul(max_cols) > MAX_MATRIX_CELLS
                    {
                        break;
                    }
                }
                Some('\\') if self.at_word("end") => {
                    self.i += 4;
                    self.raw_group();
                    break;
                }
                _ => break,
            }
        }
        self.depth -= 1;
        // A last row that has nothing in it (`\\` before `\end`) is not a row.
        let trailing_empty = row.is_empty() || (row.len() == 1 && row[0].is_empty());
        if !trailing_empty || rows.is_empty() {
            rows.push(row);
        }
        Node::Matrix {
            rows,
            left,
            right,
            align,
        }
    }
}

/// `n` as `\not` has it: its negated sign, or its first character with a stroke through it.
fn strike(n: Node) -> Node {
    let stroke = |s: String| {
        let negated = match s.as_str() {
            "=" => "≠",
            "<" => "≮",
            ">" => "≯",
            "≤" => "≰",
            "≥" => "≱",
            "≡" => "≢",
            "≈" => "≉",
            "∼" => "≁",
            "≃" => "≄",
            "≅" => "≇",
            "∈" => "∉",
            "∋" => "∌",
            "⊂" => "⊄",
            "⊃" => "⊅",
            "⊆" => "⊈",
            "⊇" => "⊉",
            "∣" => "∤",
            "∥" => "∦",
            "∃" => "∄",
            "→" => "↛",
            "←" => "↚",
            "↔" => "↮",
            "⇒" => "⇏",
            "⇐" => "⇍",
            "⇔" => "⇎",
            _ => {
                let first = s.chars().next().map_or(0, char::len_utf8);
                return format!("{}\u{338}{}", &s[..first], &s[first..]);
            }
        };
        negated.to_string()
    };
    match n {
        Node::Sym(s, class) => Node::Sym(stroke(s), class),
        Node::Var(s) => Node::Var(stroke(s)),
        Node::Num(s) => Node::Num(stroke(s)),
        Node::Text(s, face, class, limits) => Node::Text(stroke(s), face, class, limits),
        Node::Group(mut g) if g.len() == 1 => {
            Node::Group(g.pop().map(strike).into_iter().collect())
        }
        // Nothing to draw a stroke through: the command stays to be read.
        other => Node::Group(vec![Node::Raw("\\not".into()), other]),
    }
}

/// Letters next to each other are one piece of text, as are digits.
fn merge(nodes: Vec<Node>) -> Vec<Node> {
    let mut out: Vec<Node> = Vec::with_capacity(nodes.len());
    for n in nodes {
        match (out.last_mut(), &n) {
            (Some(Node::Var(a)), Node::Var(b)) => a.push_str(b),
            (Some(Node::Num(a)), Node::Num(b)) => a.push_str(b),
            _ => out.push(n),
        }
    }
    out
}

/// The pieces of `src`; `None` for a text too long to be a formula.
pub(crate) fn parse(src: &str) -> Option<Vec<Node>> {
    if src.len() > MAX_LEN {
        return None;
    }
    Some(Reader::new(src).seq(Stop::End))
}

// ---- In a line of text ----

/// A piece of the text of a line: what it says, and whether it is slanted (a variable).
pub(crate) type Piece = (String, bool);

const SUP: &str = "⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻⁼⁽⁾ⁿⁱ";
const SUP_FROM: &str = "0123456789+-=()ni";
const SUB: &str = "₀₁₂₃₄₅₆₇₈₉₊₋₌₍₎ₐₑₒₓₕₖₗₘₙₚₛₜᵢⱼ";
const SUB_FROM: &str = "0123456789+-=()aeoxhklmnpstij";

fn lift_char(c: char, from: &str, to: &str) -> Option<char> {
    from.chars()
        .zip(to.chars())
        .find(|&(f, _)| f == c)
        .map(|(_, t)| t)
}

fn lift(text: &str, from: &str, to: &str) -> Option<String> {
    text.chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| lift_char(c, from, to))
        .collect()
}

fn lift_pieces(pieces: &[Piece], from: &str, to: &str) -> Option<String> {
    let mut out = String::new();
    for (text, _) in pieces {
        for c in text.chars() {
            if c.is_whitespace() {
                continue;
            }
            out.push(lift_char(c, from, to)?);
        }
    }
    Some(out)
}

struct Line<'a> {
    out: Vec<Piece>,
    /// What was pushed last is a fraction, which a letter or a digit after it would run into.
    fraction: bool,
    work: &'a mut usize,
}

impl<'a> Line<'a> {
    fn new(work: &'a mut usize) -> Self {
        Self {
            out: Vec::new(),
            fraction: false,
            work,
        }
    }

    fn push(&mut self, text: &str, italic: bool) {
        if text.is_empty() || *self.work == 0 {
            return;
        }
        if std::mem::take(&mut self.fraction) && text.starts_with(char::is_alphanumeric) {
            self.push("\u{2009}", false);
        }
        let chars = text.chars().count();
        let slice = if chars <= *self.work {
            *self.work -= chars;
            text
        } else {
            let cut = text
                .char_indices()
                .nth(*self.work)
                .map_or(text.len(), |(i, _)| i);
            *self.work = 0;
            &text[..cut]
        };
        if slice.is_empty() {
            return;
        }
        match self.out.last_mut() {
            Some((t, i)) if *i == italic => t.push_str(slice),
            _ => self.out.push((slice.to_string(), italic)),
        }
    }

    /// Render `nodes` into pieces once, sharing this line's work budget.
    fn render_sub(&mut self, nodes: &[Node]) -> Vec<Piece> {
        let mut l = Line::new(self.work);
        l.nodes(nodes);
        l.out
    }

    /// The text of `nodes` as one string, upright, sharing this line's work budget.
    fn flat(&mut self, nodes: &[Node]) -> String {
        self.render_sub(nodes).into_iter().map(|p| p.0).collect()
    }

    fn nodes(&mut self, nodes: &[Node]) {
        let mut prev: Option<Class> = None;
        for (k, n) in nodes.iter().enumerate() {
            if *self.work == 0 {
                break;
            }
            let class = class_of(n);
            // Room round signs, as a line of words has it: a space, where a line may break.
            let next = nodes.get(k + 1).map(class_of);
            let bin = class == Class::Bin
                && !matches!(
                    prev,
                    None | Some(Class::Bin | Class::Rel | Class::Open | Class::Punct)
                )
                && !matches!(next, None | Some(Class::Rel | Class::Close | Class::Punct));
            let spaced = bin || class == Class::Rel;
            if spaced {
                self.push(" ", false);
            }
            self.node(n);
            if spaced || class == Class::Punct {
                self.push(" ", false);
            } else if class == Class::Op
                && !matches!(next, None | Some(Class::Close | Class::Punct))
            {
                self.push("\u{2009}", false);
            }
            prev = Some(if class == Class::Bin && !bin {
                Class::Ord
            } else {
                class
            });
        }
    }

    fn script(&mut self, prefix: &str, nodes: &[Node], from: &str, to: &str) {
        let pieces = self.render_sub(nodes);
        self.fraction = false;
        match lift_pieces(&pieces, from, to) {
            Some(l) => self.push(&l, false),
            None => {
                self.push(prefix, false);
                let simple = pieces.iter().flat_map(|(t, _)| t.chars()).take(2).count() <= 1;
                if !simple {
                    self.push("(", false);
                }
                for (text, italic) in pieces {
                    self.push(&text, italic);
                }
                if !simple {
                    self.push(")", false);
                }
            }
        }
    }

    fn node(&mut self, n: &Node) {
        if *self.work == 0 {
            return;
        }
        *self.work -= 1;
        match n {
            Node::Var(s) => self.push(s, true),
            Node::Num(s) => self.push(s, false),
            Node::Sym(s, _) => self.push(s, false),
            Node::Text(s, face, _, _) => {
                let s = if *face == Face::Double {
                    double(s)
                } else {
                    s.clone()
                };
                self.push(&s, false);
                // A function name has a little room before what it is applied to.
            }
            Node::Big(s, _) => self.push(s, false),
            Node::Group(g) | Node::Styled(_, g) => {
                if let Node::Styled(Face::Double, _) = n {
                    let t = self.flat(g);
                    self.push(&double(&t), false);
                } else {
                    self.nodes(g);
                }
            }
            Node::Frac(a, b, bar) => {
                let ta = self.flat(a);
                let tb = self.flat(b);
                if let Some(v) = vulgar(&ta, &tb) {
                    self.push(v, false);
                } else {
                    let w = |nodes: &[Node], t: &str| {
                        if nodes.len() <= 1 && !t.contains(' ') {
                            t.to_string()
                        } else {
                            format!("({t})")
                        }
                    };
                    let sep = if *bar { "⁄" } else { "/" };
                    let text = format!("{}{sep}{}", w(a, &ta), w(b, &tb));
                    // `3` and `5⁄7` are not `35⁄7`.
                    let digit = |c: char| c.is_ascii_digit();
                    if text.starts_with(digit)
                        && self.out.last().is_some_and(|(t, _)| t.ends_with(digit))
                    {
                        self.push("\u{2009}", false);
                    }
                    self.push(&text, false);
                    self.fraction = true;
                }
            }
            Node::Script { base, sup, sub } => {
                self.node(base);
                if let Some(s) = sub {
                    self.script("_", s, SUB_FROM, SUB);
                }
                if let Some(s) = sup {
                    self.script("^", s, SUP_FROM, SUP);
                }
            }
            Node::Sqrt { index, body } => {
                let idx = index.as_ref().map(|i| self.flat(i));
                match idx.as_deref() {
                    None => self.push("√", false),
                    Some("3") => self.push("∛", false),
                    Some("4") => self.push("∜", false),
                    Some(i) => {
                        let sup = lift(i, SUP_FROM, SUP).unwrap_or_else(|| format!("^{i}"));
                        self.push(&format!("{sup}√"), false);
                    }
                }
                if body.len() <= 1 {
                    self.nodes(body);
                } else {
                    self.push("(", false);
                    self.nodes(body);
                    self.push(")", false);
                }
            }
            Node::Matrix {
                rows, left, right, ..
            } => {
                let (l, r) = line_delims(*left, *right);
                self.push(l, false);
                for (i, row) in rows.iter().enumerate() {
                    if *self.work == 0 {
                        break;
                    }
                    if i > 0 {
                        self.push("; ", false);
                    }
                    for (j, cell) in row.iter().enumerate() {
                        if *self.work == 0 {
                            break;
                        }
                        if j > 0 {
                            self.push(", ", false);
                        }
                        self.nodes(cell);
                    }
                }
                self.push(r, false);
            }
            Node::LeftRight { left, right, body } => {
                let (l, r) = line_delims(*left, *right);
                self.push(l, false);
                self.nodes(body);
                self.push(r, false);
            }
            Node::Accent(kind, body) => {
                let mark = match kind {
                    Accent::Hat => '\u{302}',
                    Accent::Tilde => '\u{303}',
                    Accent::Vec => '\u{20d7}',
                    Accent::Dot => '\u{307}',
                    Accent::DoubleDot => '\u{308}',
                    Accent::Bar | Accent::Over => '\u{305}',
                    Accent::Under => '\u{332}',
                };
                let pieces = self.render_sub(body);
                for (text, italic) in pieces {
                    if *self.work == 0 {
                        break;
                    }
                    let marked: String = if matches!(kind, Accent::Over | Accent::Under) {
                        text.chars()
                            .take((*self.work).div_ceil(2))
                            .flat_map(|c| [c, mark])
                            .collect()
                    } else {
                        let mut it = text.chars();
                        match it.next() {
                            Some(c) => [c, mark].into_iter().chain(it).collect(),
                            None => text,
                        }
                    };
                    self.push(&marked, italic);
                }
            }
            Node::Boxed(body) => {
                self.push("[", false);
                self.nodes(body);
                self.push("]", false);
            }
            Node::Colored(_, body) => {
                self.nodes(body);
            }
            Node::Tag(label) => {
                let t = label.trim();
                if !t.is_empty() {
                    self.push(" ", false);
                    if t.starts_with('(') || t.starts_with('[') {
                        self.push(t, false);
                    } else {
                        self.push(&format!("({t})"), false);
                    }
                }
            }
            Node::Space(em) => {
                if *em >= 0.9 {
                    self.push("\u{2003}", false);
                } else if *em >= 0.3 {
                    self.push("\u{2002}", false);
                } else if *em > 0.0 {
                    self.push("\u{2009}", false);
                }
            }
            Node::Raw(s) => self.push(s, false),
        }
    }
}

fn line_delims(left: Delim, right: Delim) -> (&'static str, &'static str) {
    let l = match left {
        Delim::Paren => "(",
        Delim::Bracket => "[",
        Delim::Brace => "{",
        Delim::Bar => "|",
        Delim::DoubleBar => "‖",
        Delim::Angle => "⟨",
        Delim::Floor => "⌊",
        Delim::Ceil => "⌈",
        Delim::None => "",
    };
    let r = match right {
        Delim::Paren => ")",
        Delim::Bracket => "]",
        Delim::Brace => "}",
        Delim::Bar => "|",
        Delim::DoubleBar => "‖",
        Delim::Angle => "⟩",
        Delim::Floor => "⌋",
        Delim::Ceil => "⌉",
        Delim::None => "",
    };
    (l, r)
}

fn vulgar(a: &str, b: &str) -> Option<&'static str> {
    Some(match (a, b) {
        ("1", "2") => "½",
        ("1", "3") => "⅓",
        ("2", "3") => "⅔",
        ("1", "4") => "¼",
        ("3", "4") => "¾",
        ("1", "5") => "⅕",
        ("1", "6") => "⅙",
        ("1", "8") => "⅛",
        _ => return None,
    })
}

/// The letters of `\mathbb`, as Unicode has them.
fn double(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'C' => 'ℂ',
            'H' => 'ℍ',
            'N' => 'ℕ',
            'P' => 'ℙ',
            'Q' => 'ℚ',
            'R' => 'ℝ',
            'Z' => 'ℤ',
            'A'..='Z' => char::from_u32(0x1D538 + (c as u32 - 'A' as u32)).unwrap_or(c),
            'a'..='z' => char::from_u32(0x1D552 + (c as u32 - 'a' as u32)).unwrap_or(c),
            '0'..='9' => char::from_u32(0x1D7D8 + (c as u32 - '0' as u32)).unwrap_or(c),
            _ => c,
        })
        .collect()
}

/// Strips optional outer TeX math delimiters (`$$...$$`, `\[...\]`, `$...$`, `\(...\)`),
/// returning the inner TeX source and `Some(true)` for display delimiters, `Some(false)` for
/// inline delimiters, or `None` when no outer delimiters were present.
pub fn strip_delimiters(tex: &str) -> (&str, Option<bool>) {
    let s = tex.trim();
    if let Some(inner) = s.strip_prefix("$$").and_then(|r| r.strip_suffix("$$")) {
        return (inner.trim(), Some(true));
    }
    if let Some(inner) = s.strip_prefix(r"\[").and_then(|r| r.strip_suffix(r"\]")) {
        return (inner.trim(), Some(true));
    }
    if let Some(inner) = s.strip_prefix(r"\(").and_then(|r| r.strip_suffix(r"\)")) {
        return (inner.trim(), Some(false));
    }
    if let Some(inner) = s.strip_prefix('$').and_then(|r| r.strip_suffix('$'))
        && !inner.is_empty()
    {
        return (inner.trim(), Some(false));
    }
    (s, None)
}

/// Parses a formula into inline text pieces `(text, italic)` suitable for flowing inside prose.
/// Returns `None` when the input is empty or exceeds [`MAX_LEN`].
pub fn inline_pieces(tex: &str) -> Option<Vec<(String, bool)>> {
    let (body, _) = strip_delimiters(tex);
    inline(body)
}

/// A formula as text for a line: its pieces, and whether each is slanted. `None` where there is
/// nothing to read.
pub(crate) fn inline(tex: &str) -> Option<Vec<Piece>> {
    let nodes = parse(tex)?;
    let mut work = MAX_INLINE_WORK;
    let mut l = Line::new(&mut work);
    l.nodes(&nodes);
    (!l.out.is_empty()).then_some(l.out)
}

// ---- Typesetting ----

/// A line of text in a box has this many times its size in height.
const LINE: f32 = 1.2;
/// The baseline is this many times the size from the top of that box.
const BASELINE: f32 = 0.95;
/// The axis of the formula (where a fraction's rule and the middle of a `+` are), above the
/// baseline, in em.
const AXIS: f32 = 0.26;
/// The height of the capitals and tall letters, and of the letters with no tail, in em.
const CAP: f32 = 0.72;
const XH: f32 = 0.46;
const TAIL: f32 = 0.22;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Style {
    Display,
    Text,
    Script,
    ScriptScript,
}

impl Style {
    fn factor(self) -> f32 {
        match self {
            Style::Display | Style::Text => 1.0,
            Style::Script => 0.7,
            Style::ScriptScript => 0.5,
        }
    }

    fn script(self) -> Style {
        match self {
            Style::Display | Style::Text => Style::Script,
            _ => Style::ScriptScript,
        }
    }

    fn part(self) -> Style {
        match self {
            Style::Display => Style::Text,
            Style::Text => Style::Script,
            _ => Style::ScriptScript,
        }
    }

    fn roomy(self) -> bool {
        matches!(self, Style::Display | Style::Text)
    }
}

/// A set piece: its element, which is exactly `asc + desc` tall, where its baseline is in it, and
/// how far its ink goes above and below the baseline (less than the box: the box is a line of
/// text).
struct Set<S> {
    el: El<S>,
    asc: f32,
    desc: f32,
    iasc: f32,
    idesc: f32,
    class: Class,
}

impl<S: 'static> Set<S> {
    fn new(el: El<S>, asc: f32, desc: f32, iasc: f32, idesc: f32) -> Set<S> {
        Set {
            el: el.h((asc + desc).max(0.0)).shrink(0.0),
            asc,
            desc,
            iasc: iasc.min(asc),
            idesc: idesc.min(desc),
            class: Class::Ord,
        }
    }

    fn h(&self) -> f32 {
        self.asc + self.desc
    }

    fn class(mut self, class: Class) -> Set<S> {
        self.class = class;
        self
    }
}

struct Laying<'a> {
    /// The size of text in a display, px.
    size: f32,
    ink: Color,
    bold: u16,
    theme: &'a Theme,
    /// The look of the formula's own pictures: delimiters and roots.
    icons: std::cell::RefCell<HashMap<String, Option<Icon>>>,
}

fn resolve_math_color(name: &str, t: &Theme, fallback: Color) -> Color {
    let s = name.trim();
    if let Some(hex) = s.strip_prefix('#')
        && hex.bytes().all(|b| b.is_ascii_hexdigit())
    {
        if hex.len() == 6
            && let (Ok(r), Ok(g), Ok(b)) = (
                u8::from_str_radix(&hex[0..2], 16),
                u8::from_str_radix(&hex[2..4], 16),
                u8::from_str_radix(&hex[4..6], 16),
            )
        {
            return Color {
                r: r as f32 / 255.0,
                g: g as f32 / 255.0,
                b: b as f32 / 255.0,
                a: 1.0,
            };
        }
        if hex.len() == 3
            && let (Ok(r), Ok(g), Ok(b)) = (
                u8::from_str_radix(&hex[0..1], 16),
                u8::from_str_radix(&hex[1..2], 16),
                u8::from_str_radix(&hex[2..3], 16),
            )
        {
            return Color {
                r: (r * 17) as f32 / 255.0,
                g: (g * 17) as f32 / 255.0,
                b: (b * 17) as f32 / 255.0,
                a: 1.0,
            };
        }
    }
    match s.to_ascii_lowercase().as_str() {
        "accent" | "blue" | "brand" | "info" => t.colors.accent,
        "red" | "crimson" | "danger" | "error" => t.colors.danger,
        "green" | "emerald" | "success" => t.colors.success,
        "orange" | "amber" | "yellow" | "warning" => t.colors.warning,
        "purple" | "violet" | "magenta" => Color {
            r: 0.58,
            g: 0.34,
            b: 0.88,
            a: 1.0,
        },
        "teal" | "cyan" => Color {
            r: 0.08,
            g: 0.56,
            b: 0.62,
            a: 1.0,
        },
        "muted" | "gray" | "grey" => t.colors.text_muted,
        _ => fallback,
    }
}

fn rule_thickness(s: f32) -> f32 {
    (0.055 * s).max(1.0)
}

/// How far a text goes above and below its baseline.
fn ink_of(text: &str, s: f32) -> (f32, f32) {
    let up = text.chars().any(|c| {
        c.is_uppercase()
            || c.is_ascii_digit()
            || "bdfhklt".contains(c)
            || matches!(
                c,
                '(' | ')'
                    | '['
                    | ']'
                    | '{'
                    | '}'
                    | '|'
                    | '∫'
                    | '∑'
                    | '∏'
                    | 'ℝ'
                    | 'ℕ'
                    | 'ℤ'
                    | 'ℚ'
                    | 'ℂ'
                    | 'ℓ'
                    | '∂'
                    | 'θ'
                    | 'δ'
                    | 'λ'
                    | 'ξ'
                    | 'ζ'
                    | 'β'
            )
            || (!c.is_alphanumeric() && !c.is_whitespace() && c as u32 > 0x2000)
    });
    let down = text
        .chars()
        .any(|c| "gjpqy,;()[]{}|∫∑∏βγζημρςφχψ".contains(c));
    (
        if up { CAP * s } else { XH * s },
        if down { TAIL * s } else { 0.0 },
    )
}

impl<'a> Laying<'a> {
    fn px(&self, st: Style) -> f32 {
        self.size * st.factor()
    }

    /// A piece of text in a box of its own.
    fn leaf<S: 'static>(&self, text: &str, face: Face, st: Style) -> Set<S> {
        let s = self.px(st);
        let shown = if face == Face::Double {
            double(text)
        } else {
            text.to_string()
        };
        let mut sp = span(shown).serif();
        match face {
            Face::Italic => sp = sp.italic(),
            Face::Bold => sp = sp.weight(self.bold),
            _ => {}
        }
        let e = rich([sp])
            .font_size(s)
            .line_height(LINE * s)
            .color(self.ink)
            .wrap(false)
            .unselectable();
        let (ia, id) = ink_of(text, s);
        Set::new(e, BASELINE * s, (LINE - BASELINE) * s, ia, id)
    }

    fn space<S: 'static>(&self, px: f32) -> Set<S> {
        Set::new(el().w(px), 0.0, 0.0, 0.0, 0.0)
    }

    /// Pieces side by side on their baseline.
    fn row<S: 'static>(&self, items: Vec<Set<S>>) -> Set<S> {
        let asc = items.iter().map(|i| i.asc).fold(0.0, f32::max);
        let desc = items.iter().map(|i| i.desc).fold(0.0, f32::max);
        let iasc = items.iter().map(|i| i.iasc).fold(0.0, f32::max);
        let idesc = items.iter().map(|i| i.idesc).fold(0.0, f32::max);
        let class = match items.as_slice() {
            [one] => one.class,
            _ => Class::Ord,
        };
        let kids = items.into_iter().map(|i| {
            let top = asc - i.asc;
            if top > 0.0 {
                i.el.margin_edges(Edges {
                    top,
                    ..Edges::default()
                })
            } else {
                i.el
            }
        });
        Set::new(
            row().align(Align::Start).children(kids),
            asc,
            desc,
            iasc,
            idesc,
        )
        .class(class)
    }

    /// The pieces of a sequence, set on a line with the room between them that their kinds ask.
    fn seq<S: 'static>(&self, nodes: &[Node], st: Style, face: Face) -> Set<S> {
        let mut sets: Vec<Set<S>> = Vec::with_capacity(nodes.len());
        for n in nodes {
            sets.push(self.node(n, st, face));
        }
        // A sign that is between things is a binary operator, one at an edge is not.
        for k in 0..sets.len() {
            if sets[k].class != Class::Bin {
                continue;
            }
            let before = k.checked_sub(1).map(|p| sets[p].class);
            let after = sets.get(k + 1).map(|n| n.class);
            if matches!(
                before,
                None | Some(Class::Bin | Class::Rel | Class::Open | Class::Punct | Class::Op)
            ) || matches!(after, None | Some(Class::Rel | Class::Close | Class::Punct))
            {
                sets[k].class = Class::Ord;
            }
        }
        let s = self.px(st);
        let mut items: Vec<Set<S>> = Vec::with_capacity(sets.len() * 2);
        let mut prev: Option<Class> = None;
        for set in sets {
            if let Some(p) = prev
                && st.roomy()
            {
                let gap = room(p, set.class) * s;
                if gap > 0.0 {
                    items.push(self.space(gap));
                }
            }
            prev = Some(set.class);
            items.push(set);
        }
        if items.is_empty() {
            return Set::new(el().w(0.0), 0.0, 0.0, 0.0, 0.0);
        }
        self.row(items)
    }

    fn node<S: 'static>(&self, n: &Node, st: Style, face: Face) -> Set<S> {
        match n {
            Node::Var(s) => self.leaf(
                s,
                if face == Face::Italic {
                    Face::Italic
                } else {
                    face
                },
                st,
            ),
            Node::Num(s) => self.leaf(
                s,
                if face == Face::Bold {
                    Face::Bold
                } else {
                    Face::Upright
                },
                st,
            ),
            Node::Sym(s, class) => self
                .leaf(
                    s,
                    if face == Face::Bold {
                        Face::Bold
                    } else {
                        Face::Upright
                    },
                    st,
                )
                .class(*class),
            Node::Text(s, f, class, _) => self.leaf(s, *f, st).class(*class),
            Node::Raw(s) => self.leaf(s, Face::Upright, st),
            Node::Space(em) => self.space(em * self.px(st)),
            Node::Big(sym, _) => self.big(sym, st),
            Node::Group(g) => self.seq(g, st, face),
            Node::Styled(f, g) => self.seq(g, st, *f),
            Node::Frac(a, b, bar) => self.frac(a, b, *bar, st, face),
            Node::Script { base, sup, sub } => {
                self.script(base, sup.as_deref(), sub.as_deref(), st, face)
            }
            Node::Sqrt { index, body } => self.sqrt(index.as_deref(), body, st, face),
            Node::Matrix {
                rows,
                left,
                right,
                align,
            } => self.matrix(rows, *left, *right, align, st),
            Node::LeftRight { left, right, body } => self.fenced(*left, *right, body, st, face),
            Node::Accent(kind, body) => self.accent(*kind, body, st, face),
            Node::Boxed(body) => self.boxed(body, st, face),
            Node::Colored(name, body) => {
                let ink = resolve_math_color(name, self.theme, self.ink);
                let sub = Laying {
                    size: self.size,
                    ink,
                    bold: self.bold,
                    theme: self.theme,
                    icons: std::cell::RefCell::new(HashMap::new()),
                };
                sub.seq(body, st, face)
            }
            Node::Tag(_) => self.space(0.0),
        }
    }

    fn boxed<S: 'static>(&self, body: &[Node], st: Style, face: Face) -> Set<S> {
        let s = self.px(st);
        let pad_x = (0.35 * s).max(4.0);
        let pad_y = (0.22 * s).max(3.0);
        let inner = self.seq::<S>(body, st, face);
        let asc = inner.asc + pad_y;
        let desc = inner.desc + pad_y;
        let e = row()
            .pad_xy(pad_x, pad_y)
            .radius((0.2 * s).clamp(2.0, 5.0))
            .border(1.0, self.ink.with_alpha(0.55))
            .child(inner.el);
        Set::new(e, asc, desc, inner.iasc + pad_y, inner.idesc + pad_y)
    }

    /// `∑`, `∫`: larger in a display, and centred on the axis.
    fn big<S: 'static>(&self, sym: &str, st: Style) -> Set<S> {
        let s = self.px(st) * if st == Style::Display { 1.45 } else { 1.0 };
        let sp = span(sym.to_string()).serif();
        let e = rich([sp])
            .font_size(s)
            .line_height(LINE * s)
            .color(self.ink)
            .wrap(false)
            .unselectable();
        let axis = AXIS * self.px(st);
        let half = LINE * s / 2.0;
        Set::new(
            e,
            half + axis,
            half - axis,
            half + axis - 0.1 * s,
            half - axis - 0.1 * s,
        )
        .class(Class::Op)
    }

    fn frac<S: 'static>(&self, a: &[Node], b: &[Node], bar: bool, st: Style, face: Face) -> Set<S> {
        let s = self.px(st);
        let inner = st.part();
        let num = self.seq::<S>(a, inner, face);
        let den = self.seq::<S>(b, inner, face);
        let t = if bar { rule_thickness(s) } else { 0.0 };
        let pad = if st == Style::Display {
            0.12 * s
        } else {
            0.08 * s
        };
        let total = num.h() + pad + t + pad + den.h();
        let centre = num.h() + pad + t / 2.0;
        let asc = centre + AXIS * s;
        let kid = |set: Set<S>| {
            let h = set.h();
            row().h(h).justify(Justify::Center).child(set.el)
        };
        let ink_top = asc - (num.asc - num.iasc);
        let ink_bottom = total - asc - (den.desc - den.idesc);
        let mut c = col()
            .align(Align::Stretch)
            .gap(pad)
            .h(total)
            .child(kid(num));
        if bar {
            c = c.child(el().h(t).fill(self.ink));
        } else {
            c = c.child(el().h(0.0));
        }
        let c = c.child(kid(den));
        let wrap = row().pad_xy(0.1 * s, 0.0).child(c);
        Set::new(wrap, asc, total - asc, ink_top, ink_bottom)
    }

    fn script<S: 'static>(
        &self,
        base: &Node,
        sup: Option<&[Node]>,
        sub: Option<&[Node]>,
        st: Style,
        face: Face,
    ) -> Set<S> {
        let s = self.px(st);
        // A big operator or a limit takes its scripts above and below, in a display.
        let limits = match base {
            Node::Big(_, l) => *l && st == Style::Display,
            Node::Text(_, _, _, l) => *l && st == Style::Display,
            _ => false,
        };
        let b = self.node::<S>(base, st, face);
        let class = b.class;
        let ss = st.script();
        let up = sup.map(|n| self.seq::<S>(n, ss, face));
        let down = sub.map(|n| self.seq::<S>(n, ss, face));
        if limits {
            return self.limits(b, up, down, s);
        }
        let t = rule_thickness(s);
        let sup_px = self.px(ss);
        let mut raise = 0.0f32;
        let mut lower = 0.0f32;
        if let Some(u) = &up {
            raise = (0.41 * s)
                .max(b.iasc - 0.386 * sup_px)
                .max(u.idesc + 0.25 * XH * s * 2.0);
        }
        if let Some(d) = &down {
            lower = (0.17 * s)
                .max(b.idesc + 0.05 * s)
                .max(d.iasc - 0.8 * XH * s);
        }
        if let (Some(u), Some(d)) = (&up, &down) {
            let gap = (raise - u.idesc) - (d.iasc - lower);
            if gap < 4.0 * t {
                lower += 4.0 * t - gap;
            }
        }
        // The scripts are a column: the raised one, room, the lowered one.
        let mut kids: Vec<El<S>> = Vec::new();
        let (asc, desc);
        let (mut top, mut bottom) = (0.0f32, 0.0f32);
        match (up, down) {
            (Some(u), Some(d)) => {
                let space = (lower - d.asc) - (-raise + u.desc);
                top = raise + u.asc;
                bottom = lower + d.desc;
                kids.push(u.el);
                kids.push(spacer(space));
                kids.push(d.el);
            }
            (Some(u), None) => {
                top = raise + u.asc;
                bottom = u.desc - raise;
                kids.push(u.el);
            }
            (None, Some(d)) => {
                top = d.asc - lower;
                bottom = lower + d.desc;
                kids.push(d.el);
            }
            (None, None) => {}
        }
        asc = top;
        desc = bottom;
        let column = col().align(Align::Start).children(kids);
        let column = Set::new(column, asc, desc, asc, desc);
        let scripts_asc = column.asc;
        let r = self.row(vec![b, column]);
        // A script column that rises above the base makes the whole higher.
        let _ = scripts_asc;
        Set { class, ..r }
    }

    /// A big operator with its limits above and below it.
    fn limits<S: 'static>(
        &self,
        b: Set<S>,
        up: Option<Set<S>>,
        down: Option<Set<S>>,
        s: f32,
    ) -> Set<S> {
        let gap = 0.12 * s;
        let mut kids: Vec<El<S>> = Vec::new();
        let mut asc = b.asc;
        let mut desc = b.desc;
        let class = b.class;
        let centred = |set: Set<S>| {
            let h = set.h();
            row().h(h).justify(Justify::Center).child(set.el)
        };
        if let Some(u) = up {
            asc += gap + u.h();
            kids.push(centred(u));
        }
        let (bi, bd) = (b.iasc, b.idesc);
        kids.push(centred(b));
        if let Some(d) = down {
            desc += gap + d.h();
            kids.push(centred(d));
        }
        let c = col().align(Align::Stretch).gap(gap).children(kids);
        let c = row().child(c);
        Set::new(c, asc, desc, bi + (asc - bi), bd + (desc - bd)).class(class)
    }

    fn sqrt<S: 'static>(
        &self,
        index: Option<&[Node]>,
        body: &[Node],
        st: Style,
        face: Face,
    ) -> Set<S> {
        let s = self.px(st);
        let b = self.seq::<S>(body, st, face);
        let t = rule_thickness(s);
        let gap = if st == Style::Display {
            0.18 * s
        } else {
            0.12 * s
        };
        let height = t + gap + b.h().max(0.6 * s);
        let width = (0.55 * s).max(0.2 * height);
        let asc = t + gap + b.asc;
        let desc = height - asc;
        let sign = self.radical(width, height, s);
        let inner = col()
            .align(Align::Stretch)
            .gap(gap)
            .h(height)
            .child(el().h(t).fill(self.ink))
            .child(b.el);
        let mut kids: Vec<El<S>> = Vec::new();
        if let Some(i) = index {
            let idx = self.seq::<S>(i, Style::ScriptScript, face);
            let top = (0.4 * height - idx.asc).max(0.0);
            kids.push(
                col()
                    .h(height)
                    .child(idx.el.margin_edges(Edges {
                        top,
                        ..Edges::default()
                    }))
                    .shrink(0.0),
            );
        }
        kids.push(sign);
        kids.push(inner);
        let r = row().align(Align::Start).children(kids);
        Set::new(r, asc, desc, asc, desc)
    }

    /// The sign of a root, `width` by `height` px.
    fn radical<S: 'static>(&self, width: f32, height: f32, s: f32) -> El<S> {
        let sw = rule_thickness(s);
        let svg = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\"><path d=\"M{x0} {y0} L{x1} {y1} L{x2} {y2} L{x3} {y3}\" fill=\"none\" stroke=\"#000\" stroke-width=\"{sw}\" stroke-linejoin=\"miter\" stroke-linecap=\"butt\"/></svg>",
            w = width,
            h = height,
            x0 = 0.5,
            y0 = 0.62 * height,
            x1 = 0.22 * width,
            y1 = 0.54 * height,
            x2 = 0.55 * width,
            y2 = height - sw / 2.0,
            x3 = width,
            y3 = sw / 2.0,
        );
        self.picture(&format!("root {width:.1}x{height:.1}"), &svg, width, height)
    }

    fn picture<S: 'static>(&self, name: &str, svg: &str, w: f32, h: f32) -> El<S> {
        let key = format!("{name}:{svg}");
        let found = {
            let mut cache = self.icons.borrow_mut();
            cache
                .entry(key)
                .or_insert_with(|| Icon::from_svg(name, svg).ok())
                .clone()
        };
        match found {
            Some(i) => icon(i).color(self.ink).el::<S>().size(w, h),
            None => el().size(w, h),
        }
    }

    fn fenced<S: 'static>(
        &self,
        left: Delim,
        right: Delim,
        body: &[Node],
        st: Style,
        face: Face,
    ) -> Set<S> {
        let b = self.seq::<S>(body, st, face);
        self.around(left, right, b, st)
    }

    /// `inner` between delimiters as tall as it is.
    fn around<S: 'static>(&self, left: Delim, right: Delim, inner: Set<S>, st: Style) -> Set<S> {
        let s = self.px(st);
        let axis = AXIS * s;
        let half = (inner.asc - axis).max(inner.desc + axis).max(0.6 * s);
        let height = 2.0 * half + 0.1 * s;
        let mut items: Vec<Set<S>> = Vec::new();
        if left != Delim::None {
            items.push(self.delimiter(left, false, height, s));
            items.push(self.space(0.1 * s));
        }
        items.push(inner);
        if right != Delim::None {
            items.push(self.space(0.1 * s));
            items.push(self.delimiter(right, true, height, s));
        }
        self.row(items)
    }

    fn delimiter<S: 'static>(&self, d: Delim, closing: bool, height: f32, s: f32) -> Set<S> {
        let w = match d {
            Delim::Paren => 0.3 * s,
            Delim::Bracket | Delim::Floor | Delim::Ceil => 0.28 * s,
            Delim::Brace => 0.42 * s,
            Delim::Bar => 0.16 * s,
            Delim::DoubleBar => 0.28 * s,
            Delim::Angle => 0.3 * s,
            Delim::None => 0.0,
        };
        let sw = rule_thickness(s) * 1.1;
        let (wi, hi) = (w, height);
        let path = match d {
            Delim::Paren => format!(
                "M{} 0.5 C{} {} {} {} {} {}",
                wi * 0.85,
                wi * 0.1,
                hi * 0.28,
                wi * 0.1,
                hi * 0.72,
                wi * 0.85,
                hi - 0.5
            ),
            Delim::Bracket => format!(
                "M{} {} H{} V{} H{}",
                wi - sw / 2.0,
                sw / 2.0,
                sw / 2.0 + 0.5,
                hi - sw / 2.0,
                wi - sw / 2.0
            ),
            Delim::Floor => format!(
                "M{} {} H{} V{}",
                wi - sw / 2.0,
                hi - sw / 2.0,
                sw / 2.0 + 0.5,
                0.0
            ),
            Delim::Ceil => format!(
                "M{} {} H{} V{}",
                wi - sw / 2.0,
                sw / 2.0,
                sw / 2.0 + 0.5,
                hi
            ),
            Delim::Brace => format!(
                "M{x1} 0.5 Q{x0} 0.5 {x0} {y1} L{x0} {y2} Q{x0} {ym} 0.5 {ym} Q{x0} {ym} {x0} {y3} L{x0} {y4} Q{x0} {hb} {x1} {hb}",
                x0 = wi * 0.5,
                x1 = wi - 0.5,
                y1 = hi * 0.18,
                y2 = hi * 0.42,
                ym = hi * 0.5,
                y3 = hi * 0.58,
                y4 = hi * 0.82,
                hb = hi - 0.5,
            ),
            Delim::Bar => format!("M{} 0 V{}", wi / 2.0, hi),
            Delim::DoubleBar => format!("M{} 0 V{} M{} 0 V{}", wi * 0.3, hi, wi * 0.7, hi),
            Delim::Angle => format!(
                "M{} 0.5 L{} {} L{} {}",
                wi - 0.5,
                0.5,
                hi / 2.0,
                wi - 0.5,
                hi - 0.5
            ),
            Delim::None => String::new(),
        };
        let flip = if closing {
            format!(" transform=\"matrix(-1 0 0 1 {wi} 0)\"")
        } else {
            String::new()
        };
        let svg = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{wi}\" height=\"{hi}\" viewBox=\"0 0 {wi} {hi}\"><path d=\"{path}\" fill=\"none\" stroke=\"#000\" stroke-width=\"{sw}\"{flip}/></svg>"
        );
        let e = self.picture::<S>(&format!("delimiter {d:?} {closing}"), &svg, wi, hi);
        let axis = AXIS * s;
        Set::new(
            e,
            hi / 2.0 + axis,
            hi / 2.0 - axis,
            hi / 2.0 + axis,
            hi / 2.0 - axis,
        )
    }

    fn matrix<S: 'static>(
        &self,
        rows: &[Vec<Vec<Node>>],
        left: Delim,
        right: Delim,
        align: &str,
        st: Style,
    ) -> Set<S> {
        let s = self.px(st);
        let inner = if st == Style::Display {
            Style::Text
        } else {
            st
        };
        let columns = rows
            .iter()
            .map(Vec::len)
            .max()
            .unwrap_or(0)
            .clamp(1, MAX_MATRIX_CELLS);
        let max_rows = (MAX_MATRIX_CELLS / columns).max(1);
        let rows = &rows[..rows.len().min(max_rows)];
        // Every cell is set; a row is as tall as its tallest cell, on their baselines.
        let mut cells: Vec<Vec<Set<S>>> = rows
            .iter()
            .map(|r| {
                (0..columns)
                    .map(|j| match r.get(j) {
                        Some(c) => self.seq(c, inner, Face::Italic),
                        None => Set::new(el().w(0.0), 0.0, 0.0, 0.0, 0.0),
                    })
                    .collect()
            })
            .collect();
        let row_asc: Vec<f32> = cells
            .iter()
            .map(|r| r.iter().map(|c| c.asc).fold(0.0, f32::max))
            .collect();
        let row_desc: Vec<f32> = cells
            .iter()
            .map(|r| r.iter().map(|c| c.desc).fold(0.0, f32::max))
            .collect();
        let row_gap = 0.3 * s;
        let height: f32 = row_asc
            .iter()
            .zip(&row_desc)
            .map(|(a, d)| a + d)
            .sum::<f32>()
            + row_gap * (rows.len().saturating_sub(1)) as f32;
        let mut cols: Vec<El<S>> = Vec::with_capacity(columns);
        let letters: Vec<char> = align.chars().collect();
        for j in (0..columns).rev() {
            let how = letters
                .get(j % letters.len().max(1))
                .copied()
                .unwrap_or('c');
            let a = match how {
                'l' => Align::Start,
                'r' => Align::End,
                _ => Align::Center,
            };
            let mut kids: Vec<El<S>> = Vec::with_capacity(cells.len());
            for (i, r) in cells.iter_mut().enumerate() {
                let c = r.remove(j);
                kids.push(c.el.margin_edges(Edges {
                    top: row_asc[i] - c.asc,
                    bottom: row_desc[i] - c.desc,
                    ..Edges::default()
                }));
            }
            cols.push(col().align(a).gap(row_gap).h(height).children(kids));
        }
        cols.reverse();
        // Columns in an aligned block touch; in a matrix they have a gap.
        let gap = if align == "rl" { 0.28 * s } else { 1.0 * s };
        let axis = AXIS * s;
        let body = Set::new(
            row().gap(gap).align(Align::Start).children(cols),
            height / 2.0 + axis,
            height / 2.0 - axis,
            height / 2.0 + axis,
            height / 2.0 - axis,
        );
        let mut r = self.around(left, right, body, st);
        r.class = Class::Ord;
        r
    }

    fn accent<S: 'static>(&self, kind: Accent, body: &[Node], st: Style, face: Face) -> Set<S> {
        let s = self.px(st);
        let b = self.seq::<S>(body, st, face);
        let t = rule_thickness(s);
        match kind {
            Accent::Bar | Accent::Over | Accent::Under => {
                let gap = 0.1 * s;
                let (asc, desc) = if kind == Accent::Under {
                    (b.asc, b.desc + gap + t)
                } else {
                    (b.asc + gap + t, b.desc)
                };
                let (ia, id) = (b.iasc, b.idesc);
                let rule = el().h(t).fill(self.ink);
                let c = if kind == Accent::Under {
                    col().align(Align::Stretch).gap(gap).child(b.el).child(rule)
                } else {
                    col().align(Align::Stretch).gap(gap).child(rule).child(b.el)
                };
                Set::new(row().child(c), asc, desc, ia + gap + t, id)
            }
            _ => {
                let h = 0.28 * s;
                let w = 0.5 * s;
                let gap = 0.02 * s;
                let svg = accent_svg(kind, w, h, t);
                let mark = self.picture::<S>(&format!("accent {kind:?}"), &svg, w, h);
                let (ia, id) = (b.iasc, b.idesc);
                let asc = b.asc.min(b.iasc + 0.1 * s) + h + gap;
                // Over the ink of the base, not the top of its line box: the box is moved up
                // the other way so that the baseline stays.
                let lift = (b.asc - b.iasc - 0.1 * s).max(0.0);
                let total = h + gap + b.h() - lift;
                let desc = b.desc;
                let c = col()
                    .align(Align::Center)
                    .child(mark)
                    .child(spacer_el(gap))
                    .child(b.el.margin_edges(Edges {
                        top: -lift,
                        ..Edges::default()
                    }));
                let _ = asc;
                Set::new(row().child(c), total - desc, desc, ia + h + gap, id)
            }
        }
    }
}

fn accent_svg(kind: Accent, w: f32, h: f32, t: f32) -> String {
    let body = match kind {
        Accent::Hat => format!(
            "<path d=\"M{} {} L{} {} L{} {}\" fill=\"none\" stroke=\"#000\" stroke-width=\"{t}\" stroke-linejoin=\"miter\"/>",
            0.5,
            h - 0.5,
            w / 2.0,
            0.5,
            w - 0.5,
            h - 0.5
        ),
        Accent::Tilde => format!(
            "<path d=\"M{} {} C{} {} {} {} {} {} S{} {} {} {}\" fill=\"none\" stroke=\"#000\" stroke-width=\"{t}\"/>",
            0.5,
            h * 0.75,
            w * 0.2,
            0.0,
            w * 0.35,
            0.0,
            w * 0.5,
            h * 0.5,
            w * 0.8,
            h,
            w - 0.5,
            h * 0.25
        ),
        Accent::Vec => format!(
            "<path d=\"M{} {} H{} M{} {} L{} {} L{} {}\" fill=\"none\" stroke=\"#000\" stroke-width=\"{t}\" stroke-linejoin=\"miter\"/>",
            0.5,
            h / 2.0,
            w - 0.5,
            w - h * 0.5,
            0.5,
            w - 0.5,
            h / 2.0,
            w - h * 0.5,
            h - 0.5
        ),
        Accent::Dot => format!(
            "<circle cx=\"{}\" cy=\"{}\" r=\"{}\"/>",
            w / 2.0,
            h / 2.0,
            (h * 0.22).max(t)
        ),
        _ => format!(
            "<circle cx=\"{}\" cy=\"{}\" r=\"{r}\"/><circle cx=\"{}\" cy=\"{}\" r=\"{r}\"/>",
            w * 0.35,
            h / 2.0,
            w * 0.65,
            h / 2.0,
            r = (h * 0.22).max(t)
        ),
    };
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\">{body}</svg>"
    )
}

fn spacer<S: 'static>(h: f32) -> El<S> {
    spacer_el(h)
}

fn spacer_el<S: 'static>(h: f32) -> El<S> {
    // A negative height is not a size: boxes that overlap are moved by margins.
    el().h(h.max(0.0)).shrink(0.0)
}

/// How much room, in em, goes between two pieces of these kinds.
fn room(left: Class, right: Class) -> f32 {
    const THIN: f32 = 0.167;
    const MEDIUM: f32 = 0.222;
    const THICK: f32 = 0.278;
    use Class::*;
    if left == Rel && matches!(right, Rel | Close | Punct) {
        return 0.0;
    }
    if right == Rel && matches!(left, Open | Punct) {
        return 0.0;
    }
    if left == Rel || right == Rel {
        return THICK;
    }
    if left == Bin || right == Bin {
        return MEDIUM;
    }
    if left == Punct {
        return THIN;
    }
    if (left == Op && !matches!(right, Punct | Close))
        || (right == Op && !matches!(left, Open | Punct))
    {
        return THIN;
    }
    0.0
}

fn class_of(n: &Node) -> Class {
    match n {
        Node::Sym(_, c) | Node::Text(_, _, c, _) => *c,
        Node::Big(..) => Class::Op,
        Node::Script { base, .. } => class_of(base),
        _ => Class::Ord,
    }
}

/// The pieces to draw on the line, and the tags of the equation, wherever in it they are.
fn extract_tag(nodes: &[Node]) -> (Vec<Node>, Vec<String>) {
    let mut found = Vec::new();
    tags(nodes, &mut found);
    let drawn = nodes.iter().filter(|n| !matches!(n, Node::Tag(_)));
    (drawn.cloned().collect(), found)
}

fn tags(nodes: &[Node], out: &mut Vec<String>) {
    for n in nodes {
        match n {
            Node::Tag(label) => {
                let label = label.trim();
                if !label.is_empty() {
                    out.push(label.to_string());
                }
            }
            Node::Group(g)
            | Node::Styled(_, g)
            | Node::Accent(_, g)
            | Node::Boxed(g)
            | Node::Colored(_, g)
            | Node::LeftRight { body: g, .. } => tags(g, out),
            Node::Frac(a, b, _) => {
                tags(a, out);
                tags(b, out);
            }
            Node::Script { base, sup, sub } => {
                tags(std::slice::from_ref(base.as_ref()), out);
                tags(sup.as_deref().unwrap_or_default(), out);
                tags(sub.as_deref().unwrap_or_default(), out);
            }
            Node::Sqrt { index, body } => {
                tags(index.as_deref().unwrap_or_default(), out);
                tags(body, out);
            }
            Node::Matrix { rows, .. } => rows.iter().flatten().for_each(|cell| tags(cell, out)),
            Node::Var(_)
            | Node::Num(_)
            | Node::Sym(..)
            | Node::Text(..)
            | Node::Big(..)
            | Node::Space(_)
            | Node::Raw(_) => {}
        }
    }
}

fn format_eq_tag(raw: &str) -> String {
    let t = raw.trim();
    if t.starts_with('(') || t.starts_with('[') {
        t.to_string()
    } else {
        format!("({t})")
    }
}

/// Renders a standalone display LaTeX formula as a centered, horizontally scrollable element.
/// Optional `font_size` overrides the default (`1.15 * theme.text.md.size`); optional
/// `equation_tag` overrides any `\tag{...}` inside `tex`.
pub fn render_display<S: 'static>(
    tex: &str,
    key: impl Into<Key>,
    font_size: Option<f32>,
    equation_tag: Option<&str>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let k = key.into();
    let k_str = k.as_str().to_string();
    let (clean, _) = strip_delimiters(tex);
    render_display_inner(
        clean,
        k_str,
        t,
        t.colors.text_strong,
        font_size,
        equation_tag,
    )
}

/// Renders a standalone inline LaTeX formula as a single serif run element.
pub fn render_inline<S: 'static>(
    tex: &str,
    key: impl Into<Key>,
    font_size: Option<f32>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let (clean, _) = strip_delimiters(tex);
    let size = font_size.unwrap_or(t.text.md.size);
    let Some(pieces) = inline(clean) else {
        return rich([span(clean.to_string()).mono()])
            .key(key)
            .font_size(size)
            .color(t.colors.text_muted);
    };
    let spans: Vec<_> = pieces
        .into_iter()
        .map(|(txt, italic)| {
            let sp = span(txt).serif();
            if italic { sp.italic() } else { sp }
        })
        .collect();
    rich(spans)
        .key(key)
        .role(Role::Image)
        .label(clean.trim())
        .font_size(size)
        .color(t.colors.text_strong)
}

fn render_display_inner<S: 'static>(
    tex: &str,
    key: String,
    t: &Theme,
    ink: Color,
    font_size: Option<f32>,
    explicit_tag: Option<&str>,
) -> El<S> {
    let Some(raw_nodes) = parse(tex) else {
        return rich([span(tex.to_string()).mono()])
            .key(key)
            .font_size(t.text.sm.size)
            .line_height(t.text.sm.line)
            .color(t.colors.text_muted);
    };
    let (nodes, parsed_tags) = extract_tag(&raw_nodes);
    let eq_tag = explicit_tag
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(format_eq_tag)
        .or_else(|| {
            let tags: Vec<String> = parsed_tags.iter().map(|t| format_eq_tag(t)).collect();
            (!tags.is_empty()).then(|| tags.join(", "))
        });
    let size = font_size.unwrap_or(t.text.md.size * 1.15);
    let lay = Laying {
        size,
        ink,
        bold: t.text.weight.bold,
        theme: t,
        icons: std::cell::RefCell::new(HashMap::new()),
    };
    let set = lay.seq::<S>(&nodes, Style::Display, Face::Italic);
    let pad = (t.prose.gap * 0.5).max(4.0);
    let mut body = row()
        .key(format!("{key}/set"))
        .child(el().grow(1.0).w(0.0))
        .child(set.el)
        .child(el().grow(1.0).w(0.0));
    if let Some(tag_txt) = eq_tag {
        body = body.align(Align::Center).child(
            rich([span(tag_txt).serif()])
                .font_size(t.text.sm.size)
                .color(t.colors.text_muted)
                .wrap(false)
                .shrink(0.0)
                .unselectable(),
        );
    }
    col()
        .key(key)
        .role(Role::Image)
        .label(tex.trim())
        .pad_xy(0.0, pad)
        .scroll_x()
        .child(body)
}

/// A block formula as elements, centred in the width of the message, or scrolling along x when it
/// is wider. Text that is not a formula (too long) is shown as it is.
pub(crate) fn display<S: 'static>(tex: &str, key: String, cx: &Ctx<S>) -> El<S> {
    render_display_inner(tex, key, cx.t, cx.ink, None, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn ast_depth(nodes: &[Node]) -> usize {
        nodes
            .iter()
            .map(|n| match n {
                Node::Group(g)
                | Node::Styled(_, g)
                | Node::Accent(_, g)
                | Node::Boxed(g)
                | Node::Colored(_, g) => 1 + ast_depth(g),
                Node::Frac(a, b, _) => 1 + ast_depth(a).max(ast_depth(b)),
                Node::Script { base, sup, sub } => {
                    let b = ast_depth(std::slice::from_ref(base.as_ref()));
                    let sp = sup.as_deref().map_or(0, ast_depth);
                    let sb = sub.as_deref().map_or(0, ast_depth);
                    1 + b.max(sp).max(sb)
                }
                Node::Sqrt { index, body } => {
                    let idx = index.as_deref().map_or(0, ast_depth);
                    1 + idx.max(ast_depth(body))
                }
                Node::Matrix { rows, .. } => {
                    1 + rows
                        .iter()
                        .flat_map(|r| r.iter())
                        .map(|c| ast_depth(c))
                        .max()
                        .unwrap_or(0)
                }
                Node::LeftRight { body, .. } => 1 + ast_depth(body),
                _ => 1,
            })
            .max()
            .unwrap_or(0)
    }

    #[test]
    fn inline_nested_scripts_and_sqrt_finish_in_linear_time() {
        let nested_scripts = format!("{}a{}", "a^{".repeat(14), "}".repeat(14));
        let t0 = Instant::now();
        let pieces = inline(&nested_scripts).expect("nested scripts produce inline pieces");
        assert!(
            t0.elapsed().as_secs() < 2,
            "nested scripts took {:?}",
            t0.elapsed()
        );
        assert!(!pieces.is_empty());

        // Nested 124-byte a^{...} wrapping \sqrt[a^{...}]{x} that previously caused O(3^28) hang.
        let nested_combo = format!(
            "{}\\sqrt[{}a{}]{{x}}{}",
            "a^{".repeat(13),
            "a^{".repeat(13),
            "}".repeat(13),
            "}".repeat(13)
        );
        assert!(nested_combo.len() <= 130, "len={}", nested_combo.len());
        let t1 = Instant::now();
        let pieces = inline(&nested_combo).expect("combo produces inline pieces");
        assert!(t1.elapsed().as_secs() < 2, "combo took {:?}", t1.elapsed());
        assert!(!pieces.is_empty());

        // Nested \overline must not exponentially amplify combining marks.
        let over = format!("{}abcd{}", "\\overline{".repeat(13), "}".repeat(13));
        let t2 = Instant::now();
        let pieces = inline(&over).expect("overlined text produces inline pieces");
        assert!(
            t2.elapsed().as_secs() < 2,
            "nested overline took {:?}",
            t2.elapsed()
        );
        let total_chars: usize = pieces.iter().map(|(s, _)| s.chars().count()).sum();
        assert!(total_chars <= MAX_INLINE_WORK);
    }

    #[test]
    fn sqrt_index_and_braceless_commands_enforce_max_depth() {
        let sqrt_spam = "\\sqrt[".repeat(1000);
        let t0 = Instant::now();
        let nodes = parse(&sqrt_spam).expect("within MAX_LEN");
        assert!(
            t0.elapsed().as_secs() < 2,
            "sqrt spam took {:?}",
            t0.elapsed()
        );
        assert!(
            ast_depth(&nodes) <= MAX_DEPTH + 2,
            "depth={}",
            ast_depth(&nodes)
        );

        let hat_spam = "\\hat".repeat(1499);
        let nodes = parse(&hat_spam).expect("within MAX_LEN");
        assert!(
            ast_depth(&nodes) <= MAX_DEPTH + 2,
            "hat depth={}",
            ast_depth(&nodes)
        );
        let _ = inline(&hat_spam);

        let frac_spam = "\\frac1".repeat(999);
        let nodes = parse(&frac_spam).expect("within MAX_LEN");
        assert!(
            ast_depth(&nodes) <= MAX_DEPTH + 2,
            "frac depth={}",
            ast_depth(&nodes)
        );
        assert!(inline(&frac_spam).is_some());

        let script_chain = format!("a{}", "^2".repeat(1500));
        let nodes = parse(&script_chain).expect("within MAX_LEN");
        assert!(
            ast_depth(&nodes) <= MAX_DEPTH + 2,
            "script chain depth={}",
            ast_depth(&nodes)
        );
        assert!(inline(&script_chain).is_some());

        // Normal indexed root still parses and renders identically.
        let cube = inline("\\sqrt[3]{8}").unwrap();
        let text: String = cube.into_iter().map(|(s, _)| s).collect();
        assert_eq!(text, "∛8");
    }

    #[test]
    fn matrix_environment_bounds_cells_and_separators() {
        let oom_matrix = format!(
            "\\begin{{matrix}}{}{}",
            "&".repeat(2000),
            "\\\\".repeat(1990)
        );
        let nodes = parse(&oom_matrix).expect("within MAX_LEN");
        let Some(Node::Matrix { rows, .. }) = nodes.first() else {
            panic!("expected matrix node: {nodes:?}");
        };
        let max_cols = rows.iter().map(Vec::len).max().unwrap_or(0);
        assert!(
            rows.len() * max_cols <= MAX_MATRIX_CELLS,
            "rows={} cols={max_cols} exceeds {MAX_MATRIX_CELLS}",
            rows.len()
        );

        let rect_matrix = format!("\\begin{{matrix}}{}{}", "&".repeat(50), "\\\\".repeat(500));
        let nodes = parse(&rect_matrix).expect("within MAX_LEN");
        let Some(Node::Matrix { rows, .. }) = nodes.first() else {
            panic!("expected matrix node: {nodes:?}");
        };
        let max_cols = rows.iter().map(Vec::len).max().unwrap_or(0);
        assert!(
            rows.len() * max_cols <= MAX_MATRIX_CELLS,
            "rows={} cols={max_cols} exceeds {MAX_MATRIX_CELLS}",
            rows.len()
        );

        // Normal matrix preserves all rows and columns.
        let ok = parse("\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}").unwrap();
        let Some(Node::Matrix { rows, .. }) = ok.first() else {
            panic!("expected matrix");
        };
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].len(), 2);
        assert_eq!(rows[1].len(), 2);
    }

    #[test]
    fn boxed_color_tag_and_strip_delimiters_work() {
        assert_eq!(strip_delimiters("$$E = mc^2$$"), ("E = mc^2", Some(true)));
        assert_eq!(strip_delimiters(r"\[x^2 + 1\]"), ("x^2 + 1", Some(true)));
        assert_eq!(strip_delimiters(r"\(a + b\)"), ("a + b", Some(false)));
        assert_eq!(strip_delimiters("$y$"), ("y", Some(false)));
        assert_eq!(strip_delimiters("x + y"), ("x + y", None));

        let nodes = parse(r"\boxed{\color{accent}{e^{i\pi} + 1 = 0}} \tag{1}").unwrap();
        let (clean, tag) = extract_tag(&nodes);
        assert_eq!(tag, ["1"]);
        assert!(matches!(clean.first(), Some(Node::Boxed(_))));

        let inline_txt: String = inline_pieces(r"\(\boxed{a^2 + b^2 = c^2}\)")
            .unwrap()
            .into_iter()
            .map(|(s, _)| s)
            .collect();
        assert!(inline_txt.starts_with('[') && inline_txt.ends_with(']'));
        assert!(inline_txt.contains("a²"));
    }
}
