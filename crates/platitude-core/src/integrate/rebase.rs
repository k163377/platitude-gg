//! `git rebase`, and the refusal a stash gets past.

use std::path::Path;

use tokio_util::sync::CancellationToken;

use super::opstate;
use crate::branch::OverWork;
use crate::error::GitError;
use crate::process::{GitCommand, GitExecutor, Trace};
use crate::relied_messages;

/// How a rebase runs. No autostash field, on purpose: every rebase over a
/// dirty tree goes through the session's own carry, which gives staged
/// work back staged (`session::build::carry_across`). No `--update-refs`
/// field either: every rebase moves the current branch alone, as git does
/// by default, and a branch standing in the range stays on the old commits
/// (user decision — ask before changing; デザイン規約 §履歴を合流させる
/// 「既定のフラグ」). A person's own `rebase.updateRefs` is theirs.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RebaseOptions {
    /// `--onto <newbase>`: transplant onto something other than `upstream`.
    pub onto: Option<String>,
    /// `--root`: replay from the first commit; `upstream` is left off, as
    /// the first commit has no parent to name.
    pub root: bool,
    /// What the session's carry does over a dirty tree — its own word at
    /// each attempt, never a menu's.
    pub over_work: OverWork,
}

/// What a rebase did; the plain one and the driven one in
/// [`crate::sequencer`] answer alike (git refuses both over a dirty tree in
/// the same words).
#[derive(Debug)]
pub enum RebaseOutcome {
    /// git took the rebase through to the end.
    Done,
    /// git refused before touching anything because uncommitted work is in
    /// the way. Carries the refusal: the caller retries through a stash
    /// (`RepoSession`'s carry), and a second refusal has to say why in
    /// git's own words.
    Blocked(GitError),
    /// git stopped part-way and left the rebase standing — not a failure
    /// (user decision — ask before changing); the carried work waits in the
    /// stash until the operation is over
    /// (デザイン規約 §未コミット変更がある状態で履歴を書き換える).
    /// Becomes [`super::Landing`] after the carry
    /// (`session::build::rewrite_carrying`): `Blocked` keeps it out of
    /// `Landing` until then.
    Stopped,
}

/// `git rebase <upstream>`.
///
/// A dirty tree is answered and the caller carries the work across itself:
/// `--autostash` restores staged work as unstaged
/// (デザイン規約 §未コミット変更がある状態で履歴を書き換える).
pub async fn rebase(
    executor: &GitExecutor,
    workdir: &Path,
    upstream: &str,
    options: &RebaseOptions,
    cancel: &CancellationToken,
) -> Result<RebaseOutcome, GitError> {
    // Exit 1 is an answer — a stop, or work in the way the caller goes round;
    // 128 stays a failure (rules/core.md「終了コードで答える問い合わせは」).
    let refused: fn(&str, &Trace) -> bool = match options.over_work {
        OverWork::GoesRound => |said, _| turned_down(said),
        OverWork::Refused => |said, _| turned_down(said) || work_is_in_the_way(said),
    };
    let cmd = rebase_command(workdir, upstream, options, None)
        .answers_by_code(1)
        .except_when(refused);
    let result = executor.run(cmd, cancel).await.map(drop);
    landed(executor, workdir, result, cancel).await
}

/// Whether a rebase's exit 1 is something turning it down rather than a
/// stop, for its row in the log ([`GitCommand::except_when`]): the
/// `pre-rebase` hook (`error:` and exit 1 from 2.47 — the code a stop
/// answers with — `fatal:` and 128 before), untracked files its first
/// checkout would overwrite (unpack-trees' words, then `could not detach
/// HEAD`; exit 1, nothing moved), a lock another git held. A stop's words
/// are the reader's to read on the band; these are what the log has to
/// show. Read off git's own diagnostics, as [`landed`] reads them
/// (`relied_messages::diagnostics`): a stop prints the subject of the commit
/// it stopped on, which may hold any of these words.
pub(crate) fn turned_down(said: &str) -> bool {
    relied_messages::PRE_REBASE_REFUSED.diagnosed_in(said)
        || relied_messages::UNTRACKED_IN_THE_WAY.diagnosed_in(said)
        || lock_named(said)
}

/// Whether a rebase met another git's lock ([`crate::report::lock_taken`]),
/// the lock named in a diagnostic of git's own.
pub(crate) fn lock_named(said: &str) -> bool {
    relied_messages::LOCK_TAKEN.diagnosed_in(said) && crate::report::lock_taken(said)
}

/// Sorts a rebase's result into [`RebaseOutcome`], shared by the plain
/// rebase above and the driven one in [`crate::sequencer`].
///
/// Exit 1 is both the refusal a stash gets past (told by its wording) and
/// the stop (told by `rebase-merge` / `rebase-apply` left standing); this
/// is the one place either is decided. The code is read as well as the
/// marker: a rebase asked for while another is in progress exits 128 with
/// `rebase-merge` there (measured on 2.55: only the refusal and the stop
/// are 1, an upstream git cannot read is 128 too), and the marker alone
/// would hide git's reason. A read that fails answers "not a stop", so
/// git's own words reach the screen. Held by `integrate_integration::rebase`
/// and `session_integration::carry_rewrite`.
///
/// Exit 0 is not always Done: an `edit` stop exits 0 with the marker
/// standing (measured on 2.55,
/// `an_edit_stop_says_so_and_names_the_commit_it_sits_on`).
///
/// The `pre-rebase` hook's no is a report
/// ([`crate::report::ReportKind::RewritePreRebase`]): nothing moved, and
/// only the hook's words — the log's — say why.
pub(crate) async fn landed(
    executor: &GitExecutor,
    workdir: &Path,
    result: Result<(), GitError>,
    cancel: &CancellationToken,
) -> Result<RebaseOutcome, GitError> {
    let Err(error) = result else {
        // Unlike the exit-1 branch, a failed probe travels: "Done" over a
        // rebase an `edit` stop may have left standing would say it ended,
        // where git waits on the reader.
        return match opstate::detect(executor, workdir, cancel).await {
            Ok(state) if state.rebasing => Ok(RebaseOutcome::Stopped),
            Ok(_) => Ok(RebaseOutcome::Done),
            Err(probe) => Err(probe),
        };
    };
    let GitError::Failed {
        command,
        code,
        stderr,
    } = error
    else {
        return Err(error);
    };
    if work_is_in_the_way(&stderr) {
        return Ok(RebaseOutcome::Blocked(GitError::Failed {
            command,
            code,
            stderr,
        }));
    }
    if relied_messages::PRE_REBASE_REFUSED.diagnosed_in(&stderr) {
        return Err(crate::report::rewrite_refused(
            crate::report::ReportKind::RewritePreRebase,
            command,
            code,
            stderr,
        ));
    }
    if code == 1
        && opstate::detect(executor, workdir, cancel)
            .await
            .is_ok_and(|state| state.rebasing)
    {
        return Ok(RebaseOutcome::Stopped);
    }
    Err(GitError::Failed {
        command,
        code,
        stderr,
    })
}

/// Whether git's refusal is the "commit or stash them" one it gives
/// before touching anything, which a stash gets past.
///
/// Reads human-facing output under the same exception [`crate::branch`]
/// takes for `switch`: git has no machine-readable "why will you not
/// rebase", and the answer decides whether a retry is worth it (`LC_ALL=C`
/// pins the wording). The two wordings are the halves of git's clean-tree
/// check, identical for plain and interactive rebases. Untracked files are
/// not in the way, so nothing is stashed for them.
///
/// The check's words alone are not enough: git runs it again after each
/// `exec` line, and stops there in the same words with the rebase standing —
/// a reword whose `pre-commit` hook wrote over a file. Only the one before
/// anything moved goes on to say `commit or stash them`.
///
/// Anything unrecognised is `false` and travels on as an ordinary error:
/// a reworded message costs the retry only.
pub(crate) fn work_is_in_the_way(said: &str) -> bool {
    relied_messages::REBASE_OVER_CHANGES.diagnosed_in(said)
        && relied_messages::COMMIT_OR_STASH.diagnosed_in(said)
}

/// Why a standing rebase is standing: an `edit` stop leaves the tree as
/// clean as a stop over an emptied commit, and only this read tells them
/// apart (デザイン規約 §フル interactive rebase). Default where nothing is
/// standing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RebaseStop {
    /// Stopped on purpose at an `edit` step (HEAD on the applied commit, to
    /// be amended); git marks it by leaving `rebase-merge/amend`.
    pub editing: bool,
    /// The commit the stop left HEAD on, full hex — the amend marker's
    /// contents (git's `intend_to_amend`): both the commit the exit card
    /// names and the one the amend aims at. Empty where the file could not
    /// be read.
    ///
    /// Not `rebase-merge/stopped-sha`: that names the todo's commit, which
    /// a reword, squash or reorder ahead of the `edit` step leaves out of
    /// the history (measured on 2.55,
    /// `an_edit_stop_after_a_reword_names_the_replayed_commit_not_the_todos`).
    /// A todo of picks alone shows no difference, so a test of one proves
    /// nothing here.
    pub oid: String,
}

/// Reads why the standing rebase stopped and how far it got, without a
/// process — it runs once per status tick for the life of a stop. Only
/// worth asking while [`opstate::detect_at`] says one is standing; with
/// none, everything comes back default. `git_dir` as for
/// [`rebase_progress`].
///
/// Progress reads both backends; the stop's reason reads only the merge
/// side — the apply backend has no `edit` to stop at.
#[must_use]
pub fn rebase_standing(git_dir: &Path) -> (Option<crate::conflict::Progress>, RebaseStop) {
    // A marker there but unreadable still says `editing` — it errs toward
    // holding `--skip` back (`skip_is_free`): one tick of `editing: false`
    // turns the exit card's `--skip` from a counted press back into a plain
    // click, and that click takes the stopped commit away. Progress, on the
    // other hand, is dropped when unreadable: a stale N/M reads as progress.
    let amend = git_dir.join("rebase-merge/amend");
    let editing = amend.exists();
    let oid = std::fs::read_to_string(&amend)
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    (rebase_progress(git_dir), RebaseStop { editing, oid })
}

/// How far the standing rebase has got — for a replay still running too,
/// whose number the screen counts out several times a second. `git_dir` is
/// the worktree's own git directory as `repo::open` resolved it (linked
/// worktrees included), which is where its rebase state lives.
///
/// `None` both for no standing rebase and for unreadable files: either way
/// there is nothing to count yet.
#[must_use]
pub fn rebase_progress(git_dir: &Path) -> Option<crate::conflict::Progress> {
    let count = |rel: &str| -> Option<u32> {
        std::fs::read_to_string(git_dir.join(rel))
            .ok()?
            .trim()
            .parse()
            .ok()
    };
    for (current, total) in [
        ("rebase-merge/msgnum", "rebase-merge/end"),
        ("rebase-apply/next", "rebase-apply/last"),
    ] {
        if let (Some(current), Some(total)) = (count(current), count(total))
            && total > 0
        {
            return Some(crate::conflict::Progress { current, total });
        }
    }
    None
}

/// Builds a rebase command; `todo_editor` turns it into an interactive one
/// driven by that `GIT_SEQUENCE_EDITOR` (see [`crate::sequencer`]).
pub(crate) fn rebase_command(
    workdir: &Path,
    upstream: &str,
    options: &RebaseOptions,
    todo_editor: Option<&str>,
) -> GitCommand {
    let mut cmd = GitCommand::new().cwd(workdir).arg("rebase");
    if let Some(editor) = todo_editor {
        // `--no-rebase-merges` pins off `rebase.rebaseMerges`: the editor
        // keeps the lines git put in (`sequencer::merge_todo`), so its
        // `label onto` / `reset onto` (`reset [new root]` under `--root`)
        // would travel into the plan and replay a shape nobody composed.
        // Driven form only — a plain rebase leaves the config the person's
        // own. Nets: `tests::only_the_driven_rebase_pins_rebase_merges_off`,
        // and git's side at the minimum too in `integrate_integration::todo`
        // (`a_plan_runs_whole_with_rebase_merges_set_in_the_config`).
        cmd = cmd
            .args(["--interactive", "--no-rebase-merges"])
            .env("GIT_SEQUENCE_EDITOR", editor);
    }
    // `--no-autostash` pins off `rebase.autoStash`: git would stash a dirty
    // tree itself and restore it with a plain apply, ahead of the carry
    // that keeps the staged half staged (`session::build`).
    cmd = cmd.arg("--no-autostash");
    if let Some(onto) = &options.onto {
        cmd = cmd.args(["--onto", onto]);
    }
    if options.root {
        cmd = cmd.arg("--root");
    } else {
        cmd = cmd.args(["--", upstream]);
    }
    cmd
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Word for word as git writes them; `integrate_integration` runs both
    /// for real, plain and interactive.
    #[test]
    fn the_two_refusals_a_stash_gets_past() {
        assert!(work_is_in_the_way(
            "error: cannot rebase: You have unstaged changes.\n\
             error: Please commit or stash them."
        ));
        assert!(work_is_in_the_way(
            "error: cannot rebase: Your index contains uncommitted changes.\n\
             error: Please commit or stash them."
        ));
        assert!(work_is_in_the_way(
            "error: cannot rebase: You have unstaged changes.\n\
             error: additionally, your index contains uncommitted changes.\n\
             error: Please commit or stash them."
        ));
    }

    /// Anything else is an ordinary failure: a stash would not help, and
    /// retrying would rebase over a repository git has already touched.
    #[test]
    fn a_stopped_rebase_is_not_a_refusal() {
        assert!(!work_is_in_the_way(
            "error: could not apply 36726c1... c3\n\
             hint: Resolve all conflicts manually"
        ));
        assert!(!work_is_in_the_way(
            "fatal: It seems that there is already a rebase-merge directory"
        ));
        assert!(!work_is_in_the_way(
            "error: cannot rebase onto multiple branches"
        ));
        assert!(!work_is_in_the_way(""));
        // After an `exec` line that left the tree dirty, the rebase standing.
        assert!(!work_is_in_the_way(
            "Rebasing (1/2)\rRebasing (2/2)\rExecuting: git commit --amend\n\
             error: cannot rebase: You have unstaged changes.\n\
             warning: execution succeeded: git commit --amend\n\
             but left changes to the index and/or the working tree.\n\
             Commit or stash your changes, and then run"
        ));
    }

    /// What turns a rebase down, as each release writes it and wherever it
    /// lands: after the progress, which ends in a CR alone, and after a
    /// hook's words with no newline to end them.
    #[test]
    fn a_rebase_turned_down_is_told_by_gits_own_diagnostics() {
        for said in [
            "fatal: The pre-rebase hook refused to rebase.",
            "error: The pre-rebase hook refused to rebase.",
            "no rebases on mainerror: The pre-rebase hook refused to rebase.",
            "error: The following untracked working tree files would be overwritten by \
             checkout:\n\told.txt\nAborting\nerror: could not detach HEAD",
            "error: Unable to create 'C:/t/.git/index.lock': File exists.",
            "Rebasing (1/1)\rfatal: cannot lock ref 'HEAD': Unable to create \
             '/t/.git/HEAD.lock': File exists.",
            "error: update_ref failed for ref 'HEAD': cannot lock references",
        ] {
            assert!(turned_down(said), "{said}");
        }
    }

    /// The subject of the commit a replay stopped on stands on two of git's
    /// lines, whatever words it is made of.
    #[test]
    fn a_stop_is_not_turned_down_by_its_commits_subject() {
        for subject in [
            "The pre-rebase hook refused to rebase.",
            "error: The pre-rebase hook refused to rebase.",
            "untracked working tree files would be overwritten by checkout",
            "Unable to create '.git/index.lock': File exists.",
            "fatal: cannot lock references",
            "cannot rebase: You have unstaged changes. Please commit or stash them.",
            "error: cannot rebase: You have unstaged changes. Please commit or stash them.",
        ] {
            let said = format!(
                "Rebasing (1/1)\rerror: could not apply 590489f... {subject}\n\
                 hint: Resolve all conflicts manually, mark them as resolved with\n\
                 Could not apply 590489f... # {subject}"
            );
            assert!(!turned_down(&said), "{said}");
            assert!(!work_is_in_the_way(&said), "{said}");
        }
    }

    #[test]
    fn only_the_driven_rebase_pins_rebase_merges_off() {
        let options = RebaseOptions::default();
        let driven =
            rebase_command(Path::new("repo"), "upstream", &options, Some("editor")).describe();
        assert!(driven.contains("--interactive"), "{driven}");
        assert!(driven.contains("--no-rebase-merges"), "{driven}");
        let plain = rebase_command(Path::new("repo"), "upstream", &options, None).describe();
        assert!(!plain.contains("rebase-merges"), "{plain}");
    }

    /// `--no-autostash` on both forms: the stash a dirty tree goes round
    /// through is the session's (`session::build::carry_across`), and git's
    /// own `rebase.autoStash` would put it back with a plain `apply`. Git
    /// alone reads the flag, so the command line is where it is pinned;
    /// what git does with its own autostash is `carry_rewrite::periodic`'s.
    #[test]
    fn every_rebase_pins_autostash_off() {
        let options = RebaseOptions::default();
        for editor in [Some("editor"), None] {
            let described =
                rebase_command(Path::new("repo"), "upstream", &options, editor).describe();
            assert!(described.contains("--no-autostash"), "{described}");
        }
    }

    /// Neither `--update-refs` nor `--no-update-refs`, on either form: git's
    /// default moves the current branch alone, and a person's own
    /// `rebase.updateRefs` stays theirs (gitの扱い.md §釘付けない物). What git
    /// does under the setting is `integrate_integration::todo`'s.
    #[test]
    fn a_rebase_leaves_update_refs_to_git() {
        let options = RebaseOptions::default();
        for editor in [Some("editor"), None] {
            let described =
                rebase_command(Path::new("repo"), "upstream", &options, editor).describe();
            assert!(!described.contains("update-refs"), "{described}");
        }
    }
}
