//! Pure formatting/math/collection builtins, interactive action specs, and `safe_open_url`.

use std::collections::BTreeMap;

use crate::ast::{Diagnostic, DiagnosticKind, ParserLimits, StatePath};
use crate::store::{Value, format_plain_number};

const MIN_EPOCH_SECS: i64 = -62_135_596_800; // 0001-01-01T00:00:00Z
const MAX_EPOCH_SECS: i64 = 253_402_300_799; // 9999-12-31T23:59:59Z

const MONTH_SHORT: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// Interactive action attached to a UI component (materialized, not run during evaluation).
#[derive(Clone, Debug, PartialEq)]
pub enum ActionSpec {
    /// Sends a structured message back to the host assistant loop (`@ToAssistant`).
    ToAssistant {
        /// Prompt or message text.
        message: String,
        /// Optional structured context object.
        context: Option<Value>,
    },
    /// Requests opening an external URL (`@OpenUrl`), checked by [`safe_open_url`].
    OpenUrl {
        /// Target URL string.
        url: String,
    },
    /// Mutates a reactive state path (`@Set($path, value)`).
    Set {
        /// Destination reactive path.
        target: StatePath,
        /// Value to store.
        value: Value,
    },
    /// Resets listed reactive variables (or all variables when `targets` is empty) (`@Reset`).
    Reset {
        /// Paths to reset; empty resets all variables to declared defaults.
        targets: Vec<StatePath>,
    },
    /// Requests invoking a host tool (`@CallTool`).
    CallTool {
        /// Tool name.
        tool: String,
        /// Optional arguments object.
        args: Value,
    },
    /// Triggers a declared `Mutation(...)` or refreshes a `Query(...)` (`@Run`).
    Run {
        /// Declared query or mutation identifier.
        target: String,
    },
    /// Ordered pipeline of actions wrapped in `Action([...])`.
    Sequence(Vec<ActionSpec>),
}

/// Error returned when executing or validating an [`ActionSpec`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActionError {
    /// URL failed [`safe_open_url`] policy (disallowed scheme, control chars, or empty).
    UnsafeUrl(String),
    /// `@Run(target)` referenced a query/mutation identifier that does not exist.
    UnknownTarget(String),
    /// Host [`ToolProvider`] returned an error.
    ToolError(String),
}

/// Host event emitted when an [`ActionSpec`] executes in response to user interaction.
#[derive(Clone, Debug, PartialEq)]
pub enum GenUiEvent {
    /// Deliver message and current form values to the host assistant loop.
    ToAssistant {
        /// Message text.
        message: String,
        /// Optional action context.
        context: Option<Value>,
        /// Snapshot of current form field values at submission time.
        form_values: BTreeMap<String, Value>,
    },
    /// Open a validated URL (`http://`, `https://`, or `mailto:`).
    OpenUrl {
        /// Sanitized URL string.
        url: String,
    },
    /// Invoke a host tool through the host's approval/policy layer.
    CallTool {
        /// Tool identifier.
        tool: String,
        /// Tool argument payload.
        args: Value,
    },
    /// Reactive state variable was updated via `@Set`.
    StateChanged {
        /// Mutated state path.
        path: StatePath,
    },
    /// Reactive state was reset via `@Reset`.
    StateReset,
    /// Named `Query(...)` should be re-evaluated.
    QueryRefreshed {
        /// Query statement identifier.
        name: String,
    },
    /// Named `Mutation(...)` was invoked via `@Run`.
    MutationTriggered {
        /// Mutation statement identifier.
        name: String,
        /// Tool name backing the mutation.
        tool: String,
        /// Evaluated arguments payload.
        args: Value,
    },
}

/// Host integration trait for declarative `Query(...)` and `Mutation(...)` statements.
pub trait ToolProvider {
    /// Evaluates a read-only declarative `Query(tool, args)`.
    fn execute_query(&mut self, tool: &str, args: &Value) -> Result<Value, String>;

    /// Executes an imperative `Mutation(tool, args)` when triggered by `@Run`.
    fn execute_mutation(&mut self, tool: &str, args: &Value) -> Result<Value, String>;
}

/// Default no-op [`ToolProvider`] returning `Value::Null` for pure UI evaluation.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoopToolProvider;

impl ToolProvider for NoopToolProvider {
    fn execute_query(&mut self, _tool: &str, _args: &Value) -> Result<Value, String> {
        Ok(Value::Null)
    }

    fn execute_mutation(&mut self, _tool: &str, _args: &Value) -> Result<Value, String> {
        Ok(Value::Null)
    }
}

/// Validates a URL for `@OpenUrl` actions.
///
/// Rejects any Unicode control character (including `\r`, `\n`, `\t`, C0, DEL, and C1) BEFORE
/// trimming surrounding ASCII spaces, rejects protocol-relative `//`, and allows ONLY `http://`,
/// `https://`, and `mailto:` schemes (case-insensitive) with a non-empty body after the scheme.
pub fn safe_open_url(raw: &str) -> Result<String, ActionError> {
    if raw.chars().any(char::is_control) {
        return Err(ActionError::UnsafeUrl(raw.to_string()));
    }
    let trimmed = raw.trim_matches(' ');
    if trimmed.is_empty() {
        return Err(ActionError::UnsafeUrl(raw.to_string()));
    }
    if trimmed.starts_with("//") {
        return Err(ActionError::UnsafeUrl(raw.to_string()));
    }

    let allowed = [
        ("https://", 8usize),
        ("http://", 7usize),
        ("mailto:", 7usize),
    ];
    for (prefix, plen) in allowed {
        if trimmed.len() > plen
            && trimmed
                .get(..plen)
                .is_some_and(|head| head.eq_ignore_ascii_case(prefix))
        {
            let rest = &trimmed[plen..];
            if !rest.is_empty() && !rest.starts_with('/') {
                return Ok(trimmed.to_string());
            }
            return Err(ActionError::UnsafeUrl(raw.to_string()));
        }
    }
    Err(ActionError::UnsafeUrl(raw.to_string()))
}

/// Returns `true` if `name` (ASCII case-insensitive) is one of the 6 interactive action builtins.
pub fn is_action_builtin(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "toassistant" | "openurl" | "set" | "reset" | "calltool" | "run"
    )
}

/// Returns `true` if `name` (ASCII case-insensitive) is a recognized pure or action builtin.
pub fn is_known_builtin(name: &str) -> bool {
    is_action_builtin(name)
        || matches!(
            name.to_ascii_lowercase().as_str(),
            "percent"
                | "currency"
                | "number"
                | "date"
                | "concat"
                | "lower"
                | "upper"
                | "trim"
                | "join"
                | "if"
                | "coalesce"
                | "eq"
                | "ne"
                | "gt"
                | "gte"
                | "lt"
                | "lte"
                | "and"
                | "or"
                | "not"
                | "count"
                | "sum"
                | "min"
                | "max"
                | "avg"
                | "map"
                | "each"
                | "filter"
                | "sort"
                | "slice"
        )
}

/// Evaluates an eager pure builtin whose arguments have already been evaluated to [`Value`]s.
///
/// Lazy/scoped builtins (`@If`, `@And`, `@Or`, 3-arg `@Map`, `@Each`) are handled directly in
/// [`crate::eval`].
pub fn eval_pure_builtin(
    name: &str,
    args: &[Value],
    limits: ParserLimits,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<Value> {
    match name.to_ascii_lowercase().as_str() {
        "percent" => Some(builtin_percent(args)),
        "currency" => Some(builtin_currency(args, limits, diagnostics)),
        "number" => Some(builtin_number(args)),
        "date" => Some(builtin_date(args)),
        "concat" => Some(builtin_concat(args, limits, diagnostics)),
        "lower" => Some(builtin_case_or_trim(
            args,
            limits,
            "@Lower",
            |s| s.to_lowercase(),
            diagnostics,
        )),
        "upper" => Some(builtin_case_or_trim(
            args,
            limits,
            "@Upper",
            |s| s.to_uppercase(),
            diagnostics,
        )),
        "trim" => Some(builtin_case_or_trim(
            args,
            limits,
            "@Trim",
            |s| s.trim().to_string(),
            diagnostics,
        )),
        "join" => Some(builtin_join(args, limits, diagnostics)),
        "coalesce" => {
            for arg in args {
                if !matches!(arg, Value::Null) {
                    return Some(arg.clone());
                }
            }
            Some(Value::Null)
        }
        "eq" => {
            let a = args.first().unwrap_or(&Value::Null);
            let b = args.get(1).unwrap_or(&Value::Null);
            Some(Value::Bool(a.deep_eq(b)))
        }
        "ne" => {
            let a = args.first().unwrap_or(&Value::Null);
            let b = args.get(1).unwrap_or(&Value::Null);
            Some(Value::Bool(!a.deep_eq(b)))
        }
        "gt" => Some(Value::Bool(compare_ord(args, |o| o.is_gt()))),
        "gte" => Some(Value::Bool(compare_ord(args, |o| o.is_ge()))),
        "lt" => Some(Value::Bool(compare_ord(args, |o| o.is_lt()))),
        "lte" => Some(Value::Bool(compare_ord(args, |o| o.is_le()))),
        "not" => {
            let a = args.first().unwrap_or(&Value::Null);
            Some(Value::Bool(!a.is_truthy()))
        }
        "count" => Some(builtin_count(args)),
        "sum" => Some(builtin_sum(args, limits)),
        "min" => Some(builtin_min(args, limits)),
        "max" => Some(builtin_max(args, limits)),
        "avg" => Some(builtin_avg(args, limits)),
        "filter" => Some(builtin_filter(args, limits, diagnostics)),
        "sort" => Some(builtin_sort(args, limits, diagnostics)),
        "slice" => Some(builtin_slice(args, limits)),
        _ => None,
    }
}

fn builtin_percent(args: &[Value]) -> Value {
    let Some(val) = args.first().and_then(Value::as_f64) else {
        return Value::String("—".to_string());
    };
    if !val.is_finite() {
        return Value::String("—".to_string());
    }
    let (pct, decimals) = if args.len() >= 2 && !matches!(args.get(1), Some(Value::Null)) {
        let total = args.get(1).and_then(Value::as_f64).unwrap_or(0.0);
        let dec = args
            .get(2)
            .and_then(Value::as_f64)
            .filter(|d| d.is_finite() && *d >= 0.0)
            .map(|d| (d as usize).min(6))
            .unwrap_or(0);
        if total == 0.0 || !total.is_finite() {
            return Value::String("0%".to_string());
        }
        ((val / total) * 100.0, dec)
    } else {
        let dec = args
            .get(2)
            .and_then(Value::as_f64)
            .filter(|d| d.is_finite() && *d >= 0.0)
            .map(|d| (d as usize).min(6))
            .unwrap_or(0);
        (val * 100.0, dec)
    };
    if !pct.is_finite() {
        return Value::String("—".to_string());
    }
    Value::String(format!("{pct:.decimals$}%"))
}

fn cap_string(
    s: String,
    limits: ParserLimits,
    label: &str,
    diagnostics: &mut Vec<Diagnostic>,
) -> Value {
    if s.len() > limits.max_string_bytes {
        let cut = s.floor_char_boundary(limits.max_string_bytes);
        diagnostics.push(Diagnostic::error(
            DiagnosticKind::StringLimit,
            None,
            format!(
                "{label} output exceeded limit of {} bytes",
                limits.max_string_bytes
            ),
        ));
        Value::String(s[..cut].to_string())
    } else {
        Value::String(s)
    }
}

fn builtin_case_or_trim(
    args: &[Value],
    limits: ParserLimits,
    label: &str,
    transform: impl FnOnce(&str) -> String,
    diagnostics: &mut Vec<Diagnostic>,
) -> Value {
    let Some(first) = args.first() else {
        return Value::String(String::new());
    };
    let (raw, truncated) = first.to_display_string_bounded(limits.max_string_bytes);
    if truncated {
        diagnostics.push(Diagnostic::error(
            DiagnosticKind::StringLimit,
            None,
            format!(
                "{label} input exceeded limit of {} bytes",
                limits.max_string_bytes
            ),
        ));
    }
    let transformed = transform(&raw);
    cap_string(transformed, limits, label, diagnostics)
}

fn builtin_currency(
    args: &[Value],
    limits: ParserLimits,
    diagnostics: &mut Vec<Diagnostic>,
) -> Value {
    let Some(amount) = args.first().and_then(Value::as_f64) else {
        return Value::String("—".to_string());
    };
    if !amount.is_finite() {
        return Value::String("—".to_string());
    }
    let code = args
        .get(1)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .unwrap_or("USD");
    let default_dec = if code.eq_ignore_ascii_case("JPY") {
        0
    } else {
        2
    };
    let decimals = args
        .get(2)
        .and_then(Value::as_f64)
        .filter(|d| d.is_finite() && *d >= 0.0)
        .map(|d| (d as usize).min(6))
        .unwrap_or(default_dec);

    let negative = amount < 0.0;
    let abs_fmt = format_grouped_number(amount.abs(), Some(decimals));
    let sign = if negative { "-" } else { "" };

    let rendered = match code.to_ascii_uppercase().as_str() {
        "USD" => format!("{sign}${abs_fmt}"),
        "EUR" => format!("{sign}€{abs_fmt}"),
        "GBP" => format!("{sign}£{abs_fmt}"),
        "JPY" | "CNY" => format!("{sign}¥{abs_fmt}"),
        other => format!("{sign}{other} {abs_fmt}"),
    };
    cap_string(rendered, limits, "@Currency", diagnostics)
}

fn builtin_number(args: &[Value]) -> Value {
    let Some(val) = args.first().and_then(Value::as_f64) else {
        return Value::String("—".to_string());
    };
    if !val.is_finite() {
        return Value::String("—".to_string());
    }
    let decimals = args
        .get(1)
        .and_then(Value::as_f64)
        .filter(|d| d.is_finite() && *d >= 0.0)
        .map(|d| (d as usize).min(8));
    let negative = val < 0.0;
    let grouped = format_grouped_number(val.abs(), decimals);
    if negative && grouped != "0" {
        Value::String(format!("-{grouped}"))
    } else {
        Value::String(grouped)
    }
}

fn format_grouped_number(abs_val: f64, decimals: Option<usize>) -> String {
    let raw = match decimals {
        Some(d) => format!("{abs_val:.d$}"),
        None => format_plain_number(abs_val),
    };
    let (int_part, frac_part) = match raw.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (raw.as_str(), None),
    };
    let mut grouped = String::with_capacity(int_part.len() + int_part.len() / 3);
    let len = int_part.len();
    for (i, ch) in int_part.chars().enumerate() {
        if i > 0 && (len - i).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(ch);
    }
    if let Some(frac) = frac_part {
        grouped.push('.');
        grouped.push_str(frac);
    }
    grouped
}

#[derive(Clone, Copy, Debug)]
struct CivilDateTime {
    year: i32,
    month: u8,
    day: u8,
    hour: u8,
    minute: u8,
}

fn builtin_date(args: &[Value]) -> Value {
    let Some(input) = args.first() else {
        return Value::String(String::new());
    };
    let fmt = args
        .get(1)
        .and_then(Value::as_str)
        .unwrap_or("short")
        .to_ascii_lowercase();

    let dt = match input {
        Value::Null => return Value::String(String::new()),
        Value::Number(n) => {
            if !n.is_finite() {
                return Value::String(String::new());
            }
            let secs_f = if n.abs() >= 1e11 {
                (*n / 1000.0).floor()
            } else {
                n.floor()
            };
            let clamped = secs_f.clamp(MIN_EPOCH_SECS as f64, MAX_EPOCH_SECS as f64) as i64;
            civil_from_epoch_secs(clamped)
        }
        Value::String(s) => {
            if let Some(parsed) = parse_iso8601(s) {
                parsed
            } else {
                return Value::String(s.clone());
            }
        }
        other => return Value::String(other.to_display_string()),
    };

    let month_idx = (dt.month.clamp(1, 12) - 1) as usize;
    let rendered = match fmt.as_str() {
        "iso" => format!("{:04}-{:02}-{:02}", dt.year, dt.month, dt.day),
        "datetime" => format!(
            "{:04}-{:02}-{:02} {:02}:{:02}",
            dt.year, dt.month, dt.day, dt.hour, dt.minute
        ),
        "time" => format!("{:02}:{:02}", dt.hour, dt.minute),
        _ => format!("{} {}, {:04}", MONTH_SHORT[month_idx], dt.day, dt.year),
    };
    Value::String(rendered)
}

fn civil_from_epoch_secs(secs: i64) -> CivilDateTime {
    let clamped = secs.clamp(MIN_EPOCH_SECS, MAX_EPOCH_SECS);
    let days = clamped.div_euclid(86_400) as i128;
    let rem = clamped.rem_euclid(86_400) as u32;
    let hour = (rem / 3600) as u8;
    let minute = ((rem % 3600) / 60) as u8;

    // Howard Hinnant's proleptic Gregorian civil-from-days algorithm in i128 (overflow-free).
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365; // [0, 399]
    let y = (yoe as i128) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = (doy - (153 * mp + 2) / 5 + 1) as u8; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u8; // [1, 12]
    let year = (y + if m <= 2 { 1 } else { 0 }).clamp(1, 9999) as i32;

    CivilDateTime {
        year,
        month: m,
        day: d,
        hour,
        minute,
    }
}

fn parse_iso8601(s: &str) -> Option<CivilDateTime> {
    let trimmed = s.trim();
    if trimmed.len() < 10 {
        return None;
    }
    let bytes = trimmed.as_bytes();
    if bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    let year: i32 = trimmed.get(0..4)?.parse().ok()?;
    let month: u8 = trimmed.get(5..7)?.parse().ok()?;
    let day: u8 = trimmed.get(8..10)?.parse().ok()?;
    if !(1..=9999).contains(&year) || !(1..=12).contains(&month) {
        return None;
    }
    let max_day = days_in_month(year, month);
    if day < 1 || day > max_day {
        return None;
    }

    let mut hour = 0u8;
    let mut minute = 0u8;
    if trimmed.len() >= 16 && (bytes[10] == b'T' || bytes[10] == b't' || bytes[10] == b' ') {
        if bytes.get(13) != Some(&b':') {
            return None;
        }
        hour = trimmed.get(11..13)?.parse().ok()?;
        minute = trimmed.get(14..16)?.parse().ok()?;
        if hour > 23 || minute > 59 {
            return None;
        }
    }

    Some(CivilDateTime {
        year,
        month,
        day,
        hour,
        minute,
    })
}

fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 {
                29
            } else {
                28
            }
        }
        _ => 31,
    }
}

fn builtin_concat(
    args: &[Value],
    limits: ParserLimits,
    diagnostics: &mut Vec<Diagnostic>,
) -> Value {
    let mut out = String::new();
    for arg in args {
        let remaining = limits.max_string_bytes.saturating_sub(out.len());
        let (part, truncated) = arg.to_display_string_bounded(remaining);
        out.push_str(&part);
        if truncated {
            diagnostics.push(Diagnostic::error(
                DiagnosticKind::StringLimit,
                None,
                format!(
                    "@Concat output exceeded limit of {} bytes",
                    limits.max_string_bytes
                ),
            ));
            break;
        }
    }
    Value::String(out)
}

fn builtin_join(args: &[Value], limits: ParserLimits, diagnostics: &mut Vec<Diagnostic>) -> Value {
    let Some(first) = args.first() else {
        return Value::String(String::new());
    };
    let sep = args.get(1).and_then(Value::as_str).unwrap_or(", ");
    let Value::Array(items) = first else {
        let (s, truncated) = first.to_display_string_bounded(limits.max_string_bytes);
        if truncated {
            diagnostics.push(Diagnostic::error(
                DiagnosticKind::StringLimit,
                None,
                format!(
                    "@Join output exceeded limit of {} bytes",
                    limits.max_string_bytes
                ),
            ));
        }
        return Value::String(s);
    };

    let mut out = String::new();
    let mut emitted = 0usize;
    for item in items.iter().take(limits.max_collection_len) {
        if matches!(item, Value::Null) {
            continue;
        }
        if emitted > 0 {
            if out.len().saturating_add(sep.len()) > limits.max_string_bytes {
                diagnostics.push(Diagnostic::error(
                    DiagnosticKind::StringLimit,
                    None,
                    format!(
                        "@Join output exceeded limit of {} bytes",
                        limits.max_string_bytes
                    ),
                ));
                break;
            }
            out.push_str(sep);
        }
        let remaining = limits.max_string_bytes.saturating_sub(out.len());
        let (part, truncated) = item.to_display_string_bounded(remaining);
        out.push_str(&part);
        if truncated {
            diagnostics.push(Diagnostic::error(
                DiagnosticKind::StringLimit,
                None,
                format!(
                    "@Join output exceeded limit of {} bytes",
                    limits.max_string_bytes
                ),
            ));
            break;
        }
        emitted += 1;
    }
    Value::String(out)
}

fn compare_ord(args: &[Value], pred: impl FnOnce(std::cmp::Ordering) -> bool) -> bool {
    let a = args.first().unwrap_or(&Value::Null);
    let b = args.get(1).unwrap_or(&Value::Null);
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            if x.is_nan() || y.is_nan() {
                false
            } else {
                x.partial_cmp(y).is_some_and(pred)
            }
        }
        (Value::String(x), Value::String(y)) => pred(x.cmp(y)),
        _ => false,
    }
}

fn builtin_count(args: &[Value]) -> Value {
    let n = match args.first().unwrap_or(&Value::Null) {
        Value::Array(a) => a.len(),
        Value::String(s) => s.chars().count(),
        Value::Object(o) => o.len(),
        _ => 0,
    };
    Value::Number(n as f64)
}

fn numeric_values<'a>(
    list: &'a [Value],
    field: Option<&'a str>,
    max_len: usize,
) -> impl Iterator<Item = f64> + 'a {
    list.iter().take(max_len).filter_map(move |item| {
        let target = match field {
            Some(f) => item.get_field(f),
            None => item.clone(),
        };
        target.as_f64().filter(|n| n.is_finite())
    })
}

fn builtin_sum(args: &[Value], limits: ParserLimits) -> Value {
    let Some(list) = args.first().and_then(Value::as_array) else {
        return Value::Number(0.0);
    };
    let field = args.get(1).and_then(Value::as_str);
    let total: f64 = numeric_values(list, field, limits.max_collection_len).sum();
    if total.is_finite() {
        Value::Number(total)
    } else {
        Value::Null
    }
}

fn builtin_min(args: &[Value], limits: ParserLimits) -> Value {
    let Some(list) = args.first().and_then(Value::as_array) else {
        return Value::Null;
    };
    let field = args.get(1).and_then(Value::as_str);
    numeric_values(list, field, limits.max_collection_len)
        .reduce(f64::min)
        .map(Value::Number)
        .unwrap_or(Value::Null)
}

fn builtin_max(args: &[Value], limits: ParserLimits) -> Value {
    let Some(list) = args.first().and_then(Value::as_array) else {
        return Value::Null;
    };
    let field = args.get(1).and_then(Value::as_str);
    numeric_values(list, field, limits.max_collection_len)
        .reduce(f64::max)
        .map(Value::Number)
        .unwrap_or(Value::Null)
}

fn builtin_avg(args: &[Value], limits: ParserLimits) -> Value {
    let Some(list) = args.first().and_then(Value::as_array) else {
        return Value::Null;
    };
    let field = args.get(1).and_then(Value::as_str);
    let mut sum = 0.0;
    let mut count = 0usize;
    for v in numeric_values(list, field, limits.max_collection_len) {
        sum += v;
        count += 1;
    }
    if count == 0 {
        Value::Null
    } else {
        let avg = sum / count as f64;
        if avg.is_finite() {
            Value::Number(avg)
        } else {
            Value::Null
        }
    }
}

fn builtin_filter(
    args: &[Value],
    limits: ParserLimits,
    diagnostics: &mut Vec<Diagnostic>,
) -> Value {
    let Some(list) = args.first().and_then(Value::as_array) else {
        return Value::Array(Vec::new());
    };
    let Some(field) = args.get(1).and_then(Value::as_str) else {
        return Value::Array(
            list.iter()
                .take(limits.max_collection_len)
                .cloned()
                .collect(),
        );
    };
    if list.len() > limits.max_collection_len {
        diagnostics.push(Diagnostic::warning(
            DiagnosticKind::CollectionLimit,
            None,
            format!(
                "@Filter input truncated to {} items",
                limits.max_collection_len
            ),
        ));
    }
    let bounded = &list[..list.len().min(limits.max_collection_len)];

    // 4-arg operator form: `@Filter(rows, "score", "gte", 80)`.
    if args.len() >= 4
        && let Some(op) = args.get(2).and_then(Value::as_str)
    {
        let rhs = &args[3];
        let mut out = Vec::new();
        for item in bounded {
            let lhs = item.get_field(field);
            let keep = match op.to_ascii_lowercase().as_str() {
                "eq" => lhs.deep_eq(rhs),
                "ne" => !lhs.deep_eq(rhs),
                "gt" => compare_ord(&[lhs, rhs.clone()], |o| o.is_gt()),
                "gte" => compare_ord(&[lhs, rhs.clone()], |o| o.is_ge()),
                "lt" => compare_ord(&[lhs, rhs.clone()], |o| o.is_lt()),
                "lte" => compare_ord(&[lhs, rhs.clone()], |o| o.is_le()),
                "contains" => match (lhs.as_str(), rhs.as_str()) {
                    (Some(a), Some(b)) => a.to_lowercase().contains(&b.to_lowercase()),
                    _ => false,
                },
                "starts_with" => match (lhs.as_str(), rhs.as_str()) {
                    (Some(a), Some(b)) => a.to_lowercase().starts_with(&b.to_lowercase()),
                    _ => false,
                },
                _ => false,
            };
            if keep {
                out.push(item.clone());
            }
        }
        return Value::Array(out);
    }

    // 3-arg equality/passthrough form: null or empty string passes all rows through.
    let target = args.get(2).unwrap_or(&Value::Null);
    if matches!(target, Value::Null) || matches!(target, Value::String(s) if s.is_empty()) {
        return Value::Array(bounded.to_vec());
    }
    let out: Vec<Value> = bounded
        .iter()
        .filter(|item| item.get_field(field).deep_eq(target))
        .cloned()
        .collect();
    Value::Array(out)
}

fn builtin_sort(args: &[Value], limits: ParserLimits, diagnostics: &mut Vec<Diagnostic>) -> Value {
    let Some(list) = args.first().and_then(Value::as_array) else {
        return Value::Array(Vec::new());
    };
    if list.len() > limits.max_collection_len {
        diagnostics.push(Diagnostic::warning(
            DiagnosticKind::CollectionLimit,
            None,
            format!(
                "@Sort input truncated to {} items",
                limits.max_collection_len
            ),
        ));
    }
    let mut out: Vec<Value> = list
        .iter()
        .take(limits.max_collection_len)
        .cloned()
        .collect();
    let field = args
        .get(1)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty());
    let desc = args
        .get(2)
        .and_then(Value::as_str)
        .is_some_and(|d| d.eq_ignore_ascii_case("desc"));

    out.sort_by(|a, b| {
        let ord = match field {
            Some(f) => a.get_field(f).total_cmp(&b.get_field(f)),
            None => a.total_cmp(b),
        };
        if desc { ord.reverse() } else { ord }
    });
    Value::Array(out)
}

fn builtin_slice(args: &[Value], limits: ParserLimits) -> Value {
    let Some(target) = args.first() else {
        return Value::Null;
    };
    let start_raw = args
        .get(1)
        .and_then(Value::as_f64)
        .filter(|n| n.is_finite())
        .map(|n| n as isize)
        .unwrap_or(0);
    let end_raw = args
        .get(2)
        .and_then(Value::as_f64)
        .filter(|n| n.is_finite())
        .map(|n| n as isize);

    let resolve = |raw: isize, len: usize| -> usize {
        if raw < 0 {
            len.saturating_sub(raw.unsigned_abs())
        } else {
            (raw as usize).min(len)
        }
    };

    match target {
        Value::Array(items) => {
            let len = items.len();
            let start = resolve(start_raw, len);
            let end = end_raw.map(|e| resolve(e, len)).unwrap_or(len);
            if start >= end {
                Value::Array(Vec::new())
            } else {
                Value::Array(
                    items[start..end]
                        .iter()
                        .take(limits.max_collection_len)
                        .cloned()
                        .collect(),
                )
            }
        }
        Value::String(s) => {
            let chars: Vec<char> = s.chars().collect();
            let len = chars.len();
            let start = resolve(start_raw, len);
            let end = end_raw.map(|e| resolve(e, len)).unwrap_or(len);
            if start >= end {
                Value::String(String::new())
            } else {
                let mut out = String::new();
                for &ch in &chars[start..end] {
                    if out.len() + ch.len_utf8() > limits.max_string_bytes {
                        break;
                    }
                    out.push(ch);
                }
                Value::String(out)
            }
        }
        _ => Value::Null,
    }
}
