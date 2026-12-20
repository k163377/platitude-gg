use std::collections::HashSet;
use std::sync::Arc;

use qtbridge::qobject;

use crate::hub::{Feed, HeadMsg, OpProgressMsg, StateMsg, StatusMsg};

use super::qml_register;

// ---------------------------------------------------------------------------
// WorktreeModel: where the tree stands, as one record — HEAD and what
// derives from it, the standing operation, and the last status's counts.
// The one place QML reads HEAD from: other models are told the same report
// (`hub::sink`) but are not a source. `headOid` comes off that report
// (`StateMsg::Head`) and answers detached too; `branchOid` is the tip of the
// branch HEAD is on, empty while detached. The file list itself is a
// NavSectionModel.
// ---------------------------------------------------------------------------

#[derive(Default)]
pub struct WorktreeModel {
    /// The first status snapshot has landed. Counts of zero mean clean only
    /// after this edge; before it they mean no answer yet.
    loaded: bool,
    /// A HEAD report has landed. Before this edge an empty `headOid` means
    /// "not read yet", after it "no commits yet" (`unborn`).
    head_known: bool,
    branch: String,
    /// Commit HEAD is on, branch or not (empty before the first commit).
    head_oid: String,
    detached: bool,
    /// The branch this worktree holds: the one HEAD is on, or while HEAD
    /// is on none the one its rebase or bisect keeps to it — the branch
    /// git itself still counts as this worktree's (`HeadState::kept`).
    /// What the menus' rows name as the current branch (`merge` into it,
    /// `rebase` it, `reset` it, `pull` into it), read off the tree as it
    /// is: a branch renamed outside is named anew under a menu still up
    /// (デザイン規約 §hover「中身が残っていれば字だけ替え」), and a replay's
    /// detached HEAD still names the branch it rewrites. Empty only where
    /// HEAD is on none and nothing holds one. Off HEAD alone, by core's
    /// rule (`TreeStanding::moved`).
    moved_branch: String,
    /// While HEAD is on none, the branch its rebase or bisect keeps, and
    /// which of them keeps it: what the menus' rules read
    /// (`TreeStanding::kept`). Off HEAD alone, with `moved_branch`.
    kept: Option<platitude_core::worktrees::KeptBranch>,
    /// A branch with no commits yet: HEAD is known and names none.
    unborn: bool,
    /// The tip of the branch HEAD is on — `head_oid` on a branch, empty
    /// detached or unborn. What the default selection and HEAD-walking
    /// verbs open on (detached: the newest row).
    branch_oid: String,
    /// The number of the HEAD report in hand (a move, or the first read
    /// after a write — `session::standing`). A write's answer names the
    /// first number a later report can carry, so a report at or above it
    /// looked after the write.
    head_seq: i32,
    /// Whether a remote already has HEAD's commit — the `already pushed`
    /// an amend wears (`SessionEvent::HeadPublished`). False while the
    /// answer in hand is about a commit HEAD has left.
    head_published: bool,
    /// The commit `head_published` answers for.
    head_published_oid: String,
    /// Whether something other than the current branch reaches its tip —
    /// whether a rewrite leaves the old commits drawn or only in the
    /// reflog. False until told: the answer that asks more of the person.
    /// The one input that makes the drop row a count of presses or a
    /// click; a derived value of the record (`StateMsg::HeadReach`) the
    /// session pushes ahead. Asked as the menu opens, the answer would move
    /// the row's `holdPresses` and `AppMenu.leadSeat` would indent every
    /// row again. Headless: `drop-commit` / `drop-commit-go`.
    head_reached_elsewhere: bool,
    /// An answer to `head_reached_elsewhere` has landed. Before this edge
    /// its `false` is "not asked yet", not the answer.
    head_reach_known: bool,
    /// The HEAD report number the last status's counts belong to
    /// (`StatusMsg::head_seq`). Not where HEAD is: after a write the refs
    /// read moves `head_seq` ahead of the status that follows. Read by
    /// claims about the counts — only a status numbered at or above a
    /// write's answer has counted that write's tree.
    status_seq: i32,
    /// Whether `upstream` / `upstream_counts` (and the push reading,
    /// `head_push`, both marks among it) are about the branch the record
    /// names — the last status (`status`) read HEAD on it. Between a move of
    /// HEAD and the status behind it they are blank and the push stands
    /// closed, naming no destination.
    counts_settled: bool,
    /// What the last status said of its branch's standing, shown only while
    /// it is the branch HEAD is on (`settle`).
    upstream: String,
    /// How far that branch stands from it. Level where the upstream has no
    /// ref to count against: a branch whose upstream has no remote-tracking
    /// ref yet compares against nothing (`head_push` says which).
    upstream_counts: platitude_core::AheadBehind,
    /// Whether the `pull` row is greyed: the two sides have diverged, which
    /// is brought together by choosing rebase or merge
    /// (デザイン規約 §取り込んで合流させる). Derived from the counts, so
    /// blank whenever they are.
    pull_blocked: bool,
    /// What the last status read of the push of its branch
    /// (`StatusMsg::push`), shown through `head_push` only while it is the
    /// branch HEAD is on. None where that status carried no reading.
    status_push: Option<platitude_core::remote::StatusPush>,
    op_text: String,
    /// The same operation in git's spelling (`cherry-pick`), for the pill
    /// that says the whole command (デザイン規約 §git 用語のコード表記).
    /// From core, so the pill and the exit card cannot name different
    /// operations.
    op_command: String,
    /// The operation the reasons that wait on it are said from
    /// (`Words.finishStoppedFirst`), in git's spelling: `op_command`, or
    /// `bisect` where bisect stands alone. Read through [`Self::op_name_now`].
    op_name: String,
    /// The second name, when bisect runs alongside something else. A
    /// separate field so the separator is the view's to draw (規約 §余白)
    /// and `op_text` stays empty exactly when nothing runs — what
    /// `opStanding` says.
    ///
    /// No preset holds the two at once: a check builds
    /// `--preset rebase-conflict` with `--at`, runs `git bisect start` in
    /// it and hands it over with `--repo`.
    op_also: String,
    has_conflicts: bool,
    staged_count: i32,
    unstaged_count: i32,
    untracked_count: i32,
    conflict_count: i32,
    /// How many files a `reset --hard` would take
    /// (`status::Counts::hard_reset_takes`) — not the sum of the three
    /// above.
    hard_reset_takes: i32,
    /// Rebase progress; both zero when nothing is stepping. Only a rebase
    /// keeps a count — `op_stepping` is what says whether the operation
    /// steps at all.
    op_step: i32,
    op_steps: i32,
    /// What tells the operation the badge names from another of its kind
    /// (`SessionEvent::StatusLoaded::op_commits`), as one value.
    op_commits: String,
    /// Which stop stands, as the one value the presses counted on it are
    /// held to (`HoldDriver.premise`); empty where none does. An operation
    /// carried on outside, or undone there and begun anew, stops again with
    /// its ways out counted as they were, so this moves with every stop:
    /// with the commits the operation is told apart by (`op_commits`), with
    /// a rebase's step and with HEAD. A cherry-pick and a revert count no
    /// step, and a `--skip` leaves HEAD where it was: their commit is the
    /// one their stop is on. What git calls a commit (`side_theirs`) is no
    /// part of it — no local branch may reach it, and one made or renamed
    /// beside the stop calls the same commit something else.
    ///
    /// HEAD is the status's own: its report (`head_oid`) comes ahead of
    /// the status, and presses dropped at one half of a stop would have
    /// the telling ended by the other (`HoldDriver.noteSpoiled`).
    op_stop: String,
    /// Whether the stopped operation takes `--skip` / `--quit` (all but a
    /// merge, which steps through nothing). Read from the operation, not
    /// the count: only a rebase writes one, and a stepping cherry-pick
    /// would look like a merge.
    op_stepping: bool,
    /// Whether the stopped operation is a merge — the one the commit box
    /// finishes, so its box opens filled in. Not read off `op_text`,
    /// which is a word on screen.
    op_merging: bool,
    /// The message that merge is about to record, split the way the two
    /// boxes hold it. Empty unless a merge is standing.
    op_subject: String,
    op_body: String,
    /// What to call each side of a conflict — read from the operation,
    /// because the two swap over during a rebase (the replayed commits
    /// are "theirs"). Empty where git left nothing to name a side by.
    side_ours: String,
    side_theirs: String,
    /// Whether each side is the branch HEAD is on, the name a row draws in
    /// its own colour (`FileRowMenu`; `TreeStanding::is_current`). Off HEAD
    /// and the status together (`settle`).
    side_ours_current: bool,
    side_theirs_current: bool,
    /// The merge tool git would launch, for the menu row to name. Empty
    /// with none configured — the row becomes the way to set one. Display
    /// only: `conflict::mergetool` resolves the tool itself at launch.
    merge_tool: String,
    /// Staged files whose change says something about its line endings.
    /// The working-tree side is not counted: a commit carries the index.
    eol_staged_count: i32,
    /// Pending files the tree still has to stage that need Git LFS where
    /// git cannot run it — the band's `NO LFS` (`BandStateGroup.qml`). 0
    /// wherever git runs it.
    lfs_needed: i32,
    /// Of those, the paths whose filter is required: `git add` fails on
    /// one (`lfs::Press::Stage`) — the row's `+`, `Stage all` and a
    /// conflicted row's `Mark resolved` grey on it (`Words.lfsStuck`) —,
    /// and a discard cannot copy one: an untracked one's discard only
    /// deletes it, which goes through unrecorded, held in `danger`
    /// (`GitFacts.discardUnrecorded`, デザイン規約 §回数押し).
    not_copied: Vec<String>,
    /// Every pending path git fails a press on for want of Git LFS, its
    /// filter required (`SessionEvent::StatusLoaded::lfs_stuck`): what the
    /// lists below are read against, each press by `lfs::runs_on` on the
    /// row git reported.
    lfs_stuck: Arc<Vec<String>>,
    /// The staged rows whose `−` meets such a path (`lfs::Press::Unstage`):
    /// `restore --staged` goes through and leaves a status git cannot read —
    /// the next one fails cleaning the file —, and `Unstage all`'s `git
    /// reset` fails. Greyed on it (`Words.lfsStuck`).
    unstage_stuck: Vec<String>,
    /// The rows, by key (`<bucket>:<path>`, `encode::file_key`), whose
    /// discard puts content back over such a path
    /// (`lfs::Press::DiscardUnstaged` / `DiscardStaged`): git fails part-way
    /// and leaves it deleted, so the file menu's `Discard` greys
    /// (`menu::Why::LfsStuck`).
    discard_stuck: Vec<String>,
    /// The paths whose stash meets such a path (`lfs::Press::Stash`): a file
    /// row's `stash` of them greys, one of other paths stays (`git stash push
    /// -- <paths>` takes nothing else).
    stash_stuck: Vec<String>,
    /// Whether `reset --hard` would throw away a tracked such path's
    /// changes, which its copy cannot take (`lfs::Press::HardReset`): core
    /// turns it down whatever commit it goes to, so the row greys
    /// (`Words.lfsStuck`). Read off the status before the row is drawn.
    /// What the commit puts back is the commit's, which no status says: a
    /// file it would write through the filter turns the press down as it
    /// runs, nothing moved (`RepoSession::hold_reset`,
    /// `ReportKind::NeedsLfs`), and a commit writing none takes the reset.
    /// So does a tracked change the copy turned out unable to take, for a
    /// reason no status names beforehand (`ReportKind::CopyRefused`).
    ///
    /// An untracked such path survives the reset; where the commit it goes
    /// to holds that path through the filter, git would delete it and fail
    /// writing the commit's file, and the press is turned down as it runs.
    /// Deleted for good only where the commit's own attributes give that
    /// path no `lfs` filter — the copy misses it (`git add` refuses it), and
    /// the record's `Not-copied:` line names it. The row stays `warning` all
    /// the same: do not colour per
    /// destination (user decision — an edge case; ask before changing): it
    /// would take one more git question as the menu opens, wherever an
    /// uncopiable untracked file stands — whether the destination holds
    /// that path, the read core's `session::discard_record::in_the_way`
    /// makes.
    hard_reset_not_copied: bool,
    /// Whether the toolbar's stash meets such a path (`lfs::Press::Stash`):
    /// what the stash standing says (`stash::standing`).
    stash_lfs_stuck: bool,
    /// Whether a conflicted file is such a path: `Mark all resolved` (`git
    /// add` of every conflicted file) fails on it, so it greys
    /// (`Words.lfsStuck`). A conflicted row's own `Mark resolved` reads
    /// `not_copied`.
    conflicts_stuck: bool,
    /// An unstaged change stands that `rebase --continue` turns down: a
    /// tracked file's — git checks with `--ignore-submodules`, so a
    /// gitlink's goes through, its folder gone too (measured on 2.55).
    /// Told off the status (`WorktreeStatus::gitlinks`).
    unstaged_besides_gitlinks: bool,
    /// File-list rows of each change kind, for the graph's uncommitted row
    /// (`status::Kinds`), off this status at no git of its own. Conflicts
    /// are `conflict_count`.
    wip_added: i32,
    wip_modified: i32,
    wip_deleted: i32,
    wip_renamed: i32,
    wip_copied: i32,
    /// What the worktree lets a stash do — `unborn` / `conflicts` /
    /// `clean` / `ready` (`platitude_core::stash::standing`). Empty until
    /// `loaded`, like every count here.
    stash_standing: String,
    /// Why git takes no stash of this tree, in the menus' reasons
    /// (`menu::stash_why`'s word, `Words.menuWhy`): what the toolbar's
    /// button and a file row's `stash` both say. Empty where git takes one.
    stash_why: String,
    /// Whether a move has to clear the way first — an operation standing
    /// or unmerged paths (`platitude_core::offers::moves_blocked`). What
    /// `RepoPage.standsInTheWay` reads, less the consent already given, and
    /// the switch row's `!` through the standing (`TreeStanding::moves_blocked`).
    moves_blocked: bool,
    /// Whether putting the standing operation down costs anything, and
    /// the command the blocked-move question opens with — `rebase --abort`
    /// where it does, `stash` elsewhere (`offers::leaving_undoes` /
    /// `offers::leave_code`).
    leave_undoes: bool,
    leave_code: String,
    /// Whether the exit card's `--skip` loses nothing: the stop is on a
    /// commit that came out empty (`offers::skip_is_free`).
    op_skip_free: bool,
    /// Whether the standing rebase stopped on purpose at an `edit` step —
    /// a stop as clean as the empty one, told apart by git's own marker
    /// (`integrate::RebaseStop`). The exit card's words and its `--skip`'s
    /// cost both turn on it.
    op_editing: bool,
    /// The commit that stop left HEAD on, full hex (empty where git wrote
    /// none). Not the todo's id, which names no findable commit once a
    /// step before `edit` rewrote history (`integrate::RebaseStop::oid`).
    op_edit_oid: String,
    /// Bumped when a status moves any of the four bucket counts — what
    /// "somebody moved the tree" is read off, so this window's own poll
    /// answer (no count moved) does not re-read an open diff. The counts
    /// are per file: a second hunk staged out of a file already on both
    /// sides moves none of them. This window's own press is re-read at its
    /// answer (`ops::DiffReread`); one made elsewhere, by the page's tick on
    /// the open file (`RepoPage.pollDiff`). Counted off the status git
    /// reported, never off the stage presses drawn over it: the tree has not
    /// moved until git has moved it.
    tree_revision: i32,
    /// Whether this status leaves the synthetic worktree row at the
    /// head of the graph (`platitude_core::graph::wip_row_stands`). The
    /// graph answers the same one read behind, so a reader comparing the
    /// two (`GraphModel::wip_row`) can tell the picture is still arriving.
    wip_row_stands: bool,
    /// The counts `tree_revision` last spoke for; `None` before the
    /// first status, which always counts as movement.
    seen_counts: Option<(i32, i32, i32, i32)>,
    /// Bumped when what the menus read of the tree (`reading`) moves —
    /// what a menu standing follows (`RepoPage.menuReadRevision`), so a
    /// poll that moved nothing stands nothing again. Never reset: a
    /// binding reads a change of value, and a count that restarted could
    /// land on the value it held.
    reading_revision: i32,
    /// The reading `reading_revision` last spoke for.
    seen_reading: Option<crate::encode::TreeReading>,
    /// The counts of the last status, kept for the answers derived from
    /// them and from HEAD together (`settle`): a HEAD report can land
    /// between two statuses, and the stash standing has to follow it. Drawn
    /// with the stage presses still out over it, as the lists draw their
    /// rows (`tally`).
    counts: platitude_core::status::Counts,
    /// The last status as git reported it, its line-ending marks and when it
    /// looked: what the counts are drawn from, with the stage presses out over
    /// it (`ops::StageAhead`), and drawn from again as those move
    /// (`restage`). Shared with the session and the bucket lists
    /// (`StatusMsg::status`).
    status: Arc<platitude_core::status::WorktreeStatus>,
    status_marks: Arc<Vec<platitude_core::session::EolMark>>,
    status_looked: u64,
    /// The last status's standing operation, kept for the same reason.
    op_state: platitude_core::opstate::OpState,
    feed: Option<Arc<Feed<StateMsg>>>,
    /// The badge's word and count, on a faster tick than the feed above
    /// (`Feeds::op_progress`). Both carry the badge and neither arrives in
    /// the order it looked — a status reads the count after its whole
    /// `git status`, and a tick taken meanwhile lands first — so whichever
    /// looked last holds it (`badge_looked`).
    progress_feed: Option<Arc<Feed<OpProgressMsg>>>,
    /// The `looked` stamp of the read the badge's word and count came from.
    badge_looked: u64,
    tab_id: i32,
}

#[qobject(ConvertToCamelCase, NoQmlElement)]
impl WorktreeModel {
    qproperty!("loaded", Member = loaded, Notify = changed);
    qproperty!("headKnown", Member = head_known, Notify = changed);
    qproperty!("branch", Member = branch, Notify = changed);
    qproperty!("headOid", Member = head_oid, Notify = changed);
    qproperty!("detached", Member = detached, Notify = changed);
    qproperty!("movedBranch", Member = moved_branch, Notify = changed);
    qproperty!("unborn", Member = unborn, Notify = changed);
    qproperty!("branchOid", Member = branch_oid, Notify = changed);
    qproperty!("headSeq", Member = head_seq, Notify = changed);
    qproperty!("headPublished", Member = head_published, Notify = changed);
    qproperty!(
        "headReachedElsewhere",
        Member = head_reached_elsewhere,
        Notify = changed
    );
    qproperty!(
        "headReachKnown",
        Member = head_reach_known,
        Notify = changed
    );
    qproperty!("statusSeq", Member = status_seq, Notify = changed);
    qproperty!("upstream", Member = upstream, Notify = changed);
    qproperty!("pullBlocked", Member = pull_blocked, Notify = changed);
    qproperty!("opText", Member = op_text, Notify = changed);
    // An operation stands (`offers::op_stands`, the rule
    // `TreeStanding::op_standing` reads) — what the exit card, the band
    // and the commit box stand on, and the edge the WIP face leaves on.
    qproperty!("opStanding", Read = op_standing, Notify = changed);
    fn op_standing(&self) -> bool {
        platitude_core::offers::op_stands(&self.op_text)
    }
    // What HEAD is called where a press lands on it (the Commit button's
    // chip, the exit card's `merge --abort`): its branch, or git's own
    // `HEAD` while detached — naming nothing would read as "somewhere".
    qproperty!("headCalled", Read = head_called, Notify = changed);
    fn head_called(&self) -> String {
        if self.detached {
            "HEAD".to_string()
        } else {
            self.branch.clone()
        }
    }
    qproperty!("opCommand", Member = op_command, Notify = changed);
    qproperty!("opName", Read = op_name_now, Notify = changed);
    qproperty!("opAlso", Member = op_also, Notify = changed);
    qproperty!("hasConflicts", Member = has_conflicts, Notify = changed);
    qproperty!("stagedCount", Member = staged_count, Notify = changed);
    qproperty!("unstagedCount", Member = unstaged_count, Notify = changed);
    qproperty!("untrackedCount", Member = untracked_count, Notify = changed);
    qproperty!("conflictCount", Member = conflict_count, Notify = changed);
    qproperty!(
        "hardResetTakes",
        Member = hard_reset_takes,
        Notify = changed
    );
    qproperty!("opStep", Member = op_step, Notify = changed);
    qproperty!("opSteps", Member = op_steps, Notify = changed);
    qproperty!("opStop", Member = op_stop, Notify = changed);
    qproperty!("opStepping", Member = op_stepping, Notify = changed);
    qproperty!("opMerging", Member = op_merging, Notify = changed);
    qproperty!("opSubject", Member = op_subject, Notify = changed);
    qproperty!("opBody", Member = op_body, Notify = changed);
    qproperty!("sideOurs", Member = side_ours, Notify = changed);
    qproperty!("sideTheirs", Member = side_theirs, Notify = changed);
    qproperty!(
        "sideOursCurrent",
        Member = side_ours_current,
        Notify = changed
    );
    qproperty!(
        "sideTheirsCurrent",
        Member = side_theirs_current,
        Notify = changed
    );
    qproperty!("mergeTool", Member = merge_tool, Notify = changed);
    qproperty!(
        "eolStagedCount",
        Member = eol_staged_count,
        Notify = changed
    );
    qproperty!("lfsNeeded", Member = lfs_needed, Notify = changed);
    qproperty!("notCopied", Member = not_copied, Notify = changed);
    qproperty!("unstageStuck", Member = unstage_stuck, Notify = changed);
    qproperty!("conflictsStuck", Member = conflicts_stuck, Notify = changed);
    qproperty!(
        "hardResetNotCopied",
        Member = hard_reset_not_copied,
        Notify = changed
    );
    qproperty!(
        "unstagedBesideGitlinks",
        Member = unstaged_besides_gitlinks,
        Notify = changed
    );
    qproperty!("wipAdded", Member = wip_added, Notify = changed);
    qproperty!("wipModified", Member = wip_modified, Notify = changed);
    qproperty!("wipDeleted", Member = wip_deleted, Notify = changed);
    qproperty!("wipRenamed", Member = wip_renamed, Notify = changed);
    qproperty!("wipCopied", Member = wip_copied, Notify = changed);
    qproperty!("stashStanding", Member = stash_standing, Notify = changed);
    qproperty!("stashWhy", Member = stash_why, Notify = changed);
    qproperty!("movesBlocked", Member = moves_blocked, Notify = changed);
    qproperty!("leaveUndoes", Member = leave_undoes, Notify = changed);
    qproperty!("leaveCode", Member = leave_code, Notify = changed);
    qproperty!("opSkipFree", Member = op_skip_free, Notify = changed);
    qproperty!("opEditing", Member = op_editing, Notify = changed);
    qproperty!("opEditOid", Member = op_edit_oid, Notify = changed);
    qproperty!("treeRevision", Member = tree_revision, Notify = changed);
    qproperty!("wipRowStands", Member = wip_row_stands, Notify = changed);
    // The fields above the menus read, as one value (`encode::TreeReading`)
    // — built as it is read, from the fields, and behind a getter: a value
    // QML wrote would not reach Rust (`encode::tests::wire_qml`). Kept in a `var`
    // property, a read is what the property held then
    // (`RepoPage.treeAtAsk`). Read as a menu opens or stands again, never by
    // a binding: it carries `notCopied`, as long as the pending files a
    // discard cannot copy — a menu standing follows `readingRevision`.
    qproperty!("reading", Read = reading, Notify = changed);
    qproperty!(
        "readingRevision",
        Member = reading_revision,
        Notify = changed
    );

    fn reading(&self) -> crate::encode::Reading {
        crate::encode::Reading::new(self.tree_reading())
    }

    // The part of it core's rules read, and no list: what a binding that
    // follows the tree reads (`RepoPage.messageEdit`), and a press on a ref.
    qproperty!("standing", Read = standing, Notify = changed);

    fn standing(&self) -> crate::encode::Standing {
        crate::encode::Standing::new(self.tree_standing())
    }

    // The stopped operation by name, off whichever of the two that make it
    // stand landed first (`offers::TreeStanding`): the badge's status, or
    // HEAD's reading of the branch a rebase or bisect keeps. Empty while
    // nothing stands.
    fn op_name_now(&self) -> String {
        if self.op_name.is_empty() {
            self.kept
                .as_ref()
                .map_or("", |kept| kept.by.as_str())
                .to_string()
        } else {
            self.op_name.clone()
        }
    }

    // The push of the branch HEAD is on (`remote::HeadPush`), as one value
    // the toolbar's push slots take (`PublishFlow`); built as it is read.
    qproperty!("headPush", Read = head_push, Notify = changed);

    fn head_push(&self) -> crate::encode::One<platitude_core::remote::HeadPush> {
        crate::encode::One::new(self.head_push_now())
    }

    // How far the branch HEAD is on stands from its upstream, as the last
    // status read it (`upstream_counts`) — one record (`encode::counts`),
    // built as it is read.
    qproperty!("upstreamCounts", Read = upstream_counts, Notify = changed);

    fn upstream_counts(&self) -> crate::encode::One<platitude_core::AheadBehind> {
        crate::encode::One::new(self.upstream_counts)
    }

    // Said for every status drained, whether or not a row moved — the one
    // to wait on for "the status was read" (`NavSectionModel.changed` is
    // said only when its rows change) — and where the counts are drawn
    // again with the stage presses in them (`restage`), which reads
    // nothing: a read is told apart by `tree_revision` moving.
    #[qsignal]
    fn changed(&mut self);

    #[qslot]
    fn attach(&mut self, tab_id: i32) {
        self.tab_id = tab_id;
        let consumer = crate::hub::Wake::drain(self, Self::drain);
        self.feed = crate::hub::attach_feed(tab_id, |f| &f.status, consumer);
        let consumer = crate::hub::Wake::drain(self, Self::drain);
        self.progress_feed = crate::hub::attach_feed(tab_id, |f| &f.op_progress, consumer);
    }

    /// The tab now stands in another worktree (`Hub::restand_tab`):
    /// every answer here was the old worktree's, so all of it goes back to
    /// before the first status — `loaded` included, so the counts do not
    /// read as clean before the new status lands. The feeds and the tab
    /// are kept: the next session pushes to the same ones.
    #[qslot]
    fn restand(&mut self) {
        self.forget_the_worktree();
        self.changed();
    }

    /// The stage presses out over this tree moved (`RepoTab.stagingSeq`):
    /// the counts — the Commit button's file count among them — follow the
    /// rows the lists now draw, on the same turn.
    #[qslot]
    fn restage(&mut self) {
        if self.loaded && self.tally() {
            self.settle();
            self.tell_drawn();
            self.changed();
        }
    }
}

impl WorktreeModel {
    fn drain(&mut self) {
        let progressed = self.drain_progress();
        let Some(feed) = self.feed.clone() else {
            if progressed {
                self.changed();
            }
            return;
        };
        let arrived = self.absorb(feed.drain());
        if arrived || progressed {
            self.changed();
        }
    }

    /// Where the tree stands, as core's rules read it.
    fn tree_standing(&self) -> platitude_core::offers::TreeStanding {
        platitude_core::offers::TreeStanding {
            branch: self.branch.clone(),
            detached: self.detached,
            head_oid: self.head_oid.clone(),
            op_text: self.op_text.clone(),
            op_editing: self.op_editing,
            moves_blocked: self.moves_blocked,
            upstream: self.upstream.clone(),
            upstream_counted: self.counts_settled && self.status.upstream_counts.is_some(),
            upstream_here: matches!(
                self.head_push_now(),
                platitude_core::remote::HeadPush::Read(head) if head.status.upstream_here()
            ),
            diverged: self.pull_blocked,
            kept: self.kept.clone(),
        }
    }

    /// The push of the branch HEAD is on: the last status's reading of it,
    /// none — the branch's own mark among it — until that status is about
    /// this branch (`HeadPush::of`).
    fn head_push_now(&self) -> platitude_core::remote::HeadPush {
        let head = if self.detached {
            ""
        } else {
            self.branch.as_str()
        };
        platitude_core::remote::HeadPush::of(
            head,
            self.unborn,
            &self.status,
            self.status_push.as_ref(),
        )
    }

    /// That, and what the menus' rows draw beside it.
    fn tree_reading(&self) -> crate::encode::TreeReading {
        crate::encode::TreeReading {
            standing: self.tree_standing(),
            op_name: self.op_name_now(),
            conflict_count: self.conflict_count,
            unborn: self.unborn,
            hard_reset_takes: self.hard_reset_takes,
            hard_reset_not_copied: self.hard_reset_not_copied,
            head_reached_elsewhere: self.head_reached_elsewhere,
            stash_standing: self.stash_standing.clone(),
            not_copied: self.not_copied.clone(),
            discard_stuck: self.discard_stuck.clone(),
            stash_stuck: self.stash_stuck.clone(),
        }
    }

    /// Back to before the first read, for [`WorktreeModel::restand`]:
    /// every field but the tab and the two feeds — a field added to this
    /// model belongs here too.
    ///
    /// Written out, not `*self = Self::default()`: the bridge deletes the
    /// QObject when the value it is keyed to is dropped, and the next slot
    /// call aborts with "No proxy" (qtbridge `QObjectHolder`).
    fn forget_the_worktree(&mut self) {
        self.loaded = false;
        self.head_known = false;
        self.branch = String::new();
        self.head_oid = String::new();
        self.detached = false;
        self.moved_branch = String::new();
        self.kept = None;
        self.unborn = false;
        self.branch_oid = String::new();
        self.head_seq = 0;
        self.head_published = false;
        self.head_published_oid = String::new();
        self.head_reached_elsewhere = false;
        self.head_reach_known = false;
        self.status_seq = 0;
        self.counts_settled = false;
        self.upstream = String::new();
        self.upstream_counts = platitude_core::AheadBehind::default();
        self.pull_blocked = false;
        self.status_push = None;
        self.op_text = String::new();
        self.op_command = String::new();
        self.op_name = String::new();
        self.op_also = String::new();
        self.has_conflicts = false;
        self.staged_count = 0;
        self.unstaged_count = 0;
        self.untracked_count = 0;
        self.conflict_count = 0;
        self.hard_reset_takes = 0;
        self.op_step = 0;
        self.op_steps = 0;
        self.op_commits = String::new();
        self.op_stop = String::new();
        self.op_stepping = false;
        self.op_merging = false;
        self.op_subject = String::new();
        self.op_body = String::new();
        self.side_ours = String::new();
        self.side_theirs = String::new();
        self.side_ours_current = false;
        self.side_theirs_current = false;
        self.merge_tool = String::new();
        self.eol_staged_count = 0;
        self.lfs_needed = 0;
        self.not_copied = Vec::new();
        self.lfs_stuck = Arc::default();
        self.unstage_stuck = Vec::new();
        self.discard_stuck = Vec::new();
        self.stash_stuck = Vec::new();
        self.hard_reset_not_copied = false;
        self.stash_lfs_stuck = false;
        self.conflicts_stuck = false;
        self.unstaged_besides_gitlinks = false;
        self.wip_added = 0;
        self.wip_modified = 0;
        self.wip_deleted = 0;
        self.wip_renamed = 0;
        self.wip_copied = 0;
        self.stash_standing = String::new();
        self.stash_why = String::new();
        self.moves_blocked = false;
        self.leave_undoes = false;
        self.leave_code = String::new();
        self.op_skip_free = false;
        self.op_editing = false;
        self.op_edit_oid = String::new();
        self.tree_revision = 0;
        self.wip_row_stands = false;
        self.seen_counts = None;
        self.seen_reading = None;
        self.counts = platitude_core::status::Counts::default();
        self.status = Arc::default();
        self.status_marks = Arc::default();
        self.status_looked = 0;
        self.op_state = platitude_core::opstate::OpState::default();
        self.badge_looked = 0;
        // Before the hub lets the old session go (`TabsModel::stand_at`):
        // the hub keeps where HEAD was drawn for the writes still out there.
        crate::hub::tree_forgotten(self.tab_id, self.tree_standing(), self.head_push_now());
    }

    /// Folds in the feed's batch in the session's order, so a status never
    /// lands ahead of the HEAD report it was read beside. Answers whether
    /// anything arrived; derived answers are settled once at the end
    /// (`settle`).
    pub(crate) fn absorb(&mut self, batch: Vec<StateMsg>) -> bool {
        let mut arrived = false;
        for msg in batch {
            arrived = true;
            match msg {
                StateMsg::Head(head) => self.take_head(head),
                StateMsg::Status(status) => self.take_status(*status),
                StateMsg::HeadPublished { oid_hex, published } => {
                    self.head_published_oid = oid_hex;
                    self.head_published = published;
                }
                StateMsg::HeadReach { reached_elsewhere } => {
                    self.head_reached_elsewhere = reached_elsewhere;
                    self.head_reach_known = true;
                }
            }
        }
        if arrived {
            self.settle();
            self.tell_drawn();
        }
        arrived
    }

    /// What the screen is about to show — where HEAD stands, which the
    /// doors rely on (`hub::drawn_tree`), and the reading a menu raised
    /// under a write out stands on (`hub::drawn_reading`) — and its
    /// branch's push, which the toolbar's push sends by
    /// (`hub::head_push_spec`). After a status lands and after the stage
    /// presses out redraw the counts (`restage`): the copy is what
    /// `reading` would read.
    fn tell_drawn(&mut self) {
        let reading = self.tree_reading();
        crate::hub::tree_drawn(self.tab_id, reading.clone(), self.head_push_now());
        if self.seen_reading.as_ref() != Some(&reading) {
            self.seen_reading = Some(reading);
            self.reading_revision = self.reading_revision.wrapping_add(1);
        }
    }

    fn take_head(&mut self, head: HeadMsg) {
        self.head_oid = crate::encode::oid_text(head.oid);
        self.kept = head.kept;
        self.branch = head.branch;
        self.detached = head.detached;
        self.moved_branch = self
            .tree_standing()
            .moved()
            .map(|moved| moved.name().to_owned())
            .unwrap_or_default();
        self.head_seq = i32::try_from(head.seq).unwrap_or(i32::MAX);
    }

    fn take_status(&mut self, msg: StatusMsg) {
        let StatusMsg {
            status,
            head_seq,
            looked,
            op_state,
            progress,
            op_commits,
            sides,
            op_message,
            merge_tool,
            push,
            eol_marks,
            lfs_needed,
            not_copied,
            lfs_stuck,
            stop,
        } = msg;
        self.side_ours = sides.ours;
        self.loaded = true;
        self.side_theirs = sides.theirs;
        self.merge_tool = merge_tool;
        self.lfs_needed = i32::try_from(lfs_needed).unwrap_or(i32::MAX);
        self.not_copied = not_copied.as_ref().clone();
        self.lfs_stuck = lfs_stuck;
        // HEAD is not read off here — it has its own message, ahead of
        // this one (`StateMsg::Head`). Kept: which report and branch the
        // counts were read with (`settle`).
        self.status_seq = i32::try_from(head_seq).unwrap_or(i32::MAX);
        self.status_push = push;
        self.wip_row_stands = platitude_core::graph::wip_row_stands(&status, &op_state);
        self.op_state = op_state;
        self.op_editing = stop.editing;
        self.op_edit_oid = stop.oid;
        // Off git's own status: a press drawn over it has moved nothing yet
        // (`tree_revision`).
        let reported = platitude_core::status::Counts::of(&status);
        let tally = (
            reported.staged as i32,
            reported.unstaged as i32,
            reported.untracked as i32,
            reported.conflicted as i32,
        );
        if self.seen_counts != Some(tally) {
            self.seen_counts = Some(tally);
            self.tree_revision += 1;
        }
        self.status = status;
        self.status_marks = eol_marks;
        self.status_looked = looked;
        if crate::harness::memprobe::enabled() {
            // Held beside each bucket list's (`nav-*-all`): the counts draw
            // from it as the presses move (`restage`).
            crate::harness::memprobe::note_bytes(
                "worktree-status",
                self.tab_id,
                crate::hub::own_status_bytes(&self.status),
                self.status.items.len(),
            );
        }
        crate::hub::status_drawn(self.tab_id, crate::ops::Reader::Counts, looked);
        self.tally();
        // The badge goes to whichever read looked last (`badge_looked`). Only
        // the badge: `op_state` and the stop above stay this status's, so
        // after a tick that looked later they can stand behind it until the
        // next status. The tick runs only while a replaying write is out.
        if looked >= self.badge_looked {
            self.badge_looked = looked;
            self.settle_op(&op_state, &op_message);
            (self.op_step, self.op_steps) = match progress {
                Some(p) => (p.current as i32, p.total as i32),
                None => (0, 0),
            };
            self.op_commits = op_commits;
        }
    }

    /// Counts the rows the lists draw — the status git reported, with the
    /// stage presses still out over it (`hub::status_picture`) — into the
    /// counts, the kinds and the staged line-ending marks. Answers whether any
    /// of them moved; what derives from them with HEAD is `settle`'s.
    fn tally(&mut self) -> bool {
        use platitude_core::status::{Counts, Kinds};
        let picture = crate::hub::status_picture(
            self.tab_id,
            self.status_looked,
            &self.status,
            &self.status_marks,
        );
        let (status, marks) = match &picture {
            Some(picture) => (&picture.status, picture.marks.as_slice()),
            None => (self.status.as_ref(), self.status_marks.as_slice()),
        };
        let eol_staged =
            i32::try_from(marks.iter().filter(|m| m.staged).count()).unwrap_or(i32::MAX);
        let stuck = LfsStuck::of(status, &self.lfs_stuck);
        let conflicts = status.has_conflicts();
        let kinds = Kinds::of(status);
        let counts = Counts::of(status);
        let unstaged_files = unstaged_besides_gitlinks(status);
        let before = self.tallied();
        let lists_moved = (&self.unstage_stuck, &self.discard_stuck, &self.stash_stuck)
            != (&stuck.unstage, &stuck.discard, &stuck.stash_paths);
        self.eol_staged_count = eol_staged;
        self.hard_reset_not_copied = stuck.hard_reset;
        self.stash_lfs_stuck = stuck.stash;
        self.conflicts_stuck = stuck.conflicts;
        self.unstage_stuck = stuck.unstage;
        self.discard_stuck = stuck.discard;
        self.stash_stuck = stuck.stash_paths;
        self.unstaged_besides_gitlinks = unstaged_files;
        self.has_conflicts = conflicts;
        self.wip_added = kinds.added as i32;
        self.wip_modified = kinds.modified as i32;
        self.wip_deleted = kinds.deleted as i32;
        self.wip_renamed = kinds.renamed as i32;
        self.wip_copied = kinds.copied as i32;
        self.staged_count = counts.staged as i32;
        self.unstaged_count = counts.unstaged as i32;
        self.untracked_count = counts.untracked as i32;
        self.conflict_count = counts.conflicted as i32;
        self.hard_reset_takes = counts.hard_reset_takes() as i32;
        self.counts = counts;
        lists_moved || before != self.tallied()
    }

    /// What `tally` writes, as one value to tell a move by — the stuck
    /// rows' lists aside, which `tally` holds against the new ones itself.
    fn tallied(&self) -> (platitude_core::status::Counts, [i32; 6], [bool; 5]) {
        (
            self.counts,
            [
                self.wip_added,
                self.wip_modified,
                self.wip_deleted,
                self.wip_renamed,
                self.wip_copied,
                self.eol_staged_count,
            ],
            [
                self.hard_reset_not_copied,
                self.stash_lfs_stuck,
                self.conflicts_stuck,
                self.unstaged_besides_gitlinks,
                self.has_conflicts,
            ],
        )
    }

    /// The answers derived from HEAD and the last status together —
    /// settled once per drain, after both have been taken, so neither
    /// can be read against the other's previous value.
    fn settle(&mut self) {
        self.head_known = self.head_seq > 0;
        self.unborn = self.head_known && self.head_oid.is_empty();
        self.branch_oid = if self.detached {
            String::new()
        } else {
            self.head_oid.clone()
        };
        let stash = platitude_core::stash::standing(
            self.head_oid.is_empty(),
            &self.counts,
            self.stash_lfs_stuck,
        );
        self.stash_standing = stash.as_str().to_string();
        self.stash_why = platitude_core::menu::stash_why(stash)
            .map_or("", platitude_core::menu::Why::word)
            .to_string();
        self.moves_blocked = platitude_core::offers::moves_blocked(&self.op_state, &self.counts);
        let in_progress = platitude_core::integrate::InProgress::from_state(&self.op_state);
        self.leave_undoes = platitude_core::offers::leaving_undoes(in_progress);
        self.leave_code = platitude_core::offers::leave_code(in_progress).to_string();
        self.op_skip_free = platitude_core::offers::skip_is_free(&self.counts, self.op_editing);
        if self.head_published_oid != self.head_oid {
            self.head_published = false;
        }
        self.counts_settled =
            self.loaded && self.status.branch_head.as_deref().unwrap_or_default() == self.branch;
        if self.counts_settled {
            self.upstream = self.status.upstream.clone().unwrap_or_default();
            // Level for "nothing to count against", as the row draws it.
            let upstream = self.status.upstream_counts;
            self.upstream_counts = upstream.unwrap_or_default();
            self.pull_blocked = upstream.is_some_and(platitude_core::AheadBehind::is_diverged);
        } else {
            self.upstream.clear();
            self.upstream_counts = platitude_core::AheadBehind::default();
            self.pull_blocked = false;
        }
        let standing = self.tree_standing();
        self.side_ours_current = standing.is_current(&self.side_ours);
        self.side_theirs_current = standing.is_current(&self.side_theirs);
        self.note_stop();
    }

    /// Settles the stop on screen: the value the presses counted on it are
    /// held to (`op_stop`), and the stop, or none, a press git would have act
    /// on whatever stands holds its write to as it runs, which the hub keeps
    /// (`hub::drawn_stop`).
    fn note_stop(&mut self) {
        self.op_stop = self.stop_now();
        crate::hub::stop_drawn(
            self.tab_id,
            platitude_core::integrate::StopSeen::of(
                &self.op_command,
                u32::try_from(self.op_step).unwrap_or(0),
                self.op_commits.clone(),
            ),
        );
    }

    /// The stop on screen as `op_stop` spells it.
    fn stop_now(&self) -> String {
        if self.op_command.is_empty() {
            return String::new();
        }
        format!(
            "{}\n{}\n{}\n{}",
            self.op_command,
            self.op_step,
            crate::encode::oid_text(self.status.branch_oid),
            self.op_commits,
        )
    }

    /// The badge, dropped where a read that looked later is already on
    /// screen. Answers whether it moved.
    ///
    /// Only the badge's word and count, and which operation they are of,
    /// move here (`RepoSession::refresh_op_progress`), the word through the
    /// same `settle_op` as a status, so the words are decided in one place.
    /// "Nothing standing" is ignored — the status after the write ends the
    /// badge: the tick runs only while a replay is out, and one taken before
    /// git writes its first marker would blink the badge as it comes up.
    fn drain_progress(&mut self) -> bool {
        let Some(feed) = self.progress_feed.clone() else {
            return false;
        };
        let Some(OpProgressMsg {
            op_state,
            progress: Some(progress),
            op_commits,
            looked,
        }) = feed.drain().pop()
        else {
            return false;
        };
        if looked < self.badge_looked {
            return false;
        }
        self.badge_looked = looked;
        let (step, steps) = (
            i32::try_from(progress.current).unwrap_or(i32::MAX),
            i32::try_from(progress.total).unwrap_or(i32::MAX),
        );
        // Both words: bisect's second name can move while the first has
        // not.
        let said = (self.op_text.clone(), self.op_also.clone());
        self.settle_op(&op_state, "");
        let moved = (self.op_step, self.op_steps) != (step, steps)
            || self.op_commits != op_commits
            || (self.op_text.as_str(), self.op_also.as_str()) != (said.0.as_str(), said.1.as_str());
        (self.op_step, self.op_steps) = (step, steps);
        self.op_commits = op_commits;
        self.note_stop();
        moved
    }

    /// The operation banner's fields, off the op state in one place.
    ///
    /// One name, from `InProgress::from_state` (what the continuations act
    /// on): a rebase stopped on a pick writes CHERRY_PICK_HEAD too, and
    /// naming both flags would call one rebase two operations.
    fn settle_op(&mut self, op_state: &platitude_core::opstate::OpState, op_message: &str) {
        use platitude_core::integrate::InProgress;
        let mut ops: Vec<&str> = Vec::new();
        self.op_command = InProgress::from_state(op_state)
            .map(InProgress::command)
            .unwrap_or_default()
            .to_string();
        if let Some(op) = InProgress::from_state(op_state) {
            ops.push(match op {
                InProgress::Rebase => "REBASING",
                InProgress::Merge => "MERGING",
                InProgress::CherryPick => "CHERRY-PICKING",
                InProgress::Revert => "REVERTING",
            });
        }
        // Bisect alone runs alongside, and so can share the line.
        if op_state.bisecting {
            ops.push("BISECTING");
        }
        self.op_name = match InProgress::from_state(op_state) {
            Some(op) => op.command(),
            None if op_state.bisecting => platitude_core::worktrees::Keeper::Bisect.as_str(),
            None => "",
        }
        .to_string();
        let mut named = ops.into_iter();
        self.op_text = named.next().unwrap_or_default().to_string();
        self.op_also = named.next().unwrap_or_default().to_string();
        self.op_stepping = !matches!(
            InProgress::from_state(op_state),
            None | Some(InProgress::Merge)
        );
        self.op_merging = InProgress::from_state(op_state) == Some(InProgress::Merge);
        (self.op_subject, self.op_body) = platitude_core::commit::split_message(op_message);
    }
}

/// What the presses on pending files meet of the paths git fails them on
/// for want of Git LFS (`WorktreeModel::lfs_stuck`), each by `lfs::runs_on`
/// on the row git reported.
#[derive(Default)]
struct LfsStuck {
    /// `reset --hard` would throw one's changes away uncopied.
    hard_reset: bool,
    /// The toolbar's stash, the whole tree's, fails on one.
    stash: bool,
    /// A conflicted file is one: `Mark all resolved` fails on it.
    conflicts: bool,
    /// The staged rows whose `−` and `Unstage all` meet one.
    unstage: Vec<String>,
    /// The rows, by key, whose discard meets one.
    discard: Vec<String>,
    /// The paths whose own stash meets one: `stash push -- <path>` takes a
    /// staged rename's new name alone, leaving the old name where it is
    /// (measured on 2.55).
    stash_paths: Vec<String>,
}

impl LfsStuck {
    fn of(status: &platitude_core::status::WorktreeStatus, lfs_stuck: &[String]) -> Self {
        use crate::encode::{Routing, file_key};
        use platitude_core::lfs::{Press, runs_on};
        use platitude_core::status::StatusItem;
        let mut stuck = Self::default();
        if lfs_stuck.is_empty() {
            return stuck;
        }
        // A set, not a scan: both lists can run to every pending file.
        let refused: HashSet<&str> = lfs_stuck.iter().map(String::as_str).collect();
        let meets = |press, item| runs_on(press, item).any(|path| refused.contains(path));
        for item in &status.items {
            stuck.hard_reset |= meets(Press::HardReset, item);
            stuck.stash |= meets(Press::Stash, item);
            stuck.conflicts |=
                matches!(item, StatusItem::Unmerged { .. }) && meets(Press::Stage, item);
            let path = item.path();
            if meets(Press::Unstage, item) {
                stuck.unstage.push(path.to_string());
            }
            for (press, routing) in [
                (Press::DiscardUnstaged, Routing::Unstaged),
                (Press::DiscardStaged, Routing::Staged),
            ] {
                if meets(press, item) {
                    stuck.discard.push(file_key(routing.word(), path));
                }
            }
            if runs_on(Press::Stash, item).any(|hit| hit == path && refused.contains(hit)) {
                stuck.stash_paths.push(path.to_string());
            }
        }
        stuck
    }
}

/// Whether an unstaged change stands that `rebase --continue` turns down
/// (`WorktreeModel::unstaged_besides_gitlinks`): any but a gitlink's.
fn unstaged_besides_gitlinks(status: &platitude_core::status::WorktreeStatus) -> bool {
    if status.gitlinks.is_empty() {
        return status.unstaged().next().is_some();
    }
    let gitlinks: HashSet<&str> = status.gitlinks.iter().map(String::as_str).collect();
    status
        .unstaged()
        .any(|item| !gitlinks.contains(item.path()))
}

qml_register!(WorktreeModel, "WorktreeModel", singleton = false);

#[cfg(test)]
mod tests;
