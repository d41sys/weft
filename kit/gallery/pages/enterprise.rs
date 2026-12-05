//! Enterprise & workflows page: QueryBuilder, CronBuilder, Wizard, CurrencyInput,
//! RichTextToolbar, Equalizer, and PinPad.

use weft::{Align, Cx, El, Role, col, row, text};
use weft_kit::{
    CronBuilder, CurrencyInput, EqBand, Equalizer, PinPad, QueryBuilder, QueryRule,
    RichTextToolbar, Wizard, WizardStep,
};

use super::readout;
use crate::Kit;

/// Builds the Enterprise & workflows gallery page.
pub fn enterprise(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    let c = &t.colors;

    let panel = |title: &str, blurb: &str, body: El<Kit>| {
        col()
            .w_full()
            .pad(t.spacing.s4)
            .gap(t.spacing.s3)
            .fill(c.raised)
            .border(1.0, c.line)
            .radius(t.radii.large)
            .child(
                col()
                    .gap(3.0)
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
        "RichTextToolbar (WYSIWYG Ribbon)",
        "Toggleable heading, bold, italic, underline, code, list, and quote formatting with live preview.",
        RichTextToolbar::new("ent-rich", s.ent_rich)
            .on_toggle(|k: &mut Kit, _, slug| {
                match slug {
                    "bold" => k.ent_rich.bold = !k.ent_rich.bold,
                    "italic" => k.ent_rich.italic = !k.ent_rich.italic,
                    "underline" => k.ent_rich.underline = !k.ent_rich.underline,
                    "code" => k.ent_rich.code = !k.ent_rich.code,
                    "heading" => k.ent_rich.heading = (k.ent_rich.heading + 1) % 3,
                    "quote" => k.ent_rich.quote = !k.ent_rich.quote,
                    "list" => k.ent_rich.list = !k.ent_rich.list,
                    _ => {}
                }
                k.ent_note = format!("Toggled {slug}");
            })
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
