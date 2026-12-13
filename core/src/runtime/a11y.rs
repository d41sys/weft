//! The runtime's side of accessibility: builds the tree the kept nodes make for assistive tools
//! while one is attached, sends only the nodes that changed since it last looked, tells live
//! regions, and carries out what the tools ask (press, focus, scroll into view, set a value, set
//! the selection of a field) through the same code the pointer and the keys use.
//!
//! Nothing here runs while no tool is attached (`set_a11y_active`). When one is, the tree is
//! built again only when something that can change it happened since: the view ran, nodes were
//! placed or scrolled again, the focus moved, a field was edited (all of which pass through the
//! settle step of a frame), or a live region's quiet time ran out. A frame in which none of
//! these did builds nothing and sends nothing; one in which they did sends the nodes whose
//! content is not what the tool has. A node's id is made from the kept node's id, so a node that
//! is still there is the same node to the tool.

use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex};

use accesskit::{
    Action, ActionData, ActionRequest, CustomAction, Node, NodeId as AkId, Rect as AkRect,
    Role as AkRole, TextPosition, TextSelection, Toggled, TreeId, TreeInfo, TreeUpdate,
};
use serde_json::Value;
use weft_base::{Point, Rect, Transform};

use super::RuntimeCore;
use super::scrolling::ReqKind;
use crate::a11y::{self, Adjust, Live, ROOT, Track, node_id, run_id};
use crate::el::{Key, Props, Role};
use crate::field::Part;
use crate::keep::{Node as Kept, NodeId};
use crate::motion;
use crate::scroll::{LINE, PAGE};

const MAX_WARNED_KEYS: usize = 256;

static WARNED_UNNAMED_INPUTS: LazyLock<Mutex<HashSet<String>>> =
    LazyLock::new(|| Mutex::new(HashSet::new()));

fn format_unnamed_input_warning(key: Option<&str>, id: NodeId) -> String {
    match key {
        Some(k) => format!(
            "weft[a11y]: focusable text input `{k}` has no accessible name (set `.label(...)` or `.labelled_by(...)`)"
        ),
        None => format!(
            "weft[a11y]: focusable text input (node #{id}) has no accessible name (set `.label(...)` or `.labelled_by(...)`)"
        ),
    }
}

fn record_warning_once(seen: &mut HashSet<String>, key: Option<&str>, id: NodeId) -> bool {
    if seen.len() >= MAX_WARNED_KEYS {
        return false;
    }
    let dedup_key = match key {
        Some(k) => format!("key:{k}"),
        None => format!("node:{id}"),
    };
    seen.insert(dedup_key)
}

fn warn_unnamed_input_once(key: Option<&str>, id: NodeId) {
    if weft_base::dev::var("WEFT_A11Y_WARN").as_deref() != Some("1") {
        return;
    }
    let Ok(mut seen) = WARNED_UNNAMED_INPUTS.lock() else {
        return;
    };
    if record_warning_once(&mut seen, key, id) {
        eprintln!("{}", format_unnamed_input_warning(key, id));
    }
}

/// What a walk of the kept nodes makes.
struct Built {
    nodes: Vec<(AkId, Node)>,
    keys: Vec<(AkId, String)>,
    /// The id the node of each kept node stands for it by, when it has one.
    exposed: Vec<Option<AkId>>,
    /// The live regions and what each says, block by block; whether the region is live only
    /// because of its role (an alert, a status), which is told whole when it appears.
    lives: Vec<(NodeId, Live, Vec<String>, bool)>,
    /// The nodes that name, describe or control others by key: the node and its kept node.
    relations: Vec<(AkId, usize)>,
}

struct Walk<'a> {
    rt: &'a RuntimeCore,
    scale: f64,
    built: Built,
    /// Caret browsing: where the selection begins and ends, as a text and a byte in it.
    caret: Option<((usize, usize), (usize, usize))>,
}

/// What `Walk::open` made of a node before its children: nothing more to do, a node that is
/// not exposed and stands for its children, or a tree node to end after them.
enum Opened {
    Done(Vec<AkId>),
    Through {
        inner: Transform,
        disabled: bool,
        hidden: bool,
    },
    Node(Open),
}

/// A tree node `Walk::open` began: `inner` is what is around its children, and its children are
/// left out when it is `read_whole`.
struct Open {
    node: Node,
    inner: Transform,
    disabled: bool,
    hidden: bool,
    r: Rect,
    ak_role: AkRole,
    read_whole: bool,
}

/// The box and the transforms of a node as the layout leaves it: motion that is on its way
/// does not move what the tools see, which would send the node on every frame of it.
fn laid(n: &Kept, acc: &Transform) -> (Rect, Transform, Transform) {
    let mut xf = motion::transform(n.rect, n.props.translate, n.props.scale, n.props.rotate);
    // Where a sticky node is kept, and where a held one is, is where a tool finds them.
    let (dx, dy) = n.carried();
    if dx != 0.0 || dy != 0.0 {
        xf = xf.then(&Transform::translate(dx, dy));
    }
    let to_window = if xf.is_identity() { *acc } else { xf.then(acc) };
    let r = if to_window.is_identity() {
        n.rect
    } else {
        to_window.map_rect(&n.rect)
    };
    // What is in the node is carried by its shift on the way to the window.
    let inner = if n.shift == (0.0, 0.0) {
        to_window
    } else {
        Transform::translate(n.shift.0 as f32, n.shift.1 as f32).then(&to_window)
    };
    (r, to_window, inner)
}

impl Walk<'_> {
    fn bounds(&self, r: Rect) -> AkRect {
        let s = self.scale;
        AkRect {
            x0: f64::from(r.x) * s,
            y0: f64::from(r.y) * s,
            x1: f64::from(r.x + r.w) * s,
            y1: f64::from(r.y + r.h) * s,
        }
    }

    /// The text in the node and what is in it, a space between the parts.
    fn content(&self, i: usize, out: &mut String) {
        let n = &self.rt.nodes[i];
        if n.leaving || n.props.a11y.hidden {
            return;
        }
        // A text is what it says (the links in a paragraph say the same again), a label is its
        // own name; anything else is what is in it.
        let own = n.props.text.as_deref().or(n.props.label.as_deref());
        if let Some(t) = own {
            let t = t.trim();
            if !t.is_empty() {
                if !out.is_empty() {
                    out.push(' ');
                }
                out.push_str(t);
            }
            return;
        }
        if n.field.is_none() {
            for &c in &n.children {
                self.content(c, out);
            }
        }
    }

    /// The blocks of a live region: its text, or the text of each child.
    fn blocks(&self, i: usize) -> Vec<String> {
        let n = &self.rt.nodes[i];
        if n.leaving || n.props.a11y.hidden {
            return Vec::new();
        }
        if let Some(t) = &n.props.text {
            return Some(t.trim().to_string())
                .filter(|t| !t.is_empty())
                .into_iter()
                .collect();
        }
        n.children
            .iter()
            .map(|&c| {
                let mut s = String::new();
                self.content(c, &mut s);
                s
            })
            .filter(|s| !s.is_empty())
            .collect()
    }

    /// Whether anything in the node's subtree takes the focus, is pressed or is a link.
    fn interactive_inside(&self, i: usize) -> bool {
        self.rt.nodes[i].children.iter().any(|&c| {
            let n = &self.rt.nodes[c];
            !n.leaving
                && !n.props.a11y.hidden
                && (n.props.focusable
                    || RuntimeCore::presses(n)
                    || n.props.link.is_some()
                    || n.field.is_some()
                    || self.interactive_inside(c))
        })
    }

    /// The nodes the children of `i` make, in order. The rows of a list know their place.
    fn children(&mut self, i: usize, inner: &Transform, disabled: bool, hidden: bool) -> Vec<AkId> {
        let rt = self.rt;
        let n = &rt.nodes[i];
        let rows = n.list.as_deref().map(|l| &l.idx);
        let spec = n.props.list.as_ref();
        // The rows of a grid are told by their place in it, not as items of a set.
        let grid = matches!(n.props.role, Some(Role::Grid | Role::TreeGrid));
        let mut out = Vec::new();
        for (k, &c) in n.children.iter().enumerate() {
            // A placeholder is a row not built yet: it has nothing to read.
            if n.list.as_deref().is_some_and(|l| l.is_placeholder(k)) {
                continue;
            }
            // The place of a row among the items; a row the app says is not one has none.
            let row = match (rows, spec) {
                (Some(r), Some(spec)) => r.get(k).and_then(|&r| match &spec.items {
                    Some((total, index)) => index(r).map(|at| (at, *total, grid)),
                    None => Some((r, spec.count, grid)),
                }),
                _ => None,
            };
            out.extend(self.walk(c, inner, disabled, hidden, row));
        }
        out
    }

    /// The tree node, or the ones further down that stand for the nodes in it, for kept node
    /// `i`. `acc` carries what is around it to the window; `row` is the place of a row of a list:
    /// its index, the length of the list, and whether the list is a grid.
    fn walk(
        &mut self,
        i: usize,
        acc: &Transform,
        disabled: bool,
        hidden: bool,
        row: Option<(usize, usize, bool)>,
    ) -> Vec<AkId> {
        match self.open(i, acc, disabled, hidden, row) {
            Opened::Done(ids) => ids,
            Opened::Through {
                inner,
                disabled,
                hidden,
            } => self.children(i, &inner, disabled, hidden),
            Opened::Node(o) => {
                let kids = if o.read_whole {
                    Vec::new()
                } else {
                    self.children(i, &o.inner, o.disabled, o.hidden)
                };
                self.close(i, o, kids)
            }
        }
    }

    /// What `walk` makes of node `i` before its children. Out of `walk`, which recurses: a
    /// debug build keeps a slot in the frame for every value made here.
    #[inline(never)]
    fn open(
        &mut self,
        i: usize,
        acc: &Transform,
        disabled: bool,
        hidden: bool,
        row: Option<(usize, usize, bool)>,
    ) -> Opened {
        let rt = self.rt;
        let n = &rt.nodes[i];
        let p = &n.props;
        if n.leaving {
            return Opened::Done(Vec::new());
        }
        let disabled = disabled || p.disabled;
        let hidden = hidden || p.a11y.hidden;
        let (r, _, inner) = laid(n, acc);
        let implied = match p.role {
            Some(Role::Alert) => Some(Live::Assertive),
            Some(Role::Status) => Some(Live::Polite),
            _ => None,
        };
        if !hidden && let Some(live) = p.a11y.live.or(implied).filter(|l| *l != Live::Off) {
            self.built
                .lives
                .push((n.id, live, self.blocks(i), p.a11y.live.is_none()));
        }
        if n.field.is_some() {
            let id = self.field(i, acc, r, disabled, hidden);
            return Opened::Done(vec![id]);
        }

        let pressable = RuntimeCore::presses(n);
        let text = p.text.as_deref().map(str::trim).filter(|t| !t.is_empty());
        let role = p.role.unwrap_or(Role::Generic);
        let exposed = row.is_some()
            || role != Role::Generic && (role != Role::Text || text.is_some() || pressable)
            || p.key.is_some()
            || p.label.is_some()
            || p.focusable
            || pressable
            || n.scroll.is_some()
            || n.list.is_some()
            || p.a11y != Default::default()
            || (text.is_some() && p.role.is_none());
        if !exposed {
            return Opened::Through {
                inner,
                disabled,
                hidden,
            };
        }
        let ak_role = match role {
            Role::Button => AkRole::Button,
            Role::Switch => AkRole::Switch,
            Role::Checkbox => AkRole::CheckBox,
            Role::Link => AkRole::Link,
            Role::Heading => AkRole::Heading,
            Role::Image => AkRole::Image,
            Role::Video => AkRole::Video,
            Role::List => AkRole::List,
            Role::ListItem => AkRole::ListItem,
            Role::Group => AkRole::Group,
            Role::Textbox => AkRole::TextInput,
            Role::Password => AkRole::PasswordInput,
            Role::Dialog => AkRole::Dialog,
            Role::Menu => AkRole::Menu,
            Role::MenuItem if p.checked.is_some() => AkRole::MenuItemCheckBox,
            Role::MenuItem => AkRole::MenuItem,
            Role::Tooltip => AkRole::Tooltip,
            Role::ListBox => AkRole::ListBox,
            Role::Option => AkRole::ListBoxOption,
            Role::ComboBox => AkRole::ComboBox,
            Role::Alert => AkRole::Alert,
            Role::Status => AkRole::Status,
            Role::Disclosure => AkRole::Details,
            Role::Summary => AkRole::DisclosureTriangle,
            Role::Slider => AkRole::Slider,
            Role::SpinButton => AkRole::SpinButton,
            Role::Radio => AkRole::RadioButton,
            Role::RadioGroup => AkRole::RadioGroup,
            Role::Tab => AkRole::Tab,
            Role::TabList => AkRole::TabList,
            Role::TabPanel => AkRole::TabPanel,
            Role::ProgressBar => AkRole::ProgressIndicator,
            Role::Toolbar => AkRole::Toolbar,
            Role::Separator => AkRole::Splitter,
            Role::Navigation => AkRole::Navigation,
            Role::Splitter => AkRole::Splitter,
            Role::Feed => AkRole::Feed,
            Role::Article => AkRole::Article,
            Role::Banner => AkRole::Banner,
            Role::Main => AkRole::Main,
            Role::ContentInfo => AkRole::ContentInfo,
            Role::Complementary => AkRole::Complementary,
            Role::Region => AkRole::Region,
            Role::Search => AkRole::Search,
            Role::Form => AkRole::Form,
            Role::Grid => AkRole::Grid,
            Role::TreeGrid => AkRole::TreeGrid,
            Role::Tree => AkRole::Tree,
            Role::TreeItem => AkRole::TreeItem,
            Role::Row => AkRole::Row,
            Role::Cell => AkRole::Cell,
            Role::ColumnHeader => AkRole::ColumnHeader,
            Role::RowHeader => AkRole::RowHeader,
            Role::Text | Role::Generic => {
                if pressable {
                    AkRole::Button
                } else if text.is_some() {
                    AkRole::Label
                } else if row.is_some() {
                    AkRole::ListItem
                } else if n.scroll.is_some() {
                    AkRole::ScrollView
                } else {
                    AkRole::GenericContainer
                }
            }
        };
        // What a person is told for it as a whole, with nothing more to read inside.
        let whole = matches!(
            ak_role,
            AkRole::Button
                | AkRole::Switch
                | AkRole::CheckBox
                | AkRole::Link
                | AkRole::Heading
                | AkRole::Image
                | AkRole::MenuItem
                | AkRole::MenuItemCheckBox
                | AkRole::ListBoxOption
                | AkRole::ComboBox
                | AkRole::DisclosureTriangle
                | AkRole::RadioButton
                | AkRole::Tab
                | AkRole::Slider
                | AkRole::SpinButton
                | AkRole::Cell
                | AkRole::ColumnHeader
                | AkRole::RowHeader
        );
        let mut node = Node::new(ak_role);
        node.set_bounds(self.bounds(r));
        if disabled {
            node.set_disabled();
        }
        if ak_role == AkRole::Label {
            // A label is named by its value.
            let said = p.label.as_deref().or(text).unwrap_or_default();
            node.set_value(said.to_string());
        } else if whole || p.label.is_some() || p.tooltip.is_some() {
            let name = match &p.label {
                Some(l) => Some(l.clone()),
                None if whole && ak_role != AkRole::Image => {
                    let mut s = String::new();
                    self.content(i, &mut s);
                    Some(s)
                }
                None => None,
            };
            // What an element is not named is called by its tooltip.
            if let Some(name) = name.filter(|n| !n.is_empty()).or_else(|| p.tooltip.clone()) {
                node.set_label(name);
            }
        }
        if let Some(l) = &p.link {
            node.set_url(l.url.clone());
        }
        if let Some(c) = p.checked {
            node.set_toggled(if p.a11y.mixed {
                Toggled::Mixed
            } else {
                Toggled::from(c)
            });
        }
        if let Some(v) = &p.a11y.value {
            node.set_value(v.clone());
        }
        if let Some((now, min, max, step)) = p.a11y.range {
            node.set_numeric_value(now);
            node.set_min_numeric_value(min);
            node.set_max_numeric_value(max);
            node.set_numeric_value_step(step);
        }
        if p.a11y.invalid {
            node.set_invalid(accesskit::Invalid::True);
        }
        if p.a11y.required {
            node.set_required();
        }
        if p.a11y.modal {
            node.set_modal();
        }
        if p.a11y.busy {
            node.set_busy();
        }
        if let Some(vertical) = p.a11y.vertical {
            node.set_orientation(if vertical {
                accesskit::Orientation::Vertical
            } else {
                accesskit::Orientation::Horizontal
            });
        }
        if let Some(d) = &p.a11y.description {
            node.set_description(d.clone());
        }
        self.extras(&mut node, i, node_id(n.id), disabled, hidden);
        if let Some(e) = p.a11y.expanded {
            node.set_expanded(e);
            if (pressable || p.on_expand.is_some()) && !disabled && !hidden {
                node.add_action(if e { Action::Collapse } else { Action::Expand });
            }
        }
        if let Some(s) = p.a11y.selected {
            node.set_selected(s);
        }
        if !hidden {
            node.add_action(Action::ScrollIntoView);
            if !disabled {
                if pressable {
                    node.add_action(Action::Click);
                }
                if p.on_adjust.is_some() {
                    node.add_action(Action::Increment);
                    node.add_action(Action::Decrement);
                    node.add_action(Action::SetValue);
                }
            }
            if rt.can_focus(i) && !(p.link.is_some() && n.frags.is_empty()) {
                node.add_action(Action::Focus);
                if matches!(
                    ak_role,
                    AkRole::TextInput | AkRole::MultilineTextInput | AkRole::PasswordInput
                ) && !disabled
                {
                    let has_name = p
                        .label
                        .as_deref()
                        .or(p.tooltip.as_deref())
                        .is_some_and(|s| !s.trim().is_empty())
                        || !p.a11y.labelled_by.is_empty();
                    if !has_name {
                        warn_unnamed_input_once(p.key.as_ref().map(|k| k.as_str()), n.id);
                    }
                }
            }
        }
        if let Some(spec) = &p.list {
            let n = spec.items.as_ref().map_or(spec.count, |(c, _)| *c);
            if matches!(role, Role::Grid | Role::TreeGrid) {
                node.set_row_count(n);
            } else {
                node.set_size_of_set(n);
            }
        }
        match row {
            Some((at, _, true)) => node.set_row_index(at),
            Some((at, count, false)) => {
                node.set_position_in_set(at);
                node.set_size_of_set(count);
            }
            None => {}
        }
        if let Some((rows, columns)) = p.a11y.grid {
            node.set_row_count(rows);
            node.set_column_count(columns);
        }
        if let Some(at) = p.a11y.row_index {
            node.set_row_index(at);
        }
        if let Some(at) = p.a11y.column_index {
            node.set_column_index(at);
        }
        if let Some((at, count)) = p.a11y.position {
            node.set_position_in_set(at);
            node.set_size_of_set(count);
        }
        if let Some(order) = p.a11y.sort {
            node.set_sort_direction(order.to_ak());
        }
        if p.a11y.multiselectable {
            node.set_multiselectable();
        }
        if let Some(sc) = n.scroll.as_deref() {
            let s = self.scale;
            node.set_clips_children();
            node.set_scroll_x(sc.x * s);
            node.set_scroll_x_min(0.0);
            node.set_scroll_x_max(sc.max_x * s);
            node.set_scroll_y(sc.y * s);
            node.set_scroll_y_min(0.0);
            node.set_scroll_y_max(sc.max_y * s);
            if !hidden {
                if sc.max_y > 0.0 {
                    node.add_action(Action::ScrollUp);
                    node.add_action(Action::ScrollDown);
                }
                if sc.max_x > 0.0 {
                    node.add_action(Action::ScrollLeft);
                    node.add_action(Action::ScrollRight);
                }
            }
        }
        // A thing that is read whole has its subtree left out, unless something in it is
        // for the person to reach.
        let read_whole = hidden || (whole && !self.interactive_inside(i));
        Opened::Node(Open {
            node,
            inner,
            disabled,
            hidden,
            r,
            ak_role,
            read_whole,
        })
    }

    /// Ends the tree node `open` began for node `i`, with the nodes its children made, `kids`.
    #[inline(never)]
    fn close(&mut self, i: usize, open: Open, mut kids: Vec<AkId>) -> Vec<AkId> {
        let Open {
            mut node,
            hidden,
            r,
            ak_role,
            ..
        } = open;
        let rt = self.rt;
        let n = &rt.nodes[i];
        let p = &n.props;
        if let Some(sc) = n.scroll.as_deref()
            && !hidden
        {
            self.bars(i, sc, r, &mut kids);
        }
        if ak_role == AkRole::Label && rt.browse && !hidden && kids.is_empty() {
            kids = self.text_runs(i, r, &mut node);
        }
        if !kids.is_empty() {
            node.set_children(kids);
        }
        let id = node_id(n.id);
        if let Some(k) = &p.key {
            self.built.keys.push((id, k.as_str().to_string()));
        }
        self.built.exposed[i] = Some(id);
        self.built.nodes.push((id, node));
        vec![id]
    }

    /// The text runs of the text of node `i`, whose box in the window is `r`, for caret browsing:
    /// a tool reads the text by line and finds the caret and the selection in them. The ends of
    /// the selection are put on the node that holds the caret; one that is in another text is
    /// at the edge of this one that is toward it.
    fn text_runs(&mut self, i: usize, r: Rect, node: &mut Node) -> Vec<AkId> {
        let rt = self.rt;
        let n = &rt.nodes[i];
        let Some(text) = n.props.text.as_deref() else {
            return Vec::new();
        };
        let layout = n.text.clone();
        let runs = a11y::runs(text, layout.as_deref());
        let at = Point::new(
            r.x + n.border[3] + n.padding[3],
            r.y + n.border[0] + n.padding[0],
        );
        let s = self.scale as f32;
        let mut ids = Vec::with_capacity(runs.len());
        for (k, run) in runs.iter().enumerate() {
            let rid = run_id(n.id, k);
            let mut rn = Node::new(AkRole::TextRun);
            rn.set_value(text[run.start..run.end].to_string());
            rn.set_character_lengths(run.lengths.clone());
            if !run.words.is_empty() {
                rn.set_word_starts(run.words.clone());
            }
            match &run.geom {
                Some(g) => {
                    rn.set_bounds(self.bounds(Rect::new(at.x + g.x, at.y + g.y, g.w, g.h)));
                    rn.set_character_positions(g.starts.iter().map(|v| v * s).collect::<Vec<_>>());
                    rn.set_character_widths(g.widths.iter().map(|v| v * s).collect::<Vec<_>>());
                }
                None => rn.set_bounds(self.bounds(r)),
            }
            self.built.nodes.push((rid, rn));
            ids.push(rid);
        }
        if let Some((anchor, focus)) = self.caret
            && focus.0 == i
            && !runs.is_empty()
        {
            let place = |(u, byte): (usize, usize)| {
                let byte = match u.cmp(&i) {
                    std::cmp::Ordering::Less => 0,
                    std::cmp::Ordering::Equal => byte,
                    std::cmp::Ordering::Greater => text.len(),
                };
                let (k, c) = a11y::locate(&runs, byte);
                TextPosition {
                    node: run_id(n.id, k),
                    character_index: c,
                }
            };
            node.set_text_selection(TextSelection {
                anchor: place(anchor),
                focus: place(focus),
            });
        }
        ids
    }

    /// The node of a text field and its text runs.
    fn field(&mut self, i: usize, acc: &Transform, r: Rect, disabled: bool, hidden: bool) -> AkId {
        let rt = self.rt;
        let n = &rt.nodes[i];
        let p: &Props = &n.props;
        let st = n.field.as_deref().expect("a field");
        let f = p.field.as_deref().expect("a field");
        let (_, _, inner) = laid(n, acc);
        let (text, runs, runs_at) = if f.masked || hidden {
            (String::new(), Vec::new(), Point::ZERO)
        } else {
            rt.field_runs(i, &inner)
        };
        let id = node_id(n.id);
        let mut node = Node::new(if f.masked {
            AkRole::PasswordInput
        } else if f.multiline {
            AkRole::MultilineTextInput
        } else {
            AkRole::TextInput
        });
        node.set_bounds(self.bounds(r));
        let s = self.scale as f32;
        let mut run_ids = Vec::with_capacity(runs.len());
        for (k, run) in runs.iter().enumerate() {
            let rid = run_id(n.id, k);
            let mut rn = Node::new(AkRole::TextRun);
            rn.set_value(text[run.start..run.end].to_string());
            rn.set_character_lengths(run.lengths.clone());
            if !run.words.is_empty() {
                rn.set_word_starts(run.words.clone());
            }
            match &run.geom {
                Some(g) => {
                    rn.set_bounds(self.bounds(Rect::new(
                        runs_at.x + g.x,
                        runs_at.y + g.y,
                        g.w,
                        g.h,
                    )));
                    rn.set_character_positions(g.starts.iter().map(|v| v * s).collect::<Vec<_>>());
                    rn.set_character_widths(g.widths.iter().map(|v| v * s).collect::<Vec<_>>());
                }
                None => rn.set_bounds(self.bounds(r)),
            }
            self.built.nodes.push((rid, rn));
            run_ids.push(rid);
        }
        // Each mark is a node of its own, with the name the app gave it: a mention is
        // `Ada Lovelace` to a tool, whatever is drawn.
        if !f.masked && !hidden && !st.buf.marks().is_empty() {
            let shown = st.shown();
            let layout = rt
                .field_parts(i)
                .and_then(|(_, t)| rt.nodes[t].text.clone())
                .filter(|l| l.text_len == shown.len());
            for (k, m) in st.buf.marks().iter().enumerate() {
                let mid = run_id(n.id, runs.len() + k);
                let mut mn = Node::new(if m.is_link() {
                    AkRole::Link
                } else {
                    AkRole::Label
                });
                let name = m
                    .name
                    .clone()
                    .or_else(|| m.shown.clone())
                    .unwrap_or_else(|| st.buf.text()[m.range.clone()].to_string());
                mn.set_label(name.clone());
                mn.set_value(name);
                if m.is_link() {
                    mn.set_url(m.payload.clone());
                }
                let at = layout
                    .as_ref()
                    .and_then(|l| {
                        l.selection_rects(shown.range(m.range.clone()))
                            .first()
                            .copied()
                    })
                    .map_or(r, |q| Rect::new(runs_at.x + q.x, runs_at.y + q.y, q.w, q.h));
                mn.set_bounds(self.bounds(at));
                if let Some(key) = &p.key {
                    self.built.keys.push((mid, format!("{key}/mark-{k}")));
                }
                self.built.nodes.push((mid, mn));
                run_ids.push(mid);
            }
        }
        // What a masked field holds is not said to a tool: only that it is a password field.
        if !f.masked {
            node.set_value(text.clone());
        }
        if st.buf.display_text().is_empty()
            && let Some(ph) = f.placeholder.as_deref().filter(|p| !p.is_empty())
        {
            node.set_placeholder(ph.to_string());
        }
        if let Some(l) = &p.label {
            node.set_label(l.clone());
        } else if let Some(t) = &p.tooltip {
            node.set_label(t.clone());
        }
        if p.a11y.invalid {
            node.set_invalid(accesskit::Invalid::True);
        }
        if p.a11y.required {
            node.set_required();
        }
        if p.a11y.busy {
            node.set_busy();
        }
        if let Some(d) = &p.a11y.description {
            node.set_description(d.clone());
        }
        self.extras(&mut node, i, id, disabled, hidden);
        if let Some(e) = p.a11y.expanded {
            node.set_expanded(e);
            if (RuntimeCore::presses(n) || p.on_expand.is_some()) && !disabled && !hidden {
                node.add_action(if e { Action::Collapse } else { Action::Expand });
            }
        }
        if f.read_only {
            node.set_read_only();
        }
        if disabled {
            node.set_disabled();
        }
        // The caret and the selection, as places in the runs. While an input method composes,
        // the caret is where its text ends.
        let (a, h) = match st.buf.preedit_range() {
            Some(pr) => (pr.end, pr.end),
            None => (
                st.buf.to_display(st.buf.anchor()),
                st.buf.to_display(st.buf.head()),
            ),
        };
        let at = |byte: usize| {
            let (k, c) = a11y::locate(&runs, byte);
            TextPosition {
                node: run_id(n.id, k),
                character_index: c,
            }
        };
        if !runs.is_empty() {
            node.set_text_selection(TextSelection {
                anchor: at(a),
                focus: at(h),
            });
        }
        if !run_ids.is_empty() {
            node.set_children(run_ids);
        }
        if !hidden {
            node.add_action(Action::ScrollIntoView);
            if !disabled {
                if !f.read_only {
                    node.add_action(Action::SetValue);
                    node.add_action(Action::ReplaceSelectedText);
                }
                if !f.masked {
                    node.add_action(Action::SetTextSelection);
                }
            }
            if rt.can_focus(i) {
                node.add_action(Action::Focus);
                if !disabled {
                    let has_name = p
                        .label
                        .as_deref()
                        .or(p.tooltip.as_deref())
                        .is_some_and(|s| !s.trim().is_empty())
                        || !p.a11y.labelled_by.is_empty();
                    if !has_name {
                        warn_unnamed_input_once(p.key.as_ref().map(|k| k.as_str()), n.id);
                    }
                }
            }
        }
        if let Some(k) = &p.key {
            self.built.keys.push((id, k.as_str().to_string()));
        }
        self.built.exposed[i] = Some(id);
        self.built.nodes.push((id, node));
        id
    }

    /// Points the nodes that are named, described or controlled by others at them, by the keys
    /// they were given. A key that no node the tools have stands for points at nothing.
    fn relate(&mut self) {
        if self.built.relations.is_empty() {
            return;
        }
        let by_key: HashMap<&str, AkId> = self
            .built
            .keys
            .iter()
            .map(|(id, k)| (k.as_str(), *id))
            .collect();
        let at: HashMap<AkId, usize> = self
            .built
            .nodes
            .iter()
            .enumerate()
            .map(|(k, (id, _))| (*id, k))
            .collect();
        let find = |keys: &[Key]| -> Vec<AkId> {
            keys.iter()
                .filter_map(|k| by_key.get(k.as_str()).copied())
                .collect()
        };
        let mut made = Vec::with_capacity(self.built.relations.len());
        for &(id, i) in &self.built.relations {
            let a = &self.rt.nodes[i].props.a11y;
            made.push((
                at[&id],
                find(&a.controls),
                find(&a.labelled_by),
                find(&a.described_by),
                a.active
                    .as_ref()
                    .and_then(|k| by_key.get(k.as_str()).copied()),
            ));
        }
        for (k, controls, labelled_by, described_by, active) in made {
            let node = &mut self.built.nodes[k].1;
            if let Some(active) = active {
                node.set_active_descendant(active);
            }
            if !controls.is_empty() {
                node.set_controls(controls);
            }
            if !labelled_by.is_empty() {
                node.set_labelled_by(labelled_by);
            }
            if !described_by.is_empty() {
                node.set_described_by(described_by);
            }
        }
    }

    /// What an element says beyond its role and name: what kind of thing it is, what it opens,
    /// how it completes, its level, its custom actions, whether it is left out, and (once every
    /// node is made) the nodes it points to.
    fn extras(&mut self, node: &mut Node, i: usize, id: AkId, disabled: bool, hidden: bool) {
        let rt = self.rt;
        let a = &rt.nodes[i].props.a11y;
        if let Some(current) = a.current {
            node.set_aria_current(current.to_ak());
        }
        if let Some(d) = &a.role_description {
            node.set_role_description(d.clone());
        }
        if let Some(p) = a.popup {
            node.set_has_popup(p.to_ak());
        }
        if let Some(c) = a.autocomplete {
            node.set_auto_complete(c.to_ak());
        }
        // A heading with no level is level 2, as in the markup it is modelled on.
        let level = a.level.or((node.role() == AkRole::Heading).then_some(2));
        if let Some(l) = level {
            node.set_level(usize::from(l));
        }
        if hidden {
            node.set_hidden();
        }
        if !a.actions.is_empty() {
            node.set_custom_actions(
                a.actions
                    .iter()
                    .enumerate()
                    .map(|(k, d)| CustomAction {
                        id: k as i32,
                        description: d.clone(),
                    })
                    .collect::<Vec<_>>(),
            );
            if !disabled && !hidden {
                node.add_action(Action::CustomAction);
            }
        }
        if !(a.controls.is_empty()
            && a.labelled_by.is_empty()
            && a.described_by.is_empty()
            && a.active.is_none())
        {
            self.built.relations.push((id, i));
        }
    }

    /// The scroll bars of a scroll view, as nodes of their own after its children: they have the
    /// place of the bar and its position, and the tool's scroll requests on them go to the view.
    fn bars(&mut self, i: usize, sc: &crate::scroll::Scroll, r: Rect, kids: &mut Vec<AkId>) {
        let n = &self.rt.nodes[i];
        let tb = &self.rt.theme.scrollbar;
        let thick = tb.width_active + tb.inset;
        let s = self.scale;
        let hide_x = n.props.scroll.hide_bar_x;
        let hide_y = n.props.scroll.hide_bar_y;
        for (k, vertical) in [true, false].into_iter().enumerate() {
            let (max, now, track) = if vertical {
                (
                    sc.max_y,
                    sc.y,
                    Rect::new(r.x + r.w - thick, r.y, thick, r.h),
                )
            } else {
                (
                    sc.max_x,
                    sc.x,
                    Rect::new(r.x, r.y + r.h - thick, r.w, thick),
                )
            };
            if max <= 0.0 || (!vertical && hide_x) || (vertical && hide_y) {
                continue;
            }
            let mut bar = Node::new(AkRole::ScrollBar);
            bar.set_bounds(self.bounds(track));
            bar.set_orientation(if vertical {
                accesskit::Orientation::Vertical
            } else {
                accesskit::Orientation::Horizontal
            });
            bar.set_numeric_value(now * s);
            bar.set_min_numeric_value(0.0);
            bar.set_max_numeric_value(max * s);
            let (back, forward) = if vertical {
                (Action::ScrollUp, Action::ScrollDown)
            } else {
                (Action::ScrollLeft, Action::ScrollRight)
            };
            bar.add_action(back);
            bar.add_action(forward);
            let id = run_id(n.id, k);
            self.built.nodes.push((id, bar));
            kids.push(id);
        }
    }
}

impl RuntimeCore {
    /// The text of field `fi` as shown, its runs, and where the layout's top left is in the
    /// window. `inner` carries what is in the field to the window.
    fn field_runs(&self, fi: usize, inner: &Transform) -> (String, Vec<a11y::Run>, Point) {
        let st = self.nodes[fi].field.as_deref().expect("a field");
        let text = st.buf.display_text().into_owned();
        let mut layout = None;
        let mut origin = Point::ZERO;
        if let Some((view, t)) = self.field_parts(fi) {
            let tn = &self.nodes[t];
            if tn.props.part == Part::Text {
                layout = tn.text.clone();
            }
            let (_, _, in_view) = laid(&self.nodes[view], inner);
            let (rt, _, _) = laid(tn, &in_view);
            origin = Point::new(
                rt.x + tn.border[3] + tn.padding[3],
                rt.y + tn.border[0] + tn.padding[0],
            );
        }
        let runs = a11y::runs(&text, layout.as_deref());
        (text, runs, origin)
    }

    fn a11y_build(&self) -> (Built, AkId) {
        let mut w = Walk {
            rt: self,
            scale: f64::from(self.scale),
            built: Built {
                nodes: Vec::new(),
                keys: Vec::new(),
                exposed: vec![None; self.nodes.len()],
                lives: Vec::new(),
                relations: Vec::new(),
            },
            caret: if self.browse {
                self.selection_ends()
            } else {
                None
            },
        };
        let top = if self.nodes.is_empty() {
            Vec::new()
        } else {
            w.walk(0, &Transform::IDENTITY, false, false, None)
        };
        let mut root = Node::new(AkRole::Window);
        root.set_bounds(w.bounds(Rect::new(0.0, 0.0, self.size.0, self.size.1)));
        root.set_children(top);
        w.built.nodes.push((ROOT, root));
        w.relate();
        // The focus is on the node that stands for the focused one, or for what is around it.
        let mut focus = ROOT;
        let mut at = self.focus.and_then(|id| self.index_of(id));
        while let Some(i) = at {
            if let Some(id) = w.built.exposed[i] {
                focus = id;
                break;
            }
            at = self.nodes[i].parent;
        }
        // In caret browsing the focus is where the caret is, as the tool keeps to what it reads.
        if let Some((_, (i, _))) = w.caret
            && let Some(id) = w.built.exposed[i]
        {
            focus = id;
        }
        (w.built, focus)
    }

    /// Makes the tool that is attached known (`true`) or gone (`false`). While none is attached
    /// nothing of this is built.
    pub fn set_a11y_active(&mut self, on: bool) {
        if self.a11y.active == on {
            return;
        }
        self.a11y.active = on;
        self.a11y.tracks.clear();
        self.a11y.queue.clear();
        self.a11y.reset();
    }

    /// Tells the attached tool `text` as a live region does, with no element: it goes out with
    /// the next update. Nothing is kept for a tool that is not attached, and `Live::Off` says
    /// nothing.
    pub fn announce(&mut self, text: impl Into<String>, live: Live) {
        let text = text.into();
        if self.a11y.active && live != Live::Off && !text.is_empty() {
            self.a11y.queue.push((live, text));
            self.a11y.stale = true;
        }
    }

    /// Returns whether an assistive technology client is currently attached.
    pub fn a11y_active(&self) -> bool {
        self.a11y.active
    }

    /// What changed in the accessibility tree since the last call, for the tool that is attached:
    /// the whole tree the first time, then only the nodes whose content differs from what the
    /// tool has, and the focus. `None` when the tool has everything, and while none is attached.
    pub fn a11y_update(&mut self) -> Option<TreeUpdate> {
        if !self.a11y.active {
            return None;
        }
        self.a11y_run(false)
    }

    /// The whole accessibility tree, for a tool that has just attached (or asks again).
    pub fn a11y_tree_update(&mut self) -> TreeUpdate {
        if !self.a11y.active {
            self.set_a11y_active(true);
        }
        self.a11y_run(true).expect("a whole tree is always sent")
    }

    fn a11y_run(&mut self, whole: bool) -> Option<TreeUpdate> {
        self.ensure_layout();
        if !whole && self.a11y.initialized && !self.a11y.stale {
            return None;
        }
        self.a11y.stale = false;
        self.stats.a11y_walks += 1;
        let (mut built, focus) = self.a11y_build();

        // Live regions: what they say now, against what was told.
        let clock = self.clock;
        let mut said = Vec::new();
        let mut seen = HashSet::new();
        let told_first = self.a11y.initialized;
        for (id, live, blocks, by_role) in std::mem::take(&mut built.lives) {
            seen.insert(id);
            match self.a11y.tracks.get_mut(&id) {
                Some(t) => t.observe(blocks, live, clock, &mut said),
                None if by_role && told_first => {
                    // An alert or a status that appears while a tool listens is told whole.
                    self.a11y
                        .tracks
                        .insert(id, Track::appeared(&blocks, live, clock, &mut said));
                }
                None => {
                    let mut track = Track::new(blocks, live, clock);
                    track.set_immediate(by_role);
                    self.a11y.tracks.insert(id, track);
                }
            }
        }
        self.a11y.tracks.retain(|id, _| seen.contains(id));
        self.a11y.queue.extend(said);

        // What is told rides in nodes that come and go: a new node with a live property is what
        // the tools read out. They are taken out again by the next update.
        let told = std::mem::take(&mut self.a11y.queue);
        let mut announcing = Vec::with_capacity(told.len());
        for (live, text) in told {
            let id = a11y::announce_id(self.a11y.made);
            self.a11y.made += 1;
            let mut node = Node::new(AkRole::Label);
            node.set_value(text.clone());
            node.set_label(text);
            node.set_live(live.to_ak());
            built.nodes.push((id, node));
            announcing.push(id);
            self.stats.a11y_announced += 1;
        }
        if !announcing.is_empty() {
            let root = built
                .nodes
                .iter_mut()
                .find(|(id, _)| *id == ROOT)
                .map(|(_, n)| n)
                .expect("the root is built");
            let mut kids = root.children().to_vec();
            kids.extend(announcing.iter().copied());
            root.set_children(kids);
            self.a11y.stale = true;
        }

        let first = whole || !self.a11y.initialized;
        let mut changed = Vec::new();
        let mut next = std::collections::HashMap::with_capacity(built.nodes.len());
        for (id, node) in built.nodes {
            if first || self.a11y.sent.get(&id) != Some(&node) {
                changed.push((id, node.clone()));
            }
            next.insert(id, node);
        }
        let focus_moved = self.a11y.focus != focus;
        self.a11y.sent = next;
        self.a11y.keys = built.keys.into_iter().collect();
        self.a11y.focus = focus;
        self.a11y.initialized = true;
        if !first && changed.is_empty() && !focus_moved {
            return None;
        }
        self.stats.a11y_nodes_sent += changed.len() as u64;
        Some(TreeUpdate {
            nodes: changed,
            tree: first.then(|| TreeInfo {
                root: ROOT,
                toolkit_name: Some("weft".to_string()),
                toolkit_version: None,
            }),
            tree_id: TreeId::ROOT,
            focus,
        })
    }

    /// Seconds on the clock until a live region's last block is told, while one waits: the
    /// window wakes then and calls `advance`.
    pub fn a11y_delay(&self) -> Option<f32> {
        if !self.a11y.active {
            return None;
        }
        self.a11y
            .tracks
            .values()
            .filter_map(|t| t.due(self.clock))
            .reduce(f32::min)
    }

    /// The clock moved: a live region whose last block has been still for long enough tells it.
    pub(super) fn a11y_tick(&mut self) {
        if !self.a11y.active {
            return;
        }
        let clock = self.clock;
        let mut said = Vec::new();
        for t in self.a11y.tracks.values_mut() {
            t.tick(clock, &mut said);
        }
        if !said.is_empty() {
            self.a11y.queue.extend(said);
            self.a11y.stale = true;
        }
    }

    /// The tree the attached tool has, as data (see `script`): brings the tool up to date
    /// first. `None` while none is attached.
    pub fn a11y_json(&mut self) -> Option<Value> {
        if !self.a11y.active {
            return None;
        }
        self.a11y_update();
        Some(a11y::dump(
            &self.a11y.sent,
            &self.a11y.keys,
            self.a11y.focus,
            self.scale,
        ))
    }

    /// Whether node `i` or any of its ancestors is marked `a11y_hidden`.
    fn is_a11y_hidden(&self, mut i: usize) -> bool {
        loop {
            if self.nodes[i].props.a11y.hidden {
                return true;
            }
            match self.nodes[i].parent {
                Some(p) => i = p,
                None => return false,
            }
        }
    }

    /// Does what an assistive tool asked. The requests go where a pointer or a key would: a click
    /// is a press, a focus request moves the focus, an edit of a field is a change a person made,
    /// and a scroll moves the view. True when the request was understood and carried out.
    pub fn a11y_action(&mut self, request: ActionRequest) -> bool {
        if !self.a11y.active {
            return false;
        }
        self.ensure_layout();
        let (kept, _) = a11y::split_id(request.target_node);
        let Some(i) = self.index_of(kept) else {
            return false;
        };
        if self.is_leaving(i) || self.is_a11y_hidden(i) {
            return false;
        }
        let id = self.nodes[i].id;
        let disabled = self.is_disabled(i);
        let ok = match request.action {
            Action::ScrollIntoView => {
                self.request_scroll(ReqKind::IntoNode(id));
                true
            }
            Action::Focus => {
                let n = &self.nodes[i];
                if self.can_focus(i) && !(n.props.link.is_some() && n.frags.is_empty()) {
                    self.set_focus(Some(id), true);
                    self.request_scroll(ReqKind::IntoNode(id));
                    true
                } else {
                    false
                }
            }
            _ if disabled => false,
            Action::CustomAction => match request.data {
                Some(ActionData::CustomAction(k)) => {
                    let found = usize::try_from(k)
                        .ok()
                        .and_then(|k| self.nodes[i].props.on_custom.get(k).cloned());
                    found.is_some_and(|h| self.run(&h))
                }
                _ => false,
            },
            Action::Click => Self::presses(&self.nodes[i]) && self.press(i),
            Action::Expand | Action::Collapse => {
                let open = self.nodes[i].props.a11y.expanded;
                let want = request.action == Action::Expand;
                if open != Some(!want) {
                    false
                } else if let Some(h) = self.nodes[i].props.on_expand.clone() {
                    self.act(|s, a| h(s, a, want));
                    true
                } else {
                    Self::presses(&self.nodes[i]) && self.press(i)
                }
            }
            Action::Blur => {
                if self.focus == Some(id) {
                    self.set_focus(None, false);
                }
                true
            }
            Action::Increment => self.a11y_adjust(i, Adjust::Increment),
            Action::Decrement => self.a11y_adjust(i, Adjust::Decrement),
            Action::SetValue if self.nodes[i].props.on_adjust.is_some() => match request.data {
                Some(ActionData::NumericValue(v)) => self.a11y_adjust(i, Adjust::Set(v)),
                Some(ActionData::Value(v)) => match v.trim().parse::<f64>() {
                    Ok(v) => self.a11y_adjust(i, Adjust::Set(v)),
                    Err(_) => false,
                },
                _ => false,
            },
            Action::SetValue => match request.data {
                Some(ActionData::Value(v)) => self.a11y_replace(i, &v, true),
                _ => false,
            },
            Action::ReplaceSelectedText => match request.data {
                Some(ActionData::Value(v)) => self.a11y_replace(i, &v, false),
                _ => false,
            },
            Action::SetTextSelection => match request.data {
                Some(ActionData::SetTextSelection(sel)) => self.a11y_select(i, &sel),
                _ => false,
            },
            Action::ScrollUp | Action::ScrollDown | Action::ScrollLeft | Action::ScrollRight => {
                self.a11y_scroll(i, &request)
            }
            _ => false,
        };
        self.settle_focus();
        ok
    }

    /// Runs the `on_adjust` of node `i` for a tool's step or value.
    fn a11y_adjust(&mut self, i: usize, adjust: Adjust) -> bool {
        let Some(h) = self.nodes[i].props.on_adjust.clone() else {
            return false;
        };
        self.act(|s, a| h(s, a, adjust));
        true
    }

    /// Puts `text` in field `fi` in place of its selection, or of all of it.
    fn a11y_replace(&mut self, fi: usize, text: &str, all: bool) -> bool {
        let editable = self.nodes[fi]
            .props
            .field
            .as_deref()
            .is_some_and(|f| !f.read_only);
        if !editable || self.nodes[fi].field.is_none() {
            return false;
        }
        self.cancel_composition(fi);
        self.edit_field(fi, |b, _, now| {
            if all {
                b.select_all();
            }
            b.insert(text, now);
        });
        true
    }

    /// Selects in field `fi` between two places in its text runs.
    fn a11y_select(&mut self, fi: usize, sel: &TextSelection) -> bool {
        let Some(st) = self.nodes[fi].field.as_deref() else {
            return false;
        };
        if st.buf.is_composing() || st.buf.is_secure() {
            return false;
        }
        let (kept, _) = a11y::split_id(sel.anchor.node);
        if kept != self.nodes[fi].id || a11y::split_id(sel.focus.node).0 != kept {
            return false;
        }
        let (_, runs, _) = self.field_runs(fi, &Transform::IDENTITY);
        let at = |p: &TextPosition| {
            a11y::split_id(p.node)
                .1
                .and_then(|k| a11y::byte_of(&runs, k, p.character_index))
        };
        let (Some(a), Some(h)) = (at(&sel.anchor), at(&sel.focus)) else {
            return false;
        };
        self.edit_field(fi, |b, _, _| b.set_selection(a, h));
        true
    }

    /// Moves the scroll view `i` by a page (or a line) in the direction asked.
    fn a11y_scroll(&mut self, i: usize, request: &ActionRequest) -> bool {
        let Some(sc) = self.nodes[i].scroll.as_deref() else {
            return false;
        };
        let by = match request.data {
            Some(ActionData::ScrollUnit(accesskit::ScrollUnit::Item)) => (LINE, LINE),
            _ => (f64::from(sc.view.0) * PAGE, f64::from(sc.view.1) * PAGE),
        };
        let (x, y) = (sc.x, sc.y);
        let (nx, ny) = match request.action {
            Action::ScrollUp => (x, y - by.1),
            Action::ScrollDown => (x, y + by.1),
            Action::ScrollLeft => (x - by.0, y),
            _ => (x + by.0, y),
        };
        let moved = self.set_offset(i, nx, ny);
        if moved {
            self.after_scroll();
        }
        moved
    }
}

#[cfg(test)]
mod diag_tests {
    use super::*;

    #[test]
    fn formats_unnamed_input_warning_for_keyed_and_unkeyed_nodes() {
        let keyed = format_unnamed_input_warning(Some("search"), 42);
        assert!(keyed.contains("weft[a11y]"));
        assert!(keyed.contains("`search`"));
        let unkeyed = format_unnamed_input_warning(None, 42);
        assert!(unkeyed.contains("weft[a11y]"));
        assert!(unkeyed.contains("node #42"));
    }

    #[test]
    fn deduplicates_and_bounds_warning_keys() {
        let mut seen = HashSet::new();
        assert!(record_warning_once(&mut seen, Some("email"), 1));
        assert!(!record_warning_once(&mut seen, Some("email"), 2));
        assert!(record_warning_once(&mut seen, None, 7));
        assert!(!record_warning_once(&mut seen, None, 7));

        let mut capped = HashSet::new();
        for i in 0..MAX_WARNED_KEYS as u64 {
            assert!(record_warning_once(&mut capped, None, i));
        }
        assert!(!record_warning_once(
            &mut capped,
            None,
            MAX_WARNED_KEYS as u64
        ));
    }
}
