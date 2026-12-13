//! Deterministic LLM system prompt compiler for a [`GenUiLibrary`].

use std::fmt::Write;

use crate::library::GenUiLibrary;
use crate::schema::ComponentCategory;

/// Description of one host tool exposed to declarative `Query`, `Mutation`, and `@CallTool`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolSchema {
    /// Tool identifier.
    pub name: String,
    /// Brief description of what the tool does.
    pub description: String,
    /// Ordered `(param_name, param_type)` pairs.
    pub params: Vec<(String, String)>,
}

impl ToolSchema {
    /// Creates a new tool schema entry.
    pub fn new(
        name: impl Into<String>,
        description: impl Into<String>,
        params: Vec<(String, String)>,
    ) -> Self {
        Self {
            name: name.into(),
            description: description.into(),
            params,
        }
    }
}

/// Configuration for [`GenUiLibrary::system_prompt`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PromptOptions {
    /// Available host tools; when empty, `@CallTool`, `Query`, and `Mutation` docs are omitted.
    pub tools: Vec<ToolSchema>,
    /// Additional domain-specific rules appended to the prompt.
    pub custom_rules: Vec<String>,
    /// Optional few-shot `.genui` examples appended at the end.
    pub examples: Vec<String>,
    /// Whether to include the builtin function and action reference section.
    pub include_builtins: bool,
}

impl Default for PromptOptions {
    fn default() -> Self {
        Self {
            tools: Vec::new(),
            custom_rules: Vec::new(),
            examples: Vec::new(),
            include_builtins: true,
        }
    }
}

/// Compiles a deterministic LLM system prompt describing the DSL syntax, component catalog,
/// builtins, optional tool bindings, and custom rules.
pub fn compile_system_prompt(library: &GenUiLibrary, opts: &PromptOptions) -> String {
    let mut out = String::new();
    let root = library.root_component();

    let _ = writeln!(out, "# Weft Generative UI DSL ({})", library.name());
    let _ = writeln!(out);
    let _ = writeln!(out, "## Syntax");
    let _ = writeln!(
        out,
        "- Write one assignment per line: `id = Component(arg1, arg2)` or `$state = initialValue`."
    );
    let _ = writeln!(
        out,
        "- Every response MUST define `root = {root}(...)` as its entry point."
    );
    let _ = writeln!(
        out,
        "- Forward references are allowed: reference child ids before defining them on later lines."
    );
    let _ = writeln!(
        out,
        "- Pass arguments positionally in the exact schema order. Use `null` to skip optional arguments."
    );
    let _ = writeln!(
        out,
        "- Use `$var` for reactive state bindings, `cond ? a : b` for conditionals, and `@Name(...)` for builtins/actions."
    );
    let _ = writeln!(
        out,
        "- Chain multiple actions sequentially with `Action([@Set($open, false), @ToAssistant(\"Done\")])`."
    );
    let _ = writeln!(out);

    let _ = writeln!(out, "## Components");
    let categories = [
        ComponentCategory::Layout,
        ComponentCategory::Content,
        ComponentCategory::ListAndTable,
        ComponentCategory::FormAndAction,
        ComponentCategory::Chart,
    ];
    for cat in categories {
        let mut items: Vec<_> = library.components().filter(|c| c.category == cat).collect();
        if items.is_empty() {
            continue;
        }
        items.sort_by(|a, b| a.name.cmp(&b.name));
        let _ = writeln!(out, "### {}", cat.title());
        for comp in items {
            let _ = writeln!(out, "- `{}`", comp.format_signature());
        }
        let _ = writeln!(out);
    }

    if opts.include_builtins {
        let _ = writeln!(out, "## Builtins & Actions");
        let _ = writeln!(
            out,
            "- Format: `@Percent(val, total?, dec?)`, `@Currency(amt, code?, dec?)`, `@Number(val, dec?)`, `@Date(in, fmt?)`, `@Concat(...)`, `@Join(list, sep?)`, `@Lower(s)`, `@Upper(s)`, `@Trim(s)`"
        );
        let _ = writeln!(
            out,
            "- Logic: `@If(cond, then, else?)`, `@Coalesce(...)`, `@Eq(a, b)`, `@Ne(a, b)`, `@Gt`, `@Gte`, `@Lt`, `@Lte`, `@And(...)`, `@Or(...)`, `@Not(x)`"
        );
        let _ = writeln!(
            out,
            "- Collections: `@Count(x)`, `@Sum(list, field?)`, `@Min`, `@Max`, `@Avg`, `@Map(list, field_or_var, expr?)`, `@Each(list, var, expr)`, `@Filter(list, field, val_or_op, rhs?)`, `@Sort(list, field?, dir?)`, `@Slice(x, start, end?)`"
        );
        if opts.tools.is_empty() {
            let _ = writeln!(
                out,
                "- Actions: `@ToAssistant(msg, ctx?)`, `@OpenUrl(url)`, `@Set($path, val)`, `@Reset($var...)`"
            );
        } else {
            let _ = writeln!(
                out,
                "- Actions: `@ToAssistant(msg, ctx?)`, `@OpenUrl(url)`, `@Set($path, val)`, `@Reset($var...)`, `@CallTool(tool, args?)`, `@Run(mutationOrQueryId)`"
            );
            let _ = writeln!(
                out,
                "- Data bindings: `id = Query(\"tool_name\", {{ ... }})`, `id = Mutation(\"tool_name\", {{ ... }})`"
            );
        }
        let _ = writeln!(out);
    }

    if !opts.tools.is_empty() {
        let _ = writeln!(out, "## Tools");
        for tool in &opts.tools {
            let params = tool
                .params
                .iter()
                .map(|(k, t)| format!("{k}: {t}"))
                .collect::<Vec<_>>()
                .join(", ");
            let _ = writeln!(out, "- `{}({params})` — {}", tool.name, tool.description);
        }
        let _ = writeln!(out);
    }

    if !opts.custom_rules.is_empty() {
        let _ = writeln!(out, "## Rules");
        for rule in &opts.custom_rules {
            let _ = writeln!(out, "- {rule}");
        }
        let _ = writeln!(out);
    }

    if !opts.examples.is_empty() {
        let _ = writeln!(out, "## Examples");
        for ex in &opts.examples {
            let _ = writeln!(out, "```genui\n{ex}\n```");
        }
    }

    out
}
