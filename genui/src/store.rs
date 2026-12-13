//! Dynamic runtime value type and reactive two-way `$state` store.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use crate::ast::{
    MAX_COLLECTION_LEN, MAX_EVAL_VALUE_BYTES, MAX_EVAL_VALUE_NODES, MAX_PATH_DEPTH,
    MAX_STORE_BYTES, MAX_STORE_VARS, MAX_STRING_BYTES, StatePath,
};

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

    /// Formats a value cleanly for string interpolation, bounded to [`MAX_STRING_BYTES`].
    pub fn to_display_string(&self) -> String {
        self.to_display_string_bounded(MAX_STRING_BYTES).0
    }

    /// Formats a value for string interpolation without allocating more than `max_bytes`.
    ///
    /// Returns `(formatted, truncated)`. Unlike unbounded JSON serialization, nested arrays and
    /// objects stop emitting bytes immediately once `max_bytes` is reached.
    pub fn to_display_string_bounded(&self, max_bytes: usize) -> (String, bool) {
        let mut out = String::new();
        let mut truncated = false;
        write_display_bounded(self, max_bytes, &mut out, &mut truncated, 0);
        (out, truncated)
    }

    /// Estimates the `(node_count, byte_size)` weight of this value for memory budgeting.
    pub fn estimated_stats(&self) -> (usize, usize) {
        let mut nodes = 0usize;
        let mut bytes = 0usize;
        let node_cap = MAX_EVAL_VALUE_NODES.saturating_mul(2);
        let byte_cap = MAX_EVAL_VALUE_BYTES.saturating_mul(2);
        estimate_value_rec(self, &mut nodes, &mut bytes, node_cap, byte_cap);
        (nodes, bytes)
    }

    /// Estimates the in-memory byte footprint of this value.
    pub fn estimated_bytes(&self) -> usize {
        self.estimated_stats().1
    }

    /// Estimates the number of [`Value`] nodes contained in this value tree.
    pub fn estimated_nodes(&self) -> usize {
        self.estimated_stats().0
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
                    if n.fract() == 0.0 && *n >= (i64::MIN as f64) && *n < (i64::MAX as f64) {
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

    /// Converts a [`serde_json::Value`] into a [`Value`], enforcing depth, collection, string,
    /// and cumulative memory bounds.
    pub fn from_json_bounded(json: &serde_json::Value, max_depth: usize, max_len: usize) -> Self {
        let mut nodes = 0usize;
        let mut bytes = 0usize;
        from_json_rec(
            json,
            0,
            max_depth,
            max_len,
            MAX_STRING_BYTES,
            &mut nodes,
            &mut bytes,
        )
    }
}

fn push_bounded(out: &mut String, piece: &str, max_bytes: usize, truncated: &mut bool) -> bool {
    if out.len().saturating_add(piece.len()) <= max_bytes {
        out.push_str(piece);
        true
    } else {
        let rem = max_bytes.saturating_sub(out.len());
        let cut = piece.floor_char_boundary(rem);
        out.push_str(&piece[..cut]);
        *truncated = true;
        false
    }
}

fn write_display_bounded(
    val: &Value,
    max_bytes: usize,
    out: &mut String,
    truncated: &mut bool,
    depth: usize,
) {
    if *truncated || depth > MAX_PATH_DEPTH {
        return;
    }
    match val {
        Value::Null => {}
        Value::Bool(b) => {
            push_bounded(out, if *b { "true" } else { "false" }, max_bytes, truncated);
        }
        Value::Number(n) => {
            let s = format_plain_number(*n);
            push_bounded(out, &s, max_bytes, truncated);
        }
        Value::String(s) => {
            push_bounded(out, s, max_bytes, truncated);
        }
        Value::Array(items) => {
            if !push_bounded(out, "[", max_bytes, truncated) {
                return;
            }
            for (i, item) in items.iter().take(MAX_COLLECTION_LEN).enumerate() {
                if *truncated {
                    return;
                }
                if i > 0 && !push_bounded(out, ",", max_bytes, truncated) {
                    return;
                }
                write_json_item_bounded(item, max_bytes, out, truncated, depth + 1);
            }
            push_bounded(out, "]", max_bytes, truncated);
        }
        Value::Object(map) => {
            if !push_bounded(out, "{", max_bytes, truncated) {
                return;
            }
            for (i, (k, v)) in map.iter().take(MAX_COLLECTION_LEN).enumerate() {
                if *truncated {
                    return;
                }
                if i > 0 && !push_bounded(out, ",", max_bytes, truncated) {
                    return;
                }
                write_json_str_bounded(k, max_bytes, out, truncated);
                if *truncated || !push_bounded(out, ":", max_bytes, truncated) {
                    return;
                }
                write_json_item_bounded(v, max_bytes, out, truncated, depth + 1);
            }
            push_bounded(out, "}", max_bytes, truncated);
        }
    }
}

fn write_json_item_bounded(
    val: &Value,
    max_bytes: usize,
    out: &mut String,
    truncated: &mut bool,
    depth: usize,
) {
    match val {
        Value::Null => {
            push_bounded(out, "null", max_bytes, truncated);
        }
        Value::String(s) => write_json_str_bounded(s, max_bytes, out, truncated),
        _ => write_display_bounded(val, max_bytes, out, truncated, depth),
    }
}

fn write_json_str_bounded(s: &str, max_bytes: usize, out: &mut String, truncated: &mut bool) {
    if !push_bounded(out, "\"", max_bytes, truncated) {
        return;
    }
    for ch in s.chars() {
        if *truncated {
            return;
        }
        match ch {
            '"' => {
                push_bounded(out, "\\\"", max_bytes, truncated);
            }
            '\\' => {
                push_bounded(out, "\\\\", max_bytes, truncated);
            }
            '\n' => {
                push_bounded(out, "\\n", max_bytes, truncated);
            }
            '\r' => {
                push_bounded(out, "\\r", max_bytes, truncated);
            }
            '\t' => {
                push_bounded(out, "\\t", max_bytes, truncated);
            }
            c if (c as u32) < 0x20 => {
                let esc = format!("\\u{:04x}", c as u32);
                push_bounded(out, &esc, max_bytes, truncated);
            }
            c => {
                let mut buf = [0u8; 4];
                push_bounded(out, c.encode_utf8(&mut buf), max_bytes, truncated);
            }
        }
    }
    push_bounded(out, "\"", max_bytes, truncated);
}

fn estimate_value_rec(
    val: &Value,
    nodes: &mut usize,
    bytes: &mut usize,
    node_cap: usize,
    byte_cap: usize,
) {
    if *nodes >= node_cap || *bytes >= byte_cap {
        return;
    }
    *nodes = nodes.saturating_add(1);
    *bytes = bytes.saturating_add(32);
    match val {
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
        Value::String(s) => {
            *bytes = bytes.saturating_add(s.len());
        }
        Value::Array(items) => {
            for item in items {
                estimate_value_rec(item, nodes, bytes, node_cap, byte_cap);
                if *nodes >= node_cap || *bytes >= byte_cap {
                    return;
                }
            }
        }
        Value::Object(map) => {
            for (k, v) in map {
                *bytes = bytes.saturating_add(k.len().saturating_add(32));
                estimate_value_rec(v, nodes, bytes, node_cap, byte_cap);
                if *nodes >= node_cap || *bytes >= byte_cap {
                    return;
                }
            }
        }
    }
}

fn from_json_rec(
    json: &serde_json::Value,
    depth: usize,
    max_depth: usize,
    max_len: usize,
    max_string_bytes: usize,
    nodes: &mut usize,
    bytes: &mut usize,
) -> Value {
    if depth > max_depth || *nodes >= MAX_EVAL_VALUE_NODES || *bytes >= MAX_EVAL_VALUE_BYTES {
        return Value::Null;
    }
    *nodes = nodes.saturating_add(1);
    *bytes = bytes.saturating_add(32);
    match json {
        serde_json::Value::Null => Value::Null,
        serde_json::Value::Bool(b) => Value::Bool(*b),
        serde_json::Value::Number(n) => Value::Number(n.as_f64().unwrap_or(0.0)),
        serde_json::Value::String(s) => {
            let cut = s.floor_char_boundary(s.len().min(max_string_bytes));
            let slice = &s[..cut];
            let rem = MAX_EVAL_VALUE_BYTES.saturating_sub(*bytes);
            let final_cut = slice.floor_char_boundary(slice.len().min(rem));
            *bytes = bytes.saturating_add(final_cut);
            Value::String(slice[..final_cut].to_string())
        }
        serde_json::Value::Array(items) => {
            let mut out = Vec::with_capacity(items.len().min(max_len));
            for item in items.iter().take(max_len) {
                if *nodes >= MAX_EVAL_VALUE_NODES || *bytes >= MAX_EVAL_VALUE_BYTES {
                    break;
                }
                out.push(from_json_rec(
                    item,
                    depth + 1,
                    max_depth,
                    max_len,
                    max_string_bytes,
                    nodes,
                    bytes,
                ));
            }
            Value::Array(out)
        }
        serde_json::Value::Object(map) => {
            let mut out = BTreeMap::new();
            for (k, v) in map.iter().take(max_len) {
                if *nodes >= MAX_EVAL_VALUE_NODES || *bytes >= MAX_EVAL_VALUE_BYTES {
                    break;
                }
                let k_cut = k.floor_char_boundary(k.len().min(max_string_bytes));
                *bytes = bytes.saturating_add(k_cut.saturating_add(32));
                out.insert(
                    k[..k_cut].to_string(),
                    from_json_rec(
                        v,
                        depth + 1,
                        max_depth,
                        max_len,
                        max_string_bytes,
                        nodes,
                        bytes,
                    ),
                );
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
    defaults_bytes: usize,
    values_bytes: usize,
    version: u64,
}

impl StateStore {
    /// Creates an empty reactive state store.
    pub fn new() -> Self {
        Self::default()
    }

    /// Seeds the initial default value for `$name`, respecting [`MAX_STORE_VARS`] and
    /// [`MAX_STORE_BYTES`].
    ///
    /// Updates the stored default for future `@Reset` calls. Only writes the live value when the
    /// user has not yet mutated `$name`.
    pub fn seed_default(&mut self, name: &str, value: Value) {
        let _ = self.try_seed_default(name, value);
    }

    /// Attempts to seed `$name`, returning `false` if [`MAX_STORE_VARS`] or [`MAX_STORE_BYTES`]
    /// would be exceeded.
    pub fn try_seed_default(&mut self, name: &str, value: Value) -> bool {
        if !self.defaults.contains_key(name) && self.defaults.len() >= MAX_STORE_VARS {
            return false;
        }
        let new_bytes = entry_bytes(name, &value);
        let old_def_bytes = self
            .defaults
            .get(name)
            .map(|v| entry_bytes(name, v))
            .unwrap_or(0);
        let next_def_bytes = self
            .defaults_bytes
            .saturating_sub(old_def_bytes)
            .saturating_add(new_bytes);
        if next_def_bytes > MAX_STORE_BYTES {
            return false;
        }

        if !self.user_dirty.contains(name) {
            if !self.values.contains_key(name) && self.values.len() >= MAX_STORE_VARS {
                return false;
            }
            let old_val_bytes = self
                .values
                .get(name)
                .map(|v| entry_bytes(name, v))
                .unwrap_or(0);
            let next_val_bytes = self
                .values_bytes
                .saturating_sub(old_val_bytes)
                .saturating_add(new_bytes);
            if next_val_bytes > MAX_STORE_BYTES {
                return false;
            }
            let changed = self
                .values
                .get(name)
                .map(|prev| !prev.deep_eq(&value))
                .unwrap_or(true);
            self.defaults.insert(name.to_string(), value.clone());
            self.defaults_bytes = next_def_bytes;
            if changed {
                self.values.insert(name.to_string(), value);
                self.values_bytes = next_val_bytes;
                self.version = self.version.saturating_add(1);
            }
        } else {
            self.defaults.insert(name.to_string(), value);
            self.defaults_bytes = next_def_bytes;
        }
        true
    }

    /// Reads the current value at `path`, returning [`Value::Null`] when absent.
    pub fn get(&self, path: &StatePath) -> Value {
        self.get_ref(path).cloned().unwrap_or(Value::Null)
    }

    /// Borrows the current value at `path` without cloning.
    pub fn get_ref(&self, path: &StatePath) -> Option<&Value> {
        let mut cur = self.values.get(&path.root)?;
        for seg in &path.segments {
            match cur {
                Value::Object(map) => {
                    cur = map.get(seg)?;
                }
                Value::Array(arr) => {
                    let idx = seg.parse::<usize>().ok()?;
                    cur = arr.get(idx)?;
                }
                _ => return None,
            }
        }
        Some(cur)
    }

    /// Reads a root-level reactive variable `$name`, returning [`Value::Null`] if undeclared.
    pub fn get_var(&self, name: &str) -> Value {
        self.values.get(name).cloned().unwrap_or(Value::Null)
    }

    /// Borrows a root-level reactive variable `$name` without cloning.
    pub fn get_var_ref(&self, name: &str) -> Option<&Value> {
        self.values.get(name)
    }

    /// Mutates the value at `path`, marking `path.root` as user-edited.
    pub fn set(&mut self, path: &StatePath, value: Value) {
        let _ = self.try_set(path, value);
    }

    /// Attempts to mutate `path`, returning `false` if path depth, key count, or
    /// [`MAX_STORE_BYTES`] would be exceeded.
    pub fn try_set(&mut self, path: &StatePath, value: Value) -> bool {
        if path.segments.len() > MAX_PATH_DEPTH {
            return false;
        }
        if !self.values.contains_key(&path.root) && self.values.len() >= MAX_STORE_VARS {
            return false;
        }
        let val_bytes = value.estimated_bytes();
        if val_bytes > MAX_STORE_BYTES {
            return false;
        }
        let old_root_bytes = self
            .values
            .get(&path.root)
            .map(|v| entry_bytes(&path.root, v))
            .unwrap_or(0);

        if path.segments.is_empty() {
            let new_root_bytes = entry_bytes(&path.root, &value);
            let next_total = self
                .values_bytes
                .saturating_sub(old_root_bytes)
                .saturating_add(new_root_bytes);
            if next_total > MAX_STORE_BYTES {
                return false;
            }
            self.user_dirty.insert(path.root.clone());
            self.values.insert(path.root.clone(), value);
            self.values_bytes = next_total;
            self.version = self.version.saturating_add(1);
            return true;
        }

        // Pre-check coarse growth before mutating nested structure.
        let path_overhead: usize = path
            .segments
            .iter()
            .map(|s| s.len().saturating_add(64))
            .sum();
        if self
            .values_bytes
            .saturating_add(val_bytes)
            .saturating_add(path_overhead)
            > MAX_STORE_BYTES
            && old_root_bytes == 0
        {
            return false;
        }

        let mut candidate = self
            .values
            .get(&path.root)
            .cloned()
            .unwrap_or_else(|| Value::Object(BTreeMap::new()));
        if !set_nested(&mut candidate, &path.segments, value) {
            return false;
        }
        let new_root_bytes = entry_bytes(&path.root, &candidate);
        let next_total = self
            .values_bytes
            .saturating_sub(old_root_bytes)
            .saturating_add(new_root_bytes);
        if next_total > MAX_STORE_BYTES {
            return false;
        }
        self.user_dirty.insert(path.root.clone());
        self.values.insert(path.root.clone(), candidate);
        self.values_bytes = next_total;
        self.version = self.version.saturating_add(1);
        true
    }

    /// Mutates a root-level variable `$name`, marking it user-edited.
    pub fn set_var(&mut self, name: &str, value: Value) {
        self.set(&StatePath::root(name), value);
    }

    /// Replaces the entire top-level store map from a JSON object (used by JSON Pointer `"/"`),
    /// enforcing [`MAX_STORE_VARS`] and [`MAX_STORE_BYTES`].
    pub fn replace_root_object(&mut self, obj: BTreeMap<String, Value>) {
        self.values.clear();
        self.user_dirty.clear();
        self.values_bytes = 0;
        for (k, v) in obj.into_iter().take(MAX_STORE_VARS) {
            if !self.try_set(&StatePath::root(k), v) {
                break;
            }
        }
        self.version = self.version.saturating_add(1);
    }

    /// Resets a single `$name` variable back to its declared default (or [`Value::Null`]).
    pub fn reset_var(&mut self, name: &str) {
        self.user_dirty.remove(name);
        let old_bytes = self
            .values
            .get(name)
            .map(|v| entry_bytes(name, v))
            .unwrap_or(0);
        if let Some(default) = self.defaults.get(name).cloned() {
            let new_bytes = entry_bytes(name, &default);
            self.values_bytes = self
                .values_bytes
                .saturating_sub(old_bytes)
                .saturating_add(new_bytes);
            self.values.insert(name.to_string(), default);
        } else {
            self.values_bytes = self.values_bytes.saturating_sub(old_bytes);
            self.values.remove(name);
        }
        self.version = self.version.saturating_add(1);
    }

    /// Resets all reactive variables back to their declared defaults.
    pub fn reset_all(&mut self) {
        self.user_dirty.clear();
        self.values = self.defaults.clone();
        self.values_bytes = self.defaults_bytes;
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

    /// Returns the estimated byte footprint of live values currently stored.
    pub fn estimated_bytes(&self) -> usize {
        self.values_bytes
    }

    /// Returns an immutable view of all current top-level variable values.
    pub fn snapshot(&self) -> &BTreeMap<String, Value> {
        &self.values
    }
}

fn entry_bytes(key: &str, value: &Value) -> usize {
    key.len()
        .saturating_add(32)
        .saturating_add(value.estimated_bytes())
}

fn set_nested(target: &mut Value, segments: &[String], value: Value) -> bool {
    let Some((first, rest)) = segments.split_first() else {
        *target = value;
        return true;
    };
    if let Value::Array(arr) = target
        && let Ok(idx) = first.parse::<usize>()
        && idx < arr.len()
    {
        if rest.is_empty() {
            arr[idx] = value;
            return true;
        }
        return set_nested(&mut arr[idx], rest, value);
    }
    if !matches!(target, Value::Object(_)) {
        *target = Value::Object(BTreeMap::new());
    }
    if let Value::Object(map) = target {
        if !map.contains_key(first) && map.len() >= MAX_COLLECTION_LEN {
            return false;
        }
        if rest.is_empty() {
            map.insert(first.clone(), value);
            return true;
        }
        let child = map
            .entry(first.clone())
            .or_insert_with(|| Value::Object(BTreeMap::new()));
        return set_nested(child, rest, value);
    }
    false
}
