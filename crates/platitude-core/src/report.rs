//! What a write that did not happen has to say for itself, stated on the
//! screen as a report (デザイン規約 §答えの要らない報せ). A failure that has
//! one carries it beside git's whole message, which the command log holds.
//!
//! The screen writes both lines from the kind: what said no — a hook here,
//! a signing key, another git, a rule over there — in its own words, and
//! the words of whoever said it only under the command's row in the log.
//!
//! Which words make which kind is held by the units here; the integration
//! tests that name a kind hold the wiring from a real refusal to it, not
//! the rule again.
//!
//! Do not make a report of a failure git never answered — `TimedOut`,
//! `Spawn`, `GitNotFound`: the screen answers it with the command log,
//! and that log's row is the only place that names which command was
//! stopped, so the log is kept up for it (`half_renamed` and
//! `stash_not_renamed` hand such an error back as it is).

/// Which report this is — what the screen says in its own words is chosen
/// from this alone (`ReportWords.writeReported`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportKind {
    /// The far side would not take a ref away.
    RemoteDelete(RemoteWhy),
    /// The far side would not move a ref to what was sent.
    RemoteUpdate(RemoteWhy),
    /// The `pre-push` hook here turned the send down: git ran it before
    /// talking to the remote, which heard nothing.
    PrePush,
    /// The same for a delete.
    PrePushDelete,
    /// git would not send at all: the remote holds commits the send would
    /// drop (`fetch first`, `non-fast-forward`, `remote ref updated since
    /// checkout`). The session has already queued the fetch that shows
    /// them ([`crate::session::RemoteWrite::Push`]).
    Outdated,
    /// A lease the remote has left (`stale info`): the ref — a branch or a
    /// tag — moved or went over there since the screen read it, so nothing
    /// pinned to that reading was sent. Caught up with as
    /// [`Self::Outdated`] is: a fetch for a branch, that remote's tags read
    /// again for a tag (`FarTagWrite::Push`).
    Moved,
    /// The same refusal for a delete.
    MovedDelete,
    /// A plain tag push onto a name the remote holds on another commit
    /// (`already exists` — on the same commit it is answered as sent,
    /// [`crate::remote::push_tag`]). That remote's tags are read again.
    TagElsewhere,
    /// A commit that was not made — always something outside saying no:
    /// what this application could answer is gated before the press. This
    /// one for what git said in words of its own that none of the three
    /// below name.
    Commit,
    /// A commit hook here (`pre-commit`, `commit-msg`,
    /// `prepare-commit-msg`) turned it down.
    CommitHook,
    /// git could not sign it: a key gone, a signing program that failed.
    CommitUnsigned,
    /// git said a lock the commit needed was taken ([`lock_taken`]).
    CommitLocked,

    /// A part of a file that was not taken because the file changed since
    /// the selection (fingerprint mismatch, or the hunk is gone) — refused
    /// here before git was asked, or after git's apply turned the patch
    /// down and a second read showed the file had moved
    /// (`stage::partial::apply_built`); the pane rereads the file on this
    /// answer. One kind per verb, since the heading says what
    /// did not happen.
    StaleStage,
    StaleUnstage,
    StaleDiscard,
    /// A part of a conflicted file, which has more than one old side and
    /// cannot be cut into a patch. The pane withholds the pieces; this is
    /// for a write that got here anyway.
    ConflictedPart,
    /// Nothing staged — files or a part of one — because git said the
    /// index's lock was taken ([`lock_taken`]). One kind per verb, as the
    /// heading says what did not happen.
    StageLocked,
    UnstageLocked,
    DiscardLocked,
    /// A rename git would not make. The name itself is answered before the
    /// press, and a branch being rebased or bisected too, so what reaches
    /// git is what changed since — a name taken in the moment, a rebase or
    /// a bisect begun. Nothing moved and the box
    /// stays open, so the gesture goes on
    /// (デザイン規約 §状態「何に当てるか」).
    /// git's words are the log's; the screen says it in its own, and
    /// hands git's to neither the box nor the bar (user decision — ask
    /// before changing).
    RenameRefused,
    /// The same, because git said a lock it needed was taken
    /// ([`lock_taken`]).
    RenameLocked,
    /// A branch rename git stopped after moving the ref: the new name is
    /// there and the old one gone, but what follows it — the branch's
    /// config section, another worktree's HEAD — did not move. `name` is the
    /// new name; the row under the old one is gone, so no box answers it.
    RenameUnfinished,
    /// A rename that stopped between its two halves: the new name was
    /// made and the old one is still there. The one report about something
    /// half done, hence its state colour (デザイン規約 §状態「進行中で対処が要る」).
    /// Whatever stopped the second half — git turning the old name's
    /// removal down, or a lock it named — the log has that step's words,
    /// and the screen says one thing: both names
    /// stand (gitの扱い.md §分類しない物 — a lock race in the gap between two
    /// commands is too rare to tell apart).
    HalfRenamed,
    /// A stash git would not store under the new message, or whose entry
    /// could not be read again — nothing moved, and the box stays open as
    /// a branch's does ([`Self::RenameRefused`]). The heading names no
    /// entry: `stash@{n}` is not a name the screen shows.
    StashRenameRefused,
    /// The same, because git said the stash's lock was taken
    /// ([`lock_taken`]).
    StashRenameLocked,
    /// The stash chosen left the list before anything was written — a
    /// drop or a pop elsewhere. Nothing to try again, so the box closes.
    StashGone,
    /// An entry whose tracked changes went in and whose new files — its
    /// untracked ones and the ones its merge writes where the index here
    /// has none, which go in apart — `checkout-index` then turned down, in part or
    /// whole: a file made here between the read of their places and the
    /// write (`session::stash_landing`). Half done, as [`Self::HalfRenamed`]:
    /// the entry stays in the list, a pop's too.
    StashHalfApplied,
    /// An entry applied but for new files of its left out — its untracked
    /// ones and the ones its merge writes where the index here has none: a file of
    /// other content, a folder or anything else stood where they go
    /// (`session::stash_landing`). The rest went in; the entry stays in the
    /// list, a pop's too — it still holds the files left. Told with the landing
    /// (`SessionEvent::StashTold`), no refusal. `files` are the files left.
    StashLeftOut,
    /// An entry not applied or popped over work here: git said it would
    /// overwrite work the apply could not take in — a file staged in part,
    /// one added with intent (git turns the apply down over any) —, or,
    /// read before git ran, the apply would conflict in files holding work,
    /// write over a file deleted here, or write a new file where something
    /// stands here. Nothing was written. `files` are those files — none
    /// where git's reason was another (`session::stash_landing`).
    StashWorkInTheWay,
    /// A pop that landed on conflicts in files that held no work here, the
    /// entry kept as git keeps it. Told with the landing
    /// (`SessionEvent::StashTold`), no refusal. `files` are the conflicted
    /// files — none where a recorded resolution settled them all.
    StashKept,
    /// An entry applied or popped whose work here, staged for the apply on
    /// files it changes too, git would not unstage again once it landed
    /// (`session::stash_landing`): still staged, the entry's change unstaged
    /// over it. The entry stays in the list, a pop's too. Told with the landing
    /// (`SessionEvent::StashTold`), no refusal. `files` are the files left
    /// staged.
    StashLeftStaged,
    /// An entry not applied or popped, turned down before git applied it,
    /// whose work here staged for the apply git would not unstage again
    /// (`session::stash_landing`). `files` are the files left staged; why
    /// it was turned down is the log's.
    StashStagedUnapplied,
    /// An entry not applied or popped: the index here held unmerged paths
    /// as it was pressed, which git's apply turns down outright. Turned
    /// down before git ran, whatever settles them after
    /// (`session::stash_landing`). `files` are the unmerged paths.
    StashOverConflicts,
    /// An entry not applied or popped: another git changed the index while
    /// the apply read it, so what it read is not what git would apply onto
    /// (`session::stash_landing`). Nothing was written; trying again reads
    /// it afresh.
    StashIndexChanged,
    /// An entry not applied or popped: its merge writes a file the index
    /// here has none of where an ignore rule here covers it, and that file
    /// cannot be written apart — git's merge writes over an ignored file,
    /// one standing there or one made before git runs
    /// (`session::apply_forecast`). Nothing was written. `files` are those
    /// paths.
    StashOverIgnored,
    /// A stash push that takes untracked files in turned down before
    /// anything was added: `files` are staged for deletion and stand
    /// untracked as well (`git rm --cached`), and adding them would take the
    /// deletion back or make it a change (`stash::push`). Nothing was
    /// written.
    StashDeletionUntracked,
    /// A worktree `git worktree remove` would not take away because of
    /// its uncommitted changes — nothing was deleted. git's words end in
    /// advice to force it, which the screen does not offer.
    WorktreeKept,
    /// The same, because it is locked. No fact: the lock's reason is its
    /// owner's words, which the second line never carries (デザイン規約
    /// §答えの要らない報せ) — the row's tip says them before the press.
    WorktreeLocked,
    /// The same, for anything else git turned down (submodules in it, its
    /// `.git` not what git expects).
    WorktreeRemoveRefused,
    /// A worktree git took off its list but could not empty: git goes
    /// on to drop its record after a folder it could not delete in full
    /// (exit 255; a file held open or a path too long are the usual causes,
    /// on Windows). Half done, as [`Self::HalfRenamed`].
    WorktreeHalfRemoved,
    /// A worktree `git worktree add` would not make — the branch out in
    /// another worktree or its name taken, between the menu opening and
    /// git: the menus answer each before the press. git takes back the
    /// worktree it began.
    WorktreeNotAdded,
    /// The same, because git still lists the place for another worktree
    /// whose folder is gone.
    WorktreePlaceTaken,
    /// The same, with the `-b` branch git made before turning it down
    /// left behind; the report's fact is that branch.
    WorktreeBranchLeft,
    /// A worktree git made whose `post-checkout` hook then failed: git
    /// keeps it (builtin/worktree.c — a hook's failure does not warrant
    /// its deletion), so it is there to use, perhaps without what the
    /// hook was to put in it (an LFS file's contents).
    WorktreeHookFailed,
    /// The folder a new worktree was to go in holds something — turned
    /// down here, before git, which would have made the branch first
    /// ([`crate::worktrees::add`]). Nothing was made, and there is nobody
    /// to quote.
    WorktreeFolderTaken,
    /// Another worktree's work not applied here because the apply would
    /// overwrite what is here: git said so — a file changed here that the
    /// work changes too —, or, read before git ran, it would write over a
    /// file deleted here. Nothing was written. `name` is that worktree's.
    CarriedInTheWay,
    /// The same, turned down before git: a file stands here — committed,
    /// ignored or not — where one of its untracked files would go, or one
    /// the apply writes where the index here has none. git's own apply
    /// would refuse an untracked file there only once the rest landed, and
    /// write over an ignored one.
    CarriedFileInTheWay,
    /// The same, because of what is there: that worktree went, has a
    /// conflict standing, or holds a file git would not take — found while
    /// it was read, before anything was applied.
    CarriedUnread,
    /// The same, turned down by git for anything else — untracked files here
    /// it would lose or remove rather than overwrite, a conflict standing
    /// here. Its words are the log's.
    CarriedRefused,
    /// The same, because git said the index's lock was taken (2.55; the
    /// minimum's apply says nothing over it, which is the plain refusal).
    CarriedLocked,
    /// Another worktree's changes not applied: the index here held unmerged
    /// paths as it was pressed (`session::carried_apply`), as
    /// [`Self::StashOverConflicts`].
    CarriedOverConflicts,
    /// Another worktree's changes not applied: another git changed the index
    /// here while the apply read it, as [`Self::StashIndexChanged`].
    CarriedIndexChanged,
    /// Another worktree's changes not applied: its merge writes a file where
    /// an ignore rule here covers it, as [`Self::StashOverIgnored`].
    CarriedOverIgnored,
    /// A worktree whose folder git did not rename (`git worktree move`) —
    /// nothing moved and the name box stays open holding the name. The name
    /// boxes answer what they know before the press (one folder's name the
    /// system allows — `worktrees::Disk` — free, not listed for another
    /// worktree), so what reaches git is the rest: submodules, a lock taken
    /// since, a program holding the folder on Windows. The screen writes the
    /// line and sends the reader to the log for git's words, so it carries no
    /// fact.
    WorktreeNotRenamed,
    /// The same, turned down here before git ran: something came to stand
    /// where the folder would go, and git would move the worktree into it
    /// ([`crate::worktrees::move_to`]). Nobody to quote.
    WorktreeRenameTaken,

    /// The five shapes a history cannot be rewritten in, found before a
    /// rebase is spawned ([`crate::sequencer::plan_edit`]; the last,
    /// [`crate::sequencer::rebase_interactive`]). git is never asked, so
    /// there is no log row; one kind each because the reason is the
    /// sentence the screen picks (`ReportWords.writeReportedWhy`).
    ///
    /// A merge inside the range: a plain interactive rebase would flatten it.
    RewriteAcrossMerge,
    /// A commit the current branch cannot see — the graph draws every
    /// branch, but a rebase rewrites only the current one.
    RewriteOffBranch,
    /// A fold with nothing to fold into: the commit is the first one.
    FoldFirstCommit,
    /// The commit under the range is not in this (shallow) clone; replaying
    /// from there would cut the branch off its history.
    RewriteUnfetchedBase,
    /// Every commit in the branch dropped at once: git would leave the
    /// branch on a made-up empty commit with no message, so this end stops
    /// first.
    DropAllCommits,

    /// What moved between the plan or the press and git — the premise going
    /// while the write is on its way (`GitError::Withheld`, but for a tip
    /// git itself found moved, below): the plan's two from outside the
    /// window, HEAD's two from outside or from a write queued ahead of it
    /// here.
    ///
    /// The branch moved after the plan was composed: a rebase silently
    /// drops what the fixed todo leaves out, so the replay is refused with
    /// nothing rewritten. Before git where this end sees it
    /// ([`rewrite_tip_moved`]); where git does — the helper finds a commit
    /// the plan does not name in git's todo, or one lands while git replays
    /// and the replay is ended with the branch where it is
    /// (`sequencer::rebase_interactive`) — as the rebase's own failure
    /// ([`rewrite_refused`]).
    RewriteTipMoved,
    /// A merge, cherry-pick, revert, rebase or bisect was standing when
    /// the rewrite reached git (typically started from a terminal). The
    /// report's fact names it, as git spells it.
    RewriteWhileStanding,
    /// HEAD went to another branch — onto one or off one among it —
    /// between the press and the write's turn (`session::HeadSeen`): the
    /// write would act on a branch it was not pressed on, so it is refused
    /// with nothing touched. `name` is the branch the press was made on —
    /// empty off any — and `fact` what was asked (`session::writes::head::Asked`), which
    /// the screen's heading is written from: the report comes down after
    /// other presses may have been made, and has to say which write it is.
    HeadLeft,
    /// HEAD stayed on the branch it was on, or stayed detached, and moved
    /// between the press and the write's turn, where the press weighed what
    /// it takes from where HEAD stood (a reset, an amend, or any of them
    /// detached): refused with nothing touched. `name` and `fact` as
    /// [`Self::HeadLeft`]'s.
    HeadMoved,
    /// A branch a press named by its row stands on another commit than the
    /// row showed as the write's turn came (`session::writes::held`): the
    /// write names it to git by its name, which would take whatever stands
    /// there by then, so it is refused with nothing touched. `name` is the
    /// branch as the row spelled it.
    BranchMoved,
    /// [`Self::BranchMoved`] where the branch is not there at all by then.
    BranchGone,
    /// [`Self::BranchMoved`] of a tag.
    TagMoved,
    /// [`Self::BranchGone`] of a tag.
    TagGone,
    /// A press made on a stopped rebase, on a step the rebase has left by the
    /// write's turn (`integrate::StopSeen`): `--skip` drops whichever commit
    /// it stands on, so it is refused with nothing touched. `fact` is the
    /// operation the press was made on, as git spells it.
    StopMoved(StopPress),
    /// [`Self::StopMoved`] where the operation the press was made on has
    /// ended: `--abort` undoes whichever stands by then.
    StopEnded(StopPress),
    /// A press made with no operation standing that met one by its turn: git
    /// would act on that one — finish it under a message typed for something
    /// else, take it down, commit into it — unasked, so it is refused with
    /// nothing touched. `fact` is the operation found, as git spells it.
    WhileStanding(StopPress),
    /// A write that meets files needing Git LFS where git cannot run it,
    /// its filter required, refused with nothing touched: a `reset --hard`
    /// that would throw a tracked one's changes away uncopied, or that
    /// would write one through the filter, which git fails part-way
    /// (`session::RepoSession::hold_reset`). `fact` is what was asked, as
    /// [`Self::HeadLeft`]'s; the files are the log's.
    NeedsLfs,
    /// [`Self::NeedsLfs`]'s refusal over tracked changes the copy for the
    /// discard record could not take for a reason not known to be Git
    /// LFS's — another required filter, a `working-tree-encoding` git
    /// cannot convert, an LFS that answers and still fails: git's own words
    /// are the copy's in the log.
    CopyRefused,
    /// A pull of a branch no worktree has out, which tracks nothing by the
    /// write's turn ([`crate::remote::fast_forward`]). `name` is the branch.
    PullUntracked,
    /// A removed remote not brought back: one of its name — `remote` —
    /// stands here again ([`crate::discards::restore`]).
    RestoreRemoteTaken,
    /// Changes not brought back: the worktree they were thrown out of is
    /// gone, and they go into no other ([`crate::discards::restore`]).
    /// `name` is the worktree's folder, as the record's band says it.
    RestoreWorktreeGone,

    /// What only git's run can tell — after it started, so its row is in
    /// the log with the words.
    ///
    /// The `pre-rebase` hook here turned the rewrite down; nothing moved.
    RewritePreRebase,
    /// A commit the replay remade could not be signed. The replay is put
    /// back where it started, or, where a commit landed on the branch
    /// meanwhile, ended with the branch where it is
    /// (`sequencer::run::put_back`).
    RewriteUnsigned,
    /// A commit hook here turned down a commit the replay remade; put back
    /// the same way.
    RewriteCommitHook,
    /// git said a lock the replay needed was taken ([`lock_taken`]) — put
    /// back the same way, or turned down before it began (the first
    /// checkout).
    RewriteLocked,
    /// git turned the replay down at its first checkout, which would write
    /// over untracked files here ([`crate::relied_messages::UNTRACKED_IN_THE_WAY`]);
    /// nothing moved. Which commit that checkout lands on is git's to work
    /// out (sequencer.c `skip_unnecessary_picks`: a reword's own commit, the
    /// parent a squash goes into, a drop's upstream), and the carry's
    /// `stash -u` moves a dirty tree out first, so nothing asks first:
    /// guessing would turn down rewrites git takes
    /// (`a_reword_whose_commit_let_go_of_an_untracked_file_goes_through`).
    RewriteUntrackedInTheWay,
}

/// What was pressed that is held to the stopped operation, or to none
/// ([`ReportKind::StopEnded`], [`ReportKind::WhileStanding`]): what the
/// heading says did not happen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopPress {
    /// One of the operation's ways out, on the exit card.
    WayOut,
    /// A move to another branch, which puts the operation down first. The
    /// report's `name` is the branch it was to land on.
    Leave,
    /// A commit: one of its own with none standing, the one that finishes a
    /// stopped merge, or one made where a rebase stopped to have one edited.
    Commit,
    /// [`Self::Commit`], amending HEAD.
    Amend,
    /// HEAD's message saved from the details pane: an amend of its own.
    Reword,
    /// Everything that changed staged, or every conflict marked resolved:
    /// the conflicts of whatever stands go in as they stand.
    Stage,
    /// The index emptied back to HEAD, which puts a merge, a pick or a
    /// revert down.
    Unstage,
    /// The work set aside in the stash, which puts them down too.
    Stash,
    /// The current branch moved to another commit. Offered with none
    /// standing, as the rest are.
    Reset,
    /// Another branch merged in.
    Merge,
    /// A commit taken onto the current branch.
    CherryPick,
    /// A commit undone on the current branch.
    Revert,
    /// The current branch replayed onto another commit.
    Rebase,
    /// A commit folded into its parent.
    Squash,
    /// A commit left out of the history.
    Drop,
    /// The current branch brought up to its upstream.
    Pull,
}

/// What the far side said no for, as far as its answer tells — the reason
/// git prints in brackets after `[remote rejected]`, and for two of them
/// the far side's own lines. Each is a sentence of the screen's; the far
/// side's words are the log's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemoteWhy {
    /// A hook over there declined it — `pre-receive`, `update`,
    /// `push-to-checkout`, a forge's protected branch: a rule it keeps.
    Rule,
    /// `receive.denyNonFastForwards`: it takes no push that drops commits
    /// it holds, forced or not (`git init --shared` turns it on).
    Rewrite,
    /// `receive.denyDeletes`: it deletes no branch.
    NoDeletes,
    /// `receive.denyCurrentBranch`: it has a working tree of its own, with
    /// the branch sent to checked out in it.
    CheckedOut,
    /// `receive.denyDeleteCurrent`: the branch its `HEAD` names.
    Current,
    /// More than it unpacks (`receive.maxInputSize`).
    TooLarge,
    /// A push from a shallow clone, which it does not take.
    Shallow,
    /// The git over there said the ref's lock was taken ([`lock_taken`],
    /// on its `remote:` lines).
    Locked,
    /// Anything else.
    Other,
}

impl ReportKind {
    /// Whether this end read the remote before it moved — the refusals a
    /// read of the remote answers, which the session makes right away
    /// (a fetch for a branch, the remote's tags for a tag).
    #[must_use]
    pub fn is_outdated(self) -> bool {
        matches!(
            self,
            Self::Outdated | Self::Moved | Self::MovedDelete | Self::TagElsewhere
        )
    }
}

/// One report: the two halves the screen is made of, and the names the
/// first half is written from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriteReport {
    pub kind: ReportKind,
    /// The remote as the user named it (`origin`), where one was
    /// involved. Empty otherwise.
    pub remote: String,
    /// The ref the write was about, spelled as the screen spells it; empty
    /// for none.
    pub name: String,
    /// The one thing the screen's lines name beside the heading's names,
    /// for the kinds that have one: the branch a failed add left
    /// ([`ReportKind::WorktreeBranchLeft`]), the operation a rewrite found
    /// standing ([`ReportKind::RewriteWhileStanding`]), what a write held to
    /// HEAD was asked to do ([`ReportKind::HeadLeft`]), the stopped
    /// operation a press was made on ([`ReportKind::StopMoved`]), the one a
    /// press made with none found ([`ReportKind::WhileStanding`]). Empty for
    /// the rest.
    ///
    /// Never git's or anybody's message: the sentence is the screen's
    /// (`ReportWords.writeReportedWhy`, rules-refs/app-ui.md「Rust に文言を置かない」),
    /// and what git said is under the command's row in the log
    /// (デザイン規約 §答えの要らない報せ).
    pub fact: String,
    /// The files the report is about, for the kinds that name files
    /// ([`WriteReport::of_files`]): every
    /// one of them, as git spells them. The screen names the first few and
    /// counts the rest; the whole set stands where the files do. Empty for
    /// the rest.
    pub files: Vec<String>,
}

/// A report on a command git ran and turned down: the command and git's
/// words are the log's (デザイン規約 §git が言ったことを読む場所), the report
/// the screen's (§答えの要らない報せ).
#[must_use]
pub fn reported(
    report: WriteReport,
    command: String,
    out: &crate::process::GitOutput,
) -> crate::error::GitError {
    crate::error::GitError::Reported {
        command,
        code: out.code,
        stderr: out.failure_message(),
        report: Box::new(report),
    }
}

/// A write turned down here before git ran: nobody to quote, so the screen
/// writes both lines from `kind`. `message` is only the log's record.
#[must_use]
pub fn withheld_about(kind: ReportKind, name: &str, message: String) -> crate::error::GitError {
    crate::error::GitError::Withheld {
        message,
        report: Box::new(WriteReport::about(kind, name)),
    }
}

/// Whether git said a lock it needed was taken (`LC_ALL=C`: a file's,
/// whatever advice follows, and on a remote's `remote:` lines too; and the
/// reftable ref store's, git 2.45+, which holds one lock for all its refs
/// and names no file) and left open whether another git holds it — its
/// own words are `Another git process seems to be running`, or a live pid
/// that may be reused. Not where git says the holder is gone
/// ([`crate::relied_messages::LOCK_LEFT_BEHIND`]): that is a plain refusal.
///
/// Only git's words: where it names no lock (a reftable branch rename says
/// `branch rename failed`, a reftable stash drop `Could not drop stash
/// entry`, the minimum's stash apply nothing at all), a lock file found on
/// disk afterwards is no proof of what turned it down (measured on 2.55).
///
/// The reftable words come from tag create and delete, the stash store and
/// commit, and only where `flock_acquire` meets `EEXIST`. The screen's
/// second line keeps git's hedge (`Another git process seems to be
/// running`). `core.lockfilePid` (2.54+, off by default) adds the holder's
/// pid: a live one (`Lock may be held by process N`) hedges the same way and
/// is a lock; a gone one is a plain refusal
/// (`tests::a_lock_whose_holder_git_says_is_gone_is_no_other_gits`). A demo
/// repository gets the reftable store with `refs migrate
/// --ref-format=reftable` (2.48+).
#[must_use]
pub(crate) fn lock_taken(said: &str) -> bool {
    crate::relied_messages::LOCK_TAKEN.found_in(said)
        && !crate::relied_messages::LOCK_LEFT_BEHIND.found_in(said)
}

/// A rename git would not make; `from` is the name the row still carries,
/// since nothing moved. A lock git named is its own report ([`lock_taken`]).
#[must_use]
pub fn rename_refused(
    from: &str,
    command: String,
    out: &crate::process::GitOutput,
) -> crate::error::GitError {
    let kind = if lock_taken(&out.failure_message()) {
        ReportKind::RenameLocked
    } else {
        ReportKind::RenameRefused
    };
    reported(WriteReport::about(kind, from), command, out)
}

/// A branch rename git stopped after the ref moved
/// ([`ReportKind::RenameUnfinished`]); `to` is the name the branch has now.
#[must_use]
pub fn rename_unfinished(
    to: &str,
    command: String,
    out: &crate::process::GitOutput,
) -> crate::error::GitError {
    reported(
        WriteReport::about(ReportKind::RenameUnfinished, to),
        command,
        out,
    )
}

/// A rename that got as far as the new name, whose old name git would not
/// remove ([`ReportKind::HalfRenamed`]). `failed` is that removal's error,
/// carried for the log ([`crate::error::GitError::Reported`]'s display); one
/// git did not answer — a cancel, a git that did not start — comes back as
/// it is.
#[must_use]
pub fn half_renamed(name: &str, failed: crate::error::GitError) -> crate::error::GitError {
    if !matches!(failed, crate::error::GitError::Failed { .. }) {
        return failed;
    }
    half_done(name, ReportKind::HalfRenamed, &failed)
}

/// No command of its own ran, so the message for the log is the step's
/// error.
fn half_done(
    name: &str,
    kind: ReportKind,
    step: &crate::error::GitError,
) -> crate::error::GitError {
    crate::error::GitError::Reported {
        command: "rename".to_string(),
        code: 0,
        stderr: step.to_string(),
        report: Box::new(WriteReport::about(kind, name)),
    }
}

/// A stash rename git turned down before the new entry went in — at its
/// `stash store`, or a read of the entry. `failed` is that step's error,
/// whose words the log has under its row.
#[must_use]
pub fn stash_not_renamed(failed: crate::error::GitError) -> crate::error::GitError {
    let crate::error::GitError::Failed {
        command,
        code,
        stderr,
    } = failed
    else {
        return failed;
    };
    let kind = if lock_taken(&stderr) {
        ReportKind::StashRenameLocked
    } else {
        ReportKind::StashRenameRefused
    };
    crate::error::GitError::Reported {
        command,
        code,
        stderr,
        report: Box::new(WriteReport::local(kind)),
    }
}

/// The stash chosen is no longer in the list; `oid` is only the log's
/// record. Nothing ran.
#[must_use]
pub fn stash_gone(oid: &str) -> crate::error::GitError {
    crate::error::GitError::Withheld {
        message: format!("the stash {oid} is no longer in the list"),
        report: Box::new(WriteReport::local(ReportKind::StashGone)),
    }
}

/// An entry applied or popped but for the new files `left` (git's
/// spelling, at least one), left out ([`ReportKind::StashLeftOut`]).
#[must_use]
pub fn stash_left_out(left: &[String]) -> WriteReport {
    WriteReport::of_files(ReportKind::StashLeftOut, left)
}

/// A stash push turned down before anything was added: `files` are staged
/// for deletion and stand untracked too
/// ([`ReportKind::StashDeletionUntracked`]).
#[must_use]
pub fn stash_deletion_untracked(files: &[String]) -> crate::error::GitError {
    withheld(
        WriteReport::of_files(ReportKind::StashDeletionUntracked, files),
        format!(
            "nothing was stashed: staged for deletion and untracked as well: {}",
            files.join(", ")
        ),
    )
}

/// An entry landed with the work staged for its apply at `staged` still
/// staged ([`ReportKind::StashLeftStaged`]).
#[must_use]
pub fn stash_left_staged(staged: &[String]) -> WriteReport {
    WriteReport::of_files(ReportKind::StashLeftStaged, staged)
}

/// An entry turned down before git applied it, the work staged for it at
/// `staged` still staged: `failed` is the unstage git turned down, whose
/// words the log has under its row ([`ReportKind::StashStagedUnapplied`]);
/// one git did not answer comes back as it is.
#[must_use]
pub fn stash_staged_unapplied(
    staged: &[String],
    failed: crate::error::GitError,
) -> crate::error::GitError {
    let crate::error::GitError::Failed {
        command,
        code,
        stderr,
    } = failed
    else {
        return failed;
    };
    crate::error::GitError::Reported {
        command,
        code,
        stderr,
        report: Box::new(WriteReport::of_files(
            ReportKind::StashStagedUnapplied,
            staged,
        )),
    }
}

/// An entry turned down before git ran: the index held the unmerged paths
/// `unmerged` as it was pressed ([`ReportKind::StashOverConflicts`]).
#[must_use]
pub fn stash_over_conflicts(unmerged: &[String]) -> crate::error::GitError {
    withheld(
        WriteReport::of_files(ReportKind::StashOverConflicts, unmerged),
        format!(
            "the stash was not applied: unmerged paths here: {}",
            unmerged.join(", ")
        ),
    )
}

/// An entry turned down before git ran: another git changed the index
/// between the apply's read of it and its own stage
/// ([`ReportKind::StashIndexChanged`]).
#[must_use]
pub fn stash_index_changed() -> crate::error::GitError {
    withheld(
        WriteReport::local(ReportKind::StashIndexChanged),
        "the stash was not applied: the index changed while the apply was read".to_string(),
    )
}

/// An entry turned down before git ran: git's merge would write the files
/// `paths` itself, where an ignore rule here covers them
/// ([`ReportKind::StashOverIgnored`]).
#[must_use]
pub fn stash_over_ignored(paths: &[String]) -> crate::error::GitError {
    withheld(
        WriteReport::of_files(ReportKind::StashOverIgnored, paths),
        format!(
            "the stash was not applied: git would write ignored paths: {}",
            paths.join(", ")
        ),
    )
}

/// Another worktree's changes turned down before git ran: the index here
/// held unmerged paths as it was pressed
/// ([`ReportKind::CarriedOverConflicts`]). `name` is that worktree's.
#[must_use]
pub fn carried_over_conflicts(name: &str, unmerged: &[String]) -> crate::error::GitError {
    withheld_about(
        ReportKind::CarriedOverConflicts,
        name,
        format!("unmerged paths here: {}", unmerged.join(", ")),
    )
}

/// Another worktree's changes turned down before git ran: another git
/// changed the index here while the apply read it, as
/// [`stash_index_changed`] ([`ReportKind::CarriedIndexChanged`]).
#[must_use]
pub fn carried_index_changed(name: &str) -> crate::error::GitError {
    withheld_about(
        ReportKind::CarriedIndexChanged,
        name,
        "the index changed while the apply was read".to_string(),
    )
}

/// Another worktree's changes turned down before git ran: git's merge would
/// write the files `paths` itself where an ignore rule here covers them, as
/// [`stash_over_ignored`] ([`ReportKind::CarriedOverIgnored`]). Only the log
/// names the files.
#[must_use]
pub fn carried_over_ignored(name: &str, paths: &[String]) -> crate::error::GitError {
    withheld_about(
        ReportKind::CarriedOverIgnored,
        name,
        format!("git would write ignored paths: {}", paths.join(", ")),
    )
}

/// A pop that landed on conflicts in `conflicted`, the entry kept
/// ([`ReportKind::StashKept`]).
#[must_use]
pub fn stash_kept(conflicted: &[String]) -> WriteReport {
    WriteReport::of_files(ReportKind::StashKept, conflicted)
}

/// An entry's apply turned down before git ran it: it would conflict in
/// `files`, which hold work here, write over them deleted here, or write
/// new files where they stand ([`ReportKind::StashWorkInTheWay`]). Nothing
/// was written.
#[must_use]
pub fn stash_over_work(files: &[String]) -> crate::error::GitError {
    crate::error::GitError::Withheld {
        message: format!(
            "the stash was not applied: it would overwrite uncommitted work in {}",
            files.join(", ")
        ),
        report: Box::new(WriteReport::of_files(ReportKind::StashWorkInTheWay, files)),
    }
}

/// An entry's apply git turned down: over work here it would overwrite
/// ([`ReportKind::StashWorkInTheWay`], naming `in_the_way` — read off the
/// status, never git's words), else as it came back.
#[must_use]
pub fn stash_refused(
    failed: crate::error::GitError,
    in_the_way: &[String],
) -> crate::error::GitError {
    let crate::error::GitError::Failed {
        command,
        code,
        stderr,
    } = failed
    else {
        return failed;
    };
    if !crate::relied_messages::OVERWRITES_WORK.found_in(&stderr) {
        return crate::error::GitError::Failed {
            command,
            code,
            stderr,
        };
    }
    crate::error::GitError::Reported {
        command,
        code,
        stderr,
        report: Box::new(WriteReport::of_files(
            ReportKind::StashWorkInTheWay,
            in_the_way,
        )),
    }
}

/// An entry's new files turned down after the rest of it went in
/// ([`ReportKind::StashHalfApplied`]). `failed` is that step's error, whose
/// words the log has under its row; one git did not answer — a cancel, a
/// git that did not start — comes back as it is.
#[must_use]
pub fn stash_half_applied(failed: crate::error::GitError) -> crate::error::GitError {
    let crate::error::GitError::Failed {
        command,
        code,
        stderr,
    } = failed
    else {
        return failed;
    };
    crate::error::GitError::Reported {
        command,
        code,
        stderr,
        report: Box::new(WriteReport::local(ReportKind::StashHalfApplied)),
    }
}

/// A worktree git did not take away, from its answer to
/// `worktree remove`. git's `die()` exits 128 before anything is deleted;
/// any other failure came after the folder's deletion began, and git drops
/// its record regardless (builtin/worktree.c `remove_worktree`) — on
/// Windows, a process holding a file or its working directory in the
/// folder: `error: failed to delete …: Permission denied`, 255. Nets:
/// `tests/it/worktree_remove.rs` and this module's unit tests, the half
/// removal copied off a real run.
///
/// `locked` is whether a lock is what git said no for — the first thing it
/// checks.
#[must_use]
pub fn worktree_not_removed(
    name: &str,
    command: String,
    out: &crate::process::GitOutput,
    locked: bool,
) -> crate::error::GitError {
    let report = match (out.code, locked) {
        (128, true) => WriteReport::about(ReportKind::WorktreeLocked, name),
        (128, false) if crate::relied_messages::WORKTREE_UNCLEAN.found_in(&out.stderr_utf8()) => {
            WriteReport::about(ReportKind::WorktreeKept, name)
        }
        (128, false) => WriteReport::about(ReportKind::WorktreeRemoveRefused, name),
        _ => WriteReport::about(ReportKind::WorktreeHalfRemoved, name),
    };
    reported(report, command, out)
}

/// A worktree git did not make, from its answer to `worktree add`.
/// `left` is the `-b` branch git made before it turned the rest down, for
/// a branch that is there now and was not before.
#[must_use]
pub fn worktree_not_added(
    name: &str,
    command: String,
    out: &crate::process::GitOutput,
    left: Option<&str>,
) -> crate::error::GitError {
    let report = match left {
        Some(branch) => WriteReport::about(ReportKind::WorktreeBranchLeft, name).with_fact(branch),
        None if crate::relied_messages::WORKTREE_PLACE_LISTED.found_in(&out.stderr_utf8()) => {
            WriteReport::about(ReportKind::WorktreePlaceTaken, name)
        }
        None => WriteReport::about(ReportKind::WorktreeNotAdded, name),
    };
    reported(report, command, out)
}

/// A worktree git made, and then answered non-zero for: its
/// `post-checkout` hook failed ([`ReportKind::WorktreeHookFailed`]).
#[must_use]
pub fn worktree_hook_failed(
    name: &str,
    command: String,
    out: &crate::process::GitOutput,
) -> crate::error::GitError {
    reported(
        WriteReport::about(ReportKind::WorktreeHookFailed, name),
        command,
        out,
    )
}

/// A worktree turned down before git ran: its folder is not empty.
/// `path` is only the log's record.
#[must_use]
pub fn worktree_folder_taken(name: &str, path: &str) -> crate::error::GitError {
    withheld_about(
        ReportKind::WorktreeFolderTaken,
        name,
        format!("'{path}' is not empty"),
    )
}

/// Another worktree's work that `git stash apply` would not put here. The
/// screen writes both lines (what was in the way is all git's message
/// says, and it ends in advice to the terminal); the log keeps git's words.
/// Only the refusal that names work here as what it would overwrite says
/// so, and only one that names a lock says that; any other is one git's
/// words have to explain — another git's lock on the index among them where
/// git does not name it: from 2.51 `stash apply` names the lock (its index
/// refresh reports the lock's error, read-cache.c), 2.43.2 to 2.50 say only
/// `could not write index` (as over an unmerged index), 2.43.0 and 2.43.1
/// nothing.
#[must_use]
pub fn carried_refused(
    name: &str,
    command: String,
    out: &crate::process::GitOutput,
) -> crate::error::GitError {
    reported(
        WriteReport::about(carried_kind(&out.failure_message()), name),
        command,
        out,
    )
}

/// [`carried_refused`] of a read before the apply that git turned down —
/// the index's tree, which meets another git's lock as the apply would;
/// one git did not answer comes back as it is.
#[must_use]
pub fn carried_refused_by(name: &str, failed: crate::error::GitError) -> crate::error::GitError {
    let crate::error::GitError::Failed {
        command,
        code,
        stderr,
    } = failed
    else {
        return failed;
    };
    crate::error::GitError::Reported {
        report: Box::new(WriteReport::about(carried_kind(&stderr), name)),
        command,
        code,
        stderr,
    }
}

/// What git's words `said` turning another worktree's changes down tell.
fn carried_kind(said: &str) -> ReportKind {
    if crate::relied_messages::OVERWRITES_WORK.found_in(said) {
        ReportKind::CarriedInTheWay
    } else if lock_taken(said) {
        ReportKind::CarriedLocked
    } else {
        ReportKind::CarriedRefused
    }
}

/// A worktree git did not move, from its answer to `worktree move`. git's
/// words stay the log's: they end in advice to force it (`use 'move -f -f'`),
/// which the screen does not offer, and the screen's line points there.
#[must_use]
pub fn worktree_not_renamed(
    name: &str,
    command: String,
    out: &crate::process::GitOutput,
) -> crate::error::GitError {
    reported(
        WriteReport::about(ReportKind::WorktreeNotRenamed, name),
        command,
        out,
    )
}

/// A worktree's rename turned down before git ran: something is already
/// where it would go, and git would move the worktree into it. `message` is
/// only the log's record.
#[must_use]
pub fn worktree_rename_refused(name: &str, message: String) -> crate::error::GitError {
    withheld_about(ReportKind::WorktreeRenameTaken, name, message)
}

/// The rewrites this end turns down before git runs. There is no command
/// to name, and the screen writes both lines from `report` (rules-refs/app-ui.md
/// 「Rust に文言を置かない」); `message` is only the log's record.
fn withheld(report: WriteReport, message: String) -> crate::error::GitError {
    crate::error::GitError::Withheld {
        message,
        report: Box::new(report),
    }
}

/// A rewrite whose range holds a merge commit.
#[must_use]
pub fn rewrite_across_merge() -> crate::error::GitError {
    withheld(
        WriteReport::local(ReportKind::RewriteAcrossMerge),
        "this range contains a merge commit, which a rebase would drop".to_string(),
    )
}

/// A rewrite of a commit the current branch cannot see.
#[must_use]
pub fn rewrite_off_branch(oid: &str) -> crate::error::GitError {
    withheld(
        WriteReport::local(ReportKind::RewriteOffBranch),
        format!("{oid} is not in the history of the current branch"),
    )
}

/// A fold of the first commit, which has nothing before it.
#[must_use]
pub fn fold_first_commit(oid: &str) -> crate::error::GitError {
    withheld(
        WriteReport::local(ReportKind::FoldFirstCommit),
        format!("{oid} is the first commit, so it has nothing to fold into"),
    )
}

/// A rewrite whose range stands on a commit this clone does not have.
#[must_use]
pub fn rewrite_unfetched_base() -> crate::error::GitError {
    withheld(
        WriteReport::local(ReportKind::RewriteUnfetchedBase),
        "this clone does not have the commit below the range, so a rebase there \
         would cut the branch off from the rest of its history"
            .to_string(),
    )
}

/// A drop that would take the last commit with it.
#[must_use]
pub fn drop_all_commits() -> crate::error::GitError {
    withheld(
        WriteReport::local(ReportKind::DropAllCommits),
        "dropping every commit would leave the branch with no history".to_string(),
    )
}

/// A replay whose branch moved after the plan was worked out, turned down
/// before git ran (a move git itself finds is the rebase's failure:
/// [`rewrite_refused`]).
#[must_use]
pub fn rewrite_tip_moved() -> crate::error::GitError {
    withheld(
        WriteReport::local(ReportKind::RewriteTipMoved),
        "the branch tip moved after the plan was composed; nothing was rewritten".to_string(),
    )
}

/// A write asked to do `asked` (`session::writes::head::Asked`'s word) on the branch `on`
/// — empty off any —, where HEAD went to another branch since the press
/// ([`ReportKind::HeadLeft`]).
#[must_use]
pub fn head_left(on: &str, asked: &str) -> crate::error::GitError {
    withheld(
        WriteReport::about(ReportKind::HeadLeft, on).with_fact(asked),
        format!("HEAD left where the {asked} was pressed; nothing was changed"),
    )
}

/// A write that holds to HEAD's commit, which moved where it stood — on its
/// branch, or detached — since the press ([`ReportKind::HeadMoved`]); `on`
/// and `asked` as [`head_left`]'s.
#[must_use]
pub fn head_moved(on: &str, asked: &str) -> crate::error::GitError {
    withheld(
        WriteReport::about(ReportKind::HeadMoved, on).with_fact(asked),
        format!("HEAD moved off the commit the {asked} was pressed on; nothing was changed"),
    )
}

/// A delete of the ref `name` — as its row spelled it, a tag where `tag` —
/// which stands on another commit than the row showed
/// ([`ReportKind::BranchMoved`], [`ReportKind::TagMoved`]).
#[must_use]
pub fn ref_moved(tag: bool, name: &str) -> crate::error::GitError {
    let kind = if tag {
        ReportKind::TagMoved
    } else {
        ReportKind::BranchMoved
    };
    withheld_about(
        kind,
        name,
        format!("{name} is not on the commit its row showed; nothing was deleted"),
    )
}

/// [`ref_moved`] where the ref is not there at all
/// ([`ReportKind::BranchGone`], [`ReportKind::TagGone`]).
#[must_use]
pub fn ref_gone(tag: bool, name: &str) -> crate::error::GitError {
    let kind = if tag {
        ReportKind::TagGone
    } else {
        ReportKind::BranchGone
    };
    withheld_about(
        kind,
        name,
        format!("{name} is not there; nothing was deleted"),
    )
}

/// A pull of `branch`, which tracks nothing
/// ([`ReportKind::PullUntracked`]).
#[must_use]
pub fn pull_untracked(branch: &str) -> crate::error::GitError {
    withheld_about(
        ReportKind::PullUntracked,
        branch,
        format!("{branch} tracks no branch to pull from"),
    )
}

/// A removed remote whose name another has taken since
/// ([`ReportKind::RestoreRemoteTaken`]).
#[must_use]
pub fn restore_remote_taken(remote: &str) -> crate::error::GitError {
    withheld(
        WriteReport {
            remote: remote.to_string(),
            ..WriteReport::local(ReportKind::RestoreRemoteTaken)
        },
        format!("there is a remote called {remote} already; nothing was brought back"),
    )
}

/// Changes whose worktree, at `path`, is gone
/// ([`ReportKind::RestoreWorktreeGone`]).
#[must_use]
pub fn restore_worktree_gone(path: &str) -> crate::error::GitError {
    withheld_about(
        ReportKind::RestoreWorktreeGone,
        &crate::discards::folder_of(path),
        format!("the worktree at '{path}' is gone; nothing was brought back"),
    )
}

/// A press made on the stopped rebase — `op`, as git spells it — which
/// stands on another step by now ([`ReportKind::StopMoved`]); `landing` is
/// the branch a move was to land on, empty for the rest.
#[must_use]
pub fn stop_moved(press: StopPress, landing: &str, op: &str) -> crate::error::GitError {
    withheld(
        WriteReport::about(ReportKind::StopMoved(press), landing).with_fact(op),
        format!("the {op} stands on another step than the press was made on; nothing was done"),
    )
}

/// [`stop_moved`] where the operation the press was made on has ended
/// ([`ReportKind::StopEnded`]).
#[must_use]
pub fn stop_ended(press: StopPress, landing: &str, op: &str) -> crate::error::GitError {
    withheld(
        WriteReport::about(ReportKind::StopEnded(press), landing).with_fact(op),
        format!("the {op} the press was made on has ended; nothing was done"),
    )
}

/// A press made with no operation standing, which found `op` — as git spells
/// it — in its way ([`ReportKind::WhileStanding`]); `landing` as
/// [`stop_moved`]'s.
#[must_use]
pub fn while_standing(press: StopPress, landing: &str, op: &str) -> crate::error::GitError {
    withheld(
        WriteReport::about(ReportKind::WhileStanding(press), landing).with_fact(op),
        format!("a {op} is in progress here that the press was not made on; nothing was done"),
    )
}

/// A write asked to do `asked` that meets `files`, needing Git LFS where
/// git cannot run it ([`ReportKind::NeedsLfs`]).
#[must_use]
pub fn needs_lfs(asked: &str, files: &[String]) -> crate::error::GitError {
    withheld(
        WriteReport::local(ReportKind::NeedsLfs).with_fact(asked),
        format!(
            "{} {} Git LFS, which git cannot run here; nothing was changed",
            files.join(", "),
            if files.len() == 1 { "needs" } else { "need" }
        ),
    )
}

/// A write asked to do `asked` that would throw away the changes of
/// `files`, which git would not copy for the discard record
/// ([`ReportKind::CopyRefused`]).
#[must_use]
pub fn copy_refused(asked: &str, files: &[String]) -> crate::error::GitError {
    withheld(
        WriteReport::local(ReportKind::CopyRefused).with_fact(asked),
        format!(
            "git could not copy the changes of {}, which this would throw away; nothing was changed",
            files.join(", ")
        ),
    )
}

/// A rewrite asked for while an operation was standing. `standing` is
/// git's own verb for it, which the log keeps and the screen's line names
/// (the report's fact, [`ReportKind::RewriteWhileStanding`]): read at the
/// refusal, where the band's own reading may not have landed yet.
#[must_use]
pub fn rewrite_while_standing(standing: &str) -> crate::error::GitError {
    withheld(
        WriteReport::local(ReportKind::RewriteWhileStanding).with_fact(standing),
        format!("a {standing} is in progress here; nothing was rewritten"),
    )
}

/// A rewrite git started and something here turned down
/// ([`ReportKind::RewritePreRebase`], [`ReportKind::RewriteUnsigned`],
/// [`ReportKind::RewriteCommitHook`], [`ReportKind::RewriteLocked`],
/// [`ReportKind::RewriteUntrackedInTheWay`], [`ReportKind::RewriteTipMoved`])
/// — from the rebase's failure, whose words its row in the log keeps.
#[must_use]
pub fn rewrite_refused(
    kind: ReportKind,
    command: String,
    code: i32,
    stderr: String,
) -> crate::error::GitError {
    crate::error::GitError::Reported {
        command,
        code,
        stderr,
        report: Box::new(WriteReport::local(kind)),
    }
}

impl WriteReport {
    /// A report about a ref on a remote.
    #[must_use]
    pub fn on_remote(kind: ReportKind, remote: &str, name: &str) -> Self {
        Self {
            kind,
            remote: remote.to_string(),
            name: name.to_string(),
            fact: String::new(),
            files: Vec::new(),
        }
    }

    /// A report about something this repository did on its own.
    #[must_use]
    pub fn local(kind: ReportKind) -> Self {
        Self {
            kind,
            remote: String::new(),
            name: String::new(),
            fact: String::new(),
            files: Vec::new(),
        }
    }

    /// The same, about one ref of its own; the heading is written from
    /// `name`.
    #[must_use]
    pub fn about(kind: ReportKind, name: &str) -> Self {
        Self {
            kind,
            remote: String::new(),
            name: name.to_string(),
            fact: String::new(),
            files: Vec::new(),
        }
    }

    /// The same, about the files `files` ([`Self::files`]).
    #[must_use]
    pub fn of_files(kind: ReportKind, files: &[String]) -> Self {
        Self {
            files: files.to_vec(),
            ..Self::local(kind)
        }
    }

    /// The same, with the one thing its lines name beside the names
    /// ([`Self::fact`]).
    #[must_use]
    pub fn with_fact(self, fact: &str) -> Self {
        Self {
            fact: fact.to_string(),
            ..self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// git turning the old name's removal down is one report whatever it
    /// said — a lock in either ref store, or nothing more than that it
    /// could not — and its words go to the log under the step's row. The
    /// screen writes the sentence (rules-refs/app-ui.md「Rust に文言を置かな
    /// い」), quoting nobody.
    #[test]
    fn a_half_done_rename_git_stopped_is_one_report_with_gits_words_for_the_log() {
        let failed = |stderr: &str| crate::error::GitError::Failed {
            command: "git stash drop".to_string(),
            code: 1,
            stderr: stderr.to_string(),
        };
        for said in [
            "error: Unable to create 'C:/t/.git/logs/refs/stash.lock': File exists.\n\
             error: stash@{1}: Could not drop stash entry",
            "error: could not delete reference refs/tags/v1: cannot lock references",
            "error: stash@{1}: Could not drop stash entry",
        ] {
            let err = half_renamed("On main: chosen", failed(said));
            let report = err.report().expect("a report");
            assert_eq!(report.kind, ReportKind::HalfRenamed, "{said}");
            assert_eq!(report.name, "On main: chosen");
            assert!(report.fact.is_empty(), "{said}");
            assert!(
                err.to_string().contains("Could not drop stash entry")
                    || err.to_string().contains("could not delete reference"),
                "git's words reach the log: {err}"
            );
        }
        let cancelled = half_renamed(
            "On main: chosen",
            crate::error::GitError::Cancelled {
                command: "git stash drop".to_string(),
            },
        );
        assert!(
            cancelled.is_cancelled(),
            "no answer is no refusal: {cancelled}"
        );
    }

    /// Copied off real runs (git 2.55.0.windows.3, `git add` under
    /// `core.lockfilePid=true` over an `index.lock` with its pid file): a
    /// live pid leaves open whether another git holds it, as the plain
    /// words do; a gone one is git saying no git holds it.
    #[test]
    fn a_lock_whose_holder_git_says_is_gone_is_no_other_gits() {
        let taken = "fatal: Unable to create 'C:/t/.git/index.lock': File exists.\n\n";
        assert!(lock_taken(&format!(
            "{taken}Another git process seems to be running in this repository, \
             or the lock file may be stale"
        )));
        assert!(lock_taken(&format!(
            "{taken}Lock may be held by process 7840; if no git process is running, \
             the lock file may be stale (PIDs can be reused)"
        )));
        assert!(!lock_taken(&format!(
            "{taken}Lock was held by process 4000000, which is no longer running; \
             the lock file appears to be stale"
        )));
    }

    fn out(code: i32, stderr: &str) -> crate::process::GitOutput {
        crate::process::GitOutput {
            code,
            stderr: stderr.as_bytes().to_vec(),
            ..Default::default()
        }
    }

    /// Copied off a real run (git 2.55.0.windows.3, the worktree git itself
    /// was running in): the entry went and the folder stayed. Past `die()`;
    /// git names the worktree's own folder, never the file that held on
    /// (`remove_dir_recurse` puts the path back to its start before it
    /// returns), so the words are the log's like any other.
    #[test]
    fn a_removal_that_failed_past_its_first_deletion_is_half_done() {
        let said = "error: failed to delete 'C:/t/worktree-rm/worktree-cur': Permission denied\n";
        let err = worktree_not_removed(
            "worktree-cur",
            "git worktree remove".to_string(),
            &out(255, said),
            false,
        );

        let report = err.report().expect("a report");
        assert_eq!(report.kind, ReportKind::WorktreeHalfRemoved);
        assert_eq!(report.name, "worktree-cur");
        assert!(report.fact.is_empty());
        assert!(err.to_string().contains("Permission denied"), "{err}");
    }

    /// git's 128s before anything is deleted (builtin/worktree.c at the
    /// minimum and 2.55): the lock the listing shows, checked first — its
    /// reason never the report's —, then changes, then the rest.
    #[test]
    fn a_removal_git_turned_down_is_told_by_the_lock_and_the_changes() {
        let removal = |said: &str, locked: bool| {
            let err = worktree_not_removed("wt", "git".to_string(), &out(128, said), locked);
            let report = err.report().expect("a report").clone();
            (report.kind, report.fact)
        };
        assert_eq!(
            removal(
                "fatal: cannot remove a locked working tree, lock reason: on a stick\n\
                 use 'remove -f -f' to override or unlock first",
                true
            ),
            (ReportKind::WorktreeLocked, String::new())
        );
        assert_eq!(
            removal(
                "fatal: cannot remove a locked working tree;\n\
                 use 'remove -f -f' to override or unlock first",
                true
            ),
            (ReportKind::WorktreeLocked, String::new())
        );
        assert_eq!(
            removal(
                "fatal: 'C:/t/wt' contains modified or untracked files, use --force to delete it",
                false
            ),
            (ReportKind::WorktreeKept, String::new())
        );
        assert_eq!(
            removal(
                "fatal: working trees containing submodules cannot be moved or removed",
                false
            ),
            (ReportKind::WorktreeRemoveRefused, String::new())
        );
    }

    /// git's words for a place still listed, locked or not, and a branch
    /// that is there afterwards.
    #[test]
    fn an_add_git_turned_down_says_what_it_left() {
        let add = |said: &str, left: Option<&str>| {
            let err = worktree_not_added("wt", "git".to_string(), &out(128, said), left);
            let report = err.report().expect("a report").clone();
            (report.kind, report.fact)
        };
        assert_eq!(
            add(
                "fatal: 'C:/t/wt' is a missing but already registered worktree;\n\
                 use 'add -f' to override, or 'prune' or 'remove' to clear",
                None
            )
            .0,
            ReportKind::WorktreePlaceTaken
        );
        assert_eq!(
            add(
                "fatal: 'C:/t/wt' is a missing but locked worktree;\n\
                 use 'add -f -f' to override, or 'unlock' and 'prune' or 'remove' to clear",
                None
            )
            .0,
            ReportKind::WorktreePlaceTaken
        );
        assert_eq!(
            add(
                "fatal: 'C:/t/wt' is a missing but already registered worktree;",
                Some("topic")
            ),
            (ReportKind::WorktreeBranchLeft, "topic".to_string()),
            "a branch left behind is what the line says"
        );
        assert_eq!(
            add(
                "fatal: 'topic' is already used by worktree at 'C:/t/other'",
                None
            )
            .0,
            ReportKind::WorktreeNotAdded
        );
    }

    /// A lock on the stash's ref or its log, against anything else git
    /// said; an error that is not git's failure goes through as it was.
    #[test]
    fn a_stash_rename_git_turned_down_is_told_by_its_lock() {
        let failed = |stderr: &str| crate::error::GitError::Failed {
            command: "git stash store".to_string(),
            code: 1,
            stderr: stderr.to_string(),
        };
        let kind = |err: crate::error::GitError| err.report().map(|report| report.kind);
        assert_eq!(
            kind(stash_not_renamed(failed(
                "error: update_ref failed for ref 'refs/stash': cannot lock ref 'refs/stash': \
                 Unable to create 'C:/t/.git/refs/stash.lock': File exists."
            ))),
            Some(ReportKind::StashRenameLocked)
        );
        assert_eq!(
            kind(stash_not_renamed(failed(
                "fatal: log for 'stash' only has 1 entries"
            ))),
            Some(ReportKind::StashRenameRefused)
        );
        let other = crate::error::GitError::Rejected {
            message: "could not read the stash 9f4a21c0".to_string(),
        };
        assert_eq!(kind(stash_not_renamed(other)), None);
    }

    /// The screen writes both lines from the kind; the log gets the
    /// sentence alone.
    #[test]
    fn a_withheld_rewrite_names_no_command_and_quotes_nobody() {
        let err = rewrite_off_branch("c74dfaf");

        let report = err.report().expect("a report");
        assert_eq!(report.kind, ReportKind::RewriteOffBranch);
        assert!(report.fact.is_empty());
        assert!(
            !err.to_string().contains("git "),
            "the log holds a sentence and nothing about a command: {err}"
        );
    }

    /// git's own refusals of a `stash apply` (unpack-trees at the minimum):
    /// the two that would overwrite work here say so; a lock says so where
    /// git named it (2.55) — the minimum's silence over one is no lock's; one
    /// that would lose or remove untracked files is left to git's words.
    #[test]
    fn a_carried_refusal_says_overwritten_only_where_git_does() {
        let kind = |stderr: &str| {
            let out = crate::process::GitOutput {
                code: 1,
                stderr: stderr.as_bytes().to_vec(),
                ..Default::default()
            };
            let err = carried_refused("topic", "git stash apply".to_string(), &out);
            err.report().expect("a report").kind
        };
        assert_eq!(
            kind(
                "error: Unable to create 'C:/t/.git/index.lock': File exists.\n\n\
                 Another git process seems to be running in this repository, or the lock file \
                 may be stale\nerror: could not write index"
            ),
            ReportKind::CarriedLocked,
            "2.55's words"
        );
        assert_eq!(
            kind("error: could not write index"),
            ReportKind::CarriedRefused,
            "2.55 over an unmerged index: no lock named"
        );
        assert_eq!(
            kind(
                "error: Your local changes to the following files would be overwritten by merge:\n\ta.txt\n"
            ),
            ReportKind::CarriedInTheWay
        );
        assert_eq!(
            kind(
                "error: The following untracked working tree files would be overwritten by merge:\n\tn.txt\n"
            ),
            ReportKind::CarriedInTheWay
        );
        assert_eq!(
            kind(
                "error: The following untracked working tree files would be removed by merge:\n\tx\n"
            ),
            ReportKind::CarriedRefused
        );
        assert_eq!(kind(""), ReportKind::CarriedRefused);
    }
}
