//! Code review & project planning modules: [`PrReview`] (pull request review with conversation,
//! commits DAG via [`GitTree`], CI checks, and split changed-files [`Diff`]) and [`IssueList`] /
//! [`IssueDetail`] (issue & sprint planning tracker).

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, Cx, El, Family, Justify, Key, Role, col, el, icon, row, text,
    wrap_row,
};

use crate::avatar::Avatar;
use crate::button::{Button, ButtonSize, ButtonVariant};
use crate::card::{CardStyle, card_frame};
use crate::check::{Check, Checkbox, CheckboxSize};
use crate::choice::Tone;
use crate::diff::DiffModel;
use crate::diff_view::Diff;
use crate::divider::Divider;
use crate::git_tree::{GitCommit, GitTree, GitTreeLabels};
use crate::look::{
    Action, Handler, held, hover, hover_selected, pressable, quick, scaled, selected_fill,
    tone_color, tone_ink,
};
use crate::persona::derive_initials;
use crate::tabs::{TabItem, Tabs, TabsVariant};
use crate::tag::{Tag, TagSize};

/// The narrowest the title gets before the actions go under it, px.
const TITLE_W: f32 = 160.0;

// ---- Pull Request Review ----

/// Lifecycle status of a pull request.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PrStatus {
    /// Open and ready for review.
    #[default]
    Open,
    /// Work-in-progress draft pull request.
    Draft,
    /// Merged into target branch.
    Merged,
    /// Closed without merging.
    Closed,
}

impl PrStatus {
    fn tone(self) -> Tone {
        match self {
            PrStatus::Open => Tone::Success,
            PrStatus::Draft => Tone::Neutral,
            PrStatus::Merged => Tone::Accent,
            PrStatus::Closed => Tone::Danger,
        }
    }

    fn icon(self) -> Builtin {
        match self {
            PrStatus::Merged => Builtin::GitMerge,
            _ => Builtin::GitPullRequest,
        }
    }
}

/// Active tab of [`PrReview`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PrTab {
    /// Overview description and review threads.
    #[default]
    Conversation,
    /// Commit graph DAG (`GitTree`).
    Commits,
    /// CI / status checks.
    Checks,
    /// Changed files sidebar + side-by-side or unified `Diff`.
    Files,
}

impl PrTab {
    /// Converts a tab index `0..=3` into [`PrTab`].
    pub fn from_index(i: usize) -> PrTab {
        match i {
            1 => PrTab::Commits,
            2 => PrTab::Checks,
            3 => PrTab::Files,
            _ => PrTab::Conversation,
        }
    }

    /// Returns the `0..=3` index of this tab.
    pub fn index(self) -> usize {
        match self {
            PrTab::Conversation => 0,
            PrTab::Commits => 1,
            PrTab::Checks => 2,
            PrTab::Files => 3,
        }
    }
}

/// Execution state of one CI check in [`PrReview`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PrCheckState {
    /// Check passed.
    #[default]
    Passed,
    /// Check currently running.
    Running,
    /// Check failed.
    Failed,
    /// Check queued / pending.
    Pending,
}

/// One CI check row in [`PrReview`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrCheck {
    /// Check name (e.g. `"ci / macos"`).
    pub name: String,
    /// Short detail line.
    pub detail: String,
    /// Check status.
    pub state: PrCheckState,
    /// Optional formatted duration (e.g. `"1m 14s"`).
    pub duration: Option<String>,
}

impl PrCheck {
    /// Creates a CI check entry.
    pub fn new(name: impl Into<String>, detail: impl Into<String>, state: PrCheckState) -> PrCheck {
        PrCheck {
            name: name.into(),
            detail: detail.into(),
            state,
            duration: None,
        }
    }

    /// Sets the formatted duration string.
    pub fn duration(mut self, dur: impl Into<String>) -> Self {
        self.duration = Some(dur.into());
        self
    }
}

/// A reviewer and their review verdict on a pull request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrReviewer {
    /// Reviewer display name.
    pub name: String,
    /// `Some(true)` approved, `Some(false)` changes requested, `None` pending.
    pub approved: Option<bool>,
}

impl PrReviewer {
    /// Creates a reviewer entry.
    pub fn new(name: impl Into<String>, approved: Option<bool>) -> PrReviewer {
        PrReviewer {
            name: name.into(),
            approved,
        }
    }
}

/// A review comment or inline code suggestion on a pull request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrReviewComment {
    /// Stable comment identifier.
    pub id: String,
    /// Comment author.
    pub author: String,
    /// Relative timestamp.
    pub time: String,
    /// Comment body.
    pub body: String,
    /// Optional file path when anchored to a diff file.
    pub file: Option<String>,
    /// Optional line number inside `file`.
    pub line: Option<usize>,
    /// Optional suggested replacement code snippet.
    pub suggestion: Option<String>,
    /// Whether this review thread has been resolved.
    pub resolved: bool,
}

impl PrReviewComment {
    /// Creates a review comment.
    pub fn new(
        id: impl Into<String>,
        author: impl Into<String>,
        time: impl Into<String>,
        body: impl Into<String>,
    ) -> PrReviewComment {
        PrReviewComment {
            id: id.into(),
            author: author.into(),
            time: time.into(),
            body: body.into(),
            file: None,
            line: None,
            suggestion: None,
            resolved: false,
        }
    }

    /// Anchors the comment to `file` at `line`.
    pub fn at(mut self, file: impl Into<String>, line: usize) -> Self {
        self.file = Some(file.into());
        self.line = Some(line);
        self
    }

    /// Attaches a suggested code edit block.
    pub fn suggestion(mut self, code: impl Into<String>) -> Self {
        self.suggestion = Some(code.into());
        self
    }

    /// Marks the thread resolved.
    pub fn resolved(mut self, on: bool) -> Self {
        self.resolved = on;
        self
    }
}

/// One changed file in a pull request, including its diff contents and viewed checkbox state.
#[derive(Clone, Debug)]
pub struct PrChangedFile {
    /// Relative repository path.
    pub path: String,
    /// Added lines count.
    pub additions: u32,
    /// Deleted lines count.
    pub deletions: u32,
    /// Whether the reviewer has marked this file viewed.
    pub viewed: bool,
    /// Diff model backing the live `Diff` viewer.
    pub diff: DiffModel,
}

impl PrChangedFile {
    /// Creates a changed file from before/after texts and optional syntax language tag.
    pub fn new(
        path: impl Into<String>,
        additions: u32,
        deletions: u32,
        old_text: &str,
        new_text: &str,
        lang: Option<&str>,
    ) -> PrChangedFile {
        let mut diff = DiffModel::new(old_text, new_text);
        if let Some(l) = lang {
            diff = diff.language(l);
        }
        PrChangedFile {
            path: path.into(),
            additions,
            deletions,
            viewed: false,
            diff,
        }
    }

    /// Marks the file as viewed.
    pub fn viewed(mut self, on: bool) -> Self {
        self.viewed = on;
        self
    }
}

/// Caller-supplied localized labels for [`PrReview`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PrReviewLabels {
    /// Accessible region label.
    pub region: String,
    /// Status badge label for the current PR status (e.g. `"Open"`).
    pub status: String,
    /// Tab strip accessible label.
    pub tabs_label: String,
    /// Tab names `[Conversation, Commits, Checks, Files]`.
    pub tabs: [String; 4],
    /// Approve action label.
    pub approve: String,
    /// Request-changes action label.
    pub request_changes: String,
    /// Merge action label.
    pub merge: String,
    /// Viewed checkbox label.
    pub viewed: String,
    /// Resolve thread button label.
    pub resolve: String,
    /// Resolved badge label.
    pub resolved: String,
    /// Apply suggestion button label.
    pub apply_suggestion: String,
    /// Commits graph accessible label.
    pub commits_region: String,
}

/// Interactive pull request code review workspace composing a PR header, tabbed views
/// (`Conversation`, `Commits` DAG, `Checks`, and `Files` with viewed tracking + live `Diff`),
/// inline review comments, and suggested edits.
pub struct PrReview<S> {
    key: Key,
    number: u32,
    title: String,
    description: String,
    author: String,
    head_branch: String,
    base_branch: String,
    status: PrStatus,
    tab: PrTab,
    reviewers: Vec<PrReviewer>,
    commits: Vec<GitCommit>,
    checks: Vec<PrCheck>,
    files: Vec<PrChangedFile>,
    active_file: usize,
    comments: Vec<PrReviewComment>,
    labels: PrReviewLabels,
    on_tab: Option<Handler<S, PrTab>>,
    on_select_file: Option<Handler<S, usize>>,
    on_toggle_viewed: Option<Handler<S, usize>>,
    on_resolve_comment: Option<Handler<S, String>>,
    on_apply_suggestion: Option<Handler<S, String>>,
    on_approve: Option<Action<S>>,
    on_request_changes: Option<Action<S>>,
    on_merge: Option<Action<S>>,
}

impl<S: 'static> PrReview<S> {
    /// Creates a PR review workspace for pull request `#number`.
    pub fn new(
        key: impl Into<Key>,
        number: u32,
        title: impl Into<String>,
        labels: PrReviewLabels,
    ) -> PrReview<S> {
        PrReview {
            key: key.into(),
            number,
            title: title.into(),
            description: String::new(),
            author: String::new(),
            head_branch: String::new(),
            base_branch: String::new(),
            status: PrStatus::Open,
            tab: PrTab::Conversation,
            reviewers: Vec::new(),
            commits: Vec::new(),
            checks: Vec::new(),
            files: Vec::new(),
            active_file: 0,
            comments: Vec::new(),
            labels,
            on_tab: None,
            on_select_file: None,
            on_toggle_viewed: None,
            on_resolve_comment: None,
            on_apply_suggestion: None,
            on_approve: None,
            on_request_changes: None,
            on_merge: None,
        }
    }

    /// Sets the PR summary description.
    pub fn description(mut self, words: impl Into<String>) -> Self {
        self.description = words.into();
        self
    }

    /// Sets the PR author and source/target branch names.
    pub fn branches(
        mut self,
        author: impl Into<String>,
        head: impl Into<String>,
        base: impl Into<String>,
    ) -> Self {
        self.author = author.into();
        self.head_branch = head.into();
        self.base_branch = base.into();
        self
    }

    /// Sets the lifecycle status.
    pub fn status(mut self, status: PrStatus) -> Self {
        self.status = status;
        self
    }

    /// Sets the active review tab.
    pub fn tab(mut self, tab: PrTab) -> Self {
        self.tab = tab;
        self
    }

    /// Sets reviewers and their approval states.
    pub fn reviewers(mut self, items: impl IntoIterator<Item = PrReviewer>) -> Self {
        self.reviewers = items.into_iter().collect();
        self
    }

    /// Sets commits displayed in the `Commits` tab DAG.
    pub fn commits(mut self, items: impl IntoIterator<Item = GitCommit>) -> Self {
        self.commits = items.into_iter().collect();
        self
    }

    /// Sets CI checks displayed in the `Checks` tab.
    pub fn checks(mut self, items: impl IntoIterator<Item = PrCheck>) -> Self {
        self.checks = items.into_iter().collect();
        self
    }

    /// Sets changed files displayed in the `Files` tab.
    pub fn files(mut self, items: impl IntoIterator<Item = PrChangedFile>) -> Self {
        self.files = items.into_iter().collect();
        self
    }

    /// Sets which file index is focused in the `Files` tab.
    pub fn active_file(mut self, idx: usize) -> Self {
        self.active_file = idx;
        self
    }

    /// Sets review comments and suggested edits.
    pub fn comments(mut self, items: impl IntoIterator<Item = PrReviewComment>) -> Self {
        self.comments = items.into_iter().collect();
        self
    }

    /// Called when the user switches PR tabs.
    pub fn on_tab(mut self, f: impl Fn(&mut S, &mut Act, PrTab) + 'static) -> Self {
        self.on_tab = Some(Rc::new(f));
        self
    }

    /// Called with the chosen file index in the changed-files sidebar.
    pub fn on_select_file(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_select_file = Some(Rc::new(f));
        self
    }

    /// Called with the file index when its "Viewed" checkbox is toggled.
    pub fn on_toggle_viewed(mut self, f: impl Fn(&mut S, &mut Act, usize) + 'static) -> Self {
        self.on_toggle_viewed = Some(Rc::new(f));
        self
    }

    /// Called with a comment ID when its resolve button is pressed.
    pub fn on_resolve_comment(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_resolve_comment = Some(Rc::new(f));
        self
    }

    /// Called with a comment ID when its suggested edit button is pressed.
    pub fn on_apply_suggestion(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_apply_suggestion = Some(Rc::new(f));
        self
    }

    /// Called when the Approve button is pressed.
    pub fn on_approve(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_approve = Some(Rc::new(f));
        self
    }

    /// Called when the Request Changes button is pressed.
    pub fn on_request_changes(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_request_changes = Some(Rc::new(f));
        self
    }

    /// Called when the Merge button is pressed.
    pub fn on_merge(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_merge = Some(Rc::new(f));
        self
    }

    /// Builds the PR review workspace.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_string();
        let total_add: u32 = self.files.iter().map(|f| f.additions).sum();
        let total_del: u32 = self.files.iter().map(|f| f.deletions).sum();
        let viewed_count = self.files.iter().filter(|f| f.viewed).count();

        // Header: status pill, title + #number, branches, diffstat, reviewers, and actions. In a
        // narrow card the actions go under the title.
        let mut head_top = wrap_row()
            .w_full()
            .align(Align::Center)
            .gap(t.spacing.s2)
            .child(
                Tag::new(self.labels.status.clone())
                    .icon(self.status.icon())
                    .tone(self.status.tone())
                    .size(TagSize::Small)
                    .build(cx),
            )
            .child(
                text(self.title.clone())
                    .font_size(t.text.md.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_strong)
                    .w(TITLE_W)
                    .grow(1.0)
                    .min_w(0.0),
            )
            .child(
                text(format!("#{}", self.number))
                    .family(Family::Mono)
                    .font_size(t.text.sm.size)
                    .color(c.text_muted)
                    .wrap(false),
            );
        let mut actions = wrap_row().align(Align::Center).gap(t.spacing.s2);
        let has_actions = self.on_request_changes.is_some()
            || self.on_approve.is_some()
            || self.on_merge.is_some();
        if let Some(cb) = self.on_request_changes {
            actions = actions.child(
                Button::new(
                    format!("{k}:req-changes"),
                    self.labels.request_changes.clone(),
                )
                .variant(ButtonVariant::Ghost)
                .size(ButtonSize::Small)
                .on_press(move |s, a| cb(s, a))
                .build(cx),
            );
        }
        if let Some(cb) = self.on_approve {
            actions = actions.child(
                Button::new(format!("{k}:approve"), self.labels.approve.clone())
                    .variant(ButtonVariant::Secondary)
                    .size(ButtonSize::Small)
                    .icon(Builtin::Check)
                    .on_press(move |s, a| cb(s, a))
                    .build(cx),
            );
        }
        if let Some(cb) = self.on_merge {
            actions = actions.child(
                Button::new(format!("{k}:merge"), self.labels.merge.clone())
                    .variant(ButtonVariant::Primary)
                    .size(ButtonSize::Small)
                    .icon(Builtin::GitMerge)
                    .disabled(self.status != PrStatus::Open)
                    .on_press(move |s, a| cb(s, a))
                    .build(cx),
            );
        }
        if has_actions {
            head_top = head_top.child(actions);
        }

        let mut meta_row = wrap_row().w_full().align(Align::Center).gap(t.spacing.s2);
        if !self.author.is_empty() {
            meta_row = meta_row.child(
                text(self.author.clone())
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.medium)
                    .color(c.text_body),
            );
        }
        if !self.head_branch.is_empty() && !self.base_branch.is_empty() {
            meta_row = meta_row
                .child(
                    Tag::new(self.head_branch.clone())
                        .icon(Builtin::GitBranch)
                        .tone(Tone::Neutral)
                        .size(TagSize::XSmall)
                        .build(cx),
                )
                .child(
                    text("->")
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .color(c.text_muted),
                )
                .child(
                    Tag::new(self.base_branch.clone())
                        .icon(Builtin::GitBranch)
                        .tone(Tone::Neutral)
                        .size(TagSize::XSmall)
                        .build(cx),
                );
        }
        meta_row = meta_row
            .child(
                text(format!("+{total_add}"))
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.semibold)
                    .color(tone_color(t, Tone::Success)),
            )
            .child(
                text(format!("-{total_del}"))
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.semibold)
                    .color(tone_color(t, Tone::Danger)),
            );
        for rv in &self.reviewers {
            let (tone, glyph) = match rv.approved {
                Some(true) => (Tone::Success, Builtin::CircleCheck),
                Some(false) => (Tone::Danger, Builtin::CircleAlert),
                None => (Tone::Neutral, Builtin::Clock),
            };
            meta_row = meta_row.child(
                Tag::new(rv.name.clone())
                    .icon(glyph)
                    .tone(tone)
                    .size(TagSize::XSmall)
                    .build(cx),
            );
        }

        // Tabs strip
        let tab_items = [
            TabItem::new(self.labels.tabs[0].clone()).badge(self.comments.len() as u32),
            TabItem::new(self.labels.tabs[1].clone())
                .icon(Builtin::GitCommit)
                .badge(self.commits.len() as u32),
            TabItem::new(self.labels.tabs[2].clone())
                .icon(Builtin::CircleCheck)
                .badge(self.checks.len() as u32),
            TabItem::new(self.labels.tabs[3].clone())
                .icon(Builtin::File)
                .badge(self.files.len() as u32),
        ];
        let mut tab_strip = Tabs::new(
            format!("{k}:tabs"),
            self.labels.tabs_label.clone(),
            tab_items,
        )
        .variant(TabsVariant::Underline)
        .selected(self.tab.index());
        if let Some(cb) = self.on_tab {
            tab_strip = tab_strip.on_select(move |s, a, i| cb(s, a, PrTab::from_index(i)));
        }

        // Helper for rendering a review comment card (used in Conversation and Files tabs).
        let render_comment = |cm: &PrReviewComment| -> El<S> {
            let mut card_body = col().w_full().gap(t.spacing.s2);
            let mut top = row()
                .w_full()
                .align(Align::Center)
                .gap(t.spacing.s2)
                .child(
                    Avatar::new(cm.author.clone(), derive_initials(&cm.author))
                        .size(22.0)
                        .build(cx),
                )
                .child(
                    text(cm.author.clone())
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_strong),
                )
                .child(
                    text(cm.time.clone())
                        .font_size(t.text.xs.size)
                        .color(c.text_muted),
                );
            if let Some(file) = &cm.file {
                let loc = match cm.line {
                    Some(l) => format!("{file}:{l}"),
                    None => file.clone(),
                };
                top = top.child(
                    Tag::new(loc)
                        .tone(Tone::Neutral)
                        .size(TagSize::XSmall)
                        .build(cx),
                );
            }
            top = top.child(el().grow(1.0));
            if cm.resolved {
                top = top.child(
                    Tag::new(self.labels.resolved.clone())
                        .icon(Builtin::Check)
                        .tone(Tone::Success)
                        .size(TagSize::XSmall)
                        .build(cx),
                );
            } else if let Some(cb) = &self.on_resolve_comment {
                let cb = Rc::clone(cb);
                let id = cm.id.clone();
                top = top.child(
                    Button::new(
                        format!("{k}:resolve:{}", cm.id),
                        self.labels.resolve.clone(),
                    )
                    .variant(ButtonVariant::Ghost)
                    .size(ButtonSize::XSmall)
                    .on_press(move |s, a| cb(s, a, id.clone()))
                    .build(cx),
                );
            }
            card_body = card_body.child(top).child(
                text(cm.body.clone())
                    .font_size(t.text.sm.size)
                    .color(c.text_body)
                    .wrap(true),
            );
            if let Some(sug) = &cm.suggestion {
                let mut sug_box = col()
                    .w_full()
                    .pad(t.spacing.s2)
                    .gap(t.spacing.s2)
                    .radius(t.radii.small)
                    .fill(c.sunken)
                    .border(1.0, c.line)
                    .child(
                        text(sug.clone())
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .color(c.text_strong),
                    );
                if let Some(cb) = &self.on_apply_suggestion {
                    let cb = Rc::clone(cb);
                    let id = cm.id.clone();
                    sug_box = sug_box.child(
                        row().justify(Justify::End).child(
                            Button::new(
                                format!("{k}:apply:{}", cm.id),
                                self.labels.apply_suggestion.clone(),
                            )
                            .variant(ButtonVariant::Secondary)
                            .size(ButtonSize::XSmall)
                            .on_press(move |s, a| cb(s, a, id.clone()))
                            .build(cx),
                        ),
                    );
                }
                card_body = card_body.child(sug_box);
            }
            card_frame(
                t,
                if cm.resolved {
                    CardStyle::Sunken
                } else {
                    CardStyle::Raised
                },
                card_body.pad(t.spacing.s3),
            )
            .key(format!("{k}:cm:{}", cm.id))
            .w_full()
        };

        let content = match self.tab {
            PrTab::Conversation => {
                let mut body = col().w_full().pad(t.spacing.s3).gap(t.spacing.s3);
                if !self.description.is_empty() {
                    body = body.child(
                        text(self.description.clone())
                            .font_size(t.text.sm.size)
                            .color(c.text_body)
                            .wrap(true),
                    );
                }
                for cm in &self.comments {
                    body = body.child(render_comment(cm));
                }
                body
            }
            PrTab::Commits => col().w_full().pad(t.spacing.s3).child(
                GitTree::new(
                    format!("{k}:commits"),
                    GitTreeLabels::new(self.labels.commits_region.clone(), ""),
                    self.commits,
                )
                .build(cx),
            ),
            PrTab::Checks => {
                let mut body = col().w_full().pad(t.spacing.s3).gap(t.spacing.s2);
                for (ci, chk) in self.checks.iter().enumerate() {
                    let (tone, glyph) = match chk.state {
                        PrCheckState::Passed => (Tone::Success, Builtin::CircleCheck),
                        PrCheckState::Running => (Tone::Accent, Builtin::Clock),
                        PrCheckState::Failed => (Tone::Danger, Builtin::CircleAlert),
                        PrCheckState::Pending => (Tone::Neutral, Builtin::Circle),
                    };
                    let mut r = row()
                        .key(format!("{k}:chk:{ci}"))
                        .w_full()
                        .pad_xy(t.spacing.s3, t.spacing.s2)
                        .radius(t.radii.small)
                        .fill(c.sunken)
                        .align(Align::Center)
                        .gap(t.spacing.s2)
                        .child(icon(glyph).size(15.0).color(tone_color(t, tone)).el())
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .child(
                                    text(chk.name.clone())
                                        .font_size(t.text.sm.size)
                                        .weight(t.text.weight.medium)
                                        .color(c.text_strong),
                                )
                                .child(
                                    text(chk.detail.clone())
                                        .font_size(t.text.xs.size)
                                        .color(c.text_muted),
                                ),
                        );
                    if let Some(dur) = &chk.duration {
                        r = r.child(
                            text(dur.clone())
                                .family(Family::Mono)
                                .font_size(t.text.xs.size)
                                .color(c.text_muted),
                        );
                    }
                    body = body.child(r);
                }
                body
            }
            PrTab::Files => {
                let active_idx = self.active_file.min(self.files.len().saturating_sub(1));
                let mut sidebar = col()
                    .hover_group()
                    .w(210.0)
                    .shrink(0.0)
                    .pad(t.spacing.s2)
                    .gap(t.spacing.s1)
                    .fill(c.sunken)
                    .child(
                        text(format!("{viewed_count}/{}", self.files.len()))
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .color(c.text_muted)
                            .pad_xy(t.spacing.s2, 2.0),
                    );
                for (fi, f) in self.files.iter().enumerate() {
                    let is_sel = fi == active_idx;
                    let mut frow = row()
                        .key(format!("{k}:file:{fi}"))
                        .role(Role::ListItem)
                        .label(f.path.clone())
                        .selected(is_sel)
                        .w_full()
                        .pad_xy(t.spacing.s2, 5.0)
                        .radius(t.radii.small)
                        .align(Align::Center)
                        .gap(t.spacing.s2)
                        .fill(if is_sel {
                            selected_fill(t)
                        } else {
                            Color::TRANSPARENT
                        })
                        .hover_fill(if is_sel { hover_selected(t) } else { hover(t) })
                        .pressed_fill(held(t))
                        .animate(quick(t))
                        .child(
                            icon(if f.viewed {
                                Builtin::CircleCheck
                            } else {
                                Builtin::File
                            })
                            .size(13.0)
                            .color(if f.viewed {
                                tone_color(t, Tone::Success)
                            } else {
                                c.text_muted
                            })
                            .el(),
                        )
                        .child(
                            text(f.path.clone())
                                .grow(1.0)
                                .min_w(0.0)
                                .max_lines(1)
                                .tooltip_when_cut()
                                .family(Family::Mono)
                                .font_size(t.text.xs.size)
                                .color(c.text_strong),
                        )
                        .child(
                            text(format!("+{}", f.additions))
                                .family(Family::Mono)
                                .font_size(t.text.xs.size)
                                .color(tone_color(t, Tone::Success)),
                        );
                    if let Some(cb) = &self.on_select_file {
                        let cb = Rc::clone(cb);
                        frow = frow.on_press_with(move |s, a| cb(s, a, fi));
                    }
                    sidebar = sidebar.child(pressable(t, frow, false));
                }

                let mut diff_pane = col()
                    .grow(1.0)
                    .min_w(0.0)
                    .pad(t.spacing.s3)
                    .gap(t.spacing.s3);
                if let Some(active) = self.files.get(active_idx) {
                    let mut file_bar = row()
                        .w_full()
                        .align(Align::Center)
                        .gap(t.spacing.s2)
                        .child(
                            text(active.path.clone())
                                .family(Family::Mono)
                                .font_size(t.text.xs.size)
                                .weight(t.text.weight.semibold)
                                .color(c.text_strong)
                                .grow(1.0)
                                .min_w(0.0),
                        )
                        .child(
                            text(format!("+{} -{}", active.additions, active.deletions))
                                .family(Family::Mono)
                                .font_size(t.text.xs.size)
                                .color(c.text_muted),
                        );
                    let mut chk = Checkbox::new(
                        format!("{k}:viewed:{active_idx}"),
                        self.labels.viewed.clone(),
                    )
                    .size(CheckboxSize::Small)
                    .state(if active.viewed { Check::On } else { Check::Off });
                    if let Some(cb) = self.on_toggle_viewed {
                        chk = chk.on_change(move |s, a, _| cb(s, a, active_idx));
                    }
                    file_bar = file_bar.child(chk.build(cx));
                    diff_pane = diff_pane.child(file_bar).child(
                        Diff::readonly(
                            format!("{k}:diff:{active_idx}"),
                            active.path.clone(),
                            &active.diff,
                        )
                        .height(260.0)
                        .build(cx),
                    );
                    for cm in self
                        .comments
                        .iter()
                        .filter(|cm| cm.file.as_deref() == Some(active.path.as_str()))
                    {
                        diff_pane = diff_pane.child(render_comment(cm));
                    }
                }
                row()
                    .w_full()
                    .child(sidebar)
                    .child(Divider::vertical().build(cx))
                    .child(diff_pane)
            }
        };

        card_frame(t, CardStyle::Panel, col())
            .key(self.key)
            .role(Role::Region)
            .label(self.labels.region)
            .w_full()
            .clip()
            .child(
                col()
                    .w_full()
                    .pad(t.spacing.s3)
                    .gap(t.spacing.s2)
                    .child(head_top)
                    .child(meta_row),
            )
            .child(tab_strip.build(cx))
            .child(content)
    }
}

// ---- Issue & Sprint Planning ----

/// Workflow state of a tracked issue.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IssueState {
    /// Unscheduled backlog item.
    Backlog,
    /// Ready to start.
    #[default]
    Todo,
    /// Actively being worked on.
    InProgress,
    /// Under code review.
    InReview,
    /// Completed.
    Done,
    /// Closed / won't do.
    Cancelled,
}

impl IssueState {
    fn icon(self) -> Builtin {
        match self {
            IssueState::Backlog => Builtin::Circle,
            IssueState::Todo => Builtin::CircleDot,
            IssueState::InProgress => Builtin::Clock,
            IssueState::InReview => Builtin::GitPullRequest,
            IssueState::Done => Builtin::CircleCheck,
            IssueState::Cancelled => Builtin::CircleX,
        }
    }

    fn tone(self) -> Tone {
        match self {
            IssueState::Backlog | IssueState::Todo | IssueState::Cancelled => Tone::Neutral,
            IssueState::InProgress => Tone::Warning,
            IssueState::InReview => Tone::Accent,
            IssueState::Done => Tone::Success,
        }
    }
}

/// Triage priority of an issue.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IssuePriority {
    /// Critical / immediate blocker.
    Urgent,
    /// High priority.
    High,
    /// Normal priority.
    #[default]
    Medium,
    /// Low priority.
    Low,
    /// Unprioritized.
    None,
}

impl IssuePriority {
    fn code(self) -> &'static str {
        match self {
            IssuePriority::Urgent => "P0",
            IssuePriority::High => "P1",
            IssuePriority::Medium => "P2",
            IssuePriority::Low => "P3",
            IssuePriority::None => "--",
        }
    }

    fn tone(self) -> Tone {
        match self {
            IssuePriority::Urgent => Tone::Danger,
            IssuePriority::High => Tone::Warning,
            IssuePriority::Medium => Tone::Accent,
            IssuePriority::Low | IssuePriority::None => Tone::Neutral,
        }
    }
}

/// One issue / sprint task record for [`IssueList`] and [`IssueDetail`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IssueItem {
    /// Stable identifier (e.g. `"WEFT-523"`).
    pub id: String,
    /// Issue title.
    pub title: String,
    /// Detailed issue description.
    pub description: String,
    /// Current workflow state.
    pub state: IssueState,
    /// Triage priority.
    pub priority: IssuePriority,
    /// Optional assignee name.
    pub assignee: Option<String>,
    /// Optional milestone / sprint label.
    pub milestone: Option<String>,
    /// Optional story-point or hour estimate.
    pub estimate: Option<String>,
    /// Label pills `(text, tone)`.
    pub labels: Vec<(String, Tone)>,
    /// Number of discussion comments.
    pub comments: u32,
}

impl IssueItem {
    /// Creates an issue record.
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> IssueItem {
        IssueItem {
            id: id.into(),
            title: title.into(),
            description: String::new(),
            state: IssueState::Todo,
            priority: IssuePriority::Medium,
            assignee: None,
            milestone: None,
            estimate: None,
            labels: Vec::new(),
            comments: 0,
        }
    }

    /// Sets the workflow state.
    pub fn state(mut self, state: IssueState) -> Self {
        self.state = state;
        self
    }

    /// Sets the priority.
    pub fn priority(mut self, priority: IssuePriority) -> Self {
        self.priority = priority;
        self
    }

    /// Sets the description body.
    pub fn description(mut self, body: impl Into<String>) -> Self {
        self.description = body.into();
        self
    }

    /// Sets the assignee display name.
    pub fn assignee(mut self, name: impl Into<String>) -> Self {
        self.assignee = Some(name.into());
        self
    }

    /// Sets the milestone / sprint name.
    pub fn milestone(mut self, name: impl Into<String>) -> Self {
        self.milestone = Some(name.into());
        self
    }

    /// Sets the estimate badge (e.g. `"3pt"`).
    pub fn estimate(mut self, est: impl Into<String>) -> Self {
        self.estimate = Some(est.into());
        self
    }

    /// Appends a colored label pill.
    pub fn label(mut self, text: impl Into<String>, tone: Tone) -> Self {
        self.labels.push((text.into(), tone));
        self
    }

    /// Sets the comment count.
    pub fn comments(mut self, count: u32) -> Self {
        self.comments = count;
        self
    }
}

/// Caller-supplied labels for [`IssueList`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IssueListLabels {
    /// Accessible region name.
    pub region: String,
    /// Optional heading above the list.
    pub heading: String,
    /// Optional primary create button label.
    pub new_issue: String,
}

/// Compact issue & sprint planning list with state icons, priority badges, colored labels,
/// milestone/estimate pills, and assignee avatars.
pub struct IssueList<S> {
    key: Key,
    labels: IssueListLabels,
    issues: Vec<IssueItem>,
    selected: Option<String>,
    on_select: Option<Handler<S, String>>,
    on_create: Option<Action<S>>,
}

impl<S: 'static> IssueList<S> {
    /// Creates an issue planning list.
    pub fn new(
        key: impl Into<Key>,
        labels: IssueListLabels,
        issues: impl IntoIterator<Item = IssueItem>,
    ) -> IssueList<S> {
        IssueList {
            key: key.into(),
            labels,
            issues: issues.into_iter().collect(),
            selected: None,
            on_select: None,
            on_create: None,
        }
    }

    /// Highlights the selected issue ID.
    pub fn selected(mut self, id: Option<impl Into<String>>) -> Self {
        self.selected = id.map(Into::into);
        self
    }

    /// Called with the issue ID when a row is pressed.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Adds a create-issue button in the list header.
    pub fn on_create(mut self, f: impl Fn(&mut S, &mut Act) + 'static) -> Self {
        self.on_create = Some(Rc::new(f));
        self
    }

    /// Builds the issue list element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_string();

        let mut header = row()
            .w_full()
            .pad_xy(t.spacing.s3, t.spacing.s2)
            .pad_end(t.spacing.s2)
            .align(Align::Center)
            .gap(t.spacing.s2)
            .fill(c.sunken)
            .child(
                text(self.labels.heading)
                    .font_size(t.text.xs.size)
                    .weight(t.text.weight.semibold)
                    .color(c.text_muted)
                    .grow(1.0),
            )
            .child(
                Tag::new(self.issues.len().to_string())
                    .tone(Tone::Neutral)
                    .size(TagSize::XSmall)
                    .build(cx),
            );
        if let Some(cb) = self.on_create {
            header = header.child(
                Button::new(format!("{k}:create"), self.labels.new_issue)
                    .variant(ButtonVariant::Primary)
                    .size(ButtonSize::XSmall)
                    .icon(Builtin::Plus)
                    .on_press(move |s, a| cb(s, a))
                    .build(cx),
            );
        }

        let mut rows_col = col().w_full().hover_group();
        for (i, issue) in self.issues.iter().enumerate() {
            if i > 0 {
                rows_col = rows_col.child(el().w_full().h(1.0).fill(c.line.with_alpha(0.45)));
            }
            let is_sel = self.selected.as_deref() == Some(issue.id.as_str());
            let mut r = row()
                .key(format!("{k}:issue:{}", issue.id))
                .role(Role::ListItem)
                .label(format!("{} {}", issue.id, issue.title))
                .selected(is_sel)
                .w_full()
                .min_h(scaled(t, 40.0))
                .pad_xy(t.spacing.s3, t.spacing.s2)
                .gap(t.spacing.s2)
                .align(Align::Center)
                .fill(if is_sel {
                    selected_fill(t)
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(if is_sel { hover_selected(t) } else { hover(t) })
                .pressed_fill(held(t))
                .animate(quick(t))
                .child(
                    text(issue.priority.code())
                        .w(20.0)
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.semibold)
                        .color(tone_ink(t, issue.priority.tone())),
                )
                .child(
                    icon(issue.state.icon())
                        .size(14.0)
                        .color(tone_color(t, issue.state.tone()))
                        .el()
                        .shrink(0.0),
                )
                .child(
                    text(issue.id.clone())
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .color(c.text_muted)
                        .wrap(false),
                )
                .child(
                    text(issue.title.clone())
                        .grow(1.0)
                        .min_w(0.0)
                        .max_lines(1)
                        .tooltip_when_cut()
                        .font_size(t.text.sm.size)
                        .weight(t.text.weight.medium)
                        .color(c.text_strong),
                );
            for (lbl, tone) in &issue.labels {
                r = r.child(
                    Tag::new(lbl.clone())
                        .tone(*tone)
                        .size(TagSize::XSmall)
                        .build(cx),
                );
            }
            if let Some(est) = &issue.estimate {
                r = r.child(
                    text(est.clone())
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .color(c.text_muted)
                        .wrap(false),
                );
            }
            if let Some(who) = &issue.assignee {
                r = r.child(
                    Avatar::new(who.clone(), derive_initials(who))
                        .size(20.0)
                        .build(cx),
                );
            }
            if let Some(cb) = &self.on_select {
                let cb = Rc::clone(cb);
                let id = issue.id.clone();
                r = r.on_press_with(move |s, a| cb(s, a, id.clone()));
            }
            rows_col = rows_col.child(pressable(t, r, false));
        }

        card_frame(t, CardStyle::Panel, col())
            .key(self.key)
            .role(Role::Region)
            .label(self.labels.region)
            .w_full()
            .clip()
            .child(header)
            .child(Divider::horizontal().build(cx))
            .child(rows_col)
    }
}

/// Caller-supplied labels for [`IssueDetail`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IssueDetailLabels {
    /// Accessible region label.
    pub region: String,
    /// Status field label.
    pub status: String,
    /// Priority field label.
    pub priority: String,
    /// Assignee field label.
    pub assignee: String,
    /// Milestone field label.
    pub milestone: String,
    /// Estimate field label.
    pub estimate: String,
}

/// Issue planning detail inspector showing description, state & priority badges, labels,
/// milestone, estimate, and quick workflow transition buttons.
pub struct IssueDetail<S> {
    key: Key,
    issue: IssueItem,
    labels: IssueDetailLabels,
    state_labels: [(IssueState, String); 4],
    on_state_change: Option<Handler<S, IssueState>>,
}

impl<S: 'static> IssueDetail<S> {
    /// Creates an issue detail panel for `issue`.
    pub fn new(
        key: impl Into<Key>,
        issue: IssueItem,
        labels: IssueDetailLabels,
        state_labels: [(IssueState, String); 4],
    ) -> IssueDetail<S> {
        IssueDetail {
            key: key.into(),
            issue,
            labels,
            state_labels,
            on_state_change: None,
        }
    }

    /// Called when the user clicks a workflow state transition chip.
    pub fn on_state_change(mut self, f: impl Fn(&mut S, &mut Act, IssueState) + 'static) -> Self {
        self.on_state_change = Some(Rc::new(f));
        self
    }

    /// Builds the issue detail panel.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_string();
        let issue = self.issue;

        let mut states_row = wrap_row().gap(t.spacing.s1);
        for (st, lbl) in self.state_labels {
            let active = issue.state == st;
            let mut b = Button::new(format!("{k}:st:{st:?}"), lbl)
                .variant(if active {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Secondary
                })
                .size(ButtonSize::XSmall)
                .icon(st.icon());
            if let Some(cb) = &self.on_state_change {
                let cb = Rc::clone(cb);
                b = b.on_press(move |s, a| cb(s, a, st));
            }
            states_row = states_row.child(b.build(cx));
        }

        let meta_row = |label: String, val: El<S>| {
            row()
                .w_full()
                .align(Align::Center)
                .gap(t.spacing.s2)
                .child(
                    text(label)
                        .w(84.0)
                        .shrink(0.0)
                        .font_size(t.text.xs.size)
                        .color(c.text_muted),
                )
                .child(val)
        };

        let mut meta = col().w_full().gap(t.spacing.s2).child(meta_row(
            self.labels.priority,
            Tag::new(issue.priority.code())
                .tone(issue.priority.tone())
                .size(TagSize::XSmall)
                .build(cx),
        ));
        if let Some(who) = issue.assignee {
            meta = meta.child(meta_row(
                self.labels.assignee,
                row()
                    .align(Align::Center)
                    .gap(6.0)
                    .child(
                        Avatar::new(who.clone(), derive_initials(&who))
                            .size(18.0)
                            .build(cx),
                    )
                    .child(text(who).font_size(t.text.xs.size).color(c.text_strong)),
            ));
        }
        if let Some(ms) = issue.milestone {
            meta = meta.child(meta_row(
                self.labels.milestone,
                Tag::new(ms)
                    .icon(Builtin::Flag)
                    .tone(Tone::Neutral)
                    .size(TagSize::XSmall)
                    .build(cx),
            ));
        }
        if let Some(est) = issue.estimate {
            meta = meta.child(meta_row(
                self.labels.estimate,
                text(est)
                    .family(Family::Mono)
                    .font_size(t.text.xs.size)
                    .color(c.text_strong),
            ));
        }

        let mut body = col()
            .w_full()
            .pad(t.spacing.s4)
            .gap(t.spacing.s3)
            .child(
                row()
                    .w_full()
                    .align(Align::Center)
                    .gap(t.spacing.s2)
                    .child(
                        text(issue.id)
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                    )
                    .child(
                        text(issue.title)
                            .font_size(t.text.md.size)
                            .weight(t.text.weight.semibold)
                            .color(c.text_strong)
                            .grow(1.0)
                            .min_w(0.0),
                    ),
            )
            .child(
                col()
                    .w_full()
                    .gap(t.spacing.s1)
                    .child(
                        text(self.labels.status)
                            .font_size(t.text.xs.size)
                            .color(c.text_muted),
                    )
                    .child(states_row),
            );
        if !issue.description.is_empty() {
            body = body.child(
                text(issue.description)
                    .font_size(t.text.sm.size)
                    .color(c.text_body)
                    .wrap(true),
            );
        }
        if !issue.labels.is_empty() {
            let mut tags = wrap_row().gap(t.spacing.s1);
            for (lbl, tone) in issue.labels {
                tags = tags.child(Tag::new(lbl).tone(tone).size(TagSize::XSmall).build(cx));
            }
            body = body.child(tags);
        }
        body = body.child(Divider::horizontal().build(cx)).child(meta);

        card_frame(t, CardStyle::Panel, body)
            .key(self.key)
            .role(Role::Region)
            .label(self.labels.region)
            .w_full()
            .clip()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pr_tab_round_trips_indices() {
        for (i, tab) in [
            (0, PrTab::Conversation),
            (1, PrTab::Commits),
            (2, PrTab::Checks),
            (3, PrTab::Files),
        ] {
            assert_eq!(PrTab::from_index(i), tab);
            assert_eq!(tab.index(), i);
        }
    }

    #[test]
    fn issue_item_builder_sets_metadata() {
        let item = IssueItem::new("WEFT-523", "Add PR review")
            .state(IssueState::InProgress)
            .priority(IssuePriority::High)
            .assignee("Mara")
            .milestone("v0.5")
            .estimate("5pt")
            .label("feat", Tone::Accent)
            .comments(3);
        assert_eq!(item.state, IssueState::InProgress);
        assert_eq!(item.priority, IssuePriority::High);
        assert_eq!(item.comments, 3);
        assert_eq!(item.labels.len(), 1);
    }
}
