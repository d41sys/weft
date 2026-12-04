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
//! What a part must remember between frames beyond the app's own values lives in a small model
//! the app keeps in its state ([`SliderModel`], [`Toasts`], [`SplitModel`], ...), and a part
//! is bound to it with a function from the state to the model (`fn(&mut S) -> &mut Model`), so
//! the app writes the binding once and the part does the rest.

#![forbid(unsafe_code)]

mod badge;
mod breadcrumb;
mod button;
mod check;
mod choice;
mod combo;
mod composer;
mod dialog;
mod diff;
mod diff_view;
mod field;
mod file_kind;
mod hover;
mod look;
mod media;
mod number;
mod page;
mod popover;
mod progress;
mod segmented;
mod select;
mod selection;
mod shortcut;
mod sidebar;
mod slider;
mod split;
mod suggest;
mod surface;
mod table;
mod tabs;
mod toast;
mod toolbar;
mod tree;

pub use badge::{Avatar, Badge};
pub use breadcrumb::{Breadcrumb, Crumb};
pub use button::{Button, ButtonSize, ButtonVariant, IconButton};
pub use check::{Check, Checkbox, RadioGroup, Switch};
pub use choice::{Choice, Tone};
pub use combo::{ComboEvent, ComboModel, Combobox};
pub use composer::{Attachment, Composer, ComposerEvent, ComposerModel, Outgoing};
pub use dialog::{Dialog, Edge, Sheet};
pub use diff::{Aligned, Comment, DiffMode, DiffModel, Hunk, Side};
pub use diff_view::{Diff, DiffLabels};
pub use field::Field;
pub use file_kind::FileKind;
pub use hover::{HoverCard, HoverModel};
pub use media::{LevelMeter, MediaControls, MediaEvent, MediaLabels, MediaModel};
pub use number::{NumberEvent, NumberModel, Stepper};
pub use page::Page;
pub use popover::Popover;
pub use progress::{ProgressBar, Spinner};
pub use segmented::Segmented;
pub use select::Select;
pub use selection::Selection;
pub use shortcut::Shortcut;
pub use sidebar::{Sidebar, SidebarModel, SidebarRow, SidebarSection};
pub use slider::{Slider, SliderEvent, SliderModel};
pub use split::{Split, SplitModel};
pub use suggest::{Suggest, SuggestEvent, SuggestModel, Suggestion, Trigger};
pub use surface::{Banner, Card, EmptyState};
pub use table::{CellEdit, Column, Table, TableEdit, TableModel, sort_rows};
pub use tabs::{TabItem, Tabs, TabsModel};
pub use toast::{Toast, ToastPlace, ToastStack, Toasts};
pub use toolbar::{Toolbar, ToolbarItem};
pub use tree::{Expand, FileTree, Load, Tree, TreeModel, TreeMove, TreeNode};
