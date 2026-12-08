//! The kit's gallery: a page for each group of parts, built from theme tokens, with its own
//! sidebar.
//!
//! ```text
//! cargo run -p weft-kit --bin kit-gallery                                     # a window
//! cargo run -p weft-kit --bin kit-gallery -- --snap out.png --size 1100x900 [--dark]
//! cargo run -p weft-kit --bin kit-gallery -- --script kit/scripts/controls.weft
//! ```

#![forbid(unsafe_code)]

mod pages;

use std::collections::BTreeSet;

use weft::motion::{Motion, Transition};
use weft::{
    Act, Align, Args, Builtin, Color, ColorExt, CornerStyle, Cursor, Cx, Density, El, Justify, Key,
    KeyEvent, Point, Role, Scheme, Theme, col, row, text,
};
use weft_kit::{
    Alarm, AlarmFilter, AlignPos, ApiKeyEntry, AuthMode, AutonomyLevel, BillingCycle, CanvasBox,
    Check, ColorInputModel, ComboModel, CommandModel, CommentEntry, ComposerModel,
    ContextAttachment, ContextMenuModel, CoworkerTask, CubicBezier, Currency, DatePickerModel,
    DateRange, DateRangeModel, DateTimeValue, DateValue, DirectoryItem, DownloadState, Edge,
    EmojiCategory, FindBarModel, FxClock, GradientStop, HandoffStatus, HealthCheck, HealthState,
    HoverModel, Hsv, InlineEditModel, InputOtpModel, IslandState, KanbanCard, KanbanColumn,
    KnobModel, LedgerEntry, LedgerStatus, LineSelection, LogLevel, MediaKind, MediaViewMode,
    MenubarModel, MultiSelectModel, NotifFilter, NotificationItem, NumberFieldModel, NumberModel,
    PeerCursorData, PlanLine, PlanMark, PopoverFormState, QueryCombinator, QueryRule,
    RangeSliderModel, ReactionItem, RichFormat, SectionKind, SettingsTab, ShaderPreset,
    ShortcutChord, ShortcutRecorderModel, SidebarModel, SignatureModel, SliderModel, SplitModel,
    StackAlert, StackFrame, Swatch, SwatchPicker, TabsModel, TeamRole, TerminalLine, TerminalModel,
    TestCaseEntry, TestCaseStatus, TimeValue, Toast, Toasts, TokenGroup, TokenVariable, Tone,
    ToolStatus, TooltipModel, TransferModel, UploadFile, ViewportPreset, VoiceState, ZoomPanModel,
};

/// One page of the gallery.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Page {
    Foundations,
    Actions,
    Controls,
    Inputs,
    Display,
    Feedback,
    Shell,
    Studio,
    Blocks,
    ControlsExt,
    Workspace,
    Pro,
    Patterns,
    Systems,
    DevTools,
    Creative,
    AiSpatial,
    DataViz,
    Enterprise,
    AppPatterns,
    DesktopPro,
    Templates,
    ShowcaseBlocks,
    Kinetic,
    Shaders,
    Tactile,
    AgentStudio,
    TelemetryDeck,
    TokensSuite,
    AiOps,
    MotionKit,
    CommerceNav,
    Chat,
    Media,
    Data,
    DataChat,
    StudioMedia,
    OpsAlarms,
}

impl Page {
    /// Strict 5-layer gallery groups (`Foundations < Components & Effects < Controls & DataViz
    /// < Modules < Blocks`).
    pub(crate) const GROUPS: [(&'static str, &'static [Page]); 5] = [
        ("Foundations", &[Page::Foundations, Page::TokensSuite]),
        (
            "Components & Effects",
            &[
                Page::Actions,
                Page::Display,
                Page::Feedback,
                Page::Shell,
                Page::ControlsExt,
                Page::Shaders,
                Page::Tactile,
                Page::Kinetic,
                Page::MotionKit,
            ],
        ),
        (
            "Controls & DataViz",
            &[
                Page::Controls,
                Page::Inputs,
                Page::Studio,
                Page::Data,
                Page::DataViz,
                Page::DataChat,
                Page::TelemetryDeck,
                Page::OpsAlarms,
            ],
        ),
        (
            "Modules",
            &[
                Page::Chat,
                Page::AiSpatial,
                Page::AgentStudio,
                Page::AiOps,
                Page::Workspace,
                Page::Pro,
                Page::DevTools,
                Page::Creative,
                Page::StudioMedia,
                Page::Media,
                Page::Systems,
                Page::Patterns,
                Page::Enterprise,
                Page::AppPatterns,
                Page::DesktopPro,
                Page::CommerceNav,
            ],
        ),
        (
            "Blocks",
            &[Page::Blocks, Page::Templates, Page::ShowcaseBlocks],
        ),
    ];

    pub(crate) const ALL: [Page; 38] = [
        Page::Foundations,
        Page::TokensSuite,
        Page::Actions,
        Page::Display,
        Page::Feedback,
        Page::Shell,
        Page::ControlsExt,
        Page::Shaders,
        Page::Tactile,
        Page::Kinetic,
        Page::MotionKit,
        Page::Controls,
        Page::Inputs,
        Page::Studio,
        Page::Data,
        Page::DataViz,
        Page::DataChat,
        Page::TelemetryDeck,
        Page::OpsAlarms,
        Page::Chat,
        Page::AiSpatial,
        Page::AgentStudio,
        Page::AiOps,
        Page::Workspace,
        Page::Pro,
        Page::DevTools,
        Page::Creative,
        Page::StudioMedia,
        Page::Media,
        Page::Systems,
        Page::Patterns,
        Page::Enterprise,
        Page::AppPatterns,
        Page::DesktopPro,
        Page::CommerceNav,
        Page::Blocks,
        Page::Templates,
        Page::ShowcaseBlocks,
    ];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Page::Foundations => "Foundations",
            Page::Actions => "Buttons and menus",
            Page::Controls => "Form controls",
            Page::Inputs => "Pickers and inputs",
            Page::Display => "Display",
            Page::Feedback => "Feedback",
            Page::Shell => "Containers and shell",
            Page::Studio => "Charts and code",
            Page::Blocks => "Blocks and patterns",
            Page::ControlsExt => "Controls & icons",
            Page::Workspace => "Workspace & viz",
            Page::Pro => "Editor & pro",
            Page::Patterns => "Patterns & ops",
            Page::Systems => "Systems & studio",
            Page::DevTools => "DevTools & data",
            Page::Creative => "Creative studio",
            Page::AiSpatial => "AI & spatial",
            Page::DataViz => "DataViz & analytics",
            Page::Enterprise => "Enterprise & audio",
            Page::AppPatterns => "App patterns",
            Page::DesktopPro => "Desktop Pro",
            Page::Templates => "Pages & heroes",
            Page::ShowcaseBlocks => "Showcase & CTA",
            Page::Kinetic => "Kinetic & Agents",
            Page::Shaders => "Shaders",
            Page::Tactile => "Tactile controls",
            Page::AgentStudio => "Agent Review & GenUI",
            Page::TelemetryDeck => "Telemetry & sections",
            Page::TokensSuite => "Design systems",
            Page::AiOps => "AI Ops & Eval",
            Page::MotionKit => "Motion & Primitives",
            Page::CommerceNav => "Navigation & Billing",
            Page::Chat => "Chat",
            Page::Media => "Video and sound",
            Page::Data => "Data",
            Page::DataChat => "Data & chat",
            Page::StudioMedia => "Studio & media",
            Page::OpsAlarms => "Ops & alarms",
        }
    }

    /// What scripts call the page: `nav-<id>` is its entry in the sidebar and `page-<id>` its
    /// content.
    pub(crate) fn id(self) -> &'static str {
        match self {
            Page::Foundations => "foundations",
            Page::Actions => "actions",
            Page::Controls => "controls",
            Page::Inputs => "inputs",
            Page::Display => "display",
            Page::Feedback => "feedback",
            Page::Shell => "shell",
            Page::Studio => "studio",
            Page::Blocks => "blocks",
            Page::ControlsExt => "controls_ext",
            Page::Workspace => "workspace",
            Page::Pro => "pro",
            Page::Patterns => "patterns",
            Page::Systems => "systems",
            Page::DevTools => "devtools",
            Page::Creative => "creative",
            Page::AiSpatial => "ai",
            Page::DataViz => "dataviz",
            Page::Enterprise => "enterprise",
            Page::AppPatterns => "app_patterns",
            Page::DesktopPro => "desktop_pro",
            Page::Templates => "templates",
            Page::ShowcaseBlocks => "showcase_blocks",
            Page::Kinetic => "kinetic",
            Page::Shaders => "shaders",
            Page::Tactile => "tactile",
            Page::AgentStudio => "agent_studio",
            Page::TelemetryDeck => "telemetry_deck",
            Page::TokensSuite => "tokens_suite",
            Page::AiOps => "ai_ops",
            Page::MotionKit => "motion_kit",
            Page::CommerceNav => "commerce_nav",
            Page::Chat => "chat",
            Page::Media => "media",
            Page::Data => "data",
            Page::DataChat => "data_chat",
            Page::StudioMedia => "studio_media",
            Page::OpsAlarms => "ops_alarms",
        }
    }

    pub(crate) fn blurb(self) -> &'static str {
        match self {
            Page::Foundations => {
                "Layer 1 design-system foundations: color and surface tokens, spacing and density scale, corner radii, typography ramp, built-in vector icons, and canonical disclosure motion."
            }
            Page::Actions => {
                "Buttons in four looks and three sizes, a menu with icons, badges, checks and a submenu, a popover, a grouped select, tabs that close, pin and overflow, and a page with a toolbar."
            }
            Page::Controls => {
                "Checkbox, radio, switch, segmented control, slider, stepper, a labelled field and a combobox."
            }
            Page::Inputs => {
                "Dual-thumb range slider, HSV color picker, Gregorian calendar and date picker, segmented time and date-time fields, and a live shortcut recorder."
            }
            Page::Display => {
                "Progress rings, loaders, skeletons, rolling odometer text, dividers, keybinds, tooltips, collapsible sections, accordion, styled list, scrollbar and window titlebar."
            }
            Page::Feedback => {
                "Progress, spinner, badge, avatar, banner, empty state, and toasts that queue and wait."
            }
            Page::Shell => {
                "Card, tabs, toolbar, breadcrumb, shortcut hints, split view, sidebar, dialog, sheet and hover card."
            }
            Page::Studio => {
                "Vector bar and line charts, syntax-highlighted code editor, drag-and-keyboard sortable list, and a zoomable pan canvas."
            }
            Page::Blocks => {
                "Command palette, alert dialog, bottom drawer, OTP input, input groups, textarea, toggles, button groups, pagination, carousel, steps, KPI stat cards, and rating."
            }
            Page::ControlsExt => {
                "TextInput, drag-to-scrub NumberField, segmented DateField, RadioCards, Radar, Meter, Link, ContextMenu, rich Tooltip, SearchBar, and the full searchable 72-icon built-in vector catalog."
            }
            Page::Workspace => {
                "Desktop Menubar, StatusBar, searchable MultiSelect, FilterBar, FileDropzone, DescriptionList, GPU DonutChart, contribution Heatmap, PasswordStrength, and Spoiler."
            }
            Page::Pro => {
                "Editor FindBar (Find & Replace), CodeView with LineNumberGutter & LineSelection, HEX/RGB/HSL ColorInput, TreeTable, tri-state CheckTree, Inspector, Dock, and TabGroups."
            }
            Page::Patterns => {
                "GPU Gauge & Sparkline telemetry, live StatusDot, copyable CLI Snippet, bulk ActionBar, inline Popconfirm, Gregorian DateRangePicker, dual-pane Transfer, and structured ResultView."
            }
            Page::Systems => {
                "Tracker, DeltaBar & CategoryBar telemetry, ColorWheel, AlignmentMatrix, Persona & TeachingBubble, workflow badges, HotkeySheet, and interactive Terminal."
            }
            Page::DevTools => {
                "TraceWaterfall, collapsible JsonViewer, filterable LogViewer, KanbanBoard, and ContextualSaveBar."
            }
            Page::Creative => {
                "Cubic-Bézier CurveEditor, multi-stop GradientEditor color ramp, directional AngleSlider, and freehand vector SignaturePad."
            }
            Page::AiSpatial => {
                "Agentic ReasoningCard, ToolCallCard & SourceCitation, PromptGrid, audio Waveform scrubber, CompareSlider, GanttChart roadmap, and GPU NodeGraph."
            }
            Page::DataViz => {
                "Multi-series GPU RadarChart, conversion FunnelChart, financial OHLC CandlestickChart, StackedBarChart, and monthly CalendarSchedule."
            }
            Page::Enterprise => {
                "Visual QueryBuilder, CronBuilder, multi-step Wizard, CurrencyInput, WYSIWYG RichTextToolbar, 5-band Equalizer, and tactile PinPad."
            }
            Page::AppPatterns => {
                "NotificationCenter inbox, CommentThread with ReactionBar, SaaS PricingTable, NavigationRail, AnchorToc, CountdownFx, and expandable SpeedDial."
            }
            Page::DesktopPro => {
                "Desktop workspace patterns: WorkspaceSwitcher, ModelSelector, ApiKeyManager, UsageMeter, ActivityBar, FloatingToolbar, ChangelogFeed, and BentoGrid."
            }
            Page::Templates => {
                "Composed full-page blocks and heroes: HeroSection, DashboardBlock, AuthCard, OnboardingBlock, AiWorkspaceBlock, and SettingsPageBlock."
            }
            Page::ShowcaseBlocks => {
                "Curated conversion & editorial blocks: CtaBanner, LogoCloud, SplitShowcase, ResourceDirectory, SlideDeckPreview, TestimonialGrid, FaqAccordion, and FooterBlock."
            }
            Page::Kinetic => {
                "Kinetic, motion-first & agent visualization UI: DynamicIsland, AnimatedBeam, AgentFleet, CostWaterfall, GuardrailFunnel, BorderBeamCard, MorphingTabs, and InteractiveGrid."
            }
            Page::Shaders => {
                "GPU procedural shaders: Borealis, Silk Mesh, Mercury, Sunset Glass, Contour, Iris Orb, Bayer Drift, and Ember Bloom with hardware backdrop blur."
            }
            Page::Tactile => {
                "Tactile micro-interactions: BloomMenu, CardFolder, WheelPicker, WaveSlider, DownloadButton, HoldToConfirm, RankingChart, and MicroActionBar."
            }
            Page::AgentStudio => {
                "Visual coding-agent plan review (PlanAnnotator), streaming generative UI renderer (GenUiRenderer), local desktop CoworkerQueue, and interactive PrototypePinStage."
            }
            Page::TelemetryDeck => {
                "Interactive telemetry widgets and responsive section previews: PetalChart, RotationRuler, ApiHealthMonitor, TokenUsageChart, NotificationStack, and SectionPreview."
            }
            Page::TokensSuite => {
                "Multi-system design tokens and enterprise dashboard widgets: DesignSystemGallery, TokenParityTable, BudgetAllocationBar, TransactionLedger, and McpCatalogCard."
            }
            Page::AiOps => {
                "AI operations and evaluation primitives: ContextMeter, CheckpointBar, AutonomyDial, AgentHandoffCard, TestResultsPanel, and InlineCitationCard."
            }
            Page::MotionKit => {
                "Motion-first interactive primitives: CodeTabs, ExpandableToolbar, PopoverForm, CardStack, OrbitDiagram, and DrilldownPanel."
            }
            Page::CommerceNav => {
                "Navigation, onboarding, and billing patterns: NavigationMenu, Questionnaire, FeatureMatrix, PaymentMethodCard, TeamRoster, and MarqueeStrip."
            }
            Page::Media => {
                "The controls of a video, with the keys of a player and a full-window button, and the level meter of a recording."
            }
            Page::Data => {
                "A table of a hundred thousand rows, a tree that loads a branch when it is opened, a tree of files, and a diff with comments."
            }
            Page::Chat => {
                "A long conversation with find (Cmd+F), messages that end with their time, and a composer with suggestions for @ and /."
            }
            Page::DataChat => {
                "DataViz, WCAG forms, and Chat/AI status: Treemap, LineBarChart, DivergingBars, FormErrorSummary, EmojiPicker, ChatMessage, ConversationItem, TypingIndicator, WorkingIndicator, and VoiceVisualizer."
            }
            Page::StudioMedia => {
                "Studio, Media, and Collab: TransformHandles, SnapGuides, multi-track Scrubber, PhotoViewer lightbox, PeerCursorStage, OgCard, and MediaLibrary."
            }
            Page::OpsAlarms => {
                "ISA-18.2 Ops Telemetry & Two-Click Confirm: color-independent AlarmMark, fixed-order Annunciator, AlarmList operator console, and inline ConfirmButton."
            }
        }
    }
}

/// Theme preset selectable live from the gallery sidebar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DesignPreset {
    Zinc,
    Penta,
    Classic,
}

/// Penta-inspired accent override presets (`default` keeps the design preset's native accent).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AccentPreset {
    Native,
    Cyan,
    Cobalt,
    Emerald,
    Amber,
    Rose,
}

impl AccentPreset {
    fn id(self) -> &'static str {
        match self {
            AccentPreset::Native => "native",
            AccentPreset::Cyan => "cyan",
            AccentPreset::Cobalt => "cobalt",
            AccentPreset::Emerald => "emerald",
            AccentPreset::Amber => "amber",
            AccentPreset::Rose => "rose",
        }
    }

    fn from_id(id: &str) -> AccentPreset {
        match id {
            "cyan" => AccentPreset::Cyan,
            "cobalt" => AccentPreset::Cobalt,
            "emerald" => AccentPreset::Emerald,
            "amber" => AccentPreset::Amber,
            "rose" => AccentPreset::Rose,
            _ => AccentPreset::Native,
        }
    }

    fn color(self, scheme: Scheme) -> Option<Color> {
        let dark = scheme.is_dark();
        match self {
            AccentPreset::Native => None,
            AccentPreset::Cyan => Some(Color::hex(if dark { 0x1BA6E0 } else { 0x0E85B8 })),
            AccentPreset::Cobalt => Some(Color::hex(if dark { 0x4F8DF7 } else { 0x2563EB })),
            AccentPreset::Emerald => Some(Color::hex(if dark { 0x34C174 } else { 0x15803D })),
            AccentPreset::Amber => Some(Color::hex(if dark { 0xE8A33D } else { 0xB45309 })),
            AccentPreset::Rose => Some(Color::hex(if dark { 0xF06285 } else { 0xBE123C })),
        }
    }
}

/// What the pages keep.
pub(crate) struct Kit {
    pub page: Page,
    pub design: DesignPreset,
    pub accent: AccentPreset,
    pub corners: CornerStyle,
    pub density: Density,
    pub foundations_disclosure_open: bool,
    pub callout_open: bool,
    // Actions
    pub acted: String,
    pub loading: bool,
    pub saves: u32,
    pub menu_open: bool,
    pub lines: bool,
    pub wrap: bool,
    pub popover: bool,
    pub split_open: bool,
    pub split_mode: &'static str,
    pub region: Option<usize>,
    pub region_open: bool,
    pub files: Vec<(String, String, bool)>,
    pub file: usize,
    pub file_tabs: TabsModel,
    // Controls
    pub all: [bool; 3],
    pub plan: Option<usize>,
    pub view: Option<usize>,
    pub notify: bool,
    pub volume: SliderModel,
    pub quantity: NumberModel,
    pub name: String,
    pub fruit: ComboModel,
    // Feedback
    pub progress: f64,
    pub toasts: Toasts,
    pub banner: bool,
    pub undone: u32,
    // Shell
    pub tab: usize,
    pub tabs: Vec<String>,
    pub dialog: bool,
    pub sheet: Option<Edge>,
    pub split: SplitModel,
    pub rail: SidebarModel,
    pub open_row: Option<String>,
    pub rows: Vec<(String, String)>,
    pub hover: HoverModel,
    pub path: Vec<String>,
    pub bold: bool,
    pub card_presses: u32,
    pub last: String,
    // Chat
    pub chat: Vec<pages::Msg>,
    pub find_open: bool,
    pub find_query: String,
    pub find_status: Option<weft::FindStatus>,
    pub composer: ComposerModel,
    pub sent_files: usize,
    // Media
    pub clip: weft::Video,
    pub media: weft_kit::MediaModel,
    pub media_note: String,
    pub mic_note: String,
    // Data
    pub data: pages::DataState,
    // Pickers & inputs
    pub price_range: RangeSliderModel,
    pub picked_color: Hsv,
    pub release_date: DatePickerModel,
    pub cal_year: i32,
    pub cal_month: u8,
    pub meeting_time: TimeValue,
    pub scheduled_at: DateTimeValue,
    pub recorded_key: ShortcutRecorderModel,
    // Display & disclosure
    pub roll_count: u32,
    pub tip_model: TooltipModel,
    pub col_open: bool,
    pub acc_open: Vec<String>,
    pub list_sel: usize,
    // Studio
    pub sort_items: Vec<(String, String, Tone)>,
    pub zoom_canvas: ZoomPanModel,
    // Blocks & patterns
    pub cmd: CommandModel,
    pub cmd_last: String,
    pub otp: InputOtpModel,
    pub domain: String,
    pub url_copied: bool,
    pub bio: String,
    pub pinned: bool,
    pub toggles: Vec<String>,
    pub alert_open: bool,
    pub drawer_open: bool,
    pub overlay_note: String,
    pub page_num: usize,
    pub slide_idx: usize,
    pub rating: u8,
    // Controls & icons
    pub ext_user: String,
    pub ext_secret: String,
    pub ext_secret_shown: bool,
    pub ext_token_copied: bool,
    pub ext_width: f64,
    pub ext_width_model: NumberFieldModel,
    pub ext_opacity: f64,
    pub ext_opacity_model: NumberFieldModel,
    pub ext_date: DateValue,
    pub ext_tier: usize,
    pub ext_ctx: ContextMenuModel,
    pub ext_ctx_note: String,
    pub ext_tip: TooltipModel,
    pub ext_icon_query: String,
    pub ext_icon_case: bool,
    pub ext_icon_idx: usize,
    pub ext_gain: f64,
    pub ext_gain_model: KnobModel,
    pub ext_cutoff: f64,
    pub ext_cutoff_model: KnobModel,
    pub ext_mix: f64,
    pub ext_mix_model: KnobModel,
    pub ext_rich_seg: usize,
    pub ext_sw_sizes: [bool; 3],
    pub ext_tags: Vec<String>,
    pub ext_tag_draft: String,
    // Workspace & viz
    pub ws_menubar: MenubarModel,
    pub ws_note: String,
    pub ws_multi: MultiSelectModel,
    pub ws_targets: Vec<String>,
    pub ws_f_status: Vec<String>,
    pub ws_f_prio: Vec<String>,
    pub ws_f_owner: Vec<String>,
    pub ws_password: String,
    pub ws_spoiler: bool,
    pub ws_uploads: Vec<UploadFile>,
    // Editor & pro
    pub pro_active_tab: String,
    pub pro_grp_collapsed: [bool; 2],
    pub pro_find: FindBarModel,
    pub pro_note: String,
    pub pro_line_sel: LineSelection,
    pub pro_code_copied: bool,
    pub pro_tt_expanded: Vec<String>,
    pub pro_ct_expanded: Vec<String>,
    pub pro_ct_checked: BTreeSet<String>,
    pub pro_insp_filter: String,
    pub pro_insp_open: [bool; 2],
    pub pro_insp_radius: f64,
    pub pro_insp_r_model: NumberFieldModel,
    pub pro_insp_blur: bool,
    pub pro_color: Hsv,
    pub pro_color_model: ColorInputModel,
    pub pro_dock_active: usize,
    pub pro_doc_title: String,
    pub pro_title_edit: InlineEditModel,
    // Patterns & ops
    pub pat_snip_copied: bool,
    pub pat_note: String,
    pub pat_selected: Vec<usize>,
    pub pat_popconfirm: bool,
    pub pat_range: DateRange,
    pub pat_range_model: DateRangeModel,
    pub pat_transfer: TransferModel,
    pub pat_transfer_target: Vec<String>,
    // Systems & studio
    pub sys_hue: f32,
    pub sys_align: AlignPos,
    pub sys_tour_step: usize,
    pub sys_hotkey_query: String,
    pub sys_term: TerminalModel,
    pub sys_note: String,
    // DevTools & data
    pub dev_trace_sel: Option<String>,
    pub dev_json_open: BTreeSet<String>,
    pub dev_log_level: Option<LogLevel>,
    pub dev_log_query: String,
    pub dev_kanban: Vec<KanbanColumn>,
    pub dev_dirty: bool,
    pub dev_note: String,
    // Creative studio
    pub cre_curve: CubicBezier,
    pub cre_grad: Vec<GradientStop>,
    pub cre_grad_sel: usize,
    pub cre_angle: f32,
    pub cre_light_angle: f32,
    pub cre_sig: SignatureModel,
    pub cre_note: String,
    // AI & spatial
    pub ai_reason_open: bool,
    pub ai_tool_status: ToolStatus,
    pub ai_wave_pos: f32,
    pub ai_wave_playing: bool,
    pub ai_compare: f32,
    pub ai_gantt_sel: Option<String>,
    pub ai_node_sel: Option<String>,
    pub ai_note: String,
    // Interactive chart hover state
    pub bar_hover: Option<usize>,
    pub line_hover: Option<usize>,
    pub donut_hover: Option<usize>,
    pub spark_hover: [Option<usize>; 3],
    // DataViz & analytics
    pub dv_radar_axis: Option<usize>,
    pub dv_candle_hover: Option<usize>,
    pub dv_stacked_hover: Option<usize>,
    pub dv_cal_day: u8,
    pub dv_slope_sel: Option<String>,
    pub dv_wf_sel: Option<String>,
    pub dv_org_sel: Option<String>,
    pub dv_org_collapsed: Vec<String>,
    pub dv_geo_sel: Option<String>,
    pub dv_note: String,
    // Enterprise & audio
    pub ent_combinator: QueryCombinator,
    pub ent_rules: Vec<QueryRule>,
    pub ent_cron: String,
    pub ent_wiz_step: usize,
    pub ent_currency: Currency,
    pub ent_amount: String,
    pub ent_rich: RichFormat,
    pub ent_eq: [f32; 5],
    pub ent_pin: String,
    pub ent_note: String,
    // App patterns & social
    pub app_notifs: Vec<NotificationItem>,
    pub app_notif_filter: NotifFilter,
    pub app_comments: Vec<CommentEntry>,
    pub app_reactions: Vec<ReactionItem>,
    pub app_thread_resolved: bool,
    pub app_reply_draft: String,
    pub app_billing: BillingCycle,
    pub app_plan: String,
    pub app_rail_active: String,
    pub app_toc_active: String,
    pub app_fab_open: bool,
    pub app_note: String,
    // Desktop Pro
    pub dp_ws_active: String,
    pub dp_ws_open: bool,
    pub dp_model: String,
    pub dp_keys: Vec<ApiKeyEntry>,
    pub dp_copied_key: Option<String>,
    pub dp_activity: String,
    pub dp_ft_flags: [bool; 3],
    pub dp_note: String,
    // Pages & heroes templates
    pub tpl_hero_copied: bool,
    pub tpl_dash_range: usize,
    pub tpl_auth_mode: AuthMode,
    pub tpl_auth_email: String,
    pub tpl_auth_pass: String,
    pub tpl_auth_show_pass: bool,
    pub tpl_onb_ws: String,
    pub tpl_onb_role: String,
    pub tpl_ai_rail: String,
    pub tpl_ai_thread: usize,
    pub tpl_ai_reason_open: bool,
    pub tpl_ai_draft: String,
    pub tpl_set_tab: SettingsTab,
    pub tpl_set_flags: [bool; 3],
    pub tpl_note: String,
    // Showcase & CTA blocks
    pub sc_cta_email: String,
    pub sc_tour_step: usize,
    pub sc_dir_cat: String,
    pub sc_dir_items: Vec<DirectoryItem>,
    pub sc_slide: usize,
    pub sc_faq_open: Option<String>,
    pub sc_note: String,
    // Kinetic & Agents
    pub kin_island: IslandState,
    pub kin_agent: Option<String>,
    pub kin_tab: usize,
    pub kin_grid_cell: Option<usize>,
    pub kin_note: String,
    // Shaders studio
    pub sh_preset: ShaderPreset,
    pub sh_phase: f32,
    pub sh_intensity: f32,
    pub sh_frost: bool,
    pub sh_playing: bool,
    pub sh_copied: bool,
    pub sh_note: String,
    // Tactile controls
    pub be_bloom_open: bool,
    pub be_folder_open: bool,
    pub be_wheel_idx: usize,
    pub be_wave_val: f32,
    pub be_dl_state: DownloadState,
    pub be_hold_prog: f32,
    pub be_likes: u32,
    pub be_liked: bool,
    pub be_saved: bool,
    pub be_shared: bool,
    pub be_note: String,
    // Agent Review & GenUI
    pub as_plan_lines: Vec<PlanLine>,
    pub as_genui_preset: usize,
    pub as_cowork_tasks: Vec<CoworkerTask>,
    pub as_proto_mobile: bool,
    pub as_proto_pin: u8,
    pub as_note: String,
    // Telemetry & sections
    pub ov_petal: Option<usize>,
    pub ov_rotation: f32,
    pub ov_checks: Vec<HealthCheck>,
    pub ov_check_idx: Option<usize>,
    pub ov_incident: bool,
    pub ov_model_mask: Vec<bool>,
    pub ov_token_day: usize,
    pub ov_alerts: Vec<StackAlert>,
    pub ov_stack_open: bool,
    pub ov_section: SectionKind,
    pub ov_viewport: ViewportPreset,
    pub ov_chapter: usize,
    pub ov_note: String,
    // Design systems
    pub in_sys_idx: usize,
    pub in_tokens: Vec<TokenVariable>,
    pub in_token_filter: Option<TokenGroup>,
    pub in_budget_cat: Option<usize>,
    pub in_ledger: Vec<LedgerEntry>,
    pub in_ledger_filter: Option<LedgerStatus>,
    pub in_ledger_sel: Option<String>,
    pub in_mcp_idx: usize,
    pub in_mcp_verified: bool,
    pub in_note: String,
    // AI Ops & Eval
    pub ao_attachments: Vec<ContextAttachment>,
    pub ao_checkpoint: String,
    pub ao_autonomy: AutonomyLevel,
    pub ao_handoff: HandoffStatus,
    pub ao_tests: Vec<TestCaseEntry>,
    pub ao_test_filter: Option<TestCaseStatus>,
    pub ao_test_expanded: Option<String>,
    pub ao_cite_idx: usize,
    pub ao_note: String,
    // Motion & Primitives
    pub mk_code_tab: usize,
    pub mk_code_copied: bool,
    pub mk_toolbar_open: Option<usize>,
    pub mk_form_state: PopoverFormState,
    pub mk_form_option: String,
    pub mk_stack_idx: usize,
    pub mk_orbit_idx: usize,
    pub mk_drilldown_view: String,
    pub mk_type_clock: FxClock,
    pub mk_letter_clock: FxClock,
    pub mk_text_trigger: u64,
    pub mk_scroll_ratio: f32,
    pub mk_note: String,
    // Navigation & Billing
    pub cn_nav_open: Option<usize>,
    pub cn_quiz_step: usize,
    pub cn_quiz_done: bool,
    pub cn_quiz_answers: Vec<Vec<usize>>,
    pub cn_pay_default: String,
    pub cn_pay_adding: bool,
    pub cn_matrix_tier: usize,
    pub cn_roster_filter: Option<TeamRole>,
    pub cn_roster_sel: Option<String>,
    pub cn_marquee_offset: usize,
    pub cn_note: String,
    // Data & chat
    pub oc_treemap_sel: Option<String>,
    pub oc_linebar_idx: Option<usize>,
    pub oc_div_sel: Option<String>,
    pub oc_email: String,
    pub oc_budget: String,
    pub oc_emoji_cat: EmojiCategory,
    pub oc_emoji_query: String,
    pub oc_emoji_sel: Option<String>,
    pub oc_conv_id: String,
    pub oc_typing_active: bool,
    pub oc_working_active: bool,
    pub oc_voice_state: VoiceState,
    pub oc_note: String,
    // Studio & media
    pub os_box: CanvasBox,
    pub os_playhead_ms: f64,
    pub os_scrubber_zoom: f32,
    pub os_scrubber_playing: bool,
    pub os_scrubber_block: Option<String>,
    pub os_peers: Vec<PeerCursorData>,
    pub os_peer_sel: Option<String>,
    pub os_og_loading: bool,
    pub os_photo_idx: usize,
    pub os_photo_zoom: f32,
    pub os_photo_open: bool,
    pub os_media_query: String,
    pub os_media_kind: Option<MediaKind>,
    pub os_media_view: MediaViewMode,
    pub os_media_selected: BTreeSet<String>,
    pub os_note: String,
    // Ops & alarms
    pub oo_alarms: Vec<Alarm>,
    pub oo_filter: AlarmFilter,
    pub oo_arm_cluster: bool,
    pub oo_arm_cache: bool,
    pub oo_arm_drain: bool,
    pub oo_note: String,
}

impl Kit {
    fn new() -> Kit {
        let mut toasts = Toasts::new(3);
        // The gallery starts with none: scripts push the ones they want.
        toasts.clear();
        Kit {
            page: Page::Controls,
            design: DesignPreset::Zinc,
            accent: AccentPreset::Native,
            corners: CornerStyle::Round,
            density: Density::Default,
            foundations_disclosure_open: false,
            callout_open: true,
            acted: String::new(),
            loading: false,
            saves: 0,
            menu_open: false,
            lines: true,
            wrap: false,
            popover: false,
            split_open: false,
            split_mode: "Merge PR",
            region: None,
            region_open: false,
            files: pages::files(),
            file: 2,
            file_tabs: TabsModel::new(),
            all: [true, false, false],
            plan: Some(1),
            view: Some(0),
            notify: true,
            volume: SliderModel::new(40.0),
            quantity: NumberModel::new(2.0),
            name: String::new(),
            fruit: ComboModel::new(""),
            progress: 0.62,
            toasts,
            banner: true,
            undone: 0,
            tab: 0,
            tabs: ["Overview", "Activity", "Settings"]
                .map(String::from)
                .to_vec(),
            dialog: false,
            sheet: None,
            split: SplitModel::new(180.0).range(80.0, 360.0),
            rail: SidebarModel::new(),
            open_row: Some("inbox".into()),
            rows: [
                ("inbox", "Inbox"),
                ("drafts", "Drafts"),
                ("sent", "Sent"),
                ("archive", "Archive"),
            ]
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .to_vec(),
            hover: HoverModel::new(),
            path: ["Home", "Projects", "Weft"].map(String::from).to_vec(),
            bold: false,
            card_presses: 0,
            last: String::new(),
            chat: pages::conversation(),
            find_open: false,
            find_query: String::new(),
            find_status: None,
            composer: ComposerModel::new(),
            sent_files: 0,
            // The clip the core gallery bundles, found beside the sources when they are there.
            clip: weft::Video::from_file(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../gallery/assets/sample.mp4"
            ))
            .looping(true),
            media: weft_kit::MediaModel::new(),
            media_note: "Nothing pressed yet".into(),
            mic_note: "Nothing recorded yet".into(),
            data: pages::DataState::new(),
            price_range: RangeSliderModel::new(20.0, 75.0),
            picked_color: Hsv::from_color(weft::Color::rgba8(59, 130, 246, 255)),
            release_date: DatePickerModel::new(DateValue::new(2026, 12, 4)),
            cal_year: 2026,
            cal_month: 12,
            meeting_time: TimeValue::new(14, 30, 0),
            scheduled_at: DateTimeValue::new(
                DateValue::new(2026, 12, 4),
                TimeValue::new(14, 30, 0),
            ),
            recorded_key: ShortcutRecorderModel::new(Some(ShortcutChord::new(
                weft::Mods {
                    cmd: true,
                    ..weft::Mods::default()
                },
                "k",
            ))),
            roll_count: 128,
            tip_model: TooltipModel::new(),
            col_open: true,
            acc_open: vec!["sec".into()],
            list_sel: 0,
            sort_items: vec![
                (
                    "Parse & shape".into(),
                    "Two-tier text cache".into(),
                    Tone::Accent,
                ),
                (
                    "Layout & paint".into(),
                    "Subtree translation".into(),
                    Tone::Success,
                ),
                (
                    "Metal encode".into(),
                    "Unified memory".into(),
                    Tone::Neutral,
                ),
            ],
            zoom_canvas: ZoomPanModel::new(),
            cmd: CommandModel::new(),
            cmd_last: "Press any command".into(),
            otp: InputOtpModel::new(6).with_value("482"),
            domain: "weft".into(),
            url_copied: false,
            bio: "Clean Zinc tokens, built-in vector icons, and 120 Hz Metal rendering.".into(),
            pinned: true,
            toggles: vec!["grid".into()],
            alert_open: false,
            drawer_open: false,
            overlay_note: "Ready".into(),
            page_num: 3,
            slide_idx: 0,
            rating: 4,
            ext_user: "weft-studio".into(),
            ext_secret: "weft-token-2026".into(),
            ext_secret_shown: false,
            ext_token_copied: false,
            ext_width: 1100.0,
            ext_width_model: NumberFieldModel::new(),
            ext_opacity: 92.0,
            ext_opacity_model: NumberFieldModel::new(),
            ext_date: DateValue::new(2026, 12, 5),
            ext_tier: 0,
            ext_ctx: ContextMenuModel::new(),
            ext_ctx_note: String::new(),
            ext_tip: TooltipModel::new(),
            ext_icon_query: String::new(),
            ext_icon_case: false,
            ext_icon_idx: 0,
            ext_gain: 72.0,
            ext_gain_model: KnobModel::new(),
            ext_cutoff: 640.0,
            ext_cutoff_model: KnobModel::new(),
            ext_mix: 35.0,
            ext_mix_model: KnobModel::new(),
            ext_rich_seg: 0,
            ext_sw_sizes: [true, true, false],
            ext_tags: vec!["metal".into(), "120hz".into(), "zero-unsafe".into()],
            ext_tag_draft: String::new(),
            ws_menubar: MenubarModel::new(),
            ws_note: String::new(),
            ws_multi: MultiSelectModel::new(),
            ws_targets: vec!["macos".into(), "linux".into()],
            ws_f_status: vec!["Open".into(), "Review".into()],
            ws_f_prio: vec!["High".into()],
            ws_f_owner: Vec::new(),
            ws_password: "Weft!2026".into(),
            ws_spoiler: false,
            ws_uploads: vec![
                UploadFile::new("weft-kit-0.1.0.crate", "1.4 MB").progress(1.0),
                UploadFile::new("metal-shaders.zip", "6.8 MB").progress(0.64),
            ],
            pro_active_tab: "paint.rs".into(),
            pro_grp_collapsed: [false, false],
            pro_find: FindBarModel::with_query("scene"),
            pro_note: String::new(),
            pro_line_sel: LineSelection::range(3, 4),
            pro_code_copied: false,
            pro_tt_expanded: vec!["core".into()],
            pro_ct_expanded: vec!["perms-ui".into(), "perms-targets".into()],
            pro_ct_checked: ["c-core", "c-kit", "t-metal"]
                .into_iter()
                .map(String::from)
                .collect(),
            pro_insp_filter: String::new(),
            pro_insp_open: [true, true],
            pro_insp_radius: 12.0,
            pro_insp_r_model: NumberFieldModel::new(),
            pro_insp_blur: true,
            pro_color: Hsv::from_color(Color::rgba8(59, 130, 246, 255)),
            pro_color_model: ColorInputModel::new(),
            pro_dock_active: 0,
            pro_doc_title: "Weft Render Pipeline".into(),
            pro_title_edit: InlineEditModel::new(),
            pat_snip_copied: false,
            pat_note: String::new(),
            pat_selected: vec![0, 2],
            pat_popconfirm: false,
            pat_range: DateRange::new(DateValue::new(2026, 12, 5), DateValue::new(2026, 12, 11)),
            pat_range_model: DateRangeModel::new(2026, 12),
            pat_transfer: TransferModel::new(),
            pat_transfer_target: vec!["metal".into(), "a11y".into()],
            sys_hue: 217.0,
            sys_align: AlignPos::Center,
            sys_tour_step: 0,
            sys_hotkey_query: String::new(),
            sys_term: TerminalModel::with_lines([
                TerminalLine::command("weft bench --metal"),
                TerminalLine::toned(Tone::Success, "120.0 FPS, 2.39 ms p99, 0 frame drops"),
                TerminalLine::output("Type `help`, `status`, `version`, or `clear`."),
            ]),
            sys_note: String::new(),
            dev_trace_sel: Some("text".into()),
            dev_json_open: ["$", "$.metrics"].into_iter().map(String::from).collect(),
            dev_log_level: None,
            dev_log_query: String::new(),
            dev_kanban: vec![
                KanbanColumn::new(
                    "todo",
                    "Backlog",
                    Tone::Neutral,
                    [KanbanCard::new("WFT-101", "Vulkan swapchain pacing")
                        .tag("GPU", Tone::Accent)
                        .assignee("KT")],
                ),
                KanbanColumn::new(
                    "doing",
                    "In Progress",
                    Tone::Warning,
                    [KanbanCard::new("WFT-102", "Trace waterfall spans")
                        .tag("APM", Tone::Warning)
                        .assignee("AL")],
                ),
                KanbanColumn::new(
                    "done",
                    "Shipped",
                    Tone::Success,
                    [KanbanCard::new("WFT-100", "Vector icons 1.5px pass")
                        .tag("Design", Tone::Success)
                        .assignee("MH")],
                ),
            ],
            dev_dirty: true,
            dev_note: String::new(),
            cre_curve: CubicBezier::EASE_OUT,
            cre_grad: vec![
                GradientStop::new(0.0, Color::rgba8(59, 130, 246, 255)),
                GradientStop::new(0.55, Color::rgba8(20, 184, 166, 255)),
                GradientStop::new(1.0, Color::rgba8(16, 185, 129, 255)),
            ],
            cre_grad_sel: 1,
            cre_angle: 135.0,
            cre_light_angle: 315.0,
            cre_sig: SignatureModel::with_strokes(vec![
                vec![
                    Point::new(34.0, 96.0),
                    Point::new(52.0, 46.0),
                    Point::new(72.0, 94.0),
                    Point::new(98.0, 52.0),
                    Point::new(124.0, 92.0),
                    Point::new(152.0, 68.0),
                    Point::new(186.0, 82.0),
                    Point::new(222.0, 64.0),
                ],
                vec![
                    Point::new(42.0, 108.0),
                    Point::new(136.0, 104.0),
                    Point::new(244.0, 100.0),
                ],
            ]),
            cre_note: String::new(),
            ai_reason_open: false,
            ai_tool_status: ToolStatus::Pending,
            ai_wave_pos: 0.42,
            ai_wave_playing: false,
            ai_compare: 0.48,
            ai_gantt_sel: Some("g-kit".into()),
            ai_node_sel: Some("lay".into()),
            ai_note: String::new(),
            bar_hover: None,
            line_hover: None,
            donut_hover: None,
            spark_hover: [None; 3],
            dv_radar_axis: None,
            dv_candle_hover: None,
            dv_stacked_hover: None,
            dv_cal_day: 4,
            dv_slope_sel: Some("ent".into()),
            dv_wf_sel: Some("exp".into()),
            dv_org_sel: Some("eng".into()),
            dv_org_collapsed: Vec::new(),
            dv_geo_sel: Some("sfo".into()),
            dv_note: String::new(),
            ent_combinator: QueryCombinator::And,
            ent_rules: vec![
                QueryRule::new("region", "=", "us-west-2"),
                QueryRule::new("latency_ms", ">", "4.0"),
            ],
            ent_cron: "0 9 * * 1-5".into(),
            ent_wiz_step: 1,
            ent_currency: Currency::Usd,
            ent_amount: "2490.00".into(),
            ent_rich: RichFormat {
                bold: true,
                italic: false,
                underline: false,
                code: false,
                heading: 1,
                quote: false,
                list: false,
            },
            ent_eq: [3.0, 1.0, -2.0, 4.0, 2.0],
            ent_pin: "42".into(),
            ent_note: String::new(),
            app_notifs: vec![
                NotificationItem::new(
                    "n1",
                    "PR #188 checks passed",
                    "All 23 visual regression scripts green on Metal 120 Hz.",
                    "2m",
                    Tone::Success,
                ),
                NotificationItem::new(
                    "n2",
                    "Design review requested",
                    "Linh tagged you on Zinc light-mode border contrast.",
                    "18m",
                    Tone::Accent,
                ),
                NotificationItem::new(
                    "n3",
                    "Release v0.2 tagged",
                    "Workspace binary built with zero warnings.",
                    "1h",
                    Tone::Neutral,
                )
                .unread(false),
            ],
            app_notif_filter: NotifFilter::All,
            app_comments: vec![
                CommentEntry::new(
                    "Linh Tran",
                    "14m ago",
                    "RadarChart and FunnelChart match the Zinc token spec cleanly.",
                    Tone::Accent,
                ),
                CommentEntry::new(
                    "Kai Sato",
                    "6m ago",
                    "Verified zero unsafe and 4-way symmetric insets across every card.",
                    Tone::Success,
                ),
            ],
            app_reactions: vec![
                ReactionItem::new("rocket", "Ship", Builtin::Rocket, 5, true),
                ReactionItem::new("zap", "Fast", Builtin::Zap, 3, false),
                ReactionItem::new("check", "LGTM", Builtin::Check, 4, true),
            ],
            app_thread_resolved: false,
            app_reply_draft: String::new(),
            app_billing: BillingCycle::Annual,
            app_plan: "pro".into(),
            app_rail_active: "inbox".into(),
            app_toc_active: "tokens".into(),
            app_fab_open: false,
            app_note: String::new(),
            dp_ws_active: "weft".into(),
            dp_ws_open: false,
            dp_model: "atlas-pro".into(),
            dp_keys: vec![
                ApiKeyEntry::new(
                    "k1",
                    "Production Metal CI",
                    "wft_live_8392ab199a3f",
                    "read/write",
                    "2m ago",
                ),
                ApiKeyEntry::new(
                    "k2",
                    "Telemetry Ingest",
                    "wft_live_4410de00c81b",
                    "read-only",
                    "3h ago",
                ),
            ],
            dp_copied_key: None,
            dp_activity: "files".into(),
            dp_ft_flags: [true, false, false],
            dp_note: String::new(),
            tpl_hero_copied: false,
            tpl_dash_range: 0,
            tpl_auth_mode: AuthMode::SignIn,
            tpl_auth_email: "linh@weft.dev".into(),
            tpl_auth_pass: "metal120hz".into(),
            tpl_auth_show_pass: false,
            tpl_onb_ws: "Weft Studio".into(),
            tpl_onb_role: "eng".into(),
            tpl_ai_rail: "chat".into(),
            tpl_ai_thread: 0,
            tpl_ai_reason_open: false,
            tpl_ai_draft: String::new(),
            tpl_set_tab: SettingsTab::General,
            tpl_set_flags: [true, true, false],
            tpl_note: String::new(),
            sc_cta_email: "team@weft.dev".into(),
            sc_tour_step: 0,
            sc_dir_cat: "All".into(),
            sc_dir_items: vec![
                DirectoryItem::new(
                    "d1",
                    "Vector Icon Set",
                    "Icons",
                    "72 built-in 1.5px vector strokes tuned for crisp Retina rendering.",
                    Builtin::Blocks,
                    Tone::Accent,
                )
                .saved(true),
                DirectoryItem::new(
                    "d2",
                    "Spring Physics",
                    "Motion",
                    "Interruptible critically-damped springs & slip transitions.",
                    Builtin::Zap,
                    Tone::Success,
                ),
                DirectoryItem::new(
                    "d3",
                    "Workspace Layouts",
                    "Templates",
                    "Hero, dashboard, auth, and onboarding compositions.",
                    Builtin::Compass,
                    Tone::Warning,
                ),
                DirectoryItem::new(
                    "d4",
                    "Procedural Shaders",
                    "Motion",
                    "GPU backdrop shaders, stage previews, and motion timelines.",
                    Builtin::Camera,
                    Tone::Accent,
                ),
                DirectoryItem::new(
                    "d5",
                    "Modular Sections",
                    "Templates",
                    "Modular CTA banners, pricing tables, and footer blocks.",
                    Builtin::Globe,
                    Tone::Success,
                ),
                DirectoryItem::new(
                    "d6",
                    "Glyph Catalog",
                    "Icons",
                    "Multi-style UI glyphs with instant search & token tinting.",
                    Builtin::KeyRound,
                    Tone::Warning,
                ),
            ],
            sc_slide: 0,
            sc_faq_open: Some("native".into()),
            sc_note: String::new(),
            kin_island: IslandState::Activity,
            kin_agent: Some("bld".into()),
            kin_tab: 0,
            kin_grid_cell: Some(14),
            kin_note: String::new(),
            sh_preset: ShaderPreset::Borealis,
            sh_phase: 0.28,
            sh_intensity: 1.0,
            sh_frost: false,
            sh_playing: false,
            sh_copied: false,
            sh_note: String::new(),
            be_bloom_open: false,
            be_folder_open: false,
            be_wheel_idx: 2,
            be_wave_val: 0.65,
            be_dl_state: DownloadState::Idle,
            be_hold_prog: 0.34,
            be_likes: 128,
            be_liked: false,
            be_saved: true,
            be_shared: false,
            be_note: String::new(),
            as_plan_lines: vec![
                PlanLine::new(
                    "p1",
                    "Batch SDF rounded-rect and conic-gradient instances into one Metal pass",
                    PlanMark::Approved,
                ),
                PlanLine::new(
                    "p2",
                    "Expose hardware Gaussian backdrop_blur radius cap via Theme tokens",
                    PlanMark::Comment,
                )
                .note("Clamp radius <= 32px to guarantee 120 Hz on integrated GPUs."),
                PlanLine::new(
                    "p3",
                    "Add headless visual regression scripts for dark & light snapshots",
                    PlanMark::None,
                ),
                PlanLine::new(
                    "p4",
                    "Drop legacy software-raster fallback path",
                    PlanMark::Delete,
                ),
            ],
            as_genui_preset: 0,
            as_cowork_tasks: vec![
                CoworkerTask::new(
                    "cw1",
                    "Summarize Q4 architecture notes",
                    ["Read: ~/docs", "Net: off"],
                    true,
                ),
                CoworkerTask::new(
                    "cw2",
                    "Generate Metal frame-time CSV report",
                    ["Shell: sandbox", "Write: ./reports"],
                    false,
                ),
            ],
            as_proto_mobile: false,
            as_proto_pin: 1,
            as_note: String::new(),
            ov_petal: Some(0),
            ov_rotation: -6.0,
            ov_checks: [
                22, 19, 25, 18, 21, 24, 20, 17, 29, 23, 21, 18, 19, 84, 96, 26, 21, 19, 18, 20, 22,
                17, 19, 24, 21, 18, 16, 19, 20, 18,
            ]
            .into_iter()
            .enumerate()
            .map(|(i, ms)| {
                let state = if ms >= 80 {
                    HealthState::Degraded
                } else {
                    HealthState::Healthy
                };
                let code = if ms >= 80 { 429 } else { 200 };
                HealthCheck::new(format!("{}m ago", 30 - i), ms, code, state)
            })
            .collect(),
            ov_check_idx: Some(14),
            ov_incident: false,
            ov_model_mask: vec![true, true, true],
            ov_token_day: 4,
            ov_alerts: vec![
                StackAlert::new(
                    "al-1",
                    "Release v0.2 signed",
                    "Universal macOS arm64 binary verified with zero warnings.",
                    "2m ago",
                    Tone::Success,
                ),
                StackAlert::new(
                    "al-2",
                    "Latency spike recovered",
                    "EU edge node returned to 18 ms p95.",
                    "14m ago",
                    Tone::Warning,
                ),
                StackAlert::new(
                    "al-3",
                    "Snapshot suite green",
                    "All 30 dark and light visual tests matched goldens.",
                    "28m ago",
                    Tone::Accent,
                ),
            ],
            ov_stack_open: false,
            ov_section: SectionKind::PortfolioOpener,
            ov_viewport: ViewportPreset::Desktop,
            ov_chapter: 0,
            ov_note: String::new(),
            in_sys_idx: 1,
            in_tokens: vec![
                TokenVariable::new(
                    "color.surface.raised",
                    TokenGroup::Color,
                    "#FFFFFF",
                    "#18181B",
                    true,
                ),
                TokenVariable::new(
                    "color.accent.primary",
                    TokenGroup::Color,
                    "#15803D",
                    "#22C55E",
                    true,
                ),
                TokenVariable::new("radius.control", TokenGroup::Radius, "6 px", "6 px", false),
                TokenVariable::new("spacing.panel", TokenGroup::Spacing, "16 px", "16 px", true),
                TokenVariable::new("text.body.md", TokenGroup::Type, "14 px", "14 px", true),
            ],
            in_token_filter: None,
            in_budget_cat: Some(0),
            in_ledger: vec![
                LedgerEntry::new(
                    "tx-101",
                    "Enterprise annual renewal",
                    "Subscription",
                    "Dec 05",
                    4800.0,
                    LedgerStatus::Settled,
                ),
                LedgerEntry::new(
                    "tx-102",
                    "Mac Studio CI cluster",
                    "Compute",
                    "Dec 05",
                    -640.0,
                    LedgerStatus::Settled,
                ),
                LedgerEntry::new(
                    "tx-103",
                    "Inference API batch",
                    "AI workload",
                    "Dec 04",
                    -218.50,
                    LedgerStatus::Pending,
                ),
                LedgerEntry::new(
                    "tx-104",
                    "Unrecognized seat spike",
                    "Security review",
                    "Dec 03",
                    -890.0,
                    LedgerStatus::Flagged,
                ),
            ],
            in_ledger_filter: None,
            in_ledger_sel: Some("tx-101".into()),
            in_mcp_idx: 0,
            in_mcp_verified: false,
            in_note: String::new(),
            // AI Ops & Eval
            ao_attachments: vec![
                ContextAttachment::new("att-1", "kit/src/ai_ops.rs", 6_400),
                ContextAttachment::new("att-2", "core/src/layout.rs", 4_100),
                ContextAttachment::new("att-3", "kit/src/look.rs", 1_900),
            ],
            ao_checkpoint: "cp-3".into(),
            ao_autonomy: AutonomyLevel::SafeEdits,
            ao_handoff: HandoffStatus::Pending,
            ao_tests: vec![
                TestCaseEntry::new(
                    "tc-1",
                    "layout::flex_wrap_clamps_width",
                    TestCaseStatus::Passed,
                    11,
                ),
                TestCaseEntry::new(
                    "tc-2",
                    "shaders::backdrop_blur_contrast",
                    TestCaseStatus::Failed,
                    29,
                )
                .with_failure(
                    "assertion `left >= right` failed: contrast 3.82 < 4.50",
                    [
                        StackFrame::new(
                            "weft_kit::shaders::verify_contrast",
                            "kit/src/shaders.rs:418",
                        ),
                        StackFrame::new("scripts::shaders_dark", "kit/tests/scripts.rs:62"),
                    ],
                ),
                TestCaseEntry::new(
                    "tc-3",
                    "motion::spring_settles_at_zero_hz",
                    TestCaseStatus::Passed,
                    14,
                ),
                TestCaseEntry::new(
                    "tc-4",
                    "gpu::dx12_swapchain_resize",
                    TestCaseStatus::Skipped,
                    0,
                ),
            ],
            ao_test_filter: None,
            ao_test_expanded: Some("tc-2".into()),
            ao_cite_idx: 0,
            ao_note: String::new(),
            // Motion & Primitives
            mk_code_tab: 0,
            mk_code_copied: false,
            mk_toolbar_open: Some(0),
            mk_form_state: PopoverFormState::Open,
            mk_form_option: "helpful".into(),
            mk_stack_idx: 0,
            mk_orbit_idx: 0,
            mk_drilldown_view: "root".into(),
            mk_type_clock: FxClock::new(),
            mk_letter_clock: FxClock::new(),
            mk_text_trigger: 0,
            mk_scroll_ratio: 0.62,
            mk_note: String::new(),
            // Navigation & Billing
            cn_nav_open: Some(0),
            cn_quiz_step: 0,
            cn_quiz_done: false,
            cn_quiz_answers: vec![vec![0], vec![0, 2]],
            cn_pay_default: "pm-visa".into(),
            cn_pay_adding: false,
            cn_matrix_tier: 1,
            cn_roster_filter: None,
            cn_roster_sel: Some("m-1".into()),
            cn_marquee_offset: 0,
            cn_note: String::new(),
            oc_treemap_sel: Some("gpu".into()),
            oc_linebar_idx: Some(2),
            oc_div_sel: Some("atlas".into()),
            oc_email: "ada@invalid".into(),
            oc_budget: "40".into(),
            oc_emoji_cat: EmojiCategory::Smileys,
            oc_emoji_query: String::new(),
            oc_emoji_sel: Some("🚀".into()),
            oc_conv_id: "design".into(),
            oc_typing_active: true,
            oc_working_active: true,
            oc_voice_state: VoiceState::Listening,
            oc_note: String::new(),
            os_box: CanvasBox::new(286.0, 58.0, 184.0, 74.0),
            os_playhead_ms: 11_400.0,
            os_scrubber_zoom: 1.0,
            os_scrubber_playing: false,
            os_scrubber_block: Some("v-hero".into()),
            os_peers: pages::sample_peer_cursors(),
            os_peer_sel: Some("ada".into()),
            os_og_loading: false,
            os_photo_idx: 0,
            os_photo_zoom: 1.0,
            os_photo_open: false,
            os_media_query: String::new(),
            os_media_kind: None,
            os_media_view: MediaViewMode::Grid,
            os_media_selected: BTreeSet::from(["hero".to_string()]),
            os_note: String::new(),
            oo_alarms: pages::sample_ops_alarms(),
            oo_filter: AlarmFilter::All,
            oo_arm_cluster: false,
            oo_arm_cache: false,
            oo_arm_drain: true,
            oo_note: String::new(),
        }
    }

    /// The notice the buttons of the feedback page push.
    pub(crate) fn notify_saved(&mut self) {
        self.toasts.push(
            Toast::new(weft_kit::Tone::Success, "Changes saved.")
                .title("Saved")
                .action("Undo"),
        );
    }

    pub(crate) fn all_state(&self) -> Check {
        match self.all.iter().filter(|&&b| b).count() {
            0 => Check::Off,
            3 => Check::On,
            _ => Check::Mixed,
        }
    }
}

const SIDEBAR_W: f32 = 200.0;

fn nav_item(cx: &Cx, page: Page, selected: bool) -> El<Kit> {
    let t = cx.theme();
    let c = &t.colors;
    let active_bg = if t.scheme.is_dark() {
        Color::WHITE.with_alpha(0.11)
    } else {
        Color::BLACK.with_alpha(0.085)
    };
    let hover_active_bg = if t.scheme.is_dark() {
        Color::WHITE.with_alpha(0.15)
    } else {
        Color::BLACK.with_alpha(0.115)
    };
    let pressed_bg = if t.scheme.is_dark() {
        Color::WHITE.with_alpha(0.13)
    } else {
        Color::BLACK.with_alpha(0.10)
    };
    row()
        .key(format!("nav-{}", page.id()))
        .role(Role::ListItem)
        .label(page.name())
        .selected(selected)
        .h(26.0)
        .pad_xy(t.spacing.s3, 0.0)
        .radius(t.radii.small)
        .fill(if selected {
            active_bg
        } else {
            weft::Color::TRANSPARENT
        })
        .hover_fill(if selected {
            hover_active_bg
        } else {
            pages::hover(t)
        })
        .pressed_fill(pressed_bg)
        .pressed_scale(weft_kit::foundations::PRESS_SCALE)
        .animate(Motion::ease(t.motion.fast))
        .cursor(Cursor::Pointer)
        .align(Align::Center)
        .focusable()
        .focus_ring(c.focus_ring)
        .on_press_with(move |s: &mut Kit, a: &mut Act| {
            s.page = page;
            a.scroll_into_view(Key::from(format!("nav-{}", page.id())));
        })
        .on_key_with(move |s: &mut Kit, a: &mut Act, ev: &KeyEvent| {
            if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt {
                return false;
            }
            let all = Page::ALL;
            let at = all.iter().position(|p| *p == page).unwrap_or(0);
            let to = match ev.key.as_str() {
                "ArrowDown" => all[(at + 1) % all.len()],
                "ArrowUp" => all[(at + all.len() - 1) % all.len()],
                _ => return false,
            };
            s.page = to;
            let key = Key::from(format!("nav-{}", to.id()));
            a.focus(key.clone());
            a.scroll_into_view(key);
            true
        })
        .child(
            text(page.name())
                .font_size(t.text.sm.size)
                .weight(if selected {
                    t.text.weight.medium
                } else {
                    t.text.weight.regular
                })
                .color(if selected {
                    c.text_strong
                } else {
                    c.text_muted
                }),
        )
}

fn sidebar(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    let c = &t.colors;
    col()
        .key("sidebar")
        .role(Role::List)
        .label("Pages")
        .w(SIDEBAR_W)
        .shrink(0.0)
        .pad(t.spacing.s2)
        .gap(2.0)
        .fill(c.raised)
        .border(1.0, c.line)
        .radius(t.radii.large)
        .child(
            col()
                .pad_xy(t.spacing.s3, t.spacing.s2)
                .gap(2.0)
                .child(
                    text("weft kit")
                        .font_size(t.text.lg.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong),
                )
                .child(
                    text(match s.design {
                        DesignPreset::Zinc => "Zinc tokens · Vector icons",
                        DesignPreset::Penta => "Penta Glass · Vector icons",
                        DesignPreset::Classic => "Classic Weft · Vector icons",
                    })
                    .font_size(t.text.xs.size)
                    .color(c.text_muted),
                ),
        )
        .child(weft::el().w_full().h(1.0).fill(c.line).margin_xy(0.0, 6.0))
        .child({
            let mut nav_list = col().grow(1.0).min_h(0.0).scroll_y().hide_bar_y().gap(2.0);
            for (gi, (group_name, pages_in_group)) in Page::GROUPS.iter().enumerate() {
                nav_list = nav_list.child(
                    text(*group_name)
                        .pad_edges(weft::Edges {
                            top: if gi == 0 { 2.0 } else { 10.0 },
                            right: t.spacing.s3,
                            bottom: 2.0,
                            left: t.spacing.s3,
                        })
                        .font_size(11.0)
                        .weight(t.text.weight.semibold)
                        .color(c.text_muted),
                );
                for &p in *pages_in_group {
                    nav_list = nav_list.child(nav_item(cx, p, p == s.page));
                }
            }
            nav_list
        })
        .child(weft::el().w_full().h(1.0).fill(c.line).margin_xy(0.0, 6.0))
        .child(sidebar_theme_controls(s, cx))
}

fn apply_appearance(
    design: DesignPreset,
    accent: AccentPreset,
    corners: CornerStyle,
    density: Density,
    scheme: Scheme,
    a: &mut Act,
) {
    a.set_scheme(scheme);
    let mut theme = match design {
        DesignPreset::Zinc => Theme::for_scheme(scheme),
        DesignPreset::Penta => Theme::penta_for_scheme(scheme),
        DesignPreset::Classic => Theme::classic_for_scheme(scheme),
    };
    if let Some(color) = accent.color(scheme) {
        theme = theme.with_accent(color);
    }
    if design != DesignPreset::Classic || corners != CornerStyle::Round {
        theme = theme.with_corners(corners);
    }
    if density != Density::Default {
        theme = theme.with_density(density);
    }
    a.set_theme(theme);
}

fn compact_seg<const N: usize>(
    cx: &Cx,
    key: &str,
    label: &str,
    items: [&str; N],
    selected: usize,
    on_pick: impl Fn(&mut Kit, &mut Act, usize) + 'static,
) -> El<Kit> {
    let t = cx.theme();
    let c = &t.colors;
    let active_bg = if t.scheme.is_dark() {
        c.overlay
    } else {
        c.raised
    };
    let on_pick = std::rc::Rc::new(on_pick);
    let pill = weft::el()
        .key(format!("{key}:pill"))
        .w(0.0)
        .grow(1.0)
        .h_full()
        .radius(t.radii.small)
        .fill(active_bg)
        .border(
            1.0,
            if t.scheme.is_dark() {
                c.line_strong
            } else {
                c.line
            },
        )
        .animate(Motion::spring_bouncy(0.18, 0.02));
    let glide = row()
        .key(format!("{key}:glide"))
        .absolute()
        .left(2.0)
        .right(2.0)
        .top(2.0)
        .bottom(2.0)
        .a11y_hidden(true)
        .child(
            weft::el()
                .key(format!("{key}:pre"))
                .w(0.0)
                .grow(selected as f32),
        )
        .child(pill)
        .child(
            weft::el()
                .key(format!("{key}:post"))
                .w(0.0)
                .grow((N - 1 - selected) as f32),
        );
    let mut strip = row()
        .key(key)
        .role(Role::RadioGroup)
        .label(label)
        .w_full()
        .h(28.0)
        .pad(2.0)
        .fill(c.sunken)
        .radius(t.radii.medium)
        .clip()
        .align(Align::Center)
        .child(glide);
    for (i, name) in items.into_iter().enumerate() {
        let on = i == selected;
        let cb = std::rc::Rc::clone(&on_pick);
        let cell = row()
            .key(format!("{key}:{i}"))
            .role(Role::Radio)
            .label(name)
            .checked(on)
            .w(0.0)
            .grow(1.0)
            .h_full()
            .radius(t.radii.small)
            .fill(Color::TRANSPARENT)
            .hover_fill(if on {
                Color::TRANSPARENT
            } else {
                pages::hover(t)
            })
            .pressed_scale(weft_kit::foundations::PRESS_SCALE)
            .align(Align::Center)
            .justify(Justify::Center)
            .cursor(Cursor::Pointer)
            .focusable()
            .focus_ring(c.focus_ring)
            .animate(Motion::ease(t.motion.fast))
            .on_press_with(move |s, a| cb(s, a, i))
            .child(
                text(name)
                    .font_size(t.text.xs.size)
                    .weight(if on {
                        t.text.weight.medium
                    } else {
                        t.text.weight.regular
                    })
                    .color(if on { c.text_strong } else { c.text_muted }),
            );
        strip = strip.child(cell);
    }
    strip
}

fn sidebar_theme_controls(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    let c = &t.colors;
    let scheme = t.scheme;
    let design_idx = match s.design {
        DesignPreset::Zinc => 0,
        DesignPreset::Penta => 1,
        DesignPreset::Classic => 2,
    };
    let scheme_idx = usize::from(scheme.is_dark());
    let corner_idx = match s.corners {
        CornerStyle::Sharp => 0,
        CornerStyle::Soft => 1,
        CornerStyle::Round => 2,
    };
    let density_idx = match s.density {
        Density::Compact => 0,
        Density::Default => 1,
        Density::Comfortable => 2,
    };
    let native_dot = match s.design {
        DesignPreset::Zinc => {
            if scheme.is_dark() {
                Color::hex(0xFAFAFA)
            } else {
                Color::hex(0x18181B)
            }
        }
        DesignPreset::Penta => Color::hex(if scheme.is_dark() { 0x1BA6E0 } else { 0x0E85B8 }),
        DesignPreset::Classic => Color::hex(if scheme.is_dark() { 0x4C9BFF } else { 0x0A60D0 }),
    };
    let swatches = [
        Swatch::new("native", "Default accent", native_dot),
        Swatch::new(
            "cyan",
            "Tern Cyan",
            Color::hex(if scheme.is_dark() { 0x1BA6E0 } else { 0x0E85B8 }),
        ),
        Swatch::new(
            "cobalt",
            "Cobalt",
            Color::hex(if scheme.is_dark() { 0x4F8DF7 } else { 0x2563EB }),
        ),
        Swatch::new(
            "emerald",
            "Emerald",
            Color::hex(if scheme.is_dark() { 0x34C174 } else { 0x15803D }),
        ),
        Swatch::new(
            "amber",
            "Amber",
            Color::hex(if scheme.is_dark() { 0xE8A33D } else { 0xB45309 }),
        ),
        Swatch::new(
            "rose",
            "Rose",
            Color::hex(if scheme.is_dark() { 0xF06285 } else { 0xBE123C }),
        ),
    ];

    col()
        .w_full()
        .pad_xy(t.spacing.s1, t.spacing.s1 + 2.0)
        .gap(t.spacing.s2 + 2.0)
        .child(
            col()
                .w_full()
                .gap(4.0)
                .child(
                    text("Design")
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.medium)
                        .color(c.text_muted),
                )
                .child(compact_seg(
                    cx,
                    "gallery-design",
                    "Design style",
                    ["Zinc", "Penta", "Classic"],
                    design_idx,
                    move |k, a, idx| {
                        k.design = match idx {
                            1 => DesignPreset::Penta,
                            2 => DesignPreset::Classic,
                            _ => DesignPreset::Zinc,
                        };
                        apply_appearance(k.design, k.accent, k.corners, k.density, scheme, a);
                    },
                )),
        )
        .child(
            col()
                .w_full()
                .gap(4.0)
                .child(
                    text("Appearance")
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.medium)
                        .color(c.text_muted),
                )
                .child(compact_seg(
                    cx,
                    "gallery-scheme",
                    "Color scheme",
                    ["Light", "Dark"],
                    scheme_idx,
                    move |k, a, idx| {
                        let next = if idx == 1 {
                            Scheme::Dark
                        } else {
                            Scheme::Light
                        };
                        apply_appearance(k.design, k.accent, k.corners, k.density, next, a);
                    },
                )),
        )
        .child(
            col()
                .w_full()
                .gap(4.0)
                .child(
                    text("Accent")
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.medium)
                        .color(c.text_muted),
                )
                .child(
                    SwatchPicker::new(
                        "gallery-accent",
                        "Accent color",
                        swatches,
                        Some(s.accent.id()),
                    )
                    .size(16.0)
                    .on_select(move |k: &mut Kit, a, id| {
                        k.accent = AccentPreset::from_id(&id);
                        apply_appearance(k.design, k.accent, k.corners, k.density, scheme, a);
                    })
                    .build(cx),
                ),
        )
        .child(
            col()
                .w_full()
                .gap(4.0)
                .child(
                    text("Corners")
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.medium)
                        .color(c.text_muted),
                )
                .child(compact_seg(
                    cx,
                    "gallery-corners",
                    "Corner style",
                    ["Sharp", "Soft", "Round"],
                    corner_idx,
                    move |k, a, idx| {
                        k.corners = match idx {
                            0 => CornerStyle::Sharp,
                            1 => CornerStyle::Soft,
                            _ => CornerStyle::Round,
                        };
                        apply_appearance(k.design, k.accent, k.corners, k.density, scheme, a);
                    },
                )),
        )
        .child(
            col()
                .w_full()
                .gap(4.0)
                .child(
                    text("Spacing")
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.medium)
                        .color(c.text_muted),
                )
                .child(compact_seg(
                    cx,
                    "gallery-density",
                    "Spacing density",
                    ["Compact", "Default", "Roomy"],
                    density_idx,
                    move |k, a, idx| {
                        k.density = match idx {
                            0 => Density::Compact,
                            2 => Density::Comfortable,
                            _ => Density::Default,
                        };
                        apply_appearance(k.design, k.accent, k.corners, k.density, scheme, a);
                    },
                )),
        )
}

fn content(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    let c = &t.colors;
    let body = match s.page {
        Page::Foundations => pages::foundations(s, cx),
        Page::Actions => pages::actions(s, cx),
        Page::Controls => pages::controls(s, cx),
        Page::Inputs => pages::inputs(s, cx),
        Page::Display => pages::display(s, cx),
        Page::Feedback => pages::feedback(s, cx),
        Page::Shell => pages::shell(s, cx),
        Page::Studio => pages::studio(s, cx),
        Page::Blocks => pages::blocks(s, cx),
        Page::ControlsExt => pages::controls_ext(s, cx),
        Page::Workspace => pages::workspace(s, cx),
        Page::Pro => pages::pro(s, cx),
        Page::Patterns => pages::patterns(s, cx),
        Page::Systems => pages::systems(s, cx),
        Page::DevTools => pages::devtools(s, cx),
        Page::Creative => pages::creative(s, cx),
        Page::AiSpatial => pages::ai_spatial(s, cx),
        Page::DataViz => pages::dataviz(s, cx),
        Page::Enterprise => pages::enterprise(s, cx),
        Page::AppPatterns => pages::app_patterns(s, cx),
        Page::DesktopPro => pages::desktop_pro(s, cx),
        Page::Templates => pages::templates(s, cx),
        Page::ShowcaseBlocks => pages::showcase_blocks(s, cx),
        Page::Kinetic => pages::kinetic(s, cx),
        Page::Shaders => pages::shaders(s, cx),
        Page::Tactile => pages::tactile(s, cx),
        Page::AgentStudio => pages::agent_studio(s, cx),
        Page::TelemetryDeck => pages::telemetry_deck(s, cx),
        Page::TokensSuite => pages::tokens_suite(s, cx),
        Page::AiOps => pages::ai_ops(s, cx),
        Page::MotionKit => pages::motion_kit(s, cx),
        Page::CommerceNav => pages::commerce_nav(s, cx),
        Page::Chat => pages::chat(s, cx),
        Page::Media => pages::media(s, cx),
        Page::Data => pages::data(s, cx),
        Page::DataChat => pages::data_chat(s, cx),
        Page::StudioMedia => pages::studio_media(s, cx),
        Page::OpsAlarms => pages::ops_alarms(s, cx),
    };
    col()
        .key(format!("page-{}", s.page.id()))
        .w(0.0)
        .grow(1.0)
        .h_full()
        .min_h(0.0)
        .pad(t.spacing.s2)
        .gap(t.spacing.s4)
        .enter(Transition::fade(Motion::spring_bouncy(0.20, 0.0)).offset(0.0, 6.0))
        .child(
            col()
                .gap(4.0)
                .child(
                    text(s.page.name())
                        .role(Role::Heading)
                        .font_size(t.text.xl.size)
                        .weight(t.text.weight.bold)
                        .color(c.text_strong),
                )
                .child(
                    text(s.page.blurb())
                        .font_size(t.text.sm.size)
                        .color(c.text_muted),
                ),
        )
        .child(body)
}

fn view(s: &Kit, cx: &Cx) -> El<Kit> {
    if s.page == Page::Media && s.media.is_full_window() {
        return pages::full_window(s, cx);
    }
    let t = cx.theme();
    let mut root = row()
        .fill(t.colors.page)
        .pad(12.0)
        .gap(12.0)
        .child(sidebar(s, cx))
        .child(content(s, cx));
    if s.page == Page::Shell {
        root = pages::shell_overlays(root, s, cx);
    }
    if s.page == Page::Blocks {
        root = pages::blocks_overlays(root, s, cx);
    }
    if s.page == Page::StudioMedia {
        root = pages::studio_media_overlays(root, s, cx);
    }
    root = root.child(pages::toasts(s, cx));
    root
}

fn main() -> Result<(), String> {
    let args = Args::from_env()?;
    args.launch_with("weft kit", (1100.0, 900.0), Kit::new(), view, setup)
}

/// Cmd+F opens the find field of the chat, and what the search finds is told to the page.
fn setup(rt: &mut weft::Runtime<Kit>) {
    rt.set_shortcuts(weft::Shortcuts::new().bind("mod+f", "find", pages::open_find));
    rt.on_find(|s: &mut Kit, st| s.find_status = Some(st.clone()));
    rt.on_recording(|s: &mut Kit, _, ev| {
        s.mic_note = match ev {
            weft::RecordingEvent::Permission(p) => format!("Microphone: {p:?}"),
            weft::RecordingEvent::Started => "Recording".to_string(),
            weft::RecordingEvent::Finished(r) => {
                format!("Recorded {}", weft::format_time(r.duration))
            }
            weft::RecordingEvent::Failed(e) => format!("Not recorded: {e}"),
        };
    });
}
