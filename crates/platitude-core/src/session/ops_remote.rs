//! What the remote writes (`writes::RemoteWrite`) share — a push with the
//! record of what a forced one replaced, the catch-up fetch behind a
//! refusal, the upstream taken off what tracked a deleted remote branch —
//! and the ask whether a remote carries a branch name. What each remote
//! advertises under `refs/tags/` is [`super::ops_remote_tags`].

use super::discard_record::{record_pushed_over, record_token, remote_tip};
use super::*;

impl RepoSession {
    /// The rows the screen's last listing has of the remote `name`, by their
    /// listed names — what a removal of it takes off at the press
    /// (`RemoteWrite::RemoveRemote`). Read as git reads what `remote remove`
    /// deletes: every row the remote's fetch refspecs write and no other
    /// remote's do ([`remote::Owners::of`]) — `my`'s rows are not
    /// `my/fork`'s, a row a second remote fetches into stays, and one
    /// fetched from a ref that is no branch (`prs/12`) goes with its remote.
    /// None before the first listing.
    pub(super) fn remote_rows_of(&self, name: &str) -> Vec<String> {
        let Some(snapshot) = self.published_snapshot() else {
            return Vec::new();
        };
        snapshot
            .remotes
            .iter()
            .filter(|item| {
                snapshot
                    .owners
                    .of(&item.short)
                    .is_some_and(|owner| owner.remote == name)
            })
            .map(|item| item.short.to_string())
            .collect()
    }

    /// Sends `spec`, caught up with where the remote has moved
    /// ([`Self::catch_up_after`]). A forced push that replaced the remote's
    /// tip, rather than adding to it, puts the tip it replaced on the
    /// discard record (`discards::record`) — read before the push: the lease's
    /// commit, else the remote-tracking ref by the default refspec's name
    /// ([`remote::RemoteBranch::tracking_ref`]). An upstream fetched outside
    /// the remote branches has no ref there, so what a push over it replaced
    /// goes unrecorded — exceptional, and given no mechanism of its own
    /// (user decision — ask before changing).
    pub(super) async fn push_recorded(
        self: &Arc<Self>,
        exec: &GitExecutor,
        repo: &RepoInfo,
        spec: &remote::PushSpec,
        timeout: std::time::Duration,
        cancel: &CancellationToken,
    ) -> Result<(), GitError> {
        let expect = match &spec.force {
            remote::PushForce::None => None,
            remote::PushForce::WithLease { expect } => Some(Some(*expect)),
            remote::PushForce::WithTrackingLease | remote::PushForce::Force => Some(None),
        };
        let replaced = match expect {
            Some(expect) => remote_tip(exec, &repo.workdir, &spec.target, expect, cancel).await?,
            None => None,
        };
        let result = remote::push(exec, &repo.workdir, spec, timeout, cancel).await;
        self.catch_up_after(&result, spec.target.remote.clone());
        result?;
        if let Some(replaced) = replaced {
            let keep = record_token();
            self.recorded_if(record_pushed_over(exec, repo, &spec.local, &replaced, &keep).await);
        }
        Ok(())
    }

    /// Fetches when a push was refused for knowing the remote only as it
    /// used to be, and does nothing otherwise.
    ///
    /// The fetch shows which commits the remote holds (the graph then
    /// draws what an overwrite would remove) and re-arms the lease, which
    /// is pinned to a commit the remote has left.
    ///
    /// A fetch nobody asked for, under an id of its own that nobody holds
    /// (`submit_unasked_fetch`): the push's answer is the push's, and the
    /// person asked for the push, not this — it holds neither a road off
    /// the tab nor the quit gate, its failure is no asked write's, and it
    /// dies with a close, as the timer's does. The push still fails;
    /// nothing is retried. Not after a close: the push ran on past it
    /// (`Lane::Remote`), but there is no screen left to show what the
    /// fetch would bring.
    pub(super) fn catch_up_after(self: &Arc<Self>, result: &Result<(), GitError>, remote: String) {
        if !result.as_ref().is_err_and(|error| error.is_outdated()) {
            return;
        }
        if self.root_cancel.is_cancelled() {
            tracing::debug!("no catch-up fetch: the session is closed or standing down");
            return;
        }
        let timeout = self.network_timeout();
        let s = Arc::clone(self);
        let accepted = self.submit_unasked_fetch(
            OperationKind::AutoFetch,
            move |exec, repo, cancel| async move {
                s.fetch_and_read_tags(&exec, &repo.workdir, Some(&remote), timeout, &cancel)
                    .await
            },
        );
        if accepted.is_none() {
            tracing::debug!("the catch-up fetch was not accepted: the session is closed");
        }
    }

    /// Asks whether a remote already carries a branch name, so a first push
    /// of `local` can tell "this creates a branch" from "this advances one
    /// somebody else made". Reaches the network, so it is only asked while
    /// that question is on screen.
    ///
    /// One at a time (`session::latest`): the name is asked as it is typed,
    /// a new ask cancels the last one's round trip, and a cancelled ask
    /// answers nothing.
    pub fn check_remote_branch(self: &Arc<Self>, target: remote::RemoteBranch, local: String) {
        let Some(workdir) = self.workdir() else {
            return;
        };
        let timeout = self.network_timeout();
        let cancel = self.latest.remote_branch.begin(&self.root_cancel);
        // What the push would send: the history the far tip has to be in for
        // the push to fast-forward it.
        let tip = format!("refs/heads/{local}");
        let s = Arc::clone(self);
        self.runtime.spawn(async move {
            let mut far_tip = None;
            let mut theirs = 0;
            let state = match remote::branch_tip(&s.executor, &workdir, &target, timeout, &cancel)
                .await
            {
                Ok(None) => remote::RemoteBranchState::Free,
                // Taken: git takes the push only when this history already
                // contains the remote's tip. A tip never fetched here leaves
                // neither answer ours to give.
                Ok(Some(over_there)) => {
                    far_tip = Some(over_there);
                    match commit::is_in_history(&s.executor, &workdir, &over_there, &tip, &cancel)
                        .await
                    {
                        Ok(true) => remote::RemoteBranchState::FastForward,
                        // Only an overwrite lands here, and it has to say
                        // what it takes off; the tip is here (the comparison
                        // answered), so the walk can count. `theirs` is only
                        // trusted under `Refused`, so a failed walk is
                        // `Unknown`.
                        Ok(false) => {
                            match commit::count_beyond(
                                &s.executor,
                                &workdir,
                                &over_there.to_hex(),
                                &tip,
                                &cancel,
                            )
                            .await
                            {
                                Ok(count) => {
                                    theirs = count;
                                    remote::RemoteBranchState::Refused
                                }
                                Err(_) => remote::RemoteBranchState::Unknown,
                            }
                        }
                        Err(_) => remote::RemoteBranchState::Unknown,
                    }
                }
                // A newer ask took the question over.
                Err(e) if e.is_cancelled() => return,
                // Unreachable answers too, off the error surface: the
                // question says so itself (the command is logged either
                // way).
                Err(_) => remote::RemoteBranchState::Unreachable,
            };
            if cancel.is_cancelled() {
                return;
            }
            s.sink.event(SessionEvent::RemoteBranchChecked {
                target,
                local,
                state,
                tip: far_tip,
                theirs,
            });
        });
    }

    /// Takes the upstream off the branches here that tracked a remote
    /// branch this session just deleted ([`remote::untrack_deleted`] says
    /// which and why). Last in the write, after the discard record.
    ///
    /// **A failure here is no answer of the write's**: the delete went, so
    /// the write answers as done — no report, and the row it took stays
    /// gone. The refused command stands in the command log as any asked
    /// command does. The row's words stay `push --delete`; what was
    /// untracked is the command log's to say.
    ///
    /// The refs listing behind the write reads the upstreams again, and
    /// the status `measures_head` owes reads HEAD's; the config
    /// rewrite is the write's own ([`Self::own_config_rewrite`]).
    pub(super) async fn untrack_deleted(
        &self,
        exec: &GitExecutor,
        repo: &RepoInfo,
        target: &remote::RemoteBranch,
        cancel: &CancellationToken,
    ) {
        match remote::untrack_deleted(exec, &repo.workdir, target, cancel).await {
            Ok(untracked) if !untracked.is_empty() => self.own_config_rewrite(),
            Ok(_) => {}
            Err(error) => tracing::warn!(%error, "the upstream of a deleted remote branch"),
        }
    }
}
