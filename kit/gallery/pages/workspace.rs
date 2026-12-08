//! Workspace & visualization showcase: [`Menubar`], [`StatusBar`], [`MultiSelect`],
//! [`FilterBar`], [`FileDropzone`], [`DescriptionList`], [`PieChart`], [`ContributionCalendar`],
//! [`PasswordStrength`], and [`Spoiler`].

use std::rc::Rc;

use weft::{Align, Builtin, Color, ColorExt, Cx, El, Role, col, row, text};
use weft_kit::{
    ContributionCalendar, DescriptionList, DescriptionRow, FileDropzone, FileDropzoneLabels,
    FilterBar, FilterFacet, MenuOption, Menubar, MenubarMenu, MultiSelect, MultiSelectLabels,
    MultiSelectOption, PasswordStrength, PieChart, PieSlice, Spoiler, StatusBar, StatusBarItem,
    TextInput, Tone,
};

use super::readout;
use crate::Kit;

/// Workspace chrome, faceted filtering, multi-select, file upload, security meters, and charts.
pub fn workspace(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    let c = &t.colors;

    let panel = |title: &str, subtitle: &str, body: El<Kit>| super::panel(t, title, subtitle, body);

    // 1. Desktop Menubar & StatusBar
    let menubar = Menubar::new(
        "ws-menubar",
        [
            MenubarMenu::new(
                "File",
                vec![
                    MenuOption::new("New Window")
                        .icon(Builtin::Plus)
                        .hint("⌘N")
                        .on_press(|k: &mut Kit, _| k.ws_note = "File → New Window".into()),
                    MenuOption::new("Open Folder…")
                        .icon(Builtin::Folder)
                        .hint("⌘O")
                        .on_press(|k: &mut Kit, _| k.ws_note = "File → Open Folder".into()),
                    MenuOption::separator(),
                    MenuOption::new("Export Release")
                        .icon(Builtin::Rocket)
                        .on_press(|k: &mut Kit, _| k.ws_note = "File → Export Release".into()),
                ],
            ),
            MenubarMenu::new(
                "Edit",
                vec![
                    MenuOption::new("Copy")
                        .icon(Builtin::Copy)
                        .hint("⌘C")
                        .on_press(|k: &mut Kit, _| k.ws_note = "Edit → Copy".into()),
                    MenuOption::new("Find in Files")
                        .icon(Builtin::Search)
                        .hint("⌘⇧F")
                        .on_press(|k: &mut Kit, _| k.ws_note = "Edit → Find in Files".into()),
                ],
            ),
            MenubarMenu::new(
                "View",
                vec![
                    MenuOption::new("Toggle Sidebar")
                        .icon(Builtin::Sidebar)
                        .hint("⌘B")
                        .on_press(|k: &mut Kit, _| k.ws_note = "View → Toggle Sidebar".into()),
                    MenuOption::new("Zoom Reset")
                        .hint("⌘0")
                        .on_press(|k: &mut Kit, _| k.ws_note = "View → Zoom Reset".into()),
                ],
            ),
            MenubarMenu::new(
                "Help",
                vec![
                    MenuOption::new("Keyboard Shortcuts")
                        .icon(Builtin::BookOpen)
                        .on_press(|k: &mut Kit, _| k.ws_note = "Help → Shortcuts".into()),
                ],
            ),
        ],
    )
    .bind(&s.ws_menubar, |k: &mut Kit| &mut k.ws_menubar)
    .build(cx);

    let status_bar = StatusBar::new()
        .key("ws-statusbar")
        .leading(
            StatusBarItem::new("main")
                .key("ws-sb-branch")
                .icon(Builtin::GitFork)
                .mono(true)
                .on_press(|k: &mut Kit, _| k.ws_note = "Branch: main".into()),
        )
        .leading(
            StatusBarItem::new("0 errors")
                .key("ws-sb-ok")
                .dot(Tone::Success)
                .on_press(|k: &mut Kit, _| k.ws_note = "Diagnostics clean".into()),
        )
        .trailing(StatusBarItem::new("Ln 42, Col 18").mono(true))
        .trailing(StatusBarItem::new("UTF-8").mono(true))
        .trailing(
            StatusBarItem::new("120 Hz Metal")
                .key("ws-sb-fps")
                .dot(Tone::Accent)
                .mono(true)
                .on_press(|k: &mut Kit, _| k.ws_note = "Renderer: Metal 120 Hz".into()),
        )
        .build(cx);

    let chrome_panel = col()
        .w_full()
        .pad(t.spacing.s4)
        .gap(t.spacing.s3)
        .fill(c.raised)
        .border(1.0, c.line)
        .radius(t.radii.large)
        .child(
            row()
                .w_full()
                .align(Align::Center)
                .child(
                    text("Menubar & StatusBar")
                        .role(Role::Heading)
                        .grow(1.0)
                        .font_size(t.text.md.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong),
                )
                .child(readout(
                    t,
                    "ws-note",
                    if s.ws_note.is_empty() {
                        "Click any menu or status item".into()
                    } else {
                        s.ws_note.clone()
                    },
                )),
        )
        .child(menubar)
        .child(status_bar);

    // 2. MultiSelect & FilterBar
    let multi_and_filter = panel(
        "MultiSelect & FilterBar",
        "Searchable multi-chip dropdown and faceted filter pills.",
        col()
            .w_full()
            .gap(12.0)
            .child(
                MultiSelect::new(
                    "ws-multi",
                    MultiSelectLabels {
                        name: "Target platforms".into(),
                        placeholder: "Select build targets…".into(),
                        filter: "Filter options".into(),
                        filter_placeholder: "Filter…".into(),
                        no_matches: "No matches".into(),
                        selected: Rc::new(|n| format!("{n} selected")),
                        clear: "Clear".into(),
                        clear_all: "Clear all".into(),
                    },
                    [
                        MultiSelectOption::new("macos", "macOS Metal").icon(Builtin::Zap),
                        MultiSelectOption::new("windows", "Windows DX12").icon(Builtin::Blocks),
                        MultiSelectOption::new("linux", "Linux Vulkan")
                            .icon(Builtin::SquareTerminal),
                        MultiSelectOption::new("web", "WebGPU").icon(Builtin::Globe),
                        MultiSelectOption::new("ios", "iOS").icon(Builtin::Compass),
                    ],
                    &s.ws_targets,
                )
                .bind(&s.ws_multi, |k: &mut Kit| &mut k.ws_multi)
                .on_change(|k: &mut Kit, _, next| k.ws_targets = next)
                .build(cx),
            )
            .child(
                FilterBar::new(
                    "ws-filters",
                    [
                        FilterFacet::new("status", "Status", &s.ws_f_status)
                            .icon(Builtin::CircleDot),
                        FilterFacet::new("priority", "Priority", &s.ws_f_prio).icon(Builtin::Zap),
                        FilterFacet::new("owner", "Owner", &s.ws_f_owner).icon(Builtin::Bot),
                    ],
                )
                .on_toggle(|k: &mut Kit, _, id| match id.as_str() {
                    "status" => {
                        k.ws_f_status = if k.ws_f_status.is_empty() {
                            vec!["Open".into(), "Review".into()]
                        } else {
                            Vec::new()
                        };
                    }
                    "priority" => {
                        k.ws_f_prio = if k.ws_f_prio.is_empty() {
                            vec!["High".into()]
                        } else {
                            Vec::new()
                        };
                    }
                    _ => {
                        k.ws_f_owner = if k.ws_f_owner.is_empty() {
                            vec!["d41sy".into()]
                        } else {
                            Vec::new()
                        };
                    }
                })
                .on_reset(|k: &mut Kit, _| {
                    k.ws_f_status.clear();
                    k.ws_f_prio.clear();
                    k.ws_f_owner.clear();
                })
                .build(cx),
            ),
    );

    // 3. PasswordStrength & Spoiler
    let security = panel(
        "PasswordStrength & Spoiler",
        "Live 4-rule security evaluation meter and click-to-reveal secret pills.",
        col()
            .w_full()
            .gap(12.0)
            .child(
                TextInput::new("ws-pw", "New passphrase", &s.ws_password)
                    .placeholder("Type a passphrase…")
                    .leading_icon(Builtin::KeyRound)
                    .clearable(true)
                    .on_change(|k: &mut Kit, _, v| k.ws_password = v)
                    .build(cx),
            )
            .child(PasswordStrength::new(&s.ws_password).build(cx))
            .child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .gap(8.0)
                    .child(
                        text("Signing key")
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                    )
                    .child(
                        Spoiler::new(
                            "ws-spoiler",
                            "Signing key",
                            "sk_live_weft_0c963c05",
                            s.ws_spoiler,
                        )
                        .on_toggle(|k: &mut Kit, _| k.ws_spoiler = !k.ws_spoiler)
                        .build(cx),
                    ),
            ),
    );

    // 4. PieChart & ContributionCalendar
    let donut = panel(
        "PieChart",
        "Pure GPU vector ring breakdown with centered KPI readout and legend.",
        PieChart::new(
            "ws-donut",
            "Frame time breakdown",
            [
                PieSlice::new("Text shaping", 38.0, Tone::Accent).color(Color::hex(0x4F8DF7)),
                PieSlice::new("Layout pass", 27.0, Tone::Success),
                PieSlice::new("Metal encode", 22.0, Tone::Warning),
                PieSlice::new("Idle overhead", 13.0, Tone::Danger),
            ],
        )
        .center("2.39 ms", "p99 frame")
        .active(s.donut_hover)
        .on_hover(|k: &mut Kit, _, idx| k.donut_hover = idx)
        .build(cx),
    );

    let activity: Vec<u32> = (0..112u32)
        .map(|i| {
            let v = (i * 17 + (i % 7) * 5 + 3) % 13;
            if v < 3 { 0 } else { v - 2 }
        })
        .collect();
    let heatmap = panel(
        "Activity Heatmap",
        "16-week contribution intensity matrix mapped to semantic tones.",
        ContributionCalendar::new("Commit activity", activity)
            .key("ws-heatmap")
            .tone(Tone::Success)
            .build(cx),
    );

    // 5. FileDropzone & DescriptionList
    let dropzone = panel(
        "FileDropzone",
        "Upload target with queued file cards, progress bars, and remove buttons.",
        FileDropzone::new(
            "ws-dropzone",
            FileDropzoneLabels {
                title: "Drop release assets here".into(),
                hint: "DMG, PNG, Rust crates or ZIP · up to 50 MB".into(),
                browse: "Browse files".into(),
                remove: Rc::new(|name| format!("Remove {name}")),
                uploading: Rc::new(|name| format!("Uploading {name}")),
            },
        )
        .files(s.ws_uploads.clone())
        .on_browse(|k: &mut Kit, _| {
            let n = k.ws_uploads.len() + 1;
            k.ws_uploads.push(
                weft_kit::UploadFile::new(format!("artifact-{n}.zip"), "4.2 MB").progress(0.68),
            );
        })
        .on_remove(|k: &mut Kit, _, idx| {
            if idx < k.ws_uploads.len() {
                k.ws_uploads.remove(idx);
            }
        })
        .build(cx),
    );

    let inspector = panel(
        "DescriptionList",
        "Structured key-value metadata inspector with mono values and status badges.",
        DescriptionList::new([
            DescriptionRow::new("Package", "weft-kit v0.1.0").mono(true),
            DescriptionRow::new("Safety", "zero unsafe").badge(Tone::Success),
            DescriptionRow::new("Release crates", "151 (0 patches)").mono(true),
            DescriptionRow::new("Renderer", "Apple Silicon Metal · 120 Hz"),
            DescriptionRow::new("Design tokens", "Zinc, Penta, Classic"),
        ])
        .key("ws-desc")
        .build(cx),
    );

    col()
        .w_full()
        .grow(1.0)
        .scroll_y()
        .gap(t.spacing.s4)
        .child(chrome_panel)
        .child(
            row()
                .w_full()
                .gap(t.spacing.s4)
                .child(multi_and_filter)
                .child(security),
        )
        .child(row().w_full().gap(t.spacing.s4).child(donut).child(heatmap))
        .child(
            row()
                .w_full()
                .gap(t.spacing.s4)
                .child(dropzone)
                .child(inspector),
        )
}
