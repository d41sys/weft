//! Stable scene names shared by the picker, command line, and browser links.

use crate::Page;

#[derive(Clone, Copy)]
pub struct Scene {
    pub id: &'static str,
    pub title: &'static str,
    pub page: Page,
    pub isolated: bool,
}

macro_rules! scenes {
    ($($page:ident: $id:literal => [$($story:literal : $title:literal),+ $(,)?]),+ $(,)?) => {
        pub const ALL: &[Scene] = &[$(
            Scene { id: $id, title: Page::$page.name(), page: Page::$page, isolated: false },
            $(Scene { id: $story, title: $title, page: Page::$page, isolated: true },)+
        )+];
    };
}

scenes! {
    Actions: "actions" => [
        "button-states": "Button states",
        "button-variants": "Button variants",
        "icon-buttons": "Sizes and icon buttons",
        "button-loading": "Loading buttons",
        "menu": "Menu",
        "popover": "Popover",
        "select": "Grouped select",
        "file-tabs": "File tabs",
        "page": "Page and toolbar",
    ],
    Controls: "controls" => [
        "text-input": "Text input states",
        "text-area": "Text area states",
        "checkbox": "Checkbox",
        "choices": "Radio and segmented controls",
        "switch": "Switch",
        "slider": "Slider",
        "stepper": "Stepper",
        "field": "Labelled field",
        "combobox": "Combobox",
    ],
    Feedback: "feedback" => [
        "progress": "Progress bar",
        "spinner": "Spinner",
        "badge": "Badge",
        "avatar": "Avatar",
        "notices": "Banner and empty state",
        "toast": "Toast",
    ],
    Shell: "shell" => [
        "toolbar": "Toolbar and breadcrumb",
        "tabs": "Tabs",
        "shortcut": "Keyboard hints",
        "card": "Card",
        "hover-card": "Hover card",
        "dialog": "Dialog and sheets",
        "split": "Split view",
        "sidebar": "Sidebar",
    ],
    Chat: "chat" => [
        "composer": "Composer and suggestions",
    ],
    Media: "media" => [
        "player": "Video player",
        "microphone": "Microphone and level meter",
    ],
    Data: "data" => [
        "table": "Table",
        "tree": "Tree",
        "file-tree": "File tree",
        "diff": "Diff",
    ],
}

pub fn get(id: &str) -> Option<Scene> {
    ALL.iter().copied().find(|scene| scene.id == id)
}

impl Scene {
    pub fn matches(self, query: &str) -> bool {
        query.split_whitespace().all(|word| {
            [self.id, self.title, self.page.name()]
                .into_iter()
                .any(|text| {
                    text.as_bytes()
                        .windows(word.len())
                        .any(|part| part.eq_ignore_ascii_case(word.as_bytes()))
                })
        })
    }
}
