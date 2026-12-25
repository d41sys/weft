//! [`GitTree`]: interactive Git commit DAG graph with color-coded swimlane curves, ref badges
//! (HEAD, branches, remotes, tags), commit details, and optional working-tree status file list.

use std::rc::Rc;

use weft::{
    Act, Align, Builtin, Color, ColorExt, Cx, El, Family, Key, Path, Point, Rect, Role, TextAlign,
    col, el, icon, path, row, text,
};

use crate::card::{CardStyle, card_frame};
use crate::choice::Tone;
use crate::divider::Divider;
use crate::look::{
    Handler, held, hover, hover_selected, pressable, quick, scaled, selected_fill, tone_color,
    tone_ink,
};
use crate::tag::{Tag, TagSize};

/// Kind of Git ref badge shown beside a commit message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GitRefKind {
    /// Currently checked-out HEAD ref.
    Head,
    /// Local branch ref.
    Branch,
    /// Remote-tracking branch ref.
    Remote,
    /// Annotated or lightweight tag.
    Tag,
}

/// A named Git ref attached to a [`GitCommit`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitRef {
    /// Ref display name (e.g. `"main"`, `"v1.0.0"`).
    pub name: String,
    /// Ref classification controlling badge tone and icon.
    pub kind: GitRefKind,
}

impl GitRef {
    /// Creates a local branch ref badge.
    pub fn branch(name: impl Into<String>) -> GitRef {
        GitRef {
            name: name.into(),
            kind: GitRefKind::Branch,
        }
    }

    /// Creates a HEAD ref badge.
    pub fn head(name: impl Into<String>) -> GitRef {
        GitRef {
            name: name.into(),
            kind: GitRefKind::Head,
        }
    }

    /// Creates a remote-tracking ref badge.
    pub fn remote(name: impl Into<String>) -> GitRef {
        GitRef {
            name: name.into(),
            kind: GitRefKind::Remote,
        }
    }

    /// Creates a tag ref badge.
    pub fn tag(name: impl Into<String>) -> GitRef {
        GitRef {
            name: name.into(),
            kind: GitRefKind::Tag,
        }
    }
}

/// One commit node in a [`GitTree`] DAG.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitCommit {
    /// Commit hash (full or abbreviated; first 7 chars displayed).
    pub sha: String,
    /// Parent commit hashes (0 = root, 1 = normal, 2+ = merge).
    pub parents: Vec<String>,
    /// Commit subject line.
    pub message: String,
    /// Author display name.
    pub author: String,
    /// Relative or formatted timestamp string.
    pub time: String,
    /// Refs pointing to this commit.
    pub refs: Vec<GitRef>,
}

impl GitCommit {
    /// Creates a commit node with `sha`, `message`, `author`, and `time`.
    pub fn new(
        sha: impl Into<String>,
        message: impl Into<String>,
        author: impl Into<String>,
        time: impl Into<String>,
    ) -> GitCommit {
        GitCommit {
            sha: sha.into(),
            parents: Vec::new(),
            message: message.into(),
            author: author.into(),
            time: time.into(),
            refs: Vec::new(),
        }
    }

    /// Appends a parent commit SHA.
    pub fn parent(mut self, sha: impl Into<String>) -> Self {
        self.parents.push(sha.into());
        self
    }

    /// Sets all parent commit SHAs.
    pub fn parents(mut self, shas: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.parents = shas.into_iter().map(Into::into).collect();
        self
    }

    /// Attaches a ref badge to this commit.
    pub fn git_ref(mut self, r: GitRef) -> Self {
        self.refs.push(r);
        self
    }
}

/// Working-tree modification state for a [`GitStatusFile`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GitFileStatus {
    /// Modified tracked file (`M`).
    Modified,
    /// Newly added / staged file (`A`).
    Added,
    /// Deleted tracked file (`D`).
    Deleted,
    /// Renamed file (`R`).
    Renamed,
    /// Untracked file (`?`).
    Untracked,
}

impl GitFileStatus {
    fn code(self) -> &'static str {
        match self {
            GitFileStatus::Modified => "M",
            GitFileStatus::Added => "A",
            GitFileStatus::Deleted => "D",
            GitFileStatus::Renamed => "R",
            GitFileStatus::Untracked => "?",
        }
    }

    fn tone(self) -> Tone {
        match self {
            GitFileStatus::Modified => Tone::Warning,
            GitFileStatus::Added => Tone::Success,
            GitFileStatus::Deleted => Tone::Danger,
            GitFileStatus::Renamed => Tone::Accent,
            GitFileStatus::Untracked => Tone::Neutral,
        }
    }
}

/// A file entry in an optional working-tree / changed-files section under [`GitTree`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitStatusFile {
    /// Relative repository path.
    pub path: String,
    /// Modification kind.
    pub status: GitFileStatus,
    /// Inserted line count.
    pub additions: u32,
    /// Deleted line count.
    pub deletions: u32,
}

impl GitStatusFile {
    /// Creates a status file entry.
    pub fn new(
        path: impl Into<String>,
        status: GitFileStatus,
        additions: u32,
        deletions: u32,
    ) -> GitStatusFile {
        GitStatusFile {
            path: path.into(),
            status,
            additions,
            deletions,
        }
    }
}

/// Caller-supplied accessible labels for [`GitTree`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GitTreeLabels {
    /// Accessible region label for the commit graph.
    pub region: String,
    /// Optional heading shown above the working-tree status file list.
    pub status_heading: String,
}

impl GitTreeLabels {
    /// Creates labels with a region name and optional status heading.
    pub fn new(region: impl Into<String>, status_heading: impl Into<String>) -> GitTreeLabels {
        GitTreeLabels {
            region: region.into(),
            status_heading: status_heading.into(),
        }
    }
}

/// Computed swimlane geometry for one commit row in the DAG.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommitRowLayout {
    /// Column lane occupied by this commit's node.
    pub lane: usize,
    /// Palette index for this commit's lane.
    pub color: usize,
    /// Vertical pass-through rails `(lane, color)` that continue straight through this row.
    pub rails: Vec<(usize, usize)>,
    /// Outgoing edges `(from_lane, to_lane, color)` connecting this commit down to its parents.
    pub edges: Vec<(usize, usize, usize)>,
    /// Incoming edges `(from_lane, to_lane, color)` arriving from above into this commit.
    pub incoming: Vec<(usize, usize, usize)>,
    /// Whether this commit is a merge (2+ parents).
    pub is_merge: bool,
    /// Whether this commit has a HEAD ref.
    pub is_head: bool,
}

/// Complete swimlane layout across a topological list of commits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommitGraphLayout {
    /// Per-row lane and edge assignments, in the same order as the input commits.
    pub rows: Vec<CommitRowLayout>,
    /// Peak lane count across the graph.
    pub max_lanes: usize,
}

/// Assigns deterministic swimlanes and branch/merge edges to a topologically ordered commit list
/// (newest commit first).
pub fn layout_commit_graph(commits: &[GitCommit]) -> CommitGraphLayout {
    // Each active lane tracks `(expected_sha, color_idx)`.
    let mut active: Vec<Option<(String, usize)>> = Vec::new();
    let mut next_color: usize = 0;
    let mut rows = Vec::with_capacity(commits.len());
    let mut max_lanes: usize = 1;

    for commit in commits {
        // Find all active lanes waiting for this commit's SHA.
        let matching: Vec<usize> = active
            .iter()
            .enumerate()
            .filter_map(|(idx, slot)| {
                slot.as_ref()
                    .filter(|(sha, _)| sha == &commit.sha)
                    .map(|_| idx)
            })
            .collect();

        let (lane, color) = if let Some(&first) = matching.first() {
            let col = active[first].as_ref().map_or(0, |(_, c)| *c);
            (first, col)
        } else {
            let col = next_color;
            next_color = next_color.wrapping_add(1);
            if let Some(free) = active.iter().position(Option::is_none) {
                active[free] = Some((commit.sha.clone(), col));
                (free, col)
            } else {
                active.push(Some((commit.sha.clone(), col)));
                (active.len() - 1, col)
            }
        };

        // Incoming edges: the primary lane arrives straight down, and any secondary matching lanes
        // converge into `lane` and become free.
        let mut incoming = Vec::new();
        for &m in &matching {
            let m_col = active[m].as_ref().map_or(color, |(_, c)| *c);
            incoming.push((m, lane, m_col));
            active[m] = None;
        }

        // Capture pass-through rails (other active lanes unaffected by this commit).
        let rails: Vec<(usize, usize)> = active
            .iter()
            .enumerate()
            .filter_map(|(idx, slot)| {
                if idx == lane {
                    None
                } else {
                    slot.as_ref().map(|(_, c)| (idx, *c))
                }
            })
            .collect();

        // Outgoing edges to each parent.
        let mut edges = Vec::new();
        for (pi, parent_sha) in commit.parents.iter().enumerate() {
            // If a leftward (primary) lane is already tracking `parent_sha` — or this is a merge
            // parent matching any active lane — route into it. Otherwise keep the first parent
            // straight down `lane` so the main trunk never drifts rightward.
            let existing = active
                .iter()
                .position(|slot| slot.as_ref().is_some_and(|(s, _)| s == parent_sha));
            if let Some(ex) = existing.filter(|&ex| pi > 0 || ex < lane) {
                let e_col = if pi == 0 {
                    color
                } else {
                    active[ex].as_ref().map_or(color, |(_, c)| *c)
                };
                edges.push((lane, ex, e_col));
            } else if pi == 0 {
                // First parent continues straight down the same lane & color.
                active[lane] = Some((parent_sha.clone(), color));
                edges.push((lane, lane, color));
            } else {
                // Merge parent branches onto a free lane with a fresh color.
                let b_col = next_color;
                next_color = next_color.wrapping_add(1);
                let target = if let Some(free) = active.iter().position(Option::is_none) {
                    active[free] = Some((parent_sha.clone(), b_col));
                    free
                } else {
                    active.push(Some((parent_sha.clone(), b_col)));
                    active.len() - 1
                };
                edges.push((lane, target, b_col));
            }
        }

        // Trim trailing empty slots to keep graph width compact.
        while active.last().is_some_and(Option::is_none) {
            active.pop();
        }
        max_lanes = max_lanes.max(active.len()).max(lane + 1);

        rows.push(CommitRowLayout {
            lane,
            color,
            rails,
            edges,
            incoming,
            is_merge: commit.parents.len() >= 2,
            is_head: commit.refs.iter().any(|r| r.kind == GitRefKind::Head),
        });
    }

    CommitGraphLayout { rows, max_lanes }
}

const LANE_W: f32 = 16.0;
const GRAPH_PAD_X: f32 = 12.0;

fn lane_color(t: &weft::Theme, idx: usize) -> Color {
    let c = &t.colors;
    let palette = [
        c.accent,
        c.success,
        c.warning,
        c.danger,
        c.accent.mix(c.success, 0.5),
        c.warning.mix(c.danger, 0.5),
    ];
    palette[idx % palette.len()]
}

/// Interactive Git commit history graph with swimlane curves, ref badges, and optional working-tree
/// status file list.
pub struct GitTree<S> {
    key: Key,
    labels: GitTreeLabels,
    commits: Vec<GitCommit>,
    status_files: Vec<GitStatusFile>,
    selected: Option<String>,
    on_select: Option<Handler<S, String>>,
    on_select_file: Option<Handler<S, String>>,
}

impl<S: 'static> GitTree<S> {
    /// Creates a GitTree with `key`, localized `labels`, and topologically ordered `commits`.
    pub fn new(
        key: impl Into<Key>,
        labels: GitTreeLabels,
        commits: impl IntoIterator<Item = GitCommit>,
    ) -> GitTree<S> {
        GitTree {
            key: key.into(),
            labels,
            commits: commits.into_iter().collect(),
            status_files: Vec::new(),
            selected: None,
            on_select: None,
            on_select_file: None,
        }
    }

    /// Sets the selected commit SHA.
    pub fn selected(mut self, sha: Option<impl Into<String>>) -> Self {
        self.selected = sha.map(Into::into);
        self
    }

    /// Appends working-tree or commit changed files beneath the graph.
    pub fn status_files(mut self, files: impl IntoIterator<Item = GitStatusFile>) -> Self {
        self.status_files = files.into_iter().collect();
        self
    }

    /// Called with a commit's SHA when its row is pressed.
    pub fn on_select(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_select = Some(Rc::new(f));
        self
    }

    /// Called with a file path when a status file row is pressed.
    pub fn on_select_file(mut self, f: impl Fn(&mut S, &mut Act, String) + 'static) -> Self {
        self.on_select_file = Some(Rc::new(f));
        self
    }

    /// Builds the GitTree element.
    pub fn build(self, cx: &Cx) -> El<S> {
        let t = cx.theme();
        let c = &t.colors;
        let k = self.key.as_str().to_string();
        let layout = layout_commit_graph(&self.commits);
        let row_h = scaled(t, 38.0);
        let graph_w = (layout.max_lanes as f32 * LANE_W + GRAPH_PAD_X * 2.0).max(40.0);
        let lane_x = |l: usize| GRAPH_PAD_X + (l as f32 + 0.5) * LANE_W;
        let mid_y = row_h * 0.5;
        // The columns after the message are as wide as the widest of their words, in every row.
        let widest = |family: Family, words: &dyn Fn(&GitCommit) -> String| {
            let wide = |c| {
                let regular = t.text.weight.regular;
                cx.measure_text(&words(c), t.text.xs.size, regular, family, None)
                    .width
            };
            self.commits.iter().map(wide).fold(0.0, f32::max).ceil()
        };
        let sha_w = widest(Family::Mono, &|c| c.sha.chars().take(7).collect());
        let author_w = widest(Family::default(), &|c| c.author.clone());
        let time_w = widest(Family::default(), &|c| c.time.clone());

        let mut list = col().w_full().hover_group();
        for (i, (commit, rl)) in self.commits.iter().zip(&layout.rows).enumerate() {
            if i > 0 {
                list = list.child(el().w_full().h(1.0).fill(c.line.with_alpha(0.45)));
            }
            let is_sel = self.selected.as_deref() == Some(commit.sha.as_str());
            let mut graph_cell = el().w(graph_w).h(row_h).shrink(0.0).a11y_hidden(true);

            // Draw pass-through rails, incoming curves, and outgoing curves grouped by color index.
            let mut by_color: Vec<(usize, Path)> = Vec::new();
            fn get_path(map: &mut Vec<(usize, Path)>, ci: usize) -> &mut Path {
                if let Some(pos) = map.iter().position(|(k, _)| *k == ci) {
                    &mut map[pos].1
                } else {
                    map.push((ci, Path::new()));
                    &mut map.last_mut().expect("pushed").1
                }
            }
            for &(l, ci) in &rl.rails {
                let x = lane_x(l);
                let p = get_path(&mut by_color, ci);
                p.move_to(Point::new(x, 0.0));
                p.line_to(Point::new(x, row_h));
            }
            for &(from_l, to_l, ci) in &rl.incoming {
                let x0 = lane_x(from_l);
                let x1 = lane_x(to_l);
                let p = get_path(&mut by_color, ci);
                p.move_to(Point::new(x0, 0.0));
                if from_l == to_l {
                    p.line_to(Point::new(x1, mid_y));
                } else {
                    p.cubic_to(
                        Point::new(x0, mid_y * 0.55),
                        Point::new(x1, mid_y * 0.45),
                        Point::new(x1, mid_y),
                    );
                }
            }
            for &(from_l, to_l, ci) in &rl.edges {
                let x0 = lane_x(from_l);
                let x1 = lane_x(to_l);
                let p = get_path(&mut by_color, ci);
                p.move_to(Point::new(x0, mid_y));
                if from_l == to_l {
                    p.line_to(Point::new(x1, row_h));
                } else {
                    p.cubic_to(
                        Point::new(x0, mid_y + (row_h - mid_y) * 0.55),
                        Point::new(x1, mid_y + (row_h - mid_y) * 0.45),
                        Point::new(x1, row_h),
                    );
                }
            }
            let vb = Rect::new(0.0, 0.0, graph_w, row_h);
            for (ci, p) in by_color {
                if !p.is_empty() {
                    graph_cell = graph_cell.child(
                        path(p)
                            .view_box(vb)
                            .absolute()
                            .left(0.0)
                            .top(0.0)
                            .size(graph_w, row_h)
                            .path_stroke(lane_color(t, ci), 1.8),
                    );
                }
            }
            // Commit dot (double-ringed for HEAD or merge commit).
            let nx = lane_x(rl.lane);
            let node_col = lane_color(t, rl.color);
            let outer_r = if rl.is_head || rl.is_merge { 5.0 } else { 3.8 };
            let dot = Path::circle(Point::new(nx, mid_y), outer_r);
            let mut dot_el = path(dot)
                .view_box(vb)
                .absolute()
                .left(0.0)
                .top(0.0)
                .size(graph_w, row_h);
            dot_el = if rl.is_merge {
                dot_el.path_fill(c.raised).path_stroke(node_col, 2.0)
            } else {
                dot_el.path_fill(node_col).path_stroke(c.raised, 1.5)
            };
            graph_cell = graph_cell.child(dot_el);

            let short_sha: String = commit.sha.chars().take(7).collect();
            // Cut off where the columns after it start, when the branches alone fill it.
            let mut title_row = row()
                .grow(1.0)
                .min_w(0.0)
                .clip()
                .align(Align::Center)
                .gap(t.spacing.s2);
            for r in &commit.refs {
                let (tone, glyph) = match r.kind {
                    GitRefKind::Head => (Tone::Accent, Builtin::GitBranch),
                    GitRefKind::Branch => (Tone::Success, Builtin::GitBranch),
                    GitRefKind::Remote => (Tone::Neutral, Builtin::GitFork),
                    GitRefKind::Tag => (Tone::Warning, Builtin::Bookmark),
                };
                title_row = title_row.child(
                    Tag::new(r.name.clone())
                        .icon(glyph)
                        .tone(tone)
                        .size(TagSize::XSmall)
                        .build(cx),
                );
            }
            title_row = title_row.child(
                text(commit.message.clone())
                    .grow(1.0)
                    .min_w(0.0)
                    .max_lines(1)
                    .tooltip_when_cut()
                    .font_size(t.text.sm.size)
                    .weight(if is_sel || rl.is_head {
                        t.text.weight.semibold
                    } else {
                        t.text.weight.medium
                    })
                    .color(c.text_strong),
            );

            let meta = row()
                .shrink(0.0)
                .align(Align::Center)
                .gap(t.spacing.s3)
                .child(
                    text(short_sha.clone())
                        .w(sha_w)
                        .family(Family::Mono)
                        .font_size(t.text.xs.size)
                        .color(c.accent)
                        .wrap(false),
                )
                .child(
                    text(commit.author.clone())
                        .w(author_w)
                        .font_size(t.text.xs.size)
                        .color(c.text_muted)
                        .wrap(false),
                )
                .child(
                    text(commit.time.clone())
                        .w(time_w)
                        .text_align(TextAlign::End)
                        .font_size(t.text.xs.size)
                        .color(c.text_muted)
                        .wrap(false),
                );

            let mut commit_row = row()
                .key(format!("{k}:commit:{}", commit.sha))
                .role(Role::ListItem)
                .label(format!("{short_sha} {}", commit.message))
                .selected(is_sel)
                .w_full()
                .h(row_h)
                .pad_end(t.spacing.s3)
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
                .child(graph_cell)
                .child(title_row)
                .child(meta);

            if let Some(cb) = &self.on_select {
                let cb = Rc::clone(cb);
                let sha = commit.sha.clone();
                commit_row = commit_row.on_press_with(move |s, a| cb(s, a, sha.clone()));
            }
            list = list.child(pressable(t, commit_row, false));
        }

        let mut body = col().w_full().child(list);
        if !self.status_files.is_empty() {
            body = body.child(Divider::horizontal().build(cx));
            let mut status_col = col().w_full().pad(t.spacing.s3).gap(t.spacing.s1);
            if !self.labels.status_heading.is_empty() {
                status_col = status_col.child(
                    text(self.labels.status_heading)
                        .font_size(t.text.xs.size)
                        .weight(t.text.weight.semibold)
                        .color(c.text_muted),
                );
            }
            for f in &self.status_files {
                let st_col = tone_ink(t, f.status.tone());
                let mut frow = row()
                    .key(format!("{k}:file:{}", f.path))
                    .role(Role::ListItem)
                    .label(f.path.clone())
                    .w_full()
                    .min_h(26.0)
                    .pad_xy(t.spacing.s2, 2.0)
                    .radius(t.radii.small)
                    .align(Align::Center)
                    .gap(t.spacing.s2)
                    .hover_fill(hover(t))
                    .pressed_fill(held(t))
                    .animate(quick(t))
                    .child(
                        text(f.status.code())
                            .w(14.0)
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .weight(t.text.weight.semibold)
                            .color(st_col),
                    )
                    .child(icon(Builtin::File).size(13.0).color(c.text_muted).el())
                    .child(
                        text(f.path.clone())
                            .grow(1.0)
                            .min_w(0.0)
                            .max_lines(1)
                            .tooltip_when_cut()
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .color(c.text_body),
                    );
                if f.additions > 0 {
                    frow = frow.child(
                        text(format!("+{}", f.additions))
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .color(tone_color(t, Tone::Success))
                            .wrap(false),
                    );
                }
                if f.deletions > 0 {
                    frow = frow.child(
                        text(format!("-{}", f.deletions))
                            .family(Family::Mono)
                            .font_size(t.text.xs.size)
                            .color(tone_color(t, Tone::Danger))
                            .wrap(false),
                    );
                }
                if let Some(cb) = &self.on_select_file {
                    let cb = Rc::clone(cb);
                    let path_s = f.path.clone();
                    frow = frow.on_press_with(move |s, a| cb(s, a, path_s.clone()));
                }
                status_col = status_col.child(pressable(t, frow, false));
            }
            body = body.child(status_col);
        }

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
    fn commit_graph_lays_out_branch_and_merge_lanes() {
        let commits = vec![
            GitCommit::new("m1", "Merge feat/ui", "Alice", "1h")
                .parents(["c2", "f1"])
                .git_ref(GitRef::head("main")),
            GitCommit::new("f1", "Add curve", "Bob", "2h")
                .parent("c1")
                .git_ref(GitRef::branch("feat/ui")),
            GitCommit::new("c2", "Fix layout", "Alice", "3h").parent("c1"),
            GitCommit::new("c1", "Init", "Alice", "1d"),
        ];
        let layout = layout_commit_graph(&commits);
        assert_eq!(layout.rows.len(), 4);
        assert!(layout.max_lanes >= 2, "merge creates a second lane");
        assert!(layout.rows[0].is_merge && layout.rows[0].is_head);
        assert_eq!(layout.rows[0].edges.len(), 2);
        // Both parents converge cleanly into c1.
        assert_eq!(layout.rows[3].incoming.len(), 2);
    }
}
