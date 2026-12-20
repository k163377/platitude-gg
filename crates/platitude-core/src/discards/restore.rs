//! Bringing back one part of what an entry took away. Each is git's own
//! write for the thing: a branch, a tag, a worktree, a stash entry — and the
//! copy of thrown-away work, put back the first way that takes it whole.
//!
//! What is written is the operated worktree (where the work was thrown
//! away), the shared refs and a new worktree; never another worktree's
//! files — someone else may be at work there. A restore only adds: no ref
//! that stands moves, and sending a branch back (a push) is no part of it.
//!
//! A branch deleted here comes back on its recorded tip with its recorded
//! upstream; one a move left behind, at the old tip (suffixed where the
//! branch still stands); a remote's branch deleted or pushed over, as a
//! branch here under the remote's name, with no upstream; a tag, here or a
//! remote's, on its recorded object (an annotated tag as itself; an object
//! this repository lacks is git's refusal); a stash entry, back in the list
//! with its message (`stash store`); a removed worktree, at its place on its
//! branch, detached at its HEAD where it had none or the branch is gone; a
//! detached HEAD's commits, as a branch at the tip left; a removed remote,
//! under its own name, its refs a fetch's to read (`removed_remote`).

use std::path::Path;

use tokio_util::sync::CancellationToken;

use super::Restore;
use crate::error::GitError;
use crate::oid::Oid;
use crate::process::{GitCommand, GitExecutor, Input};

/// How a part came back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Restored {
    /// As the thing it was: the branch, tag, worktree or stash entry,
    /// or the work applied as it had been staged.
    Whole,
    /// The work applied, all of it unstaged: its staged half did not go
    /// back as it was, and the working tree's side held all it did.
    Unstaged,
    /// The work could not go into the worktree whole without a
    /// conflict, so it waits as a stash entry instead (on the commit it
    /// stood on, dated now).
    AsStash,
}

/// Brings back `part`. A refusal is git's, as the write's error (a
/// branch another worktree has out, a commit gc took …).
pub async fn restore(
    executor: &GitExecutor,
    workdir: &Path,
    part: &Restore,
    cancel: &CancellationToken,
) -> Result<Restored, GitError> {
    match part {
        Restore::Branch {
            name,
            tip,
            upstream,
        } => {
            crate::branch::create(executor, workdir, name, Some(&tip.to_hex()), false, cancel)
                .await?;
            if let Some(upstream) = upstream {
                crate::branch::set_upstream(executor, workdir, name, upstream, cancel).await?;
            }
            Ok(Restored::Whole)
        }
        Restore::Tag { name, object } => {
            // The name back on the very object — an annotated tag's own, not a
            // new tag made over it — refused where the name stands (the empty
            // old value). `git tag` would sign and ask for a message under
            // `tag.gpgSign`.
            let cmd = GitCommand::new()
                .cwd(workdir)
                .args(["update-ref", "--end-of-options"])
                .arg(format!("refs/tags/{name}"))
                .arg(object.to_hex())
                .arg("");
            executor.run(cmd, cancel).await?;
            Ok(Restored::Whole)
        }
        Restore::Worktree { path, branch, head } => {
            // `--quiet`, as `worktrees::add`: the checkout's own progress
            // otherwise heads any refusal after it.
            let cmd = GitCommand::new()
                .cwd(workdir)
                .args(["worktree", "add", "--quiet"]);
            let cmd = match branch {
                Some(branch) => cmd.args(["--", path, branch]),
                None => cmd.args(["--detach", "--", path]).arg(head.to_hex()),
            };
            executor.run(cmd, cancel).await?;
            Ok(Restored::Whole)
        }
        Restore::Stash { commit, message } => {
            store(executor, workdir, commit, message, cancel).await?;
            Ok(Restored::Whole)
        }
        Restore::Changes { copy, path, .. } => {
            // Into the worktree the work was thrown out of, and no other;
            // gone, it has nowhere to go.
            if worktree_at(executor, path, cancel).await?.is_none() {
                return Err(crate::report::restore_worktree_gone(path));
            }
            changes(executor, Path::new(path), copy, cancel).await
        }
        Restore::Remote(remote) => {
            super::removed_remote::restore(executor, workdir, remote, cancel).await?;
            Ok(Restored::Whole)
        }
    }
}

/// The git directory of the worktree whose top folder is `path`, as a
/// session opened there names it (`rev-parse --absolute-git-dir`, as
/// `repo::open` asks) — none where no worktree stands there: the folder
/// is gone, or it is a folder left where one was removed, which git takes
/// for a folder of whatever repository holds it (and `git apply` there
/// passes over every path outside it, answering 0).
pub(crate) async fn worktree_at(
    executor: &GitExecutor,
    path: &str,
    cancel: &CancellationToken,
) -> Result<Option<String>, GitError> {
    let at = Path::new(path);
    if !crate::repo::folder_stands(at).await {
        return Ok(None);
    }
    let cmd = GitCommand::new()
        .cwd(at)
        .args(["rev-parse", "--show-toplevel", "--absolute-git-dir"])
        .answers_by_code(128);
    let out = executor.run_unchecked(cmd, cancel).await?;
    if out.code != 0 {
        return Ok(None);
    }
    let text = out.stdout_utf8();
    let mut lines = text.lines();
    let (Some(top), Some(git_dir)) = (lines.next(), lines.next()) else {
        return Ok(None);
    };
    let here = std::fs::canonicalize(at).ok();
    let topped = here.is_some() && std::fs::canonicalize(top).ok() == here;
    Ok(topped.then(|| git_dir.trim_end().to_string()))
}

/// Puts the copy back into the worktree at `worktree_path`: its
/// differences from what the discard left — the index's, the working
/// tree's and the untracked files — applied where they go on over what is
/// there now, the staged half as it was staged; the working tree's alone
/// where the staged half no longer goes on but the working tree's side
/// holds all it did ([`work_holds_the_staged`]); else a stash entry holding
/// the same differences. Only what went comes back: what stayed in a file,
/// or was added there since, stays beside it. Nothing goes in over an
/// operation standing in the worktree: its staged half would go into what
/// that commits.
///
/// Patches, not `git stash apply`: that writes nothing where it would write
/// over a file holding uncommitted changes, and on a conflict leaves the
/// conflict half-written. A patch goes on with three lines of context, so a
/// hunk whose surrounding lines changed since the discard falls to the stash
/// entry. `git apply` writes all of a patch or none of it, so a refusal
/// leaves the index and the working tree as they were.
async fn changes(
    executor: &GitExecutor,
    worktree_path: &Path,
    copy: &Oid,
    cancel: &CancellationToken,
) -> Result<Restored, GitError> {
    let standing = crate::opstate::detect(executor, worktree_path, cancel).await?;
    let quiet =
        !(standing.rebasing || standing.merging || standing.cherry_picking || standing.reverting);
    if quiet && let Some(restored) = put_back(executor, worktree_path, copy, cancel).await? {
        return Ok(restored);
    }
    // The entry keeps the copy's first line as its message (`discard 2 paths
    // on main`; user decision): what comes back keeps its own name, renamed
    // only where it would clash, and stash messages never clash — a dropped
    // or popped stash comes back under its own message too.
    let message = subject_of(executor, worktree_path, copy, cancel).await?;
    let entry = redated(executor, worktree_path, copy, cancel).await?;
    store(executor, worktree_path, &entry, &message, cancel).await?;
    Ok(Restored::AsStash)
}

/// The copy's differences applied where they go on (`changes`); `None`
/// where the working tree's do not, or the index's do not and the working
/// tree's alone would lose some of them — nothing written. The index's are those
/// of its second parent from that parent's own (what the discard left in
/// the index), the working tree's those of the copy from its first parent
/// (what it left there), and the untracked files its third parent whole.
async fn put_back(
    executor: &GitExecutor,
    cwd: &Path,
    copy: &Oid,
    cancel: &CancellationToken,
) -> Result<Option<Restored>, GitError> {
    let hex = copy.to_hex();
    let index = patch_of(
        executor,
        cwd,
        &[],
        &[&format!("{hex}^2^"), &format!("{hex}^2")],
        cancel,
    )
    .await?;
    let mut work = patch_of(executor, cwd, &[], &[&format!("{hex}^1"), &hex], cancel).await?;
    let untracked = format!("{hex}^3");
    if super::record::commit_of(executor, cwd, &untracked, cancel)
        .await?
        .is_some()
    {
        work.extend(patch_of(executor, cwd, &["--root"], &[&untracked], cancel).await?);
    }
    // Held once: the check and the apply after it are handed the same bytes.
    let held = |bytes: Vec<u8>| (!bytes.is_empty()).then(|| Input::from(bytes));
    let (index, work) = (held(index), held(work));
    // `git apply` checks a file it creates against what stands at its own
    // path alone; where a file stands in place of one of its folders, Git
    // for Windows answers 0 having written nothing there (`--check` passes
    // too).
    if !created_lie_free(executor, cwd, &hex, &untracked, cancel).await? {
        return Ok(None);
    }
    if let Some(work) = &work
        && !applied(executor, cwd, work, &["--check"], cancel).await?
    {
        return Ok(None);
    }
    let staged = match &index {
        Some(index) => applied(executor, cwd, index, &["--check", "--cached"], cancel).await?,
        None => true,
    };
    if !staged && !work_holds_the_staged(executor, cwd, &hex, cancel).await? {
        return Ok(None);
    }
    if staged
        && let Some(index) = &index
        && !applied(executor, cwd, index, &["--cached"], cancel).await?
    {
        return Ok(None);
    }
    if let Some(work) = &work
        && !applied(executor, cwd, work, &[], cancel).await?
    {
        // What changed under the check: the staged half goes back out.
        if staged && let Some(index) = &index {
            applied(executor, cwd, index, &["--cached", "--reverse"], cancel).await?;
        }
        return Ok(None);
    }
    Ok(Some(if staged {
        Restored::Whole
    } else {
        Restored::Unstaged
    }))
}

/// Whether the working tree's differences alone keep all the staged half
/// held: at every path the index's differences touch, the working tree's
/// side holds the same. Then putting the working tree's back unstaged loses
/// only that it was staged; a working tree that had undone some of what was
/// staged would lose that, and one that held none of it would put back
/// nothing.
async fn work_holds_the_staged(
    executor: &GitExecutor,
    cwd: &Path,
    copy: &str,
    cancel: &CancellationToken,
) -> Result<bool, GitError> {
    let index = format!("{copy}^2");
    let staged = changed_paths(executor, cwd, &format!("{index}^"), &index, cancel).await?;
    let apart = changed_paths(executor, cwd, &index, copy, cancel).await?;
    Ok(staged.iter().all(|path| !apart.contains(path)))
}

/// The paths `diff-tree` finds changed between two commits' trees.
async fn changed_paths(
    executor: &GitExecutor,
    cwd: &Path,
    from: &str,
    to: &str,
    cancel: &CancellationToken,
) -> Result<std::collections::HashSet<Vec<u8>>, GitError> {
    let cmd = GitCommand::new().cwd(cwd).args([
        "diff-tree",
        "-r",
        "-z",
        "--name-only",
        "--no-renames",
        "--end-of-options",
        from,
        to,
        "--",
    ]);
    Ok(executor
        .run(cmd, cancel)
        .await?
        .stdout
        .split(|b| *b == 0)
        .filter(|path| !path.is_empty())
        .map(<[u8]>::to_vec)
        .collect())
}

/// Whether every file the copy puts back anew finds its place free: the
/// working tree's added files (over the copy's base) and the untracked
/// ones, nothing at the path itself and no file where one of its folders
/// goes.
async fn created_lie_free(
    executor: &GitExecutor,
    cwd: &Path,
    copy: &str,
    untracked: &str,
    cancel: &CancellationToken,
) -> Result<bool, GitError> {
    let added = GitCommand::new().cwd(cwd).args([
        "diff-tree",
        "-r",
        "-z",
        "--name-only",
        "--no-renames",
        "--diff-filter=A",
        "--end-of-options",
        &format!("{copy}^1"),
        copy,
        "--",
    ]);
    let mut paths = executor.run(added, cancel).await?.stdout;
    let listed = GitCommand::new()
        .cwd(cwd)
        .args([
            "ls-tree",
            "-r",
            "-z",
            "--name-only",
            "--end-of-options",
            untracked,
        ])
        .answers_by_code(128);
    let listed = executor.run_unchecked(listed, cancel).await?;
    if listed.code == 0 {
        paths.extend(listed.stdout);
    }
    Ok(paths
        .split(|b| *b == 0)
        .filter(|path| !path.is_empty())
        .all(|path| lies_free(cwd, path)))
}

/// Whether nothing stands where `path` (git's bytes, `/`-separated) would
/// be written under `root`: neither the path itself nor a file where one
/// of its folders would be.
pub(crate) fn lies_free(root: &Path, path: &[u8]) -> bool {
    let mut at = root.to_path_buf();
    let mut parts = path.split(|b| *b == b'/').peekable();
    while let Some(part) = parts.next() {
        let Some(part) = os_part(part) else {
            return false;
        };
        at.push(part);
        match std::fs::symlink_metadata(&at) {
            Err(error) => return error.kind() == std::io::ErrorKind::NotFound,
            Ok(meta) if parts.peek().is_none() || !meta.is_dir() => return false,
            Ok(_) => {}
        }
    }
    false
}

/// One part of git's path as the filesystem names it: its bytes as they
/// are on Unix, where a name need not be UTF-8 and a lossy reading would
/// look up another file; UTF-8 on Windows, which is what Git for Windows
/// writes every path in — `None` for bytes that are not, which name no
/// file there.
pub(crate) fn os_part(part: &[u8]) -> Option<&std::ffi::OsStr> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        Some(std::ffi::OsStr::from_bytes(part))
    }
    #[cfg(not(unix))]
    {
        std::str::from_utf8(part).ok().map(std::ffi::OsStr::new)
    }
}

/// A patch of what `diff-tree` says between `revs` (or a root commit's tree
/// whole, `--root` among `options`), binary files included, applying as
/// `git apply` takes it; empty where nothing differs. The options go before
/// `--end-of-options`: after it, git reads `--root` as a revision (`bad
/// revision '--root'`). One commit alone opens the patch with its commit id
/// line, which `git apply` skips.
async fn patch_of(
    executor: &GitExecutor,
    cwd: &Path,
    options: &[&str],
    revs: &[&str],
    cancel: &CancellationToken,
) -> Result<Vec<u8>, GitError> {
    let cmd = GitCommand::new()
        .cwd(cwd)
        .args([
            "diff-tree",
            "-p",
            "--binary",
            "--full-index",
            "--no-renames",
            "--no-color",
        ])
        .args(options)
        .arg("--end-of-options")
        .args(revs)
        .arg("--");
    Ok(executor.run(cmd, cancel).await?.stdout)
}

/// `git apply <options> -` in the worktree, `patch` on stdin: whether it
/// went on. Line endings are taken as they come, whatever `core.safecrlf`
/// says, and whitespace as it is, whatever `apply.whitespace` says — a
/// restore puts back what was there.
async fn applied(
    executor: &GitExecutor,
    cwd: &Path,
    patch: &Input,
    options: &[&str],
    cancel: &CancellationToken,
) -> Result<bool, GitError> {
    let cmd = GitCommand::new()
        .cwd(cwd)
        .args(["-c", "core.safecrlf=false", "apply", "--whitespace=nowarn"])
        .args(options)
        .arg("-")
        .input(patch.clone())
        .answers_by_code(1);
    Ok(executor.run_unchecked(cmd, cancel).await?.code == 0)
}

async fn subject_of(
    executor: &GitExecutor,
    cwd: &Path,
    commit: &Oid,
    cancel: &CancellationToken,
) -> Result<String, GitError> {
    let cmd = GitCommand::new()
        .cwd(cwd)
        .args(["log", "-1", "--format=%s"])
        .arg(commit.to_hex())
        .arg("--");
    Ok(executor
        .run(cmd, cancel)
        .await?
        .stdout_utf8()
        .trim()
        .to_string())
}

/// The copy again — the same tree, parents and message, so the same
/// differences over what the discard left — dated now, so the stash list
/// puts it where it was made. Made by Platitude GG as the copy was, so no
/// identity of the user's is asked for (`record`'s recorder).
async fn redated(
    executor: &GitExecutor,
    cwd: &Path,
    copy: &Oid,
    cancel: &CancellationToken,
) -> Result<Oid, GitError> {
    let read = GitCommand::new()
        .cwd(cwd)
        .args(["log", "-1", "--format=%T %P%x00%B"])
        .arg(copy.to_hex())
        .arg("--");
    let out = executor.run(read, cancel).await?;
    let text = out.stdout_utf8();
    let (ids, body) = text.split_once('\0').unwrap_or((&text, ""));
    let mut ids = ids
        .split(' ')
        .filter_map(|hex| Oid::from_hex_str(hex.trim()).ok());
    let tree = ids.next().ok_or_else(|| GitError::UnexpectedOutput {
        command: "git log".to_string(),
        message: "no tree came back for the copy put in the stash".to_string(),
    })?;
    let parents: Vec<Oid> = ids.collect();
    super::record::commit(executor, cwd, &tree, &parents, body.trim_end(), cancel).await
}

/// `stash store`: the entry goes to the top of the list with `message`.
async fn store(
    executor: &GitExecutor,
    cwd: &Path,
    commit: &Oid,
    message: &str,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    // No separator: `stash store` takes one commit and no pathspec.
    let cmd = GitCommand::new()
        .cwd(cwd)
        .args(["stash", "store", "-m", message])
        .arg(commit.to_hex());
    executor.run(cmd, cancel).await.map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_worktree_is_asked_after_off_the_runtime_s_workers() {
        let dir = crate::temp::dir();
        let gone = dir.path().join("gone").to_string_lossy().into_owned();
        let executor = GitExecutor::new(crate::process::path_git());
        let cancel = CancellationToken::new();
        let asking = worktree_at(&executor, &gone, &cancel);
        let answer = crate::wait::answered_off_the_workers("the worktree", asking);
        assert_eq!(answer.expect("no git ran"), None);
    }
}
