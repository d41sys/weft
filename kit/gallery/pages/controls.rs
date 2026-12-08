//! Form controls: each part in the states it has, and a line that says what it last told the app.

use weft::{Cx, El, col, row, text_field, wrap_row};
use weft_kit::{
    Check, Checkbox, Choice, Combobox, Field, NumberInput, RadioGroup, Segmented, Slider, Switch,
};

use super::{input, readout, specimen};
use crate::Kit;

const PLANS: [&str; 3] = ["Free", "Team", "Enterprise"];
const VIEWS: [&str; 3] = ["List", "Grid", "Board"];
const FRUIT: [&str; 7] = [
    "Apple",
    "Apricot",
    "Banana",
    "Blueberry",
    "Cherry",
    "Mango",
    "Peach",
];

pub fn controls(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    let gap = t.spacing.s4;

    // A parent that is on, off or mixed by what its children say.
    let mut checks = col().gap(t.spacing.s2).child(
        Checkbox::new("check-all", "Select all")
            .state(s.all_state())
            .on_change(|s: &mut Kit, _, to| s.all = [to == Check::On; 3])
            .build(cx),
    );
    for (i, label) in ["Email", "Push", "Text message"].into_iter().enumerate() {
        checks = checks.child(
            row().pad_xy(t.spacing.s4, 0.0).child(
                Checkbox::new(format!("check-{i}"), label)
                    .state(s.all[i])
                    .on_change(move |s: &mut Kit, _, to| s.all[i] = to.is_on())
                    .build(cx),
            ),
        );
    }
    checks = checks.child(
        Checkbox::new("check-off", "Not available")
            .state(Check::On)
            .disabled(true)
            .build(cx),
    );

    let plan = RadioGroup::new(
        "plan",
        "Plan",
        [
            Choice::new(PLANS[0]),
            Choice::new(PLANS[1]),
            Choice::new(PLANS[2]).disabled(true),
        ],
    )
    .selected(s.plan)
    .on_select(|s: &mut Kit, _, i| s.plan = Some(i));
    let view = Segmented::new("view", "Layout", VIEWS)
        .selected(s.view)
        .on_select(|s: &mut Kit, _, i| s.view = Some(i));
    let choosing = col()
        .gap(t.spacing.s3)
        .child(plan.build(cx))
        .child(view.build(cx))
        .child(readout(
            t,
            "choice-readout",
            format!(
                "{} · {}",
                s.plan.map_or("no plan", |i| PLANS[i]),
                s.view.map_or("no layout", |i| VIEWS[i])
            ),
        ));

    let switches = col()
        .gap(t.spacing.s3)
        .child(
            Switch::new("notify", "Notifications")
                .on(s.notify)
                .on_change(|s: &mut Kit, _, on| s.notify = on)
                .build(cx),
        )
        .child(
            Switch::new("notify-off", "Unavailable")
                .disabled(true)
                .build(cx),
        )
        .child(readout(
            t,
            "notify-readout",
            format!("Notifications are {}", if s.notify { "on" } else { "off" }),
        ));

    let slider = col()
        .gap(t.spacing.s2)
        .child(
            Slider::new("volume", "Volume")
                .range(0.0, 100.0)
                .step(1.0)
                .value_text(format!("{:.0}%", s.volume.value()))
                .bind(&s.volume, |s: &mut Kit| &mut s.volume)
                .build(cx),
        )
        .child(readout(
            t,
            "volume-readout",
            format!("Volume {:.0}%", s.volume.value()),
        ));

    let stepper = col()
        .gap(t.spacing.s2)
        .child(
            NumberInput::new("quantity", "Quantity")
                .steppers("Fewer", "More")
                .range(0.0, 10.0)
                .step(0.5)
                .decimals(1)
                .bind(&s.quantity, |s: &mut Kit| &mut s.quantity)
                .build(cx),
        )
        .child(readout(
            t,
            "quantity-readout",
            format!("Quantity {:.1}", s.quantity.value()),
        ));

    let short = !s.name.is_empty() && s.name.trim().chars().count() < 3;
    let name = input(
        cx,
        "name",
        text_field("name")
            .value(&s.name)
            .placeholder("Your name")
            .on_change(|s: &mut Kit, _, v: &str| s.name = v.to_string()),
    );
    let field = Field::new("name-field", "Display name", name)
        .help("Shown next to what you write.")
        .error(short.then_some("Use at least 3 characters."))
        .required(true)
        .build(cx);

    let combo = col()
        .gap(t.spacing.s2)
        .child(
            Combobox::new("fruit", "Fruit", FRUIT, "No fruit matches")
                .placeholder("Type a fruit")
                .bind(&s.fruit, |s: &mut Kit| &mut s.fruit)
                .build(cx),
        )
        .child(readout(
            t,
            "fruit-readout",
            format!("Text: {}", s.fruit.text()),
        ));

    col()
        .w_full()
        .h(0.0)
        .grow(1.0)
        .scroll_y()
        .child(
            wrap_row()
                .gap(gap)
                .line_gap(gap)
                .child(specimen(t, "Checkbox", checks))
                .child(specimen(t, "Radio group and segmented control", choosing))
                .child(specimen(t, "Switch", switches))
                .child(specimen(t, "Slider", slider))
                .child(specimen(t, "NumberInput", stepper))
                .child(specimen(t, "Labelled field", field))
                .child(specimen(t, "Combobox", combo)),
        )
        .child(weft::el().h(16.0).shrink(0.0))
}
