//! Pure-Rust form field validation returning typed [`ValidationErrorKind`] variants.
//!
//! Emits structured error kinds rather than hardcoded English UI prose so callers can localize
//! validation messages cleanly.

use std::collections::BTreeMap;

use crate::nfa::{MAX_INPUT_CHARS, NfaError, Pattern};
use crate::store::Value;

/// Declarative validation rule attached to a form field.
#[derive(Clone, Debug, PartialEq)]
pub enum ValidationRule {
    /// Rejects `Null`, blank strings, empty arrays, and `Bool(false)`.
    Required,
    /// Structural ASCII email address validation.
    Email,
    /// Strict `http://` or `https://` URL validation.
    Url,
    /// Numeric minimum bound (inclusive).
    Min(f64),
    /// Numeric maximum bound (inclusive).
    Max(f64),
    /// Minimum string char count or array length.
    MinLen(usize),
    /// Maximum string char count or array length.
    MaxLen(usize),
    /// Linear-time bounded Thompson NFA regex match.
    Pattern(String),
}

/// Set of validation rules and optional custom error message overrides for one field.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FieldRules {
    /// Ordered list of active validation rules.
    pub rules: Vec<ValidationRule>,
    /// Optional caller-supplied error messages keyed by rule name (`"required"`, `"email"`, ...).
    pub custom_messages: BTreeMap<String, String>,
}

impl FieldRules {
    /// Creates an empty rule set.
    pub fn new() -> Self {
        Self::default()
    }

    /// Parses a DSL rule object (e.g. `{ required: true, email: true, max_len: 120 }`) into
    /// [`FieldRules`].
    ///
    /// Also accepts `{ value: ..., message: "..." }` wrappers per rule and an optional sibling
    /// `messages: { rule_name: "..." }` map.
    pub fn from_value(val: &Value) -> Self {
        let mut out = Self::default();
        let Some(map) = val.as_object() else {
            return out;
        };

        if let Some(msgs) = map.get("messages").and_then(Value::as_object) {
            for (k, v) in msgs {
                if let Some(s) = v.as_str() {
                    out.custom_messages.insert(k.clone(), s.to_string());
                }
            }
        }

        let unpack = |entry: &Value, key: &str, msgs: &mut BTreeMap<String, String>| -> Value {
            if let Some(obj) = entry.as_object()
                && obj.contains_key("value")
            {
                if let Some(m) = obj.get("message").and_then(Value::as_str) {
                    msgs.insert(key.to_string(), m.to_string());
                }
                return obj.get("value").cloned().unwrap_or(Value::Null);
            }
            entry.clone()
        };

        for (key, raw) in map {
            if key == "messages" {
                continue;
            }
            let v = unpack(raw, key, &mut out.custom_messages);
            match key.as_str() {
                "required" if v.as_bool() == Some(true) => out.rules.push(ValidationRule::Required),
                "email" if v.as_bool() == Some(true) => out.rules.push(ValidationRule::Email),
                "url" if v.as_bool() == Some(true) => out.rules.push(ValidationRule::Url),
                "min" => {
                    if let Some(n) = v.as_f64()
                        && n.is_finite()
                    {
                        out.rules.push(ValidationRule::Min(n));
                    }
                }
                "max" => {
                    if let Some(n) = v.as_f64()
                        && n.is_finite()
                    {
                        out.rules.push(ValidationRule::Max(n));
                    }
                }
                "min_len" | "minLength" => {
                    if let Some(n) = v.as_f64()
                        && n.is_finite()
                        && n >= 0.0
                    {
                        out.rules.push(ValidationRule::MinLen(n as usize));
                    }
                }
                "max_len" | "maxLength" => {
                    if let Some(n) = v.as_f64()
                        && n.is_finite()
                        && n >= 0.0
                    {
                        out.rules.push(ValidationRule::MaxLen(n as usize));
                    }
                }
                "pattern" => {
                    if let Some(p) = v.as_str() {
                        out.rules.push(ValidationRule::Pattern(p.to_string()));
                    }
                }
                _ => {}
            }
        }
        out
    }

    /// Appends a rule to this rule set.
    pub fn push(&mut self, rule: ValidationRule) {
        self.rules.push(rule);
    }
}

/// Typed validation failure category (zero hardcoded English prose).
#[derive(Clone, Debug, PartialEq)]
pub enum ValidationErrorKind {
    /// Required value was missing, blank, empty, or `false`.
    Required,
    /// Value was not a valid email address.
    InvalidEmail,
    /// Value was not a valid `http://` or `https://` URL.
    InvalidUrl,
    /// Value could not be parsed as a finite number for `min`/`max`.
    NotANumber,
    /// Numeric value fell below `min`.
    BelowMin {
        /// Minimum allowed value.
        min: f64,
        /// Observed numeric value.
        actual: f64,
    },
    /// Numeric value exceeded `max`.
    AboveMax {
        /// Maximum allowed value.
        max: f64,
        /// Observed numeric value.
        actual: f64,
    },
    /// String char count or array length was below `min_len`.
    TooShort {
        /// Minimum allowed length.
        min_len: usize,
        /// Observed length.
        actual: usize,
    },
    /// String char count or array length exceeded `max_len`.
    TooLong {
        /// Maximum allowed length.
        max_len: usize,
        /// Observed length.
        actual: usize,
    },
    /// String did not match the compiled NFA pattern.
    PatternMismatch {
        /// Original pattern source.
        pattern: String,
    },
    /// Pattern syntax was invalid, unsupported, or exceeded NFA bounds.
    InvalidPattern {
        /// Original pattern source.
        pattern: String,
    },
    /// Input exceeded [`MAX_INPUT_CHARS`] during pattern matching.
    InputTooLong {
        /// Maximum supported input characters.
        max_chars: usize,
    },
}

/// One validation error for a named form field.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldError {
    /// Form field name.
    pub field: String,
    /// Typed failure category.
    pub kind: ValidationErrorKind,
    /// Optional override message from the DSL rule object.
    pub custom_message: Option<String>,
}

/// Validates a single field value against `rules`.
pub fn validate_field(field: &str, value: &Value, rules: &FieldRules) -> Vec<FieldError> {
    let mut errors = Vec::new();
    for rule in &rules.rules {
        match rule {
            ValidationRule::Required => {
                if is_missing_for_required(value) {
                    errors.push(FieldError {
                        field: field.to_string(),
                        kind: ValidationErrorKind::Required,
                        custom_message: rules.custom_messages.get("required").cloned(),
                    });
                }
            }
            ValidationRule::Email => {
                if let Some(s) = non_empty_str(value)
                    && !is_valid_email(s)
                {
                    errors.push(FieldError {
                        field: field.to_string(),
                        kind: ValidationErrorKind::InvalidEmail,
                        custom_message: rules.custom_messages.get("email").cloned(),
                    });
                }
            }
            ValidationRule::Url => {
                if let Some(s) = non_empty_str(value)
                    && !is_valid_http_url(s)
                {
                    errors.push(FieldError {
                        field: field.to_string(),
                        kind: ValidationErrorKind::InvalidUrl,
                        custom_message: rules.custom_messages.get("url").cloned(),
                    });
                }
            }
            ValidationRule::Min(min) => {
                if is_absent_for_optional(value) {
                    continue;
                }
                match parse_numeric(value) {
                    Some(actual) if actual < *min => {
                        errors.push(FieldError {
                            field: field.to_string(),
                            kind: ValidationErrorKind::BelowMin { min: *min, actual },
                            custom_message: rules.custom_messages.get("min").cloned(),
                        });
                    }
                    None => {
                        errors.push(FieldError {
                            field: field.to_string(),
                            kind: ValidationErrorKind::NotANumber,
                            custom_message: rules.custom_messages.get("min").cloned(),
                        });
                    }
                    _ => {}
                }
            }
            ValidationRule::Max(max) => {
                if is_absent_for_optional(value) {
                    continue;
                }
                match parse_numeric(value) {
                    Some(actual) if actual > *max => {
                        errors.push(FieldError {
                            field: field.to_string(),
                            kind: ValidationErrorKind::AboveMax { max: *max, actual },
                            custom_message: rules.custom_messages.get("max").cloned(),
                        });
                    }
                    None => {
                        errors.push(FieldError {
                            field: field.to_string(),
                            kind: ValidationErrorKind::NotANumber,
                            custom_message: rules.custom_messages.get("max").cloned(),
                        });
                    }
                    _ => {}
                }
            }
            ValidationRule::MinLen(min_len) => {
                if let Some(actual) = value_len(value)
                    && actual < *min_len
                {
                    errors.push(FieldError {
                        field: field.to_string(),
                        kind: ValidationErrorKind::TooShort {
                            min_len: *min_len,
                            actual,
                        },
                        custom_message: rules
                            .custom_messages
                            .get("min_len")
                            .or_else(|| rules.custom_messages.get("minLength"))
                            .cloned(),
                    });
                }
            }
            ValidationRule::MaxLen(max_len) => {
                if let Some(actual) = value_len(value)
                    && actual > *max_len
                {
                    errors.push(FieldError {
                        field: field.to_string(),
                        kind: ValidationErrorKind::TooLong {
                            max_len: *max_len,
                            actual,
                        },
                        custom_message: rules
                            .custom_messages
                            .get("max_len")
                            .or_else(|| rules.custom_messages.get("maxLength"))
                            .cloned(),
                    });
                }
            }
            ValidationRule::Pattern(pat) => {
                if let Some(s) = non_empty_str(value) {
                    match Pattern::compile(pat) {
                        Ok(compiled) => match compiled.try_is_match(s) {
                            Ok(true) => {}
                            Ok(false) => {
                                errors.push(FieldError {
                                    field: field.to_string(),
                                    kind: ValidationErrorKind::PatternMismatch {
                                        pattern: pat.clone(),
                                    },
                                    custom_message: rules.custom_messages.get("pattern").cloned(),
                                });
                            }
                            Err(NfaError::InputTooLong) => {
                                errors.push(FieldError {
                                    field: field.to_string(),
                                    kind: ValidationErrorKind::InputTooLong {
                                        max_chars: MAX_INPUT_CHARS,
                                    },
                                    custom_message: rules.custom_messages.get("pattern").cloned(),
                                });
                            }
                            Err(_) => {
                                errors.push(FieldError {
                                    field: field.to_string(),
                                    kind: ValidationErrorKind::InvalidPattern {
                                        pattern: pat.clone(),
                                    },
                                    custom_message: rules.custom_messages.get("pattern").cloned(),
                                });
                            }
                        },
                        Err(_) => {
                            errors.push(FieldError {
                                field: field.to_string(),
                                kind: ValidationErrorKind::InvalidPattern {
                                    pattern: pat.clone(),
                                },
                                custom_message: rules.custom_messages.get("pattern").cloned(),
                            });
                        }
                    }
                }
            }
        }
    }
    errors
}

/// Validates every field declared in `schema` against the corresponding entry in `values`.
pub fn validate_form(
    values: &BTreeMap<String, Value>,
    schema: &BTreeMap<String, FieldRules>,
) -> Vec<FieldError> {
    let mut errors = Vec::new();
    for (field, rules) in schema {
        let val = values.get(field).unwrap_or(&Value::Null);
        errors.extend(validate_field(field, val, rules));
    }
    errors
}

fn is_missing_for_required(val: &Value) -> bool {
    match val {
        Value::Null => true,
        Value::Bool(b) => !*b,
        Value::String(s) => s.trim().is_empty(),
        Value::Array(a) => a.is_empty(),
        Value::Number(n) => !n.is_finite(),
        Value::Object(o) => o.is_empty(),
    }
}

fn is_absent_for_optional(val: &Value) -> bool {
    match val {
        Value::Null => true,
        Value::String(s) => s.is_empty(),
        _ => false,
    }
}

fn non_empty_str(val: &Value) -> Option<&str> {
    match val {
        Value::String(s) if !s.is_empty() => Some(s.as_str()),
        _ => None,
    }
}

fn parse_numeric(val: &Value) -> Option<f64> {
    match val {
        Value::Number(n) if n.is_finite() => Some(*n),
        Value::String(s) => s.trim().parse::<f64>().ok().filter(|n| n.is_finite()),
        _ => None,
    }
}

fn value_len(val: &Value) -> Option<usize> {
    match val {
        Value::String(s) => Some(s.chars().count()),
        Value::Array(a) => Some(a.len()),
        _ => None,
    }
}

/// Pure-Rust structural email check (zero regex dependencies).
pub fn is_valid_email(s: &str) -> bool {
    let len = s.len();
    if !(3..=254).contains(&len) || !s.is_ascii() {
        return false;
    }
    let Some((local, domain)) = s.split_once('@') else {
        return false;
    };
    if domain.contains('@') {
        return false;
    }
    if local.is_empty() || local.len() > 64 || domain.is_empty() || domain.len() > 253 {
        return false;
    }
    if local.starts_with('.') || local.ends_with('.') || local.contains("..") {
        return false;
    }
    if !local.bytes().all(is_email_local_byte) {
        return false;
    }
    if !domain.contains('.') {
        return false;
    }
    let mut last_label = "";
    for label in domain.split('.') {
        if label.is_empty() || label.len() > 63 {
            return false;
        }
        if label.starts_with('-') || label.ends_with('-') {
            return false;
        }
        if !label
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return false;
        }
        last_label = label;
    }
    last_label.len() >= 2 && last_label.bytes().all(|b| b.is_ascii_alphabetic())
}

fn is_email_local_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric()
        || matches!(
            b,
            b'.' | b'!'
                | b'#'
                | b'$'
                | b'%'
                | b'&'
                | b'\''
                | b'*'
                | b'+'
                | b'/'
                | b'='
                | b'?'
                | b'^'
                | b'_'
                | b'`'
                | b'{'
                | b'|'
                | b'}'
                | b'~'
                | b'-'
        )
}

/// Pure-Rust strict `http://` / `https://` URL validator for form inputs.
pub fn is_valid_http_url(s: &str) -> bool {
    if s.is_empty() || s.len() > 2048 {
        return false;
    }
    if s.bytes()
        .any(|b| b <= 0x20 || b == 0x7F || b.is_ascii_whitespace())
    {
        return false;
    }
    let rest = if let Some(r) = strip_prefix_ignore_ascii_case(s, "https://") {
        r
    } else if let Some(r) = strip_prefix_ignore_ascii_case(s, "http://") {
        r
    } else {
        return false;
    };
    let host_port = rest.split(&['/', '?', '#'][..]).next().unwrap_or("");
    if host_port.is_empty() {
        return false;
    }
    let host = if host_port.starts_with('[') {
        host_port
            .strip_prefix('[')
            .and_then(|r| r.split(']').next())
            .unwrap_or("")
    } else {
        host_port.split(':').next().unwrap_or("")
    };
    if host.is_empty() || host.starts_with('.') || host.ends_with('.') {
        return false;
    }
    host.eq_ignore_ascii_case("localhost") || host.contains('.')
}

fn strip_prefix_ignore_ascii_case<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    if s.len() < prefix.len() {
        return None;
    }
    let (head, tail) = s.split_at(prefix.len());
    if head.eq_ignore_ascii_case(prefix) {
        Some(tail)
    } else {
        None
    }
}
