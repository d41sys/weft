//! [`ExpandingSearch`]: an icon that opens into a search field.

use std::rc::Rc;

use weft::{Act, Align, Builtin, Color, Cx, El, Key, KeyEvent, row, text_field};

use crate::button::IconButton;
use crate::choice::Tone;
use crate::input_shell::{InputShell, InputSize};
use crate::look::{Travel, eased_width, input_font_size, switch_in};

/// What an [`ExpandingSearch`] needs the app to keep.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExpandingSearchModel {
    open: bool,
    text: String,
}

impl ExpandingSearchModel {
    /// Closed and empty.
    pub fn new() -> ExpandingSearchModel {
        ExpandingSearchModel::default()
    }

    /// Whether the field is open.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// What is searched for.
    pub fn text(&self) -> &str {
        &self.text
    }
}

/// The words of an [`ExpandingSearch`].
#[derive(Clone, Debug)]
pub struct ExpandingSearchLabels {
    /// The name of the button and of the field.
    pub search: String,
    /// The name of the button that empties the field.
    pub clear: String,
    /// Shown in the empty field.
    pub placeholder: String,
}

type Searched<S> = Rc<dyn Fn(&mut S, &mut Act, String)>;

/// A search that takes the room of an icon until it is wanted: a press opens it into a field
/// with the focus in it, and it closes when the focus leaves it empty. Escape empties it, and
/// again closes it. Keyed `{key}`; the button is `{key}:open` and the field `{key}:input`.
pub struct ExpandingSearch<S> {
    key: Key,
    labels: ExpandingSearchLabels,
    width: f32,
    on_change: Option<Searched<S>>,
    model: ExpandingSearchModel,
    get: Option<fn(&mut S) -> &mut ExpandingSearchModel>,
}

impl<S: 'static> ExpandingSearch<S> {
    /// A closed search.
    pub fn new(key: impl Into<Key>, labels: ExpandingSearchLabels) -> ExpandingSearch<S> {
        ExpandingSearch {
            key: key.into(),
            labels,
            width: 240.0,
            on_change: None,
            model: ExpandingSearchModel::default(),
            get: None,
        }
    }

    /// The width of the open field, in px.
    pub fn width(mut self, px: f32) -> Self {
        self.width = if px.is_finite() { px.max(80.0) } else { 240.0 };
        self
    }

    /// Runs with what is searched for after each edit.
    pub fn on_change(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    /// The search shows and changes the model `get` finds in the state.
    pub fn bind(
        mut self,
        model: &ExpandingSearchModel,
        get: fn(&mut S) -> &mut ExpandingSearchModel,
    ) -> Self {
        self.model = model.clone();
        self.get = Some(get);
        self
    }

    /// Builds the search element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let key = self.key.as_str().to_string();
        let button_key = format!("{key}:open");
        let field_key = format!("{key}:input");
        let size = InputSize::Medium;
        let side = size.resolved_height(t);
        let open = self.model.open;
        let slot = row()
            .key(key.clone())
            .h(side)
            .w(if open { self.width } else { side })
            .shrink(0.0)
            .clip();
        let slot = eased_width(slot);

        if !open {
            let mut button = IconButton::new(button_key, self.labels.search, Builtin::Search)
                .size(size.action())
                .tone(Tone::Neutral);
            if let Some(get) = self.get {
                button = button.on_press(move |s, a| {
                    get(s).open = true;
                    a.focus(field_key.clone());
                });
            }
            return slot.child(switch_in(
                format!("{key}:closed"),
                Travel::Fade,
                t,
                row().size(side, side).center().child(button.build(cx)),
            ));
        }

        let mut field = text_field(field_key.clone())
            .label(self.labels.search)
            .value(&self.model.text)
            .placeholder(&self.labels.placeholder)
            .grow(1.0)
            .min_w(0.0)
            .h_full()
            .align(Align::Center)
            .font_size(input_font_size(t))
            .color(c.text_strong)
            .focus_ring(Color::TRANSPARENT);
        let set: Option<Searched<S>> = self.get.map(|get| {
            let then = self.on_change;
            Rc::new(move |s: &mut S, a: &mut Act, text: String| {
                get(s).text = text.clone();
                if let Some(f) = &then {
                    f(s, a, text);
                }
            }) as Searched<S>
        });
        if let (Some(get), Some(set)) = (self.get, &set) {
            let (edit, escape) = (Rc::clone(set), Rc::clone(set));
            let empty = self.model.text.is_empty();
            let back = button_key;
            field = field
                .on_change(move |s, a, v: &str| edit(s, a, v.to_string()))
                .on_key_with(move |s, a, ev: &KeyEvent| {
                    if ev.key.as_str() != "Escape" {
                        return false;
                    }
                    if empty {
                        get(s).open = false;
                        a.focus(back.clone());
                    } else {
                        escape(s, a, String::new());
                    }
                    true
                })
                .on_blur(move |s, _| {
                    let model = get(s);
                    if model.text.is_empty() {
                        model.open = false;
                    }
                });
        }
        let clear_key = format!("{key}:clear");
        let mut shell = InputShell::new()
            .focused(cx.focus_within(&key))
            // The clear button shows its own ring.
            .inner_focus(cx.focus_within(&clear_key))
            .size(size)
            .leading_icon(Builtin::Search)
            .child(field);
        if let (Some(set), false) = (set, self.model.text.is_empty()) {
            shell = shell.trailing(
                IconButton::new(clear_key, self.labels.clear, Builtin::Close)
                    .size(size.action())
                    .tone(Tone::Neutral)
                    .on_press(move |s, a| {
                        set(s, a, String::new());
                        a.focus(field_key.clone());
                    })
                    .build(cx),
            );
        }
        // As wide as the slot at each step, so its border goes with the slot's edge. The
        // widening is the whole entrance: anything that moved it too would be cut by the clip.
        slot.child(shell.build(cx).w_full())
    }
}
