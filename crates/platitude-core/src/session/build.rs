//! The carry-across moves and rewrites: the order their steps go in. The
//! stash round both share is [`super::stash_round`].

use super::stash_round::{pop_back_after_failure, pop_back_split_first, stash_everything};
use super::writes::{AsPressed, merge_target};
use super::*;
use crate::branch::OverWork;
use crate::report::StopPress;

/// Everything one `git rebase --interactive` needs, so the carry's two
/// attempts are the same command, tip check included ([`Replay::run`]).
pub(super) struct Replay<'a> {
    upstream: &'a str,
    steps: &'a [sequencer::RebaseStep],
    options: integrate::RebaseOptions,
    /// The tip `steps` was written against ([`Replay::tip_still_stands`]).
    expect_head: Oid,
    /// The branch a one-commit edit was pressed on, which the tip alone does
    /// not tell from another standing there too; `None` for the rebase
    /// screen's plan, pinned to the tip alone.
    pressed: Option<AsPressed<'a>>,
    /// The todo-editor binary.
    helper: PathBuf,
}

impl Replay<'_> {
    /// Locates the helper, which packaging must keep beside the app.
    pub(super) fn of<'a>(
        upstream: &'a str,
        steps: &'a [sequencer::RebaseStep],
        options: integrate::RebaseOptions,
        expect_head: Oid,
        pressed: Option<AsPressed<'a>>,
    ) -> Result<Replay<'a>, GitError> {
        let helper = sequencer::helper_path().map_err(|source| GitError::Io {
            command: "git rebase --interactive".to_string(),
            source,
        })?;
        Ok(Replay {
            upstream,
            steps,
            options,
            expect_head,
            pressed,
            helper,
        })
    }

    async fn run(
        &self,
        executor: &GitExecutor,
        repo: &RepoInfo,
        over_work: OverWork,
        cancel: &CancellationToken,
    ) -> Result<integrate::RebaseOutcome, GitError> {
        let options = integrate::RebaseOptions {
            over_work,
            ..self.options.clone()
        };
        if let Some(pressed) = &self.pressed {
            pressed.stands(executor, repo, cancel).await?;
        }
        self.tip_still_stands(executor, repo, cancel).await?;
        sequencer::rebase_interactive(
            executor,
            repo,
            self.upstream,
            self.steps,
            &options,
            &self.helper,
            cancel,
        )
        .await
    }

    /// Refuses the replay when HEAD is no longer the commit the todo was
    /// written for: a commit that landed since is not in the plan, and a
    /// rebase silently drops what the todo leaves out. Nothing has run, so
    /// this refusal names no command (`report::rewrite_tip_moved`).
    ///
    /// Inside the replay, so before each spawn: the carry runs it twice,
    /// with a `detect` and a stash between, and a check before the first
    /// alone leaves that stretch open. A commit that lands between this
    /// look and git's own read of the tip is caught by the helper, which
    /// finds it in git's todo and installs nothing
    /// ([`sequencer::apply_plan`]), and one that lands while git replays by
    /// the replay's end ([`sequencer::rebase_interactive`]); this one
    /// spares the stash round.
    async fn tip_still_stands(
        &self,
        executor: &GitExecutor,
        repo: &RepoInfo,
        cancel: &CancellationToken,
    ) -> Result<(), GitError> {
        let head = commit::head_oid(executor, &repo.workdir, cancel).await?;
        if head == self.expect_head {
            return Ok(());
        }
        Err(report::rewrite_tip_moved())
    }
}

/// The two history rewrites, which git refuses over a dirty tree in the
/// same words, so both go round through the same stash
/// (デザイン規約 §未コミット変更がある状態で履歴を書き換える).
pub(super) enum Rewrite<'a> {
    /// `git rebase <upstream>`: a whole branch onto a new base, the one HEAD
    /// was on as it was `pressed`.
    Onto {
        upstream: &'a str,
        options: &'a integrate::RebaseOptions,
        pressed: AsPressed<'a>,
    },
    /// `git rebase --interactive`: the rebase screen's plan, or one
    /// assembled here for the edits that touch one commit (`squash` /
    /// reword / drop).
    Replay(&'a Replay<'a>),
}

impl Rewrite<'_> {
    async fn run(
        &self,
        executor: &GitExecutor,
        repo: &RepoInfo,
        over_work: OverWork,
        cancel: &CancellationToken,
    ) -> Result<integrate::RebaseOutcome, GitError> {
        match self {
            Rewrite::Onto {
                upstream,
                options,
                pressed,
            } => {
                pressed.stands(executor, repo, cancel).await?;
                let options = integrate::RebaseOptions {
                    over_work,
                    ..(*options).clone()
                };
                integrate::rebase(executor, &repo.workdir, upstream, &options, cancel).await
            }
            Rewrite::Replay(replay) => replay.run(executor, repo, over_work, cancel).await,
        }
    }
}

/// Replays a one-commit edit plan through `git rebase --interactive`, on the
/// branch it was `pressed` on and pinned to `EditPlan::tip`
/// ([`Replay::tip_still_stands`]): the rows the todo is made of already end
/// at HEAD, so the pin costs no spawn.
pub(super) async fn run_plan(
    executor: &GitExecutor,
    repo: &RepoInfo,
    plan: &sequencer::EditPlan,
    pressed: AsPressed<'_>,
    cancel: &CancellationToken,
) -> Result<Landed, GitError> {
    let (upstream, steps) = (&plan.upstream, &plan.steps);
    let replay = Replay::of(upstream, steps, plan.options(), plan.tip, Some(pressed))?;
    rewrite_carrying(executor, repo, &Rewrite::Replay(&replay), cancel).await
}

/// Runs `rewrite`, going round through a stash when the working tree is
/// in the way (デザイン規約 §未コミット変更がある状態で履歴を書き換える).
///
/// The dirty-tree refusal is what the carry handles, so it never reaches a
/// caller. Squash, drop and rebase onto all come through this one carry;
/// refused or stopped, the screen says the landing and the count only, the
/// log stays closed (user decision — ask before changing): the refusal is
/// this carry's cue to go round, the stop is git's own landing. Headless:
/// `drop-commit-go row:1 --preset drop-collides`, `drop-stops row:2 --preset
/// drop-stops`.
///
/// Fired bare first: whether the tree is in the way is git's call, and a
/// copy of that check drifts from it. Untracked files are not in a
/// rebase's way, so a tree holding only those takes one command and no
/// stash.
pub(super) async fn rewrite_carrying(
    executor: &GitExecutor,
    repo: &RepoInfo,
    rewrite: &Rewrite<'_>,
    cancel: &CancellationToken,
) -> Result<Landed, GitError> {
    carrying(executor, repo, &Carried::Rewrite(rewrite), cancel).await
}

/// A carried command that landed, and how the rest of it went. `Err` from a
/// carry is a command that did not land.
///
/// **What a landing owes is owed however the rest went** — the upstream of
/// the branch a move made, the discard record, the page's reads: a write
/// does all of it and answers [`Self::rest`] last, through
/// [`RepoSession::answer_landed`]. Held by
/// `session_integration::carry_landed`.
#[must_use]
pub(super) struct Landed {
    pub(super) landing: integrate::Landing,
    /// What failed behind the landing: the hook git ran over a move it had
    /// made ([`branch::CheckoutOutcome::HookFailed`]), or the carried work
    /// not all back, what is missing still in its stash entry
    /// ([`pop_back_split_first`]). Where both did, the failure said is the
    /// work's.
    pub(super) rest: Result<(), GitError>,
}

impl From<integrate::Landing> for Landed {
    /// A landing nothing failed behind.
    fn from(landing: integrate::Landing) -> Self {
        Self {
            landing,
            rest: Ok(()),
        }
    }
}

/// What one attempt at a carried command came to ([`Carried::attempt`]).
enum Attempt {
    Landed(Landed),
    /// Refused over uncommitted work in the way — the one refusal a stash
    /// gets past ([`carry_across`]).
    Blocked(GitError),
}

/// The commands git refuses over uncommitted work in their way, which a
/// stash gets past: a move, a rewrite, a merge or a pull. Each tells its
/// own refusal apart ([`Carried::attempt`]); the round through the stash
/// is one ([`carry_across`]).
enum Carried<'a> {
    Move(&'a CheckoutTarget),
    Rewrite(&'a Rewrite<'a>),
    Integrate(&'a Integrate<'a>),
}

impl Carried<'_> {
    /// Runs the command once. `over_work` is what is done where git turns it
    /// down over work in the way — the first attempt is gone round, the one
    /// behind the stash is not —, which the row of a move and of a rebase in
    /// the log goes by. A merge's and a pull's is a failure either way: its
    /// words list the files (`integrate::merge`).
    async fn attempt(
        &self,
        executor: &GitExecutor,
        repo: &RepoInfo,
        over_work: OverWork,
        cancel: &CancellationToken,
    ) -> Result<Attempt, GitError> {
        match self {
            Carried::Move(target) => {
                match branch::checkout(executor, &repo.workdir, target, over_work, cancel).await? {
                    branch::CheckoutOutcome::Moved => {
                        Ok(Attempt::Landed(integrate::Landing::Done.into()))
                    }
                    branch::CheckoutOutcome::HookFailed(failed) => Ok(Attempt::Landed(Landed {
                        landing: integrate::Landing::Done,
                        rest: Err(failed),
                    })),
                    branch::CheckoutOutcome::Blocked(refusal) => Ok(Attempt::Blocked(refusal)),
                }
            }
            Carried::Rewrite(rewrite) => {
                match rewrite.run(executor, repo, over_work, cancel).await? {
                    integrate::RebaseOutcome::Done => {
                        Ok(Attempt::Landed(integrate::Landing::Done.into()))
                    }
                    integrate::RebaseOutcome::Stopped => {
                        Ok(Attempt::Landed(integrate::Landing::Stopped.into()))
                    }
                    integrate::RebaseOutcome::Blocked(refusal) => Ok(Attempt::Blocked(refusal)),
                }
            }
            Carried::Integrate(what) => match what.run(executor, repo, cancel).await {
                Ok(landing) => Ok(Attempt::Landed(landing.into())),
                Err(error) if integrate::refused_over_work(&error) => Ok(Attempt::Blocked(error)),
                Err(error) => Err(error),
            },
        }
    }

    /// The answer when an operation stands as the carry begins: `git
    /// stash push` resets the tree and takes the operation's marker
    /// (`MERGE_HEAD`, `REVERT_HEAD` …) down with it, so nothing is carried
    /// under one. The backstop for one begun since the write asked
    /// (`writes::AsPressed`, `RemoteWrite::Pull`): a rewrite, which git
    /// refuses in the words of a dirty tree (`carry_across`), says so in a
    /// report of its own; a merge and a pull keep git's refusal. A move cannot
    /// get here: git refuses every move under a standing operation in words of
    /// its own.
    fn under_standing(&self, state: &OpState, refusal: GitError) -> GitError {
        match self {
            Carried::Rewrite(_) => report::rewrite_while_standing(standing_name(state)),
            Carried::Move(_) | Carried::Integrate(_) => refusal,
        }
    }
}

/// What a merge and a pull bring in: git turns both down over uncommitted
/// work its fast-forward or merge would write over, in the same words
/// ([`integrate::refused_over_work`]), so both go round through the same
/// stash (デザイン規約 §履歴を合流させる) — only then, not up front (user
/// decision — ask before changing): `stash push -u`, the merge or pull,
/// `stash pop --index`; a conflict stop leaves the entry in the stash.
pub(super) enum Integrate<'a> {
    /// `git merge` of the row `on`: what git is handed is read as each
    /// attempt runs (`writes::merge_target`) — the retry behind the stash
    /// comes processes later, and a name read before the first would be the
    /// one git reads again then. Into the branch HEAD was on as it was
    /// `pressed`.
    Merge {
        on: &'a integrate::Pressed,
        options: &'a integrate::MergeOptions,
        pressed: AsPressed<'a>,
    },
    /// `git pull --ff-only --no-rebase`, which lands or is refused and
    /// never stops.
    Pull { timeout: std::time::Duration },
}

impl Integrate<'_> {
    async fn run(
        &self,
        executor: &GitExecutor,
        repo: &RepoInfo,
        cancel: &CancellationToken,
    ) -> Result<integrate::Landing, GitError> {
        match self {
            Integrate::Merge {
                on,
                options,
                pressed,
            } => {
                let (rev, titled) = merge_target(executor, repo, on, cancel).await?;
                pressed.stands(executor, repo, cancel).await?;
                let titled = titled.as_deref();
                integrate::merge(executor, &repo.workdir, &rev, titled, options, cancel).await
            }
            Integrate::Pull { timeout } => remote::pull(executor, &repo.workdir, *timeout, cancel)
                .await
                .map(|()| integrate::Landing::Done),
        }
    }
}

/// Runs `what`, going round through a stash when git refuses it over work
/// in the way — the one refusal a stash gets past; any other comes back as
/// git said it.
///
/// Only once refused: the everyday case is the very file being fixed here
/// moving over there too, and without the carry that refusal lands in the
/// log as a failure (user decision — ask before changing). The refusal is
/// told by `would be overwritten` alone (a fast-forward exits 1, a real
/// merge 2 with `Merge with strategy ort failed`, neither leaves a marker —
/// measured on 2.55). The same three steps as a switch and a rebase
/// (`carry_across`). Held by `session_integration::carry_integrate`.
pub(super) async fn integrate_carrying(
    executor: &GitExecutor,
    repo: &RepoInfo,
    what: &Integrate<'_>,
    cancel: &CancellationToken,
) -> Result<Landed, GitError> {
    carrying(executor, repo, &Carried::Integrate(what), cancel).await
}

/// The standing operation's name for a refusal: git's verb where
/// [`integrate::InProgress`] knows one, else bisect — the only thing
/// `OpState::any` counts and `from_state` does not.
pub(super) fn standing_name(state: &OpState) -> &'static str {
    integrate::InProgress::from_state(state)
        .map(integrate::InProgress::command)
        .unwrap_or("bisect")
}

/// Puts the operation standing in a move's way down, and the tree it left
/// behind with it, so `git switch` has nothing left to refuse (git refuses
/// every move while a merge / rebase / cherry-pick / revert stands,
/// whatever the tree).
///
/// - **cherry-pick / revert / merge**: `--quit`, which keeps what earlier
///   steps committed. git will not stash the unmerged index it leaves
///   (in words that differ by release), so conflicted paths are marked
///   resolved first (markers become content, as `Mark all resolved`
///   does), and the tree goes into a stash that **stays there**: markers
///   belong to the branch they were made on.
/// - **rebase**: `--abort` — `--quit` would leave HEAD detached on the
///   half-rewritten line with its copies unreferenced.
///
/// With nothing standing, an unmerged index alone (what the exit card's
/// `--quit` row leaves) is cleared by the same two steps. A clean tree
/// stashes nothing (exit 0), so no entry is left behind.
///
/// Held to the stop the question showed (`seen`) ahead of the move to
/// `landing` ([`integrate::StopSeen::holds`]), what stands read last of all
/// before git ([`opstate::detect_in`]).
pub(super) async fn leave_operation(
    executor: &GitExecutor,
    repo: &RepoInfo,
    seen: &integrate::StopSeen,
    landing: &str,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let state = opstate::detect_in(executor, repo, cancel).await?;
    seen.holds(StopPress::Leave, landing, &state, &repo.git_dir)?;
    let standing = integrate::InProgress::from_state(&state);
    if standing == Some(integrate::InProgress::Rebase) {
        return integrate::resolve(
            executor,
            &repo.workdir,
            integrate::InProgress::Rebase,
            integrate::Continuation::Abort,
            cancel,
        )
        .await;
    }
    if let Some(op) = standing {
        integrate::resolve(
            executor,
            &repo.workdir,
            op,
            integrate::Continuation::Quit,
            cancel,
        )
        .await?;
    }
    // Held already: the operation they were left by is down.
    let held = std::future::ready(Ok(()));
    let conflicted = stage::stage_conflicted(executor, &repo.workdir, held, cancel).await?;
    // Nothing in the way: stashing a tree nobody asked about would take
    // work from a reader only switching branches.
    if standing.is_none() && !conflicted {
        return Ok(());
    }
    stash_everything(executor, repo, cancel).await.map(drop)
}

/// Moves HEAD to `target`, going round through a stash when the working
/// tree is in the way (デザイン規約 §未コミット変更がある状態での移動).
pub(super) async fn move_carrying(
    executor: &GitExecutor,
    repo: &RepoInfo,
    target: &CheckoutTarget,
    cancel: &CancellationToken,
) -> Result<Landed, GitError> {
    carrying(executor, repo, &Carried::Move(target), cancel).await
}

/// Moves `local` — a branch HEAD does not stand on — from `tip` onto
/// `onto` and lands on it, as `switch --force-create` would, but held to
/// the tip it was weighed at: the branch first ([`branch::move_if_at`]),
/// then a plain switch carrying the work ([`move_carrying`]). `None` where
/// the branch had left `tip`, nothing written.
///
/// A switch that did not land puts the branch back on `tip`, held to
/// `onto` in turn — moved again since, it stays where it was moved to. One
/// that landed and then failed ([`Landed::rest`]) has HEAD on the branch:
/// put back, HEAD's files and index would read as undoing the commits it
/// was moved by.
pub(super) async fn move_held(
    executor: &GitExecutor,
    repo: &RepoInfo,
    local: &str,
    tip: Oid,
    onto: Oid,
    cancel: &CancellationToken,
) -> Result<Option<Landed>, GitError> {
    if let branch::HeldMove::MovedUnder =
        branch::move_if_at(executor, &repo.workdir, local, tip, onto, cancel).await?
    {
        return Ok(None);
    }
    let target = CheckoutTarget::Branch {
        name: local.to_string(),
    };
    let refusal = match move_carrying(executor, repo, &target, cancel).await {
        Ok(landed) => return Ok(Some(landed)),
        Err(refusal) => refusal,
    };
    match branch::move_if_at(executor, &repo.workdir, local, onto, tip, cancel).await {
        Ok(branch::HeldMove::Moved) => {}
        Ok(branch::HeldMove::MovedUnder) => {
            tracing::warn!("a refused landing found the branch moved again, and left it there");
        }
        Err(back) => tracing::warn!(%back, "a refused landing could not put the branch back"),
    }
    Err(refusal)
}

/// Runs `what`, going round through a stash where git refuses it over work
/// in the way ([`carry_across`]); any other refusal comes back as git said
/// it.
async fn carrying(
    executor: &GitExecutor,
    repo: &RepoInfo,
    what: &Carried<'_>,
    cancel: &CancellationToken,
) -> Result<Landed, GitError> {
    let first = OverWork::GoesRound;
    match what.attempt(executor, repo, first, cancel).await? {
        Attempt::Landed(landed) => Ok(landed),
        Attempt::Blocked(refusal) => {
            tracing::info!(%refusal, "refused over work in the way: going round through a stash");
            carry_across(executor, repo, what, refusal, cancel).await
        }
    }
}

/// Stash, run `what`, put back — with the staged/unstaged split kept
/// (`--index`), so the work exists somewhere other than a marked-up file.
/// `refusal` is what git said first, kept for the dead ends with nothing
/// better to report.
///
/// Not `--autostash`: it restores with a plain `stash apply` (everything
/// staged comes back unstaged — there is no way to pass `--index`, and no
/// setting changes it; one application, one way staging survives a
/// carry), and a stopped rebase or merge parks the work in
/// `.git/rebase-merge/autostash` / `MERGE_AUTOSTASH`, out of `stash list`
/// and the graph. The price of carrying here: nothing comes back by itself
/// after a `--continue` / `--abort` typed later. Intended: a stopped
/// rewrite is one the person has not settled yet, and writing the tree
/// back silently under it is the riskier side.
///
/// The restore is skipped when the command stops part-way: git will not
/// write into an index holding unmerged paths, so a `pop` does nothing
/// while reporting the conflict it walked into
/// (`StashWrite::Pop`). The entry stays in the stash list for the person settling the
/// conflict, where the same commands typed by hand would leave it.
async fn carry_across(
    executor: &GitExecutor,
    repo: &RepoInfo,
    what: &Carried<'_>,
    refusal: GitError,
    cancel: &CancellationToken,
) -> Result<Landed, GitError> {
    // Asked before the stash, whatever is carried: one `rev-parse` on a
    // path already four processes long (`Carried::under_standing`). git's
    // refusal cannot tell it: over a standing merge / cherry-pick / revert a
    // rebase, plain or `--interactive`, is refused in a dirty tree's words
    // (`cannot rebase: Your index contains uncommitted changes.`, plus
    // `unstaged changes` while unresolved — measured on 2.55), and the
    // `stash push` that follows writes a resolved index and takes the marker
    // down with it, so the pop would land the resolution as plain staged
    // changes and call it a success. Only an unresolved conflict is safe by
    // accident: git will not stash an unmerged index. A bisect carries — it is no
    // `InProgress` and survives a stash. Held by
    // `integrate_integration::standing_op` / `session_integration::standing_op`.
    let state = opstate::detect(executor, &repo.workdir, cancel).await?;
    if integrate::InProgress::from_state(&state).is_some() {
        return Err(what.under_standing(&state, refusal));
    }
    let last = OverWork::Refused;
    let Some(entry) = stash_everything(executor, repo, cancel).await? else {
        // Cleaned since the refusal: nothing to carry, so just rerun.
        return match what.attempt(executor, repo, last, cancel).await? {
            Attempt::Landed(landed) => Ok(landed),
            Attempt::Blocked(again) => Err(again),
        };
    };
    let landed = match what.attempt(executor, repo, last, cancel).await {
        Ok(Attempt::Landed(landed)) => landed,
        Ok(Attempt::Blocked(_)) => {
            // Not something a stash gets past (a `--skip-worktree` file,
            // say): put the work back and report git's first refusal,
            // unless the pop fails.
            stash::pop(executor, &repo.workdir, entry, cancel).await?;
            return Err(refusal);
        }
        Err(error) => {
            // A failure that left an operation standing keeps the work in
            // the stash until that is dealt with; one that failed without
            // starting gets it back.
            if !opstate::detect(executor, &repo.workdir, cancel)
                .await?
                .any()
            {
                pop_back_after_failure(executor, repo, entry, cancel).await;
            }
            return Err(error);
        }
    };
    // No pop: the work stays in the stash (see above,
    // デザイン規約 §未コミット変更がある状態で履歴を書き換える).
    if landed.landing == integrate::Landing::Stopped {
        return Ok(landed);
    }
    let back = pop_back_split_first(executor, repo, entry, cancel).await;
    Ok(Landed {
        landing: landed.landing,
        rest: back.and(landed.rest),
    })
}
