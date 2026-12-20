use super::*;

impl Default for RepoTab {
    // One line per field of the QObject: the length is the struct's width.
    // `qproperty!` binds a direct field, so a narrower body means splitting
    // the tab's QObject itself.
    #[expect(clippy::too_many_lines)]
    fn default() -> Self {
        Self {
            tab_id: 0,
            state: String::new(),
            title: String::new(),
            repo_path: String::new(),
            refs_as_files: true,
            path_limit: None,
            name_rules_seq: 0,
            picker_folder_url: String::new(),
            error: String::new(),
            error_kind: String::new(),
            error_path: String::new(),
            busy_count: 0,
            busy_op: String::new(),
            settled: std::collections::VecDeque::new(),
            settling_told: false,
            outs: std::rc::Rc::default(),
            writes_out_revision: 0,
            tree_writes_out: false,
            tree_writes_settled: 0,
            tree_at_ask: None,
            tree_at_ask_revision: 0,
            tree_settled_seen: 0,
            standing: false,
            replaying: false,
            merge_tools: Vec::new(),
            merge_tools_loading: false,
            remote_names: Vec::new(),
            owners: platitude_core::remote::Owners::default(),
            remote_branch_asked: Optional::none(),
            remote_branch_revision: 0,
            remote_branch_state: String::new(),
            remote_branch_tip: String::new(),
            remote_branch_theirs: 0,
            branch_delete_asked: String::new(),
            branch_delete_merged: String::new(),
            branch_delete_landed: String::new(),
            branch_delete_refused: String::new(),
            gone: crate::ops::Rows::default(),
            gone_seq: 0,
            staging_seq: 0,
            staging_all_out: false,
            staging_moving: Vec::new(),
            staging_unseen: false,
            staging_rows_unseen: false,
            ahead_unseen: false,
            diff_writes_out: false,
            commit_waits: false,
            signature_wanted: String::new(),
            author: Person::default(),
            committer: Person::default(),
            // Assumed fine until the check says otherwise, so startup
            // stays quiet.
            recordable: platitude_core::identity::Recordable::UNKNOWN,
            identity_read: false,
            identity_unread: false,
            merge_ff: platitude_core::identity::MergeFf::default(),
            signs_commits: false,
            signing_format: String::new(),
            signature_oid: String::new(),
            signature_kind: String::new(),
            signature_code: String::new(),
            signature_signer: String::new(),
            pending_paths: Vec::new(),
            discard_count: 0,
            discard_only: String::new(),
            remote_urls: Vec::new(),
            remote_count: 0,
            default_remote: String::new(),
            push_default: String::new(),
            push_default_local: false,
            marked_origin: String::new(),
            head_subject: String::new(),
            head_body: String::new(),
            head_author: Person::default(),
            head_author_differs: false,
            head_author_another: false,
            head_message_seq: 0,
            amend_empties: false,
            amend_watched: false,
            last_write_stopped: false,
            last_write_aside: false,
            last_write_failed_behind: false,
            last_write_rewrote: Vec::new(),
            write_seq: 0,
            discard_seq: 0,
            taken_seq: 0,
            restore_seq: 0,
            restore_how: String::new(),
            paced_seq: 0,
            paced_worktrees: Vec::new(),
            write_watch: crate::models::repo_tab::WriteWatch::default(),
            write_answers: Vec::new(),
            spent_draft: None,
            not_tracked: Vec::new(),
            rows_moved: Vec::new(),
            stash_told: Vec::new(),
            moves_over: Vec::new(),
            reads_failed: Vec::new(),
            answers: crate::ops::Answers::default(),
            menu_stands: crate::ops::MenuStands::default(),
            diff_reread: crate::ops::DiffReread::default(),
            tree_seen: 0,
            tree_emptied: false,
            move_ask_local: String::new(),
            move_ask_start: String::new(),
            move_ask_lost: 0,
            move_ask_follow: false,
            move_ask_tip: String::new(),
            move_ask_onto: String::new(),
            move_ask_seq: 0,
            told_seq: 0,
            unshown: Vec::new(),
            fetching: false,
            pushing: false,
            auto_fetch_seq: 0,
            fetch_failures: 0,
            fetch_failed_id: 0,
            fetch_landed_seq: 0,
            auto_fetch_suspended: false,
            feed: None,
            self_handle: None,
        }
    }
}
impl RepoTab {
    /// Runs `f` with this tab's session, if the tab is still open.
    /// Reads only — a write sent from here is one nothing can wait for;
    /// writes go through [`Self::ask_session`].
    pub(super) fn with_session<R>(
        &self,
        f: impl FnOnce(&Arc<platitude_core::session::RepoSession>) -> R,
    ) {
        crate::hub::with_session(self.tab_id, f);
    }

    /// This tab's door to the one a write leaves the application by
    /// (`hub::ask`), through the press's `gate`. Answers with the id the
    /// session accepted it under — nothing where the gate holds it, with no
    /// session or a closed one.
    ///
    /// Every waiter on a write keys on this id (`ops::Answers`,
    /// `ops::StandIn`, `write_watch`); the watch takes it inside this
    /// call, the only moment the id is anybody's in particular.
    ///
    /// Says what moved, each on its own notify (`settling_changed`,
    /// `commit_waits_changed`): `settling`, and the writes out the Commit
    /// button waits on (`commit_waits`) — a queued write counts from
    /// here. The names the write takes away leave the screen here too, as
    /// the session accepted them ([`Self::took_away`]), so no press can
    /// forget its rows.
    pub(super) fn ask_session(&mut self, gate: Gate<'_>, write: impl Into<Write>) -> Option<u64> {
        self.ask_showing(gate, write, Shown::default())
    }

    /// [`Self::ask_session`] for a delete whose rows the screen knows more
    /// of than its names ([`Shown`]).
    pub(super) fn ask_showing(
        &mut self,
        gate: Gate<'_>,
        write: impl Into<Write>,
        shown: Shown<'_>,
    ) -> Option<u64> {
        // In a stand the door turns the press away itself (`hub::Stand`): a
        // QML `enabled` a turn behind, or a press in the turn of the stand,
        // would reach a session not open yet.
        let accepted = crate::hub::ask(self.tab_id, gate, write);
        self.write_watch
            .asked(accepted.as_ref().map(|asked| asked.id.as_u64()));
        let accepted = accepted?;
        let id = accepted.id.as_u64();
        // Settling from here, on the writes out (`hub::ask`), not from its
        // start: a write queued behind another starts only once that one
        // has answered, and where its kind joins no burst, once it has
        // settled (`session::write`).
        if self.read_holds() {
            self.settling_changed();
        }
        let waiting = self.commit_waits;
        self.read_writes_out(false);
        if self.commit_waits != waiting {
            self.commit_waits_changed();
        }
        let rows = rows_taken(&accepted.removes, shown);
        if !rows.is_empty() {
            self.took_away(&rows, id);
        }
        Some(id)
    }

    /// Runs `f`, then raises the notifies of the members that have their own
    /// — `settling_changed`, `commit_waits_changed`, `unshown_changed` and
    /// `amend_empties_changed`, in that order — for whichever of them `f`
    /// moved: the third for any write joining or leaving `unshown`, so a
    /// binding that asks which of them the push waits for (`push_turns`)
    /// asks again; the last for the amend's answer a drain brings or a
    /// restand takes down. Not around
    /// [`Self::ask_session`], which raises the first two itself — wrapped,
    /// a write it puts out on a settled tab raises `settling_changed`
    /// twice.
    pub(super) fn telling_own_notifies(&mut self, f: impl FnOnce(&mut Self)) {
        let waiting = self.commit_waits;
        let turning = self.unshown.clone();
        let empties = self.amend_empties;
        f(self);
        if self.read_holds() {
            self.settling_changed();
        }
        if self.commit_waits != waiting {
            self.commit_waits_changed();
        }
        if self.unshown != turning {
            self.unshown_changed();
        }
        if self.amend_empties != empties {
            self.amend_empties_changed();
        }
    }

    /// git's answer to any write — no longer waited on by the Commit button
    /// and the diff's marks, as the sink noted ahead of this drain
    /// (`ops::Finished`) — handed to the stage presses by id — refused, a press's rows come back
    /// within this drain, so its one notify tells the refusal about rows
    /// already back on screen; landed, they stay where they went.
    ///
    /// No notify of its own: this runs inside `drain`.
    pub(super) fn write_answered(&mut self, id: u64, failed: bool, reads_from: u64) {
        let moved =
            crate::hub::stage_ahead(self.tab_id, |ahead| ahead.answered(id, failed, reads_from));
        self.read_writes_out(moved);
    }

    /// Copies what the stage presses hold into the plain members bindings
    /// read, moving `staging_seq` where `moved` says the rows did, where a
    /// press no longer out lets its rows' marks go, or where the screen has
    /// caught up with the last press standing (`unseen` — an open diff
    /// waiting in place lands then, `RepoPage.followLanding`), or a part of
    /// the open diff went (`ahead_unseen` — the diff draws again); and
    /// whether the Commit button waits — on a write out, a press holding
    /// the index's writes back (`StageAhead::index_unseen`) or the stand
    /// (`commit_waits`). Answers whether anything `changed` covers moved —
    /// the Commit button's wait has a notify of its own
    /// (`commit_waits_changed`, raised by `telling_own_notifies`).
    pub(super) fn read_writes_out(&mut self, moved: bool) -> bool {
        let unanswered = self.outs.borrow().unanswered_ids();
        let (all_out, moving, unseen, index_unseen, ahead_unseen, diff_writes_out) =
            crate::hub::stage_ahead(self.tab_id, |ahead| {
                (
                    ahead.all_out(),
                    ahead.moving_paths(),
                    ahead.unseen(),
                    ahead.index_unseen(),
                    ahead.ahead_unseen(),
                    unanswered
                        .iter()
                        .any(|id| !ahead.part_on_drawn(*id) && self.moves_tree(*id)),
                )
            });
        // Only a write meeting what the commit relies on (`Door::Commit`): a
        // push, a fetch, a remote's or a tag's delete leave what a commit
        // takes be — and an amend waits for a push, whose `already pushed`
        // tag it reads. The rule `hub::ask` turns the press away on.
        let waits = self.standing || self.commit_gate_holds(index_unseen);
        let staged = moved
            || all_out != self.staging_all_out
            || moving != self.staging_moving
            || unseen != self.staging_rows_unseen
            || index_unseen != self.staging_unseen
            || ahead_unseen != self.ahead_unseen
            || diff_writes_out != self.diff_writes_out;
        if staged {
            self.staging_seq = self.staging_seq.wrapping_add(1);
        }
        self.staging_all_out = all_out;
        self.staging_moving = moving;
        self.staging_rows_unseen = unseen;
        self.staging_unseen = index_unseen;
        self.ahead_unseen = ahead_unseen;
        self.diff_writes_out = diff_writes_out;
        self.commit_waits = waits;
        staged
    }

    /// The session of the worktree this tab was stood in has opened: said to
    /// the hub, whose stand is over once the worktree has drawn where HEAD
    /// is too (`hub::stand_opened`). Every opening calls it, and one nobody
    /// stood for moves nothing.
    pub(super) fn stand_opened(&mut self) {
        crate::hub::stand_opened(self.tab_id);
        self.read_stand();
    }

    /// The stand is let go of without the drawing it waits for, by `why`
    /// (`hub::stand_let_go`).
    pub(super) fn let_stand_go(&mut self, why: crate::hub::LetGo) {
        crate::hub::stand_let_go(self.tab_id, why);
        self.read_stand();
    }

    /// Reads the stand again off the hub's record (`hub::Stand`), at a word
    /// that can end it — the session's opening, the worktree's drawing of
    /// HEAD (`TabMsg::TreeDrawn`), a refusal or a failed read: over there,
    /// it is over here ([`Self::end_stand`]).
    pub(super) fn read_stand(&mut self) {
        if self.standing && !crate::hub::stands_down(self.tab_id) {
            self.end_stand();
        }
    }

    /// The stand is over — the worktree stood in is open and drawn, or the
    /// stand was let go of —, so the wait `RepoTab::restand` raised on
    /// every door comes down. The menus stood on what was drawn while the
    /// tab stood: a write still out has them stand on the worktree's own
    /// reading now (`hold_tree` takes it again).
    fn end_stand(&mut self) {
        self.standing = false;
        if self.tree_at_ask.take().is_some() {
            self.tree_at_ask_revision = self.tree_at_ask_revision.wrapping_add(1);
        }
        self.read_unshown();
        self.read_writes_out(false);
    }

    /// The page has put a status on screen beside HEAD report `seen`;
    /// `emptied` is whether it left the worktree empty.
    ///
    /// Written down before anything asks, because a status and its write
    /// answer are drained apart and either can arrive first.
    pub(super) fn tree_was_read(&mut self, seen: u64, emptied: bool) {
        if seen < self.tree_seen {
            return;
        }
        self.tree_seen = seen;
        self.tree_emptied = emptied;
    }

    /// Behind `takeStashLanding` (`ops::Answers`): the write's fence where
    /// the stash took the tree.
    pub(super) fn stash_landing_taken(&mut self) -> Option<u64> {
        self.answers
            .taken(crate::ops::Kind::Stash, self.tree_seen, self.tree_emptied)
    }

    /// Behind `takeCommitLanding` (`ops::Answers`): the write's fence where
    /// the editor's commit took the whole tree.
    pub(super) fn commit_landing_taken(&mut self) -> Option<u64> {
        self.answers
            .taken(crate::ops::Kind::Commit, self.tree_seen, self.tree_emptied)
    }

    /// Behind `takeDiffRead` (`ops::DiffReread`).
    pub(super) fn diff_reread_taken(&mut self) -> bool {
        self.diff_reread.taken(self.tree_seen)
    }

    /// Behind `noteDiffRead`: the file read again for an answer whose first
    /// report of HEAD is `after`; nothing is armed where that status has
    /// already been read.
    pub(super) fn read_diff_after(&mut self, after: u64) {
        self.diff_reread.read_after(after, self.tree_seen);
    }

    /// A fetch ended, whoever asked for it: counts consecutive failures
    /// and stops the timer after enough — at once where another try would be
    /// told the same until somebody changes something
    /// (`remote::retry_is_idle`; デザイン規約 §リモートから取り込む).
    /// Whoever asked: the fetch button speaks for how fetching is going.
    /// One success, a pressed one too, puts the count back to 0 — else a
    /// press that went through would keep saying the last one failed.
    /// A pull's fetch is not one: it answers as a write (`OperationKind::Pull`)
    /// — the button counts how `git fetch` is doing, and a pull also fails
    /// on a conflict or a dirty tree.
    ///
    /// A pressed one that failed is told as any write is (`refusals()`); the
    /// timer's and the opening's are no answer, so they count (the `!` shows)
    /// but say nothing beyond the button (user decision — ask before
    /// changing) — a machine that slept or went offline fails them as a
    /// matter of course, the reader has nothing to do about it, and a notice
    /// would come down at every interval and every tab opened (the one
    /// exception to a failure being told, デザイン規約 §リモートから取り込む).
    /// The one behind a refused push goes the same way: what was pressed is
    /// the push, whose refusal is told.
    /// `id` is the write it was, which the button's tip sends the reader to
    /// (`fetch_failed_id`), and `error` git's words, empty where it landed.
    pub(super) fn fetch_settled(&mut self, id: u64, error: &str) {
        if error.is_empty() {
            self.fetch_failures = 0;
            self.fetch_landed_seq = self.fetch_landed_seq.wrapping_add(1);
            return;
        }
        self.fetch_failures += 1;
        self.fetch_failed_id = crate::encode::bridge_id(id);
        if !stops_the_timer(self.fetch_failures, error) || self.auto_fetch_suspended {
            return;
        }
        // No timer to stop means nothing suspended and nothing to tell.
        self.auto_fetch_suspended =
            crate::hub::from_session(self.tab_id, |s| s.suspend_auto_fetch()).unwrap_or(false);
    }

    /// Re-reads the faces of the two people git records and of HEAD's author
    /// (`Person::read_avatar`). Answers whether any moved — `|`, not `||`,
    /// which would skip the rest on the first's yes; the caller does the
    /// telling.
    pub(super) fn read_faces(&mut self) -> bool {
        self.author.read_avatar() | self.committer.read_avatar() | self.head_author.read_avatar()
    }

    /// Whether `--reset-author` would change who HEAD is by — its author as
    /// recorded is not the author git records now (`encode::author_replaced`)
    /// —, and whether, as faces go, HEAD's author is another person than the
    /// committer an amend keeping them records (`another_than_committer`): asked
    /// only of a HEAD read and of people read — an author named, a committer
    /// whole —, so until the identity's read lands in the worktree stood in
    /// (`forget_the_worktree`), or where it failed, neither is said. Two
    /// people are two as recorded too (one `.mailmap` spells both), so the
    /// recorded pair is asked first.
    pub(super) fn compare_head_author(&mut self) {
        let head = self.head_author.recorded();
        let differs =
            self.author.named() && crate::encode::author_replaced(head, self.author.recorded());
        let another = crate::encode::author_replaced(head, self.committer.recorded())
            && self.another_than_committer(&self.head_author.shown_email);
        self.head_author_differs = differs;
        self.head_author_another = another;
    }

    /// Whether the author `.mailmap` spells `shown_email` is, as faces go,
    /// another person than the committer a rewrite keeping them records
    /// (`encode::two_people`) — false while that committer is not known
    /// whole.
    pub(super) fn another_than_committer(&self, shown_email: &str) -> bool {
        self.committer.whole()
            && crate::encode::two_people(shown_email, &self.committer.shown_email)
    }

    /// git can record a commit of the identity's own, both people
    /// (`identityReady`) — so far as known: true before the read lands.
    pub(super) fn identity_ready(&self) -> bool {
        self.recordable.meets(platitude_core::identity::Needs::Both)
    }

    /// The last identity read landed — not still out, not failed, where
    /// nothing is known and nothing greys for it.
    fn identity_known(&self) -> bool {
        self.identity_read && !self.identity_unread
    }

    /// git has said it has no name or email for a commit of the identity's
    /// own (`identityMissing`) — the author or the committer: the band's
    /// `SET IDENTITY` and a commit of one's own.
    pub(super) fn identity_missing(&self) -> bool {
        self.identity_known() && !self.identity_ready()
    }

    /// The same for the author alone (`authorMissing`) — what the menus'
    /// rows read beside the committer's (`commits_made_on`).
    pub(super) fn author_missing(&self) -> bool {
        self.identity_known() && !self.recordable.author
    }

    /// The same for the committer, whom every commit git writes names
    /// (`committerMissing`): what a press that keeps another's author —
    /// an amend, a pick, a replay — needs alone (`identity::Needs`).
    pub(super) fn committer_missing(&self) -> bool {
        self.identity_known() && !self.recordable.committer
    }

    /// What a commit made in this tree would be, a merge into `branch` among
    /// them (contract on the `commits_here` slot).
    pub(super) fn commits_made_on(&self, branch: &str) -> crate::encode::CommitsHere {
        crate::encode::CommitsHere {
            people: platitude_core::identity::Recordable {
                author: !self.author_missing(),
                committer: !self.committer_missing(),
            },
            merge_commits: self.merge_ff.never_onto(branch),
        }
    }

    /// Lets HEAD's author go — about a HEAD that may be gone — until the
    /// next read answers.
    pub(super) fn forget_head_author(&mut self) {
        self.head_author = Person::default();
        self.head_author_differs = false;
        self.head_author_another = false;
    }

    /// Decodes the push-force pair QML sends. `expect` is read for
    /// `"lease"` alone: the object its door showed pins the lease, and with
    /// none on screen the lease is git's own, to its remote-tracking ref
    /// (`PushForce::WithTrackingLease`). A pin that names no object is
    /// turned away ([`Self::pin_turned_away`]); the other two words carry
    /// none. An unknown word is a caller's bug and no force at all, not the
    /// plain push (`PushForce::None`): nothing is sent under it.
    pub(super) fn push_force(
        force: &str,
        expect: &str,
    ) -> Result<Option<platitude_core::remote::PushForce>, platitude_core::oid::OidParseError> {
        use platitude_core::remote::PushForce;
        Ok(match force {
            "lease" => Some(match crate::encode::pinned_oid(expect)? {
                Some(expect) => PushForce::WithLease { expect },
                None => PushForce::WithTrackingLease,
            }),
            "force" => Some(PushForce::Force),
            "" => Some(PushForce::None),
            other => {
                crate::encode::unread_word("a push's force", other);
                None
            }
        })
    }

    /// A write turned away before the session over a pin that names no
    /// object — a lease's, or the commit or entry a write is made on:
    /// nothing goes to git. Said to the watch as the door says a
    /// write it turns down ([`Self::ask_session`]) — a waiting reader must
    /// not expect an answer — and answered as that door answers, with no
    /// id. The rows that hand the pin over are the models' own
    /// (`Oid::to_hex`), so this is the belt under them.
    pub(super) fn pin_turned_away(&mut self, what: &str) -> Option<u64> {
        tracing::warn!(what, "turned away: its pin names no object");
        self.write_watch.asked(None);
        None
    }

    /// [`Self::ask_session`] for a write behind a pin as QML handed it
    /// back: asked with what the pin decodes to, and turned away where
    /// it names no object ([`Self::pin_turned_away`]) — the one door of
    /// every such write.
    pub(super) fn ask_pinned<T, W: Into<Write>>(
        &mut self,
        gate: Gate<'_>,
        what: &str,
        pin: Result<T, platitude_core::oid::OidParseError>,
        write: impl FnOnce(T) -> W,
    ) -> Option<u64> {
        match pin {
            Ok(pin) => self.ask_session(gate, write(pin)),
            Err(_) => self.pin_turned_away(what),
        }
    }

    /// [`Self::ask_pinned`] for a write made on the object its row showed
    /// — a name taken off a remote leased to it, a commit rewritten, reset
    /// to, picked or reverted, a stash entry renamed by it: with none to
    /// pin to — an empty pin as much as a malformed one — nothing is asked.
    /// Where the write is two commands, the first has not run either.
    pub(super) fn ask_on_object<W: Into<Write>>(
        &mut self,
        gate: Gate<'_>,
        what: &str,
        object: &str,
        write: impl FnOnce(platitude_core::Oid) -> W,
    ) -> Option<u64> {
        let pin = crate::encode::oid_arg(object).ok_or(platitude_core::oid::OidParseError);
        self.ask_pinned(gate, what, pin, write)
    }

    /// A remote branch as a press on it — or on the local branch that reads
    /// it — is carried ([`TrackedBranch::listed`]), read against the
    /// remotes this tab lists. None where no one remote owns it from a
    /// branch — no branch over there to address, and nothing is asked: the
    /// menu greys what goes there (`menu::Why::branch_there`).
    pub(super) fn tracked(&self, remote_ref: &str) -> Option<TrackedBranch> {
        let tracked = TrackedBranch::listed(remote_ref, &self.owners);
        if tracked.is_none() {
            tracing::info!(remote_ref, "turned away: no one remote owns the row");
        }
        tracked
    }

    /// Moves HEAD, taking uncommitted work along (`TreeWrite::Checkout`):
    /// through the switch's door, to the branch it lands on — a remote
    /// branch's by its ref and the local branch of its name. Behind
    /// `checkout`; no target is a move that goes nowhere, and nothing goes.
    pub(super) fn move_head(
        &mut self,
        target: Option<platitude_core::branch::CheckoutTarget>,
        leaving: bool,
    ) -> bool {
        use platitude_core::branch::CheckoutTarget;
        let Some(target) = target else {
            tracing::warn!("a move that goes nowhere");
            return false;
        };
        let door = match &target {
            // A branch moved to a commit names no remote branch: it relies on
            // the branch alone.
            CheckoutTarget::Branch { name: local } | CheckoutTarget::ForceCreate { local, .. } => {
                Door::Switch { name: local }
            }
            CheckoutTarget::Create { local, reading, .. } => Door::SwitchRemote {
                lands: Some(reading),
                local,
            },
        };
        let write = self.move_write(target.clone(), leaving);
        self.ask_session(Gate::Door(door), write).is_some()
    }

    /// The move to `target` as the session is asked for it: `leaving` a
    /// stopped operation, it puts down the one the question showed
    /// ([`Self::stop_seen`]).
    pub(super) fn move_write(
        &self,
        target: platitude_core::branch::CheckoutTarget,
        leaving: bool,
    ) -> TreeWrite {
        if leaving {
            TreeWrite::CheckoutLeavingOperation {
                target,
                stop: self.stop_seen(),
            }
        } else {
            TreeWrite::Checkout { target }
        }
    }

    /// Whether a write that takes the index whole — a commit, the details
    /// pane's amend of HEAD, a stash, the stopped operation's `--continue` —
    /// is turned away here: a press that writes the index holds it back
    /// (`StageAhead::index_unseen`) — the rows on screen are the press's
    /// word until the status after it is drawn, and git would take its own
    /// index. Not the press a failed status read lets off the wait, which
    /// that rule names: the write goes over rows that are its word still.
    /// Their buttons wait then (`stagingUnseen`, `Words.stagingWait`); this
    /// is the belt under them.
    pub(super) fn staging_turns_away(&self, what: &str) -> bool {
        let stands = crate::hub::stage_ahead(self.tab_id, |ahead| ahead.index_unseen());
        if stands {
            tracing::info!(what, "turned away: a stage press is still standing");
        }
        stands
    }

    /// Asks for the commit slot's two fields ([`Self::commit_write`]).
    ///
    /// The press records the id it was accepted under in the same breath:
    /// the answer cannot say whose press it was, and only its own answer
    /// empties the editor — and only its own tree read, taken after that
    /// answer, lands the page (`ops::Answers`).
    ///
    /// **Not while a stage or unstage press holds it back**
    /// ([`Self::staging_turns_away`]).
    pub(super) fn commit_from_fields(
        &mut self,
        subject: String,
        body: String,
        amend: bool,
        reset_author: bool,
    ) {
        let press = crate::ops::Asked::Commit {
            subject: subject.clone(),
            body: body.clone(),
            amending: amend,
        };
        if self.staging_turns_away("commit") {
            self.answers.asked(None, press);
            return;
        }
        let write = self.commit_write(&subject, &body, amend, reset_author);
        let asked = self.ask_session(Gate::Commit { amend }, write);
        self.answers.asked(asked, press);
    }

    /// The commit slot's two fields, joined and optioned for core, on HEAD
    /// and under the stopped operation as the tab's worktree drew them
    /// ([`Self::head_seen`], [`Self::stop_seen`]).
    pub(super) fn commit_write(
        &self,
        subject: &str,
        body: &str,
        amend: bool,
        reset_author: bool,
    ) -> TreeWrite {
        TreeWrite::Commit {
            message: platitude_core::commit::join_message(subject, body),
            options: platitude_core::commit::CommitOptions {
                amend,
                // Not offered across the bridge: the screen has no road to an
                // empty commit — Commit goes through only with something
                // staged, an amend aside (`WipCommitBlock`), where core adds
                // the flag itself for an empty HEAD (`commit::commit`).
                allow_empty: false,
                reset_author: amend && reset_author,
            },
            head: self.head_seen(),
            stop: self.stop_seen(),
        }
    }

    /// The details pane's save of a commit's message: HEAD is amended,
    /// anything older replayed. Every message the pane saves is HEAD's
    /// (`RepoPage.messageEdit` takes typing on HEAD alone), and the amend
    /// takes what is staged too.
    ///
    /// **Not while a stage or unstage press holds it back**
    /// ([`Self::staging_turns_away`]). Answers whether the queue took it.
    pub(super) fn reword_from_fields(
        &mut self,
        oid: String,
        subject: String,
        body: String,
    ) -> bool {
        if self.staging_turns_away("amend") {
            return false;
        }
        let message = platitude_core::commit::join_message(&subject, &body);
        if message.is_empty() {
            return false;
        }
        let write = self.reword_write(message);
        self.ask_on_head(Gate::Door(Door::Reword), "reword", &oid, write)
            .is_some()
    }

    /// The save of HEAD's message as `message`, for [`Self::ask_on_head`]:
    /// under the stopped operation the tab's worktree drew
    /// ([`Self::stop_seen`]), as the commit slot's amend is
    /// ([`Self::commit_write`]).
    pub(super) fn reword_write(
        &self,
        message: String,
    ) -> impl FnOnce(platitude_core::Oid, platitude_core::session::HeadSeen) -> HistoryWrite + use<>
    {
        let stop = self.stop_seen();
        move |oid, head| HistoryWrite::Reword {
            oid,
            message,
            head,
            stop,
        }
    }

    /// Behind `watchAmend`: says to the session whether an amend is in view,
    /// taking the last answer down as the watch starts — told on its own
    /// notify (`amend_empties_changed`).
    pub(super) fn amend_in_view(&mut self, on: bool) {
        // What moves here is said on its own notifies alone
        // (`amend_empties_changed`, `commit_waits_changed`): the page calls
        // this from its `amendInView` handler, and the tab's whole notify
        // would have that binding read the tab again inside its own change
        // — a loop. Nothing the stage presses hold moved with the box.
        self.amend_watched = on;
        if on && self.amend_empties {
            self.amend_empties = false;
            self.amend_empties_changed();
        }
        // An amend waits on more than a commit (`hub::Gate::Commit`).
        let waiting = self.commit_waits;
        self.read_writes_out(false);
        if self.commit_waits != waiting {
            self.commit_waits_changed();
        }
        self.with_session(|s| s.watch_amend(on));
    }

    /// Behind `holdDraft`: hands the commit editor's words to the hub, under
    /// the commit this tab still waits on where they are the ones it went
    /// out with.
    pub(super) fn keep_draft(&self, subject: String, body: String, amending: bool) {
        let id = self.tab_id;
        let commit = self.answers.commit_of(&subject, &body, amending);
        let draft = crate::hub::Draft {
            subject,
            body,
            amending,
        };
        Hub::with(|hub| hub.hold_draft(id, draft, commit));
    }

    /// The words the hub holds for this tab: empty where it holds none, or
    /// where there is no hub.
    pub(super) fn held_draft(&self) -> crate::hub::Draft {
        Hub::with(|hub| hub.draft(self.tab_id)).unwrap_or_default()
    }

    /// Behind `addWorktree` — through `RepoPage.addWorktreeAt`, a branch
    /// row's menu (`worktreeAddRequested`) and the name box of `Create
    /// worktree here…` (`RepoPage.worktreeFromBox`), in the sidebar and on
    /// the graph; a row's or a form's press ([`crate::hub::Gate::Open`]):
    /// the mode word turned into what core stands the new worktree on, and
    /// the press written down with its folder so the answer can say where to
    /// go. An unknown word, and a tracking one with no commit to start at,
    /// is a caller's bug and makes nothing.
    pub(super) fn worktree_add(
        &mut self,
        path: String,
        mode: &str,
        branch: String,
        start: String,
        follows: &str,
        name: String,
    ) {
        use platitude_core::worktrees::WorktreeOn;
        let on = match mode {
            "new" => WorktreeOn::NewBranch {
                name: branch,
                start,
            },
            "branch" => WorktreeOn::Branch(branch),
            "track" => {
                let Some(at) = crate::encode::oid_arg(&start) else {
                    crate::encode::unread_word("the commit a worktree starts at", &start);
                    return;
                };
                WorktreeOn::Tracking {
                    local: branch,
                    at,
                    reading: platitude_core::remote::TrackingRef::listed(follows),
                }
            }
            other => {
                crate::encode::unread_word("what a new worktree stands on", other);
                return;
            }
        };
        let asked = self.ask_session(
            Gate::Open,
            TreeWrite::AddWorktree {
                path: path.clone(),
                on,
                name,
            },
        );
        self.answers
            .asked(asked, crate::ops::Asked::WorktreeAdd { path });
    }

    /// `git worktree move`: the folder at `from` renamed to `to`, beside it,
    /// from the name box `at`. Whether this tab stands in it is written
    /// down at the press — the answer decides where the tab stands next
    /// (`worktreeMoveAnswers`), and every door holds until it (`pressesOut`).
    /// Says whether the queue took it: only then does an answer come.
    pub(super) fn worktree_move(
        &mut self,
        from: String,
        to: String,
        name: String,
        at: crate::ops::NameBox,
    ) -> bool {
        let asked = self.ask_session(
            Gate::Open,
            TreeWrite::MoveWorktree {
                from: from.clone(),
                to: to.clone(),
                name,
            },
        );
        let standing = self.stands_in(&from);
        let asked_for = crate::ops::Asked::WorktreeMove {
            from,
            to,
            standing,
            at,
        };
        if self.press_asked(asked, asked_for) {
            self.changed();
        }
        asked.is_some()
    }

    /// `asked` went to the queue under `accepted` (`ops::Answers::asked`).
    /// Says whether what the page's doors and buttons wait on moved
    /// (`pressesOut`), for the caller to raise `changed`.
    pub(super) fn press_asked(&mut self, accepted: Option<u64>, asked: crate::ops::Asked) -> bool {
        let before = self.answers.waits();
        self.answers.asked(accepted, asked);
        self.answers.waits() != before
    }

    /// Whether this tab stands in the worktree at `folder`, however the tab
    /// and git spell it.
    pub(super) fn stands_in(&self, folder: &str) -> bool {
        platitude_core::session::same_path_key(&self.repo_path)
            == platitude_core::session::same_path_key(folder)
    }

    /// The reset slot's mode word, turned into core's enum; an unknown
    /// word is a caller's bug and moves nothing, as a commit `oid` names
    /// none of does.
    pub(super) fn reset_head(&mut self, oid: String, mode: String) {
        use platitude_core::branch::ResetMode;
        let mode = match mode.as_str() {
            "soft" => ResetMode::Soft,
            "mixed" => ResetMode::Mixed,
            "hard" => ResetMode::Hard,
            other => {
                crate::encode::unread_word("a reset mode", other);
                return;
            }
        };
        self.ask_on_head(Gate::Open, "reset", &oid, |at, head| TreeWrite::Reset {
            at,
            mode,
            head,
        });
    }

    /// Where the tab's worktree drew HEAD (`hub::drawn_tree`): what a press
    /// acting on it holds its write to as it runs (`session::HeadSeen`).
    pub(super) fn head_seen(&self) -> platitude_core::session::HeadSeen {
        crate::hub::drawn_tree(self.tab_id).head_seen()
    }

    /// The stopped operation as the tab's worktree drew it, or that none
    /// stands (`hub::drawn_stop`): what a press that acts on whatever stands
    /// holds its write to as it runs, as far as `integrate::StopSeen` says.
    pub(super) fn stop_seen(&self) -> platitude_core::integrate::StopSeen {
        crate::hub::drawn_stop(self.tab_id)
    }

    /// [`Self::ask_on_object`] for a write that acts on HEAD's branch, held
    /// to where the tab drew HEAD as it was pressed ([`Self::head_seen`]).
    pub(super) fn ask_on_head<W: Into<Write>>(
        &mut self,
        gate: Gate<'_>,
        what: &str,
        object: &str,
        write: impl FnOnce(platitude_core::Oid, platitude_core::session::HeadSeen) -> W,
    ) -> Option<u64> {
        let head = self.head_seen();
        self.ask_on_object(gate, what, object, |oid| write(oid, head))
    }
}

/// Whether the `failures`th fetch to fail in a row stops the timer, git
/// having said `error` (`RepoTab::fetch_settled`).
fn stops_the_timer(failures: i32, error: &str) -> bool {
    failures >= FETCH_FAILURES_BEFORE_STOP || platitude_core::remote::retry_is_idle(error)
}

#[cfg(test)]
mod tests {
    use super::*;
    use platitude_core::remote::PushForce;

    const SHA1: &str = "a9771664a8219f845abfd8ce6f5d7af521247539";

    /// A tab whose remotes are `names`, each fetching under its own name.
    fn tab_with_remotes(names: &[&str]) -> RepoTab {
        RepoTab {
            owners: crate::models::nav::testkit::owners(names),
            ..RepoTab::default()
        }
    }

    /// A write reads a remote row by the remote that owns it: a row no
    /// remote owns — `gone/feature/x`, no branch on `gone`, to which git
    /// refuses every write — names nothing a write could go to.
    #[test]
    fn a_write_reads_a_remote_row_on_the_remote_that_owns_it() {
        let tab = tab_with_remotes(&["origin", "my/fork"]);
        let far = tab
            .tracked("my/fork/feature/x")
            .map(|row| row.far().clone());
        assert_eq!(
            far.map(|far| (far.remote, far.branch)),
            Some(("my/fork".to_string(), "feature/x".to_string()))
        );
        assert!(
            tab.tracked("gone/feature/x").is_none(),
            "no owner: no write goes there"
        );
    }

    /// A write turned away over its lease says so to the watch: an armed
    /// run is not left waiting for an answer nothing will bring.
    #[test]
    fn a_lease_that_names_no_object_tells_the_watch_the_write_was_turned_away() {
        let mut tab = RepoTab::default();
        assert!(tab.write_watch.arm("probe").is_none());
        assert_eq!(tab.pin_turned_away("probe"), None);
        assert_eq!(tab.write_watch.stage(), "turned-down");
    }

    /// The pin is the lease's alone: a plain push and a force carry none,
    /// whatever came beside the word — and a lease with none on screen is
    /// git's own.
    #[test]
    fn the_force_word_decides_whether_the_pin_is_read() {
        let pinned = platitude_core::Oid::from_hex_str(SHA1).expect("an object name");
        assert_eq!(
            RepoTab::push_force("lease", SHA1),
            Ok(Some(PushForce::WithLease { expect: pinned }))
        );
        assert_eq!(
            RepoTab::push_force("lease", ""),
            Ok(Some(PushForce::WithTrackingLease))
        );
        assert!(RepoTab::push_force("lease", "origin/main").is_err());
        assert_eq!(
            RepoTab::push_force("", "origin/main"),
            Ok(Some(PushForce::None))
        );
        assert_eq!(RepoTab::push_force("force", ""), Ok(Some(PushForce::Force)));
        assert_eq!(
            RepoTab::push_force("force", "origin/main"),
            Ok(Some(PushForce::Force))
        );
    }

    /// A failure that may pass by itself takes three; one that waits on
    /// somebody's hand takes one.
    #[test]
    fn the_timer_stops_at_once_where_no_retry_mends_it() {
        let away = "fatal: unable to access 'https://example.com/r.git/': Could not resolve host";
        assert_eq!(
            [1, 2, 3].map(|failures| stops_the_timer(failures, away)),
            [false, false, true]
        );
        assert!(stops_the_timer(1, "Host key verification failed."));
    }

    /// A fetch that comes back clean ends the run of failures, and says so
    /// on an edge of its own: what the failed ones raised goes down on it
    /// (`RepoPage.absorbFetchRecovery`), which the count alone at zero — a
    /// worktree stood in elsewhere, a timer started again — does not say.
    #[test]
    fn a_fetch_that_lands_ends_the_run_and_says_it_landed() {
        let mut tab = RepoTab::default();
        tab.fetch_settled(4, "away");
        tab.fetch_settled(5, "away");
        assert_eq!((tab.fetch_failures, tab.fetch_landed_seq), (2, 0));
        assert_eq!(tab.fetch_failed_id, 5, "the tip goes to the newest");
        tab.fetch_settled(6, "");
        assert_eq!((tab.fetch_failures, tab.fetch_landed_seq), (0, 1));
        tab.fetch_settled(7, "away");
        tab.forget_the_worktree();
        assert_eq!(
            (tab.fetch_failures, tab.fetch_landed_seq),
            (0, 1),
            "a count put back with nothing fetched is no landing"
        );
    }
}
