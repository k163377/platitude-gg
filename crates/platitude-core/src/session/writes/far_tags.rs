//! The writes that move what a remote carries under `refs/tags/`: sending,
//! replacing or taking away one tag (reading it is
//! `session::ops_remote_tags`).
//!
//! **The badge is re-read ahead of the write's answer**
//! ([`PageRead::FarTags`]): what a remote carries under `refs/tags/` has no
//! local record, so the refs refresh after it would not notice, and the
//! press has already agreed to reach the network. A refused push moved
//! nothing and reads nothing — except one refused for a lease the remote has
//! left ([`crate::ReportKind::is_outdated`]), which reads again to show
//! where the name went, as a branch's catch-up fetch does ([`tags_moved`]).
//!
//! **The refresh comes after the task returns**: `AfterWrite::Graph` reads
//! the refs then, and asking for one inside would be a second pass over
//! every ref.

use super::super::discard_record::{held_before, record_token};
use super::super::leaving::LeavingRef;
use super::super::page_reads::PageRead;
use super::*;
use crate::discards::{self, TagBefore};
use std::time::Duration;

/// A write to a tag on a remote.
pub enum FarTagWrite {
    /// Sends one tag to one remote. `expect` pins a leased overwrite to the
    /// commit that remote was last seen holding the tag on; none sends it
    /// plain (see [`remote::push_tag`]). The tag goes as it stands here by
    /// the write's turn, as a branch does (`RemoteWrite::Push`).
    Push {
        target: remote::RemoteTag,
        expect: Option<Oid>,
    },
    /// Takes one tag off one remote, leaving whatever is here, leased to
    /// `expect`, the commit the screen showed it on
    /// ([`remote::delete_remote_tag`]).
    Delete {
        target: remote::RemoteTag,
        expect: Oid,
    },
    /// Replaces `old` with a tag named `to` on the same remote, which git
    /// does as a push and a delete (see [`remote::replace_remote_tag`]),
    /// the delete leased to `expect`. The UI asks first: the old name is
    /// destroyed.
    Replace {
        old: remote::RemoteTag,
        to: String,
        expect: Oid,
    },
    /// Deletes a tag here and on the remote as one queued write, the remote
    /// half leased to `expect` as in [`Self::Delete`].
    ///
    /// **The remote half goes first**, unlike
    /// `RemoteWrite::DeleteBranchEverywhere`: a refused lease then stops the
    /// pair with nothing touched, where the other order would already have
    /// dropped the name here — with no reflog behind it. The local half
    /// after it refuses only a name that is not here, which the menu does
    /// not offer. The commits only the tag held leave the graph at once
    /// (`session::leaving`). A kind of its own: it answers as a tag write
    /// but runs on the remote lane, since the far end paces the first half
    /// and the read.
    ///
    /// The tag here is held to `at`, the commit the card showed it on
    /// (`NameWrite::DeleteTag`) — before either half runs, so a tag that
    /// moved here stops the pair whole, and again before its own half,
    /// which the remote's takes as long as the network does to reach.
    /// `expect` is the remote's alone: a chip drawing the remote's reading
    /// of the name shows it on another commit than the tag here.
    DeleteEverywhere {
        target: remote::RemoteTag,
        expect: Oid,
        at: Oid,
    },
}

impl FarTagWrite {
    pub(super) fn plan(self, s: &Arc<RepoSession>) -> Planned {
        let timeout = s.network_timeout();
        let s = Arc::clone(s);
        match self {
            Self::Push { target, expect } => push(s, timeout, target, expect),
            Self::Delete { target, expect } => delete(s, timeout, target, expect),
            Self::Replace { old, to, expect } => replace(s, timeout, old, to, expect),
            Self::DeleteEverywhere { target, expect, at } => {
                delete_everywhere(s, timeout, target, (expect, at))
            }
        }
    }
}

fn push(
    s: Arc<RepoSession>,
    timeout: Duration,
    target: remote::RemoteTag,
    expect: Option<Oid>,
) -> Planned {
    Planned::new(
        OperationKind::Push,
        AfterWrite::Graph,
        Footprint::of([Scope::far_tag(&target.remote, &target.tag)]),
        task(move |exec, repo, cancel| async move {
            let result =
                remote::push_tag(&exec, &repo.workdir, &target, expect, timeout, &cancel).await;
            if tags_moved(&result) {
                s.owe_page(PageRead::FarTags {
                    remote: Some(target.remote.clone()),
                });
            }
            // A leased push overwrote what the remote held, as the lease read
            // it: that goes on the discard record (`discards::record`).
            if let Some(replaced) = result? {
                let keep = record_token();
                s.recorded_if(tag_pushed_over(&exec, &repo, &target, &replaced, &keep).await);
            }
            Ok(())
        }),
    )
}

fn delete(
    s: Arc<RepoSession>,
    timeout: Duration,
    target: remote::RemoteTag,
    expect: Oid,
) -> Planned {
    let footprint = Footprint::of([Scope::far_tag(&target.remote, &target.tag)]);
    let removes = vec![Removed::FarTag(target.tag.clone())];
    Planned::new(
        OperationKind::Push,
        AfterWrite::Name { status: false },
        footprint,
        task(move |exec, repo, cancel| async move {
            let result =
                remote::delete_remote_tag(&exec, &repo.workdir, &target, expect, timeout, &cancel)
                    .await;
            if tags_moved(&result) {
                s.owe_page(PageRead::FarTags {
                    remote: Some(target.remote.clone()),
                });
            }
            let held = result?;
            let keep = record_token();
            s.recorded_if(tags_gone(&exec, &repo, &target, None, held.as_ref(), &keep).await);
            Ok(())
        }),
    )
    .taking(removes, None)
}

fn replace(
    s: Arc<RepoSession>,
    timeout: Duration,
    old: remote::RemoteTag,
    to: String,
    expect: Oid,
) -> Planned {
    let footprint = Footprint::of([
        Scope::far_tag(&old.remote, &old.tag),
        Scope::far_tag(&old.remote, &to),
    ]);
    Planned::new(
        OperationKind::Push,
        AfterWrite::Graph,
        footprint,
        task(move |exec, repo, cancel| async move {
            let result = remote::replace_remote_tag(
                &exec,
                &repo.workdir,
                &old,
                &to,
                expect,
                timeout,
                &cancel,
            )
            .await;
            if tags_moved(&result) {
                s.owe_page(PageRead::FarTags {
                    remote: Some(old.remote.clone()),
                });
            }
            let held = result?;
            let keep = record_token();
            s.recorded_if(tags_gone(&exec, &repo, &old, None, held.as_ref(), &keep).await);
            Ok(())
        }),
    )
}

fn delete_everywhere(
    s: Arc<RepoSession>,
    timeout: Duration,
    target: remote::RemoteTag,
    (expect, at): (Oid, Oid),
) -> Planned {
    let leaving = s.resolve_leaving(&[LeavingRef::Tag(&target.tag)]);
    let footprint = Footprint::of([
        Scope::far_tag(&target.remote, &target.tag),
        Scope::Tag(target.tag.clone()),
    ]);
    let removes = vec![Removed::Tag(target.tag.clone())];
    Planned::new(
        OperationKind::DeleteTagEverywhere,
        AfterWrite::Name { status: false },
        footprint,
        task(move |exec, repo, cancel| async move {
            super::held::holds_to(&exec, &repo, &target.tag_ref(), at, &cancel).await?;
            let here = discards::tag_before(
                &exec,
                &repo.workdir,
                &target.tag,
                &target.tag_ref(),
                &cancel,
            )
            .await?;
            let remote_half =
                remote::delete_remote_tag(&exec, &repo.workdir, &target, expect, timeout, &cancel)
                    .await;
            // The remote's tags are read whatever the local half says: the
            // name is gone over there even where it stays here.
            let local_half = if remote_half.is_ok() {
                match super::held::holds_to(&exec, &repo, &target.tag_ref(), at, &cancel).await {
                    Ok(()) => tag::delete(&exec, &repo.workdir, &target.tag, &cancel).await,
                    moved => moved,
                }
            } else {
                Ok(())
            };
            if tags_moved(&remote_half) {
                s.owe_page(PageRead::FarTags {
                    remote: Some(target.remote.clone()),
                });
            }
            // What went: the remote's name as the lease read it, and the one
            // here with it.
            if let Ok(held) = &remote_half {
                let here = here.filter(|_| local_half.is_ok());
                let keep = record_token();
                let written =
                    tags_gone(&exec, &repo, &target, here.as_ref(), held.as_ref(), &keep).await;
                s.recorded_if(written);
            }
            remote_half.map(drop).and(local_half)
        }),
    )
    .taking(removes, leaving)
}

/// Whether a remote-tag write's answer calls for reading that remote's
/// tags again: it landed, or the remote was found holding the name elsewhere
/// ([`crate::ReportKind::is_outdated`]) — the read is what shows where.
fn tags_moved<T>(result: &Result<T, GitError>) -> bool {
    result.as_ref().map_or_else(GitError::is_outdated, |_| true)
}

/// Puts a leased push's overwrite on the record: what the remote held, unless
/// it was the very object that went up. Whether a line went on.
async fn tag_pushed_over(
    exec: &GitExecutor,
    repo: &RepoInfo,
    target: &remote::RemoteTag,
    replaced: &remote::HeldTag,
    cancel: &CancellationToken,
) -> Result<bool, GitError> {
    let sent =
        discards::tag_before(exec, &repo.workdir, &target.tag, &target.tag_ref(), cancel).await?;
    if sent.is_some_and(|sent| sent.object == replaced.object) {
        return Ok(false);
    }
    let before = held_before(exec, &repo.workdir, &target.tag, replaced, cancel).await?;
    discards::record_tag_force_push(
        exec,
        &repo.workdir,
        &repo.git_dir,
        &target.remote,
        &before,
        cancel,
    )
    .await?;
    Ok(true)
}

/// Puts a tag's delete on the record: the name here as it was, and the
/// remote's as the lease read it. Whether a line went on.
async fn tags_gone(
    exec: &GitExecutor,
    repo: &RepoInfo,
    target: &remote::RemoteTag,
    here: Option<&TagBefore>,
    held: Option<&remote::HeldTag>,
    cancel: &CancellationToken,
) -> Result<bool, GitError> {
    let there = match held {
        Some(held) => Some(held_before(exec, &repo.workdir, &target.tag, held, cancel).await?),
        None => None,
    };
    if here.is_none() && there.is_none() {
        return Ok(false);
    }
    discards::record_tag_delete(
        exec,
        &repo.workdir,
        &repo.git_dir,
        here,
        there.as_ref().map(|there| (target.remote.as_str(), there)),
        cancel,
    )
    .await?;
    Ok(true)
}
