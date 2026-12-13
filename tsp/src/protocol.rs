//! Terminal Surface Protocol v1 wire types, node taxonomy, capabilities, and frame operations.

use std::collections::BTreeMap;
use std::fmt;

use serde_json::{Map, Value};

/// Protocol major version supported by this crate.
pub const TSP_VERSION: u32 = 1;

/// Default in-flight frame credit window granted to a surface producer.
pub const TSP_CREDITS: u32 = 2;

/// Maximum number of atomic operations accepted in a single frame batch.
pub const MAX_OPS_PER_FRAME: usize = 10_000;

/// Error returned when parsing or validating protocol JSON payloads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProtocolError(pub String);

impl fmt::Display for ProtocolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ProtocolError {}

/// Top-level verbs carried in the `<verb>` header field of a TSP APC message.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TspVerb {
    /// Capability and version probe from a client program.
    Query,
    /// Open or reconfigure a named terminal surface.
    Open,
    /// Deliver an atomic batch of node mutations for a surface.
    Frame,
    /// Register or replace a stylesheet scoped to the session.
    StyleSheet,
    /// Upload a content-addressed binary blob (Base64 + SHA-256).
    Blob,
    /// Close an open surface and release its resources.
    Close,
}

impl TspVerb {
    /// All six TSP verbs in canonical order.
    pub const ALL: &'static [Self] = &[
        Self::Query,
        Self::Open,
        Self::Frame,
        Self::StyleSheet,
        Self::Blob,
        Self::Close,
    ];

    /// Canonical lowercase wire token for this verb.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Query => "query",
            Self::Open => "open",
            Self::Frame => "frame",
            Self::StyleSheet => "style",
            Self::Blob => "blob",
            Self::Close => "close",
        }
    }

    /// Parses a wire verb token into a [`TspVerb`].
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "query" => Some(Self::Query),
            "open" => Some(Self::Open),
            "frame" => Some(Self::Frame),
            "style" | "stylesheet" => Some(Self::StyleSheet),
            "blob" => Some(Self::Blob),
            "close" => Some(Self::Close),
            _ => None,
        }
    }
}

/// Presentation mode of a terminal surface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SurfaceMode {
    /// Embedded inline within the terminal transcript stream.
    #[default]
    Inline,
    /// Full-viewport alternate screen surface.
    Screen,
    /// Streaming append-oriented document flow.
    Flow,
}

impl SurfaceMode {
    /// All supported surface presentation modes.
    pub const ALL: &'static [Self] = &[Self::Inline, Self::Screen, Self::Flow];

    /// Canonical wire string for this surface mode.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Inline => "inline",
            Self::Screen => "screen",
            Self::Flow => "flow",
        }
    }

    /// Parses a wire string into a [`SurfaceMode`].
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "inline" => Some(Self::Inline),
            "screen" => Some(Self::Screen),
            "flow" => Some(Self::Flow),
            _ => None,
        }
    }
}

/// Layout region inside a surface host.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Region {
    /// Primary content region.
    #[default]
    Main,
    /// Persistent docked strip (e.g. footer or status dock).
    Dock,
    /// Secondary side panel or inspector.
    Aside,
    /// Floating overlay layer (e.g. modal or popover).
    Layer,
}

impl Region {
    /// All supported surface regions.
    pub const ALL: &'static [Self] = &[Self::Main, Self::Dock, Self::Aside, Self::Layer];

    /// Canonical wire string for this region.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Main => "main",
            Self::Dock => "dock",
            Self::Aside => "aside",
            Self::Layer => "layer",
        }
    }

    /// Parses a wire string into a [`Region`].
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "main" => Some(Self::Main),
            "dock" => Some(Self::Dock),
            "aside" => Some(Self::Aside),
            "layer" => Some(Self::Layer),
            _ => None,
        }
    }
}

/// Complete 77-kind node taxonomy for Terminal Surface Protocol v1 documents.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NodeKind {
    // --- Layout & containers (14) ---
    /// Generic styled container box.
    Box,
    /// Horizontal flex row container.
    Row,
    /// Vertical flex column container.
    Col,
    /// Layered z-stack container.
    Stack,
    /// Two-dimensional grid layout container.
    Grid,
    /// Wrapping flow container.
    Wrap,
    /// Resizable split pane container.
    Split,
    /// Scrollable viewport container.
    Scroll,
    /// Elevated bordered card surface.
    Card,
    /// Framed inspector or tool panel.
    Panel,
    /// Named document section container.
    Section,
    /// Flexible empty layout spacer.
    Spacer,
    /// Visual horizontal or vertical divider rule.
    Divider,
    /// Expandable disclosure container.
    Collapsible,

    // --- Typography & text (10) ---
    /// Plain or styled text leaf.
    Text,
    /// Hierarchical section heading.
    Heading,
    /// Running body paragraph.
    Paragraph,
    /// Inline styled text span.
    Span,
    /// Compact field or control label.
    Label,
    /// Interactive hyperlink text.
    Link,
    /// Keyboard shortcut keycap.
    Kbd,
    /// Block quotation container.
    Quote,
    /// Rich Markdown document block.
    Markdown,
    /// Typeset mathematical expression.
    Math,

    // --- Data & lists (14) ---
    /// Ordered or unordered list container.
    List,
    /// Individual item inside a list.
    ListItem,
    /// Structured data table.
    Table,
    /// Single row in a data table.
    TableRow,
    /// Single cell in a table row.
    TableCell,
    /// Hierarchical tree view.
    Tree,
    /// Node inside a tree view.
    TreeItem,
    /// Key-value metadata pair.
    KeyValue,
    /// Numeric metric / KPI readout.
    Stat,
    /// Compact inline trend sparkline.
    Sparkline,
    /// Categorical bar chart.
    BarChart,
    /// Continuous line chart.
    LineChart,
    /// Chronological event timeline.
    Timeline,
    /// Date / schedule calendar grid.
    Calendar,

    // --- Inputs & controls (15) ---
    /// Primary or secondary action button.
    Button,
    /// Compact icon-only action button.
    IconButton,
    /// Stateful pressed/unpressed toggle button.
    Toggle,
    /// Binary on/off switch control.
    Switch,
    /// Checkable boolean box.
    Checkbox,
    /// Individual mutually exclusive radio choice.
    Radio,
    /// Group coordinating radio options.
    RadioGroup,
    /// Single-line text input field.
    Input,
    /// Multi-line text editor area.
    TextArea,
    /// Dropdown option selector.
    Select,
    /// Filterable combobox input.
    Combobox,
    /// Continuous or stepped range slider.
    Slider,
    /// Mutually exclusive segmented control.
    Segmented,
    /// Validated input form container.
    Form,
    /// Labeled form field wrapper with error text.
    FormField,

    // --- Navigation & chrome (8) ---
    /// Tab strip container.
    Tabs,
    /// Individual tab item.
    Tab,
    /// Hierarchical breadcrumb trail.
    Breadcrumb,
    /// Action menu container.
    Menu,
    /// Single executable menu item.
    MenuItem,
    /// Horizontal action toolbar.
    Toolbar,
    /// Compact bottom or top status bar.
    StatusBar,
    /// Searchable command launcher overlay.
    CommandPalette,

    // --- Feedback & overlays (8) ---
    /// Compact status badge pill.
    Badge,
    /// Removable or filterable metadata tag.
    Tag,
    /// Inline callout banner.
    Banner,
    /// Transient notification toast.
    Toast,
    /// Determinate or indeterminate progress indicator.
    Progress,
    /// Animated busy spinner.
    Spinner,
    /// Modal or non-modal dialog sheet.
    Dialog,
    /// Anchored floating popover container.
    Popover,

    // --- Media, code & terminal surfaces (8) ---
    /// Named vector icon glyph.
    Icon,
    /// Raster or vector image backed by a blob or URI.
    Image,
    /// User or agent identity avatar.
    Avatar,
    /// Declarative vector or pixel canvas.
    Canvas,
    /// Syntax-highlighted source code block.
    Code,
    /// Unified or side-by-side diff view.
    Diff,
    /// Embedded ANSI/VT100 terminal screen viewport.
    Terminal,
    /// Interactive shell pipeline visualization view.
    ShellViz,
}

impl NodeKind {
    /// All 77 [`NodeKind`] variants in canonical order.
    pub const ALL: &'static [Self] = &[
        Self::Box,
        Self::Row,
        Self::Col,
        Self::Stack,
        Self::Grid,
        Self::Wrap,
        Self::Split,
        Self::Scroll,
        Self::Card,
        Self::Panel,
        Self::Section,
        Self::Spacer,
        Self::Divider,
        Self::Collapsible,
        Self::Text,
        Self::Heading,
        Self::Paragraph,
        Self::Span,
        Self::Label,
        Self::Link,
        Self::Kbd,
        Self::Quote,
        Self::Markdown,
        Self::Math,
        Self::List,
        Self::ListItem,
        Self::Table,
        Self::TableRow,
        Self::TableCell,
        Self::Tree,
        Self::TreeItem,
        Self::KeyValue,
        Self::Stat,
        Self::Sparkline,
        Self::BarChart,
        Self::LineChart,
        Self::Timeline,
        Self::Calendar,
        Self::Button,
        Self::IconButton,
        Self::Toggle,
        Self::Switch,
        Self::Checkbox,
        Self::Radio,
        Self::RadioGroup,
        Self::Input,
        Self::TextArea,
        Self::Select,
        Self::Combobox,
        Self::Slider,
        Self::Segmented,
        Self::Form,
        Self::FormField,
        Self::Tabs,
        Self::Tab,
        Self::Breadcrumb,
        Self::Menu,
        Self::MenuItem,
        Self::Toolbar,
        Self::StatusBar,
        Self::CommandPalette,
        Self::Badge,
        Self::Tag,
        Self::Banner,
        Self::Toast,
        Self::Progress,
        Self::Spinner,
        Self::Dialog,
        Self::Popover,
        Self::Icon,
        Self::Image,
        Self::Avatar,
        Self::Canvas,
        Self::Code,
        Self::Diff,
        Self::Terminal,
        Self::ShellViz,
    ];

    /// Canonical snake_case wire name of this node kind.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Box => "box",
            Self::Row => "row",
            Self::Col => "col",
            Self::Stack => "stack",
            Self::Grid => "grid",
            Self::Wrap => "wrap",
            Self::Split => "split",
            Self::Scroll => "scroll",
            Self::Card => "card",
            Self::Panel => "panel",
            Self::Section => "section",
            Self::Spacer => "spacer",
            Self::Divider => "divider",
            Self::Collapsible => "collapsible",
            Self::Text => "text",
            Self::Heading => "heading",
            Self::Paragraph => "paragraph",
            Self::Span => "span",
            Self::Label => "label",
            Self::Link => "link",
            Self::Kbd => "kbd",
            Self::Quote => "quote",
            Self::Markdown => "markdown",
            Self::Math => "math",
            Self::List => "list",
            Self::ListItem => "list_item",
            Self::Table => "table",
            Self::TableRow => "table_row",
            Self::TableCell => "table_cell",
            Self::Tree => "tree",
            Self::TreeItem => "tree_item",
            Self::KeyValue => "key_value",
            Self::Stat => "stat",
            Self::Sparkline => "sparkline",
            Self::BarChart => "bar_chart",
            Self::LineChart => "line_chart",
            Self::Timeline => "timeline",
            Self::Calendar => "calendar",
            Self::Button => "button",
            Self::IconButton => "icon_button",
            Self::Toggle => "toggle",
            Self::Switch => "switch",
            Self::Checkbox => "checkbox",
            Self::Radio => "radio",
            Self::RadioGroup => "radio_group",
            Self::Input => "input",
            Self::TextArea => "textarea",
            Self::Select => "select",
            Self::Combobox => "combobox",
            Self::Slider => "slider",
            Self::Segmented => "segmented",
            Self::Form => "form",
            Self::FormField => "form_field",
            Self::Tabs => "tabs",
            Self::Tab => "tab",
            Self::Breadcrumb => "breadcrumb",
            Self::Menu => "menu",
            Self::MenuItem => "menu_item",
            Self::Toolbar => "toolbar",
            Self::StatusBar => "status_bar",
            Self::CommandPalette => "command_palette",
            Self::Badge => "badge",
            Self::Tag => "tag",
            Self::Banner => "banner",
            Self::Toast => "toast",
            Self::Progress => "progress",
            Self::Spinner => "spinner",
            Self::Dialog => "dialog",
            Self::Popover => "popover",
            Self::Icon => "icon",
            Self::Image => "image",
            Self::Avatar => "avatar",
            Self::Canvas => "canvas",
            Self::Code => "code",
            Self::Diff => "diff",
            Self::Terminal => "terminal",
            Self::ShellViz => "shell_viz",
        }
    }

    /// Parses a wire node kind name into a [`NodeKind`].
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "box" => Some(Self::Box),
            "row" => Some(Self::Row),
            "col" => Some(Self::Col),
            "stack" => Some(Self::Stack),
            "grid" => Some(Self::Grid),
            "wrap" => Some(Self::Wrap),
            "split" => Some(Self::Split),
            "scroll" => Some(Self::Scroll),
            "card" => Some(Self::Card),
            "panel" => Some(Self::Panel),
            "section" => Some(Self::Section),
            "spacer" => Some(Self::Spacer),
            "divider" => Some(Self::Divider),
            "collapsible" => Some(Self::Collapsible),
            "text" => Some(Self::Text),
            "heading" => Some(Self::Heading),
            "paragraph" => Some(Self::Paragraph),
            "span" => Some(Self::Span),
            "label" => Some(Self::Label),
            "link" => Some(Self::Link),
            "kbd" => Some(Self::Kbd),
            "quote" => Some(Self::Quote),
            "markdown" => Some(Self::Markdown),
            "math" => Some(Self::Math),
            "list" => Some(Self::List),
            "list_item" => Some(Self::ListItem),
            "table" => Some(Self::Table),
            "table_row" => Some(Self::TableRow),
            "table_cell" => Some(Self::TableCell),
            "tree" => Some(Self::Tree),
            "tree_item" => Some(Self::TreeItem),
            "key_value" => Some(Self::KeyValue),
            "stat" => Some(Self::Stat),
            "sparkline" => Some(Self::Sparkline),
            "bar_chart" => Some(Self::BarChart),
            "line_chart" => Some(Self::LineChart),
            "timeline" => Some(Self::Timeline),
            "calendar" => Some(Self::Calendar),
            "button" => Some(Self::Button),
            "icon_button" => Some(Self::IconButton),
            "toggle" => Some(Self::Toggle),
            "switch" => Some(Self::Switch),
            "checkbox" => Some(Self::Checkbox),
            "radio" => Some(Self::Radio),
            "radio_group" => Some(Self::RadioGroup),
            "input" => Some(Self::Input),
            "textarea" => Some(Self::TextArea),
            "select" => Some(Self::Select),
            "combobox" => Some(Self::Combobox),
            "slider" => Some(Self::Slider),
            "segmented" => Some(Self::Segmented),
            "form" => Some(Self::Form),
            "form_field" => Some(Self::FormField),
            "tabs" => Some(Self::Tabs),
            "tab" => Some(Self::Tab),
            "breadcrumb" => Some(Self::Breadcrumb),
            "menu" => Some(Self::Menu),
            "menu_item" => Some(Self::MenuItem),
            "toolbar" => Some(Self::Toolbar),
            "status_bar" => Some(Self::StatusBar),
            "command_palette" => Some(Self::CommandPalette),
            "badge" => Some(Self::Badge),
            "tag" => Some(Self::Tag),
            "banner" => Some(Self::Banner),
            "toast" => Some(Self::Toast),
            "progress" => Some(Self::Progress),
            "spinner" => Some(Self::Spinner),
            "dialog" => Some(Self::Dialog),
            "popover" => Some(Self::Popover),
            "icon" => Some(Self::Icon),
            "image" => Some(Self::Image),
            "avatar" => Some(Self::Avatar),
            "canvas" => Some(Self::Canvas),
            "code" => Some(Self::Code),
            "diff" => Some(Self::Diff),
            "terminal" => Some(Self::Terminal),
            "shell_viz" => Some(Self::ShellViz),
            _ => None,
        }
    }
}

/// All 17 capability flags advertised in a [`HelloPayload`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Capability {
    /// Host supports [`SurfaceMode::Inline`].
    InlineSurface,
    /// Host supports [`SurfaceMode::Screen`].
    ScreenSurface,
    /// Host supports [`SurfaceMode::Flow`].
    FlowSurface,
    /// Host supports named layout [`Region`]s.
    Regions,
    /// Host supports session stylesheets.
    StyleSheets,
    /// Host supports SHA-256 verified binary blobs.
    Blobs,
    /// Host supports multi-chunk APC reassembly.
    Chunking,
    /// Host enforces flow-control frame credits.
    Credits,
    /// Host can display raster/vector images.
    Images,
    /// Host can display declarative canvases.
    Canvas,
    /// Host renders rich Markdown nodes.
    Markdown,
    /// Host renders code and diff nodes.
    CodeDiff,
    /// Host renders interactive ShellViz nodes.
    ShellViz,
    /// Host supports OSC 8 hyperlinks.
    Hyperlinks,
    /// Host supports OSC 133 semantic prompt marks.
    PromptMarks,
    /// Host exposes accessibility metadata.
    Accessibility,
    /// Host supports clipboard integration.
    Clipboard,
}

impl Capability {
    /// All 17 capability flags in canonical order.
    pub const ALL: &'static [Self] = &[
        Self::InlineSurface,
        Self::ScreenSurface,
        Self::FlowSurface,
        Self::Regions,
        Self::StyleSheets,
        Self::Blobs,
        Self::Chunking,
        Self::Credits,
        Self::Images,
        Self::Canvas,
        Self::Markdown,
        Self::CodeDiff,
        Self::ShellViz,
        Self::Hyperlinks,
        Self::PromptMarks,
        Self::Accessibility,
        Self::Clipboard,
    ];

    /// Canonical wire string for this capability flag.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::InlineSurface => "inline_surface",
            Self::ScreenSurface => "screen_surface",
            Self::FlowSurface => "flow_surface",
            Self::Regions => "regions",
            Self::StyleSheets => "stylesheets",
            Self::Blobs => "blobs",
            Self::Chunking => "chunking",
            Self::Credits => "credits",
            Self::Images => "images",
            Self::Canvas => "canvas",
            Self::Markdown => "markdown",
            Self::CodeDiff => "code_diff",
            Self::ShellViz => "shell_viz",
            Self::Hyperlinks => "hyperlinks",
            Self::PromptMarks => "prompt_marks",
            Self::Accessibility => "accessibility",
            Self::Clipboard => "clipboard",
        }
    }

    /// Parses a wire string into a [`Capability`].
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "inline_surface" => Some(Self::InlineSurface),
            "screen_surface" => Some(Self::ScreenSurface),
            "flow_surface" => Some(Self::FlowSurface),
            "regions" => Some(Self::Regions),
            "stylesheets" => Some(Self::StyleSheets),
            "blobs" => Some(Self::Blobs),
            "chunking" => Some(Self::Chunking),
            "credits" => Some(Self::Credits),
            "images" => Some(Self::Images),
            "canvas" => Some(Self::Canvas),
            "markdown" => Some(Self::Markdown),
            "code_diff" => Some(Self::CodeDiff),
            "shell_viz" => Some(Self::ShellViz),
            "hyperlinks" => Some(Self::Hyperlinks),
            "prompt_marks" => Some(Self::PromptMarks),
            "accessibility" => Some(Self::Accessibility),
            "clipboard" => Some(Self::Clipboard),
            _ => None,
        }
    }
}

/// How [`FrameOp::Text`] modifies a node's text payload.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TextMode {
    /// Replace the existing text completely.
    #[default]
    Replace,
    /// Append to the end of the existing text.
    Append,
    /// Prepend to the start of the existing text.
    Prepend,
}

impl TextMode {
    /// Canonical wire string for this text mode.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Replace => "replace",
            Self::Append => "append",
            Self::Prepend => "prepend",
        }
    }

    /// Parses a wire string into a [`TextMode`].
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "replace" => Some(Self::Replace),
            "append" => Some(Self::Append),
            "prepend" => Some(Self::Prepend),
            _ => None,
        }
    }
}

/// Alignment hint for [`FrameOp::Reveal`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RevealAlign {
    /// Align the target node to the start edge of the viewport.
    Start,
    /// Center the target node inside the viewport.
    Center,
    /// Align the target node to the end edge of the viewport.
    End,
    /// Scroll the minimum distance needed to reveal the target node.
    #[default]
    Nearest,
}

impl RevealAlign {
    /// Canonical wire string for this alignment.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Center => "center",
            Self::End => "end",
            Self::Nearest => "nearest",
        }
    }

    /// Parses a wire string into a [`RevealAlign`].
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "start" => Some(Self::Start),
            "center" => Some(Self::Center),
            "end" => Some(Self::End),
            "nearest" => Some(Self::Nearest),
            _ => None,
        }
    }
}

/// Scroll command target for [`FrameOp::Scroll`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScrollStep {
    /// Jump to the top of the scrollable container.
    Top,
    /// Jump to the bottom of the scrollable container.
    Bottom,
    /// Scroll up by one viewport page.
    PageUp,
    /// Scroll down by one viewport page.
    PageDown,
    /// Scroll by a signed line/pixel delta.
    Delta(i32),
}

impl ScrollStep {
    /// Serializes this scroll step into a JSON value.
    #[must_use]
    pub fn to_json(self) -> Value {
        match self {
            Self::Top => Value::String("top".to_string()),
            Self::Bottom => Value::String("bottom".to_string()),
            Self::PageUp => Value::String("page_up".to_string()),
            Self::PageDown => Value::String("page_down".to_string()),
            Self::Delta(d) => {
                let mut map = Map::new();
                map.insert("delta".to_string(), Value::from(d));
                Value::Object(map)
            }
        }
    }

    /// Parses a [`ScrollStep`] from a JSON value.
    pub fn from_json(value: &Value) -> Result<Self, ProtocolError> {
        match value {
            Value::String(s) => match s.as_str() {
                "top" => Ok(Self::Top),
                "bottom" => Ok(Self::Bottom),
                "page_up" => Ok(Self::PageUp),
                "page_down" => Ok(Self::PageDown),
                _ => Err(ProtocolError(format!("unknown scroll step '{s}'"))),
            },
            Value::Number(n) => {
                let d = n
                    .as_i64()
                    .and_then(|v| i32::try_from(v).ok())
                    .ok_or_else(|| ProtocolError("scroll delta out of i32 range".to_string()))?;
                Ok(Self::Delta(d))
            }
            Value::Object(map) => {
                let d = map
                    .get("delta")
                    .and_then(Value::as_i64)
                    .and_then(|v| i32::try_from(v).ok())
                    .ok_or_else(|| {
                        ProtocolError("scroll step object requires integer 'delta'".to_string())
                    })?;
                Ok(Self::Delta(d))
            }
            _ => Err(ProtocolError("invalid scroll step value".to_string())),
        }
    }
}

/// All 12 atomic operations carried inside a `frame` message.
#[derive(Clone, Debug, PartialEq)]
pub enum FrameOp {
    /// Insert a new node into the surface tree.
    Add {
        /// Unique node identifier within the surface.
        id: String,
        /// Optional parent node identifier (`None` attaches as a root node).
        parent: Option<String>,
        /// Optional insertion index among siblings (`None` appends).
        index: Option<usize>,
        /// Semantic node kind.
        kind: NodeKind,
        /// Optional surface region tag.
        region: Option<Region>,
        /// Initial key-value properties.
        props: BTreeMap<String, Value>,
        /// Optional initial text content.
        text: Option<String>,
    },
    /// Merge property updates onto an existing node (`null` removes a key).
    Set {
        /// Target node identifier.
        id: String,
        /// Property key-value updates.
        props: BTreeMap<String, Value>,
    },
    /// Replace, append, or prepend text on an existing node.
    Text {
        /// Target node identifier.
        id: String,
        /// Mutation mode.
        mode: TextMode,
        /// UTF-8 text payload.
        text: String,
    },
    /// Splice characters within an existing node's text at scalar indices.
    Splice {
        /// Target node identifier.
        id: String,
        /// Starting Unicode scalar index.
        start: usize,
        /// Number of Unicode scalars to remove starting at `start`.
        delete: usize,
        /// Replacement text to insert at `start`.
        insert: String,
    },
    /// Reparent or reorder an existing node within the surface tree.
    Move {
        /// Node identifier to move.
        id: String,
        /// New parent identifier (`None` moves to surface roots).
        parent: Option<String>,
        /// Optional sibling insertion index (`None` appends).
        index: Option<usize>,
    },
    /// Delete an existing node and its entire subtree.
    Del {
        /// Root node identifier of the subtree to delete.
        id: String,
    },
    /// Mark a frame sequence number as settled and eligible for credit release.
    Settle {
        /// Monotonic frame sequence number.
        seq: u64,
    },
    /// Move keyboard focus to a node, or clear focus when `None`.
    Focus {
        /// Node identifier to focus, or `None` to blur.
        id: Option<String>,
    },
    /// Scroll the viewport so a node is visible with the given alignment.
    Reveal {
        /// Node identifier to reveal.
        id: String,
        /// Desired viewport alignment.
        align: RevealAlign,
    },
    /// Scroll a scrollable node by a step or delta.
    Scroll {
        /// Scrollable node identifier.
        id: String,
        /// Scroll command.
        step: ScrollStep,
    },
    /// Suspend surface rendering updates (e.g. while handing control back to a child process).
    Suspend,
    /// Resume surface rendering updates after [`FrameOp::Suspend`].
    Resume,
}

impl FrameOp {
    /// Serializes this operation to its canonical JSON representation.
    #[must_use]
    pub fn to_json(&self) -> Value {
        let mut obj = Map::new();
        match self {
            Self::Add {
                id,
                parent,
                index,
                kind,
                region,
                props,
                text,
            } => {
                obj.insert("op".to_string(), Value::String("add".to_string()));
                obj.insert("id".to_string(), Value::String(id.clone()));
                if let Some(p) = parent {
                    obj.insert("parent".to_string(), Value::String(p.clone()));
                }
                if let Some(i) = index {
                    obj.insert("index".to_string(), Value::from(*i as u64));
                }
                obj.insert("kind".to_string(), Value::String(kind.as_str().to_string()));
                if let Some(r) = region {
                    obj.insert("region".to_string(), Value::String(r.as_str().to_string()));
                }
                if !props.is_empty() {
                    let mut pmap = Map::new();
                    for (k, v) in props {
                        pmap.insert(k.clone(), v.clone());
                    }
                    obj.insert("props".to_string(), Value::Object(pmap));
                }
                if let Some(t) = text {
                    obj.insert("text".to_string(), Value::String(t.clone()));
                }
            }
            Self::Set { id, props } => {
                obj.insert("op".to_string(), Value::String("set".to_string()));
                obj.insert("id".to_string(), Value::String(id.clone()));
                let mut pmap = Map::new();
                for (k, v) in props {
                    pmap.insert(k.clone(), v.clone());
                }
                obj.insert("props".to_string(), Value::Object(pmap));
            }
            Self::Text { id, mode, text } => {
                obj.insert("op".to_string(), Value::String("text".to_string()));
                obj.insert("id".to_string(), Value::String(id.clone()));
                obj.insert("mode".to_string(), Value::String(mode.as_str().to_string()));
                obj.insert("text".to_string(), Value::String(text.clone()));
            }
            Self::Splice {
                id,
                start,
                delete,
                insert,
            } => {
                obj.insert("op".to_string(), Value::String("splice".to_string()));
                obj.insert("id".to_string(), Value::String(id.clone()));
                obj.insert("start".to_string(), Value::from(*start as u64));
                obj.insert("delete".to_string(), Value::from(*delete as u64));
                obj.insert("insert".to_string(), Value::String(insert.clone()));
            }
            Self::Move { id, parent, index } => {
                obj.insert("op".to_string(), Value::String("move".to_string()));
                obj.insert("id".to_string(), Value::String(id.clone()));
                if let Some(p) = parent {
                    obj.insert("parent".to_string(), Value::String(p.clone()));
                }
                if let Some(i) = index {
                    obj.insert("index".to_string(), Value::from(*i as u64));
                }
            }
            Self::Del { id } => {
                obj.insert("op".to_string(), Value::String("del".to_string()));
                obj.insert("id".to_string(), Value::String(id.clone()));
            }
            Self::Settle { seq } => {
                obj.insert("op".to_string(), Value::String("settle".to_string()));
                obj.insert("seq".to_string(), Value::from(*seq));
            }
            Self::Focus { id } => {
                obj.insert("op".to_string(), Value::String("focus".to_string()));
                if let Some(id) = id {
                    obj.insert("id".to_string(), Value::String(id.clone()));
                } else {
                    obj.insert("id".to_string(), Value::Null);
                }
            }
            Self::Reveal { id, align } => {
                obj.insert("op".to_string(), Value::String("reveal".to_string()));
                obj.insert("id".to_string(), Value::String(id.clone()));
                obj.insert(
                    "align".to_string(),
                    Value::String(align.as_str().to_string()),
                );
            }
            Self::Scroll { id, step } => {
                obj.insert("op".to_string(), Value::String("scroll".to_string()));
                obj.insert("id".to_string(), Value::String(id.clone()));
                obj.insert("step".to_string(), step.to_json());
            }
            Self::Suspend => {
                obj.insert("op".to_string(), Value::String("suspend".to_string()));
            }
            Self::Resume => {
                obj.insert("op".to_string(), Value::String("resume".to_string()));
            }
        }
        Value::Object(obj)
    }

    /// Parses a [`FrameOp`] from a JSON object.
    pub fn from_json(value: &Value) -> Result<Self, ProtocolError> {
        let obj = value
            .as_object()
            .ok_or_else(|| ProtocolError("frame op must be a JSON object".to_string()))?;
        let op = req_str(obj, "op")?;
        match op {
            "add" => {
                let id = req_str(obj, "id")?.to_string();
                let parent = opt_str(obj, "parent")?.map(str::to_string);
                let index = opt_usize(obj, "index")?;
                let kind_str = req_str(obj, "kind")?;
                let kind = NodeKind::parse(kind_str)
                    .ok_or_else(|| ProtocolError(format!("unknown node kind '{kind_str}'")))?;
                let region = match opt_str(obj, "region")? {
                    Some(r) => Some(
                        Region::parse(r)
                            .ok_or_else(|| ProtocolError(format!("unknown region '{r}'")))?,
                    ),
                    None => None,
                };
                let props = opt_props(obj, "props")?;
                let text = opt_str(obj, "text")?.map(str::to_string);
                Ok(Self::Add {
                    id,
                    parent,
                    index,
                    kind,
                    region,
                    props,
                    text,
                })
            }
            "set" => {
                let id = req_str(obj, "id")?.to_string();
                let props = opt_props(obj, "props")?;
                Ok(Self::Set { id, props })
            }
            "text" => {
                let id = req_str(obj, "id")?.to_string();
                let mode = match opt_str(obj, "mode")? {
                    Some(m) => TextMode::parse(m)
                        .ok_or_else(|| ProtocolError(format!("unknown text mode '{m}'")))?,
                    None => TextMode::Replace,
                };
                let text = req_str(obj, "text")?.to_string();
                Ok(Self::Text { id, mode, text })
            }
            "splice" => {
                let id = req_str(obj, "id")?.to_string();
                let start = req_usize(obj, "start")?;
                let delete = opt_usize(obj, "delete")?.unwrap_or(0);
                let insert = opt_str(obj, "insert")?.unwrap_or("").to_string();
                Ok(Self::Splice {
                    id,
                    start,
                    delete,
                    insert,
                })
            }
            "move" => {
                let id = req_str(obj, "id")?.to_string();
                let parent = opt_str(obj, "parent")?.map(str::to_string);
                let index = opt_usize(obj, "index")?;
                Ok(Self::Move { id, parent, index })
            }
            "del" => {
                let id = req_str(obj, "id")?.to_string();
                Ok(Self::Del { id })
            }
            "settle" => {
                let seq = obj
                    .get("seq")
                    .and_then(Value::as_u64)
                    .ok_or_else(|| ProtocolError("settle op requires u64 'seq'".to_string()))?;
                Ok(Self::Settle { seq })
            }
            "focus" => {
                let id = opt_str(obj, "id")?.map(str::to_string);
                Ok(Self::Focus { id })
            }
            "reveal" => {
                let id = req_str(obj, "id")?.to_string();
                let align = match opt_str(obj, "align")? {
                    Some(a) => RevealAlign::parse(a)
                        .ok_or_else(|| ProtocolError(format!("unknown reveal align '{a}'")))?,
                    None => RevealAlign::Nearest,
                };
                Ok(Self::Reveal { id, align })
            }
            "scroll" => {
                let id = req_str(obj, "id")?.to_string();
                let step_val = obj
                    .get("step")
                    .ok_or_else(|| ProtocolError("scroll op requires 'step'".to_string()))?;
                let step = ScrollStep::from_json(step_val)?;
                Ok(Self::Scroll { id, step })
            }
            "suspend" => Ok(Self::Suspend),
            "resume" => Ok(Self::Resume),
            other => Err(ProtocolError(format!("unknown frame op '{other}'"))),
        }
    }
}

/// A batch of atomic [`FrameOp`] mutations delivered in a `frame` message.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FrameBatch {
    /// Monotonic frame sequence number.
    pub seq: u64,
    /// Ordered atomic operations to apply.
    pub ops: Vec<FrameOp>,
}

impl FrameBatch {
    /// Parses a [`FrameBatch`] from JSON (`{"seq": ..., "ops": [...]}` or a bare array of ops).
    pub fn from_json(value: &Value) -> Result<Self, ProtocolError> {
        let (seq, ops_slice) = match value {
            Value::Array(arr) => (0, arr.as_slice()),
            Value::Object(obj) => {
                let seq = obj.get("seq").and_then(Value::as_u64).unwrap_or(0);
                let ops_arr = obj
                    .get("ops")
                    .and_then(Value::as_array)
                    .ok_or_else(|| ProtocolError("frame batch requires array 'ops'".to_string()))?;
                (seq, ops_arr.as_slice())
            }
            _ => {
                return Err(ProtocolError(
                    "frame payload must be a JSON object or op array".to_string(),
                ));
            }
        };
        if ops_slice.len() > MAX_OPS_PER_FRAME {
            return Err(ProtocolError(format!(
                "frame op count ({}) exceeds limit ({MAX_OPS_PER_FRAME})",
                ops_slice.len()
            )));
        }
        let mut ops = Vec::with_capacity(ops_slice.len());
        for item in ops_slice {
            ops.push(FrameOp::from_json(item)?);
        }
        Ok(Self { seq, ops })
    }

    /// Serializes this batch to JSON.
    #[must_use]
    pub fn to_json(&self) -> Value {
        let mut obj = Map::new();
        obj.insert("seq".to_string(), Value::from(self.seq));
        obj.insert(
            "ops".to_string(),
            Value::Array(self.ops.iter().map(FrameOp::to_json).collect()),
        );
        Value::Object(obj)
    }
}

/// Payload for an `open` message creating or reconfiguring a surface.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenSurface {
    /// Surface identifier.
    pub id: String,
    /// Surface presentation mode.
    pub mode: SurfaceMode,
    /// Initial layout region.
    pub region: Region,
    /// Optional human-readable title.
    pub title: Option<String>,
    /// Optional requested terminal columns.
    pub cols: Option<u16>,
    /// Optional requested terminal rows.
    pub rows: Option<u16>,
}

impl OpenSurface {
    /// Parses an [`OpenSurface`] payload from JSON, falling back to `fallback_id` when omitted.
    pub fn from_json(value: &Value, fallback_id: Option<&str>) -> Result<Self, ProtocolError> {
        let obj = value
            .as_object()
            .ok_or_else(|| ProtocolError("open payload must be a JSON object".to_string()))?;
        let id = match opt_str(obj, "id")? {
            Some(s) if !s.is_empty() => s.to_string(),
            _ => match fallback_id {
                Some(s) if !s.is_empty() => s.to_string(),
                _ => {
                    return Err(ProtocolError(
                        "open payload requires non-empty 'id'".to_string(),
                    ));
                }
            },
        };
        let mode = match opt_str(obj, "mode")? {
            Some(m) => SurfaceMode::parse(m)
                .ok_or_else(|| ProtocolError(format!("unknown surface mode '{m}'")))?,
            None => SurfaceMode::Inline,
        };
        let region = match opt_str(obj, "region")? {
            Some(r) => {
                Region::parse(r).ok_or_else(|| ProtocolError(format!("unknown region '{r}'")))?
            }
            None => Region::Main,
        };
        let title = opt_str(obj, "title")?.map(str::to_string);
        let cols = opt_u16(obj, "cols")?;
        let rows = opt_u16(obj, "rows")?;
        Ok(Self {
            id,
            mode,
            region,
            title,
            cols,
            rows,
        })
    }

    /// Serializes this [`OpenSurface`] payload to JSON.
    #[must_use]
    pub fn to_json(&self) -> Value {
        let mut obj = Map::new();
        obj.insert("id".to_string(), Value::String(self.id.clone()));
        obj.insert(
            "mode".to_string(),
            Value::String(self.mode.as_str().to_string()),
        );
        obj.insert(
            "region".to_string(),
            Value::String(self.region.as_str().to_string()),
        );
        if let Some(title) = &self.title {
            obj.insert("title".to_string(), Value::String(title.clone()));
        }
        if let Some(cols) = self.cols {
            obj.insert("cols".to_string(), Value::from(cols));
        }
        if let Some(rows) = self.rows {
            obj.insert("rows".to_string(), Value::from(rows));
        }
        Value::Object(obj)
    }
}

/// Host handshake payload emitted in response to [`TspVerb::Query`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HelloPayload {
    /// Protocol version (`TSP_VERSION`).
    pub version: u32,
    /// Initial frame credit window (`TSP_CREDITS`).
    pub credits: u32,
    /// Capabilities advertised by the host.
    pub capabilities: Vec<Capability>,
    /// Host viewport width in cells.
    pub cols: u16,
    /// Host viewport height in cells.
    pub rows: u16,
    /// Optional theme identifier (`"dark"`, `"light"`, etc.).
    pub theme: Option<String>,
}

impl HelloPayload {
    /// Builds a default TSP v1 handshake advertising all 17 capabilities.
    #[must_use]
    pub fn default_v1(cols: u16, rows: u16) -> Self {
        Self {
            version: TSP_VERSION,
            credits: TSP_CREDITS,
            capabilities: Capability::ALL.to_vec(),
            cols,
            rows,
            theme: None,
        }
    }

    /// Serializes this handshake payload to JSON.
    #[must_use]
    pub fn to_json(&self) -> Value {
        let mut obj = Map::new();
        obj.insert("version".to_string(), Value::from(self.version));
        obj.insert("credits".to_string(), Value::from(self.credits));
        obj.insert(
            "capabilities".to_string(),
            Value::Array(
                self.capabilities
                    .iter()
                    .map(|c| Value::String(c.as_str().to_string()))
                    .collect(),
            ),
        );
        obj.insert("cols".to_string(), Value::from(self.cols));
        obj.insert("rows".to_string(), Value::from(self.rows));
        if let Some(theme) = &self.theme {
            obj.insert("theme".to_string(), Value::String(theme.clone()));
        }
        Value::Object(obj)
    }

    /// Parses a [`HelloPayload`] from JSON.
    pub fn from_json(value: &Value) -> Result<Self, ProtocolError> {
        let obj = value
            .as_object()
            .ok_or_else(|| ProtocolError("hello payload must be a JSON object".to_string()))?;
        let version = obj
            .get("version")
            .and_then(Value::as_u64)
            .and_then(|v| u32::try_from(v).ok())
            .ok_or_else(|| ProtocolError("hello payload requires u32 'version'".to_string()))?;
        let credits = obj
            .get("credits")
            .and_then(Value::as_u64)
            .and_then(|v| u32::try_from(v).ok())
            .unwrap_or(TSP_CREDITS);
        let mut capabilities = Vec::new();
        if let Some(arr) = obj.get("capabilities").and_then(Value::as_array) {
            for item in arr {
                let s = item.as_str().ok_or_else(|| {
                    ProtocolError("capability entry must be a string".to_string())
                })?;
                if let Some(cap) = Capability::parse(s) {
                    capabilities.push(cap);
                }
            }
        }
        let cols = opt_u16(obj, "cols")?.unwrap_or(80);
        let rows = opt_u16(obj, "rows")?.unwrap_or(24);
        let theme = opt_str(obj, "theme")?.map(str::to_string);
        Ok(Self {
            version,
            credits,
            capabilities,
            cols,
            rows,
            theme,
        })
    }
}

/// Outbound interaction and lifecycle events emitted by a host back to the client program.
#[derive(Clone, Debug, PartialEq)]
pub enum WireEvent {
    /// User clicked or activated a node.
    Click {
        /// Activated node identifier.
        id: String,
    },
    /// User modified the value of an input node.
    Change {
        /// Target input node identifier.
        id: String,
        /// Updated value.
        value: Value,
    },
    /// User submitted a form or input control.
    Submit {
        /// Submitted node identifier.
        id: String,
        /// Optional submitted payload value.
        value: Option<Value>,
    },
    /// Keyboard focus changed inside the surface.
    Focus {
        /// Newly focused node identifier, or `None` when blurred.
        id: Option<String>,
    },
    /// Key press routed to a surface or focused node.
    Key {
        /// Optional focused node identifier.
        id: Option<String>,
        /// Key name (e.g. `"Enter"`, `"Escape"`, `"a"`).
        key: String,
        /// Active modifier names (e.g. `"ctrl"`, `"shift"`).
        modifiers: Vec<String>,
    },
    /// Scroll viewport offset changed.
    Scroll {
        /// Scrollable node identifier.
        id: String,
        /// Vertical scroll offset in logical pixels.
        offset_y: f64,
    },
    /// Surface viewport resized.
    Resize {
        /// New width in character cells.
        cols: u16,
        /// New height in character cells.
        rows: u16,
    },
    /// Host granted flow-control frame credits after settling a frame.
    Credit {
        /// Number of credits released.
        granted: u32,
        /// Latest settled frame sequence number.
        settled_seq: u64,
    },
    /// Surface closed by the host or user.
    Close {
        /// Optional closure reason.
        reason: Option<String>,
    },
}

impl WireEvent {
    /// Serializes this event to JSON.
    #[must_use]
    pub fn to_json(&self) -> Value {
        let mut obj = Map::new();
        match self {
            Self::Click { id } => {
                obj.insert("type".to_string(), Value::String("click".to_string()));
                obj.insert("id".to_string(), Value::String(id.clone()));
            }
            Self::Change { id, value } => {
                obj.insert("type".to_string(), Value::String("change".to_string()));
                obj.insert("id".to_string(), Value::String(id.clone()));
                obj.insert("value".to_string(), value.clone());
            }
            Self::Submit { id, value } => {
                obj.insert("type".to_string(), Value::String("submit".to_string()));
                obj.insert("id".to_string(), Value::String(id.clone()));
                if let Some(v) = value {
                    obj.insert("value".to_string(), v.clone());
                }
            }
            Self::Focus { id } => {
                obj.insert("type".to_string(), Value::String("focus".to_string()));
                if let Some(id) = id {
                    obj.insert("id".to_string(), Value::String(id.clone()));
                } else {
                    obj.insert("id".to_string(), Value::Null);
                }
            }
            Self::Key { id, key, modifiers } => {
                obj.insert("type".to_string(), Value::String("key".to_string()));
                if let Some(id) = id {
                    obj.insert("id".to_string(), Value::String(id.clone()));
                }
                obj.insert("key".to_string(), Value::String(key.clone()));
                if !modifiers.is_empty() {
                    obj.insert(
                        "modifiers".to_string(),
                        Value::Array(modifiers.iter().cloned().map(Value::String).collect()),
                    );
                }
            }
            Self::Scroll { id, offset_y } => {
                obj.insert("type".to_string(), Value::String("scroll".to_string()));
                obj.insert("id".to_string(), Value::String(id.clone()));
                obj.insert("offset_y".to_string(), Value::from(*offset_y));
            }
            Self::Resize { cols, rows } => {
                obj.insert("type".to_string(), Value::String("resize".to_string()));
                obj.insert("cols".to_string(), Value::from(*cols));
                obj.insert("rows".to_string(), Value::from(*rows));
            }
            Self::Credit {
                granted,
                settled_seq,
            } => {
                obj.insert("type".to_string(), Value::String("credit".to_string()));
                obj.insert("granted".to_string(), Value::from(*granted));
                obj.insert("settled_seq".to_string(), Value::from(*settled_seq));
            }
            Self::Close { reason } => {
                obj.insert("type".to_string(), Value::String("close".to_string()));
                if let Some(r) = reason {
                    obj.insert("reason".to_string(), Value::String(r.clone()));
                }
            }
        }
        Value::Object(obj)
    }

    /// Parses a [`WireEvent`] from JSON.
    pub fn from_json(value: &Value) -> Result<Self, ProtocolError> {
        let obj = value
            .as_object()
            .ok_or_else(|| ProtocolError("wire event must be a JSON object".to_string()))?;
        let kind = req_str(obj, "type")?;
        match kind {
            "click" => Ok(Self::Click {
                id: req_str(obj, "id")?.to_string(),
            }),
            "change" => {
                let id = req_str(obj, "id")?.to_string();
                let value = obj.get("value").cloned().unwrap_or(Value::Null);
                Ok(Self::Change { id, value })
            }
            "submit" => {
                let id = req_str(obj, "id")?.to_string();
                let value = obj.get("value").cloned();
                Ok(Self::Submit { id, value })
            }
            "focus" => Ok(Self::Focus {
                id: opt_str(obj, "id")?.map(str::to_string),
            }),
            "key" => {
                let id = opt_str(obj, "id")?.map(str::to_string);
                let key = req_str(obj, "key")?.to_string();
                let mut modifiers = Vec::new();
                if let Some(arr) = obj.get("modifiers").and_then(Value::as_array) {
                    for m in arr {
                        let s = m.as_str().ok_or_else(|| {
                            ProtocolError("modifier entry must be a string".to_string())
                        })?;
                        modifiers.push(s.to_string());
                    }
                }
                Ok(Self::Key { id, key, modifiers })
            }
            "scroll" => {
                let id = req_str(obj, "id")?.to_string();
                let offset_y = obj
                    .get("offset_y")
                    .and_then(Value::as_f64)
                    .filter(|v| v.is_finite())
                    .ok_or_else(|| {
                        ProtocolError("scroll event requires finite 'offset_y'".to_string())
                    })?;
                Ok(Self::Scroll { id, offset_y })
            }
            "resize" => {
                let cols = opt_u16(obj, "cols")?
                    .ok_or_else(|| ProtocolError("resize event requires 'cols'".to_string()))?;
                let rows = opt_u16(obj, "rows")?
                    .ok_or_else(|| ProtocolError("resize event requires 'rows'".to_string()))?;
                Ok(Self::Resize { cols, rows })
            }
            "credit" => {
                let granted = obj
                    .get("granted")
                    .and_then(Value::as_u64)
                    .and_then(|v| u32::try_from(v).ok())
                    .ok_or_else(|| {
                        ProtocolError("credit event requires u32 'granted'".to_string())
                    })?;
                let settled_seq =
                    obj.get("settled_seq")
                        .and_then(Value::as_u64)
                        .ok_or_else(|| {
                            ProtocolError("credit event requires u64 'settled_seq'".to_string())
                        })?;
                Ok(Self::Credit {
                    granted,
                    settled_seq,
                })
            }
            "close" => Ok(Self::Close {
                reason: opt_str(obj, "reason")?.map(str::to_string),
            }),
            other => Err(ProtocolError(format!("unknown wire event '{other}'"))),
        }
    }
}

fn req_str<'a>(obj: &'a Map<String, Value>, key: &str) -> Result<&'a str, ProtocolError> {
    obj.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| ProtocolError(format!("missing string field '{key}'")))
}

fn opt_str<'a>(obj: &'a Map<String, Value>, key: &str) -> Result<Option<&'a str>, ProtocolError> {
    match obj.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.as_str())),
        Some(_) => Err(ProtocolError(format!("field '{key}' must be a string"))),
    }
}

fn req_usize(obj: &Map<String, Value>, key: &str) -> Result<usize, ProtocolError> {
    obj.get(key)
        .and_then(Value::as_u64)
        .and_then(|v| usize::try_from(v).ok())
        .ok_or_else(|| ProtocolError(format!("missing non-negative integer field '{key}'")))
}

fn opt_usize(obj: &Map<String, Value>, key: &str) -> Result<Option<usize>, ProtocolError> {
    match obj.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v
            .as_u64()
            .and_then(|n| usize::try_from(n).ok())
            .map(Some)
            .ok_or_else(|| ProtocolError(format!("field '{key}' must be a non-negative integer"))),
    }
}

fn opt_u16(obj: &Map<String, Value>, key: &str) -> Result<Option<u16>, ProtocolError> {
    match obj.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v
            .as_u64()
            .and_then(|n| u16::try_from(n).ok())
            .map(Some)
            .ok_or_else(|| ProtocolError(format!("field '{key}' must be a u16"))),
    }
}

fn opt_props(
    obj: &Map<String, Value>,
    key: &str,
) -> Result<BTreeMap<String, Value>, ProtocolError> {
    match obj.get(key) {
        None | Some(Value::Null) => Ok(BTreeMap::new()),
        Some(Value::Object(map)) => Ok(map.iter().map(|(k, v)| (k.clone(), v.clone())).collect()),
        Some(_) => Err(ProtocolError(format!("field '{key}' must be an object"))),
    }
}
