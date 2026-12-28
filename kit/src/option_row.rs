//! [`OptionRow`]: the one row of a menu or a list of options. A
//! [`ContextMenu`](crate::ContextMenu), a [`Select`](crate::Select), a
//! [`Combobox`](crate::Combobox), a [`Command`](crate::Command) menu and a
//! [`PopupList`](crate::PopupList) draw their rows with it.

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cx, Edges, El, Icon, Key, Role, Span, Theme, col, el, icon, rich,
    row, span, text,
};

use crate::choice::Tone;
use crate::kbd::{Kbd, KbdVariant};
use crate::look::{
    Action, Inset, grow_enter, grow_exit, held, hover, hover_selected, overlay_surface, quick,
    selected_fill, tone_ink,
};
use crate::tag::Tag;

/// The width of the column before the words that holds a check or a picture, so the words of
/// every row line up.
const LEAD_SLOT: f32 = 16.0;

/// The narrowest a menu panel is; past it, it is as wide as its widest row.
pub(crate) const MENU_MIN_W: f32 = 160.0;

/// The room between the edge of a menu panel and its rows, on every side: the kit's one inset
/// inside the panel's line.
pub(crate) fn menu_inset(t: &Theme) -> f32 {
    Inset::of(t).pad(1.0)
}

/// The corner of a row (or a search box) in a menu panel by the one inset rule, so its light
/// is concentric with the panel round it ([`overlay_radius`](crate::look::overlay_radius)).
pub(crate) fn menu_row_radius(t: &Theme) -> f32 {
    Inset::of(t).radius
}

/// The room before the words of a row: its own padding, then the check or picture column and
/// the gap after it when the menu has one.
fn words_start(t: &Theme, lead_slot: bool) -> f32 {
    let pad = t.spacing.s2 + 2.0;
    if lead_slot {
        pad + LEAD_SLOT + t.spacing.s2
    } else {
        pad
    }
}

/// The popup panel of a menu round `el`, the overlay itself: the raised popover surface with
/// its enter and exit, the inset on every side, and as wide as its widest row but never
/// narrower than [`MENU_MIN_W`].
pub(crate) fn menu_surface<S>(t: &Theme, el: El<S>) -> El<S> {
    overlay_surface(t, el)
        .transform_origin(0.5, 0.0)
        .enter(grow_enter(t))
        .exit(grow_exit(t))
        .pad(menu_inset(t))
        .min_w(MENU_MIN_W)
}

type HoverHandler<S> = Rc<dyn Fn(&mut S, &mut Act, bool)>;

/// One row of a menu or a list: a picture or a check before the words, a quiet description under
/// them, and after them a tag, a shortcut, a hint or the chevron of a submenu. It is lit while it
/// is [`OptionRow::highlighted`] (under the arrow keys or the pointer), in the danger colour when
/// it does what cannot be undone, and dimmed when disabled. Its role is `Option` unless told
/// otherwise.
pub struct OptionRow<S> {
    key: Key,
    label: String,
    role: Role,
    glyph: Option<Icon>,
    lead: Option<El<S>>,
    lead_slot: bool,
    check: Option<bool>,
    end_check: bool,
    description: Option<String>,
    matched: Vec<usize>,
    tag: Option<String>,
    shortcut: Option<Vec<String>>,
    hint: Option<String>,
    submenu: bool,
    danger: bool,
    disabled: bool,
    highlighted: bool,
    selected: bool,
    chosen: bool,
    quiet: bool,
    indent: f32,
    focusable: bool,
    standalone: bool,
    in_menu: bool,
    on_press: Option<Action<S>>,
    on_hover: Option<HoverHandler<S>>,
}

impl<S: 'static> OptionRow<S> {
    /// A row keyed `key` with these words (its name for tools).
    pub fn new(key: impl Into<Key>, label: impl Into<String>) -> OptionRow<S> {
        OptionRow {
            key: key.into(),
            label: label.into(),
            role: Role::Option,
            glyph: None,
            lead: None,
            lead_slot: false,
            check: None,
            end_check: false,
            description: None,
            matched: Vec::new(),
            tag: None,
            shortcut: None,
            hint: None,
            submenu: false,
            danger: false,
            disabled: false,
            highlighted: false,
            selected: false,
            chosen: false,
            quiet: false,
            indent: 0.0,
            focusable: false,
            standalone: false,
            in_menu: false,
            on_press: None,
            on_hover: None,
        }
    }

    /// The role of the row for tools (`Option` in a list box, `MenuItem` in a menu).
    pub fn role(mut self, role: Role) -> Self {
        self.role = role;
        self
    }

    /// A picture before the words.
    pub fn icon(mut self, glyph: impl Into<Icon>) -> Self {
        self.glyph = Some(glyph.into());
        self
    }

    /// A picture of the caller's own (an initials tile, a tinted swatch) before the words, in the
    /// place of [`OptionRow::icon`]. It sits in the same column, centred, at least as wide as an
    /// icon, so its words line up with the other rows.
    pub fn lead(mut self, lead: El<S>) -> Self {
        self.lead = Some(lead);
        self
    }

    /// Keeps the column before the words even when this row has no picture or check, so its
    /// words line up with the rows that have one.
    pub fn lead_slot(mut self, on: bool) -> Self {
        self.lead_slot = on;
        self
    }

    /// The row is a choice that is on (`true`, a check shows before the words) or off. Either
    /// way it keeps the check column, so its words stay where they are when it turns on. Tools
    /// hear an `Option` as selected or not, a row of any other role as checked or not. An
    /// `Option` that is on is drawn as the [`OptionRow::chosen`] one.
    pub fn check(mut self, on: bool) -> Self {
        self.check = Some(on);
        self
    }

    /// A check after the words, where the chevron of a submenu stands on the other rows: for a
    /// list that keeps no column before its words. It says nothing to tools; say
    /// [`OptionRow::selected`] too.
    pub fn end_check(mut self, on: bool) -> Self {
        self.end_check = on;
        self
    }

    /// The row sits in a menu panel (a dropdown's own panel, a popup list, the command palette):
    /// its corners are concentric with the panel's at the menu's inset.
    pub fn in_menu(mut self, on: bool) -> Self {
        self.in_menu = on;
        self
    }

    /// Quiet words under the label.
    pub fn description(mut self, words: impl Into<String>) -> Self {
        self.description = Some(words.into());
        self
    }

    /// The letters of the label a search matched, as char indices: they are drawn bold in the
    /// accent, so a filtered list shows why each row is in it.
    pub fn matched(mut self, at: Vec<usize>) -> Self {
        self.matched = at;
        self
    }

    /// A small [`Tag`] after the words (`3`, `New`).
    pub fn tag(mut self, words: impl Into<String>) -> Self {
        self.tag = Some(words.into());
        self
    }

    /// The keys of the row's shortcut, after the words, as an inline [`Kbd`].
    pub fn shortcut(mut self, keys: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.shortcut = Some(keys.into_iter().map(Into::into).collect());
        self
    }

    /// Quiet words in the right column (a chord written as text, a count).
    pub fn hint(mut self, words: impl Into<String>) -> Self {
        self.hint = Some(words.into());
        self
    }

    /// The row opens a submenu: a chevron after the words.
    pub fn submenu(mut self, on: bool) -> Self {
        self.submenu = on;
        self
    }

    /// The row does what cannot be undone: its words are in the danger colour, and it is lit in
    /// it.
    pub fn danger(mut self, on: bool) -> Self {
        self.danger = on;
        self
    }

    /// The row is dimmed and takes no press.
    pub fn disabled(mut self, on: bool) -> Self {
        self.disabled = on;
        self
    }

    /// The row is lit: it is the one under the arrow keys or the pointer.
    pub fn highlighted(mut self, on: bool) -> Self {
        self.highlighted = on;
        self
    }

    /// Tools hear the row as the selected option.
    pub fn selected(mut self, on: bool) -> Self {
        self.selected = on;
        self
    }

    /// The row is the chosen one of its list (the link of the route the app is on, the place a
    /// list stands on): its words are heavier and in the accent's ink, as its picture is, so it
    /// still reads as chosen while the light of the list is on another row.
    pub fn chosen(mut self, on: bool) -> Self {
        self.chosen = on;
        self
    }

    /// The words are a step quieter than the chosen row's (a link to where the app is not), so
    /// which one is chosen shows with no fill at all.
    pub fn quiet(mut self, on: bool) -> Self {
        self.quiet = on;
        self
    }

    /// The row is nested `px` deeper than the rows of its list (a link in a group): what is in
    /// it starts that much further in, while its light still spans the whole row.
    pub fn indent(mut self, px: f32) -> Self {
        self.indent = px;
        self
    }

    /// The row takes the focus (in a menu or a list box that moves the focus through its rows);
    /// the light, not a ring, shows where it is, so the list the rows are in must be a
    /// `hover_group`: its light is what follows the focus from the keyboard.
    pub fn focusable(mut self, on: bool) -> Self {
        self.focusable = on;
        self
    }

    /// The row stands on its own, outside a menu or a list box whose light follows the focus (a
    /// list of choices each reached with Tab, an action under a list): it takes the focus and
    /// shows the focus ring round itself there.
    pub fn standalone(mut self, on: bool) -> Self {
        self.standalone = on;
        self
    }

    /// Runs when the row is pressed.
    pub fn on_press(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_press = Some(Rc::new(f));
        self
    }

    /// Runs when the pointer comes onto the row (`true`) or leaves it.
    pub fn on_hover(mut self, f: impl Fn(&mut S, &mut Act, bool) + 'static) -> Self {
        self.on_hover = Some(Rc::new(f));
        self
    }

    /// Builds the row element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let lit = self.highlighted && !self.disabled;
        let ink = if self.disabled {
            c.text_faint
        } else if self.danger {
            c.danger
        } else if self.quiet {
            c.text_body
        } else {
            c.text_strong
        };
        let danger_wash = |a_dark: f32, a_light: f32| {
            c.danger
                .with_alpha(if t.scheme.is_dark() { a_dark } else { a_light })
        };
        let (rest, over, down) = if self.danger {
            (
                if lit {
                    danger_wash(0.16, 0.10)
                } else {
                    Color::TRANSPARENT
                },
                danger_wash(0.16, 0.10),
                danger_wash(0.26, 0.16),
            )
        } else {
            (
                if lit {
                    selected_fill(t)
                } else {
                    Color::TRANSPARENT
                },
                if lit { hover_selected(t) } else { hover(t) },
                held(t),
            )
        };
        let mut r = row()
            .key(self.key)
            .role(self.role)
            .label(self.label.clone())
            .w_full()
            .align(Align::Center)
            .gap(t.spacing.s2)
            .pad_xy(t.spacing.s2 + 2.0, t.spacing.s1 + 2.0)
            .radius(if self.in_menu {
                menu_row_radius(t)
            } else {
                t.radii.small
            })
            .fill(rest)
            .animate(quick(t))
            .disabled(self.disabled);
        if self.indent > 0.0 {
            // A nested row: its light spans the whole row, only what is in it starts further in.
            r = r.pad_start(t.spacing.s2 + 2.0 + self.indent);
        }
        if lit {
            // The one light of the list: it goes to the row the pointer or the keyboard is on.
            r = r.yield_fill(Color::TRANSPARENT);
        }
        if self.selected {
            r = r.selected(true);
        }
        // A checked option of a list box is selected; any other row is checked or not.
        match self.check {
            Some(on) if self.role == Role::Option => r = r.selected(on || self.selected),
            Some(on) => r = r.checked(on),
            None => {}
        }
        if self.standalone {
            r = r.focusable().focus_ring(c.focus_ring);
        } else if self.focusable {
            r = r.focusable().focus_ring(Color::TRANSPARENT);
        }
        if !self.disabled {
            r = r
                .hover_fill(over)
                .pressed_fill(down)
                .cursor(weft::Cursor::Pointer);
        }
        if self.check.is_some() || self.glyph.is_some() || self.lead.is_some() || self.lead_slot {
            let slot = el().min_w(LEAD_SLOT).min_h(LEAD_SLOT).shrink(0.0).center();
            r = r.child(if self.check == Some(true) {
                let mark = icon(Builtin::Check).size(LEAD_SLOT - 2.0).color(ink).el();
                match self.lead {
                    // The mark stands in the room of the picture it takes the place of, so
                    // the row keeps its height and its words their column.
                    Some(lead) => slot.child(lead.opacity(0.0)).child(
                        row()
                            .absolute()
                            .start(0.0)
                            .top(0.0)
                            .w_full()
                            .h_full()
                            .center()
                            .child(mark),
                    ),
                    None => slot.child(mark),
                }
            } else if let Some(lead) = self.lead {
                slot.child(lead)
            } else if let Some(g) = self.glyph {
                slot.child(
                    icon(g)
                        .size(LEAD_SLOT - 2.0)
                        .color(if self.danger || self.disabled {
                            ink
                        } else if self.chosen {
                            tone_ink(t, Tone::Accent)
                        } else if lit {
                            c.text_strong
                        } else {
                            c.text_muted
                        })
                        .el(),
                )
            } else {
                slot
            });
        }
        let words = if self.matched.is_empty() {
            text(self.label)
        } else {
            let strong = if self.danger || self.disabled {
                ink
            } else {
                c.accent
            };
            rich::<S>(label_spans(&self.label, &self.matched, strong)).label(self.label)
        }
        .font_size(t.text.menu)
        .color(ink)
        .max_lines(1)
        .tooltip_when_cut();
        // The fill of the chosen row goes with the pointer to another row; its words do not
        // give it up: the accent's ink, heavier, beside quieter rows.
        let chosen = self.chosen || (self.check == Some(true) && self.role == Role::Option);
        let words = if chosen && !self.disabled && !self.danger {
            words
                .weight(t.text.weight.semibold)
                .color(tone_ink(t, Tone::Accent))
        } else {
            words
        };
        r = match self.description {
            Some(d) => r.child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(1.0)
                    .child(words)
                    .child(text(d).font_size(t.text.xs.size).color(c.text_muted)),
            ),
            None => r.child(words.grow(1.0).min_w(0.0)),
        };
        if let Some(tag) = self.tag {
            r = r.child(Tag::new(tag).build(cx).shrink(0.0));
        }
        // A shortcut and a hint are the same quiet words at the end of the row, held well
        // clear of the label so the two never read as one.
        let quiet = if lit { c.text_body } else { c.text_muted };
        let clear = t.spacing.s4;
        if let Some(keys) = self.shortcut {
            r = r.child(
                Kbd::new(keys)
                    .variant(KbdVariant::Inline)
                    .build(cx)
                    .color(quiet)
                    .shrink(0.0)
                    .margin_start(clear),
            );
        }
        if let Some(h) = self.hint {
            r = r.child(
                text(h)
                    .font_size(t.text.xs.size)
                    .color(quiet)
                    // Short of room, the hint gives way, down to nothing, before the label
                    // loses a letter: the label is what the row is.
                    .shrink(1000.0)
                    .min_w(0.0)
                    .max_lines(1)
                    .margin_start(clear),
            );
        }
        if self.end_check {
            r = r.child(
                icon(Builtin::Check)
                    .size(LEAD_SLOT - 2.0)
                    .color(tone_ink(t, Tone::Accent))
                    .el()
                    .shrink(0.0),
            );
        }
        if self.submenu {
            r = r.child(
                icon(Builtin::ChevronRight)
                    .size(12.0)
                    .color(if lit { c.text_strong } else { c.text_muted })
                    .el(),
            );
        }
        if !self.disabled {
            if let Some(f) = self.on_hover {
                r = r.on_hover_with(move |s, a, over| f(s, a, over));
            }
            if let Some(f) = self.on_press {
                r = r.on_press_with(move |s, a| f(s, a));
            }
        }
        r
    }
}

/// The name of a group of [`OptionRow`]s in a menu or a list: quiet small words that take no
/// focus, starting where the words of the rows start, so a heading and its rows read as one
/// column.
pub struct OptionHeading {
    label: String,
    lead_slot: bool,
}

impl OptionHeading {
    /// A heading with these words.
    pub fn new(label: impl Into<String>) -> OptionHeading {
        OptionHeading {
            label: label.into(),
            lead_slot: false,
        }
    }

    /// The rows under it keep the column for a check or a picture before their words: the
    /// heading starts after that column too.
    pub fn lead_slot(mut self, on: bool) -> Self {
        self.lead_slot = on;
        self
    }

    /// Builds the heading element.
    pub fn build<S: 'static>(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        text(self.label)
            .role(Role::Heading)
            .pad_edges(Edges {
                top: t.spacing.s1 + 2.0,
                bottom: t.spacing.s1,
                ..Edges::default()
            })
            .pad_start(words_start(t, self.lead_slot))
            .pad_end(t.spacing.s2 + 2.0)
            .font_size(t.text.xs.size)
            .weight(t.text.weight.semibold)
            .color(t.colors.text_muted)
            .wrap(false)
    }
}

/// The label as runs of text: the letters at the char indices `at` are bold in `strong`.
fn label_spans(label: &str, at: &[usize], strong: Color) -> Vec<Span> {
    let styled = |words: String, matched: bool| {
        if matched {
            span(words).weight(700).color(strong)
        } else {
            span(words)
        }
    };
    let mut spans = Vec::new();
    let (mut run, mut on) = (String::new(), false);
    for (i, ch) in label.chars().enumerate() {
        let hit = at.contains(&i);
        if hit != on && !run.is_empty() {
            spans.push(styled(std::mem::take(&mut run), on));
        }
        on = hit;
        run.push(ch);
    }
    if !run.is_empty() {
        spans.push(styled(run, on));
    }
    spans
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matched_letters_are_bold_runs_in_the_strong_colour() {
        let strong = Color::rgba8(10, 20, 30, 255);
        assert_eq!(
            label_spans("Grace", &[0, 2, 3], strong),
            vec![
                span("G").weight(700).color(strong),
                span("r"),
                span("ac").weight(700).color(strong),
                span("e"),
            ]
        );
        assert_eq!(label_spans("Ada", &[], strong), vec![span("Ada")]);
    }

    #[test]
    fn a_custom_lead_takes_the_icon_slot() {
        use weft::Runtime;
        let view = |_: &(), cx: &Cx| {
            col().w(240.0).child(
                OptionRow::new("row", "Acme")
                    .icon(Builtin::Search)
                    .lead(el().key("tile").size(20.0, 20.0))
                    .build(cx),
            )
        };
        let mut rt = Runtime::new((), view, (240.0, 80.0), 1.0, false);
        rt.frame();
        let t = weft::Theme::light();
        let row = rt.rect_of("row").expect("row laid out");
        let tile = rt.rect_of("tile").expect("lead laid out");
        assert_eq!(tile.x, row.x + t.spacing.s2 + 2.0);
        assert!(((tile.y + tile.h / 2.0) - (row.y + row.h / 2.0)).abs() < 0.5);
    }
}
