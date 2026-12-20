//! Setting work aside: the push in its forms, and one told from any other by
//! its mark.

use std::path::Path;

use tokio_util::sync::CancellationToken;

use crate::error::GitError;
use crate::oid::Oid;
use crate::process::{GitCommand, GitExecutor};

/// The forms of `stash push`. The app's presses all take the untracked
/// files in as added ones and pass no options from QML
/// (`RepoTab::stash_push`); `keep_index` (`--keep-index`) and
/// `staged_only` (`--staged`) live here only, netted by
/// `stash_integration`. `--staged` with a file changed in both the index
/// and the tree makes the entry and then fails to take it out of the
/// tree, so a UI offering it needs a way to turn that case down first.
/// `keep_index` with [`Untracked::Added`] leaves the files it added staged
/// after the push: `--keep-index` keeps the index as it was pushed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PushOptions {
    pub untracked: Untracked,
    pub keep_index: bool,
    pub staged_only: bool,
}

/// What a [`push`] does with the untracked files.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Untracked {
    /// Left in the tree, as git leaves them.
    #[default]
    Left,
    /// `--include-untracked`: kept in a third parent, which `git stash show`
    /// and the tools that read an entry as a commit leave out unless asked.
    /// Its pop puts them back untracked.
    Apart,
    /// Added to the index first, so the entry holds them as it holds a new
    /// file staged — in its own tree, where every tool reads them (user
    /// decision — ask before changing). The entry does not tell them from
    /// new files staged; the apply puts both back untracked
    /// (`session::stash_landing`). A folder that is a repository of its
    /// own stays as it is, as `--include-untracked` leaves one.
    Added,
}

/// `git stash push --include-untracked` of the whole tree, its commits made
/// under the mark `mark` — committed by `Platitude GG <mark>` — which tells
/// the entry it made from any other git made, whatever that one holds or
/// stands on ([`marked`]; `session::stash_round`).
pub async fn push_marked(
    executor: &GitExecutor,
    workdir: &Path,
    mark: &str,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["stash", "push", "--include-untracked"])
        .env("GIT_COMMITTER_NAME", "Platitude GG")
        .env("GIT_COMMITTER_EMAIL", mark);
    executor.run(cmd, cancel).await.map(|_| ())
}

/// The entries the stash list holds whose commit was made under `mark`
/// ([`push_marked`]), newest first.
pub async fn marked(
    executor: &GitExecutor,
    workdir: &Path,
    mark: &str,
    cancel: &CancellationToken,
) -> Result<Vec<Oid>, GitError> {
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["stash", "list", "-z", "--format=%H%x00%ce"]);
    let out = executor.run(cmd, cancel).await?;
    let fields: Vec<&[u8]> = out.stdout.split(|b| *b == 0).collect();
    let mut entries = Vec::new();
    for pair in fields.chunks(2) {
        if let [hash, committer] = pair
            && *committer == mark.as_bytes()
        {
            let oid = Oid::from_hex(hash).map_err(|_| GitError::UnexpectedOutput {
                command: "git stash list".to_string(),
                message: "not a commit".to_string(),
            })?;
            entries.push(oid);
        }
    }
    Ok(entries)
}

/// `git stash push`, of the whole tree or of `paths`.
///
/// `held` is what the caller holds it to, asked behind the untracked files'
/// add ([`Untracked::Added`]), as the last thing before git: its refusal is the
/// answer, the added files off the index again.
pub async fn push(
    executor: &GitExecutor,
    workdir: &Path,
    message: &str,
    options: PushOptions,
    paths: &[String],
    held: impl Future<Output = Result<(), GitError>>,
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let added = match options.untracked {
        Untracked::Added => add_untracked(executor, workdir, paths, cancel).await?,
        Untracked::Left | Untracked::Apart => Vec::new(),
    };
    let mut cmd = GitCommand::new().cwd(workdir).args(["stash", "push"]);
    if options.untracked == Untracked::Apart {
        cmd = cmd.arg("--include-untracked");
    }
    if options.keep_index {
        cmd = cmd.arg("--keep-index");
    }
    if options.staged_only {
        cmd = cmd.arg("--staged");
    }
    if !message.trim().is_empty() {
        cmd = cmd.args(["--message", message]);
    }
    if !paths.is_empty() {
        cmd = cmd
            .arg("--")
            .args(paths.iter().map(|p| crate::process::literal_pathspec(p)));
    }
    let pushed = match held.await {
        Ok(()) => executor.run(cmd, cancel).await.map(drop),
        Err(refusal) => Err(refusal),
    };
    if pushed.is_err() && !added.is_empty() {
        let forget = GitCommand::new()
            .cwd(workdir)
            .args(["update-index", "--force-remove", "-z", "--stdin"])
            .input(added);
        if let Err(error) = executor.run(forget, cancel).await {
            tracing::warn!(%error, "the untracked files added for a stash, untracked again");
        }
    }
    pushed
}

/// The untracked files of `workdir` — of `paths` alone where they name any
/// — added to the index for [`Untracked::Added`], answering their names
/// as the input that takes them off again (NUL-ended). Read and added by
/// name, each exactly as git spells it, so no pathspec reads into one and
/// no command line runs out over many; a repository of its own in a
/// folder is listed as the folder (`dir/`), which `update-index` passes
/// over ("Ignoring path"), as `--include-untracked` does. A file is among
/// `paths` as the push's literal pathspecs take it ([`within`]).
///
/// **Nothing is added where one of them is staged for deletion** — still
/// standing, untracked (`git rm --cached`): its add would take the deletion
/// back, or make it a change, so the push is turned down with the index as
/// it was ([`crate::report::stash_deletion_untracked`]; user decision — ask
/// before changing).
async fn add_untracked(
    executor: &GitExecutor,
    workdir: &Path,
    paths: &[String],
    cancel: &CancellationToken,
) -> Result<Vec<u8>, GitError> {
    let cmd =
        GitCommand::new()
            .cwd(workdir)
            .args(["ls-files", "-z", "--others", "--exclude-standard"]);
    let out = executor.run(cmd, cancel).await?;
    let untracked: Vec<&[u8]> = out
        .stdout
        .split(|b| *b == 0)
        .filter(|name| !name.is_empty() && !name.ends_with(b"/"))
        .filter(|name| paths.is_empty() || paths.iter().any(|p| within(name, p)))
        .collect();
    if untracked.is_empty() {
        return Ok(Vec::new());
    }
    let deleted = staged_deletions(executor, workdir, cancel).await?;
    let both: Vec<String> = untracked
        .iter()
        .filter(|name| deleted.contains(**name))
        .map(|name| String::from_utf8_lossy(name).into_owned())
        .collect();
    if !both.is_empty() {
        return Err(crate::report::stash_deletion_untracked(&both));
    }
    let names: Vec<u8> = untracked
        .iter()
        .flat_map(|name| name.iter().copied().chain([0]))
        .collect();
    let cmd = GitCommand::new()
        .cwd(workdir)
        .args(["update-index", "--add", "-z", "--stdin"])
        .input(names.clone());
    executor.run(cmd, cancel).await?;
    Ok(names)
}

/// The files the index has deleted against HEAD — staged for deletion —, as
/// git spells them; none on a branch with no commit yet.
async fn staged_deletions(
    executor: &GitExecutor,
    workdir: &Path,
    cancel: &CancellationToken,
) -> Result<std::collections::HashSet<Vec<u8>>, GitError> {
    let cmd = GitCommand::new().cwd(workdir).args([
        "diff",
        "--cached",
        "--no-renames",
        "--name-only",
        "--diff-filter=D",
        "-z",
    ]);
    let out = executor.run(cmd, cancel).await?;
    Ok(out
        .stdout
        .split(|b| *b == 0)
        .filter(|name| !name.is_empty())
        .map(<[u8]>::to_vec)
        .collect())
}

/// Whether the file `name` is what the literal pathspec `path` names: the
/// path itself, or a file in the folder it is — the empty path the whole
/// tree, as git reads `:(literal)` with nothing after it.
fn within(name: &[u8], path: &str) -> bool {
    let path = path.trim_end_matches('/').as_bytes();
    path.is_empty()
        || name == path
        || (name.starts_with(path) && name.get(path.len()) == Some(&b'/'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_within_a_path_as_a_literal_pathspec_names_it() {
        assert!(within(b"notes.txt", "notes.txt"));
        assert!(within(b"notes/todo.md", "notes"));
        assert!(within(b"notes/todo.md", "notes/"));
        assert!(within(b"notes/deep/todo.md", "notes"));
        assert!(
            within(b"anything.txt", ""),
            "the empty path is the whole tree"
        );
        assert!(!within(b"notes.txt.bak", "notes.txt"));
        assert!(!within(b"notes-old/todo.md", "notes"));
        assert!(!within(b"notes", "notes/todo.md"));
    }
}
