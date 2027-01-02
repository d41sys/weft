//! Code colours: small tokenisers, one per family of languages, that read a line at a time.
//!
//! A line is cut into tokens (`Token`: a byte range and a `Kind`) given the `State` the
//! previous line ended in (inside a block comment, a multi-line string, a tag, a rule), and
//! it ends in a state of its own. So a block of code that grows by a line is coloured by the
//! new line alone: [`Highlighter`] keeps the tokens of every finished line and tokenises only
//! what is new (`lines_highlighted` counts the lines it tokenised).
//!
//! The kinds are the tokens of the theme's `code` group; this module knows no colour.
//!
//! Why not a crate: the one measured (a grammar-file engine with its default pack, built in
//! release against an empty program) adds 2.8 MB to the binary, takes 19 ms to colour its first
//! line, and has no grammar for TypeScript, TOML or Swift. These tokenisers start at once (the
//! first line takes tens of microseconds) and cover every language of the table (a data-driven list: names, words and comments of each); this whole crate,
//! with its parser, adds about 0.4 MB to the release gallery. They do not parse: they colour
//! comments, strings, numbers, keywords, names of types and functions, and punctuation, which
//! is what a reader of a chat reply looks for.

use std::ops::Range;

mod langs;

/// What a piece of code is, for the colour it gets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Unstyled code text.
    #[default]
    Plain,
    /// Language keyword.
    Keyword,
    /// String or character literal.
    String,
    /// Numeric literal.
    Number,
    /// Line or block comment.
    Comment,
    /// Function or method name.
    Function,
    /// Type name.
    Type,
    /// Operator or punctuation.
    Punct,
    /// A line a diff adds.
    Added,
    /// A line a diff removes.
    Removed,
}

impl Kind {
    /// The colour the theme draws this kind of code in.
    pub fn color(self, theme: &weft::Theme) -> weft::Color {
        let k = &theme.code;
        match self {
            Kind::Plain => k.plain,
            Kind::Keyword => k.keyword,
            Kind::String => k.string,
            Kind::Number => k.number,
            Kind::Comment => k.comment,
            Kind::Function => k.function,
            Kind::Type => k.ty,
            Kind::Punct => k.punctuation,
            Kind::Added => k.added,
            Kind::Removed => k.removed,
        }
    }
}

/// A coloured piece of a line. Bytes no token covers are `Kind::Plain`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token {
    /// Start byte offset within the line.
    pub start: u32,
    /// End byte offset within the line (exclusive).
    pub end: u32,
    /// Token kind determining highlight colour.
    pub kind: Kind,
}

impl Token {
    /// Byte range of this token within its line.
    pub fn range(&self) -> Range<usize> {
        self.start as usize..self.end as usize
    }
}

/// How a language is read: by the tokeniser for the languages that read as code, which a
/// [`Spec`] tells apart, or by one written for a language of its own.
#[derive(Clone, Copy)]
enum Engine {
    Code(&'static Spec),
    Json,
    Toml,
    Yaml,
    Html,
    Css,
    Markdown,
    Diff,
    Ini,
    Dockerfile,
    Makefile,
    Latex,
    Http,
}

/// One row of the table of languages.
struct Grammar {
    lang: Lang,
    /// What the language is called.
    label: &'static str,
    /// What a code fence may call it, lower case.
    names: &'static [&'static str],
    engine: Engine,
}

/// The one list of languages: each row makes a variant of [`Lang`], and is the language's name,
/// the names a fence calls it and the way it is read.
macro_rules! languages {
    ($($variant:ident: $label:literal, [$($name:literal),+], $engine:expr;)+) => {
        /// The languages that are coloured.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Lang {
            $(
                #[doc = $label]
                $variant
            ),+
        }

        impl Lang {
            /// Every language, in the order of the table.
            pub const ALL: &'static [Lang] = &[$(Lang::$variant),+];
        }

        /// In the order of `Lang`, which `grammar` relies on.
        static GRAMMARS: &[Grammar] = &[
            $(Grammar {
                lang: Lang::$variant,
                label: $label,
                names: &[$($name),+],
                engine: $engine,
            }),+
        ];
    };
}

languages! {
    Rust: "Rust", ["rust", "rs"], Engine::Code(&RUST);
    Python: "Python", ["python", "py", "python3", "py3", "pyi"], Engine::Code(&PYTHON);
    JavaScript: "JavaScript", ["javascript", "js", "jsx", "mjs", "cjs", "node"], Engine::Code(&JS);
    TypeScript: "TypeScript", ["typescript", "ts", "tsx", "mts", "cts"], Engine::Code(&TS);
    Json: "JSON", ["json", "jsonc", "json5", "jsonl"], Engine::Json;
    Bash: "Shell", ["bash", "sh", "shell", "zsh", "console", "shell-session", "fish"], Engine::Code(&BASH);
    Toml: "TOML", ["toml"], Engine::Toml;
    Yaml: "YAML", ["yaml", "yml"], Engine::Yaml;
    Html: "HTML", ["html", "htm", "xml", "svg", "xhtml"], Engine::Html;
    Css: "CSS", ["css", "scss", "less", "sass"], Engine::Css;
    Sql: "SQL", ["sql", "sqlite"], Engine::Code(&SQL);
    Go: "Go", ["go", "golang"], Engine::Code(&GO);
    C: "C", ["c", "h"], Engine::Code(&C);
    Cpp: "C++", ["cpp", "c++", "cc", "cxx", "hpp", "hh", "hxx"], Engine::Code(&CPP);
    Java: "Java", ["java"], Engine::Code(&JAVA);
    Swift: "Swift", ["swift"], Engine::Code(&SWIFT);
    Markdown: "Markdown", ["markdown", "md"], Engine::Markdown;
    Diff: "Diff", ["diff", "patch"], Engine::Diff;
    Kotlin: "Kotlin", ["kotlin", "kt", "kts"], Engine::Code(&langs::KOTLIN);
    CSharp: "C#", ["csharp", "cs", "c#"], Engine::Code(&langs::CSHARP);
    Php: "PHP", ["php"], Engine::Code(&langs::PHP);
    Ruby: "Ruby", ["ruby", "rb"], Engine::Code(&langs::RUBY);
    Lua: "Lua", ["lua"], Engine::Code(&langs::LUA);
    Dart: "Dart", ["dart"], Engine::Code(&langs::DART);
    Scala: "Scala", ["scala", "sc"], Engine::Code(&langs::SCALA);
    Elixir: "Elixir", ["elixir", "ex", "exs"], Engine::Code(&langs::ELIXIR);
    Haskell: "Haskell", ["haskell", "hs"], Engine::Code(&langs::HASKELL);
    Zig: "Zig", ["zig"], Engine::Code(&langs::ZIG);
    Dockerfile: "Dockerfile", ["dockerfile", "docker", "containerfile"], Engine::Dockerfile;
    Makefile: "Makefile", ["makefile", "make", "mk"], Engine::Makefile;
    Ini: "INI", ["ini", "cfg", "conf", "properties", "dotenv", "env"], Engine::Ini;
    PowerShell: "PowerShell", ["powershell", "pwsh", "ps1"], Engine::Code(&langs::POWERSHELL);
    GraphQl: "GraphQL", ["graphql", "gql"], Engine::Code(&langs::GRAPHQL);
    Protobuf: "Protobuf", ["protobuf", "proto", "proto3"], Engine::Code(&langs::PROTOBUF);
    Nix: "Nix", ["nix"], Engine::Code(&langs::NIX);
    R: "R", ["r", "rscript"], Engine::Code(&langs::R);
    Julia: "Julia", ["julia", "jl"], Engine::Code(&langs::JULIA);
    Perl: "Perl", ["perl", "pl", "pm"], Engine::Code(&langs::PERL);
    Clojure: "Clojure", ["clojure", "clj", "cljs", "cljc", "edn"], Engine::Code(&langs::CLOJURE);
    OCaml: "OCaml", ["ocaml", "ml", "mli"], Engine::Code(&langs::OCAML);
    FSharp: "F#", ["fsharp", "fs", "f#", "fsx"], Engine::Code(&langs::FSHARP);
    ObjC: "Objective-C", ["objc", "objective-c", "objectivec", "mm"], Engine::Code(&langs::OBJC);
    Hcl: "HCL", ["hcl", "terraform", "tf", "tfvars"], Engine::Code(&langs::HCL);
    Vue: "Vue", ["vue"], Engine::Html;
    Svelte: "Svelte", ["svelte"], Engine::Html;
    Postgres: "PostgreSQL", ["postgres", "postgresql", "pgsql", "plpgsql", "psql"], Engine::Code(&langs::POSTGRES);
    MySql: "MySQL", ["mysql", "mariadb"], Engine::Code(&langs::MYSQL);
    TSql: "T-SQL", ["tsql", "t-sql", "mssql", "sqlserver"], Engine::Code(&langs::TSQL);
    PlSql: "PL/SQL", ["plsql", "oracle", "oraclesql"], Engine::Code(&langs::PLSQL);
    Assembly: "Assembly", ["asm", "nasm", "x86asm", "assembly", "gas", "masm", "arm", "armasm"], Engine::Code(&langs::ASSEMBLY);
    Groovy: "Groovy", ["groovy", "gradle", "gvy"], Engine::Code(&langs::GROOVY);
    Lisp: "Lisp", ["lisp", "commonlisp", "cl", "elisp", "emacs-lisp", "el"], Engine::Code(&langs::LISP);
    Scheme: "Scheme", ["scheme", "scm", "racket", "rkt"], Engine::Code(&langs::SCHEME);
    Erlang: "Erlang", ["erlang", "erl", "hrl"], Engine::Code(&langs::ERLANG);
    Elm: "Elm", ["elm"], Engine::Code(&langs::ELM);
    Fortran: "Fortran", ["fortran", "f90", "f95", "f03", "f08"], Engine::Code(&langs::FORTRAN);
    Pascal: "Pascal", ["pascal", "pas", "delphi", "freepascal"], Engine::Code(&langs::PASCAL);
    VisualBasic: "Visual Basic", ["vb", "vbnet", "vb.net", "vba", "vbscript", "vbs", "visualbasic"], Engine::Code(&langs::VISUAL_BASIC);
    Matlab: "MATLAB", ["matlab", "octave"], Engine::Code(&langs::MATLAB);
    Verilog: "Verilog", ["verilog", "systemverilog", "sv", "vh"], Engine::Code(&langs::VERILOG);
    Vhdl: "VHDL", ["vhdl", "vhd"], Engine::Code(&langs::VHDL);
    CMake: "CMake", ["cmake", "cmakelists"], Engine::Code(&langs::CMAKE);
    Nginx: "Nginx", ["nginx", "nginxconf"], Engine::Code(&langs::NGINX);
    Batch: "Batch", ["batch", "bat", "cmd", "dos"], Engine::Code(&langs::BATCH);
    Awk: "AWK", ["awk", "gawk"], Engine::Code(&langs::AWK);
    Solidity: "Solidity", ["solidity", "sol"], Engine::Code(&langs::SOLIDITY);
    Wat: "WebAssembly", ["wat", "wast", "wasm", "webassembly"], Engine::Code(&langs::WAT);
    Latex: "LaTeX", ["latex", "tex", "sty"], Engine::Latex;
    Crystal: "Crystal", ["crystal", "cr"], Engine::Code(&langs::CRYSTAL);
    Nim: "Nim", ["nim", "nimrod"], Engine::Code(&langs::NIM);
    DLang: "D", ["d", "dlang"], Engine::Code(&langs::DLANG);
    CoffeeScript: "CoffeeScript", ["coffeescript", "coffee", "litcoffee"], Engine::Code(&langs::COFFEESCRIPT);
    Glsl: "GLSL", ["glsl", "frag", "vert"], Engine::Code(&langs::GLSL);
    Hlsl: "HLSL", ["hlsl", "fx"], Engine::Code(&langs::HLSL);
    Wgsl: "WGSL", ["wgsl"], Engine::Code(&langs::WGSL);
    Cuda: "CUDA", ["cuda", "cu", "cuh"], Engine::Code(&langs::CUDA);
    Cypher: "Cypher", ["cypher", "neo4j"], Engine::Code(&langs::CYPHER);
    Http: "HTTP", ["http", "https"], Engine::Http;
    Starlark: "Starlark", ["starlark", "bzl", "bazel"], Engine::Code(&langs::STARLARK);
    Template: "Template", ["jinja", "jinja2", "j2", "twig", "liquid", "handlebars", "hbs", "mustache", "njk", "nunjucks", "django", "erb", "ejs"], Engine::Html;
}

impl Lang {
    fn grammar(self) -> &'static Grammar {
        &GRAMMARS[self as usize]
    }

    /// What the language is called, for a label: `Rust`, `C#`, `T-SQL`.
    pub fn label(self) -> &'static str {
        self.grammar().label
    }

    /// The names a code fence may give the language, lower case.
    pub fn names(self) -> &'static [&'static str] {
        self.grammar().names
    }

    /// The language a code fence's info string names (`rust`, `rs`, `py`, `shell`, ...),
    /// case apart. `None` for any other, which is drawn plain.
    pub fn from_name(name: &str) -> Option<Lang> {
        let name = name.trim();
        let mut lower = [0u8; 16];
        if name.len() > lower.len() {
            return None;
        }
        for (d, s) in lower.iter_mut().zip(name.bytes()) {
            *d = s.to_ascii_lowercase();
        }
        let key = std::str::from_utf8(&lower[..name.len()]).ok()?;
        GRAMMARS
            .iter()
            .find(|g| g.names.contains(&key))
            .map(|g| g.lang)
    }
}

/// What a line leaves behind for the next one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    /// Normal top-level code outside any multi-line construct.
    #[default]
    Normal,
    /// In a block comment, this many levels deep.
    Block(u8),
    /// In a string that goes on over the line's end: its quote, and how it is closed.
    Str(u8, Close),
    /// In a tag of HTML, with the quote of an attribute value open (0: none).
    Tag(u8),
    /// In a CSS rule, this many braces deep.
    Rule(u8),
    /// In a fenced block of Markdown.
    Fence,
    /// In a long string (the one of `Spec::longs` at this place) that goes on over the
    /// line's end.
    Long(u8),
    /// The line goes on on the next, which is not the start of a command.
    Cont,
    /// In the text of a `<script>` (0, or 2 in a block comment this deep) or `<style>` (1, or
    /// 3 in a comment) of HTML, with the depth of its rule.
    Embed(u8, u8),
}

/// How a multi-line string ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Close {
    /// At the next quote that no backslash escapes.
    Quote,
    /// At three quotes in a row.
    Triple,
    /// At a quote followed by this many `#`.
    Raw(u8),
}

/// The tokens of one line, and the state it ends in.
pub fn tokenize(lang: Lang, line: &str, state: State) -> (Vec<Token>, State) {
    let mut lx = Lexer::new(line);
    let end = match lang.grammar().engine {
        Engine::Code(spec) => code(spec, &mut lx, state),
        Engine::Json => json(&mut lx, state),
        Engine::Toml => toml(&mut lx, state),
        Engine::Yaml => yaml(&mut lx, state),
        Engine::Html => html(&mut lx, state),
        Engine::Css => css(&mut lx, state),
        Engine::Markdown => markdown(&mut lx, state),
        Engine::Diff => diff(&mut lx, state),
        Engine::Ini => langs::ini(&mut lx, state),
        Engine::Dockerfile => langs::dockerfile(&mut lx, state),
        Engine::Makefile => langs::makefile(&mut lx, state),
        Engine::Latex => langs::latex(&mut lx, state),
        Engine::Http => langs::http(&mut lx, state),
    };
    (lx.out, end)
}

// ---- The scanner every tokeniser shares ----

struct Lexer<'a> {
    line: &'a str,
    b: &'a [u8],
    i: usize,
    out: Vec<Token>,
}

fn is_ident_start(c: u8) -> bool {
    c.is_ascii_alphabetic() || c == b'_' || c == b'$' || c >= 0x80
}

fn is_ident(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_' || c == b'$' || c >= 0x80
}

fn is_punct(c: u8) -> bool {
    matches!(
        c,
        b'{' | b'}'
            | b'['
            | b']'
            | b'('
            | b')'
            | b'<'
            | b'>'
            | b';'
            | b':'
            | b','
            | b'.'
            | b'='
            | b'+'
            | b'-'
            | b'*'
            | b'/'
            | b'%'
            | b'&'
            | b'|'
            | b'^'
            | b'!'
            | b'?'
            | b'~'
            | b'@'
            | b'#'
            | b'\\'
    )
}

impl<'a> Lexer<'a> {
    fn new(line: &'a str) -> Lexer<'a> {
        Lexer {
            line,
            b: line.as_bytes(),
            i: 0,
            out: Vec::new(),
        }
    }

    /// Advances past the next UTF-8 character at `self.i`, or does nothing at the end of the line.
    fn advance_char(&mut self) {
        if let Some(ch) = self.line[self.i..].chars().next() {
            self.i += ch.len_utf8();
        }
    }

    fn done(&self) -> bool {
        self.i >= self.b.len()
    }

    fn at(&self, o: usize) -> u8 {
        self.b.get(self.i + o).copied().unwrap_or(0)
    }

    fn starts_with(&self, s: &str) -> bool {
        self.b[self.i..].starts_with(s.as_bytes())
    }

    /// Adds `start..end`, joined to the token before it when they touch and are of a kind.
    fn push(&mut self, start: usize, end: usize, kind: Kind) {
        if start >= end || kind == Kind::Plain {
            return;
        }
        if let Some(last) = self.out.last_mut()
            && last.end as usize == start
            && last.kind == kind
            && matches!(kind, Kind::Punct | Kind::Comment | Kind::String)
        {
            last.end = end as u32;
            return;
        }
        self.out.push(Token {
            start: start as u32,
            end: end as u32,
            kind,
        });
    }

    /// The identifier from here.
    fn word(&mut self) -> Range<usize> {
        let start = self.i;
        while self.i < self.b.len() && is_ident(self.b[self.i]) {
            self.i += 1;
        }
        start..self.i
    }

    /// The name from here, as the language writes one: with the bytes it allows inside, and
    /// the `?` or `!` it may end in.
    fn word_of(&mut self, spec: &Spec) -> Range<usize> {
        let start = self.i;
        while self.i < self.b.len() {
            let c = self.b[self.i];
            let inside =
                spec.inner.contains(&c) && self.b.get(self.i + 1).is_some_and(|&n| is_ident(n));
            if is_ident(c) || inside {
                self.i += 1;
            } else {
                break;
            }
        }
        if spec.suffix && matches!(self.at(0), b'?' | b'!') && self.at(1) != b'=' {
            self.i += 1;
        }
        start..self.i
    }

    fn skip_space(&mut self) {
        while self.i < self.b.len() && self.b[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
    }

    /// A number from here: digits, letters of its base and suffix, a fraction, an exponent.
    fn number(&mut self) -> Range<usize> {
        let start = self.i;
        let hex = self.at(0) == b'0' && matches!(self.at(1), b'x' | b'X');
        self.i += 1;
        while self.i < self.b.len() {
            let c = self.b[self.i];
            let prev = self.b[self.i - 1];
            let exponent_sign = (c == b'+' || c == b'-')
                && !hex
                && matches!(prev, b'e' | b'E')
                && self.at(1).is_ascii_digit();
            let fraction = c == b'.' && self.at(1).is_ascii_digit();
            if c.is_ascii_alphanumeric() || c == b'_' || fraction || exponent_sign {
                self.i += 1;
            } else {
                break;
            }
        }
        start..self.i
    }

    /// The text of a string that starts at the quote here and is closed on this line, or the
    /// state of one that goes on. Moves past what it read.
    fn string(&mut self, close: Close, from: usize, multi: bool) -> State {
        let quote = self.at(0);
        let start = from;
        match close {
            Close::Raw(_) => {
                self.i += 1;
                self.string_body(start, quote, close)
            }
            Close::Triple => {
                self.i += 3;
                self.string_body(start, quote, close)
            }
            Close::Quote => {
                self.i += 1;
                let state = self.string_body(start, quote, close);
                if state != State::Normal && !multi {
                    State::Normal
                } else {
                    state
                }
            }
        }
    }

    /// Reads a string's body from here to its end or the line's. Marks `start..` as a string.
    fn string_body(&mut self, start: usize, quote: u8, close: Close) -> State {
        loop {
            if self.done() {
                self.push(start, self.b.len(), Kind::String);
                return State::Str(quote, close);
            }
            let c = self.b[self.i];
            if c >= 0x80 {
                self.advance_char();
                continue;
            }
            if c == b'\\' && !matches!(close, Close::Raw(_)) {
                self.i += 1;
                self.advance_char();
                continue;
            }
            if c == quote {
                match close {
                    Close::Quote => {
                        self.i += 1;
                        self.push(start, self.i, Kind::String);
                        return State::Normal;
                    }
                    Close::Triple => {
                        if self.at(1) == quote && self.at(2) == quote {
                            self.i += 3;
                            self.push(start, self.i, Kind::String);
                            return State::Normal;
                        }
                    }
                    Close::Raw(h) => {
                        let h = h as usize;
                        if (1..=h).all(|k| self.at(k) == b'#') {
                            self.i += 1 + h;
                            self.push(start, self.i, Kind::String);
                            return State::Normal;
                        }
                    }
                }
            }
            self.i += 1;
        }
    }
}

// ---- Languages that read as code ----

/// What tells one such language from the next.
struct Spec {
    keywords: &'static [&'static str],
    types: &'static [&'static str],
    line_comments: &'static [&'static str],
    block: Option<(&'static str, &'static str)>,
    nested: bool,
    quotes: &'static [u8],
    /// Quotes whose strings go on over a line's end.
    multi: &'static [u8],
    triple: bool,
    rust: bool,
    case_blind: bool,
    upper_type: bool,
    sigil_vars: bool,
    commands: bool,
    at_names: bool,
    /// A word after one of these is the name of a function, and after the next list the name
    /// of a type.
    fn_words: &'static [&'static str],
    type_words: &'static [&'static str],
    /// Strings that go from the first text to the second, over lines (Lua's `[[`, Nix's `''`).
    longs: &'static [(&'static str, &'static str)],
    /// What a dialect adds to `keywords`.
    more: &'static [&'static str],
    /// A name may hold these bytes inside it, before a letter or digit (`-` of a cmdlet, `.` of R).
    inner: &'static [u8],
    /// A name may end in `?` or `!` (Ruby, Elixir, Clojure, Julia).
    suffix: bool,
    /// `:name` is a symbol or an atom.
    symbols: bool,
    /// A name just after `(` is a call (a Lisp).
    lisp: bool,
    /// A name with a `-` in it that starts with a capital is a command (`Get-Item`).
    cmdlets: bool,
    /// A name at the start of a line with `::` after it is a function (a type signature).
    sigs: bool,
    /// `<Tag` and `</Tag` of JSX.
    jsx: bool,
}

const NONE: &[&str] = &[];

const BASE: Spec = Spec {
    keywords: NONE,
    types: NONE,
    line_comments: &["//"],
    block: Some(("/*", "*/")),
    nested: false,
    quotes: b"\"'",
    multi: b"",
    triple: false,
    rust: false,
    case_blind: false,
    upper_type: true,
    sigil_vars: false,
    commands: false,
    at_names: false,
    fn_words: NONE,
    type_words: &[
        "class",
        "struct",
        "enum",
        "interface",
        "trait",
        "type",
        "impl",
        "union",
    ],
    longs: &[],
    more: NONE,
    inner: b"",
    suffix: false,
    symbols: false,
    lisp: false,
    cmdlets: false,
    sigs: false,
    jsx: false,
};

static RUST: Spec = Spec {
    keywords: &[
        "as",
        "async",
        "await",
        "break",
        "const",
        "continue",
        "crate",
        "dyn",
        "else",
        "enum",
        "extern",
        "false",
        "fn",
        "for",
        "if",
        "impl",
        "in",
        "let",
        "loop",
        "match",
        "mod",
        "move",
        "mut",
        "pub",
        "ref",
        "return",
        "self",
        "Self",
        "static",
        "struct",
        "super",
        "trait",
        "true",
        "type",
        "unsafe",
        "use",
        "where",
        "while",
        "union",
        "macro_rules",
    ],
    types: &[
        "bool", "char", "str", "i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16", "u32",
        "u64", "u128", "usize", "f32", "f64",
    ],
    nested: true,
    quotes: b"\"'",
    multi: b"\"",
    rust: true,
    fn_words: &["fn"],
    type_words: &["struct", "enum", "trait", "type", "union", "impl"],
    ..BASE
};

static PYTHON: Spec = Spec {
    keywords: &[
        "and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del",
        "elif", "else", "except", "finally", "for", "from", "global", "if", "import", "in", "is",
        "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while", "with",
        "yield", "None", "True", "False", "match", "case", "self", "cls",
    ],
    types: &[
        "int", "str", "float", "bool", "list", "dict", "set", "tuple", "bytes", "object",
    ],
    line_comments: &["#"],
    block: None,
    triple: true,
    at_names: true,
    fn_words: &["def"],
    type_words: &["class"],
    ..BASE
};

const JS_KEYWORDS: &[&str] = &[
    "async",
    "await",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "debugger",
    "default",
    "delete",
    "do",
    "else",
    "export",
    "extends",
    "finally",
    "for",
    "function",
    "if",
    "import",
    "in",
    "instanceof",
    "let",
    "new",
    "of",
    "return",
    "super",
    "switch",
    "this",
    "throw",
    "try",
    "typeof",
    "var",
    "void",
    "while",
    "with",
    "yield",
    "static",
    "get",
    "set",
    "null",
    "undefined",
    "true",
    "false",
    "from",
    "as",
];

static JS: Spec = Spec {
    keywords: JS_KEYWORDS,
    types: &[
        "Array", "Promise", "Map", "Set", "Object", "String", "Number", "Boolean",
    ],
    quotes: b"\"'`",
    multi: b"`",
    jsx: true,
    fn_words: &["function"],
    type_words: &["class", "extends"],
    ..BASE
};

static TS: Spec = Spec {
    keywords: &[
        "async",
        "await",
        "break",
        "case",
        "catch",
        "class",
        "const",
        "continue",
        "debugger",
        "default",
        "delete",
        "do",
        "else",
        "export",
        "extends",
        "finally",
        "for",
        "function",
        "if",
        "import",
        "in",
        "instanceof",
        "let",
        "new",
        "of",
        "return",
        "super",
        "switch",
        "this",
        "throw",
        "try",
        "typeof",
        "var",
        "void",
        "while",
        "with",
        "yield",
        "static",
        "get",
        "set",
        "null",
        "undefined",
        "true",
        "false",
        "from",
        "as",
        "interface",
        "type",
        "enum",
        "implements",
        "namespace",
        "declare",
        "abstract",
        "readonly",
        "private",
        "public",
        "protected",
        "keyof",
        "infer",
        "is",
        "satisfies",
        "module",
        "override",
    ],
    types: &[
        "string", "number", "boolean", "object", "any", "unknown", "never", "bigint", "symbol",
        "Array", "Promise", "Record", "Map", "Set", "Partial", "Readonly",
    ],
    quotes: b"\"'`",
    multi: b"`",
    jsx: true,
    fn_words: &["function"],
    type_words: &[
        "class",
        "extends",
        "interface",
        "type",
        "enum",
        "implements",
    ],
    at_names: true,
    ..BASE
};

static GO: Spec = Spec {
    keywords: &[
        "break",
        "case",
        "chan",
        "const",
        "continue",
        "default",
        "defer",
        "else",
        "fallthrough",
        "for",
        "func",
        "go",
        "goto",
        "if",
        "import",
        "interface",
        "map",
        "package",
        "range",
        "return",
        "select",
        "struct",
        "switch",
        "type",
        "var",
        "nil",
        "true",
        "false",
    ],
    types: &[
        "int",
        "int8",
        "int16",
        "int32",
        "int64",
        "uint",
        "uint8",
        "uint16",
        "uint32",
        "uint64",
        "uintptr",
        "float32",
        "float64",
        "string",
        "bool",
        "byte",
        "rune",
        "error",
        "any",
        "complex64",
        "complex128",
    ],
    quotes: b"\"'`",
    multi: b"`",
    fn_words: &["func"],
    type_words: &["type", "struct", "interface"],
    ..BASE
};

const C_KEYWORDS: &[&str] = &[
    "auto", "break", "case", "const", "continue", "default", "do", "else", "enum", "extern", "for",
    "goto", "if", "inline", "register", "restrict", "return", "sizeof", "static", "struct",
    "switch", "typedef", "union", "volatile", "while", "NULL", "true", "false",
];

const C_TYPES: &[&str] = &[
    "int", "char", "short", "long", "float", "double", "void", "unsigned", "signed", "size_t",
    "ssize_t", "bool", "uint8_t", "uint16_t", "uint32_t", "uint64_t", "int8_t", "int16_t",
    "int32_t", "int64_t", "FILE", "wchar_t",
];

static C: Spec = Spec {
    keywords: C_KEYWORDS,
    types: C_TYPES,
    line_comments: &["//"],
    upper_type: false,
    type_words: &["struct", "enum", "union", "typedef"],
    ..BASE
};

static CPP: Spec = Spec {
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
        "inline",
        "register",
        "return",
        "sizeof",
        "static",
        "struct",
        "switch",
        "typedef",
        "union",
        "volatile",
        "while",
        "nullptr",
        "true",
        "false",
        "class",
        "namespace",
        "template",
        "typename",
        "public",
        "private",
        "protected",
        "virtual",
        "override",
        "final",
        "new",
        "delete",
        "this",
        "using",
        "constexpr",
        "noexcept",
        "operator",
        "try",
        "catch",
        "throw",
        "explicit",
        "friend",
        "mutable",
        "static_cast",
        "dynamic_cast",
        "reinterpret_cast",
        "const_cast",
        "concept",
        "requires",
        "co_await",
        "co_return",
        "co_yield",
        "decltype",
        "NULL",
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
        "size_t",
        "bool",
        "string",
        "vector",
        "map",
        "set",
        "unique_ptr",
        "shared_ptr",
        "uint8_t",
        "uint16_t",
        "uint32_t",
        "uint64_t",
        "int8_t",
        "int16_t",
        "int32_t",
        "int64_t",
        "wchar_t",
        "optional",
        "array",
    ],
    type_words: &["struct", "enum", "union", "typedef", "class", "namespace"],
    ..BASE
};

static JAVA: Spec = Spec {
    keywords: &[
        "abstract",
        "assert",
        "break",
        "case",
        "catch",
        "class",
        "continue",
        "default",
        "do",
        "else",
        "enum",
        "extends",
        "final",
        "finally",
        "for",
        "if",
        "implements",
        "import",
        "instanceof",
        "interface",
        "native",
        "new",
        "package",
        "private",
        "protected",
        "public",
        "return",
        "static",
        "super",
        "switch",
        "synchronized",
        "this",
        "throw",
        "throws",
        "transient",
        "try",
        "volatile",
        "while",
        "var",
        "null",
        "true",
        "false",
        "record",
        "sealed",
        "permits",
        "yield",
    ],
    types: &[
        "int", "long", "short", "byte", "char", "boolean", "float", "double", "void", "String",
        "Object", "List", "Map", "Set", "Integer", "Long", "Double", "Boolean",
    ],
    triple: true,
    at_names: true,
    type_words: &[
        "class",
        "interface",
        "enum",
        "extends",
        "implements",
        "record",
    ],
    ..BASE
};

static SWIFT: Spec = Spec {
    keywords: &[
        "associatedtype",
        "class",
        "deinit",
        "enum",
        "extension",
        "fileprivate",
        "func",
        "import",
        "init",
        "inout",
        "internal",
        "let",
        "open",
        "operator",
        "private",
        "protocol",
        "public",
        "rethrows",
        "static",
        "struct",
        "subscript",
        "typealias",
        "var",
        "break",
        "case",
        "continue",
        "default",
        "defer",
        "do",
        "else",
        "fallthrough",
        "for",
        "guard",
        "if",
        "in",
        "repeat",
        "return",
        "switch",
        "where",
        "while",
        "as",
        "catch",
        "false",
        "is",
        "nil",
        "super",
        "self",
        "Self",
        "throw",
        "throws",
        "true",
        "try",
        "async",
        "await",
        "actor",
        "some",
        "any",
        "mutating",
        "override",
        "final",
        "lazy",
        "weak",
        "unowned",
    ],
    types: &[
        "Int",
        "Double",
        "Float",
        "String",
        "Bool",
        "Array",
        "Dictionary",
        "Optional",
        "Void",
        "Character",
        "Set",
        "Any",
        "UInt",
        "Int64",
        "Int32",
    ],
    nested: true,
    triple: true,
    at_names: true,
    fn_words: &["func"],
    type_words: &[
        "class",
        "struct",
        "enum",
        "protocol",
        "extension",
        "typealias",
        "actor",
    ],
    ..BASE
};

static BASH: Spec = Spec {
    keywords: &[
        "if", "then", "else", "elif", "fi", "case", "esac", "for", "select", "while", "until",
        "do", "done", "in", "function", "return", "exit", "break", "continue", "local", "export",
        "readonly", "declare", "unset", "shift", "source", "alias", "eval", "exec", "set", "trap",
        "true", "false",
    ],
    line_comments: &["#"],
    block: None,
    multi: b"\"'",
    upper_type: false,
    sigil_vars: true,
    commands: true,
    fn_words: &["function"],
    type_words: NONE,
    ..BASE
};

const SQL: Spec = Spec {
    keywords: &[
        "select",
        "from",
        "where",
        "and",
        "or",
        "not",
        "insert",
        "into",
        "values",
        "update",
        "set",
        "delete",
        "create",
        "table",
        "drop",
        "alter",
        "add",
        "column",
        "index",
        "primary",
        "key",
        "foreign",
        "references",
        "join",
        "inner",
        "outer",
        "left",
        "right",
        "full",
        "cross",
        "on",
        "group",
        "by",
        "order",
        "having",
        "limit",
        "offset",
        "as",
        "distinct",
        "union",
        "all",
        "null",
        "is",
        "in",
        "like",
        "ilike",
        "between",
        "exists",
        "case",
        "when",
        "then",
        "else",
        "end",
        "default",
        "unique",
        "constraint",
        "check",
        "view",
        "with",
        "desc",
        "asc",
        "begin",
        "commit",
        "rollback",
        "transaction",
        "returning",
        "using",
        "over",
        "partition",
        "if",
        "cascade",
        "true",
        "false",
        "truncate",
        "explain",
    ],
    types: &[
        "int",
        "integer",
        "bigint",
        "smallint",
        "varchar",
        "char",
        "text",
        "boolean",
        "bool",
        "date",
        "timestamp",
        "timestamptz",
        "float",
        "double",
        "decimal",
        "numeric",
        "serial",
        "uuid",
        "json",
        "jsonb",
        "real",
        "blob",
        "time",
        "interval",
    ],
    line_comments: &["--"],
    quotes: b"\"'`",
    multi: b"'\"",
    case_blind: true,
    upper_type: false,
    type_words: NONE,
    ..BASE
};

fn listed(list: &[&str], word: &str, blind: bool) -> bool {
    if blind {
        list.iter().any(|k| k.eq_ignore_ascii_case(word))
    } else {
        list.contains(&word)
    }
}

/// Words that start a command in a shell: after one of these the next word is a command.
fn opens_command(c: u8) -> bool {
    matches!(c, b'|' | b';' | b'&' | b'(' | b'`' | b'{')
}

fn code(spec: &Spec, lx: &mut Lexer, mut state: State) -> State {
    // What a line that goes on from the one before first has to finish.
    match state {
        State::Block(depth) => {
            let (_, close) = spec.block.unwrap_or(("", "*/"));
            state = block_comment(spec, lx, 0, depth, close);
        }
        State::Str(quote, close) => {
            let start = 0;
            state = lx.string_body(start, quote, close);
        }
        State::Long(i) => {
            let close = spec.longs.get(usize::from(i)).map_or("", |l| l.1);
            state = long_string(lx, 0, close, i);
        }
        _ => {}
    }
    let mut prev_word = "";
    let mut command = spec.commands;
    while !lx.done() {
        if state != State::Normal {
            // A multi-line string or comment that did not close: the rest of the line is in it.
            return state;
        }
        let c = lx.b[lx.i];
        if c.is_ascii_whitespace() {
            lx.i += 1;
            continue;
        }
        let at = lx.i;
        // Comments: a block first, which a line comment may begin with (Lua's `--[[`).
        if let Some((open, close)) = spec.block
            && lx.starts_with(open)
        {
            lx.i += open.len();
            state = block_comment(spec, lx, at, 1, close);
            continue;
        }
        if spec.line_comments.iter().any(|lc| lx.starts_with(lc)) {
            lx.push(at, lx.b.len(), Kind::Comment);
            lx.i = lx.b.len();
            return State::Normal;
        }
        if let Some(i) = spec.longs.iter().position(|l| lx.starts_with(l.0)) {
            lx.i += spec.longs[i].0.len();
            state = long_string(lx, at, spec.longs[i].1, i as u8);
            prev_word = "";
            continue;
        }
        // Rust attributes.
        if spec.rust && c == b'#' && (lx.at(1) == b'[' || (lx.at(1) == b'!' && lx.at(2) == b'[')) {
            let mut depth = 0;
            while !lx.done() {
                match lx.b[lx.i] {
                    b'[' => depth += 1,
                    b']' => {
                        depth -= 1;
                        if depth == 0 {
                            lx.i += 1;
                            break;
                        }
                    }
                    _ => {}
                }
                lx.i += 1;
            }
            lx.push(at, lx.i, Kind::Type);
            prev_word = "";
            continue;
        }
        // Strings.
        if spec.quotes.contains(&c) {
            if c == b'\'' && spec.rust {
                // A lifetime or a character.
                let is_char = lx.at(1) == b'\\'
                    || (lx.at(1) != 0 && lx.at(2) == b'\'')
                    || (lx.at(1) >= 0x80 && lx.line[at + 1..].chars().nth(1) == Some('\''));
                if !is_char && is_ident_start(lx.at(1)) {
                    lx.i += 1;
                    lx.word();
                    lx.push(at, lx.i, Kind::Type);
                    prev_word = "";
                    continue;
                }
            }
            let triple = spec.triple && lx.at(1) == c && lx.at(2) == c;
            let close = if triple { Close::Triple } else { Close::Quote };
            let multi = spec.multi.contains(&c);
            state = lx.string(close, at, multi);
            prev_word = "";
            command = false;
            continue;
        }
        if c.is_ascii_digit() || (c == b'.' && lx.at(1).is_ascii_digit() && !spec.commands) {
            let r = lx.number();
            lx.push(r.start, r.end, Kind::Number);
            prev_word = "";
            continue;
        }
        // Shell variables.
        if spec.sigil_vars && c == b'$' {
            lx.i += 1;
            if lx.at(0) == b'{' {
                while !lx.done() && lx.b[lx.i] != b'}' {
                    lx.i += 1;
                }
                lx.i = (lx.i + 1).min(lx.b.len());
            } else if lx.at(0) == b'(' {
                lx.i += 1;
                lx.push(at, lx.i, Kind::Punct);
                command = true;
                continue;
            } else if is_ident_start(lx.at(0)) {
                lx.word();
            } else {
                lx.advance_char();
            }
            lx.push(at, lx.i, Kind::Type);
            command = false;
            continue;
        }
        if is_ident_start(c) {
            let r = lx.word_of(spec);
            let w = &lx.line[r.clone()];
            // A prefix of a string: `r"..."`, `b'x'`, `f"..."`, `r#"..."#`.
            if matches!(w, "r" | "b" | "br" | "rb" | "f" | "u" | "rf" | "fr" | "ur")
                && (spec.rust || spec.triple)
                && (spec.quotes.contains(&lx.at(0)) || (spec.rust && lx.at(0) == b'#'))
                && !(spec.rust && w == "f")
            {
                let raw = w.contains('r');
                let mut hashes = 0usize;
                if spec.rust && raw {
                    while lx.at(hashes) == b'#' && hashes <= usize::from(u8::MAX) {
                        hashes += 1;
                    }
                }
                let q = lx.at(hashes);
                if spec.quotes.contains(&q)
                    && let Some(close) = if spec.rust && raw {
                        u8::try_from(hashes).ok().map(Close::Raw)
                    } else if spec.triple && lx.at(1) == q && lx.at(2) == q {
                        Some(Close::Triple)
                    } else {
                        Some(Close::Quote)
                    }
                {
                    lx.i += hashes;
                    let multi = spec.multi.contains(&q);
                    state = lx.string(close, at, multi);
                    prev_word = "";
                    continue;
                }
            }
            let after = lx.at(0);
            let call = spec.lisp && at > 0 && lx.b[at - 1] == b'(';
            let kind = if listed(spec.keywords, w, spec.case_blind)
                || listed(spec.more, w, spec.case_blind)
            {
                if spec.commands {
                    command = matches!(
                        w,
                        "then" | "do" | "else" | "elif" | "if" | "while" | "until"
                    );
                }
                Kind::Keyword
            } else if listed(spec.fn_words, prev_word, false) {
                Kind::Function
            } else if listed(spec.type_words, prev_word, false) && is_ident_start(w.as_bytes()[0]) {
                Kind::Type
            } else if spec.commands && command {
                command = false;
                Kind::Function
            } else if spec.rust && after == b'!' && matches!(lx.at(1), b'(' | b'[' | b'{') {
                lx.i += 1;
                Kind::Function
            } else if call
                || (spec.cmdlets && w.contains('-') && w.as_bytes()[0].is_ascii_uppercase())
                || (spec.sigs && at == 0 && lx.line[lx.i..].trim_start().starts_with("::"))
            {
                Kind::Function
            } else if after == b'(' && !spec.commands {
                if listed(spec.types, w, spec.case_blind) {
                    Kind::Type
                } else {
                    Kind::Function
                }
            } else if listed(spec.types, w, spec.case_blind)
                || (spec.upper_type
                    && w.as_bytes()[0].is_ascii_uppercase()
                    && w.bytes().any(|b| b.is_ascii_lowercase()))
            {
                Kind::Type
            } else {
                Kind::Plain
            };
            lx.push(r.start, lx.i, kind);
            prev_word = if kind == Kind::Keyword || kind == Kind::Plain {
                &lx.line[r]
            } else {
                ""
            };
            continue;
        }
        // A symbol or an atom: `:name`, not the second colon of `::`.
        if spec.symbols
            && c == b':'
            && is_ident_start(lx.at(1))
            && !(at > 0 && (is_ident(lx.b[at - 1]) || lx.b[at - 1] == b':'))
        {
            lx.i += 1;
            lx.word_of(spec);
            lx.push(at, lx.i, Kind::Type);
            prev_word = "";
            continue;
        }
        // The name of a tag in JSX: `<Button`, `</div`, not a comparison.
        if spec.jsx && c == b'<' && jsx_tag(lx) {
            prev_word = "";
            continue;
        }
        if spec.at_names && c == b'@' && is_ident_start(lx.at(1)) {
            lx.i += 1;
            lx.word();
            lx.push(at, lx.i, Kind::Type);
            prev_word = "";
            continue;
        }
        if is_punct(c) {
            lx.i += 1;
            lx.push(at, lx.i, Kind::Punct);
            if spec.commands {
                command = opens_command(c);
            }
            prev_word = "";
            continue;
        }
        lx.i += 1;
        prev_word = "";
    }
    state
}

/// Reads a long string from `lx.i` to `close` or the line's end; it began at `start`.
fn long_string(lx: &mut Lexer, start: usize, close: &str, id: u8) -> State {
    while !lx.done() {
        if lx.starts_with(close) {
            lx.i += close.len();
            lx.push(start, lx.i, Kind::String);
            return State::Normal;
        }
        lx.i += 1;
    }
    lx.push(start, lx.b.len(), Kind::String);
    State::Long(id)
}

/// A JSX tag's start at `<`: the name coloured, and `lx.i` after it; `false` (nothing moved)
/// where `<` is a comparison, which a name or number before it tells.
fn jsx_tag(lx: &mut Lexer) -> bool {
    let at = lx.i;
    let before = lx.line[..at].trim_end().bytes().next_back();
    if before.is_some_and(|b| is_ident(b) || matches!(b, b')' | b']')) {
        return false;
    }
    let mut j = at + 1;
    if lx.b.get(j) == Some(&b'/') {
        j += 1;
    }
    if !lx
        .b
        .get(j)
        .is_some_and(|&b| b.is_ascii_alphabetic() || b == b'>')
    {
        return false;
    }
    lx.push(at, j, Kind::Punct);
    let start = j;
    while j < lx.b.len() && (is_ident(lx.b[j]) || matches!(lx.b[j], b'.' | b'-' | b':')) {
        j += 1;
    }
    let kind = if lx.b[start..j].first().is_some_and(u8::is_ascii_uppercase) {
        Kind::Type
    } else {
        Kind::Keyword
    };
    lx.push(start, j, kind);
    lx.i = j;
    true
}

/// Reads a block comment from `lx.i`, at `depth` levels, that started at `start` (or at the
/// line's start when it goes on from the line before).
fn block_comment(spec: &Spec, lx: &mut Lexer, start: usize, mut depth: u8, close: &str) -> State {
    let open = spec.block.map_or("/*", |b| b.0);
    while !lx.done() {
        if lx.starts_with(close) {
            lx.i += close.len();
            depth = depth.saturating_sub(1);
            if depth == 0 {
                lx.push(start, lx.i, Kind::Comment);
                return State::Normal;
            }
        } else if spec.nested && lx.starts_with(open) {
            lx.i += open.len();
            depth = depth.saturating_add(1);
        } else {
            lx.i += 1;
        }
    }
    lx.push(start, lx.b.len(), Kind::Comment);
    State::Block(depth)
}

// ---- Data and markup ----

fn json(lx: &mut Lexer, mut state: State) -> State {
    if let State::Str(quote, close) = state {
        state = lx.string_body(0, quote, close);
        if state != State::Normal {
            return state;
        }
    }
    while !lx.done() {
        let c = lx.b[lx.i];
        let at = lx.i;
        match c {
            b'"' => {
                lx.string(Close::Quote, at, false);
                let end = lx.i;
                let mut j = end;
                while j < lx.b.len() && lx.b[j].is_ascii_whitespace() {
                    j += 1;
                }
                if lx.b.get(j) == Some(&b':') {
                    // A key.
                    if let Some(t) = lx.out.last_mut() {
                        t.kind = Kind::Type;
                    }
                }
            }
            b'/' if lx.at(1) == b'/' => {
                lx.push(at, lx.b.len(), Kind::Comment);
                lx.i = lx.b.len();
            }
            b'-' | b'0'..=b'9' if c != b'-' || lx.at(1).is_ascii_digit() => {
                let r = lx.number();
                lx.push(r.start, r.end, Kind::Number);
            }
            c if c.is_ascii_alphabetic() => {
                let r = lx.word();
                let kind = if matches!(&lx.line[r.clone()], "true" | "false" | "null") {
                    Kind::Keyword
                } else {
                    Kind::Plain
                };
                lx.push(r.start, r.end, kind);
            }
            c if is_punct(c) => {
                lx.i += 1;
                lx.push(at, lx.i, Kind::Punct);
            }
            _ => lx.advance_char(),
        }
    }
    State::Normal
}

fn toml(lx: &mut Lexer, mut state: State) -> State {
    if let State::Str(quote, close) = state {
        state = lx.string_body(0, quote, close);
        if state != State::Normal {
            return state;
        }
    }
    lx.skip_space();
    // A table header: the whole `[name]` or `[[name]]`.
    if lx.at(0) == b'[' {
        let start = lx.i;
        let end = lx.line[start..].find('#').map_or(lx.b.len(), |p| start + p);
        let body = lx.line[start..end].trim_end();
        if body.ends_with(']') {
            lx.push(start, start + body.len(), Kind::Type);
            lx.i = start + body.len();
        }
    }
    while !lx.done() {
        let c = lx.b[lx.i];
        let at = lx.i;
        if c.is_ascii_whitespace() {
            lx.i += 1;
        } else if c == b'#' {
            lx.push(at, lx.b.len(), Kind::Comment);
            lx.i = lx.b.len();
        } else if c == b'"' || c == b'\'' {
            let triple = lx.at(1) == c && lx.at(2) == c;
            let close = if triple { Close::Triple } else { Close::Quote };
            // A quoted key.
            state = lx.string(close, at, false);
            if state == State::Normal {
                let mut j = lx.i;
                while j < lx.b.len() && lx.b[j] == b' ' {
                    j += 1;
                }
                if lx.b.get(j) == Some(&b'=')
                    && let Some(t) = lx.out.last_mut()
                {
                    t.kind = Kind::Type;
                }
            } else if !triple {
                state = State::Normal;
            }
            if state != State::Normal {
                return state;
            }
        } else if c.is_ascii_digit() || ((c == b'+' || c == b'-') && lx.at(1).is_ascii_digit()) {
            // Numbers and dates: `1979-05-27T07:32:00Z` is one token.
            lx.i += 1;
            while !lx.done()
                && (lx.b[lx.i].is_ascii_alphanumeric()
                    || matches!(lx.b[lx.i], b'_' | b'.' | b'-' | b':' | b'+'))
            {
                lx.i += 1;
            }
            lx.push(at, lx.i, Kind::Number);
        } else if is_ident_start(c) || c == b'-' {
            while !lx.done() && (is_ident(lx.b[lx.i]) || lx.b[lx.i] == b'-' || lx.b[lx.i] == b'.') {
                lx.i += 1;
            }
            let w = &lx.line[at..lx.i];
            let mut j = lx.i;
            while j < lx.b.len() && lx.b[j] == b' ' {
                j += 1;
            }
            let kind = if lx.b.get(j) == Some(&b'=') {
                Kind::Type
            } else if matches!(w, "true" | "false" | "inf" | "nan") {
                Kind::Keyword
            } else {
                Kind::Plain
            };
            lx.push(at, lx.i, kind);
        } else if is_punct(c) {
            lx.i += 1;
            lx.push(at, lx.i, Kind::Punct);
        } else {
            lx.i += 1;
        }
    }
    State::Normal
}

fn yaml(lx: &mut Lexer, _state: State) -> State {
    let line = lx.line;
    let trimmed = line.trim_start();
    let indent = line.len() - trimmed.len();
    if trimmed.starts_with("---") || trimmed.starts_with("...") {
        lx.push(indent, indent + 3, Kind::Punct);
        lx.i = indent + 3;
    } else {
        lx.i = indent;
    }
    // `- ` list marks, then an optional `key:`.
    loop {
        lx.skip_space();
        if lx.at(0) == b'-' && matches!(lx.at(1), b' ' | 0) {
            lx.push(lx.i, lx.i + 1, Kind::Punct);
            lx.i += 1;
        } else {
            break;
        }
    }
    if let Some(len) = yaml_key(&lx.line[lx.i..]) {
        let start = lx.i;
        lx.push(start, start + len, Kind::Type);
        lx.push(start + len, start + len + 1, Kind::Punct);
        lx.i = start + len + 1;
    }
    while !lx.done() {
        let c = lx.b[lx.i];
        let at = lx.i;
        if c.is_ascii_whitespace() {
            lx.i += 1;
        } else if c == b'#' && (at == 0 || lx.b[at - 1].is_ascii_whitespace()) {
            lx.push(at, lx.b.len(), Kind::Comment);
            lx.i = lx.b.len();
        } else if c == b'"' || c == b'\'' {
            lx.string(Close::Quote, at, false);
        } else if c == b'&' || c == b'*' || c == b'!' {
            lx.i += 1;
            while !lx.done() && !lx.b[lx.i].is_ascii_whitespace() {
                lx.i += 1;
            }
            lx.push(at, lx.i, Kind::Function);
        } else if c.is_ascii_digit() || ((c == b'-' || c == b'+') && lx.at(1).is_ascii_digit()) {
            let r = lx.number();
            // `1.2.3` or `2024-01-01` read as words, not numbers.
            lx.push(r.start, r.end, Kind::Number);
        } else if is_ident_start(c) {
            while !lx.done() && !matches!(lx.b[lx.i], b' ' | b',' | b']' | b'}' | b'#') {
                lx.i += 1;
            }
            let w = &lx.line[at..lx.i];
            let kind = if matches!(
                w,
                "true" | "false" | "null" | "yes" | "no" | "on" | "off" | "True" | "False" | "~"
            ) {
                Kind::Keyword
            } else {
                Kind::Plain
            };
            lx.push(at, lx.i, kind);
        } else if matches!(
            c,
            b'|' | b'>' | b'[' | b']' | b'{' | b'}' | b',' | b':' | b'~'
        ) {
            lx.i += 1;
            lx.push(at, lx.i, Kind::Punct);
        } else {
            lx.i += 1;
        }
    }
    State::Normal
}

/// The length of the key `text` starts with when it is `key:` followed by a space or the end.
fn yaml_key(text: &str) -> Option<usize> {
    let b = text.as_bytes();
    let mut i = 0;
    if matches!(b.first(), Some(b'"' | b'\'')) {
        let q = b[0];
        i = 1;
        while i < b.len() && b[i] != q {
            i += 1;
        }
        i += 1;
    } else {
        while i < b.len() && (is_ident(b[i]) || matches!(b[i], b'.' | b'-' | b'/' | b' ')) {
            i += 1;
        }
        // A key does not end in a space: `a b :` is a sentence.
        if i > 0 && b[i - 1] == b' ' {
            return None;
        }
    }
    if i == 0 || i > b.len() {
        return None;
    }
    let key = &text[..i];
    (b.get(i) == Some(&b':') && b.get(i + 1).is_none_or(|c| *c == b' ')).then_some(key.len())
}

fn html(lx: &mut Lexer, mut state: State) -> State {
    // A comment, or a tag's attributes, that goes on from the line before.
    if let State::Block(_) = state {
        state = html_comment(lx, 0);
    }
    if let State::Tag(q) = state {
        state = html_tag(lx, q);
    }
    while !lx.done() {
        if let State::Embed(kind, depth) = state {
            state = html_embed(lx, kind, depth);
            continue;
        }
        if state != State::Normal {
            return state;
        }
        let at = lx.i;
        match lx.b[lx.i] {
            b'<' if lx.starts_with("<!--") => {
                lx.i += 4;
                state = html_comment(lx, at);
            }
            b'<' if matches!(lx.at(1), b'/' | b'!' | b'?') || lx.at(1).is_ascii_alphabetic() => {
                lx.i += 1;
                lx.push(at, lx.i, Kind::Punct);
                if matches!(lx.at(0), b'/' | b'!' | b'?') {
                    lx.i += 1;
                    lx.push(lx.i - 1, lx.i, Kind::Punct);
                }
                let w = lx.i;
                while !lx.done() && (is_ident(lx.b[lx.i]) || matches!(lx.b[lx.i], b'-' | b':')) {
                    lx.i += 1;
                }
                lx.push(w, lx.i, Kind::Keyword);
                let name = &lx.line[w..lx.i];
                let opens = lx.b[at + 1] != b'/';
                let embedded = if !opens {
                    None
                } else if name.eq_ignore_ascii_case("script") {
                    Some(0)
                } else if name.eq_ignore_ascii_case("style") {
                    Some(1)
                } else {
                    None
                };
                state = html_tag(lx, 0);
                // The text of a script or a style is read as the language it is.
                if let Some(kind) = embedded
                    && state == State::Normal
                    && lx.b[lx.i - 1] == b'>'
                    && lx.b.get(lx.i.wrapping_sub(2)) != Some(&b'/')
                {
                    state = State::Embed(kind, 0);
                }
            }
            b'&' => {
                lx.i += 1;
                while !lx.done() && (lx.b[lx.i].is_ascii_alphanumeric() || lx.b[lx.i] == b'#') {
                    lx.i += 1;
                }
                if lx.at(0) == b';' {
                    lx.i += 1;
                    lx.push(at, lx.i, Kind::Number);
                }
            }
            _ => lx.advance_char(),
        }
    }
    state
}

/// The text of a `<script>` (kind 0, 2) or `<style>` (1, 3) from here to its closing tag or
/// the line's end, in the colours of the language it is. A comment or a rule that goes on over
/// the line's end is kept (kinds 2 and 3, and the rule's depth); a string is not.
fn html_embed(lx: &mut Lexer, kind: u8, depth: u8) -> State {
    let close: &[u8] = if kind.is_multiple_of(2) {
        b"</script"
    } else {
        b"</style"
    };
    let from = lx.i;
    let end = (from..lx.b.len())
        .find(|&i| {
            lx.b[i..]
                .get(..close.len())
                .is_some_and(|w| w.eq_ignore_ascii_case(close))
        })
        .unwrap_or(lx.b.len());
    let mut inner = Lexer::new(&lx.line[..end]);
    inner.i = from;
    let left = match kind {
        0 => code(&JS, &mut inner, State::Normal),
        2 => code(&JS, &mut inner, State::Block(depth)),
        1 => css(
            &mut inner,
            if depth > 0 {
                State::Rule(depth)
            } else {
                State::Normal
            },
        ),
        _ => css(&mut inner, State::Block(depth)),
    };
    lx.out.append(&mut inner.out);
    lx.i = end;
    if end < lx.b.len() {
        return State::Normal;
    }
    match (kind.is_multiple_of(2), left) {
        (true, State::Block(d)) => State::Embed(2, d),
        (false, State::Block(d)) => State::Embed(3, d),
        (false, State::Rule(d)) => State::Embed(1, d),
        (true, _) => State::Embed(0, 0),
        (false, _) => State::Embed(1, 0),
    }
}

fn html_comment(lx: &mut Lexer, start: usize) -> State {
    while !lx.done() {
        if lx.starts_with("-->") {
            lx.i += 3;
            lx.push(start, lx.i, Kind::Comment);
            return State::Normal;
        }
        lx.i += 1;
    }
    lx.push(start, lx.b.len(), Kind::Comment);
    State::Block(1)
}

/// The inside of a tag from here to its `>`: attribute names, `=`, values.
fn html_tag(lx: &mut Lexer, quote: u8) -> State {
    if quote != 0 {
        let st = lx.string_body(0, quote, Close::Quote);
        if st != State::Normal {
            return State::Tag(quote);
        }
    }
    while !lx.done() {
        let c = lx.b[lx.i];
        let at = lx.i;
        match c {
            b'>' => {
                lx.i += 1;
                lx.push(at, lx.i, Kind::Punct);
                return State::Normal;
            }
            b'/' | b'=' | b'?' => {
                lx.i += 1;
                lx.push(at, lx.i, Kind::Punct);
            }
            b'"' | b'\'' => {
                let st = lx.string(Close::Quote, at, true);
                if st != State::Normal {
                    return State::Tag(c);
                }
            }
            c if is_ident_start(c) => {
                while !lx.done() && (is_ident(lx.b[lx.i]) || matches!(lx.b[lx.i], b'-' | b':')) {
                    lx.i += 1;
                }
                lx.push(at, lx.i, Kind::Type);
            }
            _ => lx.advance_char(),
        }
    }
    State::Tag(0)
}

fn css(lx: &mut Lexer, mut state: State) -> State {
    let mut depth = 0u8;
    if let State::Block(_) = state {
        state = css_comment(lx, 0);
        if state != State::Normal {
            return state;
        }
    }
    if let State::Rule(d) = state {
        depth = d;
    }
    // In a rule, a word before a `:` is a property; outside, a word is part of a selector.
    let mut after_colon = false;
    while !lx.done() {
        let c = lx.b[lx.i];
        let at = lx.i;
        if c.is_ascii_whitespace() {
            lx.i += 1;
        } else if lx.starts_with("/*") {
            lx.i += 2;
            let st = css_comment(lx, at);
            if st != State::Normal {
                return st;
            }
        } else if c == b'"' || c == b'\'' {
            lx.string(Close::Quote, at, false);
        } else if c == b'{' {
            depth = depth.saturating_add(1);
            after_colon = false;
            lx.i += 1;
            lx.push(at, lx.i, Kind::Punct);
        } else if c == b'}' {
            depth = depth.saturating_sub(1);
            after_colon = false;
            lx.i += 1;
            lx.push(at, lx.i, Kind::Punct);
        } else if c == b';' {
            after_colon = false;
            lx.i += 1;
            lx.push(at, lx.i, Kind::Punct);
        } else if c == b'@' {
            lx.i += 1;
            while !lx.done() && (is_ident(lx.b[lx.i]) || lx.b[lx.i] == b'-') {
                lx.i += 1;
            }
            lx.push(at, lx.i, Kind::Keyword);
        } else if c == b'#' && (depth > 0 || after_colon) {
            lx.i += 1;
            while !lx.done() && lx.b[lx.i].is_ascii_hexdigit() {
                lx.i += 1;
            }
            lx.push(at, lx.i, Kind::Number);
        } else if c.is_ascii_digit()
            || ((c == b'.' || c == b'-' || c == b'+') && lx.at(1).is_ascii_digit() && depth > 0)
        {
            lx.i += 1;
            while !lx.done()
                && (lx.b[lx.i].is_ascii_alphanumeric() || lx.b[lx.i] == b'.' || lx.b[lx.i] == b'%')
            {
                lx.i += 1;
            }
            lx.push(at, lx.i, Kind::Number);
        } else if is_ident_start(c) || c == b'-' || c == b'.' || (c == b'#' && depth == 0) {
            lx.i += 1;
            while !lx.done() && (is_ident(lx.b[lx.i]) || lx.b[lx.i] == b'-') {
                lx.i += 1;
            }
            let w = &lx.line[at..lx.i];
            let next = lx.at(0);
            let kind = if depth > 0 {
                if next == b'(' {
                    Kind::Function
                } else if !after_colon && lx.line[lx.i..].trim_start().starts_with(':') {
                    Kind::Type
                } else if after_colon && w == "important" {
                    Kind::Keyword
                } else {
                    Kind::Plain
                }
            } else if w.starts_with('.') || w.starts_with('#') {
                Kind::Type
            } else {
                Kind::Keyword
            };
            lx.push(at, lx.i, kind);
        } else if c == b':' {
            // Inside a rule `:` ends a property; outside it starts a pseudo-class.
            lx.i += 1;
            if depth > 0 {
                after_colon = true;
                lx.push(at, lx.i, Kind::Punct);
            } else {
                while !lx.done() && (is_ident(lx.b[lx.i]) || matches!(lx.b[lx.i], b'-' | b':')) {
                    lx.i += 1;
                }
                lx.push(at, lx.i, Kind::Function);
            }
        } else if is_punct(c) || c == b'!' {
            lx.i += 1;
            lx.push(at, lx.i, Kind::Punct);
        } else {
            lx.i += 1;
        }
    }
    if depth > 0 {
        State::Rule(depth)
    } else {
        State::Normal
    }
}

fn css_comment(lx: &mut Lexer, start: usize) -> State {
    while !lx.done() {
        if lx.starts_with("*/") {
            lx.i += 2;
            lx.push(start, lx.i, Kind::Comment);
            return State::Normal;
        }
        lx.i += 1;
    }
    lx.push(start, lx.b.len(), Kind::Comment);
    State::Block(1)
}

fn markdown(lx: &mut Lexer, state: State) -> State {
    let line = lx.line;
    let trimmed = line.trim_start();
    let indent = line.len() - trimmed.len();
    let fence = trimmed.starts_with("```") || trimmed.starts_with("~~~");
    if state == State::Fence {
        if fence {
            lx.push(0, line.len(), Kind::Comment);
            return State::Normal;
        }
        lx.push(0, line.len(), Kind::String);
        return State::Fence;
    }
    if fence {
        lx.push(0, line.len(), Kind::Comment);
        return State::Fence;
    }
    if trimmed.starts_with('#') && trimmed.trim_start_matches('#').starts_with([' ', '\t']) {
        lx.push(indent, line.len(), Kind::Keyword);
        return State::Normal;
    }
    if trimmed.starts_with('>') {
        lx.push(indent, indent + 1, Kind::Comment);
        lx.i = indent + 1;
    } else if trimmed.starts_with("- ") || trimmed.starts_with("* ") || trimmed.starts_with("+ ") {
        lx.push(indent, indent + 1, Kind::Punct);
        lx.i = indent + 1;
    } else {
        let digits = trimmed.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0 && trimmed[digits..].starts_with(". ") {
            lx.push(indent, indent + digits + 1, Kind::Punct);
            lx.i = indent + digits + 1;
        } else if trimmed.len() >= 3 && trimmed.bytes().all(|b| matches!(b, b'-' | b'*' | b'_')) {
            lx.push(indent, line.len(), Kind::Punct);
            return State::Normal;
        }
    }
    // What closes a mark is looked for to the end of the line: where there is none for one mark,
    // there is none for those after it, and it is not looked for again.
    let (mut links, mut tags) = (true, true);
    let ticks = tick_runs(lx.b);
    while !lx.done() {
        let c = lx.b[lx.i];
        let at = lx.i;
        match c {
            b'`' => {
                let n = lx.b[lx.i..].iter().take_while(|&&b| b == b'`').count();
                lx.i += n;
                let next = ticks.partition_point(|&(pos, _)| pos <= at);
                if ticks.get(next).is_some_and(|&(_, longest)| longest >= n)
                    && let Some(p) = lx.line[lx.i..].find(&"`".repeat(n))
                {
                    lx.i += p + n;
                }
                lx.push(at, lx.i, Kind::String);
            }
            b'[' => {
                // `[text](url)`: the text as a function name, the address as a comment.
                lx.i += 1;
                let rest = &lx.line[lx.i..];
                let found = links
                    .then(|| rest.find("]("))
                    .flatten()
                    .and_then(|p| Some((p, rest[p + 2..].find(')')?)));
                links = found.is_some();
                if let Some((p, q)) = found {
                    let text_end = lx.i + p;
                    lx.push(at, text_end + 1, Kind::Function);
                    let end = text_end + 2 + q + 1;
                    lx.push(text_end + 1, end, Kind::Comment);
                    lx.i = end;
                }
            }
            b'*' | b'_' if lx.at(1) == c => {
                // `**strong**` as a keyword.
                let rest = &lx.line[lx.i + 2..];
                let pat = if c == b'*' { "**" } else { "__" };
                if let Some(p) = rest.find(pat)
                    && p > 0
                {
                    lx.i += 2 + p + 2;
                    lx.push(at, lx.i, Kind::Keyword);
                } else {
                    lx.i += 2;
                }
            }
            b'<' if tags && (lx.at(1).is_ascii_alphabetic() || lx.at(1) == b'/') => {
                if let Some(p) = lx.line[lx.i..].find('>') {
                    lx.i += p + 1;
                    lx.push(at, lx.i, Kind::Type);
                } else {
                    tags = false;
                    lx.i += 1;
                }
            }
            _ => lx.advance_char(),
        }
    }
    State::Normal
}

/// Where each run of backticks of a line starts, and how long the longest from it on is.
fn tick_runs(line: &[u8]) -> Vec<(usize, usize)> {
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for (i, _) in line.iter().enumerate().filter(|&(_, &b)| b == b'`') {
        match runs.last_mut() {
            Some((pos, n)) if *pos + *n == i => *n += 1,
            _ => runs.push((i, 1)),
        }
    }
    let mut longest = 0;
    for (_, n) in runs.iter_mut().rev() {
        longest = longest.max(*n);
        *n = longest;
    }
    runs
}

fn diff(lx: &mut Lexer, _state: State) -> State {
    let line = lx.line;
    let n = line.len();
    let kind = if line.starts_with("+++") || line.starts_with("---") {
        Kind::Type
    } else if line.starts_with("diff ")
        || line.starts_with("index ")
        || line.starts_with("new file")
        || line.starts_with("deleted file")
        || line.starts_with("similarity ")
        || line.starts_with("rename ")
    {
        Kind::Comment
    } else if let Some(rest) = line.strip_prefix("@@") {
        // The hunk's range in a keyword, the function it is in plain.
        let end = rest.find("@@").map_or(n, |p| p + 4);
        lx.push(0, end, Kind::Keyword);
        lx.push(end, n, Kind::Function);
        return State::Normal;
    } else if line.starts_with('+') {
        Kind::Added
    } else if line.starts_with('-') {
        Kind::Removed
    } else {
        Kind::Plain
    };
    lx.push(0, n, kind);
    State::Normal
}

// ---- Keeping a block of code coloured while it grows ----

/// One finished line: its tokens and the state it left.
#[derive(Clone, Debug)]
struct Line {
    tokens: Vec<Token>,
    end: State,
    /// Bytes, without the newline.
    len: u32,
}

/// The colours of a block of code, kept between updates. A line ending in a newline is
/// tokenised once and kept; the line being typed, which has no newline yet, is tokenised again
/// each time the text changes. `lines_highlighted` counts every line tokenised.
#[derive(Debug)]
pub struct Highlighter {
    lang: Lang,
    /// The text of the finished lines, with their newlines.
    done: String,
    lines: Vec<Line>,
    /// Lines tokenised since this was made, finished or not.
    pub lines_highlighted: u64,
}

/// A coloured run: some text, and its kind, across lines.
pub type Run = (Kind, Range<usize>);

impl Highlighter {
    /// Creates a new incremental highlighter for `lang`.
    pub fn new(lang: Lang) -> Highlighter {
        Highlighter {
            lang,
            done: String::new(),
            lines: Vec::new(),
            lines_highlighted: 0,
        }
    }

    /// Language this highlighter tokenises.
    pub fn lang(&self) -> Lang {
        self.lang
    }

    /// Colours `text`, reusing what is kept for the finished lines it still begins with, and
    /// returns the runs that are not plain, as byte ranges of `text`. Gaps between them are plain.
    pub fn update(&mut self, text: &str) -> Vec<Run> {
        // How much of the kept text `text` still begins with, back to a line's end.
        let same = self
            .done
            .bytes()
            .zip(text.bytes())
            .take_while(|(a, b)| a == b)
            .count();
        let keep_to = self.done.as_bytes()[..same]
            .iter()
            .rposition(|&b| b == b'\n')
            .map_or(0, |p| p + 1);
        if keep_to < self.done.len() {
            self.done.truncate(keep_to);
            let kept = self.done.bytes().filter(|&b| b == b'\n').count();
            self.lines.truncate(kept);
        }
        let mut at = self.done.len();
        let mut state = self.lines.last().map_or(State::Normal, |l| l.end);
        // The lines the kept text does not have, finished ones first.
        while let Some(nl) = text[at..].find('\n') {
            let line = &text[at..at + nl];
            let (tokens, end) = tokenize(self.lang, line, state);
            self.lines_highlighted += 1;
            self.lines.push(Line {
                tokens,
                end,
                len: nl as u32,
            });
            state = end;
            at += nl + 1;
        }
        self.done.push_str(&text[self.done.len()..at]);
        let mut runs = Vec::new();
        let mut base = 0;
        for l in &self.lines {
            runs.extend(
                l.tokens
                    .iter()
                    .map(|t| (t.kind, base + t.range().start..base + t.range().end)),
            );
            base += l.len as usize + 1;
        }
        if at < text.len() {
            let (tokens, _) = tokenize(self.lang, &text[at..], state);
            self.lines_highlighted += 1;
            runs.extend(
                tokens
                    .iter()
                    .map(|t| (t.kind, at + t.range().start..at + t.range().end)),
            );
        }
        runs
    }
}

/// The runs of `text` in `lang`, with no state kept.
pub fn highlight(lang: Lang, text: &str) -> Vec<Run> {
    Highlighter::new(lang).update(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(lang: Lang, text: &str) -> Vec<(Kind, &str)> {
        highlight(lang, text)
            .into_iter()
            .map(|(k, r)| (k, &text[r]))
            .collect()
    }

    #[test]
    fn markdown_marks_that_a_line_does_not_close_are_looked_for_once() {
        // Were the rest of the line gone through for each, these would take hours.
        let n = 4_000_000;
        for mark in ["[", "<a", "[a](b "] {
            assert!(
                highlight(Lang::Markdown, &mark.repeat(n)).is_empty(),
                "{mark}"
            );
        }
        // After a word, as three at the start of a line open a fence.
        let ticks: String = (1..3_000).rev().map(|n| "`".repeat(n) + " ").collect();
        assert_eq!(
            highlight(Lang::Markdown, &format!("a {ticks}")).len(),
            2_999
        );
        assert_eq!(
            kinds(Lang::Markdown, "``a `b` [c](d) <i>"),
            [
                (Kind::String, "``"),
                (Kind::String, "`b`"),
                (Kind::Function, "[c]"),
                (Kind::Comment, "(d)"),
                (Kind::Type, "<i>"),
            ]
        );
    }

    #[test]
    fn rust_has_keywords_strings_numbers_and_comments() {
        let k = kinds(Lang::Rust, "fn main() { let x = 1; // hi\n}\n");
        assert!(k.contains(&(Kind::Keyword, "fn")));
        assert!(k.contains(&(Kind::Function, "main")));
        assert!(k.contains(&(Kind::Keyword, "let")));
        assert!(k.contains(&(Kind::Number, "1")));
        assert!(k.contains(&(Kind::Comment, "// hi")));
    }

    #[test]
    fn a_block_comment_and_a_string_go_over_lines() {
        let k = kinds(Lang::Rust, "/* a\n b */ x\nlet s = \"a\nb\";\n");
        assert!(k.contains(&(Kind::Comment, "/* a")));
        assert!(k.contains(&(Kind::Comment, " b */")));
        assert!(k.contains(&(Kind::String, "\"a")));
        assert!(k.contains(&(Kind::String, "b\"")));
    }

    #[test]
    fn a_lifetime_is_not_a_character() {
        let k = kinds(Lang::Rust, "fn f<'a>(x: &'a str) -> char { 'z' }");
        assert!(k.contains(&(Kind::Type, "'a")));
        assert!(k.contains(&(Kind::String, "'z'")));
    }

    #[test]
    fn json_keys_differ_from_values() {
        let k = kinds(Lang::Json, "{\"a\": \"b\", \"n\": -1.5e3, \"t\": true}");
        assert!(k.contains(&(Kind::Type, "\"a\"")));
        assert!(k.contains(&(Kind::String, "\"b\"")));
        assert!(k.contains(&(Kind::Number, "-1.5e3")));
        assert!(k.contains(&(Kind::Keyword, "true")));
    }

    #[test]
    fn python_triple_quotes_go_over_lines() {
        let k = kinds(Lang::Python, "x = \"\"\"a\nb\"\"\"\ny = 1\n");
        assert!(k.contains(&(Kind::String, "\"\"\"a")));
        assert!(k.contains(&(Kind::String, "b\"\"\"")));
        assert!(k.contains(&(Kind::Number, "1")));
    }

    #[test]
    fn diff_lines_are_added_or_removed() {
        let k = kinds(Lang::Diff, "--- a\n+++ b\n@@ -1 +1 @@\n-old\n+new\n same\n");
        assert!(k.contains(&(Kind::Removed, "-old")));
        assert!(k.contains(&(Kind::Added, "+new")));
    }

    #[test]
    fn names_of_languages_have_aliases() {
        assert_eq!(Lang::from_name("RS"), Some(Lang::Rust));
        assert_eq!(Lang::from_name("c++"), Some(Lang::Cpp));
        assert_eq!(Lang::from_name("klingon"), None);
        assert_eq!(Lang::from_name(""), None);
        for &l in Lang::ALL {
            let _ = tokenize(l, "", State::Normal);
        }
    }

    #[test]
    fn a_new_line_is_the_only_one_tokenised() {
        let mut h = Highlighter::new(Lang::Rust);
        h.update("let a = 1;\nlet b = 2;\n");
        assert_eq!(h.lines_highlighted, 2);
        h.update("let a = 1;\nlet b = 2;\nlet c");
        assert_eq!(h.lines_highlighted, 3);
        h.update("let a = 1;\nlet b = 2;\nlet c = 3;");
        assert_eq!(
            h.lines_highlighted, 4,
            "the line being typed again, nothing before"
        );
        let runs = h.update("let a = 1;\nlet b = 2;\nlet c = 3;\n");
        assert_eq!(h.lines_highlighted, 5);
        assert_eq!(runs.iter().filter(|r| r.0 == Kind::Number).count(), 3);
    }

    #[test]
    fn a_changed_early_line_is_tokenised_again_from_there() {
        let mut h = Highlighter::new(Lang::Rust);
        h.update("/* a\nb\nc */\nd\n");
        assert_eq!(h.lines_highlighted, 4);
        let before = h.update("/* a\nb\nc */\nd\n");
        assert_eq!(before.iter().filter(|r| r.0 == Kind::Comment).count(), 3);
        let runs = h.update("// a\nb\nc */\nd\n");
        assert_eq!(h.lines_highlighted, 8, "the same text again kept its lines");
        assert_eq!(runs.iter().filter(|r| r.0 == Kind::Comment).count(), 1);
    }

    fn assert_valid_tokens(lang: Lang, state: State, line: &str, tokens: &[Token]) {
        let mut prev_end = 0;
        for t in tokens {
            let r = t.range();
            assert!(
                r.start <= r.end && r.end <= line.len(),
                "{lang:?} {state:?}: out-of-bounds token {r:?} for {line:?} (len {})",
                line.len()
            );
            assert!(
                r.start >= prev_end,
                "{lang:?} {state:?}: overlapping token {r:?} after {prev_end} for {line:?}"
            );
            assert!(
                line.is_char_boundary(r.start) && line.is_char_boundary(r.end),
                "{lang:?} {state:?}: mid-UTF-8 token {r:?} for {line:?}"
            );
            let _ = &line[r.clone()];
            prev_end = r.end;
        }
    }

    #[test]
    fn rust_raw_string_255_and_256_hashes_do_not_overflow_or_hang() {
        let h255 = "#".repeat(255);
        let valid = format!("r{h255}\"ok\"{h255}");
        let (toks, end) = tokenize(Lang::Rust, &valid, State::Normal);
        assert_valid_tokens(Lang::Rust, State::Normal, &valid, &toks);
        assert_eq!(end, State::Normal);
        assert_eq!(toks.len(), 1);
        assert_eq!(toks[0].kind, Kind::String);
        assert_eq!(&valid[toks[0].range()], valid);

        for prefix in ["r", "br", "rb"] {
            for count in [256usize, 260, 512] {
                let hashes = "#".repeat(count);
                for suffix in ["\"", "\"x\"", ""] {
                    let line = format!("{prefix}{hashes}{suffix}");
                    let (toks, _) = tokenize(Lang::Rust, &line, State::Normal);
                    assert_valid_tokens(Lang::Rust, State::Normal, &line, &toks);
                }
            }
        }
    }

    #[test]
    fn makefile_dollar_and_latex_backslash_respect_utf8_boundaries() {
        let mk = kinds(Lang::Makefile, "all: $é $🦀 $@ $\n\techo $é");
        assert!(mk.contains(&(Kind::Type, "$é")));
        assert!(mk.contains(&(Kind::Type, "$🦀")));
        assert!(mk.contains(&(Kind::Type, "$@")));
        assert!(mk.contains(&(Kind::Type, "$")));

        let tex = kinds(Lang::Latex, "\\é \\🦀 \\\\ \\begin{é} \\");
        assert!(tex.contains(&(Kind::Punct, "\\é")));
        assert!(tex.contains(&(Kind::Punct, "\\🦀")));
        assert!(tex.contains(&(Kind::Punct, "\\\\")));
        assert!(tex.contains(&(Kind::Keyword, "\\begin")));
        assert!(tex.contains(&(Kind::Type, "é")));
        assert!(tex.contains(&(Kind::Punct, "\\")));
    }

    #[test]
    fn block_comment_depth_zero_does_not_underflow() {
        let (toks, end) = tokenize(Lang::Rust, "*/", State::Block(0));
        assert_valid_tokens(Lang::Rust, State::Block(0), "*/", &toks);
        assert_eq!(end, State::Normal);
        assert_eq!(toks.len(), 1);
        assert_eq!(toks[0].kind, Kind::Comment);
        assert_eq!(&"*/"[toks[0].range()], "*/");

        let (toks, end) = tokenize(Lang::Rust, "/* a */ */", State::Block(0));
        assert_valid_tokens(Lang::Rust, State::Block(0), "/* a */ */", &toks);
        assert_eq!(end, State::Normal);

        let (toks, end) = tokenize(Lang::Html, "*/", State::Embed(2, 0));
        assert_valid_tokens(Lang::Html, State::Embed(2, 0), "*/", &toks);
        assert_eq!(end, State::Embed(0, 0));
    }

    #[test]
    fn string_body_escape_and_non_ascii_quote_state_respect_utf8_boundaries() {
        let s = "\"\\é\" \"\\🦀\"";
        let k = kinds(Lang::Rust, s);
        assert!(k.contains(&(Kind::String, "\"\\é\"")));
        assert!(k.contains(&(Kind::String, "\"\\🦀\"")));

        for state in [State::Str(0xC3, Close::Quote), State::Tag(0xC3)] {
            for &lang in &[Lang::Rust, Lang::Html, Lang::Json, Lang::Toml] {
                let line = "é🦀";
                let (toks, _) = tokenize(lang, line, state);
                assert_valid_tokens(lang, state, line, &toks);
            }
        }
    }

    #[test]
    fn all_languages_utf8_char_boundary_and_state_sweep() {
        let raw_260 = format!("r{}\"x\"", "#".repeat(260));
        let br_260 = format!("br{}\"x\"", "#".repeat(260));
        let raw_255 = format!("r{}\"é\"{}", "#".repeat(255), "#".repeat(255));
        let cases: Vec<&str> = vec![
            "",
            "é",
            "🦀",
            "$é",
            "$🦀",
            "$",
            "$(é)",
            "${é}",
            "$aé",
            "\\é",
            "\\🦀",
            "\\\\",
            "\\",
            "\\begin{é}",
            "\\end{é}",
            "'é'",
            "'é",
            "'\\é'",
            "\"é\"",
            "\"\\é\"",
            "\"\\🦀\"",
            "`é`",
            "`\\é`",
            "\"\"\"é\"\"\"",
            "'''é'''",
            "\"\"\"\\é\"\"\"",
            &raw_260,
            &br_260,
            &raw_255,
            "#é",
            "%é",
            "@é",
            ":é",
            "!é",
            "?é",
            "&é",
            "*é",
            "-é",
            "+é",
            ".é",
            "~é",
            "=é",
            "//é",
            "/*é*/",
            "*/",
            "<!--é-->",
            "--é",
            ";é",
            "#[é]",
            "#![é]",
            "[é]",
            "[[é]]",
            "é: val",
            "é = val",
            "\"é\": \"é\"",
            "'é': 'é'",
            "GET /é HTTP/1.1",
            "HTTP/1.1 200 é",
            "X-é: \"é\" 123",
            "**é**",
            "__é__",
            "[é](é)",
            "<é>",
            "</é>",
            "<script>é</script>",
            "<style>é</style>",
            "\u{00a0}é",
            "\u{3000}---",
            "\t$é",
            " $é",
            "é\\",
            "a\u{00a0}: é",
            "@@ -1 +1 @@ é",
        ];
        let states = [
            State::Normal,
            State::Block(0),
            State::Block(1),
            State::Block(u8::MAX),
            State::Str(b'"', Close::Quote),
            State::Str(b'\'', Close::Triple),
            State::Str(b'"', Close::Raw(0)),
            State::Str(b'"', Close::Raw(u8::MAX)),
            State::Str(0xC3, Close::Quote),
            State::Tag(0),
            State::Tag(b'"'),
            State::Tag(0xC3),
            State::Rule(0),
            State::Rule(1),
            State::Rule(u8::MAX),
            State::Fence,
            State::Long(0),
            State::Long(u8::MAX),
            State::Cont,
            State::Embed(0, 0),
            State::Embed(1, 0),
            State::Embed(2, 0),
            State::Embed(3, 0),
        ];

        for &lang in Lang::ALL {
            for &line in &cases {
                for &state in &states {
                    let (toks, _) = tokenize(lang, line, state);
                    assert_valid_tokens(lang, state, line, &toks);
                }
            }
        }

        // Deterministic pseudo-random UTF-8 soup across every language.
        let frags = [
            "é", "🦀", "日本", "\u{00a0}", "$", "\\", "\"", "'", "`", "#", "%", "@", ":", "!", "?",
            "/", "*", "<", ">", "{", "}", "(", ")", "[", "]", "-", "=", "r", "br", "&", ";", "~",
            "_", "\t", " ",
        ];
        let mut seed = 0x517C_C1B7_2722_0A95u64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let mut soup = Vec::with_capacity(64);
        for _ in 0..64 {
            let len = 1 + (next() as usize % 18);
            let mut s = String::new();
            for _ in 0..len {
                s.push_str(frags[next() as usize % frags.len()]);
            }
            soup.push(s);
        }
        for &lang in Lang::ALL {
            for line in &soup {
                let (toks, _) = tokenize(lang, line, State::Normal);
                assert_valid_tokens(lang, State::Normal, line, &toks);
            }
        }
    }
}
