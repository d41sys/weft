//! The gallery's catalog: one entry per component of the kit, in the groups of the Once UI docs
//! (Basics, then the components overview, then Form controls, Data, Effects, Modules and
//! Blocks). The sidebar, the search, the routes and the page dispatch are all read from it, so
//! a page exists exactly when its entry does; it is also the kit's runtime catalog: every
//! component, what it is for, and the words it is found by.
//!
//! The tests below keep it whole: a public component of the kit (a public type with a `build`
//! method, in the layer modules of `kit/src/lib.rs`) that no entry names fails them, and so does
//! an entry that names a type the kit does not export.

use weft_kit::{Route, fuzzy_match};

/// A group of the sidebar, in the order it shows them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Group {
    /// Basics.
    Basics,
    /// Layout.
    Layout,
    /// Surfaces.
    Surfaces,
    /// Content.
    Content,
    /// Navigation.
    Navigation,
    /// Overlays.
    Overlays,
    /// Status & feedback.
    Status,
    /// Identity.
    Identity,
    /// Scrolling.
    Scrolling,
    /// Motion.
    Motion,
    /// Theming.
    Theming,
    /// Behaviour.
    Behaviour,
    /// Form controls.
    FormControls,
    /// Data.
    Data,
    /// Effects.
    Effects,
    /// Modules.
    Modules,
    /// Blocks.
    Blocks,
}

/// The directory under `pages/` that holds a group's pages (one agent each while they are
/// being built).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    /// `pages/foundation_layout`: Basics, Layout, Surfaces and Content.
    FoundationLayout,
    /// `pages/nav_overlay_status`: Navigation, Overlays, Status & feedback and Identity.
    NavOverlayStatus,
    /// `pages/motion_effects_theming`: Scrolling, Motion, Theming, Behaviour and Effects.
    MotionEffectsTheming,
    /// `pages/forms_data`: Form controls and Data.
    FormsData,
    /// `pages/modules_blocks`: Modules and Blocks.
    ModulesBlocks,
}

impl Group {
    /// Every group, in sidebar order.
    pub const ALL: [Group; 17] = [
        Group::Basics,
        Group::Layout,
        Group::Surfaces,
        Group::Content,
        Group::Navigation,
        Group::Overlays,
        Group::Status,
        Group::Identity,
        Group::Scrolling,
        Group::Motion,
        Group::Theming,
        Group::Behaviour,
        Group::FormControls,
        Group::Data,
        Group::Effects,
        Group::Modules,
        Group::Blocks,
    ];

    fn row(self) -> (&'static str, &'static str, Dir) {
        match self {
            Group::Basics => ("Basics", "basics", Dir::FoundationLayout),
            Group::Layout => ("Layout", "layout", Dir::FoundationLayout),
            Group::Surfaces => ("Surfaces", "surfaces", Dir::FoundationLayout),
            Group::Content => ("Content", "content", Dir::FoundationLayout),
            Group::Navigation => ("Navigation", "navigation", Dir::NavOverlayStatus),
            Group::Overlays => ("Overlays", "overlays", Dir::NavOverlayStatus),
            Group::Status => ("Status & feedback", "status", Dir::NavOverlayStatus),
            Group::Identity => ("Identity", "identity", Dir::NavOverlayStatus),
            Group::Scrolling => ("Scrolling", "scrolling", Dir::MotionEffectsTheming),
            Group::Motion => ("Motion", "motion", Dir::MotionEffectsTheming),
            Group::Theming => ("Theming", "theming", Dir::MotionEffectsTheming),
            Group::Behaviour => ("Behaviour", "behaviour", Dir::MotionEffectsTheming),
            Group::FormControls => ("Form controls", "form-controls", Dir::FormsData),
            Group::Data => ("Data", "data", Dir::FormsData),
            Group::Effects => ("Effects", "effects", Dir::MotionEffectsTheming),
            Group::Modules => ("Modules", "modules", Dir::ModulesBlocks),
            Group::Blocks => ("Blocks", "blocks", Dir::ModulesBlocks),
        }
    }

    /// The heading in the sidebar.
    pub fn title(self) -> &'static str {
        self.row().0
    }

    /// The first segment of the routes of its pages (`/form-controls/select`).
    pub fn slug(self) -> &'static str {
        self.row().1
    }

    /// The directory of its pages.
    pub fn dir(self) -> Dir {
        self.row().2
    }
}

/// One component's page: its route is `/<group slug>/<id>`.
#[derive(Debug, PartialEq, Eq)]
pub struct Entry {
    /// Unique, kebab case: the route's last segment, `--page <id>`, and the stem of keys
    /// (`page-<id>`).
    pub id: &'static str,
    /// The Once UI name where there is one, else the kit's.
    pub title: &'static str,
    /// The group it is listed under.
    pub group: Group,
    /// One line on what it is for: the page's lead and the search's.
    pub summary: &'static str,
    /// Words it is found by, space separated (besides its title and its types).
    pub keywords: &'static str,
    /// The kit's public types the page documents: each public component of the kit is named
    /// by exactly one entry.
    pub types: &'static [&'static str],
}

impl Entry {
    /// The route of its page.
    pub fn path(&self) -> String {
        format!("/{}/{}", self.group.slug(), self.id)
    }

    /// Whether the search `query` finds it: a fuzzy match on the title, or on one of the
    /// keywords or types. An empty query finds everything.
    pub fn matches(&self, query: &str) -> bool {
        let query = query.trim();
        query.is_empty()
            || fuzzy_match(query, self.title, false).is_some()
            || self
                .keywords
                .split_whitespace()
                .chain(self.types.iter().copied())
                .any(|word| fuzzy_match(query, word, false).is_some())
    }
}

impl Route for &'static Entry {
    fn parse(path: &str) -> Option<Self> {
        let path = path.split(['?', '#']).next()?.trim_matches('/');
        let (group, id) = path.split_once('/')?;
        find(id).filter(|e| e.group.slug() == group)
    }

    fn format(&self) -> String {
        self.path()
    }
}

/// The entry with this id.
pub fn find(id: &str) -> Option<&'static Entry> {
    ENTRIES.iter().find(|e| e.id == id)
}

/// The entries the sidebar shows first.
pub fn home() -> &'static Entry {
    &ENTRIES[0]
}

const fn e(
    id: &'static str,
    title: &'static str,
    group: Group,
    summary: &'static str,
    keywords: &'static str,
    types: &'static [&'static str],
) -> Entry {
    Entry {
        id,
        title,
        group,
        summary,
        keywords,
        types,
    }
}

/// Every entry, grouped and in sidebar order.
pub static ENTRIES: &[Entry] = &[
    // Basics
    e(
        "structure",
        "Structure",
        Group::Basics,
        "How a page is put together: rows and columns, spacing from gaps, and the layers of the kit.",
        "layout flex col row gap padding compose page anatomy layers",
        &[],
    ),
    e(
        "color",
        "Color",
        Group::Basics,
        "The colour tokens of the theme: surfaces, ink, lines, the accent and the tones.",
        "tokens palette surface accent tone scheme light dark swatch",
        &[],
    ),
    e(
        "spacing",
        "Spacing",
        Group::Basics,
        "The spacing scale every gap and padding comes from, and how density rescales it.",
        "tokens gap padding density scale grid",
        &[],
    ),
    e(
        "typography",
        "Typography",
        Group::Basics,
        "The type scale: five sizes, four weights and the inks, through Heading and Text.",
        "type scale font size weight mono heading text",
        &[],
    ),
    e(
        "border",
        "Border",
        Group::Basics,
        "Corner radii and hairlines: the shape language the corner style sets.",
        "radius radii corners sharp soft round line hairline",
        &[],
    ),
    e(
        "icons",
        "Icons",
        Group::Basics,
        "The built-in vector icon set, by name, and how an app swaps in its own.",
        "glyph builtin vector icon set",
        &["IconProvider"],
    ),
    e(
        "breakpoints",
        "Breakpoints",
        Group::Basics,
        "The width bands a layout answers to, and values that change per band.",
        "responsive width compact wide",
        &["Breakpoint", "Responsive", "Layout"],
    ),
    e(
        "tokens",
        "Tokens",
        Group::Basics,
        "Design-token systems side by side, and a table of token parity between design and code.",
        "design tokens variables parity system",
        &["DesignSystemGallery", "TokenParityTable"],
    ),
    // Layout
    e(
        "flex",
        "Flex",
        Group::Layout,
        "A box that lays its children out along one axis (Once UI's Flex), with every value from the theme's tokens.",
        "row col stack axis",
        &["Flex"],
    ),
    e(
        "grid",
        "Grid",
        Group::Layout,
        "Children laid out in two directions (Once UI's Grid).",
        "columns masonry auto fit",
        &["Grid"],
    ),
    e(
        "split-view",
        "SplitView",
        Group::Layout,
        "Two panes and a divider.",
        "panes resizable divider",
        &["Split"],
    ),
    e(
        "line",
        "Line",
        Group::Layout,
        "A 1 px hairline in the theme's line colour, horizontal (the default) or vertical,.",
        "divider rule separator hairline",
        &["Divider"],
    ),
    e(
        "mask",
        "Mask",
        Group::Layout,
        "Content seen through a soft window (Once UI's Mask).",
        "reveal shape spotlight",
        &["Mask"],
    ),
    e(
        "section",
        "Section",
        Group::Layout,
        "One band of a landing page, laid out by its layout.",
        "page section landing layout",
        &["Section"],
    ),
    e(
        "aspect-ratio",
        "AspectRatio",
        Group::Layout,
        "Fixed aspect-ratio frame (width / ratio) with rounded clipping aspect-ratio.tsx.",
        "ratio media frame",
        &["AspectRatio"],
    ),
    e(
        "page",
        "Page",
        Group::Layout,
        "A region of an app with a title and a toolbar.",
        "region title toolbar",
        &["Page"],
    ),
    e(
        "grip",
        "Grip",
        Group::Layout,
        "A minimal 6-dot drag handle used on sortable rows, split panes, and draggable tabs.",
        "resize handle drag",
        &["Grip"],
    ),
    // Surfaces
    e(
        "card",
        "Card",
        Group::Surfaces,
        "A surface that holds content, raised, as a panel or sunken, and pressable or selectable.",
        "surface panel raised pressable",
        &["Card"],
    ),
    e(
        "background",
        "Background",
        Group::Surfaces,
        "Decorative layers behind content (Once UI's Background).",
        "gradient dots grid lines",
        &["Background"],
    ),
    e(
        "fade",
        "Fade",
        Group::Surfaces,
        "An overlay along one edge of a box that goes from the colour of the surface behind.",
        "edge dissolve gradient",
        &["Fade"],
    ),
    e(
        "banner",
        "Banner",
        Group::Surfaces,
        "A banner, also Once UI's Feedback.",
        "announcement strip feedback alert notice",
        &["Banner"],
    ),
    e(
        "book",
        "Book",
        Group::Surfaces,
        "Pages shown two at a time as an open book (a reader, a catalogue, a portfolio).",
        "cover 3d publication",
        &["Book"],
    ),
    e(
        "accordion",
        "Accordion",
        Group::Surfaces,
        "A stacked group of collapsible sections with hairline dividers and arrow-key header navigation.",
        "accordion group expand collapse",
        &["Accordion"],
    ),
    e(
        "collapsible",
        "Collapsible",
        Group::Surfaces,
        "A clean expandable section with a clickable header, chevron indicator, and hidden body.",
        "disclosure expand collapse details",
        &["Collapsible", "Disclosure"],
    ),
    // Content
    e(
        "heading",
        "Heading",
        Group::Content,
        "A title on the type scale.",
        "title type scale",
        &["Heading"],
    ),
    e(
        "text",
        "Text",
        Group::Content,
        "Words on the type scale, in an ink or a tone.",
        "body copy type scale",
        &["Text"],
    ),
    e(
        "block-quote",
        "BlockQuote",
        Group::Content,
        "A pulled quotation (Once UI's BlockQuote).",
        "quote citation",
        &["BlockQuote"],
    ),
    e(
        "inline-code",
        "InlineCode",
        Group::Content,
        "Code inside a sentence (Once UI's InlineCode).",
        "code mono",
        &["InlineCode"],
    ),
    e(
        "kbd",
        "Kbd",
        Group::Content,
        "A key or a keyboard shortcut.",
        "key shortcut keycap keybind",
        &["Kbd"],
    ),
    e(
        "list",
        "List",
        Group::Content,
        "A clean styled interactive list with hairline dividers, selection state, and keyboard navigation.",
        "ordered unordered items list item",
        &["List"],
    ),
    e(
        "table",
        "Table",
        Group::Content,
        "Rows and columns: sortable, resizable, editable, with a sticky header.",
        "data table rows columns sort",
        &["Table"],
    ),
    e(
        "tree",
        "Tree",
        Group::Content,
        "A tree of items with lazy children and moving by dragging; FileTree for files.",
        "file tree folders hierarchy",
        &["Tree", "FileTree"],
    ),
    e(
        "tree-table",
        "TreeTable",
        Group::Content,
        "A bordered data table with expandable nested rows (single-click toggles branch expansion).",
        "tree table hierarchy rows",
        &["TreeTable"],
    ),
    e(
        "check-tree",
        "CheckTree",
        Group::Content,
        "A hierarchical tree with tri-state checkboxes (Off / Mixed / On) and single-click branch expand/collapse.",
        "tree checkboxes",
        &["CheckTree"],
    ),
    e(
        "description-list",
        "DescriptionList",
        Group::Content,
        "A bordered structured key-value inspector list with aligned label column and 1 px hairlines.",
        "key value definition",
        &["DescriptionList"],
    ),
    e(
        "timeline",
        "Timeline",
        Group::Content,
        "A vertical sequence of timestamped events linked by a hairline rail.",
        "events history order",
        &["Timeline"],
    ),
    e(
        "note",
        "Note",
        Group::Content,
        "Clean structured communication document combining rich Markdown with compact status blocks.",
        "callout note steps",
        &["Note"],
    ),
    e(
        "media",
        "Media",
        Group::Content,
        "A picture in a frame (Once UI's Media).",
        "image video picture",
        &["Media"],
    ),
    e(
        "media-players",
        "MediaPlayers",
        Group::Content,
        "Audio and video players with real controls.",
        "audio video player controls",
        &["MediaPlayer", "MediaControls"],
    ),
    e(
        "compare-image",
        "CompareImage",
        Group::Content,
        "Interactive before/after split comparison viewport.",
        "before after slider",
        &["CompareSlider"],
    ),
    e(
        "image-zoom",
        "ImageZoom",
        Group::Content,
        "Clean interactive image viewer with wheel zoom, drag pan, floating HUD, and optional header.",
        "zoom image magnify",
        &["ImageZoom"],
    ),
    e(
        "photo-viewer",
        "PhotoViewer",
        Group::Content,
        "Fullscreen modal lightbox gallery (build_overlay) paired.",
        "lightbox gallery photos",
        &["PhotoViewer"],
    ),
    e(
        "logo",
        "Logo",
        Group::Content,
        "A brand's mark and its name (Once UI's Logo).",
        "brand mark monogram",
        &["Logo"],
    ),
    e(
        "logo-cloud",
        "LogoCloud",
        Group::Content,
        "Partner / customer social-proof logo strip.",
        "logos grid brands",
        &["LogoCloud"],
    ),
    e(
        "og-card",
        "OgCard",
        Group::Content,
        "A link preview.",
        "open graph link preview",
        &["OgCard"],
    ),
    e(
        "spoiler",
        "Spoiler",
        Group::Content,
        "Click-to-reveal redacted text or secret token pill (Spoiler).",
        "hidden reveal text",
        &["Spoiler"],
    ),
    // Navigation
    e(
        "smart-link",
        "SmartLink",
        Group::Navigation,
        "An accessible hyperlink with optional leading icon, external indicator, underline modes.",
        "link anchor href router",
        &["Link"],
    ),
    e(
        "button",
        "Button",
        Group::Navigation,
        "A button with words, and, if it has one, a picture before them.",
        "action press primary secondary",
        &["Button"],
    ),
    e(
        "icon-button",
        "IconButton",
        Group::Navigation,
        "A square button with a picture and a name, which is all a tool has of it.",
        "icon action",
        &["IconButton"],
    ),
    e(
        "toggle-button",
        "ToggleButton",
        Group::Navigation,
        "A two-state Button (Bold, Italic, Mute, Grid view).",
        "toggle pressed selected",
        &["Toggle"],
    ),
    e(
        "button-group",
        "ButtonGroup",
        Group::Navigation,
        "Related action buttons joined in one framed strip, with lines between them.",
        "buttons attached group",
        &["ButtonGroup"],
    ),
    e(
        "toggle-group",
        "ToggleGroup",
        Group::Navigation,
        "A row of related toggles (ToggleGroupItems), one or many of which are on, walked with the arrow keys.",
        "toggles choice group",
        &["ToggleGroup"],
    ),
    e(
        "split-button",
        "SplitButton",
        Group::Navigation,
        "A main action on the left and a chevron on the right that opens a menu of the other ways to do it.",
        "button menu split",
        &["SplitButton"],
    ),
    e(
        "copy-button",
        "CopyButton",
        Group::Navigation,
        "An IconButton that copies payload to the clipboard.",
        "copy clipboard",
        &["CopyButton"],
    ),
    e(
        "confirm-button",
        "ConfirmButton",
        Group::Navigation,
        "A compact button for what cannot be undone: the first press arms it, the second confirms.",
        "confirm danger twice",
        &["ConfirmButton"],
    ),
    e(
        "hold-to-confirm",
        "HoldToConfirm",
        Group::Navigation,
        "A confirmation that fills up press by press, or while held, before a destructive action goes through.",
        "hold press confirm",
        &["HoldToConfirm"],
    ),
    e(
        "download-button",
        "DownloadButton",
        Group::Navigation,
        "A download button that morphs from the offer, through its progress, to done.",
        "download progress",
        &["DownloadButton"],
    ),
    e(
        "arrow",
        "Arrow",
        Group::Navigation,
        "A decorative arrow.",
        "chevron animated arrow link",
        &["Arrow"],
    ),
    e(
        "segmented-control",
        "SegmentedControl",
        Group::Navigation,
        "One choice from a small set, on a sunken track whose raised pill slides to the one chosen.",
        "segmented choice pill",
        &["Segmented", "SegmentTrack"],
    ),
    e(
        "dropdown",
        "Dropdown",
        Group::Navigation,
        "A trigger and the panel it opens.",
        "menu trigger floating",
        &["Dropdown"],
    ),
    e(
        "option",
        "Option",
        Group::Navigation,
        "One row of a menu or a list.",
        "option row menu item",
        &["OptionRow"],
    ),
    e(
        "context-menu",
        "ContextMenu",
        Group::Navigation,
        "A menu that opens on a secondary click, or Shift+F10, over the element it wraps.",
        "right click menu",
        &["ContextMenu"],
    ),
    e(
        "menubar",
        "Menubar",
        Group::Navigation,
        "A horizontal desktop application menu bar (File, Edit, View, Help) whose menus are lists of MenuOptions.",
        "menu bar app menus",
        &["Menubar"],
    ),
    e(
        "nav-icon",
        "NavIcon",
        Group::Navigation,
        "The menu button of a narrow header.",
        "hamburger menu icon",
        &["NavIcon"],
    ),
    e(
        "scroll-to-top",
        "ScrollToTop",
        Group::Navigation,
        "A button that comes in once a scroll area is scrolled past an offset, and takes it back to the top.",
        "back to top",
        &["ScrollToTop"],
    ),
    e(
        "nav",
        "Nav",
        Group::Navigation,
        "An app's side navigation.",
        "navigation sidebar links nav item nav group",
        &["Nav"],
    ),
    e(
        "sidebar",
        "Sidebar",
        Group::Navigation,
        "A sidebar of sections and rows that collapses to a rail.",
        "side navigation sections rows",
        &["Sidebar"],
    ),
    e(
        "navigation-rail",
        "NavigationRail",
        Group::Navigation,
        "A vertical rail of destinations with an active pill, or a compact 44 px strip of icons.",
        "rail icons navigation",
        &["NavigationRail"],
    ),
    e(
        "header-menu",
        "HeaderMenu",
        Group::Navigation,
        "The links of a site's header, as NavItems and NavGroups.",
        "mobile header menu",
        &["HeaderMenu"],
    ),
    e(
        "breadcrumbs",
        "Breadcrumbs",
        Group::Navigation,
        "A path of links with a chevron between them.",
        "path crumbs",
        &["Breadcrumb"],
    ),
    e(
        "pagination",
        "Pagination",
        Group::Navigation,
        "Horizontal pagination bar with Previous, numbered page buttons, ellipsis, and Next.",
        "pages previous next",
        &["Pagination"],
    ),
    e(
        "tabs",
        "Tabs",
        Group::Navigation,
        "A strip of tabs over the panel each one opens, underlined or on a pill track, side by side or stacked.",
        "tab panels",
        &["Tabs"],
    ),
    e(
        "page-tabs",
        "PageTabs",
        Group::Navigation,
        "Tabs that are links.",
        "link tabs route",
        &["PageTabs"],
    ),
    e(
        "tab-bar",
        "TabBar",
        Group::Navigation,
        "A phone's bottom navigation.",
        "tab bar bottom",
        &["TabBar"],
    ),
    e(
        "tab-groups",
        "TabGroups",
        Group::Navigation,
        "A horizontal tab strip supporting color-coded collapsible tab groups alongside ungrouped tabs.",
        "editor tab groups",
        &["TabGroups"],
    ),
    e(
        "steps",
        "Steps",
        Group::Navigation,
        "The steps of a wizard in a row, done, current and upcoming, joined by a hairline.",
        "stepper progress steps",
        &["Steps"],
    ),
    e(
        "toolbar",
        "Toolbar",
        Group::Navigation,
        "A row of tools and actions over a document or canvas.",
        "tools actions bar",
        &["Toolbar"],
    ),
    e(
        "action-bar",
        "ActionBar",
        Group::Navigation,
        "Floating contextual bulk-selection command bar (\"3 selected | Archive · Delete | ×\").",
        "selection actions floating",
        &["ActionBar"],
    ),
    e(
        "micro-action-bar",
        "MicroActionBar",
        Group::Navigation,
        "A cluster of small action pills (like, save, share), each lit in its own tone when on.",
        "micro actions",
        &["MicroActionBar"],
    ),
    e(
        "speed-dial",
        "SpeedDial",
        Group::Navigation,
        "A floating action button whose plus turns and fans out labelled actions.",
        "fab floating actions",
        &["SpeedDial"],
    ),
    e(
        "bloom-menu",
        "BloomMenu",
        Group::Navigation,
        "Radial arc fan-out spring menu.",
        "radial menu petals",
        &["BloomMenu"],
    ),
    e(
        "dock",
        "Dock",
        Group::Navigation,
        "A compact floating pill dock bar with spring-animated icon tiles, active running dots, and unread badge pills.",
        "dock magnify launcher",
        &["Dock"],
    ),
    // Overlays
    e(
        "dialog",
        "Dialog",
        Group::Overlays,
        "A modal window over a dimmed page, with a title, content and actions.",
        "modal window",
        &["Dialog"],
    ),
    e(
        "alert-dialog",
        "AlertDialog",
        Group::Overlays,
        "Modal confirmation dialog with dedicated Cancel + Confirm/Destructive footer actions.",
        "confirm modal alert",
        &["AlertDialog"],
    ),
    e(
        "sheet",
        "Sheet",
        Group::Overlays,
        "A panel that slides in from an edge of the window.",
        "drawer side panel",
        &["Sheet"],
    ),
    e(
        "tooltip",
        "Tooltip",
        Group::Overlays,
        "A compact floating tooltip anchored to a trigger element.",
        "hint label hover",
        &["Tooltip"],
    ),
    e(
        "info-tip",
        "InfoTip",
        Group::Overlays,
        "A small info icon that a Tooltip explains.",
        "info icon explain",
        &["InfoTip"],
    ),
    e(
        "hover-card",
        "HoverCard",
        Group::Overlays,
        "A trigger and the card it opens.",
        "preview hover card",
        &["HoverCard"],
    ),
    e(
        "popover",
        "Popover",
        Group::Overlays,
        "A card of content that opens against the element keyed anchor (a button the app draws.",
        "floating card",
        &["Popover"],
    ),
    e(
        "popconfirm",
        "Popconfirm",
        Group::Overlays,
        "A compact confirmation popover anchored to an element (anchor).",
        "confirm popover",
        &["Popconfirm"],
    ),
    e(
        "popover-form",
        "PopoverForm",
        Group::Overlays,
        "Spring-expanding inline form transitioning between trigger, open form, and confirmation.",
        "popover form feedback",
        &["PopoverForm"],
    ),
    e(
        "popup-list",
        "PopupList",
        Group::Overlays,
        "Anchored floating listbox for palettes, mentions, and filtered menus.",
        "popup list suggestions",
        &["PopupList"],
    ),
    e(
        "toast",
        "Toast",
        Group::Overlays,
        "Transient confirmations in a stack at the edge of the window.",
        "toast notification snackbar toasts",
        &["ToastStack"],
    ),
    e(
        "emoji-picker",
        "EmojiPicker",
        Group::Overlays,
        "Searchable categorized emoji picker with a recent strip, category tabs, crisp hover grid.",
        "emoji picker",
        &["EmojiPicker"],
    ),
    e(
        "teaching-bubble",
        "TeachingBubble",
        Group::Overlays,
        "A step-by-step guided onboarding coachmark card.",
        "coach mark onboarding tip",
        &["TeachingBubble"],
    ),
    // Status & feedback
    e(
        "spinner",
        "Spinner",
        Group::Status,
        "Work in progress whose duration is unknown.",
        "loading busy",
        &["Spinner"],
    ),
    e(
        "skeleton",
        "Skeleton",
        Group::Status,
        "A calm pulsing placeholder shown while content is loading.",
        "loading placeholder shimmer",
        &["Skeleton"],
    ),
    e(
        "progress-bar",
        "ProgressBar",
        Group::Status,
        "Work in progress whose duration is known.",
        "progress bar determinate",
        &["ProgressBar"],
    ),
    e(
        "progress-circle",
        "ProgressCircle",
        Group::Status,
        "A circular vector progress ring (0.0..=1.0 determinate, or None for an indeterminate arc).",
        "progress ring circle",
        &["ProgressCircle"],
    ),
    e(
        "status-indicator",
        "StatusIndicator",
        Group::Status,
        "A coloured dot in a tone, with a pulse ring while it is live and its words beside it.",
        "status dot pulse live",
        &["StatusIndicator"],
    ),
    e(
        "tag",
        "Tag",
        Group::Status,
        "A short label, count or toggle in a pill (Badge and Chip).",
        "badge chip label",
        &["Tag"],
    ),
    e(
        "empty-state",
        "EmptyState",
        Group::Status,
        "What a place says when it has nothing to show.",
        "empty placeholder",
        &["EmptyState"],
    ),
    e(
        "result-view",
        "ResultView",
        Group::Status,
        "Centered outcome panel for confirmations, completions, warnings, and fatal errors.",
        "result success error page",
        &["ResultView"],
    ),
    e(
        "contextual-save-bar",
        "ContextualSaveBar",
        Group::Status,
        "Contextual unsaved-changes bar with Discard and Save actions.",
        "unsaved changes save discard",
        &["ContextualSaveBar"],
    ),
    e(
        "notification-stack",
        "NotificationStack",
        Group::Status,
        "Depth-layered notification deck that stacks pending alerts into stepped peek layers when collapsed.",
        "alerts stack notifications",
        &["NotificationStack"],
    ),
    e(
        "logo-loader",
        "LogoLoader",
        Group::Status,
        "A mark that loads (Once UI's LogoLoader and LogoSpinner).",
        "splash loader logo",
        &["LogoLoader"],
    ),
    // Identity
    e(
        "avatar",
        "Avatar",
        Group::Identity,
        "A person or a thing.",
        "person picture initials",
        &["Avatar"],
    ),
    e(
        "avatar-group",
        "AvatarGroup",
        Group::Identity,
        "Overlapping stacked avatar group with crisp 2px cutout rings and optional +N overflow count.",
        "people stack",
        &["AvatarGroup"],
    ),
    e(
        "user",
        "User",
        Group::Identity,
        "Who someone is at a glance.",
        "persona name detail presence",
        &["User"],
    ),
    // Scrolling
    e(
        "scroller",
        "Scroller",
        Group::Scrolling,
        "A strip of items that scrolls (Once UI's Scroller).",
        "scroll strip arrows",
        &["Scroller"],
    ),
    e(
        "carousel",
        "Carousel",
        Group::Scrolling,
        "Paginated horizontal Carousel with prev/next outline buttons, dot indicators, and keyboard Left/Right stepping.",
        "slides snap fade",
        &["Carousel"],
    ),
    e(
        "marquee",
        "Marquee",
        Group::Scrolling,
        "Interactive horizontal showcase strip with smooth spring step controls and 0 Hz idle CPU.",
        "auto scroll ticker marquee",
        &["MarqueeStrip"],
    ),
    e(
        "infinite-scroll",
        "InfiniteScroll",
        Group::Scrolling,
        "A feed that grows as it is read (Once UI's InfiniteScroll).",
        "load more lazy",
        &["InfiniteScroll"],
    ),
    e(
        "scroll-lock",
        "ScrollLock",
        Group::Scrolling,
        "Freezes the scrolling of the view around it while locked (Once UI's ScrollLock).",
        "freeze page overlay",
        &["ScrollLock"],
    ),
    e(
        "scroll-bar",
        "ScrollBar",
        Group::Scrolling,
        "A clean thin overlay scrollbar indicator (vertical by default, or horizontal).",
        "scroll bar thumb",
        &["ScrollBar"],
    ),
    e(
        "scroll-progress",
        "ScrollProgress",
        Group::Scrolling,
        "Thin edge progress indicator bound to a container's ScrollState or explicit 0.0..=1.0 reading progress.",
        "reading progress",
        &["ScrollProgress"],
    ),
    // Motion
    e(
        "animation",
        "Animation",
        Group::Motion,
        "Content that plays in from a preset look (Once UI's Animation).",
        "preset fade slide scale animate",
        &["Animation"],
    ),
    e(
        "reveal-fx",
        "RevealFx",
        Group::Motion,
        "Content that comes in as it scrolls into view.",
        "reveal enter scroll",
        &["RevealFx", "RevealScroll"],
    ),
    e(
        "scrubber",
        "Scrubber",
        Group::Motion,
        "Multi-track time-positioned clip/keyframe timeline scrubber.",
        "playhead timeline time",
        &["Scrubber"],
    ),
    e(
        "card-stack",
        "CardStack",
        Group::Motion,
        "Layered depth-offset interactive card deck.",
        "stack cards swipe",
        &["CardStack"],
    ),
    e(
        "card-folder",
        "CardFolder",
        Group::Motion,
        "Interactive expanding card folder.",
        "folder cards fan",
        &["CardFolder"],
    ),
    e(
        "dynamic-island",
        "DynamicIsland",
        Group::Motion,
        "Morphing Dynamic Island pill that transitions smoothly.",
        "island morph status",
        &["DynamicIsland"],
    ),
    e(
        "orbit-diagram",
        "OrbitDiagram",
        Group::Motion,
        "Concentric GPU vector orbital integration map at 0 Hz idle CPU.",
        "orbit nodes",
        &["OrbitDiagram"],
    ),
    e(
        "drilldown-panel",
        "DrilldownPanel",
        Group::Motion,
        "Nested multi-view inline panel switcher with animated back navigation.",
        "drill down panels",
        &["DrilldownPanel"],
    ),
    e(
        "expandable-toolbar",
        "ExpandableToolbar",
        Group::Motion,
        "Compact pill toolbar that spring-expands into contextual action panels.",
        "toolbar expand",
        &["ExpandableToolbar"],
    ),
    e(
        "rolling-text",
        "RollingText",
        Group::Motion,
        "Smooth odometer / rolling text widget.",
        "rolling digits text",
        &["RollingText"],
    ),
    // Theming
    e(
        "theme-switcher",
        "ThemeSwitcher",
        Group::Theming,
        "Light, dark or the system's appearance (Once UI's ThemeSwitcher).",
        "light dark system scheme",
        &["ThemeSwitcher"],
    ),
    e(
        "style-panel",
        "StylePanel",
        Group::Theming,
        "The live theme settings (Once UI's StylePanel).",
        "customize theme accent radius",
        &["StylePanel"],
    ),
    e(
        "style-overlay",
        "StyleOverlay",
        Group::Theming,
        "The live theme settings in a sheet from an edge of the window.",
        "style panel sheet",
        &["StyleOverlay"],
    ),
    e(
        "setting",
        "Setting",
        Group::Theming,
        "A card of labelled setting rows, for building your own settings.",
        "setting labelled control settings card",
        &["SettingsCard"],
    ),
    e(
        "data-theme-provider",
        "DataThemeProvider",
        Group::Theming,
        "Hands a DataTheme to every chart built inside DataThemeProvider::build.",
        "chart theme data theme",
        &["DataThemeProvider"],
    ),
    // Behaviour
    e(
        "focus-trap",
        "FocusTrap",
        Group::Behaviour,
        "Keeps Tab and Shift+Tab inside child while the focus is in it and the trap is active (Once UI's FocusTrap).",
        "focus keep tab",
        &["FocusTrap"],
    ),
    e(
        "arrow-navigation",
        "ArrowNavigation",
        Group::Behaviour,
        "Arrow keys across a collection: roving focus and list navigation.",
        "arrow keys roving focus useArrowNavigation",
        &["RovingFocus", "ListNav"],
    ),
    e(
        "visually-hidden",
        "VisuallyHidden",
        Group::Behaviour,
        "Content that assistive tools read and the eye does not see (Once UI's VisuallyHidden).",
        "screen reader only hidden",
        &["VisuallyHidden"],
    ),
    // Form controls
    e(
        "input",
        "Input",
        Group::FormControls,
        "A full kit-styled single-line text input with optional leading/trailing icons, clear button.",
        "text field input",
        &["TextInput"],
    ),
    e(
        "textarea",
        "Textarea",
        Group::FormControls,
        "A multi-line Textarea with crisp border, hover border, and optional live character count readout.",
        "multi line text",
        &["Textarea"],
    ),
    e(
        "input-shell",
        "InputShell",
        Group::FormControls,
        "The frame of a field.",
        "input frame shell",
        &["InputShell"],
    ),
    e(
        "field",
        "Field",
        Group::FormControls,
        "A name, a control, and a line under it.",
        "label hint error",
        &["Field"],
    ),
    e(
        "fieldset",
        "Fieldset",
        Group::FormControls,
        "A named section of a form.",
        "legend group",
        &["Fieldset"],
    ),
    e(
        "form",
        "Form",
        Group::FormControls,
        "Fields laid out in a grid, with one density for the whole form.",
        "form grid fields",
        &["Form"],
    ),
    e(
        "form-error-summary",
        "FormErrorSummary",
        Group::FormControls,
        "WCAG 2.2 top-of-form Role::Alert validation summary card.",
        "errors summary",
        &["FormErrorSummary"],
    ),
    e(
        "submit-button",
        "SubmitButton",
        Group::FormControls,
        "The button that sends a form.",
        "submit busy",
        &["SubmitButton"],
    ),
    e(
        "checkbox",
        "Checkbox",
        Group::FormControls,
        "A box that is on, off or mixed.",
        "check mixed",
        &["Checkbox"],
    ),
    e(
        "radio-button",
        "RadioButton",
        Group::FormControls,
        "One radio button.",
        "radio",
        &["RadioButton"],
    ),
    e(
        "radio-group",
        "RadioGroup",
        Group::FormControls,
        "A group of radio buttons, of which one is taken.",
        "radio choice",
        &["RadioGroup"],
    ),
    e(
        "radio-cards",
        "RadioCards",
        Group::FormControls,
        "A bordered card-surface radio group with roving arrow keyboard navigation, spring pop-in selection indicator.",
        "radio cards choice",
        &["RadioCards"],
    ),
    e(
        "switch",
        "Switch",
        Group::FormControls,
        "An on/off switch.",
        "toggle on off",
        &["Switch"],
    ),
    e(
        "select",
        "Select",
        Group::FormControls,
        "One choice from a list in a dropdown.",
        "dropdown select options",
        &["Select"],
    ),
    e(
        "multi-select",
        "MultiSelect",
        Group::FormControls,
        "A searchable multi-select control showing selected options as removable chips inside a clean single-border.",
        "multiple select",
        &["MultiSelect"],
    ),
    e(
        "combobox",
        "Combobox",
        Group::FormControls,
        "A text field with suggestions.",
        "autocomplete suggestions",
        &["Combobox"],
    ),
    e(
        "tag-input",
        "TagInput",
        Group::FormControls,
        "Multi-tag pill input.",
        "tags chips input",
        &["TagInput"],
    ),
    e(
        "number-input",
        "NumberInput",
        Group::FormControls,
        "A number field on an InputShell.",
        "number stepper",
        &["NumberInput"],
    ),
    e(
        "currency-input",
        "CurrencyInput",
        Group::FormControls,
        "Formatted multi-currency input with clickable currency switcher pill and quick amount chips.",
        "money currency",
        &["CurrencyInput"],
    ),
    e(
        "otp-input",
        "OTPInput",
        Group::FormControls,
        "Multi-slot one-time passcode input with optional group separator (e.g.",
        "otp code verification",
        &["InputOtp"],
    ),
    e(
        "pin-pad",
        "PinPad",
        Group::FormControls,
        "Tactile 3×4 numeric PIN keypad with masked dot display, clear, backspace, and submit.",
        "pin keypad",
        &["PinPad"],
    ),
    e(
        "inline-edit",
        "InlineEdit",
        Group::FormControls,
        "Click-to-edit inline text or heading control.",
        "edit in place",
        &["InlineEdit"],
    ),
    e(
        "search-bar",
        "SearchBar",
        Group::FormControls,
        "Interactive search bar with leading magnifier, clear button, optional match count (3 / 12).",
        "search fuzzy find",
        &["SearchBar"],
    ),
    e(
        "find-bar",
        "FindBar",
        Group::FormControls,
        "A floating or inline Find & Replace bar for desktop editors.",
        "find in page",
        &["FindBar"],
    ),
    e(
        "filter-bar",
        "FilterBar",
        Group::FormControls,
        "A horizontal row of faceted filter pills showing active criteria, count badges.",
        "filters facets",
        &["FilterBar"],
    ),
    e(
        "date-input",
        "DateInput",
        Group::FormControls,
        "Inline segmented keyboard-navigable date input (YYYY / MM / DD, MM / DD / YYYY, or DD / MM / YYYY).",
        "date field",
        &["DateField"],
    ),
    e(
        "date-picker",
        "DatePicker",
        Group::FormControls,
        "A clean button-triggered popover calendar date picker.",
        "calendar date",
        &["DatePicker", "CalendarMonth"],
    ),
    e(
        "date-range-picker",
        "DateRangePicker",
        Group::FormControls,
        "Gregorian calendar range picker with continuous range shading and optional preset chips.",
        "date range",
        &["DateRangePicker"],
    ),
    e(
        "time-field",
        "TimeField",
        Group::FormControls,
        "Segmented keyboard-steppable wall-clock time input (HH:MM, optional :SS and 12h AM/PM).",
        "time",
        &["TimeField"],
    ),
    e(
        "date-time-field",
        "DateTimeField",
        Group::FormControls,
        "Combined segmented date & time field (YYYY-MM-DD  HH:MM) with keyboard stepping per segment.",
        "date time",
        &["DateTimeField"],
    ),
    e(
        "color-button",
        "ColorButton",
        Group::FormControls,
        "A button showing a colour.",
        "color swatch button",
        &["ColorButton"],
    ),
    e(
        "color-input",
        "ColorInput",
        Group::FormControls,
        "Compact form color input with clickable color swatch, live formatted text field.",
        "color hex",
        &["ColorInput"],
    ),
    e(
        "color-picker",
        "ColorPicker",
        Group::FormControls,
        "Interactive color picker widget with 2D SV pad, hue slider, optional alpha slider, and presets.",
        "color picker hue",
        &["ColorPicker"],
    ),
    e(
        "color-wheel",
        "ColorWheel",
        Group::FormControls,
        "Interactive circular hue color wheel (0..360°) with drag scrubbing and keyboard stepping.",
        "color wheel hue",
        &["ColorWheel"],
    ),
    e(
        "swatch-picker",
        "SwatchPicker",
        Group::FormControls,
        "A horizontal row of circular accent swatches.",
        "swatches colors",
        &["SwatchPicker"],
    ),
    e(
        "gradient-editor",
        "GradientEditor",
        Group::FormControls,
        "Interactive multi-stop gradient ramp editor.",
        "gradient stops",
        &["GradientEditor"],
    ),
    e(
        "curve-editor",
        "CurveEditor",
        Group::FormControls,
        "Interactive cubic-Bézier curve graph with draggable P1 & P2 handles and easing presets.",
        "bezier easing curve",
        &["CurveEditor"],
    ),
    e(
        "slider",
        "Slider",
        Group::FormControls,
        "A value on a track between a minimum and a maximum.",
        "range value",
        &["Slider"],
    ),
    e(
        "range-slider",
        "RangeSlider",
        Group::FormControls,
        "A dual-thumb range slider selecting [start, end] inside [min, max].",
        "two handles range",
        &["RangeSlider"],
    ),
    e(
        "angle-slider",
        "AngleSlider",
        Group::FormControls,
        "Interactive directional angle dial (0°..360°).",
        "angle rotation",
        &["AngleSlider"],
    ),
    e(
        "knob",
        "Knob",
        Group::FormControls,
        "A vector rotary parameter dial (270° sweep).",
        "rotary dial",
        &["Knob"],
    ),
    e(
        "wave-slider",
        "WaveSlider",
        Group::FormControls,
        "Tactile wave slider whose active track ripples as a smooth GPU vector sine curve while the remaining track.",
        "wave slider",
        &["WaveSlider"],
    ),
    e(
        "wheel-picker",
        "WheelPicker",
        Group::FormControls,
        "Cylindrical 3-slot vertical wheel picker showing faded previous/next drum neighbors above.",
        "wheel picker drum",
        &["WheelPicker"],
    ),
    e(
        "rating",
        "Rating",
        Group::FormControls,
        "Interactive 1..=N star Rating input supporting click selection and Left/Right arrow stepping.",
        "stars",
        &["Rating"],
    ),
    e(
        "password-strength",
        "PasswordStrength",
        Group::FormControls,
        "Live 4-segment password strength indicator with optional requirement checklist.",
        "password meter",
        &["PasswordStrength"],
    ),
    e(
        "shortcut-recorder",
        "ShortcutRecorder",
        Group::FormControls,
        "Interactive shortcut recorder pill.",
        "hotkey record",
        &["ShortcutRecorder"],
    ),
    e(
        "signature-pad",
        "SignaturePad",
        Group::FormControls,
        "Freehand vector drawing & signature canvas with undo and clear buttons.",
        "signature draw",
        &["SignaturePad"],
    ),
    e(
        "file-dropzone",
        "FileDropzone",
        Group::FormControls,
        "A file drop & browse zone with clean bordered target, accepted-types caption.",
        "upload drop files",
        &["FileDropzone"],
    ),
    e(
        "alignment-matrix",
        "AlignmentMatrix",
        Group::FormControls,
        "Interactive 3×3 layout alignment grid.",
        "align grid position",
        &["AlignmentMatrix"],
    ),
    e(
        "transfer",
        "Transfer",
        Group::FormControls,
        "Dual-pane searchable shuttling list (Available ⇄ Selected).",
        "transfer lists move",
        &["Transfer"],
    ),
    e(
        "sortable-list",
        "SortableList",
        Group::FormControls,
        "A clean drag-and-keyboard reorderable list built on weft::Reorder.",
        "drag reorder",
        &["SortableList"],
    ),
    // Data
    e(
        "bar-chart",
        "BarChart",
        Group::Data,
        "Interactive vertical bar chart with hairline gridlines, category labels, hover highlighting, click selection.",
        "bars",
        &["BarChart"],
    ),
    e(
        "line-chart",
        "LineChart",
        Group::Data,
        "Interactive multi-series vector line chart.",
        "lines series",
        &["LineChart"],
    ),
    e(
        "line-bar-chart",
        "LineBarChart",
        Group::Data,
        "Dual-metric combo chart combining vertical volume bars.",
        "combo line bar",
        &["LineBarChart"],
    ),
    e(
        "pie-chart",
        "PieChart",
        Group::Data,
        "Parts of a whole as a pie or a donut.",
        "donut pie slices",
        &["PieChart"],
    ),
    e(
        "radar-chart",
        "RadarChart",
        Group::Data,
        "Multi-series GPU vector radar / spider chart.",
        "radar spider",
        &["RadarChart"],
    ),
    e(
        "funnel-chart",
        "FunnelChart",
        Group::Data,
        "Proportional conversion funnel with aligned labels, centered rounded stage bars, formatted counts.",
        "funnel conversion",
        &["FunnelChart"],
    ),
    e(
        "candlestick-chart",
        "CandlestickChart",
        Group::Data,
        "GPU OHLC financial candlestick chart with wicks, bodies, subtle volume bars, horizontal price gridlines.",
        "candles stock",
        &["CandlestickChart"],
    ),
    e(
        "stacked-bar-chart",
        "StackedBarChart",
        Group::Data,
        "Multi-series stacked column chart with legend, proportional stacked bars.",
        "stacked bars",
        &["StackedBarChart"],
    ),
    e(
        "diverging-bars",
        "DivergingBars",
        Group::Data,
        "Multi-row horizontal signed gain/loss bar chart sharing a vertical zero centerline.",
        "diverging",
        &["DivergingBars"],
    ),
    e(
        "treemap",
        "Treemap",
        Group::Data,
        "Interactive squarified Treemap showing area-proportional tiles colored by signed performance delta,.",
        "treemap tiles",
        &["Treemap"],
    ),
    e(
        "heatmap",
        "Heatmap",
        Group::Data,
        "A grid of rows by columns, each cell in one of five steps of one hue against the largest value (empty.",
        "heatmap grid",
        &["Heatmap"],
    ),
    e(
        "contribution-calendar",
        "ContributionCalendar",
        Group::Data,
        "A contribution activity heatmap arranged in columns (weeks) × rows (days).",
        "contributions heatmap",
        &["ContributionCalendar"],
    ),
    e(
        "gantt-chart",
        "GanttChart",
        Group::Data,
        "Interactive horizontal project timeline / Gantt chart.",
        "gantt schedule",
        &["GanttChart"],
    ),
    e(
        "calendar-schedule",
        "CalendarSchedule",
        Group::Data,
        "Interactive monthly event calendar showing color-coded event chips inside day cells.",
        "schedule calendar",
        &["CalendarSchedule"],
    ),
    e(
        "gauge",
        "Gauge",
        Group::Data,
        "A 220° semicircular GPU vector gauge with radial scale ticks, endpoint cap indicator, min/max bounds.",
        "gauge dial",
        &["Gauge"],
    ),
    e(
        "linear-gauge",
        "LinearGauge",
        Group::Data,
        "A threshold metric gauge bar (e.g., CPU, memory, quota, or storage usage).",
        "meter linear",
        &["LinearGauge"],
    ),
    e(
        "sparkline",
        "Sparkline",
        Group::Data,
        "Interactive inline GPU vector sparkline for tables, KPI cards, and telemetry rows.",
        "sparkline trend",
        &["Sparkline"],
    ),
    e(
        "breakdown-list",
        "BreakdownList",
        Group::Data,
        "A ranked list of the parts of a whole.",
        "breakdown bars",
        &["BreakdownList"],
    ),
    e(
        "bridge-waterfall",
        "BridgeWaterfall",
        Group::Data,
        "Vertical financial / MRR bridge waterfall chart.",
        "waterfall bridge",
        &["BridgeWaterfall"],
    ),
    e(
        "slope-chart",
        "SlopeChart",
        Group::Data,
        "Interactive 2-point before/after SlopeChart connecting left and right vertical value rails.",
        "slope",
        &["SlopeChart"],
    ),
    e(
        "category-bar",
        "CategoryBar",
        Group::Data,
        "Proportional multi-segment breakdown bar (for storage, capacity, and quota readouts).",
        "category budget",
        &["CategoryBar"],
    ),
    e(
        "delta-bar",
        "DeltaBar",
        Group::Data,
        "Bidirectional positive/negative change bar centered at 0.",
        "delta change",
        &["DeltaBar"],
    ),
    e(
        "tracker",
        "Tracker",
        Group::Data,
        "Horizontal uptime / health status bar strip.",
        "uptime tracker",
        &["Tracker"],
    ),
    e(
        "petal-chart",
        "PetalChart",
        Group::Data,
        "Soft radial bar chart featuring rounded GPU vector petals over concentric ruler-ringed tracks.",
        "petal",
        &["PetalChart"],
    ),
    e(
        "token-usage-chart",
        "TokenUsageChart",
        Group::Data,
        "Daily stacked LLM token consumption chart.",
        "tokens usage",
        &["TokenUsageChart"],
    ),
    e(
        "api-health-monitor",
        "ApiHealthMonitor",
        Group::Data,
        "Endpoint health monitor displaying the last 30 checks as interactive latency bars.",
        "health uptime latency",
        &["ApiHealthMonitor"],
    ),
    e(
        "rotation-ruler",
        "RotationRuler",
        Group::Data,
        "Photo and canvas straightening control featuring a live GPU vector tilted horizon preview.",
        "rotation ruler",
        &["RotationRuler"],
    ),
    e(
        "section-preview",
        "SectionPreview",
        Group::Data,
        "Live responsive section stage with Desktop / Tablet / Mobile viewport switching.",
        "viewport preview",
        &["SectionPreview"],
    ),
    e(
        "geo-map",
        "GeoMap",
        Group::Data,
        "Pure 2D weft::Path dotted world map displaying location pins, curved routes.",
        "geo world map",
        &["GeoMap"],
    ),
    e(
        "org-chart",
        "OrgChart",
        Group::Data,
        "Interactive top-down organizational chart rendered.",
        "org hierarchy",
        &["OrgChart"],
    ),
    e(
        "trace-waterfall",
        "TraceWaterfall",
        Group::Data,
        "Distributed trace waterfall chart with selectable spans and time-axis ruler.",
        "trace spans",
        &["TraceWaterfall"],
    ),
    e(
        "stat-card",
        "StatCard",
        Group::Data,
        "Dashboard KPI metric card with value, semantic delta badge, caption, and optional inline vector sparkline.",
        "kpi stat",
        &["StatCard"],
    ),
    e(
        "level-meter",
        "LevelMeter",
        Group::Data,
        "A bar for how loud the microphone hears, 0 to 1, as a recording runs.",
        "audio level",
        &["LevelMeter"],
    ),
    e(
        "usage-meter",
        "UsageMeter",
        Group::Data,
        "Billing & AI token quota consumption meter.",
        "quota usage",
        &["UsageMeter"],
    ),
    e(
        "context-meter",
        "ContextMeter",
        Group::Data,
        "Stacked LLM context-window budget meter with per-category breakdown and removable context pills.",
        "context window",
        &["ContextMeter"],
    ),
    e(
        "ranking-chart",
        "RankingChart",
        Group::Data,
        "Medal-ranked horizontal leaderboard chart.",
        "ranking",
        &["RankingChart"],
    ),
    e(
        "cost-waterfall",
        "CostWaterfall",
        Group::Data,
        "LLM / agent execution cost waterfall showing cumulative proportional bars, exact USD figures.",
        "cost",
        &["CostWaterfall"],
    ),
    e(
        "guardrail-funnel",
        "GuardrailFunnel",
        Group::Data,
        "AI safety & evaluation guardrail pipeline showing sequential policy gates with pass/block telemetry pills.",
        "guardrail",
        &["GuardrailFunnel"],
    ),
    e(
        "json-viewer",
        "JsonViewer",
        Group::Data,
        "Interactive collapsible JSON tree inspector.",
        "json",
        &["JsonViewer"],
    ),
    e(
        "log-viewer",
        "LogViewer",
        Group::Data,
        "Filterable structured log stream viewer.",
        "logs",
        &["LogViewer"],
    ),
    e(
        "diff",
        "Diff",
        Group::Data,
        "A diff of the two texts of a DiffModel, shown in the model's mode.",
        "diff changes",
        &["Diff"],
    ),
    e(
        "chart-parts",
        "ChartParts",
        Group::Data,
        "The header, legend, status and swatches charts are built from.",
        "chart header legend status swatch",
        &["ChartHeader", "ChartLegend", "ChartStatus", "ChartSwatch"],
    ),
    // Effects
    e(
        "effect",
        "Effect",
        Group::Effects,
        "One slot for the interchangeable ambient effects (Once UI's Effect).",
        "effect ambient",
        &["Effect"],
    ),
    e(
        "blob-fx",
        "BlobFx",
        Group::Effects,
        "Soft blobs of colour that wander and change shape (Once UI's BlobFx), for a lively background.",
        "blob",
        &["BlobFx"],
    ),
    e(
        "celebration-fx",
        "CelebrationFx",
        Group::Effects,
        "A burst of confetti or a show of fireworks over an area (Once UI's CelebrationFx).",
        "confetti celebration",
        &["CelebrationFx"],
    ),
    e(
        "count-fx",
        "CountFx",
        Group::Effects,
        "A number that counts to its value (Once UI's CountFx).",
        "count up number",
        &["CountFx"],
    ),
    e(
        "countdown-fx",
        "CountdownFx",
        Group::Effects,
        "Days, hours, minutes and seconds to a moment (Once UI's CountdownFx).",
        "countdown timer",
        &["CountdownFx"],
    ),
    e(
        "flip-fx",
        "FlipFx",
        Group::Effects,
        "A card that turns over on a press (Once UI's FlipFx).",
        "flip card",
        &["FlipFx"],
    ),
    e(
        "glitch-fx",
        "GlitchFx",
        Group::Effects,
        "Content that breaks up now and again (Once UI's GlitchFx).",
        "glitch",
        &["GlitchFx"],
    ),
    e(
        "gradient-fx",
        "GradientFx",
        Group::Effects,
        "Soft bands of colour that drift through each other under film grain (Once UI's GradientFx).",
        "gradient",
        &["GradientFx"],
    ),
    e(
        "holo-fx",
        "HoloFx",
        Group::Effects,
        "A holographic sheen (Once UI's HoloFx).",
        "holographic",
        &["HoloFx"],
    ),
    e(
        "letter-fx",
        "LetterFx",
        Group::Effects,
        "Text that cycles through random characters before each letter settles into place.",
        "letter scramble",
        &["LetterFx"],
    ),
    e(
        "matrix-fx",
        "MatrixFx",
        Group::Effects,
        "A grid of dots that light up in a wave (Once UI's MatrixFx), from the middle out, from an edge or at random.",
        "matrix rain",
        &["MatrixFx"],
    ),
    e(
        "particle-fx",
        "ParticleFx",
        Group::Effects,
        "Particles that drift and twinkle over an area (Once UI's ParticleFx).",
        "particles",
        &["ParticleFx"],
    ),
    e(
        "shine-fx",
        "ShineFx",
        Group::Effects,
        "A line of text with a band of light that sweeps across it now and again (Once UI's ShineFx).",
        "shine",
        &["ShineFx"],
    ),
    e(
        "tilt-fx",
        "TiltFx",
        Group::Effects,
        "Content that leans toward the pointer in 3D (Once UI's TiltFx).",
        "tilt 3d",
        &["TiltFx"],
    ),
    e(
        "type-fx",
        "TypeFx",
        Group::Effects,
        "A typewriter (Once UI's TypeFx).",
        "typewriter",
        &["TypeFx"],
    ),
    e(
        "weather-fx",
        "WeatherFx",
        Group::Effects,
        "Rain, snow, falling leaves or a storm over an area (Once UI's WeatherFx).",
        "rain snow weather",
        &["WeatherFx"],
    ),
    e(
        "shader-backdrop",
        "ShaderBackdrop",
        Group::Effects,
        "Drop-in GPU shader background container that renders any ShaderPreset behind arbitrary foreground typography.",
        "shader backdrop",
        &["ShaderBackdrop"],
    ),
    e(
        "border-beam-card",
        "BorderBeamCard",
        Group::Effects,
        "High-craft spotlight card with luminous top accent beam, icon tile, KPI value.",
        "border beam",
        &["BorderBeamCard"],
    ),
    e(
        "animated-beam",
        "AnimatedBeam",
        Group::Effects,
        "GPU vector curved integration beam diagram routing source nodes on the left through curved Bézier tracks.",
        "beam",
        &["AnimatedBeam"],
    ),
    e(
        "interactive-grid",
        "InteractiveGrid",
        Group::Effects,
        "Interactive ripple tile matrix where hovering or clicking any cell radiates a distance-attenuated accent glow.",
        "grid hover",
        &["InteractiveGrid"],
    ),
    e(
        "shader-studio",
        "ShaderStudio",
        Group::Effects,
        "A live shader stage with presets and swatches.",
        "shader presets swatch",
        &["ShaderStudio", "ShaderSwatch"],
    ),
    // Modules
    e(
        "code-block",
        "CodeBlock",
        Group::Modules,
        "Code with a header, copy button, line numbers, highlights and tabs.",
        "code snippet copy",
        &["CodeBlock", "LineNumberGutter"],
    ),
    e(
        "kbar",
        "Kbar",
        Group::Modules,
        "A command palette opened with Cmd+K.",
        "command palette search",
        &["CommandPalette", "Command"],
    ),
    e(
        "mega-menu",
        "MegaMenu",
        Group::Modules,
        "A top navigation bar of sections whose panels hold columns of links and media cards.",
        "mega menu navigation",
        &["MegaMenu"],
    ),
    e(
        "heading-nav",
        "HeadingNav",
        Group::Modules,
        "Interactive document Table of Contents with nested heading indentation and a crisp left active indicator bar.",
        "table of contents toc",
        &["AnchorToc"],
    ),
    e(
        "heading-link",
        "HeadingLink",
        Group::Modules,
        "A heading with a link button.",
        "anchor heading",
        &["HeadingLink"],
    ),
    e(
        "chat-message",
        "ChatMessage",
        Group::Modules,
        "Reusable chat message row/bubble composing canonical Avatar, sender name, optional role badge, timestamp.",
        "chat bubble",
        &["ChatMessage"],
    ),
    e(
        "composer",
        "Composer",
        Group::Modules,
        "The box a message is written in.",
        "chat composer send",
        &["Composer"],
    ),
    e(
        "conversation-item",
        "ConversationItem",
        Group::Modules,
        "Reusable sidebar conversation thread item composing canonical Avatar + presence dot, thread title.",
        "inbox conversation",
        &["ConversationItem"],
    ),
    e(
        "typing-indicator",
        "TypingIndicator",
        Group::Modules,
        "Accessible Role::Status 3-dot typing indicator (\"Ana is typing\"), with optional .bubble(bool) wrapper.",
        "typing",
        &["TypingIndicator"],
    ),
    e(
        "workspace",
        "Workspace",
        Group::Modules,
        "The shell of a desktop app.",
        "assistant panel tabs",
        &["Workspace"],
    ),
    e(
        "ai-mascot",
        "AiMascot",
        Group::Modules,
        "A mascot that shows an assistant's state.",
        "mascot ai",
        &["AiMascot"],
    ),
    e(
        "mascot-panel",
        "MascotPanel",
        Group::Modules,
        "A card that hosts a mascot (any element.",
        "mascot designer",
        &["MascotPanel"],
    ),
    e(
        "working-indicator",
        "WorkingIndicator",
        Group::Modules,
        "Agent working status indicator showing a fixed or cycling verb (\"Inspecting shaders…\").",
        "working verbs ai",
        &["WorkingIndicator"],
    ),
    e(
        "voice-visualizer",
        "VoiceVisualizer",
        Group::Modules,
        "Audio-reactive voice state visualizer in VoiceVariant::Orb (GPU Path concentric rings) or VoiceVariant::Bars.",
        "voice audio",
        &["VoiceVisualizer"],
    ),
    e(
        "reaction-bar",
        "ReactionBar",
        Group::Modules,
        "Interactive reaction chip bar with live toggle counts.",
        "reactions social",
        &["ReactionBar"],
    ),
    e(
        "share-button",
        "ShareButton",
        Group::Modules,
        "A button that shares url.",
        "share social",
        &["ShareButton"],
    ),
    e(
        "social-links",
        "SocialLinks",
        Group::Modules,
        "A row of icon buttons, one per profile.",
        "social links",
        &["SocialLinks"],
    ),
    e(
        "map",
        "Map",
        Group::Modules,
        "A slippy map of app-supplied tiles with pins, clusters, a popup and an attribution.",
        "openstreetmap tiles",
        &["TileMap"],
    ),
    e(
        "canvas",
        "Canvas",
        Group::Modules,
        "An infinite canvas: pan and zoom, place, select, resize and snap items.",
        "infinite canvas board",
        &["Board", "SnapGuides", "TransformHandles"],
    ),
    e(
        "scene",
        "Scene",
        Group::Modules,
        "A 3D viewport of one mesh, drawn on the CPU.",
        "3d viewport",
        &["Scene3D"],
    ),
    e(
        "calendar",
        "Calendar",
        Group::Modules,
        "A calendar of timed events in a month, week, day or agenda view.",
        "scheduling events",
        &["Calendar"],
    ),
    e(
        "rich-text-editor",
        "RichTextEditor",
        Group::Modules,
        "A Markdown editor.",
        "markdown editor",
        &["RichTextEditor", "RichTextToolbar"],
    ),
    e(
        "media-library",
        "MediaLibrary",
        Group::Modules,
        "Turnkey desktop asset browser panel composing canonical SearchBar and ProgressBar,.",
        "media assets",
        &["MediaLibrary"],
    ),
    e(
        "media-upload",
        "MediaUpload",
        Group::Modules,
        "A drop and browse zone with a grid of the images added under it.",
        "upload images",
        &["MediaUpload"],
    ),
    e(
        "mdx",
        "MDX",
        Group::Modules,
        "A registry of component builders by name, put on a Markdown with Mdx::apply.",
        "markdown render",
        &["Mdx"],
    ),
    e(
        "meta",
        "Meta",
        Group::Modules,
        "The window title, the document and its unsaved state, and the dock badge.",
        "seo metadata",
        &["DocumentMeta"],
    ),
    e(
        "schema",
        "Schema",
        Group::Modules,
        "Structured metadata of a document.",
        "structured data",
        &["Schema"],
    ),
    e(
        "code-editor",
        "CodeEditor",
        Group::Modules,
        "A clean monospace code editor with line-number gutter, language header.",
        "editor code",
        &["CodeEditor"],
    ),
    e(
        "terminal",
        "Terminal",
        Group::Modules,
        "Interactive monospace console with command history and tonal output transcript.",
        "console shell",
        &["Terminal"],
    ),
    e(
        "inspector",
        "Inspector",
        Group::Modules,
        "A live studio property tweaks panel with built-in fuzzy filter, collapsible sections, dirty indicators.",
        "properties",
        &["Inspector"],
    ),
    e(
        "node-graph",
        "NodeGraph",
        Group::Modules,
        "Visual node-based pipeline canvas with GPU Bézier wires and selectable nodes.",
        "nodes edges",
        &["NodeGraph"],
    ),
    e(
        "schematic",
        "Schematic",
        Group::Modules,
        "A technical drawing in a blueprint frame (Once UI's Schematic).",
        "process schematic",
        &["Schematic"],
    ),
    e(
        "kanban-board",
        "KanbanBoard",
        Group::Modules,
        "Multi-column workflow kanban board.",
        "kanban columns",
        &["KanbanBoard"],
    ),
    e(
        "annunciator",
        "Annunciator",
        Group::Modules,
        "Alarms to acknowledge: an annunciator panel, an alarm list and their marks.",
        "alarms acknowledge",
        &["Annunciator", "AlarmList", "AlarmMark"],
    ),
    e(
        "api-key-manager",
        "ApiKeyManager",
        Group::Modules,
        "Developer API key & BYOK credential manager.",
        "api keys",
        &["ApiKeyManager"],
    ),
    e(
        "model-selector",
        "ModelSelector",
        Group::Modules,
        "Interactive AI model selector card with provider indicator, context-window spec column, capability chips.",
        "ai model",
        &["ModelSelector"],
    ),
    e(
        "workspace-switcher",
        "WorkspaceSwitcher",
        Group::Modules,
        "Multi-tenant workspace / organization switcher.",
        "workspace switch",
        &["WorkspaceSwitcher"],
    ),
    e(
        "changelog-feed",
        "ChangelogFeed",
        Group::Modules,
        "In-app What's New / release notes feed with version pills, release dates.",
        "changelog",
        &["ChangelogFeed"],
    ),
    e(
        "wizard",
        "Wizard",
        Group::Modules,
        "Multi-step guided workflow shell with step indicator strip, smooth progress bar, animated step panel reveal.",
        "wizard steps",
        &["Wizard"],
    ),
    e(
        "questionnaire",
        "Questionnaire",
        Group::Modules,
        "Multi-step interactive survey flow with progress track and summary view.",
        "survey questions",
        &["Questionnaire"],
    ),
    e(
        "query-builder",
        "QueryBuilder",
        Group::Modules,
        "Visual boolean rule builder with AND / OR toggle, operator cycling, add/remove rows.",
        "query rules",
        &["QueryBuilder"],
    ),
    e(
        "cron-builder",
        "CronBuilder",
        Group::Modules,
        "Visual 5-field Cron schedule builder with segmented field tiles, quick presets.",
        "cron schedule",
        &["CronBuilder"],
    ),
    e(
        "equalizer",
        "Equalizer",
        Group::Modules,
        "Multi-band pro-audio vertical equalizer faders with dB readout and curve presets.",
        "eq audio bands",
        &["Equalizer"],
    ),
    e(
        "payment-method-card",
        "PaymentMethodCard",
        Group::Modules,
        "Saved payment methods selector with default-card state and inline add-card action.",
        "payment card",
        &["PaymentMethodCard"],
    ),
    e(
        "team-roster",
        "TeamRoster",
        Group::Modules,
        "Role-filterable team roster with initials avatars, live online dots, and selection state.",
        "team members",
        &["TeamRoster"],
    ),
    e(
        "feature-matrix",
        "FeatureMatrix",
        Group::Modules,
        "Multi-tier plan capability comparison table with highlighted recommended column.",
        "features comparison",
        &["FeatureMatrix"],
    ),
    e(
        "pricing-table",
        "PricingTable",
        Group::Modules,
        "SaaS pricing comparison table with Monthly / Annual toggle, savings badge, highlighted popular tier.",
        "pricing tiers",
        &["PricingTable"],
    ),
    e(
        "notification-center",
        "NotificationCenter",
        Group::Modules,
        "Filterable inbox panel with All / Unread tabs, unread indicators, Mark all read, and single-click read toggle.",
        "notifications inbox",
        &["NotificationCenter"],
    ),
    e(
        "comment-thread",
        "CommentThread",
        Group::Modules,
        "Collaborative comment thread with initials avatars, resolved status badge, optional ReactionBar.",
        "comments",
        &["CommentThread"],
    ),
    e(
        "hotkey-sheet",
        "HotkeySheet",
        Group::Modules,
        "Searchable categorized keyboard shortcut reference sheet.",
        "shortcuts sheet",
        &["HotkeySheet"],
    ),
    e(
        "zoom-pan",
        "ZoomPan",
        Group::Modules,
        "Interactive zoomable and pannable 2D viewport with floating zoom HUD controls.",
        "zoom pan",
        &["ZoomPan"],
    ),
    e(
        "waveform",
        "Waveform",
        Group::Modules,
        "Interactive mirrored audio waveform timeline scrubber.",
        "audio waveform",
        &["Waveform"],
    ),
    e(
        "peer-cursor",
        "PeerCursor",
        Group::Modules,
        "Collaborators' pointers in a multiplayer view.",
        "multiplayer cursors",
        &["PeerCursor", "PeerCursorStage"],
    ),
    e(
        "plan-annotator",
        "PlanAnnotator",
        Group::Modules,
        "Visual coding-agent plan review studio with line-numbered plan steps.",
        "plan review",
        &["PlanAnnotator"],
    ),
    e(
        "prototype-pin-stage",
        "PrototypePinStage",
        Group::Modules,
        "Interactive prototype review stage with Desktop/Mobile viewport toggle.",
        "review pins",
        &["PrototypePinStage"],
    ),
    e(
        "gen-ui-renderer",
        "GenUiRenderer",
        Group::Modules,
        "Side-by-side Generative UI studio showing a compact streaming UI DSL token stream on the left.",
        "generative ui",
        &["GenUiRenderer"],
    ),
    e(
        "coworker-queue",
        "CoworkerQueue",
        Group::Modules,
        "Local desktop AI coworker task queue showing per-task sandbox scope badges and one-click Grant / Pause toggles.",
        "agent tasks queue",
        &["CoworkerQueue"],
    ),
    e(
        "reasoning-card",
        "ReasoningCard",
        Group::Modules,
        "Collapsible Chain-of-Thought reasoning block (\"Thought for 1.8s · 3 steps\").",
        "reasoning steps",
        &["ReasoningCard"],
    ),
    e(
        "tool-call-card",
        "ToolCallCard",
        Group::Modules,
        "Structured AI tool invocation card with status badge, args/output preview.",
        "tool call",
        &["ToolCallCard"],
    ),
    e(
        "source-citation",
        "SourceCitation",
        Group::Modules,
        "Compact numbered source citation pill ([1] weft-core) for grounded AI answers.",
        "citation source",
        &["SourceCitation"],
    ),
    e(
        "inline-citation-card",
        "InlineCitationCard",
        Group::Modules,
        "Answer card with numbered inline citation chips and a paginated source preview card.",
        "citation",
        &["InlineCitationCard"],
    ),
    e(
        "agent-handoff-card",
        "AgentHandoffCard",
        Group::Modules,
        "Agent-to-human or specialist handoff escalation card with confidence badge and action bar.",
        "handoff",
        &["AgentHandoffCard"],
    ),
    e(
        "agent-fleet",
        "AgentFleet",
        Group::Modules,
        "Live multi-agent fleet dashboard displaying parallel agent workers, semantic state pills, progress tracks.",
        "agents fleet",
        &["AgentFleet"],
    ),
    e(
        "autonomy-dial",
        "AutonomyDial",
        Group::Modules,
        "Interactive agent autonomy selector with gliding spring pill and live permission matrix.",
        "autonomy",
        &["AutonomyDial"],
    ),
    e(
        "checkpoint-bar",
        "CheckpointBar",
        Group::Modules,
        "Interactive agent checkpoint selector with revision pills and spring-animated rewind action.",
        "checkpoints",
        &["CheckpointBar"],
    ),
    e(
        "test-results-panel",
        "TestResultsPanel",
        Group::Modules,
        "Structured test suite results panel with status filters and expandable failure stack traces.",
        "tests results",
        &["TestResultsPanel"],
    ),
    e(
        "prompt-grid",
        "PromptGrid",
        Group::Modules,
        "Grid of clickable starter prompt tiles.",
        "prompts",
        &["PromptGrid"],
    ),
    e(
        "mcp-catalog-card",
        "McpCatalogCard",
        Group::Modules,
        "Interactive AI-agent MCP component & token registry for inspecting structured design-system tools.",
        "mcp tools",
        &["McpCatalogCard"],
    ),
    e(
        "transaction-ledger",
        "TransactionLedger",
        Group::Modules,
        "Dense enterprise financial and operations ledger.",
        "ledger transactions",
        &["TransactionLedger"],
    ),
    e(
        "status-bar",
        "StatusBar",
        Group::Modules,
        "A compact 28 px workspace footer status bar with leading and trailing item groups.",
        "status bar window",
        &["StatusBar"],
    ),
    e(
        "window-titlebar",
        "WindowTitlebar",
        Group::Modules,
        "Clean unified window titlebar with automatic leading traffic-light inset room on macOS, optional subtitle.",
        "titlebar window",
        &["WindowTitlebar"],
    ),
    e(
        "settings-blocks",
        "SettingsBlocks",
        Group::Modules,
        "A settings page (Once UI's settings blocks).",
        "settings",
        &["SettingsBlocks"],
    ),
    // Blocks
    e(
        "hero-section",
        "HeroSection",
        Group::Blocks,
        "Composed product / welcome hero section combining an announcement pill, display typography.",
        "hero landing",
        &["HeroSection"],
    ),
    e(
        "cta-banner",
        "CtaBanner",
        Group::Blocks,
        "High-converting Call-to-Action section supporting split or centered layouts, trust checkmarks.",
        "call to action",
        &["CtaBanner"],
    ),
    e(
        "family-footer",
        "FamilyFooter",
        Group::Blocks,
        "Complete multi-column product footer with brand column, structured link groups, copyright notice.",
        "footer",
        &["FooterBlock"],
    ),
    e(
        "testimonial-grid",
        "TestimonialGrid",
        Group::Blocks,
        "Multi-column customer testimonials section.",
        "testimonials",
        &["TestimonialGrid"],
    ),
    e(
        "split-showcase",
        "SplitShowcase",
        Group::Blocks,
        "Interactive split-screen feature tour.",
        "showcase",
        &["SplitShowcase"],
    ),
    e(
        "resource-directory",
        "ResourceDirectory",
        Group::Blocks,
        "Curated bookmark & template directory grid.",
        "directory",
        &["ResourceDirectory"],
    ),
    e(
        "slide-deck-preview",
        "SlideDeckPreview",
        Group::Blocks,
        "Interactive slide deck & storyboard studio.",
        "slides deck",
        &["SlideDeckPreview"],
    ),
    e(
        "bento-grid",
        "BentoGrid",
        Group::Blocks,
        "Asymmetric Bento feature & metrics grid organized into responsive horizontal rows of weighted BentoCell tiles.",
        "bento",
        &["BentoGrid"],
    ),
    e(
        "auth-card",
        "AuthCard",
        Group::Blocks,
        "Complete authentication card block combining a Sign in / Create account segmented switch.",
        "sign in auth",
        &["AuthCard"],
    ),
    e(
        "dashboard-block",
        "DashboardBlock",
        Group::Blocks,
        "Complete composed SaaS analytics dashboard block combining a header.",
        "dashboard",
        &["DashboardBlock"],
    ),
    e(
        "onboarding-block",
        "OnboardingBlock",
        Group::Blocks,
        "Interactive onboarding & workspace setup block combining step indicators, selectable role cards.",
        "onboarding",
        &["OnboardingBlock"],
    ),
    e(
        "settings-page-block",
        "SettingsPageBlock",
        Group::Blocks,
        "Complete desktop Preferences / Settings page block.",
        "settings page",
        &["SettingsPageBlock"],
    ),
    e(
        "ai-workspace-block",
        "AiWorkspaceBlock",
        Group::Blocks,
        "Complete 21st-century AI desktop client layout combining NavigationRail.",
        "ai workspace",
        &["AiWorkspaceBlock"],
    ),
];

/// Public types of the kit that have a `build` method and are not components with a page of
/// their own. Add a type here only with the reason beside it.
#[cfg(test)]
const NOT_COMPONENTS: &[&str] = &[];

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};
    use std::path::Path;

    use super::*;

    /// The identifiers of the `pub use` lines in `src`: the paths are lower case, so the
    /// capitalised words that are not constants are the types.
    fn used_types(src: &str, out: &mut BTreeSet<String>) {
        for stmt in src.split(';').filter(|s| s.contains("pub use")) {
            out.extend(
                stmt.split(|c: char| !(c.is_alphanumeric() || c == '_'))
                    .filter(|w| w.starts_with(|c: char| c.is_ascii_uppercase()))
                    .filter(|w| w.chars().any(|c| c.is_ascii_lowercase()))
                    .map(str::to_string),
            );
        }
    }

    /// The text of `pub mod <name> { .. }` in `src`.
    fn layer<'a>(src: &'a str, name: &str) -> &'a str {
        let start = src
            .find(&format!("pub mod {name} {{"))
            .unwrap_or_else(|| panic!("lib.rs has the layer `{name}`"));
        let mut depth = 0;
        for (i, c) in src[start..].char_indices() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return &src[start..start + i];
                    }
                }
                _ => {}
            }
        }
        panic!("the layer `{name}` is closed")
    }

    /// The public types of the kit: those of its layer modules and of `effects`.
    fn public_types() -> BTreeSet<String> {
        let lib = include_str!("../src/lib.rs");
        let mut out = BTreeSet::new();
        for name in [
            "foundations",
            "primitives",
            "controls",
            "dataviz",
            "modules",
            "blocks",
        ] {
            used_types(layer(lib, name), &mut out);
        }
        used_types(include_str!("../src/effects/mod.rs"), &mut out);
        out
    }

    /// The type of an `impl` line at the top of a file (`impl<S: 'static> Card<S> {`,
    /// `impl Default for Card<S> {`).
    fn impl_self(line: &str) -> Option<&str> {
        let mut rest = line.strip_prefix("impl")?;
        if rest.starts_with('<') {
            let mut depth = 0;
            let end = rest.char_indices().find_map(|(i, c)| {
                match c {
                    '<' => depth += 1,
                    '>' => depth -= 1,
                    _ => {}
                }
                (depth == 0).then_some(i + 1)
            })?;
            rest = &rest[end..];
        }
        if let Some((_, ty)) = rest.split_once(" for ") {
            rest = ty;
        }
        let rest = rest.trim_start();
        let end = rest
            .find(|c: char| !(c.is_alphanumeric() || c == '_'))
            .unwrap_or(rest.len());
        Some(&rest[..end]).filter(|t| !t.is_empty())
    }

    /// The types of `kit/src` with a `pub fn build`: the components.
    fn built_types(dir: &Path, out: &mut BTreeMap<String, String>) {
        for entry in std::fs::read_dir(dir).expect("kit/src") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                built_types(&path, out);
                continue;
            }
            if path.extension().is_none_or(|e| e != "rs") {
                continue;
            }
            let src = std::fs::read_to_string(&path).expect("a source file");
            let mut current = None;
            for line in src.lines() {
                if line.starts_with("impl") {
                    current = impl_self(line);
                } else if line.starts_with('}') {
                    current = None;
                } else if let Some(ty) = current
                    && line.starts_with("    pub fn build(")
                {
                    out.entry(ty.to_string())
                        .or_insert_with(|| path.display().to_string());
                }
            }
        }
    }

    #[test]
    fn every_public_component_has_an_entry() {
        let public = public_types();
        let mut built = BTreeMap::new();
        built_types(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut built,
        );
        let named: BTreeSet<&str> = ENTRIES.iter().flat_map(|e| e.types).copied().collect();
        let missing: Vec<String> = built
            .iter()
            .filter(|(ty, _)| public.contains(*ty))
            .filter(|(ty, _)| {
                !named.contains(ty.as_str()) && !NOT_COMPONENTS.contains(&ty.as_str())
            })
            .map(|(ty, file)| format!("{ty} ({file})"))
            .collect();
        assert!(
            missing.is_empty(),
            "public components with no catalog entry (add one to ENTRIES, or to NOT_COMPONENTS \
             with a reason): {missing:?}"
        );
    }

    #[test]
    fn entries_name_public_types_once() {
        let public = public_types();
        let mut seen = BTreeMap::new();
        for e in ENTRIES {
            for ty in e.types {
                assert!(
                    public.contains(*ty),
                    "{} names `{ty}`, which the kit does not export",
                    e.id
                );
                if let Some(other) = seen.insert(*ty, e.id) {
                    panic!("`{ty}` is named by both `{other}` and `{}`", e.id);
                }
            }
        }
        for ty in NOT_COMPONENTS {
            assert!(
                public.contains(*ty),
                "NOT_COMPONENTS names `{ty}`, which is not exported"
            );
            assert!(
                !seen.contains_key(ty),
                "`{ty}` has an entry and is in NOT_COMPONENTS"
            );
        }
    }

    #[test]
    fn ids_are_unique_kebab_and_grouped_in_order() {
        let mut ids = BTreeSet::new();
        for e in ENTRIES {
            assert!(ids.insert(e.id), "the id `{}` is used twice", e.id);
            assert!(
                e.id.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'),
                "the id `{}` is not kebab case",
                e.id
            );
            assert!(!e.summary.is_empty(), "`{}` has no summary", e.id);
        }
        assert!(
            ENTRIES.windows(2).all(|w| w[0].group <= w[1].group),
            "entries are listed group by group, in sidebar order"
        );
        for g in Group::ALL {
            assert!(
                ENTRIES.iter().any(|e| e.group == g),
                "{} has no entry",
                g.title()
            );
        }
    }

    #[test]
    fn every_route_reads_back_as_its_entry() {
        for e in ENTRIES {
            assert_eq!(<&Entry as Route>::parse(&e.path()), Some(e));
        }
        assert_eq!(<&Entry as Route>::parse("/layout/select"), None);
        assert_eq!(<&Entry as Route>::parse("/basics"), None);
    }

    #[test]
    fn the_search_finds_by_title_keyword_and_type() {
        let ids = |q: &str| -> Vec<&str> {
            ENTRIES
                .iter()
                .filter(|e| e.matches(q))
                .map(|e| e.id)
                .collect()
        };
        assert!(ids("segmented").contains(&"segmented-control"));
        assert!(ids("Divider").contains(&"line"));
        assert!(ids("badge").contains(&"tag"));
        assert_eq!(ids("").len(), ENTRIES.len());
        assert!(ids("zzqqxx").is_empty());
    }
}
