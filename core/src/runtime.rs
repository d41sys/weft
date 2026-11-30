//! The runtime: holds the app's state, runs the view when the state changed,
//! lays the elements out with flex rules, shapes their text, and hands the
//! result to the drawing crate.

use std::sync::Arc;

use serde_json::{Value, json};
use taffy::geometry::Size as TSize;
use taffy::style::{self as tf, AvailableSpace};
use taffy::{LayoutInput, LayoutOutput, TaffyTree};
use weft_base::{Point, Rect, Size};
use weft_gfx::{DisplayList, RgbaImage};
use weft_text::{FontSystem, LayoutOptions, TextLayout, TextRun, TextStyle};

use crate::el::{Align, Dir, El, Handler, Justify, Len, Props, Role};
use crate::paint;

/// Text that wraps at `width` may not fit by the last float bit; this much slack keeps a line
/// that was measured to fit from wrapping when it is laid out again at that width.
const WRAP_SLACK: f32 = 0.01;

/// One element after the view ran: its props, its place and its shaped text.
pub(crate) struct Node<S> {
    pub props: Props<S>,
    pub children: Vec<usize>,
    /// Window space, logical px.
    pub rect: Rect,
    pub border: [f32; 4],
    pub padding: [f32; 4],
    pub text: Option<Arc<TextLayout>>,
}

pub struct Runtime<S> {
    state: S,
    view: fn(&S) -> El<S>,
    size: (f32, f32),
    scale: f32,
    dark: bool,
    fonts: FontSystem,
    pub(crate) nodes: Vec<Node<S>>,
    /// The state changed since the view last ran.
    view_stale: bool,
    /// The nodes need placing again (view ran, or the size changed).
    layout_stale: bool,
    list: Option<DisplayList>,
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
            view_stale: true,
            layout_stale: true,
            list: None,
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
            let list = paint::display_list(
                &self.nodes,
                Size::new(self.size.0, self.size.1),
                self.scale,
                self.dark,
            );
            self.list = Some(list);
        }
        let Runtime { list, fonts, .. } = self;
        (list.as_ref().expect("list built above"), fonts)
    }

    /// Runs the handler of the deepest element with one under the point.
    /// True when one ran.
    pub fn press_at(&mut self, x: f32, y: f32) -> bool {
        self.ensure_layout();
        let Some(i) = self.hit(0, Point::new(x, y)) else {
            return false;
        };
        let handler = self.nodes[i].props.on_press.clone();
        handler.is_some_and(|h| self.run(&h))
    }

    /// Runs the handler of the element with this key. False when no element has the key
    /// or it has no handler.
    pub fn press_key(&mut self, key: &str) -> bool {
        self.ensure_layout();
        let handler = self
            .nodes
            .iter()
            .find(|n| n.props.key.as_ref().is_some_and(|k| k.as_str() == key))
            .and_then(|n| n.props.on_press.clone());
        handler.is_some_and(|h| self.run(&h))
    }

    /// Where the element with this key is, in window space.
    pub fn rect_of(&mut self, key: &str) -> Option<Rect> {
        self.ensure_layout();
        self.nodes
            .iter()
            .find(|n| n.props.key.as_ref().is_some_and(|k| k.as_str() == key))
            .map(|n| n.rect)
    }

    /// The elements as data: role, name or text, key, state and bounds, nested.
    pub fn tree(&mut self) -> Value {
        self.ensure_layout();
        if self.nodes.is_empty() {
            return Value::Null;
        }
        self.node_json(0)
    }

    /// The window drawn offscreen at `size × scale`. `Err` when there is no GPU to draw with.
    pub fn snapshot(&mut self) -> Result<RgbaImage, String> {
        let (list, fonts) = self.parts();
        weft_platform::render_image(fonts, list)
    }

    fn run(&mut self, handler: &Handler<S>) -> bool {
        handler(&mut self.state);
        self.view_stale = true;
        self.list = None;
        true
    }

    /// The deepest element under `p` that has a press handler.
    fn hit(&self, i: usize, p: Point) -> Option<usize> {
        let n = &self.nodes[i];
        if n.props.clip && !n.rect.contains(p) {
            return None;
        }
        for &c in n.children.iter().rev() {
            if let Some(found) = self.hit(c, p) {
                return Some(found);
            }
        }
        (n.props.on_press.is_some() && n.rect.contains(p)).then_some(i)
    }

    fn node_json(&self, i: usize) -> Value {
        let n = &self.nodes[i];
        let p = &n.props;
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
        let r = n.rect;
        obj.insert(
            "bounds".into(),
            json!({ "x": r.x, "y": r.y, "w": r.w, "h": r.h }),
        );
        if !n.children.is_empty() {
            let kids: Vec<Value> = n.children.iter().map(|&c| self.node_json(c)).collect();
            obj.insert("children".into(), Value::Array(kids));
        }
        Value::Object(obj)
    }

    fn ensure_layout(&mut self) {
        if self.view_stale {
            let root = (self.view)(&self.state);
            self.nodes.clear();
            flatten(&mut self.nodes, root);
            self.view_stale = false;
            self.layout_stale = true;
        }
        if self.layout_stale {
            self.layout();
            self.layout_stale = false;
            self.list = None;
        }
    }

    /// Places every node with flex layout and shapes the text to the width it got.
    fn layout(&mut self) {
        if self.nodes.is_empty() {
            return;
        }
        let Runtime {
            nodes, fonts, size, ..
        } = self;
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
                            let l = shape(fonts, &nodes_ref[i].props, max);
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
        collect(&tree, nodes, fonts, 0, Point::ZERO, &ids);
    }
}

/// Moves an element tree into the flat list, root first, children after their parent.
fn flatten<S>(out: &mut Vec<Node<S>>, el: El<S>) -> usize {
    let at = out.len();
    let El { props, children } = el;
    let is_text = props.text.is_some();
    out.push(Node {
        props,
        children: Vec::new(),
        rect: Rect::ZERO,
        border: [0.0; 4],
        padding: [0.0; 4],
        text: None,
    });
    if !is_text {
        let kids: Vec<usize> = children.into_iter().map(|c| flatten(out, c)).collect();
        out[at].children = kids;
    }
    at
}

fn shape<S>(fonts: &mut FontSystem, p: &Props<S>, max_width: Option<f32>) -> Arc<TextLayout> {
    let text = p.text.as_deref().unwrap_or("");
    let style = TextStyle {
        size: p.font_size,
        weight: p.weight,
        ..TextStyle::default()
    };
    let runs = [TextRun {
        range: 0..text.len(),
        style,
    }];
    let opts = LayoutOptions {
        max_width,
        ..LayoutOptions::default()
    };
    fonts.layout(text, &runs, &opts)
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
    fonts: &mut FontSystem,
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
        shape(fonts, &nodes[i].props, Some(inner.max(0.0) + WRAP_SLACK))
    });
    let n = &mut nodes[i];
    n.rect = rect;
    n.border = border;
    n.padding = padding;
    n.text = text;
    let kids = n.children.clone();
    for c in kids {
        collect(tree, nodes, fonts, c, rect.origin(), ids);
    }
}
