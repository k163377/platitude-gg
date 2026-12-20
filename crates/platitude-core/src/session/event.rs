//! Everything the session can tell the UI, as one enum.

use super::*;

#[derive(Debug)]
pub enum SessionEvent {
    Opened {
        info: RepoInfo,
    },
    /// The repository would not open. `path` is the one asked for: only
    /// some errors carry it, and the screen names the folder for all.
    OpenFailed {
        path: PathBuf,
        error: GitError,
    },
    /// A (re)load of the graph began; the model must reset.
    LogStarted {
        generation: u64,
    },
    LogChunk {
        generation: u64,
        rows: Vec<LogRow>,
    },
    LogFinished {
        generation: u64,
        total: u32,
        elapsed_ms: u64,
        /// Commits the walk emitted — what `--max-count` caps, so the
        /// window limit whenever `truncated`. The truncation footer reads
        /// this, not `total`: the WIP row and sifted stash parents move
        /// the shown-row count off any round figure.
        walked: u32,
        /// True when the stream stopped at the configured window limit.
        truncated: bool,
    },
    LogFailed {
        generation: u64,
        error: String,
    },
    /// Whether the graph on screen is known to be out of date: whole, but
    /// an off-screen rebuild that should have replaced it did not
    /// (`RepoSession::run_swap_pass`). No error here — that went out as
    /// [`SessionEvent::OpFailed`].
    ///
    /// Sent on the turn only, hence the flag: a rebuild answering
    /// [`RefreshOutcome::Unchanged`] sends nothing (a quiet tick must not
    /// wake the consumer), so a mark that could only be put on would stand
    /// for the rest of the session.
    LogStale {
        stale: bool,
    },
    /// Whether the graph's walk has printed nothing for its silence budget
    /// and no pass has answered for the graph since
    /// (`RepoSession::walk_went_silent`): what is drawn is not the
    /// repository's latest, and git is the reason. The walk runs on;
    /// `false` comes with the next pass to answer, landed or failed. Sent
    /// on the turn only, as [`SessionEvent::LogStale`].
    LogSilent {
        silent: bool,
    },
    /// A background rebuild replaces the whole graph in one step. One
    /// event on purpose: split, a consumer draining between the messages
    /// paints an empty model for a frame (a white flash).
    LogReplaced {
        generation: u64,
        rows: Vec<LogRow>,
        elapsed_ms: u64,
        /// As on [`SessionEvent::LogFinished`].
        walked: u32,
        truncated: bool,
    },
    /// The graph on screen laid out again without walking
    /// (`session::relay`): a delete that is out taking the commits only it
    /// held off the screen, or a refused one putting them back
    /// (`session::leaving`), and the uncommitted rows as the readings have
    /// them — another worktree's row going with the listing, landing on a
    /// commit the graph holds, or every one taken down with the worktrees
    /// turned off. Commit rows come by id and new lanes
    /// ([`RelaidRow::Moved`]): the consumer already has the rest of them,
    /// from `from`, the graph it is being moved off; a consumer on another
    /// graph drops the whole message. A row it took away earlier can come
    /// back the same way, so it keeps those ([`RelaidRow`]).
    ///
    /// The footer is the one a walk without the deleted commits would
    /// report: fewer walked where the window held every commit, the same
    /// where it was full — the walk that answers for the delete fills that
    /// from below. With no delete out it is the walk's own.
    LogRelaid {
        generation: u64,
        from: u64,
        rows: Vec<RelaidRow>,
        /// As on [`SessionEvent::LogFinished`].
        walked: u32,
        truncated: bool,
    },
    /// The commits only a hidden branch reaches (`session::undrawn`), for the
    /// questions asked of the rows; sent when they were read anew.
    UndrawnRead {
        undrawn: Arc<Undrawn>,
    },
    /// The commits a shallow clone's history stops under — whose parents
    /// were never fetched —, sorted (`repo::shallow_edges`), for the
    /// questions asked of the rows; sent as the first walk lands and where
    /// a later one finds them moved (`RepoSession::read_shallow`).
    ShallowRead {
        edges: Arc<Vec<crate::Oid>>,
    },
    /// Labels of already-delivered rows changed. `generation` names the
    /// graph the row numbers index; a consumer showing another graph
    /// drops them.
    LabelsChanged {
        generation: u64,
        rows: Vec<(u32, Vec<RefLabel>)>,
    },
    /// Where HEAD stands, per the newest read that reported it
    /// (`session::standing`). Sent when it moved, and once by the first
    /// read to land after a write even if it did not — the report a
    /// consumer waiting on the write's result is owed.
    ///
    /// `seq` numbers the reports in acceptance order, across sessions: a
    /// report at or above a write's
    /// [`WriteFinished::head_seq`](SessionEvent::WriteFinished) looked
    /// after that write.
    HeadObserved {
        head: HeadState,
        seq: u64,
    },
    /// Whether a remote already has the commit HEAD is on (the `already
    /// pushed` note an amend wears), read off the walk's marks
    /// (`session::published`); sent when the answer moves. `oid` is the
    /// commit it is about (`None` when unborn), so a consumer holding
    /// another HEAD can tell.
    HeadPublished {
        oid: Option<Oid>,
        published: bool,
    },
    /// Shared: every sidebar section is handed the whole snapshot, and a
    /// copy per section would duplicate tens of thousands of strings.
    RefsLoaded {
        snapshot: Arc<RefsSnapshot>,
        /// When the sending pass looked at the repository
        /// (`Standing::stamp`, taken before git is spawned). Measured
        /// against a write's [`reads_from`](Self::WriteFinished): at or
        /// above it, this listing saw what the write left; below, it says
        /// nothing about the write.
        ///
        /// Names this pass even when `snapshot` is an earlier pass's
        /// pointer (an unmoved repository rebuilds nothing).
        looked: u64,
    },
    /// What another worktree is holding, read because somebody is
    /// looking at its row (`RepoSession::read_carried_status`). Not
    /// [`SessionEvent::StatusLoaded`], which everything about this
    /// window's own tree hangs off.
    CarriedStatusLoaded {
        /// The worktree this is about; the pane drops a read that lands
        /// after it moved on to another.
        path: String,
        /// The name the header says — the worktree's own.
        name: String,
        status: WorktreeStatus,
    },
    /// A read the page's pace started has ended (`session::pacer`): this
    /// tree's when `worktree` is `None`, else another worktree's, by the
    /// path git printed for it. What the page follows with the file on
    /// screen — a status that did not move says nothing about a file whose
    /// bytes did.
    PacedRead {
        worktree: Option<String>,
    },
    /// The working tree as a status read found it — or, behind a commit git
    /// took, as that commit left it, worked out at git's answer ahead of
    /// the read (`session::foretold`).
    ///
    /// No status that looked before a write ended is sent after one that
    /// speaks for what the write left: a consumer draws them in the order
    /// they come.
    StatusLoaded {
        /// Its `upstream` named as the send names its destination
        /// ([`crate::remote::PushMarks::upstream_name`]) wherever the
        /// branch's keys were read — not as `git status` shortens it.
        ///
        /// Shared: the session keeps the one it sent last, to work the
        /// next commit's out from.
        status: Arc<WorktreeStatus>,
        /// The [`HeadObserved::seq`](SessionEvent::HeadObserved) this
        /// status stands beside, taken after the read's own HEAD went into
        /// the record. Tells a consumer the counts are about the HEAD it
        /// holds; a consumer waiting on a write's tree waits for it.
        ///
        /// A status worked out at a commit's answer carries that answer's
        /// [`head_seq`](Self::WriteFinished) — the number the report the
        /// write is owed starts from — ahead of the report itself: its
        /// rows are the tree the commit left, while its branch lines and
        /// counts are still the ones read before it.
        head_seq: u64,
        /// When the repository was looked at for this read, stamped before
        /// `git status` is spawned (`Standing::stamp`). The count in
        /// `progress` is read after the whole status, so an
        /// [`SessionEvent::OpProgress`] that looked later can be newer
        /// while it arrives first: the badge's count is whichever looked
        /// last.
        ///
        /// A status worked out at a commit's answer carries that answer's
        /// [`reads_from`](Self::WriteFinished): the write's own end, which
        /// is at or above its fence and below every read begun after it.
        looked: u64,
        op_state: OpState,
        /// "commit N of M" while a rebase is stepping through commits.
        progress: Option<conflict::Progress>,
        /// What tells the operation standing from another of its kind
        /// ([`integrate::standing_commits`]). Presses counted on one stop
        /// are dropped where it changes (the app's `WorktreeModel.opStop`),
        /// and every press made on the stop — a way out, a move that puts
        /// the operation down first, a commit under it — hands it back: what
        /// of it the write holds to is `integrate::StopSeen`'s. Empty while
        /// none stands.
        op_commits: String,
        /// What to call the two sides of a conflict, for whatever is
        /// stopped. Default while nothing is.
        sides: conflict::Sides,
        /// The message a stopped merge is about to record, comment lines
        /// stripped (`integrate::stopped_message`). Empty unless a merge
        /// is standing — the only operation finished from the commit box.
        op_message: String,
        /// The merge tool git would launch, empty when none is configured
        /// or when nothing is conflicted. Display only: the launch reads
        /// the config again.
        merge_tool: String,
        /// What the tick read of the push of the status's branch, both
        /// marks among it. Rides the status so it is never read against
        /// another branch; the toolbar weighs the push under these marks,
        /// not the refs snapshot's copy of the repository's
        /// ([`crate::remote::StatusPush::push_default`]). None with HEAD
        /// detached, and where the keys could not be read and the branch has
        /// no last reading ([`crate::remote::HeadPush::Moving`]).
        push: Option<crate::remote::StatusPush>,
        /// Pending paths whose change has something to say about line
        /// endings. Shared: most status reads repeat the previous answer.
        eol_marks: Arc<Vec<EolMark>>,
        /// Pending files that need Git LFS where git cannot run it; 0
        /// wherever it can, or where nothing pending needs it
        /// ([`crate::lfs`]).
        lfs_needed: usize,
        /// Of those, the paths a discard could not copy — the filter is
        /// required, so `git add` refuses them ([`crate::lfs::required`],
        /// `discards::copy`): their discard is not brought back. Empty
        /// wherever the filter is not required. Shared like `eol_marks`.
        not_copied: Arc<Vec<String>>,
        /// Every pending path needing Git LFS where git cannot run it, its
        /// filter required — `not_copied`, and the ones whose content is
        /// past the clean filter: a staged change, a deletion, a staged
        /// rename's old name. A press that puts one through the filter
        /// fails on it ([`crate::lfs::runs_on`]). Empty wherever the filter
        /// is not required. Shared like `eol_marks`.
        lfs_stuck: Arc<Vec<String>>,
        /// Why a standing rebase stopped: the tree alone cannot tell an
        /// `edit` stop from an empty one, and the exit card's words and
        /// `--skip`'s cost turn on which (デザイン規約 §進行中の操作から出る).
        /// Default while no rebase is.
        stop: integrate::RebaseStop,
    },
    /// What operation is standing and how far it has got — the badge's
    /// two halves — and which one of its kind it is, and nothing else
    /// ([`RepoSession::refresh_op_progress`]), the live operation decided as
    /// [`integrate::InProgress::from_state`] does.
    ///
    /// Its own event because it is asked several times a second and costs
    /// no process (files under the git directory), where the status
    /// snapshot costs a whole-tree `git status`
    /// (`ci/baseline/poll-cost-windows-x64.md`) — which is why it can run
    /// on `Metrics.opProgressMs` (the badge's `n/m` rides this tick: user
    /// decision — ask before changing). The state rides with the count:
    /// a short rebase is over before the poll tick that would have raised
    /// the badge, and a count without it would arrive where no badge
    /// stands (`opText` is what draws the band).
    OpProgress {
        op_state: OpState,
        progress: Option<conflict::Progress>,
        /// As `StatusLoaded::op_commits`.
        op_commits: String,
        /// When the git directory was read, on the same stamps as
        /// `StatusLoaded::looked`.
        looked: u64,
    },
    /// Answer to [`RepoSession::ask_merge_tools`]: names the settings field
    /// can offer, deliberate ones first. Empty is a valid answer.
    ///
    /// Sent twice where config named anything: those first, so the slow
    /// full read does not hold back a fast answer, then everything.
    /// `settled` marks the last.
    MergeToolsLoaded {
        names: Vec<String>,
        settled: bool,
    },
    /// Answer to [`RepoSession::check_remote_branch`]: whether the remote
    /// already carries that exact name. The question is echoed back — the
    /// asking box may have moved on to another name, or the question to
    /// another branch (`local`, whose history the tip was weighed against).
    RemoteBranchChecked {
        target: remote::RemoteBranch,
        local: String,
        state: remote::RemoteBranchState,
        /// The commit the remote advertised, none where it carries no
        /// such name or the ask failed — what an overwrite leases against.
        tip: Option<Oid>,
        /// Commits that tip reaches and this history does not — what an
        /// overwrite would drop. Zero unless `Refused`, the only state
        /// that has both the commit and the walk.
        theirs: u32,
    },
    /// Answer to [`RepoSession::check_branch_delete`]: whether the branch
    /// is merged into the reference point `branch --delete` measures
    /// against (its upstream, or HEAD without one). The branch is echoed
    /// back: the asking menu may be over another row by then.
    BranchDeleteChecked {
        branch: String,
        /// `None` where the reads could not say. Drawn like merged (no
        /// `-D`: a delete not shown to be refused is offered plain, and git
        /// answers the press), but kept apart for reading a run afterwards
        /// — every ask a newer one did not stop is answered, so a bare
        /// delete row is one whose answer said so.
        merged: Option<bool>,
    },
    /// Answer to [`RepoSession::check_plan_refs`]: how many commits of a
    /// plan's range a remote already has, and the branch standing on its
    /// base (`rebase_plan::PlanPreview::onto_ref`). The base is echoed
    /// back: the asking plan may have been replaced by then.
    PlanRefsChecked {
        upstream: String,
        published: u32,
        onto_ref: String,
    },
    /// Answer to [`RepoSession::ask_rebase_plan`]: the rows the
    /// interactive-rebase screen opens over. `from` is echoed back (inside
    /// the preview) and `generation` numbers the ask: two clicks a moment
    /// apart need not finish in order.
    RebasePlanLoaded {
        generation: u64,
        preview: rebase_plan::PlanPreview,
    },
    /// The same question refused by this end: the range cannot be
    /// replayed, and the screen never opens. The screen writes the
    /// wording, so the kind travels.
    RebasePlanRefused {
        generation: u64,
        from: String,
        refusal: rebase_plan::PlanRefusal,
    },
    /// The same question, and the read failed. The error goes out as its
    /// own [`SessionEvent::OpFailed`]; this lets the asking model leave
    /// its waiting state.
    RebasePlanFailed {
        generation: u64,
        from: String,
    },
    /// Whether anything besides HEAD's branch still reaches its tip once a
    /// rewrite moves the branch off it — so the rewrite rows can tell
    /// whether the old commits stay drawn or go to the reflog
    /// ([`crate::reachable`]). Sent when the answer moves.
    HeadReachChecked {
        reached_elsewhere: bool,
    },
    /// Answer to [`RepoSession::check_signature`].
    SignatureChecked {
        oid: String,
        signature: identity::Signature,
    },
    /// Answer to [`RepoSession::load_head_message`] — what an amend's editor
    /// starts from. Empty on an unborn branch.
    HeadMessageLoaded {
        message: String,
    },
    /// HEAD's author, read while an amend is in view
    /// ([`RepoSession::watch_amend`]) — whom an amend keeps. All empty on an
    /// unborn branch, and as an amend comes into view over a HEAD the last
    /// answer was not about.
    HeadAuthorLoaded {
        author: commit::HeadAuthor,
    },
    /// Answer to [`RepoSession::check_amend`]: whether an amend pressed
    /// now would leave HEAD changing nothing.
    AmendChecked {
        empties: bool,
    },
    /// Answer to [`RepoSession::read_name_rules`]: Git for Windows'
    /// whole-path limit, `None` where `core.longpaths` lifts it.
    NameRules {
        path_limit: Option<crate::ref_files::PathLimit>,
    },
    /// Author identity and signing configuration. Emitted on open so the
    /// UI can ask for an identity before the first commit fails.
    AuthorLoaded {
        config: identity::AuthorConfig,
    },
    /// The two people git records (`identity::AuthorConfig::recorded`) as
    /// `.mailmap` spells them ([`identity::shown`]), read behind each
    /// [`Self::AuthorLoaded`] and wherever HEAD moves; `None` where git
    /// records no such person.
    AuthorShown {
        shown: identity::Recorded,
    },
    /// That read failed: who a commit would be attributed to is not known,
    /// so the commit button says so rather than waiting on an answer that
    /// is not coming. The next read that lands answers with
    /// [`Self::AuthorLoaded`]; the failure itself is the error surface's
    /// (`OpFailed`).
    AuthorUnread,
    StashesLoaded {
        stashes: Vec<StashEntry>,
        /// When this listing looked, read like
        /// [`RefsLoaded::looked`](Self::RefsLoaded). Its own stamp because
        /// the stash is its own read, landing apart from the refs: measured
        /// against the refs' stamp, a dropped entry would reappear until it
        /// lands. Sent by a walk that read the stashes for itself too
        /// (`RepoSession::read_stashes`).
        looked: u64,
    },
    WorktreesLoaded {
        worktrees: Vec<crate::worktrees::WorktreeEntry>,
        /// When this listing looked, as [`Self::StashesLoaded`]: a removed
        /// worktree's row waits on a listing that saw the removal. Without
        /// the stamp a listing read before the write cannot be told from one
        /// after it, and draws the removed row back right after the answer.
        looked: u64,
    },
    DetailsLoaded {
        generation: u64,
        details: CommitDetails,
    },
    /// What a choice of several commits changed: the file list alone, the
    /// commits' rows being on screen already (デザイン規約 §複数のコミットを選ぶ).
    /// Shares the details numbering — both answer the same pane.
    SelectionLoaded {
        generation: u64,
        files: Vec<crate::parse::name_status::FileChange>,
    },
    /// A details failure is addressed to its request, including its error.
    /// The consumer surfaces it only if that request is still current.
    DetailsFailed {
        generation: u64,
        oid: Oid,
        error: GitError,
    },
    /// The diff of `target` could not be read; git's words went out as
    /// [`Self::OpFailed`]. Sent only for the diff the reader is still on,
    /// so the pane stops waiting for rows that are not coming. `command` is
    /// the run of git that said so ([`GitError::command`]), whose row the
    /// pane sends the reader to.
    DiffUnread {
        target: DiffTarget,
        command: Option<String>,
    },
    DiffLoaded {
        target: DiffTarget,
        /// The number the reader asked under ([`RepoSession::load_diff_asked`]),
        /// so it can tell which of its asks this answers — a read asked earlier
        /// can land after one asked later. 0 for a read nobody numbered (a
        /// poll's re-read, another worktree's file).
        asked: u64,
        /// Shared with the colouring that follows, which reads the same
        /// lines.
        patches: Arc<Vec<FilePatch>>,
        /// Pictures / binary sizes when the text diff is not the whole
        /// story (`None` for ordinary text files).
        preview: Option<FilePreview>,
        /// Fingerprint of the bytes `patches` was parsed from. Hunk/line
        /// selections carry it back, so a partial write can refuse a diff
        /// that drifted under the selection (`stage::apply_partial`).
        fingerprint: u64,
        /// What the same bytes said about line endings, if anything. Rides
        /// with the diff: a notice that appears after the reader has
        /// started is worse than none.
        endings: Option<crate::eol::Notice>,
        /// What changed inside each row (`intraline`). With the rows, not
        /// behind them like colours: it is cheap, and where a change is is
        /// the first thing a reader looks for.
        marks: Arc<crate::intraline::IntraMarks>,
        /// For the one row that has no patch at all — a repository of its
        /// own inside the working tree — the commit a stage of it would
        /// point at (`details::embedded`). `None` for every other target.
        embedded: Option<crate::details::Embedded>,
    },
    /// Syntax colours for the lines of a diff already sent. Behind the
    /// rows: colouring a few thousand lines lands outside the 100ms an
    /// interaction is allowed (ci/baseline/code-costs-windows-x64.md §着色),
    /// so the rows go out as soon as git answers and the colours follow.
    ///
    /// Never sent for a diff the reader has left: colouring it would be
    /// paid out of the file they are on now (`RepoSession::diff_epoch`).
    DiffColoured {
        target: DiffTarget,
        colors: crate::highlight::DiffColors,
        /// Whether these are the colours the diff ends on. False on the
        /// quick first answer a deep fallback-lexer diff sends ahead of
        /// its full read — anything waiting for "the colours" waits for
        /// true, or it latches the interim (app-ui.md §UI 自動化).
        settled: bool,
    },
    /// The whole new side of the diff just sent, which its gaps open onto
    /// (`reveal`) — checked against every line the diff shows of it. Behind
    /// the rows, for every diff something can be opened in
    /// (`reveal::opens`), so the reader can wait for it: where the colours
    /// read the file it goes at once, otherwise after a read of its own;
    /// `None` where that side cannot be read or says otherwise. Not for a
    /// diff another read has passed meanwhile — that read answers instead,
    /// and where it fails, nothing comes.
    DiffSource {
        target: DiffTarget,
        source: Option<Arc<crate::reveal::Source>>,
    },
    /// The colours of lines opened in a gap ([`RepoSession::colour_opened`]),
    /// by their numbers in `source` — which source they were read against,
    /// so lines of an older one are told apart. One answer per ask, none of
    /// its lines where the colouring failed.
    OpenedColoured {
        target: DiffTarget,
        source: Arc<crate::reveal::Source>,
        lines: Vec<(u32, crate::highlight::LineColors)>,
    },
    /// A background refresh/query failed (op is a stable identifier).
    /// `again`: a read the session makes on its own whose last one failed
    /// too — the failure already told, going on, with no row of its own in
    /// the command log (`RepoSession::fail_unasked`).
    OpFailed {
        op: &'static str,
        error: GitError,
        again: bool,
    },
    /// A branch move would take commits off the branch that no answer agreed
    /// to, or the branch moved under the move twice, so it was not made; or
    /// one landed on the commit it agreed to while `start` stands elsewhere
    /// now, and asks whether to follow it (`follow`).
    /// The UI asks before running it
    /// ([`super::TreeWrite::CheckoutMovingBranch`] with `agreed`). `lost` is
    /// how many commits `local` holds that `start` does not — what the move
    /// takes off it; 0 only where it asks to follow, or where the branch
    /// moved under the move twice.
    MoveNeedsAsk {
        local: String,
        start: String,
        lost: u32,
        /// The tip and the commit it moves onto the count was taken
        /// between: the answer holds to them
        /// ([`super::TreeWrite::CheckoutMovingBranch`]'s `agreed`).
        seen: super::MoveSeen,
        /// The move landed and `start` moved on from where it landed: asked
        /// whether to follow it. A first asking otherwise.
        follow: bool,
    },
    /// A landed move wrote over `count` commits written to `local` from
    /// outside after what it moved was weighed — while the question stood, or
    /// while the move was on its way (`branch::written_over`). They left the
    /// branch with the move; the discard log lists them with its line.
    MoveRanOver {
        local: String,
        count: u32,
    },
    /// A merge or a rebase pressed on a branch's or a remote branch's row
    /// landed on the row's commit `row`, and the ref points to another
    /// commit — moved since the press (`session::writes::history`). `name`
    /// is the ref as the row spelled it, of the kind `space`.
    RowRefMoved {
        rebase: bool,
        space: crate::refs::RefNamespace,
        name: String,
        row: Oid,
    },
    /// A stash entry's apply or pop landed, with something to tell: new
    /// files of its left out ([`crate::report::ReportKind::StashLeftOut`]),
    /// a pop on conflicts in files that held no work here, its entry kept
    /// ([`crate::report::ReportKind::StashKept`]), or work here staged for
    /// it that git would not unstage again
    /// ([`crate::report::ReportKind::StashLeftStaged`]). The write answers as
    /// landed; the report is the screen's to state as a refusal's is.
    /// `operation` is that write, whose rows of the log the report sends
    /// the reader to.
    StashTold {
        operation: Option<OperationId>,
        report: crate::report::WriteReport,
    },
    /// A remote branch's local one was made — landed on
    /// ([`crate::branch::CheckoutTarget::Create`]), or out in a new worktree
    /// ([`crate::worktrees::WorktreeOn::Tracking`]) —, and git set it to
    /// track nothing: `owning` is whose the reading is as the remotes read
    /// then — no one's, or two remotes' ([`crate::branch::Tracking::Refused`])
    /// —, and `fetchers` the remotes that fetch into it, by name.
    NotTracking {
        local: String,
        reading: crate::remote::TrackingRef,
        owning: crate::remote::Owning,
        fetchers: Vec<String>,
    },
    /// The graph stands with the discard log's entry put on, or taken off
    /// (`tip` `None`) — laid at once, or the walk asked for it landed
    /// ([`RepoSession::show_discard`]): a tip whose row is still not drawn
    /// lies past the window. `tip` is the
    /// entry's first, so an answer for an entry picked over cannot be read
    /// as the standing one's.
    DiscardWalked {
        tip: Option<Oid>,
    },
    /// What the discard log lists changed under a write: Platitude GG's own
    /// record gained a line (`discards::record`), or a restore brought parts
    /// back (`discards::restore`). `restored` is how each part came back, in order; empty
    /// for a write's record.
    DiscardsChanged {
        restored: Vec<crate::discards::Restored>,
    },
    /// The queue took a write up: git is about to run it. `id` is the
    /// acceptance's ([`RepoSession::submit`]); every later event about
    /// this write carries it.
    WriteStarted {
        id: OperationId,
        kind: OperationKind,
        /// What it may change, as accepted ([`Accepted::footprint`]):
        /// a write the tab did not ask for itself is known from here.
        footprint: crate::footprint::Footprint,
    },
    /// git stopped part-way through a write, leaving the operation
    /// standing to be finished. The
    /// [`WriteFinished`](SessionEvent::WriteFinished) that follows carries
    /// no error; this is what sends the screen to the conflicts.
    WriteStopped {
        id: OperationId,
        kind: OperationKind,
    },
    /// A write that lands at this worktree's tip where HEAD is on its
    /// branch landed on that branch from aside: HEAD had left it by the
    /// write's turn (`RemoteWrite::Pull`), so nothing moved here. The
    /// [`WriteFinished`](SessionEvent::WriteFinished) that follows is the
    /// write's answer; this is what keeps the screen from going to a tip
    /// nothing landed on.
    WriteAside {
        id: OperationId,
        kind: OperationKind,
    },
    /// A carried write — a move, a rewrite, a merge, a pull — landed, and
    /// something behind the landing failed: the hook git ran over a move, or
    /// work that did not all come back out of the stash (`build::Landed`).
    /// The [`WriteFinished`](SessionEvent::WriteFinished) that follows
    /// carries that failure as any refusal's; this is what tells the screen
    /// that HEAD, the index and the files stand where the write was to put
    /// them.
    WriteFailedBehind {
        id: OperationId,
        kind: OperationKind,
    },
    /// What a landed rewrite made of the commits it laid again, each old
    /// id beside its new one (`rewritten`, `commit::reworded`): where the
    /// screen goes on reading the commit it stands on (デザイン規約
    /// §履歴を合流させる). The
    /// [`WriteFinished`](SessionEvent::WriteFinished) that follows is the
    /// write's answer. A commit missing from it was left where it was, or
    /// did not come through as itself — dropped, folded away, already in the
    /// new base. None comes for a write that stopped or laid nothing again,
    /// where the line has moved on past telling, or where the page has been
    /// left.
    WriteRewrote {
        id: OperationId,
        became: Vec<(Oid, Oid)>,
    },
    /// A write's git command ended — the second of its three boundaries,
    /// between acceptance and [`WriteSettled`](SessionEvent::WriteSettled);
    /// the reads it invalidated have not been made yet. `error` is git's
    /// own message. Behind a commit git took, the status it left follows
    /// at once, worked out and not read
    /// ([`StatusLoaded`](SessionEvent::StatusLoaded)), where one follows
    /// from the status told before it (`StatusTold::answered`): not while an
    /// operation stands, a bisect among them, nor where a conflict is
    /// listed, no status has been told yet, the last one told looked before
    /// a write that moved its rows, or the session is closed.
    ///
    /// `report` is set where something outside this application refused
    /// the write and what it said is a report
    /// ([`crate::report::WriteReport`]); `error` still carries git's whole
    /// message for the log.
    ///
    /// `head_seq` is the smallest `seq` the first HEAD report after this
    /// write can carry (`Standing::fence`): the report at or above it
    /// answers a consumer waiting on the write, whichever arrives first.
    /// Unasked reads move it too.
    ///
    /// `reads_from` is the same fence for **listings**: the smallest stamp
    /// a read that looked after this write can carry, compared with the
    /// `looked` of [`RefsLoaded`](Self::RefsLoaded),
    /// [`StashesLoaded`](Self::StashesLoaded) and
    /// [`WorktreesLoaded`](Self::WorktreesLoaded). Counting arrivals cannot
    /// replace it: a listing in flight when the write ended says nothing
    /// about the write.
    ///
    /// `own_words` is what this application says of a failure no row of the
    /// command log says ([`GitError::own_words`]), shown as it is.
    WriteFinished {
        id: OperationId,
        kind: OperationKind,
        error: Option<String>,
        own_words: Option<String>,
        report: Option<crate::report::WriteReport>,
        head_seq: u64,
        reads_from: u64,
    },
    /// The reads the write invalidated have been made, every one of them
    /// having looked after it — the last of its three boundaries: nothing
    /// more is said under this id. Read by now: the tree and refs as the
    /// write's [`AfterWrite`] asks, the graph where either moved, the
    /// stash and worktree listings and the reads they asked for. Not the
    /// reachability walk (`settle_head_reach`), which answers when it can.
    ///
    /// The reads are made once behind a burst of writes (`session::write`):
    /// the writes of a burst settle one after another behind the same reads,
    /// so a write may settle after writes accepted behind it have answered
    /// — and those reads cover what each of the burst asks, which can be
    /// more than this write's own.
    ///
    /// `failed` names a walk that did not put the write's result on screen,
    /// the same under every write of the burst; it also went out as
    /// [`OpFailed`](SessionEvent::OpFailed), which carries no id, and this
    /// ties it to the write. A graph rebuild a newer request took over is
    /// answered by that request's pass. Where the tree, the refs or a
    /// listing behind the write did not land, the write is not settled here
    /// but told [`WriteUnseen`](SessionEvent::WriteUnseen), and settles at
    /// the next poll whose reads land, with nothing failed.
    ///
    /// Sent where nothing is read behind the write too, with nothing
    /// failed, so the boundaries balance while the session closes: a write
    /// cancelled with the session, one that answered after it closed, and
    /// one still unseen at the close.
    WriteSettled {
        id: OperationId,
        kind: OperationKind,
        failed: Vec<FollowUp>,
    },
    /// The first reads for the write under `id` are over and `failed` did
    /// not land ([`FollowUp::holds_the_write`]): what the screen holds of
    /// the tree, the refs or the listings is from before it. For a write of
    /// this session's, said in place of its
    /// [`WriteSettled`](SessionEvent::WriteSettled); for one of a session
    /// that went ([`RepoSession::read_for`]), at the first poll for it that
    /// fails. Either way said once, and the settle — `WriteSettled` or
    /// [`ReadFor`](SessionEvent::ReadFor) — follows at the next poll whose
    /// reads all land (`graph_refresh::Unseen`). Each failure also went out
    /// as [`OpFailed`](SessionEvent::OpFailed).
    WriteUnseen {
        id: OperationId,
        failed: Vec<FollowUp>,
    },
    /// A read begun after [`RepoSession::read_for`] was asked for `id` — a
    /// write of a session that went — has landed: what it told went out
    /// ahead of this, and the graph that shows it, or that graph's failure.
    /// The settle of that write, as far as this session's page is concerned.
    ReadFor {
        id: OperationId,
    },
    /// A git command was asked for (command log) — told at the ask, before
    /// its slot and its spawn. Only what the user asked for, unless
    /// background reads were switched on — plus the fetches nobody asked
    /// for that git said no to, which arrive when they end (`process::Kept`).
    CommandStarted {
        id: u64,
        /// The command as a log line shows it.
        display: String,
        /// The same command with the always-applied configuration and
        /// environment spelled out, for copying.
        full: String,
        /// Wall clock at the ask, milliseconds since the epoch.
        at_ms: i64,
        /// Whether the reader asked for it. A row nobody asked for raises
        /// no panel and reddens no mark
        /// (デザイン規約 §git が言ったことを読む場所).
        ///
        /// Decided by the handle the command ran on (`process::Kept`, plugged
        /// in through `GitExecutor::observed`) and carried on the row, so a
        /// panel that opens always holds the command that opened it.
        asked: bool,
        /// The write this command ran under (its acceptance id), so a
        /// compound write reads as one operation. `None` for a read; a
        /// write's unasked fetches carry it too.
        operation: Option<OperationId>,
    },
    /// The command with this id ended.
    CommandFinished {
        id: u64,
        end: CommandEnd,
        /// Time spent waiting for a slot before the spawn
        /// (`process::Slots`) — the application's time, told apart from
        /// git's.
        waited_ms: u64,
        /// What the process took, from the spawn to the reap, or what it
        /// took to find that git does not start there.
        elapsed_ms: u64,
        /// git's own output on the way out (stderr), or the reason it
        /// never ran. Empty when it said nothing.
        message: String,
    },
}
