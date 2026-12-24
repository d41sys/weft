//! The parts of `pickers`: what a person sees and can do with them.

use std::collections::BTreeSet;

use crate::common;

use common::{focused, has, key, node, rect};
use weft::{Builtin, Cx, El, KeyEvent, Runtime, col};
use weft_kit::{
    CascadeNode, Cascader, CascaderLabels, CascaderModel, CheckTreeNode, ChoiceCard, ChoiceCards,
    FontChoice, FontPicker, FontPickerLabels, FontPickerModel, IconItem, IconPicker,
    IconPickerLabels, IconPickerModel, ListBox, ListBoxItem, ListBoxModel, MoodPicker, OptionPills,
    PersonPicker, PersonPickerLabels, PersonPickerModel, PickOption, PickerPerson, RankPicker,
    Reaction, ReactionPicker, ReactionPickerModel, SliderModel, TagChoice, TreeSelect,
    TreeSelectLabels, TreeSelectModel, VariantPicker, cascade_labels, cascade_search,
    icon_grid_step, list_range, list_type_ahead,
};

fn set(ids: &[&str]) -> BTreeSet<String> {
    ids.iter().map(|s| s.to_string()).collect()
}

fn run<S: 'static>(state: S, view: fn(&S, &Cx) -> El<S>, width: f32) -> Runtime<S> {
    let mut rt = Runtime::new(state, view, (width, 700.0), 1.0, false);
    rt.set_a11y_active(true);
    rt.advance(1.0);
    rt
}

/// A key, and the time for what it sets moving to come to rest.
fn hit<S: 'static>(rt: &mut Runtime<S>, name: &str) {
    key(rt, name);
    rt.advance(1.0);
}

fn press<S: 'static>(rt: &mut Runtime<S>, k: &str) {
    assert!(rt.press_key(k), "{k} takes the press");
    rt.advance(1.0);
}

/// Opens a popup from its focused trigger, as the keyboard does.
fn open<S: 'static>(rt: &mut Runtime<S>, trigger: &str) {
    rt.focus(trigger);
    hit(rt, "Enter");
}

fn outside<S: 'static>(rt: &mut Runtime<S>) {
    rt.press_at(690.0, 690.0);
    rt.advance(1.0);
}

fn places() -> Vec<CascadeNode> {
    let n = CascadeNode::new;
    vec![
        n("home", "Home").children([
            n("chairs", "Chairs").children([n("desk", "Desk chair"), n("stool", "Stool")]),
            n("lamps", "Lamps"),
        ]),
        n("garden", "Garden"),
    ]
}

#[derive(Default)]
struct Levels {
    model: CascaderModel,
    path: Vec<String>,
}

fn levels(s: &Levels, cx: &Cx) -> El<Levels> {
    col().size(700.0, 700.0).pad(16.0).child(
        Cascader::new(
            "c",
            CascaderLabels {
                name: "Category".into(),
                placeholder: "Pick".into(),
                search: "Search".into(),
                search_placeholder: "Search".into(),
                no_matches: "None".into(),
                back: "Back".into(),
            },
            places(),
        )
        .value(&s.path)
        .bind(&s.model, |s: &mut Levels| &mut s.model)
        .on_change(|s: &mut Levels, _, p| s.path = p)
        .build(cx),
    )
}

#[test]
fn a_cascader_is_walked_and_chosen_from_the_keyboard() {
    let mut rt = run(Levels::default(), levels, 700.0);
    open(&mut rt, "c:trigger");
    assert!(rt.state().model.is_open());
    assert_eq!(focused(&rt), "c:search");
    hit(&mut rt, "ArrowRight");
    hit(&mut rt, "ArrowRight");
    hit(&mut rt, "ArrowDown");
    hit(&mut rt, "Enter");
    assert_eq!(rt.state().path, ["home", "chairs", "stool"]);
    assert!(!rt.state().model.is_open());
    assert_eq!(focused(&rt), "c:trigger");
}

#[test]
fn a_cascader_closes_on_escape_and_on_an_outside_press() {
    let mut rt = run(Levels::default(), levels, 700.0);
    open(&mut rt, "c:trigger");
    hit(&mut rt, "Escape");
    assert!(!rt.state().model.is_open());
    assert_eq!(focused(&rt), "c:trigger");
    open(&mut rt, "c:trigger");
    outside(&mut rt);
    assert!(!rt.state().model.is_open());
    assert!(rt.state().path.is_empty());
}

#[test]
fn a_cascader_searches_whole_paths() {
    let mut rt = run(Levels::default(), levels, 700.0);
    open(&mut rt, "c:trigger");
    rt.type_text("stool");
    rt.advance(1.0);
    hit(&mut rt, "Enter");
    assert_eq!(rt.state().path, ["home", "chairs", "stool"]);
}

#[test]
fn a_search_keeps_the_width_of_the_levels_it_is_over() {
    let mut rt = run(Levels::default(), levels, 700.0);
    open(&mut rt, "c:trigger");
    hit(&mut rt, "ArrowRight");
    hit(&mut rt, "ArrowRight");
    rt.advance(1.0);
    let walked = rt.rect_of("c:popup").expect("open").w;
    rt.type_text("stool");
    for _ in 0..12 {
        rt.advance(0.03);
        assert_eq!(rt.rect_of("c:popup").expect("open").w, walked);
    }
}

#[test]
fn a_narrow_cascader_shows_one_level_with_a_way_back() {
    let mut rt = run(Levels::default(), levels, 360.0);
    press(&mut rt, "c:trigger");
    assert!(rt.rect_of("c:back").is_none());
    press(&mut rt, "c:opt:0");
    assert!(rt.rect_of("c:back").is_some());
    press(&mut rt, "c:back");
    assert!(rt.rect_of("c:back").is_none());
}

#[test]
fn a_cascader_is_as_high_as_its_longest_level_and_keeps_its_width_as_it_is_walked() {
    let mut rt = run(Levels::default(), levels, 700.0);
    open(&mut rt, "c:trigger");
    let popup = |rt: &mut Runtime<Levels>| rt.rect_of("c:popup").expect("open");
    let last = rt.rect_of("c:opt:1").expect("the last of the first level");
    let at_first = popup(&mut rt);
    assert!(
        at_first.bottom() - last.bottom() < 8.0,
        "no empty room below"
    );
    // On to a choice with nothing under it: the panel is where it was on every frame.
    key(&mut rt, "ArrowDown");
    for _ in 0..12 {
        rt.advance(0.03);
        assert_eq!(popup(&mut rt).w, at_first.w);
    }
}

#[test]
fn cascade_helpers_take_unknown_paths_and_empty_trees() {
    let path = ["home".to_string(), "nowhere".to_string()];
    assert_eq!(cascade_labels(&places(), &path), ["Home"]);
    assert!(cascade_search(&[], "a", " / ").is_empty());
    assert_eq!(cascade_search(&places(), "stool", " / "), [vec![0, 0, 1]]);
}

#[derive(Default)]
struct Trees {
    one: TreeSelectModel,
    many: TreeSelectModel,
    one_value: BTreeSet<String>,
    many_value: BTreeSet<String>,
}

fn roots() -> Vec<CheckTreeNode> {
    let n = CheckTreeNode::new;
    vec![
        n("eng", "Engineering").children([n("web", "Web"), n("app", "Apps"), n("api", "API")]),
        n("sales", "Sales"),
    ]
}

fn trees(s: &Trees, cx: &Cx) -> El<Trees> {
    let labels = |name: &str| TreeSelectLabels {
        name: name.into(),
        placeholder: "Pick".into(),
    };
    col()
        .size(700.0, 700.0)
        .pad(16.0)
        .gap(400.0)
        .child(
            TreeSelect::new("one", labels("Owner"), roots(), &s.one_value)
                .bind(&s.one, |s: &mut Trees| &mut s.one)
                .on_change(|s: &mut Trees, _, v| s.one_value = v)
                .build(cx),
        )
        .child(
            TreeSelect::new("many", labels("Teams"), roots(), &s.many_value)
                .multiple(true)
                .max_tags(1)
                .bind(&s.many, |s: &mut Trees| &mut s.many)
                .on_change(|s: &mut Trees, _, v| s.many_value = v)
                .build(cx),
        )
}

#[test]
fn a_tree_select_of_one_opens_a_branch_and_takes_a_leaf() {
    let mut rt = run(Trees::default(), trees, 700.0);
    open(&mut rt, "one:trigger");
    assert_eq!(focused(&rt), "one:tree");
    hit(&mut rt, "ArrowRight");
    hit(&mut rt, "ArrowDown");
    hit(&mut rt, "Enter");
    assert_eq!(rt.state().one_value, set(&["web"]));
    assert!(!rt.state().one.is_open());
    assert_eq!(focused(&rt), "one:trigger");
}

#[test]
fn a_tree_select_of_many_checks_a_branch_and_half_checks_it() {
    let mut rt = run(Trees::default(), trees, 700.0);
    open(&mut rt, "many:trigger");
    hit(&mut rt, "Space");
    assert_eq!(rt.state().many_value, set(&["api", "app", "web"]));
    // Open the branch and turn one leaf off: the branch is then partly on.
    hit(&mut rt, "ArrowRight");
    hit(&mut rt, "ArrowDown");
    hit(&mut rt, "Space");
    assert_eq!(rt.state().many_value, set(&["api", "app"]));
    assert!(has(&node(&mut rt, "many:row:eng"), "mixed"));
    hit(&mut rt, "Escape");
    assert!(!rt.state().many.is_open());
    assert_eq!(focused(&rt), "many:trigger");
    // Two chosen and one tag allowed: the other folds into a count.
    assert!(rt.rect_of("many:more").is_some());
}

#[derive(Default)]
struct Lists {
    one: ListBoxModel,
    many: ListBoxModel,
    one_value: BTreeSet<String>,
    many_value: BTreeSet<String>,
}

fn fruit() -> Vec<ListBoxItem> {
    vec![
        ListBoxItem::new("apple", "Apple"),
        ListBoxItem::new("banana", "Banana"),
        ListBoxItem::new("cherry", "Cherry").disabled(true),
        ListBoxItem::new("damson", "Damson"),
    ]
}

fn lists(s: &Lists, cx: &Cx) -> El<Lists> {
    col()
        .size(700.0, 700.0)
        .pad(16.0)
        .gap(16.0)
        .child(
            ListBox::new("one", "Fruit", fruit(), &s.one_value)
                .bind(&s.one, |s: &mut Lists| &mut s.one)
                .on_change(|s: &mut Lists, _, v| s.one_value = v)
                .build(cx),
        )
        .child(
            ListBox::new("many", "Basket", fruit(), &s.many_value)
                .multiple(true)
                .bind(&s.many, |s: &mut Lists| &mut s.many)
                .on_change(|s: &mut Lists, _, v| s.many_value = v)
                .build(cx),
        )
}

#[test]
fn a_list_of_one_follows_the_keys_and_type_ahead() {
    let mut rt = run(Lists::default(), lists, 700.0);
    rt.focus("one");
    hit(&mut rt, "ArrowDown");
    assert_eq!(rt.state().one_value, set(&["banana"]));
    hit(&mut rt, "ArrowDown");
    assert_eq!(
        rt.state().one_value,
        set(&["damson"]),
        "a disabled row is passed"
    );
    hit(&mut rt, "Home");
    hit(&mut rt, "d");
    assert_eq!(rt.state().one_value, set(&["damson"]));
    assert_eq!(node(&mut rt, "one")["role"], "list-box");
}

#[test]
fn a_list_of_many_takes_rows_and_ranges() {
    let mut rt = run(Lists::default(), lists, 700.0);
    rt.focus("many");
    hit(&mut rt, "Space");
    assert_eq!(rt.state().many_value, set(&["apple"]));
    rt.key_down(&KeyEvent::new("End").shift());
    rt.advance(1.0);
    assert_eq!(rt.state().many_value, set(&["apple", "banana", "damson"]));
    hit(&mut rt, "Space");
    assert_eq!(rt.state().many_value, set(&["apple", "banana"]));
}

#[test]
fn list_helpers_hold_at_their_ends() {
    let items = fruit();
    assert_eq!(list_range(&items, 9, 1), set(&["banana", "damson"]));
    assert!(list_range(&[], 0, 3).is_empty());
    assert_eq!(list_type_ahead(&[], 0, "a"), None);
    assert_eq!(list_type_ahead(&items, 0, "zz"), None);
    assert_eq!(icon_grid_step("down", 0, 0, 8), None);
    assert_eq!(icon_grid_step("down", 1, 3, 2), Some(2));
}

#[derive(Default)]
struct Cards {
    plan: BTreeSet<String>,
    extras: BTreeSet<String>,
    tags: BTreeSet<String>,
    pills: BTreeSet<String>,
    size: String,
    score: Option<u8>,
}

fn options() -> Vec<PickOption> {
    vec![
        PickOption::new("s", "Small").count(3),
        PickOption::new("m", "Medium").sold_out(true),
        PickOption::new("l", "Large").count(u32::MAX),
    ]
}

fn cards(s: &Cards, cx: &Cx) -> El<Cards> {
    let plans = || {
        [
            ChoiceCard::new("a", "Solo").words("One").price("Free"),
            ChoiceCard::new("b", "Team"),
        ]
    };
    col()
        .size(700.0, 700.0)
        .pad(16.0)
        .gap(16.0)
        .child(
            ChoiceCards::new("plan", "Plan", plans(), &s.plan)
                .columns(0)
                .on_change(|s: &mut Cards, _, v| s.plan = v)
                .build(cx),
        )
        .child(
            ChoiceCards::new("extras", "Extras", plans(), &s.extras)
                .multiple(true)
                .on_change(|s: &mut Cards, _, v| s.extras = v)
                .build(cx),
        )
        .child(
            TagChoice::new("tags", "Tags", options(), &s.tags)
                .multiple(true)
                .on_change(|s: &mut Cards, _, v| s.tags = v)
                .build(cx),
        )
        .child(
            VariantPicker::new("size", "Size", options(), Some(&s.size))
                .sold_out_label("Sold out")
                .on_change(|s: &mut Cards, _, v| s.size = v)
                .build(cx),
        )
        .child(
            OptionPills::new("pills", "Stock", options(), &s.pills)
                .on_change(|s: &mut Cards, _, v| s.pills = v)
                .build(cx),
        )
        .child(
            RankPicker::new("rank", "Score", s.score)
                .ends("Low", "High")
                .on_change(|s: &mut Cards, _, v| s.score = Some(v))
                .build(cx),
        )
}

#[test]
fn one_of_cards_moves_with_the_arrows_and_many_toggle_with_space() {
    let mut rt = run(Cards::default(), cards, 700.0);
    rt.focus("plan:a");
    hit(&mut rt, "Space");
    assert_eq!(rt.state().plan, set(&["a"]));
    hit(&mut rt, "ArrowRight");
    assert_eq!(rt.state().plan, set(&["b"]));
    assert_eq!(focused(&rt), "plan:b");
    assert!(has(&node(&mut rt, "plan:b"), "checked"));

    rt.focus("extras:a");
    hit(&mut rt, "Space");
    hit(&mut rt, "ArrowRight");
    hit(&mut rt, "Space");
    assert_eq!(rt.state().extras, set(&["a", "b"]));
    assert_eq!(node(&mut rt, "extras:a")["role"], "check-box");
}

#[test]
fn a_sold_out_option_is_passed_over_and_cannot_be_taken() {
    let mut rt = run(Cards::default(), cards, 700.0);
    rt.focus("size:s");
    hit(&mut rt, "ArrowRight");
    assert_eq!(rt.state().size, "l");
    assert!(!rt.press_key("size:m"));
    assert_eq!(rt.state().size, "l");
}

#[test]
fn chips_and_pills_are_pressed_on_and_off() {
    let mut rt = run(Cards::default(), cards, 700.0);
    let narrow = rect(&mut rt, "tags:s").w;
    press(&mut rt, "tags:s");
    assert_eq!(rt.state().tags, set(&["s"]));
    assert!(rect(&mut rt, "tags:s").w > narrow, "the check takes room");
    press(&mut rt, "tags:s");
    assert!(rt.state().tags.is_empty());
    press(&mut rt, "pills:l");
    assert_eq!(rt.state().pills, set(&["l"]));
}

#[test]
fn a_rank_runs_from_nought_to_ten_on_the_keys() {
    let mut rt = run(Cards::default(), cards, 700.0);
    rt.focus("rank:0");
    hit(&mut rt, "End");
    assert_eq!(focused(&rt), "rank:10");
    assert_eq!(rt.state().score, Some(10));
    hit(&mut rt, "ArrowLeft");
    assert_eq!(rt.state().score, Some(9));
    assert_eq!(focused(&rt), "rank:9");
}

#[derive(Default)]
struct People {
    model: PersonPickerModel,
    chosen: Vec<String>,
}

fn people(s: &People, cx: &Cx) -> El<People> {
    col().size(700.0, 700.0).pad(16.0).child(
        PersonPicker::new(
            "p",
            PersonPickerLabels {
                name: "People".into(),
                placeholder: "Find".into(),
                no_matches: "Nobody".into(),
                remove: std::rc::Rc::new(|n| format!("Remove {n}")),
            },
            [
                PickerPerson::new("ada", "Ada Moreau", "AM"),
                PickerPerson::new("ben", "Ben Okafor", "BO"),
            ],
            &s.chosen,
        )
        .bind(&s.model, |s: &mut People| &mut s.model)
        .on_change(|s: &mut People, _, v| s.chosen = v)
        .build(cx),
    )
}

#[test]
fn people_are_found_by_name_and_taken_out_with_backspace() {
    let mut rt = run(People::default(), people, 700.0);
    rt.focus("p:search");
    rt.type_text("ben");
    rt.advance(1.0);
    hit(&mut rt, "Enter");
    assert_eq!(rt.state().chosen, ["ben"]);
    hit(&mut rt, "Escape");
    assert!(rt.rect_of("p:popup").is_none());
    assert_eq!(focused(&rt), "p:search");
    hit(&mut rt, "Backspace");
    assert!(rt.state().chosen.is_empty());
}

#[test]
fn a_person_picker_closes_on_an_outside_press() {
    let mut rt = run(People::default(), people, 700.0);
    rt.focus("p:search");
    rt.type_text("a");
    rt.advance(1.0);
    assert!(rt.rect_of("p:popup").is_some());
    outside(&mut rt);
    assert!(rt.rect_of("p:popup").is_none());
}

struct Pops {
    icons: IconPickerModel,
    icon: Option<String>,
    fonts: FontPickerModel,
    font: &'static str,
    react: ReactionPickerModel,
    reaction: Option<String>,
    mood: SliderModel,
}

fn popping() -> Pops {
    Pops {
        icons: IconPickerModel::default(),
        icon: None,
        fonts: FontPickerModel::default(),
        font: "system-ui",
        react: ReactionPickerModel::default(),
        reaction: None,
        mood: SliderModel::new(0.5),
    }
}

fn pops(s: &Pops, cx: &Cx) -> El<Pops> {
    let items = [
        IconItem::new("star", "Star", Builtin::Star),
        IconItem::new("sun", "Sun", Builtin::Sun),
        IconItem::new("moon", "Moon", Builtin::Moon).category(99),
    ];
    col()
        .size(700.0, 700.0)
        .pad(16.0)
        .gap(60.0)
        .child(
            IconPicker::new(
                "i",
                IconPickerLabels {
                    name: "Icon".into(),
                    placeholder: "Pick".into(),
                    search: "Search".into(),
                    search_placeholder: "Search".into(),
                    all: "All".into(),
                    no_matches: "None".into(),
                },
                ["Sky"],
                items,
                s.icon.as_deref(),
            )
            .columns(2)
            .bind(&s.icons, |s: &mut Pops| &mut s.icons)
            .on_change(|s: &mut Pops, _, v| s.icon = Some(v))
            .build(cx),
        )
        .child(
            FontPicker::new(
                "f",
                FontPickerLabels {
                    name: "Font".into(),
                    placeholder: "Pick".into(),
                    search: "Search".into(),
                    search_placeholder: "Search".into(),
                    recent: "Recent".into(),
                    all: "All".into(),
                    no_matches: "None".into(),
                },
                [
                    FontChoice::new("system-ui", "System"),
                    FontChoice::new("ui-serif", "Serif"),
                ],
                Some(s.font),
            )
            .recent(&["ui-serif", "gone"])
            .bind(&s.fonts, |s: &mut Pops| &mut s.fonts)
            .on_change(|s: &mut Pops, _, v| s.font = v)
            .build(cx),
        )
        .child(
            ReactionPicker::new(
                "r",
                "React",
                [
                    Reaction::new("👍", "Agree"),
                    Reaction::new("🎉", "Celebrate"),
                ],
            )
            .chosen(s.reaction.as_deref())
            .bind(&s.react, |s: &mut Pops| &mut s.react)
            .on_pick(|s: &mut Pops, _, e| s.reaction = Some(e))
            .build(cx),
        )
        .child(
            MoodPicker::new("mood", "Mood", ["Bad", "Fine", "Good"])
                .bind(&s.mood, |s: &mut Pops| &mut s.mood)
                .build(cx),
        )
}

#[test]
fn an_icon_is_reached_in_two_directions() {
    let mut rt = run(popping(), pops, 700.0);
    open(&mut rt, "i:trigger");
    assert_eq!(focused(&rt), "i:search");
    hit(&mut rt, "ArrowDown");
    assert_eq!(focused(&rt), "i:icon:star");
    hit(&mut rt, "ArrowDown");
    assert_eq!(focused(&rt), "i:icon:moon");
    hit(&mut rt, "Enter");
    assert_eq!(rt.state().icon.as_deref(), Some("moon"));
    assert!(!rt.state().icons.is_open());
    assert_eq!(focused(&rt), "i:trigger");
}

#[test]
fn a_font_is_searched_for_and_chosen() {
    let mut rt = run(popping(), pops, 700.0);
    open(&mut rt, "f:trigger");
    rt.type_text("seri");
    rt.advance(1.0);
    hit(&mut rt, "Enter");
    assert_eq!(rt.state().font, "ui-serif");
    assert!(!rt.state().fonts.is_open());
    assert_eq!(focused(&rt), "f:trigger");
}

#[test]
fn a_reaction_row_is_walked_and_closes_on_escape_and_outside() {
    let mut rt = run(popping(), pops, 700.0);
    open(&mut rt, "r:trigger");
    assert_eq!(focused(&rt), "r:react:0");
    hit(&mut rt, "Escape");
    assert!(!rt.state().react.is_open());
    assert_eq!(focused(&rt), "r:trigger");
    open(&mut rt, "r:trigger");
    outside(&mut rt);
    assert!(!rt.state().react.is_open());
    open(&mut rt, "r:trigger");
    hit(&mut rt, "ArrowRight");
    hit(&mut rt, "Enter");
    assert_eq!(rt.state().reaction.as_deref(), Some("🎉"));
    assert_eq!(focused(&rt), "r:trigger");
}

#[test]
fn a_mood_is_set_with_the_keys_and_named() {
    let mut rt = run(popping(), pops, 700.0);
    rt.focus("mood:slider");
    hit(&mut rt, "End");
    assert_eq!(node(&mut rt, "mood:slider")["role"], "slider");
    assert!(rt.state().mood.value() > 0.9);
    hit(&mut rt, "Home");
    assert!(rt.state().mood.value() < 0.1);
}

fn empty(_: &(), cx: &Cx) -> El<()> {
    let labels = TreeSelectLabels {
        name: "t".into(),
        placeholder: "t".into(),
    };
    col()
        .size(300.0, 300.0)
        .child(
            ListBox::new("l", "l", [], &BTreeSet::new())
                .height(f32::NAN)
                .build(cx),
        )
        .child(ChoiceCards::new("c", "c", [], &BTreeSet::new()).build(cx))
        .child(TagChoice::new("g", "g", [], &BTreeSet::new()).build(cx))
        .child(VariantPicker::new("v", "v", [], None).build(cx))
        .child(OptionPills::new("o", "o", [], &BTreeSet::new()).build(cx))
        .child(TreeSelect::new("t", labels, [], &BTreeSet::new()).build(cx))
        .child(ReactionPicker::new("r", "r", []).build(cx))
        .child(RankPicker::new("n", "n", Some(255)).max(0).build(cx))
        .child(MoodPicker::new("m", "m", [] as [&str; 0]).build(cx))
}

#[test]
fn nothing_to_choose_from_still_draws() {
    let mut rt = run((), empty, 300.0);
    rt.focus("l");
    hit(&mut rt, "ArrowDown");
}
