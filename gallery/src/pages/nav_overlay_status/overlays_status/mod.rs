//! The pages of Overlays, Status \& feedback and Identity: one doc page per catalog entry of
//! these groups. The demo models live in [`State`], `App::nav_overlay_status.overlays_status`.

mod identity;
mod overlays;
mod status;

use weft::{Cx, El};
use weft_kit::{
    Edge, EmojiPickerModel, HoverModel, PopoverFormState, SheetModel, StackAlert, Toasts, Tone,
    TooltipModel, TourModel,
};

use crate::App;

/// The demo models of the Overlays, Status and Identity pages.
pub struct State {
    // Overlays
    /// Dialog: the width of the dialog that is open.
    pub dialog: Option<f32>,
    /// Dialog: the name typed in the dialog.
    pub dialog_name: String,
    /// AlertDialog: the dialog that is open (`true`: the destructive one).
    pub alert: Option<bool>,
    /// Sheet: the edge of the sheet that is open, and whether it is the one with a footer.
    pub sheet: Option<(Edge, bool)>,
    /// Sheet: whether the one with stops is open, and the stop it is at.
    pub stops_open: bool,
    pub stops: SheetModel,
    /// Tooltip and InfoTip: the bound tips.
    pub tooltip: TooltipModel,
    pub info_tip: TooltipModel,
    /// HoverCard: the side, cover and cursor cards.
    pub hover_side: HoverModel,
    pub hover_cover: HoverModel,
    pub hover_cursor: HoverModel,
    /// Popover: which popover is open (0: share, 1: beside).
    pub popover: Option<u8>,
    /// Popconfirm: which one is open (0: danger, 1: neutral).
    pub popconfirm: Option<u8>,
    /// PopoverForm: its state and the option taken.
    pub form_state: PopoverFormState,
    pub form_option: String,
    /// PopupList: which list is open (0: blocks, 1: empty).
    pub popup: Option<u8>,
    /// Toast: the queue, where it shows, and whether it is stacked.
    pub toasts: Toasts,
    pub toast_place: usize,
    pub toast_stacked: bool,
    pub toast_count: usize,
    /// EmojiPicker: the inline picker and the one behind a button.
    pub emoji_inline: EmojiPickerModel,
    pub emoji_picked: Option<String>,
    pub emoji_react: EmojiPickerModel,
    pub emoji_reaction: Option<String>,
    /// TeachingBubble: the step of the tour.
    pub tour_step: usize,
    /// Tour: where the tour of this window is.
    pub tour: TourModel,

    // Status
    /// ProgressBar and ProgressCircle: how far the live examples have got.
    pub progress: f64,
    /// Skeleton: whether the content has arrived.
    pub skeleton_loaded: bool,
    /// Tag: the filters that are on, and the tags that are left.
    pub tag_filters: [bool; 4],
    pub tag_values: Vec<&'static str>,
    /// EmptyState: the projects made.
    pub projects: usize,
    /// ResultView: the kind shown.
    pub result_kind: usize,
    /// ContextualSaveBar: the saved and the edited name.
    pub saved_name: String,
    pub draft_name: String,
    /// NotificationStack: the alerts and whether the deck is spread.
    pub alerts: Vec<StackAlert>,
    pub alerts_open: bool,
    pub alerts_pushed: usize,
    /// LogoLoader: whether the live loader is loading.
    pub logo_loading: bool,

    // Identity
    /// User: whether the account menu is open.
    pub user_menu: bool,
}

impl Default for State {
    fn default() -> State {
        State {
            dialog: None,
            dialog_name: "Weft".into(),
            alert: None,
            sheet: None,
            stops_open: false,
            stops: SheetModel::new(1),
            tooltip: TooltipModel::new(),
            info_tip: TooltipModel::new(),
            hover_side: HoverModel::new(),
            hover_cover: HoverModel::new(),
            hover_cursor: HoverModel::new(),
            popover: None,
            popconfirm: None,
            form_state: PopoverFormState::Closed,
            form_option: "helpful".into(),
            popup: None,
            toasts: Toasts::new(3),
            toast_place: 5,
            toast_stacked: false,
            toast_count: 0,
            emoji_inline: EmojiPickerModel::new(),
            emoji_picked: None,
            emoji_react: EmojiPickerModel::new(),
            emoji_reaction: None,
            tour_step: 0,
            tour: TourModel::new(),
            progress: 0.4,
            skeleton_loaded: false,
            tag_filters: [true, false, true, false],
            tag_values: vec!["rust", "gpu", "text", "a11y"],
            projects: 0,
            result_kind: 0,
            saved_name: "Weft".into(),
            draft_name: "Weft".into(),
            alerts: status::first_alerts(),
            alerts_open: false,
            alerts_pushed: 0,
            logo_loading: true,
            user_menu: false,
        }
    }
}

/// The page of `id` when it is one of these groups'.
pub fn page(id: &str, s: &App, cx: &Cx) -> Option<El<App>> {
    Some(match id {
        "dialog" => overlays::dialog(s, cx),
        "alert-dialog" => overlays::alert_dialog(s, cx),
        "sheet" => overlays::sheet(s, cx),
        "tooltip" => overlays::tooltip(s, cx),
        "info-tip" => overlays::info_tip(s, cx),
        "hover-card" => overlays::hover_card(s, cx),
        "popover" => overlays::popover(s, cx),
        "popconfirm" => overlays::popconfirm(s, cx),
        "popover-form" => overlays::popover_form(s, cx),
        "popup-list" => overlays::popup_list(s, cx),
        "toast" => overlays::toast(s, cx),
        "emoji-picker" => overlays::emoji_picker(s, cx),
        "teaching-bubble" => overlays::teaching_bubble(s, cx),
        "tour" => overlays::tour(s, cx),
        "spinner" => status::spinner(s, cx),
        "skeleton" => status::skeleton(s, cx),
        "progress-bar" => status::progress_bar(s, cx),
        "progress-circle" => status::progress_circle(s, cx),
        "status-indicator" => status::status_indicator(s, cx),
        "tag" => status::tag(s, cx),
        "empty-state" => status::empty_state(s, cx),
        "result-view" => status::result_view(s, cx),
        "contextual-save-bar" => status::contextual_save_bar(s, cx),
        "notification-stack" => status::notification_stack(s, cx),
        "logo-loader" => status::logo_loader(s, cx),
        "avatar" => identity::avatar(s, cx),
        "avatar-group" => identity::avatar_group(s, cx),
        "user" => identity::user(s, cx),
        _ => return None,
    })
}

/// What the page of `id` lays over the window: its dialogs, sheets and toasts.
pub fn overlays(id: &str, s: &App, cx: &Cx) -> Vec<El<App>> {
    match id {
        "dialog" => overlays::dialog_overlay(s, cx),
        "alert-dialog" => overlays::alert_dialog_overlay(s, cx),
        "sheet" => overlays::sheet_overlay(s, cx),
        "toast" => vec![overlays::toast_stack(s, cx)],
        "tour" => overlays::tour_overlay(s, cx),
        _ => Vec::new(),
    }
}

/// The state of these pages in the app.
fn st(s: &App) -> &State {
    &s.nav_overlay_status.overlays_status
}

/// The state of these pages, for a handler.
fn st_mut(s: &mut App) -> &mut State {
    &mut s.nav_overlay_status.overlays_status
}

/// The tones, in their order.
const TONES: [(Tone, &str); 5] = [
    (Tone::Neutral, "Neutral"),
    (Tone::Accent, "Accent"),
    (Tone::Success, "Success"),
    (Tone::Warning, "Warning"),
    (Tone::Danger, "Danger"),
];
