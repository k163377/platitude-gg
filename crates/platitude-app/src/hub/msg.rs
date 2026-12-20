//! What the background threads send the main thread, one enum per
//! feed.

use super::*;

/// What came back about a folder asked for, before it is a tab. Every road
/// in waits for one (`strip::landing_for` answers it).
#[derive(Debug)]
pub enum OpenMsg {
    /// The worktree the folder is in, and its repository
    /// ([`platitude_core::repo::Place`]).
    Placed { place: platitude_core::repo::Place },
    /// The folder will not open. Where that is said is the road's
    /// (デザイン規約 §リポジトリを開く, `TabsModel::land`).
    Refused {
        path: PathBuf,
        /// The folder to reopen the picker at — the one this sits in.
        near: String,
        /// What the picker's dialog words it by (`OpenWords.openFailure`).
        kind: &'static str,
        /// git's own words, for the kinds whose screens quote them
        /// (`OpenWords.openFailureQuotesGit`).
        message: String,
        /// What the notice over the tab sent there words it by
        /// (`OpenWords.worktreeNotOpenedWhy`): [`FOLDER_GONE`],
        /// [`NOT_A_WORKTREE`], `timed-out`, or `kind`.
        worktree_why: &'static str,
    },
}

/// Why a worktree will not open: its folder is not there.
pub const FOLDER_GONE: &str = "gone";

/// Why a worktree will not open: its folder stands, and is no worktree of the
/// repository now.
pub const NOT_A_WORKTREE: &str = "not-a-worktree";

/// What became of a clone, for the dialog that asked — there is no tab
/// yet (`CloneDialog.qml`).
#[derive(Debug)]
pub enum CloneMsg {
    /// The folder that was named — git was told to put it there.
    Done { path: PathBuf },
    /// `message` is git's own answer, quoted by the dialog and not
    /// classified here.
    Failed { message: String },
}

/// Tab-level messages (open lifecycle + background errors + write state).
#[derive(Debug)]
pub enum TabMsg {
    Opened {
        title: String,
        path: String,
        /// The refs are files, whose names the system rules too
        /// (`platitude_core::ref_files`).
        refs_as_files: bool,
    },
    /// The repository behind this tab would not open; `kind`, `message` and
    /// `worktree_why` as in `OpenMsg::Refused`.
    OpenFailed {
        kind: &'static str,
        path: String,
        message: String,
        worktree_why: &'static str,
    },
    /// A read failed (`SessionEvent::OpFailed`), `op` which. `own_words` is
    /// what this application says of it where no row of the command log does
    /// ([`platitude_core::GitError::own_words`]), empty for the rest, and
    /// `command` the run of git it ended in as the log spells it
    /// ([`platitude_core::GitError::command`]): the row the reader is sent
    /// to (`CommandsModel.sendTo`), empty where no run carries it.
    /// `quiet`: nobody is to be told — the failure is one already told,
    /// going on, or the pane that asked says it in place.
    ReadFailed {
        op: String,
        own_words: String,
        command: String,
        quiet: bool,
    },
    /// git stopped part-way through the write in flight and left the
    /// operation standing. Arrives before the `WriteState` ending that
    /// write, whose `kind` says which write it was.
    WriteStopped,
    /// The write in flight landed on a branch this worktree is not on and
    /// left HEAD where it was (`SessionEvent::WriteAside`). Arrives before
    /// the `WriteState` ending that write, as [`Self::WriteStopped`] does.
    WriteAside,
    /// The write in flight landed, and something behind the landing failed
    /// (`SessionEvent::WriteFailedBehind`). Arrives before the `WriteState`
    /// ending that write, whose `error` is that failure, as
    /// [`Self::WriteStopped`] does.
    WriteFailedBehind,
    /// What the rewrite in flight made of the commits it laid again, old
    /// beside new (`SessionEvent::WriteRewrote`). Arrives before the
    /// `WriteState` ending that write, as [`Self::WriteStopped`] does.
    WriteRewrote(Vec<(platitude_core::Oid, platitude_core::Oid)>),
    /// A read the page's pace started has ended (`SessionEvent::PacedRead`):
    /// this tree's where `worktree` is `None`, else that worktree's, by the path git
    /// printed.
    PacedRead { worktree: Option<String> },
    /// A write started / ended. `error` is git's own words where it failed;
    /// the page tells the failure as a notice, off `report` where somebody
    /// turned it down for a reason that has a name, off `own_words` where
    /// this application alone says what went wrong
    /// ([`platitude_core::GitError::own_words`]; デザイン規約 §答えの要らない報せ).
    WriteState {
        /// The id handed back when the write was asked for
        /// (`platitude_core::OperationId`) — what a reader waiting on its
        /// own write matches.
        id: u64,
        /// The queue's kind as it is; the word QML shows is made from it at
        /// the record (`repo_tab::answer::Answer::of`), and so is what an
        /// answer means to the page.
        kind: platitude_core::OperationKind,
        running: bool,
        error: String,
        own_words: String,
        report: Option<platitude_core::WriteReport>,
        /// The smallest number the first HEAD report after this write can
        /// carry (`SessionEvent::WriteFinished::head_seq`); 0 while
        /// running. What a landing on the write's tip arms on
        /// (`WorktreeModel.headSeq`).
        head_seq: u64,
        /// The smallest stamp a listing that looked after this write can
        /// carry (`SessionEvent::WriteFinished::reads_from`); 0 while
        /// running. Rows held off screen for the write are put back on it:
        /// listings arrive on other feeds in no fixed order, so only the
        /// stamp is evidence (`ops::StandIn`).
        reads_from: u64,
    },
    /// Everything that write invalidated has been read again and
    /// published (`SessionEvent::WriteSettled`) — nothing further is
    /// coming for it. Published onto the other feeds, ahead of this
    /// message; whether their drains have run by the time the tab's takes
    /// it is not this message's to say, so the tab waits them out
    /// (`RepoTab::settle_heard`) before a run photographing the page the
    /// write leaves goes on (`AutoActDriver.writeBarrier`). The id alone:
    /// two writes of a kind answer alike (`write_watch`).
    WriteSettled { id: u64 },
    /// What a write starting may change, as the session accepted it
    /// (`SessionEvent::WriteStarted::footprint`), ahead of its
    /// `WriteState`: a write that did not go on through `hub::ask` holds
    /// back only what it meets, as an asked one does
    /// (`RepoTab::put_out`).
    WriteFootprint {
        id: u64,
        footprint: platitude_core::footprint::Footprint,
    },
    /// The tab's writes out moved — a write went on at its ask
    /// (`hub::ask`), whichever model asked, a session opened, or git
    /// answered a write of a session that went (`BridgeSink`'s answer not
    /// carried): the tab reads them again (`RepoTab::outs_heard`).
    OutsMoved,
    /// The worktree the tab stands in drew where HEAD is, the first time
    /// since the page forgot the one it left (`hub::tree_drawn`): the stand
    /// is over once its session has answered too, and the tab reads it
    /// again (`RepoTab::read_stand`).
    TreeDrawn,
    /// A press of another model's went out under `id` at its ask
    /// (`hub::ask_pressed`) — a plan's run, a restore —, for the tab to wait
    /// on its own answer as for its own presses (`ops::Answers`), and for a
    /// run's armed watch to keep as its write (`write_watch`). Read ahead
    /// of every answer in the batch it came in (`RepoTab::absorb`): put on
    /// after the session took the write, it can trail the answer.
    Pressed { id: u64, asked: crate::ops::Asked },
    /// git answered a write `id` of a session the tab has left standing
    /// elsewhere (`BridgeSink::retire_reads`) — a refusal, or a landing
    /// something here waits on (`error` empty; [`told_where_left`]). Handed
    /// to the press here that still waits on it — a branch's push, whose mark
    /// is the branch's wherever the page stands
    /// (`ops::Answers::stand_elsewhere`) —; else a refusal is told as one
    /// nobody here pressed for (`RepoTab::left_answered`), the reader having
    /// asked for it wherever the tab stands now, and a commit's landing takes
    /// its worktree's draft (`Hub::commit_landed`).
    /// Kept when a session opening empties the feed
    /// ([`Self::outliving_its_session`]).
    LeftAnswered {
        id: u64,
        kind: OperationKind,
        error: String,
        own_words: String,
        report: Option<platitude_core::WriteReport>,
    },
    /// The session standing read the repository again for `id`, a write
    /// of a session that went (`SessionEvent::ReadFor`): what it left is in
    /// the models once the drains ahead are through, and it leaves the
    /// writes out then (`RepoTab::read_for_heard`).
    ReadFor { id: u64 },
    /// The first status read for that write did not land — the queue's behind
    /// it, or the one the session standing made for a write of a session
    /// that went (`SessionEvent::WriteUnseen` naming `FollowUp::Status`): the
    /// write stays out until the next poll whose reads land settles it. A stage
    /// press that moved every row it names stops holding the doors on it,
    /// and leaves the writes out as at a settle (`ops::StageAhead::let_off`);
    /// the press itself stands until the next status that lands.
    StatusUnread { id: u64 },
    /// Pushed by the hub when what a status reader drew moved the stage
    /// presses — one let go, or the doors of one whose status read failed
    /// (`ops::StageAhead::take_notice`): the tab reads the presses again —
    /// its Commit button waits on them (`RepoTab::read_writes_out`).
    PressLetGo,
    /// A branch move would take `lost` commits off the branch and was not
    /// made, or one landed and its start moved on (`follow`: asked whether to
    /// follow it); `seen` is the tip and the commit it moves onto that count
    /// was taken between, which the answer holds to
    /// (`SessionEvent::MoveNeedsAsk`).
    MoveNeedsAsk {
        local: String,
        start: String,
        lost: i32,
        seen: platitude_core::session::MoveSeen,
        follow: bool,
    },
    /// A landed move wrote over `count` commits written to `local` from
    /// outside after it was shown (`SessionEvent::MoveRanOver`).
    MoveRanOver { local: String, count: i32 },
    /// A branch a press made off a remote branch that git set to track
    /// nothing (`SessionEvent::NotTracking`).
    NotTracking(crate::encode::NotTracked),
    /// A merge or a rebase of a ref's row that landed with the ref off the
    /// row's commit (`SessionEvent::RowRefMoved`).
    RowRefMoved(crate::encode::RowMoved),
    /// A stash entry's apply or pop that landed with something to tell —
    /// files of its left out, a pop's entry kept on conflicts, work staged
    /// for it left staged (`SessionEvent::StashTold`). `id` is the write, 0
    /// where none is named.
    StashTold {
        id: u64,
        report: platitude_core::WriteReport,
    },
    /// What the discard log lists changed under a write
    /// (`SessionEvent::DiscardsChanged`): `restored` is how each part a
    /// restore brought back came back, empty for a write's record.
    DiscardsChanged {
        restored: Vec<platitude_core::discards::Restored>,
    },
    /// Whether a remote already carries a branch name. The question rides
    /// along: the asking box may be on another name by now, or the
    /// question on another branch (`local`).
    RemoteBranch {
        target: platitude_core::remote::RemoteBranch,
        local: String,
        /// `platitude_core::remote::RemoteBranchState` by its wire name.
        state: String,
        /// The commit the remote advertised, hex; empty where it named none.
        tip: String,
        /// Commits that tip has and this history does not.
        theirs: i32,
    },
    /// Whether `branch --delete` would go through. The branch rides along:
    /// the menu may be over another row by now.
    BranchDelete {
        branch: String,
        /// `"yes"` / `"no"` / `"unknown"`, as the rows answer it
        /// (`GraphModel::branch_delete_merged`).
        merged: &'static str,
    },
    /// Merge tool names the settings field can offer. Empty is an answer.
    /// `settled` false is the fast half, with the slow read still out.
    MergeTools { names: Vec<String>, settled: bool },
    /// Author identity and signing state.
    Author {
        /// The two people git records a commit with
        /// (`identity::AuthorConfig::recorded`) — not only off `user.*`.
        recorded: platitude_core::identity::Recorded,
        /// Whether a merge that could fast-forward makes a merge commit
        /// (`identity::AuthorConfig::merge_ff`).
        merge_ff: platitude_core::identity::MergeFf,
        /// `commit.gpgsign` alone: the commit editor is what says so,
        /// and `tag.gpgsign` would make it say it falsely.
        sign_commits: bool,
        signing_format: String,
    },
    /// The read behind [`Self::Author`] failed (`SessionEvent::AuthorUnread`).
    AuthorUnread,
    /// Those two people as `.mailmap` spells them
    /// (`SessionEvent::AuthorShown`).
    AuthorShown {
        shown: platitude_core::identity::Recorded,
    },
    /// One commit's signature: the outcome the UI shows (empty for an
    /// unsigned commit), git's own `%G?` letter behind it, and who signed.
    Signature {
        oid: String,
        kind: String,
        code: String,
        signer: String,
    },
    /// Configured remote names and which one pushes go to. `push_default`
    /// is empty where none is marked; `push_default_local` says whether
    /// this repository's own config marked it — a mark from elsewhere
    /// cannot be cleared here.
    Remotes {
        names: Vec<String>,
        /// Their fetch URLs, in the same order.
        urls: Vec<String>,
        /// Whose each remote row is (`remote::Owners`), off the same read.
        owners: platitude_core::remote::Owners,
        push_default: String,
        push_default_local: bool,
        /// `checkout.defaultRemote`, the other key marking a remote as
        /// origin; empty where unset.
        checkout_default: String,
    },
    /// HEAD's message, for prefilling an amend.
    HeadMessage { message: String },
    /// HEAD's author while an amend is in view (`commit::HeadAuthor`).
    HeadAuthor {
        author: platitude_core::commit::HeadAuthor,
    },
    /// Whether an amend pressed now would leave HEAD changing nothing.
    AmendChecked { empties: bool },
    /// Git for Windows' whole-path limit here, as a name box asked it
    /// (`RepoSession::read_name_rules`).
    NameRules {
        path_limit: Option<platitude_core::ref_files::PathLimit>,
    },
    /// A fetch nobody asked for (the interval's, an opening's, or the one
    /// behind a refused push) started or ended. Kept off the error surface
    /// — the toolbar indicator carries it, so an offline machine stays
    /// quiet. Under the write's own id and kind: the indicator turns until
    /// that write's settle, which comes as any other's (`WriteSettled`).
    AutoFetch {
        id: u64,
        kind: platitude_core::OperationKind,
        running: bool,
        error: String,
    },
}

/// Whether git's answer to a write of kind `kind` is the page's to hear
/// after it left the session that asked (`TabMsg::LeftAnswered`): every
/// refusal, and the landings something kept past that session waits on — a
/// branch's push, whose mark is its press's here
/// (`ops::Answers::stand_elsewhere`), and a commit, whose words are the
/// worktree's draft (`Hub::commit_landed`).
#[must_use]
pub(super) fn told_where_left(kind: OperationKind, refused: bool) -> bool {
    refused || matches!(kind, OperationKind::Push | OperationKind::Commit)
}

impl TabMsg {
    /// What the message still says of a session that went, which the page
    /// is to hear whatever session stands next — kept when one opening
    /// empties the tab's feed (`Feeds::clear_queued_reads`): an answer told
    /// as the left session's — and one queued as the session's own, the page
    /// leaving before it drained it, where it is owed the same word
    /// ([`told_where_left`]).
    #[must_use]
    pub fn outliving_its_session(self) -> Option<Self> {
        match self {
            Self::LeftAnswered { .. } => Some(self),
            Self::WriteState {
                id,
                kind,
                running: false,
                error,
                own_words,
                report,
                ..
            } if told_where_left(kind, !error.is_empty()) => Some(Self::LeftAnswered {
                id,
                kind,
                error,
                own_words,
                report,
            }),
            _ => None,
        }
    }

    /// The word a failure's notice is written from where the remote could
    /// not be reached ([`platitude_core::remote::unreached`],
    /// `ReportWords.writeFailedWhy`), empty for any other failure.
    pub fn unreached_word(said: &str) -> String {
        platitude_core::remote::unreached(said)
            .map_or("", |why| why.word())
            .to_string()
    }
}

/// Where HEAD stands, from the one record (`session::standing`) — handed
/// to every consumer that draws something at HEAD, so none reads a source
/// of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeadMsg {
    /// The commit; none on a branch with no commits yet.
    pub oid: Option<platitude_core::Oid>,
    /// The branch, empty when detached or unborn-without-a-name.
    pub branch: String,
    pub detached: bool,
    /// While detached, the branch a rebase or bisect keeps to the worktree,
    /// and which of them keeps it (`HeadState::kept`); `None` otherwise.
    pub kept: Option<platitude_core::worktrees::KeptBranch>,
    /// The report's number (`SessionEvent::HeadObserved::seq`), rising
    /// across sessions. A report at or above the `head_seq` a write's
    /// answer named looked after the write.
    pub seq: u64,
}

impl HeadMsg {
    pub fn of(head: &platitude_core::refs::HeadState, seq: u64) -> Self {
        Self {
            oid: head.oid,
            branch: head.branch.clone().unwrap_or_default(),
            detached: head.detached,
            kept: head.kept.clone(),
            seq,
        }
    }
}

/// The headline consumer's feed (`WorktreeModel`) — one queue, so the
/// counts never arrive ahead of the branch they are about.
#[derive(Debug)]
pub enum StateMsg {
    Head(HeadMsg),
    Status(Box<StatusMsg>),
    /// Whether a remote already has the commit HEAD is on. `oid_hex` is
    /// that commit, empty on an unborn branch; a consumer holding another
    /// HEAD shows no warning.
    HeadPublished {
        oid_hex: String,
        published: bool,
    },
    /// Whether anything besides the current branch still reaches its
    /// tip, which is what a rewrite here would cost.
    HeadReach {
        reached_elsewhere: bool,
    },
}

/// The stashes section's entries, and when the read that listed them
/// looked (`SessionEvent::StashesLoaded`). A stamp of its own because the
/// stash is a read of its own, landing apart from the refs: a dropped row
/// measured against the refs' stamp would come back until it lands.
#[derive(Debug)]
pub struct StashList {
    pub entries: Vec<StashEntry>,
    pub looked: u64,
}

/// The worktrees, and when the read that listed them looked
/// (`SessionEvent::WorktreesLoaded`) — a removed worktree's row waits on it, as
/// a dropped stash waits on [`StashList`].
#[derive(Debug)]
pub struct WorktreeList {
    pub entries: Vec<platitude_core::worktrees::WorktreeEntry>,
    pub looked: u64,
}

/// A sidebar refs section's snapshot, and — for the branches section —
/// where HEAD stands (`session::standing`).
#[derive(Debug)]
pub enum RefsMsg {
    Snapshot {
        snapshot: Arc<RefsSnapshot>,
        /// When the pass that read this looked
        /// (`SessionEvent::RefsLoaded::looked`) — the pass's moment, not
        /// when a section applies it. Measured against a write's
        /// `reads_from`.
        looked: u64,
    },
    Head(HeadMsg),
}

/// Graph-model messages (log stream lifecycle).
#[derive(Debug)]
pub enum GraphMsg {
    /// Where HEAD stands — finds the worktree's row and starts a range
    /// asked of the rows. Its own message: the chips arrive a pass after
    /// the rows, and a move lands before either.
    Head(HeadMsg),
    Started {
        generation: u64,
    },
    Chunk {
        generation: u64,
        rows: Vec<LogRow>,
    },
    Labels {
        generation: u64,
        rows: Vec<(u32, Vec<RefLabel>)>,
    },
    Finished {
        generation: u64,
        total: u32,
        elapsed_ms: u64,
        /// Commits the walk emitted (the truncation footer's number —
        /// see [`SessionEvent::LogFinished`]).
        walked: u32,
        truncated: bool,
    },
    /// Whole-graph replacement in one message (see
    /// [`SessionEvent::LogReplaced`]): applied in place so no empty
    /// model is ever visible.
    Replaced {
        generation: u64,
        rows: Vec<LogRow>,
        elapsed_ms: u64,
        walked: u32,
        truncated: bool,
    },
    /// The graph laid out again without walking (see
    /// [`SessionEvent::LogRelaid`]): the commit rows it keeps come by id,
    /// from the graph `from` or from what an earlier one set aside; the
    /// uncommitted rows come whole.
    Relaid {
        generation: u64,
        from: u64,
        rows: Vec<RelaidRow>,
        walked: u32,
        truncated: bool,
    },
    Failed {
        generation: u64,
        message: String,
    },
    /// The graph on screen has fallen behind the repository, or caught up
    /// (see [`SessionEvent::LogStale`]). No generation: it is about the
    /// whole picture, whatever stream drew it.
    Stale {
        stale: bool,
    },
    /// The graph's walk has gone silent, or a pass has answered since
    /// (see [`SessionEvent::LogSilent`]). No generation, as `Stale`.
    Silent {
        silent: bool,
    },
    /// The commits only a hidden branch reaches (see
    /// [`SessionEvent::UndrawnRead`]). No generation, as `Stale`: the rows
    /// may draw as they did.
    Undrawn(Arc<Undrawn>),
    /// The commits a shallow clone's history stops under (see
    /// [`SessionEvent::ShallowRead`]). No generation, as `Undrawn`.
    Shallow(Arc<Vec<platitude_core::Oid>>),
    /// The graph stands with the discard log's entry — its walk landed, or
    /// none was needed (see [`SessionEvent::DiscardWalked`]): the entry's
    /// first tip, full hex, empty for an entry taken off.
    DiscardWalked {
        tip: String,
    },
}

/// Command-log messages: one git invocation, start and end, and the end of
/// a write's commands.
///
/// Both halves of an invocation carry `run`, the session they came from:
/// the log outlives sessions, each numbers its invocations from one, and
/// matched by id alone a new session's first command would answer for the
/// old one's row (`CommandsModel::Invocation`).
#[derive(Debug)]
pub enum CommandMsg {
    Started {
        run: u64,
        id: u64,
        display: String,
        full: String,
        at_ms: i64,
        /// Whether the reader asked for it. An unasked fetch arrives only
        /// when git said no, and its row neither reddens the mark nor
        /// raises the panel (デザイン規約 §git が言ったことを読む場所).
        asked: bool,
        /// The write it ran under (`OperationId::as_u64`), 0 for a read
        /// outside any.
        operation: u64,
    },
    Finished {
        run: u64,
        id: u64,
        /// Exit code, or `None` when git never ran to a code of its own
        /// (killed by the timeout, cancelled, failed to start).
        code: Option<i32>,
        /// Why there is no code, for the row to say instead.
        note: String,
        /// The code is an answer this command was asked for, so the row
        /// is not a failure however it exited.
        answered: bool,
        /// Stopped from this end: git said no to nothing, so the mark stays
        /// as it was. The one a page can still hear of is a read for the
        /// page under way as the tab was stood in another worktree
        /// (`session::page_reads` in core) — its log stays on screen.
        stopped: bool,
        /// Time spent waiting for a slot before the spawn — the
        /// application's, shown apart from git's
        /// (`platitude_core::process::Slots`).
        waited_ms: i64,
        elapsed_ms: i64,
        message: String,
    },
    /// The write `operation` has settled, and every command it ran was
    /// said ahead of this on the same feed: a write's run has returned
    /// before its `SessionEvent::WriteSettled` goes out, and each command
    /// says its start and end from inside that run
    /// (`process::GitExecutor::execute`). The log's receipt of a write's
    /// records, a write with no command included (`CommandsModel.recorded`).
    Settled { operation: u64 },
}

/// The badge's two halves and which operation they are of, several times a
/// second while a replaying write is out (`SessionEvent::OpProgress`). A
/// slice of [`StatusMsg`] that costs no git process.
#[derive(Debug)]
pub struct OpProgressMsg {
    pub op_state: OpState,
    pub progress: Option<platitude_core::conflict::Progress>,
    pub op_commits: String,
    /// When it was read (`SessionEvent::OpProgress::looked`).
    pub looked: u64,
}

/// What another worktree is holding, for the read-only pane
/// (`SessionEvent::CarriedStatusLoaded`). Not a [`StatusMsg`]: the rest of
/// that is about the tree this window can write.
#[derive(Debug)]
pub struct CarriedStatusMsg {
    /// The worktree this is about, as git printed its path. Only the
    /// worktree the pane stands on is sent (`RepoSession::read_carried_status`).
    pub at: String,
    /// The worktree's own name, for the band that says whose files these are.
    pub name: String,
    pub status: WorktreeStatus,
}

/// What a reader holding `status` weighs for it in a memory report: the
/// whole of it where the reader is its one holder — a picture drawn with
/// the stage presses in it, another worktree's rows — and nothing where it
/// is shared ([`StatusMsg::status`]): the session counts the one it keeps
/// (`status-told`), and counted at every holder one allocation would read
/// as five. Once the session has gone on to the next status, an earlier one
/// still held by two readers or more is counted by nobody.
#[must_use]
pub fn own_status_bytes(status: &Arc<WorktreeStatus>) -> usize {
    use platitude_core::mem::Footprint as _;
    if Arc::strong_count(status) == 1 {
        status.heap_bytes()
    } else {
        0
    }
}

#[derive(Debug)]
pub struct StatusMsg {
    /// The session's own allocation (`SessionEvent::StatusLoaded::status`),
    /// shared by every reader it is handed to: a status is as long as the
    /// tree is dirty, and a copy per reader would be made on every read.
    pub status: Arc<WorktreeStatus>,
    /// The number of the report of HEAD this status stands beside
    /// (`SessionEvent::StatusLoaded::head_seq`): the counts are about
    /// the HEAD the consumer holds only while the two numbers agree.
    pub head_seq: u64,
    /// When the tree was looked at (`SessionEvent::StatusLoaded::looked`):
    /// orders `op_state`, `progress` and `op_commits` against
    /// [`OpProgressMsg`].
    pub looked: u64,
    pub op_state: OpState,
    /// "commit N of M" while a rebase is stepping.
    pub progress: Option<platitude_core::conflict::Progress>,
    /// What tells the operation standing from another of its kind
    /// (`SessionEvent::StatusLoaded::op_commits`).
    pub op_commits: String,
    /// What the two sides of a conflict are called. Empty names while
    /// nothing is stopped, or where git left nothing to name one by.
    pub sides: platitude_core::conflict::Sides,
    /// The message a stopped merge is about to record. Empty unless one
    /// is standing.
    pub op_message: String,
    /// The merge tool git would launch. Empty with none configured, or
    /// while nothing is conflicted. Names the menu row; the launch reads
    /// the config again.
    pub merge_tool: String,
    /// What the tick read of the push of the status's branch. Rides the
    /// status because it is per-branch: read for the branch in `status`;
    /// none where nothing of it could be read.
    pub push: Option<platitude_core::remote::StatusPush>,
    /// Pending files whose change has something to say about line endings.
    pub eol_marks: Arc<Vec<platitude_core::session::EolMark>>,
    /// Pending files that need Git LFS where git cannot run it.
    pub lfs_needed: usize,
    /// Of those, the paths a discard could not copy (the filter is
    /// required): their discard is not brought back.
    pub not_copied: Arc<Vec<String>>,
    /// Every pending path git fails a press on for want of Git LFS
    /// (`SessionEvent::StatusLoaded::lfs_stuck`).
    pub lfs_stuck: Arc<Vec<String>>,
    /// Why a standing rebase is standing — the `edit` stop that a clean
    /// tree cannot be told from an empty stop by. Default while none is.
    pub stop: platitude_core::integrate::RebaseStop,
}

/// The rebase-plan feed: the rows the interactive-rebase screen opens
/// over, or the refusal that keeps it shut. `from` says which click it
/// answers — that click may be behind another by now.
#[derive(Debug)]
pub enum PlanMsg {
    Loaded {
        preview: platitude_core::rebase_plan::PlanPreview,
    },
    Refused {
        from: String,
        refusal: platitude_core::rebase_plan::PlanRefusal,
    },
    /// The read failed (the failure itself reaches the error surface);
    /// this puts the model's waiting state down.
    Failed { from: String },
    /// What the refs say about the plan, asked again after they moved under
    /// it: how much of its range a remote has, and the branch on its base
    /// (empty where none stands there). Names the base, so a plan since put
    /// away drops it.
    RefsChecked {
        upstream: String,
        published: i32,
        onto_ref: String,
    },
}

/// The diff feed: the rows, and their colours behind them (see
/// [`platitude_core::session::SessionEvent::DiffColoured`]).
#[derive(Debug)]
pub enum DiffMsg {
    Loaded {
        target: DiffTarget,
        /// The pane's number for the ask this answers
        /// (`SessionEvent::DiffLoaded::asked`).
        asked: u64,
        patches: Arc<Vec<FilePatch>>,
        /// Boxed: it is most of this message, and unboxed every message on
        /// the feed — colours included — would pay its size.
        preview: Option<Box<FilePreview>>,
        /// Fingerprint of the diff's source bytes; selections carry it
        /// back so a partial write can refuse a drifted diff.
        fingerprint: u64,
        /// What the same bytes said about line endings, if anything.
        endings: Option<platitude_core::eol::Notice>,
        /// What changed inside each row (`intraline`), ahead of the colours.
        marks: Arc<platitude_core::intraline::IntraMarks>,
        /// The commit a stage of this row would point at, for the one row
        /// that has no patch: a repository of its own inside the working tree
        /// (`details::embedded`).
        embedded: Option<platitude_core::details::Embedded>,
    },
    /// Colours for the lines of the diff named by `target`, addressed the
    /// way the rows are. Never arrives for a diff nobody is on.
    Coloured {
        target: DiffTarget,
        colors: platitude_core::highlight::DiffColors,
        /// Whether these are the colours the diff ends on (see
        /// `SessionEvent::DiffColoured`).
        settled: bool,
    },
    /// The diff of `target` could not be read: the pane stops waiting.
    /// git's words are under `command`'s row in the log
    /// ([`TabMsg::ReadFailed`]).
    Unread { target: DiffTarget, command: String },
    /// The side the diff's gaps open onto
    /// (`SessionEvent::DiffSource`), behind its rows.
    Source {
        target: DiffTarget,
        /// `None` where that side cannot be read or says otherwise.
        source: Option<Arc<platitude_core::reveal::Source>>,
    },
    /// The colours of lines opened in a gap, by their numbers in `source`
    /// (`SessionEvent::OpenedColoured`).
    OpenedColoured {
        target: DiffTarget,
        source: Arc<platitude_core::reveal::Source>,
        lines: Vec<(u32, platitude_core::highlight::LineColors)>,
    },
}

impl DiffMsg {
    pub fn target(&self) -> &DiffTarget {
        match self {
            DiffMsg::Loaded { target, .. }
            | DiffMsg::Coloured { target, .. }
            | DiffMsg::Source { target, .. }
            | DiffMsg::OpenedColoured { target, .. }
            | DiffMsg::Unread { target, .. } => target,
        }
    }
}

/// The details feed: the answer, or word that none is coming — only a
/// message can take down the pane's spinner.
#[derive(Debug)]
pub enum DetailsMsg {
    Loaded {
        generation: u64,
        details: Box<platitude_core::details::CommitDetails>,
    },
    /// What a choice of several commits changed — the file list alone
    /// (デザイン規約 §複数のコミットを選ぶ).
    Selection {
        generation: u64,
        files: Vec<platitude_core::parse::name_status::FileChange>,
    },
    /// Only the consumer of the matching request may surface this error.
    /// `own_words` and `command` as in [`TabMsg::ReadFailed`].
    Failed {
        generation: u64,
        oid_hex: String,
        own_words: String,
        command: String,
    },
}

impl DetailsMsg {
    pub fn generation(&self) -> u64 {
        match self {
            Self::Loaded { generation, .. }
            | Self::Selection { generation, .. }
            | Self::Failed { generation, .. } => *generation,
        }
    }
}
