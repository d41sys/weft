//! Forward-reference hoisting evaluator, reactive `UiTree` materializer, and action executor.

use std::collections::{BTreeMap, BTreeSet};

use crate::ast::{
    Diagnostic, DiagnosticKind, Document, Expr, ParserLimits, StatePath, StatementTarget,
};
use crate::builtins::{
    ActionError, ActionSpec, GenUiEvent, NoopToolProvider, ToolProvider, eval_pure_builtin,
    is_action_builtin, is_known_builtin, safe_open_url,
};
use crate::library::GenUiLibrary;
use crate::schema::PropSchema;
use crate::store::{StateStore, Value};

/// Materialized property value on a [`UiNode`].
#[derive(Clone, Debug, PartialEq)]
pub enum PropValue {
    /// Static or evaluated scalar/array/object value.
    Value(Value),
    /// Single materialized child UI node.
    Node(UiNode),
    /// Sequence of materialized child UI nodes.
    NodeList(Vec<UiNode>),
    /// Two-way reactive state binding paired with its current evaluated value.
    Binding {
        /// Reactive state path (`$var` or `$obj.field`).
        path: StatePath,
        /// Current value read from [`StateStore`].
        value: Value,
    },
    /// Materialized interactive action or action pipeline.
    Action(ActionSpec),
}

impl PropValue {
    /// Returns a human-readable type label for schema diagnostics.
    pub fn type_name(&self) -> &'static str {
        match self {
            PropValue::Value(v) => v.type_name(),
            PropValue::Node(_) => "Node",
            PropValue::NodeList(_) => "Node[]",
            PropValue::Binding { .. } => "$binding",
            PropValue::Action(_) => "Action",
        }
    }

    /// Returns the underlying value for [`PropValue::Value`] or [`PropValue::Binding`].
    pub fn as_value(&self) -> Option<&Value> {
        match self {
            PropValue::Value(v) | PropValue::Binding { value: v, .. } => Some(v),
            _ => None,
        }
    }

    /// Returns the string slice if this prop holds a string value or string binding.
    pub fn as_str(&self) -> Option<&str> {
        self.as_value().and_then(Value::as_str)
    }

    /// Returns the child node if this prop holds [`PropValue::Node`].
    pub fn as_node(&self) -> Option<&UiNode> {
        match self {
            PropValue::Node(n) => Some(n),
            _ => None,
        }
    }

    /// Returns the child node list if this prop holds [`PropValue::NodeList`].
    pub fn as_node_list(&self) -> Option<&[UiNode]> {
        match self {
            PropValue::NodeList(list) => Some(list.as_slice()),
            _ => None,
        }
    }

    /// Returns the materialized [`ActionSpec`] if this prop holds [`PropValue::Action`].
    pub fn as_action(&self) -> Option<&ActionSpec> {
        match self {
            PropValue::Action(a) => Some(a),
            _ => None,
        }
    }
}

/// Variant payload of a materialized [`UiNode`].
#[derive(Clone, Debug, PartialEq)]
pub enum UiNodeKind {
    /// Concrete component instance with named schema-mapped props.
    Component {
        /// Component name (e.g. `"Card"`, `"Text"`).
        name: String,
        /// Positional arguments mapped onto declared schema prop names (or `argN` fallback).
        props: BTreeMap<String, PropValue>,
        /// Number of positional arguments supplied in the DSL call (used for `ExcessArgs`).
        arg_count: usize,
    },
    /// Unresolved forward reference while streaming (`incomplete == true`).
    Pending,
    /// Placeholder substituted when a cycle or hard resource limit is encountered.
    ErrorPlaceholder {
        /// Diagnostic reason summary.
        reason: String,
    },
}

/// One node in the materialized UI tree.
#[derive(Clone, Debug, PartialEq)]
pub struct UiNode {
    /// Optional symbol identifier or wire component id that produced this node.
    pub id: Option<String>,
    /// Node payload.
    pub kind: UiNodeKind,
}

impl UiNode {
    /// Convenience accessor returning the component name if this is a component node.
    pub fn component_name(&self) -> Option<&str> {
        match &self.kind {
            UiNodeKind::Component { name, .. } => Some(name.as_str()),
            _ => None,
        }
    }

    /// Convenience accessor returning a named prop if this is a component node.
    pub fn prop(&self, name: &str) -> Option<&PropValue> {
        match &self.kind {
            UiNodeKind::Component { props, .. } => props.get(name),
            _ => None,
        }
    }
}

/// Declarative `Query(tool, args)` declaration captured during evaluation.
#[derive(Clone, Debug, PartialEq)]
pub struct QueryBinding {
    /// Symbol name assigned to this query.
    pub name: String,
    /// Host tool identifier.
    pub tool: String,
    /// Evaluated arguments object.
    pub args: Value,
    /// Last evaluated response value.
    pub result: Value,
}

/// Declarative `Mutation(tool, args)` declaration captured during evaluation.
#[derive(Clone, Debug, PartialEq)]
pub struct MutationBinding {
    /// Symbol name assigned to this mutation.
    pub name: String,
    /// Host tool identifier.
    pub tool: String,
    /// Evaluated arguments object.
    pub args: Value,
}

/// Output of evaluating a [`Document`] against a [`GenUiLibrary`] and [`StateStore`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UiTree {
    /// Materialized `root` node, or `None` if `root` has not yet arrived.
    pub root: Option<UiNode>,
    /// True if produced from an incomplete streaming document.
    pub incomplete: bool,
    /// Combined parse, evaluation, and schema diagnostics.
    pub diagnostics: Vec<Diagnostic>,
    /// Declared `Query(...)` bindings indexed by symbol name.
    pub queries: BTreeMap<String, QueryBinding>,
    /// Declared `Mutation(...)` bindings indexed by symbol name.
    pub mutations: BTreeMap<String, MutationBinding>,
    /// Total number of materialized UI nodes.
    pub node_count: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum VisitColor {
    Gray,
    Black,
}

/// Evaluates `doc` into a [`UiTree`] using a default no-op [`ToolProvider`].
pub fn evaluate(
    doc: &Document,
    library: &GenUiLibrary,
    store: &mut StateStore,
    limits: ParserLimits,
) -> UiTree {
    let mut noop = NoopToolProvider;
    evaluate_with_tools(doc, library, store, limits, &mut noop)
}

/// Evaluates `doc` into a [`UiTree`], resolving declarative `Query(...)` bindings through `tools`.
pub fn evaluate_with_tools(
    doc: &Document,
    library: &GenUiLibrary,
    store: &mut StateStore,
    limits: ParserLimits,
    tools: &mut dyn ToolProvider,
) -> UiTree {
    let mut ctx = EvalCtx {
        symbols: BTreeMap::new(),
        state_seeds: BTreeMap::new(),
        library,
        store,
        limits,
        tools,
        incomplete: doc.incomplete,
        diagnostics: doc.diagnostics.clone(),
        queries: BTreeMap::new(),
        mutations: BTreeMap::new(),
        colors: BTreeMap::new(),
        active_stack: Vec::new(),
        node_expr_memo: BTreeMap::new(),
        eval_steps: 0,
        node_count: 0,
        value_bytes: 0,
        value_nodes: 0,
        hit_step_limit: false,
        hit_node_limit: false,
        hit_memory_limit: false,
    };

    // Pass 1: Build hoisted symbol table (last definition wins).
    for stmt in &doc.statements {
        match &stmt.target {
            StatementTarget::Ident(name) => {
                ctx.symbols.insert(name.clone(), stmt.expr.clone());
            }
            StatementTarget::State(name) => {
                ctx.state_seeds.insert(name.clone(), stmt.expr.clone());
            }
        }
    }

    // Pass 2: Seed `$state` defaults (without clobbering user-dirty live edits).
    let seeds: Vec<(String, Expr)> = ctx
        .state_seeds
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let empty_locals = BTreeMap::new();
    for (name, expr) in seeds {
        if ctx.hit_step_limit || ctx.hit_memory_limit {
            break;
        }
        let val = ctx.eval_value(&expr, &empty_locals, 0);
        if ctx.hit_memory_limit {
            break;
        }
        if !ctx.store.try_seed_default(&name, val) {
            ctx.record_memory_limit();
            break;
        }
    }

    // Pass 2b: Register Query and Mutation declarations.
    let decls: Vec<(String, Expr)> = ctx
        .symbols
        .iter()
        .filter(|(_, e)| {
            matches!(
                e,
                Expr::Component { name, .. } if name == "Query" || name == "Mutation"
            )
        })
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    for (sym, expr) in decls {
        if let Expr::Component { name, args } = expr {
            let tool = args
                .first()
                .map(|a| ctx.eval_value(a, &empty_locals, 0))
                .and_then(|v| v.as_str().map(str::to_string))
                .unwrap_or_default();
            let tool_args = args
                .get(1)
                .map(|a| ctx.eval_value(a, &empty_locals, 0))
                .unwrap_or_else(|| Value::Object(BTreeMap::new()));
            if name == "Query" {
                let result = ctx
                    .tools
                    .execute_query(&tool, &tool_args)
                    .unwrap_or(Value::Null);
                ctx.queries.insert(
                    sym.clone(),
                    QueryBinding {
                        name: sym,
                        tool,
                        args: tool_args,
                        result,
                    },
                );
            } else {
                ctx.mutations.insert(
                    sym.clone(),
                    MutationBinding {
                        name: sym,
                        tool,
                        args: tool_args,
                    },
                );
            }
        }
    }

    // Pass 3: Materialize `root` if defined.
    let root = if ctx.symbols.contains_key("root") {
        let expr = ctx.symbols.get("root").cloned();
        expr.and_then(|e| {
            ctx.colors.insert("root".to_string(), VisitColor::Gray);
            ctx.active_stack.push("root".to_string());
            let node = ctx.materialize_node(Some("root".to_string()), &e, &empty_locals, 0);
            ctx.active_stack.pop();
            ctx.colors.insert("root".to_string(), VisitColor::Black);
            node
        })
    } else {
        None
    };

    let mut tree = UiTree {
        root,
        incomplete: ctx.incomplete,
        diagnostics: ctx.diagnostics,
        queries: ctx.queries,
        mutations: ctx.mutations,
        node_count: ctx.node_count,
    };

    let schema_diags = library.validate_tree(&tree);
    tree.diagnostics.extend(schema_diags);
    tree
}

/// Executes a materialized [`ActionSpec`] against `store` and `tree`, returning host events.
///
/// Validates `@OpenUrl` via [`safe_open_url`] and runs `Action([...])` pipelines sequentially.
pub fn execute_action(
    action: &ActionSpec,
    store: &mut StateStore,
    tree: &UiTree,
    form_values: BTreeMap<String, Value>,
) -> Result<Vec<GenUiEvent>, ActionError> {
    let mut events = Vec::new();
    execute_action_into(action, store, tree, &form_values, &mut events)?;
    Ok(events)
}

fn execute_action_into(
    action: &ActionSpec,
    store: &mut StateStore,
    tree: &UiTree,
    form_values: &BTreeMap<String, Value>,
    events: &mut Vec<GenUiEvent>,
) -> Result<(), ActionError> {
    match action {
        ActionSpec::Sequence(steps) => {
            for step in steps {
                execute_action_into(step, store, tree, form_values, events)?;
            }
        }
        ActionSpec::ToAssistant { message, context } => {
            events.push(GenUiEvent::ToAssistant {
                message: message.clone(),
                context: context.clone(),
                form_values: form_values.clone(),
            });
        }
        ActionSpec::OpenUrl { url } => {
            let safe = safe_open_url(url)?;
            events.push(GenUiEvent::OpenUrl { url: safe });
        }
        ActionSpec::Set { target, value } => {
            store.set(target, value.clone());
            events.push(GenUiEvent::StateChanged {
                path: target.clone(),
            });
        }
        ActionSpec::Reset { targets } => {
            if targets.is_empty() {
                store.reset_all();
            } else {
                for target in targets {
                    store.reset_var(&target.root);
                }
            }
            events.push(GenUiEvent::StateReset);
        }
        ActionSpec::CallTool { tool, args } => {
            events.push(GenUiEvent::CallTool {
                tool: tool.clone(),
                args: args.clone(),
            });
        }
        ActionSpec::Run { target } => {
            if let Some(m) = tree.mutations.get(target) {
                events.push(GenUiEvent::MutationTriggered {
                    name: m.name.clone(),
                    tool: m.tool.clone(),
                    args: m.args.clone(),
                });
            } else if tree.queries.contains_key(target) {
                events.push(GenUiEvent::QueryRefreshed {
                    name: target.clone(),
                });
            } else {
                return Err(ActionError::UnknownTarget(target.clone()));
            }
        }
    }
    Ok(())
}

struct EvalCtx<'a> {
    symbols: BTreeMap<String, Expr>,
    state_seeds: BTreeMap<String, Expr>,
    library: &'a GenUiLibrary,
    store: &'a mut StateStore,
    limits: ParserLimits,
    tools: &'a mut dyn ToolProvider,
    incomplete: bool,
    diagnostics: Vec<Diagnostic>,
    queries: BTreeMap<String, QueryBinding>,
    mutations: BTreeMap<String, MutationBinding>,
    colors: BTreeMap<String, VisitColor>,
    active_stack: Vec<String>,
    node_expr_memo: BTreeMap<String, bool>,
    eval_steps: usize,
    node_count: usize,
    value_bytes: usize,
    value_nodes: usize,
    hit_step_limit: bool,
    hit_node_limit: bool,
    hit_memory_limit: bool,
}

impl<'a> EvalCtx<'a> {
    fn record_memory_limit(&mut self) {
        if !self.hit_memory_limit {
            self.hit_memory_limit = true;
            self.diagnostics.push(Diagnostic::error(
                DiagnosticKind::MemoryLimit,
                None,
                format!(
                    "evaluation exceeded memory budget ({} bytes / {} value nodes)",
                    self.limits.max_value_bytes, self.limits.max_value_nodes
                ),
            ));
        }
    }

    fn charge_value(&mut self, val: &Value) -> bool {
        if self.hit_memory_limit {
            return false;
        }
        let (nodes, bytes) = val.estimated_stats();
        self.value_nodes = self.value_nodes.saturating_add(nodes);
        self.value_bytes = self.value_bytes.saturating_add(bytes);
        if self.value_nodes > self.limits.max_value_nodes
            || self.value_bytes > self.limits.max_value_bytes
        {
            self.record_memory_limit();
            return false;
        }
        true
    }

    fn charge_scalar(&mut self, bytes: usize) -> bool {
        if self.hit_memory_limit {
            return false;
        }
        self.value_nodes = self.value_nodes.saturating_add(1);
        self.value_bytes = self.value_bytes.saturating_add(bytes.saturating_add(32));
        if self.value_nodes > self.limits.max_value_nodes
            || self.value_bytes > self.limits.max_value_bytes
        {
            self.record_memory_limit();
            return false;
        }
        true
    }
    fn tick_step(&mut self) -> bool {
        self.eval_steps += 1;
        if self.eval_steps > self.limits.max_eval_steps {
            if !self.hit_step_limit {
                self.hit_step_limit = true;
                self.diagnostics.push(Diagnostic::error(
                    DiagnosticKind::EvalStepLimit,
                    None,
                    format!(
                        "evaluation exceeded fuel cap of {} steps",
                        self.limits.max_eval_steps
                    ),
                ));
            }
            return false;
        }
        true
    }

    fn alloc_node(&mut self) -> bool {
        self.node_count += 1;
        if self.node_count > self.limits.max_nodes {
            if !self.hit_node_limit {
                self.hit_node_limit = true;
                self.diagnostics.push(Diagnostic::error(
                    DiagnosticKind::NodeLimit,
                    None,
                    format!(
                        "materialized node count exceeded limit of {}",
                        self.limits.max_nodes
                    ),
                ));
            }
            return false;
        }
        true
    }

    fn check_depth(&mut self, depth: usize) -> bool {
        if depth > self.limits.max_depth {
            self.diagnostics.push(Diagnostic::error(
                DiagnosticKind::DepthLimit,
                None,
                format!(
                    "evaluation depth exceeded limit of {}",
                    self.limits.max_depth
                ),
            ));
            return false;
        }
        true
    }

    fn record_cycle(&mut self, sym: &str) {
        let mut path = Vec::new();
        if let Some(pos) = self.active_stack.iter().position(|s| s == sym) {
            path.extend(self.active_stack[pos..].iter().cloned());
        }
        path.push(sym.to_string());
        self.diagnostics.push(Diagnostic::error(
            DiagnosticKind::Cycle { path: path.clone() },
            None,
            format!("cyclic reference detected: {}", path.join(" -> ")),
        ));
    }

    fn materialize_node(
        &mut self,
        id: Option<String>,
        expr: &Expr,
        locals: &BTreeMap<String, Value>,
        depth: usize,
    ) -> Option<UiNode> {
        if !self.tick_step() || !self.check_depth(depth) {
            return Some(UiNode {
                id,
                kind: UiNodeKind::ErrorPlaceholder {
                    reason: "limit_exceeded".to_string(),
                },
            });
        }

        match expr {
            Expr::Pending => Some(UiNode {
                id,
                kind: UiNodeKind::Pending,
            }),
            Expr::Ident(sym) => {
                if self.colors.get(sym) == Some(&VisitColor::Gray) {
                    self.record_cycle(sym);
                    return Some(UiNode {
                        id: Some(sym.clone()),
                        kind: UiNodeKind::ErrorPlaceholder {
                            reason: format!("cycle:{sym}"),
                        },
                    });
                }
                let Some(target) = self.symbols.get(sym).cloned() else {
                    if self.incomplete {
                        return Some(UiNode {
                            id: Some(sym.clone()),
                            kind: UiNodeKind::Pending,
                        });
                    }
                    self.diagnostics.push(Diagnostic::error(
                        DiagnosticKind::UndefinedRef(sym.clone()),
                        None,
                        format!("undefined reference '{sym}'"),
                    ));
                    return Some(UiNode {
                        id: Some(sym.clone()),
                        kind: UiNodeKind::ErrorPlaceholder {
                            reason: format!("undefined:{sym}"),
                        },
                    });
                };
                self.colors.insert(sym.clone(), VisitColor::Gray);
                self.active_stack.push(sym.clone());
                let res = self.materialize_node(Some(sym.clone()), &target, locals, depth + 1);
                self.active_stack.pop();
                self.colors.insert(sym.clone(), VisitColor::Black);
                res
            }
            Expr::Component { name, args } => {
                if !self.alloc_node() {
                    return Some(UiNode {
                        id,
                        kind: UiNodeKind::ErrorPlaceholder {
                            reason: "node_limit".to_string(),
                        },
                    });
                }
                let schema = self.library.get(name).cloned();
                let mut props = BTreeMap::new();
                let arg_count = args.len();

                for (idx, arg_expr) in args.iter().enumerate() {
                    let prop_def = schema.as_ref().and_then(|s| s.props.get(idx));
                    let prop_val =
                        self.eval_prop(arg_expr, prop_def.map(|d| &d.schema), locals, depth + 1);
                    if let Some(def) = prop_def {
                        props.insert(def.name.clone(), prop_val);
                    } else {
                        props.insert(format!("arg{idx}"), prop_val);
                    }
                }

                Some(UiNode {
                    id,
                    kind: UiNodeKind::Component {
                        name: name.clone(),
                        props,
                        arg_count,
                    },
                })
            }
            Expr::Ternary {
                cond,
                then_branch,
                else_branch,
            } => {
                let c = self.eval_value(cond, locals, depth + 1);
                let chosen = if c.is_truthy() {
                    then_branch
                } else {
                    else_branch
                };
                self.materialize_node(id, chosen, locals, depth + 1)
            }
            Expr::Builtin { name, args } if name.eq_ignore_ascii_case("if") => {
                let c = args
                    .first()
                    .map(|a| self.eval_value(a, locals, depth + 1))
                    .unwrap_or(Value::Null);
                let chosen = if c.is_truthy() {
                    args.get(1)
                } else {
                    args.get(2)
                };
                match chosen {
                    Some(branch) => self.materialize_node(id, branch, locals, depth + 1),
                    None => None,
                }
            }
            _ => None,
        }
    }

    fn eval_prop(
        &mut self,
        expr: &Expr,
        expected: Option<&PropSchema>,
        locals: &BTreeMap<String, Value>,
        depth: usize,
    ) -> PropValue {
        if !self.tick_step() || !self.check_depth(depth) {
            return PropValue::Value(Value::Null);
        }

        // Action expressions (`@Set`, `@ToAssistant`, `Action([...])`, etc.).
        if (is_action_expr(expr) || matches!(expected, Some(PropSchema::Action)))
            && let Some(spec) = self.eval_action(expr, locals, depth)
        {
            return PropValue::Action(spec);
        }

        // Reactive `$binding` preservation for `$var` / `$obj.field` expressions.
        if let Some(path) = expr.as_state_path(self.limits.max_path_depth) {
            let value = if let Some(vref) = self.store.get_ref(&path) {
                let (nodes, bytes) = vref.estimated_stats();
                self.value_nodes = self.value_nodes.saturating_add(nodes);
                self.value_bytes = self.value_bytes.saturating_add(bytes);
                if self.value_nodes > self.limits.max_value_nodes
                    || self.value_bytes > self.limits.max_value_bytes
                {
                    self.record_memory_limit();
                    Value::Null
                } else {
                    vref.clone()
                }
            } else {
                Value::Null
            };
            let wants_binding = expected.is_some_and(schema_accepts_reactive);
            if wants_binding {
                return PropValue::Binding { path, value };
            }
            return PropValue::Value(value);
        }

        // NodeList / `@Each` / array of components.
        if let Expr::Builtin { name, args } = expr
            && name.eq_ignore_ascii_case("each")
        {
            let nodes = self.eval_each_nodes(args, locals, depth);
            return PropValue::NodeList(nodes);
        }

        if let Expr::Array(items) = expr {
            let mut has_node_item = false;
            if !expected.is_some_and(schema_accepts_nodes) {
                for it in items {
                    if self.looks_like_node_expr(it) {
                        has_node_item = true;
                        break;
                    }
                }
            }
            let expects_nodes = expected.is_some_and(schema_accepts_nodes) || has_node_item;
            if expects_nodes {
                let mut nodes = Vec::new();
                for item in items.iter().take(self.limits.max_collection_len) {
                    if self.hit_step_limit || self.hit_node_limit || self.hit_memory_limit {
                        break;
                    }
                    if let Expr::Builtin { name, args } = item
                        && name.eq_ignore_ascii_case("each")
                    {
                        nodes.extend(self.eval_each_nodes(args, locals, depth));
                    } else if let Some(node) = self.materialize_node(None, item, locals, depth) {
                        nodes.push(node);
                    }
                }
                return PropValue::NodeList(nodes);
            }
        }

        // Single child node (component call, ref to component, or conditional returning a component).
        if self.looks_like_node_expr(expr)
            && let Some(node) = self.materialize_node(None, expr, locals, depth)
        {
            return PropValue::Node(node);
        }

        // Otherwise evaluate as a runtime value (Wait: what if an identifier resolves to a node
        // list produced by `@Each`?).
        if let Expr::Ident(sym) = expr
            && !locals.contains_key(sym)
            && let Some(target) = self.symbols.get(sym).cloned()
        {
            if self.colors.get(sym) == Some(&VisitColor::Gray) {
                self.record_cycle(sym);
                return PropValue::Value(Value::Null);
            }
            if matches!(target, Expr::Builtin { ref name, .. } if name.eq_ignore_ascii_case("each"))
            {
                self.colors.insert(sym.clone(), VisitColor::Gray);
                self.active_stack.push(sym.clone());
                let prop = self.eval_prop(&target, expected, locals, depth + 1);
                self.active_stack.pop();
                self.colors.insert(sym.clone(), VisitColor::Black);
                return prop;
            }
            if matches!(target, Expr::Array(_)) && expected.is_some_and(schema_accepts_nodes) {
                self.colors.insert(sym.clone(), VisitColor::Gray);
                self.active_stack.push(sym.clone());
                let prop = self.eval_prop(&target, expected, locals, depth + 1);
                self.active_stack.pop();
                self.colors.insert(sym.clone(), VisitColor::Black);
                return prop;
            }
        }

        PropValue::Value(self.eval_value(expr, locals, depth))
    }

    fn looks_like_node_expr(&mut self, expr: &Expr) -> bool {
        let mut active = BTreeSet::new();
        let mut steps = 0usize;
        self.looks_like_node_expr_rec(expr, 0, &mut active, &mut steps)
    }

    fn looks_like_node_expr_rec(
        &mut self,
        expr: &Expr,
        depth: usize,
        active: &mut BTreeSet<String>,
        steps: &mut usize,
    ) -> bool {
        const MAX_PROBE_STEPS: usize = 256;
        *steps += 1;
        if *steps > MAX_PROBE_STEPS || depth > self.limits.max_depth {
            return false;
        }
        match expr {
            Expr::Component { name, .. } => {
                name != "Action" && name != "Query" && name != "Mutation"
            }
            Expr::Ident(sym) => {
                if let Some(&cached) = self.node_expr_memo.get(sym) {
                    return cached;
                }
                if !active.insert(sym.clone()) {
                    return false;
                }
                let result = match self.symbols.get(sym).cloned() {
                    Some(target) => {
                        self.looks_like_node_expr_rec(&target, depth + 1, active, steps)
                    }
                    // During streaming, forward-referenced undefined identifiers inside node slots
                    // materialize as Pending nodes.
                    None => self.incomplete && !self.queries.contains_key(sym),
                };
                active.remove(sym);
                if *steps <= MAX_PROBE_STEPS {
                    self.node_expr_memo.insert(sym.clone(), result);
                }
                result
            }
            Expr::Ternary {
                then_branch,
                else_branch,
                ..
            } => {
                self.looks_like_node_expr_rec(then_branch, depth + 1, active, steps)
                    || self.looks_like_node_expr_rec(else_branch, depth + 1, active, steps)
            }
            Expr::Builtin { name, args } if name.eq_ignore_ascii_case("if") => {
                args.get(1)
                    .is_some_and(|e| self.looks_like_node_expr_rec(e, depth + 1, active, steps))
                    || args
                        .get(2)
                        .is_some_and(|e| self.looks_like_node_expr_rec(e, depth + 1, active, steps))
            }
            _ => false,
        }
    }

    fn eval_each_nodes(
        &mut self,
        args: &[Expr],
        locals: &BTreeMap<String, Value>,
        depth: usize,
    ) -> Vec<UiNode> {
        let Some(list_expr) = args.first() else {
            return Vec::new();
        };
        let list_val = self.eval_value(list_expr, locals, depth + 1);
        let Value::Array(items) = list_val else {
            return Vec::new();
        };
        let var_name = args
            .get(1)
            .map(|e| self.eval_value(e, locals, depth + 1))
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_else(|| "item".to_string());
        let Some(template) = args.get(2) else {
            return Vec::new();
        };

        if items.len() > self.limits.max_collection_len {
            self.diagnostics.push(Diagnostic::warning(
                DiagnosticKind::CollectionLimit,
                None,
                format!(
                    "@Each iteration capped at {} items",
                    self.limits.max_collection_len
                ),
            ));
        }

        let mut out = Vec::new();
        for (i, item) in items
            .into_iter()
            .take(self.limits.max_collection_len)
            .enumerate()
        {
            if self.hit_step_limit || self.hit_node_limit || self.hit_memory_limit {
                break;
            }
            let mut child_locals = locals.clone();
            child_locals.insert(var_name.clone(), item);
            child_locals.insert("index".to_string(), Value::Number(i as f64));
            if let Some(node) = self.materialize_node(None, template, &child_locals, depth + 1) {
                out.push(node);
            }
        }
        out
    }

    fn eval_action(
        &mut self,
        expr: &Expr,
        locals: &BTreeMap<String, Value>,
        depth: usize,
    ) -> Option<ActionSpec> {
        if !self.tick_step() || !self.check_depth(depth) {
            return None;
        }
        match expr {
            Expr::Ident(sym) => {
                if self.colors.get(sym) == Some(&VisitColor::Gray) {
                    self.record_cycle(sym);
                    return None;
                }
                let target = self.symbols.get(sym)?.clone();
                self.colors.insert(sym.clone(), VisitColor::Gray);
                self.active_stack.push(sym.clone());
                let res = self.eval_action(&target, locals, depth + 1);
                self.active_stack.pop();
                self.colors.insert(sym.clone(), VisitColor::Black);
                res
            }
            Expr::Component { name, args } if name == "Action" => {
                let mut steps = Vec::new();
                if let Some(Expr::Array(items)) = args.first() {
                    for item in items.iter().take(self.limits.max_collection_len) {
                        if let Some(step) = self.eval_action(item, locals, depth + 1) {
                            steps.push(step);
                        }
                    }
                } else {
                    for arg in args.iter().take(self.limits.max_collection_len) {
                        if let Some(step) = self.eval_action(arg, locals, depth + 1) {
                            steps.push(step);
                        }
                    }
                }
                Some(ActionSpec::Sequence(steps))
            }
            Expr::Builtin { name, args } => match name.to_ascii_lowercase().as_str() {
                "toassistant" => {
                    let message = args
                        .first()
                        .map(|a| self.eval_value(a, locals, depth + 1).to_display_string())
                        .unwrap_or_default();
                    let context = args.get(1).map(|a| self.eval_value(a, locals, depth + 1));
                    Some(ActionSpec::ToAssistant { message, context })
                }
                "openurl" => {
                    let url = args
                        .first()
                        .map(|a| self.eval_value(a, locals, depth + 1).to_display_string())
                        .unwrap_or_default();
                    Some(ActionSpec::OpenUrl { url })
                }
                "set" => {
                    let target = args
                        .first()
                        .and_then(|a| a.as_state_path(self.limits.max_path_depth))?;
                    let value = args
                        .get(1)
                        .map(|a| self.eval_value(a, locals, depth + 1))
                        .unwrap_or(Value::Null);
                    Some(ActionSpec::Set { target, value })
                }
                "reset" => {
                    let mut targets = Vec::new();
                    for a in args {
                        if let Some(path) = a.as_state_path(self.limits.max_path_depth) {
                            targets.push(path);
                        }
                    }
                    Some(ActionSpec::Reset { targets })
                }
                "calltool" => {
                    let tool = args
                        .first()
                        .map(|a| self.eval_value(a, locals, depth + 1).to_display_string())
                        .unwrap_or_default();
                    let tool_args = args
                        .get(1)
                        .map(|a| self.eval_value(a, locals, depth + 1))
                        .unwrap_or_else(|| Value::Object(BTreeMap::new()));
                    Some(ActionSpec::CallTool {
                        tool,
                        args: tool_args,
                    })
                }
                "run" => {
                    let target = match args.first() {
                        Some(Expr::Ident(sym)) => sym.clone(),
                        Some(other) => self
                            .eval_value(other, locals, depth + 1)
                            .to_display_string(),
                        None => return None,
                    };
                    Some(ActionSpec::Run { target })
                }
                _ => None,
            },
            _ => None,
        }
    }

    fn eval_value(&mut self, expr: &Expr, locals: &BTreeMap<String, Value>, depth: usize) -> Value {
        if self.hit_memory_limit || !self.tick_step() || !self.check_depth(depth) {
            return Value::Null;
        }
        match expr {
            Expr::Null | Expr::Pending => Value::Null,
            Expr::Bool(b) => Value::Bool(*b),
            Expr::Number(n) => Value::Number(*n),
            Expr::String(s) => {
                if !self.charge_scalar(s.len()) {
                    return Value::Null;
                }
                Value::String(s.clone())
            }
            Expr::State(name) => {
                if name == "index"
                    && let Some(idx) = locals.get("index")
                {
                    return idx.clone();
                }
                let Some(vref) = self.store.get_var_ref(name) else {
                    return Value::Null;
                };
                let (nodes, bytes) = vref.estimated_stats();
                self.value_nodes = self.value_nodes.saturating_add(nodes);
                self.value_bytes = self.value_bytes.saturating_add(bytes);
                if self.value_nodes > self.limits.max_value_nodes
                    || self.value_bytes > self.limits.max_value_bytes
                {
                    self.record_memory_limit();
                    return Value::Null;
                }
                vref.clone()
            }
            Expr::Ident(sym) => {
                if let Some(v) = locals.get(sym) {
                    if !self.charge_value(v) {
                        return Value::Null;
                    }
                    return v.clone();
                }
                if let Some(q) = self.queries.get(sym) {
                    let (nodes, bytes) = q.result.estimated_stats();
                    self.value_nodes = self.value_nodes.saturating_add(nodes);
                    self.value_bytes = self.value_bytes.saturating_add(bytes);
                    if self.value_nodes > self.limits.max_value_nodes
                        || self.value_bytes > self.limits.max_value_bytes
                    {
                        self.record_memory_limit();
                        return Value::Null;
                    }
                    return q.result.clone();
                }
                if self.colors.get(sym) == Some(&VisitColor::Gray) {
                    self.record_cycle(sym);
                    return Value::Null;
                }
                let Some(target) = self.symbols.get(sym).cloned() else {
                    if !self.incomplete {
                        self.diagnostics.push(Diagnostic::error(
                            DiagnosticKind::UndefinedRef(sym.clone()),
                            None,
                            format!("undefined reference '{sym}'"),
                        ));
                    }
                    return Value::Null;
                };
                self.colors.insert(sym.clone(), VisitColor::Gray);
                self.active_stack.push(sym.clone());
                let val = self.eval_value(&target, locals, depth + 1);
                self.active_stack.pop();
                self.colors.insert(sym.clone(), VisitColor::Black);
                val
            }
            Expr::Array(items) => {
                let mut out = Vec::with_capacity(items.len().min(self.limits.max_collection_len));
                for item in items.iter().take(self.limits.max_collection_len) {
                    if self.hit_step_limit || self.hit_memory_limit {
                        break;
                    }
                    let elem = self.eval_value(item, locals, depth + 1);
                    if !self.charge_scalar(0) {
                        break;
                    }
                    out.push(elem);
                }
                Value::Array(out)
            }
            Expr::Object(entries) => {
                let mut out = BTreeMap::new();
                for (k, v) in entries.iter().take(self.limits.max_collection_len) {
                    if self.hit_step_limit || self.hit_memory_limit {
                        break;
                    }
                    let val = self.eval_value(v, locals, depth + 1);
                    if !self.charge_scalar(k.len()) {
                        break;
                    }
                    out.insert(k.clone(), val);
                }
                Value::Object(out)
            }
            Expr::Member { object, field } => {
                let base = self.eval_value(object, locals, depth + 1);
                base.get_field(field)
            }
            Expr::Index { object, index } => {
                let base = self.eval_value(object, locals, depth + 1);
                let idx = self.eval_value(index, locals, depth + 1);
                base.get_index(&idx)
            }
            Expr::Ternary {
                cond,
                then_branch,
                else_branch,
            } => {
                let c = self.eval_value(cond, locals, depth + 1);
                if c.is_truthy() {
                    self.eval_value(then_branch, locals, depth + 1)
                } else {
                    self.eval_value(else_branch, locals, depth + 1)
                }
            }
            Expr::Builtin { name, args } => self.eval_builtin_value(name, args, locals, depth),
            Expr::Component { .. } => Value::Null,
        }
    }

    fn eval_builtin_value(
        &mut self,
        name: &str,
        args: &[Expr],
        locals: &BTreeMap<String, Value>,
        depth: usize,
    ) -> Value {
        let lower = name.to_ascii_lowercase();
        match lower.as_str() {
            "if" => {
                let cond = args
                    .first()
                    .map(|a| self.eval_value(a, locals, depth + 1))
                    .unwrap_or(Value::Null);
                if cond.is_truthy() {
                    args.get(1)
                        .map(|a| self.eval_value(a, locals, depth + 1))
                        .unwrap_or(Value::Null)
                } else {
                    args.get(2)
                        .map(|a| self.eval_value(a, locals, depth + 1))
                        .unwrap_or(Value::Null)
                }
            }
            "and" => {
                for a in args {
                    if !self.eval_value(a, locals, depth + 1).is_truthy() {
                        return Value::Bool(false);
                    }
                }
                Value::Bool(true)
            }
            "or" => {
                for a in args {
                    if self.eval_value(a, locals, depth + 1).is_truthy() {
                        return Value::Bool(true);
                    }
                }
                Value::Bool(false)
            }
            "map" | "each" => {
                let Some(list_expr) = args.first() else {
                    return Value::Array(Vec::new());
                };
                let Value::Array(items) = self.eval_value(list_expr, locals, depth + 1) else {
                    return Value::Array(Vec::new());
                };
                let key_or_var = args
                    .get(1)
                    .map(|e| self.eval_value(e, locals, depth + 1))
                    .and_then(|v| v.as_str().map(str::to_string))
                    .unwrap_or_default();
                if items.len() > self.limits.max_collection_len {
                    self.diagnostics.push(Diagnostic::warning(
                        DiagnosticKind::CollectionLimit,
                        None,
                        format!(
                            "@{name} iteration capped at {} items",
                            self.limits.max_collection_len
                        ),
                    ));
                }
                let mut out = Vec::new();
                if let Some(template) = args.get(2) {
                    for (i, item) in items
                        .into_iter()
                        .take(self.limits.max_collection_len)
                        .enumerate()
                    {
                        if self.hit_step_limit || self.hit_memory_limit {
                            break;
                        }
                        let mut child_locals = locals.clone();
                        child_locals.insert(key_or_var.clone(), item);
                        child_locals.insert("index".to_string(), Value::Number(i as f64));
                        out.push(self.eval_value(template, &child_locals, depth + 1));
                    }
                } else {
                    for item in items.into_iter().take(self.limits.max_collection_len) {
                        out.push(item.get_field(&key_or_var));
                    }
                }
                Value::Array(out)
            }
            _ => {
                if !is_known_builtin(name) {
                    if !self.incomplete {
                        self.diagnostics.push(Diagnostic::error(
                            DiagnosticKind::UnknownBuiltin(name.to_string()),
                            None,
                            format!("unknown builtin '@{name}'"),
                        ));
                    }
                    return Value::Null;
                }
                let eval_args: Vec<Value> = args
                    .iter()
                    .take(self.limits.max_collection_len)
                    .map(|a| self.eval_value(a, locals, depth + 1))
                    .collect();
                let res = eval_pure_builtin(name, &eval_args, self.limits, &mut self.diagnostics)
                    .unwrap_or(Value::Null);
                if !self.charge_value(&res) {
                    return Value::Null;
                }
                res
            }
        }
    }
}

fn is_action_expr(expr: &Expr) -> bool {
    match expr {
        Expr::Component { name, .. } => name == "Action",
        Expr::Builtin { name, .. } => is_action_builtin(name),
        _ => false,
    }
}

fn schema_accepts_reactive(schema: &PropSchema) -> bool {
    match schema {
        PropSchema::Reactive(_) => true,
        PropSchema::Union(parts) => parts.iter().any(schema_accepts_reactive),
        _ => false,
    }
}

fn schema_accepts_nodes(schema: &PropSchema) -> bool {
    match schema {
        PropSchema::Node | PropSchema::NodeList => true,
        PropSchema::Array(inner) => schema_accepts_nodes(inner),
        PropSchema::Union(parts) => parts.iter().any(schema_accepts_nodes),
        _ => false,
    }
}
