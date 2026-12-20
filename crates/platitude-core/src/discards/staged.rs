//! The work at some paths of a worktree staged onto a tree in an index of
//! its own (`session::stash_landing`): what the worktree's own index would
//! hold with that work staged, made with nothing written to that index.

use std::path::Path;

use tokio_util::sync::CancellationToken;

use super::record::{as_added, io_error, write_tree};
use crate::error::GitError;
use crate::oid::Oid;
use crate::process::{GitExecutor, literal_pathspec, path_batches};
use crate::scratch::ScratchFile;

/// [`staged_onto`]'s answer. The records are `ls-files --stage` lines
/// without their NUL (`<mode> <object> <stage>\t<path>`), as
/// `update-index --index-info` takes them back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StagedOnto {
    /// The tree the index of its own holds, the work staged.
    pub tree: Oid,
    /// Each path's entry there.
    pub staged: Vec<Vec<u8>>,
    /// Each path's entry in the tree it began from.
    pub before: Vec<Vec<u8>>,
}

/// The work at `paths` (as a status lists them) staged onto `tree` by
/// `git add` in an index of its own begun from `tree`: what `add` in the
/// worktree's own index would make of it — the same filters, the same line
/// endings, turned down where that would be (`record::as_added`).
pub async fn staged_onto(
    executor: &GitExecutor,
    workdir: &Path,
    git_dir: &Path,
    tree: Oid,
    paths: &[String],
    cancel: &CancellationToken,
) -> Result<StagedOnto, GitError> {
    let index = ScratchFile::fresh(git_dir, "stage-index").map_err(io_error)?;
    let read = as_added(workdir, git_dir, index.path())
        .arg("read-tree")
        .arg(tree.to_hex());
    executor.run(read, cancel).await?;
    let before = listed(executor, workdir, git_dir, index.path(), paths, cancel).await?;
    for batch in path_batches(paths) {
        let add = as_added(workdir, git_dir, index.path())
            .args(["add", "--"])
            .args(batch.iter().map(|path| literal_pathspec(path)));
        executor.run(add, cancel).await?;
    }
    let staged = listed(executor, workdir, git_dir, index.path(), paths, cancel).await?;
    let tree = write_tree(executor, workdir, git_dir, index.path(), cancel).await?;
    Ok(StagedOnto {
        tree,
        staged,
        before,
    })
}

/// The entries the index `index` holds at `paths`.
async fn listed(
    executor: &GitExecutor,
    workdir: &Path,
    git_dir: &Path,
    index: &Path,
    paths: &[String],
    cancel: &CancellationToken,
) -> Result<Vec<Vec<u8>>, GitError> {
    let mut records = Vec::new();
    for batch in path_batches(paths) {
        let cmd = as_added(workdir, git_dir, index)
            .args(["ls-files", "--stage", "-z", "--"])
            .args(batch.iter().map(|path| literal_pathspec(path)));
        let out = executor.run(cmd, cancel).await?;
        let found = out.stdout.split(|b| *b == 0).filter(|r| !r.is_empty());
        records.extend(found.map(<[u8]>::to_vec));
    }
    Ok(records)
}
