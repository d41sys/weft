//! The pages of the kit's `pickers`: choosing from levels, a tree, a list, cards, chips,
//! people, icons, fonts, emoji and scales.

use std::collections::BTreeSet;

use weft::{Builtin, Color, ColorExt, Cx, El, col, el, row};
use weft_kit::{
    CascadeNode, Cascader, CascaderLabels, CascaderModel, CheckTreeNode, ChoiceCard, ChoiceCards,
    FontChoice, FontPicker, FontPickerLabels, FontPickerModel, IconItem, IconPicker,
    IconPickerLabels, IconPickerModel, ListBox, ListBoxItem, ListBoxModel, MoodPicker, OptionPills,
    PersonPicker, PersonPickerLabels, PersonPickerModel, PickOption, PickerPerson, RankPicker,
    Reaction, ReactionPicker, ReactionPickerModel, SliderModel, TagChoice, Text, TextInk,
    TreeSelect, TreeSelectLabels, TreeSelectModel, VariantPicker, cascade_labels,
};

use crate::App;
use crate::doc::{DocPage, Example, demos, note, say, stack, stage_w};

/// The demo models of these pages.
pub struct State {
    cascader: CascaderModel,
    place: Vec<String>,
    one_team: TreeSelectModel,
    team: BTreeSet<String>,
    many_teams: TreeSelectModel,
    teams: BTreeSet<String>,
    list_one: ListBoxModel,
    zone: BTreeSet<String>,
    list_many: ListBoxModel,
    topics: BTreeSet<String>,
    plan: BTreeSet<String>,
    extras: BTreeSet<String>,
    interests: BTreeSet<String>,
    pace: BTreeSet<String>,
    colour: String,
    size: String,
    people: PersonPickerModel,
    reviewers: Vec<String>,
    icons: IconPickerModel,
    icon: Option<String>,
    fonts: FontPickerModel,
    font: &'static str,
    recent_fonts: Vec<&'static str>,
    react: ReactionPickerModel,
    reaction: Option<String>,
    status: BTreeSet<String>,
    labels: BTreeSet<String>,
    score: Option<u8>,
    mood: SliderModel,
}

fn set(ids: &[&str]) -> BTreeSet<String> {
    ids.iter().map(|s| s.to_string()).collect()
}

impl Default for State {
    fn default() -> State {
        State {
            cascader: CascaderModel::default(),
            place: Vec::new(),
            one_team: TreeSelectModel::expanded(["product"]),
            team: BTreeSet::new(),
            many_teams: TreeSelectModel::expanded(["product", "design"]),
            teams: set(&["web", "mobile", "research"]),
            list_one: ListBoxModel::default(),
            zone: set(&["lisbon"]),
            list_many: ListBoxModel::default(),
            topics: set(&["releases"]),
            plan: set(&["team"]),
            extras: set(&["backups"]),
            interests: set(&["design"]),
            pace: set(&["weekly"]),
            colour: "moss".into(),
            size: "m".into(),
            people: PersonPickerModel::default(),
            reviewers: vec!["ada".into()],
            icons: IconPickerModel::default(),
            icon: Some("rocket".into()),
            fonts: FontPickerModel::default(),
            font: "system-ui",
            recent_fonts: vec!["ui-serif"],
            react: ReactionPickerModel::default(),
            reaction: None,
            status: set(&["open"]),
            labels: set(&["bug"]),
            score: None,
            mood: SliderModel::new(0.7),
        }
    }
}

fn st(s: &mut App) -> &mut State {
    &mut s.library.pickers
}

/// A demo column of a fixed, readable width.
fn narrow(cx: &Cx, width: f32) -> El<App> {
    col().w(stage_w(cx, width)).gap(cx.theme().spacing.s3)
}

fn places() -> Vec<CascadeNode> {
    let n = CascadeNode::new;
    vec![
        n("furniture", "Furniture").children([
            n("chairs", "Chairs").children([
                n("desk", "Desk chair"),
                n("lounge", "Lounge chair"),
                n("stool", "Stool"),
            ]),
            n("tables", "Tables").children([n("dining", "Dining table"), n("side", "Side table")]),
            n("shelves", "Shelves"),
        ]),
        n("lighting", "Lighting").children([
            n("floor", "Floor lamp"),
            n("pendant", "Pendant"),
            n("wall", "Wall light"),
        ]),
        n("textiles", "Textiles")
            .children([n("rugs", "Rugs"), n("curtains", "Curtains").disabled(true)]),
        n("outdoor", "Outdoor"),
    ]
}

fn teams() -> Vec<CheckTreeNode> {
    let n = CheckTreeNode::new;
    vec![
        n("product", "Product").children([
            n("design", "Design").children([n("research", "Research"), n("brand", "Brand")]),
            n("web", "Web"),
            n("mobile", "Mobile"),
        ]),
        n("platform", "Platform").children([n("infra", "Infrastructure"), n("data", "Data")]),
        n("support", "Support"),
    ]
}

fn zones() -> Vec<ListBoxItem> {
    let z = |id: &str, label: &str, at: &str, group: &str| {
        ListBoxItem::new(id, label).detail(at).group(group)
    };
    vec![
        z("lisbon", "Lisbon", "UTC+0", "Europe"),
        z("berlin", "Berlin", "UTC+1", "Europe"),
        z("helsinki", "Helsinki", "UTC+2", "Europe"),
        z("nairobi", "Nairobi", "UTC+3", "Africa"),
        z("tokyo", "Tokyo", "UTC+9", "Asia"),
        z("sydney", "Sydney", "UTC+11", "Oceania"),
    ]
}

fn people() -> Vec<PickerPerson> {
    let p = |id: &str, name: &str, initials: &str, role: &str| {
        PickerPerson::new(id, name, initials).detail(role)
    };
    vec![
        p("ada", "Ada Moreau", "AM", "Design lead"),
        p("ben", "Ben Okafor", "BO", "Engineer"),
        p("chi", "Chi Nguyen", "CN", "Researcher"),
        p("dana", "Dana Levi", "DL", "Product manager"),
        p("eli", "Eli Santos", "ES", "Engineer"),
    ]
}

const ICONS: [(Builtin, usize); 40] = [
    (Builtin::Rocket, 0),
    (Builtin::Compass, 0),
    (Builtin::Globe, 0),
    (Builtin::Leaf, 0),
    (Builtin::Sprout, 0),
    (Builtin::Sun, 0),
    (Builtin::Moon, 0),
    (Builtin::Zap, 0),
    (Builtin::Heart, 0),
    (Builtin::Star, 0),
    (Builtin::Home, 0),
    (Builtin::Bell, 0),
    (Builtin::Mail, 1),
    (Builtin::Inbox, 1),
    (Builtin::Send, 1),
    (Builtin::Users, 1),
    (Builtin::User, 1),
    (Builtin::Smile, 1),
    (Builtin::Microphone, 1),
    (Builtin::Camera, 1),
    (Builtin::Music, 1),
    (Builtin::BookOpen, 1),
    (Builtin::Calendar, 1),
    (Builtin::Clock, 1),
    (Builtin::Database, 2),
    (Builtin::CodeXml, 2),
    (Builtin::SquareTerminal, 2),
    (Builtin::GitBranch, 2),
    (Builtin::GitMerge, 2),
    (Builtin::Bug, 2),
    (Builtin::Wrench, 2),
    (Builtin::Shield, 2),
    (Builtin::KeyRound, 2),
    (Builtin::Blocks, 2),
    (Builtin::Bot, 2),
    (Builtin::Brain, 2),
    (Builtin::FlaskConical, 2),
    (Builtin::ChartLine, 2),
    (Builtin::Folder, 2),
    (Builtin::Settings, 2),
];

fn glyphs() -> Vec<IconItem> {
    ICONS
        .iter()
        .map(|&(g, cat)| IconItem::new(g.name(), g.name().replace('-', " "), g).category(cat))
        .collect()
}

const FONTS: [FontChoice; 6] = [
    FontChoice::new("system-ui", "System"),
    FontChoice::new("ui-serif", "Serif"),
    FontChoice::new("ui-rounded", "Rounded"),
    FontChoice::new("ui-monospace", "Monospace"),
    FontChoice::new("cursive", "Handwritten"),
    FontChoice::new("fantasy", "Display"),
];

fn cascader(s: &App, cx: &Cx) -> El<App> {
    let m = &s.library.pickers;
    let pick = Cascader::new(
        "cascader-demo",
        CascaderLabels {
            name: "Category".into(),
            placeholder: "Pick a category".into(),
            search: "Search categories".into(),
            search_placeholder: "Search all levels".into(),
            no_matches: "No category matches".into(),
            back: "Back".into(),
        },
        places(),
    )
    .value(&m.place)
    .bind(&m.cascader, |s: &mut App| &mut st(s).cascader)
    .on_change(|s: &mut App, _, path| {
        let words = cascade_labels(&places(), &path).join(" / ");
        st(s).place = path;
        say(s, "cascader", format!("Filed under {words}"));
    })
    .build(cx);
    DocPage::of("cascader")
        .example(
            Example::new(
                "cascader-levels",
                "Levels side by side",
                narrow(cx, 320.0)
                    .child(pick)
                    .child(note(s, cx, "cascader", "Nothing filed yet.")),
            )
            .description("Right goes into a level, Left comes back; typing searches whole paths.")
            .code(
                r#"Cascader::new("category", labels, nodes)
    .value(&s.path)
    .bind(&s.cascader, |s| &mut s.cascader)
    .on_change(|s, _, path| s.path = path)
    .build(cx)"#,
            )
            .note("In a narrow window one level shows at a time, with a way back."),
        )
        .build(s, cx)
}

fn tree_select(s: &App, cx: &Cx) -> El<App> {
    let m = &s.library.pickers;
    let labels = |name: &str, placeholder: &str| TreeSelectLabels {
        name: name.into(),
        placeholder: placeholder.into(),
    };
    let one = TreeSelect::new("tree-one", labels("Owner", "Pick a team"), teams(), &m.team)
        .bind(&m.one_team, |s: &mut App| &mut st(s).one_team)
        .on_change(|s: &mut App, _, v| {
            st(s).team = v;
        })
        .build(cx);
    let many = TreeSelect::new(
        "tree-many",
        labels("Teams to notify", "Pick teams"),
        teams(),
        &m.teams,
    )
    .multiple(true)
    .max_tags(2)
    .bind(&m.many_teams, |s: &mut App| &mut st(s).many_teams)
    .on_change(|s: &mut App, _, v| {
        say(s, "tree-select", format!("{} teams chosen", v.len()));
        st(s).teams = v;
    })
    .build(cx);
    DocPage::of("tree-select")
        .example(
            Example::new(
                "tree-select-many",
                "Many, with half-checked branches",
                narrow(cx, 360.0).child(many).child(note(
                    s,
                    cx,
                    "tree-select",
                    "Open it and tick a branch.",
                )),
            )
            .description("A whole branch is one tag; past two, the rest fold into +N.")
            .code(
                r#"TreeSelect::new("teams", labels, roots, &s.teams)
    .multiple(true)
    .max_tags(2)
    .bind(&s.tree, |s| &mut s.tree)
    .on_change(|s, _, leaves| s.teams = leaves)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new("tree-select-one", "One", narrow(cx, 360.0).child(one))
                .description("Branches only open; a leaf is chosen and the popup closes.")
                .code(r#"TreeSelect::new("owner", labels, roots, &s.team)"#),
        )
        .build(s, cx)
}

fn list_box(s: &App, cx: &Cx) -> El<App> {
    let m = &s.library.pickers;
    let one = ListBox::new("list-zone", "Time zone", zones(), &m.zone)
        .height(240.0)
        .bind(&m.list_one, |s: &mut App| &mut st(s).list_one)
        .on_change(|s: &mut App, _, v| {
            if let Some(id) = v.iter().next() {
                say(s, "list-box", format!("Zone: {id}"));
            }
            st(s).zone = v;
        })
        .build(cx);
    let topics = [
        ("releases", "Releases"),
        ("security", "Security notices"),
        ("billing", "Billing"),
        ("tips", "Tips and guides"),
        ("events", "Events"),
    ]
    .map(|(id, words)| ListBoxItem::new(id, words).disabled(id == "billing"));
    let many = ListBox::new("list-topics", "Topics", topics, &m.topics)
        .multiple(true)
        .bind(&m.list_many, |s: &mut App| &mut st(s).list_many)
        .on_change(|s: &mut App, _, v| {
            say(s, "list-box", format!("{} topics on", v.len()));
            st(s).topics = v;
        })
        .build(cx);
    DocPage::of("list-box")
        .example(
            Example::new(
                "list-box-both",
                "One and many",
                stack(
                    cx,
                    [
                        demos(cx)
                            .align(weft::Align::Start)
                            .child(narrow(cx, 260.0).child(one))
                            .child(narrow(cx, 260.0).child(many)),
                        note(s, cx, "list-box", "Type to jump to a row."),
                    ],
                ),
            )
            .description(
                "In the list of many, Space turns a row on and off and Shift takes a range.",
            )
            .code(
                r#"ListBox::new("topics", "Topics", items, &s.topics)
    .multiple(true)
    .bind(&s.list, |s| &mut s.list)
    .on_change(|s, _, ids| s.topics = ids)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

/// A flat picture for a card: a wash of one colour with a few blocks on it.
fn art(cx: &Cx, hue: Color, blocks: usize) -> El<App> {
    let t = cx.theme();
    let mut bars = row()
        .w_full()
        .h(72.0)
        .gap(t.spacing.s2)
        .pad(t.spacing.s3)
        .align(weft::Align::End)
        .radius(t.radii.medium)
        .fill(hue.with_alpha(0.14));
    for i in 0..blocks {
        bars = bars.child(
            el().grow(1.0)
                .h(16.0 + 10.0 * i as f32)
                .radius(t.radii.small)
                .fill(hue.with_alpha(0.45 + 0.15 * i as f32)),
        );
    }
    bars.a11y_hidden(true)
}

fn choice_cards(s: &App, cx: &Cx) -> El<App> {
    let m = &s.library.pickers;
    let card = |id: &str, title: &str, words: &str, price: &str, hue: u32, n: usize| {
        ChoiceCard::new(id, title)
            .words(words)
            .price(price)
            .picture(art(cx, Color::hex(hue), n))
    };
    let plans = ChoiceCards::new(
        "cards-plan",
        "Plan",
        [
            card(
                "solo",
                "Solo",
                "For one person and their side projects.",
                "Free",
                0x0EA5E9,
                2,
            ),
            card(
                "team",
                "Team",
                "Shared spaces and roles for up to 20.",
                "$8 a seat",
                0x8B5CF6,
                3,
            ),
            card(
                "company",
                "Company",
                "Single sign-on and audit history.",
                "$19 a seat",
                0x10B981,
                4,
            ),
        ],
        &m.plan,
    )
    .on_change(|s: &mut App, _, v| {
        say(s, "choice-cards", format!("Plan: {}", join(&v)));
        st(s).plan = v;
    })
    .build(cx);
    let extras = ChoiceCards::new(
        "cards-extra",
        "Extras",
        [
            ChoiceCard::new("backups", "Daily backups").words("Kept for 30 days."),
            ChoiceCard::new("domains", "Own domain").words("Certificates renew by themselves."),
            ChoiceCard::new("priority", "Priority support")
                .words("Not offered on this plan.")
                .disabled(true),
        ],
        &m.extras,
    )
    .multiple(true)
    .on_change(|s: &mut App, _, v| {
        say(s, "choice-cards", format!("Extras: {}", join(&v)));
        st(s).extras = v;
    })
    .build(cx);
    DocPage::of("choice-cards")
        .example(
            Example::new(
                "choice-cards-one",
                "One of them",
                stack(cx, [plans, note(s, cx, "choice-cards", "Pick a plan.")]),
            )
            .code(
                r#"ChoiceCards::new("plan", "Plan", [
    ChoiceCard::new("team", "Team").words("…").price("$8 a seat").picture(art),
], &s.plan)
.on_change(|s, _, ids| s.plan = ids)
.build(cx)"#,
            ),
        )
        .example(
            Example::new("choice-cards-many", "Many of them", extras)
                .code(r#"ChoiceCards::new("extras", "Extras", cards, &s.extras).multiple(true)"#),
        )
        .build(s, cx)
}

fn join(v: &BTreeSet<String>) -> String {
    if v.is_empty() {
        "none".into()
    } else {
        v.iter().cloned().collect::<Vec<_>>().join(", ")
    }
}

fn tag_choice(s: &App, cx: &Cx) -> El<App> {
    let m = &s.library.pickers;
    let opts = |list: &[(&str, &str)]| -> Vec<PickOption> {
        list.iter()
            .map(|&(id, words)| PickOption::new(id, words))
            .collect()
    };
    let many = TagChoice::new(
        "tags-interests",
        "Interests",
        opts(&[
            ("design", "Design"),
            ("code", "Code"),
            ("writing", "Writing"),
            ("research", "Research"),
            ("data", "Data"),
            ("audio", "Audio"),
        ]),
        &m.interests,
    )
    .multiple(true)
    .on_change(|s: &mut App, _, v| {
        say(s, "tag-choice", format!("Interests: {}", join(&v)));
        st(s).interests = v;
    })
    .build(cx);
    let one = TagChoice::new(
        "tags-pace",
        "Summary",
        opts(&[("daily", "Daily"), ("weekly", "Weekly"), ("never", "Never")]),
        &m.pace,
    )
    .on_change(|s: &mut App, _, v| st(s).pace = v)
    .build(cx);
    DocPage::of("tag-choice")
        .example(
            Example::new(
                "tag-choice-many",
                "Many",
                stack(cx, [many, note(s, cx, "tag-choice", "Choose a few.")]),
            )
            .code(
                r#"TagChoice::new("interests", "Interests", options, &s.interests)
    .multiple(true)
    .on_change(|s, _, ids| s.interests = ids)
    .build(cx)"#,
            ),
        )
        .example(
            Example::new("tag-choice-one", "One", one)
                .code(r#"TagChoice::new("pace", "Summary", options, &s.pace)"#),
        )
        .build(s, cx)
}

fn variant_picker(s: &App, cx: &Cx) -> El<App> {
    let m = &s.library.pickers;
    let colour = VariantPicker::new(
        "variant-colour",
        "Colour",
        [
            ("chalk", "Chalk", 0xE7E5E4),
            ("moss", "Moss", 0x65803C),
            ("clay", "Clay", 0xC2643F),
            ("ink", "Ink", 0x1E293B),
            ("sky", "Sky", 0x7DB7E8),
        ]
        .map(|(id, words, hex)| {
            PickOption::new(id, words)
                .swatch(Color::hex(hex))
                .sold_out(id == "sky")
        }),
        Some(&m.colour),
    )
    .sold_out_label("Sold out")
    .on_change(|s: &mut App, _, id| {
        say(s, "variant-picker", format!("Colour: {id}"));
        st(s).colour = id;
    })
    .build(cx);
    let size = VariantPicker::new(
        "variant-size",
        "Size",
        ["XS", "S", "M", "L", "XL"]
            .map(|w| PickOption::new(w.to_lowercase(), w).sold_out(w == "XS" || w == "XL")),
        Some(&m.size),
    )
    .sold_out_label("Sold out")
    .on_change(|s: &mut App, _, id| {
        say(s, "variant-picker", format!("Size: {id}"));
        st(s).size = id;
    })
    .build(cx);
    DocPage::of("variant-picker")
        .example(
            Example::new(
                "variant-picker-both",
                "Colour and size",
                narrow(cx, 320.0)
                    .gap(cx.theme().spacing.s4)
                    .child(colour)
                    .child(size)
                    .child(note(s, cx, "variant-picker", "Struck through is sold out.")),
            )
            .code(
                r#"VariantPicker::new("colour", "Colour", [
    PickOption::new("moss", "Moss").swatch(Color::hex(0x65803C)),
    PickOption::new("sky", "Sky").swatch(sky).sold_out(true),
], Some(&s.colour))
.sold_out_label("Sold out")
.on_change(|s, _, id| s.colour = id)
.build(cx)"#,
            ),
        )
        .build(s, cx)
}

fn person_picker(s: &App, cx: &Cx) -> El<App> {
    let m = &s.library.pickers;
    let pick = PersonPicker::new(
        "people",
        PersonPickerLabels {
            name: "Reviewers".into(),
            placeholder: "Find someone".into(),
            no_matches: "Nobody by that name".into(),
            remove: std::rc::Rc::new(|name| format!("Remove {name}")),
        },
        people(),
        &m.reviewers,
    )
    .bind(&m.people, |s: &mut App| &mut st(s).people)
    .on_change(|s: &mut App, _, v| {
        say(s, "person-picker", format!("Reviewers: {}", v.join(", ")));
        st(s).reviewers = v;
    })
    .build(cx);
    DocPage::of("person-picker")
        .example(
            Example::new(
                "person-picker-field",
                "Reviewers",
                narrow(cx, 420.0).child(pick).child(note(
                    s,
                    cx,
                    "person-picker",
                    "Type a name and press Enter.",
                )),
            )
            .code(
                r#"PersonPicker::new("reviewers", labels, people, &s.reviewers)
    .bind(&s.picker, |s| &mut s.picker)
    .on_change(|s, _, ids| s.reviewers = ids)
    .build(cx)"#,
            )
            .note("Backspace in the empty field takes the last person out."),
        )
        .build(s, cx)
}

fn icon_picker(s: &App, cx: &Cx) -> El<App> {
    let m = &s.library.pickers;
    let pick = IconPicker::new(
        "icons",
        IconPickerLabels {
            name: "Project icon".into(),
            placeholder: "Pick an icon".into(),
            search: "Search icons".into(),
            search_placeholder: "Search".into(),
            all: "All".into(),
            no_matches: "No icon by that name".into(),
        },
        ["Nature", "People", "Tools"],
        glyphs(),
        m.icon.as_deref(),
    )
    .bind(&m.icons, |s: &mut App| &mut st(s).icons)
    .on_change(|s: &mut App, _, id| {
        say(s, "icon-picker", format!("Icon: {id}"));
        st(s).icon = Some(id);
    })
    .build(cx);
    DocPage::of("icon-picker")
        .example(
            Example::new(
                "icon-picker-grid",
                "Grid with categories",
                narrow(cx, 280.0).child(pick).child(note(
                    s,
                    cx,
                    "icon-picker",
                    "Down from the search goes into the grid.",
                )),
            )
            .code(
                r#"IconPicker::new("icon", labels, ["Nature", "People"], icons, s.icon.as_deref())
    .bind(&s.icons, |s| &mut s.icons)
    .on_change(|s, _, id| s.icon = Some(id))
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

fn font_picker(s: &App, cx: &Cx) -> El<App> {
    let m = &s.library.pickers;
    let pick = FontPicker::new(
        "fonts",
        FontPickerLabels {
            name: "Font".into(),
            placeholder: "Pick a font".into(),
            search: "Search fonts".into(),
            search_placeholder: "Search fonts".into(),
            recent: "Recent".into(),
            all: "All fonts".into(),
            no_matches: "No font by that name".into(),
        },
        FONTS,
        Some(m.font),
    )
    .recent(&m.recent_fonts)
    .bind(&m.fonts, |s: &mut App| &mut st(s).fonts)
    .on_change(|s: &mut App, _, family| {
        say(s, "font-picker", format!("Set in {family}"));
        let m = st(s);
        let old = std::mem::replace(&mut m.font, family);
        m.recent_fonts.retain(|f| *f != old && *f != family);
        m.recent_fonts.insert(0, old);
        m.recent_fonts.truncate(2);
    })
    .build(cx);
    DocPage::of("font-picker")
        .example(
            Example::new(
                "font-picker-list",
                "Each in its family",
                narrow(cx, 280.0)
                    .child(pick)
                    .child(note(s, cx, "font-picker", "Recent ones come first.")),
            )
            .code(
                r#"FontPicker::new("font", labels, [FontChoice::new("ui-serif", "Serif")], Some(s.font))
    .recent(&s.recent)
    .bind(&s.fonts, |s| &mut s.fonts)
    .on_change(|s, _, family| s.font = family)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

fn reaction_picker(s: &App, cx: &Cx) -> El<App> {
    let t = cx.theme();
    let m = &s.library.pickers;
    let pick = ReactionPicker::new(
        "react",
        "React",
        [
            ("👍", "Agree"),
            ("❤️", "Love"),
            ("🎉", "Celebrate"),
            ("😄", "Laugh"),
            ("🤔", "Unsure"),
            ("👀", "Looking"),
        ]
        .map(|(e, words)| Reaction::new(e, words)),
    )
    .chosen(m.reaction.as_deref())
    .bind(&m.react, |s: &mut App| &mut st(s).react)
    .on_pick(|s: &mut App, _, emoji| {
        say(s, "reaction-picker", format!("Reacted {emoji}"));
        st(s).reaction = Some(emoji);
    })
    .build(cx);
    DocPage::of("reaction-picker")
        .example(
            Example::new(
                "reaction-picker-row",
                "On a message",
                narrow(cx, 320.0)
                    // Room over the button for the row to grow into.
                    .pad_edges(weft::Edges {
                        top: 56.0,
                        ..weft::Edges::default()
                    })
                    .child(
                        Text::new("The new build is out. Try it when you can.")
                            .ink(TextInk::Body)
                            .build(cx),
                    )
                    .child(
                        row()
                            .gap(t.spacing.s2)
                            .align(weft::Align::Center)
                            .child(pick),
                    )
                    .child(note(s, cx, "reaction-picker", "No reaction yet.")),
            )
            .code(
                r#"ReactionPicker::new("react", "React", [Reaction::new("🎉", "Celebrate")])
    .chosen(s.reaction.as_deref())
    .bind(&s.react, |s| &mut s.react)
    .on_pick(|s, _, emoji| s.reaction = Some(emoji))
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

fn option_pills(s: &App, cx: &Cx) -> El<App> {
    let m = &s.library.pickers;
    let pills = |list: &[(&str, &str, u32)]| -> Vec<PickOption> {
        list.iter()
            .map(|&(id, words, n)| PickOption::new(id, words).count(n))
            .collect()
    };
    let one = OptionPills::new(
        "pills-status",
        "Status",
        pills(&[
            ("all", "All", 48),
            ("open", "Open", 12),
            ("review", "In review", 5),
            ("done", "Done", 31),
        ]),
        &m.status,
    )
    .on_change(|s: &mut App, _, v| {
        say(s, "option-pills", format!("Showing {}", join(&v)));
        st(s).status = v;
    })
    .build(cx);
    let many = OptionPills::new(
        "pills-label",
        "Labels",
        pills(&[("bug", "Bug", 7), ("idea", "Idea", 14), ("docs", "Docs", 3)]),
        &m.labels,
    )
    .multiple(true)
    .on_change(|s: &mut App, _, v| st(s).labels = v)
    .build(cx);
    DocPage::of("option-pills")
        .example(
            Example::new(
                "option-pills-one",
                "One filter",
                stack(cx, [one, note(s, cx, "option-pills", "The fill slides.")]),
            )
            .code(
                r#"OptionPills::new("status", "Status", [
    PickOption::new("open", "Open").count(12),
], &s.status)
.on_change(|s, _, ids| s.status = ids)
.build(cx)"#,
            ),
        )
        .example(
            Example::new("option-pills-many", "Several filters", many)
                .code(r#"OptionPills::new("labels", "Labels", options, &s.labels).multiple(true)"#),
        )
        .build(s, cx)
}

fn rank_picker(s: &App, cx: &Cx) -> El<App> {
    let m = &s.library.pickers;
    let pick = RankPicker::new("rank", "How likely are you to recommend it?", m.score)
        .ends("Not at all likely", "Extremely likely")
        .on_change(|s: &mut App, _, v| {
            say(s, "rank-picker", format!("Score: {v}"));
            st(s).score = Some(v);
        })
        .build(cx);
    DocPage::of("rank-picker")
        .example(
            Example::new(
                "rank-picker-score",
                "0 to 10",
                narrow(cx, 460.0)
                    .child(pick)
                    .child(note(s, cx, "rank-picker", "No score yet.")),
            )
            .code(
                r#"RankPicker::new("score", "How likely are you to recommend it?", s.score)
    .ends("Not at all likely", "Extremely likely")
    .on_change(|s, _, v| s.score = Some(v))
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

fn mood_picker(s: &App, cx: &Cx) -> El<App> {
    let m = &s.library.pickers;
    let pick = MoodPicker::new(
        "mood",
        "How did it go?",
        ["Awful", "Poor", "Fine", "Good", "Great"],
    )
    .bind(&m.mood, |s: &mut App| &mut st(s).mood)
    .build(cx);
    DocPage::of("mood-picker")
        .example(
            Example::new(
                "mood-picker-face",
                "A face on a slider",
                narrow(cx, 320.0).child(pick),
            )
            .code(
                r#"MoodPicker::new("mood", "How did it go?", ["Awful", "Poor", "Fine", "Good", "Great"])
    .bind(&s.mood, |s| &mut s.mood)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

/// The page of the entry `id`, or `None` for one that is not here.
pub fn page(id: &str, s: &App, cx: &Cx) -> Option<El<App>> {
    let page = match id {
        "cascader" => cascader,
        "tree-select" => tree_select,
        "list-box" => list_box,
        "choice-cards" => choice_cards,
        "tag-choice" => tag_choice,
        "variant-picker" => variant_picker,
        "person-picker" => person_picker,
        "icon-picker" => icon_picker,
        "font-picker" => font_picker,
        "reaction-picker" => reaction_picker,
        "option-pills" => option_pills,
        "rank-picker" => rank_picker,
        "mood-picker" => mood_picker,
        _ => return None,
    };
    Some(page(s, cx))
}

/// What the page of `id` puts over the window.
pub fn overlays(_id: &str, _s: &App, _cx: &Cx) -> Vec<El<App>> {
    Vec::new()
}
