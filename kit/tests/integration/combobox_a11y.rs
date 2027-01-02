//! WAI-ARIA 1.2 Combobox Pattern (`active_descendant`, `controls`, `has_popup`, `expanded`)
//! and WCAG 2.4.7 Focus Visible across `Command`/`CommandPalette`, `Combobox`, and `Suggest`.

use crate::common;

use common::{focused, has, key, list, node, rect};
use weft::{Color, Cx, El, KeyEvent, Runtime, col, el, text_field};
use weft_gfx::Cmd;
use weft_kit::{
    ComboModel, Combobox, Command, CommandGroup, CommandItem, CommandModel, CommandPalette,
    Composer, ComposerModel, MultiSelect, MultiSelectLabels, MultiSelectModel, MultiSelectOption,
    Suggestion, Trigger,
};

fn border_colors_for<S: 'static>(rt: &mut Runtime<S>, key: &str) -> Vec<Color> {
    let target = rect(rt, key);
    rt.frame()
        .cmds
        .iter()
        .filter_map(|cmd| match cmd {
            Cmd::Border {
                rect: r, colors, ..
            } if (r.x - target.x).abs() < 1.0
                && (r.y - target.y).abs() < 1.0
                && (r.w - target.w).abs() < 1.0
                && (r.h - target.h).abs() < 1.0 =>
            {
                Some(colors.top)
            }
            _ => None,
        })
        .collect()
}

// ---- Command & CommandPalette ----

struct CmdUi {
    inline: CommandModel,
    palette: CommandModel,
    ran: Vec<String>,
}

impl CmdUi {
    fn new() -> Self {
        Self {
            inline: CommandModel::new(),
            palette: CommandModel::new(),
            ran: Vec::new(),
        }
    }
}

fn sample_command(
    key: &'static str,
    model: &CommandModel,
    get: fn(&mut CmdUi) -> &mut CommandModel,
) -> Command<CmdUi> {
    Command::new(key, model, get)
        .group(CommandGroup::new(
            "Actions",
            [
                CommandItem::new("open", "Open file"),
                CommandItem::new("save", "Save file"),
                CommandItem::new("locked", "Delete workspace").disabled(true),
                CommandItem::new("quit", "Quit app"),
            ],
        ))
        .on_select(|s: &mut CmdUi, _, id| s.ran.push(id))
}

fn cmd_view(s: &CmdUi, cx: &Cx) -> El<CmdUi> {
    let mut root = col()
        .size(640.0, 520.0)
        .pad(12.0)
        .gap(12.0)
        .child(el().key("other").focusable().size(60.0, 24.0))
        .child(sample_command("cmd", &s.inline, |st| &mut st.inline).build(cx));
    if s.palette.is_open() {
        let [scrim, panel] = CommandPalette::new(
            "pal",
            sample_command("pal-cmd", &s.palette, |st| &mut st.palette),
        )
        .on_dismiss(|st: &mut CmdUi, _| st.palette.close())
        .build(cx);
        root = root.child(scrim).child(panel);
    }
    root
}

fn cmd_runtime() -> Runtime<CmdUi> {
    let mut rt = Runtime::new(CmdUi::new(), cmd_view, (640.0, 520.0), 1.0, false);
    rt.set_a11y_active(true);
    rt.frame();
    rt
}

#[test]
fn return_runs_the_first_match_that_can_run() {
    let mut rt = cmd_runtime();
    assert!(rt.focus("cmd:search"));
    // "Delete workspace", which is off, and "Quit app".
    rt.type_text("t");
    rt.frame();
    assert_eq!(node(&mut rt, "cmd:search")["active"], "cmd:item:quit");
    assert!(key(&mut rt, "Enter"));
    rt.frame();
    assert_eq!(rt.state().ran, ["quit"]);
}

#[test]
fn command_exposes_listbox_controls_popup_and_tracks_active_descendant() {
    let mut rt = cmd_runtime();

    let list_node = node(&mut rt, "cmd:list");
    assert_eq!(list_node["role"], "list-box");
    assert_eq!(node(&mut rt, "cmd:item:open")["role"], "list-box-option");

    let search = node(&mut rt, "cmd:search");
    assert_eq!(search["popup"], "listbox");
    assert_eq!(list(&search, "controls"), vec!["cmd:list"]);
    assert_eq!(search["active"], "cmd:item:open");

    assert!(rt.focus("cmd:search"));
    assert!(key(&mut rt, "ArrowDown"));
    rt.frame();
    assert_eq!(node(&mut rt, "cmd:search")["active"], "cmd:item:save");

    // The arrows go past an item that is off, both ways, and Enter never runs it.
    assert!(key(&mut rt, "ArrowDown"));
    rt.frame();
    assert_eq!(node(&mut rt, "cmd:search")["active"], "cmd:item:quit");
    assert!(key(&mut rt, "ArrowUp"));
    rt.frame();
    assert_eq!(node(&mut rt, "cmd:search")["active"], "cmd:item:save");

    // The light comes with the pointer, and a press runs the item and leaves the focus.
    let row = rect(&mut rt, "cmd:item:open");
    let at = (row.x + row.w / 2.0, row.y + row.h / 2.0);
    rt.pointer_move(at.0, at.1);
    rt.frame();
    assert_eq!(rt.state().inline.active(), 0);
    rt.pointer_down(at.0, at.1);
    rt.pointer_up(at.0, at.1);
    rt.frame();
    assert_eq!(rt.state().ran, ["open"]);
    assert_eq!(focused(&rt), "cmd:search");

    // End jumps to the last visible item; Home jumps back to the first.
    assert!(key(&mut rt, "End"));
    rt.frame();
    assert_eq!(rt.state().inline.active(), 3);
    assert_eq!(node(&mut rt, "cmd:search")["active"], "cmd:item:quit");

    // Modified Home/End must not hijack list navigation.
    rt.key_down(&KeyEvent::new("Home").ctrl());
    rt.frame();
    assert_eq!(rt.state().inline.active(), 3);
    rt.key_down(&KeyEvent::new("Home").shift());
    rt.frame();
    assert_eq!(rt.state().inline.active(), 3);

    assert!(key(&mut rt, "Home"));
    rt.frame();
    assert_eq!(rt.state().inline.active(), 0);
    assert_eq!(node(&mut rt, "cmd:search")["active"], "cmd:item:open");

    // Filtering to zero results keeps controls valid and clears active_descendant.
    rt.type_text("zzzzzz");
    rt.frame();
    let empty_search = node(&mut rt, "cmd:search");
    assert_eq!(list(&empty_search, "controls"), vec!["cmd:list"]);
    assert!(
        empty_search["active"].is_null(),
        "empty results must not emit dangling active_descendant"
    );
}

#[test]
fn a_press_on_the_empty_parts_of_a_palette_leaves_the_typing_in_its_field() {
    let mut rt = cmd_runtime();
    rt.update(|s, _| s.palette.open());
    rt.advance(1.0);
    rt.frame();
    rt.type_text("fi");
    rt.frame();

    let card = rect(&mut rt, "pal-cmd");
    let field = rect(&mut rt, "pal-cmd:search");
    let row = rect(&mut rt, "pal-cmd:item:open");
    for (what, x, y) in [
        ("the picture", card.x + 16.0, field.y + field.h / 2.0),
        ("the heading", row.x + 20.0, row.y - 8.0),
        ("the edge of the list", card.right() - 2.0, row.y + 2.0),
    ] {
        rt.pointer_down(x, y);
        assert_eq!(focused(&rt), "pal-cmd:search", "{what}");
        rt.pointer_up(x, y);
        rt.frame();
        assert_eq!(focused(&rt), "pal-cmd:search", "{what}");
        assert!(rt.state().palette.is_open(), "{what}");
    }
    assert!(rt.state().ran.is_empty());

    // The caret is where it was.
    rt.type_text("le");
    rt.frame();
    assert_eq!(rt.state().palette.query(), "file");
}

#[test]
fn a_palette_grows_and_shrinks_at_its_bottom_as_it_is_filtered() {
    let mut rt = cmd_runtime();
    rt.update(|s, _| s.palette.open());
    rt.advance(1.0);
    let (open, field) = (rect(&mut rt, "pal-cmd"), rect(&mut rt, "pal-cmd:search"));
    rt.type_text("save");
    for _ in 0..30 {
        rt.advance(1.0 / 60.0);
        assert_eq!(rect(&mut rt, "pal-cmd:search").y, field.y);
    }
    let few = rect(&mut rt, "pal-cmd");
    assert!(few.y == open.y && few.h < open.h, "{open:?} {few:?}");

    // In a window too short for it, it is inside the window's margin.
    rt.resize((640.0, 120.0), 1.0);
    rt.advance(1.0);
    let short = rect(&mut rt, "pal-cmd");
    assert!(short.y >= 8.0 && short.bottom() <= 112.0, "{short:?}");
}

#[test]
fn typing_in_a_command_box_puts_a_caret_in_it_and_no_line_round_it() {
    let mut rt = cmd_runtime();
    let line = rt.theme().colors.line;

    let resting = border_colors_for(&mut rt, "cmd");
    assert!(resting.contains(&line), "{resting:?}");
    assert!(rt.blink_delay().is_none());

    assert!(rt.focus("cmd:search"));
    rt.frame();
    assert_eq!(border_colors_for(&mut rt, "cmd"), resting);
    assert!(rt.blink_delay().is_some(), "a caret blinks in it");
}

#[test]
fn command_palette_focuses_search_with_aria_wiring_and_no_focus_line_round_it() {
    let mut rt = cmd_runtime();
    let accent = rt.theme().colors.accent;

    rt.update(|s, _| s.palette.open());
    rt.advance(1.0);
    rt.frame();

    assert_eq!(focused(&rt), "pal-cmd:search");
    let search = node(&mut rt, "pal-cmd:search");
    assert_eq!(search["popup"], "listbox");
    assert_eq!(list(&search, "controls"), vec!["pal-cmd:list"]);
    assert_eq!(search["active"], "pal-cmd:item:open");

    let borders = border_colors_for(&mut rt, "pal-cmd");
    assert!(
        !borders.is_empty() && !borders.contains(&accent),
        "the caret says where the typing goes, not a line round the palette: {borders:?}"
    );
}

#[test]
fn a_return_still_held_runs_nothing_and_a_new_one_does() {
    let mut rt = cmd_runtime();
    rt.update(|s, _| s.palette.open());
    rt.advance(1.0);
    rt.frame();

    assert!(rt.key_down(&KeyEvent::new("Enter").repeated()), "taken");
    assert!(rt.state().ran.is_empty());
    // What a Mac sends for the same key, by way of the input method.
    assert!(rt.ime_command_with("insertNewline:", true), "taken");
    assert!(rt.state().ran.is_empty());

    // An arrow that is held goes on from row to row.
    rt.key_down(&KeyEvent::new("ArrowDown").repeated());
    rt.frame();
    assert_eq!(rt.state().palette.active(), 1);

    rt.key_down(&KeyEvent::new("Enter"));
    assert!(rt.ime_command("insertNewline:"));
    assert_eq!(rt.state().ran, ["save", "save"]);
}

// ---- Combobox ----

struct ComboUi {
    combo: ComboModel,
}

fn combo_view(s: &ComboUi, cx: &Cx) -> El<ComboUi> {
    col()
        .size(420.0, 400.0)
        .pad(12.0)
        .gap(12.0)
        .child(text_field("other").w(200.0))
        .child(
            Combobox::new(
                "cb",
                "Fruit",
                ["Apple", "Apricot", "Banana", "Cherry"],
                "Nothing matches",
            )
            .bind(&s.combo, |st: &mut ComboUi| &mut st.combo)
            .build(cx),
        )
}

fn combo_runtime() -> Runtime<ComboUi> {
    let mut rt = Runtime::new(
        ComboUi {
            combo: ComboModel::new(""),
        },
        combo_view,
        (420.0, 400.0),
        1.0,
        false,
    );
    rt.set_a11y_active(true);
    rt.frame();
    rt
}

#[test]
fn combobox_exposes_popup_controls_expanded_and_active_descendant_lifecycle() {
    let mut rt = combo_runtime();

    // Closed at rest: has_popup="listbox", collapsed, no controls, no active_descendant.
    let bar = node(&mut rt, "cb");
    assert_eq!(bar["role"], "combo-box");
    assert_eq!(bar["popup"], "listbox");
    assert!(has(&bar, "collapsed"));
    assert!(list(&bar, "controls").is_empty());
    assert!(bar["active"].is_null());

    let field = node(&mut rt, "cb:field");
    assert_eq!(field["popup"], "listbox");
    assert!(list(&field, "controls").is_empty());
    assert!(field["active"].is_null());

    // Type to open narrowed list ("Apple", "Apricot"); no option active yet.
    assert!(rt.focus("cb:field"));
    rt.type_text("ap");
    rt.frame();

    let bar = node(&mut rt, "cb");
    assert!(has(&bar, "expanded"));
    assert_eq!(bar["popup"], "listbox");
    assert_eq!(list(&bar, "controls"), vec!["cb:list"]);
    assert!(bar["active"].is_null());

    let field = node(&mut rt, "cb:field");
    assert_eq!(field["popup"], "listbox");
    assert_eq!(list(&field, "controls"), vec!["cb:list"]);
    assert!(field["active"].is_null());

    // ArrowDown highlights first option -> active_descendant resolves to cb:opt:0.
    assert!(key(&mut rt, "ArrowDown"));
    rt.frame();
    assert_eq!(node(&mut rt, "cb")["active"], "cb:opt:0");
    assert_eq!(node(&mut rt, "cb:field")["active"], "cb:opt:0");

    // End jumps to last filtered option; Home jumps back to first.
    assert!(key(&mut rt, "End"));
    rt.frame();
    assert_eq!(node(&mut rt, "cb")["active"], "cb:opt:1");
    assert_eq!(node(&mut rt, "cb:field")["active"], "cb:opt:1");

    assert!(key(&mut rt, "Home"));
    rt.frame();
    assert_eq!(node(&mut rt, "cb")["active"], "cb:opt:0");
    assert_eq!(node(&mut rt, "cb:field")["active"], "cb:opt:0");

    // Filter to zero matches: controls stays wired, active_descendant is never dangling.
    rt.select_all();
    rt.type_text("zzz");
    rt.frame();
    assert_eq!(list(&node(&mut rt, "cb"), "controls"), vec!["cb:list"]);
    assert!(node(&mut rt, "cb")["active"].is_null());
    assert!(node(&mut rt, "cb:field")["active"].is_null());

    // Escape closes list: collapsed, controls and active_descendant cleared.
    assert!(key(&mut rt, "Escape"));
    rt.frame();
    let bar = node(&mut rt, "cb");
    assert!(has(&bar, "collapsed"));
    assert!(list(&bar, "controls").is_empty());
    assert!(bar["active"].is_null());
    assert!(list(&node(&mut rt, "cb:field"), "controls").is_empty());
    assert!(node(&mut rt, "cb:field")["active"].is_null());
}

#[test]
fn combobox_home_end_only_navigate_when_open_and_bar_shows_accent_focus_border() {
    let mut rt = combo_runtime();
    let accent = rt.theme().colors.accent;

    // The ring is for the keyboard (`Cx::focus_visible`): the focus comes by a key.
    key(&mut rt, "Tab");
    assert!(rt.focus("cb:field"));
    rt.advance(1.0);
    rt.frame();
    assert!(
        border_colors_for(&mut rt, "cb").contains(&accent),
        "focused Combobox must show accent border (WCAG 2.4.7)"
    );

    // Closed: Home/End must not open the list.
    key(&mut rt, "End");
    rt.frame();
    assert!(!rt.state().combo.is_open());

    // Open with ArrowDown: End jumps to last of 4 ("Cherry" at index 3), Home to 0.
    assert!(key(&mut rt, "ArrowDown"));
    rt.frame();
    assert_eq!(node(&mut rt, "cb")["active"], "cb:opt:0");

    assert!(key(&mut rt, "End"));
    rt.frame();
    assert_eq!(node(&mut rt, "cb")["active"], "cb:opt:3");

    // Shift+End should not be intercepted as list navigation.
    rt.key_down(&KeyEvent::new("Home").shift());
    rt.frame();
    assert_eq!(node(&mut rt, "cb")["active"], "cb:opt:3");

    assert!(key(&mut rt, "Home"));
    rt.frame();
    assert_eq!(node(&mut rt, "cb")["active"], "cb:opt:0");
}

// ---- MultiSelect ----

struct MultiUi {
    model: MultiSelectModel,
    chosen: Vec<String>,
}

fn multi_view(s: &MultiUi, cx: &Cx) -> El<MultiUi> {
    let labels = MultiSelectLabels {
        name: "Labels".into(),
        ..MultiSelectLabels::default()
    };
    let options = (0..30).map(|i| MultiSelectOption::new(format!("v{i}"), format!("Label {i}")));
    col().size(420.0, 500.0).pad(12.0).child(
        MultiSelect::new("ms", labels, options, s.chosen.clone())
            .bind(&s.model, |s: &mut MultiUi| &mut s.model)
            .on_change(|s: &mut MultiUi, _, next| s.chosen = next)
            .build(cx),
    )
}

#[test]
fn multi_select_is_walked_from_its_filter_like_a_combobox() {
    let mut rt = Runtime::new(
        MultiUi {
            model: MultiSelectModel::new(),
            chosen: Vec::new(),
        },
        multi_view,
        (420.0, 500.0),
        1.0,
        true,
    );
    rt.set_a11y_active(true);
    rt.update(|s, _| s.model.open());
    rt.frame();
    assert_eq!(focused(&rt), "ms:search");
    assert_eq!(node(&mut rt, "ms:list")["role"], "list-box");
    assert_eq!(list(&node(&mut rt, "ms:search"), "controls"), ["ms:list"]);
    assert_eq!(node(&mut rt, "ms:search")["active"], "ms:opt:v0");

    // Up from the first row goes to the last, which is brought into view.
    assert!(key(&mut rt, "ArrowUp"));
    rt.advance(0.5);
    rt.frame();
    assert_eq!(node(&mut rt, "ms:search")["active"], "ms:opt:v29");
    let (panel, row) = (rect(&mut rt, "ms:list"), rect(&mut rt, "ms:opt:v29"));
    assert!(
        row.y >= panel.y - 1.0 && row.y + row.h <= panel.y + panel.h + 1.0,
        "{row:?} is not in {panel:?}"
    );
    assert!(key(&mut rt, "Enter"));
    rt.frame();
    assert_eq!(rt.state().chosen, ["v29"]);

    assert!(key(&mut rt, "Home"));
    rt.advance(0.5);
    rt.frame();
    assert_eq!(node(&mut rt, "ms:search")["active"], "ms:opt:v0");

    // A press takes a row and the keys go on from there.
    let row = rect(&mut rt, "ms:opt:v2");
    let at = (row.x + row.w / 2.0, row.y + row.h / 2.0);
    rt.pointer_move(at.0, at.1);
    rt.pointer_down(at.0, at.1);
    rt.pointer_up(at.0, at.1);
    rt.frame();
    assert_eq!(rt.state().chosen, ["v29", "v2"]);
    assert_eq!(focused(&rt), "ms:search");
    assert!(key(&mut rt, "ArrowDown"));
    rt.frame();
    assert_eq!(node(&mut rt, "ms:search")["active"], "ms:opt:v3");

    // With nothing found there is no row to say or to take.
    rt.type_text("zzz");
    rt.frame();
    assert!(node(&mut rt, "ms:search")["active"].is_null());
    key(&mut rt, "ArrowDown");
    key(&mut rt, "Enter");
    assert_eq!(rt.state().chosen, ["v29", "v2"]);

    assert!(key(&mut rt, "Escape"));
    assert!(!rt.state().model.is_open());
}

// ---- Suggest (Composer) ----

struct SuggestUi {
    composer: ComposerModel,
}

fn suggest_view(s: &SuggestUi, cx: &Cx) -> El<SuggestUi> {
    col().size(480.0, 360.0).pad(12.0).child(
        Composer::new("chat", "Message", "Send")
            .suggestions("Suggestions", "No match", [Trigger::new('@')], |_| {
                ["Ada", "Grace", "Linus"]
                    .into_iter()
                    .map(|n| Suggestion::new(n).mark("mention", n.to_lowercase()))
                    .collect()
            })
            .bind(&s.composer, |st: &mut SuggestUi| &mut st.composer)
            .build(cx),
    )
}

fn suggest_runtime() -> Runtime<SuggestUi> {
    let mut rt = Runtime::new(
        SuggestUi {
            composer: ComposerModel::new(),
        },
        suggest_view,
        (480.0, 360.0),
        1.0,
        false,
    );
    rt.set_a11y_active(true);
    rt.focus("chat:field");
    rt.frame();
    rt
}

#[test]
fn suggest_wires_popup_controls_and_active_descendant_only_while_open() {
    let mut rt = suggest_runtime();

    // Closed: no popup, no controls, no active_descendant.
    let field = node(&mut rt, "chat:field");
    assert!(field["popup"].is_null());
    assert!(list(&field, "controls").is_empty());
    assert!(field["active"].is_null());

    // Open with "@": popup="listbox", controls=["chat:field:suggest:popup"], active=0.
    rt.type_text("@");
    rt.frame();
    let field = node(&mut rt, "chat:field");
    assert_eq!(field["popup"], "listbox");
    assert_eq!(list(&field, "controls"), vec!["chat:field:suggest:popup"]);
    assert_eq!(field["active"], "chat:field:suggest:0");

    // ArrowDown, End, Home track active_descendant.
    assert!(key(&mut rt, "ArrowDown"));
    rt.frame();
    assert_eq!(
        node(&mut rt, "chat:field")["active"],
        "chat:field:suggest:1"
    );

    assert!(key(&mut rt, "End"));
    rt.frame();
    assert_eq!(
        node(&mut rt, "chat:field")["active"],
        "chat:field:suggest:2"
    );

    assert!(key(&mut rt, "Home"));
    rt.frame();
    assert_eq!(
        node(&mut rt, "chat:field")["active"],
        "chat:field:suggest:0"
    );

    // Zero matches ("@zzz"): popup & controls stay wired, active_descendant is never dangling.
    rt.type_text("zzz");
    rt.frame();
    let field = node(&mut rt, "chat:field");
    assert_eq!(field["popup"], "listbox");
    assert_eq!(list(&field, "controls"), vec!["chat:field:suggest:popup"]);
    assert!(
        field["active"].is_null(),
        "zero suggestion matches must not emit dangling active_descendant"
    );

    // Escape dismisses popup -> ARIA popup relations cleared.
    assert!(key(&mut rt, "Escape"));
    rt.frame();
    let field = node(&mut rt, "chat:field");
    assert!(field["popup"].is_null());
    assert!(list(&field, "controls").is_empty());
    assert!(field["active"].is_null());
}
