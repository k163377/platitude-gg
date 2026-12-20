//! What the name writes (`writes::NameWrite`) and a remote branch's delete
//! read as they run — whether the name is what HEAD is measured against —
//! and the ask whether a branch's delete would go through.

use super::*;

impl RepoSession {
    /// Whether taking these names away moves what HEAD's branch is
    /// measured against, so the status behind the write is owed a read
    /// ([`AfterWrite::Name`]): its upstream — a remote branch, or under
    /// `remote = .` a branch here — or the remote branch of its own name a
    /// push elsewhere counts against.
    ///
    /// Asked as the write runs ([`Self::owe_status`]), off the snapshot the
    /// writes ahead of it were read into; two binary searches, whatever the
    /// number of refs. With no snapshot, or HEAD on no branch, the answer is
    /// no: the next tick's status reads whatever there is.
    pub(super) fn measures_head(
        &self,
        local: Option<&str>,
        remote: Option<&remote::TrackedBranch>,
    ) -> bool {
        let Some(snapshot) = self.published_snapshot() else {
            return false;
        };
        let Some(head) = snapshot
            .head
            .as_ref()
            .and_then(|head| head.branch.as_deref())
            .and_then(|branch| snapshot.local_named(branch))
        else {
            return false;
        };
        // A branch here as the upstream leaves `upstream` empty and names
        // the commit alone (`BranchItem::upstream_oid`).
        let local_upstream = local.is_some_and(|name| {
            head.upstream.is_empty()
                && head.upstream_oid.is_some()
                && snapshot.local_named(name).map(|b| b.oid) == head.upstream_oid
        });
        let remote_upstream = remote.is_some_and(|target| {
            target.far().branch == head.short.as_str() || head.upstream.as_str() == target.short()
        });
        local_upstream || remote_upstream
    }

    /// Asks whether `branch --delete` would go through for this branch
    /// (merged into its reference point) or be refused, for a menu opened
    /// over a branch the commits read for the graph could not answer for
    /// (`GraphModel.branchDeleteMerged`), so its delete row can wear `-D`
    /// from the start. The reference point is git's own rule, read off the
    /// snapshot (`BranchItem::upstream_oid`: the upstream where the listing
    /// resolves it, HEAD otherwise); reachability is `merge-base`'s. A
    /// read, so it skips the queue. The app copies that one rule of git's,
    /// upstream first; the verdict is git's. Asked for the one branch the
    /// menu opened on, so the cost does not grow with the refs
    /// (internal-docs/性能.md §設計規則). Unanswered in time, or unreadable,
    /// the row stays plain and a refusal at the press still turns it.
    ///
    /// **Every ask a newer one did not stop is answered**, a failed read
    /// included ([`SessionEvent::BranchDeleteChecked::merged`]), so a
    /// harness waiting for the echo sees a run whose reads fell over. That
    /// failure is not logged: it is an open question, and the press asks
    /// git.
    pub fn check_branch_delete(self: &Arc<Self>, branch: String) {
        let Some(workdir) = self.workdir() else {
            self.sink.event(SessionEvent::BranchDeleteChecked {
                branch,
                merged: None,
            });
            return;
        };
        let snapshot = self.published_snapshot();
        let reference = snapshot
            .as_deref()
            .and_then(|snapshot| snapshot.local_named(&branch))
            .and_then(|item| item.upstream_oid)
            .map_or_else(|| "HEAD".to_string(), |oid| oid.to_hex());
        // A latest read (`session::asks`): the menu opened last is the one
        // waiting, so the ask before it stops and says nothing — an answer
        // about it landing last would leave the open menu's row unanswered.
        let cancel = self.latest.branch_delete.begin(&self.root_cancel);
        let s = Arc::clone(self);
        self.runtime.spawn(async move {
            let rev = format!("refs/heads/{branch}");
            let merged = branch::is_merged_into(&s.executor, &workdir, &rev, &reference, &cancel)
                .await
                .ok();
            if cancel.is_cancelled() {
                return;
            }
            s.sink
                .event(SessionEvent::BranchDeleteChecked { branch, merged });
        });
    }
}
