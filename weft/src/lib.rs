//! Single-crate facade for **Weft** — a fast, `#![forbid(unsafe_code)]` Rust UI toolkit.
//!
//! Enable optional capabilities through Cargo features:
//! - `kit`: ready-made accessible UI components (`weft::kit`).
//! - `md`: streaming Markdown, syntax highlighting, and diagrams (`weft::md`).
//! - `media`: native video, audio playback, and microphone recording (`AVFoundation` / `MediaFoundation` / Web).
//! - `full`: enables `kit`, `md`, and `media`.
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
        Accordion, AccordionItem, AlertDialog, AspectRatio, Avatar, AvatarGroup, Badge, Banner,
        BarChart, BarPoint, Button, ButtonGroup, CalendarMonth, Callout, Canvas, Card, Carousel,
        CheckTree, CheckTreeNode, Checkbox, Chip, CodeEditor, CodeView, Collapsible, ColorFormat,
        ColorInput, ColorInputModel, ColorPicker, Command, CommandGroup, CommandItem, CommandModel,
        CommandPalette, ContextMenu, ContextMenuModel, CopyButton, DateField, DateOrder,
        DatePicker, DatePickerModel, DateTimeField, DateTimeValue, DateValue, DescriptionList,
        DescriptionRow, Dialog, DisclosureState, Divider, Dock, DockItem, DonutChart, DonutSlice,
        Drawer, EmptyState, FileDropzone, FilterBar, FilterFacet, FindBar, FindBarModel, Grip,
        GroupedTab, Heatmap, HourCycle, Hsv, ImageZoom, InputGroup, InputOtp, InputOtpModel,
        InputSize, Inspector, InspectorRow, InspectorSection, Keybind, KeybindVariant, Knob,
        KnobModel, LineChart, LineMark, LineNumberGutter, LineSelection, LineSeries, Link,
        LinkUnderline, LinkVariant, List, ListItem, ListNav, Loader, Menubar, MenubarMenu,
        MenubarModel, Meter, MultiSelect, MultiSelectModel, MultiSelectOption, Note, NoteBlock,
        NoteStepStatus, NumberField, NumberFieldModel, Pagination, PasswordStrength, Popover,
        PopupItem, PopupList, ProgressBar, ProgressCircle, Radar, RadioCard, RadioCards,
        RadioGroup, RangeSlider, RangeSliderModel, Rating, RollingText, RovingAxis, RovingFocus,
        RovingOutcome, ScrollBar, SearchBar, SearchMatch, Segmented, Select, SettingsCard,
        SettingsRow, Sheet, ShortcutChord, ShortcutRecorder, ShortcutRecorderModel, Sidebar,
        Skeleton, Slider, SortableItem, SortableList, SortableMove, Spinner, Split, SplitAxis,
        SplitPane, Spoiler, StatCard, StatusBar, StatusBarItem, StepItem, StepState, Steps,
        StrengthScore, Swatch, SwatchPicker, Switch, SwitchSize, TabGroupSpec, TabGroups, Tabs,
        TagInput, TextInput, Textarea, TimeField, TimeValue, Timeline, TimelineItem, ToastStack,
        Toggle, ToggleGroup, ToggleGroupItem, ToggleSize, ToggleVariant, Tooltip, TooltipModel,
        TreeTable, TreeTableRow, UploadFile, WindowTitlebar, ZoomPan, ZoomPanModel, fuzzy_match,
    };

    #[cfg(feature = "md")]
    pub use weft_md::Markdown;
}
