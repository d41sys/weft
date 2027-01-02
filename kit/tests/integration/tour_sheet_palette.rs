//! The tour with its light, the sheet that rests at several heights, and the palette that asks
//! and previews.

use crate::common;

use common::{focused, key, node, rect};
use weft::{Cx, El, KeyEvent, Role, Runtime, col, el, text};
use weft_kit::{
    Command, CommandAsk, CommandGroup, CommandItem, CommandModel, CommandPalette, Edge, Sheet,
    SheetModel, SheetStop, Tour, TourLabels, TourModel, TourStep,
};

fn button(key: &'static str) -> El<Ui> {
    el().key(key)
        .role(Role::Button)
        .label(key)
        .focusable()
        .size(80.0, 28.0)
        .on_press(|_| {})
}

#[derive(Default)]
struct Ui {
    steps: Vec<TourStep>,
    tour: TourModel,
    ended: Vec<bool>,
    sheet: bool,
    closes: bool,
    stops: SheetModel,
    palette: CommandModel,
    chosen: Vec<String>,
    ran: Vec<(String, Vec<String>)>,
    /// The keys that came to the root.
    leaked: Vec<String>,
}

fn view(s: &Ui, cx: &Cx) -> El<Ui> {
    let mut root = col()
        .size(800.0, 600.0)
        .on_key(|s: &mut Ui, ev| {
            s.leaked.push(ev.key.clone());
            false
        })
        .child(button("start"))
        .child(el().h(200.0))
        .child(button("target"));
    root = root.children(
        Tour::new(
            "tour",
            s.steps.clone(),
            &s.tour,
            |s: &mut Ui| &mut s.tour,
            TourLabels {
                next: "Next".into(),
                back: "Back".into(),
                done: "Done".into(),
                close: "End tour".into(),
            },
        )
        .on_end(|s: &mut Ui, _, finished| s.ended.push(finished))
        .build(cx),
    );
    if s.sheet {
        let mut sheet = Sheet::new("sheet", "Team", Edge::Bottom).stops(
            [
                SheetStop::px("Peek", 200.0),
                SheetStop::part("Half", 0.5),
                SheetStop::part("Full", 1.0),
            ],
            &s.stops,
            |s: &mut Ui| &mut s.stops,
            "Sheet height",
        );
        if s.closes {
            sheet = sheet
                .close_label("Close")
                .on_dismiss(|s: &mut Ui, _| s.sheet = false);
        }
        root = root.children(sheet.child(button("inside")).build(cx));
    }
    if s.palette.is_open() {
        let items = [
            CommandItem::new("open", "Open project"),
            CommandItem::new("move", "Move project…").asks([
                CommandAsk::choice("Folder", "Where to", ["Work", "Home"]),
                CommandAsk::text("New name", "Type a name"),
            ]),
        ];
        root = root.children(
            CommandPalette::new(
                "palette",
                Command::new("cmd", &s.palette, |s: &mut Ui| &mut s.palette)
                    .group(CommandGroup::new("Project", items))
                    .preview(|id, _| Some(text(id.repeat(if id == "open" { 1 } else { 90 }))))
                    .on_select(|s: &mut Ui, _, id| s.chosen.push(id))
                    .on_run("Back", |s: &mut Ui, _, id, answers| {
                        s.ran.push((id, answers));
                        s.palette.close();
                    }),
            )
            .on_dismiss(|s: &mut Ui, _| s.palette.close())
            .build(cx),
        );
    }
    root
}

fn runtime(change: impl FnOnce(&mut Ui) + 'static) -> Runtime<Ui> {
    let mut rt = Runtime::new(Ui::default(), view, (800.0, 600.0), 1.0, false);
    rt.advance(1.0);
    rt.focus("start");
    rt.update(move |s, _| change(s));
    rt.advance(1.0);
    rt
}

// ---- Tour ----

fn toured() -> Runtime<Ui> {
    runtime(|s| {
        s.steps = vec![
            TourStep::new("Hello", "A look round."),
            TourStep::new("This one", "It does things.").target("target"),
            TourStep::new("Gone", "It is not there.").target("nowhere"),
        ];
        s.tour.start();
    })
}

/// The middle of the element's box.
fn middle(rt: &mut Runtime<Ui>, key: &str) -> (f32, f32) {
    let r = rect(rt, key);
    (r.x + r.w / 2.0, r.y + r.h / 2.0)
}

#[test]
fn the_light_is_round_the_target_and_slides_there() {
    let mut rt = toured();
    assert_eq!(middle(&mut rt, "tour:light"), (400.0, 300.0));
    assert_eq!(focused(&rt), "tour:card:next");
    key(&mut rt, "Enter");
    rt.advance(1.0);
    let (light, target) = (rect(&mut rt, "tour:light"), rect(&mut rt, "target"));
    let target_middle = middle(&mut rt, "target");
    assert_eq!(middle(&mut rt, "tour:light"), target_middle);
    // As far past the target on every side, and past the window wherever the target is.
    assert_eq!(light.w - target.w, light.h - target.h);
    assert!(light.x < -800.0 && light.right() > 1600.0);
    let card = rect(&mut rt, "tour");
    assert!(card.y > target.bottom() + 8.0, "the card is off the light");
    // A target that is not there is as none: the card is in the middle again.
    key(&mut rt, "Enter");
    rt.advance(1.0);
    assert_eq!(middle(&mut rt, "tour"), (400.0, 300.0));
}

#[test]
fn a_press_on_the_dim_keeps_the_tour_and_escape_after_it_ends_it() {
    let mut rt = toured();
    rt.press_at(20.0, 580.0);
    rt.advance(1.0);
    assert!(rt.state().tour.is_open());
    key(&mut rt, "Escape");
    rt.advance(1.0);
    assert!(!rt.state().tour.is_open());
    assert_eq!(rt.state().ended, [false]);
    assert_eq!(focused(&rt), "start", "the focus comes back");
}

#[test]
fn escape_ends_the_tour_after_a_press_on_the_words_of_its_card() {
    for words in ["tour:card:title:0", "tour:card:body:0"] {
        let mut rt = toured();
        let (x, y) = middle(&mut rt, words);
        rt.press_at(x, y);
        key(&mut rt, "Escape");
        rt.advance(1.0);
        assert!(!rt.state().tour.is_open(), "{words}");
        assert!(rt.state().leaked.is_empty(), "{:?}", rt.state().leaked);
        assert_eq!(focused(&rt), "start");
    }
}

#[test]
fn going_back_to_the_first_step_leaves_the_focus_in_the_tour() {
    for by_key in [true, false] {
        let mut rt = toured();
        key(&mut rt, "Enter");
        rt.advance(1.0);
        rt.update(|s, _| s.leaked.clear());
        if by_key {
            rt.focus("tour:card:back");
            key(&mut rt, "Enter");
        } else {
            let (x, y) = middle(&mut rt, "tour:card:back");
            rt.press_at(x, y);
        }
        rt.advance(1.0);
        assert_eq!(rt.state().tour.step(), Some(0));
        assert_eq!(focused(&rt), "tour:card:next");
        rt.update(|s, _| s.leaked.clear());
        key(&mut rt, "Escape");
        rt.advance(1.0);
        assert!(!rt.state().tour.is_open());
        assert!(rt.state().leaked.is_empty(), "{:?}", rt.state().leaked);
        assert_eq!(focused(&rt), "start");
    }
}

#[test]
fn the_light_keeps_its_size_while_the_window_changes_its_own() {
    let mut rt = toured();
    key(&mut rt, "Enter");
    rt.advance(1.0);
    let light = rect(&mut rt, "tour:light");
    for size in [(1600.0, 900.0), (500.0, 400.0)] {
        rt.resize(size, 1.0);
        for _ in 0..20 {
            rt.advance(1.0 / 60.0);
            let now = rect(&mut rt, "tour:light");
            assert_eq!((now.w, now.h), (light.w, light.h));
        }
    }
}

#[test]
fn going_through_ends_it_as_finished_and_back_goes_back() {
    let mut rt = toured();
    key(&mut rt, "Enter");
    rt.press_key("tour:card:back");
    assert_eq!(rt.state().tour.step(), Some(0));
    for _ in 0..3 {
        rt.press_key("tour:card:next");
        rt.advance(1.0);
    }
    assert_eq!(rt.state().ended, [true]);
    assert!(rt.rect_of("tour").is_none());
}

#[test]
fn a_tour_of_no_steps_shows_nothing() {
    let mut rt = runtime(|s| s.tour.start());
    assert!(rt.rect_of("tour").is_none());
    assert!(rt.rect_of("tour:light").is_none());
    assert_eq!(focused(&rt), "start");
}

// ---- Sheet with stops ----

fn sheet(closes: bool) -> Runtime<Ui> {
    runtime(move |s| {
        s.sheet = true;
        s.closes = closes;
        s.stops = SheetModel::new(1);
    })
}

fn tall(rt: &mut Runtime<Ui>) -> f32 {
    rt.advance(1.0);
    rect(rt, "sheet").h
}

/// Takes the sheet by the grip and moves it `dy` in `steps` ticks, then holds it still for `rest`
/// seconds before letting it go.
fn pull(rt: &mut Runtime<Ui>, dy: f32, steps: usize, rest: f32) {
    let (x, y) = middle(rt, "sheet:grip");
    rt.pointer_down(x, y);
    for i in 1..=steps {
        rt.pointer_move(x, y + dy * i as f32 / steps as f32);
        rt.advance(1.0 / 60.0);
    }
    for _ in 0..(rest * 60.0) as usize {
        rt.advance(1.0 / 60.0);
    }
    rt.pointer_up(x, y + dy);
}

#[test]
fn a_sheet_let_go_slides_to_the_nearest_stop_or_on_with_the_speed_of_the_hand() {
    let mut rt = sheet(true);
    assert_eq!(tall(&mut rt), 300.0);
    // Held still, a short way is not enough for the next stop.
    pull(&mut rt, -60.0, 10, 0.5);
    assert_eq!(tall(&mut rt), 300.0);
    // The same way at speed is.
    pull(&mut rt, -60.0, 3, 0.0);
    assert_eq!(tall(&mut rt), 560.0);
    pull(&mut rt, 200.0, 20, 0.5);
    assert_eq!(tall(&mut rt), 300.0);
    // A flick down stops at the lowest: it does not throw the sheet away from above it.
    pull(&mut rt, 90.0, 2, 0.0);
    assert_eq!(tall(&mut rt), 200.0);
    assert!(rt.state().sheet);
}

#[test]
fn a_held_sheet_follows_the_hand_and_gives_past_its_last_stops() {
    let mut rt = sheet(true);
    let (x, y) = middle(&mut rt, "sheet:grip");
    rt.pointer_down(x, y);
    rt.pointer_move(x, y - 50.0);
    rt.advance(0.0);
    assert_eq!(rect(&mut rt, "sheet").h, 350.0);
    rt.pointer_move(x, y - 300.0);
    rt.advance(0.0);
    let over = rect(&mut rt, "sheet").h;
    assert!(over > 560.0 && over < 580.0, "{over}");
    // Under its lowest stop it is no shorter; it sinks.
    rt.pointer_move(x, y + 150.0);
    rt.advance(0.0);
    let low = rect(&mut rt, "sheet");
    assert_eq!((low.h, low.y), (200.0, 450.0));
    rt.pointer_up(x, y + 150.0);
}

#[test]
fn a_sheet_pulled_far_under_its_lowest_stop_closes_when_it_can() {
    let mut rt = sheet(true);
    pull(&mut rt, 230.0, 20, 0.5);
    rt.advance(1.0);
    assert!(!rt.state().sheet);
    assert!(rt.rect_of("sheet").is_none());
    let mut rt = sheet(false);
    pull(&mut rt, 230.0, 20, 0.5);
    assert_eq!(tall(&mut rt), 200.0);
}

#[test]
fn a_sheet_closed_in_the_hand_opens_again_at_its_stop() {
    for by_app in [false, true] {
        let mut rt = sheet(true);
        let (x, y) = middle(&mut rt, "sheet:grip");
        rt.pointer_down(x, y);
        rt.pointer_move(x, y + 90.0);
        rt.advance(0.1);
        if by_app {
            rt.update(|s, _| s.sheet = false);
        } else {
            key(&mut rt, "Escape");
        }
        rt.advance(1.0);
        assert!(!rt.state().sheet);
        rt.pointer_up(x, y + 20.0);
        rt.update(|s, _| s.sheet = true);
        assert_eq!(tall(&mut rt), 300.0, "closed by the app: {by_app}");
        assert_eq!(rect(&mut rt, "sheet").y, 300.0);
    }
}

#[test]
fn a_sheet_dragged_by_its_close_button_is_not_closed() {
    let mut rt = sheet(true);
    let (x, y) = middle(&mut rt, "sheet:close");
    rt.pointer_down(x, y);
    for i in 1..=10 {
        rt.pointer_move(x, y - 15.0 * i as f32);
        rt.advance(1.0 / 60.0);
    }
    rt.advance(0.5);
    rt.pointer_up(x, y - 150.0);
    assert_eq!(tall(&mut rt), 560.0);
    assert!(rt.state().sheet);
    rt.press_key("sheet:close");
    assert!(!rt.state().sheet);
}

#[test]
fn the_grip_is_a_slider_and_a_press_on_it_goes_round_the_stops() {
    let mut rt = sheet(true);
    let grip = node(&mut rt, "sheet:grip");
    assert_eq!(grip["role"], "slider");
    assert_eq!(grip["name"], "Sheet height");
    assert!(grip.to_string().contains("Half"), "{grip}");
    rt.focus("sheet:grip");
    key(&mut rt, "ArrowUp");
    assert_eq!(tall(&mut rt), 560.0);
    key(&mut rt, "ArrowUp");
    assert_eq!(rt.state().stops.stop(), 2, "there is none over the last");
    key(&mut rt, "Home");
    assert_eq!(tall(&mut rt), 200.0);
    for stop in [1, 2, 0] {
        pull(&mut rt, 0.0, 1, 0.0);
        rt.advance(1.0);
        assert_eq!(rt.state().stops.stop(), stop);
    }
}

// ---- Palette ----

fn palette() -> Runtime<Ui> {
    runtime(|s| s.palette.open())
}

fn query(rt: &Runtime<Ui>) -> String {
    rt.state().palette.query().to_string()
}

#[test]
fn a_command_asks_its_questions_and_runs_with_the_answers() {
    let mut rt = palette();
    rt.type_text("move");
    key(&mut rt, "Enter");
    rt.advance(1.0);
    assert_eq!(rt.state().palette.asking(), Some("move"));
    assert_eq!(query(&rt), "");
    assert_eq!(node(&mut rt, "cmd:search")["name"], "Folder");
    key(&mut rt, "ArrowDown");
    key(&mut rt, "Enter");
    rt.advance(1.0);
    // Words are asked for: nothing typed is no answer.
    rt.type_text("   ");
    rt.update(|s, _| s.leaked.clear());
    key(&mut rt, "Enter");
    assert!(rt.state().ran.is_empty());
    assert!(rt.state().leaked.is_empty(), "{:?}", rt.state().leaked);
    rt.type_text("Loom ");
    key(&mut rt, "Enter");
    let answers = vec!["Home".to_string(), "Loom".to_string()];
    assert_eq!(rt.state().ran, [("move".to_string(), answers)]);
    assert!(
        rt.state().chosen.is_empty(),
        "on_select is for the ones that ask nothing"
    );
    // Opened again it is at its list.
    rt.update(|s, _| s.palette.open());
    rt.advance(1.0);
    assert!(rt.rect_of("cmd:item:open").is_some());
}

#[test]
fn a_return_still_held_answers_no_question() {
    let mut rt = palette();
    rt.press_key("cmd:item:move");
    rt.advance(1.0);
    rt.update(|s, _| s.leaked.clear());
    rt.key_down(&KeyEvent::new("Enter").repeated());
    rt.advance(1.0);
    assert!(rt.rect_of("cmd:ask0:Work").is_some());
    assert!(rt.state().leaked.is_empty(), "{:?}", rt.state().leaked);
    key(&mut rt, "Enter");
    rt.advance(1.0);
    assert!(rt.rect_of("cmd:ask1:list").is_some());
}

#[test]
fn escape_and_backspace_go_back_a_question_with_what_was_typed_there() {
    let mut rt = palette();
    rt.type_text("mov");
    key(&mut rt, "Enter");
    rt.type_text("wo");
    key(&mut rt, "Enter");
    rt.advance(1.0);
    rt.type_text("x");
    key(&mut rt, "Backspace");
    assert_eq!(query(&rt), "", "with words in it the key is the field's");
    assert!(rt.rect_of("cmd:ask1:list").is_some());
    key(&mut rt, "Backspace");
    rt.advance(1.0);
    assert_eq!(query(&rt), "wo");
    assert!(rt.rect_of("cmd:ask0:Work").is_some());
    key(&mut rt, "Escape");
    rt.advance(1.0);
    assert_eq!(query(&rt), "mov");
    assert_eq!(rt.state().palette.asking(), None);
    assert_eq!(focused(&rt), "cmd:search");
    key(&mut rt, "Escape");
    assert!(!rt.state().palette.is_open());
}

#[test]
fn the_back_button_goes_back_and_leaves_the_focus_in_the_field() {
    let mut rt = palette();
    rt.press_key("cmd:item:move");
    rt.advance(1.0);
    assert_eq!(node(&mut rt, "cmd:back")["name"], "Back: Move project…");
    rt.press_key("cmd:back");
    rt.advance(1.0);
    assert_eq!(rt.state().palette.asking(), None);
    assert_eq!(focused(&rt), "cmd:search");
    // Escape on the button is the same way back.
    rt.press_key("cmd:item:move");
    rt.advance(1.0);
    rt.focus("cmd:back");
    key(&mut rt, "Escape");
    rt.advance(1.0);
    assert!(rt.state().palette.is_open());
    assert_eq!(rt.state().palette.asking(), None);
    assert_eq!(focused(&rt), "cmd:search");
}

#[test]
fn the_palette_keeps_its_box_as_the_light_moves_and_fits_it_to_a_question() {
    let mut rt = palette();
    let (panel, list) = (rect(&mut rt, "palette"), rect(&mut rt, "cmd:list"));
    let field = rect(&mut rt, "cmd:search").y;
    assert_eq!(panel.w, 720.0);
    assert!(rt.rect_of("cmd:preview:open").is_some());
    key(&mut rt, "ArrowDown");
    rt.advance(1.0);
    assert!(rt.rect_of("cmd:preview:move").is_some());
    assert_eq!(rect(&mut rt, "palette"), panel);
    assert_eq!(rect(&mut rt, "cmd:list"), list);
    rt.type_text("zzz");
    rt.advance(1.0);
    assert_eq!(rect(&mut rt, "palette"), panel);
    for _ in 0..3 {
        key(&mut rt, "Backspace");
    }
    key(&mut rt, "ArrowDown");

    // A question has no preview beside it: the box eases to what it has to show.
    key(&mut rt, "Enter");
    rt.advance(0.05);
    let between = rect(&mut rt, "palette").h;
    assert_eq!(rect(&mut rt, "cmd:search").y, field, "the typing stays");
    rt.advance(1.0);
    let asked = rect(&mut rt, "palette").h;
    assert_eq!(rect(&mut rt, "cmd:search").y, field);
    assert!(
        asked < between && between < panel.h,
        "{asked} {between} {}",
        panel.h
    );
    let list = rect(&mut rt, "cmd:ask0:list");
    assert_eq!(
        list.y + list.h + 1.0,
        rect(&mut rt, "palette").y + asked,
        "nothing is under the list but the line of the box"
    );
    key(&mut rt, "Escape");
    rt.advance(1.0);
    assert_eq!(rect(&mut rt, "palette"), panel);
}
