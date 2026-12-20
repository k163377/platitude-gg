//! The one place a core session event turns into a feed message.

use super::*;

/// Routes core session events into the per-tab feeds. Runs on background
/// tokio threads, blocking only for the short feed locks.
pub(super) struct BridgeSink {
    pub(super) feeds: Arc<Feeds>,
    /// Which session of its tab this is, stamped on the command log's
    /// messages (`CommandMsg`).
    run: u64,
    /// Set when the tab was released or closed. A write the close let run
    /// on (`RepoSession::close`) answers late, possibly into the fresh
    /// session a reselected tab opened over the same `Feeds`; retired, it
    /// goes nowhere — but its answer told as the left session's
    /// ([`Self::owes_left_answer`]).
    pub(super) retired: std::sync::atomic::AtomicBool,
    /// Set when the tab was closed: no page will stand for it again, so
    /// nothing is told at all.
    closed: std::sync::atomic::AtomicBool,
    /// The writes asked of this session git has answered, noted for the
    /// tab's writes out whatever became of the page (`ops::Finished`).
    finished: Arc<crate::ops::Finished>,
    /// The same for a page that stays (`Hub::restand_tab`): reads about the
    /// worktree being left are dropped, but the command log still hears how a
    /// write that ran on ended — its row is on screen.
    retired_for_reads: std::sync::atomic::AtomicBool,
    /// The refs snapshot the tab last had its remotes from. A quiet tick
    /// republishes the same one (`session::chips`), and the tab is woken
    /// only for a new one. Weak, so the sink keeps nothing alive.
    remotes_told: Mutex<std::sync::Weak<RefsSnapshot>>,
}

impl BridgeSink {
    /// A sink for run `run` of the tab whose feeds are `feeds`, noting git's
    /// answers into the tab's writes out (`finished`, `ops::Outs::finished`).
    pub(super) fn new(feeds: Arc<Feeds>, run: u64, finished: Arc<crate::ops::Finished>) -> Self {
        Self {
            feeds,
            run,
            retired: std::sync::atomic::AtomicBool::new(false),
            closed: std::sync::atomic::AtomicBool::new(false),
            finished,
            retired_for_reads: std::sync::atomic::AtomicBool::new(false),
            remotes_told: Mutex::new(std::sync::Weak::new()),
        }
    }

    /// git answered an asked write: noted whether or not the event goes on.
    /// Noted before the sink reads whether it carries the event
    /// ([`Self::answer_not_carried`]): the page retires the sink before it
    /// closes its writes out (`ops::Outs::close_all`), so an answer noted
    /// first leaves with the close, and one noted after it is read as not
    /// carried — never left closed and answered with nobody told.
    fn note_answer(&self, event: &SessionEvent) -> bool {
        match event {
            SessionEvent::WriteFinished { id, kind, .. } if kind.asked_for() => {
                self.finished.note(id.as_u64());
                true
            }
            _ => false,
        }
    }

    /// An answer noted ([`Self::note_answer`]) that the sink does not carry
    /// — retired, or a page that stays standing elsewhere: the tab's page is
    /// woken to take a write of a session that went off its writes out
    /// (`ops::Outs::prune_closed`), and the answer is told where it is owed
    /// ([`Self::owes_left_answer`]).
    fn answer_not_carried(&self, event: &SessionEvent) {
        if let SessionEvent::WriteFinished {
            id,
            kind,
            error,
            own_words,
            report,
            ..
        } = event
        {
            if self.owes_left_answer(*kind, error.is_some()) {
                self.feeds.tab.push(TabMsg::LeftAnswered {
                    id: id.as_u64(),
                    kind: *kind,
                    error: error.clone().unwrap_or_default(),
                    own_words: own_words.clone().unwrap_or_default(),
                    report: report.clone(),
                });
            }
            self.feeds.tab.push(TabMsg::OutsMoved);
        }
    }

    /// git answered a write this session ran on for a page that stands
    /// elsewhere now (`retire_reads`): a refusal is heard there
    /// (`TabMsg::LeftAnswered`) — by the press that still waits on it, a
    /// branch's push, or as one nobody pressed for, told as any refusal — for
    /// the reader asked for it and is to hear how it ended, wherever the tab
    /// stands. A landing says nothing on the page — what it left is the
    /// worktree left's —; the ones something here waits on are told all the
    /// same (`msg::told_where_left`). Retired whole as its
    /// tab left the front (`retire`), the answer waits in the tab's feed for
    /// the page that stands for it when it comes back (kept as a session
    /// opens: `TabMsg::outliving_its_session`); a closed tab's (`close`)
    /// tells nothing.
    fn owes_left_answer(&self, kind: OperationKind, refused: bool) -> bool {
        !self.closed.load(std::sync::atomic::Ordering::SeqCst)
            && super::msg::told_where_left(kind, refused)
    }

    /// Whether `event` still goes through: everything until retired; after
    /// `retire_reads`, the command log alone.
    fn carries(&self, event: &SessionEvent) -> bool {
        use std::sync::atomic::Ordering::SeqCst;
        if self.retired.load(SeqCst) {
            return false;
        }
        !self.retired_for_reads.load(SeqCst)
            || matches!(
                event,
                SessionEvent::CommandStarted { .. } | SessionEvent::CommandFinished { .. }
            )
    }

    /// Whether `snapshot` is the one the tab already has its remotes
    /// from, marking it as told either way.
    fn remotes_already_told(&self, snapshot: &Arc<RefsSnapshot>) -> bool {
        let mut told = match self.remotes_told.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        if std::sync::Weak::ptr_eq(&told, &Arc::downgrade(snapshot)) {
            return true;
        }
        *told = Arc::downgrade(snapshot);
        false
    }

    /// No more of this session's answers reach the feeds, but what is told
    /// as the left session's (`TabMsg::LeftAnswered`).
    pub(super) fn retire(&self) {
        self.retired
            .store(true, std::sync::atomic::Ordering::SeqCst);
    }

    /// Retired, and its tab closed: nothing reaches the feeds.
    pub(super) fn close(&self) {
        self.retire();
        self.closed.store(true, std::sync::atomic::Ordering::SeqCst);
    }

    /// Only the command log's messages reach the feeds from now on (see
    /// `retired_for_reads`).
    pub(super) fn retire_reads(&self) {
        self.retired_for_reads
            .store(true, std::sync::atomic::Ordering::SeqCst);
    }
}

impl SessionSink for BridgeSink {
    #[expect(clippy::too_many_lines)]
    fn event(&self, event: SessionEvent) {
        let answered = self.note_answer(&event);
        if !self.carries(&event) {
            if answered {
                self.answer_not_carried(&event);
            }
            return;
        }
        match event {
            SessionEvent::Opened { info } => {
                let title = info
                    .workdir
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| info.workdir.to_string_lossy().into_owned());
                self.feeds.tab.push(TabMsg::Opened {
                    title,
                    path: info.workdir.to_string_lossy().into_owned(),
                    refs_as_files: info.ref_store == platitude_core::repo::RefStore::Files,
                });
            }
            SessionEvent::OpenFailed { path, error } => {
                let (kind, message) = match &error {
                    platitude_core::GitError::NotARepository { bare: true, .. } => {
                        ("bare", error.to_string())
                    }
                    platitude_core::GitError::NoSuchFolder { .. }
                    | platitude_core::GitError::NotARepository { .. } => {
                        ("plain", error.to_string())
                    }
                    // git's words alone: they end in the line that allows
                    // the folder.
                    platitude_core::GitError::UntrustedOwner { stderr, .. } => {
                        ("untrusted", stderr.clone())
                    }
                    // git's words name the file to put right.
                    platitude_core::GitError::ConfigUnreadable { stderr, .. } => {
                        ("config", stderr.clone())
                    }
                    _ => ("other", error.to_string()),
                };
                self.feeds.tab.push(TabMsg::OpenFailed {
                    kind,
                    path: path.to_string_lossy().into_owned(),
                    message,
                    worktree_why: tabs::worktree_why(&error, kind),
                });
            }
            SessionEvent::LogStarted { generation } => {
                self.feeds.graph.push(GraphMsg::Started { generation });
            }
            SessionEvent::LogChunk { generation, rows } => {
                self.feeds.graph.push(GraphMsg::Chunk { generation, rows });
            }
            SessionEvent::LogFinished {
                generation,
                total,
                elapsed_ms,
                walked,
                truncated,
            } => self.feeds.graph.push(GraphMsg::Finished {
                generation,
                total,
                elapsed_ms,
                walked,
                truncated,
            }),
            SessionEvent::LogFailed { generation, error } => {
                self.feeds.graph.push(GraphMsg::Failed {
                    generation,
                    message: error,
                })
            }
            SessionEvent::LogStale { stale } => self.feeds.graph.push(GraphMsg::Stale { stale }),
            SessionEvent::LogSilent { silent } => {
                self.feeds.graph.push(GraphMsg::Silent { silent })
            }
            SessionEvent::DiscardWalked { tip } => self.feeds.graph.push(GraphMsg::DiscardWalked {
                tip: crate::encode::oid_text(tip),
            }),
            SessionEvent::LogReplaced {
                generation,
                rows,
                elapsed_ms,
                walked,
                truncated,
            } => self.feeds.graph.push(GraphMsg::Replaced {
                generation,
                rows,
                elapsed_ms,
                walked,
                truncated,
            }),
            SessionEvent::LogRelaid {
                generation,
                from,
                rows,
                walked,
                truncated,
            } => self.feeds.graph.push(GraphMsg::Relaid {
                generation,
                from,
                rows,
                walked,
                truncated,
            }),
            SessionEvent::ShallowRead { edges } => {
                self.feeds.graph.push(GraphMsg::Shallow(edges));
            }
            SessionEvent::UndrawnRead { undrawn } => {
                self.feeds.graph.push(GraphMsg::Undrawn(undrawn));
            }
            SessionEvent::LabelsChanged { generation, rows } => {
                self.feeds.graph.push(GraphMsg::Labels { generation, rows });
            }
            SessionEvent::HeadObserved { head, seq } => {
                let head = HeadMsg::of(&head, seq);
                // Every consumer that draws something at HEAD, and only
                // those; each keeps the newest report.
                self.feeds
                    .status
                    .push_coalescing(StateMsg::Head(head.clone()));
                self.feeds
                    .refs_branches
                    .push_coalescing(RefsMsg::Head(head.clone()));
                self.feeds.graph.push_coalescing(GraphMsg::Head(head));
            }
            SessionEvent::HeadPublished { oid, published } => {
                self.feeds.status.push_coalescing(StateMsg::HeadPublished {
                    oid_hex: crate::encode::oid_text(oid),
                    published,
                });
            }
            SessionEvent::RefsLoaded { snapshot, looked } => {
                if !self.remotes_already_told(&snapshot) {
                    let origin = &snapshot.marks.origin;
                    self.feeds.tab.push(TabMsg::Remotes {
                        names: snapshot.remote_names.clone(),
                        urls: snapshot.remote_urls.clone(),
                        owners: snapshot.owners.clone(),
                        push_default: origin
                            .push_default
                            .as_ref()
                            .map(|marked| marked.remote.clone())
                            .unwrap_or_default(),
                        push_default_local: origin
                            .push_default
                            .as_ref()
                            .is_some_and(|marked| marked.local),
                        checkout_default: origin.checkout_default.clone().unwrap_or_default(),
                    });
                }
                self.feeds.refs_branches.push_coalescing(RefsMsg::Snapshot {
                    snapshot: Arc::clone(&snapshot),
                    looked,
                });
                self.feeds.refs_remotes.push_coalescing(RefsMsg::Snapshot {
                    snapshot: Arc::clone(&snapshot),
                    looked,
                });
                self.feeds
                    .refs_tags
                    .push_coalescing(RefsMsg::Snapshot { snapshot, looked });
            }
            // One consumer, unlike the three below: another worktree's changes
            // are one run of paths (`models::nav::Bucket::Whole`).
            SessionEvent::CarriedStatusLoaded { path, name, status } => {
                self.feeds.carried_nav.push_replace(CarriedStatusMsg {
                    at: path,
                    name,
                    status,
                });
            }
            SessionEvent::PacedRead { worktree } => {
                self.feeds.tab.push(TabMsg::PacedRead { worktree })
            }
            SessionEvent::StatusLoaded {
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
            } => {
                // One message per WIP list: each answers about the whole tree
                // (`NavSectionModel::told`). The rows are the session's one
                // allocation, handed to every reader (`StatusMsg::status`).
                for run in [
                    &self.feeds.status_nav_conflicts,
                    &self.feeds.status_nav_unstaged,
                    &self.feeds.status_nav_staged,
                ] {
                    run.push_replace(StatusMsg {
                        status: Arc::clone(&status),
                        head_seq,
                        looked,
                        op_state,
                        progress,
                        op_commits: op_commits.clone(),
                        sides: sides.clone(),
                        op_message: op_message.clone(),
                        merge_tool: merge_tool.clone(),
                        push: push.clone(),
                        eol_marks: Arc::clone(&eol_marks),
                        lfs_needed,
                        not_copied: Arc::clone(&not_copied),
                        lfs_stuck: Arc::clone(&lfs_stuck),
                        stop: stop.clone(),
                    });
                }
                self.feeds
                    .status
                    .push_coalescing(StateMsg::Status(Box::new(StatusMsg {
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
                    })));
            }
            // `push_replace`: the badge shows where the replay is now, and
            // an undrained tick is stale.
            SessionEvent::OpProgress {
                op_state,
                progress,
                op_commits,
                looked,
            } => self.feeds.op_progress.push_replace(OpProgressMsg {
                op_state,
                progress,
                op_commits,
                looked,
            }),
            SessionEvent::StashesLoaded { stashes, looked } => {
                self.feeds.stash.push_replace(crate::hub::StashList {
                    entries: stashes,
                    looked,
                })
            }
            SessionEvent::WorktreesLoaded { worktrees, looked } => {
                self.feeds.worktrees.push_replace(crate::hub::WorktreeList {
                    entries: worktrees,
                    looked,
                })
            }
            SessionEvent::DetailsLoaded {
                generation,
                details,
            } => self.feeds.details.push_latest(
                generation,
                DetailsMsg::Loaded {
                    generation,
                    details: Box::new(details),
                },
            ),
            SessionEvent::SelectionLoaded { generation, files } => self
                .feeds
                .details
                .push_latest(generation, DetailsMsg::Selection { generation, files }),
            SessionEvent::DetailsFailed {
                generation,
                oid,
                error,
            } => self.feeds.details.push_latest(
                generation,
                DetailsMsg::Failed {
                    generation,
                    oid_hex: oid.to_hex(),
                    own_words: error.own_words().unwrap_or_default().to_string(),
                    command: error.command().unwrap_or_default().to_string(),
                },
            ),
            SessionEvent::DiffLoaded {
                target,
                asked,
                patches,
                preview,
                fingerprint,
                endings,
                marks,
                embedded,
            } => {
                // Every message kept: rows and colours are two messages of
                // one diff, and diffs need not finish in the order asked.
                // `drain` picks by key and drops the rest.
                self.feeds.diff.push(DiffMsg::Loaded {
                    target,
                    asked,
                    patches,
                    preview: preview.map(Box::new),
                    fingerprint,
                    endings,
                    marks,
                    embedded,
                });
            }
            SessionEvent::DiffColoured {
                target,
                colors,
                settled,
            } => {
                self.feeds.diff.push(DiffMsg::Coloured {
                    target,
                    colors,
                    settled,
                });
            }
            SessionEvent::DiffUnread { target, command } => {
                self.feeds.diff.push(DiffMsg::Unread {
                    target,
                    command: command.unwrap_or_default(),
                });
            }
            SessionEvent::DiffSource { target, source } => {
                self.feeds.diff.push(DiffMsg::Source { target, source });
            }
            SessionEvent::OpenedColoured {
                target,
                source,
                lines,
            } => {
                self.feeds.diff.push(DiffMsg::OpenedColoured {
                    target,
                    source,
                    lines,
                });
            }
            SessionEvent::CommandStarted {
                id,
                display,
                full,
                at_ms,
                asked,
                operation,
            } => self.feeds.commands.push(CommandMsg::Started {
                run: self.run,
                id,
                display,
                full,
                at_ms,
                asked,
                operation: operation.map_or(0, OperationId::as_u64),
            }),
            SessionEvent::CommandFinished {
                id,
                end,
                waited_ms,
                elapsed_ms,
                message,
            } => {
                let (code, note) = match end {
                    CommandEnd::Exited(code) | CommandEnd::Answered(code) => {
                        (Some(code), String::new())
                    }
                    CommandEnd::TimedOut => (None, "timed out".to_string()),
                    CommandEnd::Cancelled => (None, "cancelled".to_string()),
                    CommandEnd::Failed => (None, "did not run".to_string()),
                };
                self.feeds.commands.push(CommandMsg::Finished {
                    run: self.run,
                    id,
                    code,
                    note,
                    answered: matches!(end, CommandEnd::Answered(_)),
                    stopped: end == CommandEnd::Cancelled,
                    waited_ms: waited_ms as i64,
                    elapsed_ms: elapsed_ms as i64,
                    message,
                });
            }
            SessionEvent::OpFailed { op, error, again } => {
                self.feeds.tab.push(TabMsg::ReadFailed {
                    op: op.to_string(),
                    own_words: error.own_words().unwrap_or_default().to_string(),
                    command: error.command().unwrap_or_default().to_string(),
                    // A diff's pane says in place that git could not read it
                    // (`SessionEvent::DiffUnread`).
                    quiet: again || op == "diff",
                })
            }
            SessionEvent::MoveNeedsAsk {
                local,
                start,
                lost,
                seen,
                follow,
            } => self.feeds.tab.push(TabMsg::MoveNeedsAsk {
                local,
                start,
                lost: crate::encode::shown_count(lost),
                seen,
                follow,
            }),
            SessionEvent::MoveRanOver { local, count } => {
                self.feeds.tab.push(TabMsg::MoveRanOver {
                    local,
                    count: crate::encode::shown_count(count),
                })
            }
            SessionEvent::NotTracking {
                local,
                reading,
                owning,
                fetchers,
            } => self
                .feeds
                .tab
                .push(TabMsg::NotTracking(crate::encode::NotTracked {
                    local,
                    reading: reading.short().to_string(),
                    why: platitude_core::menu::Why::branch_there(owning)
                        .map_or_else(String::new, |why| why.word().to_string()),
                    fetchers,
                })),
            SessionEvent::RowRefMoved {
                rebase,
                space,
                name,
                row,
            } => self
                .feeds
                .tab
                .push(TabMsg::RowRefMoved(crate::encode::RowMoved {
                    rebase,
                    space: crate::encode::space_word(space).to_string(),
                    name,
                    row: row.short_hex(8),
                })),
            SessionEvent::StashTold { operation, report } => {
                self.feeds.tab.push(TabMsg::StashTold {
                    id: operation.map_or(0, |operation| operation.as_u64()),
                    report,
                })
            }
            SessionEvent::DiscardsChanged { restored } => {
                self.feeds.tab.push(TabMsg::DiscardsChanged { restored })
            }
            SessionEvent::AuthorLoaded { config } => {
                self.feeds.tab.push(TabMsg::Author {
                    recorded: config.recorded,
                    merge_ff: config.merge_ff,
                    sign_commits: config.signing.sign_commits,
                    signing_format: config.signing.format.as_str().to_string(),
                });
            }
            SessionEvent::AuthorUnread => self.feeds.tab.push(TabMsg::AuthorUnread),
            SessionEvent::AuthorShown { shown } => {
                self.feeds.tab.push(TabMsg::AuthorShown { shown })
            }
            SessionEvent::RemoteBranchChecked {
                target,
                local,
                state,
                tip,
                theirs,
            } => {
                self.feeds.tab.push(TabMsg::RemoteBranch {
                    target,
                    local,
                    state: state.as_str().to_string(),
                    tip: crate::encode::oid_text(tip),
                    theirs: crate::encode::shown_count(theirs),
                });
            }
            SessionEvent::BranchDeleteChecked { branch, merged } => {
                self.feeds.tab.push(TabMsg::BranchDelete {
                    branch,
                    merged: match merged {
                        Some(true) => "yes",
                        Some(false) => "no",
                        None => "unknown",
                    },
                });
            }
            SessionEvent::SignatureChecked { oid, signature } => {
                use platitude_core::identity::SignatureStatus;
                // Only `G` reads as verified (`SignatureStatus::is_trusted`)
                // and `B` says the content moved; the rest are signatures
                // nobody here can judge. The letter rides along for the
                // tooltip.
                self.feeds.tab.push(TabMsg::Signature {
                    oid,
                    kind: match signature.status {
                        SignatureStatus::Absent => "",
                        SignatureStatus::Good => "verified",
                        SignatureStatus::Bad => "bad",
                        _ => "signed",
                    }
                    .to_string(),
                    code: signature.status.code().to_string(),
                    signer: signature.signer,
                });
            }
            // Ordered by the ask, like details: with a plain replace the
            // older answer can be the one left to drain, which the model
            // drops as stale (`asked_from`) and the screen waits forever
            // (`hub/tests/plan.rs`).
            SessionEvent::RebasePlanLoaded {
                generation,
                preview,
            } => {
                self.feeds
                    .plan
                    .push_latest(generation, PlanMsg::Loaded { preview });
            }
            SessionEvent::RebasePlanRefused {
                generation,
                from,
                refusal,
            } => {
                self.feeds
                    .plan
                    .push_latest(generation, PlanMsg::Refused { from, refusal });
            }
            SessionEvent::RebasePlanFailed { generation, from } => {
                self.feeds
                    .plan
                    .push_latest(generation, PlanMsg::Failed { from });
            }
            SessionEvent::PlanRefsChecked {
                upstream,
                published,
                onto_ref,
            } => {
                self.feeds.plan.push(PlanMsg::RefsChecked {
                    upstream,
                    published: crate::encode::shown_count(published),
                    onto_ref,
                });
            }
            SessionEvent::HeadReachChecked { reached_elsewhere } => {
                self.feeds
                    .status
                    .push_coalescing(StateMsg::HeadReach { reached_elsewhere });
            }
            SessionEvent::MergeToolsLoaded { names, settled } => {
                self.feeds.tab.push(TabMsg::MergeTools { names, settled });
            }
            SessionEvent::HeadMessageLoaded { message } => {
                self.feeds.tab.push(TabMsg::HeadMessage { message });
            }
            SessionEvent::HeadAuthorLoaded { author } => {
                self.feeds.tab.push(TabMsg::HeadAuthor { author });
            }
            SessionEvent::AmendChecked { empties } => {
                self.feeds.tab.push(TabMsg::AmendChecked { empties });
            }
            SessionEvent::NameRules { path_limit } => {
                self.feeds.tab.push(TabMsg::NameRules { path_limit });
            }
            // Unasked fetches go to the toolbar indicator only: no press
            // waits on their id, and their failure raises no panel (デザイン規約
            // §リモートから取り込む). The id rides along for the indicator,
            // which turns until that write's settle (`RepoTab::unshown`).
            SessionEvent::WriteStarted {
                id,
                kind: kind @ (OperationKind::AutoFetch | OperationKind::OpenFetch),
                ..
            } => {
                self.feeds.tab.push(TabMsg::AutoFetch {
                    id: id.as_u64(),
                    kind,
                    running: true,
                    error: String::new(),
                });
            }
            SessionEvent::WriteFinished {
                id,
                kind: kind @ (OperationKind::AutoFetch | OperationKind::OpenFetch),
                error,
                ..
            } => {
                self.feeds.tab.push(TabMsg::AutoFetch {
                    id: id.as_u64(),
                    kind,
                    running: false,
                    error: error.unwrap_or_default(),
                });
            }
            // The log's receipt as well as the tab's: the write's commands
            // went out on the log's feed, which drains apart from the tab's.
            SessionEvent::WriteSettled { id, .. } => {
                self.feeds.commands.push(CommandMsg::Settled {
                    operation: id.as_u64(),
                });
                self.feeds
                    .tab
                    .push(TabMsg::WriteSettled { id: id.as_u64() });
            }
            // The write stays out until its settle; only a failed status is
            // the tab's to hear before then (`TabMsg::StatusUnread`).
            SessionEvent::WriteUnseen { id, failed } => {
                if failed.contains(&platitude_core::session::FollowUp::Status) {
                    self.feeds
                        .tab
                        .push(TabMsg::StatusUnread { id: id.as_u64() });
                }
            }
            SessionEvent::WriteStopped { .. } => self.feeds.tab.push(TabMsg::WriteStopped),
            SessionEvent::WriteAside { .. } => self.feeds.tab.push(TabMsg::WriteAside),
            SessionEvent::WriteFailedBehind { .. } => {
                self.feeds.tab.push(TabMsg::WriteFailedBehind);
            }
            SessionEvent::WriteRewrote { became, .. } => {
                self.feeds.tab.push(TabMsg::WriteRewrote(became));
            }
            SessionEvent::ReadFor { id } => {
                self.feeds.tab.push(TabMsg::ReadFor { id: id.as_u64() })
            }
            SessionEvent::WriteStarted {
                id,
                kind,
                footprint,
            } => {
                self.feeds.tab.push(TabMsg::WriteFootprint {
                    id: id.as_u64(),
                    footprint,
                });
                self.feeds.tab.push(TabMsg::WriteState {
                    id: id.as_u64(),
                    kind,
                    running: true,
                    error: String::new(),
                    own_words: String::new(),
                    report: None,
                    head_seq: 0,
                    reads_from: 0,
                });
            }
            SessionEvent::WriteFinished {
                id,
                kind,
                error,
                own_words,
                report,
                head_seq,
                reads_from,
            } => {
                self.feeds.tab.push(TabMsg::WriteState {
                    id: id.as_u64(),
                    kind,
                    running: false,
                    error: error.unwrap_or_default(),
                    own_words: own_words.unwrap_or_default(),
                    report,
                    head_seq,
                    reads_from,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests;
