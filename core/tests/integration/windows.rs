//! A second window with its own state and view, and a key chord that works in any program.

use std::rc::Rc;

use weft_core::media::fake::Fake;
use weft_core::media::{MicrophonePermission, Phase, RecordingEvent};
use weft_core::{
    Cx, El, HotKeyEvent, HotKeyId, Runtime, Sound, Video, Window, WindowId, col, text, video,
};

struct Main {
    opened: u32,
    heard: Vec<HotKeyEvent>,
}

struct Palette {
    picked: String,
}

fn main_view(s: &Main, _: &Cx) -> El<Main> {
    col().child(text(format!("opened {}", s.opened)).key("count"))
}

fn palette_view(s: &Palette, _: &Cx) -> El<Palette> {
    col()
        .child(text(format!("picked: {}", s.picked)).key("picked"))
        .child(
            text("Pick")
                .key("pick")
                .on_press(|s: &mut Palette| s.picked = "pear".into()),
        )
        .child(
            text("Done")
                .key("done")
                .on_press_with(|_: &mut Palette, a| a.close()),
        )
}

fn palette() -> Window<Palette> {
    Window::new(
        "Palette",
        (240.0, 160.0),
        Palette {
            picked: String::new(),
        },
        palette_view,
    )
}

fn main_rt() -> Runtime<Main> {
    Runtime::new(
        Main {
            opened: 0,
            heard: Vec::new(),
        },
        main_view,
        (320.0, 200.0),
        1.0,
        false,
    )
}

#[test]
fn a_window_is_not_open_until_it_is_opened_and_then_has_its_own_state_and_view() {
    let mut main = main_rt();
    let window = palette();
    assert!(!window.is_open());
    assert!(main.windows().is_empty());

    main.open_window(&window);
    assert!(window.is_open());
    assert_eq!(main.windows(), [window.id()]);
    assert_ne!(window.id(), WindowId::MAIN);
    assert_eq!(window.runtime().window_id(), window.id());
    assert_eq!(main.window_id(), WindowId::MAIN);

    // Each shows its own view, and a press in one changes only its own state.
    let mut second = window.runtime();
    assert_eq!(second.rect_of("count"), None);
    assert!(second.rect_of("picked").is_some());
    second.press_key("pick");
    assert_eq!(second.state().picked, "pear");
    drop(second);
    assert_eq!(main.state().opened, 0);
    assert_eq!(main.rect_of("picked"), None);
    assert!(main.rect_of("count").is_some());
}

#[test]
fn a_handler_opens_a_window_and_its_own_handler_closes_it() {
    let mut main = main_rt();
    let window = Rc::new(palette());
    let w = Rc::clone(&window);
    main.update(move |s, a| {
        s.opened += 1;
        a.open_window(&w);
    });
    assert!(window.is_open());
    assert_eq!(main.windows().len(), 1);
    assert_eq!(main.state().opened, 1);

    // Opening one that is open again does nothing.
    let w = Rc::clone(&window);
    main.update(move |_, a| a.open_window(&w));
    assert_eq!(main.windows().len(), 1);

    // "Done" in the window: Act::close, from its own handler.
    window.runtime().press_key("done");
    assert!(!window.is_open(), "closed by its own handler");
    assert!(main.windows().is_empty());
    // The main window is as it was.
    assert!(main.rect_of("count").is_some());
}

#[test]
fn another_window_closes_it_by_its_id() {
    let mut main = main_rt();
    let (a, b) = (palette(), palette());
    main.open_window(&a);
    main.open_window(&b);
    assert_eq!(main.windows(), [a.id(), b.id()]);
    assert_ne!(a.id(), b.id());

    let id = a.id();
    main.update(move |_, act| act.close_window(id));
    assert!(!a.is_open());
    assert!(b.is_open(), "the other stays");
    assert_eq!(main.windows(), [b.id()]);

    // An id that is not open is ignored, and the window can be opened again.
    main.update(move |_, act| act.close_window(id));
    main.open_window(&a);
    assert!(a.is_open());
    assert_eq!(main.windows(), [b.id(), a.id()]);
    main.close_window(b.id());
    main.close_window(a.id());
    assert!(main.windows().is_empty());
}

#[test]
fn the_state_of_a_closed_window_is_still_there_to_read() {
    let mut main = main_rt();
    let window = palette();
    main.open_window(&window);
    window.runtime().press_key("pick");
    main.close_window(window.id());
    assert!(!window.is_open());
    assert_eq!(window.runtime().state().picked, "pear");
}

#[test]
fn a_window_closed_by_the_system_says_so() {
    use weft_platform::Scene;
    let mut main = main_rt();
    let window = palette();
    main.open_window(&window);
    // What the host does when the person closes it.
    window.runtime().closed();
    assert!(!window.is_open());
    assert!(main.windows().is_empty());
}

// ---- Hot keys ----

fn hotkey_rt() -> Runtime<Main> {
    main_rt()
}

/// A chord nobody else holds: Ctrl Alt Cmd with a function key.
/// (Each test that registers one uses its own: they run together in one process.)
const CHORD: &str = "ctrl+alt+cmd+f11";

fn register(rt: &mut Runtime<Main>, chord: &str) -> Result<HotKeyId, String> {
    rt.register_hotkey(chord, |s, _| s.opened += 1)
}

#[test]
fn a_hot_key_is_registered_and_given_back() {
    if !cfg!(target_os = "macos") {
        let mut rt = hotkey_rt();
        assert!(register(&mut rt, CHORD).is_err(), "only macOS has them");
        return;
    }
    let mut rt = hotkey_rt();
    let id = match register(&mut rt, CHORD) {
        Ok(id) => id,
        Err(e) if e.contains("the system refused the hot key") => {
            eprintln!("the system gave no hot key to the test process: {e}: skipped");
            return;
        }
        Err(e) => panic!("the chord is free: {e}"),
    };
    assert_eq!(rt.hotkey_count(), 1);
    // The same chord twice is refused.
    assert!(register(&mut rt, CHORD).is_err());
    assert_eq!(rt.hotkey_count(), 1);

    assert!(rt.unregister_hotkey(id));
    assert!(!rt.unregister_hotkey(id), "once");
    assert_eq!(rt.hotkey_count(), 0);
    // The system has it back: it can be registered again.
    let again = register(&mut rt, CHORD).expect("free again");
    assert_ne!(again, id);
    // And dropping the runtime gives it back too.
    drop(rt);
    let mut other = hotkey_rt();
    register(&mut other, CHORD).expect("free after the runtime was dropped");
}

#[test]
fn a_press_runs_the_handler_on_the_state_through_the_loop() {
    if !cfg!(target_os = "macos") {
        return;
    }
    let mut rt = hotkey_rt();
    let id = match register(&mut rt, "ctrl+alt+cmd+f10") {
        Ok(id) => id,
        Err(e) if e.contains("the system refused the hot key") => {
            eprintln!("the system gave no hot key to the test process: {e}: skipped");
            return;
        }
        Err(e) => panic!("free: {e}"),
    };
    assert_eq!(rt.state().opened, 0);
    assert!(rt.press_hotkey(id));
    assert!(rt.press_hotkey(id));
    // Nothing ran on the thread that pressed; the loop runs what it was sent.
    assert_eq!(rt.run_proxied(), 2);
    assert_eq!(rt.state().opened, 2);
    // The view shows it.
    assert!(rt.tree().to_string().contains("opened 2"));
    rt.unregister_hotkey(id);
    assert!(!rt.press_hotkey(id));
}

#[test]
fn a_hot_key_hears_its_press_and_its_release_in_order() {
    if !cfg!(target_os = "macos") {
        let mut rt = hotkey_rt();
        let e = rt.register_hotkey_events(CHORD, |_, _, _| {}).unwrap_err();
        assert!(!e.is_empty(), "an Err that says why");
        return;
    }
    let mut rt = hotkey_rt();
    let id = match rt.register_hotkey_events("ctrl+alt+cmd+f9", |s, _, event| {
        s.heard.push(event);
    }) {
        Ok(id) => id,
        Err(e) if e.contains("the system refused the hot key") => {
            eprintln!("the system gave no hot key to the test process: {e}: skipped");
            return;
        }
        Err(e) => panic!("free: {e}"),
    };
    assert!(rt.press_hotkey(id));
    assert!(rt.release_hotkey(id));
    assert!(rt.press_hotkey(id));
    assert_eq!(rt.run_proxied(), 3);
    assert_eq!(
        rt.state().heard,
        [
            HotKeyEvent::Pressed,
            HotKeyEvent::Released,
            HotKeyEvent::Pressed
        ]
    );
    // A handler for the press alone is not called for the release.
    let plain = register(&mut rt, "ctrl+alt+cmd+f8").expect("free");
    assert!(rt.press_hotkey(plain));
    assert!(rt.release_hotkey(plain));
    assert_eq!(rt.run_proxied(), 2);
    assert_eq!(rt.state().opened, 1);
    rt.unregister_hotkey(id);
    assert!(!rt.release_hotkey(id));
}

#[test]
fn a_chord_that_is_not_one_is_refused_with_the_reason() {
    let mut rt = hotkey_rt();
    let e = register(&mut rt, "ctrl+alt+").unwrap_err();
    assert!(!e.is_empty());
    let e = register(&mut rt, "cmd+nonsense").unwrap_err();
    assert!(e.contains("nonsense"), "{e}");
    assert_eq!(rt.hotkey_count(), 0);
}

// ---- Panels ----

#[test]
fn a_panel_says_how_it_wants_to_appear_before_it_is_opened() {
    use weft_core::{Lifetime, WindowLevel, WindowOptions, WindowPlace};
    use weft_platform::Scene;

    let window = palette();
    // Left alone, a window is an ordinary one.
    let plain = Scene::window_options(&*window.runtime());
    assert_eq!(plain, WindowOptions::default());
    assert!(plain.activating && plain.resizable && !plain.borderless);
    assert_eq!(plain.level, WindowLevel::Normal);
    assert_eq!(plain.place, WindowPlace::System);

    let panel = palette()
        .level(WindowLevel::Floating)
        .borderless()
        .non_activating()
        .resizable(false)
        .place(WindowPlace::PointerScreen { x: 0.5, y: 0.25 });
    let options = Scene::window_options(&*panel.runtime());
    assert_eq!(options.level, WindowLevel::Floating);
    assert!(options.borderless && !options.activating && !options.resizable);
    assert_eq!(
        options.place,
        WindowPlace::PointerScreen { x: 0.5, y: 0.25 }
    );
    // Asking for a panel does not change how long the application runs.
    assert_eq!(
        Scene::lifetime(&*panel.runtime()),
        Lifetime::QuitWithLastWindow
    );
}

#[test]
fn a_panel_can_be_placed_by_an_anchor_point_and_a_fraction_of_the_screen() {
    use weft_core::{Anchor, WindowPlace};
    use weft_platform::{Area, place_anchored};

    // A launcher: its top edge a sixth of the way down the visible frame, centred across it.
    let place = WindowPlace::PointerScreenAnchored {
        anchor: Anchor::TOP,
        x: 0.5,
        y: 1.0 / 6.0,
    };
    let panel = palette().place(place);
    let options = weft_platform::Scene::window_options(&*panel.runtime());
    assert_eq!(options.place, place);
    assert_ne!(
        options.place,
        WindowPlace::PointerScreen {
            x: 0.5,
            y: 1.0 / 6.0
        }
    );
    // What the host does with it, on a screen whose visible frame is below the menu bar.
    let visible = Area::new(0.0, 0.0, 1440.0, 875.0);
    let (x, y) = place_anchored(visible, (520.0, 64.0), Anchor::TOP, 0.5, 1.0 / 6.0);
    assert_eq!(x, 460.0);
    assert!((875.0 - (y + 64.0) - 875.0 / 6.0).abs() < 1e-9, "{y}");
}

#[test]
fn a_panel_closes_when_it_loses_the_keys_and_opens_again_as_it_was() {
    use weft_platform::Scene;

    let mut main = main_rt();
    let panel = palette().close_on_focus_loss();
    main.open_window(&panel);
    panel.runtime().press_key("pick");

    // Gaining the keys is not losing them.
    Scene::focus_changed(&mut *panel.runtime(), true);
    assert!(panel.is_open());
    Scene::focus_changed(&mut *panel.runtime(), false);
    assert!(!panel.is_open(), "the focus went elsewhere");
    assert_eq!(main.windows(), []);

    // Nothing is lost by it: its state is there, and the next opening shows it.
    assert_eq!(panel.runtime().state().picked, "pear");
    main.open_window(&panel);
    assert!(panel.is_open());
}

#[test]
fn a_window_that_does_not_ask_stays_when_it_loses_the_keys() {
    use weft_platform::Scene;

    let mut main = main_rt();
    let window = palette();
    main.open_window(&window);
    Scene::focus_changed(&mut *window.runtime(), false);
    assert!(window.is_open());
}

#[test]
fn a_handler_for_the_loss_of_the_keys_runs_with_the_state() {
    use weft_platform::Scene;

    let mut main = main_rt();
    let window = palette().on_focus_lost(|s, _| s.picked = "lost".into());
    main.open_window(&window);
    Scene::focus_changed(&mut *window.runtime(), false);
    assert_eq!(window.runtime().state().picked, "lost");
    assert!(window.is_open());
}

#[test]
fn a_window_has_a_scheme_of_its_own() {
    use weft_core::SchemeChoice;
    use weft_platform::Scene;

    let window = palette().scheme(SchemeChoice::Dark);
    assert_eq!(Scene::appearance(&*window.runtime()), Some(true));
    let light = palette().scheme(SchemeChoice::Light);
    assert_eq!(Scene::appearance(&*light.runtime()), Some(false));
    // Following the system leaves the frame to the system.
    assert_eq!(Scene::appearance(&*palette().runtime()), None);
}

// ---- Shared FontSystem across windows ----

const FEATURES_FONT: &[u8] = include_bytes!("../../../text/tests/fixtures/features.ttf");

struct FontProbe {
    label: String,
}

fn font_probe_view(s: &FontProbe, _: &Cx) -> El<FontProbe> {
    col().align(weft_core::Align::Start).child(
        text(s.label.clone())
            .font_size(20.0)
            .shrink(0.0)
            .key("sample"),
    )
}

fn features_theme() -> weft_core::Theme {
    let mut theme = weft_core::Theme::for_scheme(weft_core::Scheme::Light);
    theme.text.family_text = "Weft Features";
    theme
}

fn first_text_layout(rt: &mut weft_core::RuntimeCore) -> std::sync::Arc<weft_text::TextLayout> {
    rt.frame()
        .cmds
        .iter()
        .find_map(|c| match c {
            weft_gfx::Cmd::Text { layout, .. } => Some(std::sync::Arc::clone(layout)),
            _ => None,
        })
        .expect("display list contains a text command")
}

#[test]
fn secondary_window_opened_from_main_shares_font_system() {
    let mut main = main_rt();
    let window = palette();
    let via_handler = Rc::new(palette());
    let grandchild = palette();
    let unrelated = main_rt();

    assert!(!main.shares_fonts_with(&unrelated));

    // Direct Runtime::open_window shares main's FontSystem.
    main.open_window(&window);
    assert!(main.shares_fonts_with(&window.runtime()));
    assert!(main.fonts().ptr_eq(&window.runtime().fonts()));

    // Act::open_window from a handler also shares main's FontSystem.
    let w = Rc::clone(&via_handler);
    main.update(move |_, act| act.open_window(&w));
    assert!(main.shares_fonts_with(&via_handler.runtime()));
    assert!(main.fonts().ptr_eq(&via_handler.runtime().fonts()));

    // Transitive sharing: a window opened from a secondary window gets the same FontSystem.
    window.runtime().open_window(&grandchild);
    assert!(main.shares_fonts_with(&grandchild.runtime()));
    assert!(window.runtime().shares_fonts_with(&grandchild.runtime()));

    // Both windows shape identical text through the shared LayoutCache and get the same Arc.
    let mut probe_main = Runtime::new(
        FontProbe {
            label: "shared layout cache".into(),
        },
        font_probe_view,
        (320.0, 200.0),
        1.0,
        false,
    );
    let probe_child = Window::new(
        "Probe",
        (320.0, 200.0),
        FontProbe {
            label: "shared layout cache".into(),
        },
        font_probe_view,
    );
    probe_main.open_window(&probe_child);

    let layout_main = first_text_layout(&mut probe_main);
    let layout_child = first_text_layout(&mut probe_child.runtime());
    assert!(
        std::sync::Arc::ptr_eq(&layout_main, &layout_child),
        "identical text shaped in sibling windows hits the shared LayoutCache"
    );
    assert_eq!(layout_main.glyphs, layout_child.glyphs);
}

#[test]
fn custom_font_registered_in_one_window_is_immediately_usable_in_sibling_window() {
    let mut main = Runtime::new(
        FontProbe { label: "fi".into() },
        font_probe_view,
        (320.0, 200.0),
        1.0,
        false,
    );
    main.set_theme(features_theme());

    let child = Window::new(
        "Child",
        (320.0, 200.0),
        FontProbe { label: "fi".into() },
        font_probe_view,
    );
    child.runtime().set_theme(features_theme());
    main.open_window(&child);

    // Lay out both windows before the custom font is registered (both fall back).
    let before_main = first_text_layout(&mut main);
    let before_child = first_text_layout(&mut child.runtime());
    assert!(std::sync::Arc::ptr_eq(&before_main, &before_child));
    assert!(!child.runtime().is_dirty());
    {
        let fonts = main.fonts();
        assert_ne!(
            fonts.font_family(before_main.glyphs[0].font),
            Some("Weft Features")
        );
    }

    // Register the custom font ONLY on main; child must detect the update without re-registering.
    let added = main
        .register_font(FEATURES_FONT.to_vec())
        .expect("custom font registers");
    assert!(added.iter().any(|f| f == "Weft Features"));
    assert!(
        child.runtime().is_dirty(),
        "sibling window notices the shared FontSystem generation bump"
    );

    let after_main = first_text_layout(&mut main);
    let after_child = first_text_layout(&mut child.runtime());
    assert!(
        std::sync::Arc::ptr_eq(&after_main, &after_child),
        "both windows shape the custom font through the same shared cache"
    );
    assert!(
        (after_main.size.w - 13.0).abs() < 0.1,
        "expected Weft Features `fi` ligature width 13.0, got {}",
        after_main.size.w
    );
    assert!(
        (after_child.size.w - 13.0).abs() < 0.1,
        "expected sibling width 13.0, got {}",
        after_child.size.w
    );
    let fonts = child.runtime().fonts();
    assert_eq!(
        fonts.font_family(after_child.glyphs[0].font),
        Some("Weft Features")
    );
}

#[test]
fn runtime_new_with_fonts_shares_font_system_and_survives_dropping_one_window() {
    let mut first = Runtime::new(
        FontProbe {
            label: "fi 11".into(),
        },
        font_probe_view,
        (320.0, 200.0),
        1.0,
        false,
    );
    let shared = first.fonts();
    let mut second = Runtime::new_with_fonts(
        FontProbe {
            label: "fi 11".into(),
        },
        font_probe_view,
        (320.0, 200.0),
        1.0,
        false,
        shared,
    );
    first.set_theme(features_theme());
    second.set_theme(features_theme());

    assert!(first.shares_fonts_with(&second));
    assert!(first.fonts().ptr_eq(&second.fonts()));

    first
        .register_font(FEATURES_FONT.to_vec())
        .expect("font registers on first");
    let first_layout = first_text_layout(&mut first);
    let second_layout = first_text_layout(&mut second);
    assert!(std::sync::Arc::ptr_eq(&first_layout, &second_layout));

    // Drop the first window completely; the second window keeps using the shared FontSystem.
    drop(first);

    second.update(|s, _| s.label = "fi".into());
    let survived_layout = first_text_layout(&mut second);
    assert!(
        (survived_layout.size.w - 13.0).abs() < 0.1,
        "surviving window still resolves registered font after sibling dropped: {}",
        survived_layout.size.w
    );
    let (_, fonts) = second.parts();
    let glyph = survived_layout.glyphs[0];
    assert_eq!(fonts.font_family(glyph.font), Some("Weft Features"));
    let bitmap = fonts.rasterize(weft_text::GlyphRasterKey {
        font: glyph.font,
        id: glyph.id,
        size_64: (glyph.size * 64.0) as u32,
        subpixel: 0,
    });
    assert!(bitmap.is_some(), "rasterization still succeeds after drop");
}

#[test]
fn interleaved_layout_paint_and_measure_across_shared_windows_does_not_deadlock() {
    let mut w1 = Runtime::new(
        FontProbe {
            label: "Window one text".into(),
        },
        font_probe_view,
        (300.0, 180.0),
        1.0,
        false,
    );
    let w2 = Window::new(
        "Window two",
        (300.0, 180.0),
        FontProbe {
            label: "Window two text".into(),
        },
        font_probe_view,
    );
    w1.open_window(&w2);
    assert!(w1.shares_fonts_with(&w2.runtime()));

    // Concurrent background worker exercising the same shared FontSystem clone while both windows
    // interleave layout, painting, parts(), and glyph rasterization on the main thread.
    let mut bg_fonts = w1.fonts();
    let worker = std::thread::spawn(move || {
        let style = weft_text::TextStyle::default();
        let runs = [weft_text::TextRun {
            range: 0..17,
            style: style.clone(),
        }];
        for width in [120.0_f32, 180.0, 240.0, 300.0] {
            let layout = bg_fonts.layout(
                "concurrent window",
                &runs,
                &weft_text::LayoutOptions {
                    max_width: Some(width),
                    ..weft_text::LayoutOptions::default()
                },
            );
            let _ = bg_fonts.metrics(&style);
            if let Some(g) = layout.glyphs.first() {
                let _ = bg_fonts.rasterize(weft_text::GlyphRasterKey {
                    font: g.font,
                    id: g.id,
                    size_64: (g.size * 64.0) as u32,
                    subpixel: 0,
                });
            }
        }
    });

    for step in 0..8u32 {
        let width = 200.0 + (step as f32) * 15.0;
        w1.resize((width, 180.0), 1.0);
        w2.runtime().resize((width + 10.0, 180.0), 1.0);

        w1.update(|s, _| s.label = format!("Window one step {step}"));
        w2.runtime()
            .update(|s, _| s.label = format!("Window two step {step}"));

        // Hold parts() on w1 while w2 also lays out, paints, and rasterizes.
        let (list1, fonts1) = w1.parts();
        let g1 = list1
            .cmds
            .iter()
            .find_map(|c| match c {
                weft_gfx::Cmd::Text { layout, .. } => layout.glyphs.first().copied(),
                _ => None,
            })
            .expect("w1 glyph");
        let _ = fonts1.rasterize(weft_text::GlyphRasterKey {
            font: g1.font,
            id: g1.id,
            size_64: (g1.size * 64.0) as u32,
            subpixel: 0,
        });

        let mut rt2 = w2.runtime();
        let (list2, fonts2) = rt2.parts();
        let g2 = list2
            .cmds
            .iter()
            .find_map(|c| match c {
                weft_gfx::Cmd::Text { layout, .. } => layout.glyphs.first().copied(),
                _ => None,
            })
            .expect("w2 glyph");
        assert!(fonts1.ptr_eq(fonts2));
        let _ = fonts2.rasterize(weft_text::GlyphRasterKey {
            font: g2.font,
            id: g2.id,
            size_64: (g2.size * 64.0) as u32,
            subpixel: 0,
        });
    }

    worker
        .join()
        .expect("background FontSystem thread finished");
}

#[test]
fn window_laid_out_before_opening_adopts_parent_fonts_and_invalidates_stale_keys() {
    let mut main = Runtime::new(
        FontProbe { label: "fi".into() },
        font_probe_view,
        (320.0, 200.0),
        1.0,
        false,
    );
    main.set_theme(features_theme());
    main.register_font(FEATURES_FONT.to_vec())
        .expect("custom font registers on main");

    // Create a window and lay it out BEFORE opening it on main, forcing its own lazy FontSystem.
    let child = Window::new(
        "Early",
        (320.0, 200.0),
        FontProbe { label: "fi".into() },
        font_probe_view,
    );
    child.runtime().set_theme(features_theme());
    let early_layout = first_text_layout(&mut child.runtime());
    assert!(!main.shares_fonts_with(&child.runtime()));
    assert_ne!(
        child
            .runtime()
            .fonts()
            .font_family(early_layout.glyphs[0].font),
        Some("Weft Features")
    );

    // Opening on main switches child to main's shared FontSystem and invalidates stale caches.
    main.open_window(&child);
    assert!(main.shares_fonts_with(&child.runtime()));
    assert!(child.runtime().is_dirty());

    let adopted_layout = first_text_layout(&mut child.runtime());
    assert!(
        (adopted_layout.size.w - 13.0).abs() < 0.1,
        "expected adopted custom font width 13.0, got {}",
        adopted_layout.size.w
    );
    let mut rt = child.runtime();
    let (_, fonts) = rt.parts();
    let g = adopted_layout.glyphs[0];
    assert_eq!(fonts.font_family(g.font), Some("Weft Features"));
    assert!(
        fonts
            .rasterize(weft_text::GlyphRasterKey {
                font: g.font,
                id: g.id,
                size_64: (g.size * 64.0) as u32,
                subpixel: 0,
            })
            .is_some()
    );
}

struct Studio {
    clip: Video,
    sound: Sound,
    heard: Vec<&'static str>,
}

fn studio() -> Window<Studio> {
    let state = Studio {
        clip: Video::from_bytes(vec![0; 4], "mp4"),
        sound: Sound::from_bytes(vec![0; 4], "wav"),
        heard: Vec::new(),
    };
    let window = Window::new("Studio", (240.0, 160.0), state, |s: &Studio, _| {
        col().child(video(&s.clip).w(100.0).h(60.0)).child(
            text("Done")
                .key("done")
                .on_press_with(|_: &mut Studio, a| a.close()),
        )
    });
    window.runtime().on_recording(|s, _, e| {
        s.heard.push(match e {
            RecordingEvent::Started => "started",
            RecordingEvent::Finished(_) => "finished",
            _ => return,
        });
    });
    window
}

/// Plays a video and a sound in the window, and records.
fn busy(window: &Window<Studio>) -> Fake {
    let fake = window.runtime().fake_media().cloned().expect("no system");
    fake.set_permission(MicrophonePermission::Granted);
    let mut rt = window.runtime();
    rt.frame();
    rt.update(|s, a| {
        a.video_play(&s.clip);
        a.sound_play(&s.sound);
        a.record_start();
    });
    for _ in 0..5 {
        rt.advance(0.1);
        rt.frame();
    }
    assert!(rt.recorder_state().active);
    assert_eq!(rt.state().heard, ["started"]);
    fake
}

fn playing(window: &Window<Studio>) -> bool {
    let rt = window.runtime();
    rt.video_state(&rt.state().clip)
        .is_some_and(|v| v.phase == Phase::Playing)
}

/// How often each of the three was told to end.
fn ends(fake: &Fake) -> [usize; 3] {
    let calls = fake.calls();
    ["video-pause", "audio-stop", "record-finish"]
        .map(|end| calls.iter().filter(|c| *c == end).count())
}

#[test]
fn a_window_that_closes_stops_what_plays_and_what_records() {
    let window = studio();
    let mut main = main_rt();
    main.open_window(&window);
    let fake = busy(&window);
    assert!(playing(&window));
    assert_eq!(ends(&fake), [0, 0, 0]);

    main.close_window(window.id());
    assert!(ends(&fake).iter().all(|n| *n > 0), "{:?}", fake.calls());
    assert!(!window.runtime().recorder_state().active);
    // What was recorded is not lost.
    assert_eq!(window.runtime().state().heard, ["started", "finished"]);

    // Opened again, it is as it was left, and quiet.
    main.open_window(&window);
    window.runtime().advance(0.5);
    window.runtime().frame();
    assert!(!playing(&window));
    assert!(!window.runtime().recorder_state().active);
}

#[test]
fn a_window_that_closes_itself_stops_them_once() {
    let window = studio();
    let mut main = main_rt();
    main.open_window(&window);
    let fake = busy(&window);
    assert!(window.runtime().press_key("done"));
    main.close_window(window.id());
    assert_eq!(ends(&fake)[2], 1);
    window.runtime().advance(0.1);
    assert_eq!(window.runtime().state().heard, ["started", "finished"]);
    assert!(!playing(&window));
}

#[test]
fn a_window_that_records_one_piece_after_another_stops_when_it_closes() {
    let window = studio();
    window.runtime().on_recording(|s, a, e| match e {
        RecordingEvent::Started => s.heard.push("started"),
        RecordingEvent::Finished(_) => {
            s.heard.push("finished");
            a.record_start();
            a.sound_play(&s.sound);
        }
        _ => {}
    });
    let mut main = main_rt();
    main.open_window(&window);
    busy(&window);
    window.runtime().update(|_, a| a.record_stop());
    window.runtime().advance(0.1);
    assert!(window.runtime().recorder_state().active, "the next piece");
    main.close_window(window.id());
    window.runtime().advance(0.1);
    assert!(!window.runtime().recorder_state().active);
    assert!(!playing(&window));
    let pieces = ["started", "finished", "started", "finished"];
    assert_eq!(window.runtime().state().heard, pieces);
}
