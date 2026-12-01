//! The scripts in `scripts/host` are what a host of another system has to get right in what it
//! sends to the runtime: a resize while something moves, a change of display scale, a dead key
//! and a space, a composition that Enter ends, a window with nothing to do. Each runs here on
//! every system; a host translates its events into the calls and keys the script names.

use std::path::Path;

use weft::motion::Motion;
use weft::script::{self, Options};
use weft::{Color, Cx, El, Runtime, col, el, text, text_field};

#[derive(Default)]
struct Page {
    line: String,
    changes: u32,
    submits: u32,
    wide: bool,
}

fn view(s: &Page, cx: &Cx) -> El<Page> {
    col()
        .pad(20.0)
        .gap(12.0)
        .fill(Color::WHITE)
        .child(
            text_field("line")
                .w(240.0)
                .pad(8.0)
                .value(&s.line)
                .on_change(|s: &mut Page, _, new| {
                    s.line = new.to_string();
                    s.changes += 1;
                })
                .on_submit(|s: &mut Page, _| s.submits += 1),
        )
        .child(
            el().key("go")
                .size(60.0, 24.0)
                .on_press(|s: &mut Page| s.wide = !s.wide),
        )
        .child(
            el().key("bar")
                .h(24.0)
                .w(if s.wide { 200.0 } else { 40.0 })
                .animate(Motion::ease(0.4)),
        )
        .child(el().key("fill").h(24.0).w_full())
        .child(text(format!("scale {}", cx.scale())).key("scale-readout"))
        .child(text(s.changes.to_string()).key("changes"))
        .child(text(s.submits.to_string()).key("submits"))
}

fn run(name: &str) {
    let path = Path::new("scripts/host").join(format!("{name}.weft"));
    let source = std::fs::read_to_string(&path).expect("the script is there");
    let mut rt = Runtime::new(Page::default(), view, (400.0, 300.0), 1.0, false);
    let opts = Options::new(path.display().to_string(), std::env::temp_dir());
    if let Err(e) = script::run(&mut rt, &source, &opts) {
        panic!("{e}");
    }
}

macro_rules! scripts {
    ($($test:ident: $file:literal),* $(,)?) => {
        $(#[test] fn $test() { run($file); })*

        #[test]
        fn every_script_of_the_folder_is_run() {
            let mut have: Vec<String> = std::fs::read_dir("scripts/host")
                .unwrap()
                .map(|e| e.unwrap().path().file_stem().unwrap().to_string_lossy().into_owned())
                .collect();
            have.sort();
            let mut run = vec![$($file.to_string()),*];
            run.sort();
            assert_eq!(have, run);
        }
    };
}

scripts!(
    a_resize_during_an_animation: "resize-during-animation",
    a_change_of_scale: "scale-change",
    a_dead_key_and_a_space: "dead-key-space",
    a_composition_ended_by_enter: "composition-ends-with-enter",
    an_idle_window_draws_nothing: "idle-draws-nothing",
);
