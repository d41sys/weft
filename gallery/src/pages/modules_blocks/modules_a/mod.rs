//! The first half of Modules: code, command and navigation modules, chat and AI, social, the
//! spatial modules (map, canvas, scene, graphs) and the app modules (calendar, editors, media,
//! inspectors, boards and alarms). Each page is a `DocPage` of its catalog entry.

mod apps;
mod chat;
mod code;
mod live_tiles;
mod navigation;
mod social;
mod spatial;

pub use live_tiles::go_online;

use std::rc::Rc;

use weft::{Cx, El, Shortcuts};
use weft_kit::{
    Alarm, AlarmFilter, AlarmPriority, AlarmState, ApiKeyEntry, BoardItem, BoardModel,
    BundledTiles, CalendarEntry, CalendarModel, CalendarTime, CanvasBox, CommandModel,
    ComposerModel, DateValue, DocumentMeta, GeoPoint, IssueItem, IssuePriority, IssueState,
    KanbanColumn, LineSelection, MapView, MascotState, MediaItem, MediaKind, MediaUploadModel,
    MediaViewMode, MegaMenuModel, Mesh, ModelMenu, NotebookModel, OrbitCamera, ReactionItem,
    RichTextEditor, RichTextModel, SliderModel, TerminalLine, TerminalModel, Tone, VoiceState,
    WorkspaceModel, WorkspaceTab,
};
use weft_md::Markdown;

use crate::App;

/// The demo models of these pages: `App::modules_blocks.modules_a`.
pub struct ModulesAState {
    // CodeBlock
    pub code_copied: Option<String>,
    pub code_tab: usize,
    pub code_lines: LineSelection,
    pub code_expanded: bool,
    // Kbar
    pub command: CommandModel,
    pub palette: CommandModel,
    pub palette_asks: CommandModel,
    pub palette_preview: CommandModel,
    pub command_last: String,
    // MegaMenu
    pub mega: MegaMenuModel,
    pub mega_last: String,
    // HeadingNav, HeadingLink
    pub toc_active: String,
    pub heading_copied: String,
    // Chat
    pub composer: ComposerModel,
    pub sent: Vec<String>,
    /// The assistant is answering what was sent: the composer offers Stop.
    pub replying: bool,
    /// How many words of the streamed reply are written.
    pub stream: usize,
    pub conversation: String,
    pub typing: bool,
    pub working: bool,
    pub voice: VoiceState,
    pub workspace: WorkspaceModel,
    pub mascot: MascotState,
    pub mascot_level: f32,
    pub panel_dismissed: bool,
    // Social
    pub reactions: Vec<ReactionItem>,
    pub share_open: bool,
    /// The icon-only share button whose menu is open.
    pub share_icon: Option<&'static str>,
    pub share_copied: Option<String>,
    pub share_last: String,
    pub social_last: String,
    // Spatial
    pub map_view: MapView,
    pub map_tiles: BundledTiles,
    pub map_live: live_tiles::LiveTiles,
    pub map_selected: Option<String>,
    pub board: BoardModel,
    pub board_changes: usize,
    pub transform: CanvasBox,
    pub camera: OrbitCamera,
    /// The spinning cube's own camera: spin moves its yaw.
    pub spin_camera: OrbitCamera,
    pub mesh: usize,
    pub meshes: [Rc<Mesh>; 3],
    pub graph: weft_kit::NodeGraphModel,
    pub schematic: weft_kit::SchematicModel,
    // Apps
    pub calendar: CalendarModel,
    pub calendar_last: String,
    pub rich: RichTextModel,
    pub rich_split: RichTextModel,
    pub media_query: String,
    pub media_kind: Option<MediaKind>,
    pub media_view: MediaViewMode,
    pub media_selected: Vec<String>,
    pub upload: MediaUploadModel,
    pub upload_next: usize,
    pub mdx: Markdown<App>,
    pub mdx_math: Markdown<App>,
    pub mdx_last: String,
    pub math_copied: String,
    pub meta: DocumentMeta,
    pub meta_applied: DocumentMeta,
    pub editor: String,
    pub notebook: NotebookModel,
    pub terminal: TerminalModel,
    pub inspector_filter: String,
    pub inspector_closed: Vec<String>,
    pub opacity: SliderModel,
    pub visible: bool,
    pub blend: usize,
    pub kanban: Vec<KanbanColumn>,
    pub kanban_last: String,
    pub issues: Vec<IssueItem>,
    pub issue_selected: Option<String>,
    pub alarms: Vec<Alarm>,
    pub alarm_filter: AlarmFilter,
    pub api_keys: Vec<ApiKeyEntry>,
    pub api_copied: Option<String>,
    pub api_created: usize,
    pub model: String,
    pub model_menu: ModelMenu,
    pub loudness: SliderModel,
}

/// This slice's state, from a handler's `&mut App`.
fn st(s: &mut App) -> &mut ModulesAState {
    &mut s.modules_blocks.modules_a
}

/// The OSM tiles the gallery bundles: zooms 0 to 2 of the whole world.
fn osm_tiles() -> BundledTiles {
    macro_rules! tiles {
        ($($name:literal),* $(,)?) => {
            BundledTiles::new([$(($name, include_bytes!(concat!("../../../../assets/osm/", $name)) as &'static [u8])),*])
        };
    }
    tiles!(
        "0-0-0.png",
        "1-0-0.png",
        "1-0-1.png",
        "1-1-0.png",
        "1-1-1.png",
        "2-0-0.png",
        "2-0-1.png",
        "2-0-2.png",
        "2-0-3.png",
        "2-1-0.png",
        "2-1-1.png",
        "2-1-2.png",
        "2-1-3.png",
        "2-2-0.png",
        "2-2-1.png",
        "2-2-2.png",
        "2-2-3.png",
        "2-3-0.png",
        "2-3-1.png",
        "2-3-2.png",
        "2-3-3.png",
    )
}

impl Default for ModulesAState {
    fn default() -> ModulesAState {
        let mut workspace = WorkspaceModel::new();
        workspace.open_tab(WorkspaceTab::new("plan", "plan.md").icon(weft::Builtin::File));
        workspace.open_tab(WorkspaceTab::new("main", "main.rs").icon(weft::Builtin::CodeXml));
        workspace.open_tab(
            WorkspaceTab::new("notes", "notes.txt")
                .icon(weft::Builtin::File)
                .closable(true),
        );
        workspace.select("plan");
        workspace.sidebar.set_size(180.0);
        workspace.inspector.set_size(220.0);
        let day = |d: u8| DateValue::new(2026, 12, d);
        let at = |d: u8, h: u8, m: u8| CalendarTime::new(day(d), h, m);
        let mut mdx = code::mdx_markdown();
        mdx.set(code::MDX_SOURCE);
        let mut mdx_math = code::mdx_markdown().key("mdx-math-doc");
        mdx_math.set(code::MDX_MATH_SOURCE);
        ModulesAState {
            code_copied: None,
            code_tab: 0,
            code_lines: LineSelection::range(2, 3),
            code_expanded: false,
            command: CommandModel::new(),
            palette: CommandModel::new(),
            palette_asks: CommandModel::new(),
            palette_preview: CommandModel::new(),
            command_last: "Nothing run yet".into(),
            mega: MegaMenuModel::new(),
            mega_last: "No link chosen".into(),
            toc_active: "install".into(),
            heading_copied: "No link copied".into(),
            composer: ComposerModel::new(),
            sent: Vec::new(),
            replying: false,
            stream: chat::STREAM_START,
            conversation: "design".into(),
            typing: true,
            working: true,
            voice: VoiceState::Listening,
            workspace,
            mascot: MascotState::Idle,
            mascot_level: 0.5,
            panel_dismissed: false,
            reactions: vec![
                ReactionItem::new("like", "Like", weft::Builtin::ThumbsUp, 12, true),
                ReactionItem::new("love", "Love", weft::Builtin::Heart, 4, false),
                ReactionItem::new("party", "Celebrate", weft::Builtin::Gift, 2, false),
                ReactionItem::new("idea", "Insightful", weft::Builtin::Sparkle, 0, false),
            ],
            share_open: false,
            share_icon: None,
            share_copied: None,
            share_last: "Not shared yet".into(),
            social_last: "No profile opened".into(),
            map_view: MapView::new(GeoPoint::new(30.0, 10.0), 1.0).range(0.0, 6.0),
            map_tiles: osm_tiles(),
            map_live: Default::default(),
            map_selected: None,
            board: BoardModel::new(vec![
                BoardItem::new("title", "Title", CanvasBox::new(60.0, 60.0, 200.0, 64.0)),
                BoardItem::new("photo", "Photo", CanvasBox::new(320.0, 60.0, 180.0, 130.0)),
                BoardItem::new("note", "Note", CanvasBox::new(60.0, 170.0, 160.0, 90.0)),
            ]),
            board_changes: 0,
            transform: CanvasBox::new(140.0, 70.0, 160.0, 100.0),
            camera: OrbitCamera::new(35.0, 25.0, 4.0),
            spin_camera: OrbitCamera::new(35.0, 25.0, 4.0),
            mesh: 0,
            meshes: [
                Rc::new(Mesh::torus(1.0, 0.38, 32, 16)),
                Rc::new(Mesh::icosphere(1.2, 2)),
                Rc::new(Mesh::cube(1.6)),
            ],
            graph: spatial::graph(),
            schematic: weft_kit::SchematicModel::new(spatial::schematic_parts()),
            calendar: CalendarModel::new(
                day(8),
                vec![
                    CalendarEntry::new("standup", "Standup", at(8, 9, 30), at(8, 10, 0)),
                    CalendarEntry::new("review", "Design review", at(8, 11, 0), at(8, 12, 30))
                        .tone(Tone::Accent),
                    CalendarEntry::new("lunch", "Lunch with Ana", at(9, 12, 0), at(9, 13, 0))
                        .tone(Tone::Success),
                    CalendarEntry::new("ship", "Release 2.4", at(10, 15, 0), at(10, 16, 0))
                        .tone(Tone::Warning),
                    CalendarEntry::new("retro", "Retro", at(11, 14, 0), at(11, 15, 0)),
                    CalendarEntry::new("oncall", "On-call handover", at(15, 10, 0), at(15, 11, 0))
                        .tone(Tone::Danger),
                    CalendarEntry::new("offsite", "Team offsite", at(16, 9, 0), at(18, 17, 0))
                        .tone(Tone::Success),
                    CalendarEntry::new("conf", "RustConf", at(19, 9, 0), at(22, 18, 0))
                        .tone(Tone::Warning),
                ],
            ),
            calendar_last: "Nothing changed".into(),
            rich: RichTextModel::new(
                "# Release notes\n\nThe **canvas** snaps to edges, and the *map* draws bundled tiles.\n\n- Faster startup\n- Smaller binary\n",
            ),
            rich_split: RichTextModel::new(
                "## Meeting\n\nShip on **Friday**; see `CHANGELOG.md`.\n\n> Keep the scope small.\n",
            ),
            media_query: String::new(),
            media_kind: None,
            media_view: MediaViewMode::Grid,
            media_selected: vec!["hero".into()],
            upload: MediaUploadModel::new(vec![
                MediaItem::new("world", "world.png", apps::tile_picture(0)),
                MediaItem::new("europe", "europe.png", apps::tile_picture(1)),
            ]),
            upload_next: 2,
            mdx,
            mdx_math,
            mdx_last: "No link followed".into(),
            math_copied: "Press Copy TeX to copy an equation".into(),
            meta: DocumentMeta::new("Quarterly plan")
                .file("/Users/ana/Documents/plan.md")
                .edited(true)
                .badge("3"),
            meta_applied: DocumentMeta::new(""),
            editor: code::EDITOR_SOURCE.into(),
            notebook: code::default_notebook(),
            terminal: TerminalModel::with_lines([
                TerminalLine::command("cargo build"),
                TerminalLine::output("   Compiling weft-kit v0.1.0"),
                TerminalLine::toned(Tone::Success, "    Finished dev profile in 4.2s"),
            ]),
            inspector_filter: String::new(),
            inspector_closed: Vec::new(),
            opacity: SliderModel::new(0.8),
            visible: true,
            blend: 0,
            kanban: apps::kanban_columns(),
            kanban_last: "No card moved".into(),
            issues: vec![
                IssueItem::new("WFT-523", "Add GitTree, PrReview, and sprint issue planning")
                    .state(IssueState::InReview)
                    .priority(IssuePriority::High)
                    .description("Provide first-class commit DAG visualization, pull request review tabs with inline code suggestions, and project planning issue lists.")
                    .assignee("Devon Park")
                    .milestone("Sprint 14")
                    .estimate("5pt")
                    .label("feat", Tone::Accent)
                    .label("devtools", Tone::Neutral)
                    .comments(4),
                IssueItem::new("WFT-524", "Expose LaTeX math in MDX and build interactive Notebook")
                    .state(IssueState::InProgress)
                    .priority(IssuePriority::Urgent)
                    .description("Combine pure-Rust TeX layout with MDX tags and add a multi-cell computational notebook supporting code, Markdown+LaTeX, tables, and JSON outputs.")
                    .assignee("Mara Chen")
                    .milestone("Sprint 14")
                    .estimate("8pt")
                    .label("math", Tone::Warning)
                    .label("mdx", Tone::Accent)
                    .comments(2),
                IssueItem::new("WFT-518", "Translation-invariant GPU path mask caching")
                    .state(IssueState::Done)
                    .priority(IssuePriority::High)
                    .description("Reuse rasterized vector path masks across smooth scroll translations so LineChart and Board stay at 120 FPS.")
                    .assignee("Hana Sato")
                    .milestone("Sprint 13")
                    .estimate("3pt")
                    .label("perf", Tone::Success)
                    .comments(6),
                IssueItem::new("WFT-529", "Keyboard triage shortcuts for backlog grooming")
                    .state(IssueState::Todo)
                    .priority(IssuePriority::Medium)
                    .description("Allow single-key state transitions and priority reassignment from the focused issue row.")
                    .milestone("Sprint 15")
                    .estimate("2pt")
                    .label("ux", Tone::Neutral),
            ],
            issue_selected: Some("WFT-523".into()),
            alarms: vec![
                Alarm::new(
                    "pt-101",
                    "PT-101",
                    "Reactor pressure high",
                    AlarmPriority::Emergency,
                    AlarmState::ActiveUnack,
                )
                .area("Reactor")
                .value("18.4 bar")
                .timestamp("09:41:07"),
                Alarm::new(
                    "tt-204",
                    "TT-204",
                    "Coolant temperature",
                    AlarmPriority::High,
                    AlarmState::ActiveAck,
                )
                .area("Cooling")
                .value("86 °C")
                .timestamp("09:38:52"),
                Alarm::new(
                    "lt-310",
                    "LT-310",
                    "Tank level low",
                    AlarmPriority::Medium,
                    AlarmState::ClearedUnseen,
                )
                .area("Storage")
                .value("12 %")
                .timestamp("09:12:30"),
                Alarm::new(
                    "ft-420",
                    "FT-420",
                    "Feed flow",
                    AlarmPriority::Low,
                    AlarmState::Normal,
                )
                .area("Feed")
                .value("4.1 m³/h")
                .timestamp("08:55:03"),
            ],
            alarm_filter: AlarmFilter::All,
            api_keys: vec![
                ApiKeyEntry::new(
                    "prod",
                    "Production",
                    "sk-live-4f9a2c71e0b3d8",
                    "Read & write",
                    "2 min ago",
                ),
                ApiKeyEntry::new(
                    "ci",
                    "CI runner",
                    "sk-test-81bd03aa5c6e2f",
                    "Read only",
                    "Yesterday",
                ),
            ],
            api_copied: None,
            api_created: 0,
            model: "opus".into(),
            model_menu: ModelMenu::default(),
            loudness: SliderModel::new(0.65),
        }
    }
}

/// The doc page of the entry `id` when it is in this slice.
pub fn page(id: &str, s: &App, cx: &Cx) -> Option<El<App>> {
    Some(match id {
        "code-block" => code::code_block(s, cx),
        "kbar" => navigation::kbar(s, cx),
        "mega-menu" => navigation::mega_menu(s, cx),
        "heading-nav" => navigation::heading_nav(s, cx),
        "heading-link" => navigation::heading_link(s, cx),
        "chat-message" => chat::chat_message(s, cx),
        "composer" => chat::composer(s, cx),
        "conversation-item" => chat::conversation_item(s, cx),
        "typing-indicator" => chat::typing_indicator(s, cx),
        "workspace" => chat::workspace(s, cx),
        "ai-mascot" => chat::ai_mascot(s, cx),
        "mascot-panel" => chat::mascot_panel(s, cx),
        "working-indicator" => chat::working_indicator(s, cx),
        "voice-visualizer" => chat::voice_visualizer(s, cx),
        "reaction-bar" => social::reaction_bar(s, cx),
        "share-button" => social::share_button(s, cx),
        "social-links" => social::social_links(s, cx),
        "map" => spatial::map(s, cx),
        "canvas" => spatial::canvas(s, cx),
        "scene" => spatial::scene(s, cx),
        "calendar" => apps::calendar(s, cx),
        "rich-text-editor" => apps::rich_text_editor(s, cx),
        "media-library" => apps::media_library(s, cx),
        "media-upload" => apps::media_upload(s, cx),
        "mdx" => code::mdx(s, cx),
        "meta" => code::meta(s, cx),
        "schema" => code::schema(s, cx),
        "code-editor" => code::code_editor(s, cx),
        "terminal" => code::terminal(s, cx),
        "inspector" => apps::inspector(s, cx),
        "node-graph" => spatial::node_graph(s, cx),
        "schematic" => spatial::schematic(s, cx),
        "kanban-board" => apps::kanban_board(s, cx),
        "annunciator" => apps::annunciator(s, cx),
        "api-key-manager" => apps::api_key_manager(s, cx),
        "model-selector" => apps::model_selector(s, cx),
        _ => return None,
    })
}

/// What the page of `id` lays over the window: a Kbar palette while it is open.
pub fn overlays(id: &str, s: &App, cx: &Cx) -> Vec<El<App>> {
    match id {
        "kbar" => navigation::palettes(s, cx),
        _ => Vec::new(),
    }
}

/// The Rich text editor page's Cmd+B, Cmd+I and Cmd+K.
pub fn shortcuts(keys: Shortcuts<App>) -> Shortcuts<App> {
    RichTextEditor::shortcuts(keys, "rich-editor", |s: &mut App| {
        &mut s.modules_blocks.modules_a.rich
    })
}
