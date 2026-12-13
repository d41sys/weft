//! Component prop schemas and `UiTree` schema validator.

use std::fmt;

use crate::ast::{Diagnostic, DiagnosticKind};
use crate::eval::{PropValue, UiNode, UiNodeKind, UiTree};
use crate::library::GenUiLibrary;
use crate::store::Value;

/// Type schema for a single positional component property.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PropSchema {
    /// UTF-8 string value.
    String,
    /// Finite numeric value.
    Number,
    /// Boolean value.
    Bool,
    /// Restricted set of allowed string literals.
    Enum(Vec<String>),
    /// Single child component node.
    Node,
    /// Array of child component nodes.
    NodeList,
    /// Interactive action (`@ToAssistant`, `@Set`, `Action([...])`, etc.).
    Action,
    /// Declarative form field validation rules object.
    Rules,
    /// Arbitrary key-value object.
    Object,
    /// Homogeneous array of values matching the inner schema.
    Array(Box<PropSchema>),
    /// Reactive `$binding` or literal matching the inner schema.
    Reactive(Box<PropSchema>),
    /// Disjunction accepting any of the listed schemas.
    Union(Vec<PropSchema>),
    /// Accepts any value or node.
    Any,
}

impl PropSchema {
    /// Convenience constructor for an enum prop schema from static string slices.
    pub fn enumeration(values: &[&str]) -> Self {
        Self::Enum(values.iter().map(|s| (*s).to_string()).collect())
    }

    /// Convenience constructor for `Array(inner)`.
    pub fn array(inner: PropSchema) -> Self {
        Self::Array(Box::new(inner))
    }

    /// Convenience constructor for `Reactive(inner)`.
    pub fn reactive(inner: PropSchema) -> Self {
        Self::Reactive(Box::new(inner))
    }

    /// Convenience constructor for `Union(variants)`.
    pub fn union(variants: Vec<PropSchema>) -> Self {
        Self::Union(variants)
    }

    /// Renders a compact schema type signature for LLM system prompts and diagnostics.
    pub fn format_signature(&self) -> String {
        match self {
            PropSchema::String => "str".to_string(),
            PropSchema::Number => "num".to_string(),
            PropSchema::Bool => "bool".to_string(),
            PropSchema::Enum(vals) => vals
                .iter()
                .map(|v| format!("\"{v}\""))
                .collect::<Vec<_>>()
                .join("|"),
            PropSchema::Node => "Node".to_string(),
            PropSchema::NodeList => "Node[]".to_string(),
            PropSchema::Action => "Action".to_string(),
            PropSchema::Rules => "Rules".to_string(),
            PropSchema::Object => "Object".to_string(),
            PropSchema::Array(inner) => format!("{}[]", inner.format_signature()),
            PropSchema::Reactive(inner) => format!("${}", inner.format_signature()),
            PropSchema::Union(parts) => parts
                .iter()
                .map(PropSchema::format_signature)
                .collect::<Vec<_>>()
                .join("|"),
            PropSchema::Any => "Any".to_string(),
        }
    }
}

impl fmt::Display for PropSchema {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.format_signature())
    }
}

/// Single positional property declaration on a [`ComponentSchema`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PropDef {
    /// Canonical prop name (used when materializing positional arguments into named props).
    pub name: String,
    /// Accepted prop value schema.
    pub schema: PropSchema,
    /// Whether omitting or passing `null` is a validation error.
    pub required: bool,
    /// Optional concise description for prompt generation.
    pub description: String,
}

impl PropDef {
    /// Declares a required positional property.
    pub fn required(name: impl Into<String>, schema: PropSchema) -> Self {
        Self {
            name: name.into(),
            schema,
            required: true,
            description: String::new(),
        }
    }

    /// Declares an optional positional property (skippable via `null` or omission).
    pub fn optional(name: impl Into<String>, schema: PropSchema) -> Self {
        Self {
            name: name.into(),
            schema,
            required: false,
            description: String::new(),
        }
    }

    /// Attaches a concise description to this property.
    pub fn with_description(mut self, desc: impl Into<String>) -> Self {
        self.description = desc.into();
        self
    }
}

/// Logical grouping for component catalog prompt generation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ComponentCategory {
    /// Layout containers, cards, tabs, modals, disclosures.
    Layout,
    /// Typography, badges, callouts, metrics, images, code blocks.
    Content,
    /// Lists, step indicators, and tables.
    ListAndTable,
    /// Form inputs, selectors, buttons, and follow-up strips.
    FormAndAction,
    /// Read-only data visualization adapters.
    Chart,
}

impl ComponentCategory {
    /// Short section title used in compiled LLM system prompts.
    pub const fn title(self) -> &'static str {
        match self {
            ComponentCategory::Layout => "Layout & Chrome",
            ComponentCategory::Content => "Content & Media",
            ComponentCategory::ListAndTable => "Lists, Steps & Tables",
            ComponentCategory::FormAndAction => "Forms & Actions",
            ComponentCategory::Chart => "Charts",
        }
    }
}

/// Schema definition of one registered UI component.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComponentSchema {
    /// PascalCase component identifier (e.g. `"Card"`, `"MetricIndicator"`).
    pub name: String,
    /// Catalog category for prompt grouping.
    pub category: ComponentCategory,
    /// Ordered positional property definitions.
    pub props: Vec<PropDef>,
    /// Concise developer/prompt description.
    pub description: String,
}

impl ComponentSchema {
    /// Creates a new component schema.
    pub fn new(
        name: impl Into<String>,
        category: ComponentCategory,
        props: Vec<PropDef>,
        description: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            category,
            props,
            description: description.into(),
        }
    }

    /// Formats a compact one-line signature for system prompt emission.
    pub fn format_signature(&self) -> String {
        let args = self
            .props
            .iter()
            .map(|p| {
                let opt = if p.required { "" } else { "?" };
                format!("{}{opt}: {}", p.name, p.schema.format_signature())
            })
            .collect::<Vec<_>>()
            .join(", ");
        format!("{}({args})", self.name)
    }
}

/// Validates a materialized [`UiTree`] against a [`GenUiLibrary`], returning structured
/// [`Diagnostic`]s for unknown components, missing required props, type mismatches, enum errors,
/// and excess positional arguments.
pub fn validate_tree(tree: &UiTree, library: &GenUiLibrary) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    if let Some(root) = &tree.root {
        validate_node(root, library, tree.incomplete, &mut diagnostics);
    }
    diagnostics
}

fn validate_node(
    node: &UiNode,
    library: &GenUiLibrary,
    incomplete: bool,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let UiNodeKind::Component {
        name,
        props,
        arg_count,
    } = &node.kind
    else {
        return;
    };

    let Some(schema) = library.get(name) else {
        if !incomplete {
            diagnostics.push(Diagnostic::error(
                DiagnosticKind::UnknownComponent(name.clone()),
                None,
                format!("unknown component '{name}'"),
            ));
        }
        return;
    };

    if *arg_count > schema.props.len() {
        diagnostics.push(Diagnostic::warning(
            DiagnosticKind::ExcessArgs {
                component: name.clone(),
                expected_max: schema.props.len(),
                found: *arg_count,
            },
            None,
            format!(
                "component '{name}' accepts at most {} arguments, got {}",
                schema.props.len(),
                *arg_count
            ),
        ));
    }

    for def in &schema.props {
        let Some(val) = props.get(&def.name) else {
            if def.required && !incomplete {
                diagnostics.push(Diagnostic::error(
                    DiagnosticKind::MissingRequiredProp {
                        component: name.clone(),
                        prop: def.name.clone(),
                    },
                    None,
                    format!("component '{name}' missing required prop '{}'", def.name),
                ));
            }
            continue;
        };

        if matches!(val, PropValue::Value(Value::Null)) {
            if def.required && !incomplete {
                diagnostics.push(Diagnostic::error(
                    DiagnosticKind::MissingRequiredProp {
                        component: name.clone(),
                        prop: def.name.clone(),
                    },
                    None,
                    format!("component '{name}' required prop '{}' is null", def.name),
                ));
            }
            continue;
        }

        validate_prop_value(name, def, val, library, incomplete, diagnostics);
    }
}

fn validate_prop_value(
    component: &str,
    def: &PropDef,
    val: &PropValue,
    library: &GenUiLibrary,
    incomplete: bool,
    diagnostics: &mut Vec<Diagnostic>,
) {
    // Recurse into child nodes regardless of schema check result so inner errors surface too.
    match val {
        PropValue::Node(child) => validate_node(child, library, incomplete, diagnostics),
        PropValue::NodeList(children) => {
            for child in children {
                validate_node(child, library, incomplete, diagnostics);
            }
        }
        _ => {}
    }

    if !matches_schema(val, &def.schema) {
        if let PropSchema::Enum(allowed) = &def.schema
            && let Some(s) = extract_str(val)
        {
            diagnostics.push(Diagnostic::error(
                DiagnosticKind::InvalidEnumValue {
                    component: component.to_string(),
                    prop: def.name.clone(),
                    value: s.to_string(),
                    allowed: allowed.clone(),
                },
                None,
                format!(
                    "component '{component}' prop '{}' got invalid enum value '{s}'",
                    def.name
                ),
            ));
            return;
        }
        diagnostics.push(Diagnostic::error(
            DiagnosticKind::TypeMismatch {
                component: component.to_string(),
                prop: def.name.clone(),
                expected: def.schema.format_signature(),
                found: val.type_name().to_string(),
            },
            None,
            format!(
                "component '{component}' prop '{}' expected {}, found {}",
                def.name,
                def.schema.format_signature(),
                val.type_name()
            ),
        ));
    }
}

fn extract_str(val: &PropValue) -> Option<&str> {
    match val {
        PropValue::Value(Value::String(s))
        | PropValue::Binding {
            value: Value::String(s),
            ..
        } => Some(s.as_str()),
        _ => None,
    }
}

fn matches_schema(val: &PropValue, schema: &PropSchema) -> bool {
    match schema {
        PropSchema::Any => true,
        PropSchema::Reactive(inner) => match val {
            PropValue::Binding { value, .. } => {
                matches!(value, Value::Null) || matches_value_schema(value, inner)
            }
            other => matches_schema(other, inner),
        },
        PropSchema::Union(variants) => variants.iter().any(|v| matches_schema(val, v)),
        PropSchema::Node => matches!(val, PropValue::Node(_)),
        PropSchema::NodeList => match val {
            PropValue::NodeList(_) => true,
            PropValue::Value(Value::Array(a)) if a.is_empty() => true,
            _ => false,
        },
        PropSchema::Action => matches!(val, PropValue::Action(_)),
        PropSchema::Rules | PropSchema::Object => matches!(
            val,
            PropValue::Value(Value::Object(_))
                | PropValue::Binding {
                    value: Value::Object(_),
                    ..
                }
        ),
        PropSchema::String => matches!(
            val,
            PropValue::Value(Value::String(_))
                | PropValue::Binding {
                    value: Value::String(_),
                    ..
                }
        ),
        PropSchema::Number => match val {
            PropValue::Value(Value::Number(n)) => n.is_finite(),
            PropValue::Binding {
                value: Value::Number(n),
                ..
            } => n.is_finite(),
            _ => false,
        },
        PropSchema::Bool => matches!(
            val,
            PropValue::Value(Value::Bool(_))
                | PropValue::Binding {
                    value: Value::Bool(_),
                    ..
                }
        ),
        PropSchema::Enum(allowed) => {
            extract_str(val).is_some_and(|s| allowed.iter().any(|a| a == s))
        }
        PropSchema::Array(inner) => match val {
            PropValue::NodeList(_) => matches!(inner.as_ref(), PropSchema::Node | PropSchema::Any),
            PropValue::Value(Value::Array(items)) => {
                items.iter().all(|it| matches_value_schema(it, inner))
            }
            PropValue::Binding {
                value: Value::Array(items),
                ..
            } => items.iter().all(|it| matches_value_schema(it, inner)),
            _ => false,
        },
    }
}

fn matches_value_schema(val: &Value, schema: &PropSchema) -> bool {
    match schema {
        PropSchema::Any => true,
        PropSchema::String => matches!(val, Value::String(_)),
        PropSchema::Number => matches!(val, Value::Number(n) if n.is_finite()),
        PropSchema::Bool => matches!(val, Value::Bool(_)),
        PropSchema::Enum(allowed) => val.as_str().is_some_and(|s| allowed.iter().any(|a| a == s)),
        PropSchema::Object | PropSchema::Rules => matches!(val, Value::Object(_)),
        PropSchema::Array(inner) => match val {
            Value::Array(items) => items.iter().all(|it| matches_value_schema(it, inner)),
            _ => false,
        },
        PropSchema::Reactive(inner) => {
            matches!(val, Value::Null) || matches_value_schema(val, inner)
        }
        PropSchema::Union(variants) => variants.iter().any(|v| matches_value_schema(val, v)),
        PropSchema::Node | PropSchema::NodeList | PropSchema::Action => false,
    }
}
