//! Suggestions for a text field that offers choices when a word starts with `@` or `/`: a list
//! at the caret, narrowed by what was typed after the trigger, walked with the keys while the
//! focus stays in the field. A choice goes into the text as a mark (a mention, a file: one
//! unit for the caret and Backspace) or as words.

use std::ops::Range;
use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Cross, Cx, El, FieldSelection, Key, KeyEvent, Mark, Placement, Popup,
    Role, Side, Theme, col, icon, list, overlay, rich, row, span, text,
};

use crate::look::{Handler, hover};

/// How tall a row of the list is, in px.
const ROW_H: f32 = 32.0;

/// How many rows a page key moves over, and how many rows the list shows before it scrolls.
const PAGE: usize = 6;
const SHOWN_ROWS: usize = 8;

/// A character that starts a word of suggestions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Trigger {
    ch: char,
    line_start: bool,
}

impl Trigger {
    /// Suggestions start at a `ch` that begins a word.
    pub fn new(ch: char) -> Trigger {
        Trigger {
            ch,
            line_start: false,
        }
    }

    /// ... and only when the word is the first on its line, as a command is.
    pub fn at_line_start(mut self) -> Trigger {
        self.line_start = true;
        self
    }
}

/// One choice: a name, a line of detail, an icon, and what goes into the text.
#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion {
    label: String,
    detail: Option<String>,
    icon: Option<Builtin>,
    /// The kind of mark it makes, when it makes one, and what it carries.
    mark: Option<(String, String)>,
    /// The text put in. By default the trigger and the label, and for words a space after.
    text: Option<String>,
}

impl Suggestion {
    /// A choice named `label`: the words searched, and what an assistive tool says.
    pub fn new(label: impl Into<String>) -> Suggestion {
        Suggestion {
            label: label.into(),
            detail: None,
            icon: None,
            mark: None,
            text: None,
        }
    }

    /// A line under the name's weight, at the end of the row: what the choice is.
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// Sets a leading icon for this suggestion row.
    pub fn icon(mut self, icon: Builtin) -> Self {
        self.icon = Some(icon);
        self
    }

    /// The choice goes into the text as one mark of this kind that carries `payload` (an id).
    pub fn mark(mut self, kind: impl Into<String>, payload: impl Into<String>) -> Self {
        self.mark = Some((kind.into(), payload.into()));
        self
    }

    /// The text that goes in, instead of the trigger and the label.
    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.text = Some(text.into());
        self
    }

    /// Display label for this suggestion.
    pub fn label(&self) -> &str {
        &self.label
    }
}

/// What a suggestion list tells the app.
#[derive(Clone, Debug, PartialEq)]
pub enum SuggestEvent {
    /// The caret or the selection of the field moved (and a word was typed: it is told then).
    Select(FieldSelection),
    /// The row the keys or the pointer are on.
    Active(usize),
    /// The list was closed (Escape, or a press outside) for the word that starts at `start`
    /// (bytes): it stays closed until the caret leaves the word.
    Dismiss {
        /// Byte offset where the dismissed trigger word starts.
        start: usize,
    },
    /// A choice that is words was taken: put `with` in the place of `range` of the text, which
    /// is the trigger and what was typed after it. The caret is put after it.
    Replace {
        /// Byte range of the trigger and typed query to replace.
        range: Range<usize>,
        /// Replacement text to insert.
        with: String,
    },
    /// A choice that is a mark was taken in the word that started at `start`, and the field
    /// has it now: its kind and payload.
    Chosen {
        /// Byte offset where the replaced trigger word started.
        start: usize,
        /// Kind of mark that was inserted.
        kind: String,
        /// Payload carried by the inserted mark.
        payload: String,
    },
}

/// What a suggestion list needs the app to keep: where the caret is, which row is lit, and
/// whether the person closed the list. Keep one in the state and bind the list to it
/// ([`Suggest::bind`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SuggestModel {
    selection: FieldSelection,
    active: usize,
    dismissed: Option<usize>,
}

impl SuggestModel {
    /// Creates a default suggestion model with no active dismissal.
    pub fn new() -> SuggestModel {
        SuggestModel::default()
    }

    /// The row that is lit.
    pub fn active(&self) -> usize {
        self.active
    }

    /// Updates the model state from a suggestion event.
    pub fn apply(&mut self, ev: SuggestEvent) {
        match ev {
            SuggestEvent::Select(sel) => {
                if sel.head != self.selection.head {
                    self.active = 0;
                }
                self.selection = sel;
                if self.dismissed.is_some_and(|d| sel.head <= d) {
                    self.dismissed = None;
                }
            }
            SuggestEvent::Active(i) => self.active = i,
            SuggestEvent::Dismiss { start } | SuggestEvent::Chosen { start, .. } => {
                self.dismissed = Some(start);
                self.active = 0;
            }
            SuggestEvent::Replace { range, .. } => {
                self.dismissed = Some(range.start);
                self.active = 0;
            }
        }
    }
}

/// The word the caret is in, when it is one of suggestions: where it starts, its trigger and
/// what was typed after that.
pub(crate) fn trigger_at<'a>(
    text: &'a str,
    caret: usize,
    triggers: &[Trigger],
    marks: &[Range<usize>],
) -> Option<(usize, Trigger, &'a str)> {
    let mut caret = caret.min(text.len());
    while !text.is_char_boundary(caret) {
        caret -= 1;
    }
    let before = &text[..caret];
    let start = before
        .char_indices()
        .rev()
        .find(|(_, c)| c.is_whitespace())
        .map_or(0, |(i, c)| i + c.len_utf8());
    let word = &before[start..];
    let first = word.chars().next()?;
    let t = *triggers.iter().find(|t| t.ch == first)?;
    if t.line_start
        && before[..start]
            .rsplit('\n')
            .next()
            .is_some_and(|l| !l.is_empty())
    {
        return None;
    }
    // A trigger inside a mark is the text of the mark, not the start of a word.
    if marks.iter().any(|m| m.contains(&start)) {
        return None;
    }
    Some((start, t, &word[first.len_utf8()..]))
}

fn fold(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

/// How well `query` fits `label` and which characters (by position) it uses: the letters in
/// order, case aside. A run of letters together, at the start or after a space, scores above
/// letters spread over the name. `None` when the letters are not all there.
pub(crate) fn fuzzy(query: &str, label: &str) -> Option<(i32, Vec<usize>)> {
    let q: Vec<char> = query.chars().map(fold).collect();
    if q.is_empty() {
        return Some((0, Vec::new()));
    }
    let l: Vec<char> = label.chars().map(fold).collect();
    // A run that is the query as written beats any spread.
    let mut best: Option<(i32, Vec<usize>)> = None;
    if l.len() >= q.len() {
        for s in 0..=l.len() - q.len() {
            if l[s..s + q.len()] == q[..] {
                let boundary =
                    s == 0 || !label.chars().nth(s - 1).is_some_and(char::is_alphanumeric);
                let score = 1000 + if boundary { 200 } else { 0 } - s as i32;
                if best.as_ref().is_none_or(|b| score > b.0) {
                    best = Some((score, (s..s + q.len()).collect()));
                }
            }
        }
    }
    if best.is_some() {
        return best;
    }
    let mut at = Vec::with_capacity(q.len());
    let mut from = 0;
    for &c in &q {
        let i = (from..l.len()).find(|&i| l[i] == c)?;
        at.push(i);
        from = i + 1;
    }
    let mut score = 500 - at[0] as i32 - (l.len() as i32) / 4;
    for (k, &i) in at.iter().enumerate() {
        let boundary = i == 0 || !label.chars().nth(i - 1).is_some_and(char::is_alphanumeric);
        if boundary {
            score += 40;
        }
        if k > 0 && at[k - 1] + 1 == i {
            score += 30;
        }
    }
    Some((score, at))
}

/// A suggestion that fits the query, and where.
struct Hit {
    item: Suggestion,
    at: Vec<usize>,
}

/// The suggestions that fit `query`, the best first (as they came when it is empty).
fn narrow(items: Vec<Suggestion>, query: &str) -> Vec<Hit> {
    let mut hits: Vec<(i32, Hit)> = items
        .into_iter()
        .filter_map(|item| {
            let (score, at) = fuzzy(query, &item.label)?;
            Some((score, Hit { item, at }))
        })
        .collect();
    hits.sort_by_key(|h| std::cmp::Reverse(h.0));
    hits.into_iter().map(|(_, h)| h).collect()
}

/// The name of a suggestion as runs: the letters the query used are bold.
fn name_spans(label: &str, at: &[usize], strong: weft::Color) -> Vec<weft::Span> {
    let mut spans = Vec::new();
    let (mut run, mut on) = (String::new(), false);
    for (i, c) in label.chars().enumerate() {
        let hit = at.contains(&i);
        if hit != on && !run.is_empty() {
            spans.push(styled(std::mem::take(&mut run), on, strong));
        }
        on = hit;
        run.push(c);
    }
    if !run.is_empty() {
        spans.push(styled(run, on, strong));
    }
    spans
}

fn styled(text: String, matched: bool, strong: weft::Color) -> weft::Span {
    if matched {
        span(text).weight(700).color(strong)
    } else {
        span(text)
    }
}

/// Suggestions for a text field: [`Suggest::wrap`] gives the field the keys and the list. While
/// the caret is in a word that starts with a trigger, the list shows what fits what follows it;
/// Up and Down, Ctrl+N and Ctrl+P, Home and End, and the page keys walk it, Enter and Tab take
/// the row that is lit, Escape closes it, and a press on a row takes it. The keys belong to the
/// input method while it composes. The words are the app's.
pub struct Suggest<S> {
    key: Key,
    label: String,
    empty: String,
    triggers: Vec<Trigger>,
    text: String,
    marks: Vec<Range<usize>>,
    selection: FieldSelection,
    active: usize,
    dismissed: Option<usize>,
    width: f32,
    source: Rc<dyn Fn(char) -> Vec<Suggestion>>,
    on_event: Option<Handler<S, SuggestEvent>>,
}

impl<S: 'static> Suggest<S> {
    /// Suggestions for the field with this key. `source` gives the choices for a trigger
    /// character; `label` names the list for assistive tools and `empty` is what it says when
    /// nothing fits.
    pub fn new(
        field: impl Into<Key>,
        label: impl Into<String>,
        empty: impl Into<String>,
        triggers: impl IntoIterator<Item = Trigger>,
        source: impl Fn(char) -> Vec<Suggestion> + 'static,
    ) -> Suggest<S> {
        Suggest {
            key: field.into(),
            label: label.into(),
            empty: empty.into(),
            triggers: triggers.into_iter().collect(),
            text: String::new(),
            marks: Vec::new(),
            selection: FieldSelection::default(),
            active: 0,
            dismissed: None,
            width: 300.0,
            source: Rc::new(source),
            on_event: None,
        }
    }

    /// The text of the field, as the view gives it to the field.
    pub fn text(mut self, text: &str) -> Self {
        self.text = text.to_string();
        self
    }

    /// The marks of the text (bytes): a trigger inside one does not start a word.
    pub fn marks(mut self, marks: &[Mark]) -> Self {
        self.marks = marks.iter().map(|m| m.range.clone()).collect();
        self
    }

    /// Sets the popup width in pixels.
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Sets the handler called for suggestion events.
    pub fn on_event(mut self, f: impl Fn(&mut S, &mut Act, SuggestEvent) + 'static) -> Self {
        self.on_event = Some(Rc::new(f));
        self
    }

    /// What the model says: where the caret is, the row that is lit, and whether the list was
    /// closed.
    pub fn state(mut self, model: &SuggestModel) -> Self {
        self.selection = model.selection;
        self.active = model.active;
        self.dismissed = model.dismissed;
        self
    }

    /// The list shows and changes the model `get` finds in the state. A choice that is words
    /// still has to be put in the text by the app (`SuggestEvent::Replace`).
    pub fn bind(self, model: &SuggestModel, get: fn(&mut S) -> &mut SuggestModel) -> Self {
        self.state(model).on_event(move |s, _, ev| get(s).apply(ev))
    }

    /// The field with the keys and the list. It has to be the field `key` names.
    pub fn wrap(self, field: El<S>, cx: &Cx) -> El<S> {
        let sel = self.selection;
        let found = (sel.anchor == sel.head)
            .then(|| trigger_at(&self.text, sel.head, &self.triggers, &self.marks))
            .flatten();
        let emit = self.on_event.clone();
        let mut field = field;
        if let Some(h) = &emit {
            let h = Rc::clone(h);
            field = field.on_select(move |s, a, sel| h(s, a, SuggestEvent::Select(sel)));
        }
        let Some((start, trigger, query)) = found else {
            return field;
        };
        if self.dismissed == Some(start) {
            return field;
        }
        let hits = Rc::new(narrow((self.source)(trigger.ch), query));
        let n = hits.len();
        let active = self.active.min(n.saturating_sub(1));
        let range = start..sel.head;
        let fkey = self.key.clone();
        let list_key = format!("{}:suggest", fkey.as_str());

        // Taking row `i`: the typed word is selected, then replaced by the choice.
        let take: Handler<S, usize> = {
            let (hits, emit, fkey, range) =
                (Rc::clone(&hits), emit.clone(), fkey.clone(), range.clone());
            Rc::new(move |s, a, i| {
                let Some(hit) = hits.get(i) else {
                    return;
                };
                let item = &hit.item;
                if let Some((kind, payload)) = &item.mark {
                    let text = item
                        .text
                        .clone()
                        .unwrap_or_else(|| format!("{}{}", trigger.ch, item.label));
                    a.set_selection(fkey.clone(), range.start, range.end);
                    a.insert_mark(
                        fkey.clone(),
                        text,
                        Mark::new(0..0, kind.clone(), payload.clone()).named(item.label.clone()),
                    );
                    if let Some(h) = &emit {
                        h(
                            s,
                            a,
                            SuggestEvent::Chosen {
                                start: range.start,
                                kind: kind.clone(),
                                payload: payload.clone(),
                            },
                        );
                    }
                } else {
                    let with = item
                        .text
                        .clone()
                        .unwrap_or_else(|| format!("{}{} ", trigger.ch, item.label));
                    a.set_caret(fkey.clone(), range.start + with.len());
                    if let Some(h) = &emit {
                        h(
                            s,
                            a,
                            SuggestEvent::Replace {
                                range: range.clone(),
                                with,
                            },
                        );
                    }
                }
            })
        };

        if let Some(h) = &emit {
            let (keys, take, key) = (Rc::clone(h), Rc::clone(&take), list_key.clone());
            field = field.on_key_with(move |s, a: &mut Act, ev: &KeyEvent| {
                let m = ev.mods;
                let plain = !(m.cmd || m.ctrl || m.alt || m.shift);
                let to = match ev.key.as_str() {
                    "ArrowDown" if plain && n > 0 => Some((active + 1) % n),
                    "ArrowUp" if plain && n > 0 => Some((active + n - 1) % n),
                    "n" | "N" if m.ctrl && !(m.cmd || m.alt) && n > 0 => Some((active + 1) % n),
                    "p" | "P" if m.ctrl && !(m.cmd || m.alt) && n > 0 => Some((active + n - 1) % n),
                    "Home" if plain && n > 0 => Some(0),
                    "End" if plain && n > 0 => Some(n - 1),
                    "PageDown" if plain && n > 0 => Some((active + PAGE).min(n - 1)),
                    "PageUp" if plain && n > 0 => Some(active.saturating_sub(PAGE)),
                    _ => None,
                };
                if let Some(to) = to {
                    keys(s, a, SuggestEvent::Active(to));
                    a.scroll_to_row(key.clone(), to, Align::Stretch);
                    return true;
                }
                match ev.key.as_str() {
                    "Enter" | "Tab" if plain && n > 0 => {
                        take(s, a, active);
                        true
                    }
                    "Escape" if plain => {
                        keys(s, a, SuggestEvent::Dismiss { start });
                        true
                    }
                    _ => false,
                }
            });
        }

        let t = cx.theme().clone();
        let rows_h = (n.clamp(1, SHOWN_ROWS) as f32) * ROW_H;
        let body: El<S> = if n == 0 {
            text(self.empty.clone())
                .key(format!("{list_key}:empty"))
                .role(Role::Status)
                .h(ROW_H)
                .pad_xy(t.spacing.s3, t.spacing.s2)
                .font_size(t.text.select)
                .color(t.colors.text_muted)
        } else {
            let (hits, take, emit) = (Rc::clone(&hits), Rc::clone(&take), emit.clone());
            let row_key = list_key.clone();
            list(
                list_key.clone(),
                n,
                {
                    let row_key = row_key.clone();
                    move |i| format!("{row_key}:{i}")
                },
                move |_: &S, cx: &Cx, i| {
                    suggestion_row(cx.theme(), &hits[i], i, i == active, &row_key, &take, &emit)
                },
            )
            .estimate(|_| ROW_H)
        };
        let panel = col()
            .w(self.width)
            .h(rows_h + 2.0 * t.spacing.s1)
            .pad(t.spacing.s1)
            .fill(t.colors.raised)
            .border(
                1.0,
                if t.scheme.is_dark() {
                    t.colors.line_strong
                } else {
                    t.colors.line
                },
            )
            .radius(t.radii.medium)
            .scroll_y()
            .child(body);
        let popup_key = format!("{list_key}:popup");
        field = field
            .expanded(true)
            .has_popup(Popup::ListBox)
            .controls(popup_key.clone());
        if n > 0 {
            field = field.active_descendant(format!("{list_key}:{active}"));
        }
        let mut pop = overlay()
            .key(popup_key)
            .role(Role::ListBox)
            .label(self.label.clone())
            .anchor_caret(fkey)
            .placement(
                Placement::default()
                    .side(Side::Bottom)
                    .cross(Cross::Start)
                    .gap(4.0),
            )
            .no_focus();
        if let Some(h) = emit {
            pop = pop.on_dismiss_with(move |s, a| h(s, a, SuggestEvent::Dismiss { start }));
        }
        field.child(pop.child(panel))
    }
}

fn suggestion_row<S: 'static>(
    t: &Theme,
    hit: &Hit,
    i: usize,
    lit: bool,
    list_key: &str,
    take: &Handler<S, usize>,
    emit: &Option<Handler<S, SuggestEvent>>,
) -> El<S> {
    let c = &t.colors;
    let ink = if lit { c.on_accent } else { c.text_strong };
    let strong = if lit { c.on_accent } else { c.accent };
    let name = match &hit.item.detail {
        Some(d) => format!("{}, {d}", hit.item.label),
        None => hit.item.label.clone(),
    };
    let mut item = row()
        .key(format!("{list_key}:{i}"))
        .role(Role::Option)
        .label(name)
        .selected(lit)
        .h(ROW_H)
        .align(Align::Center)
        .gap(t.spacing.s2)
        .pad_xy(t.spacing.s3, 0.0)
        .radius(t.radii.small)
        .fill(if lit {
            c.accent
        } else {
            weft::Color::TRANSPARENT
        });
    if let Some(ic) = hit.item.icon {
        item = item.child(
            icon(ic)
                .size(16.0)
                .color(if lit { c.on_accent } else { c.text_muted })
                .el(),
        );
    }
    item = item.child(
        rich::<S>(name_spans(&hit.item.label, &hit.at, strong))
            .font_size(t.text.select)
            .color(ink)
            .grow(1.0)
            .label(hit.item.label.clone()),
    );
    if let Some(d) = &hit.item.detail {
        item = item.child(text(d.clone()).font_size(t.text.select).color(if lit {
            c.on_accent
        } else {
            c.text_muted
        }));
    }
    let pick = Rc::clone(take);
    item = item.hover_fill(if lit { c.accent } else { hover(t) });
    if let Some(h) = emit {
        let over = Rc::clone(h);
        item = item.on_hover_with(move |s, a, on| {
            if on {
                over(s, a, SuggestEvent::Active(i));
            }
        });
    }
    item.on_press_with(move |s, a| pick(s, a, i))
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT: Trigger = Trigger {
        ch: '@',
        line_start: false,
    };
    const SLASH: Trigger = Trigger {
        ch: '/',
        line_start: true,
    };

    #[test]
    fn a_word_that_starts_with_a_trigger_is_the_one_being_typed() {
        let both = [AT, SLASH];
        assert_eq!(trigger_at("hi @ab", 6, &both, &[]), Some((3, AT, "ab")));
        assert_eq!(trigger_at("hi @", 4, &both, &[]), Some((3, AT, "")));
        assert_eq!(
            trigger_at("@ab cd", 6, &both, &[]),
            None,
            "the caret is past a space"
        );
        assert_eq!(
            trigger_at("a@b", 3, &both, &[]),
            None,
            "an address is not a mention"
        );
        assert_eq!(trigger_at("/he", 3, &both, &[]), Some((0, SLASH, "he")));
        assert_eq!(
            trigger_at("x /he", 5, &both, &[]),
            None,
            "a command starts a line"
        );
        assert_eq!(trigger_at("x\n/he", 5, &both, &[]), Some((2, SLASH, "he")));
    }

    #[test]
    fn the_text_of_a_mark_does_not_start_a_word() {
        let mention = vec![Range { start: 0, end: 4 }];
        assert_eq!(trigger_at("@Ada", 4, &[AT], &mention), None);
        assert_eq!(
            trigger_at("@Ada @b", 7, &[AT], &mention),
            Some((5, AT, "b"))
        );
    }

    #[test]
    fn a_run_of_the_letters_beats_letters_spread_over_the_name() {
        let (run, at) = fuzzy("ab", "Cabal").unwrap();
        assert_eq!(at, [1, 2]);
        let (spread, _) = fuzzy("ab", "Anna Brown").unwrap();
        assert!(run > spread, "{run} {spread}");
        let (start, _) = fuzzy("ab", "Abel").unwrap();
        assert!(start > run, "the start of a name is the best place");
        assert_eq!(fuzzy("zz", "Abel"), None);
        assert_eq!(fuzzy("ABR", "anna brown").unwrap().1, [0, 5, 6]);
    }

    #[test]
    fn narrowing_keeps_the_best_first_and_notes_the_letters() {
        let items = ["Cabal", "Anna Brown", "Abel", "Zed"]
            .map(Suggestion::new)
            .to_vec();
        let hits = narrow(items, "ab");
        let names: Vec<_> = hits.iter().map(|h| h.item.label()).collect();
        assert_eq!(names, ["Abel", "Cabal", "Anna Brown"]);
        assert_eq!(hits[0].at, [0, 1]);
    }
}
