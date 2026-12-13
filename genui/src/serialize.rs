//! Deterministic canonical formatter for generative UI DSL documents.

use std::fmt::Write;

use crate::ast::{Document, Expr, StatementTarget};
use crate::store::format_plain_number;

/// Formats a parsed [`Document`] back into canonical line-oriented `.genui` source text.
pub fn format_document(doc: &Document) -> String {
    let mut out = String::new();
    for (i, stmt) in doc.statements.iter().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        match &stmt.target {
            StatementTarget::Ident(name) => {
                out.push_str(name);
            }
            StatementTarget::State(name) => {
                out.push('$');
                out.push_str(name);
            }
        }
        out.push_str(" = ");
        format_expr(&stmt.expr, &mut out);
    }
    out
}

/// Formats a single [`Expr`] into canonical DSL syntax.
pub fn format_expr(expr: &Expr, out: &mut String) {
    match expr {
        Expr::Null | Expr::Pending => out.push_str("null"),
        Expr::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Expr::Number(n) => {
            if n.is_finite() {
                out.push_str(&format_plain_number(*n));
            } else {
                out.push_str("null");
            }
        }
        Expr::String(s) => write_escaped_string(s, out),
        Expr::Ident(name) => out.push_str(name),
        Expr::State(name) => {
            out.push('$');
            out.push_str(name);
        }
        Expr::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                format_expr(item, out);
            }
            out.push(']');
        }
        Expr::Object(entries) => {
            out.push('{');
            if !entries.is_empty() {
                out.push(' ');
            }
            for (i, (k, v)) in entries.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                if is_bare_key(k) {
                    out.push_str(k);
                } else {
                    write_escaped_string(k, out);
                }
                out.push_str(": ");
                format_expr(v, out);
            }
            if !entries.is_empty() {
                out.push(' ');
            }
            out.push('}');
        }
        Expr::Component { name, args } => {
            out.push_str(name);
            out.push('(');
            for (i, arg) in args.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                format_expr(arg, out);
            }
            out.push(')');
        }
        Expr::Builtin { name, args } => {
            out.push('@');
            out.push_str(name);
            out.push('(');
            for (i, arg) in args.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                format_expr(arg, out);
            }
            out.push(')');
        }
        Expr::Member { object, field } => {
            format_postfix_base(object, out);
            out.push('.');
            out.push_str(field);
        }
        Expr::Index { object, index } => {
            format_postfix_base(object, out);
            out.push('[');
            format_expr(index, out);
            out.push(']');
        }
        Expr::Ternary {
            cond,
            then_branch,
            else_branch,
        } => {
            let wrap_cond = matches!(cond.as_ref(), Expr::Ternary { .. });
            if wrap_cond {
                out.push('(');
            }
            format_expr(cond, out);
            if wrap_cond {
                out.push(')');
            }
            out.push_str(" ? ");
            format_expr(then_branch, out);
            out.push_str(" : ");
            format_expr(else_branch, out);
        }
    }
}

fn format_postfix_base(expr: &Expr, out: &mut String) {
    if matches!(expr, Expr::Ternary { .. }) {
        out.push('(');
        format_expr(expr, out);
        out.push(')');
    } else {
        format_expr(expr, out);
    }
}

fn is_bare_key(s: &str) -> bool {
    let mut bytes = s.bytes();
    let Some(first) = bytes.next() else {
        return false;
    };
    if !(first.is_ascii_alphabetic() || first == b'_') {
        return false;
    }
    bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn write_escaped_string(s: &str, out: &mut String) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{0008}' => out.push_str("\\b"),
            '\u{000C}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}
