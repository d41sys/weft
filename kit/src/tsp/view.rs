//! Complete 77-kind Terminal Surface Protocol v1 renderer: [`TerminalSurfaces`] and
//! [`TerminalSurfacesLabels`].
//!
//! Renders every [`weft_tsp::NodeKind`] variant via an exhaustive `match` (zero wildcard arms)
//! onto native `weft-core`, `weft-md`, and `weft-kit` widgets, supports [`SurfaceMode::Inline`],
//! [`SurfaceMode::Screen`] (`main`, `dock`, `aside`, `layer` regions), and [`SurfaceMode::Flow`],
//! enforces [`MAX_RENDER_NODES`] and [`MAX_RENDER_DEPTH`], routes allowlisted `el` trees through
//! [`super::el`], guards URLs with [`crate::safe_open_url`], resolves images strictly from session
//! blobs or an explicit host callback, and encodes interactions back into outbound TSP `e` events.

use std::rc::Rc;

use serde_json::Value;
use weft::{
    Act, Align, Builtin, Cursor, Cx, El, Family, ImageFit, Justify, Key, Path, Picture, Point,
    Rect, Role, Theme, Track, col, el, icon, image, path, row, text, wrap_row,
};
use weft_md::Markdown;
use weft_tsp::{NodeKind, Region, Surface, SurfaceMode, SurfaceNode, WireEvent};

use crate::ansi_terminal::{AnsiTerminal, AnsiTerminalLabels, safe_open_url};
use crate::avatar::Avatar;
use crate::block_quote::BlockQuote;
use crate::breadcrumb::{Breadcrumb, Crumb};
use crate::button::{Button, ButtonSize, ButtonVariant, IconButton};
use crate::card::{Card, CardStyle};
use crate::chart::{BarChart, BarPoint};
use crate::check::{Check, Checkbox, RadioButton, RadioGroup, Switch};
use crate::choice::{Choice, Tone};
use crate::code_block::CodeBlock;
use crate::description_list::{DescriptionList, DescriptionRow};
use crate::diff_view::{Diff, DiffLabels};
use crate::disclosure::Disclosure;
use crate::divider::Divider;
use crate::field::Field;
use crate::gauge::Sparkline;
use crate::kbd::Kbd;
use crate::line_chart::{LineChart, LineSeries};
use crate::link::Link;
use crate::look::{hover_surface, tone_color, tone_tint};
use crate::progress::{ProgressBar, Spinner};
use crate::segmented::Segmented;
use crate::select::Select;
use crate::shell_viz::{ShellViz, ShellVizLabels};
use crate::showcase::StatCard;
use crate::status_bar::{StatusBar, StatusBarItem};
use crate::surface::{Banner, BannerVariant, EmptyState};
use crate::tag::{Tag, TagSize};
use crate::text_input::{TextInput, Textarea};
use crate::timeline::{Timeline, TimelineItem};
use crate::toggle::Toggle;
use crate::toolbar::{Toolbar, ToolbarItem};

use super::el::{
    CssDisplay, ElRenderCtx, ImageResolveFn, OpenUrlFn, OutboundFn, ResolvedCss, ScopedStyleSheet,
    parse_css_color, render_el_tree, resolve_el_css,
};
use super::host::{TspHostModel, parse_node_el};

/// Maximum rendered nodes per frame across a [`TerminalSurfaces`] view tree.
pub const MAX_RENDER_NODES: usize = 1_500;

/// Maximum recursive surface tree depth rendered per frame.
pub const MAX_RENDER_DEPTH: usize = 48;

/// Maximum declarative shapes drawn inside a single [`NodeKind::Canvas`] node.
const MAX_CANVAS_SHAPES: usize = 256;

/// Maximum rows rendered inside a single [`NodeKind::Table`] when supplied via JSON props.
const MAX_PROP_TABLE_ROWS: usize = 256;

/// Host slot callback signature allowing custom domain blocks to override individual TSP nodes.
///
/// Receives `(surface_id, node, cx)` and returns `Some(El<S>)` to replace the default widget.
pub type BlockSlotFn<S> = Rc<dyn Fn(&str, &SurfaceNode, &Cx) -> Option<El<S>>>;

/// Host callback signature receiving raw PTY input bytes from embedded [`NodeKind::Terminal`] views.
type PtyInputFn<S> = Rc<dyn Fn(&mut S, &mut Act, Vec<u8>)>;

/// Mutable host accessor stored by [`TerminalSurfaces`].
type HostMutFn<S> = Rc<dyn Fn(&mut S) -> &mut TspHostModel>;

/// Caller-supplied visible and accessible strings for [`TerminalSurfaces`].
///
/// `weft-kit` carries no built-in English strings; pass every chrome label and embedded
/// sub-component label set through this struct.
#[derive(Clone, Default)]
pub struct TerminalSurfacesLabels {
    /// Accessible name for the top-level terminal surfaces container.
    pub surface_label: String,
    /// Empty-state heading shown when no surfaces or terminal output are active.
    pub empty_title: String,
    /// Empty-state detail text shown beneath [`Self::empty_title`].
    pub empty_detail: String,
    /// Accessible name for [`Region::Main`].
    pub region_main: String,
    /// Accessible name for [`Region::Dock`].
    pub region_dock: String,
    /// Accessible name for [`Region::Aside`].
    pub region_aside: String,
    /// Accessible name for [`Region::Layer`].
    pub region_layer: String,
    /// Badge text describing [`SurfaceMode::Inline`].
    pub mode_inline: String,
    /// Badge text describing [`SurfaceMode::Screen`].
    pub mode_screen: String,
    /// Badge text describing [`SurfaceMode::Flow`].
    pub mode_flow: String,
    /// Accessible label for close/dismiss controls.
    pub close: String,
    /// Fallback label for submit buttons without text.
    pub submit: String,
    /// Accessible label for expanding collapsed disclosures or tree branches.
    pub expand: String,
    /// Accessible label for collapsing expanded disclosures or tree branches.
    pub collapse: String,
    /// Fallback placeholder for [`NodeKind::Select`] controls.
    pub select_placeholder: String,
    /// Fallback placeholder for [`NodeKind::Combobox`] and [`NodeKind::CommandPalette`] search inputs.
    pub search_placeholder: String,
    /// Accessible name fallback for [`NodeKind::Table`] and `<table>` elements.
    pub table_label: String,
    /// Fallback alt text when an image blob is absent or unresolved.
    pub image_missing: String,
    /// Accessible name fallback for [`NodeKind::Canvas`] nodes.
    pub canvas_label: String,
    /// Accessible name fallback for [`NodeKind::CommandPalette`] overlays.
    pub command_palette_label: String,
    /// Accessible name fallback for [`NodeKind::Dialog`] overlays.
    pub dialog_label: String,
    /// Accessible name fallback for [`NodeKind::Popover`] overlays.
    pub popover_label: String,
    /// Labels forwarded to embedded [`AnsiTerminal`] nodes.
    pub terminal: AnsiTerminalLabels,
    /// Labels forwarded to embedded [`ShellViz`] nodes.
    pub shell_viz: ShellVizLabels,
    /// Labels forwarded to embedded [`Diff`] nodes.
    pub diff: DiffLabels,
}

impl TerminalSurfacesLabels {
    fn mode_label(&self, mode: SurfaceMode) -> &str {
        match mode {
            SurfaceMode::Inline => &self.mode_inline,
            SurfaceMode::Screen => &self.mode_screen,
            SurfaceMode::Flow => &self.mode_flow,
        }
    }

    fn region_label(&self, region: Region) -> &str {
        match region {
            Region::Main => &self.region_main,
            Region::Dock => &self.region_dock,
            Region::Aside => &self.region_aside,
            Region::Layer => &self.region_layer,
        }
    }
}

/// Complete Terminal Surface Protocol v1 host renderer mapping all 77 [`NodeKind`] variants,
/// surface presentation modes, screen regions, and allowlisted `el`/CSS trees onto `weft` widgets.
pub struct TerminalSurfaces<S> {
    key: Key,
    labels: TerminalSurfacesLabels,
    host: Box<TspHostModel>,
    get_mut: HostMutFn<S>,
    surface_filter: Option<String>,
    show_surface_header: bool,
    show_terminal_fallback: bool,
    on_block: Option<BlockSlotFn<S>>,
    on_open_url: Option<OpenUrlFn<S>>,
    on_outbound: Option<OutboundFn<S>>,
    on_image: Option<ImageResolveFn>,
    on_pty_input: Option<PtyInputFn<S>>,
}

impl<S: 'static> TerminalSurfaces<S> {
    /// Creates a [`TerminalSurfaces`] renderer bound to `host` and mutable accessor `get_mut`.
    pub fn new(
        key: impl Into<Key>,
        labels: TerminalSurfacesLabels,
        host: &TspHostModel,
        get_mut: impl Fn(&mut S) -> &mut TspHostModel + 'static,
    ) -> Self {
        Self {
            key: key.into(),
            labels,
            host: Box::new(host.clone()),
            get_mut: Rc::new(get_mut),
            surface_filter: None,
            show_surface_header: true,
            show_terminal_fallback: true,
            on_block: None,
            on_open_url: None,
            on_outbound: None,
            on_image: None,
            on_pty_input: None,
        }
    }

    /// Restricts rendering to a single surface identifier when multiple surfaces are open.
    pub fn surface(mut self, surface_id: impl Into<String>) -> Self {
        self.surface_filter = Some(surface_id.into());
        self
    }

    /// Shows or hides the compact mode/title chrome header above each rendered surface.
    pub fn show_surface_header(mut self, show: bool) -> Self {
        self.show_surface_header = show;
        self
    }

    /// When no TSP surfaces are open, renders the host [`AnsiTerminal`] if enabled (default: `true`).
    pub fn show_terminal_fallback(mut self, show: bool) -> Self {
        self.show_terminal_fallback = show;
        self
    }

    /// Installs a custom host block slot callback invoked before default [`NodeKind`] dispatch.
    pub fn on_block(
        mut self,
        f: impl Fn(&str, &SurfaceNode, &Cx) -> Option<El<S>> + 'static,
    ) -> Self {
        self.on_block = Some(Rc::new(f));
        self
    }

    /// Installs a guarded URL-open handler invoked only for URLs accepted by [`safe_open_url`].
    pub fn on_open_url(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        let cb: OpenUrlFn<S> = Rc::new(move |s, act, raw| {
            if let Some(safe) = safe_open_url(&raw) {
                f(s, act, safe);
            }
        });
        self.on_open_url = Some(cb);
        self
    }

    /// Installs a listener notified whenever a user interaction emits an outbound [`WireEvent`].
    pub fn on_outbound(
        mut self,
        f: impl Fn(&mut S, &mut Act, String, WireEvent) + 'static,
    ) -> Self {
        self.on_outbound = Some(Rc::new(f));
        self
    }

    /// Installs an explicit host image resolver fallback consulted after session [`weft_tsp::BlobStore`].
    pub fn on_image(mut self, f: impl Fn(&str) -> Option<Picture> + 'static) -> Self {
        self.on_image = Some(Rc::new(f));
        self
    }

    /// Installs a handler receiving raw PTY input bytes from embedded [`NodeKind::Terminal`] views.
    pub fn on_pty_input(mut self, f: impl Fn(&mut S, &mut Act, Vec<u8>) + 'static) -> Self {
        self.on_pty_input = Some(Rc::new(f));
        self
    }

    /// Builds the complete [`El<S>`] view tree for all selected surfaces.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let key_root = self.key.as_str().to_string();
        let sheets: Vec<&ScopedStyleSheet> = self.host.parsed_stylesheets();

        let surfaces: Vec<&Surface> = if let Some(ref sid) = self.surface_filter {
            self.host.document.surfaces.get(sid).into_iter().collect()
        } else {
            self.host.document.surfaces.values().collect()
        };

        if surfaces.is_empty() {
            if self.show_terminal_fallback && self.host.terminal.populated_len() > 0 {
                let get_mut = Rc::clone(&self.get_mut);
                let mut term = AnsiTerminal::new(
                    format!("{key_root}:fallback-term"),
                    self.labels.terminal.clone(),
                    &self.host.terminal,
                    move |s| &mut (get_mut)(s).terminal,
                )
                .height(260.0);
                if let Some(ref open) = self.on_open_url {
                    let open = Rc::clone(open);
                    term = term.on_open_link(move |s, act, url| open(s, act, url));
                }
                if let Some(ref pty) = self.on_pty_input {
                    let pty = Rc::clone(pty);
                    term = term.on_pty_input(move |s, act, bytes| pty(s, act, bytes));
                }
                return col()
                    .key(self.key)
                    .role(Role::Region)
                    .label(self.labels.surface_label)
                    .w_full()
                    .child(term.build(cx));
            }
            let empty = EmptyState::new(format!("{key_root}:empty"), self.labels.empty_title)
                .message(self.labels.empty_detail)
                .build(cx);
            return col()
                .key(self.key)
                .role(Role::Region)
                .label(self.labels.surface_label)
                .w_full()
                .child(empty);
        }

        let mut budget = MAX_RENDER_NODES;
        let mut rendered_surfaces = Vec::with_capacity(surfaces.len());

        for surface in surfaces {
            if budget == 0 {
                break;
            }
            let mut ctx = RenderCtx {
                host: &self.host,
                get_mut: Rc::clone(&self.get_mut),
                labels: &self.labels,
                surface,
                sheets: &sheets,
                key_root: format!("{key_root}:s:{}", surface.id),
                on_block: self.on_block.clone(),
                on_open_url: self.on_open_url.clone(),
                on_outbound: self.on_outbound.clone(),
                on_image: self.on_image.clone(),
                on_pty_input: self.on_pty_input.clone(),
                budget: &mut budget,
            };
            rendered_surfaces.push(render_surface(&mut ctx, self.show_surface_header, cx));
        }

        col()
            .key(self.key)
            .role(Role::Region)
            .label(self.labels.surface_label)
            .w_full()
            .gap(t.spacing.s4)
            .children(rendered_surfaces)
    }
}

struct RenderCtx<'a, S> {
    host: &'a TspHostModel,
    get_mut: HostMutFn<S>,
    labels: &'a TerminalSurfacesLabels,
    surface: &'a Surface,
    sheets: &'a [&'a ScopedStyleSheet],
    key_root: String,
    on_block: Option<BlockSlotFn<S>>,
    on_open_url: Option<OpenUrlFn<S>>,
    on_outbound: Option<OutboundFn<S>>,
    on_image: Option<ImageResolveFn>,
    on_pty_input: Option<PtyInputFn<S>>,
    budget: &'a mut usize,
}

impl<S: 'static> RenderCtx<'_, S> {
    fn surface_id(&self) -> &str {
        &self.surface.id
    }

    fn node_key(&self, node_id: &str) -> String {
        format!("{}:n:{node_id}", self.key_root)
    }

    fn emit(&self) -> (HostMutFn<S>, String, Option<OutboundFn<S>>) {
        (
            Rc::clone(&self.get_mut),
            self.surface.id.clone(),
            self.on_outbound.clone(),
        )
    }
}

fn render_surface<S: 'static>(ctx: &mut RenderCtx<'_, S>, show_header: bool, cx: &Cx) -> El<S> {
    let mode = ctx.surface.mode;
    let default_region = ctx.surface.region;
    let roots = ctx.surface.roots.clone();

    let mut main_nodes = Vec::new();
    let mut dock_nodes = Vec::new();
    let mut aside_nodes = Vec::new();
    let mut layer_nodes = Vec::new();

    for root_id in &roots {
        if *ctx.budget == 0 {
            break;
        }
        let region = ctx
            .surface
            .nodes
            .get(root_id)
            .and_then(|n| n.region)
            .unwrap_or(default_region);
        let built = render_node(root_id, None, 1, ctx, cx);
        match region {
            Region::Main => main_nodes.push(built),
            Region::Dock => dock_nodes.push(built),
            Region::Aside => aside_nodes.push(built),
            Region::Layer => layer_nodes.push(built),
        }
    }

    let surface_key = ctx.key_root.clone();
    let surface_title = ctx
        .surface
        .title
        .clone()
        .unwrap_or_else(|| ctx.surface.id.clone());
    let header_el = if show_header {
        Some(render_surface_header(
            &surface_title,
            mode,
            ctx.surface.suspended,
            ctx.labels,
            cx,
        ))
    } else {
        None
    };

    let regions = SurfaceRegions {
        main: main_nodes,
        aside: aside_nodes,
        dock: dock_nodes,
        layer: layer_nodes,
    };

    match mode {
        SurfaceMode::Screen => render_surface_screen(
            &surface_key,
            surface_title,
            header_el,
            regions,
            ctx.labels,
            cx,
        ),
        SurfaceMode::Inline => {
            render_surface_inline(surface_key, surface_title, header_el, regions, cx)
        }
        SurfaceMode::Flow => {
            render_surface_flow(surface_key, surface_title, header_el, regions, cx)
        }
    }
}

struct SurfaceRegions<S> {
    main: Vec<El<S>>,
    aside: Vec<El<S>>,
    dock: Vec<El<S>>,
    layer: Vec<El<S>>,
}

#[inline(never)]
fn render_surface_header<S: 'static>(
    title_str: &str,
    mode: SurfaceMode,
    suspended: bool,
    labels: &TerminalSurfacesLabels,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let mode_badge = labels.mode_label(mode);
    let mut hdr = row()
        .w_full()
        .align(Align::Center)
        .justify(Justify::SpaceBetween)
        .gap(t.spacing.s2)
        .pad_xy(t.spacing.s3, t.spacing.s2)
        .fill(c.sunken)
        .child(
            row()
                .align(Align::Center)
                .gap(t.spacing.s2)
                .child(
                    text(title_str)
                        .font_size(t.text.sm.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong),
                )
                .child(
                    Tag::new(if mode_badge.is_empty() {
                        mode.as_str().to_string()
                    } else {
                        mode_badge.to_string()
                    })
                    .tone(match mode {
                        SurfaceMode::Screen => Tone::Accent,
                        SurfaceMode::Flow => Tone::Success,
                        SurfaceMode::Inline => Tone::Neutral,
                    })
                    .size(TagSize::Small)
                    .build(cx),
                ),
        );
    if suspended {
        hdr = hdr.child(
            Tag::new(labels.close.clone())
                .tone(Tone::Warning)
                .size(TagSize::Small)
                .build(cx),
        );
    }
    hdr
}

/// Stacking order for floating `Region::Layer` overlays inside screen surfaces.
const Z_SURFACE_LAYER: i32 = 10;

fn raised_surface<S>(box_el: El<S>, border: weft::Color, radius: f32, t: &Theme) -> El<S> {
    box_el
        .fill(t.colors.raised)
        .border(1.0, border)
        .radius(radius)
}

#[inline(never)]
fn render_surface_screen<S: 'static>(
    surface_key: &str,
    surface_title: String,
    header_el: Option<El<S>>,
    regions: SurfaceRegions<S>,
    labels: &TerminalSurfacesLabels,
    cx: &Cx,
) -> El<S> {
    let SurfaceRegions {
        main: main_nodes,
        aside: aside_nodes,
        dock: dock_nodes,
        layer: layer_nodes,
    } = regions;
    let t = cx.theme();
    let c = &t.colors;
    let main_col = col()
        .key(format!("{surface_key}:region:main"))
        .role(Role::Main)
        .label(labels.region_label(Region::Main))
        .grow(1.0)
        .gap(t.spacing.s3)
        .pad(t.spacing.s3)
        .children(main_nodes);

    let narrow = cx.size().0 < 760.0;
    let middle = if aside_nodes.is_empty() {
        main_col
    } else if narrow {
        let aside_col = col()
            .key(format!("{surface_key}:region:aside"))
            .role(Role::Complementary)
            .label(labels.region_label(Region::Aside))
            .w_full()
            .gap(t.spacing.s2)
            .pad(t.spacing.s3)
            .fill(c.sunken)
            .children(aside_nodes);
        col()
            .w_full()
            .child(main_col)
            .child(Divider::horizontal().build(cx))
            .child(aside_col)
    } else {
        let aside_col = col()
            .key(format!("{surface_key}:region:aside"))
            .role(Role::Complementary)
            .label(labels.region_label(Region::Aside))
            .w(t.spacing.s8 * 4.0)
            .gap(t.spacing.s2)
            .pad(t.spacing.s3)
            .fill(c.sunken)
            .children(aside_nodes);
        row()
            .w_full()
            .align(Align::Stretch)
            .child(main_col)
            .child(Divider::vertical().build(cx))
            .child(aside_col)
    };

    let mut screen_col = col().w_full();
    if let Some(hdr) = header_el {
        screen_col = screen_col.child(hdr).child(Divider::horizontal().build(cx));
    }
    screen_col = screen_col.child(middle);

    let has_dock = !dock_nodes.is_empty();
    if has_dock {
        let dock_strip = row()
            .key(format!("{surface_key}:region:dock"))
            .role(Role::ContentInfo)
            .label(labels.region_label(Region::Dock))
            .w_full()
            .align(Align::Center)
            .gap(t.spacing.s2)
            .pad_xy(t.spacing.s3, t.spacing.s2)
            .fill(c.sunken)
            .children(dock_nodes);
        screen_col = screen_col
            .child(Divider::horizontal().build(cx))
            .child(dock_strip);
    }

    let mut frame = raised_surface(
        el().key(surface_key.to_string())
            .role(Role::Region)
            .label(surface_title)
            .w_full(),
        c.line,
        t.radii.medium,
        t,
    )
    .clip()
    .child(screen_col);

    if !layer_nodes.is_empty() {
        let bottom_offset = if has_dock {
            t.spacing.s7 - t.spacing.s1
        } else {
            t.spacing.s3
        };
        let overlay_box = col()
            .key(format!("{surface_key}:region:layer"))
            .role(Role::Dialog)
            .label(labels.region_label(Region::Layer))
            .absolute()
            .bottom(bottom_offset)
            .right(t.spacing.s3)
            .z_index(Z_SURFACE_LAYER)
            .w(t.spacing.s8 * 4.0 + t.spacing.s2)
            .gap(t.spacing.s2)
            .children(layer_nodes);
        frame = frame.child(overlay_box);
    }

    frame
}

#[inline(never)]
fn render_surface_inline<S: 'static>(
    surface_key: String,
    surface_title: String,
    header_el: Option<El<S>>,
    regions: SurfaceRegions<S>,
    cx: &Cx,
) -> El<S> {
    let SurfaceRegions {
        main: main_nodes,
        aside: aside_nodes,
        dock: dock_nodes,
        layer: layer_nodes,
    } = regions;
    let t = cx.theme();
    let c = &t.colors;
    let mut body = col().w_full().gap(t.spacing.s2).pad(t.spacing.s3);
    body = body.children(main_nodes);
    if !aside_nodes.is_empty() {
        body = body
            .child(Divider::horizontal().build(cx))
            .children(aside_nodes);
    }
    if !dock_nodes.is_empty() {
        body = body
            .child(Divider::horizontal().build(cx))
            .child(row().w_full().gap(t.spacing.s2).children(dock_nodes));
    }
    if !layer_nodes.is_empty() {
        body = body.children(layer_nodes);
    }

    let mut card = raised_surface(
        col()
            .key(surface_key)
            .role(Role::Region)
            .label(surface_title)
            .w_full(),
        c.line,
        t.radii.medium,
        t,
    )
    .clip();
    if let Some(hdr) = header_el {
        card = card.child(hdr).child(Divider::horizontal().build(cx));
    }
    card.child(body)
}

#[inline(never)]
fn render_surface_flow<S: 'static>(
    surface_key: String,
    surface_title: String,
    header_el: Option<El<S>>,
    regions: SurfaceRegions<S>,
    cx: &Cx,
) -> El<S> {
    let SurfaceRegions {
        main: main_nodes,
        aside: aside_nodes,
        dock: dock_nodes,
        layer: layer_nodes,
    } = regions;
    let t = cx.theme();
    let c = &t.colors;
    let mut flow = col()
        .key(surface_key)
        .role(Role::Feed)
        .label(surface_title)
        .w_full()
        .gap(t.spacing.s3);
    if let Some(hdr) = header_el {
        flow = flow.child(
            el().w_full()
                .radius(t.radii.small)
                .border(1.0, c.line)
                .clip()
                .child(hdr),
        );
    }
    flow = flow
        .children(main_nodes)
        .children(aside_nodes)
        .children(dock_nodes)
        .children(layer_nodes);
    flow
}

fn render_node<S: 'static>(
    node_id: &str,
    active_form_id: Option<&str>,
    depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    if depth > MAX_RENDER_DEPTH || *ctx.budget == 0 {
        return el().w(0.0).h(0.0);
    }
    let Some(node) = ctx.surface.nodes.get(node_id) else {
        return el().w(0.0).h(0.0);
    };
    *ctx.budget -= 1;

    // 1. Optional host custom block slot override.
    if let Some(ref block_cb) = ctx.on_block
        && let Some(custom) = block_cb(ctx.surface_id(), node, cx)
    {
        return custom;
    }

    // 2. Allowlisted `el` / HTML subset delegation when `props["el"]` or `props["html"]` is set.
    if let Some(el_tree) = parse_node_el(node) {
        let mut el_ctx = ElRenderCtx {
            host: ctx.host,
            get_mut: Rc::clone(&ctx.get_mut),
            surface_id: ctx.surface_id().to_string(),
            host_node_id: node.id.clone(),
            key_prefix: ctx.node_key(&node.id),
            sheets: ctx.sheets.to_vec(),
            on_open_url: ctx.on_open_url.clone(),
            on_outbound: ctx.on_outbound.clone(),
            on_image: ctx.on_image.clone(),
            image_missing_label: ctx.labels.image_missing.clone(),
            submit_label: ctx.labels.submit.clone(),
            table_label: ctx.labels.table_label.clone(),
            budget: *ctx.budget,
        };
        let rendered = render_el_tree(&el_tree, &mut el_ctx, cx);
        *ctx.budget = el_ctx.budget;
        return rendered;
    }

    let t = cx.theme();
    let classes = prop_classes(node);
    let inline_style = prop_str(node, "style");
    let css = resolve_el_css(
        node.kind.as_str(),
        Some(node.id.as_str()),
        &classes,
        inline_style,
        ctx.sheets,
        t,
    );
    if css.display == Some(CssDisplay::None) || prop_bool(node, "hidden") == Some(true) {
        return el().w(0.0).h(0.0);
    }

    let key = ctx.node_key(&node.id);

    // Exhaustive 77-variant match — ZERO `_ =>` wildcard arm!
    // Every arm dispatches to an `#[inline(never)]` helper so recursive debug stack frames stay tiny.
    let built: El<S> = match node.kind {
        NodeKind::Box => render_kind_box(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Row => render_kind_row(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Col => render_kind_col(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Stack => render_kind_stack(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Grid => render_kind_grid(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Wrap => render_kind_wrap(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Split => render_kind_split(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Scroll => render_kind_scroll(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Card => render_kind_card(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Panel => render_kind_panel(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Section => render_kind_section(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Spacer => render_kind_spacer(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Divider => render_kind_divider(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Collapsible => {
            render_kind_collapsible(node, key, &css, active_form_id, depth, ctx, cx)
        }
        NodeKind::Text => render_kind_text(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Heading => render_kind_heading(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Paragraph => {
            render_kind_paragraph(node, key, &css, active_form_id, depth, ctx, cx)
        }
        NodeKind::Span => render_kind_span(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Label => render_kind_label(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Link => render_kind_link(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Kbd => render_kind_kbd(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Quote => render_kind_quote(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Markdown => render_kind_markdown(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Math => render_kind_math(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::List => render_kind_list(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::ListItem => {
            render_kind_list_item(node, key, &css, active_form_id, depth, ctx, cx)
        }
        NodeKind::Table => render_kind_table(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::TableRow => {
            render_kind_table_row(node, key, &css, active_form_id, depth, ctx, cx)
        }
        NodeKind::TableCell => {
            render_kind_table_cell(node, key, &css, active_form_id, depth, ctx, cx)
        }
        NodeKind::Tree => render_kind_tree(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::TreeItem => {
            render_kind_tree_item(node, key, &css, active_form_id, depth, ctx, cx)
        }
        NodeKind::KeyValue => {
            render_kind_key_value(node, key, &css, active_form_id, depth, ctx, cx)
        }
        NodeKind::Stat => render_kind_stat(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Sparkline => {
            render_kind_sparkline(node, key, &css, active_form_id, depth, ctx, cx)
        }
        NodeKind::BarChart => {
            render_kind_bar_chart(node, key, &css, active_form_id, depth, ctx, cx)
        }
        NodeKind::LineChart => {
            render_kind_line_chart(node, key, &css, active_form_id, depth, ctx, cx)
        }
        NodeKind::Timeline => render_kind_timeline(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Calendar => render_kind_calendar(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Button => render_kind_button(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::IconButton => {
            render_kind_icon_button(node, key, &css, active_form_id, depth, ctx, cx)
        }
        NodeKind::Toggle => render_kind_toggle(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Switch => render_kind_switch(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Checkbox => render_kind_checkbox(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Radio => render_kind_radio(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::RadioGroup => {
            render_kind_radio_group(node, key, &css, active_form_id, depth, ctx, cx)
        }
        NodeKind::Input => render_kind_input(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::TextArea => {
            render_kind_text_area(node, key, &css, active_form_id, depth, ctx, cx)
        }
        NodeKind::Select => render_kind_select(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Combobox => render_kind_combobox(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Slider => render_kind_slider(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Segmented => {
            render_kind_segmented(node, key, &css, active_form_id, depth, ctx, cx)
        }
        NodeKind::Form => render_kind_form(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::FormField => {
            render_kind_form_field(node, key, &css, active_form_id, depth, ctx, cx)
        }
        NodeKind::Tabs => render_kind_tabs(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Tab => render_kind_tab(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Breadcrumb => {
            render_kind_breadcrumb(node, key, &css, active_form_id, depth, ctx, cx)
        }
        NodeKind::Menu => render_kind_menu(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::MenuItem => {
            render_kind_menu_item(node, key, &css, active_form_id, depth, ctx, cx)
        }
        NodeKind::Toolbar => render_kind_toolbar(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::StatusBar => {
            render_kind_status_bar(node, key, &css, active_form_id, depth, ctx, cx)
        }
        NodeKind::CommandPalette => {
            render_kind_command_palette(node, key, &css, active_form_id, depth, ctx, cx)
        }
        NodeKind::Badge => render_kind_badge(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Tag => render_kind_tag(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Banner => render_kind_banner(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Toast => render_kind_toast(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Progress => render_kind_progress(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Spinner => render_kind_spinner(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Dialog => render_kind_dialog(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Popover => render_kind_popover(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Icon => render_kind_icon(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Image => render_kind_image(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Avatar => render_kind_avatar(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Canvas => render_kind_canvas(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Code => render_kind_code(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Diff => render_kind_diff(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::Terminal => render_kind_terminal(node, key, &css, active_form_id, depth, ctx, cx),
        NodeKind::ShellViz => {
            render_kind_shell_viz(node, key, &css, active_form_id, depth, ctx, cx)
        }
    };

    if let Some(flex) = prop_f32(node, "flex").or(css.flex) {
        built.grow(flex.clamp(0.0, 16.0))
    } else {
        built
    }
}

#[inline(never)]
fn render_kind_box<S: 'static>(
    node: &SurfaceNode,
    key: String,
    css: &ResolvedCss,
    active_form_id: Option<&str>,
    depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let kids = render_children(&node.children, active_form_id, depth, ctx, cx);
    let gap = prop_f32(node, "gap").or(css.gap).unwrap_or(t.spacing.s2);
    let mut container = match css.display {
        Some(CssDisplay::FlexRow) | Some(CssDisplay::Inline) => row().gap(gap),
        _ => col().gap(gap),
    };
    if !node.text.is_empty() {
        container = container.child(styled_node_text(&node.text, node, css, t));
    }
    apply_node_box(container.key(key).children(kids), node, css, t)
}

#[inline(never)]
fn render_kind_row<S: 'static>(
    node: &SurfaceNode,
    key: String,
    css: &ResolvedCss,
    active_form_id: Option<&str>,
    depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let kids = render_children(&node.children, active_form_id, depth, ctx, cx);
    let mut r = row()
        .key(key)
        .gap(prop_f32(node, "gap").or(css.gap).unwrap_or(t.spacing.s2))
        .align(parse_align(prop_str(node, "align")).unwrap_or(Align::Center));
    if let Some(j) = parse_justify(prop_str(node, "justify")) {
        r = r.justify(j);
    }
    if !node.text.is_empty() {
        r = r.child(styled_node_text(&node.text, node, css, t));
    }
    apply_node_box(r.children(kids), node, css, t)
}

#[inline(never)]
fn render_kind_col<S: 'static>(
    node: &SurfaceNode,
    key: String,
    css: &ResolvedCss,
    active_form_id: Option<&str>,
    depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let kids = render_children(&node.children, active_form_id, depth, ctx, cx);
    let mut cl = col()
        .key(key)
        .gap(prop_f32(node, "gap").or(css.gap).unwrap_or(t.spacing.s2));
    if let Some(a) = parse_align(prop_str(node, "align")) {
        cl = cl.align(a);
    }
    if let Some(j) = parse_justify(prop_str(node, "justify")) {
        cl = cl.justify(j);
    }
    if !node.text.is_empty() {
        cl = cl.child(styled_node_text(&node.text, node, css, t));
    }
    apply_node_box(cl.children(kids), node, css, t)
}

#[inline(never)]
fn render_kind_stack<S: 'static>(
    node: &SurfaceNode,
    key: String,
    css: &ResolvedCss,
    active_form_id: Option<&str>,
    depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let mut stacked = Vec::with_capacity(node.children.len());
    for (idx, cid) in node.children.iter().enumerate() {
        let child_el = render_node(cid, active_form_id, depth + 1, ctx, cx);
        if idx == 0 {
            stacked.push(child_el);
        } else {
            stacked.push(
                el().absolute()
                    .top(0.0)
                    .left(0.0)
                    .z_index(idx as i32)
                    .child(child_el),
            );
        }
    }
    apply_node_box(el().key(key).children(stacked), node, css, t)
}

#[inline(never)]
fn render_kind_grid<S: 'static>(
    node: &SurfaceNode,
    key: String,
    css: &ResolvedCss,
    active_form_id: Option<&str>,
    depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let cols = prop_usize(node, "columns")
        .or_else(|| prop_usize(node, "cols"))
        .unwrap_or(2)
        .clamp(1, 12);
    let tracks = vec![Track::Fr(1.0); cols];
    let kids = render_children(&node.children, active_form_id, depth, ctx, cx);
    apply_node_box(
        el().key(key)
            .w_full()
            .grid(tracks)
            .gap(prop_f32(node, "gap").or(css.gap).unwrap_or(t.spacing.s2))
            .children(kids),
        node,
        css,
        t,
    )
}

#[inline(never)]
fn render_kind_wrap<S: 'static>(
    node: &SurfaceNode,
    key: String,
    css: &ResolvedCss,
    active_form_id: Option<&str>,
    depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let kids = render_children(&node.children, active_form_id, depth, ctx, cx);
    apply_node_box(
        wrap_row()
            .key(key)
            .w_full()
            .gap(prop_f32(node, "gap").or(css.gap).unwrap_or(t.spacing.s2))
            .children(kids),
        node,
        css,
        t,
    )
}

#[inline(never)]
fn render_kind_split<S: 'static>(
    node: &SurfaceNode,
    key: String,
    css: &ResolvedCss,
    active_form_id: Option<&str>,
    depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let vertical = matches!(
        prop_str(node, "orientation").or_else(|| prop_str(node, "axis")),
        Some("vertical" | "col" | "y")
    );
    let ratio = prop_f32(node, "ratio").unwrap_or(0.5).clamp(0.15, 0.85);
    let kids = render_children(&node.children, active_form_id, depth, ctx, cx);
    let mut panes = Vec::new();
    let total = kids.len();
    for (idx, child) in kids.into_iter().enumerate() {
        if idx > 0 {
            panes.push(if vertical {
                Divider::horizontal().build(cx)
            } else {
                Divider::vertical().build(cx)
            });
        }
        let weight = if total == 2 {
            if idx == 0 { ratio } else { 1.0 - ratio }
        } else {
            1.0
        };
        panes.push(el().grow(weight).child(child));
    }
    let container = if vertical {
        col().key(key).w_full().gap(t.spacing.s2).children(panes)
    } else {
        row()
            .key(key)
            .w_full()
            .align(Align::Stretch)
            .gap(t.spacing.s2)
            .children(panes)
    };
    apply_node_box(container, node, css, t)
}

#[inline(never)]
fn render_kind_scroll<S: 'static>(
    node: &SurfaceNode,
    key: String,
    css: &ResolvedCss,
    active_form_id: Option<&str>,
    depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let nid = node.id.clone();
    let kids = render_children(&node.children, active_form_id, depth, ctx, cx);
    let max_h = prop_f32(node, "max_height")
        .or_else(|| prop_f32(node, "height"))
        .unwrap_or(320.0)
        .clamp(48.0, 1200.0);
    let (get_mut, surface_id, on_out) = ctx.emit();
    let scroll_id = nid.clone();
    apply_node_box(
        col()
            .key(key)
            .w_full()
            .max_h(max_h)
            .gap(prop_f32(node, "gap").or(css.gap).unwrap_or(t.spacing.s2))
            .scroll_y()
            .on_scroll_with(move |s, act, st| {
                let offset_y = f64::from(st.offset.y);
                let host = (get_mut)(s);
                host.set_state(&surface_id, &scroll_id, |ns| {
                    ns.scroll_y = Some(offset_y);
                });
                let ev = WireEvent::Scroll {
                    id: scroll_id.clone(),
                    offset_y,
                };
                host.emit_event(&surface_id, ev.clone());
                if let Some(ref cb) = on_out {
                    cb(s, act, surface_id.clone(), ev);
                }
            })
            .children(kids),
        node,
        css,
        t,
    )
}

#[inline(never)]
fn render_kind_card<S: 'static>(
    node: &SurfaceNode,
    key: String,
    css: &ResolvedCss,
    active_form_id: Option<&str>,
    depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let nid = node.id.clone();
    let kids = render_children(&node.children, active_form_id, depth, ctx, cx);
    let style = match prop_str(node, "variant").or_else(|| prop_str(node, "style_kind")) {
        Some("panel" | "outlined" | "flat") => CardStyle::Panel,
        Some("subtle" | "sunken") => CardStyle::Sunken,
        _ => CardStyle::Raised,
    };
    let mut card = Card::new().key(key).style(style).children(kids);
    if let Some(title) = prop_str(node, "title") {
        card = card.header(
            text(title)
                .font_size(t.text.sm.size)
                .weight(t.text.weight.semibold)
                .color(c.text_strong),
        );
    }
    if !node.text.is_empty() {
        card = card.child(styled_node_text(&node.text, node, css, t).wrap(true));
    }
    if let Some(footer) = prop_str(node, "footer") {
        card = card.footer(text(footer).font_size(t.text.xs.size).color(c.text_muted));
    }
    if prop_bool(node, "interactive") == Some(true) || prop_bool(node, "clickable") == Some(true) {
        let (get_mut, surface_id, on_out) = ctx.emit();
        let click_id = nid.clone();
        let card_label = prop_str(node, "title").unwrap_or(&nid).to_string();
        card = card.on_press(card_label, move |s, act| {
            let host = (get_mut)(s);
            let ev = WireEvent::Click {
                id: click_id.clone(),
            };
            host.emit_event(&surface_id, ev.clone());
            if let Some(ref cb) = on_out {
                cb(s, act, surface_id.clone(), ev);
            }
        });
    }
    card.build(cx)
}

#[inline(never)]
fn render_kind_panel<S: 'static>(
    node: &SurfaceNode,
    key: String,
    css: &ResolvedCss,
    active_form_id: Option<&str>,
    depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let nid = node.id.clone();
    let kids = render_children(&node.children, active_form_id, depth, ctx, cx);
    let title = prop_str(node, "title").unwrap_or("");
    let mut panel = col()
        .key(key)
        .role(Role::Region)
        .label(if title.is_empty() {
            nid.clone()
        } else {
            title.to_string()
        })
        .w_full()
        .gap(t.spacing.s2)
        .pad(t.spacing.s3)
        .fill(c.sunken)
        .border(1.0, c.line)
        .radius(t.radii.medium);
    if !title.is_empty() {
        panel = panel
            .child(
                text(title)
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong),
            )
            .child(Divider::horizontal().build(cx));
    }
    if !node.text.is_empty() {
        panel = panel.child(styled_node_text(&node.text, node, css, t).wrap(true));
    }
    apply_node_box(panel.children(kids), node, css, t)
}

#[inline(never)]
fn render_kind_section<S: 'static>(
    node: &SurfaceNode,
    key: String,
    css: &ResolvedCss,
    active_form_id: Option<&str>,
    depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let nid = node.id.clone();
    let kids = render_children(&node.children, active_form_id, depth, ctx, cx);
    let title = prop_str(node, "title").unwrap_or("");
    let mut sec = col()
        .key(key)
        .role(Role::Region)
        .label(if title.is_empty() {
            nid.clone()
        } else {
            title.to_string()
        })
        .w_full()
        .gap(t.spacing.s2);
    if !title.is_empty() {
        sec = sec
            .child(
                text(title)
                    .role(Role::Heading)
                    .font_size(t.text.md.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong),
            )
            .child(Divider::horizontal().build(cx));
    }
    if !node.text.is_empty() {
        sec = sec.child(styled_node_text(&node.text, node, css, t).wrap(true));
    }
    apply_node_box(sec.children(kids), node, css, t)
}

#[inline(never)]
fn render_kind_spacer<S: 'static>(
    node: &SurfaceNode,
    key: String,
    _css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    _ctx: &mut RenderCtx<'_, S>,
    _cx: &Cx,
) -> El<S> {
    if let Some(sz) = prop_f32(node, "size") {
        el().key(key)
            .w(sz.clamp(0.0, 256.0))
            .h(sz.clamp(0.0, 256.0))
    } else {
        el().key(key)
            .grow(prop_f32(node, "flex").unwrap_or(1.0).clamp(0.0, 16.0))
    }
}

#[inline(never)]
fn render_kind_divider<S: 'static>(
    node: &SurfaceNode,
    key: String,
    _css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    _ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let vertical = matches!(
        prop_str(node, "orientation").or_else(|| prop_str(node, "axis")),
        Some("vertical" | "y")
    );
    let mut div = if vertical {
        Divider::vertical()
    } else {
        Divider::horizontal()
    };
    let lbl = prop_str(node, "label").unwrap_or(node.text.as_str());
    if !lbl.is_empty() {
        div = div.label(lbl);
    }
    el().key(key).w_full().child(div.build(cx))
}

#[inline(never)]
fn render_kind_collapsible<S: 'static>(
    node: &SurfaceNode,
    key: String,
    css: &ResolvedCss,
    active_form_id: Option<&str>,
    depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let sid = ctx.surface_id().to_string();
    let nid = node.id.clone();
    let default_open = prop_bool(node, "open")
        .or_else(|| prop_bool(node, "expanded"))
        .unwrap_or(false);
    let expanded = ctx
        .host
        .get_state(&sid, &nid)
        .and_then(|st| st.collapsed.map(|c_val| !c_val))
        .unwrap_or(default_open);
    let title = prop_str(node, "title")
        .or_else(|| prop_str(node, "summary"))
        .filter(|s| !s.is_empty())
        .unwrap_or(if node.text.is_empty() {
            ctx.labels.expand.as_str()
        } else {
            node.text.as_str()
        });
    let (get_mut, surface_id, on_out) = ctx.emit();
    let toggle_id = nid.clone();

    let mut header =
        Disclosure::new(format!("{key}:hdr"), title, expanded).on_press(move |s, act| {
            let next = !expanded;
            let host = (get_mut)(s);
            host.set_state(&surface_id, &toggle_id, |st| {
                st.collapsed = Some(!next);
            });
            let ev = WireEvent::Change {
                id: toggle_id.clone(),
                value: Value::Bool(next),
            };
            host.emit_event(&surface_id, ev.clone());
            if let Some(ref cb) = on_out {
                cb(s, act, surface_id.clone(), ev);
            }
        });
    if let Some(sub) = prop_str(node, "subtitle") {
        header = header.subtitle(sub);
    }

    let mut block = col()
        .key(key)
        .w_full()
        .gap(t.spacing.s2)
        .child(header.build(cx));
    if expanded {
        let kids = render_children(&node.children, active_form_id, depth, ctx, cx);
        block = block.child(
            col()
                .w_full()
                .pad_start(t.spacing.s4)
                .gap(t.spacing.s2)
                .children(kids),
        );
    }
    apply_node_box(block, node, css, t)
}

#[inline(never)]
fn render_kind_text<S: 'static>(
    node: &SurfaceNode,
    key: String,
    css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    _ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let content = prop_str(node, "value").unwrap_or(node.text.as_str());
    styled_node_text(content, node, css, t).key(key)
}

#[inline(never)]
fn render_kind_heading<S: 'static>(
    node: &SurfaceNode,
    key: String,
    css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    _ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let level = prop_usize(node, "level").unwrap_or(2).clamp(1, 6);
    let sz = match level {
        1 => t.text.xl.size,
        2 => t.text.lg.size,
        3 => t.text.md.size,
        _ => t.text.sm.size,
    };
    let content = prop_str(node, "value").unwrap_or(node.text.as_str());
    text(content)
        .key(key)
        .role(Role::Heading)
        .font_size(css.font_size.unwrap_or(sz))
        .weight(t.text.weight.bold)
        .color(css.color.unwrap_or(c.text_strong))
}

#[inline(never)]
fn render_kind_paragraph<S: 'static>(
    node: &SurfaceNode,
    key: String,
    css: &ResolvedCss,
    active_form_id: Option<&str>,
    depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let kids = render_children(&node.children, active_form_id, depth, ctx, cx);
    let mut p = col().key(key).w_full().gap(t.spacing.s1);
    if !node.text.is_empty() {
        p = p.child(styled_node_text(&node.text, node, css, t).wrap(true));
    }
    apply_node_box(p.children(kids), node, css, t)
}

#[inline(never)]
fn render_kind_span<S: 'static>(
    node: &SurfaceNode,
    key: String,
    css: &ResolvedCss,
    active_form_id: Option<&str>,
    depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let kids = render_children(&node.children, active_form_id, depth, ctx, cx);
    let mut sp = row().key(key).align(Align::Center).gap(t.spacing.s1);
    if !node.text.is_empty() {
        sp = sp.child(styled_node_text(&node.text, node, css, t));
    }
    apply_node_box(sp.children(kids), node, css, t)
}

#[inline(never)]
fn render_kind_label<S: 'static>(
    node: &SurfaceNode,
    key: String,
    css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    _ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let content = prop_str(node, "value").unwrap_or(node.text.as_str());
    let mut lbl = text(content)
        .key(key)
        .font_size(css.font_size.unwrap_or(t.text.sm.size))
        .weight(t.text.weight.semibold)
        .color(css.color.unwrap_or(c.text_strong));
    if prop_bool(node, "muted") == Some(true) {
        lbl = lbl.color(c.text_muted);
    }
    lbl
}

#[inline(never)]
fn render_kind_link<S: 'static>(
    node: &SurfaceNode,
    key: String,
    _css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let nid = node.id.clone();
    let raw_href = prop_str(node, "href")
        .or_else(|| prop_str(node, "url"))
        .unwrap_or("");
    let safe_href = safe_open_url(raw_href);
    let label = if !node.text.is_empty() {
        node.text.clone()
    } else if let Some(l) = prop_str(node, "label") {
        l.to_string()
    } else {
        safe_href.clone().unwrap_or_default()
    };
    let (get_mut, surface_id, on_out) = ctx.emit();
    let click_id = nid.clone();
    let on_open = ctx.on_open_url.clone();

    let mut link = Link::new(key, label)
        .external(safe_href.is_some())
        .disabled(safe_href.is_none());
    if let Some(href) = safe_href {
        link = link.on_press(move |s, act| {
            if let Some(ref open) = on_open {
                open(s, act, href.clone());
            }
            let host = (get_mut)(s);
            let ev = WireEvent::Click {
                id: click_id.clone(),
            };
            host.emit_event(&surface_id, ev.clone());
            if let Some(ref cb) = on_out {
                cb(s, act, surface_id.clone(), ev);
            }
        });
    }
    link.build(cx)
}

#[inline(never)]
fn render_kind_kbd<S: 'static>(
    node: &SurfaceNode,
    key: String,
    _css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    _ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let keys = prop_string_list(node, "keys").unwrap_or_else(|| {
        let raw = prop_str(node, "shortcut").unwrap_or(node.text.as_str());
        raw.split('+')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect()
    });
    el().key(key).child(Kbd::new(keys).build(cx))
}

#[inline(never)]
fn render_kind_quote<S: 'static>(
    node: &SurfaceNode,
    key: String,
    _css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    _ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let body = prop_str(node, "quote").unwrap_or(node.text.as_str());
    let mut q = BlockQuote::new(key, body);
    if let Some(author) = prop_str(node, "author") {
        q = q.author(author);
    }
    if let Some(src) = prop_str(node, "source") {
        q = q.source(src);
    }
    q.build(cx)
}

#[inline(never)]
fn render_kind_markdown<S: 'static>(
    node: &SurfaceNode,
    key: String,
    css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let src = prop_str(node, "source")
        .or_else(|| prop_str(node, "markdown"))
        .unwrap_or(node.text.as_str());
    let mut md: Markdown<S> = Markdown::new().key(format!("{key}:md"));
    if let Some(ref open) = ctx.on_open_url {
        let open = Rc::clone(open);
        md = md.on_link(move |s, act, url| {
            if let Some(safe) = safe_open_url(url) {
                open(s, act, safe);
            }
        });
    }
    let host_clone = ctx.host.clone();
    let img_cb = ctx.on_image.clone();
    md = md.on_image(move |spec| {
        host_clone
            .resolve_blob_picture(spec)
            .or_else(|| img_cb.as_ref().and_then(|f| f(spec)))
    });
    md.set(src);
    apply_node_box(el().key(key).w_full().child(md.view(cx)), node, css, t)
}

#[inline(never)]
fn render_kind_math<S: 'static>(
    node: &SurfaceNode,
    key: String,
    css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    _ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let expr = prop_str(node, "tex")
        .or_else(|| prop_str(node, "expr"))
        .unwrap_or(node.text.as_str())
        .trim();
    let display = prop_bool(node, "display").unwrap_or(true);
    let wrapped = if expr.starts_with('$') {
        expr.to_string()
    } else if display {
        format!("$$\n{expr}\n$$")
    } else {
        format!("${expr}$")
    };
    let mut md: Markdown<S> = Markdown::new().key(format!("{key}:math"));
    md.set(&wrapped);
    apply_node_box(
        el().key(key)
            .pad_xy(t.spacing.s2, t.spacing.s1)
            .child(md.view(cx)),
        node,
        css,
        t,
    )
}

#[inline(never)]
fn render_kind_list<S: 'static>(
    node: &SurfaceNode,
    key: String,
    css: &ResolvedCss,
    active_form_id: Option<&str>,
    depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let ordered = prop_bool(node, "ordered").unwrap_or(false);
    let mut rows = Vec::new();
    if !node.children.is_empty() {
        for (idx, cid) in node.children.iter().enumerate() {
            let marker = if ordered {
                format!("{}.", idx + 1)
            } else {
                "•".to_string()
            };
            let item = render_node(cid, active_form_id, depth + 1, ctx, cx);
            rows.push(
                row()
                    .w_full()
                    .gap(t.spacing.s2)
                    .align(Align::Start)
                    .child(text(marker).font_size(t.text.sm.size).color(c.text_muted))
                    .child(el().grow(1.0).child(item)),
            );
        }
    } else if let Some(items) = prop_string_list(node, "items") {
        for (idx, item) in items.into_iter().enumerate() {
            let marker = if ordered {
                format!("{}.", idx + 1)
            } else {
                "•".to_string()
            };
            rows.push(
                row()
                    .role(Role::ListItem)
                    .w_full()
                    .gap(t.spacing.s2)
                    .child(text(marker).font_size(t.text.sm.size).color(c.text_muted))
                    .child(
                        text(item)
                            .font_size(t.text.sm.size)
                            .color(c.text_body)
                            .wrap(true),
                    ),
            );
        }
    }
    apply_node_box(
        col()
            .key(key)
            .role(Role::List)
            .w_full()
            .gap(prop_f32(node, "gap").unwrap_or(t.spacing.s1))
            .children(rows),
        node,
        css,
        t,
    )
}

#[inline(never)]
fn render_kind_list_item<S: 'static>(
    node: &SurfaceNode,
    key: String,
    css: &ResolvedCss,
    active_form_id: Option<&str>,
    depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let sid = ctx.surface_id().to_string();
    let nid = node.id.clone();
    let kids = render_children(&node.children, active_form_id, depth, ctx, cx);
    let selected = ctx
        .host
        .get_state(&sid, &nid)
        .and_then(|st| st.bool_value)
        .or_else(|| prop_bool(node, "selected"))
        .unwrap_or(false);
    let mut item = col()
        .key(key)
        .role(Role::ListItem)
        .w_full()
        .gap(t.spacing.s1)
        .pad_xy(t.spacing.s2, t.spacing.s1)
        .radius(t.radii.small);
    if selected {
        item = item.fill(tone_tint(t, Tone::Accent));
    }
    if let Some(title) = prop_str(node, "title") {
        item = item.child(
            text(title)
                .font_size(t.text.sm.size)
                .weight(t.text.weight.semibold)
                .color(c.text_strong),
        );
    }
    if !node.text.is_empty() {
        item = item.child(styled_node_text(&node.text, node, css, t).wrap(true));
    }
    if let Some(sub) = prop_str(node, "subtitle") {
        item = item.child(text(sub).font_size(t.text.xs.size).color(c.text_muted));
    }
    item = item.children(kids);
    if prop_bool(node, "interactive") == Some(true) || prop_bool(node, "selectable") == Some(true) {
        let (get_mut, surface_id, on_out) = ctx.emit();
        let click_id = nid.clone();
        item = item
            .cursor(Cursor::Pointer)
            .hover_fill(hover_surface(t, c.raised))
            .on_press_with(move |s, act| {
                let host = (get_mut)(s);
                let ev = WireEvent::Click {
                    id: click_id.clone(),
                };
                host.emit_event(&surface_id, ev.clone());
                if let Some(ref cb) = on_out {
                    cb(s, act, surface_id.clone(), ev);
                }
            });
    }
    apply_node_box(item, node, css, t)
}

#[inline(never)]
fn render_kind_table<S: 'static>(
    node: &SurfaceNode,
    key: String,
    css: &ResolvedCss,
    active_form_id: Option<&str>,
    depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    render_table_node(node, &key, active_form_id, depth, css, ctx, cx)
}

#[inline(never)]
fn render_kind_table_row<S: 'static>(
    node: &SurfaceNode,
    key: String,
    css: &ResolvedCss,
    active_form_id: Option<&str>,
    depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let nid = node.id.clone();
    let mut cells = Vec::new();
    if !node.children.is_empty() {
        for cid in &node.children {
            cells.push(
                el().grow(1.0)
                    .child(render_node(cid, active_form_id, depth + 1, ctx, cx)),
            );
        }
    } else if let Some(arr) = node.props.get("cells").and_then(Value::as_array) {
        for cell_val in arr {
            cells.push(
                el().role(Role::Cell)
                    .grow(1.0)
                    .pad_xy(t.spacing.s2, t.spacing.s1)
                    .child(
                        text(json_scalar_string(cell_val))
                            .font_size(t.text.sm.size)
                            .color(c.text_body),
                    ),
            );
        }
    }
    let (get_mut, surface_id, on_out) = ctx.emit();
    let row_id = nid.clone();
    let mut r = row()
        .key(key)
        .role(Role::Row)
        .w_full()
        .align(Align::Center)
        .gap(t.spacing.s2)
        .pad_xy(t.spacing.s2, t.spacing.s1)
        .border(1.0, c.line)
        .children(cells);
    if prop_bool(node, "selectable") == Some(true) {
        r = r
            .cursor(Cursor::Pointer)
            .hover_fill(hover_surface(t, c.raised))
            .on_press_with(move |s, act| {
                let host = (get_mut)(s);
                let ev = WireEvent::Click { id: row_id.clone() };
                host.emit_event(&surface_id, ev.clone());
                if let Some(ref cb) = on_out {
                    cb(s, act, surface_id.clone(), ev);
                }
            });
    }
    apply_node_box(r, node, css, t)
}

#[inline(never)]
fn render_kind_table_cell<S: 'static>(
    node: &SurfaceNode,
    key: String,
    css: &ResolvedCss,
    active_form_id: Option<&str>,
    depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let kids = render_children(&node.children, active_form_id, depth, ctx, cx);
    let is_header = prop_bool(node, "header").unwrap_or(false);
    let role = if is_header {
        Role::ColumnHeader
    } else {
        Role::Cell
    };
    let mut cell = col()
        .key(key)
        .role(role)
        .pad_xy(t.spacing.s2, t.spacing.s1)
        .gap(t.spacing.s1);
    if let Some(badge) = prop_str(node, "badge") {
        cell = cell.child(
            Tag::new(badge)
                .tone(parse_tone(prop_str(node, "tone")))
                .size(TagSize::Small)
                .build(cx),
        );
    } else if !node.text.is_empty() {
        let mut txt = text(&node.text)
            .font_size(t.text.sm.size)
            .color(if is_header {
                c.text_strong
            } else {
                c.text_body
            });
        if is_header {
            txt = txt.weight(t.text.weight.semibold);
        }
        if prop_bool(node, "mono") == Some(true) {
            txt = txt.family(Family::Mono);
        }
        cell = cell.child(txt);
    }
    apply_node_box(cell.children(kids), node, css, t)
}

#[inline(never)]
fn render_kind_tree<S: 'static>(
    node: &SurfaceNode,
    key: String,
    css: &ResolvedCss,
    active_form_id: Option<&str>,
    depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let nid = node.id.clone();
    let kids = render_children(&node.children, active_form_id, depth, ctx, cx);
    let label = prop_str(node, "label").unwrap_or(&nid);
    apply_node_box(
        col()
            .key(key)
            .role(Role::Tree)
            .label(label)
            .w_full()
            .gap(t.spacing.s1)
            .children(kids),
        node,
        css,
        t,
    )
}

#[inline(never)]
fn render_kind_tree_item<S: 'static>(
    node: &SurfaceNode,
    key: String,
    _css: &ResolvedCss,
    active_form_id: Option<&str>,
    depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let sid = ctx.surface_id().to_string();
    let nid = node.id.clone();
    let has_children = !node.children.is_empty();
    let default_open = prop_bool(node, "expanded")
        .or_else(|| prop_bool(node, "open"))
        .unwrap_or(true);
    let expanded = ctx
        .host
        .get_state(&sid, &nid)
        .and_then(|st| st.collapsed.map(|c_val| !c_val))
        .unwrap_or(default_open);
    let label =
        prop_str(node, "label")
            .filter(|s| !s.is_empty())
            .unwrap_or(if node.text.is_empty() {
                nid.as_str()
            } else {
                node.text.as_str()
            });
    let (get_mut, surface_id, on_out) = ctx.emit();
    let item_id = nid.clone();

    let chevron = if has_children {
        if expanded {
            Builtin::ChevronDown
        } else {
            Builtin::ChevronRight
        }
    } else {
        Builtin::File
    };

    let hdr = row()
        .key(format!("{key}:row"))
        .role(Role::TreeItem)
        .label(label)
        .w_full()
        .align(Align::Center)
        .gap(t.spacing.s1)
        .pad_xy(t.spacing.s2, t.spacing.s1)
        .radius(t.radii.small)
        .cursor(Cursor::Pointer)
        .hover_fill(hover_surface(t, c.raised))
        .on_press_with(move |s, act| {
            let host = (get_mut)(s);
            let ev = if has_children {
                let next = !expanded;
                host.set_state(&surface_id, &item_id, |st| {
                    st.collapsed = Some(!next);
                });
                WireEvent::Change {
                    id: item_id.clone(),
                    value: Value::Bool(next),
                }
            } else {
                WireEvent::Click {
                    id: item_id.clone(),
                }
            };
            host.emit_event(&surface_id, ev.clone());
            if let Some(ref cb) = on_out {
                cb(s, act, surface_id.clone(), ev);
            }
        })
        .child(icon(chevron).size(14.0).color(c.text_muted).el())
        .child(text(label).font_size(t.text.sm.size).color(c.text_body));

    let mut item_col = col().key(key).w_full().gap(t.spacing.s1).child(hdr);
    if has_children && expanded {
        let kids = render_children(&node.children, active_form_id, depth, ctx, cx);
        item_col = item_col.child(
            col()
                .w_full()
                .pad_start(t.spacing.s4)
                .gap(t.spacing.s1)
                .children(kids),
        );
    }
    item_col
}

#[inline(never)]
fn render_kind_key_value<S: 'static>(
    node: &SurfaceNode,
    key: String,
    _css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    _ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let nid = node.id.clone();
    let mut rows = Vec::new();
    if let Some(arr) = node.props.get("entries").and_then(Value::as_array) {
        for entry in arr {
            if let Some(obj) = entry.as_object() {
                let k = obj
                    .get("key")
                    .or_else(|| obj.get("label"))
                    .map(json_scalar_string)
                    .unwrap_or_default();
                let v = obj.get("value").map(json_scalar_string).unwrap_or_default();
                let mut dr = DescriptionRow::new(k, v);
                if obj.get("mono").and_then(Value::as_bool) == Some(true) {
                    dr = dr.mono(true);
                }
                if let Some(tone_s) = obj.get("tone").and_then(Value::as_str) {
                    dr = dr.badge(parse_tone(Some(tone_s)));
                }
                rows.push(dr);
            }
        }
    } else {
        let k = prop_str(node, "key")
            .or_else(|| prop_str(node, "label"))
            .unwrap_or(&nid);
        let v = prop_str(node, "value").unwrap_or(node.text.as_str());
        let mut dr = DescriptionRow::new(k, v);
        if prop_bool(node, "mono") == Some(true) {
            dr = dr.mono(true);
        }
        if let Some(tone_s) = prop_str(node, "tone") {
            dr = dr.badge(parse_tone(Some(tone_s)));
        }
        rows.push(dr);
    }
    DescriptionList::new(rows).key(key).build(cx)
}

#[inline(never)]
fn render_kind_stat<S: 'static>(
    node: &SurfaceNode,
    key: String,
    _css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    _ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let nid = node.id.clone();
    let label = prop_str(node, "label")
        .or_else(|| prop_str(node, "title"))
        .unwrap_or(&nid);
    let value = prop_str(node, "value")
        .map(str::to_string)
        .or_else(|| node.props.get("value").map(json_scalar_string))
        .unwrap_or_else(|| node.text.clone());
    let mut stat = StatCard::new(label, value);
    if let Some(delta) = prop_str(node, "delta") {
        stat = stat.delta(delta, parse_tone(prop_str(node, "tone")));
    }
    if let Some(cap) = prop_str(node, "caption") {
        stat = stat.caption(cap);
    }
    if let Some(vals) = prop_f64_list(node, "sparkline") {
        stat = stat.sparkline(vals, parse_tone(prop_str(node, "tone")));
    }
    el().key(key).w_full().child(stat.build(cx))
}

#[inline(never)]
fn render_kind_sparkline<S: 'static>(
    node: &SurfaceNode,
    key: String,
    _css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    _ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let nid = node.id.clone();
    let label = prop_str(node, "label").unwrap_or(&nid);
    let values = prop_f64_list(node, "values")
        .or_else(|| prop_f64_list(node, "data"))
        .unwrap_or_default();
    let w = prop_f32(node, "width").unwrap_or(140.0).clamp(40.0, 640.0);
    let h = prop_f32(node, "height").unwrap_or(32.0).clamp(16.0, 200.0);
    Sparkline::new(key, label, values)
        .size(w, h)
        .tone(parse_tone(prop_str(node, "tone")))
        .build(cx)
}

#[inline(never)]
fn render_kind_bar_chart<S: 'static>(
    node: &SurfaceNode,
    key: String,
    _css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let nid = node.id.clone();
    let label = prop_str(node, "label")
        .or_else(|| prop_str(node, "title"))
        .unwrap_or(&nid);
    let mut points = Vec::new();
    if let Some(arr) = node
        .props
        .get("points")
        .or_else(|| node.props.get("data"))
        .and_then(Value::as_array)
    {
        for (idx, item) in arr.iter().enumerate() {
            if let Some(obj) = item.as_object() {
                let lbl = obj
                    .get("label")
                    .or_else(|| obj.get("name"))
                    .map(json_scalar_string)
                    .unwrap_or_else(|| idx.to_string());
                let val = obj.get("value").and_then(Value::as_f64).unwrap_or(0.0);
                points.push(BarPoint::new(lbl, val));
            } else if let Some(val) = item.as_f64() {
                points.push(BarPoint::new(idx.to_string(), val));
            }
        }
    }
    let (get_mut, surface_id, on_out) = ctx.emit();
    let chart_id = nid.clone();
    let mut chart = BarChart::new(key, label, points)
        .height(prop_f32(node, "height").unwrap_or(160.0).clamp(64.0, 480.0))
        .tone(parse_tone(prop_str(node, "tone")))
        .show_values(prop_bool(node, "show_values").unwrap_or(true))
        .on_select(move |s, act, idx| {
            let host = (get_mut)(s);
            let ev = WireEvent::Change {
                id: chart_id.clone(),
                value: Value::from(idx as u64),
            };
            host.emit_event(&surface_id, ev.clone());
            if let Some(ref cb) = on_out {
                cb(s, act, surface_id.clone(), ev);
            }
        });
    if let Some(unit) = prop_str(node, "unit") {
        chart = chart.unit(unit);
    }
    chart.build(cx)
}

#[inline(never)]
fn render_kind_line_chart<S: 'static>(
    node: &SurfaceNode,
    key: String,
    _css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    _ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let nid = node.id.clone();
    let label = prop_str(node, "label")
        .or_else(|| prop_str(node, "title"))
        .unwrap_or(&nid);
    let mut series = Vec::new();
    if let Some(arr) = node.props.get("series").and_then(Value::as_array) {
        for (idx, item) in arr.iter().enumerate() {
            if let Some(obj) = item.as_object() {
                let name = obj
                    .get("name")
                    .or_else(|| obj.get("label"))
                    .and_then(Value::as_str)
                    .map(str::to_string)
                    .unwrap_or_else(|| idx.to_string());
                let vals: Vec<f64> = obj
                    .get("values")
                    .or_else(|| obj.get("data"))
                    .and_then(Value::as_array)
                    .map(|a| a.iter().filter_map(Value::as_f64).collect())
                    .unwrap_or_default();
                let mut ls = LineSeries::new(name, vals);
                if obj.get("area").and_then(Value::as_bool) == Some(true) {
                    ls = ls.area(true);
                }
                if obj.get("dashed").and_then(Value::as_bool) == Some(true) {
                    ls = ls.dashed(true);
                }
                series.push(ls);
            }
        }
    } else if let Some(vals) = prop_f64_list(node, "values") {
        series.push(LineSeries::new(label, vals));
    }
    let mut lc = LineChart::new(key, label, series)
        .height(prop_f32(node, "height").unwrap_or(180.0).clamp(64.0, 480.0));
    if let Some(x_labels) = prop_string_list(node, "x_labels") {
        lc = lc.x_labels(x_labels);
    }
    lc.build(cx)
}

#[inline(never)]
fn render_kind_timeline<S: 'static>(
    node: &SurfaceNode,
    key: String,
    _css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let mut items = Vec::new();
    if let Some(arr) = node.props.get("items").and_then(Value::as_array) {
        for item in arr {
            if let Some(obj) = item.as_object() {
                let title = obj
                    .get("title")
                    .or_else(|| obj.get("label"))
                    .map(json_scalar_string)
                    .unwrap_or_default();
                let mut ti = TimelineItem::new(title)
                    .tone(parse_tone(obj.get("tone").and_then(Value::as_str)));
                if let Some(detail) = obj.get("detail").and_then(Value::as_str) {
                    ti = ti.detail(detail);
                }
                if let Some(time) = obj.get("time").and_then(Value::as_str) {
                    ti = ti.time(time);
                }
                items.push(ti);
            }
        }
    } else {
        for cid in &node.children {
            if let Some(cn) = ctx.surface.nodes.get(cid) {
                let title = prop_str(cn, "title").unwrap_or(cn.text.as_str());
                let mut ti = TimelineItem::new(title).tone(parse_tone(prop_str(cn, "tone")));
                if let Some(time) = prop_str(cn, "time") {
                    ti = ti.time(time);
                }
                if let Some(detail) = prop_str(cn, "detail") {
                    ti = ti.detail(detail);
                }
                items.push(ti);
            }
        }
    }
    Timeline::new(items).key(key).build(cx)
}

#[inline(never)]
fn render_kind_calendar<S: 'static>(
    node: &SurfaceNode,
    key: String,
    _css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let sid = ctx.surface_id().to_string();
    let nid = node.id.clone();
    let title = prop_str(node, "title")
        .or_else(|| prop_str(node, "month"))
        .unwrap_or(node.text.as_str());
    let days = prop_usize(node, "days").unwrap_or(31).clamp(1, 31);
    let selected_day = ctx
        .host
        .get_state(&sid, &nid)
        .and_then(|st| st.selected.clone())
        .or_else(|| prop_str(node, "selected").map(str::to_string));

    let mut day_cells = Vec::with_capacity(days);
    for day in 1..=days {
        let d_str = day.to_string();
        let is_sel = selected_day.as_deref() == Some(d_str.as_str());
        let (get_mut, surface_id, on_out) = ctx.emit();
        let cal_id = nid.clone();
        let d_val = d_str.clone();
        let cell = Button::new(format!("{key}:d:{day}"), d_str)
            .variant(if is_sel {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Ghost
            })
            .size(ButtonSize::Small)
            .on_press(move |s, act| {
                let host = (get_mut)(s);
                host.set_state(&surface_id, &cal_id, |st| {
                    st.selected = Some(d_val.clone());
                });
                let ev = WireEvent::Change {
                    id: cal_id.clone(),
                    value: Value::String(d_val.clone()),
                };
                host.emit_event(&surface_id, ev.clone());
                if let Some(ref cb) = on_out {
                    cb(s, act, surface_id.clone(), ev);
                }
            })
            .build(cx);
        day_cells.push(cell);
    }

    let mut cal_col = col()
        .key(key)
        .role(Role::Grid)
        .label(if title.is_empty() {
            nid.clone()
        } else {
            title.to_string()
        })
        .w_full()
        .gap(t.spacing.s2)
        .pad(t.spacing.s2)
        .fill(c.sunken)
        .border(1.0, c.line)
        .radius(t.radii.small);
    if !title.is_empty() {
        cal_col = cal_col.child(
            text(title)
                .font_size(t.text.sm.size)
                .weight(t.text.weight.semibold)
                .color(c.text_strong),
        );
    }
    cal_col.child(
        el().w_full()
            .grid(vec![Track::Fr(1.0); 7])
            .gap(t.spacing.s1)
            .children(day_cells),
    )
}

#[inline(never)]
fn render_kind_button<S: 'static>(
    node: &SurfaceNode,
    key: String,
    _css: &ResolvedCss,
    active_form_id: Option<&str>,
    _depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let nid = node.id.clone();
    let label =
        prop_str(node, "label")
            .filter(|s| !s.is_empty())
            .unwrap_or(if node.text.is_empty() {
                ctx.labels.submit.as_str()
            } else {
                node.text.as_str()
            });
    let is_submit =
        prop_str(node, "type") == Some("submit") || prop_bool(node, "submit") == Some(true);
    let is_danger = matches!(prop_str(node, "variant"), Some("danger" | "destructive"));
    let variant = match prop_str(node, "variant") {
        Some("primary" | "danger" | "destructive") => ButtonVariant::Primary,
        Some("ghost") => ButtonVariant::Ghost,
        Some("outline") => ButtonVariant::Outline,
        Some("secondary") => ButtonVariant::Secondary,
        _ => {
            if is_submit {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Secondary
            }
        }
    };
    let size = match prop_str(node, "size") {
        Some("sm" | "small") => ButtonSize::Small,
        Some("lg" | "large") => ButtonSize::Large,
        _ => ButtonSize::Medium,
    };
    let disabled = prop_bool(node, "disabled").unwrap_or(false);
    let (get_mut, surface_id, on_out) = ctx.emit();
    let btn_id = nid.clone();
    let form_owner = active_form_id.map(str::to_string);

    Button::new(key, label)
        .variant(variant)
        .danger(is_danger)
        .size(size)
        .disabled(disabled)
        .on_press(move |s, act| {
            let host = (get_mut)(s);
            let ev = if is_submit && let Some(ref fid) = form_owner {
                let bundled = host.collect_form_values(&surface_id, fid);
                WireEvent::Submit {
                    id: fid.clone(),
                    value: Some(bundled),
                }
            } else {
                WireEvent::Click { id: btn_id.clone() }
            };
            host.emit_event(&surface_id, ev.clone());
            if let Some(ref cb) = on_out {
                cb(s, act, surface_id.clone(), ev);
            }
        })
        .build(cx)
}

#[inline(never)]
fn render_kind_icon_button<S: 'static>(
    node: &SurfaceNode,
    key: String,
    _css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let nid = node.id.clone();
    let icon_name = prop_str(node, "icon").unwrap_or(node.text.as_str());
    let glyph = Builtin::from_name(icon_name).unwrap_or(Builtin::Settings);
    let label = prop_str(node, "label")
        .or_else(|| prop_str(node, "aria_label"))
        .filter(|s| !s.is_empty())
        .unwrap_or(icon_name);
    let disabled = prop_bool(node, "disabled").unwrap_or(false);
    let (get_mut, surface_id, on_out) = ctx.emit();
    let btn_id = nid.clone();

    IconButton::new(key, label, glyph)
        .disabled(disabled)
        .on_press(move |s, act| {
            let host = (get_mut)(s);
            let ev = WireEvent::Click { id: btn_id.clone() };
            host.emit_event(&surface_id, ev.clone());
            if let Some(ref cb) = on_out {
                cb(s, act, surface_id.clone(), ev);
            }
        })
        .build(cx)
}

#[inline(never)]
fn render_kind_toggle<S: 'static>(
    node: &SurfaceNode,
    key: String,
    _css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let sid = ctx.surface_id().to_string();
    let nid = node.id.clone();
    let initial = prop_bool(node, "pressed")
        .or_else(|| prop_bool(node, "checked"))
        .or_else(|| prop_bool(node, "value"))
        .unwrap_or(false);
    let pressed = ctx
        .host
        .get_state(&sid, &nid)
        .and_then(|st| st.bool_value)
        .unwrap_or(initial);
    let label =
        prop_str(node, "label")
            .filter(|s| !s.is_empty())
            .unwrap_or(if node.text.is_empty() {
                nid.as_str()
            } else {
                node.text.as_str()
            });
    let disabled = prop_bool(node, "disabled").unwrap_or(false);
    let (get_mut, surface_id, on_out) = ctx.emit();
    let toggle_id = nid.clone();

    Toggle::new(key, label, pressed)
        .disabled(disabled)
        .on_change(move |s, act, on| {
            let host = (get_mut)(s);
            host.set_state(&surface_id, &toggle_id, |st| {
                st.bool_value = Some(on);
            });
            let ev = WireEvent::Change {
                id: toggle_id.clone(),
                value: Value::Bool(on),
            };
            host.emit_event(&surface_id, ev.clone());
            if let Some(ref cb) = on_out {
                cb(s, act, surface_id.clone(), ev);
            }
        })
        .build(cx)
}

#[inline(never)]
fn render_kind_switch<S: 'static>(
    node: &SurfaceNode,
    key: String,
    _css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let sid = ctx.surface_id().to_string();
    let nid = node.id.clone();
    let initial = prop_bool(node, "checked")
        .or_else(|| prop_bool(node, "on"))
        .or_else(|| prop_bool(node, "value"))
        .unwrap_or(false);
    let on = ctx
        .host
        .get_state(&sid, &nid)
        .and_then(|st| st.bool_value)
        .unwrap_or(initial);
    let label =
        prop_str(node, "label")
            .filter(|s| !s.is_empty())
            .unwrap_or(if node.text.is_empty() {
                nid.as_str()
            } else {
                node.text.as_str()
            });
    let disabled = prop_bool(node, "disabled").unwrap_or(false);
    let (get_mut, surface_id, on_out) = ctx.emit();
    let sw_id = nid.clone();

    Switch::new(key, label)
        .on(on)
        .disabled(disabled)
        .on_change(move |s, act, next| {
            let host = (get_mut)(s);
            host.set_state(&surface_id, &sw_id, |st| {
                st.bool_value = Some(next);
            });
            let ev = WireEvent::Change {
                id: sw_id.clone(),
                value: Value::Bool(next),
            };
            host.emit_event(&surface_id, ev.clone());
            if let Some(ref cb) = on_out {
                cb(s, act, surface_id.clone(), ev);
            }
        })
        .build(cx)
}

#[inline(never)]
fn render_kind_checkbox<S: 'static>(
    node: &SurfaceNode,
    key: String,
    _css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let sid = ctx.surface_id().to_string();
    let nid = node.id.clone();
    let initial = prop_bool(node, "checked")
        .or_else(|| prop_bool(node, "value"))
        .unwrap_or(false);
    let checked = ctx
        .host
        .get_state(&sid, &nid)
        .and_then(|st| st.bool_value)
        .unwrap_or(initial);
    let label =
        prop_str(node, "label")
            .filter(|s| !s.is_empty())
            .unwrap_or(if node.text.is_empty() {
                nid.as_str()
            } else {
                node.text.as_str()
            });
    let disabled = prop_bool(node, "disabled").unwrap_or(false);
    let (get_mut, surface_id, on_out) = ctx.emit();
    let cb_id = nid.clone();

    Checkbox::new(key, label)
        .state(if checked { Check::On } else { Check::Off })
        .disabled(disabled)
        .on_change(move |s, act, next| {
            let on = next.is_on();
            let host = (get_mut)(s);
            host.set_state(&surface_id, &cb_id, |st| {
                st.bool_value = Some(on);
            });
            let ev = WireEvent::Change {
                id: cb_id.clone(),
                value: Value::Bool(on),
            };
            host.emit_event(&surface_id, ev.clone());
            if let Some(ref cb) = on_out {
                cb(s, act, surface_id.clone(), ev);
            }
        })
        .build(cx)
}

#[inline(never)]
fn render_kind_radio<S: 'static>(
    node: &SurfaceNode,
    key: String,
    _css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let sid = ctx.surface_id().to_string();
    let nid = node.id.clone();
    let group_key = prop_str(node, "name")
        .map(|g| format!("radio:{g}"))
        .unwrap_or_else(|| nid.clone());
    let radio_val = prop_str(node, "value").unwrap_or(nid.as_str()).to_string();
    let initial = prop_bool(node, "checked").unwrap_or(false);
    let checked = ctx
        .host
        .get_state(&sid, &group_key)
        .and_then(|st| st.selected.as_deref())
        .map_or(initial, |sel| sel == radio_val);
    let label =
        prop_str(node, "label")
            .filter(|s| !s.is_empty())
            .unwrap_or(if node.text.is_empty() {
                radio_val.as_str()
            } else {
                node.text.as_str()
            });
    let disabled = prop_bool(node, "disabled").unwrap_or(false);
    let (get_mut, surface_id, on_out) = ctx.emit();
    let radio_id = nid.clone();

    RadioButton::new(key, label)
        .checked(checked)
        .disabled(disabled)
        .on_change(move |s, act, _| {
            let host = (get_mut)(s);
            host.set_state(&surface_id, &group_key, |st| {
                st.selected = Some(radio_val.clone());
            });
            let ev = WireEvent::Change {
                id: radio_id.clone(),
                value: Value::String(radio_val.clone()),
            };
            host.emit_event(&surface_id, ev.clone());
            if let Some(ref cb) = on_out {
                cb(s, act, surface_id.clone(), ev);
            }
        })
        .build(cx)
}

#[inline(never)]
fn render_kind_radio_group<S: 'static>(
    node: &SurfaceNode,
    key: String,
    _css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let sid = ctx.surface_id().to_string();
    let nid = node.id.clone();
    let options = prop_options(node, ctx.surface);
    let choices: Vec<Choice> = options
        .iter()
        .map(|(_, lbl)| Choice::new(lbl.clone()))
        .collect();
    let current_val = ctx
        .host
        .get_state(&sid, &nid)
        .and_then(|st| st.selected.clone())
        .or_else(|| prop_str(node, "value").map(str::to_string));
    let selected = current_val
        .as_deref()
        .and_then(|v| options.iter().position(|(val, _)| val == v));
    let label = prop_str(node, "label").unwrap_or(&nid);
    let disabled = prop_bool(node, "disabled").unwrap_or(false);
    let (get_mut, surface_id, on_out) = ctx.emit();
    let grp_id = nid.clone();
    let opt_vals: Vec<String> = options.into_iter().map(|(v, _)| v).collect();

    let mut rg = RadioGroup::new(key, label, choices)
        .selected(selected)
        .disabled(disabled)
        .on_select(move |s, act, idx| {
            let val = opt_vals
                .get(idx)
                .cloned()
                .unwrap_or_else(|| idx.to_string());
            let host = (get_mut)(s);
            host.set_state(&surface_id, &grp_id, |st| {
                st.selected = Some(val.clone());
            });
            let ev = WireEvent::Change {
                id: grp_id.clone(),
                value: Value::String(val),
            };
            host.emit_event(&surface_id, ev.clone());
            if let Some(ref cb) = on_out {
                cb(s, act, surface_id.clone(), ev);
            }
        });
    if prop_str(node, "orientation") == Some("horizontal") {
        rg = rg.horizontal();
    }
    rg.build(cx)
}

#[inline(never)]
fn render_kind_input<S: 'static>(
    node: &SurfaceNode,
    key: String,
    _css: &ResolvedCss,
    active_form_id: Option<&str>,
    _depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let sid = ctx.surface_id().to_string();
    let nid = node.id.clone();
    let initial = prop_str(node, "value")
        .map(str::to_string)
        .unwrap_or_else(|| node.text.clone());
    let current = ctx
        .host
        .get_state(&sid, &nid)
        .and_then(|st| st.text_value.clone())
        .unwrap_or(initial);
    let label = prop_str(node, "label")
        .or_else(|| prop_str(node, "name"))
        .unwrap_or(&nid);
    let placeholder = prop_str(node, "placeholder").unwrap_or("");
    let disabled = prop_bool(node, "disabled").unwrap_or(false);
    let password = prop_str(node, "type") == Some("password");

    let (get_mut, surface_id, on_out) = ctx.emit();
    let inp_id = nid.clone();

    let (get_mut_sub, surface_id_sub, on_out_sub) = ctx.emit();
    let inp_id_sub = nid.clone();
    let form_owner = active_form_id.map(str::to_string);

    TextInput::new(key, label, current)
        .placeholder(placeholder)
        .password(password)
        .disabled(disabled)
        .on_change(move |s, act, val| {
            let host = (get_mut)(s);
            host.set_state(&surface_id, &inp_id, |st| {
                st.text_value = Some(val.clone());
            });
            let ev = WireEvent::Change {
                id: inp_id.clone(),
                value: Value::String(val),
            };
            host.emit_event(&surface_id, ev.clone());
            if let Some(ref cb) = on_out {
                cb(s, act, surface_id.clone(), ev);
            }
        })
        .on_submit(move |s, act| {
            let host = (get_mut_sub)(s);
            let (target, payload) = if let Some(ref fid) = form_owner {
                (
                    fid.clone(),
                    Some(host.collect_form_values(&surface_id_sub, fid)),
                )
            } else {
                let v = host
                    .get_state(&surface_id_sub, &inp_id_sub)
                    .and_then(|st| st.text_value.clone())
                    .map(Value::String);
                (inp_id_sub.clone(), v)
            };
            let ev = WireEvent::Submit {
                id: target,
                value: payload,
            };
            host.emit_event(&surface_id_sub, ev.clone());
            if let Some(ref cb) = on_out_sub {
                cb(s, act, surface_id_sub.clone(), ev);
            }
        })
        .build(cx)
}

#[inline(never)]
fn render_kind_text_area<S: 'static>(
    node: &SurfaceNode,
    key: String,
    _css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let sid = ctx.surface_id().to_string();
    let nid = node.id.clone();
    let initial = prop_str(node, "value")
        .map(str::to_string)
        .unwrap_or_else(|| node.text.clone());
    let current = ctx
        .host
        .get_state(&sid, &nid)
        .and_then(|st| st.text_value.clone())
        .unwrap_or(initial);
    let label = prop_str(node, "label")
        .or_else(|| prop_str(node, "name"))
        .unwrap_or(&nid);
    let placeholder = prop_str(node, "placeholder").unwrap_or("");
    let min_h = prop_f32(node, "min_height")
        .or_else(|| prop_usize(node, "rows").map(|r| (r as f32) * 20.0))
        .unwrap_or(84.0)
        .clamp(48.0, 480.0);
    let disabled = prop_bool(node, "disabled").unwrap_or(false);
    let (get_mut, surface_id, on_out) = ctx.emit();
    let ta_id = nid.clone();

    Textarea::new(key, label, current)
        .placeholder(placeholder)
        .min_height(min_h)
        .disabled(disabled)
        .on_change(move |s, act, val| {
            let host = (get_mut)(s);
            host.set_state(&surface_id, &ta_id, |st| {
                st.text_value = Some(val.clone());
            });
            let ev = WireEvent::Change {
                id: ta_id.clone(),
                value: Value::String(val),
            };
            host.emit_event(&surface_id, ev.clone());
            if let Some(ref cb) = on_out {
                cb(s, act, surface_id.clone(), ev);
            }
        })
        .build(cx)
}

#[inline(never)]
fn render_kind_select<S: 'static>(
    node: &SurfaceNode,
    key: String,
    _css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let sid = ctx.surface_id().to_string();
    let nid = node.id.clone();
    let options = prop_options(node, ctx.surface);
    let placeholder =
        prop_str(node, "placeholder").unwrap_or(ctx.labels.select_placeholder.as_str());
    let st = ctx.host.get_state(&sid, &nid);
    let open = st.and_then(|s| s.open).unwrap_or(false);
    let current_val = st
        .and_then(|s| s.selected.clone())
        .or_else(|| prop_str(node, "value").map(str::to_string));
    let selected = current_val
        .as_deref()
        .and_then(|v| options.iter().position(|(val, _)| val == v));

    let get_mut_open = Rc::clone(&ctx.get_mut);
    let sid_open = sid.clone();
    let nid_open = nid.clone();

    let get_mut_choose = Rc::clone(&ctx.get_mut);
    let sid_choose = sid.clone();
    let nid_choose = nid.clone();
    let opt_vals: Vec<String> = options.iter().map(|(v, _)| v.clone()).collect();

    let mut sel = Select::new(key, placeholder)
        .selected(selected)
        .open(open)
        .on_open(move |s, next_open| {
            let host = (get_mut_open)(s);
            host.set_state(&sid_open, &nid_open, |ns| {
                ns.open = Some(next_open);
            });
        })
        .on_choose(move |s, idx| {
            let val = opt_vals
                .get(idx)
                .cloned()
                .unwrap_or_else(|| idx.to_string());
            let host = (get_mut_choose)(s);
            host.set_state(&sid_choose, &nid_choose, |ns| {
                ns.selected = Some(val.clone());
                ns.open = Some(false);
            });
            host.emit_event(
                &sid_choose,
                WireEvent::Change {
                    id: nid_choose.clone(),
                    value: Value::String(val),
                },
            );
        });
    for (_, lbl) in options {
        sel = sel.option(lbl);
    }
    sel.build(cx)
}

#[inline(never)]
fn render_kind_combobox<S: 'static>(
    node: &SurfaceNode,
    key: String,
    _css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let sid = ctx.surface_id().to_string();
    let nid = node.id.clone();
    let options = prop_options(node, ctx.surface);
    let query = ctx
        .host
        .get_state(&sid, &nid)
        .and_then(|st| st.text_value.clone())
        .or_else(|| prop_str(node, "value").map(str::to_string))
        .unwrap_or_default();
    let selected = ctx
        .host
        .get_state(&sid, &nid)
        .and_then(|st| st.selected.clone());
    let label = prop_str(node, "label").unwrap_or(&nid);
    let placeholder =
        prop_str(node, "placeholder").unwrap_or(ctx.labels.search_placeholder.as_str());

    let (get_mut, surface_id, on_out) = ctx.emit();
    let cb_id = nid.clone();

    let input = TextInput::new(format!("{key}:input"), label, query.clone())
        .placeholder(placeholder)
        .on_change(move |s, act, val| {
            let host = (get_mut)(s);
            host.set_state(&surface_id, &cb_id, |st| {
                st.text_value = Some(val.clone());
            });
            let ev = WireEvent::Change {
                id: cb_id.clone(),
                value: Value::String(val),
            };
            host.emit_event(&surface_id, ev.clone());
            if let Some(ref cb) = on_out {
                cb(s, act, surface_id.clone(), ev);
            }
        })
        .build(cx);

    let q_lower = query.to_ascii_lowercase();
    let mut opt_rows = Vec::new();
    for (idx, (val, lbl)) in options.into_iter().enumerate() {
        if !q_lower.is_empty() && !lbl.to_ascii_lowercase().contains(&q_lower) {
            continue;
        }
        let is_sel = selected.as_deref() == Some(val.as_str());
        let (get_mut_o, sid_o, on_out_o) = ctx.emit();
        let cid = nid.clone();
        let v_clone = val.clone();
        let l_clone = lbl.clone();
        let mut opt_el = row()
            .key(format!("{key}:opt:{idx}"))
            .role(Role::Option)
            .label(lbl.clone())
            .w_full()
            .pad_xy(t.spacing.s2, t.spacing.s1)
            .radius(t.radii.small)
            .cursor(Cursor::Pointer)
            .hover_fill(hover_surface(t, c.raised))
            .on_press_with(move |s, act| {
                let host = (get_mut_o)(s);
                host.set_state(&sid_o, &cid, |st| {
                    st.selected = Some(v_clone.clone());
                    st.text_value = Some(l_clone.clone());
                });
                let ev = WireEvent::Change {
                    id: cid.clone(),
                    value: Value::String(v_clone.clone()),
                };
                host.emit_event(&sid_o, ev.clone());
                if let Some(ref cb) = on_out_o {
                    cb(s, act, sid_o.clone(), ev);
                }
            })
            .child(text(lbl).font_size(t.text.sm.size).color(c.text_body));
        if is_sel {
            opt_el = opt_el.fill(tone_tint(t, Tone::Accent));
        }
        opt_rows.push(opt_el);
    }

    let mut box_col = col().key(key).w_full().gap(t.spacing.s1).child(input);
    if !opt_rows.is_empty() {
        box_col = box_col.child(
            col()
                .role(Role::ListBox)
                .label(label)
                .w_full()
                .gap(t.spacing.s1 * 0.5)
                .pad(t.spacing.s1)
                .fill(c.sunken)
                .border(1.0, c.line)
                .radius(t.radii.small)
                .children(opt_rows),
        );
    }
    box_col
}

#[inline(never)]
fn render_kind_slider<S: 'static>(
    node: &SurfaceNode,
    key: String,
    _css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let sid = ctx.surface_id().to_string();
    let nid = node.id.clone();
    let min = prop_f64(node, "min").unwrap_or(0.0);
    let max = prop_f64(node, "max").unwrap_or(100.0).max(min + 1e-6);
    let step = prop_f64(node, "step")
        .unwrap_or((max - min) / 10.0)
        .max(1e-6);
    let initial = prop_f64(node, "value").unwrap_or(min).clamp(min, max);
    let current = ctx
        .host
        .get_state(&sid, &nid)
        .and_then(|st| st.num_value)
        .unwrap_or(initial)
        .clamp(min, max);
    let ratio = ((current - min) / (max - min)).clamp(0.0, 1.0);
    let label = prop_str(node, "label").unwrap_or(&nid);

    let (get_mut_dec, sid_dec, on_out_dec) = ctx.emit();
    let id_dec = nid.clone();
    let dec_val = (current - step).clamp(min, max);

    let (get_mut_inc, sid_inc, on_out_inc) = ctx.emit();
    let id_inc = nid.clone();
    let inc_val = (current + step).clamp(min, max);

    col()
        .key(key.clone())
        .role(Role::Slider)
        .label(label)
        .w_full()
        .gap(t.spacing.s1)
        .child(
            row()
                .w_full()
                .justify(Justify::SpaceBetween)
                .align(Align::Center)
                .child(text(label).font_size(t.text.xs.size).color(c.text_strong))
                .child(
                    text(format!("{current:.1}"))
                        .font_size(t.text.xs.size)
                        .family(Family::Mono)
                        .color(c.text_muted),
                ),
        )
        .child(
            row()
                .w_full()
                .align(Align::Center)
                .gap(t.spacing.s2)
                .child(
                    Button::new(format!("{key}:dec"), "−")
                        .variant(ButtonVariant::Ghost)
                        .size(ButtonSize::Small)
                        .on_press(move |s, act| {
                            let host = (get_mut_dec)(s);
                            host.set_state(&sid_dec, &id_dec, |st| {
                                st.num_value = Some(dec_val);
                            });
                            let ev = WireEvent::Change {
                                id: id_dec.clone(),
                                value: Value::from(dec_val),
                            };
                            host.emit_event(&sid_dec, ev.clone());
                            if let Some(ref cb) = on_out_dec {
                                cb(s, act, sid_dec.clone(), ev);
                            }
                        })
                        .build(cx),
                )
                .child(
                    el().grow(1.0).child(
                        ProgressBar::new(format!("{key}:bar"), label)
                            .value(Some(ratio))
                            .build(cx),
                    ),
                )
                .child(
                    Button::new(format!("{key}:inc"), "+")
                        .variant(ButtonVariant::Ghost)
                        .size(ButtonSize::Small)
                        .on_press(move |s, act| {
                            let host = (get_mut_inc)(s);
                            host.set_state(&sid_inc, &id_inc, |st| {
                                st.num_value = Some(inc_val);
                            });
                            let ev = WireEvent::Change {
                                id: id_inc.clone(),
                                value: Value::from(inc_val),
                            };
                            host.emit_event(&sid_inc, ev.clone());
                            if let Some(ref cb) = on_out_inc {
                                cb(s, act, sid_inc.clone(), ev);
                            }
                        })
                        .build(cx),
                ),
        )
}

#[inline(never)]
fn render_kind_segmented<S: 'static>(
    node: &SurfaceNode,
    key: String,
    _css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let sid = ctx.surface_id().to_string();
    let nid = node.id.clone();
    let options = prop_options(node, ctx.surface);
    let choices: Vec<Choice> = options
        .iter()
        .map(|(_, lbl)| Choice::new(lbl.clone()))
        .collect();
    let current_val = ctx
        .host
        .get_state(&sid, &nid)
        .and_then(|st| st.selected.clone())
        .or_else(|| prop_str(node, "value").map(str::to_string));
    let selected = current_val
        .as_deref()
        .and_then(|v| options.iter().position(|(val, _)| val == v))
        .or_else(|| ctx.host.get_state(&sid, &nid).and_then(|st| st.active_tab))
        .or(if choices.is_empty() { None } else { Some(0) });
    let label = prop_str(node, "label").unwrap_or(&nid);
    let disabled = prop_bool(node, "disabled").unwrap_or(false);
    let (get_mut, surface_id, on_out) = ctx.emit();
    let seg_id = nid.clone();
    let opt_vals: Vec<String> = options.into_iter().map(|(v, _)| v).collect();

    Segmented::new(key, label, choices)
        .selected(selected)
        .size(ButtonSize::Small)
        .disabled(disabled)
        .on_select(move |s, act, idx| {
            let val = opt_vals
                .get(idx)
                .cloned()
                .unwrap_or_else(|| idx.to_string());
            let host = (get_mut)(s);
            host.set_state(&surface_id, &seg_id, |st| {
                st.selected = Some(val.clone());
                st.active_tab = Some(idx);
            });
            let ev = WireEvent::Change {
                id: seg_id.clone(),
                value: Value::String(val),
            };
            host.emit_event(&surface_id, ev.clone());
            if let Some(ref cb) = on_out {
                cb(s, act, surface_id.clone(), ev);
            }
        })
        .build(cx)
}

#[inline(never)]
fn render_kind_form<S: 'static>(
    node: &SurfaceNode,
    key: String,
    css: &ResolvedCss,
    _active_form_id: Option<&str>,
    depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let nid = node.id.clone();
    let kids = render_children(&node.children, Some(node.id.as_str()), depth, ctx, cx);
    let label = prop_str(node, "label")
        .or_else(|| prop_str(node, "title"))
        .unwrap_or(&nid);
    apply_node_box(
        col()
            .key(key)
            .role(Role::Form)
            .label(label)
            .w_full()
            .gap(prop_f32(node, "gap").unwrap_or(t.spacing.s3))
            .children(kids),
        node,
        css,
        t,
    )
}

#[inline(never)]
fn render_kind_form_field<S: 'static>(
    node: &SurfaceNode,
    key: String,
    _css: &ResolvedCss,
    active_form_id: Option<&str>,
    depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let kids = render_children(&node.children, active_form_id, depth, ctx, cx);
    let control = if kids.len() == 1 {
        kids.into_iter().next().expect("len checked")
    } else {
        col().w_full().gap(t.spacing.s1).children(kids)
    };
    let label = prop_str(node, "label").unwrap_or(node.text.as_str());
    let mut f =
        Field::new(key, label, control).required(prop_bool(node, "required").unwrap_or(false));
    if let Some(help) = prop_str(node, "help").or_else(|| prop_str(node, "hint")) {
        f = f.help(help);
    }
    if let Some(err) = prop_str(node, "error") {
        f = f.error(Some(err));
    }
    f.build(cx)
}

#[inline(never)]
fn render_kind_tabs<S: 'static>(
    node: &SurfaceNode,
    key: String,
    css: &ResolvedCss,
    active_form_id: Option<&str>,
    depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let sid = ctx.surface_id().to_string();
    let nid = node.id.clone();
    let tab_entries: Vec<(String, String, Option<String>)> = if !node.children.is_empty() {
        node.children
            .iter()
            .enumerate()
            .map(|(i, cid)| {
                let lbl = ctx
                    .surface
                    .nodes
                    .get(cid)
                    .and_then(|n| {
                        prop_str(n, "label")
                            .or_else(|| prop_str(n, "title"))
                            .map(str::to_string)
                            .or_else(|| (!n.text.is_empty()).then(|| n.text.clone()))
                    })
                    .unwrap_or_else(|| format!("{}", i + 1));
                (cid.clone(), lbl, Some(cid.clone()))
            })
            .collect()
    } else {
        prop_options(node, ctx.surface)
            .into_iter()
            .map(|(v, l)| (v, l, None))
            .collect()
    };

    let active = ctx
        .host
        .get_state(&sid, &nid)
        .and_then(|st| st.active_tab)
        .or_else(|| prop_usize(node, "active"))
        .unwrap_or(0)
        .min(tab_entries.len().saturating_sub(1));

    let mut tab_buttons = Vec::with_capacity(tab_entries.len());
    for (idx, (tid, lbl, _)) in tab_entries.iter().enumerate() {
        let is_active = idx == active;
        let (get_mut, surface_id, on_out) = ctx.emit();
        let tabs_id = nid.clone();
        let chosen = tid.clone();
        let mut tab_btn = Button::new(format!("{key}:tab:{idx}"), lbl.clone())
            .variant(if is_active {
                ButtonVariant::Primary
            } else {
                ButtonVariant::Ghost
            })
            .size(ButtonSize::Small)
            .on_press(move |s, act| {
                let host = (get_mut)(s);
                host.set_state(&surface_id, &tabs_id, |st| {
                    st.active_tab = Some(idx);
                    st.selected = Some(chosen.clone());
                });
                let ev = WireEvent::Change {
                    id: tabs_id.clone(),
                    value: Value::String(chosen.clone()),
                };
                host.emit_event(&surface_id, ev.clone());
                if let Some(ref cb) = on_out {
                    cb(s, act, surface_id.clone(), ev);
                }
            })
            .build(cx);
        tab_btn = tab_btn.role(Role::Tab);
        tab_buttons.push(tab_btn);
    }

    let mut out = col().key(key).w_full().gap(t.spacing.s2).child(
        row()
            .role(Role::TabList)
            .label(prop_str(node, "label").unwrap_or(&nid))
            .w_full()
            .gap(t.spacing.s1)
            .children(tab_buttons),
    );
    if let Some((_, _, Some(panel_cid))) = tab_entries.get(active) {
        let panel_el = render_node(panel_cid, active_form_id, depth + 1, ctx, cx);
        out = out.child(col().role(Role::TabPanel).w_full().child(panel_el));
    }
    apply_node_box(out, node, css, t)
}

#[inline(never)]
fn render_kind_tab<S: 'static>(
    node: &SurfaceNode,
    key: String,
    css: &ResolvedCss,
    active_form_id: Option<&str>,
    depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let kids = render_children(&node.children, active_form_id, depth, ctx, cx);
    let mut panel = col()
        .key(key)
        .role(Role::TabPanel)
        .w_full()
        .gap(t.spacing.s2);
    if !node.text.is_empty() && kids.is_empty() {
        panel = panel.child(styled_node_text(&node.text, node, css, t).wrap(true));
    }
    apply_node_box(panel.children(kids), node, css, t)
}

#[inline(never)]
fn render_kind_breadcrumb<S: 'static>(
    node: &SurfaceNode,
    key: String,
    _css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let nid = node.id.clone();
    let crumbs: Vec<Crumb> = prop_string_list(node, "items")
        .unwrap_or_else(|| {
            node.text
                .split('/')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect()
        })
        .into_iter()
        .map(Crumb::new)
        .collect();
    let label = prop_str(node, "label").unwrap_or(&nid);
    let (get_mut, surface_id, on_out) = ctx.emit();
    let bc_id = nid.clone();

    Breadcrumb::new(key, label, crumbs)
        .on_select(move |s, act, idx| {
            let host = (get_mut)(s);
            let ev = WireEvent::Change {
                id: bc_id.clone(),
                value: Value::from(idx as u64),
            };
            host.emit_event(&surface_id, ev.clone());
            if let Some(ref cb) = on_out {
                cb(s, act, surface_id.clone(), ev);
            }
        })
        .build(cx)
}

#[inline(never)]
fn render_kind_menu<S: 'static>(
    node: &SurfaceNode,
    key: String,
    css: &ResolvedCss,
    active_form_id: Option<&str>,
    depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let nid = node.id.clone();
    let mut items = render_children(&node.children, active_form_id, depth, ctx, cx);
    if items.is_empty()
        && let Some(arr) = prop_string_list(node, "items")
    {
        for (idx, lbl) in arr.into_iter().enumerate() {
            let (get_mut, surface_id, on_out) = ctx.emit();
            let mid = format!("{nid}:{idx}");
            items.push(
                row()
                    .key(format!("{key}:mi:{idx}"))
                    .role(Role::MenuItem)
                    .label(lbl.clone())
                    .w_full()
                    .pad_xy(t.spacing.s2, t.spacing.s1)
                    .radius(t.radii.small)
                    .cursor(Cursor::Pointer)
                    .hover_fill(hover_surface(t, c.raised))
                    .on_press_with(move |s, act| {
                        let host = (get_mut)(s);
                        let ev = WireEvent::Click { id: mid.clone() };
                        host.emit_event(&surface_id, ev.clone());
                        if let Some(ref cb) = on_out {
                            cb(s, act, surface_id.clone(), ev);
                        }
                    })
                    .child(text(lbl).font_size(t.text.sm.size).color(c.text_body)),
            );
        }
    }
    apply_node_box(
        raised_surface(
            col()
                .key(key)
                .role(Role::Menu)
                .label(prop_str(node, "label").unwrap_or(&nid))
                .gap(t.spacing.s1 * 0.5)
                .pad(t.spacing.s1),
            c.line,
            t.radii.small,
            t,
        )
        .children(items),
        node,
        css,
        t,
    )
}

#[inline(never)]
fn render_kind_menu_item<S: 'static>(
    node: &SurfaceNode,
    key: String,
    _css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let nid = node.id.clone();
    let label =
        prop_str(node, "label")
            .filter(|s| !s.is_empty())
            .unwrap_or(if node.text.is_empty() {
                nid.as_str()
            } else {
                node.text.as_str()
            });
    let disabled = prop_bool(node, "disabled").unwrap_or(false);
    let (get_mut, surface_id, on_out) = ctx.emit();
    let mi_id = nid.clone();

    let mut item = row()
        .key(key)
        .role(Role::MenuItem)
        .label(label)
        .w_full()
        .align(Align::Center)
        .justify(Justify::SpaceBetween)
        .gap(t.spacing.s2)
        .pad_xy(t.spacing.s2, t.spacing.s1)
        .radius(t.radii.small)
        .disabled(disabled);

    let mut left = row().align(Align::Center).gap(t.spacing.s2);
    if let Some(ic) = prop_str(node, "icon").and_then(Builtin::from_name) {
        left = left.child(icon(ic).size(14.0).color(c.text_muted).el());
    }
    left = left.child(text(label).font_size(t.text.sm.size).color(c.text_body));
    item = item.child(left);

    if let Some(sc) = prop_str(node, "shortcut") {
        let parts: Vec<String> = sc.split('+').map(|s| s.trim().to_string()).collect();
        item = item.child(Kbd::new(parts).build(cx));
    }

    if !disabled {
        item = item
            .cursor(Cursor::Pointer)
            .hover_fill(hover_surface(t, c.raised))
            .on_press_with(move |s, act| {
                let host = (get_mut)(s);
                let ev = WireEvent::Click { id: mi_id.clone() };
                host.emit_event(&surface_id, ev.clone());
                if let Some(ref cb) = on_out {
                    cb(s, act, surface_id.clone(), ev);
                }
            });
    }
    item
}

#[inline(never)]
fn render_kind_toolbar<S: 'static>(
    node: &SurfaceNode,
    key: String,
    css: &ResolvedCss,
    active_form_id: Option<&str>,
    depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let nid = node.id.clone();
    let label = prop_str(node, "label").unwrap_or(&nid);
    if !node.children.is_empty() {
        let kids = render_children(&node.children, active_form_id, depth, ctx, cx);
        apply_node_box(
            row()
                .key(key)
                .role(Role::Toolbar)
                .label(label)
                .w_full()
                .align(Align::Center)
                .gap(t.spacing.s2)
                .pad_xy(t.spacing.s2, t.spacing.s1)
                .fill(c.sunken)
                .border(1.0, c.line)
                .radius(t.radii.small)
                .children(kids),
            node,
            css,
            t,
        )
    } else {
        let mut tb_items = Vec::new();
        if let Some(arr) = node.props.get("items").and_then(Value::as_array) {
            for (idx, item) in arr.iter().enumerate() {
                if let Some(obj) = item.as_object() {
                    let item_id = obj
                        .get("id")
                        .and_then(Value::as_str)
                        .map(str::to_string)
                        .unwrap_or_else(|| format!("{nid}:{idx}"));
                    let lbl = obj.get("label").and_then(Value::as_str).unwrap_or(&item_id);
                    let (get_mut, surface_id, on_out) = ctx.emit();
                    let click_id = item_id.clone();
                    let mut ti = ToolbarItem::button(format!("{key}:tb:{idx}"), lbl).on_press(
                        move |s, act| {
                            let host = (get_mut)(s);
                            let ev = WireEvent::Click {
                                id: click_id.clone(),
                            };
                            host.emit_event(&surface_id, ev.clone());
                            if let Some(ref cb) = on_out {
                                cb(s, act, surface_id.clone(), ev);
                            }
                        },
                    );
                    if let Some(ic) = obj
                        .get("icon")
                        .and_then(Value::as_str)
                        .and_then(Builtin::from_name)
                    {
                        ti = ti.icon(ic);
                    }
                    tb_items.push(ti);
                }
            }
        }
        Toolbar::new(key, label, tb_items).build(cx)
    }
}

#[inline(never)]
fn render_kind_status_bar<S: 'static>(
    node: &SurfaceNode,
    key: String,
    _css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    _ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let mut bar = StatusBar::new().key(key);
    let mut added = false;
    if let Some(arr) = node.props.get("leading").and_then(Value::as_array) {
        for item in arr {
            bar = bar.leading(status_bar_item_from_json(item));
            added = true;
        }
    }
    if let Some(arr) = node.props.get("trailing").and_then(Value::as_array) {
        for item in arr {
            bar = bar.trailing(status_bar_item_from_json(item));
            added = true;
        }
    }
    if !added && !node.text.is_empty() {
        bar = bar.leading(StatusBarItem::new(&node.text).mono(true));
    }
    bar.build(cx)
}

#[inline(never)]
fn render_kind_command_palette<S: 'static>(
    node: &SurfaceNode,
    key: String,
    _css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let sid = ctx.surface_id().to_string();
    let nid = node.id.clone();
    let query = ctx
        .host
        .get_state(&sid, &nid)
        .and_then(|st| st.text_value.clone())
        .unwrap_or_default();
    let title = prop_str(node, "label")
        .or_else(|| prop_str(node, "title"))
        .unwrap_or(ctx.labels.command_palette_label.as_str());
    let placeholder =
        prop_str(node, "placeholder").unwrap_or(ctx.labels.search_placeholder.as_str());
    let (get_mut, surface_id, on_out) = ctx.emit();
    let cp_id = nid.clone();

    let search = TextInput::new(format!("{key}:q"), title, query.clone())
        .placeholder(placeholder)
        .on_change(move |s, act, val| {
            let host = (get_mut)(s);
            host.set_state(&surface_id, &cp_id, |st| {
                st.text_value = Some(val.clone());
            });
            let ev = WireEvent::Change {
                id: cp_id.clone(),
                value: Value::String(val),
            };
            host.emit_event(&surface_id, ev.clone());
            if let Some(ref cb) = on_out {
                cb(s, act, surface_id.clone(), ev);
            }
        })
        .build(cx);

    let q_lower = query.to_ascii_lowercase();
    let options = prop_options(node, ctx.surface);
    let mut rows = Vec::new();
    for (idx, (val, lbl)) in options.into_iter().enumerate() {
        if !q_lower.is_empty() && !lbl.to_ascii_lowercase().contains(&q_lower) {
            continue;
        }
        let (get_mut_c, sid_c, on_out_c) = ctx.emit();
        let pal_id = nid.clone();
        let cmd_val = val.clone();
        rows.push(
            row()
                .key(format!("{key}:cmd:{idx}"))
                .role(Role::Option)
                .label(lbl.clone())
                .w_full()
                .pad_xy(t.spacing.s2, t.spacing.s1)
                .radius(t.radii.small)
                .cursor(Cursor::Pointer)
                .hover_fill(hover_surface(t, c.raised))
                .on_press_with(move |s, act| {
                    let host = (get_mut_c)(s);
                    let ev = WireEvent::Submit {
                        id: pal_id.clone(),
                        value: Some(Value::String(cmd_val.clone())),
                    };
                    host.emit_event(&sid_c, ev.clone());
                    if let Some(ref cb) = on_out_c {
                        cb(s, act, sid_c.clone(), ev);
                    }
                })
                .child(text(lbl).font_size(t.text.sm.size).color(c.text_strong)),
        );
    }

    raised_surface(
        col()
            .key(key)
            .role(Role::Dialog)
            .label(title)
            .w_full()
            .gap(t.spacing.s2)
            .pad(t.spacing.s3),
        c.line_strong,
        t.radii.medium,
        t,
    )
    .child(search)
    .child(
        col()
            .role(Role::ListBox)
            .label(title)
            .w_full()
            .gap(t.spacing.s1 * 0.5)
            .children(rows),
    )
}

#[inline(never)]
fn render_kind_badge<S: 'static>(
    node: &SurfaceNode,
    key: String,
    _css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    _ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let label = prop_str(node, "label").unwrap_or(node.text.as_str());
    Tag::new(label)
        .key(key)
        .tone(parse_tone(prop_str(node, "tone")))
        .size(TagSize::Small)
        .build(cx)
}

#[inline(never)]
fn render_kind_tag<S: 'static>(
    node: &SurfaceNode,
    key: String,
    _css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let nid = node.id.clone();
    let label = prop_str(node, "label").unwrap_or(node.text.as_str());
    let mut tag = Tag::new(label)
        .key(key)
        .tone(parse_tone(prop_str(node, "tone")));
    if prop_bool(node, "removable") == Some(true) {
        let (get_mut, surface_id, on_out) = ctx.emit();
        let tag_id = nid.clone();
        tag = tag.on_remove(move |s, act| {
            let host = (get_mut)(s);
            let ev = WireEvent::Click { id: tag_id.clone() };
            host.emit_event(&surface_id, ev.clone());
            if let Some(ref cb) = on_out {
                cb(s, act, surface_id.clone(), ev);
            }
        });
    }
    tag.build(cx)
}

#[inline(never)]
fn render_kind_banner<S: 'static>(
    node: &SurfaceNode,
    key: String,
    _css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let nid = node.id.clone();
    let tone = parse_tone(prop_str(node, "tone"));
    let msg = prop_str(node, "message").unwrap_or(node.text.as_str());
    let variant = match prop_str(node, "variant") {
        Some("callout" | "outlined") => BannerVariant::Callout,
        _ => BannerVariant::Tinted,
    };
    let mut b = Banner::new(key, tone, msg).variant(variant);
    if let Some(title) = prop_str(node, "title") {
        b = b.title(title);
    }
    if prop_bool(node, "dismissible") == Some(true) {
        let (get_mut, surface_id, on_out) = ctx.emit();
        let bid = nid.clone();
        b = b.dismiss(ctx.labels.close.clone(), move |s, act| {
            let host = (get_mut)(s);
            let ev = WireEvent::Click { id: bid.clone() };
            host.emit_event(&surface_id, ev.clone());
            if let Some(ref cb) = on_out {
                cb(s, act, surface_id.clone(), ev);
            }
        });
    }
    b.build(cx)
}

#[inline(never)]
fn render_kind_toast<S: 'static>(
    node: &SurfaceNode,
    key: String,
    _css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let nid = node.id.clone();
    let tone = parse_tone(prop_str(node, "tone"));
    let accent = tone_color(t, tone);
    let title = prop_str(node, "title").unwrap_or("");
    let msg = prop_str(node, "message").unwrap_or(node.text.as_str());
    let (get_mut, surface_id, on_out) = ctx.emit();
    let toast_id = nid.clone();

    let mut text_col = col().grow(1.0).gap(t.spacing.s1 * 0.5);
    if !title.is_empty() {
        text_col = text_col.child(
            text(title)
                .font_size(t.text.sm.size)
                .weight(t.text.weight.semibold)
                .color(c.text_strong),
        );
    }
    if !msg.is_empty() {
        text_col = text_col.child(
            text(msg)
                .font_size(t.text.xs.size)
                .color(c.text_body)
                .wrap(true),
        );
    }

    raised_surface(
        row()
            .key(key.clone())
            .role(Role::Status)
            .label(if title.is_empty() { msg } else { title })
            .w_full()
            .align(Align::Center)
            .gap(t.spacing.s2)
            .pad_xy(t.spacing.s3, t.spacing.s2),
        accent,
        t.radii.medium,
        t,
    )
    .child(
        el().w(t.spacing.s2)
            .h(t.spacing.s2)
            .radius(t.radii.pill)
            .fill(accent),
    )
    .child(text_col)
    .child(
        IconButton::new(
            format!("{key}:close"),
            ctx.labels.close.clone(),
            Builtin::Close,
        )
        .on_press(move |s, act| {
            let host = (get_mut)(s);
            let ev = WireEvent::Click {
                id: toast_id.clone(),
            };
            host.emit_event(&surface_id, ev.clone());
            if let Some(ref cb) = on_out {
                cb(s, act, surface_id.clone(), ev);
            }
        })
        .build(cx),
    )
}

#[inline(never)]
fn render_kind_progress<S: 'static>(
    node: &SurfaceNode,
    key: String,
    _css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    _ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let nid = node.id.clone();
    let label = prop_str(node, "label").unwrap_or(&nid);
    let max = prop_f64(node, "max").unwrap_or(100.0).max(1e-6);
    let value = prop_f64(node, "value").map(|v| {
        if v > 1.0 {
            (v / max).clamp(0.0, 1.0)
        } else {
            v.clamp(0.0, 1.0)
        }
    });
    let mut pb = ProgressBar::new(key, label)
        .value(value)
        .tone(parse_tone(prop_str(node, "tone")));
    if !node.text.is_empty() {
        pb = pb.value_text(&node.text);
    }
    pb.build(cx)
}

#[inline(never)]
fn render_kind_spinner<S: 'static>(
    node: &SurfaceNode,
    key: String,
    _css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    _ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let nid = node.id.clone();
    let label =
        prop_str(node, "label")
            .filter(|s| !s.is_empty())
            .unwrap_or(if node.text.is_empty() {
                nid.as_str()
            } else {
                node.text.as_str()
            });
    let size = prop_f32(node, "size").unwrap_or(20.0).clamp(12.0, 64.0);
    Spinner::new(key, label)
        .size(size)
        .tone(parse_tone(prop_str(node, "tone")))
        .build(cx)
}

#[inline(never)]
fn render_kind_dialog<S: 'static>(
    node: &SurfaceNode,
    key: String,
    css: &ResolvedCss,
    active_form_id: Option<&str>,
    depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let sid = ctx.surface_id().to_string();
    let nid = node.id.clone();
    let open = ctx
        .host
        .get_state(&sid, &nid)
        .and_then(|st| st.open)
        .or_else(|| prop_bool(node, "open"))
        .unwrap_or(true);
    if !open {
        return el().key(key).w(0.0).h(0.0);
    }
    let title = prop_str(node, "title")
        .filter(|s| !s.is_empty())
        .unwrap_or(ctx.labels.dialog_label.as_str());
    let kids = render_children(&node.children, active_form_id, depth, ctx, cx);
    let (get_mut, surface_id, on_out) = ctx.emit();
    let dlg_id = nid.clone();

    let mut dlg = raised_surface(
        col()
            .key(key.clone())
            .role(Role::Dialog)
            .label(title)
            .w_full()
            .gap(t.spacing.s3)
            .pad(t.spacing.s3),
        c.line_strong,
        t.radii.medium,
        t,
    )
    .child(
        row()
            .w_full()
            .align(Align::Center)
            .justify(Justify::SpaceBetween)
            .child(
                text(title)
                    .font_size(t.text.md.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong),
            )
            .child(
                IconButton::new(
                    format!("{key}:close"),
                    ctx.labels.close.clone(),
                    Builtin::Close,
                )
                .on_press(move |s, act| {
                    let host = (get_mut)(s);
                    host.set_state(&surface_id, &dlg_id, |st| {
                        st.open = Some(false);
                    });
                    let ev = WireEvent::Click { id: dlg_id.clone() };
                    host.emit_event(&surface_id, ev.clone());
                    if let Some(ref cb) = on_out {
                        cb(s, act, surface_id.clone(), ev);
                    }
                })
                .build(cx),
            ),
    );
    if !node.text.is_empty() {
        dlg = dlg.child(styled_node_text(&node.text, node, css, t).wrap(true));
    }
    dlg.children(kids)
}

#[inline(never)]
fn render_kind_popover<S: 'static>(
    node: &SurfaceNode,
    key: String,
    css: &ResolvedCss,
    active_form_id: Option<&str>,
    depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let sid = ctx.surface_id().to_string();
    let nid = node.id.clone();
    let open = ctx
        .host
        .get_state(&sid, &nid)
        .and_then(|st| st.open)
        .or_else(|| prop_bool(node, "open"))
        .unwrap_or(true);
    if !open {
        return el().key(key).w(0.0).h(0.0);
    }
    let kids = render_children(&node.children, active_form_id, depth, ctx, cx);
    let label = prop_str(node, "label")
        .filter(|s| !s.is_empty())
        .unwrap_or(ctx.labels.popover_label.as_str());
    let mut pop = raised_surface(
        col()
            .key(key)
            .role(Role::Group)
            .label(label)
            .gap(t.spacing.s2)
            .pad(t.spacing.s2),
        c.line_strong,
        t.radii.medium,
        t,
    );
    if !node.text.is_empty() {
        pop = pop.child(styled_node_text(&node.text, node, css, t).wrap(true));
    }
    pop.children(kids)
}

#[inline(never)]
fn render_kind_icon<S: 'static>(
    node: &SurfaceNode,
    key: String,
    css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    _ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let name = prop_str(node, "name")
        .or_else(|| prop_str(node, "icon"))
        .unwrap_or(node.text.as_str());
    let glyph = Builtin::from_name(name).unwrap_or(Builtin::Info);
    let sz = prop_f32(node, "size").unwrap_or(16.0).clamp(10.0, 64.0);
    let color = prop_str(node, "tone")
        .map(|ts| tone_color(t, parse_tone(Some(ts))))
        .or(css.color)
        .unwrap_or(c.text_body);
    icon(glyph).key(key).size(sz).color(color).el()
}

#[inline(never)]
fn render_kind_image<S: 'static>(
    node: &SurfaceNode,
    key: String,
    _css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let src = prop_str(node, "blob")
        .or_else(|| prop_str(node, "src"))
        .unwrap_or("");
    let alt = prop_str(node, "alt")
        .filter(|s| !s.is_empty())
        .unwrap_or(if node.text.is_empty() {
            ctx.labels.image_missing.as_str()
        } else {
            node.text.as_str()
        });
    // Strictly resolve via verified session BlobStore or explicit host callback (ZERO FS/net).
    let resolved = ctx
        .host
        .resolve_blob_picture(src)
        .or_else(|| ctx.on_image.as_ref().and_then(|f| f(src)));
    let w_px = prop_f32(node, "width").unwrap_or(200.0).clamp(16.0, 960.0);
    let h_px = prop_f32(node, "height").unwrap_or(120.0).clamp(16.0, 720.0);

    if let Some(pic) = resolved {
        image(&pic)
            .key(key)
            .label(alt)
            .fit(ImageFit::Contain)
            .w(w_px)
            .h(h_px)
            .radius(t.radii.small)
    } else {
        col()
            .key(key)
            .role(Role::Image)
            .label(alt)
            .w(w_px)
            .h(h_px)
            .pad(t.spacing.s2)
            .fill(c.sunken)
            .border(1.0, c.line)
            .radius(t.radii.small)
            .center()
            .child(text(alt).font_size(t.text.xs.size).color(c.text_muted))
    }
}

#[inline(never)]
fn render_kind_avatar<S: 'static>(
    node: &SurfaceNode,
    key: String,
    _css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let name = prop_str(node, "name")
        .or_else(|| prop_str(node, "label"))
        .unwrap_or(node.text.as_str());
    let initials = prop_str(node, "initials")
        .map(str::to_string)
        .unwrap_or_else(|| crate::persona::derive_initials(name));
    let size = prop_f32(node, "size").unwrap_or(32.0).clamp(16.0, 96.0);
    let mut av = Avatar::new(name, initials)
        .key(key)
        .size(size)
        .tone(parse_tone(prop_str(node, "tone")));
    if let Some(src) = prop_str(node, "blob").or_else(|| prop_str(node, "src"))
        && let Some(pic) = ctx
            .host
            .resolve_blob_picture(src)
            .or_else(|| ctx.on_image.as_ref().and_then(|f| f(src)))
    {
        av = av.picture(pic);
    }
    av.build(cx)
}

#[inline(never)]
fn render_kind_canvas<S: 'static>(
    node: &SurfaceNode,
    key: String,
    _css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    render_canvas_node(node, &key, ctx, cx)
}

#[inline(never)]
fn render_kind_code<S: 'static>(
    node: &SurfaceNode,
    key: String,
    _css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    _ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let lang = prop_str(node, "lang")
        .or_else(|| prop_str(node, "language"))
        .unwrap_or("");
    let source = prop_str(node, "source")
        .or_else(|| prop_str(node, "code"))
        .unwrap_or(node.text.as_str());
    let mut cb = CodeBlock::new(key, lang, source)
        .line_numbers(prop_bool(node, "line_numbers").unwrap_or(true));
    if let Some(filename) = prop_str(node, "filename") {
        cb = cb.filename(filename);
    }
    if let Some(mh) = prop_f32(node, "max_height") {
        cb = cb.max_height(mh.clamp(60.0, 960.0));
    }
    cb.build(cx)
}

#[inline(never)]
fn render_kind_diff<S: 'static>(
    node: &SurfaceNode,
    key: String,
    _css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let sid = ctx.surface_id().to_string();
    let nid = node.id.clone();
    let title = prop_str(node, "title").or_else(|| prop_str(node, "filename"));
    let label = title.unwrap_or(&nid);
    let h = prop_f32(node, "height").unwrap_or(220.0).clamp(80.0, 960.0);
    if let Some(model) = ctx.host.diff_model(&sid, &nid) {
        let get_mut = Rc::clone(&ctx.get_mut);
        let sid_d = sid.clone();
        let nid_d = nid.clone();
        let mut diff = Diff::new(key, label, model, move |s| {
            (get_mut)(s).diff_model_mut(&sid_d, &nid_d)
        })
        .labels(ctx.labels.diff.clone())
        .height(h);
        if let Some(ttl) = title {
            diff = diff.title(ttl);
        }
        diff.build(cx)
    } else {
        let (old, new) = super::host::extract_diff_sides(node);
        let combined = format!("- {old}\n+ {new}");
        CodeBlock::new(key, "diff", combined).build(cx)
    }
}

#[inline(never)]
fn render_kind_terminal<S: 'static>(
    node: &SurfaceNode,
    key: String,
    _css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let h = prop_f32(node, "height").unwrap_or(240.0).clamp(80.0, 960.0);
    let get_mut = Rc::clone(&ctx.get_mut);
    let mut term = AnsiTerminal::new(
        key,
        ctx.labels.terminal.clone(),
        &ctx.host.terminal,
        move |s| &mut (get_mut)(s).terminal,
    )
    .height(h);
    if let Some(ref open) = ctx.on_open_url {
        let open = Rc::clone(open);
        term = term.on_open_link(move |s, act, url| open(s, act, url));
    }
    if let Some(ref pty) = ctx.on_pty_input {
        let pty = Rc::clone(pty);
        term = term.on_pty_input(move |s, act, bytes| pty(s, act, bytes));
    }
    term.build(cx)
}

#[inline(never)]
fn render_kind_shell_viz<S: 'static>(
    node: &SurfaceNode,
    key: String,
    _css: &ResolvedCss,
    _active_form_id: Option<&str>,
    _depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let sid = ctx.surface_id().to_string();
    let nid = node.id.clone();
    let h = prop_f32(node, "height")
        .unwrap_or(260.0)
        .clamp(100.0, 960.0);
    if let Some(model) = ctx.host.shell_viz_model(&sid, &nid) {
        let get_mut = Rc::clone(&ctx.get_mut);
        let sid_sv = sid.clone();
        let nid_sv = nid.clone();
        let (get_mut_sel, sid_sel, on_out_sel) = ctx.emit();
        let id_sel = nid.clone();

        ShellViz::new(key, ctx.labels.shell_viz.clone(), model, move |s| {
            (get_mut)(s).shell_viz_model_mut(&sid_sv, &nid_sv)
        })
        .height(h)
        .on_select_row(move |s, act, row_idx| {
            let host = (get_mut_sel)(s);
            let ev = WireEvent::Change {
                id: id_sel.clone(),
                value: row_idx.map_or(Value::Null, |i| Value::from(i as u64)),
            };
            host.emit_event(&sid_sel, ev.clone());
            if let Some(ref cb) = on_out_sel {
                cb(s, act, sid_sel.clone(), ev);
            }
        })
        .build(cx)
    } else {
        CodeBlock::new(key, "sh", &node.text).build(cx)
    }
}

fn render_table_node<S: 'static>(
    node: &SurfaceNode,
    key: &str,
    active_form_id: Option<&str>,
    depth: usize,
    css: &ResolvedCss,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let label = prop_str(node, "label")
        .or_else(|| prop_str(node, "title"))
        .unwrap_or(ctx.labels.table_label.as_str());

    let mut rows = Vec::new();
    let col_count = prop_string_list(node, "columns").map_or(0, |v| v.len());
    if let Some(cols) = prop_string_list(node, "columns")
        && !cols.is_empty()
    {
        let tracks = vec![Track::Fr(1.0); cols.len()];
        let header_cells: Vec<El<S>> = cols
            .into_iter()
            .map(|col_name| {
                el().role(Role::ColumnHeader)
                    .pad_xy(t.spacing.s2, t.spacing.s1)
                    .child(
                        text(col_name)
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    )
            })
            .collect();
        rows.push(
            el().role(Role::Row)
                .w_full()
                .grid(tracks)
                .fill(c.sunken)
                .children(header_cells),
        );
    }

    if !node.children.is_empty() {
        for cid in &node.children {
            if *ctx.budget == 0 {
                break;
            }
            rows.push(render_node(cid, active_form_id, depth + 1, ctx, cx));
        }
    } else if let Some(prop_rows) = node.props.get("rows").and_then(Value::as_array) {
        for (r_idx, row_val) in prop_rows.iter().take(MAX_PROP_TABLE_ROWS).enumerate() {
            if let Some(cells_arr) = row_val.as_array() {
                let tracks = vec![Track::Fr(1.0); col_count.max(cells_arr.len()).max(1)];
                let cells: Vec<El<S>> = cells_arr
                    .iter()
                    .map(|cell_val| {
                        el().role(Role::Cell)
                            .pad_xy(t.spacing.s2, t.spacing.s1)
                            .child(
                                text(json_scalar_string(cell_val))
                                    .font_size(t.text.sm.size)
                                    .color(c.text_body),
                            )
                    })
                    .collect();
                rows.push(
                    el().key(format!("{key}:r:{r_idx}"))
                        .role(Role::Row)
                        .w_full()
                        .grid(tracks)
                        .border(1.0, c.line)
                        .children(cells),
                );
            }
        }
    }

    apply_node_box(
        col()
            .key(key)
            .role(Role::Grid)
            .label(label)
            .w_full()
            .border(1.0, c.line)
            .radius(t.radii.small)
            .clip()
            .children(rows),
        node,
        css,
        t,
    )
}

fn render_canvas_node<S: 'static>(
    node: &SurfaceNode,
    key: &str,
    ctx: &RenderCtx<'_, S>,
    cx: &Cx,
) -> El<S> {
    let t = cx.theme();
    let c = &t.colors;
    let w = prop_f32(node, "width").unwrap_or(240.0).clamp(32.0, 960.0);
    let h = prop_f32(node, "height").unwrap_or(120.0).clamp(32.0, 720.0);
    let label = prop_str(node, "label")
        .filter(|s| !s.is_empty())
        .unwrap_or(ctx.labels.canvas_label.as_str());

    let mut layers = Vec::new();
    if let Some(shapes) = node.props.get("shapes").and_then(Value::as_array) {
        for (idx, shape) in shapes.iter().take(MAX_CANVAS_SHAPES).enumerate() {
            let Some(obj) = shape.as_object() else {
                continue;
            };
            let kind = obj.get("kind").and_then(Value::as_str).unwrap_or("rect");
            let fill = obj
                .get("fill")
                .and_then(Value::as_str)
                .and_then(|s| parse_css_color(s, t))
                .unwrap_or(c.accent);
            let stroke = obj
                .get("stroke")
                .and_then(Value::as_str)
                .and_then(|s| parse_css_color(s, t));
            let sw = obj
                .get("stroke_width")
                .and_then(Value::as_f64)
                .map_or(1.5, |v| (v as f32).clamp(0.5, 12.0));

            let x = obj.get("x").and_then(Value::as_f64).unwrap_or(0.0) as f32;
            let y = obj.get("y").and_then(Value::as_f64).unwrap_or(0.0) as f32;
            let sw_box = obj.get("w").and_then(Value::as_f64).unwrap_or(24.0) as f32;
            let sh_box = obj.get("h").and_then(Value::as_f64).unwrap_or(24.0) as f32;

            let p = match kind {
                "line" => {
                    let x2 = obj
                        .get("x2")
                        .and_then(Value::as_f64)
                        .unwrap_or(f64::from(w)) as f32;
                    let y2 = obj
                        .get("y2")
                        .and_then(Value::as_f64)
                        .unwrap_or(f64::from(h)) as f32;
                    let mut p = Path::new();
                    p.move_to(Point::new(x, y));
                    p.line_to(Point::new(x2, y2));
                    p
                }
                _ => Path::rect(Rect::new(x, y, sw_box.max(1.0), sh_box.max(1.0))),
            };

            let mut shape_el = path(p)
                .key(format!("{key}:sh:{idx}"))
                .absolute()
                .left(0.0)
                .top(0.0)
                .w(w)
                .h(h)
                .view_box(Rect::new(0.0, 0.0, w, h));
            if kind == "line" {
                shape_el = shape_el.path_stroke(stroke.unwrap_or(fill), sw);
            } else {
                shape_el = shape_el.path_fill(fill);
                if let Some(sc) = stroke {
                    shape_el = shape_el.path_stroke(sc, sw);
                }
            }
            layers.push(shape_el);
        }
    }

    el().key(key)
        .role(Role::Image)
        .label(label)
        .w(w)
        .h(h)
        .fill(c.sunken)
        .border(1.0, c.line)
        .radius(t.radii.small)
        .clip()
        .children(layers)
}

fn render_children<S: 'static>(
    child_ids: &[String],
    active_form_id: Option<&str>,
    depth: usize,
    ctx: &mut RenderCtx<'_, S>,
    cx: &Cx,
) -> Vec<El<S>> {
    let mut out = Vec::with_capacity(child_ids.len());
    for cid in child_ids {
        if *ctx.budget == 0 {
            break;
        }
        out.push(render_node(cid, active_form_id, depth + 1, ctx, cx));
    }
    out
}

fn styled_node_text<S>(content: &str, node: &SurfaceNode, css: &ResolvedCss, t: &Theme) -> El<S> {
    let c = &t.colors;
    let mut txt = text(content)
        .font_size(prop_f32(node, "font_size").or(css.font_size).unwrap_or(
            match prop_str(node, "size") {
                Some("xs") => t.text.xs.size,
                Some("md") => t.text.md.size,
                Some("lg") => t.text.lg.size,
                _ => t.text.sm.size,
            },
        ))
        .color(
            prop_str(node, "tone")
                .map(|ts| tone_color(t, parse_tone(Some(ts))))
                .or(css.color)
                .unwrap_or(if prop_bool(node, "muted") == Some(true) {
                    c.text_muted
                } else {
                    c.text_body
                }),
        );
    if prop_bool(node, "bold") == Some(true) || css.font_weight_bold == Some(true) {
        txt = txt.weight(t.text.weight.bold);
    }
    if prop_bool(node, "mono") == Some(true) {
        txt = txt.family(Family::Mono);
    }
    if prop_bool(node, "wrap") == Some(true) {
        txt = txt.wrap(true);
    }
    txt
}

fn apply_node_box<S>(mut e: El<S>, node: &SurfaceNode, css: &ResolvedCss, t: &Theme) -> El<S> {
    if let Some(pad) = prop_f32(node, "pad").or(css.padding) {
        e = e.pad(pad.clamp(0.0, 128.0));
    }
    if let Some(bg) = prop_str(node, "bg")
        .and_then(|s| parse_css_color(s, t))
        .or(css.background)
    {
        e = e.fill(bg);
    }
    if let Some(bw) = prop_f32(node, "border_width").or(css.border_width) {
        if bw > 0.0 {
            e = e.border(
                bw.clamp(0.5, 16.0),
                css.border_color.unwrap_or(t.colors.line),
            );
        }
    } else if let Some(bc) = css.border_color {
        e = e.border(1.0, bc);
    }
    if let Some(r) = prop_f32(node, "radius").or(css.radius) {
        e = e.radius(r.clamp(0.0, 64.0));
    }
    if let Some(w) = prop_f32(node, "width").or_else(|| prop_f32(node, "w")) {
        e = e.w(w.clamp(0.0, 2400.0));
    }
    if let Some(h) = prop_f32(node, "height").or_else(|| prop_f32(node, "h")) {
        e = e.h(h.clamp(0.0, 2400.0));
    }
    e
}

fn status_bar_item_from_json<S: 'static>(value: &Value) -> StatusBarItem<S> {
    match value {
        Value::String(s) => StatusBarItem::new(s),
        Value::Object(map) => {
            let label = map
                .get("label")
                .or_else(|| map.get("text"))
                .map(json_scalar_string)
                .unwrap_or_default();
            let mut item = StatusBarItem::new(label);
            if map.get("mono").and_then(Value::as_bool) == Some(true) {
                item = item.mono(true);
            }
            if let Some(tone_s) = map.get("tone").and_then(Value::as_str) {
                item = item.dot(parse_tone(Some(tone_s)));
            }
            if let Some(badge) = map.get("badge").and_then(Value::as_str) {
                item = item.badge(badge);
            }
            item
        }
        other => StatusBarItem::new(json_scalar_string(other)),
    }
}

fn prop_str<'a>(node: &'a SurfaceNode, key: &str) -> Option<&'a str> {
    node.props.get(key).and_then(Value::as_str)
}

fn prop_bool(node: &SurfaceNode, key: &str) -> Option<bool> {
    node.props.get(key).and_then(Value::as_bool)
}

fn prop_f32(node: &SurfaceNode, key: &str) -> Option<f32> {
    node.props
        .get(key)
        .and_then(Value::as_f64)
        .filter(|v| v.is_finite())
        .map(|v| v as f32)
}

fn prop_f64(node: &SurfaceNode, key: &str) -> Option<f64> {
    node.props
        .get(key)
        .and_then(Value::as_f64)
        .filter(|v| v.is_finite())
}

fn prop_usize(node: &SurfaceNode, key: &str) -> Option<usize> {
    node.props
        .get(key)
        .and_then(Value::as_u64)
        .and_then(|v| usize::try_from(v).ok())
}

fn prop_classes(node: &SurfaceNode) -> Vec<String> {
    match node.props.get("class") {
        Some(Value::String(s)) => s.split_whitespace().map(str::to_string).collect(),
        Some(Value::Array(arr)) => arr
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect(),
        _ => Vec::new(),
    }
}

fn prop_string_list(node: &SurfaceNode, key: &str) -> Option<Vec<String>> {
    node.props.get(key).and_then(Value::as_array).map(|arr| {
        arr.iter()
            .map(json_scalar_string)
            .filter(|s| !s.is_empty())
            .collect()
    })
}

fn prop_f64_list(node: &SurfaceNode, key: &str) -> Option<Vec<f64>> {
    node.props.get(key).and_then(Value::as_array).map(|arr| {
        arr.iter()
            .filter_map(Value::as_f64)
            .filter(|v| v.is_finite())
            .collect()
    })
}

fn prop_options(node: &SurfaceNode, surface: &Surface) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if let Some(arr) = node
        .props
        .get("options")
        .or_else(|| node.props.get("items"))
        .and_then(Value::as_array)
    {
        for item in arr {
            match item {
                Value::String(s) => out.push((s.clone(), s.clone())),
                Value::Object(map) => {
                    let val = map
                        .get("value")
                        .or_else(|| map.get("id"))
                        .or_else(|| map.get("label"))
                        .map(json_scalar_string)
                        .unwrap_or_default();
                    let lbl = map
                        .get("label")
                        .or_else(|| map.get("title"))
                        .or_else(|| map.get("value"))
                        .map(json_scalar_string)
                        .unwrap_or_else(|| val.clone());
                    out.push((val, lbl));
                }
                other => {
                    let s = json_scalar_string(other);
                    out.push((s.clone(), s));
                }
            }
        }
    } else {
        for cid in &node.children {
            if let Some(cn) = surface.nodes.get(cid) {
                let val = prop_str(cn, "value").unwrap_or(cn.id.as_str()).to_string();
                let lbl = prop_str(cn, "label")
                    .map(str::to_string)
                    .or_else(|| (!cn.text.is_empty()).then(|| cn.text.clone()))
                    .unwrap_or_else(|| val.clone());
                out.push((val, lbl));
            }
        }
    }
    out
}

fn parse_tone(raw: Option<&str>) -> Tone {
    match raw.map(str::to_ascii_lowercase).as_deref() {
        Some("accent" | "info" | "primary") => Tone::Accent,
        Some("success" | "ok" | "positive") => Tone::Success,
        Some("warning" | "warn" | "caution") => Tone::Warning,
        Some("danger" | "error" | "critical" | "negative") => Tone::Danger,
        _ => Tone::Neutral,
    }
}

fn parse_align(raw: Option<&str>) -> Option<Align> {
    match raw {
        Some("start") => Some(Align::Start),
        Some("center") => Some(Align::Center),
        Some("end") => Some(Align::End),
        Some("stretch") => Some(Align::Stretch),
        _ => None,
    }
}

fn parse_justify(raw: Option<&str>) -> Option<Justify> {
    match raw {
        Some("start") => Some(Justify::Start),
        Some("center") => Some(Justify::Center),
        Some("end") => Some(Justify::End),
        Some("between" | "space-between") => Some(Justify::SpaceBetween),
        _ => None,
    }
}

fn json_scalar_string(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => {
            if *b {
                "true".to_string()
            } else {
                "false".to_string()
            }
        }
        Value::Null => String::new(),
        other => other.to_string(),
    }
}
