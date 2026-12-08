//! Enterprise & workflows page: QueryBuilder, CronBuilder, Wizard, CurrencyInput,
//! RichTextEditor, Equalizer, and PinPad.

use weft::{Align, Cx, El, Shortcuts, col, row, text};
use weft_kit::{
    CronBuilder, CurrencyInput, EqBand, Equalizer, PinPad, QueryBuilder, QueryRule, RichAction,
    RichTextEditor, RichTextToolbar, Wizard, WizardStep,
};

use super::readout;
use crate::Kit;

/// Cmd+B, Cmd+I and Cmd+K for the page's Markdown editor.
pub fn editor_shortcuts(table: Shortcuts<Kit>) -> Shortcuts<Kit> {
    RichTextEditor::shortcuts(table, "ent-rich", |k: &mut Kit| &mut k.ent_rich)
}

/// Builds the Enterprise & workflows gallery page.
pub fn enterprise(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    let c = &t.colors;

    let panel = |title: &str, subtitle: &str, body: El<Kit>| super::panel(t, title, subtitle, body);

    let query_panel = panel(
        "QueryBuilder (Visual Filter Rules)",
        "AND / OR boolean combinator, clickable operator cycling, add/remove rules, and live SQL expression preview.",
        QueryBuilder::new("ent-qb", s.ent_combinator, s.ent_rules.clone())
            .on_toggle_combinator(|k: &mut Kit, _| {
                k.ent_combinator = k.ent_combinator.toggled();
                k.ent_note = format!("Combinator: {}", k.ent_combinator.as_str());
            })
            .on_cycle_op(|k: &mut Kit, _, idx| {
                if let Some(r) = k.ent_rules.get_mut(idx) {
                    r.op = match r.op.as_str() {
                        "=" => "!=".into(),
                        "!=" => ">".into(),
                        ">" => "contains".into(),
                        _ => "=".into(),
                    };
                    k.ent_note = format!("Rule {} op {}", idx + 1, r.op);
                }
            })
            .on_remove(|k: &mut Kit, _, idx| {
                if idx < k.ent_rules.len() {
                    k.ent_rules.remove(idx);
                    k.ent_note = format!("{} rules active", k.ent_rules.len());
                }
            })
            .on_add(|k: &mut Kit, _| {
                let n = k.ent_rules.len() + 1;
                k.ent_rules
                    .push(QueryRule::new("env", "=", format!("prod-{n}")));
                k.ent_note = format!("{} rules active", k.ent_rules.len());
            })
            .build(cx),
    );

    let cron_panel = panel(
        "CronBuilder (Visual Schedule)",
        "Segmented 5-field Cron tiles, quick presets, and human-readable schedule summary.",
        CronBuilder::new("ent-cron", &s.ent_cron)
            .on_change(|k: &mut Kit, _, expr| {
                k.ent_cron = expr.clone();
                k.ent_note = format!("Cron: {expr}");
            })
            .build(cx),
    );

    let wizard_panel = panel(
        "Wizard (Guided Multi-Step Flow)",
        "Interactive multi-step form container with completion checkmarks, progress bar, and animated transitions.",
        Wizard::new(
            "ent-wiz",
            [
                WizardStep::new(
                    "Workspace",
                    text("Name your native workspace and choose a region (us-west-2, eu-central-1).")
                        .font_size(t.text.xs.size)
                        .color(c.text_body),
                ),
                WizardStep::new(
                    "Renderer",
                    text("Apple Silicon Metal 120 Hz selected with zero-unsafe GPU primitive pipeline.")
                        .font_size(t.text.xs.size)
                        .color(c.text_body),
                ),
                WizardStep::new(
                    "Deploy",
                    text("Ready to ship. All 151 crates verified with zero warnings.")
                        .font_size(t.text.xs.size)
                        .color(c.text_body),
                ),
            ],
            s.ent_wiz_step,
        )
        .on_step(|k: &mut Kit, _, idx| {
            k.ent_wiz_step = idx;
            k.ent_note = format!("Wizard step {}", idx + 1);
        })
        .on_finish(|k: &mut Kit, _| {
            k.ent_note = "Wizard completed!".into();
        })
        .build(cx),
    );

    let currency_panel = panel(
        "CurrencyInput (Multi-Currency Money)",
        "Formatted money input with clickable ISO currency switcher, quick presets, and live thousands grouping.",
        CurrencyInput::new("ent-curr", "Invoice amount", s.ent_currency, &s.ent_amount)
            .on_change_draft(|k: &mut Kit, _, v| k.ent_amount = v)
            .on_cycle_currency(|k: &mut Kit, _| {
                k.ent_currency = k.ent_currency.next();
                k.ent_note = format!("Currency: {}", k.ent_currency.code());
            })
            .on_preset(|k: &mut Kit, _, amt| {
                k.ent_amount = format!("{amt:.2}");
                k.ent_note = format!("Amount set to {amt:.0}");
            })
            .build(cx),
    );

    let rich_panel = panel(
        "RichTextEditor",
        "Markdown source with a formatting toolbar and a live preview; Cmd+B, Cmd+I and Cmd+K format the selection.",
        RichTextEditor::new("ent-rich", "Release notes", &s.ent_rich, |k: &mut Kit| {
            &mut k.ent_rich
        })
        .toolbar(
            RichTextToolbar::new("ent-rich:tools", "Formatting")
                .item(RichAction::Bold, "Bold")
                .item(RichAction::Italic, "Italic")
                .item(RichAction::Strike, "Strikethrough")
                .item(RichAction::Code, "Code")
                .item(RichAction::Link, "Link")
                .item(RichAction::Heading, "Heading")
                .item(RichAction::Quote, "Quote")
                .item(RichAction::List, "Bulleted list"),
        )
        .min_rows(7)
        .on_change(|k: &mut Kit, _, _| k.ent_note = "Edited release notes".into())
        .build(cx),
    );

    let eq_labels = ["60Hz", "230Hz", "910Hz", "3.6k", "14k"];
    let bands = eq_labels
        .iter()
        .zip(s.ent_eq.iter())
        .map(|(f, &db)| EqBand::new(*f, db));
    let eq_panel = panel(
        "Equalizer (5-Band Pro Audio EQ)",
        "Multi-band vertical dB fader bank with animated thumbs and studio curve presets.",
        Equalizer::new("ent-eq", bands)
            .on_set_band(|k: &mut Kit, _, (idx, db)| {
                if let Some(slot) = k.ent_eq.get_mut(idx) {
                    *slot = db;
                    k.ent_note = format!("Band {} set to {db:+.0} dB", idx + 1);
                }
            })
            .on_preset(|k: &mut Kit, _, vals| {
                for (dst, src) in k.ent_eq.iter_mut().zip(vals.into_iter()) {
                    *dst = src;
                }
                k.ent_note = "Applied EQ preset".into();
            })
            .build(cx),
    );

    let pin_panel = panel(
        "PinPad (Tactile Numeric Keypad)",
        "3×4 hardware-style numeric keypad with masked PIN dot feedback, clear, and backspace.",
        col().w_full().align(Align::Center).gap(8.0).child(
            PinPad::new("ent-pin", 4, &s.ent_pin)
                .on_digit(|k: &mut Kit, _, ch| {
                    if k.ent_pin.chars().count() < 4 {
                        k.ent_pin.push(ch);
                        k.ent_note = format!("PIN length: {}", k.ent_pin.chars().count());
                    }
                })
                .on_backspace(|k: &mut Kit, _| {
                    k.ent_pin.pop();
                    k.ent_note = format!("PIN length: {}", k.ent_pin.chars().count());
                })
                .on_clear(|k: &mut Kit, _| {
                    k.ent_pin.clear();
                    k.ent_note = "PIN cleared".into();
                })
                .build(cx),
        ),
    );

    col()
        .w_full()
        .h(0.0)
        .grow(1.0)
        .scroll_y()
        .gap(t.spacing.s4)
        .child(
            row()
                .w_full()
                .align(Align::Start)
                .gap(t.spacing.s4)
                .child(col().w(0.0).grow(1.0).child(query_panel))
                .child(col().w(0.0).grow(1.0).child(cron_panel)),
        )
        .child(
            row()
                .w_full()
                .align(Align::Start)
                .gap(t.spacing.s4)
                .child(col().w(0.0).grow(1.0).child(wizard_panel))
                .child(col().w(0.0).grow(1.0).child(currency_panel)),
        )
        .child(rich_panel)
        .child(
            row()
                .w_full()
                .align(Align::Start)
                .gap(t.spacing.s4)
                .child(col().w(0.0).grow(1.0).child(eq_panel))
                .child(col().w(0.0).grow(1.0).child(pin_panel)),
        )
        .child(readout(
            t,
            "ent-note",
            if s.ent_note.is_empty() {
                "Interact with any workflow control above".into()
            } else {
                s.ent_note.clone()
            },
        ))
        .child(weft::el().h(16.0).shrink(0.0))
}
