//! One pass over `git log`: the command both readers run, the streaming
//! and buffered readers themselves, what they send as they go, and what a
//! walk that stopped means.

use super::graph_refresh::PassAnswer;
use super::hidden::WalkStarts;
use super::rows::{LogTotals, Sifter, StreamItem, wip_row};
use super::*;

/// Where a buffered pass puts what it walks: lanes and rows — one
/// off-screen picture, so they travel together. The rows come unmarked: what
/// marks them is read beside the walk (`RepoSession::run_swap_pass`).
pub(super) struct Building<'a> {
    pub(super) builder: &'a mut GraphBuilder,
    pub(super) out: &'a mut Vec<LogRow>,
}

/// The graph a stream lays as it goes: the number it was announced under,
/// and the other worktrees' readings its rows come from — the ones the
/// screen's record says it was laid from (`Shared::laid_readings`).
pub(super) struct StreamLaying<'a> {
    pub(super) generation: u64,
    pub(super) readings: &'a [Carried],
    /// Whether it walks tags (`RepoSession::run_direct_pass`).
    pub(super) tags: bool,
}

/// What a walk's command cannot be built without: HEAD's commit and the
/// stashes' commits.
///
/// Read concurrently ([`RepoSession::walk_inputs`]): each is a process,
/// and in series they stand in front of the first chunk of every opening
/// (ci/baseline/code-costs-windows-x64.md §git のプロセス代). So the
/// stashes are read even for an unborn HEAD — asking HEAD first would
/// bring the series back.
#[derive(Clone)]
pub(super) struct WalkInputs {
    /// `None` is an unborn HEAD: nothing to walk.
    head_tip: Option<Oid>,
    /// Each stash the graph draws: its own commit, by the name it is drawn
    /// under.
    stash_refs: HashMap<Oid, String>,
    /// The stashes whose base is a commit a discard's copy made for them.
    stash_stands: HashMap<Oid, crate::discards::Stands>,
    /// What the reader had put on the graph as the walk set off: the
    /// discard log's picked entry — more tips, and the commits only they
    /// reach, which come out provisional (`session::shown_discard`) — and
    /// what it drew of the rest (`hidden::Showing`).
    shown: ShownNow,
    /// Where the hidden ref a click showed stands.
    hidden_tips: Vec<Oid>,
}

impl WalkInputs {
    /// What the walk sets off for, which the record it lands says it was
    /// walked for (`Walked::drawn_for`).
    pub(super) fn walked_for(&self) -> ShownNow {
        self.shown.clone()
    }

    /// What tells a stash's own rows from what git keeps beside them.
    fn sifter(&self) -> Sifter<'_> {
        Sifter::new(
            &self.stash_refs,
            &self.stash_stands,
            self.shown.discard.as_deref(),
        )
    }

    /// HEAD's commit; `None` on an unborn HEAD, which walks nothing.
    pub(super) fn head_tip(&self) -> Option<Oid> {
        self.head_tip
    }

    /// What the graph draws of what the rules are about.
    pub(super) fn showing(&self) -> &Showing {
        &self.shown.showing
    }

    /// Where the walk starts (`hidden::WalkStarts`), `incoming` being the
    /// sides of a merge standing.
    ///
    /// What the reader hid is left out: what only it reaches gets no row.
    /// Besides `HEAD`, the branches, the remotes and — where the walk reads
    /// them — the `tags`, each row somebody can be sent to is named by its
    /// commit (デザイン規約 §左メニューの所作), since none is under those
    /// options: the stashes, a merge's other side (of a tag, `FETCH_HEAD` or
    /// a since-deleted branch is reachable by nothing else), and the
    /// worktrees `standing` on no branch — `HEAD` is this window's own, and
    /// without its commit named a WORKTREES row's click and its chip would
    /// lead nowhere (headless: `nav-jump worktree:1 --preset
    /// worktree-detached`).
    ///
    /// So are the discard log's picked entry's tips, which only a reflog or
    /// the record reaches (`session::shown_discard`), and the one hidden ref
    /// a click showed (`session::shown_hidden`), by the commit the last refs
    /// read put it on. gc may have taken the first; a tag on a tree (one may
    /// name any object) is passed over in silence (git 2.55).
    ///
    /// `refs` is the last refs read's answer, for a namespace cut to pieces
    /// by the rules (`WalkStarts::named_in`).
    pub(super) fn starts(
        &self,
        incoming: &[Oid],
        standing: &super::joins::WorktreeHolders,
        tags: bool,
        refs: Option<Arc<RefsSnapshot>>,
    ) -> WalkStarts<'_> {
        let showing = self.showing();
        let picked = self.shown.discard.iter().flat_map(|shown| &shown.tips);
        let detached = standing
            .detached
            .iter()
            .filter(|worktree| showing.draws_worktree(&worktree.path))
            .map(|worktree| &worktree.oid);
        let stashes = self.stash_refs.keys();
        let mut named: Vec<Oid> = stashes
            .chain(incoming)
            .chain(detached)
            .chain(picked)
            .chain(&self.hidden_tips)
            .copied()
            .collect();
        // In one order however they were held: a read asked by the same
        // starts is known by its words (`RepoSession::undrawn_on_record`).
        named.sort_unstable();
        WalkStarts {
            hiding: &showing.hiding,
            tags,
            refs,
            named,
        }
    }
}

impl RepoSession {
    /// The two reads a walk waits on, taken together.
    ///
    /// HEAD is asked of git only where no read has reported it
    /// (`known_head_tip`), and a report that comes meanwhile goes before the
    /// answer (`Standing::walk_from`, which writes down the commit the walk
    /// sets off from). The stashes are `listed` where the caller read them
    /// for its listing behind the same reason and they still stand
    /// ([`RepoSession::stashes_standing`]), else asked of the listing's own
    /// reader, which publishes them too and answers a listing asked beside
    /// this walk ([`RepoSession::read_stashes`]). A failed stash read leaves
    /// the walk without stash rows.
    pub(super) async fn walk_inputs(
        self: &Arc<Self>,
        workdir: &std::path::Path,
        cancel: &CancellationToken,
        listed: Option<Arc<Vec<StashEntry>>>,
    ) -> Result<WalkInputs, GitError> {
        let head = async {
            match self.known_head_tip() {
                Some(tip) => Ok(tip),
                None => refs::head_tip(&self.executor, workdir, cancel).await,
            }
        };
        // Stash oids join the walk; their synthetic parents are sifted out
        // (`Sifter`).
        let stashes = async {
            match listed {
                Some(listed) => Some(listed),
                None => self.read_stashes().await.list,
            }
        };
        let (asked, stashes) = tokio::join!(head, stashes);
        let head_tip = self.standing.walk_from(asked?);
        let stashes = stashes.unwrap_or_default();
        let stash_stands = stashes
            .iter()
            .filter_map(|s| s.stands.map(|stands| (s.oid, stands)))
            .collect();
        let shown = self.shown_now();
        let stash_refs = stashes
            .iter()
            .filter(|s| shown.showing.draws_stash(&s.oid))
            .map(|s| (s.oid, s.name.clone()))
            .collect();
        let hidden_tips = self.shown_hidden_tips(shown.showing.shown.as_deref());
        Ok(WalkInputs {
            head_tip,
            stash_refs,
            stash_stands,
            shown,
            hidden_tips,
        })
    }

    pub(super) async fn stream_log(
        self: &Arc<Self>,
        workdir: &std::path::Path,
        laying: StreamLaying<'_>,
        options: LogOptions,
        cancel: &CancellationToken,
        inputs: WalkInputs,
        answer: &PassAnswer,
    ) -> Result<LogTotals, GitError> {
        let StreamLaying {
            generation,
            readings,
            tags,
        } = laying;
        let Some(head_tip) = inputs.head_tip else {
            // Unborn HEAD: nothing to log, but the worktree row can
            // still stand on its own where the first commit will.
            let mut totals = LogTotals::default();
            if self.pending_commit().is_some() {
                self.emit_wip_root_row(generation);
                totals.shown += 1;
            }
            return Ok(totals);
        };

        // The row at the top and the walk under it, decided once
        // (`pending_commit`).
        let pending_row = self.pending_commit();
        let incoming = pending_row.as_deref().unwrap_or_default();

        let refs = self.published_snapshot();
        let starts = inputs.starts(incoming, &self.worktree_holders(), tags, refs);
        let cmd = walk_command(workdir, options, &starts);

        let mut parser = LogParser::new();
        let mut pending: Vec<CommitMeta> = Vec::new();
        let mut sifter = inputs.sifter();
        let mut carried = super::rows::CarriedRows::new(readings);
        let mut first_sent = false;
        let mut parse_error: Option<String> = None;
        let mut totals = LogTotals {
            head: Some(head_tip),
            ..LogTotals::default()
        };

        // The WIP row goes first so the current chain owns lane 0 from
        // the first paint.
        if pending_row.is_some() {
            self.emit_wip_row(generation, &head_tip, incoming);
            totals.shown += 1;
        }

        let result = self
            .executor
            .run_streaming_watched(
                cmd,
                cancel,
                &mut |bytes| {
                    if parse_error.is_some() {
                        return;
                    }
                    if let Err(e) = parser.feed(bytes, &mut pending) {
                        parse_error = Some(e.to_string());
                        cancel.cancel();
                        return;
                    }
                    let threshold = if first_sent {
                        CHUNK_ROWS
                    } else {
                        FIRST_CHUNK_ROWS
                    };
                    if pending.len() >= threshold {
                        let items = sifter.take(&mut pending);
                        first_sent = true;
                        self.emit_rows(
                            generation,
                            &items,
                            parser.pool(),
                            &mut totals,
                            &mut carried,
                        );
                    }
                },
                Some(&|| self.walk_went_silent(answer)),
            )
            .await;

        if let Err(e) = result {
            return Err(map_walk_error(e, parse_error));
        }
        parser
            .finish()
            .map_err(|e| unreadable_walk(e.to_string()))?;
        if !pending.is_empty() {
            let items = sifter.take(&mut pending);
            self.emit_rows(generation, &items, parser.pool(), &mut totals, &mut carried);
        }
        totals.walked = sifter.walked;
        Ok(totals)
    }

    /// Buffered variant of [`RepoSession::stream_log`] for offscreen
    /// rebuilds: rows accumulate into `into` without touching shared state
    /// or the sink.
    pub(super) async fn collect_log(
        self: &Arc<Self>,
        workdir: &std::path::Path,
        options: LogOptions,
        cancel: &CancellationToken,
        into: Building<'_>,
        inputs: WalkInputs,
        answer: &PassAnswer,
    ) -> Result<LogTotals, GitError> {
        let Building { builder, out } = into;
        let Some(head_tip) = inputs.head_tip else {
            // Unborn HEAD (see stream_log).
            if self.pending_commit().is_some() {
                out.push(super::rows::wip_root_row(builder));
            }
            return Ok(LogTotals::default());
        };
        let mut totals = LogTotals {
            head: Some(head_tip),
            ..LogTotals::default()
        };

        // The row and the sides it leashes, decided once (see stream_log).
        let pending_row = self.pending_commit();
        let incoming = pending_row.as_deref().unwrap_or_default();

        if pending_row.is_some() {
            out.push(wip_row(&head_tip, incoming, builder));
        }

        let refs = self.published_snapshot();
        let starts = inputs.starts(incoming, &self.worktree_holders(), true, refs);
        let cmd = walk_command(workdir, options, &starts);

        let mut parser = LogParser::new();
        let mut pending: Vec<CommitMeta> = Vec::new();
        let mut sifter = inputs.sifter();
        let mut carried = super::rows::CarriedRows::new(&self.carried_current());
        let mut parse_error: Option<String> = None;

        let result = self
            .executor
            .run_streaming_watched(
                cmd,
                cancel,
                &mut |bytes| {
                    if parse_error.is_some() {
                        return;
                    }
                    if let Err(e) = parser.feed(bytes, &mut pending) {
                        parse_error = Some(e.to_string());
                        cancel.cancel();
                        return;
                    }
                    for item in &sifter.take(&mut pending) {
                        for row in carried.take_for(item, builder) {
                            out.push(row);
                        }
                        out.push(item.row(parser.pool(), builder));
                    }
                },
                Some(&|| self.walk_went_silent(answer)),
            )
            .await;
        if let Err(e) = result {
            return Err(map_walk_error(e, parse_error));
        }
        parser
            .finish()
            .map_err(|e| unreadable_walk(e.to_string()))?;
        for item in &sifter.take(&mut pending) {
            for row in carried.take_for(item, builder) {
                out.push(row);
            }
            out.push(item.row(parser.pool(), builder));
        }
        totals.shown = out.len() as u32;
        totals.walked = sifter.walked;
        Ok(totals)
    }

    /// The sides the uncommitted row would leash, or `None` when there is
    /// no such row because nothing is stacked on HEAD.
    ///
    /// Not "is the tree dirty": a merge resolved all-ours and staged
    /// leaves `git status` empty with `MERGE_HEAD` standing, and still
    /// writes a two-parent merge (git 2.55; the `conflict-ours` demo preset
    /// shows it, `session_integration::stream` pins it). The row draws the
    /// commit about to be written, and a standing operation alone is enough
    /// for one (`graph::wip_row_stands`).
    ///
    /// Sides are the merge's alone: a stopped cherry-pick raises the row
    /// the same way but writes no second parent.
    ///
    /// One answer for the row and the walk: the sides join the walk only
    /// to give the row's dotted edges something to land on, so a walk
    /// reaching `MERGE_HEAD` with no row above it would show a commit no
    /// tip names and no edge reaches.
    pub(super) fn pending_commit(&self) -> Option<Vec<Oid>> {
        // Held back where a harness asked
        // ([`PassHooks::holds_back_the_worktree_row`]).
        if self.holds_back_the_worktree_row() {
            return None;
        }
        let incoming = self.standing.merge_incoming();
        let stacked = self.standing.wip_dirty() || !incoming.is_empty();
        stacked.then_some(incoming)
    }

    /// Sends the worktree row for a branch with no commits yet.
    fn emit_wip_root_row(&self, generation: u64) {
        let Some(mut guard) = self.store_shared() else {
            return;
        };
        if guard.generation != generation {
            return; // this stream is not the graph on screen (see emit_rows)
        }
        let row = super::rows::wip_root_row(&mut guard.builder);
        guard.sent_rows.push(RowPrint::of(&row));
        self.sink.event(SessionEvent::LogChunk {
            generation,
            rows: vec![row],
        });
    }

    /// Sends the synthetic WIP row as its own chunk.
    fn emit_wip_row(&self, generation: u64, head: &Oid, incoming: &[Oid]) {
        let Some(mut guard) = self.store_shared() else {
            return;
        };
        if guard.generation != generation {
            return; // this stream is not the graph on screen (see emit_rows)
        }
        let row = wip_row(head, incoming, &mut guard.builder);
        guard.sent_rows.push(RowPrint::of(&row));
        self.sink.event(SessionEvent::LogChunk {
            generation,
            rows: vec![row],
        });
    }

    /// Builds graph rows for a batch and sends them under the shared lock
    /// (generations cannot interleave), counting into `totals`.
    ///
    /// A stream may only add to the graph it reset: `generation` must
    /// match the installed one (`Shared::generation`) — a pass installed
    /// since has the consumer on a graph of its own. A refused
    /// batch counts nothing.
    fn emit_rows(
        &self,
        generation: u64,
        batch: &[StreamItem],
        pool: &crate::model::StrPool,
        totals: &mut LogTotals,
        carried: &mut super::rows::CarriedRows,
    ) {
        let showing = self.showing();
        let Some(mut guard) = self.store_shared() else {
            return;
        };
        if guard.generation != generation {
            return;
        }
        let shared = &mut *guard;
        let mut rows = Vec::with_capacity(batch.len());
        for item in batch {
            let shared = &mut *shared;
            for row in carried.take_for(item, &mut shared.builder) {
                rows.push(row);
            }
            let mut row = item.row(pool, &mut shared.builder);
            shared.publish_marks.mark_row(&mut row);
            totals.note_row(&row);
            let labels = shared
                .label_map
                .labels_of(&item.meta.oid, &showing)
                .into_owned();
            let at = row.row;
            if !labels.is_empty()
                && let Some(commit) = row.commit_mut()
            {
                commit.labels = labels.clone();
                shared.applied.insert(at, labels);
            }
            rows.push(row);
        }
        totals.shown += rows.len() as u32;
        shared.sent_rows.extend(rows.iter().map(RowPrint::of));
        shared.walked.extend(&rows);
        self.sink.event(SessionEvent::LogChunk { generation, rows });
    }
}

/// The walk both passes run: the same commits in the same order through
/// the same window.
///
/// `--date-order`, not `--topo-order`: topo sinks an orphan root's history
/// to the end. Both put no parent above its child, which `GraphBuilder` and
/// the stash sift rely on. A test of this needs one more commit on the main
/// line after the orphan side, or topo passes it too
/// (`session_integration::an_independent_history_sits_where_its_date_puts_it`).
///
/// No time budget: a walk's length follows the history's, and where the
/// repository has no commit-graph `--date-order` orders all of it before
/// its first line (`revision.c` streams a topo-ordered walk only on
/// generation numbers) — killed, a healthy walk of a large repository
/// would never land, and a graph left stale is walked again only when a
/// ref moves, a fetch runs or the reader reloads. A walk
/// git says nothing in for [`walk_silence`] is told about instead and left
/// running ([`RepoSession::walk_went_silent`]); only its token ends it — a
/// newer ask, or the session closing. Its git slot stays held the while
/// (`process::Slots`): with one slot, or as many tabs on dead storage as
/// there are slots, every tab's git waits behind such walks, and the walks
/// among them are not told silent, the watch counting from the spawn —
/// rare, and accepted (user decision).
fn walk_command(
    workdir: &std::path::Path,
    options: LogOptions,
    starts: &WalkStarts<'_>,
) -> GitCommand {
    let mut cmd = GitCommand::new()
        .cwd(workdir)
        .args(["log", "-z", "--date-order", LOG_FORMAT_ARG])
        .no_timeout()
        .silent_after(walk_silence());
    if let Some(limit) = options.limit {
        cmd = cmd.arg(format!("--max-count={limit}"));
    }
    starts.onto(cmd).arg("--")
}

/// How long a walk's git may print nothing before the screen says it is not
/// answering: the budget every other read is killed at
/// ([`crate::process::DEFAULT_TIMEOUT`]), so "has not answered" means the
/// same time whichever read it is — the walk alone runs on past it.
#[mry::mry]
pub fn walk_silence() -> std::time::Duration {
    crate::process::DEFAULT_TIMEOUT
}

/// What a walk that stopped means: with a parse error, the cancel was the
/// parser's own, and the unreadable output is what to report.
fn map_walk_error(error: GitError, parse_error: Option<String>) -> GitError {
    match parse_error {
        Some(message) => unreadable_walk(message),
        None => error,
    }
}

/// git log said something the parser could not read.
fn unreadable_walk(message: String) -> GitError {
    GitError::UnexpectedOutput {
        command: "git log".to_string(),
        message,
    }
}
