//! Choosing: Checkbox, RadioButton, RadioGroup, RadioCards, Switch, Select, MultiSelect and
//! Combobox.

use std::rc::Rc;

use weft::{Builtin, Cx, El, col};
use weft_kit::{
    Check, Checkbox, CheckboxSize, CheckboxStyle, Choice, ComboModel, Combobox, MultiSelect,
    MultiSelectLabels, MultiSelectModel, MultiSelectOption, RadioButton, RadioCard, RadioCards,
    RadioGroup, RadioSize, Select, Switch, SwitchSize, SwitchStyle, Tone,
};

use crate::App;
use crate::doc::{DocPage, Example, demos, readout, stack, stage_w};

const CHANNELS: [&str; 3] = ["Email", "Push", "Text message"];
const PLANS: [&str; 3] = ["Free", "Team", "Enterprise"];
const REGIONS: [&str; 4] = ["Europe", "North America", "South America", "Asia Pacific"];
const FRUIT: [&str; 8] = [
    "Apple",
    "Apricot",
    "Banana",
    "Blueberry",
    "Cherry",
    "Grape",
    "Mango",
    "Peach",
];
const LABELS: [(&str, &str, Builtin); 5] = [
    ("bug", "Bug", Builtin::Bug),
    ("docs", "Docs", Builtin::BookOpen),
    ("design", "Design", Builtin::PenLine),
    ("perf", "Performance", Builtin::Zap),
    ("security", "Security", Builtin::Shield),
];

/// What the choosing pages keep.
pub struct ChoiceState {
    pub channels: [bool; 3],
    pub terms: bool,
    pub size: Option<usize>,
    pub plan: Option<usize>,
    pub layout: Option<usize>,
    pub card: Option<usize>,
    pub notify: bool,
    pub airplane: bool,
    pub region: Option<usize>,
    pub region_open: bool,
    pub theme: Option<usize>,
    pub theme_open: bool,
    pub labels: Vec<String>,
    pub labels_model: MultiSelectModel,
    pub fruit: ComboModel,
    /// The samples that were pressed out of the state they start in.
    pub flipped: Vec<&'static str>,
}

impl ChoiceState {
    /// Whether the sample `key`, which starts as `start`, is on.
    fn sample(&self, key: &str, start: bool) -> bool {
        start != self.flipped.contains(&key)
    }

    fn flip(&mut self, key: &'static str) {
        match self.flipped.iter().position(|k| *k == key) {
            Some(i) => {
                self.flipped.remove(i);
            }
            None => self.flipped.push(key),
        }
    }
}

impl Default for ChoiceState {
    fn default() -> ChoiceState {
        ChoiceState {
            channels: [true, false, false],
            terms: false,
            size: Some(1),
            plan: Some(1),
            layout: None,
            card: Some(0),
            notify: true,
            airplane: false,
            region: None,
            region_open: false,
            theme: Some(2),
            theme_open: false,
            labels: vec!["bug".into(), "perf".into()],
            labels_model: MultiSelectModel::new(),
            fruit: ComboModel::new(""),
            flipped: Vec::new(),
        }
    }
}

fn cs(s: &mut App) -> &mut ChoiceState {
    &mut s.forms_data.forms.choice
}

pub fn checkbox(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.choice;
    let sample = |key: &'static str, words: &'static str, start: bool| {
        Checkbox::new(key, words)
            .state(if st.sample(key, start) {
                Check::On
            } else {
                Check::Off
            })
            .on_change(move |s: &mut App, _, _| cs(s).flip(key))
    };
    let on = st.channels.iter().filter(|c| **c).count();
    let all = match on {
        0 => Check::Off,
        3 => Check::On,
        _ => Check::Mixed,
    };
    let mut group = col().gap(cx.theme().spacing.s2).child(
        Checkbox::new("checkbox-all", "All channels")
            .state(all)
            .on_change(|s: &mut App, _, to| cs(s).channels = [to.is_on(); 3])
            .build(cx),
    );
    for (i, label) in CHANNELS.into_iter().enumerate() {
        group = group.child(
            col().pad_xy(cx.theme().spacing.s5, 0.0).child(
                Checkbox::new(format!("checkbox-{i}"), label)
                    .state(st.channels[i])
                    .on_change(move |s: &mut App, _, to| cs(s).channels[i] = to.is_on())
                    .build(cx),
            ),
        );
    }
    DocPage::of("checkbox")
        .example(
            Example::new(
                "checkbox-basic",
                "Basic",
                stack(
                    cx,
                    [
                        Checkbox::new("checkbox-terms", "I accept the terms")
                            .state(st.terms)
                            .on_change(|s: &mut App, _, to| cs(s).terms = to.is_on())
                            .build(cx),
                        readout(
                            cx,
                            "checkbox-terms-readout",
                            if st.terms { "Accepted" } else { "Not accepted" },
                        ),
                    ],
                ),
            )
            .description("On or off; a press or Space flips it.")
            .code(
                r#"Checkbox::new("terms", "I accept the terms")
    .state(s.terms)
    .on_change(|s: &mut App, _, to| s.terms = to.is_on())
    .build(cx)"#,
            ),
        )
        .example(
            Example::new("checkbox-mixed", "Mixed", group)
                .description("A parent is mixed while only some of its children are on; a press turns them all on.")
                .code(
                    r#"let all = match on_count { 0 => Check::Off, 3 => Check::On, _ => Check::Mixed };
Checkbox::new("all", "All channels")
    .state(all)
    .on_change(|s: &mut App, _, to| s.channels = [to.is_on(); 3])
    .build(cx)"#,
                ),
        )
        .example(
            Example::new(
                "checkbox-states",
                "States",
                demos(cx).children([
                    sample("checkbox-invalid", "Required", false)
                        .invalid(!st.sample("checkbox-invalid", false))
                        .build(cx),
                    Checkbox::new("checkbox-disabled", "Disabled").disabled(true).build(cx),
                    Checkbox::new("checkbox-disabled-on", "Disabled on")
                        .state(Check::On)
                        .disabled(true)
                        .build(cx),
                    sample("checkbox-bare", "No visible label", false)
                        .hide_label()
                        .build(cx),
                ]),
            )
            .code(
                r#"Checkbox::new("k", "Required").invalid(true).build(cx);
Checkbox::new("k", "Disabled").disabled(true).build(cx);
Checkbox::new("k", "Select row").hide_label().build(cx)"#,
            )
            .note("hide_label keeps the label for assistive tools, for a box in a table row."),
        )
        .example(
            Example::new(
                "checkbox-styles",
                "Styles, sizes, tones & descriptions",
                col()
                    .w_full()
                    .gap(cx.theme().spacing.s3)
                    .child(demos(cx).children([
                        sample("checkbox-outline", "Outline", true)
                            .style(CheckboxStyle::Outline)
                            .build(cx),
                        sample("checkbox-circular", "Circular task", true)
                            .style(CheckboxStyle::Circular)
                            .tone(Tone::Success)
                            .build(cx),
                        sample("checkbox-small", "Small", true)
                            .size(CheckboxSize::Small)
                            .build(cx),
                        sample("checkbox-large", "Large", true)
                            .size(CheckboxSize::Large)
                            .tone(Tone::Warning)
                            .build(cx),
                    ]))
                    .child(
                        Checkbox::new("checkbox-card", "Auto-merge passing pull requests")
                            .style(CheckboxStyle::Card)
                            .description("Merges once required reviews and checks succeed.")
                            .state(st.terms)
                            .on_change(|s: &mut App, _, next| cs(s).terms = next.is_on())
                            .build(cx),
                    ),
            )
            .description("CheckboxStyle adds Outline, Circular, and Card treatments alongside sizes, tones, and helper descriptions.")
            .code(r#"Checkbox::new("task", "Done").style(CheckboxStyle::Circular).tone(Tone::Success).state(Check::On).build(cx)"#),
        )
        .build(s, cx)
}

pub fn radio_button(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.choice;
    let sizes = ["Small", "Medium", "Large"];
    let mut set = col().gap(cx.theme().spacing.s2);
    for (i, words) in sizes.into_iter().enumerate() {
        set = set.child(
            RadioButton::new(format!("radio-button-{i}"), words)
                .checked(st.size == Some(i))
                .position(i, sizes.len())
                .on_change(move |s: &mut App, _, on| {
                    if on {
                        cs(s).size = Some(i);
                    }
                })
                .build(cx),
        );
    }
    DocPage::of("radio-button")
        .example(
            Example::new(
                "radio-button-basic",
                "A set of your own",
                stack(
                    cx,
                    [
                        set,
                        readout(
                            cx,
                            "radio-button-readout",
                            format!("Size: {}", st.size.map_or("none", |i| sizes[i])),
                        ),
                    ],
                ),
            )
            .description("One dot of a set; the app keeps which one is checked.")
            .code(
                r#"RadioButton::new("size-1", "Medium")
    .checked(s.size == Some(1))
    .position(1, 3)
    .on_change(|s: &mut App, _, on| if on { s.size = Some(1) })
    .build(cx)"#,
            )
            .note("position tells assistive tools the place of the button in its set; RadioGroup does it for you."),
        )
        .example(
            Example::new(
                "radio-button-details",
                "Descriptions, sizes and states",
                stack(
                    cx,
                    [
                        RadioButton::new("radio-button-desc", "Express")
                            .description("Delivered tomorrow before noon.")
                            .checked(true)
                            .build(cx),
                        demos(cx).children([
                            RadioButton::new("radio-button-small", "Small")
                                .size(RadioSize::Small)
                                .checked(true)
                                .build(cx),
                            RadioButton::new("radio-button-large", "Large")
                                .size(RadioSize::Large)
                                .checked(true)
                                .build(cx),
                            RadioButton::new("radio-button-disabled", "Disabled")
                                .disabled(true)
                                .build(cx),
                        ]),
                        RadioButton::new("radio-button-invalid", "Standard")
                            .invalid(true)
                            .error_message("Choose a delivery option.")
                            .build(cx),
                    ],
                ),
            )
            .code(
                r#"RadioButton::new("express", "Express")
    .description("Delivered tomorrow before noon.")
    .size(RadioSize::Large)
    .build(cx);
RadioButton::new("standard", "Standard")
    .invalid(true)
    .error_message("Choose a delivery option.")
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn radio_group(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.choice;
    let layouts = ["List", "Grid", "Board"];
    DocPage::of("radio-group")
        .example(
            Example::new(
                "radio-group-basic",
                "Basic",
                stack(
                    cx,
                    [
                        RadioGroup::new(
                            "radio-group-plan",
                            "Plan",
                            [
                                Choice::new(PLANS[0]),
                                Choice::new(PLANS[1]),
                                Choice::new(PLANS[2]).disabled(true),
                            ],
                        )
                        .selected(st.plan)
                        .on_select(|s: &mut App, _, i| cs(s).plan = Some(i))
                        .build(cx),
                        readout(
                            cx,
                            "radio-group-readout",
                            format!("Plan: {}", st.plan.map_or("none", |i| PLANS[i])),
                        ),
                    ],
                ),
            )
            .description("One choice of a set, one stop for Tab; the arrow keys move and choose, skipping what is disabled.")
            .code(
                r#"RadioGroup::new("plan", "Plan", [
    Choice::new("Free"),
    Choice::new("Team"),
    Choice::new("Enterprise").disabled(true),
])
.selected(s.plan)
.on_select(|s: &mut App, _, i| s.plan = Some(i))
.build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "radio-group-horizontal",
                "Horizontal, with icons",
                RadioGroup::new(
                    "radio-group-layout",
                    "Layout",
                    [
                        Choice::new(layouts[0]).icon(Builtin::List),
                        Choice::new(layouts[1]).icon(Builtin::Grid),
                        Choice::new(layouts[2]).icon(Builtin::Blocks),
                    ],
                )
                .horizontal()
                .size(RadioSize::Small)
                .selected(st.layout)
                .on_select(|s: &mut App, _, i| cs(s).layout = Some(i))
                .build(cx),
            )
            .code(
                r#"RadioGroup::new("layout", "Layout", [Choice::new("List").icon(Builtin::List), …])
    .horizontal()
    .size(RadioSize::Small)
    .build(cx)"#,
            )
            .note("With nothing selected, Tab lands on the first choice."),
        )
        .example(
            Example::new(
                "radio-group-states",
                "Invalid and disabled",
                demos(cx).children([
                    RadioGroup::new("radio-group-invalid", "Invalid", ["Yes", "No"])
                        .invalid(true)
                        .build(cx),
                    RadioGroup::new("radio-group-disabled", "Disabled", ["Yes", "No"])
                        .selected(Some(0))
                        .disabled(true)
                        .build(cx),
                ]),
            )
            .code(
                r#"RadioGroup::new("k", "Invalid", ["Yes", "No"]).invalid(true).build(cx);
RadioGroup::new("k", "Disabled", ["Yes", "No"]).disabled(true).build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn radio_cards(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.choice;
    let cards = || {
        [
            RadioCard::new("Starter")
                .description("For one person trying things out.")
                .icon(Builtin::Sprout),
            RadioCard::new("Team")
                .description("Shared projects, roles and billing.")
                .icon(Builtin::Users)
                .badge("Popular", Tone::Accent),
            RadioCard::new("Enterprise")
                .description("SSO, audit logs and a contract.")
                .icon(Builtin::Shield)
                .disabled(true),
        ]
    };
    DocPage::of("radio-cards")
        .example(
            Example::new(
                "radio-cards-basic",
                "Side by side",
                stack(
                    cx,
                    [
                        RadioCards::new("radio-cards-plan", "Plan", cards())
                            .selected(st.card)
                            .on_select(|s: &mut App, _, i| cs(s).card = Some(i))
                            .build(cx),
                        readout(
                            cx,
                            "radio-cards-readout",
                            format!(
                                "Chosen: {}",
                                st.card.map_or("none", |i| ["Starter", "Team", "Enterprise"][i])
                            ),
                        ),
                    ],
                ),
            )
            .description("A radio group whose choices are cards with an icon, a description and a tag.")
            .code(
                r#"RadioCards::new("plan", "Plan", [
    RadioCard::new("Starter").description("For one person trying things out.").icon(Builtin::Sprout),
    RadioCard::new("Team").icon(Builtin::Users).badge("Popular", Tone::Accent),
    RadioCard::new("Enterprise").icon(Builtin::Shield).disabled(true),
])
.selected(s.card)
.on_select(|s: &mut App, _, i| s.card = Some(i))
.build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "radio-cards-stacked",
                "Stacked",
                RadioCards::new("radio-cards-column", "Plan", cards())
                    .horizontal(false)
                    .selected(st.card)
                    .on_select(|s: &mut App, _, i| cs(s).card = Some(i))
                    .build(cx),
            )
            .code(r#"RadioCards::new("plan", "Plan", cards).horizontal(false).build(cx)"#),
        )
        .build(s, cx)
}

pub fn switch(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.choice;
    let sample = |key: &'static str, words: &'static str| {
        Switch::new(key, words)
            .on(st.sample(key, true))
            .on_change(move |s: &mut App, _, _| cs(s).flip(key))
    };
    DocPage::of("switch")
        .example(
            Example::new(
                "switch-basic",
                "Basic",
                stack(
                    cx,
                    [
                        Switch::new("switch-notify", "Notifications")
                            .on(st.notify)
                            .on_change(|s: &mut App, _, on| cs(s).notify = on)
                            .build(cx),
                        readout(
                            cx,
                            "switch-readout",
                            format!("Notifications are {}", if st.notify { "on" } else { "off" }),
                        ),
                    ],
                ),
            )
            .description("A setting that takes effect at once; the knob slides on a spring.")
            .code(
                r#"Switch::new("notify", "Notifications")
    .on(s.notify)
    .on_change(|s: &mut App, _, on| s.notify = on)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "switch-sizes",
                "Sizes",
                demos(cx).children(
                    [
                        (SwitchSize::Small, "Small"),
                        (SwitchSize::Medium, "Medium"),
                        (SwitchSize::Large, "Large"),
                    ]
                    .into_iter()
                    .map(|(size, words)| {
                        Switch::new(format!("switch-{}", words.to_lowercase()), words)
                            .size(size)
                            .on(st.airplane)
                            .on_change(|s: &mut App, _, on| cs(s).airplane = on)
                            .build(cx)
                    }),
                ),
            )
            .description("28, 36 and 44 px wide.")
            .code(r#"Switch::new("k", "Small").size(SwitchSize::Small).build(cx)"#),
        )
        .example(
            Example::new(
                "switch-states",
                "States",
                demos(cx).children([
                    Switch::new("switch-disabled", "Disabled")
                        .disabled(true)
                        .build(cx),
                    Switch::new("switch-disabled-on", "Disabled on")
                        .on(true)
                        .disabled(true)
                        .build(cx),
                    sample("switch-bare", "Wi-Fi").hide_label().build(cx),
                ]),
            )
            .code(
                r#"Switch::new("k", "Disabled").on(true).disabled(true).build(cx);
Switch::new("wifi", "Wi-Fi").hide_label().build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "switch-styles",
                "Outline, slim, square & icons",
                col()
                    .w_full()
                    .gap(cx.theme().spacing.s3)
                    .child(demos(cx).children([
                        sample("switch-outline", "Outline")
                            .style(SwitchStyle::Outline)
                            .build(cx),
                        sample("switch-slim", "Slim rail")
                            .style(SwitchStyle::Slim)
                            .tone(Tone::Success)
                            .build(cx),
                        sample("switch-square", "Square")
                            .style(SwitchStyle::Square)
                            .build(cx),
                        Switch::new("switch-icons", "Theme")
                            .icons(Builtin::Moon, Builtin::Sun)
                            .on(st.airplane)
                            .on_change(|s: &mut App, _, on| cs(s).airplane = on)
                            .build(cx),
                    ]))
                    .child(
                        Switch::new("switch-start", "Release notifications")
                            .description("Send a summary whenever a new tag ships.")
                            .label_start(true)
                            .on(st.airplane)
                            .on_change(|s: &mut App, _, on| cs(s).airplane = on)
                            .build(cx),
                    ),
            )
            .description("SwitchStyle provides Outline, Slim, and Square tracks plus thumb icons, tones, descriptions, and label-first layout.")
            .code(r#"Switch::new("slim", "Slim").style(SwitchStyle::Slim).tone(Tone::Success).on(true).build(cx)"#),
        )
        .build(s, cx)
}

pub fn select(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.choice;
    let themes = ["Light", "Dark", "System"];
    DocPage::of("select")
        .example(
            Example::new(
                "select-basic",
                "Basic",
                stack(
                    cx,
                    [
                        REGIONS
                            .into_iter()
                            .fold(Select::new("select-region", "Choose a region"), |sel, r| {
                                sel.option(r)
                            })
                            .selected(st.region)
                            .open(st.region_open)
                            .on_open(|s: &mut App, open| cs(s).region_open = open)
                            .on_choose(|s: &mut App, i| {
                                let st = cs(s);
                                st.region = Some(i);
                                st.region_open = false;
                            })
                            .build(cx)
                            .w(280.0),
                        readout(
                            cx,
                            "select-readout",
                            format!("Region: {}", st.region.map_or("none", |i| REGIONS[i])),
                        ),
                    ],
                ),
            )
            .description("A button that opens a list of options; the arrow keys walk it and Enter chooses.")
            .code(
                r#"Select::new("region", "Choose a region")
    .option("Europe")
    .option("North America")
    .selected(s.region)
    .open(s.open)
    .on_open(|s: &mut App, open| s.open = open)
    .on_choose(|s: &mut App, i| { s.region = Some(i); s.open = false; })
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "select-groups",
                "Groups, separators and disabled options",
                Select::new("select-theme", "Theme")
                    .group("Appearance", themes)
                    .separator()
                    .disabled_option("High contrast (soon)")
                    .selected(st.theme)
                    .open(st.theme_open)
                    .on_open(|s: &mut App, open| cs(s).theme_open = open)
                    .on_choose(|s: &mut App, i| {
                        let st = cs(s);
                        st.theme = Some(i);
                        st.theme_open = false;
                    })
                    .build(cx)
                    .w(280.0),
            )
            .code(
                r#"Select::new("theme", "Theme")
    .group("Appearance", ["Light", "Dark", "System"])
    .separator()
    .disabled_option("High contrast (soon)")
    .build(cx)"#,
            )
            .note("Options are counted from 0 in the order they are added, headings and separators left out."),
        )
        .build(s, cx)
}

/// The words the label picker shows and speaks.
fn label_words() -> MultiSelectLabels {
    MultiSelectLabels {
        name: "Labels".into(),
        placeholder: "Add labels".into(),
        filter: "Filter labels".into(),
        filter_placeholder: "Search labels".into(),
        no_matches: "No labels match".into(),
        selected: Rc::new(|n| format!("{n} selected")),
        clear: "Clear".into(),
        clear_all: "Clear all labels".into(),
    }
}

pub fn multi_select(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.choice;
    let options = || {
        LABELS
            .iter()
            .map(|(v, l, g)| MultiSelectOption::new(*v, *l).icon(*g))
            .collect::<Vec<_>>()
    };
    DocPage::of("multi-select")
        .example(
            Example::new(
                "multi-select-basic",
                "Chips and a searchable list",
                stack(
                    cx,
                    [
                        MultiSelect::new("multi-select-labels", label_words(), options(), st.labels.clone())
                            .max_chips(3)
                            .bind(&st.labels_model, |s: &mut App| &mut cs(s).labels_model)
                            .on_change(|s: &mut App, _, v| cs(s).labels = v)
                            .build(cx)
                            .w(stage_w(cx, 420.0)),
                        readout(
                            cx,
                            "multi-select-readout",
                            format!("Selected: {}", st.labels.join(", ")),
                        ),
                    ],
                ),
            )
            .description("Several choices shown as chips; the list filters as you type and stays open while you pick.")
            .code(
                r#"MultiSelect::new("labels", MultiSelectLabels {
    name: "Labels".into(),
    placeholder: "Add labels".into(),
    filter: "Filter labels".into(),
    filter_placeholder: "Search labels".into(),
    no_matches: "No labels match".into(),
    selected: Rc::new(|n| format!("{n} selected")),
    clear: "Clear".into(),
    clear_all: "Clear all labels".into(),
}, [
    MultiSelectOption::new("bug", "Bug").icon(Builtin::Bug),
    MultiSelectOption::new("docs", "Docs").icon(Builtin::BookOpen),
], s.labels.clone())
.max_chips(3)
.bind(&s.model, |s: &mut App| &mut s.model)
.on_change(|s: &mut App, _, v| s.labels = v)
.build(cx)"#,
            )
            .note("Past max_chips the rest are counted in one chip."),
        )
        .build(s, cx)
}

pub fn combobox(s: &App, cx: &Cx) -> El<App> {
    let st = &s.forms_data.forms.choice;
    DocPage::of("combobox")
        .example(
            Example::new(
                "combobox-basic",
                "Basic",
                stack(
                    cx,
                    [
                        Combobox::new("combobox-fruit", "Fruit", FRUIT, "No fruit matches")
                            .placeholder("Type a fruit")
                            .bind(&st.fruit, |s: &mut App| &mut cs(s).fruit)
                            .build(cx)
                            .w(stage_w(cx, 320.0)),
                        readout(
                            cx,
                            "combobox-readout",
                            format!("Text: {}", st.fruit.text()),
                        ),
                    ],
                ),
            )
            .description("A text field with suggestions: any text is a value, and a suggestion only fills it in.")
            .code(
                r#"Combobox::new("fruit", "Fruit", ["Apple", "Apricot", "Banana"], "No fruit matches")
    .placeholder("Type a fruit")
    .bind(&s.fruit, |s: &mut App| &mut s.fruit)
    .build(cx)"#,
            )
            .note("The list matches what is typed anywhere in an option; the arrow keys walk it and Enter takes one."),
        )
        .example(
            Example::new(
                "combobox-disabled",
                "Disabled",
                Combobox::new("combobox-off", "Fruit", FRUIT, "No fruit matches")
                    .text("Mango")
                    .disabled(true)
                    .build(cx)
                    .w(stage_w(cx, 320.0)),
            )
            .code(r#"Combobox::new("fruit", "Fruit", FRUIT, "No match").text("Mango").disabled(true).build(cx)"#),
        )
        .build(s, cx)
}
