//! What a stopped operation says of itself: how far it has got, and what its
//! two sides are called.

use std::path::Path;

use tokio_util::sync::CancellationToken;

use crate::integrate::InProgress;
use crate::opstate;
use crate::process::{GitCommand, GitExecutor};

/// How far a stepped operation has got ("commit 3 of 7").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    pub current: u32,
    pub total: u32,
}

/// What to call the two sides of a conflict, for whatever operation is
/// stopped. Either may be empty when git left nothing to name it by.
///
/// During a rebase the two swap over: `ours` is the upstream being landed
/// on, `theirs` the commits being replayed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sides {
    /// The side already in place (`--ours`).
    pub ours: String,
    /// The side being brought in (`--theirs`).
    pub theirs: String,
}

/// Reads what the stopped operation's two sides are called.
///
/// Where each name comes from (pinned by
/// `what_a_stopped_operation_says_about_its_two_sides`):
///
/// | operation | ours | theirs |
/// |---|---|---|
/// | rebase | `rebase-*/onto`, named | `rebase-*/head-name`, a full ref |
/// | merge | the current branch | `MERGE_HEAD`, named |
/// | cherry-pick | the current branch | `CHERRY_PICK_HEAD`, named |
/// | revert | the current branch | `REVERT_HEAD`, named |
///
/// `branch` is the current branch as the caller's status read it (`None`
/// detached: no name), handed in so each tick does not read HEAD again.
/// `git_dir` is the worktree's own (`RepoInfo::git_dir`), where the
/// rebase keeps its state.
pub async fn sides(
    executor: &GitExecutor,
    workdir: &Path,
    git_dir: &Path,
    op: InProgress,
    branch: Option<&str>,
    cancel: &CancellationToken,
) -> Sides {
    if op == InProgress::Rebase {
        // Either backend may hold the rebase (one begun at the command line
        // may be `apply`).
        let either = |name: &str| {
            let merge = opstate::git_file(git_dir, &format!("rebase-merge/{name}"));
            if merge.is_empty() {
                opstate::git_file(git_dir, &format!("rebase-apply/{name}"))
            } else {
                merge
            }
        };
        let onto = either("onto");
        return Sides {
            ours: name_of(executor, workdir, &onto, cancel).await,
            theirs: short_ref(&either("head-name")),
        };
    }

    let ours = branch.unwrap_or_default().to_string();
    let pseudo_ref = match op {
        InProgress::Merge => opstate::MERGE_HEAD,
        InProgress::CherryPick => opstate::CHERRY_PICK_HEAD,
        InProgress::Revert => opstate::REVERT_HEAD,
        // Answered above; an empty rev names nothing.
        InProgress::Rebase => "",
    };
    Sides {
        ours,
        theirs: name_of(executor, workdir, pseudo_ref, cancel).await,
    }
}

/// The branch name a commit is reachable by (`main~3` for an older one),
/// empty when git cannot name one.
async fn name_of(
    executor: &GitExecutor,
    workdir: &Path,
    rev: &str,
    cancel: &CancellationToken,
) -> String {
    if rev.is_empty() {
        return String::new();
    }
    let cmd = GitCommand::new().cwd(workdir).args([
        "name-rev",
        "--name-only",
        "--refs=refs/heads/*",
        rev,
    ]);
    let Ok(out) = executor.run(cmd, cancel).await else {
        return String::new();
    };
    let name = out.stdout_utf8().trim().to_string();
    // git says "undefined" for a commit no branch reaches.
    if name == "undefined" {
        String::new()
    } else {
        name
    }
}

fn short_ref(full: &str) -> String {
    full.trim_prefix("refs/heads/").to_string()
}
