//! One tab's feed, drained into the properties QML reads.

use super::*;
use platitude_core::discards::Restored;
use platitude_core::{RemoteWhy, StopPress};

impl RepoTab {
    pub(super) fn drain(&mut self) {
        let Some(feed) = self.feed.clone() else {
            return;
        };
        self.telling_own_notifies(|tab| {
            tab.absorb(feed.drain());
            tab.changed();
        });
    }

    /// Everything the feed had waiting, folded into the properties QML
    /// reads under one `changed()` — which is why the write answers are
    /// kept as a list (`write_answers`). The members with a notify of
    /// their own are told on it as well ([`Self::telling_own_notifies`]).
    #[expect(clippy::too_many_lines)]
    pub(super) fn absorb(&mut self, batch: Vec<TabMsg>) {
        // The last notify's answers are over: an answer read a second time
        // sequences the screen twice off one answer.
        self.write_answers.clear();
        self.spent_draft = None;
        self.not_tracked.clear();
        self.rows_moved.clear();
        self.stash_told.clear();
        self.moves_over.clear();
        self.reads_failed.clear();
        self.paced_worktrees.clear();
        // Every press another model made is waited on before any answer in
        // the batch is read: `hub::ask_pressed` puts its word on after the
        // session took the write, so a write answered at once can be ahead
        // of it on the feed — never in an earlier batch, as the press and
        // the drain are both this thread's. A watch armed for a run's press
        // keeps it here (`write_watch`): this is where its id first reaches
        // the tab.
        for msg in &batch {
            if let TabMsg::Pressed { id, asked } = msg {
                self.answers.asked(Some(*id), asked.clone());
                self.write_watch.asked(Some(*id));
            }
        }
        for msg in batch {
            match msg {
                TabMsg::Opened {
                    title,
                    path,
                    refs_as_files,
                } => {
                    self.state = "open".into();
                    self.title = title;
                    self.refs_as_files = refs_as_files;
                    self.name_rules_seq += 1;
                    // The picker opens beside the repository, not the
                    // linked worktree the tab stands in (`Hub::home_worktree`) —
                    // the worktrees' folder holds only worktrees of this one.
                    let beside = Hub::with(|hub| hub.home_worktree(self.tab_id))
                        .flatten()
                        .unwrap_or_else(|| path.clone());
                    self.picker_folder_url = picker_folder_url(std::path::Path::new(&beside));
                    crate::hub::worktree_opened(self.tab_id, &path);
                    self.repo_path = path;
                    self.stand_opened();
                    // A session of its own, which has not heard the page's
                    // word: an amend in view across a stand stays in view.
                    if self.amend_watched {
                        self.with_session(|s| s.watch_amend(true));
                    }
                }
                TabMsg::OpenFailed {
                    kind,
                    path,
                    message,
                    worktree_why,
                } => {
                    // A linked worktree that would not open is stood back in
                    // the repository's own one
                    // (`TabsModel::stand_home`), and its row alone says so
                    // (`hub::worktree_refused`); only a refusal
                    // with nowhere left to fall reaches the screen. The
                    // doors stay held (`hub::Stand`): let go of here, they
                    // would open for a turn on no worktree before the next
                    // stand.
                    if Hub::with(|hub| hub.home_worktree(self.tab_id))
                        .flatten()
                        .is_some()
                    {
                        crate::hub::worktree_refused(self.tab_id, &path, worktree_why);
                        self.stand_home_asked();
                    } else {
                        self.state = "error".into();
                        self.error_kind = kind.into();
                        self.error_path = path;
                        self.error = message;
                        // Still an answer: the doors are let go of, with
                        // nothing to draw.
                        self.let_stand_go(crate::hub::LetGo::Refused);
                    }
                }
                TabMsg::ReadFailed {
                    op,
                    own_words,
                    command,
                    quiet,
                } => {
                    // A stand whose session has opened is let go of
                    // (`hub::LetGo::ReadFailed`), told or not.
                    self.let_stand_go(crate::hub::LetGo::ReadFailed);
                    if !quiet {
                        self.reads_failed.push(crate::encode::ReadFailure {
                            op,
                            own_words,
                            command,
                        });
                    }
                }
                TabMsg::Author {
                    recorded,
                    merge_ff,
                    sign_commits,
                    signing_format,
                } => {
                    self.recordable = recorded.recordable();
                    self.author.read(recorded.author);
                    self.committer.read(recorded.committer);
                    self.read_faces();
                    self.merge_ff = merge_ff;
                    self.identity_read = true;
                    self.identity_unread = false;
                    self.signs_commits = sign_commits;
                    self.signing_format = signing_format;
                    self.compare_head_author();
                }
                // An answer too: the button stops waiting and says why it cannot be pressed.
                TabMsg::AuthorUnread => {
                    self.identity_read = true;
                    self.identity_unread = true;
                }
                TabMsg::AuthorShown { shown } => {
                    self.author.spelt(shown.author);
                    self.committer.spelt(shown.committer);
                    self.read_faces();
                    self.compare_head_author();
                }
                TabMsg::Signature {
                    oid,
                    kind,
                    code,
                    signer,
                } => self.settle_signature(oid, kind, code, signer),
                TabMsg::Remotes {
                    names,
                    urls,
                    owners,
                    push_default,
                    push_default_local,
                    checkout_default,
                } => {
                    // The marked remote is where pushes go; unmarked,
                    // `origin`, else the first remote. `origin` is the
                    // name of a role, held by the marked remote (user
                    // decision — ask before changing): the name is looked
                    // up only where nothing is marked. A mark naming a
                    // missing remote is ignored — git would take that
                    // name for a URL.
                    let marked = names.iter().find(|r| **r == push_default);
                    self.default_remote = marked
                        .or_else(|| names.iter().find(|r| *r == "origin"))
                        .or_else(|| names.first())
                        .cloned()
                        .unwrap_or_default();
                    self.push_default = marked.cloned().unwrap_or_default();
                    self.push_default_local = push_default_local;
                    // Both keys or none: `git remote rename` moves only the
                    // push's key, and that remote still has the mark to
                    // finish.
                    self.marked_origin = if self.push_default == checkout_default {
                        self.push_default.clone()
                    } else {
                        String::new()
                    };
                    self.remote_count = names.len() as i32;
                    self.remote_names = names;
                    self.remote_urls = urls;
                    self.owners = owners;
                }
                TabMsg::RemoteBranch {
                    target,
                    local,
                    state,
                    tip,
                    theirs,
                } => {
                    self.remote_branch_asked =
                        Optional::some(super::RemoteBranchAsked { target, local });
                    self.remote_branch_revision = self.remote_branch_revision.wrapping_add(1);
                    self.remote_branch_state = state;
                    self.remote_branch_tip = tip;
                    self.remote_branch_theirs = theirs;
                }
                TabMsg::BranchDelete { branch, merged } => {
                    self.branch_delete_asked = branch;
                    self.branch_delete_merged = merged.into();
                }
                TabMsg::HeadMessage { message } => {
                    let (subject, body) = platitude_core::commit::split_message(&message);
                    self.head_subject = subject;
                    self.head_body = body;
                    self.head_message_seq += 1;
                }
                TabMsg::HeadAuthor { author } => {
                    self.head_author.read_head(author);
                    self.read_faces();
                    self.compare_head_author();
                }
                TabMsg::AmendChecked { empties } => self.amend_empties = empties,
                TabMsg::NameRules { path_limit } => {
                    self.path_limit = path_limit;
                    self.name_rules_seq += 1;
                }
                TabMsg::AutoFetch {
                    id,
                    kind,
                    running,
                    error,
                } => {
                    if running {
                        self.started_unshown(id, kind);
                    } else {
                        self.auto_fetch_seq += 1;
                        self.fetch_settled(id, &error);
                    }
                }
                TabMsg::MoveNeedsAsk {
                    local,
                    start,
                    lost,
                    seen,
                    follow,
                } => {
                    self.move_ask_local = local;
                    self.move_ask_start = start;
                    self.move_ask_lost = lost;
                    self.move_ask_tip = seen.tip.to_hex();
                    self.move_ask_onto = seen.onto.to_hex();
                    self.move_ask_follow = follow;
                    self.move_ask_seq += 1;
                }
                TabMsg::NotTracking(told) => self.not_tracked.push(told),
                TabMsg::RowRefMoved(told) => self.rows_moved.push(told),
                TabMsg::StashTold { id, report } => self.stash_told.push(StashNews {
                    id: crate::encode::bridge_id(id),
                    report: Reported::of(report),
                }),
                TabMsg::MoveRanOver { local, count } => {
                    self.moves_over
                        .push(crate::encode::MoveOver { local, count });
                }
                TabMsg::DiscardsChanged { restored } => {
                    self.discard_seq += 1;
                    if restored.is_empty() {
                        self.taken_seq += 1;
                    } else {
                        self.restore_how = restore_how(&restored).to_string();
                        self.restore_seq += 1;
                    }
                }
                TabMsg::MergeTools { names, settled } => {
                    self.merge_tools = names;
                    // The fast half arrives first; the indicator turns
                    // until the slow read lands.
                    if settled {
                        self.merge_tools_loading = false;
                    }
                }
                // Arrives between this write's start and its end, so the
                // flag is already standing when the answer below is read.
                TabMsg::WriteStopped => self.last_write_stopped = true,
                TabMsg::WriteAside => self.last_write_aside = true,
                TabMsg::WriteFailedBehind => self.last_write_failed_behind = true,
                TabMsg::WriteRewrote(became) => self.last_write_rewrote = became,
                TabMsg::PacedRead { worktree: None } => {
                    self.paced_seq = self.paced_seq.wrapping_add(1)
                }
                TabMsg::PacedRead {
                    worktree: Some(path),
                } => self.paced_worktrees.push(path),
                TabMsg::WriteState {
                    id,
                    kind,
                    running,
                    error,
                    own_words,
                    report,
                    head_seq,
                    reads_from,
                } => {
                    if running {
                        // Out already where this tab or another model asked
                        // for it (`hub::ask`); one that started without going
                        // on there goes on here.
                        self.put_out(id, None);
                        self.started_unshown(id, kind);
                        self.replaying = kind.replays_history();
                        self.busy_op = kind.label().to_string();
                        // Whatever the last write left standing, this one
                        // has not stopped yet — nor landed, aside or
                        // with a failure behind it.
                        self.last_write_stopped = false;
                        self.last_write_aside = false;
                        self.last_write_failed_behind = false;
                        self.last_write_rewrote.clear();
                        self.read_writes_out(false);
                    } else {
                        self.settle_write(
                            id,
                            kind,
                            (error, own_words),
                            report,
                            head_seq,
                            reads_from,
                        );
                    }
                }
                // The last of the three boundaries as the session says it;
                // the tab's own comes a call later (`settle_heard`). An
                // unasked fetch settles too, under an id nothing here
                // started.
                TabMsg::WriteSettled { id } => self.settle_heard(id),
                TabMsg::WriteFootprint { id, footprint } => self.put_out(id, Some(footprint)),
                TabMsg::OutsMoved => self.outs_heard(),
                TabMsg::TreeDrawn => self.read_stand(),
                TabMsg::Pressed { .. } => {}
                TabMsg::ReadFor { id } => self.read_for_heard(id),
                TabMsg::LeftAnswered {
                    id,
                    kind,
                    error,
                    own_words,
                    report,
                } => self.left_answered(id, kind, (error, own_words), report),
                TabMsg::PressLetGo => {
                    self.let_presses_off();
                    self.read_writes_out(false);
                }
                TabMsg::StatusUnread { id } => {
                    crate::hub::stage_ahead(self.tab_id, |ahead| ahead.read_failed(id));
                    self.let_presses_off();
                    self.read_writes_out(false);
                }
            }
        }
        if !self.not_tracked.is_empty()
            || !self.rows_moved.is_empty()
            || !self.stash_told.is_empty()
            || !self.moves_over.is_empty()
            || !self.reads_failed.is_empty()
        {
            self.told_seq += 1;
        }
    }

    /// The session says the write under `id` settled: everything it
    /// invalidated has been read again and published — onto the feeds,
    /// which is not yet into the models.
    ///
    /// Each of those publishes posted its model's drain before the settle
    /// was pushed, but the drain handing the settle over may have been
    /// posted ahead of them all: a drain takes whatever its feed holds when
    /// it runs, not what it held when it was posted (`hub::Feed`). So the
    /// write is not through here. The tab posts itself a call instead
    /// (`self_handle`), which Qt delivers behind everything posted by now
    /// — posted events of one priority go out in posting order (qthread.cpp,
    /// `QPostEventList::addEvent` appends; the drains' wakes are posted the
    /// same way, `hub::Wake`) — and the write is through where that call
    /// runs ([`Self::settle_drained`]). Not a message on this tab's feed:
    /// the next of its drains takes that, and one more may be standing
    /// ahead of the models'. Not `Qt.callLater`: it shares one engine-wide
    /// tick and rides one posted earlier, so it orders nothing.
    ///
    /// The id is kept for the log's receipts at once (`settled`): a
    /// completion read between here and the call still waits on that
    /// receipt.
    fn settle_heard(&mut self, id: u64) {
        self.settled.push_back(id);
        if self.settled.len() > KEEP_SETTLED {
            self.settled.pop_front();
        }
        // Where the call runs, the tab tells QML what moved.
        if let Some(me) = &self.self_handle {
            me.invoke_mut(move |tab| tab.telling_own_notifies(|tab| tab.settle_told(id)));
        }
    }

    /// The stage presses a failed status read let off
    /// (`ops::StageAhead::let_off`) leave the writes out as at a settle:
    /// their own settle waits for a status that lands.
    fn let_presses_off(&mut self) {
        for id in crate::hub::stage_ahead(self.tab_id, |ahead| ahead.let_off()) {
            self.out_settled(id);
        }
    }

    /// The session standing read again for `id`, a write of a session that
    /// went (`RepoSession::read_for`): through the same posted call as a
    /// settle ([`Self::settle_heard`]), since the read's listings may sit in
    /// a drain of the models' not run yet — off the writes out where the
    /// call runs, and a delete's rows with it. No log receipt: the write's
    /// log went with its session.
    fn read_for_heard(&mut self, id: u64) {
        if let Some(me) = &self.self_handle {
            me.invoke_mut(move |tab| {
                tab.telling_own_notifies(|tab| {
                    if tab.read_for_drained(id) {
                        tab.changed();
                    }
                });
            });
        }
    }

    /// Behind the call [`Self::read_for_heard`] posted for `id`. Answers
    /// whether anything `changed` covers moved.
    pub(super) fn read_for_drained(&mut self, id: u64) -> bool {
        let rows = self.delete_read_for(id);
        self.settle_drained(id) || rows
    }

    /// [`Self::settle_drained`] where a posted call runs it, telling QML
    /// what moved under `changed` — the diff's marks (`diffWritesOut`), the
    /// stage presses' members: no drain tells for a posted call, and
    /// [`Self::telling_own_notifies`] tells only its own four.
    fn settle_told(&mut self, id: u64) {
        if self.settle_drained(id) {
            self.changed();
        }
    }

    /// Behind the call [`Self::settle_heard`] posted for
    /// `id`: every drain carrying what that write left has run, so its
    /// reads are in the models — the run's watch opens on it (by id), the
    /// tab stops settling for it, and the ring of a fetch or a push stops
    /// turning for it (`unshown`). Drawn is not promised
    /// (`AutoShotDriver`), and a read the settle does not wait for — the
    /// tip's reach (`session::write::settle_after`) — may land after. A
    /// write asked for since keeps the tab settling. Answers whether
    /// anything `changed` covers moved ([`Self::read_writes_out`]).
    pub(super) fn settle_drained(&mut self, id: u64) -> bool {
        self.write_watch.settled(id);
        self.out_settled(id);
        // An amend waits for a write meeting it until it settles
        // (`hub::Gate::Commit`), and a session's that went until the read
        // for it lands (`Outs::unanswered`).
        let moved = self.read_writes_out(false);
        self.unshown.retain(|(out, _)| *out != id);
        self.read_unshown();
        moved
    }

    /// A write has started, whoever asked for it: what it leaves is on
    /// its way to the screen until [`Self::settle_drained`] (`unshown`).
    fn started_unshown(&mut self, id: u64, kind: OperationKind) {
        if !self.unshown.iter().any(|(out, _)| *out == id) {
            self.unshown.push((id, kind));
        }
        self.read_unshown();
    }

    /// Copies what `unshown` holds into the two members the toolbar's
    /// rings bind to, and `busy_count`: of `unshown`, the writes git has not
    /// answered — as the sink noted ahead of the drain (`ops::Finished`) —
    /// that are not a fetch nobody pressed, and the stand. Whoever moved
    /// them tells (`telling_own_notifies`, `changed`).
    pub(super) fn read_unshown(&mut self) {
        let finished = self.outs.borrow().finished();
        let running = self
            .unshown
            .iter()
            .filter(|(id, kind)| kind.asked_for() && !finished.has(*id))
            .count();
        self.busy_count = i32::try_from(running)
            .unwrap_or(i32::MAX)
            .saturating_add(i32::from(self.standing));
        self.fetching = self.unshown.iter().any(|(_, kind)| {
            matches!(
                kind,
                OperationKind::Fetch | OperationKind::AutoFetch | OperationKind::OpenFetch
            )
        });
        self.pushing = self
            .unshown
            .iter()
            .any(|(_, kind)| *kind == OperationKind::Push);
    }

    /// This notify's answers `way` takes, in the order they came, as QML
    /// reads each: which answer goes which way is the function's to say
    /// (`answer`).
    pub(super) fn answers_as<T>(&self, way: impl Fn(&WriteAnswer) -> Option<T>) -> Vec<T> {
        self.write_answers.iter().filter_map(way).collect()
    }

    /// The first of them — for a press one at a time waits as.
    pub(super) fn answer_as<T>(&self, way: impl Fn(&WriteAnswer) -> Option<T>) -> Option<T> {
        self.write_answers.iter().find_map(way)
    }

    /// What git makes of one commit's signature, for the pane — dropped
    /// if the question moved on meanwhile (`signature_wanted`).
    pub(super) fn settle_signature(
        &mut self,
        oid: String,
        kind: String,
        code: String,
        signer: String,
    ) {
        if oid != self.signature_wanted {
            tracing::debug!(
                answered = %oid,
                asked = %self.signature_wanted,
                "signature answer about a selection left behind"
            );
            return;
        }
        self.signature_oid = oid;
        self.signature_kind = kind;
        self.signature_code = code;
        self.signature_signer = signer;
    }

    /// One write's answer, turned into meanings on this side of the bridge
    /// (app-ui.md: no business logic in QML) and handed to whoever pressed
    /// for it.
    ///
    /// A press that wrote its id down (`ops::Answers`) is handed its
    /// answer, which goes to the page with it (`answer`) — as does every
    /// answer, the refusals told and each acted on for what its kind means;
    /// a delete's rows (`ops::StandIn`) are handed every answer beside it.
    /// One drain notifies once, so every answer stays on the list: none
    /// stands for the rest.
    pub(super) fn settle_write(
        &mut self,
        id: u64,
        kind: OperationKind,
        (error, own_words): (String, String),
        report: Option<platitude_core::WriteReport>,
        head_seq: u64,
        reads_from: u64,
    ) {
        self.read_unshown();
        if self.busy_count == 0 {
            self.busy_op = String::new();
            self.replaying = false;
        }
        // Who said no and what about. It rides the answer below: a drain
        // can bring several, each with its own report.
        let reported = report.is_some();
        let kept = kept_anyway(report.as_ref());
        let report = report.map(Reported::of);
        // A fetch the user asked for counts as the timer's do.
        if kind == OperationKind::Fetch {
            self.fetch_settled(id, &error);
        }
        let landed = error.is_empty();
        // A name taken here may be one a restore was to go under, and a
        // branch or tag made on a lost commit holds it again: the open log
        // reads again (`RepoTab.discardSeq`) — whatever failed behind the
        // name.
        if (landed || kept || self.last_write_failed_behind) && names_taken(kind) {
            self.discard_seq += 1;
        }
        // Puts back the rows a delete took off the screen, by id;
        // `reads_from` is what the listings that remove them for good
        // are measured against (`ops_delete::delete_answered`).
        self.delete_answered(id, !landed, reads_from);
        // The same for the file rows a stage moved, and the Commit button
        // waiting on them (`ops_stage::write_answered`). What the answer
        // says is still the page's: the refusal's words (`refusals()`), the
        // open diff read again (`AnswerMeaning`).
        self.write_answered(id, !landed, reads_from);
        // Stopped part-way answers with the worktree: there is no
        // commit at the tip to go to (`last_write_stopped`, raised by
        // the message before this one). `FastForward` (the pull of a
        // branch aside) is not here: the selection and the view stay —
        // what moved is not the branch the tree is on; its chip moves. So
        // for a pull whose branch HEAD had left as git was to run
        // (`last_write_aside`).
        let at_tip = landed
            && !self.last_write_stopped
            && !self.last_write_aside
            && matches!(
                kind,
                OperationKind::Revert
                    | OperationKind::CherryPick
                    | OperationKind::Merge
                    | OperationKind::Pull
            );
        self.write_seq += 1;
        let outcome = crate::ops::Outcome {
            failed: !landed,
            reported,
            head_seq,
        };
        // git refuses `-d` before it deletes anything; a report says the
        // far side's half failed after the branch here went.
        if !landed && !reported && self.answers.asks_branch_delete(id) {
            self.outs.borrow_mut().turned_down_untouched(id);
        }
        // Handed to whoever named this write at the press. A plain delete's
        // answer is the card's, which reads it by name.
        let press = self.answers.answered(id, outcome);
        if press
            .as_ref()
            .is_some_and(|press| matches!(press.asked, crate::ops::Asked::BranchDelete { .. }))
        {
            self.read_branch_delete_out();
        }
        // Kept whole, with the press it answers (`write_answers`).
        let answer = WriteAnswer {
            id,
            kind,
            landed,
            stopped: self.last_write_stopped,
            at_tip,
            failed_behind: self.last_write_failed_behind,
            rewrote: std::mem::take(&mut self.last_write_rewrote),
            error,
            own_words,
            head_seq,
            report,
            kept,
            press,
            left: false,
        };
        // The middle of the write's three boundaries, and the answer a run
        // reads until it arms again — made only for the write the watch
        // holds. Matched by equality: the ids are not a sequence
        // (`write_watch`).
        self.write_watch.answered(id, || Answer::of(&answer));
        self.write_answers.push(answer);
    }

    /// git answered the write `id` of a session this tab has left
    /// (`TabMsg::LeftAnswered`, `error` empty for a landing): handed to the
    /// press here that still waits on it — a branch's push, whose mark the
    /// page sets or puts down (`ops::Answers::stand_elsewhere`) —; else a
    /// refusal is told as one nobody here pressed for, in its turn among
    /// the notify's refusals (`refusals()`) — never acted on for what its
    /// kind means here (`answerMeanings()`) — but that the rows a refused
    /// delete took off come back with it (`ops::StandIn`), and the commits
    /// it keeps off the graph of the session standing
    /// (`RepoSession::left_refused`). Counted in `write_seq`; its count went
    /// with that session, and it leaves the writes out at the read made for
    /// it ([`Self::read_for_heard`]). A commit's landing takes the draft
    /// holding its words, and the boxes' where this page has them
    /// (`spent_draft`). A landing nothing here waits on says nothing.
    pub(super) fn left_answered(
        &mut self,
        id: u64,
        kind: OperationKind,
        (error, own_words): (String, String),
        report: Option<platitude_core::WriteReport>,
    ) {
        let failed = !error.is_empty();
        if failed {
            self.delete_answered(id, failed, 0);
            self.with_session(|s| s.left_refused(id));
        } else {
            let tab_id = self.tab_id;
            let spent = Hub::with(|hub| hub.commit_landed(tab_id, id)).flatten();
            if spent.is_none() && !self.answers.waits_on(id) {
                return;
            }
            self.spent_draft = spent.or(self.spent_draft.take());
        }
        self.write_seq += 1;
        let reported = report.is_some();
        let outcome = crate::ops::Outcome {
            failed,
            reported,
            head_seq: 0,
        };
        let press = self.answers.answered(id, outcome);
        self.write_answers.push(WriteAnswer {
            id,
            kind,
            landed: !failed,
            stopped: false,
            at_tip: false,
            failed_behind: false,
            rewrote: Vec::new(),
            error,
            own_words,
            head_seq: 0,
            kept: kept_anyway(report.as_ref()),
            report: report.map(Reported::of),
            press,
            left: true,
        });
    }
}

/// Refused, git kept what the write made all the same (`WriteAnswer::kept`).
fn kept_anyway(report: Option<&platitude_core::WriteReport>) -> bool {
    report.is_some_and(|report| report.kind == ReportKind::WorktreeHookFailed)
}

impl Reported {
    /// Who said no and what about, in the word the page picks the report's
    /// lines by ([`report_word`]).
    fn of(report: platitude_core::WriteReport) -> Self {
        Self {
            kind: report_word(report.kind),
            remote: report.remote,
            name: report.name,
            fact: report.fact,
            files: report.files,
        }
    }
}

/// The word the page picks a report's two lines by (`ReportWords.writeReported`,
/// `ReportWords.writeReportedWhy`). A far-side refusal is two words, what was
/// asked and what for (`update-rule`), as is a press on a stopped operation
/// (`move-stop-ended`): the heading turns on the first, the line under it on
/// the second.
fn report_word(kind: ReportKind) -> String {
    let word = match kind {
        ReportKind::RemoteDelete(why) => return format!("delete-{}", remote_why_word(why)),
        ReportKind::RemoteUpdate(why) => return format!("update-{}", remote_why_word(why)),
        ReportKind::PrePush => "pre-push",
        ReportKind::PrePushDelete => "pre-push-delete",
        ReportKind::Outdated => "outdated",
        ReportKind::Moved => "moved",
        ReportKind::MovedDelete => "moved-delete",
        ReportKind::TagElsewhere => "tag-elsewhere",
        ReportKind::Commit => "commit",
        ReportKind::CommitHook => "commit-hook",
        ReportKind::CommitUnsigned => "commit-unsigned",
        ReportKind::CommitLocked => "commit-locked",
        ReportKind::StaleStage => "stale-stage",
        ReportKind::StaleUnstage => "stale-unstage",
        ReportKind::StaleDiscard => "stale-discard",
        ReportKind::ConflictedPart => "conflicted-part",
        ReportKind::StageLocked => "stage-locked",
        ReportKind::UnstageLocked => "unstage-locked",
        ReportKind::DiscardLocked => "discard-locked",
        ReportKind::RenameRefused => "rename",
        ReportKind::RenameLocked => "rename-locked",
        ReportKind::RenameUnfinished => "rename-unfinished",
        ReportKind::HalfRenamed => "half-rename",
        ReportKind::StashRenameRefused => "stash-rename",
        ReportKind::StashRenameLocked => "stash-rename-locked",
        ReportKind::StashGone => "stash-gone",
        ReportKind::StashHalfApplied => "stash-half",
        ReportKind::StashLeftOut => "stash-left-out",
        ReportKind::StashWorkInTheWay => "stash-work-in-the-way",
        ReportKind::StashKept => "stash-kept",
        ReportKind::StashDeletionUntracked => "stash-deletion-untracked",
        ReportKind::StashLeftStaged => "stash-left-staged",
        ReportKind::StashStagedUnapplied => "stash-staged-unapplied",
        ReportKind::StashOverConflicts => "stash-over-conflicts",
        ReportKind::StashIndexChanged => "stash-index-changed",
        ReportKind::StashOverIgnored => "stash-over-ignored",
        ReportKind::CarriedOverConflicts => "carried-over-conflicts",
        ReportKind::CarriedIndexChanged => "carried-index-changed",
        ReportKind::CarriedOverIgnored => "carried-over-ignored",
        ReportKind::WorktreeKept => "worktree-kept",
        ReportKind::WorktreeLocked => "worktree-locked",
        ReportKind::WorktreeRemoveRefused => "worktree-refused",
        ReportKind::WorktreeHalfRemoved => "worktree-half",
        ReportKind::WorktreeNotAdded => "worktree-not-added",
        ReportKind::WorktreePlaceTaken => "worktree-place-taken",
        ReportKind::WorktreeBranchLeft => "worktree-branch-left",
        ReportKind::WorktreeHookFailed => "worktree-hook",
        ReportKind::WorktreeFolderTaken => "worktree-folder-taken",
        ReportKind::CarriedInTheWay => "carried-in-the-way",
        ReportKind::CarriedFileInTheWay => "carried-file-in-the-way",
        ReportKind::CarriedUnread => "carried-unread",
        ReportKind::CarriedRefused => "carried-refused",
        ReportKind::CarriedLocked => "carried-locked",
        ReportKind::WorktreeNotRenamed => "worktree-not-renamed",
        ReportKind::WorktreeRenameTaken => "worktree-rename-taken",
        ReportKind::RewriteAcrossMerge => "across-merge",
        ReportKind::RewriteOffBranch => "off-branch",
        ReportKind::FoldFirstCommit => "fold-first",
        ReportKind::RewriteUnfetchedBase => "unfetched-base",
        ReportKind::DropAllCommits => "drop-all",
        ReportKind::RewriteTipMoved => "tip-moved",
        ReportKind::RewriteWhileStanding => "op-standing",
        ReportKind::HeadLeft => "head-left",
        ReportKind::HeadMoved => "head-moved",
        ReportKind::BranchMoved => "branch-moved",
        ReportKind::BranchGone => "branch-gone",
        ReportKind::TagMoved => "tag-moved",
        ReportKind::TagGone => "tag-gone",
        ReportKind::StopMoved(press) => return format!("{}stop-moved", stop_press_word(press)),
        ReportKind::StopEnded(press) => return format!("{}stop-ended", stop_press_word(press)),
        ReportKind::WhileStanding(press) => return format!("{}standing", stop_press_word(press)),
        ReportKind::NeedsLfs => "needs-lfs",
        ReportKind::CopyRefused => "copy-refused",
        ReportKind::PullUntracked => "pull-untracked",
        ReportKind::RestoreRemoteTaken => "restore-remote-taken",
        ReportKind::RestoreWorktreeGone => "restore-worktree-gone",
        ReportKind::RewritePreRebase => "pre-rebase",
        ReportKind::RewriteUnsigned => "rewrite-unsigned",
        ReportKind::RewriteCommitHook => "rewrite-commit-hook",
        ReportKind::RewriteLocked => "rewrite-locked",
        ReportKind::RewriteUntrackedInTheWay => "rewrite-untracked",
    };
    word.to_string()
}

fn remote_why_word(why: RemoteWhy) -> &'static str {
    match why {
        RemoteWhy::Rule => "rule",
        RemoteWhy::Rewrite => "rewrite",
        RemoteWhy::NoDeletes => "no-deletes",
        RemoteWhy::CheckedOut => "checked-out",
        RemoteWhy::Current => "current",
        RemoteWhy::TooLarge => "too-large",
        RemoteWhy::Shallow => "shallow",
        RemoteWhy::Locked => "locked",
        RemoteWhy::Other => "refused",
    }
}

/// What a press held to the stopped operation, or to none, was, in front of
/// what became of the stop or of the one found standing; nothing in front for a
/// way out.
fn stop_press_word(press: StopPress) -> &'static str {
    match press {
        StopPress::WayOut => "",
        StopPress::Leave => "move-",
        StopPress::Commit => "commit-",
        StopPress::Amend => "amend-",
        StopPress::Reword => "reword-",
        StopPress::Stage => "stage-",
        StopPress::Unstage => "unstage-",
        StopPress::Stash => "stash-",
        StopPress::Reset => "reset-",
        StopPress::Merge => "merge-",
        StopPress::CherryPick => "cherry-pick-",
        StopPress::Revert => "revert-",
        StopPress::Rebase => "rebase-",
        StopPress::Squash => "squash-",
        StopPress::Drop => "drop-",
        StopPress::Pull => "pull-",
    }
}

/// Whether a write of this kind can take a name a discard log's restore
/// would go under (decided as the list is read, `discards::Restore`) — a worktree made takes its
/// folder and the branch it makes — or hold a lost commit again.
fn names_taken(kind: OperationKind) -> bool {
    matches!(
        kind,
        OperationKind::Branch
            | OperationKind::Tag
            | OperationKind::Checkout
            | OperationKind::Worktree
    )
}

/// How a restore's work came back, as the page words it: the least whole
/// of its parts.
fn restore_how(restored: &[Restored]) -> &'static str {
    if restored.contains(&Restored::AsStash) {
        "stash"
    } else if restored.contains(&Restored::Unstaged) {
        "unstaged"
    } else {
        "whole"
    }
}
