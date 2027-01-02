//! A chat with an AI agent that runs on this computer and speaks the Agent Client Protocol
//! (`omp acp`). The agent keeps the conversations and the keys; the app shows them.
//!
//! ```text
//! cargo run -p weft-chat                                          # a window, with the agent
//! cargo run -p weft-chat -- --snap out.png --size 1100x760 [--dark]
//! cargo run -p weft-chat -- --script apps/chat/scripts/chat.weft
//! ```
//!
//! With no window (a picture, a tree, a script) the answers are written in `demo.rs`, so such a
//! run starts no process and reaches no network.

#![forbid(unsafe_code)]

mod agent;
mod chat;
mod demo;
mod models;
mod talk;
mod tool;
mod view;
mod words;

use std::path::PathBuf;

use weft::{Args, Command, Menu, MenuBar, Runtime, Shortcuts, Strings, WindowOptions, app_folder};

use chat::{Chat, Link};

const NAME: &str = "Weft Chat";

fn main() -> Result<(), String> {
    let args = Args::from_env()?;
    if args.headless() {
        let state = Chat::new(Link::Demo(demo::Demo::new()), PathBuf::from(demo::FOLDER));
        return args.launch_with(NAME, SIZE, state, view::view, |rt| {
            setup(rt);
            rt.update(|s, _| s.connect());
        });
    }
    let home = app_folder("weft-chat").ok_or("no folder to keep the chats in")?;
    let mut state = Chat::new(Link::Off, home.join("files"));
    std::fs::create_dir_all(&home).map_err(|e| format!("{}: {e}", home.display()))?;
    state.remember_in(home.join("model"));
    args.launch_with(NAME, SIZE, state, view::view, |rt| {
        setup(rt);
        rt.set_window_options(
            WindowOptions::default()
                // Narrower, the list of chats folds away.
                .min_size(620.0, 400.0)
                .remember("main"),
        );
        rt.on_quit(|s: &mut Chat, _, _| {
            s.leave();
            true
        });
        let proxy = rt.proxy();
        rt.update(|s, a| {
            s.reached_by(proxy);
            s.connect();
            a.focus(format!("{}:composer:field", chat::CHAT));
        });
    })
}

/// The window's size the first time.
const SIZE: (f32, f32) = (1100.0, 760.0);

/// The keys, the menus and the file panel.
fn setup(rt: &mut Runtime<Chat>) {
    rt.set_shortcuts(Shortcuts::new().bind("mod+n", "new", Chat::start));
    rt.set_menu_bar(|s: &Chat| {
        let words = Strings::new();
        MenuBar::new(NAME)
            .menu(Menu::app(NAME, []))
            .menu(Menu::file(
                &words,
                [
                    Command::new("New Chat").shortcut("new").into(),
                    Command::new("Rename Chat…")
                        .enabled(s.can_rename())
                        .action(|s: &mut Chat, _| s.rename = Some(s.talk().title.clone()))
                        .into(),
                ],
            ))
            .menu(Menu::edit(&words))
            .menu(Menu::view(&words, []))
            .menu(Menu::window(&words, []))
    });
    rt.on_file_choice(|s: &mut Chat, _, choice| {
        if choice.tag == view::ATTACH {
            s.attach(&choice.paths);
        }
    });
}
