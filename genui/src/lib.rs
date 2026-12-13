//! `weft-genui`: Pure-Rust streaming generative UI DSL, schema registry, reactive store,
//! prompt compiler, bounded form validation, and neutral JSON surface interop.
//!
//! All untrusted inputs (streaming DSL chunks, form regex patterns, and JSON surface frames)
//! are bounded before allocation under `#![forbid(unsafe_code)]`.

#![forbid(unsafe_code)]

pub mod ast;
pub mod builtins;
pub mod eval;
pub mod lexer;
pub mod library;
pub mod nfa;
pub mod parser;
pub mod prompt;
pub mod schema;
pub mod serialize;
pub mod store;
pub mod stream;
pub mod validate;
pub mod wire;

pub use ast::{
    Diagnostic, DiagnosticKind, DiagnosticSeverity, Document, Expr, MAX_COLLECTION_LEN, MAX_DEPTH,
    MAX_EVAL_STEPS, MAX_EVAL_VALUE_BYTES, MAX_EVAL_VALUE_NODES, MAX_NODES, MAX_PATH_DEPTH,
    MAX_SOURCE_BYTES, MAX_STATEMENTS, MAX_STORE_BYTES, MAX_STORE_VARS, MAX_STRING_BYTES,
    ParserLimits, Span, StatePath, Statement, StatementTarget,
};
pub use builtins::{
    ActionError, ActionSpec, GenUiEvent, NoopToolProvider, ToolProvider, safe_open_url,
};
pub use eval::{
    MutationBinding, PropValue, QueryBinding, UiNode, UiNodeKind, UiTree, evaluate,
    evaluate_with_tools, execute_action,
};
pub use library::{GenUiLibrary, LibraryBuilder, chat_library, standard_library};
pub use nfa::{
    MAX_COMPILE_STEPS, MAX_INPUT_CHARS, MAX_PATTERN_BYTES, MAX_PATTERN_STATES, NfaError, Pattern,
};
pub use parser::{parse_document, parse_partial_document};
pub use prompt::{PromptOptions, ToolSchema, compile_system_prompt};
pub use schema::{ComponentCategory, ComponentSchema, PropDef, PropSchema, validate_tree};
pub use serialize::{format_document, format_expr};
pub use store::{StateStore, Value};
pub use stream::GenUiStream;
pub use validate::{
    FieldError, FieldRules, ValidationErrorKind, ValidationRule, is_valid_email, is_valid_http_url,
    validate_field, validate_form,
};
pub use wire::{
    MAX_SURFACE_PROP_BYTES, MAX_WIRE_BYTES, MAX_WIRE_SURFACES, SurfaceActionEvent, WireComponent,
    WireError, WireMessage, WireSession, WireTemplate, decode_line,
};
