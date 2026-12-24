//! The parts of `devices`: what a person sees and can do with them.

use weft::{Cx, El, KeyEvent, Runtime, col, el, text};
use weft_kit::{
    AppGrid, AppItem, ControlLevel, ControlTiles, DynamicIsland, Keypad, Notice, NoticeBanner,
    NoticeModel, NowPlaying, NowPlayingLabels, PhoneFrame, PhoneStatusBar, PhoneStatusLabels,
    SoftKeyboard, SoftKeyboardLabels, SoftTap, WindowFrame, tile_step, track_time,
};

#[derive(Default)]
struct Ui {
    presses: u32,
    dialled: String,
    taps: Vec<SoftTap>,
    opened: String,
    notice: bool,
    banner: NoticeModel,
    island: bool,
    level: f32,
    seek: f32,
}

fn inside(key: &str) -> El<Ui> {
    col().w_full().h_full().child(
        col()
            .key(key.to_string())
            .size(120.0, 40.0)
            .focusable()
            .on_press(|s: &mut Ui| s.presses += 1)
            .child(text("Go")),
    )
}

fn frames(_: &Ui, cx: &Cx) -> El<Ui> {
    col()
        .child(
            PhoneFrame::new("phone", inside("on-phone"))
                .scale(0.5)
                .build(cx),
        )
        .child(
            WindowFrame::new("window", inside("on-window"))
                .scale(f32::NAN)
                .size(f32::INFINITY, 0.0)
                .build(cx),
        )
}

#[test]
fn what_is_in_a_scaled_frame_is_pressed_where_it_is_drawn() {
    let mut rt = Runtime::new(Ui::default(), frames, (900.0, 900.0), 1.0, false);
    let frame = rt.rect_of("phone").unwrap();
    let (w, h) = PhoneFrame::<Ui>::outer(false);
    assert_eq!((frame.w, frame.h), (w * 0.5, h * 0.5));
    let go = rt.rect_of("on-phone").unwrap();
    assert!((go.w - 60.0).abs() < 0.5, "{go:?}");
    assert!(go.x >= frame.x && go.y >= frame.y, "{go:?} in {frame:?}");
    rt.press_at(go.x + go.w - 2.0, go.y + go.h - 2.0);
    assert_eq!(rt.state().presses, 1);
    // A scale that is no number and a size no window has draw at sane ones.
    let window = rt.rect_of("window").unwrap();
    assert_eq!((window.w, window.h), (720.0, 160.0));
}

fn keys(s: &Ui, cx: &Cx) -> El<Ui> {
    col()
        .w(400.0)
        .child(
            Keypad::new("pad", "Dial pad")
                .on_key(|s: &mut Ui, _, c| s.dialled.push(c))
                .on_delete("Delete", |s: &mut Ui, _| {
                    s.dialled.pop();
                })
                .build(cx),
        )
        .child(
            SoftKeyboard::new(
                "kb",
                SoftKeyboardLabels {
                    name: "Keyboard".into(),
                    shift: "Shift".into(),
                    delete: "Erase".into(),
                    numbers: "123".into(),
                    letters: "ABC".into(),
                    space: "space".into(),
                    enter: "return".into(),
                },
            )
            .shift(true)
            .pressed(None::<String>)
            .on_tap(|s: &mut Ui, _, tap| s.taps.push(tap))
            .build(cx),
        )
        .child(
            AppGrid::new(
                "apps",
                "Apps",
                (0..5).map(|i| {
                    AppItem::new(format!("a{i}"), format!("App {i}"), weft::Builtin::Zap).badge(i)
                }),
            )
            .dock([AppItem::new("d0", "Dock", weft::Builtin::Zap)])
            .on_open(|s: &mut Ui, _, id| s.opened = id)
            .build(cx),
        )
        .child(el().h(s.presses as f32))
}

fn key(rt: &mut Runtime<Ui>, name: &str) {
    rt.key_down(&KeyEvent::new(name));
}

fn focused(rt: &Runtime<Ui>) -> String {
    rt.focused().map(|k| k.to_string()).unwrap_or_default()
}

#[test]
fn a_keypad_takes_digits_typed_and_walks_with_the_arrows() {
    let mut rt = Runtime::new(Ui::default(), keys, (500.0, 1400.0), 1.0, false);
    rt.focus("pad:1");
    key(&mut rt, "ArrowRight");
    key(&mut rt, "ArrowDown");
    assert_eq!(focused(&rt), "pad:5");
    key(&mut rt, "Enter");
    key(&mut rt, "9");
    key(&mut rt, "#");
    assert_eq!(rt.state().dialled, "59#");
    assert_eq!(focused(&rt), "pad:#");
    key(&mut rt, "Backspace");
    assert_eq!(rt.state().dialled, "59");
}

#[test]
fn the_soft_keyboard_taps_the_key_typed_as_a_capital_under_shift() {
    let mut rt = Runtime::new(Ui::default(), keys, (500.0, 1400.0), 1.0, false);
    rt.focus("kb:q");
    key(&mut rt, "h");
    key(&mut rt, "Backspace");
    key(&mut rt, "ArrowDown");
    assert_eq!(focused(&rt), "kb:a");
    key(&mut rt, "Enter");
    assert_eq!(
        rt.state().taps,
        [
            SoftTap::Text("H".into()),
            SoftTap::Delete,
            SoftTap::Text("A".into())
        ]
    );
}

#[test]
fn the_arrows_cross_from_the_apps_to_the_dock_and_back() {
    let mut rt = Runtime::new(Ui::default(), keys, (500.0, 1400.0), 1.0, false);
    rt.focus("apps:a3");
    key(&mut rt, "ArrowDown");
    assert_eq!(focused(&rt), "apps:a4", "a short last row ends the step");
    key(&mut rt, "ArrowDown");
    assert_eq!(focused(&rt), "apps:d0");
    key(&mut rt, "ArrowUp");
    key(&mut rt, "Enter");
    assert_eq!(rt.state().opened, "a4");
}

#[test]
fn grid_steps_stop_at_the_edges() {
    assert_eq!(tile_step(0, 10, 4, "ArrowLeft", false), None);
    assert_eq!(tile_step(0, 10, 4, "ArrowLeft", true), Some(1));
    assert_eq!(tile_step(7, 10, 4, "ArrowDown", false), Some(9));
    assert_eq!(tile_step(9, 10, 4, "ArrowDown", false), None);
    assert_eq!(tile_step(3, 10, 0, "ArrowUp", false), Some(2));
    assert_eq!(tile_step(0, 0, 4, "End", false), None);
}

#[test]
fn track_times_read_as_clocks() {
    assert_eq!(track_time(72.4), "1:12");
    assert_eq!(track_time(3723.0), "1:02:03");
    assert_eq!(track_time(-4.0), "0:00");
    assert_eq!(track_time(f32::NAN), "0:00");
}

fn screen(s: &Ui, cx: &Cx) -> El<Ui> {
    col()
        .w(360.0)
        .child(
            NoticeBanner::new(
                "banner",
                s.notice
                    .then(|| Notice::new("n", "Platform change").source("Rail")),
            )
            .bind(&s.banner, |s: &mut Ui| &mut s.banner)
            .on_dismiss("Dismiss", |s: &mut Ui, _, _| s.notice = false)
            .on_open(|s: &mut Ui, _, id| s.opened = id)
            .build(cx),
        )
        .child(
            DynamicIsland::new("island", "Timer", s.island)
                .panel(|_| col().h(80.0).child(text("Four minutes")))
                .on_change(|s: &mut Ui, _, on| s.island = on)
                .build(cx),
        )
        .child(
            ControlTiles::new("tiles", "Controls")
                .level(ControlLevel::new(
                    "volume",
                    "Volume",
                    weft::Builtin::Volume,
                    s.level,
                ))
                .on_level(|s: &mut Ui, _, (_, v)| s.level = v)
                .build(cx),
        )
        .child(
            NowPlaying::new(
                "player",
                "Low Tide",
                "Harbours",
                NowPlayingLabels {
                    play: "Play".into(),
                    pause: "Pause".into(),
                    previous: "Previous".into(),
                    next: "Next".into(),
                    position: "Position".into(),
                },
            )
            .progress(s.seek, 100.0)
            .on_seek(|s: &mut Ui, _, to| s.seek = to)
            .build(cx),
        )
        .child(
            PhoneStatusBar::new(
                "status",
                "9:41",
                PhoneStatusLabels {
                    signal: "Signal".into(),
                    network: "Network".into(),
                    battery: "Battery".into(),
                    charging: "charging".into(),
                },
            )
            .battery(f32::NAN)
            .signal(200)
            .build(cx),
        )
}

fn screen_app() -> Runtime<Ui> {
    let ui = Ui {
        notice: true,
        ..Ui::default()
    };
    Runtime::new(ui, screen, (500.0, 1200.0), 1.0, false)
}

#[test]
fn a_banner_goes_by_a_swipe_or_escape_and_opens_by_a_press() {
    let mut rt = screen_app();
    let r = rt.rect_of("banner:n").unwrap();
    let (x, y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
    // A short pull comes back and opens nothing.
    rt.pointer_down(x, y);
    rt.pointer_move(x, y - 12.0);
    rt.pointer_up(x, y - 12.0);
    assert!(rt.state().notice);
    rt.pointer_down(x, y);
    rt.pointer_move(x, y - 60.0);
    rt.pointer_up(x, y - 60.0);
    assert!(!rt.state().notice, "swiped away");
    assert_eq!(rt.state().opened, "", "a swipe is no press");

    let mut rt = screen_app();
    rt.focus("banner:n");
    key(&mut rt, "Enter");
    assert_eq!(rt.state().opened, "n");
    key(&mut rt, "Escape");
    assert!(!rt.state().notice);
}

#[test]
fn the_island_grows_on_a_press_and_escape_shuts_it() {
    let mut rt = screen_app();
    rt.focus("island");
    key(&mut rt, "Enter");
    assert!(rt.state().island);
    key(&mut rt, "Escape");
    assert!(!rt.state().island);
}

#[test]
fn sliders_move_by_the_keys_and_stay_in_range() {
    let mut rt = screen_app();
    rt.focus("tiles:volume");
    key(&mut rt, "ArrowDown");
    assert_eq!(rt.state().level, 0.0);
    key(&mut rt, "End");
    key(&mut rt, "ArrowUp");
    assert_eq!(rt.state().level, 1.0);
    rt.focus("player:position");
    key(&mut rt, "ArrowRight");
    key(&mut rt, "ArrowRight");
    assert_eq!(rt.state().seek, 10.0);
    key(&mut rt, "End");
    key(&mut rt, "ArrowRight");
    assert_eq!(rt.state().seek, 100.0);
}
