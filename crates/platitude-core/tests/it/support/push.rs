//! A branch's push through both doors, read as the app reads them: the
//! toolbar off the status tick — the branch HEAD is on, its marks and the
//! counts read under them (`StatusLoaded::push`) — against the refs
//! snapshot (`RefsSnapshot::head_push`), and a branch's row off the
//! snapshot alone (`RefsSnapshot::branch_push`). A test compares what the
//! doors answer, never a reading put together by hand.

use std::path::Path;

use platitude_core::offers::TreeStanding;
use platitude_core::process::GitExecutor;
use platitude_core::remote::{self, HeadPush, PushFacts, PushForce, PushSpec, StatusPush};
use platitude_core::session::{RefsSnapshot, SessionEvent};
use platitude_core::status::WorktreeStatus;

use super::session::CaptureSink;

/// Where a branch that tracks nothing, marked nowhere, goes.
pub const FALLBACK: &str = "origin";

/// The push of the branch HEAD is on as the app holds it after `status`
/// and the push reading it carried (`WorktreeModel.headPush`,
/// `HeadPush::of`): HEAD on the branch that status names, unborn where it
/// names no commit.
pub fn head_of(status: &WorktreeStatus, push: Option<&StatusPush>) -> HeadPush {
    HeadPush::of(
        status.branch_head.as_deref().unwrap_or_default(),
        status.branch_oid.is_none(),
        status,
        push,
    )
}

/// The toolbar's answer, on an open tab, off one status and one refs
/// snapshot held side by side.
pub fn toolbar(
    status: &WorktreeStatus,
    push: Option<&StatusPush>,
    snapshot: &RefsSnapshot,
) -> PushFacts {
    snapshot.head_push(&head_of(status, push), FALLBACK, true)
}

/// The toolbar's answer off the events from `from` on: the last status
/// about `branch` there, beside the last refs snapshot.
pub async fn toolbar_from(sink: &CaptureSink, from: usize, branch: &str) -> PushFacts {
    sink.wait_for("a status of the branch, and a refs snapshot", |evs| {
        let (status, push) = evs[from..].iter().rev().find_map(|e| match e {
            SessionEvent::StatusLoaded { status, push, .. }
                if status.branch_head.as_deref() == Some(branch) =>
            {
                Some((status, push))
            }
            _ => None,
        })?;
        let snapshot = evs.iter().rev().find_map(|e| match e {
            SessionEvent::RefsLoaded { snapshot, .. } => Some(snapshot),
            _ => None,
        })?;
        Some(toolbar(status, push.as_ref(), snapshot))
    })
    .await
}

/// What the toolbar's press sends off the events from `from` on, `force`
/// as pressed: decided off the last status about `branch` there, as the
/// press decides it (`HeadPush::spec`). `None` where it sends nothing.
pub async fn toolbar_spec_from(
    sink: &CaptureSink,
    from: usize,
    branch: &str,
    force: PushForce,
) -> Option<PushSpec> {
    sink.wait_for("a status of the branch", |evs| {
        evs[from..].iter().rev().find_map(|e| match e {
            SessionEvent::StatusLoaded { status, push, .. }
                if status.branch_head.as_deref() == Some(branch) =>
            {
                Some(head_of(status, push.as_ref()).spec(FALLBACK, force.clone()))
            }
            _ => None,
        })
    })
    .await
}

/// What the press on `branch`'s row sends off the last refs snapshot that
/// lists it, `force` as pressed (`RefsSnapshot::branch_push_spec`). `None`
/// where it sends nothing.
pub async fn row_spec(sink: &CaptureSink, branch: &str, force: PushForce) -> Option<PushSpec> {
    sink.wait_for("a snapshot listing the branch", |evs| {
        evs.iter().rev().find_map(|e| match e {
            SessionEvent::RefsLoaded { snapshot, .. } if snapshot.local_named(branch).is_some() => {
                Some(snapshot.branch_push_spec(
                    branch,
                    FALLBACK,
                    force.clone(),
                    &TreeStanding::default(),
                ))
            }
            _ => None,
        })
    })
    .await
}

/// Where a press would send `branch` as its keys stand now: read with the
/// status tick's reader and carried as the status carries them
/// (`remote::push_marks`, `PushMarks::status_push`, the upstream under the
/// name the same read gives it, `PushMarks::upstream_name`), decided as
/// the toolbar's press decides (`HeadPush::spec`: `StatusPush::send_keys`,
/// `SendKeys::listed_as`, `remote::push_spec`).
/// Not the session's own read beside a status (`read_status_push`): a
/// press off what a session carried is `toolbar_spec_from`'s, pinned by
/// `write_queue::a_push_goes_where_its_press_saw_it_go`. `None` where the
/// keys send nothing.
pub async fn spec_now(
    executor: &GitExecutor,
    workdir: &Path,
    branch: &str,
    fallback: &str,
    force: PushForce,
    cancel: &tokio_util::sync::CancellationToken,
) -> Option<PushSpec> {
    let marks = remote::push_marks(executor, workdir, branch, cancel)
        .await
        .expect("the keys read");
    let upstream = marks.upstream_name();
    let carried = marks.status_push();
    remote::push_spec(
        branch,
        carried.send_keys().listed_as(upstream.as_deref()),
        fallback,
        force,
    )
}

/// A row's answer for `branch` in `snapshot`, on an open tab: the branch
/// HEAD is on answers nothing, as the listing has it.
pub fn row_in(snapshot: &RefsSnapshot, branch: &str) -> PushFacts {
    snapshot.branch_push(branch, FALLBACK, true, &TreeStanding::default())
}

/// [`row_in`] off the last refs snapshot that lists `branch`.
pub async fn row(sink: &CaptureSink, branch: &str) -> PushFacts {
    sink.wait_for("a snapshot listing the branch", |evs| {
        evs.iter().rev().find_map(|e| match e {
            SessionEvent::RefsLoaded { snapshot, .. } if snapshot.local_named(branch).is_some() => {
                Some(row_in(snapshot, branch))
            }
            _ => None,
        })
    })
    .await
}
