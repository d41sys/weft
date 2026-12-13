//! Dynamic runtime value type and reactive two-way `$state` store.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use crate::ast::{MAX_COLLECTION_LEN, MAX_PATH_DEPTH, StatePath};

/// Dynamically typed value used in expression evaluation, reactive state, and form validation.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Value {
    /// Absent or explicitly skipped value.
    #[default]
    Null,
    /// Boolean value.
    Bool(bool),
    /// Numeric value.
    Number(f64),
    /// UTF-8 string value.
    String(String),
    /// Ordered sequence of values.
    Array(Vec<Value>),
    /// Key-value map with deterministic ordering.
    Object(BTreeMap<String, Value>),
}

impl Value {
    /// Returns whether the value is truthy according to DSL rules.
    ///
    /// Falsy values are `Null`, `Bool(false)`, `0.0` / `NaN`, empty `String`, empty `Array`,
    /// and empty `Object`. Everything else is truthy.
    pub fn is_truthy(&self) -> bool {
        match self {
            Value::Null => false,
            Value::Bool(b) => *b,
            Value::Number(n) => !n.is_nan() && *n != 0.0,
            Value::String(s) => !s.is_empty(),
            Value::Array(a) => !a.is_empty(),
            Value::Object(o) => !o.is_empty(),
        }
    }

    /// Deep structural equality matching `@Eq` semantics (`1 == 1.0`, `NaN != NaN`).
    pub fn deep_eq(&self, other: &Value) -> bool {
        match (self, other) {
            (Value::Null, Value::Null) => true,
            (Value::Bool(a), Value::Bool(b)) => a == b,
            (Value::Number(a), Value::Number(b)) => !a.is_nan() && !b.is_nan() && a == b,
            (Value::String(a), Value::String(b)) => a == b,
            (Value::Array(a), Value::Array(b)) => {
                a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| x.deep_eq(y))
            }
            (Value::Object(a), Value::Object(b)) => {
                a.len() == b.len()
                    && a.iter()
                        .zip(b.iter())
                        .all(|((ka, va), (kb, vb))| ka == kb && va.deep_eq(vb))
            }
            _ => false,
        }
    }

    /// Deterministic total ordering used by `@Sort`.
    ///
    /// Variant order: `Null < Bool < Number < String < Array < Object`, with `NaN` ordered last
    /// among numbers.
    pub fn total_cmp(&self, other: &Value) -> Ordering {
        let rank = |v: &Value| -> u8 {
            match v {
                Value::Null => 0,
                Value::Bool(_) => 1,
                Value::Number(_) => 2,
                Value::String(_) => 3,
                Value::Array(_) => 4,
                Value::Object(_) => 5,
            }
        };
        let r = rank(self).cmp(&rank(other));
        if r != Ordering::Equal {
            return r;
        }
        match (self, other) {
            (Value::Null, Value::Null) => Ordering::Equal,
            (Value::Bool(a), Value::Bool(b)) => a.cmp(b),
            (Value::Number(a), Value::Number(b)) => match (a.is_nan(), b.is_nan()) {
                (true, true) => Ordering::Equal,
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
                (false, false) => a.partial_cmp(b).unwrap_or(Ordering::Equal),
            },
            (Value::String(a), Value::String(b)) => a.cmp(b),
            (Value::Array(a), Value::Array(b)) => {
                for (x, y) in a.iter().zip(b.iter()) {
                    let o = x.total_cmp(y);
                    if o != Ordering::Equal {
                        return o;
                    }
                }
                a.len().cmp(&b.len())
            }
            (Value::Object(a), Value::Object(b)) => {
                for ((ka, va), (kb, vb)) in a.iter().zip(b.iter()) {
                    let ko = ka.cmp(kb);
                    if ko != Ordering::Equal {
                        return ko;
                    }
                    let vo = va.total_cmp(vb);
                    if vo != Ordering::Equal {
                        return vo;
                    }
                }
                a.len().cmp(&b.len())
            }
            _ => Ordering::Equal,
        }
    }

    /// Formats a scalar value cleanly for string interpolation (`@Concat` / `@Join`).
    pub fn to_display_string(&self) -> String {
        match self {
            Value::Null => String::new(),
            Value::Bool(b) => {
                if *b {
                    "true".to_string()
                } else {
                    "false".to_string()
                }
            }
            Value::Number(n) => format_plain_number(*n),
            Value::String(s) => s.clone(),
            Value::Array(_) | Value::Object(_) => self.to_json().to_string(),
        }
    }

    /// Returns a human-readable type name for diagnostics.
    pub fn type_name(&self) -> &'static str {
        match self {
            Value::Null => "null",
            Value::Bool(_) => "bool",
            Value::Number(_) => "number",
            Value::String(_) => "string",
            Value::Array(_) => "array",
            Value::Object(_) => "object",
        }
    }

    /// Returns the inner string slice if this is [`Value::String`].
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::String(s) => Some(s.as_str()),
            _ => None,
        }
    }

    /// Returns the inner finite `f64` if this is [`Value::Number`].
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Number(n) => Some(*n),
            _ => None,
        }
    }

    /// Returns the inner boolean if this is [`Value::Bool`].
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }

    /// Returns the inner array slice if this is [`Value::Array`].
    pub fn as_array(&self) -> Option<&[Value]> {
        match self {
            Value::Array(a) => Some(a.as_slice()),
            _ => None,
        }
    }

    /// Returns the inner object map if this is [`Value::Object`].
    pub fn as_object(&self) -> Option<&BTreeMap<String, Value>> {
        match self {
            Value::Object(o) => Some(o),
            _ => None,
        }
    }

    /// Safely accesses a field on an object, returning [`Value::Null`] otherwise.
    pub fn get_field(&self, field: &str) -> Value {
        match self {
            Value::Object(map) => map.get(field).cloned().unwrap_or(Value::Null),
            _ => Value::Null,
        }
    }

    /// Safely indexes an array or object, returning [`Value::Null`] when out of bounds.
    pub fn get_index(&self, index: &Value) -> Value {
        match (self, index) {
            (Value::Array(arr), Value::Number(n))
                if n.is_finite() && *n >= 0.0 && n.fract() == 0.0 =>
            {
                let idx = *n as usize;
                arr.get(idx).cloned().unwrap_or(Value::Null)
            }
            (Value::Object(map), Value::String(key)) => {
                map.get(key).cloned().unwrap_or(Value::Null)
            }
            (Value::Object(map), Value::Number(n)) if n.is_finite() => {
                let key = format_plain_number(*n);
                map.get(&key).cloned().unwrap_or(Value::Null)
            }
            _ => Value::Null,
        }
    }

    /// Converts this value into a [`serde_json::Value`].
    pub fn to_json(&self) -> serde_json::Value {
        match self {
            Value::Null => serde_json::Value::Null,
            Value::Bool(b) => serde_json::Value::Bool(*b),
            Value::Number(n) => {
                if n.is_finite() {
                    if n.fract() == 0.0 && *n >= (i64::MIN as f64) && *n <= (i64::MAX as f64) {
                        serde_json::Value::Number(serde_json::Number::from(*n as i64))
                    } else {
                        serde_json::Number::from_f64(*n)
                            .map(serde_json::Value::Number)
                            .unwrap_or(serde_json::Value::Null)
                    }
                } else {
                    serde_json::Value::Null
                }
            }
            Value::String(s) => serde_json::Value::String(s.clone()),
            Value::Array(items) => {
                serde_json::Value::Array(items.iter().map(Value::to_json).collect())
            }
            Value::Object(map) => {
                let mut out = serde_json::Map::new();
                for (k, v) in map {
                    out.insert(k.clone(), v.to_json());
                }
                serde_json::Value::Object(out)
            }
        }
    }

    /// Converts a [`serde_json::Value`] into a [`Value`], enforcing depth and collection bounds.
    pub fn from_json_bounded(json: &serde_json::Value, max_depth: usize, max_len: usize) -> Self {
        from_json_rec(json, 0, max_depth, max_len)
    }
}

fn from_json_rec(
    json: &serde_json::Value,
    depth: usize,
    max_depth: usize,
    max_len: usize,
) -> Value {
    if depth > max_depth {
        return Value::Null;
    }
    match json {
        serde_json::Value::Null => Value::Null,
        serde_json::Value::Bool(b) => Value::Bool(*b),
        serde_json::Value::Number(n) => Value::Number(n.as_f64().unwrap_or(0.0)),
        serde_json::Value::String(s) => Value::String(s.clone()),
        serde_json::Value::Array(items) => {
            let mut out = Vec::with_capacity(items.len().min(max_len));
            for item in items.iter().take(max_len) {
                out.push(from_json_rec(item, depth + 1, max_depth, max_len));
            }
            Value::Array(out)
        }
        serde_json::Value::Object(map) => {
            let mut out = BTreeMap::new();
            for (k, v) in map.iter().take(max_len) {
                out.insert(k.clone(), from_json_rec(v, depth + 1, max_depth, max_len));
            }
            Value::Object(out)
        }
    }
}

impl From<serde_json::Value> for Value {
    fn from(value: serde_json::Value) -> Self {
        Value::from_json_bounded(&value, MAX_PATH_DEPTH, MAX_COLLECTION_LEN)
    }
}

impl From<&str> for Value {
    fn from(s: &str) -> Self {
        Value::String(s.to_string())
    }
}

impl From<String> for Value {
    fn from(s: String) -> Self {
        Value::String(s)
    }
}

impl From<bool> for Value {
    fn from(b: bool) -> Self {
        Value::Bool(b)
    }
}

impl From<f64> for Value {
    fn from(n: f64) -> Self {
        Value::Number(n)
    }
}

impl From<i64> for Value {
    fn from(n: i64) -> Self {
        Value::Number(n as f64)
    }
}

pub(crate) fn format_plain_number(n: f64) -> String {
    if !n.is_finite() {
        return "—".to_string();
    }
    let normalized = if n == 0.0 { 0.0 } else { n };
    if normalized.fract() == 0.0 && normalized.abs() < 1e15 {
        format!("{}", normalized as i64)
    } else {
        format!("{normalized}")
    }
}

/// Reactive state container backing `$var` declarations, two-way bindings, and `@Set`/`@Reset`.
///
/// User edits recorded via [`StateStore::set`] or [`StateStore::set_var`] mark a variable dirty so
/// subsequent streaming re-materializations preserve live user input instead of overwriting it
/// with initial defaults.
#[derive(Clone, Debug, Default)]
pub struct StateStore {
    defaults: BTreeMap<String, Value>,
    values: BTreeMap<String, Value>,
    user_dirty: BTreeSet<String>,
    version: u64,
}

impl StateStore {
    /// Creates an empty reactive state store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Seeds the initial default value for `$name`.
    ///
    /// Updates the stored default for future `@Reset` calls. Only writes the live value when the
    /// user has not yet mutated `$name`.
    pub fn seed_default(&mut self, name: &str, value: Value) {
        self.defaults.insert(name.to_string(), value.clone());
        if !self.user_dirty.contains(name) {
            let changed = self
                .values
                .get(name)
                .map(|prev| !prev.deep_eq(&value))
                .unwrap_or(true);
            if changed {
                self.values.insert(name.to_string(), value);
                self.version = self.version.saturating_add(1);
            }
        }
    }

    /// Reads the current value at `path`, returning [`Value::Null`] when absent.
    pub fn get(&self, path: &StatePath) -> Value {
        let Some(mut cur) = self.values.get(&path.root) else {
            return Value::Null;
        };
        for seg in &path.segments {
            match cur {
                Value::Object(map) => {
                    let Some(next) = map.get(seg) else {
                        return Value::Null;
                    };
                    cur = next;
                }
                Value::Array(arr) => {
                    let Ok(idx) = seg.parse::<usize>() else {
                        return Value::Null;
                    };
                    let Some(next) = arr.get(idx) else {
                        return Value::Null;
                    };
                    cur = next;
                }
                _ => return Value::Null,
            }
        }
        cur.clone()
    }

    /// Reads a root-level reactive variable `$name`, returning [`Value::Null`] if undeclared.
    pub fn get_var(&self, name: &str) -> Value {
        self.values.get(name).cloned().unwrap_or(Value::Null)
    }

    /// Mutates the value at `path`, marking `path.root` as user-edited.
    pub fn set(&mut self, path: &StatePath, value: Value) {
        if path.segments.len() > MAX_PATH_DEPTH {
            return;
        }
        self.user_dirty.insert(path.root.clone());
        if path.segments.is_empty() {
            self.values.insert(path.root.clone(), value);
        } else {
            let entry = self
                .values
                .entry(path.root.clone())
                .or_insert_with(|| Value::Object(BTreeMap::new()));
            set_nested(entry, &path.segments, value);
        }
        self.version = self.version.saturating_add(1);
    }

    /// Mutates a root-level variable `$name`, marking it user-edited.
    pub fn set_var(&mut self, name: &str, value: Value) {
        self.set(&StatePath::root(name), value);
    }

    /// Replaces the entire top-level store map from a JSON object (used by JSON Pointer `"/"`).
    pub fn replace_root_object(&mut self, obj: BTreeMap<String, Value>) {
        for (k, v) in obj {
            self.set_var(&k, v);
        }
    }

    /// Resets a single `$name` variable back to its declared default (or [`Value::Null`]).
    pub fn reset_var(&mut self, name: &str) {
        self.user_dirty.remove(name);
        if let Some(default) = self.defaults.get(name).cloned() {
            self.values.insert(name.to_string(), default);
        } else {
            self.values.remove(name);
        }
        self.version = self.version.saturating_add(1);
    }

    /// Resets all reactive variables back to their declared defaults.
    pub fn reset_all(&mut self) {
        self.user_dirty.clear();
        self.values = self.defaults.clone();
        self.version = self.version.saturating_add(1);
    }

    /// Returns `true` if `$name` has been mutated by user interaction or `@Set`.
    pub fn is_dirty(&self, name: &str) -> bool {
        self.user_dirty.contains(name)
    }

    /// Monotonic revision counter incremented on every state mutation.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// Returns an immutable view of all current top-level variable values.
    pub fn snapshot(&self) -> &BTreeMap<String, Value> {
        &self.values
    }
}

fn set_nested(target: &mut Value, segments: &[String], value: Value) {
    let Some((first, rest)) = segments.split_first() else {
        *target = value;
        return;
    };
    if let Value::Array(arr) = target
        && let Ok(idx) = first.parse::<usize>()
        && idx < arr.len()
    {
        if rest.is_empty() {
            arr[idx] = value;
        } else {
            set_nested(&mut arr[idx], rest, value);
        }
        return;
    }
    if !matches!(target, Value::Object(_)) {
        *target = Value::Object(BTreeMap::new());
    }
    if let Value::Object(map) = target {
        if rest.is_empty() {
            map.insert(first.clone(), value);
        } else {
            let child = map
                .entry(first.clone())
                .or_insert_with(|| Value::Object(BTreeMap::new()));
            set_nested(child, rest, value);
        }
    }
}
