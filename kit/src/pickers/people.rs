//! [`PersonPicker`]: find people by name and hold the chosen as chips.

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cross, Cx, El, Key, KeyEvent, Picture, Placement, Popup, Role,
    Side, col, overlay, row, text, text_field, wrap_row,
};

use super::{nothing, trigger_key};
use crate::avatar::Avatar;
use crate::button::{ButtonSize, IconButton};
use crate::choice::Tone;
use crate::input_shell::InputShell;
use crate::look::{Handler, Inset, input_font_size, pop_spring, quick, scaled};
use crate::option_row::{OptionRow, menu_surface};
use crate::tag::in_field_height;

/// Someone a [`PersonPicker`] can find.
#[derive(Clone)]
pub struct PickerPerson {
    /// What the app knows them by.
    pub id: String,
    /// Their name.
    pub name: String,
    /// Quiet words under it (a role, an address); the search reads them too.
    pub detail: Option<String>,
    /// The letters shown without a picture.
    pub initials: String,
    /// Their picture.
    pub picture: Option<Picture>,
}

impl PickerPerson {
    /// A person with a name and the initials to show for it.
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        initials: impl Into<String>,
    ) -> PickerPerson {
        PickerPerson {
            id: id.into(),
            name: name.into(),
            detail: None,
            initials: initials.into(),
            picture: None,
        }
    }

    /// Quiet words under the name.
    pub fn detail(mut self, words: impl Into<String>) -> Self {
        self.detail = Some(words.into());
        self
    }

    /// Their picture.
    pub fn picture(mut self, picture: Picture) -> Self {
        self.picture = Some(picture);
        self
    }

    fn avatar<S>(&self, cx: &Cx, size: f32) -> El<S> {
        let mut a = Avatar::new(self.name.clone(), self.initials.clone()).size(size);
        if let Some(p) = &self.picture {
            a = a.picture(p.clone());
        }
        a.build(cx).a11y_hidden(true)
    }

    fn matches(&self, query: &str) -> bool {
        crate::search::fuzzy(query, &self.name).is_some()
            || self
                .detail
                .as_ref()
                .is_some_and(|d| d.to_lowercase().contains(&query.to_lowercase()))
    }
}

/// What a [`PersonPicker`] keeps between frames: the search, whether the list is open and the
/// person the keys are on.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PersonPickerModel {
    open: bool,
    query: String,
    active: usize,
}

impl PersonPickerModel {
    /// Whether the list is open.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Closes the list and forgets the search.
    pub fn close(&mut self) {
        self.open = false;
        self.query.clear();
        self.active = 0;
    }
}

/// The words of a [`PersonPicker`], which the app gives.
#[derive(Clone)]
pub struct PersonPickerLabels {
    /// The control's name ("Reviewers").
    pub name: String,
    /// What the empty field says.
    pub placeholder: String,
    /// What the list says when nobody matches.
    pub no_matches: String,
    /// The name of the button that takes a person out ("Remove Ada").
    pub remove: Rc<dyn Fn(&str) -> String>,
}

/// A field to find people in: typing narrows the list, Up and Down walk it, Enter takes a
/// person, who becomes a chip, Backspace in the empty field takes the last one out again, and
/// Escape closes the list.
pub struct PersonPicker<S> {
    key: Key,
    labels: PersonPickerLabels,
    people: Vec<PickerPerson>,
    selected: Vec<String>,
    model: PersonPickerModel,
    get: Option<fn(&mut S) -> &mut PersonPickerModel>,
    on_change: Option<Handler<S, Vec<String>>>,
}

impl<S: 'static> PersonPicker<S> {
    /// A picker among `people`, with the ids in `selected` chosen, in that order.
    pub fn new(
        key: impl Into<Key>,
        labels: PersonPickerLabels,
        people: impl IntoIterator<Item = PickerPerson>,
        selected: &[String],
    ) -> PersonPicker<S> {
        PersonPicker {
            key: key.into(),
            labels,
            people: people.into_iter().collect(),
            selected: selected.to_vec(),
            model: PersonPickerModel::default(),
            get: None,
            on_change: None,
        }
    }

    /// The model the app keeps.
    pub fn bind(
        mut self,
        model: &PersonPickerModel,
        get: fn(&mut S) -> &mut PersonPickerModel,
    ) -> Self {
        self.model = model.clone();
        self.get = Some(get);
        self
    }

    /// Runs with the chosen ids after each change.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, Vec<String>) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// Builds the field, and the list while it is open.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let field_key = format!("{key}:search");
        let list_key = format!("{key}:list");
        let box_key = trigger_key(&key);
        let row_key = {
            let key = key.clone();
            move |id: &str| format!("{key}:opt:{id}")
        };
        let query = self.model.query.trim();
        let found: Vec<&PickerPerson> = self
            .people
            .iter()
            .filter(|p| !self.selected.contains(&p.id) && p.matches(query))
            .collect();
        let active = self.model.active.min(found.len().saturating_sub(1));
        let open = self.model.open;
        let ids: Rc<[String]> = found.iter().map(|p| p.id.clone()).collect();
        let take = {
            let (selected, on_change) = (self.selected.clone(), self.on_change.clone());
            let get = self.get;
            Rc::new(move |s: &mut S, a: &mut Act, id: &str| {
                if let Some(get) = get {
                    let m = get(s);
                    m.query.clear();
                    m.active = 0;
                }
                if let Some(f) = &on_change {
                    let mut next = selected.clone();
                    next.push(id.to_string());
                    f(s, a, next);
                }
            })
        };

        let nest = Inset::of(t);
        let mut chips = wrap_row()
            .grow(1.0)
            .min_w(0.0)
            .align_self(Align::Center)
            .align(Align::Center)
            .gap(nest.pad(1.0));
        for id in &self.selected {
            let Some(person) = self.people.iter().find(|p| &p.id == id) else {
                continue;
            };
            let chip_key = format!("{key}:chip:{id}");
            let mut chip = row()
                .key(chip_key.clone())
                .h(in_field_height(t))
                .shrink(0.0)
                .align(Align::Center)
                .gap(t.spacing.s1 + 2.0)
                // The face and the button each as far from the end as from the top.
                .pad_start(4.0)
                .pad_end(2.0)
                .radius(nest.radius)
                .fill(c.sunken)
                .enter(weft::Transition::fade(pop_spring()).scale(0.7))
                .exit(weft::Transition::fade(quick(t)).scale(0.8))
                .animate(crate::look::expand_spring())
                .child(person.avatar(cx, in_field_height(t) - 8.0))
                .child(
                    text(person.name.clone())
                        .font_size(input_font_size(t))
                        .color(c.text_strong)
                        .wrap(false),
                );
            if let Some(f) = &self.on_change {
                let f = Rc::clone(f);
                let next: Vec<String> =
                    self.selected.iter().filter(|v| *v != id).cloned().collect();
                chip = chip.child(
                    IconButton::new(
                        format!("{chip_key}:remove"),
                        (self.labels.remove)(&person.name),
                        Builtin::Close,
                    )
                    .size(ButtonSize::XSmall)
                    .tone(Tone::Neutral)
                    .on_press(move |s, a| {
                        a.focus(field_key_of(&chip_key));
                        f(s, a, next.clone());
                    })
                    .build(cx),
                );
            }
            chips = chips.child(chip);
        }

        let mut field = text_field(field_key.clone())
            .label(self.labels.name.clone())
            .value(&self.model.query)
            .grow(1.0)
            .min_w(scaled(t, 96.0))
            .h(in_field_height(t))
            .align(Align::Center)
            .font_size(input_font_size(t))
            .color(c.text_strong)
            .focus_ring(Color::TRANSPARENT)
            .has_popup(Popup::ListBox);
        if self.selected.is_empty() {
            field = field.placeholder(&self.labels.placeholder);
        }
        if open {
            field = field.controls(list_key.clone());
            if let Some(p) = found.get(active) {
                field = field.active_descendant(row_key(&p.id));
            }
        }
        if let Some(get) = self.get {
            let (ids, take, row_key) = (Rc::clone(&ids), Rc::clone(&take), row_key.clone());
            let (selected, on_change) = (self.selected.clone(), self.on_change.clone());
            field = field
                .on_change(move |s, _, q: &str| {
                    let m = get(s);
                    m.query = q.to_string();
                    m.open = true;
                    m.active = 0;
                })
                .on_press_with(move |s, _| get(s).open = true)
                .on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
                    let m = ev.mods;
                    if m.cmd || m.ctrl || m.alt {
                        return false;
                    }
                    let n = ids.len();
                    match ev.key.as_str() {
                        "ArrowDown" | "ArrowUp" => {
                            let down = ev.key == "ArrowDown";
                            let model = get(s);
                            if !model.open {
                                model.open = true;
                                return true;
                            }
                            if n == 0 {
                                return true;
                            }
                            model.active = (active + if down { 1 } else { n - 1 }) % n;
                            a.scroll_into_view(row_key(&ids[model.active]));
                            true
                        }
                        "Enter" if open => {
                            if let Some(id) = ids.get(active) {
                                take(s, a, id);
                            }
                            true
                        }
                        "Escape" if open => {
                            get(s).close();
                            true
                        }
                        "Backspace" if get(s).query.is_empty() && !selected.is_empty() => {
                            if let Some(f) = &on_change {
                                f(s, a, selected[..selected.len() - 1].to_vec());
                            }
                            true
                        }
                        _ => false,
                    }
                });
        }
        chips = chips.child(field);

        let mut shell = InputShell::new()
            .key(box_key.clone())
            .focused(open || cx.focus_within(&field_key))
            .multiline(true)
            .text_inset(0.0)
            .pad_y(nest.pad(1.0));
        shell = if self.selected.is_empty() {
            shell
        } else {
            shell.pad_x(nest.pad(1.0), nest.pad(1.0))
        };
        let mut frame = shell.child(chips).build(cx).w_full();
        if let Some(get) = self.get {
            frame = frame.on_focus_change_with(move |s, _, within| {
                if !within {
                    get(s).close();
                }
            });
        }
        let mut out = col().key(key.clone()).w_full().child(frame);

        if open && let Some(get) = self.get {
            let mut list = col()
                .key(list_key)
                .role(Role::ListBox)
                .label(self.labels.name.clone())
                .max_h(scaled(t, 240.0))
                .scroll_y()
                .hover_group();
            if found.is_empty() {
                list = list.child(nothing(cx, &key, &self.labels.no_matches));
            }
            for (i, person) in found.iter().enumerate() {
                let mut option = OptionRow::new(row_key(&person.id), person.name.clone())
                    .in_menu(true)
                    .lead(person.avatar(cx, 24.0))
                    .highlighted(i == active);
                if let Some(d) = &person.detail {
                    option = option.description(d.clone());
                }
                let (take, id, field) = (Rc::clone(&take), person.id.clone(), field_key.clone());
                list = list.child(
                    option
                        .on_press(move |s, a| {
                            a.focus(field.clone());
                            take(s, a, &id);
                        })
                        .build(cx),
                );
            }
            out = out.child(
                menu_surface(t, overlay())
                    .key(format!("{key}:popup"))
                    .anchor(box_key)
                    .match_anchor_width()
                    .placement(
                        Placement::default()
                            .side(Side::Bottom)
                            .cross(Cross::Start)
                            .gap(4.0),
                    )
                    .no_focus()
                    .press_through(true)
                    .on_dismiss(move |s| get(s).close())
                    .child(list),
            );
        }
        out
    }
}

/// The search field of the picker a chip keyed `<key>:chip:<id>` belongs to.
fn field_key_of(chip: &str) -> String {
    let key = chip.split_once(":chip:").map_or(chip, |(key, _)| key);
    format!("{key}:search")
}
