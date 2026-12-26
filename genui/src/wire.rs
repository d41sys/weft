//! Neutral Weft JSON surface stream translator (`WireSession`, `WireMessage`, `SurfaceActionEvent`).
//!
//! Translates declarative JSONL surface frames (adjacency-list components + JSON Pointer data
//! models + first-paint `BeginRendering` gate) directly into [`UiTree`] and [`StateStore`] with
//! hard pre-allocation bounds and 3-color cycle detection.

use std::collections::BTreeMap;

use crate::ast::{
    Diagnostic, DiagnosticKind, MAX_COLLECTION_LEN, MAX_DEPTH, MAX_EVAL_STEPS,
    MAX_EVAL_VALUE_BYTES, MAX_EVAL_VALUE_NODES, MAX_NODES, MAX_PATH_DEPTH, MAX_STRING_BYTES,
    ParserLimits, StatePath,
};
use crate::eval::{PropValue, UiNode, UiNodeKind, UiTree};
use crate::store::{StateStore, Value};

/// Maximum accepted wire JSON line/payload size in bytes (1 MiB).
pub const MAX_WIRE_BYTES: usize = 1024 * 1024;
/// Maximum simultaneously active wire surfaces in one [`WireSession`].
pub const MAX_WIRE_SURFACES: usize = 32;
/// Maximum cumulative component property bytes stored per surface (2 MiB).
pub const MAX_SURFACE_PROP_BYTES: usize = 2 * 1024 * 1024;

/// Template binding iterating over a data-model array to instantiate repeated child nodes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WireTemplate {
    /// JSON Pointer path into the surface's data model (e.g. `"/items"`).
    pub data_binding: String,
    /// Template component id to instantiate per array element.
    pub component_id: String,
}

/// One flat adjacency-list component record in a wire `UpdateComponents` frame.
#[derive(Clone, Debug, PartialEq)]
pub struct WireComponent {
    /// Unique component id within its surface.
    pub id: String,
    /// Component kind name (e.g. `"Card"`, `"Text"`, `"Stack"`).
    pub kind: String,
    /// Raw JSON props map (may contain `{ "path": "/..." }` bindings).
    pub props: BTreeMap<String, serde_json::Value>,
    /// Ordered child component ids (populated from `child` or `children`).
    pub children: Vec<String>,
    /// Optional repeating template child binding.
    pub template: Option<WireTemplate>,
}

/// Incoming JSON surface message envelope.
#[derive(Clone, Debug, PartialEq)]
pub enum WireMessage {
    /// Initializes a surface container with an optional catalog identifier.
    CreateSurface {
        /// Surface identifier.
        surface_id: String,
        /// Optional component catalog identifier.
        catalog_id: Option<String>,
    },
    /// Registers or patches flat adjacency-list component nodes for a surface.
    UpdateComponents {
        /// Target surface identifier.
        surface_id: String,
        /// Component records to insert or replace.
        components: Vec<WireComponent>,
    },
    /// Seeds or patches reactive state at a JSON Pointer path (`"/"` or `"/a/b"`).
    UpdateDataModel {
        /// Target surface identifier.
        surface_id: String,
        /// RFC 6901 JSON Pointer path.
        path: String,
        /// New JSON payload at `path`.
        value: serde_json::Value,
    },
    /// Releases the first-paint buffering gate and sets the surface's root node id.
    BeginRendering {
        /// Target surface identifier.
        surface_id: String,
        /// Root component id to materialize.
        root: String,
    },
    /// Tears down a surface and frees its state and component table.
    DeleteSurface {
        /// Surface identifier to remove.
        surface_id: String,
    },
}

/// Outbound client interaction event sent back to a surface host.
#[derive(Clone, Debug, PartialEq)]
pub struct SurfaceActionEvent {
    /// Surface where the action originated.
    pub surface_id: String,
    /// Component id that triggered the action.
    pub source_component_id: String,
    /// Action name.
    pub action_name: String,
    /// Resolved context map.
    pub context: serde_json::Map<String, serde_json::Value>,
}

/// Errors produced when decoding or applying wire JSON messages.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WireError {
    /// Raw JSON line exceeded [`MAX_WIRE_BYTES`].
    PayloadTooLarge,
    /// Active surfaces exceeded [`MAX_WIRE_SURFACES`].
    SurfaceLimitExceeded,
    /// Surface component table exceeded [`MAX_NODES`].
    NodeLimitExceeded,
    /// Surface property storage or state store exceeded its memory budget.
    MemoryLimitExceeded,
    /// Malformed JSON or missing required fields.
    InvalidJson(String),
    /// Envelope did not contain a recognized surface message key.
    UnknownMessage,
    /// Invalid or overly deep JSON Pointer path.
    InvalidPointer(String),
}

/// Decodes a single JSONL line into a [`WireMessage`], enforcing [`MAX_WIRE_BYTES`] BEFORE
/// allocating any JSON structures.
pub fn decode_line(line: &str) -> Result<WireMessage, WireError> {
    if line.len() > MAX_WIRE_BYTES {
        return Err(WireError::PayloadTooLarge);
    }
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return Err(WireError::UnknownMessage);
    }
    let root: serde_json::Value =
        serde_json::from_str(trimmed).map_err(|e| WireError::InvalidJson(e.to_string()))?;
    let Some(obj) = root.as_object() else {
        return Err(WireError::InvalidJson("expected JSON object".to_string()));
    };

    if let Some(payload) = obj
        .get("createSurface")
        .and_then(serde_json::Value::as_object)
    {
        let surface_id = req_str(payload, "surfaceId")?;
        let catalog_id = payload
            .get("catalogId")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string);
        return Ok(WireMessage::CreateSurface {
            surface_id,
            catalog_id,
        });
    }

    if let Some(payload) = obj
        .get("updateComponents")
        .or_else(|| obj.get("surfaceUpdate"))
        .and_then(serde_json::Value::as_object)
    {
        let surface_id = req_str(payload, "surfaceId")?;
        let raw_list = payload
            .get("components")
            .and_then(serde_json::Value::as_array)
            .ok_or_else(|| WireError::InvalidJson("missing components array".to_string()))?;
        if raw_list.len() > MAX_NODES {
            return Err(WireError::NodeLimitExceeded);
        }
        let mut components = Vec::with_capacity(raw_list.len());
        for entry in raw_list {
            components.push(decode_component(entry)?);
        }
        return Ok(WireMessage::UpdateComponents {
            surface_id,
            components,
        });
    }

    if let Some(payload) = obj
        .get("updateDataModel")
        .or_else(|| obj.get("dataModelUpdate"))
        .and_then(serde_json::Value::as_object)
    {
        let surface_id = req_str(payload, "surfaceId")?;
        let path = payload
            .get("path")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("/")
            .to_string();
        // Validate pointer syntax and depth early.
        StatePath::from_json_pointer(&path, MAX_PATH_DEPTH).map_err(WireError::InvalidPointer)?;
        let value = payload
            .get("value")
            .or_else(|| payload.get("contents"))
            .cloned()
            .unwrap_or(serde_json::Value::Null);
        return Ok(WireMessage::UpdateDataModel {
            surface_id,
            path,
            value,
        });
    }

    if let Some(payload) = obj
        .get("beginRendering")
        .and_then(serde_json::Value::as_object)
    {
        let surface_id = req_str(payload, "surfaceId")?;
        let root_id = req_str(payload, "root")?;
        return Ok(WireMessage::BeginRendering {
            surface_id,
            root: root_id,
        });
    }

    if let Some(payload) = obj
        .get("deleteSurface")
        .and_then(serde_json::Value::as_object)
    {
        let surface_id = req_str(payload, "surfaceId")?;
        return Ok(WireMessage::DeleteSurface { surface_id });
    }

    Err(WireError::UnknownMessage)
}

fn req_str(
    obj: &serde_json::Map<String, serde_json::Value>,
    key: &str,
) -> Result<String, WireError> {
    obj.get(key)
        .and_then(serde_json::Value::as_str)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .ok_or_else(|| WireError::InvalidJson(format!("missing required string '{key}'")))
}

fn decode_component(entry: &serde_json::Value) -> Result<WireComponent, WireError> {
    let Some(obj) = entry.as_object() else {
        return Err(WireError::InvalidJson(
            "component entry must be an object".to_string(),
        ));
    };
    let id = req_str(obj, "id")?;

    let (kind, raw_props) =
        if let Some(comp_map) = obj.get("component").and_then(serde_json::Value::as_object) {
            let Some((k, v)) = comp_map.iter().next() else {
                return Err(WireError::InvalidJson(
                    "empty component wrapper object".to_string(),
                ));
            };
            let props_map = v.as_object().cloned().unwrap_or_default();
            (k.clone(), props_map)
        } else {
            let kind = req_str(obj, "kind")?;
            let props_map = obj
                .get("props")
                .and_then(serde_json::Value::as_object)
                .cloned()
                .unwrap_or_default();
            (kind, props_map)
        };

    let mut props = BTreeMap::new();
    let mut children = Vec::new();
    let mut template = None;

    // Extract explicit top-level `children` array if present.
    if let Some(arr) = obj.get("children").and_then(serde_json::Value::as_array) {
        for c in arr.iter().take(MAX_COLLECTION_LEN) {
            if let Some(cid) = c.as_str() {
                children.push(cid.to_string());
            }
        }
    }

    for (k, v) in raw_props.into_iter().take(MAX_COLLECTION_LEN) {
        if k == "child" {
            if let Some(cid) = v.as_str() {
                children.push(cid.to_string());
            }
        } else if k == "children" {
            if let Some(arr) = v.as_array() {
                for c in arr.iter().take(MAX_COLLECTION_LEN) {
                    if let Some(cid) = c.as_str() {
                        children.push(cid.to_string());
                    }
                }
            } else if let Some(ch_obj) = v.as_object() {
                if let Some(list) = ch_obj
                    .get("explicitList")
                    .and_then(serde_json::Value::as_array)
                {
                    for c in list.iter().take(MAX_COLLECTION_LEN) {
                        if let Some(cid) = c.as_str() {
                            children.push(cid.to_string());
                        }
                    }
                }
                if let Some(tpl) = ch_obj
                    .get("template")
                    .and_then(serde_json::Value::as_object)
                    && let (Some(binding), Some(cid)) = (
                        tpl.get("dataBinding")
                            .or_else(|| tpl.get("data_binding"))
                            .and_then(serde_json::Value::as_str),
                        tpl.get("componentId")
                            .or_else(|| tpl.get("component_id"))
                            .and_then(serde_json::Value::as_str),
                    )
                {
                    template = Some(WireTemplate {
                        data_binding: binding.to_string(),
                        component_id: cid.to_string(),
                    });
                }
            }
        } else if k == "template"
            && let Some(tpl) = v.as_object()
            && let (Some(binding), Some(cid)) = (
                tpl.get("dataBinding")
                    .or_else(|| tpl.get("data_binding"))
                    .and_then(serde_json::Value::as_str),
                tpl.get("componentId")
                    .or_else(|| tpl.get("component_id"))
                    .and_then(serde_json::Value::as_str),
            )
        {
            template = Some(WireTemplate {
                data_binding: binding.to_string(),
                component_id: cid.to_string(),
            });
        } else {
            props.insert(k, v);
        }
    }

    Ok(WireComponent {
        id,
        kind,
        props,
        children,
        template,
    })
}

#[derive(Clone, Debug, Default)]
struct WireSurface {
    catalog_id: Option<String>,
    components: BTreeMap<String, WireComponent>,
    prop_bytes: usize,
    store: StateStore,
    root_id: Option<String>,
}

fn estimate_json_bytes(val: &serde_json::Value, depth: usize) -> usize {
    if depth > MAX_DEPTH {
        return 32;
    }
    match val {
        serde_json::Value::Null | serde_json::Value::Bool(_) | serde_json::Value::Number(_) => 16,
        serde_json::Value::String(s) => s.len().saturating_add(24),
        serde_json::Value::Array(items) => items
            .iter()
            .take(MAX_COLLECTION_LEN)
            .fold(24usize, |acc, it| {
                acc.saturating_add(estimate_json_bytes(it, depth + 1))
            }),
        serde_json::Value::Object(map) => {
            map.iter()
                .take(MAX_COLLECTION_LEN)
                .fold(24usize, |acc, (k, v)| {
                    acc.saturating_add(k.len())
                        .saturating_add(24)
                        .saturating_add(estimate_json_bytes(v, depth + 1))
                })
        }
    }
}

fn estimate_component_bytes(comp: &WireComponent) -> usize {
    let mut total = comp
        .id
        .len()
        .saturating_add(comp.kind.len())
        .saturating_add(64);
    for cid in &comp.children {
        total = total.saturating_add(cid.len().saturating_add(24));
    }
    if let Some(tpl) = &comp.template {
        total = total
            .saturating_add(tpl.data_binding.len())
            .saturating_add(tpl.component_id.len())
            .saturating_add(48);
    }
    for (k, v) in &comp.props {
        total = total
            .saturating_add(k.len().saturating_add(24))
            .saturating_add(estimate_json_bytes(v, 0));
    }
    total
}

/// Stateful JSON surface session managing up to [`MAX_WIRE_SURFACES`] buffered surfaces.
///
/// Frames are buffered per surface until [`WireMessage::BeginRendering`] arrives, preventing flash
/// of incomplete content.
#[derive(Clone, Debug)]
pub struct WireSession {
    surfaces: BTreeMap<String, WireSurface>,
    limits: ParserLimits,
}

impl Default for WireSession {
    fn default() -> Self {
        Self::new()
    }
}

impl WireSession {
    /// Creates an empty wire session with default resource bounds.
    pub fn new() -> Self {
        Self::with_limits(ParserLimits::default())
    }

    /// Creates an empty wire session with explicit [`ParserLimits`].
    pub fn with_limits(limits: ParserLimits) -> Self {
        Self {
            surfaces: BTreeMap::new(),
            limits,
        }
    }

    /// Decodes and applies one JSONL line, returning the affected surface id on success.
    pub fn push_line(&mut self, line: &str) -> Result<Option<String>, WireError> {
        let msg = decode_line(line)?;
        let sid = match &msg {
            WireMessage::CreateSurface { surface_id, .. }
            | WireMessage::UpdateComponents { surface_id, .. }
            | WireMessage::UpdateDataModel { surface_id, .. }
            | WireMessage::BeginRendering { surface_id, .. }
            | WireMessage::DeleteSurface { surface_id } => surface_id.clone(),
        };
        self.apply(msg)?;
        Ok(Some(sid))
    }

    /// Applies an already-decoded [`WireMessage`] to the session state.
    pub fn apply(&mut self, msg: WireMessage) -> Result<(), WireError> {
        match msg {
            WireMessage::CreateSurface {
                surface_id,
                catalog_id,
            } => {
                let surface = self.ensure_surface(&surface_id)?;
                surface.catalog_id = catalog_id;
            }
            WireMessage::UpdateComponents {
                surface_id,
                components,
            } => {
                let max_nodes = self.limits.max_nodes.min(MAX_NODES);
                let surface = self.ensure_surface(&surface_id)?;
                for comp in components {
                    if !surface.components.contains_key(&comp.id)
                        && surface.components.len() >= max_nodes
                    {
                        return Err(WireError::NodeLimitExceeded);
                    }
                    let new_bytes = estimate_component_bytes(&comp);
                    let old_bytes = surface
                        .components
                        .get(&comp.id)
                        .map(estimate_component_bytes)
                        .unwrap_or(0);
                    let next_bytes = surface
                        .prop_bytes
                        .saturating_sub(old_bytes)
                        .saturating_add(new_bytes);
                    if next_bytes > MAX_SURFACE_PROP_BYTES {
                        return Err(WireError::MemoryLimitExceeded);
                    }
                    surface.components.insert(comp.id.clone(), comp);
                    surface.prop_bytes = next_bytes;
                }
            }
            WireMessage::UpdateDataModel {
                surface_id,
                path,
                value,
            } => {
                let parsed_path = StatePath::from_json_pointer(&path, MAX_PATH_DEPTH)
                    .map_err(WireError::InvalidPointer)?;
                let max_depth = self.limits.max_depth.min(MAX_DEPTH);
                let max_len = self.limits.max_collection_len.min(MAX_COLLECTION_LEN);
                let val = Value::from_json_bounded(&value, max_depth, max_len);
                let surface = self.ensure_surface(&surface_id)?;
                match parsed_path {
                    None => {
                        if let Value::Object(map) = val {
                            surface.store.replace_root_object(map);
                        }
                    }
                    Some(sp) => {
                        if !surface.store.try_set(&sp, val) {
                            return Err(WireError::MemoryLimitExceeded);
                        }
                    }
                }
            }
            WireMessage::BeginRendering { surface_id, root } => {
                let surface = self.ensure_surface(&surface_id)?;
                surface.root_id = Some(root);
            }
            WireMessage::DeleteSurface { surface_id } => {
                self.surfaces.remove(&surface_id);
            }
        }
        Ok(())
    }

    /// Returns `true` if `surface_id` exists and has received [`WireMessage::BeginRendering`].
    pub fn is_ready(&self, surface_id: &str) -> bool {
        self.surfaces
            .get(surface_id)
            .is_some_and(|s| s.root_id.is_some())
    }

    /// Returns the catalog id associated with `surface_id`, if any.
    pub fn catalog_id(&self, surface_id: &str) -> Option<&str> {
        self.surfaces
            .get(surface_id)
            .and_then(|s| s.catalog_id.as_deref())
    }

    /// Returns mutable access to a surface's [`StateStore`].
    pub fn store_mut(&mut self, surface_id: &str) -> Option<&mut StateStore> {
        self.surfaces.get_mut(surface_id).map(|s| &mut s.store)
    }

    /// Returns an iterator of active surface identifiers.
    pub fn surface_ids(&self) -> Vec<&str> {
        self.surfaces.keys().map(String::as_str).collect()
    }

    /// Materializes a ready surface into a [`UiTree`].
    ///
    /// Returns `None` if `surface_id` does not exist or has not yet received
    /// [`WireMessage::BeginRendering`].
    pub fn materialize(&self, surface_id: &str) -> Option<UiTree> {
        let surface = self.surfaces.get(surface_id)?;
        let root_id = surface.root_id.as_deref()?;

        let mut ctx = WireMatCtx {
            surface,
            limits: self.limits,
            colors: BTreeMap::new(),
            stack: Vec::new(),
            steps: 0,
            node_count: 0,
            value_bytes: 0,
            value_nodes: 0,
            diagnostics: Vec::new(),
            hit_step_limit: false,
            hit_node_limit: false,
            hit_memory_limit: false,
        };

        let root = ctx.materialize_id(root_id, None, 0);
        Some(UiTree {
            root: Some(root),
            incomplete: false,
            diagnostics: ctx.diagnostics,
            queries: BTreeMap::new(),
            mutations: BTreeMap::new(),
            node_count: ctx.node_count,
        })
    }

    fn ensure_surface(&mut self, surface_id: &str) -> Result<&mut WireSurface, WireError> {
        if !self.surfaces.contains_key(surface_id) {
            if self.surfaces.len() >= MAX_WIRE_SURFACES {
                return Err(WireError::SurfaceLimitExceeded);
            }
            self.surfaces
                .insert(surface_id.to_string(), WireSurface::default());
        }
        Ok(self
            .surfaces
            .get_mut(surface_id)
            .expect("surface inserted above"))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WireColor {
    Gray,
    Black,
}

struct WireMatCtx<'a> {
    surface: &'a WireSurface,
    limits: ParserLimits,
    colors: BTreeMap<String, WireColor>,
    stack: Vec<String>,
    steps: usize,
    node_count: usize,
    value_bytes: usize,
    value_nodes: usize,
    diagnostics: Vec<Diagnostic>,
    hit_step_limit: bool,
    hit_node_limit: bool,
    hit_memory_limit: bool,
}

impl<'a> WireMatCtx<'a> {
    fn record_memory_limit(&mut self) {
        if !self.hit_memory_limit {
            self.hit_memory_limit = true;
            self.diagnostics.push(Diagnostic::error(
                DiagnosticKind::MemoryLimit,
                None,
                format!(
                    "wire materialization exceeded memory budget ({} bytes / {} value nodes)",
                    self.limits.max_value_bytes.min(MAX_EVAL_VALUE_BYTES),
                    self.limits.max_value_nodes.min(MAX_EVAL_VALUE_NODES)
                ),
            ));
        }
    }

    fn charge_stats(&mut self, nodes: usize, bytes: usize) -> bool {
        if self.hit_memory_limit {
            return false;
        }
        let max_nodes = self.limits.max_value_nodes.min(MAX_EVAL_VALUE_NODES);
        let max_bytes = self.limits.max_value_bytes.min(MAX_EVAL_VALUE_BYTES);
        self.value_nodes = self.value_nodes.saturating_add(nodes);
        self.value_bytes = self.value_bytes.saturating_add(bytes);
        if self.value_nodes > max_nodes || self.value_bytes > max_bytes {
            self.record_memory_limit();
            return false;
        }
        true
    }

    fn materialize_id(&mut self, id: &str, scope_item: Option<&Value>, depth: usize) -> UiNode {
        if self.hit_memory_limit {
            return UiNode {
                id: Some(id.to_string()),
                kind: UiNodeKind::ErrorPlaceholder {
                    reason: "memory_limit".to_string(),
                },
            };
        }
        self.steps += 1;
        let step_cap = self.limits.max_eval_steps.min(MAX_EVAL_STEPS);
        if self.steps > step_cap {
            if !self.hit_step_limit {
                self.hit_step_limit = true;
                self.diagnostics.push(Diagnostic::error(
                    DiagnosticKind::EvalStepLimit,
                    None,
                    format!("wire materialization exceeded {step_cap} steps"),
                ));
            }
            return UiNode {
                id: Some(id.to_string()),
                kind: UiNodeKind::ErrorPlaceholder {
                    reason: "step_limit".to_string(),
                },
            };
        }

        let depth_cap = self.limits.max_depth.min(MAX_DEPTH);
        if depth > depth_cap {
            self.diagnostics.push(Diagnostic::error(
                DiagnosticKind::DepthLimit,
                None,
                format!("wire component nesting exceeded depth limit of {depth_cap}"),
            ));
            return UiNode {
                id: Some(id.to_string()),
                kind: UiNodeKind::ErrorPlaceholder {
                    reason: "depth_limit".to_string(),
                },
            };
        }

        if self.colors.get(id) == Some(&WireColor::Gray) {
            let mut path = Vec::new();
            if let Some(pos) = self.stack.iter().position(|s| s == id) {
                path.extend(self.stack[pos..].iter().cloned());
            }
            path.push(id.to_string());
            self.diagnostics.push(Diagnostic::error(
                DiagnosticKind::Cycle { path: path.clone() },
                None,
                format!("wire component cycle detected: {}", path.join(" -> ")),
            ));
            return UiNode {
                id: Some(id.to_string()),
                kind: UiNodeKind::ErrorPlaceholder {
                    reason: format!("cycle:{id}"),
                },
            };
        }

        let node_cap = self.limits.max_nodes.min(MAX_NODES);
        self.node_count += 1;
        if self.node_count > node_cap {
            if !self.hit_node_limit {
                self.hit_node_limit = true;
                self.diagnostics.push(Diagnostic::error(
                    DiagnosticKind::NodeLimit,
                    None,
                    format!("wire node count exceeded limit of {node_cap}"),
                ));
            }
            return UiNode {
                id: Some(id.to_string()),
                kind: UiNodeKind::ErrorPlaceholder {
                    reason: "node_limit".to_string(),
                },
            };
        }

        let Some(comp) = self.surface.components.get(id) else {
            self.diagnostics.push(Diagnostic::error(
                DiagnosticKind::UndefinedRef(id.to_string()),
                None,
                format!("missing wire component '{id}'"),
            ));
            return UiNode {
                id: Some(id.to_string()),
                kind: UiNodeKind::ErrorPlaceholder {
                    reason: format!("missing:{id}"),
                },
            };
        };

        self.colors.insert(id.to_string(), WireColor::Gray);
        self.stack.push(id.to_string());

        let mut props = BTreeMap::new();
        for (k, raw_v) in &comp.props {
            if self.hit_memory_limit {
                break;
            }
            let pv = self.resolve_prop_value(raw_v, scope_item);
            props.insert(k.clone(), pv);
        }

        let mut child_nodes = Vec::new();
        for cid in comp.children.iter().take(self.limits.max_collection_len) {
            if self.hit_step_limit || self.hit_node_limit || self.hit_memory_limit {
                break;
            }
            child_nodes.push(self.materialize_id(cid, scope_item, depth + 1));
        }

        if let Some(tpl) = &comp.template
            && !self.hit_memory_limit
        {
            let list_val = self.resolve_pointer(&tpl.data_binding, scope_item);
            if let Value::Array(items) = list_val {
                for item in items.iter().take(self.limits.max_collection_len) {
                    if self.hit_step_limit || self.hit_node_limit || self.hit_memory_limit {
                        break;
                    }
                    child_nodes.push(self.materialize_id(&tpl.component_id, Some(item), depth + 1));
                }
            }
        }

        if !child_nodes.is_empty() {
            props.insert("children".to_string(), PropValue::NodeList(child_nodes));
        }

        self.stack.pop();
        self.colors.insert(id.to_string(), WireColor::Black);

        UiNode {
            id: Some(comp.id.clone()),
            kind: UiNodeKind::Component {
                name: comp.kind.clone(),
                props,
                arg_count: 0,
            },
        }
    }

    fn resolve_prop_value(
        &mut self,
        raw: &serde_json::Value,
        scope_item: Option<&Value>,
    ) -> PropValue {
        if self.hit_memory_limit {
            return PropValue::Value(Value::Null);
        }
        if let Some(obj) = raw.as_object() {
            // Standard binding wrapper `{ "path": "/user/name" }` or `{ "literalString": "..." }`.
            if let Some(ptr) = obj.get("path").and_then(serde_json::Value::as_str) {
                let val = self.resolve_pointer(ptr, scope_item);
                if let Ok(Some(sp)) = StatePath::from_json_pointer(ptr, MAX_PATH_DEPTH) {
                    return PropValue::Binding {
                        path: sp,
                        value: val,
                    };
                }
                return PropValue::Value(val);
            }
            if let Some(s) = obj.get("literalString").and_then(serde_json::Value::as_str) {
                let cut = s.floor_char_boundary(s.len().min(MAX_STRING_BYTES));
                if !self.charge_stats(1, cut.saturating_add(32)) {
                    return PropValue::Value(Value::Null);
                }
                return PropValue::Value(Value::String(s[..cut].to_string()));
            }
            if let Some(n) = obj.get("literalNumber").and_then(serde_json::Value::as_f64) {
                if !self.charge_stats(1, 32) {
                    return PropValue::Value(Value::Null);
                }
                return PropValue::Value(Value::Number(n));
            }
            if let Some(b) = obj
                .get("literalBoolean")
                .and_then(serde_json::Value::as_bool)
            {
                if !self.charge_stats(1, 32) {
                    return PropValue::Value(Value::Null);
                }
                return PropValue::Value(Value::Bool(b));
            }
        }
        // Pre-check raw JSON weight before converting into a materialized Value.
        let est_bytes = estimate_json_bytes(raw, 0);
        if est_bytes > self.limits.max_value_bytes.min(MAX_EVAL_VALUE_BYTES) {
            self.record_memory_limit();
            return PropValue::Value(Value::Null);
        }
        let max_depth = self.limits.max_depth.min(MAX_DEPTH);
        let max_len = self.limits.max_collection_len.min(MAX_COLLECTION_LEN);
        let val = Value::from_json_bounded(raw, max_depth, max_len);
        let (nodes, bytes) = val.estimated_stats();
        if !self.charge_stats(nodes, bytes) {
            return PropValue::Value(Value::Null);
        }
        PropValue::Value(val)
    }

    fn resolve_pointer(&mut self, pointer: &str, scope_item: Option<&Value>) -> Value {
        if let Some(item) = scope_item
            && !pointer.starts_with('/')
        {
            let v = item.get_field(pointer);
            let (nodes, bytes) = v.estimated_stats();
            if !self.charge_stats(nodes, bytes) {
                return Value::Null;
            }
            return v;
        }
        match StatePath::from_json_pointer(pointer, MAX_PATH_DEPTH) {
            Ok(Some(sp)) => {
                let Some(vref) = self.surface.store.get_ref(&sp) else {
                    return Value::Null;
                };
                let (nodes, bytes) = vref.estimated_stats();
                if !self.charge_stats(nodes, bytes) {
                    return Value::Null;
                }
                vref.clone()
            }
            Ok(None) => {
                let est = self.surface.store.estimated_bytes();
                let count = self.surface.store.snapshot().len().saturating_add(1);
                if !self.charge_stats(count, est) {
                    return Value::Null;
                }
                Value::Object(self.surface.store.snapshot().clone())
            }
            Err(_) => Value::Null,
        }
    }
}
