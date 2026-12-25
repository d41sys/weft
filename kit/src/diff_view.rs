//! A diff: the lines two texts have and do not have, set out in one column or two, with the
//! words that changed marked, the code coloured, the unchanged stretches folded away and the
//! comments of the people reading it under the lines they are about.
//!
//! Only the rows in view are built (the rows are those of a `list`), so a diff of a hundred
//! thousand lines costs what a screen of it does.

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, ColorExt, CopySep, Cursor, Cx, El, Family, Justify, Key, Role,
    Span, Theme, col, el, icon, list, rich, row, span, text,
};
use weft_md::highlight::{Kind, Token};

use crate::card::{CardStyle, card_frame};
use crate::diff::{Aligned, Comment, DiffData, DiffMode, DiffModel, Hunk, Side, VRow};
use crate::divider::Divider;
use crate::look::{Handler, Inset, Press, Pressing, expand_row, hover, hover_surface};

/// The words the diff says, which the app gives (the kit has none of its own): what tools are told
/// about a row, and what a fold says.
#[derive(Clone)]
pub struct DiffLabels {
    /// Accessible label for an added line.
    pub added: String,
    /// Accessible label for a removed line.
    pub removed: String,
    /// What a line that is the same in both is called; may be empty.
    pub unchanged: String,
    /// The name of the number of a line (from 1), which opens a comment on it ("Comment on line
    /// 12"); by default the number.
    pub comment: Rc<dyn Fn(usize) -> String>,
    /// What a fold of this many unchanged lines says ("12 unchanged lines").
    pub folded: Rc<dyn Fn(usize) -> String>,
}

impl Default for DiffLabels {
    fn default() -> DiffLabels {
        DiffLabels {
            added: String::new(),
            removed: String::new(),
            unchanged: String::new(),
            comment: Rc::new(|n| n.to_string()),
            folded: Rc::new(|n| n.to_string()),
        }
    }
}

type CommentFn<S> = Handler<S, (Side, usize)>;

/// Finds the model of a [`Diff`] in the state.
type ModelFn<S> = Rc<dyn Fn(&mut S) -> &mut DiffModel>;

/// The width of a character of the code, as a part of the size of its type: a little over what
/// monospace families have, so that the longest line fits the room it is given.
const CHAR_W: f32 = 0.62;

/// The height of a row that holds a comment of one line, px: its card (the author over the
/// words) and the room above and below it.
fn note_height(t: &Theme) -> f32 {
    let card = 2.0 * (t.spacing.s3 + 1.0) + t.text.sm.line + t.spacing.s1 + t.text.md.line;
    (card + 2.0 * t.spacing.s2).ceil()
}

/// The height of a row of a line, a fold or a hunk's header, px.
fn row_height(t: &Theme) -> f32 {
    t.text.sm.line.ceil() + 2.0
}

/// The height of every row of `model` as a [`Diff`] draws them (the unchanged stretches folded
/// away), px: what a diff is given to show all of it.
pub(crate) fn rows_height(model: &DiffModel, t: &Theme) -> f32 {
    let (row_h, note_h) = (row_height(t), note_height(t));
    model
        .rows
        .iter()
        .map(|r| match r {
            VRow::Note(_) => note_h,
            _ => row_h,
        })
        .sum()
}

/// What a row copies, built or not: the code of its line (the two halves of a split row a tab
/// apart), a comment's author and words, and nothing for a fold or a header.
fn row_copy(data: &DiffData, comments: &[Comment], mode: DiffMode, r: VRow) -> String {
    // An empty line is built as a space.
    let code = |lines: &[String], l: usize| match lines[l].as_str() {
        "" => " ".to_string(),
        s => s.to_string(),
    };
    match r {
        VRow::Fold { .. } | VRow::Hunk(_) => String::new(),
        VRow::Note(n) => format!("{}\n\n{}", comments[n].author, comments[n].body),
        VRow::Line(a) => match (mode, a.old, a.new) {
            (DiffMode::Split, Some(o), Some(n)) => {
                format!("{}\t{}", code(&data.old, o), code(&data.new, n))
            }
            (_, _, Some(n)) => code(&data.new, n),
            (_, Some(o), None) => code(&data.old, o),
            (_, None, None) => String::new(),
        },
    }
}

/// What a copy of all of a [`Diff`] of `model` gives.
pub(crate) fn copy_of(model: &DiffModel) -> String {
    let rows = model.rows.iter();
    rows.map(|&r| row_copy(&model.data, model.comments(), model.mode(), r))
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// A diff of the two texts of a [`DiffModel`], shown in the model's mode.
///
/// The rows scroll up and down, and along when a line is wider than the view. Each run of shown
/// lines is headed by where it is in the two texts (`@@ -18,7 +18,8 @@`). A fold is a button:
/// pressing it unfolds the lines from its place. The text can be selected across lines and
/// copied. With [`on_comment`](Diff::on_comment) the number of a line is a button that tells the
/// app which line a comment is wanted on; the app adds it to the model
/// ([`DiffModel::add_comment`]) and it shows under the line. With a [`title`](Diff::title) the diff
/// has a header: the name, the lines added and taken out, and the app's
/// [`actions`](Diff::actions).
pub struct Diff<S> {
    key: Key,
    label: String,
    rows: Rc<Vec<VRow>>,
    data: Rc<DiffData>,
    comments: Rc<Vec<Comment>>,
    mode: DiffMode,
    get_mut: Option<ModelFn<S>>,
    labels: DiffLabels,
    height: Option<f32>,
    on_comment: Option<CommentFn<S>>,
    unfolded: Option<std::ops::Range<usize>>,
    counts: (usize, usize),
    title: Option<String>,
    actions: Vec<El<S>>,
}

impl<S: 'static> Diff<S> {
    /// A diff named `label` (for tools) of what `model` is now. `get_mut` finds the model in the
    /// state, for the folds that open.
    pub fn new(
        key: impl Into<Key>,
        label: impl Into<String>,
        model: &DiffModel,
        get_mut: impl Fn(&mut S) -> &mut DiffModel + 'static,
    ) -> Diff<S> {
        Diff {
            key: key.into(),
            label: label.into(),
            rows: Rc::clone(&model.rows),
            data: Rc::clone(&model.data),
            comments: Rc::new(model.comments().to_vec()),
            mode: model.mode(),
            get_mut: Some(Rc::new(get_mut)),
            labels: DiffLabels::default(),
            height: None,
            on_comment: None,
            unfolded: model.unfolded.clone(),
            counts: model.counts(),
            title: None,
            actions: Vec::new(),
        }
    }

    /// A read-only diff named `label` of `model`, when the caller does not bind a mutable state
    /// accessor for fold expansion.
    pub fn readonly(key: impl Into<Key>, label: impl Into<String>, model: &DiffModel) -> Diff<S> {
        Diff {
            key: key.into(),
            label: label.into(),
            rows: Rc::clone(&model.rows),
            data: Rc::clone(&model.data),
            comments: Rc::new(model.comments().to_vec()),
            mode: model.mode(),
            get_mut: None,
            labels: DiffLabels::default(),
            height: None,
            on_comment: None,
            unfolded: model.unfolded.clone(),
            counts: model.counts(),
            title: None,
            actions: Vec::new(),
        }
    }

    /// Gives the diff a header with this name (the file's), the number of lines added and taken
    /// out, and the actions.
    pub fn title(mut self, words: impl Into<String>) -> Self {
        self.title = Some(words.into());
        self
    }

    /// Adds an element (a button, a control) at the end of the header.
    pub fn actions(mut self, action: El<S>) -> Self {
        self.actions.push(action);
        self
    }

    /// Sets the localized labels used for rows, comments, and folded stretches.
    pub fn labels(mut self, labels: DiffLabels) -> Self {
        self.labels = labels;
        self
    }

    /// The height of the diff, px; without it the diff takes the room it is given.
    pub fn height(mut self, px: f32) -> Self {
        self.height = Some(px);
        self
    }

    /// Makes the number of each line a button that runs this with the side and the line (from 0)
    /// the person wants to comment on.
    pub fn on_comment(mut self, f: impl Fn(&mut S, &mut Act, (Side, usize)) + 'static) -> Self {
        self.on_comment = Some(Rc::new(f));
        self
    }

    /// Builds the diff view element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let size = t.text.sm.size;
        let line = t.text.sm.line.ceil();
        let row_h = row_height(t);
        let digits = self
            .data
            .old
            .len()
            .max(self.data.new.len())
            .max(1)
            .to_string()
            .len();
        let gutter_w = (digits as f32 * size * CHAR_W + 16.0).ceil();
        let cols = self.data.max_cols;
        let code_w = (cols as f32 * size * CHAR_W + 22.0).ceil();
        let half_w = gutter_w + MARK_W + code_w;
        let shared = Rc::new(View {
            key: self.key.as_str().to_string(),
            rows: Rc::clone(&self.rows),
            data: self.data,
            comments: self.comments,
            mode: self.mode,
            get_mut: self.get_mut,
            labels: self.labels,
            on_comment: self.on_comment,
            size,
            line,
            row_h,
            gutter_w,
            half_w,
            unfolded: self.unfolded,
        });
        let (keys, build, copy) = (Rc::clone(&shared), Rc::clone(&shared), Rc::clone(&shared));
        let rows = Rc::clone(&self.rows);
        let est = Rc::clone(&self.rows);
        let note_h = note_height(t);
        let mut view = list(
            shared.key.clone(),
            rows.len(),
            move |i| keys.row_key(rows[i]),
            move |_: &S, cx: &Cx, i| build.row(cx, i),
        )
        .role(Role::List)
        .label(self.label)
        .estimate(move |i| match est[i] {
            VRow::Note(_) => note_h,
            _ => row_h,
        })
        .scroll()
        .selectable()
        // A copy of rows that are not built has their text as built rows give it.
        .row_text(move |_: &S, i| row_copy(&copy.data, &copy.comments, copy.mode, copy.rows[i]))
        .focusable()
        .focus_ring(t.colors.focus_ring);
        if let Some(h) = self.height {
            view = view.h(h);
        }
        let Some(title) = self.title else {
            return view;
        };
        let c = &t.colors;
        // The frame does not clip, so the list's focus ring, drawn outside the list, shows: the
        // head and the list round their own corners inside the frame's border.
        let inner = Inset::at(t.radii.medium, 1.0).radius;
        let view = view.radius_corners([0.0, 0.0, inner, inner]);
        let (added, removed) = self.counts;
        let count = |part: &str, words: String, color: Color| {
            text(words)
                .key(format!("{}:{part}", shared.key))
                .family(Family::Mono)
                .font_size(t.text.sm.size)
                .weight(t.text.weight.semibold)
                .color(color)
                .tabular_nums()
                .wrap(false)
        };
        // Five blocks split as the lines are, as a review tool shows them.
        let total = (added + removed).max(1) as f32;
        let green = ((added as f32 / total) * 5.0).round() as usize;
        let red = (((removed as f32 / total) * 5.0).round() as usize).min(5 - green);
        let mut blocks = row().gap(2.0).a11y_hidden(true);
        for i in 0..5 {
            let fill = if i < green {
                t.code.added
            } else if i < green + red {
                t.code.removed
            } else {
                c.line_strong
            };
            blocks = blocks.child(el().w(8.0).h(8.0).radius(2.0).fill(fill));
        }
        let mut head = row()
            .key(format!("{}:head", shared.key))
            .w_full()
            .min_h(44.0)
            .pad_xy(t.spacing.s3, t.spacing.s2)
            .gap(t.spacing.s3)
            .align(Align::Center)
            .fill(c.sunken)
            .radius_corners([inner, inner, 0.0, 0.0])
            .child(
                text(title)
                    .family(Family::Mono)
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong)
                    .max_lines(1)
                    .tooltip_when_cut()
                    .min_w(0.0)
                    .shrink(1.0),
            )
            .child(
                row()
                    .key(format!("{}:counts", shared.key))
                    .gap(t.spacing.s2)
                    .align(Align::Center)
                    .shrink(0.0)
                    .child(count("added", format!("+{added}"), t.code.added))
                    .child(count(
                        "removed",
                        format!("\u{2212}{removed}"),
                        t.code.removed,
                    ))
                    .child(blocks),
            )
            .child(el().grow(1.0));
        for a in self.actions {
            head = head.child(a);
        }
        col()
            .w_full()
            .border(1.0, c.line)
            .radius(t.radii.medium)
            .child(head)
            .child(Divider::horizontal().build(cx))
            .child(view)
    }
}

/// How wide the mark of a line is: `+`, `-`, or nothing.
const MARK_W: f32 = 18.0;

/// What the closures that build rows share.
struct View<S> {
    key: String,
    rows: Rc<Vec<VRow>>,
    data: Rc<DiffData>,
    comments: Rc<Vec<Comment>>,
    mode: DiffMode,
    get_mut: Option<ModelFn<S>>,
    labels: DiffLabels,
    on_comment: Option<CommentFn<S>>,
    size: f32,
    line: f32,
    row_h: f32,
    gutter_w: f32,
    /// The width a column of the code needs for its longest line.
    half_w: f32,
    /// The rows a fold just opened, which unfold from its place.
    unfolded: Option<std::ops::Range<usize>>,
}

/// How a line is tinted.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tint {
    None,
    Added,
    Removed,
}

fn tint_color(t: &Theme, tint: Tint, strength: f32) -> Option<Color> {
    match tint {
        Tint::None => None,
        Tint::Added => Some(t.code.added.with_alpha(strength)),
        Tint::Removed => Some(t.code.removed.with_alpha(strength)),
    }
}

/// Pre-blends a changed-word highlight as an opaque color over the tinted row surface so adjacent
/// syntax-highlighted spans share a seamless highlight band with zero double-alpha seams.
fn opaque_word_mark(t: &Theme, tint: Tint) -> Option<Color> {
    let accent = match tint {
        Tint::None => return None,
        Tint::Added => t.code.added,
        Tint::Removed => t.code.removed,
    };
    let base = t.colors.raised;
    let mix = |a: Color, b: Color, k: f32| {
        Color::new(
            a.r + (b.r - a.r) * k,
            a.g + (b.g - a.g) * k,
            a.b + (b.b - a.b) * k,
            1.0,
        )
    };
    let row_bg = mix(base, accent, 0.13);
    Some(mix(row_bg, accent, 0.34))
}

/// The pieces of a line, each in one colour and either changed or not: the cuts are where the
/// tokens of the code and the changed words begin and end.
fn segments(
    text: &str,
    tokens: &[Token],
    words: &[std::ops::Range<usize>],
) -> Vec<(std::ops::Range<usize>, Kind, bool)> {
    let mut cuts: Vec<usize> = vec![0, text.len()];
    for tk in tokens {
        cuts.push(tk.start as usize);
        cuts.push(tk.end as usize);
    }
    for w in words {
        cuts.push(w.start);
        cuts.push(w.end);
    }
    cuts.retain(|&c| c <= text.len() && text.is_char_boundary(c));
    cuts.sort_unstable();
    cuts.dedup();
    let (mut ti, mut wi) = (0, 0);
    let mut out = Vec::with_capacity(cuts.len());
    for pair in cuts.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        while ti < tokens.len() && tokens[ti].end as usize <= a {
            ti += 1;
        }
        while wi < words.len() && words[wi].end <= a {
            wi += 1;
        }
        let kind = tokens
            .get(ti)
            .filter(|tk| tk.start as usize <= a)
            .map_or(Kind::Plain, |tk| tk.kind);
        let changed = words.get(wi).is_some_and(|w| w.start <= a);
        out.push((a..b, kind, changed));
    }
    out
}

impl<S: 'static> View<S> {
    fn row_key(&self, r: VRow) -> String {
        let k = &self.key;
        let n = |v: Option<usize>| v.map_or("-".to_string(), |v| v.to_string());
        match r {
            VRow::Line(a) => format!("{k}:{}.{}", n(a.old), n(a.new)),
            VRow::Fold { start, .. } => format!("{k}:fold{start}"),
            VRow::Hunk(_) => format!("{k}:top"),
            VRow::Note(i) => format!("{k}:note{}", self.comments[i].id),
        }
    }

    fn text_of(&self, side: Side, line: usize) -> &str {
        match side {
            Side::Old => &self.data.old[line],
            Side::New => &self.data.new[line],
        }
    }

    /// The code of a line, coloured by what it is and with the words that changed marked.
    fn code(&self, t: &Theme, side: Side, line: usize, tint: Tint, wrap: bool) -> El<S> {
        let (tokens, words) = match side {
            Side::Old => (&self.data.old_tokens[line], &self.data.old_words[line]),
            Side::New => (&self.data.new_tokens[line], &self.data.new_words[line]),
        };
        let content = self.text_of(side, line);
        let mark = opaque_word_mark(t, tint);
        let mut spans: Vec<Span> = segments(content, tokens, words)
            .into_iter()
            .map(|(r, kind, changed)| {
                let mut s = span(&content[r]).mono().color(kind.color(t));
                if changed && let Some(c) = mark {
                    s = s.background(c);
                }
                s
            })
            .collect();
        if spans.is_empty() {
            // An empty line still has the height of one.
            spans.push(span(" ").mono());
        }
        let code = rich(spans)
            .font_size(self.size)
            .line_height(self.line)
            .color(t.code.plain)
            .wrap(wrap);
        if wrap {
            // A line that does not fit its column goes on under itself.
            code.w(0.0)
                .grow(1.0)
                .min_w(0.0)
                .pad_xy(0.0, 1.0)
                .pad_start(6.0)
        } else {
            code.shrink(0.0).pad_xy(0.0, 1.0).pad_start(6.0)
        }
    }

    /// The number of a line, in its own column: a button when comments can be made.
    fn number(
        &self,
        t: &Theme,
        row_key: &str,
        side: Side,
        line: Option<usize>,
        tint: Tint,
    ) -> El<S> {
        let c = &t.colors;
        let shown = line.map_or(String::new(), |l| (l + 1).to_string());
        let mut cell = row()
            .w(self.gutter_w)
            .min_h(self.row_h)
            .shrink(0.0)
            .justify(weft::Justify::End)
            .align(Align::Start)
            .pad_xy(t.spacing.s2, 1.0)
            .unselectable();
        if let Some(bg) = tint_color(t, tint, 0.2) {
            cell = cell.fill(bg);
        }
        let number = rich([span(shown).mono().color(c.text_muted)]).font_size(self.size);
        match (&self.on_comment, line) {
            (Some(h), Some(l)) => {
                let h = Rc::clone(h);
                let comment_label = (self.labels.comment)(l + 1);
                cell.key(format!(
                    "{row_key}:{}",
                    if side == Side::Old { "o" } else { "n" }
                ))
                .role(Role::Button)
                .press(t, Press::Standard)
                .label(comment_label)
                .hover_fill(hover(t))
                .cursor(Cursor::Pointer)
                .focusable()
                .focus_ring(c.focus_ring)
                .on_press_with(move |s, a| h(s, a, (side, l)))
                .child(number)
            }
            _ => cell.child(number),
        }
    }

    fn mark(&self, t: &Theme, tint: Tint) -> El<S> {
        let glyph = match tint {
            Tint::Added => "+",
            Tint::Removed => "-",
            Tint::None => "",
        };
        let cell = row()
            .w(MARK_W)
            .min_h(self.row_h)
            .shrink(0.0)
            .justify(weft::Justify::Center)
            .align(Align::Start)
            .pad_xy(0.0, 1.0)
            .unselectable();
        cell.child(
            rich([span(glyph).mono().color(match tint {
                Tint::Added => t.code.added,
                Tint::Removed => t.code.removed,
                Tint::None => t.colors.text_muted,
            })])
            .font_size(self.size),
        )
    }

    /// A line as one column of a split row: its number, its mark and its code, which wraps.
    fn half(&self, t: &Theme, row_key: &str, side: Side, line: Option<usize>, tint: Tint) -> El<S> {
        // The padding is the same in both halves, or they would not be equal.
        let half = row()
            .w(0.0)
            .grow(1.0)
            .min_w(0.0)
            .min_h(self.row_h)
            .pad_end(t.spacing.s2);
        let Some(l) = line else {
            // The line only the other side has: a blank where it would be.
            return half.fill(t.colors.sunken).child(self.number(
                t,
                row_key,
                side,
                None,
                Tint::None,
            ));
        };
        let mut half = half
            .child(self.number(t, row_key, side, Some(l), tint))
            .child(self.mark(t, tint));
        if let Some(bg) = tint_color(t, tint, 0.13) {
            half = half.fill(bg);
        }
        half.child(self.code(t, side, l, tint, true))
    }

    fn line_label(&self, a: Aligned) -> String {
        let (prefix, side, l) = match (a.old, a.new) {
            (Some(o), None) => (&self.labels.removed, Side::Old, o),
            (None, Some(n)) => (&self.labels.added, Side::New, n),
            (Some(_), Some(n)) if a.changed => (&self.labels.added, Side::New, n),
            (_, Some(n)) => (&self.labels.unchanged, Side::New, n),
            (None, None) => return String::new(),
        };
        let mut words = String::new();
        if !prefix.is_empty() {
            words.push_str(prefix);
            words.push(' ');
        }
        words.push_str(&format!("{}: {}", l + 1, self.text_of(side, l)));
        if a.changed
            && let (Some(o), Some(_)) = (a.old, a.new)
        {
            // A line changed into another, in a split row: the old one too.
            words.push_str(&format!(
                " ({} {}: {})",
                self.labels.removed,
                o + 1,
                self.text_of(Side::Old, o)
            ));
        }
        words
    }

    fn row(self: &Rc<Self>, cx: &Cx, i: usize) -> El<S> {
        let t = cx.theme();
        let r = self.rows[i];
        let key = self.row_key(r);
        let built = match r {
            VRow::Fold {
                start, count, hunk, ..
            } => self.fold(t, key, start, count, hunk),
            VRow::Hunk(h) => self.hunk_row(t, key, h),
            VRow::Note(i) => self.note(cx, key, i),
            VRow::Line(a) => {
                let label = self.line_label(a);
                let row = match self.mode {
                    DiffMode::Unified => self.unified_row(t, &key, a),
                    DiffMode::Split => self.split_row(cx, &key, a),
                };
                row.key(key)
                    .role(Role::ListItem)
                    .label(label)
                    .copy_after(CopySep::Line)
            }
        };
        // The lines a fold opened unfold from its place; every row slides to its new one.
        let unfold = self
            .unfolded
            .as_ref()
            .filter(|u| u.contains(&i))
            .map(|u| (i - u.start) as f32 * self.row_h);
        expand_row(built, unfold)
    }

    /// Where a run of lines is in the two texts, as a patch heads it.
    fn hunk_text(t: &Theme, h: Hunk) -> El<S> {
        text(format!(
            "@@ -{},{} +{},{} @@",
            h.old_start, h.old_len, h.new_start, h.new_len
        ))
        .family(Family::Mono)
        .font_size(t.text.xs.size)
        .color(t.colors.text_muted)
        .wrap(false)
    }

    /// The header of the run at the top, which no fold comes before. Like a fold, it stays out of
    /// a copy.
    fn hunk_row(&self, t: &Theme, key: String, h: Hunk) -> El<S> {
        row()
            .key(key)
            .h(self.row_h + 6.0)
            .min_w(self.fold_w())
            .w_full()
            .pad_start(self.gutter_w * self.gutters() + MARK_W)
            .align(Align::Center)
            .fill(t.colors.sunken)
            .unselectable()
            .child(Self::hunk_text(t, h))
    }

    /// How many columns of numbers a row has before its mark.
    fn gutters(&self) -> f32 {
        match self.mode {
            DiffMode::Unified => 2.0,
            DiffMode::Split => 1.0,
        }
    }

    fn unified_row(&self, t: &Theme, key: &str, a: Aligned) -> El<S> {
        let tint = match (a.old, a.new) {
            (Some(_), None) => Tint::Removed,
            (None, Some(_)) => Tint::Added,
            _ => Tint::None,
        };
        let mut line = row()
            .h(self.row_h)
            .min_w(self.half_w + self.gutter_w)
            .w_full()
            .align(Align::Center)
            .child(self.number(t, key, Side::Old, a.old, tint))
            .child(self.number(t, key, Side::New, a.new, tint))
            .child(self.mark(t, tint));
        if let Some(bg) = tint_color(t, tint, 0.13) {
            line = line.fill(bg);
        }
        let (side, l) = match (a.old, a.new) {
            (_, Some(n)) => (Side::New, n),
            (Some(o), None) => (Side::Old, o),
            (None, None) => return line,
        };
        line.child(self.code(t, side, l, tint, false))
    }

    fn split_row(&self, cx: &Cx, key: &str, a: Aligned) -> El<S> {
        let t = cx.theme();
        let (left_tint, right_tint) = if a.changed {
            (
                if a.old.is_some() {
                    Tint::Removed
                } else {
                    Tint::None
                },
                if a.new.is_some() {
                    Tint::Added
                } else {
                    Tint::None
                },
            )
        } else {
            (Tint::None, Tint::None)
        };
        row()
            .min_h(self.row_h)
            .w_full()
            .child(
                self.half(t, key, Side::Old, a.old, left_tint)
                    .copy_after(CopySep::Tab),
            )
            .child(Divider::vertical().build(cx))
            .child(self.half(t, key, Side::New, a.new, right_tint))
    }

    /// A stretch of unchanged lines folded away: a button that unfolds them, which heads the
    /// run of lines after it. It does not zoom when pressed: it is a row of the list.
    fn fold(
        self: &Rc<Self>,
        t: &Theme,
        key: String,
        start: usize,
        count: usize,
        hunk: Option<Hunk>,
    ) -> El<S> {
        let c = &t.colors;
        let words = (self.labels.folded)(count);
        let this = Rc::clone(self);
        let tint = c.sunken.mix(c.accent, 0.05);
        let mut fold = row()
            .key(key)
            .role(Role::Button)
            .label(words.clone())
            .expanded(false)
            .h(self.row_h + 6.0)
            .min_w(self.fold_w())
            .w_full()
            .gap(t.spacing.s3)
            .pad_end(t.spacing.s3)
            .align(Align::Center)
            .fill(tint)
            .hover_fill(hover_surface(t, tint))
            .cursor(Cursor::Pointer)
            .focusable()
            .focus_ring(c.focus_ring)
            .unselectable();
        if let Some(get_mut) = this.get_mut.as_ref().map(Rc::clone) {
            fold = fold.on_press_with(move |s, _| get_mut(s).expand(start));
        }
        fold = fold.child(
            row()
                .w(self.gutter_w * self.gutters() + MARK_W)
                .h_full()
                .shrink(0.0)
                .justify(Justify::Center)
                .align(Align::Center)
                .child(
                    icon(Builtin::ChevronsUpDown)
                        .size(14.0)
                        .color(c.text_muted)
                        .el(),
                ),
        );
        if let Some(h) = hunk {
            fold = fold.child(Self::hunk_text(t, h));
        }
        fold.child(
            text(words)
                .font_size(t.text.xs.size)
                .color(c.text_muted)
                .wrap(false),
        )
    }

    /// A comment, under its line: in the column of its side when the diff is split.
    fn note(&self, cx: &Cx, key: String, i: usize) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let comment = &self.comments[i];
        let card = card_frame(t, CardStyle::Panel, col())
            .key(format!("{key}:card"))
            .gap(t.spacing.s1)
            .pad(t.spacing.s3)
            .w(0.0)
            .grow(1.0)
            .min_w(0.0)
            .max_w(560.0)
            .child(
                text(comment.author.clone())
                    .font_size(t.text.sm.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong),
            )
            .child(
                text(comment.body.clone())
                    .font_size(t.text.md.size)
                    .color(c.text_body),
            );
        let label = format!("{}: {}", comment.author, comment.body);
        let line = row()
            .key(key)
            .role(Role::ListItem)
            .label(label)
            .copy_after(CopySep::Line)
            .w_full()
            .fill(c.page);
        let gap = t.spacing.s4;
        let under = |card: El<S>, indent: f32| {
            // The half has no padding of its own: with some, the two halves would not be equal.
            row().w(0.0).grow(1.0).min_w(0.0).child(
                row()
                    .grow(1.0)
                    .min_w(0.0)
                    .pad_start(indent)
                    .pad_end(gap)
                    .pad_xy(0.0, t.spacing.s2)
                    .child(card),
            )
        };
        match (self.mode, comment.side) {
            (DiffMode::Unified, _) => line
                .min_w(self.fold_w())
                .child(under(card, self.gutter_w * 2.0 + MARK_W + 6.0)),
            (DiffMode::Split, side) => {
                let blank = || row().w(0.0).grow(1.0).min_w(0.0);
                let indent = self.gutter_w + MARK_W + 6.0;
                let divider = || Divider::vertical().build(cx);
                if side == Side::Old {
                    line.child(under(card, indent))
                        .child(divider())
                        .child(blank())
                } else {
                    line.child(blank())
                        .child(divider())
                        .child(under(card, indent))
                }
            }
        }
    }

    /// The width a row that does not wrap needs: both numbers, the mark and the longest line.
    fn fold_w(&self) -> f32 {
        self.half_w + self.gutter_w
    }
}

#[cfg(test)]
#[allow(clippy::single_range_in_vec_init)]
mod tests {
    use super::*;
    use weft_md::highlight::{Lang, State, tokenize};

    #[test]
    fn a_line_is_cut_where_the_colour_changes_and_where_a_changed_word_begins_and_ends() {
        let text = "let total = 12;";
        let lang = Lang::from_name("rs").unwrap();
        let (tokens, _) = tokenize(lang, text, State::default());
        // "total" changed, and so did "12;" inside its token.
        let parts = segments(text, &tokens, &[4..9, 13..14]);
        let at = |from: usize| {
            parts
                .iter()
                .find(|(r, _, _)| r.start == from)
                .unwrap()
                .clone()
        };
        assert_eq!(at(0).1, Kind::Keyword);
        assert!(!at(0).2, "`let` did not change");
        assert!(at(4).2, "`total` did");
        assert!(
            parts
                .iter()
                .any(|(r, _, c)| *c && r.start == 13 && r.end == 14)
        );
        // The pieces cover the line, in order, with none between.
        let mut next = 0;
        for (r, _, _) in &parts {
            assert_eq!(r.start, next);
            next = r.end;
        }
        assert_eq!(next, text.len());
    }

    #[test]
    fn a_line_with_multibyte_letters_is_never_cut_inside_one() {
        let text = "naïve = 1";
        // A range that ends inside the two bytes of `ï`.
        let parts = segments(text, &[], &[0..3]);
        for (r, _, _) in &parts {
            assert!(text.is_char_boundary(r.start) && text.is_char_boundary(r.end));
        }
    }
}
