//! The subject a ref's or a graph row's menu is handed (`GitFacts.menuOn`):
//! the row it opens on, parted into what is there and its state.

use super::class::{Seen, Shape, UpstreamName, UpstreamShape, WorktreeShape};
use super::line::{Facts, History, Placing, Shallow, State};
use crate::Oid;
use crate::identity::Recordable;
use crate::offers::{
    FarSide, Leads, MovedBranch, RefKind, TagDeleteHeld, Tracks, TreeStanding, WorktreeCheckout,
};
use crate::remote::{Owning, PushStanding};

/// What a menu is handed about the row it opens on: which row it is, the
/// tree, where the row leads, what its card reads over there, where a new
/// worktree would go, and what a push of its branch can do.
#[derive(Debug, Clone)]
pub struct Subject<'a> {
    pub seen: Seen,
    /// The ref the row names; `None` on a graph row that names none.
    pub kind: Option<RefKind>,
    pub name: &'a str,
    /// The commit the row points at; `None` on a branch with no commits
    /// yet.
    pub commit: Option<Oid>,
    /// How the branch HEAD is on has that commit — whether HEAD's commit
    /// reaches it, and down a straight line or past a merge —, off the rows
    /// the graph has drawn (`GraphModel.historyOf`), whichever row asks;
    /// `None` where the window cannot say, which git answers at the press.
    pub history: Option<History>,
    pub open: bool,
    pub tree: &'a TreeStanding,
    pub leads: Leads,
    /// What the row's card reads over there.
    pub far: FarSide,
    /// A remote row's local namesake is there.
    pub local_listed: bool,
    /// Whose the reading the row reaches over there is
    /// (`remote::Owners::owning`): a remote row's own, a local branch's
    /// upstream; read on those two kinds alone.
    pub owning: Owning,
    pub worktree: Option<RowWorktree>,
    pub placing: Placing,
    pub push: PushStanding,
    /// The local branch the row lands on: a branch row's own, a remote row's
    /// of its name, a worktree row's out there; empty for none.
    pub local: &'a str,
    /// A remote row's reader: the local branch whose upstream it is, the one
    /// its line names. `None` where no branch reads it, and on any other row.
    pub reader: Option<Reader<'a>>,
    /// The upstream the row's card names; `None` for none.
    pub upstream: Option<UpstreamName<'a>>,
    /// The remote branch a push of the row's branch goes to, as the listing
    /// names it (`origin/main`); empty where it is not known.
    pub push_to: &'a str,
    /// Something besides the branch HEAD is on reaches its tip
    /// (`WorktreeModel.headReachedElsewhere`).
    pub tip_held_elsewhere: bool,
    /// Tracked files hold changes `--hard` takes besides the commits
    /// (`WorktreeModel.hardResetTakes`).
    pub uncommitted: bool,
    /// `reset --hard` would throw away changes to a file needing Git LFS
    /// where git cannot run it, which its copy cannot take
    /// (`WorktreeModel.hardResetNotCopied`, [`State::lfs_stuck`]).
    pub lfs_stuck: bool,
    /// How many parents the row's commit has, off the rows the graph has
    /// drawn (`GraphModel.parentCount`); `None` where the window cannot say.
    pub parents: Option<u32>,
    /// How many parents the row's commit's first parent has, off the rows
    /// the graph has drawn (`GraphModel.firstParentParents`); `None` where
    /// the window cannot say.
    pub parent_parents: Option<u32>,
    /// Where a shallow clone's history stops against the row's commit,
    /// off the walk's reading of it (`GraphModel.shallowAt`).
    pub shallow: Shallow,
    /// The row's commit has HEAD's in its history, so a merge or a rebase
    /// onto it only moves the branch forward — off the drawn rows
    /// (`GraphModel.fastForwards`); `None` where the window cannot say, and
    /// where it is not asked: a row reads it only where git lacks a person
    /// its press needs (`Reading::no_identity_unless_forward`).
    pub fast_forward: Option<bool>,
    /// Which of a commit's two people git has a name and an email for, as
    /// the tab last read it — [`Recordable::UNKNOWN`] before the read lands
    /// and after it failed (`RepoTab.authorMissing` / `committerMissing`).
    pub identity: Recordable,
    /// A merge into the branch HEAD is on makes a merge commit where it
    /// could fast-forward (`identity::MergeFf::never_onto`,
    /// `RepoTab.mergeMakesCommit`).
    pub merge_commits: bool,
    /// Unmerged paths stand in this tree (`WorktreeModel.conflictCount`),
    /// whatever operation stands ([`State::conflicts`]).
    pub conflicts: bool,
}

impl Subject<'_> {
    /// Whether `switch` asks first: an operation or unmerged files to clear —
    /// the `!` in the row's mark seat —, read off the answer the press itself
    /// reads ([`TreeStanding::moves_blocked`]). A row leading to another
    /// worktree asks nothing and wears no mark: the press opens that worktree
    /// (デザイン規約 §進行中の操作から出る).
    pub fn switch_asks(&self) -> bool {
        self.leads == Leads::Nowhere && self.tree.moves_blocked
    }

    /// How `worktree add` takes the row's branch out: a local branch as it
    /// is, a remote one by a local one of its name made at the row's commit
    /// and set to track the reading after, as `switch` makes one. `None` on
    /// a remote row whose local branch is there or out — that branch's own
    /// row takes it out, and the row greys for it
    /// ([`State::namesake_there`]) —, on a row with no branch, and in a tab
    /// not open yet.
    pub fn worktree_checkout(&self) -> Option<WorktreeCheckout> {
        match self.kind {
            Some(RefKind::Branch) => Some(WorktreeCheckout::Branch),
            Some(RefKind::Remote) if !Facts::of_subject(self).state.namesake_there() => {
                Some(WorktreeCheckout::Track)
            }
            _ => None,
        }
        .filter(|_| self.open)
    }
}

/// The local branch measured against a remote row's reading — of several,
/// the one the row carries the counts of and its line names
/// (`session::BranchItem::tracked_by`) —, which the row's `pull` moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reader<'a> {
    pub branch: &'a str,
    /// How many commits it has that the reading lacks, as of the last fetch.
    pub ahead: u32,
    /// Another worktree has it out.
    pub held: bool,
}

/// What the worktree a menu was raised on has out now, as the worktree
/// listing reads it ([`worktree_left`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorktreeOut<'a> {
    /// Gone from the listing.
    Gone,
    /// On no branch.
    Detached,
    /// On the branch of this name, with commits or none yet.
    Branch(&'a str),
}

/// Whether the worktree a WORKTREES row raised a menu on no longer has the
/// branch the menu stands on (`branch`) out: gone from the listing, on no
/// branch, or on a branch of another name. The menu was raised on the
/// worktree, so its branch's rows no longer act on what was clicked, and
/// only the rows on the worktree itself stay ([`super::Row::on_worktree`];
/// `RefRowMenu.standOn`).
///
/// A rename outside reaches the two listings one at a time, and a name read
/// on one alone is a rename half read or a switch to a new branch — nothing
/// tells them apart until the other lands. Either leaves the branch: the
/// rows grey until both listings name the menu's branch again (the menu
/// follows a rename on the branches' — `RefRowMenu.standAgain`), so a
/// press meant for the branch the menu went up on never lands on another.
pub fn worktree_left(branch: &str, out: WorktreeOut<'_>) -> bool {
    !matches!(out, WorktreeOut::Branch(name) if name == branch)
}

/// The worktree a row's WORKTREE card stands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RowWorktree {
    /// The repository's own.
    pub main: bool,
    /// The tab shows it.
    pub here: bool,
    pub locked: bool,
    /// Uncommitted work stands in it, as its last reading found it, its row
    /// drawn or hidden (`RepoSession::carries_work`): git keeps a worktree
    /// that holds any (`contains modified or untracked files`, exit 128,
    /// measured on 2.55).
    pub changed: bool,
}

impl<'a> Facts<'a> {
    /// The facts of `row`: what is there off the row, the tree and what the
    /// far side's listing holds; everything else its state.
    pub fn of_subject(row: &Subject<'a>) -> Self {
        let far = row
            .kind
            .map_or(FarSide::Unread, |kind| row.far.clone().on(kind));
        let (branch, tag) = match &far {
            FarSide::Branch(branch) => (Some(*branch), None),
            FarSide::Tag(tag) => (None, Some(tag)),
            FarSide::Unread => (None, None),
        };
        let tree = row.tree;
        // The branch HEAD is on has its upstream as the tree reads it — the
        // far end of the window's ↑↓, which the remote branch's row reads
        // too (`Shape::compared`); another branch, as the listing says.
        // Where that upstream stands is the listing's where it has a row
        // for it. Where it has none — not read yet, or fetched outside the
        // remote branches, which it never holds —, git's own count on the
        // tree says whether the ref is there; a branch with no commit yet
        // is counted against nothing, and has no row of the listing either.
        let heads_own = row.kind == Some(RefKind::Branch)
            && matches!(tree.moved(), Some(MovedBranch::Head(name)) if name == row.name);
        let upstream = branch.and_then(|branch| {
            let listed = UpstreamShape::listed(branch.tracks);
            if !heads_own {
                return listed;
            }
            if tree.upstream.is_empty() {
                return None;
            }
            match listed {
                Some(UpstreamShape::Read | UpstreamShape::Here) => listed,
                _ if tree.upstream_counted || tree.head_unborn() => Some(UpstreamShape::Counted),
                _ => Some(UpstreamShape::Gone),
            }
        });
        // HEAD's branch is named by the tree where its card names nothing:
        // git counts it against that upstream before any listing has it.
        let name = row.upstream.or_else(|| {
            (heads_own && !tree.upstream.is_empty()).then(|| {
                if tree.upstream_here {
                    UpstreamName::Here(&tree.upstream)
                } else {
                    UpstreamName::Remote(&tree.upstream)
                }
            })
        });
        // A remote row reads no far side of its own: the local branch its
        // line names is measured against it.
        let reader = row.reader.filter(|_| row.kind == Some(RefKind::Remote));
        Self {
            shape: Shape {
                seen: row.seen,
                kind: row.kind,
                name: row.name,
                moved: tree.moved(),
                local: row.local,
                reader: reader.map_or("", |reader| reader.branch),
                tab_upstream: &tree.upstream,
                upstream,
                upstream_name: name,
                tag_sides: tag.and_then(|tag| tag.sides),
                worktree: row.worktree.map(|worktree| WorktreeShape {
                    main: worktree.main,
                    here: worktree.here,
                }),
            },
            state: State {
                commit: row.commit,
                history: row.history,
                tree,
                held: row.leads == Leads::Holder,
                local_listed: row.local_listed,
                owning: match row.kind {
                    Some(RefKind::Remote | RefKind::Branch) => row.owning,
                    _ => Owning::Branch,
                },
                drifted: branch.is_some_and(|branch| branch.tracks == Tracks::Drifted),
                ahead: branch.map_or(0, |branch| branch.ahead),
                reader_ahead: reader.map_or(0, |reader| reader.ahead),
                reader_held: reader.is_some_and(|reader| reader.held),
                has_remote: branch.is_some_and(|branch| branch.has_remote),
                tag_remote: tag.is_some_and(|tag| tag.has_remote()),
                tag_held: tag.map_or(TagDeleteHeld::No, |tag| tag.held_back),
                push: row.push,
                push_to: row.push_to,
                locked: row.worktree.is_some_and(|worktree| worktree.locked),
                worktree_changed: row.worktree.is_some_and(|worktree| worktree.changed),
                placing: row.placing,
                tip_held_elsewhere: row.tip_held_elsewhere,
                uncommitted: row.uncommitted,
                lfs_stuck: row.lfs_stuck,
                parents: row.parents,
                parent_merge: row.parent_parents.map(|parents| parents > 1),
                parent_root: row.parent_parents.map(|parents| parents == 0),
                shallow: row.shallow,
                fast_forward: row.fast_forward,
                identity: row.identity,
                merge_commits: row.merge_commits,
                conflicts: row.conflicts,
            },
        }
    }
}
