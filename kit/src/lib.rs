//! Form controls, feedback and shell parts, made of weft's primitives and styled only by the
//! tokens of the [`Theme`](weft::Theme) the view reads.
//!
//! Each part is a builder that ends in `build(cx)` (or a function that takes the `Cx`), and
//! returns an [`El`](weft::El) the app places like any other. What every part has, once, here:
//!
//! - the keys of its kind (arrows, Home and End in a group, Space and Enter to press, Escape to
//!   cancel or close), a ring while the keyboard has the focus, and a pointer shape;
//! - a role, a name, and a state for assistive tools (checked, mixed, selected, expanded, a
//!   value and its range, busy, invalid), with the steps a tool can take (`Adjust`);
//! - colours, radii, spacing, type and motion from the theme, so light and dark follow it, and
//!   motion that follows the person's wish for less (a repeating motion is not played, and an
//!   element that comes and goes only fades);
//! - words that the app gives: a label, a close button's name, "no matches". The kit has no
//!   text of its own.
//!
//! The data views are `Table` (virtual rows, sortable, resizable and movable columns, a header that
//! stays, cell editing), `Tree` and `FileTree` (lazy children, moving by dragging, the keys of each
//! platform) and `Diff` (one column or two, changed words, folds, comments on lines); the rows of
//! each are those of a `list`, so only the rows in view are built.
//!
//! ## Layered Architecture
//!
//! `weft-kit` is organized into five strict composition layers (`A < B` means `B` composes from
//! `A`, never the reverse). Every type is available both at the crate root and under its layer
//! namespace:
//!
//! 1. [`foundations`] — theme hover/surface helpers, typography, tones, choices, selection, and
//!    headless state
//! 2. [`primitives`] — the canonical core (buttons, cards, tags, dividers, status indicators,
//!    option rows, segment tracks, input shells, keycaps), then overlays, dialogs, popovers,
//!    tabs, and chrome; and
//!    [`effects`] — the `*Fx` set: text, content and ambient effects drawn by weft
//! 3. [`controls`] & [`dataviz`] — form inputs, pickers, sliders, charts, tables, trees, and diffs
//! 4. [`modules`] — AI/agent workflows, chat, code editor, inspector, studio, media, and enterprise
//! 5. [`blocks`] — composed landing heroes, CTA sections, dashboards, settings, and page templates
//!
//! What a part must remember between frames beyond the app's own values lives in a small model
//! the app keeps in its state ([`SliderModel`], [`Toasts`], [`SplitModel`], ...), and a part
//! is bound to it with a function from the state to the model (`fn(&mut S) -> &mut Model`), so
//! the app writes the binding once and the part does the rest.

#![forbid(unsafe_code)]

mod action_bar;
mod agent_chat;
mod agent_studio;
mod agent_ui;
mod ai_mascot;
mod ai_ops;
mod alignment_matrix;
mod animation;
mod app_patterns;
mod arrow;
mod avatar;
mod background;
mod bars;
mod block_quote;
mod board;
mod book;
mod brand_marks;
mod breadcrumb;
mod breakdown_list;
mod breakpoint;
mod button;
mod calendar;
mod calendar_schedule;
mod card;
mod chart;
mod chart_parts;
mod chat_ui;
mod check;
mod check_tree;
mod choice;
mod code_block;
mod code_editor;
mod codes;
mod color_button;
mod color_input;
mod color_picker;
mod color_wheel;
mod combo;
mod command;
mod commerce_nav;
mod compare_slider;
mod composer;
mod containers;
mod context_menu;
mod data_theme;
mod dataviz_charts;
mod dataviz_ext;
mod date_picker;
mod date_range;
mod dates;
mod description_list;
mod desktop_pro;
mod devices;
mod dialog;
mod dials;
mod diff;
mod diff_view;
mod disclosure;
mod dissolves;
mod divider;
mod dock;
mod document_meta;
mod donut_chart;
mod dots;
mod dropdown;
mod dropzone;
pub mod effects;
mod enterprise;
mod fade;
mod field;
mod fieldset;
mod file_kind;
mod files;
mod filter_bar;
mod find_bar;
mod flex;
mod focus_trap;
mod form;
mod gallery3d;
mod gantt;
mod gauge;
mod geo_map;
mod git_tree;
mod glyphs;
mod gradient_editor;
mod grid;
mod header_menu;
mod heading_link;
pub mod headless;
mod heatmap;
mod heatmap_grid;
mod hotkey_sheet;
mod hover;
mod icon_provider;
mod image_zoom;
mod infinite_scroll;
mod info_tip;
mod inline_code;
mod inline_edit;
mod input_otp;
mod input_shell;
mod inspector;
mod json_viewer;
mod kanban;
mod kbd;
mod kinetic;
mod knob;
mod line_chart;
mod link;
mod log_viewer;
mod logo;
mod logo_loader;
mod look;
mod mascot_panel;
mod mask;
mod masked;
mod math;
mod mdx;
mod media;
mod media_upload;
mod media_view;
mod mega_menu;
mod menubar;
mod meter;
mod metric_card;
mod micro;
mod motion_kit;
mod moving_icons;
mod multi_select;
mod nav;
mod nav_icon;
mod node_graph;
mod notebook;
mod notes;
mod number_input;
mod og_card;
mod ops_alarms;
mod option_row;
mod org_chart;
mod page;
mod page_tabs;
mod pagination;
mod persona;
mod pickers;
mod plots;
mod popconfirm;
mod popover;
mod popup_list;
mod popup_look;
mod pr_review;
mod progress;
mod prompt_grid;
mod radial_bars;
mod radio_cards;
mod range_slider;
mod result_view;
mod rich_text_editor;
mod router;
mod save_bar;
mod scene3d;
mod schema;
mod schematic;
mod scroll_bar;
mod scroll_fx;
mod scroll_lock;
mod scroll_progress;
mod scroll_to_top;
mod scroller;
mod search;
mod section;
mod segment_track;
mod segmented;
mod segments;
mod select;
mod selection;
mod settings;
mod shaders;
mod shortcut_recorder;
mod showcase;
mod showcase_blocks;
mod sidebar;
mod signature_pad;
mod slider;
mod slope_waterfall;
mod social;
mod sortable;
mod sounds;
mod split;
mod split_button;
mod status_bar;
mod status_indicator;
mod storefront;
mod strength;
mod studio_collab;
mod style_overlay;
mod style_panel;
mod submit_button;
mod suggest;
mod surface;
mod tab_bar;
mod tab_group;
mod table;
mod tabs;
mod tactile;
mod tag;
mod tag_input;
mod teaching_bubble;
mod telemetry;
mod telemetry_deck;
mod templates;
mod terminal;
mod text_input;
mod text_motion;
mod theme_switcher;
mod tile_map;
mod time_field;
mod timeline;
mod titlebar;
mod toast;
mod toggle;
mod tokens_suite;
mod toolbar;
mod tooltip;
mod tour;
mod trace_waterfall;
mod transfer;
mod tree;
mod tree_table;
mod typography;
mod values;
mod visually_hidden;
mod waveform;
mod workspace;
mod zoom_pan;

pub use action_bar::{ActionBar, ActionBarItem};
pub use agent_chat::{
    AgentBody, AgentChat, AgentChatWords, AgentContext, AgentEntry, AgentOption, AgentSession,
    AgentTool, Approval, ApprovalChoice, ContextWords, ServerState, SessionSummary, ToolServer,
    TurnStatus,
};
pub use agent_studio::{
    CoworkerQueue, CoworkerTask, GenBlock, GenUiRenderer, PlanAnnotator, PlanLine, PlanMark,
    PrototypePinStage, ReviewPin, parse_genui_dsl,
};
pub use agent_ui::{
    ReasoningCard, ReasoningStep, ReasoningStepStatus, SearchHit, SourceCitation, ToolCall,
    ToolCallCard, ToolCallWords, ToolDetail, ToolStatus,
};
pub use ai_mascot::{AiMascot, MascotLook, MascotPose, MascotState, StippleShape, mascot_pose};
pub use ai_ops::{
    AgentHandoffCard, AutonomyDial, AutonomyLevel, CheckpointBar, CheckpointEntry, CitationSource,
    ContextAttachment, ContextMeter, ContextSegment, HandoffStatus, InlineCitationCard, StackFrame,
    TestCaseEntry, TestCaseStatus, TestResultsPanel, checkpoint_delta_summary,
    context_utilization_pct, filter_test_cases, fmt_tokens, test_pass_rate,
};
pub use alignment_matrix::{AlignPos, AlignmentMatrix};
pub use animation::{
    Animation, AnimationModel, AnimationPreset, AnimationTiming, AnimationTrigger, SlideFrom,
    animation_start,
};
pub use app_patterns::{
    AnchorToc, BillingCycle, CommentEntry, CommentThread, CommentThreadLabels, NavigationRail,
    NotifFilter, NotificationCenter, NotificationCenterLabels, NotificationItem, PricingTable,
    PricingTableLabels, PricingTier, RailItem, ReactionBar, ReactionItem, SpeedDial,
    SpeedDialAction, TocHeading,
};
pub use arrow::{Arrow, ArrowMotion};
pub use avatar::Avatar;
pub use background::{
    Background, BackgroundVariant, DotsLayer, GradientLayer, GrainLayer, GridLayer, HexLayer,
    LinesLayer, PlusLayer, RingsLayer, dot_centres,
};
pub use bars::{BarEntrance, BarLayout};
pub use block_quote::{BlockQuote, QuoteAlign, QuoteStyle};
pub use board::{
    Board, BoardItem, BoardModel, BoardPort, BoardTool, BoardWire, CanvasBox, JoinRule, PortFlow,
    PortSide, ResizeHandle, SnapAxis, SnapGuide, SnapGuides, TransformHandles, WireEnd, WireLook,
    bounds_of, distance_to_line, grid_step, items_in_rect, resize_box, route_wire, snap_canvas_box,
};
pub use book::{Book, BookModel, leaf_width};
pub use brand_marks::{Brand, BrandMark, MarkInk};
pub use breadcrumb::{Breadcrumb, Crumb};
pub use breakdown_list::{
    BreakdownItem, BreakdownLine, BreakdownList, BreakdownScale, breakdown_lines,
};
pub use breakpoint::Layout;
pub use breakpoint::{Breakpoint, Responsive};
pub use button::{Button, ButtonSize, ButtonVariant, CopyButton, IconButton};
pub use calendar::{
    Calendar, CalendarEntry, CalendarModel, CalendarTime, CalendarView, SNAP_MINUTES, days_between,
    interval_columns, snap_minutes,
};
pub use calendar_schedule::{CalendarEvent, CalendarSchedule, ScheduleDay, snap_schedule_hour};
pub use card::{Card, CardStyle};
pub use chart::{BarChart, BarPoint};
pub use chart_parts::{
    ChartHeader, ChartLegend, ChartStatus, ChartStatusKind, ChartSwatch, LegendEntry, SwatchSize,
    toggle_hidden,
};
pub use chat_ui::{
    ChatMessage, ConversationItem, EmojiCategory, EmojiItem, EmojiPicker, EmojiPickerModel,
    FormErrorItem, FormErrorSummary, MessageRole, TypingIndicator, VoiceState, VoiceVariant,
    VoiceVisualizer, WorkingIndicator, default_emojis, filter_emojis, voice_bar_levels,
};
pub use check::{
    Check, Checkbox, CheckboxSize, CheckboxStyle, RadioGroup, Switch, SwitchSize, SwitchStyle,
};
pub use check::{RadioButton, RadioSize};
pub use check_tree::{CheckTree, CheckTreeNode, toggle_check_node};
pub use choice::{Choice, Tone};
pub use code_block::{
    CodeBlock, CodeTab, LineMark, LineNumberGutter, LineSelection, code_lines, diff_marks,
};
pub use code_editor::{CodeEditor, IndentStyle, matching_bracket};
pub use codes::{
    Bar, BarText, Barcode, BarcodeKind, BarcodeLabel, Bars, CodeError, DataMatrixShape, Ecc,
    FinderStyle, Matrix, MatrixCode, MatrixKind, ModuleStyle, Pdf417, QrCode, aztec, barcode,
    code128_values, data_matrix, data_matrix_codewords, isbn13, issn13, micro_qr,
    micro_qr_codewords, msi_check, pdf417, pdf417_codewords, qr, qr_codewords, qr_format_bits,
};
pub use color_button::{ColorButton, ColorButtonModel};
pub use color_input::{ColorFormat, ColorInput, ColorInputModel, parse_color_text};
pub use color_picker::{ColorPicker, Hsv};
pub use color_wheel::{ColorWheel, angle_from_point};
pub use combo::{ComboEvent, ComboModel, Combobox};
pub use command::{Command, CommandAsk, CommandGroup, CommandItem, CommandModel, CommandPalette};
pub use commerce_nav::{
    FeatureMatrix, FeatureMatrixLabels, MarqueeItem, MarqueeStrip, MatrixCell, MatrixRow,
    MatrixTier, PaymentMethodCard, QuestionKind, QuestionStep, Questionnaire, SavedCard,
    TeamMember, TeamRole, TeamRoster, card_chip, filter_team_members, mask_card_last4,
    questionnaire_progress_pct,
};
pub use compare_slider::CompareSlider;
pub use composer::{Attachment, Composer, ComposerEvent, ComposerModel, Outgoing};
pub use containers::{
    Accordion, AccordionItem, Collapsible, Grip, List, ListItem, RollDirection, RollStyle,
    RollingText,
};
pub use context_menu::{ContextMenu, ContextMenuModel, MenuOption};
pub use data_theme::{
    DataMode, DataTheme, DataThemeProvider, DataVariant, DateFormat, GridLines, SeriesFill,
    ValueFormat, compact_parts, series_color,
};
pub use dataviz_charts::{
    Candle, CandlestickChart, FunnelChart, FunnelStage, RadarChart, RadarSeries, StackedBar,
    StackedBarChart, StackedSeries, funnel_conversions, radar_polygon,
};
pub use dataviz_ext::{
    DivergingBars, DivergingItem, LineBarChart, LineBarPoint, Treemap, TreemapTile,
    diverging_max_abs, squarify_tiles,
};
pub use date_picker::{
    CalendarLabels, CalendarLevel, CalendarMonth, DateField, DateOrder, DatePicker,
    DatePickerModel, DateValue, Dated, days_in_month, is_leap_year,
};
pub use date_range::{DateRange, DateRangeModel, DateRangePicker};
pub use dates::{
    Clock, ClockModel, ClockPicker, ClockPickerLabels, ClockStage, DatePreset, DatePresets,
    DateTile, DurationInput, DurationModel, DurationUnits, MonthPicker, MonthValue, Period,
    PeriodLabels, PeriodModel, PeriodRange, QuarterPicker, QuarterValue, SlotGroup, TimeSlot,
    TimeSlots, TimeZone, TimeZoneModel, TimeZoneSelect, WeekPicker, WeekStrip, WeekStripModel,
    WeekValue, YearInDays, YearPicker, YearValue, day_of_year, format_duration, offset_words,
    parse_duration, search_zones, week_start_of, weeks_in_year,
};
pub use description_list::{DescriptionList, DescriptionRow};
pub use desktop_pro::{
    AiModelSpec, ApiKeyEntry, ApiKeyManager, BentoCell, BentoGrid, ChangeKind, ChangelogEntry,
    ChangelogFeed, ModelMenu, ModelSelector, UsageMeter, UsageQuota, WorkspaceOption,
    WorkspaceSwitcher, mask_api_key, usage_ratio_and_tone,
};
pub use devices::{
    AppGrid, AppItem, BrowserFrame, BrowserLabels, BrowserStyle, BrowserTab, CallScreen,
    CallScreenAction, CallScreenLabels, CallScreenState, ControlLevel, ControlTiles, ControlToggle,
    Cutout, Delivery, DeviceShowcase, DynamicIsland, EditorFrame, Finish, FoldFrame, HandheldFrame,
    HomeBar, Keypad, KeypadStyle, LaptopFrame, LockButton, LockScreen, MessageThread,
    MessageThreadLabels, MonitorFrame, Notice, NoticeBanner, NoticeModel, NowPlaying,
    NowPlayingLabels, PhoneFrame, PhoneMessage, PhoneStatusBar, PhoneStatusLabels, ShareAction,
    ShareRecipient, ShareSheet, SoftKeyboard, SoftKeyboardLabels, SoftTap, TabletFrame,
    TerminalFrame, TvFrame, WatchFrame, WatchShape, WindowControls, WindowFrame, tile_step,
    track_time,
};
pub use dialog::{AlertDialog, Dialog, Edge, Sheet, SheetModel, SheetStop};
pub use dials::{
    AngleSlider, ArcSlider, BalanceSlider, BandsEvent, BandsModel, Chapter, ColorScale, Compass,
    ContrastCheck, ContrastLabels, CubicBezier, CurveEditor, CurveEvent, CurveLabels, CurveModel,
    Equalizer, HistogramSlider, ImagePalette, JoyPad, MainColor, MeterModel, NamedColor,
    NamedPalette, PadEvent, PadModel, PalettePicker, PeakMeter, RulerEvent, RulerModel,
    RulerSlider, ScrubSlider, ShadeModel, ShadeShape, ShadeWheel, StepSlider, StepStop, SwatchGrid,
    Thermostat, TimelineModel, TimelineScrubber, TrimSlider, VerticalFader, WaveSlider, XyPad,
    bend_bands, color_scale, main_colors, shade_at, shade_point, unwrap_heading, wave_track_points,
};
pub use diff::{Aligned, Comment, DiffMode, DiffModel, Hunk, Side};
pub use diff_view::{Diff, DiffLabels};
pub use disclosure::{Disclosure, DisclosureSize};
pub use dissolves::{
    Dissolve, DissolveWay, LetterBackdrop, LetterKind, LiveBackdrop, LiveKind, PictureFx,
    PictureLook, PlasmaBar, PlasmaKind,
};
pub use divider::Divider;
pub use dock::{Dock, DockItem};
pub use document_meta::DocumentMeta;
pub use donut_chart::{PieChart, PieLabels, PieSlice, slice_spans};
pub use dots::{DotColumns, DotGlobe, GlobeModel, TrendPlot};
pub use dropdown::{Dropdown, DropdownModel};
pub use dropzone::{FileDropzone, FileDropzoneLabels, UploadFile};
pub use effects::{
    BlobFx, CelebrationFx, CelebrationKind, CountEffect, CountFx, CountdownFx, CountdownLabels,
    CountdownModel, Effect, EffectKind, FlipFx, FlipModel, FxClock, FxPointer, GlitchFx,
    GradientFx, HoloFx, LETTER_CHARSET, LetterFx, LetterSpeed, LetterTrigger, MatrixFx,
    MatrixTrigger, ParticleFx, RevealFrom, RevealFx, RevealStyle, ShineFx, TiltCard, TiltCardModel,
    TiltEffect, TiltFx, TypeFx, TypeMode, WeatherFx, WeatherKind, celebration_duration,
    count_value, glitch_burst, letter_scramble, lightning_flash, mark_points, particle_push,
    reveal_stagger, split_countdown, tilt_angles, tilt_pose,
};
pub use effects::{RevealModel, RevealScroll};
pub use enterprise::{
    CronBuilder, Currency, CurrencyInput, PinPad, QueryBuilder, QueryCombinator, QueryRule, Wizard,
    WizardStep, describe_cron, format_currency, format_query,
};
pub use fade::{
    Fade, FadeEdge, FadeStyle, ScrollShadow, scroll_shadow_edges, scroll_shadow_strength,
};
pub use field::Field;
pub use fieldset::Fieldset;
pub use file_kind::FileKind;
pub use files::{
    AchievementMedal, AttachmentItem, AttachmentLabels, AttachmentList, AvatarSpot, AvatarStyle,
    AvatarUpload, AvatarUploadLabels, AvatarWithBadge, BellModel, Crop, CropAspect, CropEvent,
    CropHandle, CroppedPixels, CropperLabels, CropperModel, FileCard, FileCardLabels, FileIcon,
    FileState, FolderCard, GeneratedAvatar, ImageCropper, LevelBadge, MedalLabels, Metal, NewBadge,
    NotificationBell, PresenceRing, QueuedFile, RingLabels, RingState, RunState, Seal, StampMark,
    StatusGlyph, StatusPill, UploadQueue, UploadQueueLabels, UploadState, VerifiedMark,
    crop_pixels, queue_progress,
};
pub use filter_bar::{FilterBar, FilterFacet};
pub use find_bar::{FindBar, FindBarModel};
pub use flex::{Corner, Flex, FlexAxis, Place, Space, Surface};
pub use focus_trap::FocusTrap;
pub use form::{Form, FormDensity, FormField, FormModel, form_rows};
pub use gallery3d::{
    BounceLoader, Coin3d, CordModel, Corridor, CoverFlow, Cradle, Cube3d, CubeModel, Dice3d,
    Helix3d, Hotspots, LogoRotator, Orbit, Orbits, PanModel, PanoramaView, PullCord, Ring3d,
    RotatorModel, TossModel, Wall3d, WallShape,
};
pub use gantt::{GanttChart, GanttTask, snap_gantt_unit};
pub use gauge::{Gauge, Sparkline};
pub use geo_map::{GeoArc, GeoMap, GeoPin, GeoPoint, geo_arc_control, project_equirectangular};
pub use git_tree::{
    CommitGraphLayout, CommitRowLayout, GitCommit, GitFileStatus, GitRef, GitRefKind,
    GitStatusFile, GitTree, GitTreeLabels, layout_commit_graph,
};
pub use gradient_editor::{GradientEditor, GradientStop};
pub use grid::{Grid, auto_fit_columns, masonry_columns};
pub use header_menu::{HeaderMenu, HeaderMenuModel};
pub use heading_link::{HeadingLink, slugify};
pub use headless::{DisclosureState, ListNav, RovingAxis, RovingFocus, RovingOutcome};
pub use heatmap::heat_level;
pub use heatmap::{ContributionCalendar, bucket_level};
pub use heatmap_grid::{Heatmap, HeatmapRow};
pub use hotkey_sheet::{HotkeyBinding, HotkeyGroup, HotkeySheet, filter_hotkeys};
pub use hover::HoverPlacement;
pub use hover::{HoverCard, HoverModel};
pub use icon_provider::IconProvider;
pub use image_zoom::ImageZoom;
pub use infinite_scroll::{InfiniteScroll, near_end};
pub use info_tip::InfoTip;
pub use inline_code::InlineCode;
pub use inline_edit::{InlineEdit, InlineEditModel};
pub use input_otp::{InputOtp, InputOtpModel};
pub use input_shell::{InputShell, InputSize};
pub use inspector::{Inspector, InspectorRow, InspectorSection};
pub use json_viewer::{JsonValue, JsonViewer};
pub use kanban::{KanbanBoard, KanbanCard, KanbanColumn, KanbanMove, apply_kanban_move};
pub use kbd::{Kbd, KbdVariant};
pub use kinetic::{
    AgentFleet, AnimatedBeam, BorderBeamCard, CostStage, CostWaterfall, FleetAgent, FleetStatus,
    GuardrailFunnel, GuardrailGate, InteractiveGrid, beam_curve_points, grid_distance,
    total_cost_usd,
};
pub use knob::{Knob, KnobModel};
pub use line_chart::{
    ChartZoom, LineChart, LineReference, LineSeries, LineSpan, SeriesMark, TimeAxis,
};
pub use link::{Link, LinkUnderline, LinkVariant};
pub use log_viewer::{LogEntry, LogLevel, LogViewer, filter_logs};
pub use logo::{Logo, LogoSize, monogram};
pub use logo_loader::LogoLoader;
pub use look::hover_veil;
pub use mascot_panel::{MascotPanel, MascotPanelStyle};
pub use mask::{Mask, MaskShape, mask_stops};
pub use masked::{
    AddressField, AddressKind, AutoWidthInput, CardField, CardKind, CardLabels, CardModel,
    CardPart, Country, ExpandingSearch, ExpandingSearchLabels, ExpandingSearchModel, IBAN_LENGTHS,
    IbanField, InputMask, LimitLabels, LimitedTextArea, MaskedInput, MaskedModel, PhoneField,
    PhoneModel, ScrubNumber, TokenInput, TokenInputModel, Unit, UnitConvert, UnitInput, UnitModel,
    address_version, card_kind, card_kinds, dial_codes, expiry_ok, iban_ok, luhn,
    split_international,
};
pub use math::Math;
pub use mdx::Mdx;
pub use media::{LevelMeter, MediaControls, MediaEvent, MediaLabels, MediaModel};
pub use media::{MediaPlayer, stage_aspect};
pub use media_upload::{MediaItem, MediaUpload, MediaUploadModel, grid_drop_index};
pub use media_view::{Media, MediaShows, media_shows};
pub use mega_menu::{MegaCard, MegaGroup, MegaLink, MegaMenu, MegaMenuModel, MegaSection};
pub use menubar::{Menubar, MenubarMenu, MenubarModel};
pub use meter::LinearGauge;
pub use meter::{GaugeLabels, filled_ticks};
pub use metric_card::MetricCard;
pub use micro::{
    ActionButton, ActionLabels, ActionState, CallButton, CallLabels, CallState, CartButton,
    CartLabels, ClapButton, ClapLabels, ConnectButton, ConnectLabels, ConnectState, CooldownModel,
    FollowButton, FollowLabels, GenerateButton, GenerateLabels, IconSwapButton, LikeButton,
    MergeButton, MergeLabels, MergeState, PromoCode, PromoLabels, PromoModel, PromoStatus,
    PulseModel, QuantityStepper, RecordButton, RecordLabels, RefreshButton, ResendButton,
    ResendLabels, RestModel, RevealKey, RevealKeyLabels, RevealKeyModel, SortButton, SortLabels,
    SortState, SpinModel, StepperLabels, UndoButton, UndoLabels, Vote, VoteButtons, VoteLabels,
    clock_words, short_count, step_quantity,
};
pub use motion_kit::{
    CardStack, DrilldownAction, DrilldownPanel, DrilldownView, ExpandableToolbar, OrbitDiagram,
    OrbitNode, PopoverForm, PopoverFormOption, PopoverFormState, StackCardItem, ToolbarSection,
    card_stack_offset, orbit_node_position,
};
pub use moving_icons::{Illustration, IsoKind, IsoScene, MovingGlyph, MovingIcon, Scene};
pub use multi_select::{
    MultiSelect, MultiSelectLabels, MultiSelectModel, MultiSelectOption, toggle_value,
};
pub use nav::{Nav, NavDensity, NavGroup, NavItem, NavModel, NavVariant, select_nav_href};
pub use nav_icon::NavIcon;
pub use node_graph::{GraphEdge, GraphNode, NodeGraph, NodeGraphModel};
pub use notebook::{CellKind, CellOutput, Notebook, NotebookCell, NotebookLabels, NotebookModel};
pub use notes::{Note, NoteBlock, NoteStepStatus};
pub use number_input::{NumberEvent, NumberInput, NumberModel, snap_and_clamp};
pub use og_card::{OgCard, OgData, OgDirection, OgPart, OgSize, og_host};
pub use ops_alarms::{
    Alarm, AlarmCounts, AlarmFilter, AlarmList, AlarmMark, AlarmPriority, AlarmState, Annunciator,
    ConfirmButton, acknowledge_alarm, count_alarms, filter_alarms, needs_acknowledge, sort_alarms,
};
pub use option_row::{OptionHeading, OptionRow};
pub use org_chart::{OrgChart, OrgLabels, OrgNode, OrgNodeLayout, layout_org_tree};
pub use page::Page;
pub use page_tabs::{PageTab, PageTabs, PageTabsLook, PageTabsModel};
pub use pagination::Pagination;
pub use persona::{Presence, User, UserSize, derive_initials};
pub use pickers::{
    CascadeNode, Cascader, CascaderLabels, CascaderModel, ChoiceCard, ChoiceCards, FontChoice,
    FontPicker, FontPickerLabels, FontPickerModel, IconItem, IconPicker, IconPickerLabels,
    IconPickerModel, ListBox, ListBoxItem, ListBoxModel, MoodPicker, OptionPills, PersonPicker,
    PersonPickerLabels, PersonPickerModel, PickOption, PickerPerson, RankPicker, Reaction,
    ReactionPicker, ReactionPickerModel, TagChoice, TreeSelect, TreeSelectLabels, TreeSelectModel,
    VariantPicker, cascade_labels, cascade_search, icon_grid_step, list_range, list_type_ahead,
    tree_summary,
};
pub use plots::{
    BarRace, BeeswarmPlot, BoxPlot, BulletChart, BulletRow, BumpChart, BumpLine, ChordChart,
    ConfusionMatrix, DensityPlot, DotMatrix, DumbbellPlot, DumbbellRow, FiveNumbers, FlowLink,
    Histogram, MarimekkoChart, MarimekkoColumn, PolarAreaChart, PolarPart, RaceBar, RidgePlot,
    SampleGroup, SankeyChart, ScatterPlot, ScatterPoint, ScatterSeries, StreamChart, StreamSeries,
    SunburstChart, SunburstNode, ViolinPlot, bins_of, density, five_numbers, quantile,
};
pub use popconfirm::Popconfirm;
pub use popover::Popover;
pub use popup_list::{PopupItem, PopupList};
pub use pr_review::{
    IssueDetail, IssueDetailLabels, IssueItem, IssueList, IssueListLabels, IssuePriority,
    IssueState, PrChangedFile, PrCheck, PrCheckState, PrReview, PrReviewComment, PrReviewLabels,
    PrReviewer, PrStatus, PrTab,
};
pub use progress::{ProgressBar, ProgressCircle, Skeleton, Spinner, SpinnerVariant};
pub use prompt_grid::{PromptCard, PromptGrid};
pub use radial_bars::{RadialBars, RadialItem};
pub use radio_cards::{RadioCard, RadioCards};
pub use range_slider::{RangeHandle, RangeSlider, RangeSliderEvent, RangeSliderModel};
pub use result_view::{ResultKind, ResultView};
pub use rich_text_editor::{
    RichAction, RichFormat, RichLayout, RichTextEditor, RichTextModel, RichTextToolbar,
    apply_rich_action, rich_format,
};
pub use router::{Route, RouteTarget, Router};
pub use save_bar::ContextualSaveBar;
pub use scene3d::{Mesh, OrbitCamera, Scene3D, Vec3};
pub use schema::{Schema, SchemaKind};
pub use schematic::{
    PartShape, PartState, Schematic, SchematicLine, SchematicModel, SchematicPart, route_line,
};
pub use scroll_bar::ScrollBar;
pub use scroll_fx::{
    BeamStyle, BorderBeam, CornerRibbon, CursorFollower, CursorSparks, CursorSpotlight, DismissWay,
    DragDismiss, DragDismissModel, FooterReveal, ImageTrail, InfiniteLoader, LoaderLabels,
    LoaderState, Magnetic, Magnifier, OverflowList, ParallaxLayers, PointerSpot, PullLabels,
    PullModel, PullToRefresh, RibbonCorner, ScratchCard, ScratchModel, ScrollSpot, ScrollStory,
    ScrollTimeline, SectionStack, StickyStack, SwipeAction, SwipeActions, SwipeConfirm,
    SwipeConfirmModel, SwipeDeck, SwipeDeckLabels, SwipeDeckModel, SwipeModel, SwipeSide, SwipeWay,
    TrailModel, Watermark, ZoomReveal, overflow_fit, swipe_settle,
};
pub use scroll_lock::ScrollLock;
pub use scroll_progress::{ScrollProgress, ScrollProgressEdge, scroll_progress_ratio};
pub use scroll_to_top::ScrollToTop;
pub use scroller::{ScrollAxis, Scroller, ScrollerModel, marquee_step, scroll_page_target};
pub use search::{SearchBar, SearchMatch, fuzzy_match};
pub use section::{Section, SectionLayout};
pub use segment_track::{Segment, SegmentTrack, SegmentedVariant};
pub use segmented::Segmented;
pub use segments::SegmentedModel;
pub use select::Select;
pub use selection::Selection;
pub use settings::SettingsBlocks;
pub use settings::{SettingsCard, SettingsRow, Swatch, SwatchPicker};
pub use shaders::{
    ShaderBackdrop, ShaderCategory, ShaderPreset, ShaderStudio, ShaderSwatch, shader_snippet,
};
pub use shortcut_recorder::{ShortcutChord, ShortcutRecorder, ShortcutRecorderModel};
pub use showcase::{
    AspectRatio, AvatarGroup, Carousel, Rating, StatCard, StepItem, StepState, Steps,
};
pub use showcase::{CarouselMode, snap_index};
pub use showcase_blocks::{
    CtaBanner, CtaBannerLabels, CtaLayout, DeckSlide, DirectoryItem, FooterBlock, FooterColumn,
    LogoCloud, ResourceDirectory, ShowcaseStep, SlideDeckPreview, SplitShowcase, Testimonial,
    TestimonialGrid, filter_directory,
};
pub use showcase_blocks::{FamilyProduct, family_siblings};
pub use sidebar::{Sidebar, SidebarModel, SidebarRow, SidebarSection};
pub use signature_pad::{SignatureModel, SignaturePad};
pub use slider::{Slider, SliderEvent, SliderModel};
pub use slope_waterfall::{
    BridgeWaterfall, SlopeChart, SlopeItem, WaterfallBar, WaterfallKind, WaterfallStep,
    compute_bridge_steps, slope_bounds,
};
pub use social::{
    ShareButton, ShareTarget, ShareVia, SocialLink, SocialLinks, encode_uri_component, share_intent,
};
pub use sortable::{SortableItem, SortableList, SortableMove};
pub use sounds::{UiSound, UiSounds};
pub use split::{Split, SplitAxis, SplitModel, SplitStyle};
pub use split_button::SplitButton;
pub use status_bar::{StatusBar, StatusBarItem};
pub use status_indicator::{StatusIndicator, StatusSize, StatusState};
pub use storefront::{
    ActivityEntry, ActivityFeed, AgentStep, AgentStepLabels, AgentSteps, AnnouncementBar,
    AnnouncementLabels, AnswerActions, AnswerLabels, ApprovalCard, ApprovalLabels, BoardingPass,
    CardBrand, CardFace, CartLine, CartList, CartListLabels, ChecklistItem, ChecklistLabels,
    CheckoutLabels, CheckoutStep, CheckoutSteps, Coupon, CouponLabels, DiffFile, DiffSummary,
    DiffSummaryLabels, FaqBlock, FaqEntry, GiftCard, InviteBlock, InviteLabels, Invitee, Metric,
    MetricGrid, Money, NewsletterForm, NewsletterLabels, NewsletterState, OnboardingChecklist,
    OrderRow, OrderStage, OrderSummary, OrderTracker, PassField, PayMethod, PaymentCard,
    PaymentCardLabels, PaymentMethods, PlanCard, PlanLabels, ProductCard, ProductCardLabels,
    ProductColor, ProductGallery, ProductGalleryLabels, ProductGalleryModel, ProfileHeader,
    ProfileStat, PromptSuggestions, Quote, QuoteCard, QuoteCarousel, QuoteCarouselLabels,
    QuoteWall, QuoteWallModel, Receipt, ReceiptLine, ReviewCard, ReviewCardLabels, ReviewScore,
    ReviewScoreLabels, RunStep, SiteStep, SourceLink, SourceStack, StatFigure, StatsBand,
    StepsBlock, StockLabels, StockLevel, TeamGrid, TeamPerson, TicketStub, Verdict, card_groups,
    looks_like_email, review_average,
};
pub use strength::{PasswordStrength, Spoiler, StrengthScore};
pub use studio_collab::{
    MediaAsset, MediaKind, MediaLibrary, MediaViewMode, PeerCursor, PeerCursorData,
    PeerCursorStage, PhotoViewer, PhotoViewerItem, PhotoViewerLabels, Scrubber, ScrubberBlock,
    ScrubberModel, ScrubberTrack, filter_media_assets, fmt_timecode, scrub_snap,
};
pub use style_overlay::StyleOverlay;
pub use style_panel::{
    AccentColor, BorderStyle, GradientColor, LoopRate, NeutralColor, Scaling, SolidStyle,
    StylePanel, StyleSettings, StyleWords, Transitions,
};
pub use submit_button::SubmitButton;
pub use suggest::{Suggest, SuggestEvent, SuggestModel, Suggestion, Trigger};
pub use surface::{Banner, BannerVariant, EmptyState};
pub use tab_bar::{TabBadge, TabBar, TabBarItem};
pub use tab_group::{GroupedTab, TabGroupSpec, TabGroups};
pub use table::page_rows;
pub use table::{CellEdit, Column, Table, TableEdit, TableModel, TableStyle, sort_rows};
pub use tabs::{TabItem, Tabs, TabsModel, TabsVariant};
pub use tactile::{
    BloomMenu, BloomPetal, CardFolder, DownloadButton, DownloadState, HoldToConfirm, MicroAction,
    MicroActionBar, RankingChart, RankingEntry, WheelPicker, bloom_petal_offsets,
};
pub use tag::{Tag, TagSize, WorkflowState};
pub use tag_input::TagInput;
pub use teaching_bubble::TeachingBubble;
pub use telemetry::{
    CategoryBar, CategorySlice, DeltaBar, Tracker, TrackerSlice, category_cap_summary,
};
pub use telemetry_deck::{
    ApiHealthMonitor, HealthCheck, HealthState, NotificationStack, PetalChart, PetalSlice,
    RotationRuler, SectionKind, SectionPreview, StackAlert, TokenDay, TokenModel, TokenUsageChart,
    ViewportPreset, clamp_rotation, filtered_token_totals, p95_latency, petal_endpoint, uptime_pct,
};
pub use templates::{
    AuthCard, AuthCardLabels, AuthMode, AuthProvider, DashboardBlock, DashboardKpi, HeroSection,
    HeroStat, OnboardingBlock, OnboardingLabels, OnboardingRole, SettingsPageBlock, SettingsTab,
};
pub use terminal::{Terminal, TerminalLine, TerminalModel};
pub use text_input::{TextInput, Textarea};
pub use text_motion::{
    CurveShape, CurvedText, DecorLook, DecorText, FitText, NearEffect, NearModel, NearText,
    ReadingText, RotatingWord, RotatingWordLabels, RotatingWordModel, SwapWay, TextMark,
    TextMarkKind, TextReveal, TextRevealStyle, TextRevealUnit, TextSwap, curve_place, fit_size,
    near_strength, reading_index, text_stagger,
};
pub use theme_switcher::ThemeSwitcher;
pub use tile_map::{
    BundledTiles, Cluster, MapView, TILE_SIZE, TileId, TileMap, cluster, lonlat_to_px,
    parse_tile_name, px_to_lonlat, visible_tiles,
};
pub use time_field::{DateTimeField, DateTimeValue, TimeField, TimeLabels, TimeValue};
pub use timeline::{Timeline, TimelineItem, TimelineStyle};
pub use titlebar::WindowTitlebar;
pub use toast::{Toast, ToastPlace, ToastStack, Toasts};
pub use toggle::{ButtonGroup, Toggle, ToggleGroup, ToggleGroupItem, ToggleStyle};
pub use tokens_suite::{
    DesignSystemGallery, LedgerEntry, LedgerStatus, McpCatalogCard, McpToolSpec, SystemProfile,
    TokenGroup, TokenParityTable, TokenVariable, TransactionLedger, ledger_net_total,
    token_parity_counts,
};
pub use toolbar::{Toolbar, ToolbarItem};
pub use tooltip::{Tooltip, TooltipModel};
pub use tour::{Tour, TourLabels, TourModel, TourStep};
pub use trace_waterfall::{TraceLabels, TraceSpan, TraceWaterfall, trace_ticks, trace_total_ms};
pub use transfer::{Transfer, TransferItem, TransferModel};
pub use tree::{Expand, FileTree, Load, Tree, TreeModel, TreeMove, TreeNode};
pub use tree_table::{TreeTable, TreeTableRow};
pub use typography::{Heading, Text, TextInk, TypeSize, TypeWeight};
pub use values::{
    AgoUnit, Countdown, Delta, DeltaLabels, DurationText, FileSize, FileUnits, HashAddress,
    Measure, MiddleTruncate, NameList, NameListLabels, PluralWords, Price, StatNumber, TimeAgo,
    TimeAgoLabels, TimeUnits, Trend, duration_parts, file_size_parts, join_names, shorten_middle,
    split_minor, time_ago, time_ago_next_change,
};
pub use visually_hidden::VisuallyHidden;
pub use waveform::{Waveform, fmt_mmss};
pub use workspace::{Workspace, WorkspaceHost, WorkspaceLabels, WorkspaceModel, WorkspaceTab};
pub use zoom_pan::{ZoomPan, ZoomPanModel};

/// Layer 1 — Design-system foundations: hover/surface veils, tones, choices, selection, and
/// headless state machines.
pub mod foundations {
    pub use crate::breakpoint::Layout;
    pub use crate::breakpoint::{Breakpoint, Responsive};
    pub use crate::choice::{Choice, Tone};
    pub use crate::flex::{Corner, FlexAxis, Place, Space, Surface};
    pub use crate::headless::{DisclosureState, ListNav, RovingAxis, RovingFocus, RovingOutcome};
    pub use crate::icon_provider::IconProvider;
    pub use crate::look::{
        Inset, Press, Pressing, Travel, hover_veil, popover_enter, popover_exit, selection_mark,
        stagger_enter, switch_in, tone_ink,
    };
    pub use crate::selection::Selection;
    pub use crate::sounds::{UiSound, UiSounds};
    pub use crate::typography::{Heading, Text, TextInk, TypeSize, TypeWeight};
}

/// Layer 2 — Core UI primitives, overlays, navigation chrome, feedback, and visual effects.
pub mod primitives {
    pub use crate::action_bar::{ActionBar, ActionBarItem};
    pub use crate::animation::{
        Animation, AnimationModel, AnimationPreset, AnimationTiming, AnimationTrigger, SlideFrom,
        animation_start,
    };
    pub use crate::arrow::{Arrow, ArrowMotion};
    pub use crate::avatar::Avatar;
    pub use crate::background::{
        Background, BackgroundVariant, DotsLayer, GradientLayer, GrainLayer, GridLayer, LinesLayer,
        dot_centres,
    };
    pub use crate::block_quote::{BlockQuote, QuoteAlign, QuoteStyle};
    pub use crate::book::{Book, BookModel, leaf_width};
    pub use crate::brand_marks::{Brand, BrandMark, MarkInk};
    pub use crate::breadcrumb::{Breadcrumb, Crumb};
    pub use crate::button::{Button, ButtonSize, ButtonVariant, CopyButton, IconButton};
    pub use crate::card::{Card, CardStyle};
    pub use crate::code_block::{
        CodeBlock, CodeTab, LineMark, LineNumberGutter, LineSelection, code_lines, diff_marks,
    };
    pub use crate::codes::{
        Bar, BarText, Barcode, BarcodeKind, BarcodeLabel, Bars, CodeError, DataMatrixShape, Ecc,
        FinderStyle, Matrix, MatrixCode, MatrixKind, ModuleStyle, Pdf417, QrCode, aztec, barcode,
        code128_values, data_matrix, data_matrix_codewords, isbn13, issn13, micro_qr,
        micro_qr_codewords, msi_check, pdf417, pdf417_codewords, qr, qr_codewords, qr_format_bits,
    };
    pub use crate::containers::{
        Accordion, AccordionItem, Collapsible, Grip, List, ListItem, RollingText,
    };
    pub use crate::context_menu::{ContextMenu, ContextMenuModel, MenuOption};
    pub use crate::description_list::{DescriptionList, DescriptionRow};
    pub use crate::devices::{
        AppGrid, AppItem, BrowserFrame, BrowserLabels, BrowserStyle, BrowserTab, CallScreen,
        CallScreenAction, CallScreenLabels, CallScreenState, ControlLevel, ControlTiles,
        ControlToggle, Cutout, Delivery, DeviceShowcase, DynamicIsland, EditorFrame, Finish,
        FoldFrame, HandheldFrame, HomeBar, Keypad, KeypadStyle, LaptopFrame, LockButton,
        LockScreen, MessageThread, MessageThreadLabels, MonitorFrame, Notice, NoticeBanner,
        NoticeModel, NowPlaying, NowPlayingLabels, PhoneFrame, PhoneMessage, PhoneStatusBar,
        PhoneStatusLabels, ShareAction, ShareRecipient, ShareSheet, SoftKeyboard,
        SoftKeyboardLabels, SoftTap, TabletFrame, TerminalFrame, TvFrame, WatchFrame, WatchShape,
        WindowControls, WindowFrame, tile_step, track_time,
    };
    pub use crate::dialog::{AlertDialog, Dialog, Edge, Sheet, SheetModel, SheetStop};
    pub use crate::disclosure::{Disclosure, DisclosureSize};
    pub use crate::dissolves::{
        Dissolve, DissolveWay, LetterBackdrop, LetterKind, LiveBackdrop, LiveKind, PictureFx,
        PictureLook, PlasmaBar, PlasmaKind,
    };
    pub use crate::divider::Divider;
    pub use crate::dock::{Dock, DockItem};
    pub use crate::dropdown::{Dropdown, DropdownModel};
    pub use crate::fade::{Fade, FadeEdge, ScrollShadow, scroll_shadow_edges};
    pub use crate::file_kind::FileKind;
    pub use crate::files::{
        AchievementMedal, AttachmentItem, AttachmentLabels, AttachmentList, AvatarSpot,
        AvatarStyle, AvatarUpload, AvatarUploadLabels, AvatarWithBadge, BellModel, Crop,
        CropAspect, CropEvent, CropHandle, CroppedPixels, CropperLabels, CropperModel, FileCard,
        FileCardLabels, FileIcon, FileState, FolderCard, GeneratedAvatar, ImageCropper, LevelBadge,
        MedalLabels, Metal, NewBadge, NotificationBell, PresenceRing, QueuedFile, RingLabels,
        RingState, RunState, Seal, StampMark, StatusGlyph, StatusPill, UploadQueue,
        UploadQueueLabels, UploadState, VerifiedMark, crop_pixels, queue_progress,
    };
    pub use crate::flex::Flex;
    pub use crate::focus_trap::FocusTrap;
    pub use crate::gallery3d::{
        BounceLoader, Coin3d, CordModel, Corridor, CoverFlow, Cradle, Cube3d, CubeModel, Dice3d,
        Helix3d, Hotspots, LogoRotator, Orbit, Orbits, PanModel, PanoramaView, PullCord, Ring3d,
        RotatorModel, TossModel, Wall3d, WallShape,
    };
    pub use crate::grid::{Grid, auto_fit_columns, masonry_columns};
    pub use crate::header_menu::{HeaderMenu, HeaderMenuModel};
    pub use crate::heading_link::{HeadingLink, slugify};
    pub use crate::hover::HoverPlacement;
    pub use crate::hover::{HoverCard, HoverModel};
    pub use crate::infinite_scroll::{InfiniteScroll, near_end};
    pub use crate::info_tip::InfoTip;
    pub use crate::inline_code::InlineCode;
    pub use crate::input_shell::{InputShell, InputSize};
    pub use crate::kbd::{Kbd, KbdVariant};
    pub use crate::kinetic::{
        AgentFleet, AnimatedBeam, BorderBeamCard, CostStage, CostWaterfall, FleetAgent,
        FleetStatus, GuardrailFunnel, GuardrailGate, InteractiveGrid, beam_curve_points,
        grid_distance, total_cost_usd,
    };
    pub use crate::link::{Link, LinkUnderline, LinkVariant};
    pub use crate::logo::{Logo, LogoSize, monogram};
    pub use crate::logo_loader::LogoLoader;
    pub use crate::mask::{Mask, MaskShape, mask_stops};
    pub use crate::math::Math;
    pub use crate::menubar::{Menubar, MenubarMenu, MenubarModel};
    pub use crate::micro::{
        ActionButton, ActionLabels, ActionState, CallButton, CallLabels, CallState, CartButton,
        CartLabels, ClapButton, ClapLabels, ConnectButton, ConnectLabels, ConnectState,
        CooldownModel, FollowButton, FollowLabels, GenerateButton, GenerateLabels, IconSwapButton,
        LikeButton, MergeButton, MergeLabels, MergeState, PromoCode, PromoLabels, PromoModel,
        PromoStatus, PulseModel, QuantityStepper, RecordButton, RecordLabels, RefreshButton,
        ResendButton, ResendLabels, RestModel, RevealKey, RevealKeyLabels, RevealKeyModel,
        SortButton, SortLabels, SortState, SpinModel, StepperLabels, UndoButton, UndoLabels, Vote,
        VoteButtons, VoteLabels, clock_words, short_count, step_quantity,
    };
    pub use crate::moving_icons::{
        Illustration, IsoKind, IsoScene, MovingGlyph, MovingIcon, Scene,
    };
    pub use crate::nav::{
        Nav, NavDensity, NavGroup, NavItem, NavModel, NavVariant, select_nav_href,
    };
    pub use crate::nav_icon::NavIcon;
    pub use crate::notes::{Note, NoteBlock, NoteStepStatus};
    pub use crate::ops_alarms::{
        Alarm, AlarmCounts, AlarmFilter, AlarmList, AlarmMark, AlarmPriority, AlarmState,
        Annunciator, ConfirmButton, acknowledge_alarm, count_alarms, filter_alarms,
        needs_acknowledge, sort_alarms,
    };
    pub use crate::option_row::{OptionHeading, OptionRow};
    pub use crate::page_tabs::{PageTab, PageTabs, PageTabsLook, PageTabsModel};
    pub use crate::pagination::Pagination;
    pub use crate::persona::{Presence, User, UserSize, derive_initials};
    pub use crate::popconfirm::Popconfirm;
    pub use crate::popover::Popover;
    pub use crate::popup_list::{PopupItem, PopupList};
    pub use crate::progress::{ProgressBar, ProgressCircle, Skeleton, Spinner, SpinnerVariant};
    pub use crate::result_view::{ResultKind, ResultView};
    pub use crate::save_bar::ContextualSaveBar;
    pub use crate::scroll_bar::ScrollBar;
    pub use crate::scroll_fx::{
        BeamStyle, BorderBeam, CornerRibbon, CursorFollower, CursorSparks, CursorSpotlight,
        DismissWay, DragDismiss, DragDismissModel, FooterReveal, ImageTrail, InfiniteLoader,
        LoaderLabels, LoaderState, Magnetic, Magnifier, OverflowList, ParallaxLayers, PointerSpot,
        PullLabels, PullModel, PullToRefresh, RibbonCorner, ScratchCard, ScratchModel, ScrollSpot,
        ScrollStory, ScrollTimeline, SectionStack, StickyStack, SwipeAction, SwipeActions,
        SwipeConfirm, SwipeConfirmModel, SwipeDeck, SwipeDeckLabels, SwipeDeckModel, SwipeModel,
        SwipeSide, SwipeWay, TrailModel, Watermark, ZoomReveal, overflow_fit, swipe_settle,
    };
    pub use crate::scroll_lock::ScrollLock;
    pub use crate::scroll_progress::{ScrollProgress, ScrollProgressEdge, scroll_progress_ratio};
    pub use crate::scroll_to_top::ScrollToTop;
    pub use crate::scroller::{
        ScrollAxis, Scroller, ScrollerModel, marquee_step, scroll_page_target,
    };
    pub use crate::section::{Section, SectionLayout};
    pub use crate::segment_track::{Segment, SegmentTrack};
    pub use crate::shaders::{
        ShaderBackdrop, ShaderCategory, ShaderPreset, ShaderStudio, ShaderSwatch, shader_snippet,
    };
    pub use crate::showcase::{
        AspectRatio, AvatarGroup, Carousel, Rating, StatCard, StepItem, StepState, Steps,
    };
    pub use crate::showcase::{CarouselMode, snap_index};
    pub use crate::sidebar::{Sidebar, SidebarModel, SidebarRow, SidebarSection};
    pub use crate::split::{Split, SplitAxis, SplitModel};
    pub use crate::status_bar::{StatusBar, StatusBarItem};
    pub use crate::status_indicator::{StatusIndicator, StatusSize, StatusState};
    pub use crate::strength::{PasswordStrength, Spoiler, StrengthScore};
    pub use crate::surface::{Banner, BannerVariant, EmptyState};
    pub use crate::tab_bar::{TabBadge, TabBar, TabBarItem};
    pub use crate::tab_group::{GroupedTab, TabGroupSpec, TabGroups};
    pub use crate::tabs::{TabItem, Tabs, TabsModel, TabsVariant};
    pub use crate::tactile::{
        BloomMenu, BloomPetal, CardFolder, DownloadButton, DownloadState, HoldToConfirm,
        MicroAction, MicroActionBar, RankingChart, RankingEntry, WheelPicker, bloom_petal_offsets,
    };
    pub use crate::tag::{Tag, TagSize, WorkflowState};
    pub use crate::teaching_bubble::TeachingBubble;
    pub use crate::text_motion::{
        CurveShape, CurvedText, DecorLook, DecorText, FitText, NearEffect, NearModel, NearText,
        ReadingText, RotatingWord, RotatingWordLabels, RotatingWordModel, SwapWay, TextMark,
        TextMarkKind, TextReveal, TextRevealStyle, TextRevealUnit, TextSwap, curve_place, fit_size,
        near_strength, reading_index, text_stagger,
    };
    pub use crate::titlebar::WindowTitlebar;
    pub use crate::toast::{Toast, ToastPlace, ToastStack, Toasts};
    pub use crate::toolbar::{Toolbar, ToolbarItem};
    pub use crate::tooltip::{Tooltip, TooltipModel};
    pub use crate::tour::{Tour, TourLabels, TourModel, TourStep};
    pub use crate::values::{
        AgoUnit, Countdown, Delta, DeltaLabels, DurationText, FileSize, FileUnits, HashAddress,
        Measure, MiddleTruncate, NameList, NameListLabels, PluralWords, Price, StatNumber, TimeAgo,
        TimeAgoLabels, TimeUnits, Trend, duration_parts, file_size_parts, join_names,
        shorten_middle, split_minor, time_ago, time_ago_next_change,
    };
    pub use crate::visually_hidden::VisuallyHidden;
}

/// Layer 3a — Form controls, inputs, pickers, sliders, and direct-manipulation widgets.
pub mod controls {
    pub use crate::alignment_matrix::{AlignPos, AlignmentMatrix};
    pub use crate::check::{Check, Checkbox, RadioGroup, Switch, SwitchSize};
    pub use crate::check::{RadioButton, RadioSize};
    pub use crate::color_button::{ColorButton, ColorButtonModel};
    pub use crate::color_input::{ColorFormat, ColorInput, ColorInputModel, parse_color_text};
    pub use crate::color_picker::{ColorPicker, Hsv};
    pub use crate::color_wheel::{ColorWheel, angle_from_point};
    pub use crate::combo::{ComboEvent, ComboModel, Combobox};
    pub use crate::date_picker::{
        CalendarLabels, CalendarLevel, CalendarMonth, DateField, DateOrder, DatePicker,
        DatePickerModel, DateValue, Dated, days_in_month, is_leap_year,
    };
    pub use crate::date_range::{DateRange, DateRangeModel, DateRangePicker};
    pub use crate::dates::{
        Clock, ClockModel, ClockPicker, ClockPickerLabels, ClockStage, DatePreset, DatePresets,
        DateTile, DurationInput, DurationModel, DurationUnits, MonthPicker, MonthValue, Period,
        PeriodLabels, PeriodModel, PeriodRange, QuarterPicker, QuarterValue, SlotGroup, TimeSlot,
        TimeSlots, TimeZone, TimeZoneModel, TimeZoneSelect, WeekPicker, WeekStrip, WeekStripModel,
        WeekValue, YearInDays, YearPicker, YearValue, day_of_year, format_duration, offset_words,
        parse_duration, search_zones, week_start_of, weeks_in_year,
    };
    pub use crate::dials::{
        AngleSlider, ArcSlider, BalanceSlider, BandsEvent, BandsModel, Chapter, ColorScale,
        Compass, ContrastCheck, ContrastLabels, CubicBezier, CurveEditor, CurveEvent, CurveLabels,
        CurveModel, Equalizer, HistogramSlider, ImagePalette, JoyPad, MainColor, MeterModel,
        NamedColor, NamedPalette, PadEvent, PadModel, PalettePicker, PeakMeter, RulerEvent,
        RulerModel, RulerSlider, ScrubSlider, ShadeModel, ShadeShape, ShadeWheel, StepSlider,
        StepStop, SwatchGrid, Thermostat, TimelineModel, TimelineScrubber, TrimSlider,
        VerticalFader, WaveSlider, XyPad, bend_bands, color_scale, main_colors, shade_at,
        shade_point, unwrap_heading, wave_track_points,
    };
    pub use crate::dropzone::{FileDropzone, FileDropzoneLabels, UploadFile};
    pub use crate::field::Field;
    pub use crate::filter_bar::{FilterBar, FilterFacet};
    pub use crate::find_bar::{FindBar, FindBarModel};
    pub use crate::gradient_editor::{GradientEditor, GradientStop};
    pub use crate::inline_edit::{InlineEdit, InlineEditModel};
    pub use crate::input_otp::{InputOtp, InputOtpModel};
    pub use crate::knob::{Knob, KnobModel};
    pub use crate::masked::{
        AddressField, AddressKind, AutoWidthInput, CardField, CardKind, CardLabels, CardModel,
        CardPart, Country, ExpandingSearch, ExpandingSearchLabels, ExpandingSearchModel,
        IBAN_LENGTHS, IbanField, InputMask, LimitLabels, LimitedTextArea, MaskedInput, MaskedModel,
        PhoneField, PhoneModel, ScrubNumber, TokenInput, TokenInputModel, Unit, UnitConvert,
        UnitInput, UnitModel, address_version, card_kind, card_kinds, dial_codes, expiry_ok,
        iban_ok, luhn, split_international,
    };
    pub use crate::multi_select::{
        MultiSelect, MultiSelectLabels, MultiSelectModel, MultiSelectOption, toggle_value,
    };
    pub use crate::number_input::{NumberEvent, NumberInput, NumberModel, snap_and_clamp};
    pub use crate::pickers::{
        CascadeNode, Cascader, CascaderLabels, CascaderModel, ChoiceCard, ChoiceCards, FontChoice,
        FontPicker, FontPickerLabels, FontPickerModel, IconItem, IconPicker, IconPickerLabels,
        IconPickerModel, ListBox, ListBoxItem, ListBoxModel, MoodPicker, OptionPills, PersonPicker,
        PersonPickerLabels, PersonPickerModel, PickOption, PickerPerson, RankPicker, Reaction,
        ReactionPicker, ReactionPickerModel, TagChoice, TreeSelect, TreeSelectLabels,
        TreeSelectModel, VariantPicker, cascade_labels, cascade_search, icon_grid_step, list_range,
        list_type_ahead, tree_summary,
    };
    pub use crate::radio_cards::{RadioCard, RadioCards};
    pub use crate::range_slider::{RangeHandle, RangeSlider, RangeSliderEvent, RangeSliderModel};
    pub use crate::search::{SearchBar, SearchMatch, fuzzy_match};
    pub use crate::segmented::Segmented;
    pub use crate::segments::SegmentedModel;
    pub use crate::select::Select;
    pub use crate::shortcut_recorder::{ShortcutChord, ShortcutRecorder, ShortcutRecorderModel};
    pub use crate::signature_pad::{SignatureModel, SignaturePad};
    pub use crate::slider::{Slider, SliderEvent, SliderModel};
    pub use crate::sortable::{SortableItem, SortableList, SortableMove};
    pub use crate::split_button::SplitButton;
    pub use crate::tag_input::TagInput;
    pub use crate::text_input::{TextInput, Textarea};
    pub use crate::theme_switcher::ThemeSwitcher;
    pub use crate::time_field::{DateTimeField, DateTimeValue, TimeField, TimeLabels, TimeValue};
    pub use crate::toggle::{ButtonGroup, Toggle, ToggleGroup, ToggleGroupItem};
    pub use crate::transfer::{Transfer, TransferItem, TransferModel};
}

/// Layer 3b — Data visualization, charts, tables, trees, diffs, logs, and telemetry views.
pub mod dataviz {
    pub use crate::bars::{BarEntrance, BarLayout};
    pub use crate::breakdown_list::{
        BreakdownItem, BreakdownLine, BreakdownList, BreakdownScale, breakdown_lines,
    };
    pub use crate::chart::{BarChart, BarPoint};
    pub use crate::chart_parts::{
        ChartHeader, ChartLegend, ChartStatus, ChartStatusKind, ChartSwatch, LegendEntry,
        SwatchSize, toggle_hidden,
    };
    pub use crate::check_tree::{CheckTree, CheckTreeNode, toggle_check_node};
    pub use crate::data_theme::{
        DataMode, DataTheme, DataThemeProvider, DataVariant, DateFormat, GridLines, SeriesFill,
        ValueFormat, compact_parts, series_color,
    };
    pub use crate::dataviz_charts::{
        Candle, CandlestickChart, FunnelChart, FunnelStage, RadarChart, RadarSeries, StackedBar,
        StackedBarChart, StackedSeries, funnel_conversions, radar_polygon,
    };
    pub use crate::dataviz_ext::{
        DivergingBars, DivergingItem, LineBarChart, LineBarPoint, Treemap, TreemapTile,
        diverging_max_abs, squarify_tiles,
    };
    pub use crate::diff::{Aligned, Comment, DiffMode, DiffModel, Hunk, Side};
    pub use crate::diff_view::{Diff, DiffLabels};
    pub use crate::donut_chart::{PieChart, PieLabels, PieSlice, slice_spans};
    pub use crate::dots::{DotColumns, DotGlobe, GlobeModel, TrendPlot};
    pub use crate::gantt::{GanttChart, GanttTask};
    pub use crate::gauge::{Gauge, Sparkline};
    pub use crate::geo_map::{
        GeoArc, GeoMap, GeoPin, GeoPoint, geo_arc_control, project_equirectangular,
    };
    pub use crate::git_tree::{
        CommitGraphLayout, CommitRowLayout, GitCommit, GitFileStatus, GitRef, GitRefKind,
        GitStatusFile, GitTree, GitTreeLabels, layout_commit_graph,
    };
    pub use crate::heatmap::heat_level;
    pub use crate::heatmap::{ContributionCalendar, bucket_level};
    pub use crate::heatmap_grid::{Heatmap, HeatmapRow};
    pub use crate::json_viewer::{JsonValue, JsonViewer};
    pub use crate::line_chart::{
        ChartZoom, LineChart, LineReference, LineSeries, LineSpan, SeriesMark, TimeAxis,
    };
    pub use crate::log_viewer::{LogEntry, LogLevel, LogViewer, filter_logs};
    pub use crate::meter::LinearGauge;
    pub use crate::meter::{GaugeLabels, filled_ticks};
    pub use crate::metric_card::MetricCard;
    pub use crate::org_chart::{OrgChart, OrgLabels, OrgNode, OrgNodeLayout, layout_org_tree};
    pub use crate::plots::{
        BarRace, BeeswarmPlot, BoxPlot, BulletChart, BulletRow, BumpChart, BumpLine, ChordChart,
        ConfusionMatrix, DensityPlot, DotMatrix, DumbbellPlot, DumbbellRow, FiveNumbers, FlowLink,
        Histogram, MarimekkoChart, MarimekkoColumn, PolarAreaChart, PolarPart, RaceBar, RidgePlot,
        SampleGroup, SankeyChart, ScatterPlot, ScatterPoint, ScatterSeries, StreamChart,
        StreamSeries, SunburstChart, SunburstNode, ViolinPlot, bins_of, density, five_numbers,
        quantile,
    };
    pub use crate::radial_bars::{RadialBars, RadialItem};
    pub use crate::slope_waterfall::{
        BridgeWaterfall, SlopeChart, SlopeItem, WaterfallBar, WaterfallKind, WaterfallStep,
        compute_bridge_steps, slope_bounds,
    };
    pub use crate::table::page_rows;
    pub use crate::table::{CellEdit, Column, Table, TableEdit, TableModel, TableStyle, sort_rows};
    pub use crate::telemetry::{
        CategoryBar, CategorySlice, DeltaBar, Tracker, TrackerSlice, category_cap_summary,
    };
    pub use crate::telemetry_deck::{
        ApiHealthMonitor, HealthCheck, HealthState, NotificationStack, PetalChart, PetalSlice,
        RotationRuler, SectionKind, SectionPreview, StackAlert, TokenDay, TokenModel,
        TokenUsageChart, ViewportPreset, clamp_rotation, filtered_token_totals, p95_latency,
        petal_endpoint, uptime_pct,
    };
    pub use crate::timeline::{Timeline, TimelineItem, TimelineStyle};
    pub use crate::trace_waterfall::{
        TraceLabels, TraceSpan, TraceWaterfall, trace_ticks, trace_total_ms,
    };
    pub use crate::tree::{Expand, FileTree, Load, Tree, TreeModel, TreeMove, TreeNode};
    pub use crate::tree_table::{TreeTable, TreeTableRow};
}

/// Layer 4 — Domain modules: AI & agent elements, chat, editor/studio tools, media, and enterprise
/// workflow assemblies composed from Layers 1–3.
pub mod modules {
    pub use crate::agent_chat::{
        AgentBody, AgentChat, AgentChatWords, AgentContext, AgentEntry, AgentOption, AgentSession,
        AgentTool, Approval, ApprovalChoice, ContextWords, ServerState, SessionSummary, ToolServer,
        TurnStatus,
    };
    pub use crate::agent_studio::{
        CoworkerQueue, CoworkerTask, GenBlock, GenUiRenderer, PlanAnnotator, PlanLine, PlanMark,
        PrototypePinStage, ReviewPin, parse_genui_dsl,
    };
    pub use crate::agent_ui::{
        ReasoningCard, ReasoningStep, ReasoningStepStatus, SearchHit, SourceCitation, ToolCall,
        ToolCallCard, ToolCallWords, ToolDetail, ToolStatus,
    };
    pub use crate::ai_mascot::{AiMascot, MascotPose, MascotState, mascot_pose};
    pub use crate::ai_ops::{
        AgentHandoffCard, AutonomyDial, AutonomyLevel, CheckpointBar, CheckpointEntry,
        CitationSource, ContextAttachment, ContextMeter, ContextSegment, HandoffStatus,
        InlineCitationCard, StackFrame, TestCaseEntry, TestCaseStatus, TestResultsPanel,
        checkpoint_delta_summary, context_utilization_pct, filter_test_cases, fmt_tokens,
        test_pass_rate,
    };
    pub use crate::app_patterns::{
        AnchorToc, BillingCycle, CommentEntry, CommentThread, CommentThreadLabels, NavigationRail,
        NotifFilter, NotificationCenter, NotificationCenterLabels, NotificationItem, PricingTable,
        PricingTableLabels, PricingTier, RailItem, ReactionBar, ReactionItem, SpeedDial,
        SpeedDialAction, TocHeading,
    };
    pub use crate::board::{
        Board, BoardItem, BoardModel, BoardPort, BoardTool, BoardWire, CanvasBox, JoinRule,
        PortFlow, PortSide, ResizeHandle, SnapAxis, SnapGuide, SnapGuides, TransformHandles,
        WireEnd, WireLook, bounds_of, distance_to_line, grid_step, items_in_rect, resize_box,
        route_wire, snap_canvas_box,
    };
    pub use crate::calendar::{
        Calendar, CalendarEntry, CalendarModel, CalendarTime, CalendarView, SNAP_MINUTES,
        days_between, interval_columns, snap_minutes,
    };
    pub use crate::calendar_schedule::{CalendarEvent, CalendarSchedule, ScheduleDay};
    pub use crate::chat_ui::{
        ChatMessage, ConversationItem, EmojiCategory, EmojiItem, EmojiPicker, EmojiPickerModel,
        FormErrorItem, FormErrorSummary, MessageRole, TypingIndicator, VoiceState, VoiceVariant,
        VoiceVisualizer, WorkingIndicator, default_emojis, filter_emojis, voice_bar_levels,
    };
    pub use crate::code_editor::{CodeEditor, IndentStyle, matching_bracket};
    pub use crate::command::{
        Command, CommandAsk, CommandGroup, CommandItem, CommandModel, CommandPalette,
    };
    pub use crate::commerce_nav::{
        FeatureMatrix, FeatureMatrixLabels, MarqueeItem, MarqueeStrip, MatrixCell, MatrixRow,
        MatrixTier, PaymentMethodCard, QuestionKind, QuestionStep, Questionnaire, SavedCard,
        TeamMember, TeamRole, TeamRoster, card_chip, filter_team_members, mask_card_last4,
        questionnaire_progress_pct,
    };
    pub use crate::compare_slider::CompareSlider;
    pub use crate::composer::{Attachment, Composer, ComposerEvent, ComposerModel, Outgoing};
    pub use crate::desktop_pro::{
        AiModelSpec, ApiKeyEntry, ApiKeyManager, BentoCell, BentoGrid, ChangeKind, ChangelogEntry,
        ChangelogFeed, ModelMenu, ModelSelector, UsageMeter, UsageQuota, WorkspaceOption,
        WorkspaceSwitcher, mask_api_key, usage_ratio_and_tone,
    };
    pub use crate::document_meta::DocumentMeta;
    pub use crate::enterprise::{
        CronBuilder, Currency, CurrencyInput, PinPad, QueryBuilder, QueryCombinator, QueryRule,
        Wizard, WizardStep, describe_cron, format_currency, format_query,
    };
    pub use crate::fieldset::Fieldset;
    pub use crate::form::{Form, FormDensity, FormField, FormModel, form_rows};
    pub use crate::hotkey_sheet::{HotkeyBinding, HotkeyGroup, HotkeySheet, filter_hotkeys};
    pub use crate::image_zoom::ImageZoom;
    pub use crate::inspector::{Inspector, InspectorRow, InspectorSection};
    pub use crate::kanban::{KanbanBoard, KanbanCard, KanbanColumn, KanbanMove, apply_kanban_move};
    pub use crate::mascot_panel::MascotPanel;
    pub use crate::mdx::Mdx;
    pub use crate::media::{LevelMeter, MediaControls, MediaEvent, MediaLabels, MediaModel};
    pub use crate::media::{MediaPlayer, stage_aspect};
    pub use crate::media_upload::{MediaItem, MediaUpload, MediaUploadModel, grid_drop_index};
    pub use crate::media_view::{Media, MediaShows, media_shows};
    pub use crate::mega_menu::{
        MegaCard, MegaGroup, MegaLink, MegaMenu, MegaMenuModel, MegaSection,
    };
    pub use crate::motion_kit::{
        CardStack, DrilldownAction, DrilldownPanel, DrilldownView, ExpandableToolbar, OrbitDiagram,
        OrbitNode, PopoverForm, PopoverFormOption, PopoverFormState, StackCardItem, ToolbarSection,
        card_stack_offset, orbit_node_position,
    };
    pub use crate::node_graph::{GraphEdge, GraphNode, NodeGraph, NodeGraphModel};
    pub use crate::notebook::{
        CellKind, CellOutput, Notebook, NotebookCell, NotebookLabels, NotebookModel,
    };
    pub use crate::og_card::{OgCard, OgData, OgDirection, OgPart, OgSize, og_host};
    pub use crate::page::Page;
    pub use crate::pr_review::{
        IssueDetail, IssueDetailLabels, IssueItem, IssueList, IssueListLabels, IssuePriority,
        IssueState, PrChangedFile, PrCheck, PrCheckState, PrReview, PrReviewComment,
        PrReviewLabels, PrReviewer, PrStatus, PrTab,
    };
    pub use crate::prompt_grid::{PromptCard, PromptGrid};
    pub use crate::rich_text_editor::{
        RichAction, RichFormat, RichLayout, RichTextEditor, RichTextModel, RichTextToolbar,
        apply_rich_action, rich_format,
    };
    pub use crate::router::{Route, RouteTarget, Router};
    pub use crate::scene3d::{Mesh, OrbitCamera, Scene3D, Vec3};
    pub use crate::schema::{Schema, SchemaKind};
    pub use crate::schematic::{
        PartShape, PartState, Schematic, SchematicLine, SchematicModel, SchematicPart, route_line,
    };
    pub use crate::settings::SettingsBlocks;
    pub use crate::settings::{SettingsCard, SettingsRow, Swatch, SwatchPicker};
    pub use crate::social::{
        ShareButton, ShareTarget, ShareVia, SocialLink, SocialLinks, encode_uri_component,
        share_intent,
    };
    pub use crate::storefront::{
        ActivityEntry, ActivityFeed, AgentStep, AgentStepLabels, AgentSteps, AnnouncementBar,
        AnnouncementLabels, AnswerActions, AnswerLabels, ApprovalCard, ApprovalLabels,
        BoardingPass, CardBrand, CardFace, CartLine, CartList, CartListLabels, ChecklistItem,
        ChecklistLabels, CheckoutLabels, CheckoutStep, CheckoutSteps, Coupon, CouponLabels,
        DiffFile, DiffSummary, DiffSummaryLabels, FaqBlock, FaqEntry, GiftCard, InviteBlock,
        InviteLabels, Invitee, Metric, MetricGrid, Money, NewsletterForm, NewsletterLabels,
        NewsletterState, OnboardingChecklist, OrderRow, OrderStage, OrderSummary, OrderTracker,
        PassField, PayMethod, PaymentCard, PaymentCardLabels, PaymentMethods, PlanCard, PlanLabels,
        ProductCard, ProductCardLabels, ProductColor, ProductGallery, ProductGalleryLabels,
        ProductGalleryModel, ProfileHeader, ProfileStat, PromptSuggestions, Quote, QuoteCard,
        QuoteCarousel, QuoteCarouselLabels, QuoteWall, QuoteWallModel, Receipt, ReceiptLine,
        ReviewCard, ReviewCardLabels, ReviewScore, ReviewScoreLabels, RunStep, SiteStep,
        SourceLink, SourceStack, StatFigure, StatsBand, StepsBlock, StockLabels, StockLevel,
        TeamGrid, TeamPerson, TicketStub, Verdict, card_groups, looks_like_email, review_average,
    };
    pub use crate::studio_collab::{
        MediaAsset, MediaKind, MediaLibrary, MediaViewMode, PeerCursor, PeerCursorData,
        PeerCursorStage, PhotoViewer, PhotoViewerItem, PhotoViewerLabels, Scrubber, ScrubberBlock,
        ScrubberModel, ScrubberTrack, filter_media_assets, fmt_timecode, scrub_snap,
    };
    pub use crate::style_overlay::StyleOverlay;
    pub use crate::style_panel::{
        AccentColor, BorderStyle, GradientColor, LoopRate, NeutralColor, Scaling, SolidStyle,
        StylePanel, StyleSettings, StyleWords, Transitions,
    };
    pub use crate::submit_button::SubmitButton;
    pub use crate::suggest::{Suggest, SuggestEvent, SuggestModel, Suggestion, Trigger};
    pub use crate::terminal::{Terminal, TerminalLine, TerminalModel};
    pub use crate::tile_map::{
        BundledTiles, Cluster, MapView, TILE_SIZE, TileId, TileMap, cluster, lonlat_to_px,
        parse_tile_name, px_to_lonlat, visible_tiles,
    };
    pub use crate::tokens_suite::{
        DesignSystemGallery, LedgerEntry, LedgerStatus, McpCatalogCard, McpToolSpec, SystemProfile,
        TokenGroup, TokenParityTable, TokenVariable, TransactionLedger, ledger_net_total,
        token_parity_counts,
    };
    pub use crate::waveform::{Waveform, fmt_mmss};
    pub use crate::workspace::{
        Workspace, WorkspaceHost, WorkspaceLabels, WorkspaceModel, WorkspaceTab,
    };
    pub use crate::zoom_pan::{ZoomPan, ZoomPanModel};
}

/// Layer 5 — Full composed page blocks and application templates built from Layers 1–4.
pub mod blocks {
    pub use crate::showcase_blocks::{
        CtaBanner, CtaBannerLabels, CtaLayout, DeckSlide, DirectoryItem, FooterBlock, FooterColumn,
        LogoCloud, ResourceDirectory, ShowcaseStep, SlideDeckPreview, SplitShowcase, Testimonial,
        TestimonialGrid, filter_directory,
    };
    pub use crate::showcase_blocks::{FamilyProduct, family_siblings};
    pub use crate::templates::{
        AuthCard, AuthCardLabels, AuthMode, AuthProvider, DashboardBlock, DashboardKpi,
        HeroSection, HeroStat, OnboardingBlock, OnboardingLabels, OnboardingRole,
        SettingsPageBlock, SettingsTab,
    };
}
