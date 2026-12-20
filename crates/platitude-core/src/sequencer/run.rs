//! Running the rebase: the helper that installs the todo list, and the
//! messages the reword `exec` lines read while git replays.
//!
//! The plan goes in on the rebase's stdin, which git hands its sequence
//! editor as it is (`launch_specified_editor` touches no stdin, and
//! `start_command` passes the parent's on — v2.43.0 `editor.c` /
//! `run-command.c`, on Windows as `fhin`): nothing of it is put down. The
//! `exec` lines' children are handed the same stdin, at its end by then,
//! and so is a `core.fsmonitor` hook git runs before the editor
//! (`query_fsmonitor_hook` → `capture_command`, `fsmonitor.c`); hooks
//! proper get none (`hook.c`).
//!
//! What reaches the helper can be a part: off Windows a stopped run ends
//! git alone (`process::family`), and the helper reads on to the end the
//! stop then gives it; an application gone mid-send closes its end with git
//! still running; a hook that read stdin would have eaten its head. A plan
//! cut at a line would drop the commits after it in silence, so the plan
//! goes with its length ([`framed`]) and the helper installs only a whole
//! one ([`unframed`]).
//!
//! A message is read when its `exec` line runs, which can be a later
//! `--continue` in another process — after this application was closed, or
//! from another git. So it is put down in the rebase's own state folder,
//! by the helper, once git has made that folder: git takes the folder away
//! whenever the rebase ends, run to the end, aborted or quit, whoever ends
//! it, and the message goes with it. Nothing here removes one, so nothing
//! another run is still to read can go.

use std::io::Write;
use std::path::{Path, PathBuf};

use tokio_util::sync::CancellationToken;

use crate::branch::OverWork;
use crate::commit::normalized;
use crate::error::GitError;
use crate::integrate::{RebaseOptions, RebaseOutcome, rebase_command, work_is_in_the_way};
use crate::oid::Oid;
use crate::process::{GitCommand, GitExecutor, Trace};
use crate::repo::RepoInfo;
use crate::report;

use super::todo::{RebaseStep, TodoAction, TodoLine, render_todo};

/// Argument that puts the helper into todo-editor mode. It reads the plan
/// on stdin, and git appends the todo path.
pub const TODO_EDITOR_FLAG: &str = "--todo-editor";

/// Name of the helper executable, which ships beside the application.
pub const HELPER_NAME: &str = "pgg-todo-editor";

/// git's state folder of an interactive rebase, under the worktree's own
/// git directory: where the todo the helper is handed lives.
const STATE_DIR: &str = "rebase-merge";

/// Where, in the plan, each reword's message starts: after the todo, one
/// to a reword in the order of their `exec` lines. A todo holds none, and
/// a message that does is refused before the plan is made.
const MESSAGE_MARK: char = '\0';

/// The file in the rebase's state folder the `n`-th reword's `exec` line
/// reads (from 1).
fn message_name(n: usize) -> String {
    format!("platitude-reword-{n}")
}

/// Locates the helper next to the running executable (packaging must keep
/// the two together).
pub fn helper_path() -> std::io::Result<PathBuf> {
    let binary = std::env::current_exe()?;
    let dir = binary.parent().ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "the running executable has no directory",
        )
    })?;
    helper_in(dir)
}

pub fn helper_in(dir: &Path) -> std::io::Result<PathBuf> {
    let helper = dir.join(format!("{HELPER_NAME}{}", std::env::consts::EXE_SUFFIX));
    if !helper.is_file() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!("{HELPER_NAME} is missing from {}", dir.display()),
        ));
    }
    Ok(helper)
}

/// Runs `git rebase --interactive` with `steps` as the todo list.
///
/// `helper` is the executable that understands [`TODO_EDITOR_FLAG`] —
/// normally [`HELPER_NAME`] found by [`helper_path`] beside the app.
pub async fn rebase_interactive(
    executor: &GitExecutor,
    repo: &RepoInfo,
    upstream: &str,
    steps: &[RebaseStep],
    options: &RebaseOptions,
    helper: &Path,
    cancel: &CancellationToken,
) -> Result<RebaseOutcome, GitError> {
    if steps.is_empty() {
        return Ok(RebaseOutcome::Done);
    }
    // All drops is fine onto an upstream; under `--root` git would leave the
    // branch on its made-up placeholder (empty tree, no message). Widening
    // the range by one instead takes in the merge below it, which
    // `plan_edit` refuses.
    if options.root && steps.iter().all(|s| s.action == TodoAction::Drop) {
        return Err(report::drop_all_commits());
    }

    let state = repo.git_dir.join(STATE_DIR);
    let mut messages = String::new();
    let mut rewords = 0;
    let mut lines: Vec<TodoLine> = Vec::new();
    for step in steps {
        lines.push(TodoLine::Command {
            action: step.action,
            oid: step.oid.clone(),
            subject: step.subject.clone(),
        });
        if step.action != TodoAction::Reword {
            continue;
        }
        // A backstop for the log alone: the message box will not save an
        // empty one (`MessageActionsRow.canSave`).
        let Some(message) = step.message.as_deref().filter(|m| !m.trim().is_empty()) else {
            return Err(GitError::Rejected {
                message: format!("reword of {} has no message", step.oid),
            });
        };
        // The plan's mark between messages: one inside a message would hand
        // every later reword its neighbour's words. git refuses such a
        // message anyway.
        if message.contains(MESSAGE_MARK) {
            return Err(GitError::Rejected {
                message: format!("the new message of {} holds a NUL character", step.oid),
            });
        }
        rewords += 1;
        messages.push(MESSAGE_MARK);
        messages.push_str(&normalized(message));
        // `--allow-empty`: a marker commit made empty on purpose is reworded
        // like any other, as git's own `reword` does (`ALLOW_EMPTY`). The
        // index is the picked commit's here, so nothing else can come of it.
        lines.push(TodoLine::Exec {
            command: format!(
                "git commit --amend --allow-empty --cleanup=whitespace --file {}",
                sh_quote(&shell_path(&state.join(message_name(rewords))))
            ),
        });
    }

    let mut plan = render_todo(&lines);
    plan.push_str(&messages);
    let editor = sequence_editor_command(helper);
    // Exit 1 answers (work in the way the caller goes round, or a stopped
    // replay), each with its own landing on screen; a 128 stays a failure
    // (.claude/rules/core.md「終了コードで答える問い合わせ」) — and so does a
    // 1 that is a refusal ([`not_a_stop`]). Traced: a commit hook's no and
    // an ssh signing program's are in git's record, not its words
    // ([`refused_by`]).
    let refused: fn(&str, &Trace) -> bool = match options.over_work {
        OverWork::GoesRound => not_a_stop,
        OverWork::Refused => |said, trace| not_a_stop(said, trace) || work_is_in_the_way(said),
    };
    let cmd = rebase_command(&repo.workdir, upstream, options, Some(&editor))
        .input(framed(&plan))
        .answers_by_code(1)
        .except_when(refused)
        .traced();
    let command = cmd.describe();
    let ran = executor.run_unchecked(cmd, cancel).await;
    // A non-zero end is a failure for `landed` to read, as `GitExecutor::run`
    // answers it; the trace that names a refusal is read here first.
    let (result, refused) = match ran {
        Ok(out) if out.code == 0 => (Ok(()), None),
        // git ended the rebase on the helper's failure and took its state
        // folder: nothing was rewritten ([`apply_plan`]). The rebase ran,
        // so its failure carries the report, as its row in the log does
        // ([`not_a_stop`]).
        // not git's words: the helper's own, which git passes on
        Ok(out) if out.failure_message().contains(TIP_MOVED_SAID) => {
            return Err(report::rewrite_refused(
                report::ReportKind::RewriteTipMoved,
                command,
                out.code,
                out.failure_message(),
            ));
        }
        Ok(out) => {
            let stderr = out.failure_message();
            let refused = refused_by(&stderr, &out.trace)
                .map(|kind| (kind, command.clone(), out.code, stderr.clone()));
            let failed = GitError::Failed {
                command,
                code: out.code,
                stderr,
            };
            (Err(failed), refused)
        }
        Err(error) => (Err(error), None),
    };
    if refused.is_none()
        && let Err(failed) = &result
        && let Some(ended) = ended_off_its_branch(executor, repo, failed, cancel).await
    {
        return Err(ended);
    }
    let mut outcome = crate::integrate::landed(executor, &repo.workdir, result, cancel).await;
    if let Some((kind, command, code, stderr)) = refused {
        if left_standing(executor, repo, &outcome, cancel).await {
            outcome = Err(match put_back(executor, repo, cancel).await {
                Ok(()) => report::rewrite_refused(kind, command, code, stderr),
                Err(left_standing) => left_standing,
            });
        } else if outcome.is_err() {
            // Nothing found standing to put back: turned down at the first
            // checkout, or a read that could not tell, where the band shows
            // whatever stands.
            outcome = Err(report::rewrite_refused(kind, command, code, stderr));
        }
    }
    outcome
}

/// Whether the rebase's exit 1 is a refusal rather than a stop, for its
/// row in the log ([`crate::process::GitCommand::except_when`]): what turns
/// a plain rebase down ([`crate::integrate::turned_down`]) and what
/// [`refused_by`] names.
fn not_a_stop(said: &str, trace: &Trace) -> bool {
    crate::integrate::turned_down(said)
        // not git's words: the helper's own, which git passes on
        || said.contains(TIP_MOVED_SAID)
        || refused_by(said, trace).is_some()
}

/// Which refusal a replay that ended non-zero was, for one stopped over a
/// commit turned down rather than to be settled: a plan is one press, so it
/// is put back and reported (デザイン規約 §答えの要らない報せ), where a
/// conflict, an `edit` stop or a pick left empty is the reader's to carry
/// on (a refusal left on the band would have no words of its own on
/// screen).
///
/// Only what git said or recorded names it. A commit hook that ended
/// non-zero first, by git's trace: of a reword's `exec` or a squash's last
/// commit — a `git commit` of its own — git adds no words to the hook's no
/// (builtin/commit.c), and a hook's own output lands among git's words, a
/// lock's or a signer's words with it; git makes no more of that commit
/// after its hook said no. Then a commit git could not sign
/// ([`crate::commit::signing_failed`]), a lock it named, untracked files
/// its first checkout would overwrite — each in a diagnostic of git's own,
/// never in the subject git prints of the commit it stopped on
/// (`relied_messages::diagnostics`). A stop git gives no cause for is
/// left as git left it, for the band to carry.
///
/// The last stops the replay before it begins, with nothing to put back —
/// as a lock does where it is met at the first checkout. A lock git met and
/// went on without (`packed-refs.lock`, as it clears the refs of a step) is
/// not told from one that stopped it: a conflict under one is put back as
/// locked, which another press settles.
fn refused_by(said: &str, trace: &Trace) -> Option<report::ReportKind> {
    if trace.hook_failed(&crate::commit::COMMIT_HOOKS) {
        Some(report::ReportKind::RewriteCommitHook)
    } else if crate::commit::signing_failed(said, trace) {
        Some(report::ReportKind::RewriteUnsigned)
    } else if crate::integrate::lock_named(said) {
        Some(report::ReportKind::RewriteLocked)
    } else if crate::relied_messages::UNTRACKED_IN_THE_WAY.diagnosed_in(said) {
        Some(report::ReportKind::RewriteUntrackedInTheWay)
    } else {
        None
    }
}

/// Whether the replay a commit was refused in is still standing: stopped
/// (exit 1), or died with it standing — a signing key git cannot even name
/// dies (128) inside the rebase's own process when it remakes a pick,
/// where a reword's `exec` answers 1.
async fn left_standing(
    executor: &GitExecutor,
    repo: &RepoInfo,
    outcome: &Result<RebaseOutcome, GitError>,
    cancel: &CancellationToken,
) -> bool {
    match outcome {
        Ok(RebaseOutcome::Stopped) => true,
        Ok(_) => false,
        Err(_) => crate::opstate::detect(executor, &repo.workdir, cancel)
            .await
            .is_ok_and(|state| state.rebasing),
    }
}

/// A replay that failed with no refusal named, where it is no stop to
/// leave standing: a commit landed on the branch while git replayed
/// ([`finished_off_its_branch`]). Ended with the branch where it is,
/// nothing rewritten ([`end_on_the_branch`]), and answered as the rebase's
/// own failure — its row in the log an exit 1 among the stops. Exit 1
/// only: a state folder found after a 128 can be another rebase's, which
/// git found standing and would not start over. `None` for any other
/// failure, left to [`crate::integrate::landed`].
async fn ended_off_its_branch(
    executor: &GitExecutor,
    repo: &RepoInfo,
    failed: &GitError,
    cancel: &CancellationToken,
) -> Option<GitError> {
    let GitError::Failed {
        command,
        code: code @ 1,
        stderr,
    } = failed
    else {
        return None;
    };
    let branch = finished_off_its_branch(executor, repo, cancel).await?;
    Some(
        match end_on_the_branch(executor, repo, &branch, cancel).await {
            Ok(()) => report::rewrite_refused(
                report::ReportKind::RewriteTipMoved,
                command.clone(),
                *code,
                stderr.clone(),
            ),
            Err(left) => left,
        },
    )
}

/// The branch a replay git ran to its end could not move: every step of
/// the todo done, and the branch off the tip the replay began from
/// ([`moved_from_under`]). git's last step — the branch moved onto the
/// replay by compare-and-swap — failed (exit 1, `cannot lock ref … is at
/// <landed> but expected <orig-head>`, measured on 2.55 with either ref
/// backend), leaving the rebase standing and HEAD detached on the replay,
/// where `--continue` fails the same way for good.
///
/// `None` for any other end — a stop over a step still to do among them —
/// and where a read fails: the rebase is then left as git left it.
async fn finished_off_its_branch(
    executor: &GitExecutor,
    repo: &RepoInfo,
    cancel: &CancellationToken,
) -> Option<String> {
    let todo = repo.git_dir.join(STATE_DIR).join("git-rebase-todo");
    let finished = std::fs::read_to_string(todo)
        .ok()?
        .lines()
        .map(str::trim)
        .all(|line| line.is_empty() || line.starts_with('#'));
    if !finished {
        return None;
    }
    moved_from_under(executor, repo, cancel).await
}

/// The branch the standing replay began on (`head-name`), where it is no
/// longer on the tip the replay began from (`orig-head`): a commit landed on
/// it while git replayed, after git read the tip. `--abort` compares nothing
/// and puts the branch back on `orig-head`, dropping what landed.
///
/// Read off the state folder, the branch with one `rev-parse`. `None` where
/// the branch is on that tip or gone, for a replay begun on no branch, and
/// where a read fails.
async fn moved_from_under(
    executor: &GitExecutor,
    repo: &RepoInfo,
    cancel: &CancellationToken,
) -> Option<String> {
    let state = repo.git_dir.join(STATE_DIR);
    let read = |name: &str| std::fs::read_to_string(state.join(name)).ok();
    let branch = read("head-name")?.trim().to_string();
    let began = Oid::from_hex_str(read("orig-head")?.trim()).ok()?;
    if !branch.starts_with("refs/heads/") {
        return None;
    }
    let cmd = GitCommand::new()
        .cwd(&repo.workdir)
        .args(["rev-parse", "--verify", "--quiet", "--end-of-options"])
        .arg(&branch)
        .answers_by_code(1);
    let out = executor.run_unchecked(cmd, cancel).await.ok()?;
    if out.code != 0 {
        return None;
    }
    let now = Oid::from_hex_str(out.stdout_utf8().trim()).ok()?;
    (now != began).then_some(branch)
}

/// Ends a replay whose branch moved ([`moved_from_under`]), the branch where
/// it is: `rebase --quit` takes the state folder and leaves HEAD, the index
/// and the tree on the replay, then `switch` puts HEAD back on the branch,
/// the index and the tree with it. Nothing of the reader's is in them to
/// carry: a dirty tree goes round the replay in a stash
/// (`session::build::carry_across`, the rebase `--no-autostash`), and
/// untracked files stay. The replay's commits are left to HEAD's reflog.
///
/// A `switch` git turns down (an untracked file where the branch has one)
/// is the answer, HEAD left detached on the replay and the branch
/// untouched. One whose `post-checkout` hook said no has put HEAD back, and
/// the answer stays the replay's own.
async fn end_on_the_branch(
    executor: &GitExecutor,
    repo: &RepoInfo,
    branch: &str,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    crate::integrate::resolve(
        executor,
        &repo.workdir,
        crate::integrate::InProgress::Rebase,
        crate::integrate::Continuation::Quit,
        cancel,
    )
    .await?;
    let name = branch.strip_prefix("refs/heads/").unwrap_or(branch);
    let target = crate::branch::CheckoutTarget::Branch {
        name: name.to_string(),
    };
    use crate::branch::CheckoutOutcome::{Blocked, HookFailed, Moved};
    let over_work = OverWork::Refused;
    match crate::branch::checkout(executor, &repo.workdir, &target, over_work, cancel).await? {
        Moved | HookFailed(_) => Ok(()),
        Blocked(refusal) => Err(refusal),
    }
}

/// Puts a replay that stopped over a refused commit back where it began, or
/// on the branch where a commit landed on it meanwhile
/// ([`moved_from_under`], asked right before the abort). A failed abort
/// leaves the rebase standing, which the band then shows.
///
/// Over a branch that moved, what the refused pick left staged goes first,
/// as the abort would take it: `switch` turns down a tree with a pick still
/// in it (`cannot switch branch while cherry-picking`, measured on 2.55).
/// Not `switch --discard-changes`, which answers the same.
async fn put_back(
    executor: &GitExecutor,
    repo: &RepoInfo,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    if let Some(branch) = moved_from_under(executor, repo, cancel).await {
        let hard = crate::branch::ResetMode::Hard;
        crate::branch::reset(executor, &repo.workdir, "HEAD", hard, cancel).await?;
        return end_on_the_branch(executor, repo, &branch, cancel).await;
    }
    crate::integrate::resolve(
        executor,
        &repo.workdir,
        crate::integrate::InProgress::Rebase,
        crate::integrate::Continuation::Abort,
        cancel,
    )
    .await
}

/// The plan as it goes on git's stdin: its length in bytes on a line of
/// its own, then the plan. The helper takes only a plan whose whole length
/// came ([`unframed`]).
pub fn framed(plan: &str) -> String {
    format!("{}\n{plan}", plan.len())
}

/// The plan [`framed`] sent, where all of it came; `None` for anything
/// else — cut anywhere, its head gone, or nothing at all.
pub fn unframed(input: &str) -> Option<&str> {
    let (length, plan) = input.split_once('\n')?;
    (length.parse::<usize>().ok()? == plan.len()).then_some(plan)
}

/// The `GIT_SEQUENCE_EDITOR` value that installs the plan on its stdin as
/// the todo list.
///
/// git runs this through a shell, so the words are quoted and the path is
/// spelled for one (`shell_path`).
pub fn sequence_editor_command(helper: &Path) -> String {
    format!("{} {TODO_EDITOR_FLAG}", sh_quote(&shell_path(helper)))
}

/// What the helper says when git's todo holds commits the plan does not
/// name, which the replay reads back as a tip that moved
/// ([`report::ReportKind::RewriteTipMoved`]).
pub const TIP_MOVED_SAID: &str = "the branch gained commits the plan does not name";

/// What the helper made of git's todo ([`apply_plan`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Applied {
    /// The plan is over git's todo.
    Installed,
    /// git's todo holds commits the plan has no line for — `strays`, its
    /// lines for them — and nothing was written: the helper fails, and git
    /// ends the rebase with nothing rewritten ([`TIP_MOVED_SAID`]).
    Moved { strays: Vec<String> },
}

/// Todo-editor mode: puts each reword's message down beside git's todo —
/// in the rebase's state folder, made by git before it asks for the todo —
/// then writes the plan over the todo, keeping the lines git put in it
/// ([`super::merge_todo`]).
///
/// git writes its todo off the tip as it stands when the rebase starts, so
/// a commit that landed after the plan was made is in it and not in the
/// plan; the plan written over it would drop that commit. Such a todo is
/// left as it is ([`Applied::Moved`]). This look is git's own read of the
/// tip, later than `session::build::Replay::tip_still_stands`; a commit
/// that lands after it, while git replays, fails git's last step instead,
/// which the replay ends without moving the branch
/// ([`rebase_interactive`]).
///
/// Every message is down before the todo names it; a failure fails the
/// helper, and git then ends the rebase and takes its state folder.
pub fn apply_plan(plan: &str, todo_path: &Path) -> std::io::Result<Applied> {
    let mut parts = plan.split(MESSAGE_MARK);
    let todo = parts.next().unwrap_or_default();
    let generated = std::fs::read_to_string(todo_path)?;
    let merged = super::merge_todo(todo, &generated);
    if !merged.strays.is_empty() {
        return Ok(Applied::Moved {
            strays: merged.strays,
        });
    }
    let state = todo_path.parent().unwrap_or(Path::new(""));
    for (at, message) in parts.enumerate() {
        // Synced: a stopped rebase can wait out a restart of the machine.
        let mut file = std::fs::File::create(state.join(message_name(at + 1)))?;
        file.write_all(message.as_bytes())?;
        file.sync_all()?;
    }
    std::fs::write(todo_path, merged.text)?;
    Ok(Applied::Installed)
}

/// Path as a shell sees it: git's shell on Windows takes forward slashes.
/// Elsewhere a backslash is a letter of the name and stays, kept from the
/// shell by [`sh_quote`].
fn shell_path(path: &Path) -> String {
    path.to_string_lossy().replace(std::path::is_separator, "/")
}

pub(crate) fn sh_quote(word: &str) -> String {
    format!("'{}'", word.replace('\'', r"'\''"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::refusing;
    use crate::report::ReportKind;

    fn no_helper() -> &'static Path {
        Path::new("no-such-helper-for-this-test")
    }

    /// Which refusal each set of words is — and the stops that are none.
    /// What only git's trace tells (a commit hook, an ssh signer) is pinned
    /// against real git in `integrate_integration::refused`.
    #[test]
    fn a_refused_replay_is_told_by_what_said_no() {
        let untraced = Trace::default();
        let kind = |said: &str| refused_by(said, &untraced);
        assert_eq!(
            kind(
                "error: gpg failed to sign the data:\n[GNUPG:] NO_SECKEY\nerror: failed to write commit object"
            ),
            Some(ReportKind::RewriteUnsigned)
        );
        assert_eq!(
            kind(
                "Rebasing (1/1)\rerror: gpg failed to sign the data\nCould not apply 5ecd2e3... c"
            ),
            Some(ReportKind::RewriteUnsigned),
            "Git for Windows ends the line there up to 2.46"
        );
        assert_eq!(
            kind(
                "Rebasing (1/1)\rfatal: either user.signingkey or gpg.ssh.defaultKeyCommand \
                 needs to be configured"
            ),
            Some(ReportKind::RewriteUnsigned),
            "right after the progress, which ends in a CR alone"
        );
        assert_eq!(
            kind("prep says no\nCould not apply 246838c... # c\n"),
            None,
            "a squash's last commit turned down says nothing of who: its trace does"
        );
        assert_eq!(
            kind("error: failed to write commit object\nCould not apply 246838c... c"),
            None,
            "the object store's failure says the same"
        );
        assert_eq!(
            kind(
                "error: update_ref failed for ref 'CHERRY_PICK_HEAD': cannot lock ref \
                 'CHERRY_PICK_HEAD': Unable to create 'C:/t/.git/CHERRY_PICK_HEAD.lock': File exists.\n\
                 error: could not apply 5ecd2e3... c"
            ),
            Some(ReportKind::RewriteLocked)
        );
        assert_eq!(
            kind(
                "error: The following untracked working tree files would be overwritten by \
                 checkout:\n\told.txt\nPlease move or remove them before you switch branches.\n\
                 Aborting\nerror: could not detach HEAD"
            ),
            Some(ReportKind::RewriteUntrackedInTheWay)
        );
        assert_eq!(
            kind("error: could not apply 5ecd2e3... c\nCould not apply 5ecd2e3... c"),
            None
        );
        for subject in [
            "error: gpg failed to sign the data",
            "user.signingKey needs to be set for ssh signing",
            "Unable to create '.git/index.lock': File exists.",
            "'prepare-commit-msg' hook failed",
            "untracked working tree files would be overwritten by checkout",
        ] {
            let said = format!(
                "Rebasing (1/1)\rerror: could not apply 5ecd2e3... {subject}\n\
                 Could not apply 5ecd2e3... # {subject}"
            );
            assert_eq!(kind(&said), None, "the commit's own words: {said}");
            assert!(!not_a_stop(&said, &untraced), "{said}");
        }
        assert!(not_a_stop(
            "error: Unable to create 'C:/t/.git/index.lock': File exists.",
            &untraced
        ));
        assert!(!not_a_stop(
            "error: could not apply 5ecd2e3... c\nCould not apply 5ecd2e3... c",
            &untraced
        ));
    }

    #[tokio::test]
    async fn a_root_plan_of_nothing_but_drops_is_refused_before_git_runs() {
        let (exec, asked) = refusing::git();
        let (repo, cancel) = (refusing::repo(), CancellationToken::new());
        let steps = [RebaseStep {
            action: TodoAction::Drop,
            ..RebaseStep::pick("aaa", "the only one")
        }];
        let options = RebaseOptions {
            root: true,
            ..Default::default()
        };
        let err = rebase_interactive(&exec, &repo, "", &steps, &options, no_helper(), &cancel)
            .await
            .expect_err("nothing would be left to point at");
        assert_eq!(
            err.report().map(|report| report.kind),
            Some(ReportKind::DropAllCommits),
            "{err}"
        );
        assert_eq!(asked.count(), 0, "nothing was asked of git");
    }

    /// Whitespace alone counts as no message.
    #[tokio::test]
    async fn a_reword_without_a_message_is_refused_before_git_runs() {
        let (exec, asked) = refusing::git();
        let (repo, cancel) = (refusing::repo(), CancellationToken::new());
        for given in [None, Some(" \n".to_string())] {
            let steps = [RebaseStep {
                action: TodoAction::Reword,
                message: given,
                ..RebaseStep::pick("aaa", "second")
            }];
            rebase_interactive(
                &exec,
                &repo,
                "HEAD~1",
                &steps,
                &RebaseOptions::default(),
                no_helper(),
                &cancel,
            )
            .await
            .expect_err("a reword needs a message");
        }
        assert_eq!(asked.count(), 0, "nothing was asked of git");
    }

    /// A NUL inside one message would slide every later message onto the
    /// reword before it; the plan is never made.
    #[tokio::test]
    async fn a_reword_message_holding_a_nul_is_refused_before_git_runs() {
        let (exec, asked) = refusing::git();
        let (repo, cancel) = (refusing::repo(), CancellationToken::new());
        let reword = |oid: &str, message: &str| RebaseStep {
            action: TodoAction::Reword,
            message: Some(message.to_string()),
            ..RebaseStep::pick(oid, "subject")
        };
        let steps = [reword("aaa", "first\0half"), reword("bbb", "second")];
        rebase_interactive(
            &exec,
            &repo,
            "HEAD~2",
            &steps,
            &RebaseOptions::default(),
            no_helper(),
            &cancel,
        )
        .await
        .expect_err("the plan would misplace the second message");
        assert_eq!(asked.count(), 0, "nothing was asked of git");
    }
}
