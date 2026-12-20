//! What a menu's rows read and say: the facts of what it is opened on, and
//! each row's line — whether it can be pressed, decided off those facts
//! ([`super::decide`]) and the writes the menu stands under.

use super::class::{Below, Chosen, Class, Shape, Tie};
use super::decide::decide;
use super::row::Row;
use crate::Oid;
use crate::footprint::Footprint;
use crate::offers::{Leads, MovedBranch, PullRuns, RefKind, TagDeleteHeld, TreeStanding};
use crate::remote::{Owning, PushStanding};
use crate::stash::StashStanding;
use crate::worktrees::Keeper;

/// The state of what the [`Shape`] says is there: what the lines read
/// beside it, and the rows never do.
#[derive(Debug, Clone, Copy)]
pub struct State<'a> {
    /// The commit the row points at; `None` on a branch with no commits
    /// yet.
    pub commit: Option<Oid>,
    /// How the branch HEAD is on has that commit; `None` where it is not
    /// known ([`super::Subject::history`]).
    pub history: Option<History>,
    /// HEAD, the operation standing on it, and the tab's branch against its
    /// upstream.
    pub tree: &'a TreeStanding,
    /// Where the row leads besides the tree the tab stands in — a remote
    /// row through its local namesake.
    pub leads: Leads,
    /// A remote row's local namesake is there.
    pub local_listed: bool,
    /// Whose the reading the row reaches over there is
    /// (`remote::Owners::owning`, [`Why::branch_there`]): a remote row's
    /// own, a local branch's upstream. Every other kind's reads as
    /// [`Owning::Branch`], whose rows reach nothing of a remote's by it.
    pub owning: Owning,
    /// The remote branch a local one reads stands on another commit.
    pub drifted: bool,
    /// How many commits a local branch has that its upstream lacks, as of
    /// the last fetch.
    pub ahead: u32,
    /// The same of a remote row's reader ([`super::Shape::reader`]) against
    /// the row's reading.
    pub reader_ahead: u32,
    /// Another worktree has a remote row's reader out.
    pub reader_held: bool,
    /// The repository has a remote to name an upstream on.
    pub has_remote: bool,
    /// A tag's rows over there have a remote to go to.
    pub tag_remote: bool,
    /// Why a tag's deletes over there are held back.
    pub tag_held: TagDeleteHeld,
    /// What a push of the row's branch can do.
    pub push: PushStanding,
    /// The remote branch that push goes to, as the listing names it
    /// (`origin/main`); empty where it is not known, which reads every
    /// remote-tracking ref.
    pub push_to: &'a str,
    /// The worktree the row names or leads to is locked.
    pub locked: bool,
    /// Uncommitted work stands in that worktree ([`super::RowWorktree::changed`]).
    pub worktree_changed: bool,
    pub placing: Placing,
    /// Something besides the branch HEAD is on reaches its tip
    /// (`reachable::reached_without`): a drop leaves its commits reachable.
    pub tip_held_elsewhere: bool,
    /// Tracked files hold changes `--hard` takes besides the commits
    /// (`status::Counts::hard_reset_takes`).
    pub uncommitted: bool,
    /// `reset --hard` would throw away changes to a tracked file needing
    /// Git LFS where git cannot run it, its filter required, which its
    /// copy cannot take (`lfs::Press::HardReset`): core turns it down
    /// whatever commit it goes to. Off the status: a file the commit would
    /// write through the filter turns the press down as it runs
    /// (`session::RepoSession::hold_reset`).
    pub lfs_stuck: bool,
    /// How many parents the row's commit has; `None` where it is not known
    /// ([`super::Subject::parents`]).
    pub parents: Option<u32>,
    /// The row's commit's first parent is a merge — what a squash folds
    /// into, so its range holds the merge, which core turns down
    /// (`report::rewrite_across_merge`); `None` where it is not known
    /// ([`super::Subject::parent_parents`]).
    pub parent_merge: Option<bool>,
    /// That parent is a first commit: a squash into it runs the rebase
    /// `--root`; `None` where it is not known.
    pub parent_root: Option<bool>,
    /// Where a shallow clone's history stops against the row's commit: a
    /// rewrite whose range reaches under the edge has no upstream to name,
    /// which core turns down (`report::rewrite_unfetched_base`).
    pub shallow: Shallow,
    /// A merge or a rebase onto the row's commit only moves the branch
    /// forward; `None` where it is not known
    /// ([`super::Subject::fast_forward`]).
    pub fast_forward: Option<bool>,
    /// Which of a commit's two people git has a name and an email for, by
    /// its own check (`identity::Recorded::recordable`);
    /// [`crate::identity::Recordable::UNKNOWN`] where nothing is known.
    pub identity: crate::identity::Recordable,
    /// A merge into HEAD's branch makes a merge commit where it could
    /// fast-forward (`merge.ff` / `branch.<name>.mergeOptions`,
    /// `identity::MergeFf`).
    pub merge_commits: bool,
    /// Unmerged paths stand in this tree, whatever operation stands over
    /// them: git refuses to apply or pop a stash over them (`<path>: needs
    /// merge`, exit 1, the entry kept — measured on 2.55 over a stopped
    /// merge).
    pub conflicts: bool,
}

impl State<'_> {
    /// A local branch of the remote row's name is there, or out in another
    /// worktree: its own row takes it out, and `worktree add` on the remote
    /// row would mean moving it ([`Why::LocalBranchThere`],
    /// [`super::Subject::worktree_checkout`]).
    pub fn namesake_there(&self) -> bool {
        self.local_listed || self.held()
    }

    /// Another worktree has the row's branch out.
    pub fn held(&self) -> bool {
        self.leads == Leads::Holder
    }
}

/// Where a shallow clone's history stops against a row's commit, off the
/// commits the walk read it stopping under (`GraphModel.commitStand`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Shallow {
    /// Nothing the window knows of stops under it — a whole history's.
    #[default]
    Whole,
    /// The commit is where it stops: its parents were never fetched.
    Edge,
    /// Its first parent is.
    OnEdge,
}

impl Shallow {
    const ALL: [Self; 3] = [Self::Whole, Self::Edge, Self::OnEdge];

    /// The word the graph answers it in (`GraphModel.commitStand`).
    pub fn word(self) -> &'static str {
        match self {
            Self::Whole => "",
            Self::Edge => "edge",
            Self::OnEdge => "on-edge",
        }
    }

    /// The answer [`Self::word`] wrote; any other word is
    /// [`Self::Whole`].
    pub fn from_word(word: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|shallow| shallow.word() == word)
            .unwrap_or_default()
    }
}

/// How the branch HEAD is on has a row's commit, off the commits read for
/// the graph (`GraphModel.commitStand`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum History {
    /// Down HEAD's first parents with no merge on the way — git's
    /// `is_linear_history`: a rebase onto it has nothing to move
    /// (`Current branch … is up to date.`).
    Straight,
    /// In the history past a merge — one on the way down HEAD's first
    /// parents, or the commit on a merge's other side: a rebase onto it
    /// lays the branch's commits again in one line, the merges left out
    /// — with `rebase.rebaseMerges` set it lays them merges and all, and
    /// the branch stands as it was, the live row costing nothing (measured
    /// on 2.55).
    PastMerge,
    /// Not in the history.
    Off,
}

impl History {
    const ALL: [Self; 3] = [Self::Straight, Self::PastMerge, Self::Off];

    /// The word the graph answers it in (`GraphModel.commitStand`).
    pub fn word(self) -> &'static str {
        match self {
            Self::Straight => "straight",
            Self::PastMerge => "past-merge",
            Self::Off => "off",
        }
    }

    /// The answer [`Self::word`] wrote; `None` for any other word, the
    /// empty one the graph gives where it cannot say included.
    pub fn from_word(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|history| history.word() == word)
    }

    /// In the history at all.
    pub fn holds(self) -> bool {
        self != Self::Off
    }
}

/// Where a new worktree goes, as the worktree listing tells it — one answer
/// for both rows that make one (`Create worktree here…`, `worktree add`).
///
/// Only those two rows read it: they need the place before git runs. The
/// rest of what the listing tells — another worktree holding the row's
/// branch, a lock — reads as nothing while it has not arrived, and git
/// answers at the press.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Placing {
    /// The listing has not arrived: where a new one goes is not known —
    /// nowhere included.
    #[default]
    Unread,
    /// Nowhere, and why.
    Nowhere(Nowhere),
    /// In the folder beside the repository's own worktree
    /// (`worktrees::worktrees_folder`); `taken`: something stands where the
    /// row's own branch would go out, or the system keeps that folder's name
    /// (`worktrees::Disk`).
    Beside { taken: bool },
}

impl Placing {
    const ALL: [Self; 5] = [
        Self::Unread,
        Self::Nowhere(Nowhere::Bare),
        Self::Nowhere(Nowhere::Root),
        Self::Beside { taken: false },
        Self::Beside { taken: true },
    ];

    /// The word a row's lead carries it in (`NavSectionModel.leadOf`).
    pub fn word(self) -> &'static str {
        match self {
            Self::Unread => "unread",
            Self::Nowhere(Nowhere::Bare) => "bare",
            Self::Nowhere(Nowhere::Root) => "root",
            Self::Beside { taken: false } => "free",
            Self::Beside { taken: true } => "taken",
        }
    }

    /// The answer [`Self::word`] wrote; `None` for any other word.
    pub fn from_word(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|placing| placing.word() == word)
    }

    /// Why no new worktree can be made off the row: no place known yet, or
    /// none at all; `None` where one goes beside the repository's own.
    pub(super) fn none_why(self) -> Option<Why> {
        match self {
            Self::Unread => Some(Why::WorktreesUnread),
            Self::Nowhere(nowhere) => Some(Why::Nowhere(nowhere)),
            Self::Beside { .. } => None,
        }
    }
}

/// Why new worktrees have nowhere to go: the folder they go in is beside the
/// repository's own worktree, and there is none to go beside.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Nowhere {
    /// The repository is bare: it has no worktree of its own.
    Bare,
    /// The repository's own worktree is at the root of a disk — `C:/` on
    /// Windows, `/` elsewhere — with no folder above it.
    Root,
}

/// Everything a ref's or a graph row's line reads: what is there — the
/// names of what it is tied to among it — and its state. Read only inside
/// the menu: a row's line through one reading per row ([`super::decide`]),
/// and what a press sends beside it — whether the switch asks first
/// (`Subject::switch_asks`), where the pull runs ([`Self::pull_runs`]) —
/// off the same facts, which that row's reading relies on.
#[derive(Debug, Clone, Copy)]
pub struct Facts<'a> {
    pub(super) shape: Shape<'a>,
    pub(super) state: State<'a>,
}

impl Facts<'_> {
    /// What the `pull` row runs where the class has one ([`pull_runs`]).
    pub fn pull_runs(&self) -> PullRuns {
        pull_runs(&self.shape)
    }
}

/// What a menu is opened on, with everything its rows read: what is there
/// decides the class ([`Class::on`]), the rest only greys.
#[derive(Debug, Clone, Copy)]
#[expect(
    clippy::large_enum_variant,
    reason = "one per menu stand, read by reference, never in a collection; boxed it would not be Copy"
)]
pub enum On<'a> {
    /// A ref's row of the left pane, or a graph row.
    Ref(Facts<'a>),
    /// Another worktree's uncommitted row on the graph: no ref and no commit
    /// to act on. Unmerged paths stand in this tree (`conflicts_here`), and
    /// in that worktree as of its last read (`conflicts_there`).
    Carried {
        conflicts_here: bool,
        conflicts_there: bool,
    },
    /// The files chosen in the working tree pane, and whether git takes a
    /// stash of this tree at all (`stash::standing`) — a question about the
    /// tree, not the chosen files.
    Files {
        chosen: Chosen,
        stash: StashStanding,
        /// A chosen row's discard puts content back over a file needing Git
        /// LFS where git cannot run it, its filter required
        /// (`lfs::Press::DiscardUnstaged` / `DiscardStaged`): git fails to
        /// restore it and leaves it deleted (`smudge filter lfs failed`,
        /// exit 128, measured on 2.55).
        lfs_stuck: bool,
    },
    /// A step of a plan, by what stands below it.
    Step(Below),
    /// A remote's own row; `marked`: both keys already name it — a remote
    /// only one key names keeps the mark live, to finish it (デザイン規約
    /// §リモートを書き留める).
    Remote { marked: bool },
}

/// One drawn row: its kind, whether it can be pressed, and what its press
/// takes beyond its words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Line {
    pub row: Row,
    pub can: Can,
    pub warn: Option<Warn>,
}

/// What a row's press takes beyond what its words say, decided with its
/// line off the same reading ([`super::decide`]). A greyed row draws none
/// (デザイン規約 §無効 — `AppMenuItem.warning`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Warn {
    /// The drop takes commits nothing but the branch holds: the press is
    /// held, a count of presses (デザイン規約 §回数押し).
    OnlyHolder,
    /// `--hard` takes uncommitted changes of tracked files besides the
    /// commits (`uncommitted too`). Untracked files alone are not it: git
    /// leaves them.
    Uncommitted,
}

impl Warn {
    /// The word the menu's record carries it in (`AppMenuItem.warn`).
    pub fn word(self) -> &'static str {
        match self {
            Self::OnlyHolder => "only-holder",
            Self::Uncommitted => "uncommitted",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Can {
    Yes,
    /// Greyed, saying why on hover.
    No(Why),
}

/// Why a row is greyed — the one reason its tip says, picked in order where
/// several hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// The tab has not finished opening.
    Opening,
    /// The row's branch has no commits yet — for the working tree's files,
    /// the branch HEAD is on: git has no ref to start on, bring in, send,
    /// measure or stash onto (`You do not have the initial commit yet`).
    NoCommitsYet,
    /// An operation stands: one at a time, so whatever would start or
    /// rewrite history waits until it is finished or put down — `switch
    /// --create` is a move (デザイン規約 §進行中の操作から出る), and `Create
    /// tag here…` answers as `Create branch here…` does (user decision — ask
    /// before changing; git itself tags mid-operation). The way out is the
    /// exit card's `--continue` / `--abort`. Mid-merge a soft reset refuses,
    /// `--mixed` / `--hard` would abandon the merge silently (`MERGE_HEAD`
    /// goes with the reset), and `squash` / `drop` are turned down before
    /// anything is stashed (`session::build`'s `carry_across`) — measured on
    /// 2.55. Mid-rebase git refuses no `merge`: it writes the merge on the
    /// detached HEAD.
    StoppedOperation,
    /// HEAD is on a branch with no commits yet
    /// ([`TreeStanding::head_unborn`]): nothing on it to undo a commit on,
    /// to rebase or to rewrite. `cherry-pick`, `merge` and `reset` stay
    /// live — they take the branch to a commit, `merge` as a fast-forward:
    /// under `merge.ff=false` git refuses one into an empty head (`Non-
    /// fast-forward commit does not make sense into an empty head`).
    HeadUnborn,
    /// The commit is not in the history of the branch HEAD is on: a rewrite
    /// takes only the branch's own commits, and refuses before git runs
    /// (`report::rewrite_off_branch`).
    OffBranch,
    /// The row stands on HEAD's commit: git brings nothing in (`Already up
    /// to date.` / `Current branch … is up to date.`), and a cherry-pick of
    /// it comes out empty, which the press walks past (`integrate::pick`).
    SameCommit,
    /// The row's commit is in the history of the branch HEAD is on, behind
    /// its tip: a merge brings nothing in (`Already up to date.`), and a
    /// rebase onto it has nothing to move where the branch runs down to it
    /// straight ([`History::Straight`]). Past a merge a rebase lays the
    /// branch again, and a cherry-pick is no part of it: git makes the
    /// commit again where the branch undid it since, stops on a conflict
    /// where its lines were written over since, and comes out empty only
    /// where nothing touched them (measured on 2.55). Said where the commits
    /// read for the graph tell ([`State::history`]); elsewhere git answers at
    /// the press.
    InHistory,
    /// The row stands on HEAD's commit, where the branch the tab is on
    /// already is: the RESET card takes it nowhere. `--mixed` and `--hard`
    /// would still unstage or discard what is not committed — no move of the
    /// branch, which is all the card is for.
    AlreadyThere,
    /// The branch the tab is on: git deletes no branch HEAD names, nor takes
    /// one out in a second worktree.
    OnThisBranch,
    /// Another worktree has the branch out, locked or not: git refuses to
    /// delete it (`cannot delete branch … used by worktree at …`), to take
    /// it out again (`is already used by worktree at`) and to fetch into it.
    /// The `Open` row leads to that worktree.
    CheckedOutElsewhere,
    /// A rebase or bisect stopped in this tree keeps the branch
    /// ([`MovedBranch::Kept`]): the tree is detached, and git still counts
    /// the branch as out here — it deletes it no more than another
    /// worktree's (`cannot delete branch … used by worktree at …`), nor
    /// takes it out in a second worktree. The word says which operation
    /// (`rebasing` / `bisecting`), since the tip names it.
    KeptBy(Keeper),
    /// A local branch of the remote row's name is there: its own row takes
    /// it out — making the worktree off the remote would mean moving the
    /// local one.
    LocalBranchThere,
    /// A remote row's reading no remote fetches into — its remote gone from
    /// the configuration (`remote::Owning::Nobody`): the delete over there
    /// has no remote to go to (`'gone' does not appear to be a git
    /// repository`), nor the rename by the gesture. The move and `worktree
    /// add` stand: they make the branch at the commit the row shows, and git,
    /// setting up no tracking on such a reading, leaves it with no upstream,
    /// which the page says (`branch::Tracking::Refused`) — the reason in
    /// these words.
    Unowned,
    /// A remote row's reading two or more remotes fetch into
    /// (`remote::Owning::Shared`): the delete over there greys as for
    /// [`Self::Unowned`] — no one remote is the one it would go to —, and git
    /// sets up no tracking on it either (ambiguous). Said apart from it:
    /// "none fetches it" is untrue here. The delete greys though git takes
    /// `git push <remote> --delete` to either remote named: a reading two
    /// remotes fetch into is no shape kept in working order, and the row need
    /// not reach it (user decision — ask before changing).
    Shared,
    /// A remote row's reading its one remote fetches from a ref that is no
    /// branch (`+refs/pull/*/head:refs/remotes/prs/*`, `remote::Owning::Ref`):
    /// there is no branch over there to delete. git tracks it, so `switch`
    /// and `worktree add` stand, on the branch git names for it
    /// (`remote::Owners::local_of`).
    Branchless,
    /// The worktree listing has not arrived yet: where a new worktree goes
    /// is not known ([`Placing::Unread`]).
    WorktreesUnread,
    /// New worktrees have nowhere to go, and why ([`Placing::Nowhere`]).
    Nowhere(Nowhere),
    /// Something stands where the new worktree would go, or the system keeps
    /// that folder's name ([`Placing::Beside`]).
    PlaceTaken,
    /// The tab's branch and its upstream have both moved: merging and
    /// rebasing are the reader's to choose between, and git's settings do
    /// not get to choose for them (user decision — ask before changing).
    /// The tip says where to choose (`Words.pullDiverged`: the remote branch
    /// row's `rebase <current> onto it`, or `merge`); the same reason pins
    /// the pull to `--ff-only` (`remote::pull`). Told by the tree's standing
    /// ([`TreeStanding::diverged`]).
    Diverged,
    /// The branch has commits its upstream lacks, so no fast-forward reaches
    /// it — git would answer `[rejected] (non-fast-forward)` — and a press
    /// must not move a branch somewhere unexpected (user decision — ask
    /// before changing). Only a pull from the branch itself can take them
    /// in: switch to it and use its row (a diverged one there says where
    /// next). Its tip says what cannot happen, then why, naming the upstream
    /// (user decision — ask before changing; `Words.pullOwnCommits`).
    OwnCommits,
    /// The remote branch the local one reads stands on another commit: the
    /// delete over there would take commits this row does not show.
    ReadingDrifted,
    /// No remote to go to.
    NoRemote,
    /// The remote reached has the tag on another commit.
    TagDrifted,
    /// Several remotes carry the tag, and none is named.
    TagUnnamed,
    /// `git worktree lock`: git refuses until it is unlocked.
    Locked,
    /// The tab shows that worktree: git runs inside the folder it would be
    /// deleting, and on Windows stops part-way through it.
    ShownHere,
    /// The remote has every commit of it — the row stands greyed saying so
    /// (user decision — ask before changing).
    NothingToSend,
    /// The push resolves to this repository.
    StaysHere,
    /// Unmerged paths stand in this tree: git applies nothing over an
    /// unmerged index, and stashes nothing — one unmerged path anywhere and
    /// it refuses the whole command, named paths or not (`needs merge`).
    ConflictsHere,
    /// The other worktree holds unmerged paths: which of their sides to
    /// bring is not decided.
    ConflictsThere,
    /// Every step below is a `drop`: a fold would land in none — git stops
    /// on such a todo (`cannot 'squash' without a previous commit`).
    NothingToFoldInto,
    /// A merge stands between the row's commit and HEAD ([`History::PastMerge`]):
    /// a rewrite there would lay the merge's sides in one line, so core
    /// turns it down before anything runs (`report::rewrite_across_merge`).
    PastMerge,
    /// The commit under the row's is a merge: a squash folds into it, which
    /// takes the merge into its range — core turns it down as one past a
    /// merge (`report::rewrite_across_merge`), said apart from [`Self::PastMerge`]
    /// since no merge stands above the row.
    IntoMerge,
    /// The row's commit is a merge: git picks or reverts one only told which
    /// side is the mainline (`-m`), which no row asks — `is a merge but no
    /// -m option was given`, exit 128 (measured on 2.55) —, and a rewrite of
    /// it takes the merge into its range, which core turns down
    /// (`report::rewrite_across_merge`).
    MergeCommit,
    /// The rewrite's range reaches under where a shallow clone's history
    /// stops ([`Shallow`]): no upstream can be named for it, and `--root`
    /// would cut the branch off the history never fetched — core turns it
    /// down before anything runs (`report::rewrite_unfetched_base`).
    UnfetchedBase,
    /// The row's commit has no parent: a squash folds a commit into the one
    /// under it, and core turns it down before anything runs
    /// (`report::fold_first_commit`).
    FirstCommit,
    /// The row's commit is the branch's only one: dropping it leaves the
    /// branch nothing, which no rewrite makes.
    OnlyCommit,
    /// The worktree holds uncommitted work: git keeps it
    /// ([`super::RowWorktree::changed`]).
    WorktreeChanged,
    /// The press puts a file needing Git LFS where git cannot run it, its
    /// filter required, through the filter (`lfs::runs_on`), and git fails
    /// on it: a chosen row's discard ([`On::Files`]'s `lfs_stuck`), `--hard`
    /// ([`State::lfs_stuck`]), a stash of the tree
    /// ([`StashStanding::LfsStuck`]).
    LfsStuck,
    /// git has no name or email to record the commit the press makes —
    /// `unable to auto-detect email address`, exit 128 (measured on 2.55).
    /// A fast-forward makes none and goes through.
    NoIdentity,
    /// Both keys name the remote already: the mark is there.
    AlreadyOrigin,
    /// The branch listing has not caught up with the row, so where its push
    /// goes and what it would send are not known: the listing still marks
    /// it as the branch HEAD is on while the tree reads another, or does
    /// not name it yet (`RefsSnapshot::branch_push`, closed). The menu
    /// stands again as the listing moves.
    Unread,
    /// A write the menu stands under may change what the row reads or acts
    /// on ([`super::decide`]): it waits for that write to settle, and the
    /// menu stands again then. Said after the row's own reasons — a row its
    /// own facts grey says those.
    Running,
}

impl Why {
    /// Why a reading has no branch over there — to delete from its remote
    /// row or from the local branch that reads it, or to rename by the
    /// gesture (`NavSectionModel.branch_there_why`) —, by whose it is; none
    /// where its one remote fetches it from a branch. The
    /// notice a branch made off it and left with no upstream raises says the
    /// same word for the same owner (`RepoPage.tellNotTracking`).
    pub fn branch_there(owning: Owning) -> Option<Self> {
        match owning {
            Owning::Nobody => Some(Self::Unowned),
            Owning::Shared => Some(Self::Shared),
            Owning::Ref => Some(Self::Branchless),
            Owning::Branch => None,
        }
    }

    /// The word the menu's record carries it in. The QML says each in one
    /// sentence (`Words.menuWhy`): a word with none would grey its row
    /// saying nothing of why, so `cargo xtask structure` holds the two
    /// lists equal (`structure::menu_words`).
    pub fn word(self) -> &'static str {
        match self {
            Self::Opening => "opening",
            Self::NoCommitsYet => "no-commits",
            Self::StoppedOperation => "standing",
            Self::HeadUnborn => "head-unborn",
            Self::OffBranch => "off-branch",
            Self::SameCommit => "same-commit",
            Self::InHistory => "in-history",
            Self::AlreadyThere => "already-there",
            Self::OnThisBranch => "current",
            Self::CheckedOutElsewhere => "held",
            Self::KeptBy(Keeper::Rebase) => "rebasing",
            Self::KeptBy(Keeper::Bisect) => "bisecting",
            Self::LocalBranchThere => "local",
            Self::Unowned => "unowned",
            Self::Shared => "shared",
            Self::Branchless => "branchless",
            Self::WorktreesUnread => "worktrees-unread",
            Self::Nowhere(Nowhere::Bare) => "bare",
            Self::Nowhere(Nowhere::Root) => "root",
            Self::PlaceTaken => "taken",
            Self::Diverged => "diverged",
            Self::OwnCommits => "own",
            Self::ReadingDrifted => "drifted",
            Self::NoRemote => "no-remote",
            Self::TagDrifted => "tag-drifted",
            Self::TagUnnamed => "tag-unnamed",
            Self::Locked => "locked",
            Self::ShownHere => "here",
            Self::NothingToSend => "clean",
            Self::StaysHere => "stays-here",
            Self::ConflictsHere => "conflicts-here",
            Self::ConflictsThere => "conflicts-there",
            Self::NothingToFoldInto => "no-fold",
            Self::PastMerge => "past-merge",
            Self::IntoMerge => "into-merge",
            Self::MergeCommit => "merge-commit",
            Self::UnfetchedBase => "unfetched-base",
            Self::FirstCommit => "first-commit",
            Self::OnlyCommit => "only-commit",
            Self::NoIdentity => "no-identity",
            Self::LfsStuck => "lfs-stuck",
            Self::WorktreeChanged => "worktree-changed",
            Self::AlreadyOrigin => "already-origin",
            Self::Unread => "unread",
            Self::Running => "running",
        }
    }
}

/// The menu opened on `on`: every row its class has, in drawing order, each
/// with whether it can be pressed. `None` where it offers nothing. Until the
/// tab has finished opening (`open`), every row greys under one reason
/// ([`Why::Opening`]). `under` is what the writes the menu stands under may
/// change, together: a row their footprint meets waits for them
/// ([`Why::Running`]), after its own reasons.
pub fn lines(open: bool, on: &On<'_>, under: &Footprint) -> Option<Vec<Line>> {
    let class = Class::on(on)?;
    Some(
        class
            .rows()
            .into_iter()
            .map(|row| {
                let decision = decide(row, on);
                Line {
                    row,
                    can: if !open {
                        Can::No(Why::Opening)
                    } else {
                        match decision.can {
                            Can::Yes if under.meets(&decision.relies) => Can::No(Why::Running),
                            can => can,
                        }
                    },
                    warn: decision.warn,
                }
            })
            .collect(),
    )
}

/// Why git takes no stash of the tree, in the menus' reasons: what the
/// file rows' `stash` says, and the toolbar's button with it (one cause,
/// one sentence); `None` where git takes one.
pub fn stash_why(stash: StashStanding) -> Option<Why> {
    match stash {
        StashStanding::Unborn => Some(Why::NoCommitsYet),
        StashStanding::Conflicts => Some(Why::ConflictsHere),
        StashStanding::LfsStuck => Some(Why::LfsStuck),
        StashStanding::Clean | StashStanding::Ready => None,
    }
}

/// What the `pull` row runs where the class has one: `git pull` where the
/// branch it moves is HEAD's, else that branch fast-forwarded to its
/// upstream. A branch row moves its own; a remote row its reader — the
/// branch its line names —, else the tab's branch where it is the tab's
/// upstream.
pub fn pull_runs(shape: &Shape<'_>) -> PullRuns {
    let here = match shape.kind {
        Some(RefKind::Remote) if !shape.reader.is_empty() => {
            matches!(shape.moved, Some(MovedBranch::Head(name)) if name == shape.reader)
        }
        Some(RefKind::Remote) => shape.compared(),
        _ => shape.tie() == Tie::Head,
    };
    if here {
        PullRuns::Here
    } else {
        PullRuns::Aside
    }
}
