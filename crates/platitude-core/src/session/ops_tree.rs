//! What the tree's writes (`writes::TreeWrite`) lean on beyond their own
//! arms: what a move can leave behind, and the worktrees a removal takes
//! off the joins at the press.

use super::*;

impl RepoSession {
    /// Notes the other worktrees' holds again from the listing in hand, less
    /// the removals under way, and reads the refs for them: the chip, the
    /// branch's mark and the walk's starting point go with the press. The app
    /// hides them at once (`GraphModel.setGone`); this is what keeps every
    /// joins after it — the write's own refs read among them — from drawing
    /// them back, so nothing flickers when the app lets go. Refused, they come
    /// back with the listing behind the write and the refs read it asks for.
    pub(super) fn note_worktrees_going(self: &Arc<Self>) {
        let Some(workdir) = self.workdir() else {
            return;
        };
        let listed = Arc::clone(&relock(&self.worktrees_listed));
        // No listing yet: the first is left out of already.
        if listed.is_empty() {
            return;
        }
        let worktrees = super::removals::left_out(listed.as_ref().clone(), self);
        if self.note_worktree_holders(&worktrees, &workdir).joins {
            self.refresh_refs();
        }
    }
}

impl RepoSession {
    /// [`Self::moving_off`] for a switch to `target`: where it starts from is
    /// read for that alone, so neither is once the page has been left.
    pub(super) async fn moving_off_by(
        &self,
        exec: &GitExecutor,
        repo: &RepoInfo,
        target: &CheckoutTarget,
        cancel: &CancellationToken,
    ) -> Result<Vec<Oid>, GitError> {
        if self.page_left() {
            return Ok(Vec::new());
        }
        let moved = moved_by(exec, repo, target, cancel).await?;
        self.moving_off(exec, repo, &moved.revs).await
    }
}

/// What a move starts from ([`moved_by`]).
pub(super) struct MovedBy {
    /// What the move can leave behind, the revs [`RepoSession::moving_off`]
    /// reads: a detached HEAD's commit — a branch's stays with the branch —
    /// and the branch a `ForceCreate` moves from under it.
    pub(super) revs: Vec<String>,
    /// The branch HEAD stands on, its full ref; `None` detached.
    pub(super) on: Option<String>,
}

/// Where a move to `target` starts from, read once ([`MovedBy`]).
pub(super) async fn moved_by(
    exec: &GitExecutor,
    repo: &RepoInfo,
    target: &CheckoutTarget,
    cancel: &CancellationToken,
) -> Result<MovedBy, GitError> {
    let mut revs = Vec::new();
    let cmd = GitCommand::new()
        .cwd(&repo.workdir)
        .args(["symbolic-ref", "--quiet", "HEAD"])
        .answers_by_code(1);
    let head = exec.run_unchecked(cmd, cancel).await?;
    let on = (head.code == 0).then(|| head.stdout_utf8().trim().to_string());
    if on.is_none() {
        revs.push("HEAD".to_string());
    }
    if let CheckoutTarget::ForceCreate { local, .. } = target {
        revs.push(format!("refs/heads/{local}"));
    }
    Ok(MovedBy { revs, on })
}
