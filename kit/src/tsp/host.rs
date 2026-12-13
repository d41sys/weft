//! Stateful Terminal Surface Protocol v1 host model: [`TspHostModel`] and [`TspNodeState`].
//!
//! Coordinates streaming [`ApcParser`] framing, [`TspDocument`] surface trees, synchronized
//! [`AnsiTerminalModel`] (`AnsiScreen`) state, bounded local widget UI state pruned on
//! `Close`/`Del`, cached stylesheets/blobs/sub-models, and a bounded outbound PTY event queue.

use std::collections::{BTreeMap, VecDeque};

use serde_json::{Map, Value};
use weft::Picture;
use weft_tsp::{
    AnsiScreen, ApcEvent, ApcParser, Base64Error, NodeKind, ReplayTape, ShellVizPresentation,
    SurfaceNode, TspDocument, TspVerb, WireDir, WireEvent, WireRecord, encode_event, sha256,
};

use crate::ansi_terminal::AnsiTerminalModel;
use crate::diff::DiffModel;
use crate::shell_viz::ShellVizModel;

use super::el::{
    ScopedStyleSheet, collect_el_defaults, collect_el_defaults_for_form, parse_el_json,
    parse_el_tree, parse_scoped_css,
};

/// Maximum number of encoded outbound PTY frames retained in [`TspHostModel`].
pub const MAX_OUTBOUND_EVENTS: usize = 256;

/// Maximum number of per-node local UI state entries retained in [`TspHostModel`].
pub const MAX_UI_STATE_ENTRIES: usize = 4_096;

/// Maximum decoded image [`Picture`] handles cached from verified session blobs.
pub const MAX_CACHED_PICTURES: usize = 64;

/// Maximum cached [`ShellVizModel`] / [`DiffModel`] sub-models retained across open surfaces.
pub const MAX_CACHED_SUBMODELS: usize = 64;

/// Ephemeral host-side UI interaction state for one node `(surface_id, node_id)`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TspNodeState {
    /// Scroll offset in logical pixels for scrollable containers.
    pub scroll_y: Option<f64>,
    /// Collapsed/expanded override for disclosures, tree items, and tool cards.
    pub collapsed: Option<bool>,
    /// Single selected option or row identifier.
    pub selected: Option<String>,
    /// Multi-selected identifiers (for checklists, multi-choice wizards, etc.).
    pub selected_list: Vec<String>,
    /// Current edited text value for `Input`, `TextArea`, `Combobox`, and `CommandPalette`.
    pub text_value: Option<String>,
    /// Current boolean toggle value for `Toggle`, `Switch`, and `Checkbox`.
    pub bool_value: Option<bool>,
    /// Current numeric value for `Slider` or step index.
    pub num_value: Option<f64>,
    /// Active tab or segment index.
    pub active_tab: Option<usize>,
    /// Open/closed overlay state for `Select`, `Combobox`, `Popover`, and `Dialog`.
    pub open: Option<bool>,
    /// Bundled `<form>` field values keyed by field `name` for allowlisted `el` forms.
    pub form_values: BTreeMap<String, Value>,
}

/// Complete host session model driving [`super::view::TerminalSurfaces`].
///
/// Feeds raw PTY bytes through [`ApcParser`], routes non-TSP terminal bytes into
/// [`AnsiTerminalModel`] (owning [`AnsiScreen`]), applies decoded TSP messages to
/// [`TspDocument`], keeps local interactive widget state bounded and pruned on `Close`/`Del`,
/// and queues outbound APC replies (`hello`, `credit`, and `e` interaction events) for the PTY.
#[derive(Clone, Debug)]
pub struct TspHostModel {
    /// Streaming APC frame parser splitting TSP messages from terminal bytes.
    pub parser: ApcParser,
    /// Stateful TSP v1 document model holding surfaces, blobs, and stylesheets.
    pub document: TspDocument,
    /// Virtualized VT500/ANSI terminal model (owns the underlying [`AnsiScreen`]).
    pub terminal: AnsiTerminalModel,
    /// Currently prioritized surface identifier when multiple surfaces are open.
    pub active_surface: Option<String>,
    ui_state: BTreeMap<(String, String), TspNodeState>,
    outbound: VecDeque<Vec<u8>>,
    outbound_events: VecDeque<(String, WireEvent)>,
    parsed_sheets: BTreeMap<String, ScopedStyleSheet>,
    blob_pictures: BTreeMap<String, Picture>,
    shell_viz_models: BTreeMap<(String, String), ShellVizModel>,
    diff_models: BTreeMap<(String, String), (u64, DiffModel)>,
    fallback_shell_viz: ShellVizModel,
    fallback_diff: DiffModel,
    error_count: usize,
}

impl Default for TspHostModel {
    fn default() -> Self {
        Self::new(80, 24)
    }
}

impl TspHostModel {
    /// Creates a new [`TspHostModel`] with host terminal dimensions `(cols, rows)`.
    #[must_use]
    pub fn new(cols: u16, rows: u16) -> Self {
        let cols = cols.max(1);
        let rows = rows.max(1);
        Self {
            parser: ApcParser::new(),
            document: TspDocument::new(cols, rows),
            terminal: AnsiTerminalModel::new(usize::from(cols), usize::from(rows)),
            active_surface: None,
            ui_state: BTreeMap::new(),
            outbound: VecDeque::new(),
            outbound_events: VecDeque::new(),
            parsed_sheets: BTreeMap::new(),
            blob_pictures: BTreeMap::new(),
            shell_viz_models: BTreeMap::new(),
            diff_models: BTreeMap::new(),
            fallback_shell_viz: ShellVizModel::default(),
            fallback_diff: DiffModel::new("", ""),
            error_count: 0,
        }
    }

    /// Returns a shared reference to the underlying VT500/ANSI [`AnsiScreen`].
    #[must_use]
    pub fn ansi_screen(&self) -> &AnsiScreen {
        self.terminal.screen()
    }

    /// Returns the count of non-fatal APC or document errors observed in this session.
    #[must_use]
    pub fn error_count(&self) -> usize {
        self.error_count
    }

    /// Returns the number of queued outbound APC wire frames waiting to be drained.
    #[must_use]
    pub fn outbound_len(&self) -> usize {
        self.outbound.len()
    }

    /// Returns the number of local per-node UI state entries currently retained.
    #[must_use]
    pub fn ui_state_len(&self) -> usize {
        self.ui_state.len()
    }

    /// Feeds raw PTY bytes into the streaming [`ApcParser`], updating the ANSI screen,
    /// TSP document, cached stylesheets/blobs, and outbound reply queue.
    ///
    /// Returns the number of decoded [`ApcEvent`]s processed.
    pub fn feed_pty_bytes(&mut self, bytes: &[u8]) -> usize {
        let events = self.parser.feed(bytes);
        let count = events.len();
        self.process_apc_events(events);
        count
    }

    /// Flushes any trailing incomplete parser state at end-of-stream.
    pub fn flush_pty(&mut self) -> usize {
        let events = self.parser.flush();
        let count = events.len();
        self.process_apc_events(events);
        count
    }

    /// Feeds one recorded [`WireRecord`] into the host.
    ///
    /// Inbound (`WireDir::In`) records are decoded and fed through [`Self::feed_pty_bytes`].
    /// Outbound (`WireDir::Out`) records are ignored during replay.
    pub fn feed_tape_record(&mut self, record: &WireRecord) -> Result<usize, Base64Error> {
        let raw = record.payload_bytes()?;
        if record.dir == WireDir::In {
            Ok(self.feed_pty_bytes(&raw))
        } else {
            Ok(0)
        }
    }

    /// Replays all inbound records from `tape` in chronological order.
    pub fn feed_replay_tape(&mut self, tape: &ReplayTape) -> Result<usize, Base64Error> {
        let mut total = 0usize;
        for rec in &tape.records {
            total += self.feed_tape_record(rec)?;
        }
        Ok(total)
    }

    /// Resizes the host terminal dimensions and updates default `hello` handshake bounds.
    pub fn resize(&mut self, cols: u16, rows: u16) {
        let c = cols.max(1);
        let r = rows.max(1);
        self.document.default_cols = c;
        self.document.default_rows = r;
        self.terminal.resize(usize::from(c), usize::from(r));
    }

    /// Encodes and enqueues an outbound [`WireEvent`] (`e` frame) for `surface_id`, enforcing
    /// [`MAX_OUTBOUND_EVENTS`] by evicting the oldest queued entry when full.
    pub fn emit_event(&mut self, surface_id: &str, event: WireEvent) {
        let frame = encode_event(surface_id, &event);
        self.push_outbound_frame(frame);
        if self.outbound_events.len() >= MAX_OUTBOUND_EVENTS {
            self.outbound_events.pop_front();
        }
        self.outbound_events
            .push_back((surface_id.to_string(), event));
    }

    /// Drains all queued outbound APC wire byte frames ready to write to the PTY.
    pub fn drain_outbound(&mut self) -> Vec<Vec<u8>> {
        self.outbound.drain(..).collect()
    }

    /// Drains all decoded outbound `(surface_id, WireEvent)` records emitted via
    /// [`Self::emit_event`].
    pub fn drain_outbound_events(&mut self) -> Vec<(String, WireEvent)> {
        self.outbound_events.drain(..).collect()
    }

    /// Returns a shared reference to the local UI state for `(surface_id, node_id)`.
    #[must_use]
    pub fn get_state(&self, surface_id: &str, node_id: &str) -> Option<&TspNodeState> {
        self.ui_state
            .get(&(surface_id.to_string(), node_id.to_string()))
    }

    /// Mutates or inserts local UI state for `(surface_id, node_id)`, bounded by
    /// [`MAX_UI_STATE_ENTRIES`].
    pub fn set_state(
        &mut self,
        surface_id: &str,
        node_id: &str,
        f: impl FnOnce(&mut TspNodeState),
    ) {
        let key = (surface_id.to_string(), node_id.to_string());
        if !self.ui_state.contains_key(&key) {
            if self.ui_state.len() >= MAX_UI_STATE_ENTRIES {
                // Prune stale entries first; if still full, refuse unbounded growth.
                self.prune_all_orphans();
                if self.ui_state.len() >= MAX_UI_STATE_ENTRIES {
                    return;
                }
            }
            self.ui_state.insert(key.clone(), TspNodeState::default());
        }
        if let Some(entry) = self.ui_state.get_mut(&key) {
            f(entry);
        }
    }

    /// Prunes all local UI state and cached sub-models belonging to `surface_id`.
    pub fn prune_surface_state(&mut self, surface_id: &str) {
        self.ui_state.retain(|(sid, _), _| sid != surface_id);
        self.shell_viz_models
            .retain(|(sid, _), _| sid != surface_id);
        self.diff_models.retain(|(sid, _), _| sid != surface_id);
    }

    /// Prunes local UI state entries for nodes that no longer exist on `surface_id` (for
    /// example after [`weft_tsp::FrameOp::Del`]).
    pub fn prune_missing_nodes(&mut self, surface_id: &str) {
        let Some(surface) = self.document.surfaces.get(surface_id) else {
            self.prune_surface_state(surface_id);
            return;
        };
        self.ui_state.retain(|(sid, nid), _| {
            if sid != surface_id {
                return true;
            }
            // Keep exact surface nodes plus scoped `el:` / `radio:` sub-keys owned by live nodes.
            if surface.nodes.contains_key(nid) {
                return true;
            }
            if let Some((owner, _)) = nid.split_once(":el:") {
                return surface.nodes.contains_key(owner);
            }
            if nid.starts_with("radio:") {
                return !surface.nodes.is_empty();
            }
            false
        });
        self.shell_viz_models
            .retain(|(sid, nid), _| sid != surface_id || surface.nodes.contains_key(nid));
        self.diff_models
            .retain(|(sid, nid), _| sid != surface_id || surface.nodes.contains_key(nid));
    }

    /// Returns all currently parsed session stylesheets in deterministic key order.
    #[must_use]
    pub fn parsed_stylesheets(&self) -> Vec<&ScopedStyleSheet> {
        self.parsed_sheets.values().collect()
    }

    /// Looks up a decoded [`Picture`] strictly from verified blobs in [`TspDocument::blobs`].
    ///
    /// Never reads ambient filesystem paths or performs network requests.
    #[must_use]
    pub fn resolve_blob_picture(&self, spec: &str) -> Option<Picture> {
        let digest = sha256::parse_digest(spec)?;
        let hex = sha256::to_hex(&digest);
        if let Some(pic) = self.blob_pictures.get(&hex) {
            return Some(pic.clone());
        }
        let entry = self.document.blobs.get(&hex)?;
        if entry.mime.starts_with("image/") {
            Some(Picture::from_bytes(entry.bytes.clone()))
        } else {
            None
        }
    }

    /// Collects current input values from all descendants of a `NodeKind::Form` node into a
    /// JSON object ready for [`WireEvent::Submit`].
    #[must_use]
    pub fn collect_form_values(&self, surface_id: &str, form_node_id: &str) -> Value {
        let mut out = Map::new();
        let Some(surface) = self.document.surfaces.get(surface_id) else {
            return Value::Object(out);
        };
        let mut stack = vec![form_node_id.to_string()];
        let mut visited = 0usize;
        while let Some(cur_id) = stack.pop() {
            visited += 1;
            if visited > 1_500 {
                break;
            }
            let Some(node) = surface.nodes.get(&cur_id) else {
                continue;
            };
            let field_name = node
                .props
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or(&node.id)
                .to_string();
            let ui = self.get_state(surface_id, &node.id);
            match node.kind {
                NodeKind::Input | NodeKind::TextArea | NodeKind::Combobox => {
                    let val = ui
                        .and_then(|s| s.text_value.clone())
                        .or_else(|| {
                            node.props
                                .get("value")
                                .and_then(Value::as_str)
                                .map(str::to_string)
                        })
                        .unwrap_or_else(|| node.text.clone());
                    out.insert(field_name, Value::String(val));
                }
                NodeKind::Checkbox | NodeKind::Switch | NodeKind::Toggle => {
                    let val = ui
                        .and_then(|s| s.bool_value)
                        .or_else(|| node.props.get("checked").and_then(Value::as_bool))
                        .or_else(|| node.props.get("value").and_then(Value::as_bool))
                        .unwrap_or(false);
                    out.insert(field_name, Value::Bool(val));
                }
                NodeKind::Radio | NodeKind::RadioGroup | NodeKind::Select | NodeKind::Segmented => {
                    if let Some(sel) = ui.and_then(|s| s.selected.clone()).or_else(|| {
                        node.props
                            .get("value")
                            .and_then(Value::as_str)
                            .map(str::to_string)
                    }) {
                        out.insert(field_name, Value::String(sel));
                    }
                }
                NodeKind::Slider => {
                    let v = ui
                        .and_then(|s| s.num_value)
                        .or_else(|| node.props.get("value").and_then(Value::as_f64))
                        .unwrap_or(0.0);
                    out.insert(field_name, Value::from(v));
                }
                _ => {}
            }
            for child in &node.children {
                stack.push(child.clone());
            }
        }
        // Merge any `el` form fields stored under this form node.
        if let Some(st) = self.get_state(surface_id, form_node_id) {
            for (k, v) in &st.form_values {
                out.insert(k.clone(), v.clone());
            }
        }
        Value::Object(out)
    }

    /// Collects bundled field values for an allowlisted `el` `<form>` identified by `form_id`.
    #[must_use]
    pub fn collect_el_form_values(&self, surface_id: &str, form_id: &str) -> Value {
        let mut out = Map::new();
        // Seed defaults from the matching `<form id="form_id">` when present, else any `el` tree.
        if let Some(surface) = self.document.surfaces.get(surface_id) {
            let mut matched = false;
            for node in surface.nodes.values() {
                if let Some(parsed) = parse_node_el(node)
                    && collect_el_defaults_for_form(&parsed, form_id, &mut out, 1)
                {
                    matched = true;
                    break;
                }
            }
            if !matched {
                for node in surface.nodes.values() {
                    if let Some(parsed) = parse_node_el(node) {
                        collect_el_defaults(&parsed, &mut out, 1);
                    }
                }
            }
        }
        if let Some(st) = self.get_state(surface_id, form_id) {
            for (k, v) in &st.form_values {
                out.insert(k.clone(), v.clone());
            }
        }
        Value::Object(out)
    }

    /// Returns a cached [`ShellVizModel`] for `(surface_id, node_id)`, if initialized.
    #[must_use]
    pub(crate) fn shell_viz_model(
        &self,
        surface_id: &str,
        node_id: &str,
    ) -> Option<&ShellVizModel> {
        self.shell_viz_models
            .get(&(surface_id.to_string(), node_id.to_string()))
    }

    /// Returns a mutable [`ShellVizModel`] for `(surface_id, node_id)`, falling back cleanly
    /// if the node was pruned before a delayed callback fired.
    pub(crate) fn shell_viz_model_mut(
        &mut self,
        surface_id: &str,
        node_id: &str,
    ) -> &mut ShellVizModel {
        let key = (surface_id.to_string(), node_id.to_string());
        if self.shell_viz_models.contains_key(&key) {
            self.shell_viz_models
                .get_mut(&key)
                .expect("verified present")
        } else {
            &mut self.fallback_shell_viz
        }
    }

    /// Returns a cached [`DiffModel`] for `(surface_id, node_id)`, if initialized.
    #[must_use]
    pub(crate) fn diff_model(&self, surface_id: &str, node_id: &str) -> Option<&DiffModel> {
        self.diff_models
            .get(&(surface_id.to_string(), node_id.to_string()))
            .map(|(_, m)| m)
    }

    /// Returns a mutable [`DiffModel`] for `(surface_id, node_id)`, falling back cleanly if the
    /// node was pruned before a delayed fold callback fired.
    pub(crate) fn diff_model_mut(&mut self, surface_id: &str, node_id: &str) -> &mut DiffModel {
        let key = (surface_id.to_string(), node_id.to_string());
        if self.diff_models.contains_key(&key) {
            &mut self.diff_models.get_mut(&key).expect("verified present").1
        } else {
            &mut self.fallback_diff
        }
    }

    fn process_apc_events(&mut self, events: Vec<ApcEvent>) {
        for ev in events {
            match ev {
                ApcEvent::TerminalBytes(bytes) => {
                    self.terminal.feed_bytes(&bytes);
                }
                ApcEvent::Message(msg) => {
                    let verb = msg.parsed_verb();
                    let sid_hint = msg.param("s").map(str::to_string);
                    let sheet_id = msg.param("id").unwrap_or("default").to_string();
                    let blob_sha = msg
                        .param("sha256")
                        .or_else(|| msg.param("id"))
                        .map(str::to_string);

                    match self.document.apply_message(&msg) {
                        Ok(replies) => {
                            for reply in replies {
                                self.push_outbound_frame(reply);
                            }
                            match verb {
                                Some(TspVerb::Open) => {
                                    if let Some(sid) = sid_hint.or_else(|| {
                                        serde_json::from_slice::<Value>(&msg.body).ok().and_then(
                                            |v| {
                                                v.get("id")
                                                    .and_then(Value::as_str)
                                                    .map(str::to_string)
                                            },
                                        )
                                    }) {
                                        self.active_surface = Some(sid);
                                    }
                                }
                                Some(TspVerb::Frame) => {
                                    let sid = sid_hint.unwrap_or_else(|| "default".to_string());
                                    self.prune_missing_nodes(&sid);
                                    self.sync_surface_submodels(&sid);
                                }
                                Some(TspVerb::StyleSheet) => {
                                    if let Some(src) = self.document.stylesheets.get(&sheet_id)
                                        && let Ok(parsed) = parse_scoped_css(src)
                                    {
                                        self.parsed_sheets.insert(sheet_id, parsed);
                                    }
                                }
                                Some(TspVerb::Blob) => {
                                    if let Some(spec) = blob_sha
                                        && let Some(digest) = sha256::parse_digest(&spec)
                                    {
                                        let hex = sha256::to_hex(&digest);
                                        if let Some(entry) = self.document.blobs.get(&hex)
                                            && entry.mime.starts_with("image/")
                                            && (self.blob_pictures.contains_key(&hex)
                                                || self.blob_pictures.len() < MAX_CACHED_PICTURES)
                                        {
                                            self.blob_pictures.insert(
                                                hex,
                                                Picture::from_bytes(entry.bytes.clone()),
                                            );
                                        }
                                    }
                                }
                                Some(TspVerb::Close) => {
                                    let sid = sid_hint.unwrap_or_else(|| "default".to_string());
                                    self.prune_surface_state(&sid);
                                    if self.active_surface.as_deref() == Some(sid.as_str()) {
                                        self.active_surface =
                                            self.document.surfaces.keys().next().cloned();
                                    }
                                }
                                Some(TspVerb::Query) | None => {}
                            }
                        }
                        Err(_) => {
                            self.error_count = self.error_count.saturating_add(1);
                        }
                    }
                }
                ApcEvent::Error(_) => {
                    self.error_count = self.error_count.saturating_add(1);
                }
            }
        }
    }

    fn push_outbound_frame(&mut self, frame: Vec<u8>) {
        if self.outbound.len() >= MAX_OUTBOUND_EVENTS {
            self.outbound.pop_front();
        }
        self.outbound.push_back(frame);
    }

    fn prune_all_orphans(&mut self) {
        let sids: Vec<String> = self.document.surfaces.keys().cloned().collect();
        self.ui_state
            .retain(|(sid, _), _| self.document.surfaces.contains_key(sid));
        for sid in sids {
            self.prune_missing_nodes(&sid);
        }
    }

    /// Synchronizes cached [`ShellVizModel`] and [`DiffModel`] entries for nodes on `surface_id`.
    pub fn sync_surface_submodels(&mut self, surface_id: &str) {
        let Some(surface) = self.document.surfaces.get(surface_id) else {
            return;
        };
        let mut sv_updates: Vec<(String, ShellVizPresentation)> = Vec::new();
        let mut diff_updates: Vec<(String, u64, String, String)> = Vec::new();

        for node in surface.nodes.values() {
            match node.kind {
                NodeKind::ShellViz => {
                    if let Some(pres) = parse_shell_viz_prop(node) {
                        sv_updates.push((node.id.clone(), pres));
                    }
                }
                NodeKind::Diff => {
                    let (old, new) = extract_diff_sides(node);
                    let sig = hash_pair(&old, &new);
                    diff_updates.push((node.id.clone(), sig, old, new));
                }
                _ => {}
            }
        }

        for (nid, pres) in sv_updates {
            let key = (surface_id.to_string(), nid);
            if let Some(existing) = self.shell_viz_models.get_mut(&key) {
                if existing.presentation() != &pres {
                    *existing = ShellVizModel::new(pres);
                }
            } else if self.shell_viz_models.len() < MAX_CACHED_SUBMODELS {
                self.shell_viz_models.insert(key, ShellVizModel::new(pres));
            }
        }

        for (nid, sig, old, new) in diff_updates {
            let key = (surface_id.to_string(), nid);
            let needs_update = self
                .diff_models
                .get(&key)
                .is_none_or(|(prev_sig, _)| *prev_sig != sig);
            if needs_update
                && (self.diff_models.contains_key(&key)
                    || self.diff_models.len() < MAX_CACHED_SUBMODELS)
            {
                self.diff_models
                    .insert(key, (sig, DiffModel::new(&old, &new)));
            }
        }
    }
}

pub(crate) fn parse_node_el(node: &SurfaceNode) -> Option<super::el::ElNode> {
    if let Some(val) = node.props.get("el") {
        if let Some(s) = val.as_str() {
            return parse_el_tree(s).ok();
        }
        return parse_el_json(val).ok();
    }
    if let Some(s) = node.props.get("html").and_then(Value::as_str) {
        return parse_el_tree(s).ok();
    }
    None
}

pub(crate) fn parse_shell_viz_prop(node: &SurfaceNode) -> Option<ShellVizPresentation> {
    if let Some(val) = node.props.get("presentation")
        && let Ok(pres) = ShellVizPresentation::from_json(val)
    {
        return Some(pres);
    }
    let mut obj = Map::new();
    for (k, v) in &node.props {
        obj.insert(k.clone(), v.clone());
    }
    if obj.contains_key("rows") {
        ShellVizPresentation::from_json(&Value::Object(obj)).ok()
    } else {
        None
    }
}

pub(crate) fn extract_diff_sides(node: &SurfaceNode) -> (String, String) {
    let old = node
        .props
        .get("old")
        .or_else(|| node.props.get("before"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let new = node
        .props
        .get("new")
        .or_else(|| node.props.get("after"))
        .and_then(Value::as_str)
        .unwrap_or(node.text.as_str())
        .to_string();
    (old, new)
}

fn hash_pair(a: &str, b: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in a.as_bytes().iter().chain(&[0xff]).chain(b.as_bytes()) {
        h ^= u64::from(*byte);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}
