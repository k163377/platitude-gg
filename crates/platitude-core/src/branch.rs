//! Checkout and local branch management.
//!
//! Uses `switch`, never `checkout`: `checkout` also restores files, so a
//! branch named like a path is ambiguous to it.

use std::path::Path;

use tokio_util::sync::CancellationToken;

use crate::Oid;
use crate::error::GitError;
use crate::process::{GitCommand, GitExecutor};

/// What a checkout should land on — always a branch; nothing here detaches
/// HEAD (デザイン規約 §ブランチ・コミットへの移動). A HEAD detached
/// elsewhere is read and worked from as normal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckoutTarget {
    /// An existing local branch.
    Branch { name: String },
    /// A remote branch's local one, made at the commit its row showed
    /// (`at`) and switched to, with no upstream yet: the caller sets it to
    /// track `reading` once it has landed ([`track`]). What the screen
    /// showed, not what the configuration says at the press: `--track`
    /// would ask the remotes' refspecs whose the reading is, and git,
    /// finding no one remote's, refuses only after it has put the tree on
    /// the commit (`branch_integration::periodic`).
    Create {
        local: String,
        at: Oid,
        reading: crate::remote::TrackingRef,
    },
    /// An existing local branch, moved to `start` before landing on it.
    /// Commits only that branch had are left unreferenced (the UI asks
    /// first). One command, so git does both or neither — and holds to no
    /// tip: a branch moved from outside since it was read is written over.
    /// `Move <branch> to <remote branch>` takes this form only for the branch HEAD stands on, which
    /// git has no held form for; any other goes through [`move_if_at`].
    ///
    /// `start` is the commit, not a name for it: `branch.autoSetupMerge` (on by
    /// default) reaches an existing branch too, and a remote-tracking name
    /// there swaps `branch.<local>.remote` / `.merge` for its own (measured
    /// on 2.55: `checkout -B` alike; `reset --hard`, `branch -f` and a local
    /// name leave them), which neither the log nor the screen shows. An object
    /// name tracks nothing, and `--no-track` says so whatever that holds. The
    /// reflog says `branch: Reset to <start>`, which is what finds such a move
    /// afterwards — a plain `reset --hard` writes
    /// `reset: moving to <start>` and keeps the upstream, and HEAD's own
    /// reflog cannot tell (`checkout: moving from A to B` from another
    /// branch, `from B to B` on the same one). Held by
    /// `upstream_integration::moving_a_branch_onto_a_remote_ref_leaves_its_upstream_alone`.
    ForceCreate { local: String, start: Oid },
}

/// What a move did.
#[derive(Debug)]
pub enum CheckoutOutcome {
    /// HEAD moved, carrying whatever uncommitted work did not stand in
    /// the way.
    Moved,
    /// HEAD moved as for [`Self::Moved`], and the `post-checkout` hook git
    /// ran behind it said no, which is what the `switch` failed with.
    HookFailed(GitError),
    /// git refused because uncommitted work stands in the way, touching
    /// nothing. Carries the refusal: the caller retries through a stash
    /// (`TreeWrite::Checkout`), and a second refusal is reported in git's
    /// own words.
    Blocked(GitError),
}

/// What whoever asks for a move or a rebase does where git turns it down over
/// uncommitted work ([`CheckoutOutcome::Blocked`],
/// [`crate::integrate::RebaseOutcome::Blocked`]) — and so what that refusal's
/// row in the command log is (デザイン規約 §git が言ったことを読む場所).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum OverWork {
    /// Goes round through a stash: the row is git's answer, and raises
    /// nothing.
    #[default]
    GoesRound,
    /// Answers with the refusal: the row is a failure with git's words under
    /// it, where the notice of it sends the reader.
    Refused,
}

/// Whether a name opens with `-`: `git branch` reads one as an option
/// wherever nothing ends them first — as `git worktree add -b` hands its
/// name on.
#[must_use]
pub fn reads_as_option(name: &str) -> bool {
    name.starts_with('-')
}

/// Whether git's refusal is the "your work is in the way" one, which a
/// stash gets past.
///
/// Reads human-facing output (under `LC_ALL=C`) because git has no
/// machine-readable answer to "why can I not move". Anything unrecognised
/// is `false`: a reworded message costs the retry only.
fn work_is_in_the_way(said: &str) -> bool {
    crate::relied_messages::SWITCH_IN_THE_WAY.found_in(said)
}

/// Moves HEAD to `target`, taking uncommitted work along where git will
/// have it.
///
/// A collision is carried by stashing across the move
/// (`TreeWrite::Checkout`), not `--merge`: that reports a conflicted
/// result as success with nothing to abort, and refuses while anything is
/// staged.
pub async fn checkout(
    executor: &GitExecutor,
    workdir: &Path,
    target: &CheckoutTarget,
    over_work: OverWork,
    cancel: &CancellationToken,
) -> Result<CheckoutOutcome, GitError> {
    let cmd = GitCommand::new().cwd(workdir).arg("switch");
    // Exit 1 is an answer in the one refusal the caller goes round. The
    // hook's no and unmerged paths end in it too: failures, as a 128 is.
    let cmd = match over_work {
        OverWork::GoesRound => cmd
            .answers_by_code(1)
            .except_when(|said, _| !work_is_in_the_way(said)),
        OverWork::Refused => cmd,
    };
    let cmd = match target {
        CheckoutTarget::Branch { name } => cmd.args(["--", name.as_str()]),
        // An object name starts no tracking; `--no-track` says so whatever
        // `branch.autoSetupMerge` holds.
        CheckoutTarget::Create { local, at, .. } => cmd
            .args(["--no-track", "--create", local.as_str()])
            .arg(at.to_hex()),
        // `--no-track` as above.
        CheckoutTarget::ForceCreate { local, start } => cmd
            .args(["--no-track", "--force-create", local.as_str()])
            .arg(start.to_hex()),
    };
    let failed = match executor.run(cmd, cancel).await {
        Ok(_) => return Ok(CheckoutOutcome::Moved),
        Err(failed) => failed,
    };
    match &failed {
        GitError::Failed { stderr, .. } if work_is_in_the_way(stderr) => {
            Ok(CheckoutOutcome::Blocked(failed))
        }
        GitError::Failed { code: 1, .. } if landed(executor, workdir, target, cancel).await => {
            Ok(CheckoutOutcome::HookFailed(failed))
        }
        _ => Err(failed),
    }
}

/// Whether the `switch` to `target` that answered 1 moved HEAD all the
/// same. git runs the `post-checkout` hook once HEAD, the index and the
/// files stand where they were to go, and ends in 1 over the hook's no,
/// whatever the hook ended in (builtin/checkout.c `switch_branches`, the
/// minimum to 2.55).
///
/// Any other code is a refusal: git dies in 128 over a lock, a standing
/// operation, a name taken. A 1 can be one too, so it is read off what
/// stands: HEAD on the branch, and where the branch is moved from under it,
/// on the commit it goes to — and no path unmerged, which turns every move
/// down (measured on 2.55: `you need to resolve your current index first`),
/// a plain switch to the branch HEAD is on already among them.
async fn landed(
    executor: &GitExecutor,
    workdir: &Path,
    target: &CheckoutTarget,
    cancel: &CancellationToken,
) -> bool {
    let (local, moved_to) = match target {
        CheckoutTarget::Branch { name: local } | CheckoutTarget::Create { local, .. } => {
            (local, None)
        }
        CheckoutTarget::ForceCreate { local, start } => (local, Some(*start)),
    };
    let stands = crate::refs::head_state(executor, workdir, cancel)
        .await
        .is_ok_and(|head| {
            head.branch.as_ref() == Some(local) && (moved_to.is_none() || head.oid == moved_to)
        });
    if !stands {
        return false;
    }
    let unmerged = GitCommand::new()
        .cwd(workdir)
        .args(["ls-files", "--unmerged", "-z"]);
    executor
        .run(unmerged, cancel)
        .await
        .is_ok_and(|listed| listed.stdout.is_empty())
}

/// What a branch move held to a tip found ([`move_if_at`]).
#[derive(Debug)]
pub enum HeldMove {
    /// The branch stood on the tip, and stands on the new commit now.
    Moved,
    /// The branch stood elsewhere — moved from outside since it was read —
    /// so nothing was written.
    MovedUnder,
}

/// Puts the local branch `local` on `onto` only where it still stands on
/// `tip`: `update-ref`'s old value, which git compares under the ref's
/// lock, so a branch moved from outside since it was read is never written
/// over (measured on 2.55: `cannot lock ref …: is at X but expected Y`,
/// exit 128, the branch untouched). The reflog line is the one `switch
/// --force-create` and `branch -f` write, which the discard log finds a
/// move by (`discards::moves::kind_of`). Neither HEAD nor the tree moves,
/// and no upstream setting is touched (`--no-track`'s reason,
/// [`CheckoutTarget::ForceCreate`]).
pub async fn move_if_at(
    executor: &GitExecutor,
    workdir: &Path,
    local: &str,
    tip: Oid,
    onto: Oid,
    cancel: &CancellationToken,
) -> Result<HeldMove, GitError> {
    let own = format!("refs/heads/{local}");
    let cmd = GitCommand::new()
        .cwd(workdir)
        // Exit 128 answers "the branch stands elsewhere" (read below), but
        // for a lock another git holds, which the log raises as git's own
        // refusal; on any other ground it is the failure made here.
        .answers_by_code(128)
        .except_when_it_says(crate::relied_messages::LOCK_TAKEN)
        .args(["update-ref", "-m"])
        .arg(format!("branch: Reset to {}", onto.to_hex()))
        .args(["--end-of-options", own.as_str()])
        .arg(onto.to_hex())
        .arg(tip.to_hex());
    let out = executor.run_unchecked(cmd, cancel).await?;
    if out.code == 0 {
        return Ok(HeldMove::Moved);
    }
    // Where the branch stands now, not the refusal's words: a branch off the
    // tip is the one refusal the caller weighs again; a gone one is weighed
    // again too, and that weighing says it is gone.
    let read = GitCommand::new()
        .cwd(workdir)
        .answers_by_code(1)
        .args(["rev-parse", "--verify", "--quiet", "--end-of-options"])
        .arg(&own);
    let now = executor.run_unchecked(read, cancel).await?;
    if now.code == 0 && now.stdout_utf8().trim() == tip.to_hex() {
        Err(out.failed())
    } else {
        Ok(HeldMove::MovedUnder)
    }
}

/// How many commits a reset of the local branch `local` onto `onto` wrote
/// over beyond what its tip `tip` held when the move was shown or weighed: a
/// commit written to it from outside since goes with the move — an agreed
/// move goes on whatever the branch holds, and the branch HEAD stands on
/// moves holding to no tip ([`CheckoutTarget::ForceCreate`]). Where the
/// branch stood just before is read off its reflog — the line after the
/// newest one at `onto`, which the move wrote (measured on 2.55: the line of
/// `switch --force-create`'s `branch: Reset to …` and of `update-ref` follows
/// the outside commit's) — and counted against both commits. 0 where it
/// stood on `tip`, and where no reflog says (`core.logAllRefUpdates` off,
/// which keeps nothing of such a commit either).
///
/// Only of a move that moved the branch: onto the commit it stands on, git
/// writes no line (measured on 2.55, both), and the newest one there is an
/// earlier write's — an amend's, whose replaced commit is no news.
pub async fn written_over(
    executor: &GitExecutor,
    workdir: &Path,
    local: &str,
    tip: Oid,
    onto: Oid,
    cancel: &CancellationToken,
) -> Result<u32, GitError> {
    let own = format!("refs/heads/{local}");
    let read = GitCommand::new()
        .cwd(workdir)
        .args([
            "log",
            "--walk-reflogs",
            "--ignore-missing",
            "--max-count=64",
            "--format=%H",
        ])
        .arg(&own)
        .arg("--");
    let out = executor.run(read, cancel).await?;
    let text = out.stdout_utf8();
    let mut values = text.lines().skip_while(|value| *value != onto.to_hex());
    let before = match (values.next(), values.next()) {
        (Some(_), Some(before)) if before != tip.to_hex() => before.to_string(),
        _ => return Ok(0),
    };
    let count = GitCommand::new()
        .cwd(workdir)
        .args(["rev-list", "--count"])
        .arg(&before)
        .arg("--not")
        .arg(tip.to_hex())
        .arg(onto.to_hex())
        .arg("--");
    let counted = executor.run(count, cancel).await?;
    counted
        .stdout_utf8()
        .trim()
        .parse()
        .map_err(|_| GitError::UnexpectedOutput {
            command: format!("git rev-list --count {before} --not …"),
            message: "a count was expected".to_string(),
        })
}

/// What a reset does to the index and the working tree once the branch
/// itself has moved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResetMode {
    /// Branch only. Whatever the commits left behind changed stays in the
    /// index, on top of anything staged already.
    Soft,
    /// Branch and index. Every file keeps the content it has on disk;
    /// none of it is staged any more.
    Mixed,
    /// Branch, index and working tree. Uncommitted work is destroyed —
    /// git kept no copy of it to restore.
    Hard,
}

impl ResetMode {
    fn flag(self) -> &'static str {
        match self {
            ResetMode::Soft => "--soft",
            ResetMode::Mixed => "--mixed",
            ResetMode::Hard => "--hard",
        }
    }
}

/// Moves the ref HEAD is on (the current branch) to `rev`: an object id, or
/// `HEAD`, which leaves the ref where it is.
///
/// No `--end-of-options` (the minimum git refuses it in `reset` — see
/// [`crate::version::MINIMUM_GIT`]), so a caller with any other *name*
/// resolves it first with `rev-parse --end-of-options`. The `--` after the
/// rev, with no path behind it, keeps the mode form.
///
/// Not a way out of an operation in progress, though git runs it over one and
/// says nothing: the marker of a merge, a pick or a revert goes, and a rebase
/// goes on from where HEAD was put (`Soft` alone is refused, in a merge and
/// over unmerged paths). `TreeWrite::Reset` is turned down there. The one call
/// over a standing operation wants that drop (`sequencer::run::put_back`):
/// `Hard` onto `HEAD` takes a refused pick's changes and its
/// `CHERRY_PICK_HEAD` before the rebase is ended.
pub async fn reset(
    executor: &GitExecutor,
    workdir: &Path,
    rev: &str,
    mode: ResetMode,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["reset", "--quiet", mode.flag(), rev, "--"]);
    executor.run(cmd, cancel).await.map(drop)
}

/// Creates a branch at `start_point` (HEAD when `None`), optionally
/// switching to it.
pub async fn create(
    executor: &GitExecutor,
    workdir: &Path,
    name: &str,
    start_point: Option<&str>,
    switch_to: bool,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let cmd = GitCommand::new().cwd(workdir);
    let cmd = if switch_to {
        cmd.args(["switch", "--create", name])
    } else {
        cmd.args(["branch", "--", name])
    };
    let cmd = match start_point {
        Some(start) => cmd.arg(start),
        None => cmd,
    };
    executor.run(cmd, cancel).await.map(drop)
}

/// Deletes a local branch. `force` maps to `-D` (drops unmerged work);
/// without it git refuses to delete an unmerged branch itself.
///
/// Both spellings are the delete row's chip, so the menu and the command
/// log read the same (`-D` is what git's own refusal hint suggests).
pub async fn delete(
    executor: &GitExecutor,
    workdir: &Path,
    name: &str,
    force: bool,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let flag = if force { "-D" } else { "--delete" };
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["branch", flag, "--", name]);
    executor.run(cmd, cancel).await.map(drop)
}

/// Renames a local branch. `force` allows overwriting an existing name.
///
/// A refusal is a report, under a name box that stays open
/// ([`crate::report::rename_refused`]; デザイン規約 §答えの要らない報せ).
/// git moves the ref first and the branch's config section and the
/// worktrees' HEADs after it, dying on a failure there with the ref already
/// moved — so a failure is checked against the refs, whatever the message
/// says ([`crate::report::rename_unfinished`]).
pub async fn rename(
    executor: &GitExecutor,
    workdir: &Path,
    from: &str,
    to: &str,
    force: bool,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let flag = if force { "-M" } else { "-m" };
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["branch", flag, "--", from, to]);
    let command = cmd.describe();
    let out = executor.run_unchecked(cmd, cancel).await?;
    if out.code == 0 {
        return Ok(());
    }
    let moved = !has_branch(executor, workdir, from, cancel).await?
        && has_branch(executor, workdir, to, cancel).await?;
    if moved {
        return Err(crate::report::rename_unfinished(to, command, &out));
    }
    Err(crate::report::rename_refused(from, command, &out))
}

/// Whether `refs/heads/<name>` is there (`rev-parse --verify` exit 1 = not).
pub(crate) async fn has_branch(
    executor: &GitExecutor,
    workdir: &Path,
    name: &str,
    cancel: &CancellationToken,
) -> Result<bool, GitError> {
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["rev-parse", "--verify", "--quiet", "--end-of-options"])
        .arg(format!("refs/heads/{name}"))
        .answers_by_code(1);
    Ok(executor.run_unchecked(cmd, cancel).await?.code == 0)
}

/// Records which remote branch a local one is measured against
/// (`branch.<name>.remote` / `.merge`).
///
/// `branch --set-upstream-to` when the remote-tracking ref is here
/// (`ref_is_here`); git refuses a name it has no ref for (`fatal: the
/// requested upstream branch … does not exist`, exit 128), so otherwise the
/// pair is written with `config` (the UI takes such a name: `UpstreamFlow.qml`),
/// `.remote` first: a `.merge` alone is read against the default remote, a
/// `.remote` alone is no upstream. A branch here as the upstream (remote
/// `.`) has no remote-tracking ref and goes the second way.
///
/// git can reach that state itself (2.55): `status --porcelain=v2` gives
/// `branch.upstream` with no `branch.ab` (`WorktreeStatus::upstream_counts` none) and
/// `%(upstream:track)` gives `[gone]`. `push_spec` then builds
/// `<local>:refs/heads/<branch>` as recorded and makes it, and the counts
/// start once the tracking ref comes. A bare `git push` would not
/// (`push.default=simple` refuses a different name with `fatal: The upstream
/// branch … does not match`); the app always sends an explicit refspec. Net:
/// `upstream_integration::an_upstream_the_next_push_has_to_make_is_recorded_all_the_same`.
///
/// The flag takes the full refname: the `origin/main` shorthand is
/// ambiguous, and refused, when a local branch has that name.
///
/// A branch checked out in another worktree takes it (unlike delete).
pub async fn set_upstream(
    executor: &GitExecutor,
    workdir: &Path,
    name: &str,
    target: &crate::remote::RemoteBranch,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let upstream = target.tracking_ref();
    if ref_is_here(executor, workdir, upstream.as_str(), cancel).await? {
        let cmd = GitCommand::new().cwd(workdir).args([
            "branch",
            &format!("--set-upstream-to={upstream}"),
            "--end-of-options",
            name,
        ]);
        return executor.run(cmd, cancel).await.map(drop);
    }
    for (key, value) in [
        (format!("branch.{name}.remote"), target.remote.clone()),
        (format!("branch.{name}.merge"), target.head_ref()),
    ] {
        let cmd = GitCommand::new()
            .cwd(workdir)
            .args(["config", "--local", &key, &value]);
        executor.run(cmd, cancel).await?;
    }
    Ok(())
}

/// Whether a branch took the upstream it was set to ([`track`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tracking {
    /// `branch.<local>.remote` / `.merge` name the reading's owner now.
    Set,
    /// git set up no tracking, writing nothing — any 128 but a lock: no
    /// one remote's refspecs fetch into the reading (measured on 2.55,
    /// `cannot set up tracking information; starting point … is not a
    /// branch` where none does, `not tracking: ambiguous information for
    /// ref` where two do), or the reading went between the move and this
    /// (`the requested upstream branch … does not exist`).
    ///
    /// Those are what it stands for, not all it holds: git dies with the
    /// same 128 over a configuration file it cannot read, or a branch
    /// changed from outside since it was made. Neither is told apart, on
    /// purpose (user decision — ask before changing): git's words are in the
    /// log either way, and a list of every refusal, or a second git to ask
    /// why, costs more than these are worth.
    Refused,
}

/// Sets the local branch `local` to track the reading `reading`, git
/// deciding whose it is (`branch --set-upstream-to`, which reads the
/// remotes' refspecs as `--track` does). The full refname: the short name
/// is ambiguous, and refused, beside a local branch of that name. A lock
/// another git holds is a failure, not git's answer.
pub async fn track(
    executor: &GitExecutor,
    workdir: &Path,
    local: &str,
    reading: &crate::remote::TrackingRef,
    cancel: &CancellationToken,
) -> Result<Tracking, GitError> {
    let cmd = GitCommand::new()
        .cwd(workdir)
        .answers_by_code(128)
        .except_when_it_says(crate::relied_messages::LOCK_TAKEN)
        .args(["branch", &format!("--set-upstream-to={reading}")])
        .args(["--end-of-options", local]);
    let out = executor.run_unchecked(cmd, cancel).await?;
    if out.code == 0 {
        return Ok(Tracking::Set);
    }
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    if out.code != 128 || crate::relied_messages::LOCK_TAKEN.found_in(&stderr) {
        return Err(out.failed());
    }
    Ok(Tracking::Refused)
}

/// Takes `branch.<name>.merge` and `.remote` out of this repository's own
/// config file — what a branch was measured against is gone. The caller
/// has read both keys there.
///
/// The keys by name, not `branch --unset-upstream <name>`: that resolves
/// `HEAD` to the branch checked out, so a `[branch "HEAD"]` section would
/// cost the current branch its upstream. git counts an upstream only with
/// both keys (`remote.c` `set_merge` drops a merge without a remote), so a
/// stop between the two leaves none either way. A key not in this file is
/// git's to refuse (`--unset-all` exits 5), and the write fails as it said.
/// `branch.<name>.pushRemote` stays: it names a remote, not a branch over
/// there.
pub async fn unset_upstream(
    executor: &GitExecutor,
    workdir: &Path,
    name: &str,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    for field in ["merge", "remote"] {
        let key = format!("branch.{name}.{field}");
        let cmd = GitCommand::new()
            .cwd(workdir)
            .args(["config", "--local", "--unset-all", &key]);
        executor.run(cmd, cancel).await?;
    }
    Ok(())
}

/// Whether this repository holds `full`, which decides the two paths of
/// [`set_upstream`].
async fn ref_is_here(
    executor: &GitExecutor,
    workdir: &Path,
    full: &str,
    cancel: &CancellationToken,
) -> Result<bool, GitError> {
    let cmd = GitCommand::new().cwd(workdir).answers_by_code(1).args([
        "rev-parse",
        "--verify",
        "--quiet",
        "--end-of-options",
        full,
    ]);
    Ok(executor.run_unchecked(cmd, cancel).await?.code == 0)
}

/// True when every commit of `rev` is already reachable from `into`.
///
/// This is what makes deleting a branch safe; the UI asks before offering
/// the forced delete.
pub async fn is_merged_into(
    executor: &GitExecutor,
    workdir: &Path,
    rev: &str,
    into: &str,
    cancel: &CancellationToken,
) -> Result<bool, GitError> {
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["merge-base", "--is-ancestor", rev, into])
        .answers_by_code(1);
    let out = executor.run_unchecked(cmd, cancel).await?;
    match out.code {
        0 => Ok(true),
        1 => Ok(false),
        _ => Err(out.failed()),
    }
}

/// The name the local branch `branch` was renamed from, read off the newest
/// line of its reflog: `git branch -m` writes `Branch: renamed
/// refs/heads/<old> to refs/heads/<new>` there (libgit2 writes `branch:`), a
/// branch made on a commit only `branch: Created from …`. `None` where that
/// line says anything else, and where the branch keeps no reflog
/// (`core.logAllRefUpdates` off, a bare repository's default) or has gone
/// since the listing (`--ignore-missing`). One process per branch asked:
/// the caller asks only the names a rename could have left
/// (`session::renames`).
pub async fn renamed_from(
    executor: &GitExecutor,
    workdir: &Path,
    branch: &str,
    cancel: &CancellationToken,
) -> Result<Option<String>, GitError> {
    let reference = format!("refs/heads/{branch}");
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args([
            "log",
            "--walk-reflogs",
            "-1",
            "--ignore-missing",
            "--format=%gs",
        ])
        .arg(&reference)
        .arg("--");
    let out = executor.run(cmd, cancel).await?;
    Ok(renamed_in(out.stdout_utf8().trim_end(), &reference))
}

/// The old name the reflog line `said` says `reference` was renamed from.
/// Names hold no space (git-check-ref-format), so the words between the two
/// refs cut the line.
fn renamed_in(said: &str, reference: &str) -> Option<String> {
    let lead = crate::relied_messages::BRANCH_RENAMED.text();
    // libgit2 writes the line without the capital.
    if !said.get(..lead.len())?.eq_ignore_ascii_case(lead) {
        return None;
    }
    let (old, to) = said
        .get(lead.len()..)?
        .split_once(crate::relied_messages::BRANCH_RENAMED_TO.text())?;
    // not git's words: the ref namespace both branches are named in
    let old = old.strip_prefix("refs/heads/")?;
    (to == reference).then(|| old.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rename_line_names_the_old_branch_in_either_spelling() {
        let git = "Branch: renamed refs/heads/topic to refs/heads/feature/topic";
        let libgit2 = "branch: renamed refs/heads/topic to refs/heads/feature/topic";
        assert_eq!(
            renamed_in(git, "refs/heads/feature/topic").as_deref(),
            Some("topic")
        );
        assert_eq!(
            renamed_in(libgit2, "refs/heads/feature/topic").as_deref(),
            Some("topic")
        );
    }

    #[test]
    fn any_other_line_is_no_rename() {
        let to = "refs/heads/topic";
        for note in [
            "branch: Created from HEAD",
            "Branch: copied refs/heads/main to refs/heads/topic",
            "commit: renamed refs/heads/main to refs/heads/topic",
            "Branch: renamed refs/heads/main to refs/heads/other",
            "",
        ] {
            assert_eq!(renamed_in(note, to), None, "{note}");
        }
    }

    // Messages git prints under LC_ALL=C (the integration tests prove the
    // installed git still says them).

    #[test]
    fn tracked_collisions_are_worth_another_go() {
        let stderr = "error: Your local changes to the following files would \
                      be overwritten by checkout:\n\ta.txt\nPlease commit your \
                      changes or stash them before you switch branches.\nAborting";
        assert!(work_is_in_the_way(stderr));
    }

    #[test]
    fn untracked_collisions_are_too() {
        let plain = "error: The following untracked working tree files would \
                     be overwritten by checkout:\n\tc.txt\nPlease move or remove \
                     them before you switch branches.\nAborting";
        let merging = "error: Untracked working tree file 'c.txt' would be \
                       overwritten by merge.";
        assert!(work_is_in_the_way(plain));
        assert!(
            work_is_in_the_way(merging),
            "the merging path names one file at a time"
        );
    }

    #[test]
    fn every_other_failure_stays_an_error() {
        for stderr in [
            "fatal: invalid reference: nope",
            "error: you need to resolve your current index first\na.txt: needs merge",
            "fatal: cannot continue with staged changes in the following files:\na.txt",
            "fatal: cannot switch branch while cherry-picking\nConsider \
             \"git cherry-pick --quit\" or \"git worktree add\".",
        ] {
            assert!(!work_is_in_the_way(stderr), "{stderr}");
        }
    }

    /// A `--` with no path after it, and no `--end-of-options` ([`reset`]).
    #[tokio::test]
    async fn a_reset_names_its_mode_and_the_revision_with_no_path_after() {
        let (exec, asked) = crate::refusing::git();
        let cancel = CancellationToken::new();
        for mode in [ResetMode::Soft, ResetMode::Mixed, ResetMode::Hard] {
            reset(
                &exec,
                &crate::refusing::nowhere(),
                "0123abcd",
                mode,
                &cancel,
            )
            .await
            .expect_err("there is no git here to reset with");
        }
        assert_eq!(
            asked.displays(),
            [
                "git reset --quiet --soft 0123abcd --",
                "git reset --quiet --mixed 0123abcd --",
                "git reset --quiet --hard 0123abcd --",
            ]
        );
    }

    /// The start point, when there is one, comes after the name.
    #[tokio::test]
    async fn a_new_branch_is_made_with_branch_or_moved_onto_with_switch_create() {
        let (exec, asked) = crate::refusing::git();
        let cancel = CancellationToken::new();
        let workdir = crate::refusing::nowhere();
        for (start, switch_to) in [(None, false), (Some("0123abcd"), true)] {
            create(&exec, &workdir, "topic", start, switch_to, &cancel)
                .await
                .expect_err("there is no git here to branch with");
        }
        assert_eq!(
            asked.displays(),
            ["git branch -- topic", "git switch --create topic 0123abcd"]
        );
    }
}
