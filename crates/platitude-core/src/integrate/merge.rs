//! `git merge`.

use std::path::Path;

use tokio_util::sync::CancellationToken;

use super::{Landing, opstate};
use crate::error::GitError;
use crate::process::{GitCommand, GitExecutor};
use crate::relied_messages;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MergeOptions {
    /// Always record a merge commit (`--no-ff`).
    pub no_ff: bool,
    /// Refuse anything but a fast-forward (`--ff-only`).
    pub ff_only: bool,
    /// Bring the changes in without committing (`--squash`).
    pub squash: bool,
    /// Replaces the generated merge message.
    pub message: Option<String>,
}

/// A ref a commit is merged as ([`merge`]): its kind and the name the
/// merge is titled by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeName {
    pub space: crate::refs::RefNamespace,
    pub name: String,
}

/// `git merge <rev>`.
///
/// One revision only: no octopus merge (three parents or more) — nobody
/// has asked for one.
///
/// Exit 1 is both a conflict and a name git cannot merge (measured on
/// 2.55: a conflict 1, a name it cannot merge 1, a refused `--ff-only`
/// 128, work it would write over 2), so the code alone cannot tell an
/// answer from a failure. After exit 1 a merge left standing is the stop —
/// `Landing::Stopped`, which is no failure (`SessionEvent::WriteStopped`:
/// no error band, the log not raised) — and any other non-zero exit is the
/// failure it looks like. Held by `integrate_integration::merge`.
///
/// `rev` is what git is handed: a pressed row's ref by the name git reads as
/// it alone, while the ref stands on the row's commit, or a full id
/// (`session::writes::merge_target`). `named` is the ref an id is merged as
/// — `None` beside a name, which git titles itself: without a `message` of
/// its own, titled as git titles a merge of that ref by name
/// ([`message_naming`]), not `Merge commit '<id>'`.
pub async fn merge(
    executor: &GitExecutor,
    workdir: &Path,
    rev: &str,
    named: Option<&MergeName>,
    options: &MergeOptions,
    cancel: &CancellationToken,
) -> Result<Landing, GitError> {
    // `--no-autostash` pins off `merge.autoStash`: the stash a dirty tree
    // goes round through is this end's, which puts staged work back staged
    // (`session::build::carry_across`); git's own restores with a plain
    // `apply` and parks a stopped merge's work in `MERGE_AUTOSTASH`, out
    // of the stash list.
    let mut cmd = GitCommand::new()
        .cwd(workdir)
        .args(["merge", "--no-edit", "--no-autostash"]);
    if options.no_ff {
        cmd = cmd.arg("--no-ff");
    }
    if options.ff_only {
        cmd = cmd.arg("--ff-only");
    }
    if options.squash {
        cmd = cmd.arg("--squash");
    }
    if let Some(message) = &options.message {
        cmd = cmd.args(["-m", message]);
    } else if let Some(named) = named.filter(|_| !options.squash) {
        // The log, where `merge.log` asks for one, is in the message
        // already: git's own would title it by the commit.
        let message = message_naming(executor, workdir, rev, named, cancel).await?;
        cmd = cmd.args(["--no-log", "-m", &message]);
    }
    // Exit 1 is as often an answer as a failure: the log keeps the row
    // without raising itself (デザイン規約 §git が言ったことを読む場所) —
    // except where git names work in the way, which is a refusal whose
    // words list the files, so the row keeps them (a fast-forward refused
    // exits 1; a real merge refused exits 2, a failure as it stands).
    let cmd = cmd
        .args(["--", rev])
        .answers_by_code(1)
        .except_when_it_says(relied_messages::REFUSED_OVER_WORK);
    match executor.run(cmd, cancel).await {
        Ok(_) => Ok(Landing::Done),
        // Nothing stands behind this one, so nothing is read.
        Err(error) if refused_over_work(&error) => Err(error),
        Err(error) if stopped_on_a_conflict(executor, workdir, &error, cancel).await => {
            Ok(Landing::Stopped)
        }
        Err(error) => Err(error),
    }
}

/// The message `git merge` writes for a merge of the ref `named` by name,
/// for its object `rev` (a full id — an annotated tag's own, whose message
/// `fmt-merge-msg` puts in the body as git's merge of the tag by name
/// does): `fmt-merge-msg` on the line git's own
/// merge hands it for that ref (`merge_name`: `<id>\t\tbranch 'x' of .`),
/// its log as `merge.log` asks, less the lines crediting the merged commits'
/// authors and committers (`<comment> By …` / `<comment> Via …`, written
/// where they are not this user): `git merge` credits nobody unless it opens
/// the editor (`credit_people`), and the whitespace-only cleanup of
/// `--no-edit -m` would keep them. The same message, word for word, into
/// the default branch or another, for a branch, a remote-tracking branch and
/// a tag, with the log and without (measured on 2.55 and 2.43,
/// `pressed_row::a_moved_branch_merged_by_its_commit_is_titled_as_git_titles_the_branch`,
/// `pressed_row::an_annotated_tags_row_merges_as_git_merges_the_tag_by_name`).
async fn message_naming(
    executor: &GitExecutor,
    workdir: &Path,
    rev: &str,
    named: &MergeName,
    cancel: &CancellationToken,
) -> Result<String, GitError> {
    let kind = match named.space {
        crate::refs::RefNamespace::LocalBranch => "branch",
        crate::refs::RefNamespace::RemoteBranch => "remote-tracking branch",
        crate::refs::RefNamespace::Tag => "tag",
    };
    let line = format!("{rev}\t\t{kind} '{}' of .\n", named.name);
    let cmd = GitCommand::new()
        .cwd(workdir)
        .arg("fmt-merge-msg")
        .input(line);
    let out = executor.run(cmd, cancel).await?;
    let written = out.stdout_utf8();
    let message: Vec<&str> = written.lines().filter(|line| !credits(line)).collect();
    Ok(message.join("\n").trim_end().to_string())
}

/// Whether `line` is one of `fmt-merge-msg`'s credit lines: the comment
/// mark, then `By ` or `Via `. Nothing else it writes starts that way — the
/// title opens with `Merge`, the log's heads with `* ` and a name allowed no
/// space, its subjects with spaces.
fn credits(line: &str) -> bool {
    line.split_once(' ').is_some_and(|(mark, rest)| {
        !mark.is_empty()
            && !mark.chars().any(char::is_alphanumeric)
            && (rest.starts_with("By ") || rest.starts_with("Via "))
    })
}

/// Whether git turned a merge — or a pull's — down over work in the way:
/// tracked changes or untracked files its fast-forward or merge would write
/// over (exit 1 for the fast-forward, 2 for a real merge; nothing left
/// standing either way). The refusal a stash gets past
/// (`session::build::integrate_carrying`).
#[must_use]
pub fn refused_over_work(error: &GitError) -> bool {
    matches!(error, GitError::Failed { stderr, .. } if relied_messages::OVERWRITES_WORK.found_in(stderr))
}

/// The message a stopped merge is going to record, with git's own
/// comment lines taken out. Empty where there is nothing to read.
///
/// `git merge --continue` and a plain `git commit` record the identical
/// commit from this file (measured on 2.55: tree, both parents, message,
/// and the hooks that run — `pre-commit`, `prepare-commit-msg`,
/// `commit-msg`, `post-commit`; `post-merge` and `pre-merge-commit` run
/// under neither), and a resolution identical to HEAD still records (an
/// empty merge commit). So the screen finishes a stopped merge with the
/// commit button alone, and the box can show this before it is written
/// (デザイン規約 §進行中の操作から出る). Held by `integrate_integration::merge`.
/// Comment lines go because
/// `commit::commit` uses `--cleanup=whitespace`, which keeps them; a moved
/// `core.commentChar` leaves them in the box, where they can be deleted.
/// `git_dir` is the worktree's own (`RepoInfo::git_dir`).
#[must_use]
pub fn stopped_message(git_dir: &Path) -> String {
    let raw = crate::conflict::git_file(git_dir, "MERGE_MSG");
    let kept: Vec<&str> = raw.lines().filter(|l| !l.starts_with('#')).collect();
    kept.join("\n").trim().to_string()
}

/// Whether a merge that exited non-zero left itself standing to be
/// finished.
///
/// `--squash` is not seen: it writes `SQUASH_MSG` and no `MERGE_HEAD`, so
/// its conflicts arrive as a failure (nothing in the application asks for
/// one).
///
/// A read that fails answers "no", so git's reason for not merging reaches
/// the screen instead of a `rev-parse` error.
async fn stopped_on_a_conflict(
    executor: &GitExecutor,
    workdir: &Path,
    error: &GitError,
    cancel: &CancellationToken,
) -> bool {
    // The code is read as well as the marker: a merge asked for while one
    // is already standing exits 128 with `MERGE_HEAD` there (measured on
    // 2.55: `unresolved conflict` while unresolved, `You have not concluded
    // your merge` once resolved), and the marker alone would call that a
    // stop and swallow git's reason.
    if !matches!(error, GitError::Failed { code: 1, .. }) {
        return false;
    }
    opstate::detect(executor, workdir, cancel)
        .await
        .is_ok_and(|state| state.merging)
}

#[cfg(test)]
mod tests {
    use tokio_util::sync::CancellationToken;

    use super::{MergeOptions, merge, refused_over_work};
    use crate::error::GitError;

    /// `--no-autostash` on every merge: the stash a dirty tree goes round
    /// through is the session's (`session::build::carry_across`), never
    /// git's `MERGE_AUTOSTASH`. Git alone reads the flag, so the command
    /// line is where it is pinned; what git does with its own autostash is
    /// `carry_integrate::periodic`'s.
    #[tokio::test]
    async fn a_merge_pins_autostash_off_and_takes_no_editor() {
        let (exec, asked) = crate::refusing::git();
        let cancel = CancellationToken::new();
        merge(
            &exec,
            &crate::refusing::nowhere(),
            "topic",
            None,
            &MergeOptions::default(),
            &cancel,
        )
        .await
        .expect_err("there is no git here to merge with");
        assert_eq!(
            asked.displays(),
            ["git merge --no-edit --no-autostash -- topic"]
        );
    }

    /// Only git naming work in the way is the refusal the session carries
    /// work across; a name git cannot merge, unrelated histories or an
    /// index not up to date are the failures they look like.
    #[test]
    fn a_failure_in_other_words_is_not_over_work() {
        let failed = |stderr: &str| GitError::Failed {
            command: "git merge".to_string(),
            code: 1,
            stderr: stderr.to_string(),
        };
        assert!(refused_over_work(&failed(
            "error: Your local changes to the following files would be overwritten by merge:\n\ta.txt"
        )));
        for stderr in [
            "merge: nope - not something we can merge",
            "fatal: refusing to merge unrelated histories",
            "error: Entry 'a.txt' not uptodate. Cannot merge.",
            "",
        ] {
            assert!(!refused_over_work(&failed(stderr)), "{stderr}");
        }
    }
}
