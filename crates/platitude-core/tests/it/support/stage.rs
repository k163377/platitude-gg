//! The working tree's status and diffs, the index's content and the
//! fingerprints that partial staging checks.

use std::path::Path;

use platitude_core::details::{self, DiffTarget};
use platitude_core::error::GitError;
use platitude_core::parse::diff::{FilePatch, parse_patch};
use platitude_core::process::GitExecutor;
use platitude_core::repo::RepoInfo;
use platitude_core::status;
use tokio_util::sync::CancellationToken;

use super::TestRepo;
use super::exec::env;

/// Staged / unstaged / untracked paths of the current status.
pub async fn buckets(repo: &TestRepo) -> (Vec<String>, Vec<String>, Vec<String>) {
    let (exec, cancel) = env();
    let s = status::load(&exec, &repo.path, &cancel)
        .await
        .expect("status");
    let collect = |it: &mut dyn Iterator<Item = &status::StatusItem>| {
        let mut v: Vec<String> = it.map(|i| i.path().to_string()).collect();
        v.sort();
        v
    };
    (
        collect(&mut s.staged()),
        collect(&mut s.unstaged()),
        collect(&mut s.untracked()),
    )
}

/// Content of a path in the index (what a commit would record).
pub fn indexed(repo: &mut TestRepo, path: &str) -> String {
    repo.git(&["show", &format!(":{path}")])
}

/// The fingerprint the UI would carry: taken from the same diff the
/// selection addresses, before anything changes it.
pub async fn fp(repo_info: &RepoInfo, target: &DiffTarget) -> u64 {
    let (exec, cancel) = env();
    file_diff_with_fingerprint(&exec, &repo_info.workdir, target, &cancel)
        .await
        .expect("diff for fingerprint")
        .1
}

pub async fn file_diff(
    executor: &GitExecutor,
    workdir: &Path,
    target: &DiffTarget,
    cancel: &CancellationToken,
) -> Result<Vec<FilePatch>, GitError> {
    file_diff_with_fingerprint(executor, workdir, target, cancel)
        .await
        .map(|(patches, _)| patches)
}

pub async fn file_diff_with_fingerprint(
    executor: &GitExecutor,
    workdir: &Path,
    target: &DiffTarget,
    cancel: &CancellationToken,
) -> Result<(Vec<FilePatch>, u64), GitError> {
    let raw = details::file_diff_raw(executor, workdir, target, cancel).await?;
    Ok((parse_patch(&raw), details::fingerprint(&raw)))
}
