//! Single-crate facade for **Weft** — a fast, `#![forbid(unsafe_code)]` Rust UI toolkit.
//!
//! Enable optional capabilities through Cargo features:
//! - `kit`: ready-made accessible UI components (`weft::kit`).
//! - `md`: streaming Markdown, syntax highlighting, and diagrams (`weft::md`).
//! - `genui`: streaming generative UI DSL, schema registry, reactive store, and wire interop (`weft::genui`).
//! - `media`: native video, audio playback, and microphone recording (`AVFoundation` / `MediaFoundation` / Web).
//! - `tsp`: Terminal Surface Protocol, VT500/ANSI screen, and ShellViz model (`weft::tsp`).
//! - `full`: enables `kit`, `md`, `genui`, `media`, and `tsp`.
//!
//! ```no_run
//! use weft::prelude::*;
//!
//! struct App { on: bool }
//!
//! fn view(s: &App, cx: &Cx) -> El<App> {
//!     let c = &cx.theme().colors;
//!     col().fill(c.page).align(Align::Center).justify(Justify::Center).gap(12.0)
//!         .child(text(if s.on { "On" } else { "Off" }).color(c.text_strong))
//!         .child(text("Toggle").key("toggle").on_press(|s: &mut App| s.on = !s.on))
//! }
//!
//! fn main() -> Result<(), String> {
//!     weft::run("hello", (320.0, 200.0), App { on: false }, view)
//! }
//! ```

#![forbid(unsafe_code)]

pub use weft_core::*;

/// Ready-made accessible components built on Weft's theme tokens (enabled by the `kit` feature).
#[cfg(feature = "kit")]
pub use weft_kit as kit;

/// Streaming Markdown, syntax highlighting, and diagram rendering (enabled by the `md` feature).
#[cfg(feature = "md")]
pub use weft_md as md;

/// Terminal Surface Protocol, VT500/ANSI screen, and ShellViz presentation model (enabled by the
/// `tsp` feature).
#[cfg(feature = "tsp")]
pub use weft_tsp as tsp;

/// Streaming generative UI DSL, schema registry, reactive store, and wire interop (enabled by the
/// `genui` feature).
#[cfg(feature = "genui")]
pub use weft_genui as genui;

/// Common types, layout builders, and widgets for everyday Weft applications.
pub mod prelude {
    pub use weft_core::{
        Act, Align, Args, Builtin, Color, ColorExt, CornerStyle, Cx, Density, Edges, El, Family,
        Gradient, ImageFit, Justify, Key, KeyEvent, Mods, Picture, Point, Rect, Role, Runtime,
        RuntimeCore, Scheme, SchemeChoice, ScrollState, Shadow, Side, Size, Span, SpringSpec,
        Theme, Track, Transition, Window, col, disclosure, el, icon, image, list, memo, motion,
        overlay, path, rich, row, run, run_with, span, text, text_area, text_field, wrap_row,
    };

    #[cfg(feature = "kit")]
    pub use weft_kit::{
        Accordion, AccordionItem, AlertDialog, AspectRatio, Avatar, AvatarGroup, Banner,
        BannerVariant, BarChart, BarPoint, Button, ButtonGroup, ButtonSize, ButtonVariant,
        CalendarMonth, Card, CardStyle, Carousel, CheckTree, CheckTreeNode, Checkbox, CodeBlock,
        CodeEditor, Collapsible, ColorFormat, ColorInput, ColorInputModel, ColorPicker, Command,
        CommandGroup, CommandItem, CommandModel, CommandPalette, ContextMenu, ContextMenuModel,
        ContributionCalendar, CopyButton, DateField, DateOrder, DatePicker, DatePickerModel,
        DateTimeField, DateTimeValue, DateValue, Dated, DescriptionList, DescriptionRow, Dialog,
        DisclosureState, Divider, Dock, DockItem, EmptyState, FileDropzone, FilterBar, FilterFacet,
        FindBar, FindBarModel, Grip, GroupedTab, Heading, Hsv, ImageZoom, InputOtp, InputOtpModel,
        InputShell, InputSize, Inspector, InspectorRow, InspectorSection, Kbd, KbdVariant, Knob,
        KnobModel, LineChart, LineMark, LineNumberGutter, LineSelection, LineSeries, LinearGauge,
        Link, LinkUnderline, LinkVariant, List, ListItem, ListNav, MenuOption, Menubar,
        MenubarMenu, MenubarModel, MultiSelect, MultiSelectModel, MultiSelectOption, Note,
        NoteBlock, NoteStepStatus, NumberEvent, NumberInput, NumberModel, OptionRow, Pagination,
        PasswordStrength, PieChart, PieSlice, Popover, PopupItem, PopupList, ProgressBar,
        ProgressCircle, RadioCard, RadioCards, RadioGroup, RangeSlider, RangeSliderModel, Rating,
        RollingText, RovingAxis, RovingFocus, RovingOutcome, ScrollBar, SearchBar, SearchMatch,
        Segment, SegmentTrack, Segmented, Select, SettingsCard, SettingsRow, Sheet, ShortcutChord,
        ShortcutRecorder, ShortcutRecorderModel, Sidebar, Skeleton, Slider, SortableItem,
        SortableList, SortableMove, Spinner, SpinnerVariant, Split, SplitAxis, Spoiler, StatCard,
        StatusBar, StatusBarItem, StatusIndicator, StatusSize, StatusState, StepItem, StepState,
        Steps, StrengthScore, Swatch, SwatchPicker, Switch, SwitchSize, TabGroupSpec, TabGroups,
        Tabs, TabsVariant, Tag, TagInput, TagSize, Text, TextInk, TextInput, Textarea, TimeField,
        TimeLabels, TimeValue, Timeline, TimelineItem, ToastStack, Toggle, ToggleGroup,
        ToggleGroupItem, Tooltip, TooltipModel, TreeTable, TreeTableRow, TypeSize, TypeWeight,
        UploadFile, WindowTitlebar, WorkflowState, ZoomPan, ZoomPanModel, fuzzy_match,
    };

    #[cfg(feature = "kit")]
    pub use weft_kit::{
        BreakdownItem, BreakdownList, ColorButton, ColorButtonModel, DataTheme, DataThemeProvider,
        Fieldset, Form, FormField, FormModel, Heatmap, HeatmapRow, RadioButton, SubmitButton,
    };

    #[cfg(feature = "md")]
    pub use weft_md::Markdown;
}
