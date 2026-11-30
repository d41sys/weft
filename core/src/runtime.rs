//! The runtime: holds the app's state, runs the view when the state changed, keeps the tree
//! of nodes between frames, lays the elements out with flex rules, shapes their text, takes
//! pointer, focus and key input, and hands the result to the drawing crate.

use std::sync::Arc;

use serde_json::{Value, json};
use taffy::geometry::Size as TSize;
use taffy::style::{self as tf, AvailableSpace};
use taffy::{LayoutInput, LayoutOutput, TaffyTree};
use weft_base::{Point, Rect, Size};
use weft_gfx::{DisplayList, RgbaImage};
use weft_text::FontSystem;

use crate::el::{
    Align, Cursor, Dir, DragEvent, DragPhase, El, Handler, Justify, Key, KeyEvent, Len, Props,
    Role, WheelEvent,
};
use crate::keep::{self, Node, NodeId};
use crate::paint;
use crate::shaping::{Stats, TextCache};

/// Text that wraps at `width` may not fit by the last float bit; this much slack keeps a line
/// that was measured to fit from wrapping when it is laid out again at that width.
const WRAP_SLACK: f32 = 0.01;

/// A press the primary button has begun and not yet ended.
struct Press {
    /// The element with `on_press` the button went down on; `None` once the pointer left it.
    target: Option<NodeId>,
    drag: Option<Drag>,
}

struct Drag {
    id: NodeId,
    start: Point,
}

pub struct Runtime<S> {
    state: S,
    view: fn(&S) -> El<S>,
    size: (f32, f32),
    scale: f32,
    dark: bool,
    fonts: FontSystem,
    pub(crate) nodes: Vec<Node<S>>,
    next_id: NodeId,
    stats: Stats,
    /// The state changed since the view last ran.
    view_stale: bool,
    /// The nodes need placing again (something that decides places changed, or the size did).
    layout_stale: bool,
    list: Option<DisplayList>,
    focus: Option<NodeId>,
    /// The focus got there from the keyboard, so it is drawn.
    focus_visible: bool,
    /// The last input was a key (not the pointer).
    keyboard: bool,
    press: Option<Press>,
}

impl<S> Runtime<S> {
    /// `size` is logical px, `scale` the physical px per logical px.
    pub fn new(
        state: S,
        view: fn(&S) -> El<S>,
        size: (f32, f32),
        scale: f32,
        dark: bool,
    ) -> Runtime<S> {
        Runtime {
            state,
            view,
            size,
            scale,
            dark,
            fonts: FontSystem::new(),
            nodes: Vec::new(),
            next_id: 1,
            stats: Stats::default(),
            view_stale: true,
            layout_stale: true,
            list: None,
            focus: None,
            focus_visible: false,
            keyboard: false,
            press: None,
        }
    }

    pub fn state(&self) -> &S {
        &self.state
    }

    pub fn size(&self) -> (f32, f32) {
        self.size
    }

    pub fn scale(&self) -> f32 {
        self.scale
    }

    pub fn dark(&self) -> bool {
        self.dark
    }

    /// What the runtime has done so far: views run, texts shaped, layouts made.
    pub fn stats(&self) -> Stats {
        self.stats
    }

    /// Whether the next `frame` has anything new to draw.
    pub fn is_dirty(&self) -> bool {
        self.view_stale || self.layout_stale || self.list.is_none()
    }

    /// A new logical size and display scale.
    pub fn resize(&mut self, size: (f32, f32), scale: f32) {
        if self.size != size {
            self.size = size;
            self.layout_stale = true;
        }
        if self.scale != scale {
            self.scale = scale;
        }
        self.list = None;
    }

    pub fn set_dark(&mut self, dark: bool) {
        if self.dark != dark {
            self.dark = dark;
            self.list = None;
        }
    }

    /// Runs the view if the state changed, places the elements, shapes the text and
    /// returns what to draw. A frame with nothing new returns the last list.
    pub fn frame(&mut self) -> &DisplayList {
        self.parts().0
    }

    /// `frame` together with the fonts the list's text needs to be drawn.
    pub fn parts(&mut self) -> (&DisplayList, &mut FontSystem) {
        self.ensure_layout();
        if self.list.is_none() {
            let ring = self
                .focus
                .filter(|_| self.focus_visible)
                .and_then(|id| self.index_of(id));
            let list = paint::display_list(
                &self.nodes,
                Size::new(self.size.0, self.size.1),
                self.scale,
                self.dark,
                ring,
            );
            self.stats.lists_built += 1;
            self.list = Some(list);
        }
        let Runtime { list, fonts, .. } = self;
        (list.as_ref().expect("list built above"), fonts)
    }

    /// The primary button goes down and up at the point: what a click does. True when a
    /// press handler ran.
    pub fn press_at(&mut self, x: f32, y: f32) -> bool {
        self.pointer_down(x, y);
        self.pointer_up(x, y)
    }

    /// Runs the handler of the element with this key. False when no element has the key,
    /// it is disabled, or it has no handler.
    pub fn press_key(&mut self, key: &str) -> bool {
        self.ensure_layout();
        let handler = self
            .find_key(key)
            .filter(|&i| !self.is_disabled(i))
            .and_then(|i| self.nodes[i].props.on_press.clone());
        handler.is_some_and(|h| self.run(&h))
    }

    /// Where the element with this key is, in window space.
    pub fn rect_of(&mut self, key: &str) -> Option<Rect> {
        self.ensure_layout();
        self.find_key(key).map(|i| self.nodes[i].rect)
    }

    /// The elements as data: role, name or text, key, state and bounds, nested.
    pub fn tree(&mut self) -> Value {
        self.ensure_layout();
        if self.nodes.is_empty() {
            return Value::Null;
        }
        self.node_json(0, false)
    }

    /// The window drawn offscreen at `size × scale`. `Err` when there is no GPU to draw with.
    pub fn snapshot(&mut self) -> Result<RgbaImage, String> {
        let (list, fonts) = self.parts();
        weft_platform::render_image(fonts, list)
    }

    // ---- Pointer ----

    /// The pointer moved to `(x, y)`. Hover follows it, a press that began on an element is
    /// given up when the pointer leaves that element, and a drag in progress moves.
    pub fn pointer_move(&mut self, x: f32, y: f32) {
        self.ensure_layout();
        let p = Point::new(x, y);
        let path = self.path_at(p);
        self.set_hover(&path);
        self.release_press_off(&path);
        self.drag(p, DragPhase::Move);
    }

    /// The pointer left the window.
    pub fn pointer_leave(&mut self) {
        self.ensure_layout();
        self.set_hover(&[]);
        self.release_press_off(&[]);
    }

    /// The primary button went down at `(x, y)`. A focusable element under the point takes the
    /// focus (no ring is drawn for that); an element with `on_press` is held until the button
    /// goes up; an element with `on_drag` starts a drag. Nothing happens on a disabled element.
    pub fn pointer_down(&mut self, x: f32, y: f32) {
        self.ensure_layout();
        let p = Point::new(x, y);
        let path = self.path_at(p);
        self.set_hover(&path);
        self.keyboard = false;
        self.press = None;
        if path.iter().any(|&i| self.nodes[i].props.disabled) {
            return;
        }
        let focus = path
            .iter()
            .rev()
            .find(|&&i| self.nodes[i].props.focusable)
            .map(|&i| self.nodes[i].id);
        self.set_focus(focus, false);
        let target = path
            .iter()
            .rev()
            .copied()
            .find(|&i| self.nodes[i].props.on_press.is_some());
        let drag = path
            .iter()
            .rev()
            .copied()
            .find(|&i| self.nodes[i].props.on_drag.is_some());
        if let Some(i) = target {
            self.nodes[i].pressed = true;
            if self.nodes[i].props.pressed_fill.is_some() {
                self.list = None;
            }
        }
        self.press = Some(Press {
            target: target.map(|i| self.nodes[i].id),
            drag: drag.map(|i| Drag {
                id: self.nodes[i].id,
                start: p,
            }),
        });
        self.drag(p, DragPhase::Start);
    }

    /// The primary button went up at `(x, y)`. A press fires when the pointer is still over the
    /// element the button went down on. True when its handler ran.
    pub fn pointer_up(&mut self, x: f32, y: f32) -> bool {
        self.ensure_layout();
        let p = Point::new(x, y);
        let path = self.path_at(p);
        self.set_hover(&path);
        self.drag(p, DragPhase::End);
        let Some(press) = self.press.take() else {
            return false;
        };
        let Some(i) = press.target.and_then(|id| self.index_of(id)) else {
            return false;
        };
        self.set_pressed(i, false);
        let handler = (path.contains(&i) && !self.is_disabled(i))
            .then(|| self.nodes[i].props.on_press.clone())
            .flatten();
        handler.is_some_and(|h| self.run(&h))
    }

    /// The wheel or trackpad scrolled by `(dx, dy)` logical px over `(x, y)`. The deepest
    /// element under the point with `on_wheel` gets it. True when one did.
    pub fn wheel(&mut self, x: f32, y: f32, dx: f32, dy: f32) -> bool {
        self.ensure_layout();
        let path = self.path_at(Point::new(x, y));
        let Some(handler) = path
            .iter()
            .rev()
            .find_map(|&i| self.nodes[i].props.on_wheel.clone())
        else {
            return false;
        };
        handler(&mut self.state, WheelEvent { dx, dy });
        self.state_changed();
        true
    }

    /// The pointer shape for where the pointer is: the one the deepest hovered element that
    /// names one asks for.
    pub fn cursor(&self) -> Cursor {
        self.hover_path()
            .iter()
            .rev()
            .find_map(|&i| self.nodes[i].props.cursor)
            .unwrap_or_default()
    }

    // ---- Focus and keys ----

    /// The key of the element that has the focus. `None` when nothing has it, or what has it
    /// has no key (the tree dump says `focused` either way).
    pub fn focused(&self) -> Option<Key> {
        let i = self.index_of(self.focus?)?;
        self.nodes[i].props.key.clone()
    }

    /// Gives the focus to the element with this key. False when there is none, or it cannot
    /// take focus (not focusable, or disabled). The ring shows if the last input was a key.
    pub fn focus(&mut self, key: &str) -> bool {
        self.ensure_layout();
        let Some(i) = self.find_key(key) else {
            return false;
        };
        if !self.nodes[i].props.focusable || self.is_disabled(i) {
            return false;
        }
        let id = self.nodes[i].id;
        self.set_focus(Some(id), self.keyboard);
        true
    }

    /// A key went down. It goes to the `on_key` of the element in focus, then of each element
    /// around it outward, until one returns true. Unhandled, Tab and Shift+Tab move the focus
    /// through the focusable elements in tree order, wrapping at the ends; Space and Enter
    /// press the focused element when it has `on_press`. True when the key did something.
    pub fn key_down(&mut self, ev: &KeyEvent) -> bool {
        self.ensure_layout();
        self.keyboard = true;
        let focus = self.focus.and_then(|id| self.index_of(id));
        let mut handled = false;
        let mut ran = false;
        let mut at = focus;
        while let Some(i) = at {
            if let Some(h) = self.nodes[i].props.on_key.clone() {
                ran = true;
                if h(&mut self.state, ev) {
                    handled = true;
                    break;
                }
            }
            at = self.nodes[i].parent;
        }
        if ran {
            self.state_changed();
        }
        if handled {
            return true;
        }
        let m = ev.mods;
        if m.ctrl || m.alt || m.cmd {
            return false;
        }
        match ev.key.as_str() {
            "Tab" => self.move_focus(!m.shift),
            "Enter" | "Space" | " " => {
                let handler = focus.and_then(|i| self.nodes[i].props.on_press.clone());
                handler.is_some_and(|h| self.run(&h))
            }
            _ => false,
        }
    }

    // ---- Inside ----

    fn run(&mut self, handler: &Handler<S>) -> bool {
        handler(&mut self.state);
        self.state_changed();
        true
    }

    fn state_changed(&mut self) {
        self.view_stale = true;
        self.list = None;
    }

    fn index_of(&self, id: NodeId) -> Option<usize> {
        self.nodes.iter().position(|n| n.id == id)
    }

    fn find_key(&self, key: &str) -> Option<usize> {
        self.nodes
            .iter()
            .position(|n| n.props.key.as_ref().is_some_and(|k| k.as_str() == key))
    }

    /// The node or something around it is disabled.
    fn is_disabled(&self, mut i: usize) -> bool {
        loop {
            if self.nodes[i].props.disabled {
                return true;
            }
            match self.nodes[i].parent {
                Some(p) => i = p,
                None => return false,
            }
        }
    }

    /// The nodes from the root down to the deepest one the point is on, which is on top.
    /// Empty when the point is on none.
    fn path_at(&self, p: Point) -> Vec<usize> {
        let mut path = Vec::new();
        if !self.nodes.is_empty() {
            self.descend(0, p, &mut path);
        }
        path
    }

    fn descend(&self, i: usize, p: Point, path: &mut Vec<usize>) -> bool {
        let n = &self.nodes[i];
        if n.props.clip && !n.rect.contains(p) {
            return false;
        }
        path.push(i);
        for &c in n.children.iter().rev() {
            if self.descend(c, p, path) {
                return true;
            }
        }
        if n.rect.contains(p) {
            return true;
        }
        path.pop();
        false
    }

    /// The nodes the pointer is over, root first.
    fn hover_path(&self) -> Vec<usize> {
        let mut path = Vec::new();
        let mut at = (!self.nodes.is_empty() && self.nodes[0].hovered).then_some(0);
        while let Some(i) = at {
            path.push(i);
            at = self.nodes[i]
                .children
                .iter()
                .copied()
                .find(|&c| self.nodes[c].hovered);
        }
        path
    }

    /// Makes `path` (root first) the hovered nodes and tells the ones that changed.
    fn set_hover(&mut self, path: &[usize]) {
        let mut left = Vec::new();
        let mut entered = Vec::new();
        for (i, n) in self.nodes.iter_mut().enumerate() {
            let now = path.binary_search(&i).is_ok();
            if n.hovered == now {
                continue;
            }
            n.hovered = now;
            if n.props.hover_fill.is_some() {
                self.list = None;
            }
            if let Some(h) = &n.props.on_hover {
                if now { &mut entered } else { &mut left }.push(h.clone());
            }
        }
        for (h, on) in left
            .iter()
            .map(|h| (h, false))
            .chain(entered.iter().map(|h| (h, true)))
        {
            h(&mut self.state, on);
            self.state_changed();
        }
    }

    fn set_pressed(&mut self, i: usize, on: bool) {
        let n = &mut self.nodes[i];
        if n.pressed != on {
            n.pressed = on;
            if n.props.pressed_fill.is_some() || n.props.hover_fill.is_some() {
                self.list = None;
            }
        }
    }

    /// The press target is given up when the pointer is not over it.
    fn release_press_off(&mut self, path: &[usize]) {
        let Some(id) = self.press.as_ref().and_then(|p| p.target) else {
            return;
        };
        let over = self.index_of(id).filter(|i| path.contains(i));
        if over.is_none() {
            if let Some(i) = self.index_of(id) {
                self.set_pressed(i, false);
            }
            if let Some(p) = &mut self.press {
                p.target = None;
            }
        }
    }

    fn drag(&mut self, p: Point, phase: DragPhase) {
        let Some(d) = self.press.as_ref().and_then(|p| p.drag.as_ref()) else {
            return;
        };
        let handler = self
            .index_of(d.id)
            .and_then(|i| self.nodes[i].props.on_drag.clone());
        let ev = DragEvent {
            phase,
            dx: p.x - d.start.x,
            dy: p.y - d.start.y,
        };
        if phase == DragPhase::End
            && let Some(press) = &mut self.press
        {
            press.drag = None;
        }
        if let Some(h) = handler {
            h(&mut self.state, ev);
            self.state_changed();
        }
    }

    fn set_focus(&mut self, id: Option<NodeId>, visible: bool) {
        if self.focus != id || self.focus_visible != visible {
            self.focus = id;
            self.focus_visible = visible;
            self.list = None;
        }
    }

    /// Nodes that can take the focus, in tree order.
    fn focus_order(&self) -> Vec<usize> {
        fn walk<S>(nodes: &[Node<S>], i: usize, out: &mut Vec<usize>) {
            let n = &nodes[i];
            if n.props.disabled {
                return;
            }
            if n.props.focusable {
                out.push(i);
            }
            for &c in &n.children {
                walk(nodes, c, out);
            }
        }
        let mut out = Vec::new();
        if !self.nodes.is_empty() {
            walk(&self.nodes, 0, &mut out);
        }
        out
    }

    fn move_focus(&mut self, forward: bool) -> bool {
        let order = self.focus_order();
        if order.is_empty() {
            return false;
        }
        let at = self
            .focus
            .and_then(|id| self.index_of(id))
            .and_then(|i| order.iter().position(|&o| o == i));
        let next = match (at, forward) {
            (Some(p), true) => (p + 1) % order.len(),
            (Some(p), false) => (p + order.len() - 1) % order.len(),
            (None, true) => 0,
            (None, false) => order.len() - 1,
        };
        let id = self.nodes[order[next]].id;
        self.set_focus(Some(id), true);
        true
    }

    fn node_json(&self, i: usize, disabled: bool) -> Value {
        let n = &self.nodes[i];
        let p = &n.props;
        let disabled = disabled || p.disabled;
        let role = p.role.unwrap_or(Role::Generic);
        let mut obj = serde_json::Map::new();
        obj.insert("role".into(), json!(role.as_str()));
        if let Some(k) = &p.key {
            obj.insert("key".into(), json!(k.as_str()));
        }
        if let Some(l) = &p.label {
            obj.insert("label".into(), json!(l));
        }
        if let Some(t) = &p.text {
            obj.insert("text".into(), json!(t));
        }
        if let Some(c) = p.checked {
            obj.insert("checked".into(), json!(c));
        }
        if self.focus == Some(n.id) {
            obj.insert("focused".into(), json!(true));
        }
        if n.hovered {
            obj.insert("hovered".into(), json!(true));
        }
        if disabled {
            obj.insert("disabled".into(), json!(true));
        } else if p.focusable {
            obj.insert("focusable".into(), json!(true));
        }
        let r = n.rect;
        obj.insert(
            "bounds".into(),
            json!({ "x": r.x, "y": r.y, "w": r.w, "h": r.h }),
        );
        if !n.children.is_empty() {
            let kids: Vec<Value> = n
                .children
                .iter()
                .map(|&c| self.node_json(c, disabled))
                .collect();
            obj.insert("children".into(), Value::Array(kids));
        }
        Value::Object(obj)
    }

    fn ensure_layout(&mut self) {
        if self.view_stale {
            self.stats.views_run += 1;
            let root = (self.view)(&self.state);
            let old = std::mem::take(&mut self.nodes);
            let (nodes, changed) = keep::reconcile(old, root, &mut self.next_id, &mut self.stats);
            self.nodes = nodes;
            self.view_stale = false;
            self.layout_stale |= changed;
            self.list = None;
            self.prune();
        }
        if self.layout_stale {
            self.layout();
            self.layout_stale = false;
            self.list = None;
        }
    }

    /// Lets go of what the new tree no longer has or allows.
    fn prune(&mut self) {
        if let Some(id) = self.focus {
            let ok = self
                .index_of(id)
                .is_some_and(|i| self.nodes[i].props.focusable && !self.is_disabled(i));
            if !ok {
                self.focus = None;
                self.focus_visible = false;
            }
        }
        if let Some(press) = &mut self.press {
            let nodes = &self.nodes;
            let alive = |id: NodeId| nodes.iter().any(|n| n.id == id);
            if press.target.is_some_and(|id| !alive(id)) {
                press.target = None;
            }
            if press.drag.as_ref().is_some_and(|d| !alive(d.id)) {
                press.drag = None;
            }
        }
    }

    /// Places every node with flex layout and shapes the text to the width it got.
    fn layout(&mut self) {
        self.stats.layouts_run += 1;
        if self.nodes.is_empty() {
            return;
        }
        let Runtime {
            nodes,
            fonts,
            size,
            stats,
            ..
        } = self;
        let mut caches: Vec<TextCache> = nodes
            .iter_mut()
            .map(|n| std::mem::take(&mut n.cache))
            .collect();
        let mut tree: TaffyTree<usize> = TaffyTree::new();
        tree.disable_rounding();
        let mut ids = vec![taffy::NodeId::from(0u64); nodes.len()];
        let root = build(&mut tree, nodes, 0, *size, &mut ids);
        let avail = TSize {
            width: AvailableSpace::Definite(size.0),
            height: AvailableSpace::Definite(size.1),
        };
        let nodes_ref = &*nodes;
        let _ = tree.compute_layout_with_measure(
            root,
            avail,
            |inputs: LayoutInput, _id, ctx, style| -> LayoutOutput {
                match ctx {
                    Some(&mut i) => taffy::compute_leaf_layout(
                        inputs,
                        style,
                        |_, _| 0.0,
                        |known, avail| {
                            let mut t = TSize::ZERO;
                            if let (Some(w), Some(h)) = (known.width, known.height) {
                                return TSize {
                                    width: w,
                                    height: h,
                                };
                            }
                            let max = known.width.or(match avail.width {
                                AvailableSpace::Definite(w) => Some(w),
                                AvailableSpace::MinContent => Some(0.0),
                                AvailableSpace::MaxContent => None,
                            });
                            let l = shape(fonts, stats, &mut caches[i], &nodes_ref[i].props, max);
                            t.width = known.width.unwrap_or(l.size.w);
                            t.height = known.height.unwrap_or(l.size.h);
                            t
                        },
                    ),
                    None => {
                        taffy::compute_leaf_layout(inputs, style, |_, _| 0.0, |_, _| TSize::ZERO)
                    }
                }
            },
        );
        collect(
            &tree,
            nodes,
            &mut caches,
            fonts,
            stats,
            0,
            Point::ZERO,
            &ids,
        );
        for (n, c) in nodes.iter_mut().zip(caches) {
            n.cache = c;
        }
    }
}

fn shape<S>(
    fonts: &mut FontSystem,
    stats: &mut Stats,
    cache: &mut TextCache,
    p: &Props<S>,
    max_width: Option<f32>,
) -> Arc<weft_text::TextLayout> {
    let text = p.text.as_deref().unwrap_or("");
    cache.layout(fonts, stats, text, p.font_size, p.weight, max_width)
}

fn dim(len: Len) -> tf::Dimension {
    match len {
        Len::Auto => tf::Dimension::auto(),
        Len::Px(v) => tf::Dimension::length(v),
        Len::Full => tf::Dimension::percent(1.0),
    }
}

fn inset(v: Option<f32>) -> tf::LengthPercentageAuto {
    v.map_or(tf::LengthPercentageAuto::auto(), |v| {
        tf::LengthPercentageAuto::length(v)
    })
}

fn style_of<S>(p: &Props<S>, root: Option<(f32, f32)>) -> tf::Style {
    let mut st = tf::Style {
        display: tf::Display::Flex,
        box_sizing: tf::BoxSizing::BorderBox,
        flex_direction: match p.dir {
            Dir::Row => tf::FlexDirection::Row,
            Dir::Col => tf::FlexDirection::Column,
        },
        size: TSize {
            width: dim(p.width),
            height: dim(p.height),
        },
        flex_grow: p.grow,
        flex_shrink: p.shrink,
        gap: TSize {
            width: tf::LengthPercentage::length(p.gap),
            height: tf::LengthPercentage::length(p.gap),
        },
        padding: taffy::geometry::Rect {
            left: tf::LengthPercentage::length(p.pad_x),
            right: tf::LengthPercentage::length(p.pad_x),
            top: tf::LengthPercentage::length(p.pad_y),
            bottom: tf::LengthPercentage::length(p.pad_y),
        },
        ..tf::Style::default()
    };
    if let Some((w, _)) = p.border {
        st.border = taffy::geometry::Rect {
            left: tf::LengthPercentage::length(w),
            right: tf::LengthPercentage::length(w),
            top: tf::LengthPercentage::length(w),
            bottom: tf::LengthPercentage::length(w),
        };
    }
    if let Some(a) = p.align {
        st.align_items = match a {
            Align::Start => tf::AlignItems::FLEX_START,
            Align::Center => tf::AlignItems::CENTER,
            Align::End => tf::AlignItems::FLEX_END,
            Align::Stretch => tf::AlignItems::STRETCH,
        };
    }
    if let Some(j) = p.justify {
        st.justify_content = match j {
            Justify::Start => tf::AlignContent::FLEX_START,
            Justify::Center => tf::AlignContent::CENTER,
            Justify::End => tf::AlignContent::FLEX_END,
            Justify::SpaceBetween => tf::AlignContent::SPACE_BETWEEN,
            Justify::SpaceAround => tf::AlignContent::SPACE_AROUND,
            Justify::SpaceEvenly => tf::AlignContent::SPACE_EVENLY,
        };
    }
    if p.absolute {
        st.position = tf::Position::Absolute;
        st.inset = taffy::geometry::Rect {
            left: inset(p.left),
            right: inset(p.right),
            top: inset(p.top),
            bottom: inset(p.bottom),
        };
    }
    if let Some((w, h)) = root {
        st.size = TSize {
            width: tf::Dimension::length(w),
            height: tf::Dimension::length(h),
        };
        st.position = tf::Position::Relative;
    }
    st
}

fn build<S>(
    tree: &mut TaffyTree<usize>,
    nodes: &[Node<S>],
    i: usize,
    viewport: (f32, f32),
    ids: &mut [taffy::NodeId],
) -> taffy::NodeId {
    let root = (i == 0).then_some(viewport);
    let style = style_of(&nodes[i].props, root);
    let id = if nodes[i].props.text.is_some() {
        tree.new_leaf_with_context(style, i)
    } else {
        let kids: Vec<taffy::NodeId> = nodes[i]
            .children
            .iter()
            .map(|&c| build(tree, nodes, c, viewport, ids))
            .collect();
        tree.new_with_children(style, &kids)
    }
    .expect("taffy accepts a new node");
    ids[i] = id;
    id
}

/// Copies the placed boxes into the nodes and shapes the text to its final width.
fn collect<S>(
    tree: &TaffyTree<usize>,
    nodes: &mut [Node<S>],
    caches: &mut [TextCache],
    fonts: &mut FontSystem,
    stats: &mut Stats,
    i: usize,
    origin: Point,
    ids: &[taffy::NodeId],
) {
    let l = tree.layout(ids[i]).expect("every node was placed");
    let rect = Rect::new(
        origin.x + l.location.x,
        origin.y + l.location.y,
        l.size.width,
        l.size.height,
    );
    let border = [l.border.top, l.border.right, l.border.bottom, l.border.left];
    let padding = [
        l.padding.top,
        l.padding.right,
        l.padding.bottom,
        l.padding.left,
    ];
    let text = nodes[i].props.text.is_some().then(|| {
        let inner = rect.w - border[1] - border[3] - padding[1] - padding[3];
        shape(
            fonts,
            stats,
            &mut caches[i],
            &nodes[i].props,
            Some(inner.max(0.0) + WRAP_SLACK),
        )
    });
    let n = &mut nodes[i];
    n.rect = rect;
    n.border = border;
    n.padding = padding;
    n.text = text;
    let kids = n.children.clone();
    for c in kids {
        collect(tree, nodes, caches, fonts, stats, c, rect.origin(), ids);
    }
}
