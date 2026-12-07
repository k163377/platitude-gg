//! Offline "remote" fixtures: a bare repository served over `file://`
//! (実装計画 §10).

use std::path::PathBuf;

use platitude_core::remote::{Owners, Remote, RemoteBranch, RemoteTag, TrackedBranch};

use crate::support::TestRepo;

/// A branch on a remote, by its two names.
pub fn far(remote: &str, branch: &str) -> RemoteBranch {
    RemoteBranch {
        remote: remote.to_string(),
        branch: branch.to_string(),
    }
}

/// The row `<remote>/<branch>` — the remote-tracking branch as a clone of
/// that remote lists it, under the refspec `git remote add` writes — read
/// as a press on it is (`TrackedBranch::listed`).
pub fn row(remote: &str, branch: &str) -> TrackedBranch {
    let owner = Remote {
        name: remote.to_string(),
        fetch: vec![format!("+refs/heads/*:refs/remotes/{remote}/*")],
        ..Remote::default()
    };
    TrackedBranch::listed(&format!("{remote}/{branch}"), &Owners::of_remotes(&[owner]))
        .expect("a remote's row")
}

/// A tag on a remote, by its two names.
pub fn far_tag(remote: &str, tag: &str) -> RemoteTag {
    RemoteTag {
        remote: remote.to_string(),
        tag: tag.to_string(),
    }
}

/// A bare repository serving as `origin`, plus a working clone of it.
pub fn origin_and_clone() -> (TestRepo, TestRepo) {
    let mut seed = TestRepo::init();
    seed.commit_file("a.txt", "one\n", "root");

    let mut bare = TestRepo::init();
    // Reuse the temp dir machinery, then turn the repo into a bare mirror.
    let bare_path = bare.path.clone();
    bare.git_in(&bare_path, &["config", "core.bare", "true"]);
    seed.git(&["remote", "add", "origin", &bare.file_url()]);
    seed.git(&["push", "origin", "main"]);
    (bare, seed)
}

/// A `--depth`-limited clone of a fresh linear history: the source, the
/// clone's path, and the commits the clone actually holds, oldest first.
///
/// The first of those is the edge, which git grafts as parentless — `%P`
/// comes back empty and `<edge>~1` exits 1, the same answers the real
/// first commit gives. The clone sits beside the source's own worktree,
/// so the returned `TestRepo` is what keeps it on disk.
/// `--depth` needs a `file://` URL; git ignores it on a plain local path.
pub fn shallow_clone(commits: usize, depth: usize) -> (TestRepo, PathBuf, Vec<String>) {
    let mut source = TestRepo::init();
    for i in 1..=commits {
        source.commit_file("f.txt", &format!("{i}\n"), &format!("c{i}"));
    }
    let beside = source
        .path
        .parent()
        .expect("the repo sits inside its temp dir")
        .to_path_buf();
    let url = source.file_url();
    source.git_in(
        &beside,
        &["clone", "--depth", &depth.to_string(), &url, "shallow"],
    );
    let clone = beside.join("shallow");
    let held = source.git_in(&clone, &["rev-list", "--reverse", "HEAD"]);
    let held = held.lines().map(str::to_string).collect();
    (source, clone, held)
}

/// A branch of our own on the remote, pushed and tracked: its tip as the
/// screen shows it (the remote-tracking ref).
pub fn a_branch_over_there(work: &mut TestRepo, name: &str) -> String {
    work.git(&["switch", "-c", name]);
    work.commit_file(&format!("{name}.txt"), "ours\n", "our work");
    work.git(&["push", "-u", "origin", name]);
    work.git(&["switch", "main"]);
    work.git(&["rev-parse", &format!("origin/{name}")])
}

/// Someone else's push to `branch` after our last fetch: `file`, committed
/// as `message` in a clone of their own. Returns the tip it left over
/// there, which this clone has never seen.
pub fn moved_over_there(bare: &TestRepo, branch: &str, file: &str, message: &str) -> String {
    let mut other = TestRepo::init();
    other.git(&["remote", "add", "origin", &bare.file_url()]);
    other.git(&["fetch", "origin"]);
    other.git(&[
        "switch",
        "--force-create",
        branch,
        &format!("origin/{branch}"),
    ]);
    let tip = other.commit_file_id(file, "theirs\n", message);
    other.git(&["push", "origin", branch]);
    tip
}
