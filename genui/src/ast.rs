//! Abstract syntax tree, source spans, limits, and diagnostics for the Weft generative UI DSL.

use std::fmt;

/// Default maximum accepted source length in bytes (256 KiB).
pub const MAX_SOURCE_BYTES: usize = 256 * 1024;
/// Default maximum number of statements parsed in one document.
pub const MAX_STATEMENTS: usize = 1_024;
/// Default maximum expression or component nesting depth.
pub const MAX_DEPTH: usize = 32;
/// Default maximum materialized UI nodes per tree.
pub const MAX_NODES: usize = 2_000;
/// Default maximum evaluation steps per materialization (diamond-DAG fuel cap).
pub const MAX_EVAL_STEPS: usize = 10_000;
/// Default maximum byte length of a single string literal or concatenated string value (64 KiB).
pub const MAX_STRING_BYTES: usize = 65_536;
/// Default maximum length of an array, object, argument list, or collection operation.
pub const MAX_COLLECTION_LEN: usize = 1_024;
/// Default maximum reactive state or JSON pointer path depth.
pub const MAX_PATH_DEPTH: usize = 32;
/// Default maximum cumulative value bytes allocated during a single evaluation/materialization (2 MiB).
pub const MAX_EVAL_VALUE_BYTES: usize = 2 * 1024 * 1024;
/// Default maximum cumulative value nodes materialized during a single evaluation.
pub const MAX_EVAL_VALUE_NODES: usize = 32_768;
/// Default maximum top-level variables stored in one [`crate::store::StateStore`].
pub const MAX_STORE_VARS: usize = 1_024;
/// Default maximum estimated bytes stored in one [`crate::store::StateStore`] (2 MiB).
pub const MAX_STORE_BYTES: usize = 2 * 1024 * 1024;

/// Resource bounds enforced before allocation during lexing, parsing, and evaluation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParserLimits {
    /// Maximum source length in bytes.
    pub max_source_bytes: usize,
    /// Maximum top-level statements per document.
    pub max_statements: usize,
    /// Maximum expression / tree recursion depth.
    pub max_depth: usize,
    /// Maximum materialized UI nodes.
    pub max_nodes: usize,
    /// Maximum evaluation steps (fuel cap against diamond-DAG blowup).
    pub max_eval_steps: usize,
    /// Maximum byte length of any single string literal or formatted string result.
    pub max_string_bytes: usize,
    /// Maximum length of arrays, objects, argument lists, and collection transforms.
    pub max_collection_len: usize,
    /// Maximum segment depth for reactive state paths.
    pub max_path_depth: usize,
    /// Maximum cumulative value bytes allocated during one evaluation or materialization.
    pub max_value_bytes: usize,
    /// Maximum cumulative value nodes allocated during one evaluation or materialization.
    pub max_value_nodes: usize,
}

impl Default for ParserLimits {
    fn default() -> Self {
        Self {
            max_source_bytes: MAX_SOURCE_BYTES,
            max_statements: MAX_STATEMENTS,
            max_depth: MAX_DEPTH,
            max_nodes: MAX_NODES,
            max_eval_steps: MAX_EVAL_STEPS,
            max_string_bytes: MAX_STRING_BYTES,
            max_collection_len: MAX_COLLECTION_LEN,
            max_path_depth: MAX_PATH_DEPTH,
            max_value_bytes: MAX_EVAL_VALUE_BYTES,
            max_value_nodes: MAX_EVAL_VALUE_NODES,
        }
    }
}

/// Byte offset range in the UTF-8 DSL source string.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Span {
    /// Inclusive start byte index.
    pub start: usize,
    /// Exclusive end byte index.
    pub end: usize,
}

impl Span {
    /// Creates a new source span covering `[start, end)`.
    pub const fn new(start: usize, end: usize) -> Self {
        Self { start, end }
    }
}

/// Severity level for a parse, validation, or evaluation diagnostic.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DiagnosticSeverity {
    /// Hard problem or limit violation.
    Error,
    /// Recoverable mismatch or advisory notice.
    Warning,
}

/// Categorized diagnostic emitted while parsing, validating, or evaluating a document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiagnosticKind {
    /// Input exceeded `max_source_bytes`.
    SourceLimitExceeded,
    /// Document exceeded `max_statements`.
    StatementLimit,
    /// Expression or component tree exceeded `max_depth`.
    DepthLimit,
    /// Materialized tree exceeded `max_nodes`.
    NodeLimit,
    /// Evaluator exceeded `max_eval_steps` (diamond-DAG protection).
    EvalStepLimit,
    /// Evaluator or wire materializer exceeded its cumulative value byte/node memory budget.
    MemoryLimit,
    /// A string literal or builtin output exceeded `max_string_bytes`.
    StringLimit,
    /// An array, object, argument list, or collection pipeline exceeded `max_collection_len`.
    CollectionLimit,
    /// A string literal reached a newline or end-of-file without a matching quote.
    UnterminatedString,
    /// Malformed syntax recovered cleanly by the parser.
    SyntaxError(String),
    /// An identifier referenced on a RHS was never defined.
    UndefinedRef(String),
    /// A component name is not registered in the active library.
    UnknownComponent(String),
    /// A `@Builtin` name is not recognized.
    UnknownBuiltin(String),
    /// A required positional prop was omitted or explicitly `null`.
    MissingRequiredProp {
        /// Component name.
        component: String,
        /// Prop name.
        prop: String,
    },
    /// A prop value did not match its declared [`crate::schema::PropSchema`].
    TypeMismatch {
        /// Component name.
        component: String,
        /// Prop name.
        prop: String,
        /// Expected schema summary.
        expected: String,
        /// Actual value kind summary.
        found: String,
    },
    /// An enum prop received a string outside its allowed set.
    InvalidEnumValue {
        /// Component name.
        component: String,
        /// Prop name.
        prop: String,
        /// Supplied value.
        value: String,
        /// Allowed values.
        allowed: Vec<String>,
    },
    /// More positional arguments were passed than the component schema declares.
    ExcessArgs {
        /// Component name.
        component: String,
        /// Maximum expected argument count.
        expected_max: usize,
        /// Actual argument count provided.
        found: usize,
    },
    /// Circular reference detected during materialization.
    Cycle {
        /// Ordered symbol names forming the cycle.
        path: Vec<String>,
    },
    /// Malformed or unsupported action specification.
    InvalidAction(String),
}

/// Structured diagnostic produced by lexing, parsing, schema validation, or evaluation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    /// Error or warning severity.
    pub severity: DiagnosticSeverity,
    /// Machine-readable diagnostic variant.
    pub kind: DiagnosticKind,
    /// Optional byte span in the source text.
    pub span: Option<Span>,
    /// Human-readable developer diagnostic detail.
    pub message: String,
}

impl Diagnostic {
    /// Creates an error diagnostic.
    pub fn error(kind: DiagnosticKind, span: Option<Span>, message: impl Into<String>) -> Self {
        Self {
            severity: DiagnosticSeverity::Error,
            kind,
            span,
            message: message.into(),
        }
    }

    /// Creates a warning diagnostic.
    pub fn warning(kind: DiagnosticKind, span: Option<Span>, message: impl Into<String>) -> Self {
        Self {
            severity: DiagnosticSeverity::Warning,
            kind,
            span,
            message: message.into(),
        }
    }
}

/// Path addressing a reactive `$state` variable and optional nested fields or array indices.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StatePath {
    /// Top-level reactive variable name without the leading `$`.
    pub root: String,
    /// Nested property names or decimal array indices.
    pub segments: Vec<String>,
}

impl StatePath {
    /// Creates a root-level state path for `$name`.
    pub fn root(name: impl Into<String>) -> Self {
        Self {
            root: name.into(),
            segments: Vec::new(),
        }
    }

    /// Creates a state path with nested segments.
    pub fn with_segments(root: impl Into<String>, segments: Vec<String>) -> Self {
        Self {
            root: root.into(),
            segments,
        }
    }

    /// Appends a nested segment, returning a new path.
    pub fn push(&self, segment: impl Into<String>) -> Self {
        let mut next = self.clone();
        next.segments.push(segment.into());
        next
    }

    /// Parses a JSON Pointer string (e.g. `"/user/name"` or `"/"`) into a [`StatePath`].
    ///
    /// Enforces `max_depth` and decodes RFC 6901 `~1` (`/`) and `~0` (`~`) escapes.
    pub fn from_json_pointer(pointer: &str, max_depth: usize) -> Result<Option<Self>, String> {
        if pointer.is_empty() || pointer == "/" {
            return Ok(None);
        }
        if !pointer.starts_with('/') {
            return Err(format!("JSON pointer must start with '/': {pointer}"));
        }
        let mut parts = Vec::new();
        for raw in pointer[1..].split('/') {
            if parts.len() >= max_depth {
                return Err(format!("JSON pointer depth exceeds limit of {max_depth}"));
            }
            parts.push(unescape_json_pointer_segment(raw)?);
        }
        if parts.is_empty() || parts[0].is_empty() {
            return Ok(None);
        }
        let root = parts.remove(0);
        Ok(Some(Self {
            root,
            segments: parts,
        }))
    }
}

fn unescape_json_pointer_segment(raw: &str) -> Result<String, String> {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch == '~' {
            match chars.next() {
                Some('0') => out.push('~'),
                Some('1') => out.push('/'),
                _ => return Err(format!("invalid JSON pointer escape in '{raw}'")),
            }
        } else {
            out.push(ch);
        }
    }
    Ok(out)
}

impl fmt::Display for StatePath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "${}", self.root)?;
        for seg in &self.segments {
            if seg.chars().all(|c| c.is_ascii_digit()) && !seg.is_empty() {
                write!(f, "[{seg}]")?;
            } else {
                write!(f, ".{seg}")?;
            }
        }
        Ok(())
    }
}

/// Assignment target on the left-hand side of a statement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StatementTarget {
    /// Component or value binding (`ident = Expr`).
    Ident(String),
    /// Reactive state seed (`$state = Expr`).
    State(String),
}

/// One top-level assignment statement in a DSL document.
#[derive(Clone, Debug, PartialEq)]
pub struct Statement {
    /// Left-hand side identifier or `$state` variable.
    pub target: StatementTarget,
    /// Right-hand side expression.
    pub expr: Expr,
    /// Byte span in the original source.
    pub span: Span,
}

/// Parsed DSL document.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Document {
    /// Parsed statements in source order.
    pub statements: Vec<Statement>,
    /// True when parsed from a partial stream with unclosed or trailing incomplete constructs.
    pub incomplete: bool,
    /// Diagnostics gathered during lexing and parsing.
    pub diagnostics: Vec<Diagnostic>,
}

/// Expression node in the generative UI DSL AST.
#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    /// `null` literal (also used to skip optional positional arguments).
    Null,
    /// Boolean literal (`true` or `false`).
    Bool(bool),
    /// Finite IEEE 754 floating-point number literal.
    Number(f64),
    /// Decoded UTF-8 string literal.
    String(String),
    /// Array literal `[a, b, ...]`.
    Array(Vec<Expr>),
    /// Object literal `{ key: expr, ... }`.
    Object(Vec<(String, Expr)>),
    /// Reference to a symbol defined elsewhere in the document (forward-hoisted).
    Ident(String),
    /// Reference to a reactive state variable (`$name`).
    State(String),
    /// Component instantiation (`UpperIdent(arg1, arg2, ...)`).
    Component {
        /// PascalCase component name (or `Action`, `Query`, `Mutation`).
        name: String,
        /// Positional argument expressions.
        args: Vec<Expr>,
    },
    /// Builtin function or action call (`@Name(arg1, ...)`).
    Builtin {
        /// Builtin name without the leading `@`.
        name: String,
        /// Positional argument expressions.
        args: Vec<Expr>,
    },
    /// Member access (`expr.field`).
    Member {
        /// Base expression.
        object: Box<Expr>,
        /// Field name.
        field: String,
    },
    /// Index access (`expr[index]`).
    Index {
        /// Base expression.
        object: Box<Expr>,
        /// Index expression.
        index: Box<Expr>,
    },
    /// Conditional ternary expression (`cond ? then_branch : else_branch`).
    Ternary {
        /// Condition expression.
        cond: Box<Expr>,
        /// Branch evaluated when condition is truthy.
        then_branch: Box<Expr>,
        /// Branch evaluated when condition is falsy.
        else_branch: Box<Expr>,
    },
    /// Placeholder produced only during incomplete streaming for partial trailing tokens.
    Pending,
}

impl Expr {
    /// Extracts a static [`StatePath`] when this expression directly addresses `$var` or
    /// `$var.a.b` / `$var[0]`.
    pub fn as_state_path(&self, max_depth: usize) -> Option<StatePath> {
        let mut segments = Vec::new();
        let mut cur = self;
        loop {
            match cur {
                Expr::State(root) => {
                    segments.reverse();
                    return Some(StatePath {
                        root: root.clone(),
                        segments,
                    });
                }
                Expr::Member { object, field } => {
                    if segments.len() >= max_depth {
                        return None;
                    }
                    segments.push(field.clone());
                    cur = object;
                }
                Expr::Index { object, index } => {
                    if segments.len() >= max_depth {
                        return None;
                    }
                    match index.as_ref() {
                        Expr::Number(n) if n.is_finite() && *n >= 0.0 && n.fract() == 0.0 => {
                            segments.push((*n as u64).to_string());
                        }
                        Expr::String(s) => {
                            segments.push(s.clone());
                        }
                        _ => return None,
                    }
                    cur = object;
                }
                _ => return None,
            }
        }
    }
}
