//! The rows of the table that are only data: what tells one language that reads as code from
//! the next (its words, its comments, its strings), and the three small readers for the
//! languages that are lines of another kind (INI, a Dockerfile, a Makefile).

use super::*;

pub(super) static KOTLIN: Spec = Spec {
    keywords: &[
        "abstract",
        "actual",
        "annotation",
        "as",
        "break",
        "by",
        "catch",
        "class",
        "companion",
        "const",
        "constructor",
        "continue",
        "crossinline",
        "data",
        "do",
        "else",
        "enum",
        "expect",
        "external",
        "false",
        "final",
        "finally",
        "for",
        "fun",
        "get",
        "if",
        "import",
        "in",
        "infix",
        "init",
        "inline",
        "inner",
        "interface",
        "internal",
        "is",
        "lateinit",
        "noinline",
        "null",
        "object",
        "open",
        "operator",
        "out",
        "override",
        "package",
        "private",
        "protected",
        "public",
        "reified",
        "return",
        "sealed",
        "set",
        "super",
        "suspend",
        "tailrec",
        "this",
        "throw",
        "true",
        "try",
        "typealias",
        "val",
        "var",
        "vararg",
        "when",
        "where",
        "while",
    ],
    types: &[
        "Int", "Long", "Short", "Byte", "Float", "Double", "Char", "Boolean", "String", "Unit",
        "Any", "Nothing", "List", "Map", "Set", "Array",
    ],
    nested: true,
    triple: true,
    at_names: true,
    fn_words: &["fun"],
    type_words: &["class", "object", "interface", "typealias"],
    ..BASE
};

pub(super) static CSHARP: Spec = Spec {
    keywords: &[
        "abstract",
        "as",
        "async",
        "await",
        "base",
        "break",
        "case",
        "catch",
        "checked",
        "class",
        "const",
        "continue",
        "default",
        "delegate",
        "do",
        "else",
        "enum",
        "event",
        "explicit",
        "extern",
        "false",
        "finally",
        "fixed",
        "for",
        "foreach",
        "get",
        "goto",
        "if",
        "implicit",
        "in",
        "init",
        "interface",
        "internal",
        "is",
        "lock",
        "namespace",
        "new",
        "null",
        "operator",
        "out",
        "override",
        "params",
        "partial",
        "private",
        "protected",
        "public",
        "readonly",
        "record",
        "ref",
        "required",
        "return",
        "sealed",
        "set",
        "sizeof",
        "stackalloc",
        "static",
        "struct",
        "switch",
        "this",
        "throw",
        "true",
        "try",
        "typeof",
        "unchecked",
        "unsafe",
        "using",
        "virtual",
        "volatile",
        "when",
        "where",
        "while",
        "yield",
    ],
    types: &[
        "int", "long", "short", "byte", "sbyte", "uint", "ulong", "ushort", "float", "double",
        "decimal", "char", "bool", "string", "object", "void", "var", "dynamic",
    ],
    triple: true,
    type_words: &[
        "class",
        "struct",
        "enum",
        "interface",
        "record",
        "namespace",
        "new",
    ],
    ..BASE
};

pub(super) static PHP: Spec = Spec {
    keywords: &[
        "abstract",
        "and",
        "array",
        "as",
        "break",
        "case",
        "catch",
        "class",
        "clone",
        "const",
        "continue",
        "declare",
        "default",
        "do",
        "echo",
        "else",
        "elseif",
        "empty",
        "enddeclare",
        "endfor",
        "endforeach",
        "endif",
        "endswitch",
        "endwhile",
        "enum",
        "extends",
        "false",
        "final",
        "finally",
        "fn",
        "for",
        "foreach",
        "function",
        "global",
        "if",
        "implements",
        "include",
        "include_once",
        "instanceof",
        "insteadof",
        "interface",
        "isset",
        "list",
        "match",
        "namespace",
        "new",
        "null",
        "or",
        "print",
        "private",
        "protected",
        "public",
        "readonly",
        "require",
        "require_once",
        "return",
        "static",
        "switch",
        "throw",
        "trait",
        "true",
        "try",
        "unset",
        "use",
        "var",
        "while",
        "xor",
        "yield",
    ],
    types: &[
        "int", "float", "string", "bool", "array", "object", "mixed", "void", "callable",
        "iterable", "never", "self", "parent",
    ],
    line_comments: &["//", "#"],
    multi: b"\"'",
    case_blind: true,
    sigil_vars: true,
    fn_words: &["function"],
    type_words: &[
        "class",
        "interface",
        "trait",
        "enum",
        "extends",
        "implements",
        "new",
    ],
    ..BASE
};

pub(super) static RUBY: Spec = Spec {
    keywords: &[
        "alias",
        "and",
        "begin",
        "break",
        "case",
        "class",
        "def",
        "defined?",
        "do",
        "else",
        "elsif",
        "end",
        "ensure",
        "false",
        "for",
        "if",
        "in",
        "module",
        "next",
        "nil",
        "not",
        "or",
        "redo",
        "rescue",
        "retry",
        "return",
        "self",
        "super",
        "then",
        "true",
        "undef",
        "unless",
        "until",
        "when",
        "while",
        "yield",
        "require",
        "require_relative",
        "include",
        "extend",
        "attr_accessor",
        "attr_reader",
        "attr_writer",
        "private",
        "public",
        "protected",
        "lambda",
        "proc",
        "raise",
        "loop",
    ],
    line_comments: &["#"],
    block: Some(("=begin", "=end")),
    quotes: b"\"'`",
    multi: b"\"'",
    sigil_vars: true,
    at_names: true,
    suffix: true,
    symbols: true,
    fn_words: &["def"],
    type_words: &["class", "module"],
    ..BASE
};

pub(super) static LUA: Spec = Spec {
    keywords: &[
        "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "goto", "if",
        "in", "local", "nil", "not", "or", "repeat", "return", "then", "true", "until", "while",
    ],
    types: &["string", "table", "math", "os", "io", "coroutine"],
    line_comments: &["--"],
    block: Some(("--[[", "]]")),
    longs: &[("[[", "]]")],
    upper_type: false,
    fn_words: &["function"],
    type_words: NONE,
    ..BASE
};

pub(super) static DART: Spec = Spec {
    keywords: &[
        "abstract",
        "as",
        "assert",
        "async",
        "await",
        "break",
        "case",
        "catch",
        "class",
        "const",
        "continue",
        "covariant",
        "default",
        "deferred",
        "do",
        "dynamic",
        "else",
        "enum",
        "export",
        "extends",
        "extension",
        "external",
        "factory",
        "false",
        "final",
        "finally",
        "for",
        "get",
        "hide",
        "if",
        "implements",
        "import",
        "in",
        "interface",
        "is",
        "late",
        "library",
        "mixin",
        "new",
        "null",
        "on",
        "operator",
        "part",
        "required",
        "rethrow",
        "return",
        "sealed",
        "set",
        "show",
        "static",
        "super",
        "switch",
        "sync",
        "this",
        "throw",
        "true",
        "try",
        "typedef",
        "var",
        "void",
        "while",
        "with",
        "yield",
    ],
    types: &[
        "int", "double", "num", "bool", "String", "List", "Map", "Set", "Future", "Object",
    ],
    nested: true,
    triple: true,
    at_names: true,
    type_words: &[
        "class",
        "enum",
        "mixin",
        "extends",
        "implements",
        "with",
        "typedef",
    ],
    ..BASE
};

pub(super) static SCALA: Spec = Spec {
    keywords: &[
        "abstract",
        "case",
        "catch",
        "class",
        "def",
        "do",
        "else",
        "enum",
        "export",
        "extends",
        "false",
        "final",
        "finally",
        "for",
        "forSome",
        "given",
        "if",
        "implicit",
        "import",
        "lazy",
        "match",
        "new",
        "null",
        "object",
        "override",
        "package",
        "private",
        "protected",
        "return",
        "sealed",
        "super",
        "then",
        "this",
        "throw",
        "trait",
        "true",
        "try",
        "type",
        "using",
        "val",
        "var",
        "while",
        "with",
        "yield",
    ],
    types: &[
        "Int", "Long", "Double", "Float", "Boolean", "String", "Char", "Unit", "Any", "Nothing",
        "List", "Map", "Option", "Seq",
    ],
    nested: true,
    triple: true,
    at_names: true,
    fn_words: &["def"],
    type_words: &[
        "class", "object", "trait", "type", "extends", "with", "enum",
    ],
    ..BASE
};

pub(super) static ELIXIR: Spec = Spec {
    keywords: &[
        "after",
        "alias",
        "and",
        "case",
        "catch",
        "cond",
        "def",
        "defmacro",
        "defmodule",
        "defp",
        "defprotocol",
        "defimpl",
        "defstruct",
        "defdelegate",
        "do",
        "else",
        "end",
        "false",
        "fn",
        "for",
        "if",
        "import",
        "in",
        "nil",
        "not",
        "or",
        "quote",
        "raise",
        "receive",
        "require",
        "rescue",
        "super",
        "then",
        "true",
        "try",
        "unless",
        "unquote",
        "use",
        "when",
        "with",
    ],
    line_comments: &["#"],
    block: None,
    triple: true,
    multi: b"\"'",
    at_names: true,
    suffix: true,
    symbols: true,
    fn_words: &["def", "defp", "defmacro", "defdelegate"],
    type_words: &["defmodule", "defprotocol", "defimpl"],
    ..BASE
};

pub(super) static HASKELL: Spec = Spec {
    keywords: &[
        "as",
        "case",
        "class",
        "data",
        "default",
        "deriving",
        "do",
        "else",
        "family",
        "forall",
        "foreign",
        "hiding",
        "if",
        "import",
        "in",
        "infix",
        "infixl",
        "infixr",
        "instance",
        "let",
        "module",
        "newtype",
        "of",
        "qualified",
        "then",
        "type",
        "where",
    ],
    types: &[
        "Int", "Integer", "Float", "Double", "Bool", "Char", "String", "Maybe", "Either", "IO",
        "Ordering",
    ],
    line_comments: &["--"],
    block: Some(("{-", "-}")),
    nested: true,
    quotes: b"\"",
    sigs: true,
    type_words: &["data", "newtype", "class", "type", "instance"],
    ..BASE
};

pub(super) static ZIG: Spec = Spec {
    keywords: &[
        "addrspace",
        "align",
        "allowzero",
        "and",
        "anyframe",
        "anytype",
        "asm",
        "async",
        "await",
        "break",
        "callconv",
        "catch",
        "comptime",
        "const",
        "continue",
        "defer",
        "else",
        "enum",
        "errdefer",
        "error",
        "export",
        "extern",
        "false",
        "fn",
        "for",
        "if",
        "inline",
        "linksection",
        "noalias",
        "nosuspend",
        "null",
        "opaque",
        "or",
        "orelse",
        "packed",
        "pub",
        "resume",
        "return",
        "struct",
        "suspend",
        "switch",
        "test",
        "threadlocal",
        "true",
        "try",
        "undefined",
        "union",
        "unreachable",
        "usingnamespace",
        "var",
        "volatile",
        "while",
    ],
    types: &[
        "i8", "i16", "i32", "i64", "i128", "u8", "u16", "u32", "u64", "u128", "usize", "isize",
        "f16", "f32", "f64", "f128", "bool", "void", "type", "noreturn", "anyerror", "c_int",
        "c_char",
    ],
    block: None,
    at_names: true,
    fn_words: &["fn"],
    type_words: &["struct", "enum", "union", "opaque"],
    ..BASE
};

pub(super) static POWERSHELL: Spec = Spec {
    keywords: &[
        "begin",
        "break",
        "catch",
        "class",
        "continue",
        "data",
        "do",
        "dynamicparam",
        "else",
        "elseif",
        "end",
        "enum",
        "exit",
        "filter",
        "finally",
        "for",
        "foreach",
        "from",
        "function",
        "if",
        "in",
        "param",
        "process",
        "return",
        "switch",
        "throw",
        "trap",
        "try",
        "until",
        "using",
        "var",
        "while",
        "workflow",
        "eq",
        "ne",
        "gt",
        "lt",
        "ge",
        "le",
        "like",
        "notlike",
        "match",
        "notmatch",
        "contains",
        "notcontains",
        "and",
        "or",
        "not",
        "xor",
        "is",
        "isnot",
        "as",
        "replace",
        "split",
        "join",
    ],
    types: &[
        "string",
        "int",
        "bool",
        "array",
        "hashtable",
        "datetime",
        "double",
        "void",
    ],
    line_comments: &["#"],
    block: Some(("<#", "#>")),
    multi: b"\"'",
    case_blind: true,
    sigil_vars: true,
    inner: b"-",
    cmdlets: true,
    upper_type: false,
    fn_words: &["function", "filter", "workflow"],
    type_words: &["class", "enum"],
    ..BASE
};

pub(super) static GRAPHQL: Spec = Spec {
    keywords: &[
        "query",
        "mutation",
        "subscription",
        "fragment",
        "on",
        "type",
        "interface",
        "enum",
        "input",
        "scalar",
        "union",
        "schema",
        "extend",
        "directive",
        "implements",
        "repeatable",
        "true",
        "false",
        "null",
    ],
    types: &["Int", "Float", "String", "Boolean", "ID"],
    line_comments: &["#"],
    block: None,
    quotes: b"\"",
    triple: true,
    sigil_vars: true,
    at_names: true,
    fn_words: &["query", "mutation", "subscription", "fragment"],
    type_words: &[
        "type",
        "interface",
        "enum",
        "input",
        "scalar",
        "union",
        "on",
        "implements",
    ],
    ..BASE
};

pub(super) static PROTOBUF: Spec = Spec {
    keywords: &[
        "syntax",
        "package",
        "import",
        "option",
        "message",
        "enum",
        "service",
        "rpc",
        "returns",
        "repeated",
        "optional",
        "required",
        "oneof",
        "map",
        "reserved",
        "extensions",
        "extend",
        "stream",
        "public",
        "weak",
        "true",
        "false",
        "to",
        "max",
    ],
    types: &[
        "double", "float", "int32", "int64", "uint32", "uint64", "sint32", "sint64", "fixed32",
        "fixed64", "sfixed32", "sfixed64", "bool", "string", "bytes",
    ],
    fn_words: &["rpc"],
    type_words: &["message", "enum", "service", "returns", "extend"],
    ..BASE
};

pub(super) static NIX: Spec = Spec {
    keywords: &[
        "assert", "else", "false", "if", "in", "inherit", "import", "let", "null", "or", "rec",
        "then", "true", "with",
    ],
    types: &["builtins"],
    line_comments: &["#"],
    quotes: b"\"",
    longs: &[("''", "''")],
    inner: b"-",
    upper_type: false,
    type_words: NONE,
    ..BASE
};

pub(super) static R: Spec = Spec {
    keywords: &[
        "break",
        "else",
        "for",
        "function",
        "if",
        "in",
        "repeat",
        "return",
        "while",
        "next",
        "TRUE",
        "FALSE",
        "NULL",
        "NA",
        "NA_integer_",
        "NA_real_",
        "NA_character_",
        "Inf",
        "NaN",
        "library",
        "require",
    ],
    line_comments: &["#"],
    block: None,
    inner: b".",
    upper_type: false,
    type_words: NONE,
    ..BASE
};

pub(super) static JULIA: Spec = Spec {
    keywords: &[
        "abstract",
        "baremodule",
        "begin",
        "break",
        "catch",
        "const",
        "continue",
        "do",
        "else",
        "elseif",
        "end",
        "export",
        "false",
        "finally",
        "for",
        "function",
        "global",
        "if",
        "import",
        "in",
        "isa",
        "let",
        "local",
        "macro",
        "module",
        "mutable",
        "nothing",
        "primitive",
        "quote",
        "return",
        "struct",
        "true",
        "try",
        "using",
        "where",
        "while",
        "missing",
    ],
    types: &[
        "Int", "Int64", "Int32", "UInt8", "Float64", "Float32", "Bool", "String", "Char", "Vector",
        "Matrix", "Array", "Dict", "Set", "Tuple", "Any", "Nothing", "Number",
    ],
    line_comments: &["#"],
    block: Some(("#=", "=#")),
    nested: true,
    quotes: b"\"",
    triple: true,
    at_names: true,
    suffix: true,
    fn_words: &["function", "macro"],
    type_words: &["struct", "module", "abstract", "primitive", "type"],
    ..BASE
};

pub(super) static PERL: Spec = Spec {
    keywords: &[
        "and",
        "bless",
        "cmp",
        "defined",
        "die",
        "do",
        "else",
        "elsif",
        "eq",
        "eval",
        "exists",
        "for",
        "foreach",
        "ge",
        "gt",
        "if",
        "last",
        "le",
        "local",
        "lt",
        "my",
        "ne",
        "next",
        "no",
        "not",
        "or",
        "our",
        "package",
        "print",
        "qq",
        "qr",
        "qw",
        "redo",
        "ref",
        "require",
        "return",
        "say",
        "sub",
        "undef",
        "unless",
        "until",
        "use",
        "wantarray",
        "warn",
        "while",
    ],
    line_comments: &["#"],
    block: Some(("=pod", "=cut")),
    multi: b"\"'",
    sigil_vars: true,
    at_names: true,
    upper_type: false,
    fn_words: &["sub"],
    type_words: &["package"],
    ..BASE
};

pub(super) static CLOJURE: Spec = Spec {
    keywords: &[
        "def",
        "defn",
        "defn-",
        "defmacro",
        "defmulti",
        "defmethod",
        "defrecord",
        "defprotocol",
        "deftype",
        "ns",
        "let",
        "letfn",
        "fn",
        "if",
        "if-not",
        "if-let",
        "when",
        "when-not",
        "when-let",
        "cond",
        "condp",
        "case",
        "do",
        "loop",
        "recur",
        "for",
        "doseq",
        "dotimes",
        "try",
        "catch",
        "finally",
        "throw",
        "quote",
        "var",
        "and",
        "or",
        "not",
        "nil",
        "true",
        "false",
        "->",
        "->>",
        "as->",
        "some->",
        "some->>",
        "binding",
        "with-open",
        "require",
        "use",
        "import",
    ],
    line_comments: &[";"],
    block: None,
    quotes: b"\"",
    multi: b"\"",
    inner: b"-?!*<>=/.+",
    suffix: true,
    symbols: true,
    lisp: true,
    upper_type: false,
    fn_words: &["defn", "defn-", "defmacro", "defmulti", "def"],
    type_words: &["defrecord", "defprotocol", "deftype", "ns"],
    ..BASE
};

pub(super) static OCAML: Spec = Spec {
    keywords: &[
        "and",
        "as",
        "assert",
        "begin",
        "class",
        "constraint",
        "do",
        "done",
        "downto",
        "else",
        "end",
        "exception",
        "external",
        "false",
        "for",
        "fun",
        "function",
        "functor",
        "if",
        "in",
        "include",
        "inherit",
        "initializer",
        "lazy",
        "let",
        "match",
        "method",
        "module",
        "mutable",
        "new",
        "nonrec",
        "object",
        "of",
        "open",
        "or",
        "private",
        "rec",
        "sig",
        "struct",
        "then",
        "to",
        "true",
        "try",
        "type",
        "val",
        "virtual",
        "when",
        "while",
        "with",
    ],
    types: &[
        "int", "float", "string", "bool", "unit", "char", "list", "option", "array", "ref", "exn",
        "bytes",
    ],
    line_comments: &[],
    block: Some(("(*", "*)")),
    nested: true,
    quotes: b"\"",
    longs: &[("{|", "|}")],
    type_words: &["type", "module", "exception"],
    ..BASE
};

pub(super) static FSHARP: Spec = Spec {
    keywords: &[
        "abstract",
        "and",
        "as",
        "assert",
        "base",
        "begin",
        "class",
        "default",
        "delegate",
        "do",
        "done",
        "downcast",
        "downto",
        "elif",
        "else",
        "end",
        "exception",
        "extern",
        "false",
        "finally",
        "fixed",
        "for",
        "fun",
        "function",
        "global",
        "if",
        "in",
        "inherit",
        "inline",
        "interface",
        "internal",
        "lazy",
        "let",
        "match",
        "member",
        "module",
        "mutable",
        "namespace",
        "new",
        "not",
        "null",
        "of",
        "open",
        "or",
        "override",
        "private",
        "public",
        "rec",
        "return",
        "sig",
        "static",
        "struct",
        "then",
        "to",
        "true",
        "try",
        "type",
        "upcast",
        "use",
        "val",
        "void",
        "when",
        "while",
        "with",
        "yield",
        "async",
        "task",
    ],
    types: &[
        "int", "float", "string", "bool", "unit", "char", "list", "option", "array", "byte",
        "decimal", "int64", "obj",
    ],
    block: Some(("(*", "*)")),
    nested: true,
    quotes: b"\"",
    triple: true,
    type_words: &["type", "module", "namespace", "exception"],
    ..BASE
};

pub(super) static OBJC: Spec = Spec {
    keywords: &[
        "auto",
        "break",
        "case",
        "const",
        "continue",
        "default",
        "do",
        "else",
        "enum",
        "extern",
        "for",
        "goto",
        "if",
        "in",
        "inline",
        "nil",
        "Nil",
        "NO",
        "YES",
        "register",
        "return",
        "self",
        "sizeof",
        "static",
        "struct",
        "super",
        "switch",
        "typedef",
        "union",
        "volatile",
        "while",
        "nonatomic",
        "strong",
        "weak",
        "copy",
        "assign",
        "readonly",
        "readwrite",
    ],
    types: &[
        "int",
        "char",
        "short",
        "long",
        "float",
        "double",
        "void",
        "unsigned",
        "signed",
        "BOOL",
        "id",
        "SEL",
        "Class",
        "NSInteger",
        "NSUInteger",
        "CGFloat",
        "instancetype",
    ],
    at_names: true,
    upper_type: true,
    type_words: &["struct", "enum", "union", "typedef"],
    ..BASE
};

pub(super) static HCL: Spec = Spec {
    keywords: &[
        "data",
        "else",
        "false",
        "for",
        "if",
        "in",
        "locals",
        "module",
        "null",
        "output",
        "provider",
        "resource",
        "terraform",
        "true",
        "variable",
    ],
    types: &[
        "string", "number", "bool", "list", "map", "set", "object", "tuple", "any",
    ],
    line_comments: &["#", "//"],
    quotes: b"\"",
    inner: b"-",
    upper_type: false,
    type_words: NONE,
    ..BASE
};

// ---- SQL dialects: the words of SQL, and what each adds ----

pub(super) static POSTGRES: Spec = Spec {
    more: &[
        "returns",
        "language",
        "function",
        "procedure",
        "trigger",
        "declare",
        "loop",
        "raise",
        "notice",
        "perform",
        "exception",
        "elsif",
        "foreach",
        "return",
        "extension",
        "schema",
        "sequence",
        "materialized",
        "conflict",
        "do",
        "nothing",
        "lateral",
        "window",
        "filter",
        "analyze",
        "vacuum",
        "copy",
        "grant",
        "revoke",
        "replace",
        "temporary",
        "unlogged",
        "only",
        "any",
        "some",
        "array",
        "similar",
        "to",
        "collate",
    ],
    ..super::SQL
};

pub(super) static MYSQL: Spec = Spec {
    more: &[
        "auto_increment",
        "engine",
        "charset",
        "collate",
        "show",
        "describe",
        "use",
        "database",
        "databases",
        "tables",
        "unsigned",
        "zerofill",
        "duplicate",
        "replace",
        "ignore",
        "straight_join",
        "temporary",
        "procedure",
        "function",
        "trigger",
        "delimiter",
        "declare",
        "call",
        "while",
        "repeat",
        "leave",
        "iterate",
        "grant",
        "revoke",
        "lock",
        "unlock",
        "optimize",
        "kill",
    ],
    quotes: b"\"'`",
    line_comments: &["-- ", "#"],
    ..super::SQL
};

pub(super) static TSQL: Spec = Spec {
    more: &[
        "top",
        "declare",
        "exec",
        "execute",
        "go",
        "print",
        "identity",
        "procedure",
        "function",
        "trigger",
        "output",
        "nolock",
        "merge",
        "matched",
        "apply",
        "pivot",
        "unpivot",
        "try",
        "catch",
        "throw",
        "raiserror",
        "while",
        "break",
        "continue",
        "return",
        "nvarchar",
        "nchar",
        "bit",
        "datetime",
        "datetime2",
        "money",
        "tinyint",
        "varbinary",
        "uniqueidentifier",
        "grant",
        "revoke",
        "use",
        "temp",
    ],
    at_names: true,
    ..super::SQL
};

pub(super) static PLSQL: Spec = Spec {
    more: &[
        "declare",
        "begin",
        "exception",
        "loop",
        "exit",
        "elsif",
        "return",
        "procedure",
        "function",
        "package",
        "body",
        "type",
        "record",
        "cursor",
        "open",
        "fetch",
        "close",
        "raise",
        "pragma",
        "rownum",
        "sysdate",
        "dual",
        "nvl",
        "varchar2",
        "number",
        "sequence",
        "trigger",
        "replace",
        "grant",
        "revoke",
        "connect",
        "start",
        "prior",
        "minus",
        "for",
        "while",
        "when",
        "others",
    ],
    ..super::SQL
};

// ---- Languages that are lines of another kind ----

/// INI and files like it: `[section]`, `key = value`, comments with `;` or `#`.
pub(super) fn ini(lx: &mut Lexer, _state: State) -> State {
    lx.skip_space();
    if lx.done() {
        return State::Normal;
    }
    let at = lx.i;
    if matches!(lx.at(0), b';' | b'#') {
        lx.push(at, lx.b.len(), Kind::Comment);
        lx.i = lx.b.len();
        return State::Normal;
    }
    if lx.at(0) == b'[' {
        let body = lx.line[at..].trim_end();
        lx.push(at, at + body.len(), Kind::Type);
        lx.i = lx.b.len();
        return State::Normal;
    }
    // The key: up to the first `=` or `:`.
    if let Some(p) = lx.line[at..].find(['=', ':']) {
        let key_end = at + p;
        let key = lx.line[at..key_end].trim_end();
        if !key.is_empty() {
            lx.push(at, at + key.len(), Kind::Function);
            lx.push(key_end, key_end + 1, Kind::Punct);
            lx.i = key_end + 1;
        }
    }
    while !lx.done() {
        let c = lx.b[lx.i];
        let start = lx.i;
        if c.is_ascii_whitespace() {
            lx.i += 1;
        } else if c == b'"' || c == b'\'' {
            lx.string(Close::Quote, start, false);
        } else if matches!(c, b';' | b'#') && start > 0 && lx.b[start - 1].is_ascii_whitespace() {
            lx.push(start, lx.b.len(), Kind::Comment);
            lx.i = lx.b.len();
        } else if c.is_ascii_digit() || (c == b'-' && lx.at(1).is_ascii_digit()) {
            let r = lx.number();
            lx.push(r.start, r.end, Kind::Number);
        } else if is_ident_start(c) {
            let r = lx.word();
            let w = &lx.line[r.clone()];
            let kind = if ["true", "false", "yes", "no", "on", "off", "null"]
                .iter()
                .any(|k| k.eq_ignore_ascii_case(w))
            {
                Kind::Keyword
            } else {
                Kind::Plain
            };
            lx.push(r.start, r.end, kind);
        } else {
            lx.i += 1;
        }
    }
    State::Normal
}

/// The arguments of an instruction of a Dockerfile: read like a shell's words.
static DOCKER_ARGS: Spec = Spec {
    keywords: &["AS", "as"],
    line_comments: &["#"],
    block: None,
    multi: b"",
    upper_type: false,
    sigil_vars: true,
    type_words: NONE,
    ..BASE
};

const DOCKER_INSTRUCTIONS: &[&str] = &[
    "FROM",
    "RUN",
    "CMD",
    "LABEL",
    "MAINTAINER",
    "EXPOSE",
    "ENV",
    "ADD",
    "COPY",
    "ENTRYPOINT",
    "VOLUME",
    "USER",
    "WORKDIR",
    "ARG",
    "ONBUILD",
    "STOPSIGNAL",
    "HEALTHCHECK",
    "SHELL",
];

/// A line ends in a backslash: what follows is the same instruction.
fn continues(lx: &Lexer) -> bool {
    lx.line.trim_end().ends_with('\\')
}

pub(super) fn dockerfile(lx: &mut Lexer, state: State) -> State {
    if state != State::Cont {
        lx.skip_space();
        let start = lx.i;
        if lx.at(0) == b'#' {
            lx.push(start, lx.b.len(), Kind::Comment);
            return State::Normal;
        }
        let r = lx.word();
        if DOCKER_INSTRUCTIONS
            .iter()
            .any(|k| k.eq_ignore_ascii_case(&lx.line[r.clone()]))
        {
            lx.push(r.start, r.end, Kind::Keyword);
        } else {
            lx.i = start;
        }
    }
    code(&DOCKER_ARGS, lx, State::Normal);
    if continues(lx) {
        State::Cont
    } else {
        State::Normal
    }
}

const MAKE_DIRECTIVES: &[&str] = &[
    "include", "-include", "sinclude", "ifeq", "ifneq", "ifdef", "ifndef", "else", "endif",
    "define", "endef", "export", "unexport", "override", "vpath", "private", "undefine",
];

/// The `$(NAME)`, `${NAME}` and `$@` of a Makefile's line from here, and its comment.
fn make_text(lx: &mut Lexer) {
    while !lx.done() {
        let c = lx.b[lx.i];
        let at = lx.i;
        match c {
            b'#' => {
                lx.push(at, lx.b.len(), Kind::Comment);
                lx.i = lx.b.len();
            }
            b'$' if matches!(lx.at(1), b'(' | b'{') => {
                let close = if lx.at(1) == b'(' { b')' } else { b'}' };
                let mut depth = 0;
                lx.i += 1;
                while !lx.done() {
                    let d = lx.b[lx.i];
                    lx.i += 1;
                    if d == lx.b[at + 1] {
                        depth += 1;
                    } else if d == close {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                }
                lx.push(at, lx.i, Kind::Type);
            }
            b'$' => {
                lx.i = (lx.i + 2).min(lx.b.len());
                lx.push(at, lx.i, Kind::Type);
            }
            b':' | b'=' | b'|' | b'\\' => {
                lx.i += 1;
                lx.push(at, lx.i, Kind::Punct);
            }
            b'"' | b'\'' => {
                lx.string(Close::Quote, at, false);
            }
            _ => lx.i += 1,
        }
    }
}

pub(super) fn makefile(lx: &mut Lexer, state: State) -> State {
    let next = if continues(lx) {
        State::Cont
    } else {
        State::Normal
    };
    // A command of a rule: shell, with make's own variables in it.
    if lx.at(0) == b'\t' || (state != State::Cont && lx.at(0) == b' ') {
        lx.i += 1;
        code(&BASH, lx, State::Normal);
        return next;
    }
    if state == State::Cont {
        make_text(lx);
        return next;
    }
    lx.skip_space();
    let start = lx.i;
    if lx.at(0) == b'#' {
        lx.push(start, lx.b.len(), Kind::Comment);
        return State::Normal;
    }
    let r = lx.word();
    let first = &lx.line[r.clone()];
    if MAKE_DIRECTIVES.contains(&first) {
        lx.push(r.start, r.end, Kind::Keyword);
        make_text(lx);
        return next;
    }
    lx.i = start;
    // `NAME = value`, `NAME := value`, `NAME ?= value`: a variable. `target: deps`: targets.
    let rest = &lx.line[start..];
    let eq = rest.find('=');
    let colon = rest.find(':');
    let assign = match (eq, colon) {
        (Some(e), Some(c)) => e < c || rest[c..].starts_with(":=") || rest[c..].starts_with("::="),
        (Some(_), None) => true,
        _ => false,
    };
    if assign && let Some(e) = eq {
        let name_end = rest[..e].trim_end_matches([' ', ':', '?', '+', '!']).len();
        lx.push(start, start + name_end, Kind::Type);
        lx.i = start + name_end;
    } else if let Some(c) = colon {
        lx.push(start, start + c, Kind::Function);
        lx.i = start + c;
    }
    make_text(lx);
    next
}
