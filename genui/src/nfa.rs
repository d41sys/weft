//! Pure-Rust bounded Thompson NFA matcher for form `pattern` validation.
//!
//! Enforces hard compile-time and runtime limits (`MAX_PATTERN_BYTES`, `MAX_PATTERN_STATES`,
//! `MAX_INPUT_CHARS`) and simulates the NFA using a single `u64` active-state bitset,
//! guaranteeing worst-case linear time `O(n)` with zero backtracking and zero ReDoS risk.

/// Maximum pattern byte length accepted by [`Pattern::compile`].
pub const MAX_PATTERN_BYTES: usize = 128;
/// Maximum number of NFA states (fits inside one `u64` bitset).
pub const MAX_PATTERN_STATES: usize = 64;
/// Maximum input length in Unicode scalar values checked by [`Pattern::try_is_match`].
pub const MAX_INPUT_CHARS: usize = 1_024;
/// Maximum AST compiler operations permitted while lowering a pattern to NFA states.
pub const MAX_COMPILE_STEPS: usize = 256;

/// Compilation or matching error returned by [`Pattern`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NfaError {
    /// Pattern exceeded [`MAX_PATTERN_BYTES`].
    PatternTooLong,
    /// Compiled NFA exceeded [`MAX_PATTERN_STATES`] states.
    StateLimitExceeded,
    /// Input exceeded [`MAX_INPUT_CHARS`].
    InputTooLong,
    /// Pattern used unsupported regex features such as backreferences or lookarounds.
    UnsupportedSyntax(String),
    /// Pattern had invalid syntax (unclosed group, bad class range, invalid quantifier).
    InvalidSyntax(String),
}

#[derive(Clone, Debug)]
enum ClassItem {
    Single(char),
    Range(char, char),
    Digit(bool),
    Word(bool),
    Space(bool),
}

#[derive(Clone, Debug)]
enum CharMatcher {
    Literal(char),
    AnyExceptNewline,
    Digit(bool),
    Word(bool),
    Space(bool),
    Class {
        negated: bool,
        items: Vec<ClassItem>,
    },
}

impl CharMatcher {
    fn matches(&self, ch: char) -> bool {
        match self {
            CharMatcher::Literal(c) => ch == *c,
            CharMatcher::AnyExceptNewline => ch != '\n',
            CharMatcher::Digit(neg) => ch.is_ascii_digit() ^ *neg,
            CharMatcher::Word(neg) => (ch.is_ascii_alphanumeric() || ch == '_') ^ *neg,
            CharMatcher::Space(neg) => ch.is_ascii_whitespace() ^ *neg,
            CharMatcher::Class { negated, items } => {
                let mut matched = false;
                for item in items {
                    let hit = match item {
                        ClassItem::Single(c) => ch == *c,
                        ClassItem::Range(a, b) => ch >= *a && ch <= *b,
                        ClassItem::Digit(neg) => ch.is_ascii_digit() ^ *neg,
                        ClassItem::Word(neg) => (ch.is_ascii_alphanumeric() || ch == '_') ^ *neg,
                        ClassItem::Space(neg) => ch.is_ascii_whitespace() ^ *neg,
                    };
                    if hit {
                        matched = true;
                        break;
                    }
                }
                matched ^ *negated
            }
        }
    }
}

#[derive(Clone, Debug)]
enum Ast {
    Empty,
    Matcher(CharMatcher),
    AnchorStart,
    AnchorEnd,
    Seq(Vec<Ast>),
    Alt(Vec<Ast>),
    Repeat {
        inner: Box<Ast>,
        min: usize,
        max: Option<usize>,
    },
}

#[derive(Clone, Debug)]
enum State {
    Match { matcher: CharMatcher, out: u8 },
    Epsilon(u8),
    Split(u8, u8),
    AnchorStart(u8),
    AnchorEnd(u8),
    Accept,
}

/// Compiled bounded linear-time Thompson NFA pattern.
#[derive(Clone, Debug)]
pub struct Pattern {
    start: u8,
    accept: u8,
    states: Vec<State>,
}

impl Pattern {
    /// Compiles a pattern string into a bounded 64-state Thompson NFA.
    pub fn compile(pattern: &str) -> Result<Self, NfaError> {
        if pattern.len() > MAX_PATTERN_BYTES {
            return Err(NfaError::PatternTooLong);
        }
        let chars: Vec<char> = pattern.chars().collect();
        let mut parser = RegexParser {
            chars: &chars,
            pos: 0,
            depth: 0,
        };
        let ast = parser.parse_alt()?;
        if parser.pos < chars.len() {
            return Err(NfaError::InvalidSyntax(format!(
                "unexpected '{}'",
                chars[parser.pos]
            )));
        }
        let mut compiler = Compiler {
            states: Vec::new(),
            compile_steps: 0,
        };
        let accept = compiler.push_state(State::Accept)?;
        let start = compiler.compile(&ast, accept)?;
        Ok(Self {
            start,
            accept,
            states: compiler.states,
        })
    }

    /// Returns the number of compiled NFA states (`<= MAX_PATTERN_STATES`).
    pub fn state_count(&self) -> usize {
        self.states.len()
    }

    /// Returns `true` if `input` matches the compiled pattern.
    ///
    /// Returns `false` if `input` exceeds [`MAX_INPUT_CHARS`].
    pub fn is_match(&self, input: &str) -> bool {
        self.try_is_match(input).unwrap_or(false)
    }

    /// Evaluates the NFA against `input`, returning [`NfaError::InputTooLong`] when `input`
    /// exceeds [`MAX_INPUT_CHARS`] Unicode scalar values.
    pub fn try_is_match(&self, input: &str) -> Result<bool, NfaError> {
        let mut chars = Vec::new();
        for ch in input.chars() {
            if chars.len() >= MAX_INPUT_CHARS {
                return Err(NfaError::InputTooLong);
            }
            chars.push(ch);
        }

        let start_bit = state_bit(self.start);
        let accept_bit = state_bit(self.accept);
        let len = chars.len();

        let mut active = self.epsilon_closure(start_bit, true, len == 0);
        if (active & accept_bit) != 0 {
            return Ok(true);
        }

        for (idx, &ch) in chars.iter().enumerate() {
            let mut next = 0u64;
            let mut rem = active;
            while rem != 0 {
                let s = rem.trailing_zeros() as usize;
                rem &= rem - 1;
                if let Some(State::Match { matcher, out }) = self.states.get(s)
                    && matcher.matches(ch)
                {
                    next |= state_bit(*out);
                }
            }
            // Allow unanchored matches to start at any position `idx + 1`.
            // Patterns anchored with `^` carry `AnchorStart`, which only fires when `at_start`.
            let at_end = idx + 1 == len;
            active = self.epsilon_closure(next | start_bit, false, at_end);
            if (active & accept_bit) != 0 {
                return Ok(true);
            }
        }

        Ok((active & accept_bit) != 0)
    }

    fn epsilon_closure(&self, mut mask: u64, at_start: bool, at_end: bool) -> u64 {
        // Monotonic fixed-point iteration over a 64-bit state set:
        // strictly terminates in at most 64 iterations even for nullable loops `(a*)*` or `(|)*`.
        loop {
            let mut next = mask;
            let mut rem = mask;
            while rem != 0 {
                let s = rem.trailing_zeros() as usize;
                rem &= rem - 1;
                let Some(state) = self.states.get(s) else {
                    continue;
                };
                match state {
                    State::Epsilon(t) => next |= state_bit(*t),
                    State::Split(a, b) => {
                        next |= state_bit(*a) | state_bit(*b);
                    }
                    State::AnchorStart(t) if at_start => next |= state_bit(*t),
                    State::AnchorEnd(t) if at_end => next |= state_bit(*t),
                    _ => {}
                }
            }
            if next == mask {
                return mask;
            }
            mask = next;
        }
    }
}

#[inline]
fn state_bit(idx: u8) -> u64 {
    if (idx as usize) < MAX_PATTERN_STATES {
        1u64 << idx
    } else {
        0
    }
}

struct RegexParser<'a> {
    chars: &'a [char],
    pos: usize,
    depth: usize,
}

impl<'a> RegexParser<'a> {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn next_char(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.pos += 1;
        Some(ch)
    }

    fn parse_alt(&mut self) -> Result<Ast, NfaError> {
        let mut branches = vec![self.parse_seq()?];
        while self.peek() == Some('|') {
            self.pos += 1;
            branches.push(self.parse_seq()?);
        }
        if branches.len() == 1 {
            Ok(branches.pop().unwrap_or(Ast::Empty))
        } else {
            Ok(Ast::Alt(branches))
        }
    }

    fn parse_seq(&mut self) -> Result<Ast, NfaError> {
        let mut items = Vec::new();
        while let Some(ch) = self.peek() {
            if ch == ')' || ch == '|' {
                break;
            }
            items.push(self.parse_quantified()?);
        }
        match items.len() {
            0 => Ok(Ast::Empty),
            1 => Ok(items.pop().unwrap_or(Ast::Empty)),
            _ => Ok(Ast::Seq(items)),
        }
    }

    fn parse_quantified(&mut self) -> Result<Ast, NfaError> {
        let mut atom = self.parse_atom()?;
        if let Some(ch) = self.peek() {
            let quant = match ch {
                '*' => {
                    self.pos += 1;
                    Some((0, None))
                }
                '+' => {
                    self.pos += 1;
                    Some((1, None))
                }
                '?' => {
                    self.pos += 1;
                    Some((0, Some(1)))
                }
                '{' => Some(self.parse_bounded_quantifier()?),
                _ => None,
            };
            if let Some((min, max)) = quant {
                // Optional lazy marker (`*?`, `+?`, `??`, `{m,n}?`): identical match predicate.
                if self.peek() == Some('?') {
                    self.pos += 1;
                }
                // Reject ungrouped chained quantifiers such as `(){64}{64}` or `a+*`.
                if matches!(self.peek(), Some('*' | '+' | '?' | '{')) {
                    return Err(NfaError::InvalidSyntax(
                        "chained quantifiers are not supported".to_string(),
                    ));
                }
                // Collapse zero-width or zero-count repeats directly to `Ast::Empty`.
                if matches!(atom, Ast::Empty) || (min == 0 && max == Some(0)) {
                    atom = Ast::Empty;
                } else {
                    atom = Ast::Repeat {
                        inner: Box::new(atom),
                        min,
                        max,
                    };
                }
            }
        }
        Ok(atom)
    }

    fn parse_bounded_quantifier(&mut self) -> Result<(usize, Option<usize>), NfaError> {
        self.pos += 1; // consume '{'
        let min = self.parse_small_uint()?;
        if min > MAX_PATTERN_STATES {
            return Err(NfaError::StateLimitExceeded);
        }
        match self.peek() {
            Some('}') => {
                self.pos += 1;
                Ok((min, Some(min)))
            }
            Some(',') => {
                self.pos += 1;
                if self.peek() == Some('}') {
                    self.pos += 1;
                    Ok((min, None))
                } else {
                    let max = self.parse_small_uint()?;
                    if max > MAX_PATTERN_STATES {
                        return Err(NfaError::StateLimitExceeded);
                    }
                    if max < min {
                        return Err(NfaError::InvalidSyntax("quantifier max < min".to_string()));
                    }
                    if self.next_char() != Some('}') {
                        return Err(NfaError::InvalidSyntax(
                            "expected '}' to close quantifier".to_string(),
                        ));
                    }
                    Ok((min, Some(max)))
                }
            }
            _ => Err(NfaError::InvalidSyntax(
                "malformed '{m,n}' quantifier".to_string(),
            )),
        }
    }

    fn parse_small_uint(&mut self) -> Result<usize, NfaError> {
        let start = self.pos;
        let mut val = 0usize;
        while let Some(ch) = self.peek() {
            if let Some(d) = ch.to_digit(10) {
                self.pos += 1;
                val = val.saturating_mul(10).saturating_add(d as usize);
            } else {
                break;
            }
        }
        if self.pos == start {
            return Err(NfaError::InvalidSyntax(
                "expected integer in quantifier".to_string(),
            ));
        }
        Ok(val)
    }

    fn parse_atom(&mut self) -> Result<Ast, NfaError> {
        let ch = self
            .next_char()
            .ok_or_else(|| NfaError::InvalidSyntax("unexpected end of pattern".to_string()))?;
        match ch {
            '^' => Ok(Ast::AnchorStart),
            '$' => Ok(Ast::AnchorEnd),
            '.' => Ok(Ast::Matcher(CharMatcher::AnyExceptNewline)),
            '(' => {
                self.depth += 1;
                if self.depth > 16 {
                    return Err(NfaError::StateLimitExceeded);
                }
                if self.peek() == Some('?') {
                    self.pos += 1;
                    match self.peek() {
                        Some(':') => {
                            self.pos += 1; // non-capturing group (?:...)
                        }
                        _ => {
                            return Err(NfaError::UnsupportedSyntax(
                                "lookarounds and inline flags are not supported".to_string(),
                            ));
                        }
                    }
                }
                let inner = self.parse_alt()?;
                if self.next_char() != Some(')') {
                    return Err(NfaError::InvalidSyntax("unclosed '('".to_string()));
                }
                self.depth -= 1;
                Ok(inner)
            }
            '[' => self.parse_class(),
            '\\' => self.parse_escape(),
            '*' | '+' | '?' | '{' => Err(NfaError::InvalidSyntax(format!(
                "quantifier '{ch}' without preceding atom"
            ))),
            literal => Ok(Ast::Matcher(CharMatcher::Literal(literal))),
        }
    }

    fn parse_escape(&mut self) -> Result<Ast, NfaError> {
        let ch = self
            .next_char()
            .ok_or_else(|| NfaError::InvalidSyntax("trailing '\\'".to_string()))?;
        match ch {
            'd' => Ok(Ast::Matcher(CharMatcher::Digit(false))),
            'D' => Ok(Ast::Matcher(CharMatcher::Digit(true))),
            'w' => Ok(Ast::Matcher(CharMatcher::Word(false))),
            'W' => Ok(Ast::Matcher(CharMatcher::Word(true))),
            's' => Ok(Ast::Matcher(CharMatcher::Space(false))),
            'S' => Ok(Ast::Matcher(CharMatcher::Space(true))),
            'n' => Ok(Ast::Matcher(CharMatcher::Literal('\n'))),
            'r' => Ok(Ast::Matcher(CharMatcher::Literal('\r'))),
            't' => Ok(Ast::Matcher(CharMatcher::Literal('\t'))),
            '1'..='9' => Err(NfaError::UnsupportedSyntax(
                "backreferences are not supported".to_string(),
            )),
            other => Ok(Ast::Matcher(CharMatcher::Literal(other))),
        }
    }

    fn parse_class(&mut self) -> Result<Ast, NfaError> {
        let negated = if self.peek() == Some('^') {
            self.pos += 1;
            true
        } else {
            false
        };
        let mut items = Vec::new();
        let mut first = true;
        while let Some(ch) = self.peek() {
            if ch == ']' && !first {
                self.pos += 1;
                return Ok(Ast::Matcher(CharMatcher::Class { negated, items }));
            }
            first = false;
            let item = self.parse_class_atom()?;
            if self.peek() == Some('-') && self.chars.get(self.pos + 1).copied() != Some(']') {
                self.pos += 1; // consume '-'
                let end_item = self.parse_class_atom()?;
                match (item, end_item) {
                    (ClassItem::Single(a), ClassItem::Single(b)) if a <= b => {
                        items.push(ClassItem::Range(a, b));
                    }
                    _ => {
                        return Err(NfaError::InvalidSyntax(
                            "invalid character class range".to_string(),
                        ));
                    }
                }
            } else {
                items.push(item);
            }
        }
        Err(NfaError::InvalidSyntax(
            "unclosed character class '['".to_string(),
        ))
    }

    fn parse_class_atom(&mut self) -> Result<ClassItem, NfaError> {
        let ch = self.next_char().ok_or_else(|| {
            NfaError::InvalidSyntax("unexpected end of character class".to_string())
        })?;
        if ch == '\\' {
            let esc = self.next_char().ok_or_else(|| {
                NfaError::InvalidSyntax("trailing '\\' in character class".to_string())
            })?;
            match esc {
                'd' => Ok(ClassItem::Digit(false)),
                'D' => Ok(ClassItem::Digit(true)),
                'w' => Ok(ClassItem::Word(false)),
                'W' => Ok(ClassItem::Word(true)),
                's' => Ok(ClassItem::Space(false)),
                'S' => Ok(ClassItem::Space(true)),
                'n' => Ok(ClassItem::Single('\n')),
                'r' => Ok(ClassItem::Single('\r')),
                't' => Ok(ClassItem::Single('\t')),
                other => Ok(ClassItem::Single(other)),
            }
        } else {
            Ok(ClassItem::Single(ch))
        }
    }
}

struct Compiler {
    states: Vec<State>,
    compile_steps: usize,
}

impl Compiler {
    fn push_state(&mut self, state: State) -> Result<u8, NfaError> {
        if self.states.len() >= MAX_PATTERN_STATES {
            return Err(NfaError::StateLimitExceeded);
        }
        let id = self.states.len() as u8;
        self.states.push(state);
        Ok(id)
    }

    fn compile(&mut self, ast: &Ast, next: u8) -> Result<u8, NfaError> {
        self.compile_steps += 1;
        if self.compile_steps > MAX_COMPILE_STEPS {
            return Err(NfaError::StateLimitExceeded);
        }
        match ast {
            Ast::Empty => Ok(next),
            Ast::Matcher(m) => self.push_state(State::Match {
                matcher: m.clone(),
                out: next,
            }),
            Ast::AnchorStart => self.push_state(State::AnchorStart(next)),
            Ast::AnchorEnd => self.push_state(State::AnchorEnd(next)),
            Ast::Seq(items) => {
                let mut target = next;
                for item in items.iter().rev() {
                    target = self.compile(item, target)?;
                }
                Ok(target)
            }
            Ast::Alt(branches) => {
                let mut iter = branches.iter().rev();
                let Some(last) = iter.next() else {
                    return Ok(next);
                };
                let mut acc = self.compile(last, next)?;
                for branch in iter {
                    let left = self.compile(branch, next)?;
                    acc = self.push_state(State::Split(left, acc))?;
                }
                Ok(acc)
            }
            Ast::Repeat { inner, min, max } => {
                if matches!(inner.as_ref(), Ast::Empty) || (*min == 0 && *max == Some(0)) {
                    return Ok(next);
                }
                if *min > MAX_PATTERN_STATES {
                    return Err(NfaError::StateLimitExceeded);
                }
                if let Some(m) = max
                    && *m > MAX_PATTERN_STATES
                {
                    return Err(NfaError::StateLimitExceeded);
                }

                // Compile tail first (from back to front).
                let mut target = match max {
                    None => {
                        // Unbounded tail: `*` after `min` required copies.
                        let split = self.push_state(State::Epsilon(next))?;
                        let body = self.compile(inner, split)?;
                        self.states[split as usize] = State::Split(body, next);
                        split
                    }
                    Some(max_count) => {
                        let optional_copies = max_count.saturating_sub(*min);
                        let mut cur = next;
                        for _ in 0..optional_copies {
                            let body = self.compile(inner, cur)?;
                            cur = self.push_state(State::Split(body, cur))?;
                        }
                        cur
                    }
                };

                // Prepend `min` required copies.
                for _ in 0..*min {
                    target = self.compile(inner, target)?;
                }
                Ok(target)
            }
        }
    }
}
