//! Per-tab lifecycle + error surface + refresh entry points.

use std::sync::Arc;

use platitude_core::doors::Door;
use platitude_core::remote::{PushForce, PushSpec, RemoteBranch, RemoteTag, TrackedBranch};
use platitude_core::session::{
    ElsewhereWrite, FarTagWrite, HistoryWrite, NameWrite, RemoteWrite, StashWrite, TreeWrite, Write,
};
use platitude_core::{Oid, OperationKind, ReportKind};
use qtbridge::{QmlObject, qobject};

use crate::encode::{Optional, bridge_id};
use crate::hub::{Feed, Gate, Hub, TabMsg};
use crate::ops::{Shown, rows_taken};
use crate::urlpath::picker_folder_url;

use super::qml_register;

mod answer;
mod drain;
mod holds;
mod ops_branch;
mod ops_config;
mod ops_conflict;
mod ops_delete;
mod ops_remote;
mod ops_rename;
mod ops_stage;
mod ops_stash;
mod person;
mod qobject;
mod records;
mod restand;
mod state;
#[cfg(test)]
mod tests;
mod write_watch;

use answer::{
    Answer, AnswerMeaning, CommitAnswer, PushAnswer, RenameAnswer, WorktreeAddAnswer,
    WorktreeMoveAnswer, WriteAnswer,
};
use person::Person;
pub use records::{RemoteBranchAsked, Reported, StashNews};
use write_watch::WriteWatch;

/// Failed fetches in a row before the timer is stopped — more than one,
/// so a brief offline blip does not stop it; one that no retry mends stops
/// it alone (`RepoTab::fetch_settled`). Stopped at all so a machine
/// whose network does not come back stops reaching out every interval;
/// only the fetch button's `Resume` starts it again.
const FETCH_FAILURES_BEFORE_STOP: i32 = 3;

pub struct RepoTab {
    tab_id: i32,
    state: String,
    title: String,
    repo_path: String,
    /// The repository keeps its refs as files, so the name boxes ask the
    /// system's rules too (`name_fault`). True until it opens: a box is
    /// open only on an open tab.
    refs_as_files: bool,
    /// Git for Windows' whole-path limit as the last name box read it
    /// (`read_name_rules`); `None` before one has, or where it is lifted.
    path_limit: Option<platitude_core::ref_files::PathLimit>,
    /// Moves when `refs_as_files` or `path_limit` lands: a binding reads it
    /// to follow `name_fault`, a slot it cannot follow.
    name_rules_seq: i32,
    /// Where the picker opens, as a URL: the folder holding the
    /// repository's own worktree (`Hub::home_worktree`), not a linked
    /// worktree's — repositories sit side by side (user decision — ask
    /// before changing).
    picker_folder_url: String,
    /// Why the repository would not open, in git's words. Read only on
    /// the `other` kind — the heading names the other two.
    error: String,
    /// Which of the three the failure was (`plain` / `bare` / `other`),
    /// the same word the picker's dialog branches on.
    error_kind: String,
    /// The folder that would not open, for the line under the heading.
    error_path: String,
    /// The writes started that git has not answered (`unshown`, as the sink
    /// noted the answers, `ops::Finished`) — a fetch nobody pressed
    /// aside —, and the stand (`standing`). A copy for the binding, read
    /// again with `unshown` (`drain::read_unshown`).
    busy_count: i32,
    busy_op: String,
    /// The writes this tab saw settle last, oldest first — whoever asked
    /// for them. Their commands reach the command log on a feed of its own
    /// (`hub::Feeds`), and the log's receipt is asked after by these ids
    /// (`settled_writes`, `CommandsModel.recorded`).
    settled: std::collections::VecDeque<u64>,
    /// The writes out of this tab, each with the order it was asked in and
    /// what it may change: what the menus and the doors hold back on. The
    /// hub's list, taken as the tab attaches (`hub::outs_of`) — every
    /// model's press puts its write on it (`hub::ask`); the tab settles them
    /// (`reach`).
    outs: std::rc::Rc<std::cell::RefCell<crate::ops::Outs>>,
    /// `settling` as `settling_changed` last told it (`read_holds`).
    settling_told: bool,
    /// The list's revision as `settling_changed` last told it
    /// (`writesOutRevision`).
    writes_out_revision: i32,
    /// A write out may move the tree or HEAD, or the tab is `standing`: a
    /// menu raised now stands on the tree as it was asked (`hold_tree`) —
    /// the poll reads straight through a replay.
    tree_writes_out: bool,
    /// Counts the writes that may have moved the tree as each settles
    /// (`out_settled`): with another still out, the menus stand on what
    /// it left (`hold_tree`).
    tree_writes_settled: i32,
    /// The worktree a menu raised now stands its rows on, while a write out
    /// may move the tree or HEAD or the doors are held (`hold_tree`); none
    /// while neither — the menus read the worktree.
    tree_at_ask: Option<crate::encode::TreeReading>,
    /// Moves with each reading taken into it, and with its going
    /// (`treeAtAskRevision`).
    tree_at_ask_revision: i32,
    /// `tree_writes_settled` as `hold_tree` last read it.
    tree_settled_seen: i32,
    /// The tab moved to another worktree, and the new session has not said
    /// where it is yet or the worktree has not drawn where HEAD is: the
    /// page's copy of the hub's stand (`hub::Stand`, the one record), raised
    /// as the page forgets the worktree it leaves (`forget_the_worktree`)
    /// and read again off the hub at each word that can end it
    /// (`read_stand`).
    ///
    /// While it lasts every door waits (`door_waits_on`), as a press of any
    /// model is turned away (`hub::ask`): a write asked in the gap would
    /// reach a session with no repository open and be refused
    /// (`RepoSession::run_write`), and a menu raised in it would stand on
    /// the worktree left or on nothing read (user decision — ask before
    /// changing: a worktree move may take a moment, the screen may not be
    /// wrong).
    standing: bool,
    /// Whether the write in flight replays history a commit at a time
    /// (`OperationKind::replays_history`); the page holds its write doors
    /// down off this alone.
    replaying: bool,
    /// Merge tool names the settings field can offer; empty is a working
    /// state (the field takes a typed name).
    merge_tools: Vec<String>,
    /// A candidate read is out. Asking git what is installed takes
    /// seconds, so the field says so while it runs.
    merge_tools_loading: bool,
    /// Configured remote names as one property, for the publish question
    /// and the remotes' rows to bind to.
    remote_names: Vec<String>,
    /// Whose each remote row is, off the same read: what a write pressed on
    /// a remote branch reads its remote and branch by (`RepoTab::tracked`).
    /// The boxes and links read the section snapshot's own
    /// (`NavSectionModel`'s `far_side_of`).
    owners: platitude_core::remote::Owners,
    /// The name the last answer to `checkRemoteBranch` was about; none
    /// while a read is out. Readers check it — the box may have moved on.
    remote_branch_asked: Optional<RemoteBranchAsked>,
    /// Moves with every answer and every question, so a binding on it
    /// re-reads `remoteBranchAsked()`.
    remote_branch_revision: i32,
    /// What a push under that name would meet over there, as the wire
    /// name of `platitude_core::remote::RemoteBranchState` — one string,
    /// since the five are exclusive.
    remote_branch_state: String,
    /// The commit that remote advertised for the name, hex — what an
    /// overwrite leases against, being the one the question showed.
    remote_branch_tip: String,
    /// How many commits that tip has that this branch does not: what an
    /// overwrite would take off it.
    remote_branch_theirs: i32,
    /// Last answer to `checkBranchDelete`: the branch asked about, and
    /// whether it is merged into what `branch --delete` measures against
    /// (its upstream, else HEAD). The menu checks the echo — it may be
    /// open over another row by now.
    ///
    /// `"yes"` / `"no"` / `"unknown"` as the rows give it
    /// (`GraphModel::branch_delete_merged`), empty until one lands. Only
    /// `"no"` dresses the row: unknown draws like merged and git answers
    /// the press.
    branch_delete_asked: String,
    branch_delete_merged: String,
    /// How git answered the plain `branch --delete` a menu stayed up for —
    /// the one press whose menu does, so a refusal lands on the row that
    /// asked (`BranchDeleteRow`'s plain delete, `onHeld`); `-D` and `Delete
    /// both` stand for nothing: the branch whose plain delete it took, and
    /// the one it turned down (`ops::Answers::delete_landed`, copied here
    /// where it moves). The BRANCH card reads its own name here, and
    /// the delete row closes the menu or turns into `-D` on it
    /// (`RefBranchMenu` / `BranchDeleteRow`). Kept until the next plain
    /// delete is asked, unlike a notify's answers: the card reads it as an
    /// edge and may not have been drawn yet.
    branch_delete_landed: String,
    branch_delete_refused: String,
    /// The rows the deletes out are standing in for, every delete's names
    /// in each list, which the sidebar and the graph draw without
    /// (デザイン規約 §消す操作は先に画面から消す).
    ///
    /// A copy: `ops::StandIn` decides, held by the hub per tab so a write
    /// outlives the page; kept here so a binding reads it outside the hub's
    /// borrow (`ops_delete`).
    gone: crate::ops::Rows,
    /// Moves whenever `gone` does: the page hands the lists and the graph
    /// their names on it (`RepoPage.syncGone`) — the lists themselves are
    /// arrays, which a binding reads anew on every notify.
    gone_seq: i32,
    /// Moves whenever the file rows a stage or unstage moved ahead of git
    /// move, or what they hold back does (`ops::StageAhead`, held by the hub
    /// per tab): the page has the lists and the counts draw again on it
    /// (`RepoPage.restage`).
    staging_seq: i32,
    /// A whole bucket's stage or unstage press is still waiting for git's
    /// answer (`Stage all` / `Unstage all` wait on that), and the paths the
    /// others still out name, whose rows' marks wait. Copies of the hub's, for
    /// bindings: a property is read where a slot would be asked once per row.
    staging_all_out: bool,
    staging_moving: Vec<String>,
    /// A copy of `StageAhead::index_unseen`: a press that writes the index
    /// (a stage or unstage of files or of a part, a discard of a staged
    /// row) stands that the screen has not caught up with, and no failed
    /// status read has let it off the wait — Commit waits, and says why.
    staging_unseen: bool,
    /// A copy of `StageAhead::unseen`, the same for any press — a discard of
    /// the disk alone too — read for the follow of the open diff
    /// (`read_writes_out`).
    staging_rows_unseen: bool,
    /// A copy of `StageAhead::ahead_unseen`: anything on screen — a row, a
    /// part of the open diff — is still a press's word. What automation
    /// waits on before it takes a picture (`PageSettled`'s `staging`).
    ahead_unseen: bool,
    /// A write is out that the open diff's drawing does not have in it —
    /// anything but a part pressed on the bytes it draws
    /// (`StageAhead::part_on_drawn`): the diff's marks wait on it, as a
    /// press on rows that write moves would be refused. Its own parts leave
    /// them pressable, so hunk after hunk joins one burst.
    diff_writes_out: bool,
    /// Whether the Commit button waits: on a write out whose answer is not
    /// the page's yet (`ops::Outs::unanswered`) and whose footprint meets
    /// what a commit takes (`hub::Gate::Commit` — one queued would be
    /// committed with its work in it, which no row on screen showed), on a
    /// press that writes the index the screen has not caught
    /// up with (`staging_unseen` — until then the rows are the press's
    /// word, not git's, landed or not; the one press let off sooner is
    /// `StageAhead::index_unseen`'s to say), and on a tab still standing in
    /// another worktree.
    commit_waits: bool,
    /// The commit the standing `checkSignature` is about — the question,
    /// where `signature_oid` and its three are the answer.
    ///
    /// Two quick selections leave two reads racing; the stale one landing
    /// would take the one seat and the pane's own answer would never show.
    /// Dropped here: an answer is the selection's that asked for it, and
    /// coming back to a row asks again — one gpg / ssh-keygen run, which
    /// the details never wait for; the mark starts absent, so it lands
    /// late without a flicker.
    /// Let through, the picture left is "no answer yet", which reads as
    /// unsigned, and nothing asks again, so it stays. Core drops the same
    /// question first (`session::latest::Latest` cancels the read before:
    /// signature, remote branch, an out-of-window HEAD's published), so
    /// this match is the second wall.
    ///
    /// A plain member: QML matches the answer against its own selection
    /// (`RepoPage.signatureIsForSelection`). That match is no wall — it
    /// sees a mismatch but cannot bring a dropped answer back.
    ///
    /// One seat, one asker: a seat read straight off drops stale answers
    /// here; where several ask, each holds its own answer instead (HEAD's
    /// published on the record with its oid, `WorktreeModel.headPublished`;
    /// a plan's count on the plan, `pushedCount`).
    signature_wanted: String,
    /// Who git records a commit with (`identity::AuthorConfig::recorded`,
    /// `git var`'s answer — `author.*`, `committer.*`, `EMAIL` and the rest
    /// stand before `user.*`, which the settings' boxes edit): the author of
    /// a commit of one's own, whom `--reset-author` puts on HEAD and whose
    /// face the commit button wears for it, and the committer every commit
    /// names — what an amend keeping HEAD's author and the end of a pick
    /// record of the identity, whose face stands for it there.
    author: Person,
    committer: Person,
    /// Which of a commit's two people git can record, as the last read
    /// that landed answered — `Recordable::UNKNOWN` before it, so nothing
    /// greys while it is out (`identity_missing` and the rest read the
    /// three fields together).
    recordable: platitude_core::identity::Recordable,
    /// Whether that read has landed at all; a commit waits for this one.
    identity_read: bool,
    /// Whether the last of those reads failed — an answer as well: the
    /// commit button says so instead of waiting (`TabMsg::AuthorUnread`).
    identity_unread: bool,
    /// `merge.ff` and the branches' `mergeOptions`, off the same read
    /// (`commitsHere`).
    merge_ff: platitude_core::identity::MergeFf,
    /// Whether new commits here get signed, and with what kind of key.
    signs_commits: bool,
    signing_format: String,
    /// Last answer to `checkSignature`: the commit asked about, what to
    /// show for it ("" = unsigned), git's `%G?` letter and the signer.
    signature_oid: String,
    signature_kind: String,
    signature_code: String,
    signature_signer: String,
    /// Paths gathered one call at a time for the next multi-file write: a
    /// git path may hold any byte but NUL, so no separator can pack a list
    /// into one string. Emptied by whichever write consumes it, so a set
    /// an abandoned question left cannot be spent later.
    pending_paths: Vec<String>,
    /// What the file menu's discard row would take, worked out as the menu
    /// opens (`planDiscard`): how many rows (conflicted ones uncounted),
    /// and the bucket when exactly one, which picks the row's tag
    /// (デザイン規約 §その他の操作).
    discard_count: i32,
    discard_only: String,
    /// The fetch URLs of `remote_names`, in the same order (what the form
    /// that corrects one opens with).
    remote_urls: Vec<String>,
    /// Derived from `remote_names` on arrival, for bindings.
    remote_count: i32,
    default_remote: String,
    /// The remote `remote.pushDefault` names, empty where it is unset or
    /// names no remote listed here (git would take such a name for a URL),
    /// and whether the key is this repository's own to clear — for the
    /// sidebar's badge and the dialog's box; `default_remote` is the
    /// resolved destination (falls back to `origin`).
    push_default: String,
    push_default_local: bool,
    /// The remote both keys `Mark as origin` writes name
    /// (`remote.pushDefault` and `checkout.defaultRemote`), empty where
    /// they part or neither is set — a remote only one names still has
    /// the mark to finish.
    marked_origin: String,
    /// HEAD's message split into the editor's two fields, filled on
    /// request so an amend starts from it.
    head_subject: String,
    head_body: String,
    /// Bumped each time that message arrives, so an editor waiting for one
    /// can tell "not loaded yet" from "loaded, and it is empty".
    head_message_seq: i32,
    /// Who HEAD is attributed to, read while an amend is in view
    /// (`watchAmend`) — as recorded, and as `.mailmap` spells them with the
    /// face the graph draws on HEAD, which an amend keeping the author keeps.
    head_author: Person,
    /// Whether `--reset-author` would put another author on HEAD than it
    /// has: the author git records now is someone else — the one case where
    /// taking over authorship on an amend is worth offering.
    head_author_differs: bool,
    /// Whether HEAD's author is another person than the committer an amend
    /// keeping them records, as faces go (`encode::two_people`): where it
    /// is, the commit button stacks the two.
    head_author_another: bool,
    /// Whether an amend pressed now would leave HEAD changing nothing —
    /// asked while an amend is in view (`watchAmend`), refused by the commit
    /// button and the details pane's save.
    amend_empties: bool,
    /// Whether an amend is in view — the page's word, kept to say again to
    /// the session of a worktree the tab is stood in next.
    amend_watched: bool,
    /// git stopped part-way through the write in flight. Raised by the
    /// message before that write's answer, which takes it as its own
    /// (`WriteAnswer::stopped`).
    last_write_stopped: bool,
    /// The write in flight landed on a branch the worktree is not on
    /// (`TabMsg::WriteAside`): its answer has no tip here to go to
    /// (`WriteAnswer::at_tip`). Raised and lowered as `last_write_stopped`
    /// is.
    last_write_aside: bool,
    /// The write in flight landed, and something behind the landing failed
    /// (`TabMsg::WriteFailedBehind`), for its answer
    /// (`WriteAnswer::failed_behind`). Raised and lowered as
    /// `last_write_stopped` is.
    last_write_failed_behind: bool,
    /// What the write in flight made of the commits it laid again
    /// (`TabMsg::WriteRewrote`), for its answer (`WriteAnswer::rewrote`).
    /// Raised and lowered as `last_write_stopped` is.
    last_write_rewrote: Vec<(Oid, Oid)>,
    /// How many write answers this tab has put on the list
    /// (`write_answers`), its own and a left worktree's alike — a fetch
    /// nobody asked for answers on a count of its own (`auto_fetch_seq`).
    /// Moves once per answer, so the page acts on a notify's answers once
    /// (`RepoPage.absorbWriteResult`); it says that some write answered,
    /// never whose, so no run waits on it (a run's own is its watch's —
    /// `write_watch`).
    write_seq: i32,
    /// Every change to what the discard log lists (`TabMsg::DiscardsChanged`):
    /// a write that left something only the log reaches, a line on Platitude
    /// GG's own record, a restore — and the answer of a write that takes a
    /// name a restore would go under (`drain::names_taken`). The page reads
    /// the open log again on each.
    discard_seq: i32,
    /// The same, less the restores: what took something away, which the
    /// page's seat blinks for. Told by the event alone (an empty
    /// `restored`), never by the write's kind here.
    taken_seq: i32,
    /// Restores that brought something back, and how the last one's work
    /// came back — `"whole"`, `"unstaged"` (its staged half did not go back
    /// staged) or `"stash"` (it would have conflicted, and waits as a stash
    /// entry); the least whole of its parts (`discards::restore`).
    restore_seq: i32,
    restore_how: String,
    /// This tree's paced reads that have ended (`TabMsg::PacedRead`): the
    /// page reads the file on screen again after each.
    paced_seq: i32,
    /// The other worktrees whose paced read ended in this notify, by the path
    /// git printed: the page reads a worktree's pane again when its worktree is
    /// among them. Emptied by every notify.
    paced_worktrees: Vec<String>,
    /// The one write a run is waiting for, by the id its ask was given,
    /// compared by equality alone (`write_watch`).
    write_watch: WriteWatch,
    /// The write answers this notify carried, oldest first, each with the
    /// press here it answers.
    ///
    /// One drain empties the whole queue and notifies once
    /// (`drain::absorb`), so a run's answer and the fetch behind it reach
    /// QML as one `changed`: nothing here stands for the rest. QML asks for
    /// the answers themselves, three ways (`answer`): every refusal it tells
    /// (`refusals`), every answer of this worktree's writes with what its
    /// kind means (`answerMeanings`), and a press's own, found by id when it
    /// came (`ops::Answers`) — a run's by the id its watch holds
    /// (`watchedAnswer`).
    ///
    /// Emptied at the top of every drain, or a notify raised elsewhere
    /// would have the list read a second time.
    write_answers: Vec<WriteAnswer>,
    /// The words of a commit of a session that went, which this notify says
    /// landed, where the page stands in its worktree with them put back in
    /// the boxes (`Hub::commit_landed`). Put down with it.
    spent_draft: Option<crate::hub::Draft>,
    /// The branches presses made off remote branches that this notify says
    /// git set to track nothing (`TabMsg::NotTracking`). Put down with it.
    not_tracked: Vec<crate::encode::NotTracked>,
    /// A merge or a rebase of a ref's row that this notify says landed
    /// with the ref off the row's commit (`TabMsg::RowRefMoved`). Put down
    /// with it.
    rows_moved: Vec<crate::encode::RowMoved>,
    /// What a stash entry's apply or pop that this notify says landed has to
    /// tell (`TabMsg::StashTold`). Put down with it.
    stash_told: Vec<StashNews>,
    /// The landed moves that wrote over commits written to the branch from
    /// outside after it was shown (`TabMsg::MoveRanOver`). Put down with it.
    moves_over: Vec<crate::encode::MoveOver>,
    /// The reads that failed and are to be told (`TabMsg::ReadFailed`). Put
    /// down with it.
    reads_failed: Vec<crate::encode::ReadFailure>,
    /// Rises with each notify that carries one of the five above: the page
    /// reads them on the rise alone, as `changed` is told between notifies
    /// too, and a notice the reader put down would come down again. Lists,
    /// every one: a drain can bring two of a kind, and each is a notice of
    /// its own (`NoticeStack`).
    told_seq: i32,
    /// The open diff read again where a write answered, waiting for the
    /// status that write publishes behind it (`ops::DiffReread`). A slot,
    /// not a property: it has an answer only while a status is being
    /// read, and asking spends it (`takeDiffRead`).
    diff_reread: crate::ops::DiffReread,
    /// The worktree as the page last put it on screen: the report of
    /// HEAD its counts stood beside, and whether they left it empty
    /// (`noteTreeRead`).
    ///
    /// Kept once: `diff_reread` and the tree presses' landings
    /// (`ops::Answers::taken`) are all answered against it, and two copies
    /// could disagree. Written whether or not anything waits — status and
    /// answer are drained apart, and this often arrives first.
    tree_seen: u64,
    tree_emptied: bool,
    /// The presses waiting for their own answer, by the id each write took
    /// (`ops::Answers`): the editor's commit and the stash press, each
    /// waiting for the answer and then the reading that finds the tree
    /// empty (`takeCommitLanding`, `takeStashLanding` — asking spends it,
    /// so a binding would read an answer already gone); the branches'
    /// pushes, the plain deletes, the worktree a menu asked to make, the
    /// folder and the name a name box renamed, a pop — each answered with
    /// what only its press knew, its branch, its row, its folder, its box,
    /// its name —; and a plan's run, a restore and the diff's parts, which
    /// the doors wait on until their answer (`pressesOut`).
    answers: crate::ops::Answers,
    /// What each open menu stands under (`standMenu`, `ops::MenuStands`).
    menu_stands: crate::ops::MenuStands,
    /// A branch move waiting to be asked about — one that would take
    /// commits off the branch, or one landed whose start moved on —, how
    /// many it would take, and the tip and the commit it moves onto that
    /// count was taken between (`MoveSeen`, the answer's), and whether it
    /// asks to follow a start that moved on from where the move landed.
    move_ask_local: String,
    move_ask_start: String,
    move_ask_lost: i32,
    move_ask_tip: String,
    move_ask_onto: String,
    move_ask_follow: bool,
    move_ask_seq: i32,
    /// The writes started whose result has not reached the models, by id
    /// with their kind: from the start — a fetch nobody pressed too
    /// (`TabMsg::AutoFetch`), which counts in nothing else here: the shared
    /// busy and error surface would go off on an offline machine every
    /// interval — until the reads behind the write are in the models
    /// (`drain::settle_drained`, the boundary `settling` falls on). The one
    /// place that says which operation the screen is still waiting to
    /// show; `fetching`, `pushing` and `busy_count` are copies for
    /// bindings.
    unshown: Vec<(u64, OperationKind)>,
    /// A fetch is among `unshown` — pressed, or one nobody asked for
    /// (`TabMsg::AutoFetch`) — and a push is (every write that answers as
    /// one: a branch's, a tag's, a `push --delete`). The toolbar's two
    /// rings turn on these: past git's answer, until what the fetch or the
    /// push left has reached the models (デザイン規約 §進行中・回数押しの
    /// 定数) — the push's only for the ones its door waits for
    /// (`push_turns`): a ring takes no press, and a delete of another
    /// remote branch or a tag's push leaves the push to be pressed.
    fetching: bool,
    pushing: bool,
    /// How many automatic fetches have answered since the tab stood
    /// here, clean or not: their answer's only edge — an automatic fetch
    /// is no write answer (`write_answers`), and `fetching` stays up past
    /// it.
    auto_fetch_seq: i32,
    /// Fetches that came back with something to say, in a row, whoever
    /// asked for them. Any fetch that comes back clean puts it to zero.
    fetch_failures: i32,
    /// The newest of those, as the command log's rows of it carry it
    /// (`CommandsModel.sendTo`): where the button's tip sends the reader.
    /// Read while `fetch_failures` counts one.
    fetch_failed_id: i32,
    /// Rises with each fetch that comes back clean, whoever asked for it:
    /// what takes the notices and the panel of the pressed fetches that
    /// failed before it down (`RepoPage.absorbFetchRecovery`). Not the count
    /// at zero, which a worktree stood in elsewhere and a timer started
    /// again put there with nothing fetched.
    fetch_landed_seq: i32,
    /// The timer was stopped because of those. Only the button that
    /// says so starts it again — an automatic resume would happen
    /// behind the reader's back.
    auto_fetch_suspended: bool,
    feed: Option<Arc<Feed<TabMsg>>>,
    /// For the calls the tab posts itself (`drain::settle_heard`). Its
    /// own: the feed keeps the wake it was attached with.
    self_handle: Option<qtbridge::QThreadHandle<RepoTab>>,
}

/// How many settled writes' ids the tab keeps for the log's receipts to be
/// asked after: a run asks after its own writes, and others' — an unasked
/// fetch — may settle between.
const KEEP_SETTLED: usize = 8;
