//! The viewers of developer data, JSON, logs and diffs, and the parts every chart is built from.

use weft::{Align, Cx, El, col, row, wrap_row};
use weft_kit::{
    Button, ButtonSize, ButtonVariant, ChartHeader, ChartLegend, ChartStatus, ChartSwatch, Comment,
    DataTheme, DataVariant, Diff, DiffLabels, DiffMode, GitCommit, GitFileStatus, GitRef,
    GitStatusFile, GitTree, GitTreeLabels, JsonValue, JsonViewer, LegendEntry, LogEntry, LogLevel,
    LogViewer, PrChangedFile, PrCheck, PrCheckState, PrReview, PrReviewComment, PrReviewLabels,
    PrReviewer, PrStatus, Segmented, SwatchSize, Text, TextInk, TypeSize,
};

use super::st;
use crate::App;
use crate::doc::{DocPage, Example, note, say};

/// The file before the change the diff page shows.
pub const OLD: &str = "\
use std::collections::HashMap;

/// A cache of the lines of a file.
pub struct Cache {
    lines: HashMap<usize, String>,
    hits: u32,
}

impl Cache {
    pub fn new() -> Cache {
        Cache {
            lines: HashMap::new(),
            hits: 0,
        }
    }

    pub fn get(&mut self, n: usize) -> Option<&String> {
        let found = self.lines.get(&n);
        if found.is_some() {
            self.hits += 1;
        }
        found
    }

    pub fn put(&mut self, n: usize, line: String) {
        self.lines.insert(n, line);
    }

    pub fn len(&self) -> usize {
        self.lines.len()
    }

    pub fn clear(&mut self) {
        self.lines.clear();
        self.hits = 0;
    }

    pub fn ratio(&self, asked: u32) -> f32 {
        self.hits as f32 / asked as f32
    }
}
";

/// The file after the change.
pub const NEW: &str = "\
use std::collections::HashMap;

/// A cache of the lines of a file, with a limit.
pub struct Cache {
    lines: HashMap<usize, String>,
    hits: u32,
    limit: usize,
}

impl Cache {
    pub fn new(limit: usize) -> Cache {
        Cache {
            lines: HashMap::new(),
            hits: 0,
            limit,
        }
    }

    pub fn get(&mut self, n: usize) -> Option<&String> {
        let found = self.lines.get(&n);
        if found.is_some() {
            self.hits += 1;
        }
        found
    }

    pub fn put(&mut self, n: usize, line: String) {
        if self.lines.len() >= self.limit {
            self.lines.clear();
        }
        self.lines.insert(n, line);
    }

    pub fn len(&self) -> usize {
        self.lines.len()
    }

    pub fn clear(&mut self) {
        self.lines.clear();
        self.hits = 0;
    }

    pub fn ratio(&self, asked: u32) -> f32 {
        if asked == 0 {
            return 0.0;
        }
        self.hits as f32 / asked as f32
    }
}
";

pub fn json_viewer(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    let payload = JsonValue::object([
        ("event", JsonValue::str("frame.committed")),
        ("fps", JsonValue::Number(120.0)),
        ("zero_unsafe", JsonValue::Bool(true)),
        ("trace", JsonValue::Null),
        (
            "metrics",
            JsonValue::object([
                ("p99_ms", JsonValue::Number(2.39)),
                ("crates", JsonValue::Number(151.0)),
                ("backend", JsonValue::str("Metal")),
            ]),
        ),
        (
            "themes",
            JsonValue::array([
                JsonValue::str("Zinc"),
                JsonValue::str("Penta"),
                JsonValue::str("Classic"),
            ]),
        ),
    ]);
    let viewer = JsonViewer::new("json-viewer-demo", payload, &d.json_open)
        .max_height(280.0)
        .on_toggle(|s: &mut App, _, path| {
            let open = &mut st(s).json_open;
            let words = if open.remove(&path) {
                format!("Folded {path}")
            } else {
                open.insert(path.clone());
                format!("Opened {path}")
            };
            say(s, "json-viewer", words);
        })
        .on_copy_path(|s: &mut App, _, path| say(s, "json-viewer", format!("Copied {path}")))
        .build(cx);
    DocPage::of("json-viewer")
        .example(
            Example::new(
                "json-viewer-basic",
                "A payload",
                col()
                    .w_full()
                    .gap(cx.theme().spacing.s3)
                    .child(viewer)
                    .child(note(s, cx, "json-viewer", "Open a branch, or copy a path.")),
            )
            .description("Objects and arrays fold; strings, numbers, booleans and null each have their colour.")
            .code(
                r#"let payload = JsonValue::object([
    ("event", JsonValue::str("frame.committed")),
    ("fps", JsonValue::Number(120.0)),
    ("metrics", JsonValue::object([("p99_ms", JsonValue::Number(2.39))])),
]);
JsonViewer::new("payload", payload, &s.open) // the paths that are open: "$", "$.metrics"
    .max_height(280.0)
    .on_toggle(|s: &mut App, _, path| toggle(&mut s.open, path))
    .on_copy_path(|s: &mut App, a, path| a.copy_text(path))
    .build(cx)"#,
            )
            .note("The app keeps which paths are open, so a reload can keep them."),
        )
        .build(s, cx)
}

pub fn log_viewer(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    let logs = [
        (
            "15:04:10.012",
            LogLevel::Info,
            "metal",
            "Command queue ready",
        ),
        (
            "15:04:10.020",
            LogLevel::Debug,
            "metal",
            "Pipeline cache: 42 states",
        ),
        (
            "15:04:10.044",
            LogLevel::Info,
            "text",
            "Glyph atlas primed (2x)",
        ),
        (
            "15:04:10.128",
            LogLevel::Warn,
            "layout",
            "Flex item clamped to min_w",
        ),
        (
            "15:04:10.219",
            LogLevel::Error,
            "net",
            "Telemetry endpoint unreachable",
        ),
        (
            "15:04:10.305",
            LogLevel::Info,
            "a11y",
            "Accessibility tree published",
        ),
        ("15:04:10.311", LogLevel::Warn, "net", "Retrying in 2 s"),
    ];
    let viewer = LogViewer::new(
        "log-viewer-demo",
        logs.iter()
            .map(|(time, level, target, words)| LogEntry::new(*time, *level, *target, *words)),
    )
    .level(d.log_level)
    .query(&d.log_query)
    .height(240.0)
    .on_level(|s: &mut App, _, level| {
        st(s).log_level = level;
        let words = level.map_or("All levels".into(), |l| format!("Level: {l:?}"));
        say(s, "log-viewer", words);
    })
    .on_query(|s: &mut App, _, q| st(s).log_query = q)
    .copy_label("Copy line")
    .copied(d.log_copied)
    .on_copy(|s: &mut App, _, i| {
        st(s).log_copied = Some(i);
        say(s, "log-viewer", format!("Copied line {}", i + 1));
    })
    .build(cx);
    DocPage::of("log-viewer")
        .example(
            Example::new(
                "log-viewer-basic",
                "A filtered stream",
                col()
                    .w_full()
                    .gap(cx.theme().spacing.s3)
                    .child(viewer)
                    .child(note(s, cx, "log-viewer", "Pick a level or search.")),
            )
            .description("Lines coloured by level; the chips filter by level and the field keeps the lines that match. Drag across lines to select them, or copy one line from its button.")
            .code(
                r#"LogViewer::new("logs", [
    LogEntry::new("15:04:10.012", LogLevel::Info, "metal", "Command queue ready"),
    LogEntry::new("15:04:10.219", LogLevel::Error, "net", "Telemetry endpoint unreachable"),
])
.level(s.level)
.query(&s.query)
.height(240.0)
.on_level(|s: &mut App, _, level| s.level = level)
.on_query(|s: &mut App, _, q| s.query = q)
.copy_label("Copy line")
.copied(s.copied)
.on_copy(|s: &mut App, _, i| s.copied = Some(i))
.build(cx)"#,
            )
            .note("The text is selectable: a drag selects across lines and Cmd/Ctrl+C copies them, a line to a line.")
            .note("The copy button of a line shows while the pointer is on it, and a check once it has copied."),
        )
        .build(s, cx)
}

pub fn diff(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    let t = cx.theme();
    let mode = Segmented::new("diff-mode", "Layout", ["One column", "Two columns"])
        .selected(Some(d.diff.mode() as usize))
        .on_select(|s: &mut App, _, i| {
            st(s).diff.set_mode(if i == 0 {
                DiffMode::Unified
            } else {
                DiffMode::Split
            });
        })
        .build(cx);
    let view = Diff::new(
        "diff-demo",
        "Changes to cache.rs",
        &d.diff,
        |s: &mut App| &mut s.forms_data.data.diff,
    )
    .title("src/cache.rs")
    .actions(mode)
    .height(420.0)
    .labels(DiffLabels {
        added: "Added".into(),
        removed: "Removed".into(),
        unchanged: String::new(),
        comment: std::rc::Rc::new(|n| format!("Comment on line {n}")),
        folded: std::rc::Rc::new(|n| format!("{n} unchanged lines")),
    })
    .on_comment(|s: &mut App, _, (side, line)| {
        let d = st(s);
        let id = d.next_comment;
        d.next_comment += 1;
        d.diff.add_comment(Comment {
            id,
            side,
            line,
            author: "You".into(),
            body: "Looks right to me.".into(),
        });
        say(
            s,
            "diff",
            format!("Comment {id} on {side:?} line {}", line + 1),
        );
    })
    .build(cx);
    DocPage::of("diff")
        .example(
            Example::new(
                "diff-basic",
                "Two versions of a file",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(view)
                    .child(note(s, cx, "diff", "Click a line number to comment.")),
            )
            .description("Added and removed lines with the words that changed, each run headed by where it is, unchanged runs folded, in one column or two.")
            .code(
                r#"// state: let diff = DiffModel::new(OLD, NEW).language("rs");
Diff::new("diff", "Changes to cache.rs", &s.diff, |s: &mut App| &mut s.diff)
    .title("src/cache.rs") // a header with the lines added and taken out
    .actions(layout_switch)
    .height(420.0)
    .labels(labels)
    .on_comment(|s: &mut App, _, (side, line)| {
        s.diff.add_comment(Comment { id, side, line, author: "You".into(), body: "…".into() });
    })
    .build(cx)
// s.diff.set_mode(DiffMode::Split) shows it in two columns"#,
            )
            .note("The model owns the folds and the comments, so the view keeps them as it rebuilds.")
            .note("A fold unfolds its lines from its place on a press; the keyboard walks the lines as a list.")
            .note("The text is selectable across lines; the numbers and marks stay out of a copy."),
        )
        .example(
            Example::new(
                "diff-git-tree",
                "GitTree — commit DAG & working tree",
                {
                    let commits = vec![
                        GitCommit::new("9f4a21c", "Merge pull request #523: PR review & issue tracker", "Mara", "12m ago")
                            .parents(["7c18e0a", "4b8d19e"])
                            .git_ref(GitRef::head("main"))
                            .git_ref(GitRef::remote("origin/main")),
                        GitCommit::new("4b8d19e", "feat(kit): add PrReview and IssueList planning views", "Devon", "42m ago")
                            .parent("2e91f0b")
                            .git_ref(GitRef::branch("feat/dev-planning")),
                        GitCommit::new("2e91f0b", "feat(kit): add GitTree swimlane DAG layout", "Devon", "2h ago")
                            .parent("7c18e0a"),
                        GitCommit::new("7c18e0a", "perf(gfx): translation-invariant path mask cache", "Mara", "5h ago")
                            .parent("1a04d5c")
                            .git_ref(GitRef::tag("v0.4.2")),
                        GitCommit::new("1a04d5c", "fix(kit): stabilize dropdown hover anchor", "Hana", "1d ago")
                            .parent("0e82b41"),
                        GitCommit::new("0e82b41", "chore: initial design-system foundation", "Mara", "3d ago"),
                    ];
                    let status_files = vec![
                        GitStatusFile::new("kit/src/git_tree.rs", GitFileStatus::Added, 412, 0),
                        GitStatusFile::new("kit/src/pr_review.rs", GitFileStatus::Modified, 284, 19),
                        GitStatusFile::new("core/src/icon.rs", GitFileStatus::Modified, 4, 0),
                    ];
                    col()
                        .w_full()
                        .gap(t.spacing.s2)
                        .child(
                            GitTree::new(
                                "diff-git-tree-view",
                                GitTreeLabels::new("Repository commit graph", "Working tree"),
                                commits,
                            )
                            .selected(d.git_selected.clone())
                            .status_files(status_files)
                            .on_select(|s: &mut App, _, sha| {
                                st(s).git_selected = Some(sha.clone());
                                say(s, "diff-git", format!("Selected commit {sha}"));
                            })
                            .on_select_file(|s: &mut App, _, path| {
                                say(s, "diff-git", format!("Inspecting {path}"));
                            })
                            .build(cx),
                        )
                        .child(note(s, cx, "diff-git", "Select any commit or working-tree file."))
                },
            )
            .description("Interactive commit DAG with cubic Bezier branch/merge swimlanes, HEAD/branch/tag badges, and staged/unstaged working-tree changes.")
            .code(
                r#"GitTree::new("repo-graph", labels, commits)
    .selected(s.selected_sha.clone())
    .status_files(status_files)
    .on_select_commit(|s: &mut App, _, sha| s.selected_sha = Some(sha))
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "diff-pr-review",
                "PrReview — code review workspace",
                {
                    let pr_commits = vec![
                        GitCommit::new("4b8d19e", "feat(kit): add PrReview tabs and inline suggestions", "Devon", "42m ago")
                            .parent("2e91f0b")
                            .git_ref(GitRef::branch("feat/dev-planning")),
                        GitCommit::new("2e91f0b", "feat(kit): add GitTree swimlane DAG layout", "Devon", "2h ago")
                            .parent("7c18e0a"),
                    ];
                    let pr_checks = vec![
                        PrCheck::new("ci / fmt & clippy", "Zero warnings across workspace", PrCheckState::Passed)
                            .duration("38s"),
                        PrCheck::new("ci / design-system invariants", "22/22 checks passed", PrCheckState::Passed)
                            .duration("19s"),
                        PrCheck::new("ci / gallery snapshots", "Running 2 affected scripts", PrCheckState::Running)
                            .duration("12s"),
                    ];
                    let pr_files = vec![
                        PrChangedFile::new(
                            "src/cache.rs",
                            18,
                            4,
                            OLD,
                            NEW,
                            Some("rs"),
                        )
                        .viewed(d.pr_viewed.first().copied().unwrap_or(false)),
                        PrChangedFile::new(
                            "core/src/icon.rs",
                            4,
                            0,
                            "    GitFork, \"git-fork\", \"...\";\n",
                            "    GitFork, \"git-fork\", \"...\";\n    GitBranch, \"git-branch\", \"...\";\n    GitCommit, \"git-commit\", \"...\";\n    GitMerge, \"git-merge\", \"...\";\n    GitPullRequest, \"git-pull-request\", \"...\";\n",
                            Some("rs"),
                        )
                        .viewed(d.pr_viewed.get(1).copied().unwrap_or(false)),
                    ];
                    let resolved = &d.pr_resolved;
                    let pr_comments = vec![
                        PrReviewComment::new(
                            "c1",
                            "Mara Chen",
                            "18m ago",
                            "Keep the trunk straight on lane 0 when a feature branch merges back.",
                        )
                        .at("src/cache.rs", 14)
                        .suggestion("if let Some(ex) = existing.filter(|&ex| pi > 0 || ex < lane) {")
                        .resolved(resolved.iter().any(|id| id == "c1")),
                        PrReviewComment::new(
                            "c2",
                            "Hana Sato",
                            "6m ago",
                            "Looks super crisp! Verified dark-mode border contrast on the viewed checkbox.",
                        )
                        .resolved(resolved.iter().any(|id| id == "c2")),
                    ];
                    let status_lbl = match d.pr_status {
                        PrStatus::Open => "Open",
                        PrStatus::Draft => "Draft",
                        PrStatus::Merged => "Merged",
                        PrStatus::Closed => "Closed",
                    };
                    col()
                        .w_full()
                        .gap(t.spacing.s2)
                        .child(
                            PrReview::new(
                                "diff-pr-workspace",
                                523,
                                "Add GitTree, PrReview, and Issue planning components",
                                PrReviewLabels {
                                    region: "Pull request review".into(),
                                    status: status_lbl.into(),
                                    tabs_label: "Pull request sections".into(),
                                    tabs: [
                                        "Conversation".into(),
                                        "Commits".into(),
                                        "Checks".into(),
                                        "Files".into(),
                                    ],
                                    approve: "Approve".into(),
                                    request_changes: "Request changes".into(),
                                    merge: "Merge".into(),
                                    viewed: "Viewed".into(),
                                    resolve: "Resolve".into(),
                                    resolved: "Resolved".into(),
                                    apply_suggestion: "Apply suggestion".into(),
                                    commits_region: "Pull request commits".into(),
                                },
                            )
                            .description("Introduces commit graph visualization, a 4-tab pull request review workspace with inline suggestions, and sprint issue tracking.")
                            .branches("Devon", "feat/dev-planning", "main")
                            .status(d.pr_status)
                            .tab(d.pr_tab)
                            .reviewers([
                                PrReviewer::new("Mara", Some(true)),
                                PrReviewer::new("Hana", None),
                            ])
                            .commits(pr_commits)
                            .checks(pr_checks)
                            .files(pr_files)
                            .active_file(d.pr_active_file)
                            .comments(pr_comments)
                            .on_tab(|s: &mut App, _, tab| st(s).pr_tab = tab)
                            .on_select_file(|s: &mut App, _, i| st(s).pr_active_file = i)
                            .on_toggle_viewed(|s: &mut App, _, i| {
                                if let Some(slot) = st(s).pr_viewed.get_mut(i) {
                                    *slot = !*slot;
                                }
                            })
                            .on_resolve_comment(|s: &mut App, _, id| {
                                let list = &mut st(s).pr_resolved;
                                if let Some(pos) = list.iter().position(|x| x == &id) {
                                    list.remove(pos);
                                } else {
                                    list.push(id);
                                }
                            })
                            .on_apply_suggestion(|s: &mut App, _, id| {
                                say(s, "diff-pr", format!("Applied suggestion from thread {id}"));
                            })
                            .on_approve(|s: &mut App, _| say(s, "diff-pr", "Approved pull request #523"))
                            .on_request_changes(|s: &mut App, _| say(s, "diff-pr", "Requested changes on #523"))
                            .on_merge(|s: &mut App, _| {
                                st(s).pr_status = PrStatus::Merged;
                                say(s, "diff-pr", "Merged pull request #523 into main");
                            })
                            .build(cx),
                        )
                        .child(note(s, cx, "diff-pr", "Switch between Conversation, Commits, Checks, and Files."))
                },
            )
            .description("End-to-end pull request review module combining header actions, review threads with inline code suggestions, commit DAG, CI checks, and viewed-file diff tracking.")
            .code(
                r#"PrReview::new("pr", 523, "Add code review workspace", labels)
    .branches("Devon", "feat/dev-planning", "main")
    .tab(s.pr_tab)
    .commits(commits)
    .checks(checks)
    .files(files)
    .comments(comments)
    .on_tab(|s: &mut App, _, tab| s.pr_tab = tab)
    .on_merge(|s: &mut App, _| s.pr_status = PrStatus::Merged)
    .build(cx)"#,
            ),
        )
        .build(s, cx)
}

pub fn chart_parts(s: &App, cx: &Cx) -> El<App> {
    let d = &s.forms_data.data;
    let t = cx.theme();
    let palette = DataTheme::current().palette(t, 4);
    let names = ["Requests", "Errors", "Cache hits", "Retries"];
    let entries = || {
        names
            .iter()
            .zip(&palette)
            .map(|(n, c)| LegendEntry::new(*n, *c))
            .collect::<Vec<_>>()
    };
    let header = ChartHeader::new("chart-parts-header")
        .title("Traffic")
        .description("Requests per minute, last 24 hours")
        .action(
            Button::new("chart-parts-export", "Export")
                .variant(ButtonVariant::Outline)
                .size(ButtonSize::Small)
                .on_press(|s: &mut App, _| say(s, "chart-parts", "Exported"))
                .build(cx),
        )
        .build(cx);
    let legend = ChartLegend::new("chart-parts-legend", entries())
        .hidden(d.legend_hidden.iter().copied())
        .active(d.legend_active)
        .on_toggle(|s: &mut App, _, i| {
            let hidden = &mut st(s).legend_hidden;
            let words = if let Some(p) = hidden.iter().position(|h| *h == i) {
                hidden.remove(p);
                format!("Showing series {i}")
            } else {
                hidden.push(i);
                format!("Hid series {i}")
            };
            say(s, "chart-parts", words);
        })
        .on_hover(|s: &mut App, _, i| st(s).legend_active = i)
        .build(cx);
    let values = ChartLegend::new(
        "chart-parts-values",
        names
            .iter()
            .zip(&palette)
            .zip(["1 204", "18", "932", "41"])
            .map(|((n, c), v)| LegendEntry::new(*n, *c).value(v)),
    )
    .column(true)
    .build(cx);
    let states = ["Empty", "Error", "Loading"];
    let status_pick = Segmented::new("chart-parts-state", "State", states)
        .selected(Some(d.status))
        .on_select(|s: &mut App, _, i| {
            st(s).status = i;
            say(
                s,
                "chart-parts",
                format!("State: {}", ["Empty", "Error", "Loading"][i]),
            );
        })
        .build(cx);
    let status = ChartStatus::new("chart-parts-status")
        .empty(d.status == 0)
        .error(d.status == 1)
        .loading(d.status == 2)
        .empty_state("No requests in this range")
        .error_state("The metrics service did not answer. Try again in a minute.")
        .loading_label("Loading traffic")
        .height(140.0)
        .build(cx);
    let swatches = wrap_row()
        .w_full()
        .gap(t.spacing.s4)
        .align(Align::Center)
        .children(
            [
                ("Gradient", DataVariant::Gradient, SwatchSize::Small, false),
                ("Flat", DataVariant::Flat, SwatchSize::Medium, false),
                ("Outline", DataVariant::Outline, SwatchSize::Medium, false),
                ("dimmed", DataVariant::Flat, SwatchSize::Medium, true),
            ]
            .into_iter()
            .zip(&palette)
            .map(|((name, variant, size, dim), c)| {
                row()
                    .gap(t.spacing.s2)
                    .align(Align::Center)
                    .child(
                        ChartSwatch::new(*c)
                            .variant(variant)
                            .size(size)
                            .dimmed(dim)
                            .build(cx),
                    )
                    .child(
                        Text::new(name)
                            .size(TypeSize::Xs)
                            .ink(TextInk::Muted)
                            .build(cx),
                    )
            }),
        );
    DocPage::of("chart-parts")
        .example(
            Example::new(
                "chart-parts-header-example",
                "ChartHeader",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(header)
                    .child(note(s, cx, "chart-parts", "Press Export, toggle a series or pick a state.")),
            )
            .description("A title, a line under it and an action on the right, as every chart in the kit has.")
            .code(
                r#"ChartHeader::new("traffic-head")
    .title("Traffic")
    .description("Requests per minute, last 24 hours")
    .action(Button::new("export", "Export").variant(ButtonVariant::Outline).build(cx))
    .build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "chart-parts-legend-example",
                "ChartLegend",
                col().w_full().gap(t.spacing.s4).child(legend).child(values),
            )
            .description("With on_toggle each entry hides and shows its series; column with values reads as a key.")
            .code(
                r#"let colors = DataTheme::current().palette(t, 4);
ChartLegend::new("legend", [LegendEntry::new("Requests", colors[0]), LegendEntry::new("Errors", colors[1])])
    .hidden(s.hidden.iter().copied())
    .on_toggle(|s: &mut App, _, i| toggle(&mut s.hidden, i))
    .on_hover(|s: &mut App, _, i| s.lit = i)
    .build(cx)
ChartLegend::new("key", [LegendEntry::new("Requests", colors[0]).value("1 204")]).column(true).build(cx)"#,
            ),
        )
        .example(
            Example::new(
                "chart-parts-status-example",
                "ChartStatus",
                col()
                    .w_full()
                    .gap(t.spacing.s3)
                    .child(status_pick)
                    .child(status),
            )
            .description("Loading, error and empty, centred at the height the plot will take.")
            .code(
                r#"ChartStatus::new("traffic-status")
    .loading(s.loading)
    .error(s.failed)
    .empty(s.rows.is_empty())
    .error_state("The metrics service did not answer. Try again in a minute.")
    .empty_state("No requests in this range")
    .height(140.0)
    .build(cx)"#,
            )
            .note("Loading wins over an error, and an error over empty."),
        )
        .example(
            Example::new("chart-parts-swatch-example", "ChartSwatch", swatches)
                .description("The colour sample of a legend or a tooltip, in the data theme's variant.")
                .code(r#"ChartSwatch::new(color).variant(DataVariant::Outline).size(SwatchSize::Medium).dimmed(false).build(cx)"#),
        )
        .build(s, cx)
}
