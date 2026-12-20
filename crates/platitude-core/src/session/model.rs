//! What the graph is walked with and what one row of it carries: the walk
//! options, the chips, and the row the pane draws.

use std::borrow::Cow;

use super::*;

/// How much of the history the log stream walks.
#[derive(Debug, Clone, Copy)]
pub struct LogOptions {
    /// `None` walks the full history.
    pub limit: Option<u32>,
    /// What one press of the graph's tail adds to `limit`. Held rather than
    /// derived from `limit`: it is a quarter of the window the graph opened
    /// with (`session::log_window_step`).
    pub step: u32,
}

impl Default for LogOptions {
    fn default() -> Self {
        Self {
            limit: Some(DEFAULT_LOG_LIMIT),
            step: log_window_step(DEFAULT_LOG_LIMIT),
        }
    }
}

impl LogOptions {
    /// A window set to `limit`, the step following the size it opens with. A
    /// whole history (`None`) leaves the step as it was: none is asked for.
    pub(super) fn opened_at(self, limit: Option<u32>) -> Self {
        Self {
            limit,
            step: limit.map_or(self.step, log_window_step),
        }
    }

    /// The window one press of the tail wider, its step the same on every
    /// press. `None` where it is the whole history already.
    pub(super) fn grown(self) -> Option<Self> {
        let limit = self.limit?.saturating_add(self.step);
        Some(Self {
            limit: Some(limit),
            ..self
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LabelKind {
    /// Detached-HEAD marker (synthetic `HEAD` chip).
    Head,
    LocalBranch,
    RemoteBranch,
    /// Another worktree standing on this commit with no branch out — a
    /// synthetic chip like `Head`. A worktree with a branch out is said by
    /// that branch's chip instead (`RefLabel::held_elsewhere`). Its text is
    /// the folder name alone: it names only what it holds, and that a
    /// worktree stands here is all it says (user decision — ask before
    /// changing).
    Worktree,
    Tag,
}

/// One label chip on a graph row (branch / tag / HEAD).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefLabel {
    pub text: crate::Name,
    pub kind: LabelKind,
    /// Cloud badge: this name is on a remote as well.
    pub has_remote: bool,
    /// True when HEAD is on this branch (bold chip).
    pub is_head: bool,
    /// Whether this repository holds the ref — the name's colour
    /// (デザイン規約 §ref の種別). False for a remote branch, and for a tag
    /// that is only over there or drifted.
    pub here: bool,
    /// For a tag read off the remotes: the remote names carrying it,
    /// comma-separated; empty otherwise. A tag has no `origin/` namespace,
    /// so this is what tells a drift's two same-named chips apart on the
    /// hover card.
    pub remote: String,
    /// Another worktree has this branch checked out — the same bit as
    /// `BranchItem::held_elsewhere`. The chip draws its green frame off
    /// this (デザイン規約 §ref の種別).
    pub held_elsewhere: bool,
    /// `git worktree lock` is on the worktree standing here — the branch's
    /// holder, or the `Worktree` marker's worktree. False where no worktree
    /// stands.
    pub locked: bool,
    /// The `Worktree` marker's worktree is the repository's own, whose
    /// name wears the house instead of the tree (デザイン規約 §ref の種別).
    /// False on every other chip.
    pub main: bool,
}

/// The chips every commit carries, as one sorted run.
///
/// Flat rather than `HashMap<Oid, Vec<RefLabel>>`: refs are almost all one
/// name on one commit, and the map's buckets plus a four-slot `Vec` per
/// commit cost several times the labels themselves
/// (ci/baseline/code-costs-windows-x64.md §メモリの形). A streamed row
/// still looks its commit up by binary search.
#[derive(Debug, Default)]
pub(crate) struct LabelIndex {
    /// `(commit, first label, how many)`, sorted by commit.
    commits: Vec<(Oid, u32, u32)>,
    /// Every chip, grouped by commit and in the order they are drawn.
    labels: Vec<RefLabel>,
    /// The HEAD the chips are marked by ([`Self::marked_by`]).
    marks: HeadMarks,
    /// What the chips do not say of themselves, for a cut to read.
    beside: Beside,
}

/// What the rules are asked about and no chip names.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Beside {
    /// The remote branch each local branch's chip stands for as well
    /// (`RemoteBranches::folded_into_local`), both by short name, sorted by
    /// the local: hidden, the local's chip leaves the remote's to stand.
    pub(crate) folded: Vec<(crate::Name, crate::Name)>,
    /// Where the worktree of each `Worktree` chip is (`same_path_key`), by
    /// the commit and the folder's name the chip says.
    pub(crate) trees: Vec<(Oid, crate::Name, String)>,
}

/// Where a HEAD puts its marks on the chips: on its branch's chip, or —
/// on no branch — on a chip of its own on its commit.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct HeadMarks {
    branch: Option<String>,
    detached_at: Option<Oid>,
}

impl HeadMarks {
    pub(crate) fn of(head: &HeadState) -> Self {
        Self {
            branch: head.branch.clone().filter(|_| !head.detached),
            detached_at: head.oid.filter(|_| head.detached),
        }
    }

    /// Whether the local branch `name` is the one HEAD is on.
    pub(crate) fn on_branch(&self, name: &str) -> bool {
        self.branch.as_deref() == Some(name)
    }
}

impl RefLabel {
    /// The chip a HEAD on no branch wears on its commit: this window's own
    /// worktree, which the holders never carry.
    pub(crate) fn detached_head() -> Self {
        Self {
            text: crate::Name::const_new("HEAD"),
            kind: LabelKind::Head,
            has_remote: false,
            is_head: true,
            here: true,
            remote: String::new(),
            held_elsewhere: false,
            locked: false,
            main: false,
        }
    }

    /// A remote branch's, by its short name.
    pub(crate) fn remote_branch(text: crate::Name) -> Self {
        Self {
            text,
            kind: LabelKind::RemoteBranch,
            here: false,
            is_head: false,
            ..Self::detached_head()
        }
    }

    /// The ref the chip names, by its full name; `None` on the two chips
    /// that name none.
    pub(crate) fn refname(&self) -> Option<String> {
        self.kind
            .section()
            .map(|section| format!("{section}{}", self.text))
    }

    /// Whether the chip names the ref `full`.
    pub(crate) fn names(&self, full: &str) -> bool {
        self.kind
            .section()
            .and_then(|section| full.strip_prefix(section))
            == Some(self.text.as_str())
    }

    /// Whether the walk starts from what the chip names: not from a tag only
    /// a remote has.
    fn starts(&self) -> bool {
        self.kind != LabelKind::Tag || self.here
    }

    /// The order a commit's chips are drawn in: the current branch (or the
    /// detached HEAD marker) first, then by kind, then by name.
    fn place(&self) -> (bool, LabelKind, &str) {
        (!self.is_head, self.kind, self.text.as_str())
    }
}

impl LabelKind {
    /// The namespace the chip's name is short for.
    fn section(self) -> Option<&'static str> {
        match self {
            Self::LocalBranch => Some(crate::hiding::BRANCHES),
            Self::RemoteBranch => Some(crate::hiding::REMOTES),
            Self::Tag => Some(crate::hiding::TAGS),
            Self::Head | Self::Worktree => None,
        }
    }
}

impl LabelIndex {
    /// [`Self::from_pairs`] for chips whose HEAD marks `head` put.
    pub(crate) fn marked_from(
        pairs: Vec<(Oid, RefLabel)>,
        head: &HeadState,
        mut beside: Beside,
    ) -> Self {
        beside.folded.sort();
        Self {
            marks: HeadMarks::of(head),
            beside,
            ..Self::from_pairs(pairs)
        }
    }

    /// Whether these chips wear `head`'s marks.
    pub(crate) fn marked_as(&self, head: &HeadState) -> bool {
        self.marks == HeadMarks::of(head)
    }

    /// The same chips with HEAD's marks where `head` puts them: the
    /// current branch's chip bold and first on its commit, or the chip of
    /// a HEAD on no branch on its commit. The refs listing's `%(HEAD)` and
    /// the status read's `# branch.head` say different HEADs for as long as
    /// one has landed and the other has not; the chips say the one record
    /// (`Standing::head`), as the sidebar's current branch and the HEAD
    /// row's pin do, whichever read brought it.
    pub(crate) fn marked_by(&self, head: &HeadState) -> Self {
        let marks = HeadMarks::of(head);
        let mut pairs: Vec<(Oid, RefLabel)> = Vec::with_capacity(self.labels.len() + 1);
        for (oid, first, count) in &self.commits {
            for label in self.run(*first, *count) {
                if label.kind == LabelKind::Head {
                    continue;
                }
                let mut label = label.clone();
                label.is_head =
                    label.kind == LabelKind::LocalBranch && marks.on_branch(label.text.as_str());
                pairs.push((*oid, label));
            }
        }
        if let Some(oid) = marks.detached_at {
            pairs.push((oid, RefLabel::detached_head()));
        }
        Self {
            marks,
            beside: self.beside.clone(),
            ..Self::from_pairs(pairs)
        }
    }

    /// Sorts loose `(commit, chip)` pairs into the run, each commit's chips
    /// in the order the row draws them ([`RefLabel::place`]). Sorted here
    /// once: the chip's one name, its unfolded card and its tooltip all list
    /// in this order.
    pub(crate) fn from_pairs(mut pairs: Vec<(Oid, RefLabel)>) -> Self {
        pairs.sort_by(|(left_oid, left), (right_oid, right)| {
            left_oid
                .cmp(right_oid)
                .then_with(|| left.place().cmp(&right.place()))
        });
        let mut commits: Vec<(Oid, u32, u32)> = Vec::new();
        let mut labels: Vec<RefLabel> = Vec::with_capacity(pairs.len());
        for (oid, label) in pairs {
            match commits.last_mut() {
                Some((last, _, count)) if *last == oid => *count += 1,
                _ => commits.push((oid, labels.len() as u32, 1)),
            }
            labels.push(label);
        }
        commits.shrink_to_fit();
        Self {
            commits,
            labels,
            marks: HeadMarks::default(),
            beside: Beside::default(),
        }
    }

    /// The chips on one commit, less what the graph does not draw
    /// (`showing`): a hidden ref's chip goes whatever row it stands on.
    pub(crate) fn labels_of(&self, oid: &Oid, showing: &Showing) -> Cow<'_, [RefLabel]> {
        let Ok(at) = self.commits.binary_search_by(|(c, _, _)| c.cmp(oid)) else {
            return Cow::Borrowed(&[]);
        };
        match self.commits.get(at) {
            Some((_, first, count)) => self.cut(oid, self.run(*first, *count), showing),
            None => Cow::Borrowed(&[]),
        }
    }

    /// Every commit carrying chips, in commit order. A commit whose chips
    /// were all cut is left out — readers take absence as "no chips".
    pub(crate) fn commits<'a>(
        &'a self,
        showing: &'a Showing,
    ) -> impl Iterator<Item = (Oid, Cow<'a, [RefLabel]>)> {
        self.commits.iter().filter_map(move |(oid, first, count)| {
            let run = self.cut(oid, self.run(*first, *count), showing);
            (!run.is_empty()).then_some((*oid, run))
        })
    }

    /// The commits the walk starts from for the ref `full` — not a remote's
    /// reading of a tag, which `--tags` does not walk either. Scans every
    /// chip (so do the two below): asked once a walk or a thing put on or
    /// off, for the one hidden ref drawn (`session::shown_hidden`).
    pub(crate) fn tips_of(&self, full: &str) -> Vec<Oid> {
        self.commits_where(|_, label| {
            (label.starts() && label.names(full)) || self.folds(label, full)
        })
    }

    /// The commits wearing a chip that names the ref `full`, this
    /// repository's or a remote's reading.
    pub(crate) fn worn_on(&self, full: &str) -> Vec<Oid> {
        self.commits_where(|_, label| label.names(full) || self.folds(label, full))
    }

    /// The commits something the walk would start from stands on that
    /// `showing` does not draw — where a walk that started from it no longer
    /// does (`RepoSession::draw_shown`).
    pub(crate) fn undrawn_tips(&self, showing: &Showing) -> Vec<Oid> {
        if showing.draws_all() {
            return Vec::new();
        }
        self.commits_where(|oid, label| {
            (label.starts() && !self.draws(oid, label, showing))
                || self
                    .folded(label)
                    .is_some_and(|remote| !draws_remote(showing, remote))
        })
    }

    /// The commits wearing a chip `which` takes.
    fn commits_where(&self, which: impl Fn(&Oid, &RefLabel) -> bool) -> Vec<Oid> {
        self.commits
            .iter()
            .filter(|(oid, first, count)| {
                self.run(*first, *count)
                    .iter()
                    .any(|label| which(oid, label))
            })
            .map(|(oid, _, _)| *oid)
            .collect()
    }

    fn run(&self, first: u32, count: u32) -> &[RefLabel] {
        self.labels
            .get(first as usize..(first + count) as usize)
            .unwrap_or_default()
    }

    /// One commit's chips less the ones not drawn: the run itself where all
    /// are, a copy where some went. A remote branch whose local went stands
    /// on its own: hiding one name does not take the other off the row.
    fn cut<'a>(&'a self, oid: &Oid, run: &'a [RefLabel], showing: &Showing) -> Cow<'a, [RefLabel]> {
        if showing.draws_all() || run.iter().all(|label| self.draws(oid, label, showing)) {
            return Cow::Borrowed(run);
        }
        let mut kept: Vec<RefLabel> = run
            .iter()
            .filter_map(|label| {
                if self.draws(oid, label, showing) {
                    return Some(label.clone());
                }
                self.folded(label)
                    .filter(|remote| draws_remote(showing, remote))
                    .map(|remote| RefLabel::remote_branch(remote.clone()))
            })
            .collect();
        kept.sort_by(|left, right| left.place().cmp(&right.place()));
        Cow::Owned(kept)
    }

    /// Whether the graph draws the chip `label` on `oid`: where the reader
    /// stands, whatever the rules say (`crate::hiding`). A worktree's chip
    /// says its folder's name alone, so of two there called alike either one
    /// drawn keeps it.
    fn draws(&self, oid: &Oid, label: &RefLabel, showing: &Showing) -> bool {
        if label.is_head {
            return true;
        }
        match label.refname() {
            Some(full) => showing.draws(&full),
            None => self
                .beside
                .trees
                .iter()
                .filter(|(at, name, _)| at == oid && *name == label.text)
                .map(|(_, _, path)| showing.draws_worktree(path))
                .reduce(|one, other| one || other)
                .unwrap_or(true),
        }
    }

    /// The remote branch the local branch's chip `label` stands for as well.
    fn folded(&self, label: &RefLabel) -> Option<&crate::Name> {
        if label.kind != LabelKind::LocalBranch {
            return None;
        }
        let folded = &self.beside.folded;
        let at = folded
            .binary_search_by(|(local, _)| local.cmp(&label.text))
            .ok()?;
        folded.get(at).map(|(_, remote)| remote)
    }

    /// Whether that remote branch is the ref `full`.
    fn folds(&self, label: &RefLabel, full: &str) -> bool {
        full.strip_prefix(crate::hiding::REMOTES)
            .is_some_and(|short| self.folded(label).is_some_and(|remote| remote == short))
    }

    /// Commits carrying chips.
    pub(crate) fn len(&self) -> usize {
        self.commits.len()
    }
}

/// Whether `showing` draws the remote branch listed as `short`.
fn draws_remote(showing: &Showing, short: &str) -> bool {
    showing.draws(&format!("{}{short}", crate::hiding::REMOTES))
}

impl crate::mem::Footprint for LabelIndex {
    fn heap_bytes(&self) -> usize {
        self.commits.capacity() * size_of::<(Oid, u32, u32)>()
            + self.labels.heap_bytes()
            + self.marks.branch.as_ref().map_or(0, String::capacity)
            + self.beside.heap_bytes()
    }
}

impl crate::mem::Footprint for Beside {
    fn heap_bytes(&self) -> usize {
        let names = self.trees.iter();
        self.folded.heap_bytes()
            + self.trees.capacity() * size_of::<(Oid, crate::Name, String)>()
            + names
                .map(|(_, name, path)| name.heap_bytes() + path.heap_bytes())
                .sum::<usize>()
    }
}

/// One row of a graph laid out again without walking
/// ([`SessionEvent::LogRelaid`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelaidRow {
    /// A commit the consumer has drawn — on screen now, or taken away by
    /// an earlier relaying — on its new lanes, wearing `labels`. All else
    /// about the row is as the consumer has it.
    Moved {
        oid: Oid,
        lanes: GraphRow,
        labels: Vec<RefLabel>,
    },
    /// A row made fresh from the readings: this window's uncommitted row,
    /// or another worktree's.
    Made(Box<LogRow>),
}

/// Display-ready row of the commit graph: where its node is drawn, and what
/// stands there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogRow {
    pub row: u32,
    pub node_lane: u16,
    pub node_color: u8,
    pub width: u16,
    pub segments: Vec<Segment>,
    pub node: RowNode,
}

impl LogRow {
    /// The commit standing on the row; `None` on uncommitted work.
    #[must_use]
    pub fn commit(&self) -> Option<&CommitNode> {
        match &self.node {
            RowNode::Commit(commit) => Some(commit),
            RowNode::Worktree(_) => None,
        }
    }

    #[must_use]
    pub fn commit_mut(&mut self) -> Option<&mut CommitNode> {
        match &mut self.node {
            RowNode::Commit(commit) => Some(commit),
            RowNode::Worktree(_) => None,
        }
    }

    /// The commit's id; `None` on uncommitted work, which names no object.
    #[must_use]
    pub fn oid(&self) -> Option<Oid> {
        self.commit().map(|commit| commit.oid)
    }
}

/// What a row of the graph stands for. Uncommitted work is a row of its own
/// kind, not a commit with a made-up id: it has no author, parents, chips or
/// remote, and is told apart from another worktree's by whose it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RowNode {
    /// A commit — a stash and the discard log's provisional commit too.
    Commit(CommitNode),
    /// A worktree's uncommitted work, drawn above the commit it stands on.
    Worktree(Whose),
}

/// Whose uncommitted work a row is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Whose {
    /// This window's own tree — the one row it can write
    /// (`session::rows::wip_row`).
    Here,
    /// Another worktree's, by what its reading said (`session::carried`).
    Other(super::Carried),
}

/// The commit a row stands for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitNode {
    pub oid: Oid,
    pub short_sha: String,
    pub author: String,
    /// The author's address, mailmapped, as the commit spells it — a locally
    /// assigned picture is looked up by its [`crate::avatar::key`].
    pub author_email: String,
    /// Whoever the message credits alongside the author, in its order.
    /// Empty on a stash.
    pub co_authors: Vec<crate::details::CoAuthor>,
    /// Author time (unix seconds); formatting is presentation.
    pub time: i64,
    pub subject: String,
    /// Everything after the subject, minus the co-author trailers — what
    /// the row's hover reads out. Empty on a stash.
    pub body: String,
    pub labels: Vec<RefLabel>,
    /// Reflog selector (`stash@{n}`) when this row is a stash; empty for
    /// ordinary commits.
    pub stash_ref: String,
    /// Whether a remote-tracking branch already reaches this commit —
    /// what every "this rewrites published history" warning reads
    /// (`session::published`). False on a stash. Carried on the row so a
    /// menu has it the moment it opens (デザイン規約 §メニュー).
    pub published: bool,
    /// The commit's parents as the walk sifted them — a stash keeps only
    /// the base it was built on (`rows::sift_batch`). Not for drawing
    /// (`segments` is): for asking about a range
    /// ([`crate::publish::range_rewrites_published`]).
    pub parents: Box<[Oid]>,
    /// A commit only the discard log's picked entry reaches — drawn for
    /// that entry, not because the repository holds it
    /// ([`super::ShownDiscard`]). Its edges draw dashed. False everywhere
    /// else.
    pub provisional: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(options: LogOptions) -> (Option<u32>, u32) {
        (options.limit, options.step)
    }

    /// One commit at the least: a step of nothing would leave the tail's
    /// press answering with the same window.
    #[test]
    fn a_step_is_a_quarter_of_the_window_it_opens_with() {
        let default = LogOptions::default();
        assert_eq!(
            parts(default),
            (Some(DEFAULT_LOG_LIMIT), DEFAULT_LOG_LIMIT / 4)
        );
        for (opened, step) in [(0, 1), (3, 1), (4, 1), (400, 100), (u32::MAX, u32::MAX / 4)] {
            assert_eq!(parts(default.opened_at(Some(opened))), (Some(opened), step));
        }
    }

    /// A reader gets the same amount on the fifth press as on the first.
    #[test]
    fn a_press_widens_the_window_by_the_step_it_opened_with() {
        let opened = LogOptions::default().opened_at(Some(400));
        let once = opened.grown().expect("a cut window grows");
        let twice = once.grown().expect("and grows again");
        assert_eq!(parts(once), (Some(500), 100));
        assert_eq!(parts(twice), (Some(600), 100));
        let widest = opened.opened_at(Some(u32::MAX));
        assert_eq!(
            widest.grown().map(|options| options.limit),
            Some(Some(u32::MAX))
        );
    }

    /// No such press is offered, but one can still arrive from a graph that
    /// finished loading mid-reach.
    #[test]
    fn a_whole_history_has_no_wider_window() {
        assert!(LogOptions::default().opened_at(None).grown().is_none());
    }
}
