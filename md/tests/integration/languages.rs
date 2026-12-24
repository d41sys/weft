//! The table of languages: every language has a name a fence can call it by and colours the
//! pieces a reader looks for, in a sample written for it; and what goes over lines (a comment,
//! a long string, a script in a page, an instruction that continues) keeps its colour.

use std::collections::HashSet;

use std::string::String as Text;
use weft_md::highlight::Kind::{self, *};
use weft_md::highlight::{Lang, highlight};

/// Each language, the name a fence gives it, a sample, and the pieces that must be coloured
/// as said.
#[allow(clippy::type_complexity)]
fn samples() -> Vec<(Lang, &'static str, &'static str, Vec<(Kind, &'static str)>)> {
    vec![
        (
            Lang::Rust,
            "rust",
            "fn main() { let x = 1; // hi\n}",
            vec![
                (Keyword, "fn"),
                (Function, "main"),
                (Keyword, "let"),
                (Number, "1"),
                (Comment, "// hi"),
            ],
        ),
        (
            Lang::Python,
            "python",
            "def f(x):\n    return \"hi\" + str(42)  # note",
            vec![
                (Keyword, "def"),
                (Function, "f"),
                (String, "\"hi\""),
                (Number, "42"),
                (Comment, "# note"),
            ],
        ),
        (
            Lang::JavaScript,
            "javascript",
            "const s = \"hi\"; // note\nfunction f() { return 42; }",
            vec![
                (Keyword, "const"),
                (String, "\"hi\""),
                (Comment, "// note"),
                (Function, "f"),
                (Number, "42"),
            ],
        ),
        (
            Lang::TypeScript,
            "typescript",
            "interface User { name: string }\nlet n: number = 42; // c",
            vec![
                (Keyword, "interface"),
                (Type, "User"),
                (Type, "string"),
                (Number, "42"),
                (Comment, "// c"),
            ],
        ),
        (
            Lang::Json,
            "json",
            "{\"a\": \"b\", \"n\": 1, \"t\": true}",
            vec![
                (Type, "\"a\""),
                (String, "\"b\""),
                (Number, "1"),
                (Keyword, "true"),
            ],
        ),
        (
            Lang::Bash,
            "bash",
            "# note\nif [ -f x ]; then echo \"hi\"; fi",
            vec![
                (Comment, "# note"),
                (Keyword, "if"),
                (Keyword, "then"),
                (Function, "echo"),
                (String, "\"hi\""),
            ],
        ),
        (
            Lang::Toml,
            "toml",
            "[package]\nname = \"weft\" # c\nn = 3",
            vec![
                (Type, "[package]"),
                (Type, "name"),
                (String, "\"weft\""),
                (Comment, "# c"),
                (Number, "3"),
            ],
        ),
        (
            Lang::Yaml,
            "yaml",
            "name: weft # c\nitems:\n  - true",
            vec![(Type, "name"), (Comment, "# c"), (Keyword, "true")],
        ),
        (
            Lang::Html,
            "html",
            "<div class=\"a\">&amp;</div>",
            vec![
                (Keyword, "div"),
                (Type, "class"),
                (String, "\"a\""),
                (Number, "&amp;"),
            ],
        ),
        (
            Lang::Css,
            "css",
            "a { color: #fff; } /* c */",
            vec![(Type, "color"), (Number, "#fff"), (Comment, "/* c */")],
        ),
        (
            Lang::Sql,
            "sql",
            "-- c\nSELECT name FROM t WHERE id = 42 AND x = 'hi';",
            vec![
                (Comment, "-- c"),
                (Keyword, "SELECT"),
                (Keyword, "WHERE"),
                (Number, "42"),
                (String, "'hi'"),
            ],
        ),
        (
            Lang::Go,
            "go",
            "package main\nfunc main() { x := 1 // c\n}",
            vec![
                (Keyword, "package"),
                (Keyword, "func"),
                (Function, "main"),
                (Number, "1"),
                (Comment, "// c"),
            ],
        ),
        (
            Lang::C,
            "c",
            "int main(void) { return 0; } // c",
            vec![
                (Function, "main"),
                (Keyword, "return"),
                (Number, "0"),
                (Comment, "// c"),
            ],
        ),
        (
            Lang::Cpp,
            "cpp",
            "std::string s = \"x\"; // c\nclass Foo {};",
            vec![
                (String, "\"x\""),
                (Comment, "// c"),
                (Keyword, "class"),
                (Type, "Foo"),
            ],
        ),
        (
            Lang::Java,
            "java",
            "public class Main { int n = 1; }",
            vec![
                (Keyword, "public"),
                (Keyword, "class"),
                (Type, "Main"),
                (Number, "1"),
            ],
        ),
        (
            Lang::Swift,
            "swift",
            "func f() -> Int { return 1 } // c",
            vec![
                (Keyword, "func"),
                (Function, "f"),
                (Number, "1"),
                (Comment, "// c"),
            ],
        ),
        (
            Lang::Markdown,
            "markdown",
            "# Title\n- item `code`\n**b**",
            vec![
                (Keyword, "# Title"),
                (Punct, "-"),
                (String, "`code`"),
                (Keyword, "**b**"),
            ],
        ),
        (
            Lang::Diff,
            "diff",
            "@@ -1 +1 @@\n-old\n+new",
            vec![(Removed, "-old"), (Added, "+new")],
        ),
        (
            Lang::Kotlin,
            "kotlin",
            "// c\nfun greet(name: String): Int { val n = 1; return n }",
            vec![
                (Comment, "// c"),
                (Keyword, "fun"),
                (Function, "greet"),
                (Keyword, "val"),
                (Number, "1"),
                (Type, "String"),
            ],
        ),
        (
            Lang::CSharp,
            "csharp",
            "using System;\nnamespace App { public class Foo { int n = 1; string s = \"x\"; } } // c",
            vec![
                (Keyword, "using"),
                (Keyword, "namespace"),
                (Keyword, "class"),
                (Type, "Foo"),
                (Number, "1"),
                (String, "\"x\""),
                (Comment, "// c"),
            ],
        ),
        (
            Lang::Php,
            "php",
            "<?php\n// c\nfunction hi($name) { echo \"x\" . $name; }",
            vec![
                (Comment, "// c"),
                (Keyword, "function"),
                (Function, "hi"),
                (Type, "$name"),
                (Keyword, "echo"),
                (String, "\"x\""),
            ],
        ),
        (
            Lang::Ruby,
            "ruby",
            "# c\ndef greet(name)\n  puts :ok if name.empty?\nend\nclass Foo; end\nn = 42",
            vec![
                (Comment, "# c"),
                (Keyword, "def"),
                (Function, "greet"),
                (Type, ":ok"),
                (Keyword, "if"),
                (Keyword, "end"),
                (Type, "Foo"),
                (Number, "42"),
            ],
        ),
        (
            Lang::Lua,
            "lua",
            "-- c\nlocal function f(x) return \"a\" .. 1 end",
            vec![
                (Comment, "-- c"),
                (Keyword, "local"),
                (Keyword, "function"),
                (Function, "f"),
                (String, "\"a\""),
                (Number, "1"),
            ],
        ),
        (
            Lang::Dart,
            "dart",
            "// c\nclass Foo extends Bar { final int n = 1; String s = 'x'; }",
            vec![
                (Comment, "// c"),
                (Keyword, "class"),
                (Type, "Foo"),
                (Keyword, "extends"),
                (Type, "Bar"),
                (Keyword, "final"),
                (Number, "1"),
                (String, "'x'"),
            ],
        ),
        (
            Lang::Scala,
            "scala",
            "// c\nobject Main { def run(n: Int): Unit = println(\"x\") }",
            vec![
                (Keyword, "object"),
                (Type, "Main"),
                (Keyword, "def"),
                (Function, "run"),
                (Type, "Int"),
                (String, "\"x\""),
            ],
        ),
        (
            Lang::Elixir,
            "elixir",
            "# c\ndefmodule Foo do\n  def bar(x), do: {:ok, x}\nend",
            vec![
                (Comment, "# c"),
                (Keyword, "defmodule"),
                (Type, "Foo"),
                (Keyword, "def"),
                (Function, "bar"),
                (Type, ":ok"),
            ],
        ),
        (
            Lang::Haskell,
            "haskell",
            "-- c\nmodule Main where\nmain :: IO ()\nmain = putStrLn \"hi\"",
            vec![
                (Comment, "-- c"),
                (Keyword, "module"),
                (Keyword, "where"),
                (Function, "main"),
                (Type, "IO"),
                (String, "\"hi\""),
            ],
        ),
        (
            Lang::Zig,
            "zig",
            "const std = @import(\"std\");\npub fn main() void { var x: u8 = 1; } // c",
            vec![
                (Keyword, "const"),
                (Type, "@import"),
                (String, "\"std\""),
                (Keyword, "pub"),
                (Keyword, "fn"),
                (Function, "main"),
                (Type, "u8"),
                (Number, "1"),
                (Comment, "// c"),
            ],
        ),
        (
            Lang::Dockerfile,
            "dockerfile",
            "# c\nFROM node:20 AS build\nRUN echo \"hi\" $HOME",
            vec![
                (Comment, "# c"),
                (Keyword, "FROM"),
                (Keyword, "AS"),
                (Keyword, "RUN"),
                (String, "\"hi\""),
                (Type, "$HOME"),
            ],
        ),
        (
            Lang::Makefile,
            "makefile",
            "# c\nCC := gcc\n.PHONY: all\nall: main.o\n\t$(CC) -o app main.o\nifeq ($(OS),Linux)\nendif",
            vec![
                (Comment, "# c"),
                (Type, "CC"),
                (Function, ".PHONY"),
                (Function, "all"),
                (Keyword, "ifeq"),
                (Type, "$(OS)"),
                (Keyword, "endif"),
            ],
        ),
        (
            Lang::Ini,
            "ini",
            "; c\n[server]\nport = 8080\nname = \"x\"\nenabled = true",
            vec![
                (Comment, "; c"),
                (Type, "[server]"),
                (Function, "port"),
                (Number, "8080"),
                (String, "\"x\""),
                (Keyword, "true"),
            ],
        ),
        (
            Lang::PowerShell,
            "powershell",
            "# c\nfunction Get-Thing { param($Name) Get-ChildItem -Path $Name | Where-Object { $_ -eq 1 } }\n<# block #>\n$s = \"x\"",
            vec![
                (Comment, "# c"),
                (Keyword, "function"),
                (Function, "Get-Thing"),
                (Function, "Get-ChildItem"),
                (Type, "$Name"),
                (Keyword, "eq"),
                (Number, "1"),
                (Comment, "<# block #>"),
                (String, "\"x\""),
            ],
        ),
        (
            Lang::GraphQl,
            "graphql",
            "# c\nquery Q($id: ID!) { user(id: $id) @include(if: true) { name } }\ntype User { id: ID! }",
            vec![
                (Comment, "# c"),
                (Keyword, "query"),
                (Function, "Q"),
                (Type, "$id"),
                (Type, "ID"),
                (Type, "@include"),
                (Keyword, "type"),
                (Type, "User"),
            ],
        ),
        (
            Lang::Protobuf,
            "protobuf",
            "syntax = \"proto3\";\nmessage Foo { string name = 1; repeated int32 ids = 2; } // c\nservice S { rpc Get(Foo) returns (Foo); }",
            vec![
                (Keyword, "syntax"),
                (String, "\"proto3\""),
                (Keyword, "message"),
                (Type, "Foo"),
                (Type, "string"),
                (Number, "1"),
                (Keyword, "repeated"),
                (Type, "int32"),
                (Comment, "// c"),
                (Keyword, "rpc"),
                (Function, "Get"),
            ],
        ),
        (
            Lang::Nix,
            "nix",
            "# c\n{ pkgs ? import <nixpkgs> {} }:\nlet x = \"a\"; in x",
            vec![
                (Comment, "# c"),
                (Keyword, "import"),
                (Keyword, "let"),
                (String, "\"a\""),
                (Keyword, "in"),
            ],
        ),
        (
            Lang::R,
            "r",
            "# c\nsquare <- function(x) { if (x > 1) TRUE else NULL }\nread.csv(\"a.csv\", header = TRUE)",
            vec![
                (Comment, "# c"),
                (Keyword, "function"),
                (Keyword, "if"),
                (Keyword, "TRUE"),
                (Keyword, "NULL"),
                (Function, "read.csv"),
                (String, "\"a.csv\""),
            ],
        ),
        (
            Lang::Julia,
            "julia",
            "# c\nfunction f(x::Int)\n  push!(xs, 1)\nend\nstruct P end",
            vec![
                (Comment, "# c"),
                (Keyword, "function"),
                (Function, "f"),
                (Type, "Int"),
                (Function, "push!"),
                (Number, "1"),
                (Keyword, "struct"),
                (Type, "P"),
            ],
        ),
        (
            Lang::Perl,
            "perl",
            "# c\nmy $x = 1;\nsub greet { print \"hi\"; }\npackage Foo;",
            vec![
                (Comment, "# c"),
                (Keyword, "my"),
                (Type, "$x"),
                (Number, "1"),
                (Keyword, "sub"),
                (Function, "greet"),
                (Keyword, "print"),
                (String, "\"hi\""),
                (Keyword, "package"),
                (Type, "Foo"),
            ],
        ),
        (
            Lang::Clojure,
            "clojure",
            "; c\n(defn greet [name] (str \"hi \" name :kw 1))\n(if true nil)",
            vec![
                (Comment, "; c"),
                (Keyword, "defn"),
                (Function, "greet"),
                (Function, "str"),
                (String, "\"hi \""),
                (Type, ":kw"),
                (Number, "1"),
                (Keyword, "if"),
                (Keyword, "nil"),
            ],
        ),
        (
            Lang::OCaml,
            "ocaml",
            "(* c *)\nlet rec f x = if x > 1 then \"a\" else \"b\"\ntype t = Foo of int",
            vec![
                (Comment, "(* c *)"),
                (Keyword, "let"),
                (Keyword, "rec"),
                (Keyword, "if"),
                (Number, "1"),
                (String, "\"a\""),
                (Keyword, "type"),
                (Type, "Foo"),
                (Keyword, "of"),
                (Type, "int"),
            ],
        ),
        (
            Lang::FSharp,
            "fsharp",
            "// c\nlet f x = x + 1\nlet s = \"hi\"\ntype T = { A: int }",
            vec![
                (Comment, "// c"),
                (Keyword, "let"),
                (Number, "1"),
                (String, "\"hi\""),
                (Keyword, "type"),
                (Type, "T"),
            ],
        ),
        (
            Lang::ObjC,
            "objc",
            "@interface Foo : NSObject\n@property NSString *name; // c\n- (void)run;\n@end",
            vec![
                (Type, "@interface"),
                (Type, "Foo"),
                (Type, "@property"),
                (Type, "NSString"),
                (Comment, "// c"),
                (Type, "void"),
            ],
        ),
        (
            Lang::Hcl,
            "terraform",
            "# c\nresource \"aws_s3_bucket\" \"b\" {\n  count = 1\n}",
            vec![
                (Comment, "# c"),
                (Keyword, "resource"),
                (String, "\"aws_s3_bucket\""),
                (Number, "1"),
            ],
        ),
        (
            Lang::Vue,
            "vue",
            "<template><div class=\"a\">{{ x }}</div></template>\n<script>\nconst x = 1; // c\n</script>\n<style>\n.a { color: red; }\n</style>",
            vec![
                (Keyword, "template"),
                (Keyword, "const"),
                (Number, "1"),
                (Comment, "// c"),
                (Type, ".a"),
                (Type, "color"),
            ],
        ),
        (
            Lang::Svelte,
            "svelte",
            "<script>\n  let count = 0;\n</script>\n<button on:click={() => count++}>{count}</button>",
            vec![
                (Keyword, "let"),
                (Number, "0"),
                (Keyword, "button"),
                (Type, "on:click"),
            ],
        ),
        (
            Lang::Postgres,
            "postgresql",
            "-- c\nCREATE FUNCTION f() RETURNS int LANGUAGE plpgsql AS $$ BEGIN RETURN 1; END $$;",
            vec![
                (Comment, "-- c"),
                (Keyword, "CREATE"),
                (Keyword, "FUNCTION"),
                (Keyword, "RETURNS"),
                (Keyword, "LANGUAGE"),
                (Number, "1"),
            ],
        ),
        (
            Lang::MySql,
            "mysql",
            "CREATE TABLE t (id INT AUTO_INCREMENT) ENGINE = InnoDB; # c",
            vec![
                (Keyword, "CREATE"),
                (Keyword, "AUTO_INCREMENT"),
                (Keyword, "ENGINE"),
                (Comment, "# c"),
            ],
        ),
        (
            Lang::TSql,
            "tsql",
            "SELECT TOP 10 @id FROM t WITH (NOLOCK) -- c",
            vec![
                (Keyword, "TOP"),
                (Number, "10"),
                (Type, "@id"),
                (Keyword, "NOLOCK"),
                (Comment, "-- c"),
            ],
        ),
        (
            Lang::PlSql,
            "plsql",
            "DECLARE n NUMBER := 1; BEGIN NULL; END; -- c",
            vec![
                (Keyword, "DECLARE"),
                (Keyword, "BEGIN"),
                (Number, "1"),
                (Comment, "-- c"),
            ],
        ),
        (
            Lang::Assembly,
            "asm",
            "; c\nmov rax, 1\nsyscall",
            vec![
                (Comment, "; c"),
                (Keyword, "mov"),
                (Type, "rax"),
                (Number, "1"),
                (Keyword, "syscall"),
            ],
        ),
        (
            Lang::Groovy,
            "groovy",
            "// c\nclass A { def x = 'hi' }\nimplementation 'a:b'",
            vec![
                (Comment, "// c"),
                (Keyword, "class"),
                (Type, "A"),
                (Keyword, "def"),
                (String, "'hi'"),
                (Keyword, "implementation"),
            ],
        ),
        (
            Lang::Lisp,
            "lisp",
            "; c\n(defun add (a b) (+ a 1))\n(setq s \"hi\")",
            vec![
                (Comment, "; c"),
                (Keyword, "defun"),
                (Function, "add"),
                (Number, "1"),
                (Keyword, "setq"),
                (String, "\"hi\""),
            ],
        ),
        (
            Lang::Scheme,
            "racket",
            "#lang racket\n; c\n(define (f x) (if (null? x) 0 1))",
            vec![
                (Comment, "; c"),
                (Keyword, "define"),
                (Function, "f"),
                (Keyword, "if"),
                (Function, "null?"),
                (Number, "0"),
            ],
        ),
        (
            Lang::Erlang,
            "erlang",
            "% c\nf(X) ->\n  case X of 1 -> ok end.",
            vec![
                (Comment, "% c"),
                (Function, "f"),
                (Keyword, "case"),
                (Keyword, "of"),
                (Number, "1"),
                (Keyword, "end"),
            ],
        ),
        (
            Lang::Elm,
            "elm",
            "-- c\ntype Msg = Inc | Dec\nview model = text \"hi\"",
            vec![
                (Comment, "-- c"),
                (Keyword, "type"),
                (Type, "Msg"),
                (String, "\"hi\""),
            ],
        ),
        (
            Lang::Fortran,
            "fortran",
            "! c\nprogram p\n  integer :: n = 1\nend program p",
            vec![
                (Comment, "! c"),
                (Keyword, "program"),
                (Type, "integer"),
                (Number, "1"),
                (Keyword, "end"),
            ],
        ),
        (
            Lang::Pascal,
            "pascal",
            "// c\nprogram P;\nvar n: Integer;\nbegin n := 1; { hi } end.",
            vec![
                (Comment, "// c"),
                (Keyword, "program"),
                (Keyword, "var"),
                (Type, "Integer"),
                (Keyword, "begin"),
                (Number, "1"),
                (Comment, "{ hi }"),
            ],
        ),
        (
            Lang::VisualBasic,
            "vb",
            "' c\nDim n As Integer = 1\nPublic Sub Run()\nEnd Sub",
            vec![
                (Comment, "' c"),
                (Keyword, "Dim"),
                (Type, "Integer"),
                (Number, "1"),
                (Keyword, "Sub"),
                (Function, "Run"),
            ],
        ),
        (
            Lang::Matlab,
            "matlab",
            "% c\nfunction y = f(x)\n  y = zeros(3);\nend",
            vec![
                (Comment, "% c"),
                (Keyword, "function"),
                (Function, "f"),
                (Function, "zeros"),
                (Number, "3"),
                (Keyword, "end"),
            ],
        ),
        (
            Lang::Verilog,
            "verilog",
            "// c\nmodule m(input clk);\n  always @(posedge clk) q <= 1;\nendmodule",
            vec![
                (Comment, "// c"),
                (Keyword, "module"),
                (Keyword, "input"),
                (Keyword, "always"),
                (Keyword, "posedge"),
                (Number, "1"),
                (Keyword, "endmodule"),
            ],
        ),
        (
            Lang::Vhdl,
            "vhdl",
            "-- c\nentity e is\n  port (clk : in std_logic);\nend e;",
            vec![
                (Comment, "-- c"),
                (Keyword, "entity"),
                (Keyword, "port"),
                (Keyword, "in"),
                (Type, "std_logic"),
                (Keyword, "end"),
            ],
        ),
        (
            Lang::CMake,
            "cmake",
            "# c\ncmake_minimum_required(VERSION 3.20)\nif(WIN32)\n  set(X ${Y})\nendif()",
            vec![
                (Comment, "# c"),
                (Function, "cmake_minimum_required"),
                (Number, "3.20"),
                (Keyword, "if"),
                (Type, "${Y}"),
                (Keyword, "endif"),
            ],
        ),
        (
            Lang::Nginx,
            "nginx",
            "# c\nserver {\n  listen 80;\n  server_name $host;\n  location / { return 200; }\n}",
            vec![
                (Comment, "# c"),
                (Keyword, "server"),
                (Keyword, "listen"),
                (Number, "80"),
                (Type, "$host"),
                (Keyword, "location"),
                (Keyword, "return"),
            ],
        ),
        (
            Lang::Batch,
            "bat",
            ":: c\n@echo off\nset X=1\nif exist a.txt goto :end",
            vec![
                (Comment, ":: c"),
                (Keyword, "echo"),
                (Keyword, "set"),
                (Number, "1"),
                (Keyword, "exist"),
                (Keyword, "goto"),
                (Type, ":end"),
            ],
        ),
        (
            Lang::Awk,
            "awk",
            "# c\nBEGIN { FS = \",\" }\n{ print $1, NR }",
            vec![
                (Comment, "# c"),
                (Keyword, "BEGIN"),
                (String, "\",\""),
                (Keyword, "print"),
                (Type, "$1"),
                (Keyword, "NR"),
            ],
        ),
        (
            Lang::Solidity,
            "solidity",
            "// c\ncontract C {\n  uint256 public n = 1;\n  function f() public view returns (uint256) {}\n}",
            vec![
                (Comment, "// c"),
                (Keyword, "contract"),
                (Type, "C"),
                (Type, "uint256"),
                (Keyword, "public"),
                (Number, "1"),
                (Keyword, "function"),
                (Function, "f"),
                (Keyword, "returns"),
            ],
        ),
        (
            Lang::Wat,
            "wat",
            ";; c\n(module\n  (func $add (param i32) (result i32)\n    local.get 0))",
            vec![
                (Comment, ";; c"),
                (Keyword, "module"),
                (Keyword, "func"),
                (Function, "$add"),
                (Type, "i32"),
                (Number, "0"),
            ],
        ),
        (
            Lang::Latex,
            "latex",
            "% c\n\\begin{document}\n\\section{Intro} $x_1$\n\\end{document}",
            vec![
                (Comment, "% c"),
                (Keyword, "\\begin"),
                (Type, "document"),
                (Keyword, "\\section"),
                (Keyword, "\\end"),
            ],
        ),
        (
            Lang::Crystal,
            "crystal",
            "# c\nclass Foo\n  def hi(x : Int32) : String\n    \"a\"\n  end\nend",
            vec![
                (Comment, "# c"),
                (Keyword, "class"),
                (Type, "Foo"),
                (Keyword, "def"),
                (Function, "hi"),
                (Type, "Int32"),
                (String, "\"a\""),
            ],
        ),
        (
            Lang::Nim,
            "nim",
            "# c\nproc add(a: int): int =\n  a + 1\ntype P = object",
            vec![
                (Comment, "# c"),
                (Keyword, "proc"),
                (Function, "add"),
                (Type, "int"),
                (Number, "1"),
                (Keyword, "type"),
                (Type, "P"),
                (Keyword, "object"),
            ],
        ),
        (
            Lang::DLang,
            "dlang",
            "// c\nimport std.stdio;\nvoid main() {\n  writeln(\"hi\");\n  int x = 1;\n}",
            vec![
                (Comment, "// c"),
                (Keyword, "import"),
                (Type, "void"),
                (Function, "main"),
                (String, "\"hi\""),
                (Type, "int"),
                (Number, "1"),
            ],
        ),
        (
            Lang::CoffeeScript,
            "coffeescript",
            "# c\nclass A extends B\n  f: (x) -> x + 1",
            vec![
                (Comment, "# c"),
                (Keyword, "class"),
                (Type, "A"),
                (Keyword, "extends"),
                (Type, "B"),
                (Number, "1"),
            ],
        ),
        (
            Lang::Glsl,
            "glsl",
            "#version 450\n// c\nuniform vec4 color;\nvoid main() { gl_FragColor = color * 0.5; }",
            vec![
                (Keyword, "version"),
                (Comment, "// c"),
                (Keyword, "uniform"),
                (Type, "vec4"),
                (Type, "void"),
                (Number, "0.5"),
            ],
        ),
        (
            Lang::Hlsl,
            "hlsl",
            "// c\ncbuffer C : register(b0) { float4x4 mvp; };\nfloat4 main() : SV_Target { return 1.0; }",
            vec![
                (Comment, "// c"),
                (Keyword, "cbuffer"),
                (Keyword, "register"),
                (Type, "float4x4"),
                (Type, "float4"),
                (Keyword, "return"),
                (Number, "1.0"),
            ],
        ),
        (
            Lang::Wgsl,
            "wgsl",
            "// c\n@vertex\nfn main(@location(0) p: vec3<f32>) -> @builtin(position) vec4<f32> {\n  return vec4<f32>(p, 1.0);\n}",
            vec![
                (Comment, "// c"),
                (Type, "@vertex"),
                (Keyword, "fn"),
                (Function, "main"),
                (Type, "vec3"),
                (Type, "f32"),
                (Number, "1.0"),
            ],
        ),
        (
            Lang::Cuda,
            "cuda",
            "// c\n__global__ void k(float *a) { int i = threadIdx.x; a[i] = 1; }",
            vec![
                (Comment, "// c"),
                (Keyword, "__global__"),
                (Keyword, "threadIdx"),
                (Number, "1"),
            ],
        ),
        (
            Lang::Cypher,
            "cypher",
            "// c\nMATCH (n:Person) WHERE n.age > 21 RETURN count(n)",
            vec![
                (Comment, "// c"),
                (Keyword, "MATCH"),
                (Type, "Person"),
                (Keyword, "WHERE"),
                (Number, "21"),
                (Keyword, "RETURN"),
                (Function, "count"),
            ],
        ),
        (
            Lang::Http,
            "http",
            "POST /api/items HTTP/1.1\nContent-Type: application/json\nContent-Length: 12\n\n{\"a\": 1, \"ok\": true}",
            vec![
                (Keyword, "POST"),
                (String, "/api/items"),
                (Type, "HTTP/1.1"),
                (Function, "Content-Type"),
                (Number, "12"),
                (Type, "\"a\""),
                (Number, "1"),
                (Keyword, "true"),
            ],
        ),
        (
            Lang::Starlark,
            "bzl",
            "# c\nload(\"@rules//:defs.bzl\", \"rule\")\ndef f(x):\n    return glob([\"*.c\"])",
            vec![
                (Comment, "# c"),
                (Keyword, "load"),
                (String, "\"rule\""),
                (Keyword, "def"),
                (Function, "f"),
                (Keyword, "glob"),
            ],
        ),
        (
            Lang::Template,
            "jinja",
            "<ul class=\"a\">{% for i in xs %}<li>{{ i }}</li>{% endfor %}</ul>",
            vec![
                (Keyword, "ul"),
                (Type, "class"),
                (String, "\"a\""),
                (Keyword, "li"),
            ],
        ),
    ]
}

fn pieces(lang: Lang, text: &str) -> HashSet<(Kind, Text)> {
    highlight(lang, text)
        .into_iter()
        .map(|(k, r)| (k, text[r].to_string()))
        .collect()
}

#[test]
fn at_least_eighty_languages_are_in_the_table() {
    assert!(Lang::ALL.len() >= 80, "{}", Lang::ALL.len());
}

#[test]
fn every_language_has_a_sample_that_is_coloured_as_its_reader_expects() {
    let samples = samples();
    let covered: HashSet<Lang> = samples.iter().map(|s| s.0).collect();
    for l in Lang::ALL {
        assert!(covered.contains(l), "no sample for {}", l.label());
    }
    assert_eq!(samples.len(), Lang::ALL.len(), "one sample for each");
    for (lang, name, text, want) in samples {
        assert_eq!(Lang::from_name(name), Some(lang), "{name}");
        let got = pieces(lang, text);
        for (kind, piece) in want {
            assert!(
                got.contains(&(kind, piece.to_string())),
                "{}: {piece:?} as {kind:?} in {got:?}",
                lang.label()
            );
        }
    }
}

#[test]
fn every_name_finds_its_language_whatever_its_case_and_no_name_is_shared() {
    let mut seen = HashSet::new();
    for &l in Lang::ALL {
        assert!(!l.names().is_empty(), "{}", l.label());
        for name in l.names() {
            assert!(seen.insert(*name), "{name} is two languages' name");
            assert_eq!(Lang::from_name(name), Some(l), "{name}");
            assert_eq!(Lang::from_name(&name.to_uppercase()), Some(l), "{name}");
            assert_eq!(Lang::from_name(&format!("  {name} ")), Some(l), "{name}");
        }
    }
    for none in [
        "",
        "klingon",
        "rust2",
        "a-name-much-longer-than-any-language",
    ] {
        assert_eq!(Lang::from_name(none), None, "{none:?}");
    }
}

#[test]
fn a_dialect_of_sql_has_its_own_words_and_the_common_ones() {
    for (lang, word) in [
        (Lang::Postgres, "RETURNS"),
        (Lang::MySql, "AUTO_INCREMENT"),
        (Lang::TSql, "NOLOCK"),
        (Lang::PlSql, "ELSIF"),
    ] {
        let text = format!("SELECT a FROM t {word}");
        let got = pieces(lang, &text);
        assert!(
            got.contains(&(Keyword, word.to_string())),
            "{lang:?}: {got:?}"
        );
        assert!(got.contains(&(Keyword, "SELECT".to_string())), "{lang:?}");
    }
    // A word that is another dialect's is not coloured.
    assert!(!pieces(Lang::Sql, "AUTO_INCREMENT").contains(&(Keyword, "AUTO_INCREMENT".into())));
    assert!(!pieces(Lang::MySql, "ELSIF").contains(&(Keyword, "ELSIF".into())));
}

#[test]
fn jsx_tags_are_coloured_and_a_comparison_is_not() {
    for l in [Lang::JavaScript, Lang::TypeScript] {
        let got = pieces(
            l,
            "const el = <Button kind=\"a\">hi</Button>;\nconst d = <div>x</div>;",
        );
        assert!(got.contains(&(Type, "Button".into())), "{got:?}");
        assert!(got.contains(&(Keyword, "div".into())), "{got:?}");
        assert!(got.contains(&(String, "\"a\"".into())), "{got:?}");
        let cmp = pieces(l, "if (a < max) { b = i<n; c = 1 <x; }");
        for word in ["max", "n", "x"] {
            assert!(
                !cmp.contains(&(Keyword, word.into())),
                "a comparison: {cmp:?}"
            );
        }
    }
}

#[test]
fn what_goes_over_lines_keeps_its_colour() {
    // A long string and a block comment in Lua.
    let lua = pieces(Lang::Lua, "--[[ one\ntwo ]] local s = [[a\nb]]");
    for want in [
        (Comment, "--[[ one"),
        (Comment, "two ]]"),
        (String, "[[a"),
        (String, "b]]"),
    ] {
        assert!(
            lua.contains(&(want.0, want.1.to_string())),
            "{want:?} in {lua:?}"
        );
    }
    assert!(
        lua.contains(&(Keyword, "local".into())),
        "after the comment: {lua:?}"
    );
    // Nix's two apostrophes.
    let nix = pieces(Lang::Nix, "x = ''\nmulti\n''; y = 1");
    assert!(nix.contains(&(String, "multi".into())), "{nix:?}");
    assert!(nix.contains(&(Number, "1".into())), "{nix:?}");
    // Comments nest in Haskell, OCaml and Julia.
    for (l, text, outer, rest) in [
        (Lang::Haskell, "{- a {- b -} c -} let", "c -}", "let"),
        (Lang::OCaml, "(* a (* b *) c *) let", "c *)", "let"),
        (Lang::Julia, "#= a #= b =# c =# end", "c =#", "end"),
    ] {
        let got = pieces(l, text);
        assert!(
            got.iter().any(|(k, s)| *k == Comment && s.ends_with(outer)),
            "{l:?}: {got:?}"
        );
        assert!(got.contains(&(Keyword, rest.to_string())), "{l:?}: {got:?}");
    }
    // A Dockerfile's instruction goes on over a backslash: its next line is not a new one.
    let d = pieces(
        Lang::Dockerfile,
        "RUN apt-get update \\\n  COPY x\nCOPY a b",
    );
    assert_eq!(
        d.iter()
            .filter(|(k, s)| *k == Keyword && s == "COPY")
            .count(),
        1,
        "{d:?}"
    );
}

#[test]
fn the_script_and_the_style_of_a_page_are_read_as_what_they_are() {
    let page = "<script>\n/* a\nb */ const x = 1;\n</script>\n<p>const</p>\n<style>\n.a {\n  color: red;\n}\n</style>";
    for l in [Lang::Html, Lang::Vue, Lang::Svelte] {
        let got = pieces(l, page);
        assert!(got.contains(&(Keyword, "const".into())), "{l:?}: {got:?}");
        assert!(got.contains(&(Number, "1".into())), "{l:?}: {got:?}");
        assert!(
            got.contains(&(Comment, "b */".into())),
            "a comment over lines: {got:?}"
        );
        assert!(got.contains(&(Type, "color".into())), "{l:?}: {got:?}");
        // The word in the text of the page is only text.
        let consts = highlight(l, page)
            .into_iter()
            .filter(|(k, r)| *k == Keyword && &page[r.clone()] == "const")
            .count();
        assert_eq!(consts, 1, "{l:?}");
    }
}

#[test]
fn every_sample_is_read_again_to_the_same_colours_when_it_grows_a_line_at_a_time() {
    for (lang, _, text, _) in samples() {
        let mut h = weft_md::highlight::Highlighter::new(lang);
        let mut grown = Text::new();
        let mut last = Vec::new();
        for line in text.split_inclusive('\n') {
            grown.push_str(line);
            last = h.update(&grown);
        }
        assert_eq!(last, highlight(lang, text), "{}", lang.label());
    }
}
