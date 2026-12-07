//! Per-tab lifecycle + error surface + refresh entry points.

use std::sync::Arc;

use platitude_core::doors::Door;
use platitude_core::remote::{PushForce, PushSpec, RemoteBranch, RemoteTag, TrackedBranch};
use platitude_core::session::{
    ElsewhereWrite, FarTagWrite, HistoryWrite, NameWrite, RemoteWrite, StashWrite, TreeWrite, Write,
};
use platitude_core::{OperationKind, ReportKind};
use qtbridge::{QmlObject, qobject};

use crate::encode::{Optional, bridge_id};
use crate::hub::{Feed, Gate, Hub, TabMsg};
use crate::ops::{Shown, rows_taken};
use crate::urlpath::picker_folder_url;

use super::qml_register;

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
mod qobject;
mod records;
mod restand;
mod state;
#[cfg(test)]
mod tests;
mod write_watch;

pub use records::{RemoteBranchAsked, Reported};
use write_watch::WriteWatch;

/// Failed fetches in a row before the timer is stopped — more than one,
/// so a brief offline blip does not stop it. Stopped at all so a machine
/// whose network does not come back stops reaching out every interval;
/// only the fetch button's `Resume` starts it again.
const FETCH_FAILURES_BEFORE_STOP: i32 = 3;

pub struct RepoTab {
    tab_id: i32,
    state: String,
    title: String,
    repo_path: String,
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
    last_error: String,
    /// The word the header line is written from where `last_error` is a
    /// remote that could not be reached (`Words.unreachedWhy`); empty where
    /// the line is git's own first line.
    last_error_why: String,
    /// Whether `last_error` is fetch news — only that line is taken down
    /// by a later fetch that lands.
    last_error_from_fetch: bool,
    tags_shown: bool,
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
    /// delete is asked, unlike the write group: the card reads it as an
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
    /// Author identity; `identityReady` false means git cannot commit yet
    /// and the UI should ask for a name and address.
    author_name: String,
    author_email: String,
    /// The same identity as `.mailmap` spells it — how the graph will show
    /// what it commits, and the spelling its face is drawn from and told
    /// apart from another's by (`encode::two_people`). Read behind the
    /// identity and again wherever HEAD moves (`TabMsg::AuthorShown`); as
    /// configured until the first lands.
    author_shown_name: String,
    author_shown_email: String,
    identity_ready: bool,
    /// Whether that read has landed at all. `identity_ready` starts true so
    /// the band stays quiet while it is out; a commit waits for this one.
    identity_read: bool,
    /// Whether the last of those reads failed — an answer as well: the
    /// commit button says so instead of waiting (`TabMsg::AuthorUnread`).
    identity_unread: bool,
    /// The identity's face, from its shown spelling: its identicon, and the
    /// picture assigned to its address if any (デザイン規約 §アバターを与え
    /// る). Properties because the commit editor's badge is a binding.
    author_avatar: i32,
    author_avatar_url: String,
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
    /// (`watchAmend`), and whether that is someone other than the identity
    /// git would record now — the one case where taking over authorship on an
    /// amend is worth offering.
    head_author_name: String,
    head_author_email: String,
    head_author_differs: bool,
    /// The same author as `.mailmap` spells them, and their face from that
    /// spelling, as `author_avatar` is the identity's — the face the graph
    /// draws on HEAD, which an amend keeping the author keeps. Whether that
    /// is another person than the identity as faces go
    /// (`encode::two_people`): where it is, the commit button stacks the two.
    head_shown_author_name: String,
    head_shown_author_email: String,
    head_author_avatar: i32,
    head_author_avatar_url: String,
    head_author_another: bool,
    /// Whether an amend pressed now would leave HEAD changing nothing —
    /// asked while an amend is in view (`watchAmend`), refused by the commit
    /// button and the details pane's save.
    amend_empties: bool,
    /// Whether an amend is in view — the page's word, kept to say again to
    /// the session of a worktree the tab is stood in next.
    amend_watched: bool,
    /// The most recently finished write: git's message (empty on success)
    /// and a counter QML compares to spot a new one — the bridge carries
    /// only parameterless signals. Raw; what an answer means is the group
    /// below. Only a harness verb reads it: the push flow takes git's words
    /// off its own answer (`writeAnswerError`); everything else QML reads is
    /// classified, and the page's `absorbWriteResult` keeps only the UI's
    /// sequencing.
    last_write_error: String,
    /// git stopped part-way through the write in flight. Raised by the
    /// message before that write's answer, which takes it as its own
    /// (`WriteAnswer::stopped`).
    last_write_stopped: bool,
    /// Every write answer this tab heard — the timer's and an opening's
    /// fetches as well as its own — so no run waits on it: one landing
    /// between a press and git taking the write, with `busy_count` at 0,
    /// passes for it and the picture is of the page before the write
    /// (`write_watch` matches by id). Kept to number the answers
    /// (`WriteAnswer::seq`) for a reader holding no id.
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
    /// The last answer of this notify that no press named, classified
    /// (`drain::fold_into_group`); each such answer rewrites the whole
    /// group. An answer that went to an owner is left out (`ops::Answers`) —
    /// a copy here would have the page act on it twice. Emptied at the top
    /// of every drain.
    ///
    /// git would not do it, or could not reach the far side to;
    /// `last_write_error` holds its words.
    write_refused: bool,
    /// The shown diff is to be read again: a landed stage / unstage /
    /// discard / commit / stash moved it, and a refused stage / unstage /
    /// discard may have been refused because the rows on screen drifted.
    /// Removing untracked files alone answers as op `discard` too (there
    /// is no `clean` op), so it reads the open diff once more and settles
    /// the same: a widening on purpose.
    write_stale_diff: bool,
    /// HEAD moved (a checkout or a reset landed), so the worktree
    /// under an open diff was rewritten.
    write_moved_head: bool,
    /// A reword landed: the saved message is on its commit.
    write_reworded: bool,
    /// The answer the group describes, in `write_answers`; none at rest.
    /// Which write it was and its id are read off it (`writeOp` /
    /// `writeId`) — a failed fetch has said so already (count, header
    /// line, panel), so the page tells it from other news
    /// (`RepoPage.tellFailure`).
    write_at: Option<usize>,
    /// The write answers this notify carried, oldest first; the group
    /// above says only what the last was.
    ///
    /// One drain empties the whole queue and notifies once
    /// (`drain::absorb`), so a run's answer and the fetch behind it reach
    /// QML as one `changed`: read off the group, the run's answer and its
    /// stop are lost to the fetch. What waits for one answer looks here.
    /// The report is the answer's own (`writeAnswerReport`): two refusals
    /// in one drain would leave the group only the later.
    /// A press's own answer is found by its id on the tab (`ops::Answers`),
    /// never by QML. The bridge gets one slot per field, added with its
    /// `TabMsg` once something reads it.
    ///
    /// Emptied at the top of every drain, or a notify raised elsewhere
    /// would have the list read a second time (the `seq` turns away an
    /// answer already counted).
    write_answers: Vec<WriteAnswer>,
    /// Where in `write_answers` this notify's refusals of a session the tab
    /// has left stand, none of them a press's here
    /// (`drain::left_answered`). Emptied with it.
    left_refusals: Vec<usize>,
    /// This notify carried a refused move (`OperationKind::Checkout`):
    /// nothing it sent is on its way to the screen (`RepoPage.moveLanding`).
    /// Put down with it.
    move_refused: bool,
    /// The branch a press made off a remote branch that this notify says
    /// git set to track nothing (`TabMsg::NotTracking`). Put down with it.
    not_tracked: Option<crate::encode::NotTracked>,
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
    /// pushes and the ref rows', the plain deletes, the worktree a menu
    /// asked to make and the folder a name box renamed — owned: in the
    /// group, a fetch in the same drain would take a refusal over
    /// (`drain::fold_into_group`) —; and the presses that only wait on
    /// their answer while the group says it: the name boxes' renames, a
    /// plan's run, a pop, a restore, the diff's parts (`pressesOut`,
    /// `renameAnswers`, `poppedLabel`).
    answers: crate::ops::Answers,
    /// What each open menu stands under (`standMenu`, `ops::MenuStands`).
    menu_stands: crate::ops::MenuStands,
    /// That write did not happen, and something outside this application
    /// said so — a protected branch, a rule, a hook, a stale picture of
    /// the remote (デザイン規約 §答えの要らない報せ).
    ///
    /// The last answer's ([`Reported`]); none where it brought none.
    write_report: Option<Reported>,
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
    /// A landed move that wrote over commits written to the branch from
    /// outside after it was shown, and how many (`TabMsg::MoveRanOver`), told
    /// on each rise of the seq.
    move_over_local: String,
    move_over_count: i32,
    move_over_seq: i32,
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
    /// A fetch is among `unshown` — pressed, the interval's or an
    /// opening's — and a push is (every write that answers as one: a
    /// branch's, a tag's, a `push --delete`). The toolbar's two rings turn
    /// on these: past git's answer, until what the fetch or the push left
    /// has reached the models (デザイン規約 §進行中・回数押しの定数) — the
    /// push's only for the ones its door waits for (`push_turns`): a ring
    /// takes no press, and a delete of another remote branch or a tag's
    /// push leaves the push to be pressed.
    fetching: bool,
    pushing: bool,
    /// How many automatic fetches have answered since the tab stood
    /// here, clean or not: the answer's edge, kept — the answer itself
    /// rides one notify (`write_answers`), and `fetching` stays up past it.
    auto_fetch_seq: i32,
    /// Fetches that came back with something to say, in a row, whoever
    /// asked for them. Any fetch that comes back clean puts it to zero.
    fetch_failures: i32,
    /// The run has already had the command log raised over it. Held apart
    /// from the count, so a failure that may not speak — the fetch an
    /// opening fires — counts without using the run's one telling up.
    fetch_log_raised: bool,
    /// The timer was stopped because of those. Only the button that
    /// says so starts it again — an automatic resume would happen
    /// behind the reader's back.
    auto_fetch_suspended: bool,
    feed: Option<Arc<Feed<TabMsg>>>,
    /// For the calls the tab posts itself (`drain::settle_heard`). Its
    /// own: the feed keeps the wake it was attached with.
    self_handle: Option<qtbridge::QThreadHandle<RepoTab>>,
}

/// One write's answer as it arrived, for the readers that wait on a
/// particular one (`RepoTab::write_answers`), its meanings named on this
/// side of the bridge as `settle_write` names them for the group — a
/// press's own found by its id on the tab (`ops::Answers`). `seq` is where
/// `write_seq` counted it, so a run holding no id tells its answer from one counted
/// before it pressed; `head_seq` is the first report of HEAD after the
/// write (`TabMsg::WriteState::head_seq`), which a tip landing arms on;
/// `reads_from` is the same fence for the listings.
struct WriteAnswer {
    seq: i32,
    /// The write's id — what the command log's rows of it carry
    /// (`CommandsModel.noteReported`).
    id: u64,
    /// Which write — the type itself; the word QML reads is made at the
    /// slot (`writeAnswerOp`).
    kind: OperationKind,
    stopped: bool,
    failed: bool,
    /// git's own words where it was refused, empty where it landed — per
    /// answer, unlike `last_write_error`.
    error: String,
    at_tip: bool,
    head_seq: u64,
    reads_from: u64,
    /// Who refused it — the far side, a hook, this end — per answer, since
    /// a drain can bring several. None where git's plain refusal is the
    /// command log's news (デザイン規約 §答えの要らない報せ).
    report: Option<Reported>,
}

/// How many settled writes' ids the tab keeps for the log's receipts to be
/// asked after: a run asks after its own writes, and others' — an unasked
/// fetch — may settle between.
const KEEP_SETTLED: usize = 8;
