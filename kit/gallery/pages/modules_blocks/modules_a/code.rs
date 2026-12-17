//! Code and documents: CodeBlock, MDX, Meta, Schema, CodeEditor and Terminal.

use weft::{Align, Cx, El, col, row};
use weft_kit::{
    Button, ButtonSize, ButtonVariant, CellOutput, CodeBlock, CodeEditor, CodeTab, DescriptionList,
    DescriptionRow, IndentStyle, LineMark, LineNumberGutter, Math, Mdx, Notebook, NotebookCell,
    NotebookLabels, NotebookModel, Schema, SchemaKind, Switch, Terminal, TerminalLine, TextInput,
    Tone,
};
use weft_md::Markdown;

use super::st;
use crate::App;
use crate::doc::{DocPage, Example, readout};

const RUST: &str = "use weft_kit::Button;\n\nfn save(cx: &Cx) -> El<App> {\n    Button::new(\"save\", \"Save\")\n        .on_press(|s: &mut App, _| s.saved = true)\n        .build(cx)\n}\n";

const LONG: &str = "[package]\nname = \"notes\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\nweft = \"0.1\"\nweft-kit = \"0.1\"\nweft-md = \"0.1\"\nserde = { version = \"1\", features = [\"derive\"] }\nserde_json = \"1\"\n\n[profile.release]\nlto = true\ncodegen-units = 1\n";

pub fn code_block(s: &App, cx: &Cx) -> El<App> {
    let m = &s.modules_blocks.modules_a;
    let copied = |id: &str| m.code_copied.as_deref() == Some(id);
    let t = cx.theme();
    DocPage::of("code-block")
        .example(
            Example::new(
                "code-block-basic",
                "Basic",
                CodeBlock::new("code-block-rust", "rust", RUST)
                    .filename("save.rs")
                    .copy("Copy code", copied("rust"))
                    .on_copy(|s: &mut App, _| st(s).code_copied = Some("rust".into()))
                    .build(cx),
            )
            .description("A file name, the language and a copy button over highlighted code.")
            .code(
                r#"CodeBlock::new("code", "rust", SOURCE)
    .filename("save.rs")
    .copy("Copy code", s.copied)
    .on_copy(|s: &mut App, _| s.copied = true)
    .build(cx)"#,
            )
            .note("The copy button turns into a check once it is pressed; the app says when it reverts."),
        )
        .example(
            Example::new(
                "code-block-tabs",
                "Tabs",
                CodeBlock::tabs(
                    "code-block-install",
                    "Install",
                    [
                        CodeTab::new("Cargo", "sh", "cargo add weft-kit"),
                        CodeTab::new("Manifest", "toml", "[dependencies]\nweft-kit = \"0.1\"")
                            .filename("Cargo.toml"),
                        CodeTab::new("Import", "rust", "use weft_kit::{Button, Card, Text};"),
                    ],
                    m.code_tab,
                )
                .on_tab(|s: &mut App, _, i| st(s).code_tab = i)
                .copy("Copy code", copied("tabs"))
                .on_copy(|s: &mut App, _| st(s).code_copied = Some("tabs".into()))
                .build(cx),
            )
            .description("Several sources share one frame; the tab strip picks the one shown.")
            .code(
                r#"CodeBlock::tabs("install", "Install", [
    CodeTab::new("Cargo", "sh", "cargo add weft-kit"),
    CodeTab::new("Manifest", "toml", MANIFEST).filename("Cargo.toml"),
    CodeTab::new("Import", "rust", "use weft_kit::{Button, Card, Text};"),
], s.tab)
.on_tab(|s: &mut App, _, i| s.tab = i)
.build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "code-block-lines",
                "Line numbers and selection",
                col()
                    .w_full()
                    .gap(t.spacing.s2)
                    .child(
                        CodeBlock::new("code-block-select", "rust", RUST)
                            .line_numbers(true)
                            .selection(m.code_lines)
                            .on_select_line(|s: &mut App, _, line| {
                                st(s).code_lines.select(line, false)
                            })
                            .build(cx),
                    )
                    .child(readout(cx, "code-block-selected", m.code_lines
                        .label()
                        .unwrap_or_else(|| "No line selected".into()))),
            )
            .description("Pressing a line number selects that line.")
            .code(
                r#"CodeBlock::new("code", "rust", SOURCE)
    .line_numbers(true)
    .selection(s.lines)
    .on_select_line(|s: &mut App, _, line| s.lines.select(line, false))
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "code-block-marks",
                "Highlights and diff marks",
                CodeBlock::new("code-block-diff", "rust", RUST)
                    .line_numbers(true)
                    .diff(true)
                    .highlight(4..=4)
                    .mark(5, LineMark::Removed)
                    .mark(6, LineMark::Added)
                    .build(cx),
            )
            .code(
                r#"CodeBlock::new("code", "rust", SOURCE)
    .line_numbers(true)
    .diff(true)
    .highlight(4..=4)
    .mark(5, LineMark::Removed)
    .mark(6, LineMark::Added)
    .build(cx)"#,
            )
            .note("diff(true) adds the + and - signs in front of the marked lines."),
        )
        .example(
            Example::new(
                "code-block-expand",
                "Held height",
                CodeBlock::new("code-block-long", "toml", LONG)
                    .filename("Cargo.toml")
                    .max_height(140.0)
                    .expandable(m.code_expanded, "Show more", "Show less", |s: &mut App, _, on| {
                        st(s).code_expanded = on
                    })
                    .build(cx),
            )
            .description("A long file is held to a height, with a button that shows the rest.")
            .code(
                r#"CodeBlock::new("code", "toml", MANIFEST)
    .max_height(140.0)
    .expandable(s.expanded, "Show more", "Show less", |s: &mut App, _, on| s.expanded = on)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "code-block-command",
                "Command and tone",
                col()
                    .w_full()
                    .gap(t.spacing.s2)
                    .child(
                        CodeBlock::new("code-block-cmd", "sh", "cargo run -p weft-kit --bin kit-gallery")
                            .command("$")
                            .copy("Copy command", copied("cmd"))
                            .on_copy(|s: &mut App, _| st(s).code_copied = Some("cmd".into()))
                            .build(cx),
                    )
                    .child(
                        CodeBlock::new("code-block-warn", "", "warning: unused variable `x`")
                            .tone(Tone::Warning)
                            .build(cx),
                    ),
            )
            .code(
                r#"CodeBlock::new("run", "sh", "cargo run -p weft-kit --bin kit-gallery")
    .command("$")
    .copy("Copy command", s.copied)
    .build(cx);
CodeBlock::new("warn", "", "warning: unused variable `x`")
    .tone(Tone::Warning)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "code-block-gutter",
                "LineNumberGutter",
                row()
                    .align(Align::Start)
                    .child(
                        LineNumberGutter::new("code-block-gutter-only", 6)
                            .start_at(10)
                            .selection(m.code_lines)
                            .on_select(|s: &mut App, _, line| {
                                st(s).code_lines.select(line, false)
                            })
                            .build(cx),
                    ),
            )
            .description("The gutter alone, for an editor that draws its own lines.")
            .code(
                r#"LineNumberGutter::new("gutter", 6)
    .start_at(10)
    .selection(s.lines)
    .on_select(|s: &mut App, _, line| s.lines.select(line, false))
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

/// The Markdown the MDX page shows, with the kit's builders and one of the app's.
pub fn mdx_markdown() -> Markdown<App> {
    Mdx::kit()
        .register("Callout", |cx, c| {
            weft_kit::Banner::callout(format!("{}:callout", c.key), Tone::Accent, c.body.clone())
                .title(c.attr("title").unwrap_or("Note"))
                .build(cx)
        })
        .on_link(|s: &mut App, _, href| st(s).mdx_last = format!("Followed {href}"))
        .apply(Markdown::new().key("mdx-doc"))
}

pub const MDX_SOURCE: &str = "## Getting started\n\nInstall the kit, then [read the guide](https://docs.example.com/guide).\n\n<Tag tone=\"success\" label=\"Stable\" />\n\n<Card style=\"panel\">\n<Tag label=\"Inside a card\" />\n</Card>\n\n<CodeBlock lang=\"sh\" copy=\"Copy command\">\ncargo add weft-kit\n</CodeBlock>\n\n<Button label=\"Open the guide\" variant=\"outline\" href=\"https://docs.example.com/guide\" />\n\n<Callout title=\"App component\">\nRegistered by the app with Mdx::register.\n</Callout>\n\n<Chart kind=\"pie\" />\n";

pub const MDX_MATH_SOURCE: &str = "### Gaussian integral & Euler's identity\n\nFor a normal distribution with variance $\\sigma^2$, the normalization factor flows inline as $Z = \\sqrt{2\\pi}\\,\\sigma$, while display equations support `\\boxed`, `\\color`, and right-aligned tags:\n\n<Math tag=\"(1)\" framed>\n\\boxed{\\int_{-\\infty}^{\\infty} e^{-x^2}\\,dx = \\color{accent}{\\sqrt{\\pi}}}\n</Math>\n\n<Tag tone=\"accent\" label=\"Euler's identity\" />\n\n<Card style=\"panel\">\n$$e^{i\\pi} + 1 = 0 \\tag{2}$$\n</Card>\n";

pub fn default_notebook() -> NotebookModel {
    NotebookModel::new([
        NotebookCell::markdown(
            "intro",
            "### Numerical Quadrature Lab\n\nWe approximate the Gaussian integral $I = \\int_{-\\infty}^{\\infty} e^{-x^2}\\,dx$ using composite midpoint sampling and compare against the exact value:\n\n$$\\boxed{I = \\sqrt{\\pi} \\approx 1.77245385} \\tag{1}$$",
        ),
        NotebookCell::code(
            "quad",
            "rust",
            "fn gaussian_midpoint(n: usize, bound: f64) -> f64 {\n    let h = (2.0 * bound) / n as f64;\n    (0..n).map(|i| {\n        let x = -bound + (i as f64 + 0.5) * h;\n        (-x * x).exp() * h\n    }).sum()\n}\nprintln!(\"I(64) = {:.8}\", gaussian_midpoint(64, 5.0));",
        )
        .execution_count(1)
        .output(CellOutput::Text("I(64) = 1.77245385 (abs error: 1.4e-12)".into()))
        .output(CellOutput::Table {
            headers: vec!["Samples (N)".into(), "Estimate".into(), "Abs Error".into()],
            rows: vec![
                vec!["16".into(), "1.77245012".into(), "3.73e-06".into()],
                vec!["32".into(), "1.77245385".into(), "2.10e-10".into()],
                vec!["64".into(), "1.77245385".into(), "1.40e-12".into()],
            ],
        }),
        NotebookCell::code(
            "summary",
            "json",
            "{\n  \"method\": \"composite-midpoint\",\n  \"converged\": true,\n  \"samples\": 64\n}",
        )
        .execution_count(2)
        .output(CellOutput::Markdown(
            "Convergence verified: $\\varepsilon_{64} < 10^{-11}$ for $\\color{success}{\\text{Gaussian}}$ kernel.".into(),
        ))
        .output(CellOutput::Json(
            "{\"method\": \"composite-midpoint\", \"estimate\": 1.77245385, \"converged\": true}".into(),
        )),
    ])
}

fn simulate_notebook_cell(cell: &NotebookCell) -> Vec<CellOutput> {
    let lines = cell.source.lines().count();
    let chars = cell.source.chars().count();
    if cell.language == "json" {
        vec![
            CellOutput::Markdown(format!(
                "Validated `{}` payload ($L = {lines}$ lines).",
                cell.language
            )),
            CellOutput::Json(cell.source.trim().to_string()),
        ]
    } else {
        vec![
            CellOutput::Text(format!(
                "Ran {} cell `{}` ({lines} lines, {chars} chars) -> ok",
                cell.language, cell.id
            )),
            CellOutput::Markdown(
                "Result: $\\boxed{I_{64} = 1.77245385}$ with error $< 10^{-11}$.".into(),
            ),
        ]
    }
}

pub fn mdx(s: &App, cx: &Cx) -> El<App> {
    let m = &s.modules_blocks.modules_a;
    let t = cx.theme();
    DocPage::of("mdx")
        .example(
            Example::new(
                "mdx-render",
                "Components in Markdown",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(m.mdx.view(cx))
                    .child(readout(cx, "mdx-last", &m.mdx_last)),
            )
            .description(
                "Mdx::kit() draws Tag, Button, Card, Banner, CodeBlock, HeadingLink and Media; the app registers its own.",
            )
            .code(
                r#"let mut md = Mdx::kit()
    .register("Callout", |cx, c| {
        Banner::callout(format!("{}:callout", c.key), Tone::Accent, c.body.clone())
            .title(c.attr("title").unwrap_or("Note"))
            .build(cx)
    })
    .on_link(|s: &mut App, _, href| s.followed = href.to_string())
    .apply(Markdown::new());
md.set(SOURCE);
// in the view:
md.view(cx)"#,
            )
            .note("A component's opening tag stands alone on its line; its body has no blank line.")
            .note("A tag with no builder (here <Chart>) is drawn as written."),
        )
        .example(
            Example::new(
                "mdx-source",
                "The source",
                CodeBlock::new("mdx-source-block", "markdown", MDX_SOURCE)
                    .max_height(220.0)
                    .build(cx),
            )
            .description("What the example above is written as."),
        )
        .example(
            Example::new(
                "mdx-latex",
                "LaTeX Math inside MDX",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(m.mdx_math.view(cx)),
            )
            .description("Mdx::kit() registers <Math> and <Latex> alongside native $inline$ and $$display$$ TeX, supporting \\boxed, \\color, matrices, and right-aligned equation tags.")
            .code(
                r#"<Math tag="(1)" framed>
\boxed{\int_{-\infty}^{\infty} e^{-x^2}\,dx = \color{accent}{\sqrt{\pi}}}
</Math>"#,
            ),
        )
        .example(
            Example::new(
                "mdx-math-standalone",
                "Standalone Math component",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(
                        Math::new(
                            "mdx-math-matrix",
                            r"R(\theta) = \begin{pmatrix} \cos\theta & -\sin\theta \\ \sin\theta & \cos\theta \end{pmatrix}",
                        )
                        .tag("(3)")
                        .framed(true)
                        .copy("Copy TeX", |s: &mut App, a, tex| {
                            a.copy(&tex);
                            st(s).math_copied = format!("Copied: {tex}");
                        })
                        .build(cx),
                    )
                    .child(readout(cx, "mdx-math-copied", &m.math_copied)),
            )
            .description("Use Math directly outside Markdown for standalone framed equations, matrices, and copyable TeX formulas.")
            .code(
                r#"Math::new("rot", r"R(\theta) = \begin{pmatrix} \cos\theta & -\sin\theta \\ \sin\theta & \cos\theta \end{pmatrix}")
    .tag("(3)")
    .framed(true)
    .copy("Copy TeX", |s: &mut App, a, tex| a.copy(&tex))
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn meta(s: &App, cx: &Cx) -> El<App> {
    let m = &s.modules_blocks.modules_a;
    let t = cx.theme();
    let applied = &m.meta_applied;
    let shown = if applied.title.is_empty() {
        "Not applied yet".to_string()
    } else {
        format!(
            "Window: {}{}{}",
            applied.title,
            if applied.edited { " · edited" } else { "" },
            if applied.badge.is_empty() {
                String::new()
            } else {
                format!(" · badge {}", applied.badge)
            }
        )
    };
    DocPage::of("meta")
        .example(
            Example::new(
                "meta-window",
                "The window's title and badge",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(
                        TextInput::new("meta-title", "Title", &m.meta.title)
                            .on_change(|s: &mut App, _, v| st(s).meta.title = v)
                            .build(cx),
                    )
                    .child(
                        TextInput::new("meta-badge", "Dock badge", &m.meta.badge)
                            .on_change(|s: &mut App, _, v| st(s).meta.badge = v)
                            .build(cx),
                    )
                    .child(
                        Switch::new("meta-edited", "Unsaved changes")
                            .on(m.meta.edited)
                            .on_change(|s: &mut App, _, on| st(s).meta.edited = on)
                            .build(cx),
                    )
                    .child(
                        row()
                            .align(Align::Center)
                            .gap(t.spacing.s3)
                            .child(
                                Button::new("meta-apply", "Apply to the window")
                                    .on_press(|s: &mut App, a| {
                                        let m = st(s);
                                        m.meta.apply(&mut m.meta_applied, a);
                                    })
                                    .build(cx),
                            )
                            .child(readout(cx, "meta-applied", shown)),
                    ),
            )
            .description(
                "DocumentMeta tells the window what changed since it was last applied, and nothing when nothing did.",
            )
            .code(
                r#"let meta = DocumentMeta::new("Quarterly plan")
    .file("/Users/ana/Documents/plan.md")
    .edited(true)
    .badge("3");
// in a handler:
meta.apply(&mut s.applied, a);"#,
            )
            .note("The title shows in the title bar, the window list and the switcher.")
            .note("On a Mac the file's icon and the edited dot sit in the title bar; the badge is on the Dock icon."),
        )
        .build(s, cx)
}

fn article() -> Schema {
    Schema::new(SchemaKind::TechArticle, "Building a desktop app with weft")
        .description("A walk through the kit's modules, from the shell to the inspector.")
        .author("Ana Lima")
        .author_url("https://example.com/ana")
        .published("2026-11-30")
        .modified("2026-12-08")
        .url("https://example.com/guides/desktop")
        .kind_label("Guide")
}

/// `json` with one member per line, indented by depth: the page's reading of compact JSON-LD.
fn pretty_json(json: &str) -> String {
    let mut out = String::with_capacity(json.len() * 2);
    let (mut depth, mut in_str, mut escaped) = (0usize, false, false);
    let newline = |out: &mut String, depth: usize| {
        out.push('\n');
        out.push_str(&"  ".repeat(depth));
    };
    for ch in json.chars() {
        if in_str {
            out.push(ch);
            match ch {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => in_str = false,
                _ => {}
            }
            continue;
        }
        match ch {
            '"' => {
                in_str = true;
                out.push(ch);
            }
            '{' | '[' => {
                depth += 1;
                out.push(ch);
                newline(&mut out, depth);
            }
            '}' | ']' => {
                depth = depth.saturating_sub(1);
                newline(&mut out, depth);
                out.push(ch);
            }
            ',' => {
                out.push(ch);
                newline(&mut out, depth);
            }
            ':' => out.push_str(": "),
            _ => out.push(ch),
        }
    }
    out
}

pub fn schema(s: &App, cx: &Cx) -> El<App> {
    let schema = article();
    let t = cx.theme();
    DocPage::of("schema")
        .example(
            Example::new(
                "schema-apply",
                "On the document's root",
                schema.apply(
                    col()
                        .key("schema-doc")
                        .w_full()
                        .gap(t.spacing.s2)
                        .child(
                            DescriptionList::new([
                                DescriptionRow::new("Kind", schema.kind.as_str()),
                                DescriptionRow::new("Name", schema.name.clone()),
                                DescriptionRow::new("Author", "Ana Lima"),
                                DescriptionRow::new("Published", "2026-11-30").mono(true),
                                DescriptionRow::new("Modified", "2026-12-08").mono(true),
                            ])
                            .build(cx),
                        ),
                ),
            )
            .description("apply puts a role, the name, the description and the kind's words on an element.")
            .code(
                r#"let schema = Schema::new(SchemaKind::TechArticle, "Building a desktop app with weft")
    .description("A walk through the kit's modules.")
    .author("Ana Lima")
    .published("2026-11-30")
    .kind_label("Guide");
schema.apply(col().child(body))"#,
            )
            .note("An accessibility tree has no place for an author or a date; show those in the document."),
        )
        .example(
            Example::new(
                "schema-json",
                "JSON-LD",
                CodeBlock::new("schema-json-block", "json", pretty_json(&schema.to_json_ld()))
                    .copy("Copy JSON-LD", false)
                    .build(cx),
            )
            .description("to_json_ld writes all of it, for a page the app publishes or an export.")
            .code(r#"CodeBlock::new("json", "json", schema.to_json_ld()).build(cx)"#),
        )
        .build(s, cx)
}

pub const EDITOR_SOURCE: &str = r#"fn main() {
    let names = ["weft", "kit"];
    for name in names {
        if name.len() > 3 {
            println!("Hello, {name}!");
        }
    }
}
"#;

pub fn code_editor(s: &App, cx: &Cx) -> El<App> {
    let m = &s.modules_blocks.modules_a;
    // As the editor counts them: the line after a last `\n` is one the caret can go to.
    let lines = m.editor.split('\n').count();
    DocPage::of("code-editor")
        .example(
            Example::new(
                "code-editor-edit",
                "Editable",
                col()
                    .w_full()
                    .gap(cx.theme().spacing.s2)
                    .child(
                        CodeEditor::new("code-editor-main", "main.rs", &m.editor)
                            .language("rust")
                            .indent(IndentStyle::Spaces(4))
                            .min_height(160.0)
                            .minimap(true)
                            .on_change(|s: &mut App, _, v| st(s).editor = v)
                            .build(cx),
                    )
                    .child(readout(
                        cx,
                        "code-editor-count",
                        format!("{lines} lines, {} characters", m.editor.chars().count()),
                    )),
            )
            .description("The caret's line is tinted and its number strong; the bracket that pairs with the one beside the caret is marked.")
            .code(
                r#"CodeEditor::new("editor", "main.rs", &s.source)
    .language("rust")
    .indent(IndentStyle::Spaces(4))
    .min_height(160.0)
    .minimap(true)
    .on_change(|s: &mut App, _, v| s.source = v)
    .build(cx)"#,
            )
            .note("Code stays highlighted while you edit. Long lines wrap, indent guides mark each level, and the active-line tint slides as you move the caret.")
            .note("The selection takes the theme's selection colour; the minimap shows a bar per line, the caret's in the accent."),
        )
        .example(
            Example::new(
                "code-editor-read-only",
                "Read only",
                CodeEditor::new("code-editor-preview", "save.rs", RUST)
                    .language("rust")
                    .read_only(true)
                    .build(cx),
            )
            .description("Read-only mode shows the source highlighted.")
            .code(
                r#"CodeEditor::new("preview", "save.rs", SOURCE)
    .language("rust")
    .read_only(true)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "code-editor-plain",
                "Without line numbers",
                CodeEditor::new("code-editor-notes", "notes.txt", "Tabs here are real tabs.")
                    .indent(IndentStyle::Tabs)
                    .line_numbers(false)
                    .build(cx),
            )
            .code(
                r#"CodeEditor::new("notes", "notes.txt", TEXT)
    .indent(IndentStyle::Tabs)
    .line_numbers(false)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "code-editor-notebook",
                "Notebook — interactive code & LaTeX cells",
                Notebook::new(
                    "code-editor-nb",
                    &m.notebook,
                    NotebookLabels {
                        region: "Interactive computational notebook".into(),
                        kernel_name: "Rust kernel".into(),
                        kernel_status: if m.notebook.kernel_busy {
                            "Busy".into()
                        } else {
                            "Idle".into()
                        },
                        run: "Run".into(),
                        run_all: "Run all".into(),
                        restart: "Restart".into(),
                        clear_outputs: "Clear outputs".into(),
                        add_code: "Code".into(),
                        add_markdown: "Markdown".into(),
                        move_up: "Move cell up".into(),
                        move_down: "Move cell down".into(),
                        collapse: "Collapse cell".into(),
                        expand: "Expand cell".into(),
                        edit: "Edit".into(),
                        preview: "Preview".into(),
                        delete: "Delete cell".into(),
                        code_badge: "code".into(),
                        markdown_badge: "markdown".into(),
                        raw_badge: "raw".into(),
                        empty_cell: "Empty Markdown cell — press Edit to add prose or LaTeX.".into(),
                    },
                )
                .on_select(|s: &mut App, _, idx| st(s).notebook.select(idx))
                .on_change(|s: &mut App, _, (idx, src)| st(s).notebook.set_source(idx, src))
                .on_run(|s: &mut App, _, idx| {
                    let nb = &mut st(s).notebook;
                    if let Some(cell) = nb.cells.get(idx) {
                        let outs = simulate_notebook_cell(cell);
                        nb.record_run(idx, outs);
                    }
                })
                .on_run_all(|s: &mut App, _| {
                    let nb = &mut st(s).notebook;
                    for idx in 0..nb.cells.len() {
                        let outs = simulate_notebook_cell(&nb.cells[idx]);
                        nb.record_run(idx, outs);
                    }
                })
                .on_restart(|s: &mut App, _| st(s).notebook.restart())
                .on_clear_outputs(|s: &mut App, _| st(s).notebook.clear_outputs())
                .on_add_cell(|s: &mut App, _, kind| {
                    let nb = &mut st(s).notebook;
                    let after = nb.active;
                    nb.add_cell(kind, after, "rust");
                })
                .on_delete_cell(|s: &mut App, _, idx| st(s).notebook.delete_cell(idx))
                .on_move_cell(|s: &mut App, _, (from, to)| st(s).notebook.move_cell(from, to))
                .on_toggle_collapse(|s: &mut App, _, idx| st(s).notebook.toggle_collapse(idx))
                .on_toggle_edit(|s: &mut App, _, idx| st(s).notebook.toggle_edit(idx))
                .build(cx),
            )
            .description("Multi-cell computational notebook combining syntax-highlighted CodeEditor cells, live Markdown + LaTeX equations, execution gutters, reordering, and multi-MIME outputs (text, Markdown/LaTeX, tables, JSON, errors).")
            .code(
                r#"Notebook::new("nb", &s.notebook, labels)
    .on_select(|s: &mut App, _, i| s.notebook.select(i))
    .on_change(|s: &mut App, _, (i, src)| s.notebook.set_source(i, src))
    .on_run(|s: &mut App, _, i| s.run_cell(i))
    .on_add_cell(|s: &mut App, _, kind| { s.notebook.add_cell(kind, s.notebook.active, "rust"); })
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn terminal(s: &App, cx: &Cx) -> El<App> {
    let m = &s.modules_blocks.modules_a;
    let t = cx.theme();
    DocPage::of("terminal")
        .example(
            Example::new(
                "terminal-console",
                "Console",
                col()
                    .w_full()
                    .gap(t.spacing.s2)
                    .child(
                        Terminal::new(
                            "terminal-main",
                            "zsh — weft",
                            &m.terminal,
                            |s: &mut App| &mut st(s).terminal,
                        )
                        .prompt("~/weft $")
                        .placeholder("Type help")
                        .height(240.0)
                        .on_command(|s: &mut App, _, cmd| {
                            let term = &mut st(s).terminal;
                            match cmd.trim() {
                                "help" => term.push(TerminalLine::output(
                                    "Commands: help, status, clear, fail",
                                )),
                                "status" => term
                                    .push(TerminalLine::toned(Tone::Success, "All 36 pages built")),
                                "clear" => term.clear(),
                                "fail" => {
                                    term.push(TerminalLine::toned(Tone::Danger, "error: it failed"))
                                }
                                other => term.push(TerminalLine::toned(
                                    Tone::Warning,
                                    format!("command not found: {other}"),
                                )),
                            }
                        })
                        .build(cx),
                    )
                    .child(
                        row()
                            .gap(t.spacing.s2)
                            .child(
                                Button::new("terminal-clear", "Clear")
                                    .variant(ButtonVariant::Secondary)
                                    .size(ButtonSize::Small)
                                    .on_press(|s: &mut App, _| st(s).terminal.clear())
                                    .build(cx),
                            )
                            .child(readout(
                                cx,
                                "terminal-count",
                                format!("{} lines", m.terminal.lines().len()),
                            )),
                    ),
            )
            .description("Enter runs the line; ArrowUp and ArrowDown walk the history.")
            .code(
                r#"Terminal::new("term", "zsh — weft", &s.term, |s: &mut App| &mut s.term)
    .prompt("~/weft $")
    .placeholder("Type help")
    .height(240.0)
    .on_command(|s: &mut App, _, cmd| match cmd.trim() {
        "clear" => s.term.clear(),
        "status" => s.term.push(TerminalLine::toned(Tone::Success, "All 36 pages built")),
        other => s.term.push(TerminalLine::output(format!("command not found: {other}"))),
    })
    .build(cx)"#,
            )
            .note("The app answers commands; TerminalLine::toned colours a line by tone."),
        )
        .build(s, cx)
}
