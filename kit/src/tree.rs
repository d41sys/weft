//! A tree: items that open to show the items under them, whose children are asked for when an item
//! is first opened, kept by keys the way the platform's own trees are, and moved by dragging.
//!
//! The rows are the rows of a `list` (only those in view are built), so a tree of a hundred
//! thousand open items costs a few dozen elements. The tree's structure lives in a
//! [`TreeModel`] the app keeps in its state; the app fills it in (all at once, or branch by branch
//! when [`Tree::on_load`] asks) and says what a move means ([`Tree::on_move`]).

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use weft::{Act, Align, Cx, El, Icon, Key, KeyEvent, Mods, Role, el, icon, list, row, text};

use crate::choice::Tone;
use crate::file_kind::FileKind;
use crate::look::{
    Handler, disclosure_chevron, expand_row, hover, hover_selected, selected_fill, tone_ink,
};
use crate::progress::Spinner;
use crate::selection::Selection;

/// An item of a tree.
#[derive(Clone, Debug)]
pub struct TreeNode {
    id: Rc<str>,
    label: String,
    branch: bool,
    kind: Option<FileKind>,
    icon: Option<Icon>,
    detail: Option<String>,
}

impl TreeNode {
    /// An item with nothing under it. `id` is what the app and the keys know it by, and must be
    /// the only one like it in the tree (a path will do).
    pub fn leaf(id: impl Into<String>, label: impl Into<String>) -> TreeNode {
        TreeNode {
            id: Rc::from(id.into()),
            label: label.into(),
            branch: false,
            kind: None,
            icon: None,
            detail: None,
        }
    }

    /// An item that has, or may have, items under it: it can be opened.
    pub fn branch(id: impl Into<String>, label: impl Into<String>) -> TreeNode {
        TreeNode {
            branch: true,
            ..TreeNode::leaf(id, label)
        }
    }

    /// A file, drawn with the icon of its kind (see [`FileKind::of`]).
    pub fn file(id: impl Into<String>, name: impl Into<String>) -> TreeNode {
        let name = name.into();
        TreeNode {
            kind: Some(FileKind::of(&name)),
            ..TreeNode::leaf(id, name)
        }
    }

    /// A folder, drawn with a folder that is shut or open.
    pub fn folder(id: impl Into<String>, name: impl Into<String>) -> TreeNode {
        TreeNode {
            kind: Some(FileKind::Folder),
            ..TreeNode::branch(id, name)
        }
    }

    /// The icon drawn before the label.
    pub fn icon(mut self, icon: impl Into<Icon>) -> TreeNode {
        self.icon = Some(icon.into());
        self
    }

    /// A quiet word at the end of the row: a size, a count.
    pub fn detail(mut self, words: impl Into<String>) -> TreeNode {
        self.detail = Some(words.into());
        self
    }

    /// Stable identifier of this tree node.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Display label of this tree node.
    pub fn label(&self) -> &str {
        &self.label
    }

    /// Returns `true` if this node can contain child nodes.
    pub fn is_branch(&self) -> bool {
        self.branch
    }

    /// Optional file kind used to pick a file or folder icon.
    pub fn file_kind(&self) -> Option<FileKind> {
        self.kind
    }
}

/// Whether the children of a branch are there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Load {
    /// Not asked for yet.
    Unloaded,
    /// Asked for ([`Tree::on_load`] ran); the app has not answered.
    Loading,
    /// The model has them.
    Loaded,
}

/// What opening an item did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Expand {
    /// It is open now; its children are shown.
    Opened,
    /// It is open, and its children are to be asked for: the model is waiting for them
    /// ([`TreeModel::set_children`]).
    Load,
    /// It was open already.
    Already,
    /// It has nothing under it, or there is no such item.
    Leaf,
}

#[derive(Clone, Debug)]
enum Children {
    Unloaded,
    Loading,
    Loaded(Vec<usize>),
}

#[derive(Clone, Debug)]
struct Entry {
    node: TreeNode,
    parent: Option<usize>,
    children: Children,
}

/// A row as it is shown: the item, how deep it is, and where it is among its siblings.
#[derive(Clone, Copy, Debug)]
struct Row {
    ix: usize,
    depth: usize,
    pos: usize,
    siblings: usize,
}

/// Where an item is to go in the tree: a place beside another item, or inside one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Place<'a> {
    Before(&'a str),
    After(&'a str),
    Into(&'a str),
}

/// A move the person asked for: the item `id` goes under `parent` (`None`: the top level) at
/// place `index` among its children as they are once it has left its old place. It is what
/// [`Tree::on_move`] hears, and what [`TreeModel::apply_move`] carries out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TreeMove {
    /// Identifier of the item being moved.
    pub id: String,
    /// Target parent branch identifier, or `None` for the top level.
    pub parent: Option<String>,
    /// Target insertion index among the parent's children.
    pub index: usize,
}

/// What the tree needs the app to keep: the items, which are open, what is chosen and where the
/// keys are. Keep one in the state and bind the tree to it ([`Tree::new`]).
#[derive(Clone, Debug)]
pub struct TreeModel {
    entries: Vec<Entry>,
    index: HashMap<Rc<str>, usize>,
    roots: Vec<usize>,
    expanded: HashSet<usize>,
    /// The branch opened last whose rows are not shown yet (they may still be loading).
    opened: Option<usize>,
    /// The branch whose rows the last change of the rows showed, and its row: those rows
    /// unfold from it (`look::expand_row`). Only that change: a row added under it later
    /// just comes in.
    opened_row: Option<(usize, usize)>,
    selection: Selection<String>,
    active: Option<String>,
    rows: Vec<Row>,
    /// The id of the item in each row, for the keys of the rows.
    row_ids: Rc<Vec<Rc<str>>>,
    revision: u64,
}

impl TreeModel {
    /// An empty tree; `multi` lets the person choose more than one item.
    pub fn new(multi: bool) -> TreeModel {
        TreeModel {
            entries: Vec::new(),
            index: HashMap::new(),
            roots: Vec::new(),
            expanded: HashSet::new(),
            opened: None,
            opened_row: None,
            selection: Selection::new(multi),
            active: None,
            rows: Vec::new(),
            row_ids: Rc::new(Vec::new()),
            revision: 0,
        }
    }

    /// Puts these items at the top, in place of everything. Opens, choices and the keys' place
    /// are forgotten.
    pub fn set_roots(&mut self, nodes: impl IntoIterator<Item = TreeNode>) {
        self.entries.clear();
        self.index.clear();
        self.expanded.clear();
        self.selection.clear();
        self.selection.set_anchor(None);
        self.active = None;
        // These are places in `entries`, which is filled anew.
        self.opened = None;
        self.opened_row = None;
        self.roots = nodes.into_iter().map(|n| self.add(n, None)).collect();
        self.flatten();
    }

    fn add(&mut self, node: TreeNode, parent: Option<usize>) -> usize {
        let ix = self.entries.len();
        let children = if node.branch {
            Children::Unloaded
        } else {
            Children::Loaded(Vec::new())
        };
        self.index.insert(Rc::clone(&node.id), ix);
        self.entries.push(Entry {
            node,
            parent,
            children,
        });
        ix
    }

    /// Gives the branch `parent` its children, in place of any it had: what [`Tree::on_load`]
    /// waits for. False when there is no such branch. A branch given none is shown open and
    /// empty.
    pub fn set_children(
        &mut self,
        parent: &str,
        nodes: impl IntoIterator<Item = TreeNode>,
    ) -> bool {
        let Some(&p) = self.index.get(parent) else {
            return false;
        };
        if !self.entries[p].node.branch {
            return false;
        }
        self.drop_children(p);
        let kids: Vec<usize> = nodes.into_iter().map(|n| self.add(n, Some(p))).collect();
        self.entries[p].children = Children::Loaded(kids);
        self.flatten();
        true
    }

    /// The load of a branch failed: it is shut and may be asked for again.
    pub fn load_failed(&mut self, parent: &str) {
        if let Some(&p) = self.index.get(parent) {
            if matches!(self.entries[p].children, Children::Loading) {
                self.entries[p].children = Children::Unloaded;
            }
            self.expanded.remove(&p);
            self.flatten();
        }
    }

    /// Forgets the items under `p` (not `p`).
    fn drop_children(&mut self, p: usize) {
        let Children::Loaded(kids) =
            std::mem::replace(&mut self.entries[p].children, Children::Unloaded)
        else {
            return;
        };
        let mut stack = kids;
        while let Some(ix) = stack.pop() {
            let id = Rc::clone(&self.entries[ix].node.id);
            self.index.remove(&*id);
            self.expanded.remove(&ix);
            self.selection.forget(&id.to_string());
            if self.active.as_deref() == Some(&*id) {
                self.active = None;
            }
            if let Children::Loaded(k) = &self.entries[ix].children {
                stack.extend(k.iter().copied());
            }
        }
    }

    /// Adds an item under `parent` (`None`: the top) at `index` (past the end is the end). False
    /// when `parent` is not a loaded branch.
    pub fn insert(&mut self, parent: Option<&str>, index: usize, node: TreeNode) -> bool {
        let p = match parent {
            Some(id) => match self.index.get(id) {
                Some(&p) if matches!(self.entries[p].children, Children::Loaded(_)) => Some(p),
                _ => return false,
            },
            None => None,
        };
        let ix = self.add(node, p);
        let list = self.kids_mut(p);
        let at = index.min(list.len());
        list.insert(at, ix);
        self.flatten();
        true
    }

    /// Takes an item, and everything under it, out of the tree.
    pub fn remove(&mut self, id: &str) -> bool {
        let Some(&ix) = self.index.get(id) else {
            return false;
        };
        let parent = self.entries[ix].parent;
        self.drop_children(ix);
        self.kids_mut(parent).retain(|&k| k != ix);
        self.index.remove(id);
        self.expanded.remove(&ix);
        self.selection.forget(&id.to_string());
        if self.active.as_deref() == Some(id) {
            self.active = None;
        }
        self.flatten();
        true
    }

    fn kids(&self, p: Option<usize>) -> &[usize] {
        match p {
            None => &self.roots,
            Some(p) => match &self.entries[p].children {
                Children::Loaded(k) => k,
                _ => &[],
            },
        }
    }

    fn kids_mut(&mut self, p: Option<usize>) -> &mut Vec<usize> {
        match p {
            None => &mut self.roots,
            Some(p) => {
                if !matches!(self.entries[p].children, Children::Loaded(_)) {
                    self.entries[p].children = Children::Loaded(Vec::new());
                }
                match &mut self.entries[p].children {
                    Children::Loaded(k) => k,
                    _ => unreachable!("made loaded above"),
                }
            }
        }
    }

    /// Looks up a node by its identifier.
    pub fn node(&self, id: &str) -> Option<&TreeNode> {
        self.index.get(id).map(|&i| &self.entries[i].node)
    }

    /// The item an item is under; `None` for one at the top (and for no such item).
    pub fn parent(&self, id: &str) -> Option<&str> {
        let p = self.entries[*self.index.get(id)?].parent?;
        Some(&*self.entries[p].node.id)
    }

    /// The ids of the children of a branch whose children are there.
    pub fn children(&self, id: &str) -> Option<Vec<&str>> {
        let &ix = self.index.get(id)?;
        match &self.entries[ix].children {
            Children::Loaded(k) => Some(k.iter().map(|&c| &*self.entries[c].node.id).collect()),
            _ => None,
        }
    }

    /// The ids at the top.
    pub fn top(&self) -> Vec<&str> {
        self.roots
            .iter()
            .map(|&c| &*self.entries[c].node.id)
            .collect()
    }

    /// Returns the child load state for node `id`, or `None` if not found.
    pub fn load_state(&self, id: &str) -> Option<Load> {
        let &ix = self.index.get(id)?;
        Some(match self.entries[ix].children {
            Children::Unloaded => Load::Unloaded,
            Children::Loading => Load::Loading,
            Children::Loaded(_) => Load::Loaded,
        })
    }

    /// Returns `true` if branch `id` is currently expanded.
    pub fn is_expanded(&self, id: &str) -> bool {
        self.index
            .get(id)
            .is_some_and(|ix| self.expanded.contains(ix))
    }

    /// Opens an item. A branch whose children were never asked for goes to [`Load::Loading`] and
    /// the answer is [`Expand::Load`]: the tree tells [`Tree::on_load`].
    pub fn expand(&mut self, id: &str) -> Expand {
        let Some(&ix) = self.index.get(id) else {
            return Expand::Leaf;
        };
        if !self.entries[ix].node.branch {
            return Expand::Leaf;
        }
        if !self.expanded.insert(ix) {
            return Expand::Already;
        }
        self.opened = Some(ix);
        let out = if matches!(self.entries[ix].children, Children::Unloaded) {
            self.entries[ix].children = Children::Loading;
            Expand::Load
        } else {
            Expand::Opened
        };
        self.flatten();
        out
    }

    /// Shuts an item. False when it was not open.
    pub fn collapse(&mut self, id: &str) -> bool {
        let Some(&ix) = self.index.get(id) else {
            return false;
        };
        if !self.expanded.remove(&ix) {
            return false;
        }
        self.opened = None;
        // A shut item the keys were on a row inside of takes them.
        if let Some(a) = self.active.clone()
            && self.is_inside(&a, ix)
        {
            self.active = Some(id.to_string());
        }
        self.flatten();
        true
    }

    /// Opens or shuts an item.
    pub fn toggle(&mut self, id: &str) -> Expand {
        if self.is_expanded(id) {
            self.collapse(id);
            Expand::Already
        } else {
            self.expand(id)
        }
    }

    /// Whether the item `id` is under (not the same as) the item `ancestor`.
    fn is_inside(&self, id: &str, ancestor: usize) -> bool {
        self.index
            .get(id)
            .is_some_and(|&ix| self.is_under(ix, ancestor))
    }

    /// Whether the entry `ix` is under (not the same as) the entry `ancestor`.
    fn is_under(&self, ix: usize, ancestor: usize) -> bool {
        let mut at = self.entries[ix].parent;
        while let Some(p) = at {
            if p == ancestor {
                return true;
            }
            at = self.entries[p].parent;
        }
        false
    }

    /// Opens an item and every branch under it that has its children; the ones that do not are
    /// left as they are (opening them would ask for their children, and theirs in turn).
    pub fn expand_all(&mut self, id: &str) {
        let Some(&root) = self.index.get(id) else {
            return;
        };
        self.opened = Some(root);
        let mut stack = vec![root];
        while let Some(ix) = stack.pop() {
            if !self.entries[ix].node.branch {
                continue;
            }
            if ix == root && matches!(self.entries[ix].children, Children::Unloaded) {
                // The item asked about is opened the ordinary way, which asks for its children.
                self.expanded.insert(ix);
                self.entries[ix].children = Children::Loading;
            } else if let Children::Loaded(k) = &self.entries[ix].children {
                self.expanded.insert(ix);
                stack.extend(k.iter().copied());
            }
        }
        self.flatten();
    }

    /// Shuts an item and every branch under it.
    pub fn collapse_all(&mut self, id: &str) {
        let Some(&root) = self.index.get(id) else {
            return;
        };
        self.opened = None;
        let mut stack = vec![root];
        while let Some(ix) = stack.pop() {
            self.expanded.remove(&ix);
            if let Children::Loaded(k) = &self.entries[ix].children {
                stack.extend(k.iter().copied());
            }
        }
        if let Some(a) = self.active.clone()
            && self.is_inside(&a, root)
        {
            self.active = Some(id.to_string());
        }
        self.flatten();
    }

    /// How many rows are shown.
    pub fn rows(&self) -> usize {
        self.rows.len()
    }

    /// The id of the item in row `pos`.
    pub fn row_id(&self, pos: usize) -> Option<&str> {
        self.rows.get(pos).map(|r| &*self.entries[r.ix].node.id)
    }

    /// The row an item is shown in; `None` while it is under a shut item.
    pub fn position(&self, id: &str) -> Option<usize> {
        let &ix = self.index.get(id)?;
        // The row of an item is after the rows of its ancestors: look from where its parent is.
        self.rows.iter().position(|r| r.ix == ix)
    }

    /// Shared reference to the tree's item selection state.
    pub fn selection(&self) -> &Selection<String> {
        &self.selection
    }

    /// Mutable reference to the tree's item selection state.
    pub fn selection_mut(&mut self) -> &mut Selection<String> {
        self.revision += 1;
        &mut self.selection
    }

    /// The item the keys are on.
    pub fn active(&self) -> Option<&str> {
        self.active.as_deref()
    }

    /// Puts the keys on an item (and opens what is over it so that it is shown). False when
    /// there is no such item.
    pub fn set_active(&mut self, id: &str) -> bool {
        let Some(&ix) = self.index.get(id) else {
            return false;
        };
        let mut at = self.entries[ix].parent;
        let mut opened = false;
        while let Some(p) = at {
            opened |= self.expanded.insert(p);
            at = self.entries[p].parent;
        }
        if opened {
            self.flatten();
        }
        self.active = Some(id.to_string());
        true
    }

    fn flatten(&mut self) {
        let mut rows = std::mem::take(&mut self.rows);
        rows.clear();
        // The items still to be shown, in the order of the rows: (the parent, its next child).
        let mut stack: Vec<(Option<usize>, usize)> = vec![(None, 0)];
        while let Some((parent, at)) = stack.pop() {
            let kids = self.kids(parent);
            let Some(&ix) = kids.get(at) else {
                continue;
            };
            let siblings = kids.len();
            stack.push((parent, at + 1));
            rows.push(Row {
                ix,
                depth: stack.len() - 1,
                pos: at,
                siblings,
            });
            if self.expanded.contains(&ix)
                && matches!(self.entries[ix].children, Children::Loaded(_))
            {
                stack.push((Some(ix), 0));
            }
        }
        self.opened_row = self
            .opened
            .filter(|&o| matches!(self.entries[o].children, Children::Loaded(_)))
            .and_then(|o| Some((o, rows.iter().position(|r| r.ix == o)?)));
        if self.opened_row.is_some() {
            self.opened = None;
        }
        self.row_ids = Rc::new(
            rows.iter()
                .map(|r| Rc::clone(&self.entries[r.ix].node.id))
                .collect(),
        );
        self.rows = rows;
    }

    /// What a move to `place` would be for the item `id`: `None` when it is not a move (it
    /// would stay where it is, goes into itself, or into a branch whose children are not there).
    pub(crate) fn plan_move(&self, id: &str, place: Place) -> Option<TreeMove> {
        let &ix = self.index.get(id)?;
        let (parent, mut index) = match place {
            Place::Before(other) | Place::After(other) => {
                let &o = self.index.get(other)?;
                let parent = self.entries[o].parent;
                let at = self.kids(parent).iter().position(|&k| k == o)?;
                (parent, at + usize::from(matches!(place, Place::After(_))))
            }
            Place::Into(other) => {
                let &o = self.index.get(other)?;
                if !self.entries[o].node.branch {
                    return None;
                }
                (Some(o), self.kids(Some(o)).len())
            }
        };
        // Not into itself, or anything under it.
        if parent == Some(ix)
            || parent.is_some_and(|p| self.is_inside(&self.entries[p].node.id, ix))
        {
            return None;
        }
        let old_parent = self.entries[ix].parent;
        let was = self.kids(old_parent).iter().position(|&k| k == ix)?;
        if old_parent == parent {
            // The items after its old place come one place nearer.
            if was < index {
                index -= 1;
            }
            if was == index {
                return None;
            }
        }
        Some(TreeMove {
            id: id.to_string(),
            parent: parent.map(|p| self.entries[p].node.id.to_string()),
            index,
        })
    }

    /// Carries out a move. False, and the tree as it was, when it is not one that can be made:
    /// there is no such item, the place is under the item itself, or the new parent's children
    /// are not there (a branch is not shown into until it is open).
    pub fn apply_move(&mut self, mv: &TreeMove) -> bool {
        let Some(&ix) = self.index.get(mv.id.as_str()) else {
            return false;
        };
        let parent = match &mv.parent {
            Some(p) => match self.index.get(p.as_str()) {
                Some(&p) if self.entries[p].node.branch => Some(p),
                _ => return false,
            },
            None => None,
        };
        if parent == Some(ix)
            || parent.is_some_and(|p| self.is_inside(&self.entries[p].node.id, ix))
        {
            return false;
        }
        if parent.is_some_and(|p| !matches!(self.entries[p].children, Children::Loaded(_))) {
            return false;
        }
        let old = self.entries[ix].parent;
        self.kids_mut(old).retain(|&k| k != ix);
        self.entries[ix].parent = parent;
        let list = self.kids_mut(parent);
        let at = mv.index.min(list.len());
        list.insert(at, ix);
        if let Some(p) = parent {
            self.expanded.insert(p);
        }
        self.flatten();
        true
    }

    fn pick(&mut self, pos: usize, how: Pick) {
        let Some(id) = self.row_id(pos).map(str::to_string) else {
            return;
        };
        self.active = Some(id.clone());
        match how {
            Pick::Move => return,
            Pick::Replace => self.selection.select_only(id),
            Pick::Toggle => self.selection.toggle(id),
            Pick::Extend => {
                let from = self
                    .selection
                    .anchor()
                    .and_then(|a| self.position(a))
                    .unwrap_or(pos);
                if self.selection.anchor().is_none() {
                    let a = self.row_id(from).map(str::to_string);
                    self.selection.set_anchor(a);
                }
                let (lo, hi) = (from.min(pos), from.max(pos));
                let ids: Vec<String> = (lo..=hi)
                    .filter_map(|p| self.row_id(p).map(str::to_string))
                    .collect();
                self.selection.set_range(ids);
            }
        }
        self.revision += 1;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pick {
    Replace,
    Extend,
    Toggle,
    Move,
}

const DRAG: &str = "tree:";

type LoadFn<S> = Handler<S, String>;

/// What the closures that build a row share.
struct Shared<S> {
    key: String,
    row_h: f32,
    indent: f32,
    page: usize,
    get: fn(&S) -> &TreeModel,
    get_mut: fn(&mut S) -> &mut TreeModel,
    on_load: Option<LoadFn<S>>,
    on_activate: Option<Handler<S, String>>,
    on_move: Option<Handler<S, TreeMove>>,
    on_select: Option<crate::look::Action<S>>,
    loading_label: String,
}

impl<S: 'static> Shared<S> {
    fn row_key(&self, id: &str) -> String {
        format!("{}:{id}", self.key)
    }

    fn selection_changed(&self, s: &mut S, a: &mut Act, before: u64) {
        if (self.get)(s).revision != before
            && let Some(h) = &self.on_select
        {
            h(s, a);
        }
    }

    /// Opens or shuts an item the way the person asked, and asks for its children if they are
    /// needed. False when nothing changed.
    fn open(&self, s: &mut S, a: &mut Act, id: &str, open: bool) -> bool {
        let m = (self.get_mut)(s);
        if !open {
            return m.collapse(id);
        }
        match m.expand(id) {
            Expand::Load => {
                if let Some(h) = &self.on_load {
                    h(s, a, id.to_string());
                }
                true
            }
            Expand::Opened => true,
            Expand::Already | Expand::Leaf => false,
        }
    }

    fn scroll_to(&self, a: &mut Act, pos: usize) {
        a.scroll_to_row(self.key.as_str(), pos, Align::Stretch);
    }

    /// Moves the item the keys are on by Alt and the arrows (the keyboard's way to do what a
    /// drag does).
    fn move_by_key(&self, s: &mut S, a: &mut Act, ev: &KeyEvent) -> bool {
        let Some(h) = &self.on_move else {
            return false;
        };
        let m = (self.get)(s);
        let Some(id) = m.active.clone() else {
            return false;
        };
        let Some(&ix) = m.index.get(id.as_str()) else {
            return false;
        };
        let parent = m.entries[ix].parent;
        let sibs = m.kids(parent);
        let at = sibs.iter().position(|&k| k == ix).unwrap_or(0);
        let name = |i: usize| &*m.entries[i].node.id;
        let outdent = if a.rtl() { "ArrowRight" } else { "ArrowLeft" };
        let indent = if a.rtl() { "ArrowLeft" } else { "ArrowRight" };
        let plan = match ev.key.as_str() {
            "ArrowUp" if at > 0 => m.plan_move(&id, Place::Before(name(sibs[at - 1]))),
            "ArrowDown" if at + 1 < sibs.len() => {
                m.plan_move(&id, Place::After(name(sibs[at + 1])))
            }
            k if k == outdent => parent.and_then(|p| m.plan_move(&id, Place::After(name(p)))),
            k if k == indent && at > 0 => m.plan_move(&id, Place::Into(name(sibs[at - 1]))),
            _ => None,
        };
        match plan {
            Some(mv) => {
                h(s, a, mv);
                a.scroll_into_view(self.row_key(&id));
                true
            }
            None => false,
        }
    }

    fn key(&self, s: &mut S, a: &mut Act, ev: &KeyEvent) -> bool {
        let m = ev.mods;
        // Alt with the arrows moves the item (the keyboard's way to drag it); on Apple systems
        // Option with Right and Left opens and shuts everything under it, so moving in and out
        // takes Shift as well.
        let vertical = matches!(ev.key.as_str(), "ArrowUp" | "ArrowDown");
        let sideways = matches!(ev.key.as_str(), "ArrowLeft" | "ArrowRight");
        if m.alt
            && !m.cmd
            && !m.ctrl
            && (vertical && !m.shift || sideways && m.shift == a.apple_keys())
            && self.move_by_key(s, a, ev)
        {
            return true;
        }
        let count = (self.get)(s).rows.len();
        if count == 0 {
            return false;
        }
        let apple = a.apple_keys();
        let before = (self.get)(s).revision;
        let last = count - 1;
        let model = (self.get)(s);
        let at = model.active.as_deref().and_then(|id| model.position(id));
        let active = model.active.clone();
        let multi = model.selection.is_multi();
        let how = if m.shift && multi {
            Pick::Extend
        } else if m.cmd && !apple {
            Pick::Move
        } else {
            Pick::Replace
        };
        let forward = if a.rtl() { "ArrowLeft" } else { "ArrowRight" };
        let back = if a.rtl() { "ArrowRight" } else { "ArrowLeft" };
        let go = |s: &mut S, a: &mut Act, to: usize, how: Pick| {
            (self.get_mut)(s).pick(to, how);
            self.scroll_to(a, to);
            self.selection_changed(s, a, before);
            true
        };
        match ev.key.as_str() {
            "ArrowDown" if m.cmd && apple => {
                // Command and Down opens the item.
                match active {
                    Some(id) => self.activate(s, a, &id),
                    None => false,
                }
            }
            "ArrowUp" if m.cmd && apple => {
                // Command and Up goes to the item this one is in.
                let up = active.as_deref().and_then(|id| {
                    (self.get)(s)
                        .parent(id)
                        .and_then(|p| (self.get)(s).position(p))
                });
                match up {
                    Some(to) => go(s, a, to, Pick::Replace),
                    None => false,
                }
            }
            "ArrowDown" if !m.alt => go(s, a, at.map_or(0, |p| (p + 1).min(last)), how),
            "ArrowUp" if !m.alt => go(s, a, at.map_or(0, |p| p.saturating_sub(1)), how),
            "PageDown" => go(s, a, at.map_or(0, |p| (p + self.page).min(last)), how),
            "PageUp" => go(s, a, at.map_or(0, |p| p.saturating_sub(self.page)), how),
            "Home" => go(s, a, 0, how),
            "End" => go(s, a, last, how),
            k if k == forward && apple && m.alt => match active {
                Some(id) => {
                    let m = (self.get_mut)(s);
                    let asked = m.load_state(&id) == Some(Load::Unloaded);
                    m.expand_all(&id);
                    if asked && let Some(h) = &self.on_load {
                        h(s, a, id);
                    }
                    true
                }
                None => false,
            },
            k if k == back && apple && m.alt => match active {
                Some(id) => {
                    (self.get_mut)(s).collapse_all(&id);
                    true
                }
                None => false,
            },
            k if k == forward && !m.alt && !m.cmd => {
                let Some(id) = active else {
                    return go(s, a, 0, Pick::Replace);
                };
                let model = (self.get)(s);
                if model.node(&id).is_some_and(TreeNode::is_branch) && !model.is_expanded(&id) {
                    self.open(s, a, &id, true);
                    true
                } else {
                    // Open: the first child, which is the next row only when deeper.
                    let has_child = at.is_some_and(|p| {
                        let model = (self.get)(s);
                        model.is_expanded(&id)
                            && model
                                .rows
                                .get(p + 1)
                                .is_some_and(|next| next.depth > model.rows[p].depth)
                    });
                    match at {
                        Some(p) if has_child => go(s, a, p + 1, how),
                        _ => false,
                    }
                }
            }
            k if k == back && !m.alt && !m.cmd => {
                let Some(id) = active else {
                    return false;
                };
                if (self.get)(s).is_expanded(&id) {
                    self.open(s, a, &id, false);
                    true
                } else {
                    let up = (self.get)(s)
                        .parent(&id)
                        .and_then(|p| (self.get)(s).position(p));
                    match up {
                        Some(to) => go(s, a, to, how),
                        None => false,
                    }
                }
            }
            // The numeric keypad's keys of Windows and the other desktops: `*` opens everything
            // under the item, `+` opens it and `-` shuts it.
            "*" if !apple && !m.cmd && !m.alt => match active {
                Some(id) => {
                    let m = (self.get_mut)(s);
                    let asked = m.load_state(&id) == Some(Load::Unloaded);
                    m.expand_all(&id);
                    if asked && let Some(h) = &self.on_load {
                        h(s, a, id);
                    }
                    true
                }
                None => false,
            },
            "+" | "=" if !apple && !m.cmd && !m.alt => match active {
                Some(id) => self.open(s, a, &id, true),
                None => false,
            },
            "-" if !apple && !m.cmd && !m.alt => match active {
                Some(id) => self.open(s, a, &id, false),
                None => false,
            },
            "Space" | " " if !m.alt => {
                let Some(p) = at else {
                    return false;
                };
                let how = if m.cmd {
                    Pick::Toggle
                } else if m.shift {
                    Pick::Extend
                } else {
                    Pick::Replace
                };
                (self.get_mut)(s).pick(p, how);
                self.selection_changed(s, a, before);
                true
            }
            "a" | "A" if m.cmd && !m.alt && !m.shift => {
                let model = (self.get_mut)(s);
                if !model.selection.is_multi() {
                    return false;
                }
                let ids: Vec<String> = (0..count)
                    .filter_map(|p| model.row_id(p).map(str::to_string))
                    .collect();
                model.selection.select_all(ids);
                model.revision += 1;
                self.selection_changed(s, a, before);
                true
            }
            "Enter" if !m.shift && !m.alt && !m.cmd => match active {
                Some(id) => self.activate(s, a, &id),
                None => false,
            },
            k if k.chars().count() == 1 && !m.cmd && !m.alt => {
                // Typing a letter goes to the next item that starts with it.
                let c = k
                    .chars()
                    .next()
                    .unwrap_or(' ')
                    .to_lowercase()
                    .next()
                    .unwrap_or(' ');
                if c.is_whitespace() || !c.is_alphanumeric() {
                    return false;
                }
                let model = (self.get)(s);
                let from = at.map_or(0, |p| p + 1);
                let found = (0..count).map(|n| (from + n) % count).find(|&p| {
                    model
                        .rows
                        .get(p)
                        .and_then(|r| model.entries[r.ix].node.label.chars().next())
                        .is_some_and(|f| f.to_lowercase().next() == Some(c))
                });
                match found {
                    Some(to) => go(s, a, to, Pick::Replace),
                    None => false,
                }
            }
            _ => false,
        }
    }

    /// Opens an item the way Enter does: what the app says, or the item opens and shuts.
    fn activate(&self, s: &mut S, a: &mut Act, id: &str) -> bool {
        match &self.on_activate {
            Some(h) => {
                h(s, a, id.to_string());
                true
            }
            None => {
                let open = !(self.get)(s).is_expanded(id);
                self.open(s, a, id, open)
            }
        }
    }

    fn body_row(self: &Rc<Self>, s: &S, cx: &Cx, pos: usize, files: bool) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let m = (self.get)(s);
        let r = m.rows[pos];
        let entry = &m.entries[r.ix];
        let node = &entry.node;
        let id = &*node.id;
        let key = self.row_key(id);
        let open = m.expanded.contains(&r.ix);
        let chosen = m.selection.contains(&node.id.to_string());
        let on = m.active.as_deref() == Some(id);
        let loading = matches!(entry.children, Children::Loading);
        let drop_over = cx.drag().filter(|d| d.payload.starts_with(DRAG));
        let dragged = drop_over
            .as_ref()
            .and_then(|d| d.payload.strip_prefix(&format!("{DRAG}{}:", self.key)))
            .map(str::to_string);
        let highlighted = chosen || (on && cx.is_focused(&self.key));
        let mut line = row()
            .key(key.clone())
            .role(Role::TreeItem)
            .label(node.label.clone())
            .tree_level(u8::try_from(r.depth + 1).unwrap_or(u8::MAX))
            .a11y_position(r.pos, r.siblings)
            .selected(chosen)
            .h(self.row_h)
            .align(Align::Center)
            .gap(t.spacing.s1 + 2.0)
            .pad_start(t.spacing.s2 + self.indent * r.depth as f32)
            .pad_end(t.spacing.s2)
            .radius(t.radii.small)
            .cursor(weft::Cursor::Pointer)
            .hover_fill(if highlighted {
                hover_selected(t)
            } else {
                hover(t)
            });
        if node.branch {
            line = line.expanded(open);
        }
        if loading {
            line = line.busy(true);
        }
        if highlighted {
            line = line.fill(selected_fill(t));
            if !m.selection.is_multi() || !chosen {
                // The tree's one light: the row under the pointer or the keyboard takes it
                // from the chosen row or the keyboard's cursor. Rows of a choice of many keep
                // their fill, so the choice never looks undone.
                line = line.yield_fill(weft::Color::TRANSPARENT);
            }
        }
        // The disclosure triangle, or a spinner while the children come, or room for one.
        let slot = if loading {
            Spinner::new(format!("{key}:loading"), self.loading_label.clone())
                .size(12.0)
                .build::<S>(cx)
        } else if node.branch {
            disclosure_chevron(open, 12.0, c.text_muted).a11y_hidden(true)
        } else {
            el()
        };
        line = line.child(slot.w(14.0).h(14.0).shrink(0.0).center());
        let picture = if files {
            node.kind.map(|k| k.icon(open))
        } else {
            None
        }
        .or_else(|| node.icon.clone())
        .or_else(|| files.then(|| FileKind::Other.icon(false)));
        if let Some(i) = picture {
            line = line.child(
                icon(i)
                    .size(15.0)
                    .color(c.text_muted)
                    .el()
                    .shrink(0.0)
                    .a11y_hidden(true),
            );
        }
        line = line.child(
            text(node.label.clone())
                .font_size(t.text.sm.size)
                .weight(if chosen {
                    t.text.weight.semibold
                } else if highlighted {
                    t.text.weight.medium
                } else {
                    t.text.weight.regular
                })
                .color(if chosen {
                    // The fill goes with the pointer to another row; the words stay chosen.
                    tone_ink(t, Tone::Accent)
                } else if highlighted {
                    c.text_strong
                } else {
                    c.text_body
                })
                .max_lines(1)
                .tooltip_when_cut()
                .shrink(1.0)
                .min_w(0.0),
        );
        if let Some(d) = &node.detail {
            line = line.child(
                text(d.clone())
                    .font_size(t.text.xs.size)
                    .color(c.text_muted)
                    .max_lines(1)
                    .shrink(0.0)
                    .margin_start(t.spacing.s2),
            );
        }
        // Where a held item would land: a line between rows, or a wash over the branch.
        if let (Some(from), Some(d)) = (&dragged, &drop_over)
            && let Some(over) = d
                .over
                .as_ref()
                .filter(|o| o.key.as_ref().map(Key::as_str) == Some(key.as_str()))
        {
            let place = drop_place(node.branch, over.y_third, over.after_y, id);
            if m.plan_move(from, place).is_some() {
                line = match place {
                    Place::Into(_) => line.border(2.0, c.accent).fill(c.accent.with_alpha(0.12)),
                    Place::Before(_) => line.child(
                        el().key(format!("{key}:line"))
                            .absolute()
                            .left(0.0)
                            .right(0.0)
                            .top(-1.0)
                            .h(2.0)
                            .fill(c.accent)
                            .radius(t.radii.pill),
                    ),
                    Place::After(_) => line.child(
                        el().key(format!("{key}:line"))
                            .absolute()
                            .left(0.0)
                            .right(0.0)
                            .bottom(-1.0)
                            .h(2.0)
                            .fill(c.accent)
                            .radius(t.radii.pill),
                    ),
                };
            }
        }
        if self.on_move.is_some() {
            line = line.draggable(format!("{DRAG}{}:{id}", self.key));
            if dragged.as_deref() == Some(id) {
                line = line.opacity(0.5);
            }
            let this = Rc::clone(self);
            let target = node.id.to_string();
            let branch = node.branch;
            line = line.on_item_drop_with(move |s, a, drop| {
                let Some(from) = drop.payload.strip_prefix(&format!("{DRAG}{}:", this.key)) else {
                    return;
                };
                let place = drop_place(branch, drop.y_third(), drop.after_y(), &target);
                let Some(mv) = (this.get)(s).plan_move(from, place) else {
                    return;
                };
                if let Some(h) = &this.on_move {
                    h(s, a, mv);
                }
            });
        }
        let press = Rc::clone(self);
        let double = Rc::clone(self);
        let at = node.id.to_string();
        let again = node.id.to_string();
        let is_branch = node.branch;
        let unfold = m
            .opened_row
            .filter(|&(o, at)| pos > at && m.is_under(r.ix, o))
            .map(|(_, at)| (pos - at - 1) as f32 * self.row_h);
        let line = expand_row(line, unfold);
        line.on_press_with(move |s, a| {
            let before = (press.get)(s).revision;
            let mods: Mods = a.mods();
            a.focus(press.key.as_str());
            let model = (press.get_mut)(s);
            let Some(p) = model.position(&at) else {
                return;
            };
            let how = if mods.shift {
                Pick::Extend
            } else if mods.cmd || mods.ctrl {
                Pick::Toggle
            } else {
                Pick::Replace
            };
            model.pick(p, how);
            // Single-click on a branch expands/collapses it immediately unless selecting a range.
            if is_branch && !mods.shift && !mods.cmd && !mods.ctrl {
                let want = !(press.get)(s).is_expanded(&at);
                press.open(s, a, &at, want);
            }
            press.selection_changed(s, a, before);
        })
        .on_double_click_with(move |s, a| {
            if double.on_activate.is_some() {
                double.activate(s, a, &again);
            }
        })
        .on_expand_with({
            let this = Rc::clone(self);
            let id = node.id.to_string();
            move |s, a, want| {
                this.open(s, a, &id, want);
            }
        })
    }
}

/// Where in a row a held item would go, by the third of the row the pointer is in: before it,
/// after it, or (on a branch, in the middle) into it.
fn drop_place(branch: bool, third: u8, after: bool, id: &str) -> Place<'_> {
    match third {
        0 => Place::Before(id),
        2 => Place::After(id),
        _ if branch => Place::Into(id),
        _ if after => Place::After(id),
        _ => Place::Before(id),
    }
}

/// A tree of items. Each is a row: an indent for its depth, a triangle when it can be opened (a
/// spinner while its children come), an icon, its label and a quiet detail.
///
/// The tree is one element that takes the focus. Up and Down, Page Up and Page Down, Home and End
/// move the item the keys are on and choose it (Shift grows the choice, the shortcut key moves
/// without choosing). Right opens a shut item and goes into an open one; Left shuts an open item
/// and goes to the item it is in (they turn round in a layout from the right). Typing a letter
/// goes to the next item that starts with it. Enter opens the item (`on_activate`, or opens and
/// shuts it); Space chooses it. Windows, Linux and the web have `*` to open everything under an
/// item and `+` and `-` to open and shut it; Apple's systems have Option with Right and Left for
/// the first two, and Command with Up and Down to go to the item this one is in and to open it.
///
/// With [`on_move`](Tree::on_move) the items are dragged: dropped in the upper or lower third of a
/// row they go before or after it, in the middle of a branch's row into it, and Alt with the
/// arrows does the same from the keyboard.
///
/// For tools it is a tree whose items know their level, their place among the items beside
/// them and whether they are open.
pub struct Tree<S> {
    key: Key,
    label: String,
    ids: Rc<Vec<Rc<str>>>,
    multi: bool,
    active: Option<String>,
    get: fn(&S) -> &TreeModel,
    get_mut: fn(&mut S) -> &mut TreeModel,
    row_h: Option<f32>,
    height: Option<f32>,
    files: bool,
    on_load: Option<LoadFn<S>>,
    on_activate: Option<Handler<S, String>>,
    on_move: Option<Handler<S, TreeMove>>,
    on_select: Option<crate::look::Action<S>>,
    loading_label: String,
}

impl<S: 'static> Tree<S> {
    /// A tree named `label` (for tools) that shows `model`, which `get` and `get_mut` find in
    /// the state.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        model: &TreeModel,
        get: fn(&S) -> &TreeModel,
        get_mut: fn(&mut S) -> &mut TreeModel,
    ) -> Tree<S> {
        Tree {
            key: key.into(),
            label: label.into(),
            ids: Rc::clone(&model.row_ids),
            multi: model.selection.is_multi(),
            active: model.active.clone(),
            get,
            get_mut,
            row_h: None,
            height: None,
            files: false,
            on_load: None,
            on_activate: None,
            on_move: None,
            on_select: None,
            loading_label: String::new(),
        }
    }

    /// The height of a row, px.
    pub fn row_height(mut self, px: f32) -> Self {
        self.row_h = Some(px.max(16.0));
        self
    }

    /// The height of the tree, px; without it the tree takes the room it is given.
    pub fn height(mut self, px: f32) -> Self {
        self.height = Some(px);
        self
    }

    /// Runs with the id of a branch that was opened and has no children yet. The app fetches
    /// them (on another thread if it takes time, and answers through a `Proxy`) and gives them
    /// with [`TreeModel::set_children`], or says it failed with [`TreeModel::load_failed`].
    pub fn on_load(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_load = Some(Rc::new(f));
        self
    }

    /// The name tools give the spinner shown while children are asked for ("Loading").
    pub fn loading_label(mut self, words: impl Into<String>) -> Self {
        self.loading_label = words.into();
        self
    }

    /// Runs with the id of an item that Enter or a double press opens. Without it these open and
    /// shut a branch.
    pub fn on_activate(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_activate = Some(Rc::new(f));
        self
    }

    /// Makes the items movable by dragging and by Alt with the arrows, and runs with the move
    /// asked for. The app decides (a file may not be moved there) and carries it out with
    /// [`TreeModel::apply_move`].
    pub fn on_move(mut self, f: impl Fn(&mut S, &mut Act, TreeMove) + 'static) -> Self {
        self.on_move = Some(Rc::new(f));
        self
    }

    /// Runs after the choice changed.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Draws the items by what they are as files: a folder shut or open, and the icon of the
    /// kind of each file ([`TreeNode::file`], [`TreeNode::folder`]).
    pub fn file_icons(mut self) -> Self {
        self.files = true;
        self
    }

    /// Builds the tree view element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let row_h = self
            .row_h
            .unwrap_or_else(|| (t.text.md.line + t.spacing.s1 * 2.0).round());
        let page = {
            let room = self.height.unwrap_or(cx.size().1 * 0.6);
            ((room / row_h) as usize).saturating_sub(1).max(1)
        };
        let key = self.key.as_str().to_string();
        let files = self.files;
        let shared = Rc::new(Shared {
            key: key.clone(),
            row_h,
            indent: 16.0,
            page,
            get: self.get,
            get_mut: self.get_mut,
            on_load: self.on_load,
            on_activate: self.on_activate,
            on_move: self.on_move,
            on_select: self.on_select,
            loading_label: self.loading_label,
        });
        let (rows_shared, key_shared) = (Rc::clone(&shared), Rc::clone(&shared));
        let ids = Rc::clone(&self.ids);
        let key_of = key.clone();
        let mut tree = list(
            key.clone(),
            ids.len(),
            move |i| format!("{key_of}:{}", ids[i]),
            move |s: &S, cx: &Cx, i| rows_shared.body_row(s, cx, i, files),
        )
        .role(Role::Tree)
        .vertical(true)
        .label(self.label)
        .hover_group()
        .estimate(move |_| row_h)
        .scroll_y()
        .focusable()
        .focus_ring(t.colors.focus_ring)
        .on_key_with(move |s, a: &mut Act, ev: &KeyEvent| key_shared.key(s, a, ev));
        if self.multi {
            tree = tree.multiselectable();
        }
        if let Some(id) = &self.active {
            tree = tree.active_descendant(format!("{key}:{id}"));
        }
        if let Some(h) = self.height {
            tree = tree.h(h);
        }
        tree
    }
}

/// The icons of files, and a sort of names that puts folders first.
pub struct FileTree;

impl FileTree {
    /// A tree that draws its items as files (see [`Tree::file_icons`]).
    pub fn tree<S: 'static>(
        key: impl Into<Key>,
        label: impl Into<String>,
        model: &TreeModel,
        get: fn(&S) -> &TreeModel,
        get_mut: fn(&mut S) -> &mut TreeModel,
    ) -> Tree<S> {
        Tree::new(key, label, model, get, get_mut).file_icons()
    }

    /// A file.
    pub fn file(id: impl Into<String>, name: impl Into<String>) -> TreeNode {
        TreeNode::file(id, name)
    }

    /// A folder, with its files to be asked for when it is opened.
    pub fn folder(id: impl Into<String>, name: impl Into<String>) -> TreeNode {
        TreeNode::folder(id, name)
    }

    /// Orders nodes as a file manager does: folders first, then by name with the case ignored,
    /// and numbers in a name taken as numbers (`file2` before `file10`).
    pub fn sort(nodes: &mut [TreeNode]) {
        nodes.sort_by(|a, b| {
            b.branch
                .cmp(&a.branch)
                .then_with(|| natural(&a.label.to_lowercase(), &b.label.to_lowercase()))
        });
    }
}

/// Compares two names with the runs of digits in them as numbers.
fn natural(a: &str, b: &str) -> std::cmp::Ordering {
    let (mut a, mut b) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (a.peek().copied(), b.peek().copied()) {
            (None, None) => return std::cmp::Ordering::Equal,
            (None, Some(_)) => return std::cmp::Ordering::Less,
            (Some(_), None) => return std::cmp::Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => {
                let run = |it: &mut std::iter::Peekable<std::str::Chars>| {
                    let mut digits = String::new();
                    while let Some(&d) = it.peek() {
                        if !d.is_ascii_digit() {
                            break;
                        }
                        digits.push(d);
                        it.next();
                    }
                    digits.trim_start_matches('0').to_string()
                };
                let (na, nb) = (run(&mut a), run(&mut b));
                let o = na.len().cmp(&nb.len()).then_with(|| na.cmp(&nb));
                if o != std::cmp::Ordering::Equal {
                    return o;
                }
            }
            (Some(x), Some(y)) => {
                if x != y {
                    return x.cmp(&y);
                }
                a.next();
                b.next();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model() -> TreeModel {
        let mut m = TreeModel::new(true);
        m.set_roots([
            TreeNode::branch("a", "a"),
            TreeNode::branch("b", "b"),
            TreeNode::leaf("c", "c"),
        ]);
        m.set_children(
            "a",
            [TreeNode::branch("a1", "a1"), TreeNode::leaf("a2", "a2")],
        );
        m.set_children("a1", [TreeNode::leaf("a11", "a11")]);
        m
    }

    #[test]
    fn rows_follow_what_is_open_and_know_their_depth_and_place() {
        let mut m = model();
        assert_eq!(m.rows(), 3);
        m.expand_all("a");
        let rows: Vec<_> = (0..m.rows()).map(|p| m.row_id(p).unwrap()).collect();
        assert_eq!(rows, ["a", "a1", "a11", "a2", "b", "c"]);
        let deep = m.rows[2];
        assert_eq!((deep.depth, deep.pos, deep.siblings), (2, 0, 1));
        assert_eq!(m.position("a2"), Some(3));
        m.collapse("a1");
        assert_eq!(m.position("a11"), None);
    }

    #[test]
    fn a_shut_item_takes_the_keys_from_what_was_inside_it() {
        let mut m = model();
        m.expand_all("a");
        m.set_active("a11");
        m.collapse("a");
        assert_eq!(m.active(), Some("a"));
    }

    #[test]
    fn new_children_replace_the_old_and_the_choice_of_a_gone_item_is_dropped() {
        let mut m = model();
        m.expand_all("a");
        m.selection_mut().select_only("a11".to_string());
        m.set_active("a11");
        m.set_children("a", [TreeNode::leaf("x", "x")]);
        assert!(m.node("a11").is_none() && m.node("a1").is_none());
        assert!(m.selection().is_empty());
        assert_eq!(m.active(), None);
        assert_eq!(m.children("a").unwrap(), ["x"]);
    }

    #[test]
    fn a_move_into_itself_or_a_branch_without_children_is_refused() {
        let mut m = model();
        assert!(m.plan_move("a", Place::Into("a1")).is_none());
        assert!(m.plan_move("a", Place::Into("a")).is_none());
        assert!(m.plan_move("c", Place::Into("c")).is_none());
        let bad = TreeMove {
            id: "c".into(),
            parent: Some("b".into()),
            index: 0,
        };
        assert!(!m.apply_move(&bad), "b's children were never loaded");
        assert_eq!(m.top(), ["a", "b", "c"]);
        m.set_children("b", []);
        assert!(m.apply_move(&bad));
        assert_eq!(m.children("b").unwrap(), ["c"]);
        assert!(m.is_expanded("b"), "what is moved into is shown");
        assert_eq!(m.parent("c"), Some("b"));
    }

    #[test]
    fn a_place_after_the_old_one_counts_without_the_item_that_leaves() {
        let m = model();
        let mv = m.plan_move("a", Place::After("b")).unwrap();
        assert_eq!(
            (mv.parent, mv.index),
            (None, 1),
            "a leaves, b is first, a follows it"
        );
        assert!(
            m.plan_move("a", Place::Before("b")).is_none(),
            "that is where it is"
        );
    }
}
