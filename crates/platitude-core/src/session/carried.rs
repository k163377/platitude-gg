//! What the other worktrees are carrying: one `status` each, read one
//! worktree at a time.
//!
//! The cost is the reads: a `status -uall` per worktree, the dominant term
//! of a tree's read (ci/baseline/poll-cost-windows-x64.md). Each worktree
//! is read when the page's pace says (`session::pace` — a worktree that
//! weighs more is read less often, and never under this tree's read when
//! it can be helped), on the background handle, which the slots serve
//! after anything somebody waits on and keep out of the click's reserve
//! (`process::Slots`). Which worktrees there are rides this tree's listing.
//!
//! An opening, a reading behind the listing while nothing paces, and the
//! tests read every worktree in one pass instead
//! ([`super::RepoSession::refresh_carried`]), one at a time all the same.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use tokio_util::sync::CancellationToken;

use crate::error::GitError;
use crate::oid::Oid;
use crate::process::{GitExecutor, Meter};
use crate::status::{Kinds, WorktreeStatus};
use crate::worktrees::WorktreeEntry;

use super::StashRead;
use super::asks::Turn;
use super::pace::WorktreesPace;
use super::relay::Redraw;

/// One other worktree's uncommitted work, as a row draws it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Carried {
    /// The row's chip name, as the WORKTREES row shows it: the path's last
    /// segment (`joins::shown_name`), or for the repository's own worktree
    /// the branch it keeps (`Listed::home_branch`).
    pub name: crate::Name,
    /// Where that worktree is, as git printed it — what the row opens, in a
    /// tab of its own (the only place that can stage and commit there).
    pub path: String,
    /// That worktree's HEAD, where the row is drawn; a HEAD the walk never
    /// reached draws nothing.
    pub head: Oid,
    /// The six tallies the row shows — that worktree's, not this window's.
    pub kinds: Kinds,
    /// Whether it is the repository's own worktree (`WorktreeEntry::main`),
    /// which wears the house where the others wear the tree.
    pub main: bool,
}

/// The interval a fixed pace starts at, before anyone sets one.
pub const WORKTREES_INTERVAL_DEFAULT_SECS: u32 = 30;

/// The shortest fixed interval: faster spends the machine on rows nobody
/// reads.
pub const WORKTREES_INTERVAL_MIN_SECS: u32 = 5;

/// The longest — an hour, the way the auto-fetch ceiling is one.
pub const WORKTREES_INTERVAL_MAX_SECS: u32 = 3600;

/// The fixed interval that will run for the one asked, clamped to the
/// range. The one place the range is applied, as with
/// `auto_fetch_minutes`: the settings screen and a hand-written
/// `settings.toml` write the same field.
#[must_use]
pub fn worktrees_interval_secs(asked: u32) -> u32 {
    asked.clamp(WORKTREES_INTERVAL_MIN_SECS, WORKTREES_INTERVAL_MAX_SECS)
}

/// One other worktree as a listing named it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Listed {
    /// What its path is compared on (`joins::same_path_key`).
    pub(super) key: String,
    /// As git printed it.
    pub(super) path: String,
    pub(super) head: Option<Oid>,
    pub(super) main: bool,
    /// The branch the repository's own worktree has out, which names its
    /// row the way its WORKTREES row is named (デザイン規約 §ref の種別).
    /// `None` on every other worktree, and on that one while it is
    /// detached — a rebase or bisect standing there too, as that row has it.
    pub(super) home_branch: Option<String>,
}

/// The worktrees a listing names that can be read: every one but this
/// window's own, a bare entry and a prunable one (its `.git` is gone).
pub(super) fn listed(worktrees: &[WorktreeEntry], here: &Path) -> Vec<Listed> {
    // git prints its own separators and case: compare keys
    // (`joins::same_path_key`).
    let here = crate::session::joins::same_path_key(&here.to_string_lossy());
    worktrees
        .iter()
        .filter(|w| !w.bare && !w.prunable)
        .map(|w| Listed {
            key: crate::session::joins::same_path_key(&w.path),
            path: w.path.clone(),
            head: w
                .head_hex
                .as_deref()
                .and_then(|hex| Oid::from_hex_str(hex.trim()).ok()),
            main: w.main,
            home_branch: w.main.then(|| w.branch.clone()).flatten(),
        })
        .filter(|worktree| worktree.key != here)
        .collect()
}

/// Reads one worktree's status: its row, or `None` where it has nothing to
/// show (or its HEAD is unknown, which draws nothing).
///
/// `pane` is the worktree the read-only pane stands on, if one does: when
/// it is this worktree, the `status` is the pane's file list too, and goes
/// there the moment it is read — before a clean worktree is left out, a
/// worktree gone clean being a list the pane has to hear.
///
/// A folder that is the listed worktree no more ([`status_at`]) has nothing to
/// show either, and nothing to hand.
async fn read_one(
    executor: &GitExecutor,
    common: &Path,
    worktree: &Listed,
    cancel: &CancellationToken,
    pane: Option<&PaneRead>,
) -> Result<Option<Carried>, GitError> {
    let Some(status) = status_at(executor, common, Path::new(&worktree.path), cancel).await? else {
        return Ok(None);
    };
    let dirty = status.is_dirty();
    // Counted once per path, because the pane the row leads to lists
    // paths (`Kinds::folded`).
    let kinds = Kinds::folded(&status);
    if let Some(pane) = pane.filter(|pane| pane.key == worktree.key) {
        (pane.hand)(status);
    }
    let Some(head) = worktree.head else {
        return Ok(None);
    };
    if !dirty {
        return Ok(None);
    }
    Ok(Some(Carried {
        name: row_name(worktree),
        path: worktree.path.clone(),
        head,
        kinds,
        main: worktree.main,
    }))
}

/// The `status` of the worktree listed at `path`, of the repository whose
/// common directory is `common`; `None` where its folder is that worktree no
/// more and git would answer for another repository from it
/// ([`crate::repo::is_worktree_of`]).
///
/// Safe to aim at somebody else's tree only because every invocation
/// carries `--no-optional-locks` / `GIT_OPTIONAL_LOCKS=0`
/// (`process::executor`): without them `status` writes that tree's index,
/// and its owner's `git add` fails on `index.lock`.
async fn status_at(
    executor: &GitExecutor,
    common: &Path,
    path: &Path,
    cancel: &CancellationToken,
) -> Result<Option<WorktreeStatus>, GitError> {
    if crate::repo::is_worktree_of(common, path).await == Some(false) {
        return Ok(None);
    }
    crate::status::load(executor, path, cancel).await.map(Some)
}

/// What a worktree's row is called ([`Carried::name`]): the branch the
/// repository's own has out, the folder otherwise.
fn row_name(worktree: &Listed) -> crate::Name {
    worktree.home_branch.as_deref().map_or_else(
        || crate::session::joins::shown_name(&worktree.path),
        crate::Name::from,
    )
}

/// The pane's worktree as a read of the worktrees meets it ([`read_one`]):
/// which worktree, and where its `status` goes.
#[derive(Clone)]
pub(super) struct PaneRead {
    /// `joins::same_path_key` of the worktree.
    key: String,
    hand: Arc<dyn Fn(WorktreeStatus) + Send + Sync>,
}

/// Which other worktree the read-only pane stands on, and which reading of
/// it the pane was last handed — what the reads of the worktrees and the
/// pane's own reads both answer to.
///
/// Every read of the worktree takes a number when it is asked, and only one
/// numbered above the reading handed last is handed: a worktree's read
/// waits behind the background queue, and landing after a read the pane
/// asked later it would put the older list back. Stepping onto a worktree
/// counts as a reading of it, so nothing asked before the step is handed —
/// a read asked before the pane stepped off a worktree and back included.
///
/// The key is `same_path_key` of the path git printed, so a test stands the
/// pane on the path `git worktree list` spells: a temp path spelled by hand
/// is an 8.3 short name on Windows and never matches. Net:
/// `tests::the_pane_takes_only_the_newest_reading_of_the_worktree_it_stands_on`
/// and `session_integration::carried`.
#[derive(Default)]
pub(super) struct Pane(std::sync::Mutex<PaneState>);

#[derive(Default)]
struct PaneState {
    asks: u64,
    standing: Option<Standing>,
}

struct Standing {
    key: String,
    path: String,
    name: String,
    /// The number of the reading handed last — before the first, the one
    /// below the read the pane stepped on with.
    handed: u64,
}

impl Pane {
    /// Stands the pane on the worktree at `path` (shown as `name`), answering
    /// its key and the number of the read asked with it. Another worktree
    /// starts at this read: what was asked of it before is not handed.
    fn stand(&self, path: &str, name: &str) -> (String, u64) {
        let key = crate::session::joins::same_path_key(path);
        let mut state = super::relock(&self.0);
        state.asks += 1;
        let number = state.asks;
        match &mut state.standing {
            Some(standing) if standing.key == key => {
                standing.path = path.to_string();
                standing.name = name.to_string();
            }
            standing => {
                *standing = Some(Standing {
                    key: key.clone(),
                    path: path.to_string(),
                    name: name.to_string(),
                    handed: number - 1,
                });
            }
        }
        (key, number)
    }

    /// The worktree the pane stands on and a number for a worktree read's
    /// reading of it; `None` while it stands on none.
    fn ask(&self) -> Option<(String, u64)> {
        let mut state = super::relock(&self.0);
        state.asks += 1;
        let number = state.asks;
        state
            .standing
            .as_ref()
            .map(|standing| (standing.key.clone(), number))
    }

    /// Takes a reading of the worktree `key` asked as `number` for the pane,
    /// answering the path and name it is shown under — `None` where the
    /// pane stands elsewhere now, or holds a reading asked later.
    fn take(&self, key: &str, number: u64) -> Option<(String, String)> {
        let mut state = super::relock(&self.0);
        let standing = state.standing.as_mut().filter(|s| s.key == key)?;
        if number <= standing.handed {
            return None;
        }
        standing.handed = number;
        Some((standing.path.clone(), standing.name.clone()))
    }

    /// The key of the worktree the pane stands on, if any.
    pub(super) fn standing(&self) -> Option<String> {
        super::relock(&self.0)
            .standing
            .as_ref()
            .map(|standing| standing.key.clone())
    }

    /// The pane is about this window's own tree again.
    fn leave(&self) {
        super::relock(&self.0).standing = None;
    }
}

/// Whether the other worktrees are read, which there are, what their reads
/// left and the read in flight — under one lock, so a read begun before
/// the worktrees were turned off cannot land after it. With a flag beside
/// the rows, that read put its row back up with the reading stopped, and
/// nothing took it down.
///
/// The rows are of worktrees the last listing names, and of no other: a
/// listing takes the others' away ([`Self::list`]), and a read begun before
/// a listing dropped its worktree lands nothing ([`Self::land_one`]) — put
/// back up, its row would stand until the next listing.
#[derive(Default)]
pub(super) struct OtherWorktrees {
    state: std::sync::Mutex<WorktreesState>,
}

struct WorktreesState {
    /// The settings' switch (`settings::WorktreesReading::Off` is off).
    read: bool,
    /// How many times the worktrees have been turned off; a read lands only
    /// on the number it began with.
    turned: u64,
    /// The worktrees the last listing named, in its order.
    listed: Arc<Vec<Listed>>,
    /// In the listing's order.
    rows: Arc<Vec<Carried>>,
    /// The read in flight, cancelled when the worktrees are turned off (a
    /// read still waiting for a slot then spawns nothing).
    pass: Option<CancellationToken>,
}

impl Default for WorktreesState {
    fn default() -> Self {
        Self {
            read: true,
            turned: 0,
            listed: Arc::new(Vec::new()),
            rows: Arc::new(Vec::new()),
            pass: None,
        }
    }
}

/// What a read begins with: the count it lands on, and the token that
/// stops it.
pub(super) struct PassTicket {
    turned: u64,
    cancel: CancellationToken,
}

/// What a landing came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Landing {
    /// The row is as the read found it, and that moved it.
    Moved,
    /// The row is as the read found it, which is as it was.
    Same,
    /// Nothing was written: the worktrees were turned off since the read
    /// began.
    Refused,
    /// Nothing was written: the listing dropped the worktree since the read
    /// began, and took its row with it (`OtherWorktrees::list`).
    Unlisted,
}

impl OtherWorktrees {
    /// Begins a read, or none while the worktrees are off. The token is a
    /// child of `parent`, so the session's close ends it.
    pub(super) fn begin(&self, parent: &CancellationToken) -> Option<PassTicket> {
        let mut state = super::relock(&self.state);
        if !state.read {
            return None;
        }
        let cancel = parent.child_token();
        state.pass = Some(cancel.clone());
        Some(PassTicket {
            turned: state.turned,
            cancel,
        })
    }

    /// Puts one worktree's row as its read found it — up, replaced, or down
    /// where it has nothing to show; nothing where the listing has dropped
    /// the worktree since the read began.
    pub(super) fn land_one(&self, ticket: &PassTicket, key: &str, row: Option<Carried>) -> Landing {
        let mut state = super::relock(&self.state);
        if state.turned != ticket.turned {
            return Landing::Refused;
        }
        if !state.listed.iter().any(|c| c.key == key) {
            return Landing::Unlisted;
        }
        let at = state
            .rows
            .iter()
            .position(|r| super::joins::same_path_key(&r.path) == key);
        let held = at.map(|at| &state.rows[at]);
        if held == row.as_ref() {
            return Landing::Same;
        }
        let order = |path: &str| {
            let key = super::joins::same_path_key(path);
            state.listed.iter().position(|c| c.key == key)
        };
        let mut rows: Vec<Carried> = state
            .rows
            .iter()
            .filter(|r| super::joins::same_path_key(&r.path) != key)
            .cloned()
            .collect();
        if let Some(row) = row {
            rows.push(row);
        }
        rows.sort_by_key(|r| order(&r.path).unwrap_or(usize::MAX));
        state.rows = Arc::new(rows);
        Landing::Moved
    }

    /// Takes the worktrees a listing named, dropping the rows of any it no
    /// longer names — still on screen, for the caller to draw
    /// (`relay::note_worktree_heads`).
    pub(super) fn list(&self, listed: Vec<Listed>) {
        let mut state = super::relock(&self.state);
        let named = |r: &Carried| {
            let key = super::joins::same_path_key(&r.path);
            listed.iter().any(|c| c.key == key)
        };
        if !state.rows.iter().all(named) {
            let kept: Vec<Carried> = state.rows.iter().filter(|r| named(r)).cloned().collect();
            state.rows = Arc::new(kept);
        }
        state.listed = Arc::new(listed);
    }

    pub(super) fn listed(&self) -> Arc<Vec<Listed>> {
        Arc::clone(&super::relock(&self.state).listed)
    }

    /// Turns the worktrees on or off; off takes the rows down and stops the
    /// read in flight. Says whether a row moved.
    pub(super) fn turn(&self, read: bool) -> bool {
        let mut state = super::relock(&self.state);
        state.read = read;
        if read {
            return false;
        }
        state.turned += 1;
        if let Some(pass) = state.pass.take() {
            pass.cancel();
        }
        if state.rows.is_empty() {
            return false;
        }
        state.rows = Arc::new(Vec::new());
        true
    }

    /// Whether the worktrees are read at all.
    pub(super) fn reads(&self) -> bool {
        super::relock(&self.state).read
    }

    pub(super) fn rows(&self) -> Arc<Vec<Carried>> {
        Arc::clone(&super::relock(&self.state).rows)
    }
}

/// A pass over the other worktrees, for its starter to wait on
/// ([`super::RepoSession::refresh_carried`]).
#[derive(Debug)]
pub struct CarriedPass {
    told: tokio::sync::oneshot::Receiver<CarriedOutcome>,
}

impl CarriedPass {
    /// Waits for the pass to end, and says how.
    pub async fn outcome(self) -> CarriedOutcome {
        self.told.await.unwrap_or(CarriedOutcome::Dropped)
    }
}

/// How a pass over the other worktrees ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CarriedOutcome {
    /// The rows are as the pass read them; `moved` says whether that
    /// changed one. The graph draws what that moved on it
    /// (`RepoSession::readings_moved`).
    Landed { moved: bool },
    /// Nothing more landed: the session closed, or the worktrees were turned
    /// off, under the pass.
    Dropped,
}

/// What reading one worktree came to.
enum CarriedRead {
    Landed(Landing),
    /// git failed or was stopped: the row stays as it was.
    Unread,
}

/// Says the pass is over to the pace, however the pass task ends.
struct PassOut(Arc<super::RepoSession>);

impl Drop for PassOut {
    fn drop(&mut self) {
        self.0.pacing.change(|rules, _| rules.set_passing(false));
    }
}

impl super::RepoSession {
    /// Reads what every other worktree is carrying, one after another, and
    /// has the graph draw it if any came back different: laid on the
    /// history on screen again ([`Self::relay_screen`]), or walked where a
    /// row stands on a commit that history does not hold
    /// ([`Self::readings_moved`]). Answers with the
    /// pass; `None` where none begins now — the repository is not open,
    /// the worktrees are off, or a read of them is out, which then owes
    /// this pass and runs it as it ends (a follow ask — `session::asks`).
    ///
    /// For an opening, a reading behind the listing while nothing paces,
    /// and the tests; a page on screen reads its worktrees at its pace
    /// (`session::pacer`). Each read here is reported to that pace all the
    /// same, so a worktree just read is not read again at once.
    pub fn refresh_carried(self: &Arc<Self>) -> Option<CarriedPass> {
        let workdir = self.workdir()?;
        let Some(turn) = self.carried_pass.ask() else {
            tracing::trace!("carried read owed to the one under way");
            return None;
        };
        self.pass_on_turn(workdir, turn)
    }

    /// Runs a pass on `turn`, and the one owed to it as it ends.
    fn pass_on_turn(self: &Arc<Self>, workdir: PathBuf, turn: Turn) -> Option<CarriedPass> {
        self.carried_pass.take_owed();
        // After the turn, so at most one ticket is ever out: the pass the
        // turning-off stops is the one running.
        let ticket = self.other_worktrees.begin(&self.root_cancel)?;
        self.pacing.change(|rules, _| rules.set_passing(true));
        let out = PassOut(Arc::clone(self));
        // The pane's worktree, numbered at the ask like the pane's own reads.
        let pane = self.pane_read();
        let (tell, told) = tokio::sync::oneshot::channel();
        let s = Arc::clone(self);
        self.runtime.spawn(async move {
            let outcome = {
                let _out = out;
                s.pass_over_worktrees(&workdir, &ticket, pane).await
            };
            if tell.send(outcome).is_err() {
                tracing::trace!("nobody was waiting on the pass over the other worktrees");
            }
            s.run_carried_owed(turn);
        });
        Some(CarriedPass { told })
    }

    /// Ends a read of the other worktrees, and starts the pass asked for
    /// while it ran.
    pub(super) fn run_carried_owed(self: &Arc<Self>, turn: Turn) {
        if let Some(next) = self.carried_pass.end(turn)
            && let Some(workdir) = self.workdir()
        {
            drop(self.pass_on_turn(workdir, next));
        }
    }

    /// Waits for every read of the other worktrees to end — a pass, or one
    /// worktree's, and the passes owed to them — the boundary a test waits
    /// on before counting their reads or turning them off.
    pub async fn wait_for_carried_pass(self: &Arc<Self>) {
        while let Some(turn) = self.carried_pass.hold().await {
            if !self.carried_pass.owed() {
                return;
            }
            self.run_carried_owed(turn);
        }
    }

    /// One pass: the listing, then each worktree's `status` (the pane's
    /// worktree first, handed to the pane as it lands) and its landing.
    async fn pass_over_worktrees(
        self: &Arc<Self>,
        workdir: &Path,
        ticket: &PassTicket,
        pane: Option<PaneRead>,
    ) -> CarriedOutcome {
        let Some(common) = self.common_dir() else {
            return CarriedOutcome::Dropped;
        };
        // Its own listing: one process, instead of keeping a copy of the
        // worktree pass's in step.
        let Ok(worktrees) =
            crate::worktrees::load(&self.exec_background, workdir, &ticket.cancel).await
        else {
            return CarriedOutcome::Dropped;
        };
        // Not one git is still deleting: its `status` would read a folder
        // going, and stand in git's way (`TreeWrite::RemoveWorktree`).
        let worktrees = super::removals::left_out(worktrees, self);
        // Recorded before the reads, so a reading is never newer than the
        // listing it is drawn against (`RepoSession::note_worktree_heads`),
        // and drawn at once: a worktree gone from it is not held up behind
        // every other worktree's `status`.
        let listing_moved = self.note_worktree_heads(&worktrees, workdir);
        self.redraw(listing_moved);
        let listed = self.other_worktrees.listed();
        // The pane's worktree first; the rows keep the listing's order
        // (`OtherWorktrees::land_one`).
        let mut order: Vec<&Listed> = listed.iter().collect();
        if let Some(pane) = &pane {
            order.sort_by_key(|worktree| worktree.key != pane.key);
        }
        let started = std::time::Instant::now();
        let mut moved = false;
        for worktree in order {
            if ticket.cancel.is_cancelled() {
                return CarriedOutcome::Dropped;
            }
            let began = self.pacing.at();
            let (read, weight) = self
                .read_and_land(&common, worktree, ticket, pane.as_ref())
                .await;
            self.pacing
                .change(|rules, _| rules.worktree_ended(&worktree.key, began, weight));
            match read {
                CarriedRead::Landed(Landing::Refused) => return CarriedOutcome::Dropped,
                CarriedRead::Landed(Landing::Moved) => moved = true,
                CarriedRead::Landed(Landing::Same | Landing::Unlisted) | CarriedRead::Unread => {}
            }
        }
        // Read by the measurement (ci/baseline/git-slots-windows-x64.md).
        tracing::info!(
            worktrees = listed.len(),
            carrying = self.other_worktrees.rows().len(),
            elapsed_ms = started.elapsed().as_millis() as u64,
            slots = ?self.exec_background.slots().report(),
            "carried pass"
        );
        if ticket.cancel.is_cancelled() {
            return CarriedOutcome::Dropped;
        }
        // One drawing for what the pass's reads moved.
        self.redraw(self.readings_moved());
        CarriedOutcome::Landed { moved }
    }

    /// Reads one worktree and lands its row, metered: what came of it, and
    /// its weight (`session::pace`) — a read that failed weighs what it
    /// spawned all the same.
    async fn read_and_land(
        self: &Arc<Self>,
        common: &Path,
        worktree: &Listed,
        ticket: &PassTicket,
        pane: Option<&PaneRead>,
    ) -> (CarriedRead, Option<Duration>) {
        let meter = Arc::new(Meter::default());
        let read = meter
            .over(async {
                let exec = &self.exec_background;
                match read_one(exec, common, worktree, &ticket.cancel, pane).await {
                    Ok(row) => CarriedRead::Landed(self.other_worktrees.land_one(
                        ticket,
                        &worktree.key,
                        row,
                    )),
                    Err(_) => CarriedRead::Unread,
                }
            })
            .await;
        (read, meter.weighed())
    }

    /// One worktree, read because the pace said so: its row landed, and the
    /// graph drawn where it moved, as a pass draws it
    /// ([`Self::refresh_carried`]) — a walk run here, so the worktree's
    /// weight holds what its change cost (a failed read's included, as in
    /// [`Self::read_and_land`]). `None` where no read began — the worktree
    /// is not listed any more, git is deleting it, a pass holds the
    /// worktrees, or they are off.
    pub(super) async fn read_paced_worktree(
        self: &Arc<Self>,
        key: &str,
    ) -> Option<(String, Option<Duration>)> {
        let common = self.common_dir()?;
        let worktree = self
            .other_worktrees
            .listed()
            .iter()
            .find(|c| c.key == key)?
            .clone();
        // A chance ask: the pace plans a refused read again.
        let turn = self.carried_pass.try_turn()?;
        // Asked with the turn in hand: a removal is under way before it
        // waits out the turns, so one taken behind that wait sees it.
        if super::removals::under_way(key) {
            self.run_carried_owed(turn);
            return None;
        }
        let ticket = self.other_worktrees.begin(&self.root_cancel)?;
        let pane = self.pane_read();
        let meter = Arc::new(Meter::default());
        meter
            .over(async {
                let read = read_one(
                    &self.exec_background,
                    &common,
                    &worktree,
                    &ticket.cancel,
                    pane.as_ref(),
                );
                if let Ok(row) = read.await
                    && self.other_worktrees.land_one(&ticket, &worktree.key, row) == Landing::Moved
                {
                    match self.readings_moved() {
                        Redraw::Walk => drop(self.walk_here(StashRead::default()).await),
                        moved => self.redraw(moved),
                    }
                }
            })
            .await;
        self.run_carried_owed(turn);
        Some((worktree.path, meter.weighed()))
    }

    /// Stands the read-only pane on one other worktree and reads its
    /// file list, fresh — for the pane about to show it, and for a window
    /// coming back. Read-only: the pane has every write control down on
    /// another worktree.
    ///
    /// While it stands there, each read of that worktree (its paced turn,
    /// or a pass) hands it the same list from its own `status`
    /// ([`read_one`]), so a turn reads the worktree once; this read is for
    /// the moments that cannot wait for the worktree's turn.
    ///
    /// The last ask wins (a latest read, `session::asks`: `latest.carried`
    /// stops the read the pane stepped off), and the pane is handed only a
    /// reading of the worktree it stands on, asked after the one it holds
    /// ([`Pane`]). A read that fails, or finds the folder no worktree any
    /// more ([`status_at`]), answers nothing here: the worktree's next paced
    /// read hands the pane its list, or takes its row down. Never hand the
    /// `latest.carried` token to the worktree reads: the pane's next step
    /// would stop them — the row left as it was (`CarriedRead::Unread`) and
    /// the pass ended `Dropped`.
    pub fn read_carried_status(self: &Arc<Self>, path: String, name: String) {
        let (key, number) = self.carried_pane.stand(&path, &name);
        let folder = self.folders.ask(PathBuf::from(path));
        let s = Arc::clone(self);
        let cancel = self.latest.carried.begin(&self.root_cancel);
        self.runtime.spawn(async move {
            let folder = folder.stand().await;
            let Some(common) = s.common_dir() else {
                return;
            };
            let read = status_at(&s.executor, &common, folder.at(), &cancel);
            let Ok(Some(status)) = read.await else {
                return;
            };
            // Checked again: cancellation is cooperative, so a finished read
            // can arrive behind the ask that replaced it.
            if cancel.is_cancelled() {
                return;
            }
            s.hand_carried(&key, number, status);
        });
    }

    /// The pane is about this window's own tree again: no read of the
    /// worktrees hands it another worktree's list from here on.
    pub fn leave_carried_status(&self) {
        self.carried_pane.leave();
    }

    /// The worktree the pane stands on, numbered for a read asked now, and
    /// where that read hands its `status`; `None` while it stands on none.
    fn pane_read(self: &Arc<Self>) -> Option<PaneRead> {
        self.carried_pane.ask().map(|(key, number)| {
            let s = Arc::clone(self);
            let hand_key = key.clone();
            PaneRead {
                key,
                hand: Arc::new(move |status| s.hand_carried(&hand_key, number, status)),
            }
        })
    }

    /// Hands the pane a reading of the worktree `key`, asked as `number`, if
    /// it still stands there and holds nothing asked later.
    fn hand_carried(&self, key: &str, number: u64, status: WorktreeStatus) {
        if let Some((path, name)) = self.carried_pane.take(key, number) {
            self.sink
                .event(crate::session::SessionEvent::CarriedStatusLoaded { path, name, status });
        }
    }

    /// How the other worktrees are read — the settings' choice
    /// (`settings::WorktreesReading`). Off holds for an opening's pass too,
    /// and takes down the rows drawn and the read in flight (`OtherWorktrees`).
    pub fn set_worktrees_pace(self: &Arc<Self>, pace: WorktreesPace) {
        let read = pace != WorktreesPace::Off;
        let back_on = read && !self.other_worktrees.reads();
        if self.other_worktrees.turn(read) {
            self.relay_screen_soon();
        }
        // Turned back on, the rows come back together, in one pass and one
        // laying: read at the pace, they would come back one turn at a time.
        // Begun before the pace hears, so it starts no worktree's read of its
        // own beside the pass.
        if back_on {
            drop(self.refresh_carried());
        }
        self.pacing.change(|rules, at| rules.set_pace(pace, at));
    }

    /// The set as the reads left it, for the laying that draws it. Whole
    /// records compare: the tallies are drawn on the row, so a worktree that
    /// only staged another file has moved a row.
    pub(super) fn carried(&self) -> Arc<Vec<Carried>> {
        self.other_worktrees.rows()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fixed_interval_one_number_stands_for() {
        assert_eq!(
            worktrees_interval_secs(1),
            WORKTREES_INTERVAL_MIN_SECS,
            "under the floor is the floor"
        );
        assert_eq!(worktrees_interval_secs(30), 30);
        assert_eq!(
            worktrees_interval_secs(WORKTREES_INTERVAL_MAX_SECS + 1),
            WORKTREES_INTERVAL_MAX_SECS,
            "past the ceiling is the ceiling"
        );
    }

    fn entry(path: &str, main: bool, branch: Option<&str>, kept: Option<&str>) -> WorktreeEntry {
        WorktreeEntry {
            path: path.to_string(),
            branch: branch.map(str::to_string),
            head_hex: Some("1".repeat(40)),
            bare: false,
            detached: branch.is_none(),
            locked: false,
            lock_reason: String::new(),
            prunable: false,
            folder_gone: false,
            prune_reason: String::new(),
            main,
            stopped: false,
            kept: kept.map(|branch| crate::worktrees::KeptBranch {
                branch: branch.to_string(),
                by: crate::worktrees::Keeper::Rebase,
            }),
        }
    }

    /// The repository's own worktree is listed as such and its row goes by
    /// the branch it has out — the folder while it is detached, a rebase
    /// keeping the branch there too, as its WORKTREES row says it.
    #[test]
    fn the_repositorys_own_worktree_goes_by_the_branch_it_has_out() {
        let here = Path::new("/work/here");
        let rows = listed(
            &[
                entry("/work/repo", true, Some("main"), None),
                entry("/work/topic", false, Some("topic"), None),
                entry("/work/here", false, Some("here"), None),
            ],
            here,
        );
        let seen: Vec<_> = rows
            .iter()
            .map(|w| (w.main, row_name(w).to_string()))
            .collect();
        assert_eq!(
            seen,
            [(true, "main".to_string()), (false, "topic".to_string())]
        );

        let rebasing = listed(&[entry("/work/repo", true, None, Some("main"))], here);
        assert!(rebasing[0].main);
        assert_eq!(
            row_name(&rebasing[0]),
            "repo",
            "detached, it goes by its folder"
        );
    }

    fn listed_as(names: &[&str]) -> Vec<Listed> {
        names
            .iter()
            .map(|name| Listed {
                key: crate::session::joins::same_path_key(&format!("/worktrees/{name}")),
                path: format!("/worktrees/{name}"),
                head: None,
                main: false,
                home_branch: None,
            })
            .collect()
    }

    fn row(name: &str) -> Carried {
        Carried {
            name: name.into(),
            path: format!("/worktrees/{name}"),
            head: Oid::from_hex_str(&"a".repeat(40)).expect("an oid"),
            kinds: Kinds::default(),
            main: false,
        }
    }

    fn key(name: &str) -> String {
        crate::session::joins::same_path_key(&format!("/worktrees/{name}"))
    }

    #[test]
    fn a_read_begun_before_the_worktrees_were_turned_off_lands_nothing() {
        let worktrees = OtherWorktrees::default();
        worktrees.list(listed_as(&["a"]));
        let root = CancellationToken::new();
        let first = worktrees.begin(&root).expect("the worktrees are read");
        assert_eq!(
            worktrees.land_one(&first, &key("a"), Some(row("a"))),
            Landing::Moved
        );
        let second = worktrees.begin(&root).expect("still read");
        assert!(worktrees.turn(false), "the rows come down with the switch");
        assert!(
            second.cancel.is_cancelled(),
            "and the read in flight is stopped"
        );
        assert!(!root.is_cancelled(), "the session's own token is not");
        assert_eq!(
            worktrees.land_one(&second, &key("a"), Some(row("a"))),
            Landing::Refused,
            "what was read for the switch before cannot come back up"
        );
        assert!(worktrees.rows().is_empty());
        assert!(
            worktrees.begin(&root).is_none(),
            "and no read begins while the worktrees are off"
        );
    }

    /// The listing that leaves the worktree out can be as far off as the
    /// removal's end: this tree's poll stands aside for the write. Every git
    /// here fails at its spawn; a read that began says so by what it answers.
    #[tokio::test]
    async fn the_pace_reads_no_worktree_git_is_deleting() {
        let session = crate::session::tests::refusing::session(Default::default());
        session.set_info(crate::refusing::repo());
        session.other_worktrees.list(listed_as(&["going"]));
        let going = key("going");
        let read = async || {
            let asked = session.read_paced_worktree(&going);
            crate::wait::bounded("the pace's ask", asked)
                .await
                .is_some()
        };
        let removal = super::super::removals::Removal::begin("/worktrees/going", &session);
        assert!(!read().await, "git is deleting its folder");
        drop(removal);
        assert!(read().await, "git has answered: one it kept is read again");
        crate::wait::bounded("the session's close", session.close_and_wait())
            .await
            .expect("nothing was running");
    }

    #[test]
    fn the_pane_takes_only_the_newest_reading_of_the_worktree_it_stands_on() {
        let pane = Pane::default();
        assert_eq!(
            pane.ask(),
            None,
            "standing on no worktree, a read hands nothing"
        );
        let (a, first) = pane.stand("/worktrees/a", "a");
        let (_, pass) = pane.ask().expect("standing on a");
        let (_, again) = pane.stand("/worktrees/a", "a");
        assert!(pane.take(&a, again).is_some(), "the newest read is handed");
        assert_eq!(
            pane.take(&a, pass),
            None,
            "a read asked before it, landing after, would put an older list back"
        );
        assert_eq!(pane.take(&a, first), None);

        let (b, on_b) = pane.stand("/worktrees/b", "b");
        assert_eq!(
            pane.take(&a, pass),
            None,
            "the worktree stepped off is nobody's to show"
        );
        let (_, back) = pane.stand("/worktrees/a", "a");
        assert_eq!(
            pane.take(&a, pass),
            None,
            "a read asked before the step back loses to the step back's read"
        );
        assert_eq!(pane.take(&b, on_b), None, "nor is b, stepped off");
        assert!(pane.take(&a, back).is_some());
        pane.leave();
        assert_eq!(
            pane.take(&a, back + 1),
            None,
            "a pane put away is handed nothing"
        );
    }

    #[test]
    fn the_worktrees_turned_back_on_land_a_new_read_and_still_refuse_an_old_one() {
        let worktrees = OtherWorktrees::default();
        worktrees.list(listed_as(&["old", "new"]));
        let root = CancellationToken::new();
        let stale = worktrees.begin(&root).expect("read");
        worktrees.turn(false);
        assert!(!worktrees.turn(true), "turning on moves no row by itself");
        let fresh = worktrees.begin(&root).expect("read again");
        assert_eq!(
            worktrees.land_one(&stale, &key("old"), Some(row("old"))),
            Landing::Refused
        );
        assert_eq!(
            worktrees.land_one(&fresh, &key("new"), Some(row("new"))),
            Landing::Moved
        );
        assert_eq!(
            worktrees.land_one(&fresh, &key("new"), Some(row("new"))),
            Landing::Same
        );
        assert_eq!(worktrees.rows().len(), 1);
    }

    #[test]
    fn rows_land_one_by_one_in_the_listing_s_order_and_go_down_clean() {
        let worktrees = OtherWorktrees::default();
        worktrees.list(listed_as(&["a", "b", "c"]));
        let root = CancellationToken::new();
        let ticket = worktrees.begin(&root).expect("read");
        worktrees.land_one(&ticket, &key("c"), Some(row("c")));
        worktrees.land_one(&ticket, &key("a"), Some(row("a")));
        let names: Vec<String> = worktrees
            .rows()
            .iter()
            .map(|r| r.name.to_string())
            .collect();
        assert_eq!(
            names,
            ["a", "c"],
            "in the listing's order, whatever order they land in"
        );
        assert_eq!(worktrees.land_one(&ticket, &key("a"), None), Landing::Moved);
        let names: Vec<String> = worktrees
            .rows()
            .iter()
            .map(|r| r.name.to_string())
            .collect();
        assert_eq!(names, ["c"], "a worktree with nothing to show has no row");
        assert_eq!(worktrees.land_one(&ticket, &key("b"), None), Landing::Same);
    }

    /// The rows are of worktrees the last listing names: one it no longer
    /// names loses its row, and a read begun before the listing dropped the
    /// worktree lands nothing.
    #[test]
    fn a_worktree_the_listing_no_longer_names_loses_its_row() {
        let worktrees = OtherWorktrees::default();
        worktrees.list(listed_as(&["a", "b", "c"]));
        let root = CancellationToken::new();
        let ticket = worktrees.begin(&root).expect("read");
        worktrees.land_one(&ticket, &key("a"), Some(row("a")));
        worktrees.land_one(&ticket, &key("b"), Some(row("b")));
        let before = worktrees.rows();
        worktrees.list(listed_as(&["a", "b"]));
        assert!(
            Arc::ptr_eq(&before, &worktrees.rows()),
            "c had no row to lose"
        );
        worktrees.list(listed_as(&["b"]));
        let names: Vec<String> = worktrees
            .rows()
            .iter()
            .map(|r| r.name.to_string())
            .collect();
        assert_eq!(names, ["b"]);
        assert_eq!(
            worktrees.land_one(&ticket, &key("a"), Some(row("a"))),
            Landing::Unlisted,
            "put back up, the row would stand until the next listing"
        );
        assert_eq!(worktrees.rows().len(), 1);
    }
}
