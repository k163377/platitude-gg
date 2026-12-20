//! Repository discovery and validation.

use std::path::{Path, PathBuf};

use tokio_util::sync::CancellationToken;

use crate::Oid;
use crate::error::GitError;
use crate::process::{GitCommand, GitExecutor, GitOutput};

/// Hash algorithm of a repository's object database.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectFormat {
    Sha1,
    Sha256,
}

/// Where a repository keeps its refs: as files, whose names the disk
/// rules too ([`crate::ref_files`]), or in a reftable (git 2.45+), which
/// keeps every name git takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefStore {
    Files,
    Reftable,
}

/// A validated repository location.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepoInfo {
    /// Absolute path of the working tree root.
    pub workdir: PathBuf,
    /// Absolute path of the `.git` directory (may live elsewhere for
    /// worktrees).
    pub git_dir: PathBuf,
    /// Absolute path of the repository's own config file (the one
    /// `git remote add` writes). A linked worktree's is the common
    /// repository's, so it is asked of `--git-path`, not built from `git_dir`.
    pub config_path: PathBuf,
    /// Absolute path of the repository's `shallow` file, which names the
    /// commits whose parents a shallow clone never fetched; absent where
    /// the clone holds its whole history. The common repository's in a
    /// linked worktree, so asked of `--git-path` as `config_path` is.
    pub shallow_path: PathBuf,
    pub object_format: ObjectFormat,
    pub ref_store: RefStore,
}

impl RepoInfo {
    /// The directory every worktree of the repository shares, which its own
    /// config lies in (gitrepository-layout(5) `$GIT_COMMON_DIR`); `git_dir`
    /// itself outside a linked worktree.
    #[must_use]
    pub fn common_dir(&self) -> Option<&Path> {
        self.config_path.parent()
    }
}

/// Validates that `path` is inside a git working tree and resolves its root.
pub async fn open(
    executor: &GitExecutor,
    path: &Path,
    cancel: &CancellationToken,
) -> Result<RepoInfo, GitError> {
    if !folder_stands(path).await {
        return Err(GitError::NoSuchFolder {
            path: path.to_path_buf(),
        });
    }

    // On the stock budget, no cap of its own: a test harness raises the
    // stock budget in one place (`GitExecutor::with_stock_timeout`), and a
    // short wall clock here would let load decide the very first command.
    let cmd = GitCommand::new().cwd(path).args([
        "rev-parse",
        "--show-toplevel",
        "--absolute-git-dir",
        "--show-object-format",
        // 2.45+. An older git, which has no reftable, writes the option back
        // as it would a revision (2.43, measured) — read as files.
        "--show-ref-format",
        // Applies to what follows: without it `--git-path` answers relative
        // to the picked folder, not necessarily the repository root.
        "--path-format=absolute",
        "--git-path",
        "config",
        "--git-path",
        "shallow",
    ]);
    let described = "git rev-parse --show-toplevel --absolute-git-dir --show-object-format \
         --show-ref-format --path-format=absolute --git-path config --git-path shallow";

    let out = executor.run_unchecked(cmd, cancel).await?;
    if out.code != 0 {
        return Err(turned_down(executor, path, described, &out, cancel).await);
    }

    let text = out.stdout_utf8();
    let mut lines = text.lines();
    let (
        Some(toplevel),
        Some(git_dir),
        Some(format),
        Some(refs),
        Some(config_path),
        Some(shallow_path),
    ) = (
        lines.next(),
        lines.next(),
        lines.next(),
        lines.next(),
        lines.next(),
        lines.next(),
    )
    else {
        return Err(GitError::UnexpectedOutput {
            command: described.to_string(),
            message: text.trim().to_string(),
        });
    };

    let object_format = match format.trim() {
        // not git's words: `--show-object-format`'s answer
        "sha1" => ObjectFormat::Sha1,
        "sha256" => ObjectFormat::Sha256,
        other => {
            return Err(GitError::UnexpectedOutput {
                command: described.to_string(),
                message: format!("unknown object format `{other}`"),
            });
        }
    };

    Ok(RepoInfo {
        workdir: PathBuf::from(toplevel.trim_end()),
        git_dir: PathBuf::from(git_dir.trim_end()),
        config_path: PathBuf::from(config_path.trim_end()),
        shallow_path: PathBuf::from(shallow_path.trim_end()),
        object_format,
        // not git's words: `--show-ref-format`'s answer
        ref_store: if refs.trim() == "reftable" {
            RefStore::Reftable
        } else {
            RefStore::Files
        },
    })
}

/// [`open`], held to the repository git listed `path` as a worktree of, by its
/// own worktree `home`. Two folders git opens all the same are none of it any
/// more ([`GitError::NotAWorktree`]): one another repository stands in, and
/// one whose `.git` is gone, which git climbs out of to the worktree around
/// it.
pub(crate) async fn open_worktree_of(
    executor: &GitExecutor,
    home: &Path,
    path: &Path,
    cancel: &CancellationToken,
) -> Result<RepoInfo, GitError> {
    let info = open(executor, path, cancel).await?;
    if !same_place(&info.workdir, path).await || is_anothers(&info, home).await {
        return Err(GitError::NotAWorktree {
            path: path.to_path_buf(),
        });
    }
    Ok(info)
}

/// Whether the opened `repo` is another than the one whose own worktree git
/// listed at `home`. Not where no repository is left there: moved away, its
/// worktrees repaired to where it is now, it is told from no other.
async fn is_anothers(repo: &RepoInfo, home: &Path) -> bool {
    let Some(common) = repo.common_dir() else {
        return false;
    };
    // Every git directory has a `HEAD` (gitrepository-layout(5)).
    let head = git_dir_listed_at(home).await.join("HEAD");
    tokio::fs::symlink_metadata(head).await.is_ok()
        && is_worktree_of(common, home).await == Some(false)
}

/// What an opening ends in for a `folder` git turned down: `out` is what it
/// said to `command`.
async fn turned_down(
    executor: &GitExecutor,
    folder: &Path,
    command: &str,
    out: &GitOutput,
    cancel: &CancellationToken,
) -> GitError {
    let path = folder.to_path_buf();
    let stderr = out.stderr_utf8().trim().to_string();
    // A folder owned by someone else is a kind of its own: git's words
    // carry the line that allows it, and the screen heads them.
    if crate::relied_messages::DUBIOUS_OWNERSHIP.found_in(&stderr) {
        return GitError::UntrustedOwner { path, stderr };
    }
    // git died over a configuration file it could not open, on the run
    // the executor asked once more too: a kind of its own, since git's
    // words name the file to put right before the folder can open.
    if crate::process::config_unread::died_over_a_file(&stderr) {
        return GitError::ConfigUnreadable { path, stderr };
    }
    // The screen words a bare repository apart from no repository, and git's
    // words do not. Ahead of the `.git`, which can lead to one
    // (`gitdir: ./.bare`).
    if is_bare(executor, folder, cancel).await {
        return GitError::NotARepository {
            path,
            stderr,
            bare: true,
        };
    }
    match holds_a_broken_dot_git(executor, folder, cancel).await {
        Ok(true) => {
            return GitError::BrokenRepository {
                command: command.to_string(),
                code: out.code,
                stderr,
            };
        }
        Ok(false) => {}
        Err(unanswered) => return unanswered,
    }
    if crate::relied_messages::NOT_A_REPOSITORY.found_in(&stderr) {
        return GitError::NotARepository {
            path,
            stderr,
            bare: false,
        };
    }
    // What else git turned the folder down for — one it cannot read, a fault
    // in a configuration file — is git's words to explain.
    GitError::Failed {
        command: command.to_string(),
        code: out.code,
        stderr,
    }
}

/// The commits a shallow clone's history stops under — the ids the file at
/// `shallow_path` ([`RepoInfo::shallow_path`]) lists, one a line, whose
/// parents were never fetched (gitrepository-layout(5)) — sorted. None
/// where the file is absent: the clone holds its whole history. `None`
/// where it could not be read.
pub fn shallow_edges(shallow_path: &Path) -> Option<Vec<Oid>> {
    let text = match std::fs::read_to_string(shallow_path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(Vec::new()),
        Err(e) => {
            tracing::debug!(error = %e, "shallow file read failed");
            return None;
        }
    };
    let mut edges: Vec<Oid> = text
        .lines()
        .filter_map(|line| Oid::from_hex_str(line.trim()).ok())
        .collect();
    edges.sort_unstable();
    edges.dedup();
    Some(edges)
}

/// The git directory of the worktree whose top is `workdir`, read off its
/// `.git` without asking git: a folder for most of a repository's own
/// worktrees, a `gitdir:` file for a linked one — and for a repository's
/// own under `--separate-git-dir` or as a submodule's checkout
/// (gitrepository-layout(5)). `None` where neither stands. Asked off the
/// runtime's workers ([`folder_stands`]): git lists a locked worktree
/// without a look at its folder.
pub(crate) async fn git_dir_of(workdir: &Path) -> Option<PathBuf> {
    let dot_git = workdir.join(".git");
    if folder_stands(&dot_git).await {
        return Some(dot_git);
    }
    let text = tokio::fs::read_to_string(&dot_git).await.ok()?;
    Some(workdir.join(text.trim().strip_prefix("gitdir:")?.trim()))
}

/// Whether the folder at `path`, which git's listing gives for a worktree of
/// the repository whose common directory is `common` — its own or a linked
/// one —, still leads to that repository. git lists a linked one for as long
/// as a `.git` is there, whosever it is, and a locked one without a look; run
/// in such a folder it answers for the repository standing there, or for the
/// one around a folder whose `.git` is gone. `None` where no folder stands:
/// git run there fails.
pub(crate) async fn is_worktree_of(common: &Path, path: &Path) -> Option<bool> {
    if !folder_stands(path).await {
        return None;
    }
    let git_dir = git_dir_listed_at(path).await;
    let (beside, linked) = (git_dir.parent(), common.join("worktrees"));
    // Both by their spelling ahead of either by the disk: an ordinary linked
    // worktree is told by the second.
    if git_dir == common || beside == Some(linked.as_path()) || same_place(&git_dir, common).await {
        return Some(true);
    }
    Some(match beside {
        Some(beside) => same_place(beside, &linked).await,
        None => false,
    })
}

/// The git directory of the worktree git lists at `path`: what its `.git`
/// leads to, or `path` itself — the repository's own is listed by its common
/// directory where that is kept apart from the worktree, or there is none (a
/// bare one).
pub(crate) async fn git_dir_listed_at(path: &Path) -> PathBuf {
    git_dir_of(path).await.unwrap_or_else(|| path.to_path_buf())
}

/// Whether two paths lead to one place, asked of the disk only where they are
/// spelled apart: git writes both of a linked worktree's the same way, but for
/// a relative `.git` (`worktree.useRelativePaths`) and a link on the way.
async fn same_place(one: &Path, other: &Path) -> bool {
    if one == other {
        return true;
    }
    match tokio::join!(tokio::fs::canonicalize(one), tokio::fs::canonicalize(other)) {
        (Ok(one), Ok(other)) => one == other,
        _ => false,
    }
}

/// Whether a folder stands at `path`, asked off the runtime's workers: the
/// question comes ahead of git, outside git's time limit, and a path on a
/// server that is not answering blocks for as long as the system lets it —
/// on the workers, a few of those would stop every other repository.
pub(crate) async fn folder_stands(path: &Path) -> bool {
    tokio::fs::metadata(path)
        .await
        .is_ok_and(|meta| meta.is_dir())
}

/// What `look` finds on the disk, on a blocking thread, ahead of `command`
/// or over what git answered to it: it looks for places the session does not
/// stand in, any of which can be on a server that is not answering
/// ([`folder_stands`]). git's answer is no sign that one is within reach: a
/// locked worktree — git-worktree(1)'s advice for one on a share — is listed
/// without a look at its folder
/// (`git_lists_a_locked_worktree_whose_folder_is_gone`), and the discard
/// record names worktrees long gone.
pub(crate) async fn looked_up<T: Send + 'static>(
    command: &str,
    look: impl FnOnce() -> T + Send + 'static,
) -> Result<T, GitError> {
    tokio::task::spawn_blocking(look)
        .await
        .map_err(|e| GitError::UnexpectedOutput {
            command: command.to_string(),
            message: e.to_string(),
        })
}

/// Whether `folder` itself holds a `.git` git will not take — a folder, a
/// `gitdir:` file or a link, held by the entry being there whatever it
/// names. Only asked once [`open`] has failed.
///
/// git is asked of the `.git` alone, since what it said of the folder does
/// not tell: of a broken `.git` folder it says what it says of an empty
/// folder, in every release; of a `gitdir:` file whose repository is gone,
/// the same up to 2.55 and something else from 2.56; and it ends with the
/// same code over a fault in the configuration of a repository that is
/// whole. `--resolve-git-dir` is answered before git sets a repository up,
/// so none of the repository's configuration is read for it (rev-parse.c,
/// 2.43 and 2.56); the account's and the system's, which every git command
/// dies over first, are kept out of it.
///
/// Only the folder: how far up git looked is git's alone
/// (`GIT_CEILING_DIRECTORIES`, a filesystem boundary), so a parent's `.git`
/// says nothing of its answer. A folder opened inside a broken repository is
/// left to git's words: under a `.git` folder it reads as no repository in
/// every release; under a `gitdir:` file, up to 2.55 the same, from 2.56 as
/// git failing.
async fn holds_a_broken_dot_git(
    executor: &GitExecutor,
    folder: &Path,
    cancel: &CancellationToken,
) -> Result<bool, GitError> {
    if tokio::fs::symlink_metadata(folder.join(".git"))
        .await
        .is_err()
    {
        return Ok(false);
    }
    let cmd = GitCommand::new()
        .cwd(folder)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .args(["rev-parse", "--resolve-git-dir", ".git"]);
    match executor.run(cmd, cancel).await {
        Ok(_) => Ok(false),
        Err(GitError::Failed { .. }) => Ok(true),
        Err(error) => Err(error),
    }
}

/// Whether `path` is a bare repository. Only asked once [`open`] has
/// failed. `false` for no repository at all and for a question git could
/// not answer — the screen then falls back to git's own wording.
async fn is_bare(executor: &GitExecutor, path: &Path, cancel: &CancellationToken) -> bool {
    // Answers on stdout, never by code (measured on 2.55): exit 0 with
    // `true` / `false` in any repository, 128 outside one. 128 stays a failed row in the command
    // log: it is also every other failure (rules-refs/core.md).
    let cmd = GitCommand::new()
        .cwd(path)
        .args(["rev-parse", "--is-bare-repository"]);
    match executor.run(cmd, cancel).await {
        Ok(out) => out.stdout_utf8().trim() == "true",
        Err(_) => false,
    }
}

/// Where a folder opens: the worktree it is in, and the repository
/// that worktree belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    /// What git answered about the folder itself; `workdir` is the root of
    /// the worktree it sits in.
    pub info: RepoInfo,
    /// The repository's own worktree — what a tab is named after.
    /// Every worktree of one repository answers the same path
    /// ([`crate::worktrees::WorktreeEntry::main`]). A bare repository puts
    /// its bare directory here, the only name it has. `None` where git
    /// would not give the listing it is read off: whose worktree this is
    /// stays unsaid, and is not another repository's for that.
    pub repo: Option<PathBuf>,
}

/// [`open`], and the repository the worktree it found belongs to —
/// what tells linked worktrees of one repository from two repositories
/// (デザイン規約 §タブの所作「同じリポジトリのタブは 1 枚」).
///
/// A listing git will not give does not stop the opening ([`Place::repo`]).
pub async fn place(
    executor: &GitExecutor,
    path: &Path,
    cancel: &CancellationToken,
) -> Result<Place, GitError> {
    let info = open(executor, path, cancel).await?;
    let repo = match crate::worktrees::load(executor, &info.workdir, cancel).await {
        Ok(entries) => entries
            .into_iter()
            .find(|entry| entry.main)
            .map(|entry| PathBuf::from(entry.path)),
        Err(error) => {
            tracing::warn!(%error, path = %info.workdir.display(), "no worktree listing: whose worktree it is stays unsaid");
            None
        }
    };
    Ok(Place { info, repo })
}

/// The key two paths are judged to be the same folder by — what decides
/// whether a repository is already open.
///
/// Unlike [`crate::settings::repo_key`] this is never written down, so it
/// may resolve through the filesystem: one folder arrives spelled
/// differently from a picker and from `git worktree list` (separators, a
/// trailing one, Windows letter case, the 8.3 short name, links). A path
/// that will not resolve falls back to `repo_key`, which keeps two absent
/// paths apart. Not for the state file either: on Windows its answer
/// carries the `\\?\` prefix, so `state.toml` keeps `repo_key`.
pub fn open_key(path: &str) -> PathBuf {
    let path = path.trim();
    std::fs::canonicalize(path).unwrap_or_else(|_| PathBuf::from(crate::settings::repo_key(path)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(dir: &tempfile::TempDir, name: &str) -> PathBuf {
        let path = dir.path().join(name);
        std::fs::create_dir(&path).expect("create folder");
        path
    }

    #[test]
    fn the_folder_is_asked_after_off_the_runtime_s_workers() {
        let dir = crate::temp::dir();
        let gone = dir.path().join("gone");
        let executor = GitExecutor::new(crate::process::path_git());
        let cancel = CancellationToken::new();
        let opening = open(&executor, &gone, &cancel);
        let answer = crate::wait::answered_off_the_workers("the opening", opening);
        assert!(
            matches!(answer, Err(GitError::NoSuchFolder { .. })),
            "{answer:?}"
        );
    }

    #[test]
    fn a_worktrees_git_is_asked_after_off_the_runtime_s_workers() {
        let dir = crate::temp::dir();
        let gone = dir.path().join("gone");
        let found = crate::wait::answered_off_the_workers("its .git", git_dir_of(&gone));
        assert_eq!(found, None);
    }

    /// A repository at `repo/.git` and the folders its listing can name.
    #[tokio::test]
    async fn a_worktree_is_told_from_whatever_else_stands_in_its_folder() {
        let dir = crate::temp::dir();
        let own = folder(&dir, "repo");
        let common = own.join(".git");
        std::fs::create_dir_all(common.join("worktrees/topic")).expect("its worktrees");
        let naming = |name: &str, git_dir: &str| {
            let at = folder(&dir, name);
            std::fs::write(at.join(".git"), format!("gitdir: {git_dir}\n")).expect("its .git");
            at
        };
        let spelled = common.to_string_lossy().replace('\\', "/");
        let other = folder(&dir, "other");
        std::fs::create_dir_all(other.join(".git/worktrees/topic")).expect("another repository");
        for (at, answer) in [
            (own.clone(), Some(true)),
            // A bare repository, or one whose worktree is elsewhere.
            (common.clone(), Some(true)),
            (naming("kept-apart", &spelled), Some(true)),
            (
                naming("linked", &format!("{spelled}/worktrees/topic")),
                Some(true),
            ),
            (
                naming("relative", "../repo/.git/worktrees/topic"),
                Some(true),
            ),
            (
                naming("anothers", "../other/.git/worktrees/topic"),
                Some(false),
            ),
            (
                naming("submodule", &format!("{spelled}/modules/topic")),
                Some(false),
            ),
            (other, Some(false)),
            (folder(&dir, "without-its-git"), Some(false)),
            (dir.path().join("gone"), None),
        ] {
            assert_eq!(
                is_worktree_of(&common, &at).await,
                answer,
                "{}",
                at.display()
            );
        }
    }

    #[test]
    fn one_folder_spelled_several_ways_is_one_key() {
        let dir = crate::temp::dir();
        let here = folder(&dir, "repo");
        let plain = here.to_string_lossy().into_owned();

        assert_eq!(open_key(&plain), open_key(&plain.replace('\\', "/")));
        assert_eq!(
            open_key(&plain),
            open_key(&format!("{plain}{}", std::path::MAIN_SEPARATOR))
        );
        assert_eq!(open_key(&plain), open_key(&format!("  {plain}  ")));
    }

    #[test]
    fn two_folders_keep_their_own_keys() {
        let dir = crate::temp::dir();
        let one = folder(&dir, "one");
        let two = folder(&dir, "two");
        assert_ne!(
            open_key(&one.to_string_lossy()),
            open_key(&two.to_string_lossy())
        );
    }

    /// Folding every unresolvable path into one key would make one
    /// moved-away repository stand for all the others.
    #[test]
    fn paths_that_are_not_there_stay_apart() {
        let dir = crate::temp::dir();
        let one = dir.path().join("gone-one").to_string_lossy().into_owned();
        let two = dir.path().join("gone-two").to_string_lossy().into_owned();
        assert_ne!(open_key(&one), open_key(&two));
        assert_eq!(open_key(&one), open_key(&one.replace('\\', "/")));
    }

    /// Resolving through the filesystem folds case away, the same step that
    /// folds the 8.3 short name.
    #[cfg(windows)]
    #[test]
    fn windows_letter_case_is_not_part_of_the_name() {
        let dir = crate::temp::dir();
        let here = folder(&dir, "repo");
        assert_eq!(
            open_key(&here.to_string_lossy()),
            open_key(&here.with_file_name("REPO").to_string_lossy())
        );
    }
}
