//! The tree of assistive tools as hidden elements of a page: what the web host does in place of
//! an adapter of the system.
//!
//! A page has no way to be told by a screen reader that it listens, and a canvas has nothing
//! in it to read; what a screen reader reads is the page's elements. So the scene's updates of the
//! tree (`Scene::a11y_update`, the same that VoiceOver or UI Automation are given) are
//! turned into a copy of it in elements of the page, which are not seen and not touched by the
//! pointer, and the requests that come from the elements are turned back into the requests of the
//! tree (`request`).
//!
//! This file is the part that is plain Rust and runs everywhere: `Tree` takes the updates and
//! says, as a list of `Op`s, what the page's elements are to be done, and only that: a node whose
//! element is as it should be is not mentioned. What carries the operations out is
//! `web/a11y.rs`, which is the only part that knows a browser. A test applies the operations to a
//! model of a page (`Dom` in the tests below) and compares it with what was meant.
//!
//! What a node becomes: one `<div>` with an `id`, a `role` and the `aria-*` attributes for its
//! name, description, states, value, place in a set and relations; its place as `style` so that the
//! browser's own tools find it where the canvas shows it (`fixed`, which counts from the mirror's
//! container however deep the element is: the tree's places are all from the window's corner, and
//! `absolute` would count from the element it is in); and, for a text, the text. Text runs
//! (the lines of a field, which exist for a platform that follows a caret in them) are not
//! elements: a field is one element with its text. Messages (a node with a `live` property: what
//! is told with no element of the window, `Runtime::announce`, a live region that changed) are not
//! elements either; they are written to two live regions of the page, one polite and one
//! assertive, which is how a page speaks. A live region of the tree is not one of the page: the
//! scene decides what it tells, block by block (a reply that streams in is told by paragraphs),
//! and an element that was live to the browser would say every letter.

use std::collections::{BTreeMap, HashMap, HashSet};

use accesskit::{
    Action, ActionData, ActionRequest, AriaCurrent, AutoComplete, HasPopup, Invalid, Live, Node,
    NodeId, Orientation, Role, SortDirection, Toggled, TreeId, TreeUpdate,
};

/// What the page's element for node `id` has for its `id`.
pub(crate) fn dom_id(id: u64) -> String {
    format!("weft-a11y-{id}")
}

/// The node an element's `id` names, if it is one of the mirror's.
pub(crate) fn parse_dom_id(id: &str) -> Option<u64> {
    id.strip_prefix("weft-a11y-")?.parse().ok()
}

/// One thing to do to the elements of the page. They name nodes by id; the elements are
/// `<div>`s the page makes, kept by id until they are removed.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Op {
    /// Everything that was made is gone: the tree starts again.
    Reset,
    /// Makes an element that is not yet anywhere.
    Create { id: u64 },
    /// The element is what the mirror's container holds: the window.
    Root { id: u64 },
    /// Sets an attribute.
    Attr {
        id: u64,
        name: &'static str,
        value: String,
    },
    /// Takes an attribute off.
    Unattr { id: u64, name: &'static str },
    /// The text the element holds, in place of what it held (none when empty).
    Text { id: u64, text: String },
    /// The actions the element lists beyond its own, as buttons in it that a screen reader
    /// presses (a name for each, in the order the tree has them); none when empty.
    Actions { id: u64, names: Vec<String> },
    /// The element's children, in this order: those that are not in it are put in, those that
    /// were in it and are not named are taken out (and are removed by their own `Remove`, if the
    /// node is gone).
    Children { id: u64, children: Vec<u64> },
    /// The node is gone: the element is taken out and forgotten.
    Remove { id: u64 },
    /// The focus is on this element. For a text field (`field`) the page's own text input has
    /// the keyboard and is to take the name of the element.
    Focus { id: u64, field: bool },
    /// Something to be said, in a live region of the page.
    Announce { text: String, assertive: bool },
}

/// What a node is, as the page sees it: what every operation but the children is made from.
#[derive(Clone, Debug, Default, PartialEq)]
struct Desc {
    attrs: BTreeMap<&'static str, String>,
    text: String,
    actions: Vec<String>,
}

struct Entry {
    desc: Desc,
    /// The node's children as the tree gave them.
    kids: Vec<u64>,
    /// The children that have elements, as the page was last told.
    shown: Vec<u64>,
    /// A node with no element of its own: a message, or a line of a field.
    ghost: bool,
    /// Whether the page currently holds an element for this node.
    mounted: bool,
    /// What the node says, when it is a message.
    said: Option<(bool, String)>,
}

/// The copy of the tree that is in the page.
#[derive(Default)]
pub(crate) struct Tree {
    nodes: HashMap<u64, Entry>,
    parent: HashMap<u64, u64>,
    root: Option<u64>,
    focus: Option<u64>,
}

impl Tree {
    /// The operations that bring the page from the last update to this one. `scale` is what
    /// the tree's bounds are multiplied by to be in the page's px.
    pub(crate) fn apply(&mut self, update: &TreeUpdate, scale: f64) -> Vec<Op> {
        let mut ops = Vec::new();
        if let Some(info) = &update.tree {
            if !self.nodes.is_empty() {
                ops.push(Op::Reset);
            }
            *self = Tree::default();
            self.root = Some(info.root.0);
        }

        // Take in what came.
        let mut touched = Vec::with_capacity(update.nodes.len());
        let mut dropped = Vec::new();
        let mut messages = Vec::new();
        for (id, node) in &update.nodes {
            let id = id.0;
            let said = message(node);
            let ghost = said.is_some() || node.role() == Role::TextRun;
            let kids: Vec<u64> = node.children().iter().map(|c| c.0).collect();
            for &k in &kids {
                self.parent.insert(k, id);
            }
            let old = self.nodes.remove(&id);
            if let Some(old) = &old {
                dropped.extend(
                    old.kids
                        .iter()
                        .filter(|k| !kids.contains(k))
                        .map(|&k| (k, id)),
                );
            }
            if let Some((assertive, text)) = &said
                && old.as_ref().and_then(|o| o.said.as_ref()) != said.as_ref()
            {
                messages.push((id, *assertive, text.clone()));
            }
            self.nodes.insert(
                id,
                Entry {
                    desc: describe(id, node, scale),
                    kids,
                    shown: if ghost {
                        Vec::new()
                    } else {
                        old.as_ref().map(|o| o.shown.clone()).unwrap_or_default()
                    },
                    ghost,
                    mounted: old.as_ref().is_some_and(|o| o.mounted),
                    said,
                },
            );
            touched.push((id, old));
        }

        // A node that was in a node that changed and is in no node now is gone, and what was in
        // it with it. One that moved to another node is not: that node says it is its parent.
        let mut gone = Vec::new();
        for (k, from) in dropped {
            if self.parent.get(&k) == Some(&from) && self.root != Some(k) {
                self.forget(k, &mut gone);
            }
        }

        // What is new, and what changed in what was.
        let mut rechild = Vec::new();
        for (id, old) in &touched {
            let Some(entry) = self.nodes.get_mut(id) else {
                continue;
            };
            if entry.ghost {
                if entry.mounted {
                    entry.mounted = false;
                    gone.push(*id);
                    if self.focus == Some(*id) {
                        self.focus = None;
                    }
                    if let Some(&parent) = self.parent.get(id) {
                        rechild.push(parent);
                    }
                }
                continue;
            }
            if entry.mounted {
                if let Some(old) = old {
                    diff(*id, &old.desc, &entry.desc, &mut ops);
                }
            } else {
                entry.mounted = true;
                ops.push(Op::Create { id: *id });
                if self.root == Some(*id) {
                    ops.push(Op::Root { id: *id });
                }
                for (name, value) in &entry.desc.attrs {
                    ops.push(Op::Attr {
                        id: *id,
                        name,
                        value: value.clone(),
                    });
                }
                if !entry.desc.text.is_empty() {
                    ops.push(Op::Text {
                        id: *id,
                        text: entry.desc.text.clone(),
                    });
                }
                if !entry.desc.actions.is_empty() {
                    ops.push(Op::Actions {
                        id: *id,
                        names: entry.desc.actions.clone(),
                    });
                }
                if let Some(&parent) = self.parent.get(id) {
                    rechild.push(parent);
                }
            }
        }
        // Children come after every element they could name is there.
        let mut seen = HashSet::with_capacity(touched.len() + rechild.len());
        for id in touched.iter().map(|(id, _)| *id).chain(rechild) {
            if !seen.insert(id) {
                continue;
            }
            let shown: Vec<u64> = match self.nodes.get(&id) {
                Some(e) if !e.ghost => e
                    .kids
                    .iter()
                    .copied()
                    .filter(|k| self.nodes.get(k).is_some_and(|k| !k.ghost))
                    .collect(),
                _ => continue,
            };
            let entry = self.nodes.get_mut(&id).expect("just read");
            if entry.shown != shown {
                entry.shown = shown.clone();
                ops.push(Op::Children {
                    id,
                    children: shown,
                });
            }
        }
        ops.extend(gone.into_iter().map(|id| Op::Remove { id }));

        // The focus, once the element it is on is there.
        let focus = update.focus.0;
        if self.focus != Some(focus) {
            self.focus = Some(focus);
            if self.root != Some(focus)
                && let Some(e) = self.nodes.get(&focus)
                && !e.ghost
            {
                ops.push(Op::Focus {
                    id: focus,
                    field: e.desc.attrs.get("role").is_some_and(|r| r == "textbox"),
                });
            }
        }

        messages.sort_by_key(|m| m.0);
        ops.extend(
            messages
                .into_iter()
                .map(|(_, assertive, text)| Op::Announce { text, assertive }),
        );
        ops
    }

    /// Forgets node `id` and what is in it that is not somewhere else, and says which of them
    /// have elements.
    fn forget(&mut self, id: u64, gone: &mut Vec<u64>) {
        let Some(entry) = self.nodes.remove(&id) else {
            return;
        };
        self.parent.remove(&id);
        if self.focus == Some(id) {
            self.focus = None;
        }
        if entry.mounted {
            gone.push(id);
        }
        for k in entry.kids {
            if self.parent.get(&k) == Some(&id) {
                self.forget(k, gone);
            }
        }
    }
}

/// What differs between two states of an element.
fn diff(id: u64, old: &Desc, new: &Desc, ops: &mut Vec<Op>) {
    for (name, value) in &new.attrs {
        if old.attrs.get(name) != Some(value) {
            ops.push(Op::Attr {
                id,
                name,
                value: value.clone(),
            });
        }
    }
    for name in old.attrs.keys() {
        if !new.attrs.contains_key(name) {
            ops.push(Op::Unattr { id, name });
        }
    }
    if old.text != new.text {
        ops.push(Op::Text {
            id,
            text: new.text.clone(),
        });
    }
    if old.actions != new.actions {
        ops.push(Op::Actions {
            id,
            names: new.actions.clone(),
        });
    }
}

/// Whether the node is a message, and what it says and how urgently.
fn message(node: &Node) -> Option<(bool, String)> {
    let assertive = match node.live()? {
        Live::Off => return None,
        Live::Polite => false,
        Live::Assertive => true,
    };
    let text = node.value().or_else(|| node.label()).unwrap_or_default();
    Some((assertive, text.to_string()))
}

/// The role of the page for a role of the tree; `None` where the element has none (a text, a
/// container).
fn aria_role(role: Role) -> Option<&'static str> {
    Some(match role {
        Role::Button | Role::DefaultButton | Role::DisclosureTriangle => "button",
        Role::CheckBox => "checkbox",
        Role::Switch => "switch",
        Role::RadioButton => "radio",
        Role::RadioGroup => "radiogroup",
        Role::Link => "link",
        Role::Heading => "heading",
        Role::Image => "img",
        Role::List => "list",
        Role::ListItem => "listitem",
        Role::ListBox => "listbox",
        Role::ListBoxOption => "option",
        Role::ComboBox | Role::EditableComboBox => "combobox",
        Role::TextInput
        | Role::MultilineTextInput
        | Role::PasswordInput
        | Role::SearchInput
        | Role::EmailInput
        | Role::NumberInput
        | Role::UrlInput
        | Role::PhoneNumberInput => "textbox",
        Role::Dialog => "dialog",
        Role::AlertDialog => "alertdialog",
        Role::Menu => "menu",
        Role::MenuItem => "menuitem",
        Role::MenuItemCheckBox => "menuitemcheckbox",
        Role::MenuItemRadio => "menuitemradio",
        Role::Tooltip => "tooltip",
        Role::Alert => "alert",
        Role::Status => "status",
        Role::Details | Role::Group => "group",
        Role::Slider => "slider",
        Role::SpinButton => "spinbutton",
        Role::ProgressIndicator => "progressbar",
        Role::Toolbar => "toolbar",
        Role::Splitter => "separator",
        Role::Navigation => "navigation",
        Role::Tab => "tab",
        Role::TabList => "tablist",
        Role::TabPanel => "tabpanel",
        Role::Feed => "feed",
        Role::Banner => "banner",
        Role::Main => "main",
        Role::ContentInfo => "contentinfo",
        Role::Complementary => "complementary",
        Role::Region => "region",
        Role::Search => "search",
        Role::Form => "form",
        Role::Grid => "grid",
        Role::TreeGrid => "treegrid",
        Role::Tree => "tree",
        Role::TreeItem => "treeitem",
        Role::Row => "row",
        Role::Cell => "gridcell",
        Role::ColumnHeader => "columnheader",
        Role::RowHeader => "rowheader",
        Role::ScrollBar => "scrollbar",
        Role::Article => "article",
        _ => return None,
    })
}

/// The actions a request can be made of, by the name the element lists them under.
const ACTIONS: [(Action, &str); 6] = [
    (Action::Click, "click"),
    (Action::Focus, "focus"),
    (Action::Expand, "expand"),
    (Action::Collapse, "collapse"),
    (Action::ScrollIntoView, "scroll-into-view"),
    (Action::CustomAction, "custom-action"),
];

fn flag(on: bool) -> String {
    on.to_string()
}

fn ids(list: &[NodeId]) -> String {
    list.iter()
        .map(|i| dom_id(i.0))
        .collect::<Vec<_>>()
        .join(" ")
}

fn px(v: f64) -> String {
    let v = (v * 100.0).round() / 100.0;
    format!("{v}px")
}

/// What the element for `node` is to be.
fn describe(id: u64, node: &Node, scale: f64) -> Desc {
    let mut a: BTreeMap<&'static str, String> = BTreeMap::new();
    let role = node.role();
    a.insert("id", dom_id(id));
    if let Some(r) = aria_role(role) {
        a.insert("role", r.to_string());
    }
    let textbox = aria_role(role) == Some("textbox");
    if let Some(l) = node.label() {
        a.insert("aria-label", l.to_string());
    }
    if let Some(d) = node.description() {
        a.insert("aria-description", d.to_string());
    }
    if let Some(d) = node.role_description() {
        a.insert("aria-roledescription", d.to_string());
    }
    if let Some(l) = node.level() {
        a.insert("aria-level", l.to_string());
    }
    if let Some(n) = node.size_of_set() {
        a.insert("aria-setsize", n.to_string());
    }
    if let Some(p) = node.position_in_set() {
        // The tree counts from 0; a person and the page count from 1.
        a.insert("aria-posinset", (p + 1).to_string());
    }
    // The grid counts from 0 as the tree does; the page from 1.
    if let Some(n) = node.row_count() {
        a.insert("aria-rowcount", n.to_string());
    }
    if let Some(n) = node.column_count() {
        a.insert("aria-colcount", n.to_string());
    }
    if let Some(n) = node.row_index() {
        a.insert("aria-rowindex", (n + 1).to_string());
    }
    if let Some(n) = node.column_index() {
        a.insert("aria-colindex", (n + 1).to_string());
    }
    if let Some(d) = node.sort_direction() {
        a.insert(
            "aria-sort",
            match d {
                SortDirection::Ascending => "ascending",
                SortDirection::Descending => "descending",
                SortDirection::Other => "other",
            }
            .into(),
        );
    }
    if node.is_multiselectable() {
        a.insert("aria-multiselectable", "true".into());
    }
    if let Some(t) = node.toggled() {
        let v = match t {
            Toggled::True => "true",
            Toggled::False => "false",
            Toggled::Mixed => "mixed",
        };
        let name = if aria_role(role) == Some("button") {
            "aria-pressed"
        } else {
            "aria-checked"
        };
        a.insert(name, v.to_string());
    }
    if let Some(s) = node.is_selected() {
        a.insert("aria-selected", flag(s));
    }
    if let Some(e) = node.is_expanded() {
        a.insert("aria-expanded", flag(e));
    }
    if node.is_disabled() {
        a.insert("aria-disabled", "true".into());
    }
    if let Some(i) = node.invalid() {
        a.insert(
            "aria-invalid",
            match i {
                Invalid::True => "true",
                Invalid::Grammar => "grammar",
                Invalid::Spelling => "spelling",
            }
            .into(),
        );
    }
    if node.is_required() {
        a.insert("aria-required", "true".into());
    }
    if node.is_read_only() {
        a.insert("aria-readonly", "true".into());
    }
    if node.is_modal() {
        a.insert("aria-modal", "true".into());
    }
    if node.is_busy() {
        a.insert("aria-busy", "true".into());
    }
    if node.is_hidden() {
        a.insert("aria-hidden", "true".into());
    }
    match node.orientation() {
        Some(Orientation::Vertical) => {
            a.insert("aria-orientation", "vertical".into());
        }
        Some(Orientation::Horizontal) => {
            a.insert("aria-orientation", "horizontal".into());
        }
        None => {}
    }
    if let Some(c) = node.aria_current() {
        a.insert(
            "aria-current",
            match c {
                AriaCurrent::False => "false",
                AriaCurrent::True => "true",
                AriaCurrent::Page => "page",
                AriaCurrent::Step => "step",
                AriaCurrent::Location => "location",
                AriaCurrent::Date => "date",
                AriaCurrent::Time => "time",
            }
            .into(),
        );
    }
    if let Some(p) = node.has_popup() {
        a.insert(
            "aria-haspopup",
            match p {
                HasPopup::Menu => "menu",
                HasPopup::Listbox => "listbox",
                HasPopup::Tree => "tree",
                HasPopup::Grid => "grid",
                HasPopup::Dialog => "dialog",
            }
            .into(),
        );
    }
    if let Some(c) = node.auto_complete() {
        a.insert(
            "aria-autocomplete",
            match c {
                AutoComplete::Inline => "inline",
                AutoComplete::List => "list",
                AutoComplete::Both => "both",
            }
            .into(),
        );
    }
    if let Some(p) = node.placeholder() {
        a.insert("aria-placeholder", p.to_string());
    }
    if role == Role::MultilineTextInput {
        a.insert("aria-multiline", "true".into());
    }
    for (name, v) in [
        ("aria-valuenow", node.numeric_value()),
        ("aria-valuemin", node.min_numeric_value()),
        ("aria-valuemax", node.max_numeric_value()),
    ] {
        if let Some(v) = v {
            a.insert(name, v.to_string());
        }
    }
    let ranged = node.numeric_value().is_some();
    if ranged && let Some(v) = node.value() {
        a.insert("aria-valuetext", v.to_string());
    }
    for (name, list) in [
        ("aria-controls", node.controls()),
        ("aria-labelledby", node.labelled_by()),
        ("aria-describedby", node.described_by()),
    ] {
        if !list.is_empty() {
            a.insert(name, ids(list));
        }
    }
    if let Some(id) = node.active_descendant() {
        a.insert("aria-activedescendant", dom_id(id.0));
    }
    // The scene tells what an alert or a status says, when it is time (see the module's note);
    // the roles are kept for what they are, and say nothing by themselves.
    if matches!(role, Role::Alert | Role::Status) {
        a.insert("aria-live", "off".into());
    }

    let mut actions = Vec::new();
    let mut supported = Vec::new();
    for (action, name) in ACTIONS {
        if node.supports_action(action) {
            supported.push(name);
        }
    }
    if supported.contains(&"focus") {
        a.insert("tabindex", "-1".into());
    }
    let listed: Vec<&str> = supported
        .iter()
        .copied()
        .filter(|n| *n != "scroll-into-view")
        .collect();
    if !listed.is_empty() {
        a.insert("data-weft-actions", listed.join(" "));
    }
    if supported.contains(&"custom-action") {
        actions = node
            .custom_actions()
            .iter()
            .map(|c| c.description.clone())
            .collect();
    }

    if let Some(b) = node.bounds() {
        a.insert(
            "style",
            format!(
                "position:fixed;margin:0;left:{};top:{};width:{};height:{}",
                px(b.x0 / scale),
                px(b.y0 / scale),
                px((b.x1 - b.x0) / scale),
                px((b.y1 - b.y0) / scale),
            ),
        );
    }

    // A text says itself and so does a field.
    let text = if role == Role::Label || textbox {
        node.value().unwrap_or_default().to_string()
    } else {
        String::new()
    };
    Desc {
        attrs: a,
        text,
        actions,
    }
}

/// What a person does to an element of the page that the tree has an answer for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Gesture {
    /// A click: what a screen reader's "activate" does.
    Click,
    /// The element took the focus (a screen reader's cursor came onto it).
    Focus,
    /// The button of custom action `k` of the element was pressed.
    Custom(usize),
}

/// The request of the tree for `gesture` on node `id`, whose element's `data-weft-actions` is
/// `listed`; `None` when the node does nothing of the kind.
pub(crate) fn request(gesture: Gesture, id: u64, listed: &str) -> Option<ActionRequest> {
    let has = |name: &str| listed.split(' ').any(|a| a == name);
    let (action, data) = match gesture {
        Gesture::Click if has("click") => (Action::Click, None),
        // A node that cannot be pressed still takes the focus from a click on it.
        Gesture::Click | Gesture::Focus if has("focus") => (Action::Focus, None),
        Gesture::Custom(k) if has("custom-action") => (
            Action::CustomAction,
            Some(ActionData::CustomAction(i32::try_from(k).ok()?)),
        ),
        _ => return None,
    };
    Some(ActionRequest {
        action,
        target_tree: TreeId::ROOT,
        target_node: NodeId(id),
        data,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use accesskit::{CustomAction, Rect, TreeInfo};

    /// What a page has after operations: the elements by id.
    #[derive(Default)]
    struct Dom {
        made: HashMap<u64, El>,
        root: Option<u64>,
        said: Vec<(bool, String)>,
        focus: Option<(u64, bool)>,
        /// Operations done, to see what an update costs.
        count: usize,
    }

    #[derive(Default, Clone)]
    struct El {
        attrs: BTreeMap<String, String>,
        text: String,
        actions: Vec<String>,
        children: Vec<u64>,
    }

    impl Dom {
        fn run(&mut self, ops: &[Op]) {
            for op in ops {
                self.count += 1;
                match op {
                    Op::Reset => *self = Dom::default(),
                    Op::Create { id } => {
                        assert!(self.made.insert(*id, El::default()).is_none(), "{id} twice");
                    }
                    Op::Root { id } => self.root = Some(*id),
                    Op::Attr { id, name, value } => {
                        self.el(*id).attrs.insert(name.to_string(), value.clone());
                    }
                    Op::Unattr { id, name } => {
                        assert!(self.el(*id).attrs.remove(*name).is_some(), "{id} {name}");
                    }
                    Op::Text { id, text } => self.el(*id).text = text.clone(),
                    Op::Actions { id, names } => self.el(*id).actions = names.clone(),
                    Op::Children { id, children } => {
                        for c in children {
                            assert!(self.made.contains_key(c), "{c} is not made yet");
                        }
                        self.el(*id).children = children.clone();
                    }
                    Op::Remove { id } => {
                        assert!(self.made.remove(id).is_some(), "{id} was not there");
                    }
                    Op::Focus { id, field } => {
                        assert!(self.made.contains_key(id));
                        self.focus = Some((*id, *field));
                    }
                    Op::Announce { text, assertive } => self.said.push((*assertive, text.clone())),
                }
            }
        }

        fn el(&mut self, id: u64) -> &mut El {
            self.made
                .get_mut(&id)
                .unwrap_or_else(|| panic!("{id} is not made"))
        }

        fn attr(&self, id: u64, name: &str) -> Option<&str> {
            self.made[&id].attrs.get(name).map(String::as_str)
        }

        /// Ids that can be reached from the root.
        fn reachable(&self) -> Vec<u64> {
            fn go(d: &Dom, id: u64, out: &mut Vec<u64>) {
                out.push(id);
                for &c in &d.made[&id].children {
                    go(d, c, out);
                }
            }
            let mut out = Vec::new();
            if let Some(r) = self.root {
                go(self, r, &mut out);
            }
            out
        }
    }

    fn node(role: Role, kids: &[u64]) -> Node {
        let mut n = Node::new(role);
        n.set_children(kids.iter().map(|&k| NodeId(k)).collect::<Vec<_>>());
        n
    }

    fn update(nodes: Vec<(u64, Node)>, focus: u64, first: bool) -> TreeUpdate {
        TreeUpdate {
            nodes: nodes.into_iter().map(|(i, n)| (NodeId(i), n)).collect(),
            tree: first.then(|| TreeInfo {
                root: NodeId(0),
                toolkit_name: Some("test".to_string()),
                toolkit_version: None,
            }),
            tree_id: TreeId::ROOT,
            focus: NodeId(focus),
        }
    }

    /// A window with a heading, a button, a switch and a field with two lines.
    fn page() -> Vec<(u64, Node)> {
        let mut heading = Node::new(Role::Heading);
        heading.set_label("Settings");
        heading.set_level(1);
        let mut save = Node::new(Role::Button);
        save.set_label("Save");
        save.add_action(Action::Click);
        save.add_action(Action::Focus);
        save.add_action(Action::ScrollIntoView);
        let mut dark = Node::new(Role::Switch);
        dark.set_label("Dark mode");
        dark.set_toggled(Toggled::True);
        let mut name = node(Role::MultilineTextInput, &[50, 51]);
        name.set_label("Name");
        name.set_value("one\ntwo");
        name.set_placeholder("Your name");
        name.add_action(Action::Focus);
        let mut run = Node::new(Role::TextRun);
        run.set_value("one\n");
        let mut run2 = Node::new(Role::TextRun);
        run2.set_value("two");
        let mut hello = Node::new(Role::Label);
        hello.set_value("Hello");
        vec![
            (0, node(Role::Window, &[1, 2, 3, 4, 6])),
            (1, heading),
            (2, save),
            (3, dark),
            (4, name),
            (50, run),
            (51, run2),
            (6, hello),
        ]
    }

    fn built() -> (Tree, Dom) {
        let mut tree = Tree::default();
        let mut dom = Dom::default();
        dom.run(&tree.apply(&update(page(), 0, true), 1.0));
        (tree, dom)
    }

    #[test]
    fn the_whole_tree_is_made_with_roles_names_states_and_text() {
        let (_, dom) = built();
        assert_eq!(dom.root, Some(0));
        // Window, heading, button, switch, field and the text: the lines of the field are
        // not elements.
        assert_eq!(dom.reachable(), [0, 1, 2, 3, 4, 6]);
        assert_eq!(dom.made.len(), 6);
        assert_eq!(dom.attr(1, "role"), Some("heading"));
        assert_eq!(dom.attr(1, "aria-label"), Some("Settings"));
        assert_eq!(dom.attr(1, "aria-level"), Some("1"));
        assert_eq!(dom.attr(2, "role"), Some("button"));
        assert_eq!(dom.attr(2, "tabindex"), Some("-1"));
        assert_eq!(dom.attr(2, "data-weft-actions"), Some("click focus"));
        assert_eq!(dom.attr(3, "role"), Some("switch"));
        assert_eq!(dom.attr(3, "aria-checked"), Some("true"));
        assert_eq!(dom.attr(4, "role"), Some("textbox"));
        assert_eq!(dom.attr(4, "aria-multiline"), Some("true"));
        assert_eq!(dom.attr(4, "aria-placeholder"), Some("Your name"));
        assert_eq!(dom.made[&4].text, "one\ntwo");
        assert!(dom.made[&4].children.is_empty());
        assert_eq!(dom.attr(6, "role"), None);
        assert_eq!(dom.made[&6].text, "Hello");
        assert_eq!(dom.attr(2, "id"), Some("weft-a11y-2"));
        assert_eq!(parse_dom_id("weft-a11y-2"), Some(2));
        assert_eq!(parse_dom_id("other-2"), None);
    }

    #[test]
    fn a_changed_name_is_one_attribute_and_a_node_sent_again_unchanged_is_nothing() {
        let (mut tree, mut dom) = built();
        let before = dom.count;
        let mut save = page().remove(2).1;
        save.set_label("Save all");
        let ops = tree.apply(&update(vec![(2, save)], 0, false), 1.0);
        assert_eq!(
            ops,
            [Op::Attr {
                id: 2,
                name: "aria-label",
                value: "Save all".into()
            }]
        );
        dom.run(&ops);
        assert_eq!(dom.count - before, 1);
        assert_eq!(dom.attr(2, "aria-label"), Some("Save all"));

        let mut same = page().remove(2).1;
        same.set_label("Save all");
        assert!(
            tree.apply(&update(vec![(2, same)], 0, false), 1.0)
                .is_empty()
        );
        // So is an update that brings nothing.
        assert!(tree.apply(&update(vec![], 0, false), 1.0).is_empty());
    }

    #[test]
    fn a_state_that_stops_is_taken_off_and_a_text_that_changes_is_set() {
        let (mut tree, mut dom) = built();
        let mut dark = Node::new(Role::Switch);
        dark.set_label("Dark mode");
        let mut hello = Node::new(Role::Label);
        hello.set_value("Goodbye");
        let ops = tree.apply(&update(vec![(3, dark), (6, hello)], 0, false), 1.0);
        dom.run(&ops);
        assert_eq!(dom.attr(3, "aria-checked"), None);
        assert_eq!(dom.made[&6].text, "Goodbye");
        assert_eq!(ops.len(), 2);
    }

    #[test]
    fn a_node_that_leaves_takes_what_is_in_it_and_the_rest_stays() {
        let (mut tree, mut dom) = built();
        // The field goes, and its lines with it; the window now has four children.
        let ops = tree.apply(
            &update(vec![(0, node(Role::Window, &[1, 2, 3, 6]))], 0, false),
            1.0,
        );
        dom.run(&ops);
        assert_eq!(dom.reachable(), [0, 1, 2, 3, 6]);
        assert!(!dom.made.contains_key(&4));
        assert!(ops.contains(&Op::Remove { id: 4 }));
        // The lines had no elements, so nothing says they are removed.
        assert!(!ops.iter().any(|o| matches!(o, Op::Remove { id: 50 })));
        assert_eq!(dom.made.len(), 5);
    }

    #[test]
    fn a_subtree_that_leaves_is_removed_whole() {
        let mut tree = Tree::default();
        let mut dom = Dom::default();
        let nodes = vec![
            (0, node(Role::Window, &[1])),
            (1, node(Role::Group, &[2, 3])),
            (2, node(Role::Group, &[4])),
            (3, Node::new(Role::Button)),
            (4, Node::new(Role::Button)),
        ];
        dom.run(&tree.apply(&update(nodes, 0, true), 1.0));
        assert_eq!(dom.made.len(), 5);
        dom.run(&tree.apply(&update(vec![(0, node(Role::Window, &[]))], 0, false), 1.0));
        assert_eq!(dom.made.len(), 1);
        assert_eq!(dom.reachable(), [0]);
    }

    #[test]
    fn a_node_moved_to_another_parent_in_one_update_is_kept_in_either_order() {
        for order in [[0, 1], [1, 0]] {
            let mut tree = Tree::default();
            let mut dom = Dom::default();
            let first = vec![
                (0, node(Role::Window, &[1, 2])),
                (1, node(Role::Group, &[3])),
                (2, node(Role::Group, &[])),
                (3, Node::new(Role::Button)),
            ];
            dom.run(&tree.apply(&update(first, 0, true), 1.0));
            let moved = [(1, node(Role::Group, &[])), (2, node(Role::Group, &[3]))];
            let nodes = order.iter().map(|&k| moved[k].clone()).collect();
            let ops = tree.apply(&update(nodes, 0, false), 1.0);
            assert!(
                !ops.iter().any(|o| matches!(o, Op::Remove { .. })),
                "{ops:?}"
            );
            dom.run(&ops);
            assert_eq!(dom.made[&2].children, [3]);
            assert!(dom.made[&1].children.is_empty());
            assert_eq!(dom.reachable(), [0, 1, 2, 3]);
        }
    }

    #[test]
    fn a_new_child_and_a_new_order_are_one_children_operation() {
        let (mut tree, mut dom) = built();
        let mut extra = Node::new(Role::Button);
        extra.set_label("More");
        let ops = tree.apply(
            &update(
                vec![(0, node(Role::Window, &[2, 1, 3, 4, 6, 7])), (7, extra)],
                0,
                false,
            ),
            1.0,
        );
        // Made before it is named.
        let made = ops.iter().position(|o| *o == Op::Create { id: 7 }).unwrap();
        let named = ops
            .iter()
            .position(|o| matches!(o, Op::Children { id: 0, .. }))
            .unwrap();
        assert!(made < named);
        dom.run(&ops);
        assert_eq!(dom.made[&0].children, [2, 1, 3, 4, 6, 7]);
    }

    #[test]
    fn the_focus_follows_and_a_field_says_so() {
        let (mut tree, mut dom) = built();
        // The window had the focus: nothing to do.
        assert_eq!(dom.focus, None);
        let ops = tree.apply(&update(vec![], 2, false), 1.0);
        assert_eq!(
            ops,
            [Op::Focus {
                id: 2,
                field: false
            }]
        );
        dom.run(&ops);
        // The same place again is nothing.
        assert!(tree.apply(&update(vec![], 2, false), 1.0).is_empty());
        let ops = tree.apply(&update(vec![], 4, false), 1.0);
        assert_eq!(ops, [Op::Focus { id: 4, field: true }]);
        // Away from everything: nothing is to be focused, and coming back is a move.
        assert!(tree.apply(&update(vec![], 0, false), 1.0).is_empty());
        assert_eq!(
            tree.apply(&update(vec![], 4, false), 1.0),
            [Op::Focus { id: 4, field: true }]
        );
    }

    #[test]
    fn the_focus_of_the_first_update_comes_after_its_element_is_made() {
        let mut tree = Tree::default();
        let ops = tree.apply(&update(page(), 2, true), 1.0);
        let made = ops.iter().position(|o| *o == Op::Create { id: 2 }).unwrap();
        let focus = ops
            .iter()
            .position(|o| matches!(o, Op::Focus { .. }))
            .unwrap();
        assert!(made < focus);
    }

    fn message_node(text: &str, live: Live) -> Node {
        let mut n = Node::new(Role::Label);
        n.set_value(text);
        n.set_label(text);
        n.set_live(live);
        n
    }

    const ANNOUNCE: u64 = 1 << 62;

    #[test]
    fn messages_are_spoken_once_in_order_and_are_not_elements() {
        let (mut tree, mut dom) = built();
        let mut window = page().remove(0).1;
        window.push_child(NodeId(ANNOUNCE + 1));
        window.push_child(NodeId(ANNOUNCE));
        let nodes = vec![
            (0, window),
            (
                ANNOUNCE + 1,
                message_node("Connection lost", Live::Assertive),
            ),
            (ANNOUNCE, message_node("Saved", Live::Polite)),
        ];
        let ops = tree.apply(&update(nodes, 0, false), 1.0);
        dom.run(&ops);
        assert_eq!(
            dom.said,
            [
                (false, "Saved".to_string()),
                (true, "Connection lost".to_string())
            ]
        );
        assert!(!dom.made.contains_key(&ANNOUNCE));
        // The children of the window do not name them.
        assert_eq!(dom.made[&0].children, [1, 2, 3, 4, 6]);

        // The next update takes them out of the window: nothing is said and nothing removed.
        let ops = tree.apply(&update(vec![(0, page().remove(0).1)], 0, false), 1.0);
        assert!(ops.is_empty(), "{ops:?}");
        // A quiet node is a plain node, not a message.
        let mut off = Node::new(Role::Label);
        off.set_value("Hush");
        off.set_live(Live::Off);
        let ops = tree.apply(&update(vec![(9, off)], 0, false), 1.0);
        assert!(!ops.iter().any(|o| matches!(o, Op::Announce { .. })));
    }

    #[test]
    fn alerts_and_statuses_keep_their_roles_and_are_silent_to_the_browser() {
        let mut tree = Tree::default();
        let mut dom = Dom::default();
        let mut alert = Node::new(Role::Alert);
        alert.set_label("Disk full");
        let nodes = vec![
            (0, node(Role::Window, &[1, 2])),
            (1, alert),
            (2, Node::new(Role::Status)),
        ];
        dom.run(&tree.apply(&update(nodes, 0, true), 1.0));
        for id in [1, 2] {
            assert_eq!(dom.attr(id, "aria-live"), Some("off"));
        }
        assert_eq!(dom.attr(1, "role"), Some("alert"));
        assert_eq!(dom.attr(2, "role"), Some("status"));
    }

    #[test]
    fn a_whole_tree_again_starts_over() {
        let (mut tree, mut dom) = built();
        let ops = tree.apply(&update(page(), 0, true), 1.0);
        assert_eq!(ops[0], Op::Reset);
        dom.run(&ops);
        assert_eq!(dom.reachable(), [0, 1, 2, 3, 4, 6]);
        assert_eq!(dom.made.len(), 6);
    }

    #[test]
    fn places_are_in_the_pages_px_and_relations_name_elements() {
        let mut tree = Tree::default();
        let mut dom = Dom::default();
        let mut field = Node::new(Role::TextInput);
        field.set_bounds(Rect {
            x0: 20.0,
            y0: 40.0,
            x1: 220.0,
            y1: 80.0,
        });
        field.set_labelled_by([NodeId(2)]);
        field.set_described_by([NodeId(2), NodeId(3)]);
        field.set_controls([NodeId(3)]);
        let nodes = vec![
            (0, node(Role::Window, &[1])),
            (1, field),
            (2, Node::new(Role::Label)),
            (3, Node::new(Role::Label)),
        ];
        dom.run(&tree.apply(&update(nodes, 0, true), 2.0));
        assert_eq!(
            dom.attr(1, "style"),
            Some("position:fixed;margin:0;left:10px;top:20px;width:100px;height:20px")
        );
        assert_eq!(dom.attr(1, "aria-labelledby"), Some("weft-a11y-2"));
        assert_eq!(
            dom.attr(1, "aria-describedby"),
            Some("weft-a11y-2 weft-a11y-3")
        );
        assert_eq!(dom.attr(1, "aria-controls"), Some("weft-a11y-3"));
    }

    #[test]
    fn what_a_conversation_and_a_settings_screen_need_is_said() {
        let mut tree = Tree::default();
        let mut dom = Dom::default();
        let mut feed = node(Role::Feed, &[2]);
        feed.set_label("Conversation");
        feed.set_size_of_set(40);
        let mut item = Node::new(Role::ListItem);
        item.set_position_in_set(11);
        item.set_size_of_set(40);
        item.set_role_description("message");
        item.push_custom_action(CustomAction {
            id: 0,
            description: "Reply".into(),
        });
        item.add_action(Action::CustomAction);
        item.add_action(Action::Focus);
        let mut menu = Node::new(Role::Button);
        menu.set_has_popup(HasPopup::Menu);
        menu.set_expanded(false);
        menu.set_label("Sort");
        let mut slider = Node::new(Role::Slider);
        slider.set_numeric_value(40.0);
        slider.set_min_numeric_value(0.0);
        slider.set_max_numeric_value(100.0);
        slider.set_value("40 percent");
        slider.set_orientation(Orientation::Horizontal);
        let mut field = Node::new(Role::TextInput);
        field.set_required();
        field.set_invalid(Invalid::True);
        field.set_auto_complete(AutoComplete::List);
        field.set_disabled();
        let mut crumb = Node::new(Role::Link);
        crumb.set_aria_current(AriaCurrent::Page);
        let mut hidden = Node::new(Role::Image);
        hidden.set_hidden();
        let nodes = vec![
            (0, node(Role::Window, &[1, 3, 4, 5, 6, 7, 8])),
            (1, feed),
            (2, item),
            (3, menu),
            (4, slider),
            (5, field),
            (6, crumb),
            (7, hidden),
            (8, Node::new(Role::Banner)),
        ];
        dom.run(&tree.apply(&update(nodes, 0, true), 1.0));
        assert_eq!(dom.attr(1, "role"), Some("feed"));
        assert_eq!(dom.attr(1, "aria-setsize"), Some("40"));
        assert_eq!(dom.attr(2, "aria-posinset"), Some("12"));
        assert_eq!(dom.attr(2, "aria-roledescription"), Some("message"));
        assert_eq!(dom.made[&2].actions, ["Reply"]);
        assert_eq!(
            dom.attr(2, "data-weft-actions"),
            Some("focus custom-action")
        );
        assert_eq!(dom.attr(3, "aria-haspopup"), Some("menu"));
        assert_eq!(dom.attr(3, "aria-expanded"), Some("false"));
        assert_eq!(dom.attr(4, "aria-valuenow"), Some("40"));
        assert_eq!(dom.attr(4, "aria-valuemax"), Some("100"));
        assert_eq!(dom.attr(4, "aria-valuetext"), Some("40 percent"));
        assert_eq!(dom.attr(4, "aria-orientation"), Some("horizontal"));
        assert_eq!(dom.attr(5, "aria-required"), Some("true"));
        assert_eq!(dom.attr(5, "aria-invalid"), Some("true"));
        assert_eq!(dom.attr(5, "aria-autocomplete"), Some("list"));
        assert_eq!(dom.attr(5, "aria-disabled"), Some("true"));
        assert_eq!(dom.attr(6, "aria-current"), Some("page"));
        assert_eq!(dom.attr(7, "aria-hidden"), Some("true"));
        assert_eq!(dom.attr(8, "role"), Some("banner"));
        // A value that is not of a number is no value text: a field's value is its text.
        assert_eq!(dom.attr(5, "aria-valuetext"), None);
    }

    #[test]
    fn a_pressed_button_is_pressed_and_a_switch_is_checked() {
        let mut tree = Tree::default();
        let mut dom = Dom::default();
        let mut toggle = Node::new(Role::Button);
        toggle.set_toggled(Toggled::Mixed);
        let nodes = vec![(0, node(Role::Window, &[1])), (1, toggle)];
        dom.run(&tree.apply(&update(nodes, 0, true), 1.0));
        assert_eq!(dom.attr(1, "aria-pressed"), Some("mixed"));
        assert_eq!(dom.attr(1, "aria-checked"), None);
    }

    #[test]
    fn a_gesture_becomes_the_request_the_element_lists() {
        let click = |g, listed| request(g, 7, listed).map(|r| (r.action, r.target_node.0));
        assert_eq!(
            click(Gesture::Click, "click focus"),
            Some((Action::Click, 7))
        );
        assert_eq!(
            click(Gesture::Focus, "click focus"),
            Some((Action::Focus, 7))
        );
        // Not pressable, but a click on it takes the focus.
        assert_eq!(click(Gesture::Click, "focus"), Some((Action::Focus, 7)));
        // Neither: nothing for the tree to do.
        assert_eq!(click(Gesture::Click, ""), None);
        assert_eq!(click(Gesture::Focus, "click"), None);
        let custom = request(Gesture::Custom(2), 7, "focus custom-action").unwrap();
        assert_eq!(custom.action, Action::CustomAction);
        assert_eq!(custom.data, Some(ActionData::CustomAction(2)));
        assert!(request(Gesture::Custom(0), 7, "click").is_none());
    }

    #[test]
    fn a_grid_and_a_tree_are_given_to_the_page_with_their_places_counted_from_one() {
        let mut tree = Tree::default();
        let mut dom = Dom::default();
        let mut grid = Node::new(Role::Grid);
        grid.set_row_count(100_001);
        grid.set_column_count(3);
        grid.set_multiselectable();
        grid.set_active_descendant(NodeId(2));
        grid.set_children(vec![NodeId(2), NodeId(3)]);
        let mut row = Node::new(Role::Row);
        row.set_row_index(1);
        row.set_children(vec![NodeId(4)]);
        let mut head = Node::new(Role::ColumnHeader);
        head.set_column_index(0);
        head.set_sort_direction(accesskit::SortDirection::Descending);
        let mut cell = Node::new(Role::Cell);
        cell.set_column_index(2);
        let mut item = Node::new(Role::TreeItem);
        item.set_level(2);
        item.set_size_of_set(4);
        item.set_position_in_set(0);
        let nodes = vec![
            (0, node(Role::Window, &[1, 5])),
            (1, grid),
            (2, row),
            (3, head),
            (4, cell),
            (5, item),
        ];
        dom.run(&tree.apply(&update(nodes, 0, true), 1.0));
        assert_eq!(dom.attr(1, "role"), Some("grid"));
        assert_eq!(dom.attr(1, "aria-rowcount"), Some("100001"));
        assert_eq!(dom.attr(1, "aria-colcount"), Some("3"));
        assert_eq!(dom.attr(1, "aria-multiselectable"), Some("true"));
        assert_eq!(dom.attr(1, "aria-activedescendant"), Some("weft-a11y-2"));
        assert_eq!(dom.attr(2, "role"), Some("row"));
        assert_eq!(dom.attr(2, "aria-rowindex"), Some("2"));
        assert_eq!(dom.attr(3, "role"), Some("columnheader"));
        assert_eq!(dom.attr(3, "aria-colindex"), Some("1"));
        assert_eq!(dom.attr(3, "aria-sort"), Some("descending"));
        assert_eq!(dom.attr(4, "role"), Some("gridcell"));
        assert_eq!(dom.attr(4, "aria-colindex"), Some("3"));
        assert_eq!(dom.attr(5, "role"), Some("treeitem"));
        assert_eq!(dom.attr(5, "aria-level"), Some("2"));
        assert_eq!(dom.attr(5, "aria-posinset"), Some("1"));
        assert_eq!(dom.attr(5, "aria-setsize"), Some("4"));
    }

    #[test]
    fn non_ghost_to_ghost_and_back_removes_detaches_and_reattaches_without_panic() {
        let mut tree = Tree::default();
        let mut dom = Dom::default();
        let mut label = Node::new(Role::Label);
        label.set_value("Status");
        let first = vec![(0, node(Role::Window, &[1])), (1, label.clone())];
        dom.run(&tree.apply(&update(first, 0, true), 1.0));
        assert_eq!(dom.reachable(), [0, 1]);
        assert_eq!(dom.made.len(), 2);

        // Transition 1: non-ghost -> ghost (becomes a live message), parent NOT in update.nodes.
        let ops = tree.apply(
            &update(vec![(1, message_node("Saved", Live::Polite))], 0, false),
            1.0,
        );
        assert!(ops.contains(&Op::Remove { id: 1 }), "{ops:?}");
        assert!(
            ops.contains(&Op::Children {
                id: 0,
                children: vec![]
            }),
            "{ops:?}"
        );
        dom.run(&ops);
        assert!(!dom.made.contains_key(&1), "ghost element must not leak");
        assert_eq!(dom.reachable(), [0]);
        assert_eq!(dom.made.len(), 1);
        assert_eq!(dom.said, [(false, "Saved".to_string())]);

        // Transition 2: ghost -> non-ghost again, parent NOT in update.nodes.
        // Previously panicked with "1 twice" or left node 1 detached from parent 0.
        let ops = tree.apply(&update(vec![(1, label)], 0, false), 1.0);
        assert!(ops.contains(&Op::Create { id: 1 }), "{ops:?}");
        assert!(
            ops.contains(&Op::Children {
                id: 0,
                children: vec![1]
            }),
            "{ops:?}"
        );
        dom.run(&ops);
        assert_eq!(dom.reachable(), [0, 1]);
        assert_eq!(dom.made.len(), 2);
        assert_eq!(dom.made[&1].text, "Status");
    }

    #[test]
    fn ghost_to_non_ghost_without_parent_in_update_attaches_element() {
        let mut tree = Tree::default();
        let mut dom = Dom::default();
        let first = vec![
            (0, node(Role::Window, &[1, 2])),
            (1, Node::new(Role::TextRun)),
            (2, Node::new(Role::Button)),
        ];
        dom.run(&tree.apply(&update(first, 0, true), 1.0));
        assert_eq!(dom.reachable(), [0, 2]);
        assert!(!dom.made.contains_key(&1));

        // Node 1 becomes a non-ghost label while parent 0 is absent from update.nodes.
        let mut label = Node::new(Role::Label);
        label.set_value("Visible");
        let ops = tree.apply(&update(vec![(1, label)], 0, false), 1.0);
        assert_eq!(
            ops.iter()
                .filter(|o| matches!(o, Op::Children { id: 0, .. }))
                .count(),
            1,
            "parent emits Op::Children exactly once: {ops:?}"
        );
        dom.run(&ops);
        assert_eq!(dom.reachable(), [0, 1, 2]);
        assert_eq!(dom.made.len(), 3);
        assert_eq!(dom.made[&1].text, "Visible");
    }

    #[test]
    fn dropping_a_node_after_or_during_ghost_transition_does_not_leak_or_double_remove() {
        // Case A: non-ghost -> ghost in update 1, then dropped in update 2.
        let mut tree = Tree::default();
        let mut dom = Dom::default();
        let first = vec![(0, node(Role::Window, &[1])), (1, Node::new(Role::Button))];
        dom.run(&tree.apply(&update(first, 0, true), 1.0));
        dom.run(&tree.apply(&update(vec![(1, Node::new(Role::TextRun))], 0, false), 1.0));
        assert!(!dom.made.contains_key(&1));

        let ops = tree.apply(&update(vec![(0, node(Role::Window, &[]))], 0, false), 1.0);
        assert!(
            !ops.iter().any(|o| matches!(o, Op::Remove { id: 1 })),
            "already-removed ghost must not emit Op::Remove again: {ops:?}"
        );
        dom.run(&ops);
        assert_eq!(dom.reachable(), [0]);
        assert_eq!(dom.made.len(), 1);

        // Case B: non-ghost -> ghost AND dropped in the same update.
        let mut tree = Tree::default();
        let mut dom = Dom::default();
        let first = vec![(0, node(Role::Window, &[1])), (1, Node::new(Role::Button))];
        dom.run(&tree.apply(&update(first, 0, true), 1.0));
        let ops = tree.apply(
            &update(
                vec![(0, node(Role::Window, &[])), (1, Node::new(Role::TextRun))],
                0,
                false,
            ),
            1.0,
        );
        assert_eq!(
            ops.iter().filter(|o| **o == Op::Remove { id: 1 }).count(),
            1,
            "mounted node dropped while turning ghost must be removed once: {ops:?}"
        );
        dom.run(&ops);
        assert!(!dom.made.contains_key(&1));
        assert_eq!(dom.reachable(), [0]);

        // Case C: ghost -> non-ghost AND dropped in the same update.
        let mut tree = Tree::default();
        let mut dom = Dom::default();
        let first = vec![(0, node(Role::Window, &[1])), (1, Node::new(Role::TextRun))];
        dom.run(&tree.apply(&update(first, 0, true), 1.0));
        let ops = tree.apply(
            &update(
                vec![(0, node(Role::Window, &[])), (1, Node::new(Role::Button))],
                0,
                false,
            ),
            1.0,
        );
        assert!(
            !ops.iter()
                .any(|o| matches!(o, Op::Remove { id: 1 } | Op::Create { id: 1 })),
            "unmounted ghost dropped while turning non-ghost needs no create or remove: {ops:?}"
        );
        dom.run(&ops);
        assert_eq!(dom.reachable(), [0]);
        assert_eq!(dom.made.len(), 1);
    }

    #[test]
    fn ghost_transition_with_parent_in_update_emits_children_once() {
        let mut tree = Tree::default();
        let mut dom = Dom::default();
        let first = vec![
            (0, node(Role::Window, &[1, 2])),
            (1, Node::new(Role::Button)),
            (2, Node::new(Role::Button)),
        ];
        dom.run(&tree.apply(&update(first, 0, true), 1.0));
        let ops = tree.apply(
            &update(
                vec![
                    (0, node(Role::Window, &[1, 2])),
                    (1, Node::new(Role::TextRun)),
                ],
                0,
                false,
            ),
            1.0,
        );
        assert_eq!(
            ops.iter()
                .filter(|o| matches!(o, Op::Children { id: 0, .. }))
                .count(),
            1,
            "parent in both touched and rechild must emit Op::Children once: {ops:?}"
        );
        dom.run(&ops);
        assert_eq!(dom.reachable(), [0, 2]);
        assert_eq!(dom.made.len(), 2);
    }
}
