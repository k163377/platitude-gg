//! Copies of uncommitted work a write throws away: what the paths held
//! before the write, kept over what the write left there. The copy is a
//! stash whose base is the state the write left — the index and the working
//! tree right after — so its difference from its base is what went and
//! nothing else: a hunk thrown out of a file whose other hunks stayed comes
//! back alone, beside them or without them. Only what was thrown away comes
//! back, never a hunk nobody asked for (user decision — ask before
//! changing); the restore applies this difference as a patch
//! (`discards::restore`).
//!
//! Read in temporary indexes begun from a copy of the worktree's own
//! index file — its bytes, where `read-tree` would write every entry anew,
//! two orders of magnitude heavier (ci/baseline/code-costs-windows-x64.md,
//! `discards::copy`) — so neither `refs/stash`, the index nor the working
//! tree is touched: a copy shows in no graph walk (HEAD, the branches, the
//! remotes, the tags and the stash list's commits), no ref list and no
//! stash list. It costs 7 to 10 git processes over the write, those reading
//! or writing an index in proportion to its size; no status read for it
//! walks the untracked files (`-uno`), and a staged row's discard reads its
//! one status (a rename's old name) for the copy and the write alike.
//!
//! A file git cannot take — a required filter's driver missing (Git LFS not
//! installed), a `working-tree-encoding` it cannot convert — is not copied
//! and the write still throws it away: `Not-copied:` names it, and no
//! restore brings it back. A `reset --hard` is turned down instead over a
//! tracked one, whatever git's reason ([`Copied::tracked_left_out`],
//! `RepoSession::hold_reset`). Nothing is recorded while HEAD has no
//! commit.

use std::collections::HashSet;
use std::path::Path;

use tokio_util::sync::CancellationToken;

use super::record::{
    append, commit, commit_of, empty_tree, io_error, isolated, message, moved_value, nonce,
    object_of, oid_out, worktree_id, write_tree,
};
use crate::error::GitError;
use crate::oid::Oid;
use crate::process::{GitCommand, GitExecutor, literal_pathspec, path_batches};
use crate::scratch::ScratchFile;

/// What a copy is a copy of (`Operation:`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopyOperation {
    /// Whole files, staged or not, and untracked ones with them.
    Discard,
    /// Hunks of one file.
    Hunk,
    /// Lines of one file.
    Lines,
    /// Untracked files alone.
    Untracked,
    /// What `reset --hard` throws away with the commits.
    ResetHard,
}

impl CopyOperation {
    pub(super) fn word(self) -> &'static str {
        match self {
            CopyOperation::Discard => "discard",
            CopyOperation::Hunk => "hunk",
            CopyOperation::Lines => "lines",
            CopyOperation::Untracked => "untracked",
            CopyOperation::ResetHard => "reset --hard",
        }
    }

    /// Whether the write takes part of one file's unstaged diff, leaving
    /// the index as it is.
    fn takes_part(self) -> bool {
        matches!(self, CopyOperation::Hunk | CopyOperation::Lines)
    }
}

/// The uncommitted work a write is about to throw away, and why.
#[derive(Debug, Clone, Copy)]
pub struct CopyOf<'a> {
    pub workdir: &'a Path,
    /// The worktree's own git directory: its index, and the temporary ones.
    pub git_dir: &'a Path,
    /// Tracked paths, as the index and the working tree hold them.
    pub tracked: &'a [String],
    /// Untracked paths — a folder takes everything under it.
    pub untracked: &'a [String],
    pub operation: CopyOperation,
    /// Whether the write takes the tracked paths back in the index as well
    /// as in the working tree — a staged row's discard, back to HEAD — so
    /// what it left is read off the index afterwards.
    pub touches_index: bool,
    /// For `reset --hard`: the move it goes with — the ref (`main`, or
    /// `HEAD` while detached) and its old and new tips — so the list tells
    /// the two as one (`entries`).
    pub moved: Option<(&'a str, Oid, Oid)>,
}

/// A copy begun: what the paths held before the write ran, waiting for
/// what the write left ([`record_copy`]).
#[derive(Debug)]
pub struct Copied {
    head: Oid,
    head_tree: Oid,
    branch: Option<String>,
    /// None without tracked paths.
    before: Option<Before>,
    /// The untracked files, as a tree of their own; none where there are
    /// none to take.
    untracked: Option<Oid>,
    not_copied: Vec<String>,
    tracked: Vec<String>,
    untracked_paths: Vec<String>,
    operation: CopyOperation,
    touches_index: bool,
    moved: Option<(String, Oid, Oid)>,
    summary: String,
}

impl Copied {
    /// The tracked paths git would not take into the copy: what they hold
    /// in the working tree the write would throw away unrecorded.
    pub fn tracked_left_out(&self) -> impl Iterator<Item = &str> {
        self.not_copied
            .iter()
            .filter(|path| self.tracked.contains(path))
            .map(String::as_str)
    }
}

/// What the tracked paths held before the write.
#[derive(Debug)]
enum Before {
    /// Whole files: both sides.
    Whole(Sides),
    /// Part of one file's unstaged diff: the working tree's side alone,
    /// and the temporary index holding it — what the write leaves is taken
    /// into it again, the index being the same before and after.
    Part { work: Oid, index: IndexCopy },
}

/// The two sides of a copy's state: the index's tree, and the
/// working tree's — the index with the tracked paths as the working tree
/// holds them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Sides {
    index: Oid,
    work: Oid,
}

/// Whether a discard of `paths` goes on the record whole, decided before it
/// is offered: nothing is recorded while HEAD has no commit, and a
/// path git cannot take is left out of the copy ([`copy_work`]). The paths
/// it cannot take that can be known beforehand are the ones a status names
/// `not_copied` (a required LFS filter where LFS cannot run,
/// [`crate::lfs::required`]); the others — another required filter, an
/// encoding it cannot convert — are found by trying, and named afterwards
/// under `Not-copied:`. The screen holds a discard this answers no to in
/// `danger`, the rest in `warning` (デザイン規約 §回数押し).
pub fn recorded_whole(unborn: bool, not_copied: &[String], paths: &[String]) -> bool {
    if unborn {
        return false;
    }
    // A set, not a scan: both lists can run to every pending file.
    let refused: HashSet<&str> = not_copied.iter().map(String::as_str).collect();
    !paths.iter().any(|path| refused.contains(path.as_str()))
}

/// Reads what `of`'s paths hold before the write throws it away, to
/// go on the record against what the write leaves ([`record_copy`]). `None`
/// while HEAD has no commit and for no paths at all. A path git
/// cannot take (a required filter missing, an encoding it cannot convert)
/// is left as the index has it and named under `Not-copied:`; whether it
/// could is read off the exit code alone.
pub async fn copy_work(
    executor: &GitExecutor,
    of: &CopyOf<'_>,
    cancel: &CancellationToken,
) -> Result<Option<Copied>, GitError> {
    if of.tracked.is_empty() && of.untracked.is_empty() {
        return Ok(None);
    }
    let Some((head, head_tree, branch)) = head_of(executor, of.workdir, cancel).await? else {
        return Ok(None);
    };
    let mut not_copied = Vec::new();
    let before = if of.tracked.is_empty() {
        None
    } else {
        let index = IndexCopy::now(executor, of, &head, cancel).await?;
        let index_tree = if of.operation.takes_part() {
            None
        } else {
            Some(index.tree(executor, of, &head, cancel).await?)
        };
        let refusal = match of.operation {
            CopyOperation::ResetHard => Refusal::Failure,
            CopyOperation::Discard
            | CopyOperation::Hunk
            | CopyOperation::Lines
            | CopyOperation::Untracked => Refusal::Answer,
        };
        index
            .take_as(executor, of, of.tracked, refusal, &mut not_copied, cancel)
            .await?;
        let work = index.tree(executor, of, &head, cancel).await?;
        Some(match index_tree {
            Some(index_tree) => Before::Whole(Sides {
                index: index_tree,
                work,
            }),
            None => Before::Part { work, index },
        })
    };
    let untracked = untracked_tree(executor, of, of.untracked, &mut not_copied, cancel).await?;
    let count = of.tracked.len() + of.untracked.len();
    let summary = format!(
        "{} {count} {} on {}",
        of.operation.word(),
        if count == 1 { "path" } else { "paths" },
        branch.as_deref().unwrap_or("a detached HEAD")
    );
    Ok(Some(Copied {
        head,
        head_tree,
        branch,
        before,
        untracked,
        not_copied,
        tracked: of.tracked.to_vec(),
        untracked_paths: of.untracked.to_vec(),
        operation: of.operation,
        touches_index: of.touches_index,
        moved: of
            .moved
            .map(|(reference, old, new)| (reference.to_string(), old, new)),
        summary,
    }))
}

/// A worktree's uncommitted work as `git stash push --include-untracked`
/// keeps it, made without the stash: its tree the working tree's side, its
/// first parent HEAD, its second the index's side on HEAD — what `git stash
/// apply` takes in any worktree — and the untracked files beside it, the
/// tree a stash keeps in a third parent. Apart, so they go in only once the
/// rest has: git's own apply puts them in after turning the rest down
/// ([`put_untracked`]). Nothing names it.
#[derive(Debug)]
pub struct WorkStash {
    pub commit: Oid,
    pub untracked: Option<Oid>,
    /// The paths git would not take, left out of it ([`copy_work`]).
    pub not_copied: Vec<String>,
}

/// Reads `workdir`'s work over `tracked` and `untracked` (as a status
/// lists them) into a [`WorkStash`], touching neither the worktree, its
/// index nor `refs/stash`: read as a whole-file discard reads its paths, in
/// a temporary index begun from a copy of the worktree's own.
/// `None` while HEAD has no commit.
///
/// Not `git stash create`: it has no `-u`, so it takes no untracked file.
/// Nor a `stash push` over there: that empties the other working tree for
/// a moment.
pub async fn stash_of_work(
    executor: &GitExecutor,
    workdir: &Path,
    git_dir: &Path,
    tracked: &[String],
    untracked: &[String],
    cancel: &CancellationToken,
) -> Result<Option<WorkStash>, GitError> {
    let Some((head, head_tree, branch)) = head_of(executor, workdir, cancel).await? else {
        return Ok(None);
    };
    // Only the place is read off `of` below; nothing is recorded.
    let of = CopyOf {
        workdir,
        git_dir,
        tracked,
        untracked,
        operation: CopyOperation::Discard,
        touches_index: false,
        moved: None,
    };
    let mut not_copied = Vec::new();
    let (index_side, work) = if tracked.is_empty() {
        (head_tree, head_tree)
    } else {
        let index = IndexCopy::now(executor, &of, &head, cancel).await?;
        let index_side = index.tree(executor, &of, &head, cancel).await?;
        // A path that is a folder on disk — a submodule's checkout, or a file
        // a folder replaced — keeps what the index holds, as in git's own
        // stash (`stash_working_tree` passes over a directory).
        let takes: Vec<String> = tracked
            .iter()
            .filter(|path| {
                !std::fs::symlink_metadata(workdir.join(path)).is_ok_and(|meta| meta.is_dir())
            })
            .cloned()
            .collect();
        index
            .take(executor, &of, &takes, &mut not_copied, cancel)
            .await?;
        (index_side, index.tree(executor, &of, &head, cancel).await?)
    };
    let untracked = untracked_tree(executor, &of, untracked, &mut not_copied, cancel).await?;
    let on = branch.as_deref().unwrap_or("(no branch)");
    let index = commit(
        executor,
        workdir,
        &index_side,
        &[head],
        &format!("index on {on}"),
        cancel,
    )
    .await?;
    let stash = commit(
        executor,
        workdir,
        &work,
        &[head, index],
        &format!("WIP on {on}"),
        cancel,
    )
    .await?;
    Ok(Some(WorkStash {
        commit: stash,
        untracked,
        not_copied,
    }))
}

/// Writes `tree` — a [`WorkStash`]'s untracked files — into `workdir` as
/// `git stash apply` puts a stash's back (git's `restore_untracked`): read
/// into an index of its own and checked out from there, so the worktree's
/// index and its tracked files stay as they are. A file already standing at
/// one of its paths is not written over, and git answers 1. The paths in
/// `leave` (git's spelling) are not written at all: they leave the index of
/// its own before the checkout.
pub async fn put_untracked(
    executor: &GitExecutor,
    workdir: &Path,
    git_dir: &Path,
    tree: &Oid,
    leave: &[Vec<u8>],
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    let index = ScratchFile::fresh(git_dir, "untracked-index").map_err(io_error)?;
    let read = isolated(workdir, git_dir, index.path())
        .arg("read-tree")
        .arg(tree.to_hex());
    executor.run(read, cancel).await?;
    forget(executor, workdir, git_dir, index.path(), leave, cancel).await?;
    let out = isolated(workdir, git_dir, index.path()).args(["checkout-index", "--all"]);
    executor.run(out, cancel).await.map(drop)
}

/// Takes `paths` (git's spelling) out of the temporary index `index`, each
/// in every stage it stands in; one the index does not have is passed over.
/// No paths is no run.
async fn forget<P: AsRef<[u8]>>(
    executor: &GitExecutor,
    workdir: &Path,
    git_dir: &Path,
    index: &Path,
    paths: &[P],
    cancel: &CancellationToken,
) -> Result<(), GitError> {
    if paths.is_empty() {
        return Ok(());
    }
    let names: Vec<u8> = paths
        .iter()
        .flat_map(|path| path.as_ref().iter().copied().chain([0]))
        .collect();
    let cmd = isolated(workdir, git_dir, index)
        .args(["update-index", "--force-remove", "-z", "--stdin"])
        .input(names);
    executor.run(cmd, cancel).await.map(drop)
}

/// The tree of a stash entry's untracked files (its third parent's), `None`
/// where it keeps none: what [`put_untracked`] writes once the rest of the
/// entry has landed by [`entry_apart`] (`session::stash_landing`).
pub async fn untracked_of(
    executor: &GitExecutor,
    workdir: &Path,
    entry: Oid,
    cancel: &CancellationToken,
) -> Result<Option<Oid>, GitError> {
    let rev = format!("{}^3^{{tree}}", entry.to_hex());
    object_of(executor, workdir, &rev, cancel).await
}

/// A stash entry taken apart for its apply ([`entry_apart`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntryApart {
    /// What `git stash apply` takes: the entry itself where nothing goes
    /// apart, else a copy of it on its first two parents — no third parent,
    /// no untracked files for git to write — whose tree leaves the files
    /// apart out. Nothing names the copy.
    pub applied: Oid,
    /// The files that go in apart once that landed ([`put_untracked`]): the
    /// entry's untracked files and its files at the paths asked for; `None`
    /// where there are none.
    pub files: Option<Oid>,
}

/// The stash entry `entry` taken apart for its apply
/// (`session::stash_landing`): its untracked files, and the files it holds
/// at `apart` (git's spelling) — plain files and links, a submodule's
/// commit staying in —, out of what git applies and in a tree of their
/// own.
pub async fn entry_apart(
    executor: &GitExecutor,
    workdir: &Path,
    git_dir: &Path,
    entry: Oid,
    apart: &[Vec<u8>],
    cancel: &CancellationToken,
) -> Result<EntryApart, GitError> {
    let untracked = untracked_of(executor, workdir, entry, cancel).await?;
    if apart.is_empty() && untracked.is_none() {
        return Ok(EntryApart {
            applied: entry,
            files: None,
        });
    }
    let (base, index, tree) = parts_of(executor, workdir, entry, cancel).await?;
    let (tree, files) = if apart.is_empty() {
        (tree, untracked)
    } else {
        lift_out(executor, workdir, git_dir, tree, untracked, apart, cancel).await?
    };
    let applied = commit(
        executor,
        workdir,
        &tree,
        &[base, index],
        "the tracked part of a stash entry",
        cancel,
    )
    .await?;
    Ok(EntryApart { applied, files })
}

/// `tree` without its plain files and links at `paths`, and those files in
/// `untracked`'s tree beside its own (an empty one where it is `None`) —
/// read in temporary indexes, their entries passed as `ls-files --stage`
/// gives them to `update-index --index-info`. Where none of `paths` is such
/// a file, the two trees as they were.
async fn lift_out(
    executor: &GitExecutor,
    workdir: &Path,
    git_dir: &Path,
    tree: Oid,
    untracked: Option<Oid>,
    paths: &[Vec<u8>],
    cancel: &CancellationToken,
) -> Result<(Oid, Option<Oid>), GitError> {
    let wanted: HashSet<&[u8]> = paths.iter().map(Vec::as_slice).collect();
    let rest = ScratchFile::fresh(git_dir, "apply-index").map_err(io_error)?;
    let read = isolated(workdir, git_dir, rest.path())
        .arg("read-tree")
        .arg(tree.to_hex());
    executor.run(read, cancel).await?;
    let listed = isolated(workdir, git_dir, rest.path()).args(["ls-files", "--stage", "-z"]);
    let out = executor.run(listed, cancel).await?;
    let (mut entries, mut lifted) = (Vec::new(), Vec::new());
    for record in out.stdout.split(|b| *b == 0) {
        let Some(tab) = record.iter().position(|b| *b == b'\t') else {
            continue;
        };
        if !record.starts_with(b"160000 ") && wanted.contains(&record[tab + 1..]) {
            entries.extend(record.iter().copied().chain([0]));
            lifted.push(&record[tab + 1..]);
        }
    }
    if lifted.is_empty() {
        return Ok((tree, untracked));
    }
    forget(executor, workdir, git_dir, rest.path(), &lifted, cancel).await?;
    let tree = write_tree(executor, workdir, git_dir, rest.path(), cancel).await?;
    let apart = ScratchFile::fresh(git_dir, "apart-index").map_err(io_error)?;
    if let Some(untracked) = untracked {
        let read = isolated(workdir, git_dir, apart.path())
            .arg("read-tree")
            .arg(untracked.to_hex());
        executor.run(read, cancel).await?;
    }
    let put = isolated(workdir, git_dir, apart.path())
        .args(["update-index", "-z", "--index-info"])
        .input(entries);
    executor.run(put, cancel).await?;
    let files = write_tree(executor, workdir, git_dir, apart.path(), cancel).await?;
    Ok((tree, Some(files)))
}

/// A stash entry's base, index commit and tree, read in one run.
async fn parts_of(
    executor: &GitExecutor,
    workdir: &Path,
    entry: Oid,
    cancel: &CancellationToken,
) -> Result<(Oid, Oid, Oid), GitError> {
    let hex = entry.to_hex();
    // One read names the parents and the entry's tree, a line each. No
    // `--end-of-options`: outside `--verify` rev-parse hands it back as a
    // line of its own (2.55), and every name here starts with the entry's
    // id.
    let cmd = GitCommand::new().cwd(workdir).arg("rev-parse").args([
        format!("{hex}^1"),
        format!("{hex}^2"),
        format!("{hex}^{{tree}}"),
    ]);
    let out = executor.run(cmd, cancel).await?;
    let named = out
        .stdout_utf8()
        .lines()
        .map(|line| oid_out(line, "git rev-parse"))
        .collect::<Result<Vec<_>, _>>()?;
    let [base, index, tree] = named[..] else {
        return Err(GitError::UnexpectedOutput {
            command: "git rev-parse".to_string(),
            message: "the stash entry's parents and tree did not come back".to_string(),
        });
    };
    Ok((base, index, tree))
}

/// Puts a copy on the record once the write it was made for answered:
/// what the paths held before, over what the write left — the index and
/// the working tree as the write leaves them where it landed, read as they
/// are now where it failed part-way. Nothing goes on where the write left
/// it all as it was (a write refused, paths no different from HEAD); a
/// write that took only paths it could not copy still goes on, its
/// `Not-copied:` alone. Whether a line went on.
///
/// The copy is stash-shaped, as `git stash` reads one: its tree the
/// working tree's side before, its first parent the base — what the write
/// left in the working tree — its second the index's side over the same
/// base, its third the untracked files that went. The base is HEAD itself
/// where it holds what HEAD does, else a commit made on HEAD for it
/// (`left by: <summary>`), which `Stands-on:` names so the graph draws the
/// copy on HEAD, the base no row. A `reset --hard`'s copy stands on the
/// commit it moved off: what it took is all the work over that commit.
///
/// The index side stands on the base, not on HEAD, because
/// `git stash apply --index` applies it as its parent-to-it difference (and
/// not at all where its tree is the first parent's): a stash entry made of
/// the copy (`restore`'s last way) then also puts back only what went from
/// the index. Which paths were staged, unstaged or untracked shows in the
/// trees, so the message does not say it.
pub async fn record_copy(
    executor: &GitExecutor,
    workdir: &Path,
    git_dir: &Path,
    copied: &Copied,
    landed: bool,
    cancel: &CancellationToken,
) -> Result<bool, GitError> {
    let of = CopyOf {
        workdir,
        git_dir,
        tracked: &copied.tracked,
        untracked: &copied.untracked_paths,
        operation: copied.operation,
        touches_index: copied.touches_index,
        moved: None,
    };
    let head_tree = copied.head_tree;
    let reset = copied.operation == CopyOperation::ResetHard;
    // Whether tracked work went, and the trees: the base's (what the write
    // left in the working tree), the index side's and the working tree's.
    let (tracked_taken, base_tree, index_side, work) = match &copied.before {
        None => (false, head_tree, head_tree, head_tree),
        Some(Before::Whole(before)) => {
            let left = if reset && landed {
                None
            } else {
                Some(left_by(executor, &of, copied, before, landed, cancel).await?)
            };
            let taken = left.is_none_or(|left| left != *before);
            match left {
                Some(left) if !reset => {
                    (taken, left.work, index_side_of(before, &left), before.work)
                }
                _ => (taken, head_tree, before.index, before.work),
            }
        }
        Some(Before::Part { work, index }) => {
            let mut not_copied = Vec::new();
            index
                .take(executor, &of, &copied.tracked, &mut not_copied, cancel)
                .await?;
            let left = index.tree(executor, &of, &copied.head, cancel).await?;
            (left != *work, left, left, *work)
        }
    };
    let untracked = if landed {
        copied.untracked
    } else {
        untracked_taken(executor, &of, copied.untracked, cancel).await?
    };
    let unnamed_taken = landed && !copied.not_copied.is_empty();
    if !tracked_taken && untracked.is_none() && !unnamed_taken {
        return Ok(false);
    }

    let base = base_of(executor, workdir, copied, &base_tree, cancel).await?;
    let on = copied.branch.as_deref().unwrap_or("(no branch)");
    let index = commit(
        executor,
        workdir,
        &index_side,
        &[base],
        &format!("index on {on}"),
        cancel,
    )
    .await?;
    let mut parents = vec![base, index];
    if let Some(tree) = &untracked {
        let made = format!("untracked files on {on}");
        parents.push(commit(executor, workdir, tree, &[], &made, cancel).await?);
    }
    let mut trailers = vec![
        ("Operation", copied.operation.word().to_string()),
        ("Worktree-path", workdir.to_string_lossy().into_owned()),
        ("Worktree", worktree_id(git_dir)),
    ];
    if let Some(branch) = &copied.branch {
        trailers.push(("Branch", branch.clone()));
    }
    trailers.extend(
        copied
            .not_copied
            .iter()
            .map(|path| ("Not-copied", path.clone())),
    );
    if let Some((reference, old, new)) = &copied.moved {
        trailers.push(("Moved", moved_value(reference, old, new)));
    }
    if base != copied.head {
        trailers.push(("Stands-on", copied.head.to_hex()));
    }
    trailers.push(("Nonce", nonce()));
    let copy = commit(
        executor,
        workdir,
        &work,
        &parents,
        &message(&copied.summary, &trailers),
        cancel,
    )
    .await?;
    append(executor, workdir, git_dir, &copy, &copied.summary, cancel).await?;
    Ok(true)
}

/// What the write left at the copy's tracked paths, whole files. A write
/// that landed says so itself: an unstaged row's discard takes the working
/// tree back to the index and leaves the index; a staged row's takes both
/// back to HEAD, read off the index now. A write that failed part-way is
/// read as it is now.
async fn left_by(
    executor: &GitExecutor,
    of: &CopyOf<'_>,
    copied: &Copied,
    before: &Sides,
    landed: bool,
    cancel: &CancellationToken,
) -> Result<Sides, GitError> {
    let head = &copied.head;
    if landed && !copied.touches_index {
        return Ok(Sides {
            index: before.index,
            work: before.index,
        });
    }
    let now = IndexCopy::now(executor, of, head, cancel).await?;
    let index = now.tree(executor, of, head, cancel).await?;
    if landed {
        return Ok(Sides { index, work: index });
    }
    let mut not_copied = Vec::new();
    now.take(executor, of, of.tracked, &mut not_copied, cancel)
        .await?;
    let work = now.tree(executor, of, head, cancel).await?;
    Ok(Sides { index, work })
}

/// The commit a copy stands on: HEAD where `tree` (what the write left in
/// the working tree) is HEAD's own, else a commit of it made on HEAD.
async fn base_of(
    executor: &GitExecutor,
    workdir: &Path,
    copied: &Copied,
    tree: &Oid,
    cancel: &CancellationToken,
) -> Result<Oid, GitError> {
    if *tree == copied.head_tree {
        return Ok(copied.head);
    }
    let made = format!("left by: {}", copied.summary);
    commit(executor, workdir, tree, &[copied.head], &made, cancel).await
}

/// HEAD's commit, its tree and the branch it has out (none while
/// detached); none while HEAD has no commit.
async fn head_of(
    executor: &GitExecutor,
    workdir: &Path,
    cancel: &CancellationToken,
) -> Result<Option<(Oid, Oid, Option<String>)>, GitError> {
    let Some(head) = commit_of(executor, workdir, "HEAD", cancel).await? else {
        return Ok(None);
    };
    // The tree by the commit's id, so both are the same HEAD's; the branch
    // by HEAD's full name, which is `HEAD` itself while detached.
    let cmd = GitCommand::new()
        .cwd(workdir)
        .arg("rev-parse")
        .arg(format!("{}^{{tree}}", head.to_hex()))
        .args(["--symbolic-full-name", "HEAD"]);
    let out = executor.run(cmd, cancel).await?;
    let text = out.stdout_utf8();
    let mut lines = text.lines();
    let tree = oid_out(lines.next().unwrap_or_default(), "git rev-parse")?;
    let branch = lines
        .next()
        .and_then(|name| name.trim().strip_prefix("refs/heads/"))
        .map(str::to_string);
    Ok(Some((head, tree, branch)))
}

/// The copy's index side, over the same base as its working tree's: what
/// the write took from the index, put on what it left in the working tree.
/// The index untouched (an unstaged row's discard), that is the base
/// itself; the index left as the working tree was (a
/// staged row's discard, back to HEAD in both), the index as it was. A
/// write that failed part-way, leaving the two apart where it changed the
/// index, keeps the index as it was.
fn index_side_of(before: &Sides, left: &Sides) -> Oid {
    if left.index == before.index {
        left.work
    } else {
        before.index
    }
}

/// The untracked files a write that failed part-way did take: the copy's
/// untracked tree less what still stands. None where nothing went.
async fn untracked_taken(
    executor: &GitExecutor,
    of: &CopyOf<'_>,
    untracked: Option<Oid>,
    cancel: &CancellationToken,
) -> Result<Option<Oid>, GitError> {
    let Some(tree) = untracked else {
        return Ok(None);
    };
    let cmd = GitCommand::new()
        .cwd(of.workdir)
        .args(["ls-tree", "-r", "-z", "--name-only", "--end-of-options"])
        .arg(tree.to_hex());
    let out = executor.run(cmd, cancel).await?;
    let standing: Vec<String> = out
        .stdout
        .split(|b| *b == 0)
        .filter(|path| !path.is_empty())
        .map(|path| String::from_utf8_lossy(path).into_owned())
        .filter(|path| std::fs::symlink_metadata(of.workdir.join(path)).is_ok())
        .collect();
    if standing.is_empty() {
        return Ok(Some(tree));
    }
    let index = ScratchFile::fresh(of.git_dir, "copy-index").map_err(io_error)?;
    let read = isolated(of.workdir, of.git_dir, index.path())
        .arg("read-tree")
        .arg(tree.to_hex());
    executor.run(read, cancel).await?;
    forget(
        executor,
        of.workdir,
        of.git_dir,
        index.path(),
        &standing,
        cancel,
    )
    .await?;
    let left = write_tree(executor, of.workdir, of.git_dir, index.path(), cancel).await?;
    let empty = empty_tree(executor, of.workdir, cancel).await?;
    Ok((left != empty).then_some(left))
}

/// The untracked `paths` as a tree of their own, from an empty index; none
/// where nothing of them is taken.
async fn untracked_tree(
    executor: &GitExecutor,
    of: &CopyOf<'_>,
    paths: &[String],
    not_copied: &mut Vec<String>,
    cancel: &CancellationToken,
) -> Result<Option<Oid>, GitError> {
    if paths.is_empty() {
        return Ok(None);
    }
    let index = IndexCopy {
        file: ScratchFile::fresh(of.git_dir, "copy-index").map_err(io_error)?,
    };
    index.take(executor, of, paths, not_copied, cancel).await?;
    let tree = write_tree(executor, of.workdir, of.git_dir, index.file.path(), cancel).await?;
    let empty = empty_tree(executor, of.workdir, cancel).await?;
    Ok((tree != empty).then_some(tree))
}

/// What git's no over a path tried on its own is to the command log
/// ([`IndexCopy::take_as`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Refusal {
    /// An answer: the path is left out and the work goes on.
    Answer,
    /// A failure, git's words under its row: the write is turned down over
    /// the path (`RepoSession::hold_reset`), and the report sends the reader
    /// to that row for the reason (`ReportKind::CopyRefused`).
    Failure,
}

/// A temporary index, dropped with the handle.
#[derive(Debug)]
struct IndexCopy {
    file: ScratchFile,
}

impl IndexCopy {
    /// One begun from what the worktree's own index holds now: a copy
    /// of its file, dated as the file is. With no index file yet, HEAD's
    /// tree is read in.
    ///
    /// The date is part of what the index says: an entry stamped in the
    /// same instant the index was written may hide a later change of the
    /// same size, and git looks into such a file rather than trust its stat
    /// ("racy git"). A copy dated when it was made would trust it, and
    /// copy the file as the index has it. Read before the bytes, so a
    /// newer index under it only makes more entries looked into. The date
    /// is set by hand: `std::fs::copy` keeps it on Windows but not on Linux,
    /// where alone the miss shows.
    async fn now(
        executor: &GitExecutor,
        of: &CopyOf<'_>,
        head: &Oid,
        cancel: &CancellationToken,
    ) -> Result<Self, GitError> {
        let file = ScratchFile::fresh(of.git_dir, "copy-index").map_err(io_error)?;
        let index = of.git_dir.join("index");
        let copied = std::fs::metadata(&index)
            .and_then(|meta| meta.modified())
            .and_then(|written| {
                std::fs::copy(&index, file.path())?;
                std::fs::File::options()
                    .write(true)
                    .open(file.path())?
                    .set_modified(written)
            });
        match copied {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                let read = isolated(of.workdir, of.git_dir, file.path())
                    .arg("read-tree")
                    .arg(head.to_hex());
                executor.run(read, cancel).await?;
            }
            Err(error) => return Err(io_error(error)),
        }
        Ok(Self { file })
    }

    /// The tree the index holds. A path in conflict takes HEAD's version
    /// (gone where HEAD has none) — the work is the working tree's — since
    /// `write-tree` writes nothing over an unmerged entry (exit 128).
    async fn tree(
        &self,
        executor: &GitExecutor,
        of: &CopyOf<'_>,
        head: &Oid,
        cancel: &CancellationToken,
    ) -> Result<Oid, GitError> {
        let cmd = isolated(of.workdir, of.git_dir, self.file.path())
            .arg("write-tree")
            .answers_by_code(128);
        let out = executor.run_unchecked(cmd, cancel).await?;
        if out.code == 0 {
            return oid_out(&out.stdout_utf8(), "git write-tree");
        }
        self.settle_conflicts(executor, of, head, cancel).await?;
        write_tree(executor, of.workdir, of.git_dir, self.file.path(), cancel).await
    }

    async fn settle_conflicts(
        &self,
        executor: &GitExecutor,
        of: &CopyOf<'_>,
        head: &Oid,
        cancel: &CancellationToken,
    ) -> Result<(), GitError> {
        let unmerged = isolated(of.workdir, of.git_dir, self.file.path()).args([
            "ls-files",
            "--unmerged",
            "-z",
        ]);
        let out = executor.run(unmerged, cancel).await?;
        let mut paths: Vec<String> = out
            .stdout
            .split(|b| *b == 0)
            .filter_map(|record| {
                let record = String::from_utf8_lossy(record);
                record.split_once('\t').map(|(_, path)| path.to_string())
            })
            .collect();
        paths.sort();
        paths.dedup();
        let index = self.file.path();
        forget(executor, of.workdir, of.git_dir, index, &paths, cancel).await?;
        // `--index-info` reads `ls-tree`'s lines as they are.
        let mut entries = Vec::new();
        for batch in path_batches(&paths) {
            let listed = GitCommand::new()
                .cwd(of.workdir)
                .args(["ls-tree", "-z", "--full-tree", "--end-of-options"])
                .arg(head.to_hex())
                .arg("--")
                .args(batch.iter().map(|path| literal_pathspec(path)));
            entries.extend(executor.run(listed, cancel).await?.stdout);
        }
        if entries.is_empty() {
            return Ok(());
        }
        let put = isolated(of.workdir, of.git_dir, index)
            .args(["update-index", "-z", "--index-info"])
            .input(entries);
        executor.run(put, cancel).await.map(drop)
    }

    /// [`Self::take_as`] for work that goes on without a path git will not
    /// take.
    async fn take(
        &self,
        executor: &GitExecutor,
        of: &CopyOf<'_>,
        paths: &[String],
        not_copied: &mut Vec<String>,
        cancel: &CancellationToken,
    ) -> Result<(), GitError> {
        self.take_as(executor, of, paths, Refusal::Answer, not_copied, cancel)
            .await
    }

    /// Takes `paths` from the working tree as `add --all` takes them — a
    /// path no longer there goes from the index. A path git will not take
    /// is left as it was and goes into `not_copied`.
    ///
    /// One such path fails the whole run it is in, and nothing of that run
    /// goes into the index: the run is cut in four and each part tried, down
    /// to the path on its own. A refused path then costs at most four gits a
    /// cut, however many paths stand beside it — the write waits for them
    /// all. Cut in two, one would cost as many, and a run of mostly refused
    /// paths more. The no of a run still to be cut is an answer in the log,
    /// whatever `refusal` makes of the path's own.
    async fn take_as(
        &self,
        executor: &GitExecutor,
        of: &CopyOf<'_>,
        paths: &[String],
        refusal: Refusal,
        not_copied: &mut Vec<String>,
        cancel: &CancellationToken,
    ) -> Result<(), GitError> {
        let index = self.file.path();
        // `add` refuses a pathspec that matches nothing, and a path gone from
        // the disk and the index alike matches nothing.
        let (present, missing): (Vec<&String>, Vec<&String>) = paths
            .iter()
            .partition(|path| std::fs::symlink_metadata(of.workdir.join(path.as_str())).is_ok());
        forget(executor, of.workdir, of.git_dir, index, &missing, cancel).await?;
        // `--sparse`: in a sparse checkout `add` refuses a path outside its
        // definition (exit 1), which a temporary index has no reason to. The
        // byte copy carries the skip-worktree bits too; git drops a file's
        // bit when it reads the file on disk.
        let add = |run: &[&String]| {
            let cmd = isolated(of.workdir, of.git_dir, index)
                .args(["add", "--sparse", "--all", "--force", "--"])
                .args(run.iter().map(|path| literal_pathspec(path)));
            if run.len() == 1 && refusal == Refusal::Failure {
                cmd
            } else {
                cmd.answers_by_code(128)
            }
        };
        let mut runs: Vec<&[&String]> = path_batches(&present).collect();
        runs.reverse();
        while let Some(run) = runs.pop() {
            if executor.run_unchecked(add(run), cancel).await?.code == 0 {
                continue;
            }
            let [refused] = run else {
                runs.extend(run.chunks(run.len().div_ceil(4)).rev());
                continue;
            };
            if !not_copied.contains(refused) {
                not_copied.push(refused.to_string());
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::recorded_whole;

    fn names(paths: &[&str]) -> Vec<String> {
        paths.iter().map(|p| (*p).to_string()).collect()
    }

    #[test]
    fn a_discard_is_recorded_whole_unless_a_path_cannot_be_copied() {
        let not_copied = names(&["art/cover.psd"]);
        assert!(recorded_whole(
            false,
            &not_copied,
            &names(&["a.txt", "b.txt"])
        ));
        assert!(!recorded_whole(
            false,
            &not_copied,
            &names(&["a.txt", "art/cover.psd"])
        ));
        assert!(recorded_whole(false, &[], &names(&["art/cover.psd"])));
    }

    #[test]
    fn nothing_is_recorded_before_the_first_commit() {
        assert!(!recorded_whole(true, &[], &names(&["a.txt"])));
    }
}
