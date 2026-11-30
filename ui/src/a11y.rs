//! AccessKit tree: one node per element with role, label, value, bounds,
//! focus and state; incremental updates; actions.
//!
//! OWNER: misc agent.

use std::collections::HashMap;

use accesskit::{
    Action, ActionData, ActionRequest, Node, NodeId as AkNodeId, Role, Toggled, TreeInfo,
    TreeUpdate,
};
use slotmap::Key;
use weft_base::{Point, Rect};
use weft_style::{Display, ElementState};

use crate::{Modifiers, NodeId, Ui, UiEvent};

/// Accessibility bookkeeping (field `Ui::a11y_st`): what was last sent, per node.
pub(crate) struct A11yState {
    pub(crate) enabled: bool,
    pub(crate) initialized: bool,
    /// Last-sent AccessKit node by AccessKit node ID.
    pub(crate) sent: HashMap<AkNodeId, Node>,
}

impl Default for A11yState {
    fn default() -> Self {
        A11yState {
            enabled: true,
            initialized: false,
            sent: HashMap::new(),
        }
    }
}

const ROOT_AK_ID: AkNodeId = AkNodeId(0);

fn ak_id(node: NodeId) -> AkNodeId {
    AkNodeId(node.data().as_ffi())
}

fn from_ak_id(ak: AkNodeId) -> Option<NodeId> {
    if ak == ROOT_AK_ID {
        return None;
    }
    Some(NodeId::from(slotmap::KeyData::from_ffi(ak.0)))
}

impl Ui {
    /// Something that can change the tree happened (DOM, attributes, layout, focus, values).
    /// Cheap: sets `dirty.a11y`.
    pub(crate) fn a11y_mark_dirty(&mut self) {
        self.dirty.a11y = true;
    }

    /// A node was freed.
    pub(crate) fn a11y_node_freed(&mut self, node: NodeId) {
        self.a11y_st.sent.remove(&ak_id(node));
        self.dirty.a11y = true;
    }

    /// Changed nodes since the last call (None when nothing changed or accessibility is disabled).
    /// Clears `dirty.a11y`.
    pub(crate) fn a11y_take_update(&mut self) -> Option<TreeUpdate> {
        if !self.a11y_st.enabled {
            self.dirty.a11y = false;
            return None;
        }
        if !self.dirty.a11y && self.a11y_st.initialized {
            return None;
        }
        self.dirty.a11y = false;

        let (new_nodes, focus) = self.build_a11y_tree();

        let is_first = !self.a11y_st.initialized;
        self.a11y_st.initialized = true;

        let mut next_sent: HashMap<AkNodeId, Node> = HashMap::with_capacity(new_nodes.len());
        let mut update_nodes = Vec::new();

        for (id, node) in new_nodes {
            let changed = is_first || self.a11y_st.sent.get(&id) != Some(&node);
            if changed {
                update_nodes.push((id, node.clone()));
            }
            next_sent.insert(id, node);
        }

        self.a11y_st.sent = next_sent;

        if is_first {
            Some(TreeUpdate {
                nodes: update_nodes,
                tree: Some(TreeInfo {
                    root: ROOT_AK_ID,
                    toolkit_name: Some("weft".to_string()),
                    toolkit_version: None,
                }),
                tree_id: accesskit::TreeId::ROOT,
                focus,
            })
        } else if update_nodes.is_empty() {
            None
        } else {
            Some(TreeUpdate {
                nodes: update_nodes,
                tree: None,
                tree_id: accesskit::TreeId::ROOT,
                focus,
            })
        }
    }

    /// Turns accessibility updates on or off (default on). Off skips all tree building.
    pub fn set_a11y_enabled(&mut self, on: bool) {
        if self.a11y_st.enabled != on {
            self.a11y_st.enabled = on;
            self.a11y_st.initialized = false;
            self.a11y_st.sent.clear();
            self.dirty.a11y = true;
        }
    }

    // ---- public API owned by this module ----

    /// Handles an AccessKit request (focus, click, scroll, set value).
    pub fn a11y_action(&mut self, request: ActionRequest) {
        let Some(node) = from_ak_id(request.target_node) else {
            return;
        };
        if !self.dom.nodes.contains_key(node) {
            return;
        }

        match request.action {
            Action::Click => {
                let rect = self.rect(node);
                let center = Point {
                    x: rect.x + rect.w * 0.5,
                    y: rect.y + rect.h * 0.5,
                };
                let now = self.now;
                self.events.push(UiEvent::Click {
                    node,
                    pos: center,
                    count: 1,
                    mods: Modifiers::default(),
                });
                if let Some(act_node) = self.closest(node, "[data-action]")
                    && let Some(action) = self.attr(act_node, "data-action")
                {
                    self.events.push(UiEvent::Action {
                        node: act_node,
                        action: action.to_string(),
                        mods: Modifiers::default(),
                    });
                }
                let _ = self.form_click(node, now);
            }
            Action::Focus => {
                self.focus(Some(node));
            }
            Action::Blur => {
                if self.focused() == Some(node) {
                    self.focus(None);
                }
            }
            Action::SetValue => {
                let text = match &request.data {
                    Some(ActionData::Value(v)) => v.to_string(),
                    Some(ActionData::NumericValue(n)) => format_f64(*n),
                    _ => String::new(),
                };
                self.set_value(node, &text);
                self.events.push(UiEvent::Input {
                    node,
                    value: text.clone(),
                });
                self.events.push(UiEvent::Change { node, value: text });
            }
            Action::ScrollIntoView => {
                self.scroll_into_view(node, false);
            }
            Action::Increment | Action::Decrement => {
                let cur: f64 = self.value(node).parse().unwrap_or(0.0);
                let step: f64 = self
                    .attr(node, "step")
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(1.0);
                let min: f64 = self
                    .attr(node, "min")
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0.0);
                let max: f64 = self
                    .attr(node, "max")
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(100.0);
                let new_val = if request.action == Action::Increment {
                    (cur + step).min(max)
                } else {
                    (cur - step).max(min)
                };
                let text = format_f64(new_val);
                self.set_value(node, &text);
                self.events.push(UiEvent::Change { node, value: text });
            }
            _ => {
                self.events.push(UiEvent::A11yAction {
                    node,
                    action: format!("{:?}", request.action),
                });
            }
        }
    }

    /// A full AccessKit tree (for the adapter's first request).
    pub fn a11y_tree(&mut self) -> TreeUpdate {
        let (new_nodes, focus) = self.build_a11y_tree();
        self.a11y_st.initialized = true;
        self.a11y_st.sent.clear();
        for (id, node) in &new_nodes {
            self.a11y_st.sent.insert(*id, node.clone());
        }
        self.dirty.a11y = false;
        TreeUpdate {
            nodes: new_nodes,
            tree: Some(TreeInfo {
                root: ROOT_AK_ID,
                toolkit_name: Some("weft".to_string()),
                toolkit_version: None,
            }),
            tree_id: accesskit::TreeId::ROOT,
            focus,
        }
    }

    // ---- internal tree builder ----

    fn build_a11y_tree(&self) -> (Vec<(AkNodeId, Node)>, AkNodeId) {
        let mut nodes = Vec::new();

        // 1. Label-by-for mapping: for_id -> label text.
        let mut for_labels: HashMap<String, String> = HashMap::new();
        for &id in &self.dom.descendants(self.dom.root) {
            if self.dom.tag(id) == Some("label")
                && let Some(target) = self.attr(id, "for")
            {
                let mut text = String::new();
                self.collect_text(id, &mut text, 200);
                let trimmed = normalize_space(&text);
                if !trimmed.is_empty() {
                    for_labels.insert(target.to_string(), trimmed);
                }
            }
        }

        // 2. Build root node (window).
        let mut root_node = Node::new(Role::Window);
        let vp = self.viewport();
        root_node.set_bounds(to_ak_rect(
            Rect {
                x: 0.0,
                y: 0.0,
                w: vp.w,
                h: vp.h,
            },
            self.scale,
        ));

        let mut root_kids: Vec<AkNodeId> = Vec::new();
        let body = self.dom.body;
        if self.is_accessible(body) {
            self.collect_accessible_children(body, &for_labels, &mut root_kids, &mut nodes);
        }
        root_node.set_children(root_kids);
        nodes.push((ROOT_AK_ID, root_node));

        // 3. Resolve focus.
        let focus = self
            .focused()
            .and_then(|f| {
                let ak = ak_id(f);
                if nodes.iter().any(|(id, _)| *id == ak) {
                    Some(ak)
                } else {
                    None
                }
            })
            .unwrap_or(ROOT_AK_ID);

        (nodes, focus)
    }

    /// Whether this element participates in the accessibility tree (not display:none, not aria-hidden).
    fn is_accessible(&self, node: NodeId) -> bool {
        if let Some(s) = self.style_of(node)
            && s.display == Display::None
        {
            return false;
        }
        if let Some(el) = self.dom.element(node)
            && el
                .attr("aria-hidden")
                .is_some_and(|v| v.eq_ignore_ascii_case("true"))
        {
            return false;
        }
        true
    }

    /// Gathers accessibility children of `node`, flattening generic wrappers.
    fn collect_accessible_children(
        &self,
        node: NodeId,
        for_labels: &HashMap<String, String>,
        out_ids: &mut Vec<AkNodeId>,
        nodes: &mut Vec<(AkNodeId, Node)>,
    ) {
        for &child in self.dom.children(node) {
            if !self.is_accessible(child) {
                continue;
            }
            if let Some(text) = self.dom.text(child) {
                let trimmed = normalize_space(text);
                if !trimmed.is_empty() {
                    let mut run = Node::new(Role::Label);
                    run.set_value(trimmed);
                    let rect = self.rect(child);
                    if rect.w > 0.0 || rect.h > 0.0 {
                        run.set_bounds(to_ak_rect(rect, self.scale));
                    }
                    let id = ak_id(child);
                    nodes.push((id, run));
                    out_ids.push(id);
                }
                continue;
            }

            if self.should_flatten(child) {
                self.collect_accessible_children(child, for_labels, out_ids, nodes);
            } else {
                let id = ak_id(child);
                let ak_node = self.build_node(child, for_labels, nodes);
                nodes.push((id, ak_node));
                out_ids.push(id);
            }
        }
    }

    /// Decides if a generic container can be skipped to keep the tree compact.
    fn should_flatten(&self, node: NodeId) -> bool {
        let Some(el) = self.dom.element(node) else {
            return false;
        };
        // Explicit role prevents flattening unless presentation/none.
        if let Some(role) = el.attr("role") {
            return role.eq_ignore_ascii_case("presentation") || role.eq_ignore_ascii_case("none");
        }
        // Meaningful tags are never flattened.
        match el.tag.as_str() {
            "html" | "body" | "div" | "span" | "section" | "article" | "aside" | "header"
            | "footer" | "nav" => {}
            _ => return false,
        }
        if el.attr("data-action").is_some()
            || el.attr("data-drag").is_some()
            || el.attr("tabindex").is_some()
            || el.attr("aria-label").is_some()
            || el.attr("title").is_some()
            || self.focused() == Some(node)
        {
            return false;
        }
        true
    }

    /// Builds an AccessKit node for an element, recursing on its children.
    fn build_node(
        &self,
        node: NodeId,
        for_labels: &HashMap<String, String>,
        nodes: &mut Vec<(AkNodeId, Node)>,
    ) -> Node {
        let tag = self.dom.tag(node).unwrap_or("");
        let (role, is_leaf) = self.resolve_role(node);
        let mut ak = Node::new(role);

        // Actions
        ak.add_action(Action::ScrollIntoView);
        if is_clickable(role, self.dom.element(node)) {
            ak.add_action(Action::Click);
        }
        if is_focusable(role, self.dom.element(node)) {
            ak.add_action(Action::Focus);
        }
        if matches!(
            role,
            Role::TextInput
                | Role::MultilineTextInput
                | Role::SearchInput
                | Role::EmailInput
                | Role::NumberInput
                | Role::PasswordInput
                | Role::PhoneNumberInput
                | Role::UrlInput
                | Role::Slider
                | Role::ComboBox
        ) {
            ak.add_action(Action::SetValue);
        }
        if role == Role::Slider {
            ak.add_action(Action::Increment);
            ak.add_action(Action::Decrement);
        }

        // Bounds in window coordinates, physical pixels.
        let rect = self.rect(node);
        ak.set_bounds(to_ak_rect(rect, self.scale));

        // Disabled
        let is_disabled = self.dom.element(node).is_some_and(|e| {
            e.state.contains(ElementState::DISABLED)
                || e.attr("aria-disabled")
                    .is_some_and(|v| v.eq_ignore_ascii_case("true"))
        });
        if is_disabled {
            ak.set_disabled();
        }

        // Read-only
        if self.attr(node, "readonly").is_some()
            || self
                .attr(node, "aria-readonly")
                .is_some_and(|v| v.eq_ignore_ascii_case("true"))
        {
            ak.set_read_only();
        }

        // Toggled (checkbox / radio / aria-checked / aria-pressed)
        if matches!(role, Role::CheckBox | Role::RadioButton | Role::Switch) {
            let is_checked = self.checked(node)
                || self.attr(node, "checked").is_some()
                || self
                    .attr(node, "aria-checked")
                    .is_some_and(|v| v.eq_ignore_ascii_case("true"));
            ak.set_toggled(if is_checked {
                Toggled::True
            } else {
                Toggled::False
            });
        } else if let Some(pressed) = self.attr(node, "aria-pressed") {
            if pressed.eq_ignore_ascii_case("true") {
                ak.set_toggled(Toggled::True);
            } else if pressed.eq_ignore_ascii_case("mixed") {
                ak.set_toggled(Toggled::Mixed);
            } else if pressed.eq_ignore_ascii_case("false") {
                ak.set_toggled(Toggled::False);
            }
        }

        // Heading level
        if role == Role::Heading {
            let level = match tag {
                "h1" => 1,
                "h2" => 2,
                "h3" => 3,
                "h4" => 4,
                "h5" => 5,
                "h6" => 6,
                _ => self
                    .attr(node, "aria-level")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(2),
            };
            ak.set_level(level);
        }

        // Value / Numeric value
        if role == Role::PasswordInput {
            let val = self.value(node);
            ak.set_value("\u{2022}".repeat(val.chars().count()));
        } else if matches!(
            role,
            Role::TextInput
                | Role::MultilineTextInput
                | Role::SearchInput
                | Role::EmailInput
                | Role::NumberInput
                | Role::PhoneNumberInput
                | Role::UrlInput
                | Role::ComboBox
        ) {
            let val = self.value(node);
            if !val.is_empty() {
                ak.set_value(val);
            }
        } else if role == Role::Slider || role == Role::ProgressIndicator {
            let val_str = self.value(node);
            let val = val_str
                .parse::<f64>()
                .ok()
                .or_else(|| self.attr(node, "value").and_then(|s| s.parse().ok()));
            if let Some(v) = val {
                ak.set_numeric_value(v);
            }
            if let Some(min) = self.attr(node, "min").and_then(|s| s.parse().ok()) {
                ak.set_min_numeric_value(min);
            } else if role == Role::Slider {
                ak.set_min_numeric_value(0.0);
            }
            if let Some(max) = self.attr(node, "max").and_then(|s| s.parse().ok()) {
                ak.set_max_numeric_value(max);
            } else if role == Role::Slider {
                ak.set_max_numeric_value(100.0);
            } else if role == Role::ProgressIndicator {
                ak.set_max_numeric_value(1.0);
            }
            if let Some(step) = self.attr(node, "step").and_then(|s| s.parse().ok()) {
                ak.set_numeric_value_step(step);
            } else if role == Role::Slider {
                ak.set_numeric_value_step(1.0);
            }
        }

        // Placeholder
        if let Some(ph) = self.attr(node, "placeholder") {
            ak.set_placeholder(ph.to_string());
        }

        // Label
        let label = self.resolve_label(node, role, for_labels);
        if let Some(lbl) = label {
            ak.set_label(lbl);
        }

        // Description
        if let Some(desc) = self.attr(node, "aria-description") {
            ak.set_description(desc.to_string());
        }

        // Children (omitted for leaf-content roles to keep tree compact)
        if !is_leaf {
            let mut child_ids = Vec::new();
            self.collect_accessible_children(node, for_labels, &mut child_ids, nodes);
            ak.set_children(child_ids);
        }

        ak
    }

    /// Resolves the AccessKit role and whether its children should be flattened into a label.
    fn resolve_role(&self, node: NodeId) -> (Role, bool) {
        if let Some(r) = self.attr(node, "role") {
            let (role, leaf) = match r.to_ascii_lowercase().as_str() {
                "button" => (Role::Button, true),
                "link" => (Role::Link, true),
                "checkbox" => (Role::CheckBox, false),
                "radio" => (Role::RadioButton, false),
                "slider" => (Role::Slider, true),
                "progressbar" => (Role::ProgressIndicator, true),
                "combobox" => (Role::ComboBox, false),
                "textbox" => (Role::TextInput, false),
                "searchbox" => (Role::SearchInput, false),
                "heading" => (Role::Heading, true),
                "list" => (Role::List, false),
                "listitem" => (Role::ListItem, false),
                "menu" => (Role::Menu, false),
                "menuitem" => (Role::MenuItem, true),
                "tab" => (Role::Tab, true),
                "tabpanel" => (Role::TabPanel, false),
                "tablist" => (Role::TabList, false),
                "navigation" => (Role::Navigation, false),
                "main" => (Role::Main, false),
                "banner" => (Role::Banner, false),
                "contentinfo" => (Role::ContentInfo, false),
                "complementary" => (Role::Complementary, false),
                "region" => (Role::Region, false),
                "dialog" => (Role::Dialog, false),
                "alert" => (Role::Alert, false),
                "group" => (Role::Group, false),
                _ => (Role::GenericContainer, false),
            };
            return (role, leaf);
        }

        let tag = self.dom.tag(node).unwrap_or("");
        match tag {
            "button" => (Role::Button, true),
            "a" if self.attr(node, "href").is_some() => (Role::Link, true),
            "a" => (Role::GenericContainer, false),
            "input" => {
                let typ = self
                    .attr(node, "type")
                    .unwrap_or("text")
                    .to_ascii_lowercase();
                match typ.as_str() {
                    "checkbox" => (Role::CheckBox, false),
                    "radio" => (Role::RadioButton, false),
                    "range" => (Role::Slider, true),
                    "password" => (Role::PasswordInput, true),
                    "search" => (Role::SearchInput, true),
                    "email" => (Role::EmailInput, true),
                    "url" => (Role::UrlInput, true),
                    "tel" => (Role::PhoneNumberInput, true),
                    "number" => (Role::NumberInput, true),
                    "button" | "submit" | "reset" => (Role::Button, true),
                    "image" => (Role::Button, true),
                    "hidden" => (Role::Unknown, true),
                    _ => (Role::TextInput, true),
                }
            }
            "textarea" => (Role::MultilineTextInput, false),
            "select" => (Role::ComboBox, false),
            "option" => (Role::MenuListOption, true),
            "progress" => (Role::ProgressIndicator, true),
            "meter" => (Role::Meter, true),
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => (Role::Heading, true),
            "ul" | "ol" => (Role::List, false),
            "li" => (Role::ListItem, false),
            "img" => (Role::Image, true),
            "p" => (Role::Paragraph, false),
            "nav" => (Role::Navigation, false),
            "main" => (Role::Main, false),
            "header" => (Role::Banner, false),
            "footer" => (Role::ContentInfo, false),
            "aside" => (Role::Complementary, false),
            "table" => (Role::Table, false),
            "tr" => (Role::Row, false),
            "th" => (Role::ColumnHeader, false),
            "td" => (Role::Cell, false),
            "dialog" => (Role::Dialog, false),
            "hr" => (Role::Splitter, true),
            "label" => (Role::Label, false),
            _ => {
                if self.attr(node, "data-action").is_some() {
                    (Role::Button, true)
                } else if self.attr(node, "aria-label").is_some()
                    || self.attr(node, "title").is_some()
                {
                    (Role::Group, false)
                } else {
                    (Role::GenericContainer, false)
                }
            }
        }
    }

    /// Resolves the accessible label of an element.
    fn resolve_label(
        &self,
        node: NodeId,
        role: Role,
        for_labels: &HashMap<String, String>,
    ) -> Option<String> {
        if let Some(lbl) = self.attr(node, "aria-label") {
            let trimmed = normalize_space(lbl);
            if !trimmed.is_empty() {
                return Some(trimmed);
            }
        }
        if let Some(id) = self.dom.element(node).and_then(|e| e.id.as_deref())
            && let Some(lbl) = for_labels.get(id)
        {
            return Some(lbl.clone());
        }
        if let Some(alt) = self.attr(node, "alt") {
            let trimmed = normalize_space(alt);
            if !trimmed.is_empty() {
                return Some(trimmed);
            }
        }
        if let Some(title) = self.attr(node, "title") {
            let trimmed = normalize_space(title);
            if !trimmed.is_empty() {
                return Some(trimmed);
            }
        }
        // Content-labelled roles take their text from descendants.
        if matches!(
            role,
            Role::Button
                | Role::Link
                | Role::Heading
                | Role::MenuItem
                | Role::Tab
                | Role::MenuListOption
                | Role::Label
        ) {
            let mut text = String::new();
            self.collect_text(node, &mut text, 200);
            let trimmed = normalize_space(&text);
            if !trimmed.is_empty() {
                return Some(trimmed);
            }
        }
        if let Some(ph) = self.attr(node, "placeholder") {
            let trimmed = normalize_space(ph);
            if !trimmed.is_empty() {
                return Some(trimmed);
            }
        }
        None
    }
}

fn is_clickable(role: Role, el: Option<&crate::dom::Element>) -> bool {
    matches!(
        role,
        Role::Button
            | Role::Link
            | Role::CheckBox
            | Role::RadioButton
            | Role::Switch
            | Role::MenuItem
            | Role::Tab
            | Role::MenuListOption
    ) || el.is_some_and(|e| e.attr("data-action").is_some() || e.tag == "summary")
}

fn is_focusable(role: Role, el: Option<&crate::dom::Element>) -> bool {
    matches!(
        role,
        Role::Button
            | Role::Link
            | Role::CheckBox
            | Role::RadioButton
            | Role::Switch
            | Role::Slider
            | Role::TextInput
            | Role::MultilineTextInput
            | Role::SearchInput
            | Role::EmailInput
            | Role::NumberInput
            | Role::PasswordInput
            | Role::PhoneNumberInput
            | Role::UrlInput
            | Role::ComboBox
            | Role::Tab
    ) || el.is_some_and(|e| e.attr("tabindex").is_some())
}

/// Normalizes whitespace runs to a single space and trims ends.
fn normalize_space(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn to_ak_rect(r: Rect, scale: f32) -> accesskit::Rect {
    let s = scale as f64;
    accesskit::Rect {
        x0: r.x as f64 * s,
        y0: r.y as f64 * s,
        x1: (r.x + r.w) as f64 * s,
        y1: (r.y + r.h) as f64 * s,
    }
}

fn format_f64(v: f64) -> String {
    if v.fract() == 0.0 {
        format!("{:.0}", v)
    } else {
        format!("{}", v)
    }
}
