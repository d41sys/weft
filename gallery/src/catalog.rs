//! The gallery's catalog: one entry per component of the kit, in groups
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
    /// Engine: what the core does by itself.
    Engine,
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
    /// `pages/engine`: Engine.
    Engine,
}

impl Group {
    /// Every group, in sidebar order.
    pub const ALL: [Group; 18] = [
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
        Group::Engine,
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
            Group::Engine => ("Engine", "engine", Dir::Engine),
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
    /// The name it is listed under.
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
        "A box that lays its children out along one axis, with every value from the theme's tokens.",
        "row col stack axis",
        &["Flex"],
    ),
    e(
        "grid",
        "Grid",
        Group::Layout,
        "Children laid out in two directions.",
        "columns masonry auto fit MasonryGrid",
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
        "A 1 px hairline in the theme's line colour, horizontal (the default) or vertical, with an inset or words in its middle.",
        "divider rule separator hairline",
        &["Divider"],
    ),
    e(
        "mask",
        "Mask",
        Group::Layout,
        "Content seen through a soft window.",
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
        "A frame of a fixed width-to-height ratio that clips what is in it.",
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
        "Decorative layers behind content.",
        "gradient dots grid lines",
        &["Background"],
    ),
    e(
        "fade",
        "Fade",
        Group::Surfaces,
        "An overlay along one edge of a box that goes from the colour of the surface behind to clear.",
        "edge dissolve gradient scroll shadow",
        &["Fade", "ScrollShadow"],
    ),
    e(
        "banner",
        "Banner",
        Group::Surfaces,
        "An inline message of a severity: info, success, warning or danger.",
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
        "A section whose header shows or hides its body, with a chevron that turns.",
        "disclosure expand collapse details",
        &["Collapsible", "Disclosure"],
    ),
    e(
        "phone-frame",
        "PhoneFrame",
        Group::Surfaces,
        "A phone round any element: cutouts, side buttons, home bar, either way up, in any finish.",
        "device mockup mobile bezel",
        &["PhoneFrame"],
    ),
    e(
        "tablet-frame",
        "TabletFrame",
        Group::Surfaces,
        "A tablet round any element, upright or lying down.",
        "device mockup pad",
        &["TabletFrame"],
    ),
    e(
        "laptop-frame",
        "LaptopFrame",
        Group::Surfaces,
        "An open laptop round any element.",
        "device mockup notebook computer",
        &["LaptopFrame"],
    ),
    e(
        "monitor-frame",
        "MonitorFrame",
        Group::Surfaces,
        "A screen on a stand round any element.",
        "device mockup desktop display",
        &["MonitorFrame"],
    ),
    e(
        "watch-frame",
        "WatchFrame",
        Group::Surfaces,
        "A round or square watch round any element.",
        "device mockup wearable",
        &["WatchFrame"],
    ),
    e(
        "tv-frame",
        "TvFrame",
        Group::Surfaces,
        "A television round any element.",
        "device mockup screen living room",
        &["TvFrame"],
    ),
    e(
        "fold-frame",
        "FoldFrame",
        Group::Surfaces,
        "A folding phone round any element, open or shut.",
        "device mockup foldable hinge",
        &["FoldFrame"],
    ),
    e(
        "handheld-frame",
        "HandheldFrame",
        Group::Surfaces,
        "A handheld console round any element.",
        "device mockup game portable",
        &["HandheldFrame"],
    ),
    e(
        "device-showcase",
        "DeviceShowcase",
        Group::Surfaces,
        "A phone before a laptop with one view at two sizes.",
        "mockup responsive hero",
        &["DeviceShowcase"],
    ),
    e(
        "browser-frame",
        "BrowserFrame",
        Group::Surfaces,
        "A browser window round any element: tabs, address and arrows, in three layouts.",
        "window web mockup tabs address",
        &["BrowserFrame"],
    ),
    e(
        "window-frame",
        "WindowFrame",
        Group::Surfaces,
        "A desktop window round any element, its controls where the platform puts them.",
        "mockup title bar controls",
        &["WindowFrame"],
    ),
    e(
        "terminal-frame",
        "TerminalFrame",
        Group::Surfaces,
        "A terminal window round any element, in the monospace family.",
        "console shell mockup",
        &["TerminalFrame"],
    ),
    e(
        "editor-frame",
        "EditorFrame",
        Group::Surfaces,
        "A code editor window: tabs, side list, line numbers and a foot.",
        "ide code mockup",
        &["EditorFrame"],
    ),
    e(
        "phone-status-bar",
        "PhoneStatusBar",
        Group::Surfaces,
        "A phone's time, signal, network and battery, and the home bar.",
        "home indicator battery signal",
        &["PhoneStatusBar", "HomeBar"],
    ),
    e(
        "lock-screen",
        "LockScreen",
        Group::Surfaces,
        "A locked phone: time, date, stacked notices and two buttons.",
        "notifications clock",
        &["LockScreen"],
    ),
    e(
        "notice-banner",
        "NoticeBanner",
        Group::Surfaces,
        "A notification that drops in and is swiped away.",
        "notification toast push",
        &["NoticeBanner"],
    ),
    e(
        "live-island",
        "LiveIsland",
        Group::Surfaces,
        "A small pill for something going on that grows into a panel.",
        "live activity pill timer",
        &["LiveIsland"],
    ),
    e(
        "app-grid",
        "AppGrid",
        Group::Surfaces,
        "A home screen: app icons with badges, and a dock.",
        "icons launcher home screen dock badge",
        &["AppGrid"],
    ),
    e(
        "control-tiles",
        "ControlTiles",
        Group::Surfaces,
        "Quick switches beside two upright sliders.",
        "control centre toggles brightness volume",
        &["ControlTiles"],
    ),
    e(
        "keypad",
        "Keypad",
        Group::Surfaces,
        "The round keys of a dialler or a passcode lock.",
        "dial pin passcode numbers",
        &["Keypad"],
    ),
    e(
        "soft-keyboard",
        "SoftKeyboard",
        Group::Surfaces,
        "The keyboard on a phone's screen, showing the key that is down.",
        "keys letters numbers on screen",
        &["SoftKeyboard"],
    ),
    e(
        "share-sheet",
        "ShareSheet",
        Group::Surfaces,
        "The sheet that rises to send something on.",
        "send people actions bottom sheet",
        &["ShareSheet"],
    ),
    e(
        "message-thread",
        "MessageThread",
        Group::Surfaces,
        "A conversation of bubbles with tails, delivery and typing dots.",
        "chat sms conversation bubbles typing",
        &["MessageThread"],
    ),
    e(
        "call-screen",
        "CallScreen",
        Group::Surfaces,
        "A phone call: who, how long, and what can be done.",
        "incoming dial mute speaker",
        &["CallScreen"],
    ),
    e(
        "now-playing",
        "NowPlaying",
        Group::Surfaces,
        "Cover, names, a scrubber and the controls of what is playing.",
        "music player audio scrubber",
        &["NowPlaying"],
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
        "A pulled quotation.",
        "quote citation",
        &["BlockQuote"],
    ),
    e(
        "inline-code",
        "InlineCode",
        Group::Content,
        "Code inside a sentence.",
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
        "Rows of items with icons, badges and shortcuts, picked by press or keys.",
        "ordered unordered items list item",
        &["List"],
    ),
    e(
        "table",
        "Table",
        Group::Content,
        "Rows and columns: sortable, resizable, editable, with a sticky header.",
        "data table rows columns sort DataTable",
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
        "A table whose rows open to show the rows under them.",
        "tree table hierarchy rows",
        &["TreeTable"],
    ),
    e(
        "check-tree",
        "CheckTree",
        Group::Content,
        "A tree of checkboxes; a branch is on, off or mixed from its leaves.",
        "tree checkboxes",
        &["CheckTree"],
    ),
    e(
        "description-list",
        "DescriptionList",
        Group::Content,
        "Labels and their values, one pair to a row.",
        "key value definition",
        &["DescriptionList"],
    ),
    e(
        "timeline",
        "Timeline",
        Group::Content,
        "Events in order, each with a time, a detail and a tone.",
        "events history order",
        &["Timeline"],
    ),
    e(
        "note",
        "Note",
        Group::Content,
        "A stack of Markdown, facts, steps and a diff size.",
        "callout note steps",
        &["Note"],
    ),
    e(
        "media",
        "Media",
        Group::Content,
        "A picture in a frame.",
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
        "Two images under a divider you drag.",
        "before after slider",
        &["CompareSlider"],
    ),
    e(
        "image-zoom",
        "ImageZoom",
        Group::Content,
        "A picture you zoom and pan.",
        "zoom image magnify",
        &["ImageZoom"],
    ),
    e(
        "photo-viewer",
        "PhotoViewer",
        Group::Content,
        "A strip of photos that opens into a lightbox.",
        "lightbox gallery photos",
        &["PhotoViewer"],
    ),
    e(
        "logo",
        "Logo",
        Group::Content,
        "A brand's mark and its name.",
        "brand mark monogram",
        &["Logo"],
    ),
    e(
        "logo-cloud",
        "LogoCloud",
        Group::Content,
        "A strip of brands under a caption.",
        "logos grid brands",
        &["LogoCloud"],
    ),
    e(
        "og-card",
        "OgCard",
        Group::Content,
        "A link shown as its own preview.",
        "open graph link preview",
        &["OgCard"],
    ),
    e(
        "spoiler",
        "Spoiler",
        Group::Content,
        "A secret hidden until pressed.",
        "hidden reveal text",
        &["Spoiler"],
    ),
    e(
        "qr-code",
        "QrCode",
        Group::Content,
        "A QR code of a value, with module styles, a centre picture and a caption.",
        "qr scan camera two dimensional",
        &["QrCode"],
    ),
    e(
        "matrix-code",
        "MatrixCode",
        Group::Content,
        "Data Matrix, Micro QR, Aztec and PDF417 codes.",
        "datamatrix aztec pdf417 micro qr scan",
        &["MatrixCode"],
    ),
    e(
        "barcode",
        "Barcode",
        Group::Content,
        "Linear barcodes with their digits and guard bars.",
        "ean upc code128 code39 itf codabar isbn scan",
        &["Barcode"],
    ),
    e(
        "barcode-label",
        "BarcodeLabel",
        Group::Content,
        "A product label: name, price and barcode.",
        "price tag shelf product",
        &["BarcodeLabel"],
    ),
    // Navigation
    e(
        "smart-link",
        "SmartLink",
        Group::Navigation,
        "A link with an optional icon before it, a mark when it leaves the app, and a choice of underline.",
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
        "A button that confirms a destructive action only once it has been held down to the end.",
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
        "option row menu item heading",
        &["OptionRow", "OptionHeading"],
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
        "A vertical rail of destinations as rounded tiles with a sliding mark, or a compact 40 px strip of icons.",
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
        "Previous and next buttons around numbered pages, with an ellipsis where pages are left out.",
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
        "The steps of a wizard in a row, done, current and upcoming, joined by a track that fills.",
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
        "A floating bar of app icons that grow under the pointer, with dots for the running ones and badges.",
        "dock magnify launcher",
        &["Dock"],
    ),
    e(
        "icon-swap-button",
        "IconSwapButton",
        Group::Navigation,
        "Two or more pictures that cross in one place: play and pause, lock, sound, expand, fullscreen, bookmark.",
        "play pause lock unlock mute sound expand collapse FullscreenButton BookmarkButton toggle",
        &["IconSwapButton"],
    ),
    e(
        "sort-button",
        "SortButton",
        Group::Navigation,
        "A heading that sorts: none, ascending, descending.",
        "sort column order arrow",
        &["SortButton"],
    ),
    e(
        "refresh-button",
        "RefreshButton",
        Group::Navigation,
        "Turns while busy and finishes its turn.",
        "reload sync spin",
        &["RefreshButton"],
    ),
    e(
        "undo-button",
        "UndoButton",
        Group::Navigation,
        "Archive or delete, then a chance to undo while a ring drains.",
        "undo archive delete countdown ring",
        &["UndoButton"],
    ),
    e(
        "resend-button",
        "ResendButton",
        Group::Navigation,
        "Send a code again once the wait has counted down.",
        "resend code countdown cooldown",
        &["ResendButton"],
    ),
    e(
        "reveal-key",
        "RevealKey",
        Group::Navigation,
        "A secret that is hidden, shown for a while, and copied.",
        "secret api key token show hide copy",
        &["RevealKey"],
    ),
    e(
        "promo-code",
        "PromoCode",
        Group::Navigation,
        "A chip that opens into a field, checks the code, and shows it applied or refused.",
        "coupon discount voucher",
        &["PromoCode"],
    ),
    e(
        "cart-button",
        "CartButton",
        Group::Navigation,
        "Add to cart, a check, then a stepper with rolling digits.",
        "cart basket add buy shop",
        &["CartButton"],
    ),
    e(
        "quantity-stepper",
        "QuantityStepper",
        Group::Navigation,
        "A count with a button to each side and rolling digits.",
        "quantity stepper plus minus count",
        &["QuantityStepper"],
    ),
    e(
        "clap-button",
        "ClapButton",
        Group::Navigation,
        "Press many times: a +n floats up and the count rolls.",
        "clap applause cheer",
        &["ClapButton"],
    ),
    e(
        "like-button",
        "LikeButton",
        Group::Navigation,
        "A heart that fills with a burst, and a count that rolls.",
        "like heart love favourite",
        &["LikeButton"],
    ),
    e(
        "follow-button",
        "FollowButton",
        Group::Navigation,
        "Follow, following, and unfollow under the pointer.",
        "follow unfollow subscribe",
        &["FollowButton"],
    ),
    e(
        "generate-button",
        "GenerateButton",
        Group::Navigation,
        "Generate, working with a sheen, stop.",
        "generate stop ai sheen",
        &["GenerateButton"],
    ),
    e(
        "vote-buttons",
        "VoteButtons",
        Group::Navigation,
        "Up and down votes with a rolling score.",
        "vote upvote downvote score",
        &["VoteButtons"],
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
        "hint label hover KeyTip",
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
        "preview hover card CursorCard",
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
        "A button that opens into a small form and then shows that it was sent.",
        "popover form feedback",
        &["PopoverForm"],
    ),
    e(
        "popup-list",
        "PopupList",
        Group::Overlays,
        "A floating list against an anchor, for palettes, mentions and filtered menus.",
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
        "Emoji to search and pick, with the recent ones, category tabs and a grid.",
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
        "loading busy ai thinking orbit arc bars grid shimmer",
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
        "A panel that says how something ended: done, a warning or an error, with what to do next.",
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
        "A mark that loads.",
        "splash loader logo",
        &["LogoLoader"],
    ),
    e(
        "action-button",
        "ActionButton",
        Group::Status,
        "Idle, busy, done with a check, or failed with a shake, at one width.",
        "submit save loading busy success error",
        &["ActionButton"],
    ),
    e(
        "record-button",
        "RecordButton",
        Group::Status,
        "Record with a live level and time, then stop.",
        "record microphone voice memo stop",
        &["RecordButton"],
    ),
    e(
        "call-button",
        "CallButton",
        Group::Status,
        "Call, ringing, in a call with its time, end.",
        "call phone ringing hang up",
        &["CallButton"],
    ),
    e(
        "merge-button",
        "MergeButton",
        Group::Status,
        "Checks running, ready to merge, merged.",
        "merge pull request checks",
        &["MergeButton"],
    ),
    e(
        "connect-button",
        "ConnectButton",
        Group::Status,
        "Connect, connecting, connected, and disconnect under the pointer.",
        "connect disconnect link integration",
        &["ConnectButton"],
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
        "persona name detail presence UserMenu",
        &["User"],
    ),
    // Scrolling
    e(
        "scroller",
        "Scroller",
        Group::Scrolling,
        "A strip of items that scrolls.",
        "scroll strip arrows AutoScroll",
        &["Scroller"],
    ),
    e(
        "carousel",
        "Carousel",
        Group::Scrolling,
        "Slides one at a time, with previous and next buttons, dots and the arrow keys.",
        "slides snap fade Swiper",
        &["Carousel"],
    ),
    e(
        "marquee",
        "Marquee",
        Group::Scrolling,
        "A strip of items that scrolls along by itself, with buttons to step it.",
        "auto scroll ticker marquee",
        &["MarqueeStrip"],
    ),
    e(
        "infinite-scroll",
        "InfiniteScroll",
        Group::Scrolling,
        "A feed that grows as it is read.",
        "load more lazy",
        &["InfiniteScroll"],
    ),
    e(
        "scroll-lock",
        "ScrollLock",
        Group::Scrolling,
        "Freezes the scrolling of the view around it while locked.",
        "freeze page overlay",
        &["ScrollLock"],
    ),
    e(
        "scroll-bar",
        "ScrollBar",
        Group::Scrolling,
        "A thin scroll bar over the content, vertical by default or horizontal.",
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
        "Content that plays in from a preset look.",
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
        "A folder that opens on a press and fans out the cards inside it.",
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
        "Nodes on rings around a centre; picking one shows what it is.",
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
        "Light, dark or the system's appearance.",
        "light dark system scheme",
        &["ThemeSwitcher"],
    ),
    e(
        "style-panel",
        "StylePanel",
        Group::Theming,
        "The live theme settings.",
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
        "Keeps Tab and Shift+Tab inside child while the focus is in it and the trap is active.",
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
        "Content that assistive tools read and the eye does not see.",
        "screen reader only hidden",
        &["VisuallyHidden"],
    ),
    e(
        "sounds",
        "Sounds",
        Group::Behaviour,
        "A short sound for each moment of an interface, played when the app asks.",
        "audio sfx feedback click mute",
        &["UiSounds", "UiSound"],
    ),
    // Form controls
    e(
        "input",
        "Input",
        Group::FormControls,
        "A single-line text field.",
        "text field input PasswordInput",
        &["TextInput"],
    ),
    e(
        "textarea",
        "Textarea",
        Group::FormControls,
        "A text field of several lines.",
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
        "The list of a form's errors, at its top.",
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
        "A radio group of cards.",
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
        "Several choices from a list, shown as chips.",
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
        "A field that turns words into tags.",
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
        "An amount of money in a currency.",
        "money currency",
        &["CurrencyInput"],
    ),
    e(
        "otp-input",
        "OTPInput",
        Group::FormControls,
        "A one-time code, one cell per character.",
        "otp code verification",
        &["InputOtp"],
    ),
    e(
        "pin-pad",
        "PinPad",
        Group::FormControls,
        "A keypad for a PIN.",
        "pin keypad",
        &["PinPad"],
    ),
    e(
        "inline-edit",
        "InlineEdit",
        Group::FormControls,
        "Text that turns into a field when pressed.",
        "edit in place",
        &["InlineEdit"],
    ),
    e(
        "search-bar",
        "SearchBar",
        Group::FormControls,
        "A field for a search.",
        "search fuzzy find",
        &["SearchBar"],
    ),
    e(
        "find-bar",
        "FindBar",
        Group::FormControls,
        "The find and replace bar of an editor.",
        "find in page",
        &["FindBar"],
    ),
    e(
        "filter-bar",
        "FilterBar",
        Group::FormControls,
        "A row of filters for a list.",
        "filters facets",
        &["FilterBar"],
    ),
    e(
        "date-input",
        "DateInput",
        Group::FormControls,
        "A date typed in segments.",
        "date field",
        &["DateField"],
    ),
    e(
        "date-picker",
        "DatePicker",
        Group::FormControls,
        "A date typed, or picked from a month.",
        "calendar date",
        &["DatePicker", "CalendarMonth"],
    ),
    e(
        "date-range-picker",
        "DateRangePicker",
        Group::FormControls,
        "A range of dates typed, or picked from a month.",
        "date range DateRangeInput",
        &["DateRangePicker"],
    ),
    e(
        "time-field",
        "TimeField",
        Group::FormControls,
        "A time of day typed in segments.",
        "time",
        &["TimeField"],
    ),
    e(
        "date-time-field",
        "DateTimeField",
        Group::FormControls,
        "A date and a time in one field.",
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
        "A colour typed as text, with a swatch.",
        "color hex",
        &["ColorInput"],
    ),
    e(
        "color-picker",
        "ColorPicker",
        Group::FormControls,
        "A colour picked on a pad and a hue bar.",
        "color picker hue",
        &["ColorPicker"],
    ),
    e(
        "color-wheel",
        "ColorWheel",
        Group::FormControls,
        "A hue picked on a ring.",
        "color wheel hue",
        &["ColorWheel"],
    ),
    e(
        "swatch-picker",
        "SwatchPicker",
        Group::FormControls,
        "One colour from a row of swatches.",
        "swatches colors",
        &["SwatchPicker"],
    ),
    e(
        "gradient-editor",
        "GradientEditor",
        Group::FormControls,
        "The stops of a gradient.",
        "gradient stops",
        &["GradientEditor"],
    ),
    e(
        "curve-editor",
        "CurveEditor",
        Group::FormControls,
        "An easing curve with two handles.",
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
        "A range on a track, with two thumbs.",
        "two handles range",
        &["RangeSlider"],
    ),
    e(
        "angle-slider",
        "AngleSlider",
        Group::FormControls,
        "An angle on a dial.",
        "angle rotation",
        &["AngleSlider"],
    ),
    e(
        "knob",
        "Knob",
        Group::FormControls,
        "A value on a rotary dial.",
        "rotary dial",
        &["Knob"],
    ),
    e(
        "wave-slider",
        "WaveSlider",
        Group::FormControls,
        "A slider whose filled part is a wave.",
        "wave slider",
        &["WaveSlider"],
    ),
    e(
        "wheel-picker",
        "WheelPicker",
        Group::FormControls,
        "One choice on a turning drum.",
        "wheel picker drum",
        &["WheelPicker"],
    ),
    e(
        "rating",
        "Rating",
        Group::FormControls,
        "A rating in stars.",
        "stars",
        &["Rating"],
    ),
    e(
        "password-strength",
        "PasswordStrength",
        Group::FormControls,
        "How strong a password is.",
        "password meter",
        &["PasswordStrength"],
    ),
    e(
        "shortcut-recorder",
        "ShortcutRecorder",
        Group::FormControls,
        "A keyboard shortcut, recorded by pressing it.",
        "hotkey record",
        &["ShortcutRecorder"],
    ),
    e(
        "signature-pad",
        "SignaturePad",
        Group::FormControls,
        "A pad to sign or draw on.",
        "signature draw",
        &["SignaturePad"],
    ),
    e(
        "file-dropzone",
        "FileDropzone",
        Group::FormControls,
        "A zone to drop or browse for files.",
        "upload drop files",
        &["FileDropzone"],
    ),
    e(
        "alignment-matrix",
        "AlignmentMatrix",
        Group::FormControls,
        "One of nine alignments on a grid.",
        "align grid position",
        &["AlignmentMatrix"],
    ),
    e(
        "transfer",
        "Transfer",
        Group::FormControls,
        "Items moved between two lists.",
        "transfer lists move",
        &["Transfer"],
    ),
    e(
        "sortable-list",
        "SortableList",
        Group::FormControls,
        "A list put in order by drag or keys.",
        "drag reorder",
        &["SortableList"],
    ),
    e(
        "cascader",
        "Cascader",
        Group::FormControls,
        "A choice made level by level, the levels side by side, with a search over whole paths.",
        "levels category hierarchy region columns",
        &["Cascader"],
    ),
    e(
        "tree-select",
        "TreeSelect",
        Group::FormControls,
        "A select whose popup is a tree: one leaf, or many with half-checked branches and tags.",
        "tree dropdown hierarchy tags",
        &["TreeSelect"],
    ),
    e(
        "list-box",
        "ListBox",
        Group::FormControls,
        "A standing list to choose one or many from, with groups, type-ahead and Shift ranges.",
        "listbox multiple range select list",
        &["ListBox"],
    ),
    e(
        "choice-cards",
        "ChoiceCards",
        Group::FormControls,
        "Large cards to choose one or many from, each with a picture and a price.",
        "plan tier card radio checkbox",
        &["ChoiceCards"],
    ),
    e(
        "tag-choice",
        "TagChoice",
        Group::FormControls,
        "Chips to choose one or many from, with a check that slides in.",
        "chips toggle interests",
        &["TagChoice"],
    ),
    e(
        "variant-picker",
        "VariantPicker",
        Group::FormControls,
        "The sizes and colours of a product, the sold out ones struck through.",
        "size colour swatch product option stock",
        &["VariantPicker"],
    ),
    e(
        "person-picker",
        "PersonPicker",
        Group::FormControls,
        "Find people by name and hold the chosen as chips.",
        "people assignee mention avatar chips",
        &["PersonPicker"],
    ),
    e(
        "icon-picker",
        "IconPicker",
        Group::FormControls,
        "A glyph out of a grid, with a search and categories.",
        "icon grid glyph symbol",
        &["IconPicker"],
    ),
    e(
        "font-picker",
        "FontPicker",
        Group::FormControls,
        "Font families, each drawn in itself, the recent ones first.",
        "typeface family typography",
        &["FontPicker"],
    ),
    e(
        "reaction-picker",
        "ReactionPicker",
        Group::FormControls,
        "A row of emoji that grows from its button.",
        "emoji react like",
        &["ReactionPicker"],
    ),
    e(
        "option-pills",
        "OptionPills",
        Group::FormControls,
        "Filter pills with counts, one or many.",
        "filter facet count pills",
        &["OptionPills"],
    ),
    e(
        "rank-picker",
        "RankPicker",
        Group::FormControls,
        "A score from 0 to 10 with labelled ends.",
        "score rating survey scale nps",
        &["RankPicker"],
    ),
    e(
        "mood-picker",
        "MoodPicker",
        Group::FormControls,
        "A face that goes from sad to glad along a slider.",
        "feeling face emotion feedback slider",
        &["MoodPicker"],
    ),
    // Data
    e(
        "bar-chart",
        "BarChart",
        Group::Data,
        "Vertical bars by category, with gridlines, hover and a bar to select.",
        "bars",
        &["BarChart"],
    ),
    e(
        "line-chart",
        "LineChart",
        Group::Data,
        "Lines of one or more series over an x axis, with hover.",
        "lines series",
        &["LineChart"],
    ),
    e(
        "line-bar-chart",
        "LineBarChart",
        Group::Data,
        "Two measures over one x axis: volume as bars and a rate as a line, each on its own scale.",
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
        "Series drawn as shapes on spokes, one spoke per measure, with a legend.",
        "radar spider",
        &["RadarChart"],
    ),
    e(
        "funnel-chart",
        "FunnelChart",
        Group::Data,
        "The stages of a conversion as bars that narrow, each with its count.",
        "funnel conversion",
        &["FunnelChart"],
    ),
    e(
        "candlestick-chart",
        "CandlestickChart",
        Group::Data,
        "Open, high, low and close of each period as candles, with volume bars under them.",
        "candles stock",
        &["CandlestickChart"],
    ),
    e(
        "stacked-bar-chart",
        "StackedBarChart",
        Group::Data,
        "Columns made of the series stacked on one another, with a legend.",
        "stacked bars",
        &["StackedBarChart"],
    ),
    e(
        "diverging-bars",
        "DivergingBars",
        Group::Data,
        "Gains and losses as bars to either side of a zero line, one row each.",
        "diverging",
        &["DivergingBars"],
    ),
    e(
        "treemap",
        "Treemap",
        Group::Data,
        "Tiles sized by value and coloured by their change, every tile focusable.",
        "treemap tiles",
        &["Treemap"],
    ),
    e(
        "heatmap",
        "Heatmap",
        Group::Data,
        "A grid of rows by columns, each cell in one of five steps of one hue against the largest value.",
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
        "Tasks as bars on a timeline, for planning a project.",
        "gantt schedule",
        &["GanttChart"],
    ),
    e(
        "calendar-schedule",
        "CalendarSchedule",
        Group::Data,
        "A day or a week of timed events on an hour grid, side by side where they overlap.",
        "schedule calendar week day agenda timeline events",
        &["CalendarSchedule"],
    ),
    e(
        "gauge",
        "Gauge",
        Group::Data,
        "A value on a curved scale with ticks, its bounds and a colour for its threshold.",
        "gauge dial RadialGauge",
        &["Gauge"],
    ),
    e(
        "linear-gauge",
        "LinearGauge",
        Group::Data,
        "A value on a straight bar with thresholds, for CPU, memory, quota or storage.",
        "meter linear",
        &["LinearGauge"],
    ),
    e(
        "sparkline",
        "Sparkline",
        Group::Data,
        "A small line of a value over time, for tables, figure cards and status rows.",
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
        "Values before and after, joined by lines between two vertical rails.",
        "slope",
        &["SlopeChart"],
    ),
    e(
        "category-bar",
        "CategoryBar",
        Group::Data,
        "One bar split into parts by share, for storage, capacity or a quota.",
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
        "A radial bar chart: one rounded petal per value, over rings that mark the scale.",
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
        "A ruler from -45° to +45° to straighten a picture, with a preview of the horizon.",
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
        "A dotted world map with pins and the routes between them.",
        "geo world map",
        &["GeoMap"],
    ),
    e(
        "org-chart",
        "OrgChart",
        Group::Data,
        "A top-down organization chart with selectable people and folding branches.",
        "org hierarchy",
        &["OrgChart"],
    ),
    e(
        "trace-waterfall",
        "TraceWaterfall",
        Group::Data,
        "The spans of a trace as a folding tree, each bar placed on a time axis and coloured by its service.",
        "trace spans",
        &["TraceWaterfall"],
    ),
    e(
        "stat-card",
        "StatCard",
        Group::Data,
        "A key figure with its change, a caption and an optional sparkline.",
        "kpi stat StatTile",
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
        "A leaderboard: rows in rank order, each with a bar against the leader.",
        "ranking",
        &["RankingChart"],
    ),
    e(
        "cost-waterfall",
        "CostWaterfall",
        Group::Data,
        "The cost of each step of an agent's run, adding up to the total in dollars.",
        "cost",
        &["CostWaterfall"],
    ),
    e(
        "guardrail-funnel",
        "GuardrailFunnel",
        Group::Data,
        "Policy gates in order, each with what reached it and what it passed and blocked.",
        "guardrail",
        &["GuardrailFunnel"],
    ),
    e(
        "json-viewer",
        "JsonViewer",
        Group::Data,
        "JSON as a tree whose objects and arrays fold.",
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
        "A diff of two texts, plus GitTree commit graphs and PrReview code review workspaces.",
        "diff changes git tree commit graph pr pull request review",
        &["Diff", "GitTree", "PrReview"],
    ),
    e(
        "chart-parts",
        "ChartParts",
        Group::Data,
        "The header, legend, status and swatches charts are built from.",
        "chart header legend status swatch",
        &["ChartHeader", "ChartLegend", "ChartStatus", "ChartSwatch"],
    ),
    e(
        "scatter-plot",
        "ScatterPlot",
        Group::Data,
        "Two values against each other, with groups, bubbles and a trend line.",
        "scatter bubble correlation",
        &["ScatterPlot"],
    ),
    e(
        "histogram",
        "Histogram",
        Group::Data,
        "How often values fall in each of a row of equal steps.",
        "histogram distribution bins",
        &["Histogram"],
    ),
    e(
        "density-plot",
        "DensityPlot",
        Group::Data,
        "Samples as smooth curves over each other.",
        "density kde ecdf distribution",
        &["DensityPlot"],
    ),
    e(
        "box-plot",
        "BoxPlot",
        Group::Data,
        "The middle half, the median, the ends and what is far from them.",
        "box whisker quartile median",
        &["BoxPlot"],
    ),
    e(
        "violin-plot",
        "ViolinPlot",
        Group::Data,
        "The shape of each group as a body, with its median.",
        "violin distribution",
        &["ViolinPlot"],
    ),
    e(
        "beeswarm-plot",
        "BeeswarmPlot",
        Group::Data,
        "Every value as a dot of its own.",
        "beeswarm strip dots distribution",
        &["BeeswarmPlot"],
    ),
    e(
        "ridge-plot",
        "RidgePlot",
        Group::Data,
        "Many distributions in overlapping rows.",
        "ridgeline joy distribution",
        &["RidgePlot"],
    ),
    e(
        "dumbbell-plot",
        "DumbbellPlot",
        Group::Data,
        "From one value to another for each thing.",
        "dumbbell range before after",
        &["DumbbellPlot"],
    ),
    e(
        "bullet-chart",
        "BulletChart",
        Group::Data,
        "Measures against their goals.",
        "bullet goal target kpi",
        &["BulletChart"],
    ),
    e(
        "bump-chart",
        "BumpChart",
        Group::Data,
        "How an order changes over time.",
        "bump rank ranking order",
        &["BumpChart"],
    ),
    e(
        "stream-chart",
        "StreamChart",
        Group::Data,
        "How a whole and its parts swell and shrink.",
        "stream area stacked river",
        &["StreamChart"],
    ),
    e(
        "marimekko-chart",
        "MarimekkoChart",
        Group::Data,
        "Shares of shares, true in area.",
        "marimekko mosaic market share",
        &["MarimekkoChart"],
    ),
    e(
        "sankey-chart",
        "SankeyChart",
        Group::Data,
        "What flows from where to where.",
        "sankey flow energy budget",
        &["SankeyChart"],
    ),
    e(
        "chord-chart",
        "ChordChart",
        Group::Data,
        "What groups give each other.",
        "chord relations matrix flow",
        &["ChordChart"],
    ),
    e(
        "sunburst-chart",
        "SunburstChart",
        Group::Data,
        "Parts within parts, as rings.",
        "sunburst hierarchy rings disk",
        &["SunburstChart"],
    ),
    e(
        "polar-area-chart",
        "PolarAreaChart",
        Group::Data,
        "Amounts that belong round a clock.",
        "polar rose nightingale months",
        &["PolarAreaChart"],
    ),
    e(
        "confusion-matrix",
        "ConfusionMatrix",
        Group::Data,
        "What it was against what was said.",
        "confusion matrix classifier accuracy",
        &["ConfusionMatrix"],
    ),
    e(
        "dot-matrix",
        "DotMatrix",
        Group::Data,
        "Parts of a hundred as dots to count.",
        "waffle dots percent parts",
        &["DotMatrix"],
    ),
    e(
        "bar-race",
        "BarRace",
        Group::Data,
        "Bars that pass each other as their values change.",
        "bar race ranking animated",
        &["BarRace"],
    ),
    // Effects
    e(
        "dissolve",
        "Dissolve",
        Group::Effects,
        "An element that comes apart when it goes: dust, embers, broken glass and more.",
        "dissolve disappear dust burn shatter exit",
        &["Dissolve"],
    ),
    e(
        "picture-fx",
        "PictureFx",
        Group::Effects,
        "What it holds seen another way: halftone, dither, ribbed glass, an old screen.",
        "filter halftone dither pixel duotone crt",
        &["PictureFx"],
    ),
    e(
        "live-backdrop",
        "LiveBackdrop",
        Group::Effects,
        "Backgrounds that live: aurora, pond, terrain, fire, stars.",
        "background shader aurora clouds stars galaxy",
        &["LiveBackdrop"],
    ),
    e(
        "letter-backdrop",
        "LetterBackdrop",
        Group::Effects,
        "A background of small letters: rain, tide, vortex, eclipse.",
        "background ascii letters matrix",
        &["LetterBackdrop"],
    ),
    e(
        "effect",
        "Effect",
        Group::Effects,
        "One slot for the interchangeable ambient effects.",
        "effect ambient",
        &["Effect"],
    ),
    e(
        "blob-fx",
        "BlobFx",
        Group::Effects,
        "Soft blobs of colour that wander and change shape, for a lively background.",
        "blob",
        &["BlobFx"],
    ),
    e(
        "celebration-fx",
        "CelebrationFx",
        Group::Effects,
        "A burst of confetti or a show of fireworks over an area.",
        "confetti celebration",
        &["CelebrationFx"],
    ),
    e(
        "count-fx",
        "CountFx",
        Group::Effects,
        "A number that counts to its value.",
        "count up number",
        &["CountFx"],
    ),
    e(
        "countdown-fx",
        "CountdownFx",
        Group::Effects,
        "Days, hours, minutes and seconds to a moment.",
        "countdown timer",
        &["CountdownFx"],
    ),
    e(
        "flip-fx",
        "FlipFx",
        Group::Effects,
        "A card that turns over on a press.",
        "flip card",
        &["FlipFx"],
    ),
    e(
        "glitch-fx",
        "GlitchFx",
        Group::Effects,
        "Content that breaks up now and again.",
        "glitch",
        &["GlitchFx"],
    ),
    e(
        "gradient-fx",
        "GradientFx",
        Group::Effects,
        "Soft bands of colour that drift through each other under film grain.",
        "gradient",
        &["GradientFx"],
    ),
    e(
        "holo-fx",
        "HoloFx",
        Group::Effects,
        "A holographic sheen.",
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
        "A grid of dots that light up in a wave, from the middle out, from an edge or at random.",
        "matrix rain",
        &["MatrixFx"],
    ),
    e(
        "particle-fx",
        "ParticleFx",
        Group::Effects,
        "Particles that drift and twinkle over an area.",
        "particles",
        &["ParticleFx"],
    ),
    e(
        "shine-fx",
        "ShineFx",
        Group::Effects,
        "A line of text with a band of light that sweeps across it now and again.",
        "shine",
        &["ShineFx"],
    ),
    e(
        "tilt-fx",
        "TiltFx",
        Group::Effects,
        "Content that leans toward the pointer in 3D.",
        "tilt 3d card spotlight",
        &["TiltFx", "TiltCard"],
    ),
    e(
        "type-fx",
        "TypeFx",
        Group::Effects,
        "A typewriter.",
        "typewriter",
        &["TypeFx"],
    ),
    e(
        "weather-fx",
        "WeatherFx",
        Group::Effects,
        "Rain, snow, falling leaves or a storm over an area.",
        "rain snow weather",
        &["WeatherFx"],
    ),
    e(
        "shader-backdrop",
        "ShaderBackdrop",
        Group::Effects,
        "A shader preset drawn behind any content: a title, cards or buttons.",
        "shader backdrop",
        &["ShaderBackdrop"],
    ),
    e(
        "border-beam-card",
        "BorderBeamCard",
        Group::Effects,
        "A card with a beam of light along its top edge, an icon, a figure and a hover.",
        "border beam",
        &["BorderBeamCard"],
    ),
    e(
        "animated-beam",
        "AnimatedBeam",
        Group::Effects,
        "Nodes joined to a hub by curved lines along which pulses of light travel.",
        "beam",
        &["AnimatedBeam"],
    ),
    e(
        "interactive-grid",
        "InteractiveGrid",
        Group::Effects,
        "A grid of tiles that light up around the one under the pointer or pressed.",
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
        "A table of contents with nested headings and a bar on the active one.",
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
        "A chat message: avatar, sender, role badge, time, body and a footer for actions.",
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
        "An inbox row: avatar and presence, title, preview, time, unread count and pin.",
        "inbox conversation",
        &["ConversationItem"],
    ),
    e(
        "typing-indicator",
        "TypingIndicator",
        Group::Modules,
        "Three dots that say someone is typing, inline or in a bubble.",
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
        "A card that holds a mascot beside a title, a message and actions.",
        "mascot designer",
        &["MascotPanel"],
    ),
    e(
        "working-indicator",
        "WorkingIndicator",
        Group::Modules,
        "A spinning arc and a fixed or cycling verb while an agent works.",
        "working verbs ai",
        &["WorkingIndicator"],
    ),
    e(
        "voice-visualizer",
        "VoiceVisualizer",
        Group::Modules,
        "A voice state as an orb or bars that follow the audio.",
        "voice audio",
        &["VoiceVisualizer"],
    ),
    e(
        "reaction-bar",
        "ReactionBar",
        Group::Modules,
        "Reaction chips whose counts toggle.",
        "reactions social",
        &["ReactionBar"],
    ),
    e(
        "share-button",
        "ShareButton",
        Group::Modules,
        "A button that shares a link: the system sheet, or a menu of sites.",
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
        "A 3D viewport of one mesh, drawn by the GPU.",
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
        "An asset browser: search, kind filters, a grid or a list, a selection and uploads.",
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
        "A registry of component builders by name plus LaTeX Math rendering inside Markdown.",
        "markdown render mdx latex math equations",
        &["Mdx", "Math"],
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
        "A monospace code editor with line numbers and an interactive multi-cell Notebook.",
        "editor code notebook cells interactive",
        &["CodeEditor", "Notebook"],
    ),
    e(
        "terminal",
        "Terminal",
        Group::Modules,
        "A console with a command history and toned output.",
        "console shell",
        &["Terminal"],
    ),
    e(
        "inspector",
        "Inspector",
        Group::Modules,
        "A property panel: a filter, folding sections, dots on changed rows and resets.",
        "properties",
        &["Inspector"],
    ),
    e(
        "node-graph",
        "NodeGraph",
        Group::Modules,
        "Nodes with sockets, the wires between them, and a selection.",
        "nodes edges",
        &["NodeGraph"],
    ),
    e(
        "schematic",
        "Schematic",
        Group::Modules,
        "A technical drawing in a blueprint frame: parts, lines, callouts and a title block.",
        "process schematic",
        &["Schematic"],
    ),
    e(
        "kanban-board",
        "KanbanBoard",
        Group::Modules,
        "Columns of cards that move along a workflow, plus IssueList and IssueDetail trackers.",
        "kanban columns issues planning sprint tracker",
        &["KanbanBoard", "IssueList", "IssueDetail"],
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
        "API keys: masked secrets, reveal, copy, scopes, revoke and create.",
        "api keys",
        &["ApiKeyManager"],
    ),
    e(
        "model-selector",
        "ModelSelector",
        Group::Modules,
        "A choice of AI models with provider, context window and capability chips.",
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
        "Release notes, newest first, with the version and date of each.",
        "changelog",
        &["ChangelogFeed"],
    ),
    e(
        "wizard",
        "Wizard",
        Group::Modules,
        "A task in steps, with the steps on top, a progress bar, and Back, Next and Finish.",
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
        "Rules to filter by, joined by AND or OR, with rows to add and remove.",
        "query rules",
        &["QueryBuilder"],
    ),
    e(
        "cron-builder",
        "CronBuilder",
        Group::Modules,
        "The five fields of a cron schedule, with presets for the common ones.",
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
        "payment card brand logo visa mastercard amex paypal stripe apple google",
        &["PaymentMethodCard", "BrandMark"],
    ),
    e(
        "team-roster",
        "TeamRoster",
        Group::Modules,
        "Team members with avatars, roles and who is online, filtered by role.",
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
        "Plans side by side with monthly or yearly prices, the saving and the popular plan marked.",
        "pricing tiers",
        &["PricingTable"],
    ),
    e(
        "notification-center",
        "NotificationCenter",
        Group::Modules,
        "Notifications in All and Unread tabs, with a way to mark them read.",
        "notifications inbox",
        &["NotificationCenter"],
    ),
    e(
        "comment-thread",
        "CommentThread",
        Group::Modules,
        "Comments in a thread, with avatars, a resolved mark and reactions.",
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
        "A view to zoom and pan, with zoom buttons over it.",
        "zoom pan",
        &["ZoomPan"],
    ),
    e(
        "waveform",
        "Waveform",
        Group::Modules,
        "The waveform of a recording, to scrub through it.",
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
        "A prototype to review on a desktop or a phone frame, with pins for comments.",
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
        "What the model thought, on one line that opens on its steps; while it thinks, a sheen crosses the title.",
        "reasoning steps",
        &["ReasoningCard"],
    ),
    e(
        "tool-call-card",
        "ToolCallCard",
        Group::Modules,
        "One call of an AI tool: its status, its arguments and its output.",
        "tool call",
        &["ToolCallCard"],
    ),
    e(
        "agent-chat",
        "AgentChat",
        Group::Modules,
        "A coding agent's chat: the transcript streaming in, tool calls as rows that open, the plan, approvals, the turn's status with Stop, and the composer with its pickers and menus.",
        "agent chat transcript tool call approval composer session",
        &["AgentChat"],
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
        "The agents running at once, with the state, progress and tokens of each.",
        "agents fleet",
        &["AgentFleet"],
    ),
    e(
        "autonomy-dial",
        "AutonomyDial",
        Group::Modules,
        "How much an agent may do alone, and what it may do at that level.",
        "autonomy",
        &["AutonomyDial"],
    ),
    e(
        "checkpoint-bar",
        "CheckpointBar",
        Group::Modules,
        "The checkpoints of an agent's run, to go back to one.",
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
        "The MCP tools an agent may call, each with its call and a check to run.",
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
        "A window's title bar, with room for the window buttons on macOS, a subtitle and tools.",
        "titlebar window",
        &["WindowTitlebar"],
    ),
    e(
        "settings-blocks",
        "SettingsBlocks",
        Group::Modules,
        "A settings page.",
        "settings",
        &["SettingsBlocks"],
    ),
    // Blocks
    e(
        "hero-section",
        "HeroSection",
        Group::Blocks,
        "The top of a landing page: a pill, a large title, two actions, a command to copy and figures.",
        "hero landing",
        &["HeroSection"],
    ),
    e(
        "cta-banner",
        "CtaBanner",
        Group::Blocks,
        "A call to action, split or centred, with checkmarks, an optional email field and two buttons.",
        "call to action",
        &["CtaBanner"],
    ),
    e(
        "family-footer",
        "FamilyFooter",
        Group::Blocks,
        "A site footer with the brand, columns of links and the copyright line.",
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
        "A feature tour: pick a feature on the left to see it on a device on the right.",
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
        "Slides as thumbnails beside the one on the stage, with previous and next.",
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
        "Sign in or create an account, with providers, email and password.",
        "sign in auth",
        &["AuthCard"],
    ),
    e(
        "dashboard-block",
        "DashboardBlock",
        Group::Blocks,
        "An analytics dashboard: a header with a time range, four figures, a line chart and a pie chart.",
        "dashboard",
        &["DashboardBlock"],
    ),
    e(
        "onboarding-block",
        "OnboardingBlock",
        Group::Blocks,
        "Setting up a workspace: steps, a role to pick, a name and a button to start.",
        "onboarding",
        &["OnboardingBlock"],
    ),
    e(
        "settings-page-block",
        "SettingsPageBlock",
        Group::Blocks,
        "A settings page with categories on the left and their settings on the right.",
        "settings page",
        &["SettingsPageBlock"],
    ),
    // Engine
    e(
        "engine-layout",
        "Layout",
        Group::Engine,
        "Rows, columns, grow, gap, alignment, absolute placement and a most for a width.",
        "row col grow gap align absolute flex",
        &[],
    ),
    e(
        "engine-text",
        "Text",
        Group::Engine,
        "Wrapping, letter spacing, the serif family, font features and the lines under and through.",
        "typography font wrap serif features underline",
        &[],
    ),
    e(
        "engine-surfaces",
        "Surfaces",
        Group::Engine,
        "Each corner its own radius, shadows, opacity, clipping, gradients, blur and transforms.",
        "radius shadow opacity clip gradient blur blend rotate scale",
        &[],
    ),
    e(
        "engine-motion",
        "Motion",
        Group::Engine,
        "Easing against springs, a dot that breathes, a list item that comes and goes, reduced motion.",
        "easing spring reduced animation path",
        &[],
    ),
    e(
        "engine-scrolling",
        "Scrolling",
        Group::Engine,
        "Nested scrollers, a log that sticks to its end, a strip that goes sideways and says where it is.",
        "nested stick strip log",
        &[],
    ),
    e(
        "engine-long",
        "Long list",
        Group::Engine,
        "Ten thousand rows of which only those in view exist, jumped to at the start, the middle or the end of the view.",
        "virtual list rows ten thousand",
        &[],
    ),
    e(
        "engine-icons",
        "Icon colours and paths",
        Group::Engine,
        "An icon tinted or in the colours of its SVG, and paths with fills, strokes, dashes and joins.",
        "svg vector glyph path",
        &[],
    ),
    e(
        "engine-rich",
        "Rich text",
        Group::Engine,
        "Runs of weight, slant, colour and code, links, clamping, alignment, mixed scripts.",
        "runs span link clamp bidi diacritics",
        &[],
    ),
    e(
        "engine-markdown",
        "Markdown",
        Group::Engine,
        "Headings, lists, quotes, tables, coloured code, images and links, from text, in a few styles.",
        "table code maths diagram mermaid",
        &[],
    ),
    e(
        "engine-streaming",
        "Streaming",
        Group::Engine,
        "A reply that arrives in pieces: only its last block is parsed and shaped again.",
        "reply chat chunk",
        &[],
    ),
    e(
        "engine-selection",
        "Selection",
        Group::Engine,
        "Drag over a conversation, browse with the caret, copy as text or as Markdown.",
        "copy caret browsing",
        &[],
    ),
    e(
        "engine-fields",
        "Caret and marks",
        Group::Engine,
        "The caret and selection read back and set, a limit in graphemes, and marks in the text.",
        "input caret selection read-only limit marks mention",
        &[],
    ),
    e(
        "engine-spelling",
        "Spelling",
        Group::Engine,
        "Wavy dotted lines under misspelled words, checked off the main thread once typing pauses.",
        "spell check dictionary",
        &[],
    ),
    e(
        "engine-files",
        "Files",
        Group::Engine,
        "Panels, pictures and zoom, typed drops, dragging out, links, windows, notifications, secrets, quitting and chrome.",
        "drop drag picture window notification secret quit chrome picker",
        &[],
    ),
    e(
        "engine-shortcuts",
        "Shortcuts",
        Group::Engine,
        "Chords for the whole window, chords of a part that run only while the focus is in it, and click counts.",
        "chord keyboard hotkey double click",
        &[],
    ),
    e(
        "engine-media",
        "Captions and microphone",
        Group::Engine,
        "The caption tracks of a video, and the microphone with a level meter and its permission.",
        "video captions microphone recording",
        &[],
    ),
    e(
        "engine-rtl",
        "Right to left",
        Group::Engine,
        "Arabic and Hebrew: a mirrored layout, paragraphs from their first letter, carets that follow what is seen, the language of a window (its words from catalogs, its digits, dates and lists) can swap.",
        "arabic hebrew bidi mirror language locale",
        &[],
    ),
    e(
        "engine-accessibility",
        "Accessibility",
        Group::Engine,
        "What a screen reader gets from controls, text, live messages and a long list.",
        "screen reader live region",
        &[],
    ),
    e(
        "engine-settings",
        "System settings",
        Group::Engine,
        "What the person set in the system: the accent, more contrast, less transparency, larger text, wide colour.",
        "accent contrast transparency text size wide colour",
        &[],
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
        let lib = include_str!("../../kit/src/lib.rs");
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
        used_types(include_str!("../../kit/src/effects/mod.rs"), &mut out);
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
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../kit/src"),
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
        // Plain names for what the kit merged into another component.
        for (alias, id) in [
            ("StatTile", "stat-card"),
            ("RadialGauge", "gauge"),
            ("MasonryGrid", "grid"),
            ("DataTable", "table"),
            ("PasswordInput", "input"),
            ("Swiper", "carousel"),
            ("UserMenu", "user"),
            ("DateRangeInput", "date-range-picker"),
            ("AutoScroll", "scroller"),
            ("KeyTip", "tooltip"),
            ("CursorCard", "hover-card"),
        ] {
            assert!(ids(alias).contains(&id), "{alias} does not find {id}");
        }
        assert_eq!(ids("").len(), ENTRIES.len());
        assert!(ids("zzqqxx").is_empty());
    }
}
