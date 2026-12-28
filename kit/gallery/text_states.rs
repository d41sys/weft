//! Real editable, read-only and disabled values for the field state sheets.

use weft::{Align, Builtin, Cx, El, Role, col, row, text, text_area, text_field};
use weft_kit::{ButtonSize, Field, IconButton};

use crate::Kit;

pub struct Samples {
    values: [String; 7],
}

impl Samples {
    pub fn new(multiline: bool) -> Self {
        let sample = if multiline {
            "Release notes\nReady for review"
        } else {
            "Release notes"
        };
        Self {
            values: [
                "",
                sample,
                "Project Atlas",
                "atlas",
                "",
                "Archived release",
                "https://example.com/releases",
            ]
            .map(str::to_owned),
        }
    }
}

pub fn view(s: &Kit, cx: &Cx, multiline: bool) -> El<Kit> {
    let t = cx.theme();
    let labels = [
        "Default",
        "With value",
        "With copy and clear",
        "Invalid",
        "Disabled",
        "Disabled with value",
        "Read-only",
    ];
    let mut body = col()
        .key("text-states")
        .pad(t.spacing.s5)
        .gap(t.spacing.s3)
        .scroll_y()
        .child(
            text(if multiline {
                "Text area states"
            } else {
                "Text input states"
            })
            .role(Role::Heading)
            .font_size(t.text.xl.size)
            .weight(t.text.weight.bold)
            .color(t.colors.text_strong),
        )
        .child(
            text("Edit a value, copy it, or compare disabled and read-only input.")
                .font_size(t.text.sm.size)
                .color(t.colors.text_body),
        );
    for (i, label) in labels.into_iter().enumerate() {
        let key = format!("sample-{i}");
        let value = &s.samples(multiline).values[i];
        let invalid = i == 3 && !value.contains('@');
        let disabled = matches!(i, 4 | 5);
        let control = if multiline {
            text_area(key).min_rows(2)
        } else {
            text_field(key)
        };
        let c = &t.colors;
        let mut control = control
            .value(value)
            .placeholder("Enter a value")
            .disabled(disabled)
            .read_only(i == 6)
            .on_change(move |s: &mut Kit, _, value| {
                s.samples_mut(multiline).values[i] = value.to_owned()
            })
            .pad_xy(
                t.spacing.s2,
                if multiline {
                    t.spacing.s2
                } else {
                    t.spacing.s1 / 2.0
                },
            )
            .min_h(ButtonSize::Small.height() + t.spacing.s1)
            .fill(if disabled { c.sunken } else { c.raised })
            .radius(t.radii.small)
            .font_size(t.text.sm.size)
            .color(if disabled {
                c.text_muted
            } else {
                c.text_strong
            })
            .border(1.0, if invalid { c.danger } else { c.line_strong });
        let mut actions = row().align(Align::Center);
        if matches!(i, 2 | 5 | 6) {
            actions = actions.child(
                IconButton::new(format!("copy-{i}"), format!("Copy {label}"), Builtin::Copy)
                    .size(ButtonSize::Small)
                    .disabled(disabled || value.is_empty())
                    .on_press(move |s: &mut Kit, a| a.copy(s.samples(multiline).values[i].clone()))
                    .build(cx),
            );
        }
        if i == 2 {
            actions = actions.child(
                IconButton::new("clear-value", "Clear value", Builtin::Close)
                    .size(ButtonSize::Small)
                    .disabled(value.is_empty())
                    .on_press(move |s: &mut Kit, a| {
                        s.samples_mut(multiline).values[i].clear();
                        a.focus("sample-2");
                    })
                    .build(cx),
            );
        }
        let has_actions = matches!(i, 2 | 5 | 6);
        let inset = if multiline {
            t.spacing.s1
        } else {
            t.spacing.s1 / 2.0
        };
        if has_actions {
            let count = if i == 2 { 2.0 } else { 1.0 };
            control = control.pad_end(t.spacing.s2 + count * ButtonSize::Small.height());
        }
        let specimen = col().max_w(280.0).child(
            Field::new(format!("field-{i}"), label, control)
                .error(invalid.then_some("Enter an email address containing @."))
                .build(cx),
        );
        // Keep the actions outside the textbox's accessibility subtree, but inside its outline.
        body = body.child(if has_actions {
            specimen.child(actions.absolute().end(t.spacing.s1).bottom(inset))
        } else {
            specimen
        });
    }
    col().fill(t.colors.page).child(body.h(0.0).grow(1.0))
}
