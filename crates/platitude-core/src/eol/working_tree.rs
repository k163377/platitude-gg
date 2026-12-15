//! What the files on disk look like, as git reports them.

use std::path::Path;

use tokio_util::sync::CancellationToken;

use crate::error::GitError;
use crate::process::{GitCommand, GitExecutor, literal_pathspec};

use super::Eol;

/// Files above this size are not sampled: `ls-files --eol` reads the whole
/// working-tree file to fill its `w/` column, so what one costs is its own
/// bytes (ci/baseline/code-costs-windows-x64.md).
const SAMPLE_MAX_BYTES: u64 = 1 << 20;

/// How many bytes of paths one git is handed by name: Windows starts no
/// process whose command line passes 32767 characters, and a name costs its
/// pathspec's prefix besides (`lfs::filtered` cuts its `check-attr` the same
/// way).
const NAMED_BYTES: usize = 24_000;

/// `paths` as the pathspecs that name them to one git, or `None` where one
/// command line does not hold them all ([`NAMED_BYTES`]): the read is then
/// of the whole tree, its caller keeping what it asked about.
///
/// What a read of the working tree is handed where a status read has listed
/// the files it is about: named, git goes to those files alone, where the
/// same read with no name looks at every file of the tree — `ls-files
/// --others` walks its directories, a `diff` against the index stats each
/// tracked file (ci/baseline/code-costs-windows-x64.md).
pub fn by_name(paths: &[&str]) -> Option<Vec<String>> {
    let named: Vec<String> = paths.iter().map(|p| literal_pathspec(p)).collect();
    let bytes: usize = named.iter().map(|p| p.len() + 1).sum();
    (bytes <= NAMED_BYTES).then_some(named)
}

/// What the bytes of the untracked files `paths` look like, in one spawn
/// instead of a patch per file. For a new file the shape is the whole
/// answer, except [`Shape::Mixed`], whose line count only the patch gives.
///
/// `paths` are the untracked files a status read listed ([`by_name`]), so
/// none listed is nothing to ask and no spawn.
pub async fn untracked_shapes(
    executor: &GitExecutor,
    workdir: &Path,
    paths: &[&str],
    cancel: &CancellationToken,
) -> Result<Vec<(String, Shape)>, GitError> {
    if paths.is_empty() {
        return Ok(Vec::new());
    }
    let mut cmd = GitCommand::new().cwd(workdir).args([
        "ls-files",
        "--eol",
        "-z",
        "--others",
        "--exclude-standard",
    ]);
    if let Some(named) = by_name(paths) {
        cmd = cmd.arg("--").args(named);
    }
    let out = executor.run(cmd, cancel).await?;
    Ok(working_tree_shapes(&out.stdout))
}

/// An untracked file's patch against nothing: the line count of a
/// [`Shape::Mixed`] file. git's text conversion stays out — a textconv
/// describes what it prints, not the bytes, and one that fails would fail
/// the read on every look.
pub async fn untracked_patch(
    executor: &GitExecutor,
    workdir: &Path,
    path: &str,
    cancel: &CancellationToken,
) -> Result<Vec<u8>, GitError> {
    // Exit 1 (the sides differ) is the normal case. The arguments are file
    // names, not pathspecs — no magic prefix.
    let cmd = GitCommand::new()
        .cwd(workdir)
        .answers_by_code(1)
        .args([
            "diff",
            "--no-ext-diff",
            "--no-textconv",
            "--no-index",
            "--",
            "/dev/null",
        ])
        .arg(path);
    let out = executor.run_unchecked(cmd, cancel).await?;
    if out.code != 0 && out.code != 1 {
        return Err(GitError::Failed {
            command: format!("git diff --no-index /dev/null {path}"),
            code: out.code,
            stderr: out.stderr_utf8().trim().to_string(),
        });
    }
    Ok(out.stdout)
}

/// What a file's bytes on disk look like, as `ls-files --eol` reports them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// Every line ends the same way.
    Uniform(Eol),
    /// Both endings are in there.
    Mixed,
    /// No endings at all, not text, or not checked out — nothing to say and
    /// nothing to vote with.
    Nothing,
}

/// Reads `ls-files --eol -z` output into one shape per path, in the order
/// git listed them.
///
/// Reads the `w/` column — the bytes on disk, the space a new file's patch
/// is read in. `i/` differs only where git converts, and there none of this
/// is asked.
pub fn working_tree_shapes(stdout: &[u8]) -> Vec<(String, Shape)> {
    let mut out = Vec::new();
    for record in stdout.split(|b| *b == 0).filter(|r| !r.is_empty()) {
        let text = String::from_utf8_lossy(record);
        // `i/lf    w/crlf  attr/                 \t<path>`
        let Some((columns, path)) = text.split_once('\t') else {
            continue;
        };
        let working_tree = columns
            .split_whitespace()
            .find_map(|c| c.strip_prefix("w/"))
            .unwrap_or_default();
        let shape = match working_tree {
            "lf" => Shape::Uniform(Eol::Lf),
            "crlf" => Shape::Uniform(Eol::Crlf),
            "mixed" => Shape::Mixed,
            _ => Shape::Nothing,
        };
        out.push((path.to_string(), shape));
    }
    out
}

/// The working-tree ending of each path git can name one for, with the index it
/// came in at. Unusable samples are simply absent.
pub(super) async fn working_tree_endings(
    executor: &GitExecutor,
    workdir: &Path,
    paths: &[String],
    cancel: &CancellationToken,
) -> Result<Vec<(usize, Eol)>, GitError> {
    let mut cmd = GitCommand::new()
        .cwd(workdir)
        .args(["ls-files", "--eol", "-z", "--"]);
    for p in paths {
        cmd = cmd.arg(literal_pathspec(p));
    }
    let out = executor.run(cmd, cancel).await?;

    let mut found: Vec<(usize, Eol)> = Vec::new();
    for (path, shape) in working_tree_shapes(&out.stdout) {
        let Shape::Uniform(eol) = shape else { continue };
        if let Some(index) = paths.iter().position(|p| *p == path) {
            found.push((index, eol));
        }
    }
    // git answers in its own order; the caller's ranking decides who votes.
    found.sort_by_key(|(index, _)| *index);
    Ok(found)
}

pub(super) fn readable(workdir: &Path, path: &str) -> bool {
    let Ok(meta) = std::fs::metadata(workdir.join(path)) else {
        return false;
    };
    meta.is_file() && meta.len() <= SAMPLE_MAX_BYTES
}
