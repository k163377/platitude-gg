//! The whole of what QML sees of `RepoTab`, and as short as this file
//! gets without a redesign.
//!
//! The `#[qobject]` block cannot be divided (structure.md §分割), so what
//! is left is the face — `qproperty!`, slot and signal signatures, and
//! their doc — over bodies that shape their arguments and forward once,
//! some raising the notify for what they moved. Every body that could be
//! delegated has been: the feed's answers and the reads of one answer to
//! `drain`, staging and discard to `ops_stage`, merges, rebases, pulls and
//! their conflicts to `ops_conflict`, stash pushes, the remote and
//! signature questions and every push that writes its id down to
//! `ops_remote`, attaching the feed, config (a branch's upstream too) and
//! the remote-name lookups to `ops_config`, deletes to `ops_delete`,
//! standing in another worktree to `restand`, the write door, a write
//! counted out for another model, commit, the amend watch, the editor's
//! draft, checkout, reset, the worktree add and move and the header line
//! (`lastError`) to `state`, the awaited write to `write_watch`. A slot
//! whose rule reads nothing but its arguments belongs in `GitFacts`, not
//! here.
//!
//! The one step left is a redesign, in either of two directions: the
//! write answers reach QML one field per slot (the twelve
//! `writeAnswer*`), which could become one record per answer; and the tab
//! answers for several subjects — the write queue and its answers, the
//! remotes and their questions, the identity and signatures, the commit
//! editor — any of which could be a QObject of its own. Both change the
//! slots the QML callers name (`RepoPage`, `PublishFlow` and the harness
//! verbs among them), so ask before starting either.

use super::ops_stage::Spot;
use super::*;

#[qobject(ConvertToCamelCase, NoQmlElement)]
impl RepoTab {
    qproperty!("state", Member = state, Notify = changed);
    qproperty!("title", Member = title, Notify = changed);
    qproperty!("repoPath", Member = repo_path, Notify = changed);
    qproperty!(
        "pickerFolderUrl",
        Member = picker_folder_url,
        Notify = changed
    );
    qproperty!("error", Member = error, Notify = changed);
    qproperty!("errorKind", Member = error_kind, Notify = changed);
    qproperty!("errorPath", Member = error_path, Notify = changed);
    qproperty!("lastError", Member = last_error, Notify = changed);
    qproperty!("lastErrorWhy", Member = last_error_why, Notify = changed);
    qproperty!("tagsShown", Member = tags_shown, Notify = changed);
    qproperty!("busyCount", Member = busy_count, Notify = changed);
    qproperty!("settling", Member = settling, Notify = settling_changed);
    qproperty!("busyOp", Member = busy_op, Notify = changed);
    qproperty!("standing", Member = standing, Notify = changed);
    qproperty!("replaying", Member = replaying, Notify = changed);
    qproperty!("mergeTools", Member = merge_tools, Notify = changed);
    qproperty!(
        "mergeToolsLoading",
        Member = merge_tools_loading,
        Notify = changed
    );
    qproperty!("remoteNames", Member = remote_names, Notify = changed);
    // What it answers is `remoteBranchAsked()` (an `Optional` cannot be a
    // property); bindings follow the revision.
    qproperty!(
        "remoteBranchRevision",
        Member = remote_branch_revision,
        Notify = changed
    );
    qproperty!(
        "remoteBranchState",
        Member = remote_branch_state,
        Notify = changed
    );
    qproperty!(
        "remoteBranchTip",
        Member = remote_branch_tip,
        Notify = changed
    );
    qproperty!(
        "remoteBranchTheirs",
        Member = remote_branch_theirs,
        Notify = changed
    );
    qproperty!(
        "branchDeleteAsked",
        Member = branch_delete_asked,
        Notify = changed
    );
    qproperty!(
        "branchDeleteMerged",
        Member = branch_delete_merged,
        Notify = changed
    );
    // git's answer to the plain delete a menu stayed up for, by name
    // (`RefBranchMenu`); where it stands in this notify is
    // `branchDeleteAnswer()` (`ops::BranchDeleteOut`).
    qproperty!(
        "branchDeleteLanded",
        Member = branch_delete_landed,
        Notify = changed
    );
    qproperty!(
        "branchDeleteRefused",
        Member = branch_delete_refused,
        Notify = changed
    );
    // The rows a delete has taken off the screen, one name per list
    // (デザイン規約 §消す操作は先に画面から消す); when they go and come back
    // is `ops::StandIn`'s.
    // Each list reads its own; the graph's chips are keyed off the whole
    // (`goneRows`, `GraphModel.setGone`). The worktree going is drawn as its
    // chip's name where it is on no branch, as the branch it has out where
    // it is on one (`ops::Row::WorktreeChip` / `WorktreeBranch`).
    qproperty!("goneBranch", Read = gone_branch, Notify = changed);
    fn gone_branch(&self) -> &String {
        &self.gone.branch
    }
    qproperty!("goneRemote", Read = gone_remote, Notify = changed);
    fn gone_remote(&self) -> &String {
        &self.gone.remote
    }
    qproperty!("goneTag", Read = gone_tag, Notify = changed);
    fn gone_tag(&self) -> &String {
        &self.gone.tag
    }
    qproperty!("goneStash", Read = gone_stash, Notify = changed);
    fn gone_stash(&self) -> &String {
        &self.gone.stash
    }
    qproperty!("goneWorktree", Read = gone_worktree, Notify = changed);
    fn gone_worktree(&self) -> &String {
        &self.gone.worktree
    }
    qproperty!(
        "goneWorktreeChip",
        Read = gone_worktree_chip,
        Notify = changed
    );
    fn gone_worktree_chip(&self) -> &String {
        &self.gone.worktree_chip
    }
    qproperty!(
        "goneWorktreeBranch",
        Read = gone_worktree_branch,
        Notify = changed
    );
    fn gone_worktree_branch(&self) -> &String {
        &self.gone.worktree_branch
    }
    qproperty!("goneRows", Read = gone_rows, Notify = changed);
    fn gone_rows(&self) -> crate::encode::One<crate::ops::Rows> {
        crate::encode::One::new(self.gone.clone())
    }
    // The file rows a stage moved ahead of git (デザイン規約 §バケツごとの
    // 一覧と、ペインの分け方): `stagingSeq` moves whenever they or what they
    // hold back move; when they go back is `ops::StageAhead`'s.
    qproperty!("stagingSeq", Member = staging_seq, Notify = changed);
    qproperty!("stagingAllOut", Member = staging_all_out, Notify = changed);
    // The paths whose rows' marks wait for git's answer; `stagingAllOut`
    // stands for every row (`ops::StageAhead::moving_paths`).
    qproperty!(
        "stagingMovingPaths",
        Member = staging_moving,
        Notify = changed
    );
    qproperty!(
        "commitWaits",
        Member = commit_waits,
        Notify = commit_waits_changed
    );
    // A press that writes the index holds the writes that take it whole
    // back — Commit waits on it (which press: `ops::StageAhead::index_unseen`).
    qproperty!("stagingUnseen", Member = staging_unseen, Notify = changed);
    // Anything on screen still a press's word, a discard's too
    // (`ops::StageAhead::ahead_unseen`).
    qproperty!("aheadUnseen", Member = ahead_unseen, Notify = changed);
    // A write out that the open diff's drawing does not have in it — the
    // diff's marks wait on it (`RepoPage.diffSettling`).
    qproperty!("diffWritesOut", Member = diff_writes_out, Notify = changed);
    qproperty!("authorName", Member = author_name, Notify = changed);
    qproperty!("authorEmail", Member = author_email, Notify = changed);
    qproperty!("authorAvatar", Member = author_avatar, Notify = changed);
    qproperty!(
        "authorAvatarUrl",
        Member = author_avatar_url,
        Notify = changed
    );
    qproperty!("identityReady", Member = identity_ready, Notify = changed);
    qproperty!("identityRead", Member = identity_read, Notify = changed);
    qproperty!("identityUnread", Member = identity_unread, Notify = changed);
    qproperty!("signsCommits", Member = signs_commits, Notify = changed);
    qproperty!("signingFormat", Member = signing_format, Notify = changed);
    qproperty!("signatureOid", Member = signature_oid, Notify = changed);
    qproperty!("signatureKind", Member = signature_kind, Notify = changed);
    qproperty!("signatureCode", Member = signature_code, Notify = changed);
    qproperty!(
        "signatureSigner",
        Member = signature_signer,
        Notify = changed
    );
    qproperty!("remoteCount", Member = remote_count, Notify = changed);
    qproperty!("defaultRemote", Member = default_remote, Notify = changed);
    qproperty!("pushDefault", Member = push_default, Notify = changed);
    qproperty!(
        "pushDefaultLocal",
        Member = push_default_local,
        Notify = changed
    );
    qproperty!("markedOrigin", Member = marked_origin, Notify = changed);
    qproperty!("headSubject", Member = head_subject, Notify = changed);
    qproperty!("headBody", Member = head_body, Notify = changed);
    qproperty!(
        "headAuthorName",
        Member = head_author_name,
        Notify = changed
    );
    qproperty!(
        "headAuthorEmail",
        Member = head_author_email,
        Notify = changed
    );
    qproperty!(
        "headAuthorDiffers",
        Member = head_author_differs,
        Notify = changed
    );
    qproperty!(
        "headAuthorAvatar",
        Member = head_author_avatar,
        Notify = changed
    );
    qproperty!(
        "headAuthorAvatarUrl",
        Member = head_author_avatar_url,
        Notify = changed
    );
    qproperty!(
        "headAuthorAnother",
        Member = head_author_another,
        Notify = changed
    );
    qproperty!(
        "headMessageSeq",
        Member = head_message_seq,
        Notify = changed
    );
    qproperty!(
        "amendEmpties",
        Member = amend_empties,
        Notify = amend_empties_changed
    );
    qproperty!(
        "lastWriteError",
        Member = last_write_error,
        Notify = changed
    );
    qproperty!("writeSeq", Member = write_seq, Notify = changed);
    // Every change to what the discard log lists (`TabMsg::DiscardsChanged`),
    // and the same less the restores.
    qproperty!("discardSeq", Member = discard_seq, Notify = changed);
    qproperty!("takenSeq", Member = taken_seq, Notify = changed);
    // Restores that brought something back, and how the last one's work
    // came back: "whole" | "unstaged" | "stash".
    qproperty!("restoreSeq", Member = restore_seq, Notify = changed);
    qproperty!("restoreHow", Member = restore_how, Notify = changed);
    // This tree's paced reads that have ended, and the other worktrees whose
    // paced read ended in this notify (`TabMsg::PacedRead`).
    qproperty!("pacedSeq", Member = paced_seq, Notify = changed);
    qproperty!("pacedWorktrees", Member = paced_worktrees, Notify = changed);
    // The branch a push was sent for — the toolbar's or the branch row's —:
    // refusals are remembered per branch and an answer does not name it
    // (`pushAnswer()`, `ops::PushOut`).
    qproperty!(
        "pushAnswerBranch",
        Member = push_answer_branch,
        Notify = changed
    );
    // …and the row a ref row's push was about, which answers under the same
    // word (`refPushAnswer()`, `ops::PushOut`).
    qproperty!("refPushTarget", Member = ref_push_target, Notify = changed);
    // …and the folder the worktree a menu asked for was to be made in
    // (`worktreeAnswer()`, `ops::Press`).
    qproperty!(
        "worktreeAnswerPath",
        Member = worktree_answer_path,
        Notify = changed
    );
    // …and both folders of the one a name box renamed, and whether this tab
    // stood in it (`worktreeMoveAnswer()`, `moveWorktree`).
    qproperty!(
        "worktreeMoveFrom",
        Member = worktree_move_from,
        Notify = changed
    );
    qproperty!(
        "worktreeMoveTo",
        Member = worktree_move_to,
        Notify = changed
    );
    qproperty!(
        "worktreeMoveStanding",
        Member = worktree_move_standing,
        Notify = changed
    );
    // Meanings, classified in `drain::settle_write`, of the last answer in
    // this notify nobody was waiting for by name; a reader waiting for one
    // answer reads the `writeAnswer*` slots.
    qproperty!("writeRefused", Member = write_refused, Notify = changed);
    qproperty!(
        "writeStaleDiff",
        Member = write_stale_diff,
        Notify = changed
    );
    qproperty!(
        "writeMovedHead",
        Member = write_moved_head,
        Notify = changed
    );
    qproperty!("writeReworded", Member = write_reworded, Notify = changed);
    qproperty!("writeBranchOp", Member = write_branch_op, Notify = changed);
    qproperty!("writeTagOp", Member = write_tag_op, Notify = changed);
    qproperty!("writeFetched", Member = write_fetched, Notify = changed);
    qproperty!("moveAskLocal", Member = move_ask_local, Notify = changed);
    qproperty!("moveAskStart", Member = move_ask_start, Notify = changed);
    qproperty!("moveAskLost", Member = move_ask_lost, Notify = changed);
    qproperty!("moveAskSeq", Member = move_ask_seq, Notify = changed);
    // A fetch, whoever asked for it, and a push: started, and what it left
    // not in the models yet (`RepoTab::unshown`).
    qproperty!("fetching", Member = fetching, Notify = unshown_changed);
    qproperty!("pushing", Member = pushing, Notify = unshown_changed);
    qproperty!("autoFetchSeq", Member = auto_fetch_seq, Notify = changed);
    qproperty!("fetchFailures", Member = fetch_failures, Notify = changed);
    qproperty!(
        "autoFetchSuspended",
        Member = auto_fetch_suspended,
        Notify = changed
    );
    qproperty!("discardCount", Member = discard_count, Notify = changed);
    qproperty!("discardOnly", Member = discard_only, Notify = changed);

    #[qsignal]
    pub(super) fn changed(&mut self);

    /// `settling` moved. Its own: it rises inside the slot that asks for a
    /// write (`ask_session`), where `changed` would run every reader of
    /// this tab — the page's absorbing ones too — before the slot has done
    /// its own bookkeeping.
    #[qsignal]
    pub(super) fn settling_changed(&mut self);

    /// `commitWaits` moved. Its own, for `settling`'s reason: a write
    /// counts out from the slot that asks for it (`ask_session`) and a press
    /// stands from the slot that pressed (`pressed_ahead`).
    #[qsignal]
    pub(super) fn commit_waits_changed(&mut self);

    /// `fetching` or `pushing` moved. Its own: they fall in the call the
    /// tab posts itself (`drain::settle_heard`), outside any drain, where
    /// `changed` would have the page read the last drain's answers again.
    #[qsignal]
    pub(super) fn unshown_changed(&mut self);

    /// `amendEmpties` moved. Its own: it falls inside `watchAmend`, which
    /// the page calls from a binding's change handler
    /// (`RepoPage.amendInView`), where `changed` would run every reader of
    /// this tab — the bindings still being written among them, which Qt
    /// then calls binding loops.
    #[qsignal]
    pub(super) fn amend_empties_changed(&mut self);

    /// The worktree this tab stands in would not open, and the repository has
    /// its own to stand in instead (`Hub::home_worktree`); the strip moves the
    /// tab (`TabsModel::standTabHome`).
    ///
    /// Whoever hears it answers a turn later (`RepoPage`): it is emitted
    /// mid-drain, and moving the tab takes this page down
    /// (rules/app-ui.md §Qt Bridges・QML の不変条件 — 二重借用).
    #[qsignal]
    pub(super) fn stand_home_asked(&mut self);

    /// The first fetch of a run to fail — only the first, or an offline
    /// machine reopens the panel every interval.
    #[qsignal]
    pub(super) fn fetch_first_failed(&mut self);

    /// Starts the timer again on the interval it was set to, and fetches
    /// now — the hold on the toolbar button is what reaches this.
    #[qslot]
    fn resume_auto_fetch(&mut self) {
        self.restart_auto_fetch()
    }

    /// Re-reads the identity's and HEAD's author's assigned pictures after
    /// an assignment changes; neither person did, so nothing is asked of
    /// git.
    #[qslot]
    fn refresh_avatar(&mut self) {
        // Both read: `|` and not `||`, which would skip HEAD's on the first's yes.
        if self.read_author_avatar() | self.read_head_author_avatar() {
            self.changed();
        }
    }

    /// How many write answers this notify carried (`RepoTab::write_answers`),
    /// read one field at a time by the slots below.
    #[qslot]
    fn write_answer_count(&self) -> i32 {
        i32::try_from(self.write_answers.len()).unwrap_or(i32::MAX)
    }

    /// What `write_seq` counted that answer at — how a reader that holds
    /// no id tells the answer to its own press from one counted before it.
    #[qslot]
    fn write_answer_seq(&self, index: i32) -> i32 {
        self.write_answer_at(index).map_or(0, |a| a.seq)
    }

    /// Where the answer to the press given `id` stands in this notify's
    /// list, or nothing — a reader holding an id reads nothing into the
    /// order or count of the rest.
    #[qslot]
    fn write_answer_index(&self, id: i32) -> Optional<i32> {
        Self::answer_place(
            u64::try_from(id)
                .ok()
                .and_then(|id| self.write_answer_index_of(id)),
        )
    }

    /// Where the editor's own commit answered in this notify, or nothing —
    /// matched by the press's id, whatever order the answers came in
    /// (`ops::TreeOut`). Its other wait — the tree itself — is asked for
    /// (`takeCommitLanding`). Each of the six below is the same for a press
    /// of its own.
    #[qslot]
    pub(super) fn commit_answer(&self) -> Optional<i32> {
        Self::answer_place(self.commit_out.answer())
    }

    /// …the stash press that took the worktree away, its tree asked for the
    /// same way (`takeStashLanding`).
    #[qslot]
    pub(super) fn stash_answer(&self) -> Optional<i32> {
        Self::answer_place(self.stash_out.answer())
    }

    /// …a branch's push, the toolbar's or the branch row's
    /// (`pushAnswerBranch`).
    #[qslot]
    pub(super) fn push_answer(&self) -> Optional<i32> {
        Self::answer_place(self.push_out.answer())
    }

    /// …a ref row's push (`refPushTarget`).
    #[qslot]
    pub(super) fn ref_push_answer(&self) -> Optional<i32> {
        Self::answer_place(self.ref_push_out.answer())
    }

    /// …the worktree a menu asked for (`worktreeAnswerPath`).
    #[qslot]
    pub(super) fn worktree_answer(&self) -> Optional<i32> {
        Self::answer_place(self.worktree_out.answer())
    }

    /// …the folder a name box renamed (`worktreeMoveFrom` /
    /// `worktreeMoveTo`).
    #[qslot]
    pub(super) fn worktree_move_answer(&self) -> Optional<i32> {
        Self::answer_place(self.worktree_move_out.answer())
    }

    /// …the plain delete a menu stayed up for (`branchDeleteLanded` /
    /// `branchDeleteRefused`) — how the page tells the answer in hand from
    /// the one standing over (`RepoPage.absorbBranchDelete`).
    #[qslot]
    pub(super) fn branch_delete_answer(&self) -> Optional<i32> {
        Self::answer_place(self.branch_delete_out.answer())
    }

    /// The number of the first HEAD report after that write
    /// (`WriteAnswer::head_seq`): `WorktreeModel.headSeq` at or above it
    /// looked after the write, whichever of the two arrives first.
    #[qslot]
    fn write_answer_head_seq(&self, index: i32) -> i32 {
        self.write_answer_at(index)
            .map_or(0, |a| bridge_id(a.head_seq))
    }

    /// The smallest stamp a listing read after that write can carry
    /// (`WriteAnswer::reads_from`): a section whose `listingLooked` is at
    /// or above it shows what the write left. Past the end, a stamp no
    /// listing reaches — the resting value is the failing one.
    #[qslot]
    fn write_answer_reads_from(&self, index: i32) -> i32 {
        self.write_answer_at(index)
            .map_or(i32::MAX, |a| bridge_id(a.reads_from))
    }

    /// Which write answered, as raw data; what it means is
    /// `writeAnswerStopped` / `writeAnswerFailed` / `writeAnswerAtTip`.
    #[qslot]
    fn write_answer_op(&self, index: i32) -> String {
        self.write_answer_text(index, |a| a.kind.label())
    }

    /// Whether anybody pressed for that one, or it is a fetch the page
    /// made on its own — the interval's, an opening's
    /// (`OperationKind::asked_for`, the set the write ids move by).
    #[qslot]
    fn write_answer_asked(&self, index: i32) -> bool {
        self.write_answer_at(index)
            .is_some_and(|a| a.kind.asked_for())
    }

    /// The next write this tab is asked to make is the one to wait for
    /// (`write_watch`); answers the breach, empty where arming is fine.
    /// Called just before the input goes in, so the ask it produces is
    /// the one kept.
    #[qslot]
    pub(crate) fn watch_next_write(&mut self, what: String) -> String {
        self.write_watch.arm(&what).unwrap_or_default()
    }

    #[qslot]
    pub(crate) fn write_input_went(&mut self) {
        self.write_watch.input_went();
    }

    #[qslot]
    pub(crate) fn let_write_go(&mut self) {
        self.write_watch.let_go();
    }

    #[qslot]
    pub(crate) fn break_write_contract(&mut self, breach: String) {
        self.write_watch.broke(&breach);
    }

    /// Whether the contract is broken — final: nothing arms or completes
    /// past it.
    #[qslot]
    pub(crate) fn write_contract_broken(&self) -> bool {
        self.write_watch.broken()
    }

    /// Where the run stands with its own write, and what it called the
    /// press: `dispatched` / `input` / `pressed` / `broken`.
    #[qslot]
    pub(crate) fn write_run_stage(&self) -> String {
        self.write_watch.run_stage().to_string()
    }

    #[qslot]
    pub(crate) fn write_wanted(&self) -> String {
        self.write_watch.wanted().to_string()
    }

    /// Whether the watched write is through both boundaries: git answered
    /// it, and everything it invalidated has been read again and drained
    /// into the models (`drain::settle_heard`). Matched by id
    /// (`write_watch`) — another write moves every count and flag and
    /// leaves this false.
    #[qslot]
    pub(crate) fn wrote_through(&self) -> bool {
        self.write_watch.through()
    }

    /// Where the watch stands and the id it holds, for a stalled run's line
    /// (`AutoShotDriver` の watchdog): `asleep` / `armed` / `turned-down` /
    /// `held` / `answered` / `settled`, and id 0 for "no ask taken".
    #[qslot]
    pub(crate) fn write_watch_stage(&self) -> String {
        self.write_watch.stage().to_string()
    }

    #[qslot]
    pub(crate) fn watched_write_id(&self) -> i32 {
        bridge_id(self.write_watch.id())
    }

    /// The writes this tab saw settle last, by id: the ones the command
    /// log's receipts are asked after (`PageSettled`'s `records`).
    #[qslot]
    pub(crate) fn settled_writes(&self) -> Vec<i32> {
        self.settled.iter().map(|id| bridge_id(*id)).collect()
    }

    /// git stopped part-way through that one and left the operation standing.
    #[qslot]
    fn write_answer_stopped(&self, index: i32) -> bool {
        self.write_answer_at(index).is_some_and(|a| a.stopped)
    }

    /// It did not happen: git would not do it, or could not reach the far
    /// side to.
    #[qslot]
    fn write_answer_failed(&self, index: i32) -> bool {
        self.write_answer_at(index).is_some_and(|a| a.failed)
    }

    /// git's own words for that refusal, empty where it landed. Read off
    /// the answer itself — `lastWriteError` is whichever answer came
    /// last in the drain.
    #[qslot]
    fn write_answer_error(&self, index: i32) -> String {
        self.write_answer_text(index, |a| &a.error)
    }

    /// It left a commit at the tip to go to.
    #[qslot]
    fn write_answer_at_tip(&self, index: i32) -> bool {
        self.write_answer_at(index).is_some_and(|a| a.at_tip)
    }

    /// The report that refusal made ([`Reported`] — `kind` is
    /// `drain::report_word`'s `delete-rule` / `outdated` / `commit-hook` /
    /// `stale-stage` …); `undefined` where git's plain refusal is the command
    /// log's news (デザイン規約 §答えの要らない報せ).
    ///
    /// Read off the answer, or a drain with two refusals gives the earlier
    /// press the later one's words.
    #[qslot]
    fn write_answer_report(&self, index: i32) -> Optional<Reported> {
        self.write_answer_at(index)
            .map(|answer| Optional::new(answer.report.clone()))
            .unwrap_or_default()
    }

    /// The group's: the last answer's report, for the leftover answer
    /// nobody owned (`RepoPage.absorbLeftoverAnswer`).
    #[qslot]
    fn write_report(&self) -> Optional<Reported> {
        Optional::new(self.write_report.clone())
    }

    #[qslot]
    fn attach(&mut self, tab_id: i32) {
        self.attach_feed(tab_id)
    }

    /// Called when this page becomes the visible one: a restored tab opens
    /// its repository here; an open one does nothing.
    #[qslot]
    fn activate(&mut self) {
        let id = self.tab_id;
        Hub::with(|hub| hub.ensure_open(id));
    }

    /// Called on the way off the front: the repository behind this tab is
    /// let go of, and read again the next time it is looked at
    /// (`Hub::release_tab`).
    #[qslot]
    fn release(&mut self) {
        let id = self.tab_id;
        Hub::with(|hub| hub.release_tab(id));
    }

    /// The tab is standing in another worktree of the repository it is
    /// showing (`Hub::restand_tab`), and the page is staying. What goes and
    /// what stays is `forget_the_worktree`'s.
    #[qslot]
    fn restand(&mut self) {
        self.restand_told();
    }

    /// A write the page had another model ask for in this same turn, counted
    /// out from its acceptance (`counted_out`): queued behind another write,
    /// it would otherwise only count from its start.
    #[qslot]
    fn count_write(&mut self, id: i32) {
        self.count_write_told(id);
    }

    /// Hands the commit editor's unsent words to the hub, which is what
    /// holds them while this tab has no page (`hub::Draft`).
    #[qslot]
    fn hold_draft(&mut self, subject: String, body: String, amending: bool) {
        self.keep_draft(subject, body, amending);
    }

    /// What `holdDraft` was last handed, whole.
    #[qslot]
    fn draft(&self) -> crate::encode::One<crate::hub::Draft> {
        crate::encode::One::new(self.held_draft())
    }

    /// Refs, status, the listings and a pass over the other worktrees, with
    /// one walk (`RepoSession::refresh_quick`) — for the harness; a page on
    /// screen is read at its pace (`setPaced`).
    #[qslot]
    fn refresh_quick(&mut self) {
        self.with_session(|s| s.refresh_quick());
    }

    /// Whether the page is on screen to be read for: this tree and the
    /// other worktrees are then read on the session's pace
    /// (`RepoSession::set_paced`), and each read that ends says so
    /// (`pacedSeq` / `pacedWorktrees`).
    #[qslot]
    fn set_paced(&mut self, paced: bool) {
        self.with_session(|s| s.set_paced(paced));
    }

    /// The window came back: this tree now, with its stashes
    /// (`RepoSession::poll_now`). The other worktrees keep their pace.
    #[qslot]
    fn poll_now(&mut self) {
        self.with_session(|s| s.poll_now());
    }

    /// What one other worktree is holding, file by file — the pane's read,
    /// asked when a worktree's row is selected and when the window comes
    /// back. It stands the pane on that worktree: each read of the worktree
    /// hands the pane its list from there on. Asked at the selection, not
    /// left to the pace: the pane cannot wait for that worktree's turn.
    #[qslot]
    fn read_carried_status(&mut self, path: String, name: String) {
        self.with_session(|s| s.read_carried_status(path, name));
    }

    /// The pane is about this window's own tree again: no read of the
    /// other worktrees hands it another worktree's list
    /// (`RepoSession::leave_carried_status`).
    #[qslot]
    fn leave_carried_status(&mut self) {
        self.with_session(|s| s.leave_carried_status());
    }

    /// The fast tick while a replaying write is out: how far it has got,
    /// from two file reads and no process
    /// (`RepoSession::refresh_op_progress`).
    #[qslot]
    fn refresh_op_progress(&mut self) {
        self.with_session(|s| s.refresh_op_progress());
    }

    /// Full refresh: restarts the log stream as well (manual refresh).
    #[qslot]
    fn refresh_all(&mut self) {
        self.with_session(|s| {
            s.restart_log();
            s.refresh_quick();
        });
    }

    #[qslot]
    fn clear_last_error(&mut self) {
        self.take_down_last_error();
        self.changed();
    }

    // --- write operations -----------------------------------------------
    //
    // The session serializes these and reports progress through `busyCount`.

    #[qslot]
    fn stage_path(&mut self, path: String) {
        self.press_told(|tab| tab.move_paths(crate::ops::Side::Stage, vec![path]));
    }

    #[qslot]
    fn unstage_path(&mut self, path: String) {
        self.press_told(|tab| tab.move_paths(crate::ops::Side::Unstage, vec![path]));
    }

    /// The same two over the gathered set: one git command however many
    /// rows were chosen (デザイン規約 §バケツごとの一覧と、ペインの分け方).
    #[qslot]
    fn stage_paths(&mut self) {
        let paths = std::mem::take(&mut self.pending_paths);
        self.press_told(|tab| tab.move_paths(crate::ops::Side::Stage, paths));
    }

    #[qslot]
    fn unstage_paths(&mut self) {
        let paths = std::mem::take(&mut self.pending_paths);
        self.press_told(|tab| tab.move_paths(crate::ops::Side::Unstage, paths));
    }

    /// Opens a set of paths for the next write, filled one per call by
    /// `addPath` (see [`RepoTab::pending_paths`]).
    #[qslot]
    fn begin_paths(&mut self) {
        self.pending_paths.clear();
    }

    #[qslot]
    fn add_path(&mut self, path: String) {
        self.pending_paths.push(path);
    }

    /// Works out what a discard of the gathered rows would take, before
    /// anything is written; the answer lands on `discardCount` /
    /// `discardOnly`. Rows arrive as `<bucket>:<path>`, the key the pane's
    /// choice already speaks (`ops_stage::chosen_row`).
    #[qslot]
    fn plan_discard(&mut self) {
        self.plan_discard_rows();
        self.changed();
    }

    /// Discards the gathered rows, keyed the same way (destructive).
    /// Unstaged edits, untracked files and staged changes each go by
    /// their own command, and a staged rename takes the name it came
    /// from with it (`RepoSession::discard_chosen`).
    ///
    /// The rows go at the press, ahead of git (デザイン規約 §消す操作は先に
    /// 画面から消す, `ops::StageAhead`).
    #[qslot]
    fn discard_rows(&mut self) {
        self.press_told(Self::discard_chosen_rows);
    }

    #[qslot]
    fn stage_all(&mut self) {
        self.press_told(|tab| tab.move_all(crate::ops::Side::Stage));
    }

    #[qslot]
    fn unstage_all(&mut self) {
        self.press_told(|tab| tab.move_all(crate::ops::Side::Unstage));
    }

    /// Whether a stage press standing reaches `path`'s row in `bucket`
    /// (`StageAhead::reaches`): that row leaves its side with the status
    /// after the press, and the open diff walks on past it
    /// (`RepoPage.stillHere`).
    #[qslot]
    fn press_reaches(&self, bucket: String, path: String) -> bool {
        crate::hub::stage_ahead(self.tab_id, |ahead| ahead.reaches(&bucket, &path))
    }

    /// Whether a press that takes that row off its side still waits for
    /// git's answer (`StageAhead::leaving_out`).
    #[qslot]
    fn press_out(&self, bucket: String, path: String) -> bool {
        crate::hub::stage_ahead(self.tab_id, |ahead| ahead.leaving_out(&bucket, &path))
    }

    /// `git add` over every conflicted path — the conflicted bucket's
    /// whole-bucket affordance. The set is read under the write lock, so
    /// no paths are gathered here.
    #[qslot]
    fn stage_conflicted(&mut self) {
        self.ask_session(|s| s.stage_conflicted());
    }

    /// Stages part of one file's diff — or unstages it, for a `staged`
    /// `kind` — addressed by the clicked row. `kind` is the diff-key prefix
    /// (`unstaged` / `staged` / `untracked`); a negative `line` takes the
    /// whole hunk; `whole` says the press takes every change the diff shows
    /// (`DiffModel.takesAll`). The part moves at the press, ahead of git
    /// (`ops::StageAhead::asked_part`). Answers whether a write went out
    /// ([`Self::stage_chosen`]).
    ///
    /// Seven arguments: a QML caller left at another arity dies on a
    /// TypeError part-way through its handler — change every caller with the
    /// signature.
    #[qslot]
    #[expect(
        clippy::too_many_arguments,
        reason = "one slot, the row's address as QML holds it"
    )]
    fn stage_selection(
        &mut self,
        kind: String,
        path: String,
        orig_path: String,
        hunk: i32,
        line: i32,
        fingerprint: String,
        whole: bool,
    ) -> bool {
        let spot = Spot {
            kind,
            path,
            orig_path,
            hunk,
            line,
            fingerprint,
            whole,
        };
        let mut went = false;
        self.press_told(|tab| {
            let (out, moved) = tab.stage_chosen(spot);
            went = out;
            moved
        });
        went
    }

    /// Throws away part of one file's unstaged diff, addressed the same way
    /// (destructive), answering the same way. Only the unstaged side has a
    /// piece to throw away: what is staged is unstaged first, by the
    /// affordance beside this one.
    #[qslot]
    #[expect(
        clippy::too_many_arguments,
        reason = "one slot, the row's address as QML holds it"
    )]
    fn discard_selection(
        &mut self,
        kind: String,
        path: String,
        orig_path: String,
        hunk: i32,
        line: i32,
        fingerprint: String,
        whole: bool,
    ) -> bool {
        let spot = Spot {
            kind,
            path,
            orig_path,
            hunk,
            line,
            fingerprint,
            whole,
        };
        let mut went = false;
        self.press_told(|tab| {
            let (out, moved) = tab.discard_chosen(spot);
            went = out;
            moved
        });
        went
    }

    /// Commits the index from the editor's two fields. Both empty is only
    /// valid with `amend`, where it keeps the existing message.
    ///
    /// `reset_author` only means anything on an amend: it puts the current
    /// identity on a commit written under another one.
    ///
    /// Not while a stage or unstage press holds it back (`commitWaits`;
    /// `commit_from_fields` is the belt).
    #[qslot]
    fn commit(&mut self, subject: String, body: String, amend: bool, reset_author: bool) {
        self.commit_from_fields(subject, body, amend, reset_author);
    }

    /// Reads HEAD's message (an amend starts from it); the answer bumps
    /// `headMessageSeq`.
    #[qslot]
    fn request_head_message(&mut self) {
        self.with_session(|s| s.load_head_message());
    }

    /// Whether an amend is in view — the amend box ticked, or HEAD's own
    /// commit open in the details pane, whose save is an amend too. While
    /// one is, core asks whether it would leave HEAD changing nothing
    /// (`amendEmpties`) and reads HEAD's author (`headAuthorName` and the
    /// rest), and asks again as the index or HEAD moves
    /// (`RepoSession::watch_amend`). The last emptiness answer goes as the
    /// watch starts: it was about an index or a HEAD that may be gone, and a
    /// button refusing on it would stay refused for nothing until the new one
    /// lands. HEAD's author stays — core lets it go where HEAD moved since.
    #[qslot]
    fn watch_amend(&mut self, on: bool) {
        self.amend_in_view(on);
    }

    // Every move is one job, whichever way it gets there: a failed half
    // cannot let the switch happen regardless.

    /// `leaving`: the reader has already agreed to undo the operation in
    /// the move's way, which git would otherwise refuse
    /// (デザイン規約 §進行中の操作から出る).
    /// `target` is the move as the page holds it (`GitFacts.switchMove` / `moveOnto`):
    /// onto a local branch, a new one tracking a remote-tracking ref, or a
    /// local branch moved to a start first — what the branch alone had is
    /// left unreferenced, so the UI asks first.
    #[qslot]
    fn checkout(
        &mut self,
        target: crate::encode::Optional<platitude_core::branch::CheckoutTarget>,
        leaving: bool,
    ) {
        match target.as_ref() {
            Some(target) => self.move_head(target.clone(), leaving),
            None => tracing::warn!("a move that goes nowhere"),
        }
    }

    /// Moves an existing local branch to `start` and lands on it, but only
    /// where nothing is lost by it: a branch that has merely fallen behind
    /// fast-forwards straight away, and one holding commits of its own
    /// comes back as `moveAskSeq` for the UI to ask about.
    #[qslot]
    fn checkout_moving_branch(&mut self, local: String, start: String, leaving: bool) {
        self.ask_session(|s| s.checkout_moving_branch(local, start, leaving));
    }

    /// Moves the current branch to the commit `oid` names; `mode` is
    /// git's `"soft"` / `"mixed"` / `"hard"`.
    #[qslot]
    fn reset_to(&mut self, oid: String, mode: String) {
        self.reset_head(oid, mode);
    }

    /// Creates a branch at `start_point` (HEAD when empty).
    #[qslot]
    fn create_branch(&mut self, name: String, start_point: String, switch_to: bool) {
        let start = crate::encode::optional_text(start_point);
        self.ask_session(|s| s.create_branch(name, start, switch_to));
    }

    /// Deletes a local branch, and takes its row off the screen behind the
    /// press (`ops_delete`). Without `force`, git refuses an unmerged one
    /// — and that answer is the menu's to catch (`branch_delete`).
    #[qslot]
    fn delete_branch(&mut self, name: String, force: bool) {
        self.branch_delete(name, force)
    }

    #[qslot]
    fn rename_branch(&mut self, from: String, to: String, force: bool) {
        self.ask_session(|s| s.rename_branch(from, to, force));
    }

    /// Records the remote branch `branch` is measured against, as
    /// answered — an unfetched name included; which of git's two writes
    /// records it is core's to decide (`branch::set_upstream`).
    #[qslot]
    fn set_upstream(&mut self, branch: String, remote: String, remote_branch: String) {
        let target = RemoteBranch {
            remote,
            branch: remote_branch,
        };
        self.upstream_set(branch, target);
    }

    /// Records, as `branch`'s upstream, a branch of its own name on the
    /// remote the row `old_upstream` is on — the upstream it was renamed
    /// away from — and sends nothing: the answer to a rename here whose old
    /// upstream is gone from over there (`RenameCarryFlow.gone`).
    #[qslot]
    fn point_upstream(&mut self, branch: String, old_upstream: String) {
        if let Some(old) = self.tracked(&old_upstream) {
            let target = old.beside(&branch);
            self.upstream_set(branch, target);
        }
    }

    /// Leaves `branch` measured against nothing (`branch::unset_upstream`).
    /// Asked only where the listing shows it an upstream (`menu::Row::UnsetUpstream`).
    #[qslot]
    fn unset_upstream(&mut self, branch: String) {
        self.upstream_unset(branch);
    }

    /// Puts a lightweight tag on the commit `oid` names (HEAD when empty).
    /// Always plain: a name already taken is git's to refuse.
    #[qslot]
    fn create_tag(&mut self, name: String, oid: String) {
        let at = crate::encode::pinned_oid(&oid);
        self.ask_pinned("create tag", at, |s, at| s.create_tag(name, at));
    }

    /// Sends one tag to one remote. `expect` pins a leased
    /// overwrite to the commit that remote was last seen holding the name
    /// on; empty sends it plain.
    #[qslot]
    fn push_tag(&mut self, remote: String, tag: String, expect: String) {
        self.tag_push(RemoteTag { remote, tag }, expect);
    }

    /// Replaces a tag on a remote with one under a new name. git has no
    /// command for it, so core pushes the new name and deletes the old —
    /// the UI holds the answer down first, because the old name is
    /// destroyed. `expect` is the commit the old name was shown on, which
    /// its delete is leased to.
    #[qslot]
    fn replace_remote_tag(&mut self, remote: String, from: String, to: String, expect: String) {
        let old = RemoteTag { remote, tag: from };
        self.remote_tag_replace(old, to, expect);
    }

    /// The remote's copy of a tag; what `rowGoes` and `expect` say is
    /// `ops_delete::remote_tag_delete`'s.
    #[qslot]
    fn delete_remote_tag(&mut self, remote: String, tag: String, row_goes: bool, expect: String) {
        self.remote_tag_delete(RemoteTag { remote, tag }, row_goes, expect);
    }

    /// Both copies of a tag, as one queued write, leased as above.
    #[qslot]
    fn delete_tag_everywhere(&mut self, remote: String, tag: String, expect: String) {
        self.tag_delete_everywhere(RemoteTag { remote, tag }, expect);
    }

    /// Renames a tag. git has none, so core builds it out of a new name on
    /// the same object and a delete of the old one.
    #[qslot]
    fn rename_tag(&mut self, from: String, to: String) {
        self.ask_session(|s| s.rename_tag(from, to));
    }

    #[qslot]
    fn delete_tag(&mut self, name: String) {
        self.tag_delete(name);
    }

    /// Renames a stash entry. Built the same way, out of a re-store and a
    /// drop — so the entry moves to the top of the list. `oid` is the entry
    /// the box was opened on: the selector alone names whatever stands
    /// there by the press.
    #[qslot]
    fn rename_stash(&mut self, selector: String, oid: String, message: String) {
        self.ask_on_object("stash rename", &oid, |s, oid| {
            s.rename_stash(selector, oid, message)
        });
    }

    /// `git stash push -u` over the whole worktree, straight off the press
    /// (デザイン規約 §変更を退避する).
    #[qslot]
    fn push_stash(&mut self, message: String) {
        self.stash_push(message)
    }

    /// `git stash push -- <paths>` over the gathered files, untracked ones
    /// included: a path the user pointed at goes whether or not git tracks
    /// it yet.
    #[qslot]
    fn stash_paths(&mut self, message: String) {
        self.stash_chosen_paths(message)
    }

    /// `git stash pop` on the given selector (stash-row action). Answers
    /// with the id the queue accepted it under, so the page can find the
    /// pop's own answer among the stash answers that look alike
    /// (`writeAnswerIndex`); zero where no session took it.
    #[qslot]
    fn pop_stash(&mut self, selector: String) -> i32 {
        let asked = self.ask_session(|s| s.stash_pop(selector));
        asked.map_or(0, bridge_id)
    }

    /// `git stash apply` on the given selector (keeps the stash). No id
    /// comes back: the entry stays, so nothing waits on this answer.
    #[qslot]
    fn apply_stash(&mut self, selector: String) {
        self.ask_session(|s| s.stash_apply(selector));
    }

    /// Another worktree's uncommitted work, at `path` as its row names it,
    /// applied here as `git stash apply` would apply it (デザイン規約
    /// §別の worktree を読む). Its refusal is a report the page raises like
    /// any other.
    #[qslot]
    fn apply_carried(&mut self, path: String) {
        self.ask_session(|s| s.apply_carried(path));
    }

    /// `git stash drop` (destructive): the entry's row goes at the press.
    #[qslot]
    fn drop_stash(&mut self, selector: String) {
        self.stash_drop(selector);
    }

    /// `git worktree add`: a new worktree at `path`. `mode` says what
    /// it stands on — `new` (a branch `branch` made at `start`), `branch`
    /// (the local branch `branch`) or `track` (a local `branch` made off
    /// the remote branch `start`, following it); `name` is its folder, for
    /// a refusal's heading. The answer is the page's to wait for
    /// (`worktreeAnswer`).
    #[qslot]
    fn add_worktree(
        &mut self,
        path: String,
        mode: String,
        branch: String,
        start: String,
        name: String,
    ) {
        self.worktree_add(path, &mode, branch, start, name);
    }

    /// `git worktree move`: the worktree at `from` takes the folder `to`,
    /// beside it — a name box's rename of a worktree on no branch. `name` is
    /// its folder now, for a refusal's heading. Says whether the write was
    /// taken; only then is there an answer for the page to wait for
    /// (`worktreeMoveAnswer`).
    #[qslot]
    fn move_worktree(&mut self, from: String, to: String, name: String) -> bool {
        self.worktree_move(from, to, name)
    }

    /// `git worktree remove` (destructive): its rows go at the press
    /// (`ops_delete::worktree_remove`). `name` is the row's own word for it,
    /// for a refusal's heading and the chip of one on no branch; `branch` the
    /// branch it has out, empty for none. No page waits for it by name: a
    /// refusal (`worktree-kept` / `worktree-half`) lands in the report branch
    /// of `RepoPage.absorbLeftoverAnswer`, so the bar says it and the log does
    /// not come up.
    #[qslot]
    fn remove_worktree(&mut self, path: String, name: String, branch: String) {
        self.worktree_remove(path, name, branch);
    }

    /// One of the sidebar's lists has drawn a reading; what that proves
    /// about a pending delete is the tab's to decide
    /// (`ops_delete::note_listing_drawn`).
    #[qslot]
    fn listing_drawn(&mut self) {
        self.note_listing_drawn();
    }

    /// A status put on screen (`RepoTab::tree_was_read`). `seen` is the
    /// counts' own number (`WorktreeModel.statusSeq`), not `headSeq`: a HEAD
    /// report also arrives on its own, carrying no counts.
    #[qslot]
    fn note_tree_read(&mut self, seen: i32, emptied: bool) {
        let Ok(seen) = u64::try_from(seen) else {
            return;
        };
        self.tree_was_read(seen, emptied);
    }

    /// The page is acting on the worktree it has: answers whether this
    /// window's own stash is what emptied it, and settles that press
    /// (`ops::TreeOut`). Asked from both halves of the pair (a status
    /// landing, a write answering) — the first gets nothing — and asking
    /// spends it, so there is nothing for a binding to follow. The answer
    /// is the write's fence, as `writeAnswerHeadSeq` gives it, or 0 for no.
    #[qslot]
    fn take_stash_landing(&mut self) -> i32 {
        self.stash_landing_taken().map_or(0, bridge_id)
    }

    /// The same for the editor's commit: its fence where it took the
    /// whole tree, or 0 — a commit that left files took no tree.
    #[qslot]
    fn take_commit_landing(&mut self) -> i32 {
        self.commit_landing_taken().map_or(0, bridge_id)
    }

    /// The open file was read again because a write answered, so the
    /// status that write publishes behind it is not news
    /// (`ops::DiffReread`). Fenced at the last answer's first HEAD report
    /// after it; a notify that carried no answer arms nothing.
    #[qslot]
    fn note_diff_read(&mut self) {
        self.read_diff_for_answers();
    }

    /// The page is reading the status it has just been given: whether the
    /// re-read standing here already answers for it, spending it where it
    /// does. Measured against `noteTreeRead`'s tree, so the two agree on
    /// which status is in hand.
    #[qslot]
    fn take_diff_read(&mut self) -> bool {
        self.diff_reread_taken()
    }

    /// `git fetch --prune`; an empty remote fetches all of them.
    #[qslot]
    fn fetch(&mut self, remote: String) {
        let remote = crate::encode::optional_text(remote);
        self.ask_session(|s| s.fetch(remote));
    }

    /// The `pull` row's press (デザイン規約 §取り込んで合流させる). An empty
    /// `branch` is the worktree's own: `git pull` naming nothing, git
    /// resolving the branch, its upstream and how the far side comes in
    /// (`remote::pull`). A name is a branch the worktree is not on,
    /// fast-forwarded to its upstream (`remote::fast_forward`).
    #[qslot]
    fn pull(&mut self, branch: String) {
        self.pull_or_fast_forward(branch);
    }

    /// Pushes the checked-out branch to wherever it tracks, or to the
    /// default remote when it tracks nothing yet. `force` is `""` /
    /// `"lease"` / `"force"`; `expect` pins the remote commit the
    /// user saw, and left empty the lease is git's own
    /// (`RepoTab::push_force`). `branch` is what the button shows, recorded
    /// with the press's id so the answer comes back to it (`ops::PushOut`).
    #[qslot]
    fn push_current(&mut self, branch: String, force: String, expect: String) {
        self.current_push(branch, force, expect);
    }

    /// The first push of `branch` — the one the question named, checked
    /// out or not — to the remote and name the question just took. Records
    /// the answer as the upstream, so the branch never asks again.
    #[qslot]
    fn publish_branch(
        &mut self,
        branch: String,
        remote: String,
        remote_branch: String,
        expect: String,
    ) {
        let target = RemoteBranch {
            remote,
            branch: remote_branch,
        };
        self.branch_publish(branch, target, expect);
    }

    /// `git remote add <name> <url>`. Contacts nothing — a URL that goes
    /// nowhere is recorded just the same, and the push finds out.
    #[qslot]
    fn add_remote(&mut self, name: String, url: String) {
        self.ask_session(|s| s.add_remote(name, url));
    }

    /// The fetch URL a remote is written down with, empty for a name this
    /// repository does not have.
    #[qslot]
    fn remote_url(&self, name: String) -> String {
        self.remote_url_of(&name)
    }

    /// Marks a remote as origin — `remote.pushDefault` and
    /// `checkout.defaultRemote` both; an empty name clears the two.
    /// Clearing reaches this repository's config only — a mark set for
    /// every repository stays, and marking another remote is what moves it.
    #[qslot]
    fn mark_origin(&mut self, name: String) {
        self.ask_session(|s| s.mark_origin(name));
    }

    /// `git remote set-url <name> <url>`.
    #[qslot]
    fn set_remote_url(&mut self, name: String, url: String) {
        self.ask_session(|s| s.set_remote_url(name, url));
    }

    /// Asks what a push of `branch` as `remote_branch` would meet on
    /// `remote` — the halves in `set_upstream` / `publish_branch`'s order.
    /// Reaches the network, so it is asked while the question stands. The
    /// answer arrives as `remoteBranchAsked()` on the next
    /// `remoteBranchRevision`, with `remoteBranchState`.
    #[qslot]
    fn check_remote_branch(&mut self, branch: String, remote: String, remote_branch: String) {
        let target = RemoteBranch {
            remote,
            branch: remote_branch,
        };
        self.look_up_remote_branch(target, branch)
    }

    /// What the last answer is about — what `checkRemoteBranch` was asked
    /// for, the branch here included — and nothing from the moment a
    /// question goes out until its answer lands. Read on
    /// `remoteBranchRevision`.
    #[qslot]
    fn remote_branch_asked(&self) -> Optional<RemoteBranchAsked> {
        self.remote_branch_asked.clone()
    }

    /// Asks git whether `branch --delete` would refuse this branch (not
    /// merged into its upstream, or HEAD without one), so a menu's
    /// delete row can wear `-D` from the start. The answer arrives as
    /// `branchDeleteAsked` / `branchDeleteMerged`, even where the reads
    /// fail — as `"unknown"`, drawn plain like a merged branch.
    ///
    /// The slow way: the menu asks the graph first
    /// (`GraphModel.branchDeleteMerged`) and comes here only for a tip or
    /// reference point older than the window.
    #[qslot]
    fn check_branch_delete(&mut self, branch: String) {
        self.look_up_branch_delete(branch)
    }

    /// The push of a branch row's menu: `branch`, checked out or not, to
    /// wherever its marks and upstream send it. `force` is `""` /
    /// `"lease"`; `expect` pins the remote commit the row showed,
    /// and left empty the lease is git's own (`RepoTab::push_force`).
    #[qslot]
    fn push_named(&mut self, branch: String, force: String, expect: String) {
        self.named_push(branch, force, expect)
    }

    /// Points `branch` at a branch of its own name on the remote the row
    /// `old_upstream` is on — the upstream it was renamed away from — and
    /// sends it there, in that order: the answer to a rename here that
    /// takes nothing away over there.
    #[qslot]
    fn point_upstream_and_push(&mut self, branch: String, old_upstream: String) {
        if let Some(old) = self.tracked(&old_upstream) {
            let target = old.beside(&branch);
            self.point_and_push(branch, target);
        }
    }

    /// Replaces the branch the row `remote_ref` shows with one called `to`
    /// on the same remote, the way `replaceRemoteTag` replaces a tag, the
    /// old name's delete leased to `expect`.
    #[qslot]
    fn replace_remote_branch(&mut self, remote_ref: String, to: String, expect: String) {
        if let Some(old) = self.tracked(&remote_ref) {
            self.remote_branch_replace(old, to, expect);
        }
    }

    /// `git push <remote> --delete <branch>` (destructive) for the branch
    /// the row `remote_ref` shows, leased to `expect`, the commit the row
    /// showed.
    #[qslot]
    fn delete_remote_branch(&mut self, remote_ref: String, expect: String) {
        if let Some(target) = self.tracked(&remote_ref) {
            self.remote_branch_delete(target, expect);
        }
    }

    /// `git branch --delete` (`-D` under `force`) and then
    /// `git push <remote> --delete` leased to `expect`, as one queued
    /// write: the local half refuses first where it refuses at all,
    /// leaving the remote as it was.
    #[qslot]
    fn delete_branch_everywhere(
        &mut self,
        branch: String,
        remote_ref: String,
        force: bool,
        expect: String,
    ) {
        if let Some(target) = self.tracked(&remote_ref) {
            self.branch_delete_everywhere(branch, target, force, expect)
        }
    }

    /// `git merge <rev>`.
    #[qslot]
    fn merge(&mut self, rev: String, no_ff: bool, ff_only: bool, message: String) {
        self.merge_into_head(rev, no_ff, ff_only, message);
    }

    /// `git rebase <upstream>`; an empty `onto` uses `upstream` as the base.
    ///
    /// Uncommitted work is carried across by core, the same way every
    /// other rewrite here carries it
    /// (デザイン規約 §未コミット変更がある状態で履歴を書き換える).
    #[qslot]
    fn rebase(&mut self, upstream: String, onto: String) {
        self.rebase_head(upstream, onto);
    }

    /// Applies the commit `oid` names on top of HEAD.
    #[qslot]
    fn cherry_pick(&mut self, oid: String) {
        self.ask_on_object("cherry-pick", &oid, |s, oid| s.cherry_pick(oid));
    }

    /// Folds a commit into its parent (one-commit interactive rebase).
    #[qslot]
    fn squash_into_parent(&mut self, oid: String) {
        self.ask_on_object("squash", &oid, |s, oid| s.squash_into_parent(oid));
    }

    /// Leaves one commit out of the history, replaying what came after it.
    #[qslot]
    fn drop_commit(&mut self, oid: String) {
        self.ask_on_object("drop", &oid, |s, oid| s.drop_commit(oid));
    }

    /// Replaces one commit's message (`reword_from_fields`).
    #[qslot]
    fn reword_commit(&mut self, oid: String, subject: String, body: String) {
        self.reword_from_fields(oid, subject, body);
    }

    /// Undoes the commit `oid` names in a new commit on top of HEAD.
    #[qslot]
    fn revert(&mut self, oid: String) {
        self.ask_on_object("revert", &oid, |s, oid| s.revert(oid));
    }

    /// The way out of whatever is in progress: `how` is `"continue"` /
    /// `"abort"` / `"skip"` / `"quit"`.
    #[qslot]
    fn resolve_operation(&mut self, how: String) {
        self.settle_operation(how)
    }

    /// Resolves the gathered conflicted paths by taking one side
    /// (`"ours"`/`"theirs"`), in one git command however many were chosen.
    ///
    /// Which branch each side is called is `sideOurs` / `sideTheirs` on
    /// the worktree model — during a rebase the two swap over, so the
    /// wording cannot be worked out from the flag alone.
    #[qslot]
    fn take_side_paths(&mut self, side: String) {
        self.take_side(side)
    }

    /// Opens the chosen conflicted paths in the configured merge tool.
    /// Named paths only: a bare `mergetool` walks every conflict while
    /// holding the write queue.
    #[qslot]
    fn open_mergetool(&mut self) {
        self.run_merge_tool()
    }

    /// Records which merge tool to launch; empty clears the choice.
    #[qslot]
    fn set_merge_tool(&mut self, tool: String) {
        self.ask_session(|s| s.set_merge_tool(tool));
    }

    /// Asks for the configured merge tool; the answer arrives on the
    /// worktree model's `mergeTool`. The status refresh only names it
    /// where something is conflicted, so a settings field has to ask.
    #[qslot]
    fn ask_merge_tool(&mut self) {
        self.with_session(|s| s.ask_merge_tool());
    }

    /// Asks which tools could be offered; the answer lands on `mergeTools`.
    /// Off the write queue, and slow enough that `mergeToolsLoading` is
    /// worth showing while it runs.
    #[qslot]
    fn ask_merge_tools(&mut self) {
        self.list_merge_tools()
    }

    /// Asks what git makes of `oid_hex`'s signature; the answer arrives as
    /// `signatureOid` / `signatureKind` / `signatureCode` / `signatureSigner`.
    #[qslot]
    fn check_signature(&mut self, oid_hex: String) {
        self.look_up_signature(oid_hex)
    }

    /// Shows/hides tags in the graph walk (restarts the stream). Hidden
    /// means every tag off the graph: the rows only a tag reaches and the
    /// chips of tags on rows a branch reaches too — a chip left standing
    /// reads as the switch not working. The sidebar's TAGS list stays, or
    /// the way back would go with it.
    #[qslot]
    fn set_tags_shown(&mut self, shown: bool) {
        self.write_tags_shown(shown)
    }
}
qml_register!(RepoTab, "RepoTab", singleton = false);
