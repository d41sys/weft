//! Stateful [`GenUiSession`], caller-supplied [`GenUiLabels`], and native [`GenUiView`] renderer.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use weft::{Act, Align, Builtin, Cx, El, Key, Role, col, el, icon, row, text};
use weft_genui::{
    ActionError, ActionSpec, FieldRules, GenUiEvent, GenUiLibrary, GenUiStream, MAX_STORE_VARS,
    ParserLimits, StatePath, StateStore, UiNode, UiNodeKind, UiTree, ValidationErrorKind, Value,
    WireError, WireSession, evaluate, execute_action, safe_open_url, validate_form,
};

use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::look::{Handler, tone_ink};
use crate::progress::Skeleton;

use super::library::{render_component, standard_kit_library};

/// Hard per-frame cap on rendered UI nodes inside a single [`GenUiView`].
pub const MAX_RENDER_NODES: usize = 1_000;

/// Hard per-frame cap on recursive render nesting depth inside a single [`GenUiView`].
pub const MAX_RENDER_DEPTH: usize = 32;

/// Maximum number of interactive events retained in [`GenUiSession::action_log`].
pub const MAX_ACTION_LOG: usize = 256;

/// Maximum local UI widget state entries tracked per map in [`GenUiSession`].
const MAX_LOCAL_UI_ENTRIES: usize = 128;

/// Interactive event dispatched by a [`GenUiView`] session in response to user actions.
#[derive(Clone, Debug, PartialEq)]
pub enum GenUiActionEvent {
    /// Assistant message submitted via `@ToAssistant` or a `FollowUpItem` chip.
    ToAssistant {
        /// Prompt or message body.
        message: String,
        /// Optional structured context payload.
        context: Option<Value>,
        /// Snapshot of current form values at trigger time.
        form_values: BTreeMap<String, Value>,
    },
    /// Validated external URL requested via `@OpenUrl` (accepted by [`weft_genui::safe_open_url`]).
    OpenUrl {
        /// Sanitized `http://`, `https://`, or `mailto:` URL.
        url: String,
    },
    /// External URL rejected by [`weft_genui::safe_open_url`].
    BlockedUrl {
        /// Rejected raw URL string.
        raw_url: String,
    },
    /// Host tool call requested via `@CallTool` or `@Run` on a `Mutation`.
    ToolCall {
        /// Tool identifier.
        tool: String,
        /// Tool argument payload.
        args: Value,
    },
    /// Reactive state path updated via `@Set` or a two-way bound input.
    StateChanged {
        /// Updated state path.
        path: StatePath,
    },
    /// Reactive state reset via `@Reset` or a form reset button.
    StateReset,
    /// Declarative `Query` refresh requested via `@Run`.
    QueryRefreshed {
        /// Query symbol name.
        name: String,
    },
    /// Form submission succeeded after passing all field validation rules.
    FormSubmitted {
        /// Form identifier.
        form: String,
        /// Validated field values.
        values: BTreeMap<String, Value>,
    },
    /// Form submission blocked by field validation failures.
    FormValidationFailed {
        /// Form identifier.
        form: String,
        /// Number of fields with validation errors.
        error_count: usize,
    },
}

/// Caller-supplied localized labels and formatters for [`GenUiView`] and streaming
/// [`crate::GenUiRenderer`].
///
/// The kit never hardcodes English strings: apps construct [`GenUiLabels`] with localized strings
/// and formatting closures for their active locale.
#[derive(Clone)]
pub struct GenUiLabels {
    /// Accessible region label for the generative UI surface.
    pub region: String,
    /// Default label for a form submit button when the DSL omits `submit_label`.
    pub submit: String,
    /// Default label for a form reset button when the DSL omits `reset_label`.
    pub reset: String,
    /// Accessible label for a modal close button.
    pub close: String,
    /// Accessible label for a carousel previous-slide button.
    pub previous: String,
    /// Accessible label for a carousel next-slide button.
    pub next: String,
    /// Accessible label for streaming placeholder skeletons (`UiNodeKind::Pending`).
    pub loading: String,
    /// Fallback text shown when a list or table is empty and no `empty_text` prop was supplied.
    pub empty: String,
    /// Heading for the streaming DSL source pane in streaming studio mode.
    pub stream_heading: String,
    /// Heading for the rendered preview pane in streaming studio mode.
    pub preview_heading: String,
    /// Heading for the action event log pane in streaming studio mode.
    pub action_log_heading: String,
    /// Placeholder text shown when the action event log is empty.
    pub no_actions: String,
    /// Formats a token-savings comparison readout `(dsl_tokens, json_tokens, saved_pct)`.
    pub format_token_savings: Rc<dyn Fn(usize, usize, usize) -> String>,
    /// Formats a fallback message when a node references an unregistered component name.
    pub format_unknown_component: Rc<dyn Fn(&str) -> String>,
    /// Formats a placeholder error banner given the diagnostic reason string.
    pub format_error: Rc<dyn Fn(&str) -> String>,
    /// Formats a typed [`ValidationErrorKind`] into localized validation error copy.
    pub format_validation_error: Rc<dyn Fn(&ValidationErrorKind) -> String>,
    /// Formats a [`GenUiActionEvent`] into a single-line summary for the action log.
    pub format_action_event: Rc<dyn Fn(&GenUiActionEvent) -> String>,
}

impl Default for GenUiLabels {
    fn default() -> Self {
        Self {
            region: String::new(),
            submit: String::new(),
            reset: String::new(),
            close: String::new(),
            previous: String::new(),
            next: String::new(),
            loading: String::new(),
            empty: String::new(),
            stream_heading: String::new(),
            preview_heading: String::new(),
            action_log_heading: String::new(),
            no_actions: String::new(),
            format_token_savings: Rc::new(|dsl, json, pct| format!("{dsl}/{json} (-{pct}%)")),
            format_unknown_component: Rc::new(|name| format!("[{name}]")),
            format_error: Rc::new(|reason| reason.to_string()),
            format_validation_error: Rc::new(|kind| match kind {
                ValidationErrorKind::Required => "*".to_string(),
                ValidationErrorKind::InvalidEmail => "@".to_string(),
                ValidationErrorKind::InvalidUrl => "://".to_string(),
                ValidationErrorKind::NotANumber => "#".to_string(),
                ValidationErrorKind::BelowMin { min, .. } => format!(">={min}"),
                ValidationErrorKind::AboveMax { max, .. } => format!("<={max}"),
                ValidationErrorKind::TooShort { min_len, .. } => format!(">={min_len}"),
                ValidationErrorKind::TooLong { max_len, .. } => format!("<={max_len}"),
                ValidationErrorKind::PatternMismatch { pattern }
                | ValidationErrorKind::InvalidPattern { pattern } => format!("/{pattern}/"),
                ValidationErrorKind::InputTooLong { max_chars } => format!("<={max_chars}"),
            }),
            format_action_event: Rc::new(|ev| match ev {
                GenUiActionEvent::ToAssistant { message, .. } => message.clone(),
                GenUiActionEvent::OpenUrl { url } => url.clone(),
                GenUiActionEvent::BlockedUrl { raw_url } => format!("!{raw_url}"),
                GenUiActionEvent::ToolCall { tool, .. } => format!("{tool}()"),
                GenUiActionEvent::StateChanged { path } => format!("{path}"),
                GenUiActionEvent::StateReset => "0".to_string(),
                GenUiActionEvent::QueryRefreshed { name } => format!("{name}()"),
                GenUiActionEvent::FormSubmitted { form, .. } => form.clone(),
                GenUiActionEvent::FormValidationFailed { form, error_count } => {
                    format!("{form}: {error_count}")
                }
            }),
        }
    }
}

impl GenUiLabels {
    /// Creates a blank [`GenUiLabels`] with non-English symbolic formatters ready to customize.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the accessible region label.
    pub fn region(mut self, value: impl Into<String>) -> Self {
        self.region = value.into();
        self
    }

    /// Sets the default form submit button label.
    pub fn submit(mut self, value: impl Into<String>) -> Self {
        self.submit = value.into();
        self
    }

    /// Sets the default form reset button label.
    pub fn reset(mut self, value: impl Into<String>) -> Self {
        self.reset = value.into();
        self
    }

    /// Sets the accessible modal close button label.
    pub fn close(mut self, value: impl Into<String>) -> Self {
        self.close = value.into();
        self
    }

    /// Sets the carousel previous/next button labels.
    pub fn carousel(mut self, prev: impl Into<String>, next: impl Into<String>) -> Self {
        self.previous = prev.into();
        self.next = next.into();
        self
    }

    /// Sets the loading placeholder label.
    pub fn loading(mut self, value: impl Into<String>) -> Self {
        self.loading = value.into();
        self
    }

    /// Sets the fallback empty-state label.
    pub fn empty(mut self, value: impl Into<String>) -> Self {
        self.empty = value.into();
        self
    }

    /// Sets the studio headings (DSL stream pane, live preview pane, action log, and empty log).
    pub fn studio_headings(
        mut self,
        stream_heading: impl Into<String>,
        preview_heading: impl Into<String>,
        action_log_heading: impl Into<String>,
        no_actions: impl Into<String>,
    ) -> Self {
        self.stream_heading = stream_heading.into();
        self.preview_heading = preview_heading.into();
        self.action_log_heading = action_log_heading.into();
        self.no_actions = no_actions.into();
        self
    }

    /// Sets the validation error formatter.
    pub fn on_format_validation_error(
        mut self,
        f: impl Fn(&ValidationErrorKind) -> String + 'static,
    ) -> Self {
        self.format_validation_error = Rc::new(f);
        self
    }

    /// Sets the token-savings formatter `(dsl_tokens, json_tokens, saved_pct)`.
    pub fn on_format_token_savings(
        mut self,
        f: impl Fn(usize, usize, usize) -> String + 'static,
    ) -> Self {
        self.format_token_savings = Rc::new(f);
        self
    }

    /// Sets the action event summary formatter.
    pub fn on_format_action_event(
        mut self,
        f: impl Fn(&GenUiActionEvent) -> String + 'static,
    ) -> Self {
        self.format_action_event = Rc::new(f);
        self
    }

    /// Sets the unknown component fallback formatter.
    pub fn on_format_unknown_component(mut self, f: impl Fn(&str) -> String + 'static) -> Self {
        self.format_unknown_component = Rc::new(f);
        self
    }

    /// Sets the evaluation/budget error formatter.
    pub fn on_format_error(mut self, f: impl Fn(&str) -> String + 'static) -> Self {
        self.format_error = Rc::new(f);
        self
    }
}

/// Stateful generative UI session owning a streaming DSL parser, reactive [`StateStore`],
/// materialized [`UiTree`], form validation state, wire interop session, and bounded action log.
#[derive(Clone, Debug)]
pub struct GenUiSession {
    stream: GenUiStream,
    library: GenUiLibrary,
    store: StateStore,
    tree: UiTree,
    wire: Option<WireSession>,
    active_wire_surface: Option<String>,
    validation_errors: BTreeMap<String, ValidationErrorKind>,
    validation_custom_messages: BTreeMap<String, String>,
    action_log: Vec<GenUiActionEvent>,
    form_values: BTreeMap<String, Value>,
    open_accordions: BTreeMap<String, BTreeSet<String>>,
    active_tabs: BTreeMap<String, String>,
    carousel_index: BTreeMap<String, usize>,
    open_selects: BTreeSet<String>,
    table_sort: BTreeMap<String, (usize, bool)>,
    section_collapsed: BTreeMap<String, bool>,
}

impl Default for GenUiSession {
    fn default() -> Self {
        Self::new()
    }
}

impl GenUiSession {
    /// Creates an empty session backed by [`standard_kit_library`].
    pub fn new() -> Self {
        Self::with_library(standard_kit_library())
    }

    /// Creates an empty session backed by [`super::chat_kit_library`].
    pub fn chat() -> Self {
        Self::with_library(super::chat_kit_library())
    }

    /// Creates an empty session using a caller-supplied [`GenUiLibrary`].
    pub fn with_library(library: GenUiLibrary) -> Self {
        Self {
            stream: GenUiStream::new(),
            library,
            store: StateStore::new(),
            tree: UiTree::default(),
            wire: None,
            active_wire_surface: None,
            validation_errors: BTreeMap::new(),
            validation_custom_messages: BTreeMap::new(),
            action_log: Vec::new(),
            form_values: BTreeMap::new(),
            open_accordions: BTreeMap::new(),
            active_tabs: BTreeMap::new(),
            carousel_index: BTreeMap::new(),
            open_selects: BTreeSet::new(),
            table_sort: BTreeMap::new(),
            section_collapsed: BTreeMap::new(),
        }
    }

    /// Appends a UTF-8 DSL chunk, re-materializes the UI tree, and returns it.
    pub fn push_str(&mut self, chunk: &str) -> &UiTree {
        self.active_wire_surface = None;
        self.stream.push_str(chunk);
        self.refresh();
        &self.tree
    }

    /// Appends arbitrary raw UTF-8 bytes (staging incomplete multi-byte sequences) and
    /// re-materializes the UI tree.
    pub fn push_bytes(&mut self, chunk: &[u8]) -> &UiTree {
        self.active_wire_surface = None;
        self.stream.push_bytes(chunk);
        self.refresh();
        &self.tree
    }

    /// Marks the DSL stream complete and performs a final non-streaming evaluation.
    pub fn finish(&mut self) -> &UiTree {
        self.stream.finish();
        if self.active_wire_surface.is_none() {
            self.refresh();
        }
        &self.tree
    }

    /// Resets the stream, store, validation errors, wire session, local widget state, and log.
    pub fn reset(&mut self) {
        self.stream.reset();
        self.store = StateStore::new();
        self.tree = UiTree::default();
        self.wire = None;
        self.active_wire_surface = None;
        self.validation_errors.clear();
        self.validation_custom_messages.clear();
        self.action_log.clear();
        self.form_values.clear();
        self.open_accordions.clear();
        self.active_tabs.clear();
        self.carousel_index.clear();
        self.open_selects.clear();
        self.table_sort.clear();
        self.section_collapsed.clear();
    }

    /// Feeds one neutral JSONL surface frame via [`WireSession::push_line`].
    ///
    /// Once a surface receives `beginRendering`, the session automatically materializes that
    /// surface into [`Self::tree`].
    pub fn push_wire_line(&mut self, line: &str) -> Result<Option<String>, WireError> {
        let wire = self.wire.get_or_insert_with(WireSession::new);
        let sid = wire.push_line(line)?;
        if let Some(surface_id) = &sid {
            if wire.is_ready(surface_id) {
                self.active_wire_surface = Some(surface_id.clone());
                if let Some(tree) = wire.materialize(surface_id) {
                    self.tree = tree;
                }
            } else if self.active_wire_surface.as_deref() == Some(surface_id.as_str()) {
                // Surface was deleted or reset.
                self.active_wire_surface = None;
                self.tree = UiTree::default();
            }
        }
        Ok(sid)
    }

    /// Re-evaluates the materialized [`UiTree`] from the active DSL document or wire surface.
    pub fn refresh(&mut self) {
        if let Some(sid) = self.active_wire_surface.clone() {
            if let Some(wire) = &self.wire
                && let Some(tree) = wire.materialize(&sid)
            {
                self.tree = tree;
            }
            return;
        }
        let doc = self.stream.document();
        let limits: ParserLimits = self.stream.limits();
        self.tree = evaluate(doc, &self.library, &mut self.store, limits);
    }

    /// Returns the most recently materialized [`UiTree`].
    pub fn tree(&self) -> &UiTree {
        &self.tree
    }

    /// Returns the accumulated DSL source text.
    pub fn source(&self) -> &str {
        self.stream.source()
    }

    /// Returns `true` if [`Self::finish`] has been called on the DSL stream.
    pub fn is_finished(&self) -> bool {
        self.stream.is_finished()
    }

    /// Returns the active [`GenUiLibrary`].
    pub fn library(&self) -> &GenUiLibrary {
        &self.library
    }

    /// Returns a read-only reference to the reactive [`StateStore`].
    pub fn store(&self) -> &StateStore {
        &self.store
    }

    /// Returns a mutable reference to the reactive [`StateStore`].
    pub fn store_mut(&mut self) -> &mut StateStore {
        &mut self.store
    }

    /// Mutates a reactive state `path` and re-materializes the UI tree.
    pub fn set_state(&mut self, path: &StatePath, value: Value) {
        if let Some(sid) = self.active_wire_surface.as_deref()
            && let Some(wire) = &mut self.wire
            && let Some(wstore) = wire.store_mut(sid)
        {
            wstore.set(path, value.clone());
        }
        self.store.set(path, value);
        self.refresh();
    }

    /// Mutates a top-level reactive variable `$name` and re-materializes the UI tree.
    pub fn set_var(&mut self, name: &str, value: Value) {
        self.set_state(&StatePath::root(name), value);
    }

    /// Returns active field validation errors keyed by field name.
    pub fn validation_errors(&self) -> &BTreeMap<String, ValidationErrorKind> {
        &self.validation_errors
    }

    /// Resolves the localized display message for a field's active validation error, if any.
    pub fn validation_error_message(&self, field: &str, labels: &GenUiLabels) -> Option<String> {
        let kind = self.validation_errors.get(field)?;
        if let Some(custom) = self.validation_custom_messages.get(field)
            && !custom.is_empty()
        {
            return Some(custom.clone());
        }
        Some((labels.format_validation_error)(kind))
    }

    /// Clears all recorded validation errors.
    pub fn clear_validation_errors(&mut self) {
        self.validation_errors.clear();
        self.validation_custom_messages.clear();
    }

    /// Returns the bounded action log (at most [`MAX_ACTION_LOG`] entries).
    pub fn action_log(&self) -> &[GenUiActionEvent] {
        &self.action_log
    }

    /// Appends an event to [`Self::action_log`], evicting the oldest entry if at [`MAX_ACTION_LOG`].
    pub fn record_event(&mut self, event: GenUiActionEvent) {
        if self.action_log.len() >= MAX_ACTION_LOG {
            self.action_log.remove(0);
        }
        self.action_log.push(event);
    }

    /// Estimates the compact DSL token count (4 chars/token approximation).
    pub fn estimated_dsl_tokens(&self) -> usize {
        let bytes = self.stream.source().trim().len();
        if bytes == 0 { 0 } else { bytes.div_ceil(4) }
    }

    /// Estimates the equivalent verbose JSON tree token count for comparison.
    pub fn estimated_json_tokens(&self) -> usize {
        let Some(root) = &self.tree.root else {
            return self.estimated_dsl_tokens();
        };
        let mut chars = 0usize;
        let mut budget = MAX_RENDER_NODES;
        estimate_json_node_chars(root, 0, &mut budget, &mut chars);
        if chars == 0 { 0 } else { chars.div_ceil(4) }
    }

    /// Returns the percentage of tokens saved by the compact DSL relative to verbose JSON (`0..=99`).
    pub fn token_savings_pct(&self) -> usize {
        let dsl = self.estimated_dsl_tokens();
        let json = self.estimated_json_tokens();
        if json == 0 || dsl >= json {
            0
        } else {
            (((json - dsl) * 100) / json).min(99)
        }
    }

    /// Executes an [`ActionSpec`] against this session's store and materialized tree.
    ///
    /// Routes `@OpenUrl` strictly through [`weft_genui::safe_open_url`], records every resulting
    /// [`GenUiActionEvent`] into [`Self::action_log`] (bounded to [`MAX_ACTION_LOG`]), and
    /// re-materializes the tree if reactive state changed.
    pub fn execute_action(
        &mut self,
        action: &ActionSpec,
        form_values: BTreeMap<String, Value>,
    ) -> Vec<GenUiActionEvent> {
        let mut emitted = Vec::new();
        match execute_action(action, &mut self.store, &self.tree, form_values) {
            Ok(raw_events) => {
                let mut state_dirty = false;
                for ev in raw_events {
                    match ev {
                        GenUiEvent::ToAssistant {
                            message,
                            context,
                            form_values,
                        } => emitted.push(GenUiActionEvent::ToAssistant {
                            message,
                            context,
                            form_values,
                        }),
                        GenUiEvent::OpenUrl { url } => match safe_open_url(&url) {
                            Ok(safe) => emitted.push(GenUiActionEvent::OpenUrl { url: safe }),
                            Err(_) => emitted.push(GenUiActionEvent::BlockedUrl { raw_url: url }),
                        },
                        GenUiEvent::CallTool { tool, args } => {
                            emitted.push(GenUiActionEvent::ToolCall { tool, args });
                        }
                        GenUiEvent::StateChanged { path } => {
                            state_dirty = true;
                            emitted.push(GenUiActionEvent::StateChanged { path });
                        }
                        GenUiEvent::StateReset => {
                            state_dirty = true;
                            self.form_values.clear();
                            self.clear_validation_errors();
                            emitted.push(GenUiActionEvent::StateReset);
                        }
                        GenUiEvent::QueryRefreshed { name } => {
                            emitted.push(GenUiActionEvent::QueryRefreshed { name });
                        }
                        GenUiEvent::MutationTriggered { tool, args, .. } => {
                            emitted.push(GenUiActionEvent::ToolCall { tool, args });
                        }
                    }
                }
                if state_dirty {
                    self.refresh();
                }
            }
            Err(ActionError::UnsafeUrl(raw_url)) => {
                emitted.push(GenUiActionEvent::BlockedUrl { raw_url });
            }
            Err(ActionError::UnknownTarget(_) | ActionError::ToolError(_)) => {}
        }

        for ev in &emitted {
            self.record_event(ev.clone());
        }
        emitted
    }

    /// Validates all collected form fields against `field_rules` and runs `on_submit` only when
    /// every rule passes.
    pub fn validate_and_submit_form(
        &mut self,
        form_name: &str,
        field_rules: &BTreeMap<String, FieldRules>,
        field_paths: &BTreeMap<String, Option<StatePath>>,
        on_submit: Option<&ActionSpec>,
    ) -> Vec<GenUiActionEvent> {
        let mut values = BTreeMap::new();
        for (field, path_opt) in field_paths {
            let val = if let Some(path) = path_opt {
                self.store.get(path)
            } else {
                self.form_values
                    .get(field)
                    .cloned()
                    .unwrap_or_else(|| self.store.get_var(field))
            };
            values.insert(field.clone(), val);
        }

        // Clear prior errors belonging to fields in this form.
        for field in field_paths.keys() {
            self.validation_errors.remove(field);
            self.validation_custom_messages.remove(field);
        }

        let errors = validate_form(&values, field_rules);
        if !errors.is_empty() {
            for err in &errors {
                self.validation_errors
                    .entry(err.field.clone())
                    .or_insert_with(|| err.kind.clone());
                if let Some(msg) = &err.custom_message {
                    self.validation_custom_messages
                        .entry(err.field.clone())
                        .or_insert_with(|| msg.clone());
                }
            }
            let ev = GenUiActionEvent::FormValidationFailed {
                form: form_name.to_string(),
                error_count: self.validation_errors.len(),
            };
            self.record_event(ev.clone());
            return vec![ev];
        }

        let mut emitted = Vec::new();
        let submitted = GenUiActionEvent::FormSubmitted {
            form: form_name.to_string(),
            values: values.clone(),
        };
        self.record_event(submitted.clone());
        emitted.push(submitted);

        if let Some(action) = on_submit {
            emitted.extend(self.execute_action(action, values));
        }
        emitted
    }

    /// Resets every field in a form back to its declared default and clears field errors.
    pub(crate) fn reset_form_fields(&mut self, field_paths: &BTreeMap<String, Option<StatePath>>) {
        for (field, path_opt) in field_paths {
            self.validation_errors.remove(field);
            self.validation_custom_messages.remove(field);
            self.form_values.remove(field);
            if let Some(path) = path_opt {
                self.store.reset_var(&path.root);
            } else {
                self.store.reset_var(field);
            }
        }
        self.refresh();
        self.record_event(GenUiActionEvent::StateReset);
    }

    pub(crate) fn read_field_value(&self, field: &str, path: Option<&StatePath>) -> Value {
        if let Some(p) = path {
            let v = self.store.get(p);
            if !matches!(v, Value::Null) {
                return v;
            }
        }
        self.form_values
            .get(field)
            .cloned()
            .unwrap_or_else(|| self.store.get_var(field))
    }

    pub(crate) fn write_field_value(
        &mut self,
        field: &str,
        path: Option<&StatePath>,
        value: Value,
    ) -> Option<GenUiActionEvent> {
        self.validation_errors.remove(field);
        self.validation_custom_messages.remove(field);
        if self.form_values.contains_key(field) || self.form_values.len() < MAX_STORE_VARS {
            self.form_values.insert(field.to_string(), value.clone());
        }
        if let Some(p) = path {
            self.set_state(p, value);
            let ev = GenUiActionEvent::StateChanged { path: p.clone() };
            self.record_event(ev.clone());
            Some(ev)
        } else {
            None
        }
    }

    pub(crate) fn snapshot_form_values(&self) -> BTreeMap<String, Value> {
        self.form_values.clone()
    }

    pub(crate) fn accordion_open_ids(&self, key: &str, defaults: &[String]) -> BTreeSet<String> {
        if let Some(set) = self.open_accordions.get(key) {
            set.clone()
        } else {
            defaults.iter().cloned().collect()
        }
    }

    pub(crate) fn toggle_accordion(
        &mut self,
        key: &str,
        item_id: &str,
        multiple: bool,
        defaults: &[String],
    ) {
        if !self.open_accordions.contains_key(key)
            && self.open_accordions.len() >= MAX_LOCAL_UI_ENTRIES
        {
            return;
        }
        let set = self
            .open_accordions
            .entry(key.to_string())
            .or_insert_with(|| defaults.iter().cloned().collect());
        if set.contains(item_id) {
            set.remove(item_id);
        } else {
            if !multiple {
                set.clear();
            }
            set.insert(item_id.to_string());
        }
    }

    pub(crate) fn section_is_collapsed(&self, key: &str, default_collapsed: bool) -> bool {
        self.section_collapsed
            .get(key)
            .copied()
            .unwrap_or(default_collapsed)
    }

    pub(crate) fn toggle_section(&mut self, key: &str, default_collapsed: bool) {
        if !self.section_collapsed.contains_key(key)
            && self.section_collapsed.len() >= MAX_LOCAL_UI_ENTRIES
        {
            return;
        }
        let cur = self.section_is_collapsed(key, default_collapsed);
        self.section_collapsed.insert(key.to_string(), !cur);
    }

    pub(crate) fn active_tab(&self, key: &str) -> Option<&str> {
        self.active_tabs.get(key).map(String::as_str)
    }

    pub(crate) fn set_active_tab(&mut self, key: &str, id: &str) {
        if !self.active_tabs.contains_key(key) && self.active_tabs.len() >= MAX_LOCAL_UI_ENTRIES {
            return;
        }
        self.active_tabs.insert(key.to_string(), id.to_string());
    }

    pub(crate) fn carousel_pos(&self, key: &str) -> usize {
        self.carousel_index.get(key).copied().unwrap_or(0)
    }

    pub(crate) fn set_carousel_pos(&mut self, key: &str, pos: usize) {
        if !self.carousel_index.contains_key(key)
            && self.carousel_index.len() >= MAX_LOCAL_UI_ENTRIES
        {
            return;
        }
        self.carousel_index.insert(key.to_string(), pos);
    }

    pub(crate) fn select_is_open(&self, key: &str) -> bool {
        self.open_selects.contains(key)
    }

    pub(crate) fn set_select_open(&mut self, key: &str, open: bool) {
        if open {
            if self.open_selects.len() < MAX_LOCAL_UI_ENTRIES {
                self.open_selects.insert(key.to_string());
            }
        } else {
            self.open_selects.remove(key);
        }
    }

    pub(crate) fn table_sort_state(&self, key: &str) -> Option<(usize, bool)> {
        self.table_sort.get(key).copied()
    }

    pub(crate) fn toggle_table_sort(&mut self, key: &str, col_idx: usize) {
        if !self.table_sort.contains_key(key) && self.table_sort.len() >= MAX_LOCAL_UI_ENTRIES {
            return;
        }
        let next = match self.table_sort.get(key).copied() {
            Some((prev_col, asc)) if prev_col == col_idx => (col_idx, !asc),
            _ => (col_idx, true),
        };
        self.table_sort.insert(key.to_string(), next);
    }
}

fn estimate_json_node_chars(node: &UiNode, depth: usize, budget: &mut usize, chars: &mut usize) {
    if depth > MAX_RENDER_DEPTH || *budget == 0 {
        return;
    }
    *budget -= 1;
    match &node.kind {
        UiNodeKind::Component { name, props, .. } => {
            // `{"type":"<name>","props":{...}}` overhead
            *chars = chars.saturating_add(name.len().saturating_add(28));
            for (k, v) in props {
                *chars = chars.saturating_add(k.len().saturating_add(6));
                match v {
                    weft_genui::PropValue::Value(val)
                    | weft_genui::PropValue::Binding { value: val, .. } => {
                        *chars = chars.saturating_add(val.to_json().to_string().len());
                    }
                    weft_genui::PropValue::Node(child) => {
                        estimate_json_node_chars(child, depth + 1, budget, chars);
                    }
                    weft_genui::PropValue::NodeList(children) => {
                        *chars = chars.saturating_add(2);
                        for ch in children {
                            estimate_json_node_chars(ch, depth + 1, budget, chars);
                        }
                    }
                    weft_genui::PropValue::Action(_) => {
                        *chars = chars.saturating_add(36);
                    }
                }
            }
        }
        UiNodeKind::Pending => {
            *chars = chars.saturating_add(20);
        }
        UiNodeKind::ErrorPlaceholder { reason } => {
            *chars = chars.saturating_add(reason.len().saturating_add(24));
        }
    }
}

pub(crate) type WriteSession<S> = Rc<dyn Fn(&mut S) -> Option<&mut GenUiSession>>;
pub(crate) type ToAssistantHandler<S> =
    Rc<dyn Fn(&mut S, &mut Act, String, Option<Value>, BTreeMap<String, Value>)>;
pub(crate) type ToolCallHandler<S> = Rc<dyn Fn(&mut S, &mut Act, String, Value)>;

/// Native Weft view rendering a [`GenUiSession`]'s materialized [`UiTree`].
///
/// Enforces [`MAX_RENDER_NODES`] (`1_000`) and [`MAX_RENDER_DEPTH`] (`32`) per frame, connects
/// two-way `$binding` inputs and form validation directly to the session's [`StateStore`], and
/// routes `@ToAssistant`, `@OpenUrl` (via [`weft_genui::safe_open_url`]), and `@CallTool` through
/// host callbacks.
pub struct GenUiView<'a, S> {
    key: Key,
    session: &'a GenUiSession,
    write: Option<WriteSession<S>>,
    labels: GenUiLabels,
    on_to_assistant: Option<ToAssistantHandler<S>>,
    on_open_url: Option<Handler<S, String>>,
    on_tool_call: Option<ToolCallHandler<S>>,
    on_event: Option<Handler<S, GenUiActionEvent>>,
}

impl<'a, S: 'static> GenUiView<'a, S> {
    /// Creates a view rendering `session` using caller-supplied `labels`.
    pub fn new(key: impl Into<Key>, session: &'a GenUiSession, labels: GenUiLabels) -> Self {
        Self {
            key: key.into(),
            session,
            write: None,
            labels,
            on_to_assistant: None,
            on_open_url: None,
            on_tool_call: None,
            on_event: None,
        }
    }

    /// Binds interactive inputs, toggles, forms, and actions to a mutable [`GenUiSession`] in `S`.
    pub fn bind(mut self, write: impl Fn(&mut S) -> &mut GenUiSession + 'static) -> Self {
        self.write = Some(Rc::new(move |s| Some(write(s))));
        self
    }

    /// Binds interactive controls to an optional [`GenUiSession`] (for example, an indexed entry
    /// inside an [`crate::AgentSession`]).
    pub fn bind_opt(
        mut self,
        write: impl Fn(&mut S) -> Option<&mut GenUiSession> + 'static,
    ) -> Self {
        self.write = Some(Rc::new(write));
        self
    }

    /// Called when a button, follow-up chip, or form submission dispatches `@ToAssistant`.
    pub fn on_to_assistant(
        mut self,
        f: impl Fn(&mut S, &mut Act, String, Option<Value>, BTreeMap<String, Value>) + 'static,
    ) -> Self {
        self.on_to_assistant = Some(Rc::new(f));
        self
    }

    /// Called when an action dispatches `@OpenUrl` with a URL validated by
    /// [`weft_genui::safe_open_url`].
    pub fn on_open_url(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_open_url = Some(Rc::new(f));
        self
    }

    /// Called when an action dispatches `@CallTool` or triggers a `Mutation` via `@Run`.
    pub fn on_tool_call(mut self, f: impl Fn(&mut S, &mut Act, String, Value) + 'static) -> Self {
        self.on_tool_call = Some(Rc::new(f));
        self
    }

    /// Called for every [`GenUiActionEvent`] dispatched by this view.
    pub fn on_event(mut self, f: impl Fn(&mut S, &mut Act, GenUiActionEvent) + 'static) -> Self {
        self.on_event = Some(Rc::new(f));
        self
    }

    /// Builds the native Weft element tree for this session.
    pub fn build(self, cx: &Cx) -> El<S> {
        let mut ctx = RenderCtx {
            key_prefix: self.key.to_string(),
            session: self.session,
            write: self.write,
            labels: self.labels,
            on_to_assistant: self.on_to_assistant,
            on_open_url: self.on_open_url,
            on_tool_call: self.on_tool_call,
            on_event: self.on_event,
            remaining_nodes: MAX_RENDER_NODES,
            cx,
        };

        let body = if let Some(root) = &self.session.tree().root {
            let root_key = format!("{}:root", ctx.key_prefix);
            ctx.render_node(root, &root_key, 0)
        } else if !self.session.is_finished() && !self.session.source().is_empty() {
            Skeleton::text(3)
                .build(cx)
                .key(format!("{}:pending", ctx.key_prefix))
        } else {
            el()
        };

        col()
            .key(self.key)
            .role(Role::Region)
            .label(ctx.labels.region.clone())
            .w_full()
            .child(body)
    }
}

pub(crate) struct RenderCtx<'a, 'c, S> {
    pub(crate) key_prefix: String,
    pub(crate) session: &'a GenUiSession,
    pub(crate) write: Option<WriteSession<S>>,
    pub(crate) labels: GenUiLabels,
    pub(crate) on_to_assistant: Option<ToAssistantHandler<S>>,
    pub(crate) on_open_url: Option<Handler<S, String>>,
    pub(crate) on_tool_call: Option<ToolCallHandler<S>>,
    pub(crate) on_event: Option<Handler<S, GenUiActionEvent>>,
    pub(crate) remaining_nodes: usize,
    pub(crate) cx: &'a Cx<'c>,
}

impl<'a, 'c, S: 'static> RenderCtx<'a, 'c, S> {
    pub(crate) fn render_node(&mut self, node: &UiNode, node_key: &str, depth: usize) -> El<S> {
        if depth > MAX_RENDER_DEPTH || self.remaining_nodes == 0 {
            return el();
        }
        self.remaining_nodes -= 1;

        match &node.kind {
            UiNodeKind::Pending => Skeleton::text(1)
                .build(self.cx)
                .key(format!("{node_key}:sk"))
                .label(self.labels.loading.clone()),
            UiNodeKind::ErrorPlaceholder { reason } => {
                let t = self.cx.theme();
                let msg = (self.labels.format_error)(reason);
                card_frame(t, CardStyle::Tone(Tone::Danger), row())
                    .key(format!("{node_key}:err"))
                    .w_full()
                    .pad_xy(t.spacing.s3, t.spacing.s2)
                    .gap(t.spacing.s2)
                    .align(Align::Center)
                    .child(
                        icon(Builtin::CircleAlert)
                            .size(14.0)
                            .color(tone_ink(t, Tone::Danger))
                            .el(),
                    )
                    .child(
                        text(msg)
                            .font_size(t.text.xs.size)
                            .color(tone_ink(t, Tone::Danger))
                            .wrap(true)
                            .grow(1.0)
                            .min_w(0.0),
                    )
            }
            UiNodeKind::Component { name, props, .. } => {
                render_component(self, node, name, props, node_key, depth)
            }
        }
    }

    pub(crate) fn dispatcher(&self) -> EventDispatcher<S> {
        EventDispatcher {
            write: self.write.clone(),
            on_to_assistant: self.on_to_assistant.clone(),
            on_open_url: self.on_open_url.clone(),
            on_tool_call: self.on_tool_call.clone(),
            on_event: self.on_event.clone(),
        }
    }
}

#[derive(Clone)]
pub(crate) struct EventDispatcher<S> {
    pub(crate) write: Option<WriteSession<S>>,
    pub(crate) on_to_assistant: Option<ToAssistantHandler<S>>,
    pub(crate) on_open_url: Option<Handler<S, String>>,
    pub(crate) on_tool_call: Option<ToolCallHandler<S>>,
    pub(crate) on_event: Option<Handler<S, GenUiActionEvent>>,
}

impl<S: 'static> EventDispatcher<S> {
    pub(crate) fn dispatch_action(&self, s: &mut S, a: &mut Act, action: &ActionSpec) {
        let Some(write) = &self.write else {
            return;
        };
        let events = {
            let Some(sess) = write(s) else {
                return;
            };
            let form_values = sess.snapshot_form_values();
            sess.execute_action(action, form_values)
        };
        self.emit_events(s, a, events);
    }

    pub(crate) fn emit_events(&self, s: &mut S, a: &mut Act, events: Vec<GenUiActionEvent>) {
        for ev in events {
            match &ev {
                GenUiActionEvent::ToAssistant {
                    message,
                    context,
                    form_values,
                } => {
                    if let Some(cb) = &self.on_to_assistant {
                        cb(s, a, message.clone(), context.clone(), form_values.clone());
                    }
                }
                GenUiActionEvent::OpenUrl { url } => {
                    if let Ok(safe) = safe_open_url(url)
                        && let Some(cb) = &self.on_open_url
                    {
                        cb(s, a, safe);
                    }
                }
                GenUiActionEvent::ToolCall { tool, args } => {
                    if let Some(cb) = &self.on_tool_call {
                        cb(s, a, tool.clone(), args.clone());
                    }
                }
                GenUiActionEvent::BlockedUrl { .. }
                | GenUiActionEvent::StateChanged { .. }
                | GenUiActionEvent::StateReset
                | GenUiActionEvent::QueryRefreshed { .. }
                | GenUiActionEvent::FormSubmitted { .. }
                | GenUiActionEvent::FormValidationFailed { .. } => {}
            }
            if let Some(cb) = &self.on_event {
                cb(s, a, ev);
            }
        }
    }
}
