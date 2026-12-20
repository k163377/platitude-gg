//! What one write is, as the queue was asked for it: the id that follows
//! it from acceptance to the end of the reads it invalidated, which kind
//! of write it is, and which lane serves it.
//!
//! **One id from the press to the last publish.** The queue hands the id
//! back when it accepts the request (`RepoSession::submit`; none where it accepts none — an id nobody will answer is
//! worse than a refusal), and everything said about that write carries
//! it: its start, a stop, `SessionEvent::WriteFinished`,
//! `SessionEvent::WriteSettled`, and every git command spawned under it
//! (`SessionEvent::CommandStarted::operation`). A consumer waiting on its
//! own write matches the id, never the order or the kind: two stash
//! operations answer under the same label (`session_integration::operations`
//! tells an apply and a pop of the same entry apart by id).
//!
//! The graph's and the details' generations and `head_seq` order other
//! things (unasked reads move them) and are not this id.

use std::sync::atomic::{AtomicU64, Ordering};

/// Process-wide, not per session: a feed outlives the session that
/// filled it, and a count restarting at 1 would let the next session's
/// write answer a closed session's id.
static NEXT_OPERATION: AtomicU64 = AtomicU64::new(1);

/// Names one write from the moment the queue accepted it.
///
/// Compared by equality and nothing else: a reader asks for its own
/// answer by this id, and whatever answered in between is somebody
/// else's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OperationId(u64);

impl OperationId {
    /// The next id, taken at acceptance. Always positive, so an integer
    /// bridge can use zero for "nothing was accepted".
    pub(crate) fn next() -> Self {
        Self(NEXT_OPERATION.fetch_add(1, Ordering::Relaxed))
    }

    /// The number itself, for an integer bridge.
    #[must_use]
    pub fn as_u64(self) -> u64 {
        self.0
    }

    /// The id an integer bridge spelled as [`Self::as_u64`].
    pub(crate) fn of(id: u64) -> Self {
        Self(id)
    }
}

/// Which write it is.
///
/// One type, not a label read as a string, for the queue's lane, the
/// poll's gate under a replay and the application's classification: the
/// matches are exhaustive, so a new kind has to be placed in each.
///
/// As coarse as the application reads them ([`Self::label`]); which press
/// an answer belongs to is the id's to say. The two compound deletes are
/// their own kinds because their lane cannot be read off their label.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OperationKind {
    Stage,
    Unstage,
    Discard,
    Commit,
    Checkout,
    Reset,
    Stash,
    Branch,
    Tag,
    Push,
    Fetch,
    /// `git pull`: one command that reaches the network and then moves
    /// this worktree's own branch, so it is supervised as a remote write and
    /// ordered as a local one. HEAD off the branch pressed on as git is to
    /// run, it runs as [`Self::FastForward`]'s command and stays this kind
    /// (`SessionEvent::WriteAside` says so).
    Pull,
    /// The pull of a branch this worktree is not on
    /// (`remote::fast_forward`): a fetch straight into the branch. Answers
    /// as a pull; apart from [`Self::Pull`] because it replays nothing and
    /// lands on no tip of this worktree's.
    FastForward,
    Remote,
    Merge,
    Rebase,
    Squash,
    Drop,
    Reword,
    CherryPick,
    Revert,
    Resolve,
    Mergetool,
    Config,
    /// `git worktree add` / `remove` / `move`: another worktree made, taken
    /// off the disk, or its folder renamed.
    Worktree,
    /// Something the discard log lists, brought back (`discards::restore`):
    /// a branch, a tag, a stash entry, a worktree, or thrown-away work
    /// put back into its worktree.
    Restore,
    /// A branch deleted here and on its remote as one write: answers as
    /// a branch write, runs on the remote lane (the second half is a push).
    DeleteBranchEverywhere,
    /// The same pair for a tag.
    DeleteTagEverywhere,
    /// A fetch nobody asked for: the interval's, or the one behind a
    /// refused push (`RepoSession::catch_up_after`).
    AutoFetch,
    /// The one an opening fires (`RepoSession::fetch_on_open`), nobody's
    /// either: read everywhere as [`Self::AutoFetch`] is, under a label of
    /// its own.
    OpenFetch,
}

impl OperationKind {
    /// The word the write answers under: what the application classifies
    /// the answer by and the log names the write with. Coarser than the
    /// kind where the application reads two kinds alike.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Stage => "stage",
            Self::Unstage => "unstage",
            Self::Discard => "discard",
            Self::Commit => "commit",
            Self::Checkout => "checkout",
            Self::Reset => "reset",
            Self::Stash => "stash",
            Self::Branch | Self::DeleteBranchEverywhere => "branch",
            Self::Tag | Self::DeleteTagEverywhere => "tag",
            Self::Push => "push",
            Self::Fetch => "fetch",
            Self::Pull | Self::FastForward => "pull",
            Self::Remote => "remote",
            Self::Merge => "merge",
            Self::Rebase => "rebase",
            Self::Squash => "squash",
            Self::Drop => "drop",
            Self::Reword => "reword",
            Self::CherryPick => "cherry-pick",
            Self::Revert => "revert",
            Self::Resolve => "resolve",
            Self::Mergetool => "mergetool",
            Self::Config => "config",
            Self::Worktree => "worktree",
            Self::Restore => "restore",
            Self::AutoFetch => "auto-fetch",
            Self::OpenFetch => "open-fetch",
        }
    }

    /// Whether a person asked for a write of this kind, rather than the
    /// application firing a fetch on its own. Read off the lane
    /// ([`Lane::asked`]) so the two cannot disagree.
    #[must_use]
    pub fn asked_for(self) -> bool {
        self.lane().asked()
    }

    /// Which lane serves a write of this kind.
    ///
    /// **The one place the sets are written**: the budget, the token and
    /// the executor all follow from it (`session::write`). Exhaustive on
    /// purpose: a kind that reaches the network in *any* half goes on the
    /// remote lane, and the local lane — waited out, uncancellable,
    /// holding the quit gate — is no default to fall into unnamed.
    #[must_use]
    pub fn lane(self) -> Lane {
        match self {
            Self::Push
            | Self::Fetch
            | Self::Pull
            | Self::FastForward
            | Self::DeleteBranchEverywhere
            | Self::DeleteTagEverywhere => Lane::Remote,
            Self::AutoFetch | Self::OpenFetch => Lane::UnaskedFetch,
            Self::Stage
            | Self::Unstage
            | Self::Discard
            | Self::Commit
            | Self::Checkout
            | Self::Reset
            | Self::Stash
            | Self::Branch
            | Self::Tag
            | Self::Remote
            | Self::Merge
            | Self::Rebase
            | Self::Squash
            | Self::Drop
            | Self::Reword
            | Self::CherryPick
            | Self::Revert
            | Self::Resolve
            | Self::Mergetool
            | Self::Config
            | Self::Worktree
            | Self::Restore => Lane::Local,
        }
    }

    /// Whether a write of this kind changes what this worktree holds (its
    /// index, its own refs, a standing operation), so the worktree's
    /// order serves it in turn (`session::write_order`).
    ///
    /// **Not read off [`Self::lane`]**, which says how a write is
    /// supervised: the two pulls and the composite deletes are paced by the
    /// network but move a ref here, so they stay behind a rename accepted
    /// before them (read off the lane, a new session's delete overtakes an
    /// old session's accepted rename: `fatal: no branch named`). `false`
    /// only for a push and the three fetches, whose effect is at the other
    /// end and on the remote-tracking refs — ordering them would hold a
    /// commit behind a round trip for nothing. A push that writes this
    /// repository's configuration too takes its turn all the same, by the
    /// write rather than the kind (`Planned::writing_here`). Exhaustive for
    /// the lane's reason.
    #[must_use]
    pub fn writes_here(self) -> bool {
        match self {
            Self::Push | Self::Fetch | Self::AutoFetch | Self::OpenFetch => false,
            Self::Pull
            | Self::FastForward
            | Self::DeleteBranchEverywhere
            | Self::DeleteTagEverywhere
            | Self::Stage
            | Self::Unstage
            | Self::Discard
            | Self::Commit
            | Self::Checkout
            | Self::Reset
            | Self::Stash
            | Self::Branch
            | Self::Tag
            | Self::Remote
            | Self::Merge
            | Self::Rebase
            | Self::Squash
            | Self::Drop
            | Self::Reword
            | Self::CherryPick
            | Self::Revert
            | Self::Resolve
            | Self::Mergetool
            | Self::Config
            | Self::Worktree
            | Self::Restore => true,
        }
    }

    /// Whether a write of this kind replays history a commit at a time:
    /// it pays per commit (ci/baseline/code-costs-windows-x64.md), and git
    /// leaves a standing operation on disk while it runs. So the poll is
    /// let through under these to count the steps
    /// (`RepoSession::refresh_poll`), and the screen holds its write doors
    /// down while one is out. The three one-commit edits are in because
    /// each is a rebase (`sequencer::plan_edit` + `run_plan`); a pull is
    /// not, since it fast-forwards only (`remote::pull`).
    ///
    /// **The one place the set is written**, as with [`Self::lane`].
    #[must_use]
    pub fn replays_history(self) -> bool {
        matches!(
            self,
            Self::Merge
                | Self::Rebase
                | Self::Squash
                | Self::Drop
                | Self::Reword
                | Self::CherryPick
                | Self::Revert
                | Self::Resolve
        )
    }

    /// Whether the queue starts a write of this kind straight behind the
    /// write in front of it, with the reads that one invalidated still
    /// unmade — they are made once behind both (`session::write`).
    ///
    /// The queue makes its reads between writes, never under one, so what
    /// the write in front left stays off the screen for as long as this one
    /// stands. Hence only the writes a reader makes several of in a row.
    /// Each writes the index and comes back, in a handful of git processes:
    /// `git add --all` scans the tree for it, and a discard writes the
    /// files it names behind a copy of them (`discards::copy`). What can
    /// stretch one is the repository's own: the filters of the files it
    /// takes (a clean on the way in; a smudge on the way back, where Git
    /// LFS fetches what it no longer holds) and its hooks —
    /// `post-index-change` on every index write, `post-checkout` behind a
    /// `git restore`, which an unstage and a discard run.
    ///
    /// Every other kind has the reads made first, because one write of it
    /// can stand long by what it is — on the far end (the remote lanes), a
    /// commit at a time ([`Self::replays_history`]), on a commit's hooks or
    /// a signing prompt (a commit, a tag), on a program the reader works
    /// in (the merge tool), on a tree written whole or a folder deleted (a
    /// checkout, a branch made and switched to, a reset, a stash, a
    /// restore, a worktree) — or, for the writes of a name or a config
    /// line, because nothing is saved by it: they do not come in rows.
    ///
    /// **No delete of a name joins** — a branch, a tag, a stash or a
    /// worktree. A branch's, here or over there, decides as it runs whether
    /// the status is owed a read, off the snapshot the writes ahead of it
    /// were read into (`RepoSession::measures_head`): joined behind one, it
    /// would decide off a snapshot that write is not in yet, and leave HEAD's
    /// upstream on screen after taking it away. A tag's, a stash's and a
    /// worktree's read nothing so; they are kept out with the branch's, one
    /// rule for every name's delete. None waits on the reads between for
    /// what the reader sees: each takes its rows off the screen at its press
    /// (`ops::StandIn` in the app, a record per write).
    ///
    /// **The one place the set is written**, as with [`Self::lane`].
    #[must_use]
    pub fn joins_a_burst(self) -> bool {
        match self {
            Self::Stage | Self::Unstage | Self::Discard => true,
            Self::Commit
            | Self::Checkout
            | Self::Reset
            | Self::Stash
            | Self::Branch
            | Self::Tag
            | Self::Push
            | Self::Fetch
            | Self::Pull
            | Self::FastForward
            | Self::Remote
            | Self::Merge
            | Self::Rebase
            | Self::Squash
            | Self::Drop
            | Self::Reword
            | Self::CherryPick
            | Self::Revert
            | Self::Resolve
            | Self::Mergetool
            | Self::Config
            | Self::Worktree
            | Self::Restore
            | Self::DeleteBranchEverywhere
            | Self::DeleteTagEverywhere
            | Self::AutoFetch
            | Self::OpenFetch => false,
        }
    }
}

/// How the queue supervises a write: which executor runs it, what budget
/// binds it, and what a close does to it. A pure function of the kind
/// ([`OperationKind::lane`]), carried on the request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Lane {
    /// Paced by the repository's own size: slowness is not a hang, so the
    /// queue waits it out — no stock budget, no cancellation, even through
    /// a close. A kill mid-write loses what the user asked for (a killed
    /// commit is gone); a wedged hook shows as busy, with the command in
    /// the log. (User decision — ask before changing.)
    ///
    /// A close stops intake only: the running write and the queued ones
    /// still run (`RepoSession::close`). The application's quit gate waits
    /// for them (`RepoSession::asked_writes_pending`,
    /// `Hub::writes_settled`), and its exit joins
    /// `RepoSession::take_write_join` before the runtime drops — before
    /// `kill_on_drop` could end git mid-write. Pinned by
    /// `session_integration::write_queue::a_close_waits_out_the_running_write_and_the_queue`.
    Local,
    /// Paced by the far end of a network connection, whose one real way to
    /// hang is a remote that stopped answering: keeps the stock time budget,
    /// which ends it there. Asked for by somebody, it is not given up with
    /// the tab (user decision — ask before changing): a close stops intake
    /// only, and the running write and the queued ones run out, as the
    /// local lane's do, on a token only the person's give-up cancels
    /// (`RepoSession::abandon_asked_writes`). The quit gate waits for them
    /// (`RepoSession::asked_writes_pending`).
    Remote,
    /// The remote lane on a handle of its own, for the fetches nobody
    /// asked for: one that lands leaves no command-log row, and one git
    /// said no to leaves its own (`process::Kept::UnaskedUnlessItFails`).
    UnaskedFetch,
}

impl Lane {
    /// Whether a write on this lane is one somebody asked for: every lane
    /// but the unasked fetches'.
    #[must_use]
    pub fn asked(self) -> bool {
        self != Self::UnaskedFetch
    }
}

#[cfg(test)]
mod tests {
    use super::{Lane, OperationKind};

    #[test]
    fn the_writes_that_replay_are_the_ones_a_range_can_make_long() {
        for kind in [
            OperationKind::Merge,
            OperationKind::Rebase,
            OperationKind::Squash,
            OperationKind::Drop,
            OperationKind::Reword,
            OperationKind::CherryPick,
            OperationKind::Revert,
            OperationKind::Resolve,
        ] {
            assert!(kind.replays_history(), "{kind:?} hands a range to git");
        }
        for kind in [
            OperationKind::Commit,
            OperationKind::Stage,
            OperationKind::Unstage,
            OperationKind::Discard,
            OperationKind::Stash,
            OperationKind::Checkout,
            OperationKind::Reset,
            OperationKind::Branch,
            OperationKind::Tag,
            OperationKind::Push,
            OperationKind::Fetch,
            OperationKind::Pull,
            OperationKind::FastForward,
            OperationKind::Config,
            OperationKind::Mergetool,
            OperationKind::Worktree,
            OperationKind::Restore,
            OperationKind::Remote,
            OperationKind::DeleteBranchEverywhere,
            OperationKind::DeleteTagEverywhere,
            OperationKind::AutoFetch,
            OperationKind::OpenFetch,
        ] {
            assert!(
                !kind.replays_history(),
                "{kind:?} is one pass, not a replay"
            );
        }
    }

    /// The writes pressed in a row; a kind that can stand long by what it
    /// is, or that takes rows off the screen at its press, is not among
    /// them, whatever its lane.
    #[test]
    fn only_the_writes_pressed_in_a_row_join_a_burst() {
        for kind in [
            OperationKind::Stage,
            OperationKind::Unstage,
            OperationKind::Discard,
        ] {
            assert!(kind.joins_a_burst(), "{kind:?} is pressed in a row");
            assert_eq!(kind.lane(), Lane::Local);
            assert!(!kind.replays_history());
        }
        for kind in [
            OperationKind::Commit,
            OperationKind::Checkout,
            OperationKind::Reset,
            OperationKind::Stash,
            OperationKind::Branch,
            OperationKind::Tag,
            OperationKind::Push,
            OperationKind::Fetch,
            OperationKind::Pull,
            OperationKind::FastForward,
            OperationKind::Remote,
            OperationKind::Merge,
            OperationKind::Rebase,
            OperationKind::Squash,
            OperationKind::Drop,
            OperationKind::Reword,
            OperationKind::CherryPick,
            OperationKind::Revert,
            OperationKind::Resolve,
            OperationKind::Mergetool,
            OperationKind::Config,
            OperationKind::Worktree,
            OperationKind::Restore,
            OperationKind::DeleteBranchEverywhere,
            OperationKind::DeleteTagEverywhere,
            OperationKind::AutoFetch,
            OperationKind::OpenFetch,
        ] {
            assert!(
                !kind.joins_a_burst(),
                "{kind:?} has the reads made in front of it"
            );
        }
    }

    #[test]
    fn the_lane_follows_the_kind_and_nothing_else() {
        for kind in [
            OperationKind::Push,
            OperationKind::Fetch,
            OperationKind::Pull,
            OperationKind::FastForward,
            OperationKind::DeleteBranchEverywhere,
            OperationKind::DeleteTagEverywhere,
        ] {
            assert_eq!(
                kind.lane(),
                Lane::Remote,
                "{kind:?} is paced by the far end"
            );
        }
        for kind in [OperationKind::AutoFetch, OperationKind::OpenFetch] {
            assert_eq!(
                kind.lane(),
                Lane::UnaskedFetch,
                "{kind:?} was asked for by nobody"
            );
        }
        for kind in [
            OperationKind::Stage,
            OperationKind::Unstage,
            OperationKind::Discard,
            OperationKind::Commit,
            OperationKind::Checkout,
            OperationKind::Reset,
            OperationKind::Branch,
            OperationKind::Tag,
            OperationKind::Stash,
            OperationKind::Merge,
            OperationKind::Rebase,
            OperationKind::Squash,
            OperationKind::Drop,
            OperationKind::Reword,
            OperationKind::CherryPick,
            OperationKind::Revert,
            OperationKind::Resolve,
            OperationKind::Mergetool,
            OperationKind::Worktree,
            OperationKind::Restore,
            OperationKind::Remote,
            OperationKind::Config,
        ] {
            assert_eq!(kind.lane(), Lane::Local, "{kind:?} is local and waited out");
        }
    }

    #[test]
    fn a_compound_delete_answers_as_its_local_half_and_runs_as_its_remote_half() {
        assert_eq!(OperationKind::DeleteBranchEverywhere.label(), "branch");
        assert_eq!(OperationKind::DeleteTagEverywhere.label(), "tag");
        assert_eq!(OperationKind::Branch.lane(), Lane::Local);
        assert_eq!(OperationKind::DeleteBranchEverywhere.lane(), Lane::Remote);
    }

    #[test]
    fn a_pull_runs_on_the_remote_lane_and_takes_its_place_in_the_tree() {
        for kind in [OperationKind::Pull, OperationKind::FastForward] {
            assert_eq!(kind.lane(), Lane::Remote);
            assert!(kind.writes_here(), "{kind:?} moves a branch here");
            assert_eq!(kind.label(), "pull", "{kind:?} answers as a pull");
        }
        assert!(!OperationKind::Fetch.writes_here());
        assert_eq!(OperationKind::Merge.lane(), Lane::Local);
    }

    #[test]
    fn ids_are_distinct_and_never_zero() {
        let first = super::OperationId::next();
        let second = super::OperationId::next();
        assert_ne!(first, second);
        assert!(first.as_u64() > 0 && second.as_u64() > first.as_u64());
    }
}
