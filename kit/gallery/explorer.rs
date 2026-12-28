//! Search and stage the same scenes the command line can open directly.

use weft::{
    Act, Align, Cx, El, KeyEvent, Role, SchemeChoice, col, row, text, text_field, wrap_row,
};
use weft_kit::{Button, ButtonSize, ButtonVariant, Segmented};

use crate::{Kit, pages, scenes};

#[derive(Default)]
pub struct Explorer {
    query: String,
    browse: bool,
    appearance: usize,
}

pub fn select(s: &mut Kit, a: &mut Act, scene: scenes::Scene) {
    s.show(scene);
    if std::mem::take(&mut s.explorer.browse) {
        a.focus("browse-scenes");
    }
}

fn choose(s: &mut Kit, a: &mut Act, scene: scenes::Scene) {
    select(s, a, scene);
    #[cfg(target_arch = "wasm32")]
    crate::web::push(scene.id);
}

fn browse(s: &Kit, cx: &Cx) -> El<Kit> {
    let t = cx.theme();
    let mut list = col()
        .key("scene-list")
        .role(Role::List)
        .label("Scenes")
        .h(0.0)
        .grow(1.0)
        .scroll_y()
        .gap(t.spacing.s1);
    let mut group = None;
    for scene in scenes::ALL
        .iter()
        .copied()
        .filter(|scene| scene.matches(&s.explorer.query))
    {
        if group != Some(scene.page) {
            group = Some(scene.page);
            list = list.child(
                text(scene.page.name())
                    .pad_xy(t.spacing.s2, t.spacing.s1)
                    .role(Role::Heading)
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.semibold)
                    .color(t.colors.text_muted),
            );
        }
        let selected = s.scene.is_some_and(|active| active.id == scene.id);
        list = list.child(
            row()
                .key(format!("story-{}", scene.id))
                .role(Role::ListItem)
                .label(scene.title)
                .selected(selected)
                .focusable()
                .focus_ring(t.colors.focus_ring)
                .h(34.0)
                .align(Align::Center)
                .pad_xy(t.spacing.s2, 0.0)
                .radius(t.radii.medium)
                .fill(if selected {
                    t.colors.selection
                } else {
                    weft::Color::TRANSPARENT
                })
                .hover_fill(if selected {
                    t.colors.selection
                } else {
                    pages::hover(t)
                })
                .cursor(weft::Cursor::Pointer)
                .on_press_with(move |s, a| choose(s, a, scene))
                .on_key_with(move |s: &mut Kit, a: &mut Act, ev: &KeyEvent| {
                    if ev.mods.cmd || ev.mods.ctrl || ev.mods.alt {
                        return false;
                    }
                    let delta = match ev.key.as_str() {
                        "ArrowUp" => -1,
                        "ArrowDown" => 1,
                        _ => return false,
                    };
                    let found: Vec<_> = scenes::ALL
                        .iter()
                        .filter(|candidate| candidate.matches(&s.explorer.query))
                        .collect();
                    let Some(at) = found.iter().position(|candidate| candidate.id == scene.id)
                    else {
                        return false;
                    };
                    let next = (at as isize + delta).rem_euclid(found.len() as isize) as usize;
                    a.focus(format!("story-{}", found[next].id));
                    true
                })
                .child(
                    text(if scene.isolated {
                        scene.title
                    } else {
                        "Overview"
                    })
                    .font_size(t.text.sm.size)
                    .color(t.colors.text_strong),
                ),
        );
    }
    if group.is_none() {
        list = list.child(
            text("No matching scenes.")
                .pad(t.spacing.s2)
                .color(t.colors.text_muted),
        );
    }
    col()
        .key("browse-panel")
        .fill(t.colors.raised)
        .pad(t.spacing.s2)
        .gap(t.spacing.s2)
        .child(pages::input(
            t,
            text_field("scene-search")
                .label("Find a component")
                .placeholder("Find a component")
                .value(&s.explorer.query)
                .on_change(|s: &mut Kit, _, value| s.explorer.query = value.to_owned())
                .on_submit(|s: &mut Kit, a| {
                    if let Some(scene) = scenes::ALL
                        .iter()
                        .copied()
                        .find(|scene| scene.matches(&s.explorer.query))
                    {
                        choose(s, a, scene);
                    }
                }),
        ))
        .child(list)
}

pub fn view(s: &Kit, cx: &Cx) -> El<Kit> {
    if s.page == crate::Page::Media && s.media.is_full_window() {
        return pages::full_window(s, cx);
    }
    let t = cx.theme();
    let compact = cx.size().0 < 700.0;
    let mut bar = wrap_row()
        .gap(t.spacing.s2)
        .line_gap(t.spacing.s2)
        .align(Align::Center);
    if compact {
        bar = bar.child(
            Button::new(
                "browse-scenes",
                if s.explorer.browse {
                    "Preview"
                } else {
                    "Browse"
                },
            )
            .variant(ButtonVariant::Secondary)
            .size(ButtonSize::Small)
            .on_press(|s: &mut Kit, a| {
                s.explorer.browse = !s.explorer.browse;
                if s.explorer.browse {
                    a.focus("scene-search");
                }
            })
            .build(cx),
        );
    }
    let appearance = Segmented::new(
        "gallery-appearance",
        "Appearance",
        ["System", "Light", "Dark"],
    )
    .selected(Some(s.explorer.appearance))
    .on_select(|s: &mut Kit, a, i| {
        s.explorer.appearance = i;
        a.set_scheme(match i {
            1 => SchemeChoice::Light,
            2 => SchemeChoice::Dark,
            _ => SchemeChoice::System,
        });
    })
    .build(cx);
    let reduce = cx.reduced_motion();
    let reduce_motion = Button::new(
        "gallery-motion",
        if reduce {
            "Motion: reduced"
        } else {
            "Motion: full"
        },
    )
    .variant(ButtonVariant::Ghost)
    .size(ButtonSize::Small)
    .on_press(move |_, a| a.set_reduced_motion(!reduce))
    .build(cx);
    let active = s
        .scene
        .and_then(|selected| scenes::ALL.iter().position(|scene| scene.id == selected.id));
    let navigation = row().gap(t.spacing.s1).children(
        [
            (
                "scene-prev",
                "Previous",
                active.and_then(|i| i.checked_sub(1)),
            ),
            ("scene-next", "Next", active.map(|i| i + 1)),
        ]
        .into_iter()
        .map(|(key, label, index)| {
            let target = index.and_then(|i| scenes::ALL.get(i)).copied();
            let button = Button::new(key, label)
                .variant(ButtonVariant::Ghost)
                .size(ButtonSize::Small);
            match target {
                Some(scene) => button.on_press(move |s, a| choose(s, a, scene)),
                None => button.disabled(true),
            }
            .build(cx)
        }),
    );
    let stage = || {
        col()
            .key("gallery-preview")
            .w(0.0)
            .grow(1.0)
            .child(crate::scene_content(s, cx).grow(1.0))
    };
    let content = if compact {
        if s.explorer.browse {
            browse(s, cx).grow(1.0)
        } else {
            row().grow(1.0).h(0.0).child(stage())
        }
    } else {
        row()
            .grow(1.0)
            .h(0.0)
            .gap(t.spacing.s2)
            .child(browse(s, cx).w(224.0).shrink(0.0))
            .child(stage())
    };
    let root = col()
        .fill(t.colors.page)
        .child(
            bar.pad(t.spacing.s2)
                .fill(t.colors.raised)
                .child(
                    text("Component gallery")
                        .role(Role::Heading)
                        .font_size(t.text.md.size)
                        .weight(t.text.weight.bold)
                        .color(t.colors.text_strong),
                )
                .child(appearance)
                .child(reduce_motion)
                .child(navigation),
        )
        .child(content);
    crate::with_overlays(root, s, cx)
}
