//! Editor & Pro Rune parity showcase: [`FindBar`], [`CodeView`] with `LineNumberGutter` and
//! `LineSelection`, [`ColorInput`], [`TreeTable`], [`CheckTree`], [`Inspector`] (`rune-knobs`),
//! [`Dock`] (`motion-bento`), and [`TabGroups`] (`tab_strip::group`).

use weft::{Align, Builtin, Cx, El, Role, col, row, text};
use weft_kit::{
    CheckTree, CheckTreeNode, CodeView, ColorInput, Dock, DockItem, FindBar, GroupedTab,
    InlineEdit, Inspector, InspectorRow, InspectorSection, LineMark, NumberField, Switch,
    SwitchSize, TabGroupSpec, TabGroups, Tone, TreeTable, TreeTableRow,
};

use super::readout;
use crate::Kit;

const SAMPLE_CODE: &str = r#"pub fn render_frame(scene: &Scene, dt: f32) -> FrameStats {
    let budget_ms = 8.33; // 120 Hz Metal pacing
    let layout = scene.compute_layout();
    let commands = scene.encode_metal(&layout, dt);
    if commands.cpu_ms > budget_ms {
        tracing::warn!("frame exceeded 120 Hz budget");
    }
    FrameStats::from_commands(commands)
}"#;

/// Live showcase for FindBar, CodeView, ColorInput, TreeTable, CheckTree, Inspector, Dock, and TabGroups.
pub fn pro(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    let c = &t.colors;

    let panel = |title: &str, subtitle: &str, body: El<Kit>| {
        col()
            .w(0.0)
            .grow(1.0)
            .pad(t.spacing.s4)
            .gap(t.spacing.s3)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.large)
            .child(
                col()
                    .gap(2.0)
                    .child(
                        text(title)
                            .role(Role::Heading)
                            .font_size(t.text.md.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong),
                    )
                    .child(text(subtitle).font_size(t.text.xs.size).color(c.text_muted)),
            )
            .child(body)
    };

    // 1. TabGroups (collapsible color-coded tab groups)
    let tab_groups_panel = col()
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
                    text("TabGroups (Collapsible Color Groups)")
                        .role(Role::Heading)
                        .grow(1.0)
                        .font_size(t.text.md.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong),
                )
                .child(readout(
                    t,
                    "pro-tab-note",
                    format!("Active tab: {}", s.pro_active_tab),
                )),
        )
        .child(
            TabGroups::new(
                "pro-tgroups",
                [
                    TabGroupSpec::new("core", "Core", Tone::Success, s.pro_grp_collapsed[0]),
                    TabGroupSpec::new("kit", "Kit", Tone::Warning, s.pro_grp_collapsed[1]),
                ],
                [
                    GroupedTab::new("paint.rs", "paint.rs")
                        .group("core")
                        .icon(Builtin::CodeXml),
                    GroupedTab::new("layout.rs", "layout.rs")
                        .group("core")
                        .icon(Builtin::CodeXml),
                    GroupedTab::new("knob.rs", "knob.rs")
                        .group("kit")
                        .icon(Builtin::Wrench),
                    GroupedTab::new("dock.rs", "dock.rs")
                        .group("kit")
                        .icon(Builtin::Blocks),
                    GroupedTab::new("README.md", "README.md").icon(Builtin::BookOpen),
                ],
                &s.pro_active_tab,
            )
            .on_select(|k: &mut Kit, _, id| k.pro_active_tab = id)
            .on_toggle_group(|k: &mut Kit, _, gid| match gid.as_str() {
                "core" => k.pro_grp_collapsed[0] = !k.pro_grp_collapsed[0],
                _ => k.pro_grp_collapsed[1] = !k.pro_grp_collapsed[1],
            })
            .build(cx),
        );

    // 2. FindBar + CodeView (with LineNumberGutter & LineSelection)
    let matches = s.pro_find.count_in(SAMPLE_CODE);
    let editor_tools = col()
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
                    text("FindBar & CodeView (LineNumberGutter + LineSelection)")
                        .role(Role::Heading)
                        .grow(1.0)
                        .font_size(t.text.md.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong),
                )
                .child(readout(
                    t,
                    "pro-find-note",
                    if s.pro_note.is_empty() {
                        "Click any line number or toggle Replace".into()
                    } else {
                        s.pro_note.clone()
                    },
                )),
        )
        .child(
            FindBar::new("pro-findbar", &s.pro_find)
                .total_matches(matches)
                .bind(|k: &mut Kit| &mut k.pro_find)
                .on_replace(|k: &mut Kit, _| {
                    k.pro_note = format!("Replaced 1 match with '{}'", k.pro_find.replacement);
                })
                .on_replace_all(|k: &mut Kit, _| {
                    k.pro_note = format!("Replaced all matches with '{}'", k.pro_find.replacement);
                })
                .build(cx),
        )
        .child(
            CodeView::new("pro-codeview", SAMPLE_CODE)
                .filename("core/src/render.rs")
                .language("Rust")
                .selection(s.pro_line_sel)
                .mark_line(2, LineMark::Added)
                .mark_line(4, LineMark::Highlight)
                .copied(s.pro_code_copied)
                .on_select_line(|k: &mut Kit, _, line| {
                    k.pro_line_sel.select(line, false);
                })
                .on_copy(|k: &mut Kit, _| k.pro_code_copied = true)
                .build(cx),
        );

    // 3. TreeTable (expandable nested rows) & CheckTree (tri-state checkboxes)
    let tree_table_panel = panel(
        "TreeTable (Nested Rows)",
        "Single-click any group row to expand/collapse child entries.",
        TreeTable::new(
            "pro-treetable",
            ["Module", "Files", "LOC"],
            [
                TreeTableRow::new("core", "weft-core", ["24", "18.4k"])
                    .icon(Builtin::Folder)
                    .badge("0 unsafe", Tone::Success)
                    .children([
                        TreeTableRow::new("paint", "paint.rs", ["1", "2.1k"])
                            .icon(Builtin::CodeXml),
                        TreeTableRow::new("layout", "layout.rs", ["1", "1.9k"])
                            .icon(Builtin::CodeXml),
                    ]),
                TreeTableRow::new("kit", "weft-kit", ["78", "24.6k"])
                    .icon(Builtin::Blocks)
                    .badge("100+ parts", Tone::Accent)
                    .children([
                        TreeTableRow::new("table", "table.rs", ["1", "1.2k"])
                            .icon(Builtin::CodeXml),
                        TreeTableRow::new("tree", "tree.rs", ["1", "1.4k"]).icon(Builtin::CodeXml),
                    ]),
                TreeTableRow::new("md", "weft-md", ["14", "9.8k"]).icon(Builtin::BookOpen),
            ],
            &s.pro_tt_expanded,
        )
        .on_toggle(|k: &mut Kit, _, id| {
            if let Some(pos) = k.pro_tt_expanded.iter().position(|x| x == &id) {
                k.pro_tt_expanded.remove(pos);
            } else {
                k.pro_tt_expanded.push(id);
            }
        })
        .build(cx),
    );

    let check_tree_panel = panel(
        "CheckTree (Tri-State Rollup)",
        "Parent checkboxes compute Off / Mixed / On automatically from children.",
        col()
            .w_full()
            .gap(8.0)
            .child(
                CheckTree::new(
                    "pro-checktree",
                    [
                        CheckTreeNode::new("perms-ui", "Workspace crates")
                            .icon(Builtin::Folder)
                            .children([
                                CheckTreeNode::new("c-core", "weft-core").icon(Builtin::CodeXml),
                                CheckTreeNode::new("c-kit", "weft-kit").icon(Builtin::Blocks),
                                CheckTreeNode::new("c-md", "weft-md").icon(Builtin::BookOpen),
                            ]),
                        CheckTreeNode::new("perms-targets", "Targets")
                            .icon(Builtin::Compass)
                            .children([
                                CheckTreeNode::new("t-metal", "macOS Metal").icon(Builtin::Zap),
                                CheckTreeNode::new("t-vulkan", "Linux Vulkan")
                                    .icon(Builtin::SquareTerminal),
                            ]),
                    ],
                    &s.pro_ct_expanded,
                    &s.pro_ct_checked,
                )
                .on_toggle_expand(|k: &mut Kit, _, id| {
                    if let Some(pos) = k.pro_ct_expanded.iter().position(|x| x == &id) {
                        k.pro_ct_expanded.remove(pos);
                    } else {
                        k.pro_ct_expanded.push(id);
                    }
                })
                .on_change(|k: &mut Kit, _, next| k.pro_ct_checked = next)
                .build(cx),
            )
            .child(readout(
                t,
                "pro-ct-note",
                format!("{} items selected", s.pro_ct_checked.len()),
            )),
    );

    // 4. Inspector (rune-knobs) + ColorInput + Dock (motion-bento)
    let inspector_panel = panel(
        "Inspector (rune-knobs)",
        "Searchable collapsible property sheet with dirty dots and per-row reset.",
        Inspector::new("pro-inspector", "Layer Inspector", &s.pro_insp_filter)
            .on_filter(|k: &mut Kit, _, q| k.pro_insp_filter = q)
            .on_toggle_section(|k: &mut Kit, _, id| match id.as_str() {
                "geom" => k.pro_insp_open[0] = !k.pro_insp_open[0],
                _ => k.pro_insp_open[1] = !k.pro_insp_open[1],
            })
            .on_reset_all(|k: &mut Kit, _| {
                k.pro_insp_radius = 8.0;
                k.pro_insp_blur = true;
            })
            .section(InspectorSection::new(
                "geom",
                "Geometry",
                s.pro_insp_open[0],
                [
                    InspectorRow::new(
                        "Corner radius",
                        NumberField::new("pro-insp-r", "Corner radius", s.pro_insp_radius)
                            .prefix("R")
                            .unit("px")
                            .range(0.0, 24.0)
                            .bind(&s.pro_insp_r_model, |k: &mut Kit| &mut k.pro_insp_r_model)
                            .on_change(|k: &mut Kit, _, v| k.pro_insp_radius = v)
                            .build(cx),
                    )
                    .resettable(
                        (s.pro_insp_radius - 8.0).abs() > 0.01,
                        |k: &mut Kit, _| {
                            k.pro_insp_radius = 8.0;
                        },
                    ),
                    InspectorRow::new(
                        "Spring blur",
                        Switch::new("pro-insp-blur", "Enable")
                            .size(SwitchSize::Small)
                            .on(s.pro_insp_blur)
                            .on_change(|k: &mut Kit, _, v| k.pro_insp_blur = v)
                            .build(cx),
                    )
                    .resettable(!s.pro_insp_blur, |k: &mut Kit, _| k.pro_insp_blur = true),
                ],
            ))
            .section(InspectorSection::new(
                "fill",
                "Appearance",
                s.pro_insp_open[1],
                [InspectorRow::new(
                    "Accent tint",
                    ColorInput::new("pro-color-input", "Accent tint", s.pro_color)
                        .bind(&s.pro_color_model, |k: &mut Kit| &mut k.pro_color_model)
                        .on_change(|k: &mut Kit, _, next| k.pro_color = next)
                        .build(cx),
                )],
            ))
            .build(cx),
    );

    let dock_panel = panel(
        "InlineEdit, ColorInput & Dock",
        "Click-to-edit heading, HEX/RGB/HSL ColorInput, and spring-lifted app dock with badges.",
        col()
            .w_full()
            .gap(14.0)
            .child(
                InlineEdit::new(
                    "pro-inline-title",
                    "Document title",
                    &s.pro_doc_title,
                    &s.pro_title_edit,
                    |k: &mut Kit| &mut k.pro_title_edit,
                )
                .font_size(t.text.lg.size)
                .on_commit(|k: &mut Kit, _, next| {
                    k.pro_doc_title = next.clone();
                    k.pro_note = format!("Renamed to {next}");
                })
                .build(cx),
            )
            .child(
                ColorInput::new("pro-color-standalone", "Surface color", s.pro_color)
                    .bind(&s.pro_color_model, |k: &mut Kit| &mut k.pro_color_model)
                    .on_change(|k: &mut Kit, _, next| k.pro_color = next)
                    .build(cx),
            )
            .child(
                col()
                    .w_full()
                    .align(Align::Center)
                    .gap(8.0)
                    .child(
                        Dock::new(
                            "pro-dock",
                            [
                                DockItem::app("code", "Editor", Builtin::CodeXml)
                                    .active(s.pro_dock_active == 0)
                                    .on_press(|k: &mut Kit, _| k.pro_dock_active = 0),
                                DockItem::app("term", "Terminal", Builtin::SquareTerminal)
                                    .active(s.pro_dock_active == 1)
                                    .on_press(|k: &mut Kit, _| k.pro_dock_active = 1),
                                DockItem::app("inbox", "Inbox", Builtin::Inbox)
                                    .active(s.pro_dock_active == 2)
                                    .badge("3")
                                    .on_press(|k: &mut Kit, _| k.pro_dock_active = 2),
                                DockItem::separator(),
                                DockItem::app("bot", "Assistant", Builtin::Bot)
                                    .active(s.pro_dock_active == 3)
                                    .on_press(|k: &mut Kit, _| k.pro_dock_active = 3),
                                DockItem::app("cfg", "Settings", Builtin::Settings)
                                    .active(s.pro_dock_active == 4)
                                    .on_press(|k: &mut Kit, _| k.pro_dock_active = 4),
                            ],
                        )
                        .build(cx),
                    )
                    .child(readout(
                        t,
                        "pro-dock-note",
                        format!(
                            "Active app: {}",
                            ["Editor", "Terminal", "Inbox", "Assistant", "Settings"]
                                [s.pro_dock_active.min(4)]
                        ),
                    )),
            ),
    );

    col()
        .w_full()
        .grow(1.0)
        .scroll_y()
        .gap(t.spacing.s4)
        .child(tab_groups_panel)
        .child(editor_tools)
        .child(
            row()
                .w_full()
                .gap(t.spacing.s4)
                .child(tree_table_panel)
                .child(check_tree_panel),
        )
        .child(
            row()
                .w_full()
                .gap(t.spacing.s4)
                .child(inspector_panel)
                .child(dock_panel),
        )
}
