//! What each remote carries under `refs/tags/`: reading it. The writes that
//! move it — sending, replacing or taking away one tag — are
//! `writes::FarTagWrite`, which have it read again ahead of their answer
//! (`PageRead::FarTags`).
//!
//! Apart from [`super::ops_remote`] because a tag's whereabouts on a
//! remote has to be asked for outright (every other sidebar row reads
//! `refs/remotes/`).
//!
//! Only `ls-remote --tags` says it: nothing local records it, and a fetch
//! does not put a drift right (`--prune` keeps the local tag,
//! `--prune-tags` exits 1). Read unasked only by the catch-up
//! (`RepoSession::catch_up_remote_tags`, off the write queue) and on a
//! fetch's way out; the poll never reads it.

use super::*;

/// What one pass over the remotes' tags established.
#[derive(Debug, Default)]
pub(super) struct RemoteTagsRead {
    /// Whether what the remotes carry moved — the caller's reason to
    /// republish.
    pub moved: bool,
    /// What was asked and did not answer, named with what git said.
    /// Empty when everything asked answered (or nothing was asked).
    pub unread: Vec<String>,
}

impl RepoSession {
    /// The fetch, and then where the remotes keep their tags: a fetched
    /// tag lands in `refs/tags/` beside the local ones, and afterwards
    /// nothing local tells them apart. For the fetches nobody asked for,
    /// which end with the session whole; an asked one runs on past a close
    /// and leaves the second round trip to the queue (`PageRead::FarTags`).
    pub(super) async fn fetch_and_read_tags(
        self: &Arc<Self>,
        exec: &GitExecutor,
        workdir: &Path,
        remote_name: Option<&str>,
        timeout: std::time::Duration,
        cancel: &CancellationToken,
    ) -> Result<(), GitError> {
        remote::fetch(exec, workdir, remote_name, timeout, cancel).await?;
        self.read_remote_tags(exec, workdir, remote_name, timeout, cancel)
            .await;
        Ok(())
    }

    /// Records what each remote advertises under `refs/tags/`.
    ///
    /// **Fails nothing**: a badge is not worth failing a fetch that
    /// worked, and an unreachable remote keeps its last answer, as
    /// `refs/remotes/` does for branches. What could not be read is still
    /// named ([`RemoteTagsRead::unread`]) for the tracked catch-up
    /// ([`RemoteTagRefreshOutcome::Unanswered`]); the fire-and-forget path
    /// ignores it.
    pub(super) async fn read_remote_tags(
        &self,
        exec: &GitExecutor,
        workdir: &Path,
        only: Option<&str>,
        timeout: std::time::Duration,
        cancel: &CancellationToken,
    ) -> RemoteTagsRead {
        let remotes = match self.remotes(workdir, cancel).await {
            Ok(read) => read.list,
            Err(error) => {
                tracing::debug!(%error, "remote tags: the remotes could not be listed");
                return RemoteTagsRead {
                    moved: false,
                    unread: vec![format!("the remote list: {error}")],
                };
            }
        };
        let mut answered: Vec<crate::Name> = Vec::new();
        let mut unread: Vec<String> = Vec::new();
        let mut fresh: Vec<(crate::Name, Oid, bool, crate::Name)> = Vec::new();
        for r in &remotes {
            if only.is_some_and(|wanted| wanted != r.name) {
                continue;
            }
            match remote::list_tags(exec, workdir, &r.name, timeout, cancel).await {
                Ok(tags) => {
                    let remote = crate::Name::from(r.name.as_str());
                    answered.push(remote.clone());
                    fresh.extend(
                        tags.into_iter()
                            .map(|t| (t.name, t.commit, t.annotated, remote.clone())),
                    );
                }
                // The session is going away: nobody is left to be told.
                Err(error) if error.is_cancelled() => return RemoteTagsRead::default(),
                Err(error) => {
                    tracing::debug!(remote = %r.name, %error, "remote tags: unreadable");
                    unread.push(format!("{}: {error}", r.name));
                }
            }
        }
        RemoteTagsRead {
            moved: self.remerge_remote_tags(&remotes, &answered, fresh),
            unread,
        }
    }

    /// Rebuilds the index with `fresh` in place of what `answered` said
    /// last, and says whether that changed anything. The only place the
    /// index is built. What it keeps comes out of the index itself, so the
    /// readings are held once ([`RemoteTagIndex::readings`]).
    ///
    /// Built in line, not on a task of its own: it runs once per fetch, so
    /// there is nothing to keep off any other path.
    fn remerge_remote_tags(
        &self,
        configured: &[remote::Remote],
        answered: &[crate::Name],
        fresh: Vec<(crate::Name, Oid, bool, crate::Name)>,
    ) -> bool {
        let current = self.remote_tag_index();
        let kept = current.readings().filter(|(_, _, _, remote)| {
            configured.iter().any(|r| r.name == remote.as_str())
                && !answered.iter().any(|a| a == remote)
        });
        let index = RemoteTagIndex::build(kept.chain(fresh.iter().cloned()));
        let mut slot = relock(&self.remote_tag_index);
        if **slot == index || !self.keeps_what_it_reads() {
            return false;
        }
        *slot = Arc::new(index);
        self.remote_tag_gen.fetch_add(1, Ordering::SeqCst);
        true
    }

    /// Drops what `remote` was last heard to carry under `refs/tags/`: its
    /// URL was set again, so that answer was another repository's. Read
    /// again with the next fetch of it, or the catch-up.
    pub(super) fn forget_remote_tags(&self, remote: &str) {
        let current = self.remote_tag_index();
        let index = RemoteTagIndex::build(
            current
                .readings()
                .filter(|(_, _, _, carrier)| carrier.as_str() != remote),
        );
        let mut slot = relock(&self.remote_tag_index);
        if **slot == index {
            return;
        }
        *slot = Arc::new(index);
        self.remote_tag_gen.fetch_add(1, Ordering::SeqCst);
    }

    /// The per-remote answers merged into the index the join reads.
    pub(super) fn remote_tag_index(&self) -> Arc<RemoteTagIndex> {
        Arc::clone(&relock(&self.remote_tag_index))
    }
}
