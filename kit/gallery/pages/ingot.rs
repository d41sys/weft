//! Ingot UI multi-system & enterprise dashboard gallery page: DesignSystemGallery,
//! TokenParityTable, CategoryBar (budget cap mode), TransactionLedger, and McpCatalogCard.

use weft::{Cx, El, Role, col, row, text};
use weft_kit::{
    CategoryBar, CategorySlice, DesignSystemGallery, McpCatalogCard, McpToolSpec, SystemProfile,
    TokenParityTable, Tone, TransactionLedger,
};

use super::readout;
use crate::Kit;

/// Builds the Ingot Systems gallery page using single-layer Hallmark section framing
/// (section heading directly above each component surface, zero card-inside-card nesting).
pub fn ingot(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    let c = &t.colors;

    let section = |title: &str, blurb: &str, body: El<Kit>| {
        col()
            .w_full()
            .gap(8.0)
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
                    .child(text(blurb).font_size(t.text.xs.size).color(c.text_muted)),
            )
            .child(body)
    };

    let profiles = SystemProfile::presets();
    let gallery_sec = section(
        "DesignSystemGallery",
        "Switch between distinct Ingot-inspired system families to inspect palette, radius, and live controls.",
        DesignSystemGallery::new("in-sys", profiles, s.in_sys_idx)
            .on_select(|k: &mut Kit, _, idx| {
                k.in_sys_idx = idx;
                let presets = SystemProfile::presets();
                let name = presets.get(idx).map_or("System", |p| p.name.as_str());
                k.in_note = format!("Selected system: {name}");
            })
            .on_apply(|k: &mut Kit, _, name| {
                k.in_note = format!("Applied {name} design tokens");
            })
            .build(cx),
    );

    let parity_sec = section(
        "TokenParityTable",
        "Figma-to-Rust variable inspector with category filters and Synced or Override parity toggles.",
        TokenParityTable::new("in-parity", s.in_tokens.clone(), s.in_token_filter)
            .on_filter(|k: &mut Kit, _, grp| {
                k.in_token_filter = grp;
                k.in_note = match grp {
                    Some(g) => format!("Filtered tokens: {}", g.label()),
                    None => "Showing all design tokens".into(),
                };
            })
            .on_toggle_sync(|k: &mut Kit, _, path| {
                if let Some(v) = k.in_tokens.iter_mut().find(|v| v.path == path) {
                    v.synced = !v.synced;
                    k.in_note = format!(
                        "{}: {}",
                        v.path,
                        if v.synced { "Synced" } else { "Override" }
                    );
                }
            })
            .build(cx),
    );

    let budget_sec = section(
        "BudgetAllocationBar",
        "Multi-segment monthly spend allocation with cap utilization and category highlighting.",
        CategoryBar::new(
            "in-budget",
            "Monthly cloud budget",
            [
                CategorySlice::new("Metal CI runners", 1680.0).tone(Tone::Accent),
                CategorySlice::new("Model inference", 1240.0).tone(Tone::Success),
                CategorySlice::new("Edge artifacts", 620.0).tone(Tone::Warning),
                CategorySlice::new("Telemetry store", 300.0).tone(Tone::Neutral),
            ],
        )
        .cap(5000.0)
        .currency("$")
        .selected(s.in_budget_cat)
        .on_select(|k: &mut Kit, _, idx| {
            k.in_budget_cat = idx;
            k.in_note = match idx {
                Some(i) => format!("Highlighted budget category #{i}"),
                None => "Cleared budget highlight".into(),
            };
        })
        .build(cx),
    );

    let ledger_sec = section(
        "TransactionLedger",
        "Enterprise spend and settlement ledger with status filters, row inspection, and net totals.",
        TransactionLedger::new("in-ledger", s.in_ledger.clone(), s.in_ledger_filter)
            .selected(s.in_ledger_sel.clone())
            .on_filter(|k: &mut Kit, _, st| {
                k.in_ledger_filter = st;
                k.in_note = match st {
                    Some(status) => format!("Ledger filter: {}", status.label()),
                    None => "Ledger filter: All".into(),
                };
            })
            .on_select(|k: &mut Kit, _, id| {
                k.in_ledger_sel = Some(id.clone());
                k.in_note = format!("Selected ledger entry {id}");
            })
            .build(cx),
    );

    let mcp_sec = section(
        "McpCatalogCard",
        "Queryable AI-agent MCP component contract browser with deterministic QA verification.",
        McpCatalogCard::new(
            "in-mcp",
            [
                McpToolSpec::new(
                    "get_design_tokens",
                    "Returns resolved light and dark theme variables for the selected Ingot system.",
                    "mcp.call(\"ingot/get_design_tokens\", { system: \"spendix\" })",
                    "QA passed: 100% token parity and WCAG AA contrast verified.",
                ),
                McpToolSpec::new(
                    "scaffold_screen",
                    "Generates a typed Rust screen layout using single-layer Hallmark section framing.",
                    "mcp.call(\"ingot/scaffold_screen\", { template: \"treasury_ledger\" })",
                    "QA passed: 0 nested card violations, 0 clippy warnings.",
                ),
                McpToolSpec::new(
                    "verify_visual_qa",
                    "Compares headless dark and light snapshot trees for overlap, clipping, and idle CPU.",
                    "mcp.call(\"ingot/verify_visual_qa\", { page: \"ingot\", idle_hz: 0 })",
                    "QA passed: 0 text overlaps, 0 viewport overflows, 0 Hz idle.",
                ),
            ],
            s.in_mcp_idx,
            s.in_mcp_verified,
        )
        .on_select(|k: &mut Kit, _, idx| {
            k.in_mcp_idx = idx;
            k.in_mcp_verified = false;
            k.in_note = format!("Selected MCP tool #{idx}");
        })
        .on_verify(|k: &mut Kit, _| {
            k.in_mcp_verified = true;
            k.in_note = "MCP visual QA check verified".into();
        })
        .build(cx),
    );

    col()
        .w_full()
        .gap(t.spacing.s5)
        .child(gallery_sec)
        .child(
            row()
                .w_full()
                .gap(t.spacing.s4)
                .child(parity_sec.grow(1.25).w(0.0))
                .child(budget_sec.grow(1.0).w(0.0)),
        )
        .child(ledger_sec)
        .child(mcp_sec)
        .child(readout(
            t,
            "in-note",
            if s.in_note.is_empty() {
                "Switch design systems, toggle token parity, inspect budget slices, filter ledger rows, or run MCP QA."
                    .into()
            } else {
                s.in_note.clone()
            },
        ))
}
